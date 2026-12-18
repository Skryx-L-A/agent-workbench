# Vertrag vergabe: Vergabestelle am Firmenserver (Fassung 1, Entwurf, Stand 16.12.2026)

Der Vertrag legt die Gegenseite des Runners am Firmenserver fest: die Kopplung eines Arbeitsrechners mit einem Menschen, den
Transport, die Formen von Vergabe, Abbruch und Ausgang, den Widerruf, die Einmaligkeit, die Bindung und die Codes. Gebaut ist das
Crate `vergabe` (`rust/crates/vergabe`), eine Bibliothek. alt: „Er legt sie fest, bevor Code entsteht. Es gibt noch keinen Rust-Code
und kein Crate.“
„(V)“ heißt: in diesem Vertrag festgelegt. „(H)“ heißt: hergeleitet, nicht gemessen und nicht entschieden. Alle Namen, Pfade,
Schlüssel und Werte in Beispielen sind erfunden.

**Diese Datei ist die einzige Stelle der Formen** von Kopplung, Abholen, Vergabe, Abbruch und Ausgang (Abschnitt 4). Der Vertrag
`runner` (`rust/spec/runner/README.md`) verweist auf sie und legt nur fest, wie der Runner sie prüft und was er damit tut.

## Herkunft

- Anforderung **A133** („Runner am Arbeitsrechner“). Quelle ist `rust/spec/gateway/README.md`, Abschnitt 9a. Wortlaut der Liste nicht
  abgeglichen (Entscheid des Orchestrators, 16.12.2026; Vertrag `runner`, R-1).
- `rust/spec/gateway/README.md:420`: Der Server vergibt dem Runner Läufe; ob eine Vergabe gültig ist, prüft der Runner; das Gateway
  kennt keine Vergabe.
- `rust/spec/freigabe-anker/README.md:565-567`: Ein Auftrag kommt zwischen Maschinen nur mit Schlüssel an; sein Ergebnis gilt erst mit
  einer geprüften Aussage der Gegenstelle, nie allein mit dem Exitcode des Transports.
- Vorläufer im alten Stack: Die Rolle `runner` kam nur über eine Anmeldung, die ein Mensch auf seinem Gerät freigab
  (`the previous implementation` und `:142-147`). Die Anmeldung eines Arbeitsrechners am Gateway band einen Vorgang an eine frische
  Anmeldung des Menschen und hielt vom Code nur den sha256 (`the previous implementation`). Beides übernimmt dieser
  Vertrag als Gedanken, ohne Pfade und Namen des alten Stacks.
- Die Vergabestelle bekommt diesen eigenen Vertrag vor dem Bau des Runners (Entscheid des Orchestrators, 16.12.2026; Vertrag
  `runner`, R-3).

## Dateien

| Pfad | Inhalt |
|---|---|
| `README.md` | dieser Vertrag |

Die sichtbaren Fälle der Prüfung im Runner stehen in `rust/spec/runner/faelle/`. Falldateien der Vergabestelle folgen; bis dahin gilt
die Tabelle in Abschnitt 10 als Soll.

## 1. Zweck und Grenze

**Zweck (V).** Die Vergabestelle ist der Teil des Firmenservers, der Arbeitsrechner koppelt, Vergaben ausstellt, Abbrüche sendet,
Ausgänge annimmt und Kopplungen widerruft.

**Grenze (V).**

- Die Vergabestelle startet nichts am Arbeitsrechner. Sie stellt nur signierte Nachrichten bereit, die der Runner abholt.
- Sie erreicht den Arbeitsrechner nie von sich aus. Jede Verbindung baut der Runner auf.
- Sie entscheidet nicht über Route, Klasse oder Kunde eines Laufs. Das prüfen am Arbeitsrechner der Kern-Dienst mit dem Crate `start`
  und die Stelle mit `sitzung.starten`. Eine Vergabe ist eine Bitte um einen Start, keine Erlaubnis.
- Sie hält keinen Modellschlüssel und keinen Schein des Gateways. Ein vergebener Lauf meldet sich am Gateway wie jeder andere an.
- Ein Exitcode eines Transports ist für sie nie ein Ergebnis. Ein Ergebnis ist nur ein Ausgang mit gültiger Signatur des Geräts.

## 2. Rollen (V)

| Wer | darf | Nachweis |
|---|---|---|
| Mensch, angemeldet in der Oberfläche des Servers | einen Kopplungscode für sich erzeugen; eine Kopplung für sich bestätigen oder ablehnen; eigene Kopplungen widerrufen; eine Vergabe an ein eigenes gekoppeltes Gerät anfordern; einen eigenen vergebenen Lauf abbrechen | Anmeldung am Server; für Bestätigen eine frische Anmeldung nach dem Start der Kopplung (Abschnitt 3.2) |
| Admin des Servers | jede Kopplung widerrufen | Anmeldung mit Admin-Rolle |
| Runner (Gerät) | Kopplung beantragen und ihren Stand fragen; abholen; Ausgang melden | Signatur mit dem Gerätschlüssel |
| Agent, Lauf, jeder andere Prozess | nichts | – |

