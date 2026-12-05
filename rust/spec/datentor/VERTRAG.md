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
  diesem Kunden für eine Einheit ohne Klasse; sie gilt nach D5 als höchste Klasse (Entscheid des Orchestrators, 04.12.2026). Der Kundenraum
  (A53) folgt nach dem Durchstich. alt: „Die Sitzung trägt in `darf` keinen Kunden; der Kundenraum (A53) folgt nach dem Durchstich.“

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
- `vorgabestufe`: die Klasse für eine Einheit ohne Klasse (A35, Option „Vorgabestufe“). Sie muss in `klassen` stehen. Fehlt das Feld, gilt die höchste Klasse (A35: Vorgabe ist die empfindlichste Stufe). `null` ist kein gültiger Wert (Nachtrag 20.11.2026).
- `routen`: je Route `schluessel`, `art` (`cloud` oder `lokal`) und `klasse`. Die Klasse ist die höchste Klasse, die die Route sehen darf (H, A34). Fehlt `klasse` oder ist sie `null`, hat die Route keine Klasse (A42). Die Art entscheidet nur über Abschnitt 4, D11.
- `kunden`: je Kunde `schluessel`, `erlaubt` und `verboten`, je eine Liste von Routenschlüsseln (A51). Fehlt eine Liste, gilt sie als leer. Eine Route darf in einer Liste mehrfach stehen; das ändert nichts (Nachtrag 20.11.2026).
- `kundendaten_an_cloud`: `vorgabe` hat nur den Wert `"nie"` (A50). `freigaben` ist eine Liste von Paaren `{"route", "kunde"}`; jedes Paar ist ein Schalter der Admins (A50, A52). Ein Paar darf mehrfach stehen (Nachtrag 20.11.2026). `route` und `kunde` eines Paars sind Texte; ein anderer Wert, etwa eine Liste, macht die Vorgabe ungültig (Nachtrag 20.11.2026, 3). Fehlt das ganze Objekt, gilt `"nie"` ohne Freigaben.

**Schlüssel** haben die Form `^[a-z0-9][a-z0-9._-]{0,63}$`, wie in Vertrag 1 und Vertrag 5. Das gilt für Klassen, Routen und Kunden in der Vorgabe.

**Pflichtfelder** sind `klassen`, `routen` und `kunden`, je Route `schluessel` und `art`, je Kunde `schluessel`, in `kundendaten_an_cloud` das Feld `vorgabe` und je Freigabe `route` und `kunde`.
Alle anderen Felder dürfen fehlen, mit der oben genannten Bedeutung; `freigaben` gilt dann als leer.

**Ungültig** ist eine Vorgabe (D13), wenn eine dieser Bedingungen gilt:

- Ein Feld fehlt, hat den falschen Typ oder ist unbekannt. Die Form ist geschlossen, auf jeder Ebene.
- Ein Schlüssel hat nicht die Form, oder ein Schlüssel kommt in seiner Liste doppelt vor.
- `art` ist weder `cloud` noch `lokal`, oder die Klasse einer Route steht nicht in `klassen`.
- `erlaubt` oder `verboten` nennt eine Route, die es nicht gibt.
- Eine Freigabe nennt eine unbekannte Route, eine Route der Art `lokal` oder einen unbekannten Kunden.
- `vorgabe` ist nicht `"nie"`, oder `vorgabestufe` steht nicht in `klassen`.

Mit einer ungültigen Vorgabe entsteht kein Tor. Der Aufrufer liefert dann nichts aus (V).

## 3. Antwort

```json
{"darf": false, "grund": "klasse-ueber-route", "klasse": "kundendaten", "meldung": "Klasse der Einheit liegt über Route cloud-a"}
```

- `darf`: `true` genau dann, wenn `grund` gleich `frei` ist.
- `grund`: ein Code aus der Tabelle in Abschnitt 4. Die Codes haben die Schlüsselform; Vertrag 5 kann sie in die Protokollzeile übernehmen.
- `klasse`: die **wirksame Klasse** der Einheit (D5) als Schlüssel, oder `null`, wenn die Einheit keine gültige Klasse hat. Sie steht auch bei jedem anderen Grund, damit die Protokollzeile sie nennen kann.
- `meldung`: fester Text je Grund nach der Tabelle; `{route}` steht für die Route so, wie sie übergeben wurde. Die Meldung nennt nie Inhalt, Titel, Pfad oder Kunden der Einheit.

Der Aufrufer gibt bei `darf: false` dem Modell nur die Zahl der gesperrten Einheiten weiter, nie `grund`, `klasse` oder `meldung` (A49; Vertrag 4).

## 4. Regeln

Die Prüfungen laufen in dieser Reihenfolge. Die erste zutreffende bestimmt den Grund (D12).

