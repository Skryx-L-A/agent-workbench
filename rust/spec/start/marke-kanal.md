# Nachtrag zu Vertrag 1: Kanal der Marke

Stand: **Entscheid des Orchestrators, 10.12.2026. Gebaut unter Linux; unter Windows gebaut am 15.12.2026, die Messung des ganzen
Startwegs in der VM steht aus (Abschnitt 10).** alt: „Nur Vertrag, nicht gebaut.“ Dieser Nachtrag gehört zu Vertrag 1 (`start`,
`rust/spec/start/README.md`) und berührt die Verträge `dienst` (Abschnitt 21a, Starter unter Windows) und `gate` (Abschnitt 9,
Hüllen). Bis zum Bau gilt dort der heutige Text. Fundstellen nennen den Stand des Zweigs `development` beim Schreiben dieses
Nachtrags; Zeilennummern wandern mit dem Code, die Namen der Funktionen bleiben maßgeblich.

## 1. Anlass

Die Hülle des Gate für `pi` beweist ihr Laden mit einer Marke. Unter Linux ist die Marke heute die feste Zeile
`wb-gate: geladen` auf stderr im Vorlauf (`rust/crates/lauf/src/gate.rs:60`, `PI_MARKE`; Regel `vorlauf_gut`, `gate.rs:176`;
die Hülle schreibt sie in `rust/huellen/pi/wb-gate.js`, sobald `process.argv` `--list-models` enthält). Die Zeile trägt keinen
Wert. Jeder Code, der im Vorlauf vor oder statt der Hülle läuft, kann sie schreiben. Unter Windows gibt es keinen Vorlauf; dort ist
ein Ladebeleg im selben Lauf vorgesehen, dessen Einmalwert in der Umgebungsvariablen `WB_GATE_MARKE` steht. Die Umgebung erbt
jedes Kind von pi, und unter Linux liest sie jeder Prozess desselben Nutzers in `/proc/<pid>/environ`.

Entscheid: Der Einmalwert kommt über einen eigenen Kanal, nie über die Umgebung.

## 2. Grenze

Ein Wert ausserhalb der Umgebung verhindert, dass spaeterer Code oder ein Kind die Marke faelscht. Er beweist nicht, dass die echte
Huelle lief. Wer die Huelle ersetzt, liest den Kanal an ihrer Stelle. Gegen den Ersatz hilft nur ein geschuetzter Ladeweg.

Heute schützt den Ladeweg unter Linux der nur lesbare Programmordner und die geprüfte sha256 der Hülle (Vertrag 1, Abschnitt
„Einrichtung des Gate“). Dieser Nachtrag ändert daran nichts.

## 3. Der Kanal (beide Plattformen)

1. **Pipe.** „Lauf starten“ legt je Lauf mit Marke eine neue anonyme Pipe an. Beide Enden tragen beim Anlegen close-on-exec
   (Linux `pipe2(O_CLOEXEC)`; Windows: beide Griffe nicht vererbbar). Nur das Leseende wird an das nächste Programm vererbt, und
   nur gezielt (Abschnitte 4 und 5). Das Schreibende verlässt „Lauf starten“ nie.
2. **Wert.** „Lauf starten“ bildet je Lauf einen neuen Wert aus 32 kleinen Hexzeichen (16 Byte aus dem Zufall des Systems). Es
   schreibt genau diese 32 Byte ohne Zeilenende in die Pipe und schließt das Schreibende, bevor es das nächste Programm startet.
   32 Byte passen auf beiden Systemen in den Puffer einer Pipe; das Schreiben blockiert nicht. Jeder Lauf hat einen eigenen Wert:
   Vorlauf und Start unter Linux bekommen je eine eigene Pipe und einen eigenen Wert.
3. **Variable.** `WB_GATE_KANAL` nennt den Kanal als Dezimalzahl: unter Linux die Nummer des Deskriptors, unter Windows den Wert
   des Griffs. Die Variable trägt nie den Wert der Marke. `WB_GATE_MARKE` setzt „Lauf starten“ nicht mehr.
4. **Die Hülle** (`rust/huellen/pi/wb-gate.js`, neue Fassung; Vertrag `gate`, Abschnitt 9, bekommt sie mit dem Bau). Als Erstes
   beim Laden, vor jedem anderen Code der Hülle und vor der Rückgabe an pi:
   - Sie liest `WB_GATE_KANAL` und löscht `WB_GATE_KANAL` und `WB_GATE_MARKE` aus `process.env`, auch wenn eine davon fehlt oder
     eine falsche Form hat.
   - Hat `WB_GATE_KANAL` die Form einer Dezimalzahl, liest sie aus dem Kanal genau 32 Zeichen: so oft, bis 32 Byte da sind oder
     das Lesen 0 Byte oder einen Fehler gibt. Ein 33. Byte liest sie nicht. Dann schließt sie den Kanal, in jedem Fall.
   - Nur genau 32 kleine Hexzeichen sind ein Wert. Sonst gibt es keine Marke. Fehler beim Lesen oder Schließen enden still ohne
     Marke; die Hülle selbst lädt weiter, die Entscheidung trifft „Lauf starten“ an der fehlenden Marke.
   - Mit dem Wert legt sie die Marke ihrer Plattform (Abschnitte 4 und 5). Den Wert hält sie danach in keiner Variablen, die
     anderer Code erreicht, und schreibt ihn an keinen anderen Ort.