- Eine Vergabe für eine Person geht nur an ein Gerät, das mit genau dieser Person gekoppelt ist.
- Ob ein Lauf am Server Vergaben anfordern darf (etwa ein Orchestrator, der einen Worker am Arbeitsrechner will), ist offen
  (OPEN V-3). In Fassung 1 fordert nur ein Mensch an.

## 3. Kopplung

### 3.1 Kopplungscode (V)

Der Mensch erzeugt in der Oberfläche einen Code. Der Code hat die Form `kc-<26 Zeichen base32 klein>-<32 Hex klein>`:

- Der erste Teil sind 16 Zufallsbyte (base32 nach RFC 4648, Kleinbuchstaben, ohne Auffüllung).
- Der zweite Teil sind die ersten 16 Byte des sha256 des öffentlichen Schlüssels der Vergabestelle, hexadezimal.

Der Code gilt 600 s und einmal. Die Vergabestelle hält nur seinen sha256, die Person und die Frist. Der zweite Teil bindet den
Schlüssel der Vergabestelle an etwas, das der Mensch über die Oberfläche gesehen hat: Der Runner nimmt bei der Kopplung nur einen
Schlüssel der Vergabestelle an, dessen sha256 so beginnt. Grund (H): Sonst hinge der Schlüssel allein am TLS-Zertifikat.

### 3.2 Ablauf (V)

1. Der Runner erzeugt das Schlüsselpaar und sendet `kopplung` (Abschnitt 4.2) mit dem Code und seinem öffentlichen Schlüssel,
   signiert mit dem neuen Schlüssel.
2. Die Vergabestelle prüft Code, Frist und Signatur. Sie legt einen Vorgang `kp-<n>` im Zustand `wartet` an und verbraucht den Code.
   Antwort `wartet` mit der Kennung des Vorgangs.
3. Der Runner zeigt den Fingerabdruck seines Schlüssels (die ersten 8 Byte des sha256, hexadezimal in vier Gruppen) und fragt mit
   `kopplung_stand` höchstens alle 2 s nach. Die Form ist genau: 16 Hexziffern in Kleinbuchstaben, vier Gruppen zu vier Ziffern, die
   Gruppen durch je ein Leerzeichen getrennt, etwa `6668 7aad f862 bd77` (Nachtrag 17.12.2026, Abschnitt 14). Vorher war das
   Trennzeichen nicht festgelegt.
4. Die Oberfläche zeigt dem Menschen denselben Fingerabdruck. Der Mensch bestätigt mit einer frischen Anmeldung, die nach Schritt 2
   entstand, oder lehnt ab.
5. Bei Bestätigung antwortet `kopplung_stand` mit `gekoppelt`, dem Pseudonym der Person und dem öffentlichen Schlüssel der
   Vergabestelle. Der Runner prüft den Schlüssel gegen den zweiten Teil des Codes und legt ihn ab.
6. Ohne Bestätigung binnen 600 s nach Schritt 2 wird der Vorgang `abgelaufen`.

Ein Gerätschlüssel ist höchstens einmal gekoppelt. Ein neuer Code für dasselbe Gerät braucht einen neuen Schlüssel.

## 4. Formen (die einzige Stelle)

### 4.1 Gemeinsam (V)

- **Bytes.** Jede Nachricht ist ein JSON-Objekt in RFC 8785, UTF-8 ohne BOM, höchstens 65 536 Byte, streng gelesen wie der Rahmen
  der Stelle (Vertrag 6, Abschnitt 13.3). Jede Form ist geschlossen: ein fehlendes oder weiteres Feld ist ein Formfehler.
- **Signatur.** `signatur` ist Ed25519 nach RFC 8032 über die Bytes in RFC 8785 desselben Objekts ohne den Schlüssel `signatur`,
  als base64 nach RFC 4648 mit Auffüllung (88 Zeichen).
- **Zahlen.** Zeiten in Millisekunden seit 1970 als Ganzzahl von 0 bis 253 402 300 799 999. `fassung` ist eine Ganzzahl.
- **Kennungen.** `geraet` ist der sha256 des öffentlichen Gerätschlüssels, 64 Zeichen hexadezimal klein. `person` hat die Form
  `^ps_[0-9a-f]{32}$` (Vertrag 6, Abschnitt 4). `vergabe` hat die Form `^vg-[0-9]{1,15}-[1-9][0-9]{0,9}$`: Ladezeit der
  Vergabestelle in ms und ein Zähler ab 1, wie die Anfragekennung der Stelle. Eine Kennung wird nie zweimal vergeben, auch nicht
  über einen Neustart.
- **Antworten der Vergabestelle.** `{"ok": true, "ergebnis": <Wort>, …}` oder `{"ok": false, "code": "<code>", "grund": "<fester
  ASCII-Text>"}`, jeweils mit `geraet`, `folge` und `signatur`, wenn die Anfrage gebunden werden kann (Abschnitt 15). alt:
  „`{"ok": true, "ergebnis": <Wort>, …}` oder `{"ok": false, "code": "<code>", "grund": "<fester ASCII-Text>"}`.“

