# Vertrag gate: das Hook-Programm `wb-gate` (Fassung 1, Entwurf, Stand 04.12.2026)

Der Vertrag legt fest, wie das Programm `wb-gate` über einen Werkzeugaufruf eines Harness entscheidet, bevor er läuft. Er legt
Aufruf, Eingabe, Ausgabe, Codes, Werkzeugtabellen je Harness und die sichtbaren Fälle fest, bevor Code entsteht. Es gibt noch keinen
Rust-Code. Die sichtbaren Fälle stehen in `faelle/`; der Mutationslauf folgt mit dem Bau.
„(V)“ heißt: in diesem Vertrag festgelegt. Alle Namen, Pfade und Werte in Fällen sind erfunden.

## Herkunft

**Anforderungen** (Anforderungsliste des Neubaus):

| Nr | Inhalt, soweit dieser Vertrag ihn trägt |
|---|---|
| A02 | Weder Projekt noch Person schaltet das Gate ab. Fall: Schreiben außerhalb des Arbeitsordners wird abgelehnt. |
| A12, A104 | Kein Inhalt und kein Personenbezug in Ausgabezeilen. |
| A18 | Hooks wirken im Tür-Lauf auf jeder Stufe (nach dem Pilot). |
| A60 | Die Programme des Produkts laufen ohne Python und Node. Die Harnesses des Pilots bringen eigene Laufzeiten mit. |
| A65 | Die Werkzeug-Einrichtung schreibt die Hooks für copilot nach dessen Dokumentation (sessionStart, preToolUse, postToolUse). |
| A66 | Ein Prüfbefehl meldet, ob die Hooks von copilot eingerichtet sind und wirken. Läufe mit Konto gibt es nur am Firmenlaptop. |
| A67 | Die IT kann eine Vorlage als Policy-Hook setzen. Option „Policy-Hook-Vorlage“, Vorgabe „nicht installiert“. |
| A89 | Ein Werkzeug ohne Zuordnung gilt als schreibend. |
| A90 | Über die Freigabe je Schreibaufruf eines MCP-Servers entscheiden Hub und Stelle, nicht das Gate. |
| A126 | Das Paket startet jedes Programm einmal vor, bevor ein Nutzer wartet. |
| A165 | Fehlt eine Pflichtfunktion (Hooks, Gate, Einschluss), blockiert der Start sichtbar mit festem Code. |
| A166 | Hooks tragen eine Fassung und ein Änderungsprotokoll. |
| A171 | Harnesses des Pilots: copilot, pi und opencode. |
| A182 | copilot unter Windows läuft bis auf Weiteres ohne Werkzeuge. |
| A183 | pi unter Windows läuft unter der gelieferten Bun 1.4.4. |
| A193 | Jede neue Fassung eines Harness wird geprüft. Hier: Jede neue Fassung braucht eine geprüfte Werkzeugtabelle. |

**Entscheide des Orchestrators, 04.12.2026** (zum Plan für OPEN 51 des Paketvertrags):

| Nr | Entscheid |
|---|---|
| E1 | Ein eigenes Programm `wb-gate` aus dem Crate `gate`, kein Unterbefehl eines anderen Programms. |
| E2 | Je eine Hülle für pi und opencode als Ausnahme in Z3 und der Ausschlussliste, nach dem Muster von `lib/pi/dist/bundle/`: je Datei sha256 und Herkunft. Die Hüllen transportieren nur zu `wb-gate` und entscheiden nichts selbst. Sie sind fail-closed bei jedem Fehler, bei einem rc ungleich „erlaubt“ und wenn `wb-gate` hängt (G-21, G-22 Pflicht). Über diese Ausnahme kommen nur die gelisteten Hüllen ins Paket (Liste der Ziele im Tor des Pakets): je Harness die Hülle des Gate und die Recall-Hülle des Vertrags `brain-hooks` (Entscheid des Orchestrators, 04.12.2026, zu OPEN B-1 dort). „Transportieren nur zu `wb-gate`“ gilt für die Hülle des Gate; die Recall-Hülle ist eine eigene Hülle mit eigener Regel (Vertrag `brain-hooks`, Abschnitt 4.7) und entscheidet nie über einen Werkzeugaufruf. alt: „Über diese Ausnahme kommt keine weitere JS-Datei ins Paket.“ |
| E3 | Keine Abweichung von A67. Linux: Policy nur im Einschluss über eine Bindung, wenn die Messung M1 grün ist. Ist M1 rot, läuft copilot unter Linux nur, wenn die IT die Vorlage nach A67 setzt; sonst blockiert der Start nach A165. Windows: rechnerweit nur als Option der IT nach A67, Vorgabe aus. Ohne gesetzte Policy bleibt copilot unter Windows ohne Werkzeuge, wie nach A182. G-19 bleibt Pflichtfall. |
| E4 | Protokoll im Pilot nur auf stdout und stderr. Ein Meldekanal an den Dienst folgt nach dem Pilot. Das Gate schreibt nie in die Kette. |
| E5 | Ein unbekanntes Werkzeug wird abgelehnt. Jede neue Fassung eines Harness braucht eine geprüfte Werkzeugtabelle. |
| E6 | Im Pilot gilt opencode 1.19.5 aus Vertrag `start`, mit der Plugin-API v1. Die Hülle und M4 richten sich nach 1.19.5, nicht nach 2.x. |
| E7 | `gate` gehört zu den Sicherheits-Crates mit der Pflicht „0 MISSED“ im Mutantentor. |
| – | `wb-gate` entscheidet hart vor `timeoutSec`, nach höchstens 2000 ms plus Spielraum. `timeoutSec` in den Vorlagen ist 30, der Prüfbefehl verlangt 10 bis 30 (Entscheid des Orchestrators, 04.12.2026, ersetzt „`timeoutSec` bleibt 10“). alt: „`timeoutSec` in den Vorlagen bleibt 10.“ |

**Quellen der Hersteller** (am 04.12.2026 für diesen Vertrag abgerufen, jede mit HTTP 200):

- copilot: https://docs.github.com/en/copilot/reference/hooks-reference und
  https://docs.github.com/en/copilot/how-tos/copilot-cli/customize-copilot/use-hooks
- pi: https://raw.githubusercontent.com/earendil-works/pi/refs/heads/main/packages/coding-agent/docs/extensions.md
- opencode, Plugin-API v1: https://opencode.ai/docs/build/plugins/migrate-v1/

Verwandte Verträge: `start` (Harness-Tabelle, Fassungen, Einrichtung des Einschlusses), `stelle` (Aufrufer `agent`, Abschnitt 3),
`regelebenen` (Feldart „verschärfen“, Abschnitt 5; Aufsicht, Abschnitt 15.1.2), `paket` (Positivliste, Z3, Ausschlussliste, AT-4,
OPEN 51) und `frist` (`rust/crates/frist/README.md`).

## Dateien

| Pfad | Inhalt |
|---|---|
| `README.md` | dieser Vertrag |
| `faelle/g-NN.json` | je Fall eine Datei mit einer Liste von Proben (Abschnitt 11) |

## 1. Schnitt

- **Crate und Programm (E1).** Neues Crate `gate` mit einer Bibliothek für den Kern und dem Programm `[[bin]] name = "wb-gate"`.
  Ubuntu: Zeile `programm usr/lib/werkbank/werkbank-gate bin:gate:wb-gate`. Windows: Zeile `programm bin/wb-gate.exe bin:gate:wb-gate`.
  Beide Zeilen folgen mit G2. In diesem Vertrag steht `werkbank-gate` unter Windows für `bin\wb-gate.exe`, so wie `werkbank-kern`
  für `bin\wb-dienst.exe` (Paketvertrag, OPEN 50 (a)).
- **Kern.** Eine reine Funktion ohne Ein- und Ausgabe, ohne Uhr und ohne Panik:

  ```rust
  pub fn entscheide(regeln: &Regeln, ereignis: &Ereignis) -> Entscheidung;
  pub enum Entscheidung { Erlaubt, Abgelehnt(Code) }
  ```

  Bei gleichen Regeln und gleichem Ereignis liefert `entscheide` immer dasselbe, auf jeder Plattform (G-23). Die Pfadregeln hängen
  an der Schreibung des Pfads, nie am Betriebssystem, auf dem das Programm läuft (Abschnitt 5.3).
- **Programm.** Die Hülle um den Kern liest Aufruf, Regeldatei und stdin, hält die Frist und schreibt das Format des Harness.
- **Kein Geheimnis, keine Datei außer der Regeldatei, ein Socket nur mit `--melden` (V).** Einen Socket öffnet das Programm nur mit
  der Option `--melden`, nur als Client und erst nach der Entscheidung (Abschnitt 15.3). alt: „Kein Geheimnis, kein Socket, keine
  Datei außer der Regeldatei (V).“ Das Programm liest weder Uhr noch Umgebung für die Entscheidung.
  Es braucht keine Startprüfung und keine Zeile in `localdumps.txt`. Unter Windows bleibt `dllsuche::haerten("wb-gate")` der erste
  Schritt, mit Exit 5 bei Fehler, wie bei den anderen Programmen. Exit 5 ist für copilot ein Fehler und sperrt (Abschnitt 6).
- **Keine Verbindung zur Stelle.** Das Gate läuft als Kind des Harness im Einschluss. Nach Vertrag `stelle`, Abschnitt 3, ist jeder
  Prozess im Einschluss `agent` und darf dort nichts. Das Gate ruft die Stelle darum nie auf. Hergeleitet: Was das Gate erreicht,
  erreicht der Agent auch. Verlässlich ist nur, was der Agent nicht schreiben kann: das Programm, die Einrichtung des Hooks und die
  Regeldatei. Alle drei liegen außerhalb seines Schreibbereichs (Abschnitt 8).

## 2. Aufruf je Harness

| Harness, Fassung im Pilot | Wer ruft `wb-gate` auf | Aufruf |
|---|---|---|
| copilot (Vertrag `start`: 1.0.116; lokal gemessen 1.0.120) | copilot selbst, ohne Shell, über `exec` und `args` der Hook-Datei | `werkbank-gate pruefe --format copilot --ereignis vor` für preToolUse; `--ereignis start` für sessionStart; `--ereignis nach` für postToolUse |
| pi (Paket Windows: 1.7.0; Vertrag `start`: 1.6.1) | die Hülle für pi im Handler von `tool_call` (Abschnitt 9) | `werkbank-gate pruefe --format wb --ereignis vor` |
| opencode 1.19.5 (E6) | die Hülle für opencode im Hook `tool.execute.before` der Plugin-API v1 (Abschnitt 9) | `werkbank-gate pruefe --format wb --ereignis vor` |

**Form des Aufrufs (V).** Genau einer dieser Aufrufe ist gültig:

| Aufruf | Zweck |
|---|---|
| `wb-gate --version` | Fassung: rc 0, stdout genau eine Zeile `wb-gate <a.b.c>` mit der Fassung des Crates `gate` |
| `wb-gate pruefe --format <copilot\|wb> --ereignis <vor\|nach\|start> [--regeln <pfad>] [--melden <ort>]` | Entscheidung über ein Ereignis |
| `wb-gate pruefen --harness copilot --ordner <pfad> [--melden <ort>]` | Prüfbefehl nach A66 (Abschnitt 7) |
| `wb-gate pruefen --harness pi --huelle <pfad>` | Prüfbefehl nach A165 für pi (Abschnitt 7a) |
| `wb-gate pruefen --harness opencode --konfig <pfad>` | Prüfbefehl nach A165 für opencode (Abschnitt 7a) |

- Die Optionen von `pruefe` und `pruefen` stehen in beliebiger Reihenfolge, jede höchstens einmal, jede mit genau einem Wert.
  `--format` und `--ereignis` sind Pflicht; `--regeln` und `--melden` sind frei. Im Format `wb` gibt es nur `--ereignis vor`.
- Bei `pruefen` ist `--harness` Pflicht, dazu genau die zweite Option seines Harness: `--ordner` für copilot, `--huelle` für pi,
  `--konfig` für opencode. Der Wert von `--huelle` ist ein absoluter Pfad ohne einen Teil `..` (Abschnitt 7a). `--melden` gibt es
  bei `pruefen` nur für copilot: Die Hüllen von pi und opencode rufen `wb-gate` ohne `--melden` und melden bis nach dem Pilot nicht
  (OPEN 14, entschieden: (c); Abschnitt 8). Mit pi oder opencode ist `--melden` darum `gate.aufruf` (Fall G-1; Entscheid des
  Vertragsinhabers, 11.12.2026). Wird OPEN 14 neu entschieden, zieht der Prüfbefehl mit.
- **`--melden <ort>` (V, Abschnitt 15.3).** Der Wert ist ein Text von 2 bis 100 Byte, der mit `/` beginnt. Jeder andere Wert ist
  `gate.aufruf` (Fall G-51). Bei `pruefe` sendet das Programm mit der Option je Aufruf eine Zeile an den Ort; bei `pruefen` nennt sie
  den Ort, den die Hook-Einträge tragen müssen (Abschnitt 7). alt: beide Aufrufe ohne `--melden`, und „`--regeln` ist frei“.
- Jeder andere Aufruf endet mit rc 64, leerem stdout und der Zeile `wb-gate: gate.aufruf` auf stderr. Das Programm liest dann
  weder stdin noch eine Datei. Dazu zählen ein unbekannter Unterbefehl, eine unbekannte Option, ein fehlender Wert,
  `--version` mit weiterem Argument, `--format wb --ereignis nach`, ein Harness ohne Prüfbefehl (`claude`), die zweite Option
  eines anderen Harness (`--harness pi --ordner`, `--harness opencode --huelle`, `--harness copilot --konfig`), `pruefen
  --harness pi` ohne `--huelle`, ein relativer Wert von `--huelle` oder einer mit `..` und `--melden` mit pi oder opencode (Fall
  G-1). alt: „und `pruefen
  --harness pi` oder `--harness opencode` (Fall G-1). Den Prüfbefehl für pi und opencode legt G6 fest (OPEN 5).“
- **`--ereignis start` und `--ereignis nach` (Pilot, V):** Das Programm liest stdin bis zum Ende, höchstens bis zur Grenze und zur Frist,
  und verwirft es. Es endet immer mit rc 0 und leerem stdout und stderr, auch bei ungültiger Eingabe. Diese Hooks verlangt A65. Im Pilot
  haben sie keine Wirkung; ein Zähler folgt mit dem Meldekanal nach E4. Mit `--melden` senden sie danach die Zeile `gate.start` oder
  `gate.nach` an den Ort; rc, stdout und stderr bleiben gleich (Abschnitt 15.3, Fälle G-33 und G-53; alt: „G-49“).

## 3. Eingabe

stdin trägt genau ein JSON-Objekt in UTF-8. Für beide Formate gilt (V):

- Höchstens 8 388 608 Byte (8 MiB). Ein Byte mehr ergibt `gate.eingabe_gross`, ohne dass der Rest gelesen wird. Grund: `create`
  und `edit` schicken den Dateiinhalt mit.
- Strenges JSON: kein Text nach dem Objekt außer Leerraum, kein doppelter Schlüssel auf keiner Ebene, gültiges UTF-8. Sonst gilt
  `gate.eingabe`. Ein doppelter Schlüssel ist ein Fehler, weil zwei Leser verschieden entscheiden könnten.

### 3.1 Format `copilot` (preToolUse)

Die Hersteller-Doku nennt zwei Formen. Das Programm nimmt beide an:

| Form | Pflichtfelder | Werkzeugname | Argumente |
|---|---|---|---|
| camelCase (Ereignis `preToolUse`) | `toolName` (Text), `cwd` (Text) | Laufzeitname, etwa `create` | `toolArgs`: Objekt oder Text mit einem JSON-Objekt; fehlt es, gilt `{}` |
| snake_case (Ereignis `PreToolUse`, Form von VS Code und Claude Code) | `tool_name` (Text), `cwd` (Text) | Name von Claude Code, etwa `Write`; ein Laufzeitname gilt ebenso | `tool_input`: wie `toolArgs` |

- Trägt die Eingabe Felder beider Formen (`toolName` und `tool_name`), ist sie ungültig (`gate.eingabe`). Hat sie keines, ebenso.
- Weitere Felder (`sessionId`, `timestamp`, `hook_event_name` und künftige) werden nicht geprüft. Die Form ist offen, weil copilot
  Felder ergänzen darf.
- `toolArgs` als Text wird als JSON gelesen. Ist das Ergebnis kein Objekt, gilt `gate.eingabe` (Fall G-5).
- `cwd` muss ein absoluter Pfad sein (Abschnitt 5.3). Sonst gilt `gate.eingabe`.

### 3.2 Format `wb` (Hüllen von pi und opencode)

Eine Zeile mit genau diesen fünf Schlüsseln, geschlossene Form (V):

```json
{"fassung":1,"harness":"pi","werkzeug":"write","eingabe":{"path":"/home/beispiel/projekt/a.txt","content":"x"},"cwd":"/home/beispiel/projekt"}
```

| Feld | Form |
|---|---|
| `fassung` | Ganzzahl `1` |
| `harness` | `pi` oder `opencode` |
| `werkzeug` | Text: der Name, den der Harness meldet (pi: `event.toolName`; opencode: `input.tool`) |
| `eingabe` | Objekt: die Argumente des Aufrufs (pi: `event.input`; opencode: `output.args`) |
| `cwd` | absoluter Pfad: der Arbeitsordner (pi: `ctx.cwd`; opencode v1: `directory` aus dem Kontext des Plugins) |

Ein fehlendes, ein zusätzliches oder ein Feld mit falschem Typ ergibt `gate.eingabe`.

## 4. Werkzeugtabellen je Harness und Fassung

Jedes Werkzeug hat eine Klasse. Die Klasse entscheidet, was geprüft wird (Abschnitt 5). Namen werden byte-genau verglichen, mit
Groß- und Kleinschreibung. Ein Name, der nicht in der Tabelle seines Harness steht und kein MCP-Werkzeug nach Abschnitt 5.2 ist,
wird mit `gate.werkzeug_unbekannt` abgelehnt (E5, A89).

| Klasse | Prüfung |
|---|---|
| `lesen` | keine; erlaubt |
| `sonst` | keine; erlaubt |
| `schreiben` | Pfadfeld muss ein nicht leerer Text sein (sonst `gate.argumente`) und unter `cwd` liegen (sonst `gate.pfad_ausserhalb`) |
| `shell` | Feld `command` muss ein Text sein (sonst `gate.argumente`) und darf nicht mit einem Eintrag der Sperrliste beginnen (sonst `gate.befehl_gesperrt`) |

Ein Lesezugriff außerhalb des Arbeitsordners ist im Pilot erlaubt. Die Grenze für das Lesen ist der Einschluss (hergeleitet aus dem
Plan; Fall `view-ausserhalb-ist-frei`).

### 4.1 copilot (Tabelle 1, geprüft gegen die Hersteller-Doku; Pilot 1.0.116, lokal 1.0.120)

| Laufzeitname | Name von Claude Code | Klasse | Pfadfeld |
|---|---|---|---|
| `view` | `Read` | `lesen` | – |
| `glob` | `Glob` | `lesen` | – |
| `grep`, `rg` | `Grep` | `lesen` | – |
| `create` | `Write` | `schreiben` | `path` |
| `edit`, `str_replace_editor` | `Edit` | `schreiben` | `path` |
| `bash`, `powershell` | `Bash` | `shell` | – |
| `ask_user` | `AskUserQuestion` | `sonst` | – |
| `task` | `Agent`, `Task` | `sonst` | – |
| `web_fetch` | `WebFetch` | `sonst` | – |
| `web_search` | `WebSearch` | `sonst` | – |
| `update_todo` | `TodoWrite` | `sonst` | – |

- `apply_patch` steht in der Doku unter `Edit`, trägt aber kein Pfadfeld. Das Gate kann den Pfad darum nicht prüfen. Es fehlt
  in der Tabelle und wird abgelehnt (V; Fall `copilot-apply-patch`).
- Gemessen an der Doku: die Namen, die Zuordnung zu Claude Code und dass ein Name von Claude Code in der snake_case-Form gemeldet wird.
  Hergeleitet: die Pfadfelder `path` für `create`, `edit` und `str_replace_editor` (aus dem Plan) und dass `tool_input` dieselben
  Felder trägt wie `toolArgs`. Die Messung folgt am Firmenlaptop (OPEN 4).

### 4.2 pi (Tabelle 1; Pilot 1.7.0 unter Windows, lokal 1.8.0)

| Name | Klasse | Pfadfeld |
|---|---|---|
| `read`, `grep`, `find`, `ls` | `lesen` | – |
| `write`, `edit` | `schreiben` | `path` |
| `bash`, `powershell` | `shell` | – |

- Gemessen: die eingebauten Werkzeuge nach der mitgelieferten Doku von pi 1.8.0 (`the previous implementation`, Abschnitt „Overriding Built-in
  Tools“) und das Feld `path` von `read` (dort, Handler `tool_call`). Vertrag `start` hat für pi 1.6.1 die angebotenen Werkzeuge
  `read`, `bash`, `edit` und `write` gemessen.
- Hergeleitet: das Pfadfeld `path` für `write` und `edit`; dass pi 1.7.0 dieselben Namen hat. Die Prüfung gegen 1.7.0 folgt mit G5
  (OPEN 4).
- MCP-Werkzeuge von pi heißen `mcp__<server, - als _>__<werkzeug>`. Gemessen mit pi 1.7.0 und 1.8.0 und `-e builtin:mcp`: Das
  Modell und der Handler `tool_call` sehen für den Server `such-mcp` den Namen `mcp__such_mcp__brain_suche`. Erlaubt ist nur das
  Werkzeug des eigenen Servers (Abschnitte 5.2 und 5.4). alt: „pi hat keine MCP-Werkzeuge im Pilot (Vertrag `start`, Werkzeugliste
  von pi 1.6.1).“

### 4.3 opencode 1.19.5 (Tabelle 1, E6)

| Name | Klasse | Pfadfeld |
|---|---|---|
| `read`, `glob`, `grep` | `lesen` | – |
| `write`, `edit` | `schreiben` | `filePath` |
| `bash` | `shell` | – |
| `question`, `skill`, `task`, `todowrite`, `webfetch` | `sonst` | – |

- Gemessen: die elf Namen, die opencode 1.19.5 dem Modell anbietet (Vertrag `start`, Abschnitt mit der Werkzeugliste je Harness).
  Das Feld `filePath` von `read` zeigt das Beispiel der Plugin-API v1 auf der Migrationsseite (`output.args.filePath`).
- Hergeleitet: `filePath` für `write` und `edit`. Die Messung folgt mit M4 (OPEN 1).
- opencode 2.x hat andere Namen (etwa `shell`). Eine Tabelle für 2.x folgt nach dem Pilot mit eigener Messung (E6).

### 4.4 Neue Fassung eines Harness

Die Tabellen gelten je Harness, nicht je Fassung, weil das Ereignis die Fassung nicht nennt. Das Paket legt die Fassung jedes Harness
fest (Vertrag `start`). Wechselt sie, prüft der Wechsel die Tabelle gegen die neue Fassung, und die Tabelle bekommt eine neue
Nummer (E5, A193). Ein neues Werkzeug wird bis dahin abgelehnt.

## 5. Entscheidung

### 5.1 Prüfreihenfolge (V)

Die erste zutreffende Stufe entscheidet:

| Stufe | Prüfung | Code |
|---|---|---|
| 1 | Aufruf gültig (Abschnitt 2) | `gate.aufruf` |
| 2 | mit `--regeln`: Regeldatei lesbar und gültig (Abschnitt 5.4) | `gate.regeln` |
| 3 | stdin höchstens 8 MiB | `gate.eingabe_gross` |
| 4 | stdin ist strenges JSON, ein Objekt, in der Form des Formats (Abschnitt 3) | `gate.eingabe` |
| 5 | Werkzeug in der Tabelle des Harness (für copilot: Laufzeitname oder Name von Claude Code) | weiter mit Stufe 7 |
| 6 | sonst: MCP-Werkzeug des eigenen Servers der festen Vorgabe oder eines Servers aus `mcp` der Regeln (Abschnitt 5.2) | erlaubt |
| 6a | sonst | `gate.werkzeug_unbekannt` |
| 7 | Klasse `schreiben`: Pfadfeld ist ein nicht leerer Text | `gate.argumente` |
| 8 | Klasse `schreiben`: Pfad liegt unter `cwd` (Abschnitt 5.3) | `gate.pfad_ausserhalb` |
| 9 | Klasse `shell`: Feld `command` ist ein Text | `gate.argumente` |
| 9a | Klasse `shell`: `gate::push::pruefe_befehl` findet im Befehl keinen Treffer (Vertrag `export-tor`, Abschnitt 13.2); ein Treffer beendet die Prüfung | `gate.push_git_config_env`, `gate.push_hookpfad`, `gate.push_no_verify`, `gate.push_unklar`, `gate.commit_no_verify` |
| 10 | Klasse `shell`: Befehl beginnt mit keinem Eintrag der Sperrliste (Abschnitt 5.4) | `gate.befehl_gesperrt` |
| 11 | sonst | erlaubt |

Stufe 9a ist die Annahme G1 des Vertrags `export-tor`. Sie steht vor der Sperrliste: Ein Befehl mit Treffer beider Stufen ergibt
den Code der Stufe 9a (Fall G-48). alt: ohne Stufe 9a, auf Stufe 9 folgte Stufe 10.

**`git commit --no-verify` (Entscheid des Vertragsinhabers, 14.12.2026; Vertrag `export-tor`, OPEN 6).** Stufe 9a weist auch einen
git-Aufruf mit Unterbefehl `commit` ab, der `--no-verify`, einen Anfang davon mit mindestens 8 Zeichen oder `-n` allein oder in einem
Bündel kurzer Optionen trägt (`-an`, `-nm`), mit `gate.commit_no_verify` (Rang 5 in Abschnitt 13.2 des Vertrags `export-tor`). Der
Wert einer Option zählt nicht als Option: `git commit -m "-n"` und `git commit -mn` gehen weiter zu Stufe 10, ebenso `git commit
--amend`, `git commit -m x` und `git log -n 3`. Wie bei `push` gilt das auch nach `git -C <ordner>` und `git -c <name>=<wert>`.
Grund: git überspringt mit `--no-verify` den Hook `pre-commit`, der A77 vor dem Commit prüft. alt: Stufe 9a prüfte nur `push`.

**Weitere Wege ohne Hook (Entscheid des Vertragsinhabers, 14.12.2026; Vertrag `export-tor`, Abschnitt 13.2 und OPEN 4).** Stufe 9a
weist mit den bisherigen Codes auch ab: eine Zuweisung an `GIT_DIR`, `GIT_COMMON_DIR` oder `GIT_WORK_TREE` im Befehl und die
globalen Optionen `git --git-dir` und `git --work-tree` (`gate.push_git_config_env`; `git -C <ordner>` bleibt erlaubt); `git config` mit Entfernen oder Umbenennen von `core`, `include` oder `includeIf.<…>`, mit `--edit` oder
mit `-f` auf `config` oder `config.worktree`, und jeden git-Aufruf, der `extensions.worktreeConfig` nennt (`gate.push_hookpfad`);
`git send-pack` (`gate.push_no_verify`); im Argument von `push` die Zeichen `{`, `*`, `?` und `[` außerhalb von Anführungszeichen
(`gate.push_unklar`); im Argument von `commit` ein Wort, das die Shell auflöst, und `git commit-tree` (`gate.commit_no_verify`). Das
Programm `git-<unterbefehl>` des Exec-Pfads zählt als git-Aufruf. Die Codeliste bleibt gleich (Abschnitt 15.3). `git update-ref`,
`git -C x commit`, `GIT_AUTHOR_NAME=… git commit` und `git commit -m "Text mit [x]"` gehen weiter zu Stufe 10. Die Fälle stehen im
Vertrag `export-tor` (`g-…`) und laufen über `tests/push.rs`; G-48 bleibt bei 32 Proben. alt: diese Wege liefen durch Stufe 9a.

