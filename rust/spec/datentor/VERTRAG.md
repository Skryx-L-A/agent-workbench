# Vertrag `datentor`: `darf(einheit, route, kunde)`

Stand 20.11.2026, Vertrag 3 des Durchstichs (Meilensteinplanung, Abschnitt 5.4).
Grundlage sind die Anforderungen A34, A42, A43 und A50 bis A52 der Anforderungsliste sowie die Abstimmung mit Vertrag 2, Vertrag 4 und Vertrag 5 vom 20.11.
„(V)“ heißt: in diesem Vertrag festgelegt. „(H)“ heißt: aus den Anforderungen hergeleitet.

Dieser Stand enthält die sichtbaren Fälle. Verdeckte Fälle und Mutanten folgen mit dem Bau. Ein Bau gilt als vertragstreu, wenn er beide Fallsätze grün besteht.

## 1. Schnitt

Das Tor ist eine Bibliothek ohne Ein- und Ausgabe. Es liest keine Datei, öffnet keinen Socket, kennt keine Uhr und keinen Zufall.
Es bekommt eine geladene Vorgabe und je Aufruf eine Einheit, eine Route und einen Kunden. Es antwortet mit „darf“ oder „darf nicht“ und einem Grund.

- Die **Einheit** ist ein Stück Wissen, etwa eine Notiz oder ein Abschnitt. Das Tor sieht von ihr nur die Klasse.
- Die **Route** ist der Schlüssel der Route der Sitzung. Sie kommt aus dem Start (Vertrag 1), nie aus der Anfrage des Agenten.
- Der **Kunde** ist der Kunde, dem die Einheit gehört, oder keiner. Beim Start einer Sitzung mit Kunde fragt Vertrag 1 (Stufe 16a) das Tor mit
  diesem Kunden für eine Einheit der höchsten Klasse der Vorgabe (Nachtrag 18.12.2026, Punkt 6; Entscheid des Betreibers, 18.12.2026). Der Kundenraum (A53) folgt nach
  dem Durchstich. alt: „für eine Einheit ohne Klasse; sie gilt nach D5 als höchste Klasse (Entscheid des Orchestrators, 04.12.2026)“; davor:
  „Die Sitzung trägt in `darf` keinen Kunden; der Kundenraum (A53) folgt nach dem Durchstich.“

Nicht im Durchstich und nicht in diesem Vertrag: Leseklasse der Person (A05), Aufteilen (A33), Vererbung, Herabstufen, Modellzonen (A127, A128), Werkzeuge je Kunde (A51, zweiter Teil), Status je Route (A45, A46).
Kommen sie dazu, wird dieser Vertrag erweitert. Kein bestehender Fall wird dabei abgeschwächt.

## 2. Vorgabe

Die Vorgabe ist die Sicht des Tors auf die Einstellungsdatei (Vertrag 2). Der Lader von Vertrag 2 füllt sie; das Tor hat keinen zweiten Stand (A44).

```json
{"klassen": ["oeffentlich", "intern", "kundendaten"],
 "routen": [{"schluessel": "cloud-a", "art": "cloud", "klasse": "intern"},
            {"schluessel": "lokal-a", "art": "lokal", "klasse": "kundendaten"}],
 "kunden": [{"schluessel": "k-a", "erlaubt": ["lokal-a"], "verboten": []}],
 "vorgabestufe": "kundendaten",
 "kundendaten_an_cloud": {"vorgabe": "nie", "freigaben": []}}
```

- `klassen`: die Klassen, **die niedrigste zuerst**, mindestens eine, ohne Doppel. Das Tor vergleicht nur Positionen und kennt keinen Klassennamen (V, wie A29). Die letzte Klasse ist die **höchste Klasse**; sie gilt als Kundendaten (V).
- `vorgabestufe`: die Klasse, die das **Einlesen** einer Einheit ohne Klasse gibt (A35, Option „Vorgabestufe“); das Tor wendet sie nicht an (Nachtrag 18.12.2026, Punkt 2; Entscheid des Betreibers, 18.12.2026). Sie muss in `klassen` stehen. Fehlt das Feld, gilt die höchste Klasse (A35: Vorgabe ist die empfindlichste Stufe). `null` ist kein gültiger Wert (Nachtrag 20.11.2026). alt: „die Klasse für eine Einheit ohne Klasse“.
- `routen`: je Route `schluessel`, `art` (`cloud` oder `lokal`) und `klasse`. Die Klasse ist die höchste Klasse, die die Route sehen darf (H, A34). Fehlt `klasse` oder ist sie `null`, hat die Route keine Klasse (A42). Die Art entscheidet nur über Abschnitt 4, D11.
- `kunden`: je Kunde `schluessel`, `erlaubt` und `verboten`, je eine Liste von Routenschlüsseln (A51). Fehlt eine Liste, gilt sie als leer. Eine Route darf in einer Liste mehrfach stehen; das ändert nichts (Nachtrag 20.11.2026).
- `kundendaten_an_cloud`: `vorgabe` hat nur den Wert `"nie"` (A50). `freigaben` ist eine Liste von Paaren `{"route", "kunde"}`; jedes Paar ist ein Schalter der Admins (A50, A52). Ein Paar darf mehrfach stehen (Nachtrag 20.11.2026). `route` und `kunde` eines Paars sind Texte; ein anderer Wert, etwa eine Liste, macht die Vorgabe ungültig (Nachtrag 20.11.2026, 3). Fehlt das ganze Objekt, gilt `"nie"` ohne Freigaben.

- `strenge_klassen` (Nachtrag „getrennte höchste Klasse“, 18.12.2026): eine Liste von Klassen aus `klassen`, ohne Doppel. Eine Einheit einer solchen Klasse geht nur auf eine Route genau dieser Klasse (D17). Fehlt das Feld, ist die Liste leer. Der Lader von Vertrag 2 füllt es aus dem Feld gleichen Namens (Fassung 3).

**Schlüssel** haben die Form `^[a-z0-9][a-z0-9._-]{0,63}$`, wie in Vertrag 1 und Vertrag 5. Das gilt für Klassen, Routen und Kunden in der Vorgabe.

**Pflichtfelder** sind `klassen`, `routen` und `kunden`, je Route `schluessel` und `art`, je Kunde `schluessel`, in `kundendaten_an_cloud` das Feld `vorgabe` und je Freigabe `route` und `kunde`.
Alle anderen Felder dürfen fehlen, mit der oben genannten Bedeutung; `freigaben` gilt dann als leer.

**Ungültig** ist eine Vorgabe (D13), wenn eine dieser Bedingungen gilt:

- Ein Feld fehlt, hat den falschen Typ oder ist unbekannt. Die Form ist geschlossen, auf jeder Ebene.
- Ein Schlüssel hat nicht die Form, oder ein Schlüssel kommt in seiner Liste doppelt vor.
- `art` ist weder `cloud` noch `lokal`, oder die Klasse einer Route steht nicht in `klassen`.
- `erlaubt` oder `verboten` nennt eine Route, die es nicht gibt.
- Eine Freigabe nennt eine unbekannte Route, eine Route der Art `lokal` oder einen unbekannten Kunden.
- `strenge_klassen` ist keine Liste, nennt eine Klasse außerhalb von `klassen` oder eine Klasse zweimal (D17).
- `vorgabe` ist nicht `"nie"`, oder `vorgabestufe` steht nicht in `klassen`.

Mit einer ungültigen Vorgabe entsteht kein Tor. Der Aufrufer liefert dann nichts aus (V).

## 3. Antwort

```json
{"darf": false, "grund": "klasse-ueber-route", "klasse": "kundendaten", "meldung": "Klasse der Einheit liegt über Route cloud-a"}
```

- `darf`: `true` genau dann, wenn `grund` gleich `frei` ist.
- `grund`: ein Code aus der Tabelle in Abschnitt 4. Die Codes haben die Schlüsselform; Vertrag 5 kann sie in die Protokollzeile übernehmen.
- `klasse`: die **wirksame Klasse** der Einheit (D5), also ihre eigene Klasse, als Schlüssel, oder `null`, wenn die Einheit keine gültige Klasse hat (Nachtrag 18.12.2026). Sie steht auch bei jedem anderen Grund, damit die Protokollzeile sie nennen kann.
- `meldung`: fester Text je Grund nach der Tabelle; `{route}` steht für die Route so, wie sie übergeben wurde. Die Meldung nennt nie Inhalt, Titel, Pfad oder Kunden der Einheit.

Der Aufrufer gibt bei `darf: false` dem Modell nur die Zahl der gesperrten Einheiten weiter, nie `grund`, `klasse` oder `meldung` (A49; Vertrag 4).

## 4. Regeln