### 4.2 Runner an die Vergabestelle (V)

Jede Anfrage trägt `folge`: eine Ganzzahl ab 1, die der Runner je Gerät streng steigend führt. Die Vergabestelle merkt sich die
höchste angenommene `folge` je Gerät und lehnt jede kleinere oder gleiche ab (`vg.folge`). Das schützt gegen Wiederholung. Bei
`kopplung` und `kopplung_stand` beginnt `folge` bei 1 und läuft danach weiter.

| `art` | Felder außer `art`, `fassung`, `signatur` | Antwort bei Erfolg |
|---|---|---|
| `kopplung` | `code`, `schluessel` (öffentlicher Gerätschlüssel, base64, 44 Zeichen), `folge`, `zeit_ms` | `{"ok":true,"ergebnis":"wartet","kopplung":"kp-<n>"}` |
| `kopplung_stand` | `kopplung`, `geraet`, `folge`, `zeit_ms` | `wartet`; `{"ok":true,"ergebnis":"gekoppelt","person":…,"schluessel":<base64 der Vergabestelle>}`; Ablehnung `vg.kopplung_abgelehnt` oder `vg.kopplung_abgelaufen` |
| `abholen` | `geraet`, `folge`, `zeit_ms` | `{"ok":true,"ergebnis":"leer"}` oder `{"ok":true,"ergebnis":"nachricht","nachricht":<vergabe oder abbrechen>}` |
| `ausgang` | `geraet`, `vergabe`, `ergebnis`, `code`, `sitzung`, `folge`, `zeit_ms` | `{"ok":true,"ergebnis":"angenommen"}` oder `{"ok":true,"ergebnis":"bekannt"}` (Abschnitt 6) |

- `abholen` hält die Verbindung bis zu 30 s offen, wenn nichts bereitliegt, und antwortet dann `leer`. Je Antwort kommt höchstens
  eine Nachricht. Eine Nachricht bleibt bereit, bis der Runner einen Ausgang zu ihr meldet; danach geht sie nicht mehr hinaus.
- `ausgang`: `ergebnis` ist `abgelehnt`, `gestartet`, `beendet` oder `abgebrochen`. `code` ist Text oder `null`, `sitzung` ist
  `^s-[1-9][0-9]{0,8}$` oder `null`. Bei `gestartet` ist `sitzung` gesetzt und `code` `null`; bei `abgelehnt` ist `code` gesetzt
  und `sitzung` `null`.
- `zeit_ms` darf höchstens 60 000 ms von der Uhr der Vergabestelle abweichen (`vg.zeit`).

### 4.3 Vergabestelle an den Runner (V)

**Vergabe:**

```json
{"art": "vergabe", "fassung": 1, "vergabe": "vg-1765843200000-7", "geraet": "<64 Hex>",
 "person": "ps_0123456789abcdef0123456789abcdef", "ausgestellt_ms": 1765843200000, "ablauf_ms": 1765843260000,
 "start": {"…": "Start-Struktur nach Vertrag 1, ohne sitzung und ohne marker"}, "signatur": "<88 Zeichen>"}
```

- `start` ist ein JSON-Objekt. Die Vergabestelle prüft es vor dem Ausstellen mit dem Crate `start` (Stufen 1 bis 13 der Form). Sie
  setzt nie `sitzung` und nie `marker`. Die Stufen 14 bis 17 prüft der Kern-Dienst am Arbeitsrechner gegen seine Einstellungen.
- `ablauf_ms - ausgestellt_ms` ist höchstens 600 000.

**Abbruch:**

```json
{"art": "abbrechen", "fassung": 1, "vergabe": "vg-1765843200000-7", "geraet": "<64 Hex>", "ausgestellt_ms": 1765843300000,
 "signatur": "<88 Zeichen>"}
```

## 5. Widerruf (V)

1. Der Mensch widerruft eine eigene Kopplung oder der Admin eine beliebige. Die Kopplung geht in den Zustand `widerruf_laeuft`.
2. In diesem Zustand stellt die Vergabestelle keine neue Vergabe für das Gerät aus. Für jede Vergabe ohne Endausgang
   (`beendet`, `abgebrochen`, `abgelehnt`) legt sie einen Abbruch bereit. `abholen` und `ausgang` gehen weiter.
3. Sobald jede Vergabe des Geräts einen Endausgang hat, spätestens 600 s nach Schritt 1, ist die Kopplung `widerrufen`. Ab dann lehnt
   die Vergabestelle jede Anfrage des Geräts mit `vg.widerrufen` ab.
