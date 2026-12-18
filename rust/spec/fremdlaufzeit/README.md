# Vertrag `fremdlaufzeit` (Entwurf, 16.12.2026)

Der Vertrag `fremdlaufzeit` legt zwei Wege für die gelieferten Fremdlaufzeiten des Pakets fest. Teil A prüft, ob eine Fassung von Node
die libuv ab 1.53.0 trägt. Teil B beschreibt, wie eine neue Fassung einer gelieferten Fremdlaufzeit ins Paket kommt, vor allem nach einer
Sicherheitsmeldung. Beide Teile sind ein Werkzeug der Paketpflege. Sie liegen nicht im Paket und laufen nie auf dem Rechner der Firma.

Stand: Entwurf freigegeben (Entscheid des Orchestrators, 16.12.2026, mit drei Änderungen: Basis `an earlier branch`, die Regel von `uv` aus `node-libuv.py`, keine Tatsache zweimal). Gebaut sind das Werkzeug, die Listen, die Fälle und die Tests. alt: „Stand: Entwurf. Gebaut ist nichts. Der Bau beginnt erst nach der Freigabe durch den Orchestrator.“

## Zweck

**Teil A (libuv-Grenze).** Unter Windows hängt im AppContainer jeder Kindprozess mit Pipes, solange die Laufzeit libuv unter 1.53.0 trägt
(Vertrag `windows-einschluss`, Punkt 6 und OPEN 9). Gemessen ist das für Node 26.13.1 (libuv 1.52.1) und für Node 24.22.3 in copilot
1.0.117. libuv 1.53.0 vom 24.09.2026 legt die Pipes unter `\\.\pipe\LOCAL\uv\` an. Darum trägt pi unter Windows Werkzeuge heute nur unter
der gelieferten Bun 1.4.4 (A183), und copilot unter Windows trägt keine Werkzeuge (A182; Vertrag `modellweg`, Risiko 7). Teil A sagt
reproduzierbar und ohne Netz, ob eine genannte Fassung von Node libuv ab 1.53.0 trägt. Ein Ja ist die Vorbedingung, damit der
Orchestrator über einen Wechsel von Bun zu Node für pi oder über Werkzeuge für copilot neu entscheidet. Ein Ja allein ändert nichts am
Produkt.

**Teil B (Sicherheitsupdates).** Das Paket liefert heute genau eine Fremdlaufzeit: `lib/bun/bun.exe` im Windows-Paket (Paketvertrag,
Abschnitt „Gelieferte Laufzeit Bun für pi (Windows)“). Eine Lücke in Bun ist eine Lücke im Paket, denn die Firma bekommt Bun nur mit dem
Paket. Teil B legt fest, wie eine neue Fassung aufgenommen, geprüft, gebaut und ausgerollt wird, und wo der Rückweg steht. Derselbe Weg
gilt später für eine gelieferte Node.

**Abgrenzung.** Laufzeiten, die das Paket nur voraussetzt, gehören nicht zu Teil B: die Node der Firma unter Linux (PG-3), die Node im
Paket von copilot (PG-2), `python3` der Distribution und das Programm von opencode, dessen Fassung die Konstante in
`crates/lauf/src/gate.rs` festlegt. Für sie gelten die Updatewege der Liste der Fremdlaufzeiten (A193, Paketvertrag, Abschnitt
„Fremdlaufzeiten (A193)“, sobald er auf development steht). A193 meint im Vertrag `gate` die Fassungen der Harnesses (Abschnitt 4.4);
dieser Vertrag verwendet „Fassung“ im selben Sinn: die Nummer, die der Hersteller einer Veröffentlichung gibt.

## Begriffe

| Begriff | Bedeutung |
|---|---|
| Fremdlaufzeit | eine Laufzeit, die Werkbank nicht baut und unverändert ausliefert; heute nur `bun` |
| Fassung | die Nummer der Veröffentlichung des Herstellers, Form `<a>.<b>.<c>` aus Dezimalzahlen ohne führende Null; Vorabfassungen zählen nicht |
| libuv-Grenze | libuv 1.53.0; fest in diesem Vertrag, eine Änderung braucht einen Nachtrag |
| Beleg | eine abgelegte Datei, aus der die libuv-Fassung einer Node-Fassung offline lesbar ist, mit ihrer sha256 in der Belegliste |
| Belegliste | `rust/paket/fremdlaufzeit/belege.txt` |
| Aufnahme | eine Zeile der Aufnahmeliste `rust/paket/fremdlaufzeit/aufnahmen.txt`: der Wechsel einer Fremdlaufzeit auf eine Fassung |

## Dateien

| Pfad | Inhalt |
|---|---|
| `rust/paket/fremdlaufzeit.py` | das Werkzeug, nur Standardbibliothek, Befehle `libuv`, `belege`, `holen`, `aufnahme` |
| `rust/paket/test_fremdlaufzeit.py` | die Tests, nur Standardbibliothek, ohne Netz, alles in Wegwerf-Ordnern |
| `rust/paket/fremdlaufzeit/belege.txt` | die Belegliste |
| Ordner `belege` neben der Belegliste | die abgelegten Belege; der Ordner entsteht mit dem ersten Beleg (OPEN 4) |
| `rust/paket/fremdlaufzeit/aufnahmen.txt` | die Aufnahmeliste |
| `rust/spec/fremdlaufzeit/faelle/` | die Fälle von Teil A: je Fall ein Ordner mit Eingaben, `aufruf.txt` und `soll.txt` |

Das Werkzeug liest dazu, ohne sie zu ändern: `rust/paket/node-libuv.py` (Funktion `uv_zahlen` und Konstante `MINDEST_UV`),
`rust/paket/bau.py` (Funktionen `laufzeiten_pruefen`, `fremd_pruefen` und die Leser der Listen) und `rust/paket/laufzeiten.txt`. Beide
Module lädt es mit `importlib` aus dem Ordner, in dem es selbst liegt, nicht aus `--rust`; so gilt in jedem Fall die Regel des Repos.

Keine dieser Dateien liegt im Lieferumfang. `bau.py`, `test_bau.py`, die Positivlisten und das Verzeichnis der Fremdlizenzen ändert
dieser Vertrag nicht. Der Anschluss an `bau.py` und an `./gates.sh paket` steht als OPEN 1.

## Aufruf

```
python3 -I -B rust/paket/fremdlaufzeit.py libuv --fassung <a.b.c> --quelle kopf|index|alle [--rust <ordner>]
python3 -I -B rust/paket/fremdlaufzeit.py belege [--rust <ordner>]
python3 -I -B rust/paket/fremdlaufzeit.py holen --netz --fassung <a.b.c> --form kopf|index --ausgabe <ordner>
python3 -I -B rust/paket/fremdlaufzeit.py aufnahme [--rust <ordner>]
```

`--rust` ist der Ordner `rust/` des Repos; ohne die Option gilt der Elternordner des Ordners, in dem das Werkzeug liegt. Alle Befehle außer
`holen` öffnen keine Verbindung und starten keinen Prozess. Jeder Befund geht als eine Zeile `fremdlaufzeit.<code>: <Grund>` auf stderr;
bei mehreren Befunden ist die erste Zeile die des ersten Befunds in der Reihenfolge der Tabellen unten, danach folgen bis zu 20 weitere.

## Teil A: libuv-Grenze

### Quelle der libuv-Fassung

Zwei Formen sind erlaubt. Beide sind offline prüfbar, weil der Beleg im Repo liegt und seine sha256 in der Belegliste steht.

| Form | Datei | Herkunft (fest) | Was gelesen wird |
|---|---|---|---|
| `kopf` | `uv/version.h` aus dem Quellarchiv von Node, Pfad im Archiv `node-v<f>/deps/uv/include/uv/version.h` | `https://nodejs.org/dist/v<f>/node-v<f>.tar.gz` | die Makros `UV_VERSION_MAJOR`, `UV_VERSION_MINOR`, `UV_VERSION_PATCH` und `UV_VERSION_IS_RELEASE` |
| `index` | eine Kopie der Release-Liste von Node | `https://nodejs.org/dist/index.json` | im Eintrag mit `version` gleich `v<f>` das Feld `uv` |

