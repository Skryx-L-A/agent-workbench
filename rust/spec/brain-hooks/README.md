# Vertrag brain-hooks: Hooks des Wissens im Harness (Fassung 1, Entwurf, Stand 04.12.2026)

Dieser Vertrag legt die Schnittstelle zwischen Harness und Wissen fest. Er gehört zu G9 des Plans für das Gate. Nach dem Bauplan
sind Recall, Fallenbuch, Notiz-Lint und Sitzungskontext ein Teil des Brain-Kerns, nach dem Pilot. Fassung 1 legt nur die
Schnittstelle und den Recall über den Such-Socket fest (Entscheid des Orchestrators, 04.12.2026). Fallenbuch, Notiz-Lint und
Sitzungskontext stehen als OPEN mit dem Empfänger Brain-Kern. Der Recall ist gebaut (`such-mcp hook recall`, Module `hook` und
`recall`); die Fälle stehen als Dateien unter `faelle/` (Abschnitt 7). alt: „Es gibt noch keinen Code und keine Falldateien; die Fälle
stehen nur als Tabelle (Abschnitt 7).“ „(V)“ heißt: in diesem Vertrag festgelegt. Alle Namen, Pfade und Werte in Beispielen sind erfunden.

## Herkunft

| Nr | Inhalt, soweit dieser Vertrag ihn trägt |
|---|---|
| A12 | Kein Freitext der Person in Zeilen und Dateien; Personenbezug nur als Pseudonym. |
| A34 | Gefiltert wird vor der Ausgabe. Hier: Treffer kommen nur über den Such-Socket der Sitzung. |
| A49 | Kein Grund einer Sperre an das Modell. |
| A60 | Die Programme des Produkts laufen ohne Python und Node. |
| A166 | Hooks tragen eine Fassung und ein Änderungsprotokoll. |
| A171 | Harnesses des Pilots: copilot, pi und opencode. |

Verwandte Verträge: Vertrag 4 `such-socket` (Socket, Route, Antwort, `such-mcp`), `gate` (Hüllen nach E2, Einrichtung in Abschnitt 8,
Tür-Stufen in Abschnitt 13a), `schreibtor` (Schreiben in den Wissensspeicher) und `start` (Einschluss, `/run/brain`).

## 1. Warum ein eigener Vertrag und nicht `gate`

- Das Gate entscheidet über die Sicherheit und ist fail-closed. Es hat keinen Socket, keine Daten und keine Datei außer der Regeldatei
  (Vertrag `gate`, Abschnitt 1). Ein Brain-Hook liest Wissen über einen Socket, ist immer fail-open und muss die Datenklasse
  beachten. Beides in einem Programm würde die kleinste Angriffsfläche des Gate aufgeben.
- Inhalte, Rang, Fallen und Lint-Regeln gehören dem Brain-Kern. Dieser Vertrag legt nur fest, wie ein Harness sie bekommt.

## 2. Bestand im alten Stack (Herkunft, nicht im Produkt)

Im alten Stack sind die Brain-Hooks Shell- und Python-Skripte des Wissensspeichers. Gemessen sind Hook-Einträge und Kopfzeilen der
Skripte am 04.12.2026:

| Hook | Ereignis | Wirkung | Fehler |
|---|---|---|---|
| Sitzungskontext | Sitzungsstart; für Subagenten deren Start | spielt feste Kernnotizen und den Kern des Projekts ein | immer Exit 0, nie blockierend |
| Recall | Absenden des Prompts | Suche mit k 4, Schwelle 0,44 und Marge 0,10 auf dem Kosinus, gemessen für ein Einbettungsmodell; Treffer als Zusatzkontext | Frist 2,0 s; jeder Fehler ist still |
| Fallenbuch | vor einem Werkzeugaufruf (Shell, Schreiben) | Auslöser aus dem Fallenbuch des Projekts; Treffer als Zusatzkontext, nie `deny` | nie blockierend |
| Notiz-Lint | git `pre-commit` im Wissensspeicher, kein Harness-Hook | Warnung zu Form und Umfang von Notizen | nie blockierend |
| Lesezählung | nach dem Lesen einer Notiz | schreibt jeden Lesezugriff mit Zeit in eine Datei | nie blockierend |

Keiner davon passt unverändert ins Produkt. Sie brauchen Python oder Shell (A60) und lesen den Wissensspeicher direkt aus dem Heim,
das der Einschluss verbirgt (Vertrag `start`). **Die Lesezählung entfällt im Produkt (V).** Grund: Sie hielte je Person fest, welche
Notiz sie wann gelesen hat. Das ist Personenbezug ohne Zweck im Pilot (A12).

## 3. Träger: `such-mcp hook` (V; Nachtrag zu Vertrag 4 mit der Annahme)

- Den Recall trägt das vorhandene Programm `such-mcp` mit dem neuen Unterbefehl `hook`:
  `such-mcp hook recall --format wb [--socket <pfad>]`. `--socket` gibt es wie bisher nur für Tests außerhalb des Einschlusses.