| Regel | Code | Wann | Meldung | Herkunft |
|---|---|---|---|---|
| D2 | `route-fehlt` | Die Route fehlt oder ist leer. | `Anfrage ohne Route` | A43 |
| D3 | `route-ohne-klasse` | Die Route steht nicht in der Vorgabe, oder sie hat keine Klasse. | `Route {route} hat keine Klasse` | A42 |
| D4 | `einheit-ohne-klasse` | Die Klasse der Einheit ist angegeben, aber kein Text oder nicht in `klassen`. Eine fehlende Klasse (`null`) ist kein Fall von D4, sie bekommt die Vorgabestufe (D5). | `Einheit ohne gültige Klasse` | (V), fail closed wie A42 |
| D6 | `klasse-ueber-route` | Die wirksame Klasse der Einheit liegt über der Klasse der Route. | `Klasse der Einheit liegt über Route {route}` | A34 |
| D7 | `kunde-fehlt` | Die wirksame Klasse ist die höchste, und die Einheit hat keinen Kunden. | `Kundendaten ohne Kunde` | (V) |
| D8 | `kunde-ohne-eintrag` | Der Kunde steht nicht in `kunden`. | `Kunde ohne Eintrag in der Kundenvorgabe` | A51 |
| D9 | `route-fuer-kunde-verboten` | Die Route steht in `verboten` des Kunden. `verboten` geht vor `erlaubt`. | `Route {route} ist für diesen Kunden verboten` | A51 |
| D10 | `route-fuer-kunde-nicht-erlaubt` | Die Route steht nicht in `erlaubt` des Kunden. | `Route {route} ist für diesen Kunden nicht erlaubt` | A51 |
| D11 | `kundendaten-an-cloud` | Die Route hat die Art `cloud`, und es gibt keine Freigabe für genau dieses Paar aus Route und Kunde. | `Kundendaten an Cloud-Route {route} ohne Freigabe` | A50, A52 |
| D1 | `frei` | sonst | `frei` | |

D7 bis D11 gelten nur für Kundendaten, also für Einheiten mit Kunde oder mit der höchsten Klasse.

- **D5, wirksame Klasse:** Hat die Einheit einen Kunden, ist ihre wirksame Klasse die höchste Klasse (V; wie `kundeHebtAufCustomer` mit Vorgabe an im alten Stack). Sonst ist es ihre eigene Klasse; fehlt sie, die Vorgabestufe (A35). Beispiel: `intern` mit Kunde `k-a` ergibt `kundendaten`, ohne Kunde `intern`.
- **D11, die Freigabe hebt die Klasse nicht:** Eine Cloud-Route bekommt Kundendaten nur, wenn alle drei Bedingungen gelten: Sie hat die höchste Klasse, sie steht beim Kunden in `erlaubt`, und es gibt die Freigabe. Es gilt der strengere Wert (H, A34). Der Schalter verlangt keinen Beleg zu einem Vertrag (A50).
- **D14, Schlüssel byte-genau:** Route, Kunde und Klasse werden byte-genau verglichen, ohne Umwandlung von Groß- und Kleinschreibung, ohne Normalisierung und ohne Kürzen von Leerraum. `K-A` ist nicht `k-a`. Ein leerer Text als Kunde ist ein Kunde und kein Sonderfall (Nachtrag 20.11.2026): Die wirksame Klasse ist die höchste (D5), und weil kein Schlüssel in `kunden` leer ist, folgt höchstens D8 `kunde-ohne-eintrag`. Vertrag 4 reicht für ein Feld `kunde`, das kein Text ist, einen leeren Text weiter; so bleibt die Einheit sicher gesperrt.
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
- Fehlt `klasse` in der Einheit, gilt sie als `null` (Vorgabestufe, D5). Fehlt `route` in der Anfrage, gilt sie als `null` (D2). Fehlt `kunde`, gilt er als `null`.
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
`z0-aus-` mit den sechs Fällen oben, `z7-gegenprobe-aus` (Anfrage 6), `p3-kunde-hebt` (2), `p5-reihenfolge` (10) und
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

- A196 (a), ob ein neu erkanntes Modell sofort nutzbar ist, gehört nicht ins Tor, sondern in `modellwahl` und Vertrag 2.
- Geschlossen: ein Feld `modellklassen` in Vertrag 2 entfällt; die Quelle ist der Katalogschlüssel von `regelebenen` (Punkt 7).
- Die Kundenachse im Laufweg: Heute fragt nur die Wissenssuche `darf`, und nur mit dem Kunden der Notiz. Der Start einer Sitzung mit
  Kunde fragt `darf` nicht (Vertrag 1, „Entscheidung zu `kunde: null`“; Abschnitt 1 oben). Schnitt: eine neue Stufe in
  `start::pruefen` nach Stufe 16 fragt `darf` mit Einheit ohne Klasse, Route, Kunde, Anbieter und Modell des Starts.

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
