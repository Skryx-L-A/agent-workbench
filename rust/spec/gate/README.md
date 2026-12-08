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
| E2 | Je eine Hülle für pi und opencode als Ausnahme in Z3 und der Ausschlussliste, nach dem Muster von `lib/pi/dist/bundle/`: je Datei sha256 und Herkunft. Die Hüllen transportieren nur zu `wb-gate` und entscheiden nichts selbst. Sie sind fail-closed bei jedem Fehler, bei einem rc ungleich „erlaubt“ und wenn `wb-gate` hängt (G-21, G-22 Pflicht). Über diese Ausnahme kommt keine weitere JS-Datei ins Paket. |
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
- **Kein Geheimnis, kein Socket, keine Datei außer der Regeldatei (V).** Das Programm liest weder Uhr noch Umgebung für die Entscheidung.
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
| `wb-gate pruefe --format <copilot\|wb> --ereignis <vor\|nach\|start> [--regeln <pfad>]` | Entscheidung über ein Ereignis |
| `wb-gate pruefen --harness copilot --ordner <pfad>` | Prüfbefehl nach A66 (Abschnitt 7) |

- Die Optionen von `pruefe` und `pruefen` stehen in beliebiger Reihenfolge, jede höchstens einmal, jede mit genau einem Wert.
  `--format` und `--ereignis` sind Pflicht; `--regeln` ist frei. Im Format `wb` gibt es nur `--ereignis vor`.
- Jeder andere Aufruf endet mit rc 64, leerem stdout und der Zeile `wb-gate: gate.aufruf` auf stderr. Das Programm liest dann
  weder stdin noch eine Datei. Dazu zählen ein unbekannter Unterbefehl, eine unbekannte Option, ein fehlender Wert,
  `--version` mit weiterem Argument, `--format wb --ereignis nach` und `pruefen --harness pi` oder `--harness opencode` (Fall G-1).
  Den Prüfbefehl für pi und opencode legt G6 fest (OPEN 5).
- **`--ereignis start` und `--ereignis nach` (Pilot, V):** Das Programm liest stdin bis zum Ende, höchstens bis zur Grenze und zur Frist,
  und verwirft es. Es endet immer mit rc 0 und leerem stdout und stderr, auch bei ungültiger Eingabe. Diese Hooks verlangt A65. Im Pilot
  haben sie keine Wirkung; ein Zähler folgt mit dem Meldekanal nach E4.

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
- pi hat keine MCP-Werkzeuge im Pilot (Vertrag `start`, Werkzeugliste von pi 1.6.1).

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
| 6 | sonst: MCP-Werkzeug eines Servers aus `mcp` der Regeln (Abschnitt 5.2) | erlaubt |
| 6a | sonst | `gate.werkzeug_unbekannt` |
| 7 | Klasse `schreiben`: Pfadfeld ist ein nicht leerer Text | `gate.argumente` |
| 8 | Klasse `schreiben`: Pfad liegt unter `cwd` (Abschnitt 5.3) | `gate.pfad_ausserhalb` |
| 9 | Klasse `shell`: Feld `command` ist ein Text | `gate.argumente` |
| 10 | Klasse `shell`: Befehl beginnt mit keinem Eintrag der Sperrliste (Abschnitt 5.4) | `gate.befehl_gesperrt` |
| 11 | sonst | erlaubt |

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
bei opencode `_` (V, hergeleitet; Messung M5, OPEN 2). pi hat keinen Trenner und damit keine MCP-Werkzeuge. Ein MCP-Werkzeug ist
erlaubt. Ob es liest oder schreibt und ob es eine Freigabe braucht, entscheiden Hub und Stelle (A89, A90). Das Gate verdoppelt das
nicht. Ohne Regeldatei ist `mcp` leer, und jedes MCP-Werkzeug wird abgelehnt.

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
| `copilot` | rc 0, stdout leer, stderr leer | rc 0, stdout `{"permissionDecision":"deny","permissionDecisionReason":"<code>: <grund>"}`, stderr `wb-gate: <code>` |
| `copilot`, Fehler (Code mit Art „Fehler“) | – | rc 2, stdout und stderr wie bei „abgelehnt“ |
| `wb` | rc 0, stdout `{"entscheidung":"erlaubt"}`, stderr leer | rc 1, stdout `{"entscheidung":"abgelehnt","code":"<code>","grund":"<grund>"}`, stderr `wb-gate: <code>` |
| `wb`, Fehler | – | rc nach der Tabelle unten, stdout und stderr wie bei „abgelehnt“ |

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
| `gate.frist` | Fehler | `Frist ueberschritten` | 2 | 1 |
| `gate.eingabe` | Fehler | `Eingabe ungueltig` | 2 | 65 |
| `gate.eingabe_gross` | Fehler | `Eingabe zu gross` | 2 | 65 |
| `gate.regeln` | Fehler | `Regeln nicht lesbar` | 2 | 66 |
| `gate.intern` | Fehler | `Interner Fehler` | 2 | 70 |
| `gate.aufruf` | Aufruf | – (nur stderr) | 64 | 64 |

