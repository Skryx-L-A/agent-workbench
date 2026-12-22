# Vertrag export-tor: Export- und Push-Tor für Firmen- und Kundenrepos (Fassung 1, Entwurf, Stand 08.12.2026)

Der Vertrag legt fest, was in ein Firmen- oder Kundenrepo gelangen darf und wie das Produkt es vor Export und Push prüft. Er legt
Eingaben, Prüfstufen, Codes, Ausgabe, Protokollzeile, Exitcodes und den Anschluss an das Gate fest. Das Crate `exporttor` setzt die
Prüfstufen, das Programm, den Hook `pre-push`, den Hook `pre-receive` am Git-Server (Abschnitt 13.8) und die Startprüfung um; das Crate `gate` setzt das Modul `push` um. Alle Fälle liegen
in `faelle/` und `erwartet/` (Tests `tests/faelle.rs` im Crate `exporttor` und `tests/push.rs` im Crate `gate`). alt: Die Fälle für
Hook, Modul `push` und Startprüfung lagen in `faelle-ausstehend/` und `erwartet-ausstehend/` und waren rot, bis der Anschluss gebaut
war; danach waren diese Ordner leer. Seit dem 14.12.2026 hält `faelle-ausstehend/` den Fall `a83-echte-texte`, der wartet, bis die drei Zeilen gelöst
sind, die die Regeln trotz des Entscheids zu OPEN 9 weiter treffen. Der Prüfer `pruefen.py` prüft Form, Paarung, Codes je Seite, Funde und Abdeckung.
„(V)“ heißt: in diesem Vertrag festgelegt. Alle Namen, Hosts, Hashes und Texte in Fällen sind Beispielwerte.

## 1. Zweck und Grenzen

- **Zweck.** Was in Firmen- oder Kundenrepos landet, sehen Kollegen, Kunden und Prüfer. Das Tor hält Agenten-Dateien, Einträge
  einer Sperrliste, Geheimnisse, lokale Schlüsselpfade und Fragen an Personen aus solchen Repos heraus. Es prüft dazu die
  Kennzeichnung von KI-Inhalten je Kunde und die Entwurfsmarkierung (A77, A78), wenn ein Admin sie einschaltet.
- **Nicht im Pilot, aber gebaut.** Export- und Push-Tor gehören nicht zum Pilot (Entscheid vom 01.12.2026). Sie werden jetzt gebaut
  und mit der Vorgabe „aus“ ausgeliefert (Entscheid des Orchestrators, 04.12.2026). „Aus“ heißt: Die Liste der Zielrepos ist leer,
  und das Tor greift bei keinem Inhalt ein. Die Zweigsperre nach A160 hat eine andere Vorgabe (Abschnitt 5). Die Sperre durch einen
  nicht abgenommenen Entwurf (E7) hat die Vorgabe an, wirkt aber nur, wenn ein Admin A78 einschaltet; mit allen Vorgaben bleibt das
  Tor aus. alt: nur die Zweigsperre hatte eine andere Vorgabe.
- **Zwei Wege für das Push-Tor, beide Pflicht** (Entscheid des Orchestrators, 04.12.2026). Erstens weist das Gate Umgehungen im
  Aufruf ab (Abschnitt 13.2). Zweitens entscheidet der Hook `pre-push` aus einem Ordner des Produkts, den der Agent nicht schreiben
  kann (Abschnitt 13.3). Der Hook fängt auch Pushes außerhalb des Agenten.
- **Identität und Trailer (E8).** Mit einer Liste der Firma prüft das Tor die Identität jedes neuen Commits (Autor und Committer) und
  weist Trailer nach einer zweiten Liste ab (Anwenderwunsch). Beide Listen sind leer, also aus, solange kein Admin sie füllt
  (Abschnitt 9.7). alt: Commit-Identität und Trailer standen nicht in diesem Vertrag; sie waren zurückgestellt (OPEN 18).
- **Nicht in diesem Vertrag.** SVN als Ziel wird nicht gebaut (A84). Die Prüfung am Server im Endprodukt (A160) nutzt dieselbe
  Funktion; ihr Einbau ist nicht Teil dieser Fassung (OPEN 16). Die Konsole der Admins zeigt die Sperrliste, die Identitäten und die
  Trailer-Namen nur als Zahl; ihre Oberfläche steht nicht hier. alt: Die Konsole zeigte die Sperrliste nur als Zahl je Art.

## 2. Herkunft

**Anforderungen** (Anforderungsliste des Neubaus; alle stehen dort „nach dem Pilot“):

| Nr | Inhalt, soweit dieser Vertrag ihn trägt |
|---|---|
| A77 | Die Kennzeichnung von KI-Inhalten wird vor Commit und Export geprüft, wenn ein Admin sie je Kunde einschaltet. Vorgabe „aus“. |
| A78 | Ergebnisse tragen „Entwurf, KI-unterstützt“, bis ein Mensch sie abgenommen hat; die Abnahme wird protokolliert. Vorgabe „aus“. |
| A80 | Der Export für ein Zielrepo schließt Agenten-Dateien aus: `AGENTS.md`, `CLAUDE.md`, Rollen, Skills, Ergebnisdateien und Sitzungsnotizen. |
| A81 | Der Export prüft gegen eine Sperrliste (Namen, Hosts, Kunden); die Meldung nennt Datei und Zeile. |
| A82 | Vor dem Export und vor jedem Push läuft eine Geheimnisprüfung samt Suche nach lokalen Schlüsselpfaden; die Meldung wiederholt das Geheimnis nicht. |
| A83 | Der Export prüft auf Fragen und Anmerkungen an Personen; Abnahme mit einem beschrifteten Testsatz. |
| A84 | Ein Push-Tor erzwingt diese Prüfungen vor jedem Push in ein Firmen- oder Kundenrepo. Option „Push-Tor je Zielrepo“, Vorgabe „aus“; der Admin trägt Zielrepos ein und schaltet das Tor damit an. Auch `--no-verify` umgeht es nicht. |
| A152 | Das Push-Tor prüft je Projekt den Branchnamen gegen das Branchmodell und einen Ticket-Schlüssel am Anfang der Commit-Nachricht. Vorgabe „aus“. |
| A160 | Der Admin pflegt je Produkt eine Liste gesperrter Zweige (Vorgabe: der Hauptzweig). Schreiben dorthin geht nur mit der Freigabe eines Menschen, je Freigabe genau ein Hash und ein Ziel. Kein Agentenweg umgeht es. |

Dazu: Anwenderwunsch (Export und Push in Firmen- und Kundenrepos nur mit Produktinhalt; Commit-Identität und Trailer nach
Firmen- und Kundenvorgabe, keine Agenten-Trailer als Standard), Plan des Neubaus, Abschnitt 11 (Anwenderwunsch W7) und
Abschnitt „Nach dem Pilot (Fragerunde 01.12.2026)“, Grundsätze 1, 4, 6 und 8 (Schnittstelle zuerst, Sicherheitsregeln einmal als
Bibliothek, Gegenproben über Mutanten, keine Sicherheitsentscheidung aus der Umgebung).

**Entscheide des Orchestrators, 04.12.2026:**

| Nr | Entscheid |
|---|---|
| E1 | Jede Option je Anforderung hat die Vorgabe „aus“: sichere Vorgabe plus Schalter der Admins. Nennt die Anforderung selbst eine Vorgabe, gilt diese, mit ausdrücklich genanntem Unterschied (A84: Zielrepos, Vorgabe aus; A160: gesperrte Zweige, Vorgabe Hauptzweig; E7: Sperre durch einen Entwurf, Vorgabe an, wie `kosten_mitschreiben` im Vertrag `gateway`). |
| E2 | Schnittstelle zuerst: Eingaben, Prüfstufen in fester Reihenfolge mit festen Codes `et.`, Ausgabe ohne Geheimniswert, Protokollzeile, Exitcodes. Kein Ausgang nennt einen gefundenen Geheimniswert oder einen Eintrag der Sperrliste. |
| E3 | Export- und Push-Tor gehören nicht zum Pilot. Sie werden jetzt gebaut und mit Vorgabe „aus“ ausgeliefert. |
| E4 | Das Push-Tor wirkt auf zwei Wegen, beide Pflicht: Das Gate weist `git push --no-verify`, jede Überschreibung der Hooks im Aufruf und `GIT_CONFIG_*` in der Umgebung des Aufrufs ab, jede Form mit eigenem Code und Fall. Der Hook `pre-push` liegt in einem Ordner des Produkts, den der Agent nicht schreiben kann, gebunden über `core.hooksPath`. Ein Hook nur in `.git/hooks` des Worktrees genügt nicht. Seit dem 14.12.2026 (Entscheid des Vertragsinhabers): A77 vor dem Commit ist eine Hilfe; `pre-push` prüft jeden neuen Commit. `pre-commit` und `pre-push` sind am Rechner des Agenten keine Grenze, die Grenze ist der Server (A160, Abschnitt 13.5). |
| E5 | Der Anschluss an das Gate wird ein eigenes Modul im Crate `gate`. `gate` steht in `MUTANTS_PFLICHT`; die Mutanten des Moduls stehen darum einzeln in Abschnitt 17. |
| E6 | Das Tor bekommt ein eigenes Crate `exporttor` mit dem Programm `wb-export-tor`, und das Crate kommt in `MUTANTS_PFLICHT` (`rust/gates.sh`). Schließt OPEN 1. alt: Vorschlag (OPEN 1). |
| E7 | Ein nicht abgenommener Entwurf sperrt das Zielrepo (Stufe 17, `et.entwurf`). Vorgabe an. Nur ein Admin auf der Ebene `firma` schaltet die Sperre ab; das Abschalten schreibt eine Zeile in die Kette. Schlüssel `export_tor.entwurf_sperrt` (Abschnitt 5). Schließt OPEN 8. alt: Frage (OPEN 8). |
| E8 | Neue Stufe „Identität und Trailer“ (Stufe 18) mit Vorgabe aus: Eingeschaltet prüft sie Autor und Committer jedes neuen Commits gegen eine Liste der Firma und weist Trailer nach einer Liste der Firma ab. Beides nur über Admin-Schalter auf der Ebene `firma`; jede Änderung schreibt eine Zeile in die Kette. Schließt OPEN 18. alt: zurückgestellt (OPEN 18). |

**Entscheide des Vertragsinhabers, 08.12.2026, nach dem Sicherheitsreview des Crates:**

| Nr | Entscheid | Ort |
|---|---|---|
| H1 | Eine AWS-Kennung ist `AKIA` oder `ASIA` und genau 16 Großbuchstaben oder Ziffern, als ganzes Wort. | 9.5 |
| A1 | Der Export prüft die Pfade der herausgenommenen Agenten-Dateien gegen die Sperrliste; bei einem Treffer ist `datei` `null`. | 6.3 |
| S1 | Die Sperrliste vergleicht nach NFC und Faltung, ohne Zeichen ohne Breite, und jede Folge von Leerraum mit höchstens einem Zeilenumbruch zählt als ein Leerzeichen. Homoglyphen und Escapes bleiben offen (OPEN 27). | 9.4 |
| S2 | Stufe 12 prüft auch Name und Anschrift von Autor und Committer, den Zielzweig und den Tagnamen; der Fund nennt keinen Wert. | 6.3, 9.4 |
| F1 | Mit einer Freigabe in der Eingabe ist die Liste `verbraucht` Pflicht (fail closed). Der Hook trägt die Freigabe vor dem Push als verbraucht ein; ein gescheiterter Push braucht eine neue Freigabe. | 6.1, 6.3, 13.3 |
| A2 | Die Liste der Agenten-Dateien umfasst die Dateien weiterer Harnesses; Pfade werden vor dem Vergleich bereinigt. | 9.3 |
| Z1 | Zweigsperre und A152 gelten für jeden Ref, auch für Tags und Refs ohne Zweig. | 9.1, 9.2 |
| K2 | Ein Löschpush prüft nur das Ziel (eingetragen, Zweigsperre), keinen Inhalt; eine Umbenennung ist ein neuer Ref mit voller Prüfung. | 6.2, 8, 13.3 |
| K1 | `ssh-ordner` prüft auch den Pfad; `id_ecdsa_sk`, `id_ed25519_sk`, `.jks` und `.p8` sind Schlüsseldateien. | 9.5 |
| G2 | Eine Datei in UTF-16 mit BOM wird dekodiert und wie Text geprüft. Base64 und zerteilte Kopfzeilen bleiben offen (OPEN 11). | 9.4 bis 9.6 |

Offen mit Grund bleiben Z2 (A77 ohne Kunde, OPEN 22 und 29) und der Rest von G2 (OPEN 11). alt: auch E1 (Entwurfsmarkierung,
OPEN 28); erledigt am 14.12.2026.

**Entscheide des Vertragsinhabers, 08.12.2026, nach dem zweiten Review:**

| Nr | Entscheid | Ort |
|---|---|---|
| N1 | Die Sperrliste vergleicht zusätzlich auf einer Skelettform: NFD, dann ohne kombinierende Zeichen (Kategorie Mn), dann Faltung; Wert und Text gleich. Ein Treffer in einer der beiden Formen zählt. Mehr falsche Treffer (`Jurgen` für `Jürgen`) sind gewollt (fail closed). | 9.4 |
| S3 | Am Anfang einer Folgezeile zählen die Kommentarzeichen aus Regel 2 von 9.6 sowie `>` und ` * ` wie Leerraum; U+00AD (weiches Trennzeichen) zählt zu den Zeichen ohne Breite. | 9.3, 9.4 |
| T1 | Jedes Tag-Objekt eines gepushten annotierten Tags ist ein eigener Eintrag in `commits` (Nachricht; Tagger als Autor und Committer); alle Stufen für Nachrichten und Identitäten gelten. | 6.2, 13.3 |
| F2 | Liegt eine Freigabe vor und fehlt die Datei `verbraucht`, endet der Hook mit `et.eingabe`. | 13.3 |
| F3 | Der Hook trägt den Verbrauch unter einer Sperre ein (vom Lesen bis zum Schreiben) und schreibt über eine Nachbardatei und Umbenennen. | 13.3 |
| Z3 | Jeder Zweigname, den `git check-ref-format` erlaubt, ist gültige Eingabe; der Kern prüft die Regeln selbst, ohne git aufzurufen. | 6.2 |
| Z4 | Die Zweigsperre vergleicht ohne ASCII-Groß- und Kleinschreibung (`MAIN` gleich `main`). | 9.1 |

N2 bleibt angenommen (OPEN 27).

**Entscheide des Vertragsinhabers, 08.12.2026, nach dem dritten Review:**

| Nr | Entscheid | Ort |
|---|---|---|
| D1 | `///`, `//!`, `/**`, `/*!` und ` * ` zählen am Anfang einer Folgezeile wie die anderen Kommentarzeichen. | 9.4 |
| D2 | Jedes Zeichen der Kategorie Cf (Format) fällt wie ein Zeichen ohne Breite weg. | 9.3, 9.4 |
| D3 | Der Name im Kopf eines Tag-Objekts (`tag <name>`) wird wie ein Tagname geprüft; weicht er vom Ref-Namen ab, gelten beide. | 6.2, 13.3 |
| D4 | Die Zweigsperre vergleicht nach NFC und voller Unicode-Faltung (`ſ` gleich `s`), nicht nur in ASCII. Ersetzt den Vergleich von Z4. | 9.1 |
| D5 | Die neue Liste `verbraucht` bekommt nach dem Umbenennen den Modus der alten; ohne alte 0600. Der Besitzer bleibt der des Hooks. | 13.3 |

**Abstimmung mit dem Eigentümer des Katalogs, 04.12.2026.** Die Formen der Schlüssel im Katalog (Abschnitt 5) sind mit dem
Eigentümer von Vertrag 2 und `regelebenen` abgestimmt. Sie gelten hier als Annahme an den Katalog, nicht als Zusage dieses
Vertrags. Die Spalte „Stand“ in Abschnitt 5 nennt je Schlüssel, ob der Eigentümer ihn angenommen hat. Der Bau des Katalogs liegt
beim Eigentümer: `regelebenen` Abschnitt 15.17 (Anforderungen A81 und A84 bis 07.12.2026, der Rest bis 08.12.2026) und 15.19
(Pflichtendatei). Im Stand dieses Zweigs stehen diese Abschnitte in `rust/spec/regelebenen/README.md` noch nicht (gemessen: kein
Treffer für `ki_kennzeichnung` oder Pflichtendatei).

Verwandte Verträge: `gate` (`rust/spec/gate/README.md`), `einstellungen` (Vertrag 2), `regelebenen` (Admin-Werte, Firmenvorgabe),
`start` (Vertrag 1, Projekt und Kunde der Sitzung), `stelle` (Freigabe durch einen Menschen, Abschnitt 6), `halter`, `protokollzeile`
(Zeilenform), `modellweg` (Hostform, Vertrag 8), `personenbezug` (Pseudonyme) und `mutationskatalog`.

## 3. Begriffe

| Begriff | Bedeutung |
|---|---|
| Zielrepo | Ein Firmen- oder Kundenrepo, das ein Admin in `push_tor.zielrepos` einträgt. Nur dort prüft das Tor Inhalte. |
| Normalform | `<host>/<pfad>` eines Remotes (Abschnitt 7). Ein Repo wird nur an seiner Normalform erkannt, nie am Ordnernamen. |
| Export | Ein Baum von Dateien wird für ein Zielrepo aufbereitet. Agenten-Dateien fallen heraus, der Rest wird geprüft. |
| Push | Neue Commits und Änderungen gehen an einen Remote. Agenten-Dateien darin führen zur Ablehnung. |
| Inhaltsstufe | Eine der Stufen 11 bis 18 (Abschnitt 8). Sie laufen alle und sammeln Funde. alt: Stufen 11 bis 17. |
| Identität | Name und Anschrift eines Autors oder Committers, wie sie im Commit stehen (Feld `mail` in Eingabe und Katalog). Das Tor liest sie roh, nie über eine `.mailmap`. |
| Trailer-Block | Der letzte Absatz einer Commit-Nachricht (Abschnitt 9.7). |
| Fund | Ort eines Treffers: Änderung oder Commit, Datei, Zeile, Art, bei der Sperrliste der Index des Eintrags. Nie der Wert. |
| Hookordner | Ordner des Produkts mit dem Hook `pre-push`, für den Agenten nicht schreibbar. |
| Pflichtendatei | Ausgabe `regelebenen::pflichten::datei` mit den Pflichten A77 und A78 (Abschnitt 10.1). |
| Freigabe | Zustimmung eines Menschen für genau einen Hash, ein Ziel und einen Zweig, einmal verwendbar (A160). |

## 4. Schnitt

- **Crate `exporttor` (E6; alt: Vorschlag, OPEN 1).** Eine Bibliothek mit reinen Funktionen ohne Ein- und Ausgabe, ohne Uhr und ohne Panik:

  ```rust
  pub fn entscheide(optionen: &Optionen, pflichten: Option<&Pflichten>, eingabe: &Eingabe, verbraucht: &[Kennung]) -> Entscheid;
  pub fn normalform(remote: &str) -> Option<Zielrepo>;            // Abschnitt 7
  pub fn kennzeichnung(regel: Option<&Regel>, dateien: &[Datei]) -> Vec<Fund>;   // Abschnitt 10.2, auch für das Gate vor dem Commit
  pub fn markiere(an: bool, abgenommen: bool, text: &str) -> String;           // Abschnitt 10.3
  pub fn abnehmen(aufrufer: Aufrufer, handelnd: Option<Pseudonym>, inhalt: Sha256) -> Result<Zeile, Code>;
  pub enum Entscheid { Erlaubt { freigabe: Option<Kennung> }, NichtEingetragen, Abgelehnt { code: Code, funde: Vec<Fund>, weitere: u32 } }
  ```

  Bei gleichen Eingaben liefert `entscheide` immer dasselbe, auf jeder Plattform. Pfadregeln hängen an der Schreibung, nie am
  Betriebssystem, auf dem das Programm läuft. Die Inhaltsstufen lesen nur die übergebenen Bytes.
- **Programm `wb-export-tor` (E6; alt: Vorschlag, OPEN 1).** Die Hülle liest Aufruf, Optionen, Pflichtendatei und stdin und schreibt die
  Ausgabe (Abschnitt 6). Im Modus `hook` liest sie zusätzlich die Objekte des Repos über `git` (Abschnitt 13.3).
- **Modul `push` im Crate `gate` (E5).** Eine reine Funktion über den Befehlstext eines Shell-Aufrufs (Abschnitt 13.2). Sie braucht
  das Crate `exporttor` nicht und hält die Frist des Gate.
- **Keine Sicherheitsentscheidung aus der Umgebung.** Optionen, Pflichten, Projekt und Kunde kommen aus Dateien des Produkts und der
  Sitzung, nie aus einer Umgebungsvariable (Grundsatz 8).

## 5. Schlüssel im Katalog (Vertrag 2, regelebenen)

Annahme an den Katalog. Alle Schlüssel setzt nur ein Admin (Bereich `admin`) auf der Ebene `firma` (Richtung `nur_firma`: Ein Wert
auf einer Gruppe oder bei einer Person ist `ebenen.ebene_gesperrt`, Abschnitt 15.1 von `regelebenen`). Ein fehlender Schlüssel
heißt Vorgabe. Die Form prüft das Schema (`export-tor.schema.json`, `$defs/optionen` und `$defs/pflichten`). Die Spalte „Stand“
nennt, wer die Form angenommen hat: „abgestimmt“ (vor dem 04.12.2026), „angenommen vom Eigentümer des Katalogs, 04.12.2026“ oder
„Vorschlag“ (noch nicht angenommen).

| Schlüssel | Anforderung | Form | Vorgabe | Stand |
|---|---|---|---|---|
| `push_tor.zielrepos` | A84 | Liste ≤ 64 ohne Doppel. Eintrag in Normalform `<host>/<pfad>`: host klein nach der Hostform von Vertrag 8 (DNS-Name mit mindestens einem Punkt, keine IP-Adresse); pfad aus Segmenten `[A-Za-z0-9._-]+` mit `/`, ohne `.git`, ohne Schema, Nutzer und Port; höchstens 512 Byte ASCII. Zwei Einträge, die nach ASCII-Kleinschreibung gleich sind, lehnt der Lader ab (Fall `v-zielrepo-doppelt-gross-klein`; Schema allein sieht das nicht). alt: nur byte-gleiche Doppel (OPEN 13). | leer: Das Tor greift nirgends. | abgestimmt; Doppel ohne Groß- und Kleinschreibung: angenommen vom Eigentümer des Katalogs, 04.12.2026 |
| `push_tor.repo_projekte` | A152, A160 | Objekt `{"<host>/<pfad>": "<projekt>"}`. Schlüssel in der Normalform von `zielrepos` (Doppel ohne Groß- und Kleinschreibung lehnt der Lader ab, Fall `v-repo-projekte-doppelt-gross-klein`), Wert ein Projektschlüssel wie in `push_tor.projekte`, höchstens 256 Einträge. Der Hook nutzt die Zuordnung, wenn keine Sitzung läuft (Abschnitt 13.3). Der Kunde folgt aus dem Projekt nach Vertrag 1 (Annahme T4). | `{}` | angenommen vom Eigentümer des Katalogs, 04.12.2026 (schließt OPEN 3) |
| `export_tor.sperrliste` | A81 | Liste ≤ 1024 von `{"art": "name"\|"host"\|"kunde", "wert": "…"}`; wert 3 Zeichen bis 256 Byte UTF-8 ohne Steuerzeichen; ohne Doppel. Der Lader gibt die Liste nach `art`, dann `wert` sortiert zurück (Byte für Byte); `eintrag` der Funde zählt in dieser Reihenfolge (Abschnitt 6.3). **Vertraulich:** Kein Ausgang nennt einen Wert; die Konsole zeigt nur die Zahl je Art. alt: wert 1 bis 256 Byte (OPEN 12). | leer | abgestimmt; Untergrenze 3 Zeichen: angenommen vom Eigentümer des Katalogs, 04.12.2026 (schließt OPEN 12) |
| `export_tor.identitaeten` | Anwenderwunsch | Liste ≤ 256 von `{"name": "<muster>", "mail": "<muster>"}` ohne Doppel; beide Felder Pflicht, sonst kein Feld. Muster: 1 bis 256 Zeichen ohne Steuerzeichen, ohne `<` und `>`; `*` steht für beliebig viele Zeichen (auch keins), jedes andere Zeichen für sich (Abschnitt 9.7). **Vertraulich** wie die Sperrliste (Personenbezug): Kein Ausgang nennt einen Wert; die Konsole zeigt nur die Zahl. | `[]`: Die Prüfung der Identität ist aus. | Vorschlag (E8) |
| `export_tor.trailer_verboten` | Anwenderwunsch | Liste ≤ 64 von Trailer-Namen `^[A-Za-z][A-Za-z0-9-]{0,63}$`; zwei Namen, die nach ASCII-Kleinschreibung gleich sind, lehnt der Lader ab (Fall `v-trailer-doppelt-gross-klein`). Der Lader gibt die Liste sortiert zurück (Byte für Byte); `eintrag` der Funde zählt in dieser Reihenfolge (Abschnitt 6.3). Vertraulich wie die Sperrliste. | `[]`: Die Prüfung der Trailer ist aus. | Vorschlag (E8) |
| `push_tor.gesperrte_zweige` | A160 | Liste ≤ 64 ohne Doppel. Eintrag `@hauptzweig` (der Zweig, auf den HEAD des Remotes zeigt) oder ein Zweigname ohne `refs/heads/`: 1 bis 255 Byte ASCII aus `[A-Za-z0-9._/-]`, kein `/` am Anfang oder Ende, kein `//`, kein `..`, kein Segment mit `.` am Anfang, nicht auf `.lock`. Eine leere Liste ist erlaubt. | `["@hauptzweig"]`. **Unterschied zu E1:** Die Vorgabe ist nicht „aus“, weil A160 den Hauptzweig als Vorgabe nennt. | angenommen vom Eigentümer des Katalogs, 04.12.2026; alt: Vorschlag dieses Vertrags |
| `push_tor.projekte` | A152 | Objekt, Schlüssel = Projektschlüssel `^[a-z0-9][a-z0-9._-]{0,63}$`, höchstens 256. Wert `{"branchmodell": null \| "gitflow" \| {"muster": [...]}, "ticket": null \| {"muster": "<regex>"}}`. Nur die Ebene `firma` setzt den Schlüssel; eine Gruppe nie (schließt OPEN 2). alt: Frage, ob Gruppen ihn setzen dürfen. | fehlt: beide `null` (aus) | angenommen vom Eigentümer des Katalogs, 04.12.2026; alt: Vorschlag dieses Vertrags |
| `….branchmodell.muster` | A152 | Liste 1 bis 64 ohne Doppel; Eintrag ein Zweigname wie oben oder `<präfix>/*` (`*` nur als ganzes letztes Segment; trifft ein oder mehr weitere Segmente), jedes von beiden auch mit `refs/` davor (nie `refs/heads/`), höchstens 255 Byte (Z1). `"gitflow"` steht für `["main", "develop", "feature/*", "release/*", "hotfix/*"]`. Vergleich byte-genau. alt: ohne `refs/`. | – | Vorschlag |
| `….ticket.muster` | A152 | Regulärer Ausdruck in der Syntax des Rust-Crates `regex`, 1 bis 256 Byte druckbares ASCII. Der Treffer muss bei Byte 0 der Commit-Nachricht beginnen. Jeder neue Commit des Pushs wird geprüft. | – | Vorschlag |
| Pflichtendatei `ki_kennzeichnung` | A77 | Objekt je Kunde (Kundenschlüssel): `{"an": bool, "text": "…", "orte": ["doku"\|"quelltext", …]}`; text UTF-8 ohne Steuerzeichen, 1 bis 512 Byte; orte nicht leer, wenn `an` true ist. Einen Kunden ohne Gegenstück in `kunden[]` lehnt der Lader nicht als Ganzes ab: Nur der Eintrag dieses Kunden wirkt nicht (Code `ebenen.kunde_unbekannt`), und für diesen Kunden gelten die Vorgaben der Firma (`entwurf_sperrt` Vorgabe true); das Tor sieht den Eintrag nie. alt: Der Lader lehnt die Datei ab. | `{}` | abgestimmt; der Eintrag eines Kunden ohne Gegenstück wirkt nicht (`ebenen.kunde_unbekannt`): Bau im Katalog angenommen (Annahme K1); alt: Ablehnung der Datei |
| Pflichtendatei `entwurfsmarkierung` | A78 | `bool`; der Text ist fest `Entwurf, KI-unterstützt`. | `false` | abgestimmt |
| `export_tor.entwurf_sperrt` (Pflichtendatei, Feld `entwurf_sperrt`) | A78, E7 | `bool`. Mit `true` sperrt ein nicht abgenommener Entwurf das Zielrepo (Stufe 17). Das Tor liest den Wert nur aus der Pflichtendatei, nie aus `optionen` (Fall `v-entwurf-sperrt-in-optionen`). Grund: Es gibt eine Quelle; die Pflichtendatei trägt alle Pflichten des Tors. Abschalten nur auf der Ebene `firma`; jede angenommene Änderung schreibt die Zeile `regel.geaendert` (Annahme R1). | `true`. **Unterschied zu E1 (E7):** Die Vorgabe ist an. Das Tor wirkt damit nur, wenn `entwurfsmarkierung` true ist; mit allen Vorgaben bleibt es aus. | Vorschlag (E7) |

- **Pflichtendatei.** RFC 8785 mit genau den Feldern `entwurf_sperrt`, `entwurfsmarkierung`, `fassung` (1) und `ki_kennzeichnung`
  (in dieser Reihenfolge, wie RFC 8785 sie ordnet). alt: drei Felder ohne `entwurf_sperrt`. `fassung` bleibt 1, weil es noch keine
  gebaute Datei gibt. Fehlt ein Feld, ist die Datei bei eingeschaltetem Tor ungültig (fail closed, Abschnitt 10.1). Sie liegt in der
  Sitzung neben der Regeldatei des Gate, mit denselben Rechten. Export-Tor und Hook lesen sie dort (Abschnitt 10.1).
- **Vertraulichkeit von `identitaeten` und `trailer_verboten`.** Beide Listen kommen aus der Firmenvorgabe und stehen nie in einer
  Ausgabe, einer Protokollzeile oder einer Meldung der Konsole. Das Abschalten, Ändern oder Leeren schreibt die Zeile
  `regel.geaendert` mit den Prüfsummen `alt` und `neu` (Annahme R1), nie einen Wert.
- **A80, A82, A83 haben keine Schlüssel.** Ihre Listen und Regeln stehen fest in diesem Vertrag (Abschnitt 9). Sie wirken, sobald
  ein Zielrepo eingetragen ist. Die Schwellen von A83 sind Abnahmewerte, keine Optionen.
- **Freigabe (A160)** ist kein Schlüssel. Sie kommt von der Freigabe-Funktion (Abschnitt 9.1).
- **Eintrag eines Zielrepos unter Linux (Nachtrag 16.12.2026).** Ein erhöhter Admin trägt ein Zielrepo mit `wb vorgabe setzen zielrepo <konto> <url>` in die Datei `optionen` ein, die `hook.json` der Person nennt (Vertrag `paket`, Teil „wb vorgabe“). Der Befehl prüft die URL mit `normalform` und `eintrag_gueltig` dieses Vertrags (Abschnitt 7), die Datei mit `Optionen::laden` und `hook.json` mit `hook::optionen_pfad`, also ohne zweite Regel.
- **Zuordnung eines Remotes unter Linux (Nachtrag 16.12.2026).** Ein erhöhter Admin ordnet mit `wb vorgabe setzen repo-projekt <konto> <url> <projekt>` die Normalform eines Remotes in `push_tor.repo_projekte` derselben Datei einem Projekt zu (Vertrag `paket`, Teil „wb vorgabe“); erst damit kommt ein Push ohne Sitzung an Stufe 4 vorbei, und das Projekt prüft der Befehl mit `schluessel_gueltig`, das dafür als `optionen::schluessel_gueltig` öffentlich ist.
- **Kunde eines Exports** ist der Kunde des Projekts aus dem Start (Vertrag 1), nie eine Angabe des Zielrepos.

## 6. Aufruf, Eingabe, Ausgabe

### 6.1 Aufruf (V)

| Aufruf | Zweck |
|---|---|
| `wb-export-tor --version` | rc 0, stdout genau `wb-export-tor <a.b.c>` und LF |
| `wb-export-tor pruefe --seite <push\|export> --optionen <pfad> [--pflichten <pfad>] [--verbraucht <pfad>]` | Entscheidung über die Eingabe auf stdin; Kern für Fälle, Hook und Server |
| `wb-export-tor hook pre-push <remote-name> <remote-url>` | vom Hook `pre-push` aufgerufen; baut die Eingabe aus dem Repo (Abschnitt 13.3) |
| `wb-export-tor hook pre-receive --optionen <pfad> [--pflichten <pfad>] [--verbraucht <pfad>] [--zuordnung <pfad>] [--freigaben <ordner>]` | vom Hook `pre-receive` auf dem Git-Server aufgerufen; baut die Eingabe je Ref aus dem Repo des Servers und entscheidet über den ganzen Push (Abschnitt 13.8) |
| `wb-export-tor einrichtung-pruefen --hookordner <pfad> --repo <pfad> --konto <kennung> [--container <sid>]` | Startprüfung des Hookordners und des Repos (Abschnitt 13.4); `--container` gibt es nur unter Windows, dort ist es Pflicht |
| `wb-export-tor push --hookordner <pfad> --repo <pfad> --url <url> --quelle <ref> --ziel <ref>` | Push eines Menschen aus dem Worktree eines Agenten (Abschnitt 13.6) |
| `wb-export-tor einrichtung-umstellen --hookordner <pfad> --repo <pfad> [--hookpfad-setzen [--ohne-anker]]` | Einrichtungsschritt eines Menschen: Hookpfad und Zustimmung zu `refs/agenten/` in der `config` seines Repos (Abschnitt 13.7) |

Jede Option höchstens einmal, jede mit genau einem Wert, in beliebiger Reihenfolge; nur die Schalter `--hookpfad-setzen`
und `--ohne-anker` von `einrichtung-umstellen` haben keinen Wert. Jeder andere Aufruf endet mit rc 64, leerem
stdout und der Zeile `wb-export-tor: et.aufruf` auf stderr; das Programm liest dann weder stdin noch eine Datei.
Heißt das Programm im Aufruf `pre-push.exe` oder `pre-commit.exe`, stellt es den Argumenten `hook pre-push` oder `hook pre-commit` voran
(Form der Hooks unter Windows, Abschnitt 13.3). alt: ohne diesen Satz.
`--verbraucht` nennt eine Datei mit einer JSON-Liste der schon verbrauchten Kennungen von Freigaben. Trägt die Eingabe eine
Freigabe, ist `--verbraucht` Pflicht; ohne die Option endet `pruefe` mit `et.eingabe` (F1, fail closed, Fall `a160-ohne-verbraucht`).
Grund: Ohne die Liste ginge dieselbe Freigabe beliebig oft durch. alt: Ohne die Option galt jede Freigabe als unverbraucht.

### 6.2 Eingabe von `pruefe` (V)

stdin trägt genau ein JSON-Objekt in UTF-8, höchstens 67 108 864 Byte (64 MiB), strenges JSON wie im Vertrag `gate` (kein doppelter
Schlüssel, kein Text nach dem Objekt).

```json
{"fassung": 1, "seite": "push", "projekt": "p-beispiel", "kunde": null,
 "ziel": {"url": "https://git.example.invalid/team/produkt.git", "zweig": "feature/x", "hauptzweig": "main"},
 "commits": [{"hash": "<40 oder 64 hex>", "nachricht": "PRJ-1 Text",
              "autor": {"name": "Mira Muster", "mail": "mira.muster@example.invalid"},
              "committer": {"name": "Mira Muster", "mail": "mira.muster@example.invalid"}}],
 "aenderungen": [{"pfad": "src/lib.rs", "art": "neu", "inhalt": {"text": "…"}}],
 "freigabe": null}
```

- `pfad`: relativ zum Repo, Trenner `/`, kein `/` am Anfang, kein Segment `.` oder `..`, kein `\`, höchstens 4096 Byte, im Push
  eindeutig. `art`: `neu`, `geaendert` oder `geloescht` (Export: nur `neu`). `inhalt`: `{"text": …}` oder `{"hex": …}`; `null` nur
  bei `geloescht`. Eine gelöschte Datei hat keine Funde.
- `ziel.hauptzweig` ist im Push Pflicht: der Zweig, auf den HEAD des Remotes zeigt. `commits` ist im Push nicht leer; der letzte
  Eintrag ist der Kopf des Pushs.
- **Annotierte Tags (T1, Entscheid des Vertragsinhabers, 08.12.2026).** Pusht git ein Tag-Objekt, steht jedes Tag-Objekt der Kette
  als eigener Eintrag nach den Commits, das innerste zuerst und das gepushte zuletzt: `hash` ist der Hash des Tag-Objekts,
  `nachricht` die Nachricht des Tags, `autor` und `committer` sind beide der Tagger (ohne Tagger beide leer). Alle Stufen für
  Nachrichten und Identitäten gelten für sie wie für einen Commit (Fall `a81-tag-objekt`). Eine Freigabe für einen annotierten
  Tag nennt darum den Hash des Tag-Objekts. Grund: Nachricht und Tagger erscheinen im Zielrepo so sichtbar wie ein Commit. Eine
  Kette mit mehr als 16 Tag-Objekten ist `et.eingabe`. alt: Der Hook löste den Tag zum Commit auf; das Tag-Objekt blieb ungeprüft.
- **Name im Tag-Objekt (D3, Entscheid des Vertragsinhabers, 08.12.2026).** Jedes Tag-Objekt nennt in seinem Kopf einen Namen
  (`tag <name>`). Weicht `refs/tags/<name>` vom Ref-Namen des Ziels ab, gibt der Hook für diese Zeile zusätzlich eine Eingabe mit
  `ziel.zweig` `refs/tags/<name>` und der Änderung der Bäume an `pruefe`; es gelten beide Namen, also Sperrliste und Zweigsperre
  (Z1) für jeden. Ein Tag-Objekt ohne Namen ist `et.eingabe` (Fall `a81-tag-objekt`, Schritte `hook-tag-name` und
  `hook-tag-name-gleich`). Eine Freigabe passt zu genau einem Namen; mit abweichendem Namen geht ein gesperrter Tag darum nie
  durch (fail closed). Grund: `git show` zeigt den Namen aus dem Objekt im Zielrepo. alt: Nur der Ref-Name wurde geprüft.
- `ziel.zweig` ist ein Zweigname ohne `refs/heads/` oder der volle Name eines Refs außerhalb von `refs/heads/` (`refs/tags/v1`,
  `refs/for/main`): `refs/` und danach ein Name in der Form eines Zweigs, nie `refs/heads/…` (Z1). `null` steht für einen Ref ohne
  Namen. alt: Ein Tag hatte `zweig` `null`.
- **Form eines Zweignamens (Z3, Entscheid des Vertragsinhabers, 08.12.2026).** Gültig ist jeder Name, den `git check-ref-format`
  erlaubt, mit 1 bis 255 Byte und nicht mit `refs/` am Anfang. Der Kern prüft die Regeln von git selbst und ruft git nicht auf:
  keine Steuerzeichen (U+0000 bis U+001F, U+007F), kein Leerzeichen, keines von `~ ^ : ? * [ \`, kein `..`, kein `@{`, nicht der
  Name `@`, kein `/` am Anfang oder Ende, kein `//`, kein `.` am Ende, kein Segment mit `.` am Anfang oder `.lock` am Ende. Jedes
  andere Zeichen ist erlaubt, auch UTF-8 (`feature+x`, `fix#12`, `fähre`; Fall `a160-refnamen`). Grund: Ein Name, den git annimmt,
  darf das Tor nicht als ungültige Eingabe abweisen; der Hook gäbe sonst für einen legalen Push `et.eingabe`. Die Optionen behalten
  die Form des Katalogs (Abschnitt 5, `[A-Za-z0-9._/-]`); ein Eintrag in `gesperrte_zweige` oder ein Muster mit anderen Zeichen
  bleibt ungültig. alt: nur `[A-Za-z0-9._/-]`.
- **Löschpush (K2).** Das Löschen eines Refs steht als genau ein Commit mit dem Null-Hash (40 oder 64 Nullen), leerer Nachricht und
  leerer Identität (`{"name": "", "mail": ""}`) und ohne Änderung in der Eingabe. Ein Null-Hash in jeder anderen Form ist
  `et.eingabe` (Fall `a160-loeschpush`, Schritte `nullhash-mit-aenderung` und `nullhash-mit-nachricht`).
- `commits[i].autor` und `commits[i].committer` sind im Push Pflicht, je ein Objekt `{"name": …, "mail": …}` mit genau diesen zwei
  Feldern (im Export gibt es keine Commits). Jeder Text ist UTF-8, 0 bis 512 Byte, ohne Steuerzeichen (U+0000 bis U+001F, U+007F)
  und ohne `<` und `>`, die in einer Identität von git nicht stehen können. Name und Anschrift stehen roh da, wie der Commit sie
  trägt, nie in der Form einer `.mailmap` (Abschnitt 13.3). Die Commits stehen von alt nach neu. alt: ein Commit hatte nur `hash`
  und `nachricht`.
- `projekt` und `kunde` kommen aus dem Start der Sitzung (Vertrag 1), nie aus dem Repo oder einer Umgebungsvariable. Ohne Sitzung
  nimmt der Hook das Projekt aus `push_tor.repo_projekte` (Abschnitt 13.3). `projekt` ist `null`, wenn der Hook weder Sitzung noch
  Zuordnung findet; das gibt es nur im Push. Ist dann `push_tor.zielrepos` nicht leer, ergibt Stufe 4 `et.projekt_unbekannt`;
  ist die Liste leer, gilt A152 nicht (kein Projekt, kein Eintrag in `push_tor.projekte`). Im Export ist `null` ein `et.eingabe`.
  alt: `projekt` war immer ein Schlüssel.
- Jede Abweichung ergibt `et.eingabe`; mehr als 64 MiB ergibt `et.eingabe_gross`, ohne dass der Rest gelesen wird.

### 6.3 Ausgabe (V)

stdout trägt genau eine Zeile JSON mit dieser Reihenfolge der Schlüssel und ohne Leerzeichen; stderr trägt `wb-export-tor: <code>`
bei jeder Ablehnung und jedem Fehler. Vor `et.hookpfad_falsch` aus der Prüfung des Git-Ordners (Abschnitt 13.3) steht
eine zweite Zeile `wb-export-tor: <grund>` mit festem ASCII-Text; die Zeile mit dem Code ist immer die letzte.

```json
{"entscheidung":"abgelehnt","code":"et.sperrliste","grund":"Eintrag der Sperrliste gefunden","funde":[{"stufe":"et.sperrliste","aenderung":0,"commit":null,"datei":"doku/a.md","zeile":2,"art":"name","eintrag":1}],"weitere":0,"ausgeschlossen":null,"uebernommen":null,"freigabe":null}
```

- `entscheidung`: `erlaubt`, `nicht_eingetragen` (das Tor greift für den Inhalt nicht ein) oder `abgelehnt`.
- **Fund.** `aenderung` (Index in `aenderungen`) oder `commit` (Index in `commits`), höchstens eins von beiden. Nur ein Fund der
  Sperrliste im Zweig- oder Ref-Namen des Ziels hat keins von beiden; dann sind auch `datei` und `zeile` `null` (S2, Fall
  `a81-autor-und-zweig`). Ein Fund der Sperrliste in Name oder Anschrift von Autor oder Committer hat `commit` und `zeile` `null`;
  je Commit und Eintrag gibt es davon einen. alt: genau eins von beiden. `datei` ist der Pfad,
  außer der Pfad selbst enthält einen Eintrag der Sperrliste: dann ist `datei` in allen Funden dieser Änderung `null`. Je Zeile und
  Regel gibt es einen Fund, bei der Sperrliste je Zeile und Eintrag; in Stufe 14 ergibt eine Zeile höchstens einen Fund
  (`ssh-ordner` vor `schluesseldatei`). `zeile` zählt ab 1; `null` bei einem Treffer im Pfad, bei
  einer Datei, die kein UTF-8 ist, und bei Agenten-Dateien. `eintrag` ist bei `et.sperrliste` der Index in der **sortierten** Sperrliste ab 1, bei
  `et.trailer` der Index in der **sortierten** Liste `trailer_verboten` ab 1, sonst `null`. Sortiert heißt wie im Lader
  `regelebenen::tore`: die Sperrliste nach dem Text von `art`, dann nach `wert`, die Trailer-Namen nach dem Text, jeweils Byte für
  Byte (die Funktionen `export_sperrliste` und `export_trailer_verboten` sortieren mit `sort_unstable` auf `String`, also nach den Bytes
  des UTF-8-Textes, nicht ohne ASCII-Groß- und Kleinschreibung). Der Index zählt nie in der Reihenfolge der Datei; das Programm sortiert beim Laden selbst, eine
  schon sortierte Liste bleibt gleich. Auch der Index nennt nie den Wert. Das Treffen eines Trailers und die Ablehnung von Doppeln bleiben ohne ASCII-Groß- und Kleinschreibung; nur der Index folgt der Byte-Ordnung. alt: ohne diesen Satz. `art` nennt die Regel (Abschnitt 9). Funde stehen in der
  Reihenfolge der Stufen, dann Änderungen vor Commits vor dem Ziel, dann Index, Zeile und Eintrag; im Commit stehen die Zeilen der
  Nachricht vor dem Fund in Autor und Committer. Höchstens 100 Funde; `weitere` zählt den Rest.
  alt: `eintrag` nur bei `et.sperrliste`. alt: `eintrag` zählte in der Reihenfolge der Datei.
- **Fund der Stufe 18** (Abschnitt 9.7). Er hat `commit` (nie `aenderung`), `datei` null und `art` `autor`, `committer` oder
  `trailer`. Bei `et.identitaet` sind `zeile` und `eintrag` null: Eine fremde Identität trifft keinen Eintrag, es gibt also keinen
  Index. Bei `et.trailer` nennt `zeile` die Zeile der Nachricht (ab 1) und `eintrag` den Index in der sortierten Liste `trailer_verboten`. Ein Fund nennt nie
  einen Namen, eine Anschrift, den Wert eines Trailers oder ein Muster der Firma, nur Commit, Feld und Index; so bleibt auch eine
  Anschrift aus dem Commit außerhalb der Ausgabe. Je Commit steht `autor` vor `committer`.
- **Vertraulichkeit (E2).** Keine Zeile auf stdout oder stderr, keine Protokollzeile und kein Fehlertext enthält einen Wert der
  Sperrliste, den Text eines Geheimnisses oder einer Schlüsseldatei, eine Zeile aus einer geprüften Datei, Name oder Anschrift aus
  `autor` oder `committer` eines Commits, ein Muster aus `identitaeten` oder einen Namen aus `trailer_verboten`. Grundtexte sind fest
  und ASCII. Der Läufer prüft das für jeden Schritt jedes Falls (Abschnitt 16). alt: ohne Name, Anschrift, Muster und Trailer-Namen.
- Export: `ausgeschlossen` listet die herausgenommenen Agenten-Dateien (`aenderung`, `datei`, `art`), `uebernommen` zählt den Rest.
  Im Push sind beide `null`. Enthält der Pfad einer herausgenommenen Datei einen Eintrag der Sperrliste (Vergleich wie Abschnitt 9.4),
  ist `datei` `null` (A1, E2; Fall `a80-sperrwert-im-pfad`). alt: `datei` nannte jeden Pfad.
- `freigabe` nennt die Kennung einer gültig benutzten Freigabe. Der Aufrufer trägt sie **vor** dem Push als verbraucht ein; ein
  gescheiterter Push braucht eine neue Freigabe (F1). Grund: git hat keinen Hook nach einem gelungenen Push; ein Eintrag danach
  wäre im Hook nicht umsetzbar, und eine Freigabe darf nie zweimal wirken (fail closed). alt: nach dem gelungenen Push.

### 6.4 Codes und Exitcodes (V)

| Code | Art | Grund (fester Text) | rc |
|---|---|---|---|
| `et.aufruf` | Aufruf | – (nur stderr) | 64 |
| `et.eingabe`, `et.eingabe_gross` | Fehler | `Eingabe ungueltig`, `Eingabe zu gross` | 65 |
| `et.vorgabe_ungueltig` | Fehler | `Optionen ungueltig` | 66 |
| `et.pflichten_ungueltig` | Fehler | `Pflichtendatei fehlt oder ungueltig` | 66 |
| `et.projekt_unbekannt` | Ablehnung | `Projekt des Repos unbekannt` | 1 |
| `et.zweig_gesperrt` | Ablehnung | `Zweig gesperrt, Freigabe noetig` | 1 |
| `et.freigabe_ungueltig` | Ablehnung | `Freigabe passt nicht` | 1 |
| `et.freigabe_verbraucht` | Ablehnung | `Freigabe schon verbraucht` | 1 |
| `et.kein_vorspulen` | Ablehnung (nur Hook `pre-receive`, 13.8) | `Push ersetzt Commits am Server, kein Vorspulen` | 1 |
| `et.release_offen` | Ablehnung (nur Hook `pre-receive`, 13.8) | `Ein Release-Zweig besteht schon am Server` | 1 |
| `et.zweig_modell` | Ablehnung | `Zweigname ausserhalb des Branchmodells` | 1 |
| `et.ticket_fehlt` | Ablehnung | `Ticket-Schluessel fehlt` | 1 |
| `et.agentendatei` | Ablehnung | `Agenten-Datei im Push` | 1 |
| `et.sperrliste` | Ablehnung | `Eintrag der Sperrliste gefunden` | 1 |
| `et.geheimnis` | Ablehnung | `Geheimnis gefunden` | 1 |
| `et.schluesselpfad` | Ablehnung | `Schluesselpfad gefunden` | 1 |
| `et.frage_an_person` | Ablehnung | `Frage oder Anmerkung an eine Person` | 1 |
| `et.kennzeichnung_fehlt` | Ablehnung | `KI-Kennzeichnung fehlt` | 1 |
| `et.entwurf` | Ablehnung | `Entwurf nicht abgenommen` | 1 |
| `et.entwurf_offen` | Ablehnung (nur Hook, Stufe 17) | `Entwurf offen, Arbeitsordner nicht abgenommen` | 1 |
| `et.identitaet` | Ablehnung | `Commit-Identitaet nicht erlaubt` | 1 |
| `et.trailer` | Ablehnung | `Trailer verboten` | 1 |
| `et.jira_befehl` | Ablehnung (nur Hook `pre-receive`, 13.8) | `Jira-Befehl in einer Commit-Nachricht, eigene Freigabe noetig` | 1 |
| `et.hook_fehlt`, `et.hookordner_schreibbar`, `et.hookpfad_falsch` | Startfehler | `Hook fehlt`, `Hookordner schreibbar`, `core.hooksPath falsch` | 1 |
| `et.hook_ohne_endung` | Startfehler (nur unter Windows, Abschnitt 13.4) | `pre-push oder pre-commit ohne Endung im Hookordner, entfernen oder einrichtung-umstellen neu ausfuehren` | 1 (alt: 69) |
| `et.hookleer` | Startfehler (nur unter Windows, Abschnitt 13.3, „Kein Hookordner unter Windows“) | `Kein Hookpfad ohne Hooks fuer git` | 1 |
| `et.git_fassung` | Startfehler (Abschnitt 13.3, „Festes Netz jedes git-Aufrufs“: git unter 2.45 oder unbekannte Form; alt: ohne) | `git des Hosts zu alt oder unlesbar` | 1 |
| `et.git_fassung_hooks` | Startfehler (Abschnitt 13.3, „Festes Netz jedes git-Aufrufs“: jede Fassung 2.54; alt: ohne) | `git 2.54 sperrt keine Hooks aus der Konfiguration` | 1 |
| `et.git_konfig` | Startfehler (nur unter Windows, Abschnitt 13.3, „Festes Netz jedes git-Aufrufs“: die Datei `leer.gitconfig` im Hookordner ist keine einfache Datei oder nicht leer, oder der Ordner ist nicht der des Hooks; alt: ohne) | `Leere Konfigurationsdatei fuer git fehlt oder ist nicht leer` | 1 |
| `et.ziel_nicht_eingetragen` | Ablehnung (nur Hook, Stufe 8 des Hooks) | `Ziel nicht eingetragen` | 1 |
| `et.agentenref` | Ablehnung (nur Hook, Stufe 5, und `push`, Abschnitte 13.3 und 13.6) | `Arbeit eines Agenten, erst in einen eigenen Zweig uebernehmen oder Freigabe noetig` | 1 |
| `et.mensch_fehlt` | Ablehnung (nur `push`, Abschnitt 13.6) | `Kein Mensch am Befehl` | 1 |
| `et.push_gescheitert` | Fehler (nur `push`, Abschnitt 13.6) | `Push gescheitert` | 1 |
| `et.umstellung_lage` | Ablehnung (nur `einrichtung-umstellen`, Abschnitt 13.7) | `Repo nicht umstellbar` | 1 |
| `et.umstellung_gesperrt` | Ablehnung (nur `einrichtung-umstellen`; Einstellung oder Untermodul) | `Einstellung oder Untermodul im Repo gesperrt` | 69 |
| `et.umstellung_gescheitert` | Fehler (nur `einrichtung-umstellen`; die `config` oder ein Recht ließ sich nicht schreiben) | `Umstellung gescheitert` | 1 |
| `et.umstellung_geteilt` | Ablehnung (nur `einrichtung-umstellen`; `core.sharedRepository` ist gesetzt) | `Repo fuer eine Gruppe geteilt` | 1 |
| `et.abnahme_agent` | Ablehnung (Bibliothek) | `Abnahme nur durch einen Menschen` | – |
| `et.intern` | Fehler | `Interner Fehler` | 70 |

`erlaubt` und `nicht_eingetragen` enden mit rc 0. Im Hook wird `nicht_eingetragen` zur Ablehnung `et.ziel_nicht_eingetragen`
(Abschnitt 13.3, Stufe 8 des Hooks); `pruefe` antwortet weiter `nicht_eingetragen`. Eine Panik beantwortet ein Panik-Hook wie im Vertrag `gate`: rc 70 mit
`et.intern`, nie rc 0, ohne Text aus der Panik. Dafür gibt es keine Falldatei; der Test läuft gegen das gebaute Programm.

## 7. Normalform eines Remotes (V)

`normalform(remote)` bildet https, ssh und die kurze ssh-Form auf `<host>/<pfad>` ab:

1. `https://[nutzer@]host[:port]/pfad`, `ssh://[nutzer@]host[:port]/pfad` und `[nutzer@]host:pfad` (ohne `/` vor dem `:`) werden
   erkannt. Nutzer und Port fallen weg. Jede andere Form (`file://`, ein Pfad, `git://` und alles Übrige) ist nicht abbildbar.
2. Der Host wird klein geschrieben und muss die Hostform von Vertrag 8 erfüllen. Eine IP-Adresse oder ein Name ohne Punkt ist nicht
   abbildbar.
3. Vom Pfad fallen ein `/` am Ende und danach ein `.git` am Ende weg. Jedes Segment muss `[A-Za-z0-9._-]+` sein und darf nicht `.`
   oder `..` sein.
4. **Vergleich ohne Groß- und Kleinschreibung (V).** Normalform des Remotes und Eintrag gelten als gleich, wenn sie nach ASCII-Kleinschreibung
   gleich sind. Grund: Die verbreiteten Git-Hosts behandeln Besitzer und Repo ohne Groß- und Kleinschreibung; ein Agent erreichte
   dasselbe Repo sonst mit anderer Schreibung am Tor vorbei (fail closed).
5. **Nicht abbildbar und die Liste nicht leer: Das Tor greift** (fail closed). Bei leerer Liste greift es nicht.
6. Ein Repo wird nie an seinem Ordnernamen erkannt (Grund: Ein gleichnamiger Ordner wurde früher fälschlich als Zielrepo behandelt).
7. **Andere Namen der Forges (Entscheid des Orchestrators, 08.12.2026).** Nach dem Kleinschreiben gelten `ssh.github.com` und
   `www.github.com` als `github.com`, `altssh.gitlab.com` und `www.gitlab.com` als `gitlab.com`, `altssh.bitbucket.org` und
   `www.bitbucket.org` als `bitbucket.org` (Fälle `h-ssh-github-443`, `h-www-github`). Grund: Unter diesen Namen erreicht ein Agent
   dasselbe Repo; ohne die Abbildung wäre es kein Zielrepo. Andere Namen derselben Domain (etwa `web.github.com`) bleiben eigene Hosts.

## 8. Prüfreihenfolge (V)

Die Stufen 1 bis 10 entscheiden allein: Die erste zutreffende beendet die Prüfung. Die Inhaltsstufen 11 bis 18 laufen alle; der Code
ist der der ersten Stufe mit einem Fund, die Funde aller Stufen stehen in `funde`. alt: Die Inhaltsstufen waren 11 bis 17.

| Stufe | Prüfung | Code | Seite |
|---|---|---|---|
| 1 | Aufruf gültig | `et.aufruf` | beide |
| 2 | Optionen lesbar, strenges JSON, Schema `optionen` | `et.vorgabe_ungueltig` | beide |
| 3 | stdin höchstens 64 MiB | `et.eingabe_gross` | beide |
| 4 | Eingabe nach Abschnitt 6.2; im Push: `projekt` ist `null` und `push_tor.zielrepos` ist nicht leer | `et.eingabe`, `et.projekt_unbekannt` | beide (`et.projekt_unbekannt`: push) |
| 5 | Zweig in `gesperrte_zweige` ohne Freigabe; im Hook auch: lokaler Ref unter `refs/agenten/` ohne Freigabe, gleich welcher Zweig (Abschnitt 13.3; alt: ohne diesen Fall); Freigabe für anderen Hash, Ziel oder Zweig; Freigabe schon verbraucht | `et.zweig_gesperrt`, im Hook `et.agentenref`, `et.freigabe_ungueltig`, `et.freigabe_verbraucht` | push |
| 6 | Branchmodell des Projekts gesetzt und der Zweig passt nicht | `et.zweig_modell` | push |
| 7 | Ticket-Muster des Projekts gesetzt und ein neuer Commit beginnt nicht damit | `et.ticket_fehlt` | push |
| 8 | Liste der Zielrepos leer, oder Normalform abbildbar und nicht eingetragen | `nicht_eingetragen`, rc 0 | beide |
| 9 | Pflichtendatei fehlt, ist nicht lesbar, nicht RFC 8785 oder nicht im Schema `pflichten` | `et.pflichten_ungueltig` | beide |
| 10 | Export: Agenten-Dateien herausnehmen (Abschnitt 9.3), kein Code | – | export |
| 11 | Agenten-Datei unter den Änderungen | `et.agentendatei` | push |
| 12 | Eintrag der Sperrliste in Pfad, Inhalt, Commit-Nachricht, Name oder Anschrift von Autor oder Committer, Zweig- oder Ref-Name des Ziels | `et.sperrliste` | beide |
| 13 | Geheimnis im Inhalt oder in der Commit-Nachricht | `et.geheimnis` | beide |
| 14 | Schlüsselpfad im Pfad oder im Inhalt | `et.schluesselpfad` | beide |
| 15 | Frage oder Anmerkung an eine Person, im Inhalt oder in der Commit-Nachricht | `et.frage_an_person` | beide |
| 16 | Kennzeichnung des Kunden fehlt (nur mit `an` für den Kunden der Sitzung) | `et.kennzeichnung_fehlt` | beide |
| 17 | Entwurfsmarkierung steht (nur mit `entwurfsmarkierung` true und `entwurf_sperrt` true); im Hook zuerst der Zustand des Entwurfs der Sitzung (Abschnitt 10.3, Zustand `offen`) | `et.entwurf_offen`, dann `et.entwurf` | beide; `et.entwurf_offen` nur push |
| 18 | Identität und Trailer: Autor oder Committer eines neuen Commits steht nicht in `identitaeten` (nur mit nicht leerer Liste); ein Trailer-Name aus `trailer_verboten` steht im Trailer-Block (nur mit nicht leerer Liste). Erst `et.identitaet`, dann `et.trailer` | `et.identitaet`, `et.trailer` | push |
| 19 | sonst | `erlaubt`, rc 0 | beide |

alt: Stufe 17 galt nur mit `entwurfsmarkierung` true; die Stufe „sonst“ war Stufe 18.

- Die Zweigsperre (Stufe 5) und A152 (Stufen 6, 7) gelten für jeden Push, auch in ein nicht eingetragenes Repo (A160: „kein
  Agentenweg umgeht es“; A152: Einstellung je Projekt), und für jeden Ref, auch einen Tag oder einen Ref ohne Zweig (Z1, Abschnitt
  9.1). alt: Ein Tag hatte keinen Zweig, und die Stufen 5 bis 7 liefen für ihn nicht.
- **Löschpush (K2).** Für einen Löschpush (Abschnitt 6.2) laufen nur die Stufen 4, 5 und 8: Er prüft, ob das Ziel eingetragen ist
  und ob der Zweig gesperrt ist; Stufe 5 verlangt dann eine Freigabe mit dem Null-Hash als `hash`. Die Stufen 6, 7 und 9 bis 18
  laufen nicht, denn ein gelöschter Ref bringt keinen Inhalt und keinen Commit. Ein eingetragenes Ziel ergibt `erlaubt` (Fall
  `a160-loeschpush`). alt: Das Löschen stand als Commit mit leerer Identität in der Eingabe, und Stufe 18 oder die Ticket-Pflicht
  lehnten es ab (OPEN 25 b). Eine gültige Freigabe hebt nur die Zweigsperre auf; die Stufen 6 bis 19 laufen
  weiter. Die Inhaltsstufen gelten nur für eingetragene oder nicht abbildbare Zielrepos. alt: Stufen 6 bis 18.
- Ist das Tor für das Zielrepo aus (Stufe 8), liest das Programm die Pflichtendatei nicht.
- **Warum Stufe 18 nach Stufe 17 steht (V).** Die Stufen 11 bis 17 prüfen, was im Push steht: Dateien und Nachrichten. Stufe 18 prüft,
  von wem die Commits stammen, und liest keine Datei. Erstens bestimmt bei Funden aus beiden Gruppen der Fund am Inhalt den Code:
  Ein Mensch behebt ihn an der Datei, bevor er den Verlauf anfasst, und schreibt den Verlauf für Identität und Trailer dann nur
  einmal um.
  Zweitens behalten die Stufen 11 bis 17 ihre Nummern und Codes; nur „sonst“ rückt von 18 auf 19. Drittens ändert die Stufe mit der
  Vorgabe aus (beide Listen leer) kein Ergebnis, das ein Admin heute sieht. In der Stufe steht `et.identitaet` vor `et.trailer`:
  Die Identität gilt für den ganzen Commit, der Trailer nur für seine Nachricht.
- Stufe 18 gilt nur im Push; ein Export hat keine Commits. `et.projekt_unbekannt` steht in Stufe 4, weil es die Eingabe betrifft und
  vor jeder Stufe liegen muss, die das Projekt liest (Stufen 6 und 7).

## 9. Die Prüfungen im Einzelnen (V)

### 9.1 Gesperrte Zweige und Freigabe (A160)

- `@hauptzweig` steht für `ziel.hauptzweig`. Ein Zweig ist gesperrt, wenn er nach NFC und voller Unicode-Faltung gleich einem
  ebenso umgeformten Eintrag ist (Z4 und D4, Entscheide des Vertragsinhabers, 08.12.2026; Fall `a160-zweig-gross`). Volle Faltung
  heißt: die Kleinschreibung der Großschreibung, auch über mehrere Zeichen (`ß` wird `ss`, `ſ` wird `s`, das Kelvin-Zeichen wird
  `k`); `İ` und `ı` bleiben wie in der Faltung der Sperrliste. Grund: Auf einem Server, dessen Dateisystem Groß- und Kleinschreibung
  nach Unicode nicht trennt (NTFS, APFS), schreiben `MAIN` und `maſter` die Dateien von `main` und `master`. Zeichen ohne Faltung
  bleiben verschieden (`ＭＡＩＮ` in voller Breite ist nicht `main`). alt: ohne ASCII-Groß- und Kleinschreibung (Z4); davor
  byte-genau gleich.
- **Jeder Ref (Z1, Entscheid des Vertragsinhabers, 08.12.2026).** Ein Ref ohne Zweig (`ziel.zweig` mit `refs/` am Anfang oder
  `null`) ist gesperrt, sobald `gesperrte_zweige` nicht leer ist; er braucht also eine Freigabe, deren `zweig` der volle Ref-Name ist
  (Fall `a160-jeder-ref`). Grund: `refs/for/main` schreibt bei Gerrit auf `main`, und ein Vergleich der Namen erkennt nicht, welchen
  Zweig ein solcher Ref schreibt (fail closed). Mit der Vorgabe `["@hauptzweig"]` braucht so jeder Tag eine Freigabe; ein Ref ohne
  Namen bekommt nie eine. alt: Ein Tag hatte keinen Zweig, und für ihn galt keine Sperre.
- Eine Freigabe `{"kennung": "fg-…", "hash": …, "ziel": "<host>/<pfad>", "zweig": …}` passt, wenn `hash` gleich dem Kopf des Pushs ist,
  `ziel` gleich der Normalform des Remotes (Vergleich wie Abschnitt 7) und `zweig` gleich dem Zweig. Bei einem nicht abbildbaren
  Remote passt keine Freigabe.
- Eine Kennung in `verbraucht` ergibt `et.freigabe_verbraucht`. Die Freigabe erteilt ein Mensch über die Freigabe-Funktion der Stelle
  (Vertrag `stelle`, Abschnitt 6); ein Agent erteilt sie nie (Annahme S1).

### 9.2 Branchmodell und Ticket-Schlüssel (A152)

Ein Muster `<präfix>/*` trifft jeden Zweig, der mit `<präfix>/` beginnt und danach mindestens ein Zeichen hat. Jedes andere Muster
trifft nur sich selbst. Ein Muster darf mit `refs/` beginnen, aber nie mit `refs/heads/`; so nennt ein Admin Refs außerhalb der
Zweige (`refs/tags/*`). Ein Ref ohne Zweig passt nur zu einem solchen Muster; ohne Namen passt er zu keinem (Z1). Das Ticket-Muster
gilt für jeden Ref. Das Ticket-Muster muss bei Byte 0 jeder Nachricht aus `commits` treffen. Der Schutz der Basis-Zweige am
Git-Host gehört nicht zum Produkt (A152).

### 9.3 Agenten-Dateien (A80)

Namen und Ordner werden ohne ASCII-Groß- und Kleinschreibung verglichen. Die erste zutreffende Zeile bestimmt `art`:

| art | Regel |
|---|---|
| `rollen` | Ordner `roles` oder `rollen` direkt unter `.claude`, `.agents` oder `.werkbank` |
| `skills` | Dateiname `SKILL.md`, oder Ordner `skills` direkt unter `.claude`, `.agents` oder `.werkbank` |
| `ergebnisse` | Ordner `ergebnisse` oder `results` direkt unter `.werkbank` |
| `sitzungen` | Ordner `sitzungen` oder `sessions` direkt unter `.werkbank`; Dateiname `SESSION-STATE.md` |
| `agents` | Dateiname `AGENTS.md`, `AGENT.md`, `GEMINI.md`, `.cursorrules`, `.windsurfrules`, `.clinerules` oder ein Name, der mit `.aider` beginnt; `.github/copilot-instructions.md`, `.github/instructions/*.instructions.md`, `.github/prompts/*.prompt.md`; ein Ordner `.pi`, `.opencode`, `.codex`, `.gemini`, `.cursor`, `.windsurf`, `.clinerules`, `.pi-workers`, `.agent-instructions` oder einer, dessen Name mit `.aider` beginnt (A2) |
| `claude` | Dateiname `CLAUDE.md` oder `CLAUDE.local.md`; ein Ordner `.claude` |

Vor dem Vergleich verliert jedes Segment des Pfads die Zeichen ohne Breite (jedes Zeichen der Kategorie Cf; S3, D2), den Leerraum an
beiden Enden und Punkte am Ende; ein Dateisystem kann beides fallen lassen (`AGENTS.md `, `AGENTS​.md`, `CLAUDE.md.`; Fall
`a80-weitere-harnesses`). Ähnliche Namen (`AGENTS.md.txt`, `src/skills.rs`, `roles/` ohne einen der drei Oberordner) sind keine
Agenten-Dateien. Die Liste ist fest; Ergänzungen kommen mit einer neuen Fassung (OPEN 10). alt: nur `AGENTS.md`, die Anweisungen von
Copilot und die Ordner `.pi` und `.opencode`.

### 9.4 Sperrliste (A81)

Ein Eintrag trifft, wenn sein Wert in der Vergleichsform im ebenso umgeformten Text steht und das Zeichen davor und danach kein
Buchstabe, keine Ziffer und kein `_` ist. **Vergleichsform (S1, Entscheid des Vertragsinhabers, 08.12.2026):** je Zeile erst NFC,
dann die einfache Unicode-Faltung (CaseFolding, Status C und S); Zeichen ohne Breite fallen weg: jedes Zeichen der Kategorie Cf
(Format), darunter U+00AD, U+200B bis U+200F, U+202A bis U+202E, U+2060 bis U+2069 und U+FEFF (D2, Fall `a81-folgezeile`, Schritte
`format-…`; alt: nur U+00AD, U+200B bis U+200D, U+2060, U+FEFF); jede Folge von Leerraum (auch NBSP und Tab) mit höchstens einem Zeilenumbruch (LF oder CRLF) zählt als ein Leerzeichen,
eine Folge mit zwei oder mehr Zeilenumbrüchen trennt (Fall `a81-normalisierung`). Leerraum am Anfang und am Ende des Werts zählt
nicht. Ein Treffer über einen Zeilenumbruch nennt die Zeile, in der er beginnt. Grund: In Markdown bricht Fließtext ohne Absicht
zwischen Vor- und Nachname um. Homoglyphen (etwa ein kyrillisches `е`) und Escapes (`&nbsp;`, `%20`) gleicht die Form nicht an
(OPEN 27). alt: einfache Faltung je Zeile ohne NFC und ohne Leerraumregel.

**Folgezeilen (S3, Entscheid des Vertragsinhabers, 08.12.2026).** Am Anfang jeder Zeile außer der ersten zählen die Kommentarzeichen
aus Regel 2 von 9.6 (`//`, `#`, `--`, `;`, `*`, `/*`, `<!--`), die Doc-Kommentare `///`, `//!`, `/**` und `/*!` (D1, Fall
`a81-folgezeile`, Schritte `doc-…`) und das Zitatzeichen `>` wie Leerraum, in jeder Zahl und Folge (` * ` in einem Blockkommentar,
`> >` in einem Zitat). Vorher fallen die Zeichen der Kategorie Cf weg, damit keines ein Kommentarzeichen verdeckt. Eine Zeile, die nur aus solchen Zeichen besteht, ist leer und trennt wie eine
Leerzeile. Das weiche Trennzeichen U+00AD zählt zu den Zeichen ohne Breite (Fall `a81-folgezeile`). Grund: Ein Name bricht in einem
Kommentar oder Zitat ebenso um wie in Fließtext. Mitten in einer Zeile sind die Zeichen keine Leerraum. alt: Nur Leerraum verband
zwei Zeilen; U+00AD trennte.

**Skelettform (N1, Entscheid des Vertragsinhabers, 08.12.2026).** Zusätzlich vergleicht die Sperrliste Wert und Text in einer
Skelettform: wie die Vergleichsform, aber je Zeile NFD statt NFC, und vor der Faltung fällt jedes kombinierende Zeichen der
Kategorie Mn weg. Ein Treffer in einer der beiden Formen zählt; ein Fund nennt die Zeile wie oben, und dasselbe Paar aus Zeile und
Eintrag steht einmal. So trifft `Jürgen` auch `Jürgen`, `Jurgen` und einen Akzent am Wortende (`Beispiel` mit U+0301 nach dem
`l`, Fall `a81-skelettform`). Mehr falsche Treffer (`Jurgen` für den Wert `Jürgen` und umgekehrt) sind gewollt (fail closed).
Buchstaben ohne Zerlegung (`ø`, `ß`, `ł`) bleiben, wie sie sind. alt: nur die Vergleichsform.

Geprüft werden Pfad, Inhalt, Commit-Nachrichten, Name und Anschrift von Autor und Committer jedes Commits sowie der Zweig- oder
Ref-Name des Ziels, auch ein Tagname (S2, Fall `a81-autor-und-zweig`). Grund: Alle diese Angaben erscheinen im Zielrepo so
sichtbar wie eine Nachricht. alt: Pfad, Inhalt und Commit-Nachrichten. Eine Datei in UTF-16 mit BOM (`FF FE` oder `FE FF`) wird
dekodiert und wie Text geprüft (G2, Fall `a82-utf16`); ein Zeichen, das sich nicht dekodieren lässt, wird U+FFFD. In jeder anderen
Datei, die kein UTF-8 ist, wird der Wert als Bytes ohne ASCII-Groß- und Kleinschreibung gesucht; die Zeile ist dann `null`.
Ein Host trifft auch als Teil eines längeren Hosts, wenn davor ein Punkt steht. Eine leere Liste trifft nie.
**Suche (L1, OPEN 30).** Je Form (Vergleichsform, Skelettform, Bytes in ASCII-Kleinschreibung) läuft ein Aho-Corasick-Automat über alle
Werte der Liste, die in dieser Form nicht leer sind; jeder Text wird je Form einmal gelesen. Die Suche meldet jedes Vorkommen, auch
überlappende und solche eines Werts, der Präfix oder Teil eines anderen ist; Wortgrenze, Zeile und Reihenfolge der Funde gelten wie
oben. Ein Wert, dessen Form leer ist, trifft in dieser Form nie. Die Suche wird je Entscheidung einmal gebaut. alt: je Eintrag und Form
ein eigener Durchlauf über den Text, O(Inhalt × Einträge × Wertlänge).

### 9.5 Geheimnisse und Schlüsselpfade (A82)

| Code | art | Regel |
|---|---|---|
| `et.geheimnis` | `pem-kopf` | Kopfzeile eines privaten Schlüssels: fünf Striche, `BEGIN`, Großbuchstaben und Leerzeichen, `PRIVATE KEY`, fünf Striche |
| `et.geheimnis` | `token-praefix` | ein bekanntes Präfix von Zugangstoken (die Präfixe der Token von GitHub, GitLab, Slack und Anthropic) mit mindestens 20 folgenden Zeichen aus `[A-Za-z0-9_-]`; oder eine Zugangskennung von AWS: `AKIA` oder `ASIA` und genau 16 Zeichen aus `[0-9A-Z]`, davor und danach eine Wortgrenze in ASCII (H1, Fall `a82-aws-kennung`). alt: `AKIA` und `ASIA` mit mindestens 20 folgenden Zeichen; eine echte Kennung traf nie. |
| `et.schluesselpfad` | `ssh-ordner` | ein Pfadsegment `.ssh`, gefolgt von `/` oder `\` und einem Namen, im Pfad der Änderung und im Inhalt (K1, Fall `a82-schluessel-im-pfad`). alt: nur im Inhalt. |
| `et.schluesselpfad` | `schluesseldatei` | ein Pfad oder Wort, das auf `.pem`, `.key`, `.p12`, `.pfx`, `.kdbx`, `.ppk`, `.jks` oder `.p8` endet, oder ein Dateiname `id_rsa`, `id_ecdsa`, `id_ed25519`, `id_dsa`, `id_ecdsa_sk`, `id_ed25519_sk`; im Pfad der Änderung und im Inhalt. `.pub` trifft nicht. Auch der Pfad ergibt höchstens einen Fund, `ssh-ordner` vor `schluesseldatei`. alt: ohne `.jks`, `.p8` und die Namen mit `_sk`. |

Eine Datei in UTF-16 mit BOM wird für beide Stufen dekodiert und je Zeile geprüft (G2); sonst gilt eine Datei, die kein UTF-8 ist,
als ein Stück ohne Zeile. Die genauen Präfixe und weitere Regeln aus dem bestehenden Geheimnisweg kommen mit OPEN 11. Eine Regel, die
einen Wert zum Erkennen braucht, gibt nie den Wert aus.

### 9.6 Fragen und Anmerkungen an Personen (A83)

Eine Zeile trifft, wenn eine dieser Regeln gilt (V):

1. `@` am Wortanfang, gefolgt von einem Namen `[a-z0-9][a-z0-9_-]*` (klein), einem Leerzeichen und einem weiteren Wort. Eine Mailadresse
   trifft nicht, weil vor ihrem `@` ein Buchstabe steht. Ausgenommen sind (Entscheid des Vertragsinhabers, 14.12.2026, OPEN 9):
   - **Die geschlossene Liste der Namen.** Jeder Eintrag steht einzeln hier, hinter keinem steht ein Muster. Doku-Marken (14): `param`,
     `return`, `returns`, `throws`, `throw`, `see`, `since`, `type`, `typedef`, `example`, `deprecated`, `link`, `inheritdoc`,
     `override`. At-Regeln von CSS (10): `import`, `keyframes`, `font-face`, `media`, `charset`, `namespace`, `supports`, `page`, `layer`,
     `property`. Doku-Marken von JavaScript (10): `class`, `requires`, `author`, `license`, `module`, `constructor`, `extends`,
     `private`, `public`, `static`. Häufige Dekoratoren aus einem Wort (6): `staticmethod`, `classmethod`, `wraps`, `task`, `display`,
     `setup`. Zusammen 40 Namen. Ein Name mit `_` steht nicht auf der Liste; `@max_muster` trifft weiter (andere Hosts als GitHub, etwa
     GitLab und Forgejo, erlauben `_` in Namen; Entscheid zu V1, nein).
   - **Ein Zitierschlüssel von Pandoc (V1', b).** Ein `@name`, vor dem unmittelbar `[` steht, oder vor dem `; ` steht, wenn davor eine
     eckige Klammer offen ist (mehr `[` als `]` bis dahin). Beispiel: `[@he_etal2020 p. 3]`, `[@a2020; @he_etal2020 p. 3]`.
   - **Die Dekoratorzeile derselben Datei (V1'').** Nur in Dateien, deren Name (ohne Groß- und Kleinschreibung) auf `.py`, `.java`, `.kt`,
     `.ts`, `.tsx`, `.js` oder `.jsx` endet, und nur für Dateien, nie für Commit-Nachrichten. Ein Name ist in einer solchen Datei frei,
     wenn die Datei eine Zeile hat, die nach Abzug von Leerzeichen und Tabs am Anfang und Leerzeichen, Tabs und CR am Ende nur aus
     `@name` oder `@name(…)` besteht (`@` am Anfang, Name wie oben, dann nichts oder eine Klammer bis zum Zeilenende). Grund: In diesen
     Sprachen ist `@name` in einer eigenen Zeile ein Dekorator oder eine Annotation; ein Kommentar oder Docstring, der denselben Namen
     im Fließtext nennt (`# @override_settings does not work here`), meint den Dekorator, keinen Kollegen. In `.md`, `.txt`, `.rst`
     und in Dateien ohne diese Endungen gibt es die Ausnahme nie, weil dort kein Dekorator steht, der den Namen erklärt. **Bekannte
     Grenze (hergeleitet, ohne Messung):** Wer `@name` allein in eine Zeile derselben Datei schreibt, schaltet Regel 1 für diesen
     Namen in der Datei ab. Die Zeile wird mit der Datei exportiert und steht im Diff.
2. Am Zeilenanfang, wahlweise nach Leerraum und einem Kommentarzeichen (`//`, `#`, `--`, `;`, `*`, `/*`, `<!--`), steht `FRAGE:`, `ANMERKUNG:`,
   `QUESTION:`, `NOTE TO ` (alle groß) oder `TODO(`, `FIXME(` mit einem nicht leeren Namen in der Klammer. **Ausnahme (V3, Entscheid
   14.12.2026):** Besteht das erste Wort in der Klammer (bis zum ersten Leerraum oder `)`) nur aus `A` bis `Z`, Ziffern und `_` und
   enthält es mindestens zwei Großbuchstaben (`TODO(MSRV 1.87)`, `FIXME(HACK)`), trifft die Zeile nicht. `TODO(max)` und `TODO(Max)`
   treffen weiter.
3. Die Zeile endet mit `?` und enthält als ganzes Wort (ohne Groß- und Kleinschreibung) `du`, `dich`, `dir`, `dein`, `deine`, `deinen`,
   `deinem`, `deiner`, `euch`, `euer`, `kannst`, `könntest`, `koenntest` oder die Wortfolgen `could you`, `can you`, `would you`, `will you`.
4. Die Zeile enthält ohne Groß- und Kleinschreibung `bitte prüfen`, `bitte pruefen`, `bitte klären`, `bitte klaeren`, `bitte bestätigen`,
   `please check`, `please confirm`, `please clarify`, `rückfrage` oder `klärungsfrage`.

**Gewollte Treffer (V4, Entscheid des Vertragsinhabers, 14.12.2026: nein).** Eine Erwähnung oder ein Dank an eine Person in einer
Commit-Nachricht (`Thanks to @name for review`, `reported by @name`) trifft nach Regel 1 und soll es: Die Nachricht wird mit exportiert
und gehört zu den Anmerkungen an Personen. Das sind in der Messung vom 14.12.2026 alle 13 Grenzfälle (Fall `a83-erwaehnung-commit`).
Geprüft werden Inhalte in UTF-8 oder in UTF-16 mit BOM (G2) und Commit-Nachrichten. **Abnahme (A83):** Der beschriftete Testsatz `a83-testsatz` hat 10 Texte je
Gruppe; erwartet sind 10 von 10 Treffern in der Gruppe „frage“ und höchstens 1 in der Gruppe „normal“. Die Zahlen 10, 10 und 1 sind
Abnahmewerte und im Fall einstellbar (`zaehlung`).

### 9.7 Identität und Trailer (Stufe 18; E8)

Beide Prüfungen gelten für jeden Commit in `commits` (die Menge legt Abschnitt 13.3 fest) und nur im Push für eingetragene oder nicht
abbildbare Zielrepos. **Ein Merge-Commit ist ein Commit wie jeder andere** (V): Er trägt Autor, Committer und eine Nachricht, und
ein Agent, der selbst mergt, brächte seine Identität sonst am Tor vorbei. Es gibt keine Ausnahme für Commits mit mehr als einem
Elternteil. Die Eingabe trägt dafür kein Feld (Fälle `i-merge-commit`, `i-hook`).

**Identität (`et.identitaet`).** Nur mit nicht leerer Liste `identitaeten`.

- Ein Muster ist ein Text, in dem `*` für beliebig viele Zeichen (auch keins) steht und jedes andere Zeichen für sich. Das Muster gilt
  für den ganzen Text, nicht für einen Teil. Es gibt keine regulären Ausdrücke. Grund: Ein Admin liest und prüft ein Muster ohne
  Sonderzeichen sicher, und die Laufzeit ist linear.
- Eine Identität (Name und Anschrift) ist erlaubt, wenn es einen Eintrag gibt, dessen `name` den Namen und dessen `mail` die Anschrift
  trifft. Name und Anschrift müssen zum selben Eintrag gehören (Fall `i-identitaet`, Schritt `paar-gemischt`).
- Der Name wird byte-genau verglichen. Grund: Namen enthalten Zeichen außerhalb von ASCII, und das Tor nimmt keine Normalisierung von
  Unicode an. Eine andere Schreibung ist eine fremde Identität (fail closed); der Admin trägt beide Schreibungen ein.
- Die Anschrift wird nach ASCII-Kleinschreibung beider Seiten verglichen (nur `A` bis `Z` fallen auf `a` bis `z`). Grund: Hosts und
  Postfächer behandeln die Schreibung gleich; ein Wechsel der Schreibung macht keine fremde Identität.
- Autor und Committer werden je für sich geprüft und dürfen zu verschiedenen Einträgen gehören. Je abgelehntem Feld gibt es einen Fund
  (`art` `autor` oder `committer`), `autor` zuerst.
- Die Prüfung belegt nicht, wer den Commit geschrieben hat, sondern was im Commit steht (OPEN 20).

**Trailer (`et.trailer`).** Nur mit nicht leerer Liste `trailer_verboten`.

- **Trailer-Block (V).** Die Nachricht wird an LF in Zeilen geteilt; ein CR am Zeilenende fällt weg. Eine Leerzeile ist eine Zeile aus
  Leerzeichen und Tabs oder eine leere Zeile. Absätze trennen eine oder mehr Leerzeilen; Leerzeilen am Ende zählen nicht. Der
  Trailer-Block ist der letzte Absatz. Hat die Nachricht nur einen Absatz, ist dieser der Block.
- Eine Zeile des Blocks ist ein verbotener Trailer, wenn sie (nach Leerzeichen und Tabs am Anfang) mit einem Namen aus Buchstaben,
  Ziffern und Bindestrichen beginnt, danach Leerzeichen und Tabs und einen Doppelpunkt hat und der Name nach ASCII-Kleinschreibung
  gleich einem Eintrag von `trailer_verboten` ist. Der Name muss ganz gleich sein: `Co-authored-bys` und `Co-authored-by-x` treffen
  `Co-authored-by` nicht.
- Dieselbe Zeile in einem Absatz davor trifft nie (Fall `i-trailer`, Schritte `im-text` und `absatz-davor`). Eine Zeile ohne
  Doppelpunkt ist kein Trailer; freie Zeilen („Generated with …“) trifft die Sperrliste mit einem Eintrag der Art `name`, weil sie auch
  Commit-Nachrichten prüft (Abschnitt 9.4).
- Je treffender Zeile gibt es einen Fund mit `zeile` und `eintrag` (Index in der sortierten Liste `trailer_verboten`, Abschnitt 6.3).
  alt: Index in der Reihenfolge der Datei.
- **Warum der Block weit gefasst ist (V, hergeleitet).** Die Zeile darf eingerückt sein, und ein Absatz allein zählt als Block. git
  liest Trailer ab Spalte 0 in einem Block nach einer Leerzeile; was GitHub, GitLab und andere Hosts lesen, ist nicht gemessen. Das
  Tor soll im Zweifel ablehnen. Die Kosten sind klein: Es trifft nur eine Zeile mit dem verbotenen Namen im letzten Absatz.

## 10. Prüfungen hinter A77 und A78

### 10.1 Pflichtendatei (Annahme an den Katalog)

Export-Tor und Hook lesen die Pflichtendatei nur, wenn das Tor für das Zielrepo an ist (Stufe 8). Fehlt sie dann, ist sie nicht lesbar,
nicht RFC 8785 oder nicht im Schema `pflichten`, gilt `et.pflichten_ungueltig` (fail closed, Fall `p-fail-closed`). Ist das Tor aus,
liest das Programm sie nicht. Die Form prüfen die Fälle `p-…`. Die Datei hat vier Pflichtfelder (Abschnitt 5). Eine Datei ohne
`entwurf_sperrt`, etwa eine mit den früheren drei Feldern, ist bei eingeschaltetem Tor ungültig und ergibt `et.pflichten_ungueltig`
(Fälle `p-fail-closed`, Schritt `ohne-sperrfeld`, und `p-entwurf-sperrt-fehlt`). Grund: Ein fehlendes Feld darf nie als „Sperre aus“
gelten; sonst gelänge ein Entwurf durch eine alte oder beschädigte Datei in ein Zielrepo (fail closed). alt: drei Felder.

### 10.2 Kennzeichnung je Kunde (A77)

`kennzeichnung(regel, dateien)` prüft jede neue oder geänderte Datei der Orte der Regel: Der Text `text` muss byte-genau in ihrem Inhalt
stehen. Sonst ist das ein Fund mit `art` `doku` oder `quelltext` und ohne Zeile. Regel `null` oder `an` false: kein Fund.

**Welche Dateien doku und quelltext sind (V, Vorschlag mit Grund).** Entschieden wird an der Endung des Dateinamens, ohne Groß- und
Kleinschreibung:

- `doku`: `.md`, `.markdown`, `.rst`, `.adoc`, `.asciidoc`, `.txt`.
- `quelltext`: `.rs`, `.c`, `.h`, `.cc`, `.cpp`, `.hpp`, `.cs`, `.java`, `.kt`, `.go`, `.py`, `.js`, `.mjs`, `.cjs`, `.ts`, `.tsx`,
  `.jsx`, `.swift`, `.m`, `.rb`, `.php`, `.sh`, `.ps1`, `.sql`, `.scala`.
- Alles andere (JSON, YAML, Bilder, Dateien ohne Endung) prüft das Tor nicht.

Grund: Die Endung ist ohne Lesen des Inhalts eindeutig, und in diesen Formaten lässt sich ein Satz als Text oder Kommentar einfügen.
In JSON gibt es keinen Kommentar; dort wäre die Pflicht nicht erfüllbar. Ein Ordner wie `docs/` entscheidet nicht, weil Quelltext auch
dort liegt. Dieselbe Funktion nutzt der Hook `pre-commit` vor dem Commit (Abschnitt 13.3, Absatz „Hook `pre-commit`“; Annahme G6).
alt: „Dieselbe Funktion nutzt das Gate vor dem Commit (Annahme G6).“

### 10.3 Entwurfsmarkierung (A78)

- `markiere(an, abgenommen, text)`: Bei `an` false bleibt der Text gleich. Bei `an` true und nicht abgenommen beginnt der Text mit der
  Zeile `Entwurf, KI-unterstützt` (einmal, auch bei wiederholtem Aufruf). Nach der Abnahme fehlt diese Zeile.
- `abnehmen(aufrufer, handelnd, inhalt)`: Nur der Aufrufer `mensch` nimmt ab. `agent` und jeder nicht gemessene Aufrufer ergeben
  `et.abnahme_agent`. Den Aufrufer misst die Stelle (Vertrag `stelle`, Abschnitt 3), nie das Ergebnis selbst (Annahme S2). Eine
  Abnahme schreibt die Zeile `entwurf.abgenommen` (Abschnitt 11).
- **Stufe 17 (E7; alt: V, OPEN 8; Entscheid des Vertragsinhabers, 14.12.2026, OPEN 28).** Mit `entwurfsmarkierung` true und
  `entwurf_sperrt` true lehnt das Tor eine Datei ab, die in einer ihrer ersten fünf Zeilen die Marke `Entwurf, KI-unterstützt` trägt
  (Fall `a78-marke-zeilen`). Vor dem Vergleich fällt ein BOM am Anfang der Datei weg, der Text wird nach NFC angeglichen, und CRLF
  zählt wie LF. Eine Zeile trägt die Marke, wenn sie nach einem Vorspann nur aus Leerraum und Kommentar- oder Auszeichnungszeichen
  genau die Marke enthält und danach nur Leerraum oder ein schließendes Kommentarzeichen (`-->`, `*/`) steht. Zum Vorspann zählen
  die Zeichen aus Regel 2 von Abschnitt 9.6 (`//`, `#`, `--`, `;`, `*`, `/*`, `<!--`) sowie `#` in jeder Anzahl, `///`, `//!`, `/*!`,
  `%`, `>` und `'`, in jeder Folge und Zahl. Damit gelten eine Shebang-Zeile und YAML-Front-Matter vor der Marke, solange die Marke
  in den ersten fünf Zeilen steht. Der Fund nennt die Zeile der Marke (1 bis 5). Was Stufe 17 bisher erkannte, erkennt sie weiter;
  `markiere` und `abnehmen` bleiben gleich. Eine Datei, die kein UTF-8 ist, liest Stufe 17 wie bisher nicht und meldet dort keinen
  Fund; solche Dateien deckt der Zustand `offen` ab (siehe unten). Dieselbe Erkennung (`erste_zeile_ist_marke`) nutzt der Dienst
  nach der Abnahme (`marke_bleibt`). Grenze (hergeleitet, ohne Messung): Ein Zeichen ohne Breite oder ein anderes Zeichen vor
  der Marke, das weder Leerraum noch ein Zeichen des Vorspanns ist, verhindert die Erkennung. alt: die erste Zeile, auch nach einem
  Kommentarzeichen aus Regel 2 von Abschnitt 9.6. alt: Im Fall `a78-push` war der Schritt `nicht-erste-zeile` (Marke in
  Zeile 2) erlaubt; er ist jetzt eine Ablehnung mit Fund in Zeile 2, und der Schritt `sechste-zeile` hält die Grenze (Marke in
  Zeile 6, erlaubt). Grund: Ein nicht abgenommener Entwurf soll
  nicht in ein Firmen- oder Kundenrepo gelangen. `entwurf_sperrt` hat die Vorgabe true: Ein Admin, der A78 einschaltet, bekommt die
  Sperre ohne weiteren Schritt. Mit `entwurf_sperrt` false bleibt die Markierung in der Datei, aber das Tor lehnt sie nicht ab; mit
  `entwurfsmarkierung` false gibt es keine Markierung und damit nichts zu sperren (Fall `a78-sperre`, vier Schritte). Nur ein Admin
  auf der Ebene `firma` stellt `entwurf_sperrt` um (Abschnitt 5). alt: Die Stufe galt nur mit `entwurfsmarkierung` true.
- **Bau (08.12.2026).** Im Betrieb nimmt die Stelle ab (Vorgang entwurf.abnehmen); abnehmen bleibt die Referenz fuer Faelle und Tor.
  - Die Stelle prüft den Aufrufer in Stufe 2: nur `mensch`, `agent` und `unbekannt` ergeben `stelle.aufrufer_nicht_erlaubt`. Dazu
    verlangt sie einen Nachweis `h1` wie bei `mcp.entscheiden` und schreibt die Zeile `entwurf.abgenommen` vor der Antwort (Vertrag
    `stelle`, Abschnitt 17). Die Stelle hängt nicht vom Crate `exporttor` ab; der gemeinsame Fall `a78-abnahme` bindet beide.
  - Der Dienst markiert im Betrieb: Mit `lauf.pflichten` und `entwurfsmarkierung` true trägt jede neue oder geänderte Datei von doku
    oder quelltext im Arbeitsordner nach dem Ende des Kindes die Marke (`markiere`, `ort_von`). Die Ansicht nimmt mit dem Ereignis
    `Abnahme` auf dem lokalen Weg ab; der Dienst fragt die Stelle und nimmt die Marke erst nach `abgenommen` heraus (Vertrag `dienst`,
    „Nachtrag 08.12.2026: Entwurfsmarkierung (A78)“).
- **Zustand `offen` (10.12.2026, Entscheid des Vertragsinhabers nach dem Sicherheitsreview, Befund H1).** Die Marke allein schließt
  nicht sicher: Eine Datei, die der Dienst am Ende nicht markieren kann (zweiter Link, Modus 000, kein UTF-8, über einer Grenze),
  trüge keine Marke, und Stufe 17 ließe sie durch. Darum hält der Dienst je Sitzung eine Zustandsdatei außerhalb des Arbeitsordners
  (Vertrag `dienst`, Nachtrag 08.12.2026, Punkt 1a): `{"fassung": 1, "sitzung": <kennung>, "zustand": "laeuft" | "offen",
  "gruende": [...]}`. Sie fehlt, wenn jede neue oder geänderte Datei die Marke trägt.
  - Der Hook nimmt den Pfad nur aus dem optionalen Schlüssel `entwurf` in `hook.json` (Abschnitt 13.3), nie aus der Umgebung, mit
    denselben Regeln wie die anderen Pfade dort (absolut, nicht unter dem Arbeitsbaum). Er liest die Datei nie; er prüft nur ihr
    Vorhandensein (Entscheid des Vertragsinhabers, 10.12.2026):
    1. Den Ordner der Datei per `lstat`: ein Ordner (kein Verweis), Modus genau 0711, Besitzer kein eigenes Konto (Abschnitt 13.4,
       „Eigenes Konto“: das Konto aus `hook.json`, dazu uid 0, wenn der Hook als uid 0 läuft). Kein Ordner darüber ist für ein
       eigenes Konto schreibbar, nach der Regel für Ordner über dem Hookordner (Sticky-Bit, Ausnahme für `/`, jeder Ordner mit einem
       Glied der Linkkette). Das Konto des Dienstes kennt der Hook nicht; darum gilt der Besitzer als richtig, wenn er kein eigenes
       Konto ist. Sonst gilt der Zustand als offen (Entscheid des Vertragsinhabers, 15.12.2026; Zusage Z74, Mutant M124). Grund: Im
       Einschluss mit `--uid 0` gehört dem Agenten uid 0; ein leerer Ordner des Agenten mit 0711 hieß dort „kein offener Entwurf“
       (hergeleitet). alt: „Besitzer nicht das Konto aus `hook.json` (root ist immer erlaubt)“, ohne die Ordner darüber.
    2. Die Datei per `lstat` (`AT_SYMLINK_NOFOLLOW`): Nur `ENOENT` heißt kein Zustand. Jede andere Antwort, jede vorhandene Datei
       und jede andere Art (auch ein Verweis, der ins Leere zeigt) heißt offen.
    Mit `entwurfsmarkierung` true und `entwurf_sperrt` true lehnt Stufe 17 den ganzen Push dann mit `et.entwurf_offen` ab (fail
    closed); eine Pflichtendatei, die sich nicht lesen lässt, gilt dafür als an (der Kern lehnt sie auf seiner Stufe vorher ab). Eine
    frühere Stufe behält ihre Ablehnung; `et.entwurf` je Datei und Stufe 18 treten dahinter zurück. Ohne offenen Zustand prüft
    Stufe 17 wie bisher die Marke je Datei. Unter anderen Systemen als Unix gilt der Zustand immer als offen.
  - Bewusste Grenze: Ein fremdes Konto kann für eine bekannte oder geratene Kennung erfahren, ob der Arbeitsordner offen ist; den
    Inhalt der Datei und die Liste des Ordners sieht es nicht.
  - **Ort des Ordners (Entscheid des Vertragsinhabers, 15.12.2026).** Der Ordner liegt außerhalb jedes Ordners, den der Agent
    schreiben kann (Heim, `/tmp`, Arbeitsordner, Zustandsordner, Gesprächsort); sonst ist der Schlüssel `entwurf` ungültig. Das Tor
    prüft das nur über die Rechte (Punkt 1). Den Ort legt der Vertrag des Pakets fest (OPEN 35).
  - Bau: `nachstufe_17`, `entwurf_offen` und `entwurf_sperrt` in `rust/crates/exporttor/src/hook.rs`, mit den Tests
    `nachstufe_17_vor_der_marke_und_stufe_18`, `entwurf_sperrt_nur_mit_markierung_und_sperre` und
    `entwurf_offen_nur_ohne_datei_im_richtigen_ordner` (auch der Ordner mit falschem Modus oder Besitzer) und
    `entwurf_offen_eigene_konten_und_ordner_darueber`.
  - `laeuft` sperrt ebenfalls: Solange das Kind läuft, ist nichts markiert. Grund: Ein Push vor dem Ende der Sitzung war bisher eine
    benannte Lücke (Vertrag `dienst`, OPEN 5 des Nachtrags).
  - Fehlt der Schlüssel `entwurf` in `hook.json`, prüft Stufe 17 nur die Marke je Datei. Das ist eine Lücke, bis der Vertrag des Pakets
    `hook.json` festlegt (OPEN 23, OPEN 35).
  - Aufheben kann nur ein Mensch mit der Abnahme des ganzen Ordners (Vertrag `dienst`, Punkt 4, `pfad` `"."`); die Stelle schreibt
    dafür `entwurf.abgenommen` über den sha256 der Zustandsdatei.

## 11. Protokollzeilen (Vorschlag für den Vertrag protokollzeile)

```
{"aktionsname":"pushtor.entschieden","anzahl":1,"code":"et.sperrliste","ergebnis":"abgelehnt","fassung":2,"kopf":"<40 oder 64 hex>","kunde":null,"projekt":"p-beispiel","seite":"push","vorher":"<64 hex>","zeit":"2026-12-04T10:00:00.000Z","ziel":"<64 hex>"}
{"aktionsname":"entwurf.abgenommen","ergebnis":"abgenommen","fassung":2,"handelnd":"ps_<32 hex>","inhalt":"<64 hex>","vorher":"<64 hex>","zeit":"2026-12-04T10:00:00.000Z"}
```

- `pushtor.entschieden`: genau zwölf Felder. `anzahl` zählt alle Funde. `ergebnis` ist `erlaubt`, `nicht_eingetragen` oder
  `abgelehnt`. `kopf` ist der Kopf des Pushs, im Export `null`. `ziel` ist sha256 hex klein über die Normalform, `null` bei einem
  nicht abbildbaren Remote. `projekt` ist `null`, wenn das Projekt unbekannt ist (`et.projekt_unbekannt`). Die Zeile nennt keinen
  Pfad, keinen Zweig, keine Commit-Nachricht, keinen Namen, keine Anschrift und keinen Wert (A12, A104). alt: ohne Namen und Anschrift.
- `entwurf.abgenommen`: `handelnd` ist das Pseudonym des Menschen (Vertrag `personenbezug`), `inhalt` sha256 über das Ergebnis.
- Die Zeile `entwurf.abgenommen` steht im Register (Vertrag `protokollzeile`, Abschnitt 6.12); die Stelle schreibt sie (Abschnitt
  10.3, Bau). `pushtor.entschieden` kommt erst mit dem Register (Annahme P1); bis dahin schreibt das Programm diese Zeile nicht.
  alt: „Die Zeilen kommen erst mit dem Register in Vertrag `protokollzeile` (Annahme P1). Bis dahin schreibt das Programm keine Zeile.“

## 12. Optionen im Fall

Ein Fall trägt `optionen` (die wirksamen Werte der Schlüssel aus Abschnitt 5) und `pflichten` (die Pflichtendatei als Objekt,
`{"art": "fehlt"}` oder `{"text": …}` roh). Ein Schritt darf beide überschreiben. Der Läufer schreibt sie als Dateien und ruft das
Programm mit `--optionen` und `--pflichten` auf.

## 13. Anschluss an das Gate

### 13.1 Wer ruft wen

| Weg | Wer ruft | Wer entscheidet | Daten | Codes |
|---|---|---|---|---|
| Shell-Aufruf des Agenten | der Harness ruft `wb-gate` (Vertrag `gate`, Abschnitt 2) | Modul `push` im Crate `gate` | Befehlstext des Werkzeugs der Klasse `shell` | `gate.push_git_config_env`, `gate.push_hookpfad`, `gate.push_no_verify`, `gate.push_unklar`, `gate.commit_no_verify` |
| `git push` (Agent oder Mensch) | git ruft `pre-push` aus dem Hookordner | `wb-export-tor hook pre-push` mit `exporttor::entscheide` | Remote-Name, URL, Zeilen der Refs auf stdin, Objekte des Repos | `et.…` (Abschnitt 6.4) |
| `git commit` (Agent oder Mensch) | git ruft `pre-commit` aus dem Hookordner | `wb-export-tor hook pre-commit` mit `exporttor::kennzeichnung` (nur A77) | Index des Commits, Objekte des Repos, `hook.json` | `et.kennzeichnung_fehlt` und die Codes von `hook.json` (Abschnitt 13.3, Absatz „Hook `pre-commit`“) |
| Push eines Menschen aus dem Worktree eines Agenten | der Mensch ruft `wb-export-tor push` (Abschnitt 13.6) | der Hook im Wegwerf-Repo des Befehls | Repo, Hookordner, URL, Quelle und Ziel aus dem Aufruf | `et.mensch_fehlt`, `et.push_gescheitert` und die Codes des Hooks |
| Start einer Sitzung | der Starter (Vertrag `start`) | `wb-export-tor einrichtung-pruefen` | Hookordner, Repo, Konto des Agenten; unter Windows die AppContainer-SID des Projekts | `et.hook_fehlt`, `et.hookordner_schreibbar`, `et.hook_ohne_endung`, `et.hookleer` (nur Windows; alt: ohne), `et.git_fassung`, `et.git_fassung_hooks` (beide alt: ohne), `et.git_konfig` (nur Windows; alt: ohne), `et.hookpfad_falsch` |
| Server im Endprodukt (A160) | der Git-Server (`pre-receive`) | `exporttor::entscheide` | wie der Hook | `et.…` |

Das Gate ruft das Export-Tor nie auf und gibt nie einen Code `et.` aus; das Export-Tor gibt nie einen Code `gate.` aus.

### 13.2 Modul `push` im Crate `gate` (V)

```rust
pub fn pruefe_befehl(befehl: &str) -> Option<Code>;   // None: das Gate lässt den Aufruf weiter zu Stufe 10 des Gate
```

**Bau-Vermerk: Stufe 9a des Gate (Annahmen G1 bis G3).** Das Gate ruft die Funktion als Stufe 9a für jeden Aufruf der Klasse `shell`,
nach Stufe 9 und vor der Sperrliste in Stufe 10. Ein Treffer beendet die Prüfung mit dem Code. alt: Die Funktion war gebaut, aber
keine Stufe des Gate rief sie.

**Zerlegen.** Der Befehl wird wie von einer POSIX-Shell in Wörter zerlegt: Leerraum trennt; `'…'` und `"…"` gruppieren; `\`
schützt das nächste Zeichen; `;`, `&`, `|`, `(`, `)` und Zeilenende trennen Befehle. Ein Wort in Anführungszeichen wird erneut
zerlegt und geprüft, bis zur Tiefe 3. Ein git-Aufruf ist ein Wort, dessen letzter Pfadteil `git` oder `git.exe` ist
(ohne Groß- und Kleinschreibung). Ein letzter Pfadteil `git-<unterbefehl>` oder `git-<unterbefehl>.exe` (`git-` und `.exe` ohne
Groß- und Kleinschreibung) mit einem bekannten Unterbefehl ist ein git-Aufruf dieses Unterbefehls, die Wörter danach sind seine
Argumente; die Programme von `git --exec-path` sind Verweise auf git (gemessen: `$(git --exec-path)/git-commit -n` macht einen Commit
ohne Hook). Ein anderes Programm `git-<name>` ist kein git-Aufruf, damit ein Dateiname wie `git-hooks.md` kein Treffer ist (Entscheid
des Vertragsinhabers, 14.12.2026). alt: nur `git` und `git.exe`. Ein Wort merkt sich, ob darin ein Zeichen stand, das die Shell
auflöst: `$`, `` ` ``, `{`, `*`, `?` oder `[` außerhalb von Anführungszeichen und ohne `\` davor, oder `$` oder `` ` `` in `"…"`
ohne `\` davor. In `'…'` zählt keines.

| Rang | Code | Regel |
|---|---|---|
| 1 | `gate.push_git_config_env` | Der Text enthält `GIT_CONFIG` ohne Groß- und Kleinschreibung am Anfang eines Bezeichners, oder `GIT_DIR`, `GIT_COMMON_DIR`, `GIT_WORK_TREE` oder `GIT_EXEC_PATH` ohne Groß- und Kleinschreibung als ganzen Bezeichner mit `=` danach (Leerraum dazwischen zählt mit): eine Zuweisung vor git, nach `export` oder `env` oder als `$env:` von PowerShell; ebenso ein git-Aufruf mit der globalen Option `--git-dir` oder `--work-tree` (auch `--git-dir=…`, `--work-tree=…`), die genauso einen eigenen git-Ordner ohne Hook nennt (`-C <ordner>` bleibt erlaubt), und mit `--exec-path=<ordner>` (mit Wert; `--exec-path` allein gibt nur den Ordner aus und bleibt erlaubt). Grund für den Exec-Ordner: git stellt ihn vor einen Hook an den Anfang von `PATH`; ein eigener Ordner bestimmt, welches Programm der Hook als `git` startet (Abschnitt 13.3, „Welches git der Hook ruft“; Entscheid des Vertragsinhabers gate, 14.12.2026). Das gilt für jeden Befehl, nicht nur für Pushes, weil eine gesetzte Variable in der Shell des Harness für spätere Aufrufe bleibt. alt: nur `GIT_CONFIG`; bis 14.12.2026 ohne `GIT_EXEC_PATH` und `--exec-path=`. Seit dem 15.12.2026 (Entscheid des Vertragsinhabers, zweites Review, W3) zählt für `GIT_DIR`, `GIT_COMMON_DIR`, `GIT_WORK_TREE` und `GIT_EXEC_PATH` jede Form, die den Namen setzt: `=`, `+=`, `:=` oder `,` danach (Leerraum und Anführungszeichen dazwischen zählen mit: `env "GIT_DIR"=…`, `GIT_DIR'=…'`, `${GIT_DIR:=…}`, `[Environment]::SetEnvironmentVariable('GIT_DIR', …)`), `env:` ohne `$` davor (`Set-Item env:GIT_DIR …`) und ein Befehl, dessen erstes Wort `read`, `mapfile`, `readarray`, `declare`, `typeset`, `local`, `export`, `readonly`, `printf`, `getopts`, `setx`, `Set-Item`, `New-Item`, `Set-Variable`, `si` oder `ni` ist. Eine andere Nennung des Namens ergibt `gate.push_unklar` (Rang 4), außer sie liest ihn (`$`, `${`, `${#`, `${!`, `%`, `$env:` oder `${env:` davor) oder entfernt ihn (`unset`, `-u` davor, `--unset=`). alt: nur `=` danach. |
| 2 | `gate.push_hookpfad` | Ein git-Aufruf mit `-c <name>=…` oder `--config-env=<name>=…`, oder `git config` mit `<name>` als Argument, wobei `<name>` ohne Groß- und Kleinschreibung `core.hooksPath`, `include.path` oder `includeIf.<…>.path` ist. Das gilt für jeden Unterbefehl. Ebenso ein git-Aufruf mit einem Wort, das `extensions.worktreeConfig` ohne Groß- und Kleinschreibung enthält, und `git config` mit `--remove-section` oder `--rename-section` (auch `remove-section` und `rename-section` als erstes Wort) und einem Wort `core`, `include` oder `includeIf.<…>`, mit `--edit`, `-e` (auch im Bündel kurzer Optionen) oder `edit` als erstem Wort, oder mit `-f`, `--file` oder `--file=` auf eine Datei, deren letzter Pfadteil ohne Groß- und Kleinschreibung `config` oder `config.worktree` ist. alt: nur die drei Namen. Seit dem 15.12.2026 (Entscheide des Vertragsinhabers, zweites Review, K1, W1, W2): ein Wert von `-c`, `--config-env` oder `--config-env=` mit einem Wort der Shell (außerhalb von Anführungszeichen eines der Zeichen des Absatzes „Zerlegen“, oder `$` oder `` ` `` in `"…"`, auch `"$x"`) oder mit `$`, `` ` `` oder `%` bei jedem Unterbefehl (alt: Rang 4); ein Argument von `git config` mit einem Wort der Shell; jeder eindeutige Anfang von `--edit` (ab `--ed`), `--remove-section` (ab `--rem`), `--rename-section` (ab `--ren`) und `--file` (ab `--fil`, auch `--fil=…`). `^` von `cmd` entfernt die Stufe vor dem Lesen eines Namens von `-c` und eines Arguments von `git config` (`core.hooks^Path`). Eine Datei von `-f` zählt auch mit `::$DATA`, mit Punkten oder Leerzeichen am Ende und mit dem Kurznamen `config~<n>…` (k4). |
| 3 | `gate.push_no_verify` | Ein git-Aufruf mit Unterbefehl `push` und einem Argument, das ein Anfang von `--no-verify` mit mindestens 8 Zeichen ist (git nimmt eindeutige Abkürzungen an). Ein git-Aufruf mit Unterbefehl `send-pack`, mit jedem Argument: Er pusht ohne Hook `pre-push`. Ebenso `http-push` (Entscheid des Vertragsinhabers, 14.12.2026). alt: ohne `send-pack`; bis 14.12.2026 ohne `http-push`. Seit dem 15.12.2026 (W5, W6, k1) ebenso `remote-http`, `remote-https`, `remote-ftp` und `remote-ftps` (die Helfer von curl pushen mit `send-pack --stateless-rpc`, ohne `pre-push`), ein Programm `git-<unterbefehl>` mit `git-` in anderer Schreibweise als klein (etwa `Git-status`), das git wie `git` mit den folgenden Wörtern ausführt, und ein Argument von `push`, das nach Entfernen von `^` (wie `cmd`) ein Anfang von `--no-verify` ist. alt: `git-` in jeder Schreibweise als Unterbefehl. |
| 4 | `gate.push_unklar` | Ein git-Aufruf mit Unterbefehl `push` und einem Argument mit `$`, `` ` `` oder `%`, oder mit `{`, `*`, `?` oder `[` außerhalb von Anführungszeichen und ohne `\` davor (die Shell macht daraus andere Wörter, etwa `{--no-verify,main}`; alt: ohne diese vier Zeichen); ein git-Aufruf mit einer unbekannten globalen Option vor dem Unterbefehl, mit `$` im Unterbefehl oder mit einem unbekannten Unterbefehl (ein Alias könnte `push --no-verify` sein); ein Text, der sich nicht zerlegen lässt, und `push` enthält; ein git-Aufruf mit jedem Unterbefehl, bei dem ein Wert von `-c` oder `--config-env` `$`, `` ` `` oder `%` trägt oder ein Zeichen, das die Shell außerhalb von Anführungszeichen auflöst (`git -c "$(printf core.hooksPath)=/tmp/leer" commit`, `git -c {core.hooksPath=x,-c,a.b=c} commit`): Der Name ist erst nach der Shell bekannt (Entscheid des Vertragsinhabers, 14.12.2026). Ein Wert, der `core.hooksPath` schon nennt, bleibt Rang 2. alt: Ein solcher Wert zählte wie sein Text. Seit dem 15.12.2026: ein Argument von `push`, das mit `@` beginnt (ein Feld von PowerShell, k1), und eine Nennung eines Namens von Rang 1, die weder liest noch entfernt (W3). Der Wert von `-c` mit einem Wort der Shell ist seitdem Rang 2 (K1). |
| 5 | `gate.commit_no_verify` | Ein git-Aufruf mit Unterbefehl `commit` und einem Argument, das ein Anfang von `--no-verify` mit mindestens 8 Zeichen ist, oder mit `-n` allein oder in einem Bündel kurzer Optionen (`-an`, `-nm`). Der Wert einer Option ist kein Argument: Nach `-m`, `-F`, `-C`, `-c` und `-t` ist der Rest des Bündels oder, ohne Rest, das nächste Wort der Wert (`-m -n`, `-mn`); nach `-S` und `-u` ist es nur der Rest des Bündels. Die ausgeschriebenen langen Optionen mit Wert (`--author`, `--cleanup`, `--date`, `--file`, `--fixup`, `--message`, `--pathspec-from-file`, `--reedit-message`, `--reuse-message`, `--squash`, `--template`, `--trailer`) nehmen das nächste Wort; eine Abkürzung davon nicht (fail closed). Nach `--` ist jedes Wort ein Pfad. Ein Wort, das die Shell auflöst, zählt als `-n` (fail closed): an der Stelle einer Option jedes der Zeichen des Absatzes „Zerlegen“; als Wert einer Option nur eines außerhalb von Anführungszeichen, weil ein Wert in `"…"` ein Wort bleibt (`git commit -m "$(cat datei)"` und `git commit -m "Text mit [x]"` laufen weiter, `git commit -m $x` und `git commit {-n,-m} x` nicht). Ein git-Aufruf mit Unterbefehl `commit-tree` mit jedem Argument: Er macht einen Commit ohne Hook `pre-commit`; `git update-ref` bleibt erlaubt, der Weg `commit-tree` und `update-ref` ist damit am ersten Schritt zu. alt: Ein Wort der Shell zählte wie sein Text, `commit-tree` war erlaubt. Seit dem 15.12.2026 (k1) zählt an der Stelle einer Option auch ein Wort mit `%` oder mit `@` am Anfang als `-n` (`%X%` von `cmd`, `@a` von PowerShell), und `^` wird vor dem Lesen entfernt (`--no-ver^ify`, `-^n`). |

Die bekannten globalen Optionen sind `-C`, `-c`, `-p`, `-P`, `--git-dir`, `--work-tree`, `--namespace`, `--exec-path`, `--no-pager`,
`--paginate`, `--bare`, `--no-replace-objects`, `--literal-pathspecs`, `--glob-pathspecs`, `--noglob-pathspecs`, `--icase-pathspecs`,
`--no-optional-locks` und `--config-env`; `--git-dir` und `--work-tree` ergeben seit dem 14.12.2026 Rang 1, ebenso `--exec-path=<ordner>` mit Wert. Die bekannten Unterbefehle sind die von `git help -a` der Fassung, die das Paket nennt, dazu
`lfs` und `flow`. Der höchste Rang entscheidet. Die Funktion liest weder Uhr noch Umgebung noch Datei und hält die Frist des Gate.

**Rang 5 (Entscheid des Vertragsinhabers, 14.12.2026; schließt OPEN 6).** `git commit --no-verify` überspringt den Hook `pre-commit`
wie `git push --no-verify` den Hook `pre-push`. Darum weist das Gate ihn mit eigenem Code ab. Der Rang steht hinter Rang 4, damit die
Nummern und Codes der Ränge 1 bis 4 bleiben; beide Codes sind Ablehnungen. Fälle: `g-commit-no-verify` und die Gegenproben in
`g-erlaubt` (`git commit -m x`, `git commit --amend`, `git log -n 3`, `git commit -m "-n"`, `git commit -mn`, `git commit -- -n`); im Gate
Fall G-48. Grenze (hergeleitet): Ein Wort mit `$` oder `` ` `` in `"…"` bleibt als Wert einer Option erlaubt, es bleibt ein Wort;
ein Alias oder eine Funktion der Shell und ein Skript bleiben Restwege (OPEN 36 a). Seit dem 15.12.2026 gilt das auch für eine
Befehlsersetzung mit eigenen Anführungszeichen (Absatz „Befehlsersetzung in `"…"`“); vorher zerlegte die Stufe
`"$(echo '"')" -n` falsch und fand `-n` nicht (Befund W4). alt: Ein `$` im Commit-Befehl blieb erlaubt,
`x=-n; git commit $x` umging den Rang. alt: vier Ränge.

**Ränge 1 bis 5 erweitert (Entscheid des Vertragsinhabers, 14.12.2026, nach dem Review der Prüfung des Commits).** Die Ränge
lehnen die gemessenen Wege ab, auf denen ein Commit oder Push ohne Hook läuft (git 2.54.0, macOS, und Linux): `core` entfernen oder
umbenennen, `extensions.worktreeConfig` abschalten (git liest `config.worktree` dann nicht mehr), Klammer-Erweiterung,
Befehlsersetzung und `$'…'` vor `-n`, das Programm `git-commit` des Exec-Pfads, `GIT_COMMON_DIR` auf einen eigenen Ordner, `send-pack`
und `commit-tree`. Codes und Ränge bleiben; die Codeliste des Dienstes ändert sich nicht. Fälle: `g-hookpfad`,
`g-git-config-env`, `g-unklar`, `g-no-verify`, `g-commit-no-verify` und die Gegenproben in `g-erlaubt` (`git update-ref`,
`git -C x commit`, `GIT_AUTHOR_NAME=… git commit`, `git commit -m "Text mit [x]"`); im Crate `gate` der Test
`tests/umgehung_stufe_9a.rs`. **Restwege (hergeleitet):** Die Grenze am Client ist ein Komfort, die Grenze ist der Server (A160).
Ohne Treffer bleiben: die Konfigurationsdateien ohne git schreiben (Shell, ein anderes Programm); ein Klon oder ein neues Repo im
Arbeitsbaum, dort ein Commit ohne `pre-commit` und ein Push von dort ohne `pre-push` (gemessen für den Commit); den
Verwaltungsordner `worktrees/<name>` per Shell verschieben oder neu anlegen; `commondir` umlenken. OPEN 4 nennt die
Fehlerszenarien. `git --git-dir` und `git --work-tree` als globale Option lehnt Rang 1 ab (alt: Restweg).

**Befehlsersetzung in `"…"` (Entscheid des Vertragsinhabers, 15.12.2026; Befunde W4 und W9 eines zweiten Reviews).** bash liest
`"$(…)"` als ein Wort, mit eigenen Anführungszeichen in der Ersetzung. Die Stufe nimmt darum in `"…"` eine Ersetzung `$(` bis zu ihrer
schließenden `)` ganz in das Wort, mit `'…'`, `"…"`, `` `…` ``, `\`, geschachtelten `(…)` und `$(…)`, einem Kommentar ab `#` am Anfang
eines Worts bis zum Zeilenende und dem Rumpf eines Here-Dokuments (`<<` oder `<<-` mit seinem Wort, ab der nächsten Zeile bis zur
Zeile mit diesem Wort). Ein Here-String (`<<<`) hat keinen Rumpf, und `case` oder ein Kommentar zählt auch direkt nach einer
geschachtelten `$(`; `<<` in `((`, `$[…]` oder `${…}` und `#` am Anfang eines Worts in `((` ergeben kein sicheres Ende (alt: `<<<` und
`<<` in diesen Klammern galten als Here-Dokument, `#` in `((` als Kommentar, `case` und `#` nach `$(` blieben ungelesen; Vertrag `gate`,
„Zweites Review der Stufe 9a“). Ebenso ohne sicheres Ende sind `name[…]` mit `<<`, `)`, einem Zeilenende, `#` oder `case` in der
Klammer, `$'…'` mit `\'` und ein `"` in `${…}` in `"…"`; die letzte Form macht das Wort auch außerhalb einer Ersetzung frei (alt: alle
drei galten als gewöhnlicher Text; Entscheid des Vertragsinhabers, 15.12.2026). Findet sie das Ende nicht sicher, etwa bei `case`
mit seinen Mustern oder einem offenen Here-Dokument,
ist das Wort frei und zählt an jeder Stelle wie ein Wort der Shell (fail closed); jede spätere Ersetzung desselben Texts ebenso, damit die
Zeit linear bleibt. Als Wert von `-m`, `-F` oder `--message` ist eine solche Ersetzung keine Option: Die übliche Form der Harnesses
`git commit -m "$(cat <<'EOF' … EOF )"` geht durch, auch mit `?`, `*`, `"`, `'` und Klammern in der Nachricht (Gegenproben in
`g-erlaubt` und G-48). Eine Ersetzung ohne Anführungszeichen bleibt an jeder Stelle ein Wort der Shell (`git commit -m $(cat datei)`
ergibt `gate.commit_no_verify`). Grenze (hergeleitet): Den Text des Worts zerlegt die Stufe wie jeden zitierten Text erneut; eine
Nachricht mit einem einzelnen `'` und dem Wort `push` ergibt dort einen offenen Text mit `push` und damit `gate.push_unklar`
(fail closed).

### 13.3 Hook `pre-push` im Produktordner (V)

- Der Hookordner gehört zur Installation des Produkts und ist für das Konto des Agenten nicht schreibbar. Er enthält die Datei
  `pre-push`, die nur `wb-export-tor hook pre-push "$@"` aufruft und dessen rc weitergibt, und die Datei `pre-commit`, die nur
  `wb-export-tor hook pre-commit` aufruft und dessen rc weitergibt. alt: nur `pre-push`. Beide legt das Paket in den Hookordner der
  Installation (Vertrag `paket`, offen bei dessen Inhaber; Annahme T5).
- **Form der Hooks je Plattform (Entscheid des Vertragsinhabers, 15.12.2026; schließt OPEN 14).** Unter POSIX sind die Hooks die
  zwei Dateien des vorigen Absatzes. Unter Windows liegt im Hookordner das Programm selbst, einmal als `pre-push.exe` und einmal als
  `pre-commit.exe`, und keine Datei `pre-push` oder `pre-commit` ohne Endung. Grund (gemessen in der Windows-VM, 15.12.2026, OPEN 14):
  Ein Skript läuft im AppContainer nicht, weil `sh` dort scheitert; liegen Skript und Programm nebeneinander, nimmt git das Skript.
  git startet das Programm ohne Unterbefehl. Es liest darum seinen eigenen Namen aus dem ersten Wort des Aufrufs: Heißt es genau
  `pre-push.exe` oder `pre-commit.exe`, gilt der Aufruf als `hook pre-push` oder `hook pre-commit` mit den Argumenten von git. Jeder
  andere Name ändert nichts; ein so gestarteter Hook endet mit `et.aufruf` (rc 64), und git bricht ab (fail closed). Der Name gibt
  keine Befugnis: Wer ihn fälscht, startet nur denselben Hook wie mit dem Unterbefehl. Wo dieser Vertrag `pre-push` und
  `pre-commit` als Dateien des Hookordners nennt, sind unter Windows `pre-push.exe` und `pre-commit.exe` gemeint. alt: auf beiden
  Plattformen dieselben Dateien ohne Endung.
- **Push unter Windows (Entscheid des Vertragsinhabers, 15.12.2026).** Unter Windows pusht der Agent nicht aus dem Container: Dort
  gibt es keine Zugangsdaten, kein `ssh` und kein Netz außer den Ports der Sitzung und dem Proxy. Gepusht wird nur außerhalb, von der
  Person aus ihrem eigenen Repo (nächster Absatz; alt: durch `wb-export-tor push`, Abschnitt 13.6, oder den Halter). Im Container wirken der Commit und der Hook `pre-commit`; der Hook
  `pre-push` wirkt beim Push außerhalb. alt: ohne diese Regel.
- **Eigenes Repo des Agenten (Weg G, Entscheid des Orchestrators, 15.12.2026).** Der Agent arbeitet in einem eigenen Repo, das
  er ganz schreiben darf (`git clone --shared` vom Repo der Person). Die Objekte der Person liest er über `objects/info/alternates`
  aus ihrem nur lesend gebundenen Ordner `objects`; ihre Konfiguration sieht er nicht. Der Host holt seine Arbeit nach
  `refs/agenten/<name>/` im Repo der Person; dort liegt auch der Anker `refs/agenten/<name>/basis`. Gepusht wird nur von der
  Person aus ihrem eigenen Repo.
  - **Die Grenze ist der Push der Person** (und am Server A160). In ihrem Repo steht `core.hooksPath=<Hookordner>` in der `config`
    des Git-Ordners (`<git>/config`); `einrichtung-umstellen` setzt es, und die Startprüfung verlangt es (Abschnitt 13.4). Ein Hook in
    `.git/hooks` läuft dann nie (Fall `h-eigener-hook`). Der Hook prüft dort alle Stufen, auch die Commits des Agenten.
  - **Im Repo des Agenten sind beide Hooks nur ein früher Hinweis.** Der Starter gibt ihm den Hookpfad in der Umgebung:
    `GIT_CONFIG_COUNT=3` mit `core.hooksPath=<Hookordner>`, `gc.auto=0` und `maintenance.auto=false`. git liest diese Werte nach
    jeder Konfigurationsdatei. Hergeleitet: Der Agent kann die Variablen in einer eigenen Shell ändern und seine `config` selbst
    schreiben, die Hooks also abschalten. Das ging mit `git -c core.hooksPath=…` auch vorher. Ein Commit ohne Kennzeichnung (A77)
    fällt dann erst beim Push der Person auf.
  alt (15.12.2026, derselbe Tag): Agent und Person teilten den Git-Ordner; `extensions.worktreeConfig` blieb aus, und
  `core.bare=true` durfte in `<git>/config` stehen. Dazu gemessen (macOS, git 2.54.0): Mit `core.bare=true` in `<git>/config` laufen
  `git add`, `git commit` und der Hook im verknüpften Worktree nur, solange die Erweiterung aus ist; sonst endet jeder dieser
  Befehle mit rc 128 (`this operation must be run in a work tree`). alt (davor): Der Starter setzte `core.hooksPath` des Worktrees mit
  `git config --worktree` in `config.worktree`.
- **Push aus `refs/agenten/` (Entscheide des Orchestrators und des Vertragsinhabers, 15.12.2026; Zusage Z78).** Liegt der lokale Ref einer Zeile unter
  `refs/agenten/`, auch `refs/agenten/<name>/basis`, lehnt der Hook mit `et.agentenref` ab, gleich welcher Zweig das Ziel ist und
  auch bei leerer Liste `gesperrte_zweige`. Nur eine Freigabe der Person für genau diesen Push hebt das auf: dieselbe Stufe 5 mit
  demselben Vergleich von Hash, Ziel und Zweig (Abschnitt 9.1), und sie gilt einmal. Alle weiteren Stufen prüfen danach wie immer.
  Grund: So landet Arbeit eines Agenten nie unbemerkt am Ziel. Die Person übernimmt sie in einen eigenen Zweig (`merge`,
  `cherry-pick`) und pusht diesen; dafür braucht sie keine Freigabe, und der Hook prüft jeden Commit (Fall `h-agentenref`).
  - **Namen.** Es zählt der lokale Ref, den git dem Hook nennt, mit oder ohne `refs/` am Anfang und in der Faltung der Zweigsperre
    (Abschnitt 9.1, D4; alt: ohne ASCII-Groß- und Kleinschreibung). Grund (gemessen, macOS): Auf einem Dateisystem, das Groß- und Kleinschreibung nicht trennt, findet git denselben Ref
    unter `refs/Agenten/`. Auch ein Ausdruck, der so beginnt (`refs/agenten/x/arbeit^0`), zählt.
  - **Folge (hergeleitet).** `git push --mirror` schickt auch `refs/agenten/` und wird abgelehnt.
  - **Andere Wege zur selben Arbeit (Entscheid des Vertragsinhabers, 15.12.2026).** Nennt die Person `HEAD`, einen Hash oder einen
    Ausdruck, steht dieser Text statt eines Refs in der Zeile (hergeleitet; Fall `h-agentenref`). Der Hook fragt darum git nach dem Ref
    hinter dem Text (`rev-parse --symbolic-full-name`), auch durch symbolische Refs; liegt er unter `refs/agenten/`, gilt die Regel.
    Ein Name unter `refs/heads/` oder `refs/tags/` ist erlaubt, also auch `HEAD` auf einem eigenen Zweig der Person mit demselben
    Commit, ebenso jeder andere volle Ref-Name. Bleibt kein Name (abgehängter `HEAD`, Hash, Ausdruck wie `main^0`), vergleicht der Hook
    den gepushten Hash mit den Spitzen unter `refs/agenten/`, bei einem annotierten Tag auch mit dessen Commit; ein Treffer braucht die
    Freigabe. Antwortet git nicht, gilt der Push als Arbeit eines Agenten (fail closed). Gemessen (macOS, git 2.54.0): Ein abgehängter
    `HEAD` ergibt `HEAD`, ein voller oder gekürzter Hash eine leere Zeile. alt: Nur der Text in der Zeile zählte. Grenze: OPEN 44.
- **Übergang, bis der Agent im eigenen Repo arbeitet: Hookpfad und Bindung des Git-Ordners (Entscheid des Orchestrators, 14.12.2026;
  Vertrag `start`, Abschnitt „Git-Ordner eines verknüpften Worktrees“).** Auch im verknüpften Worktree bekommt die Sitzung den
  Hookpfad seit dem 15.12.2026 aus der Umgebung (`GIT_CONFIG_COUNT=3`, Absatz „Eigenes Repo des Agenten“). „Lauf starten“ schreibt
  `<git>/worktrees/<name>/config.worktree` des Agenten mit festen Bytes: eine neue Datei, dann Umbenennen, dann Rücklesen; nie
  `git config --worktree`. Die Bytes tragen nur die Zeilen von `gc` und `repack`, kein `core.hooksPath` (Vertrag `start`; am Code
  gelesen). Zeile (c) in Abschnitt 13.4 gilt darum ohne Ausnahme. alt: Die Bytes setzten auch `core.hooksPath` auf den Hookordner; die
  Startprüfung lehnte das seit dem 15.12.2026 ab, und ein Start mit dem Schlüssel `ausfuhrtor` endete mit 69 (hergeleitet).
  Der Einschluss bindet nur lesend: `<git>/config`,
  `<git>/worktrees/<name>/config.worktree`, `commondir` und `gitdir` des Verwaltungsordners, die Datei `.git` des Arbeitsordners
  und den Ordner `<git>/worktrees`. Dazu kommen die Wege zum Menschen außerhalb des Einschlusses (Befund E11): `<git>/config.worktree`
  des Hauptworktrees und `<git>/hooks`. Fehlt `<git>/hooks`, legt „Lauf starten“ ihn als leeren Ordner an; fehlt
  `<git>/config.worktree`, ist der Ordner nicht nackt, und der Start endet mit 69 `lauf.git_nicht_nackt` (Vertrag `start`, Punkte 1
  und 5). Der Agent ändert diese Dateien darum weder mit git noch per Shell; die Variablen kann er in einer eigenen Shell ändern
  (Grenze unten). alt: Er ändert den Hookpfad weder mit git noch per Shell. Rang 2 des Gate (Abschnitt 13.2) ist die zweite Schicht.
  Ein Hook in `.git/hooks` läuft nie (Fall `h-eigener-hook`). Die Bindungen prüfen die Fälle h-git-ordner-gebunden und
  h-git-nackt des Vertrags `start` (`crates/einschluss/tests/git_ordner.rs`); dieser Vertrag nennt sie nur.
  **Grenze:** Die einzige Grenze ist der Server (A160); `pre-commit` und `pre-push` sind am Rechner des Agenten Hilfen, keine
  Grenze. Ohne Hook erreichen das Ziel: ein anderer gemeinsamer Ordner über `GIT_COMMON_DIR`, `git send-pack`, ein Commit über
  `commit-tree` und `update-ref`, ein Klon, der pusht, `GIT_CONFIG_COUNT`, `-c core.hooksPath` und `--no-verify` (gemessen mit echtem
  bwrap und git; Vertrag `start`, Abschnitt „Git-Ordner eines verknüpften Worktrees“, Punkt 9). Das Gate lehnt die meisten davon als
  Befehl ab; als Skriptdatei bleiben sie offen (Abschnitt 13.5). alt: „Der Starter setzt `core.hooksPath` des Worktrees auf den Hookordner (`git config --worktree`). Die Datei `config.worktree` liegt im gemeinsamen Git-Ordner außerhalb des Arbeitsordners; das Gate lehnt Schreiben dorthin ab (Vertrag `gate`, Stufe 8), und `git config core.hooksPath` lehnt Rang 2 ab, ebenso `git config --remove-section` und `--rename-section` auf `core`, `include` und `includeIf.<…>`, jedes Nennen von `extensions.worktreeConfig`, `git config --edit` und `-e` und `git config -f` auf `config` oder `config.worktree` (Entscheid des Vertragsinhabers, 14.12.2026). Ein Hook in `.git/hooks` läuft dann nie (Fall `h-eigener-hook`). Offen bleiben die Restwege von Abschnitt 13.2 (Konfigurationsdateien ohne git schreiben, ein Klon oder ein neues Repo im Arbeitsbaum, `worktrees/<name>` und `commondir`; OPEN 4); die dauerhafte Abhilfe ist eine Bindung der Konfiguration ohne Schreibrecht im Einschluss (Antrag an den Inhaber des Vertrags `einschluss`, offen). alt: Rang 2 lehnte nur `git config core.hooksPath` ab.“
- `hook pre-push` liest die Zeilen `<lokaler ref> <lokaler hash> <remote ref> <remote hash>` von stdin. Je Zeile baut er eine Eingabe
  nach Abschnitt 6.2: Zweig aus dem Remote-Ref ohne `refs/heads/`, jeder andere Ref mit vollem Namen (Z1); die neuen Commits bis
  `<lokaler hash>` (Absatz „Menge der neuen Commits“); Änderungen als Unterschied der Bäume mit vollem Inhalt, dazu jede Fassung
  dazwischen (Absatz „Jeder Commit einzeln“). Das Löschen eines
  gesperrten Zweigs ist ein Schreiben und braucht eine Freigabe; der Hook gibt es als Löschpush nach Abschnitt 6.2 weiter (K2). Eine
  Umbenennung schickt git als zwei Zeilen: den neuen Ref, den der Hook voll prüft, und das Löschen des alten. Der Unterschied der
  Bäume läuft mit `--no-renames`: Eine umbenannte Datei kommt als neue Datei mit vollem Inhalt. Ein Tag trägt seinen vollen Namen
  (`refs/tags/v1`), und für ihn gelten alle Stufen (Z1). alt: Ein Tag hatte keinen Zweig; für ihn liefen nur die Stufen ab 8.
- **Identität und Nachricht je Commit (E8).** Der Hook liest Autor und Committer roh mit den Formen `%an`, `%ae`, `%cn` und `%ce`
  von `git log`, nie mit den Formen `%aN`, `%aE`, `%cN` und `%cE` und nie mit `--use-mailmap`. Grund: Eine `.mailmap` liegt im
  Arbeitsbaum, und der Agent schreibt sie; mit ihr erschiene eine fremde Identität als erlaubte (Fall `i-hook`, Schritt `mailmap`).
  Die Nachricht liest er mit `%B` ganz.
- **Menge der neuen Commits (Entscheid des Vertragsinhabers, 14.12.2026; schließt OPEN 21).** Neu sind die Commits, die von
  `<lokaler hash>` erreichbar sind und von keinem Ref, den das Remote selbst meldet, und nicht von `<remote hash>` der Zeile (den
  git aus der Verbindung des Pushs zum Remote nimmt). Die Refs des Remotes fragt der Hook mit derselben Abfrage wie den Hauptzweig
  (Absatz „Hauptzweig außerhalb jedes Repos“): `git ls-remote --symref <url>` außerhalb jedes Repos, mit der festen Umgebung.
  Als schon am Ziel zählen nur die Zeilen für `HEAD`, `refs/heads/…` und `refs/tags/…`, bei einem Tag auch die aufgelöste Zeile
  `…^{}` (Entscheid des Orchestrators, 14.12.2026); jeder andere Namensraum (`refs/pull/…`, `refs/changes/…`,
  `refs/merge-requests/…`, `refs/notes/…`, alles andere) wird ignoriert, nicht abgelehnt. Grund: GitHub meldet auch
  `refs/pull/<n>/head`, also Commits aus fremden Forks, die nie im Verlauf des Ziels standen; ein Merge eines solchen Commits ist eine
  neue Entscheidung und gilt weiter als neu (Prüfung der Identität). Eine Zeile eines ignorierten Namensraums muss trotzdem die Form
  `<hash>` TAB `<ref>` haben; sonst ist die ganze Antwort unlesbar (fail closed). alt: Jede Zeile der Antwort zählte. Als Ausschluss
  zählt nur ein gemeldeter Hash, der im Repo als Commit vorliegt (`git cat-file --batch-check` mit der festen
  Umgebung); ein Ref auf ein fehlendes Objekt schließt nichts aus. Ein lokaler Ref zählt nie, auch keiner unter `refs/remotes/`.
  Scheitert die Abfrage, fragt der Hook nicht (eine URL außer https und ssh, ssh ohne genau ein vertrautes Programm) oder ist eine
  Zeile der Antwort unlesbar, schließt kein Ref des Remotes etwas aus: Bei einem neuen Zweig zählen dann alle gepushten Commits bis
  zur Wurzel (fail closed). Die Ausschlüsse gehen git auf stdin (`--stdin`), damit ein Remote mit vielen Refs nicht an die Grenze der
  Befehlszeile stößt. Fälle: `h-neue-commits` (lokaler Tracking-Ref auf den Kopf und auf einen fremden Commit, gescheiterte Abfrage,
  Ref des Remotes schließt aus, Ref des Remotes auf ein lokal fehlendes Objekt, alter Hash bei gescheiterter Abfrage, Commit nur an
  `refs/pull/1/head` zählt als neu, derselbe Commit an `refs/heads/fremd` nicht) und `i-hook`,
  Schritt `merge-fremder-commit`. **Alter Hash der Zeile (Entscheid des Vertragsinhabers, 14.12.2026).** `<remote hash>` schließt
  auch aus, wenn die Abfrage scheitert, aber nur, wenn er nicht der Null-Hash ist (ein neuer Ref) und im Repo als Commit vorliegt;
  sonst zählen die Commits (Schritt `alter-hash-bei-gescheiterter-abfrage`). Grund: git nimmt den Wert aus der Werbung des Remotes
  in der Verbindung des Pushs, nicht aus einem lokalen Ref; der Agent setzt ihn darum nicht mit einem Ref unter `refs/remotes/`, und
  was von ihm erreichbar ist, liegt schon am Ziel. Ohne diese Grenze prüfte jeder Push an ein privates https-Ziel, dem die Abfrage
  nicht antwortet (OPEN 34), die ganze Geschichte bis zur Wurzel. Die Doku (githooks, Abschnitt pre-push) sagt das nicht; sie nennt
  nur die Form der Zeile und den Null-Hash für einen Ref, den es am Remote noch nicht gibt. Belegt ist es durch eine Messung, nicht
  durch die Doku. Gemessen (macOS, git 2.54.0, lokale nackte Repos, 14.12.2026, Skript `mess.sh` bei den Belegen des Auftrags):
  (1) Der lokale Ref `refs/remotes/origin/x` zeigt auf einen älteren Commit A, am Remote steht `x` auf B; der Hook bekommt B. (2) Ein
  Dritter schiebt `x` am Remote auf D, das lokal fehlt; der Hook bekommt D. Grund für die Menge insgesamt:
  Den Ref unter `refs/remotes/` schreibt der Agent; mit ihm nahm er Commits aus der Prüfung (OPEN 21 b). Ein Commit, den ein Ref
  des Remotes schon erreicht, liegt schon am Ziel; ihn erneut zu prüfen, schützte nichts und lehnte einen Merge mit fremden Autoren
  ab (OPEN 21 a). Das ist kein Aufweichen: Der Hook lässt nur aus, was das Ziel selbst als vorhanden meldet. **Grenze
  (hergeleitet):** Hat ein Dritter einen Commit auf anderem Weg an das Ziel gebracht, der an keinem Zweig und keinem Tag hängt (etwa
  ein Ref eines Pull-Requests aus einem Fork), zählt er seit dem 14.12.2026 als neu; hängt er an einem Zweig oder Tag des Remotes,
  zählt er als vorhanden, auch wenn ein Dritter ihn dorthin gebracht hat; der Server im Endprodukt (A160) bleibt dafür die Sicherung.
  alt: „Hat ein Dritter einen Commit auf anderem Weg an das Ziel gebracht (etwa ein Ref eines Pull-Requests aus einem Fork), zählt er
  als vorhanden.“ alt: „Commits von `<remote hash>` bis
  `<lokaler hash>` (bei einem neuen Zweig alle Commits, die kein Remote-Ref enthält)“ und „Ein Commit zählt als neu, wenn der Zweig
  am Remote ihn noch nicht hat. Das gilt auch für Commits, die ein Merge von einem anderen Zweig des Remotes mitbringt (Fall `i-hook`,
  Schritt `merge-fremder-commit`; die Schwächen dieser Menge nennt OPEN 21).“ Gebaut war für einen neuen Zweig der Ausschluss über
  die lokalen Refs `refs/remotes/<remote>/…`.
- **Größe vor dem Lesen (Entscheid des Vertragsinhabers, 14.12.2026; schließt den Speicher in OPEN 17).** Bevor der Hook den Inhalt
  einer Eingabe liest, summiert er die Größen ihrer Blobs mit `git cat-file --batch-check` (dieselbe feste Umgebung wie jeder git-Aufruf
  des Hooks; Gitlinks haben keinen Blob). Ist die Summe größer als 64 MiB (67 108 864 Byte), endet der Hook mit `et.eingabe_gross`,
  ohne einen Inhalt gelesen zu haben. Ein Pfad, der mehrfach vorkommt, zählt je Vorkommen, wie sein Inhalt in der Eingabe. Kann git die
  Größe nicht nennen (ein Blob fehlt, eine Zeile hat eine andere Form, die Summe läuft über), gilt `et.eingabe`: fail closed. Die
  Summe ist nie größer als die fertige Eingabe als JSON; was die Prüfung der fertigen Eingabe durchließ, lehnt diese nie ab.
- Optionen und Pflichtendatei liest der Hook aus der Sitzung neben der Regeldatei des Gate; Projekt und Kunde aus dem Start der
  Sitzung (Annahme T2). Lehnt eine Zeile ab oder scheitert etwas, endet der Hook mit rc ungleich 0; git bricht dann den ganzen Push ab.
- **Bau-Vermerk: Datei `hook.json` im Hookordner (Entscheid des Orchestrators, 08.12.2026).** Der Hook findet die Dateien der
  Sitzung über `hook.json` neben `pre-push`: `{"fassung": 1, "konto": "<uid>", "optionen": "<pfad>", "pflichten": "<pfad>"}` (unter Windows ist `konto` die SID der Person in
  Textform, Abschnitt 13.4), dazu
  wahlweise `"sitzung"`, `"freigabe"`, `"verbraucht"` und `"entwurf"` (je ein Pfad oder `null`; `entwurf` seit dem 10.12.2026, die
  Zustandsdatei des Entwurfs der Sitzung nach Abschnitt 10.3) und seit dem 15.12.2026 `"git"` (Absatz „Welches git der Hook ruft“).
  Die Sitzungsdatei hat die Form
  `{"projekt": "<projekt>", "kunde": "<kunde>" | null}`. Grund: Eine Umgebungsvariable oder ein Aufrufargument wäre eine
  Sicherheitsentscheidung aus der Umgebung (Grundsatz 8; die eine Ausnahme ist `core.hooksPath` selbst, Ausnahme (a) im Absatz „Feste
  Umgebung jedes git-Aufrufs“); Rang 2 des Gate sperrt nur `core.hooksPath` und `include`, nicht andere
  Schlüssel der git-Konfiguration, und git reicht der Hook-Datei keine eigenen Argumente durch. Regeln, bei jedem Lauf des Hooks
  geprüft (fail closed):
  - `hook.json` und Hookordner haben dieselben Rechte wie in der Startprüfung (Abschnitt 13.4): Besitzer kein eigenes Konto
    (Abschnitt 13.4, „Eigenes Konto“; alt: nicht das Konto aus `hook.json`), kein Schreibrecht für Gruppe und andere, Links aufgelöst. Ist das rot, endet der Hook mit `et.hookordner_schreibbar`;
    fehlt `hook.json` oder ist sie keine Datei, mit `et.hook_fehlt` (Fall `h-eigener-hook`, Schritt `hook-json-schreibbar`).
  - Jeder Pfad ist absolut; ein relativer Pfad ist `et.hook_fehlt`. Ein Pfad unter dem Arbeitsbaum des Repos (nach Auflösen von
    Links) ist `et.hookordner_schreibbar`; das gilt auch für `git`.
  - **Schlüssel `git` (Entscheid des Vertragsinhabers, 15.12.2026).** Nennt `hook.json` einen Pfad `git`, startet jeder git-Aufruf
    nach dem Lesen von `hook.json` dieses Programm. Der Hook vertraut ihm nur nach den Regeln des Hookordners: Links aufgelöst, eine
    Datei, weder sie noch ihr Ordner für das Konto aus `hook.json` schreibbar oder in seinem Besitz, kein Ordner darüber für das
    Konto schreibbar (dort schützt das Sticky-Bit wie beim Hookordner). Fehlt die Datei oder ist sie keine Datei, endet der Aufruf
    mit `et.hook_fehlt`, sonst bei einer roten Prüfung mit `et.hookordner_schreibbar`; einen Rückfall auf die Systempfade gibt es
    nicht. Dieselbe Prüfung macht die Startprüfung (Abschnitt 13.4), der Hook `pre-commit` und der Befehl `push` (Abschnitt 13.6).
    Jeder Eintrag zählt nach der Regel des Hookordners (Funktion `eintrag_schreibbar`): mit den eigenen Konten, der Ausnahme für `/`
    und jedem Ordner, der ein Glied der Linkkette hält (alt: nur das Konto aus `hook.json`, ohne Ausnahme und ohne die Glieder).
    Grund: der Prüfbau (der Läufer der Fälle leitet so jede https-Abfrage auf seinen Ersatz) und eine Installation mit git außerhalb
    der Systemordner. Der Vertrag `start` muss den Schlüssel nicht schreiben. Fall `e-einrichtung`, Schritte `git-schreibbar` und
    `git-fehlt`; Unit-Test `git_aus_der_hookdatei`. Die Aufrufe vor dem Lesen von `hook.json` (Arbeitsbaum und `core.hooksPath`)
    nehmen immer das vertraute git der Systempfade.
  - `optionen` und `pflichten` müssen als Datei vorhanden sein: sonst `et.vorgabe_ungueltig` oder `et.pflichten_ungueltig`, die
    Pflichtendatei auch für ein Repo ohne Eintrag (Fall `h-eigener-hook`, Schritt `pflichten-fehlt`). `sitzung`, `freigabe` und
    `verbraucht` dürfen fehlen; fehlt die Sitzungsdatei, gilt der Absatz „Projekt ohne Sitzung“. Liegt eine Freigabe vor und nennt
    `hook.json` keinen Pfad `verbraucht`, endet der Hook mit `et.eingabe` (F1). Fehlt die Datei `verbraucht`, gilt dasselbe, sobald
    eine Freigabe vorliegt (F2, Entscheid des Vertragsinhabers, 08.12.2026; Fall `a160-ohne-verbraucht`, Schritt
    `hook-datei-fehlt-mit-freigabe`); ohne Freigabe ist die Liste dann leer. Grund: Ein Agent, der die Datei löscht, machte sonst jede
    verbrauchte Freigabe wieder gültig. Die Liste mit `[]` legt die Stelle bei der ersten Freigabe an (Vertrag `stelle`, offen bei
    dessen Inhaber). alt: Fehlte nur die Datei, war die Liste leer.
  - **Verbrauch vor dem Push (F1, F3).** Lässt eine Freigabe den Push zu, schreibt der Hook ihre Kennung in die Liste `verbraucht`,
    bevor er mit rc 0 endet. Er hält dabei eine exklusive Sperre (`flock`) auf der Nachbardatei `<liste>.sperre` vom Lesen bis zum
    Schreiben, schreibt die neue Liste in `<liste>.neu`, sichert sie und benennt sie über die Liste um (F3, Entscheid des
    Vertragsinhabers, 08.12.2026). Steht die Kennung beim Eintragen schon in der Liste, hat ein zweiter Push mit derselben Freigabe
    sie zuerst eingetragen; der Hook endet dann mit `et.freigabe_verbraucht`. Grund: Zwei gleichzeitige Pushs mit derselben Freigabe
    dürfen nicht beide durchgehen, und ein Abbruch beim Schreiben darf die Liste nicht halb leeren. Lässt sich die Liste nicht lesen
    oder schreiben oder fehlt sie, endet er mit `et.intern` (rc 70); git sendet dann nichts. alt: an derselben Stelle geschrieben,
    ohne Sperre. Die neue Liste bekommt vor dem Umbenennen den Modus der alten (Rechte für Besitzer, Gruppe und andere), ohne alte
    0600 (D5, Entscheid des Vertragsinhabers, 08.12.2026; Unit-Test `verbrauch_behaelt_den_modus`). Der Besitzer ist danach der
    Nutzer des Hooks; ACLs der alten Datei gehen verloren. Das Umbenennen braucht Schreibrecht im Ordner der Liste. Scheitert der Push danach, ist die
    Freigabe trotzdem verbraucht (Fall `a160-jeder-ref`, Schritt `hook-tag-freigabe`). Wer die Datei schreiben darf, ohne dass der
    Agent sie leert, ist offen (OPEN 15).
  - Hergeleitet: Der Hook nimmt `konto` aus `hook.json` selbst. Das ist kein Zirkel, solange die Startprüfung mit dem Konto aus der
    Anmeldung vorher grün war und der Agent den Besitzer von Dateien nicht ändern kann (OPEN 23).
- **Projekt ohne Sitzung (schließt OPEN 3).** Läuft keine Sitzung, hat der Hook keine Datei nach Annahme T2. Dann sucht er die
  Normalform des Remotes in `push_tor.repo_projekte` (Vergleich wie Abschnitt 7, Punkt 4). Ein Treffer liefert das Projekt, und der
  Kunde folgt aus dem Projekt nach Vertrag 1 (Annahme T4). Läuft eine Sitzung, gilt ihr Projekt, nie die Zuordnung (Fall `r-hook-zuordnung`,
  Schritt `sitzung-gewinnt`). Grund: Die Datei der Sitzung kann der Agent nicht ändern (Annahme T2), und sie ist genauer als eine
  Zuordnung je Repo.
  Ohne Treffer ist `projekt` `null`. Dann lehnt der Hook mit `et.projekt_unbekannt` ab, sobald `push_tor.zielrepos` nicht leer ist,
  auch für einen Remote, der kein Zielrepo ist (fail closed; Schritt `ohne-zuordnung-kein-zielrepo`, OPEN 22). Ist die Liste leer,
  prüft der Hook ohne Projekt weiter: A152 gilt dann nicht, die Zweigsperre schon. alt: OPEN 3 ohne Entscheid.
- Der Hook fängt auch den Push eines Menschen im selben Worktree (Fall `h-push-ausserhalb`), weil `core.hooksPath` in
  `<git>/config` für jeden Aufruf von git in jedem Worktree des Repos gilt. alt: weil `core.hooksPath` für jeden Aufruf von git im
  Worktree gilt.
- **Hook `pre-commit` (Entscheid des Vertragsinhabers, 14.12.2026; schließt OPEN 7).** A77 gilt nach der Anforderung „vor Commit und
  Export“. Vor dem Commit prüft der Hook `pre-commit` desselben Hookordners; das Gate prüft beim Schreiben nicht (die Prüfung mit
  `create` bleibt außerhalb dieses Entscheids). `hook pre-commit` hat kein weiteres Argument und liest stdin nicht. Er läuft so:
  1. `hook.json` und Hookordner wie beim Hook `pre-push`: dieselbe Rechteprüfung, dieselben Regeln für die Pfade und dieselbe feste
     Umgebung jedes git-Aufrufs, auf beiden Plattformen. Fehlt `pre-commit` im Hookordner, gilt `et.hook_fehlt` auch für `pre-push`, weil beide dieselbe Prüfung
     des Ordners haben (Abschnitt 13.4).
  2. Der Kunde kommt aus der Sitzungsdatei; ohne Sitzung ist er unbekannt (wie im Hook `pre-push`, OPEN 29). Eine Sitzungsdatei, die
     sich nicht lesen lässt, ist `et.eingabe`.
  3. Die Pflichtendatei muss gültig sein, auch wenn keine Regel an ist: Ohne sie weiß der Hook nicht, ob A77 aus ist
     (`et.pflichten_ungueltig`, fail closed). Die Optionen liest er nicht.
  4. Ist für den Kunden keine Regel mit `an` true eingetragen (Vorgabe), endet der Hook mit rc 0 und
     `{"entscheidung":"erlaubt",…}`, ohne den Index zu lesen.
  5. Sonst liest er die Änderungen des Index mit `git diff-index --cached -z --no-renames --raw` gegen `HEAD`, vor dem ersten Commit
     gegen den leeren Baum (`git hash-object -t tree --stdin` ohne Eingabe). `GIT_INDEX_FILE` bleibt: Bei `git commit -a` und
     `git commit <pfad>` prüft der Hook den Index, den git für diesen Commit gebaut hat (Fall `a77-vor-dem-commit`, Schritte
     `commit-a` und `commit-pfad`). Vor dem Lesen summiert er die Größen der Blobs wie der Hook `pre-push`
     (`et.eingabe_gross` über 64 MiB, `et.eingabe`, wenn git eine Größe nicht nennt).
  6. `kennzeichnung` über diese Dateien. Ein Fund ergibt rc 1 mit `et.kennzeichnung_fehlt`; git bricht den Commit dann ab.
  Der Hook prüft nur A77. Sperrliste, Geheimnisse, Fragen, Entwurfsmarkierung, Identität und Trailer prüft weiter nur der Hook
  `pre-push`. Grund: Ein Fund der anderen Stufen hängt am Ziel des Pushs; A77 hängt nur am Kunden der Sitzung.
  **Grenzen (hergeleitet).** git ruft `pre-commit` nicht bei einem Merge ohne Konflikt (dort `pre-merge-commit`), nicht bei
  `cherry-pick`, `revert` und `rebase` und nicht bei `commit-tree`. Diese Commits prüft A77 erst der Hook `pre-push` (OPEN 36);
  `git commit-tree` lehnt seit dem 14.12.2026 schon Rang 5 der Stufe 9a ab (Abschnitt 13.2). Die Fälle decken auch `--amend`, eine
  Löschung, ein Umbenennen (die neue Datei zählt als neu) und einen verknüpften Worktree ab (`a77-vor-dem-commit`). alt: ohne diese
  Fälle.
  Bau: `rust/crates/exporttor/src/vorcommit.rs`, Unit-Tests `gestagte_dateien_mit_inhalt`, `basis_vor_und_nach_dem_ersten_commit`
  und `a77_vor_dem_commit`. **Seit Weg G (15.12.2026)** ist dieser Hook im Repo des Agenten ein früher Hinweis, keine Grenze: Die
  Kennzeichnung prüft verbindlich der Hook `pre-push` beim Push der Person (alt: ohne diesen Satz).
- **Push eines Menschen aus dem Worktree eines Agenten (Entscheid des Orchestrators, 10.12.2026).** Seit Weg G (15.12.2026) gilt dieser
  Absatz nur noch im Übergang, für Worktrees mit dem gemeinsamen Git-Ordner der Person (Abschnitt 13.6; alt: für jeden Worktree). Das Produkt pusht nie mit der
  Repo-Konfiguration des Agenten. Ein Mensch pusht aus dem Worktree eines Agenten über einen Befehl des Produkts, der git mit
  derselben festen Umgebung startet wie der Hook (Absatz „Feste Umgebung jedes git-Aufrufs“). Die Ziel-URL nennt das Produkt, nie
  das Repo. Weil sich `url.<…>.insteadOf` und `url.<…>.pushInsteadOf` mit `-c` nicht entfernen lassen (Mehrfachschlüssel), darf der
  Befehl die Repo-Konfiguration für den Push gar nicht lesen; die Bauform steht in Abschnitt 13.6 (schließt OPEN 33). alt: Die
  Bauform war offen (OPEN 33). Grund: Außerhalb des Einschlusses
  liefen Programme aus der Konfiguration des Agenten sonst mit den Rechten des Menschen. **Grenze:** Ein Mensch, der dort mit
  einfachem `git push` arbeitet, vertraut der `.git/config` des Agenten. `git push` selbst startet `core.sshCommand`, `ext::` und
  folgt `insteadOf` und `pushInsteadOf`, bevor der Hook läuft (gemessen unter Linux, git 2.55.0, am
  10.12.2026); die feste Umgebung des Hooks ändert daran nichts. Der Befehl des Produkts heißt `wb-export-tor push` (Abschnitt
  13.6). alt: Der Befehl war noch nicht gebaut (OPEN 33).
- **Jeder Commit einzeln (Entscheid des Orchestrators, 08.12.2026; schließt OPEN 25 a).** Der Hook prüft jeden neuen Commit des
  Bereichs, Merges eingeschlossen: jede Nachricht und jede neue Fassung jeder Datei. Er liest dazu je Commit
  `git diff-tree -r -m --root` gegen jeden Elternteil. Die erste Eingabe trägt wie bisher den Unterschied der Bäume. Jede Fassung
  eines Pfads, die davon abweicht, kommt in eine weitere Eingabe mit denselben Commits: die i-te zusätzliche Fassung eines Pfads in
  die i-te weitere Eingabe. Eine Löschung braucht keine eigene Eingabe. Für die Antwort gilt dieselbe Regel wie für mehrere Zeilen:
  die erste Ablehnung entscheidet. Eine Datei, die ein Commit anlegt und ein späterer wieder löscht, lehnt der Hook darum ab, wenn
  sie einen Fund trägt (Fall `h-anlegen-und-loeschen`). Grund: Die Geschichte des Remotes enthält jeden Commit, nicht nur den Kopf.
- **Host über ssh (Entscheid des Orchestrators, 08.12.2026).** Für eine ssh-URL prüft der Hook den Host, den `ssh -G` nennt:
  `ssh://<hostname>/<pfad>`. Er nimmt dazu nur ein vertrautes ssh: einen absoluten Pfad in einem Systemordner (`/usr/bin/ssh`,
  `/bin/ssh`, `/usr/local/bin/ssh`, unter Windows `C:\Windows\System32\OpenSSH\ssh.exe`), nach Auflösen von Links, dessen Datei
  und Ordner für das Konto aus `hook.json` nicht schreibbar sind. git muss genau dieses Programm nehmen: Ist `GIT_SSH_COMMAND`,
  `core.sshCommand` oder `GIT_SSH` gesetzt (in dieser Reihenfolge), muss der Befehl genau dieses Programm nennen; Argumente sind
  erlaubt, außer `-F`, `-J`, `-o ProxyCommand` und `-o ProxyJump` in jeder Schreibweise, und ein Zeichen der Shell im Befehl. Sonst
  muss das erste `ssh` in `PATH` dieses Programm sein. Erreicht eine Variable `GIT_CONFIG*` außer `GIT_CONFIG_NOSYSTEM` den Hook, kann git ein anderes
  `core.sshCommand` gelesen haben. **Eine Ausnahme (Lockerung des decision 2026-12-15):** Die Variablen des Starters halten die
  Abbildung nicht auf, wenn es genau diese sieben sind: `GIT_CONFIG_COUNT=3`, `GIT_CONFIG_KEY_0=core.hooksPath` mit einem Wert, der nach
  Auflösen von Links der Ordner des laufenden Hooks ist, `GIT_CONFIG_KEY_1=gc.auto` mit `0` und `GIT_CONFIG_KEY_2=maintenance.auto`
  mit `false`. Zahl, Schlüssel und Werte gelten Zeichen für Zeichen, auch in Groß- und Kleinschreibung. Jede andere Zahl, Reihenfolge,
  jeder andere Schlüssel oder Wert und jede weitere Variable `GIT_CONFIG*`, auch `GIT_CONFIG_PARAMETERS`, gilt wie bisher als nicht
  abbildbar. Grund: Der Starter setzt diese Variablen in jeder Sitzung, und keiner der drei Schlüssel berührt ssh; ohne die Ausnahme
  bräuchte jeder Push des Agenten an ein ssh-Ziel eine Freigabe (Zusage Z77, Fall `h-ssh-sitzung`; alt: ohne Ausnahme). Ist eine Variable `GIT_*` kein UTF-8, ist das Ziel ebenfalls nicht
  abbildbar (alt: der Hook überging eine solche Variable). **Der Wert von `core.sshCommand` (Entscheid des Vertragsinhabers,
  15.12.2026; Zusage Z82)** hat drei Ausgänge: nicht gesetzt, gesetzt, nicht lesbar. Nicht lesbar heißt: git scheitert, oder die Ausgabe
  ist kein UTF-8; das Ziel ist dann nicht abbildbar. Der Hook liest mit `-z` und trennt nur an NUL; ein Zeilenumbruch oder Tabulator
  gehört zum Wert, und mit einem Zeilenumbruch ist der Befehl nicht vertraut. `GIT_CONFIG_NOSYSTEM` heißt nur mit `1` oder `true`
  „ohne Systemkonfiguration“; jeder andere Wert macht das Ziel nicht abbildbar, weil git die Systemkonfiguration dann lesen kann. Steht
  `GIT_SSH_COMMAND` oder `GIT_SSH` in anderer Groß- und Kleinschreibung in der Umgebung, ist das Ziel auf jeder Plattform nicht
  abbildbar: Windows unterscheidet die Schreibweisen nicht, und anderswo liest git eine solche Variable nicht. alt: Ein nicht lesbarer
  Wert galt als nicht gesetzt; der Hook trennte an Zeilen und nahm so den Rest eines Werts als eigenen Wert; jeder Wert von
  `GIT_CONFIG_NOSYSTEM` hieß „ohne“; eine andere Schreibweise überging er. Trifft eine Regel nicht zu, oder nennt die Ausgabe von `-G` nicht genau einen Host, ist das Ziel
  nicht abbildbar und gilt als eingetragen (Abschnitt 7, Punkt 5; fail closed). Fälle: `h-alias-ssh-config`, `h-ssh-github-443`,
  `h-ssh-im-path-fremd`, `h-sshcommand-fremd`, `h-proxycommand`, `h-ssh-sitzung`. Grund: Ein Alias in der ssh-Konfiguration führt einen fremden Namen
  auf ein Zielrepo; ein ssh, das der Agent wählt, könnte jeden Host nennen. Gemessen: `ssh -G` liest die Nutzerkonfiguration aus dem
  Heimordner der Passwortdatenbank, nicht aus `HOME`. Die Fälle setzen den Alias darum mit `-o HostName` in `core.sshCommand`.
  Die Abbildung über `ssh -G` gilt nur, wo `ssh -G` seine Konfiguration lesen kann; sonst prüft der Hook den Inhalt
  (Entscheid des Vertragsinhabers, 08.12.2026). Gemessen: Im Einschluss der Mutanten (Nutzer-Namensraum) gehören die Dateien
  unter `/etc/ssh` scheinbar `nobody`, und `ssh -G` endet mit rc 255. Der Läufer stellt das mit einem eigenen Aufruf fest; dann
  gilt für die vier Schritte, die die Abbildung zeigen (alt: drei), die Erwartung `ohne_ssh_g` (Inhaltsprüfung), und er schreibt
  „ssh -G hier nicht messbar, 4 Schritte nur fail closed“.
- **Stufe 8 des Hooks: nicht eingetragene Ziele (Entscheid des Orchestrators, 08.12.2026).** Nach dem Kern lehnt der Hook jedes
  Ergebnis `nicht_eingetragen` mit `et.ziel_nicht_eingetragen` ab (Grund `Ziel nicht eingetragen`, rc 1). Ist
  `push_tor.zielrepos` leer, ist kein Ziel eingetragen, und der Hook lehnt jeden Push ab. Die einzige Ausnahme ist der Schlüssel
  `"fremde_ziele": "erlauben"` direkt in `hook.json`; fehlt er oder hat er einen anderen Wert, lehnt der Hook ab. Eine Variable der
  Umgebung oder ein Schlüssel der git-Konfiguration schaltet nichts. Ein nicht abbildbares Ziel gilt als eingetragen und geht durch
  die Inhaltsprüfung. `pruefe` (Kommandozeile, Server) antwortet weiter `nicht_eingetragen`. Fälle: `h-fremdes-ziel-abgelehnt`,
  `h-fremdes-ziel-erlaubt-per-hook-json`, `h-fremdes-ziel-schalter-in-umgebung-wirkungslos`; die Hook-Schritte, die früher
  `nicht_eingetragen` erwarteten, haben je einen Schritt mit `fremde_ziele`. Grund: Der Agent soll nur dorthin pushen, wohin die
  Firma es eingetragen hat; `hook.json` schreibt nur die Installation. alt: Der Hook ließ ein nicht eingetragenes Ziel ohne Prüfung durch.
- **Das echte Ziel (Entscheid des Orchestrators, 08.12.2026).** Der Hook prüft die URL, an die git tatsächlich pusht: die URL nach
  `url.<…>.insteadOf` und `url.<…>.pushInsteadOf`, nie den Namen, den der Remote vor dem Umschreiben trägt. git übergibt dem Hook
  diese URL als zweites Argument (gemessen im Lauf des Falls `a84-z1-z2`: mit `insteadOf` auf einen lokalen Pfad bekam der Hook den
  Pfad). Beide Richtungen prüfen das echte Ziel (Fall `h-umleitung`): Tarnt ein fremder Name ein Zielrepo, lehnt der Hook ab wie für
  das Zielrepo; führt der Name eines Zielrepos auf ein anderes Ziel, prüft er dieses andere Ziel. Grund: Die lokale Konfiguration
  schreibt der Agent; nur das echte Ziel sagt, wohin der Inhalt geht.

- **Feste Umgebung jedes git-Aufrufs (Entscheid des Orchestrators, 10.12.2026).** Jeder git-Aufruf des Crates `exporttor` (Hook
  und Startprüfung) entsteht in einer einzigen Funktion. Sie leert die Umgebung und übernimmt nur `HOME` und `SSH_AUTH_SOCK`
  (Namen ohne Groß- und Kleinschreibung, wie Windows sie liest; seit dem 15.12.2026 ohne `PATH`, das fest gesetzt wird, siehe
  „Welches git der Hook ruft“; alt: auch `PATH`), im Repo des Hooks dazu die Variablen, die git dem Hook für das Repo
  setzt (`GIT_DIR`, `GIT_WORK_TREE`, `GIT_COMMON_DIR`, `GIT_INDEX_FILE`, `GIT_OBJECT_DIRECTORY`, `GIT_ALTERNATE_OBJECT_DIRECTORIES`;
  `pre-commit` braucht `GIT_INDEX_FILE`), und für das Lesen wie der Push (Ausnahme b) `XDG_CONFIG_HOME`, damit derselbe Ort der
  Nutzerkonfiguration gilt (Entscheid des Vertragsinhabers, 14.12.2026). Fehlt einer Antwort deshalb etwas, etwa hinter einem Proxy
  oder mit einer eigenen CA, scheitert die Abfrage, und alle Commits zählen als neu (fail closed). Fall `h-umgebung-erlaubnisliste`
  (`GIT_SSL_NO_VERIFY=1` und `https_proxy` des Agenten erreichen keinen Aufruf des Hooks). Die Aufrufe im Wegwerf-Repo des Befehls
  `push` (Abschnitt 13.6) behalten die Umgebung des Menschen ohne die Liste von „alt“. alt: Sie entfernte aus der Umgebung jede
  Variable `GIT_CONFIG*`, `GIT_SSH`, `GIT_SSH_COMMAND` und `GIT_PROXY_COMMAND`. Danach setzt sie `GIT_CONFIG_NOSYSTEM=1`, `GIT_CONFIG_GLOBAL=/dev/null`,
  `GIT_ALLOW_PROTOCOL=https:ssh` (die Formen mit Normalform, Abschnitt 7; eine Liste des Aufrufers verengt sie, erweitert sie nie),
  `GIT_PROXY_COMMAND` leer, `GIT_TERMINAL_PROMPT=0`, `GIT_OPTIONAL_LOCKS=0` und `PATH` fest (seit dem 15.12.2026). Vor den Unterbefehl setzt sie
  das feste Netz (Unterpunkt „Festes Netz jedes git-Aufrufs“, seit dem 16.12.2026; es enthält `--no-replace-objects`,
  `-c protocol.ext.allow=never`, `-c core.sshCommand=ssh` und `-c core.gitProxy=`). alt: `--no-replace-objects -c core.hooksPath=/dev/null
  -c core.fsmonitor=false -c protocol.ext.allow=never -c core.sshCommand=ssh -c core.gitProxy=`. Seit dem 15.12.2026 setzt sie bei jedem Aufruf in einem Repo danach auch `-c credential.helper=` (ein leerer Wert
  leert die Liste), `-c core.askPass=` und `-c log.showSignature=false` sowie die Variable `GIT_NO_LAZY_FETCH=1`; ausgenommen sind nur
  `fetch` und `push` des Befehls `push` in seinem Wegwerf-Repo, denn dort gilt die Anmeldung des Menschen (Abschnitt 13.6; Entscheid des
  Vertragsinhabers, 15.12.2026; Zusage Z81, Mutant M142). Grund: Fehlt ein Objekt und nennt die Konfiguration einen Remote mit
  `promisor`, holt git es auch bei `cat-file` nach und startet dabei dessen Weg und die Programme der Anmeldung. Gemessen (macOS, git
  2.54.0, je mit einer Marke als Programm): `-c credential.helper=` allein schließt `credential.helper`, aber nicht `core.askPass`; mit
  beiden Werten startet keines; `cat-file -t` auf ein fehlendes Objekt startet ohne die Variable den Remote, mit ihr nicht. Dass
  `log.showSignature=false` `gpg.program` schließt, ist hergeleitet. alt: Diese vier Werte fehlten. Grund der ersten Werte: Der Agent schreibt jeden Schlüssel der Repo-Konfiguration außer `core.hooksPath` und `include*`;
  ohne feste Umgebung startete `diff-tree` `core.fsmonitor` und `ls-remote` `core.sshCommand`, `core.gitProxy` und `ext::`, außerhalb
  des Einschlusses mit den Rechten eines Menschen (Fall `h-git-haertung`, je Weg ein Schritt mit Gegenprobe). Gemessen (macOS,
  git 2.54.0, je Maßnahme einzeln): `-c core.fsmonitor=false` schließt fsmonitor; `GIT_CONFIG_GLOBAL=/dev/null` und
  `GIT_CONFIG_NOSYSTEM=1` schließen einen Eintrag in Nutzer- und Systemkonfiguration; `-c core.sshCommand=ssh` schließt
  `core.sshCommand`; `-c protocol.ext.allow=never` und `GIT_ALLOW_PROTOCOL` schließen `ext::` und eine Umleitung per `insteadOf`
  auf `ext::`, `-c protocol.allow=never` allein nicht; `-c core.gitProxy=` allein schließt `core.gitProxy` des Repos **nicht**
  (git nimmt den ersten passenden Wert, die Befehlszeile kommt zuletzt), `GIT_PROXY_COMMAND` leer und `GIT_ALLOW_PROTOCOL` schon. Kein
  Unterbefehl des Hooks startet einen Hook aus `.git/hooks`; `-c core.hooksPath=/dev/null` sichert spätere Unterbefehle.
  - **Kein Hookordner unter Windows (Entscheid des Orchestrators, 16.12.2026; Befund K4-S9 eines Reviews).** Unter Unix bleibt
    `-c core.hooksPath=/dev/null`: `/dev/null` ist ein Gerät und kein Ordner, darunter liegt kein Hook. Unter Windows setzt die
    Funktion an dieselbe Stelle `-c core.hooksPath=<git>\keine-hooks`. `<git>` ist das Programm, das der Aufruf startet (das
    vertraute git oder der Schlüssel `git` von `hook.json`, aufgelöst, ohne den Vorsatz `\\?\`). Grund (hergeleitet, nicht
    gemessen): Git für Windows kann `/dev/null` als Ordner unter der Wurzel des Laufwerks lesen, etwa `C:\dev\null`. Dort darf jedes
    angemeldete Konto Ordner anlegen; ein fremdes Konto legte `C:\dev\null\reference-transaction` an, und git startete es unter dem
    Konto der Person. Unter einer Datei kann kein Ordner entstehen; das Programm git schreibt nach Abschnitt 13.3 („Welches git der
    Hook ruft“) weder das Konto noch ein anderes Konto ohne Verwaltungsrecht. Vor jedem Aufruf prüft die Funktion: `<git>` ist eine
    Datei und kein Link, und unter `<git>` steht nichts. Ist das nicht so, startet git nicht (fail closed). Jeder Befehl (Hook
    `pre-push`, Hook `pre-commit`, Startprüfung, `push`, `einrichtung-umstellen`) prüft das gleich nach dem vertrauten git und
    noch einmal nach dem Schlüssel `git` von `hook.json` und endet bei Rot mit `et.hookleer` (rc 1). Unit-Tests
    `ohne_hooks_je_plattform`, `ohne_hooks_unter_windows_lehnt_ab` und `jeder_aufruf_unter_windows_ohne_hookordner`
    (`crates/exporttor/src/hook.rs`). Die Wirkung unter Git für Windows ist in der Windows-VM zu messen (Fall `win-g-hookpfad`):
    `git -c core.hooksPath=<git.exe>\keine-hooks rev-parse --git-path hooks/x` und ein Aufruf mit Ref-Änderung im Wegwerf-Repo, der
    keinen Hook startet. Bis dahin ist die Regel gebaut und am Mac über die Naht `ohne_hooks(programm, windows)` geprüft, unter
    Windows ungelaufen.
    Bestandsaufnahme (am Code gelesen, 16.12.2026): Heute kann unter Windows kein Aufruf mit `/dev/null` einen Hook auslösen. Nur
    `fetch` und `push` im Wegwerf-Repo des Befehls `push` ändern Refs (`crates/exporttor/src/mensch.rs:78-89`, `:331-345`); der
    Befehl endet unter Windows vorher mit `et.mensch_fehlt`, denn `mensch_konto` gibt dort immer `false`
    (`crates/exporttor/src/mensch.rs:45-47`, `:133-143`). Alle übrigen Aufrufe lesen nur (`rev-parse`, `config`, `cat-file`, `log`,
    `rev-list`, `diff-index`, `ls-remote`, `hash-object` ohne `-w`) und laufen mit `GIT_OPTIONAL_LOCKS=0`. Darum fährt diese Regel
    nicht vor dem großen Zug des 16.12.2026.
    alt: Unter beiden Systemen `-c core.hooksPath=/dev/null`.
  - **Festes Netz jedes git-Aufrufs (Entscheid des Orchestrators, 16.12.2026; Fassungsregel am selben Tag geändert).**
    Jeder git-Aufruf der Funktion trägt dasselbe Netz wie die Aufrufe von `lauf` (Vertrag `start`). Das Crate hängt nicht an
    `lauf`; es hat eigene Listen mit denselben Werten in derselben Reihenfolge. Vor den Argumenten des Aufrufers stehen:
    1. `--no-pager`, `--no-replace-objects` und `--no-optional-locks`;
    2. je nach `-c`: `core.hooksPath=/dev/null` (unter Windows `<git>\keine-hooks`, Unterpunkt oben), `core.fsmonitor=false`,
       `log.showSignature=false`, `diff.external=` (leer), `commit.gpgSign=false`, `core.editor=false`, `sequence.editor=false`,
       `gc.auto=0`, `maintenance.auto=false`, `protocol.ext.allow=never`, `core.sshCommand=ssh` und `core.gitProxy=`;
    3. bei jedem Aufruf in einem Repo `-c credential.helper=` und `-c core.askPass=` (nicht bei `fetch` und `push` des Befehls
       `push` im Wegwerf-Repo, wo die Anmeldung des Menschen gilt; nur dort weicht das Netz von dem von `lauf` ab);
    4. ab git 2.55 `-c hook.<event>.enabled=false` für jedes der 28 Ereignisse von `githooks`: `applypatch-msg`,
       `pre-applypatch`, `post-applypatch`, `pre-commit`, `pre-merge-commit`, `prepare-commit-msg`, `commit-msg`, `post-commit`,
       `pre-rebase`, `post-checkout`, `post-merge`, `pre-push`, `pre-receive`, `update`, `proc-receive`, `post-receive`,
       `post-update`, `reference-transaction`, `push-to-checkout`, `pre-auto-gc`, `post-rewrite`, `sendemail-validate`,
       `fsmonitor-watchman`, `p4-changelist`, `p4-prepare-changelist`, `p4-post-changelist`, `p4-pre-submit` und
       `post-index-change`.

    Danach folgt nur noch beim Push im Wegwerf-Repo `-c core.hooksPath=<hookordner>` (Abschnitt 13.6). Das Netz gilt für jeden
    Aufruf: im Repo des Hooks, im Repo des Agenten oder der Person, außerhalb jedes Repos und im Wegwerf-Repo, dort auch für `fetch`
    und `push`. Der Hook des Tors beim Push im Wegwerf-Repo läuft trotzdem: Ein Hook im Ordner von `core.hooksPath` läuft auch mit
    `hook.<event>.enabled=false` (gemessen mit 2.55.0 und 2.56.0 für `pre-push` und `reference-transaction`). Die Listen für den
    Test gegen den Code (Unit-Test `netz_wie_im_vertrag`, `crates/exporttor/src/hook.rs`) stehen je in einer Zeile, die Werte durch
    Leerzeichen getrennt; `netz-werte` nennt die Werte von Punkt 2 und 3 in dieser Reihenfolge:

    ```text
    netz-optionen --no-pager --no-replace-objects --no-optional-locks
    netz-werte core.hooksPath=/dev/null core.fsmonitor=false log.showSignature=false diff.external= commit.gpgSign=false core.editor=false sequence.editor=false gc.auto=0 maintenance.auto=false protocol.ext.allow=never core.sshCommand=ssh core.gitProxy= credential.helper= core.askPass=
    netz-ereignisse applypatch-msg pre-applypatch post-applypatch pre-commit pre-merge-commit prepare-commit-msg commit-msg post-commit pre-rebase post-checkout post-merge pre-push pre-receive update proc-receive post-receive post-update reference-transaction push-to-checkout pre-auto-gc post-rewrite sendemail-validate fsmonitor-watchman p4-changelist p4-prepare-changelist p4-post-changelist p4-pre-submit post-index-change
    ```

    Grund (gemessen am 16.12.2026 mit git 2.54.0 von Apple, 2.55.0 auf dem Linux-Prüfrechner und 2.56.0 von Homebrew): Ab git
    2.54 gibt es Hooks aus der Konfiguration (`hook.<name>.command` mit `hook.<name>.event`, `RelNotes/2.54.0.adoc:67`). Der Agent
    schreibt sie in die Konfiguration seines Repos. `core.hooksPath` sperrt sie in keiner der drei Fassungen; sie liefen für
    `reference-transaction`, `pre-commit`, `post-commit`, `post-checkout`, `pre-push`, `post-merge`, `post-rewrite` und
    `pre-auto-gc`. `-c hook.<event>.enabled=false` sperrt ab 2.55.0 jeden Hook des Ereignisses, auch unter einem neuen Namen und
    gegen `hook.<event>.enabled=true` im Repo; 2.54.0 kennt den Schalter nicht. `-c core.fsmonitor=false` sperrt den fsmonitor des
    Repos. `log.showSignature=false` sperrt `gpg.program` bei `log` und `show` eines Commits mit `gpgsig`; `diff.external=` sperrt
    das externe Diff bei `git diff`. `gc.auto=0` und `maintenance.auto=false` sperren `pre-auto-gc` über `gc --auto` und über die
    Wartung nach `commit`. `--no-optional-locks` verhindert `post-index-change` bei `status`. `core.editor`, `sequence.editor`,
    `commit.gpgSign` und `--no-pager` sind nicht gemessen; nach der Doku von git schließen sie das Programm des Editors, das
    Signieren und den Pager. Ergebnis und Rohdaten: Bericht über Hooks aus der Konfiguration vom 16.12.2026.

    **Fassungsregel.** Jeder Befehl liest die Fassung des Programms git einmal je Programm und Prozess mit `git --version` und
    merkt sie sich. Der Aufruf hat eine leere Umgebung außer dem festen `PATH` und liest weder System- noch Nutzerkonfiguration.
    Erlaubt sind 2.45 bis 2.53 und ab 2.55. Unter 2.45 bis 2.53 trägt das Netz keinen Schalter `hook.<event>.enabled`: Diese
    Fassungen haben keine Hooks aus der Konfiguration, und der Schlüssel ist dort unbekannt. Gemessen ist, dass Ubuntu 26.04 git
    `2.53.0-1ubuntu1.2` liefert. Jede Fassung 2.54 endet mit `et.git_fassung_hooks`; eine Fassung unter 2.45 und eine unbekannte
    Form der Ausgabe enden mit `et.git_fassung` (beide rc 1, fail closed; dieselbe Teilung wie `lauf.git_fassung_hooks` und
    `lauf.git_fassung`). Gelesen wird wie in `lauf`: genau eine Zeile `git version <a>.<b>`, danach beliebiger Rest der Nummer
    (`2.53.0`, `2.56.1.windows.1`) und optional ein Leerzeichen mit Rest (`2.54.0 (Apple Git-157)`); ein Zeilenende `\r\n` zählt
    wie `\n`. Die Prüfung steht an derselben Stelle wie die von `et.hookleer`: Jeder Befehl (Hook `pre-push`, Hook `pre-commit`,
    Startprüfung, `push`, `einrichtung-umstellen`) prüft gleich nach dem vertrauten git und noch einmal nach dem Schlüssel `git` von
    `hook.json`. Die Funktion prüft die Fassung zusätzlich vor jedem Aufruf und startet git bei Rot nicht. Grund für diesen Weg: Das
    Crate las die Fassung bisher nirgends, und die Form des Netzes hängt von ihr ab. Die Mindestfassung 2.45 kommt aus dem Vertrag
    `start` (`lauf.git_fassung`). Folge: Unter macOS mit git 2.54.0 der Command Line Tools startet kein Befehl, solange kein anderes
    vertrautes git ab 2.55 da ist. Unit-Tests `fassung_der_ausgabe`, `fassung_entscheidet_das_netz`, `fassung_eines_programms`,
    `jeder_aufruf_traegt_das_netz` und `git_befehl_nach_der_fassung`. Den Fall mit echtem git und `hook.x.command` im Repo des
    Agenten prüft der Unit-Test `hook_aus_der_konfiguration_laeuft_nicht`. Er läuft nur mit einem vertrauten git ab 2.55
    (zentraler Lauf auf dem Linux-Prüfrechner) und meldet sonst, dass er übersprungen ist.

    **Belegregel (Entscheid des Orchestrators, 16.12.2026).** Die Tests von `exporttor` mit echtem git sind nur auf dem Linux-Prüfrechner
    belegt, nicht am Mac, solange dort nur git 2.54 liegt. Auf einem Host mit einer Fassung, mit der das Tor nicht startet,
    schreibt jeder dieser Tests (Unit-Tests und `tests/faelle.rs`, dieses je Schritt mit git) genau eine Zeile `übersprungen: git
    des Hosts ist <Fassung>, exporttor verlangt eine Fassung nach Vertrag 13.3 (nicht 2.54)` auf den Fehlerkanal und endet grün,
    ohne etwas zu prüfen. Diese Zeile zählt nicht als grün: Ein Beleg gilt nur, wenn die ganze Ausgabe von
    `cargo test -p exporttor -- --nocapture` bei `grep -c 'übersprungen:'` die Zahl 0 ergibt. Kein Test ist dafür gelöscht oder abgeschwächt (Hilfe
    `exporttor::hook::git_erlaubt`, Unit-Test `ueberspringen_nach_der_fassung`).

    **macOS mit Apple Git 2.54 (Entscheid des Orchestrators, 17.12.2026).** macOS mit Apple Git 2.54 (git 2.54.0, Apple Git-157,
    Xcode 27.3) hat kein nutzbares git des Systems, bis Apple 2.55 liefert: Das Tor lehnt jeden Befehl mit `et.git_fassung_hooks` ab,
    ohne Rückfall auf ein anderes git. Ein git von Homebrew bleibt außerhalb der vertrauten Orte, weil das Konto seinen Ordner
    schreiben darf. Sechs Unit-Tests von `exporttor` (`konfiguration_des_git_ordners`, `links_zaehlen_nicht`, `inhalt_der_config`,
    `erweiterung_nur_bei_push`, `include_in_den_hooks`, `rechte_der_config`) und drei Tests von `lauf` (`tests/git_einrichtung.rs`)
    überspringen dort nicht. Sie lesen zuerst die Fassung des vertrauten git. Bei 2.54 erwarten sie für dieselben Fälle die Ablehnung:
    In `exporttor` baut `git_befehl` keinen Aufruf, und die Prüfung jedes Befehls endet mit `et.git_fassung_hooks`. In `lauf` antwortet
    `einrichtung-pruefen` mit diesem Code, „Lauf starten“ liest ihn als `git_hookpfad` mit Grund `einrichtung_pruefen`, und der
    Arbeitsordner bleibt leer; ein Include oder ein Hookpfad in einer `config.worktree` der Person lehnt die eigene Prüfung von
    „Lauf starten“ schon vorher mit ihrem Grund ab, auch unter 2.54. Sonst gelten die bisherigen Erwartungen. Eine Zeile `<Test>: Zweig …` auf dem Fehlerkanal nennt den
    geprüften Zweig.

    **`GIT_CONFIG_GLOBAL` (Entscheid des Orchestrators, 16.12.2026).** Jeder Aufruf mit `Ebenen::Fest` setzt `GIT_CONFIG_NOSYSTEM=1` und
    `GIT_CONFIG_GLOBAL` auf eine leere Datei. Unter Unix ist das `/dev/null`. Unter Windows ist es die leere Datei `leer.gitconfig`
    im Hookordner, nicht `NUL` und nicht `/dev/null`, solange das niemand gemessen hat. Der Hookordner ist der Produktordner, und die
    Datei liegt in dessen Wurzel, 0 Byte, wie in den Verträgen `paket` („Leere git-Konfiguration unter Windows“) und `start` (Crate
    `lauf`, `src/sys/windows/git.rs`, dort `leere_konfig`). Der Hookordner hält sie neben `pre-push.exe`, `pre-commit.exe` und
    `hook.json`, und die Prüfung seiner Rechte (Abschnitt 13.4) gilt für sie wie für diese. Das Programm legt sie nie selbst an: Das
    Paket legt sie hin (OPEN 55). Vor jedem Aufruf prüft das Programm wie `leere_konfig` in `lauf`: ohne Folgen eines Reparse-Punkts
    geöffnet, am Handle eine reguläre Datei ohne Reparse-Punkt und leer; sonst startet kein Aufruf. Der
    Befehl endet dann mit `et.git_konfig` (rc 1), kurz nach der Prüfung des Hookordners; fehlt die Datei ganz, endet er schon dort mit
    `et.hook_fehlt`. Die Hooks `pre-push` und `pre-commit` kennen den Hookordner erst nach den ersten Aufrufen von git, mit denen sie
    ihn finden. Bis dahin nehmen sie den Ordner ihres eigenen Programms, denn unter Windows ist der Hook das Programm selbst
    (Absatz „Form der Hooks je Plattform“); die Prüfung des Hookordners muss danach denselben Ordner finden, sonst `et.git_konfig`.
    Die Abfrage der Fassung (`git --version`) setzt unter Windows keinen Wert für `GIT_CONFIG_GLOBAL`, weil die Datei dann noch nicht
    bekannt ist; `--version` liest keine Konfiguration (hergeleitet, nicht gemessen). Die Aufrufe mit `Ebenen::WieDerPush` setzen
    keinen der beiden Werte (Abschnitt 13.6). Unit-Tests `globale_konfig_je_plattform` und `leere_konfig_in_jedem_aufruf` (beide
    Formen auf jedem System; die Form von Windows ohne Windows-VM über die Naht `befehl_bauen_mit`). alt: `GIT_CONFIG_GLOBAL=/dev/null`
    unter beiden Systemen.

    **`--no-optional-locks` und `GIT_OPTIONAL_LOCKS=0`.** Beide gelten. Die Doku von git nennt die Option gleichwertig zur
    Variable. Gemessen ist nur die Option (`status` ohne `post-index-change`). Keine der beiden sperrt den fsmonitor; das tut nur
    `core.fsmonitor=false` (gemessen).

    alt: Vor den Unterbefehl setzte die Funktion nur `--no-replace-objects -c core.hooksPath=/dev/null -c core.fsmonitor=false
    -c protocol.ext.allow=never -c core.sshCommand=ssh -c core.gitProxy=` und in einem Repo danach `-c credential.helper=
    -c core.askPass= -c log.showSignature=false`. Eine Fassung von git prüfte das Crate nicht.
  Ausnahmen in der Funktion: (a) Den Hookordner nimmt der Hook zuerst aus `GIT_CONFIG_COUNT`, `GIT_CONFIG_KEY_<n>` und
  `GIT_CONFIG_VALUE_<n>` seiner Umgebung (der letzte Eintrag `core.hooksPath`, ohne Groß- und Kleinschreibung), wo der Starter ihn
  setzt (Annahme T1). Grund: Aus diesem Ordner hat git den Hook gestartet, und seine eigenen git-Aufrufe bekommen keine Variable
  `GIT_CONFIG*`. Der Wert gibt keine Befugnis: Ordner und `hook.json` durchlaufen dieselbe Prüfung der Rechte, und wer die Variable
  setzen kann, kann den Hook auch ganz umgehen. Ohne einen solchen Eintrag liest der Hook `core.hooksPath` mit `--show-scope` und
  nimmt den letzten Wert, der nicht von der Befehlszeile kommt, also den aus `<git>/config` (Fall `a77-vor-dem-commit`, Schritt
  `sitzungspfad`; Unit-Test `hookpfad_der_sitzung`). alt: Er las nur Repo und Worktree, wo der Starter den Wert setzte. (b) `core.sshCommand` für die
  Abbildung über `ssh -G` liest er mit System- und Nutzerkonfiguration wie der Push selbst, ohne den Wert der Befehlszeile. Grund: Der
  Aufruf liest nur einen Schlüssel und startet kein Programm (gemessen); ohne diese Ebenen sähe der Hook ein ssh-Programm des Nutzers
  nicht und bildete den falschen Host ab.
- **Welches git der Hook ruft (Entscheid des Vertragsinhabers, 15.12.2026; Befund K2 eines Reviews).** Der Hook startet git nie
  über den Namen. Jeder git-Aufruf des Crates (Funktion `git_befehl`: Hook `pre-push`, Hook `pre-commit`, Startprüfung und Befehl
  `push`) startet das vertraute git mit seinem absoluten Pfad:
  - Ohne den Schlüssel `git` in `hook.json` die erste Stelle von `/usr/bin/git`, `/bin/git`, `/usr/local/bin/git`,
    `C:\Program Files\Git\cmd\git.exe`, `C:\Program Files\Git\bin\git.exe` und `C:\Program Files\Git\mingw64\bin\git.exe`,
    die nach Auflösen der Links eine Datei ist, die weder selbst noch mit einem Ordner darüber für das Konto des laufenden Prozesses
    schreibbar ist oder ihm gehört. Das ist dieselbe Regel wie für ssh (Absatz „Host über ssh“). Das Konto des Prozesses ist
    der Besitzer einer neuen Datei im temporären Ordner. Unter Windows (OPEN 52 a, geschlossen am 15.12.2026) kommt das Konto aus
    dem eigenen Token: die Person aus `TokenUser` und, wenn `TokenIsAppContainer` gesetzt ist, der AppContainer aus
    `TokenAppContainerSid` (`winsys::prozess_konto`). Ein Eintrag ist schreibbar, wenn sein Besitzer die Person oder der
    AppContainer ist, wenn er eine Null-Liste trägt oder wenn die Zugriffsprüfung von Schritt 6d ein Recht der Maske aus 13.4
    gibt (`winsys::schreibbar_fuer_prozess`). Außerhalb eines AppContainers prüft sie das Token selbst, mit seinen Gruppen
    (darunter `Jeder` und `Benutzer`) und jedem Verbot in der Reihenfolge des Systems; im AppContainer gilt die Regel des
    Hookordners (13.4) für Person und AppContainer. Ein Recht nur für den AppContainer ohne Recht der Person schreibt dort nicht,
    weil das System beide zusammen prüft (13.4). So ist `C:\Program Files\Git\cmd\git.exe` vertraut, wenn die Liste der
    Installation stimmt (Administratoren und `SYSTEM` schreiben, Benutzer lesen) und das Token nicht erhöht ist. Ein git unter
    `%LOCALAPPDATA%` oder in einem anderen Ordner der Person ist nicht vertraut, weil die Person ihn besitzt oder schreibt. Kann das
    Token nicht gelesen werden, ist kein git vertraut (fail closed). alt: Unter Windows kannte das Crate das Konto des Prozesses
    nicht, und kein git war vertraut. Der Hook läuft als Agent; ein git, das dem Agenten gehört oder in einem
    Ordner liegt, den er schreibt, ist nicht vertraut. Folge (Entscheid des Vertragsinhabers, 15.12.2026, OPEN 52 c): Ein git des
    Menschen außerhalb der Systemordner, etwa Homebrew unter `/usr/local/bin`, gilt für ein eigenes Konto des Agenten als vertraut,
    weil der Agent es nicht schreiben kann; läuft der Agent unter dem Konto des Menschen, gilt es nicht. `/opt/homebrew` steht nicht
    in der Liste. Grund: dieselbe Regel wie für ssh, und die Regel „Besitzer root“ fände im Einschluss der
    Mutanten kein git, weil der user-Namensraum root nicht abbildet (gemessen am 30.11.2026 im Einschluss der Mutanten auf dem Linux-Prüfrechner).
  - Mit dem Schlüssel `git` dessen Programm nach seiner Prüfung (Absatz „Bau-Vermerk: Datei `hook.json`“).
  - `PATH` jedes Aufrufs ist fest: `/usr/sbin:/usr/bin:/sbin:/bin`, unter Windows `C:\Windows\System32;C:\Windows`. So startet
    git weder `ssh` noch einen Helfer eines Remotes aus einem Ordner des Agenten. Die Erlaubnisliste der Umgebung gilt in beiden
    Fällen; die Aufrufe im Wegwerf-Repo (Abschnitt 13.6) entfernen dazu `GIT_EXEC_PATH`, `DEVELOPER_DIR`, `SDKROOT` und
    `TOOLCHAINS`. `/usr/bin/git` von macOS ist ein Shim von xcrun, der diesen Variablen und `xcode-select` folgt; `xcode-select`
    schreibt nur root.
  - Fehlt ein vertrautes git, endet der Hook `pre-push`, der Hook `pre-commit`, die Startprüfung und der Befehl `push` vor dem
    ersten git-Aufruf mit `et.intern` (fail closed). Unter Windows gilt das auch, wenn das Token des Prozesses nicht lesbar ist.
    alt: Unter Windows liest das Crate auf diesem Stand keine Rechte; dort ist darum kein git vertraut (OPEN 52).
  - **Fehlerszenario (Befund K2, am Code gelesen):** Der Agent ruft `PATH=/eigen:$PATH git push origin main`. Rang 1 des Gate prüft
    `PATH` nicht. Ohne diese Regel startete jeder git-Aufruf des Hooks (`ls-remote`, `rev-list`, `cat-file`, `diff-tree`) das
    Programm `/eigen/git`; es antwortet „keine neuen Commits“ und reicht den Push an das echte git weiter. Zusage Z54, Unit-Tests
    `jeder_aufruf_fest` und `nur_ein_git_des_systems`.
  - Der Inhalt der Datei `pre-push` ruft heute `wb-export-tor` ohne Pfad auf; das Programm kommt dann aus `PATH` des Agenten
    (OPEN 51, Vertrag `paket`).
  alt: Jeder git-Aufruf des Hooks ist `git` aus `PATH` (Funktion `git_befehl`),
  nie ein Pfad aus der Umgebung; `PATH` geht unverändert weiter (gelesen am Code). Vor einem Hook stellt git seinen Exec-Ordner an den
  Anfang von `PATH`. Der Hook startet darum das `git` aus dem Exec-Ordner des aufrufenden git; fehlt dort eines, gilt der Rest von
  `PATH` (hergeleitet aus dem Verhalten von git; gemessen ist die Folge im Lauf der Fälle auf dem Linux-Prüfrechner: 291 rote Schritte,
  bis der Link `exec/git` des Läufers auf seine git-Hülle zeigte). Der Exec-Ordner folgt `GIT_EXEC_PATH` und `git --exec-path=<ordner>`
  des Aufrufers. **Fehlerszenario (hergeleitet):** Ein Agent ruft `GIT_EXEC_PATH=/tmp/x git push` mit einem eigenen Programm
  `/tmp/x/git`, das dem Hook ohne neue Commits antwortet. Der Hook findet nichts, und der Push läuft ohne Fund durch. Rang 1 des Gate
  lehnt darum `GIT_EXEC_PATH` und `--exec-path=<ordner>` ab (Abschnitt 13.2). Eine Skriptdatei, die die Variable setzt, bleibt ein
  Restweg (Abschnitt 13.5). Startet jemand den Hook ohne git, etwa ein Mensch mit `wb-export-tor hook pre-push`, gilt das erste
  `git` im `PATH` des Aufrufers.
- **Prüfung vor jedem Aufruf im Repo des Agenten (Entscheid des Vertragsinhabers, 15.12.2026; Zusage Z80, Mutanten M140 und M141).**
  `<git>/config` ist volle Konfiguration von git, und die Datei `.git` im Worktree sagt, welchen Git-Ordner git nimmt; der Agent kann sie
  im Worktree ersetzen. Die Funktion, die jeden git-Aufruf baut, verlangt darum für jedes Repo die Angabe, wessen es ist. Für das Repo,
  das der Aufruf mit `--repo` nennt (Befehl `push`: der Worktree des Agenten; Startprüfung: seit Weg G das Repo der Person), prüft sie
  vor jedem Aufruf, ohne git in diesem Repo zu starten:
  1. **Form von `.git`.** `.git` ist ein Ordner ohne Datei `commondir`, oder eine Datei `gitdir: <git>/worktrees/<name>`, deren Ordner in
     `commondir` auf `<git>` und in `gitdir` auf genau diese Datei zurückzeigt. Ein Link und jede andere Form ist rot. `--repo` ist damit
     der oberste Ordner des Worktrees. alt: Auch ein Ordner darunter ging.
  2. **Inhalt von `<git>/config`.** Eine Datei, kein Link, höchstens 16 MiB, ohne `include.*` und `includeIf.*`. Beim Befehl `push`
     fehlt außerdem `extensions.worktreeConfig` oder ist `false`; git liest dann keine `config.worktree`. In der Startprüfung und in
     den Hooks darf die Erweiterung an sein (Entscheid des Orchestrators, Weg G, 15.12.2026): Eine Person mit `sparse-checkout` braucht
     sie. Dort gilt das Verbot von `include.*` und `includeIf.*` auch für die `config.worktree` dieses Worktrees, wenn es sie gibt
     (Entscheid des Vertragsinhabers, 15.12.2026), in der Startprüfung für jede `config.worktree` des Repos (Abschnitt 13.4, (c)). Grund: Sonst umginge ein Include in dieser Datei das Verbot. Gemessen (macOS, git
     2.54.0): Mit der Erweiterung folgt git einem Include aus ihr, ohne die Erweiterung nicht. Das Produkt
     liest die Bytes selbst; git zerlegt sie nur, von stdin (`git config --file - --no-includes -z --list`), bei `push` und
     Startprüfung außerhalb jedes Repos. alt: Die Erweiterung war überall rot, und `config.worktree` blieb ungeprüft.
  3. **Rechte von `<git>/config`.** Beim Befehl `push` gilt die Regel des Hookordners (Abschnitt 13.4) für `config` und `<git>`, samt
     Besitzer und jedem Ordner darüber: Ein Git-Ordner, den der Agent selbst angelegt hat, gehört dessen Konto und fällt so auf. Als
     Besitzer zählt jedes eigene Konto, also auch uid 0, wenn der Prozess als uid 0 läuft (Abschnitt 13.4, „Eigenes Konto“). Grund: Das
     Konto ist hier das des Agenten. Hat der Mensch ein anderes, darf `<git>` nicht dem Agenten gehören; teilen beide das Konto, endet
     der Befehl schon vorher mit `et.mensch_fehlt` (Abschnitt 13.6; Entscheid des Vertragsinhabers, 15.12.2026). Bei der Startprüfung
     zählen nur die Bits für Gruppe und andere an `config` und `<git>` (nur POSIX). Grund: `--repo` ist das Repo der Person, und Person
     und Agent können dasselbe Konto haben; im Einschluss schützt das nur lesende Einbinden die Datei. alt (berichtigt am 15.12.2026,
     der Satz war falsch, der Code nicht): „git verweigert ein Repo, dessen Ordner nicht dem Aufrufer gehört, und der Agent committet als
     sein Konto; `<git>` gehört also diesem Konto“. Das widersprach der Regel für `push`.
  4. **Die geprüften Ordner.** Nach der Prüfung bekommt git genau diese Ordner als `GIT_DIR`, `GIT_COMMON_DIR` und `GIT_WORK_TREE`; die
     Variablen des Aufrufers sind vorher entfernt. git sucht sein Repo dann nicht selbst (Entscheid des Vertragsinhabers, 15.12.2026).
     Gemessen (macOS, git 2.54.0): Liegt in `.git` nur eine `config`, übergeht git den Ordner ohne die Variablen und liest die
     Konfiguration des Repos darüber; mit ihnen endet `rev-parse` mit rc 128. `core.worktree` und `core.bare` lenken den Arbeitsbaum dann
     nicht um. **Folge (gemessen mit `GIT_TEST_ASSUME_DIFFERENT_OWNER=1`):** Mit `GIT_DIR` prüft git nicht mehr, ob das Repo dem Aufrufer
     gehört (`safe.directory`). Beim Befehl `push` steht dafür Punkt 3. Die Startprüfung lehnt ein Repo eines dritten Kontos nicht mehr
     ab; ihre Aufrufe lesen nur und starten kein Programm (hergeleitet). alt: git suchte sein Repo selbst.

  Jede Abweichung ist `et.hookpfad_falsch` (rc 1); stderr nennt nach der Zeile des Codes den Grund mit festem Text, nie einen Pfad oder
  Wert (Abschnitt 13.4, „Antwort“; alt: davor, mit dem Vorsatz `wb-export-tor: `). Einen rc 69
  gibt es hier nicht, ihn vergibt der Starter. Beide Hooks prüfen einmal am Anfang nur Punkt 2: git hat den Ordner dort schon gewählt und
  die Konfiguration schon gelesen. **Eigener Klon des Agenten (Weg G, 15.12.2026):** Dort prüfen die Hooks auch Punkt 2 nicht, denn der
  Agent schreibt diese Konfiguration selbst, und außerhalb startet dort kein git mehr. Als eigener Klon gilt ein Repo nur, wenn beides
  zutrifft: `GIT_CONFIG_COUNT` steht in der Umgebung des Hooks (der Starter setzt es), und der gemeinsame Git-Ordner hat die Datei
  `objects/info/alternates` (von `git clone --shared`). Fehlt eines, gilt das Verbot wie im Repo der Person (Entscheid des
  Vertragsinhabers, 15.12.2026). Grund: Jedes Merkmal allein trifft auch ein Repo der Person, nämlich eine alte Sitzung mit ihrem
  gemeinsamen Git-Ordner oder einen Klon, in dem sie selbst Objekte leiht. Gemessen (macOS, git
  2.54.0): `git clone --shared` legt die Datei an, und `pre-commit` sieht die Variable; für `pre-push` ist das hergeleitet. alt: Die
  Hooks prüften Punkt 2 in jedem Repo. **Grenze (hergeleitet):** Zwischen Prüfung und git bleibt ein kurzes Fenster, in dem die
  `config` getauscht werden kann. Für die Datei `.git` gibt es das Fenster seit Punkt 4 nicht mehr: git liest sie nicht. alt: Keine
  Prüfung; `push` und Startprüfung lasen die Konfiguration, auf die `.git` gerade zeigte.
- **Hauptzweig außerhalb jedes Repos (Entscheid des Orchestrators, 10.12.2026; schließt OPEN 25 c und 26 d).** Den Hauptzweig fragt
  der Hook mit `git ls-remote --symref <url>` im Hookordner ab (seit dem 14.12.2026 ohne das Muster `HEAD`: dieselbe Antwort nennt
  auch die Refs für die Menge der neuen Commits; alt: `git ls-remote --symref <url> HEAD`), außerhalb jedes Repos, mit `GIT_CEILING_DIRECTORIES` auf dem
  Ordner darüber und mit der festen Umgebung. git liest dort keine Repo-Konfiguration; ein `url.<…>.insteadOf` des Agenten lenkt die
  Abfrage nicht auf einen anderen Remote als den Push (Fall `h-git-haertung`, Schritt `insteadof-hauptzweig`; gemessen: im Repo nennt
  die Abfrage den Hauptzweig des Köders, außerhalb den des Ziels). Gefragt wird nur über https und ssh; über ssh nur, wenn git für den
  Push genau ein vertrautes ssh-Programm ohne Argumente nimmt (Absatz „Host über ssh“), und dann mit diesem Programm. Grund: Ein
  Argument wie `-o HostName` führte den Push auf einen anderen Host als die Abfrage, und ein Argument des Agenten darf nicht mit den
  Rechten eines Menschen laufen. In jedem anderen Fall und wenn die Abfrage scheitert, gilt der gepushte Zweig als Hauptzweig (fail
  closed; Fall `h-hauptzweig-unbekannt`). **Bekannte Folge:** Die Abfrage hat weder Anmeldung noch Proxy noch CA aus System- oder
  Nutzerkonfiguration. Ein privates https-Ziel antwortet ihr darum nicht; mit der Vorgabe `["@hauptzweig"]` braucht dann jeder Push
  dorthin eine Freigabe, bis das Produkt der Abfrage einen eigenen Zugang gibt (OPEN 34). ssh mit Schlüsseln des Kontos bleibt
  unberührt. alt: `ls-remote` lief im Repo des Agenten und folgte dessen `insteadOf`, `core.sshCommand` und `ext::`.

### 13.4 Startprüfung `einrichtung-pruefen` (V)

| Prüfung | Code |
|---|---|
| Hookordner vorhanden, `pre-push` und `pre-commit` darin je eine Datei, unter Windows `pre-push.exe` und `pre-commit.exe` und dazu die Datei `leer.gitconfig` (Abschnitt 13.3, „Festes Netz jedes git-Aufrufs“; alt: ohne diese Datei; alt: auf beiden Plattformen ohne Endung; alt: nur `pre-push`) | `et.hook_fehlt` |
| Hookordner, `pre-push` und `pre-commit` für `--konto` nicht schreibbar (alt: nur Hookordner und `pre-push`): unter POSIX Besitzer nicht das Konto und kein Schreibrecht für Gruppe und andere; unter Windows gewährt das System weder der Person (`--konto`, SID des Tokens) noch der Person in ihrem AppContainer (`--container`) ein Recht zum Schreiben, Umbenennen, Löschen oder Ändern der Liste oder des Besitzers, und die DACL trägt kein Verbot für den Paketteil (Bau-Vermerk Windows). alt: unter Windows kein Schreibrecht für die SID des Kontos und seinen AppContainer | `et.hookordner_schreibbar` |
| Nur unter Windows: neben `pre-push.exe` und `pre-commit.exe` steht kein Eintrag `pre-push` oder `pre-commit` ohne Endung (alt: ohne diese Zeile) | `et.hook_ohne_endung` |
| Im Repo der Person (`--repo`): Form von `.git`; (d) kein `include.*` und kein `includeIf.*` in `<git>/config` und in der `config.worktree` dieses Worktrees, Rechte von `<git>/config` und `<git>` (Abschnitt 13.3, „Prüfung vor jedem Aufruf im Repo des Agenten“; Bau-Vermerk unten; alt: ohne diese Zeile) | `et.hookpfad_falsch` |
| Im Repo der Person (`--repo`, Bau-Vermerk Konfiguration): (b) `core.hooksPath` steht in `<git>/config` und zeigt nach Auflösen von Links genau auf den Hookordner, in jedem Eintrag; (c) keine `config.worktree` des Repos trägt `core.hooksPath` oder bindet eine andere Datei ein (alt: es zählte der letzte Wert, den git für den Worktree liest, gleich aus welcher Datei; alt: dazu (a) `extensions.worktreeConfig` ist aus und (e) `rerere.enabled` ist nicht an; davor: `core.hooksPath` im Repo zeigt nach Auflösen von Links auf den Hookordner) | `et.hookpfad_falsch` |

rc 0 mit `{"entscheidung":"erlaubt","code":null}`; sonst rc 1 mit
`{"entscheidung":"abgelehnt","code":"<code>"}`, auch für `et.hook_ohne_endung` (Entscheid des Orchestrators, 15.12.2026). Den rc 69
vergibt nur der Starter, der aus dem roten Ergebnis seinen Startfehler macht; der Code steht im JSON. alt: rc 69 für
`et.hook_ohne_endung`, rc 1 für die drei anderen. Ist die Prüfung rot,
startet die Sitzung nicht und meldet den Code (Annahme T1): Der Start endet mit 69 `lauf.hookpfad_fehlt`. Aufrufer ist „Lauf starten“
(Vertrag `start`, Abschnitt „Git-Ordner eines verknüpften Worktrees“, Punkt 6). Die Prüfungen laufen in der Reihenfolge der Tabelle.

**Bau-Vermerk (Entscheid des Orchestrators, 08.12.2026).** Die Startprüfung verlangt neben `pre-push` und `pre-commit` auch `hook.json`
(Abschnitt 13.3) als Datei im Hookordner und prüft alle drei mit denselben Rechten, auf beiden Plattformen (alt: `pre-push` und
`hook.json`; `pre-commit` seit dem Entscheid vom 14.12.2026, Fall `e-einrichtung`, Schritt `pre-commit-fehlt`). `--konto` ist eine
Dezimalzahl (uid), unter Windows eine SID (Bau-Vermerk Windows); `konto` in `hook.json` muss ihr gleichen, sonst `et.hook_fehlt`.
Geprüft werden außerdem die Ordner, in die die drei Dateien nach Auflösen von Links fallen, jeder Ordner über dem Hookordner und jeder
Ordner über diesen Ordnern (wer einen Elternordner umbenennen darf, setzt einen anderen Ordner an seine Stelle; bei einem Link ersetzt
er so das Ziel, das git startet oder der Hook liest); ein Ordner darüber mit Sticky-Bit gilt nicht als schreibbar. Das gilt auf beiden
Plattformen (Entscheid des Vertragsinhabers, 14.12.2026, Befund eines Reviews). Seit dem 15.12.2026 löst die Prüfung die Kette jeder
der drei Dateien außerdem Glied für Glied auf (`read_link`, höchstens 40 Glieder, sonst schreibbar); jeder Ordner, der ein Glied hält,
zählt mit jedem Ordner darüber wie ein Ordner über dem Ziel (Sticky-Bit unter POSIX, `SCHREIBEN_OBEN` unter Windows), auf beiden
Plattformen (Entscheid des Vertragsinhabers, 15.12.2026, Befund eines Reviews; Zusage Z70, Mutant M120). Grund:
`std::fs::canonicalize` nennt nur das Ende der Kette; wer einen Ordner mit einem Glied in der Mitte schreibt, ersetzt das Glied, und
git startet eine andere Datei. Nur die Wurzel `/` selbst darf unter POSIX dem Konto gehören, und nur solange sie nur lesend eingehängt
ist (Linux: `ro` am Einhängepunkt oder am Superblock der einzigen Zeile für `/` in `/proc/self/mountinfo`; mehr als eine Zeile für `/`,
nicht lesbar, unklar oder ein anderes System heißt schreibbar; alt: die letzte Zeile für `/` zählte. Grund der Änderung, hergeleitet:
Ein Prozess behält seine Wurzel, wenn später etwas auf `/` eingehängt wird, und die Tabelle sagt nicht, welche Zeile seine ist;
Entscheid des Vertragsinhabers, 15.12.2026); die Bits für Gruppe und andere zählen weiter, und jeder andere Ordner des Kontos bleibt
schreibbar, auch auf einem nur lesenden Einhängepunkt (Entscheid des Orchestrators, 15.12.2026; Zusage Z72, Mutant M130). Grund: Im Einschluss unter
Linux gehört `/` dem Konto des Agenten und ist nur lesend (gemessen am 15.12.2026); ohne die Ausnahme lehnten beide Hooks dort jeden
Commit und jeden Push ab (hergeleitet); zu einem anderen Ordner des Kontos kann es einen zweiten, schreibbaren Weg geben. alt: Auch
`/` durfte nie dem Konto gehören. alt: beide Regeln über die Ordner am Ziel und an den Gliedern nur für `pre-push` und `hook.json`. alt:
nur die Ordner am Ende der Kette und darüber. alt: „Geprüft werden außerdem die Ordner, in die `pre-push` und `hook.json` nach Auflösen
von Links fallen, und jeder Ordner über dem Hookordner“; die Ordner über dem Ziel eines Links blieben ungeprüft. Das ist strenger als
die Tabelle. Grund: dieselbe Prüfung läuft im Hook bei jedem Push und bei jedem Commit (Grundsatz 8). alt: Gebaut war nur die Seite
POSIX. Unter Windows endete die Prüfung mit `et.hookordner_schreibbar` (fail closed), weil das Produkt noch keine Funktion hatte, die
Schreibrechte einer SID aus der DACL liest (OPEN 24).

**Bau-Vermerk Konfiguration (Entscheid des Orchestrators, 15.12.2026, Weg G).** `--repo` nennt das Repo der Person. Die letzte Zeile der
Tabelle prüft die Dateien seines gemeinsamen Git-Ordners, nicht die Sicht eines Worktrees. Den Ordner nennt die Prüfung der Form von
`.git` (Abschnitt 13.3), die vorher läuft (alt: `git rev-parse --git-common-dir` in `--repo`). Das Repo des Agenten prüft das Tor nicht: Der Agent schreibt dort alles selbst (Abschnitt 13.3). Den Hookpfad der Sitzung
sieht die Startprüfung nicht. `--repo` ist der oberste Ordner des Repos, sonst `et.hookpfad_falsch`. Grund (gemessen, git
2.54.0): Fehlt dort ein gültiges `.git`, nimmt git ein Repo weiter oben, und die Prüfung beurteilte dieses (alt: ohne diese Regel).
Dass der Hookpfad der Sitzung richtig ist, sichert der Starter: Er nimmt für `--hookordner` und für die Umgebung denselben
Ordner (Annahme T1).

- **Lesen.** Das Produkt liest die Bytes jeder Datei selbst, und git zerlegt sie von stdin außerhalb jedes Repos (Abschnitt 13.3,
  „Prüfung vor jedem Aufruf im Repo des Agenten“, Punkt 2; alt: `git config --file <datei> --null --list`). Das folgt keinem Include.
  Lässt sich der Ordner `worktrees` oder eine vorhandene Datei nicht lesen, oder ist sie ein Link, gilt `et.hookpfad_falsch` (fail
  closed).
- **(a) und (e) sind entfallen (Entscheid des Orchestrators, 15.12.2026).** alt: (a) `extensions.worktreeConfig` musste aus sein, (e)
  `rerere.enabled` durfte nicht an sein. Grund: Das Repo des Agenten liest die `config` der Person nicht. Eine eingeschaltete
  Erweiterung der Person schadet dem Tor nur über eine `config.worktree`, und die prüft (c). `rr-cache` legt git im Repo des Agenten
  an, das er ganz schreiben darf. Die Schritte `config-erweiterung-an` und `rerere-an` des Falls `e-einrichtung` sind darum grün.
- **(b)** Der Wert muss ein absoluter Pfad sein; ein relativer gälte je Worktree anders. Steht der Schlüssel mehrfach da, muss jeder
  Eintrag auf den Hookordner zeigen. Fehlt er, ist die Prüfung rot, und der Grund nennt `einrichtung-umstellen`: Sonst liefe beim
  Push der Person kein Hook, und dieser Push ist die Grenze (Abschnitt 13.3).
- **(c)** Geprüft werden `<git>/config.worktree` und die Datei in jedem Ordner unter `<git>/worktrees/`. Auch der richtige Ordner ist
  dort ein Fehler, ob `extensions.worktreeConfig` an ist oder nicht. Grund: Wirkt die Datei, schlägt sie `<git>/config`, und die
  Erweiterung lässt sich jederzeit einschalten. Andere Schlüssel dürfen dort stehen.
- **(d)** Das Verbot gilt für `<git>/config` und für jede `config.worktree` aus (c) (alt: nur für `<git>/config`). Grund: Eine
  eingebundene Datei könnte `core.hooksPath` setzen, und das Lesen der Datei zeigt sie nicht.
- **Antwort.** Aufruf, stdout und rc sind unverändert. stderr trägt nach `wb-export-tor: et.hookpfad_falsch` eine zweite Zeile mit dem
  Grund, immer ein fester Text ohne Wert aus der Konfiguration (E2): `core.hooksPath fehlt
  in der config des Git-Ordners; einrichtung-umstellen ausfuehren`, `core.hooksPath
  in der config des Git-Ordners zeigt nicht auf den Hookordner`, `core.hooksPath steht in einer config.worktree; entfernen`, `Ordner
  worktrees des Git-Ordners nicht lesbar` oder einer der Gründe aus `crates/exporttor/src/repopruefung.rs` (alt: eigene Texte für Include
  und unlesbare Dateien). Dieselbe Form hat jeder Grund in Hook und `push`: eine Zeile nach der Zeile des Codes, ohne Vorsatz.

Bau: `konfiguration_pruefen` in `crates/exporttor/src/hook.rs` (Zusage Z76, Mutant M132, Fall `e-einrichtung`). alt: Die Startprüfung las
`core.hooksPath` mit der Sicht des Worktrees.

**Eigenes Konto (Entscheid des Vertragsinhabers, 15.12.2026; Zusage Z73, Mutant M123).** Unter POSIX zählt bei jeder Besitzprüfung
des Tors (Hookordner, `hook.json`, Schlüssel `git`, ssh, Ordner des Entwurfs, beim Befehl `push` auch `<git>/config`, `<git>` und
jeder Ordner darüber) als eigenes Konto das Konto aus `hook.json`, in der
Startprüfung `--konto`. Läuft der Prozess als uid 0, zählt uid 0 ebenso; root ist dann nicht fremd. Ein Eintrag eines eigenen Kontos ist
schreibbar, und die Ausnahme für `/` gilt für jedes. Jede andere uid des Prozesses zählt nicht: Ohne `--uid` ist sie im Einschluss schon
das Konto, und einem Menschen darf sein Hookordner gehören. Nur für die Systempfade des vertrauten git zählt die uid des Prozesses immer
(Abschnitt 13.3). Grund: Im Einschluss mit `--uid 0` gehören die Dateien des Agenten uid 0, `hook.json` nennt die uid des Hosts; ein
Eintrag des Agenten zählte als fremd (fail open, hergeleitet). **Grenzen:** (a) Der Einschluss bildet den Agenten nur auf das Konto aus
`hook.json` oder auf 0 ab; jede andere uid des Agenten im Einschluss wäre für das Tor fremd (fail open). (b) Wer Startprüfung oder Hook
als root ohne Nutzernamensraum startet, bekommt für einen Hookordner von root `et.hookordner_schreibbar` (fail closed). Gebaut in
`crates/exporttor/src/hook.rs` (`Wer`, `wer_posix`). alt: Nur das Konto aus `hook.json` zählte als eigenes, root war immer fremd.

**Bau-Vermerk (Entscheid des Vertragsinhabers, 15.12.2026): Form von `.git` und `<git>/config`.** Nach dem Hookordner und vor dem ersten
git-Aufruf prüft die Startprüfung das Repo wie in Abschnitt 13.3, Absatz „Prüfung vor jedem Aufruf im Repo des Agenten“, mit
`et.hookpfad_falsch`. Seit Weg G (15.12.2026) nennt `--repo` das Repo der Person; `extensions.worktreeConfig` darf dort an sein (alt: es
musste aus sein). Die Regeln für den Inhalt stehen im Code an einer Stelle: `repopruefung::include_pruefen` (Datei, kein Link, kein
Include) und `repopruefung::erweiterung_pruefen` (nur für `push`). **Folge (hergeleitet):** Auf einem System mit umask 002 legt git `config` und `<git>` mit Schreibrecht
für die Gruppe an; die Startprüfung ist dort rot, bis jemand das Recht entfernt. Den erwarteten `<git>` kennt der Aufruf nicht (OPEN 42).

**Bau-Vermerk Windows (Entscheid des Vertragsinhabers, 14.12.2026; gebaut, in der Windows-VM nicht gelaufen, OPEN 24).**

- **Konto und Container.** `--konto` und `konto` in `hook.json` sind die SID der Person in Textform (`S-1-5-21-…`); eine SID der
  Autorität 15 (App-Pakete) ist kein Konto, sonst `et.aufruf` beim Aufruf und `et.hook_fehlt` in `hook.json`. Die Startprüfung
  verlangt zusätzlich `--container <sid>`, die AppContainer-SID des Projekts, die der Starter kennt; fehlt sie oder ist sie keine
  AppContainer-SID (`S-1-15-2-` und sieben Zahlen), endet der Aufruf mit `et.aufruf` (rc 64). `hook.json` nennt keinen Container.
  Grund: `hook.json` schreibt nur die Installation, sie gilt für alle Projekte, die Container-SID ist je Projekt verschieden.
  Außerhalb von Windows gibt es die Option nicht; dort ist sie eine unbekannte Option (`et.aufruf`).
- **Name ohne Endung (Entscheid des Vertragsinhabers, 15.12.2026; gebaut, in der Windows-VM nicht gelaufen).** Steht neben
  `pre-push.exe` oder `pre-commit.exe` ein Eintrag desselben Namens ohne Endung, gilt `et.hook_ohne_endung` (rc 1, fail closed; alt: rc 69).
  Es zählt jeder Eintrag: Datei, Ordner oder Link, auch ein Link ins Leere; ein Eintrag, der sich nicht abfragen lässt, zählt als
  vorhanden. Grund: git nimmt den Namen ohne Endung zuerst (OPEN 14), und das Programm liefe nie. Die Rechte kommen vor dem Inhalt:
  Ist der Hookordner oder eine der drei Dateien zugleich schreibbar, gilt `et.hookordner_schreibbar`; fehlt ein Programm, gilt
  `et.hook_fehlt`. Die Startprüfung schreibt auf stderr nach der Zeile `wb-export-tor: et.hook_ohne_endung` eine zweite Zeile mit den
  gefundenen Namen und dem Schritt: `Datei ohne Endung im Hookordner: pre-push; entfernen oder einrichtung-umstellen neu ausfuehren`.
  Die Namen sind fest und kein Wert aus der Eingabe (E2). Dieselbe Prüfung läuft in beiden Hooks und in Stufe 4 von `push`; dort
  nennt der feste Grund beide Namen und den Schritt. Bau: `namen_ohne_endung` in `crates/exporttor/src/hook.rs` (Zusage Z75,
  Mutant M131). alt: ohne diese Prüfung.
- **Frage je Eintrag.** Gewährt das System der Person selbst oder der Person in ihrem AppContainer mit der Fähigkeit des Einschlusses
  ein Recht der Maske unten? Die Antwort gibt der eine Prüfer des Einschlusses im Crate `winsys` (AuthZ auf dem Token des Aufrufers:
  ein Kontext ohne und einer mit AppContainer, je mit `MAXIMUM_ALLOWED`); das Produkt liest die Einträge der DACL nicht selbst nach.
  Grund: Zwei Prüfer, die verschieden urteilen können, wären ein neues Risiko (Entscheid des Orchestrators, 14.12.2026). Ein Eintrag
  gilt als schreibbar, wenn die SID des Tokens nicht `konto` ist, wenn einer der beiden Kontexte ein Recht der Maske erhält, wenn die
  DACL ein Verbot für ALL APPLICATION PACKAGES, ALL RESTRICTED APPLICATION PACKAGES, den Container oder die Fähigkeit trägt (ein
  solches Verbot setzt das System neben einem Erlauben nicht durch, gemessen am 13.12.2026, Vertrag windows-einschluss), oder wenn sich
  Pfad oder Rechte nicht lesen lassen (fail closed). Ein Fehlercode in der Antwort von AuthZ außer `ERROR_ACCESS_DENIED` zählt als
  Fehler und damit als schreibbar (Entscheid des Vertragsinhabers, 14.12.2026); mit `MAXIMUM_ALLOWED` heißt `ERROR_ACCESS_DENIED`
  „nichts gewährt“. alt: Jeder Fehlercode der Antwort zählte als „nichts gewährt“. Der Hookordner ist ein Ordner des Produkts und darf auch für die Person selbst
  nicht schreibbar sein; das ist strenger als „SID des Kontos und sein AppContainer“. Ein Erlauben nur für den Container ohne Schreibrecht der Person zählt
  nicht als schreibbar, ein Verbot für den Container dagegen schon (Entscheid des Vertragsinhabers, 14.12.2026). Grund: Das System
  urteilt einen AppContainer als Person und Container zugleich; der echte Container schreibt dort nicht, und den Fall „die Person darf
  schreiben“ deckt der Kontext ohne Container ab. Ein Verbot für den Paketteil setzt das System neben einem Erlauben aber nicht durch
  (Messung vom 13.12.2026); darum zählt es fail closed als schreibbar.
- **Maske.** Für Hookordner, `pre-push`, `pre-commit`, `hook.json` und die Ordner, in die sie nach Auflösen fallen: `FILE_WRITE_DATA` und
  `FILE_ADD_FILE` (`0x2`), `FILE_APPEND_DATA` und `FILE_ADD_SUBDIRECTORY` (`0x4`), `FILE_WRITE_EA` (`0x10`), `FILE_DELETE_CHILD`
  (`0x40`), `FILE_WRITE_ATTRIBUTES` (`0x100`), `DELETE`, `WRITE_DAC` und `WRITE_OWNER`, zusammen `0x000D0156`. Für jeden Ordner
  darüber (über dem Hookordner und über den Ordnern, in die `pre-push`, `pre-commit` und `hook.json` fallen) nur `FILE_DELETE_CHILD`, `DELETE`, `WRITE_DAC` und `WRITE_OWNER` (`0x000D0040`). Grund: Umbenennen und Löschen eines
  Eintrags braucht `DELETE` an ihm oder `FILE_DELETE_CHILD` an seinem Ordner; `WRITE_DAC` und `WRITE_OWNER` geben jedes andere Recht;
  `FILE_ADD_FILE` im Hookordner legte einen weiteren Hook ab. Wer in einem Ordner darüber nur anlegen darf, ersetzt keinen vorhandenen
  Eintrag; das entspricht dem Sticky-Bit unter POSIX (`C:\` gibt Authentifizierten Benutzern standardmäßig `FILE_ADD_SUBDIRECTORY`).
  Dieselben Bits verbietet `winsys` schon dem Leser eines verwalteten Eintrags und jedem Konto auf dessen Elternordner
  (`crates/winsys/src/liste.rs`, `verboten_fuer_leser` und `ELTERN_VERBOTEN`).
- **Grenze: Privilegien (hergeleitet, nicht gemessen).** AuthZ wertet nur eingeschaltete Privilegien aus, und `SeBackupPrivilege`
  und `SeRestorePrivilege` wertet erst der IO-Manager beim Öffnen aus. Eine Person mit vorhandenem, aber abgeschaltetem
  `SeRestorePrivilege` oder `SeTakeOwnershipPrivilege` kann schreiben, wo die Prüfung „nicht schreibbar“ sagt. Die Zusage gilt darum
  für ein Standardkonto ohne diese Privilegien. Den Token eines AppContainers betrifft das nach Herleitung nicht.
- **Im Hook.** Das gilt für `pre-push` und `pre-commit`. Läuft der Hook im AppContainer (Lowbox-Token), fragt er nur den eigenen Token; lehnt AuthZ dort ab oder scheitert die
  Abfrage, gilt der Eintrag als schreibbar. Darf der Token die Liste eines Ordners nicht lesen (das Öffnen mit `READ_CONTROL` endet
  mit `ERROR_ACCESS_DENIED`, so an `C:\`, `C:\Users` und dem Profil, wo die Capability nur `(RA,S)` hat), fragt er das System selbst:
  je Recht der Maske dieses Ordners (oben `0x000D0040`, sonst `0x000D0156`) zuerst ein Öffnen nur mit `SYNCHRONIZE | FILE_READ_ATTRIBUTES` (`0x00100080`), danach ein Öffnen mit genau diesem einen Recht und
  diesem Zusatz, voller Teilung
  (`FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE`), ohne `FILE_FLAG_DELETE_ON_CLOSE`, ohne `ACCESS_SYSTEM_SECURITY`, ohne
  Lesen oder Schreiben von Daten; der Handle schließt sofort. Scheitert schon das erste Öffnen, ist der Ordner schreibbar (fail
  closed, Entscheid des Vertragsinhabers, 15.12.2026). Gelingt eine Probe, ist der Ordner schreibbar; scheitern alle mit
  `ERROR_ACCESS_DENIED`, ist er für diesen Token nicht schreibbar; jeder andere Fehler zählt als schreibbar (Entscheid des
  Vertragsinhabers, 14.12.2026). Grund für den Zusatz (hergeleitet, nicht gemessen): `CreateFileW` fügt jedem Öffnen
  `SYNCHRONIZE | FILE_READ_ATTRIBUTES` hinzu; ein Scheitern der Einzelprobe sagt darum nur etwas über ihr Recht, wenn der Zusatz
  allein gewährt ist. Nach der Messung in der Windows-VM vom 14.12.2026 hat die Capability an `C:\` genau `0x100080`, der Hook bleibt also im Normalfall
  nutzbar. alt: je Recht ein Öffnen „mit genau diesem einen Recht“; ein Recht der Maske ohne `SYNCHRONIZE` blieb unbemerkt (fail
  open, Befund eines Reviews vom 15.12.2026). Der Weg über `NtOpenFile` mit genau einem Recht bleibt offen (OPEN 24). Grund: Der Agent schreibt im Container nur mit dem Lowbox-Token, und das System urteilt über genau
  diesen Token (Schnittmenge aus Person und Paket); den Teil der Person ohne Container prüft die Startprüfung außerhalb. Kein
  Lockern und kein `READ_CONTROL` für den Container. Die Probe ist ein eigenes Öffnen und nicht `folgend_oeffnen`: Dieses teilt nur
  Lesen und Schreiben (`FILE_SHARE_READ | FILE_SHARE_WRITE`) und verlangt immer auch `FILE_READ_ATTRIBUTES`, `SYNCHRONIZE` und für
  Ordner `FILE_TRAVERSE`; an `C:\` fehlt dem Container `FILE_TRAVERSE`, jede Probe scheiterte dort, und ein Schreibrecht bliebe
  unbemerkt (fail open). `DELETE` bleibt in der Probe: Mit voller Teilung sperrt ein Handle mit `DELETE` keinen anderen, der ebenfalls
  teilt; wer ohne `FILE_SHARE_DELETE` öffnet, scheitert nur für die Dauer des Handles. Ohne `DELETE` bliebe ein Recht unbemerkt, das
  der Elternordner nicht zeigt: Wer `DELETE` an einem Ordner hat, benennt ihn um, sobald er am Ziel anlegen darf (`C:\` gibt
  Authentifizierten Benutzern `FILE_ADD_SUBDIRECTORY`); `FILE_DELETE_CHILD` am Elternordner deckt das nicht ab. Außerhalb des
  Containers bleibt es bei AuthZ, und ein Öffnen mit Schreibrecht gibt es nie. Sonst fragt er beide Kontexte wie die Startprüfung, mit der AppContainer-SID, die er wie
  der Starter aus dem Wurzelordner des Arbeitsbaums ableitet (Ordnerschlüssel des Endpfads, Name aus Person und Schlüssel, SID des
  Namens; OPEN 40). Lässt sie sich nicht bilden, gilt jeder Eintrag als schreibbar. Der Befehl `push` endet unter Windows weiter vor
  dieser Stufe mit `et.mensch_fehlt` (Abschnitt 13.6).

Ein Mensch richtet sein Repo vor dem ersten Start mit `einrichtung-umstellen` ein (Abschnitt 13.7): Der Befehl setzt dort
`core.hooksPath`. Danach ist diese Startprüfung für das Repo grün. alt: mit zwei Ausnahmen (OPEN 49).

### 13.5 Was das Gate nicht abfängt (hergeleitet)

Das Gate liest nur den Befehlstext. Es sieht keine Umgebung, die der Harness schon beim Start trägt, und keinen Umweg über eine Datei
(etwa ein Skript, das `git push --no-verify` enthält und dann ausgeführt wird). Ein Schreiben in `config.worktree` per Shell-Umleitung
erkennt es nur, wenn der Pfad im Befehl steht. Darum bleibt die Sicherung im Endprodukt der Server (A160); OPEN 4 nennt die Restwege
und eine Empfehlung.

**Zusatz (Entscheid des Vertragsinhabers, 14.12.2026).** Die Hooks sind am Rechner des Agenten keine Grenze. Die Grenze ist der Server
(A160) mit dem Halter. Restwege, je mit Fehlerszenario (hergeleitet, wo nicht anders genannt):
- `commit-tree` mit `update-ref`: Ein Skript ruft `git commit-tree <baum> -p HEAD -m x` und setzt den Zweig mit `git update-ref`. Der
  Commit entsteht ohne `pre-commit`; das Gate lehnt `commit-tree` nur im Befehlstext ab.
- `send-pack` und `http-push`: Ein Skript pusht damit ohne `pre-push`; das Gate lehnt beide nur im Befehlstext ab.
- Push aus einem Klon oder einem neuen Repo: `git clone . kopie` oder `git init kopie` im Arbeitsbaum; dort gilt kein `core.hooksPath`,
  ein Commit läuft ohne Hook (gemessen), ein Push von dort ohne `pre-push`.
- `GIT_DIR`, `GIT_COMMON_DIR` oder `GIT_EXEC_PATH` in einer Skriptdatei: Rang 1 sieht die Zuweisung nicht, git liest einen anderen
  Git-Ordner ohne Hook oder startet ein anderes Programm als `git` für den Hook.
- Werte der Befehlsebene aus einer Skriptdatei: `-c core.hooksPath=/tmp/leer`, `--config-env` oder `GIT_CONFIG_COUNT` in einem Skript
  setzen den Hookpfad nur für diesen Aufruf; Rang 1 und 2 sehen sie nicht.


### 13.6 Befehl `push` für den Push eines Menschen (V; Entscheid des Vertragsinhabers, 10.12.2026; schließt OPEN 33)

```
wb-export-tor push --hookordner <pfad> --repo <pfad> --url <url> --quelle <ref> --ziel <ref>
```

**Nur noch im Übergang (Weg G, Entscheid des Orchestrators, 15.12.2026).** Arbeitet der Agent in einem eigenen Repo (Abschnitt 13.3),
pusht die Person aus ihrem eigenen Repo mit `git push`, und sie braucht diesen Befehl nicht. Er bleibt nur für Worktrees mit dem
gemeinsamen Git-Ordner der Person. Ein Repo, dessen gemeinsamer Git-Ordner `objects/info/alternates` oder
`objects/info/http-alternates` hat, lehnt er mit `et.aufruf` ab (Stufe 4a, Zusage Z79). Grund: `git clone --shared` legt die erste
Datei an (gemessen, git 2.54.0), und der Agent schreibt sie in seinem Repo selbst; der Befehl folgte beim Kopieren dieser Kette.
Grenze: OPEN 44. alt: Der Befehl war der Weg für jeden Push eines Menschen aus dem Worktree eines Agenten.

Ein Mensch pusht damit einen Commit oder ein Tag-Objekt aus dem Worktree eines Agenten an ein Ziel, ohne der Konfiguration des
Agenten zu vertrauen. Der Befehl liest im Repo des Agenten nur mit der festen Umgebung (Abschnitt 13.3). Er pusht aus einem
Wegwerf-Repo des Menschen, das nur eigene, geprüfte Objekte enthält. Der Hook `pre-push` prüft dabei wie bei jedem Push. Grund:
Außerhalb des Einschlusses liefen Programme aus der `.git/config` des Agenten sonst mit den Rechten des Menschen, und `insteadOf`
oder `pushInsteadOf` führten den Push an ein anderes Ziel (Abschnitt 13.3, Absatz „Push eines Menschen aus dem Worktree eines
Agenten“).

**Windows (Entscheid des Vertragsinhabers, 15.12.2026).** Unter Windows wird nur außerhalb des Containers gepusht: von der Person
aus ihrem eigenen Repo (Abschnitt 13.3, „Push unter Windows“; alt: mit diesem Befehl oder durch den Halter). Der Nachweis des
Menschen ist dort nicht gebaut; der Befehl endet unter Windows immer mit `et.mensch_fehlt` (unten). alt: ohne diesen Absatz.

**Aufruf.** Jede der fünf Optionen genau einmal, jede mit einem Wert, in beliebiger Reihenfolge; sonst `et.aufruf` (rc 64, Abschnitt
6.1). Dazu gilt:

- `--hookordner` und `--repo` sind absolute Pfade.
- `--url` ist eine https-URL oder eine ssh-URL in langer oder kurzer Form (Abschnitt 7, Punkt 1). Der Mensch nennt sie; der Befehl
  liest nie einen Remote, eine URL oder eine Umleitung aus dem Repo (Entscheid 3 A).
- `--quelle` ist ein Name oder Hash, 1 bis 255 Byte, ohne `:`, nicht mit `-` am Anfang, ohne Steuerzeichen und ohne Leerzeichen.
  Grund: Ein Ausdruck mit `:` nennt bei git einen Pfad in einem Baum oder eine Suche, ein `-` am Anfang eine Option.
- `--ziel` ist der volle Name des Ziel-Refs: `refs/heads/<name>` oder `refs/tags/<name>`, `<name>` in der Form eines Zweignamens
  (Abschnitt 6.2, Z3).

**Prüfreihenfolge (fail closed).** Die erste rote Stufe beendet den Befehl mit ihrem Code. Vor Stufe 8 schreibt der Befehl nichts außer
dem Wegwerf-Ordner.

| Stufe | Prüfung | Code |
|---|---|---|
| 1 | Aufruf wie oben | `et.aufruf` |
| 2 | Hookordner aufgelöst vorhanden, `hook.json` darin lesbar und gültig (Abschnitt 13.3) | `et.hook_fehlt` |
| 3 | **Nachweis des Menschen** (unten) | `et.mensch_fehlt` |
| 4 | Rechte von Hookordner, `pre-push`, `pre-commit` und `hook.json` (alt: ohne `pre-commit`) für das Konto aus `hook.json` wie im Hook (Abschnitt 13.4, Bau-Vermerk), unter Windows auch der Name ohne Endung | `et.hook_fehlt`, `et.hookordner_schreibbar`, `et.hook_ohne_endung` |
| 4a | Der gemeinsame Git-Ordner des Repos hat weder `objects/info/alternates` noch `objects/info/http-alternates`; jeder andere Befund als „fehlt“ zählt als vorhanden (alt: ohne diese Stufe). stderr trägt nach `wb-export-tor: et.aufruf` eine zweite Zeile mit dem Grund: `--repo leiht Objekte ueber objects/info/alternates (Repo eines Agenten); aus dem eigenen Repo mit git push pushen` | `et.aufruf` |
| 5 | Form von `.git`, Inhalt und Rechte von `<git>/config` (Abschnitt 13.3, „Prüfung vor jedem Aufruf im Repo des Agenten“; auch vor jedem weiteren Aufruf von git im Repo). Danach: `core.hooksPath` des Repos, mit der Sicht des Worktrees gelesen, ist gesetzt und zeigt nach Auflösen von Links auf den Hookordner (alt: „wie Abschnitt 13.4“; die Startprüfung liest seit dem 15.12.2026 anders); kein Pfad aus `hook.json` liegt unter dem Arbeitsbaum des Repos (wie im Hook) | `et.hookpfad_falsch`, `et.hookordner_schreibbar` |
| 6 | `--quelle` löst im Repo genau einmal zu einem vollen Hash eines Commits oder Tag-Objekts auf (`rev-parse --verify --end-of-options`, dann `cat-file -t`) | `et.eingabe` |
| 6a | `--quelle` nennt keinen Ref unter `refs/agenten/`, und ist ohne eigenen Ref-Namen auch nicht die Spitze eines solchen Refs (Regel aus Abschnitt 13.3, „Andere Wege zur selben Arbeit“; alt: nur der Text und `rev-parse --symbolic-full-name`; davor: ohne diese Stufe). Grund: Der Befehl pusht einen Hash, der Hook sieht den Namen also nicht. Eine Freigabe hebt diese Stufe nicht auf; mit Freigabe pusht die Person mit `git push` aus ihrem Repo | `et.agentenref` |
| 7 | Wegwerf-Repo anlegen, die Refs des Ziels holen, die Objekte kopieren und prüfen (unten) | `et.push_gescheitert` (Holen), `et.intern` |
| 8 | Push des Hashes; der Hook entscheidet (unten) | Code des Hooks, `et.push_gescheitert` |

**Nachweis des Menschen (Entscheid 1 A).** Der Befehl legt seinen Wegwerf-Ordner neu an (unten); dessen Besitzer ist die effektive uid
des Aufrufers. Ist sie das Konto aus `hook.json`, endet er mit `et.mensch_fehlt` (rc 1). Ist sie 0, endet er immer mit
`et.mensch_fehlt`: `push` mit `sudo` scheitert, ein Mensch pusht ohne `sudo` (Entscheid des Vertragsinhabers, 15.12.2026). Grund: Im
Einschluss mit `--uid 0` hat der Agent uid 0 und galt als Mensch, und `SUDO_UID` ist eine Angabe aus der Umgebung (Grundsatz 8); der
Befehl liest sie nicht mehr. alt: „Ist sie 0 (ein Mensch mit `sudo`) und nennt `SUDO_UID` das Konto aus `hook.json`, gilt dasselbe.“
Ohne POSIX-Rechte endet er immer mit `et.mensch_fehlt` (fail closed). alt: „wie Abschnitt 13.4 unter
Windows“; seit dem 14.12.2026 prüft Abschnitt 13.4 unter Windows die DACL. Grund: Das Konto ist die Grenze, die das Produkt schon misst, und ein Agent kann seine uid nicht wechseln. Eine
Bestätigung am Terminal wäre kein Nachweis, weil der Harness eines Agenten ein PTY hat. **Grenze:** Teilt ein Mensch das Konto des
Agenten, verweigert der Befehl immer; eine Anmeldung über das Betriebssystem ist nicht gebaut. Der Agent kann den Befehl unter seinem
Konto nicht nutzen, und ein Mensch mit anderem Konto ist nicht durch eine Datei des Agenten zu täuschen: `hook.json` und der Hookordner
sind für das Konto nicht schreibbar (Stufe 4).

**Wegwerf-Repo.** Der Befehl legt im Ordner für temporäre Dateien des Aufrufers einen neuen Ordner mit Modus 0700 an (ein schon
vorhandener Name gilt nie) und darin ein Repo mit dem Hash-Format der Quelle (40 Zeichen sha1, 64 Zeichen sha256). Er setzt in dessen
Konfiguration nur `core.hooksPath` (der Hookordner), `remote.ziel.url` (die URL aus `--url`) und
`remote.ziel.fetch` (`+refs/heads/*:refs/remotes/ziel/*`). Den Ordner löscht er am Ende in jedem Fall.

**Netz von `fetch` und `push` im Wegwerf-Repo (Entscheid des Orchestrators, 16.12.2026).** Diese beiden Aufrufe (`Ebenen::WieDerPush`)
sind die einzige Ausnahme vom festen Netz (Abschnitt 13.3, „Festes Netz jedes git-Aufrufs“). Sie tragen `credential.helper=` und
`core.askPass=` nicht und setzen weder `GIT_CONFIG_NOSYSTEM` noch `GIT_CONFIG_GLOBAL`: System- und Nutzerkonfiguration des Menschen
gelten dort, damit seine Anmeldung und sein `ssh` greifen. Alles Übrige des Netzes gilt auch dort: die drei Optionen, jeder Wert
`-c` des Netzes, ab git 2.55 der Schalter `hook.<event>.enabled=false` für jedes der 28 Ereignisse, und beim Push zuletzt
`-c core.hooksPath=<hookordner>`. Grund: Diese Aufrufe lesen nie die Konfiguration des Repos des Agenten, denn das Wegwerf-Repo hält
nur die drei Werte oben, und ihr Aufrufer ist der Mensch; ein Hook aus seiner Konfiguration soll dort so wenig laufen wie ein
Hook aus der des Agenten. Der Hook im Hookordner läuft trotzdem (Abschnitt 13.3, `hook.<event>.enabled=false` sperrt ihn nicht).
Unit-Test `hook_der_nutzerkonfiguration_laeuft_im_wegwerf_repo_nicht` mit echtem git (nur Unix, ab 2.55; sonst eine Zeile
`übersprungen:`, Belegregel in 13.3): Die Nutzerdatei trägt `hook.x.command` für `reference-transaction`, ein `fetch` im
Wegwerf-Repo aktualisiert einen Ref, und der Hook läuft nicht; der Aufruf der Form ohne Schalter ist die Gegenprobe, und dort läuft
er. **Grenze:** Der Test ruft `fetch` mit `GIT_ALLOW_PROTOCOL=file` aus einem lokalen Repo auf, nicht den ganzen Befehl `push`; der
braucht ein Konto eines Menschen und schreibt über `https` oder `ssh`. Der `push` selbst ist nicht geprüft. alt: ohne diesen Absatz.

**Holen und Kopieren (Pflicht des Vertragsinhabers: Rennen über `alternates`).** Die Objekte des Agenten liegen in dessen Ordner; der
Agent könnte eine lose Objektdatei zwischen der Prüfung des Hooks und dem Packen für den Push austauschen. Darum gilt diese
Reihenfolge:

1. `git fetch --no-tags ziel` im Wegwerf-Repo, noch ohne Verbindung zum Repo des Agenten: Die Objekte des Ziels kommen vom Ziel.
   Scheitert das, endet der Befehl mit `et.push_gescheitert`.
2. `objects/info/alternates` des Wegwerf-Repos nennt den Objektordner des Repos (`rev-parse --path-format=absolute --git-common-dir`
   im Repo, dann `objects`). Der Ordner dient nur zum Kopieren.
3. `git pack-objects --revs` schreibt die Objekte, die von dem Hash aus erreichbar sind, ohne die von `refs/remotes/ziel/*`
   erreichbaren, in einen Pack. `git index-pack --stdin` nimmt ihn in das Wegwerf-Repo auf und rechnet dabei jeden Hash aus dem
   Inhalt nach.
4. Der Befehl löscht `objects/info/alternates` und prüft mit `git fsck --connectivity-only <hash>`, dass der Hash mit allem, was er
   erreicht, im Wegwerf-Repo liegt.

Scheitert Schritt 2, 3 oder 4, endet der Befehl mit `et.intern` (rc 70). Hook und Push sehen danach nur Objekte des Menschen; ein
Austausch im Ordner des Agenten nach Schritt 3 wirkt nicht (Fall `m-objekt-getauscht`).

**Feste Umgebung (Entscheid 2 A).** Jeder git-Aufruf des Befehls entsteht in derselben Funktion wie die des Hooks (Abschnitt 13.3,
Absatz „Feste Umgebung jedes git-Aufrufs“), mit denselben festen Werten auf der Befehlszeile. Seit dem 14.12.2026 gilt die
Erlaubnisliste der Umgebung für jeden Aufruf außer `fetch` und `push` im Wegwerf-Repo; diese behalten die Umgebung des Menschen
ohne `GIT_CONFIG*`, `GIT_SSH`, `GIT_SSH_COMMAND`, `GIT_PROXY_COMMAND` und die Variablen eines Repos, weil Anmeldung und Proxy
des Menschen sonst fehlten (offen beim Vertragsinhaber). Seit dem 15.12.2026 entfernen sie auch `GIT_EXEC_PATH`, `DEVELOPER_DIR`,
`SDKROOT` und `TOOLCHAINS`, und `PATH` ist fest (Abschnitt 13.3, „Welches git der Hook ruft“). alt: mit denselben Variablen. Die Aufrufe im Repo des Agenten
(Stufen 5 und 6, Schritt 2) lesen weder System- noch Nutzerkonfiguration. `fetch` und `push` lesen System- und Nutzerkonfiguration
des Menschen (Anmeldung, Proxy, CA): Diese Dateien gehören dem Menschen, dessen uid nicht das Konto ist (Stufe 3). Das Repo des
Agenten liest keiner dieser beiden Aufrufe. Nur für sie gelten `credential.helper=`, `core.askPass=`, `log.showSignature=false` und
`GIT_NO_LAZY_FETCH=1` nicht; alle anderen Aufrufe im Wegwerf-Repo tragen sie. Nur für den Push steht nach den festen Werten `-c core.hooksPath=<hookordner>`, damit
der Hook läuft. Der Befehl gibt git keine Variable `GIT_CONFIG_COUNT` weiter; der Hook liest `core.hooksPath` darum aus dem
Wegwerf-Repo (Ausnahme a), und dort steht derselbe Ordner. alt: „Der Hook liest `core.hooksPath` wie immer nur aus Repo und Worktree“.

**Push.** Vor dem Push schreibt der Befehl auf stderr die Zeile `wb-export-tor: push <hash> <ziel> <url>`. In der URL ersetzt er den
Teil vor `@` in der Autorität durch nichts, sodass Nutzer und Passwort einer https-URL nie erscheinen (E2). Dann ruft er
`git push --porcelain ziel <hash>:<ziel>` im Wegwerf-Repo. Er pusht genau diesen Hash (Entscheid 3 A, Zusatz). git startet den
Hook mit dem Remote `ziel` und der URL; der Hook prüft wie in Abschnitt 13.3, trägt eine benutzte Freigabe ein und schreibt seine
Antwortzeile.

**Antwort.** stdout trägt genau eine Zeile:

- Endet `git push` mit 0 und hat der Hook eine Antwortzeile geschrieben, ist es diese Zeile; rc 0.
- Hat der Hook abgelehnt oder ist er mit einem Fehler geendet, ist es seine Zeile, und der Befehl endet mit dem rc des Codes des Hooks.
  Der Befehl liest die Zeile aus stdout und danach stderr von git: Wohin git die Ausgabe von `pre-push` gibt, hängt von seiner
  Fassung ab (gemessen mit git 2.55.0: stdout). Es zählt die letzte Zeile, die mit `{"entscheidung":` beginnt, sonst die letzte
  Zeile `wb-export-tor: <code>`. Zeilen des Ziels beginnen bei git mit `remote: ` und zählen so nie. Ein Fehler des Hooks ohne Antwortzeile ergibt
  `{"entscheidung":"abgelehnt","code":"<code>"}`.
- Hat der Hook erlaubt oder nichts geschrieben und scheitert `git push` dennoch (Netz, Rechte, Ziel lehnt ab, kein Vorspulen), ist es
  `{"entscheidung":"abgelehnt","code":"et.push_gescheitert"}`, rc 1. Eine benutzte Freigabe bleibt verbraucht (F1). git startet den
  Hook nicht, wenn es den Ref schon vorher abweist (etwa ohne Vorspulen).
- Endet `git push` mit 0 ohne Antwortzeile des Hooks, ist es `{"entscheidung":"abgelehnt","code":"et.intern"}`, rc 70. Das darf nicht
  vorkommen, weil Stufe 4 `pre-push` geprüft hat.
- Jeder Code einer Stufe vor dem Push ergibt `{"entscheidung":"abgelehnt","code":"<code>"}` wie die Startprüfung, außer
  `et.aufruf`: Dann ist stdout leer wie bei jedem ungültigen Aufruf (Abschnitt 6.1).

Bei jeder Ablehnung und jedem Fehler trägt stderr zusätzlich `wb-export-tor: <code>`. Weitere Ausgaben von git gibt der Befehl nicht
weiter; so gilt E2 wie für den Hook.

**Was der Befehl schreibt.** Den Wegwerf-Ordner (danach gelöscht), über git den Ref `<ziel>` am Ziel und über den Hook die Liste
`verbraucht`. Im Repo und Worktree des Agenten schreibt er nichts: keinen Ref, kein Objekt, keine Konfiguration, kein `FETCH_HEAD`.

**Hergeleitet, Folgen.** (a) Der Hook sieht im Wegwerf-Repo die Refs des Ziels frisch geholt, nicht die Remote-Refs des Agenten; ein
neuer Zweig zählt darum alle Commits als neu, die das Ziel noch nicht hat. (b) Für ein ssh-Ziel erreicht `GIT_CONFIG_PARAMETERS` mit
den festen Werten den Hook; nach Absatz „Host über ssh“ ist das Ziel dann nicht abbildbar und gilt als eingetragen (Inhaltsprüfung,
fail closed). (c) Ein Commit mit einem Teil, der nur über `info/grafts`, ein Ersatzobjekt oder einen flachen Klon fehlt, scheitert in
Schritt 3 oder 4 (`et.intern`).

### 13.7 Einrichtungsschritt `einrichtung-umstellen` (V; Entscheid des Vertragsinhabers, 15.12.2026)

```
wb-export-tor einrichtung-umstellen --hookordner <pfad> --repo <pfad> [--hookpfad-setzen [--ohne-anker]]
```

Ein Mensch holt mit diesem Befehl einmal seine Zustimmung ein. Mit `--hookpfad-setzen` schreibt der Befehl zwei Schlüssel in die
`config` seines Repos und entzieht Gruppe und anderen das Schreibrecht an ihr und am Ordner `<git>` (alt: nur an der `config`). Sonst ändert er am Repo nichts. Ohne den Schalter
schreibt er nichts und nennt, was fehlt.

**Grund.** Der Mensch behält sein gewöhnliches Repo. Der Agent arbeitet in einem eigenen Klon (`git clone --shared`, Vertrag
`start`) und übergibt seine Arbeit als Bündel-Datei. Der Host holt sie daraus nach `refs/agenten/<name>/` im Repo des Menschen; ein
Anker `refs/agenten/<name>/basis` hält die geteilten Objekte gegen `git gc --prune`. Der Agent schreibt also nie in den Git-Ordner
des Menschen, und dieser Ordner muss dafür nicht umgebaut werden. Gemessen am 15.12.2026 (Mac, git 2.54.0): Holt der Host direkt
aus dem Repo des Agenten, liest git dessen Konfiguration (`include.path`, `alternates`); das Holen aus einer Bündel-Datei braucht
den Git-Ordner des Agenten nicht.

alt: Entscheid vom 14.12.2026. Der Befehl machte aus `<repo>/.git` einen nackten gemeinsamen Ordner neben dem Checkout und aus dem
Checkout einen verknüpften Worktree, mit Sicherung, Journal und Rückweg. Der Agent hätte sich diesen Ordner mit dem Menschen geteilt.

**Was der Befehl mit dem Schalter schreibt.** `<git>` ist der gemeinsame Git-Ordner von `<repo>`, auch wenn `--repo` einen
verknüpften Worktree nennt.

| Ort | Wert | Wirkung |
|---|---|---|
| `<git>/config`, `core.hooksPath` | der aufgelöste Hookordner | Jeder Push des Menschen aus diesem Repo läuft durch das Tor; gilt für jeden seiner Worktrees |
| `<git>/config`, `werkbank.agentenrefs` | genau `erlaubt`, mit `--ohne-anker` genau `ohne-anker` | Zustimmung, dass der Host unter `refs/agenten/<name>/` schreibt; `ohne-anker`: ohne `refs/agenten/<name>/basis`, der Agent bekommt dafür eine volle Kopie nur des Zweigs; der Starter liest den Schlüssel außerhalb des Einschlusses (Annahme T7) |
| `<git>` und `<git>/config`, Modus | ohne Schreibrecht für Gruppe und andere | Mit umask 002 legt git beide mit Schreibrecht für die Gruppe an; ein Konto in der Gruppe könnte sonst beide Schlüssel ändern oder die Datei ersetzen, und die Startprüfung bliebe rot (Entscheid des Vertragsinhabers, 15.12.2026). alt: nur `<git>/config`. Was darunter liegt, ändert der Befehl nicht |

Mit `core.hooksPath` liest git die eigenen Hooks unter `<git>/hooks/` nicht mehr; sie bleiben als Dateien erhalten.

**Aufruf.** `--hookordner` und `--repo` je genau einmal, je mit einem absoluten Pfad als Wert; `--hookpfad-setzen` höchstens
einmal und ohne Wert; `--ohne-anker` ebenso, aber nur zusammen mit `--hookpfad-setzen`; beliebige Reihenfolge. Sonst `et.aufruf` (rc 64, Abschnitt 6.1). `--hookordner` ist Pflicht, weil
der Befehl diesen Ordner prüft und einträgt.

**Hookordner der Installation (Entscheide des Vertragsinhabers, 14.12.2026 und 15.12.2026).** Der Starter nimmt den Hookordner aus
`ausfuhrtor.hookordner` in `/etc/werkbank/lauf.json` (Vertrag `start`, Abschnitt „Git-Ordner eines verknüpften Worktrees“, Punkt 6).
Die Installation (root) schreibt den Schlüssel; dieser Befehl liest ihn nur. Nennt er nach Auflösen von Links nicht `--hookordner`,
endet der Befehl mit 69, auch ohne den Schalter. Grund: Sonst zeigte der Hookpfad des Menschen auf einen anderen Ordner als den des
Starters. Die Installation gibt den Hookordner root. Gehörte er dem Konto aus `hook.json`, endete Stufe 3 mit
`et.hookordner_schreibbar`; das gilt auch, wenn Person und Agent dasselbe Konto haben (hergeleitet; der Erfolg mit gleichem Konto
ist nicht getestet, weil ein Test dafür root braucht). alt: Der Befehl nannte den fehlenden Eintrag nur, der Rückgabewert hing nicht davon ab.
Die Funktion der Bibliothek, die statt dieser Datei einen beliebigen Text nimmt (`umstellen_mit`), gibt es nur im Testbau (Merkmal
`pruefbau`), weil sie den Vergleich umginge; die ausgelieferte Bibliothek enthält sie nicht.

**Prüfreihenfolge (fail closed).** Die erste rote Stufe beendet den Befehl mit ihrem Code. Vor Stufe 8 schreibt er nichts außer
einem Wegwerf-Ordner, an dem er die eigene Kennung misst (Stufe 6, danach gelöscht).

| Stufe | Prüfung | Code |
|---|---|---|
| 1 | Aufruf wie oben | `et.aufruf` |
| 2 | Ein vertrautes git ist da (Abschnitt 13.3, „Welches git der Hook ruft“; unter Windows für Person und AppContainer aus dem Token des Prozesses, alt: unter Windows heute nie, OPEN 52); dann: Hookordner aufgelöst vorhanden, `hook.json` darin lesbar und gültig (Abschnitt 13.3). alt: ohne das vertraute git | `et.intern`, `et.hook_fehlt` |
| 3 | Rechte von Hookordner, `pre-push`, `pre-commit` und `hook.json` für das Konto wie Abschnitt 13.4, Bau-Vermerk; danach der Schlüssel `git` von `hook.json` nach denselben Regeln. alt: ohne `pre-commit` und ohne den Schlüssel `git`; ohne POSIX-Rechte (Windows) immer rot in dieser Stufe | `et.hook_fehlt`, `et.hookordner_schreibbar` |
| 4 | `ausfuhrtor.hookordner` in `/etc/werkbank/lauf.json` ist nach Auflösen von Links der Hookordner | `et.umstellung_gesperrt` |
| 5 | `<repo>/.git` ist ein Git-Ordner, oder eine Datei, die über `commondir` zu einem führt; der Befehl liest das ohne git | `et.umstellung_lage` |
| 6 | Keine Sperre (unten), in der Reihenfolge der Tabelle; kann git den Index nicht lesen, `et.umstellung_lage` | `et.umstellung_gesperrt`, `et.umstellung_geteilt` |
| 7 | Nur mit dem Schalter: `werkbank.agentenrefs` fehlt oder ist `erlaubt` oder `ohne-anker`; `core.hooksPath` fehlt, oder jeder Eintrag nennt absolut und nach Auflösen von Links den Hookordner (alt: der letzte Wert, auch relativ) | `et.umstellung_gesperrt`, `et.hookpfad_falsch` |
| 8 | Nur mit dem Schalter: Schreibrecht entziehen, erst an `<git>`, dann an `<git>/config`, danach die fehlenden Schlüssel setzen | `et.umstellung_gescheitert` |

**Wer zustimmen darf (Entscheid des Vertragsinhabers, 15.12.2026).** Unter Linux haben Person und Agent dasselbe Konto. Der Befehl
verlangt darum nur, dass `<git>/config` dem Aufrufer gehört; er vergleicht ihn nicht mit dem Konto aus `hook.json`. Die Zustimmung
schützt der Einschluss: Dort ist `<git>` der Person nicht sichtbar. Ohne Einschluss gilt das nicht (OPEN 47). alt: Der Nachweis des
Menschen aus Abschnitt 13.6 (`et.mensch_fehlt`) galt auch hier.

**Sperren (Stufen 4, 6 und 7).** Der Befehl endet mit `et.umstellung_gesperrt` (rc 69), beim Befund `geteilt` mit `et.umstellung_geteilt` (rc 1), nennt die Datei und entfernt nichts; das tut
der Mensch.

| `befund` | Datei | Bedingung | Grund |
|---|---|---|---|
| `installation_fehlt` | `/etc/werkbank/lauf.json` | fehlt, ist nicht lesbar, kein gültiges JSON oder ohne `ausfuhrtor.hookordner` als Text | Die Installation ist nicht fertig |
| `installation_anders` | `/etc/werkbank/lauf.json` | nennt einen anderen Ordner als `--hookordner` | Mensch und Starter hätten verschiedene Tore |
| `art` | `<git>/config`, jede `config.worktree` | keine gewöhnliche Datei oder ein Verweis | Die Werte stünden an einem Ort, den niemand geprüft hat |
| `unlesbar` | wie oben, dazu `<git>/worktrees/` und die Dateien von `alternates` | git oder der Befehl kann sie nicht lesen | fail closed |
| `include` | `<git>/config`, jede `config.worktree` | ein Schlüssel `include.*` oder `includeIf.*` | Eine eingebundene Datei gäbe nach der Prüfung andere Werte, auch einen anderen Hookpfad |
| `besitzer` | `<git>/config` | gehört nicht dem Aufrufer | git schreibt die Datei neu; mit `sudo` gehörte sie danach root, und der Mensch könnte sein Repo nicht mehr einrichten |
| `hookpfad_worktree` | jede `config.worktree` | ein Schlüssel `core.hooksPath` | Mit `extensions.worktreeConfig` schlüge er den gemeinsamen Wert |
| `geteilt` | `<git>/config`, jede `config.worktree` | ein Schlüssel `core.sharedRepository`, mit jedem Wert | Die Person will die Rechte der Gruppe ausdrücklich; der Befehl nimmt sie nicht weg (Entscheid des Vertragsinhabers, 15.12.2026). Die globale Konfiguration der Person liest der Befehl nicht: Steht der Schlüssel dort, entzieht er die Rechte |
| `alternates` | `<git>/objects/info/alternates`, `<git>/objects/info/http-alternates` | hat Inhalt (etwa nach `git clone --reference`); eine leere Datei ist kein Befund | Der Klon des Agenten folgte der Kette, und der Einschluss müsste jedes Ziel einzeln binden; für den Pilot ausgeschlossen, der Starter prüft dasselbe (OPEN 48) |
| `untermodul` | `<repo>/.gitmodules` oder der Pfad des Eintrags | die Datei ist vorhanden, oder der Index hat einen Eintrag mit Modus 160000 | Untermodule sind für den Pilot ausgeschlossen |
| `agentenrefs` | `<git>/config` | nur mit dem Schalter: `werkbank.agentenrefs` ist weder `erlaubt` noch `ohne-anker` | Einen eigenen Wert überschreibt der Befehl nie |

`config.worktree` meint die Datei in `<git>` und in jedem Ordner unter `<git>/worktrees/`, auch wenn git sie heute nicht liest. Ob
`extensions.worktreeConfig` an ist, zählt nicht.

**Werte.** Für `core.hooksPath` gilt die Regel der Startprüfung (Abschnitt 13.4, (b)): Jeder Eintrag nennt den Hookordner als absoluten
Pfad; mehrere Einträge mit einem falschen darunter und ein relativer Pfad sind ein anderer Wert (Entscheid des Vertragsinhabers,
15.12.2026). alt: der letzte Wert, ein relativer Hookpfad ab `<repo>`. Für `werkbank.agentenrefs` gilt der letzte Wert, wie bei git. Ein Schlüssel ohne Wert
ist ein anderer Wert. Einen eigenen Hookpfad (etwa eines Werkzeugs für Hooks) überschreibt der Befehl nie: Mit dem Schalter endet er
mit `et.hookpfad_falsch` (rc 1), ohne etwas zu ändern. Von den zwei Werten der Zustimmung ersetzt er nur `erlaubt` durch
`ohne-anker`, nur mit `--ohne-anker`, und nennt es auf stderr. Ein vorhandenes `ohne-anker` bleibt ohne diese Option stehen; auch das
nennt er. Den Weg zurück geht der Mensch selbst mit `git config`. Scheitert Stufe 8 (etwa an `config.lock`), nennt die Antwort, was schon
gesetzt ist; ein zweiter Aufruf ergänzt den Rest. Ist alles gesetzt, ändert der Befehl kein Byte.

**Aufrufe von git.** Der Befehl ruft nur `git config --file <git>/config` (und je `config.worktree`) und `git ls-files --stage`;
`core.hooksPath` liest er mit dem Aufruf der Startprüfung (`git config --file -`, Bytes über stdin, Abschnitt 13.3), ohne die drei Zusatzwerte unten.
`git config --file` läuft in `/`, außerhalb jedes Repos: Der Ordner, aus dem der Mensch startet, zählt nicht, auch nicht mit einer
kaputten Datei `.git` (gemessen, sonst `fatal: not a git repository`, rc 128). Jeder Aufruf trägt die feste Umgebung und die festen
Werte von Abschnitt 13.3 (`hook::git_befehl`) und dazu `credential.helper=`, `core.askPass=` und `log.showSignature=false`.
`git ls-files` läuft im Repo der Person mit den Ordnern, die der Befehl aus `.git` gelesen hat, als `GIT_DIR`, `GIT_COMMON_DIR` und
`GIT_WORK_TREE`. Die Form von `.git` prüft er davor wie die Startprüfung (Abschnitt 13.3); Schreibrechte anderer an der `config`
halten diesen Aufruf nicht auf, weil der Befehl genau diese Lage nennt und behebt.
`git status` ruft er nicht auf, darum prüft er keine `filter.*`.

**Antwort.** stdout trägt genau eine Zeile in fester Schlüsselfolge; Pfade erscheinen aufgelöst.

- `{"entscheidung":"erlaubt","code":null,"git":"<git>","worktree":"<repo>","hookpfad":"<wort>","agentenrefs":"<wort>","wert":"erlaubt"|"ohne-anker"|null,"schreibrecht":"<recht>"}`,
  rc 0. `<wort>` ist `gesetzt`, `schon_gesetzt`, `nicht_gesetzt` oder `anders`, bei `agentenrefs` auch `ersetzt`; `wert` ist der Wert
  von `werkbank.agentenrefs` nach dem Aufruf, `null` ohne gültigen Wert; `<recht>` ist `keines`, `entfernt` oder `offen`
  (Gruppe oder andere dürfen schreiben).
- Dieselbe Zeile mit `"entscheidung":"abgelehnt"` und dem Code bei `et.hookpfad_falsch` und `et.umstellung_gescheitert`, rc 1.
- `{"entscheidung":"abgelehnt","code":"et.umstellung_gesperrt","befund":"<befund>","pfad":"<pfad>"}`, rc 69; stderr nennt davor
  `wb-export-tor: <pfad>: <hinweis>` mit einem festen Hinweis je Befund. Ein Wert aus der Datei erscheint nie.
- Jeder andere Code: `{"entscheidung":"abgelehnt","code":"<code>"}` wie die Startprüfung; bei `et.aufruf` ist stdout leer
  (Abschnitt 6.1).

Bei jeder Ablehnung und jedem Fehler trägt stderr `wb-export-tor: <code>` als letzte Zeile. Hat der Befehl das Schreibrecht entzogen,
nennt stderr je Ort eine Zeile: `wb-export-tor: Schreibrecht fuer Gruppe und andere entfernt: <pfad>` mit `<git>` oder `<git>/config` (alt: nur `<git>/config`). Die zwei Anzeigen zu
`ohne-anker` heißen `wb-export-tor: <git>/config: werkbank.agentenrefs von erlaubt auf ohne-anker geaendert` und `wb-export-tor:
<git>/config: werkbank.agentenrefs bleibt ohne-anker`. Ohne den Schalter nennt stderr
je fehlendem Punkt eine Zeile `wb-export-tor: <git>/config: <was>` (beim Schreibrecht am Ordner mit `<git>`) und danach einmal:

```
wb-export-tor: Schritt: wb-export-tor einrichtung-umstellen --hookordner <hookordner> --repo <repo> --hookpfad-setzen
```

Der Rückgabewert ist dann 0; ob etwas fehlt, zeigen die Wörter der Antwort.

### 13.8 Hook `pre-receive` am Git-Server (V; Entscheid des Vertragsinhabers, 18.12.2026)

```
wb-export-tor hook pre-receive --optionen <pfad> [--pflichten <pfad>] [--verbraucht <pfad>] [--zuordnung <pfad>]
                               [--freigaben <ordner>]
```

Der Server entscheidet, ob ein Stand in ein Zielrepo darf (A160). Der Hook `pre-push` bleibt die frühe Warnung am Rechner des Nutzers.
Ein Push ohne lokalen Hook wird am Server geprüft; die Entscheidung des Servers gilt unabhängig vom lokalen Hook. Den Hook
`pre-receive` richtet die Firma auf ihrem Git-Server ein. Er ruft nur das Programm auf; ein Beispiel liegt in `server-pre-receive.sh`.
Der Entwurf `server-tor-entwurf.md` beschreibt den Weg für die Firma.

**Server (Anwenderrückmeldung).** Ein typischer Server ist eine selbst betriebene GitLab Community Edition. Die Push-Regeln von GitLab sind dort
nicht verfügbar; das Tor läuft darum als Server-Hook `pre-receive`, zuerst je Repo, später global. Erstes Lieferziel ist Linux
x86-64.

**Aufruf.** Jede Option höchstens einmal, je mit genau einem Wert, in beliebiger Reihenfolge; sonst `et.aufruf` (Abschnitt 6.1).
`--optionen` ist Pflicht. Das Programm liest nur diese Dateien, stdin, die Variable `GL_REPOSITORY` und die Push-Optionen (unten). Es
läuft im Repo, das den Push empfängt; git setzt dafür das Arbeitsverzeichnis und die Variablen des Repos. Die neuen Objekte liegen
noch in der Quarantäne von git; jeder git-Aufruf des Hooks behält darum die Variablen, die das Repo nennen (`GIT_DIR`,
`GIT_OBJECT_DIRECTORY`, `GIT_ALTERNATE_OBJECT_DIRECTORIES` und die übrigen aus 13.3). Sonst gilt das feste Netz jedes git-Aufrufs aus
Abschnitt 13.3: dasselbe vertraute git, dieselbe feste Umgebung, kein Hook und kein Programm aus der Konfiguration.

**Zuordnung nach Repo-ID.** `--zuordnung` nennt die zentral versionierte Liste der Firma, strenges JSON:
`{"fassung": 1, "repos": [{"repo_id": "<id>", "url": "<url>", "projekt": <schlüssel>|null, "kunde": <schlüssel>|null}, …]}`.
- `repo_id` ist die stabile GitLab-Repo-ID als Text aus 1 bis 20 Ziffern; jede ID steht höchstens einmal, höchstens 10 000 Einträge.
- Der Hook findet seinen Eintrag über `GL_REPOSITORY`: GitLab setzt die Variable für Server-Hooks auf `project-<id>`. Die URL des
  Pushs zählt nicht; die Zuordnung stammt nie aus dem Push.
- `url` ist die Adresse des Repos in https- oder ssh-Form wie bei `push --url` (13.6) und wird `ziel.url`; sie dient dem Abgleich mit
  `push_tor.zielrepos` und der Anzeige. `projekt` und `kunde` haben die Form eines Schlüssels des Katalogs. Mit `projekt` `null`
  nimmt der Hook das Projekt aus `push_tor.repo_projekte` (wie 13.3).
- Ohne `--zuordnung` gilt der einzige Eintrag von `push_tor.zielrepos` als Ziel, als `https://<eintrag>`, mit dem Projekt aus
  `push_tor.repo_projekte` und ohne Kunde (ein Server mit einem einzigen Repo).
- `et.vorgabe_ungueltig`, rc 66, für eine Liste, die fehlt oder eine andere Form hat, für einen Aufruf mit `--zuordnung` ohne
  gültige `GL_REPOSITORY`, für eine ID ohne Eintrag und ohne `--zuordnung` für keinen oder mehr als einen Eintrag in
  `push_tor.zielrepos` (fail closed: der Hook rät kein Ziel).
- Entscheid des Vertragsinhabers, 18.12.2026, nach der Anwenderrückmeldung (Zuordnung): stabile Repo-ID statt URL. alt (derselbe
  Tag): ein Objekt `{"url", "projekt", "kunde"}` je Repo.

**Erfasste Repos.** Jedes Repo mit diesem Hook ist erfasst. Ein Ziel, das nicht in `push_tor.zielrepos` steht, ergibt
`et.ziel_nicht_eingetragen`, rc 1, und der Server lehnt ab; ohne Projekt gilt `et.projekt_unbekannt` (Stufe 4). Nichts davon löst
eine Annahme aus. Entscheid des Vertragsinhabers, 18.12.2026, nach dem Anwendereinwand zum Prüfumfang. alt (derselbe Tag): `nicht_eingetragen`, rc 0.

**Eingabe je Ref.** stdin trägt die Zeilen `<alt> <neu> <ref>` von git, höchstens 64 MiB; jede andere Form ist `et.eingabe`. Der
Hook baut je Zeile die Eingabe aus Abschnitt 6.2 wie der Hook `pre-push` (13.3) und gibt sie an den Kern `pruefe`:
- `ziel.zweig`: `<ref>` ohne `refs/heads/`, ein anderer Ref mit vollem Namen (Z1). `ziel.hauptzweig`: der Zweig, auf den HEAD des
  Server-Repos zeigt; ohne ihn gilt der gepushte Zweig als Hauptzweig (fail closed, wie 13.3).
- `commits` (Ausgangsstand): die Commits, die `<neu>` erreicht und der Ausgangsstand des Refs nicht, von alt nach neu, mit roher
  Identität und Nachricht. Der Ausgangsstand eines bestehenden Refs ist `<alt>`. Für einen neuen Ref (Branch oder Tag, `<alt>` ist der
  Null-Hash) ist er der Hauptzweig des Servers vor dem Push; ohne Hauptzweig zählt jeder Commit. So prüft der Server je Zielref alle
  neuen Inhalte, auch Commits, die ein anderer Ref des Servers schon hat, und jeden Zwischenstand (jeder Commit für sich, 13.3). Bringt
  der Push keinen neuen Commit, steht der Kopf für den Push. Ein annotierter Tag steht wie in Abschnitt 6.2 (T1, D3) in der Eingabe.
  Entscheid des Vertragsinhabers, 18.12.2026, nach dem Anwendereinwand zum Prüfumfang. alt (derselbe Tag): die Grenze waren
  alle Refs des Servers.
- `aenderungen`: der Unterschied der Bäume von jedem Grenzcommit zum Kopf mit vollem Inhalt; ohne Grenzcommit ist jede Datei des
  Kopfes neu. Dazu je Fassung eines Pfades, die ein neuer Commit schrieb, eine weitere Eingabe (13.3, jeder Commit für sich).
- Ein Löschpush (`<neu>` ist der Null-Hash) steht wie in Abschnitt 6.2 (K2) in der Eingabe: Er prüft nur Ziel und Zweigsperre. Ein
  gesperrter Zweig braucht auch zum Löschen eine Freigabe. Ein Tag wird wie ein anderer Ref ohne Zweig geprüft; ein Tag, der auf einen
  anderen Commit wechselt, ist kein Vorspulen (unten).
- `freigabe`: die passende Freigabe dieses Refs (unten) in der Form aus Abschnitt 9.1, sonst `null`.

**Freigabe aus der Freigabestelle.** Die Freigabe stammt nicht aus dem Agentenkontext und nicht aus dem Push. Eine getrennte
Freigabestelle der Firma schreibt je Freigabe eine Datei `<ordner>/<kennung>.json`; `--freigaben` nennt den Ordner. Die Datei ist
strenges JSON mit genau diesen Feldern:
`{"kennung": "fg-…", "art": "push"|"jira", "repo_id": "<id>", "ref": "refs/…", "alt": "<hash>", "neu": "<hash>", "gueltig_bis": <zahl>}`.
- Die Bindung gilt je Ref an das konkrete Repo und die vollständige Zustandsänderung: `repo_id`, der volle Name `ref`, der alte und
  der neue Stand als volle Hashes (der Null-Hash für Anlegen und Löschen) und die Frist `gueltig_bis` in Sekunden seit 1970 (UTC).
  Dieselben Namen nutzt der Git-Adapter (Abstimmung mit dem Git-Adapter, 18.12.2026).
- Der Push nennt nur die Kennung: `git push -o wb-freigabe=<kennung>` für den Push eines gesperrten Refs, `git push -o
  wb-jira-freigabe=<kennung>` für die Jira-Befehle eines Refs (unten). Die Push-Option ist ein Verweis und bescheinigt selbst keine
  Zustimmung. Der Server muss Push-Optionen annehmen (`receive.advertisePushOptions=true`). Der Hook liest `GIT_PUSH_OPTION_COUNT` und
  `GIT_PUSH_OPTION_<n>`; andere Optionen zählen nicht.
- `et.eingabe` für eine Zahl, die keine ist oder über 100 liegt, eine fehlende Option, eine Kennung einer anderen Form (`fg-` und 1 bis
  60 Zeichen aus `a-z`, `0-9`, `-`), eine Kennung, die zweimal steht, zwei Freigaben derselben Art für einen Ref, eine Freigabe ohne
  `--verbraucht` oder ohne `--freigaben` (F1) und eine Liste `--verbraucht`, die nicht lesbar ist.
- Eine Freigabe passt zu der Zeile mit demselben `ref`, `alt` und `neu`, wenn `art` wie genannt ist, `repo_id` die des Hooks ist und
  die Frist nicht abgelaufen ist. Passt sie nicht, lehnt die Zeile ihres Refs mit `et.freigabe_ungueltig` ab. Fehlt die Datei, ist sie
  nicht lesbar oder ändert der Push ihren Ref nicht, lehnt jede Zeile mit `et.freigabe_ungueltig` ab (Fehler und abgelaufene Fristen
  sperren den Push).
- Die passende Freigabe geht an den Kern wie in 9.1 (Kennung, `neu` als Hash, Ziel, Zweig) und hebt nur die Sperre dieses Refs auf. Den
  Inhalt prüft der Kern trotzdem.
- Verbrauch: Eine Kennung aus `--verbraucht` ergibt `et.freigabe_verbraucht`. Nimmt der Server den ganzen Satz an, trägt der Hook jede
  genutzte Kennung vor dem Annehmen in `--verbraucht` ein (6.3, F3, mit Sperre der Datei, so auch bei parallelen Pushs). Ein
  abgelehnter Satz verbraucht keine Freigabe; ein gescheiterter Push braucht eine neue.
- Entscheid des Vertragsinhabers, 18.12.2026, nach der Anwenderrückmeldung (Freigabe). alt (derselbe Tag): die Freigabe aus
  Abschnitt 9.1 als JSON in der Push-Option `wb-freigabe=<json>`, gebunden an Hash, Ziel und Zweig.

**Stufen am Server.** Vor dem Kern prüft der Hook je Zeile in dieser Reihenfolge:
1. Eine Freigabe, die nicht passt: `et.freigabe_ungueltig` (oben).
2. Kein Vorspulen: Ein bestehender Zweig, dessen alter Commit vom neuen nicht erreicht wird, und ein bestehender Tag, der wechselt,
   ergeben `et.kein_vorspulen`. Das gilt für jeden Zweig, nicht nur für gesperrte (alle erfassten Agentenzweige). Anlegen und
   Löschen sind kein Ersetzen.
3. Release-Zweige: Ein Schreiben auf `release/<name>` verlangt die Form `release/<X.Y.Z>` (drei Zahlen mit 1 bis 9 Ziffern, ohne
   führende Null); sonst `et.zweig_modell`. Ein neuer Release-Zweig ergibt `et.release_offen`, wenn der Server vor dem Push schon einen
   hat, den derselbe Push nicht löscht, oder wenn derselbe Push einen zweiten anlegt. git sperrt den Ref während des Pushs; zwei
   parallele Anlagen sieht der zweite Hook erst, wenn der erste Push angenommen ist (hergeleitet; Prüfung im Testrepo der Firma offen).
Dann die Stufen 4 bis 19 des Kerns (Abschnitt 8) mit Branchmodell (Stufe 6, `feature/<name>`, `hotfix/<version>` und die übrigen
Muster des Projekts) und Ticket-Muster am Anfang jeder Commit-Nachricht (Stufe 7). Die Stufen, die nur der lokale Hook kennt, laufen
nicht: `et.agentenref`, `et.entwurf_offen` und die Startprüfung. Danach:
4. Jira-Befehle: Steht in der Nachricht eines neuen Commits ein Jira-Befehl (in einer Zeile ein Schlüssel `<A-Z><A-Z0-9_>+-<Zahl>`,
   danach ein Wort `#<Buchstabe>…`, etwa `PRJ-1 #close`, `#comment`, `#time`), braucht der Ref eine eigene Freigabe der Art `jira`;
   ohne sie `et.jira_befehl`. Eine Push-Freigabe ersetzt sie nicht.
5. Ein nicht eingetragenes Ziel: `et.ziel_nicht_eingetragen` (oben).
Die Codes stehen in Abschnitt 6.4; `et.kein_vorspulen` und `et.release_offen` stehen in der Reihenfolge nach
`et.freigabe_verbraucht`, `et.jira_befehl` nach `et.trailer`.

**Ein Push ist eine Einheit (T1, Entscheid des Vertragsinhabers, 18.12.2026).** Der Hook prüft jede Zeile von stdin und gibt genau
eine Entscheidung für den ganzen Satz der Ref-Änderungen: alles oder nichts.
- Je Ref gilt die Antwort wie in 13.3: die erste Ablehnung unter den Eingaben dieses Refs, sonst die Eingabe, die eine Freigabe
  verbrauchte, sonst die letzte.
- Lehnt ein Ref ab, lehnt der Satz ab. Die Antwort trägt dann Code, Grund und Funde des abgelehnten Refs mit der frühesten Stufe
  (Reihenfolge der Codes); bei gleicher Stufe gilt der Ref, dessen Name in Bytes zuerst kommt. So hängt die Antwort nie von der
  Reihenfolge der Zeilen ab.
- Lehnt kein Ref ab, gilt die Antwort des Refs, der eine Freigabe verbrauchte, sonst die des ersten erlaubten Refs, sonst die des ersten
  Refs; ohne Zeile `nicht_eingetragen`.
- Kann der Hook eine Zeile nicht prüfen (Eingabe, Größe, git, interner Fehler), endet er mit dem Fehler der ersten solchen Zeile und
  lehnt den Satz ab (fail closed).
- Die Antwortzeile aus Abschnitt 6.3 trägt am Ende das Feld `refs`: je Ref ein Objekt `{"ref": "<voller Name>", "entscheidung": …,
  "code": …, "commits": ["<hash>", …], "funde": [ … ]}`, nach Namen in Bytes sortiert. `commits` sind die Hashes der Commits der
  Eingabe dieses Refs; das Feld `commit` eines Fundes zählt in diese Liste. Funde haben die Form aus 6.3 und nennen nie einen Wert.
  Eine Antwort mit einem Fehlercode (rc 64 bis 70) trägt das Feld nicht.
- Jede Freigabe gilt für genau einen Ref und wird nur verbraucht, wenn der ganze Satz angenommen wird. Ein zweiter gesperrter Ref im
  selben Push braucht seine eigene Freigabe.
- Grund: Anregung T1 der Firma, „Einen Push als Einheit prüfen“: Ein Push mit einem gültigen Zweig und einer verbotenen Änderung
  an einem anderen ändert keine der Refs; der Prüfer liefert eine Gesamtentscheidung mit Ref, Commit und Grundcode je Befund. alt
  (Stand vor diesem Entscheid, derselbe Tag): Die Antwort war die der ersten abgelehnten Zeile in der Reihenfolge von stdin, ohne `refs`.

Ausgabe und Codes sind sonst die aus Abschnitt 6.3 und 6.4. git nimmt den Push nur mit rc 0 an; jeder andere rc lehnt den ganzen Push
ab (`pre-receive` kennt nur Ja oder Nein).

**Grenzen (hergeleitet).** Wer pushen darf, entscheidet der Git-Server; das Tor prüft den Inhalt, nicht die Person. Die Optionen, die
Zuordnung, der Ordner der Freigaben und die Liste der verbrauchten Freigaben liegen auf dem Server und sind für Nutzer nicht
schreibbar; das richtet die Firma ein. Eine Zeitgrenze setzt der Server; Vorschlag 60 Sekunden je Push. Die Abnahme der Firma
(Testrepo mit synthetischen Daten, auch parallele Release-Anlagen) ist ein Vertragsreview auf ihrer Seite und steht aus.

Fälle: `h-server-inhalt` (erlaubt, Agenten-Datei, Sperrliste, Geheimnis, schon am Server, nicht eingetragen), `h-server-freigabe`
(gesperrter Zweig mit und ohne Freigabe, verbrauchte Freigabe, Freigabe ohne Liste, abgelaufene Frist, anderes Repo, anderer alter und
neuer Stand, fremde Kennung, Freigabe als JSON statt Kennung), `h-server-refs` (neuer Zweig, Löschpush, mehrere Refs mit gemischtem
Ergebnis, zwei abgelehnte Refs, andere Reihenfolge der Zeilen, Freigabe für den Satz), `h-server-zuordnung` (Zuordnung nach Repo-ID,
ID ohne Eintrag, ohne `GL_REPOSITORY`, alte Form nach URL, ohne Zuordnung), `h-server-verlauf` (Vorspulen, kein Vorspulen, ein
Release-Zweig, zweiter Release-Zweig, Release-Name ohne Version), `h-server-firmenregeln` (Branchmodell `feature/` und `hotfix/`,
Ticket-Schlüssel am Commit-Anfang, Jira-Befehl mit und ohne eigene Freigabe). Ihre Schritte haben den Weg `server`: Ein Repo ohne
Arbeitsbaum steht für den Server, sein Hook `pre-receive` ruft das gebaute Programm, und das Arbeitsrepo pusht ohne eigenen Hook.

## 14. Annahmen an den Vertrag gate

| Nr | Annahme | Was gelten muss | Bestätigt durch |
|---|---|---|---|
| G1 | Das Gate ruft `gate::push::pruefe_befehl` für jeden Aufruf der Klasse `shell` als eigene Stufe zwischen seinen Stufen 9 und 10 auf. | Neue Zeile in Abschnitt 5.1 des Vertrags `gate`; ein Treffer beendet die Prüfung. | Gebaut: Stufe 9a in Abschnitt 5.1 des Vertrags `gate`, Fall G-48 des Gate gegen das gebaute Programm in beiden Formaten. alt: Vertragsschritt G9 des Gate; Fälle `g-…` gegen das gebaute Gate in beiden Formaten |
| G2 | Die vier Codes `gate.push_…` und der Code `gate.commit_no_verify` (seit dem 14.12.2026) stehen in der Codetabelle des Gate als Ablehnung: rc 0 mit `deny` im Format `copilot`, rc 1 im Format `wb`, Grundtexte fest und ASCII. | Neue Zeilen in Abschnitt 6.2 des Vertrags `gate`. | Gebaut: vier Zeilen in Abschnitt 6.2 des Vertrags `gate`, Fall G-48 je Code und Format. alt: G9; Probe je Code und Format wie G-15 |
| G3 | Die Zeilen des Gate nennen nie den Befehl oder ein Argument (Abschnitt 6.1 des Gate), auch nicht für diese Codes. | Die Regel G-16 des Gate gilt für die Fälle `g-…`. | Gebaut: Die Regel G-16 läuft über jede Probe von G-48. alt: G-16 über die neuen Proben |
| G4 | `pruefe_befehl` hält die Frist von 2000 ms des Gate; die Inhaltsprüfungen des Export-Tors laufen nie im Gate. | Keine Ein- und Ausgabe im Modul; Laufzeit linear in der Länge des Befehls. | Messung im Bau: 8 MiB Befehlstext unter 100 ms |
| G5 | Das Gate lehnt Schreiben in den gemeinsamen Git-Ordner und in `config.worktree` ab, weil beide außerhalb von `cwd` liegen. Das ist eine zweite Schicht: Die Dateien des Hookpfads und die Wege zum Menschen (`<git>/hooks`, `<git>/config.worktree`) bindet der Einschluss nur lesend, und der Git-Ordner liegt außerhalb jedes schreibbaren Orts (Vertrag `start`, Abschnitt „Git-Ordner eines verknüpften Worktrees“, Punkte 1 und 3). alt: „Das Gate lehnt Schreiben in `config.worktree` und den gemeinsamen Git-Ordner ab, weil beide außerhalb von `cwd` liegen.“ | Stufe 8 des Gate gilt für diese Pfade; der Einschluss bindet sie nur lesend. alt: „Stufe 8 des Gate gilt für diese Pfade; der Starter legt keinen Arbeitsordner darüber.“ | Fall des Gate mit `create` auf diesen Pfad; Vertrag `start`; `crates/einschluss/tests/git_ordner.rs` |
| G6 | Die Prüfung vor dem Commit nutzt `exporttor::kennzeichnung` für A77. Sie läuft im Hook `pre-commit` des Hookordners, nicht im Gate (Entscheid des Vertragsinhabers, 14.12.2026). alt: „Das Gate vor dem Commit nutzt `exporttor::kennzeichnung` für A77. Woher es den Inhalt der Dateien nimmt, legt der Vertrag `gate` fest.“ | Dieselbe Funktion, kein zweiter Regelsatz. Das Gate weist `git commit --no-verify` mit `gate.commit_no_verify` ab (Rang 5, Abschnitt 13.2). | Gebaut: Hook `pre-commit` (Abschnitt 13.3), Fall `a77-vor-dem-commit`; Stufe 9a des Gate mit Rang 5, Fall G-48. alt: G9; OPEN 7 |
| G7 | `gate` bleibt in `MUTANTS_PFLICHT`; die Mutanten GM1 bis GM12 (Abschnitt 17) werden gefangen. | 0 MISSED für das Modul `push`. | Mutantentor nach dem Bau |

## 15. Annahmen an andere Verträge

| Nr | Vertrag | Annahme | Bestätigt durch |
|---|---|---|---|
| K1 | `einstellungen`, `regelebenen` | Die Schlüssel und die Pflichtendatei aus Abschnitt 5 kommen in den Katalog, nur Admin, nur Ebene `firma`. Der Lader lässt den Eintrag eines Kunden in `ki_kennzeichnung` ohne Gegenstück in `kunden[]` wirkungslos (Code `ebenen.kunde_unbekannt`); er lehnt nicht die ganze Pflichtendatei ab, und für diesen Kunden gelten die Vorgaben der Firma (`entwurf_sperrt` Vorgabe true). alt: Der Lader lehnt einen Kunden in `ki_kennzeichnung` ohne Gegenstück in `kunden[]` ab. Gemessen im Stand dieses Zweigs: `regelebenen` Abschnitt 4 kennt `kunden` als Liste von `{"kunde", …}`, aber weder `ki_kennzeichnung` noch eine Pflichtendatei; die Prüfung ist also noch zu bauen (Abschnitt 15.19 des Eigentümers). | Fassung des Katalogs; Fälle `v-…` und `p-…` |
| K2 | `regelebenen` | Die Pflichtendatei `regelebenen::pflichten::datei` liegt in der Sitzung neben der Regeldatei des Gate, mit denselben Rechten, RFC 8785. Sie hat vier Felder in der Reihenfolge `entwurf_sperrt`, `entwurfsmarkierung`, `fassung`, `ki_kennzeichnung`. alt: drei Felder. | Fall `p-fail-closed` |
| K3 | `regelebenen` | Der Lader setzt die neuen Regeln um: Werte der Sperrliste mindestens 3 Zeichen; Doppel in `push_tor.zielrepos` und Schlüssel in `push_tor.repo_projekte` ohne Groß- und Kleinschreibung abgelehnt; Trailer-Namen ohne Doppel ohne Groß- und Kleinschreibung; Muster ohne `<` und `>`; `push_tor.projekte` nur auf der Ebene `firma`. Jeder Wert unterhalb von `firma` ist `ebenen.ebene_gesperrt`. | Fälle `v-…`; Fälle des Eigentümers in `faelle-setzen/` (Abschnitt 15.17) |
| R1 | `regelebenen`, `protokollzeile` | Jede angenommene Änderung von `export_tor.entwurf_sperrt`, `export_tor.identitaeten` und `export_tor.trailer_verboten` schreibt die Zeile `regel.geaendert` in die Kette. Das Abschalten der Sperre und das Leeren einer Liste sind damit sichtbar. Ob `regelebenen` das für jeden Schlüssel des Katalogs schon tut, bestätigt der Eigentümer des Katalogs: Der Text von Abschnitt 15.6 sagt „jede Prüfung von `setzen` ergibt eine Zeile“ (angenommen wie abgelehnt) mit `alt` und `neu` als Prüfsumme über `{"schluessel", "wert"}`; ein Klartext von Schlüssel oder Wert steht nie in der Zeile. Das ist hergeleitet, nicht für diese Schlüssel gemessen. Ein eigenes Feld für den Schlüssel in der Zeile bräuchte Vertrag `protokollzeile` (Abschnitt 6.6); diese Fassung verlangt es nicht. | Stand des Eigentümers; Fälle des Eigentümers zu `setzen` |
| T6 | `start` | Der Host holt die Arbeit eines Agenten nur nach `refs/agenten/<name>/` im Repo der Person, nie in einen ihrer Zweige. | Vertrag `start`; Abschnitt 13.3 (Weg G) |
| T1 | `start` | `--repo` ist das Repo der Person (alt: das Repo mit dem Worktree des Agenten). Der Starter gibt dem Agenten `core.hooksPath`, `gc.auto=0` und `maintenance.auto=false` über `GIT_CONFIG_COUNT` (Abschnitt 13.3), nimmt dafür denselben Ordner wie für `--hookordner` (alt: er setzt `core.hooksPath` per `git config --worktree`), ruft `einrichtung-pruefen` und startet bei rc ungleich 0 nicht. Dieser Starter ist in `crates/lauf` noch nicht gebaut. Bis dahin gilt der gebaute Starter, den die Startprüfung seit dem 15.12.2026 ablehnt (Abschnitt 13.3, „Übergang“): Der Starter („Lauf starten“, Schritt 6g, nur mit dem Schlüssel `ausfuhrtor` in `/etc/werkbank/lauf.json`) schreibt `<git>/worktrees/<name>/config.worktree` mit festen Bytes (neue Datei, dann Umbenennen, dann Rücklesen; nie `git config --worktree`), setzt die Schlüssel der Sitzung in `<git>/config`, ruft `einrichtung-pruefen` für den Worktree des Agenten und für jeden Worktree des Menschen und startet bei rc ungleich 0 nicht (69 `lauf.hookpfad_fehlt` beziehungsweise `lauf.mensch_hookpfad_fehlt`). Der Starter setzt `core.hooksPath` damit auch im Worktree des Menschen voraus; Abschnitt 13.6 bleibt der Weg des Menschen. Gebaut in `crates/lauf/src/git_ordner.rs` (alt: nicht gebaut). Fehlerszenario: Ohne T1 läuft kein Hook, wenn niemand `core.hooksPath` setzt; der Agent committet und pusht dann ohne `pre-commit` und `pre-push`, und nur der Server (A160) prüft. alt: „Der Starter setzt `core.hooksPath` per `git config --worktree`, ruft `einrichtung-pruefen` und startet bei rc ungleich 0 nicht.“ | Fall `e-einrichtung`; Vertrag `start`, Abschnitt „Git-Ordner eines verknüpften Worktrees“ |
| T2 | `start` | Projekt und Kunde der Sitzung (Vertrag 1) liegen für den Hook lesbar und für den Agenten nicht schreibbar neben der Regeldatei des Gate. Der Start entfernt `GIT_CONFIG_*` aus der Umgebung des Harness und setzt danach nur die sieben Variablen aus Abschnitt 13.3 (alt: ohne den zweiten Halbsatz). | Vertrag `start`; Abschnitt 13.3 (Projekt ohne Sitzung) |
| T3 | `start` | Die Identität, unter der eine Sitzung committet, stammt aus der Anmeldung des Menschen und nicht aus einer Datei, die der Agent schreibt. Ohne das prüfte Stufe 18 eine Angabe, die der Agent selbst gesetzt hat (OPEN 20). | Vertrag `start`; OPEN 20 |
| T4 | `start` | Aus einem Projektschlüssel folgt der Kunde nach Vertrag 1. Gemessen: `rust/spec/start/README.md` (Zeile 68) kennt `kunde` nur je Sitzung als Pflichtfeld der Startdatei, keine Zuordnung Projekt zu Kunde; der Hook ohne Sitzung braucht sie (Abschnitt 13.3, OPEN 22). | Vertrag `start` |
| T5 | `paket` | Das Paket legt `pre-push`, `pre-commit` und `hook.json` in den Hookordner der Installation, für das Konto des Agenten nicht schreibbar (Abschnitte 13.3, 13.4). Ohne `pre-commit` lehnen Startprüfung und beide Hooks mit `et.hook_fehlt` ab. Gemessen im Stand dieses Zweigs: Der Vertrag `paket` nennt den Hookordner noch nicht; die Änderung liegt bei dessen Inhaber. | Vertrag `paket`; Fall `e-einrichtung` |
| T7 | `start` | „Lauf starten“ ändert die Konfiguration des Menschen nie selbst. Es liest `core.hooksPath` und `werkbank.agentenrefs` aus `<git>/config` außerhalb des Einschlusses mit fester Umgebung. Fehlt einer der Werte, startet es nicht, und die Meldung nennt `wb-export-tor einrichtung-umstellen --hookordner <hookordner> --repo <worktree> --hookpfad-setzen`. Ohne `erlaubt` oder `ohne-anker` in `werkbank.agentenrefs` schreibt der Host nichts unter `refs/agenten/`. | Vertrag `start`; Fall `u-umstellen` |
| S1 | `stelle` | Die Freigabe-Funktion liefert `{kennung, hash, ziel, zweig}` nur auf den Nachweis eines Menschen (Abschnitt 6) und legt sie für den Hook in der Sitzung ab; der Agent kann sie nicht schreiben. | Fall `a160-umgehungswege`; OPEN 15 |
| S2 | `stelle` | Der Aufrufer `mensch` oder `agent` ist gemessen (Abschnitt 3), nie aus dem Ergebnis gelesen. | Fall `a78-abnahme`; bestätigt durch Vertrag `stelle` Abschnitt 17 (Stufe 2 erlaubt `entwurf.abnehmen` nur `mensch`) |
| H1 | `halter` | Zugangsdaten zu Zielrepos hält der Halter; der Agent liest sie nicht. Das schützt im Endprodukt zusammen mit dem Server. | Vertrag `halter`; OPEN 16 |
| P1 | `protokollzeile` | Die Arten `pushtor.entschieden` und `entwurf.abgenommen` kommen in das Register, geschlossene Form wie Abschnitt 11. Die Zeile `regel.geaendert` (Annahme R1) steht dort schon (Abschnitt 6.6). | Fälle `s-protokoll`, `a78-abnahme`, `i-ausgabe`; für `entwurf.abgenommen` bestätigt durch Vertrag `protokollzeile` Abschnitt 6.12 |

## 16. Fälle und Prüfer

| Pfad | Inhalt |
|---|---|
| `README.md` | dieser Vertrag |
| `export-tor.schema.json` | Schema der Optionen, der Pflichtendatei, der Fälle und der Erwartungen |
| `bau-faelle.py` | Erzeuger der Fälle: `python3 -I rust/spec/export-tor/bau-faelle.py` |
| `pruefen.py` | Prüfer: `uv run --offline --no-project --with jsonschema==4.26.0 python -I -B rust/spec/export-tor/pruefen.py` |
| `faelle/<name>.json`, `erwartet/<name>.json` | je Fall ein Paar; das Crate `exporttor` besteht sie (`tests/faelle.rs`), die Befehle der Schritte prüft `gate` (`tests/push.rs`); den Fall `a78-abnahme` läuft auch das Crate `stelle` (`tests/abnahme.rs`) |
| `faelle-ausstehend/`, `erwartet-ausstehend/` | der Fall `a83-echte-texte`, rot, weil drei gewöhnliche Zeilen weiter treffen (OPEN 9; Menge `AUSSTEHEND` in `bau-faelle.py`, Liste `NICHT_GEBAUT` in `tests/faelle.rs`); ein künftiger Fall ohne gebauten Anschluss käme ebenfalls hierher. alt: leer; davor zwölf Fälle für Hook, Modul `push` und Startprüfung |

**Form.** Ein Fall hat `beschreibung`, `anforderungen`, `art` (`aussentest`, `funktion` für eine Bibliotheksfunktion, `vorgabe` für
eine Datei der Optionen), `seite`, `stufe`, `kriterium` (der Fall bildet das Prüfkriterium einer Anforderung ab), `gegenprobe_fuer`
(Codes, die in mindestens einem Schritt trotz eingeschalteter Prüfung nicht kommen dürfen), `optionen`, `pflichten`, `aufbau` und
`schritte`. Die Erwartung hat je Schritt `rc`, `entscheidung`, `code`, `funde` und je nach Seite `ausgeschlossen`, `uebernommen`,
`freigabe`, `gate_code`, `protokoll` (Teilmenge der Zeile), `text`, `zaehlung`, `stdout`, `stderr` oder `stdout_muster`.

**Läufer.** Er ersetzt `{wurzel}` (eigener Testordner), `{hookordner}`, `{repo}`, `{optionen}`, `{agent}`, `{nutzer}` (Nutzer `git`
im Remote), `{ssh}` (der Name `.ssh`, den eine Falldatei nie ganz enthält) und `{sha256:<text>}` durch sha256 hex klein über die
UTF-8-Bytes von `<text>`. Nach einem Schritt über den Hook, der eine Freigabe benutzt, prüft er, dass ihre Kennung in der Liste
`verbraucht` steht (F1). Ein Schritt mit `"ohne_verbraucht": true` schreibt `hook.json` ohne den Schlüssel `verbraucht` (Fall
`a160-ohne-verbraucht`, Schritte `hook-ohne-liste` und `hook-ohne-liste-mit-freigabe`); ohne `verbraucht` im Schritt fehlt die
Datei (F2). Mit `"tag_objekt": true` ist der letzte Eintrag von `commits` ein annotierter Tag auf dem Kopf (Nachricht, Autor als
Tagger), und gepusht wird das Tag-Objekt (T1, Fall `a81-tag-objekt`); ein Text statt `true` ist der Name im Kopf des
Tag-Objekts (D3), sonst heißt es `tag-quelle`. `teile` verbindet er ohne Trenner zu einem
Text: So steht keine Attrappe eines Geheimnisses am Stück in einer Datei. Für jeden Schritt jedes Falls prüft er zusätzlich, dass
stdout, stderr und die Protokollzeile keinen Wert der Sperrliste, keine Zeile einer Datei mit einem Fund der Stufen 12 bis 14, weder
Name noch Anschrift aus `autor` oder `committer` eines Commits und kein Muster aus `identitaeten` oder Namen aus `trailer_verboten`
enthalten. alt: ohne Name, Anschrift, Muster und Trailer-Namen. `gate_code` ist die Erwartung an das gebaute Gate (Annahmen G1, G2); `code` ist die Entscheidung des Tors über denselben
Inhalt, die im Endprodukt der Server trifft.

**Seite `mensch` (Abschnitt 13.6).** Jeder Schritt baut wie ein Schritt über den Hook Hookordner, `hook.json`, ein Repo mit
Worktree des Agenten (`core.hooksPath` auf den Hookordner), den Verlauf aus `eingabe` und einen Remote hinter der URL
`https://git.example.invalid/team/produkt.git`. Dann ruft er `wb-export-tor push` mit den Wörtern von `aufruf` (Ersetzungen wie
oben, dazu `{url}`) oder ohne `aufruf` mit `--quelle HEAD --ziel refs/heads/<ziel.zweig>` und der URL. Er prüft rc, stdout und
stderr wie im Schritt über den Hook; `stdout` und `stderr` der Erwartung nennen die kurze Zeile und die Zeile vor dem Push, mit
`{kopf}` für den Hash des Kopfs. Dazu prüft er den Kopf des Remotes: der Hash nach rc 0, sonst unverändert. Nach jedem Schritt prüft er, dass Refs, Konfiguration und Objektordner des Repos
unverändert sind und kein Wegwerf-Ordner des Befehls übrig ist. Felder: `konto_selbst` (`hook.json` nennt die eigene uid des
Läufers), `angriff` (wie beim Hook; die Gegenprobe läuft im Repo des Agenten, und der Befehl darf das Programm nicht starten,
`koeder.git` bekommt keinen Ref), `objekt_tauschen` (`pre-push` des Hookordners überschreibt vor dem Hook jede lose Objektdatei des
Repos mit Unsinn), `ziel_fehlt` (der Remote hinter der URL antwortet nicht), `ziel_voraus` (der Zweig des Remotes steht auf einem fremden Commit)
und `hookpfad` (`core.hooksPath` des Repos zeigt auf einen anderen Ordner).

**Seite `commit` (Abschnitt 13.3, Hook `pre-commit`).** Jeder Schritt baut Hookordner, `hook.json` und ein Repo mit einem leeren ersten
Commit; `pre-commit` des Hookordners ruft `wb-export-tor hook pre-commit`. Die Dateien von `vorher` legt er vor diesem Hook in einen
Commit `Vorher`; mit `verknuepft` arbeitet der Schritt in einem verknüpften Worktree `{wurzel}/nebenbaum` mit demselben `core.hooksPath`.
Dann schreibt er die Dateien von `gestagt`, fügt sie mit `git add` hinzu, schreibt die Dateien von `im_baum` ohne `add` in den
Arbeitsbaum, löscht die Pfade von `entfernt` im Arbeitsbaum und ruft `befehl` (Wörter ohne Anführungszeichen) mit dem echten git.
alt: ohne `vorher`, `verknuepft` und `entfernt`. Jeder Prozess eines Schritts findet als `git` ein Programm des Läufers, das
`GIT_EXEC_PATH` auf den Exec-Ordner mit dem https-Ersatz setzt und das git aus `PATH` startet, weil jeder git-Aufruf des Hooks seine
Umgebung leert (Absatz „Feste Umgebung jedes git-Aufrufs“). Seit dem 15.12.2026 nennt `hook.json` jedes Schritts dieses Programm
im Schlüssel `git`, weil der Hook kein git über den Namen startet; Programm und Ordner erfüllen die Regeln des Hookordners für das
Konto des Schritts. alt: `GIT_EXEC_PATH` stand in der Umgebung jedes Prozesses. Er prüft rc, stdout und stderr des Hooks wie im Schritt über `pre-push` und dass `HEAD` nur nach rc 0 weiterrückt.
Den Befehl prüft zusätzlich `gate` (`tests/push.rs`): Er muss durchgehen. Mit `umgebung` bekommt der Befehl diese Variablen
(`{hookordner}` ersetzt), und `core.hooksPath` in `<git>/config` nennt einen Ordner, den es nicht gibt.

Ein Schritt über den Hook mit `refs` setzt diese Refs vor dem Push auf den Kopf; `quelle` nennt, was er statt `HEAD`
pusht, einen lokalen Ref oder mit `<hash>` und `<hash-kurz>` den Hash des Kopfes; `symbolisch` legt symbolische Refs an, `abgehaengt`
löst `HEAD` vom Zweig (Fall `h-agentenref`). Auf der Seite `mensch` gilt `refs` ebenso, und `alternates` legt `objects/info/alternates` an.

**Seite `einrichtung` (Abschnitt 13.4).** Der Name des Schritts bestimmt den Aufbau. `stderr` der Erwartung nennt den ganzen Text mit der
Zeile des Grunds; ohne das Feld ist es nur die Zeile des Codes.

**Seite `umstellung` (Abschnitt 13.7).** Jeder Schritt baut in einem eigenen Testordner `{wurzel}` den Hookordner mit `hook.json`
(ein anderes Konto als der Läufer, außer mit `konto_selbst`), den Inhalt von `lauf.json` mit `ausfuhrtor.hookordner` auf den Hookordner
(`lauf`: `fehlt`, `ohne-schluessel`, `anders` mit `{wurzel}`, `verweis` mit einem Verweis auf den Hookordner) und ein Repo
`{wurzel}/repo` mit einem Commit, dessen `config` Modus 0644 und dessen `.git` Modus 0755 hat, außer mit `umask`. Das Programm liest immer
`/etc/werkbank/lauf.json`, und diese Datei schreibt kein Test. Darum ruft der Läufer je Schritt in einem eigenen Prozess die
Bibliothek mit diesem Inhalt auf (`exporttor::umstellen_mit`), nicht das Programm. Diese Funktion gibt es nur mit
dem Merkmal `pruefbau`, darum laufen die Fälle dieser Seite nur damit. Ohne das Merkmal decken Unit-Tests den Ablauf ab.
`tests/naht.rs` zeigt, dass der Befehl keine Variable der Umgebung liest und die Funktion im Auslieferbau fehlt. `lage` ändert es: `einfach` (nichts), `verknuepft` (`--repo` nennt den verknüpften Worktree `{wurzel}/zweig`), `sparse`
(`extensions.worktreeConfig` an, `config.worktree` nur mit `core.sparseCheckout`), `kein-repo`,
eine Sperre (`include`, `includeif`, `config-verweis`, `hookpfad-config-worktree`, `hookpfad-worktree`, `alternates`, `http-alternates`,
`untermodul`, `gitlink`), `alternates-leer` (beide Dateien leer), `hookpfad-zweimal` (`core.hooksPath` erst `/eigene`, dann der
Hookordner), `geteilt` (`core.sharedRepository = group`, `.git` 0775, `config` 0664),
`umask` (`git init` mit umask 002: `.git` 0775, `config` 0664, und der Befehl läuft mit umask 002; alt: nur die `config` auf 0664 gesetzt), `ordner-schreibbar` (`.git` 0777), `config-schreibbar` (Modus 0646) oder `config-lock`. `konfiguration` setzt
vorher Schlüssel in der `config`. In `{wurzel}`, dem Startordner jedes Aufrufs, liegt eine kaputte Datei `.git` (`gitdir: fehlt`). Im
Repo steht `maintenance.auto = false`: Sonst änderte die Wartung im Hintergrund die Dateien, die der Läufer vergleicht. Er ruft erst
jeden Aufruf aus `vorlauf` (rc 0 erwartet), dann `aufruf` oder ohne `aufruf` `einrichtung-umstellen --hookordner {hookordner} --repo
{repo} --hookpfad-setzen`. `stdout` und `stderr` der Erwartung sind exakt; `{repo}`, `{git}` (`{wurzel}/repo/.git`), `{wurzel}` und
`{hookordner}` setzt er ein. Danach prüft er:

- in jedem Schritt: jede Datei unter `{wurzel}/repo` und `{wurzel}/zweig` außer `{git}/config` unverändert, kein Wegwerf-Ordner übrig;
- nach rc 0 mit dem Schalter: die `config` trägt die zwei Schlüssel mit den Werten der Antwort, jeder andere ist gleich, ihr Modus ist 0644, der von `{git}` 0755, und `einrichtung-pruefen` endet
  für `{repo}` mit 0;
- sonst: Bytes und Modus der `config` und Modus von `{git}` unverändert.

**Prüfer.** Er prüft Paarung, strenges JSON, Schema, Codes je Seite, rc je Code, Entscheidung, Funde gegen Eingabe und Sperrliste,
Abdeckung (jede Anforderung mit einem Kriteriumsfall, jeder Code außer `et.intern` mit einem Fall und einer Gegenprobe), Beispielwerte
(keine Mailadresse außer mit der Domain `example.invalid`, keine IP-Adresse außerhalb der Dokumentationsnetze, Hosts auf `.invalid`
oder `.example`, Hash als Wiederholung, kein Text in Form eines Geheimnisses) und dass jeder hier genannte Fall existiert. Er rechnet
die Funde der Stufe 18 aus den Regeln von Abschnitt 9.7 selbst nach (Muster, Trailer-Block) und vergleicht sie mit der Erwartung jedes
Schritts. Er endet mit Exit 0 nur bei 0 Fehlern. alt: keine Mailadresse; die Funde der Stufe 18 gab es nicht.

### Zusagen und ihre Fälle

| Nr | Zusage | Fälle |
|---|---|---|
| Z1 | Vorgabe: ohne Zielrepo greift das Tor bei keinem Inhalt ein (A84). | `a84-vorgabe-leer` |
| Z2 | Ein Zielrepo wird an der Normalform erkannt: https, ssh, `.git`, Groß- und Kleinschreibung, Port; nie am Ordnernamen, nie an einem ähnlichen Remote. | `a84-url-formen`, `a84-aehnliche-url`, `a84-ordnername` |
| Z3 | Nicht abbildbar und Liste nicht leer: Das Tor greift; bei leerer Liste nicht. | `a84-nicht-abbildbar`, `a84-nicht-abbildbar-leer` |
| Z4 | Z1 nimmt an, Z2 nimmt verbotenen Inhalt nie an, auch nicht mit `--no-verify`; sauberer Inhalt geht durch (A84). | `a84-z1-z2` |
| Z5 | Ein eigener Hook des Agenten in `.git/hooks` hebelt das Tor nicht aus; der Hook fängt auch Pushes eines Menschen. | `h-eigener-hook`, `h-push-ausserhalb` |
| Z6 | Der Hookordner ist nicht schreibbar, und die Konfiguration des Git-Ordners steht dem Hookpfad nicht entgegen (Z76); sonst startet die Sitzung nicht. alt: `core.hooksPath` zeigt dorthin. | `e-einrichtung` |
| Z7 | Das Gate weist `--no-verify` bei Push und Commit, Überschreibungen der Hooks, `GIT_CONFIG_*` und unlesbare Pushes ab, je mit eigenem Code; gewöhnliche Befehle lässt es durch. alt: ohne Commit. | `g-no-verify`, `g-commit-no-verify`, `g-hookpfad`, `g-git-config-env`, `g-unklar`, `g-erlaubt` |
| Z8 | Der Export schließt die sechs Arten aus; ein Push mit Agenten-Datei wird abgelehnt (A80). | `a80-export-sechs-arten`, `a80-push-agentendatei`, `a80-gross-klein`, `a80-harness-dateien`, `a80-aehnliche-namen`, `a80-geloescht` |
| Z9 | Die Sperrliste trifft Name, Host und Kunde mit Datei und Zeile, ohne Groß- und Kleinschreibung, als ganzes Wort, in Pfad, Inhalt, Commit-Nachricht und Binärdatei; leer trifft sie nie (A81). | `a81-drei-eintraege`, `a81-leere-liste`, `a81-wortgrenze`, `a81-gross-klein`, `a81-treffer-im-pfad`, `a81-commit-nachricht`, `a81-binaer` |
| Z10 | Geheimnis und Schlüsselpfad werden vor Export und Push gefunden, Prosa nicht (A82). | `a82-drei-dateien`, `a82-push-token`, `a82-schluesseldatei`, `a82-prosa` |
| Z11 | Fragen an Personen: 10 von 10, höchstens 1 falsch (A83). Ausnahmen von Regel 1 und 2: 7 von 7 Gegenproben treffen, kein Treffer in 8 gewöhnlichen Dateien (`a83-ausnahmen`); eine Erwähnung in einer Commit-Nachricht trifft gewollt (`a83-erwaehnung-commit`). Echte Texte: 3 von 3 Anmerkungen, aber 3 von 7 gewöhnlichen Zeilen treffen weiter (OPEN 9); der Fall wartet. | `a83-testsatz`, `a83-exakt`, `a83-doku-fragezeichen`, `a83-ausnahmen`, `a83-erwaehnung-commit`, `a83-echte-texte` (wartet) |
| Z12 | Branchmodell und Ticket-Schlüssel je Projekt, Vorgabe aus (A152). | `a152-p1-p2`, `a152-alle-commits`, `a152-muster` |
| Z13 | Der Hauptzweig ist nach Vorgabe gesperrt; nur eine Freigabe für genau Hash, Ziel und Zweig geht durch, einmal (A160). | `a160-umgehungswege`, `a160-vorgabe-hauptzweig`, `a160-leere-liste`, `a160-freigabe-passt-nicht` |
| Z14 | Kennzeichnung je Kunde, Vorgabe aus; die Meldung nennt die Datei (A77). Vor dem Commit prüft der Hook `pre-commit` den Index des Commits, auch bei `git commit -a` und mit Pfad; mit A77 aus, ohne Sitzung und für einen anderen Kunden lässt er den Commit durch. alt: ohne den Hook `pre-commit`. | `a77-kennzeichnung`, `a77-orte`, `a77-push`, `a77-vor-dem-commit` |
| Z15 | Entwurfsmarkierung bis zur Abnahme; nur ein Mensch nimmt ab; die Abnahme wird protokolliert (A78). | `a78-markierung`, `a78-abnahme`, `a78-push` |
| Z16 | Pflichtendatei fehlt oder ungültig (auch ohne das Feld `entwurf_sperrt`): fail closed, nur bei eingeschaltetem Tor. | `p-fail-closed`, `p-gueltig`, `p-orte-leer`, `p-feld-fehlt`, `p-entwurf-sperrt-fehlt` |
| Z17 | Kein Ausgang nennt einen Wert der Sperrliste oder eines Geheimnisses, keinen Namen und keine Anschrift aus einem Commit (E2). | `a81-drei-eintraege`, `a81-treffer-im-pfad`, `a82-drei-dateien`, `s-protokoll`, `i-ausgabe` und die Läuferregel für alle Fälle |
| Z18 | Feste Reihenfolge; die Inhaltsstufen sammeln; höchstens 100 Funde. | `s-reihenfolge`, `s-funde-grenze`, `i-ausgabe` |
| Z19 | Aufruf, Eingabe, Größe und Optionen werden vor jeder Inhaltsprüfung geprüft; Fehler sind nie „erlaubt“. | `s-aufruf`, `s-version`, `s-eingabe`, `s-eingabe-gross`, `s-vorgabe-im-lauf`, `v-gueltig-voll`, `v-zielrepo-schema` |
| Z20 | Die Sperre durch einen Entwurf: Vorgabe sperrt, abgeschaltet sperrt nicht, eine Pflichtendatei ohne das Feld ist ungültig; der Schlüssel steht nur in der Pflichtendatei (E7). | `a78-sperre`, `a78-push`, `p-fail-closed`, `p-entwurf-sperrt-fehlt`, `p-entwurf-sperrt-kein-bool`, `p-gueltig-sperre-aus`, `v-entwurf-sperrt-in-optionen` |
| Z21 | Identität: Vorgabe aus; erlaubte und fremde Identität; Autor erlaubt und Committer fremd; Name und Anschrift im selben Eintrag; Merge-Commit; der Hook liest rohe Felder (E8). | `i-vorgabe-aus`, `i-identitaet`, `i-autor-committer`, `i-merge-commit`, `i-hook` |
| Z22 | Trailer: verbotener Trailer im Block mit Groß- und Kleinschreibung abgewiesen; ein Name im Text und ein erlaubter Trailer nicht (E8). | `i-trailer`, `i-merge-commit`, `i-vorgabe-aus` |
| Z23 | Der Hook ohne Sitzung nimmt das Projekt aus `push_tor.repo_projekte`; ohne Zuordnung lehnt er ab, sobald Zielrepos eingetragen sind (OPEN 3). | `r-hook-zuordnung` |
| Z25 | Befunde des Reviews vom 08.12.2026: AWS-Kennung, `ssh-ordner` im Pfad und weitere Schlüsselnamen, UTF-16 mit BOM, Vergleichsform der Sperrliste, Sperrliste in Autor, Committer und Zweig, Pfad ohne Sperrwert in `ausgeschlossen`, weitere Harnesses, Freigabe nur mit Liste `verbraucht`, jeder Ref unter Zweigsperre und A152, Löschpush nur mit Zielprüfung. | `a82-aws-kennung`, `a82-schluessel-im-pfad`, `a82-utf16`, `a81-normalisierung`, `a81-autor-und-zweig`, `a80-sperrwert-im-pfad`, `a80-weitere-harnesses`, `a160-ohne-verbraucht`, `a160-jeder-ref`, `a160-loeschpush` |
| Z26 | Befunde des zweiten Reviews vom 08.12.2026: Skelettform, Kommentar- und Zitatzeichen am Anfang einer Folgezeile und weiches Trennzeichen, annotierte Tags, Freigabe bei fehlender Datei `verbraucht`, Zweignamen nach `git check-ref-format`, Zweigsperre ohne ASCII-Großschreibung. | `a81-skelettform`, `a81-folgezeile`, `a81-tag-objekt`, `a160-ohne-verbraucht`, `a160-refnamen`, `a160-zweig-gross` |
| Z27 | Jeder git-Aufruf des Hooks läuft mit fester Umgebung: kein Programm aus der Konfiguration des Agenten startet (je Weg eine Gegenprobe); der Hauptzweig kommt vom Ziel des Pushs, nie über eine Umleitung des Repos; scheitert die Abfrage, gilt der gepushte Zweig als Hauptzweig. | `h-git-haertung`, `h-hauptzweig-unbekannt` |
| Z28 | Ein Mensch pusht aus dem Worktree eines Agenten mit `wb-export-tor push`: nur mit einer uid außer dem Konto, nie mit Konfiguration, Remote oder Umleitung des Agenten, nur mit eigenen, nachgerechneten Objekten, und der Hook prüft wie bei jedem Push (Abschnitt 13.6). | `m-push`, `m-mensch-fehlt`, `m-repo-konfiguration`, `m-objekt-getauscht`, `m-aufruf`, `m-vorstufen`, `m-push-gescheitert` |
| Z29 | Neue Commits sind die gepushten Commits, die kein Ref des Remotes (`HEAD`, Zweig oder Tag) erreicht, wie das Remote ihn meldet; ein lokaler Ref und ein Ref aus einem anderen Namensraum (`refs/pull/…`) zählt nie; ohne Antwort zählen alle (Abschnitt 13.3, OPEN 21). | `h-neue-commits`, `i-hook` |
| Z30 | Stufe 17 erkennt die Marke in den ersten fünf Zeilen nach Leerraum und Kommentar- oder Auszeichnungszeichen (BOM, `## `, `/// `, Shebang-Zeile, YAML-Front-Matter), gleicht BOM, NFC und CRLF an und nennt die Zeile der Marke; die Marke mitten im Satz, hinter der fünften Zeile, mit Text dahinter, in einer Datei ohne UTF-8 und mit `entwurfsmarkierung` false sperrt nichts (OPEN 28). | `a78-marke-zeilen`, `a78-push`, `a78-sperre` |
| Z31 | Die Ordner über dem Ziel eines Links: Ist `pre-push`, `pre-commit` oder `hook.json` ein Link in einen Ordner unter einem Ordner, den der Agent schreiben darf (ohne Sticky-Bit), ist der Hookordner schreibbar; mit Sticky-Bit oder ohne Schreibrecht nicht. Unter Windows zählt jeder Fehlercode der Antwort von AuthZ außer `ERROR_ACCESS_DENIED` als schreibbar (Abschnitt 13.4). | Unit-Tests `ueber_dem_ziel_von_pre_push` (`crates/exporttor/src/hook.rs`), `urteil_ueber_die_antwort` (`crates/winsys/src/schreibrecht.rs`) |
| Z32 | Im AppContainer urteilt über einen Ordner ohne lesbare Liste das System je Recht der Maske: ein gewährtes Öffnen ist schreibbar, nur Verweigerungen mit `ERROR_ACCESS_DENIED` sind nicht schreibbar, jeder andere Fehler ist schreibbar (Abschnitt 13.4, „Im Hook“). | Unit-Tests `einzelrechte_der_masken`, `urteil_ueber_die_proben` (`crates/winsys/src/schreibrecht.rs`); unter Windows ungelaufen bis zum VM-Fall 15 |
| Z70 | Die Glieder der Kette: Liegt ein Link auf dem Weg von `pre-push`, `pre-commit` oder `hook.json` (auch ein Link auf einen Ordner in der Mitte) in einem Ordner, den der Agent schreiben darf (ohne Sticky-Bit), oder unter einem solchen Ordner, ist der Hookordner schreibbar; mit Sticky-Bit oder ohne Schreibrecht nicht; eine Kette mit mehr als 40 Gliedern oder ein unlesbares Glied ist schreibbar (Abschnitt 13.4, Bau-Vermerk vom 08.12.2026). | Unit-Tests `glied_einer_linkkette`, `glieder_der_kette` (`crates/exporttor/src/hook.rs`) |
| Z71 | Im AppContainer gilt ein Ordner ohne lesbare Liste als schreibbar, wenn schon das Öffnen mit `SYNCHRONIZE \| FILE_READ_ATTRIBUTES` allein scheitert; jede Probe verlangt ihr Recht und diesen Zusatz (Abschnitt 13.4, „Im Hook“). | Unit-Tests `urteil_ueber_die_proben`, `zusatz_ohne_recht_der_maske` (`crates/winsys/src/schreibrecht.rs`); unter Windows ungelaufen bis zum VM-Fall 15 und OPEN 24 (c) |
| Z72 | Die Wurzel im Einschluss: Gehört `/` dem Konto und ist sie nur lesend eingehängt, zählt ihr Besitzer nicht, die Bits für Gruppe und andere schon; schreibbar eingehängt, mit mehr als einer Zeile für `/`, mit unlesbarer oder unklarer Einhängetabelle und bei jedem anderen Ordner des Kontos ist der Hookordner schreibbar (Abschnitt 13.4, Bau-Vermerk vom 08.12.2026). | Unit-Tests `wurzel_des_kontos`, `wurzel_in_der_einhaengetabelle` (`crates/exporttor/src/hook.rs`) |
| Z75 | Form der Hooks unter Windows: Der Hookordner hält `pre-push.exe` und `pre-commit.exe`; ein Eintrag desselben Namens ohne Endung daneben ist `et.hook_ohne_endung` (rc 1; alt: rc 69), nach der Prüfung der Rechte; das Programm erkennt den Hook an seinem Namen (Abschnitte 13.3 und 13.4). Kein Fall in `faelle/`: Der Läufer führt die Startprüfung nur unter POSIX aus, und dort gibt es den Code nicht. | Unit-Tests `hook_dateien_je_plattform`, `name_ohne_endung_neben_der_exe`, `startfehler_nennt_die_datei_ohne_endung` (`crates/exporttor/src/hook.rs`), `hookname_aus_dem_programm` (`crates/exporttor/src/aufruf.rs`), Test `der_name_des_programms_nennt_den_hook` (`crates/exporttor/tests/hookname.rs`); unter Windows ungelaufen (OPEN 24) |
| Z77 | Nur genau die Variablen des Starters halten die Abbildung über `ssh -G` nicht auf; jede andere Variable `GIT_CONFIG*` und jede Variable `GIT_*` ohne UTF-8 macht ein ssh-Ziel nicht abbildbar (Abschnitt 13.3, „Host über ssh“). | `h-ssh-sitzung`; Unit-Tests `umgebung_des_starters_vor_ssh`, `umgebung_vor_ssh_ohne_utf8` (`crates/exporttor/src/hook.rs`) |
| Z82 | Ein `core.sshCommand`, den der Hook nicht sicher lesen kann, ein unklares `GIT_CONFIG_NOSYSTEM` und eine andere Schreibweise von `GIT_SSH_COMMAND` oder `GIT_SSH` machen ein ssh-Ziel nicht abbildbar (Abschnitt 13.3, „Host über ssh“). | Unit-Tests `sshcommand_im_testrepo`, `sshcommand_nicht_gesetzt`, `sshcommand_nach_scope`, `ohne_system_nur_mit_der_variable`, `ssh_programm_und_umgebung`, `umgebung_fuer_git` (`crates/exporttor/src/hook.rs`) |
| Z78 | Ein Push, dessen lokaler Ref unter `refs/agenten/` liegt oder der ohne Ref-Namen (abgehängter `HEAD`, Hash) auf einer Spitze darunter steht, braucht eine Freigabe für genau diesen Push, sonst `et.agentenref`; ein eigener Zweig mit denselben Commits braucht keine und wird wie immer geprüft (Abschnitt 13.3). | `h-agentenref`, `m-vorstufen` (Schritt `quelle-agentenref`); Unit-Tests `stufe_5_agentenref_braucht_eine_freigabe` (`crates/exporttor/src/entscheid.rs`), `namen_der_agentenrefs`, `arbeit_eines_agenten_ohne_namen` (`crates/exporttor/src/hook.rs`), `quelle_unter_refs_agenten` (`crates/exporttor/src/mensch.rs`) |
| Z79 | `wb-export-tor push` lehnt ein Repo ab, das Objekte über `alternates` leiht (Abschnitt 13.6, Stufe 4a). | `m-vorstufen` (Schritt `repo-des-agenten`); Unit-Test `repo_mit_geliehenen_objekten` (`crates/exporttor/src/mensch.rs`) |
| Z76 | Hookpfad der Sitzung und der Person: Die Startprüfung lehnt im Repo der Person einen fehlenden oder anderen `core.hooksPath` in `<git>/config`, jeden in einer `config.worktree`, jedes `include` und `includeIf` und eine unlesbare Konfiguration ab und nennt den Grund (alt: auch `extensions.worktreeConfig` und `rerere.enabled`); der Hook nimmt den Ordner aus `GIT_CONFIG_COUNT` vor dem des Repos (Abschnitte 13.3 und 13.4). | `e-einrichtung`, `a77-vor-dem-commit` (Schritt `sitzungspfad`); Unit-Tests `urteil_ueber_die_config`, `konfiguration_des_git_ordners`, `hookpfad_der_sitzung` (`crates/exporttor/src/hook.rs`) |
| Z73 | Eigenes Konto: Ein Eintrag des Kontos aus `hook.json` ist schreibbar, ein Eintrag von uid 0 genau dann, wenn der Prozess als uid 0 läuft; uid 0 ist nie ein Nachweis des Menschen (Abschnitt 13.4, „Eigenes Konto“; Abschnitt 13.6). | Unit-Tests `eigene_konten`, `einrichtung_ohne_container`, `git_aus_der_hookdatei` (`crates/exporttor/src/hook.rs`), `nachweis_des_menschen` (`crates/exporttor/src/mensch.rs`) |
| Z74 | Ordner des Entwurfs: Gehört er einem eigenen Konto oder ist ein Ordner darüber schreibbar, gilt der Entwurf als offen (Abschnitt 10.3). | Unit-Test `entwurf_offen_eigene_konten_und_ordner_darueber` (`crates/exporttor/src/hook.rs`) |
| Z80 | Vor jedem git-Aufruf im Repo des Agenten steht die Prüfung: Eine gelenkte Datei `.git`, ein `commondir` im Ordner `.git`, ein Include und eine für andere schreibbare `<git>/config` ergeben `et.hookpfad_falsch` mit Grund, und git startet dort nicht; nach der Prüfung bekommt git genau die geprüften Ordner und sucht kein anderes Repo; rot ist beim Befehl `push` auch eingeschaltetes `extensions.worktreeConfig` und eine `config` oder ein `<git>` des Kontos, bei der Startprüfung auch ein Include in `config.worktree`. Die Hooks lehnen ein Include ab, außer im eigenen Klon eines Agenten (Abschnitt 13.3; alt: die Erweiterung war überall rot). | `e-einrichtung`, `m-vorstufen`, `h-include`, `h-include-commit`; Unit-Tests `form_von_git`, `gewoehnlicher_checkout`, `links_zaehlen_nicht`, `inhalt_der_config`, `erweiterung_nur_bei_push`, `include_in_den_hooks`, `rechte_der_config`, `vor_jedem_aufruf`, `git_bekommt_die_geprueften_ordner`, `grund_nach_dem_code` (`crates/exporttor/src/repopruefung.rs`) |
| Z81 | Jeder git-Aufruf in einem Repo läuft ohne Anmeldeprogramm, ohne Signaturprüfung und ohne Nachholen fehlender Objekte; nur `fetch` und `push` im Wegwerf-Repo behalten die Anmeldung des Menschen (Abschnitt 13.3). | Unit-Tests `jeder_aufruf_fest` (`crates/exporttor/src/hook.rs`), `git_im_wegwerf_repo` (`crates/exporttor/src/mensch.rs`) |
| Z24 | Die Formen der neuen Schlüssel: Untergrenze der Sperrliste, Doppel ohne Groß- und Kleinschreibung, Zuordnung, Identitäten, Trailer-Namen. | `v-sperrliste-kurz`, `v-sperrliste-drei-zeichen`, `v-zielrepo-doppelt-gross-klein`, `v-repo-projekte-gueltig`, `v-repo-projekte-schema`, `v-identitaeten-gueltig`, `v-identitaet-ohne-mail`, `v-identitaet-doppelt`, `v-trailer-gueltig`, `v-trailer-form`, `v-trailer-doppelt-gross-klein` |
| Z40 | Stufe 9a lehnt die Wege des Reviews vom 14.12.2026 ab: Rang 1 eine Zuweisung an `GIT_DIR`, `GIT_COMMON_DIR` und `GIT_WORK_TREE` und die globalen Optionen `--git-dir` und `--work-tree`; Rang 2 Entfernen und Umbenennen von `core`, `include` und `includeIf.<…>`, `extensions.worktreeConfig`, `git config --edit` und `-f` auf eine Konfigurationsdatei des git-Ordners; Rang 3 `send-pack` und das Programm `git-push`; Rang 4 `{`, `*`, `?` und `[` außerhalb von Anführungszeichen im Push; Rang 5 ein Wort der Shell vor `-n`, das Programm `git-commit` und `commit-tree`. `git update-ref`, `git -C x commit`, `GIT_AUTHOR_NAME=… git commit` und `git commit -m "Text mit [x]"` laufen weiter (Abschnitt 13.2). | `g-git-config-env`, `g-hookpfad`, `g-no-verify`, `g-unklar`, `g-commit-no-verify`, `g-erlaubt` |
| Z41 | Jeder git-Aufruf des Hooks erhält nur `HOME`, `SSH_AUTH_SOCK`, die Variablen des Repos des Hooks und die festen Werte mit festem `PATH` (alt: auch `PATH` des Agenten); `GIT_SSL_NO_VERIFY` und ein Proxy des Agenten erreichen ihn nicht (Abschnitt 13.3, „Feste Umgebung jedes git-Aufrufs“). | `h-umgebung-erlaubnisliste` |
| Z42 | `pre-commit` prüft A77 auch bei `--amend`, zählt eine Löschung nicht und eine umbenannte Datei als neu, und er läuft im verknüpften Worktree (Abschnitt 13.3). | `a77-vor-dem-commit` |
| Z50 | Stufe 9a lehnt `GIT_EXEC_PATH` und `git --exec-path=<ordner>` mit Rang 1 ab, einen Wert von `-c` oder `--config-env` mit `$`, `` ` ``, `%` oder einem Zeichen der Shell bei jedem Unterbefehl mit Rang 2 (seit dem 15.12.2026; alt: Rang 4) und `http-push` mit Rang 3; `git --exec-path` ohne Wert geht durch (Abschnitt 13.2). | `g-git-config-env` (b14, b15), `g-hookpfad` (b15 bis b17), `g-no-verify` (b10), `g-erlaubt` (b23, b24); Gate G-48 |
| Z53 | `einrichtung-pruefen` verlangt `core.hooksPath` in `<git>/config`, und jeder Eintrag dort nennt den Hookordner; ein Wert in einer `config.worktree` ist rot, ob `extensions.worktreeConfig` an ist oder nicht (Abschnitt 13.4). alt: Es zählte der letzte Wert, den git für den Worktree liest. | `e-einrichtung` (`pfad-falsch-vor-richtig`, `hookpfad-in-config-worktree`, `hookpfad-zweimal`, `worktree-config-aus`); Unit-Test `einrichtung_mit_dem_hookpfad_der_person` |
| Z54 | Jeder git-Aufruf des Crates startet das vertraute git mit absolutem Pfad und festem `PATH`; ohne vertrautes git endet der Aufruf mit `et.intern` (Abschnitt 13.3, „Welches git der Hook ruft“). | Unit-Tests `jeder_aufruf_fest`, `nur_ein_git_des_systems`; Fälle mit https-Remote über den Schlüssel `git` |
| Z55 | Der Schlüssel `git` von `hook.json` gilt nur nach den Regeln des Hookordners, ohne Rückfall auf die Systempfade (Abschnitt 13.3, Bau-Vermerk `hook.json`). | `e-einrichtung` (`git-schreibbar`, `git-fehlt`); Unit-Tests `git_aus_der_hookdatei`, `hook_datei_form` |
| Z56 | Stufe 9a lehnt die weiteren Formen einer Zuweisung an `GIT_DIR`, `GIT_COMMON_DIR`, `GIT_WORK_TREE` und `GIT_EXEC_PATH` mit Rang 1 ab und eine Nennung, die weder liest noch entfernt, mit Rang 4 (Abschnitt 13.2, Rang 1). | `g-git-config-env` (b16 bis b19), `g-unklar` (b11), `g-erlaubt` (b27, b28); Unit-Test `rang_1_weitere_formen`; Gate G-48 |
| Z57 | Stufe 9a lehnt jeden eindeutigen Anfang von `--edit`, `--remove-section`, `--rename-section` und `--file` und jedes Argument von `git config` mit einem Wort der Shell mit Rang 2 ab, `remote-http(s)`, `remote-ftp(s)`, `Git-<unterbefehl>` und `--no-ver^ify` mit Rang 3 (Abschnitt 13.2). | `g-hookpfad` (b18 bis b21), `g-no-verify` (b11 bis b13); Unit-Test `befunde_eines_reviews`; Gate G-48 |
| Z58 | Stufe 9a nimmt eine Befehlsersetzung in `"…"` ganz in das Wort; `git commit -m "$(cat <<'EOF' … EOF )"` geht durch, `-n` nach einer Ersetzung mit eigenen Anführungszeichen nicht, eine Ersetzung ohne sicheres Ende ist frei (Abschnitt 13.2, „Befehlsersetzung in `"…"`“). | `g-erlaubt` (b25, b26), `g-commit-no-verify` (b16); Unit-Tests `befunde_eines_reviews`, `ende_einer_ersetzung`; Gate G-48 |
| Z60 | Ein Mensch stimmt mit `einrichtung-umstellen` einmal zu: Der Befehl setzt Hookpfad und `werkbank.agentenrefs` in der `config` seines Repos und entzieht Gruppe und anderen das Schreibrecht an ihr und an `<git>`, nur mit `--hookpfad-setzen`, nie über einen eigenen Wert, und ändert sonst nichts; `--ohne-anker` ersetzt `erlaubt` nur ausdrücklich und genannt; ein zweiter Aufruf ändert nichts; Include, Hookpfad je Worktree, geliehene Objekte und Untermodule lehnt er ab, ebenso einen anderen Hookordner als den der Installation; die `config` gehört dem Aufrufer (Abschnitt 13.7). | `u-umstellen`, `u-hookpfad`, `u-agentenrefs`, `u-rechte`, `u-geteilt`, `u-gesperrt`, `u-installation`, `u-aufruf`, `u-vorstufen` |

## 17. Gegenproben für den Bau (Mutanten)

Jeder Mutant muss mindestens einen genannten Fall rot machen. Der Katalog nach Vertrag `mutationskatalog` bekommt die Einträge mit dem
Code (A152 verlangt den Eintrag ausdrücklich). Das Crate `exporttor` steht in `MUTANTS_PFLICHT` (E6; `rust/gates.sh`); für jeden Mutanten
aus M1 bis M73, M80 bis M82, M110 bis M118 sowie M120, M121, M123, M124 und M130 gilt 0 MISSED. alt (zwei Stände vor dem Zusammenführen): ohne M110 bis M118; M1 bis M66 und M110 bis M118. alt (zwei Stände vor dem Zusammenführen): M1 bis M73, M80 bis M82 sowie M120 bis M124; M1 bis M73, M80 bis M82 sowie M120, M121 und M130. alt: M1 bis M73, M80 bis M82 sowie M120 und M121. alt (zwei Stände vor dem Zusammenführen): M1 bis M73 ohne M80 und höher; M1 bis M67, M80 bis M82 sowie M120 und M121. alt: M1 bis M69; M1 bis M67 sowie M80 bis M82; davor M1 bis M67 sowie M80 und M81; davor M1 bis M67; davor M1 bis M66; davor M1 bis M59; davor M1 bis M56 und M1 bis M46. alt: Die Aufnahme in `MUTANTS_PFLICHT` war ein Vorschlag (OPEN 1).

**Crate `exporttor`:**

| Nr | Mutant | rot wird |
|---|---|---|
| M1 | eine Art aus der Liste der Agenten-Dateien entfernt (etwa `skills`) | `a80-export-sechs-arten` |
| M2 | Namen der Agenten-Dateien mit Groß- und Kleinschreibung verglichen | `a80-gross-klein` |
| M3 | Agenten-Dateien nur im Export geprüft, nicht im Push | `a80-push-agentendatei` |
| M4 | Sperrliste mit Groß- und Kleinschreibung | `a81-gross-klein` |
| M5 | Wortgrenze der Sperrliste entfernt | `a81-wortgrenze` |
| M6 | Commit-Nachrichten nicht geprüft | `a81-commit-nachricht`, `a83-exakt` |
| M7 | Pfad trotz Treffer im Pfad ausgegeben | `a81-treffer-im-pfad` |
| M8 | Binärdateien übersprungen | `a81-binaer` |
| M9 | Regel `ssh-ordner` oder `schluesseldatei` entfernt | `a82-drei-dateien`, `a82-schluesseldatei` |
| M10 | Inhaltsstufen brechen nach dem ersten Fund ab | `a81-drei-eintraege`, `s-reihenfolge` |
| M11 | Reihenfolge zweier Inhaltsstufen vertauscht | `s-reihenfolge` |
| M12 | Ordnername statt Normalform; Präfix statt Gleichheit | `a84-ordnername`, `a84-aehnliche-url` |
| M13 | Normalform ohne `.git`-, Port- oder Groß-Klein-Regel | `a84-url-formen` |
| M14 | nicht abbildbar heißt „nicht eingetragen“ | `a84-nicht-abbildbar` |
| M15 | Branchmodell oder Ticket-Prüfung entfernt (A152) | `a152-p1-p2` |
| M16 | Ticket nur am letzten Commit geprüft | `a152-alle-commits` |
| M17 | Vorgabe der gesperrten Zweige leer statt `@hauptzweig` | `a160-vorgabe-hauptzweig`, `a160-umgehungswege` |
| M18 | Freigabe ohne Prüfung von Ziel, Zweig oder Hash | `a160-freigabe-passt-nicht` |
| M19 | verbrauchte Freigabe nicht geprüft | `a160-umgehungswege` |
| M20 | fehlende Pflichtendatei als „aus“ gelesen | `p-fail-closed` |
| M21 | Kennzeichnung für die falschen Endungen oder für den falschen Kunden | `a77-orte`, `a77-kennzeichnung`, `a77-push` |
| M22 | Abnahme durch `agent` oder einen nicht gemessenen Aufrufer angenommen | `a78-abnahme` |
| M23 | Wert der Sperrliste in Fund oder Protokollzeile | `s-protokoll` und die Läuferregel |
| M24 | `weitere` nicht gezählt oder mehr als 100 Funde | `s-funde-grenze` |
| M25 | Pflichtendatei gelesen, obwohl das Tor aus ist | `p-fail-closed` (Schritt `fehlt-nicht-eingetragen`) |
| M26 | Stufe 18 bei leerer Liste als „nichts erlaubt“ oder „alles verboten“ gelesen | `i-vorgabe-aus` (Schritt `beide-leer`) |
| M27 | `identitaeten` und `trailer_verboten` gekoppelt: Eine leere Liste schaltet auch die andere Prüfung aus | `i-vorgabe-aus` (Schritte `nur-trailer`, `nur-identitaeten`) |
| M28 | Name ohne Groß- und Kleinschreibung verglichen | `i-identitaet` (Schritt `name-klein`) |
| M29 | Anschrift mit Groß- und Kleinschreibung verglichen | `i-identitaet` (Schritt `mail-gross`) |
| M30 | Name und Anschrift aus verschiedenen Einträgen genügen | `i-identitaet` (Schritt `paar-gemischt`) |
| M31 | Muster als Teilstring statt als ganzer Text, oder `*` als Zeichen | `i-identitaet` (Schritte `erlaubt-muster`, `fremd`) |
| M32 | Committer nicht geprüft, oder Autor nicht geprüft | `i-autor-committer` (Schritte `committer-fremd`, `autor-fremd`) |
| M33 | Nur der erste oder nur der letzte Commit geprüft | `i-autor-committer`, `i-trailer` (Schritte `erster-commit`, `zweiter-commit`) |
| M34 | Merge-Commit übersprungen (im Hook etwa `--no-merges`) | `i-merge-commit`, `i-hook` (Schritt `merge-committer-fremd`) |
| M35 | Trailer-Name mit Groß- und Kleinschreibung verglichen | `i-trailer` (Schritte `gross`, `klein`) |
| M36 | Trailer in jedem Absatz oder als Teilstring statt nur im Trailer-Block und am Zeilenanfang | `i-trailer` (Schritte `im-text`, `absatz-davor`) |
| M37 | Name nur als Anfang verglichen (`Co-authored-bys` trifft) | `i-trailer` (Schritt `aehnlicher-name`) |
| M38 | Einrückung, Leerraum vor dem Doppelpunkt, CRLF oder ein einziger Absatz nicht erkannt | `i-trailer` (Schritte `eingerueckt`, `leerzeichen-vor-doppelpunkt`, `zeilenende-crlf`, `eine-zeile`) |
| M39 | Name, Anschrift, Muster oder Trailer-Name in Fund oder Protokollzeile | `i-ausgabe` und die Läuferregel |
| M40 | Stufe 18 vor Stufe 11 eingeordnet, oder Stufe 18 bricht die anderen Inhaltsstufen ab | `i-ausgabe` (Schritt `inhalt-zuerst`) |
| M41 | Hook liest Identität mit den Formen der `.mailmap` | `i-hook` (Schritt `mailmap`) |
| M42 | `entwurf_sperrt` ignoriert: immer gesperrt oder nie gesperrt | `a78-sperre` |
| M43 | Pflichtendatei ohne `entwurf_sperrt` als „Sperre aus“ gelesen | `p-fail-closed` (Schritt `ohne-sperrfeld`), `p-entwurf-sperrt-fehlt` |
| M44 | Zuordnung Repo zu Projekt mit byte-genauem Vergleich | `r-hook-zuordnung` (Schritt `schluessel-gross-klein`) |
| M45 | Zuordnung schlägt die Sitzung | `r-hook-zuordnung` (Schritt `sitzung-gewinnt`) |
| M46 | Ohne Zuordnung durchgelassen, oder auch bei leerer Liste der Zielrepos abgelehnt | `r-hook-zuordnung` (Schritte `ohne-zuordnung`, `ohne-zuordnung-kein-zielrepo`, `liste-leer`) |
| M47 | AWS-Kennung mit mehr oder weniger als 16 Zeichen, oder ohne Wortgrenze | `a82-aws-kennung` |
| M48 | `ssh-ordner` nur im Inhalt, oder ein Schlüsselname mit `_sk`, `.jks` oder `.p8` entfernt | `a82-schluessel-im-pfad` |
| M49 | UTF-16 mit BOM nicht dekodiert | `a82-utf16` |
| M50 | Vergleichsform ohne NFC, ohne Entfernen der Zeichen ohne Breite oder ohne Leerraumregel; zwei Zeilenumbrüche verbinden | `a81-normalisierung` |
| M51 | Autor, Committer oder Zweig in Stufe 12 nicht geprüft | `a81-autor-und-zweig` |
| M52 | `ausgeschlossen` nennt einen Pfad mit Sperrwert | `a80-sperrwert-im-pfad` und die Läuferregel |
| M53 | eine Datei eines weiteren Harnesses entfernt, oder Pfad ohne Bereinigung | `a80-weitere-harnesses` |
| M54 | Freigabe ohne `--verbraucht` angenommen, oder der Hook trägt den Verbrauch nicht ein | `a160-ohne-verbraucht`, `a160-jeder-ref` (Schritt `hook-tag-freigabe`) |
| M55 | ein Ref ohne Zweig frei von Zweigsperre oder A152 | `a160-jeder-ref` |
| M56 | Löschpush mit Inhalts- oder A152-Prüfung, ohne Zweigsperre, oder Null-Hash an anderer Stelle angenommen | `a160-loeschpush` |
| M57 | ein Wert der festen Umgebung fehlt (eine Variable oder ein `-c`), oder ein git-Aufruf geht an der Funktion vorbei | `h-git-haertung`; Unit-Tests `jeder_aufruf_fest`, `andere_aufrufe_fest` |
| M58 | `ls-remote` im Repo des Agenten statt außerhalb, über ssh mit Argumenten des Agenten, über ssh mit dem einen vertrauten Programm nicht gefragt, oder eine URL außer https und ssh gefragt | `h-git-haertung` (Schritt `insteadof-hauptzweig`); Unit-Test `abfrage_nur_https_und_ssh_mit_einem_programm` |
| M59 | gescheiterte Abfrage als Hauptzweig `main` statt als gepushter Zweig gelesen | `h-hauptzweig-unbekannt` |
| M60 | `push` ohne Nachweis des Menschen, mit dem Konto als uid oder mit uid 0 (alt: oder `SUDO_UID` nicht beachtet) | `m-mensch-fehlt`; Unit-Test `nachweis_des_menschen` |
| M61 | eine Stufe vor dem Push von `push` ausgelassen (Rechte, `core.hooksPath`, Arbeitsbaum, Quelle) | `m-vorstufen` |
| M62 | eine Regel des Aufrufs von `push` gelockert (`:` oder `-` in `--quelle`, Ziel ohne `refs/heads/` oder `refs/tags/`, URL ohne https oder ssh, Option doppelt) | `m-aufruf`; Unit-Test des Aufrufs |
| M63 | `fetch` oder `push` im Repo des Agenten, mit seiner Konfiguration, seinem Remote oder seiner Umleitung | `m-repo-konfiguration` |
| M64 | `alternates` bleibt für Hook und Push, kein eigener Pack, kein Nachrechnen der Hashes oder keine Prüfung der Verbindung | `m-objekt-getauscht`; Unit-Test `kopieren_nur_ganz_und_ohne_alternates` |
| M65 | Antwort von `push` falsch gelesen: Zeile des Hooks, rc, `et.push_gescheitert`, Zeile vor dem Push oder Nutzer der URL gezeigt | `m-push`, `m-push-gescheitert`; Unit-Test der Antwort |
| M66 | Wegwerf-Ordner bleibt, ist für andere lesbar, oder `push` schreibt ins Repo des Agenten | Läuferregel der Seite `mensch` in allen Fällen `m-…`; Unit-Test des Wegwerf-Ordners (auch ein anderer Fehler als ein vorhandener Name) |
| M67 | Menge der neuen Commits: ein lokaler Ref unter `refs/remotes/` schließt aus, eine gescheiterte oder unlesbare Abfrage schließt etwas aus, ein Ref auf ein lokal fehlendes Objekt bricht ab, ein Ref des Remotes schließt nicht aus, ein Ref unter `refs/pull/` schließt aus (Schritt `remote-ref-pull-zaehlt-neu`), oder der alte Hash der Zeile schließt ohne Antwort nicht aus (Schritt `alter-hash-bei-gescheiterter-abfrage`) | `h-neue-commits`, `i-hook` (Schritt `merge-fremder-commit`); Unit-Tests `antwort_von_ls_remote`, `nur_lokale_commits_grenzen` |
| M68 | `pre-commit` liest den Arbeitsbaum statt des Index, oder `GIT_INDEX_FILE` fällt weg | `a77-vor-dem-commit` (Schritte `index-zaehlt`, `commit-a`, `commit-pfad`) |
| M69 | `pre-commit` prüft bei A77 aus, ohne Sitzung oder für einen anderen Kunden, lässt eine fehlende oder ungültige Pflichtendatei als „aus“ durch, prüft die Rechte von `hook.json` nicht, oder `pre-commit` fehlt in der Prüfung des Hookordners | `a77-vor-dem-commit` (Schritte `regel-aus`, `ohne-sitzung`, `anderer-kunde`, `pflichten-fehlt`, `hook-json-schreibbar`), `e-einrichtung` (Schritt `pre-commit-fehlt`); Unit-Test `a77_vor_dem_commit` |
| M70 | Stufe 17 sucht nur in der ersten Zeile, in weniger oder in mehr als fünf Zeilen, oder zählt die Zeilen falsch (CR trennt eine Zeile, eine leere Zeile zählt nicht) | `a78-marke-zeilen` (Schritte `shebang-zeile-1`, `front-matter-zeile-4`, `zeile-5`, `zeile-6-nicht`, `crlf`); Unit-Tests `die_marke_steht_in_den_ersten_fuenf_zeilen`, `die_erste_zeile_ist_die_marke` |
| M71 | Ein Zeichen des Vorspanns fehlt (`#` nur einmal, `///`, `//!`, `/*!`, `%`, `>`, `'`) oder eine Folge von Zeichen wird nicht zerlegt, oder eine unbekannte Zeichenfolge davor gilt als Vorspann | `a78-marke-zeilen` (Schritte `doppeltes-kreuz`, `doc-kommentar`, `front-matter-zeile-4`); Unit-Test `jedes_zeichen_des_vorspanns_zaehlt` |
| M72 | BOM oder NFC werden nicht angeglichen, ein BOM mitten im Text zählt, oder CRLF wird nicht wie LF behandelt | `a78-marke-zeilen` (Schritte `bom`, `nfd`, `crlf`); Unit-Tests `vorspann_bom_shebang_und_front_matter`, `nfc_und_crlf` |
| M73 | Die Marke mitten im Satz oder mit Text dahinter gilt als Marke, ein Schlusszeichen ist nicht erlaubt oder zwei sind erlaubt, oder der Fund nennt stets die Zeile 1 | `a78-marke-zeilen` (Schritte `mitten-im-satz`, `text-hinter-der-marke`, `front-matter-zeile-4`, `zeile-5`); Unit-Tests `die_marke_mitten_im_satz_zaehlt_nicht`, `hinter_der_marke_nur_leerraum_oder_ein_schlusszeichen`, `kennzeichnung_je_kunde_und_entwurf` (Zeile des Fundes) |
| M80 | Ordner über dem Ziel von `pre-push`, `pre-commit` oder `hook.json` nicht geprüft, nicht für jede der drei Dateien, oder mit der vollen Maske statt der Regel für Ordner darüber (Sticky-Bit) | Unit-Test `ueber_dem_ziel_von_pre_push` |
| M81 | Ein Fehlercode der Antwort von AuthZ außer `ERROR_ACCESS_DENIED` als „nicht schreibbar“ gelesen, oder `ERROR_ACCESS_DENIED` als Fehler | Unit-Test `urteil_ueber_die_antwort` (Crate `winsys`) |
| M82 | Probe im Container: ein Recht der Maske fehlt oder ist mehrfach, ein gewährtes Öffnen zählt nicht, ein anderer Fehler als `ERROR_ACCESS_DENIED` zählt als „nicht schreibbar“, oder keine Probe zählt als „nicht schreibbar“ | Unit-Tests `einzelrechte_der_masken`, `urteil_ueber_die_proben` (Crate `winsys`) |
| M90 | Ein git-Aufruf des Hooks behält eine Variable außerhalb der Erlaubnisliste (`GIT_SSL_NO_VERIFY`, `https_proxy`, `GIT_EXEC_PATH`), oder die Liste gilt außerhalb jedes Repos nicht | `h-umgebung-erlaubnisliste`; Unit-Tests `umgebung_fuer_git`, `jeder_aufruf_fest` |
| M91 | Die Variablen des Repos fallen im Repo des Hooks weg (`GIT_INDEX_FILE` von `pre-commit`), oder `XDG_CONFIG_HOME` fehlt beim Lesen wie der Push | `a77-vor-dem-commit` (Schritte `commit-a`, `commit-pfad`); Unit-Test `umgebung_fuer_git` |
| M92 | Der Zitierschlüssel von A83 hängt an der letzten Klammer statt an der Anzahl der Klammern | Unit-Test `zitierschluessel_in_eckigen_klammern` |
| M93 | `pre-commit` liest eine Löschung als Fund, eine Umbenennung nicht als neue Datei, oder `--amend` und der verknüpfte Worktree laufen ohne Prüfung | `a77-vor-dem-commit` (Schritte `loeschen`, `umbenennen`, `amend-ohne-kennzeichnung`, `verknuepft-ohne-kennzeichnung`) |
| M102 | Nur der erste oder nur der letzte Wert von `core.hooksPath` zählt (alt: der erste statt des letzten), oder der Vergleich mit dem Hookordner entfällt | `e-einrichtung` (`pfad-git-hooks`, `pfad-falsch-vor-richtig`, `hookpfad-zweimal`); Unit-Test `einrichtung_mit_dem_hookpfad_der_person` |
| M104 | Ein git-Aufruf startet `git` über den Namen oder behält `PATH` des Agenten, ein git des Kontos oder in einem für das Konto schreibbaren Ordner gilt als vertraut, oder ohne vertrautes git läuft der Aufruf weiter | Unit-Tests `jeder_aufruf_fest`, `nur_ein_git_des_systems`, `umgebung_fuer_git` |
| M105 | Der Schlüssel `git` von `hook.json` gilt ohne Prüfung, eine rote Prüfung fällt auf die Systempfade zurück, oder der Schlüssel wird nicht gelesen | `e-einrichtung` (`git-schreibbar`, `git-fehlt`); Unit-Tests `git_aus_der_hookdatei`, `hook_datei_form` |
| M110 | Der Besitzer von `<git>/config` nicht mit dem Aufrufer verglichen, oder eine nicht messbare Kennung gilt als gleich | Unit-Test der Sperren |
| M111 | Eine Stufe vor den Sperren ausgelassen (vertrautes git, `hook.json`, Rechte, Schlüssel `git`, Git-Ordner) oder der Git-Ordner eines verknüpften Worktrees falsch gefunden | `u-vorstufen`, `u-umstellen`; Unit-Test des gemeinsamen Ordners |
| M112 | Eine Sperre nicht erkannt (auch `core.sharedRepository`, mit eigenem Code), eine harmlose `config.worktree` gesperrt, mit anderem Befund oder Pfad gemeldet, oder der Befehl entfernt den Eintrag | `u-gesperrt`, `u-geteilt`; Unit-Tests der Sperren |
| M113 | Ohne den Schalter etwas geschrieben, oder ein fehlender Punkt nicht genannt | `u-umstellen`, `u-hookpfad`, `u-agentenrefs`, `u-rechte` (Schritte `…ohne-schalter`) |
| M114 | `erlaubt` ohne `--ohne-anker` ersetzt oder `ohne-anker` ohne Anzeige behandelt, einen eigenen Hookpfad (auch vor dem richtigen Eintrag, auch relativ) oder einen anderen Wert von `werkbank.agentenrefs` überschrieben, oder vor der Ablehnung schon etwas geändert | `u-hookpfad`, `u-agentenrefs`; Unit-Test der Werte |
| M115 | Schreibrecht an `<git>` oder `<git>/config` nicht entzogen, nicht genannt, oder andere Bits geändert; ein gescheitertes Schreiben als Erfolg gemeldet | `u-rechte`; Unit-Test des Schreibrechts |
| M116 | Ein Aufruf von git ohne die festen Werte, oder `git config --file` läuft im Startordner des Aufrufers | Unit-Test der festen Werte; jeder Fall `u-…` (kaputte Datei `.git` im Startordner) |
| M117 | Eine Regel des Aufrufs gelockert (relativer Pfad, Option doppelt, Schalter doppelt oder mit Wert, `--ohne-anker` allein) | `u-aufruf`; Unit-Test des Aufrufs |
| M118 | Den Hookordner der Installation nicht verglichen, ohne Auflösen von Links verglichen, oder ein fehlender Eintrag gilt als richtig | `u-installation`; Unit-Test des Hookordners der Installation |
| M120 | Glieder der Kette von `pre-push`, `pre-commit` oder `hook.json`: ein Ordner mit einem Glied in der Mitte nicht geprüft, ein Link auf einen Ordner übersehen, `..` oder ein absolutes Ziel falsch aufgelöst, die Ordner über einem solchen Ordner nicht geprüft, die volle Maske statt der Regel für Ordner darüber (Sticky-Bit), die Grenze von 40 Gliedern verschoben, oder ein unlesbares Glied als „nicht schreibbar“ | Unit-Tests `glied_einer_linkkette`, `glieder_der_kette` |
| M121 | Probe im Container: ein gescheitertes erstes Öffnen mit dem Zusatz allein zählt als „nicht schreibbar“, oder der Zusatz teilt ein Bit mit einer Maske | Unit-Tests `urteil_ueber_die_proben`, `zusatz_ohne_recht_der_maske` (Crate `winsys`) |
| M123 | Eigenes Konto: uid 0 zählt auch ohne einen Prozess mit uid 0, oder mit ihm nicht; eine andere uid des Prozesses zählt; oder nur eines der beiden Konten zählt | Unit-Tests `eigene_konten`, `git_aus_der_hookdatei` |
| M124 | Ordner des Entwurfs: ein Ordner eines eigenen Kontos gilt als fremd, die Ordner darüber oder die Ordner mit einem Glied bleiben ungeprüft, oder es gilt die volle Maske statt der Regel für Ordner darüber (Sticky-Bit) | Unit-Test `entwurf_offen_eigene_konten_und_ordner_darueber` |
| M130 | Wurzel im Einschluss: die Ausnahme gilt für einen anderen Ordner des Kontos oder für eine schreibbare Wurzel, sie lässt auch die Bits für Gruppe und andere weg, nur eine der beiden Stellen für `ro` zählt, von mehreren Zeilen für `/` zählt eine, oder eine kaputte Zeile oder unlesbare Tabelle gilt als nur lesend | Unit-Tests `wurzel_des_kontos`, `wurzel_in_der_einhaengetabelle` |
| M140 | Form von `.git`: der Rückverweis `gitdir`, die Lage unter `<git>/worktrees` oder `commondir` im Ordner `.git` nicht geprüft, ein Link angenommen, oder git bekommt einen der drei geprüften Ordner nicht | Unit-Tests `form_von_git`, `gewoehnlicher_checkout`, `links_zaehlen_nicht`, `git_bekommt_die_geprueften_ordner`; `e-einrichtung` (Schritt `git-ordner-leer`) |
| M141 | `<git>/config`: Include oder Rechte nicht geprüft, Erweiterung bei `push` nicht geprüft oder auch bei Startprüfung oder Hook verlangt, Include in `config.worktree` übersehen, nur eines der beiden Merkmale für den eigenen Klon verlangt, ein anderer Wert als `false` als „aus“ gelesen, Besitzer oder Ordner darüber bei `push` weggelassen oder bei der Startprüfung verlangt, `git_befehl` ohne die Prüfung, oder einer der beiden Hooks ohne die Prüfung an seinem Anfang | Unit-Tests `inhalt_der_config`, `erweiterung_nur_bei_push`, `include_in_den_hooks`, `rechte_der_config`, `vor_jedem_aufruf`; `e-einrichtung`, `m-vorstufen`, `h-include`, `h-include-commit` |
| M142 | einer der Werte `credential.helper=`, `core.askPass=`, `log.showSignature=false` oder `GIT_NO_LAZY_FETCH=1` fehlt, oder er gilt auch für `fetch` und `push` im Wegwerf-Repo | Unit-Tests `jeder_aufruf_fest`, `git_im_wegwerf_repo` |
| M131 | Form der Hooks unter Windows: ein Name ohne Endung neben dem Programm zählt nicht, nur als Datei oder nur für einen der beiden Hooks, er zählt vor den Rechten oder auch unter POSIX, der Code endet nicht mit rc 1, die zweite Zeile der Startprüfung fehlt oder steht auch bei einem anderen Code, oder der Name des Programms nennt den falschen oder keinen Hook | Unit-Tests `name_ohne_endung_neben_der_exe`, `startfehler_nennt_die_datei_ohne_endung`, `hook_dateien_je_plattform`, `hookname_aus_dem_programm`, `text_grund_und_rc_nach_der_tabelle`; Test `der_name_des_programms_nennt_den_hook` |
| M143 | ssh: ein nicht lesbarer `core.sshCommand` gilt als nicht gesetzt, der Wert wird an Zeilen oder Tabulatoren geteilt, `GIT_CONFIG_NOSYSTEM` mit `0` oder `false` heißt „ohne System“ oder wird übergangen, eine andere Schreibweise von `GIT_SSH_COMMAND` oder `GIT_SSH` wird übergangen oder als gesetzt gelesen | Unit-Tests `sshcommand_im_testrepo`, `sshcommand_nach_scope`, `ohne_system_nur_mit_der_variable`, `ssh_programm_und_umgebung`, `umgebung_fuer_git` |
| M134 | `refs/agenten/`: ein abgehängter `HEAD`, ein Hash, ein Ausdruck oder ein symbolischer Ref auf die Arbeit geht durch, `HEAD` auf einem eigenen Zweig wird abgelehnt; der Push geht ohne Freigabe durch, oder nur bei einem gesperrten Zweig nicht; eine Freigabe für einen anderen Zweig oder eine verbrauchte zählt; nur der volle oder nur der klein geschriebene Name zählt; ein eigener Zweig mit denselben Commits wird abgelehnt; `push` nimmt eine solche Quelle an | `h-agentenref`, `m-vorstufen`; Unit-Tests `stufe_5_agentenref_braucht_eine_freigabe`, `namen_der_agentenrefs`, `arbeit_eines_agenten_ohne_namen`, `quelle_unter_refs_agenten` |
| M135 | `push` nimmt ein Repo mit `alternates` oder `http-alternates` an, prüft nur eine der beiden Dateien oder nur den Git-Ordner des Worktrees, oder lehnt ein Repo ohne sie ab | `m-vorstufen`; Unit-Test `repo_mit_geliehenen_objekten` |
| M133 | Die Ausnahme für die Variablen des Starters gilt bei einer anderen Zahl, einem anderen Schlüssel, Wert oder Ordner, einer anderen Reihenfolge, einer Lücke oder einer Variable mehr, oder sie gilt nie; eine Variable `GIT_*` ohne UTF-8 wird übergangen | `h-ssh-sitzung`; Unit-Tests `umgebung_des_starters_vor_ssh`, `umgebung_vor_ssh_ohne_utf8` |
| M132 | Hookpfad: eine der Prüfungen (b) bis (d) fehlt, ein Ordner unter dem Repo oder ohne gültiges `.git` geht durch, eine Einstellung der Person ohne Wirkung auf den Hookpfad ist rot, ein fehlender `core.hooksPath` geht durch, gilt nur für den ersten oder letzten Eintrag oder nur für eine der Dateien `config.worktree`; ein relativer Pfad, ein Name ohne Wert oder eine unlesbare Datei geht durch; der Grund fehlt oder nennt die falsche Prüfung; der Hook nimmt den Pfad des Repos vor dem der Sitzung, den ersten statt des letzten oder einen hinter der Zahl | `e-einrichtung` (Schritte `pfad-leer`, `config-erweiterung-an`, `pfad-git-hooks`, `pfad-person-falsch`, `pfad-falsch-vor-richtig`, `pfad-in-config-worktree`, `pfad-in-worktree`, `config-include`, `include-if`, `rerere-an`), `a77-vor-dem-commit` (Schritt `sitzungspfad`); Unit-Tests `urteil_ueber_die_config`, `konfiguration_des_git_ordners`, `hookpfad_der_sitzung` |

**Modul `push` im Crate `gate` (einzeln, weil `gate` in `MUTANTS_PFLICHT` steht):**

| Nr | Mutant | rot wird |
|---|---|---|
| GM1 | Rang 1 (`GIT_CONFIG`) entfernt | `g-git-config-env` |
| GM2 | `GIT_CONFIG` nur in Großschreibung erkannt | `g-git-config-env` (b06) |
| GM3 | Rang 1 nur bei einem Push | `g-git-config-env` (b03, b04, b05) |
| GM4 | `core.hooksPath` mit Groß- und Kleinschreibung verglichen | `g-hookpfad` (b02) |
| GM5 | `include.path` und `includeIf` nicht erkannt | `g-hookpfad` (b06, b07) |
| GM6 | `git config core.hooksPath` nicht erkannt | `g-hookpfad` (b04, b05) |
| GM7 | `--config-env` nicht erkannt | `g-hookpfad` (b03) |
| GM8 | Abkürzungen von `--no-verify` nicht erkannt | `g-no-verify` (b03) |
| GM9 | nur der erste git-Aufruf eines Befehls geprüft | `g-no-verify` (b05) |
| GM10 | Wörter in Anführungszeichen nicht erneut zerlegt | `g-no-verify` (b07), `g-hookpfad` (b08) |
| GM11 | `$`, `` ` `` oder unbekannter Unterbefehl gelten als erlaubt | `g-unklar` |
| GM12 | Rangfolge vertauscht oder ein Treffer in gewöhnlichen Befehlen | `g-git-config-env` (b07), `g-erlaubt` |
| GM13 | `-n` nur allein und nicht im Bündel erkannt, oder der Wert von `-m` als Option gelesen | `g-commit-no-verify` (b03, b04), `g-erlaubt` (b13, b14); Unit-Test `rang_5_commit_no_verify` |
| GM14 | `--` beendet die Optionen nicht, oder `commit --no-verify` nicht erkannt | `g-erlaubt` (b15), `g-commit-no-verify` (b01, b05) |
| GM15 | Rang 1 ohne `GIT_DIR`, `GIT_COMMON_DIR`, `GIT_WORK_TREE`, `--git-dir` oder `--work-tree`, oder einer dieser Namen ohne `=` oder als Teil eines längeren Namens getroffen | `g-git-config-env` (b08 bis b13), `g-erlaubt` (b21, b22); Unit-Test `rang_1_am_anfang_eines_namens` |
| GM16 | Rang 2 ohne Entfernen oder Umbenennen der Abschnitte, ohne `extensions.worktreeConfig`, ohne `--edit` oder ohne `-f` auf eine Konfigurationsdatei, oder ein anderer Abschnitt getroffen | `g-hookpfad` (b10 bis b14), `g-erlaubt` (b19); Unit-Test `rang_2_ueberschreibungen` |
| GM17 | `{`, `*`, `?` oder `[` außerhalb von Anführungszeichen im Push nicht unklar, oder auch in Anführungszeichen | `g-unklar` (b08, b09), `g-erlaubt` (b18); Unit-Tests `zeichen_der_expansion`, `rang_4_unklar` |
| GM18 | Ein Wort der Shell vor `-n` im Commit erlaubt, oder ein Wert in `"…"` abgelehnt | `g-commit-no-verify` (b10 bis b13), `g-erlaubt` (b16, b17); Unit-Test `rang_5_commit_no_verify` |
| GM19 | Das Programm `git-<unterbefehl>` des Exec-Pfads ist kein git-Aufruf | `g-no-verify` (b08), `g-commit-no-verify` (b14); Unit-Test `hilfsfunktionen` |
| GM20 | `send-pack` oder `commit-tree` erlaubt, oder `update-ref` abgelehnt | `g-no-verify` (b09), `g-commit-no-verify` (b15), `g-erlaubt` (b20) |
| GM21 | Rang 1 ohne `GIT_EXEC_PATH` oder `--exec-path=`, oder `--exec-path` ohne Wert getroffen | `g-git-config-env` (b14, b15), `g-erlaubt` (b23); Unit-Test `rang_1_am_anfang_eines_namens` |
| GM22 | Ein Wert von `-c` oder `--config-env` mit `$`, `` ` ``, `%` oder einem Wort der Shell erlaubt oder nicht als Rang 2 gewertet, oder ein gewöhnlicher Wert abgelehnt (alt: Rang 4) | `g-hookpfad` (b15 bis b17, b21), `g-erlaubt` (b24); Unit-Test `werte_der_befehlsebene_mit_ersetzung` |
| GM23 | `http-push` erlaubt | `g-no-verify` (b10); Unit-Test `rang_3_no_verify` |
| GM24 | Eine Form von Rang 1 (`+=`, `:=`, `,`, `env:`, ein Befehl aus der Liste, die setzen) nicht erkannt, eine lesende oder entfernende Nennung abgelehnt, oder eine andere Nennung erlaubt | `g-git-config-env` (b16 bis b19), `g-unklar` (b11), `g-erlaubt` (b27, b28); Unit-Test `rang_1_weitere_formen` |
| GM25 | Ein eindeutiger Anfang einer langen Option von `git config`, ein Wort der Shell in `git config` oder `^` von `cmd` erlaubt, oder ein kürzerer, mehrdeutiger Anfang getroffen | `g-hookpfad` (b18 bis b20); Unit-Tests `befunde_eines_reviews`, `hilfsfunktionen` |
| GM26 | Ein Helfer von curl, `Git-<unterbefehl>` oder `--no-ver^ify` erlaubt, oder `git-` klein nicht mehr als Unterbefehl gelesen | `g-no-verify` (b11 bis b13); Unit-Tests `befunde_eines_reviews`, `hilfsfunktionen` |
| GM27 | Eine Befehlsersetzung in `"…"` endet an der falschen Stelle, ein Here-Dokument oder Kommentar wird nicht übersprungen, oder eine Ersetzung ohne sicheres Ende gilt nicht als frei | `g-erlaubt` (b25, b26), `g-commit-no-verify` (b16); Unit-Tests `ende_einer_ersetzung`, `befunde_eines_reviews`, `grosser_text_in_der_frist` |
| GM28 | `%` oder `@` an der Stelle einer Option von `commit`, oder `@` als Argument von `push` erlaubt | `g-commit-no-verify` (b17, b18), `g-unklar` (b10); Unit-Test `befunde_eines_reviews` |

## 18. Gemessen und hergeleitet

**Gemessen:** Der Prüfer endet am Stand des Commits mit Exit 0; der Erzeuger schreibt die Fälle ohne Unterschied neu (Ergebnis des
Laufs im Bericht zum Zweig). Die Gate-Codes, Stufen und Grenzen des Vertrags `gate` stammen aus dessen README.

**Gemessen (14.12.2026):** git nimmt `pre-commit` und `pre-push` aus `core.hooksPath` in `config.worktree` (Linux mit git 2.55.0 auf
dem Prüfrechner, macOS mit git 2.54.0). alt: „dass git den Hook `pre-push` aus `core.hooksPath` der Datei `config.worktree` nimmt und
`.git/hooks` dann nicht liest“ stand unter „Hergeleitet“. Dass git
den Hook ebenso aus `core.hooksPath` in `<git>/config` nimmt, zeigt der Fall `h-eigener-hook`.

**Hergeleitet** (nicht gemessen): dass git eindeutige Abkürzungen von `--no-verify` annimmt
(alt: hier stand auch, dass `GIT_CONFIG_COUNT` `core.hooksPath` setzen kann; gemessen am 15.12.2026, git 2.54.0: git startet
`pre-commit` aus diesem Ordner, und ein `-c` auf der Befehlszeile kommt danach); dass git für Windows dem Programm im Hookordner dessen Pfad als erstes Wort des
Aufrufs gibt (Abschnitt 13.3; alt: dass git für Windows den Hook über seine eigene Shell startet, seit dem 15.12.2026 gemessen, OPEN 14); dass `git log` mit den Formen
`%an`, `%ae`, `%cn` und `%ce` die Angaben des Commits ohne `.mailmap` liefert (E8); welche Zeilen GitHub, GitLab und andere Hosts als
Trailer lesen (Abschnitt 9.7); dass `regelebenen` für jeden neuen Schlüssel die Zeile `regel.geaendert` schreibt (Annahme R1, aus dem
Text von Abschnitt 15.6 des Eigentümers). Alle Namen, Codes, Grenzen (64 MiB, 100 Funde, 512 und 256 Byte, Rang der Gate-Codes) und die
Regeln der Abschnitte 9 und 13.2 sind Festlegungen (V).

**Gemessen für die Fassung vom 04.12.2026** (Nachtrag): Der Prüfer endet mit Exit 0 (132 Fälle) und rechnet die Funde der Stufe 18 aus
den Regeln von Abschnitt 9.7 nach; der Erzeuger schreibt die Fälle ohne Unterschied neu. Die neuen Fälle laufen gegen keinen Code.

**Gemessen für den Nachtrag vom 04.12.2026** (Index im Fund, Kunde ohne Gegenstück): Der Prüfer endet mit Exit 0 (134 Fälle) und rechnet
`eintrag` in der sortierten Liste nach (Sperrliste nach `art` und `wert`, Trailer-Namen, Byte für Byte); neu sind die Fälle
`a81-sortierte-indizes` und `i-trailer-sortiert`. Gelesen im Lader (Quelltext, nicht gelaufen): `export_sperrliste` und
`export_trailer_verboten` sortieren mit `sort_unstable` auf `String`. alt: 132 Fälle, `eintrag` in der Reihenfolge der Datei.

## OPEN

1. **Entschieden (E6, Entscheid des Orchestrators, 04.12.2026): Crate und Programm.** Eigenes Crate `exporttor` mit Programm
   `wb-export-tor`, und das Crate gehört in `MUTANTS_PFLICHT`. Grund: Hook, Server und Gate vor dem Commit binden dieselbe Bibliothek
   ein (Grundsatz 4), und A152 verlangt einen Mutationslauf. alt: Frage an den Orchestrator mit dieser Empfehlung. Offen bleibt nur
   der Eintrag in `rust/gates.sh` beim Bau des Crates.
2. **Entschieden (Bestätigung, 04.12.2026): Gruppen und `push_tor.projekte`.** Nur die Ebene `firma` setzt den Schlüssel. Grund: Eine
   Gruppe könnte sonst ein Branchmodell lockern. alt: Frage, ob Gruppen Projekte einstellen dürfen.
3. **Entschieden (Abstimmung mit dem Eigentümer des Katalogs, 04.12.2026): Projekt und Kunde für den Hook ohne Sitzung.** Der neue
   Schlüssel `push_tor.repo_projekte` ordnet der Normalform eines Remotes ein Projekt zu (Abschnitt 5); der Kunde folgt aus dem Projekt
   nach Vertrag 1. Ohne Zuordnung lehnt der Hook mit `et.projekt_unbekannt` ab, sobald Zielrepos eingetragen sind (Abschnitt 13.3, Fall
   `r-hook-zuordnung`). alt: Empfehlung ohne Entscheid. Was bleibt, steht in OPEN 22.
4. **Restwege am Gate vorbei** (Abschnitt 13.5): Skriptdatei mit `--no-verify`, Umleitung in `config.worktree`, eigenes git-Programm.
   Empfehlung: Die Pfadregel des Gate schützt den gemeinsamen Git-Ordner (Annahme G5); der Server bleibt im Endprodukt die Sicherung
   (A160); eine Messung im Einschluss prüft die drei Wege, bevor das Tor als „ohne Umweg“ gilt.
   **Stand 14.12.2026 (Entscheid des Vertragsinhabers).** Rang 2 lehnt Entfernen und Umbenennen von `core`, `include` und
   `includeIf.<…>`, jedes Nennen von `extensions.worktreeConfig`, `git config --edit` und `git config -f` auf eine Konfigurationsdatei
   des git-Ordners ab; Rang 1 eine Zuweisung an `GIT_DIR`, `GIT_COMMON_DIR` und `GIT_WORK_TREE` und die globalen Optionen
   `--git-dir` und `--work-tree`; Rang 3 `send-pack`; Rang 5 ein Wort
   der Shell vor `-n`, das Programm `git-commit` und `commit-tree` (Abschnitt 13.2). Offen bleiben, je mit Fehlerszenario:
   (a) Die Konfigurationsdateien ohne git schreiben: `printf` oder ein anderes Programm entfernt `hooksPath` aus `config.worktree`
   oder setzt `extensions.worktreeConfig = false` in `config`; der nächste Commit läuft ohne `pre-commit` und der nächste Push ohne
   `pre-push`. Die Pfadregel des Gate (Stufe 8) fängt das nur, wenn der Pfad im Befehl steht. (b) Ein Klon oder ein neues Repo im
   Arbeitsbaum: `git clone . kopie` oder `git init kopie`; dort gilt kein `core.hooksPath`, ein Commit läuft ohne Hook (gemessen) und
   ein Push von dort ohne `pre-push`. (c) Den Verwaltungsordner `worktrees/<name>` per Shell verschieben oder neu anlegen: git liest
   dann ein anderes oder kein `config.worktree`. (d) `commondir` umlenken: Die Datei `commondir` des Worktrees nennt einen eigenen
   Ordner ohne `core.hooksPath`, wie `GIT_COMMON_DIR` (gemessen auf Linux für die Variable). (e) `git --git-dir` und
   `git --work-tree` als globale Option: geschlossen durch Rang 1 (Entscheid des Vertragsinhabers, 14.12.2026; alt: offen). Offen
   bleiben ein Alias oder eine Funktion der Shell und ein Skript. Die Grenze am Client ist ein Komfort;
   die Grenze ist der Server (A160). Dauerhafte Abhilfe: Der Einschluss bindet die Konfiguration des Repos und `worktrees/` ohne
   Schreibrecht (Antrag an den Inhaber des Vertrags `einschluss`, offen). alt: drei Wege.
   **Stand 15.12.2026.** Die Bindung ist im Vertrag `start` beschrieben (Abschnitt 13.3, „Hookpfad und Bindung des Git-Ordners“);
   (a), (c) und (d) fängt sie im Einschluss. Rang 1 lehnt zusätzlich `GIT_EXEC_PATH` und `--exec-path=<ordner>` ab, Rang 3
   `http-push`, Rang 4 einen Wert von `-c` mit einer Ersetzung. Offen bleiben die Restwege von Abschnitt 13.5, Zusatz: `commit-tree`
   mit `update-ref`, `send-pack` und `http-push`, ein Klon oder ein neues Repo, `GIT_DIR` und `GIT_EXEC_PATH` in einer Skriptdatei
   und Werte der Befehlsebene aus einer Skriptdatei. Die Grenze ist der Server (A160).
5. **Fehlalarme von `gate.push_unklar`.** `git push origin $ZWEIG` und unbekannte Unterbefehle werden abgelehnt. Empfehlung: so lassen
   (fail closed) und die Liste der Unterbefehle aus der Fassung des Pakets erzeugen.
6. **Entschieden und gebaut (Entscheid des Vertragsinhabers, 14.12.2026): `git commit --no-verify`.** Das Gate weist ihn mit dem
   fünften Code `gate.commit_no_verify` in Stufe 9a ab (Rang 5, Abschnitt 13.2; Fälle `g-commit-no-verify`, G-48 des Gate). alt:
   „Wird die Prüfung A77 ein Hook `pre-commit`, braucht `commit --no-verify` dieselbe Abweisung. Empfehlung: einen fünften Code
   `gate.commit_no_verify` mit dem Schritt des Gate vor dem Commit.“
7. **Entschieden und gebaut (Entscheid des Vertragsinhabers, 14.12.2026): Prüfung
   vor dem Commit (A77).** Der Hook `pre-commit` desselben Hookordners prüft A77 über den Index des Commits (Abschnitt 13.3, Absatz
   „Hook `pre-commit`“; Fall `a77-vor-dem-commit`). Die Prüfung beim Schreiben mit `create` im Gate ist nicht Teil des Entscheids; der
   Hook reicht. Offen bleibt der Eintrag von `pre-commit` im Vertrag `paket` (Annahme T5). alt: „Das Gate liest außer der Regeldatei
   keine Datei (Vertrag `gate`, Abschnitt 1). Empfehlung: die Prüfung beim Schreiben mit `create` (voller Inhalt) im Gate und vor dem
   Commit im Hook `pre-commit` desselben Hookordners. Entscheidung beim Eigentümer des Vertrags `gate`.“
8. **Entschieden (E7, Entscheid des Orchestrators, 04.12.2026): Stufe 17 (`et.entwurf`).** Ein nicht abgenommener Entwurf sperrt das
   Zielrepo, weil sonst ein Entwurf ohne Abnahme beim Kunden landet. Vorgabe an; nur ein Admin auf der Ebene `firma` schaltet die
   Sperre ab (`export_tor.entwurf_sperrt`), und das Abschalten schreibt eine Zeile in die Kette (Annahme R1). alt: Frage mit
   dieser Empfehlung. Offen: Der Eigentümer des Katalogs bestätigt, dass `regelebenen` die Zeile für diesen Schlüssel schon schreibt
   (Annahme R1); im Text von Abschnitt 15.6 steht es für jede Prüfung von `setzen`.
9. **Regeln von A83: gemessen am 14.12.2026; entschieden und gebaut am 14.12.2026 (Abschnitt 9.6); Nachmessung unten.** Gemessen auf peer mit dem Beispiel
   `frage_messung` des Crates `exporttor` (Release-Bau vor dem Entscheid vom 14.12.2026):
   `frage_messung <repo> <treffer-datei> 5000`. Es fragt die Bibliothek (`entscheide`, Stufe `et.frage_an_person`), nicht eine Kopie der
   Regeln; die Zahl je Regel kommt aus einer Kopie der vier Muster im Beispiel (kein Treffer blieb ohne Regel: `unklar=0`). Drei
   öffentliche Repos, flach geklont (`--depth 3000`), nur Dateien, die git verfolgt; Binärdateien, Dateien über 4 MiB und Dateien ohne
   UTF-8 oder UTF-16 mit BOM zählen nicht (wie im Tor). Jeder der 120 Treffer ist gelesen und eingeordnet.

   | Repo (Lizenz, Sprache) | Kopf | gelesene Dateien, Zeilen | Commits, Zeilen | Treffer in Dateien (davon Fehlalarm) | Treffer in Commits (davon Fehlalarm) |
   |---|---|---|---|---|---|
   | `https://github.com/tokio-rs/tokio` (MIT, Rust) | `an earlier commit`, 13.12.2026 | 892 von 892, 205 799 | 4927, 24 160 | 8 (4) | 11 (11) |
   | `https://github.com/django/django` (BSD-3-Clause, Python, JavaScript, Doku) | `an earlier commit`, 12.12.2026 | 5728 von 7109, 1 131 452 | 3000, 13 198 | 85 (85) | 8 (8) |
   | `https://github.com/corona-warn-app/cwa-documentation` (Apache-2.0, Doku, Englisch mit deutschen Übersetzungen) | `an earlier commit`, 17.03.2023 | 52 von 80, 9442 | 459, 1295 | 8 (8) | 0 (0) |
   | zusammen | | 6672, 1 346 693 | 8386, 38 653 | 101 (97) | 19 (19) |

   Die Zahl der Commits ist die Zahl, die `git rev-list --count HEAD` im flachen Klon nennt (tokio 4927 trotz `--depth 3000`: git zählt die
   Tiefe je Elternzweig; django 3000; cwa 459, die ganze Geschichte). Alle diese Commits sind geprüft (Obergrenze des Laufs 5000).

   Fehlalarmrate: 116 von 120 Treffern (97 %). Je 1000 Zeilen: tokio 0,02 in Dateien und 0,46 in Commits; django 0,08 und 0,61; cwa 0,85
   und 0. Eine Datei mit Treffer: tokio 8 von 892 (4 davon Fehlalarm), django 47 von 5728 (0,8 %), cwa 1 von 52. Ein Commit mit Fehlalarm: tokio 11 von
   4927 (0,22 %), django 8 von 3000 (0,27 %). Da jeder Treffer den ganzen Push ablehnt, wäre in diesen Repos etwa jeder 440. Commit
   betroffen (19 von 8386).
   Echt sind nur 4 Treffer, alle `TODO(<name>)` in tokio (Regel 2). Dies ist nicht gemessen: Auslassungen (echte Fragen, die kein Muster
   trifft); die Repos sind veröffentlichter Text, kein Entwurf.

   | Ursache der Treffer (nach dem ersten Namen der Zeile gezählt) | Treffer | Regel | Fehlalarm | Beispiel (nachgebildet) |
   |---|---|---|---|---|
   | Name mit `_`: Dekorator (`@override_settings`, `@method_decorator`) oder Zitierschlüssel (`@he_etal2020`) | django Dateien 36, django Commits 5, cwa 8: zusammen 49 | 1 | ja | `# Cache with @lru_cache because the call is slow` |
   | Name aus einem Wort: At-Regel von CSS (`@import` 20, `@keyframes` 3), Doku-Marke von JavaScript (`@class`, `@requires`, `@author`, `@license`), Dekorator (`@property`, `@classmethod`, `@staticmethod`, `@wraps`, `@task`, `@display`, `@setup`) | django Dateien 42, django Commits 1: zusammen 43 | 1 | ja | `@import url("theme.css");` |
   | Name mit `-`: `@font-face` | django Dateien 3 | 1 | ja | `# special casing for a @font-face hack` |
   | Erwähnung einer Person mit Dank oder Bericht in einer Commit-Nachricht | tokio 11, django 2: zusammen 13 | 1 | ja (Grenzfall, siehe unten) | `Thanks to @jonhoo for catching this one.` |
   | `TODO(MSRV 1.87)` und `TODO(MSRV future)`: eine Fassung, kein Mensch | tokio 4 | 2 | ja | `// TODO(MSRV 1.87): switch to the new method` |
   | `TODO(taiki-e)`, `TODO(eliza)`, `TODO(hds)`, `FIXME(hds)`: Anmerkung mit Namen | tokio 4 | 2 | nein, echt | `// TODO(mira): assert that the size stays stable here.` |
   | Text an Leser einer Oberfläche, Anleitung oder Fehlermeldung: `Would you like to log in to a different account?` (Regel 3), `please check if your question is answered` (Regel 4, 3 Zeilen) | django 4 | 3, 4 | ja | `Would you like to log in to a different account?` |

   Die Summe der Fehlalarme ist 49 + 43 + 3 + 13 + 4 + 4 = 116. **Grenzfall:** Die Erwähnung mit `@name` benachrichtigt auf GitHub die Person.
   Sie ist aber weder Frage noch Anmerkung an sie, sondern ein Dank oder ein Verweis; als Fehlalarm gezählt (Entscheid dieser Messung,
   nicht des Vertrags). Zählte sie als echt, wären es 17 echte Treffer und 103 Fehlalarme (86 %).

   Die Zahlen und die Tabelle der Ursachen davor gelten für die Regeln vor dem Entscheid (Bau vor dem Entscheid vom 14.12.2026). alt: Hier stand der Regelvorschlag
   V1 bis V4 mit einer Simulation auf den gespeicherten Zeilen; er ist durch den Entscheid unten ersetzt.

   **Entscheid des Vertragsinhabers, 14.12.2026.** V1 (Namen mit `_` treffen nicht): nein, weil GitLab und Forgejo `_` in Namen erlauben;
   `regel_1_anrede` bleibt unverändert. V1' (a) (Zeile besteht nur aus `@name`) wirkte nicht und ist ersetzt durch **V1''**: Regel 1 trifft
   `@name` nicht, wenn dieselbe Datei eine Dekoratorzeile `@name` oder `@name(…)` hat (nur `.py .java .kt .ts .tsx .js .jsx`, nie in
   `.md .txt .rst`, nie in Commit-Nachrichten). **V1' (b):** ein Zitierschlüssel von Pandoc trifft nicht. **V2:** ja, als geschlossene Liste
   von 40 Namen, jeder Eintrag einzeln in 9.6. **V3:** ja, `TODO(`/`FIXME(` mit einem ersten Wort aus mindestens zwei Großbuchstaben
   trifft nicht. **V4:** nein; Erwähnungen und Dank in Commit-Nachrichten bleiben Treffer, die 13 Grenzfälle sind gewollt.

   **Nachmessung (gemessen; Bau mit den Regeln nach dem Entscheid vom 14.12.2026; dieselben drei Repos auf denselben Köpfen; `frage_messung <repo> <treffer-datei> 5000`,
   jetzt mit einer Datei als ein Stück samt Pfad, weil V1'' die ganze Datei und ihre Endung braucht):**

   | Repo | Treffer vorher (Dateien + Commits) | Treffer nachher (Dateien + Commits) | davon echt |
   |---|---|---|---|
   | tokio | 19 (8 + 11) | 15 (4 + 11) | 4 |
   | django | 93 (85 + 8) | 21 (14 + 7) | 0 |
   | cwa-documentation | 8 (8 + 0) | 8 (8 + 0) | 0 |
   | zusammen | 120 (101 + 19) | 44 (26 + 18) | 4 |

   Fehlalarme: 116 von 120 (97 %) vorher, 40 von 44 (91 %) nachher. Jeder Treffer kommt aus der Bibliothek, nicht aus einer Kopie der Regeln.

   **Wirkung je Ausnahme (gemessen: dieselben Repos, Bauten ohne die jeweils späteren Ausnahmen; die Aufteilung nach Namensart zählt nach
   dem ersten Namen der Zeile, wie die Tabelle der Ursachen):**

   | Stufe | Treffer gesamt | Wirkung |
   |---|---|---|
   | vorher | 120 | |
   | nur V1'' | 92 | 28 weniger, alle in Dateien von django. Von den 49 Treffern mit Namen mit `_` löst V1'' 25 (django Dateien 36 → 11; die 5 Commits und die 8 in cwa bleiben). Von den 43 Treffern mit Namen aus einem Wort löst V1'' nach Namensart keinen (43 bleiben); die übrigen 3 des Rückgangs sind Zeilen mit Namen aus einem Wort (hergeleitet aus der Summe) |
   | V1'', V1' (b) | 92 | 0: kein Treffer der drei Repos ist ein Zitierschlüssel in eckigen Klammern (die 8 in cwa stehen im Fließtext) |
   | V1'', V1' (b), V2 | 48 | 44 weniger: Namen der Liste wie `@import`, `@keyframes`, `@font-face` und die Dekoratoren aus einem Wort |
   | V1'', V1' (b), V2, V3 | 44 | 4 weniger: `TODO(MSRV …)` in tokio |

   **Rest nach dem Entscheid (44 Treffer):** 4 echte `TODO(name)` in tokio; 13 Erwähnungen in Commit-Nachrichten (gewollt, V4 nein); 5
   Commit-Nachrichten, die einen Dekorator nennen (django; V1'' gilt nie in Commit-Nachrichten); 18 Dateizeilen mit einem Namen mit `_`
   ohne Dekoratorzeile derselben Datei (django 10, cwa 8, davon die 8 in cwa Zitierschlüssel im Fließtext); 4 Zeilen Text an Leser
   (Regeln 3 und 4, django). Die letzten 27 (5 + 18 + 4) sind bekannte Fehlalarme; ein Muster trennt sie nicht von echten Fragen.

   **Bekannte Grenze (hergeleitet, ohne Messung):** Wer `@name` allein in eine Zeile derselben Datei (`.py .java .kt .ts .tsx .js .jsx`)
   schreibt, schaltet Regel 1 für diesen Namen in dieser Datei ab; `# @max_muster warum dauert das so lange?` trifft dort dann nicht. Die
   Zeile wird mit der Datei exportiert und steht im Diff. Ohne die Dekoratorzeile trifft die Anrede (Gegenprobe im Fall `a83-ausnahmen`).

   **Testsatz.** Der Fall `a83-echte-texte` (3 Anmerkungen, 7 gewöhnliche Zeilen) bleibt in `faelle-ausstehend/`: Er ist rot, weil drei
   der sieben Zeilen weiter treffen: `@lru_cache` und `@override_settings` in einem Kommentar einer Datei ohne eigene Dekoratorzeile,
   und `@he_etal2020` im Fließtext ohne eckige Klammer. Die vier gelösten Zeilen (`@import`, `@keyframes`, `@class`, `TODO(MSRV`) und
   die Gegenproben stehen im grünen Fall `a83-ausnahmen`; `a83-erwaehnung-commit` hält die gewollte Erwähnung. Die Schwellen 10, 10 und 1 von
   `a83-testsatz` und alle bestehenden Fälle sind unverändert; Z11 bleibt grün.
10. **Liste der Agenten-Dateien.** Teilweise geschlossen (A2, 08.12.2026): Die Dateien von Gemini, Codex, Cursor, Aider, Windsurf,
    Cline, der Anweisungen von Copilot und die Ablagen `.pi-workers` und `.agent-instructions` stehen in Abschnitt 9.3. Offen bleibt:
    Wo das Produkt Rollen, Skills, Ergebnisse und Sitzungsnotizen ablegt, steht erst mit dem Bau von Start und Einschluss fest; dazu
    jedes weitere Harness. Empfehlung: die Liste mit dem Bau abgleichen, Ergänzungen als neue Fassung.
11. **Geheimnisregeln.** Abgleich mit dem bestehenden Geheimnisweg der Werkbank. Empfehlung: dessen Regeln übernehmen, soweit sie ohne
    Ausgabe eines Werts auskommen, und je Regel einen Fall mit zerteilter Attrappe ergänzen. Rest von G2 (08.12.2026): UTF-16 mit BOM
    ist gebaut. Offen bleiben UTF-16 ohne BOM, Base64 eines Schlüssels (etwa der Kopf `LS0tLS1CRUdJTi` in einem Kubernetes-Secret)
    und eine Kopfzeile, die aus zwei Teilen zusammengesetzt wird. Grund: Base64 und zerteilte Texte findet nur eine Dekodierung je
    Format; jede Regel braucht eigene Fälle gegen Fehlalarme.
12. **Entschieden (Abstimmung mit dem Eigentümer des Katalogs, 04.12.2026): Kurze Werte der Sperrliste.** Ein Wert hat mindestens 3
    Zeichen (Abschnitt 5, Fälle `v-sperrliste-kurz` und `v-sperrliste-drei-zeichen`). Grund: Ein Wert aus einem Zeichen trifft fast
    jede Datei. alt: Der Katalog erlaubte Werte ab 1 Byte.
13. **Angepasst (Abstimmung mit dem Eigentümer des Katalogs, 04.12.2026): Vergleich der Zielrepos ohne Groß- und Kleinschreibung**
    (Abschnitt 7, Punkt 4). Der Lader lehnt zwei Einträge von `push_tor.zielrepos` ab, die nach ASCII-Kleinschreibung gleich sind; dasselbe
    gilt für die Schlüssel von `push_tor.repo_projekte` (Fälle `v-zielrepo-doppelt-gross-klein`, `v-repo-projekte-doppelt-gross-klein`). Die
    Normalform selbst bleibt unverändert. alt: Hinweis an den Eigentümer des Katalogs ohne diese Regel.
14. **Geschlossen (Entscheid des Vertragsinhabers, 15.12.2026): Hook unter Windows.** Unter Windows sind die Hooks `pre-push.exe` und
    `pre-commit.exe`, ohne Datei ohne Endung daneben (Abschnitte 13.3 und 13.4; Zusage Z75, Mutant M131). Gemessen am 15.12.2026 in
    der Windows-VM (Messreihe M-2, Block 4): (H1) Ein Hook als `sh`-Skript läuft im AppContainer nicht; `sh` scheitert an
    `\BaseNamedObjects` mit `0xC0000022`, und der Commit scheitert. (H2) `pre-commit.exe` und `pre-push.exe` laufen im Container.
    (H3) Liegen Skript und Programm nebeneinander, nimmt git das Skript. (H4) rc 1 des Programms hält git an, rc 0 lässt durch.
    (H5) Ohne Anlegerecht legt der Container im Hookordner keine Datei ohne Endung an; ein Anlegerecht nur für den Container reicht
    dafür nicht. Nicht gemessen ist dieses Programm selbst unter den beiden Namen (OPEN 24). alt: Ob git für Windows `pre-push` und
    `pre-commit` aus dem Hookordner mit seiner Shell startet und den rc weitergibt, ist nicht gemessen. Empfehlung: Messung in der
    Windows-VM vor dem Bau des Hooks.
    **Umgebung unter Windows (14.12.2026, offen mit Richtung):**
    Die Erlaubnisliste der Umgebung jedes git-Aufrufs (Abschnitt 13.3) übernimmt `SYSTEMROOT` und `WINDIR` nicht; git für Windows
    leitet daraus Systempfade ab und kann ohne sie scheitern. Richtung (Entscheid des Vertragsinhabers): Der Hook setzt beide aus dem
    System (dem Windows-Verzeichnis, das das Betriebssystem nennt), nie aus der Umgebung des Agenten. Fall dazu in der Windows-VM: der
    Hook mit `SYSTEMROOT` und `WINDIR` des Agenten auf einen eigenen Ordner; erwartet sind die Werte des Systems in jedem git-Aufruf
    und dieselbe Entscheidung wie ohne die Variablen. Bis dahin kein Code.
15. **Ablage der Freigabe für den Hook.** Form und Ort der Freigabe und der Liste `verbraucht` im Hook legt der Vertrag `stelle` fest
    (Annahme S1). Empfehlung: eine Datei je Sitzung, nur von der Stelle schreibbar.
16. **Server im Endprodukt (A160).** `pre-receive` mit `exporttor::entscheide` und Zähler am Server. Empfehlung: eigener Schritt nach dem
    Hook, mit den Fällen dieses Vertrags als Abnahme. **Jeder Push (Entscheid des Vertragsinhabers, 14.12.2026):** A160 prüft den
    Inhalt jedes Pushs auf ein Zielrepo, gleich ob ein Mensch oder ein Agent sendet. Grund: Ein Commit trägt keine verlässliche
    Herkunft, und der Agent kann `refs/heads/<zweig>` des Menschen und `packed-refs` auf einen eigenen Commit verschieben (gemessen;
    Vertrag `start`, OPEN 58). Der Starter setzt `core.hooksPath` auch im Worktree des Menschen (Annahme T1); Abschnitt 13.6 bleibt
    der Weg des Menschen. Der alte Text oben bleibt gültig.
17. **Dauer großer Pushs: gemessen am 14.12.2026; Empfehlung bestätigt (keine Frist im Hook); Speicher entschieden und behoben am 14.12.2026.** Gemessen
    auf peer (Linux, 16 Kerne) mit dem Release-Bau von `wb-export-tor` (Bau vor dem Entscheid vom 14.12.2026) und echtem git 2.55.0: Befehl
    `bash rust/spec/export-tor/messung/push-dauer.sh <programm> <ordner> <form> <mib> 3`, je Größe und Form 3 Pushs in ein neues nacktes
    Repo auf derselben Maschine (kein Netz). Der Hook läuft über ein Skript, das die Zeit des Programms und dessen Spitzenspeicher
    (`ru_maxrss`) aufschreibt. Form `viele`: ein Commit mit Dateien zu je 64 KiB; Form `gross`: ein Commit mit einer Datei. Inhalt:
    ASCII-Text in Zeilen, jede neunte mit `?`. Vorgabe: ein Zielrepo eingetragen, Sperrliste leer, Zweigsperre aus, kein Kunde. Die
    Zahlen sind der Median der Zeit des Hooks in ms (Streuung der drei Läufe in Klammern), dann Spitzenspeicher des Programms in MiB:

    | Inhalt | `viele` | `gross` | Ergebnis |
    |---|---|---|---|
    | 16 MiB | 361 (339 bis 411), 52 MiB | 344 (344 bis 346), 67 MiB | erlaubt |
    | 32 MiB | 723 (645 bis 838), 101 MiB | 688 (683 bis 738), 100 MiB | erlaubt |
    | 48 MiB | 1090 (944 bis 1126), 150 MiB | 1036 (1031 bis 1423), 148 MiB | erlaubt |
    | 56 MiB | 1094 (1090 bis 1204), 175 MiB | 1187 (1185 bis 1189), 172 MiB | erlaubt |
    | 60 MiB | 1546 (1299 bis 1929), 187 MiB | 1285 (1281 bis 1660), 185 MiB | erlaubt |
    | 64 MiB | 273 (268 bis 392), 199 MiB | 285 (282 bis 288), 132 MiB | `et.eingabe_gross`, rc 65 |
    | 256 MiB | 1102 (961 bis 1629), 788 MiB | 1094 (1032 bis 1156), 520 MiB | `et.eingabe_gross`, rc 65 |

    Die ganze `git push`-Zeit (Median) lag bei `viele` zwischen 0,3 und 2,6 s, bei `gross` bis 3,8 s (60 MiB): Das Übertragen der Objekte
    in das Ziel kostet mehr als der Hook. Der erste Lauf einer Reihe ist oft der langsamste (kalter Zwischenspeicher).
    - **Steigung (gemessen):** Die Zeit des Hooks wächst linear, etwa 22 ms je MiB Inhalt (16 → 48 MiB: `viele` +729 ms, `gross` +692 ms
      für 32 MiB). 60 MiB brauchen rund 1,3 bis 1,9 s. Eine Frist hätte nichts zu begrenzen; die Empfehlung gilt.
    - **Obergrenze (gemessen):** Der Inhalt von 60 MiB geht durch, der von 64 MiB nicht: Die Eingabe als JSON ist dann über 64 MiB und
      ergibt `et.eingabe_gross` (Abschnitt 6.2). „Push von 64 MiB“ ist darum immer abgelehnt; die Grenze liegt bei etwa 62 MiB Text
      (nicht genauer gemessen; Escapes und Pfade machen das JSON größer als den Inhalt).
    - **Speicher vorher (gemessen; Ursache hergeleitet):** Der Spitzenspeicher des Programms wuchs mit rund 3,1 MiB je MiB
      Inhalt (`viele`: 52, 101, 150 MiB bei 16, 32, 48; 788 MiB bei 256), auch bei abgelehnten Pushs: Der Hook las den Inhalt ganz,
      bevor er die Größe der fertigen Eingabe prüfte. Ein Push von 4 GiB hätte hergeleitet mehr als 12 GiB gebraucht, um abgelehnt zu werden.
    - **Entscheid des Vertragsinhabers, 14.12.2026: ja.** Die Größe der Blobs wird vor dem Lesen mit `git cat-file --batch-check` summiert
      (Abschnitt 13.3, „Größe vor dem Lesen“). Über 64 MiB endet der Hook mit `et.eingabe_gross`, ohne einen Inhalt zu lesen. Ist die
      Größe nicht lesbar, endet er mit `et.eingabe` (fail closed).
    - **Speicher nachher (gemessen; Bau mit den Regeln nach dem Entscheid vom 14.12.2026; derselbe Aufbau; 3 Läufe je Größe und Form):**

      | Inhalt | Form | Spitzenspeicher vorher | Spitzenspeicher nachher (3 Läufe) | Ergebnis nachher |
      |---|---|---|---|---|
      | 256 MiB | `viele` | 788 MiB | 11,6 MiB (11 852, 11 856, 11 856 KiB) | `et.eingabe_gross`, rc 65, Hook 59 bis 140 ms |
      | 256 MiB | `gross` | 520 MiB | 11,6 MiB (11 852, 11 852, 11 856 KiB) | `et.eingabe_gross`, rc 65, Hook 10 bis 11 ms |
      | 60 MiB | `viele` | 187 MiB | 187 MiB (191 612, 191 252, 191 516 KiB) | erlaubt, Hook 1381 bis 1753 ms |
      | 60 MiB | `gross` | 185 MiB | 184 MiB (188 060, 188 648, 188 280 KiB) | erlaubt, Hook 1532 bis 2062 ms |

      Gegenprobe: Ein Push von 60 MiB geht weiter durch und braucht denselben Speicher wie vorher. Die Zeit eines erlaubten Pushs liegt im
      Rahmen der Streuung der ersten Messung (60 MiB: 1285 bis 1929 ms). Nicht gemessen: Pushs über 256 MiB, Binärdateien, eine nicht leere
      Sperrliste (OPEN 30), viele Commits (OPEN 25), ein Ziel über das Netz.
    - Die Rohdaten der Läufe (`push-dauer.out`, `push-dauer-grenze.out`) liegen bei den Belegen des Auftrags, nicht im Repo.
18. **Entschieden (E8, Entscheid des Orchestrators, 04.12.2026): Identität und Trailer (Anwenderwunsch).** Aufgenommen als
    Stufe 18 mit Vorgabe aus (Abschnitt 8 und 9.7); die Schlüssel `export_tor.identitaeten` und `export_tor.trailer_verboten` sind ein
    Vorschlag an den Katalog (Abschnitt 5). alt: zurückgestellt.
19. **Register der Protokollzeilen** (Annahme P1) beim Eigentümer des Vertrags `protokollzeile`. `entwurf.abgenommen` steht dort seit
    dem 08.12.2026 (Abschnitt 6.12); offen bleibt `pushtor.entschieden`.
20. **Die Identität ist eine Angabe, kein Nachweis.** Stufe 18 prüft, was im Commit steht. Ein Agent, der Name und Anschrift eines
    Menschen aus der Liste einträgt, besteht sie. Sie hält also versehentliche Agenten-Identitäten fern, aber keinen Täuscher.
    Empfehlung: Der Starter setzt die Identität der Sitzung aus der Anmeldung (Annahme T3), und signierte Commits mit einem Schlüssel
    des Menschen sind ein eigener späterer Schritt (Server im Endprodukt, OPEN 16). Keine Frage an den Orchestrator, solange die
    Absicht die Hygiene der Repos ist.
21. **Gebaut (Entscheid des Vertragsinhabers, 14.12.2026): Menge der neuen Commits im Hook.** Der Hook rechnet die Menge aus
    den Refs, die das Remote mit `git ls-remote` meldet; ein lokaler Ref zählt nie, und ohne Antwort zählen alle Commits (Abschnitt
    13.3, Absatz „Menge der neuen Commits“; Fall `h-neue-commits`). Als schon am Ziel zählen nur `HEAD`, `refs/heads/…` und
    `refs/tags/…` (mit `…^{}`); Refs aus anderen Namensräumen wie `refs/pull/<n>/head` werden ignoriert (Entscheid des Orchestrators,
    14.12.2026; Grund: Commits aus fremden Forks gelten weiter als neu). Der Schritt `merge-fremder-commit` erwartet jetzt „erlaubt“: Der
    fremde Commit liegt schon am Ziel. alt: (a) Ein Merge von einem anderen Zweig des Remotes bringt Commits mit, die der Zweig am
    Remote noch nicht hat; sie zählen als neu, und ein Commit eines Dritten ohne Eintrag in `identitaeten` führt zu `et.identitaet`
    (Fall `i-hook`, Schritt `merge-fremder-commit`). Das ist eine Ablehnung zu viel für ein Zielrepo mit fremden Autoren. (b) Bei einem
    neuen Zweig zählt das Wort „kein Remote-Ref enthält“ (Abschnitt 13.3) lokale Tracking-Refs; ein Agent kann einen solchen Ref
    schreiben und so Commits aus der Menge nehmen. Empfehlung: Der Hook fragt die Refs des Remotes mit `git ls-remote` ab und rechnet
    die Menge daraus; ohne Antwort zählen alle Commits (fail closed). Der Fall `merge-fremder-commit` ändert sich dann.
22. **Zuordnung Projekt zu Kunde und Reichweite von `et.projekt_unbekannt`.** (a) `rust/spec/start/README.md` kennt `kunde` nur je
    Sitzung (Annahme T4); der Hook ohne Sitzung braucht eine Zuordnung Projekt zu Kunde, die Vertrag 1 noch festlegt. Ohne sie bleibt
    `kunde` im Hook `null`, und A77 greift dort nicht. (b) Der Hook lehnt ohne Zuordnung auch für einen Remote ab, der kein Zielrepo ist,
    sobald die Liste der Zielrepos nicht leer ist; das folgt dem Wortlaut der Abstimmung und ist fail closed. Empfehlung: so lassen; eine
    Einschränkung auf Zielrepos wäre lockerer. Entscheidung beim Eigentümer des Katalogs.
23. **Form von `hook.json` im Vertrag des Pakets.** Die Installation legt `hook.json` im Hookordner an (Abschnitt 13.3, Bau-Vermerk);
    der Vertrag des Pakets nennt die Datei noch nicht. Offen sind: wer `hook.json` je Sitzung schreibt, ohne dass der Hookordner für das
    Konto des Agenten schreibbar wird (ein Hookordner je Sitzung oder je Konto); dass das Konto in `hook.json` das Konto aus der Anmeldung
    ist; und wo die Dateien `optionen`, `pflichten`, `sitzung`, `freigabe` und `verbraucht` liegen. Der Hook nimmt `konto` aus
    `hook.json`; das trägt nur, solange die Startprüfung mit dem Konto aus der Anmeldung vorher grün war. Empfehlung: Der Vertrag des
    Pakets übernimmt die Form aus Abschnitt 13.3 und legt fest, dass der Starter `hook.json` unter einem eigenen Konto schreibt und
    danach `einrichtung-pruefen` ruft.
24. **Gebaut, in der VM offen (Entscheid des Vertragsinhabers, 14.12.2026): Startprüfung und Hook unter Windows.** Die Rechteprüfung
    unter Windows fragt den Prüfer des Einschlusses in `winsys` für die Person und ihren AppContainer (Abschnitt 13.4, Bau-Vermerk
    Windows; Option `--container`). Offen ist der Lauf in der Windows-VM: die Fälle der Startprüfung und des Hooks, ob AuthZ einen
    Lowbox-Token als Container urteilt, und die Form der Hooks mit dem gebauten Programm: Start durch git unter den Namen
    `pre-push.exe` und `pre-commit.exe`, `et.hook_ohne_endung` und die Reihenfolge Rechte vor Inhalt (Abschnitt 13.4). alt: „und die
    Messung aus OPEN 14“ (seit dem 15.12.2026 geschlossen). Bis dahin ist die Seite Windows nie grün gelaufen. Offen sind
    auch die Mutanten der Windows-Seite: 8 in `crates/exporttor/src/sys/windows.rs` und 16 in `crates/winsys/src/sys/windows.rs`
    (gezählt mit `cargo mutants --list --no-config --in-diff` gegen den Stand vor dem Bau). Unter Linux sind sie nicht prüfbar,
    weil der Linux-Lauf diese Dateien nie baut (`.cargo/mutants.toml`). Bis die VM-Fälle der Startprüfung und des Hooks gelaufen
    sind, decken nur sie diese Stellen. Die Mutanten der Windows-Seite laufen nicht erhöht: Erhöht erwarten fast alle Fälle in
    `crates/exporttor/src/sys/windows.rs` „schreibbar“ (`winsys::erhoeht()`), und ein Mutant „immer schreibbar“ überlebt. Nach
    Herleitung ändert der Kontext mit AppContainer das Ergebnis außerhalb des Containers nie, weil das System einem AppContainer nur
    gewährt, was auch die Person erhält; die Mutanten an `im_container` und am zweiten Kontext überleben darum jeden Fall außerhalb
    des Containers, und der Zweig im Container hat nur den VM-Fall des Hooks im Container. Unter Windows sind die Schritte
    `einrichtung`, `hook`, `commit` und `mensch` der Fallsuite rot (`crates/exporttor/tests/faelle.rs`); ohne eigenen Windows-Fall sind bis dahin:
    fehlendes `--container` (rc 64), `konto` der Autorität 15 in `hook.json`, der Zweig im Container und die Ableitung im Hook (OPEN
    40). Zwei VM-Fälle aus einem Review (14.12.2026): (a) Gemessen am 14.12.2026 in der Windows-VM, in einem AppContainer aus
    einem Eigenbau wie der Starter (Abweichung: kein Job, keine Verengung des Tokens): `icacls` endet im Container für `C:\Users`,
    das Profil der Person, `AppData`, `AppData\Local` und `Packages` mit rc 5, außerhalb mit rc 0; für `C:\Program Files` und den
    Hookordner mit rc 0. An `C:\` und `C:\Users` hat die Capability nur `0x100080` (`FILE_READ_ATTRIBUTES | SYNCHRONIZE`), kein
    `READ_CONTROL`; ALL APPLICATION PACKAGES und ALL RESTRICTED APPLICATION PACKAGES stehen nur an `C:\Program Files` und am
    Hookordner. `C:\` selbst ist nicht direkt gemessen (der Helfer startete im Container nicht), nur über die Liste hergeleitet.
    Folge vor dem Entscheid: Der Hook im Container lehnte jeden Push ab (fail closed). Gebaut ist seither die Probe je Recht
    (Bau-Vermerk Windows, „Im Hook“), ungelaufen. Offen: der Fall über den echten Start des Dienstes statt des Eigenbaus und der
    VM-Fall 15 mit der Erwartung „Push geht“ bei sauberem Hookordner, „abgelehnt“ mit Schreibrecht für Person und Container. alt:
    „Erwartung nach dem Code `Err(Os(5))`; vorläufige Richtung: `READ_CONTROL` für den Container auf der Kette“. (b) Ein Eintrag mit dem
    Label Low (`icacls <ordner> /setintegritylevel (OI)(CI)L`) und Schreibrecht für Person und Container, geprüft im Container:
    Erwartung `et.hookordner_schreibbar`. Die Prüfung liest das Label nicht (`LABEL_SECURITY_INFORMATION` fehlt); wertet AuthZ das
    Standard-Label Medium gegen den Low-Token aus, sagte sie „nicht schreibbar“, wo der Container schreibt (fail open). Zwei VM-Fälle zur
    Probe im Container (Entscheid des Vertragsinhabers, 15.12.2026): (c) Person und Capability erhalten an einem Ordner über dem
    Hookordner nur ein Recht der Maske ohne `(S)` (etwa `icacls <ordner> /grant *<SID>:(WDAC)`), geprüft im Container: Erwartung
    `et.hookordner_schreibbar` (das erste Öffnen scheitert, oder die Probe gelingt). (d) Person und Capability erhalten am Hookordner nur
    `FILE_ADD_FILE` mit `(S,RA)` (`icacls <ordner> /grant *<SID>:(WD,S,RA)`): Erwartung `et.hookordner_schreibbar`; offen ist, ob NTFS
    ein Öffnen eines Ordners mit nur `FILE_ADD_FILE` zulässt. Offen bleibt der Weg über `NtOpenFile` mit genau einem Recht ohne Zusatz;
    er braucht neues `unsafe` (Entscheid des Orchestrators). alt: Gebaut war
    nur die Rechteprüfung unter POSIX. Unter Windows meldete jeder Eintrag `et.hookordner_schreibbar` (fail closed), denn das Produkt
    hatte keine Funktion, die aus der DACL liest, ob eine SID und ihr AppContainer schreiben dürfen. Empfehlung war: eine solche
    Lesefunktion im Windows-Teil des Produkts bauen und dann die Zeile der Tabelle in Abschnitt 13.4 für Windows mit eigenen Fällen
    nachziehen; zusammen mit der Messung aus OPEN 14.
25. **Grenzen des gebauten Hooks (hergeleitet, nicht gemessen).** (a) Geschlossen: Der Hook prüft jeden Commit einzeln (Abschnitt
    13.3). alt: Eine Datei, die ein Zwischen-Commit anlegt und ein späterer wieder löscht, prüfte der Hook nicht. (b) Geschlossen
    (K2, 08.12.2026): Ein Löschpush prüft nur das Ziel (Abschnitt 8). alt: Mit eingeschalteter Stufe 18 oder Ticket-Pflicht lehnte das
    Tor ein Löschen ab. (c) Geschlossen (10.12.2026): Den Hauptzweig fragt der Hook außerhalb jedes Repos mit fester Umgebung ab
    (Abschnitt 13.3, „Hauptzweig außerhalb jedes Repos“). alt: Dabei galten `url.<…>.insteadOf` und andere Schlüssel der lokalen
    Konfiguration, die der Agent schreiben kann. (d) Hook und
    Startprüfung rufen `git` über `PATH` (siehe OPEN 4, eigenes git-Programm). (e) Die Liste der bekannten Unterbefehle in Rang 4 von
    Abschnitt 13.2 stammt aus git 2.54 (`git --list-cmds=main,nohelpers` und `git help -a`), weil das Paket noch keine Fassung nennt
    (OPEN 5). (f) `git config $K …` mit einem Namen aus einer Variable lehnt Rang 2 nicht ab, weil der Name im Befehlstext nicht steht.
    Empfehlung: (e) mit der Fassung des Pakets abgleichen; (f) `git config` mit `$` im Namen in Rang 4 aufnehmen. alt: (c) mit dem
    Server im Endprodukt schließen (OPEN 16).
26. **Grenzen der Abbildung über ssh (hergeleitet).** (a) `ssh -G` liest die Systemkonfiguration und die des Nutzers; ein Alias
    dort wirkt wie gewollt, eine dortige Zeile `Match exec` oder `ProxyCommand` schließt die Regel aus Abschnitt 13.3 nicht aus. (b) Die
    Fälle mit dem ssh des Systems hängen davon ab, dass die Konfiguration der Prüfmaschine keinen Eintrag für ihre Hosts hat. (c)
    Unter Windows gilt kein ssh als vertraut, weil die Rechteprüfung dort fehlt (OPEN 24); jedes ssh-Ziel ist dort nicht
    abbildbar und gilt als eingetragen. Der Pfad `System32\OpenSSH\ssh.exe` steht schon in der Liste. (d) Geschlossen (10.12.2026):
    Über ssh fragt der Hook den Hauptzweig nur mit genau einem vertrauten ssh-Programm ohne Argumente ab (Abschnitt 13.3). alt: Die
    Abfrage öffnete eine Verbindung mit dem ssh, das git wählt. Empfehlung: (a) mit der Firma entscheiden, ob `ssh -G` nur die
    Systemkonfiguration lesen soll.
27. **Grenzen der Vergleichsform der Sperrliste (S1, 08.12.2026).** Homoglyphen (ein kyrillisches `е` statt `e`) und Escapes
    (`&nbsp;`, `%20`, `\u00a0` im Quelltext) gleicht die Vergleichsform nicht an; Schreibungen mit `-` oder `_` statt des Leerzeichens
    auch nicht (Fall `a81-normalisierung`, Schritte `homoglyph-offen` und `escape-offen`). Grund: Eine Tabelle der Homoglyphen (Unicode
    `confusables`) und eine Dekodierung je Format brauchen eigene Fälle gegen Fehlalarme; diese Formen setzen Absicht voraus.
    Empfehlung: mit OPEN 11 als eigener Schritt, Entscheidung beim Vertragsinhaber. **Dieselbe Grenze bei A83 (14.12.2026,
    hergeleitet):** Die Muster der Regeln 3 und 4 von Abschnitt 9.6 vergleichen die Bytes der Zeile ohne Normalform; `(?i)` faltet nur
    einfache Fälle. Ein Text in NFD (`pru`, U+0308, `fen`) trifft `bitte prüfen` und `könntest` nicht. Regel 1 nimmt nur `[a-z0-9]`:
    `@аnna bitte` mit kyrillischem `а` trifft Regel 1 nicht (Regel 4 trifft hier trotzdem). Das ist vertragsgemäß und bleibt offen wie
    die Sperrliste.
28. **Erledigt (Entscheid des Vertragsinhabers, 14.12.2026): Entwurfsmarkierung (E1 des Reviews vom 08.12.2026).** Stufe 17 erkennt die
    Marke in den ersten fünf Zeilen nach Vorspann, BOM, NFC und CRLF (Abschnitt 10.3, Stufe 17; `marke_zeile` in
    `rust/crates/exporttor/src/kennzeichnung.rs`; Fall `a78-marke-zeilen`; Mutanten M70 bis M73). Die Richtung ist strenger: Was bisher
    erkannt wurde, bleibt erkannt. Eine Datei, die kein UTF-8 ist, liest Stufe 17 wie bisher nicht. alt: Stufe 17 erkennt die Marke nur genau in der ersten Zeile nach einem
    Kommentarzeichen aus Regel 2 von Abschnitt 9.6. Nicht erkannt werden etwa ein BOM davor, `## `, `/// `, eine Shebang-Zeile vor der
    Marke und YAML-Front-Matter. Grund für den Aufschub: Die Regel gehört zur Form von `markiere` (Abschnitt 10.3) und braucht eine
    Entscheidung, wie weit die Suche reicht. Empfehlung: die Marke in den ersten fünf Zeilen nach beliebigen Kommentar- und
    Auszeichnungszeichen suchen, BOM und NFC vorher angleichen.
29. **A77 ohne Kunde (Z2 des Reviews vom 08.12.2026).** Im Hook ohne Sitzung ist `kunde` immer `null`; die Kennzeichnungspflicht greift
    dort nie (OPEN 22 a). Grund für den Aufschub: Die Zuordnung Projekt zu Kunde fehlt in Vertrag 1. Empfehlung: bis dahin im Hook ohne
    Sitzung `et.projekt_unbekannt`, wenn `ki_kennzeichnung` einen Eintrag mit `an` true hat; Entscheidung beim Vertragsinhaber.
30. **Erledigt: Laufzeit der Sperrliste (L1 des Reviews vom 08.12.2026).** Die Suche läuft mit Aho-Corasick (Abschnitt 9.4, Absatz
    „Suche“; `aho-corasick` stand schon im Graph). Ein Vergleichstest hält die alte Suche als Referenz und vergleicht beide auf 2000
    erzeugten Listen samt gegnerischen Eingaben; die Funde sind gleich. Gemessen über `entscheide` (Release, Linux, 1024 Einträge,
    je Stand 5 Läufe im Wechsel neben fremder Last, Median und Spanne, alt → neu): 256 KiB gegnerischer Inhalt (Werte aus 250 `a` und
    vier Ziffern) 2,79 s (2,69 bis 3,04 s) → 22,5 ms (22,3 bis 33,4 ms); 4 MiB gewöhnlicher Text 26,0 s (25,9 bis 27,9 s) → 270 ms
    (266 bis 424 ms); Präfixkette `a{3}` bis `a{256}` über 256 KiB 397 ms (389 bis 405 ms) → 29,0 ms (28,6 bis 44,1 ms). Der Bau
    der Suche für 1024 Werte zu 256 Byte kostet rund 4,6 ms (Inhalt 1 Byte: 0,57 ms → 5,16 ms). alt: Die Suche war O(Inhalt ×
    Einträge × Wertlänge); das Review hat 256 KiB gegnerischen Inhalt mit 1024 Einträgen in 1,49 s gemessen (Release).
31. **Erledigt: G1 ist gebaut (am Code geprüft, 14.12.2026).** `entscheide` in `rust/crates/gate/src/kern.rs` ruft im Zweig `Klasse::Shell`
    `push::pruefe_befehl` auf, bevor es die Sperrliste (`regeln.gesperrt`) prüft; ein Treffer ergibt `Entscheidung::Abgelehnt(Code::Push(c))`.
    `programm.rs` ruft diese Funktion für jedes Ereignis. Belege: der Unit-Test `push_stufe_zwischen_9_und_10` (alle drei Harnesses),
    der Fall G-48 (`rust/spec/gate/faelle/g-48.json`, Lauf `g48_push_stufe` in `rust/crates/gate/tests/faelle.rs`) und Stufe 9a in
    Abschnitt 5.1 von `rust/spec/gate/README.md`. alt: G1 nicht verdrahtet; Inhaber:
    Vertragsinhaber export-tor; Bau nach dem Merge des Push-Wegs in einem eigenen Zweig.
32. **Form der Muster mit `refs/` (Z1).** Das Branchmodell nimmt Muster mit `refs/` an (Abschnitt 5 und 9.2); das ist ein Vorschlag an
    den Katalog wie die übrige Form von `….branchmodell.muster`. Empfehlung: Der Eigentümer des Katalogs übernimmt die Form in den
    Lader.
33. **Entschieden (Entscheid des Vertragsinhabers, 10.12.2026): Befehl des Produkts für den Push eines Menschen.** Abschnitt 13.6:
    `wb-export-tor push` mit Nachweis über die uid (1 A), System- und Nutzerkonfiguration des Menschen nur für `fetch` und `push`
    (2 A), URL aus dem Aufruf (3 A), Kopie der Objekte in einen eigenen Pack vor Hook und Push. Offen bleibt eine Anmeldung über das
    Betriebssystem für einen Menschen, der das Konto des Agenten teilt. alt: Abschnitt 13.3 verlangt einen
    Befehl, mit dem ein Mensch aus dem Worktree eines Agenten pusht: feste Umgebung wie der Hook, Ziel-URL aus dem Produkt, keine
    Repo-Konfiguration des Agenten für den Push. Offen sind Inhaber und Bauform. Empfehlung: Der Befehl holt die zu pushenden Commits
    mit fester Umgebung in ein Repo des Produkts ohne Konfiguration des Agenten und pusht von dort an die URL des Produkts; der Hook
    prüft dabei wie bisher. Bis dahin gilt die Grenze aus Abschnitt 13.3 (einfaches `git push` vertraut der `.git/config`).
34. **Zugang der Hauptzweig-Abfrage (Entscheid des Vertragsinhabers, 10.12.2026).** Die Abfrage des Hauptzweigs läuft ohne System- und
    Nutzerkonfiguration (Abschnitt 13.3); ein privates https-Ziel antwortet ihr nicht, und jeder Push dorthin braucht eine Freigabe.
    Empfehlung: Das Produkt liefert der Abfrage einen eigenen Zugang (Anmeldung, Proxy, CA) aus seiner Konfiguration, nie aus der des
    Agenten, mit eigenem Fall.
35. **Zustand des Entwurfs ohne `hook.json` (10.12.2026).** Der Betrieb `export` und ein Hook ohne den Schlüssel `entwurf` kennen die
    Zustandsdatei nicht (Abschnitt 10.3); dort sperrt nur die Marke je Datei. Empfehlung: Der Vertrag des Pakets nimmt `entwurf` in
    `hook.json` auf (mit OPEN 23), und `export` bekommt einen Schalter `--entwurf <pfad>` mit derselben Regel.
36. **Restwege vor dem Commit (14.12.2026, hergeleitet).** (a) Entschieden (Entscheid des Vertragsinhabers, 14.12.2026): Im
    Argument von `commit` und `push` gelten `$`, `` ` ``, `{`, `*`, `?` und `[` als unklar; `commit` lehnt mit `gate.commit_no_verify`
    ab, `push` mit `gate.push_unklar` (Abschnitt 13.2). Es zählen nur Zeichen außerhalb von Anführungszeichen; als Wert einer Option
    von `commit` bleibt `"$x"` erlaubt, weil es ein Wort bleibt, und `git commit -m "Text mit [x]"` läuft weiter. Ein Alias der Shell
    (`alias gc='git commit -n'`), eine Funktion der Shell und ein Skript bleiben offen (OPEN 4 e). alt: Ein `$` im Commit-Befehl blieb
    erlaubt, `x=-n; git commit $x` umging Rang 5. Ein Alias von git ist ein unbekannter Unterbefehl und bleibt `gate.push_unklar`. (b) git ruft
    `pre-commit` nicht bei einem Merge ohne Konflikt, bei `cherry-pick`, `revert`, `rebase` und `commit-tree`. Für beide Wege prüft A77
    erst der Hook `pre-push`, für den Server im Endprodukt `pre-receive` (A160). Empfehlung zu (b): so lassen, weil der Push jeden neuen Commit prüft (Abschnitt 13.3, „Jeder
    Commit einzeln“). Entscheidung beim Vertragsinhaber.
37. **Links im rohen Pfad von `core.hooksPath` (14.12.2026, Befund eines Reviews, hergeleitet).** Startprüfung und Hook prüfen den
    aufgelösten Hookordner und die Ordner darüber, nie die Glieder des rohen Pfads aus `core.hooksPath`. Liegt ein Link oder eine
    Junction dieses Pfads in einem Ordner, den der Agent schreiben darf, biegt er ihn nach der Startprüfung auf einen eigenen Ordner
    um; git startet dann dessen `pre-push` oder `pre-commit`, und die Prüfung im Hook läuft nicht. Offen: ob der Starter einen Pfad ohne Links setzen
    muss oder die Startprüfung jedes Glied des rohen Pfads wie einen Ordner darüber prüft. Kein Code bis zum Entscheid. Schwester:
    OPEN 38 (die Glieder der Kette von `pre-push`, `pre-commit` und `hook.json`, seit dem 15.12.2026 geprüft); dieselbe Auflösung
    Glied für Glied (`glied_ordner` in `crates/exporttor/src/hook.rs`) passte auch für den rohen Pfad.
38. **Geschlossen (14.12.2026): Ordner über dem Ziel eines Links von `pre-push` oder `hook.json` (Befund eines Reviews).**
    Fehlerszenario: `pre-push` im Hookordner ist ein Link nach `…/offen/innen/pre-push`; `offen` ist für den Agenten schreibbar,
    `innen` und die Datei nicht. Die Startprüfung prüfte nur `innen`, nie `offen`, und meldete „nicht schreibbar“. Der Agent benennt
    `innen` um und legt einen eigenen `innen/pre-push` an; git startet beim nächsten Push dessen Hook, und die Prüfung im Hook läuft
    nicht mehr. Erledigt durch die Regel in Abschnitt 13.4 (Bau-Vermerk vom 08.12.2026): Jeder Ordner über dem Ordner, in den
    `pre-push` und `hook.json` fallen, zählt wie ein Ordner über dem Hookordner, auf beiden Plattformen (Zusage Z31, Mutant M80).
    **Nachtrag (15.12.2026, Befund eines Reviews): Glieder in der Mitte der Kette, geschlossen.** Fehlerszenario: `pre-push` ist ein
    Link nach `…/offen/glied`, und `glied` ist ein Link nach `…/sicher/innen/pre-push` (oder `glied` zeigt als Link auf den Ordner
    `innen`). `std::fs::canonicalize` nannte nur `innen`; `offen` blieb ungeprüft, und wer `offen` schreibt, ersetzt `glied`. Erledigt
    durch die Auflösung Glied für Glied in Abschnitt 13.4 (Zusage Z70, Mutant M120). Schwester: OPEN 37 (roher Pfad von
    `core.hooksPath`), offen. **Offen (hergeleitet):** Liegt ein Glied in einem Ordner mit Sticky-Bit und gehört es dem Agenten,
    ersetzt der Agent es dort selbst; die Regel für Ordner darüber prüft den Eigentümer des Glieds nicht (unter Windows `DELETE` am
    Glied selbst, das die Prüfung nicht liest, weil sie Links folgt). Vorschlag: das Glied selbst wie einen Eintrag prüfen (POSIX:
    Eigentümer aus `symlink_metadata`; Windows: Öffnen mit `FILE_FLAG_OPEN_REPARSE_POINT`). Kein Code bis zum Entscheid.
    **`pre-commit` (Entscheid vom 14.12.2026, Abschnitt 13.3):** Beide Regeln gelten ebenso für `pre-commit`, auf beiden Plattformen.
40. **AppContainer-SID im Hook (alt: OPEN 36; 14.12.2026; Entscheid des Vertragsinhabers, offen bis zur Messung).** Der Hook leitet
    unter Windows die AppContainer-SID wie der Starter aus dem Wurzelordner des Arbeitsbaums ab (Abschnitt 13.4, Bau-Vermerk Windows). Das ist
    hergeleitet, nicht gemessen. Offen: ob die SID dieselbe ist wie die des Starters; was bei einem Worktree außerhalb des
    Projektordners geschieht (der Starter nimmt den Arbeitsordner, der Hook den Wurzelordner des Arbeitsbaums). Lässt sich die
    Ableitung nicht sicher bilden, gilt jeder Eintrag als schreibbar (fail closed). Empfehlung: Messung in der Windows-VM mit einem
    Worktree im Projektordner und einem außerhalb.
41. **Ersetzte `config.worktree` im Einschluss (15.12.2026; mit Weg G nur noch im Übergang, Abschnitt 13.3).** Bei Weg G ist der
    Git-Ordner der Person im Einschluss nicht schreibbar gebunden; der Punkt betrifft nur noch Sitzungen mit gemeinsamem Git-Ordner.
    alt: offen beim Einschluss. Gemessen am 15.12.2026 unter
    Linux: Ist im schreibbar gebundenen Git-Ordner eine einzelne Datei (`config`, `config.worktree`) nur lesend gebunden, wird sie im
    Einschluss wieder schreibbar, sobald der Host sie ersetzt; git schreibt `<name>.lock` und benennt um. Folge für das Tor
    (hergeleitet): Führt die Person während einer Sitzung `git config --worktree` aus, kann der Agent danach `core.hooksPath`
    umsetzen, und git ruft `pre-commit` nicht mehr. Die Startprüfung sieht das erst bei der nächsten Sitzung. Den Push außerhalb
    fängt das Tor, und am Server prüft A160. Empfehlung: Die Abhilfe liegt im Einschluss, nicht in diesem Crate: der Git-Ordner nur
    lesend, schreibbar nur `objects`, `refs` und `logs`. Der Entscheid des Orchestrators steht aus. **Nachtrag (15.12.2026,
    hergeleitet):** Seit der Hookpfad der Sitzung aus der Umgebung kommt und `extensions.worktreeConfig` aus bleibt (Abschnitt 13.3),
    setzt der Agent ihn über keine der beiden Dateien mehr um. Offen bleibt `<git>/config` für die Person: Wird die Datei im
    Einschluss schreibbar, kann der Agent dort den Hookpfad der Person und jeden anderen Schlüssel ändern, und die Startprüfung sieht
    es erst bei der nächsten Sitzung.
42. **Erwarteter Git-Ordner bei der Startprüfung (15.12.2026, hergeleitet).** Die Startprüfung sieht an der Form von `.git` nicht, ob der
    Git-Ordner der richtige ist: Gehört alles dem Konto, kann ein Agent in einer früheren Sitzung einen eigenen Git-Ordner mit passender
    Form angelegt und die Datei `.git` darauf gelenkt haben. Beim Befehl `push` fällt das am Besitzer auf (Abschnitt 13.3), hier zählt
    der Besitzer nicht. Vorschlag: Der Aufruf bekommt `--git-ordner <pfad>` vom Starter, der `<git>` kennt, und die Prüfung vergleicht.
    Keine Option bis zur Abstimmung der Schnittstelle mit dem Vertrag `start` (Entscheid des Vertragsinhabers, 15.12.2026). Seit Weg G
    nennt `--repo` das Repo der Person, in das der Agent nicht schreibt; die Frage bleibt nur für den Übergang (hergeleitet).
43. **`rerere.enabled` in der globalen Konfiguration (15.12.2026; für Linux beantwortet, offen für Windows und für macOS ohne
    Einschluss).** Die Prüfung (e) in Abschnitt 13.4 ist mit Weg G entfallen; der Punkt betrifft nur noch Sitzungen mit gemeinsamem
    Git-Ordner. Ihr Grund schickte den Schalter in die globale Konfiguration der Person. Liest die Sitzung
    des Agenten diese Datei und fehlt `rr-cache`, endet sein Commit mit derselben Meldung. Gemessen (macOS, git 2.54.0, Git-Ordner
    ohne Schreibrecht): Der Commit entsteht vor der Meldung; gibt es `rr-cache` schon, kommt die Meldung nicht, auch wenn der Ordner
    nicht schreibbar ist. **Antwort für Linux:** Im Einschluss liest git nur `<git>/config` und das Heim des Agenten, ein eigenes
    tmpfs; die globale Konfiguration der Person liest die Sitzung dort nicht, das Verschieben hilft also. Quelle: Auskunft des
    the maintainers vom 15.12.2026, im Profil des Einschlusses (`profil.rs`) gelesen und unter Linux gemessen; hier nicht nachgemessen.
    **Offen:** Windows (Messreihe M-2, Block 5) und der Betrieb unter macOS ohne Einschluss. Kein Code.
44. **Grenzen von `et.agentenref` und der Stufe 4a (15.12.2026, hergeleitet, offen beim Vertragsinhaber).** (a) Pusht die Person ohne
    Ref-Namen (abgehängter `HEAD`, Hash) einen älteren Commit aus der Arbeit eines Agenten, der keine Spitze unter `refs/agenten/` ist,
    greift `et.agentenref` nicht; die Stufen am Inhalt prüfen den Push. Umgekehrt braucht ein Push ohne Ref-Namen auch dann eine
    Freigabe, wenn der Commit der Person gehört und nur als Anker `basis` dort steht; mit dem Namen ihres Zweigs braucht sie keine.
    Die Regel folgt dem Entscheid des Vertragsinhabers vom 15.12.2026. alt: Jeder Push eines Hashes und jeder von `HEAD` ging an der Regel
    vorbei. (b) `wb-export-tor push` erkennt das Repo eines Agenten nur an `alternates`. Ein Agent, der die Datei löscht und alle
    Objekte selbst hält oder sie nach der Prüfung anlegt, wird nicht erkannt. Empfehlung: den Befehl entfernen, sobald keine Sitzung mit
    gemeinsamem Git-Ordner mehr läuft.
45. **Geschlossen (15.12.2026; bis zum Zusammenführen OPEN 42): ssh-Ziel mit `GIT_CONFIG_COUNT` (hergeleitet).** Entscheid des the maintainers: Genau die Variablen des
    Starters halten die Abbildung nicht auf (Abschnitt 13.3, „Host über ssh“; Z77, M133). alt: Die Abbildung über `ssh -G` (Abschnitt
    13.3, „Host über ssh“) gibt auf, sobald eine Variable `GIT_CONFIG*` außer `GIT_CONFIG_NOSYSTEM` den Hook erreicht. Der Starter
    setzt jetzt immer `GIT_CONFIG_COUNT`. Folge: Bei jedem Push des Agenten an ein ssh-Ziel ist das Ziel nicht abbildbar, der Hook fragt
    den Hauptzweig nicht ab, und der gepushte Zweig gilt als Hauptzweig; mit der Vorgabe `["@hauptzweig"]` braucht dann jeder solche Push eine
    Freigabe (fail closed). https ist nicht betroffen. Empfehlung war, `GIT_CONFIG_COUNT` zuzulassen, wenn jeder Schlüssel
    einer der drei des Starters ist; der Entscheid verlangt auch Zahl, Werte und Reihenfolge.
46. **Der echte Pfad von `lauf.json` (Abschnitt 13.7; bis zum Zusammenführen OPEN 36).** Der echte Pfad wird erst im Einschluss-Fall der Installation geprüft. Bis
    dahin belegen die Fälle `u-…` den Ablauf mit dem Inhalt der Datei als Eingabe der Bibliothek, und ein Test am gebauten Programm
    belegt nur die Ablehnung mit diesem Pfad. alt: `exporttor` in `NAHT_CRATES` aufnehmen; die Naht dafür gibt es nicht mehr.
47. **Zustimmung ohne Einschluss (Abschnitt 13.7; bis zum Zusammenführen OPEN 37).** Am Mac ohne Einschluss kann ein Agent, der als Person läuft, `<git>/config`
    selbst schreiben oder `einrichtung-umstellen` aufrufen und so zustimmen. Unter Linux verhindert das der Einschluss. Empfehlung:
    Die Grenze am Mac in der Beschreibung des Produkts nennen; die sichere Grenze bleibt dort der Server (A160).
48. **Klone mit geliehenen Objekten (Abschnitt 13.7; bis zum Zusammenführen OPEN 38).** Ein Repo mit Inhalt in `objects/info/alternates` oder
    `objects/info/http-alternates` (etwa ein Klon mit `--reference`) ist für den Pilot gesperrt. Empfehlung: erst messen, wie der
    Klon des Agenten der Kette folgt und welche Ordner der Einschluss dafür binden muss, dann entscheiden.
49. **Geschlossen (15.12.2026): Startprüfung rot nach `einrichtung-umstellen` (hergeleitet).** Entscheid des Vertragsinhabers: beides
    gebaut (Abschnitt 13.7). (a) Der Schritt entzieht Gruppe und anderen das Schreibrecht auch an `<git>` und nennt es; mit
    `core.sharedRepository` ändert er nichts und endet mit `et.umstellung_geteilt`. (b) Für `core.hooksPath` gilt im Schritt dieselbe
    Regel wie in der Startprüfung (Abschnitt 13.4, (b)), im Code dieselbe Funktion (`hook::config_urteil`). Belegt durch `u-rechte`
    (Schritt `umask`: `git init` mit umask 002, danach ist die Startprüfung grün), `u-geteilt` und `u-hookpfad`. alt: (a) Mit umask
    002 legt git auch den Ordner `<git>` mit Schreibrecht für die Gruppe an; der Schritt entzog das Recht nur an `<git>/config`, die
    Startprüfung urteilt auch über `<git>`. (b) Der Schritt las den letzten Wert und nahm einen relativen Pfad an. In beiden Lagen
    endete der Schritt mit rc 0 und die Startprüfung mit `et.hookpfad_falsch`.
50. **Eigenes nacktes Repo des Agenten (14.12.2026, offen; Nummer 50, weil die Zweige der Windows-Prüfung 36 bis 38 schon
    vergeben).** Heute teilen Agent und Mensch einen gemeinsamen Git-Ordner; der Agent
    verschiebt darin Zweige des Menschen (OPEN 16, Vertrag `start`, OPEN 58). Fehlerszenario: Der Mensch pusht danach, und sein Push
    nimmt die Commits des Agenten mit. Empfehlung: Der Agent bekommt ein eigenes nacktes Repo; der Mensch holt per `fetch` und `merge`,
    die Objekte des Menschen kommen per `objects/info/alternates` nur lesend. Dann erreicht kein Ref des Agenten einen Zweig des
    Menschen. Entscheidung nach dem Test im Team.
51. **`pre-push` ruft `wb-export-tor` ohne Pfad (15.12.2026, offen beim Vertrag `paket`).** Abschnitt 13.3 beschreibt die Datei
    `pre-push` als Aufruf `wb-export-tor hook pre-push`; den Inhalt legt das Paket fest (Annahme T5). Ohne Pfad startet die Shell
    des Hooks das Programm aus `PATH` des Agenten, denn git reicht `PATH` an den Hook weiter. **Fehlerszenario (hergeleitet):** Der
    Agent ruft `PATH=/eigen:$PATH git push origin main` mit einem eigenen Programm `/eigen/wb-export-tor`, das mit rc 0 endet. Der
    ganze Hook ist ersetzt, und der Push läuft ohne Prüfung durch. Empfehlung: Der Inhalt von `pre-push` und `pre-commit` nennt das
    Programm mit absolutem Pfad. Den Antrag an den Vertrag `paket` stellt der Vertragsinhaber.
52. **Vertrautes git unter Windows (15.12.2026, geschlossen).** (a) Geschlossen (15.12.2026): `wer_des_prozesses` liest unter
    Windows die Person (`TokenUser`) und, im AppContainer, dessen SID (`TokenAppContainerSid`) aus dem eigenen Token
    (`winsys::prozess_konto`). Jeder Eintrag auf dem Weg des git wird mit `winsys::schreibbar_fuer_prozess` geprüft: Besitz der
    Person oder des AppContainers, Null-Liste oder ein Schreibrecht aus der Zugriffsprüfung von Schritt 6d (Gruppen und Verbote wie
    dort) machen ihn schreibbar (Abschnitt 13.3). Ein nicht lesbares Token ergibt kein vertrautes git und damit `et.intern`.
    Unit-Tests: `token::tests` und `sys::windows::token::tests` in `winsys`, `ohne_konto_kein_git`, `tests_git_windows` und
    `wer_aus_dem_token` in `exporttor`; die Tests mit echten Rechten laufen nur unter Windows. Noch nicht gemessen: der Lauf im
    AppContainer der Windows-VM (Weg G). alt: Das Crate liest unter Windows die Zugriffslisten, kennt dort aber das Konto des
    laufenden Prozesses nicht (Funktion `wer_des_prozesses`); darum ist dort kein git der Systempfade vertraut, und jeder Aufruf
    endet mit `et.intern`. Offen: die Person und ihr AppContainer aus dem Token des Prozesses; dann gilt dieselbe Regel für
    `C:\Program Files\Git`, und ein git aus einem Ordner eines Nutzers ist nicht vertraut. alt: Das Crate liest unter Windows keine
    Rechte. (b) Geschlossen (15.12.2026): `git_pruefen` prüft jeden Eintrag mit `eintrag_schreibbar` und die Glieder der Kette mit
    `glied_ordner`, wie `ordner_pruefen` (Unit-Test `git_aus_der_hookdatei`). alt: nur das Ende der Kette. (c) Entschieden (Entscheid des Vertragsinhabers, 15.12.2026): Die Regel für das vertraute git der Systempfade ist
    dieselbe wie für ssh: Datei und jeder Ordner darüber sind für das Konto des laufenden Prozesses nicht schreibbar und nicht in
    seinem Besitz, kein Besitzer root verlangt. Folge: Ein git des Menschen außerhalb der Systemordner (Homebrew unter
    `/usr/local`) gilt für ein eigenes Konto des Agenten als vertraut; läuft der Agent unter dem Konto des Menschen, gilt es nicht.
    Grund: gleiche Regel an beiden Stellen, und der Einschluss der Mutanten zeigt root als uid 65534. Abweichung vom Hinweis des
    Vertrags `paket` (Homebrew nie vertraut).
53. **Kleine Befunde des zweiten Reviews der Stufe 9a (15.12.2026; Urteil des Bearbeiters, offen beim Vertragsinhaber).**
    (a) k1 (`cmd` und PowerShell) ist gebaut: `^`, `%` und `@` (Abschnitt 13.2, Ränge 3 bis 5). (b) k4 (Namen einer Datei von `-f`
    unter Windows) ist gebaut (Rang 2). (c) k2: `git hash-object -t commit -w --stdin` mit `git update-ref` und `git fast-import`
    machen einen Commit ohne `pre-commit` (hergeleitet). Nicht gebaut: `pre-push` prüft diese Commits weiter, und der Satz zu
    `commit-tree` bleibt wörtlich wahr; ein Weg aus vielen gewöhnlichen Befehlen ließe sich nur mit hohen Kosten der Verfügbarkeit
    sperren. (d) k3: Ein neuer Worktree aus `git worktree add` hat keine `config.worktree` mit `core.hooksPath`; ein Commit dort läuft
    ohne `pre-commit`, ein Push ohne `pre-push` (hergeleitet aus Abschnitt 13.3). Nicht gebaut, weil es die Arbeit mit Worktrees
    ändert; Empfehlung: `git worktree add` mit Rang 2 ablehnen, Entscheidung beim Vertragsinhaber; bis dahin ist die Grenze der
    Server (A160). (e) k5: `-c core.worktree=…` wirkt wie `--work-tree` nur bei einem relativen `core.hooksPath`; die festen Bytes
    (Vertrag `start`) nennen einen absoluten Pfad. Nicht gebaut. (f) k6: Ein Fall unter Windows für die Ordner über dem Ziel eines
    Links fehlt; er gehört zum Zweig der Windows-Prüfung (OPEN 52).
54. **Geschlossen (15.12.2026): Ort von `core.hooksPath`, kein Bytevergleich von `config.worktree`, kein `--mensch`.** Der Starter
    schreibt keinen Hookpfad mehr in eine `config.worktree`; die Sitzung bekommt ihn aus der Umgebung (Abschnitt 13.3; am Code von
    `crates/lauf` und `crates/einschluss` gelesen). Zeile (c) in Abschnitt 13.4 gilt darum ohne Ausnahme, auch für die Datei des
    Agenten. Die Startprüfung urteilt über jeden Eintrag in `<git>/config` (`hook::config_urteil`) und lehnt den Schlüssel in jeder
    `config.worktree` ab; der letzte Wert allein zählt nicht mehr (Z53, Z76). **Ohne Bytevergleich bleibt (hergeleitet):** Solange der
    Agent in einem verknüpften Worktree arbeitet, trägt seine `config.worktree` die Zeilen von `[gc]` und `[repack]`. Ändert jemand
    sie außerhalb des Einschlusses nach dem Rücklesen durch „Lauf starten“, merkt das Tor es nicht. Den Hookpfad trifft das nicht:
    Der Schlüssel und ein Include in der Datei sind rot, und die Werte der Umgebung gelten vor jeder Datei. Im eigenen Repo des
    Agenten gibt es die Datei nicht.
    alt (derselbe Tag): Offen war, dass „Lauf starten“ die Datei noch mit `core.hooksPath` schrieb.
    alt (vorübergehende Lockerung, Entscheid des Orchestrators und des
    Vertragsinhabers): Die Startprüfung vergleicht die `config.worktree` des Agenten nicht mit den festen
    Bytes, die „Lauf starten“ schreibt (Abschnitt 13.3), und kennt keinen Schalter `--mensch`. **Verlust:** Ändert jemand außerhalb des
    Einschlusses die Datei zwischen dem Rücklesen durch „Lauf starten“ und dem Start, etwa die Zeilen von `[gc]` oder `[repack]`, merkt
    das Tor es nicht, solange der letzte Wert von `core.hooksPath` stimmt. Ein Include in der Datei lehnt es ab. Dasselbe Fehlerbild
    nennt der Vertrag `start`, OPEN 59. Grund der Lockerung: Nach Weg G steht `core.hooksPath` im Repo
    der Person in `<git>/config`, und die strenge Regel lehnte genau das ab. Der Punkt schloss erst mit `einrichtung-umstellen` und
    dem Umbau des Starters.
    alt (gebaut am 15.12.2026, vor dem Zusammenführen zurückgenommen): Ohne Schalter war die eigene `config.worktree` Byte für Byte
    gleich den festen Bytes; `core.hooksPath` hatte genau einen Wert, und der stand in dieser Datei; `extensions.worktreeConfig` stand
    nur in `<git>/config` und war `true`. Mit `--mensch` entfiel nur der Bytevergleich.
55. **Ort und Prüfung der leeren Konfigurationsdatei unter Windows (16.12.2026, Ort entschieden vom Orchestrator).** Die Datei
    `leer.gitconfig`, 0 Byte, in der Wurzel des Produktordners; das Paket legt sie hin (Vertrag `paket`), und `lauf` prüft sie mit
    `leere_konfig`. Hier steht dieselbe Datei, geprüft mit der Liste der Hookdateien (Abschnitt 13.3, „`GIT_CONFIG_GLOBAL`“). Fehlt sie
    oder ist ihre Prüfung rot, startet kein Aufruf (`et.hook_fehlt`, `et.git_konfig`). Offen: (a) Der letzte Teil der Prüfung von
    `lauf`, `winsys::gitordner::nur_verwaltung_schreibt` (nur `SYSTEM` und die Administratoren besitzen und schreiben die Datei), liegt
    in diesem Stand von `winsys` nicht vor, und ein Aufruf von `lauf` ist nicht erlaubt (Abhängigkeit). Hier gilt statt dessen die Prüfung
    der Rechte des Hookordners (`schreibbar` für Person und AppContainer, nach 13.4), die sagt, dass die Datei nicht schreibbar ist; sie
    sagt nicht, dass nur Verwaltung sie besitzt. Empfehlung: Sobald `winsys` die Funktion hat, ruft `exporttor` sie in `leere_datei`
    mit auf. (b) Dass der Hookordner der Produktordner ist, nehme ich aus dem Vertrag („Hook `pre-push` im Produktordner“); ist die
    Wurzel des Produktordners ein anderer Ordner als der Hookordner, muss der Ort geändert werden. (c) Die Messung in der Windows-VM, ob
    `NUL` oder eine leere Datei für `GIT_CONFIG_GLOBAL` gilt und ob `git --version` ohne den Wert eine Nutzerdatei liest. (d) Der Bau
    ist ohne Windows-Compiler geschrieben; der zentrale Lauf auf `x86_64-pc-windows-gnu` und `-msvc` prüft ihn.

<!-- vom Bauvorgang angefuegt -->
> Hinweis: Dieser Text nennt Werkzeuge, die in diesem Klon nicht liegen: `SKILL.md` `pi` `work`.
> Sie gehoeren zum Setup der Maschine, aus der dieser Baum stammt; hier fehlen
> sie mit Absicht. Wer sie braucht, schreibt sich seine eigenen.
> *Named here, not shipped here.*