4. Der Runner, der ein geprüftes `vg.widerrufen` erhält (Abschnitt 15), legt eine Sperre in seinem Zustandsordner an, löscht
   Gerätschlüssel und Kopplung und zuletzt die Sperre und endet mit Exit 77. Scheitert das Löschen, bleibt die Sperre, bis die Person
   `wb-runner entkoppeln` aufruft (Vertrag `runner`, Abschnitt 16). alt (Fassung vom 17.12.2026 vor Abschnitt 15): „Der Runner, der
   `vg.widerrufen` erhält, legt eine Sperre in seinem Zustandsordner an und endet mit Exit 77. Gerätschlüssel und Kopplung löscht
   erst die Person mit `wb-runner entkoppeln` (Vertrag `runner`, Abschnitt 15).“ Grund damals: Die Antwort trug noch keine Signatur
   (OPEN V-8). Davor alt: „löscht Gerätschlüssel und Kopplung und endet mit Exit 77 (Vertrag `runner`)“.

Grund (H): Ein sofortiger Widerruf ließe laufende Sitzungen ohne Abbruch weiterlaufen, weil die Sitzung dem Kern-Dienst gehört und
der Runner ohne Abbruch nichts beendet (Vertrag `runner`, R-9).

## 6. Einmaligkeit und Bindung (V)

- **Vergabe.** Die Vergabestelle stellt jede Kennung genau einmal aus. Der Runner hält gesehene Kennungen und lehnt eine zweite ab
  (Vertrag `runner`, Abschnitt 4.2, Stufe 7).
- **Ausgang.** Je Vergabe nimmt die Vergabestelle höchstens einen Startausgang (`abgelehnt` oder `gestartet`) und danach höchstens
  einen Endausgang (`beendet` oder `abgebrochen`) an. `abgelehnt` ist zugleich Endausgang. Ein Ausgang, dessen Felder außer `folge`,
  `zeit_ms` und `signatur` einem schon angenommenen gleichen, ergibt `bekannt`: Der Runner wiederholt nach einer Unterbrechung, ohne
  zu wissen, ob die erste Sendung ankam. Ein abweichender Ausgang derselben Stufe ist `vg.ausgang_widerspruch`. Ein Endausgang vor dem
  Startausgang ist `vg.ausgang_reihenfolge`.
- **Bindung.** Eine Kopplung bindet einen Gerätschlüssel an eine Person. Eine Vergabe nennt Gerät und Person dieser Kopplung. Ein
  Ausgang ist nur gültig, wenn ihn das Gerät der Vergabe signiert hat (`vg.geraet_fremd` sonst).
- **Folge.** Siehe Abschnitt 4.2.

## 7. Prüfreihenfolge einer Anfrage des Runners (V)

| Stufe | Prüfung | Code |
|---|---|---|
| 1 | höchstens 65 536 Byte, streng gelesen, `art` bekannt, Form geschlossen | `vg.form` |
| 2 | `fassung` ist 1 | `vg.fassung_unbekannt` |
| 3 | `kopplung`: Code bekannt, unverbraucht, in der Frist; sonst Gerät gekoppelt und nicht `widerrufen` | `vg.code_ungueltig`, `vg.nicht_gekoppelt`, `vg.widerrufen` |
| 4 | Signatur mit dem Schlüssel aus `schluessel` (`kopplung`) oder dem gekoppelten Gerätschlüssel | `vg.signatur` |
| 5 | `zeit_ms` höchstens 60 000 ms neben der Uhr der Vergabestelle | `vg.zeit` |
| 6 | `folge` größer als die höchste angenommene | `vg.folge` |
| 7 | die Stufen der Art (Abschnitt 6 für `ausgang`: Vergabe dieses Geräts bekannt, Reihenfolge, Widerspruch) | `vg.vergabe_unbekannt`, `vg.geraet_fremd`, `vg.ausgang_reihenfolge`, `vg.ausgang_widerspruch` |

Eine Ablehnung ändert keinen Zustand, auch nicht die höchste `folge`.

## 8. Codes (V)

| Code | Bedeutung |
|---|---|
| `vg.form` | Nachricht zu groß, nicht streng lesbar, Art unbekannt oder Form offen |
| `vg.fassung_unbekannt` | `fassung` nicht 1 |
| `vg.code_ungueltig` | Kopplungscode unbekannt, verbraucht oder abgelaufen |
| `vg.kopplung_abgelehnt` | Mensch hat die Kopplung abgelehnt |
| `vg.kopplung_abgelaufen` | keine Bestätigung binnen 600 s |
| `vg.nicht_gekoppelt` | Gerät nicht gekoppelt |
| `vg.widerrufen` | Kopplung widerrufen |
| `vg.signatur` | Signatur ungültig |
| `vg.zeit` | `zeit_ms` mehr als 60 000 ms neben der Uhr |
| `vg.folge` | `folge` nicht größer als die höchste angenommene |
| `vg.vergabe_unbekannt` | Ausgang zu einer unbekannten Vergabe |
| `vg.geraet_fremd` | Ausgang zu einer Vergabe eines anderen Geräts |
| `vg.ausgang_reihenfolge` | Endausgang vor dem Startausgang |
| `vg.ausgang_widerspruch` | zweiter, abweichender Ausgang derselben Stufe |