`gate.frist` hat im Format `wb` rc 1, weil die Hülle nur zwischen „erlaubt“ und allem anderen unterscheidet. Codes des Prüfbefehls
stehen in Abschnitt 7.

### 6.3 Frist (V)

- Das Programm entscheidet spätestens 2000 ms nach seinem Start. Die Frist umfasst das Lesen der Regeldatei und von stdin. Danach
  endet es mit `gate.frist`, ohne weiter zu lesen. Dafür hat es auf jeder Plattform einen eigenen Wächter: ein
  Faden schläft bis zum Ende, schreibt dann `gate.frist` und beendet den Prozess, wenn die Entscheidung nicht vorher geschrieben
  wurde (Wahl von G2; ohne `unsafe` und ohne Signal). alt: „Unter Unix nutzt es dafür das Crate `frist`, sonst einen eigenen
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

`wb-gate pruefen --harness copilot --ordner <pfad>` prüft einen Ordner mit Hook-Dateien von copilot, etwa den Policy-Ordner. Er
liest keine Eingabe von stdin.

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

Wo die Einrichtung im Einschluss liegt und wie der Start den Befehl nutzt (A165), legen G4 und G6 fest.

## 8. Einrichtung je Harness und was der Agent nicht ändern kann

Die Einrichtung macht der Starter beim Start, nie ein Agent. Diese Tabelle ist der Rahmen für G4. Pfade, Prüfung und Fälle unter
Linux stehen im Vertrag `start`, Abschnitt „Einrichtung des Gate“ (alt: „Der Vertrag `start` wird mit G4 ergänzt.“).

| Harness | Einrichtung | Was der Agent nicht ändern kann | Messung |
|---|---|---|---|
| copilot, Linux | Hook-Datei aus der Installation im Einschluss an `/etc/github-copilot/policy.d/wb-gate.json`: der Starter liest sie und bindet sie mit `--perms 0644 --ro-bind-data` aus einem Deskriptor (Feld `daten`); das Profil von copilot läuft mit `--uid 0 --gid 0` und endet mit `--remount-ro /` (Entscheid des Orchestrators, 04.12.2026, E3 Linux (a); Vertrag `start`, Abschnitt „Datendateien, Wurzel von copilot und nur lesende Wurzel“; alt: „nur lesend binden“, ohne uid 0); `exec` `/usr/lib/werkbank/werkbank-gate` | Policy-Hooks überstehen `disableAllHooks` und `disabledHooks` (Hersteller-Doku); im Einschluss gehört die Datei uid 0 mit 0644, der Prozess hat keine Fähigkeit und NoNewPrivs; eine zweite Policy, `chmod`, `umount` und ein Remount scheitern (gemessen 04.12.2026); ein Repo-Hook des Agenten kann nur zusätzlich sperren, denn jedes `deny` gewinnt | M1; Messung 04.12.2026 |
| copilot, Windows | keine Einrichtung durch die Werkbank (E3); nur die Vorlage für die IT (Abschnitt 10) | – | M2 |
| pi | Startbefehl um `--no-extensions -e <hülle>` ergänzen; die Hülle liegt nur lesend in der Installation | `--no-extensions` lässt `.pi/extensions` und Einträge in `settings.json` weg; „explicit -e paths still work“ (`pi --help`) | M3 |
| opencode 1.19.5 | Plugin der Hülle über `plugin` in `/etc/opencode/opencode.json`, nur lesend aus der Installation (Feld `daten`); im Lauf mit Hülle fällt `OPENCODE_PURE=1`, `OPENCODE_DISABLE_PROJECT_CONFIG=1` bleibt Pflicht (Entscheid des Orchestrators, 04.12.2026; alt: „Ort und Weg legt M4 fest“) | Vertrag `start`: `OPENCODE_DISABLE_PROJECT_CONFIG=1` nimmt Plugins des Arbeitsordners. Mit `OPENCODE_PURE=1` lädt das Plugin der Hülle nicht (M4). Ohne PURE wirken im Einschluss weder Aktualisierung noch Teilen noch Telemetrie noch npm; npm wartet aber 70 s (G5; gemessen 04.12.2026) | M4; Messung 04.12.2026 |