5. **Ein Kanal je Marke.** Der Kanal trägt nur den Wert der Marke. Er entscheidet keinen Aufruf des Gate; die Hülle fragt das Gate
   wie bisher.

## 4. Linux: Weg vom Starter bis in pi

Weg heute (Vorlauf, ausgelieferter Bau): `pi_vorlauf` (`rust/crates/lauf/src/ablauf.rs:1278`) → `vorlauf_fahren`
(`ablauf.rs:1308`) → `uebergabe::vorlauf` und `vorlauf_linux` (`rust/crates/lauf/src/uebergabe.rs:278`, `:295`): Beschreibung
auf Deskriptor 3 (`auf_drei_legen`, `uebergabe.rs:233`), Lebensleine auf Deskriptor 5 (`Platz::leine_legen`, `uebergabe.rs:145`),
danach close-on-exec zurück (`Platz::nach_vorlauf`, `uebergabe.rs:168`) → Starter `werkbank-einschluss start --beschreibung-fd 3`
(`rust/crates/einschluss/src/starter.rs`) → `/usr/bin/bwrap` mit `--clearenv` und den `--setenv` des Profils
(`rust/crates/einschluss/src/profil.rs:861`, `umgebung_setzen`; Liste `ERLAUBTE_VARIABLEN`, `profil.rs:244`) → Anker
(`ANKER_SKRIPT`, `profil.rs:122`; er prüft Deskriptor 5, schließt ihn mit `exec 5<&-` und ersetzt sich durch
`/usr/bin/env -u SHLVL -- <programm>`) → pi (node) mit `--no-extensions -e <hülle>` und den Optionen des Vorlaufs
(`VORLAUF_OPTIONEN`, `gate.rs:62`). Die Lebensleine ist das Vorbild: ein Leseende ohne close-on-exec, das Starter und `bwrap`
unbesehen weiterreichen.

Belegte Deskriptoren heute: 3 Beschreibung (`BESCHREIBUNG_FD`, `uebergabe.rs:25`), 4 Meldung (`MELDUNG_FD`,
`rust/crates/lauf/src/meldung.rs:27`), 5 Lebensleine (`LEINE_FD`, `profil.rs:56`), ab 6 die Dateien der Daten (`DATEN_FD`,
`rust/crates/einschluss/src/beschreibung.rs:133`, höchstens so viele wie `DATEN_ZIELE`, `beschreibung.rs:126`, heute 2).

Soll:

1. **Nur der Vorlauf.** Unter Linux trägt nur der Vorlauf von `pi` einen Kanal. Der Start danach bekommt keinen Kanal und kein
   `WB_GATE_KANAL`; die Hülle findet dort keine Variable und legt keine Marke.
2. **Deskriptor.** Das Leseende liegt auf der festen Nummer `MARKE_FD` = `DATEN_FD` + Zahl der `DATEN_ZIELE`, heute 8, als
   Konstante in `einschluss` neben `LEINE_FD`. Ein Test hält fest, dass `MARKE_FD` über dem letzten Deskriptor der Daten liegt.
   „Lauf starten“ reserviert die Nummer wie 3 und 5 (`Platz`, `uebergabe.rs:34`), legt das Leseende nur für den Vorlauf ohne
   close-on-exec darauf und setzt close-on-exec danach zurück, wie `nach_vorlauf` es für 3 und 5 tut.
3. **Beschreibung.** Die Beschreibung des Vorlaufs sagt dem Starter, dass ein Kanal da ist (ein neues Feld, nur bei `pi`). Nur
   dann prüft der Starter, dass `MARKE_FD` eine Pipe ist (wie die Prüfung von Deskriptor 3, `Eingabe::KeinRohr`), und setzt
   `--setenv WB_GATE_KANAL <MARKE_FD>`; sonst endet er mit `lauf.einschluss_fehlt`. Ohne das Feld setzt er die Variable nie, und
   `MARKE_FD` geht nicht in den Einschluss. Grund: Unter einer festen Nummer ohne Kanal läge in node ein eigener Deskriptor des
   Programms; die Hülle darf ihn nie lesen. `WB_GATE_KANAL` kommt in `ERLAUBTE_VARIABLEN`; der Wert der Variablen ist die
   Konstante, nie ein Wert aus der Beschreibung.
4. **Anker.** Der Anker schließt `MARKE_FD` nicht. Er reicht ihn wie jeden anderen offenen Deskriptor an pi weiter.
5. **Marke.** Im Vorlauf (pi mit `--list-models`) schreibt die Hülle genau einmal `wb-gate: geladen <wert>` auf stderr.
   `vorlauf_gut` verlangt Code 0 und genau eine Zeile `wb-gate: geladen <wert>` mit dem Wert dieses Vorlaufs. alt: genau eine
   Zeile `wb-gate: geladen`.
6. **Kopien des Leseendes.** Starter, `bwrap` und der Prozess 1 im Einschluss halten das Leseende bis zu ihrem Ende ebenfalls
   offen. Sie lesen nie daraus. Nach dem Lesen durch die Hülle ist die Pipe leer und ihr Schreibende geschlossen; ein Lesen über
   jede Kopie gibt 0 Byte.

