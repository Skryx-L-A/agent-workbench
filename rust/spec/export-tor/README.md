# Vertrag export-tor: Export- und Push-Tor für Firmen- und Kundenrepos (Fassung 1, Entwurf, Stand 08.12.2026)

Der Vertrag legt fest, was in ein Firmen- oder Kundenrepo gelangen darf und wie das Produkt es vor Export und Push prüft. Er legt
Eingaben, Prüfstufen, Codes, Ausgabe, Protokollzeile, Exitcodes und den Anschluss an das Gate fest. Das Crate `exporttor` setzt die
Prüfstufen, das Programm, den Hook `pre-push` und die Startprüfung um; das Crate `gate` setzt das Modul `push` um. Alle Fälle liegen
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
  weist Trailer nach einer zweiten Liste ab (Team-Issue 7, Wunsch 3). Beide Listen sind leer, also aus, solange kein Admin sie füllt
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

Dazu: Team-Issue 7 (Export und Push in Firmen- und Kundenrepos nur mit Produktinhalt; Wunsch 3: Commit-Identität und Trailer nach
Firmen- und Kundenvorgabe, keine Agenten-Trailer als Standard), Plan des Neubaus, Abschnitt 11 (Issue 7) und
Abschnitt „Nach dem Pilot (Fragerunde 01.12.2026)“, Grundsätze 1, 4, 6 und 8 (Schnittstelle zuerst, Sicherheitsregeln einmal als
Bibliothek, Gegenproben über Mutanten, keine Sicherheitsentscheidung aus der Umgebung).

**Entscheide des Orchestrators, 04.12.2026:**

| Nr | Entscheid |
|---|---|
| E1 | Jede Option je Anforderung hat die Vorgabe „aus“: sichere Vorgabe plus Schalter der Admins. Nennt die Anforderung selbst eine Vorgabe, gilt diese, mit ausdrücklich genanntem Unterschied (A84: Zielrepos, Vorgabe aus; A160: gesperrte Zweige, Vorgabe Hauptzweig; E7: Sperre durch einen Entwurf, Vorgabe an, wie `kosten_mitschreiben` im Vertrag `gateway`). |
| E2 | Schnittstelle zuerst: Eingaben, Prüfstufen in fester Reihenfolge mit festen Codes `et.`, Ausgabe ohne Geheimniswert, Protokollzeile, Exitcodes. Kein Ausgang nennt einen gefundenen Geheimniswert oder einen Eintrag der Sperrliste. |
| E3 | Export- und Push-Tor gehören nicht zum Pilot. Sie werden jetzt gebaut und mit Vorgabe „aus“ ausgeliefert. |
| E4 | Das Push-Tor wirkt auf zwei Wegen, beide Pflicht: Das Gate weist `git push --no-verify`, jede Überschreibung der Hooks im Aufruf und `GIT_CONFIG_*` in der Umgebung des Aufrufs ab, jede Form mit eigenem Code und Fall. Der Hook `pre-push` liegt in einem Ordner des Produkts, den der Agent nicht schreiben kann, gebunden über `core.hooksPath`. Ein Hook nur in `.git/hooks` des Worktrees genügt nicht. |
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
| `export_tor.identitaeten` | Team-Issue 7, Wunsch 3 | Liste ≤ 256 von `{"name": "<muster>", "mail": "<muster>"}` ohne Doppel; beide Felder Pflicht, sonst kein Feld. Muster: 1 bis 256 Zeichen ohne Steuerzeichen, ohne `<` und `>`; `*` steht für beliebig viele Zeichen (auch keins), jedes andere Zeichen für sich (Abschnitt 9.7). **Vertraulich** wie die Sperrliste (Personenbezug): Kein Ausgang nennt einen Wert; die Konsole zeigt nur die Zahl. | `[]`: Die Prüfung der Identität ist aus. | Vorschlag (E8) |
| `export_tor.trailer_verboten` | Team-Issue 7, Wunsch 3 | Liste ≤ 64 von Trailer-Namen `^[A-Za-z][A-Za-z0-9-]{0,63}$`; zwei Namen, die nach ASCII-Kleinschreibung gleich sind, lehnt der Lader ab (Fall `v-trailer-doppelt-gross-klein`). Der Lader gibt die Liste sortiert zurück (Byte für Byte); `eintrag` der Funde zählt in dieser Reihenfolge (Abschnitt 6.3). Vertraulich wie die Sperrliste. | `[]`: Die Prüfung der Trailer ist aus. | Vorschlag (E8) |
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
- **Kunde eines Exports** ist der Kunde des Projekts aus dem Start (Vertrag 1), nie eine Angabe des Zielrepos.

## 6. Aufruf, Eingabe, Ausgabe

### 6.1 Aufruf (V)

| Aufruf | Zweck |
|---|---|
| `wb-export-tor --version` | rc 0, stdout genau `wb-export-tor <a.b.c>` und LF |
| `wb-export-tor pruefe --seite <push\|export> --optionen <pfad> [--pflichten <pfad>] [--verbraucht <pfad>]` | Entscheidung über die Eingabe auf stdin; Kern für Fälle, Hook und Server |
| `wb-export-tor hook pre-push <remote-name> <remote-url>` | vom Hook `pre-push` aufgerufen; baut die Eingabe aus dem Repo (Abschnitt 13.3) |
| `wb-export-tor einrichtung-pruefen --hookordner <pfad> --repo <pfad> --konto <kennung>` | Startprüfung des Hookordners (Abschnitt 13.4) |
| `wb-export-tor push --hookordner <pfad> --repo <pfad> --url <url> --quelle <ref> --ziel <ref>` | Push eines Menschen aus dem Worktree eines Agenten (Abschnitt 13.6) |

