# Vertrag `uebergang`: Übergang des Altbestands aus Schema 4

Stand 21.12.2026. Das Crate `uebergang` ist gebaut: das Programm `uebergang` mit den Befehlen `plan`, `apply`, `check` und
`rollback` (Abschnitt 5) läuft, und alle 68 sichtbaren Fälle sind grün. Grundlage sind die Anforderungen A54 (Übergang), A55 (Prüfbefehl), A56 (Rückweg), A57 (Klasse je
Ordner), A35 (Vorgabestufe), A36 und A37 (automatische Zuordnung von Neuem) und A68 (Pilot ohne Altbestand; der Übergang
folgt nach dem Pilot). „(V)“ heißt: in diesem Vertrag festgelegt. „(H)“ heißt: aus den Anforderungen oder einem anderen
Vertrag hergeleitet.

Dieser Stand enthält den Vertrag, das Schema `uebergang.schema.json`, die Referenz `referenz.py`, den Fallbauer
`bau-faelle.py`, die sichtbaren Fälle unter `faelle/` und `erwartet/` und die Prüfung `pruefen.py`. Verdeckte Fälle und
Mutanten folgen mit dem Bau.

## Vorab: Grenze beim Lesen des Kopfs

`kopf_lesen` in `rust/crates/uebergang/src/vault.rs` hält U8 heute nicht in jedem Fall ein:

- Ein BOM am Anfang der Notiz wird nicht entfernt. Der Kopf gilt dann als fehlend statt als gelesen.
- Ein Kopf, der nicht geschlossen ist oder dessen erste Zeile keine Schlüsselzeile ist, gilt als fehlend statt als `kopf-unlesbar`.
- Steht `datenklasse` oder `kunde` mehr als einmal im Kopf, gilt der letzte Wert, auch wenn er niedriger ist, statt `kopf-unlesbar`.

Gilt der Kopf als fehlend, behält die Notiz nur die Klasse und die Kunden ihres Ordners, ohne Befund. Der Vertrag `wissensquellen` (8.1)
verlangt für offene Köpfe und doppelte Felder die höchste Klasse und liest einen Kopf hinter einem BOM. Die Behebung ist eine gemeinsame Funktion für
`uebergang` und `wissensquellen`. **Bis dahin läuft der Übergang nicht mit echten Kundendaten.**

## 1. Was „neues Format“ heißt (V)

Kein anderer Vertrag legt ein Schema 5 fest. Der Such-Prozess liest Notizen im Schema 4 heute schon unverändert
(`notiz-kern`, `rangkern`), und die Vektoren hängen nur am eingebetteten Text. Neu ist allein, **wo die Klasse steht**:
`datentor klassen` (Abschnitt 7) verlangt je Einheit die geerbte Klasse des Ordners (`geerbt`) und eine eigene Klasse
(`klasse`), getrennt vom Kopffeld. Diese Quelle fehlt bisher. Darum gilt:

**Das neue Format ist der Bestand im Schema 4, Byte für Byte unverändert, plus zwei Dateien außerhalb des Vaults:**
die **Regeldatei** (Ordner → Klasse, Quelle von `geerbt` für jede heutige und künftige Notiz) und der **Klassenstand**
(je Einheit der Stempel aus Klasse, Kunden und Hash der Notiz). Kein Befehl dieses Vertrags schreibt eine Notiz.

| Merkmal | Schema 4 (Altbestand) | Neues Format |
|---|---|---|
| Felder im Kopf | `id`, `schema: 4`, `title`, `type`, `class`, `created`, `stand`, `beleg`, wahlweise `datenklasse`, `kunde` | unverändert; der Übergang liest nur `datenklasse` und `kunde` |
| `class` | Art der Notiz (`source`, `knowledge`, `derived`, `meta`), keine Datenklasse | unverändert, keine Datenklasse |
| Datenklasse | Marker je Ordner und Tor des alten Stacks; Kopffeld `datenklasse` mit den Namen `PUBLIC`, `INTERNAL`, `CONFIDENTIAL`, `CUSTOMER`, hebt nur | Klassen der Einstellungen (Vertrag 2 und 3, etwa `intern`); `geerbt` aus der Regeldatei, `klasse` im Klassenstand nur, wenn der Kopf über `geerbt` hebt |
| Kennung einer Einheit | `id` (ULID), im Altbestand nicht überall vorhanden | der vault-relative Pfad `rel`, wie in `notiz-kern corpus` und `rangkern`; `id` wird nicht gelesen |
| Verweise | Wikilinks im Text | unverändert, weil der Text unverändert ist |
| Einbettungsschlüssel | sha256 des eingebetteten Texts (`title`, `aliases`, `tags`, `type`, `branch`, `description`, Prosa) | unverändert; der Übergang ändert keinen dieser Teile, also veraltet kein Vektor (H) |