## 9. Protokoll (V, Vorschlag an Vertrag 5)

Die Vergabestelle schreibt je Kopplung, Vergabe, Abbruch, angenommenem Ausgang und Widerruf eine Zeile in die Kette nach Vertrag 5,
Quelle `vergabe`. Die Zeile nennt Kennungen, `geraet`, das Pseudonym der Person und den sha256 der Start-Struktur, nie einen Namen,
einen Pfad oder den Inhalt der Start-Struktur (A12, A104). Erst die Zeile mit `sync`, dann Zustand und Antwort, wie die Stelle
(Vertrag 6, Abschnitt 13.1). Die Zeilenarten nimmt das Register von Vertrag 5 auf (OPEN V-4).

## 10. Sichtbare Fälle (Soll)

| Nr | Lage | Soll |
|---|---|---|
| VG-01 | Kopplung mit gültigem Code, Mensch bestätigt frisch | `wartet`, dann `gekoppelt` mit Person und Schlüssel |
| VG-02 | Code ein zweites Mal | `vg.code_ungueltig` |
| VG-03 | Code nach 600 s | `vg.code_ungueltig` |
| VG-04 | Bestätigung mit einer Anmeldung von vor Schritt 2 | keine Kopplung; die Oberfläche verlangt eine frische Anmeldung |
| VG-05 | Mensch lehnt ab | `kopplung_stand` ergibt `vg.kopplung_abgelehnt` |
| VG-06 | `kopplung` mit Signatur eines anderen Schlüssels als `schluessel` | `vg.signatur`, Code nicht verbraucht |
| VG-07 | `abholen` ohne bereite Nachricht | nach höchstens 30 s `leer` |
| VG-08 | `abholen` mit bereiter Vergabe | `nachricht` mit der Vergabe; dieselbe Vergabe beim nächsten Abholen erneut, bis ein Ausgang kommt |
| VG-09 | `abholen` mit gleicher `folge` wie zuvor | `vg.folge` |
| VG-10 | `zeit_ms` 60 001 ms neben der Uhr | `vg.zeit` |
| VG-11 | Ausgang `gestartet`, dann derselbe Ausgang mit neuer `folge` | `angenommen`, dann `bekannt` |
| VG-12 | Ausgang `gestartet` mit `s-1`, dann `gestartet` mit `s-2` | zweiter: `vg.ausgang_widerspruch` |
| VG-13 | Ausgang `beendet` ohne vorherigen Startausgang | `vg.ausgang_reihenfolge` |
| VG-14 | Ausgang zu einer Vergabe eines anderen Geräts | `vg.geraet_fremd` |
| VG-15 | Widerruf bei laufender Vergabe | Abbruch bereit; nach Endausgang `vg.widerrufen` für jede Anfrage |
| VG-16 | Widerruf, Runner antwortet nicht | nach 600 s `widerrufen` |
| VG-17 | Ausstellen einer Vergabe mit `sitzung` in der Start-Struktur | wird nicht ausgestellt |
| VG-18 | Vergabe an ein Gerät einer anderen Person | wird nicht ausgestellt |
| VG-19 | Antwort des Transports mit Erfolg, aber kein Ausgang | Vergabe bleibt ohne Ergebnis |

## 11. Gemessen und hergeleitet

Gemessen ist nichts; es lief kein Programm. Die Zitate sind gegen `development` gelesen. Was darüber hinausgeht, ist hier
festgelegt (V) oder hergeleitet (H).

## 12. OPEN

| Nr | Frage | Empfehlung | Grund | Empfänger |
|---|---|---|---|---|
| V-3 | Vergaben auf Anforderung eines Laufs am Server | in Fassung 1 nicht; später nur mit Bestätigung des Menschen je Vergabe | Ein Agent am Server startete sonst Läufe am Rechner der Person | Betreiber |
| V-4 | Zeilenarten der Quelle `vergabe` in Vertrag 5 | aufnehmen wie Abschnitt 9 | Kette wie bei der Stelle | Inhaber Vertrag 5 |
| V-5 | Weg der Vergabestelle: eigener Endpunkt oder hinter dem Gateway | hinter dem Gateway unter einem eigenen Pfad | eine Tür, ein TLS-Endpunkt | Inhaber Vertrag `gateway` |
| V-6 | Ort und Crate der Vergabestelle | eigenes Crate `vergabe` mit reinem Kern wie die Stelle | prüfbar ohne Netz | Orchestrator |
| V-7 | Indexzeile in `rust/spec/VERTRAEGE.md` | nach dem laufenden Zug ergänzen | Die Datei gehört gerade zum laufenden Zug | Orchestrator |

**Stand 16.12.2026.** V-3, V-5 und V-6 sind nach der Empfehlung entschieden (Entscheid des Orchestrators, 16.12.2026): In Fassung 1
fordert nur ein Mensch eine Vergabe an. Die Vergabestelle liegt unter einem eigenen Pfad hinter derselben Tür wie das Gateway. Sie hat
ein eigenes Crate `vergabe` mit reinem Kern (Abschnitt 13). V-4 und V-7 bleiben offen für ihre Inhaber nach dem laufenden Zug.
Abschnitt 2 sagt dasselbe für V-3 schon („In Fassung 1 fordert nur ein Mensch an“); der Satz gilt jetzt als entschieden.