Jede Option höchstens einmal, jede mit genau einem Wert, in beliebiger Reihenfolge. Jeder andere Aufruf endet mit rc 64, leerem
stdout und der Zeile `wb-export-tor: et.aufruf` auf stderr; das Programm liest dann weder stdin noch eine Datei.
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
bei jeder Ablehnung und jedem Fehler.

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
| `et.hook_fehlt`, `et.hookordner_schreibbar`, `et.hookpfad_falsch` | Startfehler | `Hook fehlt`, `Hookordner schreibbar`, `core.hooksPath falsch` | 1 |
| `et.ziel_nicht_eingetragen` | Ablehnung (nur Hook, Stufe 8 des Hooks) | `Ziel nicht eingetragen` | 1 |
| `et.mensch_fehlt` | Ablehnung (nur `push`, Abschnitt 13.6) | `Kein Mensch am Befehl` | 1 |
| `et.push_gescheitert` | Fehler (nur `push`, Abschnitt 13.6) | `Push gescheitert` | 1 |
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
| 5 | Zweig in `gesperrte_zweige` ohne Freigabe; Freigabe für anderen Hash, Ziel oder Zweig; Freigabe schon verbraucht | `et.zweig_gesperrt`, `et.freigabe_ungueltig`, `et.freigabe_verbraucht` | push |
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
    1. Den Ordner der Datei per `lstat`: ein Ordner (kein Verweis), Modus genau 0711, Besitzer nicht das Konto aus `hook.json`
       (root ist immer erlaubt). Das Konto des Dienstes kennt der Hook nicht; darum gilt der Besitzer als richtig, wenn er nicht das
       Konto des Agenten ist. Sonst gilt der Zustand als offen.
    2. Die Datei per `lstat` (`AT_SYMLINK_NOFOLLOW`): Nur `ENOENT` heißt kein Zustand. Jede andere Antwort, jede vorhandene Datei
       und jede andere Art (auch ein Verweis, der ins Leere zeigt) heißt offen.
    Mit `entwurfsmarkierung` true und `entwurf_sperrt` true lehnt Stufe 17 den ganzen Push dann mit `et.entwurf_offen` ab (fail
    closed); eine Pflichtendatei, die sich nicht lesen lässt, gilt dafür als an (der Kern lehnt sie auf seiner Stufe vorher ab). Eine
    frühere Stufe behält ihre Ablehnung; `et.entwurf` je Datei und Stufe 18 treten dahinter zurück. Ohne offenen Zustand prüft
    Stufe 17 wie bisher die Marke je Datei. Unter anderen Systemen als Unix gilt der Zustand immer als offen.
  - Bewusste Grenze: Ein fremdes Konto kann für eine bekannte oder geratene Kennung erfahren, ob der Arbeitsordner offen ist; den
    Inhalt der Datei und die Liste des Ordners sieht es nicht.
  - Bau: `nachstufe_17`, `entwurf_offen` und `entwurf_sperrt` in `rust/crates/exporttor/src/hook.rs`, mit den Tests
    `nachstufe_17_vor_der_marke_und_stufe_18`, `entwurf_sperrt_nur_mit_markierung_und_sperre` und
    `entwurf_offen_nur_ohne_datei_im_richtigen_ordner` (auch der Ordner mit falschem Modus oder Besitzer).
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
| Start einer Sitzung | der Starter (Vertrag `start`) | `wb-export-tor einrichtung-pruefen` | Hookordner, Repo, Konto des Agenten | `et.hook_fehlt`, `et.hookordner_schreibbar`, `et.hookpfad_falsch` |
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
(ohne Groß- und Kleinschreibung).