## 5. Windows: Weg vom Starter bis in pi

Weg heute: Schritt 8 unter Windows (`rust/crates/lauf/src/ablauf_win.rs:229`, `uebergabe::uebergeben`,
`rust/crates/lauf/src/ablauf_win/uebergabe.rs:287`; Umgebung des Agenten `uebergabe::umgebung`, `uebergabe.rs:130`) → Start des
Starters über `StarterSystem::starter_starten` (`rust/crates/lauf/src/sys/windows.rs:508`, `std::process::Command` mit
`env_clear`; die Standardbibliothek vererbt dabei jeden vererbbaren Griff des Prozesses) → Starter
`wb-dienst --starter geerbt --einschluss …` (Vertrag `dienst`, Abschnitt 21a, Nachträge „Form `geerbt`“; `geerbt_lesen`,
`rust/crates/dienst/src/sys/windows.rs:2033`; `einschluss_lauf`, `:2210`) → Agent angehalten mit `SECURITY_CAPABILITIES` in
einer Attributliste mit genau einem Eintrag (`InitializeProcThreadAttributeList`, `dienst/src/sys/windows.rs:3212`;
`UpdateProcThreadAttribute`, `:3226`) und `CreateProcessW` ohne vererbte Griffe (`bInheritHandles` 0, `:3263`; Vertrag `dienst`,
Nachtrag „Starter gebaut“, Punkt 3) → pi (Bun) mit der Hülle. Eine Attributliste mit `PROC_THREAD_ATTRIBUTE_HANDLE_LIST` gibt es
im Code heute nicht.

Soll:

1. **Lauf starten → Starter.** „Lauf starten“ startet den Starter mit `CreateProcessW`, `bInheritHandles` 1 und
   `PROC_THREAD_ATTRIBUTE_HANDLE_LIST`. Die Liste nennt die Standardgriffe, die der Starter heute erbt, und das Leseende, sonst
   nichts. Nur für diesen Aufruf ist das Leseende vererbbar; danach schließt „Lauf starten“ seine Kopie. Der Start über
   `std::process::Command` (`sys/windows.rs:508`) genügt dafür nicht, denn er kennt keine Liste der Griffe. Die Umgebung des
   Starters (gleich der des Agenten) trägt `WB_GATE_KANAL` mit dem Wert des Griffs; der Wert gilt im Kind unverändert.
2. **Starter → Agent.** Trägt die Umgebung des Starters `WB_GATE_KANAL`, prüft der Starter vor dem Erzeugen des Agenten: eine
   Dezimalzahl, keiner der Standardgriffe des Starters (stdin, stdout, stderr; Nachtrag Punkt 8), ein gültiger Griff,
   `GetFileType` ist `FILE_TYPE_PIPE`. Sonst endet er mit 69 und
   `lauf.einschluss_fehlt: Einschluss nicht verfuegbar (schritt=8a.kanal)`, und der Agent entsteht nie. Er erzeugt den Agenten dann mit
   `bInheritHandles` 1 und einer Attributliste mit zwei Einträgen: `SECURITY_CAPABILITIES` wie heute und
   `PROC_THREAD_ATTRIBUTE_HANDLE_LIST` mit genau diesem Griff. Nach `CreateProcessW` schließt er seine Kopie. Ohne
   `WB_GATE_KANAL` bleibt alles wie heute: kein Griff wird vererbt. Das gilt in beiden Formen des Starters, denn der Weg im
   Einschluss ist derselbe Code (`einschluss_lauf`). alt (Nachtrag „Starter gebaut“, Punkt 3): „ohne vererbte Griffe“; neu: ohne
   vererbte Griffe außer dem Leseende des Kanals.