- Grund: `such-mcp` ist schon der einzige Client von `/run/brain/such.sock` im Einschluss. Es steht in beiden Positivlisten des
  Pakets, hält kein Geheimnis, liest keine Umgebung und schreibt keine Datei (Vertrag 4, Abschnitt „MCP-Werkzeug im Einschluss“).
  Ein neues Programm brächte nur eine weitere Zeile in Positivliste, Vorstart und Mutantentor.
- Vertrag 4 sagt heute: „Jede andere Angabe ergibt Exit 64“. Mit der Annahme dieses Vertrags gilt das für jede Angabe außer
  `--socket` und `hook`. Ohne Argument bleibt `such-mcp` der MCP-Server wie bisher.
- Jeder andere Aufruf von `hook` endet mit rc 64, leerem stdout und `such-mcp: brain.aufruf` auf stderr. Dazu zählen ein anderer Hook
  als `recall` und ein anderes Format als `wb`.

## 4. Recall (V)

### 4.1 Ereignis je Harness

| Harness | Ereignis | Wer ruft `such-mcp hook recall` auf | Stand |
|---|---|---|---|
| pi 1.7.0 | `before_agent_start` mit `messageType` `user`; Rückgabe einer Nachricht mit `customType` `wb-recall` und `display: false` | die Recall-Hülle `<lib>/brain/pi/wb-recall.js` (4.7) | gebaut; Messung im Einschluss in Abschnitt 8 |
| opencode 1.19.5 | `chat.message` (Eingabe `sessionID`, Ausgabe `parts`) fragt, `experimental.chat.system.transform` (Eingabe `sessionID`, Ausgabe `system`) spielt den Kontext ein (M-B2, Abschnitt 8) | die Recall-Hülle `<lib>/brain/opencode/wb-recall.js` (4.7) | gebaut; Messung im Einschluss in Abschnitt 8 |
| copilot 1.0.116 | `userPromptSubmitted` (M-B1, Abschnitt 8): Nur das Feld `additionalContext` der obersten Ebene gelangt in den Kontext. copilot hängt den Text an die Nachricht der Rolle `user` an, eingefasst in `<system_reminder>`. Die Ausgabe nennt nie `modifiedPrompt`, weil dieses Feld den Prompt der Person ersetzt | copilot direkt über `exec` aus der Policy | keine Einrichtung, bis das Format `copilot` als Nachtrag steht und die Pflichten aus 4.5 (copilot) erfüllt |

alt (Zeile copilot): „copilot: `userPromptSubmitted`; ob seine Ausgabe in den Kontext gelangt, ist nicht gemessen (M-B1); copilot
direkt über `exec`; keine Einrichtung, bis M-B1 grün ist; ein Format `copilot` folgt dann als Nachtrag“.

alt (Zeilen pi und opencode): „pi: `before_agent_start` (im alten Stack gemessen: Rückgabe einer Nachricht mit `display: false`); eine
Hülle nach E2 des Gate (OPEN B-1); nach OPEN B-1“ und „opencode 1.19.5: Ereignis vor dem Modellaufruf in der Plugin-API v1; Name nicht
gemessen (M-B2); eine Hülle nach E2 des Gate (OPEN B-1); nach M-B2 und OPEN B-1“.

Die Einrichtung im Start gehört zum Starter (Vertrag `gate`, Abschnitt 8): pi bekommt die Recall-Hülle als zweites `-e` nach der
Hülle des Gate, opencode als zweites Plugin in `/etc/opencode/opencode.json`. Bis sie gebaut ist, richtet niemand den Recall ein. Der
Agent kann im Einschluss weiter selbst über das MCP-Werkzeug `brain_suche` suchen (Vertrag 4). alt: „Bis dahin richtet niemand den
Recall ein.“

### 4.2 Eingabe (Format `wb`)

stdin trägt genau ein JSON-Objekt in UTF-8 mit höchstens 1 048 576 Byte, streng wie im Gate (Vertrag `gate`, Abschnitt 3):

`{"fassung":1,"harness":"pi"|"opencode","ereignis":"prompt","text":<Text>}`

Die Form ist geschlossen. Jedes andere Feld macht die Eingabe ungültig, ausdrücklich auch `route`, `kunde`, `sitzung`, `klasse` und
`cwd`. Grund: Die Route kommt nur aus dem Socket (Vertrag 4).

### 4.3 Ablauf

1. Die Frage sind die ersten 2000 Byte von `text`, an einer Grenze eines UTF-8-Zeichens gekürzt, mit Leerraum am Rand entfernt. Ist
   sie leer, folgt ohne Anfrage das Ergebnis ohne Kontext.
2. Das Programm öffnet eine Verbindung zu `/run/brain/such.sock` und schreibt genau `{"op":"search","query":<Frage>,"k":4}`. Es liest
   genau eine Antwortzeile.
