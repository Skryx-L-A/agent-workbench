# Prüfmittel des Vertrags `dienst` unter Windows (Abschnitt 21d)

Stand 09.12.2026. Dieser Ordner macht den Windows-Lauf der Außenfälle von `dienst` aus dem Repo wiederholbar. Er ergänzt
Abschnitt 21 des Vertrags (`rust/spec/VERTRAEGE.md`), vor allem Punkt 13 (Prüfmittel) und den Nachtrag 21d (Systeme der Fälle).

Die Quellen bleiben unverändert: der Prüfclient, der Läufer, der Decoder und die Einstellungen unter
`rust/crates/dienst/tests/werkzeug/`, die Fälle unter `tests/faelle/` und die Erwartungen unter `tests/erwartet/`. Sie sind
Kopien eines Vertragspakets und teils gehasht. Die Windows-Kopien entstehen beim Bau des Pakets durch feste Ersetzungen.

## Dateien

| Datei | Inhalt |
|---|---|
| `paket.py` | Paketbauer. `python3 -I -B paket.py <ziel>` legt das Paket an; `--pruefe` wendet alle Ersetzungen nur im Speicher an und prüft die Liste |
| `winpaket.py` | gemeinsamer Teil der Paketbauer von `dienst` und `bruecke`: Ersetzungen mit fester Trefferzahl, Windows-Kopie des Läufers |
| `win_anpassung.py` | Windows-Teile des Prüfclients: `AF_UNIX` über `ctypes` (`connect`, `bind`), Modi als Zugriffslisten, `lebt`, `netstat`, Pfade der Startdatei, das eigene Konto aus dem Token, der lokale Weg über die Named Pipe, `lauf.stelle` in der Windows-Form |
| `nicht_anwendbar.json` | sieben Fälle, die unter Windows nicht anwendbar sind, je mit Grund und Stelle im Vertrag; drei davon DI-L5 nach Projektentscheid 29.11.2026. Die zwei Fälle DI1a sind seit dem Nachtrag 10.12.2026 anwendbar (`win_anpassung.chmod` gibt einem Modus mit Schreibbit für andere `Users (M)`) |
| `lauf.ps1` | Aufruf des Läufers unter Windows (PowerShell) |
| `selbsttest.py` | Selbsttest der beiden Windows-Läufer ohne Windows, mit Gegenproben |
| `pfadform.py` | Arbeitsordner in Windows-Form für die Kopien der Fälle und Erwartungen (Abschnitt 21 Punkt 18); auch für `bruecke` |
| `selbsttest_pfadform.py` | Selbsttest von `pfadform.py` ohne Windows, mit Gegenproben |
| `werform.py` | die Antwort `wer` der Betrachter in Windows-Form für die Kopien der Erwartungen (`uid: null`, `sid: "@sid"`) |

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
   Den Wegwerf-Ordner (`-Tmp`, Vorgabe `C:\t`) versieht der Läufer mit einer geschützten Liste: Administratoren, SYSTEM und
   das eigene Konto mit vollem Zugriff, nichts geerbt. Sonst erbt er vom Laufwerk für Authenticated Users das Recht zu ändern,
   und die Prüfung der Startdatei (DI1a) stuft den Elternordner als unsicher ein. Scheitert `icacls`, endet der Läufer mit 2.

Das Paket enthält:

| Pfad im Paket | Herkunft |
|---|---|
| `pruefclient_win.py` | `tests/werkzeug/pruefclient.py` mit den Ersetzungen aus `paket.py` |
| `test_aussen_win.py` | `tests/werkzeug/test_aussen.py` mit den Ersetzungen aus `winpaket.laeufer_windows` |
| `aussentests/faelle/`, `aussentests/erwartet/` | `tests/faelle/` und `tests/erwartet/`, jeder Arbeitsordner in Windows-Form (`pfadform.py`), jeder Block `wer` in Windows-Form (`werform.py`); jede andere Datei Byte für Byte |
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

- Die Platzhalter `@bestand`, `@gespraeche`, `@firmenvorgabe` und `@protokoll` bekommen Pfade in der Form der Startdatei.
  `@protokoll` ist der Ordner von `lauf.protokoll` (Vertrag `dienst`, DI-P3 Punkt 1). Der Prüfclient legt ihn mit `chmod` 0700 an; unter Windows ist das
  eine geschützte Zugriffsliste ohne Vererbung von oben mit genau zwei Einträgen, der Person und `SYSTEM`, beide voll (`win_anpassung.chmod`).
  Der Ort im Paket steht im Paketvertrag, Abschnitt „Protokoll des Kern-Dienstes unter Windows“. alt: „Die Platzhalter `@bestand`, `@gespraeche` und `@firmenvorgabe` bekommen Pfade in der Form der Startdatei.“