Die Prüfungen laufen in dieser Reihenfolge. Die erste zutreffende bestimmt den Grund (D12).

| Regel | Code | Wann | Meldung | Herkunft |
|---|---|---|---|---|
| D2 | `route-fehlt` | Die Route fehlt oder ist leer. | `Anfrage ohne Route` | A43 |
| D3 | `route-ohne-klasse` | Die Route steht nicht in der Vorgabe, oder sie hat keine Klasse. | `Route {route} hat keine Klasse` | A42 |
| D4 | `einheit-ohne-klasse` | Die Klasse der Einheit fehlt, ist `null`, ist kein Text oder steht nicht in `klassen` (Nachtrag 18.12.2026, Punkt 1; Entscheid des Betreibers, 18.12.2026). alt: „Die Klasse der Einheit ist angegeben, aber kein Text oder nicht in `klassen`. Eine fehlende Klasse (`null`) ist kein Fall von D4, sie bekommt die Vorgabestufe (D5).“ | `Einheit ohne gültige Klasse` | (V), fail closed wie A42 |
| D6 | `klasse-ueber-route` | Die wirksame Klasse der Einheit liegt über der Klasse der Route. | `Klasse der Einheit liegt über Route {route}` | A34 |
| D17 | `klasse-nur-eigene-route` | Die wirksame Klasse steht in `strenge_klassen`, und die Klasse der Route ist eine andere (Nachtrag „getrennte höchste Klasse“, 18.12.2026). Prüft nach D6 und vor D16. | `Klasse der Einheit darf nur auf eine Route ihrer Klasse, nicht auf Route {route}` | (V), getrennte höchste Klasse |
| D7 | `kunde-fehlt` | Die Einheit hat die höchste Klasse und keinen Kunden. | `Kundendaten ohne Kunde` | (V) |
| D8 | `kunde-ohne-eintrag` | Der Kunde steht nicht in `kunden`. | `Kunde ohne Eintrag in der Kundenvorgabe` | A51 |
| D9 | `route-fuer-kunde-verboten` | Die Route steht in `verboten` des Kunden. `verboten` geht vor `erlaubt`. | `Route {route} ist für diesen Kunden verboten` | A51 |
| D10 | `route-fuer-kunde-nicht-erlaubt` | Die Route steht nicht in `erlaubt` des Kunden. | `Route {route} ist für diesen Kunden nicht erlaubt` | A51 |
| D11 | `kundendaten-an-cloud` | Die Einheit hat einen Kunden, die Route hat die Art `cloud`, und es gibt keine Freigabe für genau dieses Paar aus Route und Kunde. | `Kundendaten an Cloud-Route {route} ohne Freigabe` | A50, A52 |
| D1 | `frei` | sonst | `frei` | |

D7 gilt für eine Einheit der höchsten Klasse ohne Kunden. D8 bis D11 gelten für jede Einheit mit Kunde, gleich welche Klasse sie hat
(Nachtrag 18.12.2026, Punkt 3; Entscheid des Betreibers, 18.12.2026). alt: „D7 bis D11 gelten nur für Kundendaten, also für Einheiten mit Kunde oder mit der höchsten Klasse.“

- **D5, wirksame Klasse:** Die wirksame Klasse ist die eigene Klasse der Einheit. Der Kunde hebt sie nicht, und die Vorgabestufe gilt im
  Tor nicht (Nachtrag 18.12.2026, Punkt 2; Entscheid des Betreibers, 18.12.2026). Beispiel: `intern` mit Kunde `k-a` bleibt `intern`; die Kundenregeln D8 bis D11
  prüfen den Kunden getrennt. Die Fälle `d5-kunde-hebt-nicht`, `d5-fehlende-klasse-mit-kunde`, `d5-ein-kunde-drei-klassen` und
  `d5-kundenregel-gegen-klasse` zeigen D5 mit Kunde, bei fehlender Klasse, bei mehreren Klassen desselben Kunden und bei einer
  Kundenregel gegen die Klassenregel. alt: „Hat die Einheit einen Kunden, ist ihre wirksame Klasse die höchste Klasse (V; wie
  `kundeHebtAufCustomer` mit Vorgabe an im alten Stack). Sonst ist es ihre eigene Klasse; fehlt sie, die Vorgabestufe (A35). Beispiel:
  `intern` mit Kunde `k-a` ergibt `kundendaten`, ohne Kunde `intern`.“ und „mit Kunde gewinnt stets die strengere Seite (Nachtrag
  18.12.2026) … bis dahin gilt D5 wie oben“; der Fall `d5-kunde-hebt` heißt jetzt `d5-kunde-hebt-nicht`.
- **D11, die Freigabe hebt die Klasse nicht:** Eine Cloud-Route bekommt eine Einheit mit Kunde nur, wenn alle drei Bedingungen gelten:
  Die Klasse der Einheit liegt nicht über der Klasse der Route, die Route steht beim Kunden in `erlaubt`, und es gibt die Freigabe für das
  Paar. Die höchste Klasse braucht dazu D16 (Nachtrag A194, Punkt 4). Es gilt der strengere Wert (H, A34). Der Schalter verlangt keinen
  Beleg zu einem Vertrag (A50). alt: „Eine Cloud-Route bekommt Kundendaten nur, wenn alle drei Bedingungen gelten: Sie hat die höchste
  Klasse, sie steht beim Kunden in `erlaubt`, und es gibt die Freigabe.“
- **D14, Schlüssel byte-genau:** Route, Kunde und Klasse werden byte-genau verglichen, ohne Umwandlung von Groß- und Kleinschreibung, ohne Normalisierung und ohne Kürzen von Leerraum. `K-A` ist nicht `k-a`. Ein leerer Text als Kunde ist ein Kunde und kein Sonderfall (Nachtrag 20.11.2026): Die wirksame Klasse bleibt die eigene (D5), und weil kein Schlüssel in `kunden` leer ist, folgt höchstens D8 `kunde-ohne-eintrag`. alt: „Die wirksame Klasse ist die höchste (D5)“. Vertrag 4 reicht für ein Feld `kunde`, das kein Text ist, einen leeren Text weiter; so bleibt die Einheit sicher gesperrt.
- **D15, Bibliothek:** `darf` ist eine reine Funktion. Bei gleicher Vorgabe und gleicher Eingabe gibt sie immer dieselbe Antwort. Sie löst bei keiner Eingabe eine Panik aus.

## 5. Aufruf des Außentestprogramms `datentor`

Die Außentests sehen nur das Programm `datentor`. Der Bau liefert es im Crate `datentor` mit.

- `datentor < fall.json` (oder `datentor -`): Das Programm liest genau einen Fall von stdin, höchstens 1 048 576 Byte, Verschachtelung höchstens 64 Ebenen. Das oberste Objekt ist Ebene 1; genau 64 ist erlaubt, 65 nicht (Nachtrag 20.11.2026).
- Exitcode 0: Auf stdout steht genau ein JSON-Objekt `{"antworten": [...]}` in UTF-8, eine Antwort je Anfrage in derselben Reihenfolge. Schlüsselreihenfolge und Leerraum sind frei.
- Exitcode 2: Der Fall ist ungültig. stdout bleibt leer, auf stderr steht genau eine Zeile.
  Ungültig heißt: kein JSON, kein Objekt, mehr Eingabe als erlaubt, oder ein unbekanntes Feld im Fall. Ebenso: `vorgabe` fehlt oder ist ungültig (Abschnitt 2), oder `anfragen` fehlt oder ist keine Liste.
  Ungültig ist ein Fall auch, wenn ein JSON-Objekt auf irgendeiner Ebene einen Schlüssel doppelt enthält, auch im nicht ausgewerteten Feld `beschreibung` (fail closed; Nachtrag 20.11.2026). Grund: Ein Leser, der den letzten Wert nimmt, kann eine strengere Angabe verdecken. Das gilt für jeden Lader einer Regel- oder Startdatei im Neubau (Projektentscheid, 20.11.2026).
  Ungültig ist auch eine Anfrage mit einem anderen Feld als `einheit`, `route` und `kunde`, oder wenn `einheit` fehlt oder kein Objekt ist. Ebenso, wenn `einheit` ein anderes Feld als `klasse` hat, `route` weder Text noch `null` ist oder `kunde` weder Text noch `null` ist.
- Eine Klasse der Einheit, die kein Text ist (etwa eine Zahl), macht den Fall nicht ungültig. Sie ergibt den Grund `einheit-ohne-klasse` (D4).
- Fehlt `klasse` in der Einheit, gilt sie als `null` (D4, gesperrt; Nachtrag 18.12.2026). alt: „(Vorgabestufe, D5)“. Fehlt `route` in der Anfrage, gilt sie als `null` (D2). Fehlt `kunde`, gilt er als `null`.
- Keine Eingabe löst eine Panik aus.