Folge für A54 (H): Die Zahl der Notizen im neuen Format ist die Zahl der Einträge im Klassenstand. Weil Text und Vektoren
gleich bleiben, ändert der Übergang die Rangliste der Suche nicht; er kann eine Einheit nur sperren, die vorher sichtbar
war, und das nur dort, wo der Ist-Stand niedriger war als die Regeldatei (U6). Der Vergleich der Treffer auf dem Blindsatz
gehört zur Abnahme, nicht zu einem Befehl dieses Vertrags.

## 2. Gemeinsame Regeln

- **Ausgabe:** Jeder Aufruf mit Exit 0, 3, 5, 6 oder 7 schreibt genau eine Zeile JSON nach stdout, UTF-8, mit `\n` am
  Ende. Meldungen für Menschen gehen nach stderr. Bei Exit 2 bleibt stdout leer.
- **Umgebung:** Das Programm liest keine Umgebungsvariable. Optionen nur in voller Schreibweise; eine Kurzform ist Exit 2.
- **Pfade:** Notizen und Ordner heißen vault-relativ mit `/`; die Wurzel ist `""`.
- **Einheiten** sind die Notizen der Liste `search` von `notiz-kern corpus <vault>`. Symbolische Links werden nie verfolgt.
  `90-secrets/`, `.git/`, `.obsidian/`, `_meta/` und jeder Punktordner werden weder geöffnet noch aufgelistet, in jeder
  Tiefe, ohne Rücksicht auf Groß- und Kleinschreibung (wie `notiz-kern`).
- **Kopf:** gelesen wie `notiz-kern parse`, Feld `fields`. Nur `datenklasse` und `kunde` zählen.
- **Reihenfolge:** Listen von Einheiten, Ordnern und Pfaden sind nach den UTF-8-Bytes von `rel` sortiert, Befunde nach
  `rel`, dann `art`.
- **JSON lesen:** Ein doppelter Schlüssel in irgendeinem Objekt, ein BOM oder kein UTF-8 macht eine Eingabe unlesbar
  (Exit 3), wie in jedem Lader des Produkts.
- **Dateien schreiben:** RFC 8785, danach `\n`. Gleiche Eingabe ergibt gleiche Bytes. Jede Datei wird über eine temporäre
  Datei im selben Ordner und Umbenennen ganz oder gar nicht ersetzt.
- **Kein Git, kein Netz, kein Modell.** Das Programm committet nicht und ruft `git` nicht auf.

## 3. Dateien

### 3.1 Vorgabe `--vorgabe <datei>`

Die Vorgabe von Vertrag 3 (`rust/spec/datentor/VERTRAG.md`, Abschnitt 2), gültig nach dessen Regeln. Der Übergang nimmt
daraus `klassen` (die niedrigste zuerst; die letzte ist die höchste), `vorgabestufe` (fehlt sie, die höchste Klasse) und
die Schlüssel von `kunden`. Eine ungültige Vorgabe ist Exit 3 `unlesbar`.

### 3.2 Klassendatei der Admins `--klassen <datei>` (U1)

```json
{"fassung": 1,
 "altklassen": {"PUBLIC": "oeffentlich", "INTERNAL": "intern", "CONFIDENTIAL": "vertraulich", "CUSTOMER": "kundendaten"},
 "altkunden": {"BROT": "k-brot"},
 "vorgabe": "intern",
 "ordner": {"projekte/garten": {"klasse": "vertraulich"},
            "kunden/brot":     {"klasse": "kundendaten", "kunden": ["k-brot"]},
            "themen/offen":    {"klasse": "oeffentlich", "senken": true}}}
```