- DI-L11: Das eigene Konto kommt aus dem eigenen Token (`win_anpassung.eigenes_konto`: `OpenProcessToken`, `GetTokenInformation` mit
  `TokenUser`, `ConvertSidToStringSidW`, `LookupAccountSidW`), so wie der Dienst es bildet (`konto_name` in `rust/crates/dienst/src/sys/windows.rs`):
  Name `DOMAIN\name` und SID im Text `S-1-5-…`. Die Umgebung (`USERDOMAIN`, `USERNAME`) gilt nicht: In einer ssh-Sitzung ist `USERDOMAIN` der Name
  `WORKGROUP`, der Dienst nennt den Rechner. Das System ist `windows`. Windows hat keine uid: Der Dienst meldet `uid: null` und `sid: <SID>`.
  Die Kopien der Erwartungen sagen darum in jedem Block `wer` (13 Blöcke in 5 Erwartungen) `uid: null` und `sid: "@sid"` statt `uid: "@uid"` und
  `sid: null` (`werform.py`). Der Prüfclient setzt `@sid` nur, wenn die SID der Antwort gleich der SID des eigenen Tokens ist
  (`win_anpassung.wer_ersetzen`), ebenso `@konto` und `@system`; eine uid bekommt nie einen Platzhalter. Die Prüfung bleibt so streng wie unter Unix:
  `uid` muss `null` sein, `sid` muss die eigene sein. Eine fremde SID oder eine uid macht den Fall rot.
  alt: „Das eigene Konto ist `DOMAIN\name` aus der Umgebung, das System `windows`. Windows hat keine uid. Ein Fall, der den Platzhalter `@uid`
  erwartet, bleibt darum unter Windows rot; das ist ein Befund, keine Ausnahme der Liste.“ (die Umgebung gab in der ssh-Sitzung der VM
  `WORKGROUP\messung` statt `the maintainers-WIN11\messung`; Lauf 09.12.2026)
- `SystemRoot` (Vertrag `dienst`, Abschnitt 21g): Der Prüfclient setzt `SystemRoot` in `lauf.env` und `kind.env` (`win_anpassung.systemroot_setzen`),
  und das Kind meldet es. Die Erwartung der Windows-Kopie nennt es darum auch: `win_anpassung.erwartung_systemroot` nimmt in jede Zeile `ENV={…}`
  den Eintrag `"SystemRoot"` mit dem Wert des Systems auf (dieselbe Quelle wie `systemroot_setzen`, Schlüssel sortiert wie beim Kind) und erhöht
  jede Zeile `ANZAHL=<n>` um eins. Das betrifft genau 16 Erwartungen (14 mit `ENV=`, 2 mit `ANZAHL=`). Die Prüfung bleibt streng: Ein anderer Wert,
  ein anderer Name oder ein fehlender Eintrag macht den Fall rot. Der Selbsttest prüft die Abbildung mit Gegenproben und die Liste der 16 Fälle.
- `UnixSocket.bind` (`win_anpassung.py`): `ws2_32.bind` mit `SOCKADDR_UN` wie `connect`, Fehler über `_fehler` (die Adresse belegt ist
  `OSError` mit Code 10048). Die Fälle `di12_laufzeit_socketordner_verwaist` und `di12_nummer_laufzeit_belegt` binden und schließen
  einen Socket in einem Ordner vor dem Start; die Datei bleibt, niemand hört zu.
- `win_anpassung.chmod`: Scheitert `icacls`, trägt die Meldung den Exitcode, `stdout` und `stderr` (der Grund steht auf `stderr`, auf `stdout`
  nur die Zahl der Dateien). `chmod` bleibt fail closed; es gibt keine Wiederholung und keine Ausnahme.
- DI-L5: Der Bestand nennt Pfade in der Form der Startdatei; sein Modus ist der der Zugriffsliste.
- DI-L3: Den Modus von `lauf.gespraeche`, den der Fall gesetzt hat, nimmt der Schritt `GespraechAnlegen` aus dem Fall, weil
  `st_mode` unter Windows keinen Unix-Modus trägt.

Dazu kommen seit dem 05.12.2026 drei Teile. Ohne Windows prüft sie nur der Selbsttest (mit einer Attrappe für `ctypes`); ausgeführt
werden sie erst in der Windows-VM:

- Der lokale Weg (DI-L11, Schritt `Verbinden` mit `weg: lokal`) ist unter Windows die Named Pipe `\\.\pipe\<kanal>`, nicht die Datei
  `<ordner>/<kanal>.sock`. `lokal_verbinden` öffnet die Pipe und gibt das nahe Ende eines `socket.socketpair()` zurück, dessen fernes
  Ende ein Thread (`pumpe`) mit der Pipe verbindet; der Prüfclient liest, schreibt und wählt darum wie bei einem Socket. Eine Pipe
  kennt kein Halbschließen: `shutdown(SHUT_WR)` beendet die Pipe ganz. Eine fehlende Pipe heißt `FileNotFoundError`, eine volle
  `ConnectionRefusedError`, damit der Prüfclient bis zur Frist wiederholt wie beim Socket. `lokal_entfernt` fragt mit
  `WaitNamedPipeW`, ob die Pipe nach dem Ende des Dienstes weg ist (bis 3 s), statt die Datei zu suchen.
- Ein Pipe-Name gilt unter Windows für den ganzen Rechner, der Socket nur im Ordner des Falls. Darum ersetzt der Prüfclient
  `lokal.kanal` in der Startdatei durch einen Namen aus dem ersten Zeichen und seiner Prozessnummer (`lokal_setzen`, `lokal_name`),
  und Verbinden, Belegen und Entfernen fragen nach diesem Namen. So stören sich parallele Bahnen nicht. Ein Name, den der Dienst
  ablehnen muss (Fälle `dil11_lokal_gross` und `dil11_lokal_gleich`), bleibt, wie der Fall ihn schreibt. Die Falldateien bleiben gleich.
- Der Fall `dil11_lokal_belegt` legt die Datei `fenster.sock` an. Sie hält unter Windows die Pipe nicht, darum hält der Prüfclient
  die Pipe selbst: `lokal_belegen` legt vor dem Start die erste Instanz desselben Namens an (`FILE_FLAG_FIRST_PIPE_INSTANCE`), der
  Dienst findet sie belegt und endet mit Exit 3. `lokal_freigeben` schließt sie nach der Messung des Endes. Ein Fall ohne den Eintrag
  `<kanal>.sock` hält nichts.
- `lauf.stelle` steht in den Fällen in der Unix-Form (`ordner`, `erwartet.uid`). Unter Windows liest der Dienst nur
  `{"erwartet": {"sid": <SID>}}` mit der SID eines virtuellen Dienstkontos (Vertrag `stelle`, Abschnitt 16.11). Die Startdatei der
  Windows-Kopie bekommt darum die SID von `NT SERVICE\wb-stelle` (`win_anpassung.dienst_sid`, die Regel von `RtlCreateServiceSid`,
  derselbe Wert wie `peerkanal::Sid::dienst`); jede andere Form von `lauf.stelle` bleibt, wie der Fall sie schreibt. Die Fälle selbst
  bleiben Byte für Byte gleich. Der Selbsttest prüft die Berechnung gegen zwei bekannte Antworten von `peerkanal`.
- `lauf.gespraeche` (Vertrag `dienst`, Nachtrag 10.12.2026 Punkt 3 und 7): Der Dienst nimmt unter Windows nur F1
  (`<LocalAppData>\agent-workbench\gespraeche`, Profil aus `SHGetKnownFolderPath`, nicht aus `USERPROFILE`). `win_anpassung.gespraeche_nach_f1`
  verschiebt `<base>/gespraeche` vor dem Start nach F1, lässt an der alten Stelle eine Junction und setzt `lauf.laufkonfig` mit einer
  `lauf.json` im base-Ordner. Eine Sperrdatei `gespraeche.sperre` neben F1 trennt parallele Bahnen. F1 entfernt der Prüfclient nur, wenn
  seine Marke `gespraeche.wb-pruefclient` daneben liegt; ohne Marke endet der Fall mit „gehoert nicht dem Pruefclient“. Steht in
  `agent-workbench` etwas anderes als F1, Sperre und Marke, endet der Fall vor jeder Änderung. Das Paket läuft darum nur in einem Konto
  ohne installiertes Produkt. Der Selbsttest prüft den Zweig von `start_fuer_windows` und die Regel der Marke.

## Arbeitsordner in Windows-Form (Abschnitt 21 Punkt 18)