3. Aus `hits` zählen nur Treffer mit einer Zahl `cosine` von mindestens 0,44, die höchstens 0,10 unter dem besten `cosine` liegt.
   Diese Werte stammen aus der Messung im alten Stack für ein Einbettungsmodell. Sie gelten in Fassung 1 fest, bis der Brain-Kern sie
   übernimmt (OPEN B-5). Ein Treffer ohne `cosine` zählt nicht. Nachtrag des Baus: Der Vergleich läuft in ganzen Tausendsteln; `cosine`
   wird auf Tausendstel gerundet, die Schwelle ist 440, die Marge 100. So gilt 0,4394 als 439 und zählt nicht. alt: ohne diesen Satz.
4. `gesperrt` und `fallback` der Antwort werden verworfen. Grund: A49, das Modell erfährt nichts über gesperrte Treffer.

### 4.4 Ausgabe

- **Immer rc 0**, außer bei einem Aufruffehler (rc 64). stdout trägt genau eine Zeile JSON mit `\n`:
  - mit Treffern: `{"kontext":"<Text>"}`; der Text hat je Treffer eine Zeile `- <title>: <snippet>`;
  - sonst und bei jedem Fehler: `{"kontext":null}`.
- `title` und `snippet` verlieren Steuerzeichen; Zeilenumbrüche werden Leerzeichen. Der Text hat höchstens 4000 Byte und endet an
  einer Treffergrenze. Passt kein Treffer, gilt `null`.
- Der Pfad der Notiz (`rel`) und die Scores kommen nicht in den Text. Grund: Das Modell braucht nur den Inhalt, und weniger Felder
  heißen weniger Daten.
- Bei einem Fehler schreibt das Programm genau eine Zeile `such-mcp: <code>` auf stderr, sonst nichts:

| Code | Wann |
|---|---|
| `brain.eingabe` | stdin ist kein gültiges Objekt der Form 4.2 |
| `brain.eingabe_gross` | stdin hat mehr als 1 048 576 Byte |
| `brain.socket` | Der Socket fehlt, nimmt nicht an oder schließt die Verbindung ohne Antwortzeile (Nachtrag des Baus; alt: ohne den letzten Fall) |
| `brain.frist` | Die Frist ist abgelaufen |
| `brain.antwort` | Die Antwort ist kein Objekt mit `hits`, oder sie trägt `error` |
| `brain.aufruf` | Aufruf falsch (rc 64) |

### 4.5 Frist und Fehlerverhalten

- Das Programm endet nach höchstens 2000 ms, über das Crate `frist`. Danach gilt `brain.frist` mit `{"kontext":null}`.
- Die Hülle wartet höchstens 2500 ms. Danach beendet sie das Kind und macht ohne Kontext weiter.
- **Ein Recall blockiert den Harness nie.** Jeder Fehler endet ohne Kontext. Er sperrt keinen Prompt und keinen Werkzeugaufruf und
  erzeugt nie `block`, `deny` oder einen Wurf. Das ist die Gegenregel zum Gate. Darum laufen Gate und Recall in getrennten Handlern
  mit getrennter Fehlerbehandlung, in getrennten Dateien (4.7; alt: „(OPEN B-1)“).
- **copilot (M-B1b, Abschnitt 8).** copilot behandelt `userPromptSubmitted` aus der Policy nicht durchgehend fail-open. Endet das
  Programm mit rc 1 oder stürzt es ab, sperrt copilot den Prompt: Das Modell erhält keine Anfrage, und `copilot -p` endet mit rc 1.
  rc 2, eine überschrittene Frist und ungültiges JSON lassen den Prompt weiterlaufen. Darum gilt für das Format `copilot`: Das
  Programm endet in jedem Fall mit rc 0, auch bei einem Aufruffehler, und gibt dann nichts aus. Der Starter trägt den Recall in die
  Policy nur ein, wenn das Programm der Installation vorliegt; ein fehlendes Programm sperrte jeden Prompt (wie `spawn … ENOENT` beim
  Gate, Vertrag `gate`, Messung „Fehlendes Programm in `exec`“). Die Frist des Programms bleibt unter `timeoutSec` des Eintrags. alt: ohne diesen Punkt.

### 4.6 Datenklasse und Personenbezug (A12)

- Treffer kommen nur über den Socket der eigenen Sitzung. Die Route setzt der Starter, und eine gesperrte Notiz kommt nie an
  (Vertrag 4). Der Hook liest keinen Wissensspeicher, keine Einstellung und keine Umgebung.
- Der Prompt ist Freitext der Person. Er geht nur als `query` an den Socket der eigenen Sitzung. Der Hook schreibt ihn in keine Datei,
  keine Zeile und nicht auf stderr; die Zeile auf stderr ist nur ASCII mit höchstens 200 Byte. Die Protokollzeile des Such-Prozesses
  nennt keinen Anfragetext (Vertrag 4).
- Der Hook hält keinen Zustand zwischen Aufrufen. Er merkt sich also auch nicht, welche Notiz er einer Person schon gezeigt hat.
- Auf einer Tür-Stufe ohne `/run/brain/such.sock` endet der Hook mit `brain.socket` und ohne Kontext (OPEN B-6).

