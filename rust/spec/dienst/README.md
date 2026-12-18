# Vertrag `dienst`

Der Vertrag `dienst` legt das Verhalten des Kern-Dienstes `wb-dienst` fest (Regeln DI1 bis DI12): Startdatei, Rechte, Sitzungen mit Kind im Pseudo-Terminal, Zustandskern und Rasterauszug je Betrachter, ein Unix-Socket, mehrere Sitzungen (DI12). Der Dienst übersetzt nur; jede Regel des Kerns, des Auszugs und des Trägers bleibt in deren Verträgen.

Der Vertrag steht in `rust/spec/VERTRAEGE.md` neben dieser Datei. Er ist ausführbar gemeint: Ein Bau gilt als vertragstreu, wenn er die Fälle besteht.

## Anforderungen

Die Anforderungsnummern stammen aus der Anforderungsliste des Neubaus (außerhalb des Repos). `rust/spec/VERTRAEGE.md` nennt sie nur zum Teil. Die Zuordnung folgt der Spalte „Baustein“ der Liste und ist hergeleitet, nicht aus dem Vertrag gemessen.

- A64: Agentensitzungen und Terminal laufen unter Windows nativ, ohne tmux. Der eigene Terminalträger ist dort der einzige Weg.
- A118: Beide Ansichten kommen mit Schritt II in der Gestalt nach A157, jede mit derselben Liste der Bedienwege.
- A120: Das Produkt bietet selbst keinen ungeschützten TCP-Dienst auf 127.0.0.1 an, auf allen Systemen.
- A43: Die Route der Sitzung ist Pflichtangabe; eine Anfrage ohne Route wird abgelehnt. Der Dienst prüft dafür die Stufen von Vertrag `start`, darunter 6 `schluessel_fehlt` (`rust/spec/VERTRAEGE.md`, DI12, Absatz „Stufen, die der Dienst prüft“).
- A147, Nachtrag 16.12.2026: Der Merkmal-Ordner des Wächters unter macOS ist festgeschrieben (`macos/README.md`, Abschnitt „Ordner“,
  D6): `/private/var/db/werkbank/dienst/<uid>/merkmal/<sitzung>/` mit `kennung` und `gegen` (0400), angelegt von `wb-dienst`.
- A147: Unter macOS starten Halter und Dienst als launchd-Daemons in `/Library/LaunchDaemons` (`root:wheel` 0644, `KeepAlive`), ohne Anmeldung der Person. Den Teil macOS führt `macos/README.md` (Entwurf vom 04.12.2026) mit eigenen Fällen `macos-*`; `wb-dienst` läuft dort weiter als die Person, aber vom System-launchd gestartet statt als Benutzerdienst.
- A149: Der Pfad jedes Unix-Sockets ist unter macOS höchstens 103 Zeichen lang. Der Dienst nimmt für seinen Socket höchstens 100 Byte an (`rust/spec/VERTRAEGE.md`, Abschnitt 3 Startdatei, DI1: Grenze von `sun_path` am Mac).

Abgleich mit der Anforderungsliste: 22.11.2026; die Zuordnung von A43 und A149 ist aus dem Vertragstext belegt.

## Sichtbare Fälle im Repo

`rust/crates/dienst/tests/faelle/` (280 Fälle, Namen `di1_*` bis `di12_*` und `l9_*`) mit den Erwartungen in `rust/crates/dienst/tests/erwartet/`; der Läufer ist `rust/crates/dienst/tests/faelle.rs`. Prüfclient, Läufer und Python-Referenz des Betrachters liegen unter `rust/crates/dienst/tests/werkzeug/`. Weitere Prüfungen des Crates: `abschirmung.rs`, `beobachtung.rs`, `dienst.rs`, `groessenwechsel.rs`, `kinder.rs`, `mehrere.rs`.

Nachtrag 26.11.2026 (Oberfläche L1 bis L11, `rust/spec/VERTRAEGE.md` am Ende): `faelle/` hat 278 Fälle; dazu kamen `dil2_zwei_panes_groesse`,
`dil2_zwei_betrachter_zwei_panes` und `dil6_heute`, die der heutige Code besteht (`dil6_heute` misst den Weg der Freigabe vor dem Nachtrag).
`rust/crates/dienst/tests/faelle-ausstehend/` mit `erwartet-ausstehend/` hält 84 Fälle, die erst der Bau des Nachtrags besteht: 25 neue
(`dil*`) und 59 bestehende Fälle mit neuer Erwartung unter demselben Namen (58 mit den neuen Feldern der `Sitzungsliste`, dazu
`di12_lauf_ereignisse` mit `ereignis_ungueltig` für eine `Freigabe` mit fremdem Schlüssel). Der Läufer liest den Ordner nicht. Der Prüfclient
kennt die Angaben des Nachtrags (`bestand`, `weg: "lokal"`, `wer` im Zustand; `rust/spec/VERTRAEGE.md`, Abschnitt „Prüfmittel des Nachtrags“).