Unter Windows ist `arbeitsordner` ein Windows-Pfad; ein POSIX-Pfad ist `start.ordner_ungueltig`. Die Fälle im Repo nennen
POSIX-Pfade und bleiben Byte für Byte gleich. `pfadform.py` setzt in den Kopien des Pakets die Windows-Form desselben Ordners
ein, damit jeder Fall unter Windows dasselbe prüft:

- `/a/b` wird `C:\a\b`. Ein relativer Text behält seine Form mit `\` statt `/` (`relativ/x` wird `relativ\x`), der leere
  Text bleibt leer. Ein Text über 1022 Byte verliert die zwei Byte nach dem ersten `/`; so behalten die Fälle an der Grenze von
  1024 Byte ihre Byte-Zahl (`di12_starten_stufen_gueltig`, `di12_starten_stufe_11_ordner_ungueltig`, `di12_starten_groesste`).
- Im Fall: jeder Text unter `arbeitsordner` (Ereignis `Starten`, Bestand vor dem Start) und `ordner` der Sitzungen des Bestands.
- In der Erwartung: dieselben Texte, `ordner` der Sitzungen in den Nachrichten und im Bestand am Ende, und die Zeile
  `START=<Startdatei>` des festen Kindes in den Bildern (`zeilen`) und in den Zeilen des Trägers (`traeger_zeilen`). Der Bauer
  liest die Startdatei aus der Zeile, setzt den Ordner ein und bricht die Zeile bei der Breite des Bildes neu um. Hat das Bild
  gerollt, ergänzt er den verdeckten Anfang aus dem Ordner des Falls. Der Cursor folgt, im Bild und im Zustand des Kerns
  (`antwort.kern.sitzungen[].cursor`).
- Der Fall `di12_starten_ordner_fremde_form` nennt den Ordner im Repo als Windows-Pfad (`C:\…`, `D:\…`); unter Linux und macOS
  ist das `start.ordner_ungueltig`. Das Paket setzt dafür die POSIX-Form ein, unter Windows ebenso ungültig.

Jede Abbildung prüft sich selbst: Das alte Bild muss aus demselben Modell wieder entstehen, und kein POSIX-Ordner eines Starts
bleibt in der Erwartung. Sonst endet der Bauer mit Exit 1. `--pruefe` nennt die Zahl der geänderten Fälle, Erwartungen, Werte
und Bilder. `python3 -I -B rust/spec/dienst/windows/selbsttest_pfadform.py` prüft die Abbildung mit zehn Gegenproben; jede muss
eine Prüfung rot machen.

Zwei Stellen außerhalb des Pakets hängen an der Windows-Form. (1) `projekt` in der Sitzungsliste und im Bestand ist unter Windows
der Teil nach dem letzten `\` oder `/` (DI-L5 Punkt 1, `projekt_von` in `rust/crates/dienst/src/sys/windows.rs`); die Erwartungen
nennen `pröjekt` und bleiben so. (2) Die Windows-Regel des Vertrags `windows-einschluss` lehnt wie Vertrag 1 die C1-Steuerzeichen
(U+0080 bis U+009F) ab; davon hängt der Teilfall `/a` mit U+0080 in `di12_starten_stufe_11_ordner_ungueltig` ab.

## Selbsttest und Gegenprobe

`python3 -I -B rust/spec/dienst/windows/selbsttest.py` läuft auf jedem System. Er baut die Windows-Läufer von `dienst` und
`bruecke`, lädt sie als Modul und ersetzt den Start des Prüfclients durch eine Attrappe. Ein Satz aus drei Fällen
(grün, rot, nicht anwendbar) prüft die Zusammenfassung, den Exitcode, die Dateien der roten und der nicht anwendbaren Fälle
und dass der Fall der Liste nie startet. Eine Liste mit unbekanntem Namen muss Exit 2 geben.

Dazu prüft er, jeweils auf einer Attrappe für `ctypes.WinDLL`, die mit echtem Speicher arbeitet, mit Gegenproben (jeder Mutant muss eine Prüfung
rot machen): `UnixSocket.bind` (Adresse, Aufruf, Fehlerabbildung, zu langer Pfad), das Konto aus dem Token (Name mit Domäne, SID, Klasse
`TokenUser`, Token geschlossen, SID-Text freigegeben, Fehler jedes Aufrufs, Umgebung ohne Wirkung), `wer_ersetzen` und die Abbildung der
Erwartungen in `werform.py` (13 Blöcke in 5 Erwartungen, jede unbekannte Form ist `Passt`, die Dateien im Repo bleiben unverändert). Zuerst die
Gegenproben der Läufer:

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

1. Auf dem Bauhost mit `cargo-xwin` für msvc und statischer C-Laufzeit:
   `RUSTFLAGS="-C target-feature=+crt-static" cargo xwin build --release --target x86_64-pc-windows-msvc -p dienst --features dienst/pruefbau` und
   `RUSTFLAGS="-C target-feature=+crt-static" cargo xwin test --release --no-run --target x86_64-pc-windows-msvc -p dienst --lib --features dienst/pruefbau`.
2. Das Testprogramm (`target/x86_64-pc-windows-msvc/release/deps/dienst-<hash>.exe`) und `wb-dienst.exe` in denselben Ordner kopieren.
   Die Fälle starten jedes Kind über diesen `wb-dienst.exe` als Starter.
3. `dienst-<hash>.exe sys::windows`. Die Tests mit Kindern laufen über eine gemeinsame Sperre nacheinander. Die Fälle legen ein
   AppContainer-Profil an und löschen es am Ende wieder.

**Nachtrag 18.12.2026 (Entscheid des Orchestrators): Testbau unter Windows.** Testprogramme für Windows werden mit `cargo-xwin` für
`x86_64-pc-windows-msvc` und `RUSTFLAGS="-C target-feature=+crt-static"` gebaut. Die statische C-Laufzeit braucht kein MSI: Ohne sie
endet ein Testprogramm in einem Klon ohne MSI mit 0xC0000135, weil `VCRUNTIME140.dll` fehlt. Mit `x86_64-pc-windows-gnu` wird nur
`modellweg` gebaut, samt seinen Tests (Vertrag `paket`, Absatz „Ziel je Programm“). Ein Testlauf anderer Crates mit gnu ist kein
unterstützter Weg: Er kann Programme mit kaputtem Load Config Directory erzeugen (RVA `0xC0000000`, Größe 0), die der Lader mit Fehler 193
ablehnt. Gemessen am 18.12.2026 (GNU ld 2.47, Debug-Bau): 17 von 41 Testprogrammen von `plattform` und `lauf` hatten diese Form, vor
und nach dem Merkmal `ladeconfig`; Grund ist die Merkmalsvereinigung von Cargo, weil `modellweg` über `lauf` und `modellwahl` in ihrem
Graphen liegt. Das Symbol `_load_config_used` steht seit diesem Tag nur mit dem Merkmal `ladeconfig` von `winsys` im Programm, und
`modellweg` hält es für gnu mit `-Wl,--undefined=_load_config_used` fest: Seine Programme und Tests tragen keinen Eintrag mit
`0xC0000000` (Vertrag `modellweg`, Abschnitt 17a.10, „Ladekonfiguration unter gnu“). Ein Testprogramm, das nicht startet, ist rot und wird nie still übersprungen.
alt: „1. Auf dem Bauhost: `cargo build --release --target x86_64-pc-windows-gnu -p dienst --features dienst/pruefbau` und
`cargo test --release --no-run --target x86_64-pc-windows-gnu -p dienst --lib --features dienst/pruefbau`. 2. Das Testprogramm
(`target/x86_64-pc-windows-gnu/release/deps/dienst-<hash>.exe`) …“

Schalter über die Umgebung des Testprogramms:

| Variable | Wirkung |
|---|---|
| `WB_S2_FAELLE` | nur diese Fälle, durch `,` getrennt (Namen wie `PlattformEndet`); ein unbekannter Name lässt alle aus |
| `WB_S2_LAEUFE` | danach so viele Läufe der Fälle mit Zeugen im Wechsel (Abnahme: 50 allein und 50 unter Last) |
| `WB_S2_GEGENPROBE` | eine Gegenprobe des Starters: `ohne_pruefung`, `fortsetzen_vor_ok` oder `ohne_jobwarten`; der Fall muss rot werden |
| `WB_S2_DIREKT` | Diagnose: der Agent startet den Zeugen direkt mit `cmd /c` (im AppContainer gemessen rot: „Access is denied.“) |

<!-- vom Bauvorgang angefuegt -->
> Hinweis: Dieser Text nennt Werkzeuge, die in diesem Klon nicht liegen: `agent-workbench`.
> Sie gehoeren zum Setup der Maschine, aus der dieser Baum stammt; hier fehlen
> sie mit Absicht. Wer sie braucht, schreibt sich seine eigenen.
> *Named here, not shipped here.*