3. **Marke.** Die Hülle legt mit dem Wert aus dem Kanal die Datei `wb-gate-<wert>` mit dem Wert als Inhalt im Ordner `Temp` des
   Containers, nachdem pi ihren Handler übernommen hat, nie über einen bestehenden Eintrag (`flag: "wx"`).
   - Der Ordner ist `<Ordner des Containers>\Temp`. „Lauf starten“ bestimmt ihn über `GetAppContainerFolderPath(<SID des
     Containers>)` und `\Temp`, also `<Profil>\AppData\Local\Packages\<Name des Containers>\AC\Temp`. Der Ordner `TEMP`
     von „Lauf starten“ selbst ist es nicht.
   - Im Container zeigen `TEMP`, `TMP` und `os.tmpdir()` dorthin. Gemessen ist das in der VM mit Bun 1.4.4: „Lauf starten“ fand
     die Marke dort nach 113 bis 125 ms mit gleichem Inhalt.
   - Der Name der Datei ist je Lauf eindeutig, denn der Wert ist je Lauf neu (`ablauf_win::sitzung::pi_marke`).
   - Grenze des gemeinsamen Ordners: Einen Container teilen nur Läufe desselben Projekts derselben Person. Der Name des
     Containers ist `wb.` und die ersten 32 Hexzeichen der SHA-256 über die SID der Person und den Ordnerschlüssel des
     Arbeitsordners (`winsys::appcontainer_name`). Läufe verschiedener Projekte oder Personen teilen keinen Container und keinen
     Ordner `Temp`. Fall: `winsys`, Test `feste_werte` (`rust/crates/winsys/src/name.rs`): eine andere Person, ein anderer
     Name. Ein anderes Projekt gibt einen anderen Ordnerschlüssel und damit einen anderen Namen.
   - Ein Lauf kann die Marke eines gleichzeitigen Laufs desselben Projekts löschen oder überschreiben. Er kann sie damit nur
     verhindern, nie fälschen, denn den Wert kennt nur der Kanal des anderen Laufs. Der andere Lauf endet dann fail closed mit
     69, `lauf.harness_fehlt`.
   - Nach der Marke löscht „Lauf starten“ die Datei, nicht die Hülle (`marke_abwarten` in `rust/crates/lauf/src/sys/windows.rs`;
     Vertrag 1, Schritt 8 unter Windows, Punkt 7: „Danach löscht das Programm die Datei.“). Der Wert gilt nach dem Lauf nirgends
     mehr als Beleg und wird nie wieder verwendet: Jeder Lauf zieht einen neuen, und „Lauf starten“ vergleicht nur mit dem Wert
     des eigenen Laufs.
   - alt: „im Ordner `Temp` des Agenten“. „Lauf starten“ wartet darauf wie im
   Ladebeleg unter Windows vorgesehen (Vertrag 1, Schritt 8 unter Windows). Der Wert kommt aus dem Kanal statt aus
   `WB_GATE_MARKE`. Steht der Ladebeleg unter Windows in Vertrag 1 noch nicht, gilt dieser Punkt mit ihm.
3a. **Voraussetzung: geschützter Ladeweg (Entscheid des Orchestrators, 10.12.2026).** Die Marke belegt das Laden nur, solange der
   Ladeweg geschützt ist. Unter Windows hat er vier Glieder:
   1. `--config=<konfig>\bunfig.toml` steht im argv, das „Lauf starten“ setzt (`crate::harness::PI_KONFIGSCHUTZ`).
   2. `bunfig.toml` mit `preload` legt „Lauf starten“ in `konfig` an. Der Container darf dort nur lesen.
   3. Der Vorlader steht mit sha256 in der SICHER-Liste, und „Lauf starten“ prüft ihn vor jedem Start von pi.
   4. Das ausgelieferte `bun.exe` steht mit sha256 im Paket.

   Lädt der Vorlader trotzdem nicht, kann späterer Code im Agenten den Kanal lesen und die Marke legen. Das ist ein Fall der
   Grenze aus Abschnitt 2. Die Ergänzungen 1 und 2 in Abschnitt 9 (Punkte 6 und 7) engen ihn ein.
4. **Lesen in Bun (entschieden: Weg (a); gemessen mit Bun 1.4.4, Abschnitt 10).** alt: „offen, zu messen“. Node und Bun lesen mit `fs.readSync` einen Deskriptor der C-Laufzeit, keinen Griff von
   Windows. Hergeleitete Wege, keiner gemessen:
   - (a) `bun:ffi` mit `ReadFile` und `CloseHandle` aus `kernel32.dll` auf dem Wert des Griffs.
   - (b) Der Starter legt den Griff zusätzlich als Deskriptor 3 in den Vererbungsblock der C-Laufzeit (`lpReserved2` in
     `STARTUPINFO`); die Hülle liest dann Deskriptor 3. `WB_GATE_KANAL` nennt dann 3.
   Der Bau misst beide in der Windows-VM mit der Fassung von Bun, die pi trägt, und nimmt den ersten, der die Fälle aus Abschnitt 7
   besteht. Weg (b) ändert den Wert der Variablen, nicht den Rest dieses Nachtrags. Ein benannter Pipe-Name ist kein Weg dieses
   Entscheids.
5. **Plattformdienst.** Der Plattformdienst sieht weder Kanal noch Wert. Seine Rechte auf Starter und Agent bleiben, wie Vertrag
   `dienst`, Nachtrag „Rechte des Plattformdienstes“, sie nennt.

## 6. Teile des Baus

- Linux: `lauf` (Pipe, Wert, `MARKE_FD` in `Platz`, Vorlauf, `vorlauf_gut`) und `einschluss` (Feld der Beschreibung,
  Prüfung im Starter, `--setenv`, `ERLAUBTE_VARIABLEN`, Konstante `MARKE_FD`; der Anker bleibt).
- Windows, Start des Starters: `lauf` (`sys/windows.rs`, eigener `CreateProcessW` mit Liste der Griffe; `ablauf_win`).
- Windows, Starter: `dienst` (`sys/windows.rs`, Prüfung des Griffs, zweiter Eintrag der Attributliste).
- Hülle: `rust/huellen/pi/wb-gate.js`, neue Fassung; neue `PI_HUELLE_SHA256` (`gate.rs`) und Zeile der Positivliste des Pakets.
- Verträge: Vertrag 1 (Abschnitt „Einrichtung des Gate“, Punkt 5; Schritt 8 unter Windows), Vertrag `gate` (Abschnitt 9),
  Vertrag `dienst` (Abschnitt 21a).

## 7. Fälle mit Soll