Fall:

```json
{"name": "…", "regeln": ["D3"], "beschreibung": "…",
 "vorgabe": {…},
 "anfragen": [{"einheit": {"klasse": "intern"}, "route": "cloud-a", "kunde": null}]}
```

`name`, `regeln` und `beschreibung` wertet das Programm nicht aus. Alle Daten sind erfunden.

## 6. Fälle und Läufer

| Pfad | Zweck |
|---|---|
| `faelle_bauen.py` | schreibt `sichtbar/faelle/<name>.json` und `sichtbar/erwartet/<name>.json` aus einer Tabelle mit ausgeschriebenen Erwartungen; prüft jede Erwartung zusätzlich gegen eine kleine Referenz der Regeln aus Abschnitt 4 |
| `aussen_laeufer.py` | schickt jeden Fall auf stdin an `DT_BIN`, vergleicht Exitcode und geparstes JSON mit der Erwartung; Exit 0 alle grün, 1 rote Fälle, 2 Aufruffehler |
| `sichtbar/` | die sichtbaren Fälle |
| `faelle_bauen.py` (Fälle `a194-*`) | die Fälle des Nachtrags A194, seit dem Bau in `sichtbar/` (Abschnitt „Nachtrag A194“, Punkt 8). alt: „`a194_faelle_bauen.py`, `ausstehend/`: rot bis zum Bau“ |

```
python3 -I -B faelle_bauen.py                      # schreibt sichtbar/ neu und prüft die Erwartungen
DT_BIN=<programm> DT_FAELLE=sichtbar python3 -I -B aussen_laeufer.py [name ...]
```

Der Läufer heißt nicht `test_*.py`, damit ihn kein Gesamtlauf ohne Programm einsammelt.

## 7. Vorgabe für den Bau (nicht durch Außentests geprüft)

```rust
pub struct Vorgabe { /* privat */ }
impl Vorgabe {
    pub fn neu(klassen: Vec<String>, vorgabestufe: Option<String>, routen: Vec<Route>, kunden: Vec<Kunde>,
               freigaben: Vec<Freigabe>)
        -> Result<Vorgabe, VorgabeFehler>;          // Abschnitt 2; Fehler nennt die erste Verletzung
}
pub struct Einheit<'a> { pub klasse: Option<&'a str> }
pub fn darf(v: &Vorgabe, einheit: &Einheit<'_>, route: Option<&str>, kunde: Option<&str>) -> Antwort;
pub struct Antwort { pub grund: Grund, pub klasse: Option<String> }
impl Antwort { pub fn darf(&self) -> bool; pub fn meldung(&self, route: Option<&str>) -> String; }
pub enum Grund { Frei, RouteFehlt, RouteOhneKlasse, EinheitOhneKlasse, KlasseUeberRoute, KundeFehlt,
                 KundeOhneEintrag, RouteFuerKundeVerboten, RouteFuerKundeNichtErlaubt, KundendatenAnCloud }
impl Grund { pub fn code(&self) -> &'static str; }
```

Prüfung des Baus: sichtbare und verdeckte Fälle grün; voller Mutationslauf (`cargo mutants`) ohne überlebende Mutanten in der Bibliothek, weil das Tor die gezeigte Sicherheitsgrenze ist (Plan 5.6, Punkt 4).

## Nachtrag A194: Datenklassen je Anbieter und Modell

Herkunft: A194 und A196 (b) der Anforderungsliste, Entscheid des Orchestrators, 04.12.2026. Der Nachtrag ergänzt A34 und A50.
Er ist gebaut (Crate `datentor`: `darf_modell`, `Vorgabe::mit_modellklassen`, Regel D16). Die hier genannten Änderungen gelten;
jede Änderung nennt den alten Wortlaut mit „alt:“. alt: „Er ist ein Vertragsstand ohne Bau. Bis zum Bau gelten die Abschnitte 1 bis 7
unverändert, und die Fälle des Nachtrags stehen in `ausstehend/`.“

**Produktvorgabe, keine Hausregel.** „Kundendaten nie an ein Cloud-Modell“ ist die sichere Vorgabe des Produkts. Der Admin des
Kunden lockert sie selbst, je Anbieter und je Modell (Punkt 7). Ohne Eintrag sieht ein Cloud-Modell keine Kundendaten.

### 1. Form: Block `modellklassen`

Die Vorgabe (die Sicht des Tors, Abschnitt 2) bekommt einen optionalen Block `modellklassen`, eine Liste von Einträgen. Er kommt aus dem Katalogschlüssel `modellklassen` von `regelebenen`, Abschnitt 15.20 (Punkt 7):

```json
"modellklassen": [
  {"anbieter": "anb-a", "klassen": ["oeffentlich", "intern", "kundendaten"]},
  {"anbieter": "anb-a", "modell": "modell-eng", "klassen": ["oeffentlich"]},
  {"anbieter": "wb-lokal", "modell": "lokal-klein", "klassen": ["oeffentlich", "intern"]}]
```

- `anbieter`: Pflicht, Schlüsselform `^[a-z0-9][a-z0-9._-]{0,63}$`. Es ist derselbe Name wie `anbieter` im Vertrag `modellwahl`
  (Abschnitt 1, etwa `copilot` für das Ziel des Halters, `wb-lokal` für den lokalen Server einer Route) und wie
  `anbieter[].schluessel` in der Registry des Gateways (Vertrag 7, Abschnitt 3). Es gibt keinen zweiten Namen.
- `modell`: optional, Text nach der Regel von `modell` in Vertrag 1 und Vertrag 2 (1 bis 128 Zeichen aus `[A-Za-z0-9._:/@+-]`),
  derselbe Name wie `modelle[].modell` der Liste von `modellwahl`. `null` ist kein gültiger Wert; ohne Modell fehlt das Feld.
- `klassen`: Pflicht, die **Auswahl** der Klassen, die das Modell sehen darf: eine Teilmenge von `klassen`, ohne Doppel, in
  beliebiger Reihenfolge, auch leer (das Modell sieht dann nichts). Die Auswahl ist eine Menge, keine Höchstklasse:
  `["oeffentlich", "kundendaten"]` erlaubt `kundendaten`, aber nicht `intern`.
- Ein Eintrag ohne `modell` ist die **Vorgabe des Anbieters** für jedes seiner Modelle ohne eigenen Eintrag, auch für ein neu
  erkanntes Modell (A196 b). Ein Eintrag mit `modell` gilt für genau dieses Modell bei genau diesem Anbieter. Dasselbe Modell bei
  einem anderen Anbieter hat einen eigenen Eintrag oder die Vorgabe jenes Anbieters (A196).
- Höchstens 256 Einträge. Kein Paar aus `anbieter` und `modell` (fehlendes `modell` als eigener Wert) darf zweimal stehen.

**Ungültig** (D13) ist die Vorgabe zusätzlich, wenn der Block keine Liste ist oder `null`, ein Eintrag kein Objekt ist, ein Feld
fehlt, unbekannt ist oder den falschen Typ hat, ein Name die Form verletzt, eine Klasse nicht in `klassen` steht oder doppelt
vorkommt, oder ein Paar doppelt steht. Fehlt der ganze Block, ist die Vorgabe gültig und es gibt keine Einträge (Punkt 5).

### 2. Route, Anbieter und Modell

- Die **Route** bleibt der Schlüssel der Route der Sitzung (Vertrag 1). Ihre `klasse` bleibt die **Höchstklasse** der Route: Sie
  sieht jede Klasse bis zu dieser Position (A34). `art` bleibt an der Route.
- **Anbieter und Modell** kommen wie die Route aus dem Start, nie aus der Anfrage des Agenten: das Modell aus dem Start (Vertrag 1),
  der Anbieter aus dem Vertrag `modellwahl` für Harness und Route (heute `copilot` für `copilot`, `wb-lokal` für eine lokale Route),
  mit dem Gateway aus dem Registry-Eintrag (Vertrag 7). Wer keinen Anbieter kennt, übergibt `null`.
- Das Tor prüft nicht, ob Anbieter und Route zusammenpassen; das tun Gateway (`gw.art_unvertraeglich`) und Registry. Es nimmt die
  Art der Route für die sichere Vorgabe (Punkt 3).

### 3. Regel D16 `klasse-nicht-fuer-modell` und die sichere Vorgabe

Neue Regel zwischen D6 und D7. Meldung: `Klasse der Einheit ist für das Modell auf Route {route} nicht freigegeben`.
Die Meldung nennt weder Anbieter noch Modell noch Inhalt.

Die **Auswahl des Modells** `S` ergibt sich so:

1. Gibt es einen Eintrag mit genau diesem Anbieter und genau diesem Modell, ist `S` seine Auswahl.
2. Sonst die Vorgabe des Anbieters (Eintrag ohne `modell`), wenn es sie gibt.
3. Sonst die **sichere Vorgabe**: bei einer Route der Art `cloud` alle Klassen außer der höchsten, bei `lokal` alle Klassen.
4. Ist das Modell `null` oder leer (etwa `copilot` ohne Modell, die CLI wählt selbst): `S` ist der Schnitt aus Schritt 2 oder 3 und
   den Auswahlen aller Modelleinträge dieses Anbieters. Grund: Das tatsächliche Modell kann jedes davon sein.
5. Ist der Anbieter `null` oder leer: `S` ist der Schnitt aus der sicheren Vorgabe der Route und allen Einträgen des Blocks.
   Grund: Ein unbekannter Anbieter bekommt nie mehr als der strengste bekannte Eintrag.

D16 trifft zu, wenn die wirksame Klasse der Einheit (D5) nicht in `S` liegt. Die Klasse der Route prüft weiter D6 davor. Es gilt
also der **strengere Wert** aus Route und Modell (A34): Die Einheit muss unter der Höchstklasse der Route liegen **und** in der
Auswahl des Modells stehen. Grund: Die Route ist die Grenze des Admins für den ganzen Weg, das Modell die für den Empfänger; keine
der beiden darf die andere aufheben.

Reihenfolge der Regeln ab dem Bau: D2, D3, D4, D6, D16, D7, D8, D9, D10, D11, D1.
alt: „D2, D3, D4, D6, D7, D8, D9, D10, D11, D1“ (Tabelle in Abschnitt 4).

### 4. D11 und die Freigabe je Kunde

D11 bleibt: Eine Cloud-Route bekommt Kundendaten nur mit der Freigabe für das Paar aus Route und Kunde (A50, A52). Neu ist D16
davor. Kundendaten erreichen ein Cloud-Modell damit nur, wenn **alle vier** Bedingungen gelten: Die Route hat die höchste Klasse,
die Auswahl des Modells enthält die höchste Klasse, der Kunde erlaubt die Route, und es gibt die Freigabe für Route und Kunde.
alt (D11, Abschnitt 4): „alle drei Bedingungen gelten: Sie hat die höchste Klasse, sie steht beim Kunden in `erlaubt`, und es gibt die Freigabe.“

### 5. Überführung der heutigen Felder und alte Dateien

| Feld | ab dem Bau | alt |
|---|---|---|
| `routen[].klasse` | unverändert die Höchstklasse der Route; die Auswahl des Modells kommt dazu (Schnitt) | einzige Klassengrenze des Wegs |
| `kundendaten_an_cloud.vorgabe` | weiter nur `"nie"`; der Wert benennt die sichere Vorgabe aus Punkt 3 | dieselbe Bedeutung, nur je Route |
| `kundendaten_an_cloud.freigaben` | unverändert je Route und Kunde; reicht allein nicht mehr | reichte zusammen mit `erlaubt` und Routenklasse |
| `kunden` | unverändert | unverändert |
| `modellklassen` | neu, optional | fehlte |

**Alte Dateien werden gelesen, nicht abgewiesen und nicht übersetzt.** Eine Vorgabe ohne `modellklassen` ist gültig und hat
keine Einträge; damit gilt die sichere Vorgabe (Fall `a194-alte-datei`). Gründe: Abweisen würde nach einem Update jeden Start
und jede Suche sperren. Übersetzen ginge nicht, weil eine alte Freigabe je Route keinen Anbieter und kein Modell nennt. Die sichere
Seite ist das Ergebnis ohne Übersetzung: Eine alte Freigabe von Kundendaten an eine Cloud-Route wirkt erst wieder, wenn der Admin
das Modell freigibt. Das trifft heute keine Installation, denn im Durchstich ist die Liste der Freigaben leer (Vertrag 2).
Die Einträge kommen aus dem Katalogschlüssel `modellklassen` von `regelebenen` (Punkt 7), nicht aus der Einstellungsdatei; eine
neue Fassung von Vertrag 2 ist nicht nötig. alt: „Die Fassung der Einstellungsdatei, in der der Block steht, legt Vertrag 2 fest;
dieser Vertrag braucht nur das Feld.“

Sichtbare Fälle, deren Erwartung sich mit dem Bau ändert (die Anfragen tragen keinen Anbieter, also gilt Punkt 3, Schritt 5);
Seit dem Bau tragen diese Anfragen den Anbieter `anb-a`, und ihre Vorgabe hat den Eintrag `{"anbieter": "anb-a", "klassen": [alle]}`
(`MIT_ANBIETER` in `faelle_bauen.py`). So treffen sie ihre Regel weiter, und ihre Erwartung bleibt. Die Gegenprobe ohne Eintrag ist
`a194-alte-datei`. alt: „`a194_faelle_bauen.py` rechnet die Liste nach … Mit dem Bau bekommen diese Anfragen einen Anbieter“:

`d11-cloud-freigabe` (Anfragen 0, 1, 2, 4), `d11-cloud-nie` (0), `d11-kundenwerkzeug-freigabe` (0, 1), `d11-kundenwerkzeug` (0),
`d12-reihenfolge` (1, 2, 3), `d13-doppel-in-listen` (0, 1): heute `frei`, `kundendaten-an-cloud`, `kunde-ohne-eintrag`,
`route-fuer-kunde-verboten` oder `route-fuer-kunde-nicht-erlaubt`, ab dem Bau ohne Eintrag `klasse-nicht-fuer-modell`.

Die Modellzonen (Abschnitt `zonen/`) und die Leseklassen der Person (Abschnitt `person/`) fragen das Tor ohne Anbieter und Modell
(`darf`). Für sie gilt Schritt 5: Keine Cloud-Route bekommt dort die höchste Klasse. Ihre sichtbaren Fälle zeigen das:
`z0-aus-` mit den sechs Fällen oben, `z7-gegenprobe-aus` (Anfrage 6), `p3-kunde-hebt` (2; seit dem Nachtrag 18.12.2026 `p3-kunde-hebt-nicht`), `p5-reihenfolge` (10) und
`p6-gleich-darf` (3) haben jetzt `klasse-nicht-fuer-modell`. D9 zeigen `p5-reihenfolge` und `p6-gleich-darf` mit dem neuen Kunden
`k-3` über eine lokale Route. Bei eingeschalteter Option der Modellzonen gilt D16 ebenso, direkt nach D6 (`zonen/VERTRAG.md`; `z1-jede-route`, `z3-freigabe-vorher`, `z3-freigabe-nachher`, `z8-reihenfolge`; Z7 auf lokaler Route in `z3-freigabe-lokal`).

### 6. Fail closed

- Fehlt der Block, gilt die sichere Vorgabe (Punkt 5). Fehlt ein Eintrag für Anbieter oder Modell, gilt die Vorgabe des
  Anbieters, sonst die sichere Vorgabe (Punkt 3).
- Ist der Block oder ein Eintrag kaputt, ist die ganze Vorgabe ungültig (D13): Es entsteht kein Tor, und der Aufrufer liefert nichts aus.
- Fehlen Anbieter oder Modell in der Anfrage, gilt der Schnitt aus Punkt 3, Schritte 4 und 5. Ein leerer Text zählt wie `null`.
- Vergleich byte-genau (D14) auch für Anbieter und Modell: `ANB-A` ist nicht `anb-a` und trifft keinen Eintrag.
- Eine leere Liste der Empfänger (Punkt 10) gibt keine Klasse frei: D16 trifft zu.

### 7. Admin-Schalter: Katalogschlüssel `modellklassen` in `regelebenen`

Die Quelle der Einträge ist der Katalogschlüssel `modellklassen` des Vertrags `regelebenen` (Abschnitt 15.20), kein Feld der
Einstellungsdatei (Entscheid des Orchestrators, 04.12.2026, abgestimmt mit `regelebenen`). Grund: Ein Feld in Vertrag 2 bräuchte
eine neue Fassung, die das Erststart-Profil nicht erreicht. Der Katalog hat Ebenen, die Richtung „nur enger“, die Sicht mit
Herkunft und die Protokollzeile schon. alt: „Lockern nur in der Firmendatei (`ebene: firma`, Feld `einstellung.modellklassen`)“
und „neues Feld `modellklassen` im Regelsatz“ (Vorschlag dieses Nachtrags, nie gebaut).

- **Form im Katalog:** eine Liste von `{"anbieter", "modell"?, "klassen"}`, höchstens 256 Einträge, kein Paar doppelt, Bereich
  `admin`. `klassen` ist eine Teilmenge von `klassen` der Einstellungsdatei. Die Kennungen haben die Form von Vertrag 2 Fassung 2
  (Ziel, Modell). Das ist dieselbe Form wie in Punkt 1.
