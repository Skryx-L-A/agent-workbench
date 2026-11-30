# Prüfmittel des Vertrags `bruecke` unter Windows (Abschnitt 17)

Stand 30.11.2026. Dieser Ordner macht den Windows-Lauf der Außenfälle von `bruecke` aus dem Repo wiederholbar. Er ergänzt
Abschnitt 17 des Vertrags (`rust/spec/VERTRAEGE.md`), vor allem Punkt 9 (Prüfmittel). Er folgt den Prüfmitteln des Dienstes unter
`rust/spec/dienst/windows/` und nutzt deren gemeinsamen Teil `winpaket.py` und `win_anpassung.py`.

Die Quellen bleiben unverändert: Prüfclient, Läufer, Referenzen, Einstellungen, Fälle und Erwartungen unter
`rust/crates/bruecke/tests/aussen/`. In den Kopien der Fälle steht jeder `arbeitsordner` (Körper von `POST /starten`) in
Windows-Form (`rust/spec/dienst/windows/pfadform.py`, Vertrag `dienst` Abschnitt 21 Punkt 18); die Erwartungen nennen keinen
Ordner und bleiben Byte für Byte gleich.

## Dateien

| Datei | Inhalt |
|---|---|
| `paket.py` | Paketbauer. `python3 -I -B paket.py <ziel>` legt das Paket an; `--pruefe` wendet alle Ersetzungen nur im Speicher an und prüft die Liste |
| `nicht_anwendbar.json` | die Fälle, die unter Windows nicht anwendbar sind, je mit Grund und Stelle im Vertrag; Stand 29.11.2026: keiner |
| `lauf.ps1` | Aufruf des Läufers unter Windows (PowerShell) |

## Ablauf

1. `python3 -I -B rust/spec/bruecke/windows/paket.py <ziel>`. Der Bauer bricht mit Exit 1 ab, wenn eine Ersetzung nicht genau
   so oft passt wie angegeben.
2. Den Ordner `<ziel>`, `wb-bruecke.exe` und einen Prüfbau von `wb-dienst.exe` (Feature `pruefbau`) auf die
   Windows-Prüfmaschine kopieren. Die Gegenseite ist unter Windows das echte `wb-dienst.exe` statt der Python-Referenz, die
   eine Unix-PTY braucht (Punkt 9).
3. `powershell -File <ziel>\lauf.ps1 -Bin <wb-bruecke.exe> -Dienst <wb-dienst.exe> -Python <python.exe> -Aus <ordner>`.

Der Windows-Prüfclient nimmt `AF_UNIX` über `ctypes`, die Modi als Zugriffslisten, `CTRL_BREAK_EVENT` statt SIGTERM,
`netstat -ano` statt `lsof` für die hörenden Adressen (mit Positivkontrolle), Pfade der Startdateien mit `/` am Anfang und
`laufkind.exe` (eine Kopie von `wb-dienst.exe`) statt des Skripts mit `exec`. Der Windows-Läufer ist derselbe wie beim Dienst
(`winpaket.laeufer_windows`, Vorsilbe `BR_`): Er zählt die Fälle aus `nicht_anwendbar.json` getrennt und nie als grün.

Seit dem 29.11.2026 tragen die Erwartungen von `br_deflate_an`, `br_eingabe`, `br_strom_eingabe` und `br_strom_zwei` die Nachrichten
`Schutzstand` und `Fristen` vor `Startwahl` (Vertrag, Abschnitt 18). Unter Linux vergleicht `rust/crates/bruecke/tests/aussen.rs` jeden
Fall mit der Referenz und mit dem echten `wb-dienst` als Gegenseite. Unter Windows ist das Ergebnis mit den neuen Erwartungen nicht
gemessen.

Selbsttest und Gegenproben des Läufers: `python3 -I -B rust/spec/dienst/windows/selbsttest.py` prüft beide Läufer
(Tabelle in `rust/spec/dienst/windows/README.md`).