## 13. Nachtrag 16.12.2026: Kern im Crate `vergabe`

Entscheid des Orchestrators, 16.12.2026 (V-6). Das Crate `rust/crates/vergabe` ist eine Bibliothek ohne Netz, Uhr und Datei. Die Zeit
kommt als Eingabe `jetzt_ms`, der Schlüssel der Vergabestelle bleibt außerhalb (Trait `Signierer`), Zufall für Codes ebenso. Es hat
zwei Teile:

- **`stelle`**, die Vergabestelle: Code anlegen, Anfrage des Runners (Abschnitt 7), Kopplung entscheiden, Vergabe ausstellen,
  Abbruch und Widerruf. Fristen arbeitet der Kern bei jedem Ereignis zuerst ab, wie die Stelle (Vertrag 6, Abschnitt 4, Stufe 1).
- **`empfang`**, die Prüfung einer Nachricht der Vergabestelle im Runner (Vertrag `runner`, Abschnitt 4.2, Stufen 1 bis 9). Sie liegt
  hier, weil die Formen hier liegen; der Runner ruft sie. Ihre Fälle sind `rust/spec/runner/faelle/`.

Abhängigkeiten: `formate` (RFC 8785, sha256), `start` (Stufen 1 bis 13 beim Ausstellen), `serde_json`, `serde`, `base64` und
`ed25519-compact`; alle stehen schon im Graphen des Workspace.

**Festlegungen des Kerns (V).**

1. **Abbruch als erster Ausgang.** `abgebrochen` darf der erste Ausgang einer Vergabe sein; er ist dann zugleich Start- und
   Endausgang, wie `abgelehnt`. Grund: Der Runner meldet `abgebrochen` für eine Vergabe, die er nie gestartet hat (Vertrag `runner`,
   Abschnitt 8). alt (Abschnitt 6): „Ein Endausgang vor dem Startausgang ist `vg.ausgang_reihenfolge`.“ Das gilt jetzt nur noch für
   `beendet`.
2. **Abbruch vor dem Abholen.** Wird eine Vergabe abgebrochen, bevor der Runner sie abgeholt hat, nimmt die Vergabestelle sie aus der
   Reihe und setzt ihr Ende auf `abgebrochen`, ohne eine Nachricht an den Runner. Beim Widerruf gilt dasselbe.
3. **Pfadform.** Beim Ausstellen nennt der Aufrufer die Pfadform des Geräts (`Posix` oder `Windows`, Vertrag 1). Woher sie kommt, legt
   der Bau des Servers fest.
4. **Neue Codes.** `vg.geraet_bekannt` (Kopplung mit einem schon gekoppelten Schlüssel), `vg.person_fremd` (ein Mensch entscheidet
   oder vergibt für ein Gerät einer anderen Person), `vg.anmeldung_alt` (Bestätigung ohne frische Anmeldung), `vg.frist` (Gültigkeit
   einer Vergabe nicht 1 bis 600 000 ms), `vg.kennungen_erschoepft` (Zähler am Ende seiner Form, wie bei der Stelle),
   `vg.bereits_beendet` (Abbruch einer Vergabe mit Endausgang). Beim Ausstellen gibt der Kern einen Fehler der Start-Struktur als
   Code von Vertrag 1 zurück (`start.<code>`).
5. **Ablauf nach Ausstellung.** Eine Vergabe mit `ablauf_ms` nicht größer als `ausgestellt_ms` ist `runner.frist` im Runner.
6. **Protokoll.** Der Kern schreibt in dieser Fassung keine Zeilen; Abschnitt 9 wartet auf V-4.
7. **Nicht übersetzt.** Das Crate steht noch nicht in `rust/Cargo.lock`; Eintrag und Lauf folgen nach dem laufenden Zug. Wegen
   `members = ["crates/*"]` in `rust/Cargo.toml` gehört das Crate dem Workspace schon an: Ein Lauf mit `--locked` scheitert, bis
   `rust/Cargo.lock` die Zeile `vergabe` hat.

## 14. Nachtrag 17.12.2026: Befunde des Sicherheitsreviews des Runners

Entscheid des Orchestrators, 17.12.2026. Der Runner setzt die Befunde H1, M1, M2, N1 und N4 des Sicherheitsreviews um (Vertrag
`runner`, Abschnitt 15). Für diesen Vertrag folgt daraus:

1. **Fingerabdruck (V).** Die Form aus Abschnitt 3.2, Schritt 3, hat im Code genau eine Stelle: `fingerabdruck` im Modul `form` dieses
   Crates. Runner und Oberfläche nehmen sie von dort. Der Fall dazu heißt
   `the_fingerprint_is_the_first_8_bytes_of_the_sha256_in_four_groups`.
