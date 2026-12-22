# Vertrag `unterlagen`: Form und Prüfung der Produktunterlagen

Zum Produkt gehören Sicherheitskonzept, Betriebshandbuch, Geheimnistabelle, Einrichtungsanleitung und Änderungsprotokoll (A136, A137, A166). Dieser Vertrag legt fest, wie eine Aussage über Schutz in diesen Unterlagen aussieht und wie ein Prüfer sie gegen die Außentests desselben Stands abgleicht. Er regelt die Form, nicht den Inhalt der Texte.

Herkunft: A136 der Anforderungsliste. Entscheide des Orchestrators, 17.12.2026: die Quelle der Ergebnisse, der Begriff „alter Stack“ und der Ort der Texte (Abschnitte 3, 4 und 1).

## 1. Orte

| Was | Ort |
|---|---|
| Die Texte | `rust/paket/unterlagen/*.md`; sie gehen mit dem Paket aus |
| Dieser Vertrag, der Prüfer und seine Fälle | `rust/spec/unterlagen/` |
| Die Ergebnisse der Außentests eines Stands | `aussentests.tsv` im Laufordner des Abnahmelaufs, **nicht im Repo** (Abschnitt 3) |

Ein Commit kann seinen eigenen Hash nicht nennen. Deshalb liegt die Ergebnisdatei außerhalb des Repos. Der Paketbau nimmt sie als Eingabe.

## 2. Die Aussage über Schutz

Eine Aussage über Schutz ist ein Absatz oder ein Listenpunkt, der beschreibt, wovor das Produkt schützt oder was es verhindert. Sie beginnt in fester Form mit der Kennung der Anforderung, deren Außentest sie belegt:

```text
**Schutz [A02]:** Weder ein Projekt noch eine Person schaltet das Gate ab.
- **Schutz [A07, A20]:** Ein fehlendes Geheimnis hält den Dienst an, und der Prüfbefehl nennt es.
```

- Die Kennungen stehen in eckigen Klammern, getrennt durch Komma und Leerzeichen. Eine Kennung hat die Form `A` mit zwei oder drei Ziffern (`A07`, `A136`).
- Mehrere Kennungen heißen: Jede von ihnen muss grün sein.
- Ein Absatz oder Listenpunkt mit einem **Schutzwort**, der nicht so beginnt, zählt als Aussage ohne Kennung. Schutzwörter sind, ohne Rücksicht auf Groß- und Kleinschreibung, jedes Wort, das mit `schütz`, `geschützt`, `schutz`, `verhinder` oder `verschlüssel` beginnt (schützt, Schutzweg, verhindert, Verschlüsselung), und die ganzen Wörter `sperrt` und `gesperrt`. Vor dem Treffer steht kein Buchstabe; „Datenschutz“ ist also kein Schutzwort.
- Codeblöcke (zwischen Zeilen, die mit drei Backticks beginnen) und Überschriften (Zeilen mit `#` am Anfang) zählen nicht als Aussage. Ein Schutzwort dort ist kein Befund.
- Ein Absatz endet an einer Leerzeile, einer Überschrift, einem Codeblock oder einem neuen Listenpunkt (`- `, `* `, `+ ` oder `<Zahl>. `). Jede Tabellenzeile (Zeile mit `|` am Anfang) ist ein Absatz für sich; eine Aussage über Schutz steht deshalb nicht in einer Tabelle.
- Ein Absatz oder Listenpunkt, der mit `**Schutz` beginnt, aber keine gültige Kennungsliste trägt (`**Schutz:**`, `**Schutz []:**`, `**Schutz [7]:**`), zählt ebenfalls als Aussage ohne Kennung.

Grund für die Schutzwörter: Eine Aussage über Schutz ohne feste Form soll nicht durchrutschen. Ein Text, der ein Schutzwort braucht, ohne Schutz zu behaupten, formuliert um oder setzt den Satz in einen Codeblock.

## 3. Die Ergebnisdatei `aussentests.tsv`

Tab-getrennt, UTF-8, eine Kopfzeile, danach eine Zeile je Kennung:

```text
kennung	ergebnis	lauf	beleg	commit
A02	gruen	abnahme-schritt-i	E7	<40 Hexzeichen des geprüften Stands>
```

| Spalte | Wert |
|---|---|
| `kennung` | `A` mit zwei oder drei Ziffern; jede Kennung höchstens einmal |
| `ergebnis` | `gruen`, `rot` oder `nicht_gelaufen` |
| `lauf` | Name des Laufs, 1 bis 64 Zeichen aus `[a-z0-9._-]` |
| `beleg` | Fall oder Ort des Belegs, 1 bis 200 Zeichen ohne Tab |
| `commit` | 40 Zeichen `[0-9a-f]`: der Stand, den der Lauf geprüft hat |

- Der Abnahmelauf schreibt die Datei je Stand in seinen Laufordner. Bis er das kann, trägt der Orchestrator sie aus belegten Läufen ein.
- Nur `gruen` belegt eine Aussage. `rot` und `nicht_gelaufen` belegen nichts.