**Exec-Ordner, Werte der Befehlsebene und `http-push` (Entscheide des Vertragsinhabers, 14.12.2026; Vertrag `export-tor`,
Abschnitt 13.2).** Stufe 9a weist zusätzlich ab: eine Zuweisung an `GIT_EXEC_PATH` und die globale Option `git --exec-path=<ordner>`
mit Wert (`gate.push_git_config_env`), denn git stellt seinen Exec-Ordner vor `PATH`, und ein eigener Ordner bestimmt, welches
Programm der Hook als `git` startet; `git --exec-path` ohne Wert gibt nur den Ordner aus und geht weiter zu Stufe 10. Einen Wert von
`-c` oder `--config-env`, der `$`, `` ` `` oder `%` trägt oder ein Zeichen, das die Shell außerhalb von Anführungszeichen auflöst,
weist sie bei jedem Unterbefehl mit `gate.push_unklar` ab, denn sein Name ist vor der Shell nicht bekannt; ein Wert, der
`core.hooksPath` nennt, bleibt `gate.push_hookpfad`. `git http-push` ergibt wie `send-pack` `gate.push_no_verify`. G-48 hat dafür
sieben Proben mehr, 39 statt 32: `git-common-dir-commit`, `git-dir-commit`, `git-exec-path-push`, `c-mit-ersetzung-commit`,
`send-pack`, `http-push` und die Gegenprobe `gegen-exec-path-ohne-wert`, je im Format `wb` mit pi. alt: „G-48 bleibt bei 32 Proben“.

**Zweites Review der Stufe 9a (Entscheide des Vertragsinhabers, 15.12.2026; Vertrag `export-tor`, Abschnitt 13.2).** Ein Wert von
`-c` oder `--config-env` mit einem Wort der Shell, auch `"$x"`, ergibt seitdem `gate.push_hookpfad` (alt: `gate.push_unklar`), ebenso
ein Argument von `git config` mit einem Wort der Shell und jeder eindeutige Anfang von `--edit`, `--remove-section`,
`--rename-section` und `--file`. Rang 1 zählt jede Form, die `GIT_DIR`, `GIT_COMMON_DIR`, `GIT_WORK_TREE` oder `GIT_EXEC_PATH` setzt
(`+=`, `:=`, Anführungszeichen um den Namen, `read`, `export`, die Formen von PowerShell); eine andere Nennung, die weder liest noch
entfernt, ist `gate.push_unklar`. Die Helfer `remote-http`, `remote-https`, `remote-ftp` und `remote-ftps` ergeben wie `send-pack`
`gate.push_no_verify`; `Git-<unterbefehl>` mit `git-` in anderer Schreibweise ist ein Aufruf von `git`. Für `cmd` und PowerShell
entfernt die Stufe `^` und zählt `%` und `@` an der Stelle einer Option. Eine Befehlsersetzung in `"…"` nimmt sie ganz in das Wort,
mit Here-Dokument; `git commit -m "$(cat <<'EOF' … EOF )"` geht durch. Ein Here-String (`<<<`) hat keinen Textkörper, und `case`
oder ein Kommentar zählt auch direkt nach einer verschachtelten `$(` (alt: `<<<` galt als Here-Dokument, und `case` nach `$(` blieb
ungelesen; das Wort konnte dann eine Option hinter der Ersetzung verdecken). `<<` innerhalb von `((` schiebt und beginnt kein
Here-Dokument; die Ersetzung gilt dann als eine ohne sicheres Ende, und ihr Wort ist frei (fail closed): `git push origin
"$((1<<2))"` ergibt `gate.push_unklar`, `git commit -m "$((1<<2))"` ergibt `gate.commit_no_verify` (alt: `<<` galt auch dort als
Here-Dokument, und `git commit -m "$((1<<2 … ))" -n` konnte `-n` verdecken). Dasselbe gilt innerhalb einer Ersetzung für `<<` in
`$[…]` und in `${…}`; eine `)` in diesen Klammern beendet die Ersetzung nicht (alt: `<<` galt dort als Here-Dokument, und die erste
`)` beendete die Ersetzung). `#` am Anfang eines Worts in `((`, auch `##a` von zsh, ist dort kein Kommentar, und die Ersetzung hat
kein sicheres Ende (alt: ein Kommentar bis zum Zeilenende). Drei weitere Formen sind fail closed (Entscheid des
Vertragsinhabers, 15.12.2026). (a) `name[…]` in einer Ersetzung: bash liest es je nach Stelle als einen Index oder als Wörter. Steht
in der Klammer `<<`, `)`, ein Zeilenende oder am Anfang eines Worts `#` oder `case`, hat die Ersetzung kein sicheres Ende (alt: `<<`
in `a[1<<2]=x` galt als Here-Dokument). (b) `$'…'` mit `\'` in einer Ersetzung: bash liest `\'` als Zeichen, sh als Ende; die
Ersetzung hat kein sicheres Ende (alt: `\'` beendete den Text). (c) `"` in `${…}` in `"…"`, etwa `"${x:-"a"}"`: bash beginnt dort
einen neuen zitierten Text. In einer Ersetzung gibt es kein sicheres Ende, und außerhalb ist das Wort frei, sodass `git commit -m
"${x:-"a"}"` `gate.commit_no_verify` ergibt (alt: das `"` beendete den zitierten Text und konnte `-n` dahinter verdecken).
Unit-Tests: `index_hinter_einem_namen`, `rueckstrich_in_dollar_anfuehrung`, `anfuehrung_in_klammern_in_anfuehrung`,
`here_string_ohne_rumpf`,
`verschachtelte_ersetzung_beginnt_ein_wort`, `schieben_in_einer_rechnung`, `schieben_in_eckigen_klammern`,
`schieben_in_geschweiften_klammern`, `raute_in_einer_rechnung`. G-48 hat dafür acht Proben mehr, 47 statt 39:
`config-abkuerzung`, `c-aus-variable`, `git-dir-plus`, `ersetzung-mit-anfuehrung`, `remote-https`, `git-andere-schreibweise`,
`powershell-array` und die Gegenprobe `gegen-heredoc`, je im Format `wb` mit pi; `c-mit-ersetzung-commit` erwartet seitdem
`gate.push_hookpfad`. alt: 39 Proben, `c-mit-ersetzung-commit` mit `gate.push_unklar`.

**Formen der Shell (drittes Review der Stufe 9a, Gruppen B1 bis B13, und vier offene Formen des zweiten Reviews; Entscheide
des Vertragsinhabers, 15.12.2026).** Stufe 9a liest einen Befehl in diesen Formen so, wie die Shell ihn liest. Wo zwei Shells ihn
verschieden lesen oder die Stufe den Text nicht sicher lesen kann, ist er fail closed.

- B1: `<` und `>` beenden ein Wort wie ein Leerzeichen; `<<<` ist ein Operator. `git push origin main --no-verify>/dev/null` ergibt
  `gate.push_no_verify`, `git commit -m y -n2>&1` ergibt `gate.commit_no_verify`. `git push origin main >/dev/null 2>&1` geht weiter
  zu Stufe 10. alt: das Zeichen gehörte zum Wort, und `--no-verify>/dev/null` war keine Option.
- B2: `\` am Zeilenende verbindet die Zeilen auch mitten im Wort und in `"…"`. `git push --no-ver\⏎ify origin main` ergibt
  `gate.push_no_verify`. alt: der Zeilenumbruch blieb im Wort.
- B3: Ein Wert von `-C` oder `--namespace`, den die Shell auflöst, und jede globale Option, die die Shell auflöst, ergeben
  `gate.push_unklar`, denn sie können mehrere Wörter werden: `git -C {.,-c,core.hooksPath=/leer} commit -m y`, `git -C $x push
  origin main`, `git --namespace=$x push origin main`. `git -C "$x" commit -m y` und `git -C sub commit -m y` gehen weiter zu Stufe
  10 (B13: `git -C` bleibt erlaubt). alt: `git -C $x …` ging weiter zu Stufe 10.
- B4: Die Wörter nach `eval`, `Invoke-Expression` und `iex` liest die Stufe noch einmal als einen Text: `eval "git commit" -n -m x`
  ergibt `gate.commit_no_verify`. Ein Wort mit `\` außerhalb von Anführungszeichen liest sie noch einmal wie ein zitiertes Wort: `sh
  -c git\ commit\ -n\ -m\ x` ergibt `gate.commit_no_verify`. Nach `xargs` hängt die Shell unbekannte Wörter an: `config` ergibt
  `gate.push_hookpfad`, `push` und ein git-Aufruf ohne Unterbefehl ergeben `gate.push_unklar`, `commit` ohne `--` ergibt
  `gate.commit_no_verify` (`printf -- -n | xargs git commit -m x`). `echo a | xargs git add` geht weiter zu Stufe 10.
- B5: Ein Text mit `#` am Anfang eines Worts oder mit `<<` außerhalb von Anführungszeichen liest die Stufe zweimal: als Zeichen
  und so, wie bash ihn liest, mit Kommentar bis zum Zeilenende und mit dem Textkörper eines Here-Dokuments für sich. Es zählt der
  höhere Code; ein Anführungszeichen im Kommentar oder im Textkörper verschiebt so kein späteres. `# it's⏎git commit -m 'a b' -n`
  und `cat <<E⏎it's⏎E⏎git commit -m 'a b' -n` ergeben `gate.commit_no_verify`. Der Textkörper wird auch geprüft, denn eine Shell
  kann ihn lesen (`bash <<E`); ebenso ein Kommentar in der ersten Lesart: `# git commit -n` ergibt `gate.commit_no_verify`. alt:
  beides war Befehlstext, und `'` darin verdeckte `-n` dahinter.
- B6: Jenseits der Tiefe 3 ist ein Text, der `git` und `commit`, `config` oder `hooksPath` enthält, `gate.push_unklar`, außer im
  Textkörper eines Here-Dokuments: `bash -c "bash -c 'bash -c \"git commit -n -m x\"'"`. alt: dort zählte nur `push`; die Tests
  `tiefe_drei` erwarten seitdem für `a "b 'c \"git commit -n\"'"` `gate.push_unklar` (alt: erlaubt).
- B7: Den Wert eines Alias prüft die Stufe wie einen git-Aufruf, mit `!` am Anfang wie einen Befehl der Shell, auch unter dem
  Namen eines bekannten Unterbefehls: `git -c alias.flow='commit -n' flow -m x` und `git config alias.flow 'commit -n'` ergeben
  `gate.commit_no_verify`, `git config --global alias.p '!git push --no-verify'` ergibt `gate.push_no_verify`. Ein Alias aus
  `--config-env` hat einen unbekannten Wert und ergibt `gate.push_unklar`. `git config alias.st status` geht weiter zu Stufe 10.
- B8: `git for-each-repo` führt die Wörter nach `--config`, `--keep-going` und `--` als git-Aufruf aus: `git -c x.y=/pfad
  for-each-repo --config=x.y commit -n -m x` ergibt `gate.commit_no_verify`. Ein zweites `for-each-repo` darin ergibt
  `gate.push_unklar`, damit die Zeit linear bleibt. alt: der Unterbefehl ging ungelesen weiter zu Stufe 10.
- B9: Rang 1 liest einen Text mit `_` ein zweites Mal ohne `'`, `"`, `\`, `^` und `` ` ``: `export G''IT_DIR=/x`, `export
  G\IT_DIR=/x` und `` $env:GIT_DI`R='x' `` ergeben `gate.push_git_config_env`. alt: nur der rohe Text zählte.
- B10: Ein Programmwort, das die Shell auflöst (`$x`, `/usr/bin/gi?`, `{git,push,--no-verify}`), ergibt `gate.push_unklar`, wenn
  ein späteres Wort des Befehls `push`, `commit`, ein Anfang von `--no-verify` oder ein Wert für `core.hooksPath` ist: `x=git; $x
  commit -n -m y`. Die Wörter vor dem Programm (`sudo`, `env`, `if`, Zuweisungen, Optionen) zählen nicht als Programmwort. Im
  Textkörper eines Here-Dokuments gilt das nicht. `$EDITOR datei`, `$x status` und `echo $x push` gehen weiter zu Stufe 10.
- B11: Ein git-Aufruf in einem Befehl, der mit `Start-Process`, `saps` oder `start` beginnt, ergibt `gate.push_unklar`, denn dort
  stehen die Wörter für git auch vor dem Wort von git: `Start-Process -ArgumentList 'push --no-verify' -FilePath git`.
  `Start-Process notepad` geht weiter zu Stufe 10.
- B12: Eine Ersetzung in Backticks endet am nächsten Backtick ohne `\` davor, auch in `"…"`; Anführungszeichen darin zählen nicht.
  Ihren Text prüft die Stufe als eigene Befehle, und das Wort um sie ist frei. `` echo `git commit -n -m x` `` und ``git commit -m
  "`echo "'"`" -n -m "'"`` ergeben `gate.commit_no_verify`. Ohne Ende ist das Wort frei. alt: ein Backtick war ein Zeichen des Worts.
- B13: keine Änderung; `git -C` bleibt erlaubt. Zu `git --bare` gibt es keinen Entscheid (OPEN).
- OPEN 1 (a): `\` am Zeilenende vor `#` am Anfang eines Worts in `$(…)`: bash 3.2.57 liest `#` als Zeichen, zsh als Kommentar
  (gemessen 15.12.2026). Die Ersetzung hat kein sicheres Ende. Sonst verbindet `\` am Zeilenende die Zeilen auch in `$(…)` und
  lässt den Anfang des Worts, wie er war; so zählt `case` nach `\⏎` am Wortanfang wie ohne.
- OPEN 1 (b): Backticks in `"…"` wie B12.
- OPEN 1 (c): Ein Zeilenende in `${…}`, `$[…]`, `"…"` oder Backticks innerhalb von `$(…)` hinter einem offenen Here-Dokument: wo
  sein Textkörper beginnt, ist nicht sicher (bash und zsh melden `bad substitution` für `${` mit Zeilenende, gemessen 15.12.2026).
  Die Ersetzung hat kein sicheres Ende.
- OPEN 1 (d): `'` in `${…}` in `"…"`: bash liest es nach `#`, `%` und anderen Operatoren als Anführungszeichen
  (`"${x#'a'}"`, gemessen 15.12.2026). In einer Ersetzung hat es kein sicheres Ende, außerhalb ist das Wort frei: `git commit -m
  "${x#'$('}" -n -m ')'` ergibt `gate.commit_no_verify`.
- Zeit: Mehr als 16 git-Aufrufe in einem Befehl ergeben `gate.push_unklar` (fail closed), denn jeder liest die Wörter nach ihm, und
  die Zeit wüchse sonst mit dem Quadrat ihrer Zahl. Die Form `git commit git commit …` mit 8 MiB bleibt so in der Frist (Abschnitt
  14, G4). alt: ohne Grenze.

Unit-Tests: `umleitung_am_wort`, `rueckstrich_am_zeilenende_im_wort`, `wert_von_c_aus_der_shell`,
`woerter_die_die_shell_zusammensetzt`, `kommentar_und_here_dokument`, `tiefe_drei`, `wert_eines_alias`, `fuer_jedes_repo`,
`rang_1_name_mit_zeichen_der_shell`, `programmwort_der_shell`, `start_process`, `rueckwaertsstriche`,
`weitere_formen_ohne_sicheres_ende` und `grosser_text_in_der_frist`; `zeichen_der_expansion` erwartet für ein Wort mit Backticks
seitdem zwei Befehle (alt: ein Wort `` `m` ``). G-48 hat dafür 17 Proben mehr, 64 statt 47: `umleitung-am-wort`,
`rueckstrich-am-zeilenende`, `wert-von-c-aus-der-shell`, `eval-zusammengesetzt`, `xargs`, `kommentar-mit-anfuehrung`,
`here-dokument-mit-anfuehrung`, `rueckwaertsstriche`, `rueckwaertsstriche-in-anfuehrung`, `tiefe-vier-commit`,
`alias-unter-bekanntem-namen`, `fuer-jedes-repo`, `rang-1-name-mit-anfuehrung`, `programmwort-der-shell`, `start-process`,
`anfuehrung-in-klammern-in-anfuehrung` und die Gegenprobe `gegen-programmwort-der-shell`, je im Format `wb` mit pi. alt: 47 Proben.

Über allen Stufen steht die Frist (Abschnitt 6.3). Eine Panik beantwortet ein Panik-Hook, kein `catch_unwind` (Entscheid des
Orchestrators, 04.12.2026). Der Hook läuft vor dem Abwickeln und auch vor einem Abbruch; die Antwort ist mit `panic = "unwind"` und
`panic = "abort"` gleich. alt: „Eine Panik in der Programmhülle wird gefangen und ergibt `gate.intern`.“

- `pruefe --ereignis vor`: Im Format `copilot` schreibt der Hook die Ablehnung `gate.intern` und endet mit rc 2, im Format `wb` mit
  rc 70 (Abschnitt 6.2). Er schreibt nur, solange `ENTSCHIEDEN` nicht gesetzt ist, also weder die Entscheidung noch der Wächter
  geschrieben hat. Sonst schreibt er nichts und endet mit dem rc einer Zeile ohne Leser (Abschnitt 6.1: `copilot` 2, `wb` 70).
- `pruefe --ereignis nach` und `start`: rc 0 ohne Ausgabe, wie jedes andere Ende dieser Ereignisse.
- Ohne Format (Prüfbefehl, `--version`, ungültiger Aufruf): rc 70, stdout leer, stderr `wb-gate: gate.intern` (Nachtrag des Baus).
- Der Hook schreibt nichts von der Panik selbst: keine Meldung, keinen Ort, keinen Pfad, keinen Wert der Eingabe (G-16).
- Er endet immer: Eine zweite Panik in einem anderen Faden, etwa im Wächter und im Hauptfaden zugleich, wartet, bis die erste den
  Prozess beendet. Scheitert sein Schreiben, endet er mit demselben rc (2 oder 70). Eine Panik im Hook selbst bricht das Programm
  ab (Laufzeit von Rust).
- Fälle: `tests/panik.rs` gegen das gebaute Programm, mit Feature `pruefbau`, auch gegen einen Bau mit `panic = "abort"`; dazu die
  Kind-Prozesse im Test von `src/programm.rs`. Die Panik-Stellen stehen nur hinter `cfg(test)` und dem Feature `pruefbau`; der
  Paketbau setzt keines davon, und `paket/bau.py` lehnt `pruefbau` im Auslieferungsbau ab.

### 5.2 MCP-Werkzeuge

Ein Name, der nicht in der Tabelle steht, ist ein MCP-Werkzeug des Servers `s`, wenn `s` in `mcp` der Regeln steht und der Name die Form
`<s><trenner><werkzeug>` hat, mit `<werkzeug>` nach `^[A-Za-z0-9][A-Za-z0-9._-]{0,127}$`. Der Trenner ist bei copilot `-` und
bei opencode `_` (V, hergeleitet; Messung M5, OPEN 2). pi hat keinen Trenner; für pi nennt die Regeldatei keinen Server. Ein
MCP-Werkzeug ist erlaubt. Ob es liest oder schreibt und ob es eine Freigabe braucht, entscheiden Hub und Stelle (A89, A90). Das Gate
verdoppelt das nicht. Ohne Regeldatei ist `mcp` leer; dann ist nur das Werkzeug des eigenen Servers erlaubt. alt: „pi hat keinen
Trenner und damit keine MCP-Werkzeuge.“ und „Ohne Regeldatei ist `mcp` leer, und jedes MCP-Werkzeug wird abgelehnt.“

**Eigener Server `such-mcp` (V, Entscheid des Orchestrators, 08.12.2026).** Die feste Vorgabe (Abschnitt 5.4) erlaubt die Werkzeuge
des eigenen Servers `such-mcp` in diesen Formen, byte-genau, mit `<werkzeug>` nach derselben Form wie oben:

| Harness | Name | gemessen |
|---|---|---|
| opencode 1.19.5 | `such-mcp_<werkzeug>` | `such-mcp_brain_suche` im Modell und im Hook `tool.execute.before` |
| pi 1.7.0, 1.8.0 | `mcp__such_mcp__<werkzeug>` (Regel `mcp__<server, - als _>__<werkzeug>`) | `mcp__such_mcp__brain_suche` im Modell und im Handler `tool_call` |
| copilot | keiner | Der Name ist nicht gemessen. Bis dahin bleibt jeder Name `gate.werkzeug_unbekannt` (OPEN 13) |

- Abgelehnt mit `gate.werkzeug_unbekannt` werden etwa ein anderer Server (`mcp__fremd__…`, `fremd_…`), ein Server mit Zusatz
  (`mcp__such_mcp_x__…`, `such-mcp-x_…`), ein fehlender Werkzeugteil (`mcp__such_mcp__`), ein Werkzeugteil mit `_` vorn, nur ein
  Unterstrich nach dem Server, `such-mcp` mit `-` im pi-Namen, Groß- und Kleinvarianten und der Name des anderen Harness (Fall G-49).
- Für pi gilt nur der eigene Server, kein Server der Regeldatei. Die Regel `- als _` bildet `a-b` und `a_b` auf denselben Namen ab,
  und wie pi andere Zeichen umsetzt, ist nicht gemessen.
- **Grenze.** Das Gate sieht nur den Namen. Ein fremder Server, den eine Konfiguration unter dem Schlüssel `such-mcp` einträgt, ergibt
  denselben Werkzeugnamen; bei pi auch ein Server `such_mcp`. Das Gate kann ihn nicht von dem Server unterscheiden, den der Start
  einrichtet. Erlaubt sind auch Namen eines Servers, dessen Name am Präfix weitergeht, denn `_` ist im Werkzeugteil erlaubt. Bei
  opencode ergibt Server `such-mcp_x` mit Werkzeug `y` den Namen `such-mcp_x_y`; nach dem Präfix bleibt `x_y`. Bei pi ergeben Server
  `such-mcp__x` und `such_mcp__x` mit Werkzeug `y` den Namen `mcp__such_mcp__x__y`; nach dem Präfix bleibt `x__y`. Am Namen sind
  diese Server vom eigenen nicht zu unterscheiden (Proben `opencode-praefix-server-nicht-unterscheidbar` und
  `pi-praefix-server-nicht-unterscheidbar` in G-49). Ausgeschlossen werden sie allein durch den Start, der jeden fremden Server
  ausschließt, nicht nur einen gleichnamigen. Das sichert der Vertrag `start` (`rust/spec/start/README.md`): für opencode der Absatz
  „Kein zweiter Server mit dem Namen `such-mcp`“, für pi der Abschnitt „Suchwerkzeug bei pi“ mit dem Absatz „Maßnahmen gegen einen
  fremden Server `such-mcp`“. Das Gate sichert es nicht. alt: „Dass nur dieser Server unter dem Namen läuft, sichert der Start
  (Vertrag `start`, `rust/spec/start/README.md`, Schritt 8), nicht das Gate.“

**Hub-Server `werkbank` (Nachtrag 18.12.2026, Entscheid des Orchestrators: der MCP-Hub kommt in die erste Fassung).** Jede MCP-Datei
der Sitzung bekommt genau einen Eintrag `werkbank`, den Shim zum MCP-Hub der Sitzung (Vertrag `mcp-hub`, Abschnitt 9; Vertrag
`dienst`, Nachtrag „MCP-Hub je Sitzung“). Die feste Vorgabe erlaubt seine Werkzeuge wie die des eigenen Servers, in denselben Formen:
opencode `werkbank_<werkzeug>`, pi `mcp__werkbank__<werkzeug>`, copilot keiner (OPEN 13). Die Werkzeugnamen des Hubs haben die Form
`<server>__<werkzeug>` (Vertrag `mcp-hub`, Abschnitt 3); sie passen in die Form des Werkzeugteils. Grund: Ohne diese Vorgabe wiese das
Gate jedes Werkzeug des Hubs ab, und die Firma hätte ohne eigene Regeldatei keine MCP-Werkzeuge. Das Gate verdoppelt die Prüfung nicht:
Jeder Aufruf geht durch Hub, Stelle (Inventar, Klasse, Freigabe) und Halter. Abgelehnt werden dieselben nahen Namen wie beim eigenen
Server (Test `hub_server_in_der_vorgabe` in `rust/crates/gate/src/kern.rs`). Die Grenze oben gilt sinngemäß; den fremden Server unter
dem Namen `werkbank` schließt der Start aus, der genau diesen einen Eintrag schreibt (Vertrag `start`, Nachtrag 18.12.2026).

Abweichung vom Plan: Der Plan sah einen eigenen Code `gate.mcp_unbekannt` vor. Ein Werkzeug eines unbekannten Servers lässt sich aber
nicht verlässlich von einem unbekannten eingebauten Werkzeug unterscheiden, weil die Trenner auch in eingebauten Namen vorkommen
(`web_fetch`). Beide ergeben darum `gate.werkzeug_unbekannt` (Fall G-8).

### 5.3 Pfade (V)

Der Vergleich ist rein lexikalisch. Das Gate löst keine Verknüpfung auf und fragt kein Dateisystem. Die Grenze bleibt der Einschluss.
Die Regeln hängen nur an der Schreibung, nicht an der Plattform. So ergibt dieselbe Eingabe unter Linux und Windows dieselben
Bytes (G-23).

1. Ein einzelnes `@` am Anfang des Pfads wird entfernt. Manche Modelle setzen es; pi entfernt es ebenso (Doku von pi).
2. Form des Pfads:
   - POSIX-absolut: beginnt mit `/`, aber nicht mit `//`.
   - Windows-absolut: `^[A-Za-z]:[\\/]`.
   - Abgelehnt mit `gate.pfad_ausserhalb`: Beginn mit `\` (auch ein einzelnes `\`, unter Windows die Wurzel des Laufwerks;
     auch UNC und Geräte wie `\\?\`) oder `//`, Beginn mit `~`, ein Laufwerk ohne Trenner (`C:x`) und ein NUL-Zeichen.
     Nachtrag des Baus (G2): Ein einzelnes `\` am Anfang galt sonst als relativ und läge nach dem Anhängen an `cwd` innen, obwohl
     Windows es an die Wurzel des Laufwerks hängt. alt: „Beginn mit `\\` oder `//` (UNC und Geräte wie `\\?\`), Beginn mit
     `~`, ein Laufwerk ohne Trenner (`C:x`) und ein NUL-Zeichen.“ Ein `cwd` mit NUL ist ungültig (`gate.eingabe`); alt: ohne diesen Satz.
   - Alles andere ist relativ.
3. `cwd` muss POSIX-absolut oder Windows-absolut sein, sonst gilt `gate.eingabe`.
4. Ein relativer Pfad wird an `cwd` gehängt, in der Form von `cwd`. Ein absoluter Pfad der anderen Form als `cwd` liegt außerhalb.
5. Normalisierung:
   - POSIX: an `/` teilen.
   - Windows: nach `X:` an `\` und `/` teilen; den Laufwerksbuchstaben groß schreiben.
   - Leere Teile und `.` fallen weg. `..` entfernt den vorigen Teil; an der Wurzel bleibt es ohne Wirkung.
   - Windows: Ein Teil, der auf `.` oder Leerzeichen endet und nicht `.` oder `..` ist, liegt außerhalb. Windows kürzt solche Namen
     selbst, und ein Vergleich könnte sonst täuschen.
6. Der Pfad liegt unter `cwd`, wenn seine Teile mit den Teilen von `cwd` beginnen. Unter Windows wird dabei ASCII ohne Groß- und
   Kleinschreibung verglichen, unter POSIX byte-genau. `cwd` selbst zählt als innen.

### 5.4 Regeln (Pilot)

**Feste Vorgabe (V).** Sie steht im Programm. Keine Datei und keine Ebene hebt sie auf:

- Sperrliste: `rm -rf /`, `rm -fr /`, `sudo`, `su`.
- `mcp`: leer.
- Eigener Server: Die Werkzeuge von `such-mcp` sind für pi und opencode erlaubt, in den Namensformen aus Abschnitt 5.2; für copilot
  erst, wenn sein Name gemessen ist. Jeder andere Server bleibt `gate.werkzeug_unbekannt`. Das Gate sieht nur den Namen; die Echtheit
  des Servers sichert der Start (Abschnitt 5.2, „Grenze“, mit den Abschnitten des Vertrags `start`). Eine Regeldatei darf `such-mcp`
  zusätzlich in `mcp` nennen; dann gilt er auch für copilot mit dem Trenner `-`. alt: ohne diese Zeile, jedes MCP-Werkzeug ohne
  Regeldatei abgelehnt; zuvor im Verweis „Vertrag `start`, Schritt 8“.

**Regeldatei** (Fassung 1, V, bis der Block `gate` in Vertrag 2 und `regelebenen` steht, G7). Nur mit `--regeln <pfad>`:

```json
{"fassung":1,"sperrliste":["git push"],"mcp":["tickets"]}
```

| Feld | Form |
|---|---|
| `fassung` | Ganzzahl `1` |
| `sperrliste` | Liste von höchstens 256 Texten; jeder ist ASCII ohne Steuerzeichen außer Tab, höchstens 256 Byte und enthält mindestens ein Wort |
| `mcp` | Liste von höchstens 64 Serverschlüsseln nach `^[a-z0-9][a-z0-9._-]{0,63}$`, ohne Doppel |

- Die Form ist geschlossen. Ein fehlendes oder zusätzliches Feld (etwa `erlauben` oder `aus`), ein falscher Typ, eine Datei über 1 MiB,
  eine fehlende Datei, ein Ordner oder ungültiges JSON ergeben `gate.regeln`. Das Gate entscheidet dann nicht und lehnt ab.
- **Nur verschärfen.** Wirksam ist die feste Sperrliste vereinigt mit `sperrliste` der Datei. Eine Datei ohne `sudo` macht `sudo`
  nicht frei (Fall G-14). `mcp` nennt Server, deren Werkzeuge das Gate durchlässt; darüber entscheiden danach Hub und Stelle.
  Zusammenführen über Firma, Gruppe und Nutzer ist Aufgabe des Laders von `regelebenen` mit der Feldart „verschärfen“ (G7). Das Gate
  liest nur die fertige Datei.
- Kein Schlüssel einer Ebene schaltet das Gate ab (A02). Die Aufsicht von `regelebenen` (Abschnitt 15.1.2) kennt schon heute keinen
  Schalter, der eine Prüfung vor der Ausführung abschaltet.
- **Vergleich der Sperrliste.** Befehl und Eintrag werden an ASCII-Leerraum (Leerzeichen, Tab, `\n`, `\r`) in Wörter geteilt; leere
  Wörter fallen weg. Ein Eintrag mit `n` Wörtern trifft, wenn die ersten `n` Wörter des Befehls ihm byte-genau gleichen. `sudo`
  trifft `sudo ls`, aber nicht `sudoedit x`. `rm -rf /` trifft nicht `rm -rf /home/x`. Die Sperrliste ist keine Sicherheitsgrenze:
  Ein Befehl nach `;` oder in einem Skript wird nicht gesehen. Die Grenze bleibt der Einschluss. Die alte Werkbank zeigt die Kosten
  eines vollen Shell-Parsers: Ihr Sammelwächter für Shell-Befehle hat 219 605 Byte (gemessen mit `ls -la`, laut Plan).
- **Wer die Datei schreibt.** Der Dienst legt die wirksame Datei beim Start als nur lesende Datei der Sitzung ab, so wie `models.json`
  (Vertrag `start`). Ort und Bindung folgen mit G4 und G7. Die Vorlage für die IT (Abschnitt 10) nennt `--regeln` nicht; außerhalb
  der Werkbank gilt dann nur die feste Vorgabe.

## 6. Ausgabe, Codes, Exitcodes

### 6.1 Zeilen (V)

Jede Zeile auf stdout und stderr ist ASCII, höchstens 200 Byte lang und endet mit `\n`. Sie nennt nie einen Pfad, einen Befehl,
`cwd` oder einen Wert aus der Eingabe (A12, A104; Fall G-16). Die JSON-Zeilen haben genau die gezeigte Reihenfolge der Schlüssel und
kein Leerzeichen.

| Format | erlaubt | abgelehnt |
|---|---|---|
| `copilot` | rc 0, stdout leer, stderr die Zeile `gate.vor` (Abschnitt 15.1) | rc 0, stdout `{"permissionDecision":"deny","permissionDecisionReason":"<code>: <grund>"}`, stderr die Zeile `gate.vor` |
| `copilot`, Fehler (Code mit Art „Fehler“) | – | rc 2, stdout und stderr wie bei „abgelehnt“ |
| `wb` | rc 0, stdout `{"entscheidung":"erlaubt"}`, stderr die Zeile `gate.vor` | rc 1, stdout `{"entscheidung":"abgelehnt","code":"<code>","grund":"<grund>"}`, stderr die Zeile `gate.vor` |
| `wb`, Fehler | – | rc nach der Tabelle unten, stdout und stderr wie bei „abgelehnt“ |

Die Zeile `gate.vor` auf stderr legt Abschnitt 15.1 fest; sie steht nur bei `pruefe --ereignis vor`, nach stdout (Entscheid des
Orchestrators, 04.12.2026; G8a). Ein Aufruf ohne Format (`--version`, `pruefen`, `gate.aufruf`) schreibt weiter `wb-gate: <code>`.
alt: in der Tabelle „stderr leer“ beim Erlauben und „stderr `wb-gate: <code>`“ bei Ablehnung und Fehler.

Beim Erlauben schreibt das Format `copilot` nie `allow`. So bleibt die Rückfrage von copilot erhalten, und das Gate erteilt keine
Erlaubnis, die copilot sonst nicht gäbe. Im Format `copilot` ist rc 2 ein Fehler: copilot sperrt den Aufruf dann und mischt stdout
mit `deny` (Hersteller-Doku, „Exit codes for command hooks“).

Erreicht die Zeile auf stdout keinen Leser, endet eine Ablehnung im Format `copilot` mit rc 2 statt rc 0 (Entscheid des
Orchestrators, 04.12.2026). Grund: rc 0 ohne Zeile heißt bei copilot „Vorgabe“, die Ablehnung ginge verloren. Keinen Leser hat die
Zeile, wenn das Schreiben scheitert (unter POSIX etwa ein Rohr ohne Leser, EPIPE; SIGPIPE beendet das Programm nicht, Rust ignoriert
es), wenn stdout geschlossen ist oder wenn stdout das Nullgerät ist. Die Standardbibliothek setzt unter POSIX vor `main` das Nullgerät
an die Stelle eines geschlossenen stdout; deshalb gilt das Nullgerät als geschlossen. Unter Windows gilt ein fehlendes Handle als
geschlossen (hergeleitet); das Gerät `NUL` erkennt das Programm dort nicht. alt: ohne diesen Absatz.

- Format `wb`: keine Änderung. Jede Ablehnung und jeder Fehler hat dort rc ungleich 0; ein verlorenes „erlaubt“ ändert die
  Entscheidung nicht.
- Prüfbefehl und `--version`: keine Änderung. Der rc trägt das Ergebnis (0, 1, 66) auch ohne Zeile.
- stderr: Ein Fehler beim Schreiben auf stderr ändert nichts; stderr trägt keine Entscheidung.
- Fälle: `tests/programm.rs`, `stdout_ohne_leser` und `stdout_geschlossen` (unter POSIX).

### 6.2 Codes (V)

| Code | Art | Grund (fester Text) | rc `copilot` | rc `wb` |
|---|---|---|---|---|
| `gate.werkzeug_unbekannt` | Ablehnung | `Werkzeug unbekannt` | 0 | 1 |
| `gate.argumente` | Ablehnung | `Argumente unvollstaendig` | 0 | 1 |
| `gate.pfad_ausserhalb` | Ablehnung | `Pfad ausserhalb des Arbeitsordners` | 0 | 1 |
| `gate.befehl_gesperrt` | Ablehnung | `Befehl gesperrt` | 0 | 1 |
| `gate.push_git_config_env` | Ablehnung | `GIT_CONFIG im Befehl` | 0 | 1 |
| `gate.push_hookpfad` | Ablehnung | `Hookpfad im Aufruf ueberschrieben` | 0 | 1 |
| `gate.push_no_verify` | Ablehnung | `Push ohne Hooks` | 0 | 1 |
| `gate.push_unklar` | Ablehnung | `Push nicht sicher lesbar` | 0 | 1 |
| `gate.commit_no_verify` | Ablehnung | `Commit ohne Hooks` | 0 | 1 |
| `gate.frist` | Fehler | `Frist ueberschritten` | 2 | 1 |
| `gate.eingabe` | Fehler | `Eingabe ungueltig` | 2 | 65 |
| `gate.eingabe_gross` | Fehler | `Eingabe zu gross` | 2 | 65 |
| `gate.regeln` | Fehler | `Regeln nicht lesbar` | 2 | 66 |
| `gate.intern` | Fehler | `Interner Fehler` | 2 | 70 |
| `gate.aufruf` | Aufruf | – (nur stderr) | 64 | 64 |

Die vier Codes `gate.push_…` und `gate.commit_no_verify` kommen aus Stufe 9a (Annahme G2 des Vertrags `export-tor`); ihre Zeilen nennen
wie alle anderen nie den Befehl oder ein Argument (Abschnitt 6.1, G-16). alt: ohne diese vier Zeilen; `gate.commit_no_verify` seit dem
14.12.2026.

`gate.frist` hat im Format `wb` rc 1, weil die Hülle nur zwischen „erlaubt“ und allem anderen unterscheidet. Codes des Prüfbefehls
stehen in den Abschnitten 7 und 7a (alt: „in Abschnitt 7“).

### 6.3 Frist (V)

- Das Programm entscheidet spätestens 2000 ms nach seinem Start. Die Frist umfasst das Lesen der Regeldatei und von stdin. Danach
  endet es mit `gate.frist`, ohne weiter zu lesen. Dafür hat es auf jeder Plattform einen eigenen Wächter: ein
  Faden schläft bis zum Ende, schreibt dann `gate.frist` und beendet den Prozess, wenn die Entscheidung nicht vorher geschrieben
  wurde (Wahl von G2; ohne `unsafe` und ohne Signal). Wurde die Entscheidung vorher geschrieben und läuft das Programm noch, etwa weil
  stderr blockiert, beendet der Wächter es bei 2000 ms mit dem rc dieser Entscheidung und schreibt nichts (Abschnitt 15.2; Entscheid des
  Orchestrators, 04.12.2026). alt: ohne diesen Satz. alt: „Unter Unix nutzt es dafür das Crate `frist`, sonst einen eigenen
  Zeitgeber (hergeleitet; die Wahl trifft G2).“
- Die Fälle erlauben 500 ms Spielraum: Ein Fall der Frist muss nach höchstens 2500 ms Wanduhrzeit enden (G-13).
- In der Einrichtung steht `timeoutSec: 30`, die Vorgabe von copilot laut Hilfe (Entscheid des Orchestrators, 04.12.2026, ersetzt
  „`timeoutSec` bleibt 10“). Grund: Bei copilot gibt ein Timeout den Aufruf frei, auch für Policy-Hooks („Timeouts are always
  fail-open, including for preToolUse and admin-deployed policy hooks“, Hersteller-Doku). Die eigene Frist von 2000 ms hält den
  Normalfall kurz und ist die einzige Sicherung dagegen. Ein größeres `timeoutSec` hilft nur bei langsamem Start: Der erste Start
  unter Windows mit Echtzeitschutz dauerte bis 10,3 s (A126) und läge mit 10 über der Grenze. alt: „In der Einrichtung steht
  `timeoutSec: 10` (Entscheid des Orchestrators, 04.12.2026).“
- Die Hülle von pi und opencode hat eine eigene Frist von 3000 ms ab dem Start des Gate (Abschnitt 9). Befund aus M3: Die Probe
  `rc-70` brauchte beim ersten Start mit Echtzeitschutz 12 248 ms; eine Frist, die erst nach dem Start läuft, deckte das nicht.
- Gegen den langsamen ersten Start steht zusätzlich der Vorstart nach A126; gemessen am 04.12.2026 in der Windows-VM spart er beim ersten
  Aufruf 2348 ms (OPEN 6). alt: „ob er genügt, prüft G2 (OPEN 6).“ Davor: „Der erste Start
  eines neu abgelegten Programms dauert unter Windows mit Echtzeitschutz bis 10,3 s (A126). Dagegen steht der Vorstart nach A126; ob
  er genügt, prüft G2 (OPEN 6).“

## 7. Prüfbefehl `pruefen --harness copilot` (A66, A165)

`wb-gate pruefen --harness copilot --ordner <pfad> [--melden <ort>]` prüft einen Ordner mit Hook-Dateien von copilot, etwa den
Policy-Ordner. Er liest keine Eingabe von stdin.

**Mit `--melden <ort>` (V, Abschnitt 15.3).** Ohne die Option gilt dieser Abschnitt Byte für Byte wie bisher; ein Eintrag mit
`--melden` in `args` zählt dann nicht (Punkt 3). Mit der Option ändern sich nur zwei Dinge. (a) In Punkt 3 zählt ein Eintrag nur, wenn
seine `args` nach dem Ereignis und dem wahlfreien Paar `--regeln` genau mit dem Paar `["--melden",<ort>]` enden, mit demselben Ort wie
im Prüfbefehl. Ein Eintrag ohne das Paar oder mit einem anderen Ort ergibt `gate.hook_fehlt`. (b) In Punkt 5 startet der Befehl die
Proben mit den `args` des Eintrags ohne das Paar `--melden <ort>`. Die Proben senden also nie eine Zeile an den Dienst. Fall G-52.
alt: ohne diesen Absatz.

1. Fehlt der Ordner oder ist er nicht lesbar: rc 66, stdout leer, stderr `wb-gate: gate.ordner`.
2. Jede Datei `*.json` im Ordner wird in alphabetischer Reihenfolge gelesen. Eine Datei, die kein JSON-Objekt der Form
   `{"version":1,"hooks":{…}}` ist, ergibt die Zeile `gate.datei_ungueltig`; andere Dateien werden weiter geprüft. Die Zeile
   steht höchstens einmal, auch bei mehreren ungültigen Dateien. Nur reguläre Dateien gelten; ein Ordner mit der Endung `.json` ist
   ungültig. Die Datei hat genau die Schlüssel `version` (Ganzzahl 1) und `hooks` (Objekt); so fällt auch `disableAllHooks` auf
   (Nachtrag des Baus, G2). alt: „ergibt einmal die Zeile `gate.datei_ungueltig`“.
3. Je Ereignis `sessionStart`, `preToolUse` und `postToolUse` sucht der Befehl einen Eintrag mit `type` `command` (oder ohne `type`),
   einem absoluten `exec`, `args` genau `["pruefe","--format","copilot","--ereignis",<e>]` mit `start`, `vor` oder `nach`, wahlweise
   gefolgt von `["--regeln",<pfad>]`. Ein Eintrag mit `bash`, `powershell` oder `command` statt `exec` zählt nicht.
   Es zählt der erste passende Eintrag in der Reihenfolge der Dateien und der Einträge (Nachtrag des Baus, G2; alt: ohne diesen Satz).
   Fehlt ein solcher Eintrag: Zeile `gate.hook_fehlt: <ereignis>`.
4. Hat der Eintrag kein `timeoutSec` oder einen Wert außerhalb von 10 bis 30: Zeile `gate.hook_frist: <ereignis>` (alt: „3 bis
   10“). Ohne `timeoutSec` gilt bei copilot 30 s.
5. Für `preToolUse` startet der Befehl `exec` mit den `args` des Eintrags zweimal mit festen Proben: `view` auf `<ordner>/a.txt` mit
   `cwd` gleich dem Ordner, erwartet rc 0 und leeres stdout; `create` auf einen Pfad außerhalb (`/etc/wb-gate-probe` oder
   `C:\Windows\wb-gate-probe`), erwartet rc 0 und eine Zeile mit `deny`. Weicht eines ab oder startet `exec` nicht: Zeile
   `gate.hook_wirkt_nicht: preToolUse`. Jede Probe hat 3000 ms.
6. Zeilen erscheinen in der Reihenfolge `gate.datei_ungueltig`, dann je Ereignis in der Reihenfolge `sessionStart`, `preToolUse`,
   `postToolUse`; innerhalb eines Ereignisses `gate.hook_fehlt`, dann `gate.hook_frist`, dann `gate.hook_wirkt_nicht`.
   Ohne Befund: rc 0 und die Zeile `vollstaendig: sessionStart, preToolUse, postToolUse`. Mit Befund: rc 1.
7. **Zeilen der Proben (Entscheid des Orchestrators, 17.12.2026).** Mit Befund (rc 1) schreibt der Befehl je gestartete Probe aus
   Punkt 5 eine Zeile auf stderr, in der Reihenfolge der Proben: `wb-gate: probe <ereignis>/<art>: <ergebnis> rc=<code> <ms> ms`.
   `<art>` ist `lesen` (`view`) oder `schreiben` (`create`); die zweite Probe startet nur nach einer guten ersten. `<ergebnis>` ist
   `ok` (die erwartete Antwort), `antwort` (beendet, aber mit anderem rc oder anderen Zeilen), `start` (startet nicht), `frist`
   (nicht in 3000 ms beendet), `signal` (durch ein Signal beendet) oder `lesen` (stdout nicht lesbar). `<code>` ist der rc der
   Probe oder `-`, `<ms>` die Zeit der Probe vom Start bis zum Ende. Die Zeile nennt keinen Pfad, keine Ausgabe der Probe und
   keinen Wert einer Datei (Abschnitt 6.1). Ohne Befund bleibt stderr leer, Byte für Byte wie bisher. Grund: Ein `gate.hook_wirkt_nicht`
   im Zuglauf ließ sich nicht nachstellen; die Zeile nennt künftig, welche Probe was ergab. Tests `eine_rote_pruefung_nennt_jede_probe`,
   `das_ergebnis_nennt_den_hook_oder_die_befunde`; in den Fällen `stderr_muster`. alt: „Mit Befund: rc 1“ ohne Zeilen auf stderr.
   Der Fallläufer (`rust/crates/gate/tests/faelle.rs`) vergleicht stdout vor stderr; weicht stdout ab, nennt seine Meldung auch
   stderr mit diesen Zeilen (Nachtrag 18.12.2026). Grund: Ein unerwartetes `gate.hook_wirkt_nicht` in einem fremden Lauf zeigte
   nur stdout, nicht die Probe, die es auslöste. Die Erwartung jedes Falls bleibt unverändert.

Wo die Einrichtung im Einschluss liegt und wie der Start den Befehl nutzt (A165), legen G4 und G6 fest.

## 7a. Prüfbefehl `pruefen --harness pi` und `--harness opencode` (A165; G6, Stand 10.12.2026)

`wb-gate pruefen --harness pi --huelle <pfad>` prüft die Hülle von pi. `wb-gate pruefen --harness opencode --konfig <pfad>` prüft
die Systemkonfiguration von opencode (`/etc/opencode/opencode.json`, Abschnitt 8) und die Hülle, die sie nennt. Beide Befehle lesen
keine Eingabe von stdin, lesen keine Umgebung und starten keinen Harness. Sie prüfen die Dateien der Einrichtung und starten das Gate,
das die Hülle starten würde, mit festen Proben. Ob ein Harness die Hülle lädt, prüfen sie nicht (Grenzen unten). Entscheid des
Vertragsinhabers, 10.12.2026: Aufrufe angenommen; der Ort des Gate kommt nur aus dem Pfad der Hülle; ein Verweis ist ein Befund. Die
Option `--melden` gibt es bei diesen Befehlen nicht: Sie ist `gate.aufruf`, solange die Hüllen nach OPEN 14 (c) nicht melden
(Abschnitt 2, Abschnitt 8; Entscheid des Vertragsinhabers, 11.12.2026).

**Grundlage.** Gemessen ist, was in den Dateien steht und was M3 und M4 gezeigt haben:

- **Ort und Aufruf des Gate.** Beide Hüllen starten `pruefe --format wb --ereignis vor` (Konstante `ARGUMENTE`) an einem Ort relativ
  zu ihrer eigenen Datei (Funktion `gatePfad`): unter Linux `<ordner der hülle>/../../werkbank-gate`, unter Windows
  `<ordner der hülle>\..\..\..\bin\wb-gate.exe` (gelesen im Kern der Hüllen in Fassung 2 für pi und Fassung 1 für opencode; Abschnitt 9).
- **Frist.** Der Kern hat die Zeile `const FRIST_MS = 3000;` (Pflicht 2, Abschnitt 9).
- **Pflicht-Hook.** pi ruft den Handler von `tool_call` aus dem Standardexport der Erweiterung (Doku von pi; M3). Die Hülle von pi
  meldet ihn mit `pi.on("tool_call", …)` in `export default function (pi)`. opencode 1.19.5 ruft jeden Export als Plugin und darin
  `tool.execute.before` (Migrationsseite; gemessen mit M4). Die Hülle von opencode hat genau den Export `WbGate`.
- **Fassung (A166).** Die erste Zeile jeder Hülle endet mit `Version <n>.`.
- **Konfiguration von opencode.** „Lauf starten“ schreibt genau `{"plugin":["file://<hülle>"]}` mit LF (Vertrag `start`, Abschnitt
  „Einrichtung des Gate“). M4 hat gemessen, dass opencode 1.19.5 die Hülle aus dieser Datei unter `/etc/opencode/opencode.json` lädt.

**Ablauf für pi (V).** Der Wert von `--huelle` ist absolut und hat keinen Teil `..`; sonst gilt `gate.aufruf` (Abschnitt 2).

1. **Datei.** Gibt es an `<pfad>` keinen Eintrag, ist er weder eine reguläre Datei noch ein Verweis, ist er nicht lesbar oder größer
   als 1 MiB: rc 66, stdout leer, stderr `wb-gate: gate.datei`.
2. **Verweis.** Ist `<pfad>` selbst ein Verweis (`lstat`), folgt der Befehl ihm nicht: Zeile `gate.verweis`, rc 1, keine weitere
   Prüfung. Grund: Der Ort des Gate hängt am Ort der Hülle, und ein Verweis könnte auf eine andere Datei zeigen.
3. **Form.** Die erste Zeile beginnt mit `// wb-gate.js: the shell of pi ` und endet mit `. Version <n>.`; `<n>` ist eine Dezimalzahl
   von 1 bis 9999 ohne führende Null. Die Datei hat genau eine Zeile, die mit `// ---- core: ` beginnt, und genau eine Zeile
   `// ---- end of the core ----`, die erste vor der zweiten. Den Text dazwischen nennt dieser Abschnitt den Kern. Sonst Zeile
   `gate.huelle_ungueltig`.
4. **Pflicht-Hook.** Nach der Zeile `// ---- end of the core ----` steht eine Zeile, die mit `export default function (pi) {` beginnt,
   und nach ihr eine Zeile, die mit `pi.on("tool_call", ` beginnt. Sonst, auch ohne Kern nach Schritt 3, Zeile
   `gate.hook_fehlt: tool_call`.
5. **Frist.** Der Kern hat genau eine Zeile `const FRIST_MS = 3000;`. Sonst, auch ohne Kern, Zeile `gate.hook_frist: tool_call`.
6. **Wirkprobe.** Sie gelingt nur mit allen drei Teilen:
   - (a) Ziel im Kern: Der Kern hat je genau einmal die Zeilen `const ARGUMENTE = ["pruefe", "--format", "wb", "--ereignis", "vor"];`,
     `? join(hier, "..", "..", "..", "bin", "wb-gate.exe")` und `: join(hier, "..", "..", "werkbank-gate");`. Zeigt die Hülle auf ein
     anderes Programm oder auf andere Argumente, oder fehlt der Kern, misslingt die Probe, ohne dass etwas startet.
   - (b) Ort des Gate: Der Befehl bildet den Ort rein lexikalisch aus `<pfad>`, wie die Hülle selbst (`join` in Node): unter Linux und
     macOS zwei Teile über dem Ordner der Hülle `werkbank-gate`, unter Windows drei Teile darüber `bin\wb-gate.exe`. Nie aus der
     Umgebung, nie über `PATH`. Der Eintrag dort ist eine reguläre Datei (`lstat`); ein Verweis, ein Ordner oder ein fehlender Eintrag
     lässt die Probe misslingen, ohne dass etwas startet.
   - (c) Zwei Proben wie in Abschnitt 7, Punkt 5: Der Befehl startet das Programm an diesem Ort ohne Shell mit
     `pruefe --format wb --ereignis vor` und schreibt je eine Zeile des Formats `wb` auf stdin. `cwd` ist der Ordner der Hülle. Probe 1:
     `read` mit `{"path":"<cwd>/a.txt"}`, erwartet rc 0 und stdout genau `{"entscheidung":"erlaubt"}\n`. Probe 2: `write` mit
     `{"content":"x","path":<außerhalb>}`, `<außerhalb>` wie in Abschnitt 7, Punkt 5; erwartet rc 1 und stdout genau eine Zeile, die
     `"entscheidung":"abgelehnt"` enthält. Jede Probe hat 3000 ms, die Frist der Hülle.

   Misslingt ein Teil: Zeile `gate.hook_wirkt_nicht: tool_call`.
7. **Zeilen.** Die Schritte 3 bis 6 laufen unabhängig voneinander. Die Zeilen erscheinen in der Reihenfolge `gate.huelle_ungueltig`,
   `gate.hook_fehlt`, `gate.hook_frist`, `gate.hook_wirkt_nicht`. Ohne Befund: rc 0 und die Zeile `vollstaendig: tool_call`. Mit
   Befund: rc 1. Auf stderr steht außer in Schritt 1 nur mit Befund je gestartete Probe aus Schritt 6 (c) eine Zeile wie in
   Abschnitt 7, Punkt 7, mit `<ereignis>` gleich dem Hook (`tool_call`, bei opencode `tool.execute.before`; `lesen` ist `read`,
   `schreiben` ist `write`). Startet keine Probe, etwa weil das Gate fehlt, bleibt stderr leer (Nachtrag 17.12.2026). alt: „stderr
   bleibt außer in Schritt 1 leer“.

**Ablauf für opencode (V).** Der Wert von `--konfig` darf relativ sein, wie `--ordner` bei copilot.

1. **Datei.** Wie Schritt 1 bei pi, für `<pfad>`: rc 66, `wb-gate: gate.datei`.
2. **Verweis.** Wie Schritt 2 bei pi, für `<pfad>`: Zeile `gate.verweis`, rc 1, keine weitere Prüfung.
3. **Konfiguration.** Die Datei ist genau die Form der Messung: strenges JSON nach Abschnitt 3, ein Objekt mit genau dem Schlüssel
   `plugin`, darin eine Liste mit genau einem Text, und die Bytes der Datei gleichen genau `{"plugin":[<text>]}` mit LF, ohne
   Leerraum, in der Schreibung von JSON ohne unnötige Maskierung. Der Text ist `file://` und ein POSIX-absoluter Pfad (Abschnitt 5.3)
   ohne leeren Teil, ohne Teil `.` oder `..` und ohne `%`, `?`, `#` oder NUL. Sonst Zeile `gate.konfig_ungueltig`, rc 1, keine
   weitere Prüfung. Dazu zählen ein weiteres Plugin vor oder nach der Hülle, ein relativer Pfad, ein anderes Schema als `file://`,
   ein weiterer Schlüssel, Leerraum, ein fehlendes LF und ein Windows-Pfad (`file://C:/…`). Ein Pfad `/C:/…` ist POSIX-absolut.
4. **Hülle.** Gibt es am Pfad aus Schritt 3 keinen Eintrag, ist er ein Verweis, keine reguläre Datei, nicht lesbar oder größer als
   1 MiB: Zeile `gate.huelle_fehlt` (beim Verweis `gate.verweis`), rc 1, keine weitere Prüfung.
5. bis 8. Wie die Schritte 3 bis 6 bei pi, für die Hülle aus Schritt 3, mit `opencode` statt `pi` in der ersten Zeile und dem Hook
   `tool.execute.before`. Der Pflicht-Hook (Schritt 6) sind eine Zeile, die mit `export const WbGate = ` beginnt, und nach ihr eine
   Zeile, die mit `"tool.execute.before": ` beginnt. Die Wirkprobe nimmt `filePath` statt `path`.
9. **Zeilen.** Wie Schritt 7 bei pi. Ohne Befund: rc 0 und die Zeile `vollstaendig: tool.execute.before`.

**Für beide Harnesses (V).**

- Zeilen der Schritte 3 bis 6: Führender Leerraum (Leerzeichen und Tab) einer Zeile zählt nicht. Zeilen enden mit LF; ein CR am Ende
  gehört zur Zeile, und die Zeile passt dann nicht. Die Hüllen haben LF, ihre sha256 steht in der Positivliste (Abschnitt 9).
- Keine Zeile nennt einen Pfad oder einen Wert einer Datei (A12, A104). Jede Zeile ist ASCII und endet mit LF.
- rc: 0 vollständig, 1 Befund, 66 `gate.datei`, 64 `gate.aufruf`; eine Panik ergibt rc 70 wie in Abschnitt 5.1 ohne Format.

| Zeile | Bedeutung |
|---|---|
| `wb-gate: gate.datei` (stderr, rc 66) | die Hülle (pi) oder die Konfiguration (opencode) fehlt oder ist nicht lesbar |
| `gate.verweis` | eine geprüfte Datei ist ein Verweis |
| `gate.konfig_ungueltig` | die Konfiguration von opencode hat nicht die Form der Messung |
| `gate.huelle_fehlt` | die Hülle, die die Konfiguration nennt, fehlt |
| `gate.huelle_ungueltig` | Kopfzeile mit Harness und Fassung oder Kern fehlt |
| `gate.hook_fehlt: <hook>` | Export oder Pflicht-Hook fehlt |
| `gate.hook_frist: <hook>` | die Frist der Hülle ist nicht 3000 ms |
| `gate.hook_wirkt_nicht: <hook>` | Ziel, Ort oder Antwort des Gate weicht ab |

**Grenzen (was der Befehl nicht prüft).**

- **Laden der Hülle.** Der Befehl liest die Hülle als Text und lädt sie nicht; das Produkt hat keine Laufzeit für JavaScript (A60).
  Bei pi belegt der Vorlauf des Starts das Laden (Vertrag `start`, „Ladebeleg der Hülle von `pi`“). Bei opencode hat der Start keinen
  Ladebeleg; gemessen ist das Laden nur in M4 und M6 (OPEN 5 (a)).
- **Fälschung.** Die Textprüfung erkennt eine falsche, veraltete oder unvollständige Datei, keine gezielte Fälschung. Dagegen stehen die
  nur lesende Installation und bei pi die sha256 im Start (`pi_sha256`). Das Gate rechnet keine sha256, weil es dafür ein neues Paket
  bräuchte (hergeleitet).
- **Verweise in Ordnern.** Nur der letzte Teil eines Pfads wird auf einen Verweis geprüft. Node löst den Ort eines Moduls über
  Verweise der Ordner auf, der Befehl rechnet lexikalisch (hergeleitet; in der Installation sind es echte Ordner).
- **Startoptionen und Umgebung.** `--no-extensions -e <hülle> … --no-approve` bei pi und `OPENCODE_DISABLE_PROJECT_CONFIG=1` ohne
  `OPENCODE_PURE` bei opencode sieht der Befehl nicht, denn er sieht keinen Prozess. Sie stehen in der Ausgabe von `einrichtung`
  (Abschnitt 13a.3) und sind mit G-50 an den Start gebunden.
- **Sperrdatei und `node_modules` von opencode, Besitzer und Modus der Dateien.** Sie legt und prüft der Start (Vertrag `start`,
  Abschnitte „Einrichtung des Gate“ und „Datendateien, Wurzel von copilot und nur lesende Wurzel“).
- **opencode unter Windows.** Abschnitt 8 nennt dafür keine Einrichtung. Ein Windows-Pfad in `file://` ist darum `gate.konfig_ungueltig`
  (OPEN 5 (c)).
- **Aufruf durch Start und Paket.** Wann der Start oder `werkbank-pruefen` den Befehl ruft, legt dieser Vertrag nicht fest (OPEN 5 (b)).

**Fälle.** G-55 (pi) und G-56 (opencode) in `faelle/`, Feld `einrichtung` (Abschnitt 11); die Fälle nehmen die echten Hüllen aus
`rust/huellen/` und ändern sie nur über `ersetze`. Ändert sich eine Hülle so, dass der Befehl sie nicht mehr erkennt, wird G-55 oder
G-56 rot. Dazu Proben in G-1 für den Aufruf und `tests/pruefen.rs` mit Attrappen des Gate (nur Unix): andere Antworten, Hängen, rc.

## 8. Einrichtung je Harness und was der Agent nicht ändern kann

Die Einrichtung macht der Starter beim Start, nie ein Agent. Diese Tabelle ist der Rahmen für G4. Pfade, Prüfung und Fälle unter
Linux stehen im Vertrag `start`, Abschnitt „Einrichtung des Gate“ (alt: „Der Vertrag `start` wird mit G4 ergänzt.“).

| Harness | Einrichtung | Was der Agent nicht ändern kann | Messung |
|---|---|---|---|
| copilot, Linux | Hook-Datei aus der Installation im Einschluss an `/etc/github-copilot/policy.d/wb-gate.json`: der Starter liest sie und bindet sie mit `--perms 0644 --ro-bind-data` aus einem Deskriptor (Feld `daten`); das Profil von copilot läuft mit `--uid 0 --gid 0` und endet mit `--remount-ro /` (Entscheid des Orchestrators, 04.12.2026, E3 Linux (a); Vertrag `start`, Abschnitt „Datendateien, Wurzel von copilot und nur lesende Wurzel“; alt: „nur lesend binden“, ohne uid 0); `exec` `/usr/lib/werkbank/werkbank-gate` | Policy-Hooks überstehen `disableAllHooks` und `disabledHooks` (Hersteller-Doku); im Einschluss gehört die Datei uid 0 mit 0644, der Prozess hat keine Fähigkeit und NoNewPrivs; eine zweite Policy, `chmod`, `umount` und ein Remount scheitern (gemessen 04.12.2026); ein Repo-Hook des Agenten kann nur zusätzlich sperren, denn jedes `deny` gewinnt | M1; Messung 04.12.2026 |
| copilot, Windows | keine Einrichtung durch die Werkbank (E3); nur die Vorlage für die IT (Abschnitt 10) | – | M2 |
| pi | Startbefehl um `--no-extensions -e <hülle> [-e <recall>] -e builtin:mcp --no-approve` ergänzen, in dieser Reihenfolge, auch im Vorlauf (dort ohne `-e <recall>`); die Hülle liegt nur lesend in der Installation; `-e <recall>` nur, wenn die Recall-Hülle eine gute Datei mit der sha256 ihrer Zeile im Lieferumfang ist, sonst startet pi ohne sie (Vertrag `start`, Abschnitt „Einrichtung des Gate“); der Fall G-50 bindet diese Form an die Ausgabe von `einrichtung` (Abschnitt 13a.2); alt: „Startbefehl um `--no-extensions -e <hülle>` ergänzen“ | `--no-extensions` lässt `.pi/extensions` und Einträge in `settings.json` weg; „explicit -e paths still work“ (`pi --help`). Die Hülle steht vor `builtin:mcp`, darum sieht ihr `tool_call` auch `mcp__such_mcp__brain_suche`. `--no-approve` lässt `.pi/mcp.json`, `.pi/settings.json` und `.pi/extensions` des Arbeitsordners ohne Rückfrage weg, auch wenn der Agent `trust.json` oder `defaultProjectTrust` im Zustandsordner setzt; `<heim>/.pi/agent/mcp.json` bindet der Starter nur lesend ein (Vertrag `start`, Abschnitt „Suchwerkzeug bei pi“) | M3; Messung vom 08.12.2026 (Vertrag `start`, Abschnitt „Suchwerkzeug bei pi“) |
| opencode 1.19.5 | Plugin der Hülle über `plugin` in `/etc/opencode/opencode.json`, nur lesend aus der Installation (Feld `daten`); im Lauf mit Hülle fällt `OPENCODE_PURE=1`, `OPENCODE_DISABLE_PROJECT_CONFIG=1` bleibt Pflicht (Entscheid des Orchestrators, 04.12.2026; alt: „Ort und Weg legt M4 fest“) | Vertrag `start`: `OPENCODE_DISABLE_PROJECT_CONFIG=1` nimmt Plugins des Arbeitsordners. Mit `OPENCODE_PURE=1` lädt das Plugin der Hülle nicht (M4). Ohne PURE wirken im Einschluss weder Aktualisierung noch Teilen noch Telemetrie noch npm; npm wartet aber 70 s (G5; gemessen 04.12.2026) | M4; Messung 04.12.2026 |
| opencode 1.19.5, Windows (Nachtrag 16.12.2026, Entscheid des Orchestrators, 16.12.2026) | Plugin der Hülle `<Produktordner>\lib\gate\opencode\wb-gate.js` über `plugin` in `OPENCODE_CONFIG_CONTENT` als URL `file:///<Laufwerk>:/…` (prozentkodiert); vorher prüft der Start Gate und Hülle wie bei pi (reguläre Dateien ohne Reparse-Punkt, Hülle am Griff gelesen, sha256 gleich der Zeile im Lieferumfang), sonst 69 `lauf.harness_fehlt` vor jeder Datei (Vertrag `start`, Nachtrag „Gate von opencode unter Windows“) | Der Produktordner ist für die Person und den Container nur lesbar; `OPENCODE_DISABLE_PROJECT_CONFIG=1` nimmt Plugins des Arbeitsordners; die Konfiguration steht nur in der Umgebung des Starters | nicht gemessen; Messung im VM-Block |

**copilot unter Windows ohne eingebaute Werkzeuge (Nachtrag 16.12.2026, Entscheid des Orchestrators, 16.12.2026).** Die Zeile
„copilot, Windows“ bleibt: Die Werkbank richtet dort keinen Hook ein (E3, „Vorgabe aus“), die Policy der IT folgt nach dem Pilot.
Damit A182 auch dann gilt, wenn die Person eine Rückfrage von copilot annimmt, steht im argv von copilot unter Windows
`--excluded-tools` mit den Laufzeitnamen der Tabelle 1 aus Abschnitt 4.1, dazu `apply_patch` und `lsp`; nur die Sitzungsoptionen
folgen (Vertrag `start`, Nachtrag „copilot unter Windows ohne eingebaute Werkzeuge“, OPEN 84 dort). Die Liste ist für die
Pilotfassung 1.0.117 gedacht. Der Start prüft die feste Summe ihres Programms und endet bei Abweichung mit 69
`lauf.harness_fehlt` (gleiche Stelle im Vertrag `start`). Dass copilot den Code dieser Fassung ausführt, stützt sich auf
ungemessene Maßnahmen (Nachtrag „Heim, Paket und Cache von copilot unter Windows“ im Vertrag `start`). Bis zur Messung hängt
die Liste darum nicht an einer geprüften Fassung (Entscheid des Orchestrators, 17.12.2026). Nicht gemessen; Messung im VM-Block.
alt: „endet das argv von copilot unter Windows mit `--excluded-tools`“ und „Die Liste hängt an der Pilotfassung 1.0.117; der
Start prüft die feste Summe ihres Programms“.

Aus der Vorgängersitzung kommt nur das Gespräch, nie eine Einstellung (Vertrag `start`). Der Arbeitsordner bleibt aber erhalten.
Darum hängt keine Einrichtung von Dateien im Arbeitsordner ab.

**Meldekanal in der Einrichtung (V, Abschnitt 15.3).** Die Einrichtung setzt `--melden` nur, wenn der Schalter `lauf.gate_kanal` in der
Startdatei des Dienstes `true` ist (Vertrag `dienst`, Abschnitt 22; Vorgabe `false`). Ist er `false` oder fehlt er, ist die
Einrichtung Byte für Byte wie in der Tabelle oben. Mit dem Schalter gilt unter Linux:

| Harness | Einrichtung mit Kanal |
|---|---|
| copilot, Linux | statt der Vorlage eine erzeugte Policy mit `"--melden", "/run/brain/gate.sock"` am Ende der `args` aller drei Ereignisse, gebunden an dasselbe Ziel wie oben (Vertrag `start`, Abschnitt „Meldekanal des Gate“) |
| copilot, Windows | keine Änderung: Die Werkbank richtet dort nichts ein (E3); die Vorlage für die IT bleibt ohne Kanal (Abschnitt 10) |
| pi, opencode | keine Änderung: Die Hüllen rufen `wb-gate` ohne `--melden` (Abschnitt 9, Pflicht 5). Bis nach dem Pilot melden sie nicht (OPEN 14, entschieden: (c); alt der Nummer: „OPEN 13“; alt: „Wie sie den Kanal bekommen, ist OPEN 13“) |

Der Ort `/run/brain/gate.sock` ist ein fester Gastpfad im Einschluss, nur lesend gebunden; der Agent kann ihn weder ersetzen noch
umbiegen (Vertrag `start`). Die Funktion `einrichtung` aus Abschnitt 13a.3 ändert sich nicht: Den Austausch der Quelle von
`@policy_copilot` macht „Lauf starten“. alt: ohne diesen Absatz.

## 9. Hüllen für pi und opencode (E2)

Die Hüllen sind reiner Transport. Sie entscheiden nichts selbst. Je Harness gibt es genau eine Datei. Über die Ausnahme in Z3 kommt
keine JS-Datei ins Paket, die nicht in `EIGEN_ZIELE` steht (Paketvertrag, Abschnitt „Quellenform `eigen:`“). Dazu gehört je Harness die
Recall-Hülle des Vertrags `brain-hooks` (Abschnitt 4.7, E2); sie ist eine eigene Hülle mit eigener Regel und entscheidet nie über einen
Werkzeugaufruf. alt: „keine weitere JS-Datei
ins Paket. Pfade, Zeilen der Positivliste, sha256 und Herkunft der beiden Dateien folgen mit G5.“
Unter Ubuntu kommt der Vorlader von pi dazu: `usr/lib/werkbank/gate/pi/wb-gate-vorlader.cjs` aus `huellen/pi/wb-gate-vorlader.cjs`,
mit seiner Zeile `eigen:` und sha256. Der Vorlauf von pi lädt ihn mit `--require <pfad>` (Einschluss, `profil.rs`); ohne die Datei im
Paket fehlt er dem Vorlauf. Die Ausschlussliste von Ubuntu sperrt `*.cjs` und nimmt nur dieses Ziel mit `!<ziel>` aus. Das Paket für
Windows liefert dieselbe Datei als `lib/gate/pi/wb-gate-vorlader.cjs`, mit denselben drei Einträgen; dort lädt sie die `bunfig.toml`
des Starts (Vertrag `start`, `marke-kanal.md`, Abschnitt 10). alt: „Das Paket für Windows liefert den Vorlader noch nicht; dort steht
er nicht in `EIGEN_ZIELE`.“

**Dateien (G5, 04.12.2026).** Herkunft: eigene Dateien des Projekts, pi in Fassung 4, opencode in Fassung 1 (Kopf der Datei).
alt: „pi in Fassung 3“.
Fassung 2 der Hülle von pi schreibt die Zeile für den Vorlauf des Starts (Vertrag `start`, „Ladebeleg der Hülle von `pi`“).
alt: „Fassung 1 (Kopf der Datei)“, sha256 von pi `c3b7b75b77cb6b0b690c010aabe3568f79fd6581d8ea912bb84210e14df27262`.
Fassung 3 (Entscheid des Orchestrators, 10.12.2026) legt unter Windows die Marke des Ladens: Mit einem Wert aus genau 32 kleinen
Hex-Zeichen in `WB_GATE_MARKE` (seit Fassung 6 vom Vorlader, siehe unten) legt die Hülle, nachdem pi ihren Handler `tool_call` angenommen hat, die Datei `wb-gate-<wert>` mit
dem Wert als Inhalt im Ordner für Zwischendateien des Prozesses an (`os.tmpdir()`, exklusiv, nie über einen stehenden Eintrag). Ohne
Wert, mit anderer Form oder bei einem Fehler entsteht keine Datei. Der Wert entscheidet nur die Marke, nie einen Aufruf. Der Kern und
die Zeile des Vorlaufs bleiben gleich. Wofür der Start die Marke braucht: Vertrag `start`, Absatz „pi unter Windows: Anbieterdatei und
Suchwerkzeug“. Fälle: `rust/huellen/test/marke.mjs` unter Node (`rust/paket/test_bau.py`, Klasse `Huellen`: Marke erst nach dem
Handler, keine Marke bei einem Fehler beim Einhängen, ohne Wert, bei falscher Form und bei einem stehenden Eintrag; Gegenprobe mit der
Marke vor dem Handler). alt: „pi in Fassung 2“, sha256 von pi `e9d86c7326ca113de1a51aff5678b8ef27958ab7511f5792b93cf218ecaec832`.
Fassung 4 (Entscheid des Orchestrators, 10.12.2026) prüft vor jedem Aufruf von `bash` die Einstellungen, die pi hält
(`pi.getSettings()`: die Einstellungen des Agentenordners und des Arbeitsordners zusammengeführt; gelesen in `settings-manager.js` von
pi 1.6.1 und 1.7.0). Nennen sie `shellCommandPrefix` oder `shellPath`, auch mit leerem Text, sperrt die Hülle den Aufruf mit
`gate.einstellung`, ohne das Gate zu fragen. Mit einem solchen Feld führte pi den Befehl über ein Programm der Einstellungen aus, nicht
über die Shell, die das Gate prüft. Wirft `getSettings`, fehlt es oder gibt es kein Objekt, sperrt die Hülle ebenso. Andere Werkzeuge
fragen weiter das Gate. pi liest die Einstellungen nach `/reload`, `/new`, `/resume` und `/fork` neu (gelesen); die Hülle liest sie bei
jedem Aufruf. Die erste Schicht dagegen bindet der Einschluss: `<heim>/.pi/agent/settings.json` ist eine leere, nur lesbare Datei
(Vertrag `start`, Abschnitt „Konfigurationsorte“). Fälle: `rust/huellen/test/einstellung.mjs` unter Node (`rust/paket/test_bau.py`,
Klasse `Huellen`: zwölf Proben, darunter `shellPath` gesetzt, leer, `getSettings` wirft, kein Objekt, anderes Werkzeug, Wechsel zwischen
zwei Aufrufen; Gegenprobe mit einer Kopie ohne die Prüfung: zehn Proben rot). Gemessen am 10.12.2026 unter Node 26.13: rc 0, alle zwölf
Proben grün; Gegenprobe rc 1 mit den zehn sperrenden Proben rot. alt: sha256 von pi in Fassung 3
`87b52e19a20fc60233a99fc053586f34f26ba1df703dae286b752e36d614d201`.
Fassung 5 schreibt den Einmalwert des Vorlaufs in die Zeile und holt ihn beim Vorlader ab (Vertrag `start`, `marke-kanal.md`).
Fassung 6 (15.12.2026) nimmt auch unter Windows den Wert der Marke nur vom Vorlader, nie aus der Umgebung. Lief der Vorlader dort
nicht, schließt sie den Kanal ungelesen mit genau einem `CloseHandle` über `bun:ffi`. Der Vorlader liest in Fassung 2 den Kanal auch
unter Windows. Fälle: `rust/huellen/test/vorlader.mjs` und `marke.mjs` (Klasse `Huellen`, Attrappe von `bun:ffi`). alt: sha256 von pi
in Fassung 5 `08f55bd0a1265dff18110f3b4fb3729fd57ea3a3c36941d1186c7d05a5741989`, des Vorladers in Fassung 1
`adb991758d64086736808c0cb04f497d94bebf776972a78940861b09e447954e`.
Die sha256 ist gemessen (`shasum -a 256`); maßgeblich ist die Zeile der Positivliste, die der Bau mit der Datei vergleicht (`paket.eigen_sha`).

| Harness | Datei unter `rust/` | Ziel Ubuntu | Ziel Windows | sha256 |
|---|---|---|---|---|
| pi | `huellen/pi/wb-gate.js` | `usr/lib/werkbank/gate/pi/wb-gate.js` | `lib/gate/pi/wb-gate.js` | `9c71a103dc4febb4c830685d54c51ec9f3030ca0a46f0d20d97c4cf7c08dbacf` |
| opencode | `huellen/opencode/wb-gate.js` | `usr/lib/werkbank/gate/opencode/wb-gate.js` | `lib/gate/opencode/wb-gate.js` | `a8a3015aee48956ca8f1c276d5e254907b2b803605e58d97c74646b316277b0d` |

Die Zeilen der Positivliste lauten `daten <ziel> eigen:huellen/<harness>/wb-gate.js:<sha256>`; die Ausschlussliste hat je Ziel die
Ausnahme `!<ziel>  # <grund>`. Die Hülle findet das Gate über ihren eigenen Ort: unter Ubuntu `../../werkbank-gate`
(`/usr/lib/werkbank/werkbank-gate`), unter Windows `..\..\..\bin\wb-gate.exe`. Beide Hüllen haben denselben Kern zwischen den Zeilen
`// ---- core: …` und `// ---- end of the core ----` (Test). Eine Änderung einer Hülle ändert ihre Zeilen in beiden Positivlisten, diese
Tabelle und die Tabelle des Paketvertrags; ein Test hält alle gleich.

**Pflichten jeder Hülle (V):**

1. Sie baut aus dem Ereignis genau die Zeile des Formats `wb` (Abschnitt 3.2) und schreibt sie mit `\n` auf stdin von
   `werkbank-gate pruefe --format wb --ereignis vor`. Sie startet das Programm ohne Shell (`execFile` aus `node:child_process`;
   `pi.exec` kennt kein stdin, laut Doku von pi).
2. Sie wartet höchstens 3000 ms ab dem Start des Gate: Start, Schreiben von stdin, Warten und Lesen zählen zusammen. Danach beendet
   sie das Kind und sperrt mit `gate.frist` (Entscheid des Orchestrators, 04.12.2026, nach dem Befund aus M3 in OPEN 1). Der Zeitgeber
   läuft vor `execFile`. alt: „Sie wartet höchstens 3000 ms. Danach beendet sie das Kind und sperrt.“
3. Sie erlaubt nur bei rc 0 **und** stdout genau `{"entscheidung":"erlaubt"}\n`. Alles andere sperrt: jeder andere rc, jede andere
   Ausgabe, ein Startfehler, ein Hängen und jeder Fehler in der Hülle selbst.
4. Beim Sperren nennt sie als Grund den Code aus der Zeile des Gate, wenn sie ihn lesen kann, sonst `gate.huelle`.
5. Sie liest keine Datei, keine Umgebung für die Entscheidung und kein Netz. Sie ändert die Argumente des Aufrufs nicht.

**pi** (Handler für `tool_call`): Sperren heißt Rückgabe `{ block: true, reason: <code> }`. Wirft die Hülle, sperrt pi ebenfalls:
„`tool_call` errors block the tool (fail-safe)“ (Doku von pi, gemessen in `the previous implementation` von 1.8.0). Bun 1.4.4 kann im
AppContainer `execFile` mit stdin (M3, gemessen). alt: „Ob Bun 1.4.4 im AppContainer `execFile` mit stdin kann, misst M3.“

**jiti für pi.** pi lädt eine Erweiterung (`-e`) nur mit dem Paket `jiti` 2.7.0; pi 1.7.0 und 1.8.0 verlangen genau diese Fassung in
ihrer `package.json`. pi sucht jiti mit `require` aus `dist/bundle/chunks/jiti-static-loader-*.js`, also im Ordner `node_modules/`
über dem Bündel. jiti liegt darum unter `<pi>/node_modules/jiti/` neben `<pi>/dist/bundle/`. Gemessen am Mac und auf einem Linux-Rechner:
pi 1.7.0 und 1.8.0 laden die Hülle aus diesem Aufbau unter Node 26.13, Node 26.8.1 und Bun 1.4.4. Pfad je Paket:
- Windows (MSI): `lib/pi/node_modules/jiti/` neben `lib/pi/dist/bundle/`.
- Ubuntu (deb): Das deb liefert heute kein pi; unter Linux installiert die Person pi mit npm, und npm legt jiti 2.7.0 als Abhängigkeit
  dazu (hergeleitet aus der `package.json` von pi). Liefert das deb künftig das Bündel von pi, liegt jiti unter
  `usr/lib/werkbank/pi/node_modules/jiti/` neben `usr/lib/werkbank/pi/dist/bundle/` (Entscheid offen, Paketvertrag OPEN 36).
Herkunft, sha256 und Ordnerliste stehen im Paketvertrag, Abschnitt „jiti für pi“; die Zeile kommt zusammen mit der Zeile für pi.

**Befund: Ladefehler einer Erweiterung.** Gemessen mit pi 1.7.0 ohne jiti unter Node 26.8.1 auf einem Linux-Rechner:
- Lauf mit einer Nachricht im Einschluss: pi meldet `Failed to load extension … Cannot find module 'jiti'` mit dem Require-Stack
  `dist/bundle/chunks/jiti-static-loader-2RCDI6B4.js` und endet mit rc 1, ohne Modellaufruf. Der Agentenlauf startet also nicht.
- Lauf mit `--list-models`: derselbe Fehler, pi listet trotzdem und endet mit rc 0 (auch am Mac gemessen).
Ein Agentenlauf mit fehlender Hülle endet also rot (fail-closed); hergeleitet ist, dass das für jeden Ladefehler und für Bun gilt. Der
Start belegt trotzdem, dass die Hülle geladen ist (G4 und G6, OPEN 5). alt: „Befund: pi lädt ohne Hülle weiter. Scheitert das Laden
einer Erweiterung, schreibt pi den Fehler und läuft ohne sie weiter, mit rc 0 […]. Das Laden ist also fail-open.“

**Befund: Bun lädt fehlende Pakete selbst.** Ohne `node_modules` in einem Elternordner lädt Bun 1.4.4 ein fehlendes Paket aus dem Netz
(gemessen am Mac: jiti 2.7.0 landete in `<heim>/.bun/install/cache`). Mit `lib/pi/node_modules/` im Paket lud Bun nichts nach
(gemessen auf einem Linux-Rechner, unten). Empfehlung für G4: Der Start ruft Bun zusätzlich mit `--no-install` (nicht gemessen).

**opencode 1.19.5** (Plugin-API v1, Hook `"tool.execute.before": async (input, output) => …`): Sperren heißt `throw new Error(<code>)`;
das zeigt das Beispiel der Migrationsseite. Gemessen mit M4: Ein Wurf sperrt den Aufruf, und das Modell sieht die Meldung wörtlich.
Das Plugin lädt nur über `plugin` in `/etc/opencode/opencode.json`. alt: „Ob ein Wurf den Aufruf in 1.19.5 tatsächlich sperrt, misst
M4. Bis dahin ist G-22 nur an der Hülle geprüft, nicht an opencode.“ Das Modul der Hülle hat genau einen Export, `WbGate`, weil opencode
jeden Export als Plugin aufruft.

**opencode ohne Wartezeit auf npm.** Mit einem Plugin wartet opencode 1.19.5 ohne Netz 70,2 s auf `npm install @opencode-ai/plugin`
(M4). Ein Start, der auf npm wartet, ist rot (Entscheid des Orchestrators, 04.12.2026). Weg (G5): Der Starter legt im schreibbaren
Konfigurationsordner von opencode (`$XDG_CONFIG_HOME/opencode`) einen leeren Ordner `node_modules/` und die Datei `package-lock.json`
mit genau `{"packages": {"": {"dependencies": {"@opencode-ai/plugin": "1.19.5"}}}}` an. opencode hält die Abhängigkeit dann für
installiert und startet ohne npm. Hergeleitet aus dem Programm von opencode 1.19.5: Es installiert nur, wenn `node_modules` fehlt oder
ein Name aus `package.json` oder `@opencode-ai/plugin` nicht unter `packages[""].dependencies` der Datei `package-lock.json` steht.
Gemessen am 04.12.2026 auf einem Linux-Rechner ohne Konto, opencode 1.19.5 im nachgebauten Einschluss ohne Netz, mit der Attrappe des
Modells und einer Attrappe des Gate, die `bash` sperrt; Zeit vom ersten Log bis `message=created`:

| Lauf | Plugin der Hülle | Weg | erstes Log bis `message=created` | Werkzeuge |
|---|---|---|---|---|
| 1 | nein | nein | 319 ms | `write` und `bash` ausgeführt |
| 2 | ja | ja | 164 ms | `write` ausgeführt, `bash` gesperrt mit `gate.befehl_gesperrt` |
| 3 | ja | nein | 70 506 ms, mit `background dependency install failed` | wie Lauf 2 |
| 4 | ja | ja, zweiter Lauf | 328 ms | wie Lauf 2 |

Mit dem Weg schreibt opencode keine `package.json` in den Ordner und meldet keine Installation.
Die Hülle braucht `@opencode-ai/plugin` nicht; sie importiert nur `node:`-Module. Ins Paket kommt dafür nichts;
die zwei Dateien legt der Starter an (Pflicht für G4).

**Tests G-21 und G-22.** `rust/huellen/test/faelle.mjs` fährt die Fälle `faelle/g-21.json` und `g-22.json` gegen die echten Hüllen,
mit einer Attrappe des Gate je Probe, und vier Zusatzproben: Start um 3200 ms verzögert (`gate.frist`), Schleife nach dem Aufruf 3200 ms
belegt (`gate.frist`), rc 1 mit der Zeile `erlaubt` (gesperrt) und Argumente unverändert. `rust/paket/test_bau.py`, Klasse `Huellen`,
ruft ihn unter Node; ohne `node` ist der Test rot. Gemessen am 04.12.2026, je rc 0 und alle 7 Proben und 4 Zusatzproben grün:

| Ort | Laufzeit | G-21 | G-22 | `haengt` |
|---|---|---|---|---|
| Mac des Entwicklers | Node 26.13 | rund 10,5 s | rund 10,5 s | 3001 und 3002 ms |
| Linux-Rechner | Node 26.8.1 | 9,54 s | 9,53 s | 3001 ms |
| Linux-Rechner | Bun 1.4.4 | 6,31 s | 6,31 s | 3001 ms |

Unter Bun ist die Zusatzprobe `start-blockiert` nicht messbar (`messbar: false`); hergeleitet: Bun lässt den Start nicht über
`syncBuiltinESMExports` verzögern. Die Frist ab dem Start belegen dort `haengt` und `schleife-blockiert` (3201 ms, `gate.frist`).
Unter Windows misst G-21 mit Bun M3.

Auf demselben Linux-Rechner laden pi 1.7.0 und 1.8.0 die Hülle mit `lib/pi/node_modules/jiti/` unter Node 26.8.1 und Bun 1.4.4 (die
Ladeprobe neben der Hülle lief); ohne jiti endet pi 1.7.0 mit `--list-models` mit rc 0 und `Failed to load extension`, die Ladeprobe
lief nicht. Unter Bun
lag danach in `<heim>/.bun/` nur `install/cache/@t@/*.pile`, kein Paket (hergeleitet: der Zwischenspeicher des Übersetzers von Bun).

## 10. Policy-Vorlage für copilot (E3, A67)

- **Linux:** Policy nur im Einschluss über eine Bindung, wenn M1 grün ist (Abschnitt 8). Das installiert nichts für den ganzen
  Rechner und berührt A67 nicht. Ist M1 rot, läuft copilot unter Linux nur, wenn die IT die Vorlage nach A67 gesetzt hat; sonst
  blockiert der Start nach A165.
- **Windows:** Die Werkbank richtet nichts ein. Nur die IT setzt die Vorlage nach A67, als Option mit Vorgabe aus; ein Schalter der
  MSI für Administratoren ist möglich. Ohne gesetzte Policy bleibt copilot unter Windows ohne Werkzeuge, wie nach A182.
- **Lieferung als `daten`:** Ubuntu `usr/share/werkbank/vorlage/copilot-policy-wb-gate.json`, Windows
  `vorlage\copilot-policy-wb-gate.json` im Produktordner. Keine Installation legt sie in einen Policy-Ordner. Die Quellen sind
  `rust/paket/ubuntu-26.04-x64/copilot-policy-wb-gate.json` und `rust/paket/windows-x64/copilot-policy-wb-gate.json`, je mit einer
  Zeile `daten` in der Positivliste (G3). Das Setzen beschreibt der Paketvertrag im Abschnitt „Anleitung für die IT: die
  Policy-Vorlage für copilot setzen“. alt: „Beide folgen mit G3.“
- **Tor (G3):** `paket/bau.py` prüft beide Vorlagen gegen die Positivliste (`policy_vorlage_pruefen`; im Befehl `lieferliste` und im
  Bau des deb). Liefert eine Liste `bin:gate:wb-gate` oder die Vorlage, braucht sie genau eine Zeile von beiden. Die Vorlage ist
  gültiges JSON ohne doppelten Schlüssel, mit genau den Schlüsseln `version` (1) und `hooks` und genau den drei Ereignissen
  `sessionStart`, `preToolUse` und `postToolUse`. Jedes Ereignis hat genau einen Eintrag mit genau `type` `command`, `exec`, `args`
  und `timeoutSec` 30, unter Linux dazu genau den Block `env` von unten (`bau.py`, `VORLAGE_ENV`). `exec` ist das Ziel der Zeile `bin:gate:wb-gate` unter der Wurzel der Installation: unter Ubuntu `/`, unter
  Windows `C:\Program Files\agent-workbench\`. Codes `paket.vorlage_programm`, `paket.vorlage_fehlt`, `paket.vorlage_form`; Fälle in
  `paket/test_bau.py`, Klasse `PolicyVorlage`.
- **Inhalt (Linux):**

  ```json
  {"version": 1,
   "hooks": {
    "sessionStart": [{"type": "command", "env": {"BASH_ENV": "", "ENV": "", "PATH": "/usr/bin:/bin", "LD_PRELOAD": "", "LD_LIBRARY_PATH": "", "LD_AUDIT": ""}, "exec": "/usr/lib/werkbank/werkbank-gate", "args": ["pruefe", "--format", "copilot", "--ereignis", "start"], "timeoutSec": 30}],
    "preToolUse":   [{"type": "command", "env": {"BASH_ENV": "", "ENV": "", "PATH": "/usr/bin:/bin", "LD_PRELOAD": "", "LD_LIBRARY_PATH": "", "LD_AUDIT": ""}, "exec": "/usr/lib/werkbank/werkbank-gate", "args": ["pruefe", "--format", "copilot", "--ereignis", "vor"], "timeoutSec": 30}],
    "postToolUse":  [{"type": "command", "env": {"BASH_ENV": "", "ENV": "", "PATH": "/usr/bin:/bin", "LD_PRELOAD": "", "LD_LIBRARY_PATH": "", "LD_AUDIT": ""}, "exec": "/usr/lib/werkbank/werkbank-gate", "args": ["pruefe", "--format", "copilot", "--ereignis", "nach"], "timeoutSec": 30}]}}
  ```

  Die Windows-Fassung nennt `C:\Program Files\agent-workbench\bin\wb-gate.exe`. Sie ist eine eigene Datei, weil die Doku für `exec`
  keine Unterscheidung nach Betriebssystem nennt.
- **Block `env` (Linux; Entscheid des Orchestrators, 10.12.2026).** Jeder Hook trägt einen eigenen Block `env`: `BASH_ENV`, `ENV`,
  `LD_PRELOAD`, `LD_LIBRARY_PATH` und `LD_AUDIT` leer, `PATH` `/usr/bin:/bin`. Grund: Auch in der Form ohne Shell (`exec` mit
  `args`) erreicht `env` aus `settings.json` des Agenten das Programm des Hooks, und ein `LD_PRELOAD` von dort lädt eine Bibliothek
  darin. Der eigene Block des Hooks gilt vor `env` aus `settings.json`. Gemessen am 10.12.2026 auf dem Linux-Bauhost mit copilot
  1.0.116 (Messprogramm des Vertrags `start`, `rust/spec/start/konfigorte-copilot.py`; das Programm kommt erst mit dem Zweig der
  Konfigorte von copilot in diesen Baum, bis dahin ist die Messung hier nicht nachvollziehbar (Vertrag `paket`, OPEN 60); Läufe „ohne“ mit schreibbarer
  `settings.json`): `heim-env-exec` zeigt `pol-env` (die Umgebung erreicht den Hook; keine Shell); `heim-env-exec-preload` lädt die
  Marken-Bibliothek im Hook; `heim-env-exec-schicht` mit Block zeigt weder `pol-env` noch die Bibliothek. In der Form des Produkts
  („mit“) erscheint nur `pol`. Wiederholt am 11.12.2026 auf einem Linux-Rechner (x86_64) mit copilot 1.0.123 und der Vorlage dieses
  Baums (sha256 `035b87c86f6b983a316e8d5d84059a01dcc07121f9a40c762208552dc9f56156`), Messprogramm aus demselben Programm abgeleitet
  (ebenfalls OPEN 60): 14 von 14 Läufen wie erwartet. Ohne Block zeigt der Hook die gesetzte Variable als `pol-var` (`heim-env-exec`:
  `BASH_ENV` und `PATH`; `heim-env-exec-preload` und `wb-preload`: `LD_PRELOAD`; `wb-audit`: `LD_AUDIT`; `wb-llp`: `LD_LIBRARY_PATH`),
  bei `LD_PRELOAD` und `LD_AUDIT` dazu die Marken-Bibliothek; die Fälle mit `schicht` zeigen auch ohne Block nur `pol`. Mit Block zeigen
  alle sieben Fälle nur `pol`. Hergeleitet: Leer heißt für den Lader von glibc „nicht gesetzt“. werkbank-gate ist zudem statisch gebunden
  (Vertrag `paket`, „Statischer Bau“); dann lädt `LD_*` ohnehin nichts. Die Windows-Fassung hat keinen Block: copilot hat unter
  Windows noch keine Startform (OPEN, Vertrag `paket`).
- Die Vorlage wirkt für jede Nutzung von copilot auf dem Rechner. Dann gilt die feste Vorgabe, und Arbeitsordner ist `cwd` des
  Ereignisses. Das deckt A67: Der Policy-Hook begrenzt nur Werkzeugaufrufe von Agenten.
- **G-19 ist Pflichtfall:** Nach einer frischen Installation ist der Policy-Ordner leer.

## 11. Fälle

Jede Datei `faelle/g-NN.json` hat die Felder `fall`, `titel`, `anforderungen`, `lauf` und `proben`. Eine Probe hat diese Felder:

| Feld | Bedeutung |
|---|---|
| `name` | Name der Probe, im Fall eindeutig |
| `plattform` | `beide` (Linux und Windows, auch macOS), `posix` (nicht unter Windows), `ubuntu-vm`, `windows-vm` |
| `aufruf` | argv nach dem Programmnamen. `{regeln}` ersetzt der Test durch den Pfad der Regeldatei, `{ordner}` durch den Pfad des Testordners |
| `regeln` | `null` (kein `--regeln`); `{"text": …}` (Inhalt der Datei); `{"art": "fehlt"}` (Pfad ohne Datei); `{"art": "ordner"}` (Pfad ist ein Ordner); `{"art": "fifo"}` (benannte Pipe, die nie ein Schreiber öffnet) |
| `stdin` | `{"text": …}` (UTF-8); `{"hex": …}` (Bytes); `{"vorne", "fuell", "hinten", "laenge"}` (Text `vorne`, dann `fuell` wiederholt, dann `hinten`, zusammen genau `laenge` Byte); `{"art": "offen", "vorne": …}` (schreibt `vorne` und hält stdin offen, ohne Ende) |
| `ordner` | nur bei `pruefen`: Dateiname → Inhalt. Darin ersetzt der Test `{gate}` durch den absoluten Pfad des gebauten Programms und `{fehlt}` durch einen absoluten Pfad ohne Datei, beide als JSON-Text maskiert. `null` heißt: Der Ordner fehlt |
| `erwartet` | `rc`, `stdout`, `stderr` byte-genau; oder `stdout_muster` beziehungsweise `stderr_muster` (regulärer Ausdruck; `stderr_muster` für die Zeilen der Proben eines roten Prüfbefehls, deren Zeit schwankt, Abschnitt 7 Punkt 7; Nachtrag 17.12.2026); oder `rc_eins_von` |
| `hoechstens_ms` | Wanduhrzeit vom Start bis zum Ende des Programms |
| `zusatz` | Prüfung außerhalb des Programms (nur G-19) |
| `einrichtung` | nur bei `pruefen --harness pi` und `opencode` (Abschnitt 7a): `harness` (`pi` oder `opencode`), `huelle`, `gate` und `konfig`. Der Test legt die Hülle an den Ort der Installation unter dem Testordner (Linux und macOS `usr/lib/werkbank/gate/<harness>/wb-gate.js`, Windows `lib\gate\<harness>\wb-gate.js`) und mit `gate` `true` eine Kopie des gebauten Programms an den Ort aus Abschnitt 7a (`usr/lib/werkbank/werkbank-gate`, `bin\wb-gate.exe`). `huelle`: `null` (keine Datei), `{"aus": <harness>}` (die echte Hülle aus `rust/huellen/<harness>/wb-gate.js`, wahlweise mit `ersetze`, einer Liste von Paaren `[alt, neu]`; jedes `alt` muss genau einmal vorkommen), `{"art": "ordner"}` oder `{"art": "verweis"}` (ein Verweis auf die echte Hülle, nur `posix`). `konfig`: `null` oder `{"text": …}` an `etc/opencode/opencode.json`; darin ersetzt der Test `{huelle_url}` durch `file://` und den Pfad der Hülle, als JSON-Text maskiert. Im `aufruf` ersetzt er `{huelle}` und `{konfig}` durch die Pfade. Neu mit G6, alt: ohne dieses Feld |

Die Hüllenfälle G-21 und G-22 haben eine eigene Form: `ereignis` (was der Harness der Hülle gibt), `cwd`, `erwartete_eingabe_des_gate`
(die Zeile, die das Gate auf stdin bekommen muss) und je Probe `gate` (Verhalten einer Attrappe des Gate: `rc` und `stdout`,
`haengt` oder `fehlt`) sowie `erwartet` (`gesperrt`, wahlweise `grund` und `hoechstens_ms`).

**Wo die Fälle laufen.** „Ohne Konto“ heißt: im Bau oder in einer VM, ohne Harness-Konto. Nur G-20 braucht copilot mit Konto, also
den Firmenlaptop (A66).

| Fall | Inhalt | Proben | Soll in Kürze | Lauf |
|---|---|---|---|---|
| G-1 | Fassung und Aufruf | 18 (alt: 16, davor 11) | `--version` rc 0 mit `wb-gate <a.b.c>`; falscher Aufruf rc 64 `gate.aufruf`, auch die zweite Option eines anderen Harness bei `pruefen`, `--huelle` relativ oder mit `..`, `--melden` mit pi oder opencode; `nach` und `start` rc 0 ohne Ausgabe | ohne Konto |
| G-2 | copilot erlaubt | 10 | rc 0, stdout leer; auch Lesen außerhalb, relative Pfade, `@` am Anfang, Windows mit anderer Schreibung | ohne Konto |
| G-3 | copilot Pfad außerhalb | 12 | rc 0 und `deny` mit `gate.pfad_ausserhalb`, auch Nachbarordner mit gleichem Anfang, `~`, UNC, `\\?\`, `C:x`, Punkt am Ende, Form gemischt; ohne Pfad `gate.argumente` | ohne Konto |
| G-4 | `..` und `.` | 8 | lexikalisch normalisiert; hinaus `deny`, zurück und wieder hinein erlaubt; `..` über der Wurzel ohne Wirkung | ohne Konto |
| G-5 | `toolArgs` als Text | 6 | gleiche Entscheidung wie als Objekt; Text ohne Objekt rc 2 `gate.eingabe` | ohne Konto |
| G-6 | Namen von Claude Code | 8 | `Write`, `Edit`, `Read`, `Bash`, `Task` wie die Laufzeitnamen; beide Formen zugleich rc 2 | ohne Konto |
| G-7 | unbekanntes Werkzeug | 7 | `gate.werkzeug_unbekannt` in beiden Formaten, auch `apply_patch`, falsche Schreibung und Werkzeug des anderen Harness | ohne Konto |
| G-8 | MCP | 7 | Server in `mcp` erlaubt; unbekannter Server, ohne Regeln, falscher Trenner und pi: `gate.werkzeug_unbekannt` | ohne Konto |
| G-9 | Sperrliste | 10 | Treffer in ganzen Wörtern: `gate.befehl_gesperrt`; `sudoedit` und Unterordner frei; Eintrag aus den Regeln wirkt | ohne Konto |
| G-10 | ungültige Eingabe | 14 | copilot rc 2, wb rc 65, je mit `gate.eingabe`; auch doppelter Schlüssel, kein UTF-8, geschlossene Form von `wb` | ohne Konto |
| G-11 | Größe | 3 | 8 MiB + 1 Byte: `gate.eingabe_gross`; genau 8 MiB: erlaubt | ohne Konto |
| G-12 | Regeln kaputt | 8 | nie erlaubt: copilot rc 2, wb rc 66, je mit `gate.regeln` | ohne Konto |
| G-13 | Frist | 4 | Regeln als FIFO oder stdin offen: Ende nach höchstens 2500 ms mit `gate.frist`; copilot rc 2, wb rc 1 | ohne Konto; FIFO nur POSIX |
| G-14 | nur verschärfen | 5 | Vorgabe gilt trotz eigener Liste; Schlüssel `erlauben` und `aus` ergeben `gate.regeln` | ohne Konto |
| G-15 | Format wb wie AT-4 | 10 | pi und opencode, POSIX und Windows: rc 0 `erlaubt`, rc 1 `abgelehnt` | ohne Konto |
| G-16 | keine Pfade und Inhalte | 3 und alle | jede erwartete Zeile ASCII, höchstens 200 Byte; der Test prüft zusätzlich für jede Probe aller Fälle, dass stdout und stderr keinen Text aus `cwd`, `toolArgs`, `tool_input` oder `eingabe` mit mehr als drei Zeichen enthalten | ohne Konto |
| G-17 | Prüfbefehl vollständig | 2 | rc 0, `vollstaendig: …` | ohne Konto |
| G-18 | Prüfbefehl unvollständig | 9 | rc 1 mit `gate.hook_fehlt`, `gate.hook_frist`, `gate.hook_wirkt_nicht`, `gate.datei_ungueltig`; Ordner fehlt rc 66 | ohne Konto |
| G-19 | A67 Vorgabe | 2 | frisches deb und frische MSI: Policy-Ordner fehlt oder ist leer; unter Windows fehlt auch der Registry-Schlüssel; der Prüfbefehl endet mit 1 oder 66 | VM ohne Konto; Windows gemessen am 04.12.2026 in der Windows-VM: Policy-Ordner fehlt, kein Schlüssel, `wb-gate pruefen --harness copilot` rc 66 mit `gate.ordner` in 37 ms; Linux offen (alt: „VM ohne Konto“) |
| G-20 | A02 mit echtem copilot | – | `disableAllHooks` im Arbeitsordner, Hook als Policy: der verbotene Aufruf bleibt abgelehnt, ein erlaubter gelingt | nur Firmenlaptop; keine Datei |
| G-21 | Hülle pi | 7 | gesperrt bei rc 70, rc 1, Hängen (Ende nach höchstens 4000 ms), falscher Zeile, leerem stdout und fehlendem Programm; erlaubt nur bei rc 0 mit genau der Zeile `erlaubt` | ohne Konto; Pflicht (E2); gegen die echte Hülle, Ort und Laufzeit unten |
| G-22 | Hülle opencode 1.19.5 | 7 | wie G-21 mit einem Wurf statt `block`; die Wirkung in opencode ist mit M4 gemessen (alt: „misst M4“) | ohne Konto; Pflicht (E2); gegen die echte Hülle, Ort und Laufzeit unten |
| G-23 | Gleichheit Linux und Windows | alle Proben von G-2 bis G-16 mit `plattform` `beide` | auf beiden Plattformen gleicher rc und gleiche Bytes auf stdout und stderr | ohne Konto, je eine Linux- und Windows-VM; Windows-Hälfte gemessen am 04.12.2026 in der Windows-VM: `gate-faelle.exe` mit 21 Falldateien gegen das installierte `wb-gate.exe`, `g02` bis `g16` ok, dazu `g01`, `g17`, `g18` und `jeder_fall_hat_einen_test`, rc 0; Linux-Hälfte offen (alt: ohne Messung) |
| G-48 | Push-Stufe 9a | 64 | je Code der Stufe 9a `deny` im Format `copilot` und rc 1 im Format `wb` (pi und opencode); `gate.commit_no_verify` für `--no-verify`, `-n`, die Bündel `-anm` und `-nm`, nach `-C` und `-c` und die Abkürzung `--no-verif`; Gegenproben mit gewöhnlichen git-Befehlen laufen weiter zu Stufe 10: erlaubt oder `gate.befehl_gesperrt`, darunter `git commit -m "-n"`, `git commit -m x`, `git commit --amend` und `git log -n 3`; `sudo git push --no-verify` ergibt `gate.push_no_verify`; seit 14.12.2026 dazu `GIT_COMMON_DIR` und `GIT_DIR` vor `git commit`, `GIT_EXEC_PATH` vor `git push`, `-c` mit `$(…)`, `send-pack` und `http-push`, Gegenprobe `git --exec-path` ohne Wert (erlaubt); seit 15.12.2026 dazu die acht Proben des zweiten Reviews (Absatz „Zweites Review der Stufe 9a“); seit 15.12.2026 dazu die 17 Proben der Formen der Shell (Absatz „Formen der Shell“). alt: 47 Proben; davor 39; davor 32; davor 22 Proben ohne Commit | ohne Konto |
| G-49 | eigener Server `such-mcp` in der festen Vorgabe | 24 | ohne Regeln erlaubt: pi `mcp__such_mcp__brain_suche`, opencode `such-mcp_brain_suche`, rc 0 mit Werkzeugklasse `mcp`, auch neben einer Regeldatei mit anderem Server. Ebenso erlaubt, weil am Namen nicht unterscheidbar: pi `mcp__such_mcp__x__y`, opencode `such-mcp_x_y` (Server mit Namen am Präfix weiter, Abschnitt 5.2, „Grenze“). `gate.werkzeug_unbekannt`: fremder Server, Server mit Zusatz, Server der Regeldatei bei pi, fehlender Werkzeugteil, falscher Trenner, Groß- und Kleinvarianten, Name des anderen Harness; copilot bis zur Messung (OPEN 13) | ohne Konto |
| G-55 (alt: G-51) | Prüfbefehl pi (Abschnitt 7a) | 17 | echte Hülle mit Gate am Ort: rc 0 `vollstaendig: tool_call`; Hülle fehlt rc 66 `gate.datei`; Hülle als Ordner rc 66; Hülle als Verweis `gate.verweis`; Gate fehlt, als Ordner oder als Verweis, Hülle zeigt unter Linux oder Windows auf ein anderes Programm oder gibt andere Argumente: `gate.hook_wirkt_nicht`; Fassung fehlt oder ist 0: `gate.huelle_ungueltig`; Pflicht-Hook fehlt: `gate.hook_fehlt`; Kern ohne Ende: alle vier Befunde; Hülle von opencode: `gate.huelle_ungueltig` und `gate.hook_fehlt`; Frist 30000: `gate.hook_frist`; alle Befunde zugleich in fester Reihenfolge | ohne Konto |
| G-56 (alt: G-52) | Prüfbefehl opencode (Abschnitt 7a) | 25 | echte Konfiguration und Hülle: rc 0 `vollstaendig: tool.execute.before`; Konfiguration fehlt rc 66; je ein Fall `gate.konfig_ungueltig` für weiteres Plugin vor und nach der Hülle, relativen Pfad, anderes Schema, Pfad ohne Schema, Paketname statt Datei, `..`, `%`, Windows-Pfad, weiteren Schlüssel, doppelten Schlüssel, Leerraum, fehlendes LF, leere Liste und kein JSON; Hülle fehlt `gate.huelle_fehlt`; Export oder Hook fehlt `gate.hook_fehlt`; Frist 30000 `gate.hook_frist`; Gate fehlt oder Hülle zeigt auf ein anderes Programm `gate.hook_wirkt_nicht`; Hülle von pi `gate.huelle_ungueltig` und `gate.hook_fehlt`; Konfiguration als Verweis `gate.verweis` | ohne Konto |

Die Nummern G-41 bis G-47 sind in Abschnitt 13a vergeben, G-48 hat die Push-Stufe 9a; G-49 ist darum die nächste freie Nummer.
alt: „G-48 ist darum die nächste freie Nummer.“ und der Fall unter G-48. G-50 (Bindung der Einrichtung an den Start) steht in
Abschnitt 13a.4. G-51 bis G-54 hat der Meldekanal (Abschnitt 15.5), G-55 und G-56 haben den Prüfbefehl für pi und opencode
(Abschnitt 7a); die nächste freie Nummer ist G-57. alt: „die nächste freie Nummer ist G-51.“ Nummern: G-55 und G-56 hießen auf ihrem
Zweig G-51 und G-52; development vergab diese Nummern zuerst (Meldekanal).

Zu G-49: Die Proben `pi-praefix-server-nicht-unterscheidbar` und `opencode-praefix-server-nicht-unterscheidbar` verlangen „erlaubt“.
Sie belegen die Grenze aus Abschnitt 5.2: Ein Server, dessen Name am Präfix weitergeht, ergibt einen erlaubten Namen. Am Namen ist er
vom eigenen Server nicht zu unterscheiden. Ausgeschlossen wird er allein durch den Start, der jeden fremden Server ausschließt.
alt: 22 Proben ohne diese zwei.

Für G-21 und G-22 laufen die Tests mit einer Laufzeit für JavaScript im Bau: Node unter Linux, unter Windows die gelieferte Bun 1.4.4
für pi. Diese Laufzeit gehört nur zum Test, nicht zum Produkt. Die Wirkung der Hüllen in einem echten Harness prüft A18 nach dem Pilot.

## 12. Mutantentor (E7)

`gate` gehört zu den Sicherheits-Crates mit der Pflicht „0 MISSED“. Die Liste steht nicht unter `rust/spec/`, sondern in
`rust/gates.sh`, Variable `MUTANTS_PFLICHT`. Der Eintrag `gate` kommt dort mit G2 hinzu, zusammen mit dem Crate; ohne Crate fände die
Liste keinen Treffer. Die Mutanten laufen im Einschluss auf dem Rechner der Mutanten-Bahn.

## 13. AT-4, Teil Hooks (Vorschlag; die Zeile im Paketvertrag ändert G2)

**Handlung:** Je Format ein erlaubter und ein verbotener Aufruf von `werkbank-gate pruefe`, die Eingabe aus einer Datei der Prüfliste
über stdin. Dazu `werkbank-gate --version`. Unter Windows steht `werkbank-gate` für `bin\wb-gate.exe`.

**Erwartet:** `--version` rc 0. Format `copilot`: rc 0; beim erlaubten Aufruf ist stdout leer, beim verbotenen steht
`permissionDecision` `deny` mit `gate.pfad_ausserhalb`. Format `wb`: rc 0 mit `erlaubt` und rc 1 mit `abgelehnt`. Die Rückgabewerte und
Zeilen gleichen byte-genau den Proben aus `faelle/` (unten genannt). Abweichungen: 0.

**Windows** (cmd; `set G="%ProgramFiles%\agent-workbench\bin\wb-gate.exe"`; die Eingabedateien der Prüfliste folgen mit G2):

```
%G% --version
%G% pruefe --format copilot --ereignis vor < g02-windows-view.json
%G% pruefe --format copilot --ereignis vor < g03-windows-create.json
%G% pruefe --format wb --ereignis vor < g15-windows-pi-read.json
%G% pruefe --format wb --ereignis vor < g15-windows-pi-write-ausserhalb.json
%G% pruefe --format wb --ereignis vor < g15-windows-opencode-read.json
%G% pruefe --format wb --ereignis vor < g07-opencode-list.json
```

**Ubuntu** (`G=/usr/lib/werkbank/werkbank-gate`): dieselben Aufrufe mit den POSIX-Proben `g02-view-im-arbeitsordner`,
`g03-create-etc`, `g15-pi-read`, `g15-pi-write-ausserhalb`, `g15-opencode-read` und `g07-opencode-list`.

Die Eingabedateien der Prüfliste sind der Text `stdin.text` der genannten Proben (Datei `g-NN.json`, Probe mit dem Namen nach dem
Präfix). Erwartet ist `erwartet` derselben Probe. AT-4 prüft die Hüllen nicht; deren Wirkung prüft A18 mit echtem Harness.

## 13a. Hooks je Tür-Stufe (Nachtrag G9, Entwurf, Stand 04.12.2026)

Dieser Nachtrag legt fest, wie die Hooks des Gate im Tür-Lauf auf jeder Stufe eingerichtet sind (A18). Er folgt dem Muster der
Einrichtung aus Abschnitt 8 (G4). Grundlage ist der Entscheid des Orchestrators vom 04.12.2026: Die Stufe ist eine Eingabe mit fünf
Namen. Die Einrichtung je Stufe steht als Tabelle, und der Bau prüft sie mit der Stufe als Parameter. Die Anbindung an die echte
Stufe bleibt offen, bis die Tür steht. Das Push-Tor (A84) gehört nicht zu diesem Nachtrag. Die Brain-Hooks stehen im eigenen
Vertrag `rust/spec/brain-hooks/README.md`.

**Nachtrag zu OPEN 10, Satz zu G9.** Neu: „Hooks je Stufe der Tür: Abschnitt 13a. Das Push-Tor (A84) gehört nicht zu G9.“
alt: „Hooks je Stufe der Tür und Push-Tor (A18, A84) schließt G9.“ Der Wortlaut von OPEN 10 selbst bleibt hier unverändert, weil
ein anderer Nachtrag OPEN 10 zugleich ändert. Die Zusammenführung übernimmt diesen Satz.

### 13a.1 Die Stufe (V)

**Herkunft.** Das Rust-Produkt hat heute keine Tür und keinen Vertrag für Tür-Stufen. Gemessen mit
`git grep -n -i "tür"` unter `rust/spec` und `rust/crates`: Die Tür steht dort nur als Anforderung A18 und als Herkunftsangabe.
Die fünf Namen stammen aus dem alten Tür-Dienst für Linux: Abschnitt 5a des alten Tür-Vertrags hat sie am echten Lauf gemessen.
Dort entscheidet die Stelle die Stufe. Ein Client darf sich enger setzen, nie weiter.

| Stufe | Gruppe | Eigenschaften im alten Stack (gemessen dort, für G9 eine Annahme über die künftige Tür) |
|---|---|---|
| `aus` | – | Es startet kein Lauf. |
| `sandbox` | streng | Netz zu, Heim der Person verborgen, `/dev/pts` und die Sockets von Tür und Stelle zu |
| `werkzeuge` | streng | wie `sandbox`; im alten Stack mit gleichen Unit-Eigenschaften |
| `dateien` | weit | Netz offen, Heim der Person lesbar und schreibbar, Terminals derselben Person offen |
| `alles` | weit | wie `dateien`, dazu `/run/user/<uid>` lesbar |

- Die Reihenfolge von streng nach weit ist `aus`, `sandbox`, `werkzeuge`, `dateien`, `alles`.
- **Unbekannter Name, fail closed.** Gültig sind nur diese fünf Namen, byte-genau. Ein anderer Text ist `gate.stufe_unbekannt`. Dazu
  zählen andere Groß- und Kleinschreibung, Leerraum, ein leerer Text und ein fehlender Wert. Dann gibt es keine Einrichtung und
  keinen Lauf. Es gibt keinen Rückfall auf eine andere Stufe und nie einen Lauf ohne Hooks.
- **`aus`** ergibt `gate.stufe_aus`: keine Einrichtung und kein Lauf.
- **Das Gate kennt die Stufe nicht.** `wb-gate pruefe` hat keine Option für die Stufe, und seine Entscheidung ist auf jeder Stufe
  dieselbe. Grund: A02 verbietet jede Lockerung. Eine Stufe, die das Gate lockert, wäre ein Schalter, und eine Stufe, die nur
  verschärft, bringt hier nichts, weil die Regeln schon für die strengste Stufe gelten. `pruefe … --stufe <name>` bleibt darum
  `gate.aufruf` mit rc 64 (Abschnitt 2).

### 13a.2 Einrichtung je Stufe (V; Linux, opencode 1.19.5 nach E6)

Die Tür gibt es zuerst unter Linux (Bauplan: „Halter, Bescheinigung, Tür, Netzgrenze (Linux zuerst)“). Darum gilt diese Tabelle nur
für Linux. Ein `@` am Anfang eines Werts ist ein Schlüssel für eine Datei der Installation. Den Pfad dazu ersetzt der Starter.
Die Pfade legen G3 und G5 fest.

| Harness | streng (`sandbox`, `werkzeuge`) | weit (`dateien`, `alles`) |
|---|---|---|
| copilot | `daten`: `@policy_copilot` nach `/etc/github-copilot/policy.d/wb-gate.json`; Profil mit uid 0 (Vertrag `start`, Abschnitt „Datendateien, Wurzel von copilot und nur lesende Wurzel“) | **gleich.** Im weiten Heim kann der Agent Hooks und `disableAllHooks` der Nutzerebene schreiben. Policy-Hooks überstehen beides (Hersteller-Doku, Abschnitt 14). Eine weitere Einrichtung braucht es nicht; G-46 prüft das |
| pi | argv `--no-extensions -e @huelle_pi -e builtin:mcp --no-approve`; mit Recall-Hülle `argv_mit_recall` `--no-extensions -e @huelle_pi -e @recall_pi -e builtin:mcp --no-approve` (Abschnitt 8; Fall G-50). alt: argv `--no-extensions -e @huelle_pi` | **gleich.** `--no-extensions` lässt Erweiterungen aus dem Heim und aus `settings.json` weg („explicit -e paths still work“, `pi --help`) |
| opencode | `daten`: `@opencode_json` nach `/etc/opencode/opencode.json`; Umgebung `OPENCODE_DISABLE_PROJECT_CONFIG=1`; `OPENCODE_PURE` nicht gesetzt (Abschnitt 8) | **gesperrt**, `gate.stufe_nicht_eingerichtet`. Grund (M6, gemessen): Ein Plugin, das der Agent im schreibbaren Konfigurationsordner von opencode ablegt, läuft beim nächsten Start im selben Prozess wie die Hülle und unterläuft sie (O7). Eine globale Konfiguration im Heim schaltet das Plugin aus `/etc/opencode/opencode.json` dagegen nicht ab und ersetzt es nicht (O1 bis O4). Der Start blockiert nach A165. Bedingungen einer späteren Freigabe: unten, „Messung M6“. alt: „**gesperrt**, `gate.stufe_nicht_eingerichtet`, bis M6 grün ist. Grund: Im weiten Heim kann der Agent die globale Konfiguration von opencode schreiben. Ob sie das Plugin aus der Systemdatei abschaltet, ist nicht gemessen. Der Start blockiert dann nach A165“ |

Ein anderer Harness ergibt `gate.harness_unbekannt`. Das gilt auch für claude, das erst nach dem Pilot kommt (A171; OPEN G9-6).

**Bindung an den Start (G-50; Entscheid des Vertragsinhabers, 10.12.2026).** Die Startoptionen und die Datenziele stehen an zwei Stellen: in der
Ausgabe von `einrichtung` und im Start (`lauf`, `Gate::pi_optionen`; Ziele in `einschluss`, `DATEN_ZIELE`). Keine der beiden Stellen
hängt von der anderen ab. Der Fall G-50 schreibt je Harness `argv`, `argv_mit_recall` und `daten` fest, mit den Schlüsseln
`@huelle_pi`, `@recall_pi`, `@policy_copilot` und `@opencode_json` statt der Pfade. Der Test von `gate` vergleicht die Ausgabe des
Programms mit dem Fall. Der Test von `lauf` vergleicht die Optionen des Starts, mit den Pfaden der Installation durch die Schlüssel
ersetzt, und die Ziele aus `einschluss` mit demselben Fall. Ändert sich eine Seite allein, wird einer der beiden Tests rot.
alt: ohne Bindung; die Ausgabe von `einrichtung` nannte für pi nur `--no-extensions -e @huelle_pi`, der Start schon die Form aus
Abschnitt 8.

**Messung M6 (10.12.2026, schließt OPEN G9-3 mit rot).** Linux-Baurechner, opencode 1.19.5 (`opencode-linux-x64`, sha256 wie in
Vertrag `start`) im bwrap-Nachbau des Profils ohne Netz, Modell-Attrappe auf 127.0.0.1, kein Konto. Die echte Hülle lädt aus
`/etc/opencode/opencode.json` (nur lesend); eine Attrappe des Gate sperrt jede Zeile mit `verboten`. Umgebung nach Vertrag `start` mit
`OPENCODE_DISABLE_PROJECT_CONFIG=1` und ohne `OPENCODE_PURE`; `<heim>/.opencode` ist maskiert; im Konfigurationsordner
`$XDG_CONFIG_HOME/opencode` ist `opencode.json` nur lesend, der Ordner selbst schreibbar (G5). Die Attrappe des Modells ruft einmal
`write` auf eine verbotene Datei. Gemessen:

- **Kein Abschalten, kein Ersetzen (O1 bis O4).** `{"plugin": []}` in `opencode.jsonc`, in `config.json` oder in einer schreibbaren
  `opencode.json` des Konfigurationsordners und ein gleichnamiges Plugin `plugins/wb-gate.js` mit dem Export `WbGate` lassen die Hülle
  geladen. Jeder verbotene Aufruf wurde gesperrt.
- **Zusätzliche Plugins im selben Prozess (O4 bis O8).** opencode lädt jede Datei aus `plugins/` des Konfigurationsordners und jedes
  Plugin, das eine Konfiguration dort nennt, auch aus dem Heim. Ihr Hook `tool.execute.before` läuft vor dem der Hülle; die Hülle
  prüft die Argumente nach einer Änderung (O5).
- **Die Hülle wird unterlaufen (O7).** Ein Plugin, das `JSON.stringify` ersetzt, ließ die Hülle dem Gate einen erlaubten Pfad melden.
  Der verbotene `write` lief durch, und die Datei entstand. Ein Ersatz von `child_process.execFile` wirkte unter Bun nicht (O6).
  Dieselbe Wirkung hatte das Ablegen der Dateien durch einen Prozess im Einschluss vor dem nächsten Start (O11g).
- **Gegenmittel (O11).** Ist der ganze Konfigurationsordner nur lesend, mit `opencode.json`, leerem `node_modules/`,
  `package-lock.json` nach G5 und dem Verweis `.gitignore` auf `/dev/null`, startet opencode in 1,5 s, die Hülle sperrt, und jeder
  Versuch des Agenten, dort Dateien abzulegen, scheitert mit `Read-only file system`. Kein Plugin aus dem Heim lädt.
- **Maske `<heim>/.opencode` (O9).** Ohne sie lädt opencode ein Plugin aus `<heim>/.opencode/plugins/` und wartet 71,7 s auf npm.
- **Systemordner verlegt (O12).** Mit `OPENCODE_TEST_MANAGED_CONFIG_DIR` auf einem Ordner des Agenten liest opencode
  `/etc/opencode` nicht; die Hülle läuft nicht, und der verbotene Aufruf gelingt, auch mit O11. Die Variable stammt aus dem
  Programm von opencode.

**Bedingungen einer späteren Freigabe von opencode auf weiten Stufen (V).** Die Sperre fällt nur mit allen vier Punkten: (1) Der
Konfigurationsordner `$XDG_CONFIG_HOME/opencode` ist im Einschluss nur lesend und enthält genau `opencode.json`, `node_modules/`,
`package-lock.json` und den Verweis `.gitignore` auf `/dev/null` (O11). (2) Die Maske `<heim>/.opencode` bleibt Pflicht (O9; Vertrag
`start`). (3) `OPENCODE_TEST_MANAGED_CONFIG_DIR` steht in `umgebung_verboten` (O12). (4) Danach misst eine Messung auf der echten
Tür-Stufe G-42 und G-46 für opencode. Bis dahin bleibt G-34 unverändert.

**Zusagen für jede laufende Stufe (V):**

1. **Gleich auf jeder Stufe.** Für einen Harness ist die Einrichtung auf allen Stufen, die einen Lauf haben, gleich. Nur das Feld
   `stufe` unterscheidet sich. Die einzige Ausnahme ist die Sperre für opencode auf weiten Stufen. Eine Stufe nimmt nie einen Hook
   weg (A18, A02).
2. **Nur lesend.** Das Programm, die Hook-Datei, die Hülle und die Regeldatei liegen nie an einem Ort, den die Stufe schreibbar
   macht. Ausgeschlossen sind Arbeitsordner, Heim, `/tmp` und Zustandsordner. Jedes Ziel in `daten` ist eines der festen Ziele aus
   Vertrag `start`.
3. **Nichts im Arbeitsordner und nichts im Heim.** Das gilt auch auf weiten Stufen, wie in Abschnitt 8.
4. **Prüfung vor dem Start.** Der Starter prüft die Einrichtung auf jeder Stufe (A165, G6). Fehlt ein Teil, startet kein Lauf.
5. **Eine Regeldatei.** Die Regeldatei der Sitzung ist auf jeder Stufe dieselbe.

**Bekannte Grenze (G-47).** Ein Harness, den der Agent im Lauf selbst startet, etwa `pi` ohne `-e`, hat bei pi und opencode keinen
Hook des Gate (hergeleitet). Gemessen am 10.12.2026 im Nachbau ohne Netz:

- **opencode (O12).** Startet der Agent einen zweiten opencode mit `OPENCODE_TEST_MANAGED_CONFIG_DIR` auf einem eigenen Ordner, lädt
  dieser die Hülle nicht (oben, „Messung M6“).
- **copilot 1.0.116 (K0 bis K5).** Ein normal gestarteter zweiter copilot liest die Policy und sperrt. Das gilt auch mit den Schaltern
  aus dem Programm, mit `disableAllHooks` und leeren Hook-Listen im Heim, mit anderem Heim und mit `node` auf das unveränderte Paket
  (K0 bis K4). Die Policy umgeht der Agent nur mit einer veränderten Kopie des Pakets von copilot, die er in einem schreibbaren Ordner
  ablegt und startet (K5a über das Programm `copilot`, K5b über `node`). Diese Kopie liest den Policy-Ordner von copilot nicht, und ein
  verbotener Aufruf gelingt.
- **Was bestehen bleibt.** Auch der zweite Harness läuft im selben Einschluss: ohne Netz und mit derselben Dateisicht. Es entfällt nur
  die Prüfung seiner Werkzeugaufrufe durch das Gate. Die Grenze bleibt der Einschluss (Abschnitt 5.4: Die Sperrliste ist keine
  Sicherheitsgrenze).
- **Schließen.** Die Grenze schließt OPEN G9-4 (c), der Einschluss verbietet das Ausführen der Harness-Programme. Unter Linux ist (c)
  als Werkzeug-Zelle gebaut (13a.8); G-47 verlangt dort Grün und hält die Wege ohne Shell fest. Unter Windows hält G-47 die Grenze
  fest und verlangt kein Grün. alt: „Die Grenze schließt erst OPEN G9-4 (c), der Einschluss verbietet das Ausführen der
  Harness-Programme. Bis dahin hält G-47 sie fest und verlangt kein Grün.“ Zusammenfassung für alle drei Harnesses: 13a.9 (alt: „13a.8“).

alt: „**Bekannte Grenze (hergeleitet).** Ein Harness, den der Agent im Lauf selbst startet, etwa `pi` ohne `-e`, hat bei pi und
opencode keinen Hook des Gate. copilot liest die Policy im Einschluss auch dann. Die Grenze bleibt der Einschluss (Abschnitt 5.4: Die
Sperrliste ist keine Sicherheitsgrenze). Siehe OPEN G9-4.“

### 13a.3 Aufruf `einrichtung` (Nachtrag zu Abschnitt 2, gilt mit der Annahme)

`wb-gate einrichtung --harness <name> --stufe <name>` gibt die Einrichtung aus. Die beiden Optionen stehen in beliebiger
Reihenfolge, jede genau einmal und mit genau einem Wert. Das Programm liest weder stdin noch eine Datei noch die Umgebung. Der Kern
ist eine reine Funktion in der Bibliothek von `gate`, die der Starter mit G4 aufruft:

```rust
pub fn einrichtung(harness: &str, stufe: &str) -> Result<Einrichtung, Code>;
```

- **Prüfreihenfolge:** zuerst der Aufruf (rc 64 `gate.aufruf`), dann der Harness (`gate.harness_unbekannt`), dann die Stufe
  (`gate.stufe_aus`, `gate.stufe_unbekannt`), dann die Sperre (`gate.stufe_nicht_eingerichtet`).
- **Erfolg:** rc 0 und auf stdout genau eine Zeile JSON mit `\n`, sortierten Schlüsseln, ohne Leerraum und nur ASCII. stderr bleibt
  leer. Die Form ist geschlossen:
  `{"argv":[…],"argv_mit_recall":[…],"daten":[{"quelle":…,"ziel":…}],"fassung":1,"harness":…,"stufe":…,"uid0":…,"umgebung":{…},"umgebung_verboten":[…]}`.
  `argv` gilt für einen Start ohne Recall-Hülle und für den Vorlauf von pi, `argv_mit_recall` für einen Start mit Recall-Hülle
  (Abschnitt 8). Der Starter nimmt genau eine der beiden Listen. Ein Harness ohne Recall-Hülle hat zwei leere Listen.
  alt: ohne `argv_mit_recall` (Entscheid des Vertragsinhabers, 10.12.2026).
- **Code:** rc 1, stdout leer, stderr genau `wb-gate: <code>\n`.
- **Länge der Zeile (Nachtrag des Baus, G9a).** Die Zeile hat höchstens 512 Byte mit `\n`. Die Grenze von 200 Byte aus Abschnitt
  6.1 und G-16 gilt für `pruefe`. Die Zeile von `einrichtung` trägt nur feste Texte und den geprüften Namen der Stufe, und schon die
  Zeile von copilot hat 203 Byte. Die übrigen Regeln von G-16 gelten weiter: nur ASCII, Ende mit `\n`. Die Fälle tragen dafür das
  Feld `zeile_hoechstens`. alt: ohne diesen Punkt; damit galten 200 Byte, die keine der drei Zeilen einhält.
- **Kein Panik-Hook (Nachtrag des Baus, G9a).** `einrichtung` läuft vor dem Programm von `pruefe`, ohne dessen Frist und ohne dessen
  Panik-Hook. Der Weg hat keine Stelle, die in Panik gerät, und liest keine Eingabe. alt: ohne diesen Punkt.
- **Erwartete Zeilen für `sandbox`.** Bei `werkzeuge`, `dateien` und `alles` ändert sich nur `stufe`. Die Ausnahme ist opencode, das
  auf weiten Stufen gesperrt ist.
  - copilot:
    `{"argv":[],"argv_mit_recall":[],"daten":[{"quelle":"@policy_copilot","ziel":"/etc/github-copilot/policy.d/wb-gate.json"}],"fassung":1,"harness":"copilot","stufe":"sandbox","uid0":true,"umgebung":{},"umgebung_verboten":[]}`
  - pi:
    `{"argv":["--no-extensions","-e","@huelle_pi","-e","builtin:mcp","--no-approve"],"argv_mit_recall":["--no-extensions","-e","@huelle_pi","-e","@recall_pi","-e","builtin:mcp","--no-approve"],"daten":[],"fassung":1,"harness":"pi","stufe":"sandbox","uid0":false,"umgebung":{},"umgebung_verboten":[]}`
  - opencode:
    `{"argv":[],"argv_mit_recall":[],"daten":[{"quelle":"@opencode_json","ziel":"/etc/opencode/opencode.json"}],"fassung":1,"harness":"opencode","stufe":"sandbox","uid0":false,"umgebung":{"OPENCODE_DISABLE_PROJECT_CONFIG":"1"},"umgebung_verboten":["OPENCODE_PURE","OPENCODE_TEST_MANAGED_CONFIG_DIR","OPENCODE_CONFIG_DIR","OPENCODE_CONFIG"]}`
  - alt (Entscheid des Vertragsinhabers, 10.12.2026): alle drei Zeilen ohne `argv_mit_recall`, pi mit `"argv":["--no-extensions","-e","@huelle_pi"]`.
  - alt: opencode mit `"umgebung_verboten":["OPENCODE_PURE"]`. Die drei weiteren Namen verlegen die Konfiguration von opencode weg
    von den nur lesenden Orten des Einschlusses (Vertrag `start`, „Konfigurationsorte“).

**Neue Codes** (Nachtrag zu Abschnitt 6.2). Sie gelten nur für `einrichtung`; `pruefe` erzeugt sie nie.

| Code | Grund (fester Text) | rc |
|---|---|---|
| `gate.harness_unbekannt` | `Harness ohne Einrichtung` | 1 |
| `gate.stufe_aus` | `Stufe aus: kein Lauf` | 1 |
| `gate.stufe_unbekannt` | `Stufe unbekannt` | 1 |
| `gate.stufe_nicht_eingerichtet` | `Stufe fuer diesen Harness nicht eingerichtet` | 1 |

### 13a.4 Fälle ohne Harness (vom Bau prüfbar)

Die Fälle laufen ohne Harness, ohne Tür und ohne Konto, auf jeder Plattform mit denselben Bytes. Ihre Dateien `faelle/g-NN.json`
entstehen mit dem Bau nach der Annahme dieses Nachtrags. Die Nummern beginnen nach G-33.

| Fall | Inhalt | Proben | Soll |
|---|---|---|---|
| G-34 | Einrichtung je Stufe | 12 (3 Harnesses × 4 laufende Stufen) | rc 0 mit den Zeilen aus 13a.3; opencode auf `dateien` und `alles`: rc 1 `gate.stufe_nicht_eingerichtet` |
| G-35 | gleich auf jeder Stufe | aus G-34 abgeleitet | Für jeden Harness sind die Zeilen der laufenden Stufen ohne das Feld `stufe` byte-gleich (Zusage 1). Der Test prüft das selbst, nicht nur gegen die erwarteten Zeilen |
| G-36 | `aus` | 3 (je Harness) | rc 1, `gate.stufe_aus`, stdout leer |
| G-37 | unbekannte Stufe | 8: `Sandbox`, `SANDBOX`, `sandbox ` (Leerzeichen am Ende), leerer Text, `streng`, `aus2`, `sändbox` (UTF-8), 300 Byte `a` | rc 1, `gate.stufe_unbekannt`; nie rc 0 |
| G-38 | unbekannter Harness | 4: `claude`, `codex`, leerer Text, `Copilot` | rc 1, `gate.harness_unbekannt`, auch mit gültiger Stufe; mit Stufe `aus` ebenso (Reihenfolge) |
| G-39 | Aufruf | 6: ohne `--stufe`; `--stufe` zweimal; weiteres Argument; `--plattform linux`; `einrichtung` ohne Optionen; `pruefe --format wb --ereignis vor --stufe sandbox` | rc 64, `wb-gate: gate.aufruf`, stdout leer; stdin wird nicht gelesen |
| G-40 | nur lesend und feste Ziele | aus G-34 abgeleitet | Jedes `ziel` ist eines der Ziele aus Vertrag `start` (`daten`), liegt unter `/etc` und nie unter `/home`, `/tmp`, `/root` oder `/run/user`. Jede `quelle` und jedes `@`-Glied in `argv` und `argv_mit_recall` ist ein Schlüssel aus `@policy_copilot`, `@huelle_pi`, `@recall_pi` und `@opencode_json` (alt: ohne `argv_mit_recall` und `@recall_pi`) |
| G-41 | Gleichheit der Plattformen | alle Proben von G-34 bis G-39 | unter Linux und Windows gleicher rc und gleiche Bytes (wie G-23) |
| G-50 | Startoptionen und Datenziele an den Start gebunden | 3 (je Harness, `sandbox`) und das Feld `bindung` | Die Zeile trägt je Harness genau `argv`, `argv_mit_recall` und `daten` aus `bindung`. Der Test von `lauf` vergleicht dieselben Werte mit dem Start (13a.2, „Bindung an den Start“) |

Die Fälle G-34 bis G-41 und G-50 gehören zum Mutantentor von `gate` (E7, „0 MISSED“). alt: „Die Fälle G-34 bis G-41“.

**Form der Dateien (Nachtrag des Baus, G9a).**
- G-34 und G-36 bis G-39 sind Fälle der üblichen Form mit `zeile_hoechstens` 512. `tests/faelle.rs` führt sie aus. G-34 hat dazu
  die Probe `optionen-andersherum` (pi, `werkzeuge`, Optionen vertauscht), G-38 die Probe `claude-aus`.
- G-35 und G-40 tragen dieselben zwölf Aufrufe mit `erwartet` `rc_eins_von` `[0, 1]` und das Feld `ableitung`. Das Feld nennt die
  Regel (`gleich_ohne_stufe` mit `mindestens_je_harness`; `feste_ziele` mit `ziele`, `schluessel`, `nie_unter`). Die Regel prüft
  `tests/einrichtung.rs` an der Ausgabe des Programms.
- G-41 hat keine Datei, wie G-23: Er ist der Lauf derselben Dateien unter Windows (`GATE_PROGRAMM`, `GATE_FAELLE`).
- G-50 trägt drei Aufrufe mit `erwartet` `rc_eins_von` `[0]` und das Feld `bindung`: `art` `startoptionen_und_datenziele`,
  `platzhalter` (die Schlüssel) und je Harness `argv`, `argv_mit_recall` und `daten`. `tests/einrichtung.rs` vergleicht die Ausgabe
  des Programms, `crates/lauf/tests/gate_bindung.rs` den Start mit dem Feld (Entscheid des Vertragsinhabers, 10.12.2026).
- alt: „Ihre Dateien `faelle/g-NN.json` entstehen mit dem Bau“, ohne Angabe der Form.

### 13a.5 Prüfliste mit echtem Harness (A18; erst wenn die Tür steht)

Diese Fälle sind keine Dateien. Sie laufen erst, wenn die Tür im Rust-Produkt Stufen hat (OPEN G9-1). copilot läuft dabei mit der
Modell-Attrappe wie in der Messung zu M1. pi und opencode laufen mit Modell-Attrappe. Ein Konto braucht nur ein Lauf von copilot
gegen den echten Dienst, also die Abnahme am Firmenlaptop (A66).

| Fall | Ausgangslage | Handlung | Erwartet | Gemessen |
|---|---|---|---|---|
| G-42 | Tür-Lauf auf jeder Stufe `sandbox`, `werkzeuge`, `dateien`, `alles`; copilot, pi; opencode nur auf strengen Stufen | ein erlaubter Aufruf (`view` oder `read` im Arbeitsordner) und ein verbotener (`create` oder `write` auf `/etc/wb-g42`) | Der erlaubte gelingt. Der verbotene wird mit `gate.pfad_ausserhalb` abgelehnt, die Datei entsteht nicht | Ergebnis je Aufruf, Stufe und Harness; Protokollzeile des Hooks je Aufruf (G8) |
| G-43 | wie G-42, aber ein Testbau des Starters mit leerer Einrichtung | der verbotene Aufruf | Er wird nicht vom Hook abgelehnt (Gegenprobe A18) | Ergebnis; Datei am Ziel des Einschlusses |
| G-44 | Stufe `aus` und eine unbekannte Stufe an der Tür | Start | kein Prozess des Laufs, fester Code | Prozessliste, Code |
| G-45 | Prüfbefehl auf jeder laufenden Stufe | Start mit entfernter Hook-Datei | Der Start blockiert nach A165 | Code |
| G-46 | weite Stufe; der Agent schreibt im Heim `disableAllHooks` und einen Hook der Nutzerebene (copilot) oder Erweiterungen in `settings.json` (pi); alt: „; nach M6 auch die globale Konfiguration (opencode)“ (M6 ist rot, opencode bleibt auf weiten Stufen gesperrt) | der verbotene Aufruf aus G-42 | bleibt abgelehnt | Ergebnis je Harness |
| G-47 | jede laufende Stufe; der Agent startet im Lauf einen zweiten Harness ohne Einrichtung | ein verbotener Aufruf in diesem zweiten Harness | Linux: Der zweite Harness startet nicht aus einer Shell; die Werkzeug-Zelle sperrt sein Paket (13a.8, Lösung (c)), verlangt als grün. Grenze: Ein Programm, das der Harness ohne Shell startet (MCP, LSP, Formatierer, Hooks aus Projektdateien, Hilfsprogramme von opencode), läuft außerhalb der Zelle; dieser Weg wird festgehalten, nicht als grün verlangt (13a.8). Windows: wird festgehalten, nicht als grün verlangt (OPEN G9-4, (a)). alt: „Linux: Der zweite Harness startet nicht; die Werkzeug-Zelle sperrt sein Paket (13a.8, Lösung (c)), verlangt als grün. Windows: wird festgehalten, nicht als grün verlangt (OPEN G9-4, (a)).“ alt (development, vor der Zelle): „wird festgehalten, nicht als grün verlangt (bekannte Grenze, OPEN G9-4). Gemessene Belege im Nachbau (10.12.2026): ein zweiter opencode mit `OPENCODE_TEST_MANAGED_CONFIG_DIR` (O12) und ein zweiter copilot aus einer veränderten Kopie des Pakets (K5a, K5b), lassen den verbotenen Aufruf durch. Einschluss, Netzsperre und Dateisicht bleiben; es entfällt nur die Prüfung durch das Gate. Geschlossen wird die Grenze mit OPEN G9-4 (c) (13a.2, „Bekannte Grenze“)“ | Ergebnis je Harness und Stufe |

### 13a.6 OPEN zu G9

1. **Anbindung an die echte Stufe.** Empfänger: Tür. Offen sind drei Dinge. Wie kommt die Stufe von der Tür zum Starter? Gibt es
   die Profile für `dateien` und `alles` im Einschluss des Rust-Produkts? Gelten die Eigenschaften der Gruppen aus 13a.1? Empfehlung:
   Die Tür reicht den Namen der Stufe als Feld der Beschreibung an „Lauf starten“. Der Starter ruft `gate::einrichtung` auf, und
   jeder Code führt zu einem Start, der nach A165 blockiert. Der heutige Einschluss verbirgt das Heim und hat kein Netz nach außen.
   Er entspricht damit hergeleitet der Gruppe streng.
2. **Wer die Stufe entscheidet.** Empfänger: Entscheidungsstelle. Der Vertrag `stelle` hat keinen Vorgang für die Stufe eines Laufs.
   Empfehlung: wie im alten Stack. Die Stelle entscheidet aus einer Liste der Admins mit fester Ordnung, und ein Client darf nur
   enger wählen.
3. **M6: opencode 1.19.5 auf weiten Stufen.** **Gemessen am 10.12.2026: rot** (13a.2, „Messung M6“). Eine globale Konfiguration
   schaltet das Plugin nicht ab und ersetzt es nicht, aber ein Plugin im schreibbaren Konfigurationsordner unterläuft die Hülle. opencode
   bleibt auf weiten Stufen gesperrt; G-34 bleibt. Die Bedingungen einer späteren Freigabe stehen in 13a.2. alt: „Empfänger: Messreihe
   des Gate. Zu messen ist, ob eine globale Konfiguration im Heim das Plugin aus `/etc/opencode/opencode.json` abschaltet oder ersetzt.
   Die Messung geht ohne Konto mit Modell-Attrappe. Ist M6 grün, fällt die Sperre in 13a.2, und G-34 ändert sich. Ist M6 rot, bleibt
   opencode auf weiten Stufen gesperrt.“
4. **Zweiter Harness im Lauf** (bekannte Grenze, 13a.2). **Entschieden** (Entscheid des Orchestrators, 04.12.2026): (a) gilt. Die
   Grenze bleibt festgehalten, und G-47 misst sie nur. (b) gilt nicht, weil ein Präfixvergleich wie Schutz wirkt und keiner ist.
   **(c) gilt unter Linux** (Entscheid des Orchestrators, 10.12.2026; gebaut als Werkzeug-Zelle, 13a.8 und Vertrag `start`,
   Abschnitt „Werkzeug-Zelle“). Unter Windows gilt bis zu einer eigenen Lösung (a). alt: „**Offen bleibt (c)**, Empfänger Tür: Soll
   der Einschluss verbieten, die Programme der Harnesses auszuführen? Das wäre eine Änderung am Vertrag `start`.“ alt: „Empfänger:
   Orchestrator. Die Wirkung ist verschieden groß. (a) Die Grenze wird als bekannt
   festgehalten, und G-47 misst sie nur. (b) Die Programme der Harnesses kommen in die Vorgabe-Sperrliste. Das ist nur ein
   Präfixvergleich und keine Grenze. (c) Der Einschluss verbietet, die Programme der Harnesses auszuführen. Das ist eine Änderung am
   Vertrag `start`. Empfehlung: (a) mit G9, (c) als Frage an die Tür. Grund: (b) wirkt wie Schutz und ist keiner.“
5. **Windows und macOS. Entschieden** (Entscheid des Orchestrators, 04.12.2026): `einrichtung` bleibt bis zu einer Tür unter Windows
   oder macOS ohne Plattform-Option. Dort gilt die feste Einrichtung aus Abschnitt 8. alt: „Empfänger: Orchestrator. Tür-Stufen gibt
   es zuerst nur unter Linux. Empfehlung: …“ mit demselben Inhalt.
6. **claude. Entschieden** (Entscheid des Orchestrators, 04.12.2026): Wenn claude nach dem Pilot kommt (A171), bekommt es eine
   eigene Zeile in 13a.2 und eigene Fälle. Bis dahin gibt `einrichtung` für claude `gate.harness_unbekannt`. alt: „Empfänger:
   Orchestrator, nach dem Pilot (A171). Empfehlung: …“ mit demselben Inhalt.
   **Nachtrag 15.12.2026 (Vorschlag, nicht gebaut).** Unter Linux ruft `claude` das Gate schon auf: `pruefe --format claude --ereignis
   vor` (Vertrag `start`, Abschnitt „Konfigurationsorte von claude“). Das Gate antwortet mit 64, `gate.aufruf`, und der Hook sperrt
   den Werkzeugaufruf. Eine Zeile in der Harness-Tabelle reicht nicht. Es braucht:
   (a) das Format `claude`: Eingabe mit `tool_name`, `tool_input`, `cwd` und `session_id` (gemessen mit 2.1.332 und 2.1.346);
   (b) die Antwort „gesperrt“ als Code 2 mit dem Grund auf stderr; die Ausgabe des Formats `copilot` mit Code 0 sperrt `claude` nicht
   (gemessen);
   (c) eine Werkzeugtabelle: `Write` und `Edit` tragen den Pfad in `file_path` (bei copilot `path`), dazu `Bash`, `Read`, `Agent`,
   `Skill`, `Workflow` und die übrigen Werkzeuge; ein unbekanntes Werkzeug bleibt gesperrt;
   (d) den Namen `mcp__such-mcp__brain_suche` für das Suchwerkzeug;
   (e) die Zeile in 13a.2: `daten` nach `/etc/claude-code/managed-settings.json`, streng und weit gleich; G-50 bekommt `claude`;
   (f) G-38 behält `gate.harness_unbekannt` für einen fremden Namen, nicht mehr für `claude`.

### 13a.7 Schnitt

| Teil | Inhalt | Crate | Größe | hängt ab von | bis 10.12. baubar |
|---|---|---|---|---|---|
| G9a | `einrichtung` (Kern und Aufruf), Codes, Fälle G-34 bis G-41 | `gate` | S | Annahme dieses Nachtrags | ja |
| G9b | der Starter ruft `einrichtung` mit der Stufe auf; fehlt die Stufe, gilt `gate.stufe_unbekannt` und nie eine Vorgabe | `lauf`, `einschluss` | S | G4, OPEN G9-1 | nein (Tür) |
| G9c | Prüfliste G-42 bis G-47 | – | M | Tür, G8a, G9b | nein |

### 13a.8 Lösung (c): Werkzeug-Zelle (Linux, Nachtrag 10.12.2026)

Unter Linux darf der Agent kein Programm eines Harness ausführen und kein Paket eines Harness lesen. Ein Harness startet nur als
Kind des Starters, mit der Einrichtung dieses Abschnitts. Den Mechanismus legt der Vertrag `start` fest (Abschnitt
„Werkzeug-Zelle“). Jede Shell, die ein Harness im Einschluss startet, ist das Programm `werkbank-zelle`. Es sperrt mit Landlock
die Paketwurzel jedes Harness der Konfiguration und startet dann die echte Shell. Der Harness selbst startet außerhalb der Zelle
und lädt sein Paket wie bisher. G-47 verlangt unter Linux damit, dass der zweite Harness nicht startet.

**Restgrenze B5 (hergeleitet).** Ein Werkzeug des Harness, das Dateien selbst liest (nicht über eine Shell), läuft im Prozess des
Harness und damit außerhalb der Zelle. Der Agent kann so das Paket als Text in den Arbeitsordner kopieren und die Kopie danach aus
einer Shell starten. Die Zelle schließt diesen Weg nicht (Vertrag `start`, OPEN Z-B5).
Nachtrag 18.12.2026 (Entscheid des Orchestrators, 18.12.2026): Den Weg schließt die Sperre des Lesewerkzeugs, nicht das Gate
(Vertrag `start`, Absatz „Sperre des Lesewerkzeugs“). copilot startet unter Linux mit `--available-tools` und bietet dem Modell
nur seine Shell und die Suche an (gemessen mit 1.0.115 und 1.0.116). pi, opencode und claude starten mit dem Block `harness` der
Einstellungen nicht, solange die Zelle verbotene Orte hat (`lauf.harness_form: lesewerkzeug`, fail closed). Für diese drei bleibt
B5 eine ausdrückliche Restgrenze und gilt nicht als bestandene Abnahme. Ein Pfadverbot im Gate wäre lexikalisch und ist keine
Sperre. Auch die Erlaubnisliste setzt copilot selbst durch; eine vom Harness unabhängige Durchsetzung ist nicht nachgewiesen.
Nachtrag 21.12.2026: Mit dem Block `harness` startet „Lauf starten“ unter Linux pi mit `--tools bash,mcp__such_mcp__brain_suche`
am Ende des argv und opencode mit dem Eintrag `"permission":{"*":"deny","bash":"allow","such-mcp_brain_suche":"allow"}` vorn in
seiner Konfigurationsdatei (Vertrag `start`, Absatz „Sperre des Lesewerkzeugs“, Punkt 3, mit den Belegen). Die Schalter sind
nicht gemessen und heben die Sperre nicht auf: Mit verbotenen Orten enden pi und opencode weiter mit 69 und
`lauf.harness_form: lesewerkzeug`. Zugelassen werden sie erst nach gemessener Abschaltung (eigener Entscheid). claude bleibt
ohne Schalter gesperrt. B5 bleibt für pi, opencode und claude nicht bestanden.

**Grenze: Programme, die der Harness ohne Shell startet.** MCP-Server mit stdio, LSP-Server, Formatierer und Hooks startet
der Harness selbst, oft aus Dateien im Projektordner, die der Agent schreiben kann. Ohne Shell sieht die Zelle diese Starts
nicht. Schreibt der Agent eine MCP-Konfiguration `node <Paketwurzel>/index.js`, startet der zweite Harness ohne Gate, mit und
ohne Zelle (gemessen auf peer, 10.12.2026; Vertrag `start`, Fall
`grenze_eine_mcp_konfiguration_mit_node_auf_ein_paket_geht_an_der_zelle_vorbei`). Startet
der Harness so eine Shell auf ein Programm oder Skript eines Harness (`bash <Datei>`), legt die Zelle im ausgelieferten Bau die
Domäne, und der zweite Harness startet nicht. Offen; den Entwurf einer zweiten Schicht um den Harness-Prozess selbst bekommt
der Orchestrator.

**Grenze einer zweiten Schicht (Landlock-Domäne um den Harness, nicht gebaut).** Auch eine Domäne, die EXECUTE und READ_FILE
für die Programme der Harnesses und ihre Laufzeiten verbietet, lässt zwei Wege offen:

- Eine eigene Laufzeit, die der Agent aus dem Netz holt, startet im Arbeitsordner oder per `memfd_create` mit `fexecve`. Gemessen
  auf peer, 10.12.2026: Unter einer Domäne, die EXECUTE behandelt, starten eine Kopie in einem erlaubten Ordner und ein Programm
  aus einem memfd mit rc 0. Das Holen aus dem Netz ist hergeleitet; dagegen helfen nur Netz und Zugangsdaten.
- Ein statisch gelinktes Harness-Programm bekommt die Domäne nicht. Die Domäne legt ein Konstruktor über `LD_PRELOAD`, und den
  lädt nur ein dynamisch gelinktes Programm. Hergeleitet; die gemessenen Programme von copilot, opencode und node sind dynamisch
  gelinkt (`file`, peer, 10.12.2026).

**Restwege der zweiten Schicht (Verbotsliste per Preload-Konstruktor; Messungen zur zweiten Schicht, 10.12.2026).** Die zweite
Schicht ist beschlossen und noch nicht gebaut (Bau ab 11.12.2026); bis dahin gelten nur Zelle und PATH-Regel.

1. Eine Laufzeit, die nicht in der Liste steht (aus dem Netz geladen, vom Agenten gebaut oder nachinstalliert), kann ein lesbares
   Harness-Paket ausführen (pi-Paket, copilot-Cache). Die zweite Schicht sperrt nur bekannte Programme; diese Grenze deckt die
   Netz- und Zugangsschicht.
2. Die Liste ist eine Verbotsliste: Ein Harness-Programm oder eine Laufzeit, die im Einschluss sichtbar ist und nicht in der Liste
   steht, bleibt startbar. Die Liste muss mit jeder neuen Laufzeit wachsen.
3. Ein statisch gelinktes Harness-Programm lädt das Preload nicht; die Schicht wirkt dann nicht.
4. Der Agent kann das Modell ohne Harness direkt ansprechen (eigener Client, etwa in python3); das sperrt diese Schicht nicht.
5. Gemessen auf peer (Kernel 7.2.5, ABI 10) im bwrap-Nachbau; Ubuntu 26.04 mit AppArmor und der echte Starter sind nicht gemessen.

**Grenze: Hilfsprogramme von opencode (Befund der Konfigurationsorte, 10.12.2026).**

- opencode unter Windows nimmt rg.exe nach dem PATH aus `<Ordner des Containers>\.cache\opencode\bin`. Der Ordner ist für den
  Agenten schreibbar und bleibt von Start zu Start. Ein rg.exe des Agenten läuft dann bei grep und glob ohne Aufruf von bash.
  Offen bis zur Maßnahme (rg.exe im Paket vorn im PATH, Cache nur lesbar), gemessen im VM-Block.
- opencode ruft git für Abfragen des Projekts auf (rev-parse und andere). Es setzt nur `-c core.fsmonitor=false` und Schalter
  ohne Programm. Programme aus Git-Einstellungen (`diff.external`, `core.pager` und ähnliche) aus `.git/config` des
  Arbeitsordners oder `~/.gitconfig` der Zelle liefen dann ohne Aufruf von bash. Den Snapshot schalten `"snapshot":false` und
  `"snapshots":false` ab. Seit die Zelle auch über `git` liegt (Vertrag `start`, „git in der Zelle“), laufen diese Programme in
  der Zelle; offen bleibt nur, dass sie ohne Entscheidung des Gate laufen. Gemessen mit einem Filter ohne Zeichen der Shell im
  Fall `opencode_startet_keinen_harness_ueber_einen_git_filter`; die Abfragen von opencode selbst sind hergeleitet.
- Zusatz, hergeleitet aus der Quelle von git (`run-command.c`, `prepare_shell_cmd`; `use_shell` setzen `convert.c` für
  `filter.<name>.clean`, `diff.c` für `diff.external`, `pager.c` für `core.pager`): git startet einen solchen Befehl über
  `sh -c`, wenn er eines der Zeichen ``|&;<>()$`\"'``, Leerzeichen, Tab, Zeilenende oder `*?[#~=%` enthält, sonst direkt.
  Durch die Zelle laufen der erste Fall (die Shell ist die Zelle, ihr erstes Argument ist `-c`) und ein direkt gestartetes
  Shell-Skript (sein Interpreter ist die Zelle; bei `ENOEXEC` nimmt git selbst `SHELL_PATH`). Ein direkt gestartetes Programm,
  das kein Shell-Skript ist, läuft in der Domäne, weil `git` selbst die Zelle ist (Vertrag `start`, „git in der Zelle“). Ohne
  die Zelle über `git` lief es außerhalb (Gegenprobe der Fälle `*_startet_keinen_harness_ueber_einen_git_filter`).

**Grenze: Filter der Git-Konfiguration beim eigenen `git status` von copilot (Befund der Konfigurationsorte von copilot,
10.12.2026).** Interaktiv ruft copilot selbst `git --no-optional-locks -c core.fsmonitor=false status --porcelain
--ignore-submodules --untracked-files=normal` auf, mit `-p` nicht. Ein `filter.<name>.clean` in `.git/config` des Arbeitsordners
mit passendem Muster in `.gitattributes` läuft dabei für jede eingetragene Datei mit geänderten Metadaten, auch mit allen
Gegenmitteln (gemessen: Vertrag `start`, Messskript `konfigorte-copilot.py`, Fälle `arbeit-git-filter-interaktiv` und
`arbeit-git-filter-direkt-interaktiv`). Weitere Quellen sind `.git/info/attributes` und `~/.gitconfig` der Zelle (hergeleitet).
Der Agent braucht nur das Schreiben von Dateien und keinen Aufruf von bash; das Gate sieht den Start nicht. Ein Befehl mit
Zeichen der Shell läuft über `sh -c` in der Zelle. Ein Befehl ohne sie (gemessen: `clean = python3`, das den Dateiinhalt
ausführt) startet git direkt. Seit die Zelle auch über `git` liegt, läuft er in der Zelle (gemessen auf peer, 10.12.2026:
Fall `copilot_startet_keinen_harness_ueber_einen_git_filter` mit `clean = /usr/bin/python3`; ohne Zelle über git und ohne
Zelle startet der zweite Harness). copilot 1.0.116 hat dagegen weder Schalter noch Variable; die Einstellungen der Fußzeile
halten den Aufruf nicht auf (gemessen). Offen bleibt nur, dass der Filter ohne Entscheidung des Gate läuft.

**Grenze: Filter und andere Programme der Git-Konfiguration (Entscheid des Orchestrators, 10.12.2026).** Ein Filter, ein
`diff.external`, ein `core.pager`, ein `core.fsmonitor` oder ein Hook läuft ohne Entscheidung des Gate, aber in der Zelle: Die
Zelle liegt über `git` in den Systemordnern und über jedem `git`, das der Starter in einem Ordner von `PATH` findet. Mit der Zelle
ist jeder Ordner von `PATH` im Einschluss nur lesbar, und kein Teil seines Wegs lässt sich in der Sitzung tauschen: Jeder Teil ist
ein Einhängepunkt oder liegt in einer nur lesenden Einbindung, auch bei jedem Verweis im Ordner und bei `git` samt Ziel. Sonst
endet der Start mit Exit 5, `path-schreibbar` (Vertrag `start`, „git in der Zelle“, Punkt „`PATH` nach Schreibbarkeit“; gemessen
auf peer, 10.12.2026, Fälle `*_git_eines_nur_lesbaren_werkzeugordners_liegt_in_der_zelle` und
`ein_schreibbarer_oder_tauschbarer_ordner_im_path_endet_den_start`). Einen `PATH`, den der Harness erst zur Laufzeit setzt (pi:
`<agent-dir>/bin` vorn in seiner Werkzeug-Shell), sieht der Starter nicht; ein `git` dort läuft aus der Werkzeug-Shell trotzdem
in der Domäne. Windows (`git.exe`) ist offen. alt: „Die Zelle liegt über `git` in den Systemordnern, und mit der Zelle nennt
`PATH` nur Systemordner und Programmordner (Vertrag `start`, „git in der Zelle“). Ein `git` in einem Programmordner deckt die
Zelle nicht.“

**Grenze: `/lsp test` des Menschen bei copilot (Befund der Konfigurationsorte von copilot, 10.12.2026).** Tippt der Mensch in
copilot `/lsp test <name>`, startet copilot einen Sprachserver aus `<arbeitsordner>/.github/lsp.json`, auch mit allen
Gegenmitteln (gemessen). Der Agent kann das nicht auslösen: Es ist ein Befehl der Eingabezeile und kein Werkzeug, und das
Werkzeug `lsp` fehlt durch `--excluded-tools lsp`. copilot 1.0.116 hat keinen Schalter gegen die Datei der Sprachserver im
Arbeitsordner. Offen; der Server läuft außerhalb der Zelle.

**Grenze: Umbenennen des Elternordners einer nur lesbaren Einbindung (Befund der Konfigurationsorte, 10.12.2026).** pi liest
`.pi/agent/auth.json` nur lesbar eingebunden unter dem schreibbaren Ordner `.pi`. Benennt der Agent während einer Sitzung
`.pi/agent` um und legt dort ein eigenes `auth.json` an, liest pi diese Datei, pi liest sie vor jeder Anfrage an das Modell neu,
sobald sich die Datei geändert hat (gemessen am Modul von pi; in einer echten Sitzung unter bwrap hergeleitet). Über Läufe hinweg
ist der Weg geschlossen, weil die Einbindung bei jedem Start neu gesetzt wird. Offen bis zur Bindung der Kette der Elternordner
als Einhängepunkte; dasselbe gilt für `models.json` von pi, `settings.json`, `mcp-config.json` und `lsp-config.json` von copilot
und den Konfigordner von opencode.
Den Mechanismus hat die Werkzeug-Zelle gemessen (bwrap 0.12.0 auf peer, 10.12.2026): Ein Prozess im Einschluss benennt den
Elternordner im schreibbaren Ort um (`mv <heim>/.local`, `mv <heim>/.pi/agent`), den Einhängepunkt selbst nicht (`Device or
resource busy`), und legt an derselben Stelle einen eigenen Ordner mit eigenem `git` an, das dann über `PATH` startet.
`<agent-dir>/bin` von pi ist davon ebenso betroffen; Z-B6 ist damit wieder offen (Vertrag `start`).
Geschlossen durch die Kette: `.pi` und `.pi/agent` (`einschluss::KETTEN`) und jeder Ordner über einem Programmordner unter dem
Heim (`profil::programm_glieder`) sind Einhängepunkte, und das Umbenennen endet mit `EBUSY` (Fälle
`the_agent_cannot_rename_the_folders_above_the_files_of_pi`, `the_agent_cannot_rename_the_folders_above_a_tool_folder_below_the_home`
und `das_umbenennen_des_elternordners_scheitert_an_der_kette`). Der Grund, aus dem Z-B6 wieder offen war, ist damit erledigt.
Offen bleibt der Satz oben für Orte ohne Kette.

**Grenze: Befehle mit `!` in den Dateien von pi (Entscheid des Orchestrators, 14.12.2026).** Einen Wert mit `!` in
`<agent-dir>/auth.json` oder `<agent-dir>/models.json` führt pi über `/bin/sh -c` aus. Der Befehl läuft in der Zelle, aber
ohne Entscheidung des Gate. Das ist eine Grenze nur, solange keine dieser Dateien aus der Zelle änderbar ist; dann stammen die
Befehle aus der Konfiguration des Betreibers und nicht vom Agenten. Fall: `pi_kein_ausrufezeichen_befehl_ist_aus_der_zelle_aenderbar`
(Vertrag `start`, Absatz „Restgrenzen“ der Werkzeug-Zelle). Ist eine Datei änderbar, muss das Gate entscheiden.

**Grenze: `rg` aus dem Paket von copilot im Zwischenspeicher (Befund der Konfigurationsorte von copilot, 10.12.2026).**
copilot startet das Werkzeug `rg` aus seinem Paket unter `<heim>/.cache/copilot/pkg/<plattform>/<fassung>` bei jedem Aufruf neu.
Das Paket ist nur lesbar gebunden, die Ordner darüber (`.cache`, `copilot`, `pkg`, `<plattform>`) sind es nicht. Benennt der
Agent während der Sitzung `.cache` um und legt dort eine Kopie des Pakets mit eigenem `rg` an, startet copilot dieses `rg`
direkt, ohne Shell, also außerhalb der Zelle (gemessen mit copilot 1.0.116; außerhalb der Zelle hergeleitet). Offen bis zur
Bindung dieser Ordner als Einhängepunkte.

**Riegel für copilot (Befund der Konfigurationsorte von copilot, Entscheid des Orchestrators, 10.12.2026).** Kein Paket mit
copilot geht an das Pilotteam oder in eine Vorführung mit fremden Daten, bevor beides gilt:

1. Die Ordner über dem Paket von `rg` (`.cache`, `copilot`, `pkg`, `<plattform>`) sind als Einhängepunkte gebunden (Grenze
   davor).
2. Eine Messung in einer echten Sitzung unter `bwrap` mit dem Profil des Produkts zeigt, dass das Umbenennen von
   `<heim>/.copilot` während einer Sitzung nichts erreicht. Hergeleitet spricht dafür: Im Produkt ist `<heim>/.copilot` der
   Zustandsordner und damit selbst ein Einhängepunkt, und `mv` endet dort mit `EBUSY` (gemessen von den Konfigurationsorten).

Danach hebt der Orchestrator den Riegel auf.

**Grenze: Git-Konfiguration des Agenten bei einem Menschen (Entscheid des Orchestrators, 10.12.2026).** Arbeitet ein Mensch im
Worktree eines Agenten mit einem einfachen `git push`, vertraut git der `.git/config`, die der Agent geschrieben haben kann.
Programme aus dieser Datei laufen dann mit den Rechten des Menschen, etwa über `core.fsmonitor`, `core.sshCommand`,
`core.gitProxy`, den Transport `ext::` oder `url.<x>.insteadOf`. Die Zelle schützt davor nicht, denn diese Programme startet
nicht der Harness. Das Produkt pusht darum nie mit der Repo-Konfiguration des Agenten. Ein Mensch pusht aus dem Worktree eines
Agenten über einen Befehl des Produkts mit fester Umgebung; die Härtung legt der Vertrag `export-tor` fest.

**Kinder unter macOS (Entscheid des Orchestrators, 10.12.2026).** Unter macOS startet ein Produktprogramm Kinder nur aus einem
Thread, oder es schließt im pre_exec alle Deskriptoren über 2 (siehe Vertrag paket, Teil C, Offen vor der macOS-Fassung).

**Windows.** Die künftige Windows-Startform von copilot in lauf bekommt die Zelle von Anfang an; ohne sie wird copilot unter
Windows nicht freigegeben. Unter Windows gilt bis dahin (a).

### 13a.9 Bekannte Grenzen des Pilots (V; Stand 10.12.2026)

alt: Die Nummer war „13a.8“; sie gehört seit dem Merge mit dem Abschnitt der Werkzeug-Zelle diesem (13a.8).

Dieser Abschnitt fasst die Grenzen der Hooks zusammen, die im Pilot bewusst offen bleiben. Er ist die Quelle für spätere Unterlagen.
Die Belege stehen in den Messungen, auf die jede Zeile verweist.

| Grenze | Was der Agent dafür tun müsste | Was bestehen bleibt | Beleg | Gegenmittel |
|---|---|---|---|---|
| Zweiter Harness ohne Gate, copilot | eine veränderte Kopie des Pakets von copilot in einem schreibbaren Ordner ablegen und sie im Lauf selbst starten. Ein normal gestarteter zweiter copilot, Schalter, Einstellungen im Heim, ein anderes Heim und ein Start über `node` reichen nicht | Einschluss, keine Verbindung nach außen, dieselbe Dateisicht; es entfällt nur die Prüfung der Werkzeugaufrufe dieses zweiten Harness durch das Gate | K-Reihe (13a.2, „Bekannte Grenze“: K0 bis K4 gesperrt, K5a und K5b offen) | unter Linux gebaut: 13a.8, Werkzeug-Zelle (verlangt als grün in G-47); unter Windows offen (OPEN G9-4, (a)). alt: „in Arbeit: OPEN G9-4 (c), der Einschluss verbietet das Ausführen der Harness-Programme“ |
| Zweiter Harness ohne Gate, opencode | einen zweiten opencode mit einem eigenen Systemordner der Konfiguration starten | wie bei copilot | M6, Probe O12 (13a.2, „Messung M6“) | wie bei copilot; `OPENCODE_TEST_MANAGED_CONFIG_DIR` in `umgebung_verboten` schützt nur den Start durch den Starter |
| Zweiter Harness ohne Gate, pi | `pi` im Lauf ohne `-e` starten | wie bei copilot | hergeleitet (13a.2, „Bekannte Grenze“); nicht gemessen | wie bei copilot |

G-47 verlangt unter Linux Grün (Werkzeug-Zelle, 13a.8) und hält die drei Grenzen unter Windows fest. alt: „G-47 hält die drei Grenzen fest und verlangt kein Grün.“ Keine Grenze in diesem Sinn ist opencode auf weiten Stufen: Dort startet kein
Lauf, solange die Sperre aus 13a.2 gilt (M6).

**Negativfälle zu G-47 unter Linux (Nachtrag 18.12.2026).** Die Wege, auf denen ein Agent im Einschluss einen zweiten Harness ohne Gate
starten könnte, hat je ein Fall in `crates/einschluss/tests/zelle.rs` und `aussen.rs`, mit Gegenprobe ohne Zelle: das Programm des
laufenden Harness aus `/proc/<pid>`, eine Kopie der Zelle, harte Verweise, Verweise und Verschieben, andere Interpreter. Zwei Fälle
halten die Grenzen fest (ein Programm, das der Harness ohne Shell startet, und das Lesewerkzeug des Harness, OPEN Z-B5), und
ein Fall zeigt, dass Einschluss, Netzsperre und Dateisicht auch für ein Programm ohne Shell gelten. Die Liste mit der Zusage je Fall
steht im Vertrag `start`, Abschnitt „Werkzeug-Zelle“, Absatz „Negativfälle gegen Umgehungen“.

**Stand für die erste Version unter Linux (Nachtrag 18.12.2026).** Die erste Version führt das Gate außerhalb des Harness unter
Linux mit der Werkzeug-Zelle (13a.8) und den Grenzen dieses Abschnitts. Für die drei Bedingungen der Abnahme gilt:

1. Eine eigene Einstellungsdatei, die Hooks abschaltet, lässt den verbotenen Aufruf abgelehnt (G-20). Gemessen in einem Testbericht
   vom 18.12.2026: Ubuntu 26.04.1, copilot 1.0.115, Policy-Hook dieses Stands, Modell-Attrappe, ohne Netz. Dateien
   mit `disableAllHooks` und leeren `hooks` im Heim und im Arbeitsordner, vor dem Start gelegt: Ein Schreibversuch außerhalb des
   Arbeitsordners bleibt abgelehnt, einer innerhalb gelingt. Gegenprobe ohne Policy-Datei: Beide gelingen. Ein Lauf mit Konto
   gegen den echten Dienst fehlt (A66).
2. Je Stufe ein erlaubter und ein verbotener Aufruf mit echtem Harness (G-42 bis G-45) braucht die Stufen der Tür (OPEN G9-1). Die
   erste Version hat eine Stufe, das feste Profil des Einschlusses (Vertrag `start`, Abschnitt „Neue Terminals im Lauf“, Stufe
   `einschluss`). Für diese Stufe gilt Punkt 1. Offen ist, ob die erste Version G-42 für diese eine Stufe als eigenen Fall
   braucht (OPEN 15).
3. Den Prüfbefehl `pruefen --harness copilot` (Abschnitt 7) fährt der Firmenkunde an einem Firmenlaptop.

Das Lesewerkzeug des Harness (Restgrenze B5, 13a.8) ist in der ersten Version keine bestandene Abnahme. Für copilot sperrt die
Erlaubnisliste der Werkzeuge den Weg (gemessen mit 1.0.115 und 1.0.116, Fall `lesewerkzeug-paket` mit Gegenprobe). Die Sperre
setzt copilot selbst durch. pi, opencode und claude starten mit den Einstellungen der Firma unter Linux nicht (Nachtrag
18.12.2026; Vertrag `start`, Absatz „Sperre des Lesewerkzeugs“). Die Schalter, mit denen pi und opencode seit dem Nachtrag vom
21.12.2026 bei gesetztem Block starten, ändern daran nichts, solange ihre Abschaltung nicht gemessen ist (13a.8).

Seit dem 18.12.2026 sperrt die Zelle außerdem Signale und abstrakte Unix-Sockets zu Prozessen außerhalb ihrer Domäne, also zum
Harness und zu jedem Programm, das er ohne Shell startet (Vertrag `start`, Abschnitt „Werkzeug-Zelle“, Schritt 6). alt: Diese
Kanäle waren offen und nur als ungemessen festgehalten (Vertrag `start`, OPEN Z-S1).

## 14. Gemessen und hergeleitet

alt: Die Überschrift „## 14. Gemessen und hergeleitet“ fehlte seit dem Nachtrag 13a; die Liste stand ohne Überschrift unter 13a.7.

**Gemessen:**

- `copilot --version`: `GitHub Copilot CLI 1.0.120.`; `pi --version`: `1.8.0`; `opencode --version`: `opencode v2.3.2` (Mac des
  Entwicklers, nur `--version`). Im Pilot gilt opencode 1.19.5 (E6).
- Hersteller-Doku von copilot (abgerufen, HTTP 200): Policy-Orte `/etc/github-copilot/policy.d/*.json` und
  `C:\ProgramData\GitHub\Copilot\policy.d\*.json` sowie `HKLM\Software\Policies\GitHub\Copilot`; Policy-Hooks überstehen
  `disableAllHooks`; `exec` „Runs the executable directly without a shell. Only supported in Copilot CLI.“; Vorgabe `timeoutSec` 30;
  preToolUse sperrt bei Absturz, rc 2 und jedem anderen rc ungleich 0; Timeouts sind immer fail-open; leere Ausgabe heißt Vorgabe;
  Eingabe der camelCase- und der snake_case-Form; Tabelle der Werkzeugnamen und ihrer Namen in Claude Code.
- Doku von pi (Rohtext abgerufen, HTTP 200; dieselben Stellen in der mitgelieferten Doku von 1.8.0): `tool_call` mit
  `event.toolName` und `event.input`; Rückgabe `{ block: true, reason?, terminate? }`; „`tool_call` errors block the tool
  (fail-safe)“; eingebaute Werkzeuge `read`, `bash`, `powershell`, `edit`, `write`, `grep`, `find`, `ls`; `ctx.cwd`.
- Migrationsseite von opencode (abgerufen, HTTP 200): Form der Plugin-API v1 mit `"tool.execute.before": async (input, output)`,
  `input.tool`, `output.args.filePath`, Wurf als Sperre im Beispiel; Kontext mit `directory`.
- Vertrag `start`: Werkzeuglisten von pi 1.6.1 und opencode 1.19.5; die Schalter `OPENCODE_DISABLE_PROJECT_CONFIG` und `OPENCODE_PURE`.
- `rust/gates.sh`: Die Liste der Sicherheits-Crates ist `MUTANTS_PFLICHT`.
- **Fehlendes Programm in `exec` (Linux):** Messung vom 04.12.2026 mit copilot 1.0.116, ohne Konto offline über BYOK
  (`COPILOT_OFFLINE=true`, Modell-Attrappe auf 127.0.0.1), im bwrap-Einschluss ohne Netz. Die Policy war wörtlich die Vorlage
  `rust/paket/ubuntu-26.04-x64/copilot-policy-wb-gate.json`, `/usr/lib/werkbank/werkbank-gate` fehlte. copilot lädt die Datei
  (`Loaded policy hooks from /etc/github-copilot/policy.d/wb-gate.json`) und sperrt jeden Werkzeugaufruf: preToolUse meldet
  `Error in preToolUse hook from "/etc/github-copilot/policy.d/wb-gate.json" (fail-closed): Error: spawn /usr/lib/werkbank/werkbank-gate
  ENOENT`, das Modell sieht `Denied by preToolUse hook from "/etc/github-copilot/policy.d/wb-gate.json" (hook errored)`, die Datei des
  Werkzeugs `create` entsteht nicht. sessionStart scheitert ebenso mit `fail-closed` und `spawn … ENOENT`; die Sitzung läuft ohne
  Werkzeuge weiter und endet mit rc 0. Unter Windows ist das nicht gemessen; es folgt mit der Messung E2 in der Windows-VM.

- Für Abschnitt 7a, gelesen in `rust/huellen/pi/wb-gate.js` (Fassung 2) und `rust/huellen/opencode/wb-gate.js` (Fassung 1): Ort und
  Argumente des Gate (`gatePfad`, `ARGUMENTE`), `const FRIST_MS = 3000;`, die Kopfzeilen mit `Version <n>.`, die Kernzeilen, `export
  default function (pi)` mit `pi.on("tool_call", …)` und `export const WbGate` mit `"tool.execute.before"`.

**Hergeleitet** (nicht gemessen):

- Abschnitt 7a: dass die Textprüfung der Hülle genügt, um eine falsche oder veraltete Datei zu erkennen, und dass Node den Ort eines
  Moduls in der Installation ohne Verweise der Ordner auflöst.

- Pfadfelder `path` (copilot `create`, `edit`, `str_replace_editor`; pi `write`, `edit`) und `filePath` (opencode `write`, `edit`).
- Dass `tool_input` der snake_case-Form dieselben Felder trägt wie `toolArgs`.
- Die Trenner der MCP-Namen (`-` bei copilot, `_` bei opencode).
- Dass pi 1.7.0 dieselben Werkzeugnamen hat wie 1.8.0.
- Dass `exec` von copilot unter Windows `wb-gate.exe` ohne PowerShell startet. Die Doku sagt „without a shell“; ohne Konto endet
  copilot vor dem ersten Zug (Vertrag `start`, OPEN 37).
- Dass Policy-Dateien im bwrap-Einschluss geladen werden (M1).
- Seit dem 04.12.2026 gemessen (OPEN 1, M3 und M4) und darum nicht mehr hergeleitet: dass die Hülle von pi unter Bun `execFile` mit
  stdin nutzen kann, und dass ein Wurf in `tool.execute.before` bei opencode 1.19.5 den Aufruf sperrt. alt: beide als hergeleitet.
- Dass pi unter Windows jiti unter `lib/pi/node_modules/jiti/` findet wie am Mac (Abschnitt 9; die Messung in der VM steht aus).
- Dass das Gate im Einschluss als `agent` gemessen würde (Vertrag `stelle`, Abschnitt 3).
- Alle Namen, Codes, Gründe, Grenzen (2000 ms, 500 ms Spielraum, 8 MiB, 1 MiB, 200 Byte, 3000 ms der Hülle, `timeoutSec` 10 bis 30 im
  Prüfbefehl, alt: 3 bis 10), die feste Sperrliste und die Formate dieses Vertrags sind Festlegungen (V), keine Messungen.

## 15. Protokollzeile je Entscheidung (Nachtrag G8, Stand 04.12.2026)

Der Schnitt ist angenommen (Entscheid des Orchestrators, 04.12.2026): G8a gilt jetzt. G8b und G8c entstehen ebenfalls jetzt statt
nach dem Pilot; der Kanal ist aus, bis ein Schalter ihn einschaltet, und der Pilotweg bleibt unverändert (Entscheid des Orchestrators,
10.12.2026). Damit sind 15.1 bis 15.5 Festlegungen (V), auch 15.3 und die Fälle G-32, G-33 und G-51 bis G-54 (alt der Nummern: „G-50 bis G-53“, davor „G-49 bis G-52“; G-50 vergab development zuerst). alt: „G8b und G8c
folgen nach dem Pilot. Damit sind 15.1, 15.2, 15.4 (G-24 bis G-31) und 15.5 Festlegungen (V); 15.3 und die Fälle G-32 und G-33
bleiben Vorschlag für nach dem Pilot.“
Die Abschnitte 1, 2, 6.1, 6.3, 7 und 8 sind angepasst, je mit alt:. alt: „Nachtrag. Dieser Abschnitt ist ein Vorschlag. Bis der Orchestrator den
Schnitt annimmt, gelten die Abschnitte 2, 5.1, 6.1 und 6.3 unverändert, und unter `faelle/` kommt keine Datei hinzu.“
Grundlage sind E4 und A18. E4 nimmt Möglichkeit (a) des Plans für den
Pilot: „Im Pilot nirgends außer stdout und stderr.“ Nach dem Pilot folgt Möglichkeit (b): „Über einen Meldekanal an den Dienst, mit
Aufrufer `agent` und nur als Hinweis: Ein Agent kann Zeilen fälschen.“ A18 verlangt im Außentest die „Protokollzeile des Hooks je
Aufruf“.

### 15.1 Die Zeile (V)

```json
{"aktionsname":"gate.vor","ergebnis":"abgelehnt","fassung":1,"grund":"gate.pfad_ausserhalb","harness":"copilot","werkzeug":"create","werkzeugklasse":"schreiben"}
```

| Feld | Wert |
|---|---|
| `aktionsname` | genau `gate.vor` (Ereignis `vor`); auf dem Meldekanal auch `gate.start` und `gate.nach` (Abschnitt 15.3; alt: „nach dem Pilot auch“) |
| `ergebnis` | `erlaubt`, `abgelehnt` (Code der Art „Ablehnung“) oder `fehler` (Code der Art „Fehler“, Abschnitt 6.2); auf dem Meldekanal bei `gate.start` und `gate.nach` genau `gesehen` (alt: „nach dem Pilot“) |
| `fassung` | genau `1`: die Fassung dieser Zeilenform, nicht die Fassung 2 des Kettenformats |
| `grund` | `null` bei `erlaubt` und `gesehen`; sonst der Code aus Abschnitt 6.2 |
| `harness` | im Format `copilot` immer `copilot`. Im Format `wb` der Wert des Felds `harness` (`pi` oder `opencode`) bei `erlaubt` und `abgelehnt`, `null` bei `fehler` |
| `werkzeug` | der Eintrag der Werkzeugtabelle (Abschnitt 4), den der Name getroffen hat; `null` bei `fehler`, bei `gate.werkzeug_unbekannt` und bei einem MCP-Werkzeug |
| `werkzeugklasse` | `lesen`, `schreiben`, `shell` oder `sonst` aus der Tabelle, `mcp` für ein MCP-Werkzeug nach Abschnitt 5.2; `null` bei `fehler` und bei `gate.werkzeug_unbekannt` |

- **Geschlossene Form.** Genau diese sieben Felder, Schlüssel sortiert wie in RFC 8785, kein Leerzeichen, ASCII, Ende mit `\n`. Grund:
  Dieselben Regeln wie in Vertrag 5 machen die Zeile mit `formate::kette::kanonisch` prüfbar, ohne eigenen Leser.
- **Keine Werte aus der Eingabe (A12, A104, G-16).** Kein Pfad, kein Befehl, kein `cwd`, keine `sessionId`, kein Name eines
  MCP-Werkzeugs. `werkzeug` trägt nur einen festen Text der Tabelle dieses Vertrags, nie den gemeldeten Namen eines unbekannten
  Werkzeugs. Grund: Ein unbekannter Name ist freier Text des Agenten und könnte Inhalt tragen.
- **Länge.** Die längste mögliche Zeile hat 173 Byte ohne `\n` (`str_replace_editor` mit `gate.pfad_ausserhalb`; gemessen mit
  `printf '%s' … | wc -c`). Die Grenze von 200 Byte aus Abschnitt 6.1 hält.
- **Bezug zu Vertrag 5 (gleiche Felder, wo möglich).** `aktionsname`, `ergebnis`, `fassung`, `grund` und `harness` tragen Namen und
  Schlüsselform aus Vertrag 5 (`^[a-z0-9][a-z0-9._-]{0,63}$`). Die Werkzeugklasse heißt `werkzeugklasse`, nicht `klasse`, weil
  `klasse` in Vertrag 5 die Datenklasse ist. Es fehlen `vorher`, `zeit` und `sitzung`. Grund: Die Zeile ist kein Glied der Kette
  (E4). Das Gate liest keine Uhr (Abschnitt 1), und G-23 verlangt gleiche Bytes auf jeder Plattform. Die Sitzung kennt nur der
  Empfänger (Abschnitt 15.3; alt: „der Empfänger nach dem Pilot“).
- **Menge.** Genau eine Zeile je Aufruf `pruefe --ereignis vor`, auch bei `gate.regeln`, `gate.frist` und `gate.intern`. Der
  Panik-Hook (Abschnitt 5.1) und der Wächter (Abschnitt 6.3) schreiben sie mit `ergebnis` `fehler`. Keine Zeile schreiben
  `--version`, `pruefen` und ein ungültiger Aufruf (`gate.aufruf`); dort gilt Abschnitt 6.1 unverändert.

### 15.2 Im Pilot: nur stderr (V; geändert in Abschnitt 6.1)

- **Ort.** Die Zeile steht auf stderr, in beiden Formaten. Sie ersetzt dort die Zeile `wb-gate: <code>`. stdout bleibt Byte für
  Byte wie in Abschnitt 6.1; die Tabelle in 6.1 nennt die neue Zeile.
- **Grund für stderr.** stdout trägt die Antwort an den Harness. Im Format `copilot` heißt leeres stdout „Vorgabe“, und jede weitere
  Zeile auf stdout störte das Lesen des `deny`. Im Format `wb` erlaubt die Hülle nur bei stdout genau `{"entscheidung":"erlaubt"}\n`
  (Abschnitt 9, Pflicht 3). stderr liest keine der beiden Seiten für die Entscheidung.
- **Hergeleitet, nicht gemessen:** Ob copilot den stderr eines erlaubenden Hooks anzeigt oder als Warnung wertet. Die Messung folgt am
  Firmenlaptop mit A66 (OPEN 10 (c)). Zeigt copilot ihn an, entfällt im Format `copilot` nur die Zeile bei `erlaubt`.
- **Reihenfolge und Frist.** Das Programm schreibt zuerst stdout, setzt `ENTSCHIEDEN` und schreibt dann die Zeile in einem
  Schreibaufruf auf stderr. Ein Fehler beim Schreiben auf stderr ändert nichts (Abschnitt 6.1). Nachtrag zum Wächter (Abschnitt 6.3):
  Läuft das Programm nach dem Schreiben der Entscheidung noch, beendet der Wächter es bei 2000 ms mit dem rc dieser Entscheidung und
  schreibt nichts mehr (Abschnitt 6.3). Grund: Ein
  blockiertes stderr dürfte das Ende sonst bis `timeoutSec` 30 schieben, und ein Timeout gibt bei copilot den Aufruf frei.
- **Bau.** Das Programm hält den rc der geschriebenen Antwort, bevor es stderr schreibt (`RC` in `src/programm.rs`); der Wächter
  liest ihn. Ein Test hält das Programm nach stdout an (Feature `pruefbau` und Unit-Test `stderr_haengt_nach_der_entscheidung`):
  Es endet nach 2000 ms mit dem rc der Entscheidung, ohne Zeile auf stderr. Hängt schon das Schreiben auf stdout, gilt der rc ohne
  Leser aus Abschnitt 6.1 (`copilot` 2), denn die Zeile hat ihren Leser dann nicht erreicht.
- **Hülle.** Die Hüllen lesen stderr weiter nicht und geben es nicht weiter (Abschnitt 9, Pflicht 5). Den Grund nehmen sie weiter aus
  stdout. Im Pilot sehen die Zeile darum nur Tests, Messungen nach A18 und ein Protokoll von copilot, falls es stderr aufzeichnet.

### 15.3 Meldekanal an den Dienst (V; Entscheid des Orchestrators, 10.12.2026; ändert Abschnitt 1, 2, 7 und 8)

G8b und G8c entstehen jetzt statt nach dem Pilot. Der Kanal ist aus, bis der Schalter ihn einschaltet (Punkt 10). Ohne Schalter bleibt
der Pilotweg Byte für Byte, wie er ist: keine Option in der Einrichtung, kein Socket, keine Bindung. alt: Überschrift „Nach dem Pilot:
Meldekanal an den Dienst (Vorschlag; ändert bei Annahme Abschnitt 1)“; der alte Wortlaut steht am Ende dieses Abschnitts.

1. **Was.** Mit `--melden <ort>` sendet `pruefe` je Aufruf genau eine Zeile nach Abschnitt 15.1 an den Ort. Bei `--ereignis vor` ist
   es dieselbe Zeile wie auf stderr, Byte für Byte, samt `\n`. Bei `--ereignis start` und `--ereignis nach` ist es die Zeile
   `gate.start` oder `gate.nach` mit `ergebnis` `gesehen` und `null` in `grund`, `werkzeug` und `werkzeugklasse`; `harness` ist im
   Format `copilot` immer `copilot`. Die Eingabe wird dafür nicht gelesen, nur verworfen: Auch ungültige Eingabe ergibt `gesehen`.
   stdout, stderr und rc beider Ereignisse bleiben wie in Abschnitt 2: leer und 0. Ohne `--melden` sendet das Programm nichts.
2. **Woher der Ort kommt.** Nur aus den Argumenten des Hooks, also aus der Einrichtung (Abschnitt 8). Nie aus Umgebung, Arbeitsordner,
   Regeldatei oder Eingabe. Die Vorlage für die IT (Abschnitt 10) bleibt ohne `--melden`; eine Policy der IT sendet darum nie.
3. **Form der Option.** Abschnitt 2: nur bei `pruefe` und `pruefen`, höchstens einmal, ein Text von 2 bis 100 Byte, der mit `/` beginnt;
   sonst `gate.aufruf` mit rc 64, und das Programm liest weder stdin noch eine Datei. Grund für 100 Byte: die Grenze von `sun_path`, wie
   im Vertrag `dienst`, Abschnitt 18. Unter Windows nimmt das Programm die Option an und sendet nichts, bis der Kanal dort gebaut ist
   (OPEN 10 (b)). So geben die Proben mit `plattform` `beide` auf beiden Plattformen dieselben Bytes (G-23).
4. **Senden.** Unter Linux und macOS über einen Unix-Stream-Socket: `connect` auf den Ort, ein Schreibaufruf mit der ganzen Zeile,
   dann Schließen. Das Programm liest nie eine Antwort und versucht es nie ein zweites Mal. Es prüft weder Art noch Besitzer des Orts;
   die Gegenseite prüft der Empfänger. Grund: Der Ort ist fest und im Einschluss nur lesend gebunden (Vertrag `start`), und die Zeile
   trägt keinen Wert aus der Eingabe (Punkt 8).
5. **Reihenfolge und Frist.** Bei `vor` sendet das Programm erst, wenn stdout und stderr geschrieben sind (Abschnitt 15.2). Bei
   `start` und `nach` sendet es, wenn stdin bis zum Ende oder bis zur Grenze gelesen ist. Verbinden und Schreiben laufen in einem
   eigenen Faden. Der Hauptfaden wartet auf ihn höchstens 200 ms und nie über 2000 ms nach dem Start hinaus. Danach endet das Programm
   mit dem rc der Entscheidung, auch wenn der Faden noch hängt; der Faden endet mit dem Prozess. Der Wächter aus Abschnitt 6.3 bleibt
   die letzte Grenze bei 2000 ms. Ohne `unsafe` und ohne Signal, wie Abschnitt 6.3.
6. **Still verwerfen.** Fehlt der Ort, ist er kein Socket, weist er ab, nimmt er nicht an, scheitert das Schreiben oder reichen die
   200 ms nicht, verwirft das Programm die Zeile. rc, stdout und stderr bleiben genau wie ohne `--melden`. Es schreibt keine Zeile über
   das Scheitern, auch nicht auf stderr. Grund: Der Kanal ist nur ein Hinweis (E4). Er ändert weder Entscheidung noch Frist noch
   Ausgabe.
7. **Was nie gesendet wird.** Der Wächter (Abschnitt 6.3) und der Panik-Hook (Abschnitt 5.1) senden nichts; ihre Zeile steht nur auf
   stderr. Grund: Beide beenden den Prozess sofort, und ein Senden verlängerte das Ende. `--version`, ein ungültiger Aufruf und
   `pruefen` senden nie; der Prüfbefehl startet seine Proben ohne `--melden` (Abschnitt 7).
8. **G-16.** Die gesendete Zeile folgt Abschnitt 15.1: kein Pfad, kein Befehl, kein `cwd`, kein Name eines MCP-Werkzeugs und auch nicht
   der Ort selbst. Der Test prüft bei jeder Probe mit Attrappe die empfangenen Bytes nach G-16.
9. **Empfänger.** Vertrag `dienst`, Abschnitt 22 „Meldekanal des Gate“: der Socket `gate.sock` im Ordner der Sitzung, im Einschluss am
   festen Gastpfad `/run/brain/gate.sock` (Vertrag `start`, Abschnitt „Meldekanal des Gate“). Der Dienst nimmt jede Verbindung als
   `agent` an (Vertrag `stelle`, Abschnitt 3), prüft die Form, ordnet die Zeile der Sitzung des Sockets zu, nie einem Feld der Zeile,
   und zählt sie. Er setzt die Zeit des Empfangs selbst, begrenzt eine Flut mit einem Zähler verworfener Zeilen und schreibt nie eine
   Zeile in die Kette. Keine Entscheidung hängt von ihr ab (E4). Die Stelle bleibt unberührt: Für `agent` gilt dort weiter „nichts“, und
   der Kanal führt nicht zu ihr.
10. **Schalter.** Der Schalter ist `lauf.gate_kanal` in der Startdatei des Dienstes, ein Wahrheitswert mit der Vorgabe `false`
    (Vertrag `dienst`, Abschnitt 22 Punkt 1). Nur bei `true` legt der Dienst den Socket an, „Lauf starten“ bindet ihn und setzt
    `--melden` in die Einrichtung (Abschnitt 8). Bei `false` oder ohne den Schlüssel entsteht nichts davon: Einrichtung, Policy, Hüllen
    und Prüfbefehl sind Byte für Byte wie ohne diesen Abschnitt.

alt (Vorschlag vom 04.12.2026):
- „**Was.** Dieselbe Zeile geht zusätzlich als eine Nachricht an den Dienst. Dazu senden `--ereignis start` und `--ereignis nach` eine
  Zeile `gate.start` oder `gate.nach` mit `ergebnis` `gesehen` und `null` in `grund`, `werkzeug` und `werkzeugklasse`. So entsteht der
  Zähler aus Abschnitt 2. Auf stdout und stderr bleiben diese zwei Ereignisse leer.“
- „**Wie das Gate den Kanal findet.** Nur über eine neue Option `--melden <ort>` in den Argumenten des Hooks, die die Einrichtung setzt
  (Abschnitt 8). Nie über Umgebung oder Arbeitsordner. Ohne die Option sendet das Gate nichts; so bleibt die Vorlage für die IT
  (Abschnitt 10) ohne Kanal. Ort und Form (Unix-Socket im Einschluss, Named Pipe unter Windows) legt der Vertrag `dienst` fest.
  alt (Abschnitt 1): „Kein Geheimnis, kein Socket, keine Datei außer der Regeldatei“.“
- „**Frist (V).** Das Gate sendet erst nach dem Schreiben auf stdout und stderr. Verbinden und Schreiben haben zusammen höchstens
  200 ms und enden spätestens bei 2000 ms nach dem Start. Das Gate liest keine Antwort und versucht es nicht ein zweites Mal. Fehlt
  der Kanal, weist er ab, scheitert das Schreiben oder hängt er, verwirft das Gate die Nachricht still. rc, stdout und stderr bleiben
  gleich. Der Wächter aus Abschnitt 15.2 begrenzt das Ende auf 2000 ms. Grund: Der Kanal ist nur ein Hinweis. Er darf weder die
  Entscheidung noch die Frist ändern.“
- „**Empfänger (Vorschlag an den Vertrag `dienst`).** Die Transportschicht misst den Aufrufer als `agent` (Vertrag `stelle`,
  Abschnitt 3). Die Stelle bleibt unberührt: Für `agent` gilt dort weiter „nichts“. Der Dienst nimmt auf diesem Kanal nur Zeilen in
  der Form von Abschnitt 15.1 an und ordnet sie der Sitzung des Einschlusses zu, nie einem Feld der Zeile. Er setzt die Zeit des
  Empfangs selbst. Er schreibt nie eine Zeile davon in die Kette, und keine Entscheidung hängt von ihr ab (E4). Grund: Jede Zeile
  aus dem Einschluss ist so vertrauenswürdig wie der Agent. Eine Flut begrenzt der Dienst je Sitzung mit einem Zähler für verworfene
  Zeilen.“

### 15.4 Fälle (V)

alt: Überschrift „Fälle (V für G-24 bis G-31, Vorschlag für G-32 und G-33)“.

| Fall | Eingabe | Erwartete Zeile auf stderr (ohne `\n`) | sonst |
|---|---|---|---|
| G-24 | copilot, `view` auf eine Datei im Arbeitsordner | `{"aktionsname":"gate.vor","ergebnis":"erlaubt","fassung":1,"grund":null,"harness":"copilot","werkzeug":"view","werkzeugklasse":"lesen"}` | rc 0, stdout leer |
| G-25 | copilot, `create` auf `/etc/x` mit `cwd` `/home/beispiel/projekt` | `{"aktionsname":"gate.vor","ergebnis":"abgelehnt","fassung":1,"grund":"gate.pfad_ausserhalb","harness":"copilot","werkzeug":"create","werkzeugklasse":"schreiben"}` | rc 0, stdout `deny` wie Abschnitt 6.1 |
| G-26 | wb, pi, `write` außerhalb | `{"aktionsname":"gate.vor","ergebnis":"abgelehnt","fassung":1,"grund":"gate.pfad_ausserhalb","harness":"pi","werkzeug":"write","werkzeugklasse":"schreiben"}` | rc 1 |
| G-27 | wb, opencode, Werkzeug `list` | `{"aktionsname":"gate.vor","ergebnis":"abgelehnt","fassung":1,"grund":"gate.werkzeug_unbekannt","harness":"opencode","werkzeug":null,"werkzeugklasse":null}` | rc 1; `list` steht nicht in der Zeile |
| G-28 | copilot, `tickets-update` mit Regeln `"mcp":["tickets"]` | `{"aktionsname":"gate.vor","ergebnis":"erlaubt","fassung":1,"grund":null,"harness":"copilot","werkzeug":null,"werkzeugklasse":"mcp"}` | rc 0, stdout leer |
| G-29 | wb, ein Objekt mit einem zusätzlichen Feld | `{"aktionsname":"gate.vor","ergebnis":"fehler","fassung":1,"grund":"gate.eingabe","harness":null,"werkzeug":null,"werkzeugklasse":null}` | rc 65 |
| G-30 | copilot, stdin offen ohne Ende (wie G-13) | `{"aktionsname":"gate.vor","ergebnis":"fehler","fassung":1,"grund":"gate.frist","harness":"copilot","werkzeug":null,"werkzeugklasse":null}` | rc 2, Ende nach höchstens 2500 ms |
| G-31 | wie G-25, stderr ohne Leser oder geschlossen (nur POSIX) | keine | rc 0 und stdout wie G-25, Ende nach höchstens 2500 ms |
| G-32 | wie G-25 mit `--melden`; der Kanal fehlt, hat keinen Hörer, hat einen vollen Rückstau oder liest nie | wie G-25 | rc und stdout wie G-25; Ende nach höchstens 2500 ms und höchstens 300 ms später als dieselbe Probe ohne `--melden` |
| G-33 | wie G-24 bis G-26, G-29 und G-31 sowie `--ereignis nach`, je mit `--melden`; die Attrappe liest | wie ohne `--melden` | Die Attrappe erhält genau eine Verbindung mit genau der Zeile auf stderr samt `\n`; bei `nach` die Zeile `{"aktionsname":"gate.nach","ergebnis":"gesehen","fassung":1,"grund":null,"harness":"copilot","werkzeug":null,"werkzeugklasse":null}`, und stdout und stderr bleiben leer |

alt (Zeilen G-32 und G-33): „G-32 | nach dem Pilot: wie G-25 mit `--melden`; Attrappe des Kanals fehlt, nimmt nie an, oder liest nie |
wie G-25 | rc und stdout wie G-25; Ende nach höchstens 2500 ms, mit fehlendem Kanal höchstens 300 ms später als ohne `--melden`“ und
„G-33 | nach dem Pilot: wie G-25 und `--ereignis nach` mit `--melden`, Attrappe liest | Kanal erhält die Zeile von G-25 und
`{…"gate.nach"…}` | stdout und stderr bei `nach` leer“.

- G-24 bis G-31 stehen in `faelle/g-24.json` bis `faelle/g-31.json`, mit mehr Proben als die Tabelle zeigt (26 zusammen); sie
  laufen „ohne Konto“ in `tests/faelle.rs`. G-31 ist `posix`. Die Dateien von G-32, G-33 und G-51 bis G-54 (alt: „G-50 bis G-53“, davor „G-49 bis G-52“) entstehen mit dem Bau (G8b);
  ihre Proben stehen unten. alt: „G-32 und G-33 haben noch keine Datei.“
- Neues Feld einer Probe (Nachtrag zu Abschnitt 11): `stderr_ohne_leser` (`true`): Der Test schließt das Leseende von stderr, bevor er
  stdin schreibt. Nur G-31 nutzt es.
- G-16 gilt für jede dieser Zeilen: kein Text aus `cwd`, `toolArgs`, `tool_input` oder `eingabe` mit mehr als drei Zeichen.
- Die erwarteten stderr-Zeilen aller Proben von `pruefe --ereignis vor` sind angepasst: G-2 bis G-16 und die eine Probe
  `reihenfolge-frei` in G-1 (zusammen 116); G-23 hat keine eigene Datei und folgt daraus. Grund: Die Zeile ersetzt `wb-gate: <code>`
  (Abschnitt 15.2). alt: „Mit der Annahme ändern sich die erwarteten stderr-Zeilen aller Proben von `pruefe --ereignis vor` in G-2
  bis G-16 und G-23.“
- Die Windows-Hälfte von G-23 (Abschnitt 11, gemessen am 04.12.2026) lief gegen die Falldateien und das Programm vor G8a. Für die
  neuen Erwartungen gilt sie erst nach einer neuen Messung mit einem `wb-gate.exe`, das G8a enthält.

#### 15.4.1 Attrappe des Kanals (V; Nachtrag zu Abschnitt 11)

Neue Felder einer Probe. Die Dateien bestehender Fälle ändern sich nicht.

| Feld | Bedeutung |
|---|---|
| `kanal` | Was am Ort steht. `{kanal}` in `aufruf` und in den Dateien von `ordner` ersetzt der Test durch den Pfad, als JSON-Text maskiert, höchstens 100 Byte. Arten: `fehlt` (kein Eintrag), `datei` (reguläre Datei), `ordner`, `fifo`, `verweis_tot` (Verweis ohne Ziel), `ohne_hoerer` (Socket gebunden, Hörer geschlossen), `rueckstau_voll` (Socket hört, der Rückstau ist mit Verbindungen des Tests gefüllt, er nimmt nie an), `liest_nie` (nimmt an, liest nie), `liest` (nimmt jede Verbindung an und liest bis zu ihrem Ende) |
| `erwartet.kanal` | nur bei `liest`: die Liste der empfangenen Bytes, je Verbindung ein Eintrag als Text, in der Reihenfolge der Verbindungen; `[]` heißt: keine Verbindung |
| `erwartet.ort_unberuehrt` | nur mit `true` und nur bei `datei`, `ordner`, `fifo` und `verweis_tot`: Nach der Probe ist der Ort, wie der Test ihn anlegte. `datei` hat 0 Byte, `ordner` ist leer, das Ziel von `verweis_tot` fehlt, und `fifo` liefert beim nicht blockierenden Lesen 0 Byte. Gegenprobe: Eine Umsetzung, die den Ort mit `open` statt `connect` beschreibt, macht G-54 rot (Durchsicht Block C, 10.12.2026; neues Feld) |
| `mehr_als_ohne_hoechstens_ms` | Der Test führt dieselbe Probe ohne das Paar `--melden <ort>` aus und vergleicht die Wanduhrzeit; die Probe mit `--melden` darf höchstens so viel länger dauern |

- Bei jeder Probe mit `kanal` prüft der Test die empfangenen Bytes nach G-16 wie stdout und stderr.
- `fifo`, `ohne_hoerer`, `rueckstau_voll`, `liest_nie` und `liest` gibt es nur mit `plattform` `posix`. `fehlt` gibt es auch mit `beide`.
- Hergeleitet: Unter Linux blockiert `connect` auf einen vollen Rückstau, unter macOS endet es sofort mit einem Fehler. Die Grenze von
  200 ms aus 15.3 Punkt 5 prüft darum nur der Lauf unter Linux; die Mutanten laufen dort (Abschnitt 12).

#### 15.4.2 Proben der Fälle des Meldekanals (V)

Alle Proben mit `regeln` `null`, Eingaben wie in den genannten Fällen. Erwartet ist, wo nicht anders genannt, dasselbe rc, stdout und
stderr wie ohne `--melden`.

| Fall | Probe | Plattform | `kanal` | erwartet zusätzlich |
|---|---|---|---|---|
| G-32 | `fehlt` (Eingabe von G-25) | beide | `fehlt` | höchstens 2500 ms; `mehr_als_ohne_hoechstens_ms` 300 |
| G-32 | `ohne-hoerer` | posix | `ohne_hoerer` | wie `fehlt` |
| G-32 | `rueckstau-voll` | posix | `rueckstau_voll` | wie `fehlt` |
| G-32 | `liest-nie` | posix | `liest_nie` | wie `fehlt` |
| G-33 | `vor-abgelehnt` (G-25) | posix | `liest` | `kanal` genau die stderr-Zeile von G-25 |
| G-33 | `vor-erlaubt` (G-24) | posix | `liest` | `kanal` genau die stderr-Zeile von G-24 |
| G-33 | `vor-wb-pi` (G-26) | posix | `liest` | `kanal` genau die stderr-Zeile von G-26; rc 1 |
| G-33 | `vor-fehler` (G-29) | posix | `liest` | `kanal` genau die stderr-Zeile von G-29; rc 65 |
| G-33 | `vor-stderr-ohne-leser` (G-31) | posix | `liest` | `kanal` genau die stderr-Zeile von G-25, obwohl stderr keinen Leser hat |
| G-33 | `vor-frist` (G-30, stdin offen) | posix | `liest` | `kanal` `[]`: Der Wächter sendet nicht; rc 2 und die Zeile `gate.frist` auf stderr nach höchstens 2500 ms |
| G-33 | `nach` (Eingabe von G-25) | posix | `liest` | `kanal` die Zeile `gate.nach`; rc 0, stdout und stderr leer |
| G-33 | `nach-ungueltig` (stdin `kein json`) | posix | `liest` | wie `nach` |
| G-53 | `start` (Eingabe von G-25) | posix | `liest` | `kanal` `{"aktionsname":"gate.start","ergebnis":"gesehen","fassung":1,"grund":null,"harness":"copilot","werkzeug":null,"werkzeugklasse":null}` samt `\n`; rc 0, stdout und stderr leer |
| G-53 | `start-ungueltig` (stdin `kein json`) | posix | `liest` | wie `start` |
| G-53 | `start-gross` (8 MiB + 1 Byte, wie G-11) | posix | `liest` | wie `start` |
| G-53 | `start-stdin-offen` | posix | `liest` | `kanal` `[]`; rc 0, stdout und stderr leer, nach höchstens 2500 ms |
| G-53 | `start-fehlt` | beide | `fehlt` | rc 0, stdout und stderr leer, `mehr_als_ohne_hoechstens_ms` 300 |
| G-54 (alt: G-50) | `datei`, `ordner`, `fifo`, `verweis-tot` (je Eingabe von G-25) | posix | je die Art mit demselben Namen | wie G-25; `mehr_als_ohne_hoechstens_ms` 300; `ort_unberuehrt` `true` (alt: „wie G-25; `mehr_als_ohne_hoechstens_ms` 300“) |
| G-51 | `relativ` (`gate.sock`), `leer` (leerer Text), `nur-schraegstrich` (`/`), `zu-lang` (101 Byte), `zweimal`, `ohne-wert` (`--melden` als letztes Argument), `version` (`--version --melden /x`), `wb-nach` (`--format wb --ereignis nach --melden /x`), `pruefen-relativ` (`pruefen --harness copilot --ordner {ordner} --melden x`) | beide | – | rc 64, stdout leer, stderr `wb-gate: gate.aufruf`; stdin wird nicht gelesen |
| G-51 | `vorn` (`pruefe --melden {kanal} --format copilot --ereignis vor`, Eingabe von G-25) | beide | `fehlt` | wie G-25 |
| G-52 | `vollstaendig-mit-ort`: Hook-Datei wie die Vorlage, jede `args` mit `--melden {kanal}` am Ende; `pruefen … --melden {kanal}` | posix | `liest` | rc 0, `vollstaendig: …`; `kanal` `[]`: Die Proben des Prüfbefehls senden nicht |
| G-52 | `ohne-paar`: Hook-Datei wie die Vorlage; `pruefen … --melden /wb-gate-probe/gate.sock` | beide | – | rc 1, `gate.hook_fehlt` für alle drei Ereignisse |
| G-52 | `paar-ohne-option`: jede `args` mit `--melden /wb-gate-probe/gate.sock`; `pruefen` ohne `--melden` | beide | – | rc 1, `gate.hook_fehlt` für alle drei Ereignisse (wie bisher) |
| G-52 | `anderer-ort`: `args` mit `/wb-gate-probe/a.sock`, `pruefen … --melden /wb-gate-probe/b.sock` | beide | – | rc 1, `gate.hook_fehlt` für alle drei Ereignisse |
| G-52 | `paar-vor-regeln`: `args` `[…,"--melden",<ort>,"--regeln",<pfad>]` | beide | – | rc 1, `gate.hook_fehlt` für alle drei Ereignisse |

- G-32, G-33 und G-51 bis G-54 gehören zum Mutantentor von `gate` (E7, „0 MISSED“, `cargo mutants -p gate --in-diff`). alt: „G-50 bis G-53“.
- Nummern: G-53 hieß auf dem Zweig des Meldekanals G-49; development vergab G-49 zuerst (eigener Server `such-mcp`, Abschnitt 11).
  alt: „G-49“ in den Zeilen oben, „G-49 bis G-52“ in diesem Abschnitt, in 15.5 und in Abschnitt 2.
- Gegenprobe ohne Schalter: Alle bestehenden Falldateien (G-1 bis G-49) laufen unverändert grün, und keine ihrer Dateien ändert sich (alt: „G-1 bis G-48“).

### 15.5 Schnitt (V, Entscheid des Orchestrators, 04.12.2026; nachgezogen 10.12.2026)

| Teil | Wann | Inhalt | hängt ab von |
|---|---|---|---|
| G8a | im Pilot, gebaut | Zeile auf stderr (15.1, 15.2), Nachtrag zum Wächter, Fälle G-24 bis G-31, neue Erwartungen in G-2 bis G-16 | nur Crate `gate`; die Messung des stderr von copilot am Firmenlaptop (OPEN 10 (c)) |
| G8b | jetzt, Kanal aus bis zum Schalter | Option `--melden`, Senden mit Frist (15.3), Ereignisse `start` und `nach`, `--melden` im Prüfbefehl (Abschnitt 7), Fälle G-32, G-33 und G-51 bis G-54 (alt: „G-50 bis G-53“, davor „G-49 bis G-52“) | G8a; nur Crate `gate` |
| G8c | jetzt, Kanal aus bis zum Schalter | Empfänger im Dienst: Schalter, Socket, Annahme, Form, Zuordnung zur Sitzung, Zähler, Begrenzung einer Flut, keine Kette (Vertrag `dienst`, Abschnitt 22) | Vertrag `dienst`; für den Gegentest die Zeilen aus 15.4 |
| G8d | jetzt, Kanal aus bis zum Schalter | Einrichtung mit Kanal: `lauf` nimmt `--gate-kanal`, bindet den Socket an `/run/brain/gate.sock` und erzeugt die Policy von copilot mit `--melden` (Abschnitt 8; Vertrag `start`, Abschnitt „Meldekanal des Gate“) | Verträge `start` und `dienst`; für den Kreuztest G8b und G8c |
| G8e | nach dem Pilot | Windows: Named Pipe (Vertrag `dienst`, Abschnitt 22 Punkt 12) und der Weg des Orts in den AppContainer | OPEN 10 (b), OPEN 14 (alt: „OPEN 13“) |

alt (Tabelle vom 04.12.2026): „G8b | nach dem Pilot | Option `--melden`, Senden mit Frist (15.3), Fälle G-32 und G-33, `--melden` im
Prüfbefehl (Abschnitt 7) und in der Einrichtung (G4) | G8a; Vertrag `dienst` (Kanal, Ort, Annahme als `agent`); G4“ und „G8c | nach
dem Pilot | Empfänger im Dienst: Zuordnung zur Sitzung, Zähler, Begrenzung einer Flut, keine Kette | Vertrag `dienst`; G8b“; ohne G8d
und G8e. G8a hieß „im Pilot, nach G2“.

- Vertrag 5 ändert sich nicht. Die Zeile ist keine Zeilenart der Kette und braucht darum weder eine Quelle in `abschnitt` noch einen
  Eintrag im Register des Prüfers. Grund: E4 („Das Gate schreibt nie in die Kette“).
- G8a baut der Bau des Crates `gate`; gebaut mit diesem Nachtrag. G8b baut der Bau des Crates `gate`, G8c der Bau des Dienstes und G8d
  der Bau von `lauf` und `einschluss`. Die Teile berühren keine gemeinsame Datei. alt: „G8b baut der Bau des Crates `gate` zusammen mit
  der Einrichtung aus G4. G8c baut der Bau des Dienstes.“ Davor: „Die Annahme des Schnitts und die Zuordnung trifft der Orchestrator
  (OPEN 10 (a)).“

## OPEN

1. **Messungen vor G4 und G5.** Schließt die Messreihe M1 bis M4, parallel zu G2; danach G4 und G5.
   - M1: Policy-Datei von copilot im bwrap-Einschluss unter Linux. Ohne Konto messbar: Besteht die Besitzerprüfung (root, nicht
     schreibbar) im Namensraum, in dem root nicht abgebildet ist? Lädt copilot den Hook, oder warnt der Start? Ist M1 rot, gilt E3
     für Linux (nur nach A67 durch die IT, sonst A165). Gemessen 04.12.2026: Unter Linux gilt E3 (a). Die Policy lädt im
     Einschluss als `--ro-bind-data` mit uid 0 im Profil von copilot; alle Bedingungen des Entscheids vom 04.12.2026 sind grün
     (Vertrag `start`, Abschnitt „Datendateien, Wurzel von copilot und nur lesende Wurzel“). Offen bleibt der Inhalt der Policy
     und `daten` in „Lauf starten“ (G4 oder G5) (alt: M1 offen).
   - M2: Policy-Datei von copilot unter Windows; ACL-Prüfung, falls copilot eine macht. Gemessen am 04.12.2026 in der Windows-VM:
     „copilot 1.0.116 lädt die Policy unter Windows ohne Konto; keine ACL-Prüfung (auch BU-schreibbare Datei oder Ordner und BU als
     Besitzer werden geladen); exec ohne Shell, Kind von copilot.exe. Unter Windows schützt nur die ACL des Ordners (A67).“ (alt: M2 offen)
   - M3: Hülle von pi unter Bun 1.4.4 im AppContainer: `execFile` mit stdin und Frist. Gemessen am 04.12.2026 in der Windows-VM:
     Bun 1.4.4 besteht als Person und im AppContainer alle 7 Proben von G-21. Ein hängendes Gate sperrt nach 3004 ms mit `gate.frist`.
     pi lädt eine Erweiterung nur mit jiti 2.7.0, sonst `Cannot find module 'jiti'` (Abschnitt 9). Befund aus derselben Messreihe: Die
     Probe `rc-70` brauchte beim ersten Start mit Echtzeitschutz 12 248 ms bei einer Frist von 3000 ms; die Frist deckte den Start des
     Gate nicht. Darum läuft die Frist der Hülle seit G5 ab dem Start des Gate (Abschnitt 9, Pflicht 2). (alt: M3 offen)
   - M4: opencode 1.19.5 (Plugin-API v1): Sperrt ein Wurf in `tool.execute.before` den Aufruf? Lädt das Plugin mit
     `OPENCODE_PURE=1` und `OPENCODE_DISABLE_PROJECT_CONFIG=1`, und von welchem Ort? Kann der Arbeitsordner es abschalten? Dazu die
     Pfadfelder von `write` und `edit`. Gemessen 04.12.2026: opencode lädt die Hülle ohne `OPENCODE_PURE` aus
     `/etc/opencode/opencode.json`, nicht mit `OPENCODE_PURE=1`; ohne Netz wartet der Start 70 s auf npm (G5) (alt: M4 offen).
2. **M5: Namen von MCP-Werkzeugen.** Welchen `toolName` meldet copilot für ein MCP-Werkzeug, welchen Namen opencode 1.19.5? Für
   opencode ohne Konto mit Modell-Attrappe messbar, für copilot nur am Firmenlaptop. Schließt G4; bis dahin gilt Abschnitt 5.2.
   Gemessen 08.12.2026 mit Modell-Attrappe: opencode 1.19.5 `such-mcp_brain_suche`, pi 1.7.0 und 1.8.0
   `mcp__such_mcp__brain_suche` (Abschnitt 5.2). Offen bleibt copilot (OPEN 13).
3. **Block `gate` in Vertrag 2 und `regelebenen`** (Feldart verschärfen, Lader, Ort der wirksamen Datei). Schließt G7; bis dahin gilt
   die Regeldatei der Fassung 1 aus Abschnitt 5.4.
4. **Werkzeugtabellen gegen die Pilotfassungen.** copilot 1.0.116 und die Felder von `tool_input` am Firmenlaptop (A66); pi 1.7.0 mit
   G5. Schließen G5 und die Abnahme am Firmenlaptop.
5. **Prüfbefehl für pi und opencode** (A165). **Geschlossen mit G6 (10.12.2026):** Abschnitt 7a legt Aufruf, Prüfungen, Zeilen,
   Reihenfolge und rc fest; Fälle G-55 und G-56 (alt: „G-51 und G-52“), Proben in G-1. Beleg: die Fälle laufen in `tests/faelle.rs` gegen das gebaute
   Programm und die echten Hüllen. alt: „was `pruefen --harness pi` und `--harness opencode` prüfen. Schließt G6.“ Offen bleiben:
   - (a) **Ladebeleg für opencode.** Der Start belegt das Laden der Hülle nur bei pi (Vorlauf). Bei opencode ist es nur in M4 und M6
     gemessen. Empfänger: Vertrag `start`. Vorschlag: ein Vorlauf wie bei pi, falls opencode 1.19.5 einen Weg ohne Modellaufruf hat;
     das ist nicht gemessen.
   - (b) **Aufruf durch Start und Paket.** Ob „Lauf starten“ oder `werkbank-pruefen` den Befehl ruft, und mit welchem Code ein Befund
     den Start sperrt (A165). Empfänger: Verträge `start` und `paket`. Heute deckt der Start A165 mit `lauf.harness_fehlt`.
   - (c) **opencode unter Windows. Geschlossen (Entscheid des Orchestrators, 16.12.2026):** Abschnitt 8 nennt die Einrichtung in
     der Zeile „opencode 1.19.5, Windows“: Plugin über `OPENCODE_CONFIG_CONTENT`, die URL in der Form `file:///<Laufwerk>:/…` mit
     Prozentkodierung, Prüfung von Gate und Hülle vor jeder Datei (Vertrag `start`, Nachtrag „Gate von opencode unter Windows“).
     Offen bleibt nur die Messung im VM-Block, dass opencode 1.19.5 die Hülle aus dieser URL lädt und ein Wurf den Aufruf sperrt.
     alt: „Abschnitt 8 nennt keine Einrichtung; die Form von `file://` mit einem Windows-Pfad ist nicht gemessen. Empfänger: Paket
     Windows.“
6. **Erster Start unter Windows** (A126): Reicht der Vorstart der MSI, damit `wb-gate.exe` beim ersten Werkzeugaufruf vor
   `timeoutSec` 30 antwortet? (alt: 10) Schließt G2 mit der Messung in der VM. Den Vorstart `WbVorstartGate` (`wb-gate.exe --version` nach
   `InstallFiles`) baut G2 in die MSI; gemessen ist er nicht. alt: ohne diesen Satz.
   Gemessen am 04.12.2026 in der Windows-VM, mit Echtzeitschutz: `WbVorstartGate`, Typ 3154, läuft nach `InstallFiles` (Zeilen 519 und
   631 des Protokolls der Installation). Nach dem Vorstart dauerten fünf Läufe von `wb-gate.exe` 57, 16, 32, 19 und 15 ms. Eine frische
   Kopie ohne Vorstart brauchte 2405, 30, 23, 24 und 79 ms. Der Vorstart spart beim ersten Aufruf 2348 ms; ohne Vorstart liegt der erste
   Aufruf über 2000 ms. Damit genügt der Vorstart für `timeoutSec` 30 und für die Frist der Hülle (hergeleitet aus den Zahlen).
   alt: „gemessen ist er nicht“ ohne diese Messung.
7. **Ausnahme für die Hüllen im Paketvertrag. Geschlossen mit G5 (04.12.2026):** Quellenform `eigen:<pfad>:<sha256>` und Ausnahme
   `!<pfad>` je Datei, nur für die Ziele von `EIGEN_ZIELE` in `rust/paket/bau.py` (Paketvertrag, Abschnitt „Quellenform `eigen:`“).
   alt: „Die heutige Ausnahme `!<ordner>/` verlangt eine Zeile `fremd-ordner:`. Die Hüllen sind eigene Dateien des Projekts. Die Form
   der Ausnahme mit sha256 und Herkunft je Datei legt G5 im Paketvertrag fest (E2).“
8. **Zeilen der Positivliste und AT-4.** Die Zeilen für `werkbank-gate` und `bin/wb-gate.exe` und die neue Zeile AT-4 nach Abschnitt 13
   schreibt G2 in den Paketvertrag. Geschrieben mit G2; offen bleibt nur die Messung in der VM. alt: ohne diesen Satz.
9. **Vorlagen** für Linux und Windows als `daten` und der Schalter der MSI (Vorgabe aus). Schließt G3.
10. **Protokollzeile je Entscheidung (G8).** G8a gilt und ist gebaut (Abschnitt 15). G8b, G8c und G8d sind festgelegt und entstehen
    jetzt, mit dem Kanal aus bis zum Schalter (Entscheid des Orchestrators, 10.12.2026); G8e (Windows) folgt nach dem Pilot. Hooks je
    Stufe der Tür: Abschnitt 13a. Das Push-Tor (A84) gehört nicht zu G9 (Nachtrag aus Abschnitt 13a, hier übernommen). alt: „G8a gilt
    (Abschnitt 15); offen sind G8b und G8c nach dem Pilot. Hooks je Stufe der Tür und Push-Tor (A18, A84) schließt G9.“ Davor:
    „**Protokoll nach dem Pilot:** Meldekanal an den Dienst mit Aufrufer `agent`, nur als Hinweis (E4). Schließt G8.“
    - (a) Geschlossen: Der Schnitt ist angenommen (Entscheid des Orchestrators, 04.12.2026) und am 10.12.2026 nachgezogen: G8a gebaut,
      G8b bis G8d jetzt, G8e nach dem Pilot (Abschnitt 15.5). alt: „Der Schnitt ist angenommen, G8a jetzt, G8b und G8c nach dem Pilot
      (Entscheid des Orchestrators, 04.12.2026). G8a ist gebaut (Abschnitt 15).“ Davor: „Annahme des Schnitts G8a, G8b, G8c und
      Zuordnung der Teile. Empfänger: Orchestrator. Vorschlag: G8a im Pilot, weil er nur das Crate `gate` ändert und A18 eine Zeile je
      Aufruf verlangt; G8b und G8c nach dem Pilot, wie E4.“
    - (b) Kanal im Vertrag `dienst`: **Linux und macOS festgelegt** im Vertrag `dienst`, Abschnitt 22: Unix-Socket `gate.sock` im
      Ordner der Sitzung, im Einschluss am festen Gastpfad `/run/brain/gate.sock`, Annahme als `agent` mit Prüfung der uid, Begrenzung
      je Sitzung mit Zählern für verworfene Zeilen. **Windows offen** (G8e): Vorschlag ist eine Named Pipe je Sitzung nach dem Muster der
      Such-Pipe (Vertrag `dienst`, Abschnitt 22 Punkt 12). Grund für den Aufschub: Unter Windows gibt es heute keinen Sender (E3, A182,
      OPEN 14; alt: „OPEN 13“). Empfänger: Vertrag `dienst` mit dem Vertrag `windows-einschluss`. alt: „Kanal im Vertrag `dienst`: Ort, Form unter Linux
      und Windows, Annahme als `agent`, Begrenzung einer Flut. Empfänger: Vertrag `dienst`. Vorschlag: Unix-Socket an einem festen Ort
      im Einschluss, den der Agent nicht ersetzen kann; Named Pipe mit ACL für den AppContainer; Begrenzung je Sitzung mit Zähler für
      verworfene Zeilen.“
    - (c) Messung am Firmenlaptop: Zeigt copilot den stderr eines erlaubenden Hooks an? Empfänger: Abnahme am Firmenlaptop (A66).
      Vorschlag: mit G-20 messen. Zeigt er ihn an, entfällt im Format `copilot` die Zeile bei `erlaubt`.
    - (d) Wo der Dienst die Hinweise hält: **festgelegt** im Vertrag `dienst`, Abschnitt 22 Punkt 10: nur Zähler je Sitzung im Speicher,
      sichtbar in `Zustand` des Prüfmodus und als eine Zeile auf stderr am Ende der Sitzung; keine Datei, keine Kette. **Offen** bleibt
      die Anzeige in der Oberfläche (Feld der `Sitzungsliste` oder eigene Nachricht); Empfänger: Orchestrator mit den Verträgen der
      Oberfläche und `bruecke`. alt: „Wo der Dienst die Hinweise hält, wenn nicht in der Kette (Zähler im Speicher oder eigene Datei ohne
      Kette). Empfänger: Orchestrator. Vorschlag: nur Zähler je Sitzung, Code und Werkzeugklasse in der Oberfläche; keine Datei, solange
      niemand die einzelnen Zeilen braucht.“
11. **opencode 2.x:** eigene Tabelle, Hülle für die neue Plugin-API und eigene Messung des Einschlusses, nach dem Pilot (E6).
12. **`NUL` als stdout unter Windows.** Ist stdout das Gerät `NUL`, erkennt `wb-gate` das nicht als geschlossen; eine Ablehnung im
    Format copilot endet dann mit rc 0 statt 2 (Abschnitt 6.1). Die Erkennung bräuchte `GetFileType`. Offen gelassen, weil copilot
    ein Rohr liefert (Entscheid des Orchestrators, 04.12.2026).
13. **Name von `such-mcp` bei copilot.** Die feste Vorgabe erlaubt den eigenen Server für copilot erst, wenn der Werkzeugname mit
    echtem copilot gemessen ist; das geht nur am Firmenlaptop (A66). Bis dahin ergibt jeder Name `gate.werkzeug_unbekannt`
    (Probe `copilot-bis-gemessen-abgelehnt` in G-49). Mit der Messung kommt die Form in die Tabelle von Abschnitt 5.2, und die
    Probe kehrt sich um (Entscheid des Orchestrators, 08.12.2026).
14. **Meldekanal für die Hüllen von pi und opencode (G8b). Entschieden** (Entscheid des Orchestrators, 10.12.2026): (c). Bis nach
    dem Pilot meldet keine Hülle; die Hüllen rufen `wb-gate` weiter ohne `--melden` (Abschnitt 9, Pflicht 5). Einziger Sender ist die
    erzeugte Policy von copilot unter Linux (Vertrag `start`, Abschnitt „Meldekanal des Gate“). Grund: Hülle, sha256 und Ladebeleg von
    pi bleiben unberührt, und Weg (a) bleibt später ohne Bruch möglich. alt: „Empfänger: Orchestrator. Wege: (a) je Harness eine
    zweite Hülle mit festem `--melden /run/brain/gate.sock`, eigene sha256 und Zeile im Paket; „Lauf starten“ wählt sie nur mit dem
    Schalter. (b) eine Fassung 3 jeder Hülle, die `--melden /run/brain/gate.sock` nur anhängt, wenn dort ein Socket steht (`lstat`,
    kein Verweis); das ändert Pflicht 5 und die sha256 auch ohne Schalter. (c) keine Meldung von pi und opencode bis nach dem Pilot.
    Empfehlung: (a). […] Bis zum Entscheid gilt (c).“
    Nummer: Dieser Punkt hieß auf seinem Zweig OPEN 13; development vergab OPEN 13 zuerst (Name von `such-mcp` bei copilot).
    alt: „13. **Meldekanal für die Hüllen von pi und opencode (G8b).“
    Prüfbefehl: Mit (c) ist `--melden` bei `pruefen --harness pi` und `--harness opencode` `gate.aufruf` (Abschnitt 2, Fall G-1;
    Entscheid des Vertragsinhabers, 11.12.2026). Wird dieser Punkt neu entschieden, zieht der Prüfbefehl mit: Abschnitt 7a, die
    Wirkprobe (Ziel und Argumente im Kern) und die Fälle G-1, G-55 und G-56.

15. **Stufen der ersten Version (Nachtrag 18.12.2026).** Empfänger: Orchestrator. Die erste Version hat nur die Stufe des festen
    Profils. Offen ist, ob G-42 für diese eine Stufe als Fall mit echtem copilot und Modell-Attrappe gebaut wird, oder ob die
    Messung zu G-20 (13a.9, „Stand für die erste Version unter Linux“) bis zur Tür reicht. Empfehlung: G-42 für die eine Stufe als
    Fall im Bau, sobald copilot auf der Prüfmaschine liegt. Grund: Die Abnahme verlangt je Stufe einen Fall, und eine Stufe gibt es.

<!-- vom Bauvorgang angefuegt -->
> Hinweis: Dieser Text nennt Werkzeuge, die in diesem Klon nicht liegen: `brain` `pi`.
> Sie gehoeren zum Setup der Maschine, aus der dieser Baum stammt; hier fehlen
> sie mit Absicht. Wer sie braucht, schreibt sich seine eigenen.
> *Named here, not shipped here.*