| Nr. | Fall | Soll | Gegenprobe |
|---|---|---|---|
| K1 | Linux, Vorlauf mit echter Hülle | eine Zeile `wb-gate: geladen <wert>` mit dem Wert dieses Vorlaufs; der Start folgt | ein Vorlauf, dessen Hülle den Wert eines anderen Laufs schreibt: `lauf.harness_fehlt` |
| K2 | Linux, Vorlauf schreibt nur die alte Zeile `wb-gate: geladen` | `lauf.harness_fehlt` (69) | dieselbe Zeile mit dem Wert: Start folgt |
| K3 | Linux, Hülle lädt nicht (`jiti` umbenannt) | keine Zeile, `lauf.harness_fehlt` | wie heute |
| K4 | Linux, Beschreibung mit Kanal, `MARKE_FD` keine Pipe (Datei oder geschlossen) | Starter endet mit `lauf.einschluss_fehlt`, kein `bwrap` | mit Pipe: Vorlauf läuft |
| K5 | Linux, Start nach dem Vorlauf | pi sieht kein `WB_GATE_KANAL`, `MARKE_FD` ist im Einschluss nicht offen | – |
| K6 | Linux, `/proc/<pid>/environ` von pi im Vorlauf | enthält den Wert nicht | eine Hülle der alten Form mit Wert in `WB_GATE_MARKE`: der Wert steht darin |
| G1 | Ein Kind mit geerbter Umgebung (Kind der Hülle nach ihrem Laden; es erbt `process.env` und jeden Deskriptor ohne close-on-exec) | erzeugt keine gültige Marke: es findet weder `WB_GATE_KANAL` noch `WB_GATE_MARKE`, und ein Lesen auf der alten Nummer gibt einen Fehler oder 0 Byte | eine Hülle, die die Variablen nicht löscht und den Kanal nicht schließt, vor dem Lesen: das Kind liest den Wert und legt eine gültige Marke |
| G2 | Ein zweites Lesen | bekommt nichts: nach dem Lesen der Hülle ist der Deskriptor (Linux) oder Griff (Windows) im Prozess von pi geschlossen, und ein Lesen über jede andere Kopie gibt 0 Byte | eine Hülle ohne Schließen: der Deskriptor ist danach noch offen (Linux `/proc/self/fd/<MARKE_FD>` besteht) |
| W1 | Windows, Starter mit `WB_GATE_KANAL`, gültiger Pipe-Griff | der Agent erbt genau diesen Griff und keinen anderen; die Marke kommt, `laeuft` folgt | ein zweiter vererbbarer Griff im Starter: ohne `PROC_THREAD_ATTRIBUTE_HANDLE_LIST` erbt der Agent ihn mit, mit Liste nicht |
| W2 | Windows, `WB_GATE_KANAL` keine Zahl, kein Griff oder keine Pipe | Starter endet mit 69, der Agent entsteht nie | – |
| W3 | Windows, Starter ohne `WB_GATE_KANAL` | wie heute, kein Griff vererbt | – |
| W4 | Windows, Hülle lädt nicht | keine Marke; nach der Frist `lauf.harness_fehlt` wie im Ladebeleg vorgesehen | – |
| W5 | Windows, Lesen in Bun (Abschnitt 5, Punkt 4) | der gewählte Weg liest genau 32 Zeichen und schließt den Griff | der andere Weg, falls er scheitert, mit Messung festgehalten |

G1 und G2 gelten auf beiden Plattformen. K1 bis K6 prüft der Prüfbau unter Linux (`tests/vorlauf.rs` im Crate `lauf`), W1 bis W5
die Windows-VM; W1 und W2 als Fälle des Starters (Vertrag `dienst`, Abschnitt 21a, Fälle des Baus).

## 8. Offen

1. **Kind vor dem Lesen (hergeleitet, nicht gemessen).** Ein Kind, das pi vor dem Laden der Hülle startet, erbt das Leseende
   (Linux: Deskriptor ohne close-on-exec; Windows: Bun startet Kinder mit vererbbaren Griffen) und die Variable. Es könnte den Wert
   vor der Hülle lesen und die Marke legen; die echte Hülle läse dann 0 Byte. Ob pi vor den Erweiterungen ein Kind startet, misst
   der Bau (Linux: Prozessbaum des Vorlaufs; Windows: Prozessliste des Jobs bis zur Marke). Dasselbe gilt für Code, der vor der
   Hülle im selben Prozess läuft; das ist der Ersatz aus Abschnitt 2.
2. **Lesen in Bun unter Windows** (Abschnitt 5, Punkt 4). Geschlossen: Weg (a), Abschnitt 10. Offen bleibt die Messung von W1, W2
   und W4 über den ganzen Startweg.
3. **Prozess 1 im Einschluss (Linux).** `bwrap` hält als Prozess 1 eine Kopie des Leseendes (Abschnitt 4, Punkt 6). Vor dem
   Lesen der Hülle erreicht ein Prozess im Einschluss sie über `/proc/1/fd/<MARKE_FD>`, soweit `bwrap` das zulässt. Das ist ein
   Fall von Punkt 1. Gemessen ist es nicht.

## 9. Nachtrag: Weg V, der Vorlader (Entscheid des Orchestrators, 10.12.2026)

