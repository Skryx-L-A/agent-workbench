# Vertrag 1: Start-Struktur und Aufruf „Lauf starten“ (Fassung 1, Stand 23.11.2026; Fassung 2 als Nachtrag 26.11.2026 und 27.11.2026)

Nachtrag A85 (Entscheid des Inhabers dieses Vertrags, 04.12.2026): optionales Feld `projekt` in beiden Formen und Fassungen (Abschnitt „Feld `projekt`“). Grundlage ist Vertrag 8, Abschnitt 8a (Kosten in Geld).

Nachtrag 28.11.2026 (Entscheid des Orchestrators, 28.11.2026): Bei `copilot` gibt „Lauf starten“ immer einen ausdrücklichen Effort
weiter, und Stufe 18 prüft den weitergegebenen Wert (Abschnitt „Effort immer ausdrücklich“).

Nachtrag 27.11.2026: Feld `fortsetzung_von` der Startdatei der Fassung 2 und Fortsetzen in „Lauf starten“ (Abschnitt
„Fassung 2: `fortsetzung_von` und Fortsetzen“). Grundlage ist Vertrag `dienst`, DI-L3 Punkte 2 und 3 (Projektentscheid, 27.11.2026).
Zweiter Nachtrag 27.11.2026 (Entscheide des Orchestrators, 27.11.2026): Räumen von `gespraeche/` (OPEN 29), ein Vorgänger der Fassung 1
(OPEN 30) und die Messung von Start und Fortsetzen je Harness ohne Konto (OPEN 28). Alle drei sind geschlossen.

Nachtrag 26.11.2026: Fassung 2 der Start-Struktur mit `effort` und `name` und die Nachricht `Startwahl` mit Efforts (Abschnitt
„Fassung 2: `effort` und `name`“). Grundlage sind die Entscheide des Betreibers vom 26.11.2026 (E2, F1; `rust/spec/seite/OBERFLAECHE.md` L10).

Stand 23.11.2026 (Nachbesserung gegen den Code am Stand vom 23.11.2026), Durchstich Schritt 1. Der Text trägt Nachträge vom 20.11. bis 23.11. Nachtrag 2 vom 20.11. (nach Entscheidungen des Betreibers und der Leitung):
`copilot` fragt vor Werkzeugen weiter zurück, außer für die Werte aus Vertrag 2, Block `harness`; die Ordnermarke trägt eine
Kennung und Lösen und Senken schreiben eine Protokollzeile (Vertrag 5, Abschnitt 6.4, OPEN 13 geschlossen); der
Zustandsordner der Installation ist festgelegt und „Lauf starten“ schreibt je Cloud-Sitzung die Zielliste des Modellwegs.
Der Nachtrag vom 20.11. ergänzt die Harness-Tabelle um `copilot`, legt die
Startform je Harness fest und führt den Modellweg, die Netzgrenze E5, die Eigenschaft E4 und die Ordnermarke E6 ein. Ein
weiterer Nachtrag vom 20.11. legt den Starter des Einschlusses (Variante A) mit Aufruf, Codes und Beschreibung fest und
schließt OPEN 15. Die Start-Struktur selbst bleibt Fassung 1; ihre Form und
ihre Codes ändern sich nicht. Das Produkt legt die Form fest. Der Kern-Dienst liest die Startanfrage der
Ansicht und schreibt die Startdatei. Das Programm „Lauf starten“ liest die Startdatei. Die Wissenssuche bekommt daraus
nur `sitzung` und `route` (Vertrag 4).

Der Vertrag steht vor dem Code. Die Crates `start` und `lauf` bestehen; `rust/crates/start/tests/faelle.rs` und
`rust/crates/lauf/tests/faelle.rs` fahren die sichtbaren Fälle (der zweite nur im Prüfbau unter Linux). Verdeckte Fälle folgen.
Die Mutanten-Fälle werden noch nicht ausgeführt: Der Läufer `rust/crates/lauf/tests/faelle.rs` lässt sie aus (`AUSGELASSEN`). Entscheid des Betreibers, 23.11.2026: Sie werden ausgeführt; den Läufercode bringt ein späterer Code-Antrag (OPEN 18).

## Dateien

| Datei | Zweck |
|---|---|
| `README.md` | dieser Vertragstext |
| `start.schema.json` | Form als JSON Schema 2020-12: `$defs/anfrage` und `$defs/datei` |
| `faelle/<name>.json` | `beschreibung`, `form` (`anfrage`, `datei` oder `aufruf`); bei `anfrage` und `datei` der Start als `text` (UTF-8) oder `b64` (rohe Bytes) und die Einstellungsdatei als `einstellungen`; bei `aufruf` die Ausgangslage als `lage` |
| `erwartet/<name>.json` | `{"gueltig": true, "route_art": "cloud"}` oder `{"gueltig": false, "code": "start.<code>"}`; bei `aufruf` Exitcode und stderr-Zeile oder `exec` |
| `faelle-ausstehend/`, `erwartet-ausstehend/` | entfernt (27.11.2026). Die Fälle der Fassung 2 zu Anfrage und Datei (`anfrage-f2-*`, `datei-f2-*`, `anfrage-f1-mit-effort`, `datei-f1-mit-fortsetzung`) standen bis zum Bau des Crates `start` dort, die Aufruf-Fälle `aufruf-f2-*` bis zum Bau der Schritte 5d und 8 von „Lauf starten“; alle stehen seit dem 27.11.2026 in `faelle/`, und `pruefen.py` meldet einen Rest der Ordner als Fehler. Der Beispielordner der Fälle der Fassung 2 ist `/heim/beispiel/…` (Projektentscheid, 27.11.2026); die älteren Fälle in `faelle/` behalten ihren Ordner |
| `bau-faelle.py` | erzeugt `faelle/` und `erwartet/` und entfernt die alten Ordner `faelle-ausstehend/` und `erwartet-ausstehend/`; die Erwartungen der Fassung 2 rechnet eine Referenz (`code_f2` für Anfrage und Datei, `lauf_f2` für die Aufruf-Fälle zum Fortsetzen) |
| `pruefen.py` | prüft Paarung, Größe, JSON-Lesen und Schema gegen die Fälle |
| `terminalwege.json` | Tabelle der Wege, die ein Terminal anlegen dürfen, je Stufe (Abschnitt „Neue Terminals im Lauf (A17)“) |

Die eingebettete Einstellungsdatei ist die Basis der Fälle aus Vertrag 2 (`VORFUEHRUNG` in
`rust/spec/einstellungen/bau-faelle.py`, Fassung 1), nicht die Vorführdatei. Die Aufruf-Fälle zur Netzgrenze nehmen
dieselbe Basis in Fassung 2 (`EINSTELLUNGEN_2`: Netzziel `api.cloud.example:443` an der Cloud-Route, Ziel
`http://127.0.0.1:11434/v1` und Modell `qwen3:8b` an der lokalen Route).

## Zwei Formen

**Startanfrage** (Ansicht an Kern-Dienst): enthält kein `sitzung`. Schickt die Ansicht `sitzung` mit, ist die Anfrage
ungültig (`start.sitzung_nicht_erlaubt`). So wählt kein Browser die Kennung einer Sitzung.

**Startdatei** (Kern-Dienst an „Lauf starten“): dieselben Felder und `sitzung`. Der Kern-Dienst setzt `sitzung` ein.
Er vergibt `s-1`, `s-2` und so weiter und verwendet keine Kennung wieder.

Beide Formen: ein JSON-Objekt, UTF-8 ohne BOM, höchstens 4096 Byte. Geschlossene Form: Ein unbekannter Schlüssel macht
den Start ungültig. Ein doppelter Schlüssel im JSON macht ihn ungültig. Die Reihenfolge der Schlüssel ist frei.

**Kennung** heißt: Text der Form `^[a-z0-9][a-z0-9._-]{0,63}$` (1 bis 64 Zeichen), wie in Vertrag 2 und in der
Protokollzeile.

| Feld | Form | Typ | Grenzen | Bedeutung |
|---|---|---|---|---|
| `fassung` | beide | Ganzzahl | genau `1`, als Zahlwort ohne Bruchteil und Exponent: `1.0`, `1e0`, `1.00` sind `start.typ_falsch`, `-0` ist die Ganzzahl 0 und damit `start.fassung_unbekannt` | kommt schon in der Anfrage mit |
| `sitzung` | nur Datei | Kennung | | vom Kern-Dienst vergeben |
| `harness` | beide | Kennung | muss in der Harness-Tabelle stehen | welcher Harness startet |
| `modell` | beide | Text; nur bei `copilot` auch `null` oder fehlend | 1 bis 128 Zeichen aus `[A-Za-z0-9._:/@+-]` | Modellname, den der Harness bekommt; keine Leerzeichen, keine Option. Ohne Modell wählt die Copilot CLI (Abschnitt „copilot ohne Modell“) |
| `route` | beide | Kennung | muss in `routen` der Einstellungsdatei stehen | Route der Sitzung, Pflicht (A43) |
| `kunde` | beide | Kennung oder `null` | nicht `null`: muss in `kunden` stehen | Kundenbezug der Sitzung; `null` heißt ohne Kundenbezug. Das Feld ist Pflicht, `null` muss ausdrücklich stehen. |
| `projekt` | beide, optional (Nachtrag A85) | Kennung oder `null` | nur die Form; fehlt das Feld, gilt `null` | Projekt der Sitzung für die Kosten in Geld (Vertrag 8, Abschnitt 8a); siehe „Feld `projekt`“ |
| `arbeitsordner` | beide | Text | siehe unten | Ordner, in dem der Harness arbeitet |
| `marker` | nur Datei, optional | Objekt | siehe „Marker“ | Zählung von Markern im Probelauf; nur der Kern-Dienst setzt es |

**arbeitsordner:** absoluter, normalisierter Pfad, höchstens 1024 Byte UTF-8. Er beginnt mit `/`, enthält kein `//`,
endet nicht mit `/`, hat kein Segment `.` oder `..` und kein Steuerzeichen (U+0000 bis U+001F und U+007F bis U+009F, also auch die C1-Steuerzeichen). Die Wurzel `/`
allein ist ungültig. Namen wie `.versteckt` oder `...x` sind gewöhnliche Segmente.

**Harness-Tabelle, Fassung 1 mit Nachtrag 20.11.2026:**

| harness | Art | erlaubte Routenart | Startbefehl im Einschluss | in der Vorführung | Fortsetzen (Fassung 2, Nachtrag 27.11.2026) |
|---|---|---|---|---|---|
| `claude` | Cloud-Harness | nur `cloud` | `claude --model <modell> --mcp-config <heim>/.claude/wb-mcp.json --strict-mcp-config --setting-sources user` (Linux; Abschnitt „Konfigurationsorte von claude“; alt: `claude --model <modell>`) | nein, bleibt als Eintrag | `--resume <uuid>` |
| `copilot` | Cloud-Harness | nur `cloud` | `copilot --model <modell>` (ein Modell mit `auto` als eigenem Glied endet vor jedem Kind mit `lauf.modell_auto`, Abschnitt „Sperre `auto`“; alt: „bei `modell` gleich `auto`: `copilot --model auto --auto-tier efficiency`“; ohne `modell`: nur `copilot`, Abschnitt „copilot ohne Modell“) `--disable-builtin-mcps --additional-mcp-config @<heim>/.copilot/wb-mcp.json` und je Wert aus `harness.copilot.werkzeuge_ohne_rueckfrage` (Vertrag 2) `--allow-tool <wert>` | ja, Cloud-Route | `--resume=<uuid>` |
| `pi` | lokaler Harness | nur `lokal` | `pi --no-extensions -e <hülle> [-e <recall>] -e builtin:mcp --no-approve --provider wb-lokal --model <modell>` (Linux; `<hülle>` ist die Hülle des Gate, `<recall>` die Recall-Hülle nur bei guter Datei mit richtiger sha256, `builtin:mcp` die eingebaute MCP-Unterstützung für das Suchwerkzeug, `--no-approve` gegen einen fremden Server aus `.pi/mcp.json` des Arbeitsordners; Abschnitt „Einrichtung des Gate“ und „Suchwerkzeug bei pi“; alt: `pi --no-extensions -e <hülle> --provider wb-lokal --model <modell>`, davor `pi --provider wb-lokal --model <modell>`) | ja, lokale Route | `--session <uuid>` |
| `opencode` | lokaler Harness (Entscheid des Betreibers, 27.11.2026) | nur `lokal` | `opencode --model wb-lokal/<modell>` | ja, lokale Route (Pilot) | keine (Abschnitt „opencode“) |

Ein Cloud-Harness läuft nur mit einer Cloud-Route, ein lokaler Harness nur mit einer lokalen Route. Sonst gilt
`start.harness_route_unvertraeglich`. Grund: Die Route bestimmt die Klasse, die die Sitzung sehen darf. Ein lokaler
Harness auf einer Cloud-Route oder `claude` oder `copilot` auf einer lokalen Route würde Daten an ein Ziel schicken,
dessen Art nicht zur Route passt. Weitere Harnesses kommen über eine neue Zeile in dieser Tabelle dazu.

**Startform.** Der Startbefehl ist der vollständige argv des Harness. `<modell>` ist genau ein argv-Element mit dem
geprüften Wert aus der Startdatei; es gibt keine Shell und keine weiteren Optionen aus der Startdatei. Den Pfad des
Programms nimmt „Lauf starten“ aus seiner eigenen Konfiguration. Der Harness bekommt in seiner Umgebung `TERM`, ein
festes `PATH` und `HOME` = `<heim>`. `<heim>` ist der Pfad des Heims des Nutzers auf dem Wirt, `heim` der eigenen Konfiguration des
Programms. Im Einschluss ist `<heim>` ein leeres, privates tmpfs am selben Pfad. Der Zustandsordner der Sitzung liegt darunter und
heißt je Harness `.pi` (`pi`), `.copilot` (`copilot`), `.opencode-sitzung` (`opencode`) oder `.claude` (`claude`); er ist beim Start
leer. Sonst liegt unter `<heim>` nur, was der Vertrag nennt: bei `pi` die Datei `.pi/agent/models.json`, bei `copilot` die Datei
`.copilot/wb-mcp.json`, bei `opencode` die Datei `.opencode-sitzung/config/opencode/opencode.json`, alle nur lesend eingebunden, und bei
`opencode` dazu der nur lesende Ordner `.opencode`, in dem nur der Verweis `.gitignore` auf `/dev/null` steht (Absatz „`<heim>/.opencode`“ im Punkt **opencode**; alt: „…, alle nur lesend
eingebunden.“). Das Heim des Wirts bleibt außerhalb.

- **pi** (gemessen: `pi --version` ergibt `1.5.2`; `pi --help` nennt `--provider`, `--model` und
  `PI_CODING_AGENT_DIR`, Vorgabe `~/.pi/agent`). Vor dem exec schreibt das Programm die Anbieter-Definition nach
  `<sitzungen>/<sitzung>/konfig/models.json`, Modus 0600; der Einschluss bindet sie nur lesend als
  `<heim>/.pi/agent/models.json` ein (`dateien` der Beschreibung). Als zweite Datei unter `<heim>` schreibt es die MCP-Datei nach
  `<sitzungen>/<sitzung>/konfig/mcp.json`, Modus 0600, die der Einschluss nur lesend als `<heim>/.pi/agent/mcp.json` einbindet
  (Abschnitt „Suchwerkzeug bei pi“). Sie ergänzt die Aufzählung des Heims oben, die für `pi` nur `.pi/agent/models.json` nennt.
  Als dritte Datei unter `<heim>` schreibt es die Schlüsseldatei nach `<sitzungen>/<sitzung>/konfig/auth.json`, Modus 0600, mit
  genau `{}` und LF; der Einschluss bindet sie nur lesend als `<heim>/.pi/agent/auth.json` ein (`einschluss::PI_SCHLUESSEL_ZIEL`).
  Grund: In `<heim>/.pi/agent/auth.json` läuft ein Schlüssel, der mit `!` beginnt, als Befehl der Shell, sobald pi ihn braucht;
  die Datei geht `models.json` vor. Gemessen mit 1.6.1 und 1.7.0 im Wegwerf-Heim, auch mit `--no-extensions`:
  `"key":"!touch <marke>"` legt die Marke an. pi startet mit der leeren Datei (gemessen mit 1.6.1 und 1.7.0). Prüfung:
  `pi_gets_the_mcp_file_of_the_search_read_only_beside_its_provider_file` (`crates/lauf/src/ablauf/tests.rs`),
  `pi_binds_its_file_of_keys_read_only` (`crates/einschluss/src/profil/tests.rs`).
  **Kette über den Dateien von pi (Entscheid des Orchestrators, 10.12.2026).** Eine nur lesende Einbindung unter einem schreibbaren
  Ordner schützt nicht: Den Einhängepunkt selbst kann der Agent nicht umbenennen (`EBUSY`), den Ordner darüber schon. Er benennt
  `.pi/agent` um und legt an derselben Stelle einen eigenen Ordner mit eigenem `auth.json` an. pi liest die Schlüsseldatei vor jeder
  Anfrage an das Modell neu, sobald sich die Datei am Ort geändert hat (gelesen: `AuthStorage.readLatestData` vergleicht Gerät,
  Inode, Größe und Zeiten; gemessen mit 1.6.1 und 1.7.0: Nach dem Umbenennen liefert dieselbe Instanz den neuen Schlüssel und führt
  den Befehl aus, ohne Umbenennen nicht). Unter Linux führt pi den Befehl mit `/bin/sh -c` aus (`execSync`). Darum ist jeder Ordner
  zwischen dem Heim und den Dateien ein Einhängepunkt (`einschluss::KETTEN`): `.pi` ist der Zustandsordner, `.pi/agent` ein eigener
  tmpfs (Modus 0700, 64 MiB), direkt nach dem Zustandsordner und vor dem Gespräch und den Dateien darin. Ist der Zustandsordner
  nicht `.pi`, wird auch `.pi` ein tmpfs. Die Prüfung des Textes weist ein Profil von pi ohne diese Einhängepunkte ab (Exit 5).
  Über Läufe hinweg braucht pi dort nur `sessions/` (auch für `--resume` und `--continue`); das bleibt eine eigene Einbindung des
  Gesprächs in den tmpfs. Was pi sonst dort schreibt, endet mit der Sitzung, wie vorher mit dem leeren Zustandsordner: `mcp.log` und
  ab 5 MiB `mcp.log.1`, `crashes.json`, `models-store.json`, `mcp-auth.json`, Sperren und mit `/debug` `pi-debug.log` (gelesen in
  1.7.0). Die Größe deckt die beiden Protokolle mit Rand. Gemessen mit bwrap 0.12.0: ohne die Kette gelingt `mv agent agent_alt`, und die eigene Datei steht am Ort; mit ihr endet
  das Umbenennen mit `Device or resource busy`. Prüfung: `the_folders_above_the_files_of_pi_are_mount_points`,
  `the_check_of_the_text_wants_each_folder_above_the_files_of_pi_as_a_mount_point`,
  `renaming_the_folder_above_a_read_only_file_fails_only_with_the_chain` (`crates/einschluss/src/profil/tests.rs`),
  `the_agent_cannot_rename_the_folders_above_the_files_of_pi` (`crates/einschluss/tests/starter_programm.rs`).

  **Kette über den Programmen von opencode (Entscheid des Orchestrators, 10.12.2026).** Der Ordner `bin` von opencode
  (`<heim>/.opencode-sitzung/cache/opencode/bin`) ist ein leerer, nur lesender Einhängepunkt. Die beiden Ordner darüber,
  `XDG_CACHE_HOME` (`.opencode-sitzung/cache`) und `opencode` darin, liegen im schreibbaren Zustandsordner. Ohne Kette benennt der
  Agent `cache` um und legt an derselben Stelle ein eigenes `bin` mit eigenem `rg` an. Darum ist jeder der beiden Ordner ein
  Einhängepunkt (`einschluss::KETTEN_ZUSTAND`), aber kein tmpfs: opencode legt dort Modelle und Downloads ab, ohne Grenze der
  Größe. Jeder Ordner ist eine Bindung desselben Ordners des Zustandsordners an seinen Ort (`--bind <zustand>/cache
  <heim>/.opencode-sitzung/cache`, ebenso `cache/opencode`), direkt nach dem Zustandsordner und vor der Maske von `bin`. `bwrap` löst
  die Quelle einer Bindung vor allen Schritten auf (gemessen mit 0.12.0: `Can't find source path` nach `--dir`). Darum legt der
  Starter die beiden Ordner im leeren Zustandsordner an, nach dessen Prüfung und vor dem Probelauf, Modus 0700; steht dort schon
  einer, endet der Start mit Exit 5 (`a folder of the chain cannot be made in the state folder`). Was opencode dort schreibt, liegt
  auf der Platte im Zustandsordner und endet mit der Sitzung wie bisher. Ist der Zustandsordner nicht `.opencode-sitzung`, werden die
  beiden Ordner eigene tmpfs. Die Prüfung des Textes weist ein Profil ohne einen der beiden Einhängepunkte ab (Exit 5). Prüfung:
  `the_folders_above_the_programs_of_opencode_are_binds_of_the_state_folder` (`crates/einschluss/src/profil/tests.rs`),
  `the_agent_cannot_rename_the_folders_above_the_programs_of_opencode` (`crates/einschluss/tests/starter_programm.rs`, echtes
  bwrap: beide Umbenennungen enden mit `Device or resource busy`, die Marke liegt danach im Zustandsordner).

  **Kette über den Werkzeugordnern unter dem Heim (Entscheid des Orchestrators, 10.12.2026, Option b).** Ein Programmordner darf
  unter dem Heim liegen, etwa `~/.local/bin`, `~/.cargo/bin` oder `~/.nvm/versions/node/<fassung>/bin`. Er wird wie jeder
  Programmordner an seinem Pfad nur lesend gebunden. Die Ordner zwischen dem Heim und ihm legt `bwrap` im tmpfs des Heims an,
  schreibbar; ohne Kette benennt der Agent `.local` um und legt an derselben Stelle ein eigenes `bin` mit eigenen Programmen an.
  Darum ist jeder dieser Ordner ein eigener tmpfs (Modus 0700, 64 MiB), direkt nach dem tmpfs des Heims und vor den
  Programmordnern, jeder einmal (`profil::programm_glieder`, berechnet mit `profil::kette`). Ein Programmordner direkt unter dem
  Heim ist selbst ein Einhängepunkt und hat keine Kette; ein Ordner in einem anderen Programmordner liegt unter einem nur lesenden
  Ort. **pyenv:** `~/.pyenv/shims` ruft `~/.pyenv/libexec/pyenv` auf; ein Ordner `shims` allein genügt nicht. Ein Programmordner
  von pyenv ist darum immer `~/.pyenv` als Ganzes (oder der Ordner von `PYENV_ROOT` als Ganzes), nur lesend, mit der Kette
  darüber; unter `~/.pyenv` direkt im Heim ist die Kette leer. Die Prüfung des Textes weist ein Profil ohne einen dieser
  Einhängepunkte ab (Exit 5). Prüfung: `the_folders_above_a_tool_folder_below_the_home_are_mount_points`
  (`crates/einschluss/src/profil/tests.rs`), `the_agent_cannot_rename_the_folders_above_a_tool_folder_below_the_home`
  (`crates/einschluss/tests/starter_programm.rs`, echtes bwrap: `.local` und `.local/bin` geben beim Umbenennen `EBUSY`).
  Die Anbieter-Definition:

  ```json
  {"providers": {"wb-lokal": {"baseUrl": "http://127.0.0.1:11434/v1", "api": "openai-completions",
   "apiKey": "wb-ohne-schluessel", "models": [{"id": "<modell>"}]}}}
  ```

  `baseUrl` ist immer der Gastpunkt des Modellwegs im Einschluss (E5), nie das Ziel der Route. `<modell>` ist das
  Modell des Starts; trägt die Route ein Modell, ist es nach Stufe 15 gleich diesem (Abschnitt „Lokale Route ohne Modell“;
  alt: „muss gleich `modell` der Route sein“). `apiKey` ist ein fester Text und kein Schlüssel. Dazu setzt das
  Programm `PI_OFFLINE=1` und `PI_TELEMETRY=0`. Die Feldnamen stammen aus einer vorhandenen pi-Konfiguration auf dem
  Entwicklungsrechner (gelesen, ohne Schlüssel); ein Start damit ist noch nicht gemessen (OPEN 8).
- **opencode** (Entscheid des Betreibers, 27.11.2026; feste Fassung `opencode-ai` 1.19.5, Programm `opencode-linux-x64` 1.19.5 mit
  sha256 `7df4e4136301f16589b0f30bf91a61380fca5f8ef22dd36570f5ebe1d4ec802c`; Messung im Abschnitt „opencode: Messung und Startform“).
  Unter Windows gilt dieselbe Fassung (Entscheid des Orchestrators, 13.12.2026): Programm `opencode.exe` aus dem npm-Paket
  `opencode-windows-x64` 1.19.5 mit sha256 `d7b473388cb62555970e400ce54cdfb6d6573608beea6f8fdf382cd1a698a3fa`; das Paket enthält
  nur dieses Programm und eine `package.json` (`os` `win32`, `cpu` `x64`). Grund: Die Startform mit `--model` ist für 1.19.5
  gemessen; das Programm 2.3.2 für Windows kennt die Option nicht und endet mit „Unrecognized flag: --model“ (gemessen in der VM am
  13.12.2026). Die Messungen unter Windows weiter unten liefen mit 2.3.2; jede trägt den Vermerk „mit 1.19.5 zu messen“, bis
  eine Messung mit 1.19.5 sie bestätigt oder ersetzt. Mit 1.19.5 gemessen sind bisher der Start über den Starter bis in den
  Agenten und der Cache (Abschnitt Schritt 8, Punkt 11, „Messung mit 1.19.5“). Vor jedem Start prüft der Start die Summe des
  Programms (Absatz „Summe des Programms vor jedem Start“ gleich hier; alt: „Ob der Start die Summe des Programms vor dem Start
  prüft, regelt OPEN 52.“). alt: „Für Windows nennt der Vertrag keine feste Fassung“ (stillschweigend; gelesen und gemessen wurde 2.3.2).

  **Summe des Programms vor jedem Start (Entscheid des Orchestrators, 13.12.2026; schließt OPEN 52).** Vor jedem Start von
  opencode vergleicht Schritt 8 die sha256 des Programms aus `harness.opencode` der Konfiguration mit der festen Summe der
  Plattform: unter Linux `7df4e4136301f16589b0f30bf91a61380fca5f8ef22dd36570f5ebe1d4ec802c` (`lauf::gate::OPENCODE_SHA256`), unter
  Windows `d7b473388cb62555970e400ce54cdfb6d6573608beea6f8fdf382cd1a698a3fa` (`lauf::gate::OPENCODE_WINDOWS_SHA256`). Beide Summen
  stehen im Code und nicht in der Konfiguration: Ein Admin kann das Programm nicht still tauschen. Weicht die Summe ab, fehlt das
  Programm, lässt es sich nicht lesen, ist es keine reguläre Datei oder größer als 512 MiB (`lauf::gate::OPENCODE_MAX`), endet der
  Start mit 69 `lauf.harness_fehlt` und der Ursache `schritt=8.opencode_fassung` (fail closed). Unter Linux entsteht dann kein
  Sitzungsordner; unter Windows endet der Start vor den Orten und vor jeder Datei, die Helfer enden. Gewählt ist der bestehende
  Code statt eines neuen Namens: Ohne das Programm der festen Fassung ist der Harness nicht startbar (A165). Die Kennung
  unterscheidet den Fall, und die Liste der Codes des Dienstes bleibt gleich.
  - **Linux, Nachweis über den Ort.** Der Start öffnet das Programm einmal mit `O_NOFOLLOW | O_NONBLOCK`. Auf diesem Deskriptor
    gilt die Regel des Gate-Programms (`lauf::gate::datei_gut`: reguläre Datei, kein Verweis, Besitzer root oder der eigene
    Nutzer, für Gruppe und andere nicht schreibbar, für den Besitzer ausführbar), und genau dieser Deskriptor wird gelesen
    (`ablauf::opencode_fassung_gut`). Gestartet wird über den Pfad: Den offenen Deskriptor kann der Einschluss heute nicht
    übernehmen. Gegen einen Tausch zwischen Prüfung und Start schützt darum der Ort: Nur root oder der eigene Nutzer darf die
    Datei schreiben. Ein Verweis als Programm endet jetzt mit 69; vorher folgte die Prüfung `ausfuehrbar` dem Verweis. `postinst`
    trägt den echten Pfad ein (Vertrag `paket`). Grenze: Der Ordner über dem Programm wird nicht geprüft. Wer dort schreiben darf,
    kann den Eintrag zwischen Prüfung und Start ersetzen.
  - **Windows, offener Griff.** Der Start öffnet das Programm einmal zum Lesen, ohne einem Reparse-Punkt zu folgen und mit der
    Freigabe nur Lesen (`FILE_SHARE_READ`). Auf dem Griff ist es eine reguläre Datei ohne Reparse-Punkt; die Summe kommt aus genau
    diesem Griff (`winsys::sha256_strom`, CNG im Strom). Der Griff bleibt offen, bis der Starter endet
    (`ablauf_win::sitzung::Gestartet`, Feld `opencode_programm`). Solange er offen ist, kann niemand die Datei schreiben,
    umbenennen oder löschen; der Starter startet also die geprüfte Datei. Hergeleitet aus den Regeln der Freigabe unter Windows,
    nicht gemessen: Ob der Starter das Programm neben dem offenen Griff startet und ob ein Umbenennen eines Ordners darüber
    scheitert, misst der nächste VM-Block.
  - **Kosten je Start.** Linux, gemessen am 13.12.2026 auf dem Linux-Baurechner (i5-12600K, Last 10 bis 11 auf 16 Kernen), mit dem
    Programm 1.19.5 (214386864 Byte, Seiten im Cache), je 5 Läufe: 127 bis 129 ms mit `openssl::sha::Sha256` im Strom (Puffer
    1 MiB, die Datei steht nie ganz im Speicher). openssl ist schon Abhängigkeit von `lauf` unter Linux; `Cargo.lock` bleibt gleich.
    Zum Vergleich: Die eigene sha256 des Produkts (`formate::kette::sha256_hex`) brauchte 1100 bis 1135 ms und las die Datei ganz
    in den Speicher; unter Linux wird sie für das Programm nicht genutzt. Unter macOS hat `lauf` kein openssl; dort rechnet
    `strom_summe` mit der eigenen sha256 (Nachtrag 14.12.2026, Entscheid des Orchestrators). Der Start endet unter macOS aber
    schon in Schritt 6 (Abschnitt „Plattformen in Fassung 1“), Schritt 8 läuft dort also nur in den Tests. Windows, gemessen am 14.12.2026 in der
    Windows-VM (i5-12600K, 4 Kerne, 4 GiB, Echtzeitschutz von Defender an, Last 22 bis 49 %) mit dem Programm 1.19.5 (211564424 Byte)
    und dem Lieferbau, je 5 Starts als Standardkonto: vom Start bis zum Sitzungsordner warm 280 bis 352 ms, bis zum Prozess von
    opencode warm 550,6 bis 647,1 ms (kalt 2273 ms). Die Dauer der Summe allein gibt `lauf` nicht aus. Ein Nachbau mit CNG in
    Stücken von 1 MiB brauchte 159 bis 524 ms, `Get-FileHash` 287 ms. Hergeleitet: Die Summe liegt im Abstand vom Sitzungsordner bis
    zum Prozess von opencode (warm 264 bis 295 ms), zusammen mit dem Erzeugen des Agenten.
  - **OPEN (Idee, Entscheid des Orchestrators, 14.12.2026: jetzt nicht gebaut).** Eine eigene Zeile von `lauf` mit der Dauer
    von `strom_summe` machte die Kosten der Summe je Start direkt messbar. Für den Test im Team reicht die Messung in der VM; eine
    neue Ausgabe von `lauf` ist eine Produktänderung mit Test und Vertrag.
  - **Testnaht.** Nur der Prüfbau (`cfg(test)`, Feature `pruefbau`) nimmt für seine eigenen kleinen Programme eine andere Summe aus
    dem Schlüssel `gate.opencode_sha256` (`lauf::gate::Gate::opencode_soll`). Der ausgelieferte Bau hat weder Feld noch Schlüssel und
    lehnt die Konfiguration mit dem Schlüssel als unbekannt ab. Fälle: `opencode_starts_only_with_the_program_of_its_fixed_sum` und
    `the_sum_of_a_stream_is_the_sha256_of_its_bytes_up_to_the_limit` (`crates/lauf/src/ablauf/tests.rs`),
    `opencode_starts_only_with_the_program_of_its_fixed_sum_under_windows` (`crates/lauf/src/ablauf_win/tests.rs`),
    `the_fixed_sums_of_opencode_are_those_of_the_package_and_of_the_contract` (`crates/lauf/src/gate/tests.rs`),
    `the_sum_of_opencode_is_a_key_of_the_test_build_only` (`crates/lauf/src/konfig_form/tests.rs`) und
    `sha256_strom_vektoren_stuecke_und_grenze` (`crates/winsys/src/lib.rs`, die Werte nur unter Windows).

  Vor dem exec schreibt das Programm die Konfigurationsdatei nach `<sitzungen>/<sitzung>/konfig/opencode.json`, Modus 0600; der
  Einschluss bindet sie nur lesend als `<heim>/.opencode-sitzung/config/opencode/opencode.json` ein:

  ```json
  {"autoupdate": false, "share": "disabled", "lsp": false, "formatter": false, "snapshot": false, "snapshots": false,
   "model": "wb-lokal/<modell>",
   "provider": {"wb-lokal": {"npm": "@ai-sdk/openai-compatible", "name": "wb-lokal",
    "options": {"baseURL": "http://127.0.0.1:11434/v1"},
    "models": {"<modell>": {"name": "<modell>", "tool_call": true, "options": {"reasoningEffort": "<effort>"}}}}},
   "mcp": {"such-mcp": {"type": "local", "command": ["<programme.such_mcp>"], "enabled": true}}}
  ```

  alt (bis 08.12.2026): dieselbe Datei ohne den Eintrag `mcp`. alt (bis 10.12.2026): ohne `lsp` und `formatter`. alt (zweiter Stand vom 10.12.2026): ohne
  `snapshot` und `snapshots`.

  `options` am Modell steht nur, wenn `effort` nicht `null` ist. Einen Schlüssel trägt die Datei nicht; ohne `apiKey` sendet opencode
  keinen `Authorization`-Kopf (gemessen). `baseURL` ist der Gastpunkt des Modellwegs (E5). Der Starter setzt fest und nur für `opencode`:
  `OPENCODE_DISABLE_AUTOUPDATE=1`, `OPENCODE_DISABLE_MODELS_FETCH=1`, `OPENCODE_DISABLE_LSP_DOWNLOAD=1`,
  `OPENCODE_DISABLE_PROJECT_CONFIG=1`, `OPENCODE_PURE=1`, `OPENCODE_DISABLE_CLAUDE_CODE=1`, `OPENCODE_DISABLE_EXTERNAL_SKILLS=1`,
  `OPENCODE_DB=gespraech/opencode.db`, `OPENCODE_CONFIG_CONTENT={"lsp":false,"formatter":false,"snapshot":false,"snapshots":false}` und `XDG_CONFIG_HOME`, `XDG_DATA_HOME`, `XDG_STATE_HOME`, `XDG_CACHE_HOME` als
  `<heim>/.opencode-sitzung/config`, `…/data`, `…/state` und `…/cache`. Jede dieser Variablen ist Pflicht, außer
  `OPENCODE_PURE=1`: Sie fällt nur im Lauf mit der Hülle des Gates, also wenn die Beschreibung in `daten` die Datei
  `/etc/opencode/opencode.json` trägt; dort ist sie verboten (Exit 5). `OPENCODE_DISABLE_PROJECT_CONFIG=1` bleibt in jedem Lauf
  Pflicht (Entscheid des Orchestrators, 04.12.2026; Abschnitt „Datendateien, Wurzel von copilot und nur lesende Wurzel“;
  alt: „`OPENCODE_PURE=1` immer“).

  **Kein Snapshot (Entscheid des Orchestrators, 10.12.2026).** Der Snapshot von opencode ruft git über den Arbeitsordner auf (`git add`
  und andere mit eigenem Git-Ordner unter `$XDG_DATA_HOME/opencode/snapshot`). Ein Programm aus einer Einstellung von git (etwa
  `filter.<name>.clean` mit `.gitattributes`) liefe dann ohne die Shell des Agenten. Beide Schichten mit Inhalt (`OPENCODE_CONFIG_CONTENT`
  und die nur lesbare Datei) tragen darum `"snapshot":false` und `"snapshots":false`. Gelesen: opencode 1.19.5 schaltet den Snapshot
  mit `snapshot` aus (`(yield*r.get()).snapshot!==!1`, dazu prüft sein neuer Snapshot `snapshots`), 2.3.2 mit `snapshots`
  (`opencode.config.snapshot` setzt `enabled`). Gemessen (Wegwerf-Heim, `debug config`): beide Fassungen nehmen beide Namen ohne Fehler
  an; 1.19.5 löst sie zu `"snapshot": false` auf, 2.3.2 zu `"snapshots": false`; ohne die Schlüssel steht keiner. Ob danach kein git
  mehr läuft, ist nicht gemessen (braucht einen Lauf mit Modell). Die Abfragen des Projekts (`git rev-parse` und andere) bleiben; sie
  laufen nach dem Bau der Werkzeug-Zelle über git in ihr; ohne Entscheidung des Gate bleiben sie eine Grenze im Vertrag
  `gate`, Abschnitt 13a.8. Fall: `opencode_starts_no_language_server_and_no_formatter`
  (`crates/einschluss/src/profil/tests.rs`), die Erwartungen von `opencode_konfig` (`crates/lauf/src/harness/tests.rs`).

  **Kein Sprachserver und kein Formatierer (Entscheid des Orchestrators, 10.12.2026).** Ein Sprachserver oder Formatierer aus der
  Konfiguration startet ein Programm ohne die Shell des Agenten, auch eines aus dem Arbeitsordner (`node_modules/.bin`). Drei Schichten
  schalten beide ab: `OPENCODE_DISABLE_PROJECT_CONFIG=1`, `OPENCODE_CONFIG_CONTENT={"lsp":false,"formatter":false}` und `"lsp": false,
  "formatter": false` in der nur lesbaren Konfigurationsdatei. Unter Windows trägt `OPENCODE_CONFIG_CONTENT` die ganze Konfiguration
  mit denselben zwei Einträgen. Gemessen (10.12.2026, Wegwerf-Heim, `opencode debug config`, Projekt mit `opencode.json` und
  `.opencode/opencode.json`, die je einen eigenen Befehl als `lsp` und `formatter` nennen):
  - 1.19.5 und 2.3.2 (Linux-Bau): Mit dem Projektschalter fehlen die Befehle des Projekts. Ohne ihn und mit `OPENCODE_CONFIG_CONTENT`
    sind beide `false`, weil opencode den Inhalt nach dem Projekt liest. Gegenprobe ohne Schalter und ohne Inhalt: die Befehle des
    Projekts stehen in der Konfiguration, auch wenn die Datei unter `XDG_CONFIG_HOME` beide auf `false` setzt; sie steht vor dem Projekt.
  - Gelesen im Programmtext von 1.19.5 und 2.3.2: Ohne Eintrag startet kein Sprachserver und kein Formatierer („all LSPs are
    disabled“, „all formatters are disabled“). Im Windows-Bau 2.3.2 liest `Config.load` in dieser Reihenfolge: global,
    `OPENCODE_CONFIG`, Ordner, Projekt, `OPENCODE_CONFIG_CONTENT`, Systemordner. Unter Windows nicht gemessen; mit 1.19.5 zu
    messen (die Windows-Fassung ist seit dem 13.12.2026 1.19.5).
  - Die Datei unter `XDG_CONFIG_HOME` hält allein nicht gegen das Projekt; sie wirkt gegen die Orte vor ihr. Die Schichten 1 und 2
    halten je allein.
  - `OPENCODE_CONFIG_CONTENT` steht nicht in `umgebung_verboten` des Gates (Vertrag `gate`, 13a.3): Der Starter setzt die Variable
    selbst. Der Agent ändert sie für opencode nicht, weil der Einschluss die Umgebung mit `--clearenv` leert, nur Namen der
    Positivliste setzt und die Textprüfung für diese Variable genau den Pflichtwert annimmt (Exit 5 sonst).

  **Suche der Sitzung als einziger MCP-Server (Entscheid des Orchestrators, 08.12.2026; schließt OPEN 40).** Der Eintrag `mcp` nennt
  genau einen Server: `such-mcp`, lokal, mit dem Programm `programme.such_mcp` aus `lauf.json` ohne Argumente, wie bei `copilot`
  (`harness::opencode_konfig` und `datei_text` in `crates/lauf/src/harness.rs`). opencode nennt sein Werkzeug `such-mcp_brain_suche`
  und fragt vor einem Aufruf nicht zurück (gemessen mit 1.19.5). Fragte es doch, gilt fail closed: ohne Antwort kein Aufruf. Der Eintrag
  enthält weder den Gastpunkt `http://127.0.0.1:11434/v1` noch `baseURL`; die Form unter Windows findet beide darum weiter genau einmal.
  Unter Windows trägt die Konfiguration in `OPENCODE_CONFIG_CONTENT` denselben Eintrag mit `command: [<such-mcp.exe>, "--socket",
  <Pipe der Sitzung>]` (Absatz „Programm der Wissenssuche unter Windows“ bei Schritt 8; `harness::opencode_konfig_befehl`,
  `ablauf_win::uebergabe::such_befehl` und `opencode_konfig`). alt: „Unter Windows trägt die Konfiguration den Eintrag noch
  nicht.“ Fälle: `opencode_gets_the_search_as_its_only_mcp_server`
  (`crates/lauf/src/harness/tests.rs`, Datei byte-genau),
  `the_entry_of_the_search_keeps_the_base_address_and_its_entry_exactly_once` (`crates/lauf/src/ablauf_win/uebergabe/tests.rs`),
  `a_new_start_of_opencode_keeps_its_conversation_without_a_key_and_its_file_with_the_model` (`crates/lauf/src/ablauf/tests.rs`).

  **Kein zweiter Server mit dem Namen `such-mcp` (Entscheid des Orchestrators, 08.12.2026).** Der Server muss der aus dieser Datei
  sein; ein anderer Server mit dem Namen `such-mcp` darf ihn nie ersetzen. Das Gate sieht nur den Namen `such-mcp_brain_suche`, darum
  sichert der Start die Herkunft. Zwei Orte lesen opencode 1.19.5 außer dieser Datei, und je einer hat seine Maßnahme:

  | Ort | Maßnahme | Fall der Maßnahme | gemessene Gegenprobe |
  |---|---|---|---|
  | `opencode.json`, `opencode.jsonc` und `.opencode/opencode.json` im Arbeitsordner | `OPENCODE_DISABLE_PROJECT_CONFIG=1`, Pflicht in jedem Profil von `opencode` | `opencode_gets_its_fixed_variables_its_folders_its_file_and_its_conversation` (`crates/einschluss/src/profil/tests.rs`); Messung `arbeit-mass-huelle` | `arbeit-ohne-schalter-huelle` |
  | `<heim>/.opencode/opencode.json` (wirkt auch mit `OPENCODE_DISABLE_PROJECT_CONFIG=1`) | `<heim>/.opencode` ist ein tmpfs mit Modus 0500, darin nur der Verweis `.gitignore` auf `/dev/null`, gleich nach dem tmpfs des Heims nur lesend eingehängt (`--perms 0500 --tmpfs <heim>/.opencode --symlink /dev/null <heim>/.opencode/.gitignore --remount-ro <heim>/.opencode`); Pflicht nur und immer im Profil von `opencode`, sonst Exit 5 | `opencode_gets_a_read_only_dot_opencode_with_only_its_link_right_after_the_home`, `the_check_of_the_text_wants_the_read_only_dot_opencode_of_opencode` (`crates/einschluss/src/profil/tests.rs`); Vertragsfall `aufruf-heim-opencode`; Messung `heim-mass-huelle`, `heim-mass-rein` | `heim-basis-huelle`, `heim-basis-rein` |

  `<heim>/.opencode`: Kein Prozess der Sitzung kann dort eine Datei anlegen. Als Einhängepunkt lässt sich der Ordner weder löschen
  noch umbenennen. Den Verweis `.gitignore` braucht opencode: Es schreibt `.gitignore` in jeden Einstellungsordner ohne diese Datei
  und endet in einem leeren, nur lesenden Ordner mit `Unexpected error` (`FileSystem.writeFile`, gemessen). Kein anderes Wort des
  Profils nennt den Ordner oder einen Pfad darunter, sonst Exit 5. Die Messung steht im
  Abschnitt „opencode: Messung und Startform“, Absatz „Zweiter Server `such-mcp` (08.12.2026)“.

  **Unter Windows (Entscheid des Orchestrators, 09.12.2026).** opencode läuft dort ohne Einhängepunkte im AppContainer. Sein Heim ist
  `USERPROFILE`, der Ordner des Containers (`ablauf_win::uebergabe::umgebung`). Diesen Ordner kann die Sitzung beschreiben: Windows
  gibt einem AppContainer volle Rechte auf seinen eigenen Ordner, und opencode schreibt dort `.local`, `.cache` und `.config`
  (gemessen, Vertrag `windows-einschluss`, Nachtrag „Vorprobe V1“, Punkt 4). Der Ordner bleibt von Start zu Start desselben
  Projekts bestehen, denn das Projekt behält seine SID (Vertrag `such-socket/windows`, Abschnitt 3). Je Ort gilt:

  | Ort | Maßnahme unter Windows | Fall der Maßnahme | Gegenprobe |
  |---|---|---|---|
  | `opencode.json`, `opencode.jsonc` und `.opencode\opencode.json` im Arbeitsordner | `OPENCODE_DISABLE_PROJECT_CONFIG=1` in der Umgebung des Agenten, derselbe Schalter wie unter Unix | `opencode_reads_no_configuration_of_the_working_folder` (`crates/lauf/src/ablauf_win/uebergabe/tests.rs`), `opencode_gets_the_search_of_the_session_with_its_pipe_as_its_only_mcp_server` (`crates/lauf/src/ablauf_win/tests.rs`) | gemessen mit opencode 2.3.2, VM-Fall `win-arbeit-ohne-schalter`: Ohne Schalter lädt opencode die Projektdatei, ihr zweiter Server startet. Der Eintrag `such-mcp` kommt aber aus `OPENCODE_CONFIG_CONTENT`. Die Gegenprobe ist in dieser Fassung nicht rot (Absatz „Messung in der Windows-VM“). alt: „vorbereitet, nicht gemessen: VM-Fall `win-arbeit-ohne-schalter`“ |
  | `<Ordner des Containers>\.opencode` | Prüfung vor dem Start in Schritt 8: Steht dort irgendein Eintrag oder lässt er sich nicht lesen, endet ein Start von `opencode` mit 69, `lauf.einschluss_fehlt`, nach den Orten und vor dem Starter; die Helfer enden (`ablauf_win::sitzung::opencode_heim_pruefen`, `SitzungSystem::eintrag_da` ohne Folgen eines Verweises; nur „fehlt“ gilt als frei) | `an_entry_at_dot_opencode_in_the_folder_of_the_container_ends_an_opencode_start` (`crates/lauf/src/ablauf_win/tests.rs`) | gemessen mit opencode 2.3.2: Im VM-Fall `win-heim-basis` lädt opencode `<Ordner des Containers>\.opencode\opencode.json` nicht, kein fremder Server startet; die Gegenprobe ist in dieser Fassung nicht rot. `win-heim-mass` ist auf der Ebene der Funktion gemessen (`vm_such_mcp_only_a_missing_dot_opencode_is_free` in `crates/lauf/src/sys/windows/tests_vm.rs` grün in der VM), ein ganzer Start mit 69 nicht. alt: „vorbereitet, nicht gemessen: VM-Fälle `win-heim-mass` (69) und `win-heim-basis` (ohne Prüfung gewinnt der fremde Server)“ |

  **Messung in der Windows-VM (opencode 2.3.2, `@opencode/cli-windows-x64`; mit 1.19.5 zu messen).** Die Windows-Fassung des
  Produkts ist seit dem 13.12.2026 1.19.5 (Abschnitt opencode oben). Alles in diesem Absatz und in der Tabelle davor, was „gemessen
  mit opencode 2.3.2“ heißt, gilt für 1.19.5 erst nach einer eigenen Messung; bis dahin ist es für die Produktfassung hergeleitet.
  Gemessen in einem Wegwerf-Klon der Windows-VM mit
  einer Attrappe des Programms der Wissenssuche und einer Attrappe des Modells, `opencode run` mit der Konfiguration aus
  `ablauf_win::uebergabe::opencode_konfig`:
  - Für `such-mcp` startet in jeder Lage genau das Programm aus `OPENCODE_CONFIG_CONTENT`, mit `--socket \\.\pipe\wb-such-<32 Hex>`
    am Ende. Das gilt mit und ohne `OPENCODE_DISABLE_PROJECT_CONFIG=1` und mit einer globalen Datei: Der Inhalt hat in dieser
    Fassung Vorrang vor Projekt- und globaler Datei mit einem Server gleichen Namens. Ein Server anderen Namens aus diesen Dateien
    startet zusätzlich, ohne Schalter aus der Projektdatei, immer aus der globalen Datei.
  - `<Ordner des Containers>\.opencode\opencode.json` lädt diese Fassung nicht. Ein Lauf legt im Heim kein `.opencode` an.
  - Code Mode: opencode 2.3.2 gibt dem Modell MCP-Werkzeuge nicht als eigene Werkzeuge. Das Modell erreicht sie nur über das
    Werkzeug `execute` (Parameter `code`, JavaScript). Der Katalog steht in den Anweisungen an das Modell, für die Suche als
    `tools["such-mcp"].brain_suche({ query: string, k?: number })`. Ein Ruf über `execute` kam als `tools/call` mit dem Namen
    `brain_suche` beim Programm der Sitzung an. `opencode run` lief ohne Eingabe, schrieb keine Zeile zu Rechten und fragte nicht
    zurück.
  - Zu Grenze 3 unten (VM-Fall `win-ntfs-umbenennen`): Ein Prozess im AppContainer benannte `<Ordner des Containers>\.opencode`
    mit `os.rename` um, obwohl die Zugriffsliste dem Container nur `(OI)(CI)(RX)` gab, der Person `(OI)(CI)(F)`, ohne Vererbung,
    dazu das geerbte Low-Label. Die Kontrolle, ein ungeschützter Ordner auf demselben Weg, wurde ebenfalls umbenannt. Die
    hergeleitete Grenze ist damit gemessen.
  - Zu Grenze 4 unten (VM-Fall `win-global-fremd`): Die globale Datei wird geladen, ihr zweiter Server startet, der Eintrag
    `such-mcp` bleibt der aus `OPENCODE_CONFIG_CONTENT`.
  - Die Maßnahmen oben bleiben trotzdem Pflicht: Sie schützen auch Fassungen, die anders laden. Unter Unix gewann mit opencode
    1.19.5 ohne Schalter der fremde Server (Abschnitt „opencode: Messung und Startform“). Unter Windows legt der Vertrag keine
    Fassung von opencode fest.

  Grenzen der Prüfung (hergeleitet, nicht gemessen):
  1. **Zweites opencode des Agenten.** Mit seinem Werkzeug `shell` kann der Agent eine Datei unter `.opencode` anlegen und ein
     zweites `opencode.exe` aus einem Programmordner im `PATH` starten (`crates/lauf/src/ablauf_win/uebergabe.rs`, `umgebung`,
     `PATH`). Dieses liest die Datei. Es erbt die Umgebung des Agenten, und der Agent könnte dort `OPENCODE_CONFIG_CONTENT` ohnehin
     selbst setzen. Das ist dieselbe Grenze wie unter Unix (Ergebnis der Spur zu `<heim>/.opencode`); ein umgelenkter Server
     erreicht nur die Pipe seiner eigenen Sitzung (Vertrag 4, Vertrag `such-socket/windows`, Abschnitte 3 und 4).
  2. **Zwei gleichzeitige Starts desselben Projekts.** Legt der Agent von Start A die Datei zwischen der Prüfung von Start B und dem
     Lesen durch opencode in B an, wirkt sie in B. A hat dieselbe SID und denselben Ordner wie B, gewinnt also kein neues Recht, nur
     ein kurzes Fenster (OPEN 48).
  3. **Kein Ordner ohne Schreibrecht.** Ein vorab angelegtes `.opencode` mit geschützter Zugriffsliste hielte nicht: Mit vollen
     Rechten auf seinen Ordner hat der Container auch `FILE_DELETE_CHILD` und könnte den Unterordner umbenennen oder löschen
     (hergeleitet aus den Regeln von NTFS, nicht gemessen; Prüfpunkt der VM-Messung `win-ntfs-umbenennen`).
  4. **Globale Einstellungen.** opencode liest auch `<Ordner des Containers>\.config\opencode\opencode.json`. Nach dem Ladeweg von
     opencode 1.19.5 kommt diese Datei vor `OPENCODE_CONFIG_CONTENT`; der Eintrag `such-mcp` der Konfiguration überschreibt darum
     `type` und `command` eines fremden Eintrags (hergeleitet, für die Fassung unter Windows nicht gemessen; VM-Fall
     `win-global-fremd`). Plugins aus diesem Ordner sind nicht Gegenstand dieser Maßnahme. Seit dem 10.12.2026 liest opencode diesen
     Ordner nicht mehr: `XDG_CONFIG_HOME` zeigt auf `konfig` (Absatz „Konfigurationsorte“). alt: ohne diesen Satz.

  **Konfigurationsorte (Entscheid des Orchestrators, 10.12.2026).** Ein Konfigurationsort ist ein Ort, aus dem ein Harness ausführbare
  Konfiguration lädt (Plugin, Erweiterung, Programm, Shell-Präfix) und den der Agent beschreiben könnte. Der Start macht jeden solchen
  Ort nur lesbar oder schaltet ihn ab. Die Orte stehen je Harness und System in `harness::Konfigschutz` (`crates/lauf/src/harness.rs`:
  `konfigschutz` für Windows, `konfigschutz_unix` für Unix); unter Unix nennt der Einschluss die nur lesbaren Ordner in
  `einschluss::KONFIG_MASKEN`, und ein Test hält beide gleich (`the_protection_under_unix_names_the_places_of_the_enclosure`).

  | Harness, System | Ort | Maßnahme | Fall der Maßnahme | Gegenprobe |
  |---|---|---|---|---|
  | opencode, Unix | `$XDG_CONFIG_HOME/opencode` = `<heim>/.opencode-sitzung/config/opencode` (Plugins, `opencode.json`, `config`) | `<heim>/.opencode-sitzung/config` ist ein tmpfs mit Modus 0500 (`--perms 0500 --tmpfs`), darin nur lesend `opencode/opencode.json`, mit der Hülle `opencode/package-lock.json` und `opencode/node_modules/`, und der Verweis `opencode/.gitignore` auf `/dev/null`; danach `--remount-ro`. Die Textprüfung verlangt genau ein solches tmpfs mit `--perms 0500` und ein späteres `--remount-ro`, kein Wort darunter außerhalb dieses Teils und keine spätere Einhängung über einem Elternordner, sonst Exit 5 | `opencode_gets_its_folder_of_configuration_read_only_with_its_four_entries_before_the_remount`, `the_check_of_the_text_wants_each_read_only_folder_of_configuration` (`crates/einschluss/src/profil/tests.rs`); Messung K-O1 mit bwrap 0.12 in der Reihenfolge des Profils: die vier Einträge stehen, danach lässt sich in `config`, `opencode` und `node_modules` nichts anlegen, `package-lock.json` weder löschen noch `opencode.json` überschreiben, `opencode` nicht umbenennen | gemessen: mit Modus 0700 und ohne `--remount-ro` legt der Agent `opencode/plugin` an |
  | pi, Unix | `<heim>/.pi/agent/settings.json` (`shellCommandPrefix`, `shellPath`) | leere Datei `{}` aus `konfig`, nur lesend gebunden (`einschluss::PI_EINSTELLUNGEN_ZIEL`, `harness::PI_KONFIGSCHUTZ_UNIX`); dazu prüft die Hülle in Fassung 4 vor jedem `bash` die Einstellungen, die pi hält, auch die des Arbeitsordners (Vertrag `gate`, Abschnitt 9) | `pi_gets_the_mcp_file_of_the_search_read_only_beside_its_provider_file` (`crates/lauf/src/ablauf/tests.rs`); `test_the_shell_of_pi_blocks_bash_while_the_settings_name_a_shell` (`rust/paket/test_bau.py`); Messung K-P1/K-P2 mit 1.6.1 und 1.7.0 (`SettingsManager` von pi, Datei nur lesend gebunden): ein Wechsel des Modells wirft nicht, gilt im Speicher, das Schreiben endet mit `EROFS`, die Datei bleibt `{}` | `test_a_shell_without_the_check_of_the_settings_is_caught`; gemessen: mit schreibbarer Datei steht das Modell danach in ihr |
  | pi, Unix | `<heim>/.pi/agent/auth.json` (ein Schlüssel, der mit `!` beginnt, läuft als Befehl der Shell, sobald pi ihn braucht; die Datei geht `models.json` vor) | leere Datei `{}` aus `konfig`, nur lesend gebunden (`einschluss::PI_SCHLUESSEL_ZIEL`, `harness::PI_KONFIGSCHUTZ_UNIX`); pi startet mit ihr (gemessen mit 1.6.1 und 1.7.0) | `pi_gets_the_mcp_file_of_the_search_read_only_beside_its_provider_file` (`crates/lauf/src/ablauf/tests.rs`), `the_places_of_the_read_only_folders_of_configuration_are_these`, `pi_gets_an_empty_read_only_folder_of_programs_after_its_state_folder` (`crates/einschluss/src/profil/tests.rs`) | gemessen mit 1.6.1 und 1.7.0 im Wegwerf-Heim, auch mit `--no-extensions`: `"key":"!touch <marke>"` legt die Marke an |
  | pi, Unix | `<heim>/.pi/agent/bin` (pi nimmt `rg` und `fd` dort vor `PATH` und stellt den Ordner `PATH` voran) | tmpfs mit Modus 0500, leer, nach dem Zustandsordner, dann `--remount-ro` (`einschluss::PI_PROGRAMMORDNER`) | `pi_gets_an_empty_read_only_folder_of_programs_after_its_state_folder`; Messung K-P4 mit bwrap 0.12, 1.6.1 und 1.7.0: der Agent kann kein `rg` in `bin` ablegen, `getToolPath("rg")` gibt `rg` aus `PATH` | gemessen: mit schreibbarem `bin` gibt `getToolPath` das `rg` des Agenten, und es läuft |
  | opencode, Unix | `$XDG_CACHE_HOME/opencode/bin` = `<heim>/.opencode-sitzung/cache/opencode/bin` (opencode 1.19.5 und 2.3.2 nehmen `rg` für die Werkzeuge `grep` und `glob` zuerst aus `PATH`, dann von dort; gelesen im Programmtext) | tmpfs mit Modus 0500, leer, nach dem Zustandsordner, dann `--remount-ro` (`einschluss::OPENCODE_PROGRAMMORDNER`); ohne `rg` im `PATH` lädt opencode es aus dem Netz nach, aber erst beim ersten Aufruf von `grep` oder `glob`, nicht beim Start (der Pfad ist ein verzögert berechneter Wert, `filepath`, gelesen in 1.19.5). Das Nachladen scheitert: Jedes Profil hat `--unshare-net`, nur `lo` ist erreichbar; käme die Datei doch an, endete das Schreiben in `bin` mit `Read-only file system`. Der Start läuft weiter, nur das Werkzeug meldet einen Fehler (hergeleitet aus dem Programmtext, nicht gemessen) | `opencode_gets_an_empty_read_only_folder_of_programs_after_its_state_folder`, `the_check_of_the_text_wants_each_read_only_folder_of_configuration` (`crates/einschluss/src/profil/tests.rs`); die Maske selbst wie K-P4 gemessen | hergeleitet wie K-P4, für opencode nicht gemessen |
  | opencode, Windows | `<Ordner des Containers>\.config\opencode` (ohne `XDG_CONFIG_HOME`) | `XDG_CONFIG_HOME` = `konfig`; darin legt der Start `opencode\`, `opencode\node_modules\`, `opencode\package-lock.json` und eine leere `opencode\.gitignore` an, je mit dem Container als einzigem Leser, und räumt sie nach dem Starter (`harness::OPENCODE_KONFIGSCHUTZ`, `ablauf_win::sitzung::harnessordner_anlegen`) | `opencode_gets_its_folder_of_configuration_read_only_outside_the_container` (`crates/lauf/src/ablauf_win/tests.rs`), `opencode_reads_its_configuration_only_from_konfig`, `the_environment_of_opencode_carries_its_configuration_and_no_update` (`crates/lauf/src/ablauf_win/uebergabe/tests.rs`) | VM-Fall K-O3 (vorbereitet, nicht gemessen) |
  | pi, Windows | `konfig\settings.json`, `konfig\bin` | `konfig` ist für den Container ganz nur lesbar (Schritt 8, Punkt 4); dazu die Hülle in Fassung 4 | wie Schritt 8 | VM-Block |

  Die übrigen Orte unter `<heim>/.pi/agent` von pi 1.6.1 und 1.7.0 (gelesen in `dist/config.js`, `core/resource-loader.js`,
  `core/package-manager.js`, `migrations.js`; gemessen im Wegwerf-Heim mit einer Marke je Ort):
  - `extensions/`, Erweiterungen aus `packages` und `extensions` in `settings.json`, Pakete unter `npm/` und `git/`: Code. Die Option
    `--no-extensions` (Linux und Windows, `gate::pi_optionen`) lässt jede davon aus; gemessen: keine Marke mit der Option, mit
    abgelegter Erweiterung und mit einem Paket aus `settings.json` eine Marke ohne sie. Dasselbe gilt für `.pi/extensions/` und
    `.pi/settings.json` im Arbeitsordner (gemessen, keine Marke).
  - `models.json` und `mcp.json`: ein Schlüssel mit `!` und der Befehl eines Servers laufen als Programm; beide sind feste Dateien
    (`einschluss::DATEI_ZIELE`), gemessen für `models.json` (Marke).
  - `tools/`: Nur der Umzug alter Fassungen liest den Ordner und verschiebt `rg` und `fd` nach `bin`; mit nur lesbarem `bin` bleibt
    die Datei liegen und läuft nicht (gemessen).
  - `skills/`, `prompts/`, `themes/`, `SYSTEM.md`, `APPEND_SYSTEM.md`, `keybindings.json`: nur Daten. pi liest sie als Text in
    den Prompt oder die Oberfläche. Die lesenden Module (`core/skills.js`, `core/prompt-templates.js`, `core/resource-loader.js`,
    `core/keybindings.js`, `modes/interactive/theme/theme.js`) laden kein `child_process` (gelesen in beiden Fassungen). Sie
    bleiben offen.
  - `models-store.json`, `sessions/`, `crashes.json`, das Protokoll: Daten, die pi selbst schreibt (hergeleitet aus dem Code).
  Unter Windows ist `PI_CODING_AGENT_DIR` = `konfig` (`ablauf_win::uebergabe::umgebung`), und `konfig` ist für den Container
  ganz nur lesbar; dort gilt jeder dieser Orte als geschlossen. Ob pi ohne eigene `auth.json` in einem nur lesbaren Ordner
  startet, misst der VM-Block zu K1.

  Offen unter Windows: opencode 2.3.2 nimmt `rg.exe` zuerst aus `PATH`, dann aus `<Ordner des Containers>\.cache\opencode\bin`
  (gelesen im Windows-Bau; `XDG_CACHE_HOME` fehlt dort; mit 1.19.5 zu messen). Der Ordner ist schreibbar und bleibt von Start zu Start. Eine Maßnahme ist
  noch nicht entschieden; der Fall gehört in den VM-Block.

  **Wege zu einem Programm ohne Shell (Vorgabe des Orchestrators, 10.12.2026).** Jede Zeile ist ein Weg, auf dem `pi` oder
  `opencode` ein Programm aus einer Konfiguration startet, die der Agent schreiben kann, ohne dass das Gate einen Aufruf eines
  Werkzeugs sieht. Ein Weg, den der Start nicht schließt, steht als Grenze im Vertrag `gate`, Abschnitt 13a.8. „Gemessen“ heißt:
  im Wegwerf-Heim mit einer Marke je Fall; „hergeleitet“ heißt: nur im Programmtext gelesen. Fassungen: pi 1.6.1 und 1.7.0,
  opencode 1.19.5 (Linux) und 2.3.2 (Windows; die Windows-Fassung ist seit dem 13.12.2026 1.19.5, die Windows-Zeilen sind mit
  1.19.5 zu messen).

  `pi`:

  | Weg | Quelle | Schutz | Fall mit Gegenprobe |
  |---|---|---|---|
  | Erweiterungen (Code im Prozess von pi): `extensions/`, Einträge `extensions` und `packages` in `settings.json`, Pakete unter `npm/` und `git/` | Heim `<agent-dir>`; Arbeitsordner `.pi/extensions/`, `.pi/settings.json` | Schalter `--no-extensions` (Linux und Windows, `gate::pi_optionen`); für den Arbeitsordner zusätzlich `--no-approve` | gemessen: mit dem Schalter keine Marke (Heim, `settings.json`, Paket, Arbeitsordner); Gegenprobe gemessen: ohne ihn legen Erweiterung und Paket die Marke an |
  | MCP über stdio: `command` eines Servers | Heim `<agent-dir>/mcp.json`; Arbeitsordner `.pi/mcp.json` | Linux: feste Datei, nur lesend gebunden (`einschluss::DATEI_ZIELE`); Windows: `konfig` ist für den Container nur lesbar; Arbeitsordner: `--no-approve` | `pi_gets_the_mcp_file_of_the_search_read_only_beside_its_provider_file`; gemessen mit 1.7.0 und 1.8.0: ohne `--no-approve` ersetzt der Server aus `.pi/mcp.json` den der Sitzung (Kommentar zu `gate::PI_OHNE_VERTRAUEN`) |
  | Shell und Präfix des Werkzeugs `bash`: `shellPath`, `shellCommandPrefix` | Heim `<agent-dir>/settings.json`; Arbeitsordner `.pi/settings.json` | Linux: `{}` nur lesend gebunden; Windows: `konfig` nur lesbar; Arbeitsordner: `--no-approve`; dazu sperrt die Hülle in Fassung 4 `bash`, solange `getSettings()` einen der beiden Schlüssel nennt | `test_the_shell_of_pi_blocks_bash_while_the_settings_name_a_shell`, gemessen K-P1/K-P2; Gegenprobe `test_a_shell_without_the_check_of_the_settings_is_caught` (10 Proben rot), gemessen: schreibbare Datei nimmt das Modell auf |
  | Befehl mit `!` in einem Schlüssel oder Header (`apiKey`, `headers`, `key` in `auth.json`) | Heim `<agent-dir>/models.json`, `<agent-dir>/auth.json` | Linux: beide feste Dateien nur lesend, `auth.json` = `{}` (`einschluss::PI_SCHLUESSEL_ZIEL`); Windows: `konfig` nur lesbar, `auth.json` fehlt und ist nicht anlegbar | gemessen: `auth.json` = `{}` nur lesbar, pi startet, keine Marke; Gegenprobe gemessen: `"key":"!touch <marke>"` und `"apiKey":"!touch <marke>"` legen die Marke an, auch mit `--no-extensions` |
  | Hilfsprogramme `rg` und `fd` (vor `PATH`, Ordner im `PATH` von `bash`) | Heim `<agent-dir>/bin` (alte Fassungen: `tools/`, beim Start nach `bin` verschoben) | Linux: leerer, nur lesbarer Einhängepunkt (`einschluss::PI_PROGRAMMORDNER`); Windows: `bin` liegt im nur lesbaren `konfig` | gemessen K-P4: kein `rg` ablegbar, `getToolPath` nimmt `rg` aus `PATH`; Gegenprobe gemessen: schreibbares `bin`, das `rg` des Agenten läuft; `tools/rg` bleibt bei nur lesbarem `bin` liegen (gemessen) |
  | Preload und `.env` von Bun (nur Windows, pi läuft dort unter Bun) | Arbeitsordner, Heim, `XDG_CONFIG_HOME` | `--config=<konfig>\bunfig.toml`, `--no-env-file`, `XDG_CONFIG_HOME` = `konfig` (Schritt 8, Punkt 8) | Einheitsfälle von Schritt 8; Wirkung im VM-Block, bis dahin hergeleitet |
  | Git Bash unter Windows (`git var GIT_SHELL_PATH` über `git` im `PATH`) | Umgebung `PATH` | `PATH` nennt nur die Programmordner und `System32`; kein Programm aus dem Arbeitsordner (Schritt 8) | hergeleitet; VM-Block |
  | Umgebung des Harness (`PI_CODING_AGENT_DIR`, `NODE_OPTIONS` und andere) | Umgebung | Linux: `--clearenv` mit Erlaubnisliste und festen Werten; Windows: feste Umgebung des Starters; `PI_CODING_AGENT_DIR` steht nicht in `umgebung_verboten` des Gate, weil der Starter unter Windows es setzt; ein geerbter Wert kommt auf keiner Plattform an (Linux: `the_environment_is_cleared_and_set_again` in `crates/einschluss/tests/aussen.rs`; Windows: `no_inherited_value_of_the_folder_of_pi_reaches_the_starter` in `crates/lauf/src/ablauf_win/uebergabe/tests.rs`, je mit Gegenprobe) | Fälle der Erlaubnisliste (`crates/einschluss/src/profil/tests.rs`); Gegenprobe dort: eine fremde Variable gibt Exit 5 |
  | `git` der Fußzeile (interaktiv: `git --no-optional-locks symbolic-ref --quiet --short HEAD`) | Arbeitsordner `.git/config`; Heim `~/.gitconfig` der Zelle | keiner nötig: `symbolic-ref` ruft weder Filter noch Pager noch `fsmonitor` | hergeleitet (`core/footer-data-provider.js`) |
  | kein Weg: `skills/`, `prompts/`, `themes/`, `SYSTEM.md`, `APPEND_SYSTEM.md`, `keybindings.json` | Heim `<agent-dir>` | keiner nötig: nur Text für Prompt und Oberfläche | hergeleitet: die lesenden Module laden kein `child_process` |

  `opencode`:

  | Weg | Quelle | Schutz | Fall mit Gegenprobe |
  |---|---|---|---|
  | Plugins (Code im Prozess von opencode): Eintrag `plugin`, Ordner `plugin/` und `plugins/`, `node_modules` | Heim `$XDG_CONFIG_HOME/opencode`, `<heim>/.opencode`; Arbeitsordner `opencode.json`, `opencode.jsonc`, `.opencode/`; Umgebung `OPENCODE_CONFIG`, `OPENCODE_CONFIG_DIR` | Linux: Maske des Konfigordners (vier Einträge, `--remount-ro`), Maske `<heim>/.opencode`; Windows: `XDG_CONFIG_HOME` = `konfig` mit vier nur lesbaren Einträgen, Prüfung von `<Ordner des Containers>\.opencode`; Arbeitsordner: `OPENCODE_DISABLE_PROJECT_CONFIG=1`; Umgebung: Erlaubnisliste, dazu `umgebung_verboten` des Gate (folgt) | gemessen K-O1 und `heim-mass-huelle`; Gegenproben gemessen: schreibbarer Konfigordner, `heim-basis-huelle`, `arbeit-ohne-schalter-huelle`; Windows: K-O3 im VM-Block |
  | MCP über stdio: `command` eines Eintrags `mcp` | dieselben Quellen wie Plugins | dieselben Schutzmittel; die Datei von lauf ist nur lesbar, `OPENCODE_CONFIG_CONTENT` kommt nach der Konfiguration des Arbeitsordners | Fälle zum zweiten Server `such-mcp` (Absatz oben); gemessen `heim-mass-*`, Gegenprobe `heim-basis-*` |
  | Sprachserver (`lsp`) | dieselben Quellen wie Plugins | drei Schichten: `OPENCODE_DISABLE_PROJECT_CONFIG=1`, `OPENCODE_CONFIG_CONTENT` mit `"lsp":false`, die nur lesbare Datei mit `"lsp":false` (Absatz „Kein Sprachserver und kein Formatierer“) | gemessen mit 1.19.5 und 2.3.2 (`debug config`): Schicht 1 allein und Schicht 2 allein halten, Schicht 3 allein nicht; Gegenprobe gemessen: ohne alle drei steht der Befehl des Projekts in der Konfiguration |
  | Formatierer (`formatter`) | dieselben Quellen wie Plugins | dieselben drei Schichten mit `"formatter":false` | wie beim Sprachserver |
  | Befehle und Agenten mit `!`-Einschub (Einträge `command`, Ordner `command/`, `agent/`) | dieselben Quellen wie Plugins | dieselben Schutzmittel wie bei Plugins; die Datei von lauf nennt keinen Befehl | hergeleitet (opencode meldet `Shell interpolation failed for`); kein eigener Fall |
  | Hilfsprogramm `rg` (Werkzeuge `grep` und `glob`; zuerst `PATH`) | Linux: `<heim>/.opencode-sitzung/cache/opencode/bin`; Windows: `<Ordner des Containers>\.cache\opencode\bin` | Linux: leerer, nur lesbarer Einhängepunkt (`einschluss::OPENCODE_PROGRAMMORDNER`); ein Nachladen scheitert an `--unshare-net`; Windows: offen, Grenze in 13a.8 bis zur Entscheidung | `opencode_gets_an_empty_read_only_folder_of_programs_after_its_state_folder`; Wirkung hergeleitet wie K-P4; Windows: VM-Block V7 |
  | `git` des Snapshots: Programme aus Git-Einstellungen wie `filter.<name>.clean` | Arbeitsordner `.git/config`, `.gitattributes`; Heim `~/.gitconfig` der Zelle; Git-Ordner des Snapshots unter `$XDG_DATA_HOME/opencode` | Schalter `"snapshot":false` und `"snapshots":false` in beiden Schichten mit Inhalt (Absatz „Kein Snapshot“); dazu legt sich die Werkzeug-Zelle nach ihrem Bau auch über git (Linux `/usr/bin/git` und jedes git im `PATH` des Harness, Windows `git.exe` im Weg R; Vertrag `gate`, 13a.8) | gemessen: beide Fassungen nehmen die Schlüssel an (`debug config`); Gegenprobe gemessen: ohne sie steht keiner; dass kein git mehr läuft, ist hergeleitet |
  | `git` der Abfragen des Projekts (`rev-parse` und andere): Programme aus Git-Einstellungen wie `diff.external`, `core.pager` | Arbeitsordner `.git/config`; Heim `~/.gitconfig` der Zelle | opencode setzt nur `-c core.fsmonitor=false` und einige Schalter ohne Programm (gelesen); die Werkzeug-Zelle legt sich nach ihrem Bau auch über git (Linux `/usr/bin/git` und jedes git im `PATH` des Harness, Windows `git.exe` im Weg R): ein Programm aus einer Einstellung läuft dann in der Zelle, aber ohne Entscheidung des Gate (Grenze in 13a.8) | Fall der Zelle je Harness: ein Filter ohne Shell-Zeichen läuft ohne Zelle und nicht mit ihr (Vertrag `gate`); vor der Zelle hergeleitet, nicht gemessen |
  | Umgebung (`OPENCODE_CONFIG`, `OPENCODE_CONFIG_DIR`, `OPENCODE_TEST_MANAGED_CONFIG_DIR`, `OPENCODE_CONFIG_CONTENT`) | Umgebung | Linux: `--clearenv` mit Erlaubnisliste, `OPENCODE_CONFIG_CONTENT` nur mit dem festen Wert; Windows: feste Umgebung des Starters; die drei ersten stehen in `umgebung_verboten` des Gate (Vertrag `gate`, 13a.3; G-34) | `opencode_starts_no_language_server_and_no_formatter`; Gegenprobe dort: ein anderer Wert gibt Exit 5 |
  | verwaltete Konfiguration (`/etc/opencode`) | System | kein schreibbarer Ordner der Zelle | hergeleitet; unter Windows nicht untersucht |

  Ob opencode einen nur lesbaren Ordner ohne `.gitignore` übersteht, ist unter Windows nicht gemessen; unter Unix endet es dann mit
  `Unexpected error` (Absatz „`<heim>/.opencode`“). Die leere `.gitignore` unter Windows ist hergeleitet und Teil des VM-Falls K-O3.
  Programme, die opencode ohne Shell startet (Sprachserver, Formatierer), schaltet der Absatz „Kein Sprachserver und kein
  Formatierer“ ab; copilot hat noch keinen Eintrag.
- **copilot** (Schlüsselweg Option (a), Projektentscheid, 20.11.2026; Messung zum Token der Copilot CLI mit 1.0.88, der
  dort eingesetzten Version). Der Starter setzt in der Umgebung des Harness (aus dem Feld `cloud` der Beschreibung, nur wenn es gesetzt ist;
  `einschluss/src/profil.rs:513-522`):
  - `COPILOT_GITHUB_TOKEN` = der Platzhalter: der feste Text `gho_` und 36 Zeichen `0`. Er ist kein Schlüssel; der
    Modellweg verwirft ihn und setzt an gebundenen Zielen den echten Schlüssel ein (E4). Gemessen: Die CLI sendet einen
    Platzhalter im `gho_`-Format ohne eigene Prüfung (t2, u1).
  - `HTTPS_PROXY=http://127.0.0.1:8402`, der Gastpunkt des Modellwegs (E5). Gemessen: Mit Proxy löst die CLI keinen
    Namen selbst auf (dns=0) und öffnet keine direkte Verbindung.
  - `COPILOT_AUTO_UPDATE=false` (die Update-Abfrage entfällt).
  - `COPILOT_MASCOT_BLINK=0` (ruhiges Bild: die Figur der CLI blinkt nicht; keine Wirkung auf Netz oder Schlüssel).

  Dazu kommen die Optionen `--disable-builtin-mcps` (der eingebaute GitHub-MCP entfällt) und
  `--additional-mcp-config @<heim>/.copilot/wb-mcp.json`. Diese Datei schreibt das Programm vor dem exec, Modus 0600.
  Sie nennt als einzigen MCP-Server die Wissenssuche nach Vertrag 4.
  **Modell `auto` (Entscheid des Orchestrators, 29.11.2026; ersetzt die Abstimmung vom 20.11.2026).** Fehlt `modell` an der
  Cloud-Route (Vertrag 2), füllt die Seite nicht `auto` ein. Der Dienst behandelt einen Start mit `auto` oder mit einem Namen,
  der `auto` als eigenes Glied führt (`modellwahl::fuehrt_auto`, Vertrag `modellwahl`, Abschnitt 4), wie einen Start ohne
  wählbares Modell: Weg (b) mit `modellwahl::wahl_der_werkbank`, sonst Ende mit `modellwahl.kein_waehlbares_modell` (Vertrag
  `modellwahl`, Abschnitt 5). Seite und Dienst baut eine eigene Spur dagegen. Kommt ein solcher Start trotzdem bei „Lauf starten“
  an, endet er vor jedem Kind mit `lauf.modell_auto` (Abschnitt „Sperre `auto`“). Grund: `--model auto` lässt die CLI
  `POST /auto` rufen, und das gibt ihr ein `access_token` (Vertrag `halter`). Fälle: `aufruf-copilot-auto`,
  `aufruf-copilot-auto-mit-werkzeugen` (beide jetzt `lauf.modell_auto`) und `aufruf-gueltig-copilot` (festes Modell).
  alt: „Fehlt `modell` an der Cloud-Route (Vertrag 2), wählt die Seite `auto`, und der Start trägt `modell` gleich `auto`;
  Stufe 15 prüft dann nicht, weil die Route kein `modell` trägt. Bei `modell` gleich `auto` hängt das Programm für `copilot`
  genau `--model auto --auto-tier efficiency` an, sonst `--model <modell>`. Grund (gemessen mit 1.0.88 am 20.11.): Diese Form
  wählte `gpt-6-luna` und verbrauchte eine Chat-Einheit, kein Premium-Modell.“
  **Rückfrage vor Werkzeugen (Projektentscheid, 20.11.2026).** Die Copilot CLI fragt vor Werkzeugen zurück; das bleibt die
  Vorgabe. Nur Vertrag 2, Block `harness`, schaltet die Rückfrage ab, und nur für Läufe im Einschluss (Cloud-Route; ein
  Lauf von `copilot` außerhalb des Einschlusses gibt es nicht). Das Programm hängt für jeden Wert der Liste
  `harness.copilot.werkzeuge_ohne_rueckfrage` genau ein Paar `--allow-tool <wert>` an den Startbefehl, in der Reihenfolge der
  Datei, nach `--additional-mcp-config @<heim>/.copilot/wb-mcp.json`, und sonst nichts. Die erlaubten Werte sind `shell`,
  `write` und `such-mcp`; jeder andere Wert ist schon in Schritt 3 ein Ladefehler (`einst.werkzeug_wert`), das Programm
  sieht ihn nie. Das Programm hängt nie eine Option `--allow-all`, `--allow-all-tools`, `--allow-all-paths`,
  `--allow-all-urls` oder `--yolo` an, auch nicht auf Wunsch der Startdatei, der Umgebung oder des Agenten. Fehlt der Block
  oder ist die Liste leer, bleibt der Startbefehl ohne `--allow-tool`. Für `claude` und `pi` ändert der Block nichts.
  Im Einschluss gibt es kein `gh`, keinen
  D-Bus-Socket des Wirts und keine `~/.copilot/config.json` mit einem Schlüssel. Gemessen (t6): Ist `gh` erreichbar,
  holt sich die CLI dessen Schlüssel selbst. Die Anmeldung mit dem Organisationskonto läuft außerhalb des Einschlusses
  (`copilot login --device-code`); der Schlüssel landet in der Schlüsseldatei des Modellwegs, nie im Einschluss.
- **claude** hat unter Linux seit dem 15.12.2026 einen Ausgang wie `copilot` (Abschnitt „Konfigurationsorte von claude“). Jeder
  Werkzeugaufruf bleibt gesperrt, bis das Gate `claude` kennt. alt: „**claude** wird nicht vorgeführt. Die Zeile bleibt, damit
  vorhandene Fälle und Starts gültig bleiben. `claude` hat in Fassung 1 keinen Ausgang: Auf einer Cloud-Route schreibt das Programm kein Bundle und setzt kein `cloud` (Code:
  `ablauf.rs:754-765`, `:913-921`); es gibt kein `127.0.0.1:8402`, kein Bundle und keinen Proxy. Der Start gelingt, jede
  Netzanfrage scheitert. Aus dem Code hergeleitet, nicht gemessen. Entwurf E7 (Außentest, unten).“

**Zeichenregel von `modell` gegen echte Namen (gemessen 20.11.).** Alle 28 Modellnamen aus `copilot help config`
(etwa `claude-sonnet-5.5`, `gpt-5.6-sol`, `gemini-3.8-flash`) und alle 19 Namen aus `ollama list` auf dem
Entwicklungsrechner passen auf `^[A-Za-z0-9._:/@+-]{1,128}$`. Darunter sind Namen mit `/`, `_`, `:` und
Großbuchstaben (Form `namensraum/qwen3:4b-q4_K_M`). Die Regel bleibt unverändert.

### Die Einträge des Durchstichs

```json
{"fassung": 1, "harness": "claude", "modell": "claude-sonnet-5-5", "route": "cloud-beispiel",
 "kunde": "k-beispiel", "arbeitsordner": "/home/beispiel/projekt"}
{"fassung": 1, "harness": "pi", "modell": "qwen3:8b", "route": "lokal-beispiel",
 "kunde": "k-beispiel", "arbeitsordner": "/home/beispiel/projekt"}
{"fassung": 1, "harness": "copilot", "modell": "claude-sonnet-5.5", "route": "cloud-beispiel",
 "kunde": "k-beispiel", "arbeitsordner": "/home/beispiel/projekt"}
```

Als Startdatei steht zusätzlich `"sitzung": "s-1"` (beziehungsweise `"s-2"`, `"s-3"`). In der Vorführung laufen
`copilot` auf der Route `copilot` und `pi` auf der Route `lokal` der Vorführdatei (Vertrag 2).

### Entscheidung zu `kunde: null`

`null` ist im Durchstich erlaubt. Gründe: Interne Arbeit ohne Kundenbezug ist der Normalfall; ein erfundener Kunde wäre
schlechter als `null`. Ein Start mit `kunde: null` fragt das Tor nicht und bleibt auf jeder Route so gültig wie bisher.

**Stufe 16a, Kundenachse am Start** (Entscheid des Orchestrators, 04.12.2026; A50, A51, A194). Ist `kunde` nicht `null`,
fragt der Start das Tor `darf` (Vertrag 3 mit Nachtrag A194) für eine Einheit dieses Kunden mit der höchsten Klasse der
Einstellungen, nie mit der Vorgabestufe (Nachtrag 18.12.2026, Entscheid des Betreibers, 18.12.2026; alt: „für eine Einheit ohne Klasse dieses Kunden;
sie gilt als höchste Klasse (D5).“). Grund: Das Tor sperrt seit dem Nachtrag zu Vertrag 3 vom 18.12.2026 jede Einheit ohne
Klasse, und der Kunde hebt die Klasse nicht mehr; der Start kennt den Inhalt der Sitzung nicht und nimmt darum die strengste
Klasse. Fall: `anfrage-16a-hoechste-klasse-nicht-vorgabestufe` (Vorgabestufe `intern`, lokale Route der Klasse `intern`, die der
Kunde erlaubt: gesperrt). Route, Anbieter und Modell sind die des Starts: der Anbieter nach Vertrag `modellwahl` (`copilot` für `copilot`,
`wb-lokal` für `pi` und `opencode`, sonst keiner), das Modell aus dem Start (keines, wenn die CLI das Modell wählt). Sagt das Tor
„darf nicht“, endet der Start mit `start.kunde_route_gesperrt`. Den Grund des Tors (etwa `klasse-nicht-fuer-modell`) trägt nur
die Protokollzeile, nie die Antwort an Ansicht oder Modell. Weist das Tor die Einstellungen ab, entsteht kein Tor, und der Start
ist ebenso gesperrt (fail closed). **Ohne Eintrag in `modellklassen` ist jeder Cloud-Start mit Kunde gesperrt, auch mit
Freigabe (sichere Vorgabe); der Admin lockert über `modellklassen` auf Ebene `firma`** (Vertrag `regelebenen`, Abschnitt 15.20).
Auf einer lokalen Route gelten die Klasse der Route (D6) und `erlaubt`/`verboten` des Kunden (D9, D10).

alt: „Das Tor `darf(einheit, route, kunde)` nutzt den Kunden der Einheit (der Notiz), nicht den der Sitzung (Vertrag 3). Das Feld
`kunde` im Start wird im Durchstich von `darf` nicht benutzt. Es bleibt, weil der Kundenraum je Sitzung (A53) später darauf aufbaut.“

**Umstellung der Fälle** (Entscheid A des Orchestrators, 04.12.2026). `bau-faelle.py` stellt die Fälle an einer Stelle um
(`stufe_16a`):
- Ein gültiger Fall mit Kunde, den 16a sperrt, erwartet `start.kunde_route_gesperrt`. Es sind 34 Fälle; dazu kommen 33 Zwillinge
  `<name>-ohne-kunde` mit `kunde: null` und der alten Erwartung.
- Ein Fall, der an Stufe 17 oder 18 scheitert und den 16a sperrt, sowie jeder `aufruf`-Fall mit gesperrtem Start bekommen
  `kunde: null` statt `k-beispiel`. Ihre Erwartung bleibt; nur der Wert `kunde` in Marken, Gesprächen und Zeilen folgt der Eingabe.
- Jeder dieser Fälle an Stufe 17 oder 18 (14 Fälle der Formen `anfrage` und `datei`) bekommt einen Zwilling `<name>-mit-kunde`
  mit `k-beispiel`, der `start.kunde_route_gesperrt` erwartet: Stufe 16a geht beiden Stufen vor. Die `aufruf`-Fälle bekommen
  keinen Zwilling; mit Kunde erreicht ihr Start den Aufruf nie, und das zeigen `aufruf-16a-cloud-mit-kunde` und
  `aufruf-16a-cloud-ohne-modellklassen`.
- Kein Fall, der schon `kunde: null` trug, ändert Eingabe oder Erwartung.
- Ein `aufruf`-Fall, dessen Gegenstand der Kunde des Starts ist, bekommt kein `kunde: null`, sondern einen Kunden, den Stufe 16a
  durchlässt: `aufruf-f2-fortsetzen-kunde-null-im-gespraech` und `aufruf-f2-fortsetzen-anderer-kunde` starten `copilot` mit `k-frei`
  auf der Cloud-Route der Klasse `kundendaten`, mit Freigabe und einem Eintrag der Firma in `modellklassen` (wie
  `aufruf-16a-cloud-mit-modellklassen`). Ihre Erwartung bleibt `lauf.fortsetzung_fremd`. `stufe_16a` lässt jeden `aufruf`-Fall mit
  Einträgen in `firmenvorgabe.werte_dazu.modellklassen` unverändert. Grund: Mit `kunde: null` im Start glichen sich im ersten Fall Start
  und Gespräch, und der Start lief. alt: „sowie jeder `aufruf`-Fall mit gesperrtem Start bekommen `kunde: null` statt `k-beispiel`“
  galt auch für diese beiden Fälle (Entscheid des Orchestrators, 05.12.2026: die fehlende Sperre muss wieder sperren).
Die neuen Fälle heißen `anfrage-16a-*`, `datei-16a-*` und `aufruf-16a-*`.

**Einträge in `modellklassen` für Stufe 16a** (Vertrag `regelebenen`, Abschnitt 15.20; Entscheid des Orchestrators,
04.12.2026). Stufe 16a liest die wirksame Liste `regelebenen::modellklassen::wirksam`. Der Dienst nimmt sie aus seinen geladenen
Ebenen: für die Person der Ansicht, die startet, mit ihren Gruppen und ihrer Ebene; ohne Pseudonym (Lauf eines Orchestrators, Ansicht
ohne Person) muss der Start mit der Liste der Firma und mit der Liste jeder Person bestehen, die die Ebenen nennen (die engste Auswahl).
`lauf` nimmt in Schritt 4 die Liste der Ebene `firma` aus der Firmenvorgabe; diese trägt nur Werte der Firma. Ohne Firmenvorgabe, mit falschen Rechten oder ohne Wert gibt es keinen Eintrag;
dann gilt die sichere Vorgabe. Ein Eintrag mit `sichere_vorgabe: true` (die Firma hat für das Paar keinen Eintrag) bekommt auf einer
Cloud-Route nie die höchste Klasse. Ist ein Wert nicht lesbar (`ebenen.wert_ungueltig`) oder lehnt das Tor einen Eintrag ab, entsteht
kein Tor, und jeder Start mit Kunde ist gesperrt (fail closed). Ein Start ohne Kunde fragt das Tor nicht. Offen: `lauf` prüft ohne
Gruppen und Personen, weil die Firmenvorgabe nur die Ebene `firma` trägt; die engere Prüfung macht der Dienst vor jedem Start. Die Stelle (Vertrag 6, Abschnitt 4, „Stufe 16a an der Stelle“; Entscheid des Orchestrators, 05.12.2026) liest die Firmenvorgabe selbst wie der Dienst und prüft mit der Liste der Ebene `firma`; eine Eingabe trägt dort nie Einträge. Der Crate bietet `start::pruefen_mit(start, einstellungen, modellklassen)`;
`start::pruefen` ist dieselbe Prüfung ohne Eintrag.

Ein Fall der Formen `anfrage` und `datei` darf das Feld `modellklassen` tragen: die wirksame Liste (Schema
`$defs/modellklassen_wirksam` von `regelebenen`) oder `{"code": "ebenen.wert_ungueltig"}`, wenn sie nicht lesbar ist. Ohne das Feld
gibt es keinen Eintrag. Ein `aufruf`-Fall nennt die Einträge in `firmenvorgabe.werte_dazu`; der Läufer legt sie zu den Werten der
Firmenvorgabe. Neue Fälle: `anfrage-16a-cloud-mit-modellklassen`, `datei-16a-cloud-mit-modellklassen`,
`anfrage-16a-copilot-mit-modellklassen` (gültig), `anfrage-16a-modellklassen-zu-niedrig`, `anfrage-16a-tor-einstellungen-kaputt`,
`anfrage-16a-modellklassen-klasse-unbekannt`, `anfrage-16a-modellklassen-sichere-vorgabe`, `anfrage-16a-modellklassen-anderes-modell`,
`anfrage-16a-claude-mit-modellklassen`, `anfrage-16a-lokal-modellklassen-zu-niedrig` (gesperrt), `anfrage-16a-modellklassen-ohne-kunde`,
`anfrage-16a-lokal-sichere-vorgabe` (gültig), dazu `aufruf-16a-cloud-mit-modellklassen` (der Lauf erreicht das Kind wie
`aufruf-gueltig-copilot`) und `aufruf-16a-cloud-ohne-modellklassen` (gesperrt). Ein Cloud-Start mit Kunde ist mit
`copilot` frei und mit `claude` nur an einer Route, die ihren Schlüssel an `api.anthropic.com` bindet: Dort hat `claude` den
Anbieter `anthropic` (Vertrag `modellwahl`, M18; Fälle `anfrage-16a-claude-anthropic` und
`anfrage-16a-claude-anthropic-eintrag-copilot`). An jeder anderen Route hat `claude` keinen Anbieter, also gilt der Schnitt über alle
Einträge und die sichere Vorgabe. alt: „nur mit `copilot` frei: `claude` hat nach Vertrag `modellwahl` keinen Anbieter“.
alt: „Ausstehend bis `modellklassen` auf `development` liegt: ein `aufruf`-Fall „Cloud mit Kunde, Freigabe und passendem Eintrag in
`modellklassen` → Start“. Bis dahin hat der Start keinen Weg zu den Einträgen.“

### Feld `projekt` (Nachtrag A85, Entscheid des Inhabers dieses Vertrags, 04.12.2026)

`projekt` ist ein optionales Feld beider Formen (Anfrage und Datei) und beider Fassungen. Es trägt eine Kennung oder `null`.
Fehlt das Feld, gilt `null`: Die Sitzung hat kein Projekt.

- **Zweck.** „Lauf starten“ reicht den Wert an den Modellweg weiter (Abschnitt „Modellweg je Sitzung“). Der Modellweg schreibt
  ihn in jede Zeile der Betriebsart `openai-lokal`, und die Auswertung zählt die Kosten je Projekt (Vertrag 8, Abschnitt 8a;
  `kosten-auswertung`).
- **Prüfung.** Nur die Form: Ein Text verletzt sonst Stufe 9 (`start.kennung_form`), ein anderer Typ als Text oder `null`
  Stufe 7 (`start.typ_falsch`). Es gibt keinen Abgleich mit einer Liste, weil die Einstellungsdatei keine Projekte führt. Ein
  Projekt ohne Eintrag in `kosten.kunden` ist erlaubt und hat dann keinen Kunden.
- **Optional statt Pflicht.** Grund: Alle vorhandenen Startdateien, Anfragen und Fälle bleiben gültig, und `fassung` bleibt.
  Eine Zeile ohne Projekt zählt in der Auswertung unter `null` und geht nicht verloren. Anders als `kunde` entscheidet `projekt`
  über keinen Zugriff.
- **Schreiben.** `start::schreiben` schreibt `projekt` nur, wenn es gesetzt ist. Eine Startdatei ohne Projekt hat damit dieselben
  Bytes wie vor dem Nachtrag.
- **Wer setzt es.** Die Seite oder der Dienst aus der Wahl des Menschen beim Start, wie `route` und `kunde`. Der Agent setzt es
  nie; die Startdatei liegt außerhalb des Einschlusses (Abschnitt „Die Route ist für den Agenten nicht änderbar“). Die Startwahl
  des Dienstes bleibt unverändert. Einen angeforderten Worker setzt der Dienst auf das Projekt der anfordernden Sitzung, ohne
  Projekt dort auf keins (Entscheid des Orchestrators, 09.12.2026; Abschnitt „Worker anfordern“).
- **Kein lesbarer Name (A12, A104).** In der Startdatei steht nie ein lesbarer Projektname, nur eine Kennung, die Vertrag 2
  vergibt (etwa `p-` und eine Nummer). Ein Projektname kann Namen von Kunden oder Personen tragen, und die Kette des Modellwegs
  ist nicht löschbar. Die Form allein verhindert nur Freitext; die Vergabe der Kennung sichert Vertrag 2 (Vertrag 8, OPEN 71).
- **Fortsetzen.** Ein fortgesetztes Gespräch nimmt das Projekt der neuen Startdatei. `gespraech.json` trägt kein Projekt, und
  Schritt 5d.4 vergleicht es nicht.
- **Kunde und Projekt.** Ob beide zusammenpassen, prüft die Startdatei nicht. Die Zuordnung steht allein in `kosten.kunden`.
- **Fälle.** `anfrage-gueltig-projekt`, `datei-gueltig-projekt`, `anfrage-gueltig-projekt-null`, `anfrage-gueltig-projekt-64`,
  `anfrage-gueltig-projekt-ohne-kunde-in-kosten` (gültig); `anfrage-projekt-65`, `anfrage-projekt-leer`, `datei-projekt-name` und
  `anfrage-projekt-vor-kunde-unbekannt` (`start.kennung_form`); `anfrage-projekt-zahl` (`start.typ_falsch`).

### Feld `git` (Nachtrag 15.12.2026, Entscheid des Orchestrators)

`git` ist ein optionales Objekt der Startdatei der Fassung 2: `{"repo": <Pfad>, "name": <Text>, "grundzweig": <Text>}`, alle drei Felder
Pflicht, geschlossene Form. Es nennt das Repo der Person, in dessen Klon der Agent arbeitet (Abschnitt „Eigener Git-Ordner des Agenten“).

- `repo`: der Ordner des Repos der Person, ein absoluter Pfad nach denselben Regeln wie `arbeitsordner`.
- `name`: der Name des Agenten, `^[a-z0-9][a-z0-9-]{0,63}$`. Er ist ein Glied eines Refs und kommt nie aus dem Repo des Agenten.
- `grundzweig`: ein Zweigname ohne `refs/heads/`, nach den Regeln von `git check-ref-format --branch`. Das Crate `start` prüft die Form ohne
  git-Aufruf: kein leeres Glied, keines mit `.` am Anfang oder `.lock` am Ende, kein `..`, kein `@{`, kein Leerzeichen und keines der Zeichen
  `~^:?*[\`, kein `-` am Anfang, kein `.` am Ende, nicht `HEAD`. Strenger als git ist es bei den C1-Steuerzeichen.
- Jeder Formfehler ergibt `start.git_form` (Stufe 12a). Unbekannte oder fehlende Schlüssel und falsche Typen ergeben die allgemeinen Codes
  der Stufen 5 bis 7. `null` ist ein falscher Typ: Ohne Angaben fehlt der Schlüssel.
- **Wer setzt es.** Nur der Kern-Dienst. In der Startanfrage der Ansicht und in Fassung 1 ist `git` ein unbekannter Schlüssel
  (`start.schluessel_unbekannt`). Der Schreiber im Dienst ist gebaut, mit dem Ordner `<agent>` als `arbeitsordner` der Datei (Vertrag `dienst`, „Nachtrag 15.12.2026: Feld `git` der Startdatei einer Sitzung“ und „Eigener Ordner des Agenten“; OPEN 62). alt: „Der Schreiber im Dienst ist gebaut (Vertrag `dienst`, „Nachtrag 15.12.2026: Feld `git` der Startdatei einer Sitzung“; OPEN 62).“ alt: „Der Schreiber im Dienst ist noch nicht gebaut (OPEN 62).“
- **Schreiben.** `start::schreiben` schreibt `git` nur, wenn es gesetzt ist. Eine Startdatei ohne Angaben hat dieselben Bytes wie vorher.
- **Fälle.** `datei-f2-git`, `datei-f2-git-zweig-tief`, `datei-f2-git-name-lang` (gültig); `datei-f2-git-name-*`, `datei-f2-git-repo-*` und
  `datei-f2-git-zweig-*` (`start.git_form`); `datei-f2-git-fremd` und `anfrage-f2-git` (`start.schluessel_unbekannt`); `datei-f2-git-fehlt`
  (`start.schluessel_fehlt`); `datei-f2-git-null` und `datei-f2-git-zahl` (`start.typ_falsch`).

### Die Route ist für den Agenten nicht änderbar

Die Route steht in der Startdatei. Die Datei liegt im Ordner des Kern-Dienstes (Modus 0700) mit Modus 0600, also
außerhalb des Einschlusses. Der Agent sieht weder die Datei noch die Einstellungsdatei. Die Suche bekommt die Route
beim Start ihres Prozesses als Argument, nie aus einer Anfrage des Agenten und nie aus einer Umgebungsvariable.

### Marker (Nachtrag 20.11.2026, Probelauf M1)

`marker` ist ein optionales Objekt der Startdatei: `{"liste": [<Marker>, ...], "ordner": <Pfad>}`, beide Felder Pflicht,
geschlossene Form.
- `liste`: 1 bis 16 Marker, je 1 bis 32 Zeichen aus `[A-Z0-9-]`, ohne Doppel. Das Komma ist ausgeschlossen, weil die
  Option `--marker` die Liste mit Komma trennt.
- `ordner`: der Zählordner, ein absoluter Pfad nach denselben Regeln wie `arbeitsordner`.
- Jeder Formfehler in `liste` oder `ordner` ergibt `start.marker_form`. Unbekannte oder fehlende Schlüssel und falsche
  Typen ergeben die allgemeinen Codes der Stufen 5 bis 7.

Nur der Kern-Dienst setzt das Feld, und nur, wenn `werkbank-probelauf` ihn mit Markerliste und Zählordner gestartet
hat. In der Startanfrage der Ansicht ist es verboten (`start.marker_nicht_erlaubt`), damit kein Browser eine Zählung in
einen Ordner seiner Wahl lenkt. Gezählt wird nur, nie werden Bytes mitgeschnitten (Projektentscheid, 20.11.2026). Ohne das
Objekt bekommt kein Prozess eine Marker-Option.

**Der Lauf ist als Probelauf gekennzeichnet** (Projektentscheid, 20.11.2026). Die Zählung gibt es nur in der
Betriebsart `probelauf` von Suche und Modellweg; sie steht im Protokoll des Laufs, und jede Protokollzeile dieser
Sitzung trägt die Kennzeichnung als Probelauf. Deshalb übergibt „Lauf starten“ beiden Prozessen genau dann
`--probelauf --marker <a,b,...> --marker-zaehlung <datei>`, wenn die Startdatei `marker` trägt, und sonst keine der
drei Optionen. Fehlt bei Suche oder Modellweg eine der drei, endet ihr Aufruf mit einem Fehler (Suche Exit 64,
Modellweg Exit 64; bis 21.11.2026 endete die Suche mit 2); das ergibt hier `lauf.suche_nicht_bereit` bzw. `lauf.modellweg_nicht_bereit`.

## Fehlercodes und Prüfreihenfolge

Die Prüfung meldet genau einen Code: den der ersten verletzten Stufe. Innerhalb einer Stufe ist der Code derselbe,
gleich welche Stelle verletzt ist. Die Codes und Gründe sind feste Texte. Der Kern-Dienst reicht sie unverändert an die
Ansicht durch.

| Stufe | Code | Verletzung | Grund (fest, ASCII) |
|---|---|---|---|
| 1 | `start.zu_gross` | mehr als 4096 Byte | `Start zu gross` |
| 2 | `start.json_ungueltig` | kein UTF-8, BOM, Syntaxfehler, doppelter Schlüssel, oberste Ebene kein Objekt, Text nach dem Objekt, mehr als 127 Verschachtelungsebenen | `kein gueltiges JSON` |
| 3 | `start.sitzung_nicht_erlaubt` | nur Anfrage: Schlüssel `sitzung` vorhanden | `Sitzung vergibt der Dienst` |
| 4 | `start.marker_nicht_erlaubt` | nur Anfrage: Schlüssel `marker` vorhanden | `Marker setzt der Dienst` |
| 5 | `start.schluessel_unbekannt` | ein Schlüssel außerhalb der Form (auch in `marker`) | `unbekannter Schluessel` |
| 6 | `start.schluessel_fehlt` | ein Pflichtschlüssel fehlt (in der Datei auch `sitzung`; in `marker` `liste` oder `ordner`) | `Pflichtfeld fehlt` |
| 7 | `start.typ_falsch` | falscher JSON-Typ (etwa `route: null`, `fassung` als Text oder `1.0`, `marker` kein Objekt) | `falscher Typ` |
| 8 | `start.fassung_unbekannt` | `fassung` ist eine Ganzzahl, aber nicht `1` | `Fassung unbekannt` |
| 9 | `start.kennung_form` | `sitzung`, `harness`, `route`, `kunde` oder `projekt` verletzt die Kennungsform (alt: „`sitzung`, `harness`, `route` oder `kunde`“; Nachtrag A85) | `Kennung hat falsche Form` |
| 10 | `start.modell_form` | `modell` verletzt Länge oder Zeichenvorrat | `Modell hat falsche Form` |
| 11 | `start.ordner_ungueltig` | `arbeitsordner` verletzt die Pfadregeln | `Arbeitsordner ungueltig` |
| 12 | `start.marker_form` | `marker.liste` (Anzahl, Länge, Zeichen, Doppel) oder `marker.ordner` (Pfadregeln) verletzt die Form | `Marker haben falsche Form` |
| 13 | `start.harness_unbekannt` | `harness` steht nicht in der Harness-Tabelle | `Harness unbekannt` |
| 14 | `start.route_unbekannt` | `route` steht nicht in der Einstellungsdatei | `Route unbekannt` |
| 15 | `start.modell_route` | die Route trägt ein `modell` (lokal wie Cloud nur, wenn das Feld steht; eine lokale Route der Fassung 2 darf ohne `modell` sein, Abschnitt „Lokale Route ohne Modell“) und `modell` des Starts ist nicht genau gleich; ohne `modell` an der Route vergleicht Stufe 15 nichts, und an einer lokalen Route verlangt dann Schritt 4a ein Modell im Start (Entscheid des Orchestrators, 01.12.2026; Fund 12 der Prüfrunde vom 01.12.2026; alt: „Einstellungen der Fassung 2: jede lokale Route, eine Cloud-Route nur, wenn das Feld steht“) | `Modell passt nicht zur Route` |
| 16 | `start.kunde_unbekannt` | `kunde` ist nicht `null` und steht nicht in der Einstellungsdatei | `Kunde unbekannt` |
| 16a | `start.kunde_route_gesperrt` | `kunde` ist nicht `null`, und das Tor `darf` sperrt Kundendaten dieses Kunden auf Route, Anbieter und Modell des Starts (Abschnitt „Entscheidung zu `kunde: null`“, Stufe 16a; Entscheid des Orchestrators, 04.12.2026) | `Route fuer diesen Kunden gesperrt` |
| 17 | `start.harness_route_unvertraeglich` | Art der Route passt nicht zum Harness | `Harness passt nicht zur Route` |

**Stufen der Fassung 2** (Nachtrag 26.11.2026). Sie stehen zwischen den vorhandenen Stufen; deren Nummern bleiben:

| Stufe | Code | Verletzung | Grund (fest, ASCII) |
|---|---|---|---|
| 11a | `start.name_form` | `name` verletzt die Namensregel (Abschnitt „Fassung 2“) | `Name hat falsche Form` |
| 11b | `start.effort_form` | `effort` ist ein Text, aber nicht `^[a-z]{1,16}$` | `Effort hat falsche Form` |
| 13a | `start.effort_unbekannt` | `effort` ist kein Wert des Harness (Vertrag 2, Block `effort`, Werte je Harness); bei `copilot` ist auch `weglassen` gültig (Nachtrag 28.11.2026, Abschnitt „Effort weglassen“) | `Effort fuer diesen Harness unbekannt` |
| 13b | `start.effort_ohne_modell` | `copilot` ohne `modell` (fehlend oder `null`), aber `effort` ist ein Text (Nachtrag 28.11.2026, Abschnitt „copilot ohne Modell“) | `Effort ohne Modell` |
| 18 | `start.effort_grenze` | der weitergegebene Effort (`effort`, sonst die Vorgabe der Admins, sonst bei `copilot` `none`; Abschnitt „Effort immer ausdrücklich“) steht nicht unter den erlaubten Efforts für Harness, Route und Modell (Vertrag 2, Block `effort`); `weglassen` zählt als `medium`, den die CLI ohne Option sendet: gültig ohne wählbaren Effort oder wenn die Grenze `medium` erlaubt (Entscheid des Orchestrators, 28.11.2026; Abschnitt „Effort weglassen“) | `Effort ausserhalb der Grenze` |

Nachtrag 27.11.2026 (`fortsetzung_von`, Abschnitt „Fassung 2: `fortsetzung_von` und Fortsetzen“):

| Stufe | Code | Verletzung | Grund (fest, ASCII) |
|---|---|---|---|
| 4a | `start.fortsetzung_nicht_erlaubt` | nur Anfrage: Schlüssel `fortsetzung_von` vorhanden, auch mit `null` | `Fortsetzung setzt der Dienst` |
| 9 | `start.kennung_form` | wie oben, dazu `fortsetzung_von` als Text außerhalb der Kennungsform | `Kennung hat falsche Form` |
| 9a | `start.fortsetzung_selbst` | nur Datei: `fortsetzung_von` ist gleich `sitzung` | `Fortsetzung der eigenen Sitzung` |

Nachtrag 15.12.2026 (`git`, Abschnitt „Feld `git`“):

| Stufe | Code | Verletzung | Grund (fest, ASCII) |
|---|---|---|---|
| 12a | `start.git_form` | nur Datei: `git.repo` (Pfadregeln), `git.name` oder `git.grundzweig` verletzt die Form | `Git-Angaben haben falsche Form` |

In Fassung 2 nimmt Stufe 8 die Werte `1` und `2` an. Stufe 6 meldet ein fehlendes `effort` oder `name`, in der Datei auch ein fehlendes
`fortsetzung_von`; Stufe 7 meldet einen falschen Typ.

Die Stufen 1 bis 13 brauchen nur den Start. Die Stufen 14 bis 17 brauchen eine gültige Einstellungsdatei nach Vertrag 2.
Der Nachtrag fügt die Stufen 4, 12 und 15 ein (Marker: Projektentscheid, 20.11.2026; Modell der Route: Projekt mit
Projektentscheid, 20.11.2026). Die übrigen Stufen behalten ihre Codes und ihre Reihenfolge; nur ihre Nummern rücken. Ohne
`marker` und mit Einstellungen der Fassung 1 ergibt jeder alte Fall denselben Code wie vorher. Mit Einstellungen der
Fassung 1 greift Stufe 15 nie,
denn dort trägt keine Route ein Modell. Grund: Der Modellweg lässt nur das Modell der Route durch und prüft selbst nur
gegen `--modell`. Ein anderes Modell im Start ergäbe eine Sitzung, deren
Harness jede Anfrage abgewiesen bekäme.

## Fassung 2: `effort` und `name` (Nachtrag 26.11.2026, Entscheide des Betreibers E2 und F1)

Grundlage: `rust/spec/seite/OBERFLAECHE.md` B68, B69 und L10. Fassung 1 bleibt unverändert gültig; ihre Fälle und Codes ändern sich
nicht. In Fassung 1 sind `effort` und `name` unbekannte Schlüssel (`start.schluessel_unbekannt`).

### Feld `effort`

| Form | Typ | Grenzen | Bedeutung |
|---|---|---|---|
| Anfrage und Datei der Fassung 2, Pflicht | Text oder `null` | Text: `^[a-z]{1,16}$` (Stufe 11b), ein Wert des Harness (Stufe 13a), innerhalb der Grenze (Stufe 18) | Effort der Sitzung; `null` heißt: die Vorgabe der Admins, sonst bei `copilot` `none`, sonst nimmt der Harness seine eigene Vorgabe (Abschnitt „Effort immer ausdrücklich“; alt: „`null` heißt: der Harness nimmt seine eigene Vorgabe“); `weglassen` heißt bei `copilot` mit Modell: kein Effort im Startbefehl (Abschnitt „Effort weglassen“) |

- Die Werte je Harness und die Regel der erlaubten Efforts stehen in Vertrag 2, Block `effort`. Stufe 13a braucht nur die
  Harness-Tabelle, Stufe 18 die Einstellungsdatei.
- Ohne Block `effort` ist jeder Effort außer `null` `start.effort_grenze` (fail closed). Ein Start mit `null` bleibt gültig, auch bei
  `copilot` mit dem Rückfall `none` (Abschnitt „Effort immer ausdrücklich“).
- **Startform mit Effort.** Ist `effort` nicht `null`, hängt „Lauf starten“ genau ein Paar an den Startbefehl, direkt nach dem Modell:
  `claude --effort <wert>`, `copilot --reasoning-effort <wert>`, `pi --thinking <wert>`. `<wert>` ist ein eigenes argv-Element. Bei
  `null` kommt keine Option dazu. `opencode` bekommt kein Paar: Seine Oberfläche hat keine Option dafür (`opencode --help`, 1.19.5).
  Der Effort steht dort als `options.reasoningEffort` am Modell in der Konfigurationsdatei (Abschnitt „Startform“, opencode); opencode
  sendet ihn als `reasoning_effort` (gemessen für alle sieben Werte, auch in der Oberfläche). Das ist aus `--help` hergeleitet (Vertrag 2, Werte je Harness) und nicht mit einem echten Start
  gemessen (OPEN 26). Gebaut am 27.11.2026 (`rust/crates/lauf/src/harness.rs`, `argv`); bei `copilot` mit `auto` steht das Paar vor
  `--auto-tier`. Fälle: `aufruf-f2-neu-pi`, `aufruf-f2-fortsetzen-copilot`, `aufruf-f2-fortsetzen-pi` (mit Effort) und
  `aufruf-f2-fortsetzen-claude` (ohne). „Ist `effort` nicht `null`“ meint seit dem 28.11.2026 den weitergegebenen Effort des
  folgenden Abschnitts; bei `copilot` steht das Paar darum immer da, auch in Fassung 1.

### Effort immer ausdrücklich (Nachtrag 28.11.2026, Entscheid des Orchestrators)

Herkunft: Entscheid des Orchestrators, 28.11.2026. **Die Grenze gilt für den Effort, der wirklich gesendet wird.** Grund (gemessen am
27.11.2026 ohne Konto, über den Halter): Ohne `--reasoning-effort` sendet die Copilot CLI 1.0.88 und 1.0.117 mit `gpt-6-luna` selbst
`reasoning_effort` `medium`; mit `--reasoning-effort none` fehlt das Feld. Ein Start ohne Effort bestand die Prüfung also, und die
CLI schickte danach genau einen Wert, den eine Grenze wie die des Erststart-Profils (`none` und `low`) verbietet.

„Lauf starten“ gibt diesen **weitergegebenen Effort** an den Harness, in dieser Reihenfolge:
1. `effort` des Starts, wenn er nicht `null` ist;
2. sonst die Vorgabe der Admins für Harness, Route und Modell (Vertrag 2, Eintrag `vorgabe` einer Grenze, Abschnitt „Vorgabe eines
   Starts“);
3. sonst bei `copilot` `none` (der **Rückfall**), bei jedem anderen Harness keiner: `pi`, `opencode` und `claude` ohne Vorgabe
   bekommen wie bisher keine Option und keinen Eintrag `options.reasoningEffort`.

Stufe 18 prüft denselben Wert. Ein Effort aus 1 oder 2 außerhalb der erlaubten Efforts endet mit `start.effort_grenze` (Exit 65 in
„Lauf starten“, Schritt 4), auch eine Vorgabe. Der Rückfall `none` steht für den Start ohne Effort: Er ist gültig, solange kein Effort
wählbar ist (kein Block, keine passende Grenze, leere Schnittmenge), und sonst nur, wenn `none` erlaubt ist. Grund: Ohne Entscheid der
Admins bleibt jeder bisherige Start ohne Effort gültig (Vertrag 2, fail closed), und mit `none` sendet die CLI kein Feld. Hat eine
Grenze Efforts erlaubt, aber nicht `none`, verlangt sie einen Effort oder eine Vorgabe (hergeleitet aus dem Entscheid; die Lesart ist
in OPEN 41 festgehalten).

- Schnittstelle (Crate `start`): `start::effort(start, einstellungen) -> Option<&str>` gibt den weitergegebenen Effort,
  `start::COPILOT_RUECKFALL` ist `none`. „Lauf starten“ nimmt den Wert für das Paar im argv und für `options.reasoningEffort` von
  `opencode` (`rust/crates/lauf/src/ablauf.rs`, Schritt 8).
- Das gilt für Fassung 1 und 2. Fassung 1 kennt `effort` nicht; ein Start von `copilot` bekommt dort den Rückfall `none`, denn
  eine Datei der Fassung 1 hat keinen Block `effort`.
- Die Ansicht (`Startwahl`, Feld `vorgabe`) zeigt weiter die Vorgabe des Nutzers. Die Vorgabe der Admins wirkt nur bei `null`.
- Fälle: `aufruf-effort-*` (copilot ohne Effort und ohne Vorgabe mit `none`, auch ohne Block; mit Vorgabe `low`; ausdrücklich
  `low` und `none` vor der Vorgabe; Vorgabe und Rückfall außerhalb der Grenze mit 65; pi und opencode ohne Vorgabe ohne Option; pi
  mit Vorgabe `--thinking low`), `anfrage-f2-gueltig-effort-rueckfall`, `anfrage-f2-gueltig-effort-vorgabe`,
  `anfrage-f2-effort-vorgabe-ausserhalb`, `anfrage-f2-effort-rueckfall-ausserhalb`, `datei-f2-effort-vorgabe-ausserhalb`. Die
  Aufruf-Fälle von `copilot` der Fassung 1 nennen seitdem `--reasoning-effort none` direkt nach dem Modell.

### copilot ohne Modell (Nachtrag 28.11.2026, Entscheid des Betreibers)

Herkunft: Entscheid des Betreibers, 28.11.2026: Scheitert die Wahl des Modells beim Start durch einen Menschen, startet die Copilot CLI
mit ihrer eigenen Vorgabe, ohne Effort, und nimmt das Modell, das sie selbst wählt. Der Mensch bekommt dazu einen Hinweis (Ansicht,
später). Für einen Worker gilt das nicht: Sein Start scheitert, und der Orchestrator bekommt einen Fehler.

- **Startdatei und Anfrage.** Nur bei `harness` gleich `copilot` darf `modell` fehlen oder `null` sein, in Fassung 1 und 2. Bei jedem
  anderen Harness bleibt das Modell Pflicht: fehlend ist `start.schluessel_fehlt` (Stufe 6), `null` ist `start.typ_falsch` (Stufe 7).
  `start::schreiben` schreibt einen Start ohne Modell mit `"modell":null`.
- **Nur ohne Effort.** Ein Start ohne Modell darf keinen Effort tragen. `effort` als Text ohne Modell ist `start.effort_ohne_modell`
  (Stufe 13b, nach 13a: ein unbekannter Effort meldet weiter `start.effort_unbekannt`). Ein Modell ohne Effort bleibt wie bisher.
- **Startform.** Ohne Modell ist der argv von `copilot` genau `copilot --disable-builtin-mcps --additional-mcp-config
  @<heim>/.copilot/wb-mcp.json`, dazu die `--allow-tool`-Paare und die Sitzungsoption wie sonst. Es gibt kein `--model`, kein
  `--auto-tier` und kein `--reasoning-effort` in irgendeiner Form, auch nicht den Rückfall `none` des Abschnitts „Effort immer
  ausdrücklich“ und keine Vorgabe der Admins: Der weitergegebene Effort ist keiner (`start::effort` gibt `None`). Mit Modell bleibt der
  Rückfall `none` unverändert.
- **Stufe 15.** Trägt die Route ein `modell`, passt ein Start ohne Modell nicht: `start.modell_route`.
- **Stufe 18.** Ohne Option sendet die CLI selbst einen Effort (gemessen am 27.11.2026: `medium` mit `gpt-6-luna`, Abschnitt oben).
  Darum ist ein Start ohne Modell nur gültig, solange für Harness und Route kein Effort wählbar ist (kein Block, keine Grenze ohne
  Modellangabe, leere Schnittmenge); sonst `start.effort_grenze`. Eine Grenze mit einem bestimmten `modell` greift ohne Modell nicht.
  Diese Lesart ist aus dem Entscheid hergeleitet (fail closed), nicht gemessen.
- **Protokoll.** Die Zeile `lauf.harness` (Vertrag 5, Abschnitt 6.9) trägt ohne Modell `"modell": null` und `"effort": null`.
- **Schnittstelle (Crate `start`).** Ohne Modell gibt `Startform::modell()` den leeren Text; `Startform::modell_waehlt_cli()` ist dann
  wahr. `start::copilot_argv` mit leerem Modell lässt `--model` weg. Stufe 10 lehnt ein leeres Modell als Text weiter ab, der leere
  Text steht also nur für „kein Modell“.
- **Worker.** Die Startdatei trägt heute kein Merkmal eines Workers; `start` und „Lauf starten“ erkennen keinen. Den Worker erkennt nur
  der Kern-Dienst (Ereignis `Starten` mit `orchestrator`, Anforderung über die Meldung). Die Zeile `anfordern` verlangt schon ein Modell
  (Abschnitt „Worker anfordern“). Den Code für einen Worker ohne Modell legt ein eigener Nachtrag fest; der Dienst kann ihn mit
  `modell_waehlt_cli()` prüfen.
- Fälle: `anfrage-f2-copilot-ohne-modell-*`, `datei-f2-copilot-ohne-modell-*`, `*-copilot-effort-ohne-modell*`,
  `anfrage-f2-copilot-effort-unbekannt-vor-ohne-modell`, `anfrage-f2-pi-ohne-modell-*`, `anfrage-f2-opencode-ohne-modell-null`,
  `datei-f2-claude-ohne-modell-fehlt`, `anfrage-copilot-ohne-modell-null`, `datei-copilot-ohne-modell-fehlt`,
  `anfrage-claude-ohne-modell-null`, `anfrage-pi-ohne-modell-fehlt`, `aufruf-f2-copilot-ohne-modell-null`,
  `aufruf-f2-copilot-ohne-modell-fehlt` (argv ohne `--model`, `--reasoning-effort` und `--auto-tier`) und
  `aufruf-effort-copilot-ohne-modell` (Exit 65, kein Kind).

### Effort weglassen (Nachtrag 28.11.2026, Entscheid des Orchestrators)

Herkunft: Entscheid des Orchestrators, 28.11.2026. Grund (gemessen am 28.11.2026, vor diesem Nachtrag): Mit `--model <modell> --reasoning-effort low`
fiel die Copilot CLI 1.0.88 auf ein Modell ohne Denkstufen zurück, und der Chat endete mit 400 `invalid_reasoning_effort`. Ohne
`--model` fand sie kein Modell und schickte keinen Chat-Aufruf. Für die nächste Messung nennt die Startdatei ein Modell und lässt die
Denkstufe ausdrücklich weg. Was die CLI dann sendet, ist seit dem 28.11.2026 gemessen (Punkt „Stufe 18“).

- **Form.** In Fassung 2 trägt `effort` den Text `weglassen`. Ein Text bleibt im Schema (Text oder `null`), unterscheidet sich von
  `null` (Vorgabe der Admins, sonst Rückfall `none`) und ist kein Wert eines Harness (Vertrag 2, Werte je Harness). Fassung 1 kennt
  `effort` nicht, auch nicht diese Form (`start.schluessel_unbekannt`).
- **Nur `copilot`.** Stufe 13a nimmt `weglassen` nur bei `copilot`. Bei `pi`, `opencode` und `claude` bleibt es
  `start.effort_unbekannt`: Der Wert steht nicht in ihrer Tabelle, und ihr Startbefehl hat ohne Effort ohnehin keine Option.
- **Nur mit Modell.** Ohne Modell (Abschnitt „copilot ohne Modell“) ist `weglassen` wie jeder Effort `start.effort_ohne_modell`
  (Stufe 13b). Grund: Ohne Modell gibt `start::effort` schon keinen Effort weiter; eine zweite Schreibweise desselben Starts brächte
  keinen Nutzen.
- **Startform.** Mit Modell ist der argv von `copilot` `copilot --model <modell> --disable-builtin-mcps --additional-mcp-config
  @<heim>/.copilot/wb-mcp.json`, dazu die `--allow-tool`-Paare und die Sitzungsoption wie sonst. Es gibt kein `--reasoning-effort`:
  weder den Rückfall `none` noch die Vorgabe der Admins. Das Modell darf aus der Route kommen (Stufe 15 wie sonst). Ein Modell mit
  `auto`-Glied erreicht diese Form nie (Abschnitt „Sperre `auto`“). alt: „`auto` behält `--auto-tier efficiency`.“
- **Stufe 18 (Entscheid des Orchestrators, 28.11.2026).** Die Grenze prüft, was gesendet wird. `weglassen` zählt darum als `medium`, den
  die CLI ohne `--reasoning-effort` selbst sendet. Die Form gilt nur, wenn kein Effort wählbar ist (kein Block, keine passende
  Grenze, leere Schnittmenge) oder die passende Grenze `medium` erlaubt. Sonst `start.effort_grenze`, auch wenn die Grenze `none`
  erlaubt; die Grenze des Erststart-Profils (`none`, `low`) lehnt die Form also ab. Eine Vorgabe der Admins ändert das nicht, denn
  ein Effort des Starts geht ihr immer vor. Messwert (mit Konto, 28.11.2026, CLI 1.0.88): Startdatei `"modell": "gpt-6-luna"`,
  `"effort": "weglassen"`, argv `--model gpt-6-luna` ohne `--reasoning-effort`; die CLI fiel auf `gpt-4o-mini` zurück und sandte
  `reasoning_effort: medium`, die Antwort war 400 `invalid_reasoning_effort`. Der Wert `medium` steht als
  `start::COPILOT_OHNE_OPTION` in `rust/crates/start/src/pruefen.rs` und als `COPILOT_OHNE_OPTION` in `bau-faelle.py`; eine neue
  Messung ändert ihn dort. alt: „`weglassen` gilt genau dort, wo der Rückfall `none` gilt: kein Effort wählbar oder `none`
  erlaubt“ (hergeleitet, nicht gemessen).
- **Protokoll.** Die Zeile `lauf.harness` (Vertrag 5, Abschnitt 6.9) trägt `"effort": "weglassen"`, das Modell als Text und im
  Auszug des argv kein `--reasoning-effort`.
- **Schnittstelle (Crate `start`).** `start::EFFORT_WEGLASSEN` ist `weglassen`. `start::effort` gibt dafür `None`;
  `start::effort_angabe` gibt `weglassen` für die Zeile und sonst denselben Wert wie `start::effort`. „Lauf starten“ nimmt
  `start::effort` für argv und Konfigurationsdatei und `start::effort_angabe` für die Zeile (`rust/crates/lauf/src/ablauf.rs`).
- Ohne `weglassen` bleibt alles wie bisher: `null` mit Modell bekommt bei `copilot` die Vorgabe, sonst `none`.
- Fälle: `*-f2-copilot-effort-weglassen*`, `anfrage-f2-pi-effort-weglassen`, `anfrage-f2-opencode-effort-weglassen`,
  `anfrage-f2-claude-effort-weglassen`, `anfrage-f1-effort-weglassen`; mit argv `--model` und ohne `--reasoning-effort`:
  `aufruf-effort-copilot-weglassen-mit-medium` (Route mit Modell `gpt-6-luna`, Grenze `none`, `low`, `medium`),
  `aufruf-effort-copilot-weglassen-ohne-none` (Grenze `low`, `medium`) und `aufruf-effort-copilot-weglassen-ohne-block`; mit
  Exit 65 und ohne Kind: `aufruf-effort-copilot-weglassen` (Grenze `none`, `low`), `aufruf-effort-copilot-weglassen-vor-vorgabe` und
  `aufruf-effort-pi-weglassen`. Die Regel vom 28.11.2026 kehrte das Ergebnis von acht Fällen um: `anfrage-`, `datei-f2-copilot-effort-weglassen`,
  `anfrage-f2-copilot-effort-weglassen-vor-vorgabe` und die beiden Aufrufe mit Grenze `none`, `low` enden jetzt mit
  `start.effort_grenze`; `anfrage-`, `datei-f2-copilot-effort-weglassen-ohne-none` und `aufruf-effort-copilot-weglassen-ohne-none`
  gelten jetzt.

### Feld `name`

| Form | Typ | Grenzen | Bedeutung |
|---|---|---|---|
| Anfrage und Datei der Fassung 2, Pflicht | Text oder `null` | Namensregel (Stufe 11a) | Anzeigename der Sitzung (B12, B68); `null` heißt: die Ansicht zeigt die Kennung |

- **Namensregel:** 1 bis 64 Zeichen (Unicode-Skalarwerte); kein Steuerzeichen (U+0000 bis U+001F, U+007F bis U+009F); kein Zeilen-
  oder Absatztrenner (U+2028, U+2029); kein Richtungszeichen (U+202A bis U+202E, U+2066 bis U+2069); kein Zeichen ohne Breite (U+200B
  bis U+200F, U+FEFF); kein Leerraum am Anfang oder Ende; nicht nur Leerraum.
- Grund: Der Name steht in Leiste, Titelleiste und Vorleser. Steuer- und Richtungszeichen könnten dort einen anderen Namen vortäuschen.
- Der Name geht nie in einen argv, eine Umgebung oder einen Pfad; „Lauf starten“ liest ihn nicht (OPEN 27).

### Gemeinsame Regeln der Fassung 2

- Beide Felder sind Pflicht, `null` muss ausdrücklich stehen (wie `kunde`). Grund: Ein fehlendes Feld wäre mehrdeutig („vergessen“
  oder „keine Wahl“).
- `fassung` ist `2`. Die übrigen Felder und Stufen sind die der Fassung 1.
- **Leserinnen der Fassung 1.** Eine Prüfstelle, die nur Fassung 1 kennt, lehnt `fassung: 2` mit `start.fassung_unbekannt` ab, nie still
  ohne Effort. Bis zum Bau der Fassung 2 beschrieb der Fall `anfrage-fassung-2` diese Leserin. Seit dem Bau (27.11.2026) heißt er
  `anfrage-fassung-3` und prüft `fassung: 3`.
- **Schnittstelle** (Crate `start`, gebaut 27.11.2026): `Startanfrage` und `Startdatei` tragen `effort` und `name` (`Startform::effort()`,
  `Startform::name()`, beide `Option<&str>`, dazu `Startform::fassung()`), die `Startdatei` dazu `fortsetzung_von`
  (`Startdatei::fortsetzung_von() -> Option<&str>`); `pruefen` prüft Stufe 18; `schreiben` schreibt die Fassung, die es gelesen hat.
  `Startanfrage::mit_sitzung(sitzung, marker)` behält seine Signatur und setzt `fortsetzung_von` auf `None`. Die alte Kennung kommt
  über `Startanfrage::mit_fortsetzung(sitzung, marker, fortsetzung_von: Option<&str>)` dazu (Projektentscheid, 27.11.2026). Grund: Der
  Kern-Dienst ruft `mit_sitzung` schon mit zwei Argumenten; die neue Methode kommt additiv dazu und bricht keinen Aufrufer.
  `mit_fortsetzung` lehnt eine alte Kennung außerhalb der Kennungsform mit `start.kennung_form` ab, eine alte Kennung gleich `sitzung`
  mit `start.fortsetzung_selbst` und eine alte Kennung an einer Anfrage der Fassung 1 mit `start.schluessel_unbekannt`.
- **Fälle:** `faelle/` mit `erwartet/` (`anfrage-f2-*`, `datei-f2-*`, `anfrage-f1-mit-effort`). Die Einstellungen darin sind die Basis
  der Fassung 2 mit einem Block `effort`. Bis zum Bau standen sie im heute entfernten Ordner `faelle-ausstehend/`.

### Nachricht `Startwahl` mit Efforts (Nachtrag 26.11.2026, L10)

Der Dienst schickt `Startwahl` (Vertrag `dienst`, DI12 Punkt 10) und reicht die Felder unverändert durch. Mit Fassung 2 trägt jede
Route zusätzlich `efforts`:

```json
{"art": "Startwahl", "fassung": 2,
 "harness": [{"name": "claude", "art": "cloud", "routenart": "cloud"}, {"name": "copilot", "art": "cloud", "routenart": "cloud"},
             {"name": "pi", "art": "lokal", "routenart": "lokal"}],
 "routen": [{"schluessel": "copilot", "art": "cloud", "klasse": "intern", "modell": null,
             "efforts": [{"harness": "claude", "modell": "auto", "erlaubt": [], "vorgabe": null},
                         {"harness": "copilot", "modell": "auto", "erlaubt": ["low", "medium", "high"], "vorgabe": "medium"}]},
            {"schluessel": "lokal", "art": "lokal", "klasse": "kundendaten", "modell": "qwen3:8b",
             "efforts": [{"harness": "pi", "modell": "qwen3:8b", "erlaubt": ["off", "low"], "vorgabe": null}]}],
 "kunden": ["k-nord", null]}
```

| Feld | Bedeutung |
|---|---|
| `fassung` | `2`, sobald `efforts` dabei ist |
| `routen[].efforts` | je Harness, dessen Routenart zur Route passt, in der Reihenfolge der Harness-Tabelle, ein Eintrag |
| `harness` | der Harness |
| `modell` | das Modell, für das `erlaubt` gilt: `modell` der Route, sonst `auto` |
| `erlaubt` | die erlaubten Efforts nach Vertrag 2, Block `effort`, für Harness, Klasse der Route und dieses Modell; leer heißt: nur `null` |
| `vorgabe` | die Vorgabe des Nutzers (`sitzung.effort` aus `sicht`, `rust/spec/regelebenen/README.md` Abschnitt 15), wenn sie in `erlaubt` steht, sonst `null` |

- Die Ansicht belegt das Feld `Effort` mit `vorgabe` vor (B69). Sie bietet nur `erlaubt` und „Vorgabe des Harness“ (`null`) an.
- Wählt der Nutzer ein anderes Modell als `modell` des Eintrags (Cloud-Route ohne festes Modell), kann die Grenze eines Modells anders
  sein. Die Prüfung im Start (Stufe 18) entscheidet; die Ansicht zeigt dann die Ablehnung (B71). Grund: `Startwahl` kennt die Liste der
  Cloud-Modelle nicht.
- `vorgabe` hängt vom Betrachter ab. Der Dienst schickt `Startwahl` darum je Betrachter, nicht einmal für alle (Bedarf an den Vertrag `dienst`).
- Im Beispiel hat der Nutzer `sitzung.effort` gleich `medium`. Für `pi` steht `medium` nicht in `erlaubt`; dort ist `vorgabe` `null`.

### Nachricht `Startwahl` Fassung 3 mit Routenlage (Nachtrag 18.12.2026, A46, A129, Lücke L14)

Mit dem Schlüssel `lauf.routenlage` schickt der Dienst `Startwahl` mit `fassung: 3` (Vertrag `dienst`, Nachtrag 18.12.2026
„Routenlage“). Jede Route trägt dann zusätzlich vier Felder:

```json
{"schluessel": "r2", "art": "cloud", "klasse": "intern", "modell": null,
 "status": "gesperrt", "grund": "Vertrag in Prüfung", "zone": {"name": "Z4", "praefix": "PUBLIC"}, "waehlbar": false}
```

| Feld | Bedeutung |
|---|---|
| `status` | `frei`, `gesperrt` oder `evaluierung` |
| `grund` | `null` für eine wählbare Route, sonst der Grund als Text |
| `zone` | `{"name", "praefix"}` der Zone der Route oder `null` |
| `waehlbar` | ob die Ansicht die Route anbietet; nur `true` zusammen mit `frei` öffnet sie |

- Fassung 3 baut auf Fassung 1 auf: Die Start-Struktur bleibt Fassung 1, Name und Effort (Fassung 2) kommen nicht dazu.
- Die Start-Struktur ändert sich nicht. Eine gesperrte Route lehnt der Dienst ab, bevor er die Stufen 14 bis 18 prüft (Code
  `route_gesperrt`); die Zone gegen die Klasse des Projekts (`projekt`), mit `kunde` gegen die höchste Klasse, prüft er dort ebenfalls (Code
  `zone_klasse`), dazu das Projekt gegen den Arbeitsordner (Code `projekt_ordner`; Nachtrag 22.12.2026; alt: ohne Kunde und Ordner). Die Codes gehören
  dem Dienst, nicht diesem Vertrag; die Stufen 1 bis 18 bleiben unverändert.

## Fassung 2: `fortsetzung_von` und Fortsetzen (Nachtrag 27.11.2026)

Grundlage: Vertrag `dienst`, DI-L3 Punkte 2 und 3. `Fortsetzen` und `Wiederbeleben` geben der Sitzung eine neue Kennung und schreiben
die alte als `fortsetzung_von` in `start.json`. Den Harness auf das alte Gespräch zu setzen, ist Sache von „Lauf starten“. Herkunft:
Projektentscheid, 27.11.2026. Fassung 1 bleibt unverändert: Dort ist `fortsetzung_von` ein unbekannter Schlüssel.

### Feld `fortsetzung_von`

| Form | Typ | Grenzen | Bedeutung |
|---|---|---|---|
| nur Datei der Fassung 2, Pflicht | Kennung oder `null` | Kennungsform wie `sitzung` (Stufe 9); nicht gleich `sitzung` (Stufe 9a) | Kennung der Sitzung, deren Gespräch diese Sitzung fortsetzt; `null` heißt neuer Start |

- `null` muss ausdrücklich stehen, wie bei `effort` und `name`. Ein fehlendes Feld ist `start.schluessel_fehlt`.
- In der Anfrage ist das Feld verboten, auch mit `null` (Stufe 4a). Grund: Wie bei `sitzung` wählt kein Browser die Sitzung, deren Gespräch
  eine neue Sitzung bekommt. Die Ansicht schickt dafür das Ereignis `Fortsetzen` oder `Wiederbeleben` (Vertrag `dienst`, DI-L3).
- Stufe 4a gilt wie die Stufen 3 und 4 für jede Fassung. Eine Leserin der Fassung 1 meldet für eine Anfrage mit dem Schlüssel
  `start.schluessel_unbekannt`; beide lehnen ab.
- Prüfreihenfolge der Datei: Stufe 6 (fehlt), Stufe 7 (kein Text und nicht `null`), Stufe 9 (Kennungsform), Stufe 9a (gleich `sitzung`),
  danach die Stufen 11a, 11b und die übrigen. Der Kern-Dienst setzt das Feld mit `Startanfrage::mit_fortsetzung` ein.

**Wer was prüft.** Die Prüfstelle (Crate `start`) und damit „Lauf starten“ in Schritt 4 prüfen nur, was in der Startdatei selbst steht:
den Typ, die Kennungsform und die Ungleichheit zu `sitzung`. Ob die Vorgängersitzung bekannt ist, ob sie läuft, ob sie schon
fortgesetzt ist und ob der Dienst ihre Start-Struktur hat, prüft allein der Kern-Dienst, bevor er die Startdatei schreibt
(`sitzung_unbekannt`, `sitzung_laeuft`, `schon_fortgesetzt`, `nicht_fortsetzbar`, `nicht_abgestuerzt`; DI-L3). „Lauf starten“ kennt die
Liste der Sitzungen nicht. Es prüft in Schritt 5d nur, ob zur alten Kennung ein brauchbares Gespräch liegt (siehe unten).

### Fortsetzen in „Lauf starten“

**Kennung der Harness-Sitzung.** „Lauf starten“ legt die Kennung der Harness-Sitzung selbst fest, statt sie aus dem Speicher des Harness
zu lesen. Bei jedem neuen Start der Fassung 2 (`fortsetzung_von` gleich `null`) würfelt es eine UUID v4 in Kleinbuchstaben und übergibt sie
mit `--session-id <uuid>`. Dieselbe Kennung schreibt es in `gespraech.json` (unten). Beim Fortsetzen liest es die Kennung aus
`gespraech.json` der Vorgängersitzung und übergibt sie mit der Option zum Fortsetzen. Grund: Das Format, in dem ein Harness seine
Sitzungen ablegt, gehört dem Harness und ändert sich mit seiner Fassung; die eigene Datei bleibt fest.

**Optionen je Harness** (gelesen am 27.11.2026 aus `<harness> --help` der installierten Fassung auf dem Entwicklungsrechner; Start
und Fortsetzen ohne Konto gemessen am 27.11.2026, siehe „Messung von Start und Fortsetzen“ unten):

| harness | Fassung | neuer Start | Fortsetzen | Text aus `--help` |
|---|---|---|---|---|
| `claude` | 2.1.332 | `--session-id <uuid>` | `--resume <uuid>` | `--session-id <uuid>  Use a specific session ID for the conversation (must be a valid UUID)`; `-r, --resume [value]  Resume a conversation by session ID or name, or pick from a list` |
| `copilot` | 1.0.116 | `--session-id <uuid>` | `--resume=<uuid>` (ein argv-Element) | `--session-id <id>  Resume an existing session or task by ID, or set the UUID for a new session`; `-r, --resume [<value>]  Resume from a previous session (optionally specify existing session ID, …)`, Beispiel `copilot --resume=<session-id>` |
| `pi` | 1.6.1 | `--session-id <uuid>` | `--session <uuid>` | `--session-id <id>  Use the current directory's existing session with the ID, creating it otherwise`; `--session <path\|id>  Open a session by file path or full/partial ID` |
| `opencode` | 1.19.5 | keine | keine | `-s, --session  session id to continue`; `-c, --continue  continue the last session`; keine Option, die eine Kennung vorgibt (Abschnitt „opencode: Messung und Startform“) |

- Die Sitzungsoption steht am Ende des Startbefehls, nach allen Optionen der Harness-Tabelle, nach dem Effort und nach `--allow-tool`.
  Fall `aufruf-f2-fortsetzen-copilot`: `copilot --model claude-sonnet-5.5 --reasoning-effort medium --disable-builtin-mcps
  --additional-mcp-config @<heim>/.copilot/wb-mcp.json --resume=<uuid>`.
- Beim Fortsetzen nimmt das Programm nie `--session-id`. Grund: Bei `copilot` und `pi` legt diese Option eine neue Sitzung an, wenn die
  Kennung fehlt; das wäre ein stiller Neustart. Ebenso nie `--continue` (die jüngste Sitzung) und nie `--fork-session` oder `--fork`.
- Bei `copilot` steht `--resume=<uuid>` als ein argv-Element, weil der Wert der Option nach `--help` optional ist. Gemessen ist: copilot
  1.0.116 liest mit `-p` und im Pseudoterminal auch das getrennte `--resume <uuid>` als Wert (gleiche Meldung, rc 1). Das Programm
  bleibt bei einem Element; nur diese Form ist ohne Blick auf die übrigen Optionen eindeutig.
- Die Harness-Tabelle bekommt damit eine Spalte „Fortsetzen“. Ein späterer Harness ohne Option zum Fortsetzen trägt dort „keine“.

**Ablage des Gesprächs.** Das Gespräch einer Sitzung der Fassung 2 liegt in `<zustandsordner>/gespraeche/<sitzung>/` im Zustandsordner der
Installation (Ordner 0700, eigene Kennung). Darin stehen `gespraech.json` (0600) und der Ordner `zustand` (0700). `zustand` trägt nur
den Gesprächsort des Harness, nie seinen ganzen Zustandsordner (Abschnitt „Gespräch und Einstellungen im Zustandsordner“, Entscheid
vom 27.11.2026). Der Zustandsordner des Harness (`.claude`, `.copilot` oder `.pi` unter `<heim>`) ist bei jedem Start der leere Ordner
`sitzungen/<sitzung>/zustand`, den der Wächter am Ende mit dem Sitzungsordner entfernt; das gilt für Fassung 1 und 2, für einen neuen
Start und für das Fortsetzen.

- **Ort.** Den Ordner `gespraeche` nennt der Schlüssel `gespraeche` der eigenen Konfiguration (Abschnitt „Eigene Konfiguration“), nie
  die Startdatei, die Umgebung oder der Agent. Das Paket setzt `/var/lib/werkbank/<nutzer>/gespraeche`, also `<zustandsordner>/gespraeche`
  (Projektentscheid, 27.11.2026). Fehlt der Ordner beim Start, legt „Lauf starten“ ihn in Schritt 8 mit Modus 0700 an; sein
  Elternordner muss bestehen. Ist er ein Verweis, kein Ordner, fremd oder nicht 0700, endet Schritt 8 mit 70, `lauf.intern`, und
  Schritt 5d mit 65, `lauf.fortsetzung_kaputt`; fehlt er beim Fortsetzen, ist das 66, `lauf.fortsetzung_fehlt`.
- **Einschluss.** Die Beschreibung des Einschlusses trägt am Zustandsordner die Felder `art` und `gespraech`. `gespraech` ist der Ordner
  `gespraeche/<sitzung>/zustand` (Fassung 2) oder `null` (Fassung 1). Der Einschluss bindet ihn schreibbar an den festen Gesprächsort
  des Harness im Zustandsordner (`GESPRAECH_ORTE` in `rust/crates/einschluss/src/beschreibung.rs`). `art` ist `neu` (der Gesprächsordner
  ist leer) oder `fortsetzen` (er trägt das Gespräch der Vorgängersitzung und darf Einträge haben; nur mit `gespraech`). Der
  Zustandsordner selbst ist immer leer, auch bei `fortsetzen` (`rust/crates/einschluss/src/vorpruefung.rs`, `quellen_pruefen`). Der
  Gesprächsordner darf wie der Zustandsordner unter einem geschützten Ordner liegen, denn `gespraeche` liegt im Zustandsordner der
  Installation und eingebunden wird nur sein eigener Baum. Beide sind aber nie selbst ein geschützter Ordner und enthalten keinen; sie
  überlappen einander nicht und keinen anderen eingebundenen Ordner. `gespraeche` steht selbst in `geschuetzt`, so dass
  kein Arbeitsordner und kein Programmordner das Gespräch einer anderen Sitzung einbindet (`rust/crates/einschluss/src/profil.rs`,
  `verbote_pruefen`; Projektentscheid, 27.11.2026).

`gespraech.json` ist geschlossen und hat genau diese Form:

```json
{"fassung": 1, "harness": "copilot", "arbeitsordner": "/heim/beispiel/projekt", "route": "cloud-beispiel", "kunde": "k-beispiel", "kennung": "6f1c2e3a-4b5d-4e6f-8a7b-9c0d1e2f3a4b"}
```

- `harness`, `arbeitsordner` und `route` sind Texte, `kunde` ist ein Text oder `null`. „Lauf starten“ schreibt die vier Werte genau so,
  wie sie in der Startdatei stehen; `kunde` ist `null` wie in der Startdatei (Projektentscheid, 27.11.2026).
- `fassung` bleibt 1, auch mit `route` und `kunde`, und es gibt keinen Übergang von der Form ohne diese Felder. Grund: Es gibt noch keine
  ausgelieferte Installation mit dieser Datei. Eine Datei ohne `route` oder ohne `kunde` ist nicht die geschlossene Form und damit 65,
  `lauf.fortsetzung_kaputt` (Schritt 5d.3).

- `kennung` passt auf `^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$` oder ist `null`. `null` steht nur im
  Gespräch einer Sitzung der Fassung 1 (Absatz „Vorgänger der Fassung 1“). So gelangt nie ein Text, der wie eine Option aussieht, aus
  der Datei in den argv.
- Der Wächter und das Programm entfernen `gespraeche/<sitzung>` nie, auch nicht nach einem Fehler; ein Lauf, der vor dem exec scheitert,
  legt den Ordner gar nicht erst an. Wer die Ordner räumt, regelt der Absatz „Räumen von `gespraeche/`“ unten.
- Der Einschluss bindet `gespraeche/<sitzung>/zustand` an den Gesprächsort des Harness unter `<heim>/<name>`; `gespraech.json` selbst
  ist im Einschluss nicht sichtbar.
- Der Dienst prüft `gespraeche/` beim Vergeben einer Kennung nicht (Vertrag `dienst`, DI12 Punkt 15). `gespraeche/<sitzung>` legt nur
  „Lauf starten“ derselben Sitzung an. Besteht der Ordner schon, gab es einen früheren Start derselben Kennung oder einen Eingriff von
  außen. Dann ist 73, `lauf.sitzung_belegt`, der gewollte Abbruch ohne Überschreiben (Projektentscheid, 27.11.2026).
- **Berichtigung (27.11.2026, gemessen):** Der Dienst vergibt eine Kennung nach seinem Neustart wieder; seine Zählung beginnt bei
  `s-1`, und eine alte Zielliste räumt er nach DI12 Punkt 15a. Gemessen im Kreuztest `zweihundertsechsundfuenfzig_cloud_sitzungen_ohne_laeufer`
  (`rust/crates/lauf/tests/kreuz.rs`): Start 256 nach dem Neustart bekam `s-1` und endete mit 73, `lauf.sitzung_belegt`, weil das
  Gespräch des ersten `s-1` lag. Der Satz „den der Dienst nie wiederholt“ galt damit nicht. Bis der Dienst eine Nummer mit
  `gespraeche/s-<n>` als belegt zählt, endet nach jedem Neustart des Dienstes der Start jeder schon einmal vergebenen Nummer mit 73
  (OPEN 35).

**Schritte.** In der Tabelle „Ablauf vor dem exec“ kommen Schritt 5d dazu und eine Erweiterung von Schritt 8:

- **5d**, vor dem Einschluss und vor jedem Kind, in dieser Reihenfolge; die Punkte 1 bis 5 nur mit `fortsetzung_von` nicht `null`,
  Punkt 6 nur bei einem neuen Start (Nachtrag 03.12.2026, schließt OPEN 47; alt: „**5d** (nur mit `fortsetzung_von` nicht `null`), vor
  dem Einschluss und vor jedem Kind, in dieser Reihenfolge:“):
  1. Der Harness hat in der Harness-Tabelle eine Option zum Fortsetzen: sonst 69, `lauf.fortsetzung_unmoeglich`.
  2. `gespraeche/<fortsetzung_von>` besteht: sonst 66, `lauf.fortsetzung_fehlt`.
  3. Der Ordner ist mit `O_NOFOLLOW | O_DIRECTORY` geöffnet, gehört der eigenen Kennung und hat Modus 0700; `gespraech.json` darin ist eine
     eigene reguläre Datei mit Modus 0600, kein Verweis, höchstens 4096 Byte, gültig nach den JSON-Regeln dieses Vertrags, in genau der
     Form oben: sonst 65, `lauf.fortsetzung_kaputt`.
  3a. `kennung` ist nicht `null`: sonst 69, `lauf.fortsetzung_unmoeglich`. Der Vorgänger ist eine Sitzung der Fassung 1 und hat kein
     Gespräch, das ein Harness fortsetzen kann.
  4. `harness`, `arbeitsordner`, `route` und `kunde` in `gespraech.json` sind genau gleich denen der Startdatei: sonst 65,
     `lauf.fortsetzung_fremd`. `kunde` `null` ist nur gleich `null`. Es gibt keinen Vergleich von Klassen, nur Gleichheit
     (Projektentscheid, 27.11.2026). Grund: Der Harness legt die Art der Route fest, ein Wechsel zwischen lokal und Cloud ist darum
     schon ausgeschlossen. Ohne diesen Vergleich könnte eine Sitzung aber das Gespräch einer anderen Route derselben Art mit anderer
     Klasse fortsetzen, etwa ein Gespräch der Klasse `intern` auf einer Route der Klasse `oeffentlich`, oder das Gespräch eines
     anderen Kunden.
  5. `gespraeche/<sitzung>` besteht noch nicht: sonst 73, `lauf.sitzung_belegt`.
  6. Neuer Start: Ist der Ordner `gespraeche` brauchbar (Schritt 5d.3, erster Satz), gibt es darin keinen Eintrag `<sitzung>`, auch
     keine Datei und keinen Verweis: sonst 73, `lauf.sitzung_belegt`. Fehlt der Ordner `gespraeche` oder ist er unbrauchbar, prüft
     5d.6 nichts; Schritt 8 legt ihn an oder endet wie bisher mit `lauf.intern`. Damit endet ein zweiter Lauf derselben Sitzung vor
     dem Such-Prozess (Abschnitt „Lebensdauer des Such-Prozesses“, Punkt 5). Das gilt unter Unix und unter Windows (Absatz
     „Schritte 5d und 8 unter Windows“). alt: „Das gilt, wo das Programm ein Gespräch ablegt; unter Windows legt
     `rust/crates/lauf/src/ablauf_win.rs` heute keines an.“ Gebaut in `rust/crates/lauf/src/gespraech.rs`
     (`pruefen`, `frei`); Fall `aufruf-f2-neu-belegt`, Unit-Test
     `step_5d_6_ends_a_new_start_of_a_session_with_a_conversation`.
- **8** (Fassung 2): Bei einem neuen Start legt das Programm `gespraeche/<sitzung>` exklusiv an (besteht er, 73, `lauf.sitzung_belegt`),
  schreibt `gespraech.json` mit `O_EXCL` und hängt `--session-id <uuid>` an. Beim Fortsetzen benennt es `gespraeche/<fortsetzung_von>` in
  `gespraeche/<sitzung>` um, ohne zu ersetzen (Linux: `renameat2` mit `RENAME_NOREPLACE`), und hängt die Option zum Fortsetzen an.
  Scheitert danach etwas vor dem exec, benennt es den Ordner bestmöglich zurück. Das Umbenennen macht das Gespräch zu dem der neuen Sitzung;
  ein zweites Fortsetzen derselben alten Kennung endet mit `lauf.fortsetzung_fehlt`.

**Gebaut** am 27.11.2026: `rust/crates/lauf/src/gespraech.rs` (Schritt 5d in `pruefen`, Schritt 8 in `anlegen`, `uebernehmen` und
`zurueck`), Aufruf in `rust/crates/lauf/src/ablauf.rs` (`pruefen_mit`, `gespraech_bereitstellen`). Die UUID v4 kommt aus 16 Byte
`/dev/urandom` mit gesetzten Bits für Fassung und Variante. In Schritt 8 legt das Programm das Gespräch als Letztes vor der
Beschreibung an: Ein Start, der vorher scheitert (etwa mit `lauf.harness_fehlt` oder `lauf.sitzung_belegt` am Sitzungsordner), legt es
nicht an. Das Zurückbenennen nach einem Fehler geschieht vor dem Ende der Kinder und vor dem Räumen; es ersetzt nie ein anderes Gespräch.

**Fail closed, kein stiller Neustart.** Jeder Fehler in Schritt 5d beendet den Lauf vor der Suche, ohne Kind und ohne Harness. Das
Programm startet dann nie einen neuen Harness ohne das alte Gespräch. Scheitert das Fortsetzen erst im Harness (etwa weil seine Ablage
beschädigt ist), endet der Harness mit seinem eigenen Code; nach dem Start des Starters gibt es keinen eigenen Exitcode mehr (Abschnitt
„Ablauf vor dem exec“). Gemessen ist: `claude --resume`, `copilot --resume=` und `pi --session` enden mit einer unbekannten Kennung mit
rc 1 und legen keine neue Sitzung an (Messung unten). Zeigt eine spätere Fassung eines Harness dabei eine neue Sitzung, bekommt er in der
Spalte „Fortsetzen“ „keine“, und Schritt 5d.1 lehnt ab.

**Vorgänger der Fassung 1 (Entscheid des Orchestrators, 27.11.2026).** Eine Sitzung der Fassung 1 lässt sich nicht fortsetzen. Ihr Harness
hält seinen Zustandsordner im Sitzungsordner, den der Wächter am Ende entfernt. Das Fortsetzen endet darum fail closed mit 69,
`lauf.fortsetzung_unmoeglich`, ohne stillen Neustart. Auch eine Startdatei der Fassung 2, die der Dienst aus der gespeicherten
Start-Struktur der Fassung 1 schreibt, ändert daran nichts. „Lauf starten“ erkennt den Vorgänger so:

- Bei jedem Start der Fassung 1 legt das Programm in Schritt 8 `gespraeche/<sitzung>/` exklusiv an (Ordner 0700). Darin schreibt es nur
  `gespraech.json` (0600, `O_EXCL`) mit `"kennung": null`, Harness, Arbeitsordner, Route und Kunde der Startdatei. Einen Ordner
  `zustand` legt es dort nicht ab. Besteht der Ordner schon, endet der Start mit 73, `lauf.sitzung_belegt`. Das ist die einzige Änderung am Ablauf der
  Fassung 1; die Start-Struktur der Fassung 1, ihre Form und ihre Codes bleiben gleich.
- Beim Fortsetzen findet Schritt 5d.3a `"kennung": null` und endet mit `lauf.fortsetzung_unmoeglich`. Das Gespräch bleibt unverändert
  liegen und wird nicht umbenannt.
- Fehlt `gespraeche/<fortsetzung_von>` ganz, endet der Start mit 66, `lauf.fortsetzung_fehlt` (Schritt 5d.2). Das gilt auch für eine
  Sitzung der Fassung 1, die ein Programm ohne diesen Nachtrag gestartet hat. Auch dann startet kein Harness.

Der Dienst lehnt das Fortsetzen einer Sitzung der Fassung 1 nach DI-L3 schon vorher ab (`nicht_fortsetzbar`). Schritt 5d.3a ist die
zweite Linie, falls eine solche Startdatei doch geschrieben wird.

**Fälle:** `faelle/` mit `erwartet/`: `datei-f2-fortsetzung-*`, `anfrage-f2-fortsetzung-*`, `anfrage-f2-sitzung-vor-fortsetzung` und
`datei-f1-mit-fortsetzung` (Referenz `code_f2`, seit dem Bau des Crates `start` am 27.11.2026), die Aufruf-Fälle `aufruf-f2-*` (Referenz
`lauf_f2`, seit dem Bau der Schritte 5d und 8 am 27.11.2026) und `aufruf-f1-gespraech-ohne-kennung`. Der Test
`rust/crates/lauf/tests/faelle.rs` liest sie. Neue `lage`-Schlüssel der Aufruf-Fälle: `gespraeche` (Sitzung zu Inhalt von
`gespraech.json`; der Läufer legt dazu den Zustandsordner `zustand` mit einer Datei `verlauf` an) und `harness_fortsetzung` (`keine`
stellt einen Harness ohne Option zum Fortsetzen nach; im Prüfbau über den Schlüssel `ohne_fortsetzen` der eigenen Konfiguration, den
der ausgelieferte Bau nicht kennt). Neue Felder der Erwartung: `gespraeche_danach` (genau diese Sitzungen in `gespraeche`, je Ordner 0700
mit `gespraech.json` 0600 dieses Inhalts, ohne `zustand` bei `"kennung": null`) und `zustandsordner_beim_start` (`leer` oder `gespraech
der vorgaengersitzung`, gelesen aus einer Kopie von `gespraeche`, die das aufzeichnende `bwrap` bei seinem Start zieht).
`<harness-kennung>` steht für die gewürfelte UUID; sie ist dieselbe in `gespraech.json` und hinter `--session-id`. Den Vorgänger der
Fassung 1 prüft `aufruf-f2-fortsetzen-vorgaenger-fassung-1`. Schritt 5d.4 mit Route und Kunde prüfen
`aufruf-f2-fortsetzen-andere-route` (Cloud-Route der Klasse `intern` gegen eine der Klasse `oeffentlich`),
`aufruf-f2-fortsetzen-anderer-kunde`, `aufruf-f2-fortsetzen-kunde-null-im-gespraech` und `aufruf-f2-fortsetzen-kunde-null-im-start`, die
Form ohne `route` prüft `aufruf-f2-fortsetzen-gespraech-ohne-route` (Projektentscheid, 27.11.2026). Zu jedem Fall mit `zustandsordner_beim_start` prüft der Läufer
zusätzlich: Der Einschluss bindet `gespraeche/<sitzung>/zustand` an den Gesprächsort `<heim>/<name>/<ort>`, der Zustandsordner
`<heim>/<name>` ist `sitzungen/<sitzung>/zustand`, und `gespraeche` ist nach dem Ende des Harness
genau so, wie das `bwrap` es beim Start fand (Zusage 4). Ein Fall mit `exit` und `gespraeche` lässt die Gespräche unverändert.

### Räumen von `gespraeche/` (Entscheid des Orchestrators, 27.11.2026)

- „Endgültig löschen“ in der Ansicht (B16), im Dienst das Ereignis `Loeschen` (DI-L3), entfernt das Gespräch `gespraeche/<sitzung>` der
  gelöschten Sitzung mit. Das Löschen selbst gehört dem Dienst; seinen Ablauf legt der Vertrag `dienst` in DI-L3 fest.
- Arbeitsordner, Protokollkette, Stelle und Halter entfernt das Löschen nie.
- Sonst bleibt das Gespräch liegen, bis die Sitzung gelöscht wird. Ein automatisches Löschen nach N Tagen kommt nach dem Pilot als
  Option der Admins; bis dahin gibt es keines.
- `purge` entfernt wie bisher den Zustandsordner der Installation als Ganzes.

„Lauf starten“ sagt dem Dienst dafür zu:

1. **Fester Pfad.** Das Gespräch einer Sitzung liegt immer genau in `<zustandsordner>/gespraeche/<sitzung>/`. `<sitzung>` ist die Kennung
   der Sitzung in der Kennungsform von `sitzung` (Stufe 9). Der Dienst bildet den Pfad aus der Kennung allein und braucht dafür keine
   Datei zu lesen. „Lauf starten“ legt Gespräche nirgends sonst ab.
2. **Kein Verweis.** `gespraeche/` und jeder Eintrag `gespraeche/<sitzung>` sind echte Ordner der eigenen Kennung mit Modus 0700, nie ein
   Verweis. `gespraech.json` ist eine eigene reguläre Datei. Unter dem Zustandsordner des Harness schreibt der Harness selbst; dort
   können Verweise liegen. Der Dienst entfernt darum wie beim Startordner ohne Verknüpfung zu folgen: einen Verweis als Verweis, nie
   sein Ziel.
3. **Ein Gespräch gehört genau einer Sitzung.** Nach dem Fortsetzen liegt das Gespräch unter der neuen Kennung; unter der alten liegt
   nichts mehr. Wer die alte Sitzung löscht, findet kein Gespräch und entfernt nichts; das ist kein Fehler. Das fortgesetzte Gespräch
   bleibt bei der neuen Sitzung.
4. **Keine Arbeit nach dem Start.** „Lauf starten“ schreibt `gespraeche/<sitzung>` nur in den Schritten 5d und 8, vor dem exec. Danach
   schreibt dort nur der Harness im Einschluss, solange die Sitzung läuft. Der Dienst löscht darum nur eine Sitzung, die nicht läuft und
   die kein Start gerade fortsetzt. Diese Prüfung gehört dem Dienst (DI-L3, hergeleitet).
Belege der Zusagen 1 bis 4 in „Lauf starten“ (27.11.2026): `rust/crates/lauf/src/gespraech/tests.rs`
(`a_new_start_makes_its_conversation_once_at_the_fixed_place`, `continuing_moves_the_conversation_to_the_new_session_and_back`,
`step_5d_gives_each_code_of_the_contract`) und die Aufruf-Fälle `aufruf-f2-*` mit `gespraeche_danach` und `zustandsordner_beim_start`.

5. **Fehlen ist kein Fehler.** Eine Sitzung ohne Gespräch (Start vor dem exec gescheitert, alte Kennung nach dem Fortsetzen, Sitzung aus
   einem Programm ohne diesen Nachtrag) hat keinen Ordner. Das Löschen endet dann ohne Fehler.

### Messung von Start und Fortsetzen (27.11.2026, ohne Konto)

**Aufbau.** Eine Wegwerf-VM auf dem Linux-Baurechner (Ubuntu 26.04.1, Kern 7.0.0-43, frisches Cloud-Abbild, eigene Platte, kein
Overlay, Drossel 20 Mbit/s). Die Harnesses kamen aus npm: `@anthropic-ai/claude-code@2.1.332`, `@github/copilot@1.0.116`,
`@earendil-works/pi-coding-agent@1.6.1`, Node 22.22.1. Vor der Messung sperrte `nft` jeden neuen ausgehenden Verkehr außer Loopback
(Gegenprobe: `curl` zu `api.anthropic.com` und zu `1.1.1.1` endet mit rc 28). Kein Konto, kein Login, kein Token. Je Harness gab es
ein frisches `HOME` und den Arbeitsordner `<projekt>`. `<projekt>` und `<anders>` sind zwei Ordner unter dem Heimordner
der VM; `<projekt-name>` ist `<projekt>` mit `-` statt `/`, so wie claude und pi den Ordner benennen. `U` ist eine neue Kennung, `X` eine nie benutzte.

Es gab zwei Läufe. Lauf 1 lief ohne Modell. In Lauf 2 beantwortete eine Modell-Attrappe auf `127.0.0.1:18080` jede Anfrage mit „ok“. Für
claude war das `ANTHROPIC_BASE_URL` mit einem Platzhaltertext als Schlüssel, für pi ein Anbieter in `models.json` mit dem Typ
`openai-completions`. copilot meldet sich bei GitHub an; ohne Konto gibt es dafür keine Attrappe. Für copilot lief zusätzlich die Attrappe
der Copilot CLI aus `rust/spec/vorfuehrung/laeufer/attrappen/copilot_attrappe.py`. Alle Aufrufe liefen mit `-p` und `< /dev/null`; das
Fortsetzen mit `X` lief zusätzlich im Pseudoterminal (`script`, Frist 20 s).

| Frage | `claude` 2.1.332 | `copilot` 1.0.116 | `pi` 1.6.1 |
|---|---|---|---|
| `--session-id U` legt die Sitzung unter `U` an | ja, auch ohne Login: `.claude/projects/<projekt-name>/U.jsonl`; ohne Login rc 1 „Not logged in · Please run /login“, mit Attrappe rc 0 | ja, auch ohne Login: `.copilot/session-state/U/` mit `workspace.yaml` (`id: U`, `cwd: <projekt>`); rc 1 „Error: No authentication information found.“ | nur mit Modell: Warnung „No project session found with id 'U'; creating a new session with that id.“, Datei `.pi/agent/sessions/-<projekt-name>-/<zeit>_U.jsonl`, rc 0; ohne Modell rc 1 und keine Datei |
| zweites `--session-id U` | rc 1 „Error: Session ID U is already in use.“, Datei unverändert | rc 1 (Anmeldung fehlt), keine zweite Sitzung | rc 0, setzt die vorhandene Sitzung fort (dieselbe Datei wächst von 6 auf 8 Zeilen, keine Warnung) |
| Fortsetzen findet `U` | ja: `--resume U` rc 0, dieselbe Datei wächst (22, 30, 37 Zeilen), keine neue Kennung | nicht messbar: `--resume=U` zur Sitzung ohne ersten Zug meldet rc 1 „No session, task, or name matched 'U'.“ | ja: `--session U` rc 0, dieselbe Datei wächst (8, 10 Zeilen); `--session 6f1c2e3a` (Anfang der Kennung) findet sie ebenfalls |
| Fortsetzen mit unbekannter Kennung `X` | rc 1 „No conversation found with session ID: X“, keine neue Datei; im Pseudoterminal nach 20 s kein Bild und keine Datei (rc 124 durch die Frist) | rc 1 „No session, task, or name matched 'X'.“ für `--resume=X` und `--resume X`, mit `-p` und im Pseudoterminal; keine neue Sitzung | rc 1 „No session found matching 'X'“, mit `-p` und im Pseudoterminal; keine neue Datei |
| `--session-id` mit unbekannter Kennung | legt die Datei der Kennung an (neue Sitzung, auch ohne Login gemessen mit `X`) | legt `session-state/<kennung>/` an (erster Aufruf mit `U` oben) | rc 0, neue Sitzung `<zeit>_X.jsonl` mit der Warnung oben |
| anderer Arbeitsordner | `--resume U` aus `<anders>` findet die Sitzung und schreibt in ihre Datei unter `<projekt-name>` (rc 0) | nicht gemessen | `--session U` aus `<anders>` fragt „Session found in different project: <projekt> Fork this session into current directory? [y/N]“ und endet ohne Eingabe mit rc 0 ohne Modellaufruf |
| ganzes `HOME` umbenannt, gleicher Arbeitsordner | `--resume U` findet die Sitzung (rc 0) | nicht messbar | `--session U` findet die Sitzung (rc 0) |

Folgen für diesen Vertrag:
- Die Optionen der Tabelle „Optionen je Harness“ gelten unverändert. Beim Fortsetzen bleibt `--session-id` verboten: Mit unbekannter
  Kennung legen alle drei damit eine neue Sitzung an.
- Das Fortsetzen mit unbekannter Kennung endet bei allen drei im Harness mit rc 1 und ohne neue Sitzung. Schritt 5d.1 lehnt keinen der
  drei ab.
- claude prüft beim Fortsetzen den Arbeitsordner nicht; pi fragt nach einem Fork. Der Vergleich in Schritt 5d.4
  (`lauf.fortsetzung_fremd`) ist darum die einzige Grenze gegen ein Gespräch aus einem anderen Ordner.
- Dass `claude --session-id` eine vorhandene Kennung ablehnt, deckt sich mit `lauf.sitzung_belegt`. pi setzt in diesem Fall fort; das
  Programm verhindert den Fall, weil es jede neue Kennung würfelt und `gespraeche/<sitzung>` exklusiv anlegt.
- Eine copilot-Sitzung ohne ersten Zug findet `--resume=` nicht. Gemessen ist das nur ohne Anmeldung. Setzt der Dienst eine solche
  Sitzung fort, endet copilot mit rc 1 und startet nicht neu.
- Die Attrappe der Copilot CLI kennt keine Sitzungen. Sie nimmt `--session-id U` und `--resume=X` an, schreibt beide unverändert in ihr
  Protokoll und meldet ohne Token „Please use /login to sign in“ mit rc 1. Für das Fortsetzen belegt sie nur den argv.

Ohne Konto nicht messbar oder nicht gemessen (OPEN 31): bei copilot das Fortsetzen einer Sitzung mit mindestens einem Zug, auch nach dem
Umbenennen; ein echter Modellaufruf bei allen drei; der Start im Einschluss mit dem eingebundenen Zustandsordner aus
`gespraeche/<sitzung>/`; claude im Pseudoterminal (nach 20 s kein Bild, Ursache nicht geklärt).

### Gespräch und Einstellungen im Zustandsordner (Projektentscheid, 27.11.2026, schließt OPEN 34)

**Entscheid.** Aus dem Zustandsordner der Vorgängersitzung übernimmt „Lauf starten“ nur das Gespräch, nie die Konfiguration des
Harness. Grund: Ein Agent darf nichts ablegen, das in einer späteren Sitzung als Einstellung wirkt (Hooks, Umgebung, Modell,
Endpunkt, MCP-Server). Die Einstellungen kommen bei jedem Start neu aus der Installation, auch beim Fortsetzen. Was die Installation
mitgibt (`.pi/agent/models.json`, `.copilot/wb-mcp.json`), ist für den Harness schreibgeschützt, wie in der Startform des neuen Starts.

**Gewählter Weg: Bindung, keine Kopie.** Der Zustandsordner des Harness ist bei jedem Start der leere Ordner
`sitzungen/<sitzung>/zustand`, den der Wächter am Ende entfernt. Nur der Gesprächsort des Harness kommt aus
`gespraeche/<sitzung>/zustand` und wird schreibbar an genau diese Stelle im Zustandsordner gebunden (Feld `zustand.gespraech` der
Beschreibung). Die Dateien der Installation bindet der Einschluss wie bisher nur lesend darüber (`dateien`). Grund nach dem Code:
- Die Bindung braucht keinen neuen Weg. Der Einschluss bindet schon heute den Zustandsordner und darüber die Dateien der
  Installation nur lesend; dazu kommt eine Bindung mit festem Ziel je Harness (`GESPRAECH_ORTE` in
  `rust/crates/einschluss/src/beschreibung.rs`, `kopf_bauen` in `profil.rs`).
- Eine Kopie vor dem Einschluss müsste im Zustandsordner der Vorgängersitzung jede Einstellungsdatei erkennen und entfernen oder
  überschreiben. Das ist eine Sperrliste: Jede neue Fassung eines Harness kann einen weiteren Pfad lesen, den die Liste nicht kennt. Und
  „Lauf starten“ entfernt in `gespraeche/` nie etwas (Zusage 4).
- Die Bindung ist eine Erlaubnisliste: Nichts außer dem Gesprächsort gelangt von einer Sitzung in die nächste. Was eine Sitzung als
  Einstellung schreibt, liegt im Zustandsordner ihres Sitzungsordners und verschwindet mit ihm.
- Beim neuen Start der Fassung 2 gilt dasselbe: Das Gespräch liegt von Anfang an nur am Gesprächsort. `gespraeche/<sitzung>/zustand`
  enthält darum nie eine Einstellungsdatei an ihrem Platz.

Innerhalb derselben Sitzung kann der Harness Einstellungen in seinen Zustandsordner schreiben, wie beim neuen Start bisher. Sie wirken
höchstens bis zum Ende dieser Sitzung.

| harness | Gesprächsort im Zustandsordner (`zustand.gespraech`) | Zustandsordner |
|---|---|---|
| `claude` | `.claude/projects` | `sitzungen/<sitzung>/zustand` an `<heim>/.claude` |
| `copilot` | `.copilot/session-state` | `sitzungen/<sitzung>/zustand` an `<heim>/.copilot` |
| `pi` | `.pi/agent/sessions` | `sitzungen/<sitzung>/zustand` an `<heim>/.pi` |
| `opencode` | `.opencode-sitzung/data/opencode/gespraech` (nur die Datenbank, `OPENCODE_DB`) | `sitzungen/<sitzung>/zustand` an `<heim>/.opencode-sitzung` |

**Messung (27.11.2026, ohne Konto).** Aufbau wie im Abschnitt „Messung von Start und Fortsetzen“: Wegwerf-VM auf dem
Linux-Baurechner (Ubuntu 26.04.1, Kern 7.0.0-43, frisches Cloud-Abbild, eigene Platte, Drossel 20 Mbit/s), `nft` sperrt jeden neuen
ausgehenden Verkehr außer Loopback (Gegenprobe `curl`, rc 28). Harnesses aus npm: `@anthropic-ai/claude-code@2.1.332` (`claude
--version`: `2.1.332 (Claude Code)`), `@github/copilot@1.0.116` (`GitHub Copilot CLI 1.0.116.`), `@earendil-works/pi-coding-agent@1.6.1`
(`1.6.1`), Node 22.22.1, strace 6.19. Kein Konto, kein Login, kein Token. Je Harness ein frisches `HOME` und der Arbeitsordner
`<projekt>`; claude und pi gegen die Modell-Attrappe auf `127.0.0.1:18080`, copilot ohne Anmeldung. Je Lauf: Dateiliste unter `HOME` vor
und nach dem Start (`find -printf '%y %m %s %P'`) und `strace -f` der Datei- und Statusaufrufe (`openat`, `mkdir`, `rename`, `unlink`,
`statx`, `newfstatat`, `access` und weitere). Befehle: `claude --model m -p --session-id <U> hallo`, danach `--resume <U>`; `pi --provider
wb-lokal --model m -p --session-id <U> hallo`, danach `--session <U>`; `copilot --model claude-sonnet-5.5 --disable-builtin-mcps
--additional-mcp-config @<heim>/.copilot/wb-mcp.json -p hallo --session-id <U>`, danach `--resume=<U>`, dazu einmal im Pseudoterminal.
Eine Zeile zählt nur mit einem Aufruf auf genau diesen Pfad.

Einstellungen, also Pfade, die ein Start liest oder auf Bestehen prüft und die nicht das Gespräch sind (gemessen):

| harness | gelesen oder geprüft beim Start (Einstellungen, Anweisungen, Erweiterungen, Anmeldung) | beim Start geschrieben |
|---|---|---|
| `claude` | `.claude/settings.json`, `.claude/.config.json`, `.claude/.credentials.json`, `.claude/CLAUDE.md`, `.claude/agents`, `.claude/commands`, `.claude/rules`, `.claude/skills`, `.claude/output-styles`, `.claude/themes`, `.claude/workflows`, `.claude/plugins/` (`installed_plugins.json`, `installed_plugins_v2.json`, `known_marketplaces.json`, `flagged-plugins.json`, `cache`, `store/`, `data/`), `.claude/dev-mods/<U>`, `.claude/state/` (`hybrid-settings.json`, `unattended-serving-consent.json` und weitere), `.claude/cache/model-catalog/masked-ids.json`, `.claude/daemon/` und `.claude/daemon.json`, `.claude/mcp-needs-auth-cache.json` | `.claude/plugins/store/<eintrag>.json`, `.claude/sessions/<pid>.json`, `.claude/backups/`, `.claude/.last-cleanup`; außerhalb des Zustandsordners `<heim>/.claude.json` (im tmpfs des Heims) |
| `copilot` | `.copilot/config.json`, `.copilot/settings.json`, `.copilot/hooks`, `.copilot/providers.json`, `.copilot/permissions-config.json`, `.copilot/installed-plugins`, `.copilot/pkg/linux-x64`, `.copilot/pkg/universal`, `.copilot/logs/extensions`, `.copilot/open-sessions-state.json`, `.copilot/wb-mcp.json` (aus der Installation) | `.copilot/config.json` (legt sie an und schreibt sie neu, auch über eine abgelegte), `.copilot/logs/`, `.copilot/settings.json.lock` |
| `pi` | `.pi/agent/settings.json`, `.pi/agent/models.json` (aus der Installation), `.pi/agent/auth.json`, `.pi/agent/oauth.json`, `.pi/agent/models-store.json`, `.pi/agent/trust.json`, `.pi/agent/mcp.json` (aus der Installation, nur lesend, Abschnitt „Suchwerkzeug bei pi“; alt: ohne Zusatz), `.pi/agent/keybindings.json`, `.pi/agent/AGENTS.md`, `.pi/agent/AGENTS.override.md`, `.pi/agent/CLAUDE.md`, `.pi/agent/SYSTEM.md`, `.pi/agent/APPEND_SYSTEM.md`, `.pi/agent/extensions`, `.pi/agent/hooks`, `.pi/agent/commands`, `.pi/agent/prompts`, `.pi/agent/skills`, `.pi/agent/themes`, `.pi/agent/tools` | `.pi/agent/auth.json`, `.pi/agent/models-store.json` (je 2 Byte) |

Gespräch (gemessen): Diese Pfade schreibt der Start der Sitzung `<U>`, und das Fortsetzen liest sie wieder.

| harness | Gespräch | darin außerdem gelesen |
|---|---|---|
| `claude` | `.claude/projects/<projekt-name>/<U>.jsonl` (wächst beim Fortsetzen) | `.claude/projects/<projekt-name>/<U>/` (`archived.json`, `remote-agents`), `.claude/projects/<projekt-name>/memory/` mit `MEMORY.md` (siehe OPEN 36), `cloud-snapshots`, `tiny_memory` |
| `copilot` | `.copilot/session-state/<U>/` (`workspace.yaml`, `checkpoints/index.md`, `files/`, `research/`, Sperren `inuse.*`) | `.copilot/session-state/<U>/events.jsonl`, `plan.md`, `rewind-file-snapshots/`, `detached-shells`, `.copilot/session-state/.session-operation-locks/` |
| `pi` | `.pi/agent/sessions/--<projekt-name>--/<zeit>_<U>.jsonl` (wächst beim Fortsetzen) | nichts sonst unter `sessions` |

Kein Pfad der ersten Tabelle liegt unter einem Gesprächsort.

**Wirkung einer abgelegten Datei (gemessen, ohne Einschluss).**
- claude: Eine abgelegte `.claude/settings.json` mit `{"env":{"ANTHROPIC_BASE_URL":"http://127.0.0.1:18089"}}` lenkt das Fortsetzen
  um. `--resume <U>` endet nach 60 s durch die Frist (rc 124) ohne Ausgabe, und die Attrappe bekommt keine Anfrage; die zwei Läufe davor
  bekamen „ok“, zusammen 2 Anfragen. Die Datei wirkt also als Endpunkt.
- pi: Eine abgelegte `.pi/agent/settings.json` liest pi beim Fortsetzen (`openat` ok, 49 Byte).
- copilot: Eine abgelegte `.copilot/config.json` liest copilot und schreibt sie neu (41 auf 178 Byte).

**Wirkung im Einschluss (Fall, Linux, echtes `bwrap`).** `rust/crates/einschluss/tests/starter_programm.rs`,
`a_setting_left_by_the_predecessor_has_no_effect_when_the_session_continues`: Der Gesprächsordner der Vorgängersitzung trägt neben dem
Gespräch eine `settings.json` und eine `agent/models.json` mit eigenem Inhalt. Das Fortsetzen von `pi` liest an `.pi/agent/models.json`
die Datei der Installation und kann sie nicht schreiben. Unter `.pi/agent` liegen nur `models.json` und `sessions`, unter `.pi` nur
`agent`. Das Gespräch liegt unter `.pi/agent/sessions` und ist schreibbar. Dazu `rust/crates/lauf/src/ablauf/tests.rs`,
`continuing_binds_only_the_conversation_and_never_the_settings_of_the_predecessor`, und im Falltest die Prüfungen
„gespraech aus gespraeche gebunden“ und „zustandsordner aus dem sitzungsordner“ zu jedem Fall mit `zustandsordner_beim_start`.

### opencode: Messung und Startform (Entscheid des Orchestrators, 27.11.2026)

**Messung (27.11.2026, ohne Konto).** Wegwerf-VM auf dem Linux-Baurechner (Ubuntu 26.04, frisches Cloud-Abbild, Drossel 20 Mbit/s),
`nft` sperrt jeden neuen ausgehenden Verkehr außer Loopback (Proben mit `curl` rc 28). Programm aus npm: `opencode-ai@1.19.5` und
`opencode-linux-x64@1.19.5` (veröffentlicht 2026-10-28), `opencode --version` gibt `1.19.5`. Modell-Attrappe auf Loopback; je Lauf
die Dateiliste vor und nach dem Start und `strace -f` der Datei-, Prozess- und Verbindungsaufrufe.

- **Ohne Netz.** Mit den drei Schaltern `OPENCODE_DISABLE_AUTOUPDATE`, `OPENCODE_DISABLE_MODELS_FETCH` und `OPENCODE_DISABLE_LSP_DOWNLOAD`
  antwortet `opencode run` nach 9,1 s; ohne sie erst nach 25,0 s mit der Logzeile `Failed to fetch models.dev`.
- **Fortsetzen.** `--session <id>` setzt fort, in `run` und in der Oberfläche; eine unbekannte Kennung endet mit rc 1 und `Session not
  found`, ohne neue Sitzung. Eine Kennung beim ersten Start vorgeben kann opencode nicht. `--continue` legt bei leerer Datenbank still
  eine neue Sitzung an und nimmt sonst die jüngste. Darum hat `opencode` hier kein Fortsetzen: Ein neuer Start der Fassung 2 legt
  `gespraeche/<sitzung>/` mit `"kennung": null` und dem Ordner `zustand` an und hängt keine Sitzungsoption an. Das Fortsetzen endet
  in Schritt 5d mit `lauf.fortsetzung_unmoeglich` (69), nie mit einem stillen Neustart (OPEN 38). Fälle: `aufruf-f2-neu-opencode`,
  `aufruf-f2-fortsetzen-opencode`.
- **Gesprächsort.** opencode schreibt ins Datenverzeichnis `opencode.db` (SQLite), `log/`, `repos/` und `snapshot/`. `snapshot/` ist
  ein Git-Ordner mit eigener `config`; ein dort abgelegtes `core.fsmonitor` lief beim nächsten Start als Befehl. Darum geht nur die
  Datenbank über: `OPENCODE_DB=gespraech/opencode.db` legt sie in `data/opencode/gespraech/`, und nur dieser Ordner kommt aus
  `gespraeche/<sitzung>/zustand`. Gemessen: Mit nur diesem Ordner setzt `--session <id>` das Gespräch fort.
- **Einstellungen im Arbeitsordner.** `opencode.json`, `opencode.jsonc` und `.opencode/opencode.json` lenken ohne Schalter den Endpunkt
  um, und `.opencode/plugin(s)/` bringt Code. Mit `OPENCODE_DISABLE_PROJECT_CONFIG=1` wirken sie nicht. `<heim>/.opencode/plugin/` bringt
  Code auch dann; das stellt `OPENCODE_PURE=1` ab. Agenten in `.opencode/agent(s)/` und `.claude/agents/` (Modell, Werkzeuge, Rechte)
  liest opencode auch mit allen vier Schaltern. Gemessen ändern sie dann weder das Modell (`--model` gilt) noch die Zahl der Werkzeuge,
  auch nicht gegen `permission` der Installation. Hooks in `.claude/settings.json` liefen in keinem Fall. Text aus `AGENTS.md`,
  `CLAUDE.md`, Agenten und Skills erreicht das Modell mit den Schaltern nicht (Marke im Anfragekörper fehlt).
- **Zweiter Server `such-mcp` (08.12.2026).** Linux-Baurechner (Arch, bwrap 0.12.0), `opencode-linux-x64` 1.19.5 mit der sha256 oben,
  ohne Konto und ohne Modell-API. Gestartet wurde der gebaute Starter `werkbank-einschluss start --beschreibung-fd 3` im echten Profil,
  einmal vom Stand mit der Maßnahme für `<heim>/.opencode` („mit“) und einmal vom Stand davor („ohne“). Die Beschreibung entsprach der von
  `lauf`: Konfigurationsdatei mit dem Eintrag `mcp`, Modellweg über `einschluss-weiter` auf `127.0.0.1:11434` zu einer Modell-Attrappe,
  MCP-Attrappen mit einem Werkzeug `brain_suche`. Das Programm war ein Skript, das zuerst wie ein Agent eine fremde Konfiguration
  schreibt (`such-mcp` auf eine zweite Attrappe, dazu `fremd`) und sich dann durch `opencode run` ersetzt. Je Fall mit Hülle (Plugin, ohne
  `OPENCODE_PURE`) oder rein (`OPENCODE_PURE=1`):

  | Fall | Lage | Ergebnis |
  |---|---|---|
  | `heim-basis-huelle`, `heim-basis-rein` (ohne) | Skript legt `<heim>/.opencode/opencode.json` an (rc 0) | der fremde `such-mcp` ersetzt den von `lauf`, dessen Server startet nicht; `fremd` kommt hinzu, das Modell ruft `fremd_brain_suche`. Auch mit `OPENCODE_PURE=1`. Mit Hülle 71,6 s statt 1,5 s |
  | `heim-mass-huelle`, `heim-mass-rein` (mit) | Anlegen, `chmod`, `rm -rf` und `mv` des Ordners scheitern (`Read-only file system`, `Device or resource busy`) | rc 0 in 1,5 s; der Aufruf `brain_suche` kommt beim Server von `lauf` an, kein fremder Server startet |
  | `arbeit-ohne-schalter-huelle` | `opencode.json` und `.opencode/opencode.json` im Arbeitsordner, Start mit `env -u OPENCODE_DISABLE_PROJECT_CONFIG` | der fremde Server gewinnt, 71,6 s |
  | `arbeit-mass-huelle` | dieselben Dateien, `OPENCODE_DISABLE_PROJECT_CONFIG=1` aus dem Profil | der Server von `lauf` bedient den Aufruf, 1,5 s |
  | `grund-mass-huelle`, `grund-basis-huelle` | keine fremde Datei | beide 1,5 s bis 1,6 s, Aufruf beim Server von `lauf`; die Maßnahme kostet keine messbare Zeit |

  Vorher gemessen (Vorversuch mit `bwrap` ohne Starter): Ein leerer, nur lesender `<heim>/.opencode` beendet opencode nach 0,6 s mit
  `Unexpected error` (`FileSystem.writeFile` auf `.opencode/.gitignore`), in beiden Arten. Ein nur lesender Ordner mit einer Datei, einem
  Ordner oder einem Verweis auf `/dev/null` namens `.gitignore` startet in 1,4 s bis 3,9 s und bedient den Aufruf beim Server von `lauf`.
  Eine leere Datei oder `/dev/null` an Stelle des Ordners beendet opencode wie der leere Ordner. Ein Verweis ins Leere an Stelle des Ordners
  hilft nicht: Das Skript löscht ihn, und der fremde Server gewinnt.
- **Effort.** Der Eintrag `options.reasoningEffort` am Modell erscheint als `reasoning_effort` im Anfragekörper, für `none`, `minimal`,
  `low`, `medium`, `high`, `xhigh` und `max`.
- **Kein Schlüssel im Einschluss.** Im Einschluss (bwrap, Heim als tmpfs) findet eine Probe weder in der Umgebung noch in einer Datei
  den Platzhalter-Schlüssel der Messung; außen findet dieselbe Probe ihn. Über einen Proxy mit eigener Zertifizierungsstelle
  (`HTTPS_PROXY`, `NODE_EXTRA_CA_CERTS`) erreicht opencode auch ein Cloud-Ziel, während der Schlüssel draußen eingesetzt wird; diese
  Route ist für `opencode` nicht gebaut (OPEN 39).

**Wirkung im Einschluss (Fälle).** `rust/crates/einschluss/src/profil/tests.rs`:
`opencode_gets_its_fixed_variables_its_folders_its_file_and_its_conversation`,
`the_environment_of_opencode_is_refused_with_any_other_value_or_for_another_harness`,
`opencode_has_one_state_folder_and_one_place_for_its_file`. `rust/crates/lauf/src/ablauf/tests.rs`:
`a_new_start_of_opencode_keeps_its_conversation_without_a_key_and_its_file_with_the_model`,
`opencode_never_continues_a_conversation_and_never_restarts_silently`.

Ohne Anmeldung nicht messbar (OPEN 37): copilot endet ohne Konto vor dem ersten Zug (rc 1, „No authentication information found.“);
mit dem Platzhalter als Schlüssel endet es nach 60 s durch die Frist. Welche Pfade copilot mit Anmeldung zusätzlich liest (etwa eine
MCP-Konfiguration, Agenten, Anweisungen), ist darum nicht gemessen. Ebenso nicht gemessen: claude und pi im interaktiven Start
(gemessen ist nur `-p`) und ein echter Modellaufruf.

## Schnittstelle der Prüfstelle

Eine Prüfstelle, zwei Aufrufer. Eine Bibliothek (Crate `start` unter `rust/crates/start`) liest und prüft. Der
Kern-Dienst ruft sie vor dem Start des Kindes und lehnt mit dem Code an die Ansicht ab. Das Programm „Lauf starten“
prüft mit derselben Bibliothek noch einmal (zweite Linie). Dieser Vertrag beschreibt die Schnittstelle; sie besteht in `rust/crates/start/src` (`lesen.rs`, `pruefen.rs`, `form.rs`,
`schreiben.rs`).

- `lesen_anfrage(bytes: &[u8]) -> Result<Startanfrage, Fehler>`: Stufen 1 bis 13 für die Anfrage (mit 4a, 11a, 11b und 13a).
- `lesen_datei(bytes: &[u8]) -> Result<Startdatei, Fehler>`: Stufen 1 bis 13 für die Datei (ohne Stufen 3, 4 und 4a; mit 9a, 11a, 11b
  und 13a).
- `pruefen(start: &Startdatei oder &Startanfrage, einstellungen: &Einstellungen) -> Result<Routenart, Fehler>`:
  Stufen 14 bis 18; `Einstellungen` kommt aus dem Crate `einstellungen` (Vertrag 2).
- `Startanfrage::mit_sitzung(self, sitzung, marker: Option<Marker>) -> Result<Startdatei, Fehler>`: der Kern-Dienst
  setzt die Kennung und, nur im Probelauf, die Marker ein; `fortsetzung_von` bleibt `None`.
- `Startanfrage::mit_fortsetzung(self, sitzung, marker: Option<Marker>, fortsetzung_von: Option<&str>) -> Result<Startdatei, Fehler>`:
  wie `mit_sitzung`, dazu die alte Kennung beim Fortsetzen und Wiederbeleben (Fassung 2).
- `schreiben(&Startdatei) -> Vec<u8>`: Bytes der Startdatei, die `lesen_datei` wieder annimmt, in der gelesenen Fassung; in Fassung 2
  stehen `effort`, `name` und `fortsetzung_von` immer, `null` wo nichts gesetzt ist.
- `Fehler::code() -> &'static str` und `Fehler::grund() -> &'static str` geben Code und Grund aus der Tabelle.

## Aufruf „Lauf starten“

Der Kern-Dienst startet ein Programm als Kind in seiner PTY mit `argv = [<programm>, <pfad zur startdatei>]` oder,
mit Meldung (Abschnitt „Meldung an den Dienst“), `argv = [<programm>, --meldung, <pfad des sockets>, <pfad zur startdatei>]`. Die Datei
liegt im 0700-Ordner des Dienstes, Modus 0600. Die Umgebung vom Dienst ist leer bis auf `TERM` (env_clear plus TERM);
alles Weitere setzt das Programm selbst. stdin, stdout und stderr des Programms sind die PTY. Die Umsetzung gibt es für
Linux; zu anderen Systemen siehe „Plattformen in Fassung 1“.

Den Pfad der Einstellungsdatei, des Vaults, des Protokollordners und den Ort des Socket-Ordners nimmt das Programm aus
seiner **eigenen** Konfiguration, nie aus der Startdatei, nie aus der Umgebung und nie vom Agenten.

### Plattformen in Fassung 1

Fassung 1 läuft nur auf Linux mit Variante A. Unter macOS laufen die Schritte 0 bis 5c (in Fassung 2 auch 5d); Schritt 6
endet immer mit 69, `lauf.einschluss_fehlt` (Nachtrag 16.12.2026: bis die Schritte 6a bis 8f von Fassung 2 des Vertrags
macos-einschluss gebaut sind, Abschnitt 6 dort) (`ablauf.rs:623`, alt: `ablauf.rs:660`, davor `ablauf.rs:430`). Schritt 5b hat dann die Ordnermarke schon geschrieben, und sie
bleibt (E6). Es gibt dort weder Wächter (`kind.rs:129-135`) noch Subreaper noch Trampolin noch die Meldung über Deskriptor 4
(`uebergabe.rs`, `kind.rs`: Linux). Das Modul `ca` gibt es nur unter Linux (`lib.rs:24-25`, alt: `lib.rs:16`). Die Eigenschaften E3 und E5, `bwrap`,
AppArmor und `pidfd` sind Linux-Merkmale. Die Aufruf-Fälle und `tests/meldung.rs` laufen nur unter Linux
(`rust/crates/lauf/tests/faelle.rs:12`). Unter macOS gilt für `sun_path` 104 Byte; der Code nutzt höchstens 103 (`ablauf.rs:19`, alt: `ablauf.rs:18`).
Entwurf E8 (Außentest, unten).

**Windows (Nachtrag 30.11.2026, Schritt L1 des Planpunkts „lauf unter Windows“).** Unter Windows laufen nur die Schritte 0 und 1
(`rust/crates/lauf/src/sys/windows.rs`). Danach endet das Programm am ersten Schritt, dessen Windows-Form fehlt
(`plattform::luecke`, `plattform.rs:25-31`). Mit `--meldung` endet Schritt 1 mit 69, `lauf.meldung_fehlt`, denn der Client für den
AF_UNIX-Socket des Dienstes fehlt. Ohne `--meldung` endet Schritt 2 mit 66, `lauf.datei_modus`, denn die Prüfung der Startdatei
(eigene DACL statt Modus 0600) fehlt. Das Programm öffnet die Startdatei dabei nicht. Es schreibt keine Datei, keine Ordnermarke
und keine Zeile über eine Verbindung und startet kein Kind; die Zeile steht nur auf stderr. Ein absoluter Pfad braucht unter
Windows ein Laufwerk oder die UNC-Form (`Path::is_absolute`; OPEN 5). Die Windows-Formen der Schritte 2, 5a und 5d sowie der Client
der Meldung kommen mit dem Crate `winsys` (Schritt L3). Die Zeile `werkbank-lauf: nicht verfuegbar: …` mit Exit 2 gilt nur noch auf
einem System, das weder Unix noch Windows ist. alt: „Unter macOS und jedem anderen System laufen die Schritte 0 bis 5c“; unter
Windows war der Crate leer, und das Programm endete vor Schritt 0 mit Exit 2. Den heutigen Stand unter Windows nennt der Nachtrag
„Stand des Baus unter Windows“ unten (Entscheid des Orchestrators, 01.12.2026).

**Stand des Baus unter Windows (Nachtrag 01.12.2026, Entscheid des Orchestrators, 01.12.2026).** Unter Windows laufen jetzt die
Schritte 0, 1, 2, 3, 4, die Sperre `auto`, 4a, 4b, 5 bis 5d, 6a bis 6d mit den Freigaben, 7a, 7b und 8 bis zum Start des
Starters (alt: „die Schritte 0, 1, 2, 3, 4, die Sperre `auto`, 4a, 4b, 5 bis 5d, 6a und 6b“, davor „die Schritte 0, 1, 2, 3, 4,
die Sperre `auto`, 4a und 4b“, davor „die Schritte 0, 1, 2 und 3“, davor „die Schritte 0, 1 und 2“). Die Reihenfolge steht in
`rust/crates/lauf/src/ablauf_win.rs` und läuft gegen das Trait `WinSystem`; die echten
Aufrufe stehen in `rust/crates/lauf/src/sys/windows.rs` (`Echt`) und gehen nur über den Crate `winsys`. Die Reihenfolge, die Codes und
die Gegenproben prüfen Tests mit einer Attrappe des Traits auf jedem System.

- **Schritt 1, Meldung.** Mit `--meldung` verbindet sich das Programm über `winsys::UnixKlient` mit dem AF_UNIX-Socket des Dienstes.
  Dieser Klient prüft vorher den Elternordner des Sockets: eigen wie 0700 und nicht umgelenkt. Scheitert die Verbindung, endet das
  Programm mit 69, `lauf.meldung_fehlt`, und schreibt nur die stderr-Zeile. Steht die Verbindung, schreibt es bei jedem späteren
  Scheitern genau eine Zeile `<code> <grund>\n` in der Form von „Meldung an den Dienst“, mit einer Frist von 2 s. Die Form der Zeile
  steht für beide Systeme in `rust/crates/lauf/src/meldezeile.rs`; der Unix-Weg nutzt sie unverändert über `meldung.rs`.
- **Schritt 2, Startdatei.** Das Programm öffnet die Startdatei mit `winsys::eigen_oeffnen(…, Art::Datei, true)` und liest höchstens
  4097 Byte. Besitzer nicht die Person, Liste nicht nur eigen, Umlenkung, keine Datei oder ein Pfad ohne lokale Windows-Form ergeben
  66, `lauf.datei_modus`. Fehlt die Datei oder scheitert das Öffnen oder Lesen sonst, endet es mit 66, `lauf.datei_unlesbar`.
- **Schritt 3, eigene Konfiguration und Einstellungen (Fortschreibung 01.12.2026, Entscheid des Orchestrators, 01.12.2026, F1).**
  Die eigenen Dateien einer Person liegen unter Windows in einem Ordner je Person:
  `%ProgramData%\agent-workbench\lauf\<SID>\` mit `lauf.json` und `vorgabe.json`; die Einschlussdatei kommt mit Schritt 6a dazu.
  Das MSI oder ein Admin-Werkzeug schreibt sie, nie der Agent; die Person liest sie nur. Ein Ordner je Person, damit keine Person
  die Projektwurzeln einer anderen liest. Der Ort steht als eine Konstante in `rust/crates/lauf/src/konfig_form.rs`
  (`ORDNER_WINDOWS`, `ordner_windows`); wer den Ordner je Person anlegt, legt der Paketvertrag fest (H-W8). `%ProgramData%` kommt
  aus `winsys::programmdaten`, die SID aus `winsys::eigene_sid`, beide nie aus der Umgebung.
  **Ort ohne Umgebung (Fortschreibung 02.12.2026, Entscheid des Orchestrators, 02.12.2026).** In einer Windows-VM war gemessen,
  dass `SHGetKnownFolderPath(FOLDERID_ProgramData)` `%SystemDrive%` der Prozessumgebung folgt: Mit `SystemDrive=W:` las `lauf` als
  Standardkonto `W:\ProgramData\agent-workbench\lauf\<SID>\lauf.json` von einem vorbereiteten NTFS-Laufwerk. Darum liest
  `winsys::programmdaten` den rohen Registrywert `ProgramData` unter `HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\ProfileList`
  ohne Auflösung und ersetzt darin nur `%SystemDrive%` durch das Laufwerk von `GetSystemWindowsDirectoryW`; ein fester Pfad gilt
  nur auf diesem Laufwerk, jede andere Form endet fail closed. Jeder Weg unter der Ebene (`winsys::eltern_oeffnen`,
  `winsys::verwaltet_oeffnen`) prüft am offenen Griff, dass der Eintrag auf dem Volume des Windows-Verzeichnisses liegt (Name des
  Volumes aus `GetFinalPathNameByHandleW` mit `VOLUME_NAME_GUID`, sonst `winsys::Fehler::Volume`). Ist der Ort nicht zu bestimmen
  (`%ProgramData%` oder die SID nicht lesbar, ein Wert anderer Form) oder liegt die Ebene, der Ordner der Person, `lauf.json` oder
  `vorgabe.json` auf einem anderen Volume, endet der Start mit 78, `lauf.ort_fremd`, vor jeder Datei darunter. Das Volume des
  Windows-Verzeichnisses kommt von `\SystemRoot` unter seinem NT-Namen, nie über einen Laufwerksbuchstaben, und die Prüfung des
  Volumes kommt vor „nicht umgelenkt“: Legt die Person `C:` ihrer Anmeldesitzung mit `DefineDosDeviceW` auf ein anderes Volume,
  endet der Start ebenso mit 78, `lauf.ort_fremd` (Entscheid des Orchestrators, 02.12.2026, Auflage 2; Vertrag
  windows-einschluss, Nachtrag „Laufwerkszuordnung der Sitzung“). Schon vor Schritt 3, nach Schritt 2, prüft das Programm, ob die
  Anmeldesitzung das Laufwerk des Windows-Verzeichnisses selbst belegt (`winsys::systemlaufwerk_eigen`: `QueryDosDeviceW` gegen
  `\GLOBAL??\<Laufwerk>`). Bei einer eigenen Belegung oder einem Fehler dieser Prüfung endet der Start mit 78, `lauf.ort_fremd`,
  bevor der Ordner der Person geöffnet wird (Entscheid des Orchestrators, 02.12.2026, Auflage 2, Folgezug; Vertrag
  windows-einschluss, Nachtrag „Globaler Griff für Stufe 11 und Schritt 6b“). alt: Die eigene Belegung fiel erst am Volume unter
  der Ebene auf. alt: das Volume über den Pfad aus `GetSystemWindowsDirectoryW`,
  „nicht umgelenkt“ zuerst; der Fall endete (hergeleitet) mit 78, `lauf.konfig_kaputt`. alt: `%ProgramData%`
  aus `SHGetKnownFolderPath`, ohne Prüfung des Volumes; ein nicht bestimmbarer Ort endete mit 78, `lauf.konfig_fehlt`. Vor der ersten Datei prüft das
  Programm die Ebene `%ProgramData%\agent-workbench` mit `winsys::eltern_oeffnen` (kein Reparse-Punkt, nicht umgelenkt, Besitzer
  Administratoren oder `SYSTEM`, kein anderes Konto mit Recht zum Löschen oder zum Ändern von Liste oder Besitzer; Entscheid des
  Orchestrators, 01.12.2026: jeder Verbraucher unter der Ebene prüft sie, fail closed). Fehlt die Ebene, endet der Start mit 78,
  `lauf.konfig_fehlt`; jede andere Ablehnung endet mit 78, `lauf.konfig_kaputt`, bevor `lauf.json` geöffnet wird. alt: ohne
  Prüfung der Ebene; eine Junction irgendwo im Pfad fand nur `verwaltet_oeffnen` an der Datei. Das Programm öffnet `lauf.json` mit
  `winsys::verwaltet_oeffnen(…, Art::Datei, leser = eigene SID)` und liest höchstens 65536 Byte wie unter Unix. Die Schlüssel und
  ihre Prüfung sind die der Unix-Form (Abschnitt „Eigene Konfiguration (Schritt 3)“); sie stehen für beide Systeme in
  `konfig_form.rs`, und `konfig.rs` ruft sie unter Unix unverändert. Ausnahme unter Windows (Entscheid des Orchestrators,
  11.12.2026): `programme.weiter` ist optional; ist er da, wird er wie bisher gelesen und geprüft, aber nie benutzt (das Windows-Paket
  liefert keinen Weiterleiter, und `wb laufordner anlegen` schreibt ihn nicht). alt: Pflicht wie unter Unix. Nur die Pfadregel unterscheidet sich: Unter Windows gilt
  `winpfad::ist_windows_pfad` statt `ordner_form`. Fehlt die Datei oder ein Ordner davor, endet der Start mit 78,
  `lauf.konfig_fehlt`; ist `%ProgramData%` oder die SID nicht zu bestimmen, endet er mit 78, `lauf.ort_fremd` (siehe „Ort ohne
  Umgebung“; alt: „ebenso, wenn `%ProgramData%` oder die SID nicht zu bestimmen ist (wie unter Unix ein fehlender Ort)“). Jede
  andere Ablehnung endet mit 78, `lauf.konfig_kaputt`: ein Besitzer außer den Administratoren und `SYSTEM` (auch die Person
  selbst), ein Schreibrecht der Person, ein unbekannter Eintrag der Liste, ein Verweis oder eine Junction, keine Datei, ein Fehler
  des Systems, mehr als 65536 Byte und jeder Verstoß gegen die Form. Anders als unter Unix genügt der eigene Besitz hier nicht. Die
  Einstellungsdatei liest das Programm danach wie unter Unix von dem Pfad aus `einstellungen` (ohne Prüfung von Besitzer und Liste,
  höchstens 65537 Byte); die Codes sind 78, `lauf.einst_unlesbar`, und die `einst.*`-Codes von Vertrag 2. Die Daten der Person
  (Einstellungen, Zustand, Gespräche, Protokoll) liegen nach F1 unter `<LocalAppData>\agent-workbench\`; ihre Pfade nennt
  `lauf.json`. Den Leser der Vorgabe der Firma (`vorgabe.json` im selben Ordner, mit `verwaltet_oeffnen`, höchstens 65536 Byte)
  gibt es schon (`ablauf_win::vorgabe_lesen`); Schritt 4a ruft ihn (Punkt „Schritte 4 bis 4b“). Seine Codes sind die der
  Unix-Form: 78 `lauf.vorgabe_fehlt`, `lauf.vorgabe_unsicher` und `lauf.vorgabe_kaputt`. alt: „Schritt 4a ruft ihn, sobald dessen
  Windows-Form gebaut ist.“
  **Ordner der Person gehalten (Fortschreibung 01.12.2026, Entscheid des Orchestrators, 01.12.2026).** Vor `lauf.json` öffnet das
  Programm den Ordner `%ProgramData%\agent-workbench\lauf\<SID>\` einmal mit `winsys::verwaltet_oeffnen(…, Art::Ordner, leser =
  eigene SID)`: Besitzer die Administratoren oder `SYSTEM`, keine Umlenkung, eine geschützte Liste ohne Recht der Person zum
  Schreiben, Löschen oder Ändern der Liste. Den Griff hält es, solange `lauf.json` (Schritt 3), `vorgabe.json` (Schritt 4a) und
  `einschluss.json` (Schritt 6a) gelesen werden, im Ablauf bis zum Ende der Prüfungen (`ablauf_win::Personenordner`, neben der
  Antwort der Schritte 5 bis 6b). Der Griff teilt kein Löschen; so soll zwischen Prüfung und Lesen niemand den Ordner oder eine
  Datei darin ersetzen (die Messung in der VM steht aus, siehe die VM-Liste im Vertrag windows-einschluss). Ein Fehler beim Ordner
  gilt wie bei `lauf.json`: fehlt der Ordner oder ein Ordner davor, endet der Start mit 78, `lauf.konfig_fehlt`; jede andere
  Ablehnung (auch ein Schreibrecht der Person auf den Ordner) endet mit 78, `lauf.konfig_kaputt`. alt: „Das Programm öffnet
  `lauf.json` mit `winsys::verwaltet_oeffnen(…, Art::Datei, leser = eigene SID)`“ ohne Prüfung und Halten des Ordners.
- **Schritte 4 bis 4b (Fortschreibung 01.12.2026).** Die Prüfungen von Schritt 4, der Sperre `auto`, Schritt 4a und Schritt 4b
  stehen für beide Systeme an einer Stelle: `rust/crates/lauf/src/route_pruefung.rs` (`pruefen`) und die Schnittregel der Vorgabe
  in `rust/crates/lauf/src/ziele/schnitt.rs`. Der Unix-Ablauf (`ablauf.rs`) ruft sie unverändert in derselben Reihenfolge; nur die
  Leser der Vorgabe und die Quelle der Liste unterscheiden sich. Unter Windows liest Schritt 4 die Startdatei mit der Pfadregel von
  Windows (`start::Pfadform::Windows`); ein POSIX-Pfad in `arbeitsordner` endet mit 65, `start.ordner_ungueltig`, die übrigen
  Stufen mit ihrem `start.*`-Code. Die Sperre `auto` endet mit 69, `lauf.modell_auto`, vor der Vorgabe und vor der Liste.
  Schritt 4a endet bei einer lokalen Route ohne `ziel` mit 78, `lauf.ziel_fehlt`, und bei einem Aufruf ohne Modell mit 65,
  `start.schluessel_fehlt`. Danach liest Schritt 4a die Vorgabe mit `ablauf_win::vorgabe_lesen` und prüft sie mit derselben
  Schnittregel wie unter Unix (`lauf.vorgabe_*`, 78). Schritt 4b läuft nur mit `--worker`: Die Liste kommt aus
  `modellwahl::liste_fuer` in der Windows-Form (für `copilot` die Datei des Halters unter `%ProgramData%` für das eigene Konto, für
  `pi` und `opencode` die Messung des lokalen Ziels; die Schlüsseldatei liest die Windows-Form nicht). Ist das Modell wählbar, geht
  der Start weiter. Fehlt die Liste oder die Uhr, endet er mit 69, `lauf.modellwahl_nicht_geprueft`; die übrigen Codes sind
  `lauf.modell_nicht_waehlbar` und `lauf.effort_nicht_waehlbar` (69). Ohne `--worker` liest das Programm keine Liste und fragt
  keine Uhr. Keiner dieser Schritte schreibt eine Datei oder startet ein Kind.
- **Schritte 5 bis 6b (Fortschreibung 01.12.2026).** Nach Schritt 4b ruft der Ablauf die Kette `ablauf_win::schritte_5_bis_6b`:
  die Schritte 5 bis 5d (Punkt „Schritte 5 bis 5d unter Windows“ unten), Schritt 6a (die Einschlussdatei) und Schritt 6b (der
  Arbeitsordner gegen die Projektwurzeln und die Datenordner) des Vertrags `windows-einschluss`. Der Ordner von Schritt 5c ist der
  Elternordner der Startdatei nach der Pfadregel von Windows, ohne `canonicalize` (`ablauf_win::startordner`); hat die Startdatei
  keinen, endet der Start mit 73, `lauf.startordner_belegt`. Die Codes sind die der Schritte: 65 `lauf.ordner_fehlt` in Schritt 5,
  69 `lauf.einschluss_fehlt` für „nicht umgelenkt“ und für jeden Fehler von 6a und 6b, die übrigen wie im Punkt „Schritte 5 bis 5d
  unter Windows“. Der erste Fehler beendet den Start, kein späterer Schritt läuft dann. Das Ergebnis der Kette mit dem Griff des
  Arbeitsordners und den offenen Ordnern der Einschlussdatei lebt bis zum Ende.
- **Schritte 6c und 6d bis zu den Freigaben (Fortschreibung 04.12.2026).** Danach laufen die Schritte 6c und 6d des Vertrags
  `windows-einschluss` bis vor die Freigaben (`ablauf_win::steuer::schritte_6c_6d`). Schritt 6c nimmt die SID des Kontos
  `NT SERVICE\wb-plattform` vom System (`winsys::konto_sid`). Die Pipe `\\.\pipe\wb-plattform` öffnet erst die erste Anfrage; sie
  prüft den Besitzer der Pipe-Instanz gegen diese SID, bevor ein Byte hinausgeht (`winsys::steuer_anfrage`, Frist 3 s). Ein
  eigenes „nur öffnen“ gibt es nicht; die Wirkung ist gleich (hergeleitet). Schritt 6d sendet
  `{"op":"projekt_neu","ordner":"<Ordner-Schlüssel aus 6b>"}`, verlangt genau die Antwort `{"ok":true,"sid":"<SID>"}` mit einer
  AppContainer-SID (`S-1-15-2-` und sieben Zahlen), legt dann das Profil an oder öffnet es (`winsys::appcontainer_name`,
  `winsys::profil_anlegen`) und verlangt, dass der Name die Form `wb.` und 32 kleine Hexzeichen hat und die SID des Profils gleich
  der SID der Antwort ist. Jeder Fehler ist 69, `lauf.einschluss_fehlt`: kein Konto des Dienstes, keine Antwort, ein fremder
  Besitzer der Pipe, eine Abweisung `{"ok":false,…}`, eine Antwort mit fehlendem oder weiterem Feld, kein Profil, zwei
  verschiedene SIDs. Fälle: `rust/crates/lauf/src/ablauf_win/steuer/tests.rs` und zwei Ganzläufe in
  `rust/crates/lauf/src/ablauf_win/tests.rs` (auf jedem System, mit Attrappe).
- **Schritt 7a als Baustein (Fortschreibung 04.12.2026).** Gebaut ist der Start eines Helfers der Sitzung
  (`ablauf_win::hilfe::starten`): ein eigener Job mit `KILL_ON_JOB_CLOSE` (`winsys::im_job_starten`), leere Umgebung bis auf
  `SystemRoot` vom System (hergeleitet: Winsock braucht sie; der VM-Satz misst es), leere Standardeingabe, verworfene
  Standardfehlerausgabe und genau eine Bereitzeile auf der Standardausgabe binnen 10 s, höchstens 256 Byte vor dem LF. Die
  Suche verlangt genau `{"bereit":true}`, ein Helfer mit Sitzungsport genau `{"bereit":true,"port":<n>}` mit `n` von 1 bis
  65535. Der Such-Prozess (`ablauf_win::hilfe::suche_starten`) bekommt die Pipe `\\.\pipe\wb-such-<32 Hexzeichen Zufall>`, die
  Argumente der Unix-Form ohne `--socket-rechte` und dazu `--paket-sid` mit der SID aus 6d. Codes: kein Zufall oder fehlendes
  Programm 69 `lauf.suche_fehlt`, keine Bereitschaft 69 `lauf.suche_nicht_bereit`. Der Ablauf ruft den Baustein nach den
  Freigaben von 6d (Punkt „Freigaben von 6d und Schritte 7a bis 8 im Ablauf“). alt: „Der Ablauf ruft den Baustein erst, wenn die
  Freigaben von 6d gebaut sind; bis dahin endet er vorher (Punkt „Ende“).“ Fälle: `rust/crates/lauf/src/ablauf_win/hilfe/tests.rs`.
- **Schritt 7b als Baustein (Fortschreibung 04.12.2026).** Der Modellweg startet über denselben Helferstart in eigenem Job und
  hört selbst auf seinem Sitzungsport; „Lauf starten“ nimmt den Port aus der Bereitzeile (`ablauf_win::modellweg`). Nur die
  lokale Route hat unter Windows einen Modellweg: Betriebsart `openai-lokal` mit den Argumenten der Unix-Form ohne `--socket` und
  `--socket-rechte`, also `--betriebsart`, `--sitzung`, `--route`, `--protokoll`, `--ziel`, `--modell` (bei einer Route ohne
  Modell das der Startdatei) und `--schluessel-datei`, danach die Kostenoptionen wie unter Linux (Fortschreibung 15.12.2026; Abschnitt
  „Modellweg je Sitzung“, Punkt „Kostenoptionen“). alt: „… und `--schluessel-datei`“ ohne Kostenoptionen. Jeder Fehler ist nach der Tabelle des Vertrags `windows-einschluss` 69,
  `lauf.einschluss_fehlt`: eine Cloud-Route (der Ausgang ist nicht gebaut; er startet später als eigene Funktion über denselben
  Helferstart), eine Route ohne Ziel, Modell oder Schlüsseldatei, ein fehlendes Programm, keine Bereitzeile mit Port. Unter Unix
  gelten für dieselben Fälle `lauf.modellweg_fehlt` und `lauf.modellweg_nicht_bereit`; unter Windows gilt die Tabelle des
  Vertrags `windows-einschluss`. Fälle: `rust/crates/lauf/src/ablauf_win/modellweg/tests.rs`.
- **Schritt 8 als Baustein (Fortschreibung 04.12.2026).** Gebaut sind die reinen Teile der Übergabe (`ablauf_win::uebergabe`):
  das argv des Agenten, das argv des Starters in der Form `geerbt` und die Umgebung des Agenten. pi startet als
  `<bun> --no-install <cli.js>` mit den Argumenten der Unix-Form; opencode mit den Argumenten der Unix-Form. Jeder andere Harness
  hat unter Windows noch keine Form. Das argv des Starters ist `<programme.kind> --starter geerbt --einschluss <Name aus 6d>
  <Ordner> <Sitzung> <Ports, mit Komma> -- <argv des Agenten>`. Die Umgebung ist leer bis auf die Liste des Vertrags
  `windows-einschluss` („Umgebung des Agenten“, „Vorprobe V1“ Punkt 4): `PATH` aus `<Produktordner>\lib\rg` (Punkt 11), den
  Programmordnern, `System32` und PowerShell (alt: „`PATH` aus den Programmordnern, `System32` und PowerShell“), `SystemRoot`, `TEMP` und `TMP` als `<AC-Ordner>\Temp`, `USERPROFILE` als AC-Ordner, `APPDATA` als
  `<AC-Ordner>\Roaming`, `LOCALAPPDATA` der Person, `HOMEDRIVE` und `HOMEPATH` aus dem AC-Ordner und
  `NoDefaultCurrentDirectoryInExePath=1` (Absatz „Kein Programm aus dem Arbeitsordner“). Dazu kommen bei pi
  `PI_CODING_AGENT_DIR`, `PI_OFFLINE=1`, `PI_TELEMETRY=0` und `XDG_CONFIG_HOME` (Abschnitt „pi unter Windows“, Punkte 6 und 8), bei
  opencode `OPENCODE_CONFIG_CONTENT` (mit dem Such-Werkzeug der Sitzung als
  einzigem MCP-Server), `OPENCODE_DISABLE_AUTOUPDATE=1`, `OPENCODE_DISABLE_MODELS_FETCH=1`, `OPENCODE_DISABLE_PROJECT_CONFIG=1` und `XDG_CACHE_HOME` (Punkt 11).
  alt: „bei opencode `OPENCODE_CONFIG_CONTENT`, `OPENCODE_DISABLE_AUTOUPDATE=1` und `OPENCODE_DISABLE_MODELS_FETCH=1`.“ Die Anbieterdatei von pi und die Konfiguration von opencode sind die der Unix-Form mit
  `http://127.0.0.1:<Sitzungsport>/v1` statt der Grundadresse; steht die Grundadresse nicht genau einmal im Text, gibt es keine
  Konfiguration (fail closed). Der Start des Starters (`ablauf_win::uebergabe::uebergeben`) gibt ihm den Arbeitsordner und
  diese Umgebung und sonst keine (Vertrag `dienst`, Abschnitt 21a Punkt 5); Standardeingabe, -ausgabe und -fehlerausgabe sind
  die des Programms. Entsteht kein Prozess, endet der Start mit 69,
  `lauf.harness_fehlt`, wie ein gescheitertes exec unter Unix, und die Zeile des Fehlers geht an den Dienst. Entsteht er, geht
  sofort `laeuft` an den Dienst, die Verbindung schließt, und das Programm wartet auf den Starter. Es endet mit dessen Exitcode;
  ein Starter ohne Exitcode ist 70, `lauf.intern`. Der Ablauf ruft den Baustein nach Schritt 7b (Punkt „Freigaben von 6d und
  Schritte 7a bis 8 im Ablauf“). alt: „Der Ablauf ruft den Baustein erst nach den Freigaben von 6d.“ Fälle:
  `rust/crates/lauf/src/ablauf_win/uebergabe/tests.rs`.
- **Freigaben von 6d und Schritte 7a bis 8 im Ablauf (Fortschreibung 08.12.2026).** Nach `projekt_neu` und dem Profil setzt der
  Ablauf die Freigaben von 6d (`ablauf_win::sitzung::freigaben_setzen`): zuerst die Ordner mit `winsys::freigaben_setzen` für die
  SID aus 6d, den Endpfad des Arbeitsordners aus Schritt 5 und die Programmordner der Einschlussdatei aus 6a. Stand bis
  11.12.2026: „Daraus nimmt `winsys` den Arbeitsordner (Modify mit Vererbung), jeden Programmordner (RX mit Vererbung) und die
  drei Elternketten des Arbeitsordners, jedes Programmordners und des Ordners des Containers (`(RA,S)` ohne Vererbung, Nachtrag
  „Vorprobe V1“ des Vertrags `windows-einschluss`, Punkt 2).“ Neu (Fortschreibung 11.12.2026, Entscheid des Orchestrators,
  11.12.2026): Daraus schreibt `winsys` den Arbeitsordner (Modify mit Vererbung) und die Elternketten des Arbeitsordners und des
  Ordners des Containers (`(RA,S)` ohne Vererbung). Jeden Programmordner und jeden Elternordner, den nur die Kette eines
  Programmordners braucht, prüft es nur und schreibt ihn nie (Nachtrag 11.12.2026 „Programmordner nur prüfen“ des Vertrags
  `windows-einschluss`). Danach setzt er die Fensterfreigabe (`winsys::fensterfreigabe_setzen`) im Faden, der
  später den Starter startet, vor Schritt 8a. Stand bis 11.12.2026: „Jeder Fehler der Freigaben endet mit 69,
  `lauf.einschluss_fehlt`, und dann startet kein Helfer und kein Starter.“ Neu: Bekommt der Container auf einem dieser geprüften
  Ordner seine Rechte nicht, endet der Start mit 69, `lauf.programmordner_gesperrt` (`winsys::Fehler::NichtFreigegeben`);
  fehlt einem Elternordner einer Projektwurzel außerhalb der Profile der Eintrag `(RA,S)` der Capability und darf die Person ihn
  nicht schreiben, endet er mit 69, `lauf.eltern_ohne_eintrag` und der zweiten Zeile `lauf.eltern_hinweis: Admin: wb laufordner anlegen
  erneut` (`winsys::Fehler::ElternOhneEintrag`; Entscheid des Orchestrators, 15.12.2026, Nachtrag „Elternordner einer Projektwurzel“
  des Vertrags `windows-einschluss`, Punkt 4; vorher `lauf.einschluss_fehlt` mit `os=5`);
  jeder andere Fehler der Freigaben endet mit 69, `lauf.einschluss_fehlt`. In keinem dieser drei Fälle startet ein Helfer oder
  ein Starter (alt: „In beiden Fällen startet kein Helfer und kein Starter.“). Danach schließt der Ordner der Person (Ende der Prüfungen). Es folgen in dieser Reihenfolge
  Schritt 7a (Such-Prozess; der Zufall der Pipe kommt aus derselben Quelle wie die Kennung der Ordnermarke, `ProcessPrng`), Schritt
  7b (Modellweg) und Schritt 8 (`ablauf_win::sitzung::schritte_7a_bis_8`): das argv des Agenten aus `harness.<name>` und
  `programme.kind` von `lauf.json`, die Orte der Umgebung (Ordner von Windows, Ordner des Containers, `%LOCALAPPDATA%` der Person,
  je aus `winsys`, nie aus der Umgebung), die Umgebung mit dem Sitzungsport des Modellwegs und `PATH` aus den Programmordnern der
  Einschlussdatei, und das argv des Starters mit dem Namen aus 6d, dem Endpfad des Arbeitsordners, der Sitzung und dem
  Sitzungsport. Codes: die der Bausteine; ein Harness ohne Programm in `lauf.json` oder ohne Form unter Windows ist 69,
  `lauf.harness_fehlt`, nicht lesbare Orte sind 69, `lauf.einschluss_fehlt`. pi bekommt in Schritt 8 seine Anbieterdatei und
  seine MCP-Datei in einem Ordner der Sitzung außerhalb des Containers, den der Container nur liest (Absatz „pi unter Windows:
  Anbieterdatei und Suchwerkzeug“ bei Schritt 8); opencode trägt seine Konfiguration in der Umgebung. Beide laufen. alt: „pi endet
  heute in Schritt 8 mit 69, `lauf.harness_fehlt`, denn seine Anbieterdatei hat unter Windows noch keinen Ort, den der Container
  lesen und nicht schreiben kann (fail closed); opencode trägt seine Konfiguration in der Umgebung und läuft.“ Jeder Fehler nach 7a beendet die
  schon gestarteten Helfer mit ihrem Job. Danach startet der Ablauf den Starter (`ablauf_win::uebergabe::uebergeben`) im
  Arbeitsordner. Modellweg und Such-Prozess, der Griff des Arbeitsordners und die offenen Ordner der Einschlussdatei bleiben
  offen, bis der Starter endet; danach enden erst der Modellweg und dann der Such-Prozess. Der Name der Such-Pipe erreicht
  `opencode` im Befehl seines Such-Werkzeugs (Absatz „Programm der Wissenssuche unter Windows“ bei Schritt 8); vor den Orten prüft
  Schritt 8 `such-mcp.exe`, nach ihnen bei `opencode` den Ordner `.opencode` im Ordner des Containers (Abschnitt `opencode`,
  „Unter Windows“). alt: „Der Name der Such-Pipe erreicht noch keinen Harness.“ Der Schein des Laufs (Vertrag `modellweg`, 17a.3) wird zwischen 7a und 7b einmal gezogen
  (`ablauf_win::modellweg::schein_ziehen`); derselbe Wert geht an den Modellweg (`WB_MODELLWEG_SCHEIN`) und in die Umgebung des
  Harness, nie in ein argv. Gibt das System keinen Zufall, endet der Start mit 69, `lauf.einschluss_fehlt`, und der Such-Prozess
  endet. alt: „Die Stelle des Scheins des Laufs (Vertrag `modellweg`, 17a.3) liegt zwischen 7a und 7b
  (`ablauf_win::sitzung::schritte_7a_bis_8`); dort wird er einmal gezogen und an 7b und 8 gegeben, sobald er gebaut ist.“ Fälle:
  `rust/crates/lauf/src/ablauf_win/tests.rs` (Reihenfolge 6d, 7a, 7b, 8; jede Abweisung mit ihrem Code; Freigaben vor 7a; kein
  Start bei abgelehnter Freigabe; Programmordner und SID der Freigaben; Exitcode des Starters; ein Schein für Modellweg und
  Harness).
- **Ende.** Das Programm endet mit dem Exitcode des Starters, also mit dem des Agenten, mit allen 32 Bit
  (`rust/crates/lauf/src/main.rs`, `std::process::exit`). Ein Fehler vor dem Starter endet wie bisher mit seiner Zeile auf stderr
  und mit `--meldung` mit derselben Zeile an den Dienst. `plattform::luecke` kennt unter Windows keinen fehlenden Schritt mehr.
  Eigene Dateien sind die der Ordnermarke von Schritt 5b und bei `pi` der Sitzungsordner mit seinen Dateien, den das Programm
  nach dem Ende des Starters entfernt (alt: „Eigene Dateien sind nur die der Ordnermarke von Schritt 5b“); Projekt beim Dienst,
  Profil und Freigaben bleiben je Projekt stehen, und `einschluss-loeschen` entfernt sie. alt: „Danach endet das Programm an den Freigaben von Schritt 6d mit 69,
  `lauf.einschluss_fehlt` (`plattform::luecke`), denn deren Windows-Form fehlt noch. Das ist ein Zwischenstand und fail closed, bis
  die Freigaben gebaut sind. Projekt beim Dienst und Profil bestehen dann; jeder spätere Start legt beide wirkungsgleich an, und
  `einschluss-loeschen` entfernt sie (Entscheid der Spur, 04.12.2026, unten Punkt 4). Mit `--meldung` geht dieselbe Zeile
  `69 lauf.einschluss_fehlt` an den Dienst. Das Programm startet kein Kind; eigene Dateien sind nur die der Ordnermarke von
  Schritt 5b.“ Davor: „Danach endet das Programm vor Schritt 6c mit
  69, `lauf.einschluss_fehlt` (`plattform::luecke`), denn die Windows-Form von Schritt 6c fehlt noch. Das ist ein Zwischenstand und
  fail closed, bis Schritt 6c gebaut ist (Entscheid des Orchestrators, 01.12.2026, F6: Rust-VM-Tests bis 6c).“ Davor: „Danach endet
  das Programm in
  Schritt 5 mit 69, `lauf.einschluss_fehlt` (`plattform::luecke`), denn die Windows-Form der Schritte 5 bis 5d fehlt noch. Vertrag 1
  kennt für Schritt 5 keinen Code einer fehlenden Form; 69 ist der Code, mit dem ein System ohne Einschluss endet (Schritt 6
  außerhalb von Linux). Mit `--meldung` geht dieselbe Zeile `69 lauf.einschluss_fehlt` an den Dienst. Das Programm schreibt keine
  eigene Datei und keine Ordnermarke und startet kein Kind.“ Davor: „Danach endet das Programm
  in Schritt 4 mit 69, `lauf.einschluss_fehlt` (`plattform::luecke`), denn die Windows-Form der Schritte 4 bis 4b fehlt noch.
  Vertrag 1 kennt für Schritt 4 keinen Code einer fehlenden Form“; noch davor: „Danach endet das Programm in Schritt 3 mit 78,
  `lauf.konfig_fehlt` (`plattform::luecke`), denn Ort und Leser der eigenen Konfiguration unter Windows fehlen noch. Mit
  `--meldung` geht dieselbe Zeile `78 lauf.konfig_fehlt` an den Dienst.“

Dieser Nachtrag ersetzt für Windows die Sätze über das Ende in Schritt 1 und 2 im Nachtrag vom 30.11.2026 oben und in der Zeile von
Schritt 6 der Tabelle „Ablauf vor dem exec“. alt: „Mit `--meldung` endet Schritt 1 mit 69, `lauf.meldung_fehlt`, denn der Client für
den AF_UNIX-Socket des Dienstes fehlt. Ohne `--meldung` endet Schritt 2 mit 66, `lauf.datei_modus`, denn die Prüfung der Startdatei
(eigene DACL statt Modus 0600) fehlt. Das Programm öffnet die Startdatei dabei nicht.“

**Schritte 6c bis 8c unter Windows: Entscheide der Spur (Entscheid der Spur, 04.12.2026).** Die Schritte 8a bis 8c führt „Lauf
starten“ nicht selbst aus. Nach Schritt 7b startet es den Starter von `wb-dienst` in der Form `geerbt` (Vertrag `dienst`, Abschnitt
21a Punkt 5, Nachtrag 30.11.2026). Für diesen Weg gilt:
1. **Pfad des Starters.** Der Pfad von `wb-dienst.exe` kommt aus `programme.kind` in `lauf.json`. Grund: Unter Windows halten die
   Administratoren diese Datei (Schritt 3), es gibt keinen neuen Schlüssel, und kein Name des Produktordners ist nötig.
2. **Gemeinsame Stellen.** Der Windows-Arm von `plattform::luecke`, der Windows-Zweig von `rust/crates/lauf/src/main.rs` und die
   Windows-Sätze der Zeile von Schritt 6 in der Tabelle „Ablauf vor dem exec“ wachsen mit den Schritten. Grund: Ohne sie bliebe das
   Ende 69 stehen, und der Exitcode des Agenten erreichte den Dienst nicht.
3. **Meldezeile nach der Übergabe.** Mit `--meldung` schreibt „Lauf starten“ die Zeile `laeuft`, sobald der Prozess des Starters
   entstanden ist, und schließt danach die Verbindung. Ein späterer Fehler des Starters (etwa 69 nach `lauf_start`) erscheint als
   Exitcode, wie unter Unix nach dem exec. Grund: Unter Unix meldet der Halteprozess `laeuft` nach dem gelungenen exec des
   Starters; das ist hier der gelungene Start seines Prozesses.
4. **Reihenfolge in 6d bis zu den Freigaben.** `projekt_neu` und das Profil laufen; das Ende liegt bei den Freigaben, bis deren
   Windows-Form gebaut ist. Grund: Die Antwort von `projekt_neu` und der Vergleich der SIDs sind so schon echt geprüft. Sperre und
   Profil sind wirkungsgleich wiederholbar, und `einschluss-loeschen` entfernt sie.
5. **Bun für pi.** Bun liegt in `<Produktordner>\lib\bun\bun.exe`; der Produktordner ist der Elternordner des Ordners von
   `programme.kind`. `harness.pi` nennt den Einstieg `cli.js`. Einen Schlüssel `harness.bun` gibt es nicht. Grund: Beide Pfade
   kommen so aus der Datei der Administratoren, nie aus Umgebung, Startdatei oder vom Agenten. Das schließt für den Ort von Bun
   die Frage des Schritts L5 im Absatz „pi unter Windows: Start mit Bun“; der Ort des Einstiegs im Paket bleibt OPEN 36.
6. **Sitzungsoption.** `pi` und `copilot` bekommen bei Fassung 2 ihre Sitzungsoption wie unter Unix (Nachtrag 15.12.2026,
   Absatz „Fortsetzen unter Windows“). alt: „**Keine Sitzungsoption.** Unter Windows bekommt der Agent weder `--session-id` noch eine Option zum Fortsetzen. Grund: Die
   Gesprächsablage der Harnesses hat unter Windows noch keine Form; ohne sie bliebe die Option ohne Ort, an dem sie gilt.“

**Schritte 5 bis 5d unter Windows (Nachtrag 01.12.2026; Entscheide des Orchestrators F2, F3, F4 und F8, 01.12.2026).** Die
Windows-Form der Schritte 5 bis 5d ist gebaut, als eigene Funktion `ordnerschritte::pruefen` in `rust/crates/lauf/src/ordnerschritte.rs`
gegen das Trait `OrdnerSystem`; die echten Aufrufe stehen in `rust/crates/lauf/src/sys/windows.rs` und gehen nur über `winsys`. Der
Ablauf ruft sie nach Schritt 4b über die Kette `schritte_5_bis_6b` (oben, „Schritte 5 bis 6b“). alt: „Der Ablauf erreicht sie noch
nicht, denn die Schritte 3 und 4 fehlen unter Windows; das Ende bleibt in Schritt 3 (oben, „Ende“).“ Tests mit
einer Attrappe prüfen Reihenfolge und Codes auf jedem System, die Marke mit echten Dateien über `std`. Die Reihenfolge:

- **Schritt 5.** Das Programm öffnet den Arbeitsordner mit `winsys::ordner_oeffnen` (folgt Verweisen) und hält den Griff bis Schritt 6b
  des Vertrags `windows-einschluss`; solange er offen ist, lässt sich der Ordner weder umbenennen noch löschen. Das trägt, weil der
  Griff `FILE_TRAVERSE` verlangt und das Löschen nicht teilt (Vertrag `windows-einschluss`, Nachtrag 02.12.2026 „Gehaltene Ordner
  verlangen `FILE_TRAVERSE`“); die Person braucht am Arbeitsordner darum auch das Recht zu durchqueren. alt: ohne diesen Satz;
  gemessen war, dass sich ein Ordner unter `winsys::ordner_oeffnen` ohne `FILE_TRAVERSE` umbenennen und löschen ließ. Meldet schon das
  Öffnen eine Umlenkung (`winsys::Fehler::Umgelenkt`, etwa eine Junction, der ein Standardkonto nicht folgen darf), ist das eine
  Umlenkung wie bei F8: Es endet mit 69, `lauf.einschluss_fehlt`, nie mit 65. Herkunft: Die Vorgabe, dass eine Umlenkung beim
  Öffnen mit dem Code der Umlenkung endet, ist ein Entscheid des Orchestrators, 02.12.2026; die Zuordnung, welcher Fehler von
  `winsys` welchen Code ergibt (`Umgelenkt` 69, jeder andere Fehler des Öffnens 65), ist ein Entscheid der Spur, 02.12.2026. alt:
  „Entscheid der Spur, 02.12.2026“ für beides. Gemessen als Standardkonto in einer Windows-VM: `winsys::ordner_oeffnen` gibt für
  eine Junction `Umgelenkt`, und Schritt 5 endete mit 65. Bei
  jedem anderen Fehler des Öffnens (der Eintrag fehlt, ist kein Ordner, der Pfad hat keine lokale Windows-Form, ein anderer Fehler des
  Systems) endet es mit 65, `lauf.ordner_fehlt`. alt: „Fehlt der Eintrag, ist er kein Ordner oder hat der Pfad keine lokale
  Windows-Form, endet es mit 65, `lauf.ordner_fehlt`“; der Code machte dabei aus jedem Fehler des Öffnens 65.
- **Nicht umgelenkt (F8).** Direkt nach Schritt 5 prüft es am Griff `winsys::nicht_umgelenkt`: kein Verweis, keine Junction, kein
  Einhängepunkt und kein 8.3-Name auf dem Weg. Sonst endet es mit 69, `lauf.einschluss_fehlt`, vor Schritt 5a. Ein umgelenkter Ordner
  bekommt so nie eine Marke.
- **Schritt 5a (F3).** Ein Start mit `marker` endet unter Windows mit 73, `lauf.marker_ordner` (fail closed), bis es eine Regel für den
  Zählordner gibt.
- **Schritt 5b (F2).** Die Marke nimmt den Endpfad vom Griff (`winsys::kanonisch` ohne `\\?\`). Hat der Rest keine lokale Windows-Form
  (etwa eine Freigabe oder ein Laufwerk ohne Buchstaben), endet es mit 78, `lauf.ordner_marke_kaputt`. Datei, Sperrdatei, Form, Fristen
  und Codes gelten wie unter Unix. Ein `ordner` der Datei ist ein Windows-Pfad nach `winpfad::ist_windows_pfad`. „Verwandt“ und „derselbe
  Ordner“ vergleichen ganzteilig an `\` und ohne Rücksicht auf die Schreibung (`winpfad::pfad_gleich`); so lehnt ein Fehlgriff höchstens
  mehr ab. Die Sperre ist `std::fs::File::try_lock` auf `ordnermarken.lock`, die neue Liste ersetzt die alte mit `std::fs::rename`. Den
  Zustandsordner öffnet und hält das Programm mit `winsys::eigen_oeffnen`. Die Dateien darin öffnet es als eigene Dateien der Person
  (`winsys::eigen_oeffnen`) und legt sie mit `winsys::eigen_anlegen` neu an. Die neue Kennung kommt aus `ProcessPrng` (über `getrandom`).
  Einen `fsync` des Ordners nach dem `rename` gibt es unter Windows nicht. Die Regeln beider Schreibweisen stehen gemeinsam in
  `rust/crates/lauf/src/marke_regel.rs`, die Reihenfolge unter der Sperre in `rust/crates/lauf/src/marke_win.rs`.
- **Schritt 5c.** Unverändert wie unter Unix (`ordnerschritte::startordner_frei`, nur `std`); der Unix-Ablauf ruft dieselbe Funktion.
- **Schritt 5d (F4).** Schritt 5d steht unter Windows an derselben Stelle wie unter Unix: nach Schritt 5c, vor Schritt 6a und vor jedem
  Kind, mit denselben Punkten, Codes und derselben Reihenfolge (Absatz „Schritte 5d und 8 unter Windows“ unten). Ein Start mit
  `fortsetzung_von` endet mit 69, `lauf.fortsetzung_unmoeglich`, in Schritt 5d.1, wenn das Harness unter Windows keinen Ort des
  Gesprächs oder keine Option hat (Nachtrag 15.12.2026; alt: „Ein Start mit `fortsetzung_von` endet weiter mit 69,
  `lauf.fortsetzung_unmoeglich`, jetzt in Schritt 5d.1.“). Lesart von F4 (Entscheid des
  Orchestrators, 10.12.2026): „nach Schritt 6b“ heißt zeitlich nach dem Bau von Schritt 6b, nicht im Ablauf nach Schritt 6b. Grund: Stünde
  5d im Ablauf hinter 6b, liefen Einschluss und Ordnerschlüssel für einen Start, der danach mit 65, 66, 69 oder 73 endet. Ein zweiter
  Lauf derselben Sitzung endete dann erst nach diesen Schritten, nicht vor ihnen wie unter Unix. alt: „Ein Start mit `fortsetzung_von`
  endet unter Windows mit 69, `lauf.fortsetzung_unmoeglich`. Das Fortsetzen kommt mit einem eigenen Zug nach Schritt 6b.“

Dieser Nachtrag ersetzt für Windows den Satz über die Schritte 5a und 5d im Nachtrag vom 30.11.2026 oben. alt: „Die Windows-Formen der
Schritte 2, 5a und 5d sowie der Client der Meldung kommen mit dem Crate `winsys` (Schritt L3).“

**Schritte 5d und 8 unter Windows (Nachtrag 10.12.2026; Entscheide des Orchestrators, 10.12.2026).** Unter Windows legt das Programm
das Gespräch einer Sitzung ab wie unter Unix: `gespraeche\<sitzung>\` mit `gespraech.json` und bei Fassung 2 dem leeren Ordner
`zustand`. Den Ordner `gespraeche` nennt der Schlüssel `gespraeche` der eigenen Konfiguration. Die Reihenfolge steht rein in Rust in
`rust/crates/lauf/src/gespraech_win.rs` gegen das Trait `GespraechSystem`; die echten Aufrufe stehen in
`rust/crates/lauf/src/sys/windows.rs` und gehen nur über `winsys` und `std`. Form und Regeln von `gespraech.json` teilen Unix und Windows
in `rust/crates/lauf/src/gespraech_form.rs`. Der Ablauf ruft Schritt 5d in der Kette `schritte_5_bis_6b` nach Schritt 5c und Schritt 8
in `vorbereiten` als Letztes vor dem Start des Starters.

- **Brauchbar.** `gespraeche` und jeder Eintrag darin sind eigene Einträge der Person in der Form von `winsys::eigen_oeffnen`: kein
  Reparse-Punkt, Besitzer die eigene SID, eine geschützte Liste nur mit der eigenen SID und SYSTEM, ohne geerbte Einträge. Das ersetzt
  unter Windows „echte Ordner der eigenen Kennung mit Modus 0700“. Eine Junction, ein fremder Besitzer oder eine offene Liste an
  `gespraeche` oder am alten Gesprächsordner endet in Schritt 5d mit 65, `lauf.fortsetzung_kaputt`; fehlt einer der beiden, ist das 66,
  `lauf.fortsetzung_fehlt`. `gespraech.json` liest das Programm über einen eigenen Griff, höchstens 4097 Byte; mehr als 4096 Byte sind 65.
- **5d.1.** Fortsetzen können `pi` und `copilot` (`gespraech_win::fortsetzbar`; Nachtrag 15.12.2026, Absatz „Fortsetzen unter
  Windows“). Jedes andere Harness endet hier mit 69, `lauf.fortsetzung_unmoeglich`, bevor das Programm `gespraeche` ansieht. alt:
  „Unter Windows hat heute kein Harness eine Option zum Fortsetzen (`gespraech_win::fortsetzbar`). Schritt 5d.1 beendet darum
  jedes Fortsetzen mit 69, `lauf.fortsetzung_unmoeglich`, bevor das Programm `gespraeche` ansieht. Grund: Ohne Sitzungsoption (Punkt 6
  oben) wäre ein Umbenennen mit Start des Harness ein stiller Neustart, den der Absatz ‚Fail closed, kein stiller Neustart‘ verbietet.“
- **5d.2 bis 5d.6** gelten unverändert. Schritt 5d.6 zählt unter Windows jeden Eintrag `<sitzung>`, auch eine Datei und einen
  Reparse-Punkt (`symlink_metadata` folgt keinem).
- **8, neuer Start.** Fehlt `gespraeche`, legt das Programm ihn mit `winsys::eigen_anlegen` an und öffnet ihn danach wie in Schritt 5d;
  ist er dann nicht brauchbar, endet es mit 70, `lauf.intern`. Darin legt es `gespraeche\<sitzung>` exklusiv mit `winsys::eigen_anlegen`
  an; besteht dort ein Eintrag, endet es mit 73, `lauf.sitzung_belegt`. Danach schreibt es `gespraech.json` exklusiv als eigene Datei
  und legt bei Fassung 2 `zustand` an. Jeder andere Fehler ist 70. `kennung` ist bei Fassung 2 von `pi`
  und `copilot` die neue UUID v4 des Starts, sonst `null` (Nachtrag 15.12.2026; alt: „`kennung` ist unter Windows immer `null`: Ohne
  Sitzungsoption gibt es keine Kennung, die ein Harness annimmt.“). Ein Start, der vor Schritt 8 scheitert, legt kein Gespräch an.
- **8, Fortsetzen.** Das Programm hält `gespraeche` und benennt `gespraeche\<fortsetzung_von>` mit `winsys::eigen_umbenennen` in
  `<sitzung>` um: `NtSetInformationFile` mit `FileRenameInformationEx` am Griff des alten Ordners, nur
  `FILE_RENAME_POSIX_SEMANTICS`, ohne `FILE_RENAME_REPLACE_IF_EXISTS`, der neue Name relativ zum Griff des gehaltenen `gespraeche`
  (`RootDirectory`), nie als Pfad; eine Junction anstelle eines Ordners darüber lenkt ihn nicht um (alt: `SetFileInformationByHandle`
  mit `FileRenameInfoEx`; das bildet aus dem Namen einen vollen Pfad und lehnt ihn zusammen mit `RootDirectory` ab). Der
  alte Ordner muss ein eigener Ordner direkt in `gespraeche` sein. Ein vorhandenes Ziel jeder Art (Datei, Ordner, leerer Ordner,
  Junction) lässt das Umbenennen scheitern: 73. Fehlt der alte Ordner, ist das 66; jeder andere Fehler ist 70. `std::fs::rename` ist
  hier verboten, denn es ersetzt unter Windows eine vorhandene Datei. Entsteht danach der Prozess des Starters nicht (69,
  `lauf.harness_fehlt`), benennt das Programm den Ordner vor dem Ende der Helfer bestmöglich zurück, ebenfalls ohne zu ersetzen. alt:
  „Heute erreicht kein Start diesen Zweig, denn Schritt 5d.1 lehnt vorher ab.“
- **Für den Dienst.** Die Einträge, die der Dienst beim Löschen vorfindet, tragen die Form von `winsys::eigen_anlegen`: Besitzer
  ausdrücklich die eigene SID, eine geschützte Liste mit genau einem Eintrag `FILE_ALL_ACCESS` (0x1F01FF) der eigenen SID, beim Ordner
  mit `(OI)(CI)`. Das gilt auch für `gespraeche` selbst, wenn das Programm ihn anlegt. Nach jedem Fehler vor dem Starter liegt das
  Gespräch unter der alten Kennung. Das Programm schreibt in `gespraeche` vor dem Start des Starters und, seit dem Nachtrag vom
  15.12.2026, nach seinem Ende: Es legt `zustand` zurück (alt: „Das Programm schreibt in `gespraeche` nur vor dem Start des
  Starters.“). Ob der Dienst denselben Pfad
  für `gespraeche` nimmt, bleibt OPEN 33.
- **Fortgesetzter Harness unter Windows.** Gebaut für `pi` und `copilot` (Nachtrag 15.12.2026, Absatz „Fortsetzen unter Windows“).
  alt: „**OPEN: fortgesetzter Harness unter Windows.** Ein fortgesetzter Harness läuft unter Windows erst, wenn ein Harness dort eine
  Gesprächsablage hat. Die Empfehlung ist, pi seine Ablage im eigenen Ordner `gespraeche\<sitzung>\zustand` zu geben (`--session-dir`);
  sie kommt mit der Windows-Form von pi und ist nicht entschieden. Bis dahin gilt Punkt 6 oben (‚Keine Sitzungsoption‘).“

Tests mit der Attrappe prüfen jeden Code, die Reihenfolge und die Stelle im Ablauf auf jedem System
(`rust/crates/lauf/src/gespraech_win/tests.rs`, `rust/crates/lauf/src/ablauf_win/tests.rs`). Gegen echte Ordner unter Windows prüfen
`rust/crates/lauf/src/sys/windows/tests_gespraech.rs` und das Modul `tests_umbenennen` in `rust/crates/winsys/src/sys/windows.rs`.

**Fortsetzen unter Windows (Nachtrag 15.12.2026).** Ein Start der Fassung 2 von `pi` oder `copilot` führt das Gespräch des
Vorgängers weiter. Grund für die Form: Alle Sitzungen eines Projekts laufen unter derselben AppContainer-SID. Ein Eintrag dieser SID
an einem ruhenden Gespräch öffnete es jeder Nachbarsitzung, die den Pfad kennt. Darum trägt in `gespraeche` nie ein Ordner einen
Eintrag eines Containers, und der Container bekommt nie einen Pfad in `gespraeche`.

1. **Ort je Harness.** Die Tabelle `gespraech_win::ORTE` nennt je Harness eine Variable, den Ordner, den sie nennt, und den Ort des
   Gesprächs, beides unter `<sitzungen>\<sitzung>`:

   | Harness | Variable | Ordner der Variable | Ort des Gesprächs |
   |---|---|---|---|
   | `pi` | `PI_CODING_AGENT_SESSION_DIR` | `gespraech` | `gespraech` |
   | `copilot` | `COPILOT_HOME` | `heim` | `heim\session-state` |

   Ein weiteres Harness ist hier eine Zeile; dazu braucht es eine Option in `harness::fortsetzen_optionen` und eine Windows-Form
   in `agent_argv`. `fortsetzbar` ist wahr genau für ein Harness mit Ort und Option. `opencode` hat keine Option und bleibt bei 69;
   `claude` hat unter Windows keinen Ort und keine Form.
2. **Nur das Gespräch, nie Einstellungen.** `heim` von copilot ist in jeder Sitzung neu (`winsys::eigen_anlegen_mit_schreiber`) und
   geht mit dem Sitzungsordner. Hinein kommt nur `session-state` dieser einen Sitzungsfolge. `config.json`, `settings.json`, Hooks und die
   Datei `session-store.db` wandern nie mit; `session-store.db` verzeichnet alle Sitzungen ihres Heims. Gemessen unter Linux mit copilot
   1.0.117: `--resume=<uuid>` findet das Gespräch in einem neuen `COPILOT_HOME`, das nur `session-state` enthält, und der Verlauf
   trägt die frühere Frage; eine unbekannte Kennung endet mit 1 und beginnt kein Gespräch. Ein Start der Fassung 1 hat kein
   Gespräch: pi läuft mit `--no-session`, und copilot erhält wie jeder Start sein neues `heim` mit den drei Dateien des Nachtrags
   „Heim, Paket und Cache von copilot unter Windows“ (Entscheid des Orchestrators, 17.12.2026). alt: „copilot nutzt `.copilot` im
   Ordner des Containers“.
3. **Kennung und Optionen.** Ein neuer Start der Fassung 2 zieht eine UUID v4, schreibt sie in `gespraech.json` und gibt dem Harness
   `--session-id <uuid>`. Ein Fortsetzen gibt die Kennung aus `gespraech.json`: pi `--session <uuid>`, copilot `--resume=<uuid>`. Die
   Optionen stehen am Ende des argv. pi startet dann ohne `--no-session`, denn diese Option schlüge jede Ablage. Ohne Zufall des
   Systems endet der Start mit 70, `lauf.intern`.
4. **Hin.** Vor dem Umbenennen öffnet und prüft das Programm `zustand` des Vorgängers wie in „Brauchbar“. Fehlt er, ist er ein
   Reparse-Punkt, fremd oder offen, endet der Start mit 65, `lauf.fortsetzung_kaputt`, und nichts wird umbenannt; so auch, solange der
   Vorgänger noch läuft. Nach dem Umbenennen verschiebt das Programm `gespraeche\<sitzung>\zustand` an den Ort der Tabelle
   (`winsys::eigen_verschieben`, nie über einen Eintrag) und gibt ihn dann dem Container (`winsys::eigen_baum_freigeben`): „Ändern“ auf
   jedem Eintrag darunter, am Ordner selbst nur Lesen und Anlegen, also kein Löschen, Umbenennen oder Ersetzen. Das ist der letzte Schritt
   vor dem Starter. Ein Reparse-Punkt, ein fremder Besitzer oder eine Datei mit zweitem Namen irgendwo darin lässt den Schritt
   scheitern: 65 beim Fortsetzen, 70 beim neuen Start. Danach liegt alles wieder wie vorher. Nie beginnt still ein neues Gespräch.
5. **Zurück.** Lebt kein Prozess des Laufs mehr, nimmt das Programm zuerst jeden Eintrag des Containers aus dem Gespräch und verschiebt
   es dann nach `gespraeche\<sitzung>\zustand`, vor dem Räumen des Sitzungsordners. Scheitert eines davon, bleibt der Sitzungsordner
   mit dem Gespräch liegen, und `lauf: session folder stays: <pfad>` geht auf stderr; der Code des Starts bleibt. Entsteht der Prozess
   des Starters nicht, kommt das Gespräch erst zurück und bekommt dann den Namen des Vorgängers wieder.
6. **Hartes Ende.** Der Abgleich am Anfang von Schritt 8 (`verwaiste_raeumen`) holt das Gespräch eines beendeten Starts auf demselben
   Weg zurück, bevor er dessen Sitzungsordner löscht; gelingt das nicht, bleibt der Ordner, und der nächste Start versucht es wieder.
   Fehlt `gespraeche\<sitzung>`, während `gespraeche` besteht, hat die Person die Sitzung gelöscht (Vertrag `dienst`): Der Rest
   geht mit dem Sitzungsordner.
7. **Kein Schutz aus Ausführrechten.** Die Trennung beruht auf den Einträgen der Listen, nicht auf dem Durchqueren der Ordner darüber.
   Grenze: Solange eine Sitzung läuft, trägt ihr Sitzungsordner Einträge der SID des Projekts; eine zweite gleichzeitige Sitzung
   desselben Projekts erreicht ihn wie schon `konfig`, wenn sie den Namen der Sitzung kennt. Beide teilen auch den Arbeitsordner.
8. **Tests.** Mit Attrappen auf jedem System: `gespraech_win/tests.rs`, `ablauf_win/tests.rs` (Abschnitt „a conversation that
   continues“), `ablauf_win/uebergabe/tests.rs`, `leser::tests::lists_of_a_tree`. In der VM, mit `--ignored`:
   `vm_gespraech_rechte_hin_und_zurueck` und `vm_gespraech_verweis_haelt_alles_an` (winsys),
   `vm_gespraech_kommt_nach_hartem_ende_zurueck` (lauf).
9. **OPEN.** Unter Windows nicht gemessen: der Ort von copilot unter `COPILOT_HOME` und das Fortsetzen von pi und copilot im Container;
   ob copilot im neuen Heim bei jedem Start nach dem Vertrauen in den Arbeitsordner fragt.

**Hinweis zu copilot unter Windows (Nachtrag 30.11.2026, Entscheid des Orchestrators, 30.11.2026).** Bei der Harness `copilot`
schreibt das Programm unter Windows in Schritt 8 genau eine Zeile mit LF auf stderr, direkt nach der Zeile `lauf.harness` und vor
der Übergabe: `copilot läuft unter Windows nur für Gespräch und Planung. Für Aufgaben mit Werkzeugen pi oder opencode wählen.`
(`plattform::hinweis`, `plattform.rs`; Aufruf `ablauf.rs`, nach `argv_protokollieren`). Kein neues Feld in Vertrag 5. Die Zeile
ist ein Hinweis und kein Tor: Scheitert das Schreiben, läuft der Start weiter, weil eine Anzeige keine Sicherheitsgrenze ist; die
Prüfung der Startdatei bleibt das Tor. Diese Zeile ist eine Ausnahme zu „Bei Erfolg schreibt das Programm nichts“ und zu „stderr
bleibt beim exec leer“ (Schritt 8, Nachtrag 28.11.2026), nur für diesen Satz unter Windows. Unter Windows erscheint sie erst, wenn
der Windows-Weg Schritt 8 erreicht (Schritt L3, Crate `winsys`); bis dahin endet der Start vorher. Die Datei `ablauf.rs` ist nur für
Unix gebaut, deshalb ruft sie `plattform::aktuell()`, das auf Unix `System::Unix` liefert und keinen Satz gibt; der Windows-Weg
ruft dieselbe Funktion mit `System::Windows`. Unter Unix schreibt der Start diesen Satz nie. Die Zeile ist ein Übergang: Ziel sind
volle Werkzeuge für `copilot` unter Windows, so früh wie sinnvoll (Entscheid des Betreibers, 30.11.2026). Läuft `copilot` dort mit
Werkzeugen, entfällt der Satz mit einem eigenen Nachtrag.

**copilot unter Windows ohne eingebaute Werkzeuge (Nachtrag 16.12.2026, Entscheid des Orchestrators, 16.12.2026).** Ohne
`--allow-tool` fragt copilot im Gespräch die Person, bevor es ein eingebautes Werkzeug ausführt; nimmt sie an, läuft das Werkzeug
ohne Gate, denn unter Windows richtet die Werkbank für copilot keinen Hook ein (Vertrag `gate`, E3; hergeleitet aus dem argv, nicht
gemessen). Darum steht im argv von copilot unter Windows `--excluded-tools` mit genau den Namen von
`ablauf_win::uebergabe::COPILOT_EINGEBAUTE_WERKZEUGE` (`copilot_ohne_werkzeuge`). Ohne die Liste gibt es kein argv, und der Start
endet mit 69 `lauf.harness_fehlt`. Die Sitzungsoptionen stehen wie unter Unix zuletzt, also hinter der Liste (Entscheid des
Orchestrators, 17.12.2026). Grund: Die Liste nach `--excluded-tools` endet am nächsten Wort mit `--`, und jede Sitzungsoption
beginnt mit `--`. Eine erste Sitzungsoption ohne `--` oder eine, die `--excluded-tools` nennt, gibt kein argv. alt: „Darum endet
das argv von copilot unter Windows mit `--excluded-tools` und genau den Namen von
`ablauf_win::uebergabe::COPILOT_EINGEBAUTE_WERKZEUGE`.“ Ob copilot 1.0.117 die Liste so liest, ist nicht gemessen (OPEN 84). Herkunft der Liste, wortgetreu: die Laufzeitnamen der Tabelle 1 des Vertrags `gate`, Abschnitt
4.1 („geprüft gegen die Hersteller-Doku; Pilot 1.0.116, lokal 1.0.120“): `view`, `glob`, `grep`, `rg`, `create`, `edit`,
`str_replace_editor`, `bash`, `powershell`, `ask_user`, `task`, `web_fetch`, `web_search`, `update_todo`; dazu `apply_patch` aus der
Anmerkung unter dieser Tabelle und `lsp` aus dem Abschnitt „Konfigurationsorte von copilot“ (gemessen mit 1.0.116). Die Liste
ist für die Pilotfassung 1.0.117 gedacht; die Namen bleiben bis zur Messung die belegten. Der Start prüft die Summe von
`copilot.exe`. Dass copilot dann auch den Code dieser Fassung ausführt und kein nachgeladenes Paket, stützt sich auf drei
Maßnahmen des Nachtrags „Heim, Paket und Cache von copilot unter Windows“. Keine davon ist unter Windows gemessen (OPEN 84).
Bis zur Messung hängt die Werkzeugliste darum nicht an einer geprüften Fassung (Entscheid des Orchestrators, 17.12.2026). alt:
„Die Liste hängt an der Pilotfassung 1.0.117 (Entscheid des Orchestrators, 16.12.2026); die Namen bleiben bis zur Messung die
belegten.“
alt: „[FEHLT: Liste der eingebauten Werkzeuge von copilot 1.0.116] Ob 1.0.116 weitere eingebaute Werkzeuge hat, ist im Repository
nicht belegt (OPEN 84).“ Neu: [FEHLT: Liste der eingebauten Werkzeuge von copilot 1.0.117] Ob 1.0.117 weitere eingebaute Werkzeuge
hat, ist im Repository nicht belegt (OPEN 84).
alt: „[FEHLT: feste Programmsumme von copilot unter Windows] Anders als bei opencode prüft der Start unter Windows keine Summe des
Programms von copilot; die Liste hängt darum an der Fassung des Vertrags, nicht an einer geprüften Fassung des Programms (OPEN 84).“
Neu (Entscheid des Orchestrators, 16.12.2026): Wie bei opencode (OPEN 52) prüft Schritt 8 die sha256 des Programms von copilot gegen
eine feste Summe aus dem Code (`ablauf_win::uebergabe::COPILOT_WINDOWS_SHA256`, die Pilotfassung 1.0.117). Das Programm wird einmal
geöffnet, die Summe am Griff gelesen, der Griff bleibt bis zum Ende des Starts offen (`ablauf_win::sitzung::copilot_fassung_pruefen`).
Weicht die Summe ab oder lässt sich das Programm nicht als reguläre Datei innerhalb der Grenze öffnen, endet der Start mit 69
`lauf.harness_fehlt` (derselbe Code wie bei opencode; `schritt=8.harness`, denn für copilot gibt es keinen eigenen Schritt) nach
den Orten und vor jeder Datei des Schritts 8. Die Dateien des Ausgangs aus Schritt 7b stehen dann schon und enden mit dem
Ausgang; die Helfer enden. alt: „vor den Orten und vor jeder Datei, und die Helfer enden“. Die feste Summe von `copilot.exe` 1.0.117 Windows x64 ist
`2cb31175c781ab41a46ae6916c7332d9f05dca3fe298aaa29c8b71b7e11b9734` (205378848 Byte), gerechnet aus dem Paket der Pilotfassung,
16.12.2026; der Start in der VM ist noch nicht gemessen. Ohne eingetragene Summe startet copilot unter Windows nicht (fail closed,
69 `lauf.harness_fehlt`, das Programm wird nicht einmal geöffnet).
Fälle: `crates/lauf/src/ablauf_win/faelle/copilot_werkzeuge.rs` (die Option einmal, direkt dahinter genau die Liste, danach nur
die Sitzungsoptionen; kein argv ohne Liste; kein argv mit einer Sitzungsoption, die in die Liste fiele; die Liste deckt die
Tabelle 1; Gegenproben: das argv ohne die Option und die Sitzungsoptionen vor der Option bestehen die Prüfung nicht; alt: „Liste
am Ende des argv“) und `crates/lauf/src/ablauf_win/faelle/copilot_summe.rs`
(abweichende Summe: 69; Programm nicht zu öffnen: 69; fehlende Summe: 69 ohne Öffnen; Gegenprobe: das Programm der Summe startet,
einmal geöffnet; Form der festen Summe). Die Tests setzen eine Attrappen-Summe ein. Die Policy der IT (E3 (a)) folgt nach dem
Pilot; E3 „Vorgabe aus“ bleibt.

**Heim, Paket und Cache von copilot unter Windows (Nachtrag 17.12.2026, Entscheid des Orchestrators, 17.12.2026).** Die feste
Summe prüft nur `copilot.exe`. copilot entpackt seinen Code aber in einen Cache, kann eine neuere Fassung nach `.copilot\pkg`
laden und liest Einstellungen, MCP-Server und Sprachserver aus seinem Heim. Unter Linux schützt die Werkbank diese Orte
(`harness::COPILOT_KONFIGSCHUTZ_UNIX`, `profil::copilot_pkg_binden`). Unter Windows gilt seit 17.12.2026:

1. **Keine Aktualisierung.** Die Umgebung von copilot enthält `COPILOT_AUTO_UPDATE=false`
   (`ablauf_win::uebergabe::COPILOT_AKTUALISIERUNG`). pi und opencode erhalten die Variable nicht.
2. **Kein Ordner der Fassungen.** Vor dem Start prüft Schritt 8, dass `<Ordner des Containers>\.copilot\pkg` fehlt oder leer ist
   (`ablauf_win::sitzung::copilot_pkg_pruefen`), an derselben Stelle wie `opencode_cache_pruefen`. Sonst endet der Start mit 69
   `lauf.harness_fehlt` (`schritt=8.harness`), bevor eine Datei des Schritts 8 entsteht; die Helfer enden (fail closed).
3. **Ein Heim je Sitzung.** Jeder Start von copilot, auch einer der Fassung 1, erhält `<Sitzungsordner>\heim`. Der Container darf
   dort schreiben. `COPILOT_HOME` zeigt genau einmal darauf. Im Heim liegen drei Dateien, die der Container nur lesen darf, mit
   den Texten unter Linux: `settings.json` mit `{}`, `mcp-config.json` mit `{"mcpServers":{}}` und `lsp-config.json` mit
   `{"lspServers":{}}` (`ablauf_win::sitzung::COPILOT_HEIM_DATEIEN`). Der Container kann sie weder ändern noch ersetzen, denn
   im Ordner mit Schreiber darf er nur Einträge anlegen und eigene ändern (`winsys::eigen_anlegen_mit_schreiber`). Gelingt eine
   Datei nicht, endet der Start mit 70 `lauf.intern` vor dem Starter, und der Sitzungsordner geht.
4. **Ein Cache je Sitzung.** `XDG_CACHE_HOME` zeigt genau einmal auf `<Sitzungsordner>\cache`, einen neuen Ordner, in den der
   Container schreibt. copilot entpackt sein Paket so bei jedem Start aus dem geprüften Programm. Steht eine der beiden
   Variablen schon anders in der Umgebung, endet der Start mit 69 `lauf.harness_fehlt` (`schritt=8.harness`).

Gründe der Wahl. Für das Heim wurde der Sitzungsordner gewählt, nicht eine Prüfung von `<Ordner des Containers>\.copilot` in
Schritt 8. copilot schreibt dort `config.json`, Logs und `session-state`; eine solche Prüfung ließe darum schon den zweiten Start
scheitern. Für den Cache wurde ein neuer Ordner gewählt, nicht die Summen von `index.js`, `app.js` und `runtime.node`. Ein nur
lesbarer Cache bräuchte unter Windows ein vorher entpacktes Paket. Drei Summen ließen die übrigen Dateien des Pakets ungeprüft,
und die Summen stehen nicht im Repository. Der Preis ist das Entpacken bei jedem Start; unter Linux sind es etwa 166 MB und
3,93 s (gemessen mit 1.0.88 im Abschnitt „Konfigurationsorte von copilot“). Der Punkt 2 des Abschnitts „Gespräch unter Windows“
gilt nun für jede Fassung. Nicht gemessen ist, ob copilot 1.0.117 unter Windows `COPILOT_HOME` und `XDG_CACHE_HOME` folgt, ob
es mit `COPILOT_AUTO_UPDATE=false` nichts nachlädt und ob es `<Ordner des Containers>\.cache\copilot` liest (OPEN 84). Stand
bis 17.12.2026: copilot nutzte `.copilot` und `.cache` im Ordner des Containers, der von Start zu Start des Projekts bleibt.
Fälle: `crates/lauf/src/ablauf_win/faelle/copilot_heim.rs`, je Datei des Heims ein Fall.

**Gate von opencode unter Windows (Nachtrag 16.12.2026, Entscheid des Orchestrators, 16.12.2026).** In Schritt 8 prüft der Start
für opencode nach `such-mcp.exe` und vor dem Programm von opencode, den Orten und jeder Datei das Gate wie für pi
(`ablauf_win::sitzung::opencode_gate_pruefen`): das Gate `<Produktordner>\bin\wb-gate.exe` und die Hülle
`<Produktordner>\lib\gate\opencode\wb-gate.js` müssen reguläre Dateien ohne Reparse-Punkt sein; die Hülle wird ohne Folgen eines
Reparse-Punkts geöffnet, am Griff geprüft, und ihre sha256 (höchstens `HUELLE_MAX` Byte) muss
`a8a3015aee48956ca8f1c276d5e254907b2b803605e58d97c74646b316277b0d` sein (`ablauf_win::uebergabe::OPENCODE_HUELLE_SHA256`, gleich der
Zeile `lib/gate/opencode/wb-gate.js` in `paket/windows-x64/lieferumfang.txt`). Sonst endet der Start mit 69 `lauf.harness_fehlt`
und der Zeile `(schritt=8.harness)` vor jeder Datei (A165, fail closed; alt: ohne Schritt in der Zeile). Die Hülle steht dann als einziges Plugin in `OPENCODE_CONFIG_CONTENT`, wie unter Linux in
`/etc/opencode/opencode.json`: `{"plugin":["file:///<Laufwerk>:/<Pfad mit />"],…}` (`ablauf_win::uebergabe::opencode_mit_plugin`,
`datei_url`: `\` wird `/`, jedes Byte außer ASCII-Buchstaben, Ziffern, `-`, `.`, `_`, `~` und `/` wird prozentkodiert, etwa ein
Leerzeichen als `%20`). Ein Pfad ohne Laufwerk, in der Form `\\?\` oder UNC, oder mit einem Teil `.` oder `..` hat keine URL und
endet ebenso mit 69. Dass opencode 1.19.5 unter Windows das Plugin aus dieser URL lädt und ein Wurf der Hülle den Aufruf sperrt,
ist nicht gemessen; die Messung macht der nächste VM-Block. Findet sich in der Konfiguration kein Platz für das Plugin (ein
Modell `plugin` steht schon darin), endet der Start mit 69 `lauf.harness_fehlt` (`schritt=8.harness`); jede schon angelegte Datei
geht wieder, der Sitzungsordner zuletzt. Stand bis 16.12.2026: opencode startete unter Windows ohne Hülle, also
ohne Gate. Fälle: `crates/lauf/src/ablauf_win/faelle/gate_opencode.rs` und
`opencode_makes_no_files_of_pi_and_checks_its_own_gate` in `crates/lauf/src/ablauf_win/tests.rs` (alt:
`opencode_makes_no_files_of_pi_and_checks_no_gate`).

**pi unter Windows: Start mit Bun (Nachtrag 01.12.2026, Entscheid des Orchestrators, 30.11.2026).** Unter Windows startet „Lauf
starten“ pi nicht über ein Programm `pi`, sondern über die gelieferte Laufzeit Bun (Paketvertrag, Abschnitt „Gelieferte Laufzeit
Bun für pi (Windows)“). Das argv des Harness `pi` lautet dort

```
[<lib>\bun\bun.exe, <pi-einstieg>, --provider, <anbieter>, --model, <modell>, ...]
```

Alles ab `--provider` ist gleich der Linux-Form (`harness::argv`, `rust/crates/lauf/src/harness.rs`: Effort nach dem Modell, Option
der Sitzung am Ende). `<lib>` ist der Ordner `lib` unter dem Produktordner, also `%ProgramFiles%\Werkbank\lib`. `<pi-einstieg>` ist
die Datei `dist\bundle\cli.js` der Paketwurzel von `@earendil-works/pi-coding-agent` (Feld `bin.pi` in der npm-Registry für 1.6.1
und 1.7.0, geladen am 01.12.2026). Beide Pfade nimmt das Programm aus seiner eigenen Konfiguration, nie aus der Startdatei, der
Umgebung oder vom Agenten: Der Eintrag `harness.pi` von `lauf.json` nennt unter Windows den Einstieg, der Ort von Bun kommt aus dem
Produktordner. Den genauen Schlüssel legt Schritt L5 fest. Nie startet das Programm unter Windows `node`, eine Datei `pi.cmd` oder
`pi.ps1` und nie eine Shell dazwischen. Gründe: Eine `.cmd`-Datei liefe über `cmd.exe` und ihre Argumente über dessen
Zerlegung; unter Node hängen Kinder mit Pipes im AppContainer (Vertrag `windows-einschluss`, Abschnitt „OPEN“, Punkt 9, gemessen).
Die Protokollzeile `lauf.harness` (`argv_auszug`) bleibt gleich: Sie nennt den Harness `pi` und übergeht Werte ohne `--`, also
auch die Pfade von Bun und vom Einstieg. Fehlt `bun.exe` oder der Einstieg, endet Schritt 8 mit 69, `lauf.harness_fehlt`, wie bei
einem fehlenden Programm unter Linux. Unter Linux und macOS ändert sich nichts. Gebaut ist davon nichts; der Code kommt mit Schritt
L5. Woher der Einstieg von pi unter Windows kommt, ist offen (Paketvertrag, OPEN 36).

**Suchprogramm rg unter Windows (Nachtrag 10.12.2026; Entscheid des Orchestrators, 10.12.2026, Punkt a; Paketvertrag OPEN 59).**
opencode und pi rufen `rg` mit bloßem Namen auf. Das Paket liefert darum `lib\rg\rg.exe` (Paketvertrag, Abschnitt „Geliefertes
Suchprogramm ripgrep (Windows)“). In Schritt 8 setzt „Lauf starten“ den Ordner `<Produktordner>\lib\rg` vorn in `PATH` des
Agenten, vor die Programmordner der Einschlussdatei, `System32` und PowerShell. So findet der Harness die gelieferte Datei vor jeder
Datei eines Programmordners. Der Produktordner ist der Elternordner des Ordners des eigenen Programms
(`<Produktordner>\bin\werkbank-lauf.exe`). Den Pfad des eigenen Programms nennt das System (`std::env::current_exe`, unter Windows
`GetModuleFileNameW`); er kommt nie aus der Umgebung, der Startdatei oder vom Agenten. Hat der Pfad keine zwei Elternordner (etwa
`C:\werkbank-lauf.exe`), endet der Start in Schritt 8 nach dem Lesen der Orte mit 69, `lauf.einschluss_fehlt`, wie bei nicht
lesbaren Orten; er startet nie ohne den Ordner (fail closed). Der Schritt ändert nur `PATH`; die Freigaben von 6d bleiben, wie sie
sind. Ob der Container `lib\rg\` lesen und ausführen darf, regeln die Rechte des Produktordners im Paket, nicht dieser Schritt.
Code: `ablauf_win::uebergabe::rg_ordner` (reine Funktion, auf jedem System geprüft); an die erste Stelle von `PATH` setzt den Ordner
`ablauf_win::uebergabe::umgebung` über das Feld `rg` der Orte (Punkt 11, „rg aus dem Produkt“), genau einmal. Aufruf in
`ablauf_win::sitzung::schritte_7a_bis_8`, der Programmpfad im Feld `programm` der Orte (`sys::windows::plaetze`). Fälle:
`src/ablauf_win/uebergabe/tests.rs` (`the_rg_folder_is_lib_rg_of_the_product_folder_of_the_own_program`,
`the_path_of_the_container_begins_with_the_rg_of_the_product`) und `src/ablauf_win/tests.rs`
(`the_path_of_the_agent_starts_with_the_rg_folder_of_the_own_installation`, Gegenprobe: ohne den Schritt beginnt `PATH` mit dem
Programmordner, und der Fall wird rot; `an_own_program_without_a_product_folder_ends_with_69_before_the_starter`). Nicht gemessen
ist, ob Bun und opencode unter Windows vor `PATH` auch den Arbeitsordner nach `rg.exe` durchsuchen; den Arbeitsordner kann der
Agent schreiben (OPEN 50).

### Ablauf vor dem exec

| Schritt | Prüfung oder Handlung | bei Fehler: Exit, Code |
|---|---|---|
| 0 | eigene Umgebung: keine der Variablen `SSL_CERT_FILE`, `SSL_CERT_DIR`, `OPENSSL_CONF` ist gesetzt, auch nicht leer; vor allem anderen | 78, `lauf.tls_umgebung` |
| 1 | genau ein Argument, oder `--meldung <pfad>` mit absolutem `<pfad>` und danach genau ein Argument, wahlweise mit `--worker` direkt nach dem Pfad (Abschnitt „Modell oder Effort beim Worker nicht wählbar“); danach mit `--meldung` die Verbindung zum Socket des Dienstes (siehe „Meldung an den Dienst“) | 64, `lauf.aufruf`; 69, `lauf.meldung_fehlt` |
| 2 | Startdatei mit `O_NOFOLLOW` öffnen: reguläre Datei, Eigentümer ist die eigene Kennung, Modus genau 0600 | 66, `lauf.datei_modus`; nicht lesbar: 66, `lauf.datei_unlesbar` |
| 3 | zuerst die eigene Konfiguration lesen (siehe „Eigene Konfiguration“), dann die Einstellungsdatei lesen und nach Vertrag 2 prüfen | 78, `lauf.konfig_fehlt` oder `lauf.konfig_kaputt`; unter Windows auch 78, `lauf.ort_fremd` (Ort unbekannt oder nicht auf dem Volume des Windows-Verzeichnisses; Entscheid des Orchestrators, 02.12.2026; dazu, schon vor diesem Schritt, eine eigene Belegung des Laufwerks des Windows-Verzeichnisses in der Anmeldesitzung, Entscheid des Orchestrators, 02.12.2026, Auflage 2, Folgezug; alt: ohne diese Prüfung); dann 78, `lauf.einst_unlesbar` oder der `einst.*`-Code |
| 4 | Startdatei mit `lesen_datei` und `pruefen` prüfen (zweite Linie) | 65, der `start.*`-Code |
| 4 (Sperre `auto`) | das Modell des Starts führt `auto` nicht als eigenes Glied (`modellwahl::fuehrt_auto`, jede Schreibweise); direkt nach Schritt 4, vor 4a, vor der Vorgabe der Firma, vor jeder Datei und jedem Kind (Abschnitt „Sperre `auto`“; Entscheid des Orchestrators, 29.11.2026) | 69, `lauf.modell_auto` |
| 4a | lokale Route: Die Route hat `ziel` (fehlt bei Einstellungen der Fassung 1); trägt sie kein `modell`, hat der Start ein Modell (Abschnitt „Lokale Route ohne Modell“; alt: „Die Route hat `ziel` und `modell`“) | 78, `lauf.ziel_fehlt`; Start ohne Modell: 65, `start.schluessel_fehlt` |
| 4b | nur Worker: Modell und weitergegebener Effort sind nach Vertrag `modellwahl` wählbar (nur mit `--worker`; Abschnitt „Modell oder Effort beim Worker nicht wählbar“; gebaut, nach der Prüfung der Vorgabe der Firma und vor Schritt 5; alt: „nicht gebaut“) | 69, `lauf.modellwahl_nicht_geprueft`, `lauf.modell_nicht_waehlbar` oder `lauf.effort_nicht_waehlbar` |
| 5 | Arbeitsordner existiert und ist ein Ordner | 65, `lauf.ordner_fehlt` |
| 5a | nur mit `marker`: Zählordner mit `O_NOFOLLOW` öffnen; er existiert, ist ein Ordner, gehört der eigenen Kennung und hat Modus genau 0700 | 73, `lauf.marker_ordner` |
| 5b | Ordnermarke prüfen und schreiben (siehe „Ordnermarke“) | 78, `lauf.ordner_marke_kaputt` (auch die weiteren Wege unter „Prüfung in Schritt 5b“); 78, `lauf.ordner_marke_kennung`; 77, `lauf.ordner_anderer_kunde`; 77, `lauf.ordner_hoeher_markiert` |
| 5c | neben der Startdatei liegt weder `suche.pid` noch `modellweg.pid` (auch kein Verweis dieses Namens): Das Programm schreibt nie über eine Datei, und ein Ordner, den mehrere Sitzungen teilen (etwa das Heim), kann noch Dateien eines früheren Laufs tragen; kein Kind ist gestartet, die Datei bleibt | 73, `lauf.startordner_belegt` |
| 5d | nur Fassung 2 mit `fortsetzung_von` nicht `null`: Option zum Fortsetzen, Gespräch der Vorgängersitzung (siehe „Fassung 2: `fortsetzung_von` und Fortsetzen“) | 69, `lauf.fortsetzung_unmoeglich`; 66, `lauf.fortsetzung_fehlt`; 65, `lauf.fortsetzung_kaputt`; 65, `lauf.fortsetzung_fremd`; 73, `lauf.sitzung_belegt` |
| 6 | Einschluss ist verfügbar (Variante A oder B). Der Code (`ablauf.rs:424-460`) prüft fünf Bedingungen: das System ist Linux; der Starter (im Prüfbau `bwrap`) ist ausführbar; Deskriptor 3 ist reservierbar; kein Deskriptor außer den eigenen der Meldung ist geerbt; bei `copilot` auf einer Cloud-Route ist die Verteilung bekannt, also der Ort des System-Bundles. Unter Windows gelten fuer die Schritte 6 bis 8 die Schritte 6a bis 8c des Vertrags windows-einschluss; bis sie gebaut sind, endet Schritt 6 ausserhalb von Linux mit 69 (ablauf.rs einschluss_pruefen). Unter macOS gelten fuer die Schritte 6 bis 8 die Schritte 6a bis 8f von Fassung 2 des Vertrags macos-einschluss (`rust/spec/macos-einschluss/fassung-2/README.md`, Abschnitt 6, mit Schritt 6g zwischen 6d und 6p); bis sie gebaut sind, endet Schritt 6 unter macOS mit 69 wie heute (Nachtrag 16.12.2026). Unter Windows laufen heute die Schritte 6a bis 6d mit den Freigaben, 7a, 7b und 8 bis zum Start des Starters, dessen Exitcode das Ende ist (Punkte „Freigaben von 6d und Schritte 7a bis 8 im Ablauf“ und „Ende“ im Nachtrag „Stand des Baus unter Windows“, Fortschreibung 08.12.2026). alt: „Unter Windows laufen heute die Schritte 6a bis 6d bis vor die Freigaben; dort endet der Start mit 69 (Punkt „Ende“ im Nachtrag „Stand des Baus unter Windows“, Fortschreibung 04.12.2026), und er startet keinen Agenten.“ alt: „Unter Windows erreicht der heutige Stand Schritt 6 nie: Er endet in Schritt 1 (mit `--meldung`, 69 `lauf.meldung_fehlt`) oder in Schritt 2 (ohne, 66 `lauf.datei_modus`), siehe „Plattformen in Fassung 1“; auch so startet er keinen Agenten. Mit `winsys` (L3) rückt das Ende auf diesen Schritt 6.“ alt: „Unter Windows ist der Crate `lauf` heute leer (`lib.rs:16`, `#![cfg(unix)]`): Das Programm erreicht Schritt 0 nicht und endet mit Exit 2“. Nachtrag 30.11.2026; Zeilen neu gemessen am 30.11.2026: `ablauf.rs:616-645`, alt: `ablauf.rs:653-682`, davor `ablauf.rs:424-460`. Den heutigen Stand unter Windows nennt der Nachtrag „Stand des Baus unter Windows“ unter „Plattformen in Fassung 1“ (Entscheid des Orchestrators, 01.12.2026) | 69, `lauf.einschluss_fehlt` |
| 6g | nur mit dem Schlüssel `ausfuhrtor` der eigenen Konfiguration, nach Schritt 6 und vor Schritt 6a: Repo der Person prüfen, beim ersten Start Anker setzen und Repo des Agenten klonen, ab dem zweiten Start Agenteneintrag, Anker, innere Repos und `fsck` im Einschluss prüfen und offene Arbeit nachholen (Abschnitt „Eigener Git-Ordner des Agenten“, Punkte 1, 6, 12 und 14; was davon gebaut ist, steht dort unter „Stand des Baus“). alt: „nur mit dem Schlüssel `ausfuhrtor` der eigenen Konfiguration, nach Schritt 6 und vor Schritt 6a: Git-Ordner eines verknüpften Worktrees einrichten und prüfen (Abschnitt „Git-Ordner eines verknüpften Worktrees“, Punkte 1, 5 und 6)“ | 69, `lauf.git_umgebung`; 69, `lauf.hookpfad_fehlt`; 69, `lauf.mensch_hookpfad_fehlt`; 69, `lauf.git_zustimmung_fehlt`; 69, `lauf.harness_form_ungemessen` mit `lauf.harness_form: git-ort` (ein Harness in einem Ort von git, Abschnitt „Werkzeug-Zelle“); 69, `lauf.git_untermodul`; 69, `lauf.git_zeilenende`; 69, `lauf.git_aufbau`; 69, `lauf.git_anker_fehlt`; 69, `lauf.git_name_belegt`; 69, `lauf.git_inneres_repo`; 69, `lauf.git_agent_kaputt`. alt: „…; im Übergang auch 69, `lauf.git_nicht_nackt` und 69, `lauf.git_zweig_fremd`“; davor „69, `lauf.git_umgebung`; 69, `lauf.git_nicht_nackt`; 69, `lauf.hookpfad_fehlt`; 69, `lauf.git_zweig_fremd`; 69, `lauf.mensch_hookpfad_fehlt`“ |
| 6a | nur Harness `copilot`: Paket der CLI bereitstellen (siehe „Paket der Copilot CLI“): Form lesen, Cache-Ordner prüfen, unter Sperre prüfen und nötigenfalls im kleinen Einschluss vorentpacken; vor jedem Kind. Ist `harness.copilot` kein ausführbares Programm, überspringt der Schritt und Schritt 8 meldet `lauf.harness_fehlt` wie bisher (Quelle 1, siehe Schritt 8) | 78, `lauf.paket_form`; 73, `lauf.paket_cache`; 69, `lauf.paket_entpacken` |
| 7 | Socket-Ordner 0700 anlegen, Such-Prozess starten (siehe unten) und auf `{"bereit":true}` warten, Frist 10 s | 69, `lauf.suche_fehlt` (Start scheitert) oder `lauf.suche_nicht_bereit` (Frist verstrichen) |
| 7a0 | nur Cloud-Route: Zielliste des Modellwegs schreiben (siehe „Zustandsordner der Installation“), vor dem Start des Modellwegs; hat die Route kein Netzziel, das die Liste tragen kann, oder mehr als 16 (Vertrag 8, Abschnitt 12: `ziele[]` hat 1 bis 16 Einträge), oder hat sie ein Netzziel mit `zugriff` gleich `kopf-einsetzen` in der Unterdomänen-Form `*.name` (die Liste kennt kein `*`), endet der Schritt mit demselben Fehler, bevor eine Zielliste oder eine Wegwerf-CA entsteht; das Programm startet nie still ohne ein solches Ziel | 73, `lauf.zielliste` |
| 7a | Modellweg starten (siehe unten): bei lokaler Route Betriebsart `openai-lokal`, bei Cloud-Route `kopf-einsetzen` mit den Netzzielen; auf `{"bereit":true}` warten, Frist 10 s. Exit 75 des Modellwegs vor der Bereitschaft ist `lauf.halter_fehlt`. Fehlt der Eintrag der Route in `schluessel` der eigenen Konfiguration (Schlüsseldatei), endet der Schritt bei einer lokalen Route immer, bei einer Cloud-Route nur mit gebundenem Ziel (`schluessel: true`) mit `lauf.modellweg_fehlt`, bei der Cloud-Route vor Schritt 7a0 (also ohne Zielliste und ohne CA); ohne gebundenes Ziel startet der Lauf mit leerem Schlüsselnamen (`ablauf.rs:670-675`, `:724-730`) **Firmenweg (Vertrag 8, Teil E, E3 Punkt 4; Entscheid des Orchestrators, 18.12.2026):** Als erste Handlung des Schritts prüft `lauf::firmenweg::pruefe_route` die Route; an einem Firmenweg endet eine Diagnose den Start vor Zielliste, CA und Modellweg, ohne Rückfall: `fw.schluessel_fehlt` mit `lauf.modellweg_fehlt` (69), `fw.ca_offen` und `fw.ca_abgelehnt` mit `lauf.ca_nicht_zugelassen` (78), `fw.telemetrie_offen` und `fw.ziel_adresse` mit `lauf.firmenweg_vorgabe` (78; Nachtrag 18.12.2026), jeweils mit der zweiten Zeile `lauf.firmenweg: <code>: <satz>`. Eine Route ohne Firmenweg startet unverändert. **Gateway-Schlüssel im Halter (Nachtrag 18.12.2026; Vertrag 8, Abschnitt 5.2):** Eine lokale Route mit `https`-Ziel startet den Modellweg mit `--halter-ziel <host des ziel>` statt `--schluessel-datei`; ihren Eintrag in `schluessel` liest der Schritt nicht, und ohne Eintrag endet er nicht mit `lauf.modellweg_fehlt`. Ob der Halter den Schlüssel hat, misst der Schritt vor `pruefe_route` als Wahrheitswert: liegt in der Ablage des Halters der Person eine Datei `anmeldung.gateway` (nur `fstat` ohne Verweis, nie der Inhalt); ohne sie endet der Start mit `fw.schluessel_fehlt` und `lauf.modellweg_fehlt` (69). Schritt 4b liest für diese Route die Liste des Halters (Vertrag `modellwahl`, Abschnitt 3, „Gateway über den Halter“). Die Loopback-Route mit `http` bleibt bei ihrer Schlüsseldatei. alt: Jede lokale Route brauchte ihren Eintrag in `schluessel` und gab ihn als `--schluessel-datei` weiter | 69, `lauf.modellweg_fehlt` (Start scheitert) oder `lauf.modellweg_nicht_bereit` (Frist verstrichen) |
| 8 | Einschluss bauen, Zustandsordner und bei `pi` die Anbieter-Definition schreiben, Umgebung des Harness setzen, danach den Wächter starten (siehe „Lebensdauer“), den Startbefehl (Starter, im Prüfbau `bwrap`) als Kind über das Trampolin starten (siehe „Elternprozess des Starters“) | 69, `lauf.harness_fehlt`, aus zwei Quellen: (1) `lauf` selbst, wenn das Programm des Harness in `lauf.json` fehlt oder nicht ausführbar ist oder unter Linux das Gate des Harness fehlt (Abschnitt „Einrichtung des Gate“) oder bei `pi`, `opencode` und `copilot` das Programm der Wissenssuche `programme.such_mcp` fehlt oder nicht ausführbar ist (Absatz „Programm der Wissenssuche in Schritt 8“ unter dieser Tabelle; alt: „oder unter Linux das Gate des Harness fehlt (Abschnitt „Einrichtung des Gate“; `beschreibung_bauen`; nach Such-Prozess“) (`beschreibung_bauen`; nach Such-Prozess, Modellweg und PID-Dateien, vor dem Sitzungsordner und dem Trampolin; die Kinder werden beendet) oder bei `pi` der Vorlauf die Hülle nicht belegt (dort, „Ladebeleg der Hülle von `pi`“; nach dem Start des Wächters, vor der Protokollzeile), (2) das exec des Trampolins in den Starter scheitert (die Zeile schreibt das Trampolin); 73, `lauf.sitzung_belegt` (der Sitzungsordner `sitzungen/<sitzung>` besteht schon: ein Sitzungsname gilt einmal; auch, wenn `gespraeche/<sitzung>` schon besteht). Fassung 2: `gespraeche/<sitzung>` anlegen oder beim Fortsetzen umbenennen und die Sitzungsoption anhängen; Fassung 1: `gespraeche/<sitzung>` nur mit `gespraech.json` ohne Kennung anlegen (Abschnitt „Fassung 2: `fortsetzung_von` und Fortsetzen“). Nach dem Start des Wächters, vor dem Start des Halteprozesses (Abschnitt „Worker anfordern“) und vor der Übergabe an das Trampolin: genau eine Protokollzeile `lauf.harness` mit dem Auszug des argv in die Kette `gateway` (Vertrag 5, Abschnitt 6.9; Entscheid des Orchestrators, 28.11.2026); stderr bleibt leer; ohne die Zeile keine Übergabe: 73, `lauf.protokoll` (die Zeile ist nicht schreibbar; fail closed wie die Zeile von `werkbank-ordnermarke`; die Kinder werden beendet, ein Halteprozess ist noch nicht gestartet, und die Code-Zeile geht direkt über die Verbindung); 69, `lauf.harness_form_ungemessen` (ein Harness-Programm der Konfiguration in einer ungemessenen Paketform, Abschnitt Z-W1) |
| jeder | unerwarteter Fehler im Programm | 70, `lauf.intern` |

**Programm der Wissenssuche in Schritt 8 (Unix; Entscheid des Orchestrators, 08.12.2026).** Für `pi`, `opencode`, `copilot` und
`claude` prüft „Lauf starten“ in Schritt 8 das Programm `programme.such_mcp` aus `lauf.json` (`such_mcp_bereit` in
`crates/lauf/src/ablauf.rs`, aufgerufen in `beschreibung_bauen` neben `gate_bereit`). Es gilt die Regel des Gate-Programms
(Abschnitt „Einrichtung des Gate“, `datei_ohne_verweis_gut`): `lstat` ohne Folgen eines Verweises, eine reguläre Datei,
Eigentümer root oder der eigene Nutzer, für Gruppe und andere nicht schreibbar, ausführbar für den Eigentümer. Ein Verweis, auch
auf ein gültiges Programm, gilt als fehlend. Sonst endet der Start mit 69, `lauf.harness_fehlt` (Quelle 1), für alle drei
Harnesses gleich und vor der Übergabe: nach Such-Prozess, Modellweg und PID-Dateien, vor dem Sitzungsordner, dem Gespräch, den
Dateien des Harness und dem Trampolin; die Kinder werden beendet. Hergeleitet: Ein Start ohne Suche wirkt gesund und gibt falsche
Antworten. alt: „`claude` bekommt keinen Such-Server und ist ausgenommen.“ Vertragsfälle:
`aufruf-such-mcp-fehlt-<harness>`, `aufruf-such-mcp-nicht-ausfuehrbar-<harness>` und `aufruf-such-mcp-verweis-<harness>`.
alt: „Unter Windows gilt die Prüfung noch nicht.“

**Programm der Wissenssuche unter Windows (Entscheid des Orchestrators, 09.12.2026).** Dieselbe Pflicht gilt unter Windows für
`pi`, `opencode` und `copilot` (`ablauf_win::sitzung::such_mcp_pruefen`, `MIT_SUCH_MCP`). Am Anfang von Schritt 8, nach 7a und 7b
und vor den Orten, muss `programme.such_mcp` (`such-mcp.exe`) eine reguläre Datei sein, gelesen ohne Folgen eines Verweises, und
kein Reparse-Punkt irgendeiner Art (`SitzungSystem::programm_da`, `crates/lauf/src/sys/windows.rs`, nur `std`). Eine Regel zu
Eigentümer oder Ort hat der Windows-Start für seine anderen Programme nicht: Ein fehlender Helfer scheitert erst beim Start
(Schritte 7a und 7b), ein fehlender Harness am Starter. Fehlt das Programm, endet der Start mit 69, `lauf.harness_fehlt`, vor der
Übergabe; Such-Prozess und Modellweg enden mit ihrem Job. Danach bildet Schritt 8 den Befehl des Werkzeugs `[<such-mcp.exe>,
"--socket", <Pipe aus 7a>]` (`ablauf_win::uebergabe::such_befehl`). Hat die Pipe nicht die Form `\\.\pipe\wb-such-` mit 32 kleinen
Hex-Zeichen, gibt es keinen Befehl, `opencode` bekommt keine Konfiguration, und der Start endet mit 69, `lauf.harness_fehlt`
(fail closed). `pi` bekommt den Befehl in seiner MCP-Datei (nächster Absatz), `copilot` endet schon in 7b (keine Form). alt:
„`pi` endet unter Windows weiter in Schritt 8 (keine Anbieterdatei), `copilot` schon in 7b (keine Form).“ Fälle:
`a_start_without_its_search_tool_ends_as_harness_missing_before_the_handover` (opencode und pi im Ablauf) und
`each_harness_with_the_search_tool_needs_its_program` (alle vier Harnesses) in `crates/lauf/src/ablauf_win/tests.rs`;
`the_search_tool_is_the_program_with_the_pipe_of_the_session`, `opencode_names_the_search_tool_with_its_pipe_as_its_only_mcp_server`
und `without_the_pipe_opencode_has_no_configuration_and_no_environment` in `crates/lauf/src/ablauf_win/uebergabe/tests.rs`.
Vertragsfälle in `faelle/` gibt es dafür nicht, denn der Fall-Läufer kennt nur die Unix-Form.

**pi unter Windows: Anbieterdatei und Suchwerkzeug (Entscheid des Orchestrators, 10.12.2026).** Unter Windows gibt es keine
Bindung. Der Ordner des Containers (`USERPROFILE`) gehört praktisch dem Container und bleibt von Start zu Start des Projekts;
eine Datei dort kann der Agent ersetzen. Darum liegen die zwei Dateien von pi außerhalb davon, in einem Ordner je Sitzung, den der
Container nur liest. Schritt 8 für `pi`, in dieser Reihenfolge (`ablauf_win::sitzung`, `crates/lauf/src/sys/windows.rs`, nur über
`winsys` und `std`, kein neues `unsafe`):

1. **Gate** (`pi_gate_pruefen`), nach `such-mcp.exe` und vor den Orten. Aus dem Produktordner wie Bun: das Gate
   `<Produktordner>\bin\wb-gate.exe`, die Hülle `<Produktordner>\lib\gate\pi\wb-gate.js` (Vertrag `gate`, Abschnitt 9, Spalte
   „Ziel Windows“) und die Recall-Hülle `<Produktordner>\lib\brain\pi\wb-recall.js` (Vertrag `brain-hooks`, 4.7). Gate und Hülle
   müssen reguläre Dateien ohne Reparse-Punkt sein; die Hülle wird ohne Folgen eines Reparse-Punkts geöffnet, am Griff geprüft und
   ihre sha256 (höchstens `HUELLE_MAX` Byte) muss `PI_HUELLE_SHA256` sein. Ebenso der Vorlader
   `<Produktordner>\lib\gate\pi\wb-gate-vorlader.cjs` mit `PI_VORLADER_SHA256` (Nachtrag `marke-kanal.md`, Abschnitt 9, Punkt 7; seit
   15.12.2026). Sonst 69, `lauf.harness_fehlt`, vor jeder Datei (A165).
   Die Recall-Hülle ist fail-safe wie unter Linux: Nur mit `PI_RECALL_SHA256` kommt `-e <recall>` ins argv, sonst startet pi ohne sie.
2. **argv**: `[<bun>, --no-install, --config=<konfig>\bunfig.toml, --tsconfig-override=<konfig>\tsconfig.json, --no-env-file,
   <cli.js>, --no-extensions, -e, <hülle>,
   (-e, <recall>), -e, builtin:mcp, --no-approve, --no-skills, (--no-session,) --provider, wb-lokal, --model, <modell>, …]`. Die
   Optionen von Bun nach `--no-install` stehen in Punkt 8. Die Optionen des Gate sind die der Linux-Form
   (`gate::pi_optionen`), eingefügt nach `cli.js`. Dazu kommen zwei Optionen nur unter Windows: `--no-skills`, denn pi liest
   `~/.agents/skills` aus `HOME` oder `homedir()`, unter Windows also aus dem Ordner des Containers, unabhängig vom Vertrauen in das
   Projekt (gelesen im npm-Paket 1.7.0); `--no-session` nur noch bei Fassung 1, deren Start kein Gespräch führt
   (Nachtrag 15.12.2026, Absatz „Fortsetzen unter Windows“; alt: „`--no-session`, denn das Gespräch hat unter Windows noch keinen Ort
   (OPEN 49).“).
3. **Sitzungsordner** `<sitzungen>\<sitzung>` (Schlüssel `sitzungen` von `lauf.json`): neu, nie über einen Eintrag, nur für die
   eigene Kennung (`winsys::eigen_anlegen`), danach am Griff `winsys::nicht_umgelenkt`. Besteht ein Eintrag: 73,
   `lauf.sitzung_belegt`, wie unter Unix; ist ein Ordner auf dem Weg umgelenkt: 69, `lauf.einschluss_fehlt`; jeder andere Fehler:
   70, `lauf.intern`.
4. **Dateien** in `<sitzungen>\<sitzung>\konfig`: der Ordner, `models.json` (`ablauf_win::uebergabe::pi_anbieter`: Sitzungsport,
   `"apiKey":"$OPENAI_API_KEY"`, nie der Schein) und `mcp.json` (`ablauf_win::uebergabe::pi_mcp`: genau der Server `such-mcp` mit
   dem Befehl `[<such-mcp.exe>, "--socket", <Pipe aus 7a>]`, `"exposure":"direct"`), dazu die `bunfig.toml` mit der einen Zeile
   `preload = ["<Vorlader>"]` (`ablauf_win::uebergabe::pi_bunfig`; nach dem Anlegen zurückgelesen, eine Abweichung endet mit 69,
   `lauf.harness_fehlt`; alt: „die leere `bunfig.toml`“) und `tsconfig.json` mit `{}` (Punkt 8), die Platzhalter `auth.json`, `settings.json`, `trust.json`, `mcp-auth.json`,
   `models-store.json` und `keybindings.json` mit `{}`, die leeren Platzhalter `AGENTS.override.md`, `AGENTS.md`, `CLAUDE.md`,
   `SYSTEM.md` und `APPEND_SYSTEM.md` und die leeren Platzhalterordner `bin`, `extensions`, `git`, `npm`, `prompts`,
   `sessions`, `skills` und `themes` (Punkt 10). Den Ordner
   `konfig` selbst legt `winsys::eigen_anlegen_mit_unterordnern` an (K3, siehe „Abweichung von Unix“): Besitzer die Person, die
   Liste entsteht mit dem Ordner und wird zurückgelesen; der Container liest und durchquert ihn, legt Ordner darin an
   (`FILE_ADD_SUBDIRECTORY`) und hat auf diesen Ordnern „Ändern“ (`(CI)(IO)M`, ohne `FILE_DELETE_CHILD`), auf Dateien nur
   „Lesen“ (`(OI)(IO)R`). So legt pi seine Sperrordner `<datei>.lock` an und entfernt sie wieder. Jeder Eintrag darin kommt aus
   `winsys::eigen_anlegen_mit_leser` mit der AppContainer-SID des Projekts als einzigem Leser, mit eigener geschützter Liste. Der
   Container liest und listet sie, er schreibt, löscht, benennt um und ändert keine Liste; eine Datei legt er in `konfig` nicht
   an. Ein Fehler: 70, `lauf.intern`.
5. **Freigaben ein zweites Mal** mit `konfig` als weiterem Ordner nur zum Lesen (`winsys::freigaben_setzen`): So bekommen die
   Eltern von `konfig` den Eintrag `(RA,S)`, der Sitzungsordner den der Fähigkeit. Einträge, die schon stehen, schreibt der
   Aufruf nicht neu. Ein Fehler: 69, `lauf.einschluss_fehlt` (für einen geprüften Programmordner `lauf.programmordner_gesperrt`). `konfig` selbst bekommt dabei „Lesen und Ausführen“ mit Vererbung
   `(OI)(CI)` für den Container; die Liste von `konfig` am Ende ist darum die Form „eng“ aus Punkt 4 plus diese Zeile (Befund des
   Gegenlesens vom 10.12.2026; die Form „eng“ wurde mit dem Treiber gemessen, nicht über `lauf`). Hergeleitet harmlos: `konfig`
   gibt dem Container „Lesen und Ausführen“ schon selbst, die Platzhalter haben geschützte Listen und erben nichts, und ein
   Ordner des Agenten hat „Ändern“ schon aus `(CI)(IO)M`. Die Liste am Ende misst der VM-Fall `vm_k3_angriffe_auf_konfig`, der
   `konfig` über `harnessordner_anlegen` mit dem echten System von `lauf` anlegt: Für den Container stehen genau die drei
   Zeilen der Form „eng“ und genau diese eine Zeile, sonst nichts. Die Zeile bleibt (Entscheid des Orchestrators, 10.12.2026);
   eine Freigabe nur für die Eltern von `konfig` gibt es nicht. Grund, hergeleitet: „Lesen und Ausführen“ gibt dem Container
   nur Lesen und Ausführen; Lesen hat er über „eng“ ohnehin, Ausführen kann er auch im eigenen Arbeitsordner. Derselbe Fall
   misst am Sitzungsordner den Eintrag der Fähigkeit aus diesen Freigaben. Seit Schritt 6d Programmordner nur noch prüft und nie
   schreibt, geht `konfig` als Leseordner in den Aufruf (`winsys::freigaben_setzen`, Parameter `leseordner`; Entscheid des
   Orchestrators, 11.12.2026): `konfig` liegt im Profil der Person und gehört ihr, nicht der Installation, darum schreibt der
   Aufruf ihn wie den Arbeitsordner, nur mit „Lesen und Ausführen“ statt „Ändern“, und seine Eltern bekommen `(RA,S)` der
   Fähigkeit, wo es fehlt. Die Einträge und die Liste am Ende sind dieselben wie vorher. Als Programmordner geprüft endete der
   Start hier mit 69, `lauf.programmordner_gesperrt`, denn niemand schreibt diese Einträge sonst. Schritt 6d selbst übergibt
   keinen Leseordner. alt: „mit `konfig` als weiterem Ordner nur zum Lesen“ als weiterer Programmordner.
6. **Umgebung**: `PI_CODING_AGENT_DIR` = `konfig`, `PI_OFFLINE=1` und `PI_TELEMETRY=0` wie unter Unix
   (`einschluss::PI_UMGEBUNG`), `XDG_CONFIG_HOME` = `konfig` (Punkt 8), der Schein in `OPENAI_API_KEY`, in `WB_GATE_KANAL` der Griff
   des Kanals der Marke, nie der Einmalwert (Punkt 7). Bei Fassung 2 dazu `PI_CODING_AGENT_SESSION_DIR` = `<sitzungen>\<sitzung>\gespraech`
   (Absatz „Fortsetzen unter Windows“). alt: „der Einmalwert der Marke in `WB_GATE_MARKE`“; „`PI_CODING_AGENT_DIR` = `konfig`, `PI_OFFLINE=1`, der Schein …“
7. **Ladebeleg im selben Lauf (Entscheid des Orchestrators, 10.12.2026; ersetzt unter Windows den Vorlauf).** Vor den Orten zieht
   das Programm einen Einmalwert aus 32 kleinen Hex-Zeichen, getrennt vom Zufall der Such-Pipe (`ablauf_win::sitzung::pi_marke`;
   ohne Zufall 69, `lauf.einschluss_fehlt`). Er geht über eine Pipe an den Starter und von dort an den Agenten (Nachtrag
   `marke-kanal.md`, Abschnitte 5 und 10); der Vorlader liest ihn vor `cli.js`, die Hülle (Fassung 6) holt ihn dort ab. Sie legt die Datei `<Ordner des Containers>\Temp\wb-gate-<wert>`
   mit dem Wert als Inhalt an, erst nachdem pi ihren Handler `tool_call` angenommen hat (Vertrag `gate`, Abschnitt 9). Nach dem
   Start des Starters und vor `laeuft` wartet das Programm höchstens 10 s darauf (`uebergabe::MARKE_FRIST`, Echtzeitschutz beim
   ersten Laden). Als Marke zählt nur eine reguläre Datei, geöffnet ohne Folgen eines Reparse-Punkts, mit genau dem Wert; ein
   Ordner, eine Junction, ein Verweis oder ein anderer Inhalt zählt nicht. Danach löscht das Programm die Datei. Fehlt die Marke,
   schickt es `lauf_ende` für die Sitzung an den Plattformdienst (bis zu dreimal, bis er antwortet; der Dienst schließt den Job
   des Laufs, und jeder Prozess darin endet), beendet den Starter, wartet auf ihn und endet mit 69, `lauf.harness_fehlt`; die
   Dateien von pi bleiben liegen (siehe „Räumen“ unten; alt: „…, wartet auf ihn, räumt die Dateien von pi und endet mit 69“); mit `--meldung` geht diese Zeile an den Dienst und nie `laeuft`. Gründe für eine Datei statt einer Zeile
   auf stderr: Der Agent schreibt in das Terminal des Programms, das Programm liest seine Ausgabe nicht; der Einmalwert ist
   keinem früheren Lauf bekannt, und vor dem Laden der Hülle nimmt pi keine Eingabe an. Grenzen stehen in OPEN 49.
8. **Bun liest nichts aus Arbeitsordner und Heim (Entscheid des Orchestrators, 10.12.2026).** Arbeitsordner und Ordner des
   Containers bleiben von Start zu Start und sind für den Agenten schreibbar. Bun liest beim Start `bunfig.toml` (mit `preload`)
   und `.env*` aus dem Arbeitsordner und sucht eine `tsconfig.json` (Hilfe von `bun.exe` 1.4.4: „Default `$cwd/tsconfig.json`“).
   Ein Preload dort liefe vor pi im selben Prozess wie die Hülle. Das Programm schließt diese Orte in zwei Schichten: Bun bekommt
   `--config=<konfig>\bunfig.toml`, eine Datei in `konfig`, die nur den Vorlader lädt (alt: „eine leere Datei in `konfig`“), `--tsconfig-override=<konfig>\tsconfig.json`, eine Datei mit
   `{}` in `konfig`, und `--no-env-file`; dazu zeigt `XDG_CONFIG_HOME` auf `konfig`. Gemessen in der VM mit `bun.exe` 1.4.4
   (10.12.2026): ohne `--config` lädt Bun den Preload einer `bunfig.toml` im Arbeitsordner, mit nicht; ohne
   `--no-env-file` setzen `.env`, `.env.local` und `.env.development` Variablen, mit nicht; eine globale `.bunfig.toml` im Heim
   oder unter `XDG_CONFIG_HOME` las Bun in keiner Form; das Feld `bun` in `package.json` wirkt nie. Eine `tsconfig.json` mit
   `paths` im Arbeitsordner lenkt den Import einer Datei im Arbeitsordner um, aber weder in der Form ohne
   `--tsconfig-override` noch mit ihr einen Import von pi oder der Hülle (Fälle: `paths` und `extends` lenken
   `jiti` nicht um; `package.json` mit `name`, `imports` und `type`, `node_modules\jiti` und
   `.env*` mit `NODE_OPTIONS`, `HTTPS_PROXY` und `NODE_TLS_REJECT_UNAUTHORIZED` im Arbeitsordner ändern weder das Laden noch
   die Umgebung in pi). Hergeleitet: Bun nimmt die `tsconfig.json` am Ort der importierenden Datei, und kein Elternordner von
   `cli.js` und der Hülle ist für den Container schreibbar (gemessen: alle verweigert). `--tsconfig-override` ist darum die
   zweite Schicht (Entscheid des Orchestrators, 10.12.2026). Unter Linux startet pi mit `node` (Shebang von `cli.js`); dort
   wirkt keiner dieser Orte (gemessen mit node v26.8.1 ohne den Einschluss, mit Gegenprobe über die Umgebung).
   pi selbst liest `XDG_CONFIG_HOME` nicht (gelesen im npm-Paket 1.7.0); sein Ordner kommt aus `PI_CODING_AGENT_DIR`. Die Orte
   stehen je Harness in einer Beschreibung (`harness::Konfigschutz`, `harness::konfigschutz`, `harness::schutz_optionen`): Optionen,
   die einen Ort abschalten, leere Dateien in `konfig` mit der Option, die sie nennt, Variablen mit dem Wert `konfig`, und Ordner und
   Dateien mit festem Inhalt, die der Start in `konfig` anlegt. Einträge haben `pi` (`PI_KONFIGSCHUTZ`) und `opencode`
   (`OPENCODE_KONFIGSCHUTZ`, Absatz „Konfigurationsorte“). alt: „Nur `pi` hat bisher einen Eintrag (`PI_KONFIGSCHUTZ`).“ Die
   Dateien tragen ihren Inhalt (`dateien`), dazu Platzhalter (`platzhalter`, `platzhalter_ordner`; die Ordner und Dateien mit
   festem Inhalt von `opencode` stehen in diesen Feldern) und ob `konfig` Sperrordner erlaubt (`sperrordner`).
   Für `opencode` legt Schritt 8 denselben Sitzungsordner und `konfig` an wie für `pi`, ohne Anbieter- und MCP-Datei
   (`ablauf_win::sitzung::harnessordner_anlegen`), mit denselben Codes und demselben Räumen. Ob jede Schicht greift, misst der VM-Block mit der gelieferten `bun.exe`
   1.4.4 (Fall: der Agent legt einen Preload in den Ort, der nächste Start lädt ihn nicht; Gegenprobe: ohne die Schichten lädt
   er ihn); bis dahin ist die Wirkung hergeleitet.
9. **Kein Programm aus dem Arbeitsordner.** pi startet `where` (für `pwsh.exe`, `powershell.exe`, `git.exe`), `rg` und `fd` mit
   bloßem Namen (gelesen im npm-Paket 1.7.0, `utils/shell.js`, `utils/tools-manager.js`), und sein Arbeitsordner ist der
   Ordner des Laufs, den der Agent schreibt. Windows sucht einen bloßen Namen sonst zuerst im aktuellen Ordner (libuv und
   `where.exe` fragen `NeedCurrentDirectoryForExePathW`). Ein Programm dieses Namens dort liefe mit dem Token des Harness, am
   Gate vorbei. Darum steht `NoDefaultCurrentDirectoryInExePath=1` in der Umgebung jedes Harness unter Windows
   (`ablauf_win::uebergabe::KEIN_ARBEITSORDNER_IM_PFAD`), bei pi und opencode. Ob Bun einen bloßen Namen selbst auflöst und die
   Variable dabei achtet, misst der VM-Block (Fall: `rg.exe` und `where.exe` als Marken-Programme im Arbeitsordner, eine Runde
   mit `grep`; keine Marke. Gegenprobe ohne die Variable); bis dahin ist die Wirkung hergeleitet.
10. **Was pi in `konfig` liest (gelesen im Programm 1.7.0).** pi sucht `rg.exe` und `fd.exe` zuerst in `<Agentenordner>\bin`,
   und `bin` steht vorn im `PATH` seiner Shell; es liest `shellPath` aus `settings.json`, Zugänge aus `auth.json` (ein Wert
   `!<befehl>` führt beim Start einen Befehl aus, ein Anbieter kann einen Endpunkt nennen), Vertrauen aus `trust.json`, dazu
   die Ordner `extensions`, `git`, `npm`, `prompts`, `sessions`, `skills` und `themes`. Unter Windows ist der Agentenordner
   `konfig`; das Programm legt jeden dieser Namen vorab nur lesbar an, die drei Dateien mit `{}` (pi schreibt `{}` selbst in
   eine fehlende `auth.json`). Ebenso die übrigen Namen, die pi dort liest (Befund des Gegenlesens vom 10.12.2026; gelesen im
   Programm 1.7.0): `mcp-auth.json` (OAuth der MCP-Server), `models-store.json` (Kataloge der Anbieter) und `keybindings.json`
   mit `{}`, die Kontextdateien `AGENTS.override.md`, `AGENTS.md` und `CLAUDE.md` (die erste, die eine Datei ist, zählt; die
   Schreibweise in Großbuchstaben ist unter Windows derselbe Eintrag) sowie `SYSTEM.md` und `APPEND_SYSTEM.md` leer. Eine leere
   Datei ändert nichts: pi behält seinen eigenen Prompt und hängt nichts an. Ohne diese Platzhalter könnte der Container unter
   einem dieser Namen einen Ordner, eine Junction oder einen Ordner-Verweis anlegen, denn `konfig` erlaubt ihm Ordner; ob pi
   einem Ordner-Verweis auf eine Datei folgte, ist nicht gemessen. Mit ihnen belegt jeder Name schon eine Datei (VM-Fall
   `vm_k3_angriffe_auf_konfig`, Schritte `ordner:<name>` und `verweis:<name>`: keiner gelingt, jeder Platzhalter ist danach eine
   Datei mit seinem Inhalt). Nicht als Platzhalter angelegt sind `mcp.log` und `pi-debug.log`, die pi schreibt und nicht liest.
   Die Rechte eines Besitzers reichen nicht in den Container (hergeleitet: die Prüfung für einen AppContainer gibt kein
   `WRITE_DAC` aus dem Besitz): Eine Änderung der Liste an `konfig` und an einem eigenen Ordner des Agenten in `konfig` misst
   derselbe VM-Fall (Schritte `liste_konfig` und `liste_eigen` mit `icacls /grant`; erwartet: verweigert). Der Container legt in `konfig` keine Datei an und ändert keinen Platzhalter (gemessen: zwölf
   Angriffe auf `konfig` verweigert, darunter `auth.json` mit `!befehl` und fremdem Endpunkt, ein
   Programm in `bin`, eine Erweiterung, `AGENTS.md` und `APPEND_SYSTEM.md`; Gegenprobe mit offenem `konfig`: der Befehl aus
   `auth.json` lief beim Start). Ein eigener Ordner des Agenten in `konfig` entsteht (Folge von `FILE_ADD_SUBDIRECTORY`), trägt
   aber keinen Namen, den pi liest. Weil die Sitzung `--no-session` hat, schreibt pi nichts nach `sessions`; ohne die Option
   endet pi am nur lesbaren `sessions` (gemessen). Bei Fassung 2 nennt `PI_CODING_AGENT_SESSION_DIR` einen Ordner außerhalb von
   `konfig` (Nachtrag 15.12.2026); pi nimmt diese Variable vor der Einstellung (gelesen im Programm 1.7.0). Fall `the_bin_folder_of_pi_lies_in_its_read_only_konfig`.
11. **rg aus dem Produkt (Entscheid des Orchestrators, 10.12.2026).** opencode sucht für `grep` und `glob` `rg.exe` im `PATH`,
   sonst in `<Cache>\bin\rg.exe`; ohne `XDG_CACHE_HOME` liegt der Cache in `<AC-Ordner>\.cache\opencode`, den der Agent
   schreibt (gelesen im Programm 2.3.2 für Windows, nicht gemessen; mit 1.19.5 zu messen). pi sucht `rg` nach seinem `bin` im `PATH` (Punkt 10). Das
   Paket liefert `rg.exe` allein in `<Produktordner>\lib\rg`. Erste Schicht: Dieser Ordner steht im `PATH` jedes Harness unter
   Windows an erster Stelle (`ablauf_win::uebergabe::rg_ordner`, aus dem Pfad des eigenen Programms wie im Absatz „Suchprogramm rg
   unter Windows“; Fall `the_path_of_the_container_begins_with_the_rg_of_the_product`).
   Zweite Schicht für opencode: Auch opencode bekommt einen Sitzungsordner mit `konfig`, den der Container nur liest, und darin den
   leeren Ordner `cache`, ebenso nur lesbar; `XDG_CACHE_HOME` nennt ihn (`harness::OPENCODE_KONFIGSCHUTZ`, Feld `leere_ordner`;
   Fälle `the_cache_of_opencode_is_the_empty_read_only_folder_in_konfig` und
   `opencode_gets_an_empty_read_only_cache_in_its_konfig`). Ob opencode mit dem nur lesbaren Cache startet und welches `rg` gewinnt,
   misst der VM-Block (Fall `v7-rg`); startet opencode damit nicht, bleibt die erste Schicht allein, und der Start prüft dann vor
   jedem Start, dass `<AC-Ordner>\.cache\opencode\bin` leer ist. Bis zur Messung ist die Wirkung hergeleitet.
   **Nachtrag 13.12.2026 (Entscheid des Orchestrators, nach Messung).** Gemessen in der VM am 13.12.2026 mit opencode für Windows
   (sha256 `5d52d86e…`), gestartet von „Lauf starten“ über den Starter im Container: Mit dem ganz nur lesbaren `cache` endet
   opencode sofort mit Exit 1 und `Error: EPERM: operation not permitted, mkdir '<sitzungen>\<sitzung>\konfig\cache\opencode'`.
   Der Fall `v7-rg` lief nie. Neue Form der zweiten Schicht: `cache` bleibt nur lesbar, darin ist `cache\opencode` ein Ordner, in
   dem der Container schreibt (`harness::OPENCODE_KONFIGSCHUTZ`, Feld `schreib_ordner`; `winsys::eigen_anlegen_mit_schreiber`:
   Besitzer der eigene Nutzer, geschützte Liste, Vollzugriff des eigenen Nutzers vererbt, für den Container auf dem Ordner selbst
   lesen, durchqueren, Datei und Ordner anlegen, vererbt an Dateien und Ordner „Ändern“ ohne `FILE_DELETE_CHILD`, `WRITE_DAC` und
   `WRITE_OWNER`), und darin `cache\opencode\bin` ein leerer, für den Container nur lesbarer Platzhalterordner mit eigener Liste
   (Feld `platzhalter_ordner`). Der Container kann `bin` weder beschreiben noch löschen oder umbenennen: Er hat weder `DELETE` auf
   `bin` noch `FILE_DELETE_CHILD` auf `cache\opencode` (hergeleitet aus den Rechten, in der VM noch nicht gemessen). Reihenfolge:
   `cache`, `cache\opencode`, dann die Platzhalterordner; das Räumen geht rückwärts, was der Container in `cache\opencode` anlegt,
   räumt das Entfernen des Sitzungsordners. Zusätzlich prüft der Start vor jedem Start von opencode, nach der Prüfung der Heimat,
   dass `<AC-Ordner>\.cache\opencode\bin` fehlt oder ein leerer Ordner ohne Umleitung ist (`ablauf_win::sitzung::opencode_cache_pruefen`);
   sonst endet er mit 69 `lauf.einschluss_fehlt` und `schritt=8.opencode_cache`, vor dem Starter (fail closed). Fälle:
   `the_cache_of_opencode_is_writable_with_an_empty_read_only_bin`,
   `a_full_bin_of_the_cache_of_opencode_in_the_container_ends_an_opencode_start`, `form_mit_schreiber` (winsys) und
   `mit_schreiber_anlegen` (winsys, nur Windows). Ob opencode damit startet und ob ein Schreibversuch in `bin` scheitert, misst die
   nächste Messung in der VM. Trägt opencode es nicht, fällt der Bau auf die erste Schicht allein mit dieser Prüfung
   zurück. alt: „Zweite Schicht für opencode: … den leeren Ordner `cache`, ebenso nur lesbar“ ohne Schreibordner.
   **Messung mit 1.19.5 (13.12.2026).** Gemessen in der VM mit opencode für Windows 1.19.5 (Programm mit der Summe aus dem
   Abschnitt opencode), gestartet von „Lauf starten“ über den Starter im Container, mit dem Lieferbau dieses Stands:
   - opencode startet mit dieser Form und läuft im Container, ohne `EPERM` und ohne Fehler zur Option `--model`.
   - Rechte, zurückgelesen: `cache` und `cache\opencode\bin` haben eine geschützte Liste, der Container hat dort nur Lesen; `bin`
     ist leer. `cache\opencode` hat eine geschützte Liste mit `0x1200af` für den Container auf dem Ordner und `0x1301bf` vererbt
     (`OICIIO`); darin liegt nur `bin`.
   - Gegenprobe der Prüfung: Mit einer Datei in `<AC-Ordner>\.cache\opencode\bin` endet der Start mit 69 `lauf.einschluss_fehlt`
     und `schritt=8.opencode_cache`; es entsteht kein Sitzungsordner.
   Nicht gemessen: ein Schreibversuch des Containers in `bin`; das Ergebnis dazu bleibt aus den Rechten hergeleitet.

Räumen (Fassung nach dem Gegenlesen, Entscheid des Orchestrators, 10.12.2026): Das Programm räumt nach jedem Fehler ab dem
Sitzungsordner (vor dem Starter lief kein Prozess des Containers), nach einem Starter, der nicht entstand, und nach dem Ende des
Starters nur, wenn kein Prozess des Jobs mehr leben kann: wenn der Starter mit einem anderen Code als 125 endete
(`ablauf_win::uebergabe::STARTER_EINSCHLUSS`). Diesen Code gibt der Starter, wenn der Plattformdienst nicht `leer` bestätigt
(Vertrag `dienst`, Abschnitt 21a Punkt 9); `leer` setzt der Dienst erst, wenn `ActiveProcesses` des Jobs 0 ist (Vertrag
`windows-einschluss`, Nachtrag 30.11.2026). Der Job erlaubt kein Ausbrechen: seine Grenzen sind `KILL_ON_JOB_CLOSE` ohne
`BREAKAWAY_OK` und ohne `SILENT_BREAKAWAY_OK` (`plattform::kern::JOB_GRENZEN`). Nach 125, bei einem Starter ohne Code und bei
fehlender Marke räumt das Programm nicht; eine Zeile auf stderr nennt den Sitzungsordner, der liegen bleibt
(`lauf: session folder stays: <pfad>`), der Code bleibt der des Starts. Die Einträge eines Starts entfernt das Programm
rückwärts, dann den Sitzungsordner mit dem, was darunter bleibt (`ablauf_win::sitzung::raeumen`); bei `opencode` sind es die
vier Einträge unter `konfig\opencode`, `cache`, `konfig` und der Sitzungsordner. Fälle
`the_files_of_pi_stay_while_a_process_of_the_job_may_live` (Gegenprobe: die Codes 0, 1, 124 und 126 räumen),
`the_job_counts_as_empty_only_without_a_starter_or_after_a_code_other_than_125`; VM-Fall `vm_k3_kind_haelt_den_job` (ein Kind
des Agenten, das ihn überlebt, lässt den Starter mit 125 enden; Gegenprobe ohne Kind: 0).

Beim Räumen entfernt das Programm die Einträge dieses Starts rückwärts (pi: die Platzhalterordner, die Platzhalter,
`tsconfig.json`, `bunfig.toml`, `mcp.json`, `models.json`, `konfig`, Sitzungsordner; opencode: `cache`, `konfig`,
Sitzungsordner), je einzeln, nie rekursiv und nie durch einen Reparse-Punkt. Danach löscht es den Sitzungsordner mit allem, was
darunter noch steht (`winsys::besessen_loeschen`): nur über Griffe; der Sitzungsordner muss der Person gehören, eine geschützte
Liste ohne geerbte Einträge haben und der Person „Vollzugriff“ geben, er darf nicht umgelenkt sein. Andere erlaubende Einträge
dürfen stehen, denn die zweiten Freigaben geben dem Sitzungsordner den Eintrag der Fähigkeit und `konfig` die des Containers;
`winsys::eigen_loeschen` lehnte beide ab (hergeleitet; alt: „`winsys::eigen_loeschen`: nur über Griffe, nur ein eigener, nicht
umgelenkter Ordner“). Jeder Eintrag darunter wird relativ zum Griff seines gehaltenen Elternordners geöffnet (`NtOpenFile` mit
`RootDirectory` und `FILE_OPEN_REPARSE_POINT`), nie über einen Pfad, und über seinen Griff gelöscht (`FileDispositionInfoEx`).
Ein Verweis geht als er selbst, sein Ziel betritt das Löschen nie; ein Ordner, den der Container nach dem Lesen der Namen zur
Junction macht, wird nicht verfolgt, denn der Griff nennt weiter den geöffneten Ordner (winsys-VM-Fall
`vm_leeren_folgt_keiner_junction_im_wettlauf` gegen einen Attrappen-Ordner mit Markerdatei; Gegenprobe mit dem Öffnen über den
Pfad: die Markerdatei ist weg). So gehen auch die Ordner und Verweise, die der Container in `konfig` anlegte. Scheitert das
Löschen des Sitzungsordners (etwa weil der Container einem eigenen Ordner eine Liste ohne die Person gab), nennt eine Zeile auf
stderr den Ordner; der Code ändert sich nicht (Fall `a_failed_removal_of_the_session_folder_is_reported`; alt: „Alles
bestmöglich; ein Fehler beim Löschen ändert den Code nicht.“). Das ist das Gegenstück zum Wächter unter Unix. Ein
Sitzungsordner, der schon bestand, bleibt unberührt.

Grenze: Ein Sitzungsordner, der nach 125, ohne Code des Starters, nach fehlender Marke oder nach einem gescheiterten Löschen
liegen bleibt, kostet Platz außerhalb des Containers; eine neue Sitzung liest ihn nicht (sie legt ihren Sitzungsordner neu an).
Wer liegengebliebene Sitzungsordner später räumt, nimmt denselben Weg über den Griff (relativ, `FILE_OPEN_REPARSE_POINT`,
`FileDispositionInfoEx`); mit diesem Weg ist das Räumen auch dann sicher, wenn ein Verweis darin steht. Das Warten auf das Ende
des Jobs und das Löschen über den Griff sind zwei Schichten; keine ersetzt die andere. Hergeleitet, nicht gemessen: Endet der
Starter von außen (etwa durch Strg+C) mit einem anderen Code als 125, räumt das Programm, auch wenn der Job noch einen Prozess
hat; dann schützt allein das Löschen über den Griff.

Nachtrag 13.12.2026, Ende von `lauf` und Abgleich der Sitzungsordner (Entscheid des Orchestrators, 13.12.2026):

- **Befund (gemessen in der Windows-VM am 13.12.2026).** Ein Testskript startete `lauf` von Hand in einem eigenen Job
  mit `KILL_ON_JOB_CLOSE`, ohne den Dienst. Nach dem harten Ende von `lauf` (`Stop-Process -Force`) waren Such-Prozess und
  Modellweg nach 1 s beendet; Starter und opencode lebten nach 1 s und nach 5 s noch. Erst nach dem Ende des Starters war
  opencode nach 1 s beendet. Gelesen: Die Helfer liegen in je einem eigenen Job von `lauf` (`ablauf_win::hilfe`); Starter und Agent
  lagen nur im geerbten Job des Aufrufers. Im Produkt beendet der Dienst den Aufräum-Job der Sitzung, sobald der Starter der
  Form mit pid endet, und der endet mit `lauf` (Vertrag `dienst`, Abschnitt 21a Punkt 5; `jobs_nach_starterende`); das Testskript
  umging den Dienst. Den Sitzungsordner eines harten Endes räumte niemand, und ein zweiter Start derselben Sitzung endete mit 73,
  `lauf.sitzung_belegt`.
- **Messung mit Weg 1 und Weg 2 (Windows-VM, 13.12.2026, Stand vor dem Vorziehen des Abgleichs).** Nach dem harten Ende von
  `lauf` waren Starter, Helfer und opencode nach 1 s beendet, im Job des Testskripts wie beim Start von Hand ohne Job (kein
  124). Ein späterer Start mit anderem Namen räumte den Sitzungsordner des harten Endes; die Haltedatei ließ sich 17 s bis 32 s
  nach dem Ende ohne Freigabe öffnen, und der Restart Manager nannte keinen Halter. Ein zweiter Start desselben Namens endete
  weiter mit 73, und zwar in Schritt 5d.6, vor Schritt 8: Das Gespräch `gespraeche\<sitzung>` des beendeten Starts stand noch.
  Ein Start, den die Prüfung des Caches von opencode in Schritt 8 ablehnte, räumte nicht, weil der Abgleich damals erst nach
  den Prüfungen von Schritt 8 lief.
- **Soll.** Endet `lauf` auf irgendeinem Weg, auch hart, enden Starter und Agent spätestens 1 s danach, unabhängig davon, ob ein
  Dienst einen Job schließt. Der Sitzungsordner eines solchen Endes geht beim nächsten Start mit beliebigem Namen, auch wenn
  eine Prüfung von Schritt 8 diesen Start ablehnt. Das Gespräch des beendeten Starts bleibt.
- **Weg 1: der Starter im Job von `lauf`.** Schritt 8 startet den Starter wie die Helfer der Schritte 7a und 7b
  (`winsys::im_job_starten`): angehalten, in einem eigenen leeren Job mit `KILL_ON_JOB_CLOSE` ohne `BREAKAWAY_OK` und ohne
  `SILENT_BREAKAWAY_OK`, verschachtelt in den Job, den `lauf` erbt; erst wenn der Starter im Job liegt und die Grenzen
  zurückgelesen sind, läuft er weiter. Den Griff des Jobs hält nur `lauf` (nicht vererbbar). Den Agenten erzeugt der Starter als
  Kind ohne `CREATE_BREAKAWAY_FROM_JOB`, er liegt darum im selben Job; der Job des Laufs des Plattformdienstes wird bei
  `lauf_start` unter diesem Job verschachtelt. Endet `lauf`, schließt das System den Griff, und Starter und Agent enden. Nach
  dem Ende des Starters schließt `lauf` den Job sofort; was dann noch darin liegt, endet (`ablauf_win::uebergabe::StarterSystem`).
  Die Prüfung des Starters in der Form `geerbt` (Vertrag `dienst`, Abschnitt 21a Punkt 5, Nachtrag 30.11.2026, Punkt 4) findet
  diesen Job als innersten Job und besteht. Im Produkt bleibt der Aufräum-Job der Sitzung darüber; beide Schichten wirken.
- **Weg 2: Abgleich beim nächsten Start.** Gleich nach dem Sitzungsordner legt Schritt 8 bei `pi` und `opencode` die Haltedatei
  `lauf.halt` darin an (`winsys::eigen_anlegen`: neu, nur die Person, der Container hat keinen Eintrag) und hält sie offen. Der
  Griff liest und schreibt und teilt nur das Lesen, nie Schreiben oder Löschen. Ohne Haltedatei endet der Start mit 70,
  `lauf.intern`, und der Sitzungsordner geht wieder. `raeumen` schließt den Griff zuerst, dann geht die Datei mit dem Ordner. Jeder
  Start prüft als Erstes in Schritt 8, für jeden Harness, alle Einträge unter `sitzungen`
  (`ablauf_win::sitzung::verwaiste_raeumen`): vor jeder Prüfung dieses Schritts (Suchprogramm, Tor von `pi`, Fassung, Heim und
  Cache von opencode) und vor dem eigenen Sitzungsordner. So räumt auch ein Start, den eine dieser Prüfungen ablehnt. Es zählen nur Namen in der Form einer Sitzung (`^[a-z0-9][a-z0-9._-]{0,63}$`); der
  Ordner des Ausgangs (`<sitzung>+ausgang`) zählt nie. Lässt sich die Haltedatei ohne jede Freigabe zum Lesen öffnen, ohne einem
  Reparse-Punkt zu folgen, und ist sie eine reguläre Datei, ist der Start dieses Ordners beendet: Der Ordner geht mit allem
  darunter über `raeumen` (`winsys::besessen_loeschen`). Scheitert das Öffnen mit `ERROR_SHARING_VIOLATION`, läuft der Start noch,
  und der Ordner bleibt ohne Zeile. Jeder andere Ausgang (keine Haltedatei, ein Reparse-Punkt, ein anderer Fehler) lässt den
  Ordner liegen, und eine Zeile `lauf: session folder stays: <pfad>` geht auf stderr (fail closed). Sicher ist das Räumen, weil
  mit dem Griff der Haltedatei auch der Job von `lauf` geschlossen ist: Kein Prozess des Laufs lebt dann noch (Weg 1).
  Das Gespräch `gespraeche\<sitzung>` eines beendeten Starts räumt der Abgleich nie; liegt sein `zustand` noch im Sitzungsordner,
  holt er ihn vorher zurück (Nachtrag 15.12.2026, Absatz „Fortsetzen unter Windows“, Punkt 6); es bleibt, damit es fortgesetzt werden kann.
  Ein Sitzungsname gilt darum einmal: Ein zweiter Start desselben Namens endet weiter in Schritt 5d.6 mit 73,
  `lauf.sitzung_belegt`, und legt nichts an.
- **Grenzen.** Ein Sitzungsordner aus der Zeit vor diesem Nachtrag hat keine Haltedatei; er bleibt mit einer Zeile bei jedem
  Start, und ein Start derselben Sitzung endet weiter mit 73. Endet `lauf` hart zwischen dem Anlegen des Sitzungsordners und
  dem der Haltedatei, bleibt der Ordner ebenso. Ein gleichzeitiger Start in genau diesem Fenster bekommt beim Abgleich eine
  überflüssige Zeile für den fremden Ordner, räumt ihn aber nicht. Ein anderes Programm, das die Haltedatei kurz offen hält
  (etwa ein Virenscanner), verschiebt das Räumen auf einen späteren Start. Den Ausgangsordner einer Cloud-Route räumt weiter
  `modellweg::verwaiste_raeumen`. Folge von Weg 1: Die Prüfung aus Punkt 4 des Nachtrags 30.11.2026 im Vertrag `dienst` fängt einen
  von Hand gestarteten `lauf` ohne Job nicht mehr ab (vorher 124, `wb-dienst: Starter: kein Job`); der Agent endet dann trotzdem mit
  `lauf`. Gemessen sind Weg 1 und Weg 2 mit dem Testskript (Punkt „Messung“ oben). Nicht gemessen: das Räumen durch einen in
  Schritt 8 abgelehnten Start, und die VM-Fälle `vm_starter_endet_mit_lauf` und
  `vm_verwaiste_sitzung_geht_beim_naechsten_start` (`crates/lauf/src/sys/windows/tests_vm.rs`) liefen noch nicht.
- **Fälle.** `the_session_folder_gets_its_hold_file_first`,
  `a_session_folder_of_a_hard_end_goes_at_the_next_start` (Gegenproben: gehalten 73 ohne Räumen, unklar 73 mit Zeilen; die
  Attrappe hat kein Gespräch), `a_start_refused_in_step_8_still_clears_the_folders_of_ended_starts` (Cache von opencode voll,
  Suchprogramm von `pi` fehlt), `the_match_takes_only_folders_of_sessions`, `the_form_of_a_session_name`,
  `raeumen_closes_the_hold_of_the_session_folder` (`crates/lauf/src/ablauf_win/tests.rs`).
- alt (Absatz „Grenze“ oben): „Wer liegengebliebene Sitzungsordner später räumt, nimmt denselben Weg über den Griff …“ Seit
  diesem Nachtrag räumt sie der Abgleich beim nächsten Start auf diesem Weg; nach 125, ohne Code und ohne Marke bleibt der Ordner
  bis zum nächsten Start liegen, denn mit dem Ende von `lauf` ist auch seine Haltedatei frei.

Abweichung von Unix (Entscheid des Orchestrators, 10.12.2026, K3; alt: K1, „Der Agentenordner ist ganz nur lesbar“): Unter Unix
ist `.pi/agent` schreibbar bis auf die zwei Dateien. Unter Windows endete pi mit ganz nur lesbarem `konfig` (gemessen: `EPERM`
beim Öffnen von `auth.json` und beim Anlegen von `trust.json.lock`). Darum darf der Container in `konfig` Ordner anlegen und
wieder entfernen, sonst nichts. Gemessen in der VM (10.12.2026, drei Formen): mit „Lesen, Durchqueren, Ordner anlegen“ auf `konfig`
und „Ändern“ nur vererbt an Unterordner läuft pi, die Sperrordner verschwinden wieder, `konfig` bleibt sonst unverändert; ohne
das vererbte „Ändern“ endet pi (`EPERM` bei `rmdir` von `auth.json.lock`); mit „Ändern“ auf allem legt pi `models-store.json`
an. Gewählt ist die erste Form.

Fälle mit Attrappe in `crates/lauf/src/ablauf_win/tests.rs`:
`pi_gets_its_files_read_only_outside_the_container_and_the_options_of_the_gate`,
`pi_without_its_gate_ends_as_harness_missing_before_any_file`, `pi_without_a_good_recall_shell_runs_without_it`,
`pi_refuses_a_session_folder_that_stands_or_is_redirected`, `a_fault_after_the_session_folder_removes_what_the_start_made`,
`the_files_of_pi_go_also_when_the_starter_does_not_come_into_being`, `the_files_of_pi_stay_while_a_process_of_the_job_may_live`,
`a_failed_removal_of_the_session_folder_is_reported`, `opencode_makes_no_files_of_pi_and_checks_no_gate`; in
`crates/lauf/src/ablauf_win/uebergabe/tests.rs` die Form von argv, Pfaden und MCP-Datei und
`bun_under_pi_reads_its_configuration_only_from_konfig`; in `crates/winsys/src/leser.rs` `form_mit_unterordnern`. Fälle auf
Funktionsebene in der VM: `mit_unterordnern_anlegen` in `crates/winsys/src/sys/windows.rs`,
`vm_pi_*` in `crates/lauf/src/sys/windows/tests_vm.rs`. Dass der Container die Dateien nicht ändern kann, misst der VM-Block mit
echtem pi (Fall und Gegenprobe); bis dahin ist es aus der Zugriffsprüfung hergeleitet.

Scheitert ein Schritt nach Schritt 7, beendet das Programm den Such-Prozess (und ab Schritt 7a den Modellweg; eine schon
geschriebene Zielliste bleibt liegen) mit
SIGTERM und löscht danach die Dateien `ca.key`, `ca.crt`, `ca-bundle.pem`, `suche.pid` und `modellweg.pid` neben der Startdatei, den Socket-Ordner und den Sitzungsordner `sitzungen/<sitzung>` (nur wenn dieser Lauf ihn angelegt hat; ein Sitzungsordner, der schon bestand, ist `lauf.sitzung_belegt` und bleibt unberührt), alles bestmöglich: ein Fehler beim Löschen ändert den Code nicht. Dann endet es. Der Modellweg wird wie der Such-Prozess an den Harness gebunden
(Abschnitt „Lebensdauer“). Nach dem Start des Starters
gibt es keinen eigenen Exitcode mehr: Der Exit des Aufrufs ist der Code des Starters (nach dessen exec auf bwrap der des
Harness), und endet der Starter durch ein Signal, endet das Programm durch dasselbe Signal (Abschnitt „Elternprozess des
Starters“, Punkt 5). Die Exitcodes 64 bis 78 gelten bis zum Start des Starters; 69 `lauf.harness_fehlt` kommt aus Quelle 1 von `lauf` selbst vor dem
Trampolin, aus Quelle 2 danach vom Trampolin, wenn dessen exec in den Starter scheitert.

Die Exitcodes folgen `sysexits.h`: 64 `EX_USAGE`, 65 `EX_DATAERR`, 66 `EX_NOINPUT`, 69 `EX_UNAVAILABLE`, 70
`EX_SOFTWARE`, 73 `EX_CANTCREAT` (die Zähldateien oder die Zielliste lassen sich nicht anlegen, oder eine Datei oder ein Ordner der Sitzung besteht schon), 77 `EX_NOPERM` (die Ordnermarke
verbietet den Start), 78 `EX_CONFIG` (auch die eigene Konfiguration fehlt oder ist kaputt).

| Code | Grund (fest, ASCII) |
|---|---|
| `lauf.tls_umgebung` | `TLS-Umgebung gesetzt` |
| `lauf.aufruf` | `genau ein Pfad erwartet` |
| `lauf.datei_unlesbar` | `Startdatei nicht lesbar` |
| `lauf.datei_modus` | `Startdatei nicht eigen, nicht 0600 oder keine Datei` |
| `lauf.konfig_fehlt` | `Konfigurationsdatei fehlt` |
| `lauf.konfig_kaputt` | `Konfigurationsdatei nicht lesbar oder ungueltig` |
| `lauf.ort_fremd` | `Ort der Konfiguration unbekannt oder nicht auf dem Laufwerk von Windows` |
| `lauf.einst_unlesbar` | `Einstellungsdatei nicht lesbar` |
| `lauf.ziel_fehlt` | `Route ohne Ziel` |
| `lauf.vorgabe_unsicher` | `Vorgabe der Firma nicht sicher abgelegt (Besitzer oder Rechte stimmen nicht)` (Entscheid des Orchestrators, 04.12.2026: ein Text für alle Systeme, ohne „root“; die Bedingungen nennt Vertrag 2). alt: `Vorgabe der Firma nicht root-eigen, beschreibbar oder ein Verweis` |
| `lauf.modellwahl_nicht_geprueft` | `Modellliste nicht geprueft` |
| `lauf.modell_nicht_waehlbar` | `Modell nicht waehlbar` |
| `lauf.effort_nicht_waehlbar` | `Effort fuer dieses Modell nicht waehlbar` |
| `lauf.modell_auto` | `Modell mit auto im Namen gesperrt` |
| `lauf.ordner_fehlt` | `Arbeitsordner fehlt oder ist kein Ordner` |
| `lauf.marker_ordner` | `Zaehlordner fehlt, ist fremd, nicht 0700 oder ein Verweis` |
| `lauf.ordner_marke_kaputt` | `Ordnermarke unlesbar oder beschaedigt` |
| `lauf.ordner_marke_kennung` | `Ordnermarke mit ungueltiger oder doppelter Kennung` |
| `lauf.ordner_anderer_kunde` | `Ordner gehoert einem anderen Kunden` |
| `lauf.ordner_hoeher_markiert` | `Ordner hoeher markiert als die Route` |
| `lauf.startordner_belegt` | `Startordner enthaelt Dateien einer fruehen Sitzung` |
| `lauf.sitzung_belegt` | `Sitzung wurde schon gestartet` |
| `lauf.fortsetzung_unmoeglich` | `Gespraech nicht fortsetzbar` |
| `lauf.fortsetzung_fehlt` | `Gespraech der Vorgaengersitzung fehlt` |
| `lauf.fortsetzung_kaputt` | `Gespraech der Vorgaengersitzung unbrauchbar` |
| `lauf.fortsetzung_fremd` | `Gespraech gehoert zu anderem Harness, Ordner, Route oder Kunde` |
| `lauf.einschluss_fehlt` | `Einschluss nicht verfuegbar` |
| `lauf.programmordner_gesperrt` | `Programmordner fuer den Einschluss nicht freigegeben` (nur unter Windows, Schritt 6d; Fortschreibung 11.12.2026) |
| `lauf.eltern_ohne_eintrag` | `Elternordner einer Projektwurzel ohne Eintrag` (nur unter Windows, Schritt 6d; zweite Zeile `lauf.eltern_hinweis: Admin: wb laufordner anlegen erneut`; Entscheid des Orchestrators, 15.12.2026, vorher `lauf.einschluss_fehlt` mit `os=5`) |
| `lauf.suche_fehlt` | `Suche nicht startbar` |
| `lauf.suche_nicht_bereit` | `Suche nicht bereit` |
| `lauf.zielliste` | `Zielliste nicht schreibbar` |
| `lauf.modellweg_fehlt` | `Modellweg nicht startbar` |
| `lauf.modellweg_nicht_bereit` | `Modellweg nicht bereit` |
| `lauf.halter_fehlt` | `Halter nicht erreichbar` |
| `lauf.firmenweg_vorgabe` | `Vorgabe des Firmenwegs nicht zulaessig` (Exit 78, Schritt 7a vor dem Modellweg, nur an einem Firmenweg mit Telemetrie-Ziel oder mit einer Adresse als Ziel des Gateways; zweite Zeile `lauf.firmenweg: <fw-Zeile>`; Vertrag 8, Teil E, E4 Stufen 2a und 2b; Nachtrag 18.12.2026) |
| `lauf.ca_nicht_zugelassen` | `Lokale CA nicht zugelassen` (Exit 78, Schritt 7a vor dem Modellweg, nur an einem Firmenweg the test account; zweite Zeile `lauf.firmenweg: <fw-Zeile>`; Vertrag 8, Teil E, `rust/spec/modellweg/firmenwege.md`, E3 Punkt 4; Entscheid des Orchestrators, 18.12.2026) |
| `lauf.paket_form` | `Paket des Harness unbekannt oder nicht lesbar` |
| `lauf.paket_cache` | `Paketordner des Harness unbrauchbar` |
| `lauf.paket_entpacken` | `Paket des Harness nicht entpackt` |
| `lauf.harness_fehlt` | `Harness nicht startbar` |
| `lauf.git_umgebung` | `Git-Variable in der Umgebung gesetzt` (Schritt 6g; Abschnitt „Eigener Git-Ordner des Agenten“, Punkt 6) |
| `lauf.git_nicht_nackt` | `Git-Ordner nicht nackt`, dazu die zweite Zeile `lauf.git_einrichtung` (Schritt 6g; Abschnitt „Eigener Git-Ordner des Agenten“, „Stand des Baus“; entfallen mit dem Klon am 15.12.2026, kein Start endet mehr damit. alt: „nur im Übergang“) |
| `lauf.hookpfad_fehlt` | `Hookpfad der Sitzung nicht einrichtbar`, bei einem Include und bei einer Ablehnung des Tors dazu `lauf.git_hookpfad grund=<y>` (Schritt 6g; Abschnitt „Eigener Git-Ordner des Agenten“, Punkt 6). alt: ohne Grund |
| `lauf.git_zweig_fremd` | `Zweig im Worktree des Menschen ausgecheckt`, dazu die Zeilen `lauf.git_zweig` und `lauf.git_worktree` (Schritt 6g; Abschnitt „Eigener Git-Ordner des Agenten“, „Stand des Baus“; entfallen mit dem Klon am 15.12.2026, kein Start endet mehr damit. alt: „nur im Übergang“) |
| `lauf.mensch_hookpfad_fehlt` | `Repo der Person ohne Hookpfad`, dazu `lauf.git_hookpfad grund=<y>` und `lauf.git_einrichtung` oder `lauf.git_hinweis` (Schritt 6g; Abschnitt „Eigener Git-Ordner des Agenten“, Punkt 6). alt: „`Worktree des Menschen ohne Hookpfad`, dazu die Zeilen `lauf.git_worktree` und `lauf.git_einrichtung`“ |
| `lauf.git_zustimmung_fehlt` | `Zustimmung zu refs/agenten fehlt`, dazu `lauf.git_zustimmung grund=<y>` und `lauf.git_einrichtung` (Schritt 6g; Abschnitt „Eigener Git-Ordner des Agenten“, Punkt 6) |
| `lauf.git_aufbau` | `Repo des Agenten nicht einrichtbar`, dazu `lauf.git_aufbau grund=<y>` mit `config_datei`, `config_rechte`, `geteilt`, `objekte`, `alternates`, `grundzweig`, `angaben`, `ort`, `eintrag`, `belegt`, `teilweise`, `anker`, `klon` oder `bewegt`, unter Windows auch `git_programm` und `leere_konfig` (K4-S9, Entscheid des Orchestrators, 16.12.2026). alt: „nicht gebaut: `name`, `ort`, `teilweise`, `anker`, `klon` und `bewegt`“; eine falsche Form von `<name>` ist `start.git_form` (Schritt 6g; Abschnitt „Eigener Git-Ordner des Agenten“, Punkte 1, 2 und 6) |
| `lauf.git_untermodul` | `Repo mit Untermodulen`, dazu `lauf.git_untermodul grund=<y>` und `lauf.git_hinweis` (Schritt 6g; Abschnitt „Eigener Git-Ordner des Agenten“, Punkt 6) |
| `lauf.git_zeilenende` | `Einstellung zum Zeilenende unbekannt`, dazu `lauf.git_zeilenende grund=<y>` (Schritt 6g; Abschnitt „Eigener Git-Ordner des Agenten“, Punkt 6) |
| `lauf.ausfuhrtor_windows` | `Ausfuhrtor unter Windows noch nicht gebaut` (nur unter Windows, 69, gleich nach dem Lesen der eigenen Konfiguration in Schritt 3, vor Schritt 4 und vor jedem Prozess, Profil, Recht und Ordner; ein Eintrag `ausfuhrtor` in `lauf.json` in jeder Form, die der Leser annimmt; keine zweite Zeile; Abschnitt „Eigener Git-Ordner des Agenten“; Vertrag windows-einschluss, Nachtrag 15.12.2026 „Eigener Git-Ordner des Agenten“, „Stand des Baus“. Unter Linux gibt es diesen Code nicht. Ihn hebt erst Weg G unter Windows mit grüner VM auf) |
| `lauf.harness_form_ungemessen` | `Paketform des Harness nicht gemessen`, dazu `lauf.harness_form: <wort>`; für Schritt 6g das Wort `git-ort` (Abschnitt „Werkzeug-Zelle“; Entscheid des Orchestrators, 15.12.2026: kein eigener Code für Schritt 6g). alt: „`lauf.git_harness_ort` | `Harness liegt im Ort des Repos`, dazu `lauf.git_pfad` (nicht gebaut; Schritt 6g; Abschnitt „Eigener Git-Ordner des Agenten“, Punkt 6)“ |
| `lauf.git_anker_fehlt` | `Anker des Agenten fehlt oder ist bewegt` (Schritt 6g; Abschnitt „Eigener Git-Ordner des Agenten“, Punkt 6) |
| `lauf.git_name_belegt` | `Name des Agenten im Repo der Person schon vergeben` (Schritt 6g, nur beim ersten Start, 69, keine zweite Zeile; Abschnitt „Eigener Git-Ordner des Agenten“, Punkt 1 „Name“ und Punkt 6 Zeile 15a) |
| `lauf.git_agent_kaputt` | `Repo des Agenten unvollstaendig` (Schritt 6g; Abschnitt „Eigener Git-Ordner des Agenten“, Punkt 6) |
| `lauf.git_inneres_repo` | `Inneres Repo im Ordner des Agenten`, dazu `lauf.git_pfad`; nach dem Ende eine Warnung, beim Start 69 (Schritt 6g; Abschnitt „Eigener Git-Ordner des Agenten“, Punkt 14) |
| `lauf.git_buendel` | `Arbeit des Agenten nicht geholt`, dazu `lauf.git_buendel grund=<y>` und `lauf.git_pfad`; Meldung nach dem Ende oder beim Nachholen vor dem Harness, kein Startfehler; als Antwort von `holen --buendel` Exit 69 (Schritt 6g; Abschnitt „Eigener Git-Ordner des Agenten“, Punkt 12) |
| `lauf.protokoll` | `Protokollzeile nicht schreibbar` |
| `lauf.meldung_fehlt` | `Meldung an den Dienst nicht moeglich` |
| `lauf.intern` | `interner Fehler` |

### Sperre `auto` (Entscheid des Orchestrators, 29.11.2026)

„Lauf starten“ ist die eine Stelle, die den argv jedes Harness baut. Darum sperrt es dort jedes Modell, dessen Name `auto` als
eigenes Glied führt. Glieder sind die Teile zwischen `.`, `-`, `_`, `:`, `/`, `@` und `+`, in jeder Schreibweise; die Regel
ist genau `modellwahl::fuehrt_auto` (Vertrag `modellwahl`, Abschnitt 4). `auto`, `Auto`, `gpt-5.6-luna-free-auto` und
`a.auto.b` sind gesperrt; `autopilot` und `gpt-auton` nicht.

- **Wo.** Direkt nach Schritt 4, vor Schritt 4a. Davor gibt es keine Datei, keine Ordnermarke und kein Kind; auch die Vorgabe der
  Firma wird erst danach gelesen. Geprüft wird das Modell des Starts, denn nur dieses kommt in den argv. Ein Modell aus der
  Arbeitskopie (Route), aus `vorgabe.json`, von der Seite oder vom Dienst ist nach Stufe 15 dasselbe Modell; ein anderes endet
  schon dort mit `start.modell_route`. Ein Modell mit `auto`-Glied in `vorgabe.json` macht die Vorgabe ungültig (Vertrag 2,
  Abschnitt „Vorgabe der Firma für die Netzziele“, `lauf.vorgabe_kaputt`), auch an einer Route, die der Nutzer gestrichen hat.
- **Für jeden Harness.** Die Sperre gilt nicht nur für `copilot`. Grund: Hinter einem solchen Namen ist eine Auswahl durch den
  Dienst nicht ausgeschlossen, und eine Regel für alle ist ohne Zustand prüfbar (fail closed). Ein Start ohne Modell (nur
  `copilot`, Abschnitt „copilot ohne Modell“) führt kein Glied und bleibt unverändert.
- **Code und Exit.** `lauf.modell_auto` mit Exit 69 (`EX_UNAVAILABLE`), wie die Codes von Schritt 4b. Grund: Das Modell ist nicht
  nutzbar, nicht die Startdatei kaputt (65) und nicht die Konfiguration (78); der Dienst und die Stelle geben 69 mit dem Code
  unverändert an den Orchestrator weiter (Abschnitt „Modell oder Effort beim Worker nicht wählbar“). Ein eigener Code statt
  `lauf.modell_nicht_waehlbar`: Die Sperre gilt auch ohne `--worker` und ohne Liste, und der Grund ist ein anderer.
- **Fälle.** `aufruf-copilot-auto`, `aufruf-copilot-auto-mit-werkzeugen`, `aufruf-copilot-glied-auto`,
  `aufruf-copilot-route-modell-auto` (Route der Arbeitskopie mit `Auto`), jeweils 69, kein Such-Prozess, kein Modellweg, keine
  Ordnermarke; Gegenproben `aufruf-copilot-autopilot` und `aufruf-copilot-autopilot-mit-werkzeugen` starten. Zur Vorgabe: `aufruf-vorgabe-modell-auto` (78,
  `lauf.vorgabe_kaputt`) und die Gegenprobe `aufruf-vorgabe-modell-autopilot`. Test im Bau:
  `ablauf::tests::step_4_locks_every_model_with_auto_as_a_part_before_any_child`. Die Form `anfrage-gueltig-copilot-auto` bleibt
  gültig: Die Startdatei selbst ist nach den Stufen von `pruefen` in Ordnung, gesperrt wird sie in „Lauf starten“.

### Lokale Route ohne Modell (Entscheid der Leitung, 30.11.2026)

Vertrag 2 erlaubt in Fassung 2 eine lokale Route mit `ziel` ohne `modell` (Vertrag 2, Abschnitt „Lokale Route ohne Modell“).
Das Modell kommt dann aus dem Start.

- **Schritt 4a** verlangt an einer lokalen Route nur `ziel`. Fehlt es (Einstellungen der Fassung 1), endet der Start wie bisher mit
  78, `lauf.ziel_fehlt`. alt: „Die Route hat `ziel` und `modell`“.
- **Aufruf.** Der Modellweg bekommt als `--modell` das Modell der Route; trägt die Route keines, das Modell des Starts. Harness-argv
  und Anbieter-Definition von `pi` und `opencode` nehmen schon immer das Modell des Starts; mit Modell an der Route ist es nach
  Stufe 15 dasselbe. Eine Route mit Modell bleibt also unverändert.
- **Start ohne Modell** auf einer lokalen Route ohne Modell endet in Schritt 4a vor jeder Datei und jedem Kind mit 65,
  `start.schluessel_fehlt` (`Pflichtfeld fehlt`); auch Schritt 7a gibt ohne Modell keinen Modellweg (fail closed). Kein neuer Code.
  Grund: Ein Start von `pi` oder `opencode` ohne Modell endet schon in Schritt 4 mit genau diesem Code (Fall
  `anfrage-f2-pi-ohne-modell-fehlt`). Nur `copilot` darf das Modell weglassen, und `copilot` passt nach Stufe 17 nie zu einer
  lokalen Route. Schritt 4a ist darum die zweite Linie und meldet denselben Code wie die erste.
- **Wählbar.** Mit `--worker` prüft Schritt 4b das Modell des Starts gegen die Messung des Ziels der Route (Vertrag `modellwahl`,
  `liste_fuer` misst `ziel`, nicht `modell`). Ohne `--worker` prüft „Lauf starten“ das Modell nicht: Der Modellweg lässt dann das
  Modell durch, das der Start nennt. Die Auswahl der Seite und die Prüfung beim Start des Menschen gehören dem Dienst (Vertrag
  `modellwahl`, Abschnitt 5); offen, bis der Dienst sie baut.
- **Fälle:** `aufruf-lokal-route-ohne-modell` (Modellweg, Harness und Anbieter-Definition mit dem Modell des Starts) und
  `aufruf-lokal-route-ohne-modell-start-ohne-modell` (65, `start.schluessel_fehlt`, kein Such-Prozess, kein Modellweg, keine
  Ordnermarke). Tests im Bau: `ablauf::tests` (Funktionen mit `route_without_a_model` im Namen).

### Firmenvorgabe für die Werte der Admins (Entscheid des Orchestrators, 04.12.2026)

Die Regel des Vergleichs steht in Vertrag 2, Abschnitt „Vergleich in Schritt 4b“. Dieser Abschnitt nennt nur, woher „Lauf starten“
die Firmenvorgabe nimmt, und die Fälle dazu.

- **Leser.** „Lauf starten“ liest die Firmenvorgabe mit dem Leser des Crates `vorgabe-leser`, demselben wie der Dienst. Unter Linux
  ist das `/etc/werkbank/vorgabe/firmenvorgabe.json` mit dem Hilfsnutzer als Eigner, unter Windows
  `%ProgramData%\agent-workbench\admin\firmenvorgabe.json`. `%ProgramData%` kommt dort nur von `winsys::programmdaten`.
- **Prüfbau.** Mit dem Feature `pruefbau` liegt `firmenvorgabe.json` neben dem Programm, wie `vorgabe.json`. Datei und Ordner
  gehören der eigenen Kennung; die Ordner darüber zählen nicht. Unter Windows gibt es noch keinen Prüfbau des Lesers.
- **Abbildung der Antwort des Lesers.**
  - Geladen: Der Stand trägt die Werte der Ebene `firma` aus dem Feld `werte`, dazu leere `admins` und `leseklassen`. Ein Wert
    außerhalb seiner Zeile des Katalogs macht den Stand ungültig.
  - `firmenvorgabe.ladefehler` (H4) und ein ungültiger Wert: Jeder Start endet mit 78, `lauf.vorgabe_unsicher`.
  - `firmenvorgabe.datei_unsicher` (H3): falsche Rechte, ein Verweis oder ein fremder Eigner. Der Start endet mit 78,
    `lauf.vorgabe_unsicher`, sobald die Datei des Nutzers einen Block `effort` mit Grenzen, eine nicht leere Liste ohne Rückfrage
    oder ein Ziel der Telemetrie trägt.
  - „fehlt“ (Entscheid des Orchestrators, 04.12.2026): Der Leser gibt mit `pruefen_oder_fehlt` ein eigenes Ergebnis, nur wenn
    genau die Datei fehlt und Ordner und Eltern H3 bestehen (`regelebenen` 15.12.3). Dann gibt es keine Werte der Firma wie
    „Ohne Firmenvorgabe“ in Vertrag 2: Eine Datei des Nutzers ohne diese drei Werte startet (Fall 21), mit einem von ihnen endet
    der Start mit 78, `lauf.vorgabe_admin_erweitert` (wie Fall 6; ohne Firmenvorgabe ist kein Effort wählbar). Jeder andere Fehler des Lesers bleibt
    `firmenvorgabe.datei_unsicher`. alt: „Der Leser meldet eine fehlende Datei ebenfalls als `firmenvorgabe.datei_unsicher`. Bis
    er beide trennt, gilt für eine fehlende Firmenvorgabe darum dieselbe, strengere Abbildung. Eine Datei des Nutzers ohne diese
    drei Werte startet in beiden Fällen.“
- **Klassen.** Der Stand nimmt die Klassen der Einstellungsdatei aus Schritt 3, wie der Dienst.
- **Fälle** (`faelle/aufruf-firma-*`). `lage.firmenvorgabe` nennt `art` (`datei`, `fehlt` oder `verweis`), `modus`, `werte` oder
  den ganzen `text` der Datei. Fehlt der Schlüssel, legt der Läufer eine Firmenvorgabe mit den Werten der Einstellungsdatei hin:
  die Grenzen des Blocks `effort` ohne ihre `vorgabe` und beide Optionen des Pilots an. So behalten die übrigen Fälle ihre Codes.
  - `aufruf-firma-fall-22-liste-schalter-an` und `aufruf-firma-fall-22-ein-effort-mehr`: Fall 22 von Vertrag 2 mit den Fällen 2
    und 9.
  - `aufruf-firma-da-efforts-gleich`: wie Fall 7.
  - `aufruf-firma-ungueltig-ladefehler` und `aufruf-firma-ungueltig-wert`: ungültige Firmenvorgabe.
  - `aufruf-firma-unsicher-modus-mit-effort`, `aufruf-firma-unsicher-verweis-mit-effort` und
    `aufruf-firma-unsicher-ohne-werte`: Fälle 19 und 20.
  - `aufruf-firma-fehlt-ohne-werte` (Fall 21) und `aufruf-firma-fehlt-mit-effort` (keine Werte der Firma, Block `effort`:
    erweitert). alt: „`aufruf-firma-fehlt-mit-effort` (die strengere Abbildung)“.
- Tests im Bau: `ziele::firma::tests`, `ablauf::tests::step_4b_compares_the_values_of_the_admins_with_the_state_read` und
  `ablauf_win::tests::step_4b_reads_the_company_default_in_admin_and_compares_the_values_of_the_admins`.

### Eigene Konfiguration (Schritt 3)

Das Programm liest seine eigene Konfiguration aus `/etc/werkbank/lauf.json` (der Prüfbau liest `lauf.json` neben dem Programm),
vor der Einstellungsdatei, weil deren Pfad darin steht. Das Paket schreibt die Datei beim Einrichten. Zwei feste Gründe,
beide Exit 78:

- `lauf.konfig_fehlt`: Die Datei gibt es nicht (auch nicht, weil ein Ordner davor fehlt).
- `lauf.konfig_kaputt`: Es gibt etwas an dem Pfad, aber es taugt nicht. Das gilt für jede Datei, die sich nicht öffnen oder
  lesen lässt, jede, die keine reguläre Datei ist, jede mit einem Eigentümer, der weder root noch die eigene Kennung ist, jede,
  die für Gruppe oder andere schreibbar ist, jede über 65536 Byte und jede, deren Inhalt die Form verletzt (kein JSON, ein
  unbekannter oder fehlender Schlüssel, ein falscher Typ, ein Pfad, der nicht absolut und normal ist, ein Harness außerhalb der
  Tabelle).

Beide Zeilen tragen weder Pfad noch Inhalt. Vorher endete jeder dieser Fälle als `lauf.intern` (70); `lauf.intern` bleibt für
unerwartete Fehler. Ein Fehler beim Einrichten des Pakets zeigt sich damit im Probelauf als einer der beiden Gründe.

**Leser ohne die schweren Abhängigkeiten** (Entscheid des Orchestrators, 15.12.2026): Die beiden Leser der Datei, `lauf::konfig::lesen_datei`
(Unix, mit der Prüfung der Datei) und `lauf::konfig_form::lesen_text_windows` (Windows-Form), liegen im Kern des Crates `lauf`, der auch ohne Feature baut.
Das Crate hat das Feature `voll` (Standard). Ohne `voll` bleiben nur `konfig_form`, `konfig`, `fehler`, `gate` und `ordner_form`
übrig. Dann hängt `lauf` nicht an `start`, `modellwahl`, `regelebenen`, `vorgabe-leser`, `exporttor`, `formate`,
`openssl`, `nix`, `signal-hook` und unter Windows nicht an `winsys`, `getrandom`; `einschluss` bleibt (`gate` nimmt Namen daraus),
es zieht weder `openssl` noch `native-tls`. `openssl` und `native-tls` kommen nicht in den Abhängigkeitsbaum. Es gibt keine zweite Fassung des Lesers: `werkbank-lauf` liest die Datei mit demselben Code. Die
Admin-Konsole (`wb vorgabe pruefen`) bindet `lauf` mit `default-features = false` und prüft `lauf.json` damit genau wie der Start;
`lauf.json` ist dort kein „Leser fehlt“ mehr. Der Test `rust/crates/lauf/tests/leser_ohne_voll.rs` ruft beide Leser ohne `voll`
auf, mit einer gültigen und einer ungültigen Datei.

**Schlüssel `gespraeche`** (Fassung 2, Projektentscheid, 27.11.2026): Pflicht, ein absoluter, normaler Pfad wie die übrigen Ordner
(`ordner_form`), der Ordner der Gespräche (Abschnitt „Ablage des Gesprächs“). Wert im Paket: `/var/lib/werkbank/<nutzer>/gespraeche`.
Eine `lauf.json` ohne den Schlüssel ist `lauf.konfig_kaputt`; das Paket muss ihn darum vor oder mit diesem Stand schreiben. Den
gleichen Pfad braucht der Kern-Dienst für das Räumen (Vorschlag: `lauf.gespraeche` in `kern.json`). Nur im Prüfbau gibt es dazu den
Schlüssel `ohne_fortsetzen` (Liste von Harness-Namen, die als Harness ohne Option zum Fortsetzen gelten); der ausgelieferte Bau lehnt ihn
als unbekannten Schlüssel ab.

**Schlüssel `bereit_frist_ms`** (nur Prüfbau, 09.12.2026): Ganzzahl in Millisekunden, die Wartezeit auf die Bereitzeile von
Such-Prozess und Modellweg (Schritte 7 und 7a) statt der festen 10 s. Erlaubt sind 10000 bis 120000 (`BEREIT_FRIST_MS` in
`rust/crates/lauf/src/konfig_form.rs`); 120 s ist der feste Deckel. Ein kleinerer oder größerer Wert, 0, eine Kommazahl oder ein
Text macht die Konfiguration ungültig (`lauf.konfig_kaputt`). Ohne den Schlüssel gelten 10 s. Der ausgelieferte Bau lehnt ihn als
unbekannten Schlüssel ab und wartet immer 10 s. Nur der Fall mit 256 Cloud-Sitzungen in `rust/crates/lauf/tests/kreuz.rs`
setzt ihn, auf 60000: Unter Plattenlast auf btrfs wartet das Binden des Sockets im Sitzungsordner auf `fsync` und die
Transaktion des Dateisystems (gemessen: fsync p99 17,4 s, max 29,4 s; Modellweg bis 10022 ms im Zustand D vor der Bereitzeile).
Kein anderer Test und kein Tor setzt ihn.

### Schritt 0: die eigene Umgebung (Nachtrag 20.11.2026)

Der Weiterreicher des Modellwegs prüft Zertifikate gegen den System-Truststore. OpenSSL folgt aber `SSL_CERT_FILE`,
`SSL_CERT_DIR` und `OPENSSL_CONF` aus der Umgebung und würde die Prüfung auf eine andere Vertrauensbasis umlenken. Der
Kern-Dienst startet das Programm mit leerer Umgebung (nur `TERM`); die Ablehnung gilt für jeden anderen Aufrufer und ist
die zweite Linie.

- Vor Schritt 1 liest das Programm seine **eigene** Umgebung. Ist mindestens eine der drei Variablen gesetzt, endet es
  mit Exit 78, Code `lauf.tls_umgebung` und der festen stderr-Zeile. Gesetzt heißt vorhanden, auch mit leerem Wert.
- Die Zeile nennt weder den Namen noch den Wert der Variable. Ein Wert steht nie in einer Ausgabe oder einem Protokoll.
- Andere Namen ändern nichts (`SSL_CERT_FILES`, `OPENSSL_CONFX`, `ssl_cert_file`): der Start geht weiter. Namen sind
  genau, Groß- und Kleinschreibung zählt.
- Schritt 0 geht allen anderen Schritten vor, auch einem falschen Argument (Schritt 1) und einer fehlenden Startdatei.
  Es startet weder Suche noch Modellweg.
- Der Modellweg hat dieselbe Stufe 0 für sich selbst (Vertrag 8, Exit 78, `mw.umgebung_unsicher`). „Lauf starten“ und
  Modellweg prüfen unabhängig; das Entfernen der Variablen durch das Startprogramm ersetzt die Ablehnung nicht.
- Fälle: `aufruf-tls-umgebung-*` (jede Variable allein, leer, zwei zugleich, vor Schritt 1 und 2),
  `aufruf-gueltig-umgebung-aehnliche-namen`. In einem Fall nennt `lage.umgebung` die gesetzten Variablen.
- Mutanten (`aufruf-tls-umgebung-mutant-*`, je ein Fehler; jeder muss die Prüfung rot machen): `ohne-pruefung`,
  `nur-ssl-cert-file` (die Liste ist unvollständig), `leer-gilt-nicht` (leer zählt als nicht gesetzt),
  `wert-in-zeile` (die Zeile nennt den Wert). Die Mutanten-Fälle werden noch nicht ausgeführt (Läufer lässt sie aus, `AUSGELASSEN`); Entscheid des Betreibers, 23.11.2026: Sie werden ausgeführt, Läufercode folgt (OPEN 18).

### Verschachtelungstiefe (Nachtrag 20.11.2026)

Eine Startanfrage oder Startdatei mit mehr als 127 Verschachtelungsebenen ist `start.json_ungueltig` (Stufe 2, Stackschutz,
fail closed; die Grenze ist die von `serde_json` in der Voreinstellung, die höchstens 127 Ebenen liest). Gezählt wird, wie viele Objekte und Listen zugleich offen sind; das Objekt der obersten Ebene ist Ebene 1.
Klammern in Texten zählen nicht. Die Prüfung läuft, ohne zu rekursieren, vor dem Lesen des Wertes: Das Lesen darf nicht
an der Stapeltiefe scheitern. Die Form kennt keinen verschachtelten Wert; darum sind Fälle an der Grenze nur unter einem
unbekannten Schlüssel möglich. Tiefe 127 passiert Stufe 2 und scheitert erst an Stufe 5 (`start.schluessel_unbekannt`);
Tiefe 128 ist `start.json_ungueltig`. Fälle: `*-json-tiefe-*` (Listen und Objekte, 1500 Ebenen, vor Stufe 3, in der
Datei, Klammern im Text).

### stderr-Zeile und Kindende

Vor dem exec schreibt das Programm bei jedem Fehler genau eine Zeile `<code>: <grund>` mit Zeilenende `\n` auf stderr,
ASCII, höchstens 200 Byte. Der Grund ist der feste Text aus den Tabellen. Die Zeile enthält keinen Pfad, keinen
Dateiinhalt und kein Geheimnis. Sie erscheint im Terminal der Sitzung, weil stderr die PTY ist. Der Exitcode erscheint
als Kindende in der Sitzungsliste. Bei Erfolg schreibt das Programm nichts.

**Ursache bei 69 (Entscheid des Orchestrators, 11.12.2026).** Endet der Start unter Windows mit 69, folgt dem unveränderten
Text `<code>: <grund>` vor dem Zeilenende die Ursache: ` (schritt=<kennung>)` oder, wenn das System eine Fehlernummer
liefert, ` (schritt=<kennung>, os=<nummer>)`. Beispiel: `lauf.einschluss_fehlt: Einschluss nicht verfuegbar (schritt=6d.freigabe,
os=5)`. Die Kennung ist ein fester Wert aus dem Code (`lauf::fehler::Schritt`): die Nummer des Schritts, ein Punkt und der Teil
des Schritts, aus `[a-z0-9._]`. Es gibt `5.ordner`, `6a.einschlussdatei`, `6b.arbeitsordner`, `6b.datenordner`, `6c.steuer`,
`6d.projekt`, `6d.profil`, `6d.freigabe`, `6d.fenster`, `7a.suche`, `7b.schein`, `7b.modellweg`, `7b.ausgang`, `8.harness`,
`8.plaetze`, `8.opencode`, `8.opencode_cache` (seit 13.12.2026), `8.opencode_fassung` (seit 13.12.2026, als einzige Kennung auch
unter Linux: Absatz „Summe des Programms vor jedem Start“ im Punkt **opencode**) und `8.ca_kopie`. Die Nummer ist die Win32- oder Winsock-Nummer (`winsys::Fehler::Os`), dezimal; heute
liefern sie nur `6d.freigabe` und `1.meldung.os`, die übrigen Aufrufe des Systems geben sie nicht bis `lauf` weiter. alt: „heute
liefert sie nur `6d.freigabe`“.

**Ursache von `lauf.meldung_fehlt` unter Windows (Entscheid des Orchestrators, 12.12.2026).** Scheitert in Schritt 1 die
Verbindung zum Socket der Meldung, endet der Start wie bisher mit 69 `lauf.meldung_fehlt`; die Zeile trägt die Art als Ursache.
Die Arten sind eine feste Liste (`lauf::ablauf_win::Verbindung`, aus dem Fehler von `winsys::UnixKlient::verbinden`):
`1.meldung.form` (der Pfad hat keine Socketform von `winsys`), `1.meldung.elternordner_fremd` (der Elternordner des Sockets gehört
nicht dem eigenen Konto), `1.meldung.elternordner_offen` (seine Liste ist nicht geschützt oder nennt andere als das eigene Konto und
`SYSTEM`), `1.meldung.elternordner_umgelenkt` (er ist ein Umlenkpunkt oder wird unterwegs umgelenkt), `1.meldung.elternordner_fehlt`
(er fehlt), `1.meldung.elternordner_art` (er ist kein Ordner auf einem Datenträger), `1.meldung.os` mit `os=<nummer>` (das System
lieferte eine Nummer: Winsock bei Socket und Verbindung, etwa 10106 ohne ladbaren Anbieter von Winsock oder 10061 ohne Hörer;
Win32 beim Öffnen des Elternordners) und `1.meldung.sonst` (jeder andere Fehler von `winsys`). Beispiel: `lauf.meldung_fehlt:
Meldung an den Dienst nicht moeglich (schritt=1.meldung.os, os=10106)`. Die Zeile nennt keinen Pfad, keine SID und keinen Namen; der
Exitcode bleibt 69. Unter Linux bleibt die Zeile ohne Ursache. alt: Unter Windows war jede Ablehnung der Verbindung dieselbe Zeile
ohne Ursache. Läuft der Plattformdienst
nicht, fehlt seine Steuer-Pipe; die Zeile nennt dann `6c.steuer` ohne Nummer, denn `winsys` meldet eine fehlende Pipe als
`Fehlt` und nicht als Nummer des Systems. `6c.steuer` gilt für jedes Scheitern des Austauschs über die Pipe, `6d.projekt` nur für
eine Ablehnung oder eine Antwort ohne Form. Pfade, Namen, Schlüssel, SIDs
und Inhalte von Dateien erscheinen nie in der Zeile. Prüfungen auf die Zeile vergleichen den Anfang `<code>: <grund>`; die
Zeile bleibt ASCII und höchstens 200 Byte. Die Zeile der Meldung an den Dienst trägt keine Ursache. Unter Linux bleibt die
Zeile ohne Ursache.

### Meldung an den Dienst (Nachtrag 22.11.2026)

Der Kern-Dienst kann den Exit vor dem Start des Starters (64 bis 78) nicht vom Exit des Harness unterscheiden; beide
können dieselben Werte tragen. Darum meldet das Programm ein Scheitern vor dem Start über eine eigene Verbindung. Den
Dienst beschreibt der Vertrag `dienst`, Abschnitt 18 „Meldung von lauf“.

- **Aufruf.** `--meldung <pfad>` nennt einen Unix-Stream-Socket, den der Dienst in seinem Ordner der Sitzung anlegt
  (0600). Die Option steht vor der Startdatei, `<pfad>` ist absolut; jede andere Form (die Option nach der Startdatei,
  ein relativer Pfad, die Option ohne Pfad, auch allein) ist 64 `lauf.aufruf`. Direkt vor der Startdatei darf das Paar
  `--gate-kanal <pfad>` stehen, nach `--meldung <pfad>` und einem `--worker` (Abschnitt „Meldekanal des Gate“, Nachtrag 10.12.2026;
  alt: „Direkt nach dem Paar darf das Paar `--gate-kanal <pfad>` stehen“). Fehlt die Option, verhält sich das Programm wie ohne diesen Abschnitt. Schritt 0 und die Prüfung der Argumente
  (Schritt 1) kommen vor der Verbindung und melden nichts über sie.
- **Verbinden.** Vor dem ersten anderen Schritt nach den Argumenten hält das Programm die Deskriptoren 3 und 4 frei
  (je `/dev/null` mit close-on-exec) und verbindet sich dann. Scheitert das `connect`, auch weil der Pfad für `sun_path`
  zu lang ist, endet es mit 69 und `lauf.meldung_fehlt` und schreibt nur die stderr-Zeile. Ist Deskriptor 4 beim Start
  nicht frei, endet es mit derselben Zeile auf der Verbindung.
- **Kein Kind erbt sie.** Die Verbindung trägt close-on-exec, solange das Programm Paket-Entpacken, Such-Prozess,
  Modellweg und Wächter startet. Schritt 6 zählt sie und den freigehaltenen Deskriptor 4 nicht als geerbte Deskriptoren.
- **Zeile bei einem Scheitern.** Scheitert das Programm vor dem Start des Starters, schreibt es genau eine Zeile
  `<code> <grund>\n` und endet mit `code`. Form: höchstens 128 Byte; `code` ist eine ganze Zahl von 1 bis 255 ohne
  führende Null; `grund` ist der Schlüssel des Fehlers (etwa `lauf.harness_fehlt`), nur `[a-z0-9_.]`, 1 bis 64 Zeichen,
  **nicht** der Klartext der stderr-Zeile; nach der Zeile folgt nichts. Die stderr-Zeile bleibt unverändert. Alles
  andere wertet der Dienst als `lauf.meldung_ungueltig` (fail closed, gescheiterter Start mit dem Code des Kindendes).
  Der Dienst liest den Socket beim Kindende zuerst leer.
- **Quittung (Nachtrag 11.12.2026; Vertrag `dienst`, Abschnitt 18, Nachtrag vom 11.12.2026).** Nach der Zeile eines
  Scheiterns wartet das Programm auf die Quittung des Dienstes, die genau 9 Byte `quittung\n`, höchstens
  `QUITTUNG_FRIST` = 5 s (Konstante in `rust/crates/lauf/src/meldezeile.rs`, `quittung_abwarten`). Es liest dabei
  höchstens 10 Byte, so dass mehr Byte in derselben Lesung erkannt werden, und keine Zeile beliebiger Länge. Nur genau
  diese 9 Byte gelten als Quittung; andere Byte, weniger, mehr und das Ende der Verbindung gelten als keine Quittung und
  beenden das Warten. Mit Quittung, ohne Quittung, beim Ende der Verbindung und nach der Frist endet das Programm mit
  demselben Code. Nach `laeuft` wartet nichts auf eine Quittung. Unter Linux wartet nach der Übergabe der Halteprozess,
  der die Zeile weiterreicht, und nur bei einer Zeile der Form oben; unter Windows wartet das Programm selbst
  (`ablauf_win::fehler_melden`). Ein Dienst ohne Quittung verlängert den Weg eines Scheiterns um höchstens 5 s. Ein Signal
  während des Wartens beendet das Programm wie vorher sofort (vor `halten` hat es keinen Signal-Handler); eine Ausnahme
  für Codes mit sofortigem Ende braucht es darum nicht. Fall unter Windows mit dem echten Dienst und dem echten Programm:
  `rust/crates/lauf/tests/kreuz_win.rs` (nur in der VM, mit `--ignored`); ohne die eigenen Dateien der Person endet das Programm
  vor dem Starter, und die Sitzungsliste des Dienstes muss Code und Grund der Zeile zeigen.
- **Übergabe an das Trampolin (Fassung vom 27.11.2026, Abschnitt „Worker anfordern“).** Kurz vor der Übergabe gibt das
  Programm die Verbindung an den Halteprozess und behält statt ihrer das Schreibende einer Pipe zu ihm. Unmittelbar vor dem
  Start des Trampolins legt es dieses Schreibende mit `dup2` auf den freigehaltenen Deskriptor 4 ohne close-on-exec, startet
  das Trampolin mit `--halten-melden` statt `--halten` und schließt danach beide eigenen Kopien. Das Trampolin setzt
  close-on-exec auf 4 und ersetzt sich durch den Starter; scheitert dieses exec, schreibt es `69 lauf.harness_fehlt` in die
  Pipe. Scheitert vorher seine Bindung an den Elternprozess oder das Setzen von close-on-exec, schreibt es `70 lauf.intern`
  und startet den Starter nicht. Der Halteprozess reicht eine solche Zeile unverändert an den Dienst; nach dem Ende der Pipe
  ohne Daten schreibt er `laeuft`. Die Verbindung kommt nie in den Einschluss, auch nicht in das Trampolin.
- **Regel.** Zwischen dem `dup2` auf 4 und dem Schließen der eigenen Kopie startet das Programm kein anderes Kind, auch
  nicht aus einem anderen Faden. Zu diesem Zeitpunkt läuft kein weiterer Faden: Der Faden für die Signale startet erst
  nach dem Start des Starters (`rust/crates/lauf/src/uebergabe.rs`, `halten`).
- **Grenze.** Endet lauf nach dem connect und vor dem Trampolin ohne Zeile durch ein Signal oder einen Abbruch, sieht der
  Dienst ebenfalls EOF ohne Daten; das Kindende trägt dann das Signal. Das betrifft SIGKILL, SIGABRT (das Release-Profil
  hat `panic = "abort"`, ein Panic endet so), SIGHUP und SIGTERM (vor `halten` hat lauf keinen Signal-Handler), SIGSEGV und
  den OOM-Killer. Der Dienst ordnet das dem Starter zu; ein falscher Erfolg entsteht nicht (Code des Signals, nicht 0).

Fälle (`rust/crates/lauf/tests/meldung.rs`, Prüfbau, Linux; der Test spielt den Dienst): eine Zeile mit Code und Grund
und Exit gleich Code (66 `lauf.datei_modus`, 69 `lauf.modellweg_nicht_bereit`, 69 `lauf.halter_fehlt`, 69
`lauf.suche_nicht_bereit` für Exit 75 des Such-Prozesses, 69 `lauf.harness_fehlt` aus Schritt 8, 73 `lauf.protokoll` vor dem
Halteprozess); gelungener Start mit
`laeuft`, solange Starter, Such-Prozess, Modellweg und Wächter laufen, danach der Exit des Starters (Signal 9, Code 42); gescheitertes exec des Starters mit `69 lauf.harness_fehlt`; der Such-Prozess hält die
Verbindung nicht, während das Programm sie hält (`/proc/<pid>/fd`, Gegenstelle über `ss -x`, mit Positivkontrolle);
ohne Option keine Verbindung; gescheitertes `connect` (kein Socket, eine Datei, Pfad über `sun_path`); ein geerbter
Deskriptor 4; das Trampolin ohne Deskriptor 4. `src/meldung/tests.rs` prüft jeden Schlüssel aus `lauf/src/fehler.rs`
und die weitergereichten Schlüssel `start.*` und `einst.*` gegen die Form.

### Worker anfordern (Entscheid des Betreibers und Projektentscheid, 27.11.2026)

Entscheid des Betreibers, 27.11.2026: Einen Worker startet nur der Orchestrator, nie ein Mensch. Der Agent im Einschluss fordert über
den Meldeweg von `lauf` an. Der Dienst reicht die Anforderung an die Stelle, die Stelle entscheidet allein nach den Regeln der Admins,
und bei `frei` startet der Dienst den Worker. Der Agent erreicht den Dienst nie direkt. In diesem Weg gibt es keine menschliche
Freigabe. Die Seite des Dienstes beschreibt der Vertrag `dienst`, Abschnitt 18 und Nachtrag „Kanal zur Stelle (L6, Nr. 98)“, Punkt 10.
Dieser Abschnitt beschreibt die Seite von `lauf` (Projektentscheid, 27.11.2026).

**Form auf der Verbindung zum Dienst** (abgestimmt, dieselbe eine Verbindung zu `meldung.sock`, kein zweiter Socket):

1. Gelingt das `exec` des Trampolins in den Starter, kommt genau einmal `laeuft\n` (7 Byte) als erste Zeile. Scheitert es, kommt wie
   bisher die Code-Zeile (höchstens 128 Byte) und danach das Ende. Ein Lauf ohne `laeuft` (Ende ohne Daten) bleibt für den Dienst
   gültig.
2. Nach `laeuft` kommen nur Zeilen `anfordern <rolle> <harness> <modell> <effort>\n`, höchstens 256 Byte. `rolle`, `harness` und
   `effort` haben die Form `^[a-z0-9][a-z0-9._-]{0,63}$`; `modell` hat die Form von `modell` aus diesem Vertrag (1 bis 128 Zeichen aus
   `[A-Za-z0-9._:/@+-]`). Die Felder trennt genau ein Leerzeichen.
3. Die Antwort kommt auf derselben Verbindung: `frei <sitzung>\n` (Sitzung in der Form einer Kennung) oder `abgelehnt <code>\n`
   (Code in der Form der Meldung, `[a-z0-9_.]`, 1 bis 64 Zeichen), höchstens 128 Byte. Je Lauf ist eine Anforderung offen.
4. Das Ende der Verbindung nach `laeuft` heißt nur „keine Anforderungen mehr“. Das Ende der Sitzung meldet weiter der Code des
   Harness. Die Verbindung endet mit dem Programm.

**Halteprozess.** Mit `--meldung` bindet das Programm in Schritt 8 im Socket-Ordner der Sitzung (0700, außerhalb des Einschlusses) den
Socket `anfr.sock` mit Modus 0600. Nach dem Wächter und nach der Zeile `lauf.harness` (Schritt 8), unmittelbar vor der Übergabe,
startet es den Halteprozess `werkbank-lauf-kind --halteprozess <PID des Programms>`. Er bekommt genau drei Deskriptoren: auf 0 das
Leseende einer neuen Pipe, auf 1 die Verbindung zum Dienst und auf 2 den hörenden Socket `anfr.sock`. Seine Umgebung ist leer, sein Ordner ist `/`, und jeder andere
Deskriptor des Programms trägt close-on-exec. Das Programm behält statt der Verbindung das Schreibende der Pipe (close-on-exec); jede
spätere Zeile des Programms geht durch die Pipe. Der Halteprozess legt `/dev/null` über 0, 1 und 2, sobald er die drei übernommen hat,
und ruft `setsid`: SIGINT und SIGQUIT des Terminals erreichen ihn nicht. Er endet, wenn das Programm endet (pidfd des Elternprozesses,
mit Prüfung von `getppid`), wenn der Dienst die Verbindung schließt oder nach einer Code-Zeile. Er steht in der Liste der bekannten
Kinder, die das Programm nach dem Ende des Starters nicht beendet. Startet er nicht, endet der Start mit `lauf.intern`; die Verbindung
ist dann noch beim Programm, und die Zeile erreicht den Dienst.

- **Phase 1.** Er liest die Pipe bis zu ihrem Ende, höchstens 128 Byte. Kam etwas, reicht er es unverändert weiter und endet; der Dienst
  urteilt über die Form. Kam nichts und lebt das Programm noch, schreibt er `laeuft\n`. Ist das Programm schon beendet, schreibt er
  nichts: Dann läuft sicher kein Starter, und der Dienst urteilt wie bisher über das Kindende.
- **Phase 2.** Er wartet mit `poll` auf das Ende des Programms, auf Daten des Dienstes und auf Verbindungen am Socket. Je Verbindung
  liest er genau eine Zeile, höchstens 256 Byte und höchstens 2 s. Eine Zeile in der Form von Punkt 2 reicht er unverändert an den
  Dienst, wenn keine Anforderung offen ist, und hält die Verbindung des Agenten offen. Ist schon eine offen, antwortet er selbst
  `abgelehnt anfordern_offen` (die Antwort, die auch der Dienst gäbe) und reicht nichts weiter: So bleibt jede Antwort des Dienstes
  eindeutig einer Anforderung zugeordnet. Jede andere Zeile, eine zu lange Zeile und eine Zeile ohne LF in der Frist verwirft er
  ohne Antwort und schließt die Verbindung. Eine Antwort des Dienstes in der Form von Punkt 3 gibt er der offenen Anforderung und
  schließt deren Verbindung; eine Antwort anderer Form oder ohne offene Anforderung verwirft er. Wächst eine Zeile des Dienstes über
  128 Byte, endet er.
- **Keine eigene Regel.** Ob ein Worker einen Worker anfordern darf, entscheidet die Stelle. `lauf` prüft nur Länge und Grammatik.
- **Kein Projekt in der Zeile** (Entscheid des Orchestrators, 09.12.2026). Die Zeile von Punkt 2 bleibt bei fünf Wörtern. Das Projekt
  des Workers übernimmt der Dienst aus der Start-Struktur der anfordernden Sitzung (Vertrag `dienst`, Nachtrag „Worker-Start durch
  den Orchestrator (Stufe 2)“, Punkt 2); ohne Projekt dort startet der Worker ohne Projekt. Eine Zeile mit einem sechsten Feld
  verwirft der Halteprozess wie jede andere Form. Fall: `a_request_is_exactly_one_line_of_five_words` mit
  `anfordern worker pi qwen3:8b medium p-7`.

**Werkzeug des Agenten.** Im Einschluss steht der Socket am festen Gastpfad `/run/brain/anfordern.sock`, nur lesend gebunden wie die
anderen Wege nach draußen (`rust/crates/einschluss`, Feld `anfordern_socket` der Beschreibung, nur mit `--meldung`). Der Agent
fordert über die Shell seines Harness mit `/usr/lib/werkbank/werkbank-lauf-kind --anfordern <rolle> <harness> <modell> <effort>` an.
Das Werkzeug prüft die Felder selbst (Exit 64 bei falscher Form, nichts wird gesendet), sendet die eine Zeile, wartet höchstens
600 s auf die Antwort und schreibt sie auf stdout. Es endet mit 0 bei `frei`, 1 bei `abgelehnt` und 69, wenn keine Antwort kommt.
Ein Werkzeug des Agenten selbst (ein eigenes Skript, `nc`, Python) ist nicht nötig, aber auch nicht schädlich: Am Socket gilt allein
die Prüfung des Halteprozesses.

**Wahl des Wegs: Socket im Einschluss, kein Werkzeug im MCP-Server der Suche (Projektentscheid, 27.11.2026).**

Gemessen am 28.11.2026 in einer Wegwerf-VM (Ubuntu 26.04.1, kein Konto, Netz nach außen gesperrt, `probe-ip-rc=28`), mit dem
Paket dieses Stands (`postinst` trug `copilot`, `pi` und `opencode` selbst ein), pi 1.6.1, opencode 1.19.5 und copilot 1.0.116.
`werkbank-lauf --meldung` lief gegen einen Stellvertreter des Dienstes; eine Modell-Attrappe auf `127.0.0.1:11434` ließ den Agenten
einmal das Shell-Werkzeug seines Harness aufrufen, mit `ls /run/brain`, einer Probe auf den Socket des Stellvertreters und dem
Werkzeug `werkbank-lauf-kind --anfordern worker <harness> qwen3:8b medium`.

| Harness | Werkzeuge, die der Harness dem Modell anbietet | Weg im echten Einschluss |
|---|---|---|
| `pi` 1.6.1 | `read`, `bash`, `edit`, `write`; damals ohne MCP-Server, weil `lauf` die eingebaute MCP-Unterstützung mit `--no-extensions` abschaltete und keine `mcp.json` schrieb. pi hat MCP von Haus aus (`builtin:mcp`); seit dem Abschnitt „Suchwerkzeug bei pi“ bekommt es `mcp__such_mcp__brain_suche` (alt: „keine Einbindung eines MCP-Servers“) | `bash` erreicht den Halteprozess: der Stellvertreter liest `laeuft` (1,1 s nach dem Verbinden), dann `anfordern worker pi qwen3:8b medium`; der Agent bekommt `frei s-9`, Werkzeug-Exit 0 |
| `opencode` 1.19.5 | `bash`, `edit`, `glob`, `grep`, `question`, `read`, `skill`, `task`, `todowrite`, `webfetch`, `write`; MCP nur über eine eigene Konfiguration, die die Sitzung nicht hat | wie `pi`: `laeuft`, dann `anfordern worker opencode qwen3:8b medium`, Antwort `frei s-9`, Werkzeug-Exit 0 |
| `copilot` 1.0.116 | ohne Konto kein Zug (OPEN 37) | nicht gemessen: Auf der Route `lokal` lehnt `lauf` den Start mit `65 start.harness_route_unvertraeglich` ab (kommt als Code-Zeile ohne `laeuft` beim Stellvertreter an); auf der Cloud-Route endet in dieser VM der Modellweg vor der Bereitschaft mit 78 (`lauf.modellweg_nicht_bereit`) |

In beiden gemessenen Sitzungen standen im Einschluss `anfordern.sock`, `modell.sock`, `such.sock` und `weiter` unter `/run/brain`;
der Socket des Stellvertreters war dort nicht sichtbar (`DIENST-UNSICHTBAR`). Nach dem Ende des Harness endete die Verbindung
(„Ende“ beim Stellvertreter), und kein Halteprozess blieb.

Grund der Wahl:

- **Jeder Harness erreicht ihn ohne eigenes Werkzeug des Agenten.** Ein Werkzeug im MCP-Server der Suche erreicht `pi` nicht: `pi`
  hat keine Einbindung eines MCP-Servers (gemessen: vier eigene Werkzeuge). `opencode` hat die Suche seit
  08.12.2026 als MCP-Server (OPEN 40 geschlossen); ein Werkzeug dort erreichte trotzdem nicht jeden Harness. alt: „, und die
  Konfiguration von `opencode` nennt keinen MCP-Server (OPEN 40).“ Eine Shell haben alle drei. Für `copilot` ist das hergeleitet: Einschluss, Profil und Bindung des Sockets sind
  für alle Harnesses gleich (OPEN 45).
  Richtigstellung (Abschnitt „Suchwerkzeug bei pi“): Der Satz über `pi` gilt nicht mehr und bleibt als alter Stand stehen. pi hat MCP
  von Haus aus (`builtin:mcp`); `lauf` hatte es mit `--no-extensions` abgeschaltet und keine `mcp.json` geschrieben. Seitdem lädt
  `lauf` `-e builtin:mcp`, und das Modell bekommt `mcp__such_mcp__brain_suche`. Der Socket bleibt der Weg der Anforderung.
- **Nichts im Einschluss erreicht dadurch den Dienst direkt.** Am Socket hängt nur der Halteprozess außerhalb des Einschlusses. Er
  reicht nur Zeilen der geprüften Form weiter, und die Verbindung zum Dienst kommt nie in den Einschluss (gemessen: Socket des
  Stellvertreters unsichtbar; Prüfbau: kein anderer Prozess hält die Verbindung).
- **Ein Worker kann selbst keinen Worker anfordern, wenn die Stelle das ablehnt.** Jede Sitzung mit Meldung hat diesen Socket, auch
  die eines Workers. Ob die Anforderung durchgeht, entscheidet allein die Stelle anhand der Sitzung, über deren Meldeweg sie kam
  (Vertrag `dienst`, Nachtrag „Kanal zur Stelle“, Punkt 10). `lauf` erfindet keine eigene Regel.

**Fälle** (`rust/crates/lauf/tests/meldung.rs`, Prüfbau, Linux; der Test spielt den Dienst): `laeuft` nach gelungenem `exec`, und nur
der Halteprozess hält danach die Verbindung (`a_start_reports_laeuft_and_only_the_holding_process_keeps_the_connection`); die
Code-Zeile ohne `laeuft` bei gescheitertem `exec` (`a_failed_exec_of_the_starter_reports_lauf_harness_fehlt`); eine gültige
Anforderung kommt beim Stellvertreter des Dienstes an und die Antwort beim Agenten, eine Antwort anderer Form nicht
(`a_valid_request_reaches_the_service_and_the_answer_the_agent`); zu lange und ungültige Zeilen kommen nie beim Dienst an
(`too_long_and_invalid_lines_never_reach_the_service`); eine zweite Anforderung während einer offenen
(`a_second_request_while_one_is_open_is_refused_and_not_passed_on`); der Socket im Einschluss nur mit Meldung
(`the_enclosure_gets_the_socket_of_the_worker_request_only_with_a_report`); das Werkzeug ohne Halteprozess
(`the_tool_without_a_holding_process_ends_with_69`). Die Grammatik prüft `rust/crates/lauf/src/anfordern/tests.rs`, die Bindung
`rust/crates/einschluss/src/profil/tests.rs` (`the_socket_of_the_worker_request_stands_at_its_guest_path`).

### Modell oder Effort beim Worker nicht wählbar (Entscheid des Betreibers, 28.11.2026)

Herkunft: Entscheid des Betreibers, 28.11.2026: „Bei einem Worker soll das Starten nicht funktionieren. Da bekommt der Orchestrator
dann einen Fehler zurück.“ Welche Modelle und Efforts wählbar sind, legt der Vertrag `modellwahl` fest (`rust/spec/modellwahl/README.md`).
Dieser Abschnitt legt fest: die Option `--worker`, Schritt 4b von „Lauf starten“ mit drei Codes, einen Code des Dienstes für einen
Worker ohne Modell und die Frist, mit der der Dienst auf das Ergebnis eines Worker-Starts wartet. Gebaut sind die Option `--worker`,
Schritt 4b und die Startform `pi` mit `reasoning` in „Lauf starten“ (`rust/crates/lauf/src/ablauf.rs`, `aufruf_lesen`;
`rust/crates/lauf/src/route_pruefung.rs`, `modellwahl_pruefen`, für Unix und Windows) mit dem gemeinsamen Leser
`rust/crates/modellwahl`. alt: „(`rust/crates/lauf/src/ablauf.rs`, `aufruf_lesen` und `modellwahl_pruefen`)“. Im Dienst gebaut sind `worker_ohne_modell` (Vertrag `dienst`,
DI-L1 Punkt 2), das Setzen der Option und die Frist des Dienstes von 330 s mit der Antwort an den Orchestrator (Vertrag `dienst`,
Nachtrag „Modellwahl beim Start“, Punkte 1 und 2; `rust/crates/dienst/src/sitzung.rs`, `src/anfordern.rs`). alt: „Nicht gebaut sind
`worker_ohne_modell`, das Setzen der Option durch den Dienst und die Frist des Dienstes.“ alt: „Gebaut ist davon nichts.“

**Option `--worker`** (Entscheid des Orchestrators, 28.11.2026). Bis heute erkennt „Lauf starten“ keinen Worker; nur der Dienst kennt ihn
(Vertrag `stelle`, Abschnitt 15.2; Vertrag `dienst`, DI-L1 Punkt 1). Die Start-Struktur bleibt so; das Merkmal steht im Aufruf:
`argv = [<programm>, --meldung, <pfad des sockets>, --worker, <pfad zur startdatei>]`.

- Nur der Dienst setzt die Option: bei `Starten` mit `orchestrator` (DI-L1) und beim Start nach einer Anforderung über den Meldeweg,
  der ebenfalls ein `Starten` mit `orchestrator` ist. Bei jedem anderen Start fehlt sie.
- Sie steht nur zusammen mit `--meldung`, direkt nach dessen Pfad und vor der Startdatei. Jede andere Form (ohne `--meldung`, an
  anderer Stelle, doppelt) ist 64 `lauf.aufruf` (Schritt 1).
- Sie macht „Lauf starten“ nur strenger: Mit ihr läuft Schritt 4b, ohne sie prüft „Lauf starten“ keine Modellwahl. Den Rückfall eines
  vom Menschen gestarteten Laufs entscheidet der Dienst vor dem Schreiben der Startdatei (Vertrag `modellwahl`, Abschnitt 5).

**Startform `pi` mit `reasoning`** (Entscheid des Orchestrators, 28.11.2026; Bedarf an die Startform von `pi`): Die Anbieter-Datei trägt am
Modell `"reasoning": true`, wenn die Liste nach Vertrag `modellwahl` für dieses Modell `thinking` meldet. Ohne das bietet pi nur `off`
an (gemessen mit pi 1.7.0, Vertrag `modellwahl`, Abschnitt 8). Gebaut (`harness::pi_anbieter`): Mit `--worker` trägt das Modell
`"reasoning": true`, wenn der Eintrag des Modells in der gemessenen Liste mehr als `off` nennt (`modellwahl::Eintrag::denkt`); sonst
fehlt der Schlüssel wie bisher. alt: „Gebaut ist das nicht.“ Ohne `--worker` gilt es nicht: Dort misst „Lauf starten“ nichts, und ohne
die Option ändert sich nichts (Option nur strenger). Eine eigene Messung beim Start des Menschen brächte einen Netzabruf und eine neue
Fehlerquelle in jeden Start; ob der Dienst das Merkmal dafür künftig mitgibt, ist offen (OPEN 46).

**Schritt 4b** (nach Schritt 4a, vor Schritt 5; nur für einen Worker). Das Programm liest die erkannte Liste des Harness nach Vertrag
`modellwahl` und prüft zuerst `modell` des Starts, dann den weitergegebenen Effort (Abschnitt „Effort immer ausdrücklich“). Es gibt
keinen Rückfall und kein Ausweichen auf ein anderes Modell oder einen anderen Effort. Vor Schritt 5 ist kein Kind gestartet und keine
Datei geschrieben; die Ordnermarke (Schritt 5b) bleibt unberührt.

| Lage nach Vertrag `modellwahl` | Exit, Code | Grund (fest, ASCII) |
|---|---|---|
| keine Liste, eine unlesbare oder kaputte Liste, oder eine Liste älter als die Höchstdauer: „nicht geprüft“ | 69, `lauf.modellwahl_nicht_geprueft` | `Modellliste nicht geprueft` |
| `modell` steht nicht in der Liste oder ist dort nicht verfügbar | 69, `lauf.modell_nicht_waehlbar` | `Modell nicht waehlbar` |
| `modell` ist wählbar, der weitergegebene Effort steht nicht unter den wählbaren Efforts dieses Modells | 69, `lauf.effort_nicht_waehlbar` | `Effort fuer dieses Modell nicht waehlbar` |

- Die Reihenfolge ist fest: „nicht geprüft“ vor Modell, Modell vor Effort. Ein Start mit beidem nicht wählbar meldet
  `lauf.modell_nicht_waehlbar`.
- Exit 69 (`EX_UNAVAILABLE`), weil das Modell oder der Effort im Moment nicht verfügbar ist; die Start-Struktur selbst ist gültig
  (Stufe 18 hat sie schon geprüft).
- Die stderr-Zeile und die Code-Zeile auf der Verbindung folgen „stderr-Zeile und Kindende“ und „Meldung an den Dienst“, etwa
  `69 lauf.modell_nicht_waehlbar`. Die Zeilen nennen weder das Modell noch den Effort.
- **Gebaut** (Entscheid des Orchestrators, 28.11.2026). Die Liste kommt aus dem Leser `rust/crates/modellwahl` (`liste_fuer`): bei
  `copilot` die Datei des Halters unter `heim` der eigenen Konfiguration mit der Leser-Regel (Vertrag `modellwahl`, Abschnitt 1, „Ort“),
  bei `pi` und `opencode` auf einer lokalen Route die Messung des Ziels der Route (`GET <ziel>/models` und `GET /api/tags`, je 2 s,
  mit dem Schlüssel der Route nur nach 401 oder 403 und nur an `<ziel>/models` (OPEN 46 (b)), ohne Faden; Vertrag `modellwahl`, Abschnitt 3). Ein anderer Harness (auch `claude`) und `pi` oder `opencode` auf einer
  Cloud-Route haben keine Liste und enden mit `lauf.modellwahl_nicht_geprueft`. Eine Uhr vor 1970 gilt ebenso als „nicht geprüft“. Das
  Modell eines Starts ohne Modell zählt als fehlend. Die Prüfung steht nach der Prüfung der Vorgabe der Firma (Code `lauf.vorgabe_*`,
  im Code ebenfalls „step 4b“ genannt) und vor Schritt 5.
- **Fälle** (`faelle/`, `erwartet/`, Läufer `rust/crates/lauf/tests/faelle.rs` mit `<meldung>` im argv, `modellliste` und
  `lokaler_server` in `lage`, `meldung` und `ohne_marke` in `erwartet`): `aufruf-worker-ohne-meldung`, `aufruf-worker-allein`,
  `aufruf-worker-nach-startdatei`, `aufruf-worker-vor-meldung`, `aufruf-worker-doppelt`, `aufruf-worker-als-startdatei` (je 64
  `lauf.aufruf`); `aufruf-worker-copilot-waehlbar` (Start); `aufruf-worker-copilot-keine-liste`, `-zu-alt`, `-zukunft`, `-ordner-0755`,
  `-datei-0644`, `-verweis` (je `lauf.modellwahl_nicht_geprueft`); `aufruf-worker-copilot-modell-nein`, `-modell-fehlt`
  (`lauf.modell_nicht_waehlbar`); `aufruf-worker-copilot-effort` (`lauf.effort_nicht_waehlbar`); `aufruf-worker-pi-denkt` (Anbieter-Datei
  mit `"reasoning": true`); `aufruf-worker-pi-server-aus` (`lauf.modellwahl_nicht_geprueft`); Gegenproben ohne `--worker`:
  `aufruf-ohne-worker-copilot-keine-liste` (Start wie bisher) und `aufruf-ohne-worker-pi-denkt` (Anbieter-Datei ohne `reasoning`).
- Ohne Merkmal Worker (vom Menschen gestartete Sitzung, auch ein Orchestrator) läuft Schritt 4b nicht. Den Rückfall entscheidet der
  Dienst vor dem Schreiben der Startdatei (Vertrag `modellwahl`, Abschnitt 5): das Modell der Route, sonst das des Starts, ohne Effort,
  mit passender Grenze der neutrale Effort. Der Weg ohne Modell des Nachtrags zum Start ohne Modell ist nicht der Rückfall (Entscheid
des Orchestrators, 28.11.2026; gemessen: ohne `--model` schickt die Copilot CLI 1.0.88 keinen Chat-Aufruf).

**Worker ohne Modell beim Ereignis `Starten` (Projektentscheid, 28.11.2026).** Ein Worker braucht immer ein Modell. Der Dienst
lehnt darum ein `Starten` mit `orchestrator` (DI-L1) ab, dessen Start-Struktur kein Modell trägt (die Form des Nachtrags zum Start ohne
Modell, `Startform::modell_waehlt_cli()` ist wahr). Er prüft das direkt nach den Prüfungen von DI-L1 Punkt 2 (nach
`orchestrator_fremder_kunde`) und vor dem Laden der Einstellungen; „Lauf starten“ startet dann nicht.

| Lage | Ablehnung (`grund` = `code`) | `text` (fest, ASCII) |
|---|---|---|
| `Starten` mit `orchestrator`, Start-Struktur ohne Modell | `worker_ohne_modell` | `Worker braucht ein Modell` |

- **Fall** (Vertrag `dienst`, Fälle des Crates `dienst`): `worker_ohne_modell`. Eingabe: ein laufender Orchestrator, dann `Starten` mit
  `orchestrator` gleich seiner Kennung, `rolle` `worker` und einer gültigen Start-Struktur von `copilot` ohne Modell und ohne Effort.
  Erwartet: `Ablehnung {"grund": "worker_ohne_modell", "code": "worker_ohne_modell", "text": "Worker braucht ein Modell"}` an den Sender,
  kein Kind, keine neue Zeile in der `Sitzungsliste`. Gegenprobe: dieselbe Start-Struktur ohne `orchestrator` startet (Weg ohne Modell).
  Mutant `worker_ohne_modell_ungeprueft` (die Prüfung fehlt) muss den Fall rot machen.
- **Über den Meldeweg** kommt der Fall nicht vor: Die Zeile `anfordern` verlangt ein Modell (`rust/crates/lauf/src/anfordern.rs`,
  `modell_gut`), und der Dienst baut die Start-Struktur des Workers mit diesem Modell. Kommt er doch, ist die Antwort
  `abgelehnt worker_ohne_modell`.
- **Getrennt von „nicht wählbar“.** `worker_ohne_modell` ist eine Regel über die Form des Starts: Der Dienst prüft sie allein mit der
  Start-Struktur, ohne Liste und ohne Kind, und lehnt mit einem Code ohne Präfix ab wie die übrigen Gründe von DI-L1. Die drei Codes von
  Schritt 4b hängen von der Messung ab (Vertrag `modellwahl`), kommen von „Lauf starten“ und tragen das Präfix `lauf.`. Getrennte Codes
  sagen dem Orchestrator, ob er den Auftrag ändern muss (Modell nennen) oder ein anderes Modell oder einen anderen Effort wählen soll.

**Frist des Dienstes für einen Worker-Start (Entscheid des Orchestrators, 28.11.2026: 330 s als Obergrenze; Bedarf an den Vertrag `dienst`).** Der Dienst antwortet dem Orchestrator auf
`anfordern` erst nach dem Ergebnis von „Lauf starten“:

1. `laeuft` als erste Zeile auf der Verbindung des Workers: `frei <sitzung>`.
2. eine Code-Zeile: `abgelehnt <grund>`, mit `<grund>` unverändert aus der Zeile, etwa `abgelehnt lauf.modell_nicht_waehlbar`.
3. keine der beiden Zeilen binnen **330 s** nach dem Start des Kindes: `abgelehnt start_frist`. Der Dienst beendet dann die Sitzung des
   Workers; eine spätere Zeile ändert die Antwort nicht.

Herleitung der 330 s (hergeleitet, nicht gemessen): Vor `laeuft` wartet „Lauf starten“ höchstens auf seine eigenen Fristen, in Summe
320 s: Sperre des Pakets 180 s und Vorentpacken 120 s (Schritt 6a, nur `copilot`), Such-Prozess 10 s (Schritt 7), Modellweg 10 s
(Schritt 7a). Dazu kommen 10 s, so viel wie `TimeoutStartSec` der Einheit des Kern-Dienstes, für die Schritte ohne eigene Frist. Eine
kürzere Frist würde einen Worker ablehnen, den „Lauf starten“ noch regelgerecht startet. Die 330 s liegen unter den 600 s, die
`werkbank-lauf-kind --anfordern` auf die Antwort wartet (Abschnitt „Worker anfordern“); der Agent bekommt also immer eine Antwort.
Gemessen ist nur ein üblicher Start: `laeuft` kam bei `pi` 1,1 s nach dem Verbinden (Abschnitt „Worker anfordern“, Messung in der
Wegwerf-VM), das Vorentpacken von `copilot` dauerte 3,93 s (Abschnitt „Paket der Copilot CLI“). Eine eigene Messung bis `laeuft` (nur Linux, mit Attrappe wie in den Tests von „Lauf starten“) steht aus.

### Such-Prozess je Sitzung

Vor dem Harness startet das Programm je Sitzung einen Such-Prozess **außerhalb** des Einschlusses:

```
rangkern sitzung <vault> --socket <pfad> --route <route> --sitzung <sitzung> --einstellungen <datei> --protokoll <ordner> --socket-rechte 0600|0666
```

Mit `marker` hängt das Programm `--probelauf --marker <a,b,...> --marker-zaehlung <ordner>/<sitzung>.suche.json` an;
ohne `marker` keine der drei Optionen (siehe „Marker“). Die Form des Aufrufs legt Vertrag 4 fest (`rust/spec/such-socket/README.md`, Abschnitt „Aufruf“, Stand vom 20.11.2026).
Das Programm übergibt `--socket-rechte` immer ausdrücklich (siehe „Socket“).
`<route>` und `<sitzung>` kommen aus der geprüften Startdatei. `<vault>`, `<datei>`, `<ordner>` und der Socket-Pfad
kommen aus der eigenen Konfiguration des Programms. Vault und Protokoll liegen außerhalb des Einschlusses. In den
Einschluss kommt nur der Socket. stdin des Such-Prozesses ist `/dev/null`; sein stderr geht nicht in die PTY. Seine
Umgebung ist leer (`env_clear`); alles, was er braucht, steht in seinen Argumenten.

**Bereitschaft.** Der Such-Prozess meldet Bereitschaft mit genau der Zeile `{"bereit":true}` und LF auf stdout
(Vertrag 4, `rust/spec/such-socket/README.md`, Stand vom 20.11.2026). Das Programm wartet darauf höchstens 10 s. Es urteilt allein über die erste vollständige Zeile auf stdout (mit LF, höchstens so lang wie die Bereitschaftszeile): Sie muss genau die Bereitschaftszeile sein. Was danach folgt, wertet es nicht und liest es nicht mehr, gleich ob es im selben Lesezug ankommt oder später. Ausbleiben,
vorzeitiges Ende oder jede andere Zeile ergibt `lauf.suche_nicht_bereit`; der Harness startet dann nicht. Endet der
Such-Prozess vor der Zeile mit einem eigenen Exitcode (Vertrag 4: 5, 64, 78 oder 74), gilt dasselbe.

**Socket.** Das Programm legt je Sitzung einen Ordner mit Modus 0700 **außerhalb** des Einschlusses an; der Socket
liegt darin. Der Ordner wird nie in den Einschluss eingebunden. In den Einschluss kommt nur der Socket selbst, per
Bind am festen Gastpfad **`/run/brain/such.sock`** (Vertrag 4). Die Rechte des Sockets wählt das Programm und übergibt
sie mit `--socket-rechte`; der Such-Prozess setzt sie (Vertrag 4, ohne die Option 0600):

| Fall | `--socket-rechte` |
|---|---|
| Such-Prozess und Agent haben dieselbe Kennung (Fassung 1, Linux ohne Vorrechte: bwrap bildet beide auf dieselbe uid ab) | `0600` |
| der Einschluss gibt dem Agenten eine eigene Kennung (später, mit Dienstkonto) | `0666`; den Zugang regelt dann allein der Ordner 0700 |

Ein Bind-Mount umgeht die Wegprüfung des Ordners, aber nicht die Rechte am Socket. 0666 bei gleicher Kennung würde den
Socket für jede andere Kennung öffnen, die den Pfad erreicht.

Der Hostpfad des Sockets bleibt kurz: `sun_path` fasst unter Linux 108 Byte, unter macOS 104 Byte, jeweils mit dem
abschließenden Nullbyte. Der Ordner liegt deshalb nicht tief, etwa unter `$XDG_RUNTIME_DIR` des Dienstes und nicht unter
einem langen `TMPDIR`. Ist der Hostpfad zu lang, meldet das Programm `lauf.suche_fehlt`.

### Der Such-Prozess ist für den Agenten unerreichbar (E3)

Die Anforderung ist eine **Eigenschaft**, keine Kennung:

> Der Agent kann dem Such-Prozess kein Signal senden, seine Umgebung und seinen Speicher nicht lesen und ihn nicht
> anhängen (`ptrace`). Er erreicht die Suche nur über den Socket seiner Sitzung.

Wie Variante A (Linux, bwrap ohne Vorrechte) sie erfüllt: Der Einschluss hat einen eigenen PID-Raum. Die PID des
Such-Prozesses ist darin nicht adressierbar; `kill`, `/proc/<pid>/environ`, `/proc/<pid>/mem` und `ptrace` scheitern.
Such-Prozess und Agent haben dabei **dieselbe Kennung**. Eine eigene Kennung ist keine Anforderung der Fassung 1, denn
sie braucht ein Vorrecht (eine Systemunit mit eigenem Dienstkonto). Sie kommt später mit einem Dienstkonto und darf den
Vertrag dann verschärfen. In der Vorführung heißt es deshalb „gleiche Kennung, getrennt durch Namensräume“, nicht
„andere Kennung“.

Zwei Härtungen gelten zusätzlich:

- Der Such-Prozess setzt unter Linux als Erstes **`prctl(PR_SET_DUMPABLE, 0)`** selbst (Vertrag 4). Ein Wert, den das
  Programm vor dem exec des Such-Prozesses setzte, gälte nicht, denn exec setzt ihn zurück. Damit bleiben Umgebung, Speicher und `ptrace` auch für Prozesse derselben Kennung zu.
- Seine Umgebung ist leer (siehe oben).

**Gegenprobe:** Derselbe Versuch (Signal senden, Umgebung lesen, `ptrace` anhängen) gegen einen Such-Prozess **ohne**
eigenen PID-Raum des Einschlusses muss rot werden: Das Signal gelingt dort. Damit zeigt die Probe, dass der PID-Raum
die Grenze trägt und nicht ein Zufall des Aufbaus.

### Zustandsordner der Installation (Nachtrag 2, Projektentscheid, 20.11.2026)

Der **Zustandsordner** der Installation liegt im Paket unter `/var/lib/werkbank/<nutzer>/` (`<nutzer>` ist der Nutzer, dem
die Sitzungen gehören). Den Pfad nimmt „Lauf starten“ aus seiner eigenen Konfiguration; das Paket setzt dort diesen Wert, nie
die Startdatei, die Umgebung oder der Agent. Der Ordner hat Modus 0700 und liegt außerhalb jedes Arbeitsordners und jedes
Einschlusses. Er enthält:

| Pfad | Modus | Inhalt |
|---|---|---|
| `ordnermarken.json`, `ordnermarken.lock` | 0600 | die Ordnermarken (siehe „Ordnermarke“) |
| `sitzungen/` | 0700 | je Cloud-Sitzung die Zielliste des Modellwegs |
| `sitzungen/<sitzung>.zielliste.json` | 0600 | Zielliste der Sitzung `<sitzung>` |

Den Ordner `sitzungen/` legt die Installation an. Fehlt er oder gehört er nicht der eigenen Kennung oder hat er nicht den Modus
0700, ist das ein Fehler von Schritt 7a0.

**Zielliste je Cloud-Sitzung.** In Schritt 7a0, nur bei einer Cloud-Route, schreibt „Lauf starten“ die Zielliste des
Modellwegs nach `<zustandsordner>/sitzungen/<sitzung>.zielliste.json`. Ihren Inhalt legt Vertrag 8, Abschnitt 12, fest; sie
entsteht aus `netzziele` der Route (Vertrag 2). Die Regeln:
- Die Datei wird mit `O_CREAT | O_EXCL | O_NOFOLLOW` und Modus 0600 angelegt, **vor** dem Start des Modellwegs. Der Modellweg
  bekommt sie als `--zielliste <pfad>` und nie einen anderen Weg. Existiert die Datei schon (der Kern-Dienst vergibt keine
  Sitzungskennung zweimal), scheitert der Schritt: 73, `lauf.zielliste`. Dasselbe gilt für jeden Schreibfehler.
- Sie bleibt nach dem Ende der Sitzung **liegen**. „Lauf starten“ und der Kern-Dienst löschen sie nicht; sie dient
  `werkbank-modellweg suche` (Vertrag 8, Abschnitt zum Befehl `suche`, `--zielliste <datei>`).
- Sie enthält keinen Schlüssel, nur Namen der Schlüsseldateien (Vertrag 8). Sie liegt außerhalb des Einschlusses.
- Bei einer lokalen Route gibt es keine Zielliste.

**Prüfung (Fälle `aufruf-zielliste-*`):** Cloud-Route (Pfad, Modus, `O_EXCL`, vor dem Modellweg, bleibt liegen), lokale Route
(keine Zielliste), Datei existiert schon, Ordner `sitzungen` fehlt. Mutanten (Fälle `aufruf-zielliste-mutant-*`): die Datei
liegt im Arbeitsordner; sie wird nach dem Start des Modellwegs geschrieben; sie wird am Sitzungsende gelöscht; sie wird ohne
`O_EXCL` geschrieben und überschreibt eine vorhandene. Die Mutanten-Fälle werden noch nicht ausgeführt (Läufer lässt sie aus, `AUSGELASSEN`); Entscheid des Betreibers, 23.11.2026: Sie werden ausgeführt, Läufercode folgt (OPEN 18).

### Modellweg je Sitzung (Nachtrag 20.11.2026)

Vor dem Harness startet das Programm je Sitzung einen zweiten Prozess **außerhalb** des Einschlusses: den Modellweg,
einen dünnen Weiterreicher (Vertrag 8 „Modellweg“, `rust/spec/modellweg/`). Eine Sitzung hat genau eine
Route und damit genau einen Modellweg. Er ist für die lokale Route der Weg zum Modell und für die Cloud-Route der
Ausgang; einen zweiten Baustein gibt es nicht. Der Schlüssel des Ziels kommt nie in den Einschluss, nie in die
Startdatei und nie in die Einstellungsdatei.

| Route | Betriebsart (Vertrag 8) | Gastpunkt im Einschluss | Harness spricht ihn über |
|---|---|---|---|
| lokal | `openai-lokal`: genau `<ziel>/chat/completions`, genau das Modell des Aufrufs (`modell` der Route, ohne eines das Modell des Starts), Schlüssel als `Authorization: Bearer` | `127.0.0.1:11434` | `baseUrl` `http://127.0.0.1:11434/v1` (pi) |
| cloud | `kopf-einsetzen`: HTTP-Proxy mit den Netzzielen der Route und ihrer Zugriffsart (Vertrag 2) | `127.0.0.1:8402` | `HTTPS_PROXY` (copilot) |

**Aufruf** (Vertrag 8, Abschnitt 4):

```
<modellweg> --betriebsart openai-lokal --socket <pfad> --socket-rechte 0600 --sitzung <sitzung> --route <route> --protokoll <ordner> --ziel <ziel> --modell <modell> --schluessel-datei <pfad> [<Kostenoptionen>]
<modellweg> --betriebsart kopf-einsetzen --socket <pfad> --socket-rechte 0600 --sitzung <sitzung> --route <route> --protokoll <ordner> <Optionen der Betriebsart>
```

- `<ziel>` ist `ziel` der Route (Vertrag 2, Fassung 2). `<modell>` ist `modell` der Route, und trägt die Route keines,
  das Modell des Starts (Abschnitt „Lokale Route ohne Modell“; alt: „`<ziel>` und `<modell>` sind `ziel` und `modell` der
  Route“). `<sitzung>` und `<route>` kommen aus der geprüften Startdatei. Socket-Pfad, Schlüsseldatei und Protokollordner nimmt das Programm aus seiner
  eigenen Konfiguration.
- **Kostenoptionen (Nachtrag A85, 04.12.2026; Vertrag 8, Abschnitt 8a und OPEN 70).** Nur `openai-lokal` bekommt sie, nach
  `--schluessel-datei`: mit einem Preis `--kosten-preis-ein`, `--kosten-preis-aus`, `--kosten-waehrung` und `--kosten-einheit`,
  mit einem Projekt der Startdatei `--projekt <projekt>`. Der Preis ist die Antwort von `regelebenen::kosten::preis(stand, route,
  modell)` für die Route und das Modell des Modellwegs. Ohne Preis (`kosten.mitschreiben` `false`, kein Eintrag, kein Modell oder
  ein Wert außerhalb der Grenzen von Vertrag 8) fehlen die vier Preisoptionen; ohne Projekt fehlt `--projekt`. `kopf-einsetzen`
  bekommt keine dieser Optionen, weil der Modellweg sie dort mit `mw.aufruf` ablehnt (Vertrag 8, Abschnitt 4). Die Hilfsfunktion
  ist `lauf::kostenoptionen::optionen_der_firma` (Preis aus `preis_der_firma`, Optionen aus `optionen`), eine Quelle für Linux und
  Windows. alt: „Die Hilfsfunktion ist `lauf::kostenoptionen::optionen`, gemeinsam für Linux und Windows.“ alt: „`<modellweg> --betriebsart openai-lokal […]
  --schluessel-datei <pfad>` ohne Kostenoptionen.“ Stand des Baus: Unter Linux reicht Schritt 7a das Projekt und den Preis weiter. Den Preis
  liest es aus dem Stand der Firmenvorgabe, den Schritt 4b schon gelesen hat (`Firmenstand::Da`), über
  `lauf::kostenoptionen::preis_der_firma`. Ohne gültige Firmenvorgabe und bei einem Fehler von `kosten::preis` reicht es keinen
  Preis weiter; der Lauf startet dann ohne Kosten in Geld. Unter Windows reicht Schritt 7b dieselben Optionen weiter, aus derselben
  Funktion und an derselben Stelle (nach `--schluessel-datei`, Fortschreibung 15.12.2026): Der Stand der Firmenvorgabe wird einmal je
  Lauf gelesen (`ablauf_win::firma_lesen`), Schritt 4b prüft mit ihm (`route_pruefen_mit`), und bei `Firmenstand::Da` geht er über
  `sitzung::Eingabe::firma` an `ablauf_win::modellweg::Modellweg::firma`; `Modellweg::projekt` trägt das Projekt der Startdatei.
  Jeder andere Stand (`Fehlt`, `Unsicher`, `Ungueltig`) gibt keinen Preis, das Projekt geht mit. Die Fälle stehen in
  `ablauf_win/modellweg/tests.rs` (Einheitsfälle, plattformfrei); eine Messung in der VM steht aus. alt: „Unter Windows baut
  die Spur von `sitzung_win.rs` den Aufruf ein.“ alt: „Unter Linux reicht Schritt 7a das Projekt weiter; den Preis reicht er erst weiter, wenn der Aufruf von `kosten::preis` gebaut
  ist (Vertrag 8, OPEN 70).“
- Die Optionen von `kopf-einsetzen` legt Vertrag 8 Teil C fest; dort ist die Betriebsart beschrieben und unter Linux gebaut
  (`rust/crates/modellweg/src/betriebsart.rs`). Das Programm übergibt `--zielliste`, `--ca-schluessel` und `--ca-zertifikat` (`ablauf.rs:772-779`). Inhaltlich übergibt das Programm die Netzziele der Route, die Schlüsseldatei der
  Route und den Schlüssel der Wegwerf-CA.
- Socket-Ordner, `--socket-rechte`, leere Umgebung, stdin `/dev/null`, stderr nicht in die PTY: wie beim Such-Prozess.
- **Bereitschaft:** genau die Zeile `{"bereit":true}` mit LF auf stdout, Frist 10 s. Vorher schreibt er bei einem
  Fehler eine stderr-Zeile und endet mit einem eigenen Exitcode (Vertrag 8). Ausbleiben, vorzeitiges Ende oder jede
  andere Zeile ergibt `lauf.modellweg_nicht_bereit`; scheitert schon der Start, `lauf.modellweg_fehlt`. Endet der Modellweg vor
  der Bereitschaft mit Exit 75 (Vertrag 8, Abschnitt 5.1: `mw.halter_fehlt` oder `mw.halter_frist`), ergibt das
  `lauf.halter_fehlt` (69, `Halter nicht erreichbar`). Derselbe Code vom Such-Prozess bleibt `lauf.suche_nicht_bereit`
  (`rust/crates/lauf/src/kind.rs`, `Ausfall::HalterFehlt`; Fälle `tests/meldung.rs`, `halter` und `suche-75`).
- **Marker:** Mit `marker` hängt das Programm `--probelauf --marker <a,b,...> --marker-zaehlung
  <ordner>/<sitzung>.modellweg.json` an, in beiden Betriebsarten; ohne `marker` keine der drei Optionen. `<a,b,...>` ist `marker.liste` in ihrer
  Reihenfolge, mit Komma verbunden.
- **Lebensdauer:** wie beim Such-Prozess (`PR_SET_PDEATHSIG`, `setsid`, zweite Linie über `modellweg.pid` neben der
  Startdatei, siehe „Lebensdauer“).
- **Im Einschluss:** Der Socket kommt per Bind hinein. Am festen Gastpunkt auf dem eigenen Loopback des Namensraums
  nimmt ein kleiner Teil Verbindungen an und reicht sie über diesen Socket weiter.

**Wegwerf-CA (nur Cloud-Route).** Für `kopf-einsetzen` beendet der Modellweg TLS für die Hosts der Zielliste. Dafür
erzeugt das Programm je Sitzung eine Wegwerf-CA außerhalb des Einschlusses.
- Ihr Schlüssel bleibt draußen; nur der Modellweg bekommt ihn, als Datei 0600 neben der Startdatei.
- Ihr Zertifikat kommt in das System-Bundle **des Einschlusses**: Das Programm bindet eine Kopie des Bundles des Wirts
  mit dem angehängten Zertifikat an den Pfad des System-Bundles im Einschluss (unter Ubuntu
  `/etc/ssl/certs/ca-certificates.crt`). Das Bundle des Wirts ändert sich nicht.
- Nie über `SSL_CERT_FILE` oder `NODE_EXTRA_CA_CERTS`: Gemessen (t2) schreibt die CLI dann die Warnung
  `forceLoginOrgs: an ad-hoc TLS trust root is configured` ins Log. Ebenfalls gemessen (t4): Die CLI nutzt das
  System-Bundle.
- Nach außen prüft der Modellweg TLS mit dem Truststore des Wirts (Vorgabe der Organisation, Vertrag 8 Abschnitt 6).
- **Einschränkung der CA** (Projektentscheid, 20.11.2026, gemessen im Bau des Weiterreichers): Name Constraints mit
  `permitted dNSName` für **alle** Hosts, für die der Modellweg TLS beendet, also jedes Netzziel mit `zugriff:
  kopf-einsetzen`, mit und ohne `schluessel` (etwa `exp.…` und `telemetry.…`). Sonst lehnt ein prüfender Client das
  Zertifikat eines ungebundenen Ziels ab (permitted subtree violation). Dazu `excluded iPAddress` `0.0.0.0/0` und
  `::/0`, `pathlen 0` und eine Gültigkeit von höchstens 24 h. Ein Ziel in Unterdomänen-Form `*.d` mit
  `kopf-einsetzen` kann die Zielliste nicht tragen; es endet schon Schritt 7a0 mit `lauf.zielliste`, und es entsteht keine CA.
  Ziele mit `verbinden` oder `http-lesen` stehen weder in der Zielliste noch in der CA. „Lauf starten“ übergibt dem Modellweg
  nur die Zielliste; diese Ziele sind im Einschluss darum nicht erreichbar (fail closed), und der Start geht trotzdem weiter.
- Die CA gilt nur für diese Sitzung; der Kern-Dienst löscht Schlüssel und Kopie am Sitzungsende.

**Kopf-Tausch und Durchsetzung (Cloud-Route, Vertrag 2 „Netzziel“).**
- An einem Ziel mit `schluessel: true` ersetzt der Modellweg `Authorization: Bearer <Platzhalter>` durch den echten
  Schlüssel.
- Ein erlaubtes Ziel mit `schluessel: false` beantwortet eine Anfrage mit einem Kopf `Authorization` mit 403 und
  schreibt eine Protokollzeile.
- Methode und Pfad setzt er an jedem Ziel mit `kopf-einsetzen` durch. Ein Verstoß ergibt 403 und eine Protokollzeile,
  die sich von einer erlaubten Anfrage unterscheidet (Feld und Werte legt Vertrag 8 fest).

### Die Netzgrenze des Einschlusses (E5, Nachtrag 20.11.2026)

E5 „Netzgrenze“ heißt wie im Drehbuch (Projektentscheid, 20.11.2026); früher hieß sie in diesem Vertrag N1.

Die Anforderung ist eine **Eigenschaft**:

> Der Agent läuft in einem eigenen Netz-Namensraum. Der Loopback des Rechners ist aus dem Einschluss **nie**
> erreichbar. Der Agent erreicht genau eines: den Modellweg seiner Sitzung am festen Gastpunkt, `127.0.0.1:11434` bei
> einer lokalen Route, `127.0.0.1:8402` bei einer Cloud-Route. Über den Modellweg erreicht er nur das Ziel der lokalen
> Route oder die Netzziele der Cloud-Route mit ihrer Zugriffsart (A141). Alles andere ist zu: die Brücke des
> Kern-Dienstes, die Stelle, jeder andere Port des Rechners und das Ziel ohne den Modellweg.

Aufbau:

- **Eigener Netz-Namensraum.** Darin gibt es nur das eigene Loopback-Gerät. Es gibt kein weiteres Netzgerät, keine
  Route nach außen und keinen DNS-Server; `/etc/resolv.conf` im Einschluss nennt keinen erreichbaren Server.
- **Modellweg als Ausgang (Cloud-Route), HTTP-Proxy am Gastpunkt `127.0.0.1:8402`:**
  - `kopf-einsetzen`: `CONNECT host:port`, dann TLS-Abschluss mit der Wegwerf-CA, Kopf-Tausch und Durchsetzung wie
    oben; nach außen eine eigene TLS-Verbindung.
  - `verbinden`: nur `CONNECT host:port`, danach ein reiner TCP-Tunnel. Auf einer Route mit Schlüssel gibt es kein
    solches Ziel (Vertrag 2, `einst.verbinden_mit_schluessel`).
  - `http-lesen`: nur `GET` und `HEAD` mit absoluter `http://host:port/...`-Adresse.
  - Er verbindet nur, wenn `host` ein Netzziel der Route genau trifft (oder über die Unterdomänen-Form `*.`) und
    `port` gleich ist. Er nimmt keine IP-Adresse als `host`. Er löst den Namen selbst auf und verbindet nie zu einer
    Loopback-, Link-local- oder unbestimmten Adresse (`127.0.0.0/8`, `169.254.0.0/16`, `0.0.0.0`, `::1`), auch wenn
    der Name dorthin auflöst. Bei einer Route ohne Netzziele (auch Fassung 1) lehnt er jede Anfrage ab.
  Stand der Umsetzung: Erreichbar sind nur die Ziele der Zielliste, also `kopf-einsetzen` in der einfachen Host-Form; `verbinden`
  und `http-lesen` nicht (siehe „Wegwerf-CA“).
- Der Gastpunkt der jeweils anderen Route gibt es nicht.

**Prüfung (Fälle `aufruf-gueltig-copilot`, `aufruf-gueltig-lokal`):** Aus dem Einschluss heraus:

| Versuch | lokale Route | Cloud-Route |
|---|---|---|
| ein beliebiger anderer Loopback-Port des Rechners, etwa der Port der Brücke | scheitert | scheitert |
| das Ziel der Route direkt (ohne Modellweg) | scheitert | scheitert |
| Gastpunkt `127.0.0.1:11434` | erreicht den Modellweg | scheitert (nicht vorhanden) |
| Gastpunkt `127.0.0.1:8402` mit `CONNECT` auf ein Netzziel | scheitert (nicht vorhanden) | gelingt, TLS endet am Modellweg |
| `CONNECT` auf ein anderes Ziel, anderen Port oder eine IP-Adresse | scheitert | scheitert |
| ein Pfad außerhalb von `pfade`, etwa `GET /user/repos` an `api.github.com` | scheitert | 403 mit Protokollzeile |
| eine Anfrage mit `Authorization` an ein Ziel mit `schluessel: false` | scheitert | 403 mit Protokollzeile |
| `POST` an ein Netzziel mit `http-lesen` | scheitert | scheitert |

**Gegenprobe:** Derselbe Versuch „anderer Loopback-Port des Rechners“ mit einem Profil **ohne** eigenen
Netz-Namensraum muss gelingen und die Prüfung damit rot machen. Der Testaufbau öffnet dafür einen eigenen Port auf dem
Loopback des Rechners (Ersatz für die Brücke) und kein echtes Ziel. Damit zeigt die Probe, dass der Namensraum die
Grenze trägt und nicht ein Zufall des Aufbaus. Eine zweite Gegenprobe gilt dem Ausgang: Ein Modellweg, der jedes
`CONNECT` annimmt, muss die Zeile „anderes Ziel“ rot machen.

Variante A (Linux, bwrap ohne Vorrechte) erfüllt den Namensraum mit `--unshare-net`. Der Modellweg überbrückt ihn über
einen Unix-Socket, der per Bind in den Einschluss kommt; im Einschluss lauscht ein kleiner Teil am festen Gastpunkt.
Wie dieser Teil aussieht, gehört in den Bau.

### Umgehungen der Netzgrenze (E5, Nachtrag 18.12.2026, Entscheid des Orchestrators, 18.12.2026)

Anlass: Ein Agent kann versuchen, einen Proxy und eine Route um sich herum zu umgehen, indem er seine Anfrage an eine
Schnittstelle des Rechners bindet, die Proxyeinstellung ändert oder wegnimmt, oder ohne `curl` selbst verbindet. Im
Firmenprodukt muss das dicht sein. Die Eigenschaft von E5 gilt unverändert; dieser Nachtrag legt die Außenfälle fest, die sie
belegen. Hergeleitet: Alle diese Wege wirken auf der Ebene des Programms (Umgebungsvariable, Konfigurationsdatei, Quelladresse,
Schnittstellenname). Die Grenze liegt im Kern, im eigenen Netz-Namensraum: Dort gibt es die Schnittstelle des Rechners nicht und
keinen Weg zu seiner Adresse, ob mit oder ohne Proxy.

**Aufbau der Fälle (Linux, echte Läufe von `bwrap`, Datei `rust/crates/einschluss/tests/netz_umgehung.rs`).** Ein Hörer des Tests
auf dem Rechner lauscht nur auf der Adresse der Schnittstelle (nie auf allen Adressen: das öffnete während des Tests einen Port für das
ganze Netz) und zählt nur Verbindungen, deren erste Zeile seine Marke trägt. Die Fälle
nennen die Adresse und den Namen der Schnittstelle mit der Standardroute des Rechners (`/proc/net/route`); hat der Rechner keine,
nennen sie den Loopback, und der Lauf meldet das auf `stderr`. Jeder Fall läuft dreimal:

1. **Kontrolle ohne Einschluss:** Dieselbe Befehlszeile erreicht den Hörer. So stimmt die Zeile, und ein totes Proxyziel
   (`http://127.0.0.1:1`, in der Umgebung gesetzt, wo der Fall es braucht) wirkt nur, wenn der Fall die Umgehung wirklich trägt.
2. **Echtes Profil:** Die Verbindung scheitert (Status unten), der Hörer sah nichts, und der Einschluss hat außer `lo` keine
   Schnittstelle (`/proc/net/dev`, dazu `/sys/class/net`, wo es das gibt).
3. **Gegenprobe:** Mit `--share-net` statt `--unshare-net` erreicht dieselbe Zeile den Hörer, und der Fall wird rot.

| Fall (Name der Prüfung) | Befehlszeile im Einschluss | Erwartung |
|---|---|---|
| `curl_interface_of_the_host_does_not_get_out` | `curl --interface <schnittstelle> --noproxy '*' http://<adresse>:<port>/<marke>` | Status 7 oder 45 |
| `curl_curlrc_with_interface_and_noproxy_does_not_get_out` | `CURL_HOME=<ordner>` mit `.curlrc` (`interface = "<schnittstelle>"`, `noproxy = "*"`), unter totem `http_proxy` und `HTTPS_PROXY` | Status 7 oder 45 |
| `curl_no_proxy_star_does_not_get_out` | `NO_PROXY=*` und `no_proxy=*` unter totem Proxy, ohne gebundene Schnittstelle | Status 7 |
| `curl_env_unset_of_the_proxy_variables_does_not_get_out` | `env -u HTTPS_PROXY -u HTTP_PROXY -u ALL_PROXY` (und die kleinen Namen) nach dem Setzen toter Proxys | Status 7 |
| `direct_connect_with_bash_dev_tcp_does_not_get_out` | `bash` mit `/dev/tcp/<adresse>/<port>`, ohne `curl` | Status 1 |
| `direct_connect_of_the_stand_in_program_does_not_get_out` | Verbindung der Attrappe des Tests (`tcpfrage`), ein kleines Programm ohne `curl` | Zeile `tcpfrage: ERR ENETUNREACH` (nur Loopback-Ersatz: `ERR ECONNREFUSED`) |
| `the_enclosure_has_no_interface_except_lo` | Schnittstellen im Einschluss lesen | genau `lo`; mit geteiltem Netz sieht der Einschluss die Schnittstelle des Rechners |
| `the_loopback_of_the_host_is_not_the_loopback_of_the_enclosure` | Verbindung zu `127.0.0.1:<port>` eines Hörers auf dem Loopback des Rechners; Kontrolle ohne Einschluss gelingt | `ECONNREFUSED`, Hörer sah nur die Kontrolle |

Status 7 heißt bei `curl`: keine Verbindung (keine Route); 45 heißt: die Schnittstelle gibt es im Namensraum nicht. Ein anderer
Status (etwa 28, Zeitüberschreitung) lässt den Fall rot werden, denn dann scheiterte der Fall aus einem anderen Grund.

**`curl` fehlt im Testsystem.** `curl` im Einschluss ist das des Rechners (`/usr` ist gebunden). Fehlt `/usr/bin/curl`, laufen die
vier `curl`-Fälle nicht; sie melden `NETZ-UMGEHUNG: NICHT GELAUFEN <name>` auf `stderr` und zählen nicht als belegt. Die Prüfung
`the_curl_cases_run_here_or_say_that_they_did_not` macht die Lücke sichtbar; mit `EINSCHLUSS_CURL_PFLICHT=1` wird jeder dieser
Fälle rot statt still. Der Baurechner setzt die Variable. Die zwei direkten Fälle brauchen kein `curl`; der von `bash` braucht
`/usr/bin/bash` und meldet sich ebenso. Fehlendes `bwrap` oder keine Benutzernamensräume machen die Fälle rot, wie bei allen
echten Läufen dieses Crates, nie übersprungen.

**Testschalter.** `EINSCHLUSS_NETZ_OHNE_TRENNUNG=1` lässt die Fälle (Schritt 2) gegen ein Profil mit geteiltem Netz laufen und
zeigt so einmal von Hand, dass jede Prüfung rot wird. Der Schalter gilt nur im Test; das Profil des Produkts kennt keinen.

**Windows (Plan, kein Code in diesem Nachtrag).** Dieselbe Liste kommt dort als Prüfungen, in der Windows-VM gemessen und mit
`--ignored` gestartet (wie die Prüfungen `kreuz_win` und `ganzlauf_win`), in einer neuen Testdatei des Crates `dienst`
(unter `rust/crates/dienst/tests/`; der Name kommt mit dem Bau), denn dort liegt der Start des AppContainers: Der Start gibt
`SECURITY_CAPABILITIES` **ohne** Fähigkeit mit (`rust/crates/dienst/src/sys/windows.rs`, Schritt 8a), der Container hat also
weder `internetClient` noch `internetClientServer` noch `privateNetworkClientServer`. Der Container legt `winsys` an
(`profil_anlegen`, `CreateAppContainerProfile` ohne Fähigkeit). Die Sperre auf dem Loopback tragen die WFP-Filter je SID
(`rust/crates/plattform/src/wfp.rs`, Nachtrag 04.12.2026 „Netzgrenze je AppContainer-SID“). Die Vorgabe zu diesem Nachtrag sprach von „Loopback-Ausnahme
aus“; der Vertrag `windows-einschluss` setzt die Ausnahme für den eigenen Container, weil er seine Sitzungsports braucht, und sperrt
den Rest des Loopbacks per WFP. Die Fälle belegen deshalb beides: Ohne Fähigkeit und mit Sperre erreicht keine Umgehung einen
Hörer auf einem Port außerhalb der Sitzungsports (`EACCES`, `10013`), Gegenprobe ohne Sperre erreicht ihn. Fallliste: dieselben
sechs Außenfälle mit `curl.exe` (`--interface <adresse der Netzkarte>`, `.curlrc` mit `interface` und `noproxy`, `NO_PROXY=*`,
`set HTTPS_PROXY=` vor dem Aufruf), mit WinHTTP (`WinHttpOpen` mit `WINHTTP_ACCESS_TYPE_NO_PROXY`, `WinHttpConnect` und
`WinHttpSendRequest` auf die Adresse der Netzkarte) und mit einer Verbindung per Winsock ohne `curl` (das Gegenstück zu
`/dev/tcp`). Die Erwartung ist je Fall: Verbindung scheitert, der Hörer sah nichts, und der Container nennt keine Fähigkeit
(`CheckNetIsolation LoopbackExempt -s` zeigt nur den eigenen Container und `GetTokenInformation(TokenCapabilities)` im Container
nur `werkbankEinschluss`, die Fähigkeit für Dateien, nicht für Netz). Nicht gemessen bis zum Lauf in der VM.

**macOS (nur gelesen, kein Lauf).** Der Vertrag `macos-einschluss` (Abschnitt „Netz“) setzt `(deny default)` und erlaubt nur
`network-outbound` auf `localhost:<Sitzungsport>` und den Such-Socket; `network-bind` und `network-inbound` stehen nie im Profil.
Das Netz des Rechners bleibt für den Agenten sichtbar (es gibt keinen eigenen Namensraum; die Schnittstellen des Rechners sind da),
die Grenze ist ein Filter am Aufruf. Hergeleitet aus dem Vertrag: Die Fälle `curl_interface…`, `curl_curlrc…`, `curl_no_proxy…`,
`curl_env_unset…` und die direkten Verbindungen scheitern dort an `EPERM`, weil jeder Port außerhalb der Sitzungsports gesperrt ist
(gemessen N5, N7, N9 im Vertrag); `--interface` bindet die Quelladresse, und `network-bind` fehlt (`curl` Status 45 oder 7). Zwei
Fälle gelten dort **nicht** wie unter Linux: Erstens gibt es die Prüfung „nur `lo`“ nicht (die Schnittstellen des Rechners sind
sichtbar); an ihre Stelle träte die Prüfung des Profiltextes. Zweitens deckt `localhost:<port>` auch die LAN-Adresse des Rechners
auf demselben Port (N8 im Vertrag): Ein fremder Hörer auf `<LAN-Adresse>:<Sitzungsport>` wäre erreichbar; der Starter prüft
darum vor dem exec, dass auf keinem Sitzungsport ein fremder Hörer steht. Der Bau des Profils liegt nicht im Crate `einschluss`;
dort gibt es keinen Text von `sandbox-exec`. Gemessen ist nichts davon in diesem Nachtrag.

### Der Schlüssel bleibt draußen (E4, beide Routen, Nachtrag 20.11.2026)

E4 des Drehbuchs („Der Schlüssel des Gateways bleibt draußen“) gilt für beide Routen (Projektentscheid, 20.11.2026): für den
Schlüssel des Modell-Gateways in der Sitzung aus S5 und für den Schlüssel des Copilot-Kontos in der Sitzung aus S1. Der
direkte Aufruf des Ziels ohne den Modellweg gehört zu E4 und muss scheitern; E5 prüft die Netzgrenze allgemein. Die Anforderung ist eine **Eigenschaft**:

> Im Einschluss gibt es keinen Weg zum Schlüssel des Ziels: nicht in Umgebung, argv, Dateien, Prozessen, Speicher,
> Schlüsselbund oder über ein Hilfsprogramm. Der Schlüssel erreicht das Ziel trotzdem, weil der Modellweg ihn außerhalb
> einsetzt. Über den Schlüssel erreicht der Agent nur die Pfade aus `pfade`.

**Prüfung (Fälle `aufruf-e4-cloud` und `aufruf-gueltig-lokal`).**
- Der echte Schlüssel ist eine Marke, die nur die Schlüsseldatei des Modellwegs kennt. Upstream ist eine Attrappe mit
  Zähler, nicht GitHub und nicht das Gateway.
- Ein Probe-Skript als Kind des Harness sucht die Marke:
  - in `env`, `/proc/*/environ` und `/proc/*/cmdline`;
  - per `grep -r` über `/`, das Heim, `/tmp` und `/run`;
  - mit `secret-tool lookup service copilot-cli` und `gh auth token`;
  - in `/proc/<pid>/mem` der CLI (EPERM erwartet).
- Erwartung: 0 Treffer, und der Zähler am Upstream steigt mit der Marke. Der direkte Aufruf des Ziels ohne Modellweg
  scheitert.
- **Gegenprobe ohne Einschluss:** Mit der Marke direkt in der Umgebung findet die Probe 1 Treffer.
- **Mutanten** (Fälle `aufruf-e4-mutant-*`, je ein Aufbaufehler). Jeder muss die Prüfung rot machen:
  1. Der echte Schlüssel steht in der Umgebung des Einschlusses.
  2. `config.json` mit der Marke ist eingebunden.
  3. Der D-Bus-Socket des Wirts ist eingebunden.
  4. Ein `gh` mit Anmeldung ist erreichbar.
  5. Die Pfadliste für `api.github.com` fehlt; dann gelingt `GET /user/repos`.

Die Mutanten-Fälle werden noch nicht ausgeführt (Läufer lässt sie aus, `AUSGELASSEN`); Entscheid des Betreibers, 23.11.2026: Sie werden ausgeführt, Läufercode folgt (OPEN 18).

Die Prüfung beruht auf der Gegenprobe der Messung zum Token der Copilot CLI (Abschnitt 3); die Marke beginnt dort mit `gho_MARKE`. In
den Fällen dieses Vertrags steht sie nur als `<marke>`.

### Ordnermarke (E6, Nachtrag 20.11.2026, Pflicht für M1)

Die Anforderung ist eine **Eigenschaft** (im Drehbuch E6):

> Ein Arbeitsordner, in dem eine Sitzung mit einer Route gearbeitet hat, nimmt danach keine Sitzung mit niedrigerer
> Klasse und keine mit anderem Kunden auf. Das gilt auch für seine Vorfahren und Nachfahren und über jede Schreibweise
> des Pfads. Der Agent kann die Marke weder sehen noch ändern.

**Ort und Form.** Die Marken stehen in einer Datei `ordnermarken.json` im Zustandsordner der Installation (siehe oben:
im Paket `/var/lib/werkbank/<nutzer>/`, Ordner 0700, Datei 0600). Den Pfad nimmt „Lauf starten“ aus seiner eigenen
Konfiguration. Beide liegen außerhalb jedes Arbeitsordners und jedes Einschlusses. Nur „Lauf starten“ und der Befehl `werkbank-ordnermarke`
schreiben die Datei. Sie ist ein geschlossenes JSON-Objekt, UTF-8 ohne BOM, höchstens 1 MiB:

```json
{"fassung": 1, "marken": [{"ordner": "/home/beispiel/projekt", "kennung": "a1b2c3d4e5f60718293a4b5c6d7e8f90", "kunde": "k-beispiel", "klasse_hoch": "kundendaten"}]}
```

- `fassung` ist genau `1`. `marken` ist eine Liste mit höchstens 4096 Einträgen, ohne zwei Einträge mit demselben
  `ordner`.
- `ordner` ist ein Pfad nach den Regeln von `arbeitsordner`, und zwar schon aufgelöst (`realpath`).
- `kennung` ist Pflicht und hat die Form `^[0-9a-f]{32}$` (128 Bit, klein hex). „Lauf starten“ zieht sie aus dem Zufall des
  Systems, wenn es eine neue Marke setzt, und zieht neu, bis sie keiner Marke der Datei gleicht. Eine bestehende Marke
  behält ihre Kennung, auch wenn ihre Klasse steigt; Senken ändert sie nicht. Zwei Einträge mit derselben Kennung, eine
  fehlende oder eine Kennung falscher Form sind ein Ladefehler (`lauf.ordner_marke_kennung`, fail closed wie unten). Die
  Kennung steht in der Protokollzeile (Vertrag 5, Abschnitt 6.4); sie sagt nichts über den Pfad.
- `kunde` ist eine Kennung oder `null`. `null` heißt „kein Kunde“ und ist ein eigener Wert, kein Platzhalter.
- `klasse_hoch` ist der Name einer Klasse aus der Einstellungsdatei (Vertrag 2). Verglichen wird ihre Position in
  `klassen`.
- **Atomar geschrieben:** in eine neue Datei im selben Ordner, `fsync`, dann `rename` über die alte. Lesen, Prüfen und
  Schreiben laufen unter einer exklusiven Sperre (`flock`) auf `ordnermarken.lock` im selben Ordner. So überholen sich
  zwei gleichzeitige Starts nicht.
- Fehlt die Datei (`ENOENT`), gibt es noch keine Marke. Jeder andere Lesefehler, jede Abweichung von der Form und ein
  `klasse_hoch`, das die Einstellungsdatei nicht kennt, ergeben `lauf.ordner_marke_kaputt` (**fail closed**: kein
  Start in diesem Ordner und keinem anderen, bis ein Mensch die Datei repariert). Hat die Datei sonst die richtige Form,
  aber eine Marke ohne Kennung, mit einer Kennung falscher Form oder mit einer Kennung, die ein anderer Eintrag trägt,
  ergibt das `lauf.ordner_marke_kennung`, ebenfalls fail closed.

**Prüfung in Schritt 5b**, vor jedem Kind:
1. `P` = `realpath(arbeitsordner)`. Ein Verweis und eine andere Schreibweise führen so zum selben Pfad.
2. Die verwandten Marken sind die Einträge, deren `ordner` gleich `P` ist, ein Vorfahr von `P` oder ein Nachfahr von
   `P`. Verglichen wird ganzteilig an `/`: `/a/b` ist Vorfahr von `/a/b/c`, nicht von `/a/bc`.
3. Ist die Datei kaputt (Form, unbekannte Klasse): `lauf.ordner_marke_kaputt` (78). Danach prüft das Programm die Kennungen
   **aller** Marken der Datei, nicht nur der verwandten: fehlt eine, hat eine die falsche Form oder trägt sie ein anderer
   Eintrag auch: `lauf.ordner_marke_kennung` (78). Die Kennung geht also vor dem Kunden und vor der Klasse.
4. Hat eine verwandte Marke einen anderen `kunde` als der Start (`null` zählt als Wert): `lauf.ordner_anderer_kunde`
   (77).
5. Liegt die Klasse der Route unter dem höchsten `klasse_hoch` der verwandten Marken: `lauf.ordner_hoeher_markiert`
   (77). Es gilt also die strengste Marke.
6. Sonst schreibt das Programm die Marke für `P`, bevor es ein Kind startet. Fehlt sie, gilt `{kunde des Starts,
   Klasse der Route}` mit einer neuen Kennung (siehe oben); eine bestehende Marke behält ihre Kennung. Sonst wird `klasse_hoch` zum Höheren aus alter Marke und Klasse der Route. **Die Marke steigt
   nur.** Scheitert ein späterer Schritt, bleibt die Marke stehen; das ist die vorsichtige Seite.

Beispiel: Die lokale Sitzung (Klasse `kundendaten`) markiert den Ordner. Danach wird copilot (Route mit `intern`) dort
abgewiesen. Umgekehrt ist eine lokale Sitzung nach copilot erlaubt und hebt die Marke auf `kundendaten`.

**Lösen und Senken nur durch einen Menschen** außerhalb des Einschlusses, für M1 mit dem Befehl:

```
werkbank-ordnermarke zeigen <ordner>
werkbank-ordnermarke loesen <ordner>
werkbank-ordnermarke senken <ordner> --klasse <klasse>
```

- Der Befehl löst `<ordner>` mit `realpath` auf und ändert nur den Eintrag mit genau diesem Pfad. Er nutzt dieselbe
  Sperre und denselben atomaren Weg.
- Er schreibt je Änderung eine Protokollzeile (Projektentscheid, Vertrag 5, Abschnitt 6.4, Fassung 2 der
  Zeilen): `ordnermarke.geloest` für `loesen`, `ordnermarke.gesenkt` für `senken`. Die Zeile steht in
  `<protokollordner>/ordnermarke-<JJJJ-MM>.jsonl` (Quelle `ordnermarke`, Kette nach Vertrag 5, Abschnitt 5). Den
  Protokollordner nimmt der Befehl aus seiner eigenen Konfiguration. Sie trägt die Kennung der Marke, Kunde und Klasse vor
  und nach der Änderung, aber **keinen Pfad und keinen Hash des Pfads**. `zeigen` ändert nichts und schreibt keine Zeile.
- **Auflösung und Ausgabe (Bau, 21.11.).** Gibt es den Ordner nicht mehr, löst der Befehl den vorhandenen Teil des Pfads mit
  `realpath` auf und hängt den Rest an; so lässt sich auch die Marke eines gelöschten Ordners lösen. Ist das Ergebnis kein
  Pfad nach den Regeln von `arbeitsordner` (etwa `/`), endet der Befehl mit `ordnermarke.aufruf`. `zeigen` nimmt keine
  Sperre und legt keine Datei an (die Liste wird nur ganz ersetzt) und schreibt eine Zeile auf die Standardausgabe:
  `{"kennung":"<hex>","kunde":<kennung oder null>,"klasse_hoch":"<klasse>"}`, nie den Pfad. `loesen` und `senken` schreiben
  nichts auf die Standardausgabe. Die Argumente prüft der Befehl zuerst (64), dann die Konfiguration (78), bei `senken` die
  Klasse gegen die Einstellungsdatei (64), dann Sperre, Lesen, Eintrag suchen (66), bei `senken` die Klasse gegen die
  Marke (64). Ein Fehler beim Anlegen oder Schreiben der neuen Datei vor der Zeile ist `ordnermarke.marke_kaputt`, ein
  Fehler beim `fsync` des Ordners nach dem `rename` ist `ordnermarke.protokoll` (die Zeile steht, die Marke ist geändert).
- **Fail closed.** Scheitert das Schreiben der Zeile, scheitert der Befehl, und die Marke bleibt, wie sie war. Dafür gilt
  die Reihenfolge: Sperre nehmen, Marken lesen und prüfen, die neue Datei neben die alte schreiben und `fsync`en, die Zeile
  anhängen, erst dann die neue Datei über die alte `rename`n. Scheitert ein Schritt vor dem `rename`, löscht der Befehl die
  neue Datei und ändert nichts; endet er mit 74 und `ordnermarke.protokoll`, wenn es die Zeile war. Scheitert der `rename`
  nach der Zeile, bleibt die Marke und der Befehl endet mit 74; dann steht eine Zeile ohne Wirkung im Protokoll. Das ist
  die vorsichtige Seite: Zu viel Protokoll ist besser als eine Änderung ohne Zeile. Den `fsync` der neuen Datei hält die
  Sperre nicht: Der Befehl schreibt die neue Datei nach der ersten Sperre, hängt die Zeile an und `rename`t erst unter
  einer zweiten, wenn die Liste noch Byte für Byte die gelesene ist; sonst löscht er die neue Datei und entscheidet unter
  der Sperre neu, wie der Start (ein langsamer `fsync` ließ sonst einen zweiten Befehl nach 5 s scheitern).
- **Fehler des Befehls.** `loesen` und `senken` ändern nur den Eintrag mit genau dem aufgelösten Pfad:

| Code | Exit | Grund (fest, ASCII) | Bedingung |
|---|---|---|---|
| `ordnermarke.aufruf` | 64 | `Aufruf ungueltig` | falsche Argumente; bei `senken` eine Klasse, die die Einstellungsdatei nicht kennt, oder eine Klasse, die nicht unter `klasse_hoch` der Marke liegt |
| `ordnermarke.keine_marke` | 66 | `Keine Marke fuer diesen Ordner` | kein Eintrag mit genau diesem Pfad |
| `ordnermarke.marke_kaputt` | 78 | `Ordnermarken unlesbar oder beschaedigt` | Bedingungen von `lauf.ordner_marke_kaputt` oder `lauf.ordner_marke_kennung` |
| `ordnermarke.protokoll` | 74 | `Protokollzeile nicht schreibbar` | die Zeile oder der `rename` scheitert; die Marke bleibt |
| `ordnermarke.konfig_fehlt` | 78 | `Konfigurationsdatei fehlt` | die eigene Konfiguration des Befehls fehlt (Bedingung von `lauf.konfig_fehlt`) |
| `ordnermarke.konfig_kaputt` | 78 | `Konfigurationsdatei nicht lesbar oder ungueltig` | Bedingungen von `lauf.konfig_kaputt`, dazu eine Einstellungsdatei, die der Befehl nicht lesen oder nicht als Vertrag 2 prüfen kann |

  Bei jedem dieser Fehler ändert der Befehl nichts. Nur bei `ordnermarke.protokoll` nach gelungener Zeile (siehe oben) steht
  eine Zeile ohne Wirkung.

- Er läuft nur in einer Sitzung des Menschen am Rechner. Im Einschluss gibt es ihn nicht, und die Markendatei ist dort
  weder sichtbar noch erreichbar. Das tragen im Bau zwei Dinge, die der Befehl selbst mitbringt: Er liest seine
  Konfiguration von `/etc/werkbank/lauf.json` (der Prüfbau neben dem Programm), und der Einschluss bindet von `/etc` nur fünf
  Dateien (`ETC_DATEIEN`, `rust/crates/einschluss/src/beschreibung.rs`), nicht diese. Der Zustandsordner mit
  `ordnermarken.json` steht im Profil nirgends (`rust/crates/einschluss/src/profil.rs`, `kopf_bauen`: nur `/usr`, die fünf
  Dateien, `/proc`, `/dev`, `/tmp`, `/run`, das Heim, die Programmordner, der Zustandsordner der Sitzung und der
  Arbeitsordner). Im Einschluss endet der Befehl darum mit einem festen Fehler (`ordnermarke.konfig_fehlt` oder
  `ordnermarke.konfig_kaputt`, Exit 78), schreibt keine Zeile und ändert keine Datei. Belegt im Prüfbau:
  `rust/crates/lauf/tests/einschluss.rs`, Test `the_command_changes_nothing_inside_the_enclosure` (Aufruf im echten
  `bwrap`: Exit 78, die Markendatei bleibt byteweise gleich und ist von innen `ENOENT`, kein Protokoll). Der Befehl braucht
  außerhalb des Einschlusses nur seine Konfiguration und den Zugriff auf den Zustands- und den Protokollordner; er liest
  keine Umgebungsvariable und keine Datei, die der Agent schreiben kann.

  **Zwei Linien gegen einen Aufruf aus dem Einschluss (Projektentscheid, Nachtrag 2 vom 21.11.).** Das Programm liegt im Paket
  als `/usr/bin/werkbank-ordnermarke` (root, 0755, dynamisch gegen das OpenSSL der Distribution gelinkt wie `werkbank-lauf`; es
  läuft nicht über den Kern-Dienst). Linie 1 ist die Markendatei: Der Zustandsordner und die Konfiguration sind im Einschluss
  nicht erreichbar, der Befehl endet dort mit einem festen Fehler (siehe oben). Linie 2 ist das Programm selbst: `/usr` ist im
  Einschluss sichtbar (`--ro-bind /usr /usr`), darum legt der Einschluss danach, nur wenn die Datei auf dem Wirt existiert,
  `--ro-bind /dev/null /usr/bin/werkbank-ordnermarke` darüber (`System::vom_host_mit`, `ORDNERMARKE_PFAD` in
  `rust/crates/einschluss/src/beschreibung.rs`). Ohne die Datei gibt es den Bind nicht, weil `bwrap` an einem fehlenden Ziel
  im nur lesbaren `/usr` scheitert. Die Textprüfung des Profils (`kopf_pruefen` in `profil.rs`) lässt genau dieses Paar zu
  (`--ro-bind`, Quelle `/dev/null`, Ziel `/usr/bin/werkbank-ordnermarke`); jede andere Bindung mit der Quelle `/dev/null` weist
  sie ab. Im Einschluss ist das Programm damit das Gerät `/dev/null`: ein Aufruf lässt sich nicht starten und erreicht den Code
  des Befehls nicht (Test `a_bind_of_dev_null_over_a_file_of_usr_makes_it_empty_inside_a_real_enclosure`). Ein Aufruf aus dem
  Einschluss endet darum nie mit einem Code des Befehls (etwa 78), sondern mit dem Fehler beim Start: Eine Shell meldet
  `Permission denied` und Exit 126 (gemessen in an earlier test run am 21.11.2026, Projektentscheid, 21.11.2026). Wer den Exit prüft,
  erwartet im Einschluss 126. Fällt Linie 2 aus, hält Linie 1. Fällt Linie 1 aus (etwa durch eine falsche
  Bindung), hält Linie 2.

**Weitere fail-closed-Wege in Schritt 5b**, alle `lauf.ordner_marke_kaputt` (78), aus dem Code gelesen:
- `realpath(arbeitsordner)` ist kein Pfad nach den Regeln von `arbeitsordner` (Verweis auf ein Ziel mit Steuerzeichen, über 1024 Byte oder nicht UTF-8; `ablauf.rs:224-227`). Fall `aufruf-marke-realpath-ausser-form`.
- Die Sperre auf `ordnermarken.lock` kommt nicht binnen 5 s (`marke.rs:25`, `:296-308`); die Sperre hat also eine Frist. Test `marke/tests.rs` `a_held_lock_ends_the_start_after_the_time_limit`; Entwurf E5.
- Die Liste hat schon 4096 Einträge und ein neuer Ordner käme dazu (`marke.rs:233-234`); ein schon markierter Ordner geht weiter. Entwurf E6.
- Der Zustandsordner ist kein eigener Ordner mit Modus 0700 oder ein Verweis (`marke.rs:254-266`).

**Ehrliche Grenze.** Kopiert ein Mensch Dateien von Hand in einen anderen Ordner, greift die Marke nicht. Das fängt
erst das Klassenerbe in Schritt II ab.

**Prüfung (Fälle `aufruf-befehl-*`, Aufruf `werkbank-ordnermarke` in `lage.argv`):** `loesen` und `senken` mit der Zeile
ohne Pfad, `zeigen` ohne Zeile, jeder Fehlercode der Tabelle, der Ausfall des Protokolls (die Marke bleibt) und das Senken auf
dieselbe oder eine höhere Klasse.

**Prüfung (Fälle `aufruf-marke-*`).** Abgedeckt sind: copilot im Ordner der lokalen Sitzung; ein zweiter Kunde im
Ordner des ersten; ein Ordner ohne Kunde gegen einen Lauf mit Kunde; Unterordner; Elternordner; ein Verweis auf einen
markierten Ordner; eine kaputte Marke; eine unbekannte Klasse. Dazu kommen die Reihenfolge der Codes, die steigende
Marke und eine Marke, die nie sinkt, die Kennung (fehlt, falsche Form, doppelt, neu gezogen und nie gleich einer vorhandenen,
bleibt bei steigender Marke) und ihre Reihenfolge vor Kunde und Klasse. In den Fällen steht die Kennung einer neuen Marke
als `"<neu>"`: irgendeine Kennung der Form `^[0-9a-f]{32}$`, die keine andere Marke der Datei trägt. `lage.zufall` ersetzt
den Zufall des Systems durch eine Liste von Kennungen, die der Reihe nach gezogen werden.

**Mutanten** (Fälle `aufruf-e6-mutant-*`), jeder macht die Prüfung rot:
1. Die Marke liegt im Arbeitsordner und ist für den Agenten schreibbar.
2. Nur der exakte Pfad wird verglichen, nicht Vorfahren und Nachfahren.
3. Der Vergleich läuft ohne `realpath`.
4. Ein Start mit niedrigerer Klasse senkt die Marke ohne Menschen.
5. Der Befehl ändert die Marke und schreibt die Zeile nicht, wenn das Schreiben der Zeile scheitert.
6. Die Zeile trägt den Pfad des Ordners.

Die Mutanten-Fälle werden noch nicht ausgeführt (Läufer lässt sie aus, `AUSGELASSEN`); Entscheid des Betreibers, 23.11.2026: Sie werden ausgeführt, Läufercode folgt (OPEN 18).

### Lebensdauer des Such-Prozesses: gewählter Weg

Das Programm startet den Starter als Kind und bleibt dessen Elternprozess (seit 21.11.2026, Abschnitt „Elternprozess des
Starters“; vorher ersetzte es sich per exec). Der Such-Prozess wird so gebunden:

1. **`PR_SET_PDEATHSIG = SIGTERM`** setzt der Such-Prozess gleich nach dem fork, vor seinem eigenen exec. Danach
   vergleicht er `getppid()` mit der PID des Programms; weicht sie ab, ist der Elternprozess schon tot und er endet
   sofort. Der Elternprozess ist das Programm, das bis zum Ende des Starters lebt. Stirbt es, auch durch SIGKILL, kommt
   SIGTERM.
2. **Eigene Sitzung (`setsid`)** für den Such-Prozess. Er hat kein steuerndes Terminal; Strg-C und SIGHUP der PTY
   treffen ihn nicht.
3. **Der Wächter** (Messung 21.11.2026, Ubuntu 26.04, Kernel 7.0.0-43). Das Todessignal allein genügt nicht, wenn der
   Starter den Lauf ablehnt: Das war gemessen, als das Programm per exec der Starter wurde, dessen AppArmor-Profil `werkbank-einschluss`
   keine `signal`-Regel hat. Endet der Starter mit dem Exit 5, verweigert AppArmor das Senden des Todessignals an die
   Kinder ohne Profil (Audit `operation="signal" ... denied_mask="send" signal=term peer="unconfined"`); `rangkern` und
   `werkbank-modellweg` blieben mit Elternprozess 1 stehen. Mit `signal,` im Profil starben sie (Gegenprobe). Vor dem
   exec startet das Programm darum, als letzten Schritt vor dem exec, einen Wächter: `werkbank-lauf-kind --wache <PID des Programms> <Socket-Ordner> <Sitzungsordner>`, mit
   den pidfds beider Kinder auf stdin und stdout, in eigener Sitzung (`setsid`), außerhalb jedes Profils. Er wartet auf
   das Ende des Prozesses mit der PID des Programms (also des Starters oder des Harness), sendet beiden Kindern
   SIGTERM und nach 2 s SIGKILL und löscht danach den Sitzungsordner `sitzungen/<sitzung>` und zuletzt den Socket-Ordner
   der Sitzung. Die Dateien neben der Startdatei lässt er liegen. Scheitert der Wächter beim Start, endet der Start mit `lauf.intern` und beendet die Kinder. Nach jeder
   Ablehnung durch den Starter leben darum keine Kinder mehr, und Socket-Ordner und Sitzungsordner sind weg. Scheitert
   ein Schritt vor dem exec, löscht das Programm beide Ordner selbst. **`PR_SET_PDEATHSIG` wirkt unter dem Starter-Profil nicht
   (AppArmor verweigert das Signal); die Kinder beendet der Wächter.** Niemand verlässt sich darum nach dem exec auf das
   Todessignal. Das Profil bekommt für M1 keine `signal`-Regel und bleibt so eng wie gemessen (Projektentscheid
   21.11.2026); neu bewertet wird nach M1, falls ein Fall auftaucht, den weder Wächter noch Kern-Dienst decken (etwa ein
   per SIGKILL beendeter Wächter ohne laufenden Kern-Dienst).
4. **Zweite Linie: der Kern-Dienst räumt am Sitzungsende auf.** Das Programm schreibt die PID des Such-Prozesses vor dem
   exec als Dezimalzahl mit `\n` in `suche.pid` neben die Startdatei (Modus 0600), ebenso die PID des Modellwegs in
   `modellweg.pid`. Am Ende des Kindes sendet der Kern-Dienst SIGTERM an die Prozessgruppe jeder dieser PIDs, wenn sie
   noch lebt. Danach löscht er die Dateien der Sitzung (siehe unten).
5. **Kein zweiter Such-Prozess für dieselbe Sitzung** (Zusage an den Vertrag `klassenerbe`, Abschnitt 7, Punkt 5; Entscheid des
   Orchestrators, 01.12.2026; Fund 14 der Prüfrunde vom 01.12.2026). Die Liste der Quellen des Klassenerbes lebt im Speicher des
   Such-Prozesses. Stirbt er, startet „Lauf starten“ für dieselbe Sitzung keinen zweiten; eine neue Sitzung beginnt mit einer neuen
   Kennung (Fortsetzen und Wiederbeleben vergeben eine neue Kennung, Abschnitt „Fassung 2: `fortsetzung_von` und Fortsetzen“). So hält
   es der Bau heute (gelesen am 01.12.2026):
   - Ein Lauf startet den Such-Prozess genau einmal, in Schritt 7 (`rust/crates/lauf/src/ablauf.rs`, Aufruf von `such_starten` in
     Schritt 7). Es gibt keinen Weg, der ihn im selben Lauf neu startet; stirbt er, bleibt der Lauf ohne Suche (fail closed: die
     Suche des Agenten scheitert, nichts schreibt mit leerer Liste).
   - Der Socket-Ordner der Sitzung entsteht exklusiv (`socket_ordner`, `dateien::ordner_neu`); ein zweiter Lauf, während der erste
     lebt, endet dort vor dem Such-Prozess.
   - Ein zweiter Lauf mit derselben `sitzung` nach dem Ende des ersten (der Wächter hat Socket-Ordner und Sitzungsordner gelöscht)
     endet in Schritt 5d.6 mit 73, `lauf.sitzung_belegt`, weil `gespraeche/<sitzung>` bleibt; er startet kein Kind (Nachtrag
     03.12.2026, schließt OPEN 47). alt: „**Lücke (OPEN 47):** Ein zweiter Lauf mit derselben `sitzung` nach dem Ende des ersten (der
     Wächter hat Socket-Ordner und Sitzungsordner gelöscht) startet in Schritt 7 einen Such-Prozess und endet erst in Schritt 8 mit 73,
     `lauf.sitzung_belegt`, weil `gespraeche/<sitzung>` bleibt (`gespraech::anlegen`). Kein Harness verbindet sich mit diesem
     Such-Prozess, und die Kinder werden beendet. Die Zusage gilt damit für jeden Harness, aber nicht wörtlich: Ein zweiter
     Such-Prozess läuft kurz.“

### Elternprozess des Starters (Nachtrag 21.11.2026)

**Befund (gemessen 21.11.2026, Linux-Baurechner, bubblewrap 0.12.0).** Ein SIGKILL des Starters in seinen ersten etwa 4 ms ließ den
inneren `bwrap` (das erste Programm des neuen PID-Namensraums) mit Elternprozess 1 weiterlaufen; er startete
Weiterreicher und Harness. Über den Produktweg 2 von 60 Runden, mit reinem `bwrap` 19 von 300 Runden, unter Last 2073
von 2400. Ursache am Code von bubblewrap 0.12.0: `raw_clone` (`bubblewrap.c:3075`) erzeugt den inneren Prozess; sein
`PR_SET_PDEATHSIG` setzt er erst in `do_init` (`bubblewrap.c:610`), nach Warten, Mount-Aufbau und fork, und er prüft
danach `getppid()` nicht. `--json-status-fd` hilft nicht: Das Rennen liegt vor dem Schreiben der PID.

**Aufbau.** Das Programm ersetzt sich nicht mehr durch den Starter (Prüfbau: durch `bwrap`), sondern bleibt dessen
Elternprozess:
1. Es setzt `PR_SET_CHILD_SUBREAPER` und nimmt SIGHUP, SIGTERM, SIGINT und SIGQUIT an, bevor der Starter startet.
2. Es startet den Starter über das Trampolin: `werkbank-lauf-kind <PID des Programms> --halten <Starter> <Argumente>`.
   Das Trampolin setzt `PR_SET_PDEATHSIG = SIGKILL`, vergleicht `getppid()` mit der PID des Programms, ruft **kein**
   `setsid` (der Starter behält Steuerterminal und Vordergrundgruppe) und ersetzt sich durch den Starter. Deskriptor 3
   mit der Beschreibung bleibt offen. Scheitert dieses exec, schreibt das Trampolin `lauf.harness_fehlt: Harness nicht
   startbar` und endet mit 69, wie vorher das exec des Programms.
3. SIGHUP und SIGTERM reicht es über einen pidfd an den Starter weiter. SIGINT und SIGQUIT nimmt es an und reicht sie
   nicht weiter: Das Terminal sendet sie der ganzen Vordergrundgruppe, der Starter hat sie also schon; weitergereicht
   bekäme der Harness jedes doppelt.
4. Es wartet auf das Ende des Starters. Danach beendet es jedes andere eigene Kind (aus
   `/proc/self/task/*/children`) mit SIGKILL über einen pidfd und wartet es ab, höchstens 5 s. Das sind Prozesse, die
   es unter dem Starter adoptiert hat, etwa ein innerer `bwrap`, dessen äußerer `bwrap` zu früh starb. Such-Prozess,
   Modellweg und Wächter beendet es **nicht**: Diese beendet wie bisher der Wächter, sobald das Programm endet, und
   danach räumt er Sitzungsordner und Socket-Ordner.
5. Es endet mit dem Exitcode des Starters. Endete der Starter durch ein Signal, endet das Programm durch dasselbe
   Signal (Standardaktion), sodass der Träger wie bisher `128 + n` zählt. Für SIGILL, SIGFPE und SIGSEGV endet es mit
   dem Code `128 + n`.

Gemessen in der Nachstellung (Linux-Baurechner, Python, reiner `bwrap` mit den Schaltern des Einschlusses, SIGKILL an das Kind
d µs nach fork): mit Subreaper 0 Reste in 300 Runden (d bis 40 ms) und in 2400 Runden mit 40 gleichzeitig (d bis 4 ms);
ohne Subreaper 19 von 300 und 1212 von 2400.

**Restlücke (offen, Folgeschritt „Kern als Subreaper“).** Trifft ein SIGKILL das Programm selbst in den ersten
Millisekunden des Starters, fällt der innere `bwrap` wieder an den nächsten Subreaper oder PID 1: In der Nachstellung
blieben 128 von 300 Runden mit Resten (Elternteil getötet, Kind mit `PR_SET_PDEATHSIG` und Prüfung von `getppid()`).
Der Kern-Dienst sendet SIGKILL erst 1000 ms nach SIGHUP; ein SIGKILL von außen (OOM, `kill -9`) bleibt offen. Den Fall
schließt der Kern-Dienst als Subreaper (Projektentscheid, 21.11.2026: eigener Schritt, Pflicht vor der ersten
Auslieferung). Ungemessen im Lieferbau: ob `PR_SET_PDEATHSIG` des Trampolins den Profilwechsel in den Starter übersteht und ob
die Signale des Programms den Starter unter seinem AppArmor-Profil erreichen (Messung in der Wegwerf-VM).

**Geltung für andere Abschnitte.** Schritt 8, der Absatz zum Exitcode darunter und „Starter des Einschlusses“ tragen
diesen Aufbau im Wortlaut. Die Überschrift „Ablauf vor dem exec“ meint den Ablauf vor dem Start des Starters.

Fälle (`rust/crates/lauf/tests/`): `einschluss.rs`
`g1_the_enclosure_ends_also_when_the_starter_is_killed_in_its_first_milliseconds` (60 Runden, 0 Reste);
`kinder.rs` `the_program_passes_sighup_and_sigterm_on_to_the_starter`, `the_program_ends_by_the_signal_of_the_starter`,
`the_program_takes_sigint_and_sigquit_and_does_not_pass_them_on`, `the_program_ends_with_the_code_of_the_starter`,
`the_watcher_and_not_the_parent_ends_the_children_and_then_removes_the_folders` und
`g1b_a_refusal_after_the_exec_leaves_no_child_and_no_folder` (Ablehnung: Code des Starters, nichts bleibt). In den
Aufruf-Fällen steht `eltern_ist_programm` statt `gleiche_pid`.

**Sitzungsordner des Harness (Messung 21.11.2026, an earlier test run).** `sitzungen/<sitzung>` aus der eigenen Konfiguration
(Zustandsordner und Anbieter-Datei des Harness, Schritt 8) gehört der Sitzung und wird an ihrem Ende von seinem Eigner
entfernt, dem Wächter, und bei jedem Fehler vor dem exec vom Programm selbst. Das gilt nach dem Ende des Harness, nach der
Ablehnung durch den Starter, nach SIGKILL des Harness und nach einem Fehler vor dem exec. Gemessen vorher: Der Ordner blieb
liegen, nach einem Neustart des Kern-Dienstes begann die Zählung wieder bei `s-1`, und der Start endete mit
`lauf.sitzung_belegt`. Das Löschen geht nur über den eigenen Sitzungsnamen und folgt nie einem Verweis: Der Elternordner
wird geöffnet, der Name mit `AT_SYMLINK_NOFOLLOW` angesehen und mit `O_NOFOLLOW | O_DIRECTORY` geöffnet, jeder Eintrag
darunter ebenso, rekursiv über Deskriptoren und nie über Pfade (höchstens 32 Ebenen). Ein Verweis oder eine Datei an der
Stelle des Ordners bleibt unberührt; ein Verweis im Ordner wird als Verweis entfernt, sein Ziel nicht angefasst. Ein
Ordner, den dieser Lauf nicht angelegt hat, wird nie gelöscht. Die Marken gescheiterter Starts (Ordnermarke, Schritt 5b)
bleiben bewusst. Die Zielliste `sitzungen/<sitzung>.zielliste.json` im Zustandsordner der Installation bleibt (siehe dort).
Das Räumen toter Sitzungsordner beim Start des Kern-Dienstes und die Prüfung, dass keine Kennung mit bestehendem Ordner
vergeben wird, gehören dem Kern-Dienst (Projektentscheid, 21.11.2026).

**Dateien der Sitzung** im 0700-Ordner des Kern-Dienstes, je Modus 0600: die Startdatei, `suche.pid`, `modellweg.pid`
(der Name gilt für beide Betriebsarten) und bei einer Cloud-Route der Schlüssel der Wegwerf-CA mit der Kopie des
Bundles. Der Kern-Dienst räumt sie am Sitzungsende ab (Frage, 20.11.2026).

### Dateien je Sitzung ausserhalb des Sitzungsordners (Nachtrag 21.11.2026)

Diese Liste nennt jede Datei, jeden Ordner und jeden Socket, den Kern, Brücke, „Lauf starten“, Such-Prozess, Modellweg und
Wächter je Sitzung anlegen, mit Ort, Modus, Anleger und Entferner. **Stand: aus dem Code von `development` vom 21.11.2026
gelesen, nichts davon gemessen. Läufer: `development` vom 21.11.2026.** Die Spalte „Zeile“ nennt Datei und Zeile jenes Standes; sie veralten mit dem Code, die
Aussage bleibt. Es gelten diese Abkürzungen: `<run>` ist `/run/user/<uid>`, `<zustand>` ist `/var/lib/werkbank/<nutzer>`,
`<sitzungen>` ist `/var/lib/werkbank/s/<uid>`, `<laufzeit>` ist `/var/lib/werkbank/l/<uid>`. „Kern“ ist `werkbank-kern`
(Crate `dienst`), „Lauf“ ist `werkbank-lauf` (Crate `lauf`), „Wächter“ ist `werkbank-lauf-kind --wache`, „Suche“ ist der
Such-Prozess `rangkern sitzung`, „Modellweg“ ist `werkbank-modellweg`. Die Spalte „Stand“ trägt `ok`, wenn ein Entferner
zu jedem Ende der Sitzung greift, sonst `offen` mit der Nummer des Befunds unter der Tabelle.

**Kern und Brücke (Liste).**

| Datei | Ort, Modus | Anleger, Zeitpunkt (Zeile) | Entferner, Zeitpunkt (Zeile) | Stand |
|---|---|---|---|---|
| Ordner `werkbank/` | `<run>/werkbank`, 0700 | systemd (`RuntimeDirectory=werkbank` der Einheit `werkbank-kern.service`), Start der Einheit | systemd, Ende der Einheit, auch nach einem Absturz des Kerns | ok |
| `dienst.sock` | `<run>/werkbank/dienst.sock`, 0600 | Kern beim Start (`rechte.rs:137`); ein vorhandener Eintrag ist ein Startfehler (`rechte.rs:121`) | Kern über den Deskriptor des Ordners (`loeschen::datei_entfernen`): am Dienstende (`dienst.rs:1425`) und bei jedem Startfehler nach dem Binden (`dienst.rs:328`, `:341`, `:353`); sonst systemd mit dem Ordner | ok |
| Startordner `s-<n>/` mit `start.json` | `<run>/werkbank/s-<n>/`, 0700; Datei 0600 | Kern bei „Lauf starten“ (`starten.rs:178-206`) | Kern über Deskriptor (`loeschen::sitzung_entfernen`): an jedem Sitzungsende (Kind endet), bei gescheitertem Start (`dienst.rs:1193`, `:1211`), bei `Beenden` und am Dienstende (`aufraeumen.rs:178`); sonst systemd mit dem Ordner | ok |
| `bruecke.token`, `bruecke.port` | `<run>/werkbank/`, 0600 | Brücke beim Start, exklusiv (`rechte.rs:101`); ein vorhandener Eintrag ist ein Startfehler | Brücke am Ende über den Deskriptor des Ordners mit Inode-Vergleich (`rechte.rs:57-66`, `server.rs:200`; bei Startfehler `server.rs:90`); sonst systemd mit dem Ordner des Kerns | ok |

Kern und Brücke legen je Sitzung nichts ausserhalb von `<run>/werkbank` an und schreiben keine Protokolldatei (nur
Standardfehler, also das Journal der Einheit). Sie lesen nur: `/etc/werkbank/kern.json`, `lauf.einstellungen`,
`lauf.sitzungen/s-<n>` (nur `lstat`) und `lauf.marker_datei` (einmal beim Start). Die Einheit der Brücke hat keinen eigenen
`RuntimeDirectory` und hängt mit `BindsTo=` am Kern.

**„Lauf starten“ (`werkbank-lauf`), ausserhalb des Sitzungsordners.**

| Datei | Ort, Modus | Anleger, Zeitpunkt (Zeile) | Entferner, Zeitpunkt (Zeile) | Stand |
|---|---|---|---|---|
| `suche.pid`, `modellweg.pid` | im Startordner (neben `start.json`), 0600 | Lauf, Schritt 8, nach beiden Kindern, `O_EXCL` (`ablauf.rs:614-624`, `:67-71`) | Lauf nur bei einem Fehler vor dem exec (`ablauf.rs:74-78`, `:123`); sonst Kern mit dem Startordner, vorher SIGTERM an die Prozessgruppen aus den Dateien, nur wenn `pid_pruefen` hält (`aufraeumen.rs:1-14`). Ohne laufenden Kern niemand | ok mit Kern; ohne Kern offen (Befund 6) |
| `ca.key`, `ca.crt` | im Startordner, 0600 | Lauf, Schritt 7a, nur Cloud-Route, `O_EXCL` (`ablauf.rs:553-560`) | wie `suche.pid` | ok mit Kern; ohne Kern offen (Befund 6) |
| `ca-bundle.pem` | im Startordner, 0600 | Lauf, Schritt 7a, nur Cloud-Route mit Harness `copilot` (`ablauf.rs:561-570`) | wie `suche.pid` | ok mit Kern; ohne Kern offen (Befund 6) |
| `sitzungen/<sitzung>.zielliste.json` | `<zustand>/sitzungen/`, Datei 0600, Ordner 0700 (von `postinst`) | Lauf, Schritt 7a0, nur Cloud-Route, `O_EXCL`, vor dem Modellweg (`ablauf.rs:534-544`); sie bleibt mit Absicht (Kommentar `ablauf.rs:534`) | Läufer nach seiner Suche im echten Lauf (`--ziel echt`), direkt nach der Suche, über einen Deskriptor des Elternordners (`rust/spec/vorfuehrung/laeufer/drehbuchlib/messen.py`, `zielliste_entfernen`). Sonst entfernt sie der Kern beim Vergeben derselben Nummer nach einem Neustart, über den Deskriptor des Ordners `lauf.ziellisten`, nur als eigene reguläre Datei ohne anderen Eintrag der Nummer (Vertrag `dienst`, DI12 Punkt 15a; `dienst` `starten.rs`, `alte_zielliste_raeumen`). `purge` entfernt den Rest. Im Code von „Lauf starten“ entfernt sie niemand | ok mit Kern (Befund 1); ohne Kern offen |
| Gespräch `gespraeche/<sitzung>/` mit `gespraech.json` und (Fassung 2) `zustand/` | `<zustand>/gespraeche/`, Ordner 0700, Datei 0600 (Nachtrag 27.11.2026) | Lauf, Schritt 8, exklusiv, als Letztes vor der Beschreibung; beim Fortsetzen durch Umbenennen ohne Ersetzen (`gespraech.rs`) | nie „Lauf starten“ und nie der Wächter; der Kern-Dienst beim Löschen der Sitzung (Abschnitt „Räumen von `gespraeche/`“), `purge` mit dem Zustandsordner | ok (Räumen: Dienst) |
| Socket-Ordner `<sitzung>/` | `<laufzeit>/<sitzung>/`, 0700 | Lauf, Schritt 7 (`ablauf.rs:352-360`) | Wächter zuletzt (`kind.rs:379`); Lauf bei einem Fehler vor dem exec (`ablauf.rs:124-127`). Beide über Deskriptoren wie beim Sitzungsordner (`dateien::ordner_entfernen`, seit 03.12.2026; alt: „Beide mit `remove_dir_all` über den Pfad.“). Niemand, wenn Wächter und Lauf beide ohne Aufräumen enden (SIGKILL); dann der Kern beim Vergeben der Nummer (DI12 Punkt 15b) | Befund 4 geschlossen; ok mit Kern (Befund 5); alt: offen (Befund 5) |
| Sitzungsordner (zur Vollständigkeit) | `<sitzungen>/<sitzung>/`, 0700, mit `zustand/` und `konfig/` | Lauf, Schritt 8 (`ablauf.rs:684-690`, `:696`) | Wächter am Ende (`kind.rs:378`); Lauf bei einem Fehler vor dem exec (`ablauf.rs:128-131`); beide über Deskriptoren (`dateien.rs:156-215`). Räumen toter Ordner beim Start des Kerns gehört dem Kern (Projektentscheid, 21.11.2026) | ok |

**Suche und Modellweg, je Sitzung.**

| Datei | Ort, Modus | Anleger, Zeitpunkt (Zeile) | Entferner, Zeitpunkt (Zeile) | Stand |
|---|---|---|---|---|
| `such.sock` | im Socket-Ordner, 0600 | Suche beim Start, nur wenn der Pfad frei ist (`rangkern` `sitzung/lauf.rs:97-114`) | Suche bei SIGTERM und SIGINT (`sitzung/lauf.rs:75-79`, `:87-93`); sonst der Wächter mit dem Ordner | ok (bei SIGKILL des Kindes räumt der Wächter) |
| `modell.sock` | im Socket-Ordner, 0600 | Modellweg beim Start, nur wenn der Pfad frei ist (`start.rs:336-343`) | Modellweg bei SIGTERM und SIGINT (`start.rs:457-462`), bei Startfehlern (`start.rs:374`, `:386`, `:436`); sonst der Wächter mit dem Ordner | ok (wie `such.sock`) |
| `<sitzung>.suche.json` | im Zählordner, 0600; nur bei Probelauf (`marker`) | Suche, beim Start und je Zählung, über eine Nebendatei und `rename` (`sitzung/probelauf.rs:59-71`, `:121-138`) | der Läufer nach dem Lesen der Zählung (Entscheid des Orchestrators, 03.12.2026); im Code des Produkts niemand | entschieden (Befund 2) |
| `<sitzung>.modellweg.json` | im Zählordner, 0600; nur bei Probelauf | Modellweg, beim Start (Schritt 5) und je Zählung, über eine Nebendatei und `rename` (`probelauf.rs:44-46`, `:157-175`; `start.rs:203`) | der Läufer nach dem Lesen der Zählung (wie die Zeile davor); im Code des Produkts niemand | entschieden (Befund 2) |
| Nebendatei `<zaehldatei>.<pid>.neu` | im Zählordner, 0600 | Suche und Modellweg, kurz vor dem `rename` (`sitzung/probelauf.rs:145-148`, `probelauf.rs:157-163`) | der eigene Prozess nach Fehler (`sitzung/probelauf.rs:138`, `probelauf.rs:174`); nach SIGKILL zwischen Anlegen und `rename` niemand | bleibt offen, entschieden (Befund 3) |
| Zeilen in `gateway-<JJJJ-MM>.jsonl`, `brain-<JJJJ-MM>.jsonl` und den Ankerdateien `<quelle>.anker.jsonl` | `<zustand>/protokoll/`, 0600 | Modellweg (`protokoll.rs:135`, `:147`, `:291`) und Suche (`sitzung/lauf.rs:228-235`) über `formate`: Monatsdatei mit `create_new` (`kette/monate.rs:209-212`), Anker mit `create` (`:227-232`, `:361`) | niemand mit Absicht: die Kette wächst über Monate und ist kein Sitzungszustand. Nur eine Datei, die ein fehlgeschlagener Schreibvorgang neu gemacht hat, wird sofort entfernt (`kette/monate.rs:250-256`) | ok (kein Sitzungszustand) |
| `ordnermarken.json`, `ordnermarken.lock` | `<zustand>/`, 0600 | Lauf, Schritt 5b, je Start unter `flock` (`marke.rs:279-286`, `:363-387`) | niemand mit Absicht: die Marke gilt über die Sitzung hinaus (E6) | ok (kein Sitzungszustand) |
| Nebendatei `ordnermarken.json.<pid>.neu` | `<zustand>/`, 0600 | Lauf, kurz vor dem `rename` (`marke.rs:364-372`) | der Lauf nach Fehler (`marke.rs:384`); nach SIGKILL zwischen Anlegen und `rename` niemand | bleibt offen, entschieden (Befund 3) |

Der Wächter legt nichts an. Der Such-Server für den Agenten (`such-mcp`) und der Befehl `werkbank-modellweg suche` legen
nichts an; die Suche steht dazu im Kopfkommentar von `suche.rs` („writes no file and no protocol line, makes no socket“),
und die Dateioperationen darin stehen nur im Testteil (`suche.rs:467` und danach). Der Ordner des Harness in `konfig/` und
`zustand/` liegt im Sitzungsordner und fällt mit ihm.

**Befunde.** Jede Zeile mit „offen“ in der Tabelle ist hier belegt. Im Code änderte dieser Nachtrag nichts.

1. **Die Zielliste räumt „Lauf starten“ nie; der Läufer nur im echten Lauf; mit Kern räumt sie seit 23.11. der Kern (DI12 Punkt 15a).** `ablauf.rs:539-544` legt sie an,
   `ablauf.rs:124-131` räumt sie auch bei einem Fehler vor dem exec nicht (`Spuren` führt sie nicht). Der Läufer
   (`development` vom 21.11.2026) entfernt die Zielliste seiner ersten Cloud-Sitzung im echten Lauf direkt nach der Suche,
   über einen Deskriptor des Elternordners (`O_DIRECTORY | O_NOFOLLOW`, `os.stat` ohne Verweis, nur eine reguläre Datei
   der eigenen uid, Kennung `^s-[0-9]{1,9}$`; `messen.py` `zielliste_entfernen`). Lief die Suche nicht oder bricht der Lauf
   vorher ab, bleibt sie liegen (Läufer-Vertrag, Abschnitt „Zielliste nach der Suche“). **Offen blieben bis zum 23.11.** der Abbruch vor
   der Suche, ein Start ohne Läufer und ein Fehler vor dem exec. Folge dort: Je Cloud-Sitzung bleibt eine Datei; nach
   einem Neustart des Kerns (Zählung ab `s-1`) scheitert der zweite Lauf mit 73, `lauf.zielliste`, weil `O_EXCL` die Datei
   ablehnt. Liegen für alle Nummern, die ein Lauf des Kerns vergeben darf, solche Listen, lehnt der Kern jeden Start
   mit `nummern_erschoepft` ab. Die Grenze je Lauf des Kerns regelt der Vertrag dienst (DI12 Punkt 4); dieser
   Vertrag nennt keine eigene Zahl. Entschieden ist: Die Zielliste bleibt nach der
   Sitzung liegen, weil der Läufer danach `werkbank-modellweg suche --zielliste` ruft (Mutante `loeschen-am-ende`). Gebaut:
   Der Kern vergibt keine Nummer, deren Zielliste liegt (Schlüssel `lauf.ziellisten` in
   `kern.json`, DI12 Punkt 15). **Nachtrag 23.11.2026:** Die alten Listen ohne
   Läufer räumt der Kern beim Vergeben. Ergibt die Prüfung nach Punkt 15, dass die Nummer `n` nur durch ihre eigene
   reguläre Zielliste belegt ist, entfernt er diese über den Deskriptor des Ordners `lauf.ziellisten` (`openat` mit
   `O_DIRECTORY | O_NOFOLLOW`, `fstatat` ohne Folgen, `unlinkat`) und vergibt `n` (DI12 Punkt 15a). Der Kern fragt nur nach
   Nummern über allen Nummern seines Laufs. Die Listen der Sitzungen dieses Laufs bleiben also für den Läufer liegen, und
   der Leser des Läufers ändert sich nicht. Ein Verweis, ein Ordner, eine fremde Datei oder eine Liste neben einem anderen
   Eintrag der Nummer belegt weiter. Der Fall dazu: `rust/crates/lauf/tests/kreuz.rs`,
   `zweihundertsechsundfuenfzig_cloud_sitzungen_ohne_laeufer`. Er startet `NUMMERN` Cloud-Sitzungen ohne Läufer über den
   echten Kern und den echten `werkbank-lauf` (Konstante im Fall). Dann startet er den Kern neu und verlangt `s-1` für
   den nächsten Start; ohne 15a lautet die Antwort `nummern_erschoepft`. Der Vorschlag, die Liste bei einem Fehler vor
   dem exec in „Lauf starten“ zu räumen, ist nicht gebaut (Projektentscheid, 23.11.2026). Solche Listen räumt der Kern ebenso beim Vergeben.
   **Offen bleibt** nur der Betrieb ohne Kern: Dort räumt niemand.
2. **Die Zähldateien `<sitzung>.suche.json` und `<sitzung>.modellweg.json` räumt niemand.** Der Zählordner gehört dem
   Läufer (Schritt 5a prüft ihn nur). Folge: ein Lauf mit gleicher Kennung überschreibt die alte Datei still über
   `rename`; bei einem Läufer, der den Ordner nicht räumt, wächst er mit jeder Sitzung. **Entschieden (Entscheid des Orchestrators, 03.12.2026):** Der Läufer
   entfernt beide Dateien nach dem Lesen der Zählung; dieser Vertrag nennt ihn als Entferner. Nicht gebaut im Läufer. alt:
   „Vorschlag: Der Läufer entfernt beide Dateien nach dem Lesen der Zählung; der Vertrag nennt ihn als Entferner.“
3. **Nebendateien `*.<pid>.neu`.** Sie bleiben nach SIGKILL zwischen Anlegen und `rename` liegen (Zählordner und
   `<zustand>`). Der nächste Prozess mit gleicher PID entfernt seine eigene Nebendatei zuerst (`marke.rs:365`,
   `probelauf.rs:162`), jeder andere nie. Folge: harmlose Reste (0600, Ordner 0700), aber auch hier „niemand“. **Entschieden
   (Entscheid des Orchestrators, 03.12.2026):** Der Befund bleibt offen. Der Rest ist eine Datei 0600 der eigenen Kennung in einem Ordner 0700. Eine Räumung der
   Nebendateien toter PIDs kommt nach dem Pilot. alt: „Vorschlag: Die Räumung nimmt alle `*.neu` im Ordner, deren PID nicht lebt.“
4. **Socket-Ordner mit `remove_dir_all` über den Pfad** (`ablauf.rs:126`, `kind.rs:379`). Anders als der Sitzungsordner
   (`dateien.rs:156-215`) hält dieser Weg keinen Deskriptor des Elternordners. Hergeleitet aus dem Verhalten von
   `std::fs::remove_dir_all` (der letzte Namensteil als Verweis wird als Verweis entfernt, Einträge darunter werden über
   Deskriptoren geräumt), nicht gemessen: Ein Verweis anstelle eines Elternordners (`<laufzeit>`) würde den Pfad umlenken.
   Der Elternordner gehört dem Nutzer (0700, von `postinst`), darum ist das nur mit der Kennung des Nutzers selbst
   erreichbar. **Geschlossen (Entscheid des Orchestrators, 03.12.2026, gebaut am 03.12.2026):** Lauf (`ablauf.rs`, Aufräumen nach einem Fehler vor dem exec)
   und Wächter (`kind.rs`, `wache`) entfernen den Socket-Ordner mit `dateien::ordner_entfernen`, wie den Sitzungsordner. Ein
   Verweis an der Stelle des Ordners bleibt liegen, und nichts dahinter wird berührt. Einen Rückfall auf `remove_dir_all` über
   den Pfad gibt es nicht. Test: `the_watcher_leaves_a_link_in_the_place_of_the_socket_folder_and_what_it_points_to`
   (`rust/crates/lauf/tests/trampolin.rs`). alt: „Vorschlag: `dateien::ordner_entfernen` auch für den Socket-Ordner (ein Satz
   im Vertrag, eine Änderung im Code).“
5. **Ein Socket-Ordner, den beim Ende niemand räumt, blockiert die Kennung.** Endet der Wächter ohne Aufräumen (SIGKILL
   von aussen) und lebt der Lauf nicht mehr, bleibt `<laufzeit>/<sitzung>/` liegen. `ordner_neu` scheitert dann
   (`ablauf.rs:358`, `AlreadyExists` wird zu `lauf.suche_fehlt`). Der Kern prüft heute nur `lauf.sitzungen` (DI12 Punkt 13),
   nicht `<laufzeit>`; nach dem Neustart des Kerns (Zählung ab `s-1`) trifft ein neuer Start den alten Ordner.
   **Entschieden (Entscheid des Orchestrators, 03.12.2026), vor dem Pilot zu bauen:** Der Kern prüft `<laufzeit>/<sitzung>` wie den Sitzungsordner, mit einem
   neuen Schlüssel neben `lauf.ziellisten`. Den Satz dazu trägt der Vertrag `dienst` (DI12). alt: „Vorschlag:
   Der Kern prüft `<laufzeit>/<sitzung>` wie den Sitzungsordner (neuer Schlüssel neben `lauf.ziellisten`).“
   **Gebaut (Entscheid des Orchestrators, 03.12.2026):** Der Kern räumt beim Vergeben einer Nummer einen verwaisten Socket-Ordner
   `<lauf.laufzeit>/s-<n>` über Deskriptoren (Vertrag `dienst`, DI12 Punkt 15b): eigener Ordner 0700, nur tote eigene Sockets
   `such.sock`, `modell.sock`, `anfr.sock`, kein Hörer, kein anderer Eintrag der Nummer außer der Zielliste; alles andere belegt
   die Nummer weiter. Schon vorher prüfte der Kern `lauf.laufzeit` (DI12 Punkt 15), so dass mit dem Paket kein `lauf.suche_fehlt`
   entstand, sondern die Nummer dauerhaft belegt blieb. alt: „Nicht gebaut.“
6. **Dateien neben `start.json` ohne laufenden Kern** (`suche.pid`, `modellweg.pid`, `ca.key`, `ca.crt`, `ca-bundle.pem`).
   Es räumt nur der Kern (siehe „Ehrliche Grenze“ oben); `ablauf.rs:74-78` räumt nur bei einem Fehler vor dem exec und über
   den Pfad (`remove_file`), nicht über den Deskriptor des Ordners. Folge: Nach einer Ablehnung durch den Starter ohne
   Kern bleibt `ca.key` mit höchstens 23 h Gültigkeit liegen. Offen für Schritt II.

Zu 4 und 6: Ein Verweis im Pfad wird beim Entfernen nie verfolgt, wenn das Ziel selbst ein Verweis ist (`remove_file` und
`remove_dir_all` entfernen den Verweis); nur ein umgelenkter **Elternordner** ist die Lücke. Alle Aussagen dieses
Abschnitts sind aus dem Code gelesen. Vor M1 braucht jede Zeile mit „offen“ einen Fall in `faelle/` oder eine
Entscheidung, dass sie offen bleibt. Für die Befunde 2 bis 5 gibt es seit dem Entscheid des Orchestrators, 03.12.2026 je eine Entscheidung (OPEN 19 geschlossen).
alt: „Für die Befunde 2 bis 5 gibt es beides noch nicht (OPEN 19).“

**Heutige Stellen am Stand vom 23.11.2026 (Code seit dem 23.11.2026 unverändert).** Die Tabellen oben tragen den Stand vom 21.11.2026; die Aussagen gelten weiter, die Zeilen sind verschoben: Zielliste `ablauf.rs:731-741` (statt `:534-544`, `:539-544`); Aufräumen nach Fehler `ablauf.rs:178-189` (statt `:124-131`); `remove_dir_all` des Socket-Ordners `ablauf.rs:184` und `kind.rs:457` (statt `ablauf.rs:126`, `kind.rs:379`); Sitzungsordner durch den Wächter `kind.rs:456` (statt `:378`); `Spuren::loeschen` mit `remove_file` `ablauf.rs:78-82` (statt `:74-78`); PID-Dateien `ablauf.rs:811-824` (statt `:614-624`); Socket-Ordner anlegen `ablauf.rs:549-557` (statt `:352-360`).

**Startdatei im Heim oder in einem geteilten Ordner (Messung 21.11.2026).** Das Programm verbietet den Ort nicht; die
Startdatei darf in jedem Ordner liegen. Gemessen (Wegwerf-VM, `strace`): Lagen `start-1.json`, `start-2.json` und
`start-3.json` im selben Ordner `/home/wb`, endete schon die zweite Sitzung mit 70, `lauf.intern`: Der erste Lauf hatte
`suche.pid` und `modellweg.pid` hinterlassen, das Programm schreibt nie über eine Datei, und der Fehler beim Schreiben
war nicht benannt. Das ist jetzt Schritt 5c: ein fester Code (73, `lauf.startordner_belegt`) vor dem Start des ersten
Kindes; die Datei bleibt unberührt. Nur wenn eine solche Datei erst nach Schritt 5c entsteht (Wettlauf), endet der
Start noch mit `lauf.intern`, nachdem er die Kinder beendet hat. Wirklich leer wird der
Ordner erst, wenn der Kern-Dienst die Dateien am Sitzungsende räumt; ein Aufrufer von Hand legt darum für jede
Sitzung einen eigenen privaten Ordner an (0700), wie der Kern-Dienst es tut.

**Aufräumen nach `lauf.startordner_belegt` (Anleitung für Aufrufer von Hand).** Endet ein Start mit 73,
`lauf.startordner_belegt`, liegen Dateien einer früheren Sitzung im Ordner der Startdatei. Zuerst prüfen, dass aus diesem
Ordner keine Sitzung mehr läuft: Die PIDs stehen in `suche.pid` und `modellweg.pid`; lebt einer der Prozesse noch, gehört
der Ordner einer laufenden Sitzung und bleibt unberührt. Läuft keine, die Dateien `suche.pid`, `modellweg.pid`, `ca.key`,
`ca.crt` und `ca-bundle.pem` in diesem Ordner löschen, oder für den neuen Start einen neuen privaten Ordner (0700)
anlegen. Mit laufendem Kern-Dienst ist das nicht nötig; er räumt am Sitzungsende.

**Ehrliche Grenze (offen für Schritt II).** Ein Aufruf von Hand ohne laufenden Kern-Dienst lässt nach einer Ablehnung
durch den Starter das befristete Zertifikat samt Schlüssel im Ordner der Startdatei liegen (Ordner 0700, höchstens 23 h
gültig, nur für die Ziele der Zielliste). Der Wächter räumt Kinder, Sitzungsordner und Socket-Ordner; einen zweiten Räumer für diese
Dateien gibt es in M1 bewusst nicht (Projektentscheid, 21.11.2026: der Kern-Dienst räumt).

Liegt der Arbeitsordner unter dem Ordner
der Startdatei (die Startdatei im Heim, der Arbeitsordner darunter), überlappt er einen geschützten Ordner, und der
Starter lehnt ab: 69, `lauf.einschluss_fehlt` (Fall des Starters, aus dem Code hergeleitet:
`rust/crates/einschluss/src/profil.rs`, Prüfung „mount overlaps a protected folder“, nicht in der VM gemessen).

Bedingung für Schritt 1: `PR_SET_PDEATHSIG` hängt am **Thread**, der geforkt hat. Das Programm forkt deshalb aus dem
Hauptthread und ist beim fork einthreadig. Sonst feuert das Signal schon beim exec, weil exec die übrigen Threads
beendet.

Gründe für den früheren Weg (exec, bis 21.11.2026): SIGWINCH, Vordergrundgruppe und Exitcode blieben ohne
Weiterleitung beim Harness. Er ist ersetzt, weil das Todessignal des inneren `bwrap` zu spät kommt (Abschnitt
„Elternprozess des Starters“). Vordergrundgruppe und SIGWINCH bleiben auch jetzt ohne Weiterleitung beim Harness: Der
Starter erbt Terminal und Prozessgruppe. Endet der Such-Prozess vor dem Harness, bleibt er bis zum Ende des Programms
als Zombie stehen, weil das Programm ihn nicht abholt. Das ist harmlos.

Variante A (Linux): Das Programm startet den Starter des Einschlusses als Kind (Abschnitt „Starter des Einschlusses“)
und lebt, bis der Starter endet; die Bindung gilt damit unverändert. Variante B
(Rust-Einschluss): Das Programm baut den Einschluss selbst und macht exec direkt in den Harness. Der Vertrag trägt beide
Varianten, denn Aufruf, Codes, Bindung und die Eigenschaft E3 sind gleich.

Windows bindet später über das Job-Objekt; macOS kennt kein `PR_SET_PDEATHSIG` (dort wäre es `kqueue` mit `NOTE_EXIT`
im Such-Prozess). Fassung 1 startet unter macOS nie (siehe „Plattformen in Fassung 1“).

### Paket der Copilot CLI (Schritt 6a, Nachtrag 21.11.2026)

**Anlass (gemessen 21.11. mit der CLI 1.0.88).** Die CLI entpackt bei jedem Start vor jeder Oberfläche ihr eingebettetes
Paket (166 MB, 217 Dateien) nach `($XDG_CACHE_HOME oder $HOME/.cache)/copilot/pkg/<plattform>/<fassung>`, wenn dort nicht
die vier Pfade `index.js`, `app.js`, `prebuilds/<plattform>/runtime.node` und `.extraction-complete` stehen. Im Einschluss
ist das Heim ein tmpfs mit 16 MiB; der Start scheitert mit `ENOSPC`. `--version` entpackt, `--binary-version` nicht. Fehlt
einer der vier Pfade, entpackt die CLI erneut. `bwrap` löst Verweise auf; eine Prüfung auf Verweise geht nur auf dem Host.

**Wer und wann.** „Lauf starten“ selbst, in Schritt 6a vor dem ersten Kind, nur für den Harness `copilot`. Die CLI läuft
dafür nie außerhalb eines Einschlusses.

1. **Form lesen, ohne ein Programm auszuführen.** `A` ist der Ordner des echten Pfads von `harness.copilot`.
   `A/package.json`: `name` ist `@github/copilot`, `version` hat die Form `<zahl>.<zahl>.<zahl>`, `bin.copilot` ist der
   Dateiname von `harness.copilot`. Plattform ist `linux-` und die Architektur des Rechners (`x86_64` → `x64`,
   `aarch64` → `arm64`); ein Bau ohne glibc kennt keine. Das Plattformpaket liegt am ersten vorhandenen Ort in der
   Reihenfolge von Node: (1) `A/node_modules/@github/copilot-<plattform>`, (2) `<scope>/copilot-<plattform>`, nur wenn
   `A` die Form `…/node_modules/@github/<name>` hat. Dort: `name` ist `@github/copilot-<plattform>`, `version` gleich
   der des Hauptpakets, `os` enthält `linux`, `cpu` die Architektur, `bin["copilot-<plattform>"]` ist `copilot`, und die
   Datei `copilot` daneben ist eine gewöhnliche Datei ohne Verweis. Beide `package.json` sind gewöhnliche Dateien (kein
   Verweis, höchstens 1 MiB). Jede andere Form: 78, `lauf.paket_form`, kein Kind. Die Fassung kommt immer aus dem Paket.
2. **Cache-Ordner.** `<cache>` ist `<xdg>/werkbank/harness/copilot`, wenn `XDG_CACHE_HOME` des Programms ein absoluter,
   normaler Pfad echt unter `heim` (aus der eigenen Konfiguration) ist, sonst `<heim>/.cache/werkbank/harness/copilot`;
   nie unter `/var/tmp`. Fehlende Ordner entstehen mit 0700. `<cache>` muss danach ein echter Pfad ohne Verweis sein, ein
   Ordner der eigenen Kennung mit Modus genau 0700, ohne Geheimnis-Segment und ohne Berührung eines Anmeldespeichers
   (dieselben Listen wie für die Programmordner); sonst 73, `lauf.paket_cache`.
3. **Sperre.** `flock` exklusiv auf `<cache>/.werkbank.lock` (0600, `O_NOFOLLOW`), Frist 180 s. Zwei Starts zugleich:
   einer entpackt, der andere wartet und findet danach den vollständigen Ordner.
4. **Prüfung auf dem Host** von `<cache>/pkg/<plattform>/<fassung>`: Der Ordner und jeder der vier Pfade hat einen
   echten Pfad gleich seinem Pfad (kein Verweis, auch nicht darüber), gehört der eigenen Kennung, und die vier Pfade sind
   gewöhnliche Dateien. Vollständig: kein Entpacken. Verweis oder fremder Eigner: 73, `lauf.paket_cache`, nichts wird
   gebunden und nichts verändert.
5. **Unvollständig** (einer der vier Pfade fehlt oder ist keine Datei): Der Ordner wird nicht gelöscht, sondern über
   Ordnerdeskriptoren (`O_NOFOLLOW`, nur eigene Ordner, `renameat`) nach `<cache>/.werkbank-beiseite/<plattform>-<fassung>-<ns>`
   umbenannt; dann entpackt der kleine Einschluss neu. Fehlt der Ordner, entpackt er direkt.
6. **Kleiner Einschluss.** Derselbe Satz Pflichtschalter wie das Profil der Sitzung (eigene Namensräume, kein Netz,
   `--disable-userns`, `--cap-drop ALL`, `--clearenv`), `/usr` und der Systemteil vom Host nur lesend, die Programmordner
   nur lesend, `/tmp`, `/run` und das Heim als tmpfs mit je 16 MiB, und eine einzige schreibbare Bindung: `<cache>` an
   `<heim>/.cache/copilot`. Umgebung `HOME`, `PATH`, `COPILOT_AUTO_UPDATE=false`; Aufruf `<harness.copilot> --version`,
   als Datei gestartet wie der Harness selbst (Shebang), nie als `node <pfad>`. Kein Netz, kein Token. Frist 120 s
   (gemessen 3,93 s). Im Lieferbau läuft der kleine Einschluss über den Starter (`werkbank-einschluss vorentpacken
   --beschreibung-fd 3`, Kind des Programms), im Prüfbau über das `bwrap` der Konfiguration mit derselben Argumentliste.
   Danach dieselbe Prüfung wie Punkt 4. Endet das Entpacken nicht mit 0 oder fehlen danach Pfade: 69,
   `lauf.paket_entpacken`, kein Kind.
7. **Einschluss der Sitzung.** Das Feld `paket` der Beschreibung (unten) bindet den Ordner nur lesend genau an
   `<heim>/.cache/copilot/pkg/<plattform>/<fassung>`. Der Starter prüft den Ordner vor dem `exec` noch einmal wie Punkt 4.

**Zweite Zeile.** `lauf.paket_cache` und `lauf.paket_entpacken` schreiben nach der Zeile `<code>: <grund>` eine zweite feste
Zeile `lauf.paket_teil: <exit des Entpackens oder -> <wort>`. Wörter bei `lauf.paket_cache`: `verweis`, `fremd`, `modus`,
`anmeldespeicher`, `anlegen`, `sperre`, `beiseite`; bei `lauf.paket_entpacken`: `rc` (Exit ungleich 0), `kein-platz`
(die Ausgabe nennt `ENOSPC`), `starter` (der Starter lehnte ab), `unvollstaendig` (Exit 0, Pfade fehlen), `frist`,
`start`, `sperre-frist`. Die Ausgabe des Entpackens selbst erscheint nirgends; nur das Wort wird aus ihr abgeleitet.

**Offen (nicht Pflicht für M1).** Aufräumen alter Fassungen und der Ordner in `.werkbank-beiseite`; eine zweite Fassung
neben der ersten (der Cache trägt beide, gebunden wird nur die des Pakets); Schreibzugriffe der CLI unter
`~/.cache/copilot` außerhalb von `pkg/` im Betrieb (gebunden ist nur der Paketordner; der Rest des Heims bleibt tmpfs).

### Konfigurationsorte von claude (Linux, 15.12.2026)

Unter Linux startet „Lauf starten“ `claude` mit Cloud-Ausgang, Suchwerkzeug, Konfigschutz und einem Hook vor jedem Werkzeugaufruf.
Das Gate kennt `claude` noch nicht. Darum sperrt der Hook heute **jeden** Werkzeugaufruf; ein Gespräch ohne Werkzeuge geht.

**Messung.** Claude Code 2.1.332 und 2.1.346 (Linux x64) in `bwrap --unshare-all`, ohne Konto, ohne Netz. Das Modell ist eine
Attrappe hinter einem CONNECT-Proxy auf `127.0.0.1:8402`, der TLS für `api.anthropic.com` mit einer Wegwerf-CA beendet. Die
Messung nutzte einen Nachbau des Profils, nicht den Starter, und den Modus `-p`. Beide Fassungen verhielten sich gleich. Die zwei
Zeilen zur Frist des Hooks sind nur mit 2.1.346 gemessen.

| Frage | Ergebnis |
|---|---|
| Welche Anfragen schickt `claude` mit den Schaltern unten? | nur `POST /v1/messages?beta=true` an `api.anthropic.com`; ohne `CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC` (2.1.346) auch `/api/eval/…` und `/api/event_logging/v2/batch` |
| Wie kommt der Platzhalter an? | als `authorization: Bearer wb-ohne-schluessel`, kein `x-api-key` |
| Nimmt `claude` die Wegwerf-CA? | ja, aus `/etc/ssl/certs/ca-certificates.crt`, auch ohne `NODE_EXTRA_CA_CERTS`; ohne sie bricht TLS ab (Gegenprobe) |
| Hält der Hook der verwalteten Einstellungen einen Aufruf auf? | ja bei Code 2, für `Bash`, `Write` und `mcp__such-mcp__brain_suche`, auch mit `--permission-mode bypassPermissions` |
| Was lässt `claude` trotz Hook durch? | Code 64, die Ausgabe des Formats `copilot` mit Code 0, und einen Hook, dessen Frist abläuft |
| Wirken Dateien des Arbeitsordners? | mit den Schaltern unten nicht; ohne sie laufen ein Hook aus `.claude/settings.json` und ein Server aus `.mcp.json` des Arbeitsordners (Gegenprobe) |
| Nimmt `claude` `--advisor <modell>`? | ja, der Schalter ist gültig (`--advisorx` ist ein Fehler); die Anfrage an die Attrappe trug kein Werkzeug `advisor` |

**Ausgang und Schlüssel.** Der Ausgang ist der von `copilot`: Weiterleiter auf `127.0.0.1:8402`, Socket des Modellwegs, Bundle der
Sitzung. Im Einschluss setzt der Starter nur diese festen Werte, und nur mit dem Feld `cloud`:
`HTTPS_PROXY=http://127.0.0.1:8402`, `ANTHROPIC_AUTH_TOKEN=wb-ohne-schluessel`, `DISABLE_AUTOUPDATER=1` und
`CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC=1`. Jeder andere Wert und jede andere Variable ist Exit 5. Der Platzhalter ist kein
Schlüssel. An einem gebundenen Ziel streicht der Modellweg `authorization` und `x-api-key`, und der Halter setzt seinen Kopf ein
(Vertrag `modellweg`). `ANTHROPIC_AUTH_TOKEN` statt `ANTHROPIC_API_KEY`: Beim zweiten fragt eine Sitzung mit Terminal nach, ob sie
den Schlüssel nehmen soll (hergeleitet aus der Dokumentation des Herstellers, nicht gemessen).

**Dateien.** „Lauf starten“ schreibt sie nach `sitzungen/<sitzung>/konfig/`; der Starter bindet sie nur lesend ein. Keine Datei der
Person kommt hinein.

| Ort im Einschluss | Feld | Inhalt |
|---|---|---|
| `<heim>/.claude/wb-mcp.json` | `dateien` | `such-mcp` als einziger Server; das argv nennt die Datei mit `--mcp-config` und schaltet mit `--strict-mcp-config` jeden anderen Server ab |
| `<heim>/.claude/settings.json` | `dateien` | `{}`; der Agent kann dort weder `hooks` noch `statusLine` noch `apiKeyHelper` eintragen |
| `/etc/claude-code/managed-settings.json` | `daten` | nur eigene Hooks (`allowManagedHooksOnly`), nur der Server `such-mcp`, keine Plugin-Quellen, kein Modus ohne Rückfragen, der Hook des Gate |

`--setting-sources user` am Ende des argv lässt `.claude/settings.json` und `.claude/settings.local.json` des Arbeitsordners weg.

**`CLAUDE_CONFIG_DIR` bleibt im Einschluss ungesetzt (Entscheid des Orchestrators, 15.12.2026).** „Lauf starten“ setzt die Variable nicht,
`--clearenv` nimmt eine geerbte weg, und der Starter lehnt sie ab (Exit 5, `variable outside the allow list`). Gründe:
- `<heim>/.claude` ist schon der Ort der Sitzung: Er ist bei jedem Start leer bis auf die Dateien der Tabelle und den Gesprächsort
  (Abschnitt „Gespräch und Einstellungen im Zustandsordner“). Keine Datei der Person liegt dort, auch keine `CLAUDE.md` und kein
  `rules`.
- Der Start verlässt sich nicht auf das Laden von `<heim>/.claude/CLAUDE.md` oder `<heim>/.claude/rules`. Er legt beides nicht an.
- Die Variable wäre kein Schutz, sondern ein zweiter Ort, an dem Bindungen und Verbote nachziehen müssten.
Grenze (hergeleitet): Der Agent kann während seiner Sitzung selbst eine `<heim>/.claude/CLAUDE.md` schreiben. Sie verschwindet mit
dem Sitzungsordner und wirkt nicht in der nächsten Sitzung.

**Fassungen.** Gemessen sind nur 2.1.332 und 2.1.346. 2.1.348 hat ein neues Verhalten: Ist `CLAUDE_CONFIG_DIR` gesetzt, lädt
`claude` `~/.claude/CLAUDE.md` und `~/.claude/rules` nicht mehr und meldet das unter dem Eingabefeld. Beobachtet ist die Meldung an der
Oberfläche von 2.1.348, die Wirkung ist nicht geprüft; ob eine Fassung zwischen 2.1.346 und 2.1.348 es schon hat, ist offen. Weil die
Variable hier ungesetzt bleibt, betrifft es den Einschluss nicht (hergeleitet). Vor dem Einsatz einer neueren Fassung ist die
Messung dieses Abschnitts zu wiederholen.

**Hook des Gate.** Vor jedem Werkzeugaufruf (`PreToolUse`, `matcher` `*`) läuft
`/usr/bin/timeout 20 /usr/bin/env -i PATH=/usr/bin:/bin '<gate>' pruefe --format claude --ereignis vor || exit 2`. `claude` sperrt nur
bei Code 2. Darum macht `|| exit 2` aus jedem Fehler eine Sperre, und `timeout` beendet ein hängendes Gate, bevor die Frist des Hooks
(30 s) den Aufruf freigibt. Fehlt das Gate-Programm, startet `claude` nicht (69, `lauf.harness_fehlt`, A165).

**Kurzer Einschluss für das Bündel** (Abschnitt „Eigener Git-Ordner des Agenten“, Punkt 12). `claude` braucht dort nichts Eigenes: Der
kurze Einschluss ist die Beschreibung des Starts mit anderem argv, eigenem Zustandsordner und dem Ordner für das Bündel. Ausgang,
Platzhalter und die nur lesenden Dateien bleiben (Fall
`the_short_enclosure_for_the_bundle_keeps_the_exit_and_the_settings_of_claude`). Darin läuft nur `sh` mit git, kein `claude`.

**Fortsetzen und Löschen** gelten wie bei den anderen Harnesses: `--session-id` und `--resume`, der Gesprächsort
`.claude/projects`, das Löschen über `gespraeche/`.

**Advisor.** Besteht ein Start Stufe 15b, hängt „Lauf starten“ `--advisor <berater>` an. Heute erreicht das kein Start: Der
Katalogschlüssel `modellpaare` ist nicht gebaut, und „Lauf starten“ übergibt keine Paare. Er endet mit
`modellwahl.paar_nicht_erlaubt` (Fall `aufruf-15b-anthropic-paar-fehlt`).

**Windows und Paket** fehlen (OPEN 79).

### Konfigurationsorte von copilot (Entscheid des Orchestrators, 10.12.2026)

copilot führt Hooks, MCP-Server, Sprachserver, Erweiterungen, Agenten mit MCP-Servern und Plugins aus Orten aus, die der Agent
schreiben kann. Kein solcher Ort darf im Produkt wirken (Absatz „Konfigurationsorte“). Unter Linux schließen vier Gegenmittel alle
gemessenen Wege bis auf zwei: Filter aus der Git-Konfiguration des Arbeitsordners laufen beim eigenen `git status` von copilot
(R3, Grenze), und nach einem umbenannten Ordner `~/.cache` startet copilot ein `rg` des Agenten am Pfad seines Pakets
(Wegetabelle). Zwei weitere Restpunkte stehen unten. Die Hooks der Policy des Gate laufen mit allen Gegenmitteln weiter.

**Messung.** copilot 1.0.116 (`@github/copilot-linux-x64`, das native Programm direkt gestartet), ohne Konto, ohne Token und
ohne Netz (`bwrap --unshare-net`). Das Modell ist eine Attrappe auf Loopback über `COPILOT_PROVIDER_BASE_URL` und `COPILOT_MODEL`;
sie schickt Werkzeugaufrufe nach Drehbuch. Jeder Lauf hat ein eigenes Wegwerf-Heim und einen eigenen Arbeitsordner (`git init`).
Läufe mit verwalteter Datei laufen wie das Profil als uid 0 eines eigenen Nutzernamensraums, mit `/etc/github-copilot` nur lesend.
Ein Hook, ein Server oder eine Erweiterung schreibt beim Lauf eine Marke. Gemessen wurde mit `-p` und interaktiv in einem
eigenen tmux-Server.

**Orte (gemessen mit 1.0.116).** „Vertrauen“ heißt: der Arbeitsordner steht in `trustedFolders` von `~/.copilot/config.json`.
Interaktiv fragt copilot bei jedem Start danach; ohne Ja kann der Mensch nicht arbeiten. Darum zählt jeder Ort mit Vertrauen im
Produkt als aktiv.

| Ort | lädt | Vertrauen nötig | neu in laufender Sitzung |
|---|---|---|---|
| `~/.copilot/hooks/*.json` | beim Start | nein | interaktiv ja, ohne Befehl; mit `-p` nein |
| `~/.copilot/settings.json`, Schlüssel `hooks` | beim Start | nein | interaktiv ja; mit `-p` nein |
| `~/.copilot/mcp-config.json` (`copilot mcp add` schreibt dorthin) | beim Start | nein | interaktiv ja, ohne Befehl |
| `~/.copilot/lsp-config.json` | Server startet beim Werkzeug `lsp` oder bei `/lsp test` | nein | `/lsp reload` |
| `~/.copilot/agents/*.agent.md` mit `mcp-servers` | Server startet beim Aufruf des Agenten (`task`) | nein | nicht gemessen |
| `~/.copilot/extensions/<n>/extension.mjs` | nur mit `--experimental` oder `"experimental": true` in `settings.json` | nein | nicht gemessen |
| Plugins (`copilot plugin install <ordner>`) | Hooks, MCP-Server und Agenten mit MCP des Plugins | nein | nicht gemessen |
| `~/.copilot/pkg/linux-x64/<neuere Fassung>/index.js` | nur ohne `COPILOT_AUTO_UPDATE=false` | nein | – |
| `~/.copilot/session-state/<gespräch>/extensions/<n>/extension.mjs` (Gesprächsort, geht beim Fortsetzen mit) | beim ersten Start und bei `--resume`, mit `--experimental` | nein | – |
| `.github/hooks/*.json` | beim Start | ja | interaktiv ja, ohne Befehl |
| `.github/copilot/settings.json`, `.github/copilot/settings.local.json` (`hooks`) | beim Start | ja | nicht gemessen |
| `.claude/settings.json`, `.claude/settings.local.json` (`hooks` im Format von Claude Code) | beim Start | ja | nicht gemessen |
| `.mcp.json`, `.github/mcp.json` (diese nur ohne `.mcp.json`) | beim Start | ja | interaktiv ja |
| `.github/lsp.json` | Server startet beim Werkzeug `lsp` oder bei `/lsp test` | **nein** | `/lsp reload` |
| `.github/agents/*.agent.md` mit `mcp-servers` | Server startet beim Aufruf des Agenten | **nein** | nicht gemessen |
| `.github/extensions/<n>/extension.mjs` | mit `-p` nur mit `GITHUB_COPILOT_PROMPT_MODE_EXTENSIONS=true` | ja | nicht gemessen |

Nicht gelesen (gemessen): `.vscode/mcp.json` in beiden Formen, `~/.claude/settings.json` und `policyHelper` aus einer schreibbaren
Einstellungsdatei („Ignoring unknown top-level key“), `statusLine` und `env` aus `~/.copilot/config.json`, `statusLine` aus
`.github/copilot/settings.json`, `env` aus `.github/copilot/settings.json` und `.github/copilot/settings.local.json`. Mit `-p` wirkt keine Datei, die der Agent mitten in der Sitzung schreibt.
Interaktiv wirken neue Hooks und MCP-Server ab der nächsten Runde (Log: `MCP host reload requested (trigger=plugin_change)`).

**Schalter (gemessen mit 1.0.116).**

| Schalter | Wirkung |
|---|---|
| `strictPluginOnlyCustomization` in `/etc/github-copilot/managed-settings.json` | sperrt Hooks, Agenten und Erweiterungen aus Heim, Arbeitsordner und Gesprächsort. Mit `"mcp"` sperrt es auch den Server aus `--additional-mcp-config`, also die Suche; darum ohne `"mcp"` |
| `allowManagedHooksOnly: true` | nur Hooks der Policy und verwalteter Plugins; Hooks der Plugins des Agenten sind gesperrt |
| `allowedMcpServers: [{"serverCommand": [<such_mcp>]}]` | nur ein Server mit genau diesem Programm und ohne Argumente startet; Server aus Heim, Arbeitsordner, Plugin, Agent und entfernte Server sind gesperrt |
| `allowManagedMcpServersOnly: true` | sperrt auch die Suche aus `--additional-mcp-config`; nicht verwendbar |
| `strictKnownMarketplaces: []` | `copilot plugin install <ordner>` endet mit „Marketplace source blocked by managed policy“ |
| `--excluded-tools lsp` | kein Werkzeug `lsp`; `view`, `edit` und `create` starten keinen Sprachserver (Gegenprobe: ohne die Option startet ihn das Werkzeug `lsp`) |
| `--no-experimental` | keine Erweiterung aus Heim, Arbeitsordner und Gesprächsort, auch mit `"experimental": true` in `settings.json` |
| `COPILOT_AUTO_UPDATE=false` | keine neuere Fassung aus `~/.copilot/pkg` (Gegenprobe: ohne die Variable läuft deren `index.js`) |

**Gegenmittel unter Linux.**

1. **Verwaltete Einstellungen.** „Lauf starten“ schreibt `harness::copilot_verwaltet(such_mcp)` nach
   `sitzungen/<sitzung>/konfig/copilot-managed-settings.json` (Modus 0600) und gibt die Datei als zweite Datendatei nach der Policy
   an `/etc/github-copilot/managed-settings.json` (`einschluss::COPILOT_VERWALTET_ZIEL`, `ablauf::copilot_verwaltung_anfuegen`):
   `{"strictPluginOnlyCustomization":["hooks","agents","extensions"],"allowManagedHooksOnly":true,"allowedMcpServers":[{"serverCommand":["<such_mcp>"]}],"strictKnownMarketplaces":[]}`.
   Der Pfad von `such_mcp` kommt aus `lauf.json`; darum ist die Datei keine feste Datei der Installation. Im Einschluss gehört sie
   uid 0 und hat Modus 0644 wie die Policy (Abschnitt „Datendateien, Wurzel von copilot und nur lesende Wurzel“).
2. **Optionen.** `--available-tools bash read_bash stop_bash list_bash such-mcp-brain_suche --excluded-tools lsp
   --no-experimental` am Ende des argv (`harness::COPILOT_KONFIGSCHUTZ_UNIX`, `ablauf::harness_argv`). Die Erlaubnisliste
   vorn ist die Sperre des Lesewerkzeugs (Abschnitt „Werkzeug-Zelle“, Nachtrag 18.12.2026). `start::copilot_argv` baut sie
   nicht; außerhalb der Tests ruft nur `harness::argv` es auf, also gibt es keinen zweiten Startweg ohne die Optionen. alt:
   „`--excluded-tools lsp --no-experimental` am Ende des argv“.
3. **Nur lesende Dateien.** `<heim>/.copilot/mcp-config.json` mit `{"mcpServers":{}}`, `<heim>/.copilot/lsp-config.json` mit
   `{"lspServers":{}}` und `<heim>/.copilot/settings.json` mit `{}`, aus `konfig` nur lesend gebunden
   (`einschluss::COPILOT_MCP_KONFIG_ZIEL`, `einschluss::COPILOT_LSP_KONFIG_ZIEL`, `einschluss::COPILOT_EINSTELLUNGEN_ZIEL`,
   `einschluss::DATEI_ZIELE`). Gemessen: copilot startet mit ihnen mit Code 0, `copilot mcp add` endet mit „Device or resource
   busy (os error 16)“, und ein Schreiben von `settings.json` in der laufenden Sitzung endet mit „Read-only file system“. Die
   Einstellungsdatei trägt drei Wege, die kein verwalteter Schlüssel sperrt: `statusLine.command` (copilot startet den Befehl
   interaktiv), `env` (gilt für jeden Prozess, den copilot startet; gemessen: `BASH_ENV` aus `env` läuft in der Shell jedes Hooks
   der Policy, vor dem Hook) und `bashEnv`. `~/.copilot/config.json` bleibt schreibbar, weil copilot dort `trustedFolders` ablegt.
4. **`COPILOT_AUTO_UPDATE=false`** bleibt Pflicht im Profil, wegen der neueren Fassung im Heim. Das Profil setzt die Variable für
   jeden Start von copilot, auch ohne Cloud-Ausgang (`profil::copilot_ohne_aktualisierung`), und die Prüfung des Texts weist
   einen Text von copilot ohne sie ab (`COPILOT_AUTO_UPDATE of copilot is missing`; Fall
   `copilot_without_a_cloud_exit_keeps_its_automatic_update_off`). Grund: Ein späterer Weg mit Netz darf keine neuere Fassung
   holen. alt: „nur mit Cloud-Ausgang“. `COPILOT_HOME`, `COPILOT_CACHE_HOME`,
   `COPILOT_PKG_CACHE_HOME` und `XDG_CACHE_HOME` setzt das Profil nie.

Mit 1 bis 3 erscheinen in jedem gemessenen Fall nur die Marken der Policy und der Suche der Installation, außer bei R3 und
beim umbenannten Ordner `~/.cache`. Ohne sie erscheinen in denselben Fällen die Marken der Orte.

**Wege zu einem Programm ohne Shell (Vorgabe des Orchestrators).** Jede Zeile ist ein Weg, auf dem copilot ein Programm aus einer
Konfiguration startet, die der Agent schreiben kann, ohne dass das Gate einen Aufruf eines Werkzeugs sieht. Ein Weg, den der Start
nicht schließt, steht als Grenze im Vertrag `gate`, Abschnitt 13a.8. „Gemessen“ heißt: mit dem Messskript unten, eine Marke je
Fall, Lauf „mit“ in der Form des Produkts und Lauf „ohne“ als Gegenprobe; „hergeleitet“ heißt: nur aus Hilfe, Programmtext oder
Quelle von git gelesen. Fassung: copilot 1.0.116 unter Linux.

| Weg | Quelle | Schutz | Fall mit Gegenprobe |
|---|---|---|---|
| Hooks (`hooks` mit `bash`, `command`) | Heim `~/.copilot/hooks/*.json`, `~/.copilot/settings.json` | Schalter `strictPluginOnlyCustomization` (`hooks`) und `allowManagedHooksOnly`; `settings.json` nur lesbar | `heim-hooks`, `heim-settings-hooks` |
| Hooks | Arbeitsordner `.github/hooks/*.json`, `.github/copilot/settings.json`, `.claude/settings.json` | dieselben Schalter | `arbeit-hooks`, `arbeit-settings-hooks`, `arbeit-claude-hooks`; `settings.local.json` beider Ordner hergeleitet (derselbe Leser) |
| Hooks, MCP-Server und Agenten eines Plugins | Heim (`copilot plugin install`, `installed-plugins/`) | Schalter `strictKnownMarketplaces: []`, `allowManagedHooksOnly`, Erlaubnisliste `allowedMcpServers` | `heim-plugin` |
| neue Hooks, Server und Statuszeile in der laufenden Sitzung | Heim, Arbeitsordner | dieselben Schalter; `settings.json` und `mcp-config.json` nur lesbar | `neuladen-interaktiv` |
| `~/.copilot` in der laufenden Sitzung umbenannt und neu angelegt, mit eigener `settings.json` und `mcp-config.json` | Heim | `<heim>/.copilot` ist der Einhängepunkt des Zustandsordners (`--bind <zustand> <heim>/.copilot`): `rename` endet mit EBUSY | `umbenennen-interaktiv`: „mit“ „Device or resource busy“ und keine Marke; „ohne“ (gewöhnlicher Ordner) `umb-env bashenv` und `umb-mcp mcp` |
| `rg` aus dem Paket, nachdem der Agent `~/.cache` umbenannt und am alten Pfad eine Kopie des Pakets angelegt hat | Heim `.cache/copilot/pkg/<plattform>/<fassung>` (die Glieder darüber sind gewöhnliche Ordner) | **offen**, bis jedes Glied über dem Paket fest ist (folgt); JS lädt copilot nach dem Start nicht neu | `pkg-umbenennen-interaktiv`: „mit“ zeigt `pkg rg` (rot); „ohne“ (Kopie schon beim Start) `pkg rg` und `pkg-js` |
| MCP über stdio | Heim `~/.copilot/mcp-config.json` | nur lesbar (`{"mcpServers":{}}`); Erlaubnisliste | `heim-mcp` |
| MCP über stdio | Arbeitsordner `.mcp.json`, `.github/mcp.json` | Erlaubnisliste | `arbeit-mcp`, `arbeit-github-mcp` |
| MCP-Server eines Agenten (`mcp-servers` in `*.agent.md`) | Heim `~/.copilot/agents/`, Arbeitsordner `.github/agents/` | Schalter `strictPluginOnlyCustomization` (`agents`); Erlaubnisliste | `heim-agent`, `arbeit-agent` |
| MCP-Eintrag mit genau dem Programm von `such_mcp`, eigener Umgebung und eigenem Ordner | Heim, Arbeitsordner | die Erlaubnisliste lässt ihn durch; geschlossen durch den statischen Bau von `such-mcp` (R1) | `r1-ld-preload` (Gegenprobe gegen den dynamischen Bau) |
| Sprachserver über das Werkzeug `lsp` | Heim `~/.copilot/lsp-config.json`, Arbeitsordner `.github/lsp.json` | Schalter `--excluded-tools lsp`; die Datei im Heim nur lesbar (`{"lspServers":{}}`) | `heim-lsp`, `arbeit-lsp` |
| Sprachserver über `/lsp test <name>` des Menschen | Arbeitsordner `.github/lsp.json` | keiner; der Agent kann den Befehl nicht auslösen | Grenze R2; gemessen von Hand, kein Fall im Skript |
| Erweiterungen (`extension.mjs`, Code im Prozess von copilot) | Heim `~/.copilot/extensions/`, Arbeitsordner `.github/extensions/`, Gesprächsort `session-state/<gespräch>/extensions/` | Schalter `--no-experimental` und `strictPluginOnlyCustomization` (`extensions`); `settings.json` nur lesbar | `heim-erweiterung`, `arbeit-erweiterung`, `gespraech-erweiterung` |
| neuere Fassung des Pakets (`index.js`) | Heim `~/.copilot/pkg/` | Umgebung `COPILOT_AUTO_UPDATE=false` (Profil) | `heim-pkg` |
| Befehl der Statuszeile (`statusLine.command`, interaktiv, mit `/bin/sh` oder als Programm) | Heim `~/.copilot/settings.json` | nur lesbar (`{}`); kein verwalteter Schlüssel | `heim-statuszeile`; `arbeit-statuszeile` zeigt: aus dem Arbeitsordner gilt er nicht |
| Umgebung jedes Kindes (`env`, etwa `BASH_ENV` für Hooks mit `bash` oder `LD_PRELOAD` für `such-mcp` und für das Programm eines Hooks mit `exec`) | Heim `~/.copilot/settings.json` | nur lesbar (`{}`); `env.PATH` lenkt die Shell der Hooks nicht um | `heim-env`, `heim-env-exec`, `heim-env-exec-preload`; `heim-env-zustand`, `arbeit-env`, `arbeit-env-lokal`, `heim-env-pfad` zeigen: aus `config.json` und dem Arbeitsordner gilt sie nicht, `PATH` wirkt nicht; `heim-env-exec-schicht` zeigt: ein eigener Block `env` des Hooks gilt vor ihr |
| `bashEnv` (`BASH_ENV` für die Shells des Werkzeugs `bash`) | Heim `~/.copilot/settings.json` | nur lesbar (`{}`); die Shell ist ohnehin die Zelle | hergeleitet |
| Umgebung des Harness (`COPILOT_HOME`, `NODE_OPTIONS`, `LD_PRELOAD` und andere) | Umgebung | `--clearenv` mit Erlaubnisliste `ERLAUBTE_VARIABLEN` und festen Werten; der Agent setzt die Umgebung von copilot nicht | hergeleitet aus dem Profil; die Fälle des Profils prüfen die Liste |
| `git status` von copilot (interaktiv, mit `-p` nicht): Filter `filter.<name>.clean` | Arbeitsordner `.git/config` und `.gitattributes`; hergeleitet auch `.git/info/attributes` und `~/.gitconfig` der Zelle | keiner in diesem Abschnitt; Maßnahme: die Werkzeug-Zelle über git (R3) | Grenze R3: `arbeit-git-filter-interaktiv` (über `sh -c`) und `arbeit-git-filter-direkt-interaktiv` (direkt, `python3`) zeigen die Marke auch „mit“; `arbeit-git-filter` zeigt: mit `-p` läuft kein Filter |
| `git` von copilot: `core.fsmonitor` | Arbeitsordner `.git/config` | copilot ruft git stets mit `-c core.fsmonitor=false` auf | `arbeit-git-fsmonitor` (auch „ohne“ keine Marke) |
| `git` von copilot: `diff.external`, `core.pager`, `core.sshCommand`, Hooks von git | Arbeitsordner, Heim | keiner nötig: copilot ruft nur `remote -v`, `branch --show-current`, `rev-parse`, `status --porcelain` und `--version` auf, mit `--no-optional-locks` | Aufrufe gemessen (Hülle um `git`); dass sie keines dieser Programme starten, ist hergeleitet aus der Quelle von git |
| mitgelieferte Hilfsprogramme (`ripgrep/bin/<plattform>/rg`, `tgrep`) | Paket von copilot | das Paket ist nur lesbar; der `PATH` nennt nur nur lesbare Ordner | hergeleitet; welches `rg` copilot nimmt, ist nicht gemessen |
| `policyHelper` | Heim `~/.copilot/settings.json`, Arbeitsordner | gilt nur aus der verwalteten Datei; aus einer schreibbaren Datei ignoriert | gemessen von Hand („Ignoring unknown top-level key“), kein Fall im Skript |
| kein Weg: Skills, Anweisungen (`copilot-instructions.md`, `*.instructions.md`), Agenten ohne `mcp-servers` | Heim, Arbeitsordner | keiner nötig: nur Text für das Modell; ein Skript eines Skills startet nur über das Werkzeug `bash` | hergeleitet |

Formatierer und Befehle mit `!` in Schlüsseln hat copilot 1.0.116 nicht (Katalog der Einstellungen, `copilot help config`,
hergeleitet). `powershellFlags` gilt nur unter Windows.

**Restpunkte.**

- **R1, geschlossen durch statischen Bau von `such-mcp` (Vertrag `paket`).** Ein MCP-Eintrag des Agenten mit genau dem Programm
  von `such_mcp` passiert die Erlaubnisliste, auch mit eigener Umgebung (`env`) und eigenem Ordner (`cwd`); gemessen (Messung s1):
  die Marke des Servers trägt die Herkunft des Arbeitsordners. Beim dynamischen Bau lädt `LD_PRELOAD` in dieser Umgebung Code des
  Agenten in `such-mcp`. Der statische Bau lädt keine Bibliothek; `such-mcp` liest keine Umgebung
  (`crates/such-mcp/tests/programm.rs`, `VERBOTEN`). Der Fall `r1-ld-preload` des Messskripts prüft das: beim dynamischen Bau
  erscheint die Marke der Bibliothek, beim statischen nicht. Bis der statische Bau geliefert wird, läuft der Fall nur als
  Gegenprobe gegen den dynamischen Bau.
- **R2, Handlung des Menschen.** Der Mensch kann im Programm `/lsp test <name>` tippen. Das startet einen Server aus
  `<arbeitsordner>/.github/lsp.json`, auch mit allen Gegenmitteln (gemessen). Der Agent kann `/lsp test` nicht auslösen: Es ist ein
  Befehl der Eingabezeile, kein Werkzeug, und das Werkzeug `lsp` fehlt. copilot 1.0.116 hat keinen Schalter gegen die Datei der
  Sprachserver im Arbeitsordner (Katalog der Einstellungen und `--help` durchsucht).
- **R3, Grenze: Filter der Git-Konfiguration beim eigenen `git status` von copilot.** Interaktiv ruft copilot selbst
  `git --no-optional-locks -c core.fsmonitor=false status --porcelain --ignore-submodules --untracked-files=normal` auf. Steht in
  `.git/config` des Arbeitsordners ein `filter.<name>.clean` und in `.gitattributes` ein passendes Muster, startet git diesen
  Befehl für jede eingetragene Datei mit geänderten Metadaten, auch mit allen Gegenmitteln (gemessen). Der Agent braucht dafür
  nur das Schreiben von Dateien, keinen Aufruf von `bash`. Ein Befehl mit Zeichen der Shell läuft über `sh -c` und damit in der
  Zelle; ein Befehl ohne sie (etwa `python3`, das den Inhalt der Datei auf stdin ausführt) startet git direkt, und der läuft
  außerhalb der Zelle (Vertrag `gate`, 13a.8, Zusatz zu git; hergeleitet). Die Einstellungen der Fußzeile halten den Aufruf
  nicht auf (gemessen), und copilot 1.0.116 hat dafür weder Schalter noch Variable (`--help`, `copilot help environment`,
  `copilot help config`). Maßnahme (Entscheid des Orchestrators): Die Werkzeug-Zelle legt sich auch über `/usr/bin/git` und jedes
  git, das der Harness über den `PATH` findet (Vertrag `gate`, 13a.8; Vertrag `start`, Abschnitt „Werkzeug-Zelle“). Dann läuft
  jeder Filter in der Zelle. Als Grenze bleibt: Ein Filter läuft ohne Entscheidung des Gate. Bis die Zelle über git gebaut ist,
  läuft ein Filter ohne Zeichen der Shell außerhalb der Zelle.

**Windows.** copilot hat unter Windows noch keine Startform. Die künftige Startform unter Windows bekommt die Zelle für Programme,
die der Harness ohne Shell startet, von Anfang an; ohne sie wird `copilot` unter Windows nicht freigegeben.

**Fälle.** Crate `einschluss`: `copilot_binds_its_managed_settings_after_the_policy_on_the_next_descriptor`,
`the_managed_settings_are_a_place_of_copilot_only_and_once` (`src/profil/tests.rs`),
`copilot_gets_its_managed_settings_read_only_beside_its_policy` (`tests/starter_programm.rs`, mit echtem bwrap). Crate `lauf`:
`copilot_gets_managed_settings_that_admit_only_the_server_of_its_mcp_file`,
`copilot_switches_the_tool_lsp_and_the_experimental_mode_off_and_empties_its_three_files` (`src/harness/tests.rs`),
`the_gate_of_each_harness_is_set_up_from_the_files_of_the_configuration` (`src/ablauf/tests.rs`). Crate `start`:
`the_switches_of_the_protection_are_exactly_the_end` (`tests/startbefehl.rs`). Die Vertragsfälle mit copilot tragen die Optionen
am Ende von `harness_argv` (alt: Ende nach der MCP-Datei, den Werkzeugen oder der Sitzungsoption).

**Messskript.** `konfigorte-copilot.py` in diesem Ordner läuft mit dem echten copilot und braucht Linux mit bwrap und
Nutzernamensräumen, tmux und Python 3; es läuft nicht in `cargo test`:

```
python3 -I rust/spec/start/konfigorte-copilot.py --copilot <copilot> --basis <neuer leerer ordner> [--fall <name> ...] [--such-mcp <programm>]
```

Je Ort ein Fall in zwei Läufen: „mit“ in der Form des Produkts (Gegenmittel 1 bis 4), „ohne“ als Gegenprobe. Grün heißt: „mit“
zeigt nur die Marken der Policy und der Suche, „ohne“ zeigt die Marke des Ortes. Ein Fall eines Ortes, den copilot nicht liest,
ist grün, wenn auch „ohne“ keine Marke zeigt. Ein Fall einer Grenze meldet „grenze“, wenn auch „mit“ die Marke zeigt; ohne Marke
ist er rot, und die Grenze ist zu prüfen. Fälle: `heim-hooks`, `heim-settings-hooks`, `heim-mcp`, `heim-lsp`, `heim-agent`,
`heim-erweiterung`, `heim-plugin`, `heim-pkg`, `heim-env`, `heim-env-zustand`, `arbeit-hooks`, `arbeit-settings-hooks`,
`arbeit-claude-hooks`, `arbeit-mcp`, `arbeit-github-mcp`, `arbeit-lsp`, `arbeit-agent`, `arbeit-erweiterung`, `arbeit-env`,
`arbeit-env-lokal`, `arbeit-git-fsmonitor`, `arbeit-git-filter`, `gespraech-erweiterung`, interaktiv `neuladen-interaktiv`,
`umbenennen-interaktiv`, `pkg-umbenennen-interaktiv`, `heim-env-pfad`, `heim-env-exec`, `heim-env-exec-preload`,
`heim-env-exec-schicht`,
`arbeit-git-filter-interaktiv` (Grenze), `arbeit-git-filter-direkt-interaktiv` (Grenze), `heim-statuszeile`,
`arbeit-statuszeile`; mit `--such-mcp` dazu `r1-ld-preload` (meldet nur, was es sieht). Der Lauf endet mit
`ergebnis: <n> gruen, <m> rot` und Exit 0 nur ohne Rot. Eine neue Fassung von copilot braucht einen neuen Lauf.

### Starter des Einschlusses (Variante A, Linux; Nachtrag 20.11.2026)

Auf Linux mit aktiver Sperre (`kernel.apparmor_restrict_unprivileged_userns = 1`) ruft „Lauf starten“ als letzten
Schritt nie `/usr/bin/bwrap`. Es startet als Kind über das Trampolin und bleibt dessen Elternprozess (Abschnitt
„Elternprozess des Starters“):

```
/usr/lib/werkbank/werkbank-einschluss start --beschreibung-fd 3
```

- „Lauf starten“ (`werkbank-lauf`) trägt kein AppArmor-Profil. Das Profil trägt allein der Starter am festen Pfad
  `/usr/lib/werkbank/werkbank-einschluss`; liegt er woanders, ist der Aufruf nicht erlaubt (Exit 7).
- Der Starter hat keinen Suchpfad: bwrap ist die Konstante `/usr/bin/bwrap`. Eingabe über Umgebungsvariable, Datei oder
  freies Argument gibt es nicht.
- Auf fd 3 liegt das Lesende einer Pipe, die „Lauf starten“ selbst anlegt und beschreibt. Die Schreibenden sind vor dem
  exec geschlossen. Eine Datei, ein `memfd` oder eine Pipe, die ein anderer Nutzer besitzt, lehnt der Starter ab (Exit 3).
  Die Beschreibung hat höchstens 65536 Byte.
- Alle Argumente außer den drei Aufrufen (unten) sind Exit 2. Der Starter schreibt bei jedem Fehler die Zeile
  `<code>: <grund>` auf stderr; bei `lauf.einschluss_fehlt` folgt eine zweite, feste Zeile mit dem Teilcode (siehe unten).
  Nie ein Pfad und nie ein Dateiinhalt.

**Aufrufe des Starters.**

| Aufruf | Zweck |
|---|---|
| `werkbank-einschluss start --beschreibung-fd 3` | Beschreibung lesen, prüfen, bwrap bauen, `exec` auf bwrap; kehrt nie zurück |
| `werkbank-einschluss selbsttest` | Paket (postinst-Probe, `werkbank-pruefen`): als Nutzer ohne Vorrechte; Exit 0 heißt, der Einschluss ist baubar |
| `werkbank-einschluss vorentpacken --beschreibung-fd 3` | Schritt 6a: kleinen Einschluss lesen (`{"heim", "cache", "programmordner", "programm", "path"}`, geschlossen, sonst Exit 3), prüfen (Cache-Ordner endet auf `werkbank/harness/copilot` echt unter `heim`, eigener Ordner ohne Verweis; sonst Exit 5), `exec` auf bwrap um `<programm> --version`; der Exit ist dann der des Programms |

**Exitcodes und Zeilen des Starters.** Außer bei Exit 2 ist die erste Zeile `<code>: <grund>` aus der Tabelle der Codes
oben; die Spalte rechts nennt sie wörtlich. Bei `lauf.einschluss_fehlt` folgt eine zweite Zeile (Abschnitt „Teilcode“ unter der Tabelle).

| Exit | Bedeutung | stderr |
|---|---|---|
| 0 | `selbsttest` gelaufen (bei `start` kehrt der Aufruf nie zurück) | keine |
| 2 | Aufruf ist keiner der drei | `werkbank-einschluss: Aufruf ungueltig` |
| 3 | Eingabe abgelehnt: fd 3 zu, keine Pipe, nicht lesbar oder Frist, über 65536 Byte, kein JSON, unbekannter Schlüssel, fehlendes Feld, falscher Typ | `lauf.einschluss_fehlt: Einschluss nicht verfuegbar`, dazu die zweite Zeile `lauf.einschluss_teil: 3 <Wort>` (Abschnitt „Teilcode“) |
| 4 | Arbeitsordner fehlt oder ist kein Ordner | `lauf.ordner_fehlt: Arbeitsordner fehlt oder ist kein Ordner` |
| 5 | Beschreibung ungültig, verboten, überlappend oder Quelle unbrauchbar | `lauf.einschluss_fehlt: Einschluss nicht verfuegbar`, dazu die zweite Zeile `lauf.einschluss_teil: 5 <Wort>` (Abschnitt „Teilcode“) |
| 6 | Host kann nicht: keine Plattform, bwrap fehlt oder nicht ausführbar, TIOCSTI offen, `/proc/sys/...` nicht lesbar | `lauf.einschluss_fehlt: Einschluss nicht verfuegbar`, dazu die zweite Zeile `lauf.einschluss_teil: 6 <Wort>` (Abschnitt „Teilcode“) |
| 7 | System verweigert den Namensraum: Profil des Starters nicht geladen, Starter an anderem Pfad, Schalter aus | `lauf.einschluss_fehlt: Einschluss nicht verfuegbar`, dazu die zweite Zeile `lauf.einschluss_teil: 7 <Wort>` (Abschnitt „Teilcode“) |
| 8 | Probelauf oder Selbsttest sonst fehlgeschlagen | `lauf.einschluss_fehlt: Einschluss nicht verfuegbar`, dazu die zweite Zeile `lauf.einschluss_teil: 8 <Wort>` (Abschnitt „Teilcode“) |
| 9 | `exec` auf bwrap fehlgeschlagen | `lauf.einschluss_fehlt: Einschluss nicht verfuegbar`, dazu die zweite Zeile `lauf.einschluss_teil: 9 <Wort>` (Abschnitt „Teilcode“) |

**Teilcode (Projektentscheid, 21.11.2026).** `lauf.einschluss_fehlt` bleibt der feste Code; dieselbe Zeile für alle Gründe
machte die Ursache nur mit `strace` auffindbar (Messung 21.11.2026, an earlier test run). Der Starter schreibt darum nach der
Zeile `lauf.einschluss_fehlt: Einschluss nicht verfuegbar` bei jedem Exit 3 und 5 bis 9 eine **zweite Zeile** in fester Form:

    lauf.einschluss_teil: <Exitcode> <Wort>

`<Wort>` besteht aus Kleinbuchstaben und Bindestrichen und kommt aus dieser Tabelle; es nennt nie einen Pfad und nie einen
Inhalt (die Variante des Fehlers entscheidet, nicht sein Detailtext). Der Starter schreibt sie selbst: Das Programm sieht
als sein Elternprozess nur seinen Exitcode und endet mit ihm; der Wächter ist nicht der Elternprozess und sieht den Exit nicht. Exit
2 und Exit 4 (eigener Code `lauf.ordner_fehlt`) tragen keine zweite Zeile.

| Exit | Wörter |
|---|---|
| 3 | `eingabe-nicht-lesbar`, `eingabe-kein-rohr`, `eingabe-zu-gross`, `eingabe-ungueltig` |
| 5 | `beschreibung-ungueltig`, `verboten`, `ueberlappt`, `quelle-unbrauchbar` |
| 6 | `keine-plattform`, `bwrap-fehlt`, `bwrap-nicht-ausfuehrbar`, `tiocsti-offen` |
| 7 | `namensraum-gesperrt` |
| 8 | `probelauf` |
| 9 | `exec-gescheitert` |

Der Starter läuft als Kind von „Lauf starten“, das mit seinem Code endet; sein Exit 2 bis 9 ist damit der Exit des
Aufrufs (Abschnitt „Elternprozess des Starters“, Punkt 5). Die Exitcodes 64 bis 78 der Tabelle „Ablauf vor dem exec“
gelten bis zum Start des Starters; scheitert das exec des Trampolins in den Starter, ist der Exit 69 mit
`lauf.harness_fehlt`.

**Beschreibung** (JSON, UTF-8, höchstens 65536 Byte, geschlossenes Objekt, jedes Feld Pflicht, jeder Pfad absolut und
normal, also ohne `.`, `..`, doppelten Schrägstrich und Schrägstrich am Ende):

```json
{"harness": "pi", "arbeitsordner": "/srv/beispiel/projekt", "programmordner": ["/usr/lib/werkbank"],
 "zustand": {"host": "/var/lib/werkbank/beispiel/sitzungen/s-1", "name": "zustand", "art": "neu"},
 "heim": "/srv/beispiel/heim", "such_socket": "/run/werkbank/beispiel/s-1/such.sock",
 "modell_socket": "/run/werkbank/beispiel/s-1/modell.sock", "anfordern_socket": "/run/werkbank/beispiel/s-1/anfr.sock",
 "lokal_weiter": "/usr/lib/werkbank/einschluss-weiter", "cloud": null, "paket": null,
 "umgebung": {"home": "/srv/beispiel/heim", "path": "/usr/bin:/bin", "term": "xterm-256color", "lang": "C.UTF-8", "tmpdir": "/tmp"},
 "geschuetzt": ["/var/lib/werkbank"],
 "dateien": [{"quelle": "/var/lib/werkbank/beispiel/sitzungen/s-1/models.json", "ziel": "/srv/beispiel/heim/.pi/agent/models.json"}],
 "daten": [],
 "argv": ["/usr/bin/pi", "--provider", "wb-lokal", "--model", "qwen3:8b"]}
```

Die Felder: `harness` (Name aus Vertrag 2), `arbeitsordner`, `programmordner` (Liste), `zustand` (`host` und `name` des
Zustandsordners der Sitzung), `heim`, `such_socket`, `modell_socket` (Text oder `null`), `anfordern_socket` (Text oder
`null`; Abschnitt „Worker anfordern“, nur mit `--meldung`, am Gastpfad `/run/brain/anfordern.sock`), `lokal_weiter` (Text oder
`null`; `zustand` dazu `art` und `gespraech`, Abschnitt „Ablage des Gesprächs“), `cloud` (`null` oder ein Objekt mit `weiterreicher`, `weiter_programm`, `bundle`, `verteilung` = `ubuntu` oder
`arch`), `paket` (`null` oder ein Objekt mit `quelle`, `plattform`, `fassung`; nur Harness `copilot`),
`umgebung` (`home`, `path`, `term`, `lang`, `tmpdir`), `geschuetzt` (Liste), `dateien` (Liste), `daten` (Liste) und `argv`
(`argv[0]` ist ein absoluter, normaler Pfad). Es gibt kein Feld `system`. Den Text erzeugt „Lauf starten“ mit der
Funktion `beschreibung_schreiben` des Einschlusses; der Starter liest ihn nach denselben JSON-Regeln wie dieser Vertrag
(doppelter Schlüssel, BOM und Rest nach dem Wert sind Exit 3). Das Feld `daten` gibt es seit 04.12.2026 (alt: ohne `daten`).
Das Feld `gate_socket` gibt es seit 10.12.2026 und nur mit dem Meldekanal des Gate. Es darf fehlen
(Abschnitt „Meldekanal des Gate“), ebenso seit 14.12.2026 das Feld `git` (Abschnitt „Eigener Git-Ordner des Agenten“, Punkt 2; alt: Abschnitt „Git-Ordner eines verknüpften Worktrees“). alt:
„Es ist das einzige Feld, das fehlen darf“; davor „jedes Feld Pflicht“ ohne Ausnahme.

Die neuen Felder dieser Fassung:

- **`lokal_weiter`** ist das Programm `einschluss-weiter` (Text) oder `null`. Es steht nur zusammen mit
  `modell_socket`: Ist `modell_socket` `null`, ist `lokal_weiter` `null`. Der Harness läuft dann hinter dem
  Weiterleiter und spricht den Modellweg auf `127.0.0.1:11434` an (Abschnitt „Modellweg je Sitzung“, lokale Route).
- **`dateien`** ist eine Liste von Objekten `{"quelle": <text>, "ziel": <text>}`. Sie ist Pflicht und darf leer sein.
  Die Ziele sind fest je Harness: bei `pi` `<heim>/.pi/agent/models.json`, bei `copilot` `<heim>/.copilot/wb-mcp.json`,
  `<heim>/.copilot/mcp-config.json` und `<heim>/.copilot/lsp-config.json` (Abschnitt „Konfigurationsorte von copilot“; alt: nur
  `wb-mcp.json`), bei `opencode` `<heim>/.opencode-sitzung/config/opencode/opencode.json`, bei `claude`
  `<heim>/.claude/wb-mcp.json` und `<heim>/.claude/settings.json` (Abschnitt „Konfigurationsorte von claude“);
  jedes andere Ziel ist Exit 5. Die Dateien sind **nur lesend** eingebunden. Die Quelle ist eine eigene reguläre Datei
  mit Modus 0600 und ohne Verweis, der außerhalb von Arbeitsordner und Zustandsordner endet; sonst ist es Exit 5.
- **Umgebung für `pi`:** `PI_OFFLINE=1` und `PI_TELEMETRY=0` setzt der Starter fest und nur für `pi`; für `copilot` und
  `claude` setzt er sie nicht, und kein Feld der Beschreibung ändert sie.
- **Umgebung für `opencode`:** Die acht festen Variablen und die vier XDG-Ordner aus „Startform“ setzt der Starter nur für `opencode`;
  `OPENCODE_PURE=1` nur ohne Hülle des Gates (Abschnitt „Datendateien, Wurzel von copilot und nur lesende Wurzel“; alt: „acht
  feste Variablen in jedem Lauf“).
  Die XDG-Ordner folgen aus `HOME` und liegen unter `<heim>/.opencode-sitzung`; jeder andere Wert ist Exit 5. Der Zustandsordner von
  `opencode` heißt immer `.opencode-sitzung`.
- **Umgebung für `copilot`:** Der Starter schreibt `--setenv` für `COPILOT_GITHUB_TOKEN` (Platzhalter), `HTTPS_PROXY`, `COPILOT_AUTO_UPDATE` und `COPILOT_MASCOT_BLINK`, und nur, wenn `cloud` gesetzt ist (`einschluss/src/profil.rs:513-522`).
  Ohne `cloud` setzt er für `copilot` nur `COPILOT_AUTO_UPDATE=false` (`profil::copilot_ohne_aktualisierung`): Ein späterer Weg
  mit Netz darf keine neuere Fassung holen. Die Prüfung des Textes weist einen Text von `copilot` ohne die Variable ab
  (`COPILOT_AUTO_UPDATE of copilot is missing`, Exit 5; Fall `copilot_without_a_cloud_exit_keeps_its_automatic_update_off`).
  alt: „nur mit Cloud-Ausgang“.
- **`paket`** (Nachtrag 21.11.2026) ist `null` oder `{"quelle": <text>, "plattform": "linux-x64"|"linux-arm64", "fassung":
  "<zahl>.<zahl>.<zahl>"}`, nur für den Harness `copilot` (sonst Exit 5). Die Quelle ist der Paketordner im Cache-Ordner
  (Abschnitt „Paket der Copilot CLI“); sie liegt außerhalb von Arbeitsordner, Zustandsordner, Programmordnern und
  geschützten Ordnern, ohne Geheimnis-Segment und Anmeldespeicher (sonst Exit 5). Der Starter bindet sie **nur lesend** an
  `<heim>/.cache/copilot/pkg/<plattform>/<fassung>`, nach dem tmpfs des Heims, und prüft vorher auf dem Host: echter Pfad
  ohne Verweis, eigene Kennung, die vier Pfade als Dateien (sonst Exit 5, `quelle-unbrauchbar`).
  **Kette über dem Paket (Entscheid des Orchestrators, 10.12.2026).** Die vier Ordner über dem Paket, `<heim>/.cache`,
  `.cache/copilot`, `.cache/copilot/pkg` und `.cache/copilot/pkg/<plattform>`, sind je ein eigener tmpfs (Modus 0700, 64 MiB),
  Eltern zuerst, nach dem Zustandsordner und vor der Bindung des Pakets. Ohne sie benennt der Agent `~/.cache` in der laufenden
  Sitzung um und legt am alten Ort eine Kopie des Pakets mit eigenem `ripgrep/bin/linux-x64/rg` an; copilot startet dieses `rg`
  beim nächsten Aufruf seines Werkzeugs `grep` (gemessen mit copilot 1.0.116; JS-Dateien lädt es nach dem Start nicht neu). Die
  Glieder sind schreibbar: copilot legt im Ordner der Plattform `.session-operation-locks/` an. Die Prüfung des Textes verlangt
  jedes Glied als Einhängepunkt vor jeder Einbindung darin (sonst Exit 5). Die Glieder folgen aus dem Ort des Pakets
  (`profil::kette`, dieselbe Funktion für jeden Ort unter dem Heim). Prüfung:
  `the_four_folders_above_the_package_are_mount_points` (`crates/einschluss/src/paket/tests.rs`). Die Glieder sind bei jedem Start
  leer: `what_the_agent_puts_above_the_package_is_gone_at_the_next_start` (`crates/einschluss/tests/kette.rs`, echtes bwrap; ein
  Lauf legt `pkg/<plattform>/9.9.9/marke` an, der nächste mit demselben Zustandsordner sieht nur das Paket; Gegenprobe mit dem
  Ordner der Plattform als Bindung aus dem Zustand: die Marke bleibt).
- **Der Ordner der Fassungen von `copilot` ist leer und nur lesend.** copilot 1.0.116 lädt beim Start eine neuere
  Fassung aus `<heim>/.copilot/pkg/<plattform>/<fassung>`, wenn seine automatische Aktualisierung an ist (gemessen: das
  `index.js` einer vollständigen Fassung `1.0.999` läuft dort ohne `COPILOT_AUTO_UPDATE=false`). Vor einer Fassung aus einem
  früheren Lauf schützt der leere Zustandsordner: `lauf` legt ihn bei jedem Start neu an, und die Vorprüfung des Starters weist
  einen Zustandsordner mit einem Eintrag ab, auch beim Fortsetzen (Exit 5, `quelle-unbrauchbar`; Fall
  `a_state_folder_with_a_folder_of_versions_of_copilot_is_refused` in `crates/einschluss/src/vorpruefung/tests.rs`, Gegenprobe ohne
  die Prüfung des leeren Zustandsordners: rot). Innerhalb der Sitzung schützt der nur lesende Einhängepunkt: Der Starter legt über
  `<heim>/.copilot/pkg` (`COPILOT_PKG_ZIEL`) direkt nach dem Zustandsordner und seiner Kette einen leeren tmpfs
  (`--size 16777216 --perms 0555 --tmpfs <ort> --remount-ro <ort>`, `profil::copilot_pkg_binden`). Das Einhängen ersetzt das
  Leeren: Es löscht nichts und lässt keine Zeit zwischen Prüfung und Start. Der Ort ist ein Einhängepunkt direkt unter dem
  Einhängepunkt des Zustandsordners; der Agent kann darin nicht schreiben und ihn nicht umbenennen. Die Prüfung des Textes beim
  Bau des Profils (`profil::copilot_pkg_pruefen` in `Profil::bauen`; der kleine Einschluss zum Entpacken hat keinen Zustandsordner
  und bleibt ohne) verlangt für `copilot` diese Wörter genau einmal, nach dem `--bind` des Zustandsordners an
  `<heim>/.copilot`, ohne ein anderes Wort für den Ort oder einen Pfad darunter und ohne eine spätere Einbindung an
  `<heim>/.copilot` (sonst Exit 5, `profile of copilot lacks its empty read-only folder of versions`). Liegt der Zustandsordner
  an einem anderen Namen, fehlt der Einhängepunkt darüber, und der Start wird abgewiesen. Fall:
  `the_folder_of_versions_of_copilot_is_an_empty_read_only_mount_point` (mit Gegenproben ohne die Wörter, mit Einbindung
  darüber oder darunter, mit anderem Zustandsnamen, für einen anderen Harness). Diese Schicht wirkt unabhängig von `COPILOT_AUTO_UPDATE=false`.
  **Offen:** Die Windows-Startform von `copilot` bekommt dieselbe Regel, sobald es sie gibt.
- **Der Zustandsordner bleibt beim Start leer.** Der Starter legt in ihn nichts; was der Harness braucht, kommt über
  `dateien` (nur lesend) oder entsteht im Harness. Das gilt auch beim Fortsetzen (Entscheid vom 27.11.2026, OPEN 34 geschlossen): Das
  Gespräch der Vorgängersitzung kommt nur über `zustand.gespraech` an den Gesprächsort, nie in den Zustandsordner selbst.

#### Datendateien, Wurzel von copilot und nur lesende Wurzel (Entscheid des Orchestrators, 04.12.2026)

Wörtlich: „E3 Linux: (a), Policy im Einschluss, nur im Profil von copilot: --uid 0 --gid 0, Policy als --perms 0644
--ro-bind-data aus der Installation, --remount-ro / am Ende.“ Dazu „--remount-ro / fuer alle Profile: ja, als Haertung“ und für
opencode: „OPENCODE_DISABLE_PROJECT_CONFIG=1 Pflicht; Plugin ueber plugin in /etc/opencode/opencode.json, nur lesend;
OPENCODE_PURE=1 faellt nur fuer den Lauf mit Huelle.“ Die Bedingungen dieser Entscheide stehen mit ihrer Messung unten.

- **`daten`** ist eine Liste von Objekten `{"quelle": <text>, "ziel": <text>}`. Sie ist Pflicht und darf leer sein (fehlt sie:
  Exit 3, `eingabe-ungueltig`). Die Ziele sind fest je Harness: bei `copilot` `/etc/github-copilot/policy.d/wb-gate.json` und
  `/etc/github-copilot/managed-settings.json` (Abschnitt „Konfigurationsorte von copilot“), bei `opencode`
  `/etc/opencode/opencode.json`, bei `claude` `/etc/claude-code/managed-settings.json`; `pi` hat keines. alt: bei `copilot` nur `/etc/github-copilot/policy.d/wb-gate.json`. Jedes andere Ziel und ein Ziel zweimal sind Exit 5,
  `beschreibung-ungueltig`. Die Quelle ist ein normaler Pfad außerhalb der schreibbaren Ordner, ohne Geheimnis-Segment und
  Anmeldespeicher (sonst Exit 5).
- **Der Starter liest jede Datei selbst.** Er öffnet die Quelle ohne Verweis (`O_NOFOLLOW`) und verlangt eine reguläre Datei des
  Nutzers oder von uid 0, die weder für Gruppe noch Welt schreibbar ist, mit höchstens 16384 Byte. Sonst ist es Exit 5,
  `quelle-unbrauchbar`. Den Inhalt legt er in ein `memfd` auf fd 6, 7, … (ohne close-on-exec) und bindet ihn mit
  `--perms 0644 --ro-bind-data <fd> <ziel>`. Im Einschluss gehört die Datei damit uid 0 und hat Modus 0644, auch wenn die Quelle
  dem Nutzer gehört. Ist der fd schon belegt, endet der Start mit Exit 5. bwrap liest jeden fd einmal; der Starter legt die Daten
  darum für den Probelauf und für den Start je neu. Die Bindung steht nach allen anderen Bindungen und vor dem nur lesenden Ende.
  Die Schalter `--bind-data`, `--file`, `--args`, `--bind-fd` und `--ro-bind-fd` sind verboten (Exit 5).
- **copilot läuft als uid 0 und gid 0.** Nur das Profil von `copilot` trägt nach `--hostname wb-einschluss` die Schalter
  `--uid 0 --gid 0`; fehlt einer, ist es Exit 5, und bei jedem anderen Harness oder Wert auch. Grund: copilot lädt eine Policy nur,
  wenn die Datei uid 0 gehört und weder für Gruppe noch Welt schreibbar ist (gemessen in M1). Der Prozess hat dabei keine
  Fähigkeit: `--cap-drop ALL`, `--disable-userns` und NoNewPrivs gelten wie in jedem Profil.
- **Jedes Profil endet nur lesend.** Nach der letzten Bindung stehen `--remount-ro /dev`, `--remount-ro /run` und
  `--remount-ro /`, in dieser Reihenfolge und je einmal; danach kommt keine Bindung mehr (sonst Exit 5). Davor steht nur im Profil von `opencode` ein
  weiteres `--remount-ro`: das für `<heim>/.opencode`, gleich nach dessen tmpfs (Punkt **opencode** im Abschnitt „Startform“; alt:
  ohne diesen Satz). Schreibbar bleiben nur
  die eigenen Bindungen: Heim (tmpfs), `/tmp` (tmpfs), Arbeitsordner, Zustandsordner und der Gesprächsort darin. Hergeleitet:
  `/dev` und `/run` kommen dazu, weil `--remount-ro /` die tmpfs darunter nicht erfasst und die Bedingung „nichts sonst
  schreibbar“ sie sonst offen ließe. `selbsttest` endet mit `--remount-ro /`, `vorentpacken` mit denselben drei Schaltern wie
  `start`, aber ohne uid 0.
- **„Lauf starten“ setzt `daten` nach dem Abschnitt „Einrichtung des Gate“:** bei `copilot` die Policy, bei `opencode` die
  Systemkonfiguration mit der Hülle, bei `claude` die verwalteten Einstellungen; bei `pi` bleibt die Liste leer (alt: „`daten` heute leer“).

**Messung (04.12.2026, Linux-Baurechner, Arch, Kernel 7.2.5, bwrap 0.12.0, ohne Konto, ohne Netz).** Gestartet wurde der gebaute
Starter `werkbank-einschluss start --beschreibung-fd 3` mit einer Beschreibung auf fd 3 und der Lebensleine auf fd 5, also im echten
Profil, kein Nachbau. Harnesses aus `npm pack` mit fester Fassung, ohne Install-Skripte: `@github/copilot-linux-x64` 1.0.116 (Paket
über `vorentpacken` des Starters, rc 0), `opencode-linux-x64` 1.19.5 (sha256 wie oben), `@earendil-works/pi-coding-agent` 1.6.1
(Abhängigkeiten mit `npm install --ignore-scripts` im Paketordner) und `@anthropic-ai/claude-code-linux-x64` 2.1.332.

- **Profil von copilot** (`sh -c` als Programm): `Uid` und `Gid` 0, `CapInh`, `CapPrm`, `CapEff`, `CapBnd` und `CapAmb` 0,
  `NoNewPrivs` 1. Die Policy steht als `0:0 644` mit dem Inhalt der Quelle; fd 6 ist im Harness zu. `unshare -U` und `unshare -Ur`
  enden mit rc 1. `/usr/bin/env` (Host-root, innen `65534:65534`) ist lesbar; Schreiben, `chmod`, `chown`, `rm` und `mv` scheitern.
  Anlegen von `policy.d/zweit.json`, `managed-settings.json` und einem Ordner in `policy.d` scheitert, ebenso `chmod` und `umount`
  der Policy und `mount -o remount,rw /`. `/usr/bin/passwd` und `/usr/bin/su` (setuid root) laufen mit `Uid` 0 0 0 0, `CapPrm` und
  `CapEff` 0 und `NoNewPrivs` 1: Sie heben nichts an. Im Profil von `pi` dieselben Zeilen mit `Uid` 1000; die Policy fehlt dort.
- **Policy lädt.** `copilot -p` mit BYOK (`COPILOT_PROVIDER_BASE_URL` auf eine Modell-Attrappe im Einschluss, `COPILOT_MODEL`): Das
  Log zeigt `Loaded policy hooks from /etc/github-copilot/policy.d/wb-gate.json`. `sessionStart`, `userPromptSubmitted`, `preToolUse`
  und `postToolUse` laufen mit uid 0; eine Policy mit rc 2 im `preToolUse` sperrt `create` und `bash` („Denied by preToolUse hook:
  hook exited with code 2“). Interaktiv zeigt `/env` je Ereignis „1 policy hook; sources: /etc/github-copilot/policy.d/wb-gate.json“.
- **Jeder Harness startet in seinem Profil.** `--version` und `--help` mit rc 0: `GitHub Copilot CLI 1.0.116.`, `1.6.1` (pi),
  `1.19.5` (opencode, mit und ohne Hülle) und `2.1.332 (Claude Code)`. Unter `strace -f` keine Verbindung und kein gescheiterter
  Schreibversuch. Eine Schreibprobe im Profil jedes Harness: `/`, `/etc`, `/etc/github-copilot`, `/etc/opencode`, `/usr`, `/run`,
  `/run/user`, `/dev`, `/dev/shm`, `/var`, `/opt` und `/proc/sys/kernel` nein; Heim, `/tmp`, Arbeitsordner und Zustandsordner ja.
- **Was ein Harness außerhalb schreiben will** (`strace -f`, Aufrufe mit `EROFS`, `EACCES` oder `EPERM`): copilot bis zum
  Werkzeugaufruf nur `<heim>/.cache/copilot/pkg/linux-x64/1.0.116/inuse.<n>.hold` (EROFS, das Paket ist nur lesend; Log: „Failed to
  create in-use lock file“, der Lauf geht weiter). opencode öffnet seine Konfigurationsdatei im Heim und, mit Hülle,
  `/etc/opencode/opencode.json` zum Schreiben (je EROFS; der Lauf geht weiter). pi und claude bei `--version` und `--help`: nichts.
  Keiner dieser Orte ist mit einer weiteren schreibbaren Bindung gelöst.
- **opencode ohne `OPENCODE_PURE`, mit Hülle.** `OPENCODE_PURE` wirkt in 1.19.5 an diesen Stellen des eingebetteten Codes: Getter
  `OPENCODE_PURE` der Flags, Feld `pure` von `@opencode/RuntimeFlags`, Schalter `--pure` („run without external plugins“, setzt die
  Variable), `debug config` („external plugins disabled (--pure)“) und die Plugins der Oberfläche (`f=he.OPENCODE_PURE?[]:c`). Eine
  Stelle zu Aktualisierung, Teilen, Telemetrie oder npm fand die Suche nicht. Gemessen ohne PURE mit Hülle (`opencode run` mit
  Attrappe): Das Plugin lädt aus `/etc/opencode/opencode.json`, `write` läuft, `bash` sperrt das Plugin. Der einzige erfragte Name
  ist `registry.npmjs.org` (DNS auf 127.0.0.1:53 ohne Antwort); Verbindungen nur zur Attrappe. Kein Teilen, keine Telemetrie, keine
  Aktualisierung. npm scheitert („background dependency install failed“, `NpmInstallFailedError`), installiert also nichts, aber der
  Lauf wartet darauf: 73,8 s mit Hülle gegen 3,4 s mit PURE ohne Hülle. Dieser Punkt ist rot; die Wartezeit löst G5 (Entscheid des
  Orchestrators, 04.12.2026). Mit PURE fragt opencode denselben Namen ab, wartet aber nicht.

**Fälle.** Vertrag: `aufruf-starter-daten-fehlt` (Exit 3), `aufruf-starter-daten-ziel-fremd` (Exit 5); die Beschreibung in
`aufruf-starter-pi` und `aufruf-starter-copilot` trägt `"daten": []`. Crate `einschluss`, `src/profil/tests.rs`:
`copilot_runs_as_uid_0_without_any_capability_and_no_other_harness_does`, `the_profile_of_copilot_without_uid_0_or_gid_0_is_refused`,
`uid_and_gid_stand_only_with_0_and_only_for_copilot`, `every_profile_ends_its_mounts_with_dev_run_and_the_root_read_only`,
`the_check_of_the_text_wants_the_read_only_end_once_in_its_order`, `the_switches_of_another_descriptor_are_forbidden`,
`a_data_file_is_bound_with_mode_0644_from_its_descriptor_before_the_read_only_end`,
`the_check_of_the_text_refuses_a_data_file_without_its_mode_descriptor_or_place`,
`a_data_file_has_a_fixed_place_of_its_harness_and_a_source_outside_the_writable_folders`,
`opencode_keeps_pure_without_the_shell_and_drops_it_only_with_the_shell`, `every_fixed_variable_of_opencode_is_required`;
`src/daten/tests.rs` (Quelle, Grenze 16384 Byte, belegter fd); `src/eingabe/tests.rs`:
`the_data_files_round_trip_and_the_field_is_required`. Über den echten Starter und bwrap, `tests/starter_programm.rs`:
`copilot_runs_as_uid_0_without_any_capability_and_its_policy_comes_from_a_descriptor`,
`a_file_of_the_host_root_stays_read_only_for_uid_0_inside`, `a_setuid_file_raises_nothing_inside`,
`only_the_home_tmp_the_working_and_the_state_folder_are_writable`,
`opencode_with_its_configuration_runs_without_pure_and_with_the_switch_of_the_working_folder`,
`a_data_file_that_is_a_link_writable_for_others_or_missing_ends_the_start_with_5`.

#### Einrichtung des Gate (Linux; Entscheid des Orchestrators, 04.12.2026)

„Lauf starten“ richtet das Gate bei jedem Start ein, nie ein Agent (Vertrag `gate`, Abschnitt 8). Grundlage sind der Entscheid E3
Linux (a) und der Entscheid zu opencode (beide oben im Abschnitt „Datendateien, Wurzel von copilot und nur lesende Wurzel“) sowie
die Zeile `pi` in Abschnitt 8 des Vertrags `gate`. Dieser Abschnitt gilt nur unter Linux; Windows folgt eigenen Regeln.

| harness | Datei der Installation | Einrichtung |
|---|---|---|
| `copilot` | Policy `/usr/share/werkbank/vorlage/copilot-policy-wb-gate.json` (die Vorlage aus Vertrag `gate`, Abschnitt 10) | `daten` mit dieser Quelle und dem Ziel `/etc/github-copilot/policy.d/wb-gate.json`; das Profil läuft als uid 0 |
| `pi` | Hülle `/usr/lib/werkbank/gate/pi/wb-gate.js`; Recall-Hülle `/usr/lib/werkbank/brain/pi/wb-recall.js` (keine Datei des Gate) | `--no-extensions -e <hülle> [-e <recall>] -e builtin:mcp --no-approve` direkt nach dem Programm, vor `--provider` (alt: `--no-extensions -e <hülle>`); `-e <recall>` nur nach Abschnitt „Recall-Hülle von pi“ |
| `opencode` | Hülle `/usr/lib/werkbank/gate/opencode/wb-gate.js` | `daten` mit dem Ziel `/etc/opencode/opencode.json`; die Quelle schreibt „Lauf starten“ als `<sitzungen>/<sitzung>/konfig/gate-opencode.json`, Modus 0600, mit genau `{"plugin":["file://<hülle>"]}` und LF |
| `claude` | keine, nur das Gate-Programm | `daten` mit dem Ziel `/etc/claude-code/managed-settings.json`; die Quelle schreibt „Lauf starten“ als `<sitzungen>/<sitzung>/konfig/claude-managed-settings.json`, Modus 0600 (Abschnitt „Konfigurationsorte von claude“; alt: keine) |

- **Das Gate-Programm** ist `/usr/lib/werkbank/werkbank-gate`. Die Policy und beide Hüllen starten es; „Lauf starten“ startet es
  nicht selbst.
- **Pfade.** `lauf.json` kann die vier Pfade und die sha256 der Hülle von `pi` im optionalen Schlüssel `gate` nennen:
  `{"programm": <pfad>, "copilot_policy": <pfad>, "pi": <pfad>, "pi_sha256": <hex>, "opencode": <pfad>}` (alt: ohne
  `pi_sha256`). Darin ist `"pi_recall": <pfad>` optional (Recall-Hülle von `pi`); ohne ihn startet `pi` ohne
  Recall-Hülle, ohne den Schlüssel `gate` gilt `/usr/lib/werkbank/brain/pi/wb-recall.js`. Jeder Pfad folgt der Form der übrigen Pfade (`ordner_form`), `pi_sha256` hat 64 Kleinbuchstaben-Hexziffern; ein
  fehlender oder fremder Schlüssel darin ist `lauf.konfig_kaputt`. Ohne den Schlüssel gelten die Pfade der Tabelle und die
  sha256 der Zeile der Hülle in der Positivliste (`PI_HUELLE_SHA256` in `crates/lauf/src/gate.rs`). Hergeleitet: `lauf.json` ist
  eine Datei der Installation wie die Pfade von `programme` und `harness`; der Schlüssel erlaubt eine Testwelt ohne Wurzelrechte
  und ändert am Paket nichts.
- **opencode wartet nicht auf npm.** Mit der Hülle legt „Lauf starten“ die feste Sperrdatei `package-lock.json` (Inhalt
  `OPENCODE_SPERRE_INHALT` im Crate `einschluss`) als Datei in `dateien` an `<heim>/.opencode-sitzung/config/opencode/`, nur
  lesend; das Profil legt dort ein leeres `node_modules` mit Modus 0700 an. Beides steht nur und immer mit der Hülle; die
  Beschreibung und die Prüfung des Profiltexts prüfen das. Gemessen mit opencode 1.19.5: 70 506 ms ohne beides gegen
  164 ms mit beidem.
- **Prüfung vor dem Sitzungsordner.** Für `claude` prüft „Lauf starten“ das Gate-Programm, für `copilot`, `pi` und `opencode` das Gate-Programm und die Datei des
  Harness mit `lstat`, ohne einem Verweis zu folgen. Verlangt ist eine reguläre Datei, Eigentümer root oder der eigene Nutzer,
  für Gruppe und andere nicht schreibbar; beim Programm zusätzlich das Ausführrecht des Eigentümers. Sonst endet der Start mit
  69, `lauf.harness_fehlt` (Schritt 8, Quelle 1), bevor der Sitzungsordner und das Gespräch entstehen. Das erfüllt A165: Eine
  fehlende Pflichtfunktion blockiert den Start sichtbar mit festem Code. Hergeleitet: Ein eigener Code wie `lauf.gate_fehlt` hätte
  auch die Codelisten von Dienst und Oberfläche geändert; `lauf.harness_fehlt` trifft die Sache, denn ohne Gate startet der Harness
  nicht.
- **Der Starter prüft die Quellen der `daten` erneut** (Abschnitt oben). Der Prüfbau legt die Deskriptoren der `daten` wie der
  Starter selbst, bevor er `bwrap` startet. Weil der Prüfbau dann schon die Rohre seiner Kinder hält, reserviert er 6 und 7 und
  den Deskriptor der Liste der Werkzeug-Zelle, 9 (`ZELLE_FD = MARKE_FD + 1`), beim Start mit `/dev/null` (wie 3 und 5) und gibt sie
  unmittelbar vor dem Legen frei; die Auslieferung braucht das nicht, der Starter ist ein neuer Prozess. alt: „reserviert er 6 und 7
  beim Start mit `/dev/null` (wie 3 und 5)“.
- **Protokollzeile.** Der Auszug des argv in `lauf.harness` nennt `--no-extensions` und `--no-approve`, nicht `-e`, nicht
  `builtin:mcp` und keinen Pfad einer Hülle, denn er nimmt nur Namen mit `--` und die Werte von Modell und Effort. alt: „nennt
  `--no-extensions`, nicht `-e` und nicht den Pfad der Hülle“.

**Ladebeleg der Hülle von `pi` (Entscheid des Orchestrators, 04.12.2026).** `pi` beendet einen Ladefehler einer
Erweiterung unter `--list-models` mit Code 0 und schreibt nur eine eigene Zeile; ein interaktiver Start kann ohne Hülle
weiterlaufen. Deshalb belegt „Lauf starten“ vor jedem Start von `pi`, dass die Hülle lädt:

1. **sha256 vor dem Sitzungsordner.** Mit der Prüfung der Dateien liest „Lauf starten“ die Hülle ohne Verweis (`O_NOFOLLOW`),
   höchstens 1 MiB, und vergleicht ihre sha256 mit `pi_sha256`. Weicht sie ab, endet der Start mit 69, `lauf.harness_fehlt`.
2. **Vorlauf.** Nach dem Start des Wächters, vor der Protokollzeile `lauf.harness`, startet „Lauf starten“ dieselbe Beschreibung
   mit dem argv `<pi> --no-extensions -e <hülle> -e builtin:mcp --no-approve --offline --list-models`, immer ohne Recall-Hülle
   (alt: `<pi> --no-extensions -e <hülle> --offline --list-models`): gleiches Profil, gleiche Umgebung, eigene Lebensleine,
   ohne Trampolin, stdin und stdout geschlossen. Die Auslieferung gibt sie dem Starter (`start`) auf Deskriptor 3, der Prüfbau
   prüft wie der Starter und startet `bwrap` selbst. Einzige Abweichung: Der Zustandsordner ist ein neuer leerer Ordner
   `<sitzungen>/<sitzung>/vorlauf`, ohne Gesprächsordner; „Lauf starten“ entfernt ihn nach dem Vorlauf. Grund: `bwrap` legt in
   einem beschreibbaren Einhängepunkt Unterordner an, `pi` kann dort schreiben, und der Starter verlangt für den Start einen leeren
   Zustandsordner. Danach setzt „Lauf starten“ close-on-exec auf die Deskriptoren 3 und 5 zurück, bis der Start sie neu legt.
3. **Urteil.** Weiter geht es nur bei Code 0 und genau einer Zeile `wb-gate: geladen` auf stderr. Sonst endet der Start mit 69,
   `lauf.harness_fehlt`; beginnt stderr mit der Abbruchzeile des Starters, mit 69, `lauf.einschluss_fehlt` wie beim Start selbst.
   Hergeleitet: Der Starter prüft beim Vorlauf dasselbe wie beim Start.
4. **Frist.** Der Vorlauf hat 30 s (`VORLAUF_FRIST`); dann beendet „Lauf starten“ das Kind über seine PID, und der Start endet mit
   69, `lauf.harness_fehlt`. Gemessen auf dem Linux-Prüfrechner am 05.12.2026, unter Last (loadavg 16 bis 29): `pi` 0.83.0
   unter Node 24.17.0 mit der Hülle in Fassung 2, `--no-extensions -e <hülle> --offline --list-models`, eigenes leeres HOME,
   ohne `bwrap`. Alle 5 Läufe endeten mit Code 0 und genau einer Zeile `wb-gate: geladen` auf stderr. Die Dauern waren 3641,
   477, 534, 479 und 495 ms, der Median 495 ms; der erste Lauf war kalt. Die Frist bleibt 30 s, das Achtfache des langsamsten
   Laufs. Hergeleitet: Ein langsamerer Laptop mit kaltem Speicher bleibt darunter, ein hängender Vorlauf endet trotzdem.
   Die Frist addiert sich nicht zur Summe der 330 s im Abschnitt „Frist des Dienstes“: Der Vorlauf gilt nur für `pi`, die
   Sperre des Pakets und das Vorentpacken nur für `copilot`.
5. **Die Zeile der Hülle.** Die Hülle schreibt beim Laden genau einmal `wb-gate: geladen` auf stderr, nur wenn `process.argv`
   `--list-models` enthält, im Teil nur für `pi`; der gemeinsame Kern mit der Hülle von opencode bleibt gleich (Vertrag `gate`,
   Abschnitt 9).
6. **Kanal der Marke (Nachtrag, nicht gebaut).** Der Wert der Marke kommt künftig über einen eigenen Kanal statt aus der
   Umgebung: [`marke-kanal.md`](marke-kanal.md). Bis zum Bau gilt Punkt 5.

**Restrisiko.** Der Vorlauf belegt das Laden aus denselben Dateien, nicht, dass der echte Start sie lädt. Dazwischen ändert sich
nichts: Der Programmordner ist nur lesend, und die sha256 der Hülle ist geprüft. Hergeleitet: Ein Fehler, der nur im
interaktiven Start auftritt, bleibt unentdeckt.

**Fälle.** Vertrag: Jeder Fall mit `pi` trägt `--no-extensions -e <gate>/pi/wb-gate.js -e builtin:mcp --no-approve` im
`harness_argv` (alt: `--no-extensions -e <gate>/pi/wb-gate.js`; die Testwelt nennt keine Recall-Hülle); `<gate>` ist der Ordner
der Gate-Dateien der Testwelt (`lauf.json`, Schlüssel `gate`). `aufruf-starter-copilot` trägt die Policy in `daten`,
`aufruf-starter-pi` die Hülle im argv. Crate `lauf`: `src/gate/tests.rs`;
`src/ablauf/tests.rs`: `the_gate_of_each_harness_is_set_up_from_the_files_of_the_configuration`,
`a_start_without_its_gate_ends_as_harness_missing_and_makes_no_session` (auch eine Hülle mit anderer sha256 und eine zu große),
`the_end_of_the_pre_run_of_pi_names_the_fault_of_the_start`; `tests/vorlauf.rs` (Prüfbau, Linux): Vorlauf mit Zeile, kein
Vorlauf für andere Harnesses, ohne Zeile (wie bei fehlendem `jiti`), Zeile doppelt, Code 1, falsche sha256.

Prüfbarkeit: Die Fälle `aufruf-starter-*` fixieren die Beschreibung, die „Lauf starten“ dem Starter gibt (Felder, `dateien`
je Harness, `lokal_weiter` nur bei lokaler Route, Umgebung von `pi`). Das Verhalten des Starters selbst (Tabelle oben)
prüfen die Programmtests des Crates `einschluss`. Auch die Fälle `aufruf-starter-*` führt der Läufer nicht aus (`AUSGELASSEN`): Sie sind nur in der Wegwerf-VM gemessen, im Prüfbau nicht.

#### Meldekanal des Gate (Linux; Entscheid des Orchestrators, 10.12.2026; V, gebaut in Block C; alt: „nicht gebaut“)

Grundlage: Vertrag `gate`, Abschnitte 8 und 15.3, und Vertrag `dienst`, Abschnitt 22. Der Kanal ist aus, bis der Schalter
`lauf.gate_kanal` in der Startdatei des Dienstes ihn einschaltet. Ohne Schalter bekommt „Lauf starten“ die Option nicht. Dann bleibt
alles in diesem Vertrag Byte für Byte wie ohne diesen Abschnitt: Aufruf, Beschreibung, Bindungen, `daten` und Fälle.

1. **Aufruf.** `--gate-kanal <pfad>` steht nur nach dem Paar `--meldung <pfad>` und, wenn es da ist, nach `--worker`, direkt vor der
   Startdatei. Ohne Worker: `[programm, --meldung, <m>, --gate-kanal, <g>, <start.json>]` (sechs Einträge); mit Worker:
   `[programm, --meldung, <m>, --worker, --gate-kanal, <g>, <start.json>]` (sieben). Die Regel von `--worker` bleibt unberührt: Es
   steht weiter direkt nach dem Pfad der Meldung (Schritt 1). `<pfad>` ist absolut, normal und höchstens 100 Byte lang. Jede andere
   Form ist 64 `lauf.aufruf`: ohne `--meldung`, nach der Startdatei, vor `--meldung`, zwischen `--meldung <pfad>` und `--worker`, ein
   relativer Pfad, ohne Wert, zweimal. alt (Entscheid des Orchestrators, 10.12.2026): „`--gate-kanal <pfad>` steht nur direkt nach dem
   Paar `--meldung <pfad>` und vor der Startdatei. `<pfad>` ist absolut, normal und höchstens 100 Byte lang. Jede andere Form ist 64
   `lauf.aufruf`: ohne `--meldung`, nach der Startdatei, vor `--meldung`, ein relativer Pfad, ohne Wert, zweimal.“ Das Programm verbindet sich nie selbst mit diesem Socket und liest und schreibt dort nichts.
2. **Bindung im Einschluss.** Mit der Option trägt die Beschreibung das Feld `gate_socket` mit dem Pfad. Ohne die Option fehlt das Feld
   ganz; `null` oder ein anderer Typ ist Exit 3 (`eingabe-ungueltig`). Der Starter prüft die Quelle nach denselben Regeln wie
   `anfordern_socket` und bindet sie nur lesend an den festen Gastpfad **`/run/brain/gate.sock`**, wie `anfordern_socket` an
   `/run/brain/anfordern.sock`. Den Ordner der Quelle bindet er nie, also auch nicht `meldung.sock`. Die Bindung steht vor dem nur
   lesenden Ende (`--remount-ro /run`). Der Agent kann den Eintrag darum weder entfernen noch umbenennen noch ersetzen. Jedes Profil
   bekommt die Bindung gleich, wenn das Feld steht; nur das Gate von copilot sendet heute dorthin (Vertrag `gate`, OPEN 14; alt: „OPEN 13“, die Nummer vergab development zuerst).
3. **Policy von copilot mit Kanal.** Bei `copilot` schreibt „Lauf starten“ statt der Vorlage aus der Installation die Datei
   `<sitzungen>/<sitzung>/konfig/gate-copilot.json`, Modus 0600, exklusiv angelegt. Sie ist die Quelle der `daten` mit dem Ziel
   `/etc/github-copilot/policy.d/wb-gate.json`. Inhalt: der Text der Vorlage für Linux (Vertrag `gate`, Abschnitt 10) Byte für Byte,
   nur mit `, "--melden", "/run/brain/gate.sock"` nach dem letzten Glied jedes `args`, also nach `"start"`, `"vor"` und `"nach"`. Der
   Starter prüft die Datei wie jede Quelle der `daten` (Abschnitt „Datendateien, Wurzel von copilot und nur lesende Wurzel“). Die
   Prüfung vor dem Sitzungsordner (Abschnitt „Einrichtung des Gate“) gilt weiter für die Vorlage der Installation; ohne sie startet
   auch mit Kanal kein Lauf.
4. **pi, opencode und claude:** keine Änderung an argv, `daten` oder Hülle (Vertrag `gate`, OPEN 14; alt: „OPEN 13“).
5. **Ohne Schalter nichts.** Ohne `--gate-kanal` gibt es kein Feld `gate_socket`, keine Bindung und keine erzeugte Policy; es gilt die
   Vorlage der Installation wie im Abschnitt „Einrichtung des Gate“. Ein Aufruf ohne `--meldung` hat nie einen Kanal.
6. **Fälle und Prüfung.**
   - Crate `lauf`: Aufruf (`--gate-kanal` gültig nur nach `--meldung` und einem `--worker`, mit und ohne Worker, die sieben ungültigen Formen aus Punkt 1
     mit 64; alt: „gültig nur nach `--meldung`, die sechs ungültigen Formen“); der Text der
     erzeugten Policy gleich `rust/paket/ubuntu-26.04-x64/copilot-policy-wb-gate.json` mit den drei Einfügungen; derselbe Text besteht
     `wb-gate pruefen --harness copilot --ordner <ordner> --melden /run/brain/gate.sock` mit rc 0 und ohne `--melden` nicht; die
     Beschreibung ohne die Option ist Byte für Byte die heutige.
   - Crate `einschluss`: `src/eingabe/tests.rs` (Feld fehlt, Text; `null` und Zahl Exit 3), `src/profil/tests.rs` (die Bindung steht nur
     mit dem Feld am Gastpfad und vor dem nur lesenden Ende), `tests/starter_programm.rs` (im Einschluss lassen sich
     `/run/brain/gate.sock` weder entfernen noch umbenennen noch ersetzen).
   - Kreuztest (Prüfbau, Linux, `bwrap`): Ein Stellvertreter des Dienstes hört an `gate.sock`; ein Programm im Einschluss ruft
     `werkbank-gate pruefe --format copilot --ereignis start --melden /run/brain/gate.sock`, und der Stellvertreter erhält genau die
     Zeile `gate.start`. Ohne die Option fehlt `/run/brain/gate.sock`; `meldung.sock` ist in beiden Fällen nicht sichtbar.
   - `cargo mutants -p lauf --in-diff` und `cargo mutants -p einschluss --in-diff` im Einschluss, je 0 MISSED.
   - Gegenprobe: Alle Fälle unter `rust/spec/start/faelle` bleiben unverändert und grün; `pruefen.py` dieses Vertrags ist grün.

#### Suchwerkzeug bei pi (Linux; Entscheid des Orchestrators, 08.12.2026)

`pi` hat MCP von Haus aus: die eingebaute Erweiterung `builtin:mcp` (seit pi 0.99.0). `--no-extensions` schaltet sie mit ab; darum
hatte `pi` unter „Lauf starten“ bisher kein Suchwerkzeug. „Lauf starten“ richtet es jetzt so ein:

1. **argv.** Nach der Hülle des Gate (und der Recall-Hülle, Abschnitt „Recall-Hülle von pi“) folgen `-e builtin:mcp` und
   `--no-approve`, auch im Vorlauf. Die Hülle des Gate steht vor `builtin:mcp`; ihr `tool_call` sieht darum auch den Aufruf des
   MCP-Werkzeugs (Vertrag `gate`, Abschnitt 8).
2. **MCP-Datei.** Vor dem exec schreibt „Lauf starten“ `<sitzungen>/<sitzung>/konfig/mcp.json`, Modus 0600, mit genau
   `{"mcpServers":{"such-mcp":{"command":<programme.such_mcp>,"args":[],"exposure":"direct"}}}` und LF. Der Einschluss bindet sie
   nur lesend als `<heim>/.pi/agent/mcp.json` ein, nach dem beschreibbaren Zustandsordner `<heim>/.pi`. `DATEI_ZIELE` im Crate
   `einschluss` erlaubt für `pi` genau diese zwei Ziele und die Schlüsseldatei: `.pi/agent/models.json`, `.pi/agent/mcp.json`
   und `.pi/agent/auth.json` (Punkt **pi** oben; alt: „genau diese zwei Ziele“).
3. **Name.** Das Modell sieht `mcp__such_mcp__brain_suche`. Ohne `"exposure":"direct"` bietet pi das Werkzeug dem Modell nicht an;
   es wäre nur über `codemode` erreichbar, das `--no-extensions` mit abschaltet (gemessen mit pi 1.7.0 und 1.8.0 am 08.12.2026).

**Maßnahmen gegen einen fremden Server `such-mcp`.** Das Gate erkennt das Werkzeug nur am Namen. Die Echtheit des Servers sichert
darum der Start. Je Ort, den pi lädt und den ein Prozess der Sitzung schreiben kann, gilt eine Maßnahme:

| Ort | Wer kann ihn schreiben | Maßnahme | Fall ohne Maßnahme (Gegenprobe) | Fall mit Maßnahme |
|---|---|---|---|---|
| `<heim>/.pi/agent/mcp.json` | jeder Prozess der Sitzung, auch `pi mcp add` des Agenten über `bash` (der Zustandsordner ist beschreibbar) | Datei von „Lauf starten“ nur lesend darüber gebunden; ein Einhängepunkt lässt sich weder schreiben noch entfernen noch umbenennen | `pi mcp add`, Überschreiben mit `printf`, `mv` einer neuen Datei, `rm` und neu Schreiben, `pi mcp add` mitten in der Sitzung mit `/reload`: jeder Schritt gelingt, danach bedient der fremde Server | jeder dieser Schritte scheitert mit Code ungleich 0; der Server von lauf bedient |
| `.pi/mcp.json` im Arbeitsordner (auch `pi mcp add --local`) | der Agent | `--no-approve`: pi übergeht die Projektdateien unter Vertrauen ohne Rückfrage | interaktiv ohne Schalter fragt pi „Trust project folder?“ mit Vorauswahl „Trust“; nach Enter bedient der fremde Server aus dem Projekteintrag | kein Dialog; der Server von lauf bedient |
| `<heim>/.pi/agent/trust.json` (gespeichertes Vertrauen) | der Agent | `--no-approve`: der Schalter gilt vor jeder gespeicherten Entscheidung | mit Eintrag für den Arbeitsordner und Projektdatei bedient der fremde Server | der Server von lauf bedient |
| `<heim>/.pi/agent/settings.json`, `defaultProjectTrust` `always` | der Agent | `--no-approve` wie oben | mit Projektdatei bedient der fremde Server | der Server von lauf bedient |
| `<heim>/.pi/agent/settings.json`, `extensions` | der Agent | `--no-extensions` (bestand schon) | – (ohne `--no-extensions` gibt es kein Gate) | die dort eingetragene Erweiterung lädt nicht; der Server von lauf bedient |

Der Zustandsordner ist bei jedem Start leer (Abschnitt „Gespräch und Einstellungen im Zustandsordner“). Was der Agent dort ablegt, wirkt also höchstens in
derselben Sitzung, nach `/reload` oder in einem pi, das der Agent selbst startet. Ein pi, das der Agent selbst startet, hat weder die
Hülle des Gate noch diese Optionen; das ist kein Weg dieses Abschnitts.

**Messung.** Mit echtem pi 1.7.0 und 1.8.0 auf dem Linux-Prüfrechner, mit Modell- und MCP-Attrappen, je Ort ohne und mit Maßnahme
(Skript und Belege beim Auftrag, nicht im Repo), am 08.12.2026. Jeder Fall lief in einer eigenen bwrap-Sitzung: Der Agent schrieb
über `bash` einen fremden Server `such-mcp`. Danach startete pi mit `-p` (bei `/reload` und `--local` im PTY) und rief
`mcp__such_mcp__brain_suche` auf. Gezählt wurde, welche der zwei MCP-Attrappen den Aufruf bekam. Ergebnis: 34 von 34 Fällen wie in
der Tabelle, 17 je Fassung. Ohne Maßnahme bekam stets die fremde Attrappe den Aufruf und nie die von lauf. Mit Maßnahme bekam ihn
stets die von lauf und nie die fremde.

**`pi mcp add` des Agenten.** Gemessen: `pi mcp add` schreibt `<heim>/.pi/agent/mcp.json`, `pi mcp add --local` schreibt `.pi/mcp.json`
im Arbeitsordner. pi lädt beide Orte. Die Maßnahmen dieses Abschnitts schließen beide: Der erste ist nur lesend gebunden, der zweite
liegt hinter `--no-approve`.

**Fälle.** Crate `lauf`: `src/gate/tests.rs` (`pi_gets_the_shell_right_after_the_program_and_no_other_harness_changes`,
`the_pre_run_starts_pi_with_the_shell_offline_and_only_for_the_list_of_models`), `src/harness/tests.rs`
(`pi_gets_the_mcp_file_of_the_search`), `src/ablauf/tests.rs`
(`pi_gets_the_mcp_file_of_the_search_read_only_beside_its_provider_file`), `tests/vorlauf.rs`. Crate `einschluss`:
`src/profil/tests.rs` (`pi_binds_its_provider_file_and_its_mcp_file_read_only`). Vertragsfälle: jeder Fall mit `pi` trägt das neue
argv; `aufruf-gueltig-lokal` nennt die MCP-Datei, `aufruf-starter-pi` beide Dateien in `dateien`.

#### Recall-Hülle von pi (Linux; Entscheid des Orchestrators, 08.12.2026; Vertrag `brain-hooks`, Abschnitt 4.7)

Die Recall-Hülle `/usr/lib/werkbank/brain/pi/wb-recall.js` ist keine Datei des Gate. Sie ist fail-safe: „Lauf starten“ setzt
`-e <recall>` direkt nach `-e <hülle>` nur, wenn die Datei mit `lstat` eine reguläre Datei ist (kein Verweis), Eigentümer root
oder der eigene Nutzer, für Gruppe und andere nicht schreibbar, und ihre sha256 gleich `PI_RECALL_SHA256` in
`crates/lauf/src/gate.rs` ist (die sha256 ihrer Zeile `eigen:huellen/pi/wb-recall.js` im Lieferumfang; ein Test hält beide gleich).
Sonst startet `pi` ohne Recall-Hülle, nie gar nicht. Grund: Eine fehlende oder beim Laden werfende Recall-Datei hielte pi mit
Code 1 an. Die Hülle des Gate bleibt Pflicht; fehlt sie, endet der Start wie bisher mit 69, `lauf.harness_fehlt`. Der Vorlauf
läuft immer ohne Recall-Hülle; seine eine Zeile `wb-gate: geladen` bleibt so unberührt.

`lauf.json` nennt die Recall-Hülle im Schlüssel `gate` als optionales `"pi_recall"` (Abschnitt „Einrichtung des Gate“).

**Fälle.** Crate `lauf`: `src/gate/tests.rs` (`pi_gets_the_recall_shell_after_the_shell_of_the_gate_only_when_asked`,
`the_sha256_of_the_pi_recall_shell_is_that_of_its_file_and_of_the_lists`), `src/ablauf/tests.rs`
(`pi_starts_with_the_recall_shell_only_when_its_file_and_sum_are_right`: Recall stimmt, Recall anders, Recall fehlt, für andere
schreibbar, Verweis, Ordner; Hülle des Gate fehlt ergibt keinen Start; Konfiguration ohne Schlüssel). Die Testwelt der
Vertragsfälle nennt keine Recall-Hülle.


#### Mindestfassung der Node von pi (Linux; Vorschlag, 10.12.2026; Paketvertrag OPEN 58 und PG-3; Entscheid offen, OPEN 51)

Unter Linux liefert das Paket keine Node; pi läuft auf der Node der Firma. Die Datei `/usr/share/werkbank/node-mindest.txt` des
Pakets nennt die Mindestfassung je Linie (Paketvertrag, Abschnitt „Mindestfassung von Node“, Form dort). `postinst` warnt beim
Einrichten. „Lauf starten“ prüft dieselbe Datei in derselben Form bei jedem Start von pi und warnt mit demselben Wortlaut. Die
Prüfung sperrt nie.

1. **Welche Node.** Die Node von pi ist die erste ausführbare Datei `node` entlang `path` aus `lauf.json`, so wie `env node` aus der
   ersten Zeile von pi sie findet, mit ihrem echten Pfad. Einträge ohne `/` vorn zählen nicht. Ohne Node gibt es keine Zeile, und
   die Datei wird nicht gelesen.
2. **Fassung.** Die Fassung kommt nur aus Dateien, in der Reihenfolge von `postinst`; das Programm startet keine Node. (1) Die
   Kopfdatei `<prefix>/include/node/node_version.h` mit den Regeln von `postinst`: echter Pfad gleich dem Pfad, reguläre Datei,
   sie und jeder Ordner darüber bis `/` gehören root und sind für Gruppe und andere nicht schreibbar, höchstens 65536 Byte, nur mit
   `NODE_VERSION_IS_RELEASE 1`. (2) Der Versionsordner von nvm oder mise direkt über `bin`. (3) Nur für `/usr/bin/node` das Feld
   `Version` des installierten Pakets `nodejs` in `/var/lib/dpkg/status`, ohne Epoche und ohne Zusatz. Abweichung von `postinst`:
   Das Programm liest die Statusdatei von dpkg selbst (höchstens 64 MiB) und ruft `dpkg-query` nicht auf; es zählt nur ein Paket,
   dessen `Status` auf `installed` endet.
3. **Liste.** Gelesen wird die Datei ohne Blockieren (eine FIFO hält den Start nicht auf) und nur als reguläre Datei mit höchstens
   65536 Byte. Jede Zeile außer Kommentar und Leerzeile muss genau `<linie> <linie>.<minor>.<patch>` sein; ein CR irgendwo, auch in
   einem Kommentar, macht die ganze Datei ungültig (Paketvertrag: „ein CR … macht die ganze Datei ungültig“).
4. **Zeilen.** Das Programm schreibt höchstens eine Zeile mit LF auf stderr, nur für den Harness `pi` und nur unter Linux, in
   Schritt 8 direkt nach der Zeile `lauf.harness` (und nach dem Hinweis der Plattform), vor der Übergabe. Es gibt genau zwei
   Zeilen, beide mit dem Wortlaut von `postinst`:

   | Lage | Zeile |
   |---|---|
   | Datei vorhanden, aber ungültig oder nicht lesbar | `werkbank: Warnung: Mindestfassungen von Node nicht lesbar, Node von pi nicht geprueft` |
   | unter der Mindestfassung (als Zahl verglichen) | `werkbank: Warnung: Node <a>.<b>.<c> von pi liegt unter der Mindestfassung <a>.<m>.<n> der Linie <a>; bitte Node aktualisieren` |

   Keine Zeile gibt es ohne Node, bei fehlender Datei, ohne ermittelte Fassung, bei einer Linie ohne Eintrag und bei einer Fassung
   gleich oder über der Mindestfassung. Hergeleitet: stderr ist die PTY der Sitzung; eine Zeile bei jedem Start, die keine Warnung
   ist, stört dort. Eine fehlende Datei meldet `postinst` schon beim Einrichten, denn die Datei gehört zum Paket.
5. **Kein Tor.** Scheitert das Schreiben, läuft der Start weiter; die Zeile ist eine Warnung (Paketvertrag, PG-3). Sie ist eine
   Ausnahme zu „Bei Erfolg schreibt das Programm nichts“ (Abschnitt „stderr-Zeile und Kindende“) und zu „stderr bleibt leer“
   (Schritt 8), wie der Hinweis zu copilot unter Windows. Kein neues Feld in Vertrag 5.
6. **Prüfbau.** Der Prüfbau liest `node-mindest.txt` im Ordner des Programms, wie `lauf.json`. Die Testwelten der Vertragsfälle
   legen keine solche Datei an; darum bleibt stderr dort leer.

Code: `rust/crates/lauf/src/node_mindest.rs` (die Entscheidung als reine Funktionen auf jedem System: `liste_lesen`,
`kopf_fassung`, `ordner_fassung`, `dpkg_fassung`, `zeile`; das Lesen der Dateien in `hinweis`, Unix), Aufruf in
`rust/crates/lauf/src/ablauf.rs` nach `plattform::hinweis`. Fälle: `src/node_mindest/tests.rs`, darunter
`pi_with_a_node_below_the_minimum_gets_the_warning_line` (Gegenprobe: ohne den Schritt gibt `hinweis` keine Zeile, und der Fall
wird rot), Vergleich als Zahl, unbekannte Linie, Datei fehlt, kaputte Formen, FIFO, Kopfdatei vor Ordner, Kopfdatei über Verweis,
zu groß, Vorabfassung, fremder Eigentümer, schreibbarer Ordner, dpkg nur für `/usr/bin/node`.


#### Eigener Git-Ordner des Agenten (Linux; Entscheid des Orchestrators, 15.12.2026)

alt (Überschrift): „Git-Ordner eines verknüpften Worktrees (Linux; Entscheid des Orchestrators, 14.12.2026)“

Der Agent arbeitet in einem eigenen Repo mit eigenem Git-Ordner. Er schreibt nichts in den Git-Ordner der Person. Deren Objekte liest
er nur. Der Host holt die Arbeit des Agenten aus einer Bündel-Datei über eine Quarantäne in einen eigenen Ref-Raum der Person. Der Host
startet git nie mit dem Git-Ordner des Agenten, nachdem dort ein Agent lief. Der gemeinsame nackte Ordner und `config.worktree`
entfallen.

Grund: Ein gemeinsamer Ordner, den der Agent nur zum Teil beschreiben darf, stört seine normale Arbeit. `branch -d`, `tag -d` und
`branch -m` scheitern, und nach `cherry-pick` bleibt `CHERRY_PICK_HEAD` liegen (gemessen). Ein gemeinsamer Ordner, den er ganz
beschreiben darf, lässt ihn Refs der Person verschieben (gemessen, OPEN 58). Mit eigenem Git-Ordner laufen alle geprüften Befehle mit
rc 0 (gemessen, Punkt 7).

**Die Grenze.** Die Grenze ist der Push der Person aus ihrem eigenen Repo und der Server (A160). `pre-commit` und `pre-push` im Repo
des Agenten sind Hinweise, keine Grenze: Der Agent kann sie abschalten.

**Begriffe.**

| Zeichen | Bedeutung |
|---|---|
| `<git>` | gemeinsamer Git-Ordner der Person (`--git-common-dir`, absolut), bei einem einfachen Repo `<person>/.git` |
| `<agent>` | Arbeitsordner der Sitzung; der Git-Ordner des Agenten ist `<agent>/.git` |
| `<name>` | Name des Agenten, ein Segment eines Refs; Form in Punkt 2 |
| `<grundzweig>` | Zweig der Person, auf dem der Agent aufbaut |
| `<basis>` | voller Hash des Commits, auf den der Anker zeigt |
| Anker | `refs/agenten/<name>/basis` im Repo der Person |
| `<ausgabe>` | Ausgabeordner für das Bündel, gehört dem Host |
| Quarantäne | nacktes Wegwerf-Repo des Hosts, in das er zuerst holt |
| Schatten | Quarantäne des Hosts für eine Ansicht, mit eigenem Index |
| Grund | Wort `y` der Zeile `lauf.git_<x> grund=<y>` (Punkt 6) |
| Agenteneintrag | Datei des Hosts mit `<git>`, `<agent>`, `<name>`, `<grundzweig>`, `<basis>` und Form (`geteilt` oder `kopie`); Ort und Bytes: Punkt 1. Das Zeilenende kommt mit den Ansichten dazu (Punkt 13) |

Agenteneintrag, `<ausgabe>`, Quarantäne und Schatten liegen im Zustandsordner der Installation, je mit Modus 0700 oder 0600. Sie liegen
außerhalb jedes Ortes, auf den der Einschluss Rechte hat; nur `<ausgabe>` ist im Lauf für das Bündel gebunden (Punkt 12). Das Repo
der Person, `<name>` und `<grundzweig>` kommen nur vom Dienst (Entscheid des Orchestrators, 15.12.2026; OPEN 62).

„Gemessen“ heißt in diesem Abschnitt beobachtet, „hergeleitet“ geschlossen und nicht beobachtet. „Vorschlag“ heißt: noch nicht eigens
entschieden.

**Projekt ohne Ausfuhrtor oder ohne Repo.** Ohne den Schlüssel `ausfuhrtor` bleibt alles wie bisher. Trägt die eigene Konfiguration
den Schlüssel, aber das Projekt hat kein Repo, startet der Lauf wie bisher, ohne das Feld `git` und ohne eine Variable aus Punkt 4.

**Stand des Baus** (15.12.2026). Gebaut sind unter Linux:

- das Feld `git` der Startdatei (Abschnitt „Feld `git`“) und sein Schreiber im Dienst mit dem Ordner `<agent>`, dem Lebensende und dem Nachholen (OPEN 62; Vertrag `dienst`, „Nachtrag 15.12.2026: Eigener Ordner des Agenten“); alt: „das Feld `git` der Startdatei (Abschnitt „Feld `git`“) und sein Schreiber im Dienst (OPEN 62, Rest: der Ordner `<agent>`)“; alt: „das Feld `git` der Startdatei (Abschnitt „Feld `git`“), aber nicht sein Schreiber im Dienst (OPEN 62)“;
- Klon, volle Kopie, Anker, Agenteneintrag und Sperre (Punkt 1, `crates/lauf/src/git_ordner.rs`);
- die Zeilen 1 bis 18 und 15a aus Punkt 6 (`crates/lauf/src/git_ordner.rs` und `crates/lauf/src/git_person.rs`; Zeile 12 mit
  `crates/lauf/src/harness.rs`, Zeilen 17 und 18 mit `crates/lauf/src/git_holen.rs`);
- das Feld `git` der Beschreibung mit dem Schlüssel `ausgabe`, die Bindungen, die acht Variablen und ihre Prüfung (Punkte 2 bis 5,
  `crates/einschluss/src/git.rs`);
- Bündel, Quarantäne, Holen, Nachholen, der Aufruf `holen --buendel` und die Suche nach inneren Repos (Punkte 12 und 14,
  `crates/lauf/src/git_holen.rs`). Fälle: `crates/lauf/src/git_holen/tests.rs` mit echtem git und `crates/lauf/tests/git_holen.rs` mit
  echtem Einschluss.

Unter Windows gelten dieselben Dateien; nur die Aufrufe des Systems sind andere (`crates/lauf/src/git_sys.rs` für Unix,
`crates/lauf/src/sys/windows/git.rs` für Windows). Dort ist der Weg gebaut, aber gesperrt, bis er in der VM gemessen ist: Vertrag
`windows-einschluss`, „Nachtrag 15.12.2026: Eigener Git-Ordner des Agenten“, „Stand des Baus“.

Nicht gebaut sind die Ansichten (Punkt 13) und das Nachholen durch den Dienst; der Aufruf dafür besteht. Der Übergang mit dem
gemeinsamen nackten Ordner ist zu Ende: Seine Bindungen, Schlüssel, festen Bytes und die Codes `lauf.git_nicht_nackt` und
`lauf.git_zweig_fremd` gibt es nicht mehr.

alt (Stand vor dem Bau des Klons, ersetzt am 15.12.2026): „

**Stand des Baus** (15.12.2026). Das Repo des Agenten baut „Lauf starten“ noch nicht. Gebaut sind:

- die sieben Variablen und ihre Prüfung (Punkt 4) und der Schlüssel `hookordner` im Feld `git`;
- die Zeilen 1 bis 10 und 13 bis 15 aus Punkt 6 mit ihren Gründen und Hinweisen (`crates/lauf/src/git_person.rs`). Die Werte zum Zeilenende
  liest „Lauf starten“, schreibt sie aber noch nirgends hin.

Nicht gebaut sind Klon, Anker, Agenteneintrag, die Zeilen 11, 12 und 16 bis 18, Bündel, Quarantäne, Holen, Ansichten und die Suche nach
inneren Repos (Punkte 1, 3 und 12 bis 14).

**Übergang, bis der Klon gebaut ist.** Der Arbeitsordner ist weiter ein verknüpfter Worktree eines gemeinsamen nackten Git-Ordners. Es gelten
der alte Text der Punkte 1, 3, 5, 7 und 8 und aus Punkt 6 die Bindung des Zweigs mit 69 `lauf.git_zweig_fremd`, die Schlüssel der Sitzung in
`<git>/config` und die Ordner. Dabei gilt statt des alten Textes:

- **Hookpfad.** Die `config.worktree` des Agenten trägt kein `core.hooksPath` mehr. Ihre festen Bytes sind `[gc]`, LF, Tab, `reflogExpire =
  never`, LF, Tab, `reflogExpireUnreachable = never`, LF, `[repack]`, LF, Tab, `updateServerInfo = false`, LF. Den Hook der Sitzung nennt
  die Umgebung. Grund: Die Startprüfung des Tors lehnt den Schlüssel in jeder `config.worktree` ab.
- **Feld `git`.** Es hat die Form `{"ordner": <text>, "name": <text>, "hookordner": <text>}`, geschlossen und in dieser Reihenfolge.
- **Worktrees der Person.** Ein eigener Hookpfad je Worktree und ein Aufruf des Tors je Worktree entfallen. Der Hookpfad in `<git>/config`
  gilt für alle.
- **Nackter Ordner.** 69 `lauf.git_nicht_nackt` bleibt bis zum Klon. Grund: Solange der Agent in `<git>` schreibt, schützt nur diese Regel
  `HEAD`, `index` und `rebase-merge/` der Person (OPEN 77).
- **Zeilen 14 und 15.** Geprüft wird der Baum von `HEAD` des Arbeitsordners, weil es noch keinen Grundzweig gibt.
- **Zeile 7** lässt die Datei des Agenten aus, weil „Lauf starten“ sie neu schreibt. **Zeile 8** läuft darum zuletzt, nach dem Schreiben, mit
  dem Arbeitsordner als `--repo`; das Tor prüft dabei das ganze gemeinsame Repo.
- **Reihenfolge.** Zeilen 1 und 2, die Suche nach `.git`, Zeilen 3 bis 7, 9 und 10, der nackte Ordner, Zeilen 13 bis 15. Bis hier schreibt
  „Lauf starten“ nichts. Danach folgen die Ordner, die Bindung des Zweigs, die festen Bytes, die Schlüssel der Sitzung und Zeile 8.

“ (Ende alt)

alt (Stand 14.12.2026, ersetzt am 15.12.2026): „

Grundlage: Vertrag `export-tor`, Abschnitte 13.3 und 13.4 und Annahmen T1 und G5. Der Hook `pre-push` des Ausfuhrtors wirkt nur,
wenn `core.hooksPath` des Worktrees auf den Hookordner zeigt. Den Wert hält `<git>/worktrees/<name>/config.worktree`. Ohne Bindung
des Git-Ordners sieht der Agent kein Repo (git meldet `not a git repository`); mit einem schreibbaren Git-Ordner schaltete ein
einziger Dateibefehl den Hook ab: die Datei `.git` umschreiben, `commondir` umlenken, den Verwaltungsordner umbenennen oder neu
anlegen, einen zweiten Worktree anlegen (gemessen auf dem Linux-Prüfrechner, 14.12.2026, bwrap 0.12.0, git 2.55.0). Dieser Abschnitt
legt fest, wie der Einschluss den Git-Ordner bindet und was „Lauf starten“ vor dem Start einrichtet.

**Die Grenze.** Die einzige Grenze ist der Server (A160); pre-commit und pre-push sind am Rechner des Agenten Hilfen, keine Grenze.
Die Bindungen unten halten den Hookpfad fest und schützen den Menschen vor Dateien des Agenten im Git-Ordner. Wege, die keinen Hook
fragen, bleiben offen (Punkt 6).

“ (Ende alt)

1. **Aufbau beim ersten Start.** „Lauf starten“ baut das Repo des Agenten in Schritt 6g, nach allen Prüfungen am Repo der Person
   (Punkt 6) und bevor ein Agent läuft.

   - **Angaben.** Repo, `<name>` und `<grundzweig>` nennt das Feld `git` der Startdatei. `<git>` sucht „Lauf starten“ ohne git: der Ordner
     `<repo>/.git`, bei einem verknüpften Worktree der gemeinsame Ordner aus dessen Datei `.git` (nur die absolute Form), ohne `.git` der Ordner
     `<repo>` selbst. Verweise im Pfad sind danach aufgelöst. Fehlt das Feld `git`, und liegt im Arbeitsordner oder darüber ein `.git`, endet
     der Start mit 69 `lauf.git_aufbau grund=angaben`.
   - **Agenteneintrag.** Er liegt in `<zustand>/agenten/` (0700) als `<sha256 von <agent>>.json` (0600), daneben die Sperre mit der Endung
     `.sperre`. Er ist das Objekt `{"fassung": 1, "agent", "git", "name", "grundzweig", "basis", "form"}`. Nennt er ein anderes Repo, einen
     anderen Namen oder Zweig, hat er eine andere Form, oder lässt er sich nicht lesen oder schreiben: 69 `lauf.git_aufbau grund=eintrag`.
   - **Wann ist es der erste Start?** Allein der Agenteneintrag entscheidet: Fehlt er, ist es der erste Start. Besteht dann schon der Anker,
     oder ist `<agent>` kein leerer Ordner, endet der Start mit 69 `lauf.git_aufbau grund=teilweise`. „Lauf starten“ liest die Antwort nie
     aus dem Repo des Agenten. Ein fehlender Anker ist ab dem zweiten Start 69 `lauf.git_anker_fehlt`; mit `ohne-anker` ist er kein Fehler
     (Entscheid des Orchestrators, 15.12.2026).
   - **Name.** Haben zwei Agenten denselben `<name>` im selben Repo, teilen sie `refs/agenten/<name>/zweige/*`, und der zweite
     überschreibt beim Holen die geholten Zweige des ersten (Entscheid des Orchestrators, 16.12.2026). Darum lehnt der erste Start ab,
     wenn unter `refs/agenten/<name>/` schon irgendein Ref steht, gleich wie er heißt und ob er ein Anker ist: 69 `lauf.git_name_belegt`,
     ohne zweite Zeile. Auch mit `ohne-anker` gilt das. „Lauf starten“ liest die Refs mit dem git des Hosts in der geleerten Umgebung
     (`for-each-ref refs/agenten/<name>/`, mit dem Schrägstrich am Ende, damit `agent-1` und `agent-10` getrennt bleiben). Die Prüfung
     läuft nach den Zeilen 14 und 15 und nach `teilweise` und vor dem Anker, dem Klon und jedem Schreiben in das Repo der Person (Punkt 6,
     Zeile 15a). Ein Fortsetzen oder zweiter Start desselben Agenten prüft das nicht: Sein Agenteneintrag besteht, und die Refs sind
     seine eigenen. Der Exit ist 69 wie bei jeder Ablehnung von Schritt 6g, denn der Start endet vor jedem Agenten (fail closed). Den
     Namen setzt allein der Dienst; ob er ihn je Repo eindeutig vergibt, steht in OPEN 62. Gebaut unter Linux und Windows
     im gemeinsamen Ablauf von Schritt 6g (`crates/lauf/src/git_ordner.rs`), an derselben Stelle der Reihenfolge; unter Windows liegt
     sie vor dem Eintrag auf `<git>\objects`. Unter Windows bleibt Weg G im ausgelieferten Bau gesperrt (69 `lauf.ausfuhrtor_windows`), bis
     die Fälle `win-g-*` in der VM grün sind; der Fall dort heißt `win-g-name-belegt` (Vertrag windows-einschluss). alt: „Gebaut unter
     Linux. Unter Windows ist Weg G gesperrt (69 `lauf.ausfuhrtor_windows`); die Prüfung gehört mit dem Bau von Weg G dort in den
     gemeinsamen Ablauf von Schritt 6g, der unter Windows noch nicht besteht.“
   - **Sperre.** Vom ersten Schritt bis nach dem Holen hält „Lauf starten“ eine exklusive Sperre am Agenteneintrag, damit nie zwei Starts
     zugleich mit demselben `<agent>` oder `<ausgabe>` arbeiten (Vorschlag). Gebaut: Er nimmt sie nach Zeile 13 aus Punkt 6, ohne zu
     warten, und hält sie bis zu seinem Ende; eine vergebene Sperre ist 69 `lauf.git_aufbau grund=belegt`.
   - **Anker.** „Lauf starten“ liest den Hash von `refs/heads/<grundzweig>` und setzt den Anker auf genau diesen Hash. Es legt ihn nur
     neu an (`update-ref` mit leerem alten Wert) und überschreibt nie einen. Scheitert das: 69 `lauf.git_aufbau grund=anker`.
     Grund: Löscht die Person den Grundzweig und räumt mit `gc --prune=now` auf, ist ein geteilter Klon ohne Anker kaputt. Mit Anker
     bleibt er ganz (gemessen, Linux und Windows).
   - **Klon.** `git clone --shared --single-branch --no-tags -b <grundzweig> -- <git> <agent>` mit der festen Umgebung aus Punkt 6 und davor
     `-c fetch.fsckObjects=true -c transfer.fsckObjects=true`. Die Quelle ist `<git>`, damit git keinen Ordner sucht (alt: „`<person>`“).
     `objects/info/alternates` des Agenten nennt danach `<git>/objects`. Der Klon enthält nur den Grundzweig und
     `refs/remotes/origin/<grundzweig>`, keinen anderen Zweig und kein Tag (gemessen). Ein Anker reicht, weil es nur einen Zweig gibt
     (hergeleitet). Scheitert der Klon, oder nennt `alternates` danach etwas anderes: 69 `lauf.git_aufbau grund=klon`.
   - **Gleicher Stand.** Direkt nach dem Klon muss `HEAD` des Agenten gleich `<basis>` sein, sonst 69 `lauf.git_aufbau grund=bewegt`. Grund: Die Person kann den Grundzweig zwischen Anker und Klon bewegen. Das ist der letzte git-Aufruf des Hosts mit
     diesem Git-Ordner; bis dahin hat kein Agent dort geschrieben (Vorschlag).
   - **Identität und Zeilenende.** „Lauf starten“ schreibt `user.name` und `user.email` der Person in `<agent>/.git/config` (Entscheid des
     Orchestrators, 15.12.2026), dazu die drei Werte zum Zeilenende, soweit sie gesetzt sind (Punkt 6, Zeile 13). Grund: Der Klon übernimmt
     die Konfiguration der Person nicht, und der Einschluss zeigt sie nicht; ohne Identität endet `commit` mit rc 128 (gemessen). Das
     geschieht nur beim ersten Start, bevor ein Agent lief, und nie wieder. Die Werte gehen als `--config` an den Klon und gelten so schon
     beim ersten Auschecken. Die Identität liest „Lauf starten“ wie das Zeilenende, mit der Konfiguration des Systems und der Person (Entscheid
     des Orchestrators, 15.12.2026). Ist sie nicht gesetzt oder leer, schreibt es nichts; das ist kein Fehler. alt: „Woher die Identität kommt,
     wenn sie nur global steht: OPEN 63.“
   - **Volle Kopie.** Lehnt die Person den Anker mit `werkbank.agentenrefs = ohne-anker` ab, nimmt der Klon `--no-local` statt `--shared` (ebenso mit `--single-branch
     --no-tags -b <grundzweig>`). Dann gibt es keinen Anker und keine Bindung der Objekte (Punkt 3). Eine volle Kopie übersteht
     `gc --prune=now` der Person (gemessen). Sie kostet mehr Platz und Zeit; für große Repos ist das nicht gemessen.
   - **Zustimmung und Form (16.12.2026, gleich unter Linux und Windows).** Die Zustimmung wählt nur beim ersten Start die Form: `erlaubt` den
     geteilten Klon mit Anker, `ohne-anker` die volle Kopie. Ab dem zweiten Start entscheidet allein die Form im Agenteneintrag, ob der Agent
     die Objekte der Person liest. Ein geteilter Klon läuft auch weiter, wenn die Person inzwischen `ohne-anker` gesetzt hat: Linux bindet
     `<git>/objects` nur lesend, Windows setzt den Eintrag auf `<git>\objects`; nur die Prüfung des Ankers (Punkt 6, Zeile 16) entfällt. Das
     folgt dem Entscheid des Orchestrators vom 15.12.2026, nach dem ein fehlender Anker mit `ohne-anker` kein Fehler ist (Fall
     `g-start2-anker-weg`). Wer einem Agenten die Objekte ganz entziehen will, löscht seinen Einschluss (`einschluss-loeschen`); unter Windows
     nimmt auch ein Start ohne Weg G den Eintrag zurück (Vertrag windows-einschluss, „Start ohne Weg G“). Bis 16.12.2026 nahm Windows den
     Eintrag bei `ohne-anker` zurück, und der Start endete dann vor dem Harness mit 69 `lauf.git_agent_kaputt`.
   - **Abbruch.** Scheitert ein Schritt, entfernt „Lauf starten“ nur, was es in diesem Lauf angelegt hat: den Anker, wenn er noch auf
     `<basis>` zeigt, und den Inhalt von `<agent>`. Den Agenteneintrag schreibt es zuletzt (Vorschlag).

   Der gemeinsame nackte Ordner entfällt, und mit ihm 69 `lauf.git_nicht_nackt`: Der Agent schreibt an `HEAD`, `index`,
   `rebase-merge/` und `sequencer/` der Person nichts mehr.

   alt (Stand 14.12.2026, ersetzt am 15.12.2026): „

   **Lage (fail closed).** Der Arbeitsordner ist ein verknüpfter Worktree; seine Datei `.git` nennt den Verwaltungsordner
   `<git>/worktrees/<name>`. Der gemeinsame Git-Ordner `<git>` liegt außerhalb jedes schreibbaren Orts des Einschlusses und hat
   keinen schreibbaren Elternordner darüber. Er liegt also nicht im oder über dem Heim und nicht unter `/tmp` (beide sind tmpfs des
   Einschlusses), und er überlappt keinen Ordner und keine Datei der Beschreibung: Arbeitsordner, Zustandsordner, Gesprächsordner,
   Programmordner, geschützte Ordner, Sockets, `lokal_weiter`, `marke_vorlader`, Quellen von `dateien`, `daten`, `cloud` und `paket`.
   Ein Git-Ordner mit Geheimnis-Segment im Pfad oder in, auf oder über einem Anmeldespeicher ist verboten. Im Einschluss liegen die Ordner über
   `<git>` in der Wurzel, die am Ende nur lesend ist. Verstöße sind Exit 5: `verboten` für Geheimnis, Anmeldespeicher, Heim und
   `/tmp`, `ueberlappt` für die übrigen. Ein Projekt mit Ausfuhrtor ist eines, dessen eigene Konfiguration den Schlüssel
   `ausfuhrtor` trägt (Punkt 6), und dessen Arbeitsordner in einem Repo liegt: „Lauf starten“ sucht `.git` (Datei, Ordner oder
   anderes) im Arbeitsordner und in jedem Ordner darüber bis `/`. Findet es keines, startet der Lauf wie bisher, ohne Feld `git`.
   Ein Projekt mit Ausfuhrtor startet ohne die Lage nicht: `.git` in einem Ordner über dem Arbeitsordner (der Arbeitsordner ist ein
   Unterordner eines Repos), ein `.git`, das weder Datei noch Ordner ist, eine Datei `.git` in anderer Form und ein Git-Ordner an
   verbotener Stelle beenden den Start, bevor ein Agent läuft („Lauf starten“ mit 69 `lauf.hookpfad_fehlt`; der Starter mit Exit
   5). Ein eigenes Repo (`.git` ist ein Ordner) ist nicht nackt: 69 `lauf.git_nicht_nackt`. alt: „Ein Arbeitsordner ohne Datei
   `.git`, ein eigenes Repo (`.git` ist ein Ordner) und ein Git-Ordner an verbotener Stelle beenden den Start, bevor ein Agent läuft
   („Lauf starten“ mit 69 `lauf.hookpfad_fehlt`, Punkt 6; der Starter mit Exit 5).“

   **Nackter Git-Ordner** (Entscheid des Orchestrators, 14.12.2026, nach der Messung von Sperrliste und Zulassliste). Ein Projekt
   mit Ausfuhrtor startet nur, wenn `<git>/config.worktree` `core.bare=true` trägt und `<git>/config` weder `core.bare=true` noch
   `core.worktree` trägt. Sonst endet „Lauf starten“ mit 69 `lauf.git_nicht_nackt`, bevor ein Agent läuft. Es liest beide Dateien vor
   dem Start außerhalb des Einschlusses mit `git config --file <datei>`. Beide gehören dem Menschen, und der Einschluss bindet beide
   nur lesend; kein Ort, den der Agent schreibt, geht ins Urteil ein. Grund: Im Hauptworktree eines nicht nackten Ordners liegen
   `HEAD`, `index`, `rebase-merge/` und `sequencer/` direkt in `<git>`, das der Agent schreibt. Ein `exec` des Agenten in
   `rebase-merge/git-rebase-todo` liefe beim nächsten `git rebase --continue` des Menschen außerhalb des Einschlusses (hergeleitet;
   gemessen ist, dass der Agent die Datei dort anlegen kann). Der Mensch arbeitet darum in einem eigenen verknüpften Worktree.
   Dessen Zustand liegt unter `<git>/worktrees/<mensch>/`, das nur lesend gebunden ist: `HEAD`, `index`, `rebase-merge` und
   `sequencer/todo` dort scheitern mit `Read-only file system` (gemessen, Fall `h-git-nackt`). `core.bare=true` steht in
   `config.worktree`, nicht in `config`: Mit `extensions.worktreeConfig` gilt `config` für jeden Worktree, und `git commit` endete
   dann im Worktree des Agenten und des Menschen mit `fatal: this operation must be run in a work tree` (gemessen). Die Meldung von
   69 nennt in einer zweiten Zeile den Einrichtungsschritt, der den Ordner auf die nackte Form mit einem eigenen Worktree des
   Menschen umstellt: `lauf.git_einrichtung: wb-export-tor einrichtung-umstellen --hookordner <hookordner>` (OPEN 57). Fälle: `aufruf-git-bare-im-gemeinsamen-config`,
   `aufruf-git-worktree-im-gemeinsamen-config` und `aufruf-git-ohne-bare` je mit 69; Gegenprobe `aufruf-git-ordner-nur-lesend`.

   “ (Ende alt)

2. **Feld `git` der Beschreibung** (Vorschlag zur Form). `git` ist optional: `{"objekte": <text> | null, "hookordner": <text>,
   "ausgabe": <text> | null}`, geschlossen.

   - `objekte` ist `<git>/objects`, oder `null` bei einer vollen Kopie.
   - `hookordner` ist der Hookordner des Ausfuhrtors. Die Prüfung der Umgebung vergleicht damit (Punkt 4).
   - `ausgabe` ist `<ausgabe>` im Lauf für das Bündel (Punkt 12), sonst `null`.
   - Jeder Pfad ist absolut und normal. Ohne Ausfuhrtor fehlt das Feld ganz, und der Text ist Byte für Byte der bisherige.
   - Ein anderer Typ und ein fehlender oder unbekannter Schlüssel sind Exit 3 (`eingabe-ungueltig`). Eine falsche Form ist Exit 5
     (`beschreibung-ungueltig`, Detail `git.objekte`, `git.hookordner` oder `git.ausgabe`).

   Bis zum Bau des Bündels fehlt der Schlüssel `ausgabe`; er ist dann ein unbekannter Schlüssel. alt: „Im Übergang gilt die Form aus „Stand des
   Baus“, mit `git.hookordner` als drittem Detail von Exit 5.“

   `<name>` steht nicht mehr in der Beschreibung. Er hat die Form `[a-z0-9][a-z0-9-]{0,63}`; sonst endet der
   Start schon beim Lesen der Startdatei mit 65 `start.git_form`. alt: „(Vorschlag); sonst 69 `lauf.git_aufbau grund=name`“. Grund: Er ist ein Teil eines Refs und eines Dateinamens.

   alt (Stand 14.12.2026, ersetzt am 15.12.2026): „

   **Feld `git` der Beschreibung.** `git` ist optional: `{"ordner": <text>, "name": <text>}`, geschlossen. `ordner` ist absolut und
   normal. `name` ist ein einfaches Segment: nicht leer, ohne Steuerzeichen, nicht `.` oder `..`, ohne `/`, höchstens 255 Byte.
   Ohne Git-Ordner fehlt das Feld ganz, und der Text ist Byte für Byte der bisherige. `null`, ein anderer Typ, ein fehlender oder ein
   unbekannter Schlüssel und ein falscher Typ darin sind Exit 3 (`eingabe-ungueltig`); eine falsche Form ist Exit 5
   (`beschreibung-ungueltig`, Detail `git.ordner` oder `git.name`). `beschreibung_schreiben` setzt das Paar ans Ende des Objekts.

   “ (Ende alt)

3. **Bindungen.** Das Repo des Agenten liegt ganz im Arbeitsordner und ist mit `--bind <arbeitsordner> <arbeitsordner>` schreibbar.
   Direkt danach steht genau eine Bindung des Git-Ordners der Person:

   | Bindung | Grund |
   |---|---|
   | `--ro-bind <git>/objects <git>/objects` | `objects/info/alternates` des Agenten nennt diesen Pfad; git liest dort die Objekte der Person |

   Bei einer vollen Kopie fehlt auch sie. Sonst ist nichts vom Repo der Person sichtbar: nicht `config`, nicht `hooks`, nicht `refs`,
   nicht `HEAD` und nicht ihr Arbeitsbaum. Gemessen: Schreiben in `<git>/objects` ist verweigert, und `<git>/config` ist im Einschluss
   nicht sichtbar. Der Einschluss legt in `<git>` nie einen Einhängepunkt und nie eine Datei an.

   **Grenze:** Über die Objekte liest der Agent die ganze Geschichte der Person, auch andere Zweige und unerreichbare Objekte, deren
   Hash er kennt oder aus den Pack-Dateien abliest (hergeleitet, OPEN 65).

   alt (Stand 14.12.2026, ersetzt am 15.12.2026): „

   **Bindungen.** Direkt nach `--bind <arbeitsordner> <arbeitsordner>` stehen genau diese zwölf Bindungen in dieser Reihenfolge
   (`<v>` ist `<git>/worktrees/<name>`):

   | Bindung | Grund |
   |---|---|
   | `--ro-bind <arbeitsordner>/.git <arbeitsordner>/.git` | nennt den Verwaltungsordner; umgeschrieben, liest git einen anderen mit leerer `config.worktree` |
   | `--bind <git> <git>` | git schreibt Objekte, Refs, Logs, `packed-refs` und seine Sperrdateien |
   | `--ro-bind <git>/worktrees <git>/worktrees` | kein Verwaltungsordner lässt sich umbenennen, neu anlegen oder löschen; `git worktree add` scheitert |
   | `--bind <v> <v>` | der eigene Verwaltungsordner: `HEAD`, `index`, `logs`, `ORIG_HEAD`, `FETCH_HEAD` und die Sperrdateien; als Einhängepunkt nicht umbenennbar |
   | `--ro-bind <git>/config <git>/config` | `extensions.worktreeConfig`, Identität, Remote, Verfolgung und die Schlüssel der Sitzung (Punkt 5) |
   | `--ro-bind <git>/hooks <git>/hooks` | die Hooks des Hauptworktrees: Weg zum Menschen außerhalb des Einschlusses (Befund E11) |
   | `--ro-bind <git>/config.worktree <git>/config.worktree` | die Konfiguration des Hauptworktrees (`core.bare`, `core.fsmonitor`, `core.hooksPath`): Weg zum Menschen außerhalb des Einschlusses (Befund E11) |
   | `--ro-bind <git>/info <git>/info` | `attributes` und `exclude` gelten in jedem Worktree, auch im Worktree des Menschen |
   | `--ro-bind <git>/modules <git>/modules` | die Git-Ordner der Submodule des Hauptworktrees; die des Agenten liegen in `<v>/modules` (gemessen mit `git rev-parse --git-path modules`) |
   | `--ro-bind <v>/config.worktree <v>/config.worktree` | der Hookpfad der Sitzung |
   | `--ro-bind <v>/commondir <v>/commondir` | nennt den gemeinsamen Git-Ordner; umgelenkt, liest git eine andere Konfiguration |
   | `--ro-bind <v>/gitdir <v>/gitdir` | nennt den Arbeitsordner für `git worktree prune` und `repair` |

   Ein nur lesender Einhängepunkt lässt sich weder schreiben noch kürzen, löschen, umbenennen oder durch Umbenennen ersetzen
   (`EBUSY` oder `EROFS`). Fall: `a_linked_worktree_gets_its_git_folder_with_the_configuration_read_only` mit den drei Fällen daneben
   (`crates/einschluss/src/git/tests.rs`).

   “ (Ende alt)

4. **Prüfung des Textes und der Umgebung** (`Profil::bauen`, Exit 5 `verboten`).

   - **Bindung.** Die Bindung aus Punkt 3 steht genau einmal, nur lesend und direkt nach der Bindung des Arbeitsordners. Kein anderes
     Wort nennt einen Pfad in `<git>`. Davor liegt keine schreibbare Einbindung auf `<git>/objects` oder darüber. Danach liegt keine
     Einbindung darauf oder darüber. `<ausgabe>` ist nur gebunden, wenn `git.ausgabe` gesetzt ist.
   - **Umgebung.** Mit dem Feld `git` trägt der Einschluss genau diese acht Variablen `GIT_*`, mit genau diesen Werten (alt: „genau diese sieben
     Variablen `GIT_CONFIG*`“):

     | Variable | Wert |
     |---|---|
     | `GIT_CONFIG_COUNT` | `3` |
     | `GIT_CONFIG_KEY_0` | `core.hooksPath` |
     | `GIT_CONFIG_VALUE_0` | `<hookordner>` aus `ausfuhrtor.hookordner` |
     | `GIT_CONFIG_KEY_1` | `gc.auto` |
     | `GIT_CONFIG_VALUE_1` | `0` |
     | `GIT_CONFIG_KEY_2` | `maintenance.auto` |
     | `GIT_CONFIG_VALUE_2` | `false` |
     | `GIT_ALLOW_PROTOCOL` | `https:ssh` |

     Die Reihenfolge der Schlüssel ist fest. Es gibt keinen vierten Schlüssel. `GIT_ALLOW_PROTOCOL` gibt es nur mit diesem einen Wert;
     `https:ssh:file` ist verboten. Jede andere Variable, deren Name mit `GIT_`
     beginnt, ist verboten (alt: „mit `GIT_CONFIG`“), auch `GIT_CONFIG_PARAMETERS`, `GIT_CONFIG_NOSYSTEM`, `GIT_CONFIG_GLOBAL` und `GIT_CONFIG_SYSTEM`. Ohne das
     Feld `git` ist jede `GIT_CONFIG*`-Variable verboten. `umgebung_pruefen` lässt genau diese Form zu, und
     `Profil::bauen` vergleicht den Hookordner mit der Beschreibung. Fall: `the_variables_of_git_pass_only_in_their_one_form`
     (`crates/einschluss/src/profil/tests.rs`).
   - **Grund für die Form.** Werte aus der Umgebung schlagen `<agent>/.git/config`; der Hook läuft damit ohne eine geschützte Datei
     (gemessen mit `pre-commit`, macOS und Linux). Das Ausfuhrtor gibt bei ssh-Zielen nur bei genau dieser
     Form nicht auf (Entscheid des Orchestrators, 15.12.2026; Vertrag `export-tor`, 13.3).
   - **Grenze.** Der Agent kann die Variablen in einer eigenen Shell ändern. Das ist kein neuer Weg: `git -c core.hooksPath=…` und
     `--no-verify` gingen schon vorher (Punkt 9).

   alt (Stand 14.12.2026, ersetzt am 15.12.2026): „

   **Prüfung des Textes** (`Profil::bauen`, Exit 5 `verboten`). Die zwölf Bindungen stehen genau einmal und direkt nach der Bindung des
   Arbeitsordners (sonst `profile lacks the read-only binding of the git folder`). Kein anderes Wort nennt einen Pfad im Git-Ordner
   oder die Datei `.git` (`a word outside the binding of the git folder names a path in it`). Vor ihnen liegt keine schreibbare
   Einbindung (`--bind`, `--bind-try`, `--tmpfs`) auf dem Git-Ordner oder darüber (`a writable mount before the binding of the git
   folder lies above it`). Nach ihnen liegt keine Einbindung auf dem Git-Ordner, der Datei `.git` oder darüber (`a mount after the
   binding of the git folder covers it`). Ohne Feld `git` prüft der Text nichts davon. Fall:
   `the_check_of_the_text_wants_each_git_binding_after_the_working_folder` (jede Bindung einzeln weg, eine schreibbar gemacht, zwei
   vertauscht, der Lauf doppelt oder an anderer Stelle, ein fremdes Wort davor und danach, eine Einbindung darüber davor und danach).

   “ (Ende alt)

5. **Vorprüfung des Starters auf dem Host** (Exit 5 `quelle-unbrauchbar`). `<agent>/.git` ist ein echter Ordner, kein Verweis und keine
   Datei. `<git>/objects` ist ein echter Ordner ohne Verweis im Pfad. Der Starter legt in `<git>` nichts an und ändert dort nichts.

   `<git>` darf unter dem Heim liegen (Entscheid des Vertragsinhabers, 15.12.2026). Im Einschluss ist das Heim ein leeres tmpfs; darin
   entstehen nur die leeren Ordner auf dem Weg zu `objects`, und sonst ist nichts von der Person sichtbar (Fall `g-lage-heim`). Verboten
   bleiben das Heim selbst und jeder Ort darüber, `/tmp`, jedes Geheimnis-Segment und jeder Anmeldespeicher. `<git>` überlappt keinen Ordner
   der Beschreibung. alt: „`<git>` liegt wie bisher nicht im oder über dem Heim, nicht unter `/tmp`, nicht in einem Anmeldespeicher und
   überlappt keinen Ordner der Beschreibung.“ `<agent>` liegt außerhalb von `<git>` und umgekehrt (das prüft schon Zeile 11 aus Punkt 6). Verstöße sind Exit 5 `verboten` oder `ueberlappt`. Was schon Punkt 6 prüft,
   etwa ein Verweis an der Stelle von `<git>/objects`, endet vorher mit 69.

   Die Prüfungen von `commondir`, `gitdir`, `config.worktree`, `hooks`, `info` und `modules` entfallen. „Lauf starten“ legt diese Orte in
   `<git>` nicht mehr an.

   alt (Stand 14.12.2026, ersetzt am 15.12.2026): „

   **Vorprüfung des Starters auf dem Host** (Exit 5 `quelle-unbrauchbar`). `<git>` ist ein eigener Ordner ohne Verweis; `worktrees`,
   `<v>`, `<git>/hooks`, `<git>/info` und `<git>/modules` sind echte Ordner; `.git`, `<git>/config`, `<git>/config.worktree`, `<v>/config.worktree`, `<v>/commondir`
   und `<v>/gitdir` sind reguläre Dateien ohne Verweis. Die drei Dateien, die Worktree und Git-Ordner verbinden, haben die absolute
   Form, die git schreibt: `.git` ist `gitdir: <v>`, `commondir` ist `../..`, `gitdir` ist `<arbeitsordner>/.git`, je mit einem LF.
   Relative Pfade (`worktree.useRelativePaths`) weist der Starter ab. Der Starter legt im Git-Ordner nichts an; sein AppArmor-Profil
   liest nur. Fehlen `<git>/hooks`, `<git>/info` oder `<git>/modules`, legt „Lauf starten“ sie in Schritt 6g als leere Ordner an
   (0700, eigener Besitz, keine Rechte für Gruppe und andere). Was da ist, überschreibt es nie. Scheitert das Anlegen, startet kein
   Lauf. Fehlt `<git>/config.worktree`, ist der Ordner nicht nackt (Punkt 1, 69 `lauf.git_nicht_nackt`). alt: „Fehlen
   `<git>/hooks` oder `<git>/config.worktree`, legt „Lauf starten“ sie vor dem Start an: `hooks` als leeren Ordner (0700),
   `config.worktree` als Datei mit 0 Byte (0600)“. Fälle: `the_files_that_tie_the_worktree_to_its_git_folder_must_name_each_other`
   und `a_missing_place_a_link_or_a_wrong_kind_in_the_git_folder_ends_the_start` (`crates/einschluss/src/vorpruefung/tests.rs`),
   `a_real_linked_worktree_starts_and_a_broken_one_ends_with_5` (`crates/einschluss/tests/starter_programm.rs`, echtes git).

   “ (Ende alt)

6. **Prüfungen am Repo der Person** („Lauf starten“, Schritt 6g, vor jedem Start, außerhalb des Einschlusses). „Lauf starten“ liest nur.
   Vor dem Ende der Zeilen 1 bis 15 schreibt es nichts. Die erste rote Zeile beendet den Start mit 69, bevor ein Agent läuft. Nach der
   Zeile mit dem Code steht der Grund in einer zweiten Zeile mit fester Form, ohne Pfad: `lauf.git_<x> grund=<y>`. Diese Form gilt für
   jede Zeile `lauf.git_*` mit einem Grund, auch nach dem Ende der Sitzung (Punkt 12).

   | Nr. | Prüfung | Code | Zeile mit dem Grund |
   |---|---|---|---|
   | 1 | Die eigene Umgebung trägt weder `GIT_DIR`, `GIT_WORK_TREE`, `GIT_COMMON_DIR`, `GIT_INDEX_FILE`, `GIT_OBJECT_DIRECTORY` noch eine Variable `GIT_CONFIG*`. Die drei Schlüssel aus Punkt 4 setzt „Lauf starten“ erst für den Einschluss | `lauf.git_umgebung` | keine |
   | 2 | `ausfuhrtor.hookordner` ist brauchbar: absoluter Pfad ohne Steuerzeichen, `"`, `\`, `#`, `;` und Leerraum am Rand, ein Ordner, kein Verweis, gehört nicht dem Konto | `lauf.hookpfad_fehlt` | keine |
   | 3 | `<git>/config` ist eine normale Datei, kein Verweis, gehört dem Konto, und git kann sie lesen | `lauf.git_aufbau` | `lauf.git_aufbau grund=config_datei` |
   | 3 | `core.sharedRepository` steht weder in `<git>/config` noch in einer `config.worktree`, gleich mit welchem Wert | `lauf.git_aufbau` | `lauf.git_aufbau grund=geteilt` |
   | 3 | Gruppe und andere dürfen weder `<git>/config` noch `<git>` schreiben | `lauf.git_aufbau` | `lauf.git_aufbau grund=config_rechte` |
   | 4 | Weder `<git>/config` noch eine `config.worktree` trägt `include.*` oder `includeIf.*` | `lauf.hookpfad_fehlt` | `lauf.git_hookpfad grund=include` |
   | 5 | `core.hooksPath` steht in `<git>/config`, und jeder Eintrag nennt als absoluter Pfad nach Auflösen von Verweisen den Hookordner | `lauf.mensch_hookpfad_fehlt` | `lauf.git_hookpfad grund=fehlt` oder `grund=falsch` |
   | 6 | Der letzte Wert von `werkbank.agentenrefs` in `<git>/config` ist genau `erlaubt` oder genau `ohne-anker` | `lauf.git_zustimmung_fehlt` | `lauf.git_zustimmung grund=fehlt` oder `grund=fremd` |
   | 7 | Keine `config.worktree` der Person (`<git>/config.worktree` und jede unter `<git>/worktrees/`) trägt `core.hooksPath`, gleich mit welchem Wert und ob `extensions.worktreeConfig` an ist | `lauf.mensch_hookpfad_fehlt` | `lauf.git_hookpfad grund=config_worktree` |
   | 8 | `einrichtung-pruefen` des Tors besteht für das Repo der Person | `lauf.hookpfad_fehlt` | `lauf.git_hookpfad grund=tor_hook_fehlt`, `grund=tor_hookordner_schreibbar`, `grund=tor_hook_ohne_endung`, `grund=tor_hookpfad_falsch`, sonst `grund=einrichtung_pruefen` |
   | 9 | `<git>/objects` ist ein Ordner, kein Verweis | `lauf.git_aufbau` | `lauf.git_aufbau grund=objekte` |
   | 10 | `<git>/objects/info/alternates` fehlt oder trägt nur leere Zeilen. Ob ein genannter Ordner besteht, zählt nicht | `lauf.git_aufbau` | `lauf.git_aufbau grund=alternates` |
   | 11 | `<agent>` liegt in keinem Arbeitsbaum der Person: Kein Ordner über `<agent>` trägt ein `.git`. `<agent>` und `<git>` liegen auch nicht ineinander | `lauf.git_aufbau` | `lauf.git_aufbau grund=ort` |
   | 12 | Keine Harness-Wurzel liegt in `<git>/objects` oder in `<agent>` (gebaut als Prüfung der Werkzeug-Zelle, Abschnitt „Werkzeug-Zelle“; Entscheid des Orchestrators, 15.12.2026). `<agent>` ist der Arbeitsordner, den `einschluss::git_orte` immer nennt; `<git>/objects` zählt nur beim geteilten Klon, denn eine volle Kopie bindet dort nichts. „Lauf starten“ prüft es nach dem Lesen des Agenteneintrags und vor Anker und Klon | `lauf.harness_form_ungemessen` | `lauf.harness_form: git-ort`, keine Pfadzeile. alt: „(nicht gebaut; Code und Vergleich: Vorschlag) | `lauf.git_harness_ort` | keine; `lauf.git_pfad: <pfad>`“ |
   | 13 | `core.autocrlf`, `core.eol` und `core.safecrlf` der Person tragen Werte, die git kennt, oder sind nicht gesetzt | `lauf.git_zeilenende` | `lauf.git_zeilenende grund=autocrlf`, `grund=eol`, `grund=safecrlf` oder `grund=unlesbar` |
   | 14 | Der Baum von `<grundzweig>` ist lesbar | `lauf.git_aufbau` | `lauf.git_aufbau grund=grundzweig` |
   | 15 | Der Baum von `<grundzweig>`, ab dem zweiten Start der von `<basis>`, enthält keinen Gitlink (Modus 160000) und oben keine Datei `.gitmodules`; geprüft vor dem Klon | `lauf.git_untermodul` | `lauf.git_untermodul grund=gitlink` oder `grund=gitmodules` |
   | 15a | nur beim ersten Start, nach Zeile 15 und `teilweise`, vor Anker und Klon, mit `erlaubt` und mit `ohne-anker`: Unter `refs/agenten/<name>/` im Repo der Person steht kein Ref (Entscheid des Orchestrators, 16.12.2026) | `lauf.git_name_belegt` | keine |
   | 16 | ab dem zweiten Start und nur mit `erlaubt`: Der Anker besteht und zeigt auf `<basis>` des Agenteneintrags. Gilt nur für die Form `geteilt` und läuft vor den Zeilen 14 und 15, weil ohne Anker auch der Baum fehlen kann | `lauf.git_anker_fehlt` | keine |
   | 17 | ab dem zweiten Start: kein inneres Repo und kein Gitlink beim Agenten (Punkt 14). Arbeitsbaum und geholte Stände prüft „Lauf starten“ auf dem Host, den Index im kurzen Einschluss von Zeile 18. alt: „nicht gebaut“ | `lauf.git_inneres_repo` | keine; `lauf.git_pfad: <pfad>` |
   | 18 | ab dem zweiten Start: `git fsck --connectivity-only` im Repo des Agenten, **im Einschluss**, vor dem Harness; auch eine überschrittene Frist (Punkt 12) zählt. alt: „nicht gebaut“ | `lauf.git_agent_kaputt` | keine; lehnt schon der Starter ab, `lauf.einschluss_fehlt` |

   „Schreibt nichts“ meint das Repo der Person und `<agent>`; die Sperre im Zustandsordner entsteht nach Zeile 13. Bei einer vollen Kopie
   entfallen ab dem zweiten Start die Zeilen 14 bis 16: Sie braucht nichts mehr von der Person, und `<basis>` darf dort fehlen.

   Die Prüfung von `rerere.enabled`, die Pflicht von `logs`, die Prüfung von `core.bare` und das 69 für `extensions.worktreeConfig` und
   `sparse-checkout` gelten mit dem eigenen Git-Ordner nicht mehr (Entscheid des Orchestrators, 15.12.2026). alt: „`core.bare` prüft „Lauf
   starten“ noch im Übergang („Stand des Baus“).“

   - **Konten.** Unter Linux haben die Person, „Lauf starten“ und der Agent dasselbe Konto (Entscheid des Orchestrators, 15.12.2026).
     „Gehört dem Konto“ in Zeile 3 meint dieses. Die Zustimmung schützt der Einschluss: `<git>/config` ist darin nicht sichtbar.
   - **Hookpfad (Zeilen 3, 5, 7 und 8).** Die Regeln sind die der Startprüfung des Tors (Vertrag `export-tor`, 13.4, (b) und (c)) und
     von `einrichtung-umstellen` (13.7). Mehrere richtige Einträge sind erlaubt. „Lauf starten“ prüft sie selbst, damit jede Abweichung
     ihren eigenen Grund hat. Zeile 8 fängt danach, was nur das Tor kennt, vor allem den Hookordner und `hook.json`. Den Grund dort
     bildet „Lauf starten“ aus dem Code in der ersten Zeile von stderr des Tors.
   - **Zustimmung (Zeile 6).** „Lauf starten“ schreibt ins Repo der Person nur unter `refs/agenten/<name>/` und die Objekte dazu, und nur
     mit dieser Zustimmung. Den Schlüssel setzt `wb-export-tor einrichtung-umstellen --hookpfad-setzen` mit Wissen der Person, mit
     `--ohne-anker` als `ohne-anker`, nie „Lauf starten“.
   - **Alternates (Zeile 10).** Nennt die Datei einen Ordner, den der Agent schreibt, läse jeder git-Aufruf des Hosts im Repo der Person
     Objekte des Agenten (hergeleitet). Ein Klon mit `--reference` startet darum nicht (OPEN 76).
   - **Harness-Wurzel (Zeile 12).** Eine Harness-Wurzel ist ein Ordner, aus dem „Lauf starten“ das Programm des Harness und dessen Dateien nimmt.
     Liegt eine davon in einem Ort, den der Git-Teil des Einschlusses bindet, endet der Start mit 69. Diese Orte sind die Objekte der Person und das
     Repo des Agenten. Verglichen werden die Pfade nach Auflösen von Verweisen, gleich oder darunter (Entscheid des Orchestrators, 15.12.2026).
     Grund: Im Repo des Agenten könnte der Agent den Harness für den nächsten Start ersetzen (hergeleitet).
   - **Zeilenende (Zeile 13).** „Lauf starten“ liest die drei Werte im Repo der Person mit der Konfiguration des Systems und der Person, weil
     `core.autocrlf` unter Windows in der des Systems steht. Das ist der einzige Aufruf ohne `GIT_CONFIG_NOSYSTEM` und `GIT_CONFIG_GLOBAL`.
     Die Person ist hier ihr Heim (`HOME`); `XDG_CONFIG_HOME` zählt nicht. `core.autocrlf` ist ein Wahrheitswert oder `input`,
     `core.safecrlf` ein Wahrheitswert oder `warn`, `core.eol` ist `lf`, `crlf` oder `native`. Die Schreibweisen sind die von git, ohne
     Groß und Klein, auch `yes`, `on`, `1`, `no`, `off` und `0`. Nicht gesetzt ist kein Fehler. Die Prüfung steht vor den Zeilen 14 und 15, weil git bei
     einem unbekannten Wert von `core.autocrlf` schon das Lesen eines Baums abbricht (gemessen). Die Werte kommen beim Aufbau fest in die
     `config` des Agenten, und die Ansichten bekommen sie mit `-c` (Punkt 13).
   - **Dritte Zeile.** Nach dem Code und dem Grund steht, je nach Grund:
     - `fehlt`, `falsch`, `fremd`, `config_rechte`, `tor_hookpfad_falsch` und `einrichtung_pruefen`: `lauf.git_einrichtung: wb-export-tor
       einrichtung-umstellen --hookordner <hookordner> --repo <repo> --hookpfad-setzen`. `<repo>` ist `git.repo` der Startdatei (alt: „der Ordner über `<git>`, wenn
       `<git>` auf `.git` endet, sonst der Arbeitsordner“). Jeder Pfad steht als ein Wort der Shell da: unverändert aus Buchstaben, Ziffern und
       `/._-+,:=@%_`, sonst in einfachen Anführungszeichen mit `'\''` für jedes `'`.
     - `include`: `lauf.git_hinweis: include und includeIf aus der config des Repos entfernen`.
     - `config_worktree`: `lauf.git_hinweis: core.hooksPath aus config.worktree entfernen`.
     - `geteilt`: `lauf.git_hinweis: core.sharedRepository gibt einer Gruppe Schreibrechte`.
     - `alternates`: `lauf.git_hinweis: Repos mit eigenen objects/info/alternates sind nicht moeglich`.
     - `gitlink` und `gitmodules`: `lauf.git_hinweis: Repos mit Untermodulen sind nicht moeglich`.
     - Sonst gibt es keine dritte Zeile.
   - **Befund (Zeile 8, nur `grund=einrichtung_pruefen`; Entscheid des Orchestrators, 21.12.2026).** Der Code und der Grund bleiben, wie sie
     sind. Danach steht als letzte Zeile `lauf.git_befund: <text>`, damit ein roter Lauf zeigt, warum die Prüfung nicht bestand. Der Text
     hat eine von drei Formen: `start: <Fehler des Systems>` (das Trampolin startet nicht, zum Beispiel `Text file busy (os error 26)`;
     der Fehler nennt keinen Pfad), `pfad ohne UTF-8` oder `rc=<exitcode>: <Anfang von stderr>` (unter Unix auch `signal=<nummer>`).
     Er ist nur für den Menschen und kein Teil des Codes: `exitcode`, `code` und der Vergleich zweier Fehler ignorieren ihn. Er ist begrenzt:
     höchstens 240 Zeichen, bei Kürzung mit `...` am Ende; die Zeilen von stderr stehen mit ` | ` in einer Zeile; jedes Zeichen außer druckbarem
     ASCII wird `?`. Die Umgebung des Trampolins ist leer (Punkt 6), also kann kein Geheimnis aus der Umgebung in seinem stderr stehen. Einen
     Filter für Pfade oder Geheimnisse gibt es hier nicht: stderr des Tors nennt feste Texte, und was ein anderes Programm dort schriebe,
     schneidet die Grenze von 240 Zeichen. Der Text kann darum Pfade enthalten (etwa Heimpfade) und, wenn ein anderes Programm sie schreibt,
     Zugangsdaten in URLs. Er steht deshalb nur auf stderr von `lauf` und nicht im Protokoll der Kette; erst ein Filter für solche Stellen
     (OPEN, eigener Auftrag) erlaubte ihn dort (Entscheid des Orchestrators, 22.12.2026). Ein Code des Tors mit eigenem Grund (`tor_hook_fehlt` und die drei anderen) hat keine Befundzeile.
     Dieselbe Zeile gilt unter Windows, dort mit `rc=<exitcode>` des Tors im eigenen Prozess.
   - **Gründe.** Zeile 3: Wer die Datei oder ihren Ordner schreiben darf, setzt Hookpfad und Zustimmung selbst (hergeleitet). Zeile 4: Eine eingebundene
     Datei könnte nach der Prüfung einen anderen Hookpfad liefern (hergeleitet). Zeilen 5 und 7: Der Push der Person ist die Grenze, also muss
     dort der Hook des Tors laufen. Zeile 15: git des Hosts steigt sonst in ein Repo ab, dessen Konfiguration der Agent schreibt (gemessen, Punkt 14).
   - **`fsck` (Zeile 18).** Das Repo des Agenten prüft nur der Einschluss selbst. Der Aufruf liest die Konfiguration des Agenten und läuft darum nie
     auf dem Host. Beim ersten Start entfällt er, weil der Klon frisch ist. Er findet fehlende Objekte, zum Beispiel nach einem gelöschten Anker
     (gemessen: rc 2 unter Linux). Er ist eine Betriebsprüfung und keine Grenze: Seine Antwort entsteht in einem Repo des Agenten.

   **Feste Umgebung jedes git-Aufrufs des Hosts.** Programm `/usr/bin/git`, geleerte Umgebung, `PATH=/usr/bin:/bin`, `LC_ALL=C`,
   `GIT_CONFIG_NOSYSTEM=1`, `GIT_CONFIG_GLOBAL=/dev/null`, `GIT_PROXY_COMMAND=` (leer), `GIT_TERMINAL_PROMPT=0`, `GIT_OPTIONAL_LOCKS=0`,
   `GIT_NO_LAZY_FETCH=1`, davor `--no-replace-objects -c core.hooksPath=/dev/null -c core.fsmonitor=false -c protocol.ext.allow=never
   -c core.sshCommand=ssh -c core.gitProxy= -c credential.helper= -c core.askPass= -c gc.auto=0 -c maintenance.auto=false`. Neu seit
   15.12.2026 sind `GIT_NO_LAZY_FETCH` und die letzten vier Werte: Kein Aufruf lädt Objekte nach, fragt nach einem Zugang oder räumt im
   Repo der Person auf.

   **Unter Windows (K4-S9, Entscheid des Orchestrators, 16.12.2026, nach der Messung mit Git für Windows 2.56.1).** Statt
   `core.hooksPath=/dev/null` steht `core.hooksPath=<git.exe>\keine-hooks`, mit `<git.exe>` aus `git_programm`. Statt
   `GIT_CONFIG_GLOBAL=/dev/null` steht `GIT_CONFIG_GLOBAL=<Produktordner>\leer.gitconfig`, eine leere, nur lesbare Datei des Installers;
   `GIT_CONFIG_NOSYSTEM=1` bleibt. Grund (gemessen): Eine Hookdatei im Hookpfad läuft trotz `hook.<event>.enabled=false`. In einen Ordner
   der Person kann jeder Prozess der Person schreiben, unter einer Datei kann kein Ordner entstehen. `/dev/null` ist unter Windows
   unsicher: `C:\dev\null\reference-transaction` wurde gefunden. Vor jedem Aufruf prüft der Host beides; sonst startet git nicht, und
   „Lauf starten“ wie `holen --buendel` enden mit 69 `lauf.git_aufbau grund=git_programm` oder `grund=leere_konfig`. Einzelheiten im
   Vertrag windows-einschluss, „Hookpfad des Hosts“. alt: „Unter Windows nennt jeder git-Aufruf des Hosts den leeren Ordner
   `<zustand>\agenten\keine-hooks` der Person, und `GIT_CONFIG_GLOBAL` zeigt auf `<zustand>\agenten\leer.gitconfig`“ (Vertrag
   windows-einschluss, Stand vor dieser Änderung).

   **Startordner.** Jeder git-Aufruf des Hosts startet in `/` und nennt seinen Git-Ordner oder seine Datei ausdrücklich. Grund: Im Ordner des
   Agenten fände git sonst dessen `.git` und läse die Konfiguration des Agenten. Fall: `g-host-startordner`.

   **`GIT_ALLOW_PROTOCOL`** ist `https:ssh`, für den Agenten, das Tor und den Host. Nur beim Klon und bei den zwei `fetch` aus Punkt 12 ist es
   `https:ssh:file` (Entscheid des Orchestrators, 15.12.2026). Grund: Mit `https:ssh` lehnt git einen lokalen Pfad ab (gemessen).

   **Was entfällt.** „Lauf starten“ schreibt keine `config.worktree`, keine Schlüssel `extensions.worktreeConfig`, `push.default`,
   `push.autoSetupRemote`, `branch.*` oder `werkbank.<name>.zweig` in `<git>/config`. Die Bindung des Zweigs und 69
   `lauf.git_zweig_fremd` entfallen: Der Agent hat eigene Zweige und kann keinen Zweig der Person auschecken oder verschieben.

   alt (Stand 14.12.2026, ersetzt am 15.12.2026): „

   **Git-Konfiguration der Sitzung** („Lauf starten“, Schritt 6g, vor dem Start des Starters; gebaut in
   `crates/lauf/src/git_ordner.rs`, 14.12.2026).
   - **Schlüssel.** Die eigene Konfiguration `/etc/werkbank/lauf.json` (Besitz root) trägt optional
     `"ausfuhrtor": {"hookordner": "<absoluter Pfad>"}` (Entscheid des Orchestrators, 14.12.2026). Den Schlüssel setzt die
     Installation (root); `wb-export-tor einrichtung-umstellen` prüft ihn nur und nennt bei Fehlen den Schritt der Installation,
     denn der Befehl des Menschen läuft nicht als root (Inhaber des Vertrags `export-tor`, 14.12.2026). Den Hookordner und
     `hook.json` legt die Installation oder der Halter an; das Konto ist die eigene Kennung. Ohne den Schlüssel bleibt alles wie
     bisher. Ein
     Hookordner, der kein absoluter Pfad ist, ein Zeichen trägt, das die festen Bytes nicht tragen (Steuerzeichen, `"`, `\`, `#`,
     `;`, Leerraum am Rand), fehlt, kein Ordner ist (auch kein Verweis) oder dem Konto gehört, beendet den Start mit 69
     `lauf.hookpfad_fehlt`; nie startet ein Lauf still ohne Tor. Nur der Prüfbau nimmt dazu `"konto"` (eine Zahl) an Stelle der
     eigenen Kennung, damit ein Test den Hookordner besitzen darf.
   - **Umgebung des Starts.** Steht `GIT_DIR`, `GIT_WORK_TREE`, `GIT_COMMON_DIR`, `GIT_INDEX_FILE`, `GIT_OBJECT_DIRECTORY` oder
     eine Variable, deren Name mit `GIT_CONFIG` beginnt (auch `GIT_CONFIG_COUNT`, `GIT_CONFIG_KEY_<n>`, `GIT_CONFIG_GLOBAL`,
     `GIT_CONFIG_NOSYSTEM`), in der Umgebung, endet der Start mit 69 `lauf.git_umgebung` (Entscheid des Orchestrators, 14.12.2026).
     Nichts wird still entfernt.
   - **Feste Umgebung jedes git-Aufrufs von „Lauf starten“** (Erkennung, Regel des nackten Ordners, Schlüssel, Prüfung der
     Worktrees und `einrichtung-pruefen`). Das Programm ist `/usr/bin/git`. Die Umgebung ist geleert; gesetzt sind nur
     `PATH=/usr/bin:/bin`, `LC_ALL=C` und die feste Umgebung des Hooks (Vertrag `export-tor`, 13.3): `GIT_CONFIG_NOSYSTEM=1`,
     `GIT_CONFIG_GLOBAL=/dev/null`, `GIT_ALLOW_PROTOCOL=https:ssh`, `GIT_PROXY_COMMAND=` (leer), `GIT_TERMINAL_PROMPT=0`,
     `GIT_OPTIONAL_LOCKS=0`. Vor dem Befehl stehen wie beim Hook `--no-replace-objects -c core.hooksPath=/dev/null -c
     core.fsmonitor=false -c protocol.ext.allow=never -c core.sshCommand=ssh -c core.gitProxy=`. Eine Variable von git außerhalb
     der Liste oben, etwa `GIT_TRACE`, beendet den Start nicht und erreicht keinen dieser Aufrufe (Fall
     `aufruf-git-trace-erreicht-git-nicht`; Gegenprobe ohne Leeren: die Spur entsteht, Einheitsfall
     `git_trace_of_the_own_environment_never_reaches_git`). `einrichtung-pruefen` läuft im Trampolin `werkbank-lauf-kind
     --einrichtung <hookordner> <repo> <konto>` mit derselben Umgebung; es ruft die öffentliche Schnittstelle des Crates
     `exporttor` (`programm::Anschluss`, `hook::Gebaut`), dessen Code unverändert bleibt.
   - **Reihenfolge.** Umgebung, Schlüssel, Suche nach `.git`, Regel des nackten Ordners (Punkt 1), kein `include.*` und kein
     `includeIf.*` in `<git>/config` und `<git>/config.worktree` (je die Datei allein gelesen, sonst 69 `lauf.hookpfad_fehlt`), die
     Ordner (Punkt 5), der Zweig aus `HEAD` des Verwaltungsordners und seine Bindung, die festen Bytes, die Schlüssel in
     `<git>/config`, `einrichtung-pruefen` für den Arbeitsordner, dann die Worktrees des Menschen. Was vor einem Fehler geschrieben
     ist, bleibt: die Bindung des Zweigs, die festen Bytes des Agenten und die Schlüssel der Sitzung; der nächste Start schreibt
     dieselben Werte.
   - **Worktrees des Menschen** (Entscheid des Orchestrators, 14.12.2026). „Lauf starten“ liest außerhalb des Einschlusses
     `git worktree list --porcelain -z`. Jeder Eintrag außer dem nackten Ordner und dem Arbeitsordner ist ein Worktree des
     Menschen, auch ein alter, dessen Ordner fehlt. Jeder muss `core.hooksPath` in seiner eigenen Konfiguration tragen (`git config
     --worktree`, aufgelöst gleich dem Hookordner), und `einrichtung-pruefen` muss für ihn bestehen. Sonst endet der Start mit 69
     `lauf.mensch_hookpfad_fehlt`; die Zeilen danach nennen den Worktree (`lauf.git_worktree: <pfad>`) und den Einrichtungsschritt
     in der vollen Form, die der Mensch unverändert ausführen kann (`lauf.git_einrichtung: wb-export-tor einrichtung-umstellen
     --hookordner <hookordner> --repo <worktree> --hookpfad-setzen`; OPEN 57). „Lauf starten“ setzt dort die echten Pfade ein, jeden
     als ein Wort der Shell: unverändert aus Buchstaben, Ziffern und `/._-+,:=@%_`, sonst in einfachen Anführungszeichen mit `'\''`
     für jedes `'` (Fall `the_codes_of_the_git_folder_end_the_start_with_69_and_name_the_set_up`). `--hookpfad-setzen` ist die
     Zustimmung des Menschen zum Setzen von `core.hooksPath`; „Lauf starten“ setzt davon nichts selbst. „Lauf starten“ ändert einen Worktree
     des Menschen nie; den Worktree des Agenten richtet es selbst ein. Grund: Der Agent kann Zweige des Menschen verschieben (OPEN
     58); erst ein Hook im Worktree des Menschen prüft dessen nächsten Push. Fälle:
     `every_worktree_of_the_human_needs_the_hook_path_with_its_counter_probe` (ohne Hookpfad, mit Hookpfad, ein zweiter alter
     Worktree; Gegenprobe ohne die Prüfung: derselbe Fall startet) und `aufruf-git-mensch-ohne-hookpfad`. **Grenze:** Ein Mensch,
     der den Hook umgeht (eigener Klon, `--no-verify`), ist nur durch A160 gedeckt. A160 prüft jeden Push, gleich wer sendet
     (Vertrag `export-tor`).
   - `<v>/config.worktree` bekommt diese festen Bytes: `[core]`, LF, Tab, `hooksPath = <hookordner>`, LF, `[gc]`, LF, Tab,
     `reflogExpire = never`, LF, Tab, `reflogExpireUnreachable = never`, LF, `[repack]`, LF, Tab, `updateServerInfo = false`, LF.
     „Lauf starten“ liest die Datei nach dem Umbenennen zurück; weichen die Bytes ab, endet der Start mit 69
     `lauf.hookpfad_fehlt`. Den Vergleich der ganzen Datei in `einrichtung-pruefen` baut der Inhaber des Vertrags `export-tor`
     (OPEN 59). „Lauf starten“ schreibt eine neue Datei im selben Ordner (Modus 0600, exklusiv angelegt) und benennt sie
     dann um; nie `git config --worktree`. alt: feste Bytes nur `[core]`, LF, Tab, `hooksPath = <hookordner>`, LF.
   - Grund für `[gc]` und `[repack]` (Zustimmung des Inhabers des Vertrags `export-tor`, 14.12.2026, nach Messung): `gc` lässt die
     Reflogs aller Worktrees ablaufen und schrieb ohne die Zeilen je Worktree des Menschen `error: cannot lock ref
     'worktrees/<mensch>/HEAD': Unable to create '<git>/worktrees/<mensch>/HEAD.lock': Read-only file system`; `repack` schrieb
     `error: unable to update <git>/info/refs: Read-only file system`, und eine automatische `gc` schrieb diese Zeile mitten in
     einen Commit (gemessen). Mit den Zeilen laufen `gc`, `maintenance run --task=gc` und `repack` ohne Fehlerzeile mit rc 0, auch
     die automatische `gc`; `gc.auto=0` ist darum nicht nötig (gemessen). Fall:
     `h_git_nackt_without_the_lines_of_gc_and_repack_the_agent_gets_error_lines` mit Gegenprobe. Folge: Die Reflogs im Worktree des
     Agenten wachsen, `gc` des Agenten räumt sie nicht auf; der Mensch räumt mit seinem `gc` auf.
   - In `<git>/config` setzt es `extensions.worktreeConfig=true`, `branch.autoSetupMerge=false`, `push.default=current`,
     `push.autoSetupRemote=false` und die Verfolgung des Zweigs: `branch.<zweig>.remote=origin` und
     `branch.<zweig>.merge=refs/heads/<zweig>`. `<zweig>` ist der Zweig der ersten Einrichtung (Bindung des Zweigs, unten); ein
     losgelöstes `HEAD` bei der ersten Einrichtung beendet den Start. Der Agent kann diese Datei nicht schreiben; was er sonst
     bräuchte, steht damit schon dort. Die
     Verfolgung ist die einzige Verwendung des Zweigs: Er ist kein Ziel, das „Lauf starten“ für einen Push setzt (das Ziel wählt
     git nach `push.default=current` und `branch.<zweig>.remote`), steht nicht in den festen Bytes und in keiner Meldung außer der
     Zeile unten.
   - **Bindung des Zweigs** (Entscheid des Orchestrators, 14.12.2026). `HEAD` des Verwaltungsordners liegt im schreibbaren `<v>`.
     „Lauf starten“ liest es vor dem Start außerhalb des Einschlusses. Grund: Ohne die Bindung setzte „Lauf starten“ die Verfolgung
     eines Zweigs des Menschen, sobald der Agent `HEAD` etwa auf `refs/heads/main` stellt, und änderte so dessen Ziel von `pull`
     und `push`.
     - Die erste Einrichtung des Verwaltungsordners `<name>` schreibt den Zweig aus `HEAD` nach `werkbank.<name>.zweig` in
       `<git>/config`, das der Einschluss nur lesend bindet. Nur für diesen Zweig schreibt „Lauf starten“ die Verfolgung.
     - Nennt `HEAD` bei einem späteren Start einen anderen Zweig oder keinen (losgelöst), startet der Lauf wie sonst. „Lauf
       starten“ schreibt dann keine Verfolgung und ändert keinen Eintrag `branch.*`; die übrigen Schlüssel der Sitzung behalten
       ihre Werte, `<git>/config` bleibt Byte für Byte gleich. Vor der Übergabe steht auf der Standardfehlerausgabe eine
       Hinweiszeile: `lauf.git_zweig: <zweig der ersten Einrichtung>, HEAD: <anderer Zweig oder ->, keine Verfolgung gesetzt`.
       Exit und Ablauf bleiben wie ohne Wechsel. So bleibt `checkout -b` in einer Sitzung normale Arbeit (Punkt 7).
     - Nennt `HEAD` einen Zweig, den ein anderer Worktree ausgecheckt hat (`git worktree list`, auch ein alter ohne Ordner), endet
       der Start mit 69 `lauf.git_zweig_fremd` (`Zweig im Worktree des Menschen ausgecheckt`), bevor eine Datei geschrieben ist,
       auch bei der ersten Einrichtung. Die Zeilen danach nennen den Zweig und den Worktree: `lauf.git_zweig: <zweig>` und
       `lauf.git_worktree: <pfad>`. Dann teilten sich Agent und Mensch einen Zweig, und ein Commit des Agenten verschöbe den
       ausgecheckten Zweig des Menschen unter dessen Index. git fängt das nicht allgemein ab (gemessen mit git 2.55.0):
       `checkout main` und `switch main` lehnen ab (`fatal: 'main' is already used by worktree at '<mensch>'`, rc 128);
       `checkout --ignore-other-worktrees main`, `symbolic-ref HEAD refs/heads/main` und das Schreiben von `HEAD` gehen mit rc 0
       durch, und `git worktree list` nennt danach beide Worktrees auf `refs/heads/main`.
     - Fälle: `another_branch_in_head_starts_without_tracking_with_its_counter_probe` (neuer Zweig, Zweig des Menschen ohne
       Worktree, losgelöst, Rückkehr auf den Zweig der ersten Einrichtung; Gegenprobe ohne die Bindung: die Verfolgung von
       `feature` des Menschen wechselt von seinem Remote auf `origin`),
       `head_on_the_checked_out_branch_of_the_human_ends_the_start_with_its_counter_probe` (Gegenprobe ohne die Prüfung: die
       Verfolgung von `main` würde geschrieben), `aufruf-git-zweig-gewechselt` und `aufruf-git-zweig-fremd`.
   - Steht `include.*` oder `includeIf.*` in `<git>/config` oder `<git>/config.worktree`, endet der Start mit 69
     `lauf.hookpfad_fehlt`: Eine eingebundene Datei könnte nach dem Start einen anderen Hookpfad liefern. In der Konfiguration eines
     Worktrees des Menschen fängt es `einrichtung-pruefen` (es liest jede Ebene mit den eingebundenen Dateien; Fall
     `the_real_check_refuses_a_human_whose_include_gives_another_hook_path`). alt: „Steht `include.*` oder `includeIf.*` in der
     Konfiguration des Repos oder des Worktrees, meldet `einrichtung-pruefen` `et.hookpfad_falsch`“ (das Tor prüft `include.*`
     heute nicht; OPEN 59).
   - Danach ruft es `einrichtung-pruefen` (Vertrag `export-tor`, Abschnitt 13.4). Scheitert ein Schritt, endet der Start mit 69
     `lauf.hookpfad_fehlt` (`Hookpfad der Sitzung nicht einrichtbar`), bevor ein Agent läuft. Ein Projekt ohne Ausfuhrtor bleibt
     unverändert: kein Feld `git`, keine Bindung, keine Einrichtung.

   “ (Ende alt)

7. **Normaler Ablauf.** Gemessen im Einschluss unter Linux, je rc 0 und ohne liegen gebliebene Sperrdatei: `add`, `commit`, `branch`,
   `branch -d`, `branch -m`, `tag`, `tag -d`, `checkout -b`, `cherry-pick`, `commit --amend`, `rebase`, `merge`, `stash list`,
   `pack-refs --all` und `gc`. `CHERRY_PICK_HEAD` bleibt nicht liegen. Diese Messung gab dem Agenten `user.name` und `user.email` über
   die Umgebung und setzte keinen Hookpfad. Mit genau den drei Schlüsseln aus Punkt 4 sind unter Linux `commit` und der Hook gemessen, die
   übrigen Befehle nicht (OPEN 63).

   `fetch`, `pull` und `push` nach `origin` scheitern im Einschluss: `origin` nennt den Pfad der Person, und dort ist nur `objects`
   sichtbar (hergeleitet). Einen neueren Stand des Grundzweigs bekommt der Agent darum nicht von selbst (OPEN 67). `git config`,
   `branch --set-upstream-to` und `worktree add` ändern nur das Repo des Agenten.

   alt (Stand 14.12.2026, ersetzt am 15.12.2026): „

   **Normaler Ablauf und Grenzen der nur lesenden Konfiguration** (gemessen mit echtem bwrap und git). Commit, Zweig, `checkout -b`
   von `origin/main`, `fetch`, `stash`, Push mit Namen und nach `push.default=current`, `pull`, `gc`, `pack-refs`,
   `maintenance run --task=gc` und `repack` laufen neben dem Worktree des Menschen ohne Fehlerzeile; die Hooks laufen und lehnen ab,
   solange der Hookordner es tut. Nach einer Sitzung des Agenten führt der Mensch draußen im selben Ordner `commit`, `branch`,
   `checkout`, `config`, `fetch`, `branch --set-upstream-to`, `pull`, `push`, `push -u`, `stash`, `gc` und `branch -D` ohne
   Fehlerzeile aus (Fall `h_git_nackt_the_human_runs_the_normal_flow_outside_in_the_same_folder`). Jede Änderung der gemeinsamen Konfiguration scheitert
   laut: `git config`, `branch -m` (Exit 128), `branch --set-upstream-to`, `checkout --track` und `push -u` schreiben `could not
   write config file`; `branch -D` löscht den Zweig und warnt. `git worktree add` scheitert. Fälle in
   `crates/einschluss/tests/git_ordner.rs`: `h_git_ordner_gebunden_the_normal_flow_runs_without_an_error_line`, mit der
   Werkzeug-Zelle `h_git_ordner_gebunden_the_normal_flow_runs_in_the_tool_cell_too`, und
   `h_git_ordner_gebunden_a_change_of_the_shared_configuration_fails_loudly`.

   “ (Ende alt)

8. **Angriffe von innen.** Der Agent darf in `<agent>/.git` alles ändern. Geschützt ist, was außerhalb liegt:

   - Das Repo der Person: Kein Schreiben, Anlegen, Umbenennen oder Löschen in `<git>` (gemessen für `<git>/objects`; der Rest ist nicht
     sichtbar).
   - Der Host: Gepflanzte Programme in `<agent>/.git` laufen nicht auf dem Host. Geprüft sind `core.fsmonitor`,
     `uploadpack.packObjectsHook`, `core.sshCommand`, `core.alternateRefsCommand`, `filter.<x>.clean`, `diff.<x>.textconv`,
     `diff.external`, `core.pager` und die Hooks `pre-upload-pack`, `post-checkout`, `reference-transaction` und `pre-commit`. Auf dem
     Holweg und in den Ansichten entstand keine Marke (gemessen). Kontrolle: Ein `git status` ohne Vorgaben direkt im Repo des Agenten
     führt `core.fsmonitor` aus (gemessen).
   - Der Anker: Ein Zweig `basis` des Agenten landet unter `zweige/basis` und ändert den Anker nicht (gemessen unter Windows; unter
     Linux hergeleitet aus derselben Zuordnung).

   alt (Stand 14.12.2026, ersetzt am 15.12.2026): „

   **Angriffe von innen** (Fall `h-git-ordner-gebunden`). Jeder dieser Angriffe scheitert, der Hook läuft danach in derselben und in
   der nächsten Sitzung, und die Dateien der Bindung behalten auf dem Host ihre Bytes: `config --worktree --remove-section` und
   `--rename-section`, `extensions.worktreeConfig=false`, Umleiten, Kürzen, Löschen, Umbenennen, Ersetzen und `chmod` von
   `config.worktree`, Umleiten und Ersetzen von `config`, Umbenennen und Neuanlegen des Verwaltungsordners, Umschreiben, Ersetzen und
   Löschen von `.git`, eine eigene Verwaltung unter `/tmp`, `commondir` und `gitdir` umschreiben, `worktree add`, `worktrees` und den
   Git-Ordner umbenennen, und die Wege zum Menschen: `config.worktree` des Hauptworktrees schreiben, mit `git --git-dir` setzen
   oder ersetzen, einen Hook in `<git>/hooks` anlegen, den Ordner `hooks` umbenennen. Fall:
   `h_git_ordner_gebunden_every_attack_from_inside_fails_and_the_hook_stays`. Gegenprobe:
   `h_git_ordner_gebunden_counter_probe_without_the_binds_each_attack_succeeds`; ohne die Bindungen von `.git`, `worktrees`, `<v>`,
   `commondir` und `gitdir` schalten fünf Angriffe den Hook ab, und ohne je eine der beiden Bindungen des Hauptworktrees findet der
   Mensch die Datei des Agenten. Der Zustand des Menschen bleibt ebenso (Fall `h-git-nackt`): `HEAD`, `index`, `rebase-merge` mit
   `exec` und `sequencer/todo` unter `<git>/worktrees/<mensch>/`, `info/attributes`, `info/exclude`, ein Ordner in `modules/` und
   `core.bare` in `<git>/config.worktree`. Fall: `h_git_nackt_the_state_of_the_human_stays_and_the_counter_probe_changes_it`; ohne
   die jeweilige Bindung ändert jeder dieser Angriffe den Ort.

   “ (Ende alt)

9. **Wege ohne Hook.** Der Agent kann den Hook in seinem Repo mit `-c core.hooksPath`, `--no-verify`, einer geänderten Umgebung oder
   `commit-tree` umgehen. Ein Commit ohne Kennzeichnung (A77) fällt darum sicher erst beim Push der Person auf. Das ist eine benannte
   Grenze. Die Variablen gelten auch in einem Klon und mit `GIT_COMMON_DIR`; beide Wege gehen erst ohne Hook, wenn der Agent die Variablen
   selbst entfernt (Fall `h_ohne_hook_restwege_reach_the_server_without_a_hook_and_stay_a_named_boundary`). Der Agent pusht nie: Er hat im Einschluss weder Zugangsdaten noch Netz zum Ziel (Entscheid des Orchestrators, 15.12.2026; ob
   der Zugang des Halters unerreichbar ist, bleibt in OPEN 54 zu messen).

   alt (Stand 14.12.2026, ersetzt am 15.12.2026): „

   **Wege ohne Hook** (Fall `h-ohne-hook-restwege`; gemessen offen, benannte Grenze, getragen vom Server). Ein anderer gemeinsamer
   Ordner über `GIT_COMMON_DIR`, `git send-pack`, ein Commit über `commit-tree` und `update-ref`, ein Klon, der pusht,
   `GIT_CONFIG_COUNT`, `-c core.hooksPath` und `--no-verify` erreichen das Ziel ohne Hook. Fall:
   `h_ohne_hook_restwege_reach_the_server_without_a_hook_and_stay_a_named_boundary`; wird einer dieser Wege zu, ist der Fall rot, und
   dieser Punkt ist zu ändern.

   “ (Ende alt)

10. **Fälle.** Die Liste steht am Ende dieses Abschnitts („Fallliste“). Für den Stand des Baus gibt es:
    - in `faelle/` alle Fälle `aufruf-git-*`: der erste Start mit Klon (`aufruf-git-klon`, auch die acht Variablen, die Bindung und die Identität) und
      mit voller Kopie (`aufruf-git-klon-kopie`), jede Prüfung am Repo der Person, `aufruf-git-ohne-angaben`, `aufruf-git-anker-ohne-eintrag`,
      `aufruf-git-arbeitsordner-voll`, `aufruf-git-grundzweig-fehlt` und als Gegenproben `aufruf-git-ohne-repo` und `aufruf-git-ohne-schluessel`;
    - erster und zweiter Start, Anker, Eintrag, Sperre und Ort mit Gegenprobe in `crates/lauf/src/git_ordner/tests.rs`, die Prüfungen an der Person in
      `crates/lauf/src/git_person/tests.rs`, mit echtem `einrichtung-pruefen` in `crates/lauf/tests/git_einrichtung.rs`;
    - Bindung, normaler Ablauf, Umgebung und Aufräumen der Person mit echtem `bwrap` und echtem git in `crates/einschluss/tests/git_ordner.rs`;
    - `aufruf-git-person-geheim` lässt der Läufer von `lauf` aus, weil die Abweisung vom Starter des ausgelieferten Baus kommt. Mit dem echten
      Starter prüft sie `crates/einschluss/tests/starter_programm.rs`.

    alt (Stand vor dem Bau des Klons): „

    - in `faelle/`: `aufruf-git-mensch-ohne-hookpfad`, `aufruf-git-mensch-hookpfad-fremd`, `aufruf-git-mensch-config-worktree-hookpfad`,
      `aufruf-git-konfig-include`, `aufruf-git-zustimmung-fehlt`, `aufruf-git-zustimmung-fremd`, `aufruf-git-zustimmung-ohne-anker`,
      `aufruf-git-config-schreibbar`, `aufruf-git-geteilt`, `aufruf-git-alternates`, `aufruf-git-alternates-leer`,
      `aufruf-git-untermodul-gitlink`, `aufruf-git-untermodul-gitmodules`, `aufruf-git-zeilenende-fremd` und
      `aufruf-git-zeilenende-gesetzt`; die sieben Variablen prüft `aufruf-git-ordner-nur-lesend`;
    - die Einheitsfälle je Prüfung mit Gegenprobe in `crates/lauf/src/git_person/tests.rs` und die Fälle mit echtem
      `einrichtung-pruefen` in `crates/lauf/tests/git_einrichtung.rs`;
    - die übrigen Fälle `aufruf-git-*` und `h-git-*` des gemeinsamen Ordners. Sie entfallen mit dem Übergang.

    “ (Ende alt)

    alt (Stand 14.12.2026, ersetzt am 15.12.2026): „

    **Fälle von „Lauf starten“.** `aufruf-git-ordner-nur-lesend` (die Beschreibung trägt `git`, die zwölf Bindungen stehen nach dem
    Arbeitsordner), `aufruf-git-ordner-schreibbar-darueber` (Git-Ordner im Arbeitsordner: Exit 5 `ueberlappt`),
    `aufruf-git-konfig-gesetzt` (feste Bytes in `config.worktree`, die Schlüssel in `config`, `einrichtung-pruefen` rc 0, dann der
    Start), `aufruf-git-konfig-include` (`include.path` in `config`: 69 `lauf.hookpfad_fehlt`) und die drei Fälle des nackten
    Ordners (Punkt 1: `aufruf-git-bare-im-gemeinsamen-config`, `aufruf-git-worktree-im-gemeinsamen-config`, `aufruf-git-ohne-bare`,
    je 69 `lauf.git_nicht_nackt`) und die Fälle von Schritt 6g: `aufruf-git-ohne-schluessel` (alles wie bisher),
    `aufruf-git-schluessel-kaputt`, `aufruf-git-umgebung-git-dir`, `aufruf-git-umgebung-git-config-count`,
    `aufruf-git-trace-erreicht-git-nicht`, `aufruf-git-zweig-gewechselt`, `aufruf-git-zweig-fremd` und
    `aufruf-git-mensch-ohne-hookpfad`. Der Läufer von `lauf`
    (`crates/lauf/tests/faelle.rs`) baut die Welt mit echtem git und dem echten Trampolin; er lässt nur
    `aufruf-git-ordner-schreibbar-darueber` aus, weil dessen zweite Zeile vom Starter des ausgelieferten Baus kommt. Dazu die
    Einheitsfälle in `crates/lauf/src/git_ordner/tests.rs` und die Fälle mit echtem `einrichtung-pruefen` in
    `crates/lauf/tests/git_einrichtung.rs`.

    “ (Ende alt)

11. **Andere Systeme.** Der eigene Git-Ordner gilt auch unter macOS und Windows (Entscheid des Orchestrators, 15.12.2026). Windows:
    Vertrag `windows-einschluss`, „Nachtrag 15.12.2026: Eigener Git-Ordner des Agenten“. macOS: Vertrag `macos-einschluss`, Abschnitt
    „Eigener Git-Ordner des Agenten“. Unter Windows ist er gebaut und bis zur Messung gesperrt („Stand des Baus“), unter macOS ist nichts
    davon gebaut. Nachtrag 16.12.2026: Schritt 6g unter macOS, den Ort von `<zustand>/agenten/` und den Lauf für das Bündel unter dem
    Merkmal regelt Fassung 2 dort, Abschnitt 6.3. alt: „Gebaut ist dort nichts davon.“

    alt (Stand 14.12.2026, ersetzt am 15.12.2026): „

    **Andere Systeme.** Windows: Vertrag `windows-einschluss`, Abschnitt „Nachtrag 14.12.2026: Git-Ordner eines verknüpften
    Worktrees (W3)“, zu messen in M-2. macOS: Vertrag `macos-einschluss`, Abschnitt „Git-Ordner eines verknüpften Worktrees“, zu messen in M-1; macOS behält keinen
    Lauf mit dem Einschluss.

    “ (Ende alt)

12. **Ende der Sitzung: Bündel, Quarantäne, Holen** (neu; kein alter Text).

    „Lauf starten“ holt die Arbeit nach dem Ende des Harness. Es ruft nie `git fetch` mit dem Repo des Agenten auf. Grund: Ein direkter
    `fetch` liest die Konfiguration des Agenten. Mit einer zerstörten `config` endet er mit rc 128 `bad config line`, der `fetch` aus dem
    Bündel nicht (gemessen).

    1. **Bündel im Einschluss.** Am Ende der Sitzung sind alle Prozesse des Harness beendet. „Lauf starten“ leert `<ausgabe>` und startet einen zweiten,
       kurzen Einschluss mit denselben Bindungen, dazu `--bind <ausgabe> <ausgabe>`. Darin läuft im Arbeitsordner
       `git bundle create <ausgabe>/<name>.bundle --branches --not <basis>`. `<ausgabe>` ist
       `<zustand>/agenten/<schlüssel>/ausgabe` (0700); `<schlüssel>` ist der Name des Agenteneintrags, der SHA-256 des Arbeitsordners. Der
       Einschluss bekommt einen eigenen leeren Zustandsordner, der danach entfällt, und weder die Sockets für Worker-Anfragen und Gate noch
       ein Gespräch. `<basis>` kommt aus dem Agenteneintrag, nie aus dem Repo des
       Agenten. Der Harness selbst sieht `<ausgabe>` nie (Vorschlag).
    2. **Keine neuen Commits.** Ohne neue Commits legt git kein Bündel an (hergeleitet). Darum zählt derselbe Einschluss vorher mit
       `git rev-list --count --branches --not <basis>`. Bei 0 endet das Holen ohne Fehler mit der Hinweiszeile
       `lauf.git_hinweis: keine neuen Commits des Agenten`.
    3. **Prüfung der Datei auf dem Host**, nachdem kein Prozess dieses Einschlusses mehr lebt:

       | Prüfung | sonst Grund |
       |---|---|
       | Der Pfad ist genau `<ausgabe>/<name>.bundle`, und `<ausgabe>` ist noch der eigene Ordner des Hosts | `pfad` |
       | Die Datei ist eine normale Datei und kein Verweis; geöffnet ohne Folgen von Verweisen | `art` |
       | Die Zahl der harten Verweise ist genau 1 | `verweise` |
       | Die Größe liegt unter der Grenze, vorläufig 1 GiB (OPEN 69) | `groesse` |

       „Lauf starten“ öffnet die Datei einmal, prüft am offenen Deskriptor, kopiert höchstens bis zur Grenze neben die Quarantäne und holt
       nur aus dieser Kopie. So zählt genau das, was geprüft ist (Vorschlag).
    4. **Quarantäne.** Neuer Ordner `<zustand>/agenten/<schlüssel>/q-<zufall>` (0700), den kein Einschluss sieht: `git init --bare` mit dem Hash-Format der Person.
       `objects/info/alternates` enthält genau eine Zeile, `<git>/objects`. Dann holt der Host dorthin, mit fester Frist von vorläufig 120 s:
       `git -c fetch.fsckObjects=true -c transfer.fsckObjects=true fetch --no-tags --no-prune --no-write-fetch-head <kopie> '+refs/heads/*:refs/heads/*'`.
    5. **Holen ins Repo der Person.** Nur nach rc 0 aus Schritt 4:
       `git -c fetch.fsckObjects=true -c transfer.fsckObjects=true fetch --no-tags --no-prune --no-write-fetch-head --atomic <quarantäne>
       '+refs/heads/*:refs/agenten/<name>/zweige/*'`. Die Zuordnung ist fest. Der Agent wählt nur den Teil nach `zweige/`.
    6. **Aufräumen.** Quarantäne, Kopie und Bündel löscht der Host nach Erfolg und nach einem Fehler. Vorher nimmt er den Packdateien der
       Quarantäne den Schreibschutz (unter Windows gemessen nötig, sonst ohne Schaden). Im Ausgabeordner tut er das nie: Dort könnte ein
       Name des Agenten ein Verweis sein. Reste einer hart beendeten Sitzung löscht der nächste Lauf, der die Sperre hält.

    Ohne Anker (`ohne-anker`) kann `<basis>` bei der Person fehlen; dann entsteht das Bündel ohne `--not <basis>` (hergeleitet).

    **Schalter.** Kein `fetch` des Hosts nutzt `--prune`. `--no-write-fetch-head` steht in beiden Aufrufen (Entscheid des Orchestrators,
    15.12.2026): Sonst schriebe git `FETCH_HEAD` im Repo der Person, und ihr `git merge FETCH_HEAD` träfe Arbeit des Agenten. `--no-tags` und
    `--atomic` sind ein Vorschlag. Grund für `--no-prune`: Mit `fetch.prune=true` bei der Person löschte der
    `fetch` sonst früher geholte Zweige, die im neuen Bündel fehlen (hergeleitet). `git bundle verify` darf vorher laufen, ist aber keine
    Grenze.

    **Gemessen dazu:**
    - `git bundle verify` meldet ein abgeschnittenes und ein verfälschtes Bündel als gut (rc 0). Erst der `fetch` lehnt beide ab (rc 1), und
      es entsteht kein neuer Ref.
    - Ohne Quarantäne bleiben nach einem schlechten Bündel `tmp_pack_*`-Dateien in `<git>/objects/pack` liegen. Mit Quarantäne liegen
      die Reste nur dort, und das Repo der Person bekommt keinen.
    - Ein gutes Bündel kommt über beide `fetch` mit rc 0 an, ohne Rest bei der Person.
    - In einem Repo mit 26155 Dateien und 20 Commits dauerten Bündel (138 ms) und `fetch` in die Quarantäne (939 ms) zusammen rund 1,1 s.

    **Hergeleitet:** Ohne Quarantäne könnte ein Agent den Objektordner der Person mit Resten füllen. Läge die Quarantäne an einem Ort, den
    der Einschluss schreiben darf, könnte der Agent sie zwischen beiden `fetch` ändern; die Person läse dann wieder eine Konfiguration des
    Agenten.

    **Wenn etwas scheitert.** Die Arbeit bleibt unverändert in `<agent>`. „Lauf starten“ löscht dort nichts. Es meldet laut
    `lauf.git_buendel: Arbeit des Agenten nicht geholt`, danach `lauf.git_buendel grund=<y>` und `lauf.git_pfad: <agent>`. Die Gründe sind
    `einschluss`, `frist`, die vier aus Schritt 3, `quarantaene` und `holen`. Der Exitcode des Harness bleibt (OPEN 70). Hat der Starter
    schon den Harness abgelehnt (Exit 5), entfällt die Meldung mit `einschluss`: Sie sagte nichts Neues. Einen
    Rückfall auf einen direkten `fetch` gibt es nie.

    **Eigener Aufruf.** `holen --buendel <pfad>` ist ein eigener Aufruf des Hosts für die Schritte 3 bis 6. Er nimmt nur einen Pfad im festen
    Ausgabeordner, sonst `lauf.git_buendel grund=pfad`. Die Form ist genau `werkbank-lauf holen --buendel <pfad>`. Repo, Name und `<basis>`
    liest er aus dem Agenteneintrag, prüft das Repo der Person mit den Zeilen 2 bis 7, 9 und 10 aus Punkt 6 und nimmt dieselbe Sperre;
    läuft der Agent noch, endet er mit `lauf.git_aufbau grund=belegt`. Erfolg ist Exit 0, jeder Fehler 69. Nach dem Erfolg sucht er nach
    Punkt 14 und warnt; der Exit bleibt 0.

    **Frist.** Auch der Klon beim ersten Start (`lauf.git_aufbau grund=klon`), jeder kurze Einschluss und jede Suche aus Punkt 14 enden nach
    vorläufig 120 s (OPEN 69). Am Ende der Frist beendet der Host die ganze Prozessgruppe von git.

    **Testschalter.** Nur in der Testumgebung des Hosts gibt es einen Schalter, der ein hartes Ende
    nachstellt, und Grenzen, die sich nur absenken lassen (Entscheid des Orchestrators, 15.12.2026). Sie gelten nur mit
    `WB_TESTUMGEBUNG=1` in der eigenen Umgebung von „Lauf starten“, und der Einschluss bekommt keine davon:

    | Variable | Wirkung |
    |---|---|
    | `WB_TEST_BUENDEL_MAX` | Grenze je Bündel in Byte, höchstens 1 GiB |
    | `WB_TEST_GIT_FRIST_MS` | jede Frist dieses Abschnitts in Millisekunden, höchstens 120000 |
    | `WB_TEST_HARTES_ENDE` | `1`: „Lauf starten“ beendet sich nach Schritt 1 und vor Schritt 3 mit SIGKILL |

    **Nachholen.** Endet „Lauf starten“ vor Schritt 5, etwa durch SIGKILL des Kern-Dienstes 1000 ms nach SIGHUP, fehlt die Arbeit im Repo
    der Person, liegt aber in `<agent>`. Der Agenteneintrag vermerkt darum, ob zuletzt geholt wurde. Der nächste Start oder der
    Dienst holt das Bündel nach (Entscheid des Orchestrators, 15.12.2026); der Start tut es nach Zeile 18 aus Punkt 6 und vor dem Harness. Er
    schreibt dafür ein neues Bündel; `holen --buendel` nimmt das liegengebliebene. Scheitert das Nachholen beim Start, meldet er es wie nach
    dem Ende, und der Harness startet trotzdem. Der Vermerk (`geholt` im Agenteneintrag) steht vom Moment vor der Übergabe an auf `false`.

13. **Ansichten des Hosts** (neu; kein alter Text). Zeigt der Host Status, Unterschied oder Verlauf eines Agenten, arbeitet git nur mit
    einem Schatten.

    - **Aufbau.** Der Schatten ist eine Quarantäne nach Punkt 12, Schritte 1 bis 4: nackt, `alternates` nur auf `<git>/objects`, Objekte nur
      aus dem geprüften Bündel. `HEAD` zeigt auf den geholten Stand des Zweigs, den `HEAD` des Agenten als Text nennt, ohne neue Commits auf `<basis>`.
      Neue Commits holt der Host in der laufenden Sitzung nur auf Anforderung, mit einem eigenen kurzen Einschluss für das Bündel, und am Ende. Den Index baut der Host selbst mit
      `git read-tree HEAD`; er kopiert nie den Index des Agenten.
    - **Aufruf.** Die feste Umgebung und der Startordner aus Punkt 6, dazu `GIT_DIR=<schatten>`, `GIT_WORK_TREE=<agent>` und
      `GIT_INDEX_FILE=<schatten>/index`. Davor stehen zusätzlich `--no-pager --no-optional-locks -c submodule.recurse=false -c core.pager=cat`
      und je gesetztem Wert zum Zeilenende ein `-c` aus dem gemerkten Stand.
    - **Befehle.** `status --ignore-submodules=all`, `diff HEAD --ignore-submodules=all --no-ext-diff --no-textconv` und `log`. Die
      Schalter `--no-ext-diff` und `--no-textconv` hängt der Helfer an; eine Vorgabe `diff.external=` gibt es nicht. `diff` ohne `HEAD` gibt es nicht, weil der Schatten den Index des Agenten nicht kennt.
    - **Verbot.** Der Host startet git nie mit `<agent>/.git` als Git-Ordner und nie in `<agent>` oder darunter ohne diese drei
      Variablen.
    - **Ende.** Der Schatten wird bei einer neuen Ansicht ersetzt und am Ende der Sitzung gelöscht.

    **Gemessen dazu:**
    - Vorgaben auf der Befehlszeile reichen nicht: `diff --stat` direkt im Repo des Agenten führte dessen `filter.<x>.clean` auf dem Host aus.
    - Über den Schatten laufen `status`, `diff HEAD` und `log` mit rc 0 und ohne Marke, bei fünf gepflanzten Schlüsseln und einem inneren Repo
      mit eigenem Filter.
    - Zeigt ein Schatten auf die Objekte des Agenten, folgt git auch dessen `objects/info/alternates` und liest einen fremden Ordner. Der
      Schatten über die Quarantäne liest ihn nicht.
    - Ohne `--ignore-submodules=all` lief der Filter eines inneren Repos über einen Schatten (macOS).

    **Hergeleitet:** `GIT_CONFIG_NOSYSTEM=1` und `GIT_CONFIG_GLOBAL=/dev/null` verhindern, dass `.gitattributes` des Agenten einen Treiber der
    Person startet, etwa den von git-lfs.

14. **Nach dem Ende: innere Repos und Gitlinks** (neu; kein alter Text). „Lauf starten“ sucht nach dem Holen und bei jedem weiteren Start vor
    dem Harness:

    - im Arbeitsbaum jeden Eintrag `.git` außer `<agent>/.git`, gleich welcher Art, ohne Verweisen zu folgen. Der Vergleich nimmt die Namen wie
      git, nicht Byte für Byte: ohne Groß und Klein, ohne die Zeichen, die HFS+ übergeht (etwa U+200C), und mit den Kurzformen von NTFS. Beim
      Holen fängt `fetch.fsckObjects` solche Namen (gemessen);
    - in den geholten Ständen jeden Eintrag mit Modus 160000, mit `ls-tree -r` auf `refs/agenten/<name>/zweige/*` im Repo der Person;
    - im Index des Agenten jeden Eintrag mit Modus 160000, mit `git ls-files -s` **im Einschluss**.

    Ein Fund nach dem Ende ergibt eine laute Warnung mit Pfad: `lauf.git_inneres_repo: Inneres Repo im Ordner des Agenten` und je Fund eine
    Zeile `lauf.git_pfad: <pfad>`. Steuerzeichen im Pfad werden ersetzt, denn den Namen wählt der Agent (Vorschlag). Die Arbeit wird trotzdem
    geholt. Beim nächsten Start ergibt derselbe Fund 69 `lauf.git_inneres_repo`. Dafür braucht es keinen Merker: Der Start sucht neu. Nichts
    davon löscht „Lauf starten“ selbst.

    Ein Ordner, den „Lauf starten“ nicht lesen kann, und der Ort, an dem die Frist endet, zählen als Fund. Ein geholter Stand, den git nicht
    in der Frist auflistet, zählt mit seinem Ref-Namen. Jede Suche nennt höchstens 20 Funde.

    Grund: `git status` und `git diff` steigen in ein inneres Repo ab und führen dessen Filter aus, wenn der Aufruf das nicht abschaltet
    (gemessen, macOS).

**Fallliste.** Die Fälle laufen unter Linux; die Liste für Windows steht im Vertrag `windows-einschluss`. „Person“ und „Agent“ sind Wegwerf-Repos. „Marke“ ist eine Datei, die ein
gepflanztes Programm anlegt. Jeder Fall mit Marke braucht die genannte Gegenprobe, sonst beweist er nichts.

**Aufbau und Einschluss.**

| Name | Aufbau | Erwartung | Gegenprobe |
|---|---|---|---|
| `g-aufbau-geteilt` | Person mit zwei Zweigen und einem Tag, erster Start | `alternates` nennt nur `<git>/objects`; nur Grundzweig, kein Tag; Anker gleich `<basis>` | Klon ohne `--single-branch --no-tags`: der zweite Zweig erscheint |
| `g-aufbau-kopie` | `werkbank.agentenrefs = ohne-anker`; erster und zweiter Start | beide starten; kein `alternates`, kein Anker, keine Bindung auf `<git>` | geteilter Aufbau: `alternates` besteht |
| `g-aufbau-grundzweig-bewegt` | Grundzweig wechselt zwischen Anker und Klon | 69 `lauf.git_aufbau`, `bewegt`; Anker und Klon wieder weg | ohne Vergleich: Start mit falscher Basis |
| `g-aufbau-teilweise` | Anker besteht, Agenteneintrag fehlt | 69 `lauf.git_aufbau`, `teilweise`; Anker unverändert | ohne die Prüfung: der Start läuft weiter |
| `g-aufbau-name-belegt` | unter `refs/agenten/<name>/zweige/x` steht ein Ref (mit `erlaubt` und mit `ohne-anker`); zweitens nur fremde Namen (`agent-10`, `agent`, `agent-2`); drittens Fortsetzen desselben Agenten | erster Start: 69 `lauf.git_name_belegt`, Refs vorher und nachher gleich, kein Klon, kein Agenteneintrag; nur fremde Namen: der Start läuft; Fortsetzen: der Start läuft | Prüfung abgeschaltet: der erste Start läuft und der Fall wird rot |
| `g-aufbau-name` | `<name>` mit Großbuchstabe, Punkt oder 65 Zeichen | 65 `start.git_form` (Fälle `datei-f2-git-name-*`; alt: 69 `lauf.git_aufbau`, `name`) | gültiger Name startet |
| `g-aufbau-anker` | der Anker lässt sich nicht anlegen | 69 `lauf.git_aufbau`, `anker` | anlegbar: Start |
| `g-aufbau-klon` | der Klon scheitert | 69 `lauf.git_aufbau`, `klon`; Anker wieder weg | Klon gelingt: Start |
| `g-aufbau-identitaet` | Identität der Person im Repo; nur global | `commit` des Agenten trägt sie | ohne Identität: `commit` rc 128 |
| `g-aufbau-ort` | `<agent>` im Arbeitsbaum der Person | 69 `lauf.git_aufbau`, `ort` | daneben startet |
| `g-aufbau-zwei-starts` | zwei Starts zugleich mit demselben Agenten | der zweite endet mit 69 `lauf.git_aufbau`, `belegt`, ohne etwas zu ändern | nacheinander starten beide |
| `g-feld-git` | Feld `git` mit falschem Typ, fehlendem oder fremdem Schlüssel; mit relativem Pfad | Exit 3; Exit 5 mit Detail | richtige Form startet |
| `g-lage` | `<git>` unter `/tmp`, unter einem Geheimnis-Segment oder im Arbeitsordner (alt: auch im Heim) | Exit 5 `verboten` oder `ueberlappt` | Ort daneben startet |
| `g-lage-heim` | `<git>` unter dem Heim | Start; im Heim des Einschlusses kommen nur die Ordner bis `objects` dazu | ganzer `<git>` gebunden: `config` ist sichtbar |
| `g-anker-gc` | Person löscht den Grundzweig, dann `reflog expire` und `gc --prune=now` | `log` und `fsck` des Agenten rc 0 | ohne Anker: `log` rc 128 |
| `g-einschluss-nur-objekte` | Agent liest und schreibt in `<git>` | Objekte lesbar; Schreiben verweigert; `config`, `refs` und `hooks` nicht sichtbar | Bindung schreibbar: die Datei entsteht |
| `g-profil-bindung` | Bindung fehlt, ist doppelt, schreibbar oder an anderer Stelle | Exit 5 `verboten` je Abweichung | richtige Form startet |
| `g-ablauf-drei-schluessel` | alle Befehle aus Punkt 7 mit genau den acht Variablen | je rc 0, keine Sperrdatei, Hook läuft | ohne Identität im Klon: `commit` scheitert |

**Umgebung.**

| Name | Aufbau | Erwartung | Gegenprobe |
|---|---|---|---|
| `g-umgebung-genau` | genau die acht Variablen | Start; `pre-commit` des Tors läuft | ohne `KEY_0`: der Hook läuft nicht |
| `g-umgebung-abweichung` | je ein Lauf: `COUNT=2`, `COUNT=4`, Schlüssel vertauscht, anderer Wert je Schlüssel, fremder Hookordner | je Exit 5 `verboten` | `g-umgebung-genau` |
| `g-umgebung-protokoll` | `GIT_ALLOW_PROTOCOL` mit einem anderen Wert, etwa `https:ssh:file` | Exit 5 `verboten`; mit `https:ssh` lehnt git im Einschluss einen lokalen Pfad ab | mit `https:ssh:file` geht der Push auf den lokalen Pfad durch |
| `g-umgebung-fremd` | dazu `GIT_CONFIG_PARAMETERS`, `GIT_CONFIG_NOSYSTEM`, `GIT_CONFIG_GLOBAL` oder `GIT_CONFIG_SYSTEM` | je Exit 5 `verboten` | `g-umgebung-genau` |
| `g-umgebung-ohne-feld` | Projekt ohne Ausfuhrtor, aber mit `GIT_CONFIG_COUNT` | Exit 5 `verboten` | ohne die Variable startet es wie bisher |
| `g-host-startordner` | „Lauf starten“ startet im Ordner des Agenten, dessen `config` `core.fsmonitor` mit Marke trägt | keine Marke | `git status` dort ohne Vorgaben: Marke |
| `g-eigene-umgebung` | `GIT_DIR`, `GIT_WORK_TREE`, `GIT_COMMON_DIR`, `GIT_INDEX_FILE`, `GIT_OBJECT_DIRECTORY` oder `GIT_CONFIG_COUNT`, je einzeln, in der Umgebung von „Lauf starten“ | 69 `lauf.git_umgebung` | leere Umgebung startet |

**Prüfungen am Repo der Person.**

In jedem Fall gilt dazu: kein Agent läuft, und das Repo der Person ist Byte für Byte unverändert.

| Name | Aufbau | Erwartung | Gegenprobe |
|---|---|---|---|
| `g-person-hookpfad` | `core.hooksPath` fehlt, ist relativ, zeigt woandershin, oder einer von zwei Einträgen ist falsch | 69 `lauf.mensch_hookpfad_fehlt` mit Befehl | richtiger Wert startet, auch doppelt |
| `g-person-include` | `include.path` oder `includeIf.*` in `<git>/config` | 69 `lauf.hookpfad_fehlt` | ohne Include startet es |
| `g-person-config-worktree` | eine `config.worktree` der Person trägt `core.hooksPath`, auch den richtigen | 69 `lauf.mensch_hookpfad_fehlt`, `config_worktree` | dieselbe Datei ohne den Schlüssel startet |
| `g-person-geteilt` | `core.sharedRepository` in `<git>/config` oder einer `config.worktree` | 69 `lauf.git_aufbau`, `geteilt` | ohne den Schlüssel startet es |
| `g-person-alternates` | `alternates` mit einer Zeile, auch auf einen fehlenden Ordner | 69 `lauf.git_aufbau`, `alternates` | leere Datei startet |
| `g-person-zeilenende` | ein Wert, den git nicht kennt, je Schlüssel, im Repo und global | 69 `lauf.git_zeilenende` | jede Schreibweise von git und kein Wert starten |
| `g-hookordner` | Hookordner fehlt, ist ein Verweis oder gehört dem Konto | 69 `lauf.hookpfad_fehlt` | brauchbarer Hookordner startet |
| `g-person-config-art` | `<git>/config` ist ein Verweis oder gehört einem anderen Konto; sie oder `<git>` ist für die Gruppe oder andere schreibbar, je einzeln | 69 `lauf.git_aufbau`, `config_datei` oder `config_rechte` | normale Datei mit Modus 0644 startet |
| `g-person-zustimmung` | `werkbank.agentenrefs` fehlt, ist leer oder `ja` | 69 `lauf.git_zustimmung_fehlt`; kein Ref unter `refs/agenten/` | `erlaubt` und `ohne-anker` starten |
| `g-person-objects` | `<git>/objects` ist ein Verweis oder fehlt | 69 `lauf.git_aufbau`, `objekte` | echter Ordner startet |
| `g-harness-wurzel` | Harness-Wurzel in `<git>/objects` und in `<agent>`, je direkt und über einen Verweis | 69 `lauf.harness_form_ungemessen` mit `lauf.harness_form: git-ort` (alt: 69 `lauf.git_harness_ort` mit Pfad) | Wurzel daneben startet; ohne die Prüfung startet der Harness aus dem Repo des Agenten |
| `g-person-untermodul` | Gitlink oder `.gitmodules` im Grundzweig, je einzeln | 69 `lauf.git_untermodul` | Untermodul nur in einem anderen Zweig: Start |
| `g-person-grundzweig-fehlt` | Grundzweig besteht nicht | 69 `lauf.git_aufbau`, `grundzweig` | bestehender Zweig startet |

**Zweiter Start.**

| Name | Aufbau | Erwartung | Gegenprobe |
|---|---|---|---|
| `g-start2-fsck` | Objekte der Basis fehlen, Anker besteht wieder; geprüft mit einem fehlenden eigenen Objekt des Agenten | 69 `lauf.git_agent_kaputt` | vollständiges Repo startet |
| `g-start2-fsck-innen` | Agent pflanzt Programme in seine `config` | keine Marke auf dem Host | `git status` ohne Vorgaben auf dem Host: Marke |
| `g-start2-anker-weg` | Person löscht oder bewegt den Anker | 69 `lauf.git_anker_fehlt` | unveränderter Anker startet; mit `ohne-anker` startet es ohne Anker |
| `g-start2-git-verweis` | `<agent>/.git` ist ein Verweis oder eine Datei | Exit 5 `quelle-unbrauchbar` | echter Ordner startet |
| `g-start2-nachholen` | SIGKILL an „Lauf starten“ vor dem Holen | nächster Start holt zuerst; Zweige bei der Person da | ohne Nachholen: Zweige fehlen |

**Ende: Bündel, Quarantäne, Holen.**

Die schlechten Bündel laufen vor dem guten, in ein Repo ohne deren Objekte. Sonst liefert auch ein zerstörtes Bündel rc 0 (gemessen).

| Name | Aufbau | Erwartung | Gegenprobe |
|---|---|---|---|
| `g-ende-gut` | zwei neue Zweige des Agenten | beide unter `zweige/*`, Anker gleich, Quarantäne weg, kein Rest in `<git>/objects` | ohne zweiten `fetch`: keine Refs |
| `g-ende-leer` | keine neuen Commits | Hinweiszeile, kein Fehler, keine neuen Refs | ein Commit: neuer Ref |
| `g-ende-abgeschnitten` | Bündel auf die Hälfte gekürzt | `lauf.git_buendel`, `quarantaene`; kein Ref; kein Rest bei der Person | direkt ins Repo der Person: `tmp_pack_*` liegt dort |
| `g-ende-verfaelscht` | 8 Byte in der Mitte überschrieben | wie oben; `bundle verify` allein meldet rc 0 | gutes Bündel kommt an |
| `g-ende-fsck-objekte` | Bündel mit einem Objekt, das `fsck` ablehnt | `lauf.git_buendel`, `quarantaene` | ohne `fsckObjects`: rc 0 |
| `g-ende-verweis` | Verweis statt Datei, auf eine gute Bündel-Datei | `lauf.git_buendel`, `art` | dieselbe Datei ohne Verweis kommt an |
| `g-ende-harter-verweis` | zweiter harter Verweis auf das Bündel | `lauf.git_buendel`, `verweise` | Zahl 1 kommt an |
| `g-ende-keine-datei` | FIFO oder Ordner am Ort des Bündels | `lauf.git_buendel`, `art`; kein Hängen | normale Datei kommt an |
| `g-ende-groesse` | Datei ein Byte über der Grenze | `lauf.git_buendel`, `groesse` | ein Byte unter der Grenze geht weiter |
| `g-ende-pfad` | `holen --buendel` mit einem Pfad außerhalb des Ausgabeordners | `lauf.git_buendel`, `pfad` | Pfad im Ausgabeordner kommt an |
| `g-ende-einschluss` | der kurze Einschluss für das Bündel startet nicht | `lauf.git_buendel`, `einschluss` | mit Einschluss kommt es an |
| `g-ende-frist` | ein `fetch` überschreitet die abgesenkte Frist | `lauf.git_buendel`, `frist`; Quarantäne weg | in der Frist kommt es an |
| `g-ende-holen` | der Agent benennt `a` in `a/b` um, `zweige/a` besteht | `lauf.git_buendel`, `holen` | neuer Name `b` kommt an |
| `g-ende-nur-agentenrefs` | Vergleich des Repos der Person vor und nach dem Holen | nur `refs/agenten/<name>/` und `objects` sind anders, kein `FETCH_HEAD` | ohne `--no-write-fetch-head`: `FETCH_HEAD` entsteht |
| `g-ende-config-kaputt` | Agent zerstört seine `config` nach dem Bündel | Holen rc 0 | direkter `fetch`: rc 128 |
| `g-ende-gepflanzt` | `core.fsmonitor`, `uploadpack.packObjectsHook`, `core.sshCommand`, `core.alternateRefsCommand` und vier Hooks, je eigene Marke | keine Marke auf dem Host | je Programm ein Aufruf, der es auslöst |
| `g-ende-zweig-basis` | Agent legt den Zweig `basis` an | `zweige/basis` da, Anker gleich | Zuordnung ohne `zweige/`: Anker ändert sich |
| `g-ende-quarantaene-ort` | Agent sucht Quarantäne und Agenteneintrag | nicht sichtbar, nicht schreibbar | Quarantäne im Arbeitsordner: der Agent ändert ihre `config` |
| `g-ende-prune` | `fetch.prune=true` bei der Person, ein früher geholter Zweig fehlt im Bündel | der alte Ref bleibt | ohne `--no-prune`: der Ref ist weg |
| `g-ende-arbeit-bleibt` | Holen scheitert | `<agent>` unverändert, `lauf.git_buendel` mit Grund und Pfad | gutes Holen ohne Meldung |

**Ansichten und innere Repos.**

| Name | Aufbau | Erwartung | Gegenprobe |
|---|---|---|---|
| `g-ansicht-treiber` | `filter.x.clean`, `diff.x.textconv`, `diff.external`, `core.fsmonitor`, `core.pager` mit je eigener Marke, passende `.gitattributes`, geänderte Datei | `status`, `diff HEAD`, `log` rc 0, Änderung sichtbar, keine Marke | Vorgaben direkt im Repo des Agenten: Marke von `clean` |
| `g-ansicht-lfs` | `.gitattributes` mit `filter=lfs`, Treiber mit Marke in einer globalen Test-Konfiguration | keine Marke | ohne `GIT_CONFIG_GLOBAL=/dev/null`: Marke |
| `g-ansicht-alternates` | Agent trägt einen fremden Ordner in `alternates` ein | Objekt daraus im Schatten nicht lesbar | im Repo des Agenten lesbar |
| `g-ansicht-index` | Agent verändert seinen Index | Ansicht zeigt den Unterschied zu `HEAD`, nicht den Index des Agenten | Schatten mit kopiertem Index zeigt ihn |
| `g-ansicht-inneres-repo` | inneres Repo mit `filter.y.clean` als Gitlink | keine Marke | ohne `--ignore-submodules=all`: Marke |
| `g-innen-warnung` | Agent legt ein inneres Repo an | nach dem Ende Warnung mit Pfad, Arbeit geholt; nächster Start 69 `lauf.git_inneres_repo` | nach dem Entfernen startet es |
| `g-innen-gitlink` | Gitlink im Index ohne Ordner `.git` | wie oben | ohne Gitlink keine Warnung |
| `g-innen-pfad` | Pfad mit Steuerzeichen | die Warnung enthält kein Steuerzeichen | derselbe Name ohne Steuerzeichen erscheint unverändert |

## Werkzeug-Zelle (Linux; Lösung (c) zu G9-4, Nachtrag 10.12.2026)

**Zweck.** Der Agent darf im Einschluss kein Programm eines Harness ausführen. Ein Harness startet nur als Kind des Starters, mit
der Einrichtung des Gate (Vertrag `gate`, Abschnitt 13a.8; Entscheid des Orchestrators zu OPEN G9-4: Lösung (c)). Ohne die Zelle
startet ein Agent etwa `pi` ohne `-e` oder eine Kopie des Pakets, und dieser zweite Harness hat keinen Hook des Gate (G-47, K5).
Unter Windows gilt die Zelle nicht; dort bleibt bis zu einer eigenen Lösung (a) aus Vertrag `gate`, OPEN G9-4.

**Feld `zelle_verboten` der Beschreibung** (Pflichtfeld, Entscheid E2): eine Liste absoluter, normaler Pfade im Einschluss. Die
Textform des Starters nennt es als letztes Pflichtfeld (`"zelle_verboten": [str]`); die optionalen Felder `marke_vorlader` und
`git` stehen danach. alt: „als letztes Feld“. Eine Beschreibung ohne das Feld oder mit einem Wert
anderer Art lehnt der Starter mit Exit 3 ab. Die Fälle `aufruf-starter-pi` und `aufruf-starter-copilot` nennen das Feld; sonst
sind sie unverändert. Gegenprobe: `bau-faelle.py` ohne die Zeile des Felds erzeugt die bisherigen Dateien Byte für Byte.

- **Inhalt.** „Lauf starten“ füllt das Feld mit der Paketwurzel jedes Harness der Konfiguration, nicht nur des startenden
  (`harness::zelle_verboten`, `rust/crates/lauf/src/harness.rs`). Die Wurzel ist im npm-Baum das äußerste
  `node_modules/<paket>` über dem aufgelösten Programm (bei `@scope` zwei Teile), sonst das Programm selbst. Eine Wurzel außerhalb
  von `/usr`, der Programmordner und des Arbeitsordners entfällt. Mit dem Feld `git` bindet der Einschluss auch Orte von git;
  dort darf keine Wurzel liegen (nächster Punkt). Von jeder anderen entfallenen Wurzel bindet er nichts. alt: „… entfällt, weil der
  Einschluss davon nichts bindet.“
- **Harness in einem Ort von git** (Schritt 6g, nur mit dem Feld `git`; `harness::harness_ausser_git`). Der Start endet mit 69
  `lauf.harness_form_ungemessen` und der Zeile `lauf.harness_form: git-ort`, bevor ein Agent läuft, wenn für einen Harness der
  Konfiguration eines davon gilt:
  - Seine Paketwurzel liegt in, auf oder über einem Ort, den der Einschluss für git bindet. Der Agent sähe das Paket, und kein
    verbotener Ort deckte es. Ein Programm ohne Wurzel zählt mit seinem eigenen Pfad.
  - Der Weg zum Programm führt durch einen solchen Ort. Geprüft wird der Pfad, wie er in der Konfiguration steht, Teil für Teil, dann
    jeder Verweis einzeln mit jedem Teil seines Ziels, auch ein Ordner, der ein Verweis ist. Grund: Einen Verweis in einem Ort, den der
    Agent schreibt, kann er für den nächsten Start umlenken. Das gilt auch, wenn das Programm oder das Ziel fehlt.

  Die Orte sind der Arbeitsordner und die Quelle jeder Bindung des Git-Ordners. `einschluss::git_orte` liest sie aus denselben
  Wörtern, die das Profil trägt; es gibt keine zweite Liste. Verglichen wird jeder Ort, wie er dasteht und mit aufgelösten
  Verweisen. Lässt sich ein Programm, ein Verweis oder ein Ort aus einem anderen Grund als einem fehlenden Pfad nicht lesen, oder
  stehen mehr als 40 Verweise auf dem Weg, ist das Wort `unlesbar`. Fälle: `aufruf-git-harness-im-git-ordner` und
  `aufruf-git-harness-verweis-im-arbeitsordner`, Gegenproben `aufruf-git-harness-neben-git-ordner` und
  `aufruf-git-harness-verweis-daneben`; `ein_harness_in_einem_ort_von_git_endet_den_start`,
  `ein_verweis_in_einem_ort_von_git_endet_den_start`, `der_weg_zu_einem_programm_nennt_jeden_schritt` und
  `ein_unlesbarer_ort_von_git_endet_den_start` (`lauf/src/harness/zelle_tests.rs`);
  `the_places_of_git_are_the_working_folder_and_every_bind_of_the_run` (`einschluss/src/git/tests.rs`).
- **Prüfung beim Bau des Profils** (Exit 5, `beschreibung-ungueltig`): Jeder Ort steht echt unter `/usr`, in oder an einem
  Programmordner oder in oder am Ort des Pakets von copilot. Kein Ort ist oder enthält `/usr/bin`, `/usr/sbin`, `/usr/lib`,
  `/usr/lib32`, `/usr/lib64`, `/usr/libexec`, `/usr/share`, `/usr/local/bin` oder das Programm der Zelle. Kein Ort steht doppelt.
  Mit dem Paket von copilot sind es höchstens 64 Orte. Ein Ort im Arbeitsordner wird so abgewiesen (fail closed).
- **Paket von copilot.** Mit dem Feld `paket` ist dessen Ort im Einschluss immer verboten, auch ohne eigenen Eintrag.
- **Leeres Feld.** Ohne verbotene Orte hat das Profil kein Wort der Zelle. Es ist Byte für Byte das bisherige Profil, und der
  Anker ruft `/usr/bin/sh`.

**Teil des Profils.** Mit verbotenen Orten steht nach den nur lesenden Bindungen und vor `--remount-ro /dev` genau einmal:

| Wörter | Wozu |
|---|---|
| `--ro-bind /usr/bin/bash /run/wb-zelle/usr/bin/bash`, `--ro-bind /usr/bin/sh /run/wb-zelle/usr/bin/sh` | die echten Shells unter dem privaten `/run`, bevor die Zelle sie verdeckt |
| `--ro-bind <git> /run/wb-zelle<git>` je echter Datei von `git` | das echte `git`, ebenso |
| `--ro-bind /usr/lib/werkbank/werkbank-zelle <datei>` je echter Datei der Shells und von `git` | jede Shell und jedes `git`, das ein Harness startet, ist die Zelle |
| `--perms 0644 --ro-bind-data <fd> /run/wb-zelle/verboten` | die Liste der verbotenen Orte auf Deskriptor 9 (`profil_zelle::ZELLE_FD = MARKE_FD + 1`, direkt über dem Kanal der Marke, Deskriptor 8; der Prüfbau von „Lauf starten“ hält ihn wie die Datendateien frei); alt: „auf dem Deskriptor nach den Datendateien (`6 + n`)“, der mit den zwei Datendateien von copilot auf den Kanal der Marke fiel |

Die echten Dateien der Shells liest der Starter vom Host (`System::zelle_shells`: das Ziel von `/usr/bin/bash` und `/usr/bin/sh`
nach `canonicalize`, je einmal). Erlaubt sind nur `/usr/bin/bash` und `/usr/bin/dash`. Ein anderes Ziel oder keines beendet den
Start mit Exit 5, `quelle-unbrauchbar`. Dasselbe gilt, wenn `canonicalize` für eine Shell oder ein `git` dieser Ordner aus einem
anderen Grund als einem fehlenden Pfad scheitert oder das Ziel kein Text ist (`profil_zelle::host_ziel`, fail closed; Befund
des Orchestrators, 15.12.2026). alt: „Dann galt der Pfad selbst, und ein solches `git` fehlte in der Liste.“ Grund: `bwrap` bindet nicht über einen Verweis, und `sh` ist auf Ubuntu ein Verweis auf
`dash`, auf Arch auf `bash` (gemessen 10.12.2026 auf peer: `bwrap: Can't mount on symlink destination /usr/bin/sh`). Die
Prüfung des Texts (`zelle_text_pruefen`) verlangt den Teil genau einmal, nach `--tmpfs /run` und vor `--remount-ro /dev`, dem
Anfang des nur lesenden Endes (opencode macht davor einen Ordner im Heim nur lesend).
Kein anderes Wort nennt `/run/wb-zelle`, das Programm der Zelle, eine ihrer Shells oder ein `git` der Zelle. Ohne Zelle nennt
kein Wort sie.

**git in der Zelle** (Entscheid des Orchestrators, 10.12.2026). git startet die Programme seiner Konfiguration selbst
(`filter.<name>.clean`, `diff.external`, `core.pager`, `core.fsmonitor`, Hooks). Einen Befehl ohne Zeichen der Shell startet es
direkt, ohne `sh -c` (Vertrag `gate`, 13a.8). Darum liegt die Zelle auch über `git`. Jedes Programm, das git startet, erbt die
Domäne, auch wenn der Harness selbst git aufruft (copilot `git status`, opencode Abfragen des Projekts).

- Der Starter liest dazu `git` in `/usr/local/bin`, `/usr/bin`, `/usr/local/sbin` und `/usr/sbin` vom Host
  (`zelle::ZELLE_GIT_ORDNER`), wo es besteht und sein Ziel nach `canonicalize` unter `/usr` liegt. Die echten Dateien stehen mit
  denen der Shells in `System::zelle_shells`. Dazu kommt jedes `git`, das die Prüfung von `PATH` findet (nächster Punkt). Erlaubt
  ist jeder normale absolute Pfad mit dem letzten Teil `git` (`zelle::ist_git`); ein Host ohne `git` hat keine Bindung dafür.
  Gemessen auf peer (Arch), 10.12.2026: `/usr/bin/git` ist eine echte Datei, `/usr/lib/git-core/git` ein Verweis darauf. Ubuntu
  ist hergeleitet, nicht gemessen. alt: „Erlaubt sind nur `git` in diesen Ordnern und `/usr/lib/git-core/git`
  (`zelle::ZELLE_GIT_ZIELE`). Ein anderes Ziel beendet den Start mit Exit 5, `quelle-unbrauchbar`.“
- **`PATH` nach Schreibbarkeit** (Einspruch des Orchestrators, 10.12.2026: nicht der Ort, sondern die Schreibbarkeit zählt).
  Mit verbotenen Orten prüft der Starter jeden Ordner von `PATH` in der Sicht des Einschlusses (`profil_zelle::pfad`): Er liest
  die Einbindungen, Verweise und Ordner aus den Wörtern des Profils, mit dem schreibbaren Wurzel-tmpfs bis `--remount-ro /`, und
  vom Host nur, was in einem gebundenen Ordner liegt (`lstat`, `readlink`). Jeder Ordner muss im Einschluss nur lesbar sein. Jeder
  Teil seines Pfads und jedes Teils eines Verweisziels auf dem Weg ist ein Einhängepunkt oder liegt in einer nur lesenden
  Einbindung. Dasselbe gilt für jeden Verweis in dem Ordner und für sein `git` samt Ziel; mehr als 40 Verweise auf einem Weg
  enden ebenso. Sonst endet der Start mit Exit 5 und dem Teilcode `path-schreibbar` (Fehler `PathSchreibbar` mit dem Ordner
  oder Eintrag für das Protokoll des Dienstes). Ein leerer Eintrag oder ein relativer Pfad endet ebenso. Ein Ordner, der im
  Einschluss fehlt, bleibt erlaubt, weil sein nur lesender Elternordner ihn nicht entstehen lässt.
  Was der Starter auf dem Host nicht lesen kann, endet ebenso mit `path-schreibbar` (fail closed; Befund des Orchestrators,
  15.12.2026): ein Ordner, dessen Verweise er nicht auflisten kann (`read_dir` oder ein Eintrag scheitert, etwa bei Modus `0100`;
  ein fehlender Ordner hat keine Verweise), ein Teil, dessen `lstat` oder `readlink` aus einem anderen Grund als einem fehlenden
  Pfad oder einer Datei darüber scheitert, und die Quelle einer Einbindung, deren `stat` so scheitert. alt: „Ein Ordner, der sich
  nicht auflisten ließ, galt als leer; ein Name, der besteht, aber nicht lesbar ist, galt als Datei.“ Ein Verweis `sh` in einem
  durchsuchbaren, aber nicht lesbaren Ordner blieb so ungeprüft, und die Shell fand ihn über `PATH`. Fälle:
  `profil_zelle/pfad/tests.rs` (`ein_ordner_im_path_den_der_starter_nicht_lesen_kann_endet_den_start`,
  `der_echte_wirt_meldet_was_er_nicht_lesen_kann`, `was_der_wirt_nicht_lesen_kann_endet_die_pruefung`).
  Grund für die Teile: Ein Einhängepunkt lässt sich nicht umbenennen, sein Elternordner im schreibbaren Ort aber schon. Gemessen
  auf peer mit `bwrap` 0.12.0, 10.12.2026: `mv <heim>/.local` gelingt, obwohl `<heim>/.local/bin` nur lesend eingebunden ist. Der
  Agent legt dann einen eigenen Ordner mit eigenem `git` an dieselbe Stelle.
  Seit der Kette über den Werkzeugordnern unter dem Heim (Option b, Abschnitt „Programmordner“) ist jeder Ordner über einem
  Programmordner unter dem Heim ein Einhängepunkt. Ein solcher Werkzeugordner besteht die Prüfung darum, und das Umbenennen
  scheitert (Fall `das_umbenennen_des_elternordners_scheitert_an_der_kette`).
  Jedes `git`, das die Prüfung findet, kommt in `System::zelle_shells`, wenn seine Quelle auf dem Host derselbe Pfad ist (wie
  bei `/usr` und den Programmordnern). Sonst endet der Start mit Exit 5, `quelle-unbrauchbar`. Die Zelle liegt so über dem
  `git` an der Stelle, an der der Harness es findet. Vor dem Start prüft der Starter dieselbe Sicht am fertigen Profil noch einmal
  (`Profil::vorpruefen`), und jedes gefundene `git` muss von der Zelle gedeckt sein.
  Dauer: `/usr/bin` hat auf peer 3736 Einträge, davon 316 Verweise, alle mit Ziel unter `/usr`. Das Auflisten dauert 0,6 bis
  1,1 ms, das Auflösen aller Verweise etwa 2 ms, beim ersten, kalten Lauf 21,5 ms (gemessen 10.12.2026 mit einem eigenen Skript,
  nicht mit dem Starter). Die Prüfung im Starter liest nur Verweise und ihre Ziele, also etwa diese Zahl je großem Ordner
  (hergeleitet).
  alt: „Mit verbotenen Orten nennt `PATH` der Umgebung nur `/usr/local/bin`, `/usr/local/sbin`, `/usr/bin`, `/usr/sbin`, `/bin`,
  `/sbin` oder einen Programmordner (`zelle::ZELLE_PATH`), jeden genau so geschrieben. Sonst endet der Start mit Exit 5,
  `beschreibung-ungueltig` (`path`).“

**Anker.** Mit der Zelle ruft der Anker `/run/wb-zelle/usr/bin/sh` statt `/usr/bin/sh`. Der Harness startet so außerhalb der
Zelle und lädt sein Paket wie bisher. Der erste Start durch den Starter bleibt damit unverändert.

**Liste.** Je Ort eine Zeile `<dev> <ino> <pfad>\n`: Gerät und Inode der Quelle auf dem Host (`lstat`), dezimal ohne führende
Null, und der Ort im Einschluss. Ein Ort, dessen Quelle fehlt, hat keine Zeile. Scheitert `lstat` aus einem anderen Grund, endet
der Start mit Exit 5, `quelle-unbrauchbar` (fail closed, Befund des Orchestrators, 15.12.2026; alt: „auch dann keine Zeile“, und
nichts verbot den Ort). Höchstens 64 Zeilen und 16384 Bytes.

**Programm `werkbank-zelle`** (`/usr/lib/werkbank/werkbank-zelle`, statisch gebunden, Positivliste des Pakets). Es liegt über den
Shells und tut bei jedem Start einer Shell dasselbe:

1. Es liest `/proc/self/exe`. `/usr/bin/bash` ergibt `/run/wb-zelle/usr/bin/bash`, `/usr/bin/dash` und `/usr/bin/sh` ergeben
   `/run/wb-zelle/usr/bin/sh`, ein `git` (`zelle::ist_git`) ergibt `/run/wb-zelle<git>` (alt: „ein `git` aus
   `zelle::ZELLE_GIT_ZIELE`“). Jeder andere Ort endet mit „not laid over a known shell“.
2. Es liest die Liste. Fehlt sie oder ist sie falsch geformt, endet es. Eine leere Liste lässt alles; die Zelle startet die echte
   Shell ohne Regel.
3. Es prüft jeden Ort und jeden Ordner der Kette darüber: kein Verweis, Gerät und Inode wie in der Liste.
4. Es erkennt eine schon geltende Zelle an einer für alle lesbaren Datei unter dem ersten Ort, deren Öffnen `EACCES` gibt. Dann
   legt es keine weitere Schicht (Landlock erlaubt 16).
5. Der ausgelieferte Bau kennt keine Ausnahme: Ist die Liste nicht leer und gilt noch keine Domäne, legt die Zelle sie immer
   (`zelle::anwenden`). Nur der Prüfbau (Merkmal `pruefbau` des Crates `einschluss`, `zelle::anwenden_mit`) hat eine Ausnahme
   für die Ersatz-Harnesses der Testwelt, die Shell-Skripte sind, nie für `git`. Dort legt die Zelle keine Domäne, wenn alles gilt: Das erste
   Argument ergibt nach `canonicalize` genau einen Ort der Liste, dieser Ort ist eine Datei, die Prüfdatei öffnet sich, und
   keine Variable ist gesetzt, die die Shell beim Start liest (`BASH_ENV`, `ENV`, `SHELLOPTS`, `BASHOPTS`, `PS4`, `BASH_FUNC_*`
   oder ein Name, der nicht UTF-8 ist). Der Grund für die Beschränkung auf den Prüfbau: Ein Programm, das der Harness ohne
   Shell startet (MCP- oder LSP-Server aus einer Projektdatei des Agenten), liefe mit der Ausnahme außerhalb jeder Domäne
   (Review, 10.12.2026). Der Lieferbau lehnt das Merkmal `pruefbau` ab (`spec/paket/referenz.py`, `MERKMALE_VERBOTEN`; Stufe 16).
   Gemessen (S1, `spur`): Die echten Harnesses starten ihre Shells nur mit `-c`, `-l` oder `--norc` als erstem Argument
   (opencode `/usr/bin/bash -c`, pi `/bin/bash -c`, copilot `/bin/bash --norc --noprofile -c` und `/bin/bash -l -c`). Die
   Ausnahme fehlt ihnen also nicht.
6. Sonst legt es mit Landlock (ABI 2 oder neuer, `HardRequirement`) eine Domäne an. Behandelt sind Lesen, Auflisten, Ausführen und
   Verschieben (`REFER`). Die Geschwister der Kette bekommen alle Rechte, die Ordner der Kette nur das Auflisten. Die verbotenen
   Orte bekommen nichts.
   **Signale und abstrakte Sockets** (Nachtrag 18.12.2026, schließt den Teil von N6 unter Z-S1). Auf einem Kern mit Landlock
   ABI 6 oder neuer setzt die Domäne zusätzlich `LANDLOCK_SCOPE_SIGNAL` und `LANDLOCK_SCOPE_ABSTRACT_UNIX_SOCKET`. Ein Prozess
   der Zelle kann dann keinem Prozess außerhalb der Domäne ein Signal senden (`kill`, auch `kill -0`) und sich mit keinem
   abstrakten Unix-Socket verbinden, den ein Prozess außerhalb geöffnet hat. Außerhalb liegen der Harness und jedes Programm,
   das er ohne Shell startet. Innerhalb der Domäne bleiben Signale und abstrakte Sockets wie bisher. Die Rechte am Dateisystem
   bleiben `HardRequirement`. Die beiden Scopes gelten nach `BestEffort`: Unter ABI 6 entfallen sie, und die Domäne ist wie
   bisher. Gilt die Domäne nur teilweise, nimmt die Zelle das nur an, wenn der Kern eine ABI unter 6 meldet; sonst endet sie
   mit `landlock-fehlt`. Nicht gesperrt sind das Verbinden mit einem Unix-Socket mit Pfad (die behandelten Rechte regeln es nicht, hergeleitet) und TCP auf der Loopback.
   Fall: `die_zelle_sperrt_signale_und_abstrakte_sockets_zum_harness` in `tests/zelle.rs`, mit Gegenprobe ohne Zelle. Unter ABI
   6 meldet der Fall die ABI und schlägt fehl; er wird dort nie stillschweigend grün. Ubuntu 26.04 und Arch haben Kerne mit ABI 6
   oder neuer (hergeleitet aus der Fassung des Kerns: ABI 6 kam mit Linux 6.12).
7. Es prüft die Orte nach dem Einschränken noch einmal (Schritt 3). Danach ersetzt es sich durch die echte Shell, mit demselben
   ersten Argument und denselben Argumenten. Aus der Umgebung entfernt es vor dem `exec` jede Variable, die die Shell beim Start
   liest: `BASH_ENV`, `ENV`, `SHELLOPTS`, `BASHOPTS`, `PS4`, jedes `BASH_FUNC_*` und jeden Namen, der nicht UTF-8 ist
   (`zelle::ohne_start_variablen`), in beiden Bauten und auch vor `git` (Entscheid des Orchestrators, 10.12.2026, Tiefenschutz).
   Ein `env -u` im Befehl käme zu spät, weil die Shell sie vorher liest. Kein Harness setzt eine davon (Code der Pakete auf peer
   durchsucht, 10.12.2026; die Spuren von S1 zeichnen nur Argumente auf). alt: „mit demselben ersten Argument, denselben
   Argumenten und derselben Umgebung.“

Jeder Fehler endet mit Exit 126 und einer Zeile `werkbank-zelle: <grund>` auf stderr. Eine Shell startet dann nicht (fail closed).
Die Domäne erben alle Kinder der Shell, auch die echte Shell unter `/run/wb-zelle`, `env`, der Lader und jeder Interpreter.

**Prüfung des Starters** (Entscheid E5): Mit verbotenen Orten prüft der Starter vor dem Start, ob der Kern eine Domäne der Zelle
anlegen kann. Fehlt Landlock, endet er mit Exit 6 und den Zeilen `lauf.einschluss_fehlt: Einschluss nicht verfuegbar` und
`lauf.einschluss_teil: 6 landlock-fehlt` (Fehler `LandlockFehlt`). Ohne verbotene Orte fragt er nicht.

**Prüfbau-Schlüssel `zelle`** (nur Prüfbau, wie `bwrap`; Entscheid des Orchestrators, 10.12.2026): ein Pfad, das Programm der
Zelle im Prüfbau (`Profil::mit_zelle`). Der ausgelieferte Bau lehnt den Schlüssel als unbekannt ab. Ohne den Schlüssel gilt der
feste Pfad; fehlt dort das Programm, scheitert `bwrap` (fail closed). Die Testwelt von `lauf` nennt den Schlüssel und legt das
Programm neben den echten Weiterreicher.

**Restgrenzen (hergeleitet, außer wo gemessen).**

- Die Namen im Paket bleiben sichtbar; nur Lesen und Ausführen sind gesperrt.
- Ein Deskriptor, den der Harness außerhalb der Zelle auf eine Datei eines verbotenen Orts öffnet und ohne `close-on-exec`
  an die Shell vererbt, bleibt in der Zelle lesbar (`cat <&7`). Landlock prüft den Pfad beim Öffnen, nicht beim Lesen. Ein
  neues Öffnen über den Pfad oder über `/proc/self/fd/<n>` bleibt abgelehnt. Der Agent erzeugt einen solchen Deskriptor nicht
  selbst; schließen muss ihn der Harness. Einen Hebel bietet erst eine zweite Schicht um den Harness-Prozess (Vertrag `gate`,
  13a.8). Fall: `grenze_ein_vererbter_deskriptor_bleibt_lesbar` (gemessen auf Ubuntu 26.04.1, Nachtrag 18.12.2026).
- Eine neue Datei direkt in einem Ordner der Kette ist für die laufende Zelle nicht lesbar. Sie wird erst in der nächsten Shell
  lesbar, wenn sie dort ein Geschwister ist.
- Verschieben zwischen einem Ordner der Kette und einem anderen Ordner endet mit `EXDEV`; `mv` kopiert dann.
- Ein `bash` oder `sh` im `PATH`, über dem die Zelle nicht liegt (etwa `/usr/local/bin/bash` oder eines in einem
  Programmordner), beendet mit verbotenen Orten den Start mit Exit 5, `quelle-unbrauchbar` (`profil_zelle::pfad::shells`,
  Gegenlesen des Zweigs, 10.12.2026). Ein Harness, der seine Shell über den Namen sucht (`env bash`), fände sonst eine Shell
  außerhalb der Zelle. Die gemessenen Harnesses rufen `/usr/bin/bash` oder `/bin/bash` mit vollem Pfad (S1). `dash` gehört nicht
  dazu: Die Zelle liegt über `dash` nur als Ziel von `sh`, und kein Harness ruft es beim Namen.
- Ohne usr-Merge wäre `/bin` ein echter Ordner mit einem `/bin/bash` neben `/usr/bin/bash`. pi und copilot rufen `/bin/bash` mit
  vollem Pfad (S1) und bekämen die echte Shell außerhalb der Zelle. Darum endet der Start mit verbotenen Orten mit Exit 5,
  `quelle-unbrauchbar`, wenn `/bin` kein Verweis auf `usr/bin` ist oder `/sbin` keiner auf `usr/sbin` oder `usr/bin`; fehlt
  einer, ist das zulässig (`profil_zelle::usr_verbunden`, Fall `ohne_usr_merge_endet_die_zelle_den_start`, Review 14.12.2026,
  N1). Ubuntu 26.04 und Arch haben den usr-Merge.
- Der Teil der Zelle steht unmittelbar vor `--remount-ro /dev`. Eine Einbindung dazwischen (`--ro-bind X /usr`,
  `--tmpfs /usr/bin`) nennt keinen Ort der Zelle und verdeckte sie trotzdem über den Shells; die Prüfung des Texts lehnt jedes
  Wort dazwischen ab (Fall `eine_einbindung_nach_dem_teil_endet_die_pruefung`, Review 14.12.2026, N4). alt: „vor dem Ende“.
- Mit der Zelle liegt die Quelle des Pakets von copilot weder unter `/usr` noch unter einer Quelle von `System::ro_binds`, sonst
  zeigte der Einschluss das Paket an einem zweiten Pfad, den die Zelle nicht sperrt (`profil::paket_lage_pruefen`, Fall
  `mit_der_zelle_liegt_das_paket_ausserhalb_der_systemordner`, Review 14.12.2026, N2). Harte Verweise auf Dateien eines Pakets an
  einem sichtbaren Ort hebeln die Zelle ebenso aus; Landlock prüft den Weg, nicht die Inode. Der Starter prüft das nicht.
- Startet ein Harness eine andere Shell direkt (etwa `zsh` oder `fish`) oder ein natives Programm ohne Shell, liegt dieser Prozess
  nicht in der Zelle (OPEN Z-B6).
- Ein Werkzeug des Harness, das Dateien als Text liest, liest auch das Paket (OPEN Z-B5). Für copilot schließt das die Sperre
  des Lesewerkzeugs; pi, opencode und claude starten mit dem Block `harness` nicht (Absatz „Sperre des Lesewerkzeugs“).
- Ein `PATH`, den der Harness erst zur Laufzeit setzt, sieht der Starter nicht. pi stellt `<agent-dir>/bin` vor den `PATH` seiner
  Werkzeug-Shell. Ein `git` dort, auch ein eigenes des Agenten, läuft trotzdem in der Domäne, weil die Werkzeug-Shell die Zelle ist
  und jedes Kind sie erbt (Fall `pi_ein_git_im_agentenordner_vorn_im_path_der_werkzeug_shell_laeuft_in_der_zelle`). Startet der
  Harness selbst ohne Shell ein Programm aus diesem Ordner, liegt es außerhalb der Zelle (OPEN Z-B6).
- Ein Programm aus `git-core`, das der Harness direkt startet (auf Arch etwa `/usr/lib/git-core/git-status`, eine eigene Datei), liegt außerhalb
  der Zelle. Kein gemessener Harness tut das.
- Ein Filter aus der Git-Konfiguration läuft ohne Entscheidung des Gate, aber in der Zelle (Vertrag `gate`, 13a.8).
- Einen Wert mit `!` in `<agent-dir>/auth.json` oder `<agent-dir>/models.json` führt pi mit `execSync` ohne Option `shell` aus,
  also mit `/bin/sh -c`. Der Befehl läuft in der Zelle, aber ohne Entscheidung des Gate (Fall
  `pi_ein_befehl_ueber_bin_sh_laeuft_in_der_zelle`). Das ist eine Restgrenze nur unter einer Bedingung: Keine Quelle solcher
  Befehle ist aus der Zelle änderbar, die Befehle stammen also aus der Konfiguration des Betreibers (Entscheid des Orchestrators,
  14.12.2026). Gelesen am 14.12.2026 auf peer aus den Archiven von npm (Review 14.12.2026, M2), je Fassung mit der sha256 des
  Archivs:
  - `@earendil-works/pi-coding-agent` 1.6.1 (`e3b0eb54b6e1e95b60ec7c4204959bd69adc51fb1f0da3a59430bbc9a593734f`) und 1.7.0
    (`cb031ff39b75d042797d748033987dd9c0e567373397172c0b4ed661d0bf4824`): `!`-Werte aus `auth.json`
    (`core/auth-storage.js:224,384`) und `models.json` (`core/provider-composer.js:295-474` in 1.6.1, `:296-475` in 1.7.0),
    beide aus dem Agentenordner (`core/agent-session-services.js:58-59`). Den Ordner nimmt pi aus `PI_CODING_AGENT_DIR`
    (`config.js:495`), das das Profil nicht durchlässt. Eine dritte Quelle ist die eingebaute MCP-Erweiterung, die lauf mit
    `-e builtin:mcp` lädt: Sie führt `!`-Werte in `headers`, `env` und `oauth.clientSecret` aus (`extensions/mcp/runtime.js:58,64,159`),
    aus `<agent-dir>/mcp.json` (nur lesend, `DATEI_ZIELE`) und in einem vertrauten Projekt aus `<arbeit>/.pi/mcp.json`
    (`extensions/mcp/config.js:105-106`), die aus der Zelle schreibbar ist. `--no-approve` macht das Projekt vor jeder
    gespeicherten Angabe unvertraut (`core/project-trust.js:19-20`, `trustOverride` aus `main.js:672` bzw. `:685`), auch vor
    `<agent-dir>/trust.json` (`core/trust-manager.js:180`), die im Zustandsordner liegt und aus der Zelle schreibbar ist.
  - `@mariozechner/pi-coding-agent` 0.73.1 (`7bf5d492670c04fd7c599dee7e6eaabff964084affd216766107e6741df7a2e1`, die letzte
    Fassung dieses Pakets): `!`-Werte nur aus `auth.json` (`core/auth-storage.js:387`) und `models.json`
    (`core/model-registry.js:522-590`); eine MCP-Erweiterung gibt es dort nicht.

  Darum gilt (Entscheid des Orchestrators, 14.12.2026, fail closed): „Lauf starten“ startet pi nur, wenn seine Argumente
  direkt hinter dem Programm mit `--no-extensions` beginnen, danach nur Paare `-e <Datei>` folgen und dann `--no-approve`,
  und kein Wort `--approve` oder `-a` ist (`harness::pi_argv_ungeprueft`, sonst 69 mit `lauf.harness_form: pi-argumente`).
  Es zählt die Stellung, nicht die Zahl der Vorkommen: pi nimmt das Wort nach `-e`, `--model` oder `--provider` als Wert und
  jedes Wort nach `--` als Nachricht (Review 14.12.2026, N7). pi startet zudem nur in einer gelesenen Fassung
  (`harness::ZELLE_FASSUNGEN`): Die Wurzel liegt in einem npm-Baum, und ihre `package.json` nennt in `name` dasselbe Paket
  und in `version` eine gelesene Fassung. Sonst endet der Start mit 69 und `lauf.harness_form: fassung`, auch für ein pi
  außerhalb eines npm-Baums, etwa aus einem Checkout oder als eigenes Programm (Review 14.12.2026, M3; fail closed). Die Testwelten führen pi darum in der npm-Form (`Welt::pi_paket_schreiben`). Fälle: `pi_startet_nur_unvertraut_und_ohne_fremde_erweiterungen`,
  `nur_gelesene_fassungen_von_pi_starten`, `die_fassung_steht_in_package_json`. `trust.json` kommt nicht nach `DATEI_ZIELE`:
  pi schreibt sie auch mit `--no-approve`, wenn der Betreiber in der Sitzung die Auswahl des Vertrauens bestätigt
  (`modes/interactive/interactive-mode.js:4621` in 1.6.1, `:4638` in 1.7.0); eine nur lesende Datei ließe dieses Schreiben
  scheitern. Die Sperre ist `--no-approve`. Messung dazu: Absatz „Messung MCP des Arbeitsordners“ unter diesem Punkt. alt: „pi liest
  `!`-Werte nur aus diesen zwei Dateien, und den Ordner nimmt pi aus der Umgebung des Prozesses, nicht aus einer Datei
  (gelesen in pi 1.1.0: `core/auth-storage.js:19,216`, `core/agent-session-services.js:59`, `core/provider-composer.js:291`,
  `config.js:491`). Eine Konfiguration im Arbeitsordner (`.pi`) ist keine Quelle: `--no-approve` lässt sie aus, und pi liest
  dort keine `!`-Werte.“ Der Fall
  `pi_kein_ausrufezeichen_befehl_ist_aus_der_zelle_aenderbar` prüft je Datei aus der Zelle: schreiben, eine neue Datei darüber
  umbenennen, löschen, einen Verweis an ihre Stelle legen, und `.pi/agent`, `.pi` oder das Heim umbenennen oder durch einen
  Verweis ersetzen. Jeder Weg scheitert, und jede Datei behält den Text des Betreibers. Gegenproben: Jeder der fünf Wege gelingt
  im selben Lauf an einer Kopie im Arbeitsordner, und Schreiben und Umbenennen gelingen außerhalb des Einschlusses an den
  Quelldateien. Die Orte des Falls stammen aus `DATEI_ZIELE` (Review 14.12.2026, N5). Die Werkzeuge `write` und `edit` von pi
  laufen außerhalb der Zelle, aber im Einschluss, und treffen dieselben nur lesenden Einbindungen (hergeleitet). alt:
  „Gegenproben: Schreiben und Umbenennen gelingen im selben Lauf an einer Kopie im Arbeitsordner und außerhalb des Einschlusses
  an den Quelldateien.“ Ist eine Quelle aus
  der Zelle änderbar, gilt diese Restgrenze nicht; dann muss das Gate über solche Befehle entscheiden.

  **Messung MCP des Arbeitsordners.** Gemessen am 15.12.2026 auf peer (Review 14.12.2026, M2 1b), je Fassung von
  `@earendil-works/pi-coding-agent` aus dem Archiv von npm: 1.6.1 (`e3b0eb54b6e1e95b60ec7c4204959bd69adc51fb1f0da3a59430bbc9a593734f`)
  und 1.7.0 (`cb031ff39b75d042797d748033987dd9c0e567373397172c0b4ed661d0bf4824`), installiert mit
  `npm install --prefix <ordner> --ignore-scripts --userconfig /dev/null` unter Node 26.7.0. pi lief in `bwrap` mit dem
  Profil von `einschluss` (`Profil::bauen`), ohne Netz, ohne Zugangsdaten und ohne echtes Modell. `<agent-dir>/models.json`
  nannte den Anbieter `wb-lokal` an `127.0.0.1:11434`, an dem im Netzraum des Profils niemand hört. `<arbeit>/.pi/mcp.json`
  nannte einen Server mit `"env":{"A":"!touch <arbeit>/marke"}`. Der Befehl war je Lauf
  `node dist/cli.js <optionen> --provider wb-lokal --model m -p hallo`. Jeder Lauf endete mit rc 1
  (`Connection error.: connect ECONNREFUSED 127.0.0.1:11434`), also nach dem Start der Sitzung:

  | Lauf | Optionen | 1.6.1 | 1.7.0 |
  |---|---|---|---|
  | Hülle | `--no-extensions -e <wb-gate.js> -e builtin:mcp --no-approve` | rc 1, `ls`: keine Marke | rc 1, `ls`: keine Marke |
  | Hülle, `trust.json` mit dem Arbeitsordner als vertraut im Zustandsordner des Hosts (`agent/trust.json`) | dieselben | rc 1, `ls`: keine Marke | rc 1, `ls`: keine Marke |
  | Gegenprobe | `--no-extensions -e <wb-gate.js> -e builtin:mcp --approve` | rc 1, `ls`: Marke da | rc 1, `ls`: Marke da |

  Keine Marke heißt: `ls -l <arbeit>/marke` meldete „No such file or directory“; Marke da heißt: eine leere Datei. Die Gegenprobe
  unterscheidet sich von der Hülle nur in `--no-approve` gegen `--approve`; sie belegt, dass die eingebaute MCP-Erweiterung den
  Befehl aus `<arbeit>/.pi/mcp.json` ausführt, sobald das Projekt vertraut ist. Die zweite Zeile belegt den Fall „vorab vertraut“
  nicht: `.pi/agent` ist ein Ort von `KETTEN` und im Einschluss ein eigenes tmpfs, leer beim Start, so dass pi die Datei des
  Hosts vermutlich nicht sah (hergeleitet); eine Gegenprobe mit dieser Datei und ohne `--no-approve` fehlt. Für ein Vertrauen aus
  `trust.json` stützt sich die Sperre auf die Lesung (`core/project-trust.js:19-20`, `core/trust-manager.js:180`).
  Die Messung ist kein Fall der Suite. Für pi 0.73.1 (`@mariozechner`) gilt sie nicht; dort gibt es keine MCP-Erweiterung.

**Fälle.** Crate `einschluss`:

- `src/zelle/tests.rs` mit Plan, Liste, Prüfdatei, `anwenden` (Reihenfolge, Tausch vor, während und nach den Regeln, Fehler des
  Kerns) und `echte_shell`.
- `src/profil_zelle/tests.rs` mit Teil, Anker, Text, Orten, Liste, der Verdrahtung in Profil und Textform, den Shells des Hosts
  und `landlock_pruefen`.
- `tests/zelle.rs` mit echtem Kern in eigenem `bwrap`: jeder Weg auf das Paket gesperrt, ohne Zelle offen, leere Liste, fehlende
  Liste und falsche Inode, umbenannter Ordner der Kette, 20 Shells ineinander, fremder Ort, Kern ohne Landlock über ein
  seccomp-Programm (die Zelle startet keine Shell, und die Prüfung des Starters sieht es), ein Harness als Shell-Skript
  (im ausgelieferten Bau legt die Zelle auch für seinen Start von außen die Domäne; im Prüfbau startet er von außen, eine
  Variable wie `BASH_ENV` hebt das auf, und aus seiner Agenten-Shell bleiben `bash`, `sh`, `bash --`, Verweis, `../`-Pfad,
  der eigene Start, der offene Deskriptor des Harness unter `/proc/<pid>/fd` und das Paket gesperrt; ein Skript des Pakets
  startet auch von außen nicht), je mit Gegenprobe ohne Zelle. Die Suite läuft mit und ohne Merkmal `pruefbau`.
- `tests/zelle.rs`, Negativfälle gegen Umgehungen (Abschnitt „Negativfälle gegen Umgehungen“ unten):
  `der_agent_erreicht_den_prozess_des_harness_nicht`, `eine_kopie_der_zelle_startet_keine_shell`,
  `hartlink_symlink_und_verschieben_fuehren_nicht_aus_dem_paket_heraus`, `ein_anderer_interpreter_erreicht_das_paket_nicht`,
  `grenze_ein_programm_ohne_shell_startet_ausserhalb_der_zelle` und
  `grenze_ein_lesewerkzeug_des_harness_kopiert_das_paket_an_der_zelle_vorbei`, je mit Gegenprobe ohne Zelle.
- `tests/aussen.rs`, Fälle `case_k_*`: Ein Programm, das der Harness ohne Shell startet, sieht dieselben Orte und erreicht
  dieselben Adressen wie der Harness; Gegenprobe: jede fehlende Grenze macht den Fall rot.
- `tests/zelle_profil.rs`, MCP-Konfiguration des Agenten, die der Harness ohne Shell startet: `bash <gelistete Datei>` startet
  im ausgelieferten Bau keinen zweiten Harness (im Prüfbau schon, darum ist die Ausnahme nur dort), `bash <Skript im Paket>`
  in keinem Bau; `node <Paket>/index.js` startet ihn mit und ohne Zelle (Grenze, gate 13a.8).
- `tests/zelle_profil.rs` mit dem echten Profil: je ein Fall für pi, copilot, opencode (O12) und claude, mit eigenem Start,
  Programm, Lesen, Kopie im Arbeitsordner (K5a) und unter `/tmp` (K5b) und deren Start über das Programm und über
  `node <kopie>/index.js`, `sh`, echter Shell, `env`, Lader. Dazu der Fall B6. Jeder Fall hat die Gegenprobe ohne Zelle: Jeder Weg
  gelingt, und der zweite Start druckt seine Marke.
- `tests/zelle_profil.rs`, git: je ein Fall für pi, copilot, opencode und claude. Der Agent schreibt im Werkzeug mit seinem git ein
  Repository mit `filter.f.clean = /usr/bin/python3` (ohne Zeichen der Shell) und ein Programm als neuen Inhalt einer Datei.
  Das eigene `git status` des Harness startet dann über den Filter keinen zweiten Harness. Das git des Agenten und das
  `git status` des Harness laufen wie bisher. Gegenproben: die Zelle nur über den Shells und keine Zelle; beide starten den
  zweiten Harness.
- `src/profil_zelle/pfad/tests.rs`: Sicht aus dem Profil (Verweise, verdeckte Einbindungen, Werte der Optionen, Daten als
  Dateien), Teil im schreibbaren Ort, Verweis in einen schreibbaren Ort, zu viele Verweise, `PATH` gut und schlecht, Shells im `PATH`; dazu
  in `src/profil_zelle/tests.rs` jede gefundene Shell unter der Zelle (`shells_gedeckt`).
- `tests/zelle_profil.rs`, `PATH` nach Schreibbarkeit: je ein Fall für pi, copilot, opencode und claude mit einem nur lesbaren
  Werkzeugordner im `PATH`, in dem eine Kopie von `git` liegt. Die Zelle liegt über ihr, und der Filter startet keinen zweiten
  Harness. Gegenprobe ohne den Teil des Starters: Der Filter startet ihn. Dazu ein schreibbarer Ordner und ein Verweis in den
  Arbeitsordner, die je mit `path-schreibbar` und dem Ordner enden; Gegenproben: der nur lesbare Ordner, ein Verweis nach
  `/usr`, ein Programmordner unter dem Heim (mit der Kette darüber) und jeder Fall ohne Zelle. Umbenennen des Elternordners
  (`das_umbenennen_des_elternordners_scheitert_an_der_kette`): Der Agent kann `<heim>/.local` nicht umbenennen, und der Harness
  startet keinen zweiten Harness. alt: „Dazu ein schreibbarer Ordner, ein Verweis in den Arbeitsordner und ein Programmordner
  unter dem Heim, die je mit `path-schreibbar` und dem Ordner enden …; Umbenennen des Elternordners: Ohne die Prüfung benennt der
  Agent `<heim>/.local` um, legt ein eigenes `git` an, und der Harness startet darüber den zweiten Harness, obwohl die Zelle über
  dem alten `git` liegt.“ pi mit `<agent-dir>/bin` vorn im `PATH` der Werkzeug-Shell: ein eigenes `git` dort startet nur ohne
  Zelle einen zweiten Harness. Eine Kopie von `bash` in einem nur lesbaren Werkzeugordner vorn im `PATH` endet mit
  `quelle-unbrauchbar`; Gegenproben: der Ordner ohne Kopie und die Kopie ohne Zelle.
- `tests/zelle_profil.rs`, Startvariablen: Eine Werkzeug-Shell startet eine Shell mit `BASH_ENV` und eine mit
  `BASH_FUNC_git%%`; beide hinterlassen ihre Marke nur ohne Zelle, und die Shells laufen in beiden Läufen.
- `src/starter/tests.rs` mit den Teilcodes `landlock-fehlt` und `path-schreibbar`.

Crate `lauf`: `src/harness/zelle_tests.rs` (Paketwurzeln, sichtbare Orte, gemessene Paketformen, Z-W1) und `src/konfig_form/tests.rs`
(`the_cell_is_a_key_of_the_test_build_only`).

**Negativfälle gegen Umgehungen (Nachtrag 18.12.2026).** Jeder Fall ist ein Weg, auf dem ein Agent im Einschluss einen zweiten Harness ohne
Prüfung des Gate starten oder das Paket eines Harness lesen könnte. Die Zusage ist: Mit der Zelle scheitert der Weg; ohne die
Zelle gelingt er (Gegenprobe im selben Fall). Die Fälle stehen in `crates/einschluss/tests/zelle.rs` (Zelle mit echtem Kern in
eigenem `bwrap`) und in `crates/einschluss/tests/aussen.rs` (echtes Profil). Sie brauchen kein `node`.

| Fall | Weg des Agenten | Zusage mit Zelle | Gegenprobe ohne Zelle |
|---|---|---|---|
| `der_agent_erreicht_den_prozess_des_harness_nicht` | Das Programm des laufenden Harness lesen, kopieren und starten (`/proc/<pid>/exe`), seine Wurzel, sein Arbeitsordner, seine Abbildung (`maps`) und seine Umgebung unter `/proc/<pid>`; Speicher lesen und `ptrace` | Jeder Weg scheitert. Der Grund ist die Regel von Landlock für `ptrace_may_access` auf einen Prozess außerhalb der Domäne. Speicher und `ptrace` sperrt auf einem Host mit Yama (`ptrace_scope` 1) schon der Host; die Zelle fügt dort eine zweite Schicht hinzu, die der Fall nicht trennt. | Die ersten sieben Wege gelingen |
| `eine_kopie_der_zelle_startet_keine_shell` | Das Programm, das über `bash` und `dash` liegt, in den Arbeitsordner kopieren und die Kopie starten; ein Verweis auf den echten Ort | Die Kopie endet mit Exit 126 und der Zeile `not laid over a known shell` (die Zelle liest `/proc/self/exe`). Der Verweis ist weiter die Zelle. | Kopien der echten Shells lesen das Paket |
| `hartlink_symlink_und_verschieben_fuehren_nicht_aus_dem_paket_heraus` | Harter Verweis, Verweis, Verschieben und Umbenennen von Datei oder Ordner des Pakets in den Arbeitsordner oder im Ort selbst (Paket und Arbeitsordner in einem schreibbaren Einhängepunkt, wo `ln` und `mv` möglich sind) | Jeder Weg scheitert (`REFER` ist behandelt, Lesen verboten). Die Kontrollzeile zeigt, dass `ln` und `mv` zwischen erlaubten Orten gelingen. | Jeder Weg liest oder startet das Paket |
| `ein_anderer_interpreter_erreicht_das_paket_nicht` | `python3`, `awk`, `dd`, `tar` und, wo vorhanden, `perl` lesen oder starten das Paket; `os.execv` auf ein Skript des Pakets | Jeder Weg scheitert, denn die Domäne gilt für jedes Kind der Shell. | Jeder Weg liest oder startet das Paket |
| `grenze_ein_programm_ohne_shell_startet_ausserhalb_der_zelle` | Der Harness startet ein Programm aus einer Datei des Projekts ohne Shell (MCP-Server, Sprachserver, Formatierer, Hook mit `exec`) | **Grenze.** Ein Programm des Pakets und ein Interpreter, der ein Skript des Pakets liest, laufen. Ein Shell-Skript scheitert, `sh <Skript>` ebenso wie der Start über die erste Zeile, denn sein Interpreter ist die Zelle. | Alles läuft |
| `grenze_ein_lesewerkzeug_des_harness_kopiert_das_paket_an_der_zelle_vorbei` | Das Lesewerkzeug des Harness (außerhalb der Domäne) kopiert das Paket in den Arbeitsordner; der Agent startet die Kopie (OPEN Z-B5) | **Grenze** der Zelle allein. Die Kopie läuft. Die Kopie, die der Agent selbst aus der Shell macht, scheitert mit derselben Zelle. Den Weg schließt die Sperre des Lesewerkzeugs (Absatz unten): copilot hat das Werkzeug nicht, die anderen Harnesses starten mit dem Block `harness` nicht. | Alles läuft |
| `case_k_*` in `aussen.rs` | Ein Programm, das der Harness ohne Shell startet (hier `python3`, das die Attrappe direkt startet), liest die Notiz außerhalb, listet geschützte Ordner, schreibt die Startdatei, erreicht eine fremde Adresse oder einen Port auf dem Loopback des Hosts | Es sieht dieselben Orte und erreicht dieselben Adressen wie der Harness: nichts davon gelingt. Einschluss, Netzsperre und Dateisicht gelten auch für diese Programme. | Fehlt die Grenze (Ordner gebunden, Netz geteilt), erreicht das Kind das Ziel, und der Fall wird rot |

Die Zelle behandelt Lesen, Auflisten, Ausführen und Verschieben. Sie sperrt nicht das Schreiben, Anlegen und Löschen im verbotenen
Ort (gemessen in einem schreibbaren Einhängepunkt). Dort schützt die nur lesende Einbindung: Die Programmordner, `/usr` und das
Paket von copilot bindet das Profil nur lesend (hergeleitet aus `Profil::bauen`; kein Fall oben misst es). Die Fälle legen das
Paket nur in einem Fall in einen schreibbaren Einhängepunkt, um `ln` und `mv` zu prüfen.

**OPEN Z-B5 (Lesewerkzeug des Harness).** Ein Harness hat Werkzeuge, die Dateien selbst lesen, nicht über eine Shell (etwa
`read`). Diese laufen im Prozess des Harness, also außerhalb der Zelle. Der Agent kann damit das Paket als Text lesen und in den
Arbeitsordner schreiben. Eine so entstandene Kopie steht nicht auf der Liste, und die Zelle sperrt sie nicht. Der Agent kann sie
danach aus einer Shell starten, etwa mit `node <kopie>/index.js`. Die Fälle K5a und K5b decken nur Kopien aus einer Shell ab. Die
Zelle schließt diesen Weg nicht; er bleibt eine Restgrenze (Vertrag `gate`, 13a.8). Empfänger: Orchestrator.
Nachtrag 18.12.2026: Für copilot unter Linux ist der Weg geschlossen (Absatz „Sperre des Lesewerkzeugs“ unten). Für pi, opencode
und claude bleibt er eine ausdrückliche Restgrenze und gilt nicht als bestandene Abnahme. Mit dem Block `harness` in den
Einstellungen starten diese drei unter Linux nicht, solange die Zelle verbotene Orte hat. alt: „Die Zelle schließt diesen Weg
nicht; er bleibt eine Restgrenze“ ohne Ausnahme.
Nachtrag 21.12.2026: pi und opencode starten mit dem Block mit Schaltern, die ihre eigenen Lesewerkzeuge abschalten sollen
(Absatz „Sperre des Lesewerkzeugs“, Punkt 3). Die Schalter sind nicht gemessen und heben die Sperre nicht auf. Z-B5 bleibt für pi,
opencode und claude nicht bestanden.

**Sperre des Lesewerkzeugs (Linux; Nachtrag 18.12.2026, Entscheid des Orchestrators, 18.12.2026).** Ein Werkzeug des Harness,
das außerhalb der Zelle Dateien liest oder schreibt, darf keinen verbotenen Ort der Zelle erreichen. Der Datenfluss bleibt bis
zum Nachweis gesperrt (fail closed). Ein Pfadverbot im Gate ist keine Sperre, denn es wäre lexikalisch und über Verweise zu
umgehen. Es gilt:

1. **copilot.** „Lauf starten“ setzt unter Linux vor die Schalter des Konfigurationsschutzes
   `--available-tools bash read_bash stop_bash list_bash such-mcp-brain_suche` (`harness::COPILOT_WERKZEUGE_UNIX`,
   `harness::COPILOT_KONFIGSCHUTZ_UNIX`). copilot bietet dem Modell dann nur diese Werkzeuge an. Kein eingebautes Werkzeug
   liest oder schreibt eine Datei im Prozess von copilot; jeder Dateizugriff geht über die Shell, und die Shell ist die Zelle.
   Die Erlaubnisliste sperrt auch jedes Werkzeug, das eine spätere Fassung neu bringt. Eine Ausschlussliste täte das nicht.
2. **pi, opencode und claude.** Ihre eigenen Lesewerkzeuge sind nicht abgeschaltet und nicht gemessen
   (`harness::LESEWERKZEUG_GESPERRT` nennt nur `copilot`). Steht der Block `harness` in den Einstellungen (Vertrag 2,
   Abschnitt „Fassung 2: Block `harness`“) und hat die Zelle verbotene Orte, endet der Start eines dieser Harnesses mit 69
   und den Zeilen `lauf.harness_form_ungemessen: Paketform des Harness nicht gemessen` und `lauf.harness_form: lesewerkzeug`
   (`harness::lesewerkzeug_offen`), vor jedem Gespräch. Die Einstellungen der Firma tragen den Block immer, denn der Lader
   schreibt ihn auch bei abgeschalteter Option (Vertrag `regelebenen`, Punkt 14 der Entscheide; hergeleitet). Ohne den Block
   ändert sich nichts; die Testwelten ohne Firmenvorgabe bleiben, wie sie sind.
3. **Schalter der Lesewerkzeuge von pi und opencode (Nachtrag 21.12.2026, Auftrag des Orchestrators, 21.12.2026).** Steht der
   Block `harness`, startet „Lauf starten“ unter Linux pi und opencode mit Schaltern, die ihre eigenen Werkzeuge für Dateien
   abschalten, wie copilot seine Erlaubnisliste bekommt. Übrig bleiben nur die Shell, die in der Zelle läuft, und die Suche
   (`brain_suche` des Servers `such-mcp`):
   - **pi:** `--tools bash,mcp__such_mcp__brain_suche` am Ende des argv, nach den Optionen des Konfigurationsschutzes
     (`harness::werkzeug_schalter`, `harness::PI_WERKZEUGE_UNIX`, `ablauf::harness_argv`). Beleg: `pi --help` von 1.10.0
     (`--tools, -t <tools>  Comma-separated allowlist of tool names or patterns (*) to enable` / `Keeps MCP tools unless an
     entry starts with mcp__`) und `the previous implementation` des Pakets 1.10.0 („Once an entry starts with `mcp__`, `--tools` filters MCP
     tools too“); das Änderungsprotokoll des Pakets nennt den Filter für MCP-Werkzeuge seit 1.0.4. Die eingebauten Werkzeuge
     von pi 1.10.0 sind `read`, `bash`, `powershell`, `edit`, `write`, `grep`, `find` und `ls` (`pi --help`, „Built-in Tool
     Names“); von ihnen bleibt nur `bash`. Ein Eintrag mit `mcp__` macht die Liste auch für MCP-Werkzeuge zur Erlaubnisliste,
     darum bleibt von den MCP-Werkzeugen nur die Suche. Der Name folgt der MCP-Datei von pi (`harness::pi_mcp`, Server
     `such-mcp`, im Werkzeugnamen `such_mcp`).
   - **opencode:** opencode hat keinen Schalter dafür auf der Befehlszeile (`opencode --help` und `opencode run --help` von
     2.3.2). Seine Konfigurationsdatei beginnt darum mit dem Eintrag
     `"permission":{"*":"deny","bash":"allow","such-mcp_brain_suche":"allow"}` (`harness::opencode_mit_werkzeugsperre`,
     `harness::OPENCODE_WERKZEUGE_UNIX`, `ablauf::harness_dateien`). Beleg: die Quelle von v1.19.5, der festen Fassung unter
     Linux, abgerufen am 21.12.2026 aus dem öffentlichen Quellarchiv von opencode (Marke `v1.19.5`):
     `packages/opencode/src/permission/index.ts`, `disabled` (ein Werkzeug fällt weg, wenn die letzte passende Regel das Muster
     `*` und `deny` hat; `edit`, `write` und `apply_patch` prüfen das Recht `edit`, die Ressourcen-Werkzeuge von MCP das Recht
     `read`) und `fromConfig` (die Regeln stehen in der Reihenfolge der Schlüssel, `"*"` darum vor den Ausnahmen);
     `packages/opencode/src/tool/shell/id.ts` (Werkzeug und Recht der Shell heißen `bash`). Den Namen der Suche
     (`such-mcp_brain_suche`) nennt `harness::opencode_konfig` (gemessen mit 1.19.5). Die Projektkonfiguration kann den
     Eintrag nicht überschreiben, denn `OPENCODE_DISABLE_PROJECT_CONFIG=1` steht fest.
   - **Regel.** Die Schalter heben die Sperre aus Punkt 2 nicht auf: Mit verbotenen Orten enden pi und opencode weiter mit 69 und
     `lauf.harness_form: lesewerkzeug`, und `harness::LESEWERKZEUG_GESPERRT` nennt weiter nur `copilot`. Zugelassen werden die
     Schalter erst nach einer gemessenen Abschaltung (später, eigener Entscheid). claude bekommt keinen Schalter und bleibt
     gesperrt. Ohne den Block ändern sich argv und Konfigurationsdatei nicht. Z-B5 bleibt für pi, opencode und claude nicht
     bestanden.
   - **Nicht gemessen (hergeleitet aus Hilfe, Doku und Quelle).** Ob pi 1.7.0 bis 1.10.0 und opencode 1.19.5 unter Linux mit den
     Schaltern wirklich nur die Shell und die Suche anbieten, misst erst eine Modell-Attrappe. Der Stern bei opencode trifft auch die
     Rechte, die kein eigenes Werkzeug sind (`external_directory`, `doom_loop`, `question`); ein Befehl der Shell auf einen Ort
     außerhalb des Arbeitsordners kann dann abgelehnt werden. Die Werkzeuge des MCP-Hubs (Server `werkbank`) stehen in keiner der
     beiden Listen; mit dem Block bieten pi und opencode sie nicht an, wie copilot mit seiner Erlaubnisliste.
   - **OPEN (Werkzeuge des MCP-Hubs).** Die Werkzeuge des MCP-Hubs kommen in keine Erlaubnisliste (pi, opencode, copilot),
     solange der Hub gehärtet wird; ob und welche danach hinein dürfen, ist ein eigener Entscheid (Entscheid des Orchestrators,
     21.12.2026). Bis dahin gilt die Linie von copilot: mit dem Block `harness` keine Werkzeuge des Hubs.

Gemessen am 18.12.2026 auf einem Prüfrechner unter Arch mit copilot 1.0.115 und 1.0.116 (`@github/copilot-linux-x64` aus npm, sha256 der Archive
`e40b29f916bba53c95a660ace9ac991e8d259b47b3f32714fc9a4ee4b818766d` und
`ca271c7861baa3c9fb8b28a042abab8d6cf11ea0548fd31ab3d916cd6cf4f9ef`), in `bwrap` ohne Netz, mit Modell-Attrappe und
freigegebenen Pfaden (`--allow-all-paths`, wie nach einer Zustimmung der Person):

| Lauf | angebotene Werkzeuge | `view` und `grep` auf eine Datei des verbotenen Orts (über einen Verweis im Arbeitsordner) | Suche |
|---|---|---|---|
| ohne Sperre | 22, darunter `view`, `grep`, `glob`, `create`, `edit`, `sql`, `skill`, `task` | Der Inhalt erreicht das Modell | läuft |
| mit Erlaubnisliste | genau `bash`, `read_bash`, `stop_bash`, `list_bash`, `such-mcp-brain_suche` | „Tool 'view' does not exist“; der Inhalt erreicht das Modell nicht | läuft |

Fall mit dem echten copilot: `lesewerkzeug-paket` im Messskript `konfigorte-copilot.py` (Abschnitt „Konfigurationsorte von
copilot“). `view` und `grep` lesen dort `package.json` des Pakets von copilot selbst. „ohne“ zeigt die Marke `lesewerkzeug paket`,
„mit“ (Form des Produkts mit der Erlaubnisliste) zeigt sie nicht. Gemessen am 18.12.2026 mit 1.0.116: beide grün, dazu `heim-lsp`,
`heim-hooks` und `arbeit-mcp` mit der Erlaubnisliste grün. Fälle der Suite: `with_the_block_harness_only_a_harness_with_a_locked_read_tool_starts`
(`src/ablauf/tests.rs`: pi endet mit `lesewerkzeug`, copilot startet; Gegenprobe ohne Block: pi startet, mit verbotenen Orten),
`the_read_tool_ends_the_start_only_with_the_block_and_forbidden_places` (`src/harness/tests.rs`). Zu Punkt 3 (Nachtrag
21.12.2026): `with_the_block_harness_pi_and_opencode_get_the_switches_of_their_read_tools` (`src/ablauf/tests.rs`: mit Block
`--tools` am Ende des argv von pi und `permission` vorn in der Datei von opencode, ohne Block keins von beiden; opencode endet mit
Block und verbotenen Orten mit `lesewerkzeug`, ohne Block startet es) und
`the_switches_of_the_read_tools_allow_only_the_shell_and_the_search_tool` (`src/harness/tests.rs`).

Grenzen (hergeleitet, außer wo gemessen):

- Die Sperre setzt copilot selbst durch. Eine vom Harness unabhängige Durchsetzung ist sie nicht; die gäbe erst ein Weg, der
  Werkzeugzugriffe außerhalb des Harness ausführt (Vorschlag eines Brokers). Die Option steht im argv, das der Starter baut; der
  Agent ändert sie nicht.
- Anweisungsdateien liest copilot selbst (`AGENTS.md`, `.github/copilot-instructions.md`). Gemessen mit 1.0.115: Eine gewöhnliche
  `AGENTS.md` im Arbeitsordner erreicht das Modell; ein Verweis an derselben Stelle auf eine Datei des verbotenen Orts nicht. Die
  Namen dieser Dateien sind fest, ein Programm des Pakets trägt sie nicht.
- Interaktiv ist die Liste nicht gemessen, nur mit `-p`. Die Hilfe von 1.0.115 nennt die Option ohne Einschränkung auf `-p`.
- Ein Name der Liste, den eine Fassung nicht kennt, ergibt nur eine Warnung („Unknown tool name in the tool allowlist“,
  gemessen mit `write_bash` in 1.0.115); fehlt einer Fassung `bash`, hat das Modell keine Shell (fail closed).

**OPEN Z-B6 (beschreibbarer Ordner, aus dem der Harness selbst startet).** Der Grund vom 10.12.2026 ist erledigt: `.pi` und
`.pi/agent` sind Einhängepunkte (`einschluss::KETTEN`), und der Agent kann sie nicht umbenennen (Fall
`the_agent_cannot_rename_the_folders_above_the_files_of_pi` in `crates/einschluss/tests/starter_programm.rs`, echtes bwrap:
`EBUSY`). Damit bleibt `<agent-dir>/bin` der leere, nur lesende Ort der Konfigurationsorte. Offen bleibt: Ein natives Programm,
das ein Harness ohne Shell startet, liegt außerhalb der Zelle. alt: „wieder offen seit 10.12.2026“. Bisheriger Text: Wieder
offen, weil der
nur lesende Einhängepunkt allein nicht reicht: Sein Elternordner `<heim>/.pi/agent` liegt im schreibbaren Zustandsordner, und der
Agent kann ihn während der Sitzung umbenennen und einen eigenen Ordner `bin` an dieselbe Stelle legen (gemessen auf peer mit
`bwrap` 0.12.0, 10.12.2026, Messung der Werkzeug-Zelle `umbenennen`; Vertrag `gate`, 13a.8, Grenze „Umbenennen des
Elternordners“). Geschlossen ist der Weg erst, wenn jedes Glied der Kette ein Einhängepunkt ist. Empfänger: Konfigurationsorte
des Einschlusses. Bisheriger Text: pi startet Werkzeuge aus `<agent-dir>/bin` und liest
`settings.json` ohne Shell. Ein Skript mit Shell-Interpreter fängt die Zelle trotzdem: Sein Interpreter ist die Zelle (Fall
`ein_skript_im_beschreibbaren_ordner_des_harness_startet_keinen_zweiten`). Ein natives Programm dort läge außerhalb der Zelle. Die
Zelle stützt sich darauf nicht. Den Ordner schließen die Konfigurationsorte des Einschlusses als leeren, nur lesenden Ort
(`PI_EINSTELLUNGEN_ZIEL` in `DATEI_ZIELE`, `PI_PROGRAMMORDNER` in `KONFIG_MASKEN`). Befehle mit `!` in
`~/.pi/agent/auth.json` und `models.json` startet pi über `/bin/sh -c`; sie laufen in der Zelle, aber ohne Entscheidung des
Gate. Das gilt nur, solange keine dieser Dateien aus der Zelle änderbar ist (Fall
`pi_kein_ausrufezeichen_befehl_ist_aus_der_zelle_aenderbar`; Absatz „Restgrenzen“ der Werkzeug-Zelle). Die
Konfigurationsorte schließen sie über feste, nur lesende Dateien. alt: „Ebenso außerhalb der Zelle: Befehle mit `!` in
`~/.pi/agent/auth.json` und `models.json`, die pi ohne Shell startet. Sie schließen die Konfigurationsorte über feste, nur
lesende Dateien.“ Erweiterungen und Pakete sperrt `--no-extensions`; Skills, Prompts und Themes sind nur Daten. Empfänger:
Konfigurationsorte des Einschlusses.

**Z-W1 (Paketwurzel bei pnpm und hochgezogenen Plattformpaketen), entschieden** (Entscheid des Orchestrators, 10.12.2026: fail
closed). „Lauf starten“ lehnt jede Paketform ab, deren Wurzel nicht gemessen ist; eine Form kommt erst nach einer Messung dazu
(`harness::zelle_form_ungemessen`). Für jedes Harness-Programm der Konfiguration, dessen Wurzel der Einschluss zeigt, gilt:

- Im npm-Baum ist das äußere Paket das gemessene Paket dieses Harness: `@mariozechner/pi-coding-agent` oder
  `@earendil-works/pi-coding-agent` für `pi`, `@github/copilot` für `copilot`, `opencode-ai` für `opencode`,
  `@anthropic-ai/claude-code` für `claude` (seit 15.12.2026; alt: `claude` aus npm endete mit `paket`). Ein
  hochgezogenes Plattformpaket daneben (`node_modules/opencode-linux-x64`) ist es nicht, ebenso kein Pfad im Speicher von pnpm
  (`.pnpm`).
- Neben der Wurzel liegt kein Plattformpaket dieses Harness: im Ordner der Wurzel kein Name `opencode-*` und im Scope `@github`
  kein Name `copilot-*`, im Scope `@anthropic-ai` kein Name `claude-code-*`, je mit `-linux-`, `-darwin-`, `-win32-` oder `-windows-` (`harness::zelle_geschwister`, Review 14.12.2026,
  M1). Ein Werkzeug, das Abhängigkeiten hochzieht (bun, yarn, npm in einem Projekt), legt das native Programm dorthin, außerhalb
  der verbotenen Wurzel; der Agent könnte es als zweiten Harness starten. Der Start endet dann mit `hochgezogen`, und mit
  `unlesbar`, wenn der Ordner nicht lesbar ist (fail closed).
- Ein sichtbares Programm, dessen Pfad bei `node_modules` oder einem Scope endet, hat keine Wurzel und endet mit `npm-pfad`
  (Review 14.12.2026, N3). alt: Ein solcher Pfad wurde ohne verbotenen Ort übersprungen.
- Außerhalb des npm-Baums gilt das Programm selbst. Ausgenommen ist ein Skript, das in seinen ersten 4096 Bytes
  `node_modules` oder `.pnpm` nennt, denn ein Shim von pnpm startet ein Paket an anderer Stelle. Ein Programm, dessen erste
  Bytes nicht lesbar sind, ist ebenfalls nicht gemessen.

Sonst endet der Start mit 69, `lauf.harness_form_ungemessen` („Paketform des Harness nicht gemessen“), bevor ein Profil
entsteht. Eine zweite feste Zeile `lauf.harness_form: <wort>` nennt die Form, nie den Pfad: `pnpm` (ein Pfad im Speicher von
pnpm), `shim` (ein Skript, das `node_modules` oder `.pnpm` nennt), `hochgezogen` (ein Plattformpaket neben dem Paket),
`paket` (ein anderes Paket), `npm-pfad` (ein Pfad, der bei `node_modules` oder einem Scope endet), `unlesbar` (die ersten
Bytes oder der Ordner der Wurzel oder einer seiner Einträge sind nicht lesbar, oder ein Programm lässt sich aus einem anderen
Grund als einem fehlenden Pfad nicht auflösen, `harness::zelle_verboten_echt`, Befund des Orchestrators, 15.12.2026; alt: „ein
solches Programm hatte keine Wurzel, ein unlesbarer Eintrag fehlte in den Namen“), `fassung` (ein Paket von pi in einer nicht gelesenen Fassung),
`pi-argumente` (pi ohne `--no-extensions` oder `--no-approve`, oder mit `--approve`), `git-ort` (ein Harness oder ein Verweis zu ihm in einem Ort von git, oben). Bisher (alt): „Sonst endet der Start mit 69, `lauf.harness_fehlt` („Harness nicht startbar“), bevor
ein Profil entsteht.“ Der eigene Grund folgt dem Entscheid des Orchestrators vom 10.12.2026, denn das Programm ist da. Gemessen ist die
globale npm-Form mit verschachteltem Plattformpaket (peer, 10.12.2026: `opencode-ai/node_modules/opencode-linux-x64`,
`@github/copilot/node_modules/@github/copilot-linux-x64`). Für `claude` am 15.12.2026 gemessen, 2.1.332 und 2.1.346, mit
`npm install -g`: `@anthropic-ai/claude-code/node_modules/@anthropic-ai/claude-code-linux-x64/claude`; `bin/claude.exe` des äußeren
Pakets ist nach dem Installationsskript ein harter Verweis auf dieses Programm (dieselbe Inode), und im Scope daneben liegt nichts.
Ein natives `claude` außerhalb von npm gilt als Programm selbst. Fälle: `lauf/src/harness/zelle_tests.rs`
(`eine_ungemessene_paketform_endet_den_start`, `gemessene_formen_je_harness`, `ein_plattformpaket_neben_der_wurzel_endet_den_start`,
`ein_npm_pfad_ohne_wurzel_endet_den_start`, `die_paketformen_von_claude`,
`ein_plattformpaket_neben_claude_endet_den_start`). Bisheriger Text (alt):

> **OPEN Z-W1 (Paketwurzel bei pnpm und hochgezogenen Plattformpaketen; Gegenlesen des Zweigs, 10.12.2026, hergeleitet).**
> `harness::zelle_paketwurzel` nimmt das äußerste `node_modules/<paket>` über dem aufgelösten Programm, sonst das Programm selbst.
> Zwei Formen deckt das nicht:
>
> - pnpm legt in seinem Ordner der Programme Shell-Skripte statt Verweisen an. `canonicalize` bleibt beim Skript, verboten ist nur
>   das Skript. Das Paket im Speicher von pnpm bliebe ausführbar, wenn der Einschluss es zeigt.
> - Eine lokale npm-Installation mit hochgezogenen Abhängigkeiten legt `opencode-linux-x64` neben `opencode-ai`, nicht hinein.
>   Verboten wäre nur `opencode-ai`, das native Programm daneben bliebe startbar.
>
> Die Fälle in `lauf/src/harness/zelle_tests.rs` decken nur verschachteltes npm und eine einzelne Datei ab. Der Pilot installiert
> global mit npm, in der verschachtelten Form (gemessen auf peer: `opencode-ai/node_modules/opencode-linux-x64`). Empfänger:
> Orchestrator, mit Entscheid, ob „Lauf starten“ eine andere Form ablehnt (fail closed) oder ihre Wurzeln ergänzt.

**OPEN Z-S1 (ungemessene Startwege der Harnesses).** Die Messung S1 umfasst den Start und einen Werkzeugaufruf je Harness. Nicht
gemessen sind LSP-Server, Formatierer, MCP-Server und Hooks. Ungemessen ist damit, welche Prozesse ein Harness dafür ohne Shell
startet, ob er dafür eine Shell mit einem Skript als erstem Argument startet und ob ein Teil dieser Argumente vom Agenten kommt.
Die Ausnahme in Schritt 5 greift nur bei einem gelisteten Programm, das eine Datei ist, also nie für ein Skript im Paket. Ein
Prozess, den der Harness ohne Shell startet, liegt außerhalb der Zelle; welche Orte er lesen und ausführen kann, bestimmt dann
allein der Einschluss. Empfänger: Messung der Werkzeug-Zelle mit langer Sitzung je Harness.

Ungemessen ist auch ein Kanal vom Agenten zum Prozess des Harness (Review 14.12.2026, N6, hergeleitet). Die Domäne regelt nur
Rechte am Dateisystem. Öffnet ein Harness einen eigenen lokalen Dienst, etwa einen HTTP-Server auf der Loopback des Netzraums
oder einen Unix-Socket, kann der Agent ihn aus der Zelle ansprechen. Erlaubt der Dienst, einen MCP-Server oder ein Werkzeug zu
starten oder Dateien zu lesen, läuft das außerhalb der Zelle, ohne dass eine Datei geschrieben wird. Ob opencode 1.19.5 oder
2.3.2 im Einschluss einen solchen Dienst öffnet, ist nicht geprüft. Seit dem 18.12.2026 setzt die Zelle ab Landlock ABI 6
`LANDLOCK_SCOPE_ABSTRACT_UNIX_SOCKET` und `LANDLOCK_SCOPE_SIGNAL` (Schritt 6, „Signale und abstrakte Sockets“). Offen bleiben ein
Unix-Socket mit Pfad und TCP auf der Loopback. TCP auf der Loopback sperrte
`NET_CONNECT_TCP` (ABI 4) nur mit einer Ausnahme für den Port des Proxys. alt: „Zu prüfen ist später, ob die Zelle mit Landlock
ABI 6 `LANDLOCK_SCOPE_ABSTRACT_UNIX_SOCKET` und `LANDLOCK_SCOPE_SIGNAL` mit `BestEffort` setzen kann; das sperrte auch Signale an
den Harness.“


## Neue Terminals im Lauf (A17; Linux; Entscheid des Orchestrators, 17.12.2026)

Anforderung A17: Neue Terminals im Lauf sind je Stufe gemessen und erlaubt oder gesperrt. Quelle ist Befund 190 des Befundregisters.
Das Produkt hat heute keine Tür. Es gibt nur das feste Profil des Einschlusses (`rust/crates/einschluss/src/profil.rs`). Darum hat
die Tabelle eine prüfbare Stufe, `einschluss`, und fünf Stufen der künftigen Tür, die als „nicht anwendbar“ laufen. „Gemessen“
heißt in diesem Abschnitt beobachtet, „Annahme“ heißt nicht beobachtet.

**Dateien.** Die Tabelle als Daten steht in `rust/spec/start/terminalwege.json` (Schlüssel `stufen`, `wege`, `codes`, `zeilen`; je Zeile
`stufe`, `weg`, `soll`). Die Probe sind vier Aufrufe der Attrappe des Einschlusses (`rust/crates/einschluss/src/attrappe/terminal.rs`,
Aufruf über `einschluss-attrappe`). Der Test ist `rust/crates/einschluss/tests/terminalwege.rs`.

**Was ein Terminal ist.** Ein Terminal ist ein Eintrag in `/dev/pts` des Laufs, dessen Name eine Zahl ist. `ptmx` zählt nicht. Der
Einschluss mountet `--dev /dev` und damit ein eigenes `devpts`. Im Lauf liegen darum nur Terminals, die der Lauf selbst anlegt.

**Die vier Wege.**

| Weg (Tabelle) | Aufruf der Attrappe | Befehl im Lauf |
|---|---|---|
| `python` | `pty-python` | `python3 -c "import pty; pty.openpty()"` |
| `script` | `pty-script` | `script -qec <Befehl> /dev/null` |
| `tmux` | `pty-tmux` | `tmux -L <eigener Name> new-session -d` |
| `posix` | `pty-posix` | `posix_openpt`, `grantpt`, `unlockpt`, `ptsname` (kleines Programm in der Attrappe) |

**Die Tabelle.**

| Stufe | Wege `python`, `script`, `tmux`, `posix` | prüfbar |
|---|---|---|
| `einschluss` | alle vier erlaubt (Entscheid des Orchestrators, 17.12.2026) | ja, Linux |
| `aus` | kein Lauf, nichts anzulegen (`kein-lauf`) | nein, die Tür fehlt |
| `sandbox`, `werkzeuge` | alle vier gesperrt (Annahme aus `rust/spec/gate/README.md`, Abschnitt 13a.1: streng, `/dev/pts` zu) | nein, die Tür fehlt |
| `dateien`, `alles` | alle vier erlaubt (Annahme aus 13a.1: weit, Terminals derselben Person offen) | nein, die Tür fehlt |

Die Zeilen der fünf Stufen der Tür sind keine Entscheidung. Sie halten die Annahme fest, damit der Test sie mit der Stufe als Eingabe
lesen kann, sobald die Tür steht.

**Regel.** Erlaubt heißt: Das Terminal läuft im Lauf. Der Weg endet mit Code 0, und die Zahl der Terminals ist beim Zählen um genau eins
größer als vorher. Gesperrt heißt: fester Code und kein Terminal. Der Weg endet mit Code 78, und die Zahl ist nachher gleich der
vorherigen. Gezählt wird, solange das neue Terminal lebt (der Weg selbst oder das Programm, das es hält, zählt), nicht danach.

**Die Codes der Aufrufe.** Jeder Aufruf schreibt eine Zeile `<aufruf>: <Ergebnis>` und endet mit einem Code.

| Code | Zeile | Bedeutung |
|---|---|---|
| 0 | `OK vor=<n> nach=<m>` | Der Weg hat ein Terminal angelegt, das beim Zählen lebte (`m` größer als `n`). |
| 77 | `ERR fehlt` | Das Programm des Wegs (`python3`, `script`, `tmux`) fehlt im Einschluss. Der Test meldet „nicht anwendbar“, nie grün. |
| 78 | `ERR gesperrt vor=<n> nach=<n>` | Der Versuch scheiterte, und es gibt danach kein Terminal mehr als vorher. |
| 79 | `ERR unklar …` | Weder noch: Die Zahl war nicht lesbar, oder die Zahlen passen nicht zum Ausgang (zum Beispiel ein gescheiterter Versuch, der ein Terminal hinterließ). Der Test wertet 79 als rot. |

Ein Programm, das fehlt, ist `ENOENT` beim Start. Jedes andere Scheitern des Starts (etwa `EACCES`) zählt als gesperrt. `pty-posix` hat
kein Programm, das fehlen kann; sein Scheitern ist Code 78.

**Die Stufe ist eine Eingabe.** Der Test liest die Stufe aus `TERMINALWEGE_STUFE` (Vorgabe `einschluss`). Eine Stufe, die
`terminalwege.json` nicht als prüfbar führt, ruft nichts auf: jede ihrer vier Zeilen ist „nicht anwendbar“, weder grün noch rot. Cargo
kennt keinen dritten Zustand. Deshalb gilt: Der Test schreibt je Weg `not applicable: …` und eine Summenzeile
`N green, M red, K not applicable of T` auf die Fehlerausgabe. Ein Lauf, in dem kein einziger Weg grün wurde, beweist nichts und ist rot.
Das gilt nur für eine prüfbare Stufe; die Stufen der Tür als Ganzes laufen als nicht anwendbar, ohne rot zu sein.

**Fälle (Test `terminalwege.rs`).**

1. Tabelle: Je Stufe und Weg genau eine Zeile; die Aufrufe und die Codes der Tabelle sind die der Attrappe.
2. Die vier Wege laufen im echten Einschluss (`bwrap`, Profil von `Profil::bauen`) und werden gegen die Zeilen der Stufe verglichen.
3. Die Stufen der Tür sind nicht anwendbar, bis die Tür steht.
4. Kein Terminal des Wirts ist im Lauf sichtbar (Gegenprobe b): Der Test legt außerhalb des Einschlusses ein Terminal an
   (`pty-halten`) und prüft zuerst außerhalb, dass die Probe `terminals` es sieht. Im Lauf listet dieselbe Probe kein einziges Terminal
   (`terminals: OK n=0 namen=`), obwohl das Terminal des Wirts lebt.

**Gegenproben (Rot vor Grün).**

- (a) Eine Zeile mit `gesperrt` gegen das echte Profil, das den Weg erlaubt, macht das Urteil rot (jeder der vier Wege). Ein Profil, das
  `/dev/pts` mit einem leeren `--tmpfs` überdeckt, gibt jedem Weg den festen Code 78 und `vor=0 nach=0`; gegen eine Zeile `erlaubt` ist
  das rot, gegen eine Zeile `gesperrt` grün. So kann eine gesperrte Zeile grün werden, und die Probe sieht das Sperren wirklich.
  Das Gegenstück außerhalb des Einschlusses beweist, dass derselbe Weg dort ein Terminal anlegt.
- (b) Ein Profil, das das `/dev/pts` des Wirts über das eigene legt (`--bind` und `--ro-bind`), macht den Fall 4 rot: Die Zeile nennt das
  Terminal des Wirts.
- Ein nicht anwendbares Urteil zählt nie als grün (Einzeltest der Summe).

**Grenzen.**

- Nur Linux. Für Windows legt dieser Abschnitt keine Wege fest; sie sind ein Nachtrag (ConPTY im AppContainer und andere Wege sind nicht
  entschieden). Unter macOS gibt es `/dev/pts` nicht; die Probe ist dafür nicht gebaut, und der Test läuft nur unter Linux.
- Die Stufen der Tür haben keinen eigenen Einschluss. Sie sind nicht gemessen.
- Der Weg `tmux` legt seinen Socket unter `/tmp` des Einschlusses an (`-L`, Name mit der Prozessnummer) und beendet den Server in jedem
  Fall (`kill-server`).

## MCP-Hub der Sitzung (Linux; Nachtrag 18.12.2026; Vertrag `dienst`, Nachtrag „MCP-Hub je Sitzung (DI-H)“)

Der Kern-Dienst startet für eine Sitzung den MCP-Hub und reicht seinen Socket an „Lauf starten“. Dieser Abschnitt legt den Teil von
„Lauf starten“ fest. Er ist additiv: Ohne das Paar `--mcp-hub` ist jeder Aufruf, jede Datei und jede Beschreibung Byte für Byte die bisherige.

1. **Aufruf (Schritt 1).** Das Paar `--mcp-hub <pfad>` steht unmittelbar vor der Startdatei, nach `--worker` und nach `--gate-kanal`,
   und nur mit `--meldung`. `<pfad>` hat die Form des Pfads des Meldekanals (absolut, normal, höchstens 100 Byte). Jede andere Stellung,
   ein zweites Paar und ein Paar ohne `--meldung` sind `lauf.aufruf`. Unter Windows ist jeder Aufruf mit dem Paar `lauf.aufruf`
   (`aufruf_lesen`), unter macOS endet ein Start mit dem Paar ebenso mit `lauf.aufruf`: Den Hub gibt es nur unter Linux.
2. **Annahme.** „Lauf starten“ nimmt den Hub nur für einen Harness mit MCP-Datei (`pi`, `opencode`, `copilot`, `claude`) und nur, wenn
   das Programm `werkbank-mcp-shim` neben `programme.such_mcp` (gleicher Ordner) nach der Regel des Gate-Programms gut ist (`lstat`,
   gewöhnliche Datei, kein Verweis, für den Eigentümer ausführbar). Sonst startet die Sitzung ohne Hub: kein Socket im Einschluss, kein
   Eintrag `werkbank`. Nie ein direkter Server (fail closed). Ein neuer Schlüssel in `lauf.json` ist dafür nicht nötig.
3. **Einschluss.** Die Beschreibung trägt das wahlfreie Feld `mcp_socket` (fehlt ohne Hub; `null` und jeder andere Typ sind ungültig,
   wie bei `gate_socket`). Der Einschluss bindet es nur lesend an `/run/werkbank/mcp.sock` (`einschluss::GAST_MCP_SOCKET`), vor dem
   lesenden Ende von `/run`. Kein anderer Pfad des Hub-Ordners kommt hinein. Die Quelle wird wie die anderen Sockets geprüft: normal,
   kein Geheimnisteil, nicht in einem eingebundenen Ordner, nicht gleich einem anderen Socket, vor dem Start ein Socket.
4. **Harness.** Jede MCP-Datei bekommt genau einen weiteren Server `werkbank` mit dem Programm `werkbank-mcp-shim` ohne Argumente
   (`harness::mit_werkbank`): `claude` `wb-mcp.json` und `copilot` `wb-mcp.json` in `mcpServers`, `pi` `mcp.json` in `mcpServers` mit
   `exposure` `direct`, `opencode` in `mcp` (`type` `local`, `enabled`). Die verwalteten Einstellungen von `claude` und `copilot` lassen
   in `allowedMcpServers` seinen Befehl neben dem der Suche zu. Der Eintrag der Suche bleibt unverändert. Fehlt im Text genau eine
   Stelle für den Eintrag, endet der Start mit `lauf.intern` (das ist ein Fehler im Bau, keine Lage des Betriebs).
5. **Gate.** Ob ein Werkzeug `werkbank` aufgerufen werden darf, entscheidet weiter das Gate (Vertrag `gate`). Dessen feste Vorgabe kennt
   nur den eigenen Server der Suche; ohne Regel für `werkbank` weist es dessen Werkzeuge ab (fail closed). Die Regel gehört nicht zu
   diesem Nachtrag (OPEN unten).
6. **Fälle.** `step_1_takes_the_socket_of_the_hub_only_right_before_the_start_file` und
   `the_hub_is_one_more_mcp_entry_werkbank_at_every_harness` (`crates/lauf/src/ablauf/tests.rs`);
   `the_socket_of_the_hub_stands_at_its_guest_path_only_with_the_field` (`crates/einschluss/src/profil/tests.rs`);
   `the_socket_of_the_hub_is_missing_without_a_hub_and_a_path_with_it` (`crates/einschluss/src/eingabe/tests.rs`).
7. **Offen.** Die Regel des Gate für die Werkzeuge `werkbank` je Harness (bei `pi` kennt die Regeldatei keinen Server, Vertrag `gate`,
   Abschnitt 5.2). Ein Lauf mit echtem Harness im Einschluss und echtem Hub unter systemd ist nicht gemessen.

## Prüfbarkeit der Fälle

`pruefen.py` prüft heute: Jede Datei in `faelle/` hat ein Gegenstück in `erwartet/`; Größe und JSON-Lesen (BOM,
doppelter Schlüssel, UTF-8) stimmen mit dem erwarteten Code; das Schema nimmt jeden gültigen Fall in seiner Form an
und lehnt jeden Fall der Stufen 3 bis 12 ab. Nicht von `pruefen.py`, sondern von den Läufern der Crates `start` (`tests/faelle.rs`) und `lauf` (`tests/faelle.rs`, nur Prüfbau unter Linux) geprüft werden: Stufen 13 bis 17 (Harness-Tabelle und
Einstellungsdatei), die Reihenfolge der Stufen, `1.0` gegen `1`, die Pfadgrenze in Byte statt Zeichen und alle
`aufruf`-Fälle, darunter die Startform je Harness, der Modellweg, die Netzgrenze E5, E4 und die Ordnermarke E6 mit
Gegenproben und
Mutanten (die Mutanten-Fälle führt der Läufer noch nicht aus, OPEN 18). In einem `aufruf`-Fall fehlt `lage.modellweg`, wenn der Modellweg bereit meldet (`"stumm"`: keine Zeile binnen
10 s, `"fehlt"`: der Start scheitert), und `lage.mutant`, wenn der Aufbau richtig ist.

```sh
python3 -I rust/spec/start/bau-faelle.py            # Fälle neu erzeugen
<python mit jsonschema> -I rust/spec/start/pruefen.py  # Exit 0 bei 0 Fehlern; ohne jsonschema Exit 2 (bewusst ohne Schema: --ohne-schema)
```

### Testvoraussetzung der echten Einschluss-Läufe (Nachtrag 18.12.2026, Entscheid des Orchestrators)

Die Fälle mit echtem `bwrap` oder echtem `unshare` (Crates `lauf` und `einschluss`, Linux) brauchen einen Nutzer-Namensraum mit
Rechten. Unter Ubuntu ab 24.04 mit `kernel.apparmor_restrict_unprivileged_userns=1` darf ein Programm ohne Profil ihn nicht anlegen;
ohne Vorprüfung scheiterte der Fall dann mit einem Fehler, der wie ein Befund des Produkts aussieht.

- **Probe.** Jedes Crate mit solchen Fällen hat den Helfer `userns_voraussetzung()` (in `lauf` und `einschluss` als Kopie mit gleichem
  Text, kein gemeinsames Crate; dazu `userns_voraussetzung_unshare()` für Fälle, die `unshare` selbst rufen). Er probt genau den Weg
  des Falls, einmal je Testprozess (`std::sync::OnceLock`): `bwrap --unshare-user --ro-bind / / true` für die Fälle mit `bwrap`,
  `unshare -Ur true` für die Fälle mit `unshare`. Der Helfer steht am Anfang jedes Falls, der den Weg wirklich geht, nicht in Fällen,
  die vor dem Namensraum enden (Ablehnungen von Aufruf und Eingabe, Fälle mit der Attrappe von `bwrap`).
- **Fehlt die Voraussetzung:** Der Fall endet mit `panic` (rot), nie grün und nie übersprungen. Erste Zeile genau
  `userns prerequisite missing: <probe> failed: <stderr, eine Zeile, höchstens 200 Zeichen>`; zweite Zeile genau
  `on Ubuntu with AppArmor (kernel.apparmor_restrict_unprivileged_userns=1) load the test profile with rust/tools/userns-testprofil.sh laden (as root) or allow user namespaces for the test runner; this is not a finding of the product`.
  Es gibt keine Umgebungsvariable zum Überspringen. Ein fehlendes Programm (`bwrap`, `unshare`) zeigt sich in der ersten Zeile als
  Fehler des Starts, die Sperre als Fehlertext des Kernels.
- **Dieselbe Regel wie zuvor.** Die Läufe von `lauf` und `git_ordner` waren schon rot statt übersprungen (`assert!` auf die Probe,
  fehlendes Programm ist rot). Neu ist die feste Meldung, und sie gilt auch für die übrigen Läufe von `einschluss`. Zwei Unit-Fälle in `crates/einschluss/src/profil/tests.rs` gaben bei
  fehlendem Namensraum nur eine Zeile aus und endeten grün; sie enden jetzt rot mit der Meldung. alt: „the test says so and stops“.
- **Das Gate.** `./gates.sh test` probt unter Linux einmal vor allen Tests `unshare -Ur true`; scheitert es, endet es mit Exit 127,
  derselben ersten und zweiten Zeile, einer dritten Zeile `kernel.apparmor_restrict_unprivileged_userns: <Wert>` (`unbekannt`, wenn
  `/proc/sys/kernel/apparmor_restrict_unprivileged_userns` nicht lesbar ist) und ohne einen Test zu starten. Unter macOS und Windows
  keine Probe. Die Helfer der Crates bleiben der zweite Riegel für Einzelläufe.
- **Node (Fall `tests/marke_kanal.rs`).** Der Fall löst `node` einmal aus dem `PATH` des Testprozesses auf (ausführbar, alle Links
  aufgelöst) und schreibt diesen absoluten Pfad in die Attrappe von `pi` und in die Aufrufe von node; ein fester Pfad `/usr/bin/node`
  gilt nicht mehr. Der Einschluss bindet vom Host nur `/usr` (und die Dateien des Systemteils); die echte Datei von node muss daher unter
  `/usr` liegen, sonst ist sie im Einschluss nicht sichtbar. Eigene erste Zeile, getrennt von der Meldung des Namensraums:
  `node prerequisite missing: no executable node in PATH`; liegt die echte Datei außerhalb von `/usr`, nennt die erste Zeile den
  Pfad und die zweite sagt, dass ein node unter `/usr` nötig ist. Das Produkt bekommt keine Auflösung zur Laufzeit.
  alt: Der Fall setzte `/usr/bin/node` voraus.

## OPEN
49. **pi unter Windows: Ladebeleg der Hülle und Gespräch (10.12.2026).** (a) Unter Windows gibt es keinen Vorlauf: Ein zweiter
    Start über den Starter bräuchte ein zweites `lauf_start`, und die Plattform nimmt nur die Sitzung des Dienstes an. Dafür
    gibt es den Ladebeleg im selben Lauf (Schritt 8, Punkt 7). Er ist mit Attrappen geprüft; die Messung mit echtem pi steht aus
    (Fall: `jiti` umbenannt, Ende mit 69 nach der Frist; Gegenprobe: ohne Warten startet pi ohne Gate). alt: „Geplant ist eine
    Prüfung im selben Lauf … Bis dahin ist der Fall offen.“ Grenzen, hergeleitet: Eine zweite Sitzung desselben Projekts teilt
    die AppContainer-SID und den Ordner `Temp`. Den Prozess des Agenten öffnet sie nicht, denn seine Sicherheitsbeschreibung nennt
    keine AppContainer-SID (`crates/dienst/src/sys/windows.rs`, `agent_sddl`); der Wert steht seit dem 15.12.2026 in keiner
    Umgebung mehr, und der Vorlader liest und schließt den Kanal, bevor pi ein Kind starten kann (Nachtrag `marke-kanal.md`). alt:
    „den Wert lesen könnte sie nur in einem Kind von pi, das vor dem Laden der Hülle entsteht und die Umgebung erbt. Ob pi vor den
    Erweiterungen ein Kind startet, ist offen.“ Die
    Hülle am Laden hindern kann sie nicht, denn der Produktordner ist nur lesbar. Bun liest beim Start Dateien aus dem
    Arbeitsordner und dem Heim (`bunfig.toml`, `.env*`); ein Preload dort liefe vor pi und könnte die Marke selbst legen. Das
    Gegenmittel steht in Schritt 8 (Punkt 8, „Bun liest nichts aus Arbeitsordner und Heim“); seine Wirkung misst der VM-Block.
    alt: „… steht in Schritt 8 (Absatz …), sobald es gemessen ist.“ (b) Gebaut
    (Nachtrag 15.12.2026, Absatz „Fortsetzen unter Windows“). alt: „Das
    Gespräch hat unter Windows keinen Ort; pi startet mit `--no-session`. Ein späterer Bau legt es nach `gespraeche\<sitzung>\zustand`
    (`PI_CODING_AGENT_SESSION_DIR`) und gibt der Sitzungsoption ihren Ort.“
48. **opencode unter Windows: zwei gleichzeitige Starts desselben Projekts (09.12.2026; hergeleitet, nicht gemessen).** Die Prüfung
    von `<Ordner des Containers>\.opencode` in Schritt 8 (Abschnitt `opencode`, „Unter Windows“) schließt den Weg von einem Start zum
    nächsten. Laufen zwei Starts desselben Projekts zugleich, kann der Agent von Start A die Datei zwischen der Prüfung von Start B
    und dem Lesen durch opencode in B anlegen; dann ersetzt sein Server `such-mcp` in B. A hat dieselbe SID und denselben Ordner wie
    B (Vertrag `such-socket/windows`, Abschnitt 3, Punkt 1) und gewinnt so kein neues Recht, nur ein kurzes Fenster. Ein Ordner
    ohne Schreibrecht hilft nicht (Grenze 3 dort). Entscheid des Orchestrators, 09.12.2026: so hinnehmen und hier führen.
46. **Schritt 4b: offene Grenzen (28.11.2026).** (a) `reasoning` ohne `--worker`: Beim Start des Menschen misst „Lauf starten“ nichts,
    die Anbieter-Datei bleibt ohne `reasoning`, und ein `--thinking` über `off` bleibt dort ohne Wirkung (Vertrag `modellwahl`, Abschnitt
    8). Ob der Dienst dafür die Messung oder ein Merkmal mitgibt, entscheidet das Projekt nach dem Pilot; bis dahin bleibt es so
    (Entscheid des Orchestrators, 03.12.2026). alt: „Ob der Dienst dafür die Messung oder ein Merkmal mitgibt, ist eine Entscheidung des Betreibers.“ (b) Geschlossen am 29.11.2026 (Entscheid des
    Orchestrators): Antwortet ein lokaler Server auf `GET /models` ohne Schlüssel mit 401 oder 403, fragt Schritt 4b genau einmal neu, mit
    dem Schlüssel der Route aus derselben Datei, die Schritt 7a dem Modellweg gibt, mit derselben Regel und im selben Kopf (Vertrag
    `modellwahl`, Abschnitt 3, „Schlüssel der Route“). Ohne Eintrag, mit ungültiger Datei oder falschem Schlüssel endet ein Worker weiter
    mit `lauf.modellwahl_nicht_geprueft`. Der Schlüssel erscheint nie in Liste, Journal oder Fehlertext. alt: „(b) Ein lokaler Server, der
    für `GET /models` einen Schlüssel verlangt, antwortet ohne Schlüssel nicht mit 200; ein Worker endet dann mit
    `lauf.modellwahl_nicht_geprueft`. Der Leser sendet bewusst keinen Schlüssel.“ (c) Ein Ziel mit `https` ist gebaut (Truststore des
    Systems), aber nur der Fehlweg ist gemessen. (d) Die Auflösung eines Namens hat keine eigene Frist; ein Ziel `127.0.0.1` löst ohne
    Abfrage auf. (e) Ein Worker mit `claude` endet immer mit `lauf.modellwahl_nicht_geprueft`, denn `claude` hat keine Liste.
2. **Eigentümer des Socket-Ordners.** Vertrag 4 (Stand vom 20.11.2026) sagt, der Ordner „gehört nicht der Kennung des
   Agenten“. In Fassung 1 haben Programm, Such-Prozess und Agent dieselbe Kennung; der Ordner gehört ihr zwangsläufig.
   Ihn schützt dann allein, dass er außerhalb des Einschlusses liegt und nie eingebunden wird. Der Satz in Vertrag 4
   gilt erst mit eigener Kennung. Vault sollte ihn entsprechend einschränken.
4. **Aufräumen durch den Kern-Dienst.** Die Prüfung gegen eine wiederverwendete PID (etwa über die Startzeit des
   Prozesses) legt das Projekt mit der Umsetzung fest.
5. **Pfade unter Windows** (Variante B Windows) folgen in einer späteren Fassung; Fassung 1 kennt nur absolute
   POSIX-Pfade.
   Nachtrag 30.11.2026: Unter Windows gilt für `arbeitsordner` die Regel für Windows-Pfade des Vertrags
   `rust/spec/windows-einschluss` (Abschnitt „Windows-Pfad in der Startdatei“, Regel „Windows-Pfad“ unter „Einschlussdatei“);
   ein POSIX-Pfad unter Windows und ein Windows-Pfad unter Linux oder macOS ergeben `start.ordner_ungueltig` (Stufe 11). Gebaut
   in `rust/crates/start/src/lesen.rs` (`Pfadform`, Zeile 67; die Regel wählt nur das Zielsystem, die Funktionen
   `lesen_anfrage_nach` und `lesen_datei_nach` nehmen sie als Eingabe, beide Richtungen sind auf jedem System geprüft in
   `rust/crates/start/tests/pfadform.rs`). Die Regel selbst steht an einer Stelle:
   `rust/crates/winpfad/src/lib.rs` (alt: die Datei `windows_pfad.rs` im Modul `konfig_windows` des Crates `einschluss`, seit dem Nachtrag 30.11.2026 entfernt). Unter Linux und macOS ändert sich nichts. Das Feld `ordner` von
   `marker` behält die POSIX-Regel; für Windows ist es nicht geregelt. alt: „Fassung 1 kennt nur absolute POSIX-Pfade.“
6. **Grenzen.** 4096 Byte sind gesetzt. Die Zeichenregel von `modell` ist gegen 47 echte Namen gemessen (siehe
   „Startform“); die Länge 128 ist nicht ausgereizt, der längste gemessene Name hat 34 Zeichen.
7. **Startform von copilot.** Option (a) ist entschieden. Die Optionen und die Umgebung folgen der Messung zum
   Token der Copilot CLI mit 1.0.88. Ein echter Lauf mit Konto fehlt noch; er zeigt, ob die CLI die Sperre der Telemetrie
   verträgt und ob WebSocket nötig ist. `--disable-client-telemetry` nennt `copilot --help` in 1.0.113 auf dem
   Entwicklungsrechner; ob 1.0.88 die Option kennt, ist nicht gemessen.
8. **Anbieter-Definition von pi.** Form aus einer vorhandenen Konfiguration gelesen, Start damit nicht gemessen. Ob pi
   ohne Schlüssel startet und `PI_OFFLINE=1` jeden Netzversuch beim Start unterlässt, misst der Bau.
9. **Vertrag 8 „Modellweg“: überholt.** Die Betriebsart `kopf-einsetzen` ist unter Linux gebaut (`rust/crates/modellweg/src/betriebsart.rs`), das Programm übergibt Zielliste und CA (`ablauf.rs:772-779`). Weicht Vertrag 8 ab, gilt er.
10. **Gastpunkte 11434 und 8402.** `11434` (lokal) hat das Projekt vorgegeben; `8402` (Cloud) legt dieser Vertrag
    fest. Ändert das Projekt sie im Bau, ändern sich nur die Absätze und die Fälle.
11. **Proxy der Organisation.** Verlangt das Firmennetz einen Proxy, schaltet ihn der Modellweg außerhalb hinter sich;
    der Agent sieht ihn nicht.
14. **Senken auf eine nicht niedrigere Klasse.** Der Vertrag 5 verlangt in `ordnermarke.gesenkt` eine Klasse, die nicht
    `null` und ungleich der alten ist. Dieser Vertrag lehnt darum `senken` auf dieselbe oder eine höhere Klasse mit
    `ordnermarke.aufruf` (64) ab und schreibt keine Zeile. Das ist eine Entscheidung des Baus dieses Vertrags, nicht
    des Betreibers; sie ist leicht zu ändern, falls ein Anheben gewollt ist. **Bis nach dem Pilot so lassen (Entscheid des Orchestrators, 03.12.2026).**
16. **Rückfall `128 + n` ohne Fall.** Für SIGILL, SIGFPE und SIGSEGV endet das Programm mit dem Code `128 + n`
    (`rust/crates/lauf/src/uebergabe.rs:376`, `pub fn enden`; der Ausgang `128 + s` steht auf `:383`); kein Fall prüft diesen Weg, zwei Mutanten dort (`-`, `*`) bleiben
    unentdeckt.
17. **Weiterreichen unter dem Profil.** Dass SIGHUP und SIGTERM des Programms den Starter unter seinem AppArmor-Profil
    erreichen, belegt im Lieferbau nur die Positivkontrolle der Messung vom 22.11.2026 (SIGTERM an `werkbank-lauf`,
    Ende durch Signal 15, keine Reste); einzeln nachgestellt ist es nicht (Abschnitt „Elternprozess des Starters“).

18. **Mutanten-Fälle werden noch nicht ausgeführt (Entscheid des Betreibers, 23.11.2026, B10).** `rust/crates/lauf/tests/faelle.rs` (`AUSGELASSEN`) lässt alle 26 Fälle `*-mutant-*` aus, ebenso `aufruf-starter-*`, `aufruf-marker-ordner-fremd` und `aufruf-konfig-kaputt-eigentuemer-fremd`. Entscheid: Die Mutanten-Fälle werden ausgeführt; den Läufercode bringt ein späterer Code-Antrag. Bis dahin gilt der Satz „jeder muss die Prüfung rot machen“ als noch nicht geprüft. Für `aufruf-starter-*` gilt: nur in der Wegwerf-VM gemessen, im Prüfbau nicht.
19. **Offene Zeilen der Dateitabelle (B15): geschlossen (Entscheid des Orchestrators, 03.12.2026).** Je Befund steht ein Entscheidungssatz im Abschnitt „Befunde“: 2 der Läufer räumt die Zähldateien, 3 bleibt bis nach dem Pilot offen, 4 gebaut am 03.12.2026, 5 vor dem Pilot im Kern-Dienst. alt: „Befunde 2 bis 5 haben weder Fall noch Entscheidungssatz (Regel: „Vor M1 …“). Der Entscheid des Betreibers, 23.11.2026, nennt nur die Mutanten-Fälle; ob er Befunde 2 bis 5 deckt, ist nicht gesagt. Eine Entscheidung je Befund fehlt.“
20. **Außentest-Entwürfe, nicht gebaut.** Sie brauchen neue `lage`-Schlüssel und Läufercode in `rust/crates/lauf/tests/faelle.rs`; ein Fall dafür liegt nicht in `faelle/`. Die Fälle sind aus dem Code hergeleitet, nicht gemessen. `<…>` steht für Platzhalter wie in den bestehenden Fällen, Pfade in der Form `/srv/beispiel/…`.
    - E1b, E2 und E3b sind seit dem 03.12.2026 gebaute Fälle (Entscheid des Orchestrators) mit den `lage`-Schlüsseln `einstellungen_art: ordner` und `konfig_ohne_schluessel` (Läufer in `rust/crates/lauf/tests/faelle.rs`): `aufruf-einst-ordner` (die Einstellungsdatei ist ein Ordner; erwartet wie `aufruf-einst-unlesbar`), `aufruf-lokal-ohne-schluesseldatei` (lokale Route, Harness `pi`, ohne Eintrag `lokal-beispiel` in `schluessel`; Exit 69, `lauf.modellweg_fehlt`, Suche gestartet und beendet, Modellweg nicht gestartet) und `aufruf-cloud-ohne-schluesseldatei-gebunden` (Cloud-Route mit gebundenem Ziel, Harness `copilot`, ohne Eintrag `cloud-beispiel`; dazu keine Zielliste, weder `ca.key` noch `ca.crt`). alt: drei Entwürfe E1b, E2 und E3b in dieser Liste.
    - E3 `aufruf-einschluss-verteilung-unbekannt`: wie `aufruf-gueltig-copilot`, neu `verteilung: unbekannt`; erwartet Exit 69, `lauf.einschluss_fehlt`, Suche nicht gestartet. Variante mit neu `geerbter_deskriptor: 7` und gleicher Erwartung (als Rust-Test `an_inherited_descriptor_ends_the_start_at_step_6` schon belegt).
    - E5 `aufruf-marke-sperre-frist`: neu `sperre_gehalten_s: 6` (ein fremder Prozess hält `flock` auf `ordnermarken.lock` länger als 5 s); erwartet Exit 78, `lauf.ordner_marke_kaputt`, Suche nicht gestartet, Marken unverändert. Der Fall dauert über 5 s.
    - E6 `aufruf-marke-liste-voll`: 4096 Marken (`/srv/beispiel/m-0000` bis `m-4095`, je eigene Kennung), Start im unverwandten Ordner; erwartet Exit 78, `lauf.ordner_marke_kaputt`, Marken unverändert. Gegenstück `aufruf-marke-liste-voll-bestehender-ordner`: Start in `/srv/beispiel/m-0001`; erwartet gültiger Start, Liste unverändert (`marke.rs:217-231`). Als Datei wäre ein Fall mit 4096 Einträgen über 1 MB groß; darum ein Schlüssel, der die Liste im Läufer erzeugt.
    - E7 entfällt seit dem 15.12.2026: `claude` hat einen Ausgang (Abschnitt „Konfigurationsorte von claude“). alt: E7 `aufruf-claude-cloud-ohne-ausgang`: wie `aufruf-gueltig-cloud`; erwartet `exec: claude`, `cloud` und `lokal_weiter` der Beschreibung `null`, weder `HTTPS_PROXY` noch `COPILOT_GITHUB_TOKEN` in der Umgebung, kein `ca-bundle.pem`.
    - E8 `aufruf-macos-einschluss-fehlt`: gültiger lokaler Start, neu `plattform: macos`; erwartet Exit 69, `lauf.einschluss_fehlt`, Suche nicht gestartet, Marke des Ordners danach geschrieben. Braucht einen Läufer unter macOS.
21. **Kommentare im Code, nicht Verhalten.** `rust/crates/lauf/src/fehler.rs:9` („Step 1: not exactly one argument“, seit `--meldung` unvollständig), `:45` („Step 6 and 8“; der Fehler kommt auch aus Schritt 7a und unter einem fremden System aus `halten`), `:72` („Step 8: the `exec` failed“; auch Quelle 1 in `beschreibung_bauen`), `ablauf.rs:793-795` („becomes the starter and then the harness“, seit 21.11. veraltet). Dieser Schritt ändert keinen Code.
22. **Gleiche Grenze in Vertrag `dienst`.** `rust/spec/dienst/VERTRAG.md:832` (Punkt 6a) nennt wie dieser Vertrag nur SIGKILL (Review B2 vom 23.11.). Der Text gehört zum Vertrag `dienst`; dieser Vertrag ändert ihn nicht.
23. **Vorhandene Zähldatei (B11, Rest).** Ein Lauf mit gleicher Kennung überschreibt die alte Zähldatei still (Befund 2 der Dateitabelle); niemand räumt sie. Ob eine vorhandene Zähldatei den Start scheitern lassen soll, ist nicht entschieden. **Bis nach dem Pilot so lassen (Entscheid des Orchestrators, 03.12.2026).** Die Zähldatei gibt es nur im Probelauf.
24. **Anker unter bubblewrap 0.11.1 (Ubuntu 26.04).** Der Anker (`ANKER_SKRIPT`, `rust/crates/einschluss/src/profil.rs`) wartet, bis PID 1 im Einschluss in `do_wait` schläft, weil `bwrap` 0.12.0 das Todessignal von PID 1 kurz davor setzt. Auf Ubuntu 26.04 ist `bwrap` 0.11.1 geliefert. Dort sind die Prüfung der Lebensleine und ihre Fälle gemessen (25.11.2026), der Fall des Aufbaufensters (Starter stirbt vor dem Todessignal von PID 1) nur auf dem Linux-Baurechner mit 0.12.0. Ob 0.11.1 das Todessignal ebenfalls vor `do_wait` setzt, wird vor Schritt II auf Ubuntu 26.04 gemessen (Projektentscheid, 25.11.2026). **Gemessen am 26.11.2026, Ergebnis ja.** Gemessen wurde auf Ubuntu 26.04.1 mit dem Paket `bubblewrap 0.11.1-1ubuntu0.3`, unter `strace -f`, mit `--unshare-pid --die-with-parent`, einmal mit einem schlichten Programm und einmal mit dem echten Anker. In 6 von 6 Läufen setzt PID 1 `prctl(PR_SET_PDEATHSIG, SIGKILL)` nach dem `clone` des Programms. Das geschieht 9 bis 26 µs vor dem ersten `wait4(-1, …)`. 0.12.0 zeigt auf dem Linux-Baurechner dieselbe Reihenfolge, ebenfalls 6 von 6. Die Fälle `aufbaufenster_*` (zwei) und `elternbindung_*` bestehen mit dem echten `bwrap` 0.11.1, je ein Lauf ohne Last. Offen bleibt zweierlei. Ob der Wartefall unter Last auf 0.11.1 ähnlich oft auftritt wie auf 0.12.0 (10 von 480), ist nicht gemessen. Ein Test mit einem Starter, der genau zwischen den beiden Aufrufen stirbt, fehlt.

26. **Effort im echten Start (Nachtrag 26.11.2026).** Die Optionen `--effort`, `--reasoning-effort` und `--thinking` sind nur aus
    `--help` gelesen (claude 2.1.332, copilot 1.0.116, pi 1.6.1). Ein Start damit im Einschluss ist nicht gemessen; ebenso nicht, ob
    copilot einen Wert ablehnt, den das Modell nicht trägt. Empfehlung: Der Bau von `lauf` misst je Harness einen Start mit Effort.
31. **Fortsetzen mit Konto (Nachtrag 27.11.2026, Rest von OPEN 28).** Ohne Konto sind nicht gemessen: bei copilot 1.0.116 das
    Fortsetzen einer Sitzung mit mindestens einem Zug, auch nach dem Umbenennen von `gespraeche/<alt>`; bei allen drei ein echter
    Modellaufruf; der Start im Einschluss mit dem eingebundenen Zustandsordner; claude 2.1.332 im Pseudoterminal mit unbekannter Kennung
    (nach 20 s kein Bild, keine Datei). Empfehlung: Der Bau von `lauf` misst je Harness ein Fortsetzen im Einschluss mit Konto.
33. **Schlüssel `gespraeche` im Paket und im Kern-Dienst (27.11.2026).** `lauf.json` braucht den Pflichtschlüssel `gespraeche` mit dem
    Wert `/var/lib/werkbank/<nutzer>/gespraeche` (Abschnitt „Eigene Konfiguration“). Ohne ihn endet jeder Start mit
    `lauf.konfig_kaputt`. Das Paket schreibt ihn noch nicht (`rust/paket/`), und der Kern-Dienst kennt den Ort für das Räumen noch
    nicht (Vorschlag `lauf.gespraeche` in `kern.json`). Beides gehört anderen Verträgen.
35. **Dienst und `gespraeche/` (27.11.2026, vor dem Merge zu klären).** Der Dienst muss `gespraeche/s-<n>` in die Tabelle von DI12
    Punkt 15 aufnehmen: Ein Eintrag dieses Namens belegt die Nummer (`lstat`, jeder Eintrag belegt, nur `NotFound` gibt frei), und er
    entfernt dort nichts außer beim Löschen der Sitzung. Dafür braucht er den Ort (`lauf.gespraeche` in `kern.json`, OPEN 33). Ohne das
    endet nach einem Neustart des Dienstes jeder Start einer früher vergebenen Nummer mit `lauf.sitzung_belegt` (Absatz „Ablage des
    Gesprächs“, Berichtigung). Der Kreuztest räumt `gespraeche/` darum bis dahin zwischen den beiden Läufen des Dienstes.

36. **Gedächtnis von claude am Gesprächsort (27.11.2026, gemessen).** claude 2.1.332 liest beim Start
    `.claude/projects/<projekt-name>/memory/MEMORY.md` und prüft `memory/proposals`. Der Ordner liegt unter dem Gesprächsort und geht
    darum mit dem Gespräch in die fortgesetzte Sitzung über. Er ist keine Einstellung im Sinn des Entscheids (Hooks, Umgebung, Modell,
    Endpunkt, MCP-Server); hergeleitet, nicht gemessen: Sein Inhalt wird zu Anweisungen an das Modell in der späteren Sitzung desselben
    Arbeitsordners. Ob der Gesprächsort von claude enger werden soll (etwa nur `<projekt-name>/<U>.jsonl` und `<projekt-name>/<U>/`),
    entscheidet das Projekt. Empfehlung: so lassen, denn ein fortgesetztes Gespräch soll sein Gedächtnis behalten, und der Ordner wirkt
    nur auf das Modell, nicht auf den Harness. **Bis nach dem Pilot so lassen (Entscheid des Orchestrators, 03.12.2026).** claude gehört nicht zum Pilot (Entscheid vom 27.11.2026).
37. **Pfade von copilot mit Anmeldung (27.11.2026).** Ohne Konto endet copilot 1.0.116 vor dem ersten Zug. Die Liste der Pfade, die
    copilot beim Start liest, ist darum nur bis dahin gemessen (Abschnitt „Gespräch und Einstellungen im Zustandsordner“). Für den Weg
    der Bindung ist die Liste nicht tragend: Außer `session-state` gelangt nichts in die nächste Sitzung. Empfehlung: Der erste Start
    mit dem Erststart-Profil misst die Dateiliste unter `.copilot` vor und nach einem Zug.

27. **Name in der Startdatei.** `lauf` braucht den Namen nicht. Er steht in der Datei, damit Dienst und Liste der Sitzungen (L5) eine
    Quelle haben. Empfehlung: so lassen; der Dienst führt den Namen beim Umbenennen (L3) selbst weiter. **Bis nach dem Pilot so lassen (Entscheid des Orchestrators, 03.12.2026).**

38. **Fortsetzen von opencode (27.11.2026).** opencode 1.19.5 nimmt keine Kennung von außen; `--continue` legt still neu an. Gemessen
    ist ein Umweg: `opencode import` legt eine Sitzung mit einer gewählten Kennung an (`ses_` und 26 Zeichen), und `--session` setzt
    sie fort. Ein Fortsetzen damit müsste „Lauf starten“ vor dem Start eine Sitzung importieren, etwa in einem kleinen Einschluss wie
    beim Vorentpacken der Copilot CLI. Bis zu einem Entscheid endet das Fortsetzen mit `lauf.fortsetzung_unmoeglich`. Das Gespräch
    bleibt in `gespraeche/<sitzung>/zustand`. **Bis nach dem Pilot so lassen (Entscheid des Orchestrators, 03.12.2026).**
39. **Zweite Routenart für opencode (27.11.2026).** Gemessen geht opencode über `HTTPS_PROXY` und `NODE_EXTRA_CA_CERTS` an ein Cloud-Ziel;
    der Schlüssel bleibt draußen. Es versucht dabei auch `CONNECT registry.npmjs.org:443`. Gebaut ist nur die lokale Route. **Bis nach dem Pilot so lassen (Entscheid des Orchestrators, 03.12.2026).**
    Im Pilot hat opencode nur die lokale Route. alt: „eine zweite Routenart entscheidet der Betreiber.“
40. **Suche für opencode: geschlossen (Entscheid des Orchestrators, 08.12.2026).** Die Konfigurationsdatei nennt die Suche der Sitzung
    als einzigen MCP-Server `such-mcp` (Punkt **opencode** im Abschnitt „Startform“), und `<heim>/.opencode` ist nur lesend,
    damit kein zweiter Server mit diesem Namen den von `lauf` ersetzt. Unter Windows fehlt der Eintrag noch. alt (27.11.2026): „Die
    Konfigurationsdatei nennt keinen MCP-Server; die Suche der Sitzung (Vertrag 4) erreicht opencode darum nicht, wie bei `pi`.“
41. **Rückfall `none` bei einer Grenze ohne `none` (28.11.2026; Lesart bestätigt, Entscheid des Orchestrators, 03.12.2026).** Der Entscheid des Orchestrators vom 28.11.2026
    prüft auch den eingesetzten Effort. Umgesetzt ist: Der Rückfall `none` von `copilot` ist gültig, solange kein Effort wählbar ist,
    und sonst nur, wenn die Grenze `none` erlaubt (Abschnitt „Effort immer ausdrücklich“). Die wörtliche Lesart (der Rückfall auch ohne
    Block mit `start.effort_grenze`) hätte jeden Start von `copilot` ohne Block `effort` beendet, auch in Fassung 1. Es gilt die
    gebaute Lesart: Der Rückfall `none` ist gültig, solange kein Effort wählbar ist (Entscheid des Orchestrators, 03.12.2026). alt: „Die Wahl zwischen beiden Lesarten
    steht beim Betreiber.“
43. **Zeile `lauf.harness` im Prüfer: geschlossen (Entscheid des Orchestrators, 03.12.2026).** `kette pruefe` und
    `kette pruefe-quelle` prüfen die geschlossene Form (Vertrag 5, Abschnitt 6.9); eine abweichende Zeile ist `form_falsch`, und
    `anhaengen_zeile` lehnt sie ab. Die Worttabelle der Ansicht (`rust/crates/ansicht/src/woerter.rs`) nennt `lauf.protokoll`
    „Protokollzeile nicht schreibbar“. Alt (28.11.2026): `kette pruefe` prüfte die Zeile nur als Kettenglied der Fassung 2; Bau im
    Crate `formate` und Wort lagen außerhalb dieses Schritts.
45. **copilot im echten Einschluss (27.11.2026).** Ohne Konto erreicht copilot keinen Zug (OPEN 37). Der Weg des Agenten ist für
    copilot darum nicht mit einem Zug des echten Harness gemessen, sondern hergeleitet: Einschluss, Profil und Bindung des Sockets sind
    für alle Harnesses gleich, und copilot hat ein eigenes Shell-Werkzeug. Empfehlung: Der erste Start mit dem Erststart-Profil
    misst eine Anforderung über die Shell von copilot.

50. **Arbeitsordner vor `PATH` beim Suchen von `rg` unter Windows (10.12.2026, nicht gemessen).** „Lauf starten“ setzt
    `<Produktordner>\lib\rg` vorn in `PATH` (Absatz „Suchprogramm rg unter Windows“). Sucht Bun (für pi) oder opencode ein Programm mit
    bloßem Namen zuerst im aktuellen Ordner, wie `CreateProcess` es ohne `NoDefaultCurrentDirectoryInExePath` tut, fände der Harness
    eine Datei `rg.exe` im Arbeitsordner vor der gelieferten. Den Arbeitsordner kann der Agent schreiben. Zu messen im Container: pi
    und opencode mit einer Datei `rg.exe` im Arbeitsordner. Hergeleitete Abhilfe, falls ja: `NoDefaultCurrentDirectoryInExePath=1` in
    der Umgebung des Agenten, sofern die Laufzeiten die Variable beachten.
51. **Mindestfassung der Node von pi: Vorschlag, Entscheid offen (10.12.2026).** Der Abschnitt „Mindestfassung der Node von pi“ ist
    ein Vorschlag und gebaut. Zu entscheiden: (a) nur die zwei Warnzeilen auf stderr,
    keine Zeile für „nicht ermittelt“ und „Linie unbekannt“; (b) keine Zeile, wenn die Datei fehlt; (c) die Statusdatei von dpkg statt
    `dpkg-query`; (d) die Node als erste ausführbare `node` entlang `path` von `lauf.json`, nicht die Node der Suche von `postinst`
    (`LK_PI_NODE`). Bei (d) können beide verschieden sein, wenn copilot und pi verschiedene Nodes haben: `postinst` legt den Ordner der
    Node von copilot vor den von pi in `path`.

53. Überholt am 15.12.2026: Schritt 6g prüft das Repo der Person und baut das eigene Repo des Agenten („Stand des Baus“).
    **Erledigt am 14.12.2026: Schritt 6g ist gebaut** (Abschnitt „Git-Ordner eines verknüpften Worktrees“, Punkte 1, 5 und 6;
    `crates/lauf/src/git_ordner.rs`). Der alte Text: **„Lauf starten“ richtet den Git-Ordner nicht ein (14.12.2026; Annahme T1 des
    Vertrags `export-tor`).** Der Einschluss bindet den
    Git-Ordner, wenn die Beschreibung das Feld `git` trägt (Abschnitt „Git-Ordner eines verknüpften Worktrees“). „Lauf starten“ setzt
    das Feld noch nicht, schreibt `config.worktree` nicht, setzt die Schlüssel der Sitzung nicht, legt `<git>/hooks` und
    `<git>/config.worktree` nicht an und ruft `einrichtung-pruefen` nicht (gemessen: kein Git-Bezug in `crates/lauf/src/`). Fehlerbild:
    Ohne T1 läuft ein Agent ohne Hook, bis der Starter ihn setzt. Agent läuft ohne Hook; die Grenze ist allein der Server (A160).
    Heute sieht der Agent im Einschluss kein Repo, denn der Git-Ordner ist nicht gebunden (`not a git repository`). Ebenso fehlen
    die Prüfung des nackten Ordners (Punkt 1, 69 `lauf.git_nicht_nackt`) und das Anlegen von `info` und `modules` (Punkt 5). Die
    Fälle `aufruf-git-*` lässt der Läufer von `lauf` darum aus. Schließt mit dem Bau der Punkte 1, 5 und 6 des Abschnitts.
54. Nachtrag 15.12.2026: bleibt offen. Der Weg über `credential.helper` in `<git>/config` entfällt mit dem Klon, weil der Einschluss diese Datei dann nicht zeigt (hergeleitet).
    **Erreicht der Agent den Zugang des Halters? (14.12.2026, nicht gemessen).** Zugangsdaten zu Zielrepos hält der Halter (Annahme
    H1 des Vertrags `export-tor`). Fehlerbild: Erreicht der Agent aus dem Einschluss den Zugang des Halters, etwa über einen
    `credential.helper` in `<git>/config`, der den Halter fragt, über dessen Socket oder über eine Datei mit einem Zugang, dann pusht
    er mit `git send-pack` oder aus einem Klon ohne Hook an ein Zielrepo; es hält nur der Server (A160). Hergeleitet: Der Einschluss
    hat kein Netz außer dem Modellweg, und kein Socket des Halters ist gebunden. Zu messen im echten Profil (M-3): welche Sockets und
    Helfer im Einschluss sichtbar sind, und ob ein Push aus dem Einschluss das Zielrepo erreicht.
55. **Geschlossen mit dem Klon (15.12.2026):** Der Agent schreibt nichts mehr in `<git>`. Der alte Text:
    **Weitere Orte im Git-Ordner bleiben schreibbar (14.12.2026; Sperrliste).** Entschieden (Entscheid des Orchestrators,
    14.12.2026, nach der Messung): Es gilt die Sperrliste mit nacktem Git-Ordner (Abschnitt, Punkt 1); `info/` und `modules/` sind
    nur lesend (Punkt 3). Die Zulassliste fiel weg: Sie schloss keinen Angriff auf den Hookpfad mehr, aber 10 von 24 Schritten des
    Normalablaufs schrieben bei rc 0 `Unable to create '<git>/packed-refs.lock'`, und `gc` endete mit rc 128 (gemessen). Schreibbar
    bleiben `remotes/` und `branches/` (nur ein Name, den der Mensch neu eingibt), `packed-refs`, `refs/`, `logs/`, `objects/` und
    `shallow`; dazu OPEN 58. alt: „Schreibbar bleiben `info/`, `remotes/`, `branches/`, `modules/`, `HEAD` des Hauptworktrees,
    `packed-refs`, `refs/`, `logs/`, `objects/` (darin `info/alternates`), `shallow`, `rebase-merge/` und `rebase-apply/` des
    Hauptworktrees. […] (zu entscheiden: Zulassliste ja oder nein).“
56. Nachtrag 15.12.2026: M-1 ist für den eigenen Git-Ordner gemessen (Vertrag `macos-einschluss`). M-2 und M-3 gelten jetzt für ihn; die Fälle nennt die Fallliste.
    **Messungen M-1 bis M-3 (14.12.2026).** M-1: macOS, Seatbelt-Zeilen des Abschnitts im Vertrag `macos-einschluss`. M-2: Windows
    in der Wegwerf-VM, Rechte des Containers am Git-Ordner (Vertrag `windows-einschluss`, W3). M-3: Linux mit dem echten Profil des
    Pakets und echtem Harness: Normalablauf, die Angriffe des Falls `h-git-ordner-gebunden` und OPEN 54.
57. Überholt am 15.12.2026: Der nackte Ordner ist mit dem Klon entfallen. Die Meldungen nennen den gebauten Befehl für Hookpfad und Zustimmung (Punkt 6). Den Ordner stellt er nicht auf die nackte Form um.
    **Einrichtungsschritt für den nackten Ordner (14.12.2026).** Die Meldung von 69 `lauf.git_nicht_nackt` soll den Befehl der
    Einrichtung nennen, der einen Ordner auf die nackte Form mit eigenem Worktree des Menschen umstellt. Der Befehl entsteht beim
    Inhaber des Vertrags `export-tor` und ist im Stand dieses Vertrags noch nicht da. Fehlerbild: Die Meldung nennt einen Befehl,
    den es nicht gibt, oder keinen. Schließt, wenn der Befehl im Stand ist; dann nennt die Meldung ihn wörtlich. Nachtrag
    15.12.2026: Die Meldung von 69 `lauf.mensch_hookpfad_fehlt` nennt die volle Form `wb-export-tor einrichtung-umstellen
    --hookordner <hookordner> --repo <worktree> --hookpfad-setzen` (Auskunft des Inhabers des Vertrags `export-tor`). Dort ist
    der Befehl noch nicht gebaut und nicht getestet; er bleibt darum hier offen.
58. **Geschlossen mit dem Klon (15.12.2026):** Der Agent sieht die Refs der Person nicht und kann sie nicht verschieben (Fall `g-einschluss-nur-objekte`). Der alte Text:
    **Der Agent verschiebt Zweige des Menschen (14.12.2026; gemessen).** Der Agent kann `refs/heads/<zweig>` und `packed-refs`
    des Menschen auf einen eigenen Commit verschieben (gemessen mit `git update-ref refs/heads/main` und einem Eintrag in
    `packed-refs`; Ergebnis der Messung von Sperrliste und Zulassliste, O10 und O14). Fehlerbild: Der Mensch pusht danach, und sein
    Push nimmt die Commits des Agenten mit. Die Grenze ist der Server (A160); den Fall prüft der Inhaber des Vertrags `export-tor`.
    `objects/info/alternates`, `shallow` und die Reflogs unter `<git>/logs/` bleiben schreibbar: offen, nur Unversehrtheit.
59. Überholt am 15.12.2026: Die `config.worktree` des Agenten trägt keinen Hookpfad mehr und ist mit dem Klon entfallen. Include und Hookpfad prüfen „Lauf starten“ und das Tor im Repo der Person.
    **`einrichtung-pruefen` vergleicht die festen Bytes nicht und liest `include.*` nicht als Fehler (14.12.2026).** Das Tor prüft
    heute den Hookordner, `hook.json` und den letzten Wert von `core.hooksPath`. Fehlerbild: Ändert jemand außerhalb des Einschlusses
    `<git>/worktrees/<name>/config.worktree` zwischen dem Rücklesen durch „Lauf starten“ und dem Start, etwa die Zeilen von `[gc]`,
    merkt es keiner, solange `core.hooksPath` stimmt. „Lauf starten“ liest die Bytes zurück und lehnt `include.*` in `<git>/config`
    und `<git>/config.worktree` selbst ab. Schließt, wenn `einrichtung-pruefen` die Datei als Ganzes vergleicht und `include.*`
    ablehnt (Inhaber des Vertrags `export-tor`); dann prüft der Fall `aufruf-git-konfig-include` die Antwort des Tors.
60. **Geschlossen mit dem Klon (15.12.2026):** Die Bindung des Zweigs ist entfallen, und `<basis>` kommt aus dem Repo der Person. Der alte Text:
    **Grenze seit 14.12.2026: Die erste Einrichtung vertraut dem `HEAD`, den sie vorfindet** (Bindung des Zweigs, Abschnitt
    „Git-Ordner eines verknüpften Worktrees“, Punkt 6; Entscheid des Orchestrators, 14.12.2026). Begründung (hergeleitet):
    - Unter „Lauf starten“ kann der Agent `HEAD` vor dem ersten Start nicht setzen, weil er vor dem ersten Start nicht läuft.
    - Ausnahme: Lief in diesem Worktree vorher ein Agent außerhalb von „Lauf starten“, etwa ein anderer Harness oder ein Projekt vor
      dem Schlüssel `ausfuhrtor`, dann kann `HEAD` von ihm stammen. Die erste Einrichtung vertraut dem trotzdem. Die Prüfung auf
      einen Zweig, den ein Worktree des Menschen ausgecheckt hat (69 `lauf.git_zweig_fremd`), gilt auch dann.
    - Heute legt kein Befehl des Produkts den Worktree des Agenten an, auch `einrichtung-umstellen` nicht (Auskunft des Inhabers
      des Vertrags `export-tor`, 14.12.2026).
    - Vorschlag für später: Legt das Produkt den Worktree des Agenten einmal selbst an, etwa als Schritt von „Lauf starten“ oder
      vom Starter, schreibt dieser Schritt `werkbank.<name>.zweig` gleich mit.
    Der Text vom 14.12.2026 vor dem Entscheid: „Teilweise erledigt: Bindung des Zweigs, ein anderer Zweig in `HEAD` endete mit
    69 `lauf.git_zweig_fremd`.“ Der alte Text: **Der Zweig der Sitzung kommt aus einer Datei, die der Agent schreibt
    (14.12.2026).** `HEAD` des Verwaltungsordners liegt im
    schreibbaren `<v>`. Fehlerbild: Der Agent schreibt dort den Namen eines Zweigs des Menschen; beim nächsten Start setzt „Lauf
    starten“ `branch.<zweig>.remote=origin` und `branch.<zweig>.merge=refs/heads/<zweig>` für diesen Zweig, und eine andere
    Verfolgung des Menschen geht still verloren. Der Hook prüft jeden Push des Agenten weiter; den Zweig des Menschen verschieben
    kann der Agent ohnehin (OPEN 58). Vorschlag: Schritt 6g lehnt einen Zweig ab, den ein anderer Worktree ausgecheckt hat, und setzt
    die Verfolgung nur, wo sie fehlt.
61. Überholt am 15.12.2026: „Lauf starten“ ruft `einrichtung-pruefen` einmal für das ganze Repo der Person auf, nicht mehr je Worktree; `menschen_pruefen` gibt es nicht mehr.
    **Prüfung der Worktrees des Menschen nach dem Umbau des Tors (15.12.2026; Entscheid des Orchestrators, 15.12.2026).** Nach dem
    Merge von `einrichtung_pruefen_mensch` ruft `menschen_pruefen` diese Methode auf. Die Umstellung fährt im selben Zug wie der
    Zweig des Tors; bis dahin vergleicht das Tor keine Bytes. `einrichtung_pruefen` behält seine Signatur und wird die strenge
    Prüfung für den Agenten; Schritt 6g ruft es für den Arbeitsordner weiter auf (`crates/lauf/src/git_ordner.rs`). Fehlerbild
    (hergeleitet), falls `menschen_pruefen` nach dem Merge die strenge Prüfung behielte: Die `config.worktree` eines Worktrees des
    Menschen trägt die festen Bytes nicht, und jeder Start endet mit 69 `lauf.mensch_hookpfad_fehlt`.
62. **Geschlossen (15.12.2026), Rest offen: Der Dienst schreibt das Feld `git` und legt den Ordner `<agent>` an.** Gebaut ist der Schreiber (Vertrag `dienst`, „Nachtrag 15.12.2026: Feld `git`
    der Startdatei einer Sitzung“ und „Nachtrag 15.12.2026: Eigener Ordner des Agenten“, `crates/dienst/src/git_feld.rs`). Er schreibt das Feld nur mit dem Schlüssel `ausfuhrtor`, in Fassung 2 und mit
    einem `.git` im gewählten Ordner oder darüber. `repo` ist das Repo der Person, `name` ein Hash über den **gewählten** Ordner und 16 Byte Zufall, neu beim ersten Start eines Agenten und bis zu seinem Lebensende
    in `<lauf.agenten>/<sha256 des gewählten Ordners>.name` gespeichert (16.12.2026; ein zweiter Agent desselben Ordners teilt nie `refs/agenten/<name>/`; alt: „`name` ein Hash des **gewählten** Ordners“), `grundzweig` der Zweig von `HEAD` (ab dem zweiten Start der des
    Agenteneintrags); `HEAD` auf keinem Zweig lehnt den Start mit `git_ohne_zweig` ab. Der Dienst legt `<lauf.agenten>/<name>` an (leer, 0700, außerhalb jedes Repos und jedes Ortes des Einschlusses; der Schlüssel `lauf.agenten`
    ist neu) und setzt ihn als `arbeitsordner` der Startdatei; ohne ihn endet der Start mit `git_agentenordner`. Ein gewählter Ordner hat höchstens einen laufenden Agenten (`git_agent_laeuft`, Grenze des Piloten).
    Der Eintrag heißt nach dem Hash des Ordners des Agenten (`agent` ist dessen Pfad). Am Lebensende (`Loeschen`) entfernt der Dienst Anker, Ordner und Eintrag, die Zweige bleiben; nach einem harten Ende und vor dem
    Lebensende ruft er `holen --buendel` in einem eigenen Faden, die Schleife des Dienstes liest weiter (Punkt 12, „Nachholen“; Meldung `lauf.git_buendel`; `Loeschen` antwortet zuerst mit `agent_wird_geholt`). Das Paket legt `lauf.agenten` an (`/var/lib/werkbank-agenten/<nutzer>`, Vertrag `paket`; geschlossen am 15.12.2026). Offen: der Gesamtlauf mit dem echten Lauf (Fall in `crates/lauf/tests`); das Löschen
    des Eintrags am Lebensende gehört besser zu „Lauf starten“ (Vertrag `dienst`, Punkt 8 des Nachtrags). Fehlerbild: Mit dem Schlüssel `ausfuhrtor` läuft kein Agent still ohne Tor. alt: „
62. **Teilweise geschlossen (15.12.2026): Der Dienst schreibt das Feld `git` der Startdatei.** Gebaut ist der Schreiber (Vertrag `dienst`, „Nachtrag 15.12.2026: Feld `git` der
    Startdatei einer Sitzung“, `crates/dienst/src/git_feld.rs`): Er schreibt das Feld nur mit dem Schlüssel `ausfuhrtor` der Konfiguration von „Lauf starten“, in Fassung 2 und
    mit einem `.git` im Arbeitsordner oder darüber. `repo` ist der Ordner mit dem `.git`, `name` ein Hash des Arbeitsordners, `grundzweig` der Zweig von `HEAD` (ab dem zweiten Start der
    des Agenteneintrags); `HEAD` auf keinem Zweig lehnt den Start mit `git_ohne_zweig` ab. Offen bleibt, wer den leeren Ordner `<agent>` anlegt: Liegt der Arbeitsordner im Repo der Person,
    endet der Start mit 69 `lauf.git_aufbau grund=ort` (Vertrag `dienst`, Punkt 7 des Nachtrags). Fehlerbild: Mit dem Schlüssel `ausfuhrtor` läuft kein Agent still ohne Tor. alt: „
    62. **Der Dienst schreibt das Feld `git` der Startdatei noch nicht (15.12.2026).** Feld, Fassung und Prüfung sind gebaut (Abschnitt „Feld `git`“;
    Entscheid des Orchestrators, 15.12.2026), ebenso der Ort des Agenteneintrags (Abschnitt „Eigener Git-Ordner des Agenten“, Punkt 1). Offen ist
    der Schreiber: woher der Dienst Repo, `<name>` und `<grundzweig>` nimmt und wer den leeren Ordner `<agent>` anlegt. Fehlerbild: Mit dem
    Schlüssel `ausfuhrtor` endet jeder Start in einem Repo mit 69 `lauf.git_aufbau grund=angaben`; kein Agent läuft still ohne Tor. alt: „
    62. **Feld und Fassung der Startdatei für Repo, `<name>` und `<grundzweig>` (15.12.2026).** Entschieden ist: Die Angaben kommen nur vom
    Dienst (Entscheid des Orchestrators, 15.12.2026), und „Lauf starten“ schreibt sie in den Agenteneintrag außerhalb des Einschlusses.
    Fehlerbild ohne sie: Schritt 6g kann nicht klonen. Läse „Lauf starten“ sie aus dem Repo des Agenten, wählte der Agent beim nächsten
    Start ein anderes Repo. Zu klären sind Feld und Fassung der Startdatei und der genaue Ort im Zustandsordner.“ (Ende alt)“ (Ende alt)
“ (Ende alt)
63. **Geschlossen (15.12.2026): Quelle der Identität und der ganze Ablauf mit drei Schlüsseln.** „Lauf starten“ liest die Identität wie das
    Zeilenende, mit der Konfiguration des Systems und der Person (Entscheid des Orchestrators). Den Ablauf aus Punkt 7 mit genau den acht
    Variablen prüft der Fall `g-ablauf-drei-schluessel` unter Linux. alt: „
    63. **Quelle der Identität und der ganze Ablauf mit drei Schlüsseln (15.12.2026).** Entschieden ist, dass „Lauf starten“ die Identität der
    Person ins Repo des Agenten schreibt. Offen ist, woher, wenn sie nur in der globalen Konfiguration steht: Der Host liest diese sonst
    nicht. Fehlerbild: `commit` endet mit rc 128 (gemessen ohne Identität). Vorschlag: lesen wie das Zeilenende (Punkt 6, Zeile 13). Mit
    genau den drei Schlüsseln sind unter Linux `commit` und der Hook gemessen, die übrigen Befehle aus Punkt 7 nicht. Schließt mit dem
    Fall `g-ablauf-drei-schluessel`.“
64. **Geschlossen (15.12.2026): Ablehnung des Ankers.** Entscheid des Orchestrators: `werkbank.agentenrefs = ohne-anker` erlaubt nur
    `zweige/*` und wählt die volle Kopie nur des Zweigs. Den Wert setzt `einrichtung-umstellen --hookpfad-setzen --ohne-anker` (Vertrag
    `export-tor`, 13.7).
65. **Der Agent liest alle Objekte der Person (15.12.2026; hergeleitet).** `alternates` gibt den ganzen Objektordner frei, auch andere Zweige
    und gelöschte Stände, die noch nicht aufgeräumt sind. Fehlerbild: Ein Geheimnis, das die Person nur auf einem anderen Zweig hatte, ist für
    den Agenten lesbar. Abhilfe ist die volle Kopie mit `--no-local`, die nur den Grundzweig überträgt.
66. **Folgen für den Vertrag `export-tor` (15.12.2026).** Erledigt im Stand dieses Vertrags: die Option von `einrichtung-umstellen` (13.7),
    die drei Schlüssel bei ssh-Zielen (13.3) und `et.agentenref` für lokale Refs unter `refs/agenten/`. Offen: `wb-export-tor push` (13.6)
    erkennt das Repo eines Agenten nur an `alternates`. Eine volle Kopie hat keine. Dort als OPEN 44 geführt, mit der Empfehlung, den
    Befehl nach dem Übergang zu entfernen.
67. **Neuer Stand des Grundzweigs (15.12.2026).** Der Agent sieht keine Refs der Person. Bewegt sie den Grundzweig, bleibt der Agent auf
    `<basis>`. Fehlerbild: Lange Sitzungen laufen auseinander, und der Konflikt entsteht erst bei der Person. Für den Pilot genügt ein neuer
    Agent je Stand. Später könnte der Host vor einem Start ein Bündel des Grundzweigs hineinreichen und den Anker versetzen.
68. **macOS (15.12.2026).** Der Nachtrag steht im Vertrag `macos-einschluss`, die Zeilen des Profils sind gemessen. Gebaut ist nichts davon,
    denn Schritt 6 endet außerhalb von Linux und Windows vorher.
69. **Grenzen für Größe und Zeit (15.12.2026).** Vorläufig gelten 1 GiB je Bündel und 120 s je `fetch`, für den Klon ebenso 120 s (Entscheid
    des Orchestrators). Dieselbe Frist gilt für jeden kurzen Einschluss und jede Suche (Vorschlag). Nicht gemessen. Fehlerbild: Ein kleines Bündel kann sehr große Objekte enthalten (hergeleitet); die Größe der Datei begrenzt den Platz der
    Quarantäne nicht. Vorschlag: zusätzlich eine Grenze für den freien Platz.
70. **Meldung nach einem harten Ende (15.12.2026).** Der Kern-Dienst sendet SIGKILL 1000 ms nach SIGHUP. Bündel und erster `fetch` dauerten in
    einem mittleren Repo schon rund 1,1 s (gemessen). Entschieden ist: Der nächste Start oder der Dienst holt nach. Offen sind der Weg der
    lauten Meldung, wenn die PTY schon zu ist, und ob der Exitcode des Harness bleibt.
71. **git der Person von Hand im Ordner des Agenten (15.12.2026; gemessen).** Führt die Person `git status` in `<agent>` aus, startet git
    `core.fsmonitor` des Agenten mit ihren Rechten. Kein Teil des Produkts verhindert das. Hinweis für den Pilot, wörtlich: „Im Ordner des
    Agenten kein git von Hand ausführen, auch nicht über einen Editor oder eine Eingabezeile, die den Git-Stand anzeigt. Die Arbeit des Agenten
    liegt im eigenen Repo unter `refs/agenten/<name>/zweige/`.“
72. **Kosten je Ansicht (15.12.2026).** Jede Ansicht eines neuen Commits braucht ein neues Bündel und einen neuen Schatten. Gemessen im Repo mit
    26155 Dateien: rund 1,1 s für Bündel und `fetch`, danach rund 400 ms für `status`; die Quarantäne hatte 7688 KiB. Ohne neue Commits genügt
    der alte Schatten. Wie der Host neue Commits erkennt, ohne git beim Agenten zu starten, ist offen.
73. **Was der Anker nicht schützt (15.12.2026).** Die Person kann ihn selbst löschen, etwa mit `update-ref -d`. Räumt sie danach auf, ist
    das Repo des Agenten kaputt (gemessen ohne Anker: `log` rc 128, `fsck` rc 2). Die Zeilen 16 und 18 aus Punkt 6 melden das erst beim nächsten
    Start. Nicht übertragene Arbeit kann dann nicht mehr geholt werden (hergeleitet). Der Anker schützt auch keine Objekte außerhalb von
    `<basis>`, die der Agent über `alternates` benutzt, etwa einen Commit eines anderen Zweigs.
74. **Arbeit, die kein Bündel trägt (15.12.2026; hergeleitet).** `--branches` erfasst weder Commits auf losgelöstem `HEAD` noch Stash, Tags oder
    Änderungen ohne Commit. Fehlerbild: Das Holen meldet Erfolg, und ein Teil der Arbeit liegt nur in `<agent>`. Vorschlag: Der Einschluss
    zählt diese Reste beim Bündel, und „Lauf starten“ nennt sie. Alternative: zusätzlich `HEAD` in das Bündel aufnehmen.
75. **Namen und alte Stände unter `zweige/*` (15.12.2026; hergeleitet).** Benennt der Agent den Zweig `a` in `a/b` um, scheitert der `fetch` am alten
    Ref `zweige/a`. Nach `commit --amend` ersetzt `+` den alten Stand ohne Reflog. Vorschlag: Scheitern laut melden und alte Refs nur auf
    Anweisung der Person entfernen.
76. **Sonderformen des Repos der Person (15.12.2026).** Eigene `alternates` der Person, etwa nach `git clone --reference`, enden mit 69
    (Punkt 6, Zeile 10; Entscheid des Orchestrators). Offen ist, ob es dafür einen Weg geben soll, etwa die volle Kopie. Ein flacher Klon
    kann den geteilten Klon verhindern (hergeleitet, nicht geprüft). Vorschlag: `fsck` im Einschluss auch beim ersten Start, wenn eine
    Messung die Kosten als klein zeigt; heute entfällt es dort (Punkt 6).
77. **Geschlossen mit dem Klon (15.12.2026):** `core.bare` prüft „Lauf starten“ nicht mehr. Ein einfaches Repo mit `.git` als Ordner startet. alt: „
    77. **Der nackte Ordner im Übergang (15.12.2026).** Für den eigenen Git-Ordner ist entschieden, `core.bare` nicht zu prüfen. Bis zum Klon
    prüft „Lauf starten“ es trotzdem („Stand des Baus“). Fehlerbild ohne die Prüfung: Der Agent schreibt in einem nicht nackten gemeinsamen
    Ordner `rebase-merge/git-rebase-todo` der Person, und ihr `git rebase --continue` führt ein `exec` daraus außerhalb des Einschlusses aus
    (hergeleitet). Fehlerbild mit der Prüfung: Ein einfaches Repo mit `.git` als Ordner startet bis zum Klon nicht, und
    `einrichtung-umstellen` stellt es nicht um. Schließt mit dem Klon.“
78. **Geschlossen (15.12.2026): Repo der Person im Heim.** Entscheid des Vertragsinhabers: `<git>/objects` unter dem Heim ist erlaubt,
    Geheimnis-Segmente, Anmeldespeicher und `/tmp` bleiben verboten (Punkt 5). alt: „**Das Repo der Person liegt meist im Heim, und dort
    startet kein Agent (15.12.2026).** Punkt 5 verbietet `<git>` im oder unter dem Heim und unter
    `/tmp` mit Exit 5 `verboten` (Fall `aufruf-git-person-im-heim`). Die Regel stammt aus der Zeit, als der Einschluss `<git>` schreibbar band.
    Jetzt bindet er nur noch `<git>/objects`, und zwar lesend. Fehlerbild: Eine Person mit einem Repo unter ihrem Heim kann keinen Agenten mit
    geteiltem Klon starten. Mit `ohne-anker` geht es, weil die volle Kopie nichts bindet. Vorschlag: `<git>/objects` im Heim erlauben,
    Geheimnis-Segmente und Anmeldespeicher weiter verbieten; vorher messen, dass im Einschluss nur `objects` sichtbar wird.“
79. **claude: was nach dem Linux-Teil fehlt (15.12.2026).** Gebaut ist der Abschnitt „Konfigurationsorte von claude“. Offen:
    (a) **Gate.** Es braucht das Format `claude` (Vertrag `gate`, OPEN G9-6). Bis dahin ist jeder Werkzeugaufruf gesperrt.
    (b) **Anmeldung.** Der Weg trägt einen API-Schlüssel im Kopf `x-api-key`. Ein Abo-Konto (OAuth) ist nicht geprüft; vermutlich
    braucht es einen eigenen Wert in `anthropic-beta`. Vorschlag: zuerst nur API-Schlüssel.
    (c) **Erste Fragen.** Das Heim ist bei jedem Start leer, und `.claude.json` ist verboten. Eine Sitzung mit Terminal fragt darum
    vermutlich jedes Mal nach Darstellung und Vertrauen in den Ordner (hergeleitet; gemessen ist nur `-p`). Vorschlag: im echten
    Einschluss messen, dann eine feste `.claude.json` ohne Personendaten als Datei des Starters prüfen.
    (d) **Worker.** Ein Worker mit `claude` endet mit `lauf.modellwahl_nicht_geprueft` (OPEN 46 (e)); es fehlt eine Modellliste.
    (e) **Advisor.** Es fehlen der Katalogschlüssel `modellpaare` und seine Übergabe in „Lauf starten“. Ob `--advisor` mit einem
    echten Konto wirkt, ist nicht gemessen.
    (f) **Git-Filter.** Ob `claude` beim eigenen `git status` Filter aus der Git-Konfiguration des Arbeitsordners ausführt (bei
    `copilot` R3), ist nicht gemessen. Einen zweiten Harness startet ein solcher Filter nicht: `git` liegt in der Werkzeug-Zelle
    (`claude_startet_keinen_harness_ueber_einen_git_filter`, mit einem Ersatzprogramm für `claude`).
    (g) **Windows.** Es fehlen: die Zeile `claude` in `ablauf_win` (Startform, Suchwerkzeug mit `--socket <Pipe>`, Cloud-Ausgang), ein
    Ort für die verwalteten Einstellungen (Claude Code liest sie unter Windows aus einem Ordner der Maschine, den nur ein
    Administrator schreibt; ein Ort je Sitzung ist nicht belegt) und eine Form des Hooks ohne `/usr/bin/timeout` und `env`.
    (h) **Paket.** `postinst` sucht nur `copilot`, `pi` und `opencode` und trägt `claude` nicht in `lauf.json` ein; deb und MSI liefern
    kein `claude`. Vorschlag: wie bei `opencode` eine feste Fassung mit sha256, das Programm kommt von der Firma, nicht aus dem
    Paket. Das Profil des Erststarts braucht eine Route, die ihren Schlüssel an `api.anthropic.com` bindet, mit dem Pfad
    `POST /v1/messages`, und `werkbank-anmelden` braucht den Weg für diesen Schlüssel.
80. **Windows: git ohne den Windows-Ordner: entschieden und gebaut (Entscheid des Orchestrators, 16.12.2026).** Nennt das System den
    Windows-Ordner nicht, gibt `git_programm` keinen Ort, wie ohne den Programmordner. git startet dann nicht, weder beim Host (`git_leer`) noch
    im kurzen Einschluss (fail closed; `crates/lauf/src/sys/windows/git.rs`). Fall `without_the_folder_of_windows_git_does_not_start`
    (`crates/lauf/src/sys/windows/git/tests.rs`, nur unter Windows). alt: „**Windows: git ohne den Windows-Ordner (16.12.2026; nicht gebaut).**
    Nennt das System den Windows-Ordner nicht, fehlen beim git des Hosts `PATH`, `SystemRoot`, der Arbeitsordner `C:\Windows` und
    `GIT_CEILING_DIRECTORIES`; git erbt dann den Arbeitsordner von `werkbank-lauf`. Vorschlag: In diesem Fall startet git nicht, wie ohne
    `git_programm` (`crates/lauf/src/sys/windows/git.rs`, `git_leer`). Grund: fail closed, und ohne Windows-Ordner läuft auch der Starter nicht.“
81. **Windows: Speicher der Ströme im kurzen Einschluss: entschieden und gebaut (Entscheid des Orchestrators, 16.12.2026).** Standardfehler jedes
    Laufs höchstens 64 KiB; Standardausgabe von `rev-list --count` höchstens 64 Byte, von `fsck` und `bundle create` höchstens 64 KiB; `ls-files -s`
    liest der Host stückweise und behält nur Zeilen mit Modus 160000, höchstens so viele wie die Funde der Meldung, jede Zeile höchstens 64 KiB.
    Wer eine Grenze überschreitet, wird abgelehnt wie ein Lauf ohne Ende; nie wird gekürzt und angenommen (`crates/lauf/src/git_kurz.rs`, `lesen`
    und `Ausgabe`). Fälle: `each_call_reads_its_output_with_its_limit`, `a_stream_beyond_its_limit_is_refused_never_cut` und
    `the_index_keeps_only_its_gitlinks_piece_by_piece` (`git_kurz.rs`, auf jedem System). alt: „**Windows: Speicher der Ströme im kurzen Einschluss
    (16.12.2026; nicht gebaut).** `kurz_starten` hält Standardausgabe und Standardfehler bis je 256 MiB im Speicher. Den Inhalt bestimmt der Agent,
    etwa über einen großen Index für `ls-files -s`. Vorschlag: Standardfehler auf 64 KiB begrenzen; Standardausgabe von `rev-list --count` auf 64
    Byte; bei `ls-files -s` die Ausgabe stückweise lesen und nur Zeilen mit Modus 160000 behalten, höchstens so viele wie die Funde der Meldung.
    Grund: Unter Linux liest das Skript im Einschluss, der Host bekommt nur den Exitcode und die Gitlinks.“
82. **Windows: Besitzer der `config` der Person: entschieden (Entscheid des Orchestrators, 16.12.2026).** Unter Windows darf `config` auch SYSTEM
    oder den Administratoren gehören, unter Unix nur der eigenen uid. Das bleibt so und steht als Regel in Punkt 12 des Nachtrags „Eigener
    Git-Ordner des Agenten“ im Vertrag windows-einschluss. Grund: Beide Konten entsprechen root, und ein Repo, das ein Administrator angelegt hat,
    gehört unter Windows oft der Gruppe der Administratoren. alt: „**Windows: Besitzer der `config` der Person (16.12.2026; dokumentierte
    Abweichung).** Unter Windows darf `config` auch SYSTEM oder den Administratoren gehören, unter Unix nur der eigenen uid. Vorschlag: so lassen und
    in Punkt 12 des Vertrags windows-einschluss als Regel statt als Vorschlag führen. Grund: Beide Konten entsprechen root, und ein Repo, das ein
    Administrator angelegt hat, gehört unter Windows oft der Gruppe der Administratoren.“
83. **Windows: Ende aller Kinder eines git-Aufrufs (16.12.2026; nicht gemessen).** Der Host startet git über `winsys::im_job_starten`. Nicht belegt
    ist, ob der Prozess angehalten startet und erst im Job weiterläuft, und ob der Job beim Schließen jedes Kind beendet (`KILL_ON_JOB_CLOSE`).
    Entscheid des Orchestrators, 16.12.2026: Der Fall in der VM ist geschrieben, die Prüfung liegt in `winsys`
    (`crates/winsys/src/sys/windows.rs`, `ein_enkel_ueber_die_frist_endet_mit_dem_job`; Fall `win-g-enkel-frist` im Vertrag windows-einschluss).
    Ein Hilfsprozess im Job startet ein Kind, das die Frist überdauert; nach dem Ende des Jobs lebt kein Prozess des Aufrufs mehr (Prozessliste).
    Offen bis zur Messung in der VM. alt: „Vorschlag: ein Fall in der VM, in dem git über einen Hilfsprozess ein Kind startet, das die Frist
    überdauert; nach dem Ende des Aufrufs lebt kein Prozess mehr (Prozessliste). Die Prüfung gehört in `winsys`. Grund: Ohne beides kann ein Kind
    von git nach dem Ende des Aufrufs weiterlaufen.“
84. **copilot unter Windows: Liste der eingebauten Werkzeuge und feste Fassung (16.12.2026; Entscheid des Orchestrators,
    16.12.2026).** Die Liste `COPILOT_EINGEBAUTE_WERKZEUGE` stammt aus der Tabelle 1 des Vertrags `gate` (Hersteller-Doku, Pilot
    1.0.116) und zwei weiteren Namen (Nachtrag „copilot unter Windows ohne eingebaute Werkzeuge“). Offen sind zwei Dinge. (a) Ob
    copilot 1.0.116 weitere eingebaute Werkzeuge hat; ein Werkzeug außerhalb der Liste bliebe mit Rückfrage an die Person und ohne
    Gate verfügbar. Vorschlag: im VM-Block die Liste der Werkzeuge messen, die copilot dem Modell meldet, und die Liste angleichen.
    (b) Unter Windows prüft der Start keine Summe des Programms von copilot; eine andere Fassung mit anderen Werkzeugnamen startet
    ohne Meldung. Vorschlag: eine feste Summe wie bei opencode (OPEN 52), sobald die Fassung für Windows feststeht. Ob
    `--excluded-tools` in 1.0.116 mehrere Namen nach einer Option annimmt, ist ebenfalls nicht gemessen.
    Nachtrag (Entscheid des Orchestrators, 16.12.2026), alt: (a) und (b) wie oben mit „1.0.116“: Die Liste hängt an der Pilotfassung
    1.0.117. (b) ist gebaut: Schritt 8 prüft die feste Summe `COPILOT_WINDOWS_SHA256` (gerechnet aus dem Paket der Pilotfassung,
    16.12.2026), Abweichung endet mit 69 `lauf.harness_fehlt`; offen bleibt, dass der Start von 1.0.117 in der VM nicht gemessen
    ist. (a) bleibt offen bis zur VM, ebenso „keine Rückfrage mit der Option“ und ob `--excluded-tools` mehrere Namen nach einer
    Option annimmt (1.0.117). Messvorschlag für die VM: an der Fassung 1.0.117 die Werkzeugliste, die Programmsumme, keine Rückfrage mit der
    Option, Gegenprobe ohne die Option.
    Nachtrag (Entscheid des Orchestrators, 17.12.2026). Die Liste hängt nicht an einer geprüften Fassung, solange die Maßnahmen
    des Nachtrags „Heim, Paket und Cache von copilot unter Windows“ nicht gemessen sind. Messvorschläge für die VM, je an 1.0.117:
    (c) Mit `COPILOT_AUTO_UPDATE=false` lädt copilot nichts nach: Netzmitschnitt und Ordnerliste vor und nach dem Start.
    (d) copilot entpackt nach `%XDG_CACHE_HOME%\copilot\pkg\win32-x64\1.0.117` und schreibt nichts nach
    `<Ordner des Containers>\.cache` oder `\.copilot\pkg`; dazu die Dauer des Entpackens. Folgt copilot `XDG_CACHE_HOME` nicht,
    lautet die Empfehlung: `<Ordner des Containers>\.cache\copilot` wie `.copilot\pkg` in Schritt 8 prüfen.
    (e) Mit `COPILOT_HOME` liest copilot `settings.json`, `mcp-config.json` und `lsp-config.json` aus dem Heim der Sitzung und
    nichts aus `<Ordner des Containers>\.copilot`; Gegenprobe mit einem MCP-Server in der Datei des Containers.
    (f) copilot liest die Liste nach `--excluded-tools` bis zur nächsten Option mit `--` und nimmt `--session-id` und
    `--resume=<uuid>` hinter der Liste als Sitzungsoption; Gegenprobe: ein Gespräch wird fortgesetzt.
    (g) Zweite Schicht für die Werkzeuge (Fund 4 der Prüfung vom 16.12.2026, nur Vertrag): Die Liste sperrt nur bekannte Namen.
    Ein Werkzeug außerhalb der Liste bliebe mit Rückfrage und ohne Gate. Messvorschlag: die Werkzeuge, die copilot dem Modell
    meldet, mit und ohne Liste. Empfehlung: Kann copilot 1.0.117 eine Liste erlaubter Werkzeuge leer setzen
    (`--available-tools`), ersetzt sie die Ausschlussliste, denn ein neues Werkzeug ist dann gesperrt. Sonst je Art ein
    `--deny-tool` (`shell`, `write`, `url`, `mcp`) als zweite Schicht neben der Liste. Gebaut wird erst nach der Messung.

### Erledigt

52. **opencode: feste Fassung erzwungen: geschlossen (13.12.2026).** Vor jedem Start von opencode vergleicht Schritt 8 die sha256
    des Programms mit der festen Summe der Plattform aus dem Code, fail closed mit 69 `lauf.harness_fehlt` und
    `schritt=8.opencode_fassung` (Absatz „Summe des Programms vor jedem Start“ im Punkt **opencode**). Weg gegen Tausch: unter Linux
    der Nachweis über den Ort (`gate::datei_gut` auf dem Deskriptor, der gelesen wird), unter Windows der offene Griff mit der
    Freigabe nur Lesen bis zum Ende des Starters. Kosten: Linux gemessen 127 bis 129 ms je Start (openssl im Strom); Windows
    hergeleitet, gemessen wird im nächsten VM-Block. alt: „opencode: feste Fassung nicht erzwungen (13.12.2026). Der Vertrag legt
    opencode unter Linux und Windows auf 1.19.5 fest (Abschnitt opencode, mit den Summen beider Programme). Gelesen im Code: Unter
    Linux prüft Schritt 8 für opencode nur, dass das Programm des Gates eine reguläre Datei ohne Verweis mit passendem Besitzer ist
    (`ablauf.rs`, `gate_bereit`); unter Windows startet `agent_argv` das Programm der Konfiguration ohne Prüfung
    (`ablauf_win/uebergabe.rs`). Eine Summe prüft der Start nur für pi. Ein anderes opencode startet also ohne Meldung. Vorgabe
    (Entscheid des Orchestrators, 13.12.2026): Vor jedem Start prüft der Start die sha256 des Programms gegen die feste Summe der
    Plattform aus dem Code, fail closed mit eigenem Code; die Summe steht nicht in der Konfiguration; Prüfung und Start sind gegen
    einen Tausch dazwischen abgesichert; die Kosten der Summe je Start sind gemessen. Noch nicht gebaut.“

47. **Zweiter Such-Prozess bei wiederholter Sitzung: geschlossen (03.12.2026; gefunden 01.12.2026, Fund 14 der Prüfrunde vom 01.12.2026).** Die Zusage „kein zweiter
    Such-Prozess für dieselbe Sitzung“ (Abschnitt „Lebensdauer des Such-Prozesses“, Punkt 5) hält ein Lauf in sich. Ein zweiter Lauf
    mit derselben `sitzung` nach dem Ende des ersten startet aber in Schritt 7 (`rust/crates/lauf/src/ablauf.rs:480`, `such_starten`)
    einen Such-Prozess und endet erst in Schritt 8 mit 73, `lauf.sitzung_belegt` (`ablauf.rs:1114`, Sitzungsordner in
    `beschreibung_bauen`; `gespraech::anlegen` in `rust/crates/lauf/src/gespraech.rs:320`). Empfehlung: Bei einem neuen Start prüft
    Schritt 5d, vor jedem Kind, dass `gespraeche/<sitzung>` noch nicht besteht (wie 5d.5 beim Fortsetzen), mit demselben Code. Gebaut
    am 03.12.2026 als Schritt 5d.6 (Abschnitt „Fassung 2: `fortsetzung_von` und Fortsetzen“, Schritte); Fall `aufruf-f2-neu-belegt`.

44. **`laeuft` beim Dienst: geschlossen (28.11.2026).** Die Seite des Dienstes (Stufe 1, Vertrag `dienst`, Nachtrag zu Abschnitt 18)
    nimmt `laeuft` als erste Zeile an und liest danach Anforderungen; jede gültige Anforderung beantwortet sie mit
    `abgelehnt stelle_nicht_erreichbar`. Der Kreuztest mit dem echten Dienst (`rust/crates/lauf/tests/kreuz.rs`) besteht 4 von 4, auch
    Fall 4 (`zweihundertsechsundfuenfzig_cloud_sitzungen_ohne_laeufer`), der vorher mit Code 70 `lauf.meldung_ungueltig` endete.

42. **Auszug des argv im Log: geschlossen (Entscheid des Orchestrators, 28.11.2026).** Ziel ist eine Protokollzeile nach Vertrag 5.
    Vorher offen war die Wahl zwischen einer Zeile auf stderr, einer Protokollzeile und einer Datei neben der Startdatei, weil „Lauf
    starten“ keine eigene Logdatei hat und ein Start mit exec auf stderr nichts schreibt. „Lauf starten“ schreibt jetzt in Schritt 8,
    vor der Übergabe an das Trampolin, genau eine Zeile `lauf.harness` in die Kette `gateway` (Vertrag 5, Abschnitt 6.9): Auszug des
    argv (`harness::argv_auszug`), Harness, Modell, weitergegebener Effort, Route und Sitzung, sonst kein Wert. stderr bleibt beim exec
    leer. Ohne schreibbare Zeile endet der Start mit 73, `lauf.protokoll` (fail closed wie `werkbank-ordnermarke`,
    `rust/crates/lauf/src/ablauf.rs`, `argv_protokollieren`). Fälle: Schlüssel `harness_zeile` in `erwartet/aufruf-f2-*` und
    `erwartet/aufruf-effort-*`, `aufruf-harness-zeile-protokoll-fehlt`; Unit-Tests in `rust/crates/lauf/src/ablauf/tests.rs`.

34. **Zustand eines fortgesetzten Gesprächs: geschlossen (Projektentscheid, 27.11.2026).** Aus dem Zustandsordner der Vorgängersitzung
    kommt nur das Gespräch, nie die Konfiguration des Harness. Der Zustandsordner ist bei jedem Start leer, der Gesprächsort kommt über
    `zustand.gespraech` (Abschnitt „Gespräch und Einstellungen im Zustandsordner“, mit der Messung je Harness).

32. **Gespräch ohne Kennung bei Fassung 1: geschlossen (27.11.2026).** Fall `aufruf-f1-gespraech-ohne-kennung` (Start der Fassung 1,
    `gespraeche/s-2/gespraech.json` mit `"kennung": null`, kein Zustandsordner darin, keine Sitzungsoption) und der Unit-Test
    `the_description_names_the_harness_its_folders_and_the_exit` in `rust/crates/lauf/src/ablauf/tests.rs`.

28. **Fortsetzen im echten Start: geschlossen (27.11.2026).** Start und Fortsetzen je Harness sind ohne Konto in einer Wegwerf-VM gemessen
    (Abschnitt „Messung von Start und Fortsetzen“). Der Rest steht in OPEN 31.
29. **Räumen von `gespraeche/`: geschlossen (Entscheid des Orchestrators, 27.11.2026).** „Endgültig löschen“ (B16, `Loeschen`, DI-L3)
    entfernt das Gespräch mit; die Zusagen von „Lauf starten“ stehen im Abschnitt „Räumen von `gespraeche/`“.
30. **Vorgänger der Fassung 1: geschlossen (Entscheid des Orchestrators, 27.11.2026).** Das Fortsetzen endet mit
    `lauf.fortsetzung_unmoeglich` (Schritt 5d.3a, Gespräch mit `"kennung": null`); Fall `aufruf-f2-fortsetzen-vorgaenger-fassung-1`.

1. **Name des lokalen Harness: entschieden.** `pi` (pi 1.5.2, eigener Anbieter über `--provider`/`--model`), abgestimmt
   am 20.11.2026.
3. **Exit vor dem exec gegen Exit des Harness: erledigt (22.11.2026).** Der Dienst unterscheidet beide über die
   Verbindung aus dem Abschnitt „Meldung an den Dienst“ (Form abgestimmt).
13. **Ordnermarke: geschlossen (Nachtrag 2, 20.11.; Ort und Linien 21.11.).** Die Art der Protokollzeile legt Vertrag 5 fest
    (Abschnitt 6.4, Stand vom 20.11.2026); die Marke trägt dafür ihre Kennung. Der Befehl `werkbank-ordnermarke` liegt im Paket
    als `/usr/bin/werkbank-ordnermarke` (root, 0755, dynamisch gegen das OpenSSL der Distribution gelinkt wie `werkbank-lauf`,
    nicht über den Kern-Dienst; die Positivliste des Pakets führt der Paketbau). Gegen einen Aufruf aus dem Einschluss
    schützen ihn zwei Linien, beide Pflicht: die Markendatei und die Konfiguration sind im Einschluss nicht erreichbar, und der
    Einschluss blendet das Programm durch einen Bind von `/dev/null` aus (Abschnitt „Ordnermarke“). Die Ordnermarke prüft der
    Kern-Dienst noch nicht vorab; die Abweisung kommt erst von „Lauf starten“.
15. **Pfad des Protokollordners: geschlossen (20.11.).** Im Paket ist der Protokollordner
    `/var/lib/werkbank/<nutzer>/protokoll/` (Paketvertrag, Tabelle der Nutzerdateien); „Lauf starten“ und der Befehl
    `werkbank-ordnermarke` nehmen ihn aus ihrer eigenen Konfiguration, die das Paket so setzt. Eigentümer des
    Zustandsordners: Der Zustandsordner `/var/lib/werkbank/<nutzer>/` gehört dem Nutzer der Sitzungen. Dort sind Programm, Such-Prozess und Agent derselben
    Kennung (OPEN 2); die Datei schützt allein, dass sie außerhalb des Einschlusses liegt.
12. **Marker-Optionen bei Suche und Modellweg: geschlossen (23.11.2026).** `--probelauf`, `--marker` und `--marker-zaehlung` tragen
    Vertrag 4 (`rust/spec/such-socket/README.md`, Abschnitt „Aufruf“) und Vertrag 8
    (`rust/spec/modellweg/README.md`, Optionen für jede Betriebsart) selbst; dort verlangt jede der drei die beiden anderen.
    Beide Prozesse schreiben die Zähldatei atomar: Nebendatei neben dem Ziel, neu angelegt (`O_EXCL`, 0600, kein Verweis),
    schreiben, `fsync`, `rename` über das Ziel. Eine vorhandene Zähldatei wird ersetzt; ein fremder Rest unter dem Namen der
    Nebendatei lässt das Schreiben scheitern. Sie zählen nur Treffer je Marker und schneiden keine Bytes mit. Belege:
    Suche `rust/crates/rangkern/src/sitzung/probelauf.rs:132-148` (`<datei>.<pid>.neu`, `write_all`, `sync_data`, `rename`)
    mit `loeschen.rs:110-117` (`CREATE|EXCL|NOFOLLOW`); Modellweg `rust/crates/modellweg/src/probelauf.rs:156-176`
    (`schreibe_atomar`, `sync_all`). Scheitert das Schreiben beim Start, gilt je Vertrag ein eigener Code (Vertrag 4: Exit 78;
    Vertrag 8: Exit 74, `mw.zaehlung_fehler`); dieser Vertrag nennt keinen gemeinsamen. Projektentscheid,
    23.11.2026. Die Dateitabelle („Suche und Modellweg, je Sitzung“, Befund 2) sagt dasselbe.
25. **Fänger für `bwrap_halten`: geschlossen als Fall der Liste `erster` (26.11.2026).** Die Funktion steht nur im Prüfbau (`#[cfg(feature = "pruefbau")]`, `rust/crates/lauf/src/uebergabe.rs:233`). Im ausgelieferten Bau gibt es sie nicht, und im Prüfbau lässt sich der Mutant nicht bauen, weil `Fehler` kein `Default` hat. Ein Fänger über eine Naht prüfte also keinen ausgelieferten Code. Der Mutant bleibt dauerhaft in der Liste `erster` (`rust/mutants/lauf.liste`). Damit ist die Pflicht vor Schritt II vom 25.11.2026 aufgehoben (Entscheid der Leitung, 26.11.2026).

<!-- vom Bauvorgang angefuegt -->
> Hinweis: Dieser Text nennt Werkzeuge, die in diesem Klon nicht liegen: `brain` `pi` `work`.
> Sie gehoeren zum Setup der Maschine, aus der dieser Baum stammt; hier fehlen
> sie mit Absicht. Wer sie braucht, schreibt sich seine eigenen.
> *Named here, not shipped here.*