`kopf` ist die verbindliche Form. Die Kopfdatei ist der Quelltext, aus dem die Fassung gebaut ist, und sie ist klein (etwa 2 KiB).
`index` ist eine Angabe des Projekts über die Fassung; sie dient der Suche und dem Gegenlesen. Wer über Bun oder copilot neu entscheidet,
braucht einen Beleg der Form `kopf` (Empfehlung, OPEN 3). Das Skript `rust/paket/node-libuv.py` bleibt die Suche über alle Linien;
dieser Vertrag prüft genau eine genannte Fassung und bindet sie an einen Beleg (OPEN 2).

**Form der Kopfdatei.** Nur ASCII, höchstens 64 KiB. Jedes der vier Makros steht genau einmal als Zeile
`#define <NAME> <Dezimalzahl>`, mit Leerzeichen oder Tabulatoren als Trenner und ohne weiteren Text danach außer einem Kommentar `/* … */`
oder `// …`. `UV_VERSION_IS_RELEASE` ist 0 oder 1. Andere Zeilen zählen nicht.

**Form der Release-Liste.** UTF-8, höchstens 16 MiB, eine JSON-Liste von Objekten. Gesucht wird der Eintrag, dessen Feld `version`
genau `v<f>` ist; er muss genau einmal vorkommen. Das Feld `uv` ist ein Text. Seine Form liest die Funktion `uv_zahlen` aus
`node-libuv.py`; eine zweite Regel gibt es nicht (Entscheid des Orchestrators, 16.12.2026). Nach ihr gilt `<a>.<b>` als `<a>.<b>.0`,
und jede andere Form als `<a>.<b>` oder `<a>.<b>.<c>` ist `quelle_form`. Die Grenze ist die Konstante `MINDEST_UV` desselben Skripts.
Für `kopf` setzt das Werkzeug die drei Makros zu `<a>.<b>.<c>` zusammen und liest den Text mit derselben Funktion. alt: „Diese Regeln
sind dieselben wie in `node-libuv.py` (gelesen in `node-libuv.py` des Zweigs `vt-laufzeiten`, Stand 16.12.2026: 890 Einträge, 65 ohne `uv`, 89 mit zweiteiligem `uv`).“

### Belegliste

`rust/paket/fremdlaufzeit/belege.txt`. Nur ASCII und LF; `#` am Zeilenanfang und Leerzeilen zählen nicht. Eine Zeile je Beleg, acht Felder,
getrennt durch `|`, Leerraum um die Felder zählt nicht, kein Feld leer:

`B | <fassung> | <form> | <datei> | <sha256> | <herkunft> | <sha256 des Archivs> | <abgerufen>`

| Feld | Inhalt |
|---|---|
| `<fassung>` | die Node-Fassung `<a>.<b>.<c>` |
| `<form>` | `kopf` oder `index` |
| `<datei>` | Name der Datei im Ordner `belege` neben der Belegliste, ohne Ordner; erlaubt sind `[a-z0-9._-]`, höchstens 100 Zeichen |
| `<sha256>` | sha256 der abgelegten Datei, 64 kleine Hexziffern |
| `<herkunft>` | genau die Adresse der Tabelle oben, mit der Fassung der Zeile eingesetzt |
| `<sha256 des Archivs>` | bei `kopf` die sha256 des Quellarchivs, gleich seiner Zeile in `SHASUMS256.txt` der Veröffentlichung; bei `index` das Zeichen `-` |
| `<abgerufen>` | Datum des Abrufs, `TT.MM.JJJJ` |

Eine Datei darf mehreren Zeilen dienen (eine Kopie der Release-Liste für mehrere Fassungen). Je Fassung und Form gibt es höchstens eine
Zeile. Heute ist die Liste leer bis auf den Kopf: Es gibt noch keinen abgelegten Beleg (OPEN 4).

### Befehl `libuv`

Der Befehl nimmt eine Fassung und eine Quelle und prüft in dieser Reihenfolge:

1. Die Fassung hat die Form `<a>.<b>.<c>` (sonst 64, `fassung_form`; auch `v26.1.0` und `26.13.1-rc.1` sind 64).
2. Die Belegliste ist lesbar und in Form (`beleg_form`, `beleg_doppelt`).
3. Für `--quelle kopf` oder `index` gibt es genau die Zeile dieser Fassung und Form; für `alle` mindestens eine Zeile dieser Fassung
   (`quelle_fehlt`). Die Herkunft ist die feste Adresse mit dieser Fassung (`quelle_passt_nicht`).
4. Je Zeile: Die Datei liegt als reguläre Datei unter `belege/`, ohne Verweis (`quelle_fehlt`), und ihre sha256 ist die der Zeile
   (`quelle_sha`).
5. Je Zeile: Die Datei hat die Form ihrer Art (`quelle_form`); bei `index` steht die Fassung genau einmal darin (`fassung_fehlt`) und
   trägt ein `uv` (`libuv_fehlt`); bei `kopf` ist `UV_VERSION_IS_RELEASE` 1 (`libuv_vorab`).
6. Bei `alle` mit zwei Zeilen nennen beide dieselbe libuv-Fassung (`quelle_uneins`).
7. Die libuv-Fassung ist mindestens 1.53.0, verglichen als Zahlen und nicht als Text (`libuv_klein`).

Erfolg: Exit 0 und genau eine Zeile auf stdout:
`fremdlaufzeit: node <f> traegt libuv <x.y.z> (Quelle <form>[,<form>], sha256 <erste 12 Hexziffern je Datei>)`.

### Befehl `belege`

Prüft jede Zeile der Belegliste wie `libuv` die Schritte 2 bis 6, ohne die Grenze aus Schritt 7. Eine Fassung unter der Grenze ist hier kein
Befund; die Liste darf auch Belege für ein Nein tragen. Exit 0 und `fremdlaufzeit: belege gruen (<n> Zeilen)`, sonst 65. Dieser Befehl ist
der Kandidat für das Paket-Tor (OPEN 1).

### Befehl `holen` (Netz, nur durch einen Menschen)

`holen` ist der einzige Befehl mit Netz. Ein Mensch oder Admin ruft ihn ausdrücklich auf; kein Tor, kein Test und kein anderer Befehl
ruft ihn. Ohne die Option `--netz` endet er mit 64 (`netz_fehlt`), bevor er eine Verbindung öffnet. `--ausgabe` darf noch nicht bestehen
(sonst 64).

- **Form `kopf`:** lädt `SHASUMS256.txt` und das Quellarchiv der Fassung von `https://nodejs.org/dist/v<f>/`, vergleicht die sha256 des
  Archivs mit seiner Zeile (`holen_sha`), liest aus dem Archiv im Speicher genau die Datei `node-v<f>/deps/uv/include/uv/version.h`
  (`holen_form`, wenn sie fehlt oder doppelt ist), entpackt sonst nichts und startet nichts. Sie schreibt die Kopfdatei als
  `node-v<f>-uv-version.h` in `--ausgabe`.
- **Form `index`:** lädt `https://nodejs.org/dist/index.json` und schreibt sie als `node-index-<JJJJMMTT>.json` in `--ausgabe`.

Danach druckt `holen` die sha256 jeder geschriebenen Datei und die fertige Zeile der Belegliste auf stdout. Es schreibt die Belegliste nicht
selbst. Der Mensch legt die Datei im Ordner `belege` neben der Belegliste ab, übernimmt die Zeile und committet beides. Die Signatur von
`SHASUMS256.txt` (`SHASUMS256.txt.asc`) prüft `holen` nicht; die Standardbibliothek kann es nicht (OPEN 5). Exit: 0 geschrieben, 64
Aufruf, 65 `holen_sha` oder `holen_form`, 69 `holen_netz` (Verbindung oder HTTP-Status nicht 200).

### Codes von Teil A

| Code | Exit | Absage, wenn |
|---|---|---|
| `aufruf` | 64 | ein unbekannter Befehl, eine fehlende oder doppelte Option, ein unbekannter Wert von `--quelle` oder `--form` |
| `fassung_form` | 64 | die Fassung hat nicht die Form `<a>.<b>.<c>` |
| `netz_fehlt` | 64 | `holen` ohne `--netz` |
| `beleg_form` | 65 | die Belegliste fehlt, ist nicht ASCII, hat CR, oder eine Zeile hat falsche Feldzahl, ein leeres Feld, eine falsche Fassung, Form, Datei, sha256, Archiv-sha256 oder ein falsches Datum |
| `beleg_doppelt` | 65 | zwei Zeilen haben dieselbe Fassung und Form |
| `quelle_fehlt` | 65 | keine passende Zeile, oder die Datei fehlt, ist keine reguläre Datei oder ein Verweis |
| `quelle_passt_nicht` | 65 | die Herkunft ist nicht die feste Adresse dieser Fassung und Form |
| `quelle_sha` | 65 | die sha256 der Datei weicht von der Zeile ab |
| `quelle_form` | 65 | die Datei ist zu groß oder hat nicht die Form ihrer Art |
| `fassung_fehlt` | 65 | `index`: kein Eintrag `v<f>` oder mehr als einer |
| `libuv_fehlt` | 65 | `index`: der Eintrag hat kein `uv` |
| `libuv_vorab` | 65 | `kopf`: `UV_VERSION_IS_RELEASE` ist 0 |
| `quelle_uneins` | 65 | `alle`: `kopf` und `index` nennen verschiedene libuv-Fassungen |
| `libuv_klein` | 65 | die libuv-Fassung liegt unter 1.53.0 |
| `holen_sha`, `holen_form` | 65 | `holen`: das Archiv passt nicht zu `SHASUMS256.txt`, oder die Kopfdatei fehlt im Archiv oder steht doppelt |
| `holen_netz` | 69 | `holen`: Verbindung gescheitert oder HTTP-Status nicht 200 |

Die Meldungen sind deutsch und nennen Fassung, Form und Datei; sie nennen nie einen Pfad außerhalb von `--rust`.

## Teil B: Weg für Sicherheitsupdates

### Geltung