| Feld | Pflicht | Bedeutung |
|---|---|---|
| `fassung` | ja | `1` |
| `altklassen` | ja | genau die vier Namen des alten Stacks, je auf eine Klasse der Vorgabe |
| `altkunden` | nein | alte Kunden-ID → Kundenschlüssel der Vorgabe; Vorgabe `{}` |
| `vorgabe` | nein | Klasse eines Ordners ohne Eintrag; fehlt sie, gilt die Vorgabestufe der Einstellungen (A35, A57) |
| `ordner` | ja | Pfad → `{"klasse", "kunden"?, "senken"?}`; `kunden` Vorgabe `[]`, `senken` Vorgabe `false` |

Gültig heißt (Grund bei Verstoß, geprüft in dieser Reihenfolge; Exit 5 `{"fehler": "klassendatei-ungueltig", "grund"}`):

1. `form`: ein unbekannter oder fehlender Pflichtschlüssel oben oder in einem Eintrag, ein falscher Typ.
2. `fassung`: `fassung` ist nicht `1`.
3. `altklassen-unvollstaendig`: `altklassen` nennt nicht genau die vier Namen.
4. `klasse-unbekannt`: eine Klasse in `altklassen`, `vorgabe` oder `ordner` steht nicht in `klassen` der Vorgabe. Die
   alten Namen sind keine Klassen der Vorgabe.
5. `altklassen-reihenfolge`: Der Rang der Ziele fällt in der Folge `PUBLIC`, `INTERNAL`, `CONFIDENTIAL`, `CUSTOMER`.
   Zwei alte Namen dürfen auf dieselbe Klasse gehen.
6. `altklassen-kunde`: `CUSTOMER` geht nicht auf die höchste Klasse.
7. `pfad-form`: ein Pfad ist leer (die Wurzel ist `vorgabe`), beginnt oder endet mit `/`, hat einen leeren Teil, `.`, `..`,
   `\` oder ein Steuerzeichen.
8. `pfad-gesperrt`: ein Teil ist nach Unicode-Faltung `90-secrets` oder `_meta` oder beginnt mit `.`.
9. `kunde-unbekannt`: ein Kunde in `ordner` oder ein Ziel in `altkunden` steht nicht in `kunden` der Vorgabe.

Kein JSON, kein Objekt oder ein doppelter Schlüssel ist Exit 3 `unlesbar`, nicht Exit 5.

**Fail closed bei fehlender Klasse (V, A35, A57):** Ein Ordner ohne Eintrag wird übergeführt und bekommt `vorgabe`, sonst
die Vorgabestufe, die ohne Angabe die höchste Klasse ist. Er wird nicht ausgelassen: Ein ausgelassener Ordner hätte keine
Klasse, und `darf` sperrt eine Einheit ohne Stempel nicht verlässlich, wenn der Aufrufer auf das Kopffeld zurückfällt. Mit
der höchsten Klasse ist er gesperrt, bis ein Admin ihn einstuft. Jeder solche Ordner gibt den Befund `ohne-eintrag`.

### 3.3 Ist-Stand `--ist <datei>` (wahlweise)

Der Export des alten Stacks in der Form des alten Ausgabetors:

```json
{"folders": {"projekte/garten": {"class": "CONFIDENTIAL"}, "kunden/brot": {"class": "CUSTOMER", "customers": ["BROT"]}},
 "folder_default": {"class": "INTERNAL", "customers": []}}
```

Beide Schlüssel sind Pflicht, jeder Eintrag braucht `class` (Text); `customers` ist eine Liste von Text. Sonst Exit 3.
Jeder Schlüssel ist ein Ordner mit genau dieser Klasse (keine Vererbung); ein Ordner ohne Eintrag hat `folder_default`.
Ein alter Name wird ohne Rücksicht auf Groß- und Kleinschreibung über `altklassen` übersetzt, ein unbekannter Name gilt
als höchste Klasse, eine alte Kunden-ID über `altkunden`.

### 3.4 Regeldatei `--regeln <datei>` (Ausgabe von `apply`)

```json
{"fassung": 1, "klassen_sha256": "<sha256 der Bytes der Klassendatei>", "vorgabe": "intern",
 "altklassen": {"PUBLIC": "oeffentlich", "INTERNAL": "intern", "CONFIDENTIAL": "vertraulich", "CUSTOMER": "kundendaten"},
 "altkunden": {},
 "ordner": {"projekte/garten": {"klasse": "vertraulich", "kunden": [], "herkunft": "zuordnung"},
            "projekte/rad":    {"klasse": "vertraulich", "kunden": [], "herkunft": "ist-stand"}}}