- **Lockern** nur auf der Ebene `firma`. Ein Eintrag mit der höchsten Klasse für ein Cloud-Modell lockert die sichere Vorgabe für
  dieses Modell. Ein Eintrag ohne `modell` lockert für jedes Modell des Anbieters ohne eigenen Eintrag (A196 b).
- **Untere Ebenen** (Firma je Nutzer, Gruppe, Nutzer) setzen gleich oder enger; die Wirkung ist der Schnitt mit oben. Eine Lockerung
  ist ungültig, mit dem bestehenden Code von `regelebenen` (kein neuer Code).
- **Ein Eintrag einer unteren Ebene ohne `modell`** engt alle Modelle dieses Anbieters ein, auch solche mit eigenem Eintrag oben
  (Entscheid des Orchestrators, 04.12.2026). alt: „für dasselbe Paar aus Anbieter und Modell“. Das rechnet der Lader von
  `regelebenen`, nicht das Tor; die Fälle des Tors ändern sich dadurch nicht, denn das Tor sieht nur das Ergebnis.
- **Teilung zwischen Lader und Tor:** Der Lader von `regelebenen` liefert je Paar aus Anbieter und Modell die wirksame Auswahl mit
  Herkunft oder „kein Eintrag“. Das Tor bekommt die Einträge mit Auswahl als Block `modellklassen` (Punkt 1) und setzt für „kein
  Eintrag“ selbst die sichere Vorgabe ein (Punkt 3). Die sichere Vorgabe gehört diesem Vertrag. Name und Typ der Ausgabefunktion
  des Laders legt `regelebenen` fest; bis dahin gelten die Felder aus Punkt 1.
- **Anzeige** („Kundendaten freigegeben“, Herkunft) ist Sache der Oberfläche, nicht des Tors. `freigaben_entfernt` bleibt der Weg
  je Route und Kunde. alt: „Der Admin-Bereich zeigt je Anbieter und je Modell die wirksame Auswahl mit Herkunft … „Kundendaten
  freigegeben“ … Die Oberfläche schreibt den Eintrag“.

### 8. Aufruf des Außentestprogramms

Eine Anfrage darf zusätzlich `anbieter` und `modell` tragen, je Text oder `null`; fehlt ein Feld, gilt es als `null`. Ein anderer
Typ macht den Fall ungültig (Exit 2). alt (Abschnitt 5): „Ungültig ist auch eine Anfrage mit einem anderen Feld als `einheit`,
`route` und `kunde`“. Statt `anbieter` und `modell` darf eine Anfrage die Liste `empfaenger` tragen (Punkt 10). Die Fälle des
Nachtrags stehen seit dem Bau in `sichtbar/` mit den Präfixen `a194-` und `a199-` (25 Fälle, 10 gültige mit 39 Anfragen,
15 ungültige), erzeugt von `faelle_bauen.py`; die Fälle `a199-*` gehören zu Punkt 10. alt: „stehen in `ausstehend/faelle/` und
`ausstehend/erwartet/` (21 Fälle, 8 gültige mit 32 Anfragen, 13 ungültige), erzeugt von `a194_faelle_bauen.py` … Mit dem Bau wandern
sie nach `sichtbar/`.“

Bau (Abschnitt 7): Das Tor bekommt je Frage Anbieter und Modell (je Text oder keiner) und als Teil der Vorgabe die Einträge aus
Punkt 1; `Grund` bekommt die Variante für `klasse-nicht-fuer-modell`. Eine Frage ohne Anbieter und Modell bleibt möglich und
gilt nach Punkt 3, Schritt 5. Die Rust-Typen folgen, wenn `regelebenen` die Ausgabefunktion des Laders festgelegt hat.
alt: „`pub fn darf(…, modell: Modellbezug<'_>)` … `Vorgabe::neu` einen Parameter `modellklassen: Vec<Modellklassen>`“.

### 9. Offen

- A196 (a), ob ein neu erkanntes Modell sofort nutzbar ist, gehört nicht ins Tor. Geregelt ist es im Nachtrag A196: Schlüssel
  `modellfreigabe` (Vertrag `regelebenen`, Abschnitt 15.25) und Regel „wählbar“ (Vertrag `modellwahl`, Abschnitte 4 und 12). alt:
  „… gehört nicht ins Tor, sondern in `modellwahl` und Vertrag 2.“
- Geschlossen: ein Feld `modellklassen` in Vertrag 2 entfällt; die Quelle ist der Katalogschlüssel von `regelebenen` (Punkt 7).
- Die Kundenachse im Laufweg: Heute fragt nur die Wissenssuche `darf`, und nur mit dem Kunden der Notiz. Der Start einer Sitzung mit
  Kunde fragt `darf` nicht (Vertrag 1, „Entscheidung zu `kunde: null`“; Abschnitt 1 oben). Schnitt: eine neue Stufe in
  `start::pruefen` nach Stufe 16 fragt `darf` mit der höchsten Klasse der Vorgabe, Route, Kunde, Anbieter und Modell des Starts
  (Nachtrag 18.12.2026, Punkt 6; Entscheid des Betreibers, 18.12.2026). alt: „mit Einheit ohne Klasse“.

### 10. Empfängerliste (A199)

Herkunft: A199 der Anforderungsliste, Entscheid des Orchestrators, 04.12.2026. Advisor-Modelle (ein günstiges Modell arbeitet, ein
stärkeres berät) und weitere Fähigkeiten je Harness und Anbieter kommen nach dem Pilot. Dieser Punkt fasst nur Form und Regel des
Tors so, dass sie ohne Umbau dazukommen.

- **Form:** Die Frage an das Tor trägt statt eines einzelnen Anbieters und Modells eine **Liste der Empfänger**, jeder Eintrag
  `{"anbieter", "modell"?, "rolle"}`. `anbieter` und `modell` haben die Form und Bedeutung aus Punkt 2 (Text oder `null`; ein
  leerer Text zählt wie `null`; ohne Modell darf das Feld fehlen). `rolle` ist Pflicht: `arbeitet` für das Modell, das die Arbeit
  macht, `beraet` für ein Modell, das berät. Heute gibt es nur `arbeitet`; `beraet` ist in der Form schon gültig. Eine andere
  Rolle macht die Anfrage ungültig. Höchstens 16 Empfänger.
- **Regel:** Das Tor erlaubt nur, wenn die wirksame Klasse (D5) in der Auswahl `S` **jedes** Empfängers liegt (Punkt 3, je
  Empfänger gerechnet); sonst trifft D16 zu. Ein beratendes Modell ist ein eigener Empfänger mit denselben Regeln wie das
  arbeitende; es gibt keine eigene Regel daneben. Die Rolle ändert die Rechnung nicht. Die Meldung von D16 bleibt und nennt keinen
  Empfänger.
- **Alte Form:** Eine Frage mit einzelnem `anbieter` und `modell` (oder ohne beide) ist die Liste mit genau einem Eintrag mit
  `rolle: "arbeitet"`. Eine Anfrage mit `empfaenger` und zugleich `anbieter` oder `modell` ist ungültig (Exit 2).
- **Leere Liste:** `"empfaenger": []` gibt keine Klasse frei (fail closed, Punkt 6).
- **Bau:** Die Funktion des Tors nimmt eine Liste der Empfänger, heute mit einem Element, damit ein Advisor später ohne neue
  Signatur dazukommt. Gebaut: `darf_modell(v, einheit, route, kunde, empfaenger: &[Modellbezug])` mit `Modellbezug { anbieter,
  modell, rolle }` und `Rolle::Arbeitet`, `Rolle::Beraet`; `darf` ist die Liste mit einem unbekannten arbeitenden Empfänger.
  Stufe 16a von Vertrag 1 übergibt heute nur das arbeitende Modell.
- **Fälle:** `a199-zwei-empfaenger-einer-ohne-klasse` (einer ohne die Klasse: gesperrt; die leere Liste: gesperrt),
  `a199-zwei-empfaenger-mit-klasse` (beide mit der Klasse: erlaubt; die alte Form wie ein Empfänger), `a199-u-rolle-unbekannt`,
  `a199-u-beide-formen`.
- **Nicht in diesem Vertrag:** welche Paare aus arbeitendem und beratendem Modell ein Worker wählt und welche der Admin je Anbieter
  erlaubt (`modellwahl`), und wie der Modellweg beide Modelle anspricht (`modellweg`).

## Nachtrag A158: Umbau-Modus (Vormerkung nach dem Pilot)