2. **Ausgang `abgelehnt` mit `runner.start_unklar` (V).** Der Runner meldet diesen Ausgang, wenn `Starten` den Kern-Dienst erreicht
   hat und unklar ist, ob eine Sitzung läuft. Die Form des Ausgangs bleibt die aus Abschnitt 4.2. Die Vergabestelle nimmt ihn wie
   jedes `abgelehnt` als Start- und Endausgang an. Die Oberfläche zeigt ihn dem Menschen als „Start unklar“ und nicht als „nicht
   gestartet“: Am Arbeitsrechner kann eine Sitzung laufen, die die Vergabestelle nicht mehr abbrechen kann.
3. **Widerruf (V).** Abschnitt 5, Punkt 4, gilt in der Fassung aus Abschnitt 15: Nach einem geprüften `vg.widerrufen` löscht der Runner
   Schlüssel und Kopplung wieder selbst; die Sperre bleibt nur, wenn das Löschen scheitert. alt: „Abschnitt 5, Punkt 4, gilt in der
   Fassung vom 17.12.2026: Der Runner legt eine Sperre an, statt Schlüssel und Kopplung zu löschen.“

**Offen (Vorschlag, bis der Orchestrator entscheidet).** Die Signatur der Antworten baut dieser Nachtrag nicht.

| Nr | Frage | Empfehlung | Grund | Empfänger |
|---|---|---|---|---|
| V-8 | Signierte, an die Anfrage gebundene Antworten der Vergabestelle | Entschieden nach der Empfehlung (Entscheid des Orchestrators, 17.12.2026); gebaut in Abschnitt 15. alt: „Jede Antwort trägt `geraet` und `folge` der Anfrage, auf die sie antwortet, und eine `signatur` mit dem Schlüssel der Vergabestelle über RFC 8785 der Antwort ohne `signatur`, wie bei Vergabe und Abbruch. Mindestens `vg.widerrufen`, `angenommen` und `bekannt` sind so gebunden. Der Runner prüft Signatur, `geraet` und `folge` vor jeder Wirkung. Nach einem signierten `vg.widerrufen` löscht er Schlüssel und Kopplung wieder selbst.“ | Heute kann jeder, der die HTTPS-Antwort schreibt (ein TLS-Proxy mit eigener CA, ein kompromittiertes Gateway vor der Vergabestelle, eine falsch ausgestellte CA), ein Gerät sperren und mit `{"ok": true}` Ausgänge aus der Warteschlange des Runners streichen. Ein Start wird dadurch nicht möglich; betroffen sind Verfügbarkeit und Vollständigkeit der Ausgänge. | Orchestrator |
| V-9 | Eigenes Wort für einen unklaren Start | ein `ergebnis` `unklar` als Startausgang ohne Endausgang, falls die Zuordnung aus Vertrag `runner`, OPEN R-11, ausbleibt | `abgelehnt` beendet die Vergabe an der Vergabestelle, obwohl eine Sitzung laufen kann; das sagt nur der Code, nicht das Wort. | Orchestrator |

## 15. Nachtrag 17.12.2026: Signierte, gebundene Antworten der Vergabestelle (V-8)

Entscheid des Orchestrators, 17.12.2026 (OPEN V-8 aus Abschnitt 14): Jede Antwort der Vergabestelle trägt `geraet` und `folge` der
Anfrage und eine Signatur mit dem Schlüssel der Vergabestelle. Der Runner verwirft unsignierte oder fremd gebundene Antworten (fail
closed). Danach darf `vg.widerrufen` Gerätschlüssel und Kopplung wieder löschen. Dieser Nachtrag legt Form, Umfang und Prüfung fest;
der Vertrag `runner` legt in Abschnitt 16 fest, was der Runner mit dem Ergebnis tut.

1. **Form (V).** Eine gebundene Antwort ist die Antwort aus Abschnitt 4.1 mit drei weiteren Feldern:
   - `geraet` ist das Feld `geraet` der Anfrage. Bei `kopplung` ist es der sha256 des Schlüssels aus `schluessel`, in der Form von
     Abschnitt 4.1.
   - `folge` ist das Feld `folge` der Anfrage, auf die sie antwortet.
   - `signatur` ist Ed25519 nach RFC 8032 mit dem Schlüssel der Vergabestelle über die Bytes in RFC 8785 der Antwort ohne den
     Schlüssel `signatur`, als base64 mit Auffüllung (88 Zeichen). Das ist dieselbe Regel wie bei Vergabe und Abbruch (Abschnitt 4.1)
     und derselbe Schlüssel, den der Runner mit `gekoppelt` erhält (Abschnitt 3.2, Schritt 5).

   Beispiel: `{"ok": false, "code": "vg.widerrufen", "grund": "<fester ASCII-Text>", "geraet": "<64 Hex>", "folge": 42, "signatur":
   "<88 Zeichen>"}`. Eine Nachricht in der Antwort auf `abholen` behält ihre eigene Signatur, und die Signatur der Antwort umfasst sie
   mit. Im Code bindet `antwort_binden` im Modul `form` des Crates `vergabe`; geprüft wird mit `antwort_pruefen` und `antwort_gilt`
   im selben Modul.