Teil B gilt für jede Zeile der Liste der Fremdlaufzeiten `rust/paket/laufzeiten.txt` mit der Art `geliefert`. Heute ist das nur `bun`
unter `windows-x64`. `node` kommt hinzu, sobald der Orchestrator eine gelieferte Node beschließt und ihre Zeile die Art `geliefert` trägt.
`ripgrep` ist ein Suchprogramm und keine Laufzeit und steht nicht in dieser Liste (Paketvertrag, Abschnitt „Fremdlaufzeiten (A193)“); ob es
denselben Weg nimmt, ist OPEN 6. alt: „Teil B gilt für jede Zeile `programm … fremd:<name>:…` der Positivliste, deren `<name>` in der
festen Liste `LAUFZEITEN` des Werkzeugs steht.“ Grund: Die Liste der Fremdlaufzeiten trägt die Art schon; eine zweite Liste im Werkzeug
wäre dieselbe Tatsache zweimal (Entscheid des Orchestrators, 16.12.2026).

**Regel: keine Tatsache zweimal (Entscheid des Orchestrators, 16.12.2026).** Fassung, sha256, Lizenz und Herkunft einer gelieferten
Fremdlaufzeit stehen in `laufzeiten.txt` und in der Zeile `fremd:` der Positivliste, Lizenzen und Quellen im Verzeichnis der
Fremdlizenzen und in `fremd-quellen.txt`. Die Aufnahmeliste trägt nur, was dort fehlt: den Eingang, die vorige Fassung, den Beleg der
Prüfung, den Entscheid und das Datum. Der Befehl `aufnahme` liest alles andere aus den vorhandenen Listen und gleicht ab. Die Fassung
`<nach>` einer Aufnahme ist ihr Schlüssel: Sie sagt, zu welcher Fassung die Zeile gehört, und `aufnahme` vergleicht sie mit der Fassung in
`laufzeiten.txt`.

### Die sechs Schritte

1. **Eingang.** Anlass ist eine Sicherheitsmeldung des Herstellers (Advisory mit Kennung, etwa `GHSA-…` oder `CVE-…`), ein Hinweis aus
   der Pflege (eine neue Fassung ohne Meldung) oder ein Befund eines eigenen Laufs. Wer den Anlass findet, legt ihn dem Orchestrator vor.
   Der Orchestrator entscheidet, ob und wann aufgenommen wird. Eine Meldung ohne behobene Fassung liefert nichts Neues; ob dann pi unter
   Windows ausgesetzt wird, ist eine Betreiberentscheidung (OPEN 7).
2. **Prüfung der neuen Fassung.** Am Bauhost, mit Netz, durch einen Menschen: das Archiv laden, seine sha256 gegen die Prüfsummen der
   Veröffentlichung und deren Signatur halten, die Programmdatei aus dem Archiv lesen und ihre sha256 messen. Die Lizenzlage neu lesen wie
   im Paketvertrag, Abschnitt „Gelieferte Laufzeit Bun für pi (Windows)“: `LICENSE.md` der Fassung, die Stände der statisch gebundenen
   Teile (WebKit, tinycc), die Crates aus `Cargo.lock` der Fassung (`bun-vorrat.py`) und die Quellarchive. Für Node zusätzlich Teil A:
   `holen` und dann `libuv --quelle kopf` mit Exit 0.
3. **Änderung der Listen.** In einem Commit: die Zeile `fremd:<name>:<fassung>:<sha256>` und die Lizenztexte der Positivliste, der
   Eintrag `P` und die Teile `T` im Verzeichnis der Fremdlizenzen, die Quellarchive in `fremd-quellen.txt`, der Hinweis zum Austausch
   (für Bun `bun-ersetzen.txt`), die Zeile der Liste der Fremdlaufzeiten (A193) und eine neue Zeile der Aufnahmeliste. Der Befehl
   `aufnahme` prüft, dass diese Stellen zusammenpassen; er ruft dazu `laufzeiten_pruefen` und `fremd_pruefen` von `bau.py`, die wie
   bisher die Liste der Fremdlaufzeiten, die Lizenzen und das Verzeichnis prüfen.
4. **Paketbau.** Der normale Bau mit neuer Paketfassung; der Bau holt die Programmdatei aus dem Vorrat des Bauhosts und vergleicht ihre
   sha256 mit der Positivliste (Paketvertrag, unverändert). Es gibt keinen eigenen Bau für Fremdlaufzeiten.
5. **Ausrollen.** Als normales Update: unter Windows ein Hauptupgrade der MSI mit höherer Fassung. Die Firma spielt es ein wie jedes
   Update. Ein getrennter Kanal nur für die Laufzeit ist verworfen, weil die Positivliste und die Startprüfungen die Datei an genau eine
   Paketfassung binden.
6. **Rückweg.** Nach dem Paketvertrag, Abschnitt „Gemeinsam: Rückweg beim Update (A76)“, sobald er auf development steht. Dieser Vertrag
   erfindet keinen eigenen Rückweg. Ein Rückweg auf eine Fassung mit der alten Laufzeit bringt die Lücke zurück; das sagt der Rückweg heute
   nicht an (OPEN 8).

### Aufnahmeliste

`rust/paket/fremdlaufzeit/aufnahmen.txt`. Nur ASCII und LF; `#` am Zeilenanfang und Leerzeilen zählen nicht. Eine Zeile je Wechsel, neun
Felder, getrennt durch `|`, Leerraum um die Felder zählt nicht, kein Feld leer, kein `|` im Feld:

`A | <name> | <plattform> | <von> | <nach> | <eingang> | <beleg> | <entscheid> | <datum>`

| Feld | Inhalt |
|---|---|
| `<name>` | Name der Laufzeit wie in `laufzeiten.txt`, Form `[a-z0-9][a-z0-9-]*` |
| `<plattform>` | `windows-x64` oder `ubuntu-26.04-x64` (dieselben Werte wie in `laufzeiten.txt`) |
| `<von>` | die Fassung davor, oder `-` bei der ersten Aufnahme |
| `<nach>` | der Schlüssel: die Fassung, zu der die Zeile gehört |
| `<eingang>` | `erstaufnahme`, `pflege`, `befund:<Satz>` oder `advisory:<Kennung>[,<Kennung>…]`; eine Kennung hat die Form `GHSA-xxxx-xxxx-xxxx` (je vier Zeichen aus `[23456789cfghjmpqrvwx]`) oder `CVE-<Jahr>-<Nummer>` (vier Ziffern, dann mindestens vier Ziffern) |
| `<beleg>` | wie die neue Fassung geprüft ist: `libuv:kopf` (Teil A mit einem Beleg der Form `kopf`; Pflicht für `node`) oder `satz:<Satz>` (etwa die Messung der sha256 gegen die Prüfsummen der Veröffentlichung) |
| `<entscheid>` | `Entscheid des Orchestrators <TT.MM.JJJJ>` |
| `<datum>` | Datum der Aufnahme, `TT.MM.JJJJ` |