Herkunft: A158 der Anforderungsliste (der Nutzer, 16.11.2026; Anwenderwunsch; Entscheid des Betreibers,
26.11.2026: nach dem Pilot). Wortlaut: „Daten über der Klasse des Modells werden vor der Ausgabe umgebaut statt gesperrt. Option
mit Vorgabe aus; nie als Freigabe gewertet; umgebaut wird nie durch das Zielmodell; die Grenzen werden angezeigt.“
Der Nachtrag ändert keinen Text der Abschnitte 1 bis 7 und keinen Nachtrag davor. `darf` und `darf_modell` bleiben unverändert.
Gebaut ist die Entscheidung im Crate `datentor` (`datentor::umbau`, Tests `crates/datentor/tests/umbau.rs`). Nicht gebaut sind
der Lader der Option, die Anzeige, die Protokollzeile und das Ausführen eines Modell-Umbauers (Punkt 9).

### 1. Schnitt: die dritte Antwort

Neben „darf“ und „darf nicht“ gibt das Tor eine dritte Antwort: **„umbauen“**. Sie entsteht nur in der neuen reinen Funktion
`darf_umbau`. Das Tor baut selbst nichts um, außer mit dem Regel-Umbauer (Punkt 6). Es entscheidet, **ob** umgebaut wird,
**wer** umbaut und **für welche Klasse**. Ausführen und Ausliefern ist Sache des Aufrufers (heute die Wissenssuche).

Antwort von `darf_umbau` (Form für Außentests und Protokoll; Rust-Form in Punkt 8):

```json
{"darf": false, "grund": "umbauen", "klasse": "kundendaten", "anlass": "klasse-ueber-route",
 "auftrag": {"umbauer": "regeln", "zielklasse": "oeffentlich"}, "meldung": "Einheit wird für Route cloud-a umgebaut"}
```

- `grund`: ein Code aus Vertrag 3 (Abschnitt 4 und Nachtrag A194), oder `umbauen` (U1), oder `umbau-ohne-umbauer` (U2).
- `darf`: `true` genau bei `frei`. Bei `umbauen` ist `darf` **immer `false`**: Das Original geht nie hinaus.
- `klasse`: die wirksame Klasse der Einheit (D5), wie in Abschnitt 3.
- `anlass`: der Code aus Vertrag 3, der zum Umbau führte (`klasse-ueber-route` oder `klasse-nicht-fuer-modell`); sonst `null`.
- `auftrag`: nur bei `umbauen`, sonst `null`. `umbauer` ist der gewählte Umbauer (Punkt 3), `zielklasse` die Klasse der umgebauten
  Fassung. Die Zielklasse liegt immer unter der wirksamen Klasse.
- `meldung`: fester Text; bei U1 `Einheit wird für Route {route} umgebaut`, bei U2 `Kein Umbauer für die Einheit auf Route {route}`.
  Die Meldung nennt nie Inhalt, Titel, Pfad, Kunde, Anbieter oder Modell.

Der Aufrufer gibt dem Modell bei `umbauen` nur die umgebaute Fassung weiter, nie `grund`, `klasse`, `anlass`, `auftrag` oder
`meldung` (wie A49 in Abschnitt 3). Bei `umbau-ohne-umbauer` gilt Abschnitt 3 für `darf: false`.

### 2. Option `optionen.umbau`

- **Name:** Katalogschlüssel `optionen.umbau` von `regelebenen` (Abschnitt 15.1), Bereich `admin`. Er gehört in den Katalog, nicht
  in die Einstellungsdatei; Grund wie bei `modellklassen` (Nachtrag A194, Punkt 7): ein Feld in Vertrag 2 bräuchte eine neue Fassung.
- **Werte:** `true` (an) oder `false` (aus). **Vorgabe: `false`.**
- **Ebene:** Feldart `aus_strenger` auf allen Ebenen, wie `optionen.herabstufen`: Die Firma schaltet an; ein Admin kann ihn für
  eine Gruppe oder eine Person wieder ausschalten; wirksam ist er nur, wenn keine Ebene `false` sagt. Eine Person ohne Adminrecht
  ändert ihn nie (Bereich `admin`).
- **Sicht des Tors:** `{"an": false, "umbauer": ["regeln"]}`. `an` ist der wirksame Wert für die Person der Sitzung. `umbauer` ist
  die Liste der Umbauer in Vorrangfolge, höchstens 8, keiner doppelt. Ein Modell-Umbauer hat die Form
  `{"route", "anbieter", "modell"}` (Route aus der Vorgabe, Anbieter in Schlüsselform, Modell nach der Namensregel von Vertrag 1).
  Der Katalog trägt in dieser Fassung nur den Schalter; die Liste ist fest `["regeln"]`, bis ein Modell-Umbauer gemessen ist
  (Punkt 9). Auch bei ausgeschalteter Option muss die Liste gültig sein; sonst entsteht keine Sicht (fail closed, wie die
  Modellzonen).
- Fehlt der Wert, gilt aus. Der Katalogschlüssel ist noch nicht im Katalog (Punkt 9).

### 3. Regeln

`darf_umbau` rechnet zuerst `darf_modell` mit derselben Frage. Danach:

| Regel | Wann | Antwort |
|---|---|---|
| U0 | Die Option ist aus. | genau die Antwort von `darf_modell`, mit Grund, Klasse und Meldung |
| U4 | Die Option ist an, und der Grund ist weder D6 `klasse-ueber-route` noch D16 `klasse-nicht-fuer-modell`. | genau die Antwort von `darf_modell`; `frei` bleibt `frei`, jede andere Sperre bleibt |
| U1 | Die Option ist an, der Grund ist D6 oder D16, und ein Umbauer der Liste ist zulässig. | `umbauen` mit dem ersten zulässigen Umbauer der Liste |
| U2 | wie U1, aber kein Umbauer ist zulässig | `umbau-ohne-umbauer`, gesperrt |

- **U3, zulässiger Umbauer.** Die umgebaute Fassung ist eine Einheit **ohne Kunde** mit der Zielklasse. Sie muss für dieselbe Route
  und **jeden** Empfänger der Frage (Nachtrag A194, Punkt 10) `frei` ergeben. Dazu:
  - **Regel-Umbauer:** Die Zielklasse ist die niedrigste Klasse. Er ist zulässig, wenn sie unter der wirksamen Klasse liegt und
    die Fassung `frei` ist.
  - **Modell-Umbauer:** Er ist **nie das Zielmodell**: Jeder Empfänger der Frage, auch ein beratender, muss Anbieter und Modell
    nennen, und eines davon muss sich byte-genau unterscheiden. Ein Empfänger ohne Anbieter oder Modell kann jedes Modell sein;
    dann ist kein Modell-Umbauer zulässig. Der Umbauer muss **das Original selbst sehen dürfen**: `darf_modell` mit derselben
    Einheit, demselben Kunden, seiner Route und ihm als einzigem Empfänger ergibt `frei`. Damit baut nie ein Modell mit niedrigerer
    Klasse als die Daten um, und die Regeln des Kunden (D7 bis D11) gelten auch für ihn. Die Zielklasse ist die höchste Klasse unter
    der wirksamen, für die die Fassung `frei` ist; gibt es keine, ist er nicht zulässig.
- **Nie Freigabe.** `umbauen` ist kein Fall von D1. Kein Wert der Option und kein Umbauer macht aus einer Sperre ein `frei`.
- **Kein stiller Durchlass.** Ohne zulässigen Umbauer gilt U2 mit eigenem Code. Eine leere Liste der Umbauer oder der Empfänger
  gibt nie `umbauen`.
- **Nur Klassengründe.** D2, D3, D4 (fehlende Route oder Klasse) und die Regeln des Kunden D7 bis D11 bleiben Sperren. Grund: Sie
  sind keine Frage der Klasse des Modells, sondern fehlende Angaben oder die Entscheidung des Kunden.
- D14 und D15 gelten unverändert: Vergleich byte-genau, reine Funktion, keine Panik.

### 4. Protokoll: Umbau, nie Freigabe

Für jede Einheit mit `umbauen` schreibt der Aufrufer eine Zeile `ausgabe.umgebaut` (Form in Vertrag 5, Abschnitt 6.14). Sie trägt
`ergebnis: "umgebaut"`, den Anlass, die wirksame Klasse, die Zielklasse und den Umbauer, nie `frei`. Für `umbau-ohne-umbauer`
schreibt er die bestehende Zeile `ausgabe.gesperrt` mit `grund: "umbau-ohne-umbauer"` (Vertrag 5, Abschnitt 1; der Code hat die
Schlüsselform). Schlägt das Schreiben einer Zeile `ausgabe.umgebaut` fehl, liefert der Aufrufer auch die umgebaute Fassung nicht
aus, wie bei `ausgabe.gesperrt`.

### 5. Angezeigte Grenzen