## 4. Der alte Stack

Der alte Stack sind die Programme unter `app/` und `shell/` dieses Repos. Die Liste seiner Befehlsnamen entsteht aus dem Repo selbst, nie aus Namen von außerhalb (`pruefen.py alte-namen <wurzel>`):

1. Jeder Eintrag der obersten Ebene von `shell/`, der eine ausführbare Datei ist oder auf `.sh` oder `.py` endet. Von einer Datei mit Endung zählt der volle Name und der Name ohne Endung.
2. Jeder Name unter `bin` in `the previous implementation`, falls vorhanden.
3. Es bleiben nur Namen mit einem Bindestrich oder Unterstrich. Ein Name aus einem einzigen Wort ist zugleich ein allgemeines Wort oder ein Begriff des Produkts und ergäbe Fehltreffer.
4. Ein Name, der zugleich ein Programm, Crate oder Windows-Dienst des Produkts ist, fällt heraus: `name` eines Pakets oder eines `[[bin]]` unter `rust/crates/*/Cargo.toml` und jeder Name der Konstante `DIENSTE` in `rust/crates/plattform/src/einrichten.rs` (seit dem 18.12.2026; Grund: Der Dienst `wb-stelle` des Produkts trägt denselben Namen wie ein Programm des alten Stacks). alt: nur die Namen der Pakete und Programme.
5. Ein Name, der zugleich eine Rollengruppe des Pakets ist, fällt heraus (Entscheid des Orchestrators, 21.12.2026). Die Rollengruppen liest der Prüfer aus den Quellen des Pakets, nicht aus einer Liste im Prüfer: die Vorgabe `ROLLENGRUPPE=${1:-<name>}` und die Aufrufe `rollengruppe <name> …` in `rust/paket/ubuntu-26.04-x64/postinst` sowie die Liste `SN_ROLLEN="<name> …"` in `rust/paket/ubuntu-26.04-x64/preinst`. Das sind die Gruppen, die der Paketvertrag (`rust/spec/paket/README.md`, Abschnitt „Rollengruppe und Rollenprogramm“) nennt und `postinst` anlegt. Grund: Der Name `wb-hub` der Rollengruppe des MCP-Hubs ist zugleich ein Befehl unter `shell/`. Die Gruppe wird nicht umbenannt; ein Name, der nur unter `shell/` steht und in keiner dieser Quellen, bleibt ein Befund.

Ein Treffer ist der Name als ganzes Wort, mit Groß- und Kleinschreibung. Davor steht kein Zeichen aus `[A-Za-z0-9_./-]`. Dahinter steht kein Zeichen aus `[A-Za-z0-9_-]` und kein Punkt mit einem Buchstaben oder einer Ziffer dahinter. Gesucht wird im ganzen Text, auch in Codeblöcken.

## 5. Der Prüfer `pruefen.py`

```sh
python3 -I -B rust/spec/unterlagen/pruefen.py                       # die Fälle dieses Ordners (so läuft er unter gates.sh vertraege)
python3 -I -B rust/spec/unterlagen/pruefen.py pruefe --stand <commit> --unterlagen <ordner> --aussentests <tsv> --alte-namen <datei>
python3 -I -B rust/spec/unterlagen/pruefen.py alte-namen <wurzel>   # die Liste aus Abschnitt 4, ein Name je Zeile
```

`pruefe` liest jede Datei `*.md` des Ordners `--unterlagen`, in der Reihenfolge der Namen. Die Befunde:

| Code | Wann |
|---|---|
| `unterlagen.aussage_ohne_kennung` | ein Absatz oder Listenpunkt nach Abschnitt 2 ohne gültige Kennungsliste |
| `unterlagen.kennung_ohne_zeile` | eine genannte Kennung hat keine Zeile in der Ergebnisdatei |
| `unterlagen.kennung_nicht_gruen` | eine genannte Kennung steht mit `rot` oder `nicht_gelaufen` in der Ergebnisdatei |
| `unterlagen.alter_name` | ein Treffer eines Namens aus der Liste des alten Stacks |

Je Befund eine Zeile `<code> <datei>:<zeile> <wert>`, sortiert nach Datei, Zeile, Spalte und Code. `<datei>` ist der Name ohne Ordner, `<zeile>` bei einem alten Namen die Zeile des Treffers, sonst die Zeile, in der der Absatz beginnt. `<wert>` ist das ganze Wort mit dem Schutzwort oder `**Schutz`, die Kennung oder der alte Name. Am Ende eine Zeile mit den drei Zählern von A136:

```text
aussagen_ohne_kennung=<n> kennungen_ohne_gruen=<n> alte_namen=<n>
```

`kennungen_ohne_gruen` zählt die Befunde `kennung_ohne_zeile` und `kennung_nicht_gruen` zusammen.