```

- `vorgabe` steht immer da: der Wert aus der Klassendatei oder die Vorgabestufe beim Lauf. Eine spätere Änderung der
  Vorgabestufe senkt so keinen übergeführten Ordner still (V).
- `altklassen` und `altkunden` stehen darin, weil jeder Leser (Prüfbefehl, Such-Prozess, Einbettungslauf) alte Kopffelder
  nach U3 und U4 übersetzen muss.
- `senken: true` trägt ein Eintrag, wenn sein Eintrag in der Klassendatei es trägt; ein Zusatzeintrag, wenn der nächste
  Eintrag der Klassendatei es trägt. Nie `senken: false`.
- Der Schlüssel `""` steht für die Wurzel des Vaults und ist in `ordner` erlaubt. Er entsteht als Zusatzeintrag (U5), wenn eine
  Notiz an der Wurzel nach dem Ist-Stand höher liegt als `vorgabe`, und er deckt nur die Wurzel selbst, nie einen Unterordner.
  In der Klassendatei der Admins bleibt der leere Pfad ein Verstoß (`pfad-form`); die Wurzel regelt dort `vorgabe`.
- Für neue Notizen nach dem Übergang ist die Regeldatei die Ortsklasse (`ort` im Schreibtor, A36, A37).

### 3.5 Klassenstand `--stand <datei>` (Ausgabe von `apply`)

```json
{"fassung": 1, "regeln_sha256": "<sha256 der Regeldatei>",
 "einheiten": [{"rel": "projekte/garten/beet.md", "sha256": "<sha256 der Notiz>", "geerbt": "vertraulich",
                "klasse": null, "kunden": [], "herkunft": "zuordnung"}]}