Stand: **Entscheid des Orchestrators, 10.12.2026; gebaut unter Linux, ungeprüft bis zum Lauf der Tore.** Anlass ist Offen 1:
Was pi beim `exec` bekommt, erbt jedes Kind, das pi startet, bevor Code der Hülle läuft. Den Deskriptor kann der Anker nicht auf
close-on-exec setzen, sonst schließt schon das `exec` in pi ihn. Dieser Nachtrag ersetzt in Abschnitt 3 Punkt 4 die Sätze über das
Lesen durch die Hülle, in Abschnitt 4 Punkt 3 den Satz „`WB_GATE_KANAL` kommt in `ERLAUBTE_VARIABLEN`“ und schließt Offen 1 und 3
unter Linux. Die Grenze aus Abschnitt 2 gilt unverändert.

1. **Der Vorlader liest, die Hülle holt ab.** Neben der Hülle liegt der Vorlader `wb-gate-vorlader.cjs`
   (`rust/huellen/pi/wb-gate-vorlader.cjs`, im Paket `usr/lib/werkbank/gate/pi/`). Im Vorlauf lädt node ihn über
   `NODE_OPTIONS=--require <vorlader>` vor dem Hauptmodul von pi, also bevor pi ein Kind starten kann. Er löscht als Erstes
   `WB_GATE_KANAL`, `WB_GATE_MARKE` und `NODE_OPTIONS` aus `process.env`. Hat `WB_GATE_KANAL` die Form einer Dezimalzahl, liest er
   bis zum Dateiende, höchstens 33 Byte, und schließt den Kanal in jedem Fall. Nur genau 32 kleine Hexzeichen mit Dateiende danach
   sind ein Wert. Das 33. Lesen blockiert nie, denn „Lauf starten“ schließt das Schreibende vor dem Start. alt: „liest sie aus dem
   Kanal genau 32 Zeichen … Ein 33. Byte liest sie nicht.“ Die Hülle holt den Wert genau einmal über `Symbol.for("wb.gate.marke")`
   ab; ein zweites Abholen gibt nichts. Ohne Wert schreibt sie keine Marke.
2. **Nur das Profil setzt `NODE_OPTIONS`.** Die Beschreibung trägt dafür den einen optionalen Schlüssel `marke_vorlader` (Pfad des
   Vorladers, nur bei `pi`, Dateiname `wb-gate-vorlader.cjs`, absolut und normal, ohne Leer-, Anführungs- und Rückstrichzeichen).
   Mit ihm setzt das Profil genau `--setenv WB_GATE_KANAL 8` und `--setenv NODE_OPTIONS "--require <vorlader>"`. Beide Variablen
   stehen nicht in `ERLAUBTE_VARIABLEN`; die Prüfung des Profils lässt sie nur zusammen, je einmal, nur bei `pi` und nur mit
   diesen Werten zu, sonst `Verboten`. Ein `NODE_OPTIONS` des Aufrufers erreicht den Einschluss nie (`--clearenv`).
3. **Prüfung des Vorladers.** „Lauf starten“ startet `pi` nur, wenn der Vorlader neben der Hülle eine reguläre Datei ohne Verweis
   ist und seine sha256 `PI_VORLADER_SHA256` ist (`rust/crates/lauf/src/gate.rs`), wie bei der Hülle. Der Vorlader steht mit
   sha256 in der Positivliste des Pakets (Vertrag `paket`); unter Windows erst, wenn der Leseweg gemessen ist. Unter Windows
   verlangt „Lauf starten“ den Vorlader seit dem 15.12.2026 (Punkt 7). Die Zeile der Positivliste von Windows kommt mit diesem
   Stand; gemergt wird sie erst nach grüner Messung in der VM.
4. **Deskriptor.** `MARKE_FD` ist 8 (`rust/crates/einschluss/src/profil.rs`), über den Deskriptoren der Daten (6 und 7). Der
   Starter prüft mit `marke_vorlader`, dass 8 eine Pipe ist, sonst Exit 3 mit dem Teilwort `marke-kein-rohr`.
5. **Windows.** `--preload` steht nur in der geschützten `bunfig` im Konfigurationsordner; den Leseweg misst W5. Die Datei hat genau
   eine Zeile, `preload = ["<Vorlader>"]`, mit dem vollen Pfad des Vorladers im Produktordner und `/` als Trenner
   (`ablauf_win::uebergabe::pi_bunfig`). Im argv steht kein `--preload`.