Jeder Umbauer hat einen festen Text seiner Grenze (`Umbauer::grenze`):

- Regel-Umbauer: „Umbau nach Regeln: Das Modell erfährt nur, dass eine Einheit getroffen wurde. Inhalt, Titel, Pfad, Klasse und
  Kunde der Einheit sieht es nicht.“
- Modell-Umbauer: „Umbau durch ein Modell: Ein anderes Modell, das die Einheit sehen darf, schreibt eine Fassung für die Klasse des
  Zielmodells. Dass diese Fassung nichts aus dem Original verrät, ist nicht gemessen.“

Angezeigt wird der Text an zwei Stellen: in den Einstellungen der Admins neben `optionen.umbau`, und in der Sitzung bei der Zahl der
umgebauten Einheiten, getrennt von der Zahl der gesperrten. Die Anzeige baut die Oberfläche, nicht das Tor (Punkt 9).

### 6. Der erste Umbauer: nur Regeln

Der Regel-Umbauer gibt dem Modell statt der Einheit einen festen Text (`datentor::umbau::REGELTEXT`):
„[Einheit umgebaut: Der Inhalt liegt über der Klasse dieses Modells. Inhalt, Titel, Pfad, Klasse und Kunde sind entfernt.]“

**Begründung.** Nur eine Ausgabe, die von der Einheit gar nicht abhängt, enthält für jede Eingabe nachweislich keinen Marker
des Originals. Schon der Titel kann einen Kundennamen tragen; Länge, Gliederung oder Schlüsselwörter tragen ebenfalls Teile des
Inhalts. Abschnitt 3 verbietet darum schon heute, dass die Meldung Inhalt, Titel oder Pfad nennt. Eine Schwärzung „nur Titel und
Klasse“ wäre nicht dicht, und die Klasse darf das Modell nach A49 nicht sehen. Was der Regel-Umbauer dem Modell gibt: dass eine
passende Einheit existiert. So kann es dem Menschen sagen, dass es dazu etwas gibt, das es nicht lesen darf, statt zu raten. Ein
nützlicherer Umbauer (ein lokales Modell, das zusammenfasst) folgt erst mit einer Messung der Dichtheit (Punkt 9).
Die Zielklasse des Regel-Umbauers ist die niedrigste Klasse, weil der Text nichts aus der Einheit trägt.

### 7. Fälle der Abnahme

Gebaut als Tests in `crates/datentor/tests/umbau.rs` (Klassen `oeffentlich`, `intern`, `kundendaten`; alle Daten erfunden):

| Test | Ausgangslage | Erwartet |
|---|---|---|
| `a158_abnahme_kundennotiz_an_interne_route` | Notiz der höchsten Klasse mit Kunde, Route der Klasse `intern`, Option an, Regel-Umbauer | `umbauen`, Anlass D6, Zielklasse `oeffentlich`, `darf` falsch; Ausgabe an das Modell gleich `REGELTEXT`; Marker der Notiz in der Ausgabe: 0 von 8 |
| `u0_option_aus_aendert_nichts` | Option aus (Vorgabe, `Default`, und aus mit Modell-Umbauer in der Liste); alle Klassen, Routen, Kunden und vier Empfängerlisten | Grund, Klasse, Meldung und `darf` genau wie `darf_modell` |
| `u1_nach_d16` | Klasse passt zur Route, nicht zur Auswahl des Modells | `umbauen` mit Anlass D16; ohne die niedrigste Klasse in der Auswahl: `umbau-ohne-umbauer` |
| `u2_ohne_umbauer_gesperrt` | leere Liste der Umbauer; leere Liste der Empfänger | `umbau-ohne-umbauer` |
| `u3_nie_das_zielmodell` | Modell-Umbauer gleich dem Zielmodell oder gleich dem Berater | nicht zulässig; der nächste der Liste gilt |
| `u3_unbekannter_empfaenger` | Empfänger ohne Modell oder mit leerem Modell | kein Modell-Umbauer zulässig |
| `u3_umbauer_braucht_die_klasse_der_daten` | Umbauer auf Route unter der Klasse, mit zu enger Auswahl, auf verbotener Route des Kunden | nicht zulässig; mit passender Route: Zielklasse die höchste erlaubte |
| `u4_andere_gruende_bleiben` | Option an; D1, D2, D3, D4, D7, D8, D9, D11 | Antwort von `darf_modell` unverändert |
| `u5_regelumbauer_haengt_nicht_von_der_einheit_ab` | zwei verschiedene Originale | gleicher Text, kein Marker; Modell-Umbauer: keine Ausgabe der Bibliothek |
| `umbau_neu_prueft_die_liste`, `codes_grenzen_und_meldungen` | Form der Sicht, Codes, Grenzen, Meldungen | Fehler je Verletzung, auch bei Option aus; Texte ohne Kunde, Modell und Klasse |

Außentests mit einem Unterbefehl `datentor umbau` gibt es noch nicht (Punkt 9).

### 8. Bau (Rust)

```rust
pub mod umbau {
    pub enum Umbauer { Regeln, Modell { route: String, anbieter: String, modell: String } }
    pub struct Umbau { /* privat */ }
    impl Umbau { pub fn aus() -> Umbau; pub fn neu(v: &Vorgabe, an: bool, umbauer: Vec<Umbauer>) -> Result<Umbau, UmbauFehler>; }
    pub enum UmbauGrund { Tor(Grund), Umbauen, OhneUmbauer }
    pub struct Auftrag { pub umbauer: Umbauer, pub zielklasse: String }
    pub struct UmbauAntwort { pub grund: UmbauGrund, pub klasse: Option<String>, pub anlass: Option<Grund>, pub auftrag: Option<Auftrag> }
    pub fn darf_umbau(v: &Vorgabe, u: &Umbau, einheit: &Einheit<'_>, route: Option<&str>, kunde: Option<&str>,
                      empfaenger: &[Modellbezug<'_>]) -> UmbauAntwort;
    pub fn umbauen(auftrag: &Auftrag, original: &str) -> Option<String>;   // Regeln: REGELTEXT; Modell: None
}
```

### 9. Offen

- Katalogschlüssel `optionen.umbau` in `regelebenen` (Abschnitt 15.1) und der Lader, der `Umbau` füllt. Nicht in diesem Stand,
  weil jeder neue Schlüssel alle Erwartungen der Sicht in `rust/spec/regelebenen/erwartet-setzen/` ändert (50 Dateien).
- Der Aufrufer (Wissenssuche, Vertrag 4) ruft `darf_umbau` statt `darf_modell`, liefert die Fassung aus und schreibt die Zeile.
- Anzeige der Grenzen (Punkt 5) in Ansicht und Einstellungen.
- Modell-Umbauer: Messung der Dichtheit (Marker des Originals in der Fassung) und Rückübersetzung der Antwort (the requirements list). Bis dahin
  nimmt der Katalog keinen Modell-Umbauer an.
- Zusammenspiel mit Modellzonen (`zonen/`) und Leseklassen der Person (`person/`): `darf_umbau` baut heute nur auf `darf_modell` auf.
- Außentests `datentor umbau` mit Fällen in `umbau/sichtbar/`.

## Nachtrag 18.12.2026: getrennte Achsen für Klasse und Kunde

Herkunft: Entscheid des Betreibers, 18.12.2026 (über den Orchestrator, 18.12.2026), Anforderungen A34, A35, A50, A51 und A156. Der Nachtrag ersetzt die Hebung
durch den Kunden (D5 alt) und den Rückfall auf die Vorgabestufe im Tor. Die Änderungen stehen mit „alt:“ an ihrer Stelle in den Abschnitten
1 bis 5 und in den Teilverträgen `person/`, `zonen/` und `klassen/`; dieser Abschnitt fasst sie zusammen.

1. **Fehlende Klasse sperrt.** Eine Klasse, die fehlt, `null` ist, kein Text ist oder nicht in `klassen` steht, ergibt immer D4
   `einheit-ohne-klasse`. Es gibt keinen neuen Grund-Code. Das Feld `klasse` der Antwort ist dann `null`.
2. **D5, eigene Klasse.** Die wirksame Klasse ist die eigene Klasse der Einheit. Der Kunde hebt sie nicht. Die Vorgabestufe (A35) gilt im
   Tor nicht: Sie wird beim Einlesen vergeben (Indexieren, Schreiben, Klassenrechnung `klassen/` K1), nie im Tor. Ein Aufrufer, der eine
   Einheit ohne Klasse liest, setzt die Vorgabestufe ausdrücklich als ihre Klasse, bevor er das Tor fragt. Erreicht ein echtes `null`
   das Tor doch, sperrt es nach Punkt 1. A35 und A156 bleiben damit gültig: Die Klassenabfrage nennt die gesetzte Klasse.