### 4.7 Recall-Hüllen für pi und opencode (V; Entscheid des Orchestrators, 04.12.2026, zu OPEN B-1)

Je Harness gibt es eine eigene Datei nur für den Recall, getrennt von der Hülle des Gate. Sie hat eine eigene sha256, eine eigene
Herkunft und eine eigene Zeile `eigen:` in der Positivliste (Vertrag `paket`, „Quellenform eigen:“; Vertrag `gate`, E2). Die Hülle des
Gate bleibt klein und fail-closed. Die Recall-Hülle ist eine eigene Hülle mit der Gegenregel: Sie ist immer fail-open.

| Harness | Datei (Quelle) | Ort im Paket, Ubuntu | Ort im Paket, Windows | sha256 |
|---|---|---|---|---|
| pi | `rust/huellen/pi/wb-recall.js` | `usr/lib/werkbank/brain/pi/wb-recall.js` | `lib/brain/pi/wb-recall.js` | `f6ad281e4ab7e320600da9047bca62bc5faefd3a728fe1d685908a38911a82ca` |
| opencode | `rust/huellen/opencode/wb-recall.js` | `usr/lib/werkbank/brain/opencode/wb-recall.js` | `lib/brain/opencode/wb-recall.js` | `5d6d032055ff7977cd1e91cf44026b76db182e93e8ddac8717548b787dae729a` |

Herkunft: eigene Dateien des Projekts, Fassung 1 (Kopf der Datei); die sha256 ist gemessen (`shasum -a 256`), maßgeblich ist die Zeile
`daten <ziel> eigen:huellen/<harness>/wb-recall.js:<sha256>` der Positivliste. Die Hülle findet `such-mcp` über ihren eigenen Ort: unter
Ubuntu `../../such-mcp` (`/usr/lib/werkbank/such-mcp`), unter Windows `..\..\..\bin\such-mcp.exe`. Eine Änderung einer Hülle
ändert ihre Zeilen in beiden Positivlisten und diese Tabelle; ein Test hält sie gleich.

**Pflichten jeder Recall-Hülle (V):**

1. **Ereignis.** pi: `before_agent_start`, nur bei `messageType` `user` mit einem Prompt, der nicht nur aus Leerraum besteht. opencode:
   `chat.message` mit den Textteilen des Prompts ohne `synthetic`, durch `\n` verbunden; ohne Text keine Anfrage.
2. **Aufruf.** Die Hülle baut genau die Zeile des Formats `wb` (4.2) mit `\n` und schreibt sie auf stdin von
   `such-mcp hook recall --format wb`. Sie startet das Programm ohne Shell (`execFile` aus `node:child_process`) und ohne `--socket`.
   Ist die Zeile länger als 1 048 576 Byte, startet sie nichts.
3. **Frist.** Sie wartet höchstens 2500 ms ab dem Start von `such-mcp`. Danach beendet sie das Kind und macht ohne Kontext weiter.
   Eine Antwort, die erst nach der Frist gelesen wird, verwirft sie.
4. **Antwort.** Sie nimmt einen Kontext nur bei rc 0 **und** stdout mit genau einer Zeile `{"kontext":<Text oder null>}` und `\n`: ein
   Objekt mit genau diesem Schlüssel, ein Text mit höchstens 4000 Byte UTF-8 oder `null`. Ein Text nur aus Leerraum gilt als `null`.
   stdout über 65 536 Byte bricht sie ab. Alles andere endet ohne Kontext.
5. **Still wegfallen.** Jeder Fehler endet ohne Kontext: ein anderer rc, ein Absturz, eine andere Ausgabe, ein Startfehler, die Frist und
   jeder Fehler der Hülle selbst. Die Hülle wirft nie, gibt nie `block` zurück und hat keinen Handler für Werkzeugaufrufe (pi `tool_call`,
   opencode `tool.execute.before`). Ein Fehler oder eine Frist im Recall sperrt und erlaubt also nie einen Werkzeugaufruf; darüber
   entscheidet allein die Hülle des Gate.
6. **Eine Zeile.** Bei einem Fehler schreibt die Hülle genau eine Zeile `wb-recall: <code>` auf stderr des Harness, ASCII, höchstens 200
   Byte, nie mit Text des Prompts. Ohne Fehler schreibt sie nichts. Endet `such-mcp` mit rc 0, `{"kontext":null}` und genau einer Zeile
   `such-mcp: brain.<code>` auf stderr, gibt die Hülle diesen Code weiter. Codes der Hülle:

| Code | Wann |
|---|---|
| `brain.huelle_frist` | Die Frist von 2500 ms ist abgelaufen |
| `brain.huelle_start` | `such-mcp` lässt sich nicht starten, etwa weil es fehlt |
| `brain.huelle_rc` | rc ungleich 0 oder Ende durch ein Signal (Absturz) |
| `brain.huelle_antwort` | stdout ist nicht genau die Zeile aus Pflicht 4, oder sie ist zu groß |
| `brain.huelle_gross` | Die Zeile für stdin hätte mehr als 1 048 576 Byte |
| `brain.huelle` | ein anderer Fehler der Hülle |