Die Zeile trägt keine sha256, keine Lizenz und keine Herkunft; diese stehen in `laufzeiten.txt` (Regel oben). alt: Die Form hatte das
Feld `<sha256 nach>` und kein Feld `<beleg>`:
„`A | <name> | <plattform> | <von> | <nach> | <sha256 nach> | <eingang> | <entscheid> | <datum>`“.

Die erste Zeile für Bun hält den heutigen Stand fest:
`A | bun | windows-x64 | - | 1.4.4 | erstaufnahme | satz:sha256 von bun.exe und des Archivs gemessen am 01.12.2026, Archiv gleich SHASUMS256.txt der Veroeffentlichung | Entscheid des Orchestrators 30.11.2026 | 01.12.2026`.

### Befehl `aufnahme`

Liest `laufzeiten.txt`, die Positivlisten, das Verzeichnis der Fremdlizenzen, `fremd-quellen.txt`, die Aufnahmeliste und für Node die
Belegliste. `--plattform` gibt es nicht; der Befehl prüft jede Plattform, für die `laufzeiten.txt` eine Zeile mit der Art `geliefert`
hat. alt: „`[--plattform windows-x64]`“. Er prüft in dieser Reihenfolge:

1. Die Aufnahmeliste ist lesbar und in Form (`aufnahme_form`), ohne doppelte Zeile für dieselbe Laufzeit, Plattform und Fassung
   `<nach>` (`aufnahme_doppelt`).
2. Je Laufzeit und Plattform bilden die Zeilen eine Kette: genau eine Zeile mit `<von>` gleich `-`, sie steht als erste, und jede weitere
   Zeile hat als `<von>` das `<nach>` der vorigen Zeile in Dateireihenfolge (`aufnahme_kette`).
3. `laufzeiten_pruefen` von `bau.py` ist grün; jeder Befund wird als `aufnahme_laufzeit` mit dem Code `paket.<code>` im Grund gemeldet.
4. Je Zeile mit der Art `geliefert` in `laufzeiten.txt`: Die Positivliste ihrer Plattform hat genau eine Zeile
   `programm <ziel> fremd:<name>:<fassung>:<sha256>`, und Fassung und sha256 sind die der Laufzeitzeile (`aufnahme_paket`). Für `bun`
   prüft das schon Schritt 3 (`laufzeit_bun`); Schritt 4 gilt für jeden Namen gleich.
5. Je Zeile mit der Art `geliefert`: Es gibt eine Kette, und ihr letztes `<nach>` ist die Fassung der Laufzeitzeile (`aufnahme_fehlt`).
   Eine Kette ohne Zeile mit der Art `geliefert` für Name und Plattform ist `aufnahme_ohne_laufzeit`.
6. Das Feld Herkunft der Laufzeitzeile nennt die Fassung: Die Zeichenfolge `<fassung>` steht darin, ohne Ziffer oder Punkt unmittelbar
   davor oder danach (`aufnahme_herkunft`).
7. Das Feld Lizenz der Laufzeitzeile beginnt mit dem SPDX-Ausdruck des ersten Teils `T` des Programms im Verzeichnis der Fremdlizenzen,
   gefolgt vom Ende des Feldes oder einem `,` (`aufnahme_lizenz`). Bei Bun ist das `MIT` (Teil „Bun (runtime, Rust and C++ code)“).
8. Der Eintrag `P` des Programms nennt in `quellen=` ein Archiv, dessen Name mit `<name>-<fassung>-` beginnt, und dieses Archiv steht in
   `fremd-quellen.txt` (`aufnahme_quellen`). Hat der Eintrag kein `quellen=` (eine Laufzeit nur unter Lizenzen der Klasse `frei`),
   entfällt der Schritt; ob `quellen=` nötig ist, prüft `bau.py fremd` (`schwach_bedingung`).
9. Die Datei hinter `hinweis=` des Eintrags `P` nennt die Fassung als Text `<Name> <fassung>` mit großem Anfangsbuchstaben, etwa
   `Bun 1.4.5`, und nennt keine frühere Fassung der Kette in dieser Form (`aufnahme_hinweis`). Den Pfad löst die Zeile der Positivliste
   mit Quelle `datei:` auf. Hat der Eintrag kein `hinweis=`, entfällt der Schritt.
10. Für `node`: Das Feld `<beleg>` der letzten Zeile der Kette ist `libuv:kopf`, und Teil A mit `--fassung <nach> --quelle kopf` endet
    mit 0 (`aufnahme_libuv`, mit dem Code von Teil A im Grund).
11. `fremd_pruefen` von `bau.py` ist für jede Plattform grün, deren Positivliste eine Zeile mit Quelle `fremd:` hat; jeder Befund wird
    als `aufnahme_fremd` mit dem Code `paket.fremd_<code>` im Grund gemeldet.

`aufnahme` lädt `bau.py` aus dem Ordner neben sich als Modul (`importlib`) und ändert es nicht. Exit 0 und
`fremdlaufzeit: aufnahme gruen (<Laufzeit> <Plattform> <Fassung>, …)`, 64 Aufruf, 65 jeder Befund.

### Codes von Teil B