Aus der Vorgängersitzung kommt nur das Gespräch, nie eine Einstellung (Vertrag `start`). Der Arbeitsordner bleibt aber erhalten.
Darum hängt keine Einrichtung von Dateien im Arbeitsordner ab.

## 9. Hüllen für pi und opencode (E2)

Die Hüllen sind reiner Transport. Sie entscheiden nichts selbst. Je Harness gibt es genau eine Datei. Über die Ausnahme in Z3 kommt
keine JS-Datei ins Paket, die nicht in `EIGEN_ZIELE` steht (Paketvertrag, Abschnitt „Quellenform `eigen:`“). alt: „keine weitere JS-Datei
ins Paket. Pfade, Zeilen der Positivliste, sha256 und Herkunft der beiden Dateien folgen mit G5.“

**Dateien (G5, 04.12.2026).** Herkunft: eigene Dateien des Projekts, pi in Fassung 2, opencode in Fassung 1 (Kopf der Datei).
Fassung 2 der Hülle von pi schreibt die Zeile für den Vorlauf des Starts (Vertrag `start`, „Ladebeleg der Hülle von `pi`“).
alt: „Fassung 1 (Kopf der Datei)“, sha256 von pi `c3b7b75b77cb6b0b690c010aabe3568f79fd6581d8ea912bb84210e14df27262`.
Die sha256 ist gemessen (`shasum -a 256`); maßgeblich ist die Zeile der Positivliste, die der Bau mit der Datei vergleicht (`paket.eigen_sha`).