```

`herkunft` ist die Herkunft des nächsten Eintrags der Regeldatei oder `vorgabe`. Ein Leser vertraut einem Stempel nur,
wenn `regeln_sha256` die heutige Regeldatei ist und `sha256` die heutige Notiz; sonst rechnet er nach U2 bis U4 neu oder
sperrt (wie `datentor klassen`, Abschnitt 7: „seit dem Lauf geändert“ heißt unklar).

### 3.6 Journal `--journal <ordner>`

- Der Ordner liegt außerhalb von `<vault>`, ebenso `--regeln` und `--stand`; sonst Exit 2. So schreibt kein Befehl in den
  Vault.
- Das Journal ist ein **Stapel von Läufen**. Ein Lauf ist `begonnen`, `fertig` oder `zurueckgerollt`. Je Lauf hält es die
  Bytes oder das Fehlen jeder Datei vor dem Schreiben, die Hashes danach, das **Manifest** (sha256 jeder Datei, die der Gang
  durch den Vault erreicht, mit den Ausschlüssen aus Abschnitt 2), den Bericht und die Protokollzeile.
- Die Sperre ist die Datei `<journal>/sperre`. Liegt sie, ist das Journal gesperrt, gleich mit welchem Inhalt. Wer sie
  anlegt, löscht sie am Ende des Aufrufs. Das Format der übrigen Dateien ist frei.
  Eine Sperre, die ein abgestürzter Aufruf zurückließ, bleibt Exit 6, bis ein Admin die Datei löscht; das Programm löscht sie
  nie nach Zeit, weil ein laufender `apply` sie hält.

## 4. Regeln

| Regel | Inhalt | Herkunft |
|---|---|---|
| U1 | Klassendatei nach 3.2; der erste zutreffende Grund gilt. | A57, (V) |
| U2 | **Vererbung.** Der Ordner einer Einheit ist der Teil von `rel` vor dem letzten `/`. Seine Klasse kommt aus dem Eintrag mit dem längsten Präfix nach ganzen Teilen (`projekte/garten` deckt `projekte/garten/x`, nicht `projekte/gartenzaun`); ohne Eintrag `vorgabe` (U7). Ein tieferer Eintrag darf tiefer liegen als der höhere. | A32, A57 |
| U3 | **Kopf hebt nur.** `datenklasse` wird gekürzt; ein alter Name (Groß und klein egal) geht über `altklassen`, sonst ein Wert aus `klassen` unverändert, sonst die höchste Klasse mit Befund `kopf-unbekannt` (auch leer oder Liste). Liegt das Ergebnis über `geerbt`, ist es `klasse` des Stempels. Liegt es darunter, zählt es nicht (Befund `kopf-niedriger`, `klasse: null`). Gleich heißt `klasse: null`. | A40, alter Stack |
| U4 | **Kunden.** Kunden des Ordners vereinigt mit den Kunden aus `kunde` (Text mit Kommas oder Liste; Teile gekürzt; `-` als ganzer Text heißt kein Kunde). Jede ID geht über `altkunden`; eine ID, die danach nicht in `kunden` der Vorgabe steht, bleibt wie geschrieben und gibt `kunde-unbekannt`. `darf` sperrt sie dann auf jeder Route. | D5, A51 |
| U5 | **Regeldatei.** Sie enthält jeden Eintrag der Klassendatei und genau die Zusatzeinträge, ohne die ein Ordner mit Einheiten über U2 nicht seine Klasse nach U6 bekäme (Herkunft `ist-stand`). Die Zusatzeinträge werden von der Wurzel zu den tiefen Ordnern bestimmt. | (V) |
| U6 | **Nie still senken.** Mit Ist-Stand gilt je Ordner das Höhere aus Zuordnung und Ist-Stand, Kunden vereinigt. Liegt ein ausdrücklicher Eintrag (auch geerbt) unter dem Ist-Stand und trägt er nicht `senken: true`, gibt es den blockierenden Befund `niedriger-als-heute`. Mit `senken: true` gelten Klasse und Kunden des Eintrags. Liegt nur `vorgabe` unter dem Ist-Stand, hebt der Ist-Stand still. | A39, A40 |
| U7 | **Ohne Eintrag** gilt `vorgabe`, sonst die Vorgabestufe (3.2, fail closed). | A35, A57 |
| U8 | **Kaputte Notizen.** Eine Notiz, deren Bytes kein UTF-8 sind oder deren Kopf `notiz-kern` nicht lesen kann, bekommt `klasse` = höchste Klasse und den Befund `kopf-unlesbar`; sie bleibt eine Einheit. Eine Notiz ohne Kopf erbt nur. Ist eine Notiz nicht lesbar (Rechte), endet der Lauf mit Exit 3, bevor etwas geschrieben ist. Der Übergang prüft und ergänzt keine Pflichtfelder von Schema 4. | A40, (V) |
| U9 | **Prüfbefehl** nach 5.3. | A55 |
| U10 | **Rückweg** nach 5.4; bytegleich belegt durch das Manifest des Laufs. | A56 |
| U11 | **Journal** nach 3.6: Sperre, Stapel, Aufruffehler. | (V) |
| U12 | **Was nie verändert wird** nach Abschnitt 6. | A56, (V) |
| U13 | **Bericht und Protokoll** ohne Personenbezug nach Abschnitt 7. | A102, (V) |

Befunde (`art`, `rel`):

| `art` | blockiert `apply` | `rel` |
|---|---|---|
| `niedriger-als-heute` | ja | Ordner |
| `ohne-eintrag` | nein | Ordner |
| `kopf-niedriger`, `kopf-unbekannt`, `kopf-unlesbar`, `kunde-unbekannt` | nein | Notiz |

## 5. Befehle

Programm `uebergang` (später auch als `wb uebergang`, siehe Abschnitt 9).

### 5.1 `uebergang plan <vault> --vorgabe V --klassen K [--ist I] [--regeln R] [--stand S]`

Der Trockenlauf. Er rechnet wie `apply` und schreibt nichts, nirgends: kein Journal, keine Sperre, keine temporäre Datei.
`--regeln` und `--stand` dienen nur dazu, `dateien[].vorher` zu füllen. Ausgabe `plan_ausgabe` des Schemas: `geaendert`,
`angewendet: false`, `regeln_sha256`, `stand_sha256`, `ordner` (je Ordner mit Einheiten `rel`, `klasse`, `kunden`,
`herkunft`, `ist`), `einheiten` (die Stempel), `befunde`, `dateien` (je Datei, die sich ändern würde, `pfad`, `vorher`,
`nachher`). Exit 0 ohne blockierenden Befund, sonst Exit 5 mit demselben Objekt.

### 5.2 `uebergang apply <vault> --vorgabe V --klassen K --regeln R --stand S --journal J [--ist I]`

Gleiche Rechnung und gleiches Objekt wie `plan`, mit `angewendet: true` bei Erfolg.

- Blockiert ein Befund: Exit 5, nichts geschrieben, auch kein Journal.
- Journal gesperrt oder ein Lauf `begonnen`: Exit 6 `{"fehler": "journal-offen"}`, nichts geschrieben.
- Würde sich nichts ändern: Exit 0, `geaendert: false`, kein Byte geschrieben, auch nicht im Journal.
- Reihenfolge: Sperre nehmen, Lauf `begonnen` mit Vorher-Bytes und Manifest, Klassenstand, Regeldatei, Bericht,
  Protokollzeile, Lauf `fertig`, Sperre löschen. Scheitert ein Schreibschritt: Exit 3 `{"fehler": "schreiben-fehlgeschlagen"}`,
  der Lauf bleibt `begonnen`.

### 5.3 `uebergang check <vault> --vorgabe V --regeln R --stand S --journal J [--ist I]` (A55)

Nur lesen. Verglichen wird der übergeführte Bestand mit dem alten, also dem Manifest und den Einheiten des letzten
`fertig`en Laufs im Journal:

| Feld | Inhalt |
|---|---|
| `fehlend` | Einheiten des alten Bestands, die heute im Vault oder im Klassenstand fehlen |
| `zusaetzlich` | Einheiten im Vault oder Klassenstand, die der alte Bestand nicht hatte |
| `geaendert` | Einheiten, deren Bytes heute anders sind als beim Lauf |
| `klasse_abweichend` | Einheiten, deren Stempel nicht der Rechnung aus heutiger Regeldatei und heutigem Kopf nach U2 bis U4 gleicht oder deren `sha256` im Stempel nicht der alte ist |
| `stand_passt` | `regeln_sha256` des Klassenstands ist der Hash der heutigen Regeldatei |
| `unter_ist` | mit `--ist`: Ordner mit Einheiten, deren Klasse heute unter dem Ist-Stand liegt **oder denen ein Kunde des Ist-Stands fehlt**, ohne `senken: true`. Der Ist-Stand wird mit `altklassen` und `altkunden` der Regeldatei übersetzt. Ein Ordner ohne Eintrag gilt mit `vorgabe` und ohne Kunden. |
| `journal` | `keins`, `fertig`, `offen`, `zurueckgerollt` |

**Grün** (`ok: true`, Exit 0) heißt: alle Listen leer (auch `unter_ist`), `stand_passt`, Journal `fertig`. Ein verlorener Kunde
steht in `unter_ist` und macht den Befehl rot, damit er nicht still verschwindet (fail closed, U6 vereinigt die Kunden). Exit 6 bei offenem Journal,
Exit 7 bei jeder anderen Abweichung, Exit 3 bei unlesbarer Eingabe. Jede Abweichung nennt den Pfad. Der Prüfbefehl nach
dem Rückweg (Journal `zurueckgerollt`) ist rot; nach dem Rückweg belegt `rollback` selbst den Altbestand (5.4).

### 5.4 `uebergang rollback <vault> --regeln R --stand S --journal J` (A56)

Nimmt den letzten nicht zurückgenommenen Lauf zurück, auch einen `begonnen`en: Jede Datei, die er schreiben wollte, bekommt
ihre Bytes vor dem Lauf zurück oder wird entfernt, wenn sie vorher fehlte; Ordner, die er angelegt hat, werden entfernt,
wenn sie leer sind. Danach vergleicht er den Vault mit dem Manifest des Laufs.

- Ausgabe `rollback_ausgabe`: `geaendert`, `wiederhergestellt` (je Datei `pfad`, `nach`: sha256 oder `null`),
  `vault_gleich`, `vault_abweichend` (Pfade).
- Exit 0 mit `vault_gleich: true`: Der Altbestand ist bytegleich wie vor dem Lauf, und Regeldatei und Klassenstand sind
  wie vor dem Lauf. Das ist der Beleg für A56.
- Exit 7: die eigenen Dateien sind zurück, aber der Vault weicht vom Manifest ab (eine Notiz wurde seither geändert). Der
  Rückweg schreibt nie in den Vault und kann eine solche Änderung nicht zurücknehmen.
- Weicht eine Datei, die ein `fertig`er Lauf geschrieben hat, heute von dessen Ergebnis ab: Exit 5
  `{"fehler": "geaendert-seit-apply"}`, nichts zurückgesetzt (er würde eine spätere Admin-Änderung überschreiben).
- Kein Lauf mehr zurückzunehmen: Exit 0, `geaendert: false`. Sperre: Exit 6.
- `apply, apply, rollback, rollback` ergibt den Stand vor dem ersten `apply`; ein dritter `rollback` ändert nichts.

### 5.5 Exitcodes und Reihenfolge

| Code | Bedeutung |
|---|---|
| 0 | Erfolg |
| 2 | falscher Aufruf: Unterbefehl, Option, Kurzform, fehlendes Pflichtargument, Journal oder Ausgabedatei im Vault |
| 3 | Eingabe unlesbar oder falsche Form (Vorgabe, Klassendatei als JSON, Ist-Stand, Regeldatei, Klassenstand, Journal, eine Notiz ohne Leserecht); Schreibfehler |
| 5 | abgelehnt: Klassendatei ungültig, blockierender Befund, Rückweg über eine spätere Änderung |
| 6 | Journal gesperrt oder offen |
| 7 | `check`: Abweichung; `rollback`: Vault weicht vom Manifest ab |

Reihenfolge bei jedem Befehl: Exit 2, dann Exit 6, dann Exit 3 (alle Eingaben gelesen und auf Form geprüft), dann Exit 5
(erst der Inhalt der Klassendatei, dann die Befunde). Ein Lauf liest und rechnet nichts, solange ein anderer offen ist.

## 6. Was nie verändert wird (U12)

- Keine Datei im Vault: keine Notiz, auch nicht in `00-sources/`, einem `sessions/` oder mit fremdem Git-Autor; kein
  Zeitstempel; kein `.git`; keine Datenbank der Vektoren; nichts unter `90-secrets/`, das auch nie geöffnet wird.
- Der Notizkörper, das Frontmatter, die Verweise und der Einbettungsschlüssel jeder Notiz.
- Keine Datei außerhalb von `--regeln`, `--stand` und `--journal`.

## 7. Bericht und Protokoll (U13)

**Bericht** (`bericht` im Schema), je Lauf im Journal: Fassung, Laufnummer, Schritt, die Hashes der Eingaben und
Ausgaben, die Zahl der Einheiten, Zählungen je Klasse, je Herkunft und je Befund, die Zahl der Einheiten mit Kopfklasse und
mit Kunde, je Ordner der Klassendatei `rel`, Klasse und Zahl der Einheiten, die Zahl der Ordner ohne Eintrag und beim Rückweg
`vault_gleich`.

**Protokollzeile** (`protokollzeile` im Schema), je `apply` und `rollback` eine: Art `uebergang`, Schritt, Lauf, die Hashes
von Klassendatei, Regeldatei, Klassenstand und Bericht, die Zahl der Einheiten und der Befunde. Zeit und Kette setzt
Vertrag 5.

**Kein Personenbezug (V):** Bericht und Protokollzeile enthalten keinen Notizpfad, keinen Titel, keinen Text, keinen
Kundenschlüssel und keinen Ordner, der nicht in der Klassendatei steht. Ein Notizpfad kann einen Personennamen tragen
(etwa ein Ordner je Person); die Ordner der Klassendatei hat ein Admin selbst benannt. Pfade einzelner Notizen stehen nur
auf stdout von `plan`, `apply`, `check` und `rollback`, die das Programm nicht speichert, und im Klassenstand, der eine
Datei des Produkts ist, kein Bericht.

## 8. Fälle und Prüfung

| Form | Prüft | Erwartung |
|---|---|---|
| `klassendatei` | U1: gültig oder Grund, Exit 0, 3 oder 5 | Referenz |
| `ist-stand` | 3.3: gelesen oder Exit 3 | Referenz |
| `rechnen` | U2 bis U8: Ordner, Stempel, Befunde, Regeldatei, Klassenstand, Exit 0 oder 5 | Referenz |
| `pruefen` | U9: die Listen des Prüfbefehls, Exit 0 oder 7 | Referenz |
| `aufruf`, `ablauf` | Befehle am gebauten Programm (U8, U10 bis U13) | Katalog, `gebaut: true`, läuft in `crates/uebergang/tests/ablauf.rs` |

In den Formen `rechnen` und `pruefen` gilt als Bytes der Klassendatei ihre kanonische Form mit `\n`. Eine Einheit ist dort
`{"rel", "sha256", "kopf"}`; `kopf` ist `null` (kein Kopf), `"unlesbar"` oder ein Objekt mit `datenklasse` und `kunde` wie
`notiz-kern parse` sie liefert.

- Neu bauen: `python3 -I -B rust/spec/uebergang/bau-faelle.py`
- Prüfen: `uv run --offline --no-project --with jsonschema==4.26.0 python -I -B rust/spec/uebergang/pruefen.py`

## 9. Nahtstellen

- `datentor klassen`, Abschnitt 7: Der Einbettungslauf nimmt `geerbt` aus Regeldatei oder Stempel und `klasse` aus dem
  Stempel; das Kopffeld eines Altbestands geht nie roh an `darf` (ein alter Name wie `INTERNAL` ist dort keine Klasse).
- `schreibtor`: Die Ortsklasse `ort` einer neuen Notiz kommt aus der Regeldatei nach U2 (A36, A37, A57).
- Vertrag 5: Die Zeilenart `uebergang` steht im Register (Abschnitt 6.17 des Vertrags `protokollzeile`, Stand 21.12.2026) mit
  einer geschlossenen Form. Ins Protokoll schreibt der Bau sie noch nicht; das Journal bleibt der einzige Ort (Abschnitt 10, Punkt 6).
- Befehlseinstieg `wb uebergang …`: Offen. Das Programm `wb` steht nicht im Crate `start`, sondern im Crate `werkbank-pruefen`
  (Windows-Paket, Eingang `src/bin/wb.rs`). Dort hängen die Startdiagnosen; die Verdrahtung wartet auf die decision of the maintainers (Abschnitt 10, Punkt 7). Bis dahin ist `uebergang` ein eigenes Programm.

## 10. Offen

1. Ort von Regeldatei und Klassenstand im Betrieb (Stufe des Brain-Kerns); der Vertrag nimmt die Pfade als Eingabe.
2. Eintrag der Zeilenart `uebergang` in Vertrag 5: erledigt am 21.12.2026 (Abschnitt 6.17 des Vertrags `protokollzeile`).
   Die Zeile trägt zusätzlich das Feld `ergebnis` (`fertig` bei `apply`, `zurueckgerollt` bei `rollback`); der Vertrag
   `uebergang` nennt es in Abschnitt 7 noch nicht und muss es bei einem Schreiber ins Protokoll nachtragen.
3. Verdeckte Fälle und Mutanten mit dem Bau; Abbruch mit SIGKILL zwischen zwei Schreibschritten erst in der Abnahme.
4. Der Vergleich der Treffer auf dem Blindsatz (A54) ist Teil der Abnahme an einer Kopie, kein Befehl.
5. Zwei Leser der Vorgabe: Das Programm `datentor` und der Befehl dieses Vertrags lesen die Vorgabe je mit eigenem Code. Der
   Nachbau kennt die Grenzen des Tors für Größe und Tiefe noch nicht. Ein einziger Leser in `datentor` folgt in einem eigenen Zweig.
6. Schreiber ins Protokoll: Die Quelle und der Ordner der Zeile `uebergang` fehlen. Vertrag `protokollzeile` (Abschnitt 6.17)
   legt die Form fest, nicht die Quelle. Optionen: eine eigene Quelle `uebergang` im Protokollordner (wie `admin` und
   `vorgabe`) oder der Journalordner des Laufs. Empfehlung: eigene Quelle, weil der Journalordner außerhalb des Vaults liegt
   und ein Protokollordner des Dienstes gebraucht wird. Bis zur Entscheidung schreibt das Programm nur ins Journal.
7. Befehlseinstieg `wb uebergang …`: Der Ort ist `werkbank-pruefen` (`src/bin/wb.rs`, Windows-Paket), nicht `start`.
   Die Eingangsdatei trägt die Startdiagnosen des Windows-Pakets. Empfehlung: die Verdrahtung nach dem Muster von
   `wb vorgabe` und `wb protokoll` (ein Zweig vor der Windows-Weiche), nur nach Freigabe des the maintainers, weil die Datei
   dem Windows-Paket gehört.