7. **Einspielen.** pi: Rückgabe `{ message: { customType: "wb-recall", content: <Kontext>, display: false } }`, sonst `undefined`. pi
   speichert die Nachricht in der Sitzung und schickt sie an das Modell; die Oberfläche zeigt sie nicht. opencode: Die Hülle merkt sich den
   Kontext je `sessionID` im Speicher des Plugins, höchstens 16 Sitzungen. `experimental.chat.system.transform` hängt ihn bei jedem
   Modellaufruf derselben Sitzung an `system` an. Der nächste Prompt derselben Sitzung ersetzt oder löscht ihn. Nichts davon kommt in
   eine Datei.
8. **Transport.** Die Hülle liest selbst keine Datei, keine Umgebung und kein Netz. Sie ändert weder den Prompt noch die Teile der
   Nachricht noch die Argumente eines Werkzeugaufrufs.

Der Kern (Aufruf, Frist, Prüfung der Antwort, Zeile) ist in beiden Dateien bytegleich, wie bei der Hülle des Gate. opencode ruft jeden
Export eines Plugins auf; die Datei hat darum genau einen Export.

**Fälle (Treiber `rust/huellen/test/recall.mjs`, unter Node des Baus, nie im Produkt):** Je Harness laufen 22 Proben gegen eine
Attrappe von `such-mcp`: Erfolg, `kontext` null mit und ohne Code, fremde Zeile auf stderr, leere Antwort, Müll, ohne Zeilenende, zwei
Zeilen, fremdes Feld, Zahl statt Text, 4001 und 4000 Byte, sehr große Antwort (5 MiB), rc 1 mit Kontext, rc 64, Absturz, Hängen, fehlendes
Programm, zu große Eingabe, leerer Prompt, blockierte Ereignisschleife und ein Lauf ohne Prompt. Jede Probe prüft die Pflichten 1 bis 8:
kein Wurf, keine Sperre, kein Handler für Werkzeugaufrufe, Kontext nur aus einer gültigen Antwort, genau eine Zeile bei einem Fehler, kein
Freitext auf stderr. `rust/paket/test_bau.py` (Klasse `HuellenRecall`) führt den Treiber im Tor `paket` aus, mit Gegenproben an Kopien,
die werfen, sperren oder eine Antwort ungeprüft weitergeben.

## 5. Fassung und Änderungsprotokoll (A166)

`such-mcp hook` trägt die Fassung 1 im Feld `fassung` der Eingabe. Eine Eingabe mit einer anderen Fassung ist `brain.eingabe`. Jede
Änderung an Form, Frist oder Schwelle erhöht die Fassung und steht im Änderungsprotokoll des Pakets.

## 6. Schalter

Fassung 1 braucht keinen Schalter in `regelebenen`. Recall kommt erst nach dem Pilot. Ein Schalter wäre eine neue Option mit der
Vorgabe „aus“ (A30, A31), und neue Optionen kommen nur auf Entscheid des Betreibers (Vertrag `regelebenen`, Abschnitt 15.1). Der
Vorschlag dafür steht in OPEN B-7.

## 7. Fälle

Alle Fälle laufen ohne Harness und ohne Konto, mit einer Attrappe des Such-Sockets wie im Läufer von `such-mcp`. alt: Überschrift
„Fälle (Tabelle; Dateien erst nach der Abnahme)“.

Form der Dateien (Nachtrag des Baus): `faelle/r-NN.json` hält eine Liste `proben`. Jede Probe nennt `aufruf` (`{socket}` steht für den
Pfad der Attrappe), `stdin` (`text`, `hex` oder `vorne`/`fuell`/`hinten`/`laenge`), `attrappe` (`null` heißt: kein Socket;
`{"antwort":…}` antwortet mit einer Zeile; `{"art":"stumm"}` antwortet nie; `{"art":"schliesst"}` schließt ohne Zeile), `erwartet`
(`rc`, `stdout`, `stderr`, `anfragen`) und wahlweise `hoechstens_ms`. Der Läufer ist `such-mcp/tests/hook.rs`. Er prüft bei jeder Probe
auch die Regel von R-11. R-13 hat keine Datei: Es ist der Lauf derselben Dateien unter Windows. Der Läufer ist bisher nur unter Unix gebaut; R-13 ist
also noch nicht gelaufen (OPEN B-8, Empfänger Paket).