Umstellung auf Stufe 16a von Vertrag 1 (Entscheid des Orchestrators, 04.12.2026; Vorschlag A, angenommen vom Inhaber von Vertrag
`dienst`, 04.12.2026): Der Dienst prüft jeden Start, auch den eines Workers und jede Fortsetzung, mit Stufe 16a. Ohne Eintrag in
`modellklassen` ist damit jeder Cloud-Start mit Kunde gesperrt. 138 Fälle mit einem solchen Start bekommen `kunde: null` statt ihres
Kunden, im Start und in den Feldern `kunde`, `kunde_alt` und `kunde_neu` der Erwartung; ihre Erwartung bleibt sonst gleich. Nachtrag
05.12.2026 (Befund des Merge-Tors): Ein Eintrag der `Sitzungsliste` (DI12 Punkt 5) und jedes Bestands (DI-L5, im Fall wie in der
Erwartung) führt den Kunden als Text und bekommt darum `""` statt `null`; der Start im Eintrag behält `null`. Der Dienst schickt in der
Liste nie `null` und liest einen Bestand mit `null` als ungültig. Eine Zeile des Abbilds, in der das Kind die Startdatei zeigt
(`START=…`), zeigt den Start ohne Kunden; der Umsteller bricht den Block mit der Breite des Abbilds neu um, und wird er in einem
gescrollten Abbild kürzer, nimmt er die ganze Zeile aus dem Start des Falls. `dil1_worker_pruefung` prüft
`orchestrator_fremder_kunde` und ist von Hand umgestellt: Der Orchestrator startet ohne Kunden, der Worker nennt `k-beispiel` (die
Prüfung des Orchestrators geht Stufe 16a vor); der Umsteller lässt den Fall nach Name aus. alt: „bekommen `kunde: null` … in den
Feldern `kunde`, `kunde_alt` und `kunde_neu` der Erwartung“, auch in Liste, Bestand und Worker-Fall, und die Zeilen des Abbilds
behielten den alten Kunden (92 Erwartungen und 5 Fälle wichen ab; der Abbruch beim ersten roten Fall je Läufer verdeckte die meisten). Grund: Die
Fälle prüfen Aufsicht, Fristen, Panes und Meldungen, nicht den Kunden. Die Regel steht an einer Stelle,
`rust/crates/dienst/tests/werkzeug/kunde_16a.py`, aufgerufen als `python3 -I kunde_16a.py <ordner> [--ziel <zielordner>] [--pruefen]`
(`<ordner>` mit `faelle/` und `erwartet/`; stdout genau `umgestellt: <n>`). Er läuft ohne Repo, und der Fallbau außerhalb des Repos
wendet ihn an; ein zweiter Lauf ändert nichts (Test `tests/kunde_16a.rs` in einem temporären Ordner außerhalb des Repos). Die
Ablehnung, die Grenze des Kunden mit 64 Zeichen und den Worker, der den Kunden erbt, prüfen Tests in `src/starten.rs` und
`src/anfordern.rs`, die Fortsetzung `tests/verwaltung.rs`.

Der Dienst gibt Stufe 16a die Einträge in `modellklassen` seiner geladenen Ebenen (Vertrag `regelebenen`, Abschnitt 15.20): für die
Person der Ansicht, die startet (ihr Pseudonym), mit ihren Gruppen und ihrer Ebene. Ohne Pseudonym (Lauf eines Orchestrators, Ansicht
ohne Person) muss der Start mit der Liste der Firma und mit der Liste jeder Person bestehen, die die Ebenen nennen (fail closed). Die Positivkontrolle „Cloud mit Kunde, Freigabe und Eintrag der Firma → angenommen“ und ihre
Gegenproben (ohne Eintrag, Eintrag ohne höchste Klasse, Gruppe und Person engen ein, ohne Pseudonym die engste Liste, Eintrag nur in
einer Gruppe, Wert `null`, ohne Kunde) prüft der Test
`stage_16a_lets_a_cloud_start_pass_with_an_entry_of_the_company` in `src/starten.rs`. Eine Freigabe allein reicht nach Nachtrag A194
nicht. Der Rückfall auf ein anderes Modell (`rueckfall.rs`, `werkbank_wahl`) prüft jeden Ersatz ohne Einträge, also mit der sicheren Vorgabe:
Für einen Cloud-Start mit Kunde gibt es darum keinen Ersatz (fail closed), auch wenn ein Ersatzmodell einen Eintrag hätte.

alt: Die Fälle trugen in jedem Start `kunde: "k-beispiel"` auf `cloud-beispiel`; der Dienst nahm diese Starts an.

## Gegen den Bau fahren

Aus dem Ordner `rust/`: `cargo test -p dienst --test faelle`. Der Lauf braucht `python3` und `lsof`; fehlt eines, ist er rot, nicht übersprungen. Die Fälle laufen in mehreren Läufern gleichzeitig, jeder in einem eigenen Grundordner.

## Nicht im Repo

Der verdeckte Satz, die Referenz der Gegenprobe und der Fallbau liegen außerhalb des Repos.