3. **Zwei Achsen.** Die Klassenachse prüft D4, D6 und D16 mit der eigenen Klasse, unverändert. Die Kundenachse prüft D8 bis D11 für jede
   Einheit mit Kunde, gleich welche Klasse sie hat. Ein leerer Text ist ein Kunde (D14). D7 sperrt eine Einheit der höchsten Klasse ohne
   Kunden. Ein Kunde kann eine Regel nur verschärfen: Seine Liste `erlaubt` öffnet keine Route, die die Klasse sperrt.
4. **Cloud nur mit Freigabe.** Jede Einheit mit Kunde braucht auf einer Route der Art `cloud` die Freigabe für das Paar aus Route und
   Kunde (D11). Die höchste Klasse braucht dort zusätzlich D16 (Nachtrag A194). Damit geht keine Einheit eines Kunden ohne Freigabe in
   die Cloud, auch nicht eine der Klasse `oeffentlich`.
5. **Reihenfolge (D12):** `route-fehlt`, `route-ohne-klasse`, `einheit-ohne-klasse`, `klasse-ueber-route`, `klasse-nicht-fuer-modell`,
   `kunde-fehlt`, `kunde-ohne-eintrag`, `route-fuer-kunde-verboten`, `route-fuer-kunde-nicht-erlaubt`, `kundendaten-an-cloud`, sonst
   `frei`. Die Codes und ihre Reihenfolge bleiben wie im Nachtrag A194; neu ist nur, wann sie zutreffen.
6. **Stufe 16a von Vertrag 1.** Der Start einer Sitzung mit Kunde fragt das Tor mit der höchsten Klasse der Vorgabe und dem Kunden.
   Eine Sitzung mit Kunde kann jede Einheit dieses Kunden lesen; die Route muss darum die höchste Klasse tragen. Das Ergebnis ist
   dasselbe wie vor dem Nachtrag. alt: „für eine Einheit ohne Klasse; sie gilt nach D5 als höchste Klasse“.
7. **Teilverträge.** `person/` (P3), `zonen/` (Z6, D6 und die Kundenregeln), `klassen/` (K2, K4) und der Umbau (Nachtrag A158) rechnen
   mit derselben wirksamen Klasse. Der Umbauer senkt nur unter die eigene Klasse: Die Zielklasse liegt unter der eigenen Klasse.
8. **Was sich für die Cloud ändert.** Vorher galt jede Einheit mit Kunde als höchste Klasse und kam ohne Eintrag in `modellklassen` nie
   über eine Cloud-Route. Jetzt kommt eine Einheit mit Kunde unter der höchsten Klasse über eine Cloud-Route, wenn ihre Klasse unter der
   Route liegt, der Kunde die Route erlaubt **und** die Freigabe für das Paar besteht; einen Eintrag in `modellklassen` braucht sie nicht,
   denn die sichere Vorgabe gibt einer Cloud-Route jede Klasse außer der höchsten. Das ist die einzige Stelle, an der der Nachtrag mehr
   erlaubt als vorher, und sie verlangt die Freigabe der Admins für genau dieses Paar. Ohne Freigabe bleibt die Einheit gesperrt. Lokal
   entfallen falsche Sperren: `intern` eines Kunden kommt über eine erlaubte lokale Route der Klasse `intern`.

**Geänderte Erwartungen** (je Anfrage begründet in der Abgabe des Baus; erzeugt von den `faelle_bauen.py` der vier Ordner):

- Vertrag 3: `d2-route-fehlt` (4), `d5-vorgabestufe-fehlt`, `d5-vorgabestufe-intern`, `d5-kunde-hebt` (jetzt `d5-kunde-hebt-nicht`),
  `d5-fehlende-klasse-mit-kunde`, `d5-ein-kunde-drei-klassen`, `d5-kundenregel-gegen-klasse`, `d6-vier-klassen` (3),
  `d11-cloud-freigabe` (4).
- Neu in Vertrag 3: `d8-d11-jede-klasse-mit-kunde`, `d11-jede-kundeneinheit-cloud-nie`, `d11-jede-kundeneinheit-freigabe`,
  `d12-fehlende-klasse`.
- `person/`: `p3-kunde-hebt` (jetzt `p3-kunde-hebt-nicht`), `p5-reihenfolge`, `p6-vorgabestufe`, `p6-gleich-darf`, `p7-vier-klassen`,
  `pl-lesen`, `pl-reihenfolge`, `pl-vorgabestufe`.
- `zonen/`: `z3-freigabe-vorher` (1), `z8-reihenfolge`, `z8-vier-klassen` und die Fälle `z0-aus-` aus Vertrag 3.
- `klassen/`: `k2-kunde-hebt` (jetzt `k2-kunde-hebt-nicht`), `k3-kundendaten`, `k3-reihenfolge`, `k3-modell-pflicht`, `k4-aufteilen`,
  `k4-aufteilen-ausdruecklich-an`, `k4-aufteilen-aus`, `k4-teile-senkung`.

**Bau (Rust):** `wirksam(&Vorgabe, &Einheit) -> Result<&str, Grund>` ohne Kunden; einziger Fehler `Grund::EinheitOhneKlasse`, jetzt auch
für `klasse: None`. alt: „`wirksam(&Vorgabe, &Einheit, kunde: Option<&str>)`“. `Vorgabe::vorgabestufe()` bleibt für das Einlesen.

**Nicht in diesem Nachtrag:** weitere Kundenzustände (Internetverbot, ungeprüfter Vertrag, Pflichtwerkzeuge; A51 zweiter Teil und A52).
Sie folgen in einem eigenen Nachtrag.

## Nachtrag 18.12.2026: getrennte höchste Klasse (`strenge_klassen`, D17)

Herkunft: Entscheid des Orchestrators, 18.12.2026, zur Anwenderrückmeldung (die höchste Klasse getrennt
modellieren). Die Klassen bilden eine lineare Ordnung, und eine Route nimmt jede Klasse bis zu ihrer eigenen (D6). Ein Anwender hat
aber eine Klasse, die nur auf Server unter Firmenkontrolle darf, und eine Kundenachse, deren Route höher steht. Ohne Eintrag in
`modellklassen` sah eine lokale Route der höheren Klasse auch die strenge Klasse, darunter der Arbeitsplatz. Dieser Nachtrag schließt das
in der Vorgabe selbst, ohne Eintrag einer Ebene.

1. **Feld.** `strenge_klassen` in der Vorgabe (Abschnitt 2) und in Vertrag 2 Fassung 3. Ohne das Feld ändert sich nichts.
2. **D17 `klasse-nur-eigene-route`.** Steht die wirksame Klasse in `strenge_klassen`, darf die Einheit nur auf eine Route, deren Klasse
   genau diese Klasse ist. Jede andere Route sperrt, auch eine Route einer höheren Klasse. Eine niedrigere Route sperrt schon D6.
3. **Reihenfolge (D12):** `route-fehlt`, `route-ohne-klasse`, `einheit-ohne-klasse`, `klasse-ueber-route`, `klasse-nur-eigene-route`,
   `klasse-nicht-fuer-modell`, `kunde-fehlt`, `kunde-ohne-eintrag`, `route-fuer-kunde-verboten`, `route-fuer-kunde-nicht-erlaubt`,
   `kundendaten-an-cloud`, sonst `frei`.
4. **Kein Eintrag lockert D17.** `modellklassen` (D16), die Modellzonen (`zonen/`, nach Z6 wie D6) und der Kunde wirken nur zusätzlich.
5. **Vertrag 2.** Eine Route einer strengen Klasse ist lokal, und ihr Ziel ist nicht der Arbeitsplatz selbst (Stufe 49,
   `einst.strenge_route`). Die strenge Klasse liegt so nur auf Servern unter Firmenkontrolle.
6. **Bau (Rust):** `Vorgabe::mit_strengen_klassen(&[String])` mit `VorgabeFehler::StrengeKlasseUnbekannt` und
   `VorgabeFehler::SchluesselDoppelt`, `Vorgabe::strenge_klassen()`, `Grund::KlasseNurEigeneRoute`. `einst::vorgabe_aus` übernimmt das
   Feld; `rangkern` ebenso. Die Programmform liest `strenge_klassen` als optionales Feld der Vorgabe.
7. **Fälle:** Vertrag 3 `d17-strenge-klasse-nur-eigene-route`, `d17-ohne-strenge-klassen` und die ungültigen `d17-u-klasse-unbekannt`,
   `d17-u-klasse-doppelt`, `d17-u-keine-liste`, `d17-u-null`; Tests `tests/strenge.rs`, `d17_strenge_klasse_in_zonen` in
   `tests/zonen.rs`.
   Keine Erwartung eines bestehenden Falls ändert sich.