**Exitcodes.** 0: alle drei Zähler 0. 1: mindestens ein Befund. 2: die Eingabe taugt nicht (Abschnitt 6); dann folgt kein Befund und keine Zählerzeile. 64: Aufruf falsch.

## 6. Eingaben, die nicht taugen (Exit 2)

Je eine Zeile `unterlagen.eingabe <grund>`:

| Grund | Wann |
|---|---|
| `stand_form` | `--stand` sind nicht 40 Zeichen `[0-9a-f]` |
| `ergebnis_kopf` | die Kopfzeile ist nicht genau `kennung`, `ergebnis`, `lauf`, `beleg`, `commit` |
| `ergebnis_zeile:<n>` | Zeile `<n>` hat nicht fünf Felder oder ein Feld nicht seine Form aus Abschnitt 3 |
| `ergebnis_doppelt:<kennung>` | eine Kennung steht zweimal |
| `ergebnis_anderer_stand:<n>` | der Commit von Zeile `<n>` ist nicht `--stand` |
| `ergebnis_leer` | keine Zeile nach dem Kopf |
| `unterlagen_leer` | keine Datei `*.md` im Ordner |
| `lesen:<datei>` | eine Datei fehlt oder ist kein UTF-8 |

Eine Ergebnisdatei eines anderen Stands macht den Prüfer rot. Eine Aussage gilt nur mit dem Lauf ihres eigenen Stands.

## 7. Fälle

Jeder Fall ist eine Datei `faelle/<name>.json`, mit dem erwarteten Ergebnis in `erwartet/<name>.json`:

```json
{"stand": "<40 hex>", "aussentests": "<Inhalt der tsv>", "alte_namen": ["..."], "unterlagen": {"<datei>.md": "<Text>"}}
{"exit": 1, "ausgabe": ["<Zeile>", "..."]}
```

Statt `alte_namen` darf ein Fall `wurzel` tragen: einen Scheinbaum als Objekt `{"<Pfad>": "<Text>"}`, etwa `shell/<name>` (ausführbar angelegt) und `rust/paket/ubuntu-26.04-x64/postinst`. Die alten Namen bildet dann `pruefen.py alte-namen` über diesen Baum (Abschnitt 4). Ein Fall darf dazu `stapel` tragen: den Ordner der Programme des alten Stacks im Scheinbaum (Vorgabe `shell`); die Fälle nennen einen neutralen Ordner. Der Befehl `alte-namen` hat keinen solchen Parameter und liest immer die Vorgabe, auch keine Umgebungsvariable.

Ohne Argument baut der Prüfer jeden Fall in einem eigenen temporären Ordner auf, ruft `pruefe` auf und vergleicht Exitcode und Ausgabe Zeile für Zeile. Jede Datei in `faelle/` hat ein Gegenstück in `erwartet/` und umgekehrt. Er endet mit 0, wenn jeder Fall gleich ist. Die Fälle nennen nur erfundene Namen, nie einen Namen aus `shell/`. Die Stände sind erfundene Hexfolgen, kein Commit des Repos.

Die Gegenprobe: `pruefen.py` kennt die Umgebungsvariable `UNTERLAGEN_MUTANT` (nur zur Gegenprobe). `U1` übersieht Aussagen ohne Kennung, `U2` nimmt `nicht_gelaufen` als grün, `U3` prüft den Commit der Zeilen nicht, `U4` findet keinen alten Namen in Codeblöcken, `U5` nimmt keine Rollengruppe des Pakets aus (Abschnitt 4, Regel 5). Jede Mutante macht mindestens einen Fall rot.

## 8. Was dieser Vertrag nicht regelt

- Den Inhalt der Texte. Welche Aussage im Sicherheitskonzept steht, folgt aus den grünen Kennungen des Stands.
- Die Geheimnistabelle selbst. Sie entsteht aus der Tabelle des Installers (A07) und wird mit ihr verglichen (A137). Bis A07 im Code steht, bleibt ihr Text das letzte Stück der Unterlagen.
- Ob der Abnahmelauf die Ergebnisdatei richtig füllt. Das prüft der Abnahmelauf.

## OPEN

- **OPEN 1:** Der Paketbau (`rust/paket/bau.py`) ruft `pruefe` mit der Ergebnisdatei des Stands auf und liefert die Texte aus. Das gehört zum Paketbau und folgt als eigener Schritt.
- **OPEN 2:** Der Abnahmelauf schreibt `aussentests.tsv` in seinen Laufordner. Bis dahin trägt der Orchestrator sie ein.

<!-- vom Bauvorgang angefuegt -->
> Hinweis: Dieser Text nennt Werkzeuge, die in diesem Klon nicht liegen: `wb-hub` `wb-stelle`.
> Sie gehoeren zum Setup der Maschine, aus der dieser Baum stammt; hier fehlen
> sie mit Absicht. Wer sie braucht, schreibt sich seine eigenen.
> *Named here, not shipped here.*