| Fall | Inhalt | Soll |
|---|---|---|
| R-1 | zwei Treffer über der Schwelle | rc 0, `kontext` mit zwei Zeilen; die Attrappe erhält genau `{"op":"search","query":…,"k":4}` |
| R-2 | Treffer unter 0,44 oder mehr als 0,10 hinter dem besten | nicht im Text; ohne Treffer `{"kontext":null}` |
| R-3 | Treffer ohne `cosine` | zählt nicht |
| R-4 | Antwort mit `gesperrt` 3 | `gesperrt` steht nirgends in der Ausgabe |
| R-5 | Socket fehlt; Attrappe nimmt an und antwortet nie; Antwort mit `error` | rc 0, `{"kontext":null}`, stderr `brain.socket`, `brain.frist` (nach höchstens 2500 ms) und `brain.antwort` |
| R-6 | Eingabe mit `route`, `cwd`, einem fremden Feld, doppeltem Schlüssel, `fassung` 2 | rc 0, `{"kontext":null}`, `brain.eingabe`; die Attrappe erhält keine Zeile |
| R-7 | 1 048 577 Byte auf stdin | `brain.eingabe_gross`, keine Anfrage |
| R-8 | Text mit 5000 Byte; mehrbyteiges Zeichen an der Grenze 2000 | Die Frage hat höchstens 2000 Byte und ist gültiges UTF-8 |
| R-9 | leerer Text oder nur Leerraum | keine Anfrage, `{"kontext":null}`, stderr leer |
| R-10 | Treffer mit Steuerzeichen und Zeilenumbruch in `title` oder `snippet`; Text über 4000 Byte | keine Steuerzeichen; Ende an einer Treffergrenze; höchstens 4000 Byte |
| R-11 | kein Freitext | In keiner Probe steht ein Teil von `text` mit mehr als drei Zeichen auf stderr |
| R-12 | Aufruf: `hook fallen`, `--format copilot`, fehlendes Format, weiteres Argument | rc 64, `brain.aufruf`; stdin wird nicht gelesen |
| R-13 | Gleichheit Linux und Windows | gleicher rc und gleiche Bytes auf stdout und stderr |

## 8. Gemessen und hergeleitet

**Gemessen:**
- Vertrag 4: Der Socket kennt nur `search` und `ping`. Eine Anfrage mit `route`, `kunde`, `sitzung` oder `klasse` ist ungültig. Der
  feste Pfad im Einschluss ist `/run/brain/such.sock`.
- Ein Treffer im Rang trägt `rel`, `score`, `title`, `snippet` und bei semantischem Treffer `cosine`
  (`rust/crates/rangkern/tests/faelle/paket3/erwartet/r-nur-text-ohne-kosinus.json`).
- `rust/crates/` hat kein Crate für einen Brain-Hook und kein Crate `schreibtor`. Den Recall erwähnt nur
  `rust/crates/rangkern/src/snippet.rs:12`, beim Auszug.
- Bestand im alten Stack: Abschnitt 2, aus den Hook-Einträgen und den Kopfzeilen der Skripte.
- **Recall-Hüllen im Einschluss (04.12.2026, Linux-Baurechner, bwrap-Nachbau des Profils ohne Netz, Gegenprobe zu 1.1.1.1:443:
  „Network is unreachable“; Modell-Attrappe auf 127.0.0.1, kein Konto; Attrappen von `werkbank-gate` und `such-mcp` als
  Shell-Skripte).** Fassungen: pi 1.7.0 mit jiti 2.7.0 aus `npm install --ignore-scripts` unter Node 26.8.1; opencode 1.19.5
  (`opencode-linux-x64`, sha256 wie im Vertrag `start`), Plugins aus `/etc/opencode/opencode.json` mit
  `OPENCODE_DISABLE_PROJECT_CONFIG=1`.
  - **pi, zwei `-e`:** `--no-extensions -e <gate> -e <recall>` lädt beide; `before_agent_start` kommt mit `messageType` `user`
    und den Schlüsseln `messageType`, `prompt`, `images`, `type`, `systemPromptOptions`, `systemPrompt`; danach läuft
    `tool_call` der ersten Datei. Die Nachricht mit `display: false` kommt als eigene Nachricht der Rolle `user` nach dem Prompt beim
    Modell an und steht in der Sitzungsdatei als `custom_message`. Ein Wurf in `before_agent_start` meldet pi als
    `Extension error` auf stderr und macht ohne Nachricht weiter (rc 0). Ein Wurf beim Laden der Datei und ein fehlender `-e`-Pfad
    beenden pi vor dem ersten Modellaufruf mit rc 1. Ohne `jiti` neben dem Paket lädt pi keine Datei über `-e` (`Cannot find
    module 'jiti'`, rc 1).
  - **opencode, M-B2:** Je Prompt ruft opencode einmal `chat.message` (Eingabe `sessionID`, `model`; Ausgabe `message`, `parts`
    mit dem Prompt als Teil `text`) und vor jedem Modellaufruf `experimental.chat.system.transform` (Eingabe `sessionID`, `model`;
    Ausgabe `system` mit einem Eintrag). Ein an `system` angehängter Text kommt als zweite Nachricht der Rolle `system` an, bei
    jedem Modellaufruf des Prompts, auch beim Aufruf für den Titel der Sitzung. `experimental.chat.messages.transform` hat die Eingabe
    `{}`, also keine Sitzung. Ein zusätzlicher Teil mit `synthetic` in `chat.message` kommt als Text der Nachricht des Nutzers an
    und bleibt im Gespräch. Ein Wurf in `chat.message` bricht den Prompt ab (`UnknownError`, rc 1). Keine der Marken erschien in der
    Ausgabe von `opencode run --format json`.
  - **Echte Hüllen:** In pi und opencode kommt der Kontext der Attrappe beim Modell an, und `such-mcp` erhält genau
    `hook recall --format wb` und die Zeile nach 4.2. Hängt `such-mcp`, endet der Recall nach der Frist mit genau
    `wb-recall: brain.huelle_frist` auf stderr; fehlt es, mit `wb-recall: brain.huelle_start`. In beiden Fällen läuft der
    Werkzeugaufruf weiter über die Hülle des Gate und wird erlaubt. Sperrt die Attrappe des Gate, bleibt der Aufruf trotz Kontext
    gesperrt. Kein Text des Prompts stand auf stderr.