6. **Ergänzung 1: Die Hülle schließt den Kanal ohne Vorlader (beide Plattformen).** Findet die Hülle keine Abholfunktion
   (`Symbol.for("wb.gate.marke")`), wohl aber `WB_GATE_KANAL`, schließt sie den Kanal ungelesen.
   - Unter Linux schließt sie nur bei genau `8` (`MARKE_FD`) den Deskriptor 8 mit `closeSync`. Bei jedem anderen Wert schließt
     sie nichts und löscht nur die Variablen, so trifft ein falscher Wert nie ihr eigenes stdout oder stderr.
   - Unter Windows schließt sie mit genau einem `CloseHandle` und fasst den Griff danach nie wieder an.

   In jedem Fall löscht sie die drei Variablen und legt keine Marke; der Start endet mit 69, `lauf.harness_fehlt`. So bleibt der Kanal nur
   offen, wenn weder Vorlader noch Hülle laden; gegen diesen Fall hilft nur der Ladeweg.
   - Fall unter Linux: `pi` startet node ohne `NODE_OPTIONS`, also ohne Vorlader (`tests/marke_kanal.rs`). Ein Kind nach der
     Hülle sieht weder Deskriptor 8 noch eine der Variablen, und der Start endet mit 69.
   - Stand bis 11.12.2026: „Gegenprobe im selben Lauf: Ein Kind vor der Hülle sieht Deskriptor 8 und `WB_GATE_KANAL=8`; mit
     Vorlader endet der Start mit 0.“
   - Gegenprobe im selben Lauf, Stand ab 11.12.2026: pi selbst hält vor der Hülle die Pipe auf Deskriptor 8 und nach der Hülle
     nicht mehr. Ein Kind vor der Hülle sieht `WB_GATE_KANAL=8`. Mit Vorlader endet der Start mit 0. Grund, gemessen: node
     v26.8.1 gibt Kindern von `child_process` keinen Deskriptor über 2 weiter, ein Kind kann Deskriptor 8 also nie zeigen. Die
     Prüfungen am Kind nach der Hülle (kein Deskriptor über 2, keine Variable) bleiben.
   - Fall mit falschem Wert unter Linux: `WB_GATE_KANAL=2` ohne Vorlader. stderr von pi bleibt offen, Deskriptor 8 bleibt, wie
     er war, die Variablen sind weg, und der Start endet mit 69.
   - Unter Windows wird Ergänzung 1 mit dem Leseweg dort gebaut. Die neue sha256 der Hülle steht in beiden Paketen. Gebaut mit
     Fassung 6 der Hülle (Abschnitt 10).
7. **Ergänzung 2: Prüfung vor dem Start unter Windows.** Vor jedem Start von pi prüft „Lauf starten“ die sha256 des Vorladers
   und den Inhalt von `bunfig.toml` nach dem Anlegen; weicht eines ab, endet der Start wie bei fehlendem Gate. Fall mit
   abweichender sha256 und mit abweichendem `bunfig.toml`. Unter Linux prüft `gate_bereit` die sha256 des Vorladers schon
   (`PI_VORLADER_SHA256`). Gebaut am 15.12.2026: `pi_gate_pruefen` prüft den Vorlader vor jeder Datei, `pi_bunfig_pruefen` liest
   `bunfig.toml` nach dem Anlegen zurück und räumt bei einer Abweichung die Dateien des Starts.
8. **Kein Deskriptor des Starters als Kanal.** Der Kanal nennt nie einen Griff oder Deskriptor, den der Starter selbst
   benutzt. Sonst würde ein falscher Aufruf den Starter seine eigene Ausgabe schließen lassen oder einen Schreibweg zum
   Kanal machen.
   - Windows: In Abschnitt 5 Punkt 2 heißt die Prüfung jetzt „eine Dezimalzahl, ein gültiger Griff, `GetFileType` ist
     `FILE_TYPE_PIPE`, und keiner der Standardgriffe des Starters (stdin, stdout, stderr)“. Ist der Wert gleich
     `GetStdHandle` für einen davon, endet der Starter mit 69 und `lauf.einschluss_fehlt`. alt: „eine Dezimalzahl, ein
     gültiger Griff, `GetFileType` ist `FILE_TYPE_PIPE`“.
   - Linux: `MARKE_FD` ist die Konstante 8 und nie eine Eingabe. Sie ist keiner der Deskriptoren 0 bis 5 und keiner der
     Daten. Der Starter nimmt auf 8 nur das Leseende einer Pipe (`flags:` in `/proc/self/fdinfo/8` mit Zugriffsart
     `O_RDONLY`). Eine Kopie seiner Ausgabe, etwa `8>&2`, ist ein Schreibende und endet mit Exit 3 und dem Teilwort
     `marke-kein-rohr`.

Fälle (Crate `lauf`, `tests/marke_kanal.rs`, echtes `bwrap` und node; `tests/vorlauf.rs`; Crate `einschluss`, Einheitstests
in `src/profil/tests.rs` und `src/eingabe/tests.rs`, `tests/starter_programm.rs`):