| Harness | Datei unter `rust/` | Ziel Ubuntu | Ziel Windows | sha256 |
|---|---|---|---|---|
| pi | `huellen/pi/wb-gate.js` | `usr/lib/werkbank/gate/pi/wb-gate.js` | `lib/gate/pi/wb-gate.js` | `e9d86c7326ca113de1a51aff5678b8ef27958ab7511f5792b93cf218ecaec832` |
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
  und `timeoutSec` 30. `exec` ist das Ziel der Zeile `bin:gate:wb-gate` unter der Wurzel der Installation: unter Ubuntu `/`, unter
  Windows `C:\Program Files\agent-workbench\`. Codes `paket.vorlage_programm`, `paket.vorlage_fehlt`, `paket.vorlage_form`; Fälle in
  `paket/test_bau.py`, Klasse `PolicyVorlage`.
- **Inhalt (Linux):**

  ```json
  {"version": 1,
   "hooks": {
    "sessionStart": [{"type": "command", "exec": "/usr/lib/werkbank/werkbank-gate", "args": ["pruefe", "--format", "copilot", "--ereignis", "start"], "timeoutSec": 30}],
    "preToolUse":   [{"type": "command", "exec": "/usr/lib/werkbank/werkbank-gate", "args": ["pruefe", "--format", "copilot", "--ereignis", "vor"], "timeoutSec": 30}],
    "postToolUse":  [{"type": "command", "exec": "/usr/lib/werkbank/werkbank-gate", "args": ["pruefe", "--format", "copilot", "--ereignis", "nach"], "timeoutSec": 30}]}}
  ```

  Die Windows-Fassung nennt `C:\Program Files\agent-workbench\bin\wb-gate.exe`. Sie ist eine eigene Datei, weil die Doku für `exec`
  keine Unterscheidung nach Betriebssystem nennt.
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
| `erwartet` | `rc`, `stdout`, `stderr` byte-genau; oder `stdout_muster` (regulärer Ausdruck); oder `rc_eins_von` |
| `hoechstens_ms` | Wanduhrzeit vom Start bis zum Ende des Programms |
| `zusatz` | Prüfung außerhalb des Programms (nur G-19) |

Die Hüllenfälle G-21 und G-22 haben eine eigene Form: `ereignis` (was der Harness der Hülle gibt), `cwd`, `erwartete_eingabe_des_gate`
(die Zeile, die das Gate auf stdin bekommen muss) und je Probe `gate` (Verhalten einer Attrappe des Gate: `rc` und `stdout`,
`haengt` oder `fehlt`) sowie `erwartet` (`gesperrt`, wahlweise `grund` und `hoechstens_ms`).

**Wo die Fälle laufen.** „Ohne Konto“ heißt: im Bau oder in einer VM, ohne Harness-Konto. Nur G-20 braucht copilot mit Konto, also
den Firmenlaptop (A66).

| Fall | Inhalt | Proben | Soll in Kürze | Lauf |
|---|---|---|---|---|
| G-1 | Fassung und Aufruf | 11 | `--version` rc 0 mit `wb-gate <a.b.c>`; falscher Aufruf rc 64 `gate.aufruf`; `nach` und `start` rc 0 ohne Ausgabe | ohne Konto |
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

## 14. Gemessen und hergeleitet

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

**Hergeleitet** (nicht gemessen):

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
3. **Block `gate` in Vertrag 2 und `regelebenen`** (Feldart verschärfen, Lader, Ort der wirksamen Datei). Schließt G7; bis dahin gilt
   die Regeldatei der Fassung 1 aus Abschnitt 5.4.
4. **Werkzeugtabellen gegen die Pilotfassungen.** copilot 1.0.116 und die Felder von `tool_input` am Firmenlaptop (A66); pi 1.7.0 mit
   G5. Schließen G5 und die Abnahme am Firmenlaptop.
5. **Prüfbefehl für pi und opencode** (A165): was `pruefen --harness pi` und `--harness opencode` prüfen. Schließt G6.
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
10. **Protokoll nach dem Pilot:** Meldekanal an den Dienst mit Aufrufer `agent`, nur als Hinweis (E4). Schließt G8. Hooks je Stufe der
    Tür und Push-Tor (A18, A84) schließt G9.
11. **opencode 2.x:** eigene Tabelle, Hülle für die neue Plugin-API und eigene Messung des Einschlusses, nach dem Pilot (E6).
12. **`NUL` als stdout unter Windows.** Ist stdout das Gerät `NUL`, erkennt `wb-gate` das nicht als geschlossen; eine Ablehnung im
    Format copilot endet dann mit rc 0 statt 2 (Abschnitt 6.1). Die Erkennung bräuchte `GetFileType`. Offen gelassen, weil copilot
    ein Rohr liefert (Entscheid des Orchestrators, 04.12.2026).

<!-- vom Bauvorgang angefuegt -->
> Hinweis: Dieser Text nennt Werkzeuge, die in diesem Klon nicht liegen: `pi`.
> Sie gehoeren zum Setup der Maschine, aus der dieser Baum stammt; hier fehlen
> sie mit Absicht. Wer sie braucht, schreibt sich seine eigenen.
> *Named here, not shipped here.*
