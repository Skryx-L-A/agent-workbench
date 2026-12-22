# Vertrag `wissensquellen`: bestehende Wissensspeicher anschließen

Stand 21.12.2026, **Entwurf**. Es gibt die Bibliothek `wissensquellen` und kein Programm. Dieser Stand enthält den Vertrag, das
Schema `wissensquellen.schema.json`, die Referenz `referenz.py`, den Fallbauer `bau-faelle.py`, die sichtbaren Fälle unter
`faelle/` und `erwartet/`, die Fälle, deren Bau ein späterer Schritt liefert, unter `faelle-ausstehend/` und
`erwartet-ausstehend/`, und die Prüfung `pruefen.py`. Verdeckte Fälle und Mutanten folgen mit dem Bau.
Nachtrag 21.12.2026: Untergrenze je Art und Ort (4.5, 4.6, 12.2), Bewertung mit sieben Qualitaetsklassen und Aktionen (7.2),
Qualitaet und Datenklasse getrennt (7.5). Die Begriffe sind getrennt: Datenklasse für Quelle und Tore, Qualitaetsklasse für die Bewertung.
Zweiter Nachtrag 21.12.2026, mehrere Speicher: Kennungsbereiche nur zwischen Quellen derselben Art (4.4, Q17), Standardport
`:443` (4.4, Q19), Grenze je Datei (4.7, Q23), `werkzeug-gesperrt` und `doppelter-ursprung` (5, Q20, Q21), Lese-Ergebnis
(6.2, Q21), gleicher Inhalt in zwei Quellen (7.6, Q18), der Adapter `git-repo` (8.2, Q23), die Klon-Pflege (8.3, Q22), der Adapter `wiki` (8.4, Q21) und der Bereich
einer Einheit als Überschriftenpfad (7.2, Q24).

Anforderung des Betreibers, wortgetreu: „jeder muss seinen eigenen schon existierenden wissensspeicher auch anschließen
können, auch mehrere und unterschiedliche.“ In der Anforderungsliste ist dafür keine Kennung belegt; dieser Vertrag legt die
Regeln darum als (V) fest. „(V)“ heißt: in diesem Vertrag festgelegt. „(H)“ heißt: aus einem anderen Vertrag hergeleitet,
vor allem aus `datentor` (A32, A34, A35, A49, A50 bis A52) und `uebergang` (A57).

**Sperre:** Kein anderes Crate nutzt die Wege der Bibliothek, die lesen oder einstufen, bis die Punkte 10 bis 12 aus Abschnitt 12
geschlossen sind.

## 1. Schnitt und Abgrenzung

Eine Person meldet ihre bestehenden Wissensspeicher als **Quellen** an, mehrere und von verschiedener Art. Dieser Vertrag
regelt nur fünf Dinge: die Anmeldung, die Datenklasse und den Kunden jedes gelesenen Stücks, das Lesen und Schreiben je Quelle,
die Übergaben an die Stufen dahinter und den ersten Adapter. Er rechnet keine Rangfolge, baut keinen Index, wandelt kein
Dokument und bewertet nichts.

| Vertrag | Regelt | Was dieser Vertrag davon nimmt oder liefert |
|---|---|---|
| `datentor` (Vertrag 3) | `darf(einheit, route, kunde)`: Klassenachse und Kundenachse, D4 bis D17 | liefert je Stück die Einheit `{datenklasse, kunde}` an `darf`; kein zweiter Klassenweg, kein eigenes Urteil über Routen |
| `datentor klassen` | Vererbung nach Ort, Aufteilen, Herabstufen | nichts; dieser Vertrag senkt nie |
| `datentor person` | Leseklasse der Person | nichts; sie gilt zusätzlich nach `darf` |
| `klassenerbe` | Erbe einer geschriebenen Einheit von ihren Quellen | liefert die Datenklasse der Quelle, aus der ein Agent liest; das Erbe rechnet `klassenerbe` |
| `uebergang` | Regeldatei (Ordner → Feld `klasse`, Format von `uebergang`) und Klassenstand des eigenen Vaults | liest die Regeldatei (3.4) für einen angeschlossenen Vault, schreibt sie nie |
| `such-socket` (Vertrag 4) | Suche je Sitzung, Tor vor der Ausgabe, nur die Zahl gesperrter Treffer ans Modell | liefert Treffer mit Herkunft; das Tor vor der Ausgabe bleibt dort |
| `braind` | Brain-Dienst, HTTP, Chat, Schreibweg des eigenen Wissensspeichers | nichts; eine fremde Quelle ist kein Raum von `braind` |
| `schreibtor` | jedes Schreiben in den eigenen Wissensspeicher | nichts; Schreiben in eine fremde Quelle ist ein Werkzeugaufruf (Abschnitt 6) |
| `mcp-hub`, `halter`, `git-adapter` | MCP-Server einer Sitzung, Schlüssel außerhalb der Sitzung, Git über HTTPS | eine MCP-Quelle nennt einen Server des Hubs; Zugangsdaten liegen nur beim Halter |
| Stufen dahinter | Aufbereiten, Bewerten, Indizieren, Suchen, Nachsortieren | nur die Übergaben in Abschnitt 7; über ihr Inneres regelt dieser Vertrag nichts |

## 2. Begriffe

- **Quelle:** ein angeschlossener Speicher, ein Eintrag der Quellendatei, benannt mit einem Schlüssel in der Schlüsselform
  von Vertrag 3 (`^[a-z0-9][a-z0-9._-]{0,63}$`).
- **Art:** eine der acht Arten aus Abschnitt 3. Die Art legt Zugang, Bereichsart, Fundstelle und Schreibbarkeit fest.
- **Bereich:** ein Teil einer Quelle, den die Quelle selbst kennt: ein Ordner, ein Wiki-Bereich, ein Projekt, eine Sammlung.
  Ein **Pfadbereich** deckt einen Ordner nach ganzen Teilen (`kunden/brot` deckt `kunden/brot/x`, nicht `kunden/brotkorb`).
  Ein **Kennungsbereich** gilt nur für genau seine Kennung, byte-genau wie D14.
- **Auswahl `nur`:** die Bereiche, die die Person aus einer Quelle liest. Fehlt sie, liest die Person die ganze Quelle.
- **Stück:** was die Quelle liefert, etwa eine Datei, eine Seite, ein Ticket oder ein Punkt eines Index. Jedes Stück wird zu
  einer Einheit `{datenklasse, kunde}` für `darf`.
- **Datenklasse:** die Stufe eines Stücks in der Vorgabe (Quelle, Bereich, Regeldatei, Kopf oder Untergrenze). Nur sie entscheidet
  am Tor, was eine Person sieht.
- **Qualitaetsklasse:** das Urteil über den Inhalt eines Stücks aus der Bewertung (7.2). Sie ändert nie die Datenklasse (7.5).

## 3. Die acht Arten

| `art` | Speicher | Zugang | Bereich | Fundstelle (Pflicht, wahlweise) | Schreiben |
|---|---|---|---|---|---|
| `markdown-vault` | persönlicher Markdown-Vault in Git, mehrere je Person | `git` | Pfad | `repo`, `pfad`, `commit`; `zeilen` | ausdrücklich |
| `wiki` | Firmen-Wiki über MCP | `mcp` | Kennung (Bereich) | `seite`, `revision` | ausdrücklich |
| `tickets` | Ticketsystem über MCP | `mcp` | Kennung (Projekt) | `ticket`; `kommentar` | ausdrücklich |
| `planung` | Projektplanung über MCP | `mcp` | Kennung (Projekt) | `element` | ausdrücklich |
| `dokumentablage` | Dokumentablage in einer Versionsverwaltung (Office, PDF) | `versionsverwaltung` | Pfad unter `wurzel` | `pfad`, `revision` | ausdrücklich |
| `git-repo` | Git-Repos (Code, README, Wiki) | `git` | Pfad | `repo`, `pfad`, `commit`; `zeilen` | ausdrücklich |
| `vektorindex` | vorhandener Vektorindex auf einem Firmenserver | `index` | Kennung (Sammlung) | `sammlung`, `punkt`, `dokument` | nie |
| `fachportal` | öffentliches Fachportal über MCP | `mcp` | keiner | `url`, `stand` | nie |

Ein Index ist abgeleitet; ein Schreiben dort änderte Treffer ohne Quelle. Ein öffentliches Portal gehört niemandem im Haus.
Darum sind beide nie beschreibbar (V).

## 4. Anmeldung: die Quellendatei

### 4.1 Form

Jede Person hat eine Quellendatei. Sie liegt außerhalb jeder Quelle, im Zustand der Person; den Pfad legt der Betrieb fest
(Abschnitt 12, Entscheid 1). Nur die Person ändert ihre Quellendatei.

```json
{"fassung": 1,
 "quellen": {
  "notizen":  {"art": "markdown-vault", "ort": {"repo": "https://git.example.org/person-a/notizen.git", "zweig": "main"},
               "regeldatei": "/srv/regeln/notizen.json"},
  "tagebuch": {"art": "markdown-vault", "ort": {"repo": "/home/person-a/tagebuch", "zweig": "main"}, "datenklasse": "vertraulich"},
  "wiki":     {"art": "wiki", "ort": {"server": "wiki"}, "datenklasse": "intern",
               "bereiche": {"BROT": {"datenklasse": "kundendaten", "kunde": "k-brot"}, "OFFEN": {"datenklasse": "oeffentlich"}}},
  "tickets":  {"art": "tickets", "ort": {"server": "tickets"}, "datenklasse": "intern", "schreiben": true},
  "planung":  {"art": "planung", "ort": {"server": "planung"}, "nur": ["P1", "P2"]},
  "ablage":   {"art": "dokumentablage", "ort": {"server": "https://dokumente.example.org/ablage", "wurzel": "abteilung"},
               "datenklasse": "intern"},
  "code":     {"art": "git-repo", "ort": {"repo": "https://git.example.org/team/werkzeug.git", "zweig": "main"}, "datenklasse": "intern"},
  "index":    {"art": "vektorindex", "ort": {"server": "https://index.example.org"}, "datenklasse": "vertraulich"},
  "portal":   {"art": "fachportal", "ort": {"server": "fachportal"}, "datenklasse": "oeffentlich"}}}
```