| Bedingung | Fall | Gegenprobe |
|---|---|---|
| Pflichtfall | Ein Kind von pi vor der Hülle (Shell und node) sieht keinen Deskriptor über 2, keine der drei Variablen, der node-Kind lädt den Vorlader nicht, `/proc/1/fd/8` gibt 0 Byte; der Start endet mit 0 | pi als Shell-Skript ohne Vorlader: das Kind erbt Deskriptor 8 und `WB_GATE_KANAL=8` und liest 32 Byte; der Start endet mit 69 |
| 1 | `NODE_OPTIONS` des Aufrufers mit fremdem `--require` läuft nicht, der Start endet mit 0; jeder andere Wert im Profil ist `Verboten` | dieselbe Datei mit node außen läuft |
| 2 | wie der Pflichtfall (node-Kind) | wie der Pflichtfall |
| 3 | die alte Zeile ohne Wert und ein fremder Wert enden mit 69 | die Zeile mit dem Wert dieses Vorlaufs: Start 0 |
| 4 | Code vor der Hülle holt den Wert: keine Marke, 69 | ohne Abholen: Start 0 |
| 5 | `/proc/1/fd/8` gibt 0 Byte binnen 5 s | – |
| 6 | sha256 des Vorladers gleich Datei und Positivliste | eine andere sha256: kein Start |
| Ergänzung 1 (Punkt 6), Linux, Stand bis 11.12.2026: | `pi` ohne Vorlader: ein Kind nach der Hülle ohne Deskriptor 8 und ohne Variable; Start 69 | im selben Lauf ein Kind vor der Hülle mit Deskriptor 8 und `WB_GATE_KANAL=8`; mit Vorlader Start 0 |
| Ergänzung 1 (Punkt 6), Linux, Stand ab 11.12.2026 | `pi` ohne Vorlader: pi selbst hält nach der Hülle die Pipe nicht mehr auf Deskriptor 8; ein Kind nach der Hülle ohne Deskriptor über 2 und ohne Variable; Start 69 | im selben Lauf hält pi selbst vor der Hülle die Pipe auf Deskriptor 8, und ein Kind vor der Hülle sieht `WB_GATE_KANAL=8`; mit Vorlader Start 0. Grund, gemessen: node v26.8.1 gibt Kindern von `child_process` keinen Deskriptor über 2 weiter |
| Punkt 8, Linux | Deskriptor 8 ist eine Kopie von stderr des Starters (`8>&2`): Exit 3, `marke-kein-rohr`; `MARKE_FD` liegt außerhalb von 0 bis 5 und der Daten | das Leseende einer Pipe: Start 0 mit dem Wert |
| Punkt 8, Windows | `WB_GATE_KANAL` nennt stdin, stdout oder stderr des Starters: 69 | ein eigener Pipe-Griff: der Agent erbt ihn |

## 10. Nachtrag: der Leseweg unter Windows (15.12.2026)

Stand: **gebaut; unter Linux mit Attrappen geprüft; der ganze Startweg ist in der VM noch nicht gemessen.**

1. **Gemessen in der VM, vor dem Bau, mit einer Vorform des Vorladers** (Bun 1.4.4, AppContainer): `ReadFile` und `CloseHandle`
   über `bun:ffi` lesen den geerbten Griff, und `preload` in der mit `--config=` genannten `bunfig.toml` lädt den Vorlader vor dem
   Programm. Am Ende der Pipe gibt `ReadFile` 0 mit dem Fehler 109. Im AppContainer beendet jeder Aufruf mit einem geschlossenen
   oder fremden Griff den Prozess mit `0xC0000008`; kein `catch` hält das auf.
2. **„Lauf starten“** (`winsys::im_job_starten_mit_kanal`): neue anonyme Pipe, genau die 32 Zeichen, das Schreibende zu, dann
   `CreateProcessW` angehalten mit `PROC_THREAD_ATTRIBUTE_HANDLE_LIST` aus dem Leseende und vererbbaren Kopien der vorhandenen
   Standardgriffe. Danach schließt es seine Kopien, legt den Starter in seinen Job und lässt ihn laufen. Die Umgebung nennt den Griff
   in `WB_GATE_KANAL`. Der Wert steht in keiner Umgebung. Nur `pi` nimmt diesen Weg; die anderen Harnesses starten wie vorher
   über `winsys::im_job_starten`.
3. **Vorlader, Fassung 2.** Unter Windows liest er nur einen Wert der Form von Linux (`[1-9][0-9]{0,8}`), der ein Vielfaches von 4
   ist. Er liest bis zum Fehler 109, höchstens 33 Byte. Jeder andere Fehler, ein Lesen von 0 Byte oder ein misslungenes Schließen
   gibt keinen Wert. Er ruft `CloseHandle` genau einmal, prüft die Rückgabe und fasst den Griff danach nicht mehr an.
4. **Hülle, Fassung 6.** Die Marke unter Windows kommt nur vom Vorlader. `WB_GATE_MARKE` löscht sie, ohne sie zu lesen. Fehlt der
   Vorlader, schließt sie den Griff ungelesen mit genau einem `CloseHandle`.
5. **Grenze.** Ein Wert der richtigen Form, der keinen offenen Griff nennt, beendet Bun im AppContainer. Das erreicht kein Start über
   den Starter: Er prüft den Griff vorher und endet mit 69, `schritt=8a.kanal`.
6. **Fälle.** Unter Linux: `rust/huellen/test/vorlader.mjs` und `marke.mjs` (Attrappe von `bun:ffi`), `ablauf_win/tests.rs`
   (Vorlader fehlt oder weicht ab, `bunfig.toml` weicht ab, der Wert steht nicht in der Umgebung), `winsys/src/befehl.rs`. Unter
   Windows: `kanal_mit_gegenprobe` (`winsys`) und `vm_starter_mit_kanal_endet_mit_lauf` (`lauf`).

<!-- vom Bauvorgang angefuegt -->
> Hinweis: Dieser Text nennt Werkzeuge, die in diesem Klon nicht liegen: `pi`.
> Sie gehoeren zum Setup der Maschine, aus der dieser Baum stammt; hier fehlen
> sie mit Absicht. Wer sie braucht, schreibt sich seine eigenen.
> *Named here, not shipped here.*