| Code | Exit | Absage, wenn |
|---|---|---|
| `aufnahme_form` | 65 | die Aufnahmeliste fehlt, ist nicht ASCII, hat CR, oder eine Zeile hat falsche Feldzahl, ein leeres Feld, einen Namen oder eine Plattform falscher Form, eine falsche Fassung, einen falschen Eingang, Beleg, Entscheid oder ein falsches Datum |
| `aufnahme_doppelt` | 65 | zwei Zeilen haben dieselbe Laufzeit, Plattform und Fassung `<nach>` |
| `aufnahme_kette` | 65 | keine oder mehr als eine Erstaufnahme, die Erstaufnahme steht nicht vorn, oder `<von>` ist nicht das `<nach>` der vorigen Zeile |
| `aufnahme_laufzeit` | 65 | `bau.py laufzeiten_pruefen` hat einen Befund |
| `aufnahme_paket` | 65 | eine gelieferte Laufzeit hat nicht genau eine Zeile `programm … fremd:<name>:` in der Positivliste ihrer Plattform, oder Fassung oder sha256 weichen ab |
| `aufnahme_fehlt` | 65 | eine gelieferte Laufzeit hat keine Kette, oder das letzte `<nach>` ist nicht ihre Fassung |
| `aufnahme_ohne_laufzeit` | 65 | eine Kette hat keine Zeile mit der Art `geliefert` in `laufzeiten.txt` |
| `aufnahme_herkunft` | 65 | die Herkunft der Laufzeitzeile nennt die Fassung nicht |
| `aufnahme_lizenz` | 65 | die Lizenz der Laufzeitzeile beginnt nicht mit dem Ausdruck des ersten Teils `T`, oder das Programm hat keinen Teil `T` |
| `aufnahme_quellen` | 65 | kein Quellarchiv der neuen Fassung in `quellen=` oder in `fremd-quellen.txt` |
| `aufnahme_hinweis` | 65 | der Hinweis fehlt, nennt die neue Fassung nicht oder nennt noch eine alte |
| `aufnahme_libuv` | 65 | Node: der Beleg ist nicht `libuv:kopf`, oder Teil A sagt ab |
| `aufnahme_fremd` | 65 | `bau.py fremd_pruefen` hat einen Befund |

## Fälle mit Soll

**Teil A** steht als Daten im Repo. Jeder Fall ist ein Ordner `rust/spec/fremdlaufzeit/faelle/<name>/` mit einem kleinen Baum
`rust/paket/fremdlaufzeit/` (Belegliste und Belege) und den Dateien `aufruf.txt` (die Argumente nach `fremdlaufzeit.py`, eines je Zeile;
`--rust` setzt der Test auf den Baum des Falls) und `soll.txt` (Zeile 1 `exit <n>`, Zeile 2 der erwartete Anfang der ersten Zeile von
stdout bei Exit 0, sonst von stderr). Die sha256 in den Fällen sind die der Falldateien. Zwei Fälle baut der Test selbst, weil das Repo
keinen Verweis und keinen Netzabruf tragen soll: `libuv-datei-verweis` und `holen-ohne-netz`. Kein Fall öffnet eine Verbindung; der
Test ersetzt dazu die Netzfunktion des Moduls durch eine, die bei jedem Aufruf rot macht. alt: „Jeder Fall ist ein Ordner unter
`rust/spec/fremdlaufzeit/faelle/<name>/` mit einem kleinen Baum `rust/` und der Datei `soll.txt` (`exit <n>` und die erwartete erste
Zeile).“

| Fall | Eingabe | Soll |
|---|---|---|
| `libuv-kopf-1530` | `kopf`, Makros 1, 53, 0, Release 1 | 0, `fremdlaufzeit: node 26.20.0 traegt libuv 1.53.0 (Quelle kopf, …)` |
| `libuv-kopf-15210` | `kopf`, 1.52.10 | 65, `fremdlaufzeit.libuv_klein` |
| `libuv-kopf-1100` | `kopf`, 1.100.0 (Zahl statt Text) | 0 |
| `libuv-kopf-1521` | `kopf`, 1.52.1 (Stand Node 26.13.1) | 65, `fremdlaufzeit.libuv_klein` |
| `libuv-kopf-vorab` | `kopf`, 1.53.0 mit Release 0 | 65, `fremdlaufzeit.libuv_vorab` |
| `libuv-kopf-makro-fehlt` | `kopf` ohne `UV_VERSION_PATCH` | 65, `fremdlaufzeit.quelle_form` |
| `libuv-kopf-makro-doppelt` | `kopf` mit zwei Zeilen `UV_VERSION_MINOR` | 65, `fremdlaufzeit.quelle_form` |
| `libuv-kopf-nicht-ascii` | `kopf` mit einem Byte über 127 | 65, `fremdlaufzeit.quelle_form` |
| `libuv-index-zweiteilig` | `index`, `uv` `1.53` | 0, libuv 1.53.0 |
| `libuv-index-klein` | `index`, `uv` `1.52.1` | 65, `fremdlaufzeit.libuv_klein` |
| `libuv-index-ohne-uv` | `index`, Eintrag ohne `uv` | 65, `fremdlaufzeit.libuv_fehlt` |
| `libuv-index-uv-form` | `index`, `uv` `1.x` | 65, `fremdlaufzeit.quelle_form` (Regel von `uv_zahlen`) |
| `libuv-index-ohne-fassung` | `index` ohne Eintrag `v26.20.0` | 65, `fremdlaufzeit.fassung_fehlt` |
| `libuv-index-fassung-doppelt` | `index` mit zwei Einträgen `v26.20.0` | 65, `fremdlaufzeit.fassung_fehlt` |
| `libuv-index-kaputt` | `index`, kein JSON | 65, `fremdlaufzeit.quelle_form` |
| `libuv-alle-einig` | `alle`, `kopf` und `index` je 1.53.0 | 0, `(Quelle kopf,index, …)` |
| `libuv-alle-uneins` | `alle`, `kopf` 1.53.0, `index` 1.52.1 | 65, `fremdlaufzeit.quelle_uneins` |
| `libuv-sha-falsch` | Datei um ein Byte geändert | 65, `fremdlaufzeit.quelle_sha` |
| `libuv-herkunft-falsch` | Herkunft nennt `v26.19.0` | 65, `fremdlaufzeit.quelle_passt_nicht` |
| `libuv-herkunft-fremder-ort` | Herkunft auf einem anderen Rechner | 65, `fremdlaufzeit.quelle_passt_nicht` |
| `libuv-ohne-zeile` | Belegliste ohne Zeile der Fassung | 65, `fremdlaufzeit.quelle_fehlt` |
| `libuv-datei-fehlt` | Zeile da, Datei fehlt | 65, `fremdlaufzeit.quelle_fehlt` |
| `libuv-datei-verweis` | Datei ist ein Verweis auf eine passende Datei (baut der Test) | 65, `fremdlaufzeit.quelle_fehlt` |
| `libuv-beleg-form` | Zeile mit sieben Feldern | 65, `fremdlaufzeit.beleg_form` |
| `libuv-beleg-doppelt` | zwei Zeilen gleicher Fassung und Form | 65, `fremdlaufzeit.beleg_doppelt` |
| `libuv-fassung-v` | `--fassung v26.20.0` | 64, `fremdlaufzeit.fassung_form` |
| `libuv-fassung-vorab` | `--fassung 26.20.0-rc.1` | 64, `fremdlaufzeit.fassung_form` |
| `libuv-quelle-unbekannt` | `--quelle netz` | 64, `fremdlaufzeit.aufruf` |
| `belege-gruen` | zwei Zeilen, eine mit 1.52.1 | 0, `fremdlaufzeit: belege gruen (2 Zeilen)` |
| `belege-sha` | eine Zeile mit falscher sha256 | 65, `fremdlaufzeit.quelle_sha` |
| `holen-ohne-netz` | `holen` ohne `--netz` (baut der Test) | 64, `fremdlaufzeit.netz_fehlt`; die Netzfunktion wurde nicht gerufen |

