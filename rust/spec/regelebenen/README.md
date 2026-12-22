# Vertrag `regelebenen`: Firma, Gruppe, Nutzer (Fassung 1, Fassung 2 als Nachtrag 26.11.2026)

Stand 20.11.2026, Meilenstein M3 (Meilensteinplanung, Abschnitt 5.7).
Nachtrag 22.11.2026 (geschrieben, abgestimmt am 21.11.2026): Befunde B08, B09 und B13. Rollen mit Pseudonym statt `admins`, Personen nur als Pseudonym, `protokoll` ohne `einsicht`, die Zeile in der Form von Vertrag 5.
Nachtrag 26.11.2026 (Fassung 2): Einstellungen im Lauf mit `setzen` und `sicht`, ein Katalog des Pilots und die Admins aus der
Kontenliste der Firmenvorgabe (Abschnitt 15, Abschnitt 5.2). Grundlage sind die Entscheide des Betreibers vom 26.11.2026 (E1, E2, E3,
A26, A27, A30, A31; `rust/spec/seite/OBERFLAECHE.md` OF9 und Abschnitt 4, L4 und L10). Fassung 1 bleibt unverändert gültig.
Nachtrag 27.11.2026 (Fassung 2, Entscheid des Orchestrators, 27.11.2026): sechs Optionen nach A30 im Katalog (Abschnitt 15.1 und
15.1.1), die Feldart `fest` und der Grund `fest` (Abschnitte 5.2 und 15.5), eine Quelle der Admins (Abschnitt 15.2), „Stufe“ ist die
Datenklasse (OPEN 15). OPEN 10, 14 und 15 sind geschlossen.
Nachtrag 27.11.2026 (Fassung 2, Projektentscheid, 27.11.2026): das Admin-Feld `leseklassen` für die Leseklasse je Person oder
Gruppe (Abschnitte 15.1, 15.2 und 15.11). Die Wirkung legt `rust/spec/datentor/person/VERTRAG.md` fest.
Nachtrag 27.11.2026 (Fassung 2, Entscheid des Orchestrators, 27.11.2026): der Schreibweg der Firmenvorgabe nur über den Dienst
(Abschnitt 15.12) und das Konto in der Ansicht der Admins (Abschnitt 15.13). OPEN 22 und 23 sind geschlossen.
Nachtrag 27.11.2026 (Fassung 2, Entscheid des Orchestrators, 27.11.2026): der Schreibhelfer mit eigenem Systemnutzer schreibt die
Firmenvorgabe, der Dienst reicht nur weiter (Abschnitt 15.12, S13). OPEN 25 ist geschlossen; neu sind OPEN 26 bis 29.
Nachtrag 27.11.2026 (Fassung 2, Entscheid des Orchestrators, 27.11.2026): der Ordner des Helfers gehört dem Helfernutzer, und `postinst`
trägt das installierende Konto als ersten Admin ein, nur wenn noch keine Firmenvorgabe da ist (Abschnitt 15.12.4). OPEN 28 ist
geschlossen; neu ist OPEN 30.
Nachtrag 27.11.2026 (Fassung 2, Entscheid des Orchestrators, 27.11.2026): ohne Firmenvorgabe lädt der Lader keine Admins, und `setzen`
lehnt jede Änderung eines Admins ab; die Regeln der Firma gelten weiter (Abschnitt 15.12.4). OPEN 30 ist geschlossen.
Nachtrag 04.12.2026 (Fassung 2, Entscheid des Orchestrators, 04.12.2026): ein Konto mit `_` am Anfang in `admins` ist kein Admin; das
Laden meldet es mit dem festen Code `firmenvorgabe.konto_unterstrich` (Abschnitte 15.2, 15.8 und 15.12.3). OPEN 11 ist geschlossen.
Nachtrag 04.12.2026 (Fassung 2, Entscheid des Orchestrators, 04.12.2026): der Leser der Firmenvorgabe nimmt eine Datei von root oder
`werkbank-vorgabe` an, der Schreibhelfer nur eine des Helfernutzers (Abschnitt 15.12.3 und 15.12.4). OPEN 27 ist geschlossen.
Nachtrag 04.12.2026 (Fassung 2, Auftrag G7 und Entscheide des Orchestrators, 04.12.2026; Form: the maintainers zu G7, 04.12.2026): die
Regeldatei des Gate aus den Ebenen (Abschnitt 15.15), die Schlüssel `gate.sperrliste` und `gate.mcp` (Abschnitt 15.1), die Feldart
`vereinigung` (Abschnitt 5.2) und der Code `ebenen.gate_zu_gross`. Neu ist OPEN 33.
Nachtrag 04.12.2026 (Fassung 2, Auftrag des Orchestrators, 04.12.2026; abgestimmt mit dem Vertrag modellweg): der Preis je Route und Modell (A85) aus den
Schlüsseln `kosten.preise` und `kosten.mitschreiben` (Abschnitte 15.1 und 15.16), die reine Funktion `kosten::preis`. Kein neuer Code.
Nachtrag 04.12.2026 (Fassung 2, Entscheid zu A194, 04.12.2026; Vorschlag im Vertrag `datentor`, Nachtrag A194, Punkt 7): die Datenklassen je Anbieter und
Modell, Schlüssel `modellklassen` (Abschnitte 5.2, 15.1 und 15.20), und die reine Funktion `modellklassen::wirksam`. Keine neue
Feldart und kein neuer Code; neu ist OPEN 34.
Nachtrag 04.12.2026 (Fassung 2, A86): die Schlüssel `kosten.auswertung`,
`kosten.budgets` und `kosten.kunden` (Abschnitt 15.1) und die Funktion `auswertung::kosten` für den Auswertungsbefehl (Abschnitt 15.18).
Ein neuer Code entsteht nicht. Seit dem Preis aus A85 liest die Funktion `waehrung` und `einheit` aus `kosten.preise`.
Nachtrag 16.12.2026 (Fassung 2, Entscheid des Orchestrators, 16.12.2026, G1 bis G5 in OPEN 35): der Schreibweg für jeden Wert von
`werte` (Abschnitte 15.12 und 15.12.6), die Codes `firmenvorgabe.admins_geaendert` und `firmenvorgabe.wert_ungueltig` (H10), die
Lockerung mit zweitem Admin (Abschnitt 15.12.7, Stufe 2a, Codes `ebenen.lockerung_ein_admin` und `ebenen.lockerung_ohne_bestaetigung`)
und das Neuladen im Dienst (Vertrag `dienst`, DI-E2 Punkt 3). OPEN 32 c ist für Linux geschlossen; neu ist OPEN 35.
Nachtrag 16.12.2026, zweiter Teil (Entscheide des Orchestrators zu OPEN 35, 16.12.2026): Der Helfer nimmt eine Lockerung nur von root
und vom Konto des Dienstes an (Stufe H10a, Code `firmenvorgabe.lockerung_nicht_befugt`), Stufe 2a gilt auch für `leseklassen`
(`katalog::leseklassen_lockert`), und S15 ist neu.
Nachtrag 16.12.2026, dritter Teil (Entscheid des Orchestrators, 16.12.2026, zu OPEN 35 g, Weg 2): Ein zweiter Admin bestätigt eine
Lockerung über eine eigene Verbindung zum Helfer (Abschnitt 15.12.7). Der Helfer kennt dafür die Arten `Beantragen`, `Bestaetigen` und
`Offene` (Abschnitt 15.12.2), die Stufen H10b und H10c und acht neue Codes; S16 ist neu. Den Antrag über den Dienst stellt erst ein
Folgeschritt.
Nachtrag 16.12.2026 (Fassung 2, A162; Vorschlag, Entscheid offen): die Wahl der Ansicht je Person (Fenster, Browser oder beide)
als Feld `ansicht` der Firmenvorgabe, kein Schlüssel des Katalogs (Abschnitt 15.21), die reine Funktion `ansicht::wirksam` und die festen Codes
`ansicht.browser_nicht_zugelassen` und `ansicht.fenster_nicht_zugelassen`. Neu sind OPEN 36 bis 38.
Nachtrag A196 (Fassung 2, Auftrag des Orchestrators, 18.12.2026; A196 a): die Freigabe der Modelle je Anbieter und Modell, Schlüssel
`modellfreigabe` (Abschnitte 5.2, 15.1 und 15.25), und die reine Funktion `modellfreigabe::wirksam`, die der Leser der Modellwahl
liest (Vertrag `modellwahl`, Abschnitt 13). Keine neue Feldart und kein neuer Code; neu ist OPEN 39.
Nachtrag 21.12.2026 (Fassung 2, A216; Anregung T3 der Firma, Team-Anwenderwunsch W98): die Vorschau einer Kandidatenfassung gegen den aktiven
Stand, ohne sie zu aktivieren (Abschnitt 15.28), die reine Funktion `vorschau::vorschau` und die Prüfung `vorschau::anwenden_pruefen`
vor dem Anwenden, sechs feste Codes, ein Bereich je Admin als Eingabe des Aufrufers. Keine neue Feldart; neu ist OPEN 40.
Grundlage sind A26, A27, A28, A41, A45, A103 sowie A30, A35, A39, A102, A128, A134, A135 und A139 der
Anforderungsliste. „(V)“ heißt: in diesem Vertrag festgelegt. „(H)“ heißt: aus den Anforderungen hergeleitet.

Der Vertrag steht vor dem Code. Alle Fälle sind heute rot, weil es noch keine Umsetzung gibt. Verdeckte Fälle,
Bytefälle der Lader und Mutanten folgen mit dem Bau. Die Lockerungssperre ist eine Sicherheitsgrenze; der Bau
braucht darum einen vollen Mutationslauf ohne überlebende Mutanten in der Zusammenführung und in der Änderungsprüfung.

## 1. Zweck und Schnitt

Regeln stehen auf drei Ebenen: Firma, Gruppe, Nutzer, je eine Datei (A26). Die **Zusammenführung** macht aus den
Dateien eines Nutzers seine **wirksame Regel**. Ihr Kern ist eine Einstellung nach Vertrag 2 Fassung 1, dieselbe
getypte Sicht wie heute. Das Tor (Vertrag 3) bleibt darum unverändert: Der Lader ruft wie bisher `Vorgabe::neu` mit
den Feldern dieser Einstellung auf.

Vertrag 2 Fassung 1 bleibt gültig. Er ist der Fall „eine Ebene“: Eine Firmendatei ohne Gruppen, ohne Nutzerregeln
und ohne Nutzerdatei ergibt genau ihre eingebettete Einstellung (Fall `eine-ebene`).

Zwei Operationen, beide reine Funktionen ohne Uhr, Zufall, Datei oder Netz:

- `zusammenfuehren(stand, nutzer) -> Result<Wirksam, Fehler>`: liest die Firmendatei, die Datei der Gruppe des
  Nutzers und seine Nutzerdatei. Sie nimmt je Feld den strengeren Wert. Sie scheitert nie an einer Lockerung.
- `aendern(stand, wer, datei) -> Pruefung`: prüft eine neue Datei einer Ebene. Sie nimmt sie an oder lehnt sie mit
  genau einem festen Code ab. Eine abgelehnte Änderung ändert nichts. Jede Prüfung ergibt eine Protokollzeile (A27).

Schreiben, Ort der Dateien und Anmeldung gehören nicht zu diesem Vertrag. Das Pseudonym `wer` liefert der Aufrufer
(Konsole, Kern-Dienst) aus der geprüften Anmeldung (Vertrag 9), nie aus einer Datei und nie vom Agenten (V, B09).

## 2. Begriffe

- **Kennung**: Text der Form `^[a-z0-9][a-z0-9._-]{0,63}$`, wie in den Verträgen 1 bis 5.
- **Ebene**: `firma`, `gruppe` oder `nutzer`. Die Reihenfolge ist fest: Firma, Gruppe, Nutzer.
- **Pseudonym**: Text der Form `^ps_[0-9a-f]{32}$` (Vertrag 9). Jede Person steht in diesem Vertrag nur so da (A12):
  in `rollen`, in `mitglieder`, als `nutzer` und als `wer`. Eine Kontokennung steht nie in einer Datei der Ebenen.
- **Admin**: ein Pseudonym mit der Rolle `admin` in `rollen` der gespeicherten Firmendatei (A27). Es gibt mindestens
  einen; `rollen` hat höchstens 1024 Einträge (B09).
- **Nutzerregel der Firma**: ein Regelsatz der Firma für einen einzelnen Nutzer (A26). Sie bleibt eine Regel der
  Firma, auch in der Herkunft (A128).
- **Regelsatz**: die Verschärfungen einer Ebene (Abschnitt 4).
- **Strenger**: weniger Daten an weniger Routen. Abschnitt 5 legt das je Feldart fest.
- **Lockerung**: ein Wert, der nicht strenger und nicht gleich dem Wert der Ebenen darüber ist.

## 3. Dateien der Ebenen

Jede Datei ist ein JSON-Objekt, UTF-8 ohne BOM, höchstens 1 048 576 Byte. Die Form ist geschlossen, auf jeder Ebene.
Ein doppelter Schlüssel in irgendeinem Objekt macht die Datei ungültig (A139). Listen ohne Doppel.

### 3.1 Firmendatei

| Feld | Typ | Grenzen | Bedeutung |
|---|---|---|---|
| `fassung` | Ganzzahl | genau `1` | Fassung dieses Vertrags |
| `ebene` | Text | genau `firma` | |
| `einstellung` | Objekt | Vertrag 2 Fassung 1, unverändert geprüft | Grundregel für alle (Klassen, Routen, Kunden, Freigaben) |
| `rollen` | Objekt: Pseudonym → Liste aus `admin`, `einsicht` | 1 bis 1024 Einträge, je 1 bis 2 Rollen ohne Doppel, mindestens ein `admin` | `admin` ändert Firma- und Gruppenebene (A27), `einsicht` sieht das Protokoll ein (Vertrag 6 Fassung 2); die einzige Quelle der Rollen (B09) |
| `gruppen` | Liste von `{"schluessel", "mitglieder"}` | 0 bis 256; `mitglieder` 0 bis 4096 Pseudonyme | ein Nutzer steht in höchstens einer Gruppe |
| `gruppennamen` | Objekt, optional: Kennung der Gruppe → Name | 0 bis 256 Einträge; ein Name hat 1 bis 64 Zeichen ohne Steuerzeichen (U+0000 bis U+001F, U+007F) | Anzeigename einer Gruppe für die Oberfläche, siehe unten |
| `nutzerregeln` | Liste von `{"nutzer", "regeln"}` | 0 bis 4096, `nutzer` (Pseudonym) ohne Doppel | Regelsatz der Firma für einen Nutzer (A26) |
| `routen_status` | Liste, optional | 0 bis 64, `route` ohne Doppel | A45, siehe unten |
| `senkung` | Objekt, optional | siehe unten | Senkung durch die Automatik (A39, A41) |
| `protokoll` | Objekt, optional | siehe unten | Aufbewahrung (A103) |

- **`gruppennamen`** (Entscheid des Orchestrators, 27.11.2026): Die Oberfläche zeigt „Gruppe Entwicklung“ statt `g-entwicklung`. Der Schlüssel ist die Kennung einer
  Gruppe aus `gruppen`; die Form von `gruppen` ändert sich nicht. Jeder Schlüssel muss in `gruppen` stehen (Stufe 14a, `ebenen.gruppe_unbekannt`), und kein
  Name darf zweimal vorkommen (Stufe 14b, `ebenen.name_doppelt`; verglichen wird die Zeichenfolge, Groß- und Kleinschreibung zählt). Beides ist ein
  Ladefehler der Firmendatei, auch bei einer Änderung. Die Form prüfen die Stufen 3, 5, 8, 9 und 11: Der Schlüssel muss die Kennungsform haben (9),
  ein Name ist ein Text (5) von 1 bis 64 Zeichen ohne Steuerzeichen (11), mehr als 256 Einträge sind zu viel (8). Fehlt der Name einer Gruppe oder
  das ganze Feld, zeigt die Oberfläche den Schlüssel. Der Name ändert keine Regel, keine Herkunft und keine Befugnis; er steht in keiner Zeile des
  Protokolls außer in der Prüfsumme der ganzen Datei. Fälle: `laden-gruppennamen`, `laden-gruppenname-ohne-gruppe`, `laden-gruppenname-doppelt` und
  `gruppennamen-form` in `faelle/`, `sicht-gruppenname` in `faelle-setzen/`.
- **`routen_status`**: je Eintrag `route` (Route aus `einstellung`), `status` (`frei`, `gesperrt` oder `evaluierung`),
  `grund` (Text, 1 bis 200 Zeichen, ohne Steuerzeichen), `seit` (Datum `JJJJ-MM-TT`), `freigabe_durch` (Kennung einer
  Rolle der Firma nach A45, etwa der freigebenden Stelle; sie nennt nie eine Person, auch nicht als Pseudonym, A12) und optional `zone` (Kennung). Alle außer `zone` sind Pflicht. `gesperrt` und `evaluierung` sperren die Route
  für alle; eine Ausnahme zur Evaluierung (A128) steht im Teilvertrag Zonen (`rust/spec/datentor/zonen/VERTRAG.md`).
  Eine Route ohne Eintrag gilt als `frei`.
- **`senkung`**: `aus` (Wahrheitswert), `bestaetigung` (Wahrheitswert) und `arten` (Liste von Kennungen, 0 bis 64), alle
  Pflicht. Fehlt das Objekt, gilt `{"aus": true, "bestaetigung": false, "arten": []}`: Herabstufen ist in der Vorgabe
  aus (Plan 5.7, M3). Die Arten aus A39 bringt die Vorlage als Daten mit, nicht das Programm (A29).
- **`protokoll`**: `aufbewahrung_tage` (Ganzzahl 0 bis 36500; `0` heißt: nichts löschen), Pflicht. Fehlt das Objekt,
  gilt `{"aufbewahrung_tage": 365}` (A103; Projektentscheid, 20.11.2026, Vertrag 9: Speicherbegrenzung als sichere Vorgabe; der
  Erststart fragt nicht, er nennt diesen Wert). Nur die Firma setzt ihn. Wer das Protokoll einsehen darf, steht nicht
  hier, sondern in `einsicht.regel` im Block `stelle` (Vertrag 6 Fassung 2, Vorgabe `rolle`; Befund B08). Ein Feld
  `einsicht` in `protokoll` ist ein unbekannter Schlüssel.

### 3.2 Gruppendatei

`{"fassung": 1, "ebene": "gruppe", "gruppe": <Kennung>, "regeln": <Regelsatz der Gruppe>}`. Die Gruppe muss in
`gruppen` der Firmendatei stehen. Fehlt die Datei einer Gruppe, hat die Gruppe keine eigenen Regeln.

### 3.3 Nutzerdatei

`{"fassung": 1, "ebene": "nutzer", "nutzer": <Pseudonym>, "regeln": <Regelsatz des Nutzers>}`.

## 4. Regelsatz

| Feld | Typ | Firma je Nutzer | Gruppe | Nutzer |
|---|---|---|---|---|
| `routen` | Liste von `{"route", "klasse"?, "gesperrt"?}`, 0 bis 64, `route` ohne Doppel | ja | ja | ja |
| `kunden` | Liste von `{"kunde", "erlaubt"?, "verboten"?}`, 0 bis 256, `kunde` ohne Doppel; Listen je 0 bis 64 Routen | ja | ja | ja |
| `freigaben_entfernt` | Liste von `{"route", "kunde"}`, 0 bis 1024, ohne Doppel | ja | ja | ja |
| `senkung` | Objekt mit `arten`?, `aus`?, `bestaetigung`? | alle drei | alle drei | nur `aus` und `bestaetigung` (A41) |

Alle Felder sind optional. Ein leerer Regelsatz `{}` ändert nichts. Einen Weg, eine Freigabe hinzuzufügen, gibt es
unterhalb der Firmengrundregel nicht: Ein Feld `freigaben` ist ein unbekannter Schlüssel. Ebenso gibt es unterhalb
der Firma kein Feld für Klassen, Vorgabestufe, Routenstatus, Rollen, Gruppen oder `protokoll`.

## 5. Verschärfen je Feldart

Diese Tabelle ist die Sicherheitsgrenze. „Oben“ heißt: der wirksame Wert aller Ebenen darüber.

| Feldart | Strenger oder gleich (zulässig) | Lockerung (nie) | Wirkung beim Laden |
|---|---|---|---|
| Klasse einer Route | Position in `klassen` kleiner oder gleich oben | Position größer | kleinere Position |
| Route `gesperrt` | `true`; `false`, wenn oben frei | `false`, wenn oben gesperrt | gesperrt, wenn eine Ebene `true` sagt |
| Kunde `erlaubt` | Teilmenge von oben | eine Route, die oben nicht erlaubt ist | genau die Liste der Ebene, geschnitten mit oben |
| Kunde `verboten` | jede Liste bekannter Routen | gibt es nicht | Vereinigung mit oben |
| Freigabe | `freigaben_entfernt` nimmt Paare weg | Hinzufügen (kein Feld) | Differenz |
| Senkung `arten` | Teilmenge von oben (Streichen) | eine Art, die oben fehlt (Hinzufügen, A41) | genau die Liste der Ebene, geschnitten mit oben |
| Senkung `aus` | `true` (Abschalten); `false`, wenn oben `false` | `false`, wenn oben `true` | aus, wenn eine Ebene `true` sagt |
| Senkung `bestaetigung` | `true` (Bestätigung verlangen); `false`, wenn oben `false` | `false`, wenn oben `true` | verlangt, wenn eine Ebene `true` sagt |

Weitere Regeln (V):

- Eine **gesperrte Route** fehlt in der wirksamen Einstellung. Sie fällt auch aus `erlaubt`, `verboten` und den
  Freigaben, damit die Einstellung nach Vertrag 2 gültig bleibt. Das Tor meldet für sie `route-ohne-klasse` (D3) und
  gibt ihr nichts, auch mit eingeschalteter Option „Modellzonen“: Zonen engen nur ein und geben nie eine Klasse dazu (Entscheid des
  Orchestrators, 01.12.2026, K1; Fund 9 der Prüfrunde vom 01.12.2026; alt: ohne den Satz zu den Zonen, der nur bei ausgeschalteter
  Option stimmte). Das Gateway sperrt dieselbe Route mit `gw.route_ohne_klasse` (`rust/spec/gateway/README.md`, Stufe 8, Fall
  `zone_gibt_keine_klasse`). Angaben unterer Ebenen zu einer oben gesperrten Route wirken nicht; sie sind weder Lockerung noch
  Hinweis. Ausnahme: `gesperrt: false` für eine oben gesperrte Route ist eine Lockerung. In `erlaubt` und `verboten` zählt eine oben gesperrte Route als nicht vorhanden.
- **Gleichstand** ist keine Lockerung und keine Änderung. Die Herkunft bleibt dann bei der höheren Ebene.
- **Firma je Nutzer** verschärft in Fassung 1 nur, wie Gruppe und Nutzer. Sie wird vor der Gruppe angewendet.
- **Prüfbezug einer Änderung**: Eine Gruppendatei wird gegen die Firmengrundregel geprüft (mit `routen_status`, ohne
  Nutzerregeln). Eine Nutzerdatei wird gegen die wirksame Regel aus Firma, Nutzerregel der Firma und Gruppe geprüft,
  nicht gegen ihren eigenen alten Stand. Der Nutzer darf eigene Verschärfungen also zurücknehmen, nie unter die
  Ebenen darüber. Eine Nutzerregel der Firma wird gegen die Firmengrundregel derselben Datei geprüft.

### 5.2 Neue Feldarten der Einstellungen im Lauf (Fassung 2, Nachtrag 26.11.2026)

Diese Feldarten gelten für die Schlüssel des Katalogs (Abschnitt 15.1). Die Tabelle oben bleibt die Sicherheitsgrenze; das
Lockerungsverbot gilt auch hier. „Oben“ heißt wieder: der wirksame Wert aller Ebenen über dem Platz der Änderung.

| Feldart (`richtung`) | Strenger oder gleich (zulässig) | Lockerung (nie) | Wirkung |
|---|---|---|---|
| Wahl `frei` (Vorlieben: Aussehen, Schrift, Vorgaben für neue Sitzungen) | jeder erlaubte Wert | gibt es nicht; eine Wahl ist keine Regel | die tiefste Ebene mit Wert gilt |
| Liste je Klasse `schnitt` (`harnesses`, `modelle`) | je Klasse eine Teilmenge von oben; eine Klasse, die oben fehlt, mit jeder Liste | ein Element, das oben in derselben Klasse fehlt | je Klasse der Schnitt aller Ebenen mit dieser Klasse; fehlt eine Klasse auf allen Ebenen, ist sie nicht eingeschränkt |
| Schalter `aus_strenger` (Optionen nach A30) | `false`; `true`, wenn oben `true` | `true`, wenn oben `false` | `true` nur, wenn keine Ebene `false` sagt; Vorgabe `false` |
| Grenzen `nur_firma` (`effort.grenzen`, `optionen.lokale_ca`, `optionen.copilot_eingeschraenktes_token`) | nur die Firma setzt sie | jeder Wert unterhalb der Firma (Code `ebenen.ebene_gesperrt`) | der Wert der Firma |
| Fest `fest` (`optionen.herstellerzugang`; Nachtrag 27.11.2026) | nichts: keine Ebene setzt den Schlüssel, auch kein Admin | jeder Wert auf jeder Ebene (Code `ebenen.ebene_gesperrt`) | immer die Vorgabe; ein Wert im Stand wirkt nicht |
| Liste je Anbieter und Modell `schnitt` (`modellklassen`; Entscheid zu A194, 04.12.2026) | je Paar aus Anbieter und Modell eine Teilmenge der Auswahl oben; für ein Modell ohne eigenen Eintrag oben zählt der Eintrag seines Anbieters oben; ein Paar ohne Eintrag oben mit jeder Auswahl | eine Klasse, die oben für das Paar fehlt | auf der Firma die Einträge, wie sie stehen; darunter der Schnitt mit oben, ein Eintrag ohne Modell schneidet jedes Modell des Anbieters (Abschnitt 15.20) |
| Liste je Anbieter und Modell `schnitt` (`modellfreigabe`; Nachtrag A196) | je Paar aus Anbieter und Modell gleich oder enger: eine Freigabe nur, wo oben frei ist; ein Rückzug immer | eine Freigabe (`freigegeben` `true`, beim Anbieter `sofort`), die oben nicht frei ist, auch ohne Eintrag oben (Vorgabe `nach_freigabe`) | auf der Firma die Einträge, wie sie stehen; darunter bleibt ein Paar frei, solange keine Ebene es zurückzieht; ein Eintrag ohne Modell zieht jedes Modell des Anbieters zurück (Abschnitt 15.25) |
| Liste `vereinigung` (`gate.sperrliste`; Nachtrag 04.12.2026) | jede gültige Liste | gibt es nicht: Eine tiefere Ebene nimmt nichts weg | die Vereinigung aller Ebenen mit Wert (Firma, Gruppe, Nutzer), byte-genau aufsteigend sortiert und ohne Doppel; Vorgabe `[]` |

- Ein Wert `null` in `setzen` nimmt den Eintrag der Ebene zurück. Das ist nie eine Lockerung: Es gilt danach der Wert von oben.
- Gleichstand ist keine Lockerung. Die Herkunft bleibt dann bei der höheren Ebene (wie Abschnitt 5).
- Eine Wahl `frei` kann trotzdem an eine Grenze der Admins gebunden sein. `sitzung.harness` und `sitzung.modell` müssen in mindestens
  einer Klasse zur Wahl stehen (Code `ebenen.ausser_grenze`). Das ist keine Lockerung, sondern ein Bezug, wie die Stufen 17 bis 19.
- **Feldart `vereinigung`** (Auftrag G7 und Entscheid des Orchestrators E2, 04.12.2026; Form: the maintainers zu G7, 04.12.2026). Ein Wert
  `null` nimmt nur den Eintrag der eigenen Ebene zurück; die Einträge der Ebenen darüber bleiben. Entdoppelt wird byte-genau, ohne
  Normalisierung: `git push` und `git  push` sind zwei Einträge. **Herkunft** in `sicht` ist die tiefste Ebene, die mindestens einen
  Eintrag ergänzt. Trägt eine tiefere Ebene nur Einträge, die oben schon stehen, bleibt die Herkunft oben (Gleichstand, wie oben).
  Grund: Das ist die Regel von Abschnitt 15.5 („die tiefste Ebene, die den Wert echt geändert hat“) und von Abschnitt 5 für den
  Gleichstand. Mit „die tiefste Ebene mit Wert“ stünde ein Nutzer als Herkunft da, der nichts geändert hat; der Bau bräuchte dafür einen
  Sonderfall (hergeleitet). `aenderbar` und `grund` folgen Abschnitt 15.5 wie bei den anderen Admin-Schlüsseln: ein Admin `true` und
  `null`, sonst `true` und `nur_strenger`. Fälle: `faelle-setzen/gate-sperrliste-ebenen-angenommen.json`; Test
  `vereinigung_der_sperrliste` in `einstellung.rs`.
- Grund der Feldart `nur_firma`: Die Grenzen des Efforts werten in Vertrag 2 jeden passenden Eintrag als Schnitt. Ein Eintrag
  einer Gruppe für einen Harness ohne Eintrag der Firma würde dort eine Wahl öffnen, die die Firma nie erlaubt hat. Grenzen je Gruppe
  kommen nach dem Pilot (OPEN 12).

### 5.1 Künftige Blöcke (Annahme, noch nicht in Vertrag 2)

Der Schreibtor entwirft einen Block `schreiben`, die Stelle einen Block `mcp`. Kommen sie in eine neue
Fassung von Vertrag 2, gilt für sie diese Verschärfung (Vorgabe, 20.11.2026). Fälle folgen mit den
Blöcken.

**Nachtrag (Entscheid des Orchestrators, 01.12.2026; Fund 8 der Prüfrunde vom 01.12.2026).** Diese Tabelle folgt E7 des Schreibtors
(`rust/spec/schreibtor/VERTRAG.md`, Abschnitt „Vorgabe“, „Keine Pflichten im Tor (E7)“): Eine Vorgabe mit `freigabe_modell` oder
`senken_zweite_person` im Block `schreiben` ist dort ungültig (Exit 2). Die Regelebenen führen beide darum als nicht setzbar, nicht
als verschärfbar; der Katalog von Abschnitt 15 kennt sie nicht. Die Pflichten heißen in der Stelle `mcp.brain.freigabe` und
`senken_zweite_person` (Vertrag 6 Fassung 2) und werden dort geändert. alt: „| `schreiben.freigabe_modell` (Vorgabe `true`) | `true` |
`false` |“

| Feld | Strenger oder gleich | Lockerung |
|---|---|---|
| `schreiben.freigabe_modell`, `schreiben.senken_zweite_person` | nicht setzbar: auf keiner Ebene, auch nicht durch einen Admin und auch nicht mit dem früheren Vorgabewert (Code `ebenen.einstellung_unbekannt`, Fall `setzen-schreiben-pflichten-nicht-setzbar`) | jeder Wert |
| `schreiben.regeln` (eine Regel hebt nur) | Regeln ergänzen | Regeln entfernen oder ändern |
| `schreiben.vorbelegung_mensch` | nur Firma | jeder Wert unterhalb der Firma (OPEN 7) |
| `mcp` je Server `lesen`, `schreiben` (Listen von Werkzeugnamen, wie `rust/spec/einstellungen`, Abschnitt `mcp`) | Werkzeuge entfernen (Teilmenge der Ebene darüber) | Werkzeuge ergänzen |
| `mcp` je Server `freigabe` (Vorgabe `true`) | `true` | `false` |
| `mcp` je Server `frist_ms`, `einloesefrist_ms` | kürzer oder gleich | länger |

## 6. Zusammenführung

Reihenfolge: Firmengrundregel, `routen_status`, Nutzerregel der Firma für diesen Nutzer, Gruppe, Nutzer. Je Ebene
gilt Abschnitt 5. Die Zusammenführung prüft die Form jeder gelesenen Datei streng (Abschnitt 8, Stufen 3 bis 14).
Ein Formfehler in einer dieser Dateien ergibt einen Fehler und keine Einstellung (fail closed). Grund: Eine still
übergangene Gruppen- oder Nutzerdatei wäre eine Lockerung.

Inhaltlich veraltete Angaben brechen das Laden nicht. Sie entstehen, wenn eine höhere Ebene sich nach der Änderung
einer tieferen geändert hat. Die Zusammenführung behält dann den strengeren Wert und meldet einen Hinweis:

| Hinweis | Wann | Wirkung |
|---|---|---|
| `ebenen.lockerung_ignoriert` | ein Wert ist lockerer als oben | der Wert von oben gilt; ein Element in `erlaubt` oder `arten` fällt weg |
| `ebenen.route_unbekannt_ignoriert` | eine Route steht nicht in der Firmengrundregel | die Angabe wirkt nicht |
| `ebenen.kunde_unbekannt_ignoriert` | ein Kunde steht nicht in der Firmengrundregel | die Angabe wirkt nicht |
| `ebenen.klasse_unbekannt_gesperrt` | die Klasse einer Route steht nicht in `klassen` | die Route ist für diesen Nutzer gesperrt (strengster Wert) |

Bleibt keine Route übrig, endet die Zusammenführung mit `ebenen.keine_route` und ohne Einstellung. Der Aufrufer
startet dann nichts; das entspricht „alles gesperrt“.

### 6.1 Ergebnis `Wirksam`

```json
{"einstellung": {"fassung": 1, "klassen": ["…"], "vorgabestufe": "…", "routen": ["…"], "kunden": ["…"],
                 "kundendaten_an_cloud": {"vorgabe": "nie", "freigaben": ["…"]}},
 "senkung": {"aus": true, "bestaetigung": false, "arten": []},
 "protokoll": {"aufbewahrung_tage": 365},
 "routen_status": [],
 "herkunft": [{"pfad": ["routen", "cloud-r", "klasse"], "wert": "intern", "ebene": "firma"}],
 "hinweise": [{"code": "ebenen.lockerung_ignoriert", "ebene": "nutzer", "pfad": ["routen", "cloud-r", "klasse"]}]}
```

- `einstellung` ist gültig nach Vertrag 2 Fassung 1. `vorgabestufe` steht immer da: der Wert der Firma, sonst die
  höchste Klasse. Routen und Kunden stehen in der Reihenfolge der Firmendatei. Jeder Kunde trägt `erlaubt` und
  `verboten`. `erlaubt`, `verboten`, `freigaben` und `senkung.arten` sind byte-weise aufsteigend sortiert.
- `routen_status` gibt die Liste der Firma unverändert wieder (Anzeige der fünf Felder, A45).
- `herkunft` (A28) hat je Feld, das eine untere Ebene ändern kann, eine Zeile: je verbliebener Route `klasse`, je
  gesperrter Route `gesperrt` mit Wert `true`, je Kunde `erlaubt` und `verboten`, dazu
  `["kundendaten_an_cloud", "freigaben"]`, `["senkung", "aus"]`, `["senkung", "bestaetigung"]` und
  `["senkung", "arten"]`. `ebene` ist die tiefste Ebene, die den Wert echt geändert hat, sonst `firma`. Eine Liste
  gilt als geändert, wenn sie nach der Ebene anders ist als davor, auch durch das Entfernen einer gesperrten Route.
  Alle übrigen Felder kommen von der Firma.
- Die Reihenfolge von `herkunft` und `hinweise` ist frei; der Läufer vergleicht sie als Mengen.

## 7. Änderung

`aendern(stand, wer, datei)` bestimmt Ebene und Ziel aus `datei` (`ebene`; `gruppe` oder `nutzer`). Befugt sind:

| Ebene | befugt |
|---|---|
| `firma` | ein Admin der **gespeicherten** Firmendatei. Eine eingereichte Datei, die `wer` als Admin nennt, macht ihn nicht befugt. |
| `gruppe` | ein Admin |
| `nutzer` | der Nutzer selbst (`wer` gleich `nutzer`) oder ein Admin; beide nur verschärfend |

Eine angenommene Datei ersetzt die gespeicherte Datei derselben Ebene und desselben Ziels. Eine abgelehnte ändert
nichts; eine folgende Zusammenführung liefert denselben Stand wie davor (A26, A27).

### 7.1 Protokollzeile

Jede Prüfung ergibt eine Zeile, angenommen wie abgelehnt (A27, A135). Ihre Form steht in Vertrag 5, Abschnitt 6.6
(`regel.geaendert` und `regel.abgelehnt`, Befund B13); Kette, `fassung`, `zeit` und `vorher` setzt die Bibliothek
aus Vertrag 5. Dieser Vertrag füllt die Felder so:

| Feld | Wert |
|---|---|
| `aktionsname`, `ergebnis` | `regel.geaendert` mit `geaendert` bei Annahme, sonst `regel.abgelehnt` mit `abgelehnt` |
| `ebene` | `firma`, `gruppe`, `nutzer`, oder `null`, wenn `datei.ebene` keiner dieser Texte ist |
| `ziel` | Schlüssel der Gruppe oder Pseudonym des Nutzers; `null` bei der Firma oder wenn das Ziel fehlt oder falsch ist |
| `handelnd` | `wer`, das Pseudonym aus der geprüften Anmeldung (früher hieß das Feld hier `wer`) |
| `alt` | sha256 hex klein über RFC 8785 der gespeicherten Datei derselben Ebene und desselben Ziels, sonst `null` |
| `neu` | sha256 hex klein über RFC 8785 der eingereichten Datei |
| `code` | `null` bei Annahme, sonst der Code aus Abschnitt 8 |
| `antrag`, `pflicht`, `zweiter` | immer `null`: Fassung 1 kennt keine zweite Person und keine einzelne Pflicht |

Alter und neuer Wert (A27) stehen damit als Prüfsumme in der Zeile. Die Werte selbst liegen als Fassungen der Datei
beim Speicher der Konsole (OPEN 4).

## 8. Fehlercodes und Prüfreihenfolge

Genau ein Code, der der ersten verletzten Stufe. Innerhalb einer Stufe ist gleich, welche Stelle verletzt ist.

| Stufe | Code | Verletzung | Laden | Änderung |
|---|---|---|---|---|
| 1 | `ebenen.zu_gross` | Datei über 1 048 576 Byte | ja | ja |
| 2 | `ebenen.json_ungueltig` | kein UTF-8, BOM, Syntaxfehler, doppelter Schlüssel, kein Objekt, Text danach | ja | ja |
| 3 | `ebenen.schluessel_unbekannt` | ein Schlüssel außerhalb der Form der Ebene (außer in `einstellung`) | ja | ja |
| 4 | `ebenen.schluessel_fehlt` | ein Pflichtfeld fehlt | ja | ja |
| 5 | `ebenen.typ_falsch` | falscher JSON-Typ | ja | ja |
| 6 | `ebenen.fassung_unbekannt` | `fassung` ist eine Ganzzahl, aber nicht `1` | ja | ja |
| 7 | `ebenen.ebene_falsch` | `ebene` passt nicht zum Platz der Datei, oder `gruppe`/`nutzer` nicht zum Ziel | ja | nein |
| 8 | `ebenen.anzahl` | eine Liste außerhalb ihrer Grenzen, etwa kein Admin, oder `gruppennamen` mit mehr als 256 Einträgen | ja | ja |
| 9 | `ebenen.kennung_form` | eine Kennung oder ein Pseudonym verletzt die Form, auch ein Schlüssel von `gruppennamen` | ja | ja |
| 10 | `ebenen.kennung_doppelt` | ein Doppel in einer Liste (auch in den Rollen eines Pseudonyms) oder ein Nutzer zweimal in `nutzerregeln` | ja | ja |
| 11 | `ebenen.wert_ungueltig` | `ebene`, `status` oder eine Rolle außerhalb ihrer Werte, `seit` kein Datum, `grund` außerhalb der Form, `aufbewahrung_tage` außerhalb der Grenzen, ein Name in `gruppennamen` außerhalb der Form | ja | ja |
| 12 | `einst.*` | `einstellung` verletzt Vertrag 2 (dessen Stufen 3 bis 17, dessen Code unverändert) | ja | ja |
| 13 | `ebenen.route_unbekannt` | `routen_status` nennt eine Route, die nicht in `einstellung` steht | ja | ja |
| 14 | `ebenen.nutzer_mehrfach` | ein Nutzer steht in zwei Gruppen | ja | ja |
| 14a | `ebenen.gruppe_unbekannt` | `gruppennamen` nennt eine Gruppe, die nicht in `gruppen` steht | ja | ja |
| 14b | `ebenen.name_doppelt` | zwei Gruppen tragen denselben Namen in `gruppennamen` | ja | ja |
| 15 | `ebenen.nicht_befugt` | Abschnitt 7 | nein | ja |
| 16 | `ebenen.gruppe_unbekannt` | die Gruppe steht nicht in `gruppen` der Firma | nein | ja |
| 17 | `ebenen.route_unbekannt` | ein Regelsatz nennt eine Route, die nicht in der Firmengrundregel steht | Hinweis | ja |
| 18 | `ebenen.kunde_unbekannt` | ein Regelsatz nennt einen Kunden, der nicht in der Firmengrundregel steht | Hinweis | ja |
| 19 | `ebenen.klasse_unbekannt` | ein Regelsatz nennt eine Klasse, die nicht in `klassen` steht | Hinweis, Route gesperrt | ja |
| 20 | `ebenen.lockerung` | ein Wert ist eine Lockerung nach Abschnitt 5 | Hinweis | ja |
| 21 | `ebenen.keine_route` | nach der Zusammenführung bleibt keine Route | ja | nein |

Beim Laden werden die Dateien in der Reihenfolge Firma, Gruppe, Nutzer geprüft; es gilt der erste Fehler. Bei einer
Änderung der Nutzerebene gilt ein Fehler der Ebenen darüber als Code der Änderung. Die Stufen 17 bis 20 prüft die
Änderung über den ganzen Regelsatz: erst alle Bezüge, dann die Lockerung.

Ein künftiges Programm `wb-regeln` (Konsole und Kommandozeile) endet bei einer Ablehnung mit Exitcode 3 und dem Code
auf stderr, bei einem Lesefehler mit 2, sonst mit 0 (V; A26: „Ablehnung mit Rückgabecode ungleich 0“).

## 9. Sicherheitszusagen als prüfbare Eigenschaften

- **S1 Keine Lockerung nach unten:** Für jeden Stand und jeden Nutzer ist jede Route der wirksamen Einstellung auch
  in der Firmengrundregel, mit gleicher oder niedrigerer Klasse; jede wirksame Freigabe und jedes erlaubte Paar steht
  auch in der Firmengrundregel; `verboten` ist eine Obermenge (ohne gesperrte Routen). Prüfbar mit erzeugten Ständen.
- **S2 Monotonie:** Eine Verschärfung in irgendeiner Datei macht die wirksame Regel jedes Nutzers nie lockerer.
- **S3 Ablehnung ändert nichts:** Nach einer abgelehnten Änderung ist der Stand Byte für Byte gleich.
- **S4 Befugnis aus dem gespeicherten Stand:** Ob `wer` Admin ist, entscheidet nur die gespeicherte Firmendatei.
- **S5 Fail closed:** Eine ungültige Datei, die der Nutzer laden müsste, ergibt keine Einstellung, nie eine
  Einstellung ohne diese Datei.
- **S6 Tor unverändert:** Jede wirksame Einstellung besteht Vertrag 2 Fassung 1; das Tor bekommt sie über
  `Vorgabe::neu` mit unveränderter Signatur.
- **S7 Rein:** Gleicher Stand und gleiche Eingabe ergeben dieselbe Antwort; keine Eingabe löst eine Panik aus.

## 10. Außentestprogramm `regelebenen`

`regelebenen < fall.json`: genau ein Fall auf stdin, höchstens 4 194 304 Byte, Verschachtelung höchstens 64 Ebenen.

```json
{"name": "…", "anforderungen": ["A26"], "beschreibung": "…",
 "stand": {"firma": {…}, "gruppen": {"g-eins": {…}}, "nutzer": {"ps_00000000000000000000000000000c01": {…}}},
 "schritte": [{"zeige": "ps_00000000000000000000000000000c01"},
              {"aendern": {"wer": "ps_00000000000000000000000000000c01", "datei": {…}}}]}
```

- `stand.gruppen` und `stand.nutzer` bilden den Platz der Datei (später der Pfad) auf ihren Inhalt ab. Die Dateien
  sind JSON-Werte; die Stufen 1 und 2 prüfen erst die Bytefälle des Laders.
- Schritte laufen nacheinander auf einem gemeinsamen Stand. Eine angenommene Änderung schreibt ihre Datei auf den
  Platz `firma`, `gruppen.<gruppe>` oder `nutzer.<nutzer>`.
- Exitcode 0: stdout ist `{"schritte": [...]}`, ein Ergebnis je Schritt:
  `{"wirksam": {…}}` oder `{"fehler": "<code>"}` für `zeige`;
  `{"angenommen": true|false, "code": null|"<code>", "zeile": {…}}` für `aendern`.
- Exitcode 2: Der Fall ist ungültig (kein JSON, doppelter Schlüssel irgendwo, unbekanntes Feld im Fall oder im
  Schritt, `wer` oder `zeige` kein Pseudonym, ein Schritt mit mehr oder weniger als einem der Felder `zeige` und
  `aendern`). stdout bleibt leer, auf stderr steht genau eine Zeile.

## 11. Dateien und Prüfung

| Pfad | Zweck |
|---|---|
| `README.md` | dieser Vertrag |
| `regelebenen.schema.json` | Form der drei Dateien (JSON Schema 2020-12); `einstellung` prüft das Schema von Vertrag 2 |
| `bau-faelle.py` | schreibt `faelle/` und `erwartet/`; rechnet jede Erwartung mit einer kleinen Referenz und prüft sie gegen die ausgeschriebenen Kernwerte der Tabelle |
| `pruefen.py` | prüft Paarung, Codes, Schema der Dateien und jede erwartete `einstellung` gegen das Schema von Vertrag 2 |
| `faelle/<name>.json`, `erwartet/<name>.json` | sichtbare Fälle |
| `faelle-setzen/<name>.json`, `erwartet-setzen/<name>.json` | Fälle zu `setzen` und `sicht` (Fassung 2, Abschnitt 15.8); die Referenz steht in `bau-faelle.py` |
| `faelle-vorgabe/<name>.json`, `erwartet-vorgabe/<name>.json` | Fälle zum Feld `werte` der Firmenvorgabe (Abschnitt 15.12.6): Form, Werte je Feldart und der Stand nach dem Laden; die Referenz steht in `bau-faelle.py` (`lader_stand`) |
| `faelle-gate/<name>.json`, `erwartet-gate/<name>.json` | Fälle zur Regeldatei des Gate (Abschnitt 15.15); die Referenz steht in `bau-faelle.py` (`regeldatei`), das Schema der Datei in `regelebenen.schema.json` (`$defs/gate_regeldatei`) |
| `faelle-kosten/<name>.json`, `erwartet-kosten/<name>.json` | Fälle zum Preis je Route und Modell (Abschnitt 15.16); die Referenz steht in `bau-faelle.py` (`preis`), das Schema des Preises in `regelebenen.schema.json` (`$defs/kosten_preis`) |
| `faelle-modellklassen/<name>.json`, `erwartet-modellklassen/<name>.json` | Fälle zur wirksamen Auswahl der Datenklassen je Anbieter und Modell (Abschnitt 15.20); die Referenz steht in `bau-faelle.py` (`mk_wirksam`), das Schema der Liste in `regelebenen.schema.json` (`$defs/modellklassen_wirksam`) |
| `faelle-modellfreigabe/<name>.json`, `erwartet-modellfreigabe/<name>.json` | Fälle zur wirksamen Freigabe der Modelle je Anbieter und Modell (Abschnitt 15.25), je Fall auch die Datenklassen desselben Stands; die Referenz steht in `bau-faelle.py` (`mf_wirksam`), das Schema der Liste in `regelebenen.schema.json` (`$defs/modellfreigabe_wirksam`) |
| `faelle-auswertung/<name>.json`, `erwartet-auswertung/<name>.json` | Fälle zur Funktion `auswertung::kosten` (Abschnitt 15.18); die Referenz steht in `bau-faelle.py` (`auswertung`), das Schema des Ergebnisses in `regelebenen.schema.json` (`$defs/kosten_auswertung`) |
| `faelle-vorschau/<name>.json`, `erwartet-vorschau/<name>.json` | Fälle zur Vorschau einer Kandidatenfassung (Abschnitt 15.28); die Referenz steht in `bau-faelle.py` (`vorschau_ref`), die Prüfung in `pruefen.py` (`pruefen_vorschau`) |
| `faelle-schreiben/<name>.json`, `erwartet-schreiben/<name>.json` | Fälle zum Schreibweg der Firmenvorgabe und zum Konto in der Ansicht der Admins (Abschnitte 15.12 und 15.13); Pflichten des Dienstes und des Schreibhelfers, die Referenz steht in `bau-faelle.py` |
| `faelle-pflichten/<name>.json`, `erwartet-pflichten/<name>.json`, `faelle-inventar/<name>.json`, `erwartet-inventar/<name>.json` | Fälle zur Pflichtendatei und zum Inventar (Abschnitt 15.19.4); die Referenz steht in `bau-faelle.py` (`pflichtendatei`, `inventar`), die Schemata in `regelebenen.schema.json` (`$defs/pflichtendatei`, `$defs/inventar`) |

```sh
python3 -I rust/spec/regelebenen/bau-faelle.py               # Fälle neu erzeugen und Erwartungen prüfen
<python mit jsonschema> -I rust/spec/regelebenen/pruefen.py   # Exit 0 bei 0 Fehlern; ohne jsonschema Exit 2 (bewusst ohne Schema: --ohne-schema)
```

Erst mit dem Bau prüfbar: die Querverweise und Lockerungen (Stufen 13 bis 21), die Reihenfolge der Stufen, `1.0`
gegen `1`, die Bytestufen 1 und 2, S1, S2 und S7 mit erzeugten Ständen. Windows-eigene Fälle hat dieser Vertrag nicht;
der Ort der Dateien je Betriebssystem (OPEN 1) wird mit seinem Lader zum Außentest für die Windows-VM.

## 12. Entschieden (mit Grund)

- **Laden nimmt den strengeren Wert, Ändern lehnt ab.** Eine höhere Ebene kann sich nach einer tieferen ändern.
  Würde das Laden dann scheitern, sperrte eine Firmenänderung Nutzer aus; würde es die tiefere Datei verwerfen,
  fiele deren Verschärfung weg. Der strengere Wert ist in beiden Fällen sicher.
- **Firma je Nutzer verschärft nur** (Fassung 1; Projektentscheid, 20.11.2026, vorher OPEN 2). So bleibt die
  Zusammenführung monoton, und ein Fehler in der Konsole öffnet einem einzelnen Nutzer keine Route unbemerkt.
  A26 ist in Fassung 1 nur zum Teil gedeckt: abweichende Regeln je Nutzer ja, aber nur strenger. Lockern je Nutzer
  kommt mit den Ausnahmen zur Evaluierung (A128), als befristete, protokollierte Ausnahme und nicht als stille Regel.
- **Der Nutzer prüft gegen die Ebenen darüber**, nicht gegen seinen alten Stand. Die Grenze der Admins bleibt fest;
  der Nutzer kann eigene Vorsicht zurücknehmen.
- **Eine gesperrte Route fällt aus der Einstellung.** Vertrag 2 hat kein Sperrfeld; das Fehlen sperrt im Tor (D3), auch mit
  eingeschalteten Modellzonen (Entscheid des Orchestrators, 01.12.2026, K1; Fund 9 der Prüfrunde vom 01.12.2026).
- **Rollen stehen nur in der Firmendatei (B09).** Sonst könnte ein Aufrufer sich mit einem Merkmal selbst zum Admin machen.
  Die Stelle liest dieselben `rollen` (Vertrag 6 Fassung 2); eine zweite Liste gibt es nicht.
- **Aufbewahrung 365 Tage, wenn `protokoll` fehlt** (Projektentscheid, 20.11.2026, Vertrag 9). Eine Speicherbegrenzung ist die
  sichere Vorgabe, und A103 verlangt eine Vorgabe ohne Frage beim Erststart. `0` bleibt erlaubt und heißt weiter:
  nichts löschen. Der Admin ändert den Wert; Gruppe und Nutzer setzen ihn nicht.

## 13. Abstimmung mit anderen Bauteilen

| Bauteil | liest oder liefert | Annahme |
|---|---|---|
| Tor, Vertrag 3 | liest `wirksam.einstellung` über den Lader und `Vorgabe::neu` | Signatur und Vertrag 2 Fassung 1 bleiben; D3 sperrt eine fehlende Route, auch mit eingeschalteten Modellzonen (Entscheid des Orchestrators, 01.12.2026, K1; Fund 9 der Prüfrunde vom 01.12.2026). Bedarf an den Teilvertrag `rust/spec/datentor/zonen/VERTRAG.md`: Er hebt D3 bei eingeschalteter Option heute noch auf; die Angleichung an K1 liegt beim Tor. |
| Vertrag 5 (Stelle) | liefert Kette und Zeilenart; liest `protokoll` und `rollen` | Form der Zeile in Vertrag 5, Abschnitt 6.6 (B13); Vorgabe `365`; `einsicht.regel` mit Vorgabe `rolle` liegt bei der Stelle (B08) |
| Konsole | liefert `wer` als Pseudonym aus der geprüften Anmeldung (Vertrag 9) und schreibt angenommene Dateien; zeigt `herkunft`, `routen_status`, `hinweise` | speichert Fassungen der Dateien für alten und neuen Wert |
| Vault (Schreibtor, Suche) | Block `schreiben` folgt; liest `senkung` beim Herabstufen | Verschärfung nach Abschnitt 5.1 |
| Vertrag 2 | Lader der Einstellung | eine neue Fassung von Vertrag 2 nimmt die Blöcke `schreiben` und `mcp` auf |

## 14. OPEN

1. **Ort der Dateien je Betriebssystem. Für die Ebene `firma` geschlossen (Entscheid des Orchestrators, 03.12.2026).** Die Werte der Ebene
   `firma` (`stand.werte.firma`, Abschnitt 15.3) liegen in der Datei der Firmenvorgabe. Unter Linux ist das
   `/etc/werkbank/vorgabe/firmenvorgabe.json` mit Eigentümer `werkbank-vorgabe` und Modus `0644` (Abschnitt 15.12.4). Schreiben dürfen
   sie nur der Schreibhelfer (Abschnitt 15.12) und die IT mit `sudo`. Unter Windows liegt die Datei in
   `%ProgramData%\agent-workbench\admin\` (Abschnitt 15.12.4), unter macOS gilt OPEN 26. Grund: Es bleibt bei zwei Dateien mit
   Systemrechten (`vorgabe.json` und die Firmenvorgabe), und der Schreibweg aus der Ansicht ist schon gebaut. So hat jeder Wert der
   Ebene `firma` einen Ort, den kein Nutzerkonto schreibt. Ein Vergleich vor dem Anwenden hat damit einen Bezug (OPEN 29). Offen bleiben
   die Punkte in OPEN 32. alt: „Firma und Gruppen im Admin-Pfad, Nutzer im Profil (A73). Pfade unter Windows, macOS und Linux
   stehen noch nicht fest; ebenso, wer den Pfad bestimmt (eigene Konfiguration des Laders).“
2. **Entschieden (Projektentscheid, 20.11.2026):** Die Firma lockert für einen Nutzer in Fassung 1 nicht; siehe Abschnitt 12.
3. **Mehrere Gruppen je Nutzer.** Fassung 1 erlaubt eine. Die Zusammenführung könnte mehrere streng schneiden; dann ist
   die Herkunft mehrdeutig.
4. **Speicher der Fassungen** für alten und neuen Wert (A27): Konsole oder Stelle.
5. **Gruppenadmins** gibt es in Fassung 1 nicht.
6. **Optionen der Admins (A30)** als allgemeiner Block mit Vorgabewert und aktuellem Wert folgen mit der Konsole.
7. **`schreiben.vorbelegung_mensch`**: Welcher der Werte `auto` und `keine` strenger ist, ist offen; bis dahin nur Firma.
8. **Zonen (A127, A128)** und die Ausnahme zur Evaluierung stehen im Teilvertrag `rust/spec/datentor/zonen/VERTRAG.md`; die
   Vorgabe `vorgabestufe` steht in Vertrag 2 (`rust/spec/einstellungen/README.md`, Feldtabelle). Die Aufnahme in eine
   Fassung von Vertrag 2 folgt; `evaluierung` sperrt bis dahin.
9. **Gesperrte Zweige je Produkt** (Projektentscheid, 21.11.2026). Das Push-Tor lehnt einen Push in einen Basis-Zweig ab
   und ist Pflicht ab Schritt II (A155, A160). Die Prüfung im Produkt kommt ergänzend nach Schritt II. Ein Admin wählt
   in der Konsole je Produkt Zweige, in die nur mit der Freigabe eines Menschen geschrieben werden darf (A160). Ohne
   Eintrag ist der Hauptzweig gesperrt. Ob Muster erlaubt sind, wird beim Entwurf entschieden. Verschärfung wie in
   Abschnitt 5: Tiefere Ebenen dürfen Zweige ergänzen, nie entfernen. Die Prüfung liegt im Endprodukt auf dem Server,
   nicht allein auf dem Rechner des Nutzers. Kommt als Feld in eine neue Fassung von Vertrag 2, mit Fällen.
10. **Geschlossen (Entscheid des Orchestrators, 27.11.2026): eine Quelle der Admins.** Der Dienst leitet `rollen` aus der Kontenliste
    der Firmenvorgabe ab (E1). Eine zweite Quelle gibt es nicht (Abschnitt 15.2, Fall `admins-eine-quelle`).
11. **Geschlossen (Entscheid des Orchestrators, 04.12.2026): Konto ohne Kennungsform.** Ein Konto in `admins` der Firmenvorgabe,
    dessen Name mit `_` beginnt, ist kein Admin. Die Datei bleibt gültig. `vorgabe::laden` lässt das Konto aus den Admins und gibt je
    solches Konto einen Hinweis mit dem festen Code `firmenvorgabe.konto_unterstrich`; der Hinweis nennt kein Konto. Der Dienst gibt
    den Code unverändert in einer Zeile auf stderr aus; die IT benennt das Konto um. Ein Doppel und jede andere ungültige Form bleiben
    `firmenvorgabe.ladefehler`. Dasselbe Konto in `leseklassen` bleibt ein Ladefehler (OPEN 25). Grund: Die Kennung einer Person in
    Vertrag 9 Personenbezug darf nicht mit `_` beginnen (`rust/spec/personenbezug/README.md:47`), ein Kontoname schon
    (`[a-z_][a-z0-9_-]*`, `rust/spec/anmelden/README.md:44`). Fall `vorgabe-admin-unterstrich` (Abschnitt 15.12.6). alt: „**Konto
    ohne Kennungsform.** Ein Kontoname darf mit `_` beginnen (`[a-z_][a-z0-9_-]*`, `rust/spec/anmelden/README.md:44`). Die
    Kennung einer Person in Vertrag 9 Personenbezug darf das nicht (`rust/spec/personenbezug/README.md:47`). Empfehlung: Der Dienst
    nimmt ein Konto mit `_` am Anfang nicht in die Admins auf und meldet es beim Laden der Firmenvorgabe; die IT benennt es um.“
12. **Grenzen des Efforts je Gruppe** gibt es im Pilot nicht (Abschnitt 5.2, `nur_firma`). Ein Weg dafür braucht eine Form, in der
    ein Eintrag der Gruppe nur schneidet. Empfehlung: nach dem Pilot als Liste je Gruppe, die nur auf Einträge der Firma wirkt.
13. **Harnesses und Modelle je Klasse im Start.** `harnesses` und `modelle` stehen im Katalog. Dass `Startwahl` und die Prüfung des
    Starts sie anwenden, verlangt einen Block in Vertrag 2 wie `effort` (`rust/spec/einstellungen/README.md`, Abschnitt „Block
    `effort`“). Empfehlung: Block `zulassung` in Vertrag 2 mit demselben Lader; bis dahin wirken die beiden Schlüssel
    nur auf die Vorgaben für neue Sitzungen (`ebenen.ausser_grenze`).
14. **Geschlossen (Entscheid des Orchestrators, 27.11.2026): Optionen nach A30 im Pilot.** Es sind `copilot_ohne_rueckfrage`,
    `herabstufen`, `lokale_ca`, `copilot_telemetrie`, `copilot_eingeschraenktes_token` und `herstellerzugang` (Abschnitt 15.1.1).
    Weitere Optionen kommen nur auf Entscheid des Betreibers dazu. Die Abbildung von `copilot_ohne_rueckfrage` auf
    `harness.copilot.werkzeuge_ohne_rueckfrage` bleibt hergeleitet: Bei „aus“ schreibt der Lader die leere Liste.
15. **Geschlossen (Entscheid des Orchestrators, 27.11.2026): „Stufe“ ist die Datenklasse,** also die Klasse der Route (`klassen` von
    Vertrag 2). Grundlage ist der Entscheid des Betreibers vom 17.11.2026: Modelle je Stufe und Zone sind eine Betreibereinstellung.
    `harnesses` und `modelle` sind darum Listen je Klasse.
16. **Werte im Speicher.** `alt` und `neu` stehen als Prüfsumme in der Zeile (Abschnitt 15.6). Wo die Werte selbst liegen, ist OPEN 4.
17. **`optionen.herabstufen` und Vertrag 2: entschieden (Entscheid des Orchestrators, 04.12.2026).** Vertrag 2 hat in Fassung 3 das
    Feld `herabstufen` mit genau dem Schlüssel `an` (`rust/spec/einstellungen/README.md`, Abschnitt „Fassung 3“, Feld `herabstufen`).
    Der Lader schreibt den wirksamen Wert der Option nach `aus_strenger` über die Ebenen des Stands (Abschnitt 5.2), nur in eine Datei
    der Fassung 3, dort immer, auch mit `an: false`. In eine Datei der Fassung 2 schreibt er nichts, und Herabstufen bleibt aus
    (Abschnitt 15.14). Die Liste der Arten und die Gruppen bleiben im Teilvertrag Klassen. Gebaut (04.12.2026): Der wirksame Wert gilt
    für die Person der Datei; ohne Person schreibt der Lader `an: false` (15.14, Punkt `optionen.herabstufen`). alt: „Der Bau folgt mit
    Fassung 3 im Crate `einstellungen`.“ Davor alt: „Vertrag 2 hat kein Feld dafür; das Gegenstück ist `herabstufen.an` im Teilvertrag Klassen. Feld folgt mit dem
    Bau. Empfehlung: Der Lader schreibt den wirksamen Wert der Firma nach `herabstufen.an`. Die Liste der Arten bleibt im Teilvertrag
    Klassen.“
18. **`optionen.lokale_ca` und `ca_zulassung`.** Vertrag 2 hat kein Feld dafür. `ca_zulassung` ändert sich nach dem Paketvertrag nur
    durch einen Schritt eines Admins mit root. Feld folgt mit dem Bau. Empfehlung: Eine Cloud-Sitzung startet nur, wenn die Option an
    ist und `ca_zulassung` `zugelassen` sagt. Die Option allein lässt die CA nie zu. `abgelehnt` bleibt eine Sache des Pakets.
19. **`optionen.copilot_telemetrie` und das Erststart-Profil.** Die Abbildung auf `routen[].netzziele` ist hergeleitet. Das
    Erststart-Profil (`rust/spec/einstellungen/erststart.json`) trägt das Telemetrie-Ziel heute ohne Schlüssel mit nur
    `POST /telemetry`. Empfehlung: Bei „aus“ lässt der Lader den Eintrag weg. Gemessen ist, dass die CLI ohne erreichbares
    Telemetrie-Ziel weiterläuft (NXDOMAIN, `rust/spec/einstellungen/README.md`, Abschnitt Vorführdatei).
20. **`optionen.copilot_eingeschraenktes_token`.** Vertrag 2 und Vertrag 9 Anmeldung haben kein Feld für ein fein begrenztes Token.
    Feld folgt mit dem Bau. Empfehlung: Vertrag 9 Anmeldung legt den Weg fest; der Lader wählt ihn nur bei „an“.
21. **`optionen.herstellerzugang` und der Block `stelle`.** Vertrag 2 hat den Block `stelle` noch nicht; er ist für Fassung 3
    vorgeschlagen. Feld folgt mit dem Bau. Empfehlung: Der Lader schreibt im Pilot immer `hersteller.fall: kein`, unabhängig vom
    Stand der Ebenen.
22. **Geschlossen (Entscheid des Orchestrators, 27.11.2026): Schreibweg der Firmenvorgabe.** Die Firmenvorgabe bleibt für Nutzer nicht
    schreibbar. Eine Änderung eines Admins aus der Ansicht reicht der Dienst an den Schreibhelfer mit eigenem Systemnutzer weiter. Der
    Helfer prüft den Partner selbst über `SO_PEERCRED` und ersetzt die Datei atomar und fail closed (Abschnitt 15.12, Fälle
    `schreiben-*` und `socket-*`; Entscheid des Orchestrators, 27.11.2026).
23. **Geschlossen (Entscheid des Orchestrators, 27.11.2026): Konto in der Ansicht.** Admins sehen das Konto, ins Protokoll kommt nur das
    Pseudonym. `sicht` bleibt bei Pseudonymen; der Dienst setzt für einen Admin das Konto ein (Abschnitt 15.13, Fälle `konto-*`).
    Der Teil zum Laden ist in OPEN 25 entschieden.
24. **`leseklassen` in Vertrag 2.** Vertrag 2 hat das Feld noch nicht; der Vorschlag steht in `rust/spec/einstellungen/README.md`,
    OPEN 13. Bis zum Bau gibt der Dienst die Liste direkt an `Personen::neu`.
25. **Geschlossen (Entscheid des Orchestrators, 27.11.2026): Konto ohne Pseudonym beim Laden.** Kann der Dienst ein Konto in
    `leseklassen` der Firmenvorgabe nicht zuordnen (etwa ein Konto mit `_` am Anfang, OPEN 11), gibt er die Liste nicht weiter. Das ist
    ein Ladefehler der Firmenvorgabe, und es entsteht kein Tor (fail closed, wie datentor Abschnitt 3). Für eine Änderung aus der
    Ansicht gilt Abschnitt 15.12, Stufe 0.
26. **Schreibhelfer unter macOS und Windows.** Teil A3 des Paketvertrags legt den Helfer nur für Linux fest. Unter macOS fehlt ein
    Systemnutzer und eine `launchd`-Einheit mit Socket, unter Windows ein Dienst mit Named Pipe und Prüfung des Tokens. Bis dahin gibt
    es dort keinen Schreibweg aus der Ansicht; der Dienst meldet `firmenvorgabe.helfer_nicht_erreichbar`. Empfehlung: dieselben Stufen
    H1 bis H12, die Kennung aus `getpeereid` und `TokenUser` wie DI-L11 Punkt 4.
27. **Geschlossen (Entscheid des Orchestrators, 04.12.2026): Eigentümer nach einer Änderung von Hand.** Ändert die IT die Datei mit
    `sudo`, gehört sie danach oft root. Der Leser (Dienst und „Lauf starten“, Crate `vorgabe-leser`) nimmt eine Datei an, deren
    Eigentümer root oder `werkbank-vorgabe` ist; jeder andere Eigentümer ergibt `firmenvorgabe.datei_unsicher`. Die Regel steht in
    `vorgabe::h3_leser`. Der Ordner bleibt beim Helfernutzer (OPEN 28), die Eltern bei root, und Art und Modus (`& 022`) der Datei gelten
    unverändert. Der Schreibhelfer lehnt eine root-eigene Datei weiter mit `firmenvorgabe.datei_unsicher` ab, bis jemand den Eigentümer
    zurücksetzt (`vorgabe::h3`, Fall `schreiben-datei-root-eigen`, unverändert). Grund: root steht ohnehin über jeder Prüfung der
    Maschine, und die IT legt die Datei oft als root an. Das Paket liefert weiter eine Zeile für die Anleitung
    (`sudo install -o werkbank-vorgabe -g werkbank-vorgabe -m 0644`), damit der Helfer wieder schreibt. alt: „Ob der Lader des
    Dienstes eine root-eigene Datei annimmt, legt dieser Vertrag nicht fest. Empfehlung: Der Lader nimmt Eigentümer root oder
    `werkbank-vorgabe` an; das Paket liefert eine Zeile für die Anleitung (`sudo install -o werkbank-vorgabe -g werkbank-vorgabe -m 0644`).“
28. **Geschlossen (Entscheid des Orchestrators, 27.11.2026): Ordner des Helfers.** `/etc/werkbank/vorgabe/` gehört `werkbank-vorgabe`
    mit Modus `0755`. Alle Eltern ab `/etc/werkbank` gehören root und haben nicht `& 022`. Der Ordner hat kein Schreibrecht für eine
    Gruppe, und der Helfer hat kein `CAP_DAC_OVERRIDE`. Grund: In einem Ordner mit Modus `0555` scheitern `open(O_CREAT|O_EXCL)` und
    `rename` mit errno 13, auch für den Eigentümer der Datei (gemessen, Abschnitt 15.12.4). Ein Helfer ohne root könnte in einem
    root-eigenen Ordner also nicht atomar ersetzen.
29. **Geschlossen (Entscheid des Orchestrators, 03.12.2026): Optionen der Firma und `/etc/werkbank/vorgabe.json`.** Die beiden Dateien sind
    getrennt (Abschnitt 15.12.4). `vorgabe.json` schreibt nur root, auf zwei Wegen: `postinst` bei jedem `configure` als Kopie des
    Erststart-Profils, und `werkbank-gateway setzen` mit `sudo` für Ziel und Modell der Route `lokal`. Der Lader dieses Vertrags und der
    Schreibhelfer schreiben `vorgabe.json` nie. Der Lader bildet die Optionen der Ebene `firma` (Abschnitt 15.1.1) auf Felder von
    Vertrag 2 ab, etwa `routen[].netzziele`, und wendet sie nur auf die Arbeitskopie an. Eine Option kann so nur verschärfen, was
    `vorgabe.json` erlaubt. Ihre Werte liest er aus der Firmenvorgabe (OPEN 1). Wer vor dem Anwenden vergleicht und mit welchem Code,
    legen Vertrag 1 und Vertrag 2 fest (Vertrag 2, OPEN 17). alt: „Die Optionen der Ebene `firma` (Abschnitt 15.1.1) bildet der Lader
    auf Felder von Vertrag 2 ab, etwa `routen[].netzziele`. `lauf` prüft aber nur gegen `vorgabe.json`, die `postinst` aus dem
    Erststart-Profil schreibt. Empfehlung: Der Lader wendet die Optionen auf die Arbeitskopie an und schreibt nie in `vorgabe.json`;
    eine Option kann so nur verschärfen, was `vorgabe.json` erlaubt.“
30. **Geschlossen (Entscheid des Orchestrators, 27.11.2026): Fehlende Firmenvorgabe beim Laden.** Ohne Datei lädt der Lader keine
    Admins und eine leere `leseklassen`. `setzen` lehnt jede Änderung eines Admins mit dem festen Code `ebenen.nicht_befugt` ab. Die
    Regeln der Firma gelten weiter. Für das Schreiben ist das fail closed. Eine vorhandene, aber ungültige Datei bleibt ein
    Ladefehler. Regel: Abschnitt 15.12.4, „Fehlende Firmenvorgabe“; Fall `faelle-setzen/ohne-firmenvorgabe-keine-admins.json`.
31. **Geschlossen (Entscheid des Orchestrators, 27.11.2026): Fristen der Freigabe im Lader.** Je MCP-Server gilt der kleinere Wert aus
    Katalog und Firmendatei; ein globaler Wert lockert eine strengere Vorgabe eines Servers nie. Regel, Herkunft und Fälle: Abschnitt
    15.1.2, „Wirksame Frist je MCP-Server“. Den Lader, der den wirksamen Wert in `mcp.<server>` schreibt, baut dieser Vertrag nicht.
    alt: „Offen ist, ob ein eigener Wert eines Servers in der Firmendatei vor dem Katalogwert gilt.“
32. **Rest von OPEN 1 (Entscheid des Orchestrators, 03.12.2026).** (a) Der Ort der Werte der Gruppen und der Nutzer. (b) Die Form
    der Werte der Ebene `firma` in der Firmenvorgabe. Vorschlag: ein Feld `werte` in der Form von `stand.werte.firma` (Abschnitt
    15.3). (c) Der Schreibweg dafür: Abschnitt 15.12 und die Stufe 2 nehmen heute nur `leseklassen` an; jeder weitere Schlüssel der
    Ebene `firma` braucht dort einen Satz und Fälle. Bis dahin hat ein Wert der Ebene `firma` außer `leseklassen` keinen Schreibweg
    aus der Ansicht, nur die IT mit `sudo`. **Entschieden (Entscheid des Orchestrators, 03.12.2026):** (b) ja, ein Feld `werte` in
    der Form von `stand.werte.firma`. (a) und (c) folgen nach dem Pilot. Im Pilot ändert die IT einen Firmenwert außer `leseklassen`
    nur mit `sudo`. (b) ist gebaut (Abschnitt 15.12.6, Crate `regelebenen`, Modul `vorgabe`; Fälle in `faelle-vorgabe/`). Offen bleibt
    der Folgebau im Dienst (unten, Abschnitt 15.12.6, „Folgen“).
    **(c) für Linux geschlossen (Entscheid des Orchestrators, 16.12.2026; G3 in OPEN 35).** Der Schreibweg nimmt jeden Schlüssel von
    `werte` an: Abschnitt 15.12 mit H10, Stufe 2a und Abschnitt 15.12.7, Fälle `schreiben-werte-*`, `socket-werte-*` und
    `schreiben-lockerung-*`. Der Dienst lädt nach dem Schreiben neu (Vertrag `dienst`, DI-E2 Punkt 3). Für macOS und Windows gilt
    weiter OPEN 26; unter Windows kommt zuerst ein erhöhter Befehl. alt: „(a) und (c) folgen nach dem Pilot. Im Pilot ändert die IT einen
    Firmenwert außer `leseklassen` nur mit `sudo`.“ (a) bleibt offen.
33. **Regeldatei des Gate im Dienst (Nachtrag 04.12.2026).** Gebaut ist die reine Funktion `gate::regeldatei` (Abschnitt 15.15). Wo
    der Dienst die Datei ablegt, wie er sie an die Sitzung bindet und mit welcher Person er die Funktion ruft, legt G4 im Vertrag `gate`
    fest (Abschnitt 5.4, „Wer die Datei schreibt“). Bis dahin ruft kein Programm die Funktion, und außerhalb der Werkbank gilt nur die
    feste Vorgabe des Gate.
34. **Datenklassen je Modell im Datentor (Nachtrag 04.12.2026).** Gebaut ist die reine Funktion `modellklassen::wirksam` (Abschnitt
    15.20). Noch ruft sie kein Programm: Das Datentor baut den Aufruf mit seinem Nachtrag A194, der Dienst gibt ihm den Stand. Bis dahin
    wirken die Werte von `modellklassen` nur in `sicht` und `setzen`.
35. **Konsole der Admins (Nachtrag 16.12.2026).**
    **Entscheid des Orchestrators, 16.12.2026:**
    - G1: Die Konsole für den Alltag ist der Bereich Verwaltung im Fenster. `wb vorgabe` ist das Werkzeug der IT. Der Browser folgt
      mit A162. E5 gilt für den Pilot; A134 und A135 erfüllt die Browser-Konsole nach dem Pilot.
    - G2: Eine Quelle für Admins, die Liste `admins` der Firmenvorgabe. Die Firmenvorgabe bleibt `0644` und enthält nichts
      Vertrauliches.
    - G3: Die Konsole schreibt über den Helfer nur `werte` und `leseklassen`, nie `admins`. Unter Windows kommt später zuerst ein
      erhöhter Befehl; der ist nicht Teil dieses Schritts.
    - G4: Lockern in der Konsole braucht einen zweiten Admin. Der Weg der IT über `wb vorgabe` mit Root- oder Admin-Recht bleibt allein
      möglich.
    - G5: Klassen und Freigaben wirken ab dem nächsten Zugriff. Das Modell einer laufenden Sitzung bleibt bis zu ihrem Ende, mit
      Hinweis. Nach einer Lockerung gilt erst die nächste Sitzung.
    Gebaut für Linux: G3 (H10, Schreibweg für `werte`), G4 mit Erkennung und Ablehnung (Abschnitt 15.12.7), das Neuladen und G5 im
    Dienst (Vertrag `dienst`, DI-E2 Punkte 3 und 7). Offen: (a) die Bestätigung durch einen zweiten Admin in der Form von Abschnitt
    15.12.7; Empfehlung: nach dem Antragsweg der Stelle bauen. (b) Geschlossen (Entscheid des Orchestrators, 16.12.2026): Stufe 2a gilt
    auch für `leseklassen`; eine höhere Klasse oder ein neuer Leser ist eine Lockerung (Abschnitt 15.12.7). alt: „Stufe 2a auch für
    `leseklassen`; Empfehlung: ja, eine Klasse einer Person oder Gruppe höher ist eine Lockerung.“ (c) Feldarten, die heute bei jeder Änderung als Lockerung gelten, genauer entscheiden;
    Empfehlung: `effort.grenzen` und `kosten.budgets` zuerst. (d) Neuladen auch nach `firmenvorgabe.veraltet`; Empfehlung: ja, im Faden.
    (e) Werte, die nur über die Arbeitskopie wirken, wirken erst beim nächsten Start des Dienstes; Empfehlung: die Arbeitskopie beim
    Neuladen neu schreiben. (f) Die Zeile nach Vertrag 5 beim Neuladen (Protokoll, K4) ist nicht gebaut.
    Entscheid des Orchestrators, 16.12.2026: (c) bleibt so, jede Änderung an diesen Schlüsseln gilt als Lockerung. (a), (d) und (e)
    folgen in einem späteren Schritt. Der Rest beim Helfer ist geschlossen: Der Helfer nimmt eine Lockerung nur vom Dienst oder von root
    an (Abschnitt 15.12.7, H10a).
    Neu offen (Nachtrag 16.12.2026): (g) Der Dienst hat kein eigenes Konto (Abschnitt 15.12.3, „Wer als Dienst gilt“). Mit der
    Bestätigung aus (a) lehnt der Helfer die Lockerung des Dienstes darum ab. Empfehlung: Vor dem Bau von (a) entscheiden, ob der Dienst
    für diesen einen Weg ein eigenes Konto bekommt (etwa ein kleiner Bote unter einem Systemnutzer, den nur der Dienst erreicht) oder
    ob die Bestätigung als zweite Verbindung des zweiten Admins zum Helfer läuft. (h) Jede andere Klasse eines Lesers gilt als höher,
    weil der Helfer die Ordnung der Klassen nicht kennt; eine niedrigere Klasse aus der Konsole lehnt darum Stufe 2a ab. Empfehlung:
    so lassen, bis der Helfer die Ordnung kennt; eine Senkung bleibt bis dahin der IT, oder der Eintrag geht ganz, solange keine
    Gruppe liest.
    (i) Root lockert über den Socket nur, wenn `root` in `admins` steht (H5). Empfehlung: so lassen; die IT ändert sonst von Hand.
    Entscheid des Orchestrators, 16.12.2026, zu (g): Weg 2. Der zweite Admin bestätigt über eine eigene Verbindung zum Helfer. Der
    Helfer misst beide Partner selbst mit `SO_PEERCRED`; die beiden uids sind verschieden, und beide stehen in `admins`. Der Antrag
    nennt die Änderung genau, mit der sha256 des neuen Stands und der Basis. Er gilt einmal und hat die Frist des Antragswegs der
    Stelle. Bestätigt derselbe Admin seinen eigenen Antrag, wird abgelehnt. (h) und (i) bleiben, wie sie sind; für den Weg der IT bleibt
    das direkte Schreiben der Datei als root.
    Gebaut (Nachtrag 16.12.2026, dritter Teil): (a) im Helfer, Abschnitt 15.12.7 („Bestätigung am Helfer“); (g) ist damit geschlossen.
    Der Weg über den Dienst folgt (Abschnitt 15.12.7, „Weg über den Dienst“). Neu offen: (j) Das Verfallen eines Antrags schreibt keine
    eigene Zeile ins Journal; Empfehlung: so lassen, die Bestätigung danach schreibt `abgelehnt: firmenvorgabe.antrag_abgelaufen`, und
    `Offene` zeigt den Antrag nicht mehr. (k) Der Helfer verwirft offene Anträge bei einem Neustart; Empfehlung: so lassen (fail closed),
    die Ansicht nennt das beim Stellen. (l) Die Höchstzahl von 8 offenen Anträgen ist eine Annahme; Empfehlung: so lassen, bis eine
    Firma mehr Admins braucht.
36. **Wer die Ansicht je Person im Betrieb auswertet (Nachtrag 16.12.2026, A162).** Gebaut sind die reine Funktion `ansicht::wirksam` und
    die Prüfung in der Brücke über den Schlüssel `ansicht_zugang` ihrer Startdatei (Abschnitt 15.21; Vertrag `bruecke`, Abschnitt 21).
    Noch ruft kein Programm `ansicht::wirksam`, und kein Programm schreibt `ansicht_zugang` aus dem Feld `ansicht`. Empfehlung: Der
    Dienst wertet aus, denn nur er kennt das Pseudonym und die Gruppe der Person (DI-L11 Punkt 4). Er ruft `ansicht::wirksam` mit dem
    eigenen Konto als Person für einen Betrachter über `dienst.sock` und mit dem Partner des lokalen Wegs für das Fenster und beendet
    die Verbindung mit `Ablehnung` (`grund` `ansicht`, `code`, `text`). Das ändert Pfade des Dienstes und gehört in den großen Zug.
    Bis dahin trägt das Paket den Wert in die Startdatei der Brücke ein.
37. **Ansicht je Person als Schlüssel des Katalogs und in der Konsole (Nachtrag 16.12.2026, A162).** Eine Katalogzeile ändert die Nachricht
    `Einstellungen` jedes Betrachters. Die Erwartungen des Dienstes nennen alle Schlüssel: 146 der 351 Dateien in
    `rust/crates/dienst/tests/erwartet/` (gemessen am 16.12.2026 mit `grep -l` auf `export_tor.entwurf_sperrt`) und der verdeckte
    Satz außerhalb des Repos. Darum steht die Wahl im Feld `ansicht` und nicht im Katalog. Ein Befehl `wb vorgabe zeigen` besteht in
    `rust/crates/werkbank-pruefen` nicht (Befehle: `--version`, `pruefen`, `lizenzen`, `stelle einrichten`, `laufordner anlegen`).
    Empfehlung: Nach dem Merge des großen Zuges die Zeile `ansicht.zugang` (Bereich `admin`, Ebenen `firma` und `gruppe`, Wahl,
    Vorgabe `fenster`, Feldart `frei`) in den Katalog nehmen und die Erwartungen des Dienstes in einem Zug neu erzeugen; die Funktion
    `ansicht::pruefen` und die Codes bleiben gleich. Bis dahin zeigt die Konsole `Wirksam::als_wert()`.
38. **Prüfung im Fenster (Nachtrag 16.12.2026, A162).** `rust/crates/fenster/src/main.rs` hat noch keinen Start gegen den Dienst („Der
    lokale Weg zum Dienst (L11) fehlt noch“), und das Fenster kennt keine Person; es bekäme sie nur als Ergebnis des Dienstes. Gebaut ist
    darum keine Prüfung im Fenster. Empfehlung: Wie in OPEN 36 der Dienst, der die Verbindung des lokalen Wegs mit
    `ansicht.fenster_nicht_zugelassen` ablehnt; das Fenster zeigt dann `text` der `Ablehnung` und endet mit einem festen Code.
39. **Freigabe der Modelle im Betrieb (Nachtrag A196).** Gebaut sind die reine Funktion `modellfreigabe::wirksam` (Abschnitt 15.25)
    und der Leser im Crate `modellwahl` (Vertrag `modellwahl`, Abschnitt 13). Noch ruft beide kein Programm; bis dahin wirken die Werte
    von `modellfreigabe` nur in `sicht` und `setzen`. Sobald Dienst und Lauf die Freigabe anwenden, ist ohne Eintrag kein Modell
    wählbar, denn die Vorgabe ist `nach_freigabe` (A196). Entschieden (Entscheid des Orchestrators, 18.12.2026): Die Vorlage der
    Firmenvorgabe im Paket gibt genau die festen Paare des Erststart-Profils frei, kein Anbieter steht auf `sofort` (Abschnitt 15.25,
    „Firmenvorgabe“). alt: „Vorher braucht die Firmenvorgabe des Pakets oder das Erststart-Profil einen Eintrag, etwa
    `{"anbieter": "copilot", "neue_modelle": "sofort"}` oder die Freigabe des festen Modells des Erststarts. Welcher Eintrag das ist,
    entscheidet der Betreiber.“ Offen bleiben die Aufrufe, die Route `copilot` ohne festes Paar (die Vorlage gibt dort nichts frei)
    und die Freigabe unter Windows, wo das Paket keine Vorlage liefert.
40. **Bereich eines Admins für die Vorschau (Nachtrag 21.12.2026, A216).** Gebaut sind die reine Funktion `vorschau::vorschau` und die
    Prüfung `vorschau::anwenden_pruefen` (Abschnitt 15.28). Der Vertrag kennt keinen Bereich je Admin (Abschnitt 15.2: jeder Admin ist
    Admin der Firma). Die Funktion nimmt den Bereich (`firma` oder eine Liste von Teams) als Eingabe des Aufrufers; kein Programm
    ruft sie bisher, und keine Quelle nennt den Bereich eines Admins. Empfehlung: Bis dahin ruft der Dienst mit `firma`; sobald die
    Firma Admins je Team will, liefert die Abbildung der Gruppen (Abschnitt 15.23.3) die Liste. Offen: Wie sich Kunde und Projekt als
    Bereich ausdrücken (heute sieht nur der Bereich `firma` einen Kontext mit nur `kunde` oder `projekt`); der Vertrag hat keine Ebene
    für beide (Abschnitt 15.28.2). Ebenso offen: Die Anzeige in der Konsole und der Aufruf der Prüfung vor dem Anwenden im Schreibweg
    (Abschnitt 15.12).

## 15. Fassung 2: Einstellungen im Lauf (Nachtrag 26.11.2026)

Grundlage: Entscheide des Betreibers vom 26.11.2026 E1, E2 und E3, dazu A26, A27, A30 und A31 (`rust/spec/seite/OBERFLAECHE.md`
OF9, Abschnitt 4, L4, L10 und L11). Fassung 1 bleibt gültig, auch `aendern` und alle Fälle in `faelle/`. Fassung 2 fügt zwei reine
Funktionen hinzu, ohne Uhr, Zufall, Datei oder Netz:

- `setzen(stand, wer, bereich, ebene, schluessel, wert) -> Pruefung`: prüft eine einzelne Einstellung und nimmt sie an oder lehnt sie
  mit genau einem festen Code ab (Abschnitt 15.4). Jede Prüfung ergibt eine Protokollzeile (Abschnitt 15.6). Eine Ablehnung ändert
  nichts (S3).
- `sicht(stand, wer) -> Einstellungen`: je Schlüssel des Katalogs der wirksame Wert, seine Herkunft, ob `wer` ihn ändern darf, und ein
  Grund für eine Sperre (Abschnitt 15.5).

Der Dienst ruft beide für das Ereignis `EinstellungSetzen` und die Nachricht `Einstellungen` (Abschnitte 15.9 und 15.10). Er reicht
Felder und Codes unverändert durch und erfindet keinen eigenen Code.

### 15.1 Katalog des Pilots

Jeder Schlüssel gehört zu genau einem Bereich: `nutzer` (Seite B72) oder `admin` (Seite B78). „Ebenen“ nennt die Plätze, auf denen
der Schlüssel stehen darf. Aussehen und Effort sind Wahlen, keine Optionen (OF9 Punkt 7). Optionen nach A31 (Warnungen und Prüfungen)
haben die Vorgabe „aus“; nennt eine Anforderung ihre Vorgabe selbst (A85, A88, A90, A94, A96), gilt diese (Abstimmung mit dem Anforderungsplan,
04.12.2026). alt: „Nur die Optionen haben die Vorgabe „aus“ (A30, A31).“ A30 verlangt keine Vorgabe „aus“, nur Vorgabewert und
aktuellen Wert in der Konsole.

| Schlüssel | Bereich | Ebenen | Typ | Vorgabe | Richtung (Abschnitt 5.2) | Entscheid |
|---|---|---|---|---|---|---|
| `aussehen.thema` | nutzer | firma, gruppe, nutzer | Wahl: `system`, `hell`, `dunkel` | `system` | frei | OF3 Punkt 2 |
| `aussehen.farbsatz` | nutzer | firma, gruppe, nutzer | Wahl: `grau`, `blauschwarz` | `grau` | frei | OF3 Punkt 2 |
| `aussehen.terminal` | nutzer | firma, gruppe, nutzer | Wahl: `dunkel`, `hell`, `thema` | `dunkel` | frei | OF3 Punkt 2 |
| `terminal.schriftgroesse` | nutzer | firma, gruppe, nutzer | Ganzzahl 9 bis 32 (Pixel) | `13` | frei | OF4 Punkt 2 |
| `sitzung.harness` | nutzer | firma, gruppe, nutzer | Wahl: `claude`, `copilot`, `pi`, `opencode` | `null` (keine Vorgabe) | frei, an `harnesses` gebunden | OF9 Punkt 3 |
| `sitzung.modell` | nutzer | firma, gruppe, nutzer | Modellname (`^[A-Za-z0-9._:/@+-]{1,128}$`, Vertrag 1) | `null` | frei, an `modelle` gebunden | OF9 Punkt 3 |
| `sitzung.effort` | nutzer | firma, gruppe, nutzer | Wahl aus allen Effort-Werten der Harnesses (Vertrag 2, Block `effort`) | `null` | frei | E2 |
| `harnesses` | admin | firma, gruppe, nutzer | Objekt: Klasse → Liste von Harnesses, je höchstens 16, ohne Doppel | `{}` (keine Einschränkung) | schnitt | OF9 Punkt 4 |
| `modelle` | admin | firma, gruppe, nutzer | Objekt: Klasse → Liste von Modellnamen, je höchstens 16, ohne Doppel | `{}` | schnitt | OF9 Punkt 4 |
| `effort.grenzen` | admin | firma | Liste der Grenzen nach Vertrag 2, Block `effort` (höchstens 64) | `[]` (kein Effort wählbar) | nur_firma | E2 |
| `optionen.copilot_ohne_rueckfrage` | admin | firma, gruppe, nutzer | Wahrheitswert | `false` („aus“) | aus_strenger | A30, A31 |
| `optionen.herabstufen` | admin | firma, gruppe, nutzer | Wahrheitswert | `false` („aus“) | aus_strenger | A30, A39 |
| `optionen.lokale_ca` | admin | firma | Wahrheitswert | `false` („aus“) | nur_firma | A30, B41 |
| `optionen.copilot_telemetrie` | admin | firma, gruppe, nutzer | Wahrheitswert | `false` („aus“) | aus_strenger | A30; Anwenderwunsch |
| `optionen.copilot_eingeschraenktes_token` | admin | firma | Wahrheitswert | `false` („aus“) | nur_firma | A30; Anwenderwunsch |
| `optionen.herstellerzugang` | admin | keine | Wahrheitswert | `false` („aus“), fest | fest | A11, A30; Anwenderwunsch |
| `leseklassen` | admin | firma | Liste von Einträgen `{"ebene", "wer", "klasse"}`, höchstens 4096 (Abschnitt 15.11) | `[]` (niemand liest) | nur_firma | A05, A34; Projektentscheid, 27.11.2026 |
| `aufsicht.freigabefrist_ms` | admin | firma | Ganzzahl 1 bis 86 400 000 (Millisekunden) | `60000` | nur_firma | Entscheid des Orchestrators, 27.11.2026 (Abschnitt 15.1.2) |
| `aufsicht.einloesefrist_ms` | admin | firma | Ganzzahl 1 bis 86 400 000 (Millisekunden) | `300000` | nur_firma | Entscheidung vom 23.11.2026; Entscheid des Orchestrators, 27.11.2026 (Abschnitt 15.1.2) |
| `gate.sperrliste` | admin | firma, gruppe, nutzer | Liste von höchstens 256 Texten ohne Doppel; jeder ASCII ohne Steuerzeichen außer Tab (`\n`, `\r` und DEL sind Steuerzeichen), höchstens 256 Byte, mit mindestens einem Wort (Vertrag `gate`, Abschnitt 5.4) | `[]` | vereinigung | Auftrag G7, Entscheid des Orchestrators E2, 04.12.2026 (Abschnitt 15.15) |
| `gate.mcp` | admin | firma | Liste von höchstens 64 Serverschlüsseln nach `^[a-z0-9][a-z0-9._-]{0,63}$`, ohne Doppel (Vertrag `gate`, Abschnitt 5.4) | `[]` | nur_firma | Auftrag G7, Entscheid des Orchestrators E2, 04.12.2026 (Abschnitt 15.15) |
| `kosten.preise` | admin | firma | `{}` oder genau `{"waehrung", "einheit", "routen"}`: `waehrung` nach `^[A-Z]{3}$`, `einheit` Ganzzahl 0 bis 9, `routen` höchstens 64 Routenschlüssel nach `^[a-z0-9][a-z0-9._-]{0,63}$`, je Route 1 bis 16 Objekte genau `{"modell", "preis_ein", "preis_aus"}` ohne doppeltes Modell; `modell` wie `modell` in Vertrag 1, Preise Ganzzahl 0 bis 1 000 000 je Token in 10^-`einheit` der Währung (Abschnitt 15.16). Ohne Preis in `kosten.preise` entstehen keine Kosten in Geld; die Tokenzahlen stehen ohnehin in der Zeile. | `{}` (kein Preis) | nur_firma | A85; Auftrag des Orchestrators, 04.12.2026; abgestimmt mit dem Vertrag modellweg (Abschnitt 15.16) |
| `kosten.mitschreiben` | admin | firma | Wahrheitswert | `true` („an“, A85) | nur_firma | A85; Auftrag des Orchestrators, 04.12.2026; abgestimmt mit dem Vertrag modellweg (Abschnitt 15.16) |
| `modellwahl.stufen` | admin | firma | Liste von höchstens 16 Stufen in Rangfolge (die erste ist die höchste), je genau `{"name", "eintraege"}`: `name` nach `^[a-z0-9][a-z0-9._-]{0,63}$`, kein Name doppelt; `eintraege` 1 bis 16 Objekte genau `{"route", "modell"}` (`route` wie die Routenschlüssel in `kosten.preise`, `modell` wie `modell` in Vertrag 1), kein Paar doppelt, kein Paar in zwei Stufen (Abschnitt 15.22) | `[]` (keine Stufe) | nur_firma | A29, A87; Entscheid des Orchestrators, 17.12.2026 |
| `modellwahl.nach_preis` | admin | firma | Wahrheitswert | `false` („aus“, A87) | nur_firma | A87; Entscheid des Orchestrators, 17.12.2026 |
| `modellklassen` | admin | firma, gruppe, nutzer | Liste von höchstens 256 Einträgen genau `{"anbieter", "klassen"}` oder `{"anbieter", "modell", "klassen"}`: `anbieter` nach `^[a-z0-9][a-z0-9._-]{0,63}$`, `modell` wie `modell` in Vertrag 1 (nie `null`), `klassen` Klassen aus `klassen` ohne Doppel, auch leer; kein Paar aus `anbieter` und `modell` doppelt (ein fehlendes `modell` ist ein eigener Wert) (Abschnitt 15.20) | `[]` (kein Eintrag; das Datentor setzt die sichere Vorgabe) | schnitt | A194, A196 b; Entscheid zu A194, 04.12.2026 (Abschnitt 15.20) |
| `modellfreigabe` | admin | firma, gruppe, nutzer | Liste von höchstens 1024 Einträgen, jeder genau `{"anbieter", "neue_modelle"}` mit `neue_modelle` `sofort` oder `nach_freigabe`, oder genau `{"anbieter", "modell", "freigegeben"}` mit `freigegeben` `true` oder `false`: `anbieter` nach `^[a-z0-9][a-z0-9._-]{0,63}$`, `modell` wie `modell` in Vertrag 1 (nie `null`); kein Paar aus `anbieter` und `modell` doppelt (ein fehlendes `modell` ist ein eigener Wert) (Abschnitt 15.25) | `[]` (kein Eintrag; jedes Modell ist erst nach Freigabe nutzbar) | schnitt | A196 a (Abschnitt 15.25) |
| `kosten.auswertung` | admin | firma | Wahrheitswert | `false` („aus“) | nur_firma | A86 (Abschnitt 15.18) |
| `kosten.budgets` | admin | firma | Liste von höchstens 256 Einträgen; je Eintrag genau einer der Schlüssel `projekt` oder `kunde` mit einer Kennung (Form von Vertrag 2) und `grenze`, eine Ganzzahl von 1 bis 10^15 in 10^-`einheit` von `kosten.preise`; kein Doppel gleicher Art und Kennung | `[]` | nur_firma | A86 (Abschnitt 15.18) |
| `kosten.kunden` | admin | firma | Objekt Projekt → Kunde mit höchstens 256 Einträgen, beide Kennungen (Form von Vertrag 2) | `{}` | nur_firma | A86 (Abschnitt 15.18) |
| `optionen.ki_kennzeichnung` | admin | firma | Objekt: Kunde → `{"an", "text", "orte"}`, höchstens 256 Kunden (Abschnitt 15.19.1) | `{}` (aus für jeden Kunden) | nur_firma | A30, A77 (Abschnitt 15.19) |
| `optionen.entwurfsmarkierung` | admin | firma | Wahrheitswert | `false` („aus“) | nur_firma | A30, A78 (Abschnitt 15.19) |
| `optionen.inventar` | admin | firma | Wahrheitswert | `true` („an“; zur Vorgabe siehe 15.19.1) | nur_firma | A94 (Abschnitt 15.19) |
| `inventar.pflege` | admin | firma | Liste der Pflegeeinträge, höchstens 512 (Abschnitt 15.19.3) | `[]` (nichts gepflegt) | nur_firma | A94 (Abschnitt 15.19) |
| `export_tor.entwurf_sperrt` | admin | firma | Wahrheitswert | `true` („an“; Ausnahme, siehe 15.19.1) | nur_firma | A78; Entscheid des Orchestrators zum Export-Tor, 04.12.2026 (Abschnitt 15.19) |
| `protokoll.aufbewahrung_tage` | admin | firma | Ganzzahl 0 bis 36 500 (Tage); `0` heißt: nichts löschen | `365` | nur_firma | A103; Entscheid des Orchestrators, 17.12.2026 (Abschnitt 15.1.3) |
| `einsicht.regel` | admin | firma | `niemand`, `rolle-vier-augen` oder `rolle` | `rolle-vier-augen` | nur_firma | A102, A103; Entscheid des Vertragsinhabers, 18.12.2026 (Abschnitt 15.1.4) |
| `einsicht.zwecke` | admin | firma | Liste von 1 bis 32 Schlüsseln nach `^[a-z0-9][a-z0-9._-]{0,63}$`, ohne Doppel; nie Freitext (A104) | `["pruefung", "vorfall", "auskunft"]` | nur_firma | A102, A104; Entscheid des Vertragsinhabers, 18.12.2026 (Abschnitt 15.1.4) |
| `einsicht.antrag_frist_ms` | admin | firma | Ganzzahl 1 bis 86 400 000 (Millisekunden) | `600000` | nur_firma | A102; Entscheid des Vertragsinhabers, 18.12.2026 (Abschnitt 15.1.4) |

- Die Klassen in `harnesses` und `modelle` sind die `klassen` der Firmengrundregel. Eine andere Klasse ist `ebenen.wert_ungueltig`.
  Dasselbe gilt für `klassen` in `modellklassen` (Abschnitt 15.20).
- Einen Schlüssel für Admins, Rollen, Gruppen oder Routen gibt es im Katalog nicht. Ein solcher Schlüssel ist
  `ebenen.einstellung_unbekannt`. So macht keine Einstellung jemanden zum Admin (Abschnitt 15.2). `kosten.preise` nennt Routen nur
  als Schlüssel eines Preises; es legt keine Route an und ändert keine (Abschnitt 15.16).
- `sitzung.effort` prüft nur die Form. Die Grenze gilt erst in `Startwahl` und beim Start (Vertrag 1, Stufe 18): Eine Vorgabe außerhalb
  der Grenze wird dort `null`. Grund: Die Grenze hängt von Harness, Klasse und Modell ab, die Vorgabe nicht.
- **Schlüssel des Gate (Auftrag G7 und Entscheide des Orchestrators, 04.12.2026).** Ein Wort heißt wie in Vertrag `gate`, Abschnitt
  5.4: Teile an Leerzeichen, Tab, `\n` und `\r`; da `\n` und `\r` als Steuerzeichen schon ausgeschlossen sind, hat ein Eintrag ein
  Wort, wenn ein Byte weder Leerzeichen noch Tab ist. Ein Doppel innerhalb einer Ebene ist `ebenen.wert_ungueltig`, damit jede Ebene
  für sich sauber ist. Es gibt keinen Schlüssel, der das Gate abschaltet oder lockert (A02). `gate.aus`, `gate.erlauben` und jeder
  andere Schlüssel `gate.*` außerhalb dieser Tabelle sind in `setzen` `ebenen.einstellung_unbekannt` (Fall `gate-kein-schalter`) und
  in `werte` der Firmenvorgabe `firmenvorgabe.ladefehler` (Fälle `vorgabe-werte-gate-aus`, `vorgabe-werte-gate-erlauben`). Ein neuer
  Code entsteht dafür nicht. Server je Gruppe kommen nach dem Pilot (E2).
- **Schlüssel der Kostenauswertung (A86).** `kosten.auswertung`, `kosten.budgets` und
  `kosten.kunden` stehen nur auf der Firma. Auf einer Gruppe oder einem Nutzer sind sie `ebenen.ebene_gesperrt`, auch für einen Admin
  (Fall `kosten-ebene-gesperrt`). Form, Grenzen und Leser stehen in Abschnitt 15.18.
- Neue Schlüssel kommen über eine neue Zeile dieser Tabelle und eine neue Fassung dieses Abschnitts. Weitere Optionen kommen nur auf
  Entscheid des Betreibers dazu.
- **Nachtrag Sicherung (Entscheid des Orchestrators, 17.12.2026).** Zwei Schlüssel kommen dazu: `sicherung.ziel` und
  `sicherung.aufbewahrung`, Bereich `admin`, Ebene `firma`, Richtung `nur_firma`, Vorgabe `null`. Typ, Grenzen und Leser stehen in
  `rust/spec/sicherung/README.md`, Abschnitt 12. Einen Schlüssel, der Verschlüsselung oder Prüfung der Sicherung abschaltet, gibt
  es nicht. Die Zeilen dieser Tabelle und die Fälle folgen mit dem Bau.

#### 15.1.1 Optionen des Pilots (Entscheid des Orchestrators, 27.11.2026)

Jede Option hat die Vorgabe „aus“. Nur Admins stellen sie um (Bereich `admin`). Auf der Nutzerebene geht nur „aus“ (`aus_strenger`)
oder nichts (`nur_firma`, `fest`). Grund für `nur_firma` bei `lokale_ca` und `copilot_eingeschraenktes_token`: Beide gelten für den
Rechner oder die Anmeldung, nicht für eine Person. Eine Gruppe oder ein Nutzer hätte dort keinen eigenen Wert (hergeleitet).

| Schlüssel | „aus“ heißt | „an“ heißt | Feld, auf das der Lader abbildet |
|---|---|---|---|
| `optionen.copilot_ohne_rueckfrage` | Die Copilot CLI fragt vor jedem Werkzeug. | Die Liste der Firmendatei gilt. | Vertrag 2 `harness.copilot.werkzeuge_ohne_rueckfrage`: bei „aus“ die leere Liste (hergeleitet) |
| `optionen.herabstufen` | Die Automatik senkt keine Klasse (A39). | Die Automatik darf senken, nur Arten der Liste. | Feld `herabstufen.an` in Fassung 3 von Vertrag 2 (`rust/spec/einstellungen/README.md`, Abschnitt „Fassung 3“, Feld `herabstufen`); der Dienst gibt es als `herabstufen.an` an den Teilvertrag Klassen weiter (`rust/spec/datentor/klassen/VERTRAG.md`, Abschnitt 2 „Optionen: Feld `tiefe`“) (OPEN 17). alt: „Kein Feld in Vertrag 2. Gegenstück ist `herabstufen.an` im Teilvertrag Klassen (`rust/spec/datentor/klassen/VERTRAG.md`, Abschnitt 2 „Optionen: Feld `tiefe`“). Feld folgt mit dem Bau (OPEN 17)“ |
| `optionen.lokale_ca` | Die lokale CA gilt als `offen`. Eine Cloud-Sitzung startet ohne Freigabe nicht (B41). | Die Firma lässt die lokale CA zu. | Kein Feld in Vertrag 2. Gegenstück ist `ca_zulassung` in `/etc/werkbank/lauf.json` (`rust/spec/paket/README.md`, Abschnitt „lauf.json“). Feld folgt mit dem Bau (OPEN 18) |
| `optionen.copilot_telemetrie` | Das Telemetrie-Ziel der Copilot CLI ist gesperrt. | Das Telemetrie-Ziel ist zugelassen; die Firma stellt es für sich an. | Vertrag 2 `routen[].netzziele`: bei „aus“ fehlt jeder Eintrag mit einem Host der geschlossenen Liste von Vertrag 2, OPEN 12 (hergeleitet, OPEN 19; alt: nur `telemetry.individual.githubcopilot.com`) |
| `optionen.copilot_eingeschraenktes_token` | Die Copilot CLI meldet sich wie heute über die Geräte-Anmeldung an. | Ein fein begrenztes Token ersetzt die Geräte-Anmeldung. | Kein Feld in Vertrag 2. Feld folgt mit dem Bau (OPEN 20) |
| `optionen.herstellerzugang` | Kein Herstellerzugang. | gibt es im Pilot nicht Kein Feld in Vertrag 2. Gegenstück ist `hersteller.fall` mit Wert `kein` im Block `stelle`, den `rust/spec/stelle/fassung2/README.md` (Abschnitt 2) für Fassung 3 von Vertrag 2 vorschlägt. Feld folgt mit dem Bau (OPEN 21) |

- **`optionen.herstellerzugang` ist im Pilot fest „aus“**. Er steht nur als Wert da. `sicht` zeigt ihn mit
  `aenderbar: false` und dem Grund `fest`, auch für Admins. `setzen` lehnt jeden Wert auf jeder Ebene mit dem vorhandenen Code
  `ebenen.ebene_gesperrt` ab (Stufe 5), auch `false` und `null`. Der Code passt, weil der Schlüssel auf keiner Ebene stehen darf. Ein
  Wert, den ein Stand trotzdem trägt, wirkt nicht (Feldart `fest`, Abschnitt 5.2).
- Die Fälle stehen in `faelle-setzen/option-<name>-nutzer-abgelehnt.json` und `option-<name>-admin-angenommen.json`, für den
  Herstellerzugang in `option-herstellerzugang-fest.json`.

#### 15.1.2 Aufsicht und Meldungen (Entscheid des Orchestrators, 27.11.2026)

Auf die Seite „Aufsicht und Meldungen“ kommt nur, was der Pilot heute auswertet (OF8). Das sind die beiden Fristen einer Freigabe, die
die Stelle aus Vertrag 2 liest (`rust/crates/stelle/src/einstellungen.rs:21` und `:23`, Prüfung in `rust/crates/stelle/src/kern.rs:303`).
Einen Schalter, der eine Prüfung vor der Ausführung abschaltet, gibt es im Katalog nicht. Darum fehlen ein Schlüssel für den Guard und
einer für `mcp.<server>.freigabe` (Freigabe je schreibendem Aufruf). Die Rückfrage bei Copilot-Werkzeugen bleibt die Option
`optionen.copilot_ohne_rueckfrage`.

| Schlüssel | Bedeutung | Feld, auf das der Lader abbildet |
|---|---|---|
| `aufsicht.freigabefrist_ms` | längste Frist für die Entscheidung eines Menschen über eine Freigabe | Vertrag 2 `mcp.<server>.frist_ms` für jeden Server des Blocks `mcp`, wirksam der kleinere Wert (unten) |
| `aufsicht.einloesefrist_ms` | Frist zum Einlösen nach der Erteilung; Vorgabe 5 min, ein Admin darf bis 24 h erhöhen (Entscheidung vom 23.11.2026) | Vertrag 2 `mcp.<server>.einloesefrist_ms` für jeden Server des Blocks `mcp`, wirksam der kleinere Wert (unten) |

- Beide Fristen gelten für den Rechner, nicht für eine Person. Darum stehen sie nur auf der Firmenebene (`nur_firma`), wie
  `optionen.lokale_ca`. Eine kürzere Frist einer Gruppe wäre keine Lockerung, hätte aber keinen eigenen Platz in Vertrag 2 (hergeleitet).
- Grenzen und Vorgaben sind die von Vertrag 2 (`rust/spec/einstellungen/README.md`, Block `mcp`). Ein Wert außerhalb ist
  `ebenen.wert_ungueltig`.
- Die Fälle stehen in `faelle-setzen/frist-<name>-nutzer-abgelehnt.json` und `frist-<name>-admin-angenommen.json`.

**Wirksame Frist je MCP-Server (Entscheid des Orchestrators, 27.11.2026; schließt OPEN 31).**

- **Regel:** Für jeden Server des Blocks `mcp` der Firmendatei (Abschnitt 3.1, `einstellung.mcp`) gilt je Frist der kleinere Wert aus
  dem Katalog und dem eigenen Wert des Servers. Kürzer heißt bei beiden Fristen strenger. Ein globaler Wert kann eine strengere Vorgabe
  für einen einzelnen Server nie lockern; er darf sie aber verschärfen.
- **Katalogwert** ist der wirksame Wert des Schlüssels nach Abschnitt 15.5 (`sicht`): der Wert der Firmenebene oder die Vorgabe.
- **Eigener Wert** ist `mcp.<server>.frist_ms` bzw. `mcp.<server>.einloesefrist_ms`, wie er in der Firmendatei steht. Fehlt das Feld,
  hat der Server keinen eigenen Wert, und es gilt der Katalogwert. Die Vorgabe von Vertrag 2 für ein fehlendes Feld zählt hier nicht als
  eigener Wert. Sonst könnte ein Admin die Frist eines Servers ohne Feld über den Katalog nie über die Vorgabe heben (hergeleitet).
- **Herkunft:** `firmendatei`, wenn der eigene Wert kleiner oder gleich dem Katalogwert ist; sonst `katalog`. Bei gleichem Wert gilt
  `firmendatei`: Der Wert des Servers ist genauso streng und genauer zugeordnet. Die Seite zeigt je Server den wirksamen Wert mit der
  Herkunft „Firmendatei, Server <server>“ oder „Katalog“.
- **Fall des Entscheids:** Katalog 120 s, Server `x` 30 s: wirksam 30 s mit Herkunft Firmendatei, Server `x`
  (`faelle-setzen/frist-wirksam-server-strenger.json`). Die Gegenprobe (Katalog gilt immer, oder der Server gilt immer) ist rot.
- **Bibliothek:** `regelebenen::frist::wirksam(katalog, server)` ist eine reine Funktion. Eingabe: der Katalogwert und die Liste der
  Server mit ihrem eigenen Wert (`None`: kein eigener Wert) in der Reihenfolge der Firmendatei. Ergebnis: je Server in derselben
  Reihenfolge `{"server", "wert", "herkunft"}`.
- **Wer sie aufruft:** der Lader, der die Einstellungsdatei für die Stelle schreibt, und der Dienst für die Anzeige. Die Stelle liest
  weiter nur `mcp.<server>.frist_ms` und `einloesefrist_ms` aus Vertrag 2 (`rust/crates/stelle/src/einstellungen.rs:21` und `:23`); der
  Lader schreibt dort den wirksamen Wert. Den Lader und die Nachricht an die Ansicht baut dieser Vertrag nicht.
- Die Seite zeigt dazu nur lesend den wirksamen Stand der Schutzschichten: Einschluss an, Halter an, Zahl der freigegebenen Netzziele
  mit Herkunft. Das ist Auskunft, kein Schlüssel dieses Katalogs.

#### 15.1.3 Aufbewahrung des Protokolls (A103; Entscheid des Orchestrators, 17.12.2026)

Der Schlüssel `protokoll.aufbewahrung_tage` trägt in Fassung 2 den Wert, den Fassung 1 im Block `protokoll` der Firmendatei führt
(Abschnitt 3.1): Grenzen, Vorgabe und Bedeutung sind dieselben. Der Wert der Ebene `firma` steht in `werte` der Firmenvorgabe
(Abschnitt 15.12.6); ein Admin ändert ihn über den Schreibweg (Abschnitt 15.12) und ohne Neustart eines Dienstes. Fehlt er, gilt die
Vorgabe 365. Der Erststart fragt nicht danach (A103).

- **Wirkung:** Jede Quelle der Kette löscht ganze Monatsdateien erst, wenn das Ende des Monats plus diese Zahl von Tagen vorbei ist
  (Vertrag 5, Abschnitt 5.8). `0` löscht nichts.
- **Lockerung (Abschnitt 15.12.7):** Jede Änderung zählt als Lockerung und braucht den zweiten Admin. Eine kürzere Frist löscht Belege
  früher, auch Zeilen über die Änderung selbst (A27); eine längere hält Personenbezug länger (Vertrag 9, Abschnitt 10). Keine Richtung
  ist darum sicher (hergeleitet; die Regel „im Zweifel jede Änderung“ von `katalog::lockert_firma`).
- **Leser:** `regelebenen::katalog::PROTOKOLL_AUFBEWAHRUNG` und `AUFBEWAHRUNG_VORGABE`; die Stelle liest den Wert aus der
  Firmenvorgabe, die ihre Konfiguration nennt (Vertrag 6, Abschnitt 4, Stufe 16a), sonst gilt die Vorgabe.
- Fälle: `aufbewahrung-nutzer-abgelehnt`, `aufbewahrung-gruppe-gesperrt`, `aufbewahrung-admin-angenommen` und
  `aufbewahrung-ausser-grenze` in `faelle-setzen/`.

**Liste aller Optionen für die Admins (A30, A134; Entscheid des Orchestrators, 17.12.2026).** `wb vorgabe zeigen --alle` listet jeden
Schlüssel dieser Tabelle mit Vorgabe, Wert der Firma, wirksamem Wert und Herkunft sowie dem Wert aus `sicht` des Dienstes
(`rust/spec/paket/README.md`, Teil „wb vorgabe“). Es liest den Katalog aus `regelebenen::katalog::KATALOG`; eine neue Zeile dieser Tabelle
erscheint dort ohne weitere Änderung.

#### 15.1.4 Einsicht ins Protokoll (A102, A103; Entscheid des Vertragsinhabers, 18.12.2026)

Die drei Schlüssel `einsicht.regel`, `einsicht.zwecke` und `einsicht.antrag_frist_ms` tragen die Felder `einsicht.regel`,
`einsicht.zwecke` und `antrag_frist_ms` des Blocks `stelle` von Vertrag 6 Fassung 2 (Abschnitt 2): Werte, Grenzen und Vorgaben sind
dieselben. So sind sie Einstellungen der Firma mit Vorgabewert, wie A103 es verlangt; die Konsole zeigt und ändert sie über den
Schreibweg (Abschnitt 15.12). Der Wert der Ebene `firma` steht in `werte` der Firmenvorgabe. Der Erststart fragt nicht danach (A103).
alt: Die Werte standen nur im Block `stelle` der Einstellungsdatei, den der Rust-Bau nicht liest.

- **Wirkung:** `einsicht.regel` sagt, wer einen Monat einer Quelle einsieht: niemand; eine Person mit Rolle `einsicht`; oder eine
  solche Person mit Zweck aus `einsicht.zwecke` und Bestätigung durch eine zweite Person. `einsicht.antrag_frist_ms` ist die Frist eines
  Antrags und die Abholfrist einer bestätigten Einsicht (Vertrag 6 Fassung 2, Abschnitt 4.6). Die Rollen stehen weiter nur in `rollen`
  der Firmendatei (B09), nie in diesem Katalog.
- **Lockerung (Abschnitt 15.12.7):** `einsicht.regel` lockert, wenn der neue Wert in der Folge `niemand`, `rolle-vier-augen`, `rolle`
  weiter hinten steht; `einsicht.zwecke` lockert, wenn ein Zweck hinzukommt; `einsicht.antrag_frist_ms` lockert, wenn die Frist
  wächst. Die Richtung ist sicher: Eine strengere Regel, weniger Zwecke und eine kürzere Frist geben nie mehr Einsicht. Ein Wert, der
  nicht in dieser Folge steht, gilt als Lockerung (fail closed).
- **Leser:** die Stelle (Vertrag 6, Abschnitt 4.6) über `regelebenen::katalog::EINSICHT_REGEL`, `EINSICHT_ZWECKE` und
  `EINSICHT_ANTRAG_FRIST`, auf demselben Weg wie `protokoll.aufbewahrung_tage`: aus der Firmenvorgabe, die ihre Konfiguration nennt.
  Fehlt die Firmenvorgabe, gelten die Vorgaben. Ist sie unsicher, unlesbar oder ein Wert ungültig, gilt für den betroffenen Schlüssel
  die Vorgabe (`rolle-vier-augen` ist die strengere Regel als `rolle`).
- Fälle: `einsicht-nutzer-abgelehnt`, `einsicht-gruppe-gesperrt`, `einsicht-admin-angenommen` und `einsicht-ausser-grenze` in
  `faelle-setzen/`. Die Erwartungen anderer Crates ergänzt `einsicht-nachtragen.py` (nur Hinzufügungen, idempotent).

### 15.2 Wer Admin ist (E1; Projektentscheid, 26.11.2026)

- Die **Kontenliste der Admins** steht in der **Firmenvorgabe**. Sie nennt Konten am Rechner (Benutzernamen), damit die IT sie
  pflegen kann. Die Firmenvorgabe ist eine Datei des Systems. Ändern lässt sie sich nur mit Systemrechten (unter Linux root, unter
  Windows ein Administrator, unter macOS ein Administrator mit `sudo`) und, nur für `leseklassen`, über den Schreibhelfer
  (Abschnitt 15.12). Ihr Ort steht in Abschnitt 15.12.4 (Linux und Windows); für macOS gilt OPEN 26. Sie trägt auch die Werte
  der Ebene `firma` (OPEN 1, Entscheid des Orchestrators, 03.12.2026). Die Kontenliste der Admins steht nie in `stand.werte.firma`. alt: „Ihr Ort
  je Betriebssystem ist OPEN 1. Sie ist keine Datei der Ebenen und steht nie in `stand.firma`.“
- **Das Konto des Betrachters** liest der Dienst aus dem Verbindungspartner des lokalen Sockets oder der Named Pipe (L11; die Form
  legt der Vertrag `dienst` fest). Nie aus einer Angabe der Ansicht, nie aus einer Datei der Ebenen, nie vom Agenten.
- **Die Zuordnung von Konto zu Pseudonym liegt nur beim Dienst.** Er bildet das Pseudonym über die Stelle (Vertrag 9 Personenbezug,
  `person(kennung, …)`, `rust/spec/personenbezug/README.md` Abschnitt 4). Er gibt `setzen` und `sicht` nur das Pseudonym als `wer`.
  Ebenso bildet er aus der Kontenliste die Menge `stand.admins` der Pseudonyme. Kein Konto steht in einer Datei der Ebenen oder in
  einer Protokollzeile. In einer Nachricht an die Ansicht steht ein Konto nur auf einem Weg: in `Einstellungen` an einen Admin, an der
  Stelle des Pseudonyms (Entscheid des Orchestrators, 27.11.2026; Abschnitt 15.13). In einem Fall steht kein echtes Konto; der Platzhalter `konto-beispiel` steht
  nur als abgelehnte Eingabe (Abschnitt 15.11).
- **Eine Quelle (Entscheid des Orchestrators, 27.11.2026; schließt OPEN 10).** Der Dienst leitet auch `rollen` aus der Kontenliste der
  Firmenvorgabe ab: Die Rolle `admin` in `rollen` der gespeicherten Firmendatei hat genau, wer in `stand.admins` steht. Eine zweite
  Quelle gibt es nicht. `aendern` liest die Admins darum aus `stand.admins`, sobald der Stand sie trägt (im Lauf immer). Eine
  eingereichte Firmendatei, deren Rolle `admin` andere Pseudonyme nennt als `stand.admins`, lehnt `aendern` mit `ebenen.nicht_befugt`
  ab: Die Admins ändern sich nur über die Kontenliste, also mit Systemrechten. Die Rolle `einsicht` bleibt in der Firmendatei (B09).
  Ein Stand ohne `admins` (die Fälle von Fassung 1) liest `rollen` wie bisher. Fall: `faelle/admins-eine-quelle.json`.
- **Admin** für `setzen` und `sicht` ist genau ein `wer` in `stand.admins`. Eine Angabe der Ansicht macht niemanden zum Admin: Das
  Ereignis `EinstellungSetzen` hat kein Feld dafür (Abschnitt 15.9). Eine eingereichte Datei, die jemanden als Admin nennt, macht ihn
  ebenfalls nicht dazu (Fall `befugnis-selbst-admin` für `aendern`; für `setzen` der Fall `kein-admin-durch-angabe`).
- **Konten in `leseklassen` (Projektentscheid, 27.11.2026).** In der Firmenvorgabe nennt ein Eintrag mit `ebene: nutzer` in `wer`
  das Konto, wie die Kontenliste der Admins. Es ist Pflicht des Dienstes, jedes solche Konto dem Pseudonym der Person
  (`^ps_[0-9a-f]{32}$`) zuzuordnen, bevor er die Liste weitergibt: an `setzen` und `sicht` (im Stand und im Wert einer Änderung) und an
  datentor (`Personen::neu`). Dasselbe gilt für eine Liste, die ein Admin in der Ansicht eingibt. Ein Konto erreicht datentor nie und
  steht nie in einer Protokollzeile, auch nicht in den Prüfsummen `alt` und `neu`. `setzen` lehnt ein Konto an der Stelle eines
  Pseudonyms mit `ebenen.wert_ungueltig` ab (Fall `leseklassen-form-ungueltig`). Ein Konto, das der Dienst nicht zuordnen kann,
  gibt er nicht weiter. In einer Änderung aus der Ansicht wird es zu `wer: null`, das `setzen` ablehnt (Abschnitt 15.12, Stufe 0);
  beim Laden ist es ein Ladefehler der Firmenvorgabe, und es entsteht kein Tor (OPEN 25, geschlossen).
- **Gruppen aus dem Identitätsdienst (A211; Nachtrag 18.12.2026).** Mit dem Feld `identitaet` der Firmenvorgabe sind auch die
  Mitglieder einer Admin-Gruppe aus der Datei `identitaet.json` Admins; die Gruppe gilt nur über Quelle und Kennung, nie über
  ihren Namen. Eine fehlende, fehlerhafte oder abgelaufene Datei gibt keine Rechte. Form, Wirkung und Codes stehen in Abschnitt 15.23.
  Nachtrag 18.12.2026 (Freigabe des Betreibers): Mit dem Feld `identitaet` gilt die Kontenliste nur noch als Notfall, wenn die Datei
  fehlt, abgelaufen oder ungültig ist; jede Nutzung steht als Zeile `admin.notfall` in der Kette (Abschnitt 15.23.4, Regel 7). Ist die
  Datei gültig, sind nur ihre Admins Admins. alt: „Die Kontenliste gilt zusätzlich.“
- Vertrag 9 Anmeldung (`rust/spec/anmelden/README.md`) steht nicht dagegen. Er regelt nur die Anmeldung der Copilot CLI und kennt
  weder Pseudonyme noch Admins; den Kontonamen liest er aus `/etc/passwd` (Zeile 44, alte Fassung). Ein Konto in `admins`, dessen
  Name mit `_` beginnt, ist kein Admin; das Laden meldet es mit `firmenvorgabe.konto_unterstrich`, und die Datei bleibt gültig (OPEN 11,
  geschlossen). alt: „Offen bleibt die Kennungsform (OPEN 11).“
- **Form des Kontonamens (Entscheid des Orchestrators, 18.12.2026).** Ein Konto in `admins` (und `wer` einer Leseklasse der Ebene `nutzer`) hat die Form
  `^[a-z_][a-z0-9._-]{0,63}(@[a-z0-9.-]{1,190})?$`: Die Admins der Firma sind Konten eines Verzeichnisdienstes (AD/LDAP), `vorname.nachname` ist der Normalfall,
  auch mit `@domäne`. Dieselbe Form hat die Person des Pakets (`rust/spec/paket/README.md`, „Verteilung ohne Handarbeit“, V1). Großbuchstaben, Schrägstrich und ein
  führender Punkt bleiben Ladefehler. Fälle `vorgabe-admin-vorname-nachname` und `vorgabe-admin-abgelehnt-*` (Abschnitt 15.12.6); Crate `regelebenen`,
  `vorgabe::ist_konto`. alt: `^[a-z_][a-z0-9_-]*$` (ohne Punkt und ohne `@`, ohne Obergrenze der Länge). Die Namen von Gruppen behalten ihre Form.

### 15.3 Stand

```json
{"klassen": ["oeffentlich", "intern", "kundendaten"],
 "admins": ["ps_00000000000000000000000000000b01"],
 "gruppen": {"g-eins": ["ps_00000000000000000000000000000c01"]},
 "gruppennamen": {"g-eins": "Gruppe Entwicklung"},
 "werte": {"firma": {"aussehen.thema": "hell"},
           "gruppen": {"g-eins": {"terminal.schriftgroesse": 15}},
           "nutzer": {"ps_00000000000000000000000000000c01": {"aussehen.farbsatz": "blauschwarz"}}}}
```

- `klassen` und `gruppen` kommen aus der gespeicherten Firmendatei (Abschnitt 3.1), `admins` vom Dienst (Abschnitt 15.2).
- `gruppennamen` ist optional und kommt ebenfalls aus der Firmendatei (Abschnitt 3.1, Entscheid des Orchestrators, 27.11.2026): Schlüssel einer
  Gruppe → Anzeigename. Der Schlüssel fehlt im Stand, wenn die Firmendatei keine Namen nennt. Der Stand trägt die Namen nur; `setzen` und `sicht`
  lesen sie nicht. Die `herkunft` in `sicht` bleibt `gruppe <schluessel>` (Abschnitt 15.5), und `setzen` nimmt weiter den Schlüssel in `ebene`.
  Die Namen im Stand gelten als geprüft (Stufen 14a und 14b); ein Stand mit einem Namen ohne Gruppe ist ein Ladefehler des Aufrufers.
- `werte` hält je Platz die gesetzten Schlüssel. Ein fehlender Schlüssel heißt: Auf dieser Ebene steht kein Wert.
- Die Werte der Ebene `firma` liegen in der Firmenvorgabe (OPEN 1, Entscheid des Orchestrators, 03.12.2026), im Feld `werte`
  (Abschnitt 15.12.6) und, für `leseklassen`, im eigenen Feld. Wo die Werte der Gruppen und der
  Nutzer liegen, ist OPEN 32. Die Speicherform ist frei; dieser Vertrag legt nur den Stand fest, den beide Funktionen sehen. alt: „Wo
  `werte` gespeichert wird, ist OPEN 1.“

### 15.4 `setzen`: Prüfreihenfolge und Codes

`ebene` ist `firma`, `nutzer` oder `gruppe <schluessel>` (ein Leerzeichen, dann der Schlüssel der Gruppe in Kennungsform). `nutzer`
heißt immer: der Platz von `wer` selbst. Einen Weg, die Nutzerebene eines anderen zu setzen, gibt es im Pilot nicht.
`wert` `null` nimmt den Eintrag dieser Ebene zurück.

Genau ein Code, der der ersten verletzten Stufe:

| Stufe | Code | Verletzung |
|---|---|---|
| 1 | `ebenen.einstellung_unbekannt` | `schluessel` ist kein Text oder steht nicht im Katalog |
| 2 | `ebenen.bereich_falsch` | `bereich` ist nicht der Bereich des Schlüssels (auch jeder andere Text als `nutzer` und `admin`) |
| 3 | `ebenen.ebene_unbekannt` | `ebene` hat keine der drei Formen |
| 4 | `ebenen.gruppe_unbekannt` | die Gruppe steht nicht in `gruppen` der Firma |
| 5 | `ebenen.ebene_gesperrt` | der Schlüssel darf auf dieser Ebene nicht stehen (Spalte „Ebenen“) |
| 6 | `ebenen.nicht_befugt` | Ebene `firma` oder `gruppe <schluessel>`, und `wer` steht nicht in `stand.admins` |
| 7 | `ebenen.wert_ungueltig` | `wert` ist nicht `null` und verletzt Typ, Werte oder Grenzen des Katalogs; für `leseklassen` auch `wert` `null` (Abschnitt 15.11) |
| 8 | `ebenen.lockerung` | `wert` ist nach Abschnitt 5.2 lockerer als oben; auf der Ebene `firma` nie |
| 9 | `ebenen.ausser_grenze` | `sitzung.harness` oder `sitzung.modell` steht in keiner Klasse zur Wahl, nach `harnesses` oder `modelle` bis zu dieser Ebene |

- Prüfbezug: Eine Gruppe wird gegen die Firma geprüft, der Nutzer gegen Firma und seine Gruppe, nie gegen seinen alten Wert (wie
  Abschnitt 5). Ein Admin auf der Nutzerebene ist dort Nutzer: Er darf auch nur verschärfen.
- Eine Ablehnung ändert den Stand nicht. Eine Annahme schreibt `wert` an den Platz oder entfernt den Eintrag bei `null`.
- Mehr als ein Code je Prüfung gibt es nicht. Der Dienst reicht den Code als `grund` der `Ablehnung` durch (Abschnitt 15.9).

### 15.5 `sicht`

`sicht(stand, wer)` gibt ein Objekt mit genau einem Eintrag je Schlüssel des Katalogs:

| Feld | Wert |
|---|---|
| `wert` | der wirksame Wert für `wer` über Firma, seine Gruppe und seine Nutzerebene (Abschnitt 5.2); ohne Eintrag die Vorgabe |
| `herkunft` | `firma`, `gruppe <schluessel>` oder `nutzer`: die tiefste Ebene, die den Wert echt geändert hat. Die Vorgabe des Katalogs zählt als `firma` (wie Abschnitt 6.1) |
| `aenderbar` | ob `wer` den Schlüssel ändern darf |
| `grund` | `null`, `nur_strenger`, `nur_admin` oder `fest` |

Für `leseklassen` zeigt `wert` einem Betrachter, der kein Admin ist, nur die Einträge, die ihn nennen: seinen eigenen Eintrag
(`ebene: nutzer`, `wer` gleich `wer`) und den Eintrag seiner Gruppe, in der Reihenfolge der Liste und ohne Rangfolge. Ein Admin sieht
die ganze Liste. Welche Klasse daraus wirkt, sagt `sicht` nicht (Abschnitt 15.11).

Regeln für `aenderbar` und `grund`, in dieser Reihenfolge:

0. Feldart `fest`: `false`, `fest`, auch für einen Admin (Nachtrag 27.11.2026).
1. `wer` ist Admin: `true`, `null`.
2. Bereich `nutzer`: `true`, `null`.
3. Der Schlüssel darf nicht auf der Nutzerebene stehen: `false`, `nur_admin`.
4. Schalter mit wirksamem Wert `false`: `false`, `nur_admin` (strenger geht es nicht).
5. Sonst: `true`, `nur_strenger`.

Die Ansicht zeigt den Grund mit einem festen kurzen Text (OF9 Punkt 6): `nur_admin` „Vorgabe der Firma“, `nur_strenger` „Nur strenger
als die Vorgabe“, `fest` „Im Pilot fest aus“. Die Herkunft zeigt sie als „Firma“, „Gruppe <Anzeigename>“ oder „du“ (E3).

**Vorgabe neben dem Wert (Nachtrag 21.12.2026, A30).** Die Konsole der Admins zeigt jede Option mit ihrem Vorgabewert und ihrem aktuellen
Wert (Anwenderwunsch W37). `Einstellungen::als_wert_mit_vorgabe` gibt dafür je Schlüssel des Katalogs `{"vorgabe", "wert", "herkunft",
"abweichend"}`: `vorgabe` ist die Vorgabe der Zeile in Abschnitt 15.1, `wert` und `herkunft` sind die von `sicht`, und `abweichend` ist
`true`, wenn `wert` nicht der Vorgabewert ist. Die Nachricht `Einstellungen` (Abschnitt 15.10) und `sicht` bleiben unverändert; die
Funktion wird noch von keinem Programm gerufen. Einheitstest `the_view_with_the_default_beside_the_value` in `einstellung.rs`.

### 15.6 Protokollzeile

Jede Prüfung von `setzen` ergibt eine Zeile in der Form von Abschnitt 7.1 (Vertrag 5, Abschnitt 6.6). Die Felder:

| Feld | Wert |
|---|---|
| `aktionsname`, `ergebnis` | wie Abschnitt 7.1 |
| `ebene` | `firma`, `gruppe`, `nutzer`, oder `null`, wenn `ebene` keine der drei Formen hat |
| `ziel` | Schlüssel der Gruppe, Pseudonym von `wer` bei `nutzer`, sonst `null` |
| `handelnd` | `wer` (Pseudonym; nie ein Konto); bei einer Ablehnung ohne Pseudonym der feste Ersatz `unbekannt` (Vertrag 5, Abschnitt 6.6; A135, Entscheid des Orchestrators, 17.12.2026). alt: nur `wer` |
| `alt` | sha256 hex klein über RFC 8785 von `{"schluessel": <schluessel>, "wert": <alter Wert>}` des Platzes, `null`, wenn dort kein Wert stand oder der Platz unbekannt ist |
| `neu` | sha256 hex klein über RFC 8785 von `{"schluessel": <schluessel>, "wert": <wert>}` |
| `code` | `null` bei Annahme, sonst der Code aus Abschnitt 15.4 |
| `antrag`, `pflicht`, `zweiter` | immer `null` |

So stehen Admin (als Pseudonym), Ebene, alter und neuer Wert (als Prüfsumme) in der Zeile (A27). Die Zeit setzt die Bibliothek aus
Vertrag 5. Der Schlüssel steht nur in der Prüfsumme; ein eigenes Feld braucht Vertrag 5 (Ergebnis an den Vertrag `stelle`).

### 15.7 Sicherheitszusagen

- **S8 Kein Admin aus der Ansicht:** Ob `wer` auf Firma oder Gruppe schreiben darf, entscheidet nur `stand.admins`.
- **S9 Nutzer nur strenger:** Für jede angenommene Änderung auf der Nutzerebene ist der wirksame Wert jedes Schlüssels mit Richtung
  `schnitt` oder `aus_strenger` gleich oder strenger als vorher.
- **S10 Kein Konto:** Kein Ergebnis von `setzen` oder `sicht` enthält ein Konto. Für `leseklassen` nimmt `setzen` bei `ebene: nutzer`
  nur ein Pseudonym an; `pruefen.py` prüft das für jede Annahme und jede Sicht. Erlaubt ist genau ein Weg eines Kontos zur Ansicht:
  Der Dienst setzt es in `Einstellungen` für einen Admin an die Stelle des Pseudonyms (Abschnitt 15.13). Jeder andere Weg bleibt
  verboten, auch in jeder Zeile und in jeder Nachricht an einen Nichtadmin; `pruefen.py` prüft das in `faelle-schreiben/`.
- **S11 Firmenvorgabe nur über den Schreibhelfer:** Außer root schreibt nur der Schreibhelfer die Firmenvorgabe, und nur für einen
  Partner, dessen uid in der gerade gültigen Datei Admin ist (Abschnitt 15.12, H5). Der Dienst reicht nur weiter und schreibt sie nie
  selbst. Die Ansicht, das Konto des Nutzers und ein Agent schreiben sie nie.
- **S12 Kein Teilschreiben:** Jeder Fehler auf dem Schreibweg lässt die Firmenvorgabe byte-gleich und ergibt im Dienst eine Zeile
  `regel.abgelehnt`. Einzige Ausnahme ist `firmenvorgabe.zustand_unklar`; auch dann steht ein ganzer Inhalt, und der Dienst sperrt.
- **S13 Nur `leseklassen` und `werte`:** Der Schreibhelfer ändert nie etwas außerhalb von `leseklassen` und `werte`, nie die
  Kontenliste der Admins (H10), und jeder Wert in `werte` hat die Form seiner Zeile im Katalog. Nach dem Ersetzen gehört die Datei
  `werkbank-vorgabe` und hat Modus `0644`. alt: „**S13 Nur `leseklassen`:** Der Schreibhelfer ändert nie etwas außerhalb von
  `leseklassen`, auch nicht die Kontenliste der Admins (H10).“ (Nachtrag 16.12.2026)
- **S14 Sperrliste nur länger (Nachtrag 04.12.2026):** Der wirksame Wert von `gate.sperrliste` enthält immer jeden Eintrag der Ebenen
  darüber, und die Regeldatei des Gate jeden Eintrag jeder gelesenen Ebene (Abschnitt 15.15). Kein Schlüssel schaltet das Gate ab oder
  lockert es. Fälle `gate-sperrliste-ebenen-angenommen`, `gate-kein-schalter` und `faelle-gate/`.
- **S15 Lockern nur root und der Dienst (Nachtrag 16.12.2026, G4):** Der Schreibhelfer ersetzt die Datei mit einer Lockerung der
  Ebene `firma` nur für einen Partner mit uid 0 oder mit der uid des Kontos des Dienstes (H10a). Jeder andere Admin verschärft über den
  Socket nur. Ein Schritt über den Dienst bekommt `firmenvorgabe.lockerung_nicht_befugt` nie, weil Stufe 2a vorher ablehnt.
  Nachtrag 16.12.2026, dritter Teil: Dazu kommt die Bestätigung durch einen zweiten Admin (S16).
- **S16 Lockern mit zweitem Admin (Nachtrag 16.12.2026, dritter Teil):** Eine Bestätigung ersetzt die Datei nur einmal je Antrag, vor
  dem Ende seiner Frist, gegen seine Basis und mit genau dem Inhalt des Antrags. Die gemessene uid des bestätigenden Partners ist eine
  andere als die des Antragstellers, und beide sind uids von Konten der Kontenliste der gültigen Datei (H5, H10c). `Beantragen` und
  `Offene` ändern die Datei nie. `pruefen.py` prüft das in `faelle-schreiben/`.
- S3 und S7 gelten auch für `setzen` und `sicht`.

### 15.8 Fälle

`faelle-setzen/<name>.json` mit `erwartet-setzen/<name>.json`. Das Crate `rust/crates/regelebenen` setzt `setzen` und `sicht` um und
liest diesen Ordner in seinem Außentest (`tests/faelle.rs`), dazu aus `faelle-schreiben/` die Teile der Bibliothek.

Öffentliche Form von `laden` und der Prüfung H3 (Projektentscheid, 27.11.2026). `vorgabe::laden(bytes)` prüft H4 an den Bytes der
Firmenvorgabe (höchstens 1 048 576 Byte, strenges JSON, Form wie der Helfer) und gibt die Kontenliste der Admins und `leseklassen` mit
Konten zurück, dazu den Inhalt und die sha256 der Bytes; sonst `firmenvorgabe.ladefehler`. Ein Konto in `admins` mit `_` am Anfang
steht nicht in der Kontenliste der Admins; `hinweise` trägt dafür je einmal `firmenvorgabe.konto_unterstrich` (OPEN 11). `Firmenvorgabe::stand(klassen, gruppen,
werte, pseudonym)` baut daraus den Stand nach Abschnitt 15.3. `pseudonym` ist die Zuordnung Konto zu Pseudonym als Funktion des
Aufrufers. Grund: Die Zuordnung liegt nur beim Dienst (Abschnitt 15.2, DI-L11 Punkt 4), die Prüfung danach soll für jeden Aufrufer
gleich sein. Ein Admin-Konto ohne Pseudonym ist kein Admin; ein Konto in `leseklassen` ohne Pseudonym und eine Liste, die danach
Abschnitt 15.11 verletzt, sind `firmenvorgabe.ladefehler`. `vorgabe::h3(lage)` und `vorgabe::h3_leser(lage)` nehmen je Elternordner, Ordner und Datei Art, Eigentümer
und Modus aus `lstat` oder `fstat`; ein gescheiterter Aufruf steht als fehlende Angabe. Ergebnis ist `firmenvorgabe.datei_unsicher`
oder kein Code. Die Größe prüft `laden` an den gelesenen Bytes, nicht `h3`. Die Systemaufrufe bleiben beim Aufrufer. Der Schreibhelfer
nutzt `h3` und `laden`; der Leser nutzt `h3_leser` und `laden`. Beide unterscheiden sich nur im Eigentümer der Datei (OPEN 27):
`h3` verlangt den Helfernutzer, `h3_leser` den Helfernutzer oder root. alt: „Der Schreibhelfer nutzt dieselben Regeln für H3 und H4.“

```json
{"name": "…", "anforderungen": ["A26"], "beschreibung": "…", "stand": {…Abschnitt 15.3…},
 "schritte": [{"setzen": {"wer": "ps_…", "bereich": "nutzer", "ebene": "nutzer", "schluessel": "aussehen.farbsatz", "wert": "blauschwarz"}},
              {"sicht": {"wer": "ps_…"}}]}
```

Ergebnis je Schritt: `{"angenommen", "code", "zeile"}` für `setzen`, `{"einstellungen": {…}}` für `sicht`. Ein Schritt
`{"fristen": {"wer", "schluessel", "server": [{"server", "wert"}…]}}` (Abschnitt 15.1.2) nimmt als Katalogwert den Wert von `schluessel`
in der Sicht von `wer` und ergibt `{"fristen": [{"server", "wert", "herkunft"}…]}` (`wert` `null`: kein eigener Wert). Die Fälle dazu
heißen `frist-wirksam-*`. `bau-faelle.py` rechnet
jede Erwartung mit der Referenz (`setzen`, `sicht`) und prüft sie gegen ausgeschriebene Kernwerte. `pruefen.py` prüft Paarung, Codes,
die Form der Zeile und der Sicht, dass `admins` nur Pseudonyme nennt und dass es je Code mindestens einen Fall gibt. Die beiden Fälle
aus OF9 heißen `of9-nutzer-lockert` und `of9-nichtadmin-schreibt-adminwert`. Die Admins stehen nur in `stand.admins` (eine Quelle,
Abschnitt 15.2). Je Option des Katalogs gibt es einen Fall „Nutzer setzt: abgelehnt“ und einen Fall „Admin setzt: angenommen“,
für den Herstellerzugang den Fall `option-herstellerzugang-fest` (Abschnitt 15.1.1). Die Fälle zu `leseklassen` heißen
`leseklassen-*` (Abschnitt 15.11). Der Fall `ohne-firmenvorgabe-keine-admins` belegt die fehlende Firmenvorgabe (Abschnitt
15.12.4). Die Fälle zum Schreibweg und zum Konto in der Ansicht der Admins stehen in `faelle-schreiben/`
(Abschnitte 15.12 und 15.13). Die Fälle zu den Schlüsseln des Gate heißen `gate-*` (Abschnitt 15.15); die Fälle zur Regeldatei
des Gate stehen in `faelle-gate/`. Die Fälle zu den Schlüsseln des Preises heißen `kosten-*` (Abschnitt 15.16); die Fälle zur Funktion
`kosten::preis` stehen in `faelle-kosten/`. Die Fälle zum Schlüssel `modellklassen` heißen `modellklassen-*` (Abschnitt 15.20); die
Fälle zur Funktion `modellklassen::wirksam` stehen in `faelle-modellklassen/`. Die Fälle zum Schlüssel `modellfreigabe` heißen
`modellfreigabe-*` (Abschnitt 15.25); die Fälle zur Funktion `modellfreigabe::wirksam` stehen in `faelle-modellfreigabe/`.
`kosten::preis` stehen in `faelle-kosten/`. Die Fälle zu den Schlüsseln der Kostenauswertung heißen `auswertung-*` (Abschnitt 15.18);
die Fälle zur Funktion `auswertung::kosten` stehen in `faelle-auswertung/`.

### 15.9 Ereignis `EinstellungSetzen` (Ansicht an Dienst)

```json
{"art": "EinstellungSetzen", "schluessel": "aussehen.farbsatz", "wert": "blauschwarz", "bereich": "nutzer", "ebene": "nutzer"}
```

| Feld | Typ | Bedeutung |
|---|---|---|
| `schluessel` | Text | Schlüssel des Katalogs (Abschnitt 15.1) |
| `wert` | JSON-Wert oder `null` | neuer Wert; `null` nimmt den Eintrag der Ebene zurück |
| `bereich` | Text | `nutzer` oder `admin` |
| `ebene` | Text | `firma`, `nutzer` oder `gruppe <schluessel>` |

- Genau diese vier Felder neben `art`. Ein weiteres Feld, etwa `admin`, `konto` oder `wer`, lehnt der Dienst mit seinem Code für eine
  falsche Form ab, bevor er `setzen` ruft.
- Der Dienst ruft `setzen(stand, wer, bereich, ebene, schluessel, wert)` mit `wer` aus Abschnitt 15.2.
- Angenommen: Der Dienst schickt jedem Betrachter, dessen `sicht` sich ändert, eine neue Nachricht `Einstellungen`.
- Abgelehnt: Der Dienst schickt dem Absender eine `Ablehnung` mit `grund` gleich dem Code aus Abschnitt 15.4, unverändert.
- Die Kurzfassung für den Vertrag `dienst` steht außerhalb des Repos (`dienst-vorschlag.md`).

### 15.10 Nachricht `Einstellungen` (Dienst an Ansicht)

```json
{"art": "Einstellungen", "fassung": 2, "admin": false,
 "werte": {"aussehen.farbsatz": {"wert": "blauschwarz", "herkunft": "nutzer", "aenderbar": true, "grund": null},
           "effort.grenzen": {"wert": [], "herkunft": "firma", "aenderbar": false, "grund": "nur_admin"}}}
```

| Feld | Typ | Bedeutung |
|---|---|---|
| `fassung` | Ganzzahl `2` | Form dieses Abschnitts |
| `admin` | Wahrheitswert | `wer` steht in `stand.admins`; nur dann zeigt die Ansicht den Bereich B78 |
| `werte` | Objekt | das Ergebnis von `sicht(stand, wer)`, je Schlüssel des Katalogs; für einen Admin mit Konten an der Stelle der Pseudonyme (Abschnitt 15.13) |
| `gruppennamen` | Objekt, optional | Gruppenschlüssel → Anzeigename (Vorschlag, Entscheid des Orchestrators, 27.11.2026); fehlt, wenn es nichts zu nennen gibt |
| `pflichtenhinweise` | Liste, optional | nur für einen Admin: die Hinweise `{"code": "ebenen.kunde_unbekannt", "index"}` von `pflichten::datei` (15.19.2); fehlt ohne Hinweis (Vertrag `dienst`, Nachtrag 04.12.2026, DI-P1; neu, ohne alte Fassung) |

- Der Dienst schickt sie beim Verbinden und nach jeder angenommenen Änderung, die den Betrachter betrifft.
- Die Nachricht nennt nie die Liste der Admins. Ein Konto nennt sie nur einem Admin, an der Stelle des Pseudonyms (Entscheid des
  Orchestrators, 27.11.2026; Abschnitt 15.13). Einem Betrachter, der kein Admin ist, nennt sie nie ein Konto.
- `admin` ist eine Anzeige. Die Befugnis prüft `setzen` bei jeder Änderung neu.
- **`gruppennamen` (Vorschlag).** Die Nachricht nennt die Namen der Gruppen des Betrachters: die Gruppe, in der `wer` steht, mit ihrem Namen aus
  `stand.gruppennamen`. Ein Nutzer steht in höchstens einer Gruppe, also hat das Feld für einen Nicht-Admin höchstens einen Eintrag. Einem Admin nennt die
  Nachricht alle Gruppen mit Namen, weil er jede Gruppenebene setzt (`ebene: gruppe <schluessel>`) und dafür ihren Namen braucht. Eine Gruppe ohne Namen steht nicht
  im Feld; die Oberfläche zeigt dann den Schlüssel. Die `herkunft` in `werte` bleibt `gruppe <schluessel>`; die Oberfläche schlägt den Namen im Feld nach.
  Der Dienst baut das Feld aus dem Stand; die Mitglieder einer Gruppe und die Namen fremder Gruppen erfährt ein Nicht-Admin nie.
- Vertrag `zustandskern` nennt für `Einstellungen` heute `wert`, `vorgabe` und `herkunft` mit `vorgabe` als Herkunft
  (`rust/spec/zustandskern/VERTRAG.md:142`). Dieser Abschnitt ersetzt das für Fassung 2. Die Angleichung dort gehört dem Vertrag
  `zustandskern`.

### 15.11 Admin-Feld `leseklassen` (Projektentscheid, 27.11.2026)

Das Feld legt fest, welche Datenklasse eine Person höchstens lesen darf. datentor nutzt es in P4, das Ordner-Blatt in L9. Dieser
Vertrag legt nur Form, Prüfung und Befugnis fest. Die Wirkung rechnet nur datentor (`rust/spec/datentor/person/VERTRAG.md`,
Abschnitte 2 bis 4), weder `setzen` noch `sicht` noch der Dienst.

**Form.** Dieselbe wie in datentor, Abschnitt 3, damit der Lader die Liste 1:1 durchreicht:

```json
"leseklassen": [{"ebene": "gruppe", "wer": "g-eins", "klasse": "intern"},
                {"ebene": "nutzer", "wer": "konto-beispiel", "klasse": "oeffentlich"}]
```

- `ebene: gruppe`: `wer` ist ein Schlüssel aus `gruppen` der Firmengrundregel.
- `ebene: nutzer`: In der Firmenvorgabe ist `wer` das Konto, wie bei der Kontenliste der Admins. Die Firmenvorgabe ist nur mit
  Systemrechten oder über den Schreibhelfer änderbar (Abschnitt 15.12). Der Dienst ordnet das Konto dem Pseudonym zu, bevor er
  die Liste weitergibt (Abschnitt 15.2). Im Stand und in
  `setzen` steht darum das Pseudonym: `{"ebene": "nutzer", "wer": "ps_00000000000000000000000000000c01", "klasse": "oeffentlich"}`.
- `klasse` ist ein Schlüssel aus `klassen` der Firmengrundregel, byte-genau (D14).
- Höchstens 4096 Einträge. Die leere Liste ist gültig.

**Ungültig** ist der Wert, wenn eine dieser Bedingungen gilt. Ein ungültiger Wert ist ein Ladefehler; `setzen` meldet in jedem Fall den
festen Code `ebenen.wert_ungueltig` (Stufe 7):

- Dasselbe Paar aus `ebene` und `wer` steht zweimal, auch mit derselben Klasse.
- `klasse` steht nicht byte-genau in `klassen`.
- Ein Eintrag hat ein unbekanntes Feld (etwa `kunden`, Frage F4 in datentor) oder es fehlt eines der drei Felder.
- `null` steht an irgendeiner Stelle. Für `leseklassen` ist `wert` `null` auch keine Rücknahme: „Niemand liest“ ist die leere Liste.
- Die Liste hat mehr als 4096 Einträge.
- Dazu: `ebene` ist weder `nutzer` noch `gruppe`; eine Gruppe steht nicht in `gruppen`; bei `ebene: nutzer` steht kein Pseudonym.

**Wirkung (nur datentor).** Klassen sind nach ihrer Position in `klassen` geordnet, die niedrigste zuerst. Eine Person liest Klasse c
genau dann, wenn Position(c) <= Position(Leseklasse). Der eigene Eintrag gilt vor den Gruppen, auch nach unten (F2). Sonst gilt die
höchste Klasse der Gruppen (F1). **Fehlt jeder Eintrag, gilt keine Klasse:** Die Person liest nichts (P2 `person-ohne-leseklasse`, F3).
Die Vorgabe `[]` heißt darum: Niemand liest. Soll eine Installation nicht leer starten, legt die Erstausstattung einen Gruppeneintrag
an. Die Fälle zu F1, F2 und P2 stehen in `rust/spec/datentor/person/sichtbar/` und werden hier nicht gedoppelt.

**Befugnis.** Nur Admins setzen das Feld: Bereich `admin`, Ebene `firma`, Feldart `nur_firma`. Auf einer Gruppe oder beim Nutzer ist
es `ebenen.ebene_gesperrt`, auf der Firma für einen Nichtadmin `ebenen.nicht_befugt`. Der Nutzer setzt es nicht und lockert es nicht.
`sicht` zeigt dem Nutzer seinen eigenen wirksamen Eintrag mit `aenderbar: false` und Grund `nur_admin` (Abschnitt 15.5).

**Protokoll.** Jede Änderung ergibt eine Zeile wie in Abschnitt 15.6, auch jede Ablehnung. `alt` und `neu` sind Prüfsummen über die
Liste mit Pseudonymen; ein Konto steht nie in der Zeile.

**Fälle** in `faelle-setzen/`:

| Fall | Inhalt |
|---|---|
| `leseklassen-admin-setzt` | Ein Admin setzt einen gültigen Eintrag je Gruppe und einen für einen Nutzer. |
| `leseklassen-nutzer-setzt` | Ein Nutzer setzt das Feld auf Firma, Gruppe und Nutzerebene; alles abgelehnt. |
| `leseklassen-klasse-unbekannt` | `geheim`, `Intern`, `intern ` |
| `leseklassen-paar-doppelt` | dasselbe Paar mit anderer und mit gleicher Klasse; gleiches `wer` auf zwei Gruppen ist gültig |
| `leseklassen-feld-unbekannt` | Feld `kunden`, fehlende `klasse`, Objekt statt Liste |
| `leseklassen-null` | `null` als Wert, als `klasse`, als `wer` und als Eintrag |
| `leseklassen-4097` | 4096 Einträge angenommen, 4097 abgelehnt |
| `leseklassen-form-ungueltig` | Platzhalter-Konto `konto-beispiel` statt Pseudonym, unbekannte Gruppe, Ebene `rolle` |
| `leseklassen-sicht-nutzer` | Sicht für drei Nutzer und einen Admin |

**Offen** ist OPEN 24 in Abschnitt 14. OPEN 22, 23 und 25 sind geschlossen (Abschnitte 15.12 und 15.13).

### 15.12 Schreibweg der Firmenvorgabe (Entscheid des Orchestrators, 27.11.2026; schließt OPEN 22; Schreibhelfer, Entscheid des Orchestrators, 27.11.2026)

Die Firmenvorgabe bleibt eine Datei des Systems, die kein Nutzerkonto schreiben kann. Der Dienst läuft unter dem Konto des Nutzers
(Vertrag `dienst`, DI2) und kann sie darum nicht schreiben. Eine Änderung eines Admins aus der Ansicht schreibt deshalb ein kleiner
**Schreibhelfer** mit eigenem Systemnutzer. Der Helfer ist nicht root. Er kann genau eine Sache: die Firmenvorgabe atomar ganz
ersetzen. Die Ansicht schreibt die Datei nie, das Konto des Nutzers schreibt sie nie, und kein Agent schreibt sie. Die IT pflegt die
Datei weiter von Hand mit `sudo`. Der Weg gilt für ein `EinstellungSetzen` mit `ebene` `firma` und `schluessel` `leseklassen` oder
einem Schlüssel von `werte` (Abschnitt 15.12.6; Nachtrag 16.12.2026). alt: „und `schluessel` `leseklassen`, im Pilot der einzige
Schlüssel der Firmenvorgabe, den die Ansicht ändert“. Die Kontenliste der Admins ändert sich nie über die Ansicht und nie
über den Helfer, nur mit Systemrechten von Hand (eine Quelle, Abschnitt 15.2). Konto, Einheiten und Rechte unter Linux legt
`rust/spec/paket/README.md`, Teil A3, fest. Für macOS und Windows gibt es den Helfer noch nicht (OPEN 26).

#### 15.12.1 Rollen

| Rolle | Tut | Tut nie |
|---|---|---|
| Dienst (Konto des Nutzers) | Prüft das Ereignis (Stufen 0 bis 2), lehnt eine Lockerung ohne zweiten Admin ab (Stufe 2a), baut die ganze neue Datei aus dem zuletzt geladenen Inhalt und dem neuen Wert von `leseklassen` oder eines Schlüssels von `werte` und reicht sie an den Helfer. Gibt den Code der Antwort unverändert als `grund` weiter, schreibt die Zeile und übernimmt den neuen Stand erst nach der Antwort ohne Code, aus der neu gelesenen Datei (Vertrag `dienst`, DI-E2 Punkt 3). alt: „aus dem zuletzt geladenen Inhalt und dem neuen Wert von `leseklassen`“, ohne Stufe 2a und Neuladen. | Schreibt die Firmenvorgabe nie selbst, auch nicht mit einem anderen Werkzeug. |
| Schreibhelfer (Systemnutzer `werkbank-vorgabe`) | Prüft Partner, Datei und Anfrage selbst (Stufen H1 bis H10c; alt: „H1 bis H10a“) und ersetzt die Datei atomar (Stufen H11 und H12). Vertraut dem Dienst nicht: Jeder Prozess am Rechner kann den Socket erreichen. Nimmt eine Lockerung nur von root oder vom Konto des Dienstes an (H10a, Nachtrag 16.12.2026), oder als Antrag eines Admins, den ein anderer Admin über eine eigene Verbindung bestätigt (H10b und H10c, Abschnitt 15.12.7; Nachtrag 16.12.2026, dritter Teil). Hält offene Anträge nur in seinem Speicher. | Liest keine Ebene, keine Stelle und kein Pseudonym. Ändert nie etwas außer `leseklassen` und `werte`, nie `admins` (alt: „außer `leseklassen`“). Nimmt nie eine Lockerung eines einzelnen anderen Admins an, auch nicht mit dessen eigener Bestätigung. alt: „Nimmt nie eine Lockerung von einem anderen Admin an.“ alt: „Prüft keine Lockerung.“ Schreibt nie einen Antrag in eine Datei. Startet nichts, hat kein Netz. |
| IT (root) | Legt Konten der Admins an und ändert die Datei von Hand. Setzt danach Eigentümer und Modus zurück, damit der Helfer wieder schreibt; der Leser nimmt auch eine root-eigene Datei an (OPEN 27, Entscheid des Orchestrators, 04.12.2026). alt: „Setzt danach Eigentümer und Modus zurück (OPEN 27).“ | |
| `postinst` (root) | Legt die Datei nur an, wenn sie fehlt, mit dem installierenden Konto als einzigem Admin (Abschnitt 15.12.4). | Ändert eine vorhandene Datei nie, auch nicht beim Upgrade und auch keine ungültige. |

#### 15.12.2 Protokoll des Sockets

- Unix-Socket `/run/werkbank-vorgabe/vorgabe.sock` (Typ `SOCK_STREAM`). Er gehört systemd; nur der Socket lauscht, der Helfer
  bindet nie selbst (Paket, Teil A3). Jeder Nutzer kann sich verbinden. Die Grenze ist die Prüfung des Partners, nicht das Recht am
  Socket.
- **Eine Verbindung, eine Anfrage, eine Antwort.** Der Client schickt genau ein JSON-Objekt in UTF-8 und schließt seine Schreibseite
  (`shutdown(SHUT_WR)`). Der Helfer antwortet mit genau einem JSON-Objekt und einem Zeilenende und schließt die Verbindung. Eine
  zweite Anfrage auf derselben Verbindung gibt es nicht. Der Helfer bearbeitet eine Verbindung nach der anderen; Anfragen laufen
  nie gleichzeitig.
- **Grenzen.** Die Anfrage hat höchstens 1048576 Bytes (1 MiB). Grund: 4096 Einträge von `leseklassen` mit langen Kontonamen passen
  hinein (hergeleitet). Der Helfer liest höchstens 1048577 Bytes; eine längere Anfrage ist `firmenvorgabe.anfrage_zu_gross`, und er
  liest nicht weiter.
- **Fristen.** Die Anfrage muss 2 s nach der Annahme der Verbindung vollständig sein (wie `hallo_frist` in `peerkanal`), sonst
  `firmenvorgabe.anfrage_frist`. Der Dienst wartet höchstens 10 s auf die Antwort, vom Verbinden an. Hat er bis dahin keine Antwort
  oder bricht die Verbindung nach dem Senden ab, kennt er den Ausgang nicht: `firmenvorgabe.zustand_unklar` mit Sperre (unten).
  Scheitert schon `connect` (Socket fehlt, `ECONNREFUSED`, `EACCES`), hat er nichts gesendet: `firmenvorgabe.helfer_nicht_erreichbar`.
- **Ablehnung vor dem Lesen.** Lehnt der Helfer in H1 bis H5 ab, schreibt er die Antwort, schließt seine Schreibseite und verwirft
  danach den Rest der Anfrage bis zur Grenze und zur Frist, ohne ihn als Anfrage zu lesen. „Bevor ein Byte gelesen wird“ gilt für die
  Entscheidung, nicht für dieses Verwerfen. Grund (gemessen in einer Wegwerf-VM): Schließt der Helfer mit ungelesenen Bytes, setzt der
  Kernel die Verbindung zurück, und der Client bekommt `ECONNRESET` statt der Antwort.

Anfrage (Dienst oder ein anderer Prozess an den Helfer):

```json
{"art": "Ersetzen", "fassung": 1, "basis": "<sha256 hex klein der Bytes, die der Client zuletzt gelesen hat>",
 "inhalt": {"admins": ["konto-admin"], "leseklassen": [{"ebene": "nutzer", "wer": "konto-nutzer", "klasse": "intern"}]}}
```

Antwort (Helfer an den Client):

```json
{"code": null, "sha256": "<sha256 hex klein der neuen Bytes>"}
{"code": "firmenvorgabe.partner_nicht_admin", "sha256": null}
```

- Für `Ersetzen` genau diese vier Felder der Anfrage und diese zwei Felder der Antwort. `sha256` steht nur bei `code` `null` und nur,
  wenn der Helfer die Datei ersetzt hat. Die weiteren Arten stehen unten (Nachtrag 16.12.2026, dritter Teil). alt: „Genau diese vier
  Felder der Anfrage und diese zwei Felder der Antwort. `sha256` steht nur bei `code` `null`.“
- `inhalt` ist die ganze neue Firmenvorgabe. Der Helfer schreibt sie als JSON mit sortierten Schlüsseln, Einzug 1 und einem
  Zeilenende. Die Form einer Änderung von Hand bleibt darum nicht erhalten.
- Je Anfrage schreibt der Helfer eine Zeile nach stderr (Journal): `werkbank-vorgabe: ersetzt` oder `werkbank-vorgabe: abgelehnt:
  <code>`, für die Arten aus Abschnitt 15.12.7 dazu `werkbank-vorgabe: beantragt: <kennung>`, `werkbank-vorgabe: bestaetigt und
  ersetzt: <kennung>` und `werkbank-vorgabe: offene`. Sie nennt kein Konto, keine uid und keinen Inhalt (wie DI-L11 Punkt 5); die
  Kennung eines Antrags ist keines davon. alt: ohne die drei Zeilen der Arten aus Abschnitt 15.12.7 (Nachtrag 16.12.2026, dritter Teil).
- **Das Journal des Helfers bleibt ohne Person (A135; Entscheid des Orchestrators, 17.12.2026).** Grund: Der Helfer kennt kein Pseudonym
  (Abschnitt 15.12.1, „Tut nie“), und eine uid im eigenen Journal wäre ein Konto im Klartext. Der Weg einer Person geht über den Dienst; dort
  steht jede Ablehnung als `regel.abgelehnt` mit Pseudonym oder `unbekannt` in der Kette (Abschnitt 15.6). Wer den Socket direkt anspricht,
  ist ein Prozess des Rechners; seine uid hält höchstens die Aufzeichnung des Systems fest (etwa ein Audit des Rechners), nie das Journal
  des Helfers. Ob systemd die uid eines Partners von sich aus aufzeichnet, ist nicht gemessen.

**Weitere Arten (Abschnitt 15.12.7; Nachtrag 16.12.2026, dritter Teil).** Anfragen:

```json
{"art": "Beantragen", "fassung": 1, "basis": "<sha256 der gültigen Datei>", "inhalt": {"admins": ["konto-admin"], "leseklassen": []}}
{"art": "Bestaetigen", "fassung": 1, "antrag": "an-1795179540000-1", "basis": "<sha256 wie im Antrag>",
 "neu": "<sha256 der neuen Bytes wie in der Antwort auf den Antrag>"}
{"art": "Offene", "fassung": 1}
```

Antworten ohne Code, in derselben Reihenfolge:

```json
{"antrag": "an-1795179540000-1", "bis_ms": 1795180140000, "code": null, "neu": "<sha256 der neuen Bytes>", "sha256": null}
{"code": null, "sha256": "<sha256 der neuen Bytes>"}
{"antraege": [{"antrag": "an-1795179540000-1", "antragsteller": "konto-admin", "basis": "<sha256>", "bis_ms": 1795180140000,
               "inhalt": {"admins": ["konto-admin"], "leseklassen": []}, "neu": "<sha256>"}], "code": null, "sha256": null}
```

- `Beantragen` hat die Felder und die Form von `Ersetzen`. `Bestaetigen` hat genau `art`, `fassung`, `antrag`, `basis` und `neu`,
  `Offene` genau `art` und `fassung`. `neu` ist die sha256 der Bytes, die der Helfer für `inhalt` schreibt (Form oben).
- Jede Ablehnung hat für jede Art die eine Form `{"code": "<code>", "sha256": null}`. Grund: H1 bis H5 laufen vor dem ersten Byte der
  Anfrage, der Helfer kennt die Art dann noch nicht.
- Die Antwort auf `Bestaetigen` hat die Form der Antwort auf `Ersetzen`; der Dienst liest beide gleich.
- `antraege` nennt jeden offenen Antrag mit der Basis der gültigen Datei, dessen Frist nicht abgelaufen ist, in der Reihenfolge der
  Anträge. `antragsteller` ist das Konto, das H1 beim Antrag zur gemessenen uid des Antragstellers fand. Die Antwort geht nur an einen Admin (H5).

#### 15.12.3 Prüfreihenfolge und Codes

Genau ein Code, der der ersten verletzten Stufe. Jeder Fehler endet fail closed: Niemand schreibt etwas, und die Datei bleibt
byte-gleich. Einzige Ausnahme ist `firmenvorgabe.zustand_unklar` (unten).

**Im Dienst.** Jede Stufe, auch eine Ablehnung, ergibt genau eine Zeile in der Form von Abschnitt 15.6 mit `ebene` `firma`, `ziel`
`null` und dem Pseudonym des Partners als `handelnd`. Bei einem Fehler heißt sie `regel.abgelehnt` und trägt den Code. Hat der Betrachter
kein Pseudonym (der Dienst lehnt dann mit `ebenen.nicht_befugt` oder `firmenvorgabe.zustand_unklar` ab), steht in `handelnd` der feste
Ersatz `unbekannt`; die Zeile nennt nie ein Konto (A135; Entscheid des Orchestrators, 17.12.2026). Das gilt auch für einen anderen Schlüssel
oder eine andere Ebene ohne Pseudonym. alt: In diesem Fall gab es keine Zeile. Fall: Vertrag 5, `faelle/regel.json`, „abgelehnt: Versuch ohne
Pseudonym, handelnd unbekannt (A135)“; der Bau im Dienst steht aus.

| Stufe | Code | Schritt und Verletzung |
|---|---|---|
| 0 | (kein Code) | Der Dienst nimmt das Konto aus `wer` des lokalen Wegs (DI-L11 Punkt 4), bildet das Pseudonym (Abschnitt 15.2) und ordnet jedes Konto im Wert zu. Ein Konto ohne Zuordnung und ein Pseudonym im Wert werden zu `wer: null`. Ohne Partner nimmt der Dienst kein Ereignis an (DI-L11 Punkt 6). |
| 0a | `firmenvorgabe.zustand_unklar` | Der Dienst ist nach einem früheren `zustand_unklar` gesperrt und hat die Firmenvorgabe seitdem nicht neu geladen. Er spricht den Helfer nicht an. |
| 1 | `ebenen.nicht_befugt` | Das Pseudonym des Partners steht nicht in `stand.admins`. Der Dienst spricht den Helfer dann nicht an. |
| 2 | Codes aus Abschnitt 15.4 | `setzen(stand, wer, "admin", "firma", schluessel, wert)` auf einer Kopie des Stands lehnt ab, etwa mit `ebenen.wert_ungueltig`. `schluessel` ist `leseklassen` oder ein Schlüssel von `werte`; alt: fest `"leseklassen"`. |
| 2a | `ebenen.lockerung_ein_admin`, `ebenen.lockerung_ohne_bestaetigung` | `leseklassen` oder ein Schlüssel von `werte`: Die Änderung lockert die Ebene `firma` (Abschnitt 15.12.7). Mit weniger als zwei Admins im Stand der erste Code, sonst der zweite, solange die Bestätigung nicht gebaut ist. Der Dienst spricht den Helfer nicht an. Neu, Nachtrag 16.12.2026. alt: „Nur ein Schlüssel von `werte`“; `leseklassen` seit dem zweiten Teil des Nachtrags (OPEN 35 b). |
| 3 | `firmenvorgabe.helfer_nicht_erreichbar` | `connect` an den Socket des Helfers scheitert. Der Dienst hat nichts gesendet. |
| 4 | Code der Antwort | Der Dienst schickt die Anfrage mit `basis` gleich der sha256 der zuletzt geladenen Bytes und gibt den Code der Antwort unverändert weiter. Ohne Antwort in der Frist: `firmenvorgabe.zustand_unklar`. |

**Im Helfer.** Stufen H1 bis H5 laufen, bevor der Helfer ein Byte der Anfrage liest.

| Stufe | Code | Schritt und Verletzung |
|---|---|---|
| H1 | `firmenvorgabe.partner_unbekannt` | Der Partner ist nicht feststellbar: `SO_PEERCRED` scheitert oder liefert keine uid, oder zur uid gibt es kein Konto (`getpwuid_r`). |
| H2 | `firmenvorgabe.partner_eingeschlossen` | Der Partner läuft in der Einheit eines Laufs (Cgroup, wie `aufrufer:einschluss` in DI-L11 Punkt 5). Ein Agent schreibt die Firmenvorgabe so nie, auch nicht unter der uid eines Admins. |
| H3 | `firmenvorgabe.datei_unsicher` | Die Datei ist keine reguläre Datei (etwa ein Verweis; `lstat`, `O_NOFOLLOW`), gehört nicht dem Helfernutzer `werkbank-vorgabe` (der Leser nimmt auch root an, OPEN 27, Entscheid des Orchestrators, 04.12.2026) oder ist für Gruppe oder andere schreibbar (Modus `& 022`). Ihr Ordner ist kein Ordner, gehört nicht dem Helfernutzer oder hat `& 022`. Jeder Elternordner bis `/` ist ein Ordner, gehört root und hat nicht `& 022`. |
| H4 | `firmenvorgabe.ladefehler` | Die gerade gültige Datei hat nicht die Form: kein JSON-Objekt, keine Kontenliste `admins` aus Konten, oder `leseklassen` nicht in der Form von Abschnitt 15.11 (Konto statt Pseudonym), oder `werte` nicht in der Form von Abschnitt 15.12.6. Ohne lesbare Kontenliste ist niemand Admin. alt: ohne den Teilsatz zu `werte`. |
| H5 | `firmenvorgabe.partner_nicht_admin` | Die uid des Partners ist keine uid eines Kontos der Kontenliste in der **gerade gültigen** Datei (je Konto `getpwnam_r`). Eine eingereichte Datei, die jemanden als Admin nennt, macht ihn nicht befugt. |
| H6 | `firmenvorgabe.anfrage_zu_gross` | Die Anfrage hat mehr als 1048576 Bytes. |
| H7 | `firmenvorgabe.anfrage_frist` | Die Anfrage ist 2 s nach der Annahme nicht vollständig. |
| H8 | `firmenvorgabe.anfrage_ungueltig` | Die Anfrage ist kein JSON-Objekt mit `fassung` `1` und genau den Feldern ihrer Art (Abschnitt 15.12.2): `Ersetzen` und `Beantragen` mit `art`, `fassung`, `basis` (64 Zeichen hex klein) und `inhalt` in der Form von H4; `Bestaetigen` mit `art`, `fassung`, `antrag` (1 bis 64 Zeichen aus `a-z`, `A-Z`, `0-9` und `-`), `basis` und `neu` (je 64 Zeichen hex klein); `Offene` mit `art` und `fassung`. Jede andere Art ist ungültig. Klassen und Gruppen prüft der Helfer nicht; das tut `setzen` im Dienst. alt: „Die Anfrage ist kein JSON-Objekt mit genau `art` `Ersetzen`, `fassung` `1`, `basis` (64 Zeichen hex klein) und `inhalt`, oder `inhalt` hat nicht die Form von H4.“ (Nachtrag 16.12.2026, dritter Teil) |
| H9 | `firmenvorgabe.veraltet` | `basis` ist nicht die sha256 der Bytes der Datei. Root hat sie inzwischen geändert; der Helfer überschreibt das nicht. Der Dienst lädt die Datei neu, nach einem veralteten Stand erst bei seinem Neustart oder nach seinem nächsten eigenen Schreiben (Vertrag `dienst`, DI-E1 Punkt 6 und DI-E2 Punkt 3); bis dahin bekommt jede weitere Änderung wieder H9. alt: „im Pilot erst bei seinem Neustart“. H9 gilt für `Ersetzen` und `Beantragen`; für `Bestaetigen` prüft H10c die Basis des Antrags (Nachtrag 16.12.2026, dritter Teil). |
| H10 | `firmenvorgabe.admins_geaendert` | `admins` in `inhalt` ist nicht gleich `admins` der gültigen Datei (G3). Neu, Nachtrag 16.12.2026. |
| H10 | `firmenvorgabe.ausser_leseklassen` | `inhalt` weicht außerhalb von `leseklassen` und `werte` von der gültigen Datei ab, etwa durch einen weiteren Schlüssel. alt: „außerhalb von `leseklassen` …, etwa in der Kontenliste der Admins oder durch einen weiteren Schlüssel“. |
| H10 | `firmenvorgabe.wert_ungueltig` | Ein Wert in `werte` hat nicht Typ, Werte und Grenzen seiner Zeile im Katalog (`katalog::wert_der_form`). Der Helfer kennt die Klassen der Firmendatei nicht und prüft mit den Klassen, die der Wert selbst nennt (`katalog::klassen_im_wert`); die Klassen prüft `setzen` im Dienst und der Lader. Neu, Nachtrag 16.12.2026. alt: „Eine Lockerung prüft der Helfer nicht.“ (seit H10a) |
| H10a | `firmenvorgabe.lockerung_nicht_befugt` | `inhalt` lockert die Ebene `firma` gegen die gültige Datei (`katalog::lockert_firma` für jeden Schlüssel von `werte` in einer der beiden Dateien und für `leseklassen`; ein Schlüssel ohne Zeile im Katalog gilt als Lockerung), und der Partner ist weder root (uid 0) noch das Konto des Dienstes. Neu, Nachtrag 16.12.2026 (Entscheid des Orchestrators, 16.12.2026, zum Rest in Abschnitt 15.12.7). H10a gilt nur für `Ersetzen`; eine bestätigte Lockerung prüft H10c (Nachtrag 16.12.2026, dritter Teil). |
| H10b | `firmenvorgabe.antrag_ohne_lockerung` | `Beantragen`: `inhalt` lockert die Ebene `firma` nicht (dieselbe Regel wie H10a). Eine Verschärfung geht als `Ersetzen` ohne Antrag. Neu, Nachtrag 16.12.2026, dritter Teil; ebenso die folgenden Zeilen. |
| H10b | `firmenvorgabe.antraege_voll` | `Beantragen`: Nach dem Verwerfen abgelaufener Anträge und solcher mit einer anderen Basis sind 8 Anträge anderer Admins offen. Ein offener Antrag desselben Admins zählt nicht; der neue ersetzt ihn. |
| H10c | `firmenvorgabe.antrag_unbekannt` | `Bestaetigen`: Kein offener Antrag hat die Kennung. Er war nie vergeben, ist verbraucht oder verworfen. |
| H10c | `firmenvorgabe.antrag_abgelaufen` | Die Uhr des Helfers steht auf oder nach `bis_ms` des Antrags. Der Antrag verfällt. |
| H10c | `firmenvorgabe.eigene_bestaetigung` | Die gemessene uid des Partners ist die uid des Antragstellers. Der Antrag bleibt offen. |
| H10c | `firmenvorgabe.antrag_anders` | `basis` oder `neu` der Bestätigung ist nicht die des Antrags. Der Antrag bleibt offen. |
| H10c | `firmenvorgabe.antrag_veraltet` | Die Datei ist nicht mehr die Basis des Antrags (sha256 der Bytes), etwa nach einem anderen Ersetzen oder einer Änderung von Hand. Der Antrag verfällt. |
| H10c | `firmenvorgabe.antragsteller_nicht_admin` | Die uid des Antragstellers ist keine uid eines Kontos der Kontenliste der gültigen Datei (je Konto `getpwnam_r`), etwa weil das Konto eine neue uid hat. Der Antrag verfällt. |
| H11 | `firmenvorgabe.temp_fehlgeschlagen` | Die Temp-Datei im selben Ordner lässt sich nicht exklusiv anlegen (`O_CREAT \| O_EXCL \| O_NOFOLLOW`, Modus `0600`) oder nicht ganz schreiben. Danach setzt der Helfer Modus `0644` mit `fchmod` an der offenen Datei. Eigentümer ist er selbst; ein `fchown` braucht er nicht. |
| H11 | `firmenvorgabe.fsync_fehlgeschlagen` | `fsync` der Temp-Datei scheitert. |
| H11 | `firmenvorgabe.rename_fehlgeschlagen` | `rename` der Temp-Datei auf den Namen der Firmenvorgabe scheitert. |
| H12 | `firmenvorgabe.ordner_fsync_fehlgeschlagen` | `fsync` des Ordners nach dem `rename` scheitert. Der Helfer schreibt die alten Bytes auf demselben Weg zurück (H11 und H12); danach ist die Datei byte-gleich. |
| H12 | `firmenvorgabe.zustand_unklar` | H12 scheitert, und der Rückweg scheitert auch. Durch `rename` steht der alte oder der neue Inhalt ganz, nie ein Teil. |

- **Stufen je Art (Nachtrag 16.12.2026, dritter Teil).** `Ersetzen`: H1 bis H12 mit H10a. `Beantragen`: H1 bis H10, dann H10b; der
  Helfer schreibt nichts. `Bestaetigen`: H1 bis H8, H10c in der Reihenfolge der Tabelle, danach H10 mit dem Inhalt des Antrags, H11 und
  H12; H9 und H10a gelten nicht. `Offene`: H1 bis H8. Wer H10c besteht, verbraucht den Antrag, auch wenn danach H10, H11 oder H12
  scheitert.
- In H11 entfernt der Helfer die Temp-Datei, bevor er antwortet. Die alte Datei berührt er dabei nicht.
- H3 wiederholt der Helfer an den offenen Griffen (`fstat` von Ordner und Datei, Dateien relativ zum offenen Ordner mit
  `openat`). Ein Austausch zwischen Prüfung und Schreiben greift so nicht.
- **Fehlende Datei beim Leser (Entscheid des Orchestrators, 04.12.2026).** Der Leser (Crate `vorgabe-leser`) gibt mit
  `pruefen_oder_fehlt` ein eigenes Ergebnis „fehlt“, nur wenn genau die letzte Komponente fehlt und Ordner und Eltern die Prüfung
  H3 bestehen. Unter Unix heißt das: Eltern und Ordner bestehen H3 an denselben Deskriptoren, danach scheitert genau das Öffnen der
  Datei relativ zum Ordner mit `ENOENT`. Unter Windows bestehen Ebene und Ordner `admin\` ihre Prüfungen, danach scheitert genau
  das Öffnen der Datei mit `ERROR_FILE_NOT_FOUND`. Jeder andere Fehler bleibt `firmenvorgabe.datei_unsicher`, auch `ELOOP`,
  `ENOTDIR`, `EACCES`, `ERROR_PATH_NOT_FOUND`, ein fehlender Ordner oder Elternteil und jeder Fehler nach dem Öffnen der Datei.
  Der Dienst bleibt bei `pruefen` und damit bei `firmenvorgabe.datei_unsicher` (Vertrag `dienst`, DI-E2 Punkt 1). „Lauf starten“
  bildet „fehlt“ in `lauf` ab (Gegenstück bei the maintainers, Vertrag `start`).
- Erst nach der Antwort ohne Code übernimmt der Dienst den neuen Stand. Er schreibt die Zeile `regel.geaendert` aus `setzen` und
  schickt jedem betroffenen Betrachter eine neue Nachricht `Einstellungen`. Vorher wirkt die Änderung nirgends, auch nicht nach einem
  Fehler.
- Die Datei trägt Konten: Der Dienst schickt `leseklassen` in der Kontoform, in der der Admin sie eingegeben hat. In der Zeile stehen
  nur Pseudonyme; `alt` und `neu` sind Prüfsummen über die Liste mit Pseudonymen (Abschnitt 15.6).
- Die Codes `firmenvorgabe.*` sind fest. Der Dienst reicht sie als `grund` der `Ablehnung` durch (Abschnitt 15.9).
- **Hinweis beim Laden (OPEN 11, geschlossen 04.12.2026).** `firmenvorgabe.konto_unterstrich` ist kein Fehler und keine Ablehnung:
  Ein Konto in `admins` mit `_` am Anfang ist kein Admin, die Datei bleibt gültig, und das Laden gibt den Code je solches Konto einmal
  als Hinweis. Der Dienst schreibt dafür beim Start die Zeile `wb-dienst: firmenvorgabe hinweis: firmenvorgabe.konto_unterstrich` auf
  stderr, ohne Konto, Pfad und Inhalt. Weil `laden` das Konto nicht in die Admins aufnimmt, ist es auch für H5 kein Admin.
- **`firmenvorgabe.zustand_unklar` mit Sperre (Entscheid des Orchestrators, 27.11.2026).** Er entsteht im Helfer (H12, Rückweg
  gescheitert) oder im Dienst (keine Antwort in der Frist). Die Datei trägt einen ganzen Inhalt und nie einen Teil; das bleibt
  fail closed. Der Dienst sperrt: Jedes weitere `EinstellungSetzen` auf diesem Weg bekommt `firmenvorgabe.zustand_unklar` (Stufe 0a),
  und er baut kein Tor, bis er die Firmenvorgabe neu geladen hat. Nach dem Neuladen gilt der geladene Inhalt als Basis.
  Neu laden heißt im Pilot: Der Dienst liest die Firmenvorgabe bei seinem Neustart (Vertrag `dienst`, DI-E1 Punkt 6 und DI-E2;
  Projektentscheid, 27.11.2026). Der Schritt `neuladen` der Fälle steht für diesen Neustart.
- **Ladefehler (OPEN 25, geschlossen).** Ein Konto in `leseklassen`, das der Dienst beim Laden nicht zuordnen kann, ist ein Ladefehler
  der Firmenvorgabe, und es entsteht kein Tor. Der Helfer prüft Konten nicht auf ein Pseudonym; er kennt die Stelle nicht.
- **Rest, den der Helfer nicht trennt (hergeleitet).** Jeder Prozess eines Admins außerhalb eines Laufs erreicht den Helfer und kann
  `leseklassen` und `werte` verschärfen, auch ohne Dienst. Er erzeugt dann keine Zeile nach Vertrag 5, nur die Zeile im Journal. Das ist
  dieselbe Grenze wie eine weitergereichte Verbindung in DI-L11 Punkt 7. Lockern kann er so nicht mehr (H10a, Nachtrag 16.12.2026).
  Allein stellt er nur einen Antrag; wirksam wird er erst mit der Bestätigung eines anderen Admins (H10c, Nachtrag 16.12.2026, dritter
  Teil). alt: „und kann `leseklassen` ersetzen, auch ohne Dienst.“
- **Wer als Dienst gilt (Entscheid des Orchestrators, 16.12.2026; Nachtrag 16.12.2026).** Der Helfer erkennt den Dienst nur am
  gemessenen Partner des Sockets (`SO_PEERCRED`): an der uid des Kontos des Dienstes, aus einer festen Angabe des Programms
  (`Orte::dienst_uid`), nie aus der Anfrage. Liegt keine Angabe vor, gilt kein Partner als Dienst (fail closed). Befund (hergeleitet,
  aus DI2 des Vertrags `dienst` und Entscheidung 4 im Vertrag `paket`): Der Dienst läuft unter dem Konto der Person und hat kein eigenes
  Konto. Seine uid ist die uid eines Admins, und nichts, was der Helfer am Partner misst, trennt ihn von einem anderen Prozess dieses
  Admins. Das ausgelieferte Programm hat darum keine Angabe (`Orte::fest`: `dienst_uid` `None`), und unter Linux lockert über den
  Socket heute nur root. Root muss dafür in `admins` stehen (H5); sonst bleibt der IT die Änderung von Hand mit `sudo`. Der Dienst
  schickt heute keine Lockerung, weil Stufe 2a jede ablehnt. Mit der Bestätigung durch einen zweiten Admin braucht er ein eigenes Konto
  oder einen anderen Weg (OPEN 35 g). Entschieden (Entscheid des Orchestrators, 16.12.2026, zu OPEN 35 g): der andere Weg, die
  Bestätigung als eigene Verbindung des zweiten Admins zum Helfer (Abschnitt 15.12.7). Der Dienst bekommt kein eigenes Konto, und
  `Orte::fest` behält `dienst_uid` `None`.

#### 15.12.4 Datei, Ordner und Rechte (Linux)

| Pfad | Eigentümer | Modus |
|---|---|---|
| `/etc/werkbank` (und jeder Elternordner bis `/`) | root | `0755`, nie `& 022` |
| `/etc/werkbank/vorgabe/` | `werkbank-vorgabe:werkbank-vorgabe` | `0755` |
| `/etc/werkbank/vorgabe/firmenvorgabe.json` | `werkbank-vorgabe:werkbank-vorgabe` (der Leser nimmt auch root an, OPEN 27) | `0644` |

- **Ordner des Helfers (Entscheid des Orchestrators, 27.11.2026; schließt OPEN 28).** Der Ordner `vorgabe/` gehört dem Helfernutzer
  mit Modus `0755`, und die Eltern ab `/etc/werkbank` gehören root ohne `& 022`. Es gibt kein Schreibrecht für eine Gruppe und kein
  `CAP_DAC_OVERRIDE`. Grund, gemessen am 27.11.2026 am Mac: In einem Ordner mit Modus `0555` scheitern `open(O_CREAT|O_EXCL)` und
  `rename` mit errno 13 (`EACCES`), auch für den Eigentümer der Datei. In einem root-eigenen Ordner könnte der Helfer also weder die
  Temp-Datei anlegen noch umbenennen. Der Helfernutzer könnte die Datei ohnehin ersetzen; der eigene Ordner gibt ihm nur das Recht,
  dort weitere Dateien anzulegen. Der Lader liest nur den einen Namen.
- **Erster Admin (Entscheid des Orchestrators, 27.11.2026).** `postinst` legt die Firmenvorgabe nur an, wenn sie fehlt. Dann trägt sie
  das installierende Konto (aus `SUDO_USER`, wie beim Halter) als einzigen Eintrag in `admins` und eine leere `leseklassen`. Eine
  vorhandene Firmenvorgabe ändert `postinst` nie, auch nicht beim Upgrade und auch nicht, wenn die IT sie vor der Installation
  abgelegt hat. Grund: Wer `sudo` hat, kann die Datei ohnehin direkt ändern; der Eintrag gibt keine neue Macht. Ohne installierendes
  Konto entsteht keine Datei, und bis die IT sie pflegt, ist keine Änderung durch einen Admin möglich (unten, „Fehlende
  Firmenvorgabe“). Eine vorhandene,
  ungültige Datei überschreibt `postinst` nicht; der Ladefehler bleibt fail closed. Ablauf und Prüfpunkte: Paket, Teil A3,
  „Erster Admin“.
- **Fehlende Firmenvorgabe (Entscheid des Orchestrators, 27.11.2026; schließt OPEN 30).** Fehlt die Datei (`lstat` meldet `ENOENT`),
  lädt der Lader keine Admins: `stand.admins` ist leer, und `leseklassen` ist leer, also liest niemand (Abschnitt 15.11). `setzen`
  lehnt darum jede Änderung eines Admins mit dem festen Code `ebenen.nicht_befugt` ab (Abschnitt 15.4, Stufe 6), auch für ein Konto,
  das vorher Admin war. Der Dienst spricht den Helfer dann nicht an; ein Prozess, der den Helfer direkt anspricht, bekommt
  `firmenvorgabe.datei_unsicher` (H3, keine reguläre Datei). Die Regeln der Firma ohne Firmenvorgabe gelten weiter: die Firmendatei
  (Abschnitt 3.1) und die Werte der Ebene `firma` im Stand. Ein Nutzer setzt seine Nutzerebene wie sonst. Für das Schreiben ist das
  fail closed. Eine vorhandene, aber ungültige Datei bleibt ein Ladefehler, und es entsteht kein Tor (Abschnitt 15.12.3). Fall:
  `faelle-setzen/ohne-firmenvorgabe-keine-admins.json`.
- Die IT ändert die Datei mit `sudo` und setzt danach `chown werkbank-vorgabe:werkbank-vorgabe` und `chmod 0644`. Bis dahin lehnt der
  Helfer mit `firmenvorgabe.datei_unsicher` ab (Fall `schreiben-datei-root-eigen`). Der Leser (Dienst und „Lauf starten“) nimmt die
  Datei auch als root-eigene an (`vorgabe::h3_leser`; Entscheid des Orchestrators, 04.12.2026, schließt OPEN 27); jeder andere
  Eigentümer ergibt dort `firmenvorgabe.datei_unsicher`. Der Ordner bleibt beim Helfernutzer. alt: „Bis dahin lehnt der
  Helfer mit `firmenvorgabe.datei_unsicher` ab (Fall `schreiben-datei-root-eigen`, OPEN 27).“
- **Windows (Entscheid des Orchestrators, 03.12.2026).** Die Firmenvorgabe ist `%ProgramData%\agent-workbench\admin\firmenvorgabe.json`
  (Paket, Teil B), eine Datei mit demselben Namen wie unter Linux. Herkunft des Ordners: Entscheid des Orchestrators, 01.12.2026 (ein
  Name unter Windows, `agent-workbench`). Ein Helfer dort fehlt noch (OPEN 26).
  - Der Leser (Crate `vorgabe-leser`) öffnet die Datei mit `winsys::verwaltet_oeffnen`, für Dienst und `lauf` gleich, mit der Gruppe
    der Benutzer (`S-1-5-32-545`) als Leser. Die Datei braucht darum eine geschützte Liste ohne geerbten Eintrag, und jeder erlaubende
    Eintrag nennt SYSTEM, die Administratoren oder die Benutzer. Der Besitzer ist die Gruppe der Administratoren oder SYSTEM.
  - Die IT legt die Datei ab und setzt danach Liste und Besitzer mit drei getrennten Befehlen, je in einem eigenen Aufruf, nie zusammengelegt:
    1. `icacls <datei> /reset`
    2. `icacls <datei> /inheritance:r /grant:r *S-1-5-18:F *S-1-5-32-544:F *S-1-5-32-545:RX`
    3. `icacls <datei> /setowner *S-1-5-32-544`

    Grund für Befehl 1 und 3 (hergeleitet): Eine verschobene Datei behält fremde ausdrückliche Einträge, und der Besitzer ist sonst
    oft das Konto des Erstellers. Beides sperrt nur (fail closed), ist aber eine Falle für die Bedienung.
  - Eine Datei nur mit den von `admin\` geerbten Einträgen ist `firmenvorgabe.datei_unsicher`. Es gibt dann keine Werte der Firma
    (fail closed); was das für einen Start heißt, regelt Vertrag 2, Punkt „Werte der Admins“.
  - Grund: Eine Regel gilt für alle Dateien der Ebene, wie für `lauf\<SID>\vorgabe.json` und `halter.json`. `winsys` bekommt keine
    zweite Regel. Eine falsch abgelegte Datei sperrt nur die Werte der Firma.
  - Gemessen (Windows-VM, Block der echten MSI, 04.12.2026): `/grant:r` und `/setowner` in einem Aufruf von `icacls` enden mit rc 87
    (ungültiger Parameter). Darum bleiben die Befehle getrennt (Entscheid des Orchestrators, 04.12.2026).
  - Nicht gemessen: ob der Besitzer nach dem Kopieren durch ein Konto der Administratoren schon die Gruppe ist. Das misst Fall 23 von
    Vertrag 2 im Folgeblock der echten MSI.
  - Grenze: Einen Prüfmodus des Lesers gibt es unter Windows nicht; er wird nicht gebaut, solange kein Windows-Test ihn braucht
    (Entscheid des Orchestrators, 04.12.2026).
  - Fehlende Datei unter Windows (Entscheid des Orchestrators, 04.12.2026): `winsys` meldet `ERROR_FILE_NOT_FOUND` und
    `ERROR_PATH_NOT_FOUND` gleich als fehlenden Eintrag. Darum öffnet der Leser die Datei nach Ebene und Ordner zuerst allein, ohne
    Lesen und ohne einem Analysepunkt zu folgen. Nur der Code dieses Öffnens entscheidet „fehlt“ (Abschnitt 15.12.3). Der Griff
    bleibt offen und teilt kein Löschen, bis `winsys::verwaltet_oeffnen` die Datei geprüft hat.
  - Grenze bis zum Pilot (Entscheid des Orchestrators, 04.12.2026): `winsys` trennt `ERROR_FILE_NOT_FOUND` und
    `ERROR_PATH_NOT_FOUND` vor dem Pilot nicht, denn die Änderung träfe jeden Aufrufer von `Fehler::Fehlt`. Das Öffnen vorab bleibt
    darum. Nach dem Pilot wird neu entschieden. Die Werte der sechs Win32-Konstanten dieses Öffnens kommen aus `winsys::konst`; der
    Leser trägt keine eigenen Zahlen und keine eigene Abhängigkeit von `windows-sys`. Hergeleitet, nicht unter Windows gemessen:
    Das Öffnen vorab verträgt sich mit dem Öffnen in `winsys::verwaltet_oeffnen`. Der Fall dazu folgt im Block nach Fall 23 und 24
    von Vertrag 2.
  alt: „Unter Windows liegt die Firmenvorgabe in `%ProgramData%\agent-workbench\admin\` (Paket, Teil B). Herkunft: Entscheid des
  Orchestrators, 01.12.2026 (ein Name unter Windows, `agent-workbench`). alt: `%ProgramData%\Werkbank\admin\`. Ein Helfer dort fehlt
  noch (OPEN 26).“
- **Zwei Dateien, nicht eine (Projektentscheid, 27.11.2026).** Neben der Firmenvorgabe dieses Abschnitts schreibt das Paket
  `/etc/werkbank/vorgabe.json` (`root:root`, `0644`, Ordner `/etc/werkbank` `root:root` `0755`). Das ist eine Einstellungsdatei nach
  Vertrag 2 mit Routen und Netzzielen, eine Kopie des Erststart-Profils. `postinst` schreibt sie bei jedem `configure` neu, und `lauf`
  prüft die Routentabelle dagegen und verlangt einen root-eigenen Eigentümer (Modul `ziele::vorgabe` von `lauf`, Konstante
  `VORGABE_PFAD`). Die Firmenvorgabe dieses Abschnitts trägt die Kontenliste der Admins und `leseklassen` und liegt in
  `/etc/werkbank/vorgabe/firmenvorgabe.json` (`werkbank-vorgabe`, `0644`). Der Helfer schreibt nur diese Datei. `vorgabe.json` bleibt
  root-eigen; der Helfer öffnet sie nie, und `ReadWritePaths=` seiner Einheit nennt nur `/etc/werkbank/vorgabe` (Paket, Teil A3).
  Gründe: `postinst` würde eine Änderung eines Admins in `vorgabe.json` beim nächsten `configure` überschreiben, und `lauf` lehnte
  eine Datei des Helfernutzers ab. Die Optionen der Firma (Abschnitt 15.1.1) stehen mit den anderen Werten der Ebene `firma` in der Firmenvorgabe (OPEN 1). Der
  Lader wendet sie nur auf die Arbeitskopie an und schreibt `vorgabe.json` nie (OPEN 29, Entscheid des Orchestrators, 03.12.2026). alt: „Wie die
  Optionen der Firma (Abschnitt 15.1.1) auf Felder von `vorgabe.json` wirken, ist OPEN 29.“

#### 15.12.5 Fälle

Fälle in `faelle-schreiben/<name>.json` mit `erwartet-schreiben/<name>.json`. Die Referenz steht in `bau-faelle.py`
(`lauf_schreiben` für den Dienst, `helfer` für den Helfer), die Prüfung in `pruefen.py`. Die Crates `vorgabe-helfer` (Teil `helfer`) und
`regelebenen` (H3 und H4 der Bibliothek) lesen diesen Ordner; der Bau des Dienstes übernimmt den Teil `lauf_schreiben`.

```json
{"name": "…", "anforderungen": ["A05"], "beschreibung": "…",
 "firma": {"klassen": ["oeffentlich", "intern", "kundendaten"], "gruppen": {"g-eins": ["ps_…c01"]}},
 "konten": {"konto-admin": 1001, "konto-nutzer": 1003},
 "zuordnung": {"konto-admin": "ps_…b01", "konto-nutzer": "ps_…c01"},
 "firmenvorgabe": {"art": "datei", "eigentuemer": "werkbank-vorgabe", "modus": "0644",
                   "inhalt": {"admins": ["konto-admin"], "leseklassen": [{"ebene": "nutzer", "wer": "konto-nutzer", "klasse": "intern"}]}},
 "ordner": {"art": "ordner", "eigentuemer": "werkbank-vorgabe", "modus": "0755"},
 "eltern": {"art": "ordner", "eigentuemer": "root", "modus": "0755"},
 "schritte": [{"schreiben": {"partner": 1001, "wert": […], "fehler": ["rename"]}},
              {"anfrage": {"partner": 1003, "anfrage": {"art": "Ersetzen", …}, "fehler": []}},
              {"neuladen": {}},
              {"nachricht": {"partner": 1001}}]}
```

- `konten` steht für das System: Konto zu uid (`getpwnam_r`). `zuordnung` steht für die Stelle (Vertrag 9 Personenbezug): Konto zu
  Pseudonym. Konten sind Platzhalter der Form `konto-*`, uids Beispielzahlen.
- `partner` ist die uid aus `SO_PEERCRED`, `null` heißt: nicht feststellbar.
- `dienst` (Nachtrag 16.12.2026, nur wenn der Fall es braucht) ist die uid des Kontos des Dienstes für H10a; ohne das Feld gilt kein
  Partner als Dienst. In `konten` hat nur das Konto `root` die uid 0.
- `start_ms` (Nachtrag 16.12.2026, dritter Teil, nur wenn der Fall es braucht) ist der Start des Helfers in ms; er steht in jeder
  Kennung eines Antrags. Ohne das Feld gilt 0. Eine `anfrage` kann zwei Felder mehr tragen: `zeit_ms`, die Uhr des Helfers für diesen
  Schritt (ohne das Feld `start_ms`), und `konten`, die Konten des Systems nur für diesen Schritt (etwa ein Konto mit neuer uid). Die
  offenen Anträge gelten über die Schritte eines Falls, wie im Speicher des laufenden Helfers.
- Die Schritte, die `leseklassen` mit Erfolg oder bis zu einer späteren Stufe schreiben, verschärfen seit dem zweiten Teil des
  Nachtrags 16.12.2026: Die neue Liste ist die alte ohne den Eintrag der Gruppe. Code und Ausgang jedes Schritts sind dieselben wie
  vorher (gemessen: Vergleich der Erwartungen vor und nach dem Nachtrag, alle 43 Fälle gleich je Schritt). alt: die neue Liste hob eine
  Klasse und nahm einen Leser auf, seit Stufe 2a und H10a eine Lockerung. Im Fall `schreiben-sperre-bis-neuladen` schreibt der letzte
  Schritt darum die leere Liste statt der alten Liste; im Fall `socket-werte-erfolgreich` verschärfen alle Werte (alt: mit
  `optionen.lokale_ca` `true` und einer Grenze des Efforts).
- `firmenvorgabe`, `ordner` und `eltern` sind der Zustand als Eingabe: `art` (`datei`, `ordner` oder `verweis`), Eigentümer und Modus.
  `eltern` steht für jeden Elternordner bis `/`.
- `schreiben` ist der Weg über die Ansicht und den Dienst, `anfrage` eine Anfrage direkt an den Socket, ohne Dienst. `neuladen` lädt
  im Dienst die Firmenvorgabe neu und hebt die Sperre auf.
- `fehler` schleust Fehler ein. Im Helfer: `eingeschlossen` (H2), `zu_gross` (H6), `frist` (H7), `temp`, `fsync`, `rename`,
  `ordner_fsync` (H11 und H12) und `rueckweg` (der Rückweg nach H12 scheitert). Nur im Dienst: `fremd_geaendert` (die geladenen
  Bytes sind veraltet, H9), `helfer_weg` (Stufe 3) und `antwort_fehlt` (der Helfer ersetzt, aber die Antwort kommt nicht an).
- Ergebnis je `schreiben`: `angenommen`, `code`, `zeile`, `datei` (Eigentümer, Modus, sha256 der Bytes und Inhalt danach),
  `unveraendert` (sha256 gleich wie vorher) und `temp_bleibt` (immer `false`). Die Bytes sind JSON mit sortierten Schlüsseln, Einzug 1
  und einem Zeilenende. Ergebnis je `anfrage`: `antwort` (in der Form ihrer Art, Abschnitt 15.12.2), `datei`, `unveraendert`,
  `temp_bleibt`. Ergebnis je `neuladen`: `geladen`
  (sha256) und `gesperrt`. Ergebnis je `nachricht`: die Nachricht `Einstellungen` an diesen Partner (Abschnitt 15.13).
- `pruefen.py` prüft: Paarung; die Zeile ohne Konto, mit dem Pseudonym des Partners; nach jedem Fehler dieselbe sha256 wie vorher
  (S12); keine ersetzte Datei für einen Partner, der in der gültigen Datei kein Admin ist (S11); keine Änderung außerhalb von
  `leseklassen` und `werte` (alt: nur `leseklassen`) und nach dem Ersetzen Eigentümer `werkbank-vorgabe` mit `0644` (S13);
  `firmenvorgabe.lockerung_nicht_befugt` nie für root, für das Konto des Dienstes oder über den Dienst (S15); Antrag, Liste und
  Bestätigung nach S16 (Nachtrag 16.12.2026, dritter Teil); die Sperre nach `zustand_unklar`; ein Konto in
  einer Nachricht nur auf dem einen Weg (S10); je Code mindestens einen Fall, je Weg einen Fall und je Art des Betrachters eine
  Nachricht.

| Fall | Inhalt |
|---|---|
| `schreiben-admin-erfolgreich` | Ein Admin schreibt aus der Ansicht; die Datei trägt die neue Liste mit Konten, Eigentümer `werkbank-vorgabe`, Modus `0644`. |
| `schreiben-nichtadmin` | Ein Nichtadmin schreibt aus der Ansicht, auch für sich selbst: `ebenen.nicht_befugt`, der Helfer wird nicht angesprochen. |
| `schreiben-datei-fremder-eigentuemer` | Eigentümer ist ein Nutzerkonto: `firmenvorgabe.datei_unsicher`. |
| `schreiben-datei-root-eigen` | Eigentümer ist root, etwa nach einer Änderung von Hand: `firmenvorgabe.datei_unsicher` für den Helfer (der Leser nähme die Datei an, OPEN 27). |
| `schreiben-datei-gruppe-schreibbar` | Modus `0664`: `firmenvorgabe.datei_unsicher`. |
| `schreiben-datei-andere-schreibbar` | Modus `0646`: `firmenvorgabe.datei_unsicher`. |
| `schreiben-datei-verweis` | Die Datei ist ein Verweis: `firmenvorgabe.datei_unsicher`. |
| `schreiben-ordner-schreibbar` | Der Ordner hat Modus `0777`: `firmenvorgabe.datei_unsicher`. |
| `schreiben-ordner-fremder-eigentuemer` | Der Ordner gehört einem Nutzerkonto: `firmenvorgabe.datei_unsicher`. |
| `schreiben-ordner-verweis` | Der Ordner ist ein Verweis: `firmenvorgabe.datei_unsicher`. |
| `schreiben-eltern-nicht-root` | Ein Elternordner gehört nicht root: `firmenvorgabe.datei_unsicher`. |
| `schreiben-eltern-schreibbar` | Ein Elternordner hat Modus `0775`: `firmenvorgabe.datei_unsicher`. |
| `schreiben-veraltet` | Root hat die Datei nach dem Laden geändert: `firmenvorgabe.veraltet`. |
| `schreiben-wert-ungueltig` | Ein Konto ohne Zuordnung und ein Pseudonym statt eines Kontos: `ebenen.wert_ungueltig`. |
| `schreiben-helfer-nicht-erreichbar` | `connect` scheitert: `firmenvorgabe.helfer_nicht_erreichbar`. |
| `schreiben-temp-scheitert` | `firmenvorgabe.temp_fehlgeschlagen`, Temp-Datei entfernt. |
| `schreiben-fsync-scheitert` | `firmenvorgabe.fsync_fehlgeschlagen`. |
| `schreiben-rename-scheitert` | `firmenvorgabe.rename_fehlgeschlagen`. |
| `schreiben-ordner-fsync-scheitert` | `firmenvorgabe.ordner_fsync_fehlgeschlagen`; der Rückweg gelingt, die Sicht zeigt die alte Liste. |
| `schreiben-rueckweg-scheitert` | `firmenvorgabe.zustand_unklar`; der neue Inhalt steht ganz, der Dienst sperrt. |
| `schreiben-antwort-fehlt` | Der Helfer ersetzt, die Antwort kommt nicht an: `firmenvorgabe.zustand_unklar`, Sperre. |
| `schreiben-sperre-bis-neuladen` | Nach `zustand_unklar` lehnt der Dienst ab, ohne den Helfer; nach dem Neuladen gelingt die Änderung. |
| `schreiben-nach-fehler-erfolgreich` | Nach einem gescheiterten `rename` gelingt der nächste Versuch eines anderen Admins. |
| `schreiben-werte-erfolgreich` | Ein Admin verkürzt die Frist der Freigabe, ein anderer ergänzt die Sperrliste; beides verschärft und geht mit `werte` an den Helfer. |
| `schreiben-werte-ungueltig` | Eine Frist von 0 ms und ein Schalter als Text: `ebenen.wert_ungueltig`, ohne den Helfer. |
| `schreiben-lockerung-ein-admin` | Ein einziger Admin lockert: `ebenen.lockerung_ein_admin`, ohne den Helfer. |
| `schreiben-lockerung-ohne-bestaetigung` | Zwei Admins, einer lockert: `ebenen.lockerung_ohne_bestaetigung`, ohne den Helfer. |
| `schreiben-lockerung-leseklassen` | Zwei Admins; ein neuer Leser und eine höhere Klasse in `leseklassen`: `ebenen.lockerung_ohne_bestaetigung`, ohne den Helfer; die Verschärfung danach geht durch. Neu, Nachtrag 16.12.2026. |
| `schreiben-lockerung-leseklassen-ein-admin` | Ein einziger Admin nimmt einen neuen Leser auf: `ebenen.lockerung_ein_admin`, ohne den Helfer; die Verschärfung danach geht durch. Neu, Nachtrag 16.12.2026. |
| `socket-admin-erfolgreich` | Ein Prozess eines Admins ersetzt die Datei direkt über den Socket. |
| `socket-nichtadmin` | Ein Nichtadmin direkt über den Socket: `firmenvorgabe.partner_nicht_admin`. |
| `socket-partner-unbekannt` | Partner nicht feststellbar und uid ohne Konto: `firmenvorgabe.partner_unbekannt`. |
| `socket-admin-nur-in-neuer-datei` | Ein Nutzer reicht eine Datei ein, die ihn als Admin nennt: `firmenvorgabe.partner_nicht_admin`. |
| `socket-admins-geaendert` | Ein Admin ändert die Kontenliste: `firmenvorgabe.admins_geaendert`, auch mit gültigem `werte`; er fügt einen Schlüssel außerhalb von `leseklassen` und `werte` hinzu: `firmenvorgabe.ausser_leseklassen`. alt: beides `firmenvorgabe.ausser_leseklassen`. |
| `socket-werte-erfolgreich` | Ein Prozess eines Admins ersetzt die Datei mit Werten in `werte`, die alle verschärfen; der Helfer prüft sie nach dem Katalog. |
| `socket-werte-ungueltig` | Eine Frist von 0 ms, ein Schalter als Text, ein unbekannter Harness: `firmenvorgabe.wert_ungueltig`, die Datei bleibt byte-gleich. |
| `socket-lockerung-admin-abgelehnt` | Ein Admin ohne Root lockert direkt über den Socket (neuer Leser, höhere Klasse, lokale CA, Eintrag einer Person geht, während eine Gruppe liest): `firmenvorgabe.lockerung_nicht_befugt`, die Datei bleibt byte-gleich; dieselben Schlüssel als Verschärfung gehen durch. Neu, Nachtrag 16.12.2026. |
| `socket-lockerung-root` | root steht in der Kontenliste und lockert über den Socket; der Helfer ersetzt die Datei. Neu, Nachtrag 16.12.2026. |
| `socket-lockerung-dienst` | Der Fall nennt das Konto des Dienstes (`dienst`); dessen Prozess lockert, ein Admin ohne Root vorher nicht. Neu, Nachtrag 16.12.2026. |
| `socket-bestaetigung-erfolgreich` | Admin A beantragt einen neuen Leser, Admin B sieht den Antrag mit `Offene` und bestätigt ihn; erst dann ersetzt der Helfer die Datei. Neu, Nachtrag 16.12.2026, dritter Teil; ebenso die folgenden acht Fälle. |
| `socket-bestaetigung-eigene` | A bestätigt den eigenen Antrag: `firmenvorgabe.eigene_bestaetigung`, die Datei bleibt byte-gleich und der Antrag offen; B bestätigt danach. |
| `socket-bestaetigung-zweimal` | Nach der Bestätigung ergibt dieselbe Bestätigung `firmenvorgabe.antrag_unbekannt`, auch gegen die neue Datei und von A; eine nie vergebene Kennung ebenso. |
| `socket-bestaetigung-abgelaufen` | Zum Ende der Frist `firmenvorgabe.antrag_abgelaufen` und eine leere Liste, danach `firmenvorgabe.antrag_unbekannt`; ein neuer Antrag geht 1 ms vor dem Ende durch. |
| `socket-bestaetigung-hash-anders` | Eine andere sha256 der neuen Bytes oder eine andere Basis: `firmenvorgabe.antrag_anders`, der Antrag bleibt; mit den genauen Werten geht er durch. |
| `socket-bestaetigung-veraltet` | B verschärft nach dem Antrag direkt: `firmenvorgabe.antrag_veraltet`, die Datei bleibt byte-gleich, der Antrag ist verworfen. |
| `socket-bestaetigung-nichtadmin` | Ein Nutzer bestätigt: `firmenvorgabe.partner_nicht_admin` vor dem Lesen. Das Konto von A hat eine neue uid: `firmenvorgabe.antragsteller_nicht_admin`, der Antrag ist verworfen. |
| `socket-antrag-ohne-lockerung` | Ein Antrag für eine Verschärfung: `firmenvorgabe.antrag_ohne_lockerung`; dieselbe Verschärfung geht als `Ersetzen` ohne Antrag. |
| `socket-antraege-voll` | Zehn Admins, acht Anträge offen: `firmenvorgabe.antraege_voll` für den neunten; ein Admin ersetzt den eigenen Antrag, abgelaufene machen Platz. |
| `socket-eingeschlossen` | Ein Prozess eines Admins in einem Lauf: `firmenvorgabe.partner_eingeschlossen`. |
| `socket-anfrage-zu-gross` | `firmenvorgabe.anfrage_zu_gross`. |
| `socket-anfrage-frist` | `firmenvorgabe.anfrage_frist`. |
| `socket-anfrage-ungueltig` | Basis keine Prüfsumme, Inhalt keine Firmenvorgabe, fremdes Feld, falsche Art: `firmenvorgabe.anfrage_ungueltig`. |
| `socket-veraltet` | Die zweite Anfrage nennt die Basis vor der ersten: `firmenvorgabe.veraltet`. |
| `socket-ladefehler` | Die gültige Datei hat keine lesbare Kontenliste: `firmenvorgabe.ladefehler`. |

#### 15.12.6 Feld `werte` der Firmenvorgabe (Entscheid des Orchestrators, 03.12.2026; OPEN 32 b)

Die Firmenvorgabe trägt die Werte der Ebene `firma` außer `leseklassen` im optionalen Feld `werte`. Seine Form ist die von
`stand.werte.firma` (Abschnitt 15.3): ein Objekt aus Schlüssel des Katalogs und Wert.

```json
{"admins": ["konto-admin"],
 "leseklassen": [{"ebene": "gruppe", "wer": "g-eins", "klasse": "intern"}],
 "werte": {"optionen.lokale_ca": true, "aufsicht.freigabefrist_ms": 120000,
           "effort.grenzen": [{"harness": "copilot", "klasse": "kundendaten", "erlaubt": ["low"]}]}}
```

- **Schlüssel.** Erlaubt ist nur ein Schlüssel des Katalogs (Abschnitt 15.1) mit Bereich `admin`, der auf der Ebene `firma` stehen
  darf. `leseklassen` steht nicht in `werte`, denn das Feld hat einen eigenen Platz (Abschnitt 15.11). Ein unbekannter Schlüssel, ein
  Schlüssel aus dem Bereich `nutzer` und `optionen.herstellerzugang` (auf keiner Ebene setzbar) sind ein Formfehler. Ein Wert `null` ist
  ebenfalls ein Formfehler.
- **Werte je Feldart.** Jeder Wert hat Typ, Werte und Grenzen seiner Zeile im Katalog, wie Stufe 7 von `setzen` (Abschnitt 15.4). Klassen
  und Gruppen kommen aus der Firmendatei (Abschnitt 3.1). Das prüft der Lader in `Firmenvorgabe::stand`, denn die Form allein kennt die
  Klassen nicht.
- **Fail closed.** Ein Formfehler und ein ungültiger Wert sind ein Ladefehler der Firmenvorgabe, `firmenvorgabe.ladefehler` (H4). Es
  entsteht kein Tor, und der Lader lädt keine Admins. Der Schreibhelfer prüft dieselbe Form in H4 und H8 (`vorgabe::admins_der_form`).
- **Ohne Feld** ändert sich nichts. Die Werte der Ebene `firma`, die der Aufrufer in `werte` an `stand` gibt, bleiben, wie sie sind.
- **Stand.** `Firmenvorgabe::stand` legt jeden Schlüssel von `werte` in `stand.werte.firma`. Er ersetzt dort einen gegebenen Wert
  desselben Schlüssels; ein Schlüssel, den die Datei nicht nennt, bleibt. Danach setzt `stand` wie bisher `leseklassen`.
- **Schreibweg (Nachtrag 16.12.2026, G3).** Der Dienst schreibt jeden Schlüssel von `werte` über den Helfer, wie `leseklassen`
  (Abschnitt 15.12, Stufen 0 bis 4 mit 2a). Der Helfer nimmt eine Änderung an `leseklassen` und `werte` an und prüft jeden Wert von
  `werte` nach dem Katalog (H10, `firmenvorgabe.wert_ungueltig`). Eine Änderung an `admins` lehnt er mit `firmenvorgabe.admins_geaendert`
  ab, jeden anderen Schlüssel weiter mit `firmenvorgabe.ausser_leseklassen`. Eine Lockerung braucht einen zweiten Admin (Abschnitt
  15.12.7); der Helfer nimmt sie nur von root und vom Konto des Dienstes an (H10a). Die IT ändert `werte` weiter mit `sudo` oder
  `wb vorgabe`. alt: „Aus der Ansicht gibt es keinen. Der Helfer lehnt eine
  Änderung an `werte` mit `firmenvorgabe.ausser_leseklassen` ab (H10). Im Pilot ändert die IT `werte` mit `sudo` (OPEN 32 c).“
- **Zeile beim Laden.** Die Zeile für das Laden der Firmenvorgabe legt Vertrag 5, Abschnitt 6.10 fest (Arten `vorgabe.geladen` und
  `vorgabe.abgelehnt`; Nachtrag zu Vertrag 5, 04.12.2026); dieser Vertrag baut den Schreiber nicht. Der Dienst schreibt sie beim Start
  (Vertrag `dienst`, Nachtrag 04.12.2026, DI-P3).
- **Folgen.** Der Dienst legt `werte` einer geprüften Firmenvorgabe in `stand.werte.firma`, auch ohne `lauf.stelle`. Ohne
  `lauf.stelle` bleiben nur `admins` und `leseklassen` leer (Vertrag `dienst`, Nachtrag „Arbeitskopie nach E4“, Punkt 3a). Nachtrag 16.12.2026: Der Dienst lädt nach seinem eigenen Schreiben
  neu (Vertrag `dienst`, DI-E2 Punkt 3) und sieht dabei auch eine Änderung der IT. Offen ist im
  Dienst, eine Änderung von `werte` durch die IT ohne eigenes Schreiben mit dem Neuladen zu sehen und den Vergleich nach Vertrag 2, OPEN 17, gegen diese Werte
  zu führen. alt: „Folgen (nicht in diesem Schritt). Der Dienst gibt heute leere `werte` an `stand` (`crates/dienst/src/ebenen.rs`).
  Die Werte der Datei erreichen den Stand damit schon. […]“ Der alte Satz galt nur mit `lauf.stelle`.

**Fälle** in `faelle-vorgabe/<name>.json` mit `erwartet-vorgabe/<name>.json`. Ein Fall nennt `firma` (Klassen und Gruppen),
`zuordnung` (Konto zu Pseudonym), `werte_firma` (die gegebenen Werte der Ebene `firma`) und `firmenvorgabe` (den Inhalt der Datei).
Die Erwartung nennt `code` (`null` oder `firmenvorgabe.ladefehler`), `admins` und `werte_firma` des Stands; mit Code sind beide `null`.
Ohne Code nennt sie die Hinweise des Ladens in `hinweise`, falls es welche gibt; ohne Hinweis fehlt das Feld (OPEN 11).

| Fall | Inhalt |
|---|---|
| `vorgabe-werte-ohne-feld` | Kein Feld `werte`: die gegebenen Werte bleiben, nur `leseklassen` kommt dazu. |
| `vorgabe-werte-leer` | `werte` ist `{}`: dasselbe. |
| `vorgabe-werte-gueltig` | Schalter, Ganzzahl, Grenzen und Klassenliste; ein Wert ersetzt den gegebenen, ein anderer bleibt. |
| `vorgabe-werte-schluessel-fremd` | `optionen.unbekannt`: Ladefehler. |
| `vorgabe-werte-nutzerschluessel` | `aussehen.thema`: Ladefehler. |
| `vorgabe-werte-fest` | `optionen.herstellerzugang`: Ladefehler. |
| `vorgabe-werte-leseklassen` | `leseklassen` in `werte`: Ladefehler. |
| `vorgabe-werte-typ-falsch` | ein Schalter als Text: Ladefehler. |
| `vorgabe-werte-null` | `null` als Wert: Ladefehler. |
| `vorgabe-werte-ausser-grenze` | eine Frist von 0 ms: Ladefehler. |
| `vorgabe-werte-klasse-unbekannt` | eine Grenze mit einer Klasse, die die Firmendatei nicht kennt: Ladefehler. |
| `vorgabe-werte-kein-objekt` | `werte` als Liste: Ladefehler. |
| `vorgabe-admin-unterstrich` | `admins` ist `["_svc", "konto-admin"]`: nur `konto-admin` ist Admin, ein Hinweis `firmenvorgabe.konto_unterstrich` (OPEN 11). |
| `vorgabe-werte-gate` | `gate.sperrliste` und `gate.mcp` gültig (Abschnitt 15.15; Nachtrag 04.12.2026). |
| `vorgabe-werte-gate-aus` | `gate.aus`: Ladefehler, kein neuer Code. |
| `vorgabe-werte-gate-erlauben` | `gate.erlauben`: Ladefehler. |
| `vorgabe-werte-gate-ungueltig` | `gate.sperrliste` mit einem Doppel: Ladefehler. |
| `vorgabe-werte-kosten` | `kosten.preise` und `kosten.mitschreiben` gültig (Abschnitt 15.16; Nachtrag 04.12.2026). |
| `vorgabe-werte-kosten-ungueltig` | `kosten.preise` mit `einheit` 10: Ladefehler. |
| `vorgabe-werte-kosten-schalter-text` | `kosten.mitschreiben` als Text: Ladefehler. |
| `vorgabe-werte-modellklassen` | `modellklassen` gültig, auch die höchste Klasse für ein Modell (Abschnitt 15.20; Nachtrag 04.12.2026). |
| `vorgabe-werte-modellklassen-ungueltig` | `modellklassen` mit einer Klasse außerhalb von `klassen`: Ladefehler. |
| `vorgabe-werte-modellklassen-null` | `modellklassen` ist `null`: Ladefehler. |
| `vorgabe-werte-modellfreigabe` | `modellfreigabe` gültig, ein Anbieter mit `sofort` und ein Modell mit `freigegeben` `true` (Abschnitt 15.25; Nachtrag A196). |
| `vorgabe-werte-modellfreigabe-ungueltig` | `modellfreigabe` mit `neue_modelle` außerhalb von `sofort` und `nach_freigabe`: Ladefehler. |
| `vorgabe-werte-modellfreigabe-null` | `modellfreigabe` ist `null`: Ladefehler. |
| `vorgabe-werte-modellfreigabe-feld-unbekannt` | ein Modell in `modellfreigabe` mit einem fremden Feld: Ladefehler (Entscheid des Orchestrators, 18.12.2026). |
| `vorgabe-werte-modellfreigabe-anbieter-feld-unbekannt` | ein Anbieter in `modellfreigabe` mit einem fremden Feld: Ladefehler (Entscheid des Orchestrators, 18.12.2026). |
| `vorgabe-werte-modellfreigabe-paket` | `werte` der Vorlage der Firmenvorgabe im Paket, unverändert aus `rust/paket/ubuntu-26.04-x64/firmenvorgabe.json`: gültig (Entscheid des Orchestrators, 18.12.2026). |
| `vorgabe-werte-auswertung` | `kosten.auswertung`, `kosten.budgets` und `kosten.kunden` gültig (Abschnitt 15.18; Nachtrag 04.12.2026). |
| `vorgabe-werte-auswertung-budget-ungueltig` | ein Budget mit `projekt` und `kunde` zugleich: Ladefehler. |
| `vorgabe-werte-auswertung-kunden-ungueltig` | ein Kunde ohne Kennungsform in `kosten.kunden`: Ladefehler. |
| `vorgabe-werte-pflichten` | die fünf Schlüssel der Betreiberpflichten gültig in `werte` (Abschnitt 15.19.1). |
| `vorgabe-werte-pflichten-ungueltig` | `export_tor.entwurf_sperrt` als Text: Ladefehler. |

Die Crate `regelebenen` liest den Ordner im Außentest (`tests/faelle.rs`, `faelle_vorgabe`); `pruefen.py` prüft Paarung, Felder, Codes und
dass kein Ergebnis ein Konto nennt.

#### 15.12.7 Lockerung braucht einen zweiten Admin (Entscheid des Orchestrators, 16.12.2026, G4; Nachtrag 16.12.2026)

Eine Änderung von `leseklassen` oder eines Werts von `werte` aus der Ansicht, die die Ebene `firma` lockert, braucht einen zweiten
Admin. Der Weg der IT über `sudo` oder `wb vorgabe` mit Systemrechten bleibt allein möglich; er geht nicht durch Stufe 2a. alt: „Eine
Änderung eines Werts von `werte` aus der Ansicht“; `leseklassen` seit dem zweiten Teil des Nachtrags 16.12.2026 (OPEN 35 b).

- **Entscheidung.** Die reine Funktion `katalog::lockert_firma(eintrag, alt, neu)` entscheidet je Feldart. `alt` ist der Wert der
  Ebene `firma` im Stand vor der Änderung, `neu` der neue Wert; ein fehlender Wert und `null` stehen für die Vorgabe des Katalogs. Ein
  gleicher Wert lockert nie. Was die Funktion nicht entscheiden kann, gilt als Lockerung (fail closed).

  | Feldart, Schlüssel | Lockert, wenn |
  |---|---|
  | Schalter, die einschalten strenger macht: `kosten.mitschreiben`, `optionen.entwurfsmarkierung`, `optionen.inventar`, `export_tor.entwurf_sperrt` | der Wert auf `false` geht |
  | Schalter, die einschalten lockert: `optionen.copilot_ohne_rueckfrage`, `optionen.herabstufen`, `optionen.lokale_ca`, `optionen.copilot_telemetrie` | der Wert auf `true` geht |
  | Fristen `aufsicht.freigabefrist_ms`, `aufsicht.einloesefrist_ms` | der Wert größer wird |
  | Klassenlisten `harnesses` und `modelle` (Schlüssel je Klasse) | eine Klasse von `alt` in `neu` fehlt, oder ein Eintrag einer Klasse erlaubt mehr |
  | `gate.sperrliste` | ein Eintrag geht |
  | `gate.mcp` | ein Server kommt dazu |
  | `modellklassen` | ein Paar, eine Klasse kommt dazu, oder ein Eintrag geht |
  | `modellfreigabe` (`katalog::freigegeben_in`, Nachtrag A196) | ein Paar oder ein Anbieter aus `alt` oder `neu` ist nach `neu` frei und nach `alt` nicht (Eintrag des Paars, sonst des Anbieters, sonst `nach_freigabe`) |
  | `kosten.budgets` | ein Budget fehlt, oder eine Grenze steigt |
  | `leseklassen` (`katalog::leseklassen_lockert`, Nachtrag 16.12.2026) | ein Eintrag von `neu` steht nicht genau so in `alt` (ein neuer Leser oder eine andere Klasse), oder ein Eintrag einer Person aus `alt` fehlt in `neu`, während in `neu` eine Gruppe liest |
  | jeder andere Schlüssel, etwa `optionen.copilot_eingeschraenktes_token`, `kosten.auswertung`, `kosten.preise`, `kosten.kunden`, `effort.grenzen` und die Pflege des Inventars | jede Änderung (unentscheidbar) |

- **Stufe 2a im Dienst.** Nach Stufe 2 und vor Stufe 3 (Abschnitt 15.12.3). Nennt der Stand weniger als zwei Admins:
  `ebenen.lockerung_ein_admin`; die Ansicht nennt dazu den Weg der IT. Sonst `ebenen.lockerung_ohne_bestaetigung`, solange die
  Bestätigung nicht gebaut ist. Seit dem dritten Teil des Nachtrags ist sie im Helfer gebaut; der Dienst stellt den Antrag erst im
  Folgeschritt (unten, „Weg über den Dienst“), bis dahin bleibt der zweite Code. Die Zeile heißt `regel.abgelehnt` mit dem Code; der Helfer wird nicht angesprochen, die Datei bleibt
  byte-gleich. `leseklassen` geht seit dem zweiten Teil des Nachtrags durch Stufe 2a, mit Pseudonymen auf beiden Seiten. alt:
  „`leseklassen` geht nicht durch Stufe 2a (OPEN 35).“
- **Regel für `leseklassen` (Entscheid des Orchestrators, 16.12.2026, zu OPEN 35 b; Nachtrag 16.12.2026).** Eine höhere Klasse oder ein
  neuer Leser ist eine Lockerung. Die Regel folgt der für Klassenlisten: Ein neues Element lockert, eines, das geht, verschärft. Element
  ist hier ein Leser mit seiner Klasse. Zwei Abweichungen, beide begründet aus Abschnitt 15.11:
  - Die Ordnung der Klassen und die Mitglieder der Gruppen stehen in der Firmendatei, die der Helfer nicht kennt. Jede andere Klasse
    eines Lesers gilt darum als höher (fail closed), auch eine niedrigere. Der Helfer und der Dienst entscheiden so mit derselben
    Funktion gleich.
  - Der eigene Eintrag gilt vor den Gruppen, auch nach unten (F2). Fehlt er, liest die Person nach der höchsten Klasse ihrer Gruppen.
    Ein Eintrag einer Person, der geht, lockert darum, sobald in `neu` eine Gruppe liest; ohne lesende Gruppe liest die Person nichts
    mehr, und das verschärft. Ein Eintrag einer Gruppe, der geht, verschärft immer.
- **Bestätigung am Helfer (Entscheid des Orchestrators, 16.12.2026, zu OPEN 35 g, Weg 2; gebaut, Nachtrag 16.12.2026, dritter
  Teil).** Nach dem Muster des Antragswegs der Stelle (Vertrag 6, Fassung 2, Abschnitt 4.5), aber am Helfer statt im Dienst. alt:
  „**Bestätigung (Form, nicht gebaut; OPEN 35).** Nach dem Muster des Antragswegs der Stelle (Vertrag 6, Abschnitt 4.5): Der erste Admin
  stellt einen Antrag mit Schlüssel, altem und neuem Wert und Basis. Der Dienst hält ihn mit einer Kennung und einer Frist, ohne den
  Helfer. Ein anderer Admin (anderes Pseudonym) bestätigt ihn mit der Kennung. Erst dann prüft der Dienst die Stufen 0a bis 2a neu, gegen
  den dann gültigen Stand, und reicht die Datei an den Helfer. Die Zeile trägt `antrag` und `zweiter`. Ein abgelaufener Antrag, eine
  geänderte Basis und eine Bestätigung durch denselben Admin lehnt der Dienst ab.“ Grund der Änderung: Der Dienst läuft unter dem Konto
  der Person, und der Helfer könnte seine Bestätigung nicht von einem anderen Prozess dieses Admins trennen (Abschnitt 15.12.3, „Wer als
  Dienst gilt“).
  - **Ablauf.** (1) Admin A schickt `Beantragen` mit der ganzen neuen Datei und ihrer Basis (Abschnitt 15.12.2). Der Helfer prüft H1 bis
    H10 wie für `Ersetzen` und dann H10b. Er schreibt nichts und antwortet mit Kennung, `neu` und `bis_ms`. (2) Admin B holt mit
    `Offene` die offenen Anträge mit ihrem Inhalt. (3) B schickt über eine eigene Verbindung `Bestaetigen` mit Kennung, Basis und `neu`.
    Der Helfer prüft H1 bis H8 und H10c, danach H10 mit dem Inhalt des Antrags, und ersetzt die Datei mit H11 und H12.
  - **Was der Helfer misst.** Beide Partner misst er selbst am Socket (`SO_PEERCRED`), je Verbindung; die uid von A hält er mit dem
    Antrag. Kein Feld einer Anfrage nennt eine Person. Die beiden uids sind verschieden (H10c), und beide sind uids eines Kontos der
    Kontenliste der gültigen Datei: B in H5, bevor ein Byte gelesen ist, A in H10c. Auch B läuft nicht in einem Lauf (H2).
  - **Wo der Antrag liegt.** Nur im Speicher des Helfers, nie in einer Datei und nie in der Firmenvorgabe. Gründe: (a) Der Helfer läuft
    dauerhaft und bearbeitet eine Verbindung nach der anderen (Abschnitt 15.12.1); für eine Frist von 10 Minuten reicht der
    Speicher. (b) Eine Datei mit `0600` im Ordner des Helfers bräuchte einen zweiten Namen dort und neue Fehlerfälle: Teilschreiben,
    Austausch, ein Rest nach einem Absturz. Ein verlorener Antrag dagegen ist fail closed. (c) Die Firmenvorgabe bleibt `0644` und
    nennt nie einen Antrag (G2). Folge: Ein Neustart oder ein Upgrade des Helfers verwirft jeden offenen Antrag, und A stellt ihn neu.
  - **Kennung.** `an-<Start des Helfers in ms>-<laufende Nummer ab 1>`, wie `an-<laden_ms>-<n>` der Stelle. Der Start in der Kennung
    verhindert, dass eine Kennung eines früheren Laufs wiederkommt. Die Kennung ist kein Geheimnis; die Bestätigung bindet über `basis`
    und `neu` an genau diesen Inhalt.
  - **Frist.** 600 000 ms ab dem Antrag, fest im Helfer (`antrag::FRIST_MS`). Das ist die Vorgabe von `antrag_frist_ms` des
    Antragswegs der Stelle (`spec/stelle/fassung2/README.md`, Vorgabe 600 000); der Helfer liest die Einstellungen der Stelle nicht. Ein Antrag gilt,
    solange die Uhr unter `bis_ms` steht; zu `bis_ms` selbst ist er abgelaufen, wie bei der Stelle. Die Uhr ist die Systemuhr in ms seit
    1970 (`antrag::jetzt_ms`); eine Uhr vor 1970 lässt jeden Antrag sofort ablaufen (fail closed). Ein Test setzt die Uhr über eine Naht
    (`helfer::bearbeiten_mit`, Parameter `uhr`).
  - **Einmal und Verfall.** Ein Antrag wird höchstens einmal geschrieben. Er endet: (a) mit der ersten Bestätigung, die H10c besteht,
    auch wenn danach H10, H11 oder H12 scheitert; (b) mit `firmenvorgabe.antrag_abgelaufen`, `firmenvorgabe.antrag_veraltet` und
    `firmenvorgabe.antragsteller_nicht_admin`; (c) mit einem neuen Antrag desselben Admins, denn je Admin gibt es einen; (d) beim
    nächsten `Beantragen`, wenn seine Frist abgelaufen ist oder seine Basis nicht mehr die Datei ist; (e) mit dem Ende des Helfers. Nach
    `firmenvorgabe.eigene_bestaetigung` und `firmenvorgabe.antrag_anders` bleibt er offen. Höchstens 8 Anträge anderer Admins sind offen
    (`antrag::ANTRAEGE_MAX`); das begrenzt den Speicher auf etwa 8 MiB (hergeleitet aus der Grenze von H6).
  - **Codes.** H10b: `firmenvorgabe.antrag_ohne_lockerung`, `firmenvorgabe.antraege_voll`. H10c: `firmenvorgabe.antrag_unbekannt`,
    `firmenvorgabe.antrag_abgelaufen`, `firmenvorgabe.eigene_bestaetigung`, `firmenvorgabe.antrag_anders` (die sha256 passt nicht),
    `firmenvorgabe.antrag_veraltet` (die Basis ist veraltet), `firmenvorgabe.antragsteller_nicht_admin`. Ein bestätigender Partner, der
    nicht in `admins` steht, bekommt `firmenvorgabe.partner_nicht_admin` aus H5, vor dem ersten Byte der Anfrage. Ein eigener Code für
    ihn entsteht nicht, weil der Helfer die Art vor H5 nicht kennt.
  - **Journal.** `werkbank-vorgabe: beantragt: <kennung>`, `werkbank-vorgabe: bestaetigt und ersetzt: <kennung>` und
    `werkbank-vorgabe: offene`; jede Ablehnung wie bisher `werkbank-vorgabe: abgelehnt: <code>`. Kein Konto, keine uid, kein Inhalt. Das
    Verfallen schreibt keine eigene Zeile (OPEN 35 j).
  - **Grenze (gemessen ist nur eine uid).** Der echte Sockettest läuft mit einer uid. A und B sind dort derselbe Partner, und der Test
    zeigt `firmenvorgabe.eigene_bestaetigung` über den gemessenen Partner. A und B mit zwei echten uids braucht eine Wegwerf-VM mit zwei Konten;
    bis dahin prüfen die Tests diesen Weg über die Schicht des Tests (`Partner { uid }`).
- **Weg über den Dienst (beschrieben, nicht gebaut; Folgeschritt mit the maintainers).** Der Dienst ändert dafür Stufe 2a und bekommt zwei
  Ereignisse. Form der Ereignisse, der Nachrichten und der Zeilen legt der Folgeschritt in Vertrag `dienst`, Vertrag 3 und Vertrag 5 fest;
  hier steht nur der Weg.
  - **Stellen.** Lockert eine Änderung und nennt der Stand mindestens zwei Admins, schickt der Dienst statt der Ablehnung
    `ebenen.lockerung_ohne_bestaetigung` die Anfrage `Beantragen`. Er baut die Datei wie in Stufe 4 und verbindet sich unter dem Konto
    der Person; der Helfer misst so die uid von A. Die Ansicht bekommt Kennung und `bis_ms`. Vorschlag für die Zeile nach Vertrag 5: eine
    Zeile mit `antrag` und dem Pseudonym von A, ohne Wert. Mit weniger als zwei Admins bleibt `ebenen.lockerung_ein_admin`.
  - **Anzeigen.** Der Dienst eines Admins fragt `Offene`, wenn die Verwaltung aufgeht und nach jedem eigenen Schreiben. Er zeigt jeden
    Antrag mit Schlüssel, altem und neuem Wert, berechnet aus `inhalt` gegen die gültige Datei, und mit dem Antragsteller. Ein Konto steht
    dabei nur so, wie Abschnitt 15.13 es einem Admin erlaubt. Den eigenen Antrag zeigt er ohne Knopf zum Bestätigen und mit der Frist.
  - **Bestätigen.** Ein Ereignis der Ansicht mit der Kennung. Der Dienst prüft die Stufen 0 bis 2 erneut gegen den dann gültigen Stand,
    schickt `Bestaetigen` mit `basis` und `neu` aus `Offene` und gibt den Code der Antwort unverändert weiter. Nach der Antwort ohne Code
    lädt er neu (Vertrag `dienst`, DI-E2 Punkt 3). Die Zeile trägt `antrag` und `zweiter`. Entscheiden tut der Helfer; die Prüfung im
    Dienst ist nur die frühe Antwort an die Ansicht.
- **Grenze beim Helfer (Entscheid des Orchestrators, 16.12.2026; Nachtrag 16.12.2026).** Der Helfer nimmt eine Lockerung nur von zwei
  Partnern an: vom Dienst, der Stufe 2a geprüft hat, oder von root (uid 0). Erkannt wird das am Partner des Sockets, am Konto des Dienstes
  oder an uid 0 (Abschnitt 15.12.3, „Wer als Dienst gilt“). Jeder andere Admin darf über den Socket nur verschärfen; eine Lockerung von
  ihm lehnt der Helfer mit `firmenvorgabe.lockerung_nicht_befugt` ab (H10a). Grund: Sonst lockert ein einzelner Admin ohne Root am Dienst
  vorbei, und G4 wäre wirkungslos. Unter Linux ist root der Weg der IT nach G4. alt: „**Rest (hergeleitet).** Der Helfer prüft keine
  Lockerung. Ein Prozess eines Admins außerhalb eines Laufs kann über den Socket weiter allein lockern, wie beim Rest in Abschnitt
  15.12.3.“
- **Tests.** `rust/crates/regelebenen/tests/lockerung.rs`; die Fälle `schreiben-lockerung-*` und `socket-lockerung-*` in Abschnitt
  15.12.5; im Helfer `tests/ablauf.rs` (`lockerung_nur_von_root_oder_dem_dienst`) und `tests/socket.rs`
  (`lockerung_ueber_den_socket_nur_fuer_root_oder_den_dienst`, echter Socket mit gemessenem Partner); im Dienst
  `eine_lockerung_von_leseklassen_ohne_zweiten_admin_ist_abgelehnt`. alt: ohne die Fälle `socket-lockerung-*` und die Tests von
  Helfer und Dienst. Für die Bestätigung (Nachtrag 16.12.2026, dritter Teil): die Fälle `socket-bestaetigung-*`,
  `socket-antrag-ohne-lockerung` und `socket-antraege-voll`; im Helfer `tests/bestaetigung.rs` (je Code ein Test mit Gegenprobe, die
  Uhr über die Naht), `src/antrag.rs` (Frist, Kennung, Höchstzahl), `src/form.rs` (`form_der_arten`) und `tests/socket.rs`
  (`antrag_und_eigene_bestaetigung_ueber_den_socket`, echter Socket mit einer uid).

### 15.13 Konto in der Ansicht der Admins (Entscheid des Orchestrators, 27.11.2026; schließt OPEN 23)

Admins sehen in der Ansicht das Konto; ins Protokoll kommt nur das Pseudonym. `sicht` liefert weiter nur Pseudonyme (S10). Die
Ersetzung ist eine Pflicht des Dienstes, kein Ergebnis von `sicht`:

- Der Dienst baut die Nachricht `Einstellungen` aus `sicht(stand, wer)`. Ist `wer` Admin (`stand.admins`), setzt er in `werte` an
  jede Stelle eines Pseudonyms das Konto aus seiner Zuordnung. Im Pilot sind das nur die Einträge von `leseklassen` mit
  `ebene: nutzer`. Ein Pseudonym ohne Konto in der Zuordnung bleibt stehen.
- Für einen Betrachter, der kein Admin ist, ersetzt der Dienst nie etwas. Er sieht seinen eigenen Eintrag mit seinem Pseudonym.
- Die Liste der Admins steht in keiner Nachricht, auch nicht in der an einen Admin.
- Ein Admin gibt in der Ansicht Konten ein. Der Dienst ordnet sie vor `setzen` zu (Abschnitt 15.2, Stufe 0 in Abschnitt 15.12).
- Zeile, Prüfsummen, Stand, `setzen` und `sicht` nennen nie ein Konto.

Beispiel: Die Firmenvorgabe enthält `{"ebene": "nutzer", "wer": "konto-nutzer", "klasse": "oeffentlich"}`, die Zuordnung
`konto-nutzer` zu `ps_00000000000000000000000000000c01`. `sicht` liefert für jeden Betrachter
`{"ebene": "nutzer", "wer": "ps_00000000000000000000000000000c01", "klasse": "oeffentlich"}`. Der Admin `konto-admin` erhält in
`Einstellungen` `"wer": "konto-nutzer"`. Der Nutzer `konto-nutzer` erhält `"wer": "ps_00000000000000000000000000000c01"`.

| Fall in `faelle-schreiben/` | Inhalt |
|---|---|
| `konto-admin-sieht` | Ein Admin erhält in `Einstellungen` das Konto an der Stelle des Pseudonyms, `admin: true`. |
| `konto-nutzer-sieht-keins` | Zwei Nutzer erhalten ihren Eintrag mit Pseudonym oder eine leere Liste, `admin: false`. |
| `konto-zeile-ohne-konto` | Ein Admin schreibt eine Liste mit Konten; `handelnd`, `alt` und `neu` der Zeile nennen nur Pseudonyme. |

### 15.14 Lader der Einstellungsdatei (Entscheid des Orchestrators E4, 03.12.2026; Vertrag 2, OPEN 11 und 12)

Der Lader schreibt den Block `effort` und die Optionen des Pilots aus der Ebene `firma` in die Einstellungsdatei von Vertrag 2, in eine
Datei der Fassung 3 dazu den wirksamen Wert von `optionen.herabstufen` (OPEN 17). Gebaut ist die reine Funktion
`einstellungsdatei::schreiben(datei, stand, wer)` im Crate `regelebenen`. Sie nimmt die Bytes der gelesenen Datei, den Stand der Ebenen
(Abschnitt 15.3) und das Pseudonym der Person der Datei oder keines (`wer`, Punkt `optionen.herabstufen`). Sie gibt die Bytes der neuen
Datei zurück. Sie öffnet keine Datei und ruft keinen Dienst. alt: „Gebaut ist die reine Funktion `einstellungsdatei::schreiben(datei,
stand)` im Crate `regelebenen`. Sie nimmt die Bytes der gelesenen Datei und den Stand der Ebenen (Abschnitt 15.3) und gibt die Bytes der
neuen Datei zurück.“

- **Eingabe.** Die Datei muss die Prüfung von Vertrag 2 bestehen (Crate `einstellungen`, `lesen`) und Fassung 2 oder 3 sein. Eine Datei
  der Fassung 1 kennt weder `effort` noch `harness` und ist ein Fehler. Die Werte kommen aus `stand.werte.firma`; nach Abschnitt 15.12.6
  stehen dort auch die Werte des Felds `werte` der Firmenvorgabe. Nur `optionen.herabstufen` liest dazu die Ebenen der Person `wer`
  (Gruppe und Nutzer). Der Lader gibt die Datei in ihrer Fassung zurück. alt: „Die Datei muss die Prüfung von Vertrag 2 bestehen (Crate
  `einstellungen`, `lesen`) und Fassung 2 sein.“
- **Abbildung.**

  | Schlüssel der Ebene `firma` | Feld von Vertrag 2 | ohne Wert oder „aus“ | mit Wert oder „an“ |
  |---|---|---|---|
  | `effort.grenzen` | Block `effort` | Der Block fehlt; kein Effort ist wählbar. | `{"grenzen": <wert>}`; ein Block der Datei wird ersetzt. |
  | `optionen.copilot_ohne_rueckfrage` | `harness.copilot.werkzeuge_ohne_rueckfrage` | die leere Liste, wo der Eintrag `copilot` steht | die Liste der Datei bleibt |
  | `optionen.copilot_telemetrie` | `routen[].netzziele` | Jedes Ziel mit einem Host der geschlossenen Liste von Vertrag 2, OPEN 12 (`telemetry.individual.githubcopilot.com`, `telemetry.business.githubcopilot.com`) fehlt, in jeder Route. alt: nur `telemetry.individual.githubcopilot.com` | Die Ziele der Datei bleiben. |
  | `optionen.herabstufen` (wirksamer Wert für `wer`, nur Fassung 3) | `herabstufen` | `{"an": false}` | `{"an": true}` |

  Die Abbildungen von `effort`, `optionen.copilot_ohne_rueckfrage` und `optionen.copilot_telemetrie` gelten in Fassung 2 und 3 gleich.

- **Nur verengen.** Der Lader fügt kein Ziel und kein Werkzeug hinzu. Eine Option „an“ lässt gelten, was die Datei schon trägt (E5,
  Vertrag 2, Abschnitt „Vorgabe der Firma für die Netzziele“, Punkt „Werte der Admins“). Alle anderen Felder bleiben, wie sie sind.
- **Ausgabe.** Die neue Datei ist RFC 8785 mit einem Zeilenende am Schluss. Sie muss wieder die Prüfung von Vertrag 2 bestehen.
- **Fail closed.** Jeder Fehler gibt keine Datei zurück; der Aufrufer behält die alte.

  | Code | Wann |
  |---|---|
  | `ebenen.datei_ungueltig` | Die gelesene Datei besteht Vertrag 2 nicht; dazu der Code der niedrigsten Stufe, etwa `einst.fassung_unbekannt`. |
  | `ebenen.datei_fassung` | Die gelesene Datei ist gültig, aber Fassung 1. |
  | `ebenen.firmenwert_ungueltig` | Ein Wert der drei Schlüssel, in Fassung 3 auch von `optionen.herabstufen`, verletzt auf der Ebene `firma` seine Zeile im Katalog (Stufe 7 von 15.4) oder ist `null`; dazu der Schlüssel. alt: „Ein Wert der drei Schlüssel verletzt seine Zeile im Katalog (Stufe 7 von 15.4) oder ist `null`; dazu der Schlüssel.“ |
  | `ebenen.datei_nicht_tragbar` | Die neue Datei besteht Vertrag 2 nicht, etwa eine Grenze mit einer Klasse, die die Datei nicht kennt; dazu der Code der Stufe. Der Wert wird nicht still verworfen. |

- **Draußen bleiben** die drei Optionen ohne Feld in Vertrag 2: `optionen.lokale_ca` (OPEN 18),
  `optionen.copilot_eingeschraenktes_token` (OPEN 20) und `optionen.herstellerzugang` (OPEN 21). Ihr Feld folgt mit dem Bau ihres
  Gegenstücks; der Lader schreibt sie nicht in diese Datei.
- **`optionen.herabstufen`** (OPEN 17) hat das Feld `herabstufen` in Fassung 3 von Vertrag 2 (`rust/spec/einstellungen/README.md`,
  Abschnitt „Fassung 3“, Feld `herabstufen`). Der Lader schreibt `{"an": <wirksamer Wert>}` nach `aus_strenger` nur in eine Datei der
  Fassung 3, dort immer, auch mit `an: false`; ein Feld der Datei wird ersetzt. Eine Datei der Fassung 2 bleibt ohne das Feld, und
  Herabstufen bleibt aus; der Lader hebt sie nicht auf Fassung 3 (Vertrag 2, OPEN 19). Ein Wert der Ebene `firma` für diese Option wirkt
  auf eine Datei der Fassung 2 nicht, auch kein ungültiger. Gebaut (04.12.2026).
  - Der wirksame Wert ist der Wert der Sicht `sicht(stand, wer)` (Abschnitt 15.5) für die Person `wer`: die Ebene `firma`, die Gruppe
    von `wer` und die Ebene von `wer`. Eine Ebene unter der Firma kann ihn nur ausschalten; die Vorgabe ist `false`. Nur der Wert `true`
    ergibt `an: true`.
  - Ohne Person (`wer` fehlt) ist `an: false` (fail closed): Die Ebenen einer unbekannten Person könnten den Wert ausschalten.
  - Der Dienst kennt beim Start kein Pseudonym der Person seiner Datei und ruft den Lader heute ohne Person; in Fassung 3 schreibt er
    darum `an: false`.

  alt: „Gebaut ist das noch nicht: Das Crate `einstellungen` liest heute nur Fassung 1 und 2. Der Bau folgt mit Fassung 3.“ und „Der
  Lader schreibt `{"an": <wirksamer Wert>}` nach `aus_strenger` nur in eine Datei der Fassung 3, dort immer.“ Davor
  alt: „Draußen bleiben die vier Optionen ohne Feld in Vertrag 2: `optionen.herabstufen` (OPEN 17), `optionen.lokale_ca` (OPEN 18),
  `optionen.copilot_eingeschraenktes_token` (OPEN 20) und `optionen.herstellerzugang` (OPEN 21). Ihr Feld folgt mit dem Bau ihres
  Gegenstücks; der Lader schreibt sie nicht in diese Datei.“
- **Nicht in diesem Schritt.** Das Feld `leseklassen` der Fassung 3 baut dieser Schritt nicht; ein Feld `leseklassen` der Datei bleibt, wie es ist. Den Aufruf im Dienst und das Schreiben der Arbeitskopie regelt der
  Vertrag `dienst`, Nachtrag „Arbeitskopie nach E4“ (gebaut am 03.12.2026). alt: „Den Aufruf im Dienst (`crates/dienst`), das Schreiben
  der Arbeitskopie auf die Platte und das Feld `leseklassen` der Fassung 3 baut dieser Schritt nicht.“ Die Fristen der Freigabe (15.1.2, OPEN 31) schreibt der Lader noch nicht.
- **Fälle.** Die Tests des Moduls lesen die Vorführdatei (`rust/spec/einstellungen/vorfuehrung.json`) und den Fall
  `gueltig-fassung-1`: keine Option, beide Optionen an, der Effort aus der Ebene `firma`, ein ungültiger Wert, ein Wert, den die
  Datei nicht tragen kann, eine Datei der Fassung 1, eine Datei außerhalb von Vertrag 2 und das Telemetrie-Ziel in zwei Routen.
  Zu `optionen.herabstufen` (die Vorführdatei als Fassung 3):

  | Test in `einstellungsdatei.rs` | Inhalt |
  |---|---|
  | `version_3_without_a_value_is_off` | Ohne Wert `an: false`, mit und ohne Person; ein Feld `an: true` der Datei wird ersetzt; die übrigen Abbildungen wie in Fassung 2. |
  | `company_on_and_no_lower_level_off_is_on` | Firma `true` und keine tiefere Ebene `false`: `an: true`; `false` einer anderen Gruppe oder Person wirkt nicht; ohne Person `an: false`. |
  | `company_on_and_a_lower_level_off_is_off` | Firma `true` und Gruppe oder Nutzer `false`: `an: false`; eine Person außerhalb der Gruppe behält `true`. |
  | `company_off_and_a_lower_level_on_stays_off` | Firma `false` oder ohne Wert und eine tiefere Ebene `true`: `an: false`. |
  | `version_2_stays_without_the_field_and_byte_equal` | Fassung 2 bleibt ohne Feld und Byte für Byte gleich, auch mit Firma `true` oder einem ungültigen Wert. |
  | `version_3_keeps_its_leseklassen` | Ein Feld `leseklassen` der Datei bleibt; gleiche Eingabe, gleiche Bytes. |
  | `an_invalid_value_of_herabstufen_is_an_error_in_version_3` | Text, `null`, Zahl, Objekt: `ebenen.firmenwert_ungueltig`. |
  | `a_file_of_version_1_is_an_error_also_with_a_person` | Fassung 1: `ebenen.datei_fassung`. |

  `a_file_that_fails_contract_2_is_an_error` erwartet für Fassung 3 eine neue Datei und für Fassung 4 `ebenen.datei_ungueltig`. alt:
  „Fassung 3: `ebenen.datei_fassung`“. `the_options_without_a_field_stay_out` prüft die drei Optionen ohne Feld auch in Fassung 3.

### 15.15 Regeldatei des Gate (Auftrag G7 und Entscheide des Orchestrators, 04.12.2026; Form: the maintainers zu G7, 04.12.2026)

Der Lader baut aus den Ebenen Firma, Gruppe und Nutzer die wirksame Regeldatei des Gate (Vertrag `gate`, `rust/spec/gate/README.md`,
Abschnitt 5.4, „Regeldatei Fassung 1“). Das Gate liest nur diese Datei. Vertrag 2 trägt dafür kein Feld; sein Abschnitt „Block `gate`“
verweist hierher (Entscheid E1: eine Quelle, wirkt auch mit dem Profil der Fassung 2).

- **Funktion.** `regelebenen::gate::regeldatei(stand, wer) -> Result<Vec<u8>, Gatefehler>` im Crate `regelebenen`, Modul `gate`. Sie
  öffnet keine Datei und ruft keinen Dienst. Ort und Bindung in der Sitzung legt G4 im Vertrag `gate` fest (OPEN 33).
- **Eingabe.** Der Stand (Abschnitt 15.3) und das Pseudonym der Person (`wer`, wie Abschnitt 15.14) oder keines. Ohne Person zählt nur
  die Ebene `firma`.
- **`sperrliste`.** Die Vereinigung von `gate.sperrliste` über die Ebene `firma`, jede Gruppe, die `wer` in `stand.gruppen` nennt, und
  die Ebene von `wer` (Feldart `vereinigung`, Abschnitt 5.2). Entdoppelt wird byte-genau, ohne Normalisierung: `git push` und
  `git  push` bleiben zwei Texte. Eine andere Gruppe und eine andere Person zählen nicht.
- **`mcp`.** `gate.mcp` der Ebene `firma` (Feldart `nur_firma`). Ein Wert auf einer Gruppe oder einer Person wirkt nicht, auch kein
  ungültiger. Server je Gruppe kommen nach dem Pilot (E2).
- **Feste Vorgabe (F2).** Die Datei trägt nur die Einträge der Ebenen, nicht die feste Vorgabe des Gate (`rm -rf /`, `rm -fr /`, `sudo`,
  `su`). Das Gate vereinigt sie selbst (Vertrag `gate`, Abschnitt 5.4, „Nur verschärfen“). Ein `sudo` in einer Ebene schadet nicht.
- **Person in mehreren Gruppen.** Nach Stufe 14 (`ebenen.nutzer_mehrfach`) steht eine Person in höchstens einer Gruppe. Nennt ein Stand
  sie trotzdem in mehreren, vereinigt die Regeldatei alle diese Gruppen: strenger statt einer Auswahl. `sicht` nimmt wie für jeden
  Schlüssel die erste Gruppe (Abschnitt 15.5) (hergeleitet).
- **Ausgabe (F1).** RFC 8785 mit den Schlüsseln `fassung`, `mcp` und `sperrliste`, ohne Leerraum, mit einem Zeilenende am Schluss.
  `fassung` ist `1`. Beide Listen stehen byte-genau aufsteigend sortiert und ohne Doppel; im Gate ist „ohne Doppel“ für `mcp` Pflicht.
  Leere Ebenen ergeben `{"fassung":1,"mcp":[],"sperrliste":[]}` mit Zeilenende. Gleiche Eingabe, gleiche Bytes.
- **Grenzen (F3).** `sperrliste` höchstens 256 Texte zu je höchstens 256 Byte, `mcp` höchstens 64 Schlüssel, die Datei höchstens 1 MiB
  (1 048 576 Byte). Die Grenze von 256 Einträgen gilt für die Vereinigung; ein Doppel zählt einmal. Die Grenze je Eintrag und die von
  `mcp` hält schon jede Ebene (Stufe 7 von 15.4, Zeilen des Katalogs). Überschreiten kann darum nur die Zahl der Einträge der
  Vereinigung.
- **1 MiB ist unerreichbar.** Die größte mögliche Datei hat 136 165 Byte, rund 13 % von 1 MiB (gerechnet; im Test
  `one_mib_is_out_of_reach` mit dieser Datei gemessen). Rechnung: 39 Byte Rahmen mit Zeilenende, für `mcp` 64 × 66 + 63 = 4 287 Byte,
  für `sperrliste` 256 × 514 + 255 = 131 839 Byte (jedes der 256 Byte eines Eintrags maskiert als `\"` oder `\\`, dazu zwei
  Anführungszeichen und die Kommas). Die Funktion prüft die Größe darum nicht eigens. Eine solche Prüfung wäre nie wahr; ein Mutant
  darin bliebe unentdeckbar. Die Referenz in `bau-faelle.py` prüft sie trotzdem.
- **Fail closed.** Jeder Fehler gibt keine Datei zurück; der Dienst startet die Sitzung dann nicht (F3). Der Lader kürzt nie eine Liste.

  | Code | Wann |
  |---|---|
  | `ebenen.wert_ungueltig` | Ein Wert von `gate.sperrliste` auf einer gelesenen Ebene oder von `gate.mcp` auf der Ebene `firma` verletzt seine Zeile im Katalog (Stufe 7 von 15.4) oder ist `null`; dazu der Schlüssel (`Gatefehler::Wert`). `setzen` speichert so einen Wert nie. |
  | `ebenen.gate_zu_gross` | Die Vereinigung von `gate.sperrliste` hat mehr als 256 Einträge (`Gatefehler::ZuGross`). Neu (the maintainers zu G7, F3). |

- **Kein Schalter.** Kein Schlüssel schaltet das Gate ab oder lockert es (Abschnitt 15.1). `gate.aus` und `gate.erlauben` sind in
  `setzen` `ebenen.einstellung_unbekannt` und in `werte` der Firmenvorgabe `firmenvorgabe.ladefehler`; kein neuer Code (Entscheid des
  Orchestrators, 04.12.2026).
- **Fälle** in `faelle-gate/<name>.json` mit `erwartet-gate/<name>.json`. Ein Fall nennt `name`, `anforderungen`, `beschreibung`,
  `stand` (Abschnitt 15.3) und `wer` (Pseudonym oder `null`). Die Erwartung nennt `code` und `regeldatei`: ohne Code den Text der Datei
  mit Zeilenende, mit Code `null`. `pruefen.py` prüft Paarung, Felder, Codes, das Schema der Datei (`$defs/gate_regeldatei`), die
  Byteform und die Sortierung.

  | Fall | Inhalt |
  |---|---|
  | `gate-vereinigung-drei-ebenen` | Firma, die Gruppe der Person und die Person mit Doppeln; die Gruppe `g-zwei` und eine andere Person zählen nicht; `mcp` nur von der Firma. |
  | `gate-person-in-zwei-gruppen` | Die Person steht in zwei Gruppen: beide zählen. |
  | `gate-ohne-person` | Ohne Person nur die Ebene `firma`. |
  | `gate-leere-ebenen`, `gate-leere-ebenen-ohne-person` | `{"fassung":1,"mcp":[],"sperrliste":[]}` mit Zeilenende. |
  | `gate-g14-git-push` | Firma `["git push"]`, sonst nichts: `{"fassung":1,"mcp":[],"sperrliste":["git push"]}` mit Zeilenende. |
  | `gate-sudo-in-einer-ebene` | `sudo` in einer Ebene steht in der Datei wie jeder Eintrag. |
  | `gate-escape` | `"`, `\` und Tab nach RFC 8785 maskiert. |
  | `gate-grenze-256`, `gate-grenze-doppel-einmal` | Genau 256 Einträge, auch mit 144 Doppeln über zwei Ebenen: gültig. |
  | `gate-grenze-257` | 257 Einträge: `ebenen.gate_zu_gross`. |
  | `gate-grenze-257-ohne-person` | Dieselben Ebenen ohne Person: gültig. |
  | `gate-mcp-nur-firma` | `mcp` sortiert nur aus der Firma; Werte unter der Firma wirken nicht, auch kein ungültiger. |
  | `gate-wert-ungueltig-nutzer`, `gate-wert-ungueltig-gruppe`, `gate-wert-ungueltig-mcp`, `gate-wert-null-firma` | `ebenen.wert_ungueltig`. |

  Fälle zu `setzen` und `sicht` in `faelle-setzen/`: `gate-sperrliste-ebenen-angenommen`, `gate-sperrliste-form-ungueltig`,
  `gate-mcp-nur-firma`, `gate-kein-schalter` und `gate-nutzer-ohne-adminrecht`. Fälle zur Firmenvorgabe in `faelle-vorgabe/`:
  `vorgabe-werte-gate*` (Abschnitt 15.12.6).
- **Tests des Crates.** Außentest `tests/faelle.rs`: `faelle_gate` (jeder Fall, jeder Code) und `regeldatei_traegt_die_regeln_von_g14`.
  Dieser liest die Probe `eigene-liste-ersetzt-vorgabe-nicht` aus `rust/spec/gate/faelle/g-14.json` und prüft, dass `regeln.text` und
  die Ausgabe von `gate-g14-git-push` als JSON gleich sind. Die Bytes unterscheiden sich nur in der Reihenfolge der Schlüssel.
  Einheitstests in `gate.rs`: `empty_levels_give_empty_lists`, `union_sorted_without_doubles_byte_for_byte`,
  `quote_and_backslash_are_escaped`, `mcp_only_from_the_company_and_sorted`, `an_invalid_value_is_an_error`,
  `the_limit_of_256_entries_counts_the_union` und `one_mib_is_out_of_reach`; in `katalog.rs`: `gate_zeilen`, `sperreintraege` und
  `gate_listen`.

### 15.16 Preis je Route (A85; Auftrag des Orchestrators, 04.12.2026; abgestimmt mit dem Vertrag modellweg)

„Lauf starten“ (Vertrag 1) braucht je Aufruf den Preis von Route und Modell der Sitzung, damit die Kostenzeile des Gateways einen Betrag
in Geld trägt (A85; Vertrag 7, Abschnitt 6). Der Preis kommt aus der Firmenvorgabe, Schlüssel `kosten.preise` und `kosten.mitschreiben`
der Ebene `firma` (Abschnitt 15.1). Leser ist „Lauf starten“, nicht der Modellweg: Er nimmt den Preis aus der Ausgabe dieser Funktion
und reicht ihn als Optionen an den Modellweg weiter. Der Modellweg liest keine Datei (Abstimmung mit dem Vertrag modellweg, 04.12.2026). Vertrag 2
trägt dafür kein Feld; sein Abschnitt „Preis je Route“ verweist hierher.

- **Funktion.** `regelebenen::kosten::preis(stand, route, modell) -> Result<Option<Preis>, Kostenfehler>` im Crate `regelebenen`,
  Modul `kosten`. Sie öffnet keine Datei und ruft keinen Dienst.
- **Eingabe.** Der Stand (Abschnitt 15.3), der Routenschlüssel und der Modellname der Sitzung als Texte. Eine Person braucht die
  Funktion nicht: Beide Schlüssel haben die Feldart `nur_firma`, ein Wert auf einer Gruppe oder einer Person wirkt nicht, auch kein
  ungültiger.
- **Form von `kosten.preise`** (im Vertrag modellweg abgestimmt: je Route und Modell):
  `{"waehrung": "EUR", "einheit": 9, "routen": {"<route>": [{"modell": "<modell>", "preis_ein": 3000, "preis_aus": 15000}]}}`.
  Namen und Grenzen sind die der Registry im Gateway-Vertrag (`rust/spec/gateway/README.md`, Abschnitt 3). Die Form ist geschlossen;
  ein weiteres Feld ist `ebenen.wert_ungueltig`. `{}` ist die Vorgabe und heißt „kein Preis“; `null` gibt es nur als Rücknahme in
  `setzen`.
- **Ausgabe.** `Preis` mit den festen Feldern `waehrung`, `einheit`, `preis_ein` und `preis_aus`. `Preis::wert()` gibt das
  JSON-Objekt für die Optionen des Modellwegs, `Preis::bytes()` dieselben Daten in RFC 8785 ohne Zeilenende, genau nach Q2:
  `{"einheit":9,"preis_aus":15000,"preis_ein":3000,"waehrung":"EUR"}`. Grund für die Struktur: „Lauf starten“ baut die Optionen als
  JSON-Objekt und setzt `wert()` dort ohne eigenes Lesen ein; wer die Bytes weiterreicht, nimmt `bytes()` (hergeleitet).
- **Kein Preis (`None`).** `kosten.mitschreiben` ist `false`; `kosten.preise` hat keinen Eintrag für die Route; die Route nennt das
  Modell nicht (byte-genau). Ohne Wert gilt die Vorgabe: `kosten.mitschreiben` ist `true`, `kosten.preise` ist `{}`, also kein Preis.
  Ohne Preis in `kosten.preise` entstehen keine Kosten in Geld; die Tokenzahlen stehen ohnehin in der Zeile. „Lauf starten“ schreibt
  dann keine Kosten in Geld, die Tokenfelder bleiben wie heute (Q2).
- **Keine Bezugsprüfung (Q4).** Ein Preis für eine Route, die die Einstellungsdatei einer Person nicht kennt, steht und wirkt nicht.
  Die Ebene `firma` kennt die Einstellungsdateien der Personen nicht.
- **Vorgabe „an“.** `kosten.mitschreiben` hat die Vorgabe `true`, weil A85 sie ausdrücklich nennt. Das ist keine Abweichung von A30
  (Abstimmung mit dem Anforderungsplan, 04.12.2026; Abschnitt 15.1).
- **Fehler.** Beide Werte der Ebene `firma` prüft die Funktion bei jedem Aufruf gegen ihre Zeile im Katalog (Stufe 7 von 15.4), zuerst
  `kosten.mitschreiben`, dann `kosten.preise`, auch wenn der Schalter aus ist. `setzen` und die Firmenvorgabe (Abschnitt 15.12.6)
  speichern so einen Wert nie; die Prüfung schließt einen von Hand gebauten Stand ab.

  | Code | Wann |
  |---|---|
  | `ebenen.wert_ungueltig` | Ein Wert von `kosten.mitschreiben` oder `kosten.preise` auf der Ebene `firma` verletzt seine Zeile im Katalog oder ist `null`; dazu der Schlüssel (`Kostenfehler::Wert`). |

- **Wer sie ruft.** „Lauf starten“ im Dienst (Vertrag 1), je Start mit Route und Modell der Sitzung. Diesen Aufruf baut dieser Vertrag
  nicht; bis dahin ruft kein Programm die Funktion.
- **Fälle** in `faelle-kosten/<name>.json` mit `erwartet-kosten/<name>.json`. Ein Fall nennt `name`, `anforderungen`, `beschreibung`,
  `stand` (Abschnitt 15.3), `route` und `modell`. Die Erwartung nennt `code` und `preis`: ohne Code den Text des Preises ohne
  Zeilenende oder `null` (kein Preis), mit Code `null`. `pruefen.py` prüft Paarung, Felder, Codes, das Schema des Preises
  (`$defs/kosten_preis`) und die Byteform.

  | Fall | Inhalt |
  |---|---|
  | `kosten-treffer`, `kosten-treffer-zweites-modell` | Route und Modell stehen in `kosten.preise`: die vier Felder nach Q2. |
  | `kosten-preise-null` | Preise 0 sind ein Preis mit 0. |
  | `kosten-modell-fehlt` | Die Route ist bekannt, das Modell nicht: kein Preis. |
  | `kosten-route-unbekannt` | Die Route steht nicht in `kosten.preise`: kein Preis (Q4). |
  | `kosten-mitschreiben-aus` | `kosten.mitschreiben` ist `false`: kein Preis. |
  | `kosten-vorgabe` | Nichts gesetzt: kein Preis, `kosten.mitschreiben` ist `true`. |
  | `kosten-nur-firma` | Werte auf Gruppe und Person wirken nicht, auch keine ungültigen. |
  | `kosten-wert-ungueltig`, `kosten-wert-ungueltig-schalter-aus`, `kosten-wert-null` | `ebenen.wert_ungueltig`. |

  Fälle zu `setzen` und `sicht` in `faelle-setzen/`: `kosten-firma-angenommen`, `kosten-preise-form-ungueltig` (jedes Feld einzeln
  ungültig: `waehrung` klein, vierstellig oder zweistellig, `einheit` 10, Preis negativ, 1 000 001 oder keine Ganzzahl, Modell doppelt,
  17 Modelle, 65 Routen, leere Modellliste, Zusatzfeld; gültig die Grenzen), `kosten-ebene-gesperrt` (Gruppe und Nutzer:
  `ebenen.ebene_gesperrt`) und `kosten-nutzer-ohne-adminrecht` (`ebenen.nicht_befugt`). Fälle zur Firmenvorgabe in `faelle-vorgabe/`:
  `vorgabe-werte-kosten*` (Abschnitt 15.12.6).
- **Tests des Crates.** Außentest `tests/faelle.rs`: `faelle_kosten` (jeder Fall; ein Preis, kein Preis und jeder Code). Einheitstests
  in `kosten.rs`: `a_hit_gives_the_four_fields_of_q2`, `prices_of_zero_are_a_price`, `no_entry_gives_no_price`,
  `nothing_set_gives_no_price_and_the_switch_is_on`, `the_switch_decides`, `only_the_company_counts` und
  `an_invalid_value_is_an_error`; in `katalog.rs`: `kosten_zeilen`, `waehrungen` und `preise_formen`.

### 15.18 Kostenauswertung und Budgets (A86)

Anforderung A86 (`the requirements list`, Zeile 210): „Auswertung, Budgets je Projekt oder Kunde mit Warnung und Export für die
Projektabrechnung gibt es als Option. Option „Kostenauswertung und Budgets“, Vorgabe „aus“.“ Dieser Abschnitt legt die drei Schlüssel
der Option und die Funktion fest, die der Auswertungsbefehl aufruft. Die Auswertung selbst, die Warnung und der Export gehören dem
Befehl, nicht diesem Vertrag. Vertrag 2 trägt kein Feld dafür; sein Abschnitt „Kostenauswertung und Budgets“ verweist hierher.

| Schlüssel | Bedeutung |
|---|---|
| `kosten.auswertung` | Die Option „Kostenauswertung und Budgets“. `false` („aus“, A86) heißt: Der Befehl wertet nichts aus. |
| `kosten.budgets` | Budgets je Projekt oder Kunde. Ein Eintrag ist `{"projekt": "<kennung>", "grenze": <zahl>}` oder `{"kunde": "<kennung>", "grenze": <zahl>}`. |
| `kosten.kunden` | Der Kunde je Projekt: `{"<projekt>": "<kunde>"}`. Vertrag 2 hat kein Feld Kunde am Projekt, nur Kunden mit Routen. |

- **Nur die Firma.** Alle drei Schlüssel sind `admin`, Ebene `firma`, Richtung `nur_firma`. Budgets und Abrechnung gelten für die
  Firma, nicht für eine Person oder Gruppe (hergeleitet). Ein Wert auf einer Gruppe oder einem Nutzer ist in `setzen`
  `ebenen.ebene_gesperrt`; steht er trotzdem in einem Stand, wirkt er nicht, auch kein ungültiger.
- **Form eines Budgets.** Genau zwei Schlüssel: einer von `projekt` oder `kunde` und `grenze`. Beide, keiner oder ein dritter
  Schlüssel sind `ebenen.wert_ungueltig`. Die Warnung kommt beim Überschreiten der Grenze; eine eigene Schwelle gibt es nicht, darum
  auch keinen Schlüssel dafür.
- **Kennungen** haben die Form von Vertrag 2 (`rust/spec/einstellungen/README.md`, Abschnitt „Form“, **Kennung**:
  `^[a-z0-9][a-z0-9._-]{0,63}$`), wie Routen und Kunden dort. Ob ein Kunde in Vertrag 2 steht, prüft der Katalog nicht; er kennt die
  Einstellungsdatei nicht.
- **Doppel.** Zwei Budgets derselben Art und Kennung sind `ebenen.wert_ungueltig`. Ein Projekt und ein Kunde mit derselben Kennung
  sind zwei Budgets: Projekte und Kunden sind getrennte Namensräume, wie Routen und Kunden in Vertrag 2 (Stufe 10 dort).
- **Grenze und Einheit.** `grenze` ist eine Ganzzahl von 1 bis 10^15 (1 000 000 000 000 000) in Einheiten von 10^-`einheit` der Währung
  von `kosten.preise` (Abschnitt 15.16, Felder `waehrung` und `einheit`; A85). Der Katalog prüft diesen Bezug nicht: Stufe 7 prüft jeden
  Wert für sich (Abschnitt 15.4). Eine Kommazahl, auch `1.0`, ist keine Ganzzahl. Grund für 10^15: Die Zahl liegt unter 2^53 und
  bleibt darum in JSON, Python und JavaScript genau (hergeleitet).
- **Grenzen der Listen.** `kosten.budgets` höchstens 256 Einträge, `kosten.kunden` höchstens 256 Einträge. Ein Schlüssel zweimal in
  `kosten.kunden` ist schon ein Fehler des strengen Lesers.
- **Firmenvorgabe.** Alle drei Schlüssel dürfen in `werte` der Firmenvorgabe stehen (Abschnitt 15.12.6). Ein ungültiger Wert ist dort
  `firmenvorgabe.ladefehler`.

- **Zeitraum.** Der Zeitraum eines Budgets ist der Kalendermonat in UTC (Vertrag `kosten-auswertung`,
  `rust/spec/kosten-auswertung/README.md`; Nachtrag des Auswertungsbefehls, 04.12.2026). `kosten.budgets` trägt dafür kein Feld.

**Funktion (Leser).** Leser ist der Auswertungsbefehl `werkbank-kosten` im Crate `kosten` (Vertrag `kosten-auswertung`). Er läuft
offline, liest die Kostenzeilen und ruft diese Funktion direkt mit dem Stand der Ebenen (Abschnitt 15.3):

```text
regelebenen::auswertung::kosten(stand) -> Result<Kosten, Kostenfehler>      // Datei rust/crates/regelebenen/src/auswertung.rs
Kosten { an: bool, budgets: Vec<Budget>, kunden: BTreeMap<String, String>, waehrung: Option<String>, einheit: Option<u8> }
Budget { art: Budgetart (Kunde | Projekt), kennung: String, grenze: i64 }
```

- **Ort.** Modul `auswertung` im Crate `regelebenen` (`rust/crates/regelebenen/src/auswertung.rs`), Pfad
  `regelebenen::auswertung::kosten`. Es bleibt in `regelebenen`, damit der Lader rein bleibt und nicht mit dem Modul von A85
  (Abschnitt 15.16) zusammenstößt. alt: „Nach dem Merge darf die Funktion dorthin wandern; der Name in diesem Abschnitt zieht dann
  mit.“
- **`waehrung` und `einheit`** kommen aus `kosten.preise` der Firma (Abschnitt 15.16, Felder `waehrung` und `einheit`). Die Grenzen
  der Budgets stehen in derselben Einheit. Ohne gesetztes `kosten.preise` und bei `{}` („kein Preis“) fehlen beide (`None`, im Fall
  `null`); das ist kein Fehler der Funktion. Der Befehl meldet dann bei mindestens einem Budget `ka.budget_ohne_preise` (Vertrag
  `kosten-auswertung`, Abschnitt 3.1). Beide sind zugleich gesetzt oder zugleich `null`. Ein Preis auf einer Gruppe oder einem Nutzer
  zählt nicht (`nur_firma`). Die Routen von `kosten.preise` liest die Funktion nicht; sie gehören zu `kosten::preis` (Abschnitt 15.16).
- **`an`** ist `kosten.auswertung` der Firma, ohne Wert `false`.
- **`budgets`** ist `kosten.budgets` der Firma, sortiert nach Art (`kunde` vor `projekt`, die Texte byte-genau) und dann nach Kennung
  byte-genau, ohne Doppel. Grund der Form: Ein flacher Eintrag aus Art, Kennung und Grenze passt direkt zu einer Kostenzeile mit Projekt
  oder Kunde. Die feste Reihenfolge gibt bei gleichem Stand dieselbe Ausgabe, also auch denselben Export.
- **`kunden`** ist `kosten.kunden` der Firma, sortiert nach Projekt byte-genau. Grund: Jedes Projekt hat höchstens einen Kunden; der
  Befehl sucht nach dem Projekt einer Kostenzeile. So kann er die Kosten eines Projekts dem Budget seines Kunden zurechnen (hergeleitet;
  wie er zählt, legt der Befehl fest).
- **Auch bei „aus“** gibt die Funktion `budgets` und `kunden` zurück, wie sie stehen. Ob ausgewertet wird, entscheidet allein `an`.
  Grund: Die Funktion bildet den Stand ab, und `sicht` zeigt dieselben Werte ohnehin (Abschnitt 15.5). Fall `auswertung-aus-mit-budgets`.
- **Ohne Werte** ergibt sie `an` `false` und zwei leere Sammlungen. Sie öffnet keine Datei und liest keine Kostenzeile.
- **Fail closed.** Ein Wert der Firma, der seine Zeile im Katalog verletzt oder `null` ist, ergibt `Kostenfehler::Wert(<schlüssel>)`
  mit dem Code `ebenen.wert_ungueltig`. Geprüft wird in der Reihenfolge `kosten.auswertung`, `kosten.budgets`, `kosten.kunden`,
  `kosten.preise`. Der
  Befehl wertet dann nichts aus. `setzen` speichert so einen Wert nie (Stufe 7); er kann nur über einen fremden Stand kommen. Ein neuer
  Code entsteht nicht.

**Fälle** in `faelle-auswertung/<name>.json` mit `erwartet-auswertung/<name>.json`. Ein Fall nennt `name`, `anforderungen`,
`beschreibung` und `stand`. Die Erwartung nennt `code` und `kosten`: ohne Code `{"an", "budgets": [{"art", "kennung", "grenze"}…], "kunden": {…},
"waehrung", "einheit"}`, mit Code `null`. `pruefen.py` prüft Paarung, Felder, Codes, das Schema des Ergebnisses
(`$defs/kosten_auswertung`), die Sortierung und je einen Fall mit Preisen und ohne.

| Fall | Inhalt |
|---|---|
| `auswertung-vorgabe` | Keine Ebene trägt einen Wert: `an` `false`, beide leer. |
| `auswertung-gesetzt` | Alle drei Schlüssel: `budgets` nach Art und Kennung sortiert, `kunden` nach Projekt; Projekt und Kunde mit gleicher Kennung bleiben zwei Budgets; Grenze 10^15. |
| `auswertung-aus-mit-budgets` | `an` `false` mit einem Budget: Das Budget steht im Ergebnis. |
| `auswertung-nur-firma` | Werte auf Gruppe und Nutzer zählen nicht, auch keine ungültigen. |
| `auswertung-ohne-preise` | Budgets ohne `kosten.preise`: `waehrung` und `einheit` `null`, kein Fehler. |
| `auswertung-mit-preisen` | Budgets mit `kosten.preise` der Firma: `waehrung` `EUR` und `einheit` 9 aus `kosten.preise`. |
| `auswertung-preise-leer` | `kosten.preise` ist `{}` (kein Preis): `waehrung` und `einheit` `null`. |
| `auswertung-preise-nur-firma` | `kosten.preise` auf einer Gruppe zählt nicht: `waehrung` und `einheit` `null`. |
| `auswertung-wert-ungueltig-auswertung`, `auswertung-wert-ungueltig-budgets`, `auswertung-wert-ungueltig-kunden`, `auswertung-wert-ungueltig-preise`, `auswertung-wert-null` | `ebenen.wert_ungueltig`. |

Fälle zu `setzen` und `sicht` in `faelle-setzen/`: `auswertung-admin-angenommen` (gültig, Grenzen 1 und 10^15, Sicht des Nutzers mit
`nur_admin`, Rücknahme mit `null`), `auswertung-budgets-form-ungueltig` (beide Schlüssel, keiner, Grenze 0, 10^15 + 1, Kommazahl, Text,
Doppel, 257 Einträge, Kennung ungültig, dritter Schlüssel, Eintrag kein Objekt, keine Liste; gültig 256 Einträge),
`auswertung-kunden-form-ungueltig` (257 Einträge, Projekt oder Kunde ohne Kennungsform, Kunde als Zahl, keine Zuordnung als Objekt,
`kosten.auswertung` als Text; gültig 256 Einträge) und `auswertung-ebene-gesperrt` (Gruppe und Nutzer). Fälle zur Firmenvorgabe in
`faelle-vorgabe/`: `vorgabe-werte-auswertung*` (Abschnitt 15.12.6). Fälle in Vertrag 2: `auswertung-in-fassung-3` und `auswertung-in-fassung-2`.

**Tests des Crates.** Außentest `tests/faelle.rs`: `faelle_auswertung` (jeder Fall; ein Ergebnis mit Preisen, eines ohne und jeder
Code), dazu die neuen Fälle in `faelle_setzen` und `faelle_vorgabe`. Einheitstests in `auswertung.rs`: `without_values_off_and_empty`,
`values_of_the_company_sorted`, `currency_and_unit_from_the_prices`, `only_the_company_counts` und
`an_invalid_value_of_the_company_is_an_error`; in `katalog.rs`: `auswertung_zeilen`, `budgets` und `kunden`.

### 15.19 Betreiberpflichten: KI-Kennzeichnung, Entwurfsmarkierung, Inventar (gebaut; Auftrag des Orchestrators, 04.12.2026; A77, A78, A94)

Nummer: 15.19. alt: „15.16“. Die Nummer 15.16 trägt „Preis je Route“ aus einem anderen Zweig; 15.17 und 15.18 sind vergeben (Folgeauftrag
D6/D7, 04.12.2026).

Herkunft: Auftrag des Orchestrators vom 04.12.2026 zu A77, A78 und A94. Die Formen von A77 und A78 und die Lesart von A94 zu A30 stammen
aus dem Nachtrag des Orchestrators zum Auftrag vom selben Tag; sie sind die Formen des Eigentümers des Export-Tors und gelten als Entscheid.
Die Entscheide P1 bis P7 und Punkt 8 stehen in 15.19.5.

Dieser Abschnitt ist gebaut (Folgeauftrag D6/D7, 04.12.2026). Die fünf Schlüssel stehen in der Tabelle von 15.1 und in `KATALOG`
(`katalog.rs` und `bau-faelle.py`). `regelebenen::pflichten::datei` und `regelebenen::inventar::inventar` sind gebaut. Die Fälle stehen in
`faelle-setzen/`, `faelle-pflichten/` und `faelle-inventar/` mit ihren Erwartungen; jede Sicht in `erwartet-setzen/` trägt die fünf
Schlüssel (der fünfte, `export_tor.entwurf_sperrt`, kam mit dem dritten Nachtrag zum Folgeauftrag, 04.12.2026). alt: „Dieser Abschnitt ist **Vertrag vor dem Bau**. Nichts davon ist gebaut. Die Fälle stehen in `faelle-ausstehend/` und
`erwartet-ausstehend/`; kein Rust-Test liest diese Ordner. Die Schlüssel stehen darum noch nicht in der Tabelle von 15.1 und in
`KATALOG` von `bau-faelle.py`: Sonst änderte sich jede Sicht in `erwartet-setzen/`, und das Crate würde rot.“

**Kein Feld in Vertrag 2.** Wie beim Gate (15.15) sind die Pflichten Ausgaben des Laders, keine Felder der Einstellungsdatei. Grund: Kein
Leser braucht dafür die Einstellungsdatei selbst. Das Export-Tor, das Gate vor dem Commit und der Betrieb lesen die Pflichtendatei; der
Inventarbefehl liest die Ausgabe des Inventars. Eine neue Fassung von Vertrag 2 hätte die Pflichten nur in Dateien der neuen Fassung
gebracht, nicht in das Erststart-Profil der Fassung 2 (Vertrag 2, OPEN 19), und hätte den Fall `fassung-4` dort umgedeutet. Vertrag 2,
Abschnitt „Betreiberpflichten“, hält die Grenze mit Fällen fest.

#### 15.19.1 Schlüssel (Zeilen der Tabelle von 15.1)

Die fünf Zeilen stehen seit dem Bau in der Tabelle von 15.1. alt: „Zusatz zum Katalog von 15.1 und 15.1.1“; „Die vier Zeilen“.

| Schlüssel | Bereich | Ebenen | Typ | Vorgabe | Richtung (5.2) | Entscheid |
|---|---|---|---|---|---|---|
| `optionen.ki_kennzeichnung` | admin | firma | Objekt: Kunde → `{"an", "text", "orte"}`, höchstens 256 Kunden (unten) | `{}` (aus für jeden Kunden) | nur_firma | A30, A77; Nachtrag zum Auftrag, 04.12.2026 |
| `optionen.entwurfsmarkierung` | admin | firma | Wahrheitswert | `false` („aus“) | nur_firma | A30, A78 |
| `optionen.inventar` | admin | firma | Wahrheitswert | `true` („an“) | nur_firma | A94 (bestätigt 18.11.2026) |
| `inventar.pflege` | admin | firma | Liste der Pflegeeinträge, höchstens 512 (unten) | `[]` (nichts gepflegt) | nur_firma | A94 |
| `export_tor.entwurf_sperrt` | admin | firma | Wahrheitswert | `true` („an“) | nur_firma | A78; Entscheid des Orchestrators zum Export-Tor, 04.12.2026 |

- **Feldart `nur_firma` für alle fünf** (Entscheid P2). alt: „für alle vier“. Es gibt keine neue Feldart; Abschnitt 5.2 bleibt unverändert. Grund: Die
  Pflichten gelten für die Firma und ihre Kunden, nicht für eine Person. Eine Gruppe oder ein Nutzer darf sie nicht ausschalten. Werte auf
  Gruppe und Nutzer wirken nicht, auch keine ungültigen (wie `gate.mcp`).
- **`setzen` und `sicht`** gelten unverändert (15.4, 15.5). Ein Nutzer erhält `ebenen.nicht_befugt` auf der Firma und
  `ebenen.ebene_gesperrt` auf seiner Ebene; `sicht` zeigt `aenderbar: false` und den Grund `nur_admin`. Ein ungültiger Wert ist
  `ebenen.wert_ungueltig`. Es entsteht kein neuer Code in `setzen`.
- **Firmenvorgabe.** Das Feld `werte` (15.12.6) nimmt die fünf Schlüssel an (alt: „die vier“), denn sie sind Schlüssel mit Bereich `admin` auf der Ebene
  `firma`. Das folgt aus der Regel dort. alt: „Mit dem Bau nimmt das Feld `werte` (15.12.6) die vier Schlüssel an … ein eigener Fall folgt
  mit dem Bau.“ Fälle: `vorgabe-werte-pflichten` (alle fünf gültig) und `vorgabe-werte-pflichten-ungueltig` (Ladefehler). alt: „Ein
  eigener Fall der Firmenvorgabe fehlt noch (15.19.5).“
- **Vorgabe „an“ von `optionen.inventar`.** Das ist kein Widerspruch zu A30. A30 verlangt nur Vorgabewert und aktuellen Wert in der
  Konsole; „aus“ gilt nach A31 nur für Warnungen und Prüfungen (Nachtrag zum Auftrag, 04.12.2026). Der Satz in 15.1 lautet seit dem
  Merge von 15.16: Optionen nach A31 haben die Vorgabe „aus“; nennt eine Anforderung ihre Vorgabe selbst (A94), gilt diese. A94 steht
  dort in der Liste. Der Satz „Jede Option hat die Vorgabe „aus““ in 15.1.1 ist noch nicht neu gefasst (15.19.5). alt: „Der Satz „Nur die Optionen haben die Vorgabe „aus““ in 15.1 und „Jede Option hat die Vorgabe „aus““ in 15.1.1
  werden in einem anderen Zweig neu gefasst; dieser Abschnitt ändert sie nicht und verweist nur.“

**Form von `optionen.ki_kennzeichnung`** (A77; Form des Eigentümers des Export-Tors):

```json
"optionen.ki_kennzeichnung": {"k-k": {"an": true,  "text": "Wurde unter Verwendung von KI erstellt.", "orte": ["doku", "quelltext"]},
                              "k-l": {"an": false, "text": "Erstellt mit KI-Unterstützung.", "orte": []}}
```

| Teil | Form |
|---|---|
| Schlüssel | Kundenkennung nach Vertrag 1 (Kennung `^[a-z0-9][a-z0-9._-]{0,63}$`), höchstens 256 Kunden; ein Objekt hat keinen doppelten Schlüssel |
| `an` | Wahrheitswert, Pflicht: die Prüfung für diesen Kunden an oder aus |
| `text` | Pflichttext, Pflicht: UTF-8, 1 bis 512 Byte, kein Steuerzeichen (U+0000 bis U+001F, U+007F), mindestens ein Zeichen außer Leerzeichen |
| `orte` | Liste, Pflicht, ohne Doppel, Werte aus der geschlossenen Liste `doku`, `quelltext`; nicht leer, wenn `an` wahr ist |

- Ein Kunde ohne Eintrag und ein Kunde mit `an: false` werden nicht geprüft. Die Vorgabe `{}` heißt: aus für jeden Kunden.
- Ob der Kunde in `kunden` von Vertrag 2 steht, prüft `setzen` nicht, denn der Stand kennt keine Kunden. Das prüft
  `pflichten::datei` mit der Einstellungsdatei (15.19.2, Entscheid P3).
- Welche Dateien zu `doku` und welche zu `quelltext` gehören, legt der Vertrag des Export-Tors fest (dort offen), nicht dieser Katalog.

**`export_tor.entwurf_sperrt`** (A78; Entscheid des Orchestrators zum Export-Tor, 04.12.2026). Ein nicht abgenommener Entwurf (A78)
sperrt das Zielrepo (Stufe `et.entwurf` im Vertrag des Export-Tors). Ein Admin darf die Sperre nur auf der Ebene `firma` abschalten;
auf Gruppe und Nutzer ist ein Wert `ebenen.ebene_gesperrt` und wirkt nicht.

- **Ausnahme von der Vorgabe „aus“.** Die Vorgabe ist `true`. Grund: Hausregel „sichere Vorgabe plus Admin-Schalter“. Hier ist „an“ die
  sichere Vorgabe; sonst landet ein Entwurf ohne Abnahme beim Kunden. Es ist dieselbe Art Ausnahme wie `kosten.mitschreiben` (A85,
  Abschnitt 15.16). Der Schlüssel heißt nicht `optionen.*` und ist keine Option nach A31; der Satz zur Vorgabe in 15.1 gilt für ihn
  nicht. alt: „(aus einem anderen Zweig, nach dessen Merge). Der Schlüssel heißt nicht `optionen.*`; der Satz „Nur die Optionen haben die
  Vorgabe „aus““ in 15.1 bleibt darum unberührt.“
- **Zeile beim Abschalten.** Über `setzen` ergibt jede Prüfung, auch die Annahme von `false`, eine Zeile nach 15.6 (Abschnitt 15.6,
  Protokollzeile; im Dienst `regel.geaendert` oder `regel.abgelehnt`, 15.12.3). Über `werte` der Firmenvorgabe (15.12.6, Schreibweg:
  Die IT ändert `werte` mit `sudo`; der Helfer lehnt eine Änderung an `werte` ab, H10) entsteht keine Zeile nach Vertrag 5. Im Pilot ist
  das der einzige Weg, auf dem die Firma die Sperre abschaltet. Das Laden der geänderten Datei ergibt die Zeile `vorgabe.geladen` nach
  Vertrag 5, Abschnitt 6.10 (Vertrag `dienst`, DI-P3, Fall `dip3_werte_sperre_aus`). Eine neue Zeilenart entsteht hier nicht. alt: „Die
  Lücke steht in 15.19.5.“

**`optionen.entwurfsmarkierung`** (A78) ist nur der Schalter. Der Text der Markierung ist fest **„Entwurf, KI-unterstützt“** und steht in
diesem Vertrag, nicht im Katalog. Die Abnahme durch einen Menschen braucht keinen Schlüssel.

#### 15.19.2 Pflichtendatei (Ausgabe des Laders; A77, A78)

`regelebenen::pflichten::datei(datei, stand) -> Result<Pflichten, Pflichtfehler>`: eine reine Funktion wie `gate::regeldatei` (15.15).
`datei` sind die Bytes der Einstellungsdatei nach Vertrag 2, `stand` der Stand (15.3). Sie liest nur die Ebene `firma`; eine Person
braucht sie nicht, denn alle Schlüssel sind `nur_firma`. `Pflichten` trägt `datei` (die Bytes) und `kunde_unbekannt` (die Hinweise).
alt: „`regelebenen::pflichten::datei(stand) -> Result<Vec<u8>, Pflichtfehler>`“. Grund der Änderung: Entscheid P3 braucht die Kunden
von Vertrag 2.

- **Ausgabe.** RFC 8785 mit den Schlüsseln `entwurf_sperrt`, `entwurfsmarkierung`, `fassung` und `ki_kennzeichnung`, ohne Leerraum, mit
  einem Zeilenende am Schluss. `fassung` ist `1`. `entwurf_sperrt` ist der Wert von `export_tor.entwurf_sperrt`; Export-Tor und Hook
  lesen ihn dort. alt: „mit den Schlüsseln `entwurfsmarkierung`, `fassung` und `ki_kennzeichnung`“. `ki_kennzeichnung` ist ein Objekt Kunde → `{"orte", "text"}` und enthält **nur die Kunden mit `an: true`,
  die in `kunden` der Einstellungsdatei stehen**; `an` selbst steht nicht in der Datei. `orte` steht byte-genau aufsteigend sortiert. Der
  Text steht unverändert; RFC 8785 maskiert `"` und `\` und schreibt andere Zeichen roh als UTF-8. alt: „enthält **nur die Kunden mit
  `an: true`**“.
- Vorgabe: `{"entwurf_sperrt":true,"entwurfsmarkierung":false,"fassung":1,"ki_kennzeichnung":{}}` mit Zeilenende. alt:
  „`{"entwurfsmarkierung":false,"fassung":1,"ki_kennzeichnung":{}}`“.
- **Kunde ohne Gegenstück (Entscheid P3).** Ein Kunde von `optionen.ki_kennzeichnung`, der nicht in `kunden[]` der Einstellungsdatei
  steht, ergibt den Hinweis `{"code": "ebenen.kunde_unbekannt", "index": i}`. `i` ist die Stelle des Kunden in der byte-genau
  aufsteigenden Folge der Kunden des Werts, ab 0. Der Hinweis nennt nie den Namen des Kunden. Der Eintrag dieses Kunden wirkt nicht,
  mit `an: true` und mit `an: false`; die übrigen Kunden bleiben. Das folgt der bestehenden Regel von Abschnitt 6 und 8 (Stufe 18:
  Ein Kunde, der nicht in der Firmengrundregel steht, ist ein Hinweis, und die Angabe wirkt nicht). Der Code ist der von Stufe 18; ein
  neuer Code entsteht nicht. Der Hinweis ist kein Fehler: Die Datei wird geschrieben.
- **Weg des Hinweises.** `sicht` kennt die Einstellungsdatei nicht und kann den Hinweis darum nicht selbst bilden. Der Dienst ruft
  `pflichten::datei` mit der Datei aus `lauf.einstellungen` seiner Startdatei (wie beim Inventar, Entscheid P5) und gibt die Hinweise
  den Admins mit der Nachricht `Einstellungen` weiter, im Feld `pflichtenhinweise` (Vertrag `dienst`, Nachtrag 04.12.2026, DI-P1). alt:
  „Das Feld dafür in der Nachricht legt der Vertrag `dienst` fest (15.19.5).“
- **Fail closed.** Ein Wert eines der drei Schlüssel (alt: „der beiden“) auf der Ebene `firma` verletzt seine Zeile (Stufe 7 von 15.4) oder ist `null`:
  `ebenen.firmenwert_ungueltig` mit dem Schlüssel, keine Datei. Der Code ist der von 15.14; ein neuer entsteht nicht. Auch ein ungültiger
  Kunde mit `an: false` sperrt die ganze Datei, denn der Wert ist als Ganzes ungültig. Danach: Die Einstellungsdatei besteht Vertrag 2
  nicht: `ebenen.datei_ungueltig` mit dem Code der Stufe dort (wie 15.14), keine Datei. Reihenfolge: `optionen.ki_kennzeichnung`,
  `optionen.entwurfsmarkierung`, `export_tor.entwurf_sperrt`, Einstellungsdatei, dann die Hinweise.
- Schema: `$defs/pflichtendatei` in `regelebenen.schema.json`.

**Ort und Leser (Entscheid P1).** Die Pflichtendatei liegt neben der Regeldatei des Gate (15.15), mit denselben Rechten. Das Export-Tor
und der Hook `pre-push` lesen sie dort. Fehlt sie oder ist sie ungültig, gilt die Prüfung (fail closed), wenn das Gate für das Zielrepo
an ist. Ist das Gate aus, wird sie nicht gelesen. Wer die Datei dorthin schreibt, legt der Vertrag `dienst` fest (wie OPEN 33).

**Annahmen über die Leser (nicht in diesem Vertrag gebaut).**

- **A1 Prüfung der Kennzeichnung (A77).** Das Export-Tor vor jedem Export und das Gate vor jedem Commit prüfen nach derselben reinen
  Funktion: Für den Kunden des Ziels muss jede Datei der genannten Orte den Text enthalten; sonst Ablehnung mit dem Dateinamen.
  Funktion, Dateiarten der Orte, Zuordnung Zielrepo → Kunde und Codes legt der Vertrag des Export-Tors fest (A80 bis A84). Bis dahin ist
  das eine Annahme.
- **A2 Entwurfsmarkierung (A78).** Bei `true` trägt ein Ergebnis eines Agenten „Entwurf, KI-unterstützt“, bis ein Mensch es in der
  Oberfläche abnimmt; die Abnahme eines Agentenprozesses wird abgelehnt; die Abnahme steht im Protokoll mit Abnehmendem und Zeit. Wo das
  geschieht, legt der Betrieb fest (Vertrag `dienst` oder Ergebnisweg). Bis dahin ist das eine Annahme.

#### 15.19.3 Inventar (Ausgabe des Laders; A94)

`regelebenen::inventar::inventar(datei, stand) -> Result<Inventar, Inventarfehler>`: eine reine Funktion. `datei` sind die Bytes einer
Einstellungsdatei nach Vertrag 2 (Fassung 1 bis 3), `stand` der Stand (15.3). `Inventar::json()` gibt das Inventar, `Inventar::export()`
den Export. Die Funktion öffnet keine Datei; das Lesen der Datei ist Sache des Aufrufers.

**Quelle der Datei (Entscheid P5, 04.12.2026).** Die Datei des Inventars ist die aus `lauf.einstellungen` der
Startdatei. Sie ist im Dienst die maßgebliche Datei (`rust/spec/dienst/VERTRAG.md`: Prüfung bei jedem Start, „Lauf starten“,
`Startwahl`). Grund: Das Inventar beschreibt, was der Dienst tatsächlich durchsetzt. Sie wird gelesen wie im Dienst: Pfad nur aus der
Startdatei, höchstens 65 536 Byte, über das Crate `einstellungen`. Eine Datei, die das Crate ablehnt, ist für das Inventar unlesbar
(`ebenen.datei_ungueltig` mit dem Code der Stufe) und ergibt nie ein leeres Inventar (Fall `inventar-datei-fassung-4`).
alt: „Der Dienst gibt die Vorgabe der Routen (`/etc/werkbank/vorgabe.json` unter Linux), nicht die Arbeitskopie einer Person
(hergeleitet: Das Inventar gehört der Firma; P5).“

**Einträge**, jedes Paar aus `art` und `name` genau einmal:

| `art` | Quelle der Einträge | `klasse` (aus der Konfiguration) |
|---|---|---|
| `route` | jede Route von `routen` der Datei | `klasse` der Route |
| `modell` | jedes `modell` an einer Route der Datei und jeder Name in `modelle` der Ebene `firma` | die höchste Klasse aus den Routen mit diesem Modell und den Klassen, in deren Liste `modelle` es steht |
| `harness` | jeder Schlüssel des Blocks `harness` der Datei und jeder Name in `harnesses` der Ebene `firma` | die höchste Klasse, in deren Liste `harnesses` er steht; sonst `null` (Entscheid P4) |
| `mcp` | jeder Server des Blocks `mcp` der Datei | `null`: Vertrag 2 kennt keine Klasse je Server (Entscheid P4) |

- „Höchste“ heißt: die größte Position in `klassen` der Datei. `null` heißt: Die Konfiguration nennt keine Klasse. Es heißt nicht „keine
  Einschränkung“.
- **Fünf Felder je Eintrag:** `klasse`, `zweck`, `verantwortlich`, `status`, `pruefdatum`; dazu `art` und `name`. Die vier Pflegefelder
  kommen aus `inventar.pflege` der Ebene `firma`; ein fehlendes Feld steht als `null`.
- **Leere Felder sperren nichts.** Kein Pflegefeld wirkt auf Vertrag 2, das Tor, den Modellweg, das Gate oder den Lader von 15.14
  (`einstellungsdatei::schreiben` liest keinen der vier Schlüssel; Test
  `the_keys_of_the_operator_duties_leave_the_file_byte_equal`). Ein Lauf über eine Route ohne Pflege geht durch wie vorher.
- Ein Pflegeeintrag ohne Gegenstück in der Konfiguration erscheint nicht im Inventar und ist kein Fehler (Entscheid P6).

**Pflegeeintrag** in `inventar.pflege`: `{"art", "name"}` Pflicht, dazu optional `zweck`, `verantwortlich`, `status`, `pruefdatum`;
geschlossene Form, `null` ist kein Wert (ein leeres Feld fehlt).

| Feld | Form |
|---|---|
| `art` | `route`, `modell`, `harness` oder `mcp` |
| `name` | bei `route` und `mcp` eine Kennung, bei `modell` ein Modellname nach Vertrag 1, bei `harness` ein Harness der Tabelle von Vertrag 1; das Paar aus `art` und `name` ohne Doppel |
| `zweck` | UTF-8, 1 bis 256 Byte, kein Steuerzeichen, mindestens ein Zeichen außer Leerzeichen |
| `verantwortlich` | Kennung einer Rolle oder Stelle, nie eine Person (wie `freigabe_durch` in `routen_status`, 3.1; A12; Entscheid Punkt 8) |
| `status` | `aktiv`, `in_pruefung` oder `ausser_betrieb`; nur Auskunft, sperrt nichts. Was eine Route sperrt, bleibt `routen_status` (3.1; Entscheid Punkt 8) |
| `pruefdatum` | Datum `JJJJ-MM-TT`, ein gültiger Kalendertag ab dem Jahr 1; die Funktion liest keine Uhr |

**Ausgabe.**

- **Inventar:** RFC 8785 `{"eintraege": [...], "fassung": 1}` mit einem Zeilenende am Schluss. Die Einträge stehen nach `art` in der
  Reihenfolge `route`, `modell`, `harness`, `mcp`, darin nach `name` byte-genau aufsteigend. Schema: `$defs/inventar`.
- **Export:** JSON Lines, je Eintrag genau eine Zeile mit demselben Objekt in RFC 8785 und einem Zeilenende, in derselben Reihenfolge
  (Entscheid P7). Ein leeres Inventar ergibt einen leeren Export. So hat der Export dieselben Zeilen wie das Inventar (Messung von A94).

**Codes**, genau einer, in dieser Reihenfolge:

| Stufe | Code | Wann |
|---|---|---|
| 1 | `ebenen.firmenwert_ungueltig` | `optionen.inventar` der Ebene `firma` verletzt seine Zeile oder ist `null`; dazu der Schlüssel |
| 2 | `ebenen.inventar_aus` | `optionen.inventar` ist `false`; der Befehl meldet „aus“, kein Inventar, kein Export (neu) |
| 3 | `ebenen.datei_ungueltig` | die Datei besteht Vertrag 2 nicht; dazu der Code der Stufe dort (wie 15.14); nie ein leeres Inventar (P5) |
| 4 | `ebenen.firmenwert_ungueltig` | `inventar.pflege`, `modelle` oder `harnesses` der Ebene `firma` verletzt seine Zeile oder ist `null`; dazu der Schlüssel |

Neu ist nur `ebenen.inventar_aus`. Eine Datei der Fassung 1 ist kein Fehler; sie trägt nur Routen.

#### 15.19.4 Fälle und Prüfung

`bau-faelle.py` erzeugt die Fälle mit der Referenz (`pflichtendatei`, `inventar`, dazu `setzen` und `sicht` mit den vier Schlüsseln):

- `faelle-setzen/` mit `erwartet-setzen/` (15.8): die 13 Fälle zu `setzen` und `sicht` (alt: „die elf“).
- `faelle-pflichten/` mit `erwartet-pflichten/`: Fall mit `name`, `anforderungen`, `beschreibung`, `stand` und `datei` (Text der
  Einstellungsdatei); Erwartung `{"code", "schluessel", "einst", "pflichtendatei", "hinweise"}`, `hinweise` eine Liste von
  `{"code", "index"}`.
- `faelle-inventar/` mit `erwartet-inventar/`: Fall wie oben; Erwartung `{"code", "schluessel", "einst", "inventar", "export"}`.

alt: „`faelle-ausstehend/<name>.json` mit `erwartet-ausstehend/<name>.json` … Die Erwartung ist bei `setzen` die von 15.8, bei
`pflichten` `{"code", "schluessel", "pflichtendatei"}`“. Die Ordner `faelle-ausstehend/` und `erwartet-ausstehend/` sind entfallen;
`pruefen.py` meldet einen Fehler, wenn es sie gibt.

`pruefen.py` prüft Paarung, Felder, Codes (je Code ein Fall), Zeile und Sicht, Byteform und Schema beider Ausgaben, Reihenfolge und
Einmaligkeit der Einträge, Export gleich Inventar, dass ein Hinweis genau `code` und `index` trägt und keinen Kundennamen, und dass die
Datei des Falls A94 gleich `rust/spec/einstellungen/faelle/gueltig-inventar-a94.json` ist. alt: „`rust/spec/einstellungen/
faelle-ausstehend/gueltig-inventar-a94.json`“. Das Crate prüft jeden Fall und jeden Code in `tests/faelle.rs` (`faelle_setzen`,
`faelle_pflichten`, `faelle_inventar`).

| Fall | Inhalt |
|---|---|
| `inventar-a94-teils-gepflegt` | Test von A94: 2 Routen, 2 Modelle, 1 Harness, 1 MCP-Server, teils gepflegt; sechs Einträge mit fünf Feldern, Export mit sechs Zeilen; ein Pflegeeintrag ohne Gegenstück fehlt |
| `inventar-ungepflegt` | dieselbe Konfiguration ohne Pflege: sechs Einträge, alle Pflegefelder `null`, kein Code |
| `inventar-aus`, `inventar-aus-vor-datei` | „Test umgestellt (aus)“: `ebenen.inventar_aus`, auch vor einer ungültigen Datei |
| `inventar-nur-firma` | „aus“ und Pflege auf Gruppe und Nutzer wirken nicht |
| `inventar-klasse-hoechste` | höchste Klasse eines Modells; Modell und Harness nur aus dem Katalog; Harness ohne Klasse `null` |
| `inventar-fassung-1` | Fassung 1: nur Routen |
| `inventar-datei-ungueltig`, `inventar-pflege-firmenwert-ungueltig`, `inventar-option-ungueltig` | die Codes der Stufen 3, 4 und 1 |
| `inventar-datei-fassung-4` | Entscheid P5: eine Datei, die das Crate ablehnt (`einst.fassung_unbekannt`), ist `ebenen.datei_ungueltig`, kein leeres Inventar |
| `pflichten-vorgabe-aus` | A77 und A78 „Vorgabe aus“ |
| `pflichten-kennzeichnung-an` | A77 umgestellt: Kunde k-k mit T, Kunde k-l mit T2, Kunde k-m aus fehlt |
| `pflichten-kennzeichnung-alle-aus`, `pflichten-entwurf-an`, `pflichten-nur-firma` | aus je Kunde; A78 umgestellt; nur die Firma zählt |
| `pflichten-kunde-unbekannt` | Entscheid P3: Kunde vorhanden (k-k wirkt) und Kunde fehlt (k-x): Hinweis mit Index 2, ohne Namen |
| `pflichten-kunde-unbekannt-aus` | Entscheid P3: auch ein unbekannter Kunde mit `an: false` gibt den Hinweis (Index 0) |
| `pflichten-option-ungueltig`, `pflichten-text-leer`, `pflichten-entwurf-null` | `ebenen.firmenwert_ungueltig` |
| `pflichten-datei-ungueltig` | die Einstellungsdatei besteht Vertrag 2 nicht: `ebenen.datei_ungueltig` mit `einst.fassung_unbekannt` |
| `pflichten-entwurf-sperrt-aus`, `pflichten-entwurf-sperrt-ungueltig` | Sperre des Export-Tors: Vorgabe `true` in jedem anderen Fall; die Firma schaltet ab (`false`); ein Text ist `ebenen.firmenwert_ungueltig`. In `pflichten-nur-firma` schalten Gruppe und Nutzer sie nicht ab |
| `export-tor-entwurf-sperrt-vorgabe-an`, `export-tor-entwurf-sperrt-admin-aus` | Vorgabe an in der Sicht; Admin auf Gruppe und eigener Ebene, Nutzer auf seiner Ebene: `ebenen.ebene_gesperrt`; Nutzer auf der Firma: `ebenen.nicht_befugt`; Admin auf der Firma: angenommen, `null` nimmt zurück |
| `option-ki-kennzeichnung-*`, `option-entwurfsmarkierung-*`, `option-inventar-*` | je Option Nutzer abgelehnt, Admin angenommen; Inventar mit Vorgabe an |
| `ki-kennzeichnung-kunden-angenommen`, `ki-kennzeichnung-ungueltig` | Form je Kunde, 14 ungültige Werte, Grenze 512 Byte |
| `inventar-pflege-admin-angenommen`, `inventar-pflege-ungueltig` | Pflege teilweise; 12 ungültige Werte |
| `sicht-pflichten-vorgabe` | die fünf Schlüssel mit ihrer Vorgabe in der Sicht eines Nutzers (alt: „die vier“) |

Die Nachricht `Einstellungen` des Dienstes (Fassung 2) trägt die fünf Schlüssel (alt: „die vier“); die Erwartungen in `rust/crates/dienst/tests/erwartet/`
und `KATALOG_F2` der Referenz der Brücke sind per Skript nachgezogen.

#### 15.19.5 Entscheide und offene Punkte

Entschieden (alt: Überschrift „Offene Punkte“; die Punkte P1 bis P7 waren Empfehlungen):

- **P1 Ort der Pflichtendatei** (Antwort des Eigentümers des Export-Tors, 04.12.2026): neben der Regeldatei des Gate, gleiche Rechte;
  Export-Tor und Hook `pre-push` lesen sie dort; fehlt sie oder ist sie ungültig, gilt die Prüfung (fail closed), wenn das Gate für das
  Zielrepo an ist; ist das Gate aus, wird sie nicht gelesen (15.19.2). alt: „Empfehlung: neben der Regeldatei des Gate, gleiche Rechte;
  Entscheid beim Eigentümer des Gate und des Export-Tors.“
- **P2 (a) `nur_firma` bleibt** (Projektentscheid, 04.12.2026). Grund: Kein Leser des Pilots braucht ein strengeres Schalten je Gruppe;
  eine neue Feldart änderte 5.2 für alle Schlüssel. alt: „Optionen: (a) so lassen, (b) neue Feldart „nur an“ … Empfehlung: (a) bis ein
  Bedarf gemeldet ist.“
- **P3 (d) Kunde ohne Gegenstück** (Antwort des Eigentümers des Export-Tors, 04.12.2026): Hinweis `ebenen.kunde_unbekannt` nur mit dem
  Index, nie mit dem Namen, Hinweis an die Admins (15.19.2). Gründe: Mit (a) glaubt der Admin, die Kennzeichnung sei an, und sie wirkt
  nie; mit (c) bliebe das Gate still. Umfang nach der bestehenden Regel von Abschnitt 6 (Projektentscheid, 04.12.2026): Nur der Eintrag
  des unbekannten Kunden wirkt nicht, der Rest des Werts bleibt gültig. Der Code ist der bestehende von Stufe 18, nicht ein neuer. alt: „Optionen: (a) still lassen,
  (b) Hinweis in `sicht`, (c) Prüfung im Export-Tor gegen seine Zielrepos. Empfehlung: (c), Entscheid beim Eigentümer des Export-Tors.“
- **P4 (a) `null`** für einen MCP-Server und einen Harness ohne Liste (Projektentscheid, 04.12.2026). Grund: Eine erfundene Klasse wäre
  eine falsche Aussage; `null` ist ehrlich und lässt sich später füllen. alt: „Empfehlung: (a); (b) überzeichnet die Klasse, (c) braucht
  eine neue Fassung. Entscheid beim Orchestrator.“
- **P5 Quelle der Datei des Inventars** (04.12.2026): die Datei aus `lauf.einstellungen` der Startdatei (15.19.3).
  alt: „Empfehlung: die Vorgabe der Routen; Entscheid im Vertrag `dienst`.“
- **P6 (a) Pflege ohne Gegenstück fällt weg** (Projektentscheid, 04.12.2026). Grund: Das Inventar zeigt den Bestand aus der
  Konfiguration; eine Liste `verwaist` ist eine spätere Option ohne Bruch. alt: „Empfehlung: (a), weil eine stillgelegte Route ihre
  Pflege behalten darf.“
- **P7 JSON Lines bleibt** (Projektentscheid, 04.12.2026); CSV nur, wenn die Firma es verlangt.
- **`export_tor.entwurf_sperrt`** (Entscheid des Orchestrators zum Export-Tor, 04.12.2026): Wahrheitswert, Vorgabe `true`, nur_firma;
  viertes Feld `entwurf_sperrt` der Pflichtendatei (15.19.1, 15.19.2).
- **Punkt 8: Statusliste und `verantwortlich` als Kennung einer Rolle bleiben** (Projektentscheid, 04.12.2026; Muster `routen_status`,
  A12).

Offen:

- **Satz in 15.1.1.** „Jede Option hat die Vorgabe „aus““ widerspricht `optionen.inventar` mit der Vorgabe „an“ (A94). 15.1 ist neu
  gefasst, 15.1.1 noch nicht. Die Neufassung gehört dem Eigentümer von 15.1.1.
- **Schreiben der Pflichtendatei im Dienst.** Wie bei der Regeldatei des Gate (OPEN 33) sind der Aufruf im Dienst und das Schreiben an
  den Ort von P1 nicht gebaut. Der Bau wartet auf G4 (Vertrag `dienst`, Nachtrag 04.12.2026, DI-P2; Projektentscheid, 04.12.2026).

Geschlossen: „Zeile beim Abschalten der Sperre über die Firmenvorgabe“ (Vertrag 5, Abschnitt 6.10; gebaut im Vertrag `dienst`, DI-P3;
Quelle `vorgabe` in `formate`, dort Punkt 10). alt: „**Zeile beim Abschalten der Sperre über die Firmenvorgabe.**
`setzen` hat die Zeile nach 15.6. Der Weg über `werte` (15.12.6, Schreibweg) schreibt keine Zeile nach Vertrag 5; der Helfer schreibt nur
sein Journal (15.12.3, „Rest, den der Helfer nicht trennt“). Die Zeile trägt der Vertrag der Protokollzeile nach.“
Geschlossen: „Feld des Hinweises im Dienst“ (Projektentscheid, 04.12.2026: Feld `pflichtenhinweise` der Nachricht `Einstellungen`,
nur für einen Admin; Vertrag `dienst`, Nachtrag 04.12.2026, DI-P1). alt: „**Feld des Hinweises im Dienst.** Welches Feld der Nachricht
`Einstellungen` die Hinweise von `pflichten::datei` trägt, legt der Vertrag `dienst` fest. Bis dahin gibt der Dienst sie nicht weiter.“
Geschlossen: „Umfang von P3“ (Projektentscheid, 04.12.2026: die bestehende Regel gilt, siehe P3 oben) und „Fall der Firmenvorgabe“
(Fälle `vorgabe-werte-pflichten` und `vorgabe-werte-pflichten-ungueltig`). alt: „**Umfang von P3.** … Entscheid beim Eigentümer des
Export-Tors, ob das reicht.“; „**Fall der Firmenvorgabe.** Ein Fall in `faelle-vorgabe/` mit den vier Schlüsseln in `werte` fehlt; die
Regel von 15.12.6 gilt ohne ihn.“

### 15.20 Datenklassen je Anbieter und Modell (A194; Entscheid zu A194, 04.12.2026)

Nachtrag 18.12.2026: Welche Route ein Konto überhaupt benutzen darf, regelt das Feld `routenfreigaben` der Firmenvorgabe (Abschnitt
15.24). Die Datenklassen dieses Abschnitts gelten danach weiter.

Der Admin legt je Anbieter und je Modell fest, welche Datenklassen das Modell sehen darf (A194). Grundlage ist der Vorschlag im Vertrag
`datentor` (`rust/spec/datentor/VERTRAG.md`, Nachtrag A194, Punkt 7). Die Form ist geändert: Statt eines Felds in Vertrag 2 gibt es
einen Schlüssel des Katalogs, wie bei `gate.sperrliste` und `kosten.preise`. Grund: Ein Feld in Vertrag 2 bräuchte eine Fassung 4,
die das Erststart-Profil (Fassung 2) nicht erreicht. Der Katalog hat die Ebenen, die Richtung „nur enger“, die Sicht mit Herkunft
(A178) und die Protokollzeile schon. Vertrag 2 trägt dafür kein Feld; sein Abschnitt „Datenklassen je Anbieter und Modell“ verweist
hierher.

- **Form.** Siehe die Zeile in Abschnitt 15.1:
  `[{"anbieter": "anb-a", "klassen": ["oeffentlich", "intern"]}, {"anbieter": "anb-a", "modell": "modell-a", "klassen": ["oeffentlich", "kundendaten"]}]`.
  `anbieter` hat die Form eines Routenschlüssels, `modell` die von `modell` in Vertrag 1 und Vertrag 2 Fassung 2 (Abschnitt „Ziel,
  Modell und Netzziele“). Beide sind derselbe Name wie im Vertrag `datentor` (Nachtrag A194, Punkt 1). `klassen` ist eine Auswahl, keine
  Höchstklasse: `["oeffentlich", "kundendaten"]` erlaubt `kundendaten`, aber nicht `intern`. Die Klassen prüft Stufe 7 gegen
  `stand.klassen`, wie bei `harnesses`, `modelle` und `leseklassen` (Abschnitt 15.11). Ein Eintrag ohne `modell` ist die Vorgabe des
  Anbieters für jedes seiner Modelle ohne eigenen Eintrag, auch für ein neu erkanntes Modell (A196 b).
- **Firma.** Auf der Ebene `firma` darf der Admin lockern, auch über die sichere Vorgabe hinaus: Ein Eintrag mit der höchsten Klasse für
  ein Cloud-Modell ist die Freigabe von Kundendaten für dieses Modell (A194). Stufe 8 gilt auf der Firma nie (Abschnitt 15.4).
- **Gruppe und Nutzer.** Dieselben Einträge, nur gleich oder enger; Wirkung ist der Schnitt mit der Auswahl oben (Feldart `schnitt`,
  Abschnitt 5.2). Es gibt keine neue Feldart und keinen neuen Code. Grund: Die Richtung ist dieselbe wie bei `harnesses` und `modelle`,
  nur je Paar statt je Klasse. Eine Klasse außerhalb der Auswahl oben ist `ebenen.lockerung` (Stufe 8). Die Auswahl oben für ein Paar ist
  sein Eintrag oben, für ein Modell ohne eigenen Eintrag der Eintrag seines Anbieters oben. Ein Paar ohne Eintrag oben nimmt jede
  Auswahl an. Grund: Die Ebenen kennen die sichere Vorgabe nicht, weil sie nicht wissen, ob ein Anbieter Cloud oder lokal ist. Das
  Datentor schneidet so ein Paar mit seiner sicheren Vorgabe (`sichere_vorgabe` unten), also lockert es nie. Weitere Ebenen (Firma je
  Nutzer) führt Fassung 2 nicht.
- **Anbieter unten engt Modell oben ein** (Entscheid zu A194, 04.12.2026). Ein Eintrag einer unteren Ebene ohne `modell` engt alle Modelle dieses Anbieters
  ein, auch Modelle mit eigenem Eintrag oben: Schnitt mit deren wirksamer Auswahl. Grund: Eine untere Ebene kann nur einengen, und ein
  Gruppen-Admin, der „Anbieter X nur öffentlich“ schreibt, erwartet das für alle Modelle von X.
- **Funktion.** `regelebenen::modellklassen::wirksam(stand, wer) -> Result<Vec<Modellklasse>, Modellfehler>` im Crate `regelebenen`,
  Modul `modellklassen`. Sie öffnet keine Datei und ruft keinen Dienst. `wer` ist das Pseudonym der Person oder keines; ohne Person zählt
  nur die Ebene `firma`. Es zählen die Firma, jede Gruppe, die `wer` in `stand.gruppen` nennt (in deren Reihenfolge; nach Stufe 14 ist
  es höchstens eine, sonst der Schnitt aller, strenger wie in Abschnitt 15.15) und die Ebene von `wer`.
- **Ausgabe.** Eine Liste, je Paar, das eine Ebene nennt, genau ein Eintrag
  `{"anbieter", "modell", "klassen", "herkunft", "sichere_vorgabe"}` (`Modellklasse::als_wert`); `modell` fehlt beim Eintrag des
  Anbieters.
  - `klassen`: die wirksame Auswahl in der Ordnung von `klassen`; leer heißt, das Modell sieht nichts.
  - `herkunft`: `firma`, `gruppe <schluessel>` oder `nutzer`, die tiefste Ebene, die die Auswahl des Paars geändert hat. Gleichstand
    ändert sie nicht (Abschnitt 5). Ein Modell, das unten zuerst genannt wird und dieselbe Auswahl wie sein Anbieter oben hat, behält
    dessen Herkunft.
  - `sichere_vorgabe`: `true`, wenn die Firma für das Paar keinen Eintrag hat, weder für das Modell noch für seinen Anbieter. Dann
    schneidet das Datentor `klassen` mit seiner sicheren Vorgabe. Bei `false` gilt `klassen` allein.
  - Ein Paar, das keine Ebene nennt, steht nicht in der Liste: „kein Eintrag“. Das Datentor nimmt dann den Eintrag seines Anbieters aus
    der Liste, sonst seine sichere Vorgabe (Vertrag `datentor`, Nachtrag A194, Punkt 3). Die sichere Vorgabe setzt das Tor, nicht der
    Lader.
  - Sortiert nach `anbieter`, dann `modell`, byte-genau; der Eintrag des Anbieters steht vor seinen Modellen. Kein Paar steht doppelt.
    Grund: Gleicher Stand gibt gleiche Liste, und das Tor findet den Eintrag des Anbieters vor den Modellen (hergeleitet).
- **Sicht.** `sicht` zeigt den Schlüssel wie jeden Katalogschlüssel (Abschnitt 15.5): `wert` ist dieselbe Liste in der Form des
  Schlüssels, ohne `herkunft` und `sichere_vorgabe`, sortiert wie oben; `herkunft` ist die tiefste Ebene, die die Liste geändert hat.
  Ein Admin hat `aenderbar` `true` und `grund` `null`, ein Nutzer `true` und `nur_strenger`. „Kundendaten freigegeben“ bei einem
  Cloud-Modell mit der höchsten Klasse zeigt die Oberfläche (A178, A195).
- **Firmenvorgabe.** `modellklassen` darf in `werte` der Firmenvorgabe stehen (Abschnitt 15.12.6), weil der Schlüssel im Bereich `admin`
  auf der Ebene `firma` stehen darf.
- **Freigaben.** `freigaben_entfernt` bleibt der Weg je Route und Kunde; es gibt kein neues Freigabefeld unterhalb der Firma.
- **Fehler.** Jeder Wert einer Ebene, die zählt, wird bei jedem Aufruf gegen seine Zeile im Katalog geprüft (Stufe 7). `setzen` und
  die Firmenvorgabe speichern einen ungültigen Wert nie; die Prüfung schließt einen von Hand gebauten Stand ab.

  | Code | Wann |
  |---|---|
  | `ebenen.wert_ungueltig` | Ein Wert von `modellklassen` auf einer Ebene, die für `wer` zählt, verletzt seine Zeile im Katalog oder ist `null` (`Modellfehler::Wert`). Ein Wert einer anderen Gruppe oder Person zählt nicht. |

  Ein Wert unten, der lockerer ist als oben (gespeichert, bevor oben enger wurde), ist kein Fehler; er wirkt nur als Schnitt (Fall
  `mk-lockerung-im-stand-wirkt-nicht`).
- **Wer sie ruft.** Das Datentor über den Dienst (OPEN 34). Bis dahin ruft kein Programm die Funktion.
- **Fälle** in `faelle-modellklassen/<name>.json` mit `erwartet-modellklassen/<name>.json`. Ein Fall nennt `name`, `anforderungen`,
  `beschreibung`, `stand` (Abschnitt 15.3) und `wer` (Pseudonym oder `null`). Die Erwartung nennt `code` und `modellklassen`: ohne Code
  die Liste, mit Code `null`. `pruefen.py` prüft Paarung, Felder, Codes, das Schema (`$defs/modellklassen_wirksam`), die Sortierung,
  die Ordnung der Klassen und dass jede Herkunft eine Ebene ist, die für `wer` zählt.

  | Fall | Inhalt |
  |---|---|
  | `mk-kein-eintrag` | Keine Ebene trägt einen Wert: leere Liste. |
  | `mk-firma-lockert` | Die Firma gibt einem Cloud-Modell die höchste Klasse, dazu ein Eintrag des Anbieters und eine leere Auswahl; sortiert. |
  | `mk-gruppe-enger` | Die Gruppe engt ein; der Nutzer wiederholt die Auswahl (Gleichstand). |
  | `mk-anbieter-unten-engt-modell-oben` | Entscheid oben: Ein Eintrag der Gruppe ohne Modell engt das Modell der Firma ein und ist sicher als Vorgabe des Anbieters. |
  | `mk-anbieter-unten-engt-anbieter-oben` | Der Nutzer engt den Anbieter und das Modell der Firma ein. |
  | `mk-modell-unten-nimmt-anbieter-oben` | Ein Modell unten ohne eigenen Eintrag oben schneidet den Anbieter oben. |
  | `mk-unten-ohne-eintrag-oben` | Ein Paar ohne Eintrag der Firma: `sichere_vorgabe` `true`. |
  | `mk-lockerung-im-stand-wirkt-nicht` | Ein lockerer Wert der Gruppe gibt keine Klasse dazu. |
  | `mk-ohne-person`, `mk-andere-gruppe` | Ohne Person nur die Firma; eine fremde Gruppe zählt nicht. |
  | `mk-wert-ungueltig-firma`, `mk-wert-ungueltig-gruppe`, `mk-wert-null` | `ebenen.wert_ungueltig`. |

  Fälle zu `setzen` und `sicht` in `faelle-setzen/`: `modellklassen-admin-angenommen` (die Firma lockert, Sicht mit Herkunft, `null`
  nimmt zurück), `modellklassen-form-ungueltig` (jede Formverletzung einzeln, 257 Einträge; gültig 256), `modellklassen-lockerung`
  (Gruppe und Nutzer, auch über den Eintrag des Anbieters: `ebenen.lockerung`) und `modellklassen-enger-angenommen` (Gruppe und Nutzer
  engen ein, ein Paar ohne Eintrag oben, Bereich falsch, ohne Adminrecht). Fälle zur Firmenvorgabe in `faelle-vorgabe/`:
  `vorgabe-werte-modellklassen*` (Abschnitt 15.12.6).
- **Tests des Crates.** Außentest `tests/faelle.rs`: `faelle_modellklassen` (jeder Fall; eine leere Liste, eine Auswahl und jeder
  Code), dazu `faelle_setzen` und `faelle_vorgabe`. Einheitstests in `modellklassen.rs`: `without_entries_nothing`,
  `the_company_loosens_and_sorts`, `a_provider_below_narrows_a_model_above`, `a_model_below_takes_its_provider_above`,
  `an_invalid_value_is_an_error`, `an_invalid_value_below_narrows_every_pair_to_nothing` und `loosening_against_the_pair_above`;
  in `katalog.rs`: `modellklassen_zeile` und `modellklassen_formen`.

### 15.21 Ansicht je Person (A162; Vorschlag, 16.12.2026)

A162: Ob eine Person das App-Fenster, den Browser oder beide nutzt, ist eine Einstellung der Admins je Person. Beide Ansichten zeigen
denselben Zustand (A118). Dieser Abschnitt legt Name, Werte, Wirkung, Fehlerfall und Prüfstellen fest. Er ist ein Vorschlag; offen sind
OPEN 36 bis 38. Im Pilot gibt es nur das Fenster (A179), die Vorgabe `fenster` lässt den Pilotstand also unverändert.

- **Name und Werte.** Das Feld `ansicht` der Firmenvorgabe, der Admin-Datei (Abschnitt 15.12). Die Werte sind `fenster`, `browser` und
  `beide`. Form:

  ```json
  "ansicht": {"vorgabe": "fenster",
              "eintraege": [{"ebene": "gruppe", "wer": "g-eins", "zugang": "beide"},
                            {"ebene": "nutzer", "wer": "konto-beispiel", "zugang": "browser"}]}
  ```

  - `vorgabe` (optional): der Wert der Firma für jeden, den kein Eintrag nennt. Fehlt er, gilt `fenster`.
  - `eintraege` (optional, 0 bis 4096): genau `ebene` (`gruppe` oder `nutzer`), `wer` und `zugang`. Bei `gruppe` ist `wer` der Schlüssel einer
    Gruppe (Kennungsform), bei `nutzer` das Konto der Person (Form wie in `admins`); der Dienst ordnet es dem Pseudonym zu, wie bei
    `leseklassen` (Abschnitt 15.2). Dasselbe Paar aus `ebene` und `wer` steht höchstens einmal.
  - Jede andere Form ist ungültig: ein unbekannter Schlüssel, ein anderer Typ, ein Wert außer den drei (auch `Fenster`), `null`, eine andere
    `ebene`, ein doppeltes Paar, mehr als 4096 Einträge. Ein ungültiges Feld ist kein Ladefehler der Firmenvorgabe (die Prüfung der Form
    lässt weitere Schlüssel zu, `rust/crates/regelebenen/src/vorgabe.rs:215`; `vorgabe::laden` ändert sich nicht); es gilt der Fehlerfall unten. Ort und Rechte der Datei sind die von Abschnitt 15.12.4.
- **Vorgabe `fenster` (H).** Grund 1: Der Pilot hat nur das Fenster (A179); mit der Vorgabe ändert sich nichts. Grund 2: Das Fenster hängt am
  lokalen Weg mit gemessenem Partner (DI-L11 Punkt 4); ein Betrachter über `dienst.sock` hat keinen gemessenen Partner (DI2 Punkt 8, DI-L11
  Punkt 7), und die Brücke kennt keine Person. Der Browser braucht also eine ausdrückliche Freigabe. Gegen die Vorgabe spricht nur, dass
  die Vorführung mit dem Browser (M1) den Wert braucht; sie läuft mit `beide` oder `browser` für ihre Person.
- **Wer sie setzt.** Nur ein Admin, durch Ändern der Firmenvorgabe (IT mit `sudo`; der Schreibhelfer nimmt nur `leseklassen`, Abschnitt
  15.12). Die Person setzt sie nie: Das Feld ist kein Schlüssel des Katalogs, darum lehnt `setzen` es für jeden Betrachter mit
  `ebenen.einstellung_unbekannt` ab, und `sicht` zeigt es nicht. Eine Angabe der Ansicht, der Startdatei oder der Umgebung ändert nichts.
- **Wirksamer Wert.** Der Eintrag `nutzer` der Person gilt zuerst, auch nach unten. Danach gilt der Eintrag `gruppe` ihrer Gruppe
  (`Stand::gruppe_des`), danach `vorgabe`. Die Herkunft ist `nutzer`, `gruppe <schluessel>` oder `firma`, wie in Abschnitt 15.5. Nennen
  zwei Einträge dieselbe Person, gilt der strengere (`fenster` vor `browser` vor `beide`). Ein Konto ohne Pseudonym trifft niemanden.
- **Fehlerfall: fail closed.** Fehlt die Person (kein Pseudonym, auch ein Pseudonym, das nicht die Form `^ps_[0-9a-f]{32}$` hat), gilt
  `fenster` mit der Herkunft `person_fehlt`, auch bei `vorgabe` `beide`. Ist das Feld ungültig, gilt `fenster` für jeden mit der Herkunft
  `ansicht_ungueltig`, auch für eine Person mit gültigem Eintrag. Grund: Eine kaputte oder unklare Einstellung darf den Weg ohne
  gemessenen Partner nie öffnen; das Fenster ist die strengere Antwort und zugleich die Vorgabe.
- **Wer prüft und wann.**

  | Stelle | Wann | Eingabe |
  |---|---|---|
  | Brücke | bei jeder Anfrage nach Form, `Host`, `Origin`, Token, Methode und Route, also vor jeder Verbindung zum Dienst (Vertrag `bruecke`, Abschnitt 21) | der Schlüssel `ansicht_zugang` der Startdatei |
  | Fenster | beim Start | noch keine (OPEN 38) |
  | Dienst | beim Annehmen der Verbindung | noch nicht gebaut (OPEN 36, Empfehlung) |

- **Ablehnung.** Zwei feste Codes mit je einem festen Satz für die Person:

  | Abgelehnte Ansicht | Code | Satz |
  |---|---|---|
  | Browser | `ansicht.browser_nicht_zugelassen` | „Für Ihr Konto ist der Browser nicht freigegeben. Öffnen Sie die Werkbank als App-Fenster.“ |
  | Fenster | `ansicht.fenster_nicht_zugelassen` | „Für Ihr Konto ist das App-Fenster nicht freigegeben. Öffnen Sie die Werkbank im Browser.“ |

  Kein stiller Rückfall: Die Ablehnung öffnet keine Sitzung, schaltet nicht auf die andere Ansicht um und lässt keine Eingabe durch. Der Satz
  nennt die andere Ansicht nur als Hinweis an die Person. Die Codes stehen in `regelebenen::ansicht` (`CODE_BROWSER`, `CODE_FENSTER`,
  `TEXT_BROWSER`, `TEXT_FENSTER`); die Brücke trägt eine Kopie von Code und Satz für den Browser, weil sie das Crate nicht einbindet.
- **Konsole.** `Wirksam::als_wert()` gibt `{"wert", "herkunft"}`: der wirksame Wert mit Herkunft (`firma`, `gruppe <schluessel>`, `nutzer`,
  `person_fehlt` oder `ansicht_ungueltig`). Die Konsole der Admins zeigt die Wahl so für jede Person. Wo sie sie zeigt, ist OPEN 37.
- **Funktion.** `regelebenen::ansicht` (reine Funktionen, keine Datei, kein Netz): `wirksam(inhalt, person, pseudonym) -> Wirksam`, mit
  `inhalt` gleich `Firmenvorgabe::inhalt`, `person` gleich `Person {pseudonym, gruppe}` und `pseudonym` gleich der Zuordnung von Konto zu
  Pseudonym; `pruefen(zugang, ansicht) -> Result<(), Ablehnung>`. `Zugang::erlaubt(Ansicht)` und `Zugang::aus_text` sind die Bausteine.
- **Fälle für die Abnahme nach A162.** Ausgangslage: zwei Personen, Anna auf `fenster`, Bert auf `browser`, beide mit Eintrag `nutzer`.
  Handlung: Beide melden sich an (Fenster und Browser). Erwartet: Anna kommt im Fenster hinein und im Browser nicht (403,
  `ansicht.browser_nicht_zugelassen`); Bert kommt im Browser hinein und im Fenster nicht (`ansicht.fenster_nicht_zugelassen`); jede sieht nur
  ihre Ansicht; die Konsole zeigt `fenster` und `browser` mit Herkunft `nutzer`. Heute geprüft sind die Bausteine einzeln (Tests unten); der Lauf
  mit zwei echten Personen braucht OPEN 36 und 38.

  | Fall (Test in `ansicht.rs`) | Inhalt |
  |---|---|
  | `without_a_field_the_default_is_the_window` | kein Feld, `null`, leeres Feld: `fenster`, Herkunft `firma` |
  | `the_company_value_counts` | `vorgabe` gilt für jeden, den kein Eintrag nennt |
  | `a_group_entry_beats_the_company_and_another_group_does_not_count` | Eintrag der Gruppe; fremde Gruppe und keine Gruppe zählen nicht |
  | `a_person_entry_beats_the_group_in_both_directions` | Person lockert und Person verschärft gegenüber der Gruppe |
  | `two_persons_see_only_their_own_choice` | Anna `fenster`, Bert `browser` (Abnahme nach A162) |
  | `an_account_without_a_pseudonym_matches_nobody` | ein Konto, das das System nicht kennt, trifft niemanden |
  | `two_entries_for_one_person_give_the_stricter` | zwei Konten mit demselben Pseudonym: der strengere Wert |
  | `a_missing_person_gets_the_window` | keine Person und ein falsches Pseudonym: `fenster`, `person_fehlt`, auch bei `vorgabe` `beide` |
  | `a_broken_field_gives_the_window_to_everybody` | 20 Formverletzungen einzeln: `fenster`, `ansicht_ungueltig`; 4096 Einträge gültig, 4097 nicht |
  | `a_refusal_has_a_fixed_code_and_sentence` | die Werte, die vier erlaubten Paare und die zwei Ablehnungen mit Code und Satz |
  | `the_console_shows_value_and_origin` | `{"wert", "herkunft"}` |
  | `the_field_is_no_key_of_the_catalogue_and_nobody_sets_it` | `setzen` für Admin und Nutzer: `ebenen.einstellung_unbekannt`, Stand unverändert; `sicht` ohne Eintrag |
  | `the_company_default_loads_with_the_field` | `vorgabe::laden` nimmt die Datei mit dem Feld an; ohne Datei gilt `fenster` |

  Fälle der Brücke: Vertrag `bruecke`, Abschnitt 21. Der Python-Referenzbau mit JSON-Fällen (`bau-faelle.py`) und die Außentests des Crates
  folgen, wenn OPEN 37 entschieden ist; bis dahin sind die Tests Einheitstests in `rust/crates/regelebenen/src/ansicht.rs`.
- **Einstellungsdatei.** Die Wahl steht nicht in der Einstellungsdatei von Vertrag 2 (`rust/spec/einstellungen/README.md`). Der Lader
  schreibt sie nicht, und das Crate `einstellungen` bleibt unverändert.

### 15.22 Modellstufen und Wahl nach Preis (A29, A87; Entscheid des Orchestrators, 17.12.2026)

Gebaut. Die Nummer 15.20 trägt die Datenklassen (A194) und 15.21 die Ansicht je Person; dieser Abschnitt hat darum die Nummer 15.22.

A29: Zonen, Stufen und die Modelle je Stufe sind reine Einstellung der Firma; das Produkt enthält keinen festen Stufen- oder
Modellnamen. A87: Der Preis wählt nur innerhalb der Stufe, nie eine Stufe tiefer; ein kostenfreies Modell derselben Stufe geht vor; die
Option „Modellwahl nach Preis“ hat die Vorgabe „aus“. Die Regel der Wahl steht im Vertrag `modellwahl`, Abschnitt 12
(`modellwahl::stufe::waehlen`). Dieser Abschnitt legt die zwei Schlüssel fest.

- **`modellwahl.stufen`.** Bereich `admin`, Ebene nur `firma`, Richtung `nur_firma`, Vorgabe `[]`. Die Form steht in der Zeile von
  Abschnitt 15.1:
  `[{"name": "alpha", "eintraege": [{"route": "r-eins", "modell": "m1"}, {"route": "r-eins", "modell": "m2"}]}, {"name": "beta", "eintraege": [{"route": "r-eins", "modell": "m3"}]}]`.
  Die Reihenfolge der Stufen ist ihre Rangfolge (die erste ist die höchste); die Reihenfolge der Paare ist die Reihenfolge der Wahl.
  Ein Name von Stufe, Route und Modell ist ein Text der Firma. Das Programm kennt keinen davon. Der Katalog prüft nicht, ob eine
  Route in der Einstellungsdatei steht (wie bei `kosten.preise`, Abschnitt 15.16); eine unbekannte Route macht ein Paar nur nicht
  wählbar.
- **`modellwahl.nach_preis`.** Bereich `admin`, Ebene nur `firma`, Richtung `nur_firma`, Vorgabe `false`. Ein Wert `true` lockert, wie
  jeder Schalter ohne Eintrag in `STRENGER_AN` und `LOCKER_AN`: Jede Änderung auf der Firma gilt als Lockerung (Abschnitt 15.12.7).
  Der Schalter ändert nur die Wahl innerhalb einer Stufe. Er ist als Lockerung geführt, weil die Richtung nicht entscheidbar ist
  (fail closed; die Änderung braucht den zweiten Admin). Eine Vorgabe ist nie „an“ (entschieden zu A127, 19.11.2026; A87 nennt „aus“
  selbst). Entscheid des decision 2026-12-17.
- **Fehler.** Eine verletzte Zeile ist `ebenen.wert_ungueltig` mit dem Schlüssel (Stufe 7 von 15.4, derselbe Code wie bei den anderen
  Schlüsseln). Ein eigener Code entsteht nicht. Gruppe und Nutzer sind `ebenen.ebene_gesperrt` (Stufe 5).
- **Leser.** Der Dienst bei einem Worker-Start mit `modell` `stufe:<name>` (Vertrag `modellwahl`, Abschnitt 12.3). Er liest beide Schlüssel
  und `kosten.preise` von der Ebene `firma`; ein Wert auf Gruppe oder Person zählt nie.
- **Preis.** Ein Paar hat den Preis des Eintrags `routen[route]` mit `modell` in `kosten.preise`, byte-genau; ohne Eintrag hat es keinen
  Preis. `kosten.mitschreiben` ändert daran nichts.
- **Fälle.** `faelle-setzen/`: `modellwahl-stufen-admin-angenommen` (Setzen, Sicht, Rücknahme mit `null`, Vorgaben), `modellwahl-form-ungueltig` (jedes
  Feld einzeln, dazu die Grenzen 16 Stufen und 16 Paare gültig und 17 ungültig) und `modellwahl-ebene-gesperrt` (Gruppe, Person, Nutzer ohne
  Adminrecht). Die Sicht jedes anderen Falls trägt die zwei Schlüssel mit ihrer Vorgabe.

### 15.23 Gruppen und Rollen aus dem Identitätsdienst der Firma (A211; Nachtrag 18.12.2026)

Gebaut: Lader, Abbildung und Wirkung in `regelebenen::identitaet`, der Leser der Datei in `vorgabe_leser::identitaet_lesen`, die
Anwendung im Dienst (`Ebenen::identitaet_laden`, `Ebenen::identitaet_auffrischen`, `Ebenen::identitaet_frist`). Grundlage ist der
Entwurf vom 18.12.2026 (`gruppen-rollen-entwurf.md`, jetzt ein Verweis auf diesen Abschnitt) mit dem Nachtrag zu stabilen Kennungen
(Anwenderanregung, 18.12.2026) und der Anwenderrückmeldung auf den Entwurf (18.12.2026: Snapshot eines verwalteten Dienstes, höchstens
15 Minuten, Konto über Aussteller und Subjekt). Die Anbindung an den Identitätsdienst selbst (etwa OIDC, LDAP oder AD), die Anmeldung und MFA baut die Firma. Das Produkt
liefert die Schnittstelle, ihre Prüfung und die Wirkung auf Regeln und Rechte. Abschnitt 15.2 „Wer Admin ist“ gilt weiter; dieser
Abschnitt ergänzt ihn.

#### 15.23.1 Grundsatz

- Ohne Anbindung gilt wie bisher die Kontenliste der Admins in der Firmenvorgabe (A177, Abschnitt 15.2).
- Mit Anbindung kommen Gruppen aus einer **Datei des Systems**, die der Anschluss der Firma schreibt. Das Produkt fragt den
  Identitätsdienst nie selbst. Der Rechner braucht so keinen Zugang zum Verzeichnis, und die Prüfung bleibt offline möglich.
- **Rollen binden nur an stabile Kennungen.** Eine Gruppe ist das Paar aus ihrer Quelle (`quelle`, der Namensraum einer
  Identitätsquelle, etwa `ad-firma` oder `oidc-firma`) und ihrer Kennung dort (`kennung`, etwa SID, objectGUID oder die Gruppen-ID von
  OIDC). Der Name einer Gruppe dient nur der Anzeige und entscheidet nie. Daraus folgt: Eine umbenannte Gruppe behält ihre Rolle. Eine
  neue Gruppe mit dem alten Namen erhält sie nicht. Dieselbe Kennung in zwei Quellen sind zwei Gruppen.
- **Die Person** steht in der Datei mit dem geprüften Aussteller und Subjekt (`iss` und `sub` von OIDC), nie mit einem Namen. Der
  Anschluss bindet sie autoritativ an die **Plattform-Konto-ID** des Kontos am Rechner (`konto_id`: `uid-<uid>` unter Linux,
  `sid-<SID in Kleinbuchstaben>` unter Windows). Das Produkt prüft diese ID gegen das System (`getpwnam_r`, `LookupAccountNameW`). Kennt
  das System das Konto unter einer anderen ID, erhält der Eintrag nichts (kollidierendes Konto). Rechte gehen nur über dieses Konto und
  sein Pseudonym.
- Eine fehlende, fehlerhafte oder abgelaufene Datei gibt **keine** Rechte (fail closed). Rechte aus der Datei entfallen dann; die
  Kontenliste der Admins gilt weiter.
- Ein Konto, eine Kennung, eine Quelle und ein Gruppenname der Datei stehen nie in einer Datei der Ebenen, in einer Protokollzeile oder
  im Stand. Der Dienst bildet Konten wie bisher auf Pseudonyme ab (Abschnitt 15.2).

#### 15.23.2 Die Datei `identitaet.json`

Ort: im Ordner der Firmenvorgabe (Abschnitt 15.12.4), Name `identitaet.json`. Ein verwalteter Systemdienst der Firma schreibt die Datei
als Snapshot, **atomar**: in eine neue Datei im selben Ordner, dann `rename` (Linux) oder `MoveFileExW` mit `MOVEFILE_REPLACE_EXISTING`
(Windows). Der Leser öffnet die Datei einmal und liest alle Bytes aus diesem einen Deskriptor; er sieht so nie eine halbe Datei.
**Herkunftsprüfung:** Der Leser prüft sie wie die Firmenvorgabe: Eigentümer root oder der Helfernutzer, Ordner und Eltern nach H3,
geöffnet ohne Folgen eines Verweises. Eine Datei eines anderen Eigentümers oder mit Schreibrecht für andere ist `identitaet.fehlt`.
Strenges JSON in UTF-8 (ein doppelter Schlüssel ist ungültig), höchstens 16 MiB.

```json
{"fassung": 1,
 "anschluss": "verzeichnis-der-firma",
 "erstellt": "2026-12-18T11:55:00Z",
 "gueltig_bis": "2026-12-18T12:10:00Z",
 "konten": [{"konto": "konto-p", "konto_id": "uid-1001",
             "person": {"aussteller": "https://anmeldung.example/realms/firma", "subjekt": "subjekt-2001"},
             "gruppen": [{"quelle": "ad-firma", "kennung": "S-1-5-21-7-1104", "name": "wb-admins"},
                         {"quelle": "ad-firma", "kennung": "S-1-5-21-7-1201", "name": "abteilung-a"}]},
            {"konto": "konto-q", "konto_id": "uid-1002",
             "person": {"aussteller": "https://anmeldung.example/realms/firma", "subjekt": "subjekt-2002"},
             "gruppen": [{"quelle": "ad-firma", "kennung": "S-1-5-21-7-1201"}]}]}
```

| Feld | Form | Bedeutung |
|---|---|---|
| `fassung` | `1` | Form der Datei |
| `anschluss` | Text, 1 bis 64 Zeichen ohne Steuerzeichen | Name des Anschlusses |
| `erstellt`, `gueltig_bis` | Zeit nach RFC 3339 in UTC, `JJJJ-MM-TTThh:mm:ssZ` oder `JJJJ-MM-TTThh:mm:ss.mmmZ` | `gueltig_bis` liegt höchstens 15 Minuten nach `erstellt`; ab `gueltig_bis` gilt die Datei als abgelaufen |
| `konten` | Liste, 0 bis 65 536 Einträge | je Konto am Rechner die Person und ihre Gruppen |
| `konten[].konto` | Benutzername am Rechner in der Form der Kontenliste (`[a-z_][a-z0-9_-]*`) | eindeutig in der Datei |
| `konten[].konto_id` | Text, 1 bis 1024 Zeichen: `uid-<uid>` (Linux), `sid-<SID in Kleinbuchstaben>` (Windows) | Plattform-Konto-ID; eindeutig in der Datei; das Produkt prüft sie gegen das System |
| `konten[].person` | Objekt mit genau `aussteller` (1 bis 1024 Zeichen) und `subjekt` (1 bis 256 Zeichen) | geprüfter Aussteller und Subjekt (OIDC `iss`, `sub`); das Paar ist eindeutig in der Datei |
| `konten[].gruppen` | Liste, 0 bis 256 Gruppen | jede Gruppe (Paar aus `quelle` und `kennung`) höchstens einmal |
| Gruppe | Objekt mit `quelle` (1 bis 1024 Zeichen), `kennung` (1 bis 256 Zeichen), optional `name` (1 bis 256 Zeichen), je ohne Steuerzeichen | `name` ist nur Anzeige |

Genau diese Felder; ein weiteres Feld ist ungültig. `erstellt` liegt nicht nach `gueltig_bis` und nicht nach der Zeit der Prüfung (eine
Datei aus der Zukunft ist ungültig). Gültigkeit (Anwenderrückmeldung, Vorschlag 2): Privilegierte Rechte aus der Datei gelten höchstens
15 Minuten ohne Erneuerung; der Lader weist eine Datei mit mehr als 15 Minuten zwischen `erstellt` und `gueltig_bis` ab. Der Dienst der
Firma gleicht im Normalbetrieb mindestens alle 5 Minuten ab und schreibt die Datei dann neu. Fehlt die Erneuerung, bleiben nur die Rechte
der Kontenliste (15.23.1).

Entscheide des Vertragsinhabers, 18.12.2026:
- Zeitform: nur UTC mit `Z`, Sekunden Pflicht, Bruchteile nur mit genau drei Stellen. Ein Versatz wie `+01:00` ist ungültig. Grund: eine
  Form, die der Lader ohne Uhrbibliothek eindeutig liest (`formate::kette::text_zeit`).
- Ablauf: Die Datei gilt bis vor `gueltig_bis`; zum Zeitpunkt `gueltig_bis` selbst ist sie abgelaufen.
- Zwei Konten mit derselben Person (Aussteller und Subjekt) oder derselben Plattform-Konto-ID machen die Datei ungültig. Grund: eine
  Person mit zwei Konten oder ein Konto mit zwei Personen wäre eine Zuordnung, die das Produkt nicht prüfen kann.
- Ein Konto mit `_` am Anfang erhält aus der Datei nichts, wie in der Kontenliste der Admins (OPEN 11). Ein Konto ohne Pseudonym
  erhält nichts (DI-L11 Punkt 4).
- Das Feld der Datei für den Anschluss heißt `anschluss` (im Entwurf `quelle`). Grund: `quelle` bezeichnet jetzt den Namensraum einer
  Kennung.
- Die Quelle einer Gruppe darf bis 1024 Zeichen lang sein. Grund: sie kann die URL eines Ausstellers sein.

#### 15.23.3 Die Abbildung in der Firmenvorgabe

Welche Gruppe was bewirkt, legt die IT in der Firmenvorgabe fest, nie die Datei aus 15.23.2. Die Abbildung nennt jede Gruppe mit
`quelle` und `kennung`; `name` ist erlaubt und nur Anzeige:

```json
"identitaet": {"datei": true,
               "admins":   [{"quelle": "ad-firma", "kennung": "S-1-5-21-7-1104", "name": "wb-admins"}],
               "einsicht": [{"quelle": "ad-firma", "kennung": "S-1-5-21-7-1105", "name": "wb-revision"}],
               "freigabe": [{"quelle": "ad-firma", "kennung": "S-1-5-21-7-1301", "name": "fachfreigabe"}],
               "freigaberolle": true,
               "teams":    [{"quelle": "ad-firma", "kennung": "S-1-5-21-7-1201", "name": "abteilung-a", "gruppe": "g-team-a"},
                            {"quelle": "oidc-firma", "kennung": "0b6f2c1e", "gruppe": "g-team-b"}]}
```

- `datei`: Schalter, Pflicht. Nur mit `true` liest das Produkt die Datei. Mit `false` gilt die Abbildung nicht.
- `admins`: Wer in einer dieser Gruppen ist, ist Admin (A27, A177). Die Kontenliste der Admins gilt nur im Notfall (15.23.4,
  Regel 7; Nachtrag 18.12.2026; alt: „Die Kontenliste der Admins gilt zusätzlich.“).
- `einsicht`: Wer in einer dieser Gruppen ist, hat die Rolle `einsicht` (Protokoll einsehen, A103).
- `freigabe` (Nachtrag 18.12.2026): Wer in einer dieser Gruppen ist, hat die Rolle `freigabe` (fachliche Einzelfreigabe, 15.23.4,
  Regel 8).
- `freigaberolle` (Nachtrag 18.12.2026): Schalter, optional, Vorgabe `false`. Mit `true` gibt nur die Rolle `freigabe` eine fachliche
  Einzelfreigabe; `admin` allein reicht nicht. Die Option steht nur in der Firmenvorgabe, keine Ebene darunter setzt sie (wie
  `nur_firma`). Grund: Firmen trennen technische Verwaltung und fachliche Freigabe (Anwenderrückmeldung zu A211).
- `teams`: Gruppe des Identitätsdienstes → Kennung `gruppe` einer Gruppe der Ebene Team/Rolle (A26). Die Regeln dieser Gruppe gelten für
  die Mitglieder. Die Mitglieder der Gruppe kommen dann aus der Datei, nicht aus `gruppen[].mitglieder` der Firmendatei. Mehrere Gruppen
  des Identitätsdienstes dürfen auf dieselbe Kennung zeigen; deren Mitglieder zählen zusammen.
- Zwei Gruppen sind gleich, wenn `quelle` und `kennung` gleich sind. Der Name zählt nie.
- Steht eine Gruppe in der Abbildung, die in der Datei bei niemandem vorkommt, ist das kein Fehler.
- Entscheid des Vertragsinhabers, 18.12.2026: `admins`, `einsicht`, `freigabe` und `teams` sind je optional (fehlt einer, ist er leer),
  je höchstens 256 Einträge. `freigaberolle: true` mit `datei: false` ist ein Ladefehler, weil dann niemand die Rolle haben könnte. Ein weiterer Schlüssel, eine Gruppe ohne `quelle` oder `kennung` (etwa nur ein Name), dieselbe Gruppe zweimal in einer
  Liste oder eine leere `gruppe` ist ein Ladefehler der Firmenvorgabe (`firmenvorgabe.ladefehler`, H4). Grund: ein Tippfehler in der
  Abbildung soll nicht still Rechte ändern, und ein Name allein darf nie eine Rolle tragen.

#### 15.23.4 Regeln der Wirkung

1. Jede Prüfung eines Rechts nutzt den aktuellen Stand der Datei. Ist die Datei fehlend, ungültig oder abgelaufen, gilt kein Recht aus
   ihr und keines aus einer früheren Datei, auch nicht für eine laufende Sitzung bei ihrer nächsten Prüfung. Gebaut: Der Dienst liest
   die Datei beim Start und vor jeder Prüfung eines Rechts (`EinstellungSetzen`, Nachricht `Einstellungen`) erneut, sobald 10 Sekunden
   seit dem letzten Lesen vergangen sind oder `gueltig_bis` erreicht ist (`Ebenen::identitaet_faellig`). Dazwischen prüft er bei jeder
   Frage „Admin?“ `gueltig_bis` gegen die Uhr.
2. Wird ein Konto aus einer Admin-Gruppe genommen, wird es ab dem nächsten gültigen Stand als Admin abgewiesen (Fall
   `identitaet-entzug`).
3. Ist eine Person in mehreren Teams der Abbildung, gelten die Regeln aller dieser Teams zusammen; jede Ebene darf dabei nur verschärfen.
   Gebaut: `setzen` und `sicht` setzen jede Gruppe der Person in die Kette der Ebenen, in der Reihenfolge der Firmendatei
   (`Stand::gruppen_des`), zwischen `firma` und `nutzer`; die Zusammenführung jeder Feldart nimmt einer Gruppe nur, was sie verschärft
   (Abschnitt 6). Das gilt für jede Gruppe, nicht nur aus der Datei (Fall `identitaet-mehrere-teams`).
4. Eine Änderung der wirksamen Rechte schreibt eine Zeile `{"art": "identitaet.rolle", "wer": <Pseudonym>, "alt": [...], "neu": [...]}` mit
   den Rollen `admin`, `einsicht` und `freigabe` (eine leere Liste ist ein Nutzer ohne Rolle), nie mit Konto, Plattform-Konto-ID, Aussteller,
   Subjekt, Kennung, Quelle oder Gruppennamen (`identitaet::wechsel`). Der Dienst gibt sie heute als Zeile
   `wb-dienst: identitaet: <Zeile>` auf stderr aus (15.23.7).
5. Ein Agent oder Nutzer kann weder die Datei noch die Abbildung ändern; beide sind Dateien des Systems. Der Schreibweg (15.12) ändert nur
   `leseklassen` und `werte`; das Feld `identitaet` bleibt, wie es ist. `setzen` kennt keinen Schlüssel dafür.
6. Entscheid des Vertragsinhabers, 18.12.2026: Teams sind Einschränkungen, keine Rechte. Ist die Datei ungültig, fehlt sie oder ist sie
   abgelaufen, bleiben die Mitglieder der Teams aus der letzten gültigen Datei (Fall `identitaet-fehlt-entzieht-rechte`). Gab es noch
   keine gültige Datei, bleiben die Mitglieder aus `gruppen[].mitglieder` der Firmendatei. Grund: Fällt die Datei aus, soll eine Regel des
   Teams nicht still entfallen; das wäre eine Lockerung.
7. Nachtrag 18.12.2026 (Freigabe des Betreibers; Anwenderrückmeldung zu A211): Die Kontenliste der Admins (Abschnitt 15.2) gilt mit dem Feld
   `identitaet` nur als Notfall. Ist die Datei gültig, sind nur die Mitglieder der Admin-Gruppen Admins (`anwenden` setzt
   `stand.admins` dann allein aus der Datei). Fehlt die Datei, ist sie abgelaufen oder ungültig, sind die Konten der Liste Admins im
   Notfall (`Rollen::notfall`). Jede Nutzung eines solchen Rechts schreibt vorher die Zeile `admin.notfall` in die Kette (Vertrag 5,
   Abschnitt 6.16) mit dem Pseudonym (`wer`) und dem Code der Datei (`grund`), nie dem Konto. Der Dienst schreibt sie vor einer
   Änderung, für die die Person das Admin-Recht braucht, und vor der Sicht eines Admins. Kann er die Zeile nicht schreiben, gibt er das
   Recht nicht (fail closed). Ohne das Feld `identitaet` gilt die Kontenliste wie bisher (Abschnitt 15.2).
8. Nachtrag 18.12.2026 (Freigabe des Betreibers): Mit `freigaberolle: true` darf eine fachliche Einzelfreigabe (Vertrag `dienst`,
   DI-L6; `mcp.entscheiden`) nur geben, wer die Rolle `freigabe` aus der gültigen Datei hat (`identitaet::freigabe_pruefen`). Sonst,
   und wenn niemand die Rolle hat (auch ohne gültige Datei), lehnt der Dienst mit `dienst.freigaberolle_fehlt` ab, bevor er den Nachweis
   bildet. Mit `false` oder ohne das Feld gilt DI-L6 wie bisher. Entscheid 18.12.2026 (AP im Auftrag des Betreibers, fail closed):
   Ist eine Firmenvorgabe konfiguriert, aber nicht ladbar oder ungültig, gibt der Dienst keine Freigabe (`dienst.vorgabe_ungueltig`),
   auch ohne die Option. Ohne konfigurierte Firmenvorgabe gilt DI-L6 wie bisher.

#### 15.23.5 Codes

| Code | Wann | Wirkung |
|---|---|---|
| `identitaet.fehlt` | `identitaet.datei` ist true, die Datei fehlt, ist nicht lesbar oder besteht die Prüfung des Lesers nicht | keine Rechte aus der Datei |
| `identitaet.ungueltig` | Form nach 15.23.2 verletzt | keine Rechte aus der Datei |
| `identitaet.abgelaufen` | die Zeit ist `gueltig_bis` oder später | keine Rechte aus der Datei |
| `identitaet.team_unbekannt` | `teams` nennt eine Kennung, die keine Gruppe der Ebene ist | Firmenvorgabe ungültig wie bei einer unbekannten Gruppe: kein Admin, auch nicht aus der Kontenliste |
| `dienst.freigaberolle_fehlt` | `freigaberolle` ist `true`, und das Konto hat die Rolle `freigabe` nicht, oder niemand hat sie | keine Freigabe; der Betrachter bekommt `Ablehnung` mit diesem `grund` (Regel 8) |
| `dienst.vorgabe_ungueltig` | eine Firmenvorgabe ist konfiguriert, aber nicht ladbar oder ungültig | keine Freigabe, auch ohne die Option; `Ablehnung` mit diesem `grund` (Regel 8) |

Jeder Code steht im Protokoll (`{"art": "identitaet.code", "code": ...}`) und beim Dienst als Zeile `wb-dienst: identitaet: <code>`
auf stderr; `identitaet.team_unbekannt` steht als Code der Firmenvorgabe in der Kette (Nachtrag 04.12.2026, DI-P3). Der Inhalt der
Datei steht dort nie. Der Dienst führt heute keine Gruppen der Ebene (Abschnitt 15.12, wie bei einem Eintrag `ebene: gruppe` in
`leseklassen`); im Dienst ergibt darum jeder Eintrag von `teams` `identitaet.team_unbekannt`.

#### 15.23.6 Prüfung (Außentest von A211)

Die Fälle stehen in `faelle-identitaet/` mit `erwartet-identitaet/`; `bau-faelle.py` schreibt sie (`lauf_identitaet`), der Test
`faelle_identitaet` in `crates/regelebenen/tests/faelle.rs` liest sie. Ausgangslage: Firmenvorgabe ohne Kontenliste der Admins, eine Gruppe
`g-team-a` mit der Regel „harnesses für kundendaten nur copilot“; eine Testdatei meldet P in der Admin-Gruppe
(`ad-firma`, `S-1-5-21-7-1104`) und Q in der Gruppe von Team A.

| Fall | Erwartet |
|---|---|
| `identitaet-admin-gruppe` | P ändert eine Admin-Einstellung; Q nicht (`ebenen.nicht_befugt`, protokolliert) |
| `identitaet-team-regel` | für Q gilt die Regel von Team A (`ebenen.lockerung`); P darf denselben Wert setzen |
| `identitaet-gruppe-umbenannt` | gleiche Quelle und Kennung, neuer Name: P bleibt Admin (T4, Fall 1) |
| `identitaet-alter-name-neue-gruppe` | alter Name, andere Kennung: P wird kein Admin (T4, Fall 2) |
| `identitaet-quellen-getrennt` | gleiche Kennung und gleicher Name in `oidc-firma`: P wird kein Admin (T4, Fall 3) |
| `identitaet-entzug` | eine neue Datei nimmt P aus der Admin-Gruppe: P wird abgewiesen; Zeile `identitaet.rolle` mit `alt: ["admin"]`, `neu: []` |
| `identitaet-datei-fehlt` | `identitaet.fehlt`; keinem gelingt die Änderung |
| `identitaet-datei-kaputt` | kein JSON: `identitaet.ungueltig`; keinem gelingt die Änderung |
| `identitaet-datei-form` | ein Konto zweimal: `identitaet.ungueltig` |
| `identitaet-person-doppelt` | zwei Konten mit demselben Aussteller und Subjekt: `identitaet.ungueltig` |
| `identitaet-konto-id-doppelt` | zwei Konten mit derselben Plattform-Konto-ID: `identitaet.ungueltig` |
| `identitaet-konto-kollision` | die Datei nennt `konto-p` mit der Plattform-Konto-ID eines anderen Kontos: P erhält nichts |
| `identitaet-datei-abgelaufen` | Zeit gleich `gueltig_bis`: `identitaet.abgelaufen`; keinem gelingt die Änderung |
| `identitaet-gueltigkeit-zu-lang` | 16 Minuten zwischen `erstellt` und `gueltig_bis`: `identitaet.ungueltig` |
| `identitaet-aus-der-zukunft` | `erstellt` nach der Zeit der Prüfung: `identitaet.ungueltig` |
| `identitaet-mehrere-teams` | Q in Team A (nur copilot) und Team B (nur claude): copilot ist für Q eine Lockerung; P darf es setzen |
| `identitaet-fehlt-entzieht-rechte` | die Datei war gültig und fehlt: P verliert das Recht, die Regel von Team A bleibt für Q |
| `identitaet-kontenliste-bleibt` | die Datei fehlt; das Konto der Kontenliste bleibt Admin, aber nur als Notfall (`notfall`) |
| `identitaet-kontenliste-nur-notfall` | die Datei ist gültig: nur ihre Admins; das Konto der Kontenliste ist kein Admin (Regel 7) |
| `identitaet-freigabe-option-aus` | ohne `freigaberolle`: Admin und Nutzer ohne Rolle geben eine Freigabe wie bisher |
| `identitaet-freigabe-mit-rolle` | `freigaberolle` an, Q hat die Rolle `freigabe`: Q gibt die Freigabe |
| `identitaet-freigabe-ohne-rolle` | `freigaberolle` an, P ist Admin ohne die Rolle: `dienst.freigaberolle_fehlt` |
| `identitaet-freigabe-niemand` | `freigaberolle` an, niemand hat die Rolle: `dienst.freigaberolle_fehlt` für alle |
| `identitaet-freigabe-ohne-datei` | `freigaberolle` an, die Datei fehlt: `dienst.freigaberolle_fehlt` |
| `identitaet-freigaberolle-ohne-datei` | `freigaberolle: true` mit `datei: false`: `firmenvorgabe.ladefehler`, keine Freigabe (`dienst.vorgabe_ungueltig`) |
| `identitaet-freigabe-vorgabe-ungueltig` | ungültige Firmenvorgabe ohne die Option: keine Freigabe (`dienst.vorgabe_ungueltig`) |
| `identitaet-einsicht` | R in der Gruppe der Revision hat die Rolle `einsicht`, kein Admin-Recht |
| `identitaet-unterstrich` | ein Konto mit `_` am Anfang und ein Konto ohne Pseudonym werden kein Admin |
| `identitaet-team-unbekannt` | `identitaet.team_unbekannt`; die Firmenvorgabe ist ungültig |
| `identitaet-abbildung-ungueltig` | ein fremder Schlüssel in `identitaet`: `firmenvorgabe.ladefehler` |
| `identitaet-abbildung-nur-name` | die Abbildung nennt eine Gruppe nur mit Namen: `firmenvorgabe.ladefehler` |
| `identitaet-datei-aus` | `datei: false`: keine Datei, kein Code, P kein Admin |

Die Zeit der Prüfung ist in jedem Fall `jetzt`; die Testdateien gelten 15 Minuten. In keinem Fall steht ein Konto, eine
Plattform-Konto-ID, ein Aussteller, ein Subjekt, eine Kennung, eine Quelle oder ein Gruppenname der Datei in einer Zeile; Referenz und
Test prüfen das je Fall. Der Leser hat einen eigenen Test (`vorgabe-leser`, `the_file_of_the_identity_service_is_read_with_the_same_check`),
der Dienst einen für Start, Neulesen im Lauf (Entzug und Ausfall), Ablauf, kollidierende Konten und unbekanntes Team
(`identitaet_wirkt_im_dienst`, `identitaet_im_lauf_neu_gelesen`), einen für die Zeile `admin.notfall` in der Kette und das fehlende
Recht ohne sie (`identitaet_notfall_nur_mit_zeile`) und einen für die Rolle `freigabe` (`identitaet_freigabe_nur_mit_rolle`).

#### 15.23.7 Offen

Keiner dieser Punkte hindert die Firma, den Anschluss zu bauen: Form der Datei, Form der Abbildung, Gültigkeit, Codes und Fälle stehen fest.

1. Gruppen im Dienst: Der Dienst führt keine Gruppen der Ebene; `teams` wirkt darum heute nur in der Bibliothek und den Fällen.
2. Rolle `einsicht`: Der Dienst bildet sie, aber noch kein Leser des Protokolls fragt sie ab (A103).
3. Windows: `vorgabe_leser::identitaet_lesen` liest unter Windows noch nicht; dort gilt immer `identitaet.fehlt` (keine Rechte).
4. Zeilen des Dienstes: `identitaet.rolle` und `identitaet.code` gehen heute auf stderr, noch nicht in die Kette des Protokolls
   (Vertrag 5). `admin.notfall` steht in der Kette (Regel 7).
5. Kontenliste der Admins: geschlossen (Nachtrag 18.12.2026, Regel 7). alt: „Die Firma wünscht sie nur für geregelte, protokollierte
   Notfälle. Heute gilt sie nach Abschnitt 15.2 (E1, Projektentscheid 26.11.2026) neben der Datei; eine Einschränkung ist eine
   Entscheidung des Betreibers.“
6a. Text der Ablehnung `dienst.freigaberolle_fehlt` in der Oberfläche: Die Ansicht zeigt heute den Code; eine Meldung in Worten gehört
   der Oberfläche (Vertrag `seite`).
6b. Geschlossen (Entscheid 18.12.2026, fail closed, Regel 8): Eine konfigurierte, aber ungültige Firmenvorgabe gibt keine Freigabe
   (`dienst.vorgabe_ungueltig`). alt: „Ist die Firmenvorgabe selbst ungültig, kennt der Dienst die Option `freigaberolle` nicht; dann gilt
   DI-L6 wie ohne das Feld, wie für jeden Wert einer ungültigen Firmenvorgabe.“
6. Grenze von A211: A211 ist die Schnittstelle für den Pilot. Sie ersetzt keine zentrale Sperrung laufender Prozesse und Verbindungen;
   der Entzug wirkt bei der nächsten Prüfung eines Rechts.
7. Offene Fragen: (1) Welche Kennungen liefert der Anschluss je Gruppe (Quelle und Kennung, etwa die ID eines Identitätsdienstes oder die
   objectGUID aus AD)? (2) Welche Gruppen (Quelle und Kennung) sollen Admin, Einsicht und Teams werden?

### 15.24 Routenfreigaben je Konto (Nachtrag 18.12.2026)

Gefordert: Routenfreigaben gelten persönlich. Die IT legt in der Firmenvorgabe fest, welches Konto welche Route benutzen darf.
Gebaut: Lader und Entscheidung in `regelebenen::routenfreigaben`, die Prüfung an der Stelle als Stufe 16b (Vertrag 6, Abschnitt 4,
„Stufe 16b an der Stelle“), das gemessene Konto im Dienst.

#### 15.24.1 Grundsatz

Ohne das Feld `routenfreigaben` darf jedes Konto jede Route, wie bisher. Mit dem Feld ist es eine Positivliste: Eine Route ohne Freigabe
für das Konto ist gesperrt, auch eine lokale. Eine leere Liste sperrt jede Route.

#### 15.24.2 Form

`routenfreigaben` ist eine Liste von höchstens 64 Objekten. Jedes Objekt hat genau diese Schlüssel:

| Schlüssel | Pflicht | Form |
|---|---|---|
| `route` | ja | Schlüssel einer Route in Kennungsform; jede Route höchstens einmal in der Liste |
| `alle` | nein | Wahrheitswert; `true` gibt die Route jedem Konto frei, auch einem Start ohne Konto |
| `konten` | nein | Liste von höchstens 4096 Konten in der Form der Liste `admins`, keines doppelt |
| `gruppen` | nein | Liste von Gruppen in der Form von 15.23.3 (`quelle`, `kennung`, optional `name`), jedes Paar einmal |

Jede andere Form ist `firmenvorgabe.ladefehler`. Eine Route, die die Einstellungsdatei nicht kennt, ist kein Fehler; sie gibt nichts
frei. Ein Konto mit `_` am Anfang steht in der Form gültig in der Liste, bekommt aber nie eine Freigabe (wie OPEN 11 bei `admins`).

Beispiel:

```json
"routenfreigaben": [
  {"route": "lokal-firma", "alle": true},
  {"route": "cloud-beispiel", "konten": ["konto-p"], "gruppen": [{"quelle": "ad-firma", "kennung": "S-1-5-21-7-1201", "name": "ki-cloud"}]}
]
```

#### 15.24.3 Entscheidung (`routenfreigaben::darf`)

In dieser Reihenfolge; die erste zutreffende Regel entscheidet:

1. Kein Feld: frei.
2. Kein Eintrag für die Route: gesperrt.
3. `alle` ist `true`: frei.
4. Kein Konto oder ein Konto mit `_` am Anfang: gesperrt.
5. Das Konto steht in `konten` (Byte für Byte): frei.
6. Eine Gruppe des Kontos steht in `gruppen` (Quelle und Kennung, nie der Name): frei.
7. Sonst gesperrt.

Die Gruppen eines Kontos kommen nur aus einer gültigen Datei `identitaet.json` (15.23.2), und nur wenn die Firmenvorgabe Gruppen
abbildet (`identitaet.datei` ist `true`). Der Eintrag der Datei muss das Konto und seine Plattformkennung (`uid-<uid>` oder `sid-<SID>`)
nennen, die der Dienst gemessen hat (`routenfreigaben::gruppen_des`). Fehlt die Datei, ist sie ungültig oder abgelaufen, oder nennt sie
das Konto mit einer anderen Kennung, zählt keine Gruppe (fail closed). Die Prüfung der Datei ist `identitaet::pruefen`; es gibt keine
zweite Leselogik.

#### 15.24.4 Wo geprüft wird

Die Stelle prüft die Freigabe beim Start (Vertrag 6, Stufe 16b). Ihre Hülle liest die Firmenvorgabe und daneben `identitaet.json` mit
demselben Eigner wie die Firmenvorgabe. Ist die Firmenvorgabe konfiguriert, aber nicht lesbar oder nicht sicher, sperrt die Stelle
jeden Start (`stelle.route_nicht_freigegeben`). Der Dienst schickt das gemessene Konto des Starts mit; ein Worker läuft für das Konto
seines Orchestrators. Keine Zeile nennt ein Konto oder eine Gruppe.

#### 15.24.5 Grenzen

1. Die Stelle vertraut dem Kern-Dienst beim Konto: Er misst es am Socket (DI-L11), die Stelle sieht die Person nicht selbst.
2. Die Freigabe wirkt beim Start. Eine laufende Sitzung behält ihre Route, bis sie endet; ein Entzug wirkt beim nächsten Start.
3. Die Stelle liest `identitaet.json` bei jedem Start neu, dessen Eintrag Gruppen nennt, denn der Snapshot gilt höchstens 15
   Minuten. Die Firmenvorgabe selbst liest sie nur bei ihrem Start; eine geänderte Liste `routenfreigaben` wirkt nach einem Neustart der Stelle.
   Eine abgelaufene Datei gibt keine Gruppe.
4. Unter Windows liest die Hülle der Stelle keine Firmenvorgabe (Vertrag 6, Abschnitt 16.4); dort gibt es das Feld noch nicht.
5. Nur die Stelle setzt die Freigabe durch. Läuft der Dienst ohne Stelle (`lauf.stelle` fehlt), prüft niemand die Freigabe. Eine
   Firmenvorgabe mit `routenfreigaben` braucht darum die Stelle.

### 15.25 Freigabe der Modelle je Anbieter und Modell (A196 a; Nachtrag A196, 18.12.2026)

A196 (a): Der Admin stellt je Anbieter ein, ob ein neu erkanntes Modell sofort nutzbar ist oder erst nach seiner Freigabe. Die Vorgabe
ist „erst nach Freigabe“. Eine Einstellung für das Modell selbst geht der Vorgabe des Anbieters vor. Der Vertrag `datentor` legt fest,
dass dieser Teil nicht ins Tor gehört (`rust/spec/datentor/VERTRAG.md`, Abschnitt 9). Er steht darum hier als Schlüssel des Katalogs
neben `modellklassen` (Abschnitt 15.20), mit derselben Begründung: Ebenen, Richtung „nur enger“, Sicht mit Herkunft und Protokollzeile
gibt es schon. Der Leser ist die Modellwahl: Ein Modell ist nur wählbar, wenn es freigegeben ist (Vertrag `modellwahl`, Abschnitt 13).

- **Form.** Siehe die Zeile in Abschnitt 15.1. Ein Eintrag hat genau eine von zwei Formen:
  - `{"anbieter": "anb-a", "neue_modelle": "sofort"}` oder `"nach_freigabe"`: die Vorgabe des Anbieters für jedes seiner Modelle ohne
    eigenen Eintrag, auch für ein neu erkanntes.
  - `{"anbieter": "anb-a", "modell": "modell-a", "freigegeben": true}` oder `false`: die Einstellung für das Modell selbst.

  `anbieter` hat die Form eines Routenschlüssels und ist derselbe Name wie `anbieter` einer Liste im Vertrag `modellwahl` (Abschnitt
  1). `modell` hat die Form von `modell` in Vertrag 1, nie `null`. Kein Paar aus `anbieter` und `modell` steht doppelt; der Eintrag des
  Anbieters ist ein eigenes Paar. Höchstens 1024 Einträge. Grund: Eine Liste der Modellwahl hat höchstens 200 Modelle (Vertrag
  `modellwahl`, Abschnitt 1). Fünf volle Anbieter mit ihrem Eintrag passen, und ein Eintrag bleibt stehen, wenn sein Modell wegfällt
  (hergeleitet).
- **Was frei ist.** Nach den Einträgen eines Werts gilt für ein Paar: der Eintrag des Paars, sonst der Eintrag seines Anbieters
  (`sofort` ist frei), sonst „nicht frei“ (`nach_freigabe`). Dasselbe Modell bei einem anderen Anbieter ist ein anderes Paar; dort gilt
  nur der Eintrag jenes Anbieters (A196).
- **Firma.** Nur die Firma gibt frei. Stufe 8 gilt auf der Firma nie (Abschnitt 15.4).
- **Gruppe und Nutzer.** Dieselben Einträge, nur gleich oder enger (Feldart `schnitt`, Abschnitt 5.2). Ein Paar bleibt frei, solange
  keine Ebene darunter es zurückzieht. Zurück zieht ein Eintrag des Paars mit `freigegeben` `false`, sonst ein Eintrag seines Anbieters
  mit `nach_freigabe`. Wie bei `modellklassen` zieht ein Eintrag des Anbieters unten auch ein Modell mit eigenem Eintrag oben zurück
  (Entscheid zu A194, 04.12.2026). Eine Freigabe unten, die oben nicht frei ist, ist `ebenen.lockerung` (Stufe 8). Anders als bei
  `modellklassen` gilt das auch für ein Paar ohne Eintrag oben. Grund: Die Vorgabe `nach_freigabe` kennen die Ebenen selbst; sie hängt
  nicht an der Art des Anbieters. Es gibt keine neue Feldart und keinen neuen Code.
- **Unabhängig von der Messung.** Ein Eintrag hängt an keiner Liste der Modellwahl. Er bleibt stehen, wenn sein Modell aus der jüngsten
  Messung fällt. Er gilt wieder, sobald die Werkbank genau dieses Modell beim genau selben Anbieter wieder erkennt, ohne Handgriff des
  Admins (A196). Dasselbe gilt für die Datenklassen in `modellklassen` (A194). Fall `mf-wiederkehr-mit-klassen`; die Folge der Messungen
  rechnet der Vertrag `modellwahl` (Fälle `wiederkehr-*`).
- **Funktion.** `regelebenen::modellfreigabe::wirksam(stand, wer) -> Result<Vec<Modellfreigabe>, Freigabefehler>` im Crate
  `regelebenen`, Modul `modellfreigabe`. Sie öffnet keine Datei, ruft keinen Dienst und liest keine Messung. Es zählen dieselben Ebenen
  wie in Abschnitt 15.20: die Firma, jede Gruppe, die `wer` nennt, und die Ebene von `wer`; ohne Person nur die Firma.
- **Ausgabe.** Eine Liste, je Paar, das eine Ebene nennt, genau ein Eintrag in der Form des Schlüssels mit `herkunft`
  (`Modellfreigabe::als_wert`): `{"anbieter", "neue_modelle", "herkunft"}` für den Anbieter, `{"anbieter", "modell", "freigegeben",
  "herkunft"}` für ein Modell.
  - `neue_modelle` und `freigegeben` sind die wirksame Freigabe.
  - `herkunft`: `firma`, `gruppe <schluessel>` oder `nutzer`, die tiefste Ebene, die die Freigabe des Paars geändert hat. Gleichstand
    ändert sie nicht. Ein Paar, das unten zuerst genannt wird, nimmt die Freigabe oben: beim Modell den Eintrag seines Anbieters, sonst
    `nach_freigabe` mit Herkunft `firma`.
  - Ein Paar, das keine Ebene nennt, steht nicht in der Liste. Sein Modell nimmt den Eintrag seines Anbieters aus der Liste, sonst gilt
    `nach_freigabe`. Diese Regel rechnet der Leser (Vertrag `modellwahl`, Abschnitt 13).
  - Sortiert wie in Abschnitt 15.20: nach `anbieter`, dann `modell`, byte-genau; der Eintrag des Anbieters steht vor seinen Modellen.
- **Sicht.** Wie jeder Katalogschlüssel (Abschnitt 15.5): `wert` ist dieselbe Liste ohne `herkunft`, `herkunft` die tiefste Ebene, die
  die Liste geändert hat. Ein Admin hat `aenderbar` `true` und `grund` `null`, ein Nutzer `true` und `nur_strenger`. Die Nachricht
  `Einstellungen` des Dienstes trägt damit einen Schlüssel mehr. Die Erwartungen in `rust/crates/dienst/tests/erwartet/` und
  `KATALOG_F2` der Referenz in `rust/crates/bruecke/tests/aussen/referenz/dienst_ref.py` sind nachgezogen, nur mit Zusätzen.
- **Firmenvorgabe.** `modellfreigabe` darf in `werte` der Firmenvorgabe stehen (Abschnitt 15.12.6). So gibt die IT oder das Paket die
  ersten Modelle frei. **Vorgabe des Pakets (Entscheid des Orchestrators, 18.12.2026):** Die Vorlage der Firmenvorgabe im Paket gibt
  genau die festen Paare des Erststart-Profils frei (je ein Eintrag mit `freigegeben` `true`); für jeden Anbieter gilt
  `nach_freigabe`, keiner steht auf `sofort`. Ort: unter Linux `rust/paket/ubuntu-26.04-x64/firmenvorgabe.json` (Paketvertrag, Teil
  A3, „Ebene `firma`“); unter Windows liefert das Paket keine Vorlage, dort legt die IT die Firmenvorgabe ab (Abschnitt 15.12.4,
  Windows). Fall `vorgabe-werte-modellfreigabe-paket`. alt: „So gibt die IT oder das Paket die ersten Modelle frei (OPEN 39).“
- **Lockerung auf der Firma** (Abschnitt 15.12.7). Eine Änderung von `alt` nach `neu` lockert, wenn ein Paar oder ein Anbieter aus
  `alt` oder `neu` nach `neu` frei ist und nach `alt` nicht. Ein Wert, der keine Liste dieser Form ist, lockert.
- **Fehler.** Jeder Wert einer Ebene, die zählt, wird bei jedem Aufruf gegen seine Zeile im Katalog geprüft (Stufe 7).

  | Code | Wann |
  |---|---|
  | `ebenen.wert_ungueltig` | Ein Wert von `modellfreigabe` auf einer Ebene, die für `wer` zählt, verletzt seine Zeile im Katalog oder ist `null` (`Freigabefehler::Wert`). Ein Wert einer anderen Gruppe oder Person zählt nicht. |

  Ein Eintrag mit einem fremden Feld verletzt seine Zeile, beim Paar wie beim Anbieter (Entscheid des Orchestrators, 18.12.2026: fail
  closed wie die übrigen Blöcke). In der Firmenvorgabe ist das `firmenvorgabe.ladefehler` (Fälle
  `vorgabe-werte-modellfreigabe-feld-unbekannt`, `vorgabe-werte-modellfreigabe-anbieter-feld-unbekannt`), in `setzen`
  `ebenen.wert_ungueltig` (Fall `modellfreigabe-form-ungueltig`), in `wirksam` `ebenen.wert_ungueltig` (Fälle `mf-feld-unbekannt-firma`,
  `mf-feld-unbekannt-nutzer`).

  Der Leser gibt bei diesem Code kein Modell frei. Ein Wert unten, der lockerer ist als oben, ist kein Fehler; er gibt nichts frei
  (Fall `mf-unten-gibt-nie-frei`). Ein Wert unten außer der Form zieht in `sicht` jede Freigabe zurück; `setzen` speichert so einen
  Wert nie.
- **Wer sie ruft.** Die Modellwahl über den Dienst und den Lauf (OPEN 39; Vertrag `modellwahl`, Abschnitt 13). Bis dahin ruft kein
  Programm die Funktion.
- **Fälle** in `faelle-modellfreigabe/<name>.json` mit `erwartet-modellfreigabe/<name>.json`. Ein Fall nennt `name`, `anforderungen`,
  `beschreibung`, `stand` (Abschnitt 15.3) und `wer` (Pseudonym oder `null`). Die Erwartung nennt `code`, `modellfreigabe` und
  `modellklassen`: ohne Code die Liste, mit Code `null`; `modellklassen` ist das Ergebnis von `modellklassen::wirksam` für denselben
  Stand (Abschnitt 15.20). `pruefen.py` prüft Paarung, Felder, Codes, beide Schemata (`$defs/modellfreigabe_wirksam`,
  `$defs/modellklassen_wirksam`), die Sortierung, dass jede Herkunft eine Ebene ist, die für `wer` zählt, und rechnet jede Freigabe
  mit einer eigenen Umsetzung nach.

  | Fall | Inhalt |
  |---|---|
  | `mf-kein-eintrag` | Keine Ebene trägt einen Wert: leere Liste, jedes Modell ist erst nach Freigabe nutzbar. |
  | `mf-firma-gibt-frei` | `sofort` für einen Anbieter, dort ein gesperrtes Modell (das Modell schlägt den Anbieter), `nach_freigabe` und eine Freigabe beim zweiten Anbieter; sortiert. |
  | `mf-gleiches-modell-anderer-anbieter` | Dasselbe Modell ist bei einem Anbieter frei; beim anderen gilt dessen Vorgabe. |
  | `mf-gruppe-zieht-zurueck` | Die Gruppe sperrt ein Modell; der Nutzer wiederholt es (Gleichstand). |
  | `mf-anbieter-unten-engt-modell-oben` | Der Eintrag des Anbieters in der Gruppe zieht ein Modell zurück, das die Firma einzeln freigibt. |
  | `mf-unten-gibt-nie-frei` | Lockere Werte unten geben nichts frei, auch nicht für einen Anbieter ohne Eintrag oben. |
  | `mf-modell-unten-nimmt-anbieter-oben` | Ein Modell, das erst der Nutzer nennt, nimmt `sofort` seines Anbieters oben. |
  | `mf-ohne-person`, `mf-andere-gruppe` | Ohne Person nur die Firma; eine fremde Gruppe zählt nicht. |
  | `mf-wiederkehr-mit-klassen` | Freigabe und Datenklassen eines Modells stehen unabhängig von der Messung im Stand. |
  | `mf-wert-ungueltig-firma`, `mf-wert-ungueltig-gruppe`, `mf-wert-null` | `ebenen.wert_ungueltig`. |
  | `mf-feld-unbekannt-firma`, `mf-feld-unbekannt-nutzer` | Ein fremdes Feld am Anbieter der Firma oder am Paar des Nutzers: `ebenen.wert_ungueltig`. |

  Fälle zu `setzen` und `sicht` in `faelle-setzen/`: `modellfreigabe-admin-angenommen` (die Firma gibt frei, Sicht mit Herkunft, `null`
  nimmt zurück), `modellfreigabe-form-ungueltig` (jede Formverletzung einzeln, auch ein fremdes Feld am Paar und am Anbieter, 1025
  Einträge; gültig 1024; alt: ohne das fremde Feld am Anbieter), `modellfreigabe-lockerung`
  (Gruppe und Nutzer, auch ohne Eintrag oben: `ebenen.lockerung`) und `modellfreigabe-enger-angenommen` (Gruppe und Nutzer ziehen
  zurück, eine Wiederholung dessen, was oben frei ist, Bereich falsch, ohne Adminrecht). Fälle zur Firmenvorgabe in `faelle-vorgabe/`:
  `vorgabe-werte-modellfreigabe*` (Abschnitt 15.12.6), darunter `vorgabe-werte-modellfreigabe-paket` mit der Vorlage des Pakets.
- **Tests des Crates.** Außentest `tests/faelle.rs`: `faelle_modellfreigabe` (jeder Fall; eine leere Liste, eine Freigabe und jeder
  Code), dazu `faelle_setzen` und `faelle_vorgabe`. Außentest `tests/lockerung.rs`: `modellfreigabe_je_paar`. Einheitstests in
  `modellfreigabe.rs`: `without_entries_nothing_is_released`, `the_company_releases_and_sorts`,
  `a_provider_below_withdraws_a_model_above`, `a_lower_level_never_releases`, `an_invalid_value_is_an_error`,
  `an_invalid_value_below_withdraws_every_release` und `loosening_against_the_release_above`; in `katalog.rs`:
  `modellfreigabe_zeile`, `modellfreigabe_formen` und `modellfreigabe_lookup_and_loosening`.

### 15.26 Untergrenze der Datenklasse je Art und Ort (Entscheid, 21.12.2026; Vertrag wissensquellen, 4.5 und 12.2)

- Admins setzen eine Untergrenze der Datenklasse je Art einer Quelle und je Ort (Zugang und normalisierter Ort). Die Form ist die
  Eingabe `untergrenzen` des Vertrags `wissensquellen` (4.5): `{"arten": {...}, "orte": [{"zugang", "ort", "datenklasse"}]}`.
  Ohne Eintrag gilt keine Untergrenze.
- Feldart wie `nur_firma` (Abschnitt 5.2): nur die Firma setzt sie. Eine Gruppe oder ein Nutzer setzt sie nie (Code
  `ebenen.ebene_gesperrt`), und eine tiefere Ebene kann sie nicht senken.
- Wirkung beim Einstufen: Die Untergrenze hebt die Datenklasse auf die Untergrenze. Gelten eine Untergrenze je Art und eine je
  Ort, zählt die höhere. Sie hebt nie eine Kundenregel auf und setzt keinen Kunden.
- Stand: Dies ist die Vorgabe. Feld, Form und Prüfung in der Firmendatei sind noch nicht gebaut. Bis dahin nimmt der Vertrag
  `wissensquellen` die Untergrenze als Eingabe entgegen (dessen Offen-Punkt 7).

### 15.27 Grenze je Datei je Art und Ort (Entscheid, 21.12.2026; Vertrag wissensquellen, 4.7 und 12.8)

- Admins setzen die größte Datei, die eine Quelle liest, je Art einer Quelle und je Ort (Zugang und Ort). Die Form ist die Eingabe
  `grenzen` des Vertrags `wissensquellen` (4.7): `{"arten": {"<art>": {"datei_max": N}}, "orte": [{"zugang", "ort", "datei_max"}]}`. Ohne
  Eintrag gilt dort die Vorgabe von 1 MiB. Dieser Abschnitt legt fest, wo die Firmendatei das Feld trägt und welche Form der Katalog
  prüft. Welche Grenze für eine Quelle gilt (der Ort vor der Art vor der Vorgabe), rechnet allein `wissensquellen`; die Regeln
  der Ebenen kennen diese Rangfolge nicht und geben die Einträge unverändert weiter.
- **Schlüssel.** `wissensquellen.grenzen`, Bereich `admin`, Ebene `firma`, Feldart `nur_firma` (Abschnitt 5.2), Vorgabe `{}`. Die
  Firmendatei trägt das Feld im Objekt `werte` der Firmenvorgabe (Abschnitt 15.12.6), wie jeder andere Schlüssel der Ebene `firma`;
  einen eigenen Platz in der Datei braucht es nicht. Eine Gruppe oder ein Nutzer setzt es nie (`setzen`: `ebenen.ebene_gesperrt`, auch
  für einen Admin; ein Nichtadmin auf der Firma: `ebenen.nicht_befugt`). Steht es trotzdem im Stand einer Gruppe oder eines Nutzers,
  wirkt es nicht, auch kein ungültiger Wert (wie `kosten.budgets`, Abschnitt 15.18). Die Person ändert es nicht, auch nicht in ihrer
  Quellendatei: Das Feld steht dort nicht (Vertrag `wissensquellen`, 4.7). Die Zeile in der Tabelle von 15.1 und im Katalog kommt mit
  dem Bau. Der Schlüssel der Untergrenze (Abschnitt 15.26) ist beim selben Bau festzulegen; Vorschlag: `wissensquellen.untergrenzen`,
  gleiche Bereichs-, Ebenen- und Feldart.
- **Form.** Ein Objekt mit den wahlfreien Schlüsseln `arten` und `orte`; `{}` ist gültig und heißt „keine Grenze“. Jeder andere Schlüssel
  ist ungültig.
  - `arten`: ein Objekt von Art nach `{"datei_max": N}`. Die Art ist eine der acht Arten des Vertrags `wissensquellen` (Abschnitt 3):
    `dokumentablage`, `fachportal`, `git-repo`, `markdown-vault`, `planung`, `tickets`, `vektorindex`, `wiki`. Kommt eine Art dazu, braucht
    es eine neue Fassung dieses Abschnitts; sonst lehnte der Katalog sie ab. Das Objekt einer Art hat genau `datei_max`.
  - `orte`: eine Liste von höchstens 1024 Objekten genau `{"zugang", "ort", "datei_max"}`. `zugang` ist einer von `git`, `index`, `mcp`,
    `versionsverwaltung` (Vertrag `wissensquellen`, 4.2). `ort` ist ein Text von 1 bis 2048 Byte in UTF-8 ohne Steuerzeichen (U+0000 bis
    U+001F und U+007F); ein Zeilenende am Schluss ist darum ungültig. Kein Paar aus `zugang` und `ort` steht doppelt, verglichen
    byte-genau.
  - `datei_max`: eine ganze Zahl von 1024 bis 16777216 (Byte). Ein Wahrheitswert, ein Text und eine Zahl mit Nachkommastelle, auch
    `4096.0`, sind ungültig.
  Grund der Grenzen: Die Zahl 1024 verhindert, dass ein falscher Wert jede Datei abweist, und 16777216 hält den Speicher eines einzelnen
  Lesens klein (Vertrag `wissensquellen`, 4.7). Die 1024 Orte und die 2048 Byte sind neu und gelten für den Katalog (hergeleitet, wie
  `modellfreigabe`, Abschnitt 15.25); `wissensquellen` selbst begrenzt sie nicht.
- **Gleichheit des Orts.** Der Katalog vergleicht byte-genau. Zwei Schreibweisen desselben Orts nach 4.4 des Vertrags `wissensquellen`
  (etwa mit und ohne `:443`) nimmt er an; `wissensquellen` lehnt das Paar mit `grenzen-form` ab. Die Normalisierung steht nur dort,
  damit sie sich nicht in zwei Crates unterscheidet (Offen 1).
- **Fehler.** Ein Wert, der die Form verletzt, ist in `setzen` und in `wirksam` `ebenen.wert_ungueltig` (Stufe 7), in `werte` der
  Firmenvorgabe `firmenvorgabe.ladefehler` (Abschnitt 15.12.6), auch `null` dort. Es gibt keinen neuen Code. Die Gründe `grenzen-form`
  und `grenzen-wert` des Vertrags `wissensquellen` bleiben dessen Gründe für seine eigene Eingabe; der Katalog gibt nur einen Code.
- **Kunden und Vorgabe.** Die Grenze wählt nur aus, welche Datei gelesen wird. Sie ändert keine Datenklasse, setzt keinen Kunden und
  hebt keine Kundenregel, keine Regeldatei und keine Untergrenze (Abschnitt 15.26) auf: Eine Datei, die sie auslässt (`zu-gross`), erreicht
  das Tor nicht, und jedes gelesene Stück läuft danach unverändert durch Einstufen und `darf`. Eine höhere Grenze öffnet darum nie, was die
  Kundenregeln oder die Vorgabe sperren. Wie bei der Untergrenze gehen die Kundenregeln vor. Eine Grenze je Kunde gibt es nicht.
- **Funktion.** `regelebenen::quellengrenzen::wirksam(stand) -> Result<Value, Grenzenfehler>` im Crate `regelebenen`, Modul `quellengrenzen`. Sie
  öffnet keine Datei und ruft keinen Dienst. Es zählt nur die Ebene `firma`. Die Ausgabe ist die Eingabe `grenzen` für `wissensquellen`:
  `{"arten": {...}, "orte": [...]}`, beide Teile immer da, ohne Wert `{"arten": {}, "orte": []}`. `arten` steht nach dem Schlüssel,
  `orte` nach `zugang` und dann `ort` sortiert, jeweils byte-genau aufsteigend; sonst bleibt jeder Eintrag, wie er steht. Die Funktion
  rechnet keine wirksame Grenze, hebt keinen Wert an und füllt keine Vorgabe ein.
- **Sicht.** Wie jeder Katalogschlüssel (Abschnitt 15.5): `wert` der Wert der Firma, `herkunft` `firma`. Ein Admin hat `aenderbar`
  `true` und `grund` `null`; ein Nutzer `false` und den Grund `nur_admin` (Abschnitt 15.18). Die Nachricht `Einstellungen` trägt einen
  Schlüssel mehr.
- **Lockerung auf der Firma** (Abschnitt 15.12.7). Der Schlüssel steht nicht in der Tabelle der Entscheidungen; es gilt die letzte Zeile:
  jede Änderung gilt als Lockerung und braucht einen zweiten Admin. Das ist streng, aber ohne neuen Zweig im Katalog (fail closed). Eine
  feinere Regel (nur eine höhere Grenze oder der Wegfall eines Eintrags) ist offen (Offen 2).
- **Wer sie ruft.** Der Aufrufer von `wissensquellen` gibt `wirksam` an die Eingabe `grenzen`; heute ruft kein Programm sie.
- **Stand.** Dies ist die Vorgabe. Schlüssel, Funktion und Prüfung sind nicht gebaut; auch die Untergrenze (15.26) steht noch nicht im
  Katalog. Bis dahin ist `grenzen` eine Eingabe des Vertrags `wissensquellen` (dessen Offen-Punkt 8). Der Bau betrifft beide Schlüssel
  zugleich und ändert die Sicht jedes Falls zu `setzen` und `sicht` und die Erwartungen des Dienstes; er ist darum ein eigener Schritt
  (Offen 3).
- **Fälle** liegen bis zum Bau in `faelle-ausstehend/grenzen-<name>.json` mit `erwartet-ausstehend/grenzen-<name>.json`; kein Rust-Test
  liest diese Ordner, und nur diese Fälle dürfen dort liegen. Ein Fall nennt `name`, `anforderungen` (mit `Q23`), `beschreibung` und
  `stand` (Abschnitt 15.3). Die Erwartung nennt `code` (`null` oder `ebenen.wert_ungueltig`) und `grenzen` (mit Code `null`). `pruefen.py`
  prüft Paarung, Felder, Code, das Schema `$defs/grenzen_wirksam`, die Sortierung und rechnet je Fall mit einer eigenen Umsetzung nach,
  dass nur die Firma zählt, dass ihr Wert die Form hat und dass die Ausgabe genau seine Einträge trägt. Mit dem Bau ziehen die Fälle nach
  `faelle-grenzen/` und `erwartet-grenzen/` um (wie `faelle-modellfreigabe/`), und `tests/faelle.rs` liest sie.

  | Fall | Inhalt |
  |---|---|
  | `grenzen-kein-eintrag`, `grenzen-leeres-objekt` | Kein Wert und `{}`: beide Teile leer. |
  | `grenzen-nur-arten`, `grenzen-nur-orte`, `grenzen-art-und-ort` | Ein Teil oder beide; Sortierung nach Schlüssel, `zugang` und `ort`. |
  | `grenzen-rand`, `grenzen-alle-arten-und-zugaenge` | 1024 und 16777216; alle acht Arten, alle vier Zugänge. |
  | `grenzen-orte-voll`, `grenzen-orte-zu-viele` | 1024 Orte gelten; 1025 sind `ebenen.wert_ungueltig`. |
  | `grenzen-zwei-schreibweisen`, `grenzen-ort-gleich-anderer-zugang` | Der Katalog vergleicht byte-genau; derselbe Text bei zwei Zugängen sind zwei Orte. |
  | `grenzen-gruppe-zaehlt-nicht`, `grenzen-gruppe-ohne-firma` | Ein Wert auf einer Gruppe und beim Nutzer, auch ein ungültiger, wirkt nicht. |
  | `grenzen-ort-rand`, `grenzen-ort-zu-lang` | 2048 Byte gelten, 2049 nicht (Byte, nicht Zeichen). |
  | `grenzen-wert-null`, `grenzen-kein-objekt`, `grenzen-schluessel-fremd`, `grenzen-arten-kein-objekt`, `grenzen-orte-kein-array` | Form des Wertes im Ganzen: `ebenen.wert_ungueltig`. |
  | `grenzen-art-unbekannt`, `grenzen-art-ohne-datei-max`, `grenzen-art-feld-fremd`, `grenzen-art-kein-objekt` | Form einer Art: `ebenen.wert_ungueltig`. |
  | `grenzen-zu-klein`, `grenzen-zu-gross`, `grenzen-null`, `grenzen-zahl-als-text`, `grenzen-zahl-mit-bruch`, `grenzen-zahl-wahrheitswert` | Bereich und Typ von `datei_max`: `ebenen.wert_ungueltig`. |
  | `grenzen-ort-zugang-unbekannt`, `grenzen-ort-ohne-datei-max`, `grenzen-ort-feld-fremd`, `grenzen-ort-leer`, `grenzen-ort-steuerzeichen`, `grenzen-ort-doppelt` | Form eines Ortes: `ebenen.wert_ungueltig`. |

  Mit dem Bau kommen Fälle zu `setzen` und `sicht` (Gruppe und Nutzer `ebenen.ebene_gesperrt`, Nichtadmin `ebenen.nicht_befugt`,
  `null` nimmt zurück, Lockerung) und zur Firmenvorgabe (`vorgabe-werte-wissensquellen-grenzen*`, gültig und Ladefehler) dazu; sie
  brauchen den Schlüssel im Katalog.
- **Offen.**
  1. **Entschieden (22.12.2026):** Der Katalog vergleicht byte-genau. Der Katalog kennt die Normalisierung des Orts nicht. Empfehlung: dabei bleiben; die Ablehnung steht dann erst beim Lesen, und der Admin
     sieht sie nicht beim Setzen. Soll `setzen` sie schon ablehnen, braucht `regelebenen` die Funktion aus `wissensquellen` (neue
     Abhängigkeit zwischen Crates, Entscheid des Betreibers).
  2. **Entschieden (22.12.2026): später.** Lockerung: Nur das Anheben einer Grenze oder das Streichen eines Eintrags lockert, ein Senken nicht. Empfehlung: erst nach dem Bau,
     wenn Admins häufig ändern.
  3. Bau: Katalog (`katalog.rs`), Funktion, Außentest, Sicht der Fälle zu `setzen` und `sicht`, Erwartungen des Dienstes, beide Schlüssel
     (15.26 und 15.27) in einem Schritt.

### 15.28 Vorschau einer Kandidatenfassung (A216; Nachtrag 21.12.2026)

Anregung T3 der Firma (Team-Anwenderwunsch W98) und Antwort darauf: Vor dem Anwenden einer Vorgabe soll ein Admin sehen, welche Kontexte danach
andere Werte bekommen. Der Kern vergleicht dafür den **aktiven Stand** mit einer **Kandidatenfassung**, ohne sie zu aktivieren. Die
Anzeige gehört zur Konsole der Admins (OPEN 35) und ist nicht Teil dieses Abschnitts. Gebaut: das Modul `regelebenen::vorschau` mit
`vorschau`, `anwenden_pruefen`, `kontexte_lesen` und `pruefsumme`. Wie alle Funktionen dieses Vertrags ist es rein: keine Datei, keine
Uhr, kein Zufall, und keiner der beiden Stände ändert sich.

Vorher stand hier: 15.27. Herkunft der Umnummerierung: Entscheid des Orchestrators, 22.12.2026. Der Abschnitt 15.27 gehört seitdem der
Grenze je Datei je Art und Ort.

**Grundlage.** Der Rust-Kern rechnet die Fassung 2: einen Stand nach Abschnitt 15.3 mit den Ebenen Firma, Gruppe und Nutzer und den
Katalog nach Abschnitt 15.1. Eine Fassung der Regeln ist darum ein Stand. Die Zusammenführung der Fassung 1 (Routen, Kunden,
`routen_status`) steht nur im Vertrag und in der Referenz; die Vorschau rechnet sie nicht. Eine Sperre im Sinn des Issues ist hier ein Eintrag
von `gate.sperrliste` (Feldart `vereinigung`, Abschnitt 5.2) oder ein gesperrter Wert eines anderen Schlüssels: Eine Gruppe nimmt
einer Sperre der Firma nichts weg, und der Bericht zeigt das als „keine Änderung“.

#### 15.28.1 Aufruf

`vorschau(aktiv, kandidat, wer, bereich, kontexte)` mit zwei Ständen, dem Pseudonym des Fragenden (Abschnitt 15.2), seinem Bereich
(15.28.4) und 1 bis 256 Kontexten. Prüfreihenfolge, der erste verletzte Punkt gibt den Fehler (15.28.5):

1. `wer` steht in `aktiv.admins`. Die Admins der Kandidatenfassung zählen nie: Eine Fassung macht niemanden zum Fragenden (wie S8).
2. Es gibt 1 bis 256 Kontexte.
3. Jeder Kontext hat eine gültige Form (15.28.2), und ein genanntes Team steht in einem der beiden Stände.
4. Jeder Wert der Kandidatenfassung besteht `setzen` (15.28.3, „Prüfung der Kandidatenfassung“).

Erst danach rechnet die Funktion. Ein Nichtadmin erfährt darum nichts über die Gültigkeit einer Fassung.

#### 15.28.2 Prüfkontext

Ein Kontext ist ein Objekt mit mindestens einem der Felder `person`, `team`, `kunde` und `projekt`, jedes ein Text, kein anderes Feld.

| Feld | Form | Wirkung |
|---|---|---|
| `person` | Pseudonym | die Sicht dieser Person nach Abschnitt 15.5: Firma, jede Gruppe, die sie im jeweiligen Stand nennt, und ihre Nutzerebene |
| `team` | Kennung einer Gruppe | die Sicht eines gedachten Mitglieds dieser Gruppe: nur Firma und Gruppe, nie ein Wert einer Person. Nicht zusammen mit `person`. Hat ein Stand die Gruppe nicht, gilt dort die Sicht ohne Gruppe |
| weder `person` noch `team` | | die Sicht eines gedachten Mitglieds ohne Gruppe: nur Firma |
| `kunde`, `projekt` | Kennung | fügt die Werte hinzu, die an Kunde oder Projekt hängen (15.28.3) |

Das gedachte Mitglied hat das feste Pseudonym aus lauter Nullen. Die Funktion nimmt es vor der Rechnung aus beiden Ständen (Admins,
Mitglieder, Nutzerebene); eine echte Person mit diesem Pseudonym verfälscht die Vorschau also nicht.

Der Vertrag hat keine Ebene Kunde und keine Ebene Projekt. Kunde und Projekt wählen darum nur Werte der Firma aus; sie ändern die Ebenen
einer Sicht nie.

#### 15.28.3 Bericht

```json
{"aktiv": "<sha256>", "kandidat": "<sha256>", "nicht_einsehbar": 0,
 "kontexte": [{"kontext": {"person": "ps_…"},
               "aenderungen": [{"schluessel": "gate.sperrliste",
                                "vorher": {"wert": ["…"], "herkunft": "firma"},
                                "nachher": {"wert": [], "herkunft": "firma"},
                                "wirkung": "lockerer", "regel": "vereinigung"}]}]}
```

- `aktiv` und `kandidat` sind die Prüfsummen der beiden Stände: sha256 (hex, klein) über RFC 8785 von `{"klassen", "admins",
  "gruppen", "gruppennamen", "werte"}`, wobei `gruppen` und `gruppennamen` Listen von Paaren in der Reihenfolge der Firmendatei sind
  (die Reihenfolge ändert die Sicht, also die Summe). Zwei Stände mit derselben Summe geben jeder Person dieselbe Sicht.
- `kontexte` hat je einsehbarem Kontext einen Eintrag in der Reihenfolge der Frage, auch wenn nichts ändert (`aenderungen` leer). So
  steht „bleibt gesperrt“ im Bericht. `nicht_einsehbar` zählt die gefragten Kontexte, die der Admin nicht sehen darf (15.28.4); der Bericht
  nennt sie nicht.
- `aenderungen` führt jeden Schlüssel des Katalogs auf, dessen wirksamer Wert (Abschnitt 15.5, Feld `wert`) im Kontext vorher und nachher
  verschieden ist, in der Reihenfolge des Katalogs. Eine Änderung nur der Herkunft bei gleichem Wert ist keine Änderung.
  `vorher` ist die Entscheidung des aktiven Stands, `nachher` die der Kandidatenfassung, je mit der Ebene, die entscheidet (`firma`,
  `gruppe <schluessel>`, `nutzer`; Abschnitt 15.5). `regel` ist die Richtung des Schlüssels (Abschnitt 5.2): `frei`, `schnitt`,
  `aus_strenger`, `nur_firma`, `fest` oder `vereinigung`.
- `wirkung` ist `lockerer`, wenn `katalog::lockert_firma` von `vorher` nach `nachher` lockert und umgekehrt nicht, `strenger` im umgekehrten
  Fall, sonst `geaendert` (beide Richtungen lockern, etwa bei einer freien Wahl, oder keine). Der Bericht zeigt eine Öffnung also als
  `lockerer`.
- **Werte an Kunde und Projekt.** Mit `kunde` kommen `optionen.ki_kennzeichnung/kunde/<kunde>` (der Eintrag des Kunden, sonst `null`)
  und `kosten.budgets/kunde/<kunde>` (die Grenze, sonst `null`); mit `projekt` kommen `kosten.kunden/projekt/<projekt>` und
  `kosten.budgets/projekt/<projekt>`. Herkunft ist die des Schlüssels, `regel` ist `nur_firma`. Bei einem Budget ist `wirkung` `strenger`
  für ein neues Budget oder eine kleinere Grenze, `lockerer` für ein Budget, das wegfällt, oder eine größere Grenze; die übrigen sind
  `geaendert`. Der Schlüssel des Katalogs steht zusätzlich in der Liste, wenn sein Wert ändert.
- `leseklassen` nennt andere Personen. Im Bericht eines Admins mit Bereich `teams` fehlt der Schlüssel (15.28.4).

**Prüfung der Kandidatenfassung (Stufe 4).** Die Funktion spielt jeden Wert der Kandidatenfassung durch `setzen` mit einem eigenen
Prüf-Admin ab: erst die Firma, dann die Gruppen in der Reihenfolge der Firmendatei (danach jede Gruppe, die nur `werte` nennt), dann die
Personen; innerhalb einer Ebene stehen `sitzung.harness` und `sitzung.modell` zuletzt. Jeder Code, den `setzen` für einen Wert gäbe (auch
`ebenen.lockerung` und `ebenen.ausser_grenze`), ist der Fehler `vorschau.kandidat_ungueltig`; ein gespeicherter Wert `null` ist
`ebenen.wert_ungueltig`. Das gibt eine Fassung, die sich nicht über den Schreibweg erzeugen ließe, nie als Teilvorschau aus. Der erste Wert
in dieser Reihenfolge gibt den Fehler. Grund: Eine Fassung, die Pflichtregeln verletzt, würde beim Laden still den strengeren Wert nehmen
(Abschnitt 12); die Vorschau soll das nicht verdecken.

#### 15.28.4 Sichtregel

Der Vertrag nennt für den Pilot keinen Bereich je Admin: Jeder Admin ist Admin der Firma (Abschnitt 15.2). Die Funktion nimmt den Bereich
darum als Eingabe des Aufrufers, wie `wer`; sie leitet ihn nicht aus den Ständen ab (OPEN 40).

| Bereich | sichtbare Kontexte |
|---|---|
| `firma` | jeder |
| `{"teams": [...]}` | ein Kontext mit `team` aus der Liste, und ein Kontext mit `person`, die im **aktiven** Stand in einem Team der Liste steht. Ein Kontext nur mit `kunde` oder `projekt` ist nie sichtbar. Der Schlüssel `leseklassen` fehlt in jedem Bericht |

Die Kandidatenfassung erweitert den Bereich nie: Wer in ihr in ein Team zieht, bleibt bis zum Anwenden unsichtbar. Ein Kontext außerhalb
des Bereichs zählt nur in `nicht_einsehbar`.

#### 15.28.5 Fehler

Genau ein Code, der der ersten verletzten Stufe:

| Stufe | Code | Wann | weitere Felder |
|---|---|---|---|
| 1 | `vorschau.nicht_befugt` | `wer` steht nicht in `aktiv.admins` | |
| 2 | `vorschau.anzahl` | keine Liste, keine Kontexte oder mehr als 256 | |
| 3 | `vorschau.kontext_ungueltig` | ein Kontext hat keine gültige Form oder nennt ein Team, das kein Stand hat | `index` (Position in der Frage, der erste Kontext hat 0) |
| 4 | `vorschau.kandidat_ungueltig` | ein Wert der Kandidatenfassung besteht `setzen` nicht | `ebene` (`firma`, `gruppe` oder `nutzer`), `schluessel`, `grund` (der Code von `setzen`) |

Ein Fehler hat nie einen Bericht. Konten und Namen stehen in keinem Feld (S10).

#### 15.28.6 Vor dem Anwenden

`anwenden_pruefen(vorschau, aktiv, kandidat)` ist die Prüfung vor dem Anwenden: Die Vorschau gilt nur, wenn beide Prüfsummen unverändert
sind. Zuerst wird der aktive Stand geprüft: `vorschau.veraltet`. Dann die Kandidatenfassung: `vorschau.kandidat_anders`. In beiden Fällen
braucht es eine neue Vorschau. Das Anwenden selbst (Schreiben über den Helfer, Abschnitt 15.12, mit der Lockerung nach 15.12.7) gehört nicht
zu diesem Abschnitt; der Aufrufer ruft die Prüfung unmittelbar davor, im selben Schritt, in dem er den aktiven Stand liest.

#### 15.28.7 Fälle und Prüfung

Fälle in `faelle-vorschau/<name>.json` mit `erwartet-vorschau/<name>.json`; die Referenz steht in `bau-faelle.py` (`vorschau_ref`), die
Prüfung in `pruefen.py` (`pruefen_vorschau`). Ein Fall nennt `name`, `anforderungen`, `beschreibung`, `aktiv`, `kandidat` (Stände nach 15.3),
`wer`, `bereich` (`"firma"` oder `{"teams": [...]}`), `kontexte` und optional `jetzt` (`aktiv`, `kandidat`: die Stände beim Anwenden). Die
Erwartung hat `name` und entweder `fehler` (Form von 15.28.5) oder `bericht` (Form von 15.28.3), mit `anwenden` (`null` oder ein Code), wenn
der Fall `jetzt` hat. Die Fälle der Anregung: `vorschau-projekt-entfernt-sperre-firma-bleibt` (eine Gruppe nimmt eine Sperre weg, die die
Firma auch setzt: keine Änderung) und `vorschau-einzige-sperre-faellt` (die Öffnung). Dazu Neue Sperre, Wechsel der Gruppe, gedachtes
Mitglied, Werte an Kunde und Projekt, Budgets, jede Art ungültiger Werte, Befugnis, Kontexte, Bereiche, `leseklassen`, gleiche Fassungen
und die Prüfung vor dem Anwenden. Außentest `tests/faelle.rs`: `faelle_vorschau` (jeder Fall als Ganzes, jeder Code mindestens einmal).
Einheitstests in `vorschau/tests.rs`.

#### 15.28.8 Sicherheitszusagen

- **S17 Keine Befugnis aus der Fassung:** Wer fragen darf, bestimmt nur `aktiv.admins`. Eine Kandidatenfassung, die jemanden zum Admin
  macht, ändert das nicht.
- **S18 Keine Teilvorschau:** Eine Kandidatenfassung mit einem Wert, den `setzen` ablehnte, gibt einen Fehler und keinen Bericht.
- **S19 Nur der Bereich:** Der Bericht enthält nur Kontexte im Bereich des Admins; er nennt weder die anderen noch den Schlüssel
  `leseklassen` für einen Admin eines Teams.
- **S20 Nichts wird aktiviert:** Beide Stände bleiben, wie sie sind; `vorschau` ändert nichts und schreibt keine Zeile.
- **S21 Kein Anwenden auf Veraltetem:** `anwenden_pruefen` lässt kein Anwenden zu, wenn sich einer der beiden Stände seit der Vorschau
  geändert hat.

<!-- vom Bauvorgang angefuegt -->
> Hinweis: Dieser Text nennt Werkzeuge, die in diesem Klon nicht liegen: `agent-workbench` `pi`.
> Sie gehoeren zum Setup der Maschine, aus der dieser Baum stammt; hier fehlen
> sie mit Absicht. Wer sie braucht, schreibt sich seine eigenen.
> *Named here, not shipped here.*
