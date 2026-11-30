# Prüfmittel des Vertrags `dienst` unter Windows (Abschnitt 21d)

Stand 29.11.2026. Dieser Ordner macht den Windows-Lauf der Außenfälle von `dienst` aus dem Repo wiederholbar. Er ergänzt
Abschnitt 21 des Vertrags (`rust/spec/VERTRAEGE.md`), vor allem Punkt 13 (Prüfmittel) und den Nachtrag 21d (Systeme der Fälle).

Die Quellen bleiben unverändert: der Prüfclient, der Läufer, der Decoder und die Einstellungen unter
`rust/crates/dienst/tests/werkzeug/`, die Fälle unter `tests/faelle/` und die Erwartungen unter `tests/erwartet/`. Sie sind
Kopien eines Vertragspakets und teils gehasht. Die Windows-Kopien entstehen beim Bau des Pakets durch feste Ersetzungen.

## Dateien

| Datei | Inhalt |
|---|---|
| `paket.py` | Paketbauer. `python3 -I -B paket.py <ziel>` legt das Paket an; `--pruefe` wendet alle Ersetzungen nur im Speicher an und prüft die Liste |
| `winpaket.py` | gemeinsamer Teil der Paketbauer von `dienst` und `bruecke`: Ersetzungen mit fester Trefferzahl, Windows-Kopie des Läufers |
| `win_anpassung.py` | Windows-Teile des Prüfclients: `AF_UNIX` über `ctypes`, Modi als Zugriffslisten, `lebt`, `netstat`, Pfade der Startdatei |
| `nicht_anwendbar.json` | sieben Fälle, die unter Windows nicht anwendbar sind, je mit Grund und Stelle im Vertrag; drei davon DI-L5 nach Projektentscheid 29.11.2026 |
| `lauf.ps1` | Aufruf des Läufers unter Windows (PowerShell) |
| `selbsttest.py` | Selbsttest der beiden Windows-Läufer ohne Windows, mit Gegenproben |

## Ablauf

1. Auf einem beliebigen Rechner mit Python 3.9 oder neuer: `python3 -I -B rust/spec/dienst/windows/paket.py <ziel>`.
   Der Bauer bricht mit Exit 1 ab, wenn eine Ersetzung nicht genau so oft passt wie angegeben. Ein geänderter Prüfclient
   macht den Bau also rot, statt still eine Windows-Kopie ohne einen Schritt zu liefern.
2. Den Ordner `<ziel>` und einen Prüfbau von `wb-dienst.exe` (Feature `pruefbau`, Ziel `x86_64-pc-windows-gnu`) auf die
   Windows-Prüfmaschine kopieren. Dort braucht es CPython 3.12 oder neuer ohne Fremdpakete und den Ordner `C:\usr` für den
   Fall `di8_umgebung_cwd` (Abschnitt 21 Punkt 13).
3. `powershell -File <ziel>\lauf.ps1 -Bin <wb-dienst.exe> -Python <python.exe> -Aus <ordner>`. Optional `-Nur <präfixe>`
   oder Fallnamen am Ende. Mit `-Aus` legt der Läufer die Ausgabe jedes Falls in `<ordner>` ab, die Namen der roten Fälle in
   `<ordner>-rot.txt` und die der nicht anwendbaren in `<ordner>-na.txt`.

Das Paket enthält:

| Pfad im Paket | Herkunft |
|---|---|
| `pruefclient_win.py` | `tests/werkzeug/pruefclient.py` mit den Ersetzungen aus `paket.py` |
| `test_aussen_win.py` | `tests/werkzeug/test_aussen.py` mit den Ersetzungen aus `winpaket.laeufer_windows` |
| `aussentests/faelle/`, `aussentests/erwartet/` | Byte für Byte `tests/faelle/` und `tests/erwartet/` |
| `referenz/`, `einstellungen/` | Byte für Byte aus `tests/werkzeug/` |
| `win_anpassung.py`, `nicht_anwendbar.json`, `lauf.ps1` | aus diesem Ordner |

## Was der Windows-Läufer anders macht

- Er beendet den Prozessbaum des Prüfclients mit `taskkill /T /F` statt die Prozessgruppe mit Signalen.
- Er startet den Prüfclient mit `CREATE_NEW_PROCESS_GROUP`.
- Er liest `nicht_anwendbar.json` neben sich. Ein Fall dieser Liste startet nicht. Der Läufer schreibt für ihn eine Zeile
  `NA   <fall>: <grund>` und zählt ihn getrennt. Die Zusammenfassung lautet
  `<g> gruen, <r> rot, <n> nicht anwendbar von <alle>`. Ein nicht anwendbarer Fall zählt nie als grün und nie als rot.
- Nennt die Liste einen Namen, der kein Fall des Satzes ist, oder fehlt ein Grund, endet der Läufer mit Exit 2, ohne einen
  Fall zu starten.
- Der Vergleich mit den Erwartungen ist der des Läufers unter Unix, Zeile für Zeile übernommen.