| Feld je Quelle | Pflicht | Bedeutung |
|---|---|---|
| `art` | ja | eine Art aus Abschnitt 3 |
| `ort` | ja | Ort nach Zugang (4.2) |
| `datenklasse` | nein | Datenklasse der Quelle, ein Schlüssel aus `klassen` der Vorgabe; fehlt sie, gilt die Vorgabestufe (A35, H) |
| `kunde` | nein | Kunde der ganzen Quelle, ein Schlüssel aus `kunden` der Vorgabe |
| `bereiche` | nein | Bereich → `{"datenklasse", "kunde"?}`; nicht beim Fachportal |
| `nur` | nein | Auswahl, eine nicht leere Liste ohne Doppel; nicht beim Fachportal |
| `regeldatei` | nein | nur `markdown-vault`: absoluter Pfad einer Regeldatei nach `uebergang` 3.4; schließt `datenklasse` und `bereiche` aus |
| `schreiben` | nein | Vorgabe `false` |
| `an` | nein | Vorgabe `true`; `false` schaltet die Quelle ab, ohne sie zu löschen |

Die Datenklassen sind die Schlüssel der Vorgabe (Vertrag 3, Abschnitt 2), von der niedrigsten bis zu der höchsten, etwa `intern`
bis `kundendaten`. Alte Namen wie `INTERNAL` oder `CUSTOMER` sind keine Datenklassen der Vorgabe und machen die Datei ungültig.

### 4.2 Ort je Zugang

| Zugang | Felder | Form |
|---|---|---|
| `git` | `repo`, `zweig` | `repo` ist eine URL `https://host[:port]/pfad` ohne Anfrage und Anker oder ein absoluter Pfad; `zweig` ist ein Zweigname ohne `..`, `//` und `.lock` am Ende |
| `mcp` | `server` | der Schlüssel eines Servers im MCP-Hub der Sitzung |
| `versionsverwaltung` | `server`, `wurzel` | `server` wie `repo` als URL; `wurzel` ist `""` oder ein relativer Pfad |
| `index` | `server` | URL wie oben |

- **Keine Zugangsdaten im Ort (V):** Ein Name oder Kennwort vor `@` in einer URL macht die Datei ungültig, gleich welches
  Schema die URL hat. Zugangsdaten liegen nur beim Halter.
- **Eine Schreibweise je URL (V):** Eine URL im Ort ist kanonisch; eine andere Schreibweise ist `ort-form` und wird nicht umgerechnet,
  denn die Untergrenze (4.5) vergleicht Orte. Nicht kanonisch sind: ein Port mit führender Null, Port 0 oder über 65535, ein leerer
  Teil im Host oder ein Punkt an seinem Ende, ein leerer Teil im Pfad, `.` und `..` (auch kodiert). Ein Zeichen, das im Pfad einer URL
  wörtlich stehen darf (Buchstabe, Ziffer und `-._~!$&'()*+,;=:@`), steht nie in Prozentkodierung; jedes andere steht immer darin, als
  UTF-8 mit großen Hexziffern (`B%C3%BCro`). Kodierte `/`, `\` und Steuerzeichen sind verboten. Erlaubt und für den Vergleich
  weggerechnet sind nur: Großbuchstaben im Host, `:443`, ein `/` am Ende und bei Git `.git` am Ende.
- `wurzel` ist der Pfad im Klartext, ohne Kodierung; der Adapter kodiert ihn beim Aufruf.
- Git über SSH (`git@host:pfad`) und `http://` sind kein Ort dieses Vertrags; Git läuft über HTTPS wie in `git-adapter`.

### 4.3 Prüfung

Die Quellendatei ist gültig, wenn keine dieser Bedingungen zutrifft. Geprüft wird in dieser Reihenfolge, je Bedingung über
alle Quellen nach den UTF-8-Bytes ihres Schlüssels; der erste Grund gilt. Jede Bedingung läuft über alle Quellen, ehe die nächste
an der Reihe ist: Zugangsdaten in einer späteren Quelle gehen einem Fehler der Ortsform in einer früheren vor. Ausgabe bei
Verstoß: Exit 5 `{"gueltig": false, "grund", "quellen"}`; `quellen` nennt **alle** vom ersten Grund betroffenen Schlüssel, sortiert
nach ihren UTF-8-Bytes. Ein Verstoß, der die ganze Datei trifft (kein Objekt, falsche Schlüssel oben, `fassung` kein ganzer Wert), nennt keine Quelle.

1. `form`: ein unbekannter oder fehlender Pflichtschlüssel, ein falscher Typ, ein Quellschlüssel nicht in Schlüsselform, ein
   Bereich ohne `datenklasse`, eine leere Auswahl oder eine Auswahl mit Doppel.
2. `fassung`: `fassung` ist nicht `1`.
3. `art-unbekannt`.
4. `zugangsdaten-im-ort`.
5. `ort-form`: Felder des Orts passen nicht zum Zugang, oder ein Wert hat nicht die Form aus 4.2; `regeldatei` ist kein
   absoluter Pfad.