- **copilot 1.0.116, M-B1 und M-B1b (10.12.2026, Linux-Baurechner, bwrap-Nachbau des Profils ohne Netz, Profil mit uid 0; Policy nur
  lesend an `/etc/github-copilot/policy.d/wb-gate.json`; ohne Konto über BYOK mit `COPILOT_OFFLINE=true` und Modell-Attrappe auf
  127.0.0.1; Hook-Programm der Messung über `exec`; Aufruf `copilot -p`).** Die Attrappe hat jeden Anfragekörper vollständig
  abgelegt.
  - **M-B1, Feld:** Gibt der Hook `{"additionalContext":"<Text>"}` aus, steht der Text in der dritten Nachricht der Anfrage, Rolle
    `user`, nach dem Prompt: `<Prompt>\n\n<system_reminder>\n<Text>\n</system_reminder>`. Die Nachricht der Rolle `system` enthält
    ihn nicht. In der Sitzung steht er in `transformedContent` der Nachricht der Person. Reiner Text,
    `hookSpecificOutput.additionalContext`, `systemMessage`, `context` und `message` kommen nicht an; das Log nennt dazu keinen Fehler.
    `{"modifiedPrompt":"<Text>"}` ersetzt den Prompt vollständig; der ursprüngliche Prompt fehlt in der Anfrage. Leere Ausgabe lässt
    den Prompt unverändert. Auf stdout von `copilot -p` erschien keine Ausgabe des Hooks.
  - **M-B1b, Fehlerfälle:** rc 1 und ein Absturz (`kill -9` im Hook) sperren den Prompt. copilot meldet `Policy hook from "…" execution
    failed (fail-closed)` und `Prompt blocked by hook: Policy hook failed`, `copilot -p` endet mit rc 1 und ` ! Policy hook failed`, und
    das Modell erhält keine Anfrage. Bei rc 2 läuft der Prompt weiter, und `additionalContext` kommt an. Eine überschrittene Frist
    (`timeoutSec` 3, Hook schläft 20 s) meldet `timed out; allowing processing to proceed`; der Prompt läuft ohne Kontext weiter.
    Ungültiges JSON fällt still weg; der Prompt läuft ohne Kontext weiter.

**Hergeleitet:** Schwelle und Marge gelten für das Einbettungsmodell des Produkts nur, wenn es dasselbe Modell ist. M-B1 und M-B1b
sind gemessen (oben); alt: „Ungeprüft ist, ob copilot die Ausgabe von `userPromptSubmitted` in den Kontext nimmt (M-B1).“ Ungeprüft
sind für copilot ein Kontext über mehrere Anfragen derselben Sitzung, rc 3 bis 255, andere Signale und Hooks der Nutzerebene. M-B2 ist
gemessen (oben); alt: „Für opencode 1.19.5 ist
das Ereignis nicht gemessen (M-B2).“ Ungeprüft sind die Oberfläche von pi (TUI) mit der Nachricht `display: false` und der Zeile auf
stderr sowie opencode mit fehlender Plugin-Datei. Alle Namen, Codes, Grenzen und Formate dieses Vertrags sind Festlegungen (V).

## OPEN

1. **B-1: Hüllen für den Recall** (E2 des Gate). **Entschieden** (Entscheid des Orchestrators, 04.12.2026): Weg (a), je Harness eine
   zweite Datei nur für den Recall, mit eigener sha256, Herkunft und Zeile in der Positivliste. Die Hülle des Gate bleibt klein und
   fail-closed. E2 des Gate hat dazu einen Nachtrag: „Transportieren nur zu `wb-gate`“ gilt für die Hülle des Gate; die Recall-Hülle
   ist eine eigene Hülle mit eigener Regel. Ein Fehler oder eine Frist im Recall sperrt oder erlaubt nie einen Werkzeugaufruf; er fällt
   still weg und schreibt eine Zeile. Gebaut sind die Hüllen nach 4.7 und die Zeilen im Paket. Offen ist nur die Einrichtung im Start
   (Starter, Vertrag `gate`, Abschnitt 8). alt: „Die Entscheidung liegt beim Orchestrator, weil sich E2 ändert. Bis dahin bleibt B-1
   offen, und die Einrichtung des Recall in den Hüllen wird nicht gebaut. Gebaut wird nur `such-mcp hook recall`.“ Davor: Optionen (a)
   und (b) mit Empfehlung (a).