**Teil B** steht im Test, nicht als Ordner: Jeder Fall kopiert `rust/paket/` und `crates/lauf/src/gate.rs` des Repos in einen
Wegwerfbaum, ändert genau eine Stelle und ruft `aufnahme`. Ordner mit vollständigen Kopien der Listen wären dieselben Tatsachen ein
weiteres Mal (Regel oben). alt: „(Wegwerfbaum aus Kopien der echten Positivliste, des Verzeichnisses, von `fremd-quellen.txt` und des
Hinweises)“. Der Wechsel auf 1.4.5 ändert Fassung und sha256 in `laufzeiten.txt` und in der Zeile `fremd:bun:`, die Herkunft, den
Eintrag `P` (Fassung und `quellen=`), die Zeile in `fremd-quellen.txt`, den Hinweis und hängt eine Zeile an die Aufnahmeliste.

| Fall | Eingabe | Soll |
|---|---|---|
| `aufnahme-echt` | die echten Dateien des Repos mit der Erstaufnahme | 0, `fremdlaufzeit: aufnahme gruen (bun windows-x64 1.4.4)` |
| `aufnahme-voll` | Wechsel auf 1.4.5 mit allen Stellen | 0 |
| `aufnahme-ohne-zeile` | Wechsel auf 1.4.5 ohne neue Zeile der Aufnahmeliste | 65, `fremdlaufzeit.aufnahme_fehlt` |
| `aufnahme-liste-fehlt` | Aufnahmeliste gelöscht | 65, `fremdlaufzeit.aufnahme_form` |
| `aufnahme-kette` | zweite Zeile mit `<von>` `1.4.3` | 65, `fremdlaufzeit.aufnahme_kette` |
| `aufnahme-zwei-erste` | zwei Zeilen mit `<von>` `-` | 65, `fremdlaufzeit.aufnahme_kette` |
| `aufnahme-doppelt` | zwei Zeilen mit `<nach>` `1.4.4` | 65, `fremdlaufzeit.aufnahme_doppelt` |
| `aufnahme-eingang` | `advisory:` ohne Kennung | 65, `fremdlaufzeit.aufnahme_form` |
| `aufnahme-beleg` | `<beleg>` `gemessen` ohne Vorsatz | 65, `fremdlaufzeit.aufnahme_form` |
| `aufnahme-laufzeit` | Wechsel auf 1.4.5, `laufzeiten.txt` noch mit 1.4.4 | 65, `fremdlaufzeit.aufnahme_laufzeit` mit `paket.laufzeit_bun` |
| `aufnahme-herkunft` | Wechsel auf 1.4.5, Herkunft nennt noch `bun-v1.4.4` | 65, `fremdlaufzeit.aufnahme_herkunft` |
| `aufnahme-lizenz` | Lizenz der Laufzeitzeile beginnt mit `Apache-2.0` | 65, `fremdlaufzeit.aufnahme_lizenz` |
| `aufnahme-quellen` | Wechsel auf 1.4.5, `quellen=` noch mit `bun-1.4.4-source.tar.gz` | 65, `fremdlaufzeit.aufnahme_quellen` |
| `aufnahme-hinweis` | Wechsel auf 1.4.5, Hinweis nennt noch `Bun 1.4.4` | 65, `fremdlaufzeit.aufnahme_hinweis` |
| `aufnahme-verzeichnis` | Wechsel auf 1.4.5, Eintrag `P` noch mit Fassung 1.4.4 | 65, `fremdlaufzeit.aufnahme_fremd` mit `paket.fremd_ohne_verzeichnis` |
| `aufnahme-ohne-laufzeit` | eine Kette für `node` `windows-x64`, ohne gelieferte Zeile | 65, `fremdlaufzeit.aufnahme_ohne_laufzeit` |
| `aufnahme-paket` | `bun` ohne Zeile `fremd:bun:` in der Positivliste | 65, erste Zeile `fremdlaufzeit.aufnahme_laufzeit` (`laufzeit_bun`), dazu `aufnahme_paket` |
| `aufnahme-node-libuv` | Funktion des Schritts 10 mit einer Kette `node` `26.13.1`, Beleg `libuv:kopf` und einem Beleg `kopf` 1.52.1 | Befund `aufnahme_libuv` mit `libuv_klein` |
| `aufnahme-node-beleg` | dieselbe Funktion mit Beleg `satz:…` | Befund `aufnahme_libuv` |

`aufnahme-node-libuv` und `aufnahme-node-beleg` prüfen die Funktion des Schritts 10 unmittelbar. Eine gelieferte Node gibt es nicht, und
`laufzeiten_pruefen` zählt jede Zeile `node` gegen `node-mindest.txt` (`laufzeit_node`); ein ganzer Wegwerfbaum mit Node wäre darum immer schon in Schritt
3 rot.