2. **Wann die Vergabestelle bindet (V).** Sie bindet und signiert jede Antwort, auch jede Ablehnung, wenn die Anfrage Stufe 1 besteht
   und ihre Signatur mit dem Schlüssel ihres Geräts gilt. Dieser Schlüssel ist bei `kopplung` der aus `schluessel`, bei
   `kopplung_stand` der des wartenden Vorgangs und bei `abholen` und `ausgang` der gekoppelte Gerätschlüssel, auch nach einem
   Widerruf. Jede andere Antwort geht ohne die drei Felder hinaus: eine Ablehnung der Stufe 1, `vg.nicht_gekoppelt` für ein
   unbekanntes Gerät und jede Antwort auf eine Anfrage, deren Signatur nicht gilt. Grund: Sonst bekäme jeder, der Anfragen mit
   erfundener Signatur sendet, eine signierte Antwort für ein fremdes Gerät mit einer künftigen `folge`, etwa ein `vg.signatur`, das
   der Runner früher als Grund zum Streichen eines Ausgangs nahm. Die Prüfreihenfolge aus Abschnitt 7 und die Codes aus Abschnitt 8
   bleiben unverändert.
3. **Was der Runner prüft (V).** Vor jeder Wirkung prüft der Runner jede Antwort auf `abholen` und `ausgang`, in dieser Reihenfolge:
   1. Die Antwort ist streng lesbar und hat `ok` als Wahrheitswert. Sonst gilt sie wie bisher als Fehler des Netzes.
   2. Sie hat `signatur`.
   3. Die Signatur gilt mit dem Schlüssel der Vergabestelle aus der Kopplung.
   4. `geraet` ist das Gerät des Runners.
   5. `folge` ist die `folge` seiner Anfrage. Eine alte Antwort, die die Vergabestelle für eine frühere Anfrage signiert hat,
      scheitert hier.

   Das gilt für `leer`, `nachricht`, `angenommen`, `bekannt`, `vg.widerrufen` und jede andere Ablehnung. Eine Antwort, die Stufe 2 bis
   5 nicht besteht, wirkt nicht: Sie startet nichts, streicht keinen Ausgang, legt keine Sperre an und löscht nichts. Der Runner
   meldet sie mit dem festen Code `runner.antwort` (Vertrag `runner`, Abschnitt 16).
4. **Ausgenommen: die Antworten der Kopplung vor `gekoppelt` (V).** Die Antwort auf `kopplung` und die Antworten `wartet`,
   `vg.kopplung_abgelehnt`, `vg.kopplung_abgelaufen` und `vg.code_ungueltig` prüft der Runner nicht. Die Vergabestelle bindet und
   signiert sie trotzdem nach Punkt 2. Grund: Vor `gekoppelt` kennt der Runner den Schlüssel der Vergabestelle noch nicht. Diese
   Antworten legen nichts im Zustandsordner ab und streichen keinen Ausgang, denn der Runner schreibt Kopplung und Schlüssel erst nach
   `gekoppelt` (Vertrag `runner`, Abschnitt 15, Punkt 5). Eine gefälschte Antwort kann nur einen Versuch der Kopplung scheitern
   lassen; der Mensch sieht das und beginnt mit einem neuen Code. Die Antwort `gekoppelt` prüft der Runner: Zuerst muss ihr Schlüssel
   zum zweiten Teil des Codes passen (`runner.server_schluessel` sonst), danach muss sie mit genau diesem Schlüssel signiert und an
   Gerät und `folge` gebunden sein (`runner.antwort` sonst).
5. **Widerruf (V).** Nach einem `vg.widerrufen`, das Punkt 3 besteht, legt der Runner zuerst die Sperre an und löscht dann
   Gerätschlüssel, Kopplung, `vergaben.jsonl` und zuletzt die Sperre. Scheitert das Löschen, bleibt die Sperre als Weg, bis die
   Person `wb-runner entkoppeln` aufruft. Abschnitt 5, Punkt 4, gilt in dieser Fassung.
6. **Fälle der Vergabestelle (V).** In `rust/crates/vergabe/tests/stelle.rs`:
   `every_answer_to_the_device_is_bound_to_its_request_and_signed` (`leer`, `nachricht`, `angenommen`, `bekannt`, eine Ablehnung der
   Stufe 7 und `vg.folge` mit der `folge` seiner eigenen Anfrage),
   `an_answer_is_signed_only_for_a_request_with_a_valid_signature_of_its_device` (Stufe 1, fremde Signatur, unbekanntes Gerät,
   Widerruf mit fremder und mit eigener Signatur) und `the_answers_of_the_coupling_are_bound_to_the_key_of_the_request`. Die Form
   prüft `an_answer_counts_only_signed_by_the_assignment_point_and_bound_to_its_request` im Modul `form`. Die Fälle des Runners
   nennt Vertrag `runner`, Abschnitt 16.