2. **B-2: Fallenbuch.** Empfänger: Brain-Kern. Offen sind die Quelle der Fallen je Projekt über den Socket (ein neuer Vorgang in
   Vertrag 4) und das Ereignis vor einem Werkzeugaufruf. Warnung: Bei copilot lehnt ein Hook vor dem Werkzeugaufruf ab, wenn er
   abstürzt oder rc ungleich 0 liefert (Vertrag `gate`, Abschnitt 14). Ein Fallenbuch dort könnte den Harness also blockieren.
   Empfehlung: zuerst nur pi und opencode; copilot erst, wenn gemessen ist, dass es Zusatzkontext vor dem Werkzeugaufruf annimmt.
3. **B-3: Notiz-Lint.** Empfänger: Brain-Kern mit dem Schreibtor. Im Produkt schreibt nur das Schreibtor ins Wissen (Vertrag
   `schreibtor`). Empfehlung: kein Harness-Hook, sondern ein Prüfschritt im Schreibtor, der warnt und nicht sperrt.
4. **B-4: Sitzungskontext.** Empfänger: Brain-Kern mit dem Vertrag `start`. Empfehlung: kein Hook. Der Starter holt den Kontext
   außerhalb des Einschlusses über den Such-Prozess der Sitzung, gefiltert nach der Route. Er gibt ihn dem Harness über dessen eigenen
   Weg für Anweisungen, nur lesend. Grund: Der Kontext steht beim Start fest und braucht keinen Prozess im Einschluss.
5. **B-5: Schwelle und Marge.** Empfänger: Brain-Kern. Empfehlung: Der Such-Prozess kennt das Modell und wendet die Schwelle an, etwa
   als Feld der Anfrage oder als eigener Vorgang. Dann entfallen die festen Werte in 4.3.
6. **B-6: Such-Socket auf jeder Tür-Stufe.** Empfänger: Tür. Ob `/run/brain/such.sock` auf jeder Stufe im Lauf steht, legt die Tür
   fest. Ohne ihn bleibt der Recall leer.
7. **B-7: Schalter nach dem Pilot.** Empfänger: Betreiber. Vorschlag: `optionen.brain_recall`, Bereich admin, Ebenen firma, gruppe
   und nutzer, Wahrheitswert, Vorgabe `false`, Richtung `aus_strenger`.
8. **M-B1 und M-B2.** Gemessen (Abschnitt 8). M-B1: Bei copilot 1.0.116 gelangt nur `additionalContext` der obersten Ebene in den
   Kontext, als Anhang an die Nachricht der Rolle `user`; M-B1b: rc 1 und Absturz sperren den Prompt, rc 2, Frist und ungültiges JSON
   nicht (Pflichten in 4.5). M-B2: `chat.message` und `experimental.chat.system.transform`. Offen bleibt nur das Format `copilot` als
   Nachtrag (Empfänger Brain-Kern). alt: „Empfänger: Messreihe des Gate. M-B1: Gelangt die Ausgabe von `userPromptSubmitted` bei
   copilot 1.0.116 in den Kontext, und in welchem Feld? Messbar ohne Konto mit Modell-Attrappe wie bei M1. M-B2 ist gemessen (Abschnitt
   8): `chat.message` und `experimental.chat.system.transform`.“ Davor: „M-B2: Welches Ereignis der Plugin-API v1 von opencode 1.19.5 fügt Kontext vor dem
   Modellaufruf ein?“
9. **B-8: R-13 unter Windows.** Empfänger: Paket. Der Läufer `such-mcp/tests/hook.rs` ist nur unter Unix gebaut, weil die Attrappe
   einen Unix-Socket öffnet. Unter Windows baut `such-mcp` mit `hook`, aber R-13 ist nicht gelaufen. Offen ist eine Attrappe für den
   Weg unter Windows. Nachtrag des Baus; alt: ohne diesen Punkt.
10. **B-9: Recall-Datei verhindert den Start von pi.** Empfänger: Starter (G4). Fehlt die Recall-Hülle oder wirft sie beim Laden, startet
    pi nicht (Abschnitt 8). Das sperrt keinen Werkzeugaufruf, verhindert aber die Sitzung. Empfehlung: Der Starter gibt `-e <recall>` nur,
    wenn die Datei der Installation mit der sha256 ihrer Zeile vorliegt; sonst startet er pi ohne Recall und schreibt eine Zeile.

<!-- vom Bauvorgang angefuegt -->
> Hinweis: Dieser Text nennt Werkzeuge, die in diesem Klon nicht liegen: `brain` `pi`.
> Sie gehoeren zum Setup der Maschine, aus der dieser Baum stammt; hier fehlen
> sie mit Absicht. Wer sie braucht, schreibt sich seine eigenen.
> *Named here, not shipped here.*