## Was der Windows-Prüfclient anders macht

Die Punkte stehen in Abschnitt 21 Punkt 13 und in Abschnitt 21b. Dazu kommen seit dem 26.11.2026:

- Die Platzhalter `@bestand`, `@gespraeche` und `@firmenvorgabe` bekommen Pfade in der Form der Startdatei.
- DI-L11: Das eigene Konto ist `DOMAIN\name` aus der Umgebung, das System `windows`. Windows hat keine uid. Ein Fall, der den
  Platzhalter `@uid` erwartet, bleibt darum unter Windows rot; das ist ein Befund, keine Ausnahme der Liste.
- DI-L5: Der Bestand nennt Pfade in der Form der Startdatei; sein Modus ist der der Zugriffsliste.
- DI-L3: Den Modus von `lauf.gespraeche`, den der Fall gesetzt hat, nimmt der Schritt `GespraechAnlegen` aus dem Fall, weil
  `st_mode` unter Windows keinen Unix-Modus trägt.

## Selbsttest und Gegenprobe

`python3 -I -B rust/spec/dienst/windows/selbsttest.py` läuft auf jedem System. Er baut die Windows-Läufer von `dienst` und
`bruecke`, lädt sie als Modul und ersetzt den Start des Prüfclients durch eine Attrappe. Ein Satz aus drei Fällen
(grün, rot, nicht anwendbar) prüft die Zusammenfassung, den Exitcode, die Dateien der roten und der nicht anwendbaren Fälle
und dass der Fall der Liste nie startet. Eine Liste mit unbekanntem Namen muss Exit 2 geben.

Gegenproben: fünf Mutanten des Läufertextes, je für `dienst` und `bruecke`. Jeder muss mindestens eine Prüfung rot machen.

| Mutant | rote Prüfung (gemessen 29.11.2026) |
|---|---|
| nicht anwendbar zählt als grün | `2 gruen, 1 rot, 1 nicht anwendbar von 3` statt `1 gruen, …` |
| der Fall der Liste läuft doch | der Fall der Liste wurde gestartet |
| die Liste wird nicht gelesen | `2 gruen, 1 rot, 0 nicht anwendbar von 3` |
| ein unbekannter Name in der Liste gilt | Exitcode 1 statt 2, drei Fälle gestartet |
| der Fall der Liste zählt als rot | `0 gruen, 2 rot, 1 nicht anwendbar von 3` |

## Grenzen

- Unter Windows gibt es kein `lsof`. `netstat` zeigt keinen `AF_UNIX`-Socket; die Positivkontrolle entfällt (Punkt 13).
- Die Läufe der Tests unter `rust/crates/dienst/tests/*.rs` bleiben unter `cfg(unix)`. Unter Windows laufen nur die
  Außenfälle aus diesem Paket.
- Der Paketbauer prüft die Ersetzungen, nicht ihre Wirkung unter Windows. Die Wirkung zeigt erst ein Lauf in der
  Windows-Prüfmaschine; dessen Ergebnis steht in Abschnitt 21d des Vertrags.

## Fälle des Starters (Abschnitt 21a Punkte 5 und 9)

Die Fälle des Starters sind Einheitstests des Prüfbaus in `rust/crates/dienst/src/sys/windows.rs` (Modul `dienst_tests`), keine
Außenfälle. So laufen sie auf der Windows-Prüfmaschine:

1. Auf dem Bauhost: `cargo build --release --target x86_64-pc-windows-gnu -p dienst --features dienst/pruefbau` und
   `cargo test --release --no-run --target x86_64-pc-windows-gnu -p dienst --lib --features dienst/pruefbau`.
2. Das Testprogramm (`target/x86_64-pc-windows-gnu/release/deps/dienst-<hash>.exe`) und `wb-dienst.exe` in denselben Ordner kopieren.
   Die Fälle starten jedes Kind über diesen `wb-dienst.exe` als Starter.
3. `dienst-<hash>.exe sys::windows`. Die Tests mit Kindern laufen über eine gemeinsame Sperre nacheinander. Die Fälle legen ein
   AppContainer-Profil an und löschen es am Ende wieder.

Schalter über die Umgebung des Testprogramms:

| Variable | Wirkung |
|---|---|
| `WB_S2_FAELLE` | nur diese Fälle, durch `,` getrennt (Namen wie `PlattformEndet`); ein unbekannter Name lässt alle aus |
| `WB_S2_LAEUFE` | danach so viele Läufe der Fälle mit Zeugen im Wechsel (Abnahme: 50 allein und 50 unter Last) |
| `WB_S2_GEGENPROBE` | eine Gegenprobe des Starters: `ohne_pruefung`, `fortsetzen_vor_ok` oder `ohne_jobwarten`; der Fall muss rot werden |
| `WB_S2_DIREKT` | Diagnose: der Agent startet den Zeugen direkt mit `cmd /c` (im AppContainer gemessen rot: „Access is denied.“) |