Dazu prüft `test_fremdlaufzeit.py` die echten Listen des Repos: `belege` endet mit 0, `aufnahme` endet mit 0. Gegenprobe: Jeder rote Fall
von Teil B wird nach dem Zurücksetzen seiner einen Änderung grün.

## Durchführung

`python3 -I -B rust/paket/test_fremdlaufzeit.py` aus dem Wurzelordner des Repos. Nur Standardbibliothek, kein Netz, kein `cargo`, unter
2 GiB. Exit 0 grün, 1 rot (unittest). Gelaufen ist er beim Bau noch nicht. alt: „Heute nicht gelaufen: nichts ist gebaut.“

## OPEN

1. **Anschluss an `bau.py` und das Paket-Tor, offen bis nach dem Zug.** Empfehlung: `./gates.sh paket` ruft
   `fremdlaufzeit.py belege` und `fremdlaufzeit.py aufnahme` je einmal, und das Tor fährt `test_fremdlaufzeit.py` neben `test_bau.py`.
   Der Befehl `stufen` von `bau.py` ruft `aufnahme` vor dem Stufen, wie heute `fremd`. Dazu die Indexzeile in `rust/spec/VERTRAEGE.md` und
   Verweise im Paketvertrag (Abschnitte „Gelieferte Laufzeit Bun für pi (Windows)“ und „Fremdlaufzeiten (A193)“, OPEN zu Update und
   Rückweg). Alle diese Dateien liegen im großen Zug und bleiben hier unverändert.
2. **Verhältnis zu `node-libuv.py` (Zweig `an earlier branch`).** Das Skript sucht je Linie die erste Fassung mit libuv ab 1.53.0 in einer
   Release-Liste, ohne Beleg und ohne sha256. Geschlossen am 16.12.2026 (Entscheid des Orchestrators): Beide bleiben; `node-libuv.py`
   sucht, `fremdlaufzeit.py libuv` bindet eine Fassung an einen Beleg. `fremdlaufzeit.py` liest die Form von `uv` mit der Funktion
   `uv_zahlen` und die Grenze mit `MINDEST_UV` aus `node-libuv.py` (per `importlib`, die Datei bleibt unverändert), nicht mit einer
   Kopie. Der Zweig dieses Vertrags steht dazu auf `an earlier branch`. Die Prüfung der Liste der Fremdlaufzeiten bleibt bei
   `bau.py lieferliste`; `aufnahme` ruft dieselbe Funktion. alt: „Empfehlung: Beide bleiben; `node-libuv.py` sucht,
   `fremdlaufzeit.py libuv` bindet eine Fassung an einen Beleg. Nach dem Zug liest `fremdlaufzeit.py` die Form von `uv` mit derselben
   Funktion, damit die Regeln nicht auseinanderlaufen. Die Prüfung der Liste der Fremdlaufzeiten bleibt bei `bau.py lieferliste`.“
3. **Verbindliche Form.** Empfehlung: Ein Ja zählt für eine Entscheidung nur mit einem Beleg `kopf`; `index` allein reicht nicht. Grund:
   Die Kopfdatei ist der Quelltext der Fassung und an die sha256 des Archivs gebunden, die Release-Liste ist eine Angabe darüber.
4. **Erster echter Beleg.** Die Belegliste ist leer. Empfehlung: Ein Admin ruft `holen --netz --form kopf` für Node 26.13.1 (Nein,
   libuv 1.52.1) und legt den Beleg ab; so prüft `belege` mindestens eine echte Zeile. Neue Fassungen danach nur, wenn `node-libuv.py`
   oder eine Meldung des Projekts eine Fassung mit libuv ab 1.53.0 nennt.
5. **Signatur der Prüfsummen.** `holen` prüft `SHASUMS256.txt.asc` nicht. Empfehlung: Der Mensch prüft die Signatur mit `gpg` gegen die
   Schlüssel der Release-Verantwortlichen von Node und vermerkt das im Commit; eine Vertrauenskette fehlt wie bei Bun.
6. **ripgrep und opencode.** ripgrep ist geliefert, aber keine Laufzeit; opencode ist vorausgesetzt und an die Konstante in `gate.rs`
   gebunden. Empfehlung: ripgrep nimmt denselben Weg; dazu braucht es eine Zeile mit der Art `geliefert` in `laufzeiten.txt`, und
   `bau.py` streicht es aus der Ausnahme `LAUFZEITEN_AUSNAHME` (Hinweisprüfung und Quellen entfallen mangels `hinweis=` und `quellen=`).
   opencode bleibt beim Weg über `gate.rs` und A193. alt: „(Name in `LAUFZEITEN` aufnehmen, Hinweisprüfung entfällt mangels
   Hinweisdatei)“.
7. **Meldung ohne behobene Fassung.** Ob pi unter Windows dann ausgesetzt wird oder mit Warnung weiterläuft, ist eine
   Betreiberentscheidung. Empfehlung: Der Orchestrator entscheidet je Meldung nach Schwere; der Vertrag legt keinen Automatismus fest.
8. **Rückweg über eine Sicherheitsaufnahme.** Der Rückweg nach A76 liefert den alten Stand mit seiner alten Laufzeit. Empfehlung:
   `rueckweg.json` nennt die Fremdlaufzeiten beider Stände, und der Rückweg zeigt vor dem Einspielen eine Warnung, wenn er eine Fassung
   zurückbringt, die eine spätere Aufnahme mit `advisory:` ersetzt hat. Das ist eine Änderung am Rückweg und gehört dessen Spur.
9. **Grenze der Aussage.** Ein Ja von Teil A sagt nur, dass die Fassung libuv ab 1.53.0 trägt. Ob Kinder mit Pipes im AppContainer dann
   zurückkehren, misst erst ein VM-Block mit dieser Fassung (Vertrag `windows-einschluss`, OPEN 9). Die Node im Paket von copilot kann eine
   eigene Bauform sein; für sie gilt ein Ja nur, wenn ihre Fassung gemessen ist (Vertrag `modellweg`, MW-W10).