6. `datenklasse-unbekannt`: die Datenklasse der Quelle oder eines Bereichs steht nicht in `klassen` der Vorgabe.
7. `kunde-unbekannt`: ein Kunde steht nicht in `kunden` der Vorgabe.
8. `bereiche-nicht-moeglich`: ein Fachportal mit `bereiche` oder `nur`.
9. `bereich-form`: ein Pfadbereich oder Pfad der Auswahl hat nicht die Pfadform von `uebergang` (kein leerer Teil, kein `.`,
   `..`, `\` oder Steuerzeichen) oder liegt in einem gesperrten Ordner (`90-secrets`, `_meta`, ein Punktordner; nach
   Unicode-Faltung); eine Kennung ist leer, länger als 200 Zeichen, hat ein Steuerzeichen oder Leerraum am Rand.
10. `regeldatei-nur-vault`.
11. `regeldatei-ausschliesslich`: `regeldatei` zusammen mit `datenklasse` oder `bereiche`.
12. `kunde-widerspruch`: die Quelle hat einen Kunden, und ein Bereich nennt einen anderen.
13. `schreiben-nicht-moeglich`: `schreiben: true` bei einem Vektorindex oder Fachportal.
14. `doppelt` oder `ueberlappend` (4.4).
15. `ort-fremd` und `fremde-aenderung`: Lage und Änderer der Datei nach 4.6, nur wenn die Angabe gesetzt ist.

Schlüssel, Kennungen, Zweige, Orte und Zeitpunkte enden nie auf einen Zeilenumbruch: Ein Wert wie `"wiki\n"` hat nicht die Form.

Kein JSON, kein Objekt oder ein doppelter Schlüssel ist Exit 3 `unlesbar`, nicht Exit 5. Ein Quellschlüssel zweimal ist ein
doppelter Schlüssel und darum Exit 3.

### 4.4 Doppelte und überlappende Quellen (Q6)

Zwei Quellen derselben Person **teilen einen Ort**, wenn ihr Zugang gleich ist und ihr Ort nach Normalisierung gleich ist.
Normalisiert werden URLs so: Schema und Host klein, der Standardport `:443` weg (Q19), `/` am Ende weg, dann `.git` am Ende weg.
`https://git.example.org:443/a/b.git` und `https://GIT.example.org/a/b` sind darum derselbe Ort; ein anderer Port (`:8443`) ist ein
anderer Ort. Der Zweig zählt nicht: Zwei Zweige desselben Repos sind dieselbe Quelle (V), weil derselbe Text sonst zwei
Datenklassen haben könnte. Ein Server eines MCP-Hubs ist ein Schlüssel und wird nicht normalisiert.

Bei einer Dokumentablage bilden `server` und `wurzel` **einen** Pfad: Der Ort ist nur Schema, Host und Port, und der entschlüsselte
Pfad aus `server` steht vor `wurzel`. `https://d.example.org/ablage` mit `personal` und `https://d.example.org` mit `ablage/personal`
sind darum dasselbe. `.git` am Ende hat hier keine Bedeutung.

Teilen zwei Quellen einen Ort, ist ihre **Abdeckung** zu vergleichen. Bei Pfadbereichen ist sie die Liste der Pfade der Auswahl
unter dem Pfad aus `server` und `wurzel` (ohne Auswahl dieser Pfad selbst); zwei Abdeckungen überlappen, wenn ein Pfad den anderen nach ganzen Teilen
deckt. Bei Kennungsbereichen ist sie die Menge der Auswahl oder „alles“; sie überlappen, wenn eine „alles“ ist oder die
Mengen sich schneiden. Gleiche Abdeckung heißt `doppelt`, sonst `ueberlappend`. Der Grund der Anmeldung ist der des ersten Paares in der Reihenfolge der
Schlüssel; `quellen` nennt alle Quellen, die in einem Paar mit diesem Grund stehen.

**Kennungsbereiche gelten nur innerhalb einer Art (Q17).** Die Namensräume der Bereiche eines Wikis und der Projekte eines
Ticketsystems sind verschieden. Darum werden Quellen mit Kennungsbereichen (und das Fachportal ohne Bereiche) nur mit Quellen
**derselben Art** verglichen. Ein Wiki und ein Ticketsystem auf demselben MCP-Server ohne `nur` sind erlaubt. Zwei Quellen
derselben Art auf demselben Server ohne getrennte Auswahl bleiben `doppelt` oder `ueberlappend`. Pfadbereiche werden weiter
über Arten hinweg verglichen: Ein Vault und ein `git-repo` auf demselben Repo überlappen, wenn sich ihre Pfade decken.

Eine Überlappung ist ein Fehler der Anmeldung, kein still zusammengeführter Stand (V): Ein Stück hätte sonst zwei Datenklassen,
zwei Herkünfte und zwei Bewertungen. Zwei Quellen auf demselben Ort mit getrennter Auswahl sind erlaubt. Quellen
verschiedener Personen werden nicht verglichen; jede Person hat ihre eigene Quellendatei. Dieselbe Quelle unter zwei
Adressen, die die Normalisierung nicht gleichsetzt (URL gegen Pfad, ein Spiegel), erkennt die Probe (Abschnitt 5, Q20).

### 4.5 Untergrenze je Art und je Ort (Q14)

Admins setzen in den Regelebenen je Art und je Ort einer Quelle eine Untergrenze der Datenklasse (Vertrag `regelebenen`,
Abschnitt 15.26). Dieser Vertrag nimmt sie als Eingabe `untergrenzen` entgegen; sie steht nicht in der Quellendatei.

- Form: `{"arten": {"<art>": "<datenklasse>"}, "orte": [{"zugang": "<zugang>", "ort": "<ort>", "datenklasse": "<datenklasse>"}]}`.
  Beide Teile sind optional. Ohne `untergrenzen` gilt keine Untergrenze.
- Ort: dieselbe Gleichheit wie 4.4 (Zugang und normalisierter Ort). Der Ort einer Untergrenze hat die Form aus 4.2 (bei `git` URL oder
  absoluter Pfad, bei `mcp` ein Schlüssel, sonst eine URL); eine andere Schreibweise träfe nie eine Quelle und ist
  `untergrenze-form`.
- **Groß und klein:** Nur für diesen Vergleich werden der Pfad einer URL und der Pfad einer Dokumentablage gefaltet (NFKC,
  Kleinschreibung nach Unicode, NFKC), denn viele Server unterscheiden Groß und Klein nicht. Das kann nur heben. Unterscheiden sich
  zwei Untergrenzen nur darin, zählt die höhere. Für `doppelt` und `ueberlappend` (4.4) wird nicht gefaltet. Damit umgeht eine
  andere Schreibweise desselben Hosts und Pfads die Untergrenze nicht.
- **Lokaler Pfad:** Ein lokaler Pfad einer git-Quelle kann ein Klon jedes geschützten Repos sein. Nennen die Untergrenzen genau
  diesen Pfad (byte-genau, nur `/` am Ende zählt nicht), gilt seine Untergrenze. Sonst gilt die **strengste** aller Untergrenzen für Orte mit
  Zugang `git`. Das Remote des Klons zählt nicht, denn die Person kann es ändern.
- **Dokumentablage:** Verglichen wird der ganze Pfad aus `server`, `wurzel` und dem Pfad des Stücks (4.4). Eine Untergrenze gilt für
  ihren Ort und alles darunter, nach ganzen Teilen. Liegt die angemeldete Wurzel über einem geschützten Ort, gilt dessen
  Untergrenze für die Stücke darunter. Treffen mehrere zu, zählt die höchste.
- **Was der Ort nicht erkennt:** ein Repo unter einem anderen Namen des Hosts und einen Spiegel unter einer anderen URL. Das ist ein
  anderer Ort, keine andere Schreibweise. Wo das möglich ist, setzen die Admins die Untergrenze je Art; sie gilt an jedem Ort.
- Gründe: `untergrenze-form` (unbekannte Art oder Zugang, ein Schlüssel fehlt, ein Ort ohne die Form seines Zugangs, ein Ort steht
  zweimal) und
  `untergrenze-datenklasse-unbekannt` (eine Datenklasse steht nicht in `klassen`). Die Stelle liefert dann nichts.
  Geprüft wird in fester Reihenfolge: zuerst die Arten nach den UTF-8-Bytes ihres Schlüssels (je Art erst die Art, dann ihre
  Datenklasse), dann die Orte in der Reihenfolge der Liste (je Ort erst die Form, dann die Datenklasse, dann die Doppelung). Der
  erste Fehler gibt den Grund.
- Wirkung beim Einstufen (6.1): Liegt die Datenklasse nach Schritt 4 unter der Untergrenze, wird sie auf die Untergrenze
  gehoben (Herkunft `untergrenze`). Gelten eine Untergrenze der Art und eine des Ortes, zählt die höhere (V). Eine
  Untergrenze senkt nie.
- Kunde: Die Untergrenze hebt keine Kundenregel auf und setzt keinen Kunden. Schritt 5 bleibt unberührt.
- Die Person kann eine Untergrenze nicht lockern; sie liegt bei den Admins. An welchen Orten sie gilt, steht oben.

### 4.6 Zustand der Quellendatei (Q15)

Eingabe `zustand`: `{"ort": <Ort der Datei>, "ort_soll": <Ort im Zustand der Person>, "person": <Pseudonym>, "geaendert_von": <Pseudonym oder null>}`.

- Ist `ort` und `ort_soll` gesetzt und verschieden: `ort-fremd`.
- Ist `geaendert_von` gesetzt und nicht gleich `person`: `fremde-aenderung`.
- Fehlt eine Angabe (`null`), ist nichts prüfbar und es gibt keinen Grund (falls prüfbar, V).
- Die Prüfung gilt bei der Anmeldung (4.3, Stufen 15 und 16). Die Lese-Formen übernehmen eine gültige Anmeldung; siehe 12, Offen 6.

### 4.7 Grenze je Datei (Q23)

Admins setzen je Art und je Ort einer Quelle die größte Datei, die gelesen wird. Wie die Untergrenze (4.5) ist die Grenze eine
Eingabe `grenzen` und steht nicht in der Quellendatei; die Person kann sie nicht ändern. Sie ist ein eigenes Feld und gehört
nicht in den Weg der Untergrenze, weil sie eine Zahl ist und eine andere Regel hat (siehe unten). Die Firmendatei trägt sie als Schlüssel
`wissensquellen.grenzen` (Vertrag `regelebenen`, Abschnitt 15.27); `regelebenen` gibt den Wert der Firma unverändert als Eingabe
`grenzen` weiter, den Rang von Ort und Art rechnet nur dieser Vertrag.

- Form: `{"arten": {"<art>": {"datei_max": <Zahl>}}, "orte": [{"zugang": "<zugang>", "ort": "<ort>", "datei_max": <Zahl>}]}`. Beide
  Teile sind optional. `datei_max` ist eine ganze Zahl in Byte. Ort: dieselbe Gleichheit wie 4.4.
- Vorgabe ohne Eintrag: 1 MiB (1048576 Byte). Zulässig sind Werte von 1024 (1 KiB) bis 16777216 (16 MiB). Die Untergrenze von
  1 KiB verhindert, dass ein falscher Wert jede Datei abweist. Die Obergrenze von 16 MiB hält den Speicher eines einzelnen Lesens
  klein genug, damit ein falscher Wert den Prozess nicht erschöpft.
- **Der engere Ort gilt:** Gilt für eine Quelle eine Grenze ihres Orts, zählt sie; sonst die ihrer Art; sonst die Vorgabe. Das ist
  nicht die Regel der Untergrenze (dort gilt die höhere), denn eine Grenze darf an einem bestimmten Ort bewusst höher oder niedriger
  liegen als für die Art.
- Gründe: `grenzen-form` (unbekannte Art oder unbekannter Zugang, ein Schlüssel fehlt oder ist unbekannt, ein Wert ist keine ganze
  Zahl im Bereich von 64 Bit mit Vorzeichen, ein Ort steht zweimal) und `grenzen-wert` (ein Wert liegt außerhalb von 1024 bis
  16777216). Die Stelle liefert dann nichts. Geprüft wird wie bei 4.5: zuerst die Arten nach den UTF-8-Bytes ihres Schlüssels (je
  Art erst die Form, dann der Wert), dann die Orte in der Reihenfolge der Liste (je Ort erst die Form, dann der Wert, dann die
  Doppelung). Der erste Fehler gibt den Grund.
- Wirkung: Eine Datei über der Grenze wird ausgelassen (Grund `zu-gross`) und nie zum Teil gelesen. Die Grenze wirkt in dieser
  Fassung beim Adapter `git-repo` (8.2); eine Grenze für eine andere Art ist gültig und ohne Wirkung.

## 5. Verbindung (Q13)

Nach der Form prüft der Adapter jede Quelle mit einer Probe: erreichbar, lesbar, schreibbar. Der Status je Quelle:

| Status | Wann (erste zutreffende Zeile) |
|---|---|
| `aus` | `an: false` |
| `server-unbekannt` | eine MCP-Quelle nennt einen Server, den der Hub der Sitzung nicht führt |
| `werkzeug-gesperrt` | eine MCP-Quelle braucht zum Lesen ein Werkzeug, das der Hub sperrt (Q21) |
| `nicht-erreichbar` | die Probe erreicht den Ort nicht |
| `keine-leserechte` | die Probe kann nicht lesen |
| `doppelter-ursprung` | eine andere Quelle mit kleinerem Schlüssel hat denselben Ursprung und eine überlappende Abdeckung (Q20) |
| `bereit` | sonst |

- Eine Quelle fällt allein aus. Die übrigen bleiben bereit; eine Suche nennt die fehlende Quelle, statt still weniger zu
  liefern.
- **`werkzeug-gesperrt` (Q21):** Der Hub sperrt ein Werkzeug, dessen Beschreibung sich geändert hat. Die Eingabe `gesperrt` nennt
  die Quellen, die davon betroffen sind. Der Status gilt nur für Quellen über MCP und steht nach `server-unbekannt`. `keine-leserechte`
  wäre falsch: Das Recht fehlt nicht, das Werkzeug ist gesperrt.
- **`doppelter-ursprung` (Q20):** Der **Ursprung** einer git-Quelle ist die sortierte Menge der Wurzel-Commits des Repos. Die
  Probe liefert ihn mit. Er erkennt dasselbe Repo unter zwei Adressen, die 4.4 nicht gleichsetzt (eine URL und ein lokaler Pfad,
  ein Spiegel). Verglichen werden nur git-Quellen, die bis zu dieser Zeile `bereit` wären und einen bekannten Ursprung haben
  (eine nicht leere Menge ganzer Commits; sonst ist er unbekannt und wird nicht verglichen). Haben zwei Quellen denselben
  Ursprung und überlappende Abdeckung nach 4.4, bekommt die mit dem später sortierten Schlüssel den Status
  `doppelter-ursprung`; die erste bleibt `bereit`. Die Ausgabe nennt beide: der Eintrag der zweiten trägt `doppelt_von` mit dem
  Schlüssel der ersten. Bei mehr als zwei Quellen zählt jede mit der ersten, die bereit bleibt. Ein Fork mit denselben Wurzeln
  wird ebenso erfasst; die Abhilfe ist eine getrennte Auswahl `nur`.
- Wirksames Schreiben heißt: Status `bereit`, `schreiben: true` und die Probe kann schreiben. Fehlt das Schreibrecht, ist die
  Quelle bereit und nur lesbar.
- Die Probe nutzt die Zugangsdaten des Halters; die Quellendatei enthält keine.

## 6. Lesen, Schreiben und Tore je Quelle (Q5, Q8)

- **Nur Lesen als Vorgabe.** Ohne `schreiben: true` bietet der Adapter keine schreibende Operation an. Mit `schreiben: true`
  ist jedes Schreiben ein Werkzeugaufruf über den MCP-Hub oder den Git-Weg des Halters, und die Entscheidungsstelle entscheidet
  jeden Aufruf; dieser Vertrag gibt keine Freigabe.
- **Tor je Quelle.** Jedes Stück geht einzeln mit der Einheit aus Abschnitt 6.1 an `darf`. Eine Quelle, die aus ist,
  außerhalb der Auswahl liegt oder deren Regeldatei fehlt, liefert nichts.

### 6.1 Einstufen eines Stücks (Q3, Q4, Q7)

1. Ist die Quelle nicht angemeldet: `quelle-unbekannt`. Ist sie aus: `quelle-aus`.
2. Pfadarten brauchen den Pfad des Stücks, Kennungsarten seinen Bereich oder `null`, das Fachportal nichts; sonst
   `anfrage-form`. Ein Pfad in einem gesperrten Ordner: `pfad-gesperrt`. Pfade einer Dokumentablage sind relativ zu `wurzel`.
3. Mit Auswahl muss das Stück darin liegen, sonst `ausserhalb-auswahl`. Ein Stück ohne Bereich liegt in keiner Auswahl.
4. **Datenklasse.** Mit Regeldatei: Eintrag mit dem längsten Präfix nach ganzen Teilen für den Ordner des Stücks (U2 von
   `uebergang`), sonst `vorgabe` der Regeldatei; Herkunft `regeldatei`. Ohne Regeldatei: der passende Bereich (Pfad: längster
   Präfix; Kennung: genau), Herkunft `bereich`; sonst die Datenklasse der Quelle, Herkunft `quelle`; sonst die Vorgabestufe,
   Herkunft `vorgabestufe`. Ein Bereich darf unter der Quelle liegen; so ist ein offener Bereich eines internen Wikis möglich.
5. **Kunden gehen vor.** Der Kunde ist die Vereinigung aus Kunde der Quelle, Kunde des Bereichs und Kunden des Eintrags der
   Regeldatei. Kein Kunde ergibt `null`, genau einer diesen, mehrere den leeren Text. Ein leerer Text sperrt `darf` auf jeder
   Route (D14, D8). Kein Bereich und keine Datenklasse heben einen Kunden auf.
6. Die Einheit `{datenklasse, kunde}` geht an `darf` mit der Route der Sitzung. Die Vorgabestufe wird hier beim Einlesen gesetzt,
   nie im Tor (Vertrag 3, Nachtrag 18.12.2026, Punkt 2).

Die Regeldatei wird geprüft: `fassung: 1`, `vorgabe` und jede Klasse (Feld `klasse` je Ordner, Format von `uebergang` 3.4) in `klassen` der Vorgabe, jeder Pfad in Pfadform. Sonst
`regeldatei-ungueltig`, und die Quelle liefert nichts. Fehlt sie: `regeldatei-fehlt`. Der Leser nimmt genau die Felder von
`uebergang` 3.4 an (`fassung`, `klassen_sha256`, `vorgabe`, `altklassen` mit genau den vier alten Namen, `altkunden`, `ordner`; je Ordner
`klasse`, `kunden` ohne Doppel und leere Namen, `herkunft` `zuordnung` oder `ist-stand`, wahlfrei `senken: true`), keinen unbekannten
Schlüssel und keinen gesperrten Pfad; eine Datei über 1 MiB ist ungültig. Er ist strenger als nötig und lehnt im Zweifel ab.

### 6.2 Lese-Ergebnis einer Quelle (Q21)

Ein Lesen, das auf halbem Weg endet (das Paging bricht ab, eine Frist läuft ab, die Quelle antwortet mit einer Ratenbegrenzung,
eine Grenze des Laufs ist erreicht, der Hub sperrt das Werkzeug, eine Liste ändert sich beim Lesen), darf nicht wie ein vollständiges aussehen. Jedes Lesen einer
Quelle endet darum mit einem Lese-Ergebnis. Es ist kein Verbindungsstatus (Abschnitt 5), sondern gehört zum einzelnen Lesen.

```json
{"vollstaendig": false, "gelesen": 40, "grund": "abbruch"}
```

- Genau diese drei Felder. `vollstaendig` ist ein Wahrheitswert. `gelesen` ist die Zahl der gelesenen Stücke, eine ganze Zahl von
  0 bis 2^63 - 1. `grund` ist `null`, wenn das Lesen vollständig ist, sonst genau einer von `abbruch`, `frist`, `ratenbegrenzung`,
  `grenze`, `werkzeug-gesperrt`, `liste-veraendert`. Der Grund `liste-veraendert` heißt: Eine Liste änderte sich, während sie
  gelesen wurde (dieselbe Kennung kam zweimal), also kann ein Eintrag fehlen; die Kennung gilt einmal.
- Gründe der Ablehnung, je Quelle in der Reihenfolge der Schlüssel (UTF-8-Bytes) und je Quelle in dieser Reihenfolge:
  `quelle-unbekannt`, `quelle-aus`, `ergebnis-form` (kein Objekt, nicht genau die drei Felder, falsche Typen), `grund-unerwartet`
  (vollständig mit Grund), `grund-fehlt` (unvollständig ohne Grund), `grund-unbekannt`.
- Ist `vollstaendig` `false`, nennt die Suche die Quelle als unvollständig: Die Ausgabe `unvollstaendig` listet je Quelle
  `quelle`, `gelesen` und `grund`, sortiert nach dem Schlüssel. Die bis dahin gelesenen Stücke gehen weiter einzeln durchs Tor.
- Eine Quelle ohne Lese-Ergebnis wurde nicht gelesen; das ist der Fall des Abschnitts 5 (Status), nicht dieser.

## 7. Übergaben an die Stufen dahinter

Die Stufen dahinter sind austauschbar. Über ihr Inneres regelt dieser Vertrag nichts. Er legt nur fest, was über die Grenze
geht und was die Werkbank davon annimmt.

### 7.1 Aufbereitetes Dokument (Q9)

Ein aufbereitetes Dokument ist Markdown mit flachem YAML-Front-Matter. Der Block beginnt mit einer eigenen Zeile `---` und
endet mit einer eigenen Zeile `---`. Ein BOM am Anfang wird entfernt; Zeilen dürfen mit CRLF enden. Jede Zeile im Block ist
`schluessel: wert` mit einem skalaren Wert (Text, auch in `"…"` oder `'…'`, ganze Zahl, Zahl, `true`, `false`, leer, `null`
oder `~`), eine Leerzeile oder ein Kommentar mit `#`. Leer, `null` und `~` heißen unbekannt.

| Feld | Pflicht | Typ | Inhalt |
|---|---|---|---|
| `source_key` | ja | Text | Schlüssel der Quelle in der Quellendatei |
| `source_system` | ja | Text | Art der Quelle aus Abschnitt 3 |
| `source_id` | ja | Text | Kennung des Stücks in der Quelle |
| `source_revision` | ja | Text | Revision des Stücks; eine Zahl ist als Text zu schreiben |
| `converter` | ja | Text | Name des Konverters |
| `converter_version` | nein | Text | Fassung des Konverters |
| `source_author` | nein | Text | Autor |
| `source_changed_at` | nein | Zeitpunkt | Datum der letzten Änderung in der Quelle |
| `source_area` | nein | Text | Bereich in der Quelle |
| übrige Felder der Stufen dahinter | nein | wie dort | etwa `source_modified`, `converted_at`, `source_created_at`, `source_data_modified` (Zeitpunkt), `source_revision_number` (ganze Zahl), `is_generated` (Wahrheitswert), `conversion_confidence` (Zahl von 0 bis 1), die übrigen als Text |

Ein **Zeitpunkt** ist ISO 8601 mit Datum, Uhrzeit und Zone (`Z` oder `±hh:mm`). Unbekannte flache Schlüssel bleiben erhalten.

Abgelehnt wird in dieser Reihenfolge: `kein-kopf`, `nicht-flach` (Einrückung, Liste, Objekt, Block oder ein Wert ohne
Anführungszeichen mit `: `), `doppelt`, `datenklasse-im-dokument`, `pflicht-fehlt` (ein Pflichtfeld fehlt oder ist unbekannt), `typ`, `datum-form`, `quelle-unbekannt`, `quelle-abweichend` (`source_system` ist
nicht die Art der Quelle `source_key`).

**Datenklasse nie aus dem Dokument (V):** Ein Kopf mit `klasse`, `datenklasse`, `data_class`, `classification`, `kunde` oder
`customer` wird abgelehnt. Datenklasse und Kunde eines Stücks kommen nur aus der Quellendatei (Abschnitt 6.1) und aus der
Untergrenze (4.5). Ein Konverter könnte sonst eine Datenklasse senken.

Eine ganze Zahl im Kopf liegt im Bereich von 64 Bit mit Vorzeichen (`-2^63` bis `2^63 - 1`); eine größere ist `nicht-flach`. Das gilt auch
für die Zahlen von `zeilen` in einer Fundstelle (`fundstelle-form`).

Die Werkbank rechnet zu jedem angenommenen Dokument `roh_sha256` (alle Bytes) und `inhalt_sha256` (UTF-8 des Texts nach dem
Block, ohne die unmittelbar folgenden Zeilenumbrüche).

### 7.2 Bewertung (Q10)

- Die Bewertung liegt getrennt neben dem Dokument: zu `<name>.md` heißt sie `<name>.bewertung.json`. Ein anderer Name, auch
  `<name>.md.json`, wird nicht gelesen.
- Die Formatkennung steht im Feld `schema` und ist **genau** `wb-bewertung/1`. Ein Leser nimmt nur diese Kennung an: keine
  andere Groß- und Kleinschreibung, kein Leerraum, kein `_` statt `-`, keine andere Fassung und keine Kennung eines anderen
  Formats.
- Die **Qualitaetsklasse** ist eine von sieben. Die Reihenfolge ist die Priorität absteigend: `duplikat`, `veraltet`,
  `konflikt`, `konvertierung_schlecht`, `unklar`, `generiert`, `ok`. Eine Qualitaetsklasse heißt nie nur „Klasse“; die
  Datenklasse heißt in Quelle und Tor immer so (7.5).
- `dokumentbewertung` hat drei Felder, alle Pflicht und keine weiteren: `befunde` (eine Liste der Qualitaetsklassen, mindestens
  eine, ohne Doppel), `klasse` (die **Hauptklasse**) und `aktion`. Die Hauptklasse ist der Befund, der in der Reihenfolge oben
  zuerst steht; `klasse` muss sie nennen. Die weiteren Befunde bleiben im Eintrag erhalten.
- **Aktion** (`aktion`): eine von `keine`, `loeschen`, `zusammenfuehren`, `abwerten`, `neu_konvertieren`, `mensch`. Die
  Bewertung führt keine Aktion aus.
- **generiert:** Der Befund heißt: das Front Matter des Dokuments setzt `is_generated: true`. Das ist kein Fehler und hat eine eigene
  Gewichtung. Die Bindung gilt in beide Richtungen: `is_generated: true` verlangt den Befund `generiert` an der
  Dokumentbewertung, und der Befund `generiert` verlangt `is_generated: true`. Leer, `null` und `~` heißen nein.
- **Einheiten** (`einheiten`, optional): je Bereich `{"bereich", "klasse", "befunde", "aktion"}` mit denselben Regeln; ein
  Bereich steht höchstens einmal. Eine Einheit trägt `generiert` nicht, weil das Kennzeichen zum Dokument gehört. Die
  Bewertung eines Dokuments ist die Hauptklasse seiner Dokumentbewertung; die Einheiten ändern das Ergebnis nicht.
- **Bereich einer Einheit (Q24).** Bei einem Markdown-Dokument ist der Bereich der Überschriftenpfad des Abschnitts, in dem die
  Einheit beginnt. Als Überschrift zählt eine Zeile mit `#` bis `######` und höchstens drei Leerzeichen Einrückung, außerhalb von
  Codeblöcken mit Zaun aus `` ` `` oder `~`; die Teile des Pfads sind mit ` > ` verbunden. Text vor der ersten Überschrift hat keinen
  Bereich. Ein Pfad über 200 Zeichen oder außerhalb der Kennungsform wird nie gekürzt; die Einheit hat dann keinen Bereich.
  Setext-Überschriften (mit `===` oder `---` unterstrichen) zählen nicht. Eine Überschrift ohne Text beginnt keinen Pfadteil
  (sie schließt aber die Teile tieferer Ebenen). Eine schließende Folge von `#` nach einem Leerzeichen gehört nicht zum Text;
  Leerraum und Steuerzeichen im Text werden zu einem einzigen Leerzeichen. Eine Ebene darf übersprungen werden. Der Ort der
  Einheit ist ein Zeichenversatz (ein Unicode-Wert zählt eins) im Text nach dem Front Matter, also in dem, was auf die
  schließende Zeile `---` folgt. Ein Versatz hinter dem Text hat keinen Bereich. Die Referenz rechnet den Pfad
  (`ueberschriftenpfad`); die Bibliothek hat dafür `form::ueberschriftenpfad`.
- Status für die Werkbank, geprüft in dieser Reihenfolge:

| Status | Grund | Wann |
|---|---|---|
| `fehlt` | `fehlt` | keine Datei unter dem Namen |
| `ungueltig` | `unlesbar` | kein JSON, ein doppelter Schlüssel oder kein Objekt |
| `ungueltig` | `kennung-unbekannt` | `schema` ist nicht genau `wb-bewertung/1` |
| `nicht-passend` | `bindung` | `dokument.roh_sha256` ist nicht der sha256 der Bytes des Dokuments |
| `ungueltig` | `form` | Dokumentbewertung oder Einheit hat nicht genau ihre Felder |
| `ungueltig` | `befunde-form` | `befunde` ist leer, keine Liste oder enthält ein Doppel |
| `ungueltig` | `qualitaetsklasse-unbekannt` | ein Befund oder `klasse` ist keine der sieben |
| `ungueltig` | `hauptklasse-falsch` | `klasse` ist nicht der erste Befund in der Reihenfolge |
| `ungueltig` | `aktion-unbekannt` | `aktion` ist keine der sechs |
| `ungueltig` | `generiert-ohne-kennzeichen`, `generiert-nur-dokument`, `generiert-ohne-befund` | Bindung an `is_generated` verletzt (Dokument oder Einheit) |
| `ungueltig` | `bereich-form`, `doppelt` | Einheit ohne gültige Kennung oder doppelt |
| die Hauptklasse | – | sonst |

`fehlt`, `ungueltig` und `nicht-passend` zählen nie als `ok`. Die Bewertung ändert nie die Datenklasse oder den Kunden eines
Stücks (7.5).

### 7.3 Treffer (Q11)

Ein Treffer, den die Suche dahinter liefert, hat genau diese Felder:

```json
{"quelle": "wiki", "art": "wiki", "bereich": "BROT", "datenklasse": "kundendaten", "kunde": "k-brot",
 "fundstelle": {"seite": "seite-4711", "revision": "12"}, "text": "…", "qualitaet": {"klasse": "ok", "befunde": ["ok"]}}
```

- `fundstelle` hat genau die Pflichtfelder der Art aus Abschnitt 3 und höchstens deren Wahlfelder. Werte sind nicht leere
  Texte ohne Steuerzeichen; `pfad` in Pfadform; `commit` 40 oder 64 kleine Hexzeichen; `url` `https://host[:port]/pfad` ohne Anfrage und Anker, in freier
  Schreibweise, denn sie wird nur gezeigt; `stand` ein
  Zeitpunkt; `zeilen` zwei ganze Zahlen `[von, bis]` mit `1 ≤ von ≤ bis`. Bei einem Index ist `sammlung` der `bereich`.
- `qualitaet` ist `null` (keine oder ungültige Bewertung) oder `{"klasse", "befunde"}` mit der Hauptklasse und allen Befunden
  aus 7.2. Die Qualitaet trägt keine Aktion und keine Datenklasse; sie kommt nie aus der Datenklasse (7.5).

Die Werkbank prüft jeden Treffer, bevor er an `darf` geht, und sperrt ihn mit dem ersten Grund: `form`, `quelle-unbekannt`,
`art-abweichend`, `fundstelle-form`, `fundstelle-fremd` (das Repo der Fundstelle ist nach 4.4 nicht das der Quelle), die
Gründe von 6.1 (darunter `quelle-aus` und `ausserhalb-auswahl`), die Gründe der Untergrenze (4.5), `datenklasse-unbekannt`,
`datenklasse-zu-niedrig`, `kunde-abweichend`, und für die Qualitaet `qualitaet-form`, `befunde-form`,
`qualitaetsklasse-unbekannt`, `hauptklasse-falsch`.

- **Der Leser rechnet die Datenklasse nach (V).** Sie stuft das Stück aus der Fundstelle nach 6.1 ein. Ein Treffer darf höher
  eingestuft sein, nie niedriger. Ein Kunde der Quelle muss im Treffer stehen; einen zusätzlichen Kunden behält der Treffer.
- **Herkunft in jedem Treffer.** Die Ausgabe nennt `quelle`, `art`, `bereich` (bei Pfadarten der Bereich aus 6.1) und die
  Fundstelle. Was davon das Modell sieht, regelt `such-socket` nach `darf`.

### 7.4 Zuordnung der Feldnamen

Die Stufen dahinter führen Herkunft heute an zwei Stellen: flach im Front Matter (englische Schlüssel) und im eigenen Format
ihrer bisherigen Bewertungsdateien (deutsche Schlüssel). Das Front Matter ist die gemeinsame Form; dieser Vertrag nimmt seine
Namen unverändert und fügt nur `source_key` und `source_area` hinzu.

| Begriff in diesem Vertrag | Front Matter (gemeinsam) | bisherige Bewertungsdatei der Stufen dahinter |
|---|---|---|
| Quelle (Schlüssel der Quellendatei) | `source_key` (neu) | – |
| Art | `source_system` | `system` |
| Kennung des Stücks | `source_id` | `quelle_id` |
| Autor | `source_author` | `autor` |
| Datum | `source_changed_at` | `geaendert_am` |
| Revision | `source_revision` | `revision` |
| Konverter | `converter` | `konverter` |
| Fassung des Konverters | `converter_version` | `version` |
| Bereich | `source_area` (neu) | – |
| Formatkennung der Bewertung | `schema`: `wb-bewertung/1` | eine eigene Kennung, die dieser Vertrag nicht annimmt |
| Bewertungsdatei | `<name>.bewertung.json` | `<name>.md.json` |
| Bewertung „schlechte Konvertierung“ | `konvertierung_schlecht` | `konvertierung_schlecht` |
| Qualitaetsklassen `ok`, `veraltet`, `konflikt`, `duplikat`, `unklar`, `generiert` | gleich (`duplikat`, `unklar`, `generiert` seit 21.12.2026) | gleich |
| – | – | `duplikat`, `unklar`, `generiert`: in `wb-bewertung/1` aufgenommen (7.2) |

### 7.5 Qualitaet und Datenklasse getrennt (Q16)

- **Zwei Begriffe.** Die **Datenklasse** (Vorgabe, Quelle, Bereich, Regeldatei, Kopf, Untergrenze) steuert allein das Tor. Die
  **Qualitaetsklasse** (7.2) urteilt über den Inhalt. Im Treffer heißen beide Felder `datenklasse` und `qualitaet`.
- **Keine Wechselwirkung.** Die Qualitaet ändert nie die Datenklasse, die Untergrenze oder den Torentscheid. Sie leitet sich nie
  aus der Datenklasse ab.
- **Sichtbarkeit.** Was eine Person sieht, entscheidet allein das Tor über die Datenklasse, vor dem Ranking. Die Qualitaet
  darf nur die Rangfolge beeinflussen (abwerten, Hinweis). Das Ranking selbst liegt bei den Stufen dahinter.
- **Fälle.** `ok` aus einer Kundenquelle bleibt `kundendaten` mit Kunde (`qual-ok-kunde-bleibt`). `veraltet` an einer vertraulichen
  Quelle bleibt `vertraulich` (`qual-veraltet-bleibt-vertraulich`). Ein Treffer mit `ok` darf nicht als `oeffentlich` gemeldet
  werden (`qual-ok-nicht-oeffentlicher`). `veraltet` macht nichts öffentlicher (`qual-veraltet-nicht-oeffentlicher`).

### 7.6 Gleicher Inhalt in zwei Quellen (Q18)

Derselbe Text kann in zwei Quellen liegen, etwa als Export eines Wikis in einem Vault. Jede Kopie geht einzeln mit ihrer eigenen
Datenklasse durchs Tor. Die Werkbank **meldet** das nur; sie ändert nichts.

- Gleich heißt: gleicher `inhalt_sha256` (7.1) bei Stücken **verschiedener Quellen**. Zwei Stücke derselben Quelle zählen nicht.
  Der Hash fängt nur wörtliche Kopien; nach einer Umwandlung sind Texte selten byte-gleich. Den Schutz im Alltag gibt die
  Untergrenze je Art und Ort (4.5).
- Je Gruppe gleicher Hashes bleibt das Stück der Quelle mit dem kleinsten Schlüssel (UTF-8-Bytes) ohne Befund. Jedes Stück einer
  anderen Quelle bekommt den Befund `duplikat` (7.2) und die Aktion `abwerten`.
- Zu jeder Gruppe gibt es einen Hinweis an die Admins. Er nennt jedes beteiligte Stück mit Quelle und Datenklasse, so dass die
  Klassen aller Kopien zu sehen sind.
- **Die Datenklasse und der Kunde ändern sich nie** (7.5): Jedes Stück wird so eingestuft wie ohne den Vergleich. Der Befund
  beeinflusst höchstens die Rangfolge.
- Eingabe: eine Liste von Stücken `{"quelle", "anfrage", "inhalt_sha256"}`; `anfrage` ist die Anfrage der Einstufung (6.1). Ein
  Stück mit falscher Form gibt `stueck-form`, ein Stück, das sich nicht einstufen lässt, den Grund aus 6.1.

## 8. Adapter

### 8.1 Erster Adapter: Markdown-Vault in Git (Q12)

Der erste Adapter liest eine Quelle der Art `markdown-vault`. Er tut dies und nichts sonst:

- **Nur Lesen.** Er schreibt nichts in den Vault, nicht ins Repo und nicht in die Regeldatei, auch bei `schreiben: true`;
  schreibende Operationen bietet erst ein späterer Adapter an.
- **Stand eines Commits.** Er liest den Baum eines vollen Commits des angemeldeten Zweigs, nie die Arbeitskopie. Eine Datei,
  die nicht im Commit steht, liest er nicht (`nicht-committet`). Ohne vollen Commit (40 oder 64 Hexzeichen) liest er nichts
  (`commit-form`).
- **Auswahl der Dateien.** Nur Dateien auf `.md`. Symbolische Links werden nie verfolgt (`link`). `90-secrets/`, `.git/`,
  `.obsidian/`, `_meta/` und jeder Punktordner werden weder geöffnet noch aufgelistet, in jeder Tiefe, ohne Rücksicht auf Groß-
  und Kleinschreibung (`gesperrt`). Mit Auswahl nur Dateien darin (`ausserhalb-auswahl`). Ausgelassenes zählt er je Grund,
  ohne Pfade.
- **Herkunft** jeder Datei: `quelle`, `repo` (normalisiert nach 4.4), `pfad` (vault-relativ mit `/`), `commit`.
- **Datenklasse je Ordner** über die Regeldatei aus `uebergang` (3.4), wenn die Quelle eine nennt; sonst nach 6.1 über Bereiche und
  Quelle. Fehlt die Regeldatei oder ist sie ungültig, liest er nichts.
- **Kopf lesen:** BOM am Anfang werden entfernt, CRLF und CR gelten als Zeilenumbruch. Beginnt der Text danach (auch hinter Leerzeilen
  oder Leerraum) mit `---`, öffnet er einen Kopf. Wird dieser nicht ganz gelesen, ist er **unlesbar**, nie „kein Kopf“: Der Block ist nicht geschlossen,
  seine erste Zeile ist keine Schlüsselzeile (`schluessel: wert`, Schlüssel aus ASCII-Buchstaben, Ziffern, `_` und `-`), der Leser überspringt einen weiteren Block
  direkt dahinter, oder eine Zeile meint `datenklasse` oder `kunde`, schreibt das Feld aber anders (Leerraum vor dem Doppelpunkt,
  Anführungszeichen, Einrückung, Großbuchstaben), oder eines der beiden Felder steht über alle Blöcke mehr als einmal. Ein Text, der mit einer Trennlinie `---` beginnt, ist darum auch unlesbar.
- **Unlesbarer Kopf und Kunde:** Haben Quelle, Bereich oder Ordner einen Kunden, zählt das Stück bei unlesbarem Kopf als eines mehrerer
  Kunden (leerer Text, 6.1), denn der Kopf kann einen anderen nennen. Ohne Kunden bleibt es ohne.
- **Inhalt nur für Gelesenes:** Den Text einer Datei gibt der Adapter nur für einen Pfad heraus, den er gelesen und eingestuft hat.
  Ein gesperrter Pfad ist ein Fehler, ebenso jede ausgelassene Datei.
- **Kopf hebt nur** (wie U3 und U4 von `uebergang`): `datenklasse` im Kopf geht über `altklassen` der Regeldatei oder ist ein
  Schlüssel aus `klassen`; liegt sie höher, gilt sie (Herkunft `kopf`), liegt sie tiefer, gibt sie den Befund
  `kopf-niedriger`; ein unbekannter Wert gibt die höchste Datenklasse mit Befund `kopf-unbekannt`; ein unlesbarer Kopf die höchste
  Datenklasse mit Befund `kopf-unlesbar`. `kunde` im Kopf (Text mit Kommas, `-` heißt keiner) kommt über `altkunden` zu den Kunden. Ein Wert, der kein Text ist (etwa eine
  Liste), gilt als unbekannte Datenklasse (höchste, `kopf-unbekannt`) und als mehrere Kunden. Einen Befund `kunde-unbekannt` gibt es hier
  nicht; der Kunde des Kopfs wird nicht gegen `kunden` der Vorgabe geprüft. Namen aus `altklassen` werden mit der Faltung des
  Ausschlussschlüssels von `notiz-kern` verglichen (NFKC, Kleinschreibung nach Unicode, NFKC).
  Nur dieser Adapter liest einen Kopf; bei jeder anderen Art ist eine Anfrage mit Kopf `anfrage-form`.
- Die Dokumente sind nach den UTF-8-Bytes des Pfads sortiert. Gleicher Commit, gleiche Quellendatei und gleiche Regeldatei
  ergeben dieselbe Ausgabe.

### 8.2 Adapter `git-repo` (Q23)

Der Adapter liest eine Quelle der Art `git-repo`: Code, README und Dokumentation in Git-Repos. Er arbeitet wie 8.1 (nur Lesen, voller
Commit, nie die Arbeitskopie, `commit-form`, `nicht-committet`, Links nie verfolgt, gesperrte Ordner und die Auswahl `nur`, Ausgabe nach
den UTF-8-Bytes des Pfads sortiert) und unterscheidet sich in diesen Punkten:

- **Textarten nach Liste.** Gelesen wird eine Datei, deren Endung (der Teil nach dem letzten Punkt im Namen der Datei, in ASCII-Kleinschreibung)
  in einer der Listen steht, oder deren Name ohne Punkt in der Liste der Namen steht. Alles andere wird mit `kein-text` ausgelassen.
  - Text und Daten: `md`, `txt`, `rst`, `adoc`, `org`, `json`, `yaml`, `yml`, `toml`, `csv`.
  - Quelltext: `rs`, `py`, `js`, `mjs`, `cjs`, `ts`, `tsx`, `jsx`, `java`, `kt`, `kts`, `scala`, `go`, `c`, `h`, `cc`, `cpp`, `cxx`,
    `hpp`, `cs`, `swift`, `dart`, `rb`, `php`, `pl`, `pm`, `lua`, `r`, `sh`, `bash`, `zsh`, `ps1`, `sql`, `html`, `htm`, `css`, `scss`,
    `xml`, `vue`, `svelte`, `gradle`, `ini`, `cfg`, `tex`.
  - Namen ohne Punkt (ASCII-Kleinschreibung): `readme`, `license`, `copying`, `changelog`, `notice`, `authors`, `makefile`, `dockerfile`.
- **Binärdateien aus.** Steht ein NUL-Byte unter den ersten 8 KiB (8192 Bytes, Stellen 0 bis 8191), ist die Datei binär und wird
  mit `binaer` ausgelassen, auch bei einer Endung der Liste.
- **Grenze je Datei.** Die wirksame Grenze nach 4.7 (Vorgabe 1 MiB) gilt je Datei: Eine Datei mit mehr Bytes wird mit `zu-gross`
  ausgelassen, nie gekürzt. Genau die Grenze wird gelesen. Eine Datei ohne Text (0 Bytes) wird gelesen und hat keine `zeilen`.
- **Reihenfolge der Auslassungen** je Datei, der erste Grund gilt: `gesperrt`, `link`, `nicht-committet`, `kein-text`,
  `ausserhalb-auswahl`, `zu-gross`, `binaer`. Dateien mit Punkt am Anfang des Namens (etwa `.env`) sind schon als `gesperrt`
  ausgeschlossen.
- **Kein Kopf, keine Regeldatei.** Der Adapter liest keinen Kopf; eine Datei mit Kopf in der Eingabe ist `anfrage-form`. Eine
  Regeldatei ist bei dieser Art schon in der Anmeldung ungültig (`regeldatei-nur-vault`). Die Datenklasse kommt aus Bereichen, Quelle
  und Vorgabestufe nach 6.1 und der Untergrenze (4.5).
- **Herkunft** jeder Datei wie bei 8.1 (`quelle`, `repo`, `pfad`, `commit`) und dazu `zeilen`: `[1, n]` mit der Zahl `n` der Zeilen der
  Datei (die Zahl der Zeilenumbrüche, plus eins, wenn die Datei nicht auf einen Zeilenumbruch endet). Bei einer leeren Datei fehlt `zeilen`.
- Gründe ohne Ergebnis: `quelle-unbekannt`, `nicht-git-repo`, `quelle-aus`, `commit-form`, die Gründe der Untergrenze (4.5) und der
  Grenzen (4.7), `anfrage-form`. Ausgelassenes zählt der Adapter je Grund, ohne Pfade.
- Bricht ein Lauf an einer Grenze oder Frist ab, steht das im Lese-Ergebnis (6.2).

### 8.3 Klon-Pflege einer git-Quelle mit URL (Q22)

Die Adapter lesen nur eine lokale Kopie. Wer sie anlegt und aktuell hält, regelt diese Stelle:

- Für eine git-Quelle mit URL (`https://…`) klont und aktualisiert **der Dienst** die Kopie. Er holt nur (`clone`, `fetch`), er schreibt nie
  in das Repo und stößt nichts an.
- Er benutzt **einen Schlüssel je Quelle**, den der Halter hält. Der Halter ordnet jeder Quelle die Kennung ihres Schlüssels zu.
  Ein Schlüssel für zwei Quellen ist nicht erlaubt (`schluessel-geteilt`); fehlt der Schlüssel, ist es `kein-schluessel`.
  Agenten und die Person sehen den Schlüssel nie; weder die Ausgabe noch ein Fehler enthalten ihn.
- Ist keine Kopie da, ist die Aktion `klonen`, sonst `aktualisieren`. Ein lokaler Pfad (`ort.repo` beginnt mit `/`) wird weder geklont
  noch aktualisiert (Aktion `keine`, Grund `lokal`). Eine abgeschaltete Quelle (`quelle-aus`) und eine Quelle ohne Zugang `git`
  (`nicht-git`) werden nicht gepflegt.
- Der Bau folgt später; die Fälle liegen in `faelle-ausstehend/` (Form `klon`).

### 8.4 Adapter `wiki` (Q21)

Der Adapter liest eine Quelle der Art `wiki` (Zugang `mcp`). Die Bibliothek hat kein Netz und ruft keinen Hub auf; der Aufrufweg ist eine
Schnittstelle mit drei Aufrufen, die nur lesen: die Liste der Bereiche, die Liste der Seiten eines Bereichs (beide mit `start` und `limit`)
und der Text einer Seite (mit `offset` und `max_chars`; Stellen und Grenzen zählen Zeichen, nicht Bytes). Wer den Adapter anschließt, setzt
sie mit den Werkzeugen des Gateways um.

- Gelesen werden die Bereiche der Auswahl `nur` (nach den Bytes der Kennung, ohne Doppelte, ohne Aufruf der Bereichsliste) oder alle
  Bereiche, dann die Seiten je Bereich und der Text je Seite in Stücken. Der Text wird nie mitten in einem Zeichen geschnitten und bleibt
  Daten: er löst nie einen Aufruf aus.
- Die Grenzen eines Laufs sind Seiten je Lauf, Zeichen je Seite, Zeichen je Textaufruf, Einträge je Listenaufruf, Bereiche je Lauf und eine
  Frist für den ganzen Lauf. Die Vorgabewerte (1000, 200 000, 50 000, 50, 100 und 600 Sekunden) sind keine Werte des Vertrags.
- Die Fundstelle einer Seite sind `seite` und `revision`; ihr Bereich ist die Kennung des Bereichs. Datenklasse und Kunde je Seite kommen aus
  Abschnitt 6.1 über den Bereich (Anfrage mit `bereich`), nicht aus der Seite.
- Was nicht gelesen wurde, steht nie still weg. Jeder Ausfall nennt Bereich, Seite und Grund. Das Lese-Ergebnis (6.2) hat `vollstaendig` nur
  dann, wenn es keinen Ausfall gibt, `gelesen` ist die Zahl der gelesenen Seiten, und `grund` ist der des ersten Ausfalls nach dieser Tabelle:

| Grund des Ausfalls | Grund im Lese-Ergebnis | Der Lauf hält an |
|---|---|---|
| `werkzeug-gesperrt` | `werkzeug-gesperrt` | ja |
| `frist` | `frist` | ja |
| `ratenbegrenzung` | `ratenbegrenzung` | ja |
| `aufruf-fehler`, `kein-fortschritt`, `antwort-ungueltig`, `seite-geaendert`, `seite-fehlt`, `bereich-unbekannt` | `abbruch` | nein |
| `seitengrenze` | `grenze` | ja |
| `zeichengrenze`, `bereichsgrenze` | `grenze` | nein |
| `liste-veraendert` | `liste-veraendert` | nein |

- Eine Seite mit einem Fehler mitten im Text kommt nie halb ins Ergebnis; eine Seite, die die Zeichengrenze kürzt, kommt gekürzt und steht
  zusätzlich als Ausfall (`zeichengrenze`). Der Rest wird weiter gelesen, wenn der Lauf nicht anhält.
- Verweigert wird vor jedem Aufruf, wenn die Quelle nicht in der Quellendatei steht, nicht die Art `wiki` hat, aus ist oder eine Grenze 0 ist.

## 9. Regeln

| Regel | Inhalt | Herkunft |
|---|---|---|
| Q1 | Form der Quellendatei nach 4.1 und 4.3, Gründe 1 und 2, Exit 3 bei unlesbarem JSON. | (V) |
| Q2 | Acht Arten und Ort je Zugang nach 3 und 4.2; keine Zugangsdaten im Ort; nur HTTPS. | (V) |
| Q3 | Datenklasse je Quelle und je Bereich; Vorgabestufe ohne Datenklasse; Bereichsform; kein Bereich beim Fachportal. | A32, A35 (H) |
| Q4 | Kunden gehen vor: bekannte Kunden, kein Widerspruch, Vereinigung, mehrere Kunden sperren, Kunde im Treffer. | A50, A51 (H) |
| Q5 | Nur Lesen als Vorgabe; Schreiben nur ausdrücklich und nie bei Index und Fachportal. | (V) |
| Q6 | Doppelte und überlappende Quellen nach 4.4. | (V) |
| Q7 | Regeldatei nur beim Vault, ausschließlich; Datenklasse je Ordner nach `uebergang`; fehlt oder ungültig: nichts. | A57 (H) |
| Q8 | Tor je Quelle: unbekannt, aus, außerhalb der Auswahl, gesperrter Pfad, falsche Anfrage liefern nichts. | A34 (H) |
| Q9 | Aufbereitetes Dokument nach 7.1. | (V) |
| Q10 | Bewertung nach 7.2: sieben Qualitaetsklassen, Befunde, Aktionen, `generiert` an `is_generated`; Kennung genau `wb-bewertung/1`. | (V) |
| Q11 | Treffer nach 7.3: Herkunft, Fundstelle, Datenklasse nie niedriger als die Quelle. | A34, A49 (H) |
| Q12 | Erster Adapter nach Abschnitt 8. | (V) |
| Q14 | Untergrenze je Art und Ort nach 4.5: hebt die Datenklasse, nie senkt, Kunde unberührt. | (V), Entscheid 21.12.2026 |
| Q15 | Zustand der Quellendatei nach 4.6: Ort und Änderer, falls prüfbar. | (V), Entscheid 21.12.2026 |
| Q16 | Qualitaet und Datenklasse getrennt nach 7.5. | (V), Entscheid 21.12.2026 |
| Q13 | Verbindung nach Abschnitt 5: Status je Quelle, Einzelausfall, wirksames Schreiben. | (V) |
| Q17 | Kennungsbereiche nur zwischen Quellen derselben Art (4.4); Wiki und Tickets auf einem Server ohne `nur` erlaubt, zwei Wikis nicht. | (V), Entscheid 21.12.2026 |
| Q18 | Gleicher `inhalt_sha256` in zwei Quellen: Befund `duplikat` an der später sortierten Quelle, Aktion `abwerten`, Hinweis an die Admins; die Datenklasse ändert sich nie (7.6). | (V), Entscheid 21.12.2026 |
| Q19 | Der Standardport `:443` bei https gehört nicht zur Identität eines Orts (4.4). | (V), Entscheid 21.12.2026 |
| Q20 | Ursprung (Wurzel-Commits) bei der Probe: gleicher Ursprung und überlappende Abdeckung ergibt `doppelter-ursprung` an der später sortierten Quelle (5). | (V), Entscheid 21.12.2026 |
| Q21 | Lese-Ergebnis mit `vollstaendig`, Zahl und Grund (6.2); Status `werkzeug-gesperrt` (5); der Adapter `wiki` bildet seine Ausfälle darauf ab (8.4). | (V), Entscheid 21.12.2026 |
| Q22 | Klon-Pflege einer git-Quelle mit URL: der Dienst, nur lesend, ein Schlüssel je Quelle beim Halter (8.3). | (V), Entscheid 21.12.2026 |
| Q23 | Grenze je Datei (4.7) und Adapter `git-repo` (8.2): Textarten, keine Binärdateien, kein Kopf, keine Regeldatei, Fundstelle mit `zeilen`. | (V), Entscheid 21.12.2026 |
| Q24 | Der Bereich einer Einheit einer Bewertung ist der Überschriftenpfad ihres Abschnitts (7.2). | (V), Entscheid 21.12.2026 |

## 10. Fälle und Prüfung

| Form | Prüft | Erwartung |
|---|---|---|
| `anmeldung` | Q1 bis Q7, Q15, Q17 und Q19: gültig oder Grund und betroffene Quellen, Exit 0, 3 oder 5 | Referenz |
| `verbindung` | Q13 (und Q5), Q20, Q21: Status und wirksames Schreiben je Quelle | Referenz |
| `einstufen` | Q3, Q4, Q5, Q7, Q8, Q12, Q14: Einheit, Herkunft der Datenklasse, Bereich, Befunde, Schreiben | Referenz |
| `dokument` | Q9: Kopf, `roh_sha256`, `inhalt_sha256` oder Grund | Referenz |
| `bewertung` | Q10: Status und Grund | Referenz |
| `treffer` | Q11 (und Q4, Q8, Q14, Q16): Einheit, Herkunft, Qualitaet oder Grund | Referenz |
| `vault` | Q12: Dokumente mit Herkunft und Einheit, Zahl der Ausgelassenen je Grund; der Kopf einer Datei als Wert (`kopf`) oder als Text der Notiz (`text`) | Referenz |
| `lesen` | Q21: Lese-Ergebnisse je Quelle, die unvollständigen Quellen oder ein Grund | Referenz |
| `abgleich` | Q18: Stücke mit Hash, Befund `duplikat`, Hinweise an die Admins | Referenz |
| `grenze` | Q23 (4.7): die wirksame Grenze je Datei einer Quelle oder ein Grund | Referenz |
| `gitrepo` | Q23 (8.2): Dokumente und Ausgelassene des Adapters `git-repo`; die Eingabe sind die Dateien mit Größe, Stelle des ersten NUL-Bytes und Zeilen | Referenz |
| `klon` | Q22 (8.3): Aktion der Klon-Pflege oder ein Grund (ausstehend) | Referenz |
| `ueberschrift` | Q24 (7.2): der Bereich (Überschriftenpfad) einer Einheit an einem Zeichenversatz, oder `null` | Referenz |

Die Form `verbindung` nimmt zusätzlich `gesperrt` (Liste von Schlüsseln) und je Probe `ursprung` (Liste von Wurzel-Commits) an.

**Fälle ausstehend.** Die Fälle der Form `klon` liegen in `faelle-ausstehend/` und `erwartet-ausstehend/`. Ihr Bau folgt
in einem späteren Schritt; die Tests der Bibliothek lesen sie nicht. Die Referenz rechnet sie, das Schema und die Prüfung gelten für sie,
und sie zählen für die Abdeckung der Regeln. Ist der Bau fertig, wandert ein Fall mit `fall_aus` zu `fall` im Fallbauer in `faelle/`
(so sind die Fälle der Form `gitrepo` mit dem Bau des Adapters nach `faelle/` gewandert).

Jeder Fall trägt `richtung`: `gut` erwartet Erfolg, `schlecht` eine Ablehnung (bei `verbindung`: eine Quelle nicht bereit; bei
`bewertung`: kein Status einer der sieben Qualitaetsklassen). Jede Regel hat mindestens einen guten und einen schlechten Fall. Die Prüfung hält
außerdem das Schema gegen die Referenz: Eine gültige Quellendatei nimmt das Schema an, eine mit einem Grund, den das Schema
erkennen kann, lehnt es ab; ebenso bei Treffer und Bewertung.

- Neu bauen: `python3 -I -B rust/spec/wissensquellen/bau-faelle.py`
- Prüfen: `uv run --offline --no-project --with jsonschema==4.26.0 python -I -B rust/spec/wissensquellen/pruefen.py`

## 11. Nahtstellen

- `datentor`: Die Einheit aus 6.1 geht unverändert an `darf`. Die Vorgabe ist dieselbe; dieser Vertrag liest daraus nur
  `klassen`, `vorgabestufe` und die Schlüssel von `kunden`.
- `regelebenen`: Die Untergrenze je Art und Ort kommt aus der Firmendatei (Abschnitt 15.26 des Vertrags `regelebenen`) als
  Eingabe `untergrenzen` (4.5). Dieser Vertrag nimmt sie nur entgegen.
- `such-socket`: Treffer aus Quellen dieses Vertrags laufen durch dasselbe Tor vor der Ausgabe. Das Modell erfährt nie Datenklasse,
  Kunde oder Grund einer Sperre (A49).
- `mcp-hub`: Eine MCP-Quelle braucht einen Server im Hub; Liste und Vergleich der Werkzeuge bleiben dort. Sperrt der Hub ein
  Werkzeug, ist die Quelle `werkzeug-gesperrt` (5).
- `regelebenen`: Die Grenze je Datei (4.7) kommt wie die Untergrenze als Eingabe `grenzen`; die Firmendatei trägt sie als Schlüssel `wissensquellen.grenzen` (Abschnitt 15.27 des Vertrags `regelebenen`; 12.8).
- `halter` und `git-adapter`: Zugangsdaten jeder Quelle; Git nur über HTTPS.
- `uebergang`: Regeldatei, nur gelesen; ihr Hash `klassen_sha256` wird hier nicht geprüft.
- `klassenerbe`: Was ein Agent aus einem Stück ableitet und zurückschreibt, erbt dessen Einheit aus 6.1.

## 12. Offen

1. **Entschieden (21.12.2026):** Nur die Person ändert ihre Quellendatei. Sie liegt im Zustand der Person; der Betrieb legt den
   Pfad fest. Der Vertrag prüft Ort und Änderer, wo die Angabe `zustand` gesetzt ist (4.6).
2. **Entschieden (21.12.2026):** Admins setzen je Art und je Ort eine Untergrenze der Datenklasse (4.5; Vertrag `regelebenen`,
   Abschnitt 15.26). Die Untergrenze hebt nur. Die Person setzt ihre Datenklasse selbst, nur die Untergrenze liegt bei den Admins;
   Kunden und Regeldatei kommen weiterhin von den Admins.
3. Kennungen in der Anforderungsliste für diese Anforderung; bis dahin (V).
4. **Entschieden (21.12.2026):** `wb-bewertung/1` führt `duplikat`, `unklar` und `generiert` als Qualitaetsklassen (7.2). Die
   Prioritätsreihenfolge und die Aktionen stehen dort.
5. Programm und Befehlseinstieg (`wb quellen …`), Zeilenart im Protokoll (Vertrag 5), verdeckte Fälle und Mutanten folgen mit
   dem Bau. Der Bau des ersten Adapters in Rust folgt in einem eigenen Schritt.
6. Die Lese-Formen (`einstufen`, `treffer`, `vault`) prüfen Ort und Änderer der Quellendatei (4.6) nicht. Sie übernehmen die
   gültige Anmeldung als Eingabe. Ob das Lesen den Zustand prüfen soll, entscheidet der Bau.
7. Die Untergrenze in der Firmendatei: Feld, Form und Prüfung stehen als Vorgabe in `regelebenen` (15.26). Das Feld ist noch nicht
   gebaut; bis dahin ist `untergrenzen` eine Eingabe dieses Vertrags.
8. Die Grenze je Datei (4.7) hat in der Firmendatei ein eigenes Feld neben der Untergrenze, den Schlüssel `wissensquellen.grenzen`
   (Vertrag `regelebenen`, Abschnitt 15.27; Entscheid 22.12.2026). Der Katalog vergleicht Orte byte-genau; die Gleichheit nach 4.4 und die
   Regel „der engere Ort gilt“ prüft und rechnet dieser Vertrag. Der Schlüssel ist noch nicht gebaut; bis dahin ist `grenzen` eine
   Eingabe dieses Vertrags.
9. **Später:** die Option `kopie_von` (eine Kopie erbt mindestens die Datenklasse des Originals) und die Adapter für `tickets`,
   `planung`, `dokumentablage`, `vektorindex` und `fachportal`. Die Wiki-Anbindung braucht einen Weg zum Aufruf über den Hub; den legt
   der Bau fest.
10. **Sperre, Treffer ohne Kopf:** Die Prüfung eines Treffers (7.3) stuft nur nach Pfad oder Bereich ein. Hob der Kopf einer Notiz die
    Datenklasse oder brachte er einen Kunden, nimmt sie einen zu niedrigen Treffer an; auch der `bereich` einer Seite wird nicht gegen
    die Seite geprüft. Nötig ist die Einheit je Fundstelle vom Einlesen.
11. **Sperre, lokaler Pfad ohne erlaubte Wurzel:** Jeder absolute Pfad gilt als Ort eines Repos. Läuft der Leser unter einem anderen Konto als
    die Person, liest er fremde Repos; `commondir` und `alternates` eines Repos können auf ein anderes zeigen. Nötig sind erlaubte
    Wurzeln je Person und die Prüfung des Eigentümers.
12. **Sperre, keine Grenze je git-Lauf:** Frist und Bytes gelten je git-Aufruf, nicht für den ganzen Lauf. Nötig sind eine Frist und eine Summe je Lauf.

Bis 10 bis 12 geschlossen sind, nutzt kein anderes Crate `quellen`, `vault`, `git`, `git_repo`, `wiki`, `einstufen`, `untergrenze` und
`treffer`. Erlaubt sind `bewertung`, `dokument::generiert_kennzeichen` und `form::ueberschriftenpfad`. Der Test `tests/sperre.rs` der
Bibliothek prüft das.