| Rang | Code | Regel |
|---|---|---|
| 1 | `gate.push_git_config_env` | Der Text enthält `GIT_CONFIG` ohne Groß- und Kleinschreibung am Anfang eines Bezeichners. Das gilt für jeden Befehl, nicht nur für Pushes, weil eine gesetzte Variable in der Shell des Harness für spätere Aufrufe bleibt. |
| 2 | `gate.push_hookpfad` | Ein git-Aufruf mit `-c <name>=…` oder `--config-env=<name>=…`, oder `git config` mit `<name>` als Argument, wobei `<name>` ohne Groß- und Kleinschreibung `core.hooksPath`, `include.path` oder `includeIf.<…>.path` ist. Das gilt für jeden Unterbefehl. |
| 3 | `gate.push_no_verify` | Ein git-Aufruf mit Unterbefehl `push` und einem Argument, das ein Anfang von `--no-verify` mit mindestens 8 Zeichen ist (git nimmt eindeutige Abkürzungen an). |
| 4 | `gate.push_unklar` | Ein git-Aufruf mit Unterbefehl `push` und einem Argument mit `$`, `` ` `` oder `%`; ein git-Aufruf mit einer unbekannten globalen Option vor dem Unterbefehl, mit `$` im Unterbefehl oder mit einem unbekannten Unterbefehl (ein Alias könnte `push --no-verify` sein); ein Text, der sich nicht zerlegen lässt, und `push` enthält. |
| 5 | `gate.commit_no_verify` | Ein git-Aufruf mit Unterbefehl `commit` und einem Argument, das ein Anfang von `--no-verify` mit mindestens 8 Zeichen ist, oder mit `-n` allein oder in einem Bündel kurzer Optionen (`-an`, `-nm`). Der Wert einer Option ist kein Argument: Nach `-m`, `-F`, `-C`, `-c` und `-t` ist der Rest des Bündels oder, ohne Rest, das nächste Wort der Wert (`-m -n`, `-mn`); nach `-S` und `-u` ist es nur der Rest des Bündels. Die ausgeschriebenen langen Optionen mit Wert (`--author`, `--cleanup`, `--date`, `--file`, `--fixup`, `--message`, `--pathspec-from-file`, `--reedit-message`, `--reuse-message`, `--squash`, `--template`, `--trailer`) nehmen das nächste Wort; eine Abkürzung davon nicht (fail closed). Nach `--` ist jedes Wort ein Pfad. |

Die bekannten globalen Optionen sind `-C`, `-c`, `-p`, `-P`, `--git-dir`, `--work-tree`, `--namespace`, `--exec-path`, `--no-pager`,
`--paginate`, `--bare`, `--no-replace-objects`, `--literal-pathspecs`, `--glob-pathspecs`, `--noglob-pathspecs`, `--icase-pathspecs`,
`--no-optional-locks` und `--config-env`. Die bekannten Unterbefehle sind die von `git help -a` der Fassung, die das Paket nennt, dazu
`lfs` und `flow`. Der höchste Rang entscheidet. Die Funktion liest weder Uhr noch Umgebung noch Datei und hält die Frist des Gate.

**Rang 5 (Entscheid des Vertragsinhabers, 14.12.2026; schließt OPEN 6).** `git commit --no-verify` überspringt den Hook `pre-commit`
wie `git push --no-verify` den Hook `pre-push`. Darum weist das Gate ihn mit eigenem Code ab. Der Rang steht hinter Rang 4, damit die
Nummern und Codes der Ränge 1 bis 4 bleiben; beide Codes sind Ablehnungen. Fälle: `g-commit-no-verify` und die Gegenproben in
`g-erlaubt` (`git commit -m x`, `git commit --amend`, `git log -n 3`, `git commit -m "-n"`, `git commit -mn`, `git commit -- -n`); im Gate
Fall G-48. Grenze (hergeleitet): Ein `$` im Commit-Befehl bleibt erlaubt; `x=-n; git commit $x` umgeht den Rang (OPEN 36). alt: vier
Ränge.

### 13.3 Hook `pre-push` im Produktordner (V)

- Der Hookordner gehört zur Installation des Produkts und ist für das Konto des Agenten nicht schreibbar. Er enthält die Datei
  `pre-push`, die nur `wb-export-tor hook pre-push "$@"` aufruft und dessen rc weitergibt, und die Datei `pre-commit`, die nur
  `wb-export-tor hook pre-commit` aufruft und dessen rc weitergibt. alt: nur `pre-push`. Beide legt das Paket in den Hookordner der
  Installation (Vertrag `paket`, offen bei dessen Inhaber; Annahme T5).
- Der Starter setzt `core.hooksPath` des Worktrees auf den Hookordner (`git config --worktree`). Die Datei `config.worktree` liegt im
  gemeinsamen Git-Ordner außerhalb des Arbeitsordners; das Gate lehnt Schreiben dorthin ab (Vertrag `gate`, Stufe 8), und
  `git config core.hooksPath` lehnt Rang 2 ab. Ein Hook in `.git/hooks` läuft dann nie (Fall `h-eigener-hook`).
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
  Sitzung über `hook.json` neben `pre-push`: `{"fassung": 1, "konto": "<uid>", "optionen": "<pfad>", "pflichten": "<pfad>"}`, dazu
  wahlweise `"sitzung"`, `"freigabe"`, `"verbraucht"` und `"entwurf"` (je ein Pfad oder `null`; `entwurf` seit dem 10.12.2026, die
  Zustandsdatei des Entwurfs der Sitzung nach Abschnitt 10.3). Die Sitzungsdatei hat die Form
  `{"projekt": "<projekt>", "kunde": "<kunde>" | null}`. Grund: Eine Umgebungsvariable oder ein Aufrufargument wäre eine
  Sicherheitsentscheidung aus der Umgebung (Grundsatz 8); Rang 2 des Gate sperrt nur `core.hooksPath` und `include`, nicht andere
  Schlüssel der git-Konfiguration, und git reicht der Hook-Datei keine eigenen Argumente durch. Regeln, bei jedem Lauf des Hooks
  geprüft (fail closed):
  - `hook.json` und Hookordner haben dieselben Rechte wie in der Startprüfung (Abschnitt 13.4): Besitzer nicht das Konto aus
    `hook.json`, kein Schreibrecht für Gruppe und andere, Links aufgelöst. Ist das rot, endet der Hook mit `et.hookordner_schreibbar`;
    fehlt `hook.json` oder ist sie keine Datei, mit `et.hook_fehlt` (Fall `h-eigener-hook`, Schritt `hook-json-schreibbar`).
  - Jeder Pfad ist absolut; ein relativer Pfad ist `et.hook_fehlt`. Ein Pfad unter dem Arbeitsbaum des Repos (nach Auflösen von
    Links) ist `et.hookordner_schreibbar`.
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
- Der Hook fängt auch den Push eines Menschen im selben Worktree (Fall `h-push-ausserhalb`), weil `core.hooksPath` für jeden Aufruf
  von git im Worktree gilt.
- **Hook `pre-commit` (Entscheid des Vertragsinhabers, 14.12.2026; schließt OPEN 7).** A77 gilt nach der Anforderung „vor Commit und
  Export“. Vor dem Commit prüft der Hook `pre-commit` desselben Hookordners; das Gate prüft beim Schreiben nicht (die Prüfung mit
  `create` bleibt außerhalb dieses Entscheids). `hook pre-commit` hat kein weiteres Argument und liest stdin nicht. Er läuft so:
  1. `hook.json` und Hookordner wie beim Hook `pre-push`: dieselbe Rechteprüfung, dieselben Regeln für die Pfade und dieselbe feste
     Umgebung jedes git-Aufrufs. Fehlt `pre-commit` im Hookordner, gilt `et.hook_fehlt` auch für `pre-push`, weil beide dieselbe Prüfung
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
  `cherry-pick`, `revert` und `rebase` und nicht bei `commit-tree`. Diese Commits prüft A77 erst der Hook `pre-push` (OPEN 36).
  Bau: `rust/crates/exporttor/src/vorcommit.rs`, Unit-Tests `gestagte_dateien_mit_inhalt`, `basis_vor_und_nach_dem_ersten_commit`
  und `a77_vor_dem_commit`.
- **Push eines Menschen aus dem Worktree eines Agenten (Entscheid des Orchestrators, 10.12.2026).** Das Produkt pusht nie mit der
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
  `core.sshCommand` gelesen haben. Trifft eine Regel nicht zu, oder nennt die Ausgabe von `-G` nicht genau einen Host, ist das Ziel
  nicht abbildbar und gilt als eingetragen (Abschnitt 7, Punkt 5; fail closed). Fälle: `h-alias-ssh-config`, `h-ssh-github-443`,
  `h-ssh-im-path-fremd`, `h-sshcommand-fremd`, `h-proxycommand`. Grund: Ein Alias in der ssh-Konfiguration führt einen fremden Namen
  auf ein Zielrepo; ein ssh, das der Agent wählt, könnte jeden Host nennen. Gemessen: `ssh -G` liest die Nutzerkonfiguration aus dem
  Heimordner der Passwortdatenbank, nicht aus `HOME`. Die Fälle setzen den Alias darum mit `-o HostName` in `core.sshCommand`.
  Die Abbildung über `ssh -G` gilt nur, wo `ssh -G` seine Konfiguration lesen kann; sonst prüft der Hook den Inhalt
  (Entscheid des Vertragsinhabers, 08.12.2026). Gemessen: Im Einschluss der Mutanten (Nutzer-Namensraum) gehören die Dateien
  unter `/etc/ssh` scheinbar `nobody`, und `ssh -G` endet mit rc 255. Der Läufer stellt das mit einem eigenen Aufruf fest; dann
  gilt für die drei Schritte, die die Abbildung zeigen, die Erwartung `ohne_ssh_g` (Inhaltsprüfung), und er schreibt
  „ssh -G hier nicht messbar, 3 Schritte nur fail closed“.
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
  und Startprüfung) entsteht in einer einzigen Funktion. Sie entfernt aus der Umgebung jede Variable `GIT_CONFIG*`, `GIT_SSH`,
  `GIT_SSH_COMMAND` und `GIT_PROXY_COMMAND` und setzt `GIT_CONFIG_NOSYSTEM=1`, `GIT_CONFIG_GLOBAL=/dev/null`,
  `GIT_ALLOW_PROTOCOL=https:ssh` (die Formen mit Normalform, Abschnitt 7; eine Liste des Aufrufers verengt sie, erweitert sie nie),
  `GIT_PROXY_COMMAND` leer, `GIT_TERMINAL_PROMPT=0` und `GIT_OPTIONAL_LOCKS=0`. Vor den Unterbefehl setzt sie
  `--no-replace-objects -c core.hooksPath=/dev/null -c core.fsmonitor=false -c protocol.ext.allow=never -c core.sshCommand=ssh
  -c core.gitProxy=`. Grund: Der Agent schreibt jeden Schlüssel der Repo-Konfiguration außer `core.hooksPath` und `include*`;
  ohne feste Umgebung startete `diff-tree` `core.fsmonitor` und `ls-remote` `core.sshCommand`, `core.gitProxy` und `ext::`, außerhalb
  des Einschlusses mit den Rechten eines Menschen (Fall `h-git-haertung`, je Weg ein Schritt mit Gegenprobe). Gemessen (macOS,
  git 2.54.0, je Maßnahme einzeln): `-c core.fsmonitor=false` schließt fsmonitor; `GIT_CONFIG_GLOBAL=/dev/null` und
  `GIT_CONFIG_NOSYSTEM=1` schließen einen Eintrag in Nutzer- und Systemkonfiguration; `-c core.sshCommand=ssh` schließt
  `core.sshCommand`; `-c protocol.ext.allow=never` und `GIT_ALLOW_PROTOCOL` schließen `ext::` und eine Umleitung per `insteadOf`
  auf `ext::`, `-c protocol.allow=never` allein nicht; `-c core.gitProxy=` allein schließt `core.gitProxy` des Repos **nicht**
  (git nimmt den ersten passenden Wert, die Befehlszeile kommt zuletzt), `GIT_PROXY_COMMAND` leer und `GIT_ALLOW_PROTOCOL` schon. Kein
  Unterbefehl des Hooks startet einen Hook aus `.git/hooks`; `-c core.hooksPath=/dev/null` sichert spätere Unterbefehle.
  Ausnahmen in der Funktion: (a) `core.hooksPath` liest der Hook mit `--show-scope` und nimmt den letzten Wert, der nicht von der
  Befehlszeile kommt; er liest damit nur Repo und Worktree, wo der Starter den Wert setzt (Annahme T1). (b) `core.sshCommand` für die
  Abbildung über `ssh -G` liest er mit System- und Nutzerkonfiguration wie der Push selbst, ohne den Wert der Befehlszeile. Grund: Der
  Aufruf liest nur einen Schlüssel und startet kein Programm (gemessen); ohne diese Ebenen sähe der Hook ein ssh-Programm des Nutzers
  nicht und bildete den falschen Host ab.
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
| Hookordner vorhanden, `pre-push` und `pre-commit` darin je eine Datei (alt: nur `pre-push`) | `et.hook_fehlt` |
| Hookordner, `pre-push` und `pre-commit` für `--konto` nicht schreibbar: unter POSIX Besitzer nicht das Konto und kein Schreibrecht für Gruppe und andere; unter Windows kein Schreibrecht für die SID des Kontos und seinen AppContainer | `et.hookordner_schreibbar` |
| `core.hooksPath` im Repo zeigt nach Auflösen von Links auf den Hookordner | `et.hookpfad_falsch` |

rc 0 mit `{"entscheidung":"erlaubt","code":null}`; sonst rc 1 mit `{"entscheidung":"abgelehnt","code":"<code>"}`. Ist die Prüfung rot,
startet die Sitzung nicht und meldet den Code (Annahme T1).

**Bau-Vermerk (Entscheid des Orchestrators, 08.12.2026).** Die Startprüfung verlangt neben `pre-push` und `pre-commit` auch `hook.json`
(Abschnitt 13.3) als Datei im Hookordner und prüft alle drei mit denselben Rechten (alt: `pre-push` und `hook.json`; `pre-commit` seit
dem Entscheid vom 14.12.2026, Fall `e-einrichtung`, Schritt `pre-commit-fehlt`). `--konto` ist eine Dezimalzahl (uid); `konto` in
`hook.json` muss ihr gleichen, sonst `et.hook_fehlt`. Geprüft werden außerdem die Ordner, in die die drei Dateien nach Auflösen von Links fallen,
und jeder Ordner über dem Hookordner (wer einen Elternordner umbenennen darf, setzt einen anderen Ordner an seine Stelle); ein Ordner
darüber mit Sticky-Bit gilt nicht als schreibbar. Das ist strenger als die Tabelle. Grund: dieselbe Prüfung läuft im Hook bei jedem
Push (Grundsatz 8). Gebaut ist nur die Seite POSIX. Unter Windows endet die Prüfung mit `et.hookordner_schreibbar` (fail closed), weil
das Produkt noch keine Funktion hat, die Schreibrechte einer SID aus der DACL liest (OPEN 24).

### 13.5 Was das Gate nicht abfängt (hergeleitet)

Das Gate liest nur den Befehlstext. Es sieht keine Umgebung, die der Harness schon beim Start trägt, und keinen Umweg über eine Datei
(etwa ein Skript, das `git push --no-verify` enthält und dann ausgeführt wird). Ein Schreiben in `config.worktree` per Shell-Umleitung
erkennt es nur, wenn der Pfad im Befehl steht. Darum bleibt die Sicherung im Endprodukt der Server (A160); OPEN 4 nennt die Restwege
und eine Empfehlung.

### 13.6 Befehl `push` für den Push eines Menschen (V; Entscheid des Vertragsinhabers, 10.12.2026; schließt OPEN 33)

```
wb-export-tor push --hookordner <pfad> --repo <pfad> --url <url> --quelle <ref> --ziel <ref>
```

Ein Mensch pusht damit einen Commit oder ein Tag-Objekt aus dem Worktree eines Agenten an ein Ziel, ohne der Konfiguration des
Agenten zu vertrauen. Der Befehl liest im Repo des Agenten nur mit der festen Umgebung (Abschnitt 13.3). Er pusht aus einem
Wegwerf-Repo des Menschen, das nur eigene, geprüfte Objekte enthält. Der Hook `pre-push` prüft dabei wie bei jedem Push. Grund:
Außerhalb des Einschlusses liefen Programme aus der `.git/config` des Agenten sonst mit den Rechten des Menschen, und `insteadOf`
oder `pushInsteadOf` führten den Push an ein anderes Ziel (Abschnitt 13.3, Absatz „Push eines Menschen aus dem Worktree eines
Agenten“).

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
| 4 | Rechte von Hookordner, `pre-push` und `hook.json` für das Konto aus `hook.json` wie im Hook (Abschnitt 13.4, Bau-Vermerk) | `et.hook_fehlt`, `et.hookordner_schreibbar` |
| 5 | `core.hooksPath` des Repos zeigt nach Auflösen von Links auf den Hookordner (wie Abschnitt 13.4); kein Pfad aus `hook.json` liegt unter dem Arbeitsbaum des Repos (wie im Hook) | `et.hookpfad_falsch`, `et.hookordner_schreibbar` |
| 6 | `--quelle` löst im Repo genau einmal zu einem vollen Hash eines Commits oder Tag-Objekts auf (`rev-parse --verify --end-of-options`, dann `cat-file -t`) | `et.eingabe` |
| 7 | Wegwerf-Repo anlegen, die Refs des Ziels holen, die Objekte kopieren und prüfen (unten) | `et.push_gescheitert` (Holen), `et.intern` |
| 8 | Push des Hashes; der Hook entscheidet (unten) | Code des Hooks, `et.push_gescheitert` |

**Nachweis des Menschen (Entscheid 1 A).** Der Befehl legt seinen Wegwerf-Ordner neu an (unten); dessen Besitzer ist die effektive uid
des Aufrufers. Ist sie das Konto aus `hook.json`, endet er mit `et.mensch_fehlt` (rc 1). Ist sie 0 (ein Mensch mit `sudo`) und nennt
`SUDO_UID` das Konto aus `hook.json`, gilt dasselbe. Ohne POSIX-Rechte endet er immer mit `et.mensch_fehlt` (fail closed, wie Abschnitt
13.4 unter Windows). Grund: Das Konto ist die Grenze, die das Produkt schon misst, und ein Agent kann seine uid nicht wechseln. Eine
Bestätigung am Terminal wäre kein Nachweis, weil der Harness eines Agenten ein PTY hat. **Grenze:** Teilt ein Mensch das Konto des
Agenten, verweigert der Befehl immer; eine Anmeldung über das Betriebssystem ist nicht gebaut. Der Agent kann den Befehl unter seinem
Konto nicht nutzen, und ein Mensch mit anderem Konto ist nicht durch eine Datei des Agenten zu täuschen: `hook.json` und der Hookordner
sind für das Konto nicht schreibbar (Stufe 4).

**Wegwerf-Repo.** Der Befehl legt im Ordner für temporäre Dateien des Aufrufers einen neuen Ordner mit Modus 0700 an (ein schon
vorhandener Name gilt nie) und darin ein Repo mit dem Hash-Format der Quelle (40 Zeichen sha1, 64 Zeichen sha256). Er setzt in dessen
Konfiguration nur `core.hooksPath` (der Hookordner), `remote.ziel.url` (die URL aus `--url`) und
`remote.ziel.fetch` (`+refs/heads/*:refs/remotes/ziel/*`). Den Ordner löscht er am Ende in jedem Fall.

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
Absatz „Feste Umgebung jedes git-Aufrufs“), mit denselben Variablen und Werten auf der Befehlszeile. Die Aufrufe im Repo des Agenten
(Stufen 5 und 6, Schritt 2) lesen weder System- noch Nutzerkonfiguration. `fetch` und `push` lesen System- und Nutzerkonfiguration
des Menschen (Anmeldung, Proxy, CA): Diese Dateien gehören dem Menschen, dessen uid nicht das Konto ist (Stufe 3). Das Repo des
Agenten liest keiner dieser beiden Aufrufe. Nur für den Push steht nach den festen Werten `-c core.hooksPath=<hookordner>`, damit
der Hook läuft. Der Hook liest `core.hooksPath` wie immer nur aus Repo und Worktree (Ausnahme a); dort steht derselbe Ordner.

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

## 14. Annahmen an den Vertrag gate

| Nr | Annahme | Was gelten muss | Bestätigt durch |
|---|---|---|---|
| G1 | Das Gate ruft `gate::push::pruefe_befehl` für jeden Aufruf der Klasse `shell` als eigene Stufe zwischen seinen Stufen 9 und 10 auf. | Neue Zeile in Abschnitt 5.1 des Vertrags `gate`; ein Treffer beendet die Prüfung. | Gebaut: Stufe 9a in Abschnitt 5.1 des Vertrags `gate`, Fall G-48 des Gate gegen das gebaute Programm in beiden Formaten. alt: Vertragsschritt G9 des Gate; Fälle `g-…` gegen das gebaute Gate in beiden Formaten |
| G2 | Die vier Codes `gate.push_…` und der Code `gate.commit_no_verify` (seit dem 14.12.2026) stehen in der Codetabelle des Gate als Ablehnung: rc 0 mit `deny` im Format `copilot`, rc 1 im Format `wb`, Grundtexte fest und ASCII. | Neue Zeilen in Abschnitt 6.2 des Vertrags `gate`. | Gebaut: vier Zeilen in Abschnitt 6.2 des Vertrags `gate`, Fall G-48 je Code und Format. alt: G9; Probe je Code und Format wie G-15 |
| G3 | Die Zeilen des Gate nennen nie den Befehl oder ein Argument (Abschnitt 6.1 des Gate), auch nicht für diese Codes. | Die Regel G-16 des Gate gilt für die Fälle `g-…`. | Gebaut: Die Regel G-16 läuft über jede Probe von G-48. alt: G-16 über die neuen Proben |
| G4 | `pruefe_befehl` hält die Frist von 2000 ms des Gate; die Inhaltsprüfungen des Export-Tors laufen nie im Gate. | Keine Ein- und Ausgabe im Modul; Laufzeit linear in der Länge des Befehls. | Messung im Bau: 8 MiB Befehlstext unter 100 ms |
| G5 | Das Gate lehnt Schreiben in `config.worktree` und den gemeinsamen Git-Ordner ab, weil beide außerhalb von `cwd` liegen. | Stufe 8 des Gate gilt für diese Pfade; der Starter legt keinen Arbeitsordner darüber. | Fall des Gate mit `create` auf diesen Pfad; Vertrag `start` |
| G6 | Die Prüfung vor dem Commit nutzt `exporttor::kennzeichnung` für A77. Sie läuft im Hook `pre-commit` des Hookordners, nicht im Gate (Entscheid des Vertragsinhabers, 14.12.2026). alt: „Das Gate vor dem Commit nutzt `exporttor::kennzeichnung` für A77. Woher es den Inhalt der Dateien nimmt, legt der Vertrag `gate` fest.“ | Dieselbe Funktion, kein zweiter Regelsatz. Das Gate weist `git commit --no-verify` mit `gate.commit_no_verify` ab (Rang 5, Abschnitt 13.2). | Gebaut: Hook `pre-commit` (Abschnitt 13.3), Fall `a77-vor-dem-commit`; Stufe 9a des Gate mit Rang 5, Fall G-48. alt: G9; OPEN 7 |
| G7 | `gate` bleibt in `MUTANTS_PFLICHT`; die Mutanten GM1 bis GM12 (Abschnitt 17) werden gefangen. | 0 MISSED für das Modul `push`. | Mutantentor nach dem Bau |

## 15. Annahmen an andere Verträge

| Nr | Vertrag | Annahme | Bestätigt durch |
|---|---|---|---|
| K1 | `einstellungen`, `regelebenen` | Die Schlüssel und die Pflichtendatei aus Abschnitt 5 kommen in den Katalog, nur Admin, nur Ebene `firma`. Der Lader lässt den Eintrag eines Kunden in `ki_kennzeichnung` ohne Gegenstück in `kunden[]` wirkungslos (Code `ebenen.kunde_unbekannt`); er lehnt nicht die ganze Pflichtendatei ab, und für diesen Kunden gelten die Vorgaben der Firma (`entwurf_sperrt` Vorgabe true). alt: Der Lader lehnt einen Kunden in `ki_kennzeichnung` ohne Gegenstück in `kunden[]` ab. Gemessen im Stand dieses Zweigs: `regelebenen` Abschnitt 4 kennt `kunden` als Liste von `{"kunde", …}`, aber weder `ki_kennzeichnung` noch eine Pflichtendatei; die Prüfung ist also noch zu bauen (Abschnitt 15.19 des Eigentümers). | Fassung des Katalogs; Fälle `v-…` und `p-…` |
| K2 | `regelebenen` | Die Pflichtendatei `regelebenen::pflichten::datei` liegt in der Sitzung neben der Regeldatei des Gate, mit denselben Rechten, RFC 8785. Sie hat vier Felder in der Reihenfolge `entwurf_sperrt`, `entwurfsmarkierung`, `fassung`, `ki_kennzeichnung`. alt: drei Felder. | Fall `p-fail-closed` |
| K3 | `regelebenen` | Der Lader setzt die neuen Regeln um: Werte der Sperrliste mindestens 3 Zeichen; Doppel in `push_tor.zielrepos` und Schlüssel in `push_tor.repo_projekte` ohne Groß- und Kleinschreibung abgelehnt; Trailer-Namen ohne Doppel ohne Groß- und Kleinschreibung; Muster ohne `<` und `>`; `push_tor.projekte` nur auf der Ebene `firma`. Jeder Wert unterhalb von `firma` ist `ebenen.ebene_gesperrt`. | Fälle `v-…`; Fälle des Eigentümers in `faelle-setzen/` (Abschnitt 15.17) |
| R1 | `regelebenen`, `protokollzeile` | Jede angenommene Änderung von `export_tor.entwurf_sperrt`, `export_tor.identitaeten` und `export_tor.trailer_verboten` schreibt die Zeile `regel.geaendert` in die Kette. Das Abschalten der Sperre und das Leeren einer Liste sind damit sichtbar. Ob `regelebenen` das für jeden Schlüssel des Katalogs schon tut, bestätigt der Eigentümer des Katalogs: Der Text von Abschnitt 15.6 sagt „jede Prüfung von `setzen` ergibt eine Zeile“ (angenommen wie abgelehnt) mit `alt` und `neu` als Prüfsumme über `{"schluessel", "wert"}`; ein Klartext von Schlüssel oder Wert steht nie in der Zeile. Das ist hergeleitet, nicht für diese Schlüssel gemessen. Ein eigenes Feld für den Schlüssel in der Zeile bräuchte Vertrag `protokollzeile` (Abschnitt 6.6); diese Fassung verlangt es nicht. | Stand des Eigentümers; Fälle des Eigentümers zu `setzen` |
| T1 | `start` | Der Starter setzt `core.hooksPath` per `git config --worktree`, ruft `einrichtung-pruefen` und startet bei rc ungleich 0 nicht. | Fall `e-einrichtung`; Vertrag `start` |
| T2 | `start` | Projekt und Kunde der Sitzung (Vertrag 1) liegen für den Hook lesbar und für den Agenten nicht schreibbar neben der Regeldatei des Gate. Der Start entfernt `GIT_CONFIG_*` aus der Umgebung des Harness. | Vertrag `start`; Abschnitt 13.3 (Projekt ohne Sitzung) |
| T3 | `start` | Die Identität, unter der eine Sitzung committet, stammt aus der Anmeldung des Menschen und nicht aus einer Datei, die der Agent schreibt. Ohne das prüfte Stufe 18 eine Angabe, die der Agent selbst gesetzt hat (OPEN 20). | Vertrag `start`; OPEN 20 |
| T4 | `start` | Aus einem Projektschlüssel folgt der Kunde nach Vertrag 1. Gemessen: `rust/spec/start/README.md` (Zeile 68) kennt `kunde` nur je Sitzung als Pflichtfeld der Startdatei, keine Zuordnung Projekt zu Kunde; der Hook ohne Sitzung braucht sie (Abschnitt 13.3, OPEN 22). | Vertrag `start` |
| T5 | `paket` | Das Paket legt `pre-push`, `pre-commit` und `hook.json` in den Hookordner der Installation, für das Konto des Agenten nicht schreibbar (Abschnitte 13.3, 13.4). Ohne `pre-commit` lehnen Startprüfung und beide Hooks mit `et.hook_fehlt` ab. Gemessen im Stand dieses Zweigs: Der Vertrag `paket` nennt den Hookordner noch nicht; die Änderung liegt bei dessen Inhaber. | Vertrag `paket`; Fall `e-einrichtung` |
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
Commit; `pre-commit` des Hookordners ruft `wb-export-tor hook pre-commit`. Dann schreibt er die Dateien von `gestagt`, fügt sie mit
`git add` hinzu, schreibt die Dateien von `im_baum` ohne `add` in den Arbeitsbaum und ruft `befehl` (Wörter ohne Anführungszeichen)
mit dem echten git. Er prüft rc, stdout und stderr des Hooks wie im Schritt über `pre-push` und dass `HEAD` nur nach rc 0 weiterrückt.
Den Befehl prüft zusätzlich `gate` (`tests/push.rs`): Er muss durchgehen.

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
| Z6 | Der Hookordner ist nicht schreibbar, `core.hooksPath` zeigt dorthin; sonst startet die Sitzung nicht. | `e-einrichtung` |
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
| Z24 | Die Formen der neuen Schlüssel: Untergrenze der Sperrliste, Doppel ohne Groß- und Kleinschreibung, Zuordnung, Identitäten, Trailer-Namen. | `v-sperrliste-kurz`, `v-sperrliste-drei-zeichen`, `v-zielrepo-doppelt-gross-klein`, `v-repo-projekte-gueltig`, `v-repo-projekte-schema`, `v-identitaeten-gueltig`, `v-identitaet-ohne-mail`, `v-identitaet-doppelt`, `v-trailer-gueltig`, `v-trailer-form`, `v-trailer-doppelt-gross-klein` |

## 17. Gegenproben für den Bau (Mutanten)

Jeder Mutant muss mindestens einen genannten Fall rot machen. Der Katalog nach Vertrag `mutationskatalog` bekommt die Einträge mit dem
Code (A152 verlangt den Eintrag ausdrücklich). Das Crate `exporttor` steht in `MUTANTS_PFLICHT` (E6; `rust/gates.sh`); für jeden Mutanten
aus M1 bis M73 gilt 0 MISSED. alt: M1 bis M69; davor M1 bis M66, M1 bis M59, M1 bis M56 und M1 bis M46. alt: Die Aufnahme in `MUTANTS_PFLICHT` war ein Vorschlag (OPEN 1).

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
| M57 | ein Wert der festen Umgebung fehlt (eine Variable oder ein `-c`), oder ein git-Aufruf geht an der Funktion vorbei | `h-git-haertung`; Unit-Test `jeder_aufruf_fest` |
| M58 | `ls-remote` im Repo des Agenten statt außerhalb, über ssh mit Argumenten des Agenten, über ssh mit dem einen vertrauten Programm nicht gefragt, oder eine URL außer https und ssh gefragt | `h-git-haertung` (Schritt `insteadof-hauptzweig`); Unit-Test `abfrage_nur_https_und_ssh_mit_einem_programm` |
| M59 | gescheiterte Abfrage als Hauptzweig `main` statt als gepushter Zweig gelesen | `h-hauptzweig-unbekannt` |
| M60 | `push` ohne Nachweis des Menschen, mit dem Konto als uid, oder `SUDO_UID` nicht beachtet | `m-mensch-fehlt`; Unit-Test des Nachweises |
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

## 18. Gemessen und hergeleitet

**Gemessen:** Der Prüfer endet am Stand des Commits mit Exit 0; der Erzeuger schreibt die Fälle ohne Unterschied neu (Ergebnis des
Laufs im Bericht zum Zweig). Die Gate-Codes, Stufen und Grenzen des Vertrags `gate` stammen aus dessen README.

**Hergeleitet** (nicht gemessen): dass git den Hook `pre-push` aus `core.hooksPath` der Datei `config.worktree` nimmt und `.git/hooks`
dann nicht liest; dass git eindeutige Abkürzungen von `--no-verify` annimmt; dass `GIT_CONFIG_COUNT` und `GIT_CONFIG_PARAMETERS`
`core.hooksPath` setzen können; dass git für Windows den Hook über seine eigene Shell startet (OPEN 14); dass `git log` mit den Formen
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
14. **Hook unter Windows.** Ob git für Windows `pre-push` aus dem Hookordner mit seiner Shell startet und den rc weitergibt, ist nicht
    gemessen. Empfehlung: Messung in der Windows-VM vor dem Bau des Hooks.
15. **Ablage der Freigabe für den Hook.** Form und Ort der Freigabe und der Liste `verbraucht` im Hook legt der Vertrag `stelle` fest
    (Annahme S1). Empfehlung: eine Datei je Sitzung, nur von der Stelle schreibbar.
16. **Server im Endprodukt (A160).** `pre-receive` mit `exporttor::entscheide` und Zähler am Server. Empfehlung: eigener Schritt nach dem
    Hook, mit den Fällen dieses Vertrags als Abnahme.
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
18. **Entschieden (E8, Entscheid des Orchestrators, 04.12.2026): Identität und Trailer (Team-Issue 7, Wunsch 3).** Aufgenommen als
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
24. **Startprüfung und Hook unter Windows.** Gebaut ist nur die Rechteprüfung unter POSIX. Unter Windows meldet jeder Eintrag
    `et.hookordner_schreibbar` (fail closed), denn das Produkt hat keine Funktion, die aus der DACL liest, ob eine SID und ihr
    AppContainer schreiben dürfen. Empfehlung: eine solche Lesefunktion im Windows-Teil des Produkts bauen und dann die Zeile der
    Tabelle in Abschnitt 13.4 für Windows mit eigenen Fällen nachziehen; zusammen mit der Messung aus OPEN 14.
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
    Empfehlung: mit OPEN 11 als eigener Schritt, Entscheidung beim Vertragsinhaber.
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
36. **Restwege vor dem Commit (14.12.2026, hergeleitet).** (a) Ein `$` im Commit-Befehl bleibt erlaubt: `x=-n; git commit $x`
    umgeht Rang 5. Ein Alias ist ein unbekannter Unterbefehl und bleibt `gate.push_unklar`. (b) git ruft
    `pre-commit` nicht bei einem Merge ohne Konflikt, bei `cherry-pick`, `revert`, `rebase` und `commit-tree`. Für beide Wege prüft A77
    erst der Hook `pre-push`, für den Server im Endprodukt `pre-receive` (A160). Empfehlung: (a) einen Commit mit `$` in einer Option
    wie bei `push` als unklar abweisen, mit eigenem Code; (b) so lassen, weil der Push jeden neuen Commit prüft (Abschnitt 13.3, „Jeder
    Commit einzeln“). Entscheidung beim Vertragsinhaber.

<!-- vom Bauvorgang angefuegt -->
> Hinweis: Dieser Text nennt Werkzeuge, die in diesem Klon nicht liegen: `SKILL.md` `pi` `work`.
> Sie gehoeren zum Setup der Maschine, aus der dieser Baum stammt; hier fehlen
> sie mit Absicht. Wer sie braucht, schreibt sich seine eigenen.
> *Named here, not shipped here.*
