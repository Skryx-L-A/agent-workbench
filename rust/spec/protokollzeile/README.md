# Vertrag 5: Protokollzeile „Ausgabe gesperrt“ und Prüfbefehl der Kette

Stand 20.11.2026. Teil des Durchstichs (Meilensteinplanung, Abschnitt 5.4, Punkt 5) und Baustein Formate.
Der Abschnitt 5 (Monate, Anker, Wechsel, allgemeines Anhängen, Prüfen eines Ordners) gehört seit dem 20.11.2026 dazu.
Anforderungen: A102 (Hashkette, eine geänderte Zeile macht die Prüfung rot), A104 (kein Pfad, Titel oder Name in der Zeile), A12 (Personenbezug nur als Pseudonym).
Der Vertrag legt Bytes und Rückgaben fest, bevor Code entsteht. Die sichtbaren Fälle stehen in `faelle/`; verdeckte Fälle und der Mutationslauf folgen mit dem Bau.

Grundlage ist das Kettenformat in `the previous implementation` (`x-kettenformat`) und `rust/spec/VERTRAEGE.md`.
Dieser Vertrag ändert daran nichts. Er schreibt nur Fassung 2 und legt eine Zeilenart fest.

## 1. Die Zeile

Eine Zeile entsteht, wenn die Wissenssuche für die Route einer Sitzung Treffer sperrt.
Eine Zeile steht je Antwort und je Gruppe aus Klasse, Kunde und Grund; `anzahl` zählt die gesperrten Einheiten dieser Gruppe.

```
{"aktionsname":"ausgabe.gesperrt","anzahl":1,"ergebnis":"gesperrt","fassung":2,"grund":"kundendaten-an-cloud","klasse":"kundendaten","kunde":"k-beispiel","route":"cloud-beispiel","sitzung":"s-beispiel","vorher":"<64 hex>","zeit":"2026-11-20T13:00:00.000Z"}
```

| Feld | Wert |
|---|---|
| `aktionsname` | genau `ausgabe.gesperrt` |
| `anzahl` | Ganzzahl von 1 bis 4294967295 |
| `ergebnis` | genau `gesperrt` |
| `fassung` | genau `2` |
| `grund` | Code, mit dem `darf` gesperrt hat (Vertrag 3, etwa `kundendaten-an-cloud`) |
| `klasse` | wirksame Klasse der gesperrten Einheiten, mit der `darf` entschieden hat; `null` beim Grund `einheit-ohne-klasse` |
| `kunde` | Schlüssel des Kunden oder `null`, wenn die Einheiten keinem Kunden gehören |
| `route` | Schlüssel der Route der Sitzung |
| `sitzung` | Kennung der Sitzung aus dem Start |
| `vorher` | sha256 hex klein über die Rohbytes der vorigen Zeile ohne Zeilenende; die erste Zeile einer Kette trägt 64 Nullen |
| `zeit` | UTC mit Millisekunden und `Z`, Muster `^[0-9]{4}-(0[1-9]|1[0-2])-(0[1-9]|[12][0-9]|3[01])T([01][0-9]|2[0-3]):[0-5][0-9]:[0-5][0-9]\.[0-9]{3}Z$` |

- **Geschlossene Form.** Genau diese elf Felder, kein weiteres. Die Zeile nennt keinen Pfad, keinen Titel, keinen Anfragetext, keine Meldung von `darf` und keinen Personennamen (A104, A12).
- **Schlüssel.** `grund`, `klasse`, `kunde`, `route` und `sitzung` sind Schlüssel oder Codes, nie Anzeigenamen. Jeder folgt `^[a-z0-9][a-z0-9._-]{0,63}$`; nur `klasse` und `kunde` dürfen `null` sein.
  `klasse`, `kunde` und `route` kommen aus der Einstellungsdatei (Vertrag 2), `sitzung` aus der Start-Struktur (Vertrag 1), `grund` aus der Antwort von `darf` (Vertrag 3).
- **Bytes.** RFC 8785 (Fassung 2), UTF-8, eine Zeile je Glied, Zeilenende LF; das LF gehört nicht zur Zeile. Weil alle Werte dem Schlüsselmuster folgen oder Zahlen sind, braucht die Zeile kein Escape.
- **Datei.** `<quelle>-<JJJJ-MM>.jsonl`, für die Suche `brain-<JJJJ-MM>.jsonl`; den Monat bestimmt `zeit`. Je Quelle gibt es genau eine Kette.
  Mehrere Prozesse derselben Quelle (ein Such-Prozess je Sitzung) schreiben in dieselbe Datei; die Bibliothek ordnet sie mit einer exklusiven Sperre (Abschnitt 2).
- **Zeit.** Der Aufrufer übergibt die Zeit in Millisekunden seit 1970. Weder Schreiber noch Prüfer lesen dafür die Uhr; kein Fall hängt vom Ausführungstag ab.

## 2. Bibliothek (Crate `formate`, Modul `kette`)

| Funktion | Ergebnis | Fehler |
|---|---|---|
| `kanonisch(&Value) -> Result<String>` | Bytes nach RFC 8785 (Schlüssel nach UTF-16-Codeeinheiten, Zahlen wie ECMAScript `Number.prototype.toString`) | `nicht_endlich` für eine Zahl, die kein endlicher Double ist |
| `zeit_text(ms: i64) -> Result<String>` | `JJJJ-MM-TTThh:mm:ss.mmmZ` | `zeit_ungueltig` außerhalb von 1970-01-01 bis 9999-12-31 |
| `abschnitt(quelle, ms) -> Result<String>` | `<quelle>-<JJJJ-MM>.jsonl` | `feld_ungueltig:quelle`, wenn `quelle` nicht `gateway`, `stelle`, `brain`, `halter`, `ordnermarke`, `vorgabe`, `anker` oder `ausrollen` (`vorgabe` seit 04.12.2026, Abschnitt 6.10; `anker` und `ausrollen` seit 08.12.2026, Abschnitt 6.11; `kosten` seit 16.12.2026, Abschnitt 6.13; `admin` seit 18.12.2026, Abschnitt 6.16; `sitzung` seit 21.12.2026, Abschnitt 6.19; alt: ohne `sitzung`, davor ohne `anker` und `ausrollen`, davor ohne `vorgabe`) ist; `zeit_ungueltig` |
| `zeile_gesperrt(&Gesperrt, vorher) -> Result<String>` | die Zeile ohne LF | `feld_ungueltig:<feld>` für den ersten falschen Wert in der Reihenfolge `route`, `klasse`, `kunde`, `sitzung`, `grund`, `anzahl`, `vorher`; danach `zeit_ungueltig` |
| `anhaengen_gesperrt(datei, &Gesperrt) -> Result<String>` | hängt Zeile und LF an und gibt den sha256 der Zeile zurück | wie `zeile_gesperrt`; `letzte_zeile_unvollstaendig`; `ein_ausgabe` |

`Gesperrt` hat die Felder `zeit_ms: i64`, `route`, `sitzung`, `grund` (je `String`), `klasse` und `kunde` (je `Option<String>`) und `anzahl: u32`.

`anhaengen_gesperrt` prüft zuerst die Felder. Dann öffnet sie die Datei zum Lesen und Anhängen (eine neue Datei entsteht unter Unix mit den Rechten 0600)
und nimmt eine exklusive Sperre auf genau diesen Handle (`std::fs::File::lock`, seit Rust 1.89: `flock` unter Unix, `LockFileEx` unter Windows; ohne `unsafe` und ohne neue Abhängigkeit).
Erst unter der Sperre liest sie die letzte Zeile. Ist die Datei leer, ist `vorher` die Kette aus 64 Nullen; sonst der sha256 der Rohbytes der letzten Zeile.
Endet eine nicht leere Datei nicht auf LF, schreibt die Funktion nichts und meldet `letzte_zeile_unvollstaendig` (fail closed).
Zeile und LF gehen in einem Schreibaufruf an die Datei, danach `sync_data`; dann gibt sie die Sperre frei.
Bei jedem Fehler bleibt die Datei Byte für Byte unverändert, und der Fehler geht an den Aufrufer (die Suche antwortet dann ohne Treffer).
Scheitert der Schreibaufruf selbst, setzt die Funktion die Datei auf die Länge davor zurück (so weit das Betriebssystem es zulässt). Die Länge der letzten Zeile begrenzt der Schreiber nicht; das tut der Prüfer.
`abschnitt` prüft erst `quelle`, dann die Zeit, wie `zeile_gesperrt` erst die Felder.

Ein Fehler ist ein Wert mit einem festen Code (die Texte oben). Die Fälle prüfen den Code, keinen Satz.

## 3. Prüfbefehl

```
kette pruefe [--vorher <64 hex>] [--letzte <64 hex>] <datei>...
```

Der Befehl prüft die Dateien in der angegebenen Reihenfolge als eine Kette. `--vorher` ist der erwartete Wert `vorher` der ersten Zeile (Vorgabe: 64 Nullen).
`--letzte` ist der erwartete sha256 der letzten Zeile, etwa aus einem Anker; ohne die Option bleibt eine geänderte LETZTE Zeile unentdeckt, weil ihr keine Zeile mehr folgt.
Der Befehl ändert keine Datei und liest keine Uhr.

**Ausgabe.** Genau eine Zeile auf stdout in RFC 8785, dann LF:

```
{"bruch":null,"letzte":"<64 hex>","ok":true,"zeilen":3}
{"bruch":{"datei":"brain-2026-11.jsonl","grund":"kette_gebrochen","zeile":3},"letzte":null,"ok":false,"zeilen":2}
```

- `zeilen` zählt die Zeilen, die vor dem Bruch geprüft und gut waren, über alle Dateien.
- `letzte` ist bei `ok` der sha256 der letzten Zeile, bei null Zeilen `null`; bei einem Bruch `null`.
- `datei` ist nur der Dateiname, ohne Ordner. `zeile` zählt ab 1 innerhalb der Datei; `null` bei `datei_nicht_lesbar` und bei `letzte_falsch` ohne Zeilen.
- `letzte_falsch` nennt Datei und Nummer der letzten guten Zeile; ohne Zeilen die zuletzt genannte Datei und `zeile` `null`.
- Die Prüfung endet beim ersten Bruch.

**Exit.** 0 die Kette ist ganz; 1 ein Bruch; 64 Aufruffehler (kein Unterbefehl, unbekannter Unterbefehl oder Schalter, keine Datei, Wert von `--vorher` oder `--letzte` nicht 64 hex klein, Schalter ohne Wert, ein Schalter doppelt). Bei 64 bleibt stdout leer.
Ein Argument, das mit `--` beginnt, ist ein Schalter; jedes andere ist eine Datei, auch `-x`.

**Prüfschritte je Zeile, in dieser Reihenfolge.** Der erste zutreffende Schritt nennt den Grund.

| Schritt | Grund |
|---|---|
| Datei fehlt oder ist nicht lesbar | `datei_nicht_lesbar` |
| die letzte Zeile einer nicht leeren Datei endet nicht auf LF | `letzte_zeile_unvollstaendig` |
| Zeile leer, länger als 4194304 Bytes, kein UTF-8 (ein BOM zählt als Zeichen), kein JSON-Objekt, oder sie enthält ein einsames Surrogat | `zeile_unlesbar` |
| `fassung` ist da, aber nicht die Zahl 2 (`2.0` besteht diesen Schritt und scheitert an `nicht_kanonisch`) | `form_falsch` |
| `fassung` fehlt, und der Dateiname gehört nicht zu `gateway-<JJJJ-MM>.jsonl` (Fassung 1g) oder `audit.jsonl`, `audit.<JJJJ-MM>[.<N>].jsonl` (Fassung 1s); `MM` ist 01 bis 12, `N` mindestens eine Ziffer, wie die Muster in `x-kettenformat` | `fassung_fehlt` |
| die Zeile trägt `kettenbruch` (Text) | `angekuendigt:<Text>`; ist `kettenbruch` kein Text, `form_falsch` |
| `vorher` fehlt | `vorher_fehlt` |
| `vorher` ist nicht der sha256 der vorigen Zeile (bei der ersten Zeile: der Wert von `--vorher`) | `kette_gebrochen` |
| Fassung 2: die Bytes sind nicht `kanonisch` des gelesenen Werts | `nicht_kanonisch` |
| Fassung 2: `zeit` folgt nicht dem Muster, oder `aktionsname` oder `ergebnis` ist kein Text | `form_falsch` |
| `aktionsname` ist `ausgabe.gesperrt`: Fassung nicht 2, oder die Zeile weicht von der geschlossenen Form in Abschnitt 1 ab | `form_falsch` |
| `aktionsname` ist eine Zeilenart aus Abschnitt 6: Fassung nicht 2, oder die Zeile weicht von deren geschlossener Form ab | `form_falsch` |
| Fassung 2: `aktionsname` steht nicht im Register (unten) | `form_falsch` |
| nach der letzten Zeile: `--letzte` ist gesetzt und nicht der sha256 der letzten Zeile | `letzte_falsch` |

Zeilen der Fassungen 1g und 1s prüft der Befehl nur als Kettenglieder (Lesbarkeit, `kettenbruch`, `vorher`); er kanonisiert sie nicht neu.
**Register der Zeilenarten der Fassung 2.** Dieser Vertrag ist das Register (Entscheid des Betreibers, 23.11.2026). Eine Zeile der Fassung 2, deren `aktionsname` hier nicht steht, ist `form_falsch`; der
Prüfer ist für die Fassung 2 fail closed. So scheitert auch ein Tippfehler in einem bekannten Namen,
etwa `mcp.schreibaufrufe` mit einem Feld `vorschau`. Für die Fassungen 1g und 1s gilt kein Register:
Sie bleiben Kettenglieder, wie der Absatz darüber sagt.
**Eine neue Zeilenart steht zuerst in diesem Vertrag und erst danach im Code.** Wer eine Art schreibt,
die hier fehlt, bekommt `form_falsch`.

| Gruppe | Arten |
|---|---|
| geschlossene Form, hier geprüft | `hersteller.zugang`, `hersteller.zugriff` und `pflicht.aenderung` (6.18, seit 21.12.2026; alt: in der Gruppe „in anderen Verträgen festgelegt“), `ausgabe.gesperrt` (Abschnitt 1), `kanal.abgewiesen` (6.1), `probelauf.zaehlung` (6.2), `person.geloescht` und `person.auskunft` (6.3), `ordnermarke.geloest` und `ordnermarke.gesenkt` (6.4), `suche.rueckfall` (6.5), `modellweg.aufruf` (6.7), `mcp.schreibaufruf`, `sitzung.gestartet`, `sitzung.abgelehnt` und `vorgang.abgelehnt` (6.8; `aufrufer` mit den Arten der Fassung 2 seit 16.12.2026), `lauf.harness` (6.9, seit 03.12.2026; alt: angemeldet), `regel.geaendert` und `regel.abgelehnt` (6.6, seit 03.12.2026; alt: angemeldet), `kern.bestaetigt`, `kern.ausgerollt` und `kern.abgelehnt` (6.11, seit 08.12.2026; alt: nicht im Register), `entwurf.abgenommen` (6.12, seit 08.12.2026), `braind.zugriff` (6.15, seit 16.12.2026), `uebergang` (6.17, seit 21.12.2026), `sitzung.gefaltet` (6.19, seit 21.12.2026; alt: nicht im Register) |
| angemeldet, Form noch nicht geprüft | `vorgabe.geladen` und `vorgabe.abgelehnt` (6.10, seit 04.12.2026), `kosten.budget_ueberschritten` (6.13, seit 16.12.2026), `admin.notfall` (6.16, seit 18.12.2026); alt: „`vorgabe.geladen` und `vorgabe.abgelehnt` (6.10, seit 04.12.2026); alt: „keine (seit 03.12.2026; alt: `regel.geaendert` und `regel.abgelehnt`)““ |
| in anderen Verträgen festgelegt, Form hier nicht geprüft | `protokoll.einsicht`, `vorgang.gedrosselt` (Vertrag 6 Fassung 2), `modell.aufruf` und `sitzung.abgemeldet` (Vertrag 7, Gateway), `fall.freitext` (Vertrag 9, Personenbezug), `mcp.schein_abgelehnt` und `halter.leck_gesperrt` (Vertrag Halter; `halter.leck_gesperrt` Nachtrag 25.11.2026, Treffer der Leck-Sperre; `halter.pfad_verboten` Nachtrag 25.11.2026, abgelehnter Pfad außerhalb der Regeln; `halter.anmeldung_uebergeben` Nachtrag 01.12.2026, Übergabe einer Anmeldung an den Halter unter Windows, Entscheid des Orchestrators), `wissen.geschrieben` und `wissen.schreiben.abgelehnt` (Vertrag Schreibtor), `klasse.erlaubt` und `lauf.melden` (Audit-Arten der Hülle im Übergang 1s nach 2, `the previous implementation`); `rueckspiel.uebernommen`, `rueckspiel.abgelehnt` und `sicherung.quarantaene` (Vertrag `sicherung`, Abschnitte 10.3 und 20; Entscheid des Orchestrators, 17.12.2026; alt: ohne diese drei Arten) |

Die zweite Gruppe enthält seit dem 04.12.2026 die beiden Arten aus 6.10 (alt: „Die zweite Gruppe ist leer.“). Eine neue Art steht dort, bis ihr Schreiber gebaut ist; bis dahin prüfte
der Befehl ihre Zeilen nur als Kettenglieder. Die dritte Gruppe prüft dieser Vertrag nicht auf ihre Form: Ihre Form
steht im genannten Vertrag, und dieser Prüfer weiß nur, dass die Art existiert.
Die Audit-Arten der Hülle sind in der Fassung 1s eine offene Menge aus Vorgang und Ergebnis
(`the previous implementation`). Für die Fassung 2 stehen hier nur die zwei Arten, die der
Übergangsvektor wirklich schreibt; die übrigen kommen mit dem Umstieg der Audit-Kette auf die
Fassung 2 hinzu (Abschnitt 7).

Doppelte Schlüssel in einer Zeile der Fassung 2 ergeben `nicht_kanonisch`, weil `kanonisch` den Schlüssel nur einmal schreibt.
JSON-Zahlen werden als Double gelesen, mit derselben Rundung wie JavaScript (in Rust: `serde_json` mit `float_roundtrip`).

## 4. Sichtbare Fälle

`faelle/` entsteht mit `node rust/spec/protokollzeile/bau-faelle.mjs` (Mac oder Linux-Baurechner, leicht, ohne Abhängigkeit). Das Skript nimmt die Bytes aus `the previous implementation` und `node:crypto`
und die vorhandenen Vektoren aus `the previous implementation`. Für jeden Prüffall rechnet ein kleiner eigener Prüfer im Skript das Ergebnis nach; weicht es von der Absicht im Fall ab, bricht das Skript ab.
Bei gleichem Stand ist die Ausgabe Byte für Byte gleich.

| Datei | Inhalt |
|---|---|
| `faelle/kanonisch.json` | Eingabetext und erwartete Bytes; aus `jcs-vektoren.json` (Feld `rfc8785`) und `fassung-vektoren.json` (Feld `fassung2`) |
| `faelle/zeile.json` | Felder, `vorher` und erwartete Zeile samt sha256, oder der erwartete Fehlercode; dazu `zeit_text` und `abschnitt` |
| `faelle/anhaengen.json` | Folgen von Aufrufen von `anhaengen_gesperrt` auf einen Ordner mit Anfangsinhalt; erwartet je Aufruf Rückgabe oder Fehlercode und am Ende der Inhalt der Datei. Dazu der Fall `zwei_schreiber`: zwei Schreiber mit je eigenem Handle (zwei Prozesse oder zwei Threads mit eigenem `open`) hängen gleichzeitig je 50 Zeilen an; danach ist `kette pruefe` grün mit `zeilen` 100 |
| `faelle/pruefe.json` | Dateien (Name und Inhalt als Text oder `inhalt_b64`; `fehlt` für eine fehlende Datei), der Aufruf und erwartet: Exit und stdout. Im Aufruf steht `@<name>` für den Pfad der Datei in einem eigenen Wegwerfordner |
| `faelle/ankerzeilen.json` | Die drei Zeilen des Freigabe-Ankers (Abschnitt 6.11): `zeile` (Quelle, Felder und erwartete Zeile samt sha256 oder Fehlercode), `pruefe` (wie `pruefe.json`) und `anhaengen` (wie `monate.json`, Quellen `anker` und `ausrollen`) |

Die Prüffälle decken ab: eine Kette aus drei gesperrt-Zeilen (grün); eine von Hand geänderte Klasse in Zeile 2 (rot in Zeile 3, `kette_gebrochen`); ein eingefügtes Leerzeichen
(`nicht_kanonisch`); eine gelöschte Zeile; ein zusätzliches Feld `titel` (`form_falsch`); die geänderte letzte Zeile ohne und mit `--letzte`; die fehlende Zeilenende-Markierung;
eine Zeile ohne `fassung` in `brain-…`; die Kette `k1` aus `kette-vektoren.jsonl` (Fassung 1g, grün bis zum angekündigten Bruch); die gemischten Ketten 1g → 2 und 1s → 2;
doppelte Schlüssel; kein UTF-8; Aufruffehler.

## 5. Monate, Anker und Wechsel

Stand 20.11.2026. Dieser Abschnitt erweitert Vertrag 5. Er ändert Abschnitt 1 bis 4 nicht; `anhaengen_gesperrt(datei, …)`, `kette pruefe` und die Fälle dazu bleiben wie sie sind.
Grundlage ist `x-kettenformat` (`kette.abschnitt.2` und `kette.anker.2`, Fassung 2) in `the previous implementation`.

### 5.1 Dateien einer Quelle

Ein Ordner enthält je Quelle die Monatsdateien `<quelle>-<JJJJ-MM>.jsonl` (`MM` 01 bis 12) und die Ankerdatei `<quelle>.anker.jsonl`. Jede andere Datei gehört nicht zur Quelle und zählt nicht
(`brain-2026-11.jsonl.bak`, `stelle-2026-11.jsonl` bei der Quelle `brain`, `brain.jsonl`). Je Quelle gibt es genau eine Kette; die Monatsdateien in aufsteigender Namensfolge sind ihre Glieder.
Ein Monat ohne Zeile hat weder Datei noch Anker (stiller Monat); die Kette läuft über ihn mit `vorher` weiter.

### 5.2 Die Ankerzeile

Beim Wechsel schreibt der Schreiber eine Zeile an `<quelle>.anker.jsonl`: RFC 8785, ein LF, genau diese sieben Felder.

```
{"abschnitt":"brain-2026-11.jsonl","bis":1795180801,"fassung":2,"letzte":"<64 hex>","monat":"2026-11","von":1795179600,"vorher_erste":"<64 hex>"}
```

| Feld | Wert |
|---|---|
| `abschnitt` | Dateiname des geschlossenen Monats, ohne Ordner |
| `monat` | `JJJJ-MM` aus dem Dateinamen |
| `von`, `bis` | `zeit` der ersten und der letzten Zeile in Sekunden seit 1970: die Millisekunden des Textes (Muster aus Abschnitt 1, gültiges Datum ab 1970-01-01) durch 1000 als Double, geschrieben wie jede Zahl nach RFC 8785. `null`, wenn `zeit` kein Text dieses Musters, kein gültiges Datum oder vor 1970 ist oder die Zeile unlesbar ist (länger als 4194304 Bytes, kein JSON-Objekt) |
| `vorher_erste` | das Feld `vorher` der ersten Zeile; `null`, wenn es kein Text ist oder die Zeile unlesbar ist |
| `letzte` | sha256 hex klein über die Rohbytes der letzten Zeile ohne LF |
| `fassung` | genau `2` |

Die Ankerdatei hat die Rechte 0600 (Unix, neue Datei) und wird nur angehängt. Der Prüfer liest auch Ankerzeilen ohne `fassung` (Form 1g des alten Gateways in `gateway.anker.jsonl`, Abschnitt 5.4).

### 5.3 Schreiben über Monate

| Funktion | Ergebnis |
|---|---|
| `anhaengen_gesperrt_in(ordner, quelle, &Gesperrt) -> Result<String>` | wie `anhaengen_gesperrt`, die Datei folgt aus `zeit_ms` und `quelle` (`abschnitt`); gibt den sha256 der Zeile zurück |
| `anhaengen_zeile(ordner, quelle, zeit_ms, &Value) -> Result<String>` | hängt ein geschlossenes JSON-Objekt einer Zeilenart an: der Schreiber setzt `fassung` (2), `vorher` und `zeit` (aus `zeit_ms`), schreibt kanonisch; gibt den sha256 der Zeile zurück. `anhaengen_gesperrt_in` baut das Objekt aus `Gesperrt` und ruft dieselbe Schreibstrecke |
| `anhaengen_zeilen(ordner, quelle, vorher_erwartet, &[String]) -> Result<String>` | hängt schon fertig verkettete Zeilen (je eine Zeile ohne LF, Fassung 2) in einem Schreibaufruf unter einer Sperre an; `vorher_erwartet` ist der sha256, den der Aufrufer als letzte Zeile der Kette erwartet; gibt den sha256 der letzten angehängten Zeile zurück |

**Prüfung vor jedem Zugriff auf Dateien** (der erste Fehler zählt, in dieser Reihenfolge; danach ist nichts geschrieben und nichts angelegt):

- `anhaengen_gesperrt_in`: die Felder von `Gesperrt` wie bei `zeile_gesperrt` (`route`, `klasse`, `kunde`, `sitzung`, `grund`, `anzahl`), dann `feld_ungueltig:quelle`, dann `zeit_ungueltig`.
- `anhaengen_zeile`: `feld_ungueltig:zeile`, wenn der Wert kein Objekt ist; `feld_ungueltig:aktionsname` und `feld_ungueltig:ergebnis`, wenn das Feld kein Text ist (Fassung 2 verlangt beide); `feld_ungueltig:fassung`, `…:vorher`, `…:zeit`, wenn das Objekt das Feld schon trägt (in dieser Reihenfolge); dann `feld_ungueltig:quelle`, dann `zeit_ungueltig`;
  danach baut die Funktion die Zeile mit 64 Nullen als `vorher`: ist `aktionsname` `ausgabe.gesperrt` (Abschnitt 1), `kanal.abgewiesen`, `ordnermarke.geloest` oder `ordnermarke.gesenkt` (Abschnitt 6) und weicht die Zeile von der geschlossenen Form ab, oder ist sie länger als 4194304 Bytes, gilt `feld_ungueltig:zeile`.
- `anhaengen_zeilen`: `feld_ungueltig:zeilen`, wenn die Liste leer ist; `feld_ungueltig:vorher`, wenn `vorher_erwartet` nicht 64 hex klein ist; `feld_ungueltig:quelle`; dann jede Zeile in der Reihenfolge der Liste nach den Prüfschritten aus Abschnitt 3 (so, als stünde sie in `brain-<Monat>.jsonl`; `vorher` der ersten Zeile ist `vorher_erwartet`, `vorher` jeder weiteren der sha256 der vorigen):
  der erste Fehler heißt `zeile_ungueltig:<Grund aus Abschnitt 3>`, etwa `zeile_ungueltig:kette_gebrochen`, `…:nicht_kanonisch`, `…:form_falsch`, `…:fassung_fehlt`, `…:zeile_unlesbar`. Eine Zeile ohne `fassung` ist so immer `fassung_fehlt`.
  Dann den Monat jeder Zeile aus ihrem `zeit` (Millisekunden außerhalb von 1970-01-01 bis 9999-12-31: `zeit_ungueltig`); liegen die Zeilen nicht alle im selben Monat: `feld_ungueltig:zeit`.

**Dann** öffnet der Schreiber `<quelle>.anker.jsonl` zum Lesen und Anhängen (fehlt sie, entsteht sie leer mit 0600) und nimmt eine exklusive Sperre auf diesen Handle (`std::fs::File::lock`). Diese Datei ist die Sperre der Quelle:
Monatsdateien und Anker werden nur unter ihr geschrieben, also deckt sie auch den Wechsel. Ein Fehler lässt die Monatsdateien und den Inhalt der Ankerdatei unverändert; eine leere Ankerdatei kann neu entstehen. Wer `anhaengen_gesperrt(datei, …)` auf eine Monatsdatei richtet, sperrt nur diese Datei und nicht die Quelle; beide Wege nie mischen.
Unter der Sperre, in dieser Reihenfolge; der erste Fehler zählt, `M` ist der Monatsname der Zeit:

1. Die Ankerdatei lesen. Endet sie nicht auf LF: `letzte_zeile_unvollstaendig`. Ist eine Zeile kein JSON-Objekt mit Text `abschnitt`: `anker_falsch`.
2. Die Monatsdateien der Quelle auflisten.
3. **Zeit rückwärts.** Gibt es eine Monatsdatei mit größerem Namen als `M`, oder einen Anker mit `abschnitt` `M`: `zeit_rueckwaerts`. `M` ist dann geschlossen. Innerhalb des laufenden Monats darf die Zeit zurückgehen.
4. `P` ist die größte nicht leere Monatsdatei mit kleinerem Namen als `M` (keine, wenn es keine gibt).
5. **`M` besteht schon und ist nicht leer**: Gibt es `P` und hat `P` keinen Anker, hat jemand die Datei des neuen Monats angelegt, ohne dass der Vormonat geschlossen ist: `abschnitt_vorhanden` (fail closed). Sonst setzt der Schreiber `M` fort; `vorher` ist der sha256 der letzten Zeile von `M` (`letzte_zeile_unvollstaendig`, wenn sie nicht auf LF endet).
6. **`M` fehlt oder ist leer (Wechsel).** Gibt es kein `P`, ist `vorher` 64 Nullen. Sonst: endet `P` nicht auf LF, `letzte_zeile_unvollstaendig`; `vorher` ist der sha256 der letzten Zeile von `P`; gibt es zwei Anker für `P`, oder einen, dessen `letzte` nicht dieser sha256 ist: `anker_falsch`.
7. **Erwartung.** Bei `anhaengen_zeilen` ist `vorher_erwartet` von `vorher` verschieden: `vorher_abweichend`. Die anderen Funktionen haben keine Erwartung.
8. Die Zeile oder Zeilen bauen. Alles Weitere schreibt:
   a. Beim Wechsel mit `P` und ohne Anker für `P`: die Ankerzeile von `P` (Abschnitt 5.2) mit einem Schreibaufruf an die Ankerdatei, `sync_data`. Der Anker entsteht damit genau einmal; steht er schon da (Absturz zwischen Anker und Anlegen), schreibt der Schreiber keinen zweiten.
   b. Fehlt `M`: `M` mit `create_new` und 0600 anlegen. Gibt es sie inzwischen, `abschnitt_vorhanden`; nichts wird geschrieben.
   c. Zeile und LF (bei `anhaengen_zeilen` alle Zeilen, je mit LF) in einem Schreibaufruf an `M`, `sync_data`. Scheitert das, setzt die Funktion `M` auf die Länge davor zurück oder löscht die eben angelegte Datei (so weit das Betriebssystem es zulässt) und meldet `ein_ausgabe`. Der Anker bleibt; er beschreibt den geschlossenen Monat richtig.
9. Sperre freigeben.

Neue Fehlercodes dieses Abschnitts: `zeit_rueckwaerts`, `abschnitt_vorhanden`, `anker_falsch`, `vorher_abweichend`, `zeile_ungueltig:<Grund>`; dazu die bekannten `feld_ungueltig:<feld>` mit den neuen Feldern `zeile`, `aktionsname`, `ergebnis`, `fassung`, `vorher`, `zeit`, `zeilen`.
`ein_ausgabe` bleibt der Code für Öffnen, Sperren, Lesen und Schreiben. Die Suche antwortet bei jedem Fehler ohne Treffer (Abschnitt 2); einzige Ausnahme ist die Zeile `suche.rueckfall`, deren Schreibfehler die Antwort nicht ändert (Abschnitt 6.5).
Zwei Schreiber über eine Monatsgrenze: der erste unter der Sperre wechselt, der zweite findet den Wechsel fertig vor und setzt fort. Es entsteht genau ein Anker.
Eine Zeit hinter der eines schon geschlossenen Monats (ein Schreiber mit rückständiger Uhr) wird mit `zeit_rueckwaerts` abgelehnt, nicht an den laufenden Monat gehängt.

### 5.4 Prüfen über Monate

```
kette pruefe-quelle [--vorher <64 hex>] [--letzte <64 hex>] <ordner> <quelle>
```

Prüft die Monatsdateien der Quelle in aufsteigender Namensfolge als eine Kette und jeden geschlossenen Monat gegen seinen Anker. `--vorher` und `--letzte` bedeuten dasselbe wie bei `kette pruefe`.
Ausgabe, Exit 0 und 1 und `zeilen` wie in Abschnitt 3 (`datei` ist nur ein Dateiname: der Name der Monatsdatei, der Ankerdatei oder, wenn der Ordner nicht lesbar ist, des Ordners).
Exit 64 (stdout leer) bei: anderem Unterbefehl, unbekanntem Schalter, Schalter ohne Wert oder doppelt, Wert nicht 64 hex klein, nicht genau zwei Angaben ohne Schalter (Ordner und Quelle), `quelle` nicht `gateway`, `stelle`, `brain`, `halter`, `ordnermarke`, `vorgabe`, `anker` oder `ausrollen` (`vorgabe` seit 04.12.2026, Abschnitt 6.10; `anker` und `ausrollen` seit 08.12.2026, Abschnitt 6.11; alt: ohne `anker` und `ausrollen`, davor ohne `vorgabe`). Der Befehl ändert nichts und liest keine Uhr.
Als Funktion: `pruefe_quelle(ordner, quelle, vorher, letzte) -> Result<Pruefung, Fehler>` (`feld_ungueltig:quelle`).

**Ein Monat ist geschlossen**, wenn eine spätere Monatsdatei der Quelle besteht (gleich welcher Größe). Eine Monatsdatei ohne Zeile ist kein Glied der Kette und braucht keinen Anker; ein Anker für sie ist `anker_falsch`.

**Schritte, in dieser Reihenfolge; der erste zutreffende nennt den Grund:**

| Schritt | Grund | `datei`, `zeile` |
|---|---|---|
| Der Ordner ist nicht lesbar | `datei_nicht_lesbar` | Ordnername, `null` |
| Die Ankerdatei besteht, ist aber nicht lesbar | `datei_nicht_lesbar` | Ankerdatei, `null` |
| Die letzte Zeile der Ankerdatei endet nicht auf LF | `letzte_zeile_unvollstaendig` | Ankerdatei, Zeilennummer |
| Eine Ankerzeile ist leer, länger als 4194304 Bytes, kein UTF-8, kein JSON-Objekt oder hat ein einsames Surrogat | `zeile_unlesbar` | Ankerdatei, Zeilennummer |
| `abschnitt` einer Ankerzeile ist kein Text oder kein Monatsname dieser Quelle | `anker_falsch` | Ankerdatei, Zeilennummer |
| `abschnitt` kam schon in einer früheren Ankerzeile vor | `anker_doppelt` | Ankerdatei, Zeilennummer der zweiten |
| Die Monatsdatei von `abschnitt` besteht nicht | `anker_ohne_datei` | Ankerdatei, Zeilennummer |
| Jede Monatsdatei in aufsteigender Folge: ihre Zeilen nach Abschnitt 3 (die Kette läuft über die Dateigrenzen; `vorher` der ersten Zeile ist `--vorher`) | die Gründe aus Abschnitt 3 | Monatsdatei, Zeile |
| Gleich nach den Zeilen einer Monatsdatei mit Zeilen, die einen Anker hat: der Anker weicht ab (siehe unten) | `anker_falsch` | Ankerdatei, Zeilennummer |
| Gleich danach, ohne Anker, aber geschlossen | `anker_fehlt` | Monatsdatei, `null` |
| Eine Monatsdatei ohne Zeile hat einen Anker | `anker_falsch` | Ankerdatei, Zeilennummer |
| nach der letzten Zeile: `--letzte` stimmt nicht | `letzte_falsch` | wie Abschnitt 3 |

Der Anker weicht ab, wenn eine dieser Bedingungen gilt: er trägt `fassung` und das ist nicht die Zahl 2; er trägt `fassung` 2 und seine Bytes sind nicht `kanonisch` des gelesenen Werts; er hat andere Felder als die sechs der Tabelle (ohne `fassung`);
ein Wert weicht von dem ab, den die Zeilen der Datei ergeben (`abschnitt`, `monat`, `vorher_erste` = erwarteter `vorher` der ersten Zeile, `letzte` = sha256 der letzten gut geprüften Zeile; `von` und `bis` als Zahl mit gleichem Double oder beide `null`).
Ein Anker ohne `fassung` (Form 1g, `gateway.anker.jsonl` des alten Gateways) wird nur auf Felder und Werte geprüft, nicht auf kanonische Bytes.
Die Monate eines Ordners werden einzeln nach ihrem Anker geprüft, bevor der nächste beginnt. Die Prüfung endet beim ersten Bruch. Hat der Ordner keine Monatsdatei und stimmt `--letzte` nicht, nennt `letzte_falsch` den Namen des Ordners (`zeile` `null`); ihn kennt der Fall nicht vorab, der Bau prüft ihn mit einem Test.
Ein Monat, der fehlt, ohne dass er einen Anker hat, ist ein stiller Monat und kein Bruch. Löscht jemand einen Monat, zeigt es `anker_ohne_datei` (der Anker bleibt) und, ohne Anker, `kette_gebrochen` in der ersten Zeile des nächsten Monats.
**Gekürzte Monate (Abschnitt 5.8; Entscheid des Orchestrators, 17.12.2026).** Ein Anker, dessen Monatsdatei fehlt und dessen `abschnitt` vor der ersten vorhandenen Monatsdatei liegt, gehört zu einem Monat, den eine Pflege gelöscht haben kann. Dann gilt: `--vorher` zählt nicht; die Kette beginnt mit `letzte` des Ankers mit dem größten solchen `abschnitt` (kein Text aus 64 hex klein: `anker_falsch` an diesem Anker, vor jeder Zeile). Nach der letzten Zeile, vor `--letzte`, muss eine gut geprüfte Zeile `kette.gekuerzt` mit `bis_monat` größer oder gleich dem Monat dieses Ankers in der Kette stehen; sonst `anker_ohne_datei` an diesem Anker.
alt: „Ein Anker, dessen Monatsdatei nicht besteht, ist immer `anker_ohne_datei`, vor jeder Zeile.“ Der sichtbare Fall „Monat Oktober (zuerst) geloescht, Anker bleibt“ nennt darum jetzt 4 Zeilen statt 0.
Ein Anker beweist nur den geschlossenen Monat. Der laufende Monat hat keinen; eine Änderung seiner letzten Zeile zeigt nur `--letzte`.

### 5.5 Sichtbare Fälle

| Datei | Inhalt |
|---|---|
| `faelle/monate.json` | Aufrufe von `anhaengen_gesperrt_in` (`art` `gesperrt`), `anhaengen_zeile` (`zeile`) und `anhaengen_zeilen` (`zeilen`) auf einen Ordner mit Anfangsinhalt (`anfang`, Name zu Text); erwartet je Aufruf Rückgabe oder Fehlercode, am Ende alle Dateien des Ordners mit Inhalt (`ende`, einschließlich einer leeren Ankerdatei) und das Ergebnis von `kette pruefe-quelle` für die genannten Quellen. Dazu `zwei_schreiber_monatsgrenze` |
| `faelle/pruefe-quelle.json` | Ordnerinhalt (wie `pruefe.json`), Aufruf (`@@` steht für den Ordner, `@<name>` für eine Datei darin) und erwartet Exit und stdout |

Die Fälle decken ab: Wechsel November nach Dezember mit Anker; zwei Wechsel und ein Jahreswechsel; ein stiller Monat; ein leerer Ordner; die neue Monatsdatei besteht schon (mit und ohne Anker des Vormonats); Anker geschrieben, Monat noch nicht angelegt; leere neue Monatsdatei; falscher und doppelter Anker beim Wechsel;
Zeit rückwärts (Vormonat, nie vorhandener Monat, Monat mit Anker ohne Folgedatei) und der erlaubte Rückgang innerhalb des Monats; unvollständige letzte Zeile; zwei Quellen in einem Ordner; Reihenfolge der Feldprüfungen;
das allgemeine Anhängen mit allen Fehlern; mehrere Zeilen mit erwartetem sha256, über zwei Monate, mit falschem sha256 und mit jedem Zeilenfehler;
beim Prüfen: ein Anker geändert (jedes Feld), Monat gelöscht, Zeile im geschlossenen Monat geändert (einfach, dann neu verkettet; auch die letzte Zeile), ein geschlossener Monat ohne Anker, doppelter Anker, Ankerdatei kaputt, fremde Dateinamen, ein Gateway-Ordner mit altem Anker, Aufruffehler.
Der Fall `zwei_schreiber_monatsgrenze` hat 10 Runden mit zwei Schreibern (je eigenem Handle) um den Wechsel November nach Dezember: danach genau ein Anker und `kette pruefe-quelle` grün mit 102 Zeilen.
Die Grenze von 4194304 Bytes im allgemeinen Anhängen steht nicht in den Fällen (eine Zeile dieser Größe machte die Datei sehr groß); der Bau prüft sie mit einem Test.
Das Skript `bau-faelle.mjs` rechnet die Schreibfälle und die Prüffälle mit eigenen Modellen (`schreibeMonat`, `pruefeQuelle`) nach und bricht ab, wenn das Ergebnis von der Absicht im Fall abweicht; zwei Läufe geben dieselben Bytes.

### 5.6 Auslegungen, wo `x-kettenformat` schweigt

- Die Sperre liegt auf der Ankerdatei, nicht auf einer eigenen Sperrdatei: eine Dateiart weniger, und der Anker gehört zur selben Quelle. Preis: die Ankerdatei kann leer entstehen.
- Ein stiller Monat (kein Schreibvorgang) ist kein Bruch. Eine Pflicht „jeder Monat zwischen zwei vorhandenen besteht“ machte jede ruhige Pause zum Dauerfehler und ließe sich nur mit Leerdateien erfüllen. Gelöschte Monate zeigen `anker_ohne_datei` und `kette_gebrochen`.
- Eine Zeit rückwärts innerhalb des laufenden Monats wird nicht abgewiesen (wie bisher).
- Zeilen, die der Prüfer nicht annähme, schreibt keine der Funktionen; die Prüfschritte aus Abschnitt 3 gelten beim Schreiben von `anhaengen_zeilen` und `anhaengen_zeile` unverändert.

### 5.7 Lesen: die letzte Zeile einer Art

Stand 20.11.2026 (Nachtrag 5, Teil D). Wer beim Start wissen will, ob eine gelesene Datei zur letzten Zeile einer Art in der Kette passt (etwa die Regeldatei zur letzten Zeile `regel.geaendert` der Ebene `firma`), liest sie mit:

```
letzte_zeile_der_art(ordner, quelle, vorher, filter: &[(&str, Value)]) -> Result<Option<Gefunden>>
```

`Gefunden` hat `zeile` (die Zeile als JSON-Wert) und `sha256` (sha256 hex klein über die Rohbytes der Zeile ohne LF, wie `vorher` der nächsten Zeile). `Ok(None)` heißt „keine“.

- **Auswahl.** Die letzte Zeile über alle Monatsdateien der Quelle in der Folge der Kette, in der jedes Feld des Filters vorkommt und denselben JSON-Wert hat (Text, Zahl, `true`, `false` oder `null`; Objekte und Listen gleich nach Wert). Ein leerer Filter wählt die letzte Zeile der Kette. Jede Zeile zählt, auch die der Fassungen 1g und 1s.
- **Nur auf einer grünen Kette.** Die Funktion prüft den Ordner wie `kette pruefe-quelle` (Abschnitt 5.4: Zeilen, Kette über die Monate, Anker) in einem Durchgang, in dem sie die Zeilen sieht, und liefert nur dann etwas, wenn die ganze Prüfung grün ist.
  Ein Bruch ist ein Fehler `kette_bruch:<Grund>` mit demselben Grund wie in Abschnitt 3 und 5.4; der Wert trägt Datei und Zeile des Bruchs. Auch ein Bruch hinter der gesuchten Zeile ist ein Fehler: eine kaputte Zeile dahinter könnte eine neuere Zeile der gesuchten Art sein (fail closed).
  Der Auftrag nannte „bis dorthin“; die Funktion prüft mehr, nie weniger.
- **Rückwärts.** Die Kette zu prüfen verlangt, sie von vorn zu lesen; ein Rückwärtslesen der Monate sparte nichts. Das Ergebnis ist dasselbe, als läse man die Monate rückwärts.
- **Fehler in dieser Reihenfolge:** `feld_ungueltig:quelle`, `feld_ungueltig:vorher` (nicht 64 hex klein; wie `--vorher`), dann der Bruch. Ein leerer Ordner ist grün und liefert „keine“. Die Funktion ändert nichts und liest keine Uhr.
- Es gibt dafür keinen Befehl; die Funktion ist eine Bibliotheksfunktion.

Sichtbare Fälle in `faelle/letzte-zeile.json`: `dateien` (wie `pruefe-quelle.json`), `ordner` (`@@` der Ordner, `@weg` ein Ordner, den es nicht gibt), `quelle`, `vorher`, `filter` und `erwartet` (`zeile` mit `sha256`, `keine` oder `fehler` mit `datei` und `zeile` des Bruchs).

### 5.8 Pflege nach Frist (A103; Entscheid des Orchestrators, 17.12.2026)

Die Frist ist `protokoll.aufbewahrung_tage` (Vertrag Regelebenen, Abschnitt 15.1.3; Vorgabe 365, `0` heißt nichts löschen). Gelöscht
wird nur eine ganze Monatsdatei, und nur, wenn das Ende ihres Monats plus die Frist vorbei ist (Vertrag 9, Abschnitt 10). Das Ende eines
Monats ist die erste Millisekunde des nächsten Monats in UTC, wie die Monatsnamen (Abschnitt 5.1).

```
kuerzen(ordner, quelle, vorher, jetzt_ms, frist_tage) -> Result<Option<Gekuerzt>>
```

- **Prüfung vor jedem Zugriff auf Dateien**, in dieser Reihenfolge: `feld_ungueltig:quelle`, `feld_ungueltig:vorher` (nicht 64 hex
  klein), `feld_ungueltig:frist_tage` (außerhalb 0 bis 36500), `zeit_ungueltig`. Bei `frist_tage` 0 endet die Funktion mit „nichts“ und
  öffnet keine Datei. Dann ein Blick ohne Sperre: Hat der Ordner weniger als zwei Monatsdateien, ist kein Monat geschlossen, und die
  Funktion endet mit „nichts“, ohne eine Datei zu öffnen oder anzulegen (ein Ordner, der nicht lesbar ist: `ein_ausgabe`).
- **Unter der Sperre der Quelle** (Abschnitt 5.3), in dieser Reihenfolge:
  1. Der Ordner muss grün prüfen wie `kette pruefe-quelle` mit `vorher`; sonst `kette_bruch:<Grund>`, und nichts wird gelöscht. Ein
     Bruch bleibt Beleg.
  1a. Die Zeit der Pflege ist `jetzt_ms`, aber nie später als `zeit` der letzten Zeile der Kette (Entscheid des Orchestrators,
     17.12.2026). Grund: Eine vorgestellte Uhr löscht damit nie früher, als die Kette selbst belegt. Hat die Kette keine Zeile, ist
     nichts fällig. alt: „die Zeit `jetzt_ms`“ ohne Grenze.
  2. Fällig sind die Monatsdateien von der ältesten an, solange jede geschlossen ist (eine spätere Monatsdatei besteht), ihren Anker hat
     (eine leere Datei braucht keinen) und Monatsende plus Frist kleiner oder gleich der Zeit aus 1a ist. Die erste Datei, für die das nicht
     gilt, beendet die Liste. Die letzte Datei ist nie geschlossen und bleibt. Ist nichts fällig: „nichts“, nichts geschrieben.
  3. Eine Zeile `kette.gekuerzt` wird zur Zeit aus 1a angehängt wie jede Zeile (Abschnitt 5.3, auch mit Wechsel und Anker).
  4. Erst dann werden die fälligen Dateien gelöscht, in aufsteigender Folge. Ein Fehler dabei ist `ein_ausgabe`; die Zeile steht dann,
     und die übrigen Dateien gehen bei der nächsten Pflege. Die Anker der gelöschten Monate bleiben (die Ankerdatei wird nur angehängt).
- **Ergebnis** `Gekuerzt`: `geloescht` (die Namen) und `letzte` (sha256 der Zeile `kette.gekuerzt`, die neue letzte Zeile).

**Die Zeile `kette.gekuerzt`**, Fassung 2, genau acht Felder:

| Feld | Wert |
|---|---|
| `aktionsname` | `kette.gekuerzt` |
| `ergebnis` | `geloescht` |
| `bis_monat` | `JJJJ-MM` des letzten gelöschten Monats |
| `anzahl` | Zahl der gelöschten Dateien, 1 bis 96360 |
| `frist_tage` | die Frist, 1 bis 36500 |
| `fassung`, `vorher`, `zeit` | wie jede Zeile (Abschnitt 5.3) |

Die Zeile nennt keine Person. Wer die Pflege auslöste, ist der Eigentümer der Quelle; die Zeile steht in seiner Kette.

**Prüfen danach** (Abschnitt 5.4, „Gekürzte Monate“): Die Kette beginnt an der ersten vorhandenen Datei mit `letzte` des Ankers des
letzten gelöschten Monats, und eine Zeile `kette.gekuerzt` muss jeden gelöschten Monat mit Anker abdecken. Die Pflege schreibt ihre Zeile
in den Monat der Zeit aus 1a, also in die letzte Monatsdatei oder eine neue danach, die sie nie löscht. alt: „immer in den laufenden
Monat, den sie nie löscht“. Löscht eine spätere Pflege den Monat dieser Zeile, schreibt sie vorher eine neue Zeile
mit größerem `bis_monat`. So steht nach jeder Pflege eine deckende Zeile in der Kette. Löscht jemand anderes einen Monat, fehlt sie, und
die Prüfung ist rot.

**Wer pflegt (Entscheid des Orchestrators, 17.12.2026).** Jede Quelle pflegt nur ihre eigenen Dateien, mit ihrem eigenen Konto, unter
ihrer eigenen Sperre: beim Öffnen und danach einmal am Tag. Kein fremder Dienst löscht in ihrem Ordner. alt: In der Tabelle standen
`gateway`, `brain` und `halter` als „offen“.

| Quelle | Schreiber und Eigentümer | Pflege |
|---|---|---|
| `stelle` | die Stelle (`rust/crates/stelle`, Ordner `protokoll` ihrer Konfiguration) | gebaut: beim Start vor der Prüfung der Kette und dann einmal je Tag im Takt. Frist unter Unix aus der Firmenvorgabe, die ihre Konfiguration nennt, sonst 365; unter Windows aus `%ProgramData%\agent-workbench\admin\firmenvorgabe.json` über `vorgabe_leser` (fehlt die Datei: 365; unsicher oder falsche Form: 0). alt: nur Unix |
| `gateway` | das Gateway | Pflicht: beim Öffnen und dann einmal je Tag, mit `kette::kuerzen` und der Frist aus der Firmenvorgabe (Entscheid des Orchestrators, 17.12.2026) |
| `brain` | der Brain-Dienst | Pflicht wie `gateway` |
| `halter` | der Halter | Pflicht wie `gateway` |
| `ordnermarke`, `vorgabe`, `anker`, `ausrollen`, `kosten` | ihr jeweiliger Schreiber | offen |

Fälle: die Tests `kette::kuerzen` des Crates `formate` (darunter „Uhr vorgestellt“:
`a_clock_set_forward_deletes_no_sooner_than_the_last_line`) und vier Fälle „Pflege: …“ in `faelle/pruefe-quelle.json`.

Fälle je Quelle mit Pflicht (`gateway`, `brain`, `halter`; jede Quelle belegt sie in ihren eigenen Tests):

1. **Öffnen mit abgelaufenem Monat.** Der Ordner hat drei Monatsdateien mit Ankern; die letzte Zeile liegt im dritten Monat. Die
   Frist ist so gesetzt, dass Ende des ersten Monats plus Frist vor dieser Zeile liegt. Nach dem Öffnen fehlt die Datei des ersten Monats,
   die letzte Zeile ist `kette.gekuerzt` mit `bis_monat` dieses Monats und `anzahl` 1, und `pruefe_quelle` ist grün.
2. **Frist 0.** Derselbe Ordner mit `protokoll.aufbewahrung_tage` 0: Nach dem Öffnen besteht jede Datei, keine Zeile `kette.gekuerzt`
   ist geschrieben, und `pruefe_quelle` ist grün.

## 6. Gemeinsame Zeilenarten

### 6.1 Die Zeile „Kanal abgewiesen“

Stand 20.11.2026, ergänzt am 21.11.2026 um die zwei Gründe der Peer-Prüfung des Such-Sockets unter macOS. Eine gemeinsame Zeilenart der Kanäle zur Wissenssuche, zur Stelle und zum Weiterreicher: Ein Peer, der den Kanal nicht benutzen darf, wird abgewiesen, und die Abweisung steht in der Kette.
Anforderungen wie bei Abschnitt 1: A102 (Kette), A104 (kein Pfad, Titel oder Name in der Zeile), A12 (keine Kennung einer Person oder eines Kontos).

```
{"aktionsname":"kanal.abgewiesen","ergebnis":"abgewiesen","fassung":2,"grund":"pk.sid_nicht_erlaubt","kanal":"such","route":"cloud-beispiel","sitzung":"s-1","vorher":"<64 hex>","zeit":"2026-11-20T13:00:00.000Z"}
```

| Feld | Wert |
|---|---|
| `aktionsname` | genau `kanal.abgewiesen` |
| `ergebnis` | genau `abgewiesen` |
| `fassung` | genau `2` |
| `grund` | entweder einer der 13 festen Gründe der Bibliothek `peerkanal` (Vorsilbe `pk.`, Vertrag `rust/spec/peerkanal/`) oder ein eigener Grund des Kanals, dessen Vorsilbe gleich dem Feld `kanal` ist; die pk-Gründe: `pk.hallo_fehlt`, `pk.hallo_falsch`, `pk.messung_gescheitert`, `pk.prozess_nicht_offen`, `pk.job_unbekannt`, `pk.prozess_beendet`, `pk.startzeit_weicht_ab`, `pk.pidversion_weicht_ab`, `pk.eingeschraenkt`, `pk.sid_nicht_erlaubt`, `pk.appcontainer_falsch`, `pk.uid_nicht_erlaubt`, `pk.gid_falsch` |
| `kanal` | Schlüssel des Kanals, Form wie in Abschnitt 1 (`such`, `stelle`, `weiterreicher`; jeder Schlüssel gilt, eigene Gründe haben heute nur `such`) |
| `route` | Schlüssel der Route oder `null`, wenn die Verbindung keine hatte |
| `sitzung` | Kennung der Sitzung oder `null`, wenn die Verbindung keine hatte |
| `vorher`, `zeit` | wie in Abschnitt 1 |

- **Geschlossene Form.** Genau diese neun Felder, kein weiteres. Keine SID, keine PID, kein Kontoname, kein Pfad (A12, A104): `grund` nennt nur die Art der Abweisung.
- **Eigene Gründe der Kanäle.** Für `kanal` `such` gelten zusätzlich `such.dienst_stumm`, `such.lauf_unbekannt`, `such.sitzung_fremd`, `such.kennung_fremd` und `such.kennung_unmessbar`. Die beiden letzten gehören zur Peer-Prüfung des Such-Sockets unter macOS (Vertrag 4, Nachtrag 21.11.2026): `such.kennung_fremd`, wenn `getpeereid` für die Verbindung eine andere euid meldet als die des Such-Prozesses, `such.kennung_unmessbar`, wenn `getpeereid` scheitert. Die Form der Zeile bleibt gleich (keine uid in der Zeile). Die Vorsilbe muss das Feld `kanal` sein: `such.*` gilt nur bei `kanal` `such`. `stelle` und `weiterreicher` haben heute keine eigenen Gründe, nur die `pk.*`. Jeder andere Grund (unbekannt, falsche Vorsilbe, eine Zeichenfolge der früheren Liste `peer.*`) ist `form_falsch` im Prüfer und `feld_ungueltig:grund` beim Schreiben; die Prüfung des Grundes hängt vom Feld `kanal` ab, nicht umgekehrt.
- **Eine Zeile je abgewiesene Verbindung.** Eine Begrenzung bei einer Flut gleichartiger Abweisungen legt dieser Vertrag nicht fest (Abschnitt 7).
- **Quelle.** Die Zeile steht in der Kette der Quelle, die der Aufrufer nennt (`gateway`, `stelle`, `brain`, `halter`, `ordnermarke`, `vorgabe`, `anker` oder `ausrollen` (`vorgabe` seit 04.12.2026, Abschnitt 6.10; `anker` und `ausrollen` seit 08.12.2026, Abschnitt 6.11; alt: ohne `anker` und `ausrollen`, davor ohne `vorgabe`)), über dasselbe Anhängen wie jede andere Zeilenart (Abschnitt 5.3).

**Bibliothek.** `Abgewiesen` hat die Felder `zeit_ms: i64`, `grund`, `kanal` (je `String`) und `route`, `sitzung` (je `Option<String>`).

| Funktion | Ergebnis | Fehler |
|---|---|---|
| `zeile_abgewiesen(&Abgewiesen, vorher) -> Result<String>` | die Zeile ohne LF | `feld_ungueltig:<feld>` für den ersten falschen Wert in der Reihenfolge `grund`, `kanal`, `route`, `sitzung`, `vorher`; danach `zeit_ungueltig` |
| `anhaengen_abgewiesen(ordner, quelle, &Abgewiesen) -> Result<String>` | hängt die Zeile über `anhaengen_zeile` an, gibt den sha256 der Zeile zurück | `feld_ungueltig:<feld>` in der Reihenfolge `grund`, `kanal`, `route`, `sitzung`; dann `feld_ungueltig:quelle`, `zeit_ungueltig`; danach wie Abschnitt 5.3 |

**Prüfen.** `kette pruefe` und `kette pruefe-quelle` prüfen die geschlossene Form nach dem Schritt „`aktionsname` ist `ausgabe.gesperrt`“ aus Abschnitt 3 auch für `kanal.abgewiesen`:
ist `aktionsname` `kanal.abgewiesen` und die Zeile nicht Fassung 2 oder weicht sie von der Form oben ab (ein Feld fehlt oder kommt hinzu, `grund` nicht aus der Liste, ein Schlüssel nicht in der Schlüsselform, `route` oder `sitzung` weder Schlüssel noch `null`, `ergebnis` nicht `abgewiesen`), gilt `form_falsch`.
`anhaengen_zeile` und `anhaengen_zeilen` lehnen eine solche Zeile ab, wie sie `ausgabe.gesperrt` außerhalb der Form ablehnen (`feld_ungueltig:zeile`, `zeile_ungueltig:form_falsch`).

**Sichtbare Fälle** in `faelle/abgewiesen.json` (Erzeuger `bau-faelle.mjs`, eigenes Modell): `zeile` (Felder, `vorher`, erwartete Zeile samt sha256 oder Fehlercode), `pruefe` (wie `faelle/pruefe.json`) und `anhaengen` (wie `faelle/monate.json`, Aufrufart `abgewiesen`).

### 6.2 Die Zeile „Probelauf Zählung“

Stand 20.11.2026 (Nachtrag 3). Der Einsatz der Marker-Zählung im Probelauf steht in der Kette. Die Zeile trägt keinen Marker und keinen Marker-Text, denn ein Marker könnte Inhalte verraten (A104).

```
{"aktionsname":"probelauf.zaehlung","anzahl":3,"ergebnis":"an","fassung":2,"programm":"suche","sitzung":"s-1","vorher":"<64 hex>","zeit":"2026-11-20T13:00:00.000Z"}
```

| Feld | Wert |
|---|---|
| `aktionsname` | genau `probelauf.zaehlung` |
| `anzahl` | Ganzzahl von 1 bis 16: wie viele Marker gezählt wurden |
| `ergebnis` | genau `an` |
| `fassung` | genau `2` |
| `programm` | genau `suche` oder `modellweg` |
| `sitzung` | Schlüssel der Sitzung (Form wie in Abschnitt 1; hier kein `null`) |
| `vorher`, `zeit` | wie in Abschnitt 1 |

Genau diese acht Felder, kein weiteres.

| Funktion | Ergebnis | Fehler |
|---|---|---|
| `zeile_probelauf(&Probelauf, vorher) -> Result<String>` | die Zeile ohne LF | `feld_ungueltig:<feld>` für den ersten falschen Wert in der Reihenfolge `programm`, `sitzung`, `anzahl`, `vorher`; danach `zeit_ungueltig` |
| `anhaengen_probelauf(ordner, quelle, &Probelauf) -> Result<String>` | hängt die Zeile über `anhaengen_zeile` an (Ordner und Quelle wie dort; die Datei folgt aus der Zeit), gibt den sha256 der Zeile zurück | `feld_ungueltig:<feld>` in der Reihenfolge `programm`, `sitzung`, `anzahl`; dann `feld_ungueltig:quelle`, `zeit_ungueltig`; danach wie Abschnitt 5.3 |

`Probelauf` hat die Felder `zeit_ms: i64`, `programm`, `sitzung` (je `String`) und `anzahl: u32`.
Der Prüfer (`kette pruefe`, `kette pruefe-quelle`) prüft die geschlossene Form wie bei `kanal.abgewiesen`: ist `aktionsname` `probelauf.zaehlung` und die Zeile nicht Fassung 2 oder weicht sie von der Form ab, gilt `form_falsch`;
`anhaengen_zeile` und `anhaengen_zeilen` lehnen eine solche Zeile ab (`feld_ungueltig:zeile`, `zeile_ungueltig:form_falsch`).
Sichtbare Fälle in `faelle/probelauf.json` (Abschnitte `zeile`, `pruefe`, `anhaengen` wie bei `faelle/abgewiesen.json`).

### 6.3 Die Zeilen „Person gelöscht“ und „Person Auskunft“ (Vertrag 9)

Stand 20.11.2026 (Nachtrag 5, Teil D2). Vertrag 9 (`rust/spec/personenbezug/README.md`, Abschnitt 8, Zweig, Stand vom 20.11.2026) legt zwei Zeilen der Quelle `stelle` fest und nennt als offen (Frage F3), dass `kette pruefe` ihre geschlossene Form nicht kennt. Dieser Abschnitt trägt die Prüfung nach; gebaut wird hier nur sie, nicht der Schreiber der Stelle.

| Feld | `person.geloescht` | `person.auskunft` |
|---|---|---|
| `aktionsname` | genau `person.geloescht` | genau `person.auskunft` |
| `ergebnis` | `geloescht` oder `unbekannt` | `geliefert` oder `unbekannt` |
| `fassung` | genau `2` | genau `2` |
| `handelnd` | Pseudonym `^ps_[0-9a-f]{32}$` oder `null` (Selbstlöschung) | Pseudonym `^ps_[0-9a-f]{32}$`, nie `null` |
| `loeschmarke` | 64 hex klein bei `geloescht`, `null` bei `unbekannt` | — |
| `zeilen` | — | Ganzzahl 0 bis 4294967295; bei `unbekannt` genau 0 |
| `vorher`, `zeit` | wie in Abschnitt 1 | wie in Abschnitt 1 |

Genau diese sieben Felder je Zeile. `kette pruefe` und `kette pruefe-quelle` melden `form_falsch`, wenn `aktionsname` eine der beiden Arten ist und die Zeile nicht Fassung 2 ist oder von ihrer Form abweicht; `anhaengen_zeile` und `anhaengen_zeilen` lehnen eine solche Zeile ab (`feld_ungueltig:zeile`, `zeile_ungueltig:form_falsch`).
Die Kopplung zwischen `ergebnis` und `loeschmarke` beziehungsweise `zeilen` ist Teil der Form. Die Funktionen `zeile_geloescht` und `zeile_auskunft` aus Vertrag 9 gehören nicht hierher.
Sichtbare Fälle in `faelle/personenzeilen.json` (Abschnitte `pruefe` und `anhaengen`).

### 6.4 Die Zeilen „Ordnermarke gelöst“ und „Ordnermarke gesenkt“

Stand 20.11.2026 (Nachtrag 6, Projektentscheid). Vertrag 1 (`rust/spec/start/README.md`, Abschnitt „Ordnermarke (E6)“) verlangt für `werkbank-ordnermarke loesen` und `werkbank-ordnermarke senken` je Änderung eine Protokollzeile (OPEN 13). Dieser Abschnitt legt sie fest.
Ohne die Zeile darf ein Mensch die Marke nicht lösen oder senken: Der Befehl schreibt die Zeile, bevor er die Markendatei ändert (Vertrag 1). Anforderungen wie bei Abschnitt 1: A102 (Kette), A104 (kein Pfad, kein Hash eines Pfades), A12 (keine Kennung einer Person).

```
{"aktionsname":"ordnermarke.geloest","ergebnis":"ausgefuehrt","fassung":2,"klasse_alt":"kundendaten","klasse_neu":null,"kunde_alt":"k-beispiel","kunde_neu":null,"marke":"a1b2c3d4e5f60718293a4b5c6d7e8f90","vorher":"<64 hex>","zeit":"2026-11-20T13:00:00.000Z"}
{"aktionsname":"ordnermarke.gesenkt","ergebnis":"ausgefuehrt","fassung":2,"klasse_alt":"kundendaten","klasse_neu":"intern","kunde_alt":"k-beispiel","kunde_neu":"k-beispiel","marke":"a1b2c3d4e5f60718293a4b5c6d7e8f90","vorher":"<64 hex>","zeit":"2026-11-20T13:00:00.000Z"}
```

| Feld | Wert |
|---|---|
| `aktionsname` | `ordnermarke.geloest` (Befehl `werkbank-ordnermarke loesen`) oder `ordnermarke.gesenkt` (Befehl `werkbank-ordnermarke senken --klasse`) |
| `ergebnis` | genau `ausgefuehrt`; in dieser Fassung der einzige Wert |
| `fassung` | genau `2` |
| `klasse_alt`, `klasse_neu` | Kennung der Klasse in der Schlüsselform aus Abschnitt 1 oder `null`: `klasse_alt` ist `klasse_hoch` der Marke vor dem Befehl, `klasse_neu` danach |
| `kunde_alt`, `kunde_neu` | Kennung des Kunden in der Schlüsselform aus Abschnitt 1 oder `null` (`null` heißt „kein Kunde“, wie in der Markendatei): `kunde` der Marke vor und nach dem Befehl |
| `marke` | zufällige Kennung der Marke, Muster `^[0-9a-f]{32}$` |
| `vorher`, `zeit` | wie in Abschnitt 1 |

- **Geschlossene Form.** Genau diese zehn Felder, flach, kein weiteres. Die Zeile nennt keinen Pfad, keinen Ordnernamen, keinen Hash eines Pfades, keinen Personennamen und keine Kennung des Menschen, der den Befehl aufgerufen hat (A104, A12).
- **`marke` ist weder Pfad noch Hash eines Pfades.** Ein sha256 über einen Pfad ist erratbar: Wer die Ordner einer Maschine kennt oder rät, bildet den Hash und erkennt, welche Ordner markiert wurden (A104). Darum ist `marke` eine Kennung, die der Befehl zufällig bildet, 128 Bit, 32 Zeichen hex klein, und nicht aus dem Pfad abgeleitet.
  Die Zuordnung von Kennung zu Ordner steht nur in `ordnermarken.json` (Vertrag 1, Zustandsordner, 0700/0600). Wer die Protokollzeile liest, sieht daran keinen Ordner. Wo die Kennung steht und wie lange sie lebt, ist Sache von Vertrag 1; dieser Vertrag prüft nur ihre Form.
- **`ordnermarke.geloest`.** Der Eintrag der Marke ist weg. `kunde_neu` und `klasse_neu` sind `null`; `kunde_alt` und `klasse_alt` sind nicht beide `null` (ein gelöschter Eintrag trug mindestens einen Wert).
- **`ordnermarke.gesenkt`.** `klasse_neu` ist nicht `null` und ungleich `klasse_alt`; `kunde_neu` ist gleich `kunde_alt`, denn Senken ändert den Kunden nicht. `klasse_alt` darf `null` sein; die Zeile hält fest, was der Befehl getan hat.
- **Keine Rangordnung in der Zeile.** Ob „senken“ prüfen muss, dass `klasse_neu` in der Rangfolge der Klassen niedriger liegt als `klasse_alt`, gehört zum Befehl (Vertrag 1, Vertrag 2), nicht zur Zeile. Der Prüfer kennt die Rangfolge nicht und prüft sie nicht.
- **Bytes und Datei.** RFC 8785 (Fassung 2), eine Zeile je Glied, LF; wie bei `ausgabe.gesperrt`.
  Quelle ist `ordnermarke`, die Dateien heißen `ordnermarke-<JJJJ-MM>.jsonl`, Monate und Anker nach Abschnitt 5 (`ordnermarke.anker.jsonl`). `ordnermarke` ist damit eine fünfte Quelle neben `gateway`, `stelle`, `brain` und `halter` (Abschnitt 2, 5.4, 6.1).
- **Fehlercodes beim Schreiben.** Der Schreiber meldet den ersten falschen Wert als `feld_ungueltig:<feld>`: erst die Form je Feld in der Reihenfolge `aktionsname`, `marke`, `klasse_alt`, `klasse_neu`, `kunde_alt`, `kunde_neu`; dann die Kopplung (`geloest`: `klasse_alt` bei beiden `_alt` null, dann `klasse_neu`, dann `kunde_neu`; `gesenkt`: `klasse_neu`, dann `kunde_neu`); dann `vorher`; danach `zeit_ungueltig`.

**Bibliothek.** `Ordnermarke` hat die Felder `zeit_ms: i64`, `aktionsname`, `marke` (je `String`) und `klasse_alt`, `klasse_neu`, `kunde_alt`, `kunde_neu` (je `Option<String>`). `ergebnis` ist fest und kein Feld.

| Funktion | Ergebnis | Fehler |
|---|---|---|
| `zeile_ordnermarke(&Ordnermarke, vorher) -> Result<String>` | die Zeile ohne LF | wie oben, `feld_ungueltig:vorher`, danach `zeit_ungueltig` |
| `anhaengen_ordnermarke(ordner, quelle, &Ordnermarke) -> Result<String>` | hängt die Zeile über `anhaengen_zeile` an, gibt den sha256 der Zeile zurück | `feld_ungueltig:<feld>` wie oben; dann `feld_ungueltig:quelle`, `zeit_ungueltig`; danach wie Abschnitt 5.3 |

**Prüfen.** Bis die geschlossene Form in `formate` gebaut ist, prüft `kette pruefe` diese Zeilen als Kettenglieder der Fassung 2 (Kopf, Kanonik, `vorher`), wie für jede neue Zeilenart. Mit dem Bau gilt dieselbe Regel wie bei `kanal.abgewiesen`:
`kette pruefe` und `kette pruefe-quelle` melden `form_falsch`, wenn `aktionsname` `ordnermarke.geloest` oder `ordnermarke.gesenkt` ist und die Zeile nicht Fassung 2 ist oder von ihrer Form abweicht
(ein Feld fehlt oder kommt hinzu, `marke` nicht 32 hex klein, ein Wert nicht in der Schlüsselform, `ergebnis` nicht `ausgefuehrt`, die Kopplung verletzt). `anhaengen_zeile` und `anhaengen_zeilen` lehnen eine solche Zeile ab (`feld_ungueltig:zeile`, `zeile_ungueltig:form_falsch`).
Jeder andere Aktionsname mit der Vorsilbe `ordnermarke.` hat keine geschlossene Form in diesem Vertrag.

**Sichtbare Fälle** in `faelle/ordnermarke.json` (Erzeuger `bau-faelle.mjs`, eigenes Modell): `zeile` (Felder, `vorher`, erwartete Zeile samt sha256 oder Fehlercode), `pruefe` (wie `faelle/pruefe.json`) und `anhaengen` (wie `faelle/monate.json`, Aufrufart `ordnermarke`, Quelle `ordnermarke`).
Sie decken ab: beide Arten gültig; `marke` mit Großbuchstaben, mit 31 und 33 Zeichen, leer, `null`, als Pfad und als sha256 (64 hex); ein zusätzliches Feld `ordner`, `ordner_hash` oder `titel`; jedes fehlende Feld; `geloest` mit `klasse_neu` oder `kunde_neu`;
`gesenkt` mit `klasse_neu` gleich `klasse_alt`, mit `klasse_neu` `null` und mit anderem `kunde_neu`; `ergebnis` unbekannt; die Reihenfolge der Feldprüfungen; Wechsel in den nächsten Monat mit Anker; das allgemeine Anhängen.
**Mutanten des Modells** (zur Gegenprobe; `ORDNERMARKE_MUTANT=O1|O2|O3 node bau-faelle.mjs` bricht ab, ohne die Variable bleibt die Ausgabe gleich): M-O1 nimmt ein zusätzliches Feld an, M-O2 prüft die Form von `marke` nicht, M-O3 nimmt `geloest` mit `klasse_neu` an.

### 6.5 Die Zeile „Suche Rückfall“

Stand 22.11.2026 (Befund B39, Anforderung A125; Form abgestimmt, Projektentscheid, 22.11.2026). A125 verlangt einen Zähler der Suchantworten mit `fallback: true`, bei denen die Einbettung ausgefallen ist und die Suche lexikalisch antwortet.
Je Sitzung läuft ein eigener Such-Prozess; ein Zähler im Speicher endete mit ihm. Darum schreibt der Such-Prozess je solche Antwort eine Zeile in die Kette `brain`, und die Diagnose zählt die Zeilen. Wann der Such-Prozess schreibt, steht in Vertrag 4 (`rust/spec/such-socket/`).

```
{"aktionsname":"suche.rueckfall","ergebnis":"lexikalisch","fassung":2,"grund":"keine_verbindung","route":"cloud-beispiel","sitzung":"s-1","vorher":"<64 hex>","zeit":"2026-11-22T13:00:00.000Z"}
```

| Feld | Wert |
|---|---|
| `aktionsname` | genau `suche.rueckfall` |
| `ergebnis` | genau `lexikalisch` |
| `fassung` | genau `2` |
| `grund` | genau einer von `keine_verbindung`, `frist`, `antwort_ungueltig`: der Fehler des letzten Versuchs der Einbettung (siehe unten) |
| `route` | Schlüssel der Route der Sitzung (Form wie in Abschnitt 1; hier kein `null`) |
| `sitzung` | Schlüssel der Sitzung (Form wie in Abschnitt 1; hier kein `null`) |
| `vorher`, `zeit` | wie in Abschnitt 1 |

- **Geschlossene Form.** Genau diese acht Felder, kein weiteres. Die Zeile trägt keine Anfrage, keine Notiz, keine Adresse des Einbettungsdienstes und keine Fehlermeldung (A104).
- **Gründe.** Die drei Werte teilen die Fehler eines Versuchs lückenlos auf. `keine_verbindung`: zu keiner Adresse des Endpunkts entsteht eine Verbindung (abgewiesen, oder die Frist des Verbindungsaufbaus ist abgelaufen). `frist`: die Frist des Versuchs läuft nach dem Verbindungsaufbau ab. `antwort_ungueltig`: jeder andere Fehler nach dem Verbindungsaufbau, etwa Status ungleich 200, ein Kopf oder Körper über der Grenze, eine vor dem Ende geschlossene Verbindung, kein JSON, `embeddings` fehlt, ist leer oder kein Vektor. Die Zuordnung im Such-Prozess legt Vertrag 4 fest.
- **Wann eine Zeile entsteht.** Nur wenn der Such-Prozess eine Einbettung eingerichtet hat und sie nach allen Versuchen keinen Vektor liefert; dann eine Zeile je solche Antwort. Ohne eingerichtete Einbettung antwortet die Suche lexikalisch per Einstellung: Die Antwort trägt `fallback: true`, aber es entsteht keine Zeile, denn nichts ist ausgefallen. Eine Anfrage, die ihren Vektor mitbringt, ist nie ein Rückfall.
- **Menge.** Eine Zeile je Rückfall-Antwort, nicht je Wechsel: A125 zählt Antworten, und ein Zähler bis zum nächsten Wechsel ginge mit dem Ende der Sitzung oder des Prozesses verloren. Eine Begrenzung bei Dauerausfall legt dieser Vertrag nicht fest (Abschnitt 7).
- **Schreibfehler.** Anders als bei `ausgabe.gesperrt` (Abschnitt 2 und 5.3) ändert ein Fehler beim Anhängen dieser Zeile die Antwort nicht. Die Zeile dient nur der Diagnose; ein gescheitertes Schreiben lässt die Kette nach Abschnitt 5.3 Schritt 8c ganz, es fehlt nur ein Eintrag des Zählers.
  Dafür gilt: Der Such-Prozess hängt die Zeile mit einem eigenen Aufruf an (`anhaengen_rueckfall` oder `anhaengen_zeile`), nie im selben `anhaengen_zeilen` wie Zeilen `ausgabe.gesperrt`, und erst nach diesen. So entscheidet ihr Fehler nie über die Antwort, der Fehler einer Sperrzeile weiterhin schon.
  Nach einem Fehler gibt es keinen zweiten Versuch für dieselbe Antwort, keinen Puffer im Speicher und keinen Fehlertext in der Antwort; `fallback: true` steht weiter in der Antwort.
- **Quelle.** Die Zeile steht in der Kette `brain` (Vertrag 4). Die Bibliothek nimmt die Quelle als Angabe wie bei den anderen Zeilenarten.

**Bibliothek.** `Rueckfall` hat die Felder `zeit_ms: i64`, `grund`, `route` und `sitzung` (je `String`). `aktionsname` und `ergebnis` sind fest und keine Felder.

| Funktion | Ergebnis | Fehler |
|---|---|---|
| `zeile_rueckfall(&Rueckfall, vorher) -> Result<String>` | die Zeile ohne LF | `feld_ungueltig:<feld>` für den ersten falschen Wert in der Reihenfolge `grund`, `route`, `sitzung`, `vorher`; danach `zeit_ungueltig` |
| `anhaengen_rueckfall(ordner, quelle, &Rueckfall) -> Result<String>` | hängt die Zeile über `anhaengen_zeile` an, gibt den sha256 der Zeile zurück | `feld_ungueltig:<feld>` in der Reihenfolge `grund`, `route`, `sitzung`; dann `feld_ungueltig:quelle`, `zeit_ungueltig`; danach wie Abschnitt 5.3 |

**Prüfen.** Es gilt dieselbe Regel wie bei `probelauf.zaehlung`:
`kette pruefe` und `kette pruefe-quelle` melden `form_falsch`, wenn `aktionsname` `suche.rueckfall` ist und die Zeile nicht Fassung 2 ist oder von der Form oben abweicht (ein Feld fehlt oder kommt hinzu, `grund` nicht aus der Liste, `route` oder `sitzung` nicht in der Schlüsselform oder `null`, `ergebnis` nicht `lexikalisch`).
`anhaengen_zeile` und `anhaengen_zeilen` lehnen eine solche Zeile ab (`feld_ungueltig:zeile`, `zeile_ungueltig:form_falsch`).

**Sichtbare Fälle** in `faelle/rueckfall.json` (Erzeuger `bau-faelle.mjs`), mit den Abschnitten `zeile`, `pruefe` und `anhaengen` wie bei `faelle/probelauf.json` (Aufrufart `rueckfall`, Quelle `brain`).
Sie decken ab: jeder der drei Gründe gültig; ein unbekannter Grund; ein zusätzliches Feld `anfrage`, `adresse` oder `meldung`; jedes fehlende Feld; `route` und `sitzung` als `null`; `ergebnis` unbekannt; die Reihenfolge der Feldprüfungen; Felder vor Quelle vor Zeit; der Wechsel in den nächsten Monat mit Anker; Rückfall- und Sperrzeilen gemischt in einer Kette.

### 6.6 Die Zeilen „Regel geändert“ und „Regel abgelehnt“

Stand 22.11.2026 (Befund B13, abgestimmt am 21.11.2026). Eine Form für beide Schreiber: die Stelle bei einer wirksamen Pflichtänderung (Vertrag 6 Fassung 2, Abschnitt 5) und die Prüfung einer neuen Datei einer Ebene (Vertrag Regelebenen, Abschnitt 7). Vorher standen dort zwei verschiedene Formen; beide Verträge verweisen jetzt hierher.
Anforderungen: A27 (alter und neuer Wert als Prüfsumme), A102 (Kette), A12 (Personen nur als Pseudonym), A104 (kein Name, kein Pfad, kein Wert der Datei in der Zeile).

```
{"aktionsname":"regel.geaendert","alt":"<64 hex>","antrag":null,"code":null,"ebene":"firma","ergebnis":"geaendert","fassung":2,"handelnd":"ps_00000000000000000000000000000b01","neu":"<64 hex>","pflicht":"mcp.notizen.freigabe","vorher":"<64 hex>","zeit":"2026-11-22T13:00:00.000Z","ziel":null,"zweiter":null}
{"aktionsname":"regel.abgelehnt","alt":"<64 hex>","antrag":null,"code":"ebenen.lockerung","ebene":"gruppe","ergebnis":"abgelehnt","fassung":2,"handelnd":"ps_00000000000000000000000000000b01","neu":"<64 hex>","pflicht":null,"vorher":"<64 hex>","zeit":"2026-11-22T13:00:00.000Z","ziel":"g-beispiel","zweiter":null}
```

| Feld | Wert |
|---|---|
| `aktionsname` | genau `regel.geaendert` oder `regel.abgelehnt` |
| `alt` | sha256 hex klein über RFC 8785 der gespeicherten Datei derselben Ebene und desselben Ziels; `null`, wenn es keine gibt |
| `antrag` | Kennung des Antrags `an-<laden_ms>-<n>` (Vertrag 6 Fassung 2), wenn die Änderung eine Bestätigung durch eine zweite Person brauchte; sonst `null` |
| `code` | `null` bei `regel.geaendert`; bei `regel.abgelehnt` der feste Code der Ablehnung (etwa aus Regelebenen Abschnitt 8), Schlüsselform wie in Abschnitt 1 |
| `ebene` | `firma`, `gruppe` oder `nutzer`; `null` nur bei `regel.abgelehnt`, wenn die eingereichte Datei keine dieser Ebenen nennt |
| `ergebnis` | `geaendert` bei `regel.geaendert`, `abgelehnt` bei `regel.abgelehnt` |
| `fassung` | genau `2` |
| `handelnd` | Pseudonym `^ps_[0-9a-f]{32}$` der Person, die die Änderung einreicht oder auslöst; aus der geprüften Anmeldung (Vertrag 9), nie aus einer Datei. Nur bei `regel.abgelehnt` mit `antrag` `null` auch der feste Ersatz `unbekannt`: ein abgelehnter Versuch, dessen Person kein Pseudonym hat (A135; Entscheid des Orchestrators, 17.12.2026). alt: nur ein Pseudonym |
| `neu` | sha256 hex klein über RFC 8785 der neuen Datei: bei `regel.geaendert` der geschriebenen, bei `regel.abgelehnt` der eingereichten; `null` nur bei `regel.abgelehnt`, wenn die eingereichte Datei kein lesbares JSON-Objekt ist (etwa `ebenen.json_ungueltig`, `ebenen.zu_gross`) |
| `pflicht` | Schlüssel der geänderten Pflicht, wenn genau eine Pflicht geändert wurde (Vorgang `pflicht.aendern` der Stelle); `null`, wenn eine ganze Datei eingereicht wurde |
| `vorher`, `zeit` | wie in Abschnitt 1 |
| `ziel` | Kennung der Gruppe bei `gruppe`; Pseudonym des Nutzers bei `nutzer` (nie seine Kontokennung, A12); `null` bei `firma`, und bei `regel.abgelehnt`, wenn die Datei kein gültiges Ziel nennt |
| `zweiter` | Pseudonym der zweiten Person, wenn `antrag` gesetzt ist; sonst `null` |

- **Geschlossene Form.** Genau diese vierzehn Felder, kein weiteres, für beide Aktionsnamen. Die Zeile nennt keinen Wert und keine Rolle aus der Datei, keinen Pfad und keinen Namen (A104); den alten und den neuen Inhalt belegen `alt` und `neu` als Prüfsumme (A27). Die Inhalte selbst liegen als Fassungen der Datei beim Speicher der Konsole (Regelebenen, OPEN 4).
- **Kopplungen.** `ergebnis` folgt aus `aktionsname`. `code` ist genau dann `null`, wenn die Regel geändert wurde. `antrag` und `zweiter` sind beide gesetzt oder beide `null`, und `zweiter` ist nie `handelnd`. `handelnd` `unbekannt` gibt es nur bei `regel.abgelehnt` ohne Antrag; die Zeile nennt dann weder Konto noch Namen (A12, A135). `ebene` `null` und `neu` `null` gibt es nur bei `regel.abgelehnt`; bei `ebene` `null` ist auch `ziel` `null`. Bei `firma` ist `ziel` immer `null`.
- **Wer schreibt was.** Die Stelle schreibt nur `regel.geaendert` mit `ebene` `firma` und `ziel` `null`; eine abgelehnte Pflichtänderung ergibt bei ihr `vorgang.abgelehnt` (Vertrag 6 Fassung 2). Die Prüfung von Regelebenen schreibt für jede Prüfung einer Datei eine Zeile, `regel.geaendert` oder `regel.abgelehnt` (A27, A135), mit `pflicht`, `antrag` und `zweiter` `null`, solange Regelebenen keine zweite Person kennt.
- **Admin-Bereich der Oberfläche (A195).** Stand 04.12.2026 (Entscheid des Vertragsinhabers nach A195). Ändert ein angemeldeter Admin einen Wert im Admin-Bereich der Oberfläche, geht die Änderung als neue Datei der Ebene durch die Prüfung von Regelebenen. Sie ergibt darum dieselbe Zeile wie jede andere Prüfung: `regel.geaendert` oder `regel.abgelehnt` in genau dieser Form, mit `handelnd` aus der geprüften Anmeldung des Admins. Ein Wert, den es nur auf der Ebene `firma` gibt, ergibt `ebene` `firma` und `ziel` `null`. `pflicht` bleibt `null`, auch wenn nur ein Schlüssel geändert wurde: Der Schlüssel steht nicht in der Zeile, die Änderung belegen `alt` und `neu` (A104). Eine eigene Zeilenart für die Oberfläche gibt es nicht, weil sich Form und Wirkung nicht vom Einreichen einer Datei unterscheiden.
- **Abgelehnter Versuch ohne Pseudonym (A135; Entscheid des Orchestrators, 17.12.2026).** Jeder abgelehnte Versuch einer Änderung
  ergibt eine Zeile `regel.abgelehnt`, auch wenn die Person kein Pseudonym hat (etwa ein Betrachter ohne Anmeldung im Dienst). Dann steht in
  `handelnd` der feste Ersatz `unbekannt`, nie ein Konto oder ein Name. Fälle in `faelle/regel.json`: „abgelehnt: Versuch ohne Pseudonym,
  handelnd unbekannt (A135)“ (gut), „geaendert mit handelnd unbekannt“ und „abgelehnt mit handelnd unbekannt und Antrag“ (beide
  `form_falsch`). Konstante `formate::kette::HANDELND_UNBEKANNT`. alt: Ein Versuch ohne Pseudonym ergab keine Zeile.
- **Lesen beim Start.** Die Hülle der Stelle liest die letzte Zeile `regel.geaendert` mit `ebene` `firma` über Abschnitt 5.7 (Filter `aktionsname` und `ebene`) und vergleicht `neu` mit der gelesenen Datei (Vertrag 6 Fassung 2, Abschnitt 5). Eine Zeile `regel.abgelehnt` zählt dafür nie.

**Bibliothek und Prüfen.** Stand 03.12.2026 (gebaut, Auftrag des Orchestrators). Die beiden Arten stehen im Register (Abschnitt 3) in der Gruppe „geschlossene Form, hier geprüft“. `kette pruefe` und `kette pruefe-quelle` melden `form_falsch`, wenn `aktionsname` `regel.geaendert` oder `regel.abgelehnt` ist und die Zeile nicht Fassung 2 ist, von der Form oben abweicht oder eine Kopplung verletzt (`regel_form` in `rust/crates/formate/src/kette/pruefen.rs`).
`anhaengen_zeile` und `anhaengen_zeilen` lehnen eine solche Zeile ab (`feld_ungueltig:zeile`, `zeile_ungueltig:form_falsch`).
Die Form im Einzelnen: genau die vierzehn Felder der Tabelle. `alt` ist 64 hex klein oder `null`. `neu` ist 64 hex klein, `null` nur bei `regel.abgelehnt`. `handelnd` ist ein Pseudonym, `pflicht` ein Schlüssel oder `null`, `code` bei `regel.abgelehnt` ein Schlüssel.
`antrag` hat die Form `^an-[0-9]{1,15}-[1-9][0-9]{0,9}$` (Vertrag 6 Fassung 2, Abschnitt 4). `ziel` ist bei `gruppe` eine Kennung (Regelebenen, Abschnitt 2), bei `nutzer` ein Pseudonym. Bei `regel.geaendert` mit `gruppe` oder `nutzer` steht `ziel` immer; bei `regel.abgelehnt` darf es dort `null` sein.
Alt (bis 03.12.2026): `kette pruefe` prüfte diese Zeilen nur als Kettenglieder der Fassung 2 (Kopf, Kanonik, `vorher`); die Arten standen in der Gruppe „angemeldet“.

**Sichtbare Fälle** in `faelle/regel.json` (Erzeuger `bau-faelle.mjs`), mit den Abschnitten `zeile`, `pruefe` und `anhaengen` wie bei `faelle/probelauf.json`.
`zeile`: 47 Objekte für das allgemeine Anhaengen in einen leeren Ordner, elf gültige und 36 abweichende; jede abweichende Zeile ist `feld_ungueltig:zeile`.
`pruefe`: dieselben 47 Zeilen am Schreiber vorbei in der Kette (grün oder `form_falsch`), dazu eine Kette aus drei Regelzeilen, ein von Hand geänderter Wert, eine Fassung 3, eine Zeile ohne `fassung` in einer Datei der Fassung 2 und der Fassung 1g, und zwei Fälle über `kette pruefe-quelle`.
`anhaengen`: das allgemeine Anhaengen einzelner Zeilen und das Anhaengen fertiger Zeilen, je mit einer abweichenden und einer gültigen Zeile.
In `faelle/letzte-zeile.json` tragen die Regelzeilen seit dem Bau die geschlossene Form; die Ebene `person` heißt dort `nutzer` (alt: freie Form mit `inhalt_sha256`).

### 6.7 Die Zeile „Modellweg Aufruf“

Stand 23.11.2026. Die Zeile `modellweg.aufruf` gehört Vertrag 8 (`rust/spec/modellweg/`, Abschnitte 8, 11 und 13.4): Er legt ihre Felder und die Kopplung der Werte fest, und der Schreiber steht im Crate `modellweg`.
Dieser Vertrag legt nur fest, **was der Prüfer der Kette von ihr verlangt**, damit eine fremde oder geänderte Zeile dieser Art die Prüfung rot macht (A102, A104).

**Geschlossene Form je Betriebsart.** `betriebsart` nennt die Form: `openai-lokal` hat 20 Felder, `kopf-einsetzen` 16 (Nachtrag A85, 04.12.2026). alt: „`openai-lokal` hat 15 Felder, `kopf-einsetzen` 16.“ Grund: Vertrag 8, Abschnitt 8a schreibt in `openai-lokal` die Kosten in Geld mit; ohne diese Form hängt der Schreiber keine Zeile mit Kosten an (Vertrag 8, OPEN 77, Entscheid des Orchestrators, 04.12.2026).

| Betriebsart | Felder |
|---|---|
| `openai-lokal` | `aktionsname`, `betriebsart`, `einheit`, `ergebnis`, `fassung`, `grund`, `host`, `kosten`, `modell`, `pfad`, `projekt`, `route`, `sitzung`, `startlast`, `status`, `token_aus`, `token_ein`, `vorher`, `waehrung`, `zeit` |
| `kopf-einsetzen` | dieselben ohne `modell`, `token_aus`, `token_ein`, dazu `kopf`, `methode`, `pfadregel`, `ziel` |

- `aktionsname` ist genau `modellweg.aufruf`, `fassung` die Zahl 2, `ergebnis` einer von `weitergereicht`, `abgelehnt`, `ziel_fehler`, `leck_gesperrt`.
- `route` und `sitzung` sind Schlüssel wie in Abschnitt 1; `grund` ist ein Schlüssel oder `null`.
- `status` ist eine Ganzzahl von 100 bis 599, `null` nur in `kopf-einsetzen`.
- `pfad` ist `null` oder ein Wert der Form aus Vertrag 8, Abschnitt 8: `*`, `/`, oder `/` und Segmente, die je `*` oder `[A-Za-z0-9._~-]+` sind, zusammen höchstens 512 Zeichen.
  So kann keine Abfrage, kein Fragment und keine Prozentkodierung in einer Kette stehen.
- `host` ist `null` oder ein Hostname der Zielliste: höchstens 253 Zeichen, mit Punkt, Labels aus `[a-z0-9-]` ohne Bindestrich am Rand, also klein und ohne Port.
  In `openai-lokal` ist er immer `null`: Diese Betriebsart hat genau ein Ziel aus ihrem Aufruf (Vertrag 8, Abschnitt 11).
- `modell` ist ein Text von 1 bis 128 Zeichen; `token_ein` und `token_aus` sind je eine Ganzzahl von 0 bis 4294967295 oder `null`.
- `ziel` ist ein Schlüssel oder `null`; `methode` eine der sieben bekannten oder `null`; `kopf` einer von `ersetzt`, `keiner`, `abgewiesen`, `halter` oder `null`;
  Nachtrag 25.11.2026: `halter` für ein gebundenes Ziel auf dem Halterweg (Vertrag 8, Abschnitt 13.4).
- **Kostenfelder in `openai-lokal` (Nachtrag A85, 04.12.2026).** `projekt` ist ein Schlüssel oder `null`. `startlast` ist ein Wahrheitswert; `true` nur bei `ergebnis` `weitergereicht` und `status` 200 bis 299. `kosten`, `waehrung` und `einheit` sind zugleich gesetzt oder zugleich `null`; gesetzt nur bei `weitergereicht` mit beiden Tokenfeldern als Zahl. `kosten` ist eine Ganzzahl von 0 bis 8589934590000000, `waehrung` folgt `^[A-Z]{3}$`, `einheit` ist eine Ganzzahl von 0 bis 9. Diese Kopplung prüft der Prüfer selbst, anders als die übrigen Felder: Eine Zeile, deren Kosten nicht zu ihren Tokens passen, zählte falsches Geld.
  `pfadregel` ist `null` oder ein Regelpfad (`/*`, oder Segmente `/[A-Za-z0-9._~-]+` ohne `.` und `..` mit einem `/*` am Ende), nie der Pfad einer Anfrage.
- **Ältere Zeilen** gelten weiter: in `openai-lokal` die Form mit 15 Feldern ohne die fünf Kostenfelder (Nachtrag A85, 04.12.2026); die fünf kommen nur zusammen und nur mit `pfad` und `host`. Ebenso die Zeilen ohne `pfad` und `host` (13 Felder in `openai-lokal`, 14 in `kopf-einsetzen`): Der Prüfer kennt für Fassung 2 keine Unterfassungen, und eine Kette, die vor dem 23.11.2026 geschrieben wurde, darf nicht rot werden.
  Es gelten genau diese zwei Formen: beide Felder da oder beide weg. Ein einzelnes von ihnen ist `form_falsch`. Ob die alte Form wegfällt, entscheidet das Projekt (Vertrag 8, OPEN 19).
- **Die Kopplung der Werte** (welches Ergebnis welchen Grund trägt, wann `pfad` gesetzt ist, dass `host` genau mit `ziel` steht) prüft der Schreiber in Vertrag 8, nicht dieser Prüfer. Er prüft die Form; die einzige Ausnahme sind die Kostenfelder oben.

**Prüfen.** `kette pruefe` und `kette pruefe-quelle` prüfen diese Form nach dem Schritt „`aktionsname` ist `ausgabe.gesperrt`“ aus Abschnitt 3, wie für `kanal.abgewiesen`:
Ist `aktionsname` `modellweg.aufruf` und die Zeile nicht Fassung 2 oder weicht sie von der Form oben ab, gilt `form_falsch`. `anhaengen_zeile` und `anhaengen_zeilen` lehnen eine solche Zeile ab (`feld_ungueltig:zeile`, `zeile_ungueltig:form_falsch`).

**Sichtbare Fälle** in `faelle/pruefe.json` (Erzeuger `bau-faelle.mjs`): eine Kette aus zwei Zeilen beider Betriebsarten (grün), eine alte Zeile ohne `pfad` und `host` (grün), eine Zeile mit nur einem der zwei Felder, eine mit einem Pfad samt Abfrage und eine mit einem zusätzlichen Feld (je `form_falsch`). Nachtrag A85: eine Zeile mit den fünf Kostenfeldern (grün), eine ohne Betrag (grün), und je `form_falsch` eine mit vier der fünf Felder, Kosten ohne Tokens, Kosten über der Grenze, Währung klein, `startlast` bei 401 und die Kostenfelder in `kopf-einsetzen`.

### 6.8 Die Zeilenarten der Entscheidungsstelle

Stand 23.11.2026 (Befund B2 des Reviews von Vertrag und Code). Die vier Zeilenarten `mcp.schreibaufruf`, `sitzung.gestartet`, `sitzung.abgelehnt` und `vorgang.abgelehnt` gehören Vertrag 6 (`rust/spec/stelle/README.md`, Abschnitte 7.1 bis 7.3): Er legt ihre Felder, ihre Werte und die Kopplung der Werte fest, und der Schreiber steht im Crate `stelle` (`src/zeile.rs`).
Dieser Vertrag legt nur fest, **was der Prüfer der Kette von ihnen verlangt**, damit eine fremde oder geänderte Zeile dieser Art die Prüfung rot macht (A102, A104, A12). Weicht Vertrag 6 vom Code ab, gilt Vertrag 6.
Alle vier Arten schreibt die Stelle in die Kette der Quelle `stelle`; jede ist Fassung 2 und trägt `fassung`, `vorher` und `zeit` wie in Abschnitt 1.

```
{"aktionsname":"mcp.schreibaufruf","anfrage":"mf-1795179540000-1","digest":"34b94b40…ba4ced","entscheidend":"ps_00000000000000000000000000000a01","ergebnis":"eingeloest","fassung":2,"person":"ps_00000000000000000000000000000001","server":"tickets","sitzung":"s-1","vorher":"e2bbd239…8070e1","werkzeug":"update","zeit":"2026-11-20T13:00:08.000Z","zeit_anfrage":"2026-11-20T13:00:01.000Z","zeit_entscheidung":"2026-11-20T13:00:05.000Z"}
{"aktionsname":"sitzung.gestartet","ergebnis":"gestartet","fassung":2,"grund":null,"harness":"claude","kunde":"k-beispiel","route":"cloud-beispiel","sitzung":"s-1","vorher":"0000…0000","zeit":"2026-11-20T13:00:00.000Z"}
{"aktionsname":"sitzung.abgelehnt","ergebnis":"abgelehnt","fassung":2,"grund":"start.route_unbekannt","harness":"claude","kunde":"k-beispiel","route":"cloud-fremd","sitzung":"s-1","vorher":"0000…0000","zeit":"2026-11-20T13:00:00.000Z"}
{"aktionsname":"vorgang.abgelehnt","anfrage":"mf-1795179540000-1","aufrufer":"hub","ergebnis":"abgelehnt","fassung":2,"grund":"stelle.bereits_eingeloest","vorgang":"mcp.einloesen","vorher":"a3874f23…2401","zeit":"2026-11-20T13:00:04.000Z"}
```

**`mcp.schreibaufruf`, vierzehn Felder** (Vertrag 6, Abschnitt 7.1): `aktionsname`, `anfrage`, `digest`, `entscheidend`, `ergebnis`, `fassung`, `person`, `server`, `sitzung`, `vorher`, `werkzeug`, `zeit`, `zeit_anfrage`, `zeit_entscheidung`.

| Feld | Wert |
|---|---|
| `aktionsname` | genau `mcp.schreibaufruf` |
| `anfrage` | Anfragekennung `^mf-[0-9]{1,15}-[1-9][0-9]{0,9}$` |
| `digest` | sha256 hex klein, 64 Zeichen |
| `entscheidend` | Pseudonym `^ps_[0-9a-f]{32}$` oder `null` |
| `ergebnis` | `eingeloest`, `abgelehnt`, `abgelaufen` oder `ohne_freigabe` |
| `person` | Pseudonym `^ps_[0-9a-f]{32}$`, nie `null` |
| `server`, `sitzung` | Schlüssel wie in Abschnitt 1; `sitzung` seit dem 17.12.2026 auch `null`, nur bei `server` `brain` (Nachtrag unten). alt: nur Schlüssel |
| `werkzeug` | Werkzeugname `^[A-Za-z0-9][A-Za-z0-9._-]{0,127}$` |
| `zeit_anfrage` | Zeit im Muster aus Abschnitt 1 |
| `zeit_entscheidung` | Zeit im Muster aus Abschnitt 1 oder `null` |

**Nachtrag 17.12.2026 (Entscheid des Orchestrators, 17.12.2026, nach dem Gegenlesen durch den Inhaber dieses Vertrags): `ohne_freigabe` mit der Person selbst und `sitzung` `null` beim Server `brain`.** Die Zeile hat kein Feld für die Art des Aufrufers. Sie trennt daher die Arten `brain` und `brain_mensch` nicht; das leistet die Stelle über die Art, die `peerkanal` misst (Vertrag 6, Abschnitt 14.1). Der Prüfer erkennt die Art nicht. Er verlangt die engste Bindung, die die Zeile hergibt: (1) `ohne_freigabe` darf ein `entscheidend` nur tragen, wenn `server` `brain` ist, `entscheidend` gleich `person` ist und `zeit_entscheidung` gleich `zeit_anfrage` ist; sonst trägt `ohne_freigabe` keinen Entscheidenden. (2) `sitzung` darf `null` nur bei `server` `brain` sein, dann für jedes `ergebnis`; sonst ist `sitzung` ein Schlüssel. Grund: Nach Vertrag 6, Fassung 2, Abschnitt 4.3 senkt beim Menschenweg der Mensch selbst und steht als `entscheidend` in der Zeile, und `brain_mensch` fragt ohne Sitzung. alt: `sitzung` war immer ein Schlüssel, und `ohne_freigabe` nannte nie einen Entscheidenden. Fälle in `faelle/stellezeilen.json`: `schreibaufruf ohne_freigabe beim Server brain …`, `schreibaufruf eingeloest beim Server brain ohne Sitzung` und die Gegenformen (anderer Server, andere Person, andere Zeit, `sitzung` `null` bei anderem Server, `sitzung` als Nicht-Schlüssel). Mutanten des Modells: S5 bis S8 in `bau-faelle.mjs`.

**`sitzung.gestartet` und `sitzung.abgelehnt`, je zehn Felder** (Vertrag 6, Abschnitt 7.2): `aktionsname`, `ergebnis`, `fassung`, `grund`, `harness`, `kunde`, `route`, `sitzung`, `vorher`, `zeit`.

| Feld | Wert |
|---|---|
| `aktionsname` | genau `sitzung.gestartet` oder `sitzung.abgelehnt` |
| `ergebnis` | `gestartet` bei `sitzung.gestartet`, `abgelehnt` bei `sitzung.abgelehnt` |
| `grund` | `null` bei `sitzung.gestartet`; bei `sitzung.abgelehnt` der Code der Ablehnung in Schlüsselform (`start.*` aus Vertrag 1 oder ein `stelle.*`-Code aus Vertrag 6, Abschnitt 8) |
| `harness`, `kunde`, `route`, `sitzung` | je ein Schlüssel wie in Abschnitt 1 oder `null` |

**`vorgang.abgelehnt`, neun Felder** (Vertrag 6, Abschnitt 7.3): `aktionsname`, `anfrage`, `aufrufer`, `ergebnis`, `fassung`, `grund`, `vorgang`, `vorher`, `zeit`.

| Feld | Wert |
|---|---|
| `aktionsname` | genau `vorgang.abgelehnt` |
| `anfrage` | Anfragekennung wie oben, seit dem 18.12.2026 auch eine Antragskennung der Einsicht `^an-[0-9]{1,15}-[1-9][0-9]{0,9}$` (Vertrag 6, Fassung 2, Abschnitt 7), oder `null`. alt: nur die Anfragekennung oder `null` |
| `aufrufer` | `kern`, `hub`, `mensch`, `agent`, `takt` oder `unbekannt` (Vertrag 6, Abschnitt 3), seit dem 16.12.2026 auch `brain`, `brain_mensch` und `hersteller` (Vertrag 6, Fassung 2, Abschnitt 3; Nachtrag `rust/spec/stelle/fassung2/pseudonym/README.md`), seit dem 18.12.2026 auch `konsole` (Vertrag 6, Fassung 2, Abschnitt 15). alt: nur die sechs Arten von Fassung 1; bis 18.12.2026 ohne `konsole` |
| `ergebnis` | genau `abgelehnt` |
| `grund` | Code der Ablehnung in Schlüsselform |
| `vorgang` | `mcp.anfragen`, `mcp.entscheiden`, `mcp.einloesen`, `mcp.offene`, `mcp.stand`, `ablauf.pruefen`, `person.pseudonym`, `worker.anfordern` oder `entwurf.abnehmen` (Vertrag 6, Abschnitte 4, 14 und 16; `person.pseudonym` und `worker.anfordern` seit dem Nachtrag vom 27.11.2026, `entwurf.abnehmen` seit dem 08.12.2026), seit dem 18.12.2026 auch `einsicht.anfragen`, `antrag.bestaetigen`, `antrag.ergebnis` und `antrag.offene` (Vertrag 6, Fassung 2, Abschnitt 4.6). alt: ohne die vier Vorgänge der Einsicht. Der Name `sitzung.starten` steht hier nie: Eine abgelehnte Startanfrage heißt `sitzung.abgelehnt` |

- **Geschlossene Form.** Genau die genannten Felder je Art, kein weiteres. Ein Zusatzfeld lehnt der Prüfer ab, auch `vorschau`, `argumente`, ein Feld mit einem Personennamen und ein Feld mit einem Pfad (A12, A104). Ein fehlendes Feld lehnt er ebenso ab. Die Zeile nennt kein Argument, keine Vorschau, keinen Namen und keinen Pfad; die Person steht nur als Pseudonym, ein Argument nur als `digest` (Vertrag 6, Abschnitt 7).
- **Kopplungen, die der Prüfer prüft.** `ergebnis` folgt aus `aktionsname` bei den drei Arten mit festem Ergebnis. Bei `mcp.schreibaufruf` sind `entscheidend` und `zeit_entscheidung` beide gesetzt oder beide `null`; `eingeloest` und `abgelehnt` tragen einen Entscheidenden, `ohne_freigabe` trägt keinen, seit dem 17.12.2026 außer der Person selbst zur Zeit der Anfrage beim Server `brain` (Nachtrag oben; alt: nie einen), und `abgelaufen` darf beides sein (Vertrag 6, Abschnitt 7.1). Bei den Sitzungszeilen ist `grund` genau dann `null`, wenn die Sitzung gestartet ist.
- **Was der Prüfer nicht prüft.** Dass genau eine Zeile je Anfrage steht, die Reihenfolge der Zeilen eines Ereignisses (Vertrag 6, Abschnitt 7.4), die Zuordnung eines Codes zu einer Stufe und dass alle vier Werte der Sitzungszeile bei einer nicht lesbaren Startdatei `null` sind. Das prüft der Schreiber in Vertrag 6, nicht dieser Prüfer. Er prüft die Form.

**Prüfen.** `kette pruefe` und `kette pruefe-quelle` prüfen diese Formen nach dem Schritt „`aktionsname` ist `ausgabe.gesperrt`“ aus Abschnitt 3, wie für `kanal.abgewiesen`:
Ist `aktionsname` eine der vier Arten und die Zeile nicht Fassung 2 oder weicht sie von der Form oben ab, gilt `form_falsch`. `anhaengen_zeile` und `anhaengen_zeilen` lehnen eine solche Zeile ab (`feld_ungueltig:zeile`, `zeile_ungueltig:form_falsch`).

**Sichtbare Fälle** in `faelle/stellezeilen.json` (Erzeuger `bau-faelle.mjs`), Abschnitte `pruefe` und `anhaengen`: je Zeilenart ein gültiger Fall, ein Fall mit einem Zusatzfeld (`vorschau` oder `argumente`) und ein Fall mit einem fehlenden Feld, dazu die Kopplungen und eine Kette aus Zeilen aller vier Arten.

**Nachtrag 16.12.2026: die Arten der Fassung 2 in `aufrufer`.** Vertrag 6 öffnet `person.pseudonym` für `brain_mensch`; eine Ablehnung dieser Art braucht eine gültige Zeile, sonst schreibt die Stelle keine und antwortet `stelle.protokoll_fehler`. Darum nennt `aufrufer` auch die drei Arten der Fassung 2 (`brain`, `brain_mensch`, `hersteller`). Die Form bleibt sonst gleich: neun Felder, `aufrufer` nur aus der geschlossenen Liste, kein Name einer Person.
Code: `AUFRUFER_STELLE` in `rust/crates/formate/src/kette/pruefen.rs`, Unit-Test `die_ablehnung_nennt_auch_die_arten_der_fassung_2`.
**Sichtbare Fälle** in `faelle/pruefe.json`, angehängt hinter die bestehenden Fälle (die alten Fälle bleiben Byte für Byte gleich): je eine gültige Ablehnung von `brain_mensch` (an der Grenze der Pseudonyme, mit ungültiger Eingabe, mit Anfragekennung), von `brain` und von `hersteller`; die Nachbarnamen `brain-mensch`, `Brain_mensch`, `brainmensch`, `braind`, `hersteller.zugang` und `bm-anna` (`form_falsch`); ein Zusatzfeld `kennung` (`form_falsch`); eine Kette aus Ablehnungen von `kern`, `brain_mensch` und `hersteller` (grün) und dieselbe Kette mit von Hand geändertem Aufrufer in Zeile 2 (`kette_gebrochen`).
**Mutant des Modells** (zur Gegenprobe; `STELLE_MUTANT=S4 node bau-faelle.mjs` bricht ab, ohne die Variable bleibt die Ausgabe gleich): S4 kennt in `aufrufer` nur die sechs Arten von Fassung 1.
**Nachtrag 17.12.2026: die Mutanten S1 bis S8 im Tor** (Entscheid des Orchestrators, 17.12.2026; alt: Gegenprobe von Hand). `gegenprobe.sh` startet den Erzeuger in einer Kopie unter `mktemp` einmal ohne Mutant und einmal je Mutant, den es in `bau-faelle.mjs` findet. Ohne Mutant muss der Lauf mit 0 enden. Jeder Mutant muss den Erzeuger an einem sichtbaren Fall anhalten, mit Exit ungleich 0 und einer Zeile `Error: … Absicht …`. Fehlt einer von S1 bis S8 im Modell, ist das rot. `gates.sh vertraege` ruft das Skript als Schritt `gegenprobe` auf, wie für jeden Vertrag mit einer `gegenprobe.sh`.

**Nachtrag 18.12.2026: die Einsicht in `vorgang.abgelehnt`.** Vertrag 6, Fassung 2, Abschnitte 4.6 und 15, führt die Art `konsole` und die vier Vorgänge `einsicht.anfragen`, `antrag.bestaetigen`, `antrag.ergebnis` und `antrag.offene` ein. Eine Ablehnung dieser Vorgänge oder dieser Art braucht eine gültige Zeile, sonst schreibt die Stelle keine und antwortet `stelle.protokoll_fehler` statt mit dem Code der Ablehnung. Darum nennt `aufrufer` auch `konsole`, `vorgang` auch die vier Vorgänge, und `anfrage` trägt auch die Antragskennung `an-…` (Vertrag 6, Fassung 2, Abschnitt 7: die Kennung `mf-` oder `an-` der Eingabe). Die Form bleibt sonst gleich: neun Felder, `aufrufer` und `vorgang` nur aus den geschlossenen Listen, kein Name einer Person.
Code: `AUFRUFER_STELLE` und `VORGAENGE_STELLE` in `rust/crates/formate/src/kette/pruefen.rs`, Unit-Test `die_ablehnung_nennt_auch_die_einsicht`.
**Sichtbare Fälle** in `faelle/pruefe.json`, angehängt hinter die bestehenden Fälle (die alten Fälle bleiben Byte für Byte gleich): gültige Ablehnungen von `konsole` und `brain_mensch` bei jedem Vorgang der Einsicht, mit und ohne Antragskennung, und von `konsole` bei `mcp.stand` mit Anfragekennung; die Nachbarformen `Konsole`, `konsole.`, `stelle-konsole` in `aufrufer`, `einsicht.export`, `antrag.anfragen`, `protokoll.einsicht` in `vorgang` und `an-1795179540000-0`, `an-x-1`, `an-1795179540000`, `aq-1795179540000-1` in `anfrage` (`form_falsch`); eine Kette aus drei Ablehnungen der Einsicht (grün) und dieselbe Kette mit von Hand geändertem Vorgang in Zeile 2 (`kette_gebrochen`).
**Mutanten des Modells** (zur Gegenprobe; `STELLE_MUTANT=S9`, `S10` oder `S11` bricht `node bau-faelle.mjs` ab, ohne die Variable bleibt die Ausgabe gleich): S9 kennt `konsole` nicht, S10 kennt die Vorgänge der Einsicht nicht, S11 nimmt in `anfrage` nur `mf-`.

**Nachtrag 21.12.2026: Pflicht und Herstellerzugang in `vorgang.abgelehnt`.** Vertrag 6, Fassung 2, Abschnitte 4.1 und 4.5, führt die
Vorgänge `pflicht.aendern`, `hersteller.gewaehren`, `hersteller.beenden` und `hersteller.zugriff` ein (gebaut im Kern der Stelle,
Vertrag 6, Abschnitt 23). Eine Ablehnung braucht eine gültige Zeile, sonst schreibt die Stelle keine und antwortet
`stelle.protokoll_fehler` statt mit dem Code der Ablehnung. Darum nennt `vorgang` auch diese vier Vorgänge, und `anfrage` trägt auch
die Zugangskennung `^hz-[0-9]{1,15}-[1-9][0-9]{0,9}$` (Vertrag 6, Fassung 2, Abschnitt 7: die Kennung `zugang` der Eingabe). Die Form
bleibt sonst gleich: neun Felder, `aufrufer` und `vorgang` nur aus den geschlossenen Listen.
Code: `VORGAENGE_STELLE` und `vorgang_form` in `rust/crates/formate/src/kette/pruefen.rs`, Unit-Test
`die_ablehnung_nennt_herstellerzugang_und_pflicht`. Die Zeilen dieser Vorgänge selbst stehen in Abschnitt 6.18.
**Sichtbare Fälle** in `faelle/pruefe.json`, angehängt hinter die bestehenden Fälle (die alten Fälle bleiben Byte für Byte gleich):
gültige Ablehnungen bei jedem der vier Vorgänge, mit und ohne Zugangskennung; die Nachbarformen `hz-1795179540000-0`, `hz-x-1`,
`hz-1795179540000`, `hy-1795179540000-1` in `anfrage` und `hersteller.zugang`, `pflicht.aenderung`, `hersteller.entziehen` in
`vorgang` (`form_falsch`).
**Mutanten des Modells:** S12 kennt die vier Vorgänge nicht, S13 nimmt in `anfrage` kein `hz-`.

### 6.9 Die Zeile „Übergabe an den Harness“

Stand 28.11.2026 (Entscheid des Orchestrators, 28.11.2026; schließt OPEN 42 von Vertrag 1). Bei einem Start soll man ohne Mitlesen des Prozesses sehen, welches Modell und welcher Effort an den Harness gingen.
„Lauf starten“ (Vertrag 1, Schritt 8) schreibt dafür vor der Übergabe an das Trampolin genau eine Zeile. Seine Standardfehlerausgabe bleibt bei einem Start mit exec leer (Vertrag 1, Abschnitt „stderr-Zeile und Kindende“). Anforderungen: A102 (Kette), A104 (kein Pfad, kein Prompt, keine Umgebung).

```
{"aktionsname":"lauf.harness","argv":"copilot --model claude-sonnet-5.5 --reasoning-effort none --disable-builtin-mcps --additional-mcp-config --session-id","effort":"none","ergebnis":"vor_uebergabe","fassung":2,"harness":"copilot","modell":"claude-sonnet-5.5","route":"cloud-beispiel","sitzung":"s-2","vorher":"<64 hex>","zeit":"<Zeit im Muster aus Abschnitt 1>"}
```

| Feld | Wert |
|---|---|
| `aktionsname` | genau `lauf.harness` |
| `argv` | Auszug des argv des Harness (`harness::argv_auszug`, Crate `lauf`): der Name des Harness, jeder Optionsname (`--x`, von `--x=<wert>` nur `--x`) und nur die Werte von `--model` und der Effort-Option des Harness (`--reasoning-effort`, `--effort`, `--thinking`; `opencode` hat keine). Jeder andere Wert fehlt: kein Pfad, keine Kennung einer Sitzung, kein Prompt, kein freier Wert |
| `effort` | der weitergegebene Effort (Vertrag 1, Abschnitt „Effort immer ausdrücklich“, `start::effort`) oder `null` ohne einen; bei `opencode` der Wert in `options.reasoningEffort`, der nicht im argv steht |
| `ergebnis` | genau `vor_uebergabe`: Die Zeile steht vor der Übergabe. Ob das exec des Trampolins danach gelingt, sagt sie nicht (Vertrag 1, Schritt 8, Quelle 2 von `lauf.harness_fehlt`) |
| `fassung` | genau `2` |
| `harness` | Name des Harness aus der Startdatei (`claude`, `copilot`, `pi`, `opencode`) |
| `modell` | Modell aus der Startdatei (Zeichenregel von Vertrag 1) |
| `route`, `sitzung` | Schlüssel der Route und Kennung der Sitzung aus der Startdatei, Form wie in Abschnitt 1 |
| `vorher`, `zeit` | wie in Abschnitt 1 |

- **Geschlossene Form.** Genau diese elf Felder. Die Zeile trägt keine Umgebung, keinen Pfad, keinen Arbeitsordner, keinen Kunden und keinen Wert einer anderen Option.
- **Quelle.** Die Zeile steht in der Kette `gateway` im Protokollordner der eigenen Konfiguration (`protokoll` in `lauf.json`), neben den Zeilen `modellweg.aufruf` derselben Sitzung (Abschnitt 6.7). Eine eigene Quelle hätte eine Änderung der Liste in `abschnitt` gebraucht (Abschnitt 2).
  Der Schreiber ist `formate::kette::anhaengen_zeile` (Abschnitt 5.3); die Zeit nimmt „Lauf starten“ unmittelbar davor von der Uhr.
- **Menge.** Genau eine Zeile je Start, der die Übergabe erreicht, als letzter Schritt nach dem Start des Wächters. Ein Start, der vorher endet, schreibt keine.
- **Schreibfehler: fail closed.** Wie bei der Zeile von `werkbank-ordnermarke` (Abschnitt 6.4) gibt es ohne die Zeile keine Übergabe. Scheitert die Uhr oder das Anhängen, endet „Lauf starten“ mit Exit 73 und `lauf.protokoll: Protokollzeile nicht schreibbar` (Vertrag 1, Schritt 8) und beendet die Kinder wie bei jedem Fehler nach Schritt 7. Eine teilweise Zeile entsteht nicht (Abschnitt 5.3, Schritt 8c).
  Code: `rust/crates/lauf/src/ablauf.rs`, Funktion `argv_protokollieren`.

**Prüfen.** Stand 03.12.2026 (Entscheid des Orchestrators; schließt OPEN 43 von Vertrag 1). Die Art steht im Register (Abschnitt 3) in der Gruppe „geschlossene Form, hier geprüft“. `kette pruefe` und `kette pruefe-quelle` prüfen die Zeile nach dem Schritt „`aktionsname` ist `ausgabe.gesperrt`“ aus Abschnitt 3 in dieser Form (`harness_form` in `rust/crates/formate/src/kette/pruefen.rs`):
genau die elf Felder der Tabelle; `harness` einer der vier Namen; `modell` 1 bis 128 Zeichen aus `[A-Za-z0-9._:/@+-]`, `null` nur bei `copilot`; `effort` `^[a-z]{1,16}$` oder `null`; `route` und `sitzung` Schlüssel. `argv` beginnt mit dem Namen des Harness; danach folgen, je durch ein Leerzeichen getrennt, nur Optionsnamen `^--[A-Za-z0-9][A-Za-z0-9-]*$`. Ein Wert steht nur direkt nach `--model` (Form von `modell`) und nach der Effort-Option des Harness (`--effort` bei `claude`, `--reasoning-effort` bei `copilot`, `--thinking` bei `pi`; Form von `effort`); diese Optionen verlangen ihren Wert. Weicht die Zeile davon ab oder ist sie nicht Fassung 2, gilt `form_falsch`; `anhaengen_zeile` lehnt eine solche Zeile ab (`feld_ungueltig:zeile`), und der Start endet mit `lauf.protokoll`.
Der Prüfer koppelt die Werte im `argv` nicht an `modell` und `effort`: `opencode` trägt das Modell mit Anbieter im `argv`, und `weglassen` steht in `effort`, aber nicht im `argv`. Die Kopplung gehört dem Schreiber in `lauf`.
Alt (bis 03.12.2026): Die Art stand in der Gruppe „angemeldet“; `kette pruefe` prüfte die Zeile nur als Kettenglied der Fassung 2, die Form prüften der Schreiber und die Fälle von Vertrag 1.

**Sichtbare Fälle** in `faelle/pruefe.json` (Erzeuger `bau-faelle.mjs`): die Zeile des Schreibers (grün), `copilot` ohne Modell (grün), eine freie Form, ein Arbeitsordner als Zusatzfeld, eine Kennung der Sitzung im `argv`, `claude` ohne Modell, ein unbekannter Harness und `ergebnis` `ok` (je `form_falsch`).

**Fälle.** Vertrag 1, `rust/spec/start/erwartet/aufruf-f2-*` und `aufruf-effort-*` mit dem Schlüssel `harness_zeile` (genau eine Zeile dieser Art mit diesen Werten, kein Pfad der Testwelt in der Kette); `aufruf-harness-zeile-protokoll-fehlt` (Protokollordner unbrauchbar: 73, keine Zeile, Kinder beendet). Dazu die Unit-Tests in `rust/crates/lauf/src/ablauf/tests.rs` (Prompt-Text, Pfad und Kennung einer Sitzung fehlen in der Zeile; eine unvollständige letzte Zeile bleibt unverändert).

### 6.10 Die Zeilen „Firmenvorgabe geladen“ und „Firmenvorgabe abgelehnt“

Stand 04.12.2026 (Entscheid des Vertragsinhabers; Lücke gemeldet vom Eigentümer des Vertrags Regelebenen am 04.12.2026). Die Werte der Firmenvorgabe (Vertrag Regelebenen, Abschnitt 15.12.6) kommen nicht über `setzen` (Abschnitt 15.6 dort) und ergaben darum bisher keine Zeile. Ein Admin-Schalter, den die Firma über die Firmenvorgabe ändert, etwa das Abschalten von `export_tor.entwurf_sperrt` (Vertrag `export-tor`), muss aber in der Kette stehen (Entscheid des Orchestrators, 04.12.2026: Das Abschalten schreibt eine Zeile in die Kette). Diese Zeilen schließen die Lücke.
Anforderungen: A27 (alter und neuer Wert als Prüfsumme), A102 (Kette), A104 (kein Name, kein Pfad, kein Wert der Datei in der Zeile).

```
{"aktionsname":"vorgabe.geladen","alt":"<64 hex>","code":null,"ergebnis":"geladen","fassung":2,"neu":"<64 hex>","vorher":"<64 hex>","zeit":"2026-12-04T13:00:00.000Z"}
{"aktionsname":"vorgabe.abgelehnt","alt":"<64 hex>","code":"ebenen.json_ungueltig","ergebnis":"abgelehnt","fassung":2,"neu":null,"vorher":"<64 hex>","zeit":"2026-12-04T13:00:00.000Z"}
```

| Feld | Wert |
|---|---|
| `aktionsname` | genau `vorgabe.geladen` oder `vorgabe.abgelehnt` |
| `alt` | `neu` der letzten Zeile `vorgabe.geladen` derselben Quelle (gelesen nach Abschnitt 5.7); `null`, wenn es keine gibt |
| `code` | `null` bei `vorgabe.geladen`; bei `vorgabe.abgelehnt` der feste Code, mit dem der Lader die Firmenvorgabe ablehnt (Vertrag Regelebenen, Abschnitt 8 und 15.12.6), Schlüsselform wie in Abschnitt 1 |
| `ergebnis` | `geladen` bei `vorgabe.geladen`, `abgelehnt` bei `vorgabe.abgelehnt` |
| `fassung` | genau `2` |
| `neu` | sha256 hex klein über RFC 8785 der ganzen gelesenen Firmenvorgabe, also einschließlich des Felds `werte` (Vertrag Regelebenen, Abschnitt 15.12.6); `null` nur bei `vorgabe.abgelehnt`, wenn die Datei kein lesbares JSON-Objekt ist |
| `vorher`, `zeit` | wie in Abschnitt 1 |

- **Geschlossene Form.** Genau diese acht Felder, kein weiteres, für beide Aktionsnamen. Es gibt kein Feld `handelnd`: Die Firmenvorgabe legt die IT der Firma als Datei ab, nicht eine angemeldete Person über die Konsole. Wer die Datei geändert hat, belegt das Verfahren der Firma, nicht diese Zeile. Die Zeile nennt keinen Schlüssel, keinen Wert, keinen Pfad und keinen Namen (A104); welcher Schalter sich geändert hat, zeigt der Vergleich der Fassungen über `alt` und `neu`.
- **Kopplungen.** `ergebnis` folgt aus `aktionsname`. `code` ist genau dann `null`, wenn `aktionsname` `vorgabe.geladen` ist. `neu` `null` gibt es nur bei `vorgabe.abgelehnt`. Bei `vorgabe.geladen` ist `neu` nie gleich `alt`.
- **Wer schreibt wann.** Der Teil, der die Firmenvorgabe lädt (Vertrag Regelebenen, Abschnitt 15.12.6, Folgebau im Dienst), schreibt beim Start und bei jedem erneuten Laden genau dann eine Zeile, wenn sich das Ergebnis von der letzten Zeile dieser beiden Arten unterscheidet: `vorgabe.geladen`, wenn die Prüfsumme der gültigen Datei eine andere ist als `neu` der letzten Zeile `vorgabe.geladen`; `vorgabe.abgelehnt`, wenn die Datei abgelehnt wird und die letzte Zeile der beiden Arten nicht schon dieselbe Ablehnung mit demselben `code` und demselben `neu` ist. Ein unveränderter Neustart schreibt also nichts. Ändert die IT nur einen Wert in `werte`, etwa `export_tor.entwurf_sperrt` von `true` auf `false`, ändert sich die Prüfsumme der ganzen Datei; das ergibt eine Zeile `vorgabe.geladen`. Im Pilot ist das der einzige Weg, die Sperre durch einen Entwurf abzuschalten. Die freien Zeilen auf stderr, die der Dienst heute beim Laden schreibt, ersetzen diese Zeile nicht. Die Zeile steht vor der Wirkung: Kann sie nicht geschrieben werden, gilt die neue Firmenvorgabe nicht, und es bleibt der vorige Stand (fail closed, wie Abschnitt 2).
- **Quelle.** Stand 04.12.2026 (Entscheid des Vertragsinhabers, abgestimmt mit dem Eigentümer des Vertrags Regelebenen). Beide Arten stehen in einer eigenen Quelle `vorgabe`, die nur diese zwei Arten enthält. `vorgabe` ist damit die sechste Quelle neben `gateway`, `stelle`, `brain`, `halter` und `ordnermarke`; die Dateien heißen `vorgabe-<JJJJ-MM>.jsonl`, Monate und Anker nach Abschnitt 5 (`vorgabe.anker.jsonl`). Grund: „die letzte Zeile dieser beiden Arten“ ist so die letzte Zeile der Quelle (Abschnitt 5.7 mit leerem Filter), und ein Bruch in einer anderen Kette, etwa `gateway`, sperrt das Laden der Firmenvorgabe nicht. Der Ordner ist der Protokollordner des Dienstes, derselbe wie `protokoll` in `lauf.json`; der Dienst bekommt ihn über den Schlüssel `lauf.protokoll` seiner Startdatei. Fehlt der Ordner oder scheitert das Schreiben, gilt die Firmenvorgabe nicht (fail closed). Eine andere Zeilenart in der Quelle `vorgabe` ist ein Fehler des Schreibers; der Prüfer meldet sie mit `form_falsch`, sobald die beiden Arten in die Gruppe „geschlossene Form, hier geprüft“ kommen.
- **Lesen beim Start.** Wer wissen will, ob die gelesene Firmenvorgabe der zuletzt geladenen entspricht, liest die letzte Zeile `vorgabe.geladen` der Quelle `vorgabe` über Abschnitt 5.7 (Filter `aktionsname`) und vergleicht `neu`. alt: „… liest die letzte Zeile `vorgabe.geladen` über Abschnitt 5.7 (Filter `aktionsname`) …“
- **Verhältnis zu 6.6.** `regel.geaendert` und `regel.abgelehnt` bleiben die Zeilen für Dateien, die über `setzen` geprüft werden. Die Firmenvorgabe ist keine solche Datei; sie bekommt darum eigene Aktionsnamen statt eines weiteren Werts von `ebene`. Ändert ein angemeldeter Admin eine Admin-Option im Admin-Bereich der Oberfläche (A195), gilt 6.6 mit `handelnd`, nicht dieser Abschnitt. `vorgabe.geladen` und `vorgabe.abgelehnt` gelten nur für das Laden der Datei, die die IT der Firma ablegt.

**Bibliothek und Prüfen.** Noch nicht gebaut. Bis zum Bau des Schreibers stehen beide Arten im Register (Abschnitt 3) in der Gruppe „angemeldet, Form noch nicht geprüft“; `kette pruefe` prüft sie bis dahin nur als Kettenglieder der Fassung 2. Mit dem Bau kommen sie in die Gruppe „geschlossene Form, hier geprüft“, mit einer Formprüfung nach dem Muster von `regel_form` und mit Fällen in `faelle/pruefe.json`: beide Arten gültig; jedes fehlende Feld; ein zusätzliches Feld `handelnd` oder `schluessel`; `code` bei `vorgabe.geladen`; `neu` gleich `alt` bei `vorgabe.geladen`; `neu` `null` bei `vorgabe.geladen`; ein Code, der nicht die Schlüsselform hat.

### 6.11 Die Zeilen des Freigabe-Ankers

Stand 08.12.2026 (Bau des Freigabe-Ankers, Schnitt 2; Vorschlag in `rust/spec/freigabe-anker/README.md`, Abschnitt 13). Der Anker-Dienst und der Ausroller schreiben drei Arten in je eine eigene Kette. Der Vertrag des Ankers legt fest, wann eine Zeile entsteht; dieser Abschnitt legt fest, was der Prüfer der Kette von ihr verlangt.
Anforderungen: A102 (Kette), A12 (Personen nur als Pseudonym), A104 (keine Begründung, kein Pfad, kein Name in der Zeile).

```
{"aktion":"ausrollen","aktionsname":"kern.bestaetigt","begruendung_sha256":"<64 hex>","ergebnis":"bestaetigt","fassung":2,"handelnd":"orchestrator","kennung":"as-1799999000000-1","kern_fassung":42,"paket_sha256":"<64 hex>","person":null,"quelle":"<40 hex>","vorher":"<64 hex>","zeit":"2026-12-08T10:00:00.000Z"}
{"aktion":"zurueck","aktionsname":"kern.ausgerollt","alt_paket_sha256":"<64 hex>","ergebnis":"ausgerollt","fassung":2,"kennung":"as-1799999000000-2","kern_fassung":40,"paket_sha256":"<64 hex>","vorher":"<64 hex>","zeit":"2026-12-08T10:00:00.000Z"}
{"aktionsname":"kern.abgelehnt","code":"anker.rueckschritt","ergebnis":"abgelehnt","fassung":2,"kennung":null,"stelle":"dienst","vorgang":"kern.bestaetigen","vorher":"<64 hex>","zeit":"2026-12-08T10:00:00.000Z"}
```

- **Geschlossene Form.** `kern.bestaetigt` hat genau 13 Felder, `kern.ausgerollt` genau 10, `kern.abgelehnt` genau 9, je wie im Beispiel. Alle sind Fassung 2 mit `vorher` und `zeit` wie in Abschnitt 1.
- **Werte.** `aktion` ist `ausrollen` oder `zurueck`. `kern_fassung` ist eine ganze Zahl ab 1. `paket_sha256`, `alt_paket_sha256` und `begruendung_sha256` sind 64 hex klein. `quelle` ist ein Commit mit 40 oder 64 hex klein. `kennung` hat die Form `^as-[0-9]{1,20}-[0-9]{1,20}$`; bei `kern.abgelehnt` darf sie `null` sein. `code` hat die Form `^anker\.[a-z_]{1,40}$`. `stelle` ist `dienst` oder `ausroller`. `vorgang` ist `kern.bestaetigen`, `kern.zurueck`, `kern.abbrechen` oder `ausrollen`.
- **Kopplungen.** `ergebnis` folgt aus `aktionsname`. Bei `kern.bestaetigt` ist `handelnd` `orchestrator` mit `person` `null`, oder `mensch` mit einem Pseudonym `^ps_[0-9a-f]{32}$` in `person`.
- **Quellen.** Der Dienst schreibt in die Quelle `anker` (Ordner `protokoll` des Dienstes, Dateien 0644), der Ausroller in die Quelle `ausrollen` (eigener Ordner unter root). Beide Quellen enthalten nur diese drei Arten; der Prüfer koppelt die Art aber nicht an die Quelle. Monate und Anker nach Abschnitt 5 (`anker.anker.jsonl`, `ausrollen.anker.jsonl`).
- **Nicht gebunden.** Der Prüfer vergleicht `kennung`, `paket_sha256` und `kern_fassung` nicht zwischen den beiden Ketten. Das Gegenlesen über beide Ketten gehört dem Anker.

**Bibliothek und Prüfen.** Gebaut 08.12.2026 (`anker_form` in `rust/crates/formate/src/kette/ankerzeilen.rs`). `kette pruefe` und `kette pruefe-quelle` melden `form_falsch`, wenn `aktionsname` eine der drei Arten ist und die Zeile nicht Fassung 2 ist oder von der Form oben abweicht. `anhaengen_zeile` und `anhaengen_zeilen` lehnen eine solche Zeile ab (`feld_ungueltig:zeile`). Eine unbekannte Quelle bleibt `feld_ungueltig:quelle`, eine Art außerhalb des Registers bleibt `form_falsch`.

**Fälle.** Die Unit-Tests in `ankerzeilen.rs`: jede Art gültig, jedes fehlende und ein zusätzliches Feld, jeder falsche Wert, beide Quellen über `anhaengen_zeile` und `pruefe_quelle`. **Sichtbare Fälle** in `faelle/ankerzeilen.json` (Erzeuger `bau-faelle.mjs`, Nachschnitt des Freigabe-Ankers, OPEN 19 dort geschlossen), Abschnitte `zeile`, `pruefe` und `anhaengen`. `zeile`: jede Art gültig, in beiden Quellen; je Art ein Zusatzfeld und jedes fehlende Feld; jeder falsche Wert (`ergebnis`, `aktion`, `kern_fassung` 0, negativ, als Text, gebrochen, Hashes in Großbuchstaben, zu kurz oder `null`, `quelle` mit 39, 50 oder großen Ziffern, `kennung` `null`, ohne Präfix oder mit 21 Ziffern); die Kopplung von `handelnd` und `person`; `code` einer anderen Stelle, groß, zu lang oder `null`; `stelle` und `vorgang` außerhalb der Liste; die Nachbarform `kern.bestaetigte`. Jeder Fall steht in `pruefe` noch einmal als Zeile am Schreiber vorbei: grün genau dann, wenn der Schreiber sie annimmt, sonst `form_falsch`. Dazu `pruefe`: ohne `fassung` (`fassung_fehlt`), Fassung 3 (`form_falsch`), eine Kette aus allen drei Arten (grün) und dieselbe Kette mit geändertem `paket_sha256` (`kette_gebrochen`). `anhaengen`: der Dienst über einen Monatswechsel mit `anker.anker.jsonl`, der Ausroller in `ausrollen`, eine unbekannte Quelle (`feld_ungueltig:quelle`). Der Prüfer im Skript rechnet jeden Fall nach; seine Mutanten K1 (Zusatzfeld), K2 (Kopplung `handelnd`/`person`) und K3 (`kennung` `null` bei `kern.bestaetigt`) fängt je ein Fall.

### 6.12 Die Zeile „Entwurf abgenommen“

Stand 08.12.2026 (Entscheid des Orchestrators zum Auftrag „Entwurfsmarkierung im Betrieb“; Vorschlag aus Vertrag `export-tor`,
Abschnitt 11, Annahme P1). Anforderungen: A78 (die Abnahme eines Ergebnisses wird protokolliert), A102 (Kette), A12 und A104 (kein
Name, kein Pfad, kein Inhalt). Die Zeile entsteht, wenn ein Mensch ein Ergebnis eines Agenten abnimmt. Die Stelle schreibt sie beim
Vorgang `entwurf.abnehmen` (Vertrag 6, Abschnitt 17) in die Kette der Quelle `stelle`, vor ihrer Antwort.

```
{"aktionsname":"entwurf.abgenommen","ergebnis":"abgenommen","fassung":2,"handelnd":"ps_00000000000000000000000000000e01","inhalt":"<64 hex>","vorher":"<64 hex>","zeit":"2026-12-08T10:00:00.000Z"}
```

| Feld | Wert |
|---|---|
| `aktionsname` | genau `entwurf.abgenommen` |
| `ergebnis` | genau `abgenommen` |
| `fassung` | genau `2` |
| `handelnd` | Pseudonym `^ps_[0-9a-f]{32}$` des Menschen aus dem Nachweis (Vertrag `personenbezug`), nie `null` |
| `inhalt` | sha256 hex klein über die Bytes des Ergebnisses, 64 Zeichen |
| `vorher`, `zeit` | wie in Abschnitt 1 |

- **Geschlossene Form.** Genau diese sieben Felder. Die Zeile nennt keine Sitzung, keinen Pfad, keinen Dateinamen und keinen Text
  des Ergebnisses; das Ergebnis steht nur als sha256 (A12, A104). Ein achtes Feld oder ein fehlendes Feld ist `form_falsch`.
- **Schreiber.** `stelle::Protokollzeile::EntwurfAbgenommen` in `rust/crates/stelle/src/zeile.rs`, geschrieben von der Hülle der
  Stelle mit `formate::kette::anhaengen_zeilen` (Vertrag 6, Abschnitt 13.1). Die Referenz `exporttor::kennzeichnung::abnehmen` baut
  dieselben Felder ohne `vorher` und `zeit`; sie schreibt keine Zeile.

**Prüfen.** Die Art steht im Register (Abschnitt 3) in der Gruppe „geschlossene Form, hier geprüft“. `kette pruefe` und
`kette pruefe-quelle` prüfen sie nach dem Schritt „`aktionsname` ist `ausgabe.gesperrt`“ in dieser Form (`entwurf_form` in
`rust/crates/formate/src/kette/pruefen.rs`). Weicht die Zeile ab oder ist sie nicht Fassung 2, gilt `form_falsch`;
`anhaengen_zeile` und `anhaengen_zeilen` lehnen sie ab (`feld_ungueltig:zeile`). Eine Nachbarform außerhalb des Registers, etwa
`entwurf.abgenommene`, bleibt `form_falsch`.

**Sichtbare Fälle** in `faelle/stellezeilen.json` (Erzeuger `bau-faelle.mjs`): die gültige Zeile; ein achtes Feld `sitzung` und ein
Zusatzfeld `pfad`; ohne `inhalt` und ohne `handelnd`; `handelnd` `null` und als Name; `inhalt` in Großbuchstaben und mit 63 Ziffern;
`ergebnis` `abgelehnt` und als Zahl; die Nachbarform `entwurf.abgenommene`; `vorgang.abgelehnt` mit dem Vorgang `entwurf.abnehmen`
(grün) und `entwurf.abnahme` (rot); dazu ein Fall des allgemeinen Anhängens. Dazu die Unit-Tests
`die_zeile_der_abnahme_hat_genau_ihre_form` und `die_ablehnung_einer_abnahme_nennt_ihren_vorgang` in `pruefen.rs` und die Fälle
`entwurf-abnahme-*` von Vertrag 6.

### 6.13 Die Zeile „Budget überschritten“

Stand 16.12.2026 (Entscheid des Orchestrators, 16.12.2026, zu OPEN 9 des Vertrags `kosten-auswertung`). Die Kostenwache im Dienst
(Vertrag `kosten-auswertung`, Abschnitt 15) schreibt je Budget und Monat genau eine Zeile, sobald die laufende Summe des Monats die
Grenze übersteigt. So findet die Firma die Warnung beim Lesen der Protokolle, auch wenn kein Admin am Dienst der Person verbunden war.
Anforderungen: A86 (Warnung beim Überschreiten eines Budgets), A102 (Kette), A12 und A104 (kein Name, kein Pfad, keine Sitzung).

```
{"aktionsname":"kosten.budget_ueberschritten","einheit":9,"ergebnis":"gewarnt","fassung":2,"grenze":"10","kostenzeile":{"datei":"gateway-2026-12.jsonl","zeile":4,"zeit":"2026-12-01T00:00:04.000Z"},"kunde":null,"monat":"2026-12","projekt":"p-eins","summe":"11","vorher":"<64 hex>","waehrung":"EUR","zeit":"2026-12-01T00:00:05.000Z"}
```

| Feld | Wert |
|---|---|
| `aktionsname` | genau `kosten.budget_ueberschritten` |
| `einheit` | genau `9`, die Einheit der Wache (Vertrag `kosten-auswertung`, Abschnitt 15.1) |
| `ergebnis` | genau `gewarnt` |
| `fassung` | genau `2` |
| `grenze`, `summe` | Text aus Ziffern ohne führende Null, in 10^-9 der Währung; `summe` ist größer als `grenze` |
| `kostenzeile` | Objekt mit genau `datei` (Name der Monatsdatei der Quelle `gateway` ohne Ordner), `zeile` (Ganzzahl ab 1) und `zeit` (wie Abschnitt 1): die Kostenzeile, nach der die Summe die Grenze übersteigt |
| `kunde`, `projekt` | genau eines ist eine Kennung `^[a-z0-9][a-z0-9._-]{0,63}$` ohne die Vorsilben `ps_`, `ft_` und `eh_`, das andere `null` |
| `monat` | `JJJJ-MM` des Monats der Kostenzeile in UTC |
| `waehrung` | `^[A-Z]{3}$`, die Währung von `kosten.preise` |
| `vorher`, `zeit` | wie in Abschnitt 1; `zeit` ist die Uhr des Schreibers, nicht die der Kostenzeile |

- **Geschlossene Form.** Genau diese 13 Felder. Die Zeile nennt keine Sitzung, keine Route, kein Pseudonym, keinen Namen und keinen
  Pfad (A12, A104).
- **Quelle.** Eine eigene Quelle `kosten`, die nur diese Art enthält. Die Dateien heißen `kosten-<JJJJ-MM>.jsonl`, Monate und Anker
  nach Abschnitt 5 (`kosten.anker.jsonl`). Grund wie bei `vorgabe` (6.10): Ein Bruch in einer anderen Kette sperrt das Schreiben nicht,
  und „schon geschrieben“ ist eine Frage an genau diese Quelle. Der Ordner ist der Protokollordner des Dienstes (`lauf.protokoll`).
- **Wer schreibt wann.** Die Kostenwache schreibt eine Zeile für eine Warnung genau dann, wenn die Quelle `kosten` für dasselbe Budget
  (`projekt` und `kunde`) und denselben `monat` noch keine Zeile hat. Das macht das Schreiben neustartfest: Nach einem Neustart rechnet
  die Wache dieselbe Warnung nach und findet ihre Zeile. Die reine Auswahl ist `kosten::kern::betrieb::Wachkern::faellige_zeilen`.
- **Fehler.** Scheitert das Schreiben, hält die Wache keinen Lauf an. Sie versucht es im nächsten Takt wieder; die Meldung an die
  Admins bleibt davon unberührt (Vertrag `kosten-auswertung`, Abschnitt 15.7).

**Bibliothek und Prüfen.** Der Schreiber im Dienst ist noch nicht gebaut. Bis dahin steht die Art im Register (Abschnitt 3) in der
Gruppe „angemeldet, Form noch nicht geprüft“, und die Quelle `kosten` steht in der Liste der Quellen von `anhaengen_zeile`,
`abschnitt`, `pruefe_quelle` und `letzte_zeile_der_art` (`quelle_ok` in `rust/crates/formate/src/kette.rs`). Bestehende Arten und
Quellen ändern sich nicht. Mit dem Bau des Schreibers kommt die Art in die Gruppe „geschlossene Form, hier geprüft“, mit einer
Formprüfung und Fällen in `faelle/pruefe.json`: die gültige Zeile; jedes fehlende Feld; ein vierzehntes Feld `sitzung`; `projekt` und
`kunde` beide gesetzt oder beide `null`; eine Kennung mit `ps_`; `summe` nicht größer als `grenze`; `einheit` ungleich 9. Heute prüft
der Unit-Test `the_source_kosten_and_the_budget_line_of_section_6_13_are_taken` in `rust/crates/formate/src/kette/tests.rs`, dass
Schreiber, Leser und Prüfer die Quelle und die Art annehmen und eine Nachbarform außerhalb des Registers (`kosten.unbekannt`)
ablehnen. Eine Art einer anderen Quelle in `kosten` lehnt heute niemand ab; das kommt mit der Formprüfung.

### 6.14 Die Zeile „Ausgabe umgebaut“ (Vormerkung, nicht gebaut)

Herkunft: A158 (Umbau-Modus, nach dem Pilot); Vertrag 3, Nachtrag A158, Punkt 4. Die Zeile entsteht, wenn die Wissenssuche eine
Einheit nicht sperrt, sondern dem Modell nur die umgebaute Fassung gibt. Sie nennt den Umbau, nie eine Freigabe.
Eine Zeile steht je Antwort und je Gruppe aus Anlass, Klasse, Zielklasse, Kunde und Umbauer, wie `ausgabe.gesperrt` (Abschnitt 1).

```
{"aktionsname":"ausgabe.umgebaut","anlass":"klasse-ueber-route","anzahl":1,"ergebnis":"umgebaut","fassung":2,"klasse":"kundendaten","kunde":"k-beispiel","route":"cloud-beispiel","sitzung":"s-beispiel","umbauer":"regeln","vorher":"<64 hex>","zeit":"2026-11-20T13:00:00.000Z","zielklasse":"oeffentlich"}
```

| Feld | Wert |
|---|---|
| `aktionsname` | genau `ausgabe.umgebaut` |
| `anlass` | genau `klasse-ueber-route` oder `klasse-nicht-fuer-modell`: der Code von `darf_modell`, der zum Umbau führte |
| `anzahl` | wie Abschnitt 1 |
| `ergebnis` | genau `umgebaut`; nie `frei` oder `gesperrt` |
| `fassung` | genau `2` |
| `klasse` | wirksame Klasse der Einheiten, nie `null` |
| `kunde` | wie Abschnitt 1 |
| `route`, `sitzung`, `vorher`, `zeit` | wie Abschnitt 1 |
| `umbauer` | genau `regeln` oder `modell`; nie Anbieter oder Modell des Umbauers |
| `zielklasse` | Klasse der umgebauten Fassung, Schlüsselform, nie `null` |

- **Geschlossene Form.** Genau diese dreizehn Felder. Die Zeile nennt keinen Inhalt, keinen Titel, keinen Pfad und weder den Text
  der Fassung noch die Meldung (A104).
- **Ohne Umbauer.** Findet das Tor keinen zulässigen Umbauer, entsteht keine Zeile dieser Art, sondern `ausgabe.gesperrt` mit
  `grund: "umbau-ohne-umbauer"` (Abschnitt 1).
- **Schreibfehler.** Wie bei `ausgabe.gesperrt`: Scheitert das Anhängen, liefert der Aufrufer die Fassung nicht aus.
- **Nicht gebaut:** Schreiber und Register in `formate::kette`, Prüfung der Form, sichtbare Fälle. Bis dahin schreibt kein Bau
  diese Zeile, und dieser Abschnitt ändert keine Prüfung.

### 6.15 Die Zeile „Zugriff auf den Brain-Dienst“

Stand 16.12.2026 (Nachtrag; Bedarf 1 aus Vertrag `braind`, Abschnitt 14). Der Brain-Dienst `braind` schreibt je Anfrage an
eine seiner Routen, außer `/gesund`, vor dem Absenden der Antwort genau eine Zeile in die Kette der Quelle `brain`
(Vertrag `braind`, Abschnitt 5.2). Vertrag `braind` legt fest, wann die Zeile entsteht und welche Werte sie trägt; dieser
Abschnitt legt fest, was der Prüfer der Kette von ihr verlangt. Anforderungen: A102 (Kette), A104 (kein Pfad, Titel, Raum
oder Name in der Zeile), A12 (die Person nur als Pseudonym).

```
{"aktionsname":"braind.zugriff","anzahl":3,"ergebnis":"geliefert","fassung":2,"gesperrt":1,"handelnd":"ps_0123456789abcdef0123456789abcdef","status":200,"vorher":"<64 hex>","weg":"suche","zeit":"2026-12-16T00:00:00.000Z"}
```

| Feld | Wert |
|---|---|
| `aktionsname` | genau `braind.zugriff` |
| `anzahl` | Ganzzahl von 0 bis 4294967295: die Zahl der ausgegebenen Einheiten; bei `abgelehnt` genau 0 |
| `ergebnis` | `geliefert` genau dann, wenn `status` 200 bis 299 ist, sonst `abgelehnt` |
| `fassung` | genau `2` |
| `gesperrt` | Ganzzahl von 0 bis 4294967295: die Zahl der Einheiten, die die Regel R des Dienstes gesperrt hat |
| `handelnd` | Pseudonym `^ps_[0-9a-f]{32}$` der Person oder `null` ohne Sitzung |
| `status` | Ganzzahl von 100 bis 599: der HTTP-Status der Antwort |
| `weg` | einer der Schlüssel der Routen aus Vertrag `braind`, Abschnitt 6 (Spalte „Weg“): `anmelden`, `abmelden`, `ereignis`, `ich`, `raeume`, `suche`, `notiz.lesen`, `datei.lesen`, `notiz.anlegen`, `notiz.aendern`, `klasse.setzen`, `hochladen`, `freigabe.stand`, `freigabe.einloesen`, `chat.routen`, `chat`, `vorschlag.bestaetigen`, `vorschlag.verwerfen`, `diagnose`; dazu `unbekannt` für einen Pfad, den keine Route kennt |
| `vorher`, `zeit` | wie in Abschnitt 1 |

- **Geschlossene Form.** Genau diese zehn Felder, kein weiteres. Die Zeile nennt keinen Pfad, keinen Titel, keinen Raum,
  keinen Kunden, keinen Anfragetext, keine Kennung und keinen Anmeldenamen (A104, A12). Ein Raumname kann einen Kunden
  oder eine Person nennen; darum fehlt er.
- **`weg` aus einer geschlossenen Liste.** Die Schlüsselform aus Abschnitt 1 allein ließe einen Raum oder einen Dateinamen
  in Schlüsselform zu. Darum gilt nur die Liste oben. Eine neue Route des Dienstes braucht einen Nachtrag dieses Abschnitts,
  bevor der Dienst sie protokolliert; bis dahin ist ihre Zeile `form_falsch`, und der Dienst antwortet nach Vertrag
  `braind` mit 503 `braind.protokoll` (fail closed).
- **Kopplungen, die der Prüfer prüft.** `ergebnis` folgt aus `status`. Eine abgelehnte Antwort trägt die Fehlerform von
  Vertrag `braind` (Abschnitt 2.3) und gibt keine Einheit aus; darum ist dann `anzahl` 0. `gesperrt` ist davon frei: Auch
  eine Antwort 404 kann Einheiten gesperrt haben.
- **Was der Prüfer nicht prüft.** Ob `handelnd` zum Weg passt (ohne Sitzung `null`), ob `gesperrt` zum Hinweis der Antwort
  passt und welcher Status zu welchem Weg gehört. Das prüft der Schreiber in Vertrag `braind`, nicht dieser Prüfer.
- **Quelle.** Die Zeile steht in der Kette `brain`, gemeinsam mit den Zeilen der Suche (`ausgabe.gesperrt`,
  `suche.rueckfall`). Der Schreiber ist `formate::kette::anhaengen_zeile` (Abschnitt 5.3). Scheitert das Anhängen, gibt der
  Dienst keine Ausgabe heraus (Vertrag `braind`, Abschnitt 5.2).

**Bibliothek und Prüfen.** Die Art steht im Register (Abschnitt 3) in der Gruppe „geschlossene Form, hier geprüft“.
`kette pruefe` und `kette pruefe-quelle` prüfen sie nach dem Schritt „`aktionsname` ist `ausgabe.gesperrt`“ in dieser Form
(`zugriff_form` in `rust/crates/formate/src/kette/zugriffzeile.rs`). Weicht die Zeile ab oder ist sie nicht Fassung 2, gilt
`form_falsch`; `anhaengen_zeile` und `anhaengen_zeilen` lehnen sie ab (`feld_ungueltig:zeile`,
`zeile_ungueltig:form_falsch`). Eine Nachbarform außerhalb des Registers, etwa `braind.zugriffe`, bleibt `form_falsch`.

**Sichtbare Fälle** in `faelle/pruefe.json` und `faelle/monate.json` (Erzeuger `bau-faelle.mjs`, eigenes Modell
`geschlossenZugriff`), angehängt hinter die bestehenden Fälle: gültige Zeilen (mit und ohne Sitzung, Weg `unbekannt`, 404 mit
gesperrten Einheiten, 201, 299 ohne Einheiten, Status 100 und 599, beide Zähler an der Grenze); je ein Zusatzfeld `raum`,
`pfad`, `titel`, `kunde`, `kennung` und `anfrage`; jedes fehlende Feld; `geliefert` mit 404, 300 und 199; `abgelehnt` mit
200 und mit `anzahl` 1; Status 99, 600 und als Text; Zähler über der Grenze, negativ und gebrochen; `ergebnis` `ok`;
`handelnd` als Name und in Großbuchstaben; `weg` als Pfad, `gesund` und ein Raum in Schlüsselform; die Nachbarform
`braind.zugriffe`; ohne `fassung` in `brain-…` (`fassung_fehlt`) und in `gateway-…` (`form_falsch`); Fassung 3; eine Kette
mit `ausgabe.gesperrt` (grün) und dieselbe Kette mit geänderter `anzahl` (`kette_gebrochen`); dazu ein Fall des
allgemeinen Anhängens in der Quelle `brain`. Die Zahl der Fälle in `monate.json` steigt damit von 40 auf 41.
**Mutanten des Modells** (zur Gegenprobe; `ZUGRIFF_MUTANT=Z1|Z2|Z3|Z4 node bau-faelle.mjs` bricht ab, ohne die Variable
bleibt die Ausgabe gleich): Z1 nimmt ein zusätzliches Feld an, Z2 prüft die Kopplung von `status` und `ergebnis` nicht, Z3
nimmt bei `abgelehnt` eine `anzahl` über 0 an, Z4 nimmt jeden Schlüssel als `weg` an. Dazu die Unit-Tests in
`zugriffzeile.rs`.

### 6.16 Die Zeile „Admin im Notfall“

Stand 18.12.2026 (Nachtrag; Vertrag Regelebenen, Abschnitt 15.23.4, Regel 7). Verlangt die Firmenvorgabe die Datei des
Identitätsdienstes (Feld `identitaet`), gilt die Kontenliste der Admins (Vertrag Regelebenen, Abschnitt 15.2) nur noch als
Notfall: wenn die Datei fehlt, abgelaufen oder ungültig ist. Jede Nutzung eines Rechts über diese Liste steht in der Kette.
Anforderungen: A102 (Kette), A104 (kein Name, kein Konto, kein Pfad in der Zeile), A177 (Admins der Firma).

```
{"aktionsname":"admin.notfall","ergebnis":"erlaubt","fassung":2,"grund":"identitaet.fehlt","vorher":"<64 hex>","wer":"ps_<32 hex>","zeit":"2026-12-18T21:00:00.000Z"}
```

| Feld | Wert |
|---|---|
| `aktionsname` | genau `admin.notfall` |
| `ergebnis` | genau `erlaubt`: Die Zeile steht vor der Wirkung des Rechts |
| `fassung` | genau `2` |
| `grund` | der Code der Datei des Identitätsdienstes: `identitaet.fehlt`, `identitaet.abgelaufen` oder `identitaet.ungueltig` (Vertrag Regelebenen, Abschnitt 15.23.5) |
| `wer` | das Pseudonym der Person (`ps_` und 32 Zeichen hex klein), nie der Name des Kontos (A104; Vertrag Regelebenen, Abschnitt 15.23.4, Regel 4) |
| `vorher`, `zeit` | wie in Abschnitt 1 |

- **Geschlossene Form.** Genau diese sieben Felder, kein weiteres.
- **Wer schreibt wann.** Der Dienst (Vertrag `dienst`, Nachtrag 18.12.2026) schreibt die Zeile, bevor er ein Recht über die
  Kontenliste im Notfall gibt: vor einer Änderung (`EinstellungSetzen`), für die die Person das Admin-Recht braucht, und vor der
  Sicht eines Admins (`Einstellungen` mit `admin: true`). Ohne Admin-Recht entsteht keine Zeile.
- **Fail closed.** Kann der Dienst die Zeile nicht schreiben oder die Kette nicht lesen, gibt er das Recht nicht: Die Person gilt
  für diesen Schritt nicht als Admin.
- **Quelle.** Eine eigene Quelle `admin` im Protokollordner des Dienstes (`lauf.protokoll`), Dateien `admin-<JJJJ-MM>.jsonl`,
  Monate und Anker nach Abschnitt 5. Grund: In der Quelle `vorgabe` stehen nur die zwei Arten aus 6.10 (dort „Quelle“).

**Bibliothek und Prüfen.** Die Art steht im Register (Abschnitt 3) in der Gruppe „angemeldet, Form noch nicht geprüft“, die Quelle
`admin` in `quelle_ok` von `rust/crates/formate/src/kette.rs`. Eine Formprüfung mit Fällen in `faelle/pruefe.json` folgt.

### 6.17 Die Zeile „Übergang des Altbestands“

Stand 21.12.2026 (Nachtrag; Vertrag `uebergang`, Abschnitte 7 und 9). Der Befehl `uebergang` schreibt je Schritt, den er ausführt,
eine Zeile: `apply` und `rollback`. Der Vertrag `uebergang` legt Schritt, Lauf, Hashes und Zähler fest; dieser Abschnitt legt fest,
was der Prüfer der Kette von der Zeile verlangt. Anforderungen: A102 (Kette), A104 (kein Pfad, Titel, Text, Ordner oder Kunde in der
Zeile), A54 bis A57 (Übergang, Prüfbefehl, Rückweg).

```
{"aktionsname":"uebergang","befunde":0,"bericht_sha256":"<64 hex>","einheiten":3,"ergebnis":"fertig","fassung":2,"klassen_sha256":"<64 hex>","lauf":1,"regeln_sha256":"<64 hex>","schritt":"apply","stand_sha256":"<64 hex>","vorher":"<64 hex>","zeit":"2026-12-21T00:00:00.000Z"}
```

| Feld | Wert |
|---|---|
| `aktionsname` | genau `uebergang` (im Vertrag `uebergang`, Abschnitt 7, heißt dieses Feld `art`) |
| `schritt` | `apply` oder `rollback` |
| `ergebnis` | `fertig`, genau dann wenn `schritt` `apply` ist; `zurueckgerollt`, genau dann wenn `schritt` `rollback` ist (die Laufzustände des Journals, Vertrag `uebergang`, Abschnitt 3.6) |
| `lauf` | ganze Zahl von 1 bis 4294967295: die Nummer des Laufs im Journal |
| `klassen_sha256`, `regeln_sha256`, `stand_sha256` | Hash (64 Zeichen, Kleinbuchstaben hex) der Klassendatei, der Regeldatei und des Klassenstands; `null`, wenn der Schritt keine Datei dieser Art hat |
| `bericht_sha256` | Hash (64 Zeichen, Kleinbuchstaben hex) des Berichts des Schritts |
| `einheiten` | ganze Zahl von 0 bis 4294967295: die Zahl der Einheiten des Laufs |
| `befunde` | ganze Zahl von 0 bis 4294967295: die Zahl der Befunde des Laufs |
| `fassung` | genau `2` |
| `vorher`, `zeit` | wie in Abschnitt 1 |

- **Geschlossene Form.** Genau diese dreizehn Felder, kein weiteres. Die Zeile nennt keinen Notizpfad, keinen Ordner, keinen Kunden und
  keinen Titel; die Ordner der Klassendatei stehen nur im Bericht des Schritts, nicht in der Zeile.
- **Kopplung.** `ergebnis` folgt aus `schritt`. Die übrigen Werte prüft der Prüfer nur nach Form. Ob ein Hash zum Lauf passt, prüft der
  Prüfbefehl des Vertrags `uebergang` (Abschnitt 5.3), nicht dieser Abschnitt.
- **Feld `ergebnis`.** Jede Zeile der Fassung 2 trägt ein Textfeld `ergebnis` (Abschnitt 1). Der Vertrag `uebergang` nennt es noch nicht;
  der Schreiber setzt es nach der Tabelle oben.
- **Quelle offen.** Dieser Abschnitt nennt keine Quelle und keinen Ordner. Der Vertrag `uebergang` legt sie fest, wenn der Schreiber
  ins Protokoll gebaut wird (Vertrag `uebergang`, Abschnitt 9). Bis dahin schreibt das Programm die Zeile nur ins Journal. Die Fälle in
  `faelle/pruefe.json` nehmen die Quelle `brain` nur als Behälter; sie sagen nichts über die Quelle.

**Bibliothek und Prüfen.** Die Art steht im Register (Abschnitt 3) in der Gruppe „geschlossene Form, hier geprüft“. `kette pruefe` und
`kette pruefe-quelle` prüfen sie nach dem Schritt „`aktionsname` ist `ausgabe.gesperrt`“ in dieser Form (`uebergang_form` in
`rust/crates/formate/src/kette/uebergangszeile.rs`). Weicht die Zeile ab oder ist sie nicht Fassung 2, gilt `form_falsch`.

**Sichtbare Fälle** in `faelle/pruefe.json` (Erzeuger `bau-faelle.mjs`, Modell `geschlossenUebergang`), angehängt hinter die bestehenden
Fälle: vier gültige Zeilen (apply mit drei Hashes, rollback ohne Klassenhashes, beide Zähler und `lauf` an der Grenze, Befunde und ein
Klassenhash `null`); je eine Zeile ohne Feld für jedes der neun Felder außer `fassung`, `vorher` und `zeit`; Zusatzfelder `pfad`, `titel`,
`ordner`, `notiz`; `schritt` außerhalb der Liste und `null`; `lauf` 0, über der Grenze, gebrochen und als Text; Zähler negativ, gebrochen
und als Text; `bericht_sha256` `null` und in Großbuchstaben; ein Klassenhash mit fünf Zeichen; die Nachbarform `uebergang.apply`;
`fassung` 3; `ergebnis` `ok`, `fertig` beim Rückweg und `zurueckgerollt` beim Anwenden; eine Kette aus drei Zeilen (grün) und dieselbe
Kette mit einer geänderten Zeile (`kette_gebrochen` in Zeile 3). Mutanten des Modells sind nicht angelegt.

### 6.18 Die Zeilen „Herstellerzugang“, „Herstellerzugriff“ und „Pflichtänderung“

Stand 21.12.2026 (Nachtrag). Vertrag 6, Fassung 2, Abschnitte 4.1 und 4.5, legt die drei Arten fest; der Schreiber steht im Crate
`stelle` (`src/zeile.rs`), gebaut nach Vertrag 6, Abschnitt 23. Dieser Abschnitt legt nur fest, **was der Prüfer der Kette von ihnen
verlangt**, wie Abschnitt 6.8 für die übrigen Arten der Stelle. Bis zum 21.12.2026 standen sie im Register in der Gruppe „in anderen
Verträgen festgelegt“ und wurden in jeder Form angenommen. Alle drei schreibt die Stelle in die Kette der Quelle `stelle`; jede ist
Fassung 2 und trägt `fassung`, `vorher` und `zeit` wie in Abschnitt 1. Anforderungen: A09, A11, A102, A104.

```
{"aktionsname":"hersteller.zugang","bis":"2026-11-20T14:00:00.000Z","ergebnis":"gewaehrt","fall":"befristet","fassung":2,"person":"ps_00000000000000000000000000000b01","vorher":"<64 hex>","zeit":"2026-11-20T13:00:00.000Z","zugang":"hz-1795179540000-1"}
{"aktionsname":"hersteller.zugriff","ergebnis":"erlaubt","fassung":2,"vorher":"<64 hex>","zeit":"2026-11-20T13:00:01.000Z","zugang":"hz-1795179540000-1"}
{"aktionsname":"pflicht.aenderung","antrag":"an-1795179540000-1","ergebnis":"antrag","fassung":2,"person":"ps_00000000000000000000000000000b01","pflicht":"vier_augen","vorher":"<64 hex>","wert":false,"zeit":"2026-11-20T13:00:02.000Z","zweiter":null}
```

**`hersteller.zugang`, neun Felder:** `aktionsname`, `bis`, `ergebnis`, `fall`, `fassung`, `person`, `vorher`, `zeit`, `zugang`.

| Feld | Wert |
|---|---|
| `bis` | das Ende des Zugangs als Zeit im Muster aus Abschnitt 1, oder `null` ohne Ende |
| `ergebnis` | `gewaehrt`, `beendet` oder `abgelaufen` |
| `fall` | `befristet` genau dann, wenn `bis` eine Zeit ist; `dauerhaft` genau dann, wenn `bis` `null` ist |
| `person` | das Pseudonym der handelnden Person; `null` genau bei `abgelaufen` (die Uhr beendet den Zugang, keine Person) |
| `zugang` | Zugangskennung `^hz-[0-9]{1,15}-[1-9][0-9]{0,9}$` |

Nur ein befristeter Zugang läuft ab: `abgelaufen` mit `bis` `null` ist `form_falsch`.

**`hersteller.zugriff`, sechs Felder:** `aktionsname`, `ergebnis` (genau `erlaubt`; ein abgelehnter Zugriff ist `vorgang.abgelehnt`),
`fassung`, `vorher`, `zeit`, `zugang` (Zugangskennung wie oben).

**`pflicht.aenderung`, zehn Felder:** `aktionsname`, `antrag`, `ergebnis`, `fassung`, `person`, `pflicht`, `vorher`, `wert`, `zeit`,
`zweiter`.

| Feld | Wert |
|---|---|
| `antrag` | Antragskennung `^an-[0-9]{1,15}-[1-9][0-9]{0,9}$`, nie `null`: Die Zeile steht nur für einen Antrag |
| `ergebnis` | `antrag` (eine Person will lockern) oder `abgelaufen` (der Antrag lief ohne zweite Person ab) |
| `person` | das Pseudonym der antragstellenden Person |
| `pflicht` | Schlüssel wie in Abschnitt 1 |
| `wert` | Wahrheitswert |
| `zweiter` | `null` oder ein Pseudonym, nie die antragstellende Person |

Die wirksame Änderung einer Pflicht ist die Zeile `regel.geaendert` (Abschnitt 6.6) mit `ebene` `firma`; dort stehen `antrag` und
`zweiter` zusammen, und die zweite Person ist nie die handelnde.

- **Geschlossene Form.** Genau die genannten Felder je Art, kein weiteres; ein fehlendes Feld lehnt der Prüfer ebenso ab. Die Zeilen
  nennen keinen Namen, kein Konto und keinen Pfad, eine Person nur als Pseudonym.
- **Prüfen.** `kette pruefe` und `kette pruefe-quelle` prüfen diese Formen wie die Arten aus Abschnitt 6.8: Weicht eine Zeile ab
  oder ist sie nicht Fassung 2, gilt `form_falsch`. `anhaengen_zeile` und `anhaengen_zeilen` lehnen eine solche Zeile ab.
- **Was der Prüfer nicht prüft.** Dass ein Zugriff in die Frist eines gewährten Zugangs fällt, dass nur ein Zugang aktiv ist und dass
  auf einen Antrag eine Änderung folgt. Das prüft der Schreiber nach Vertrag 6; dieser Prüfer prüft die Form.

Code: `rust/crates/formate/src/kette/zugangzeilen.rs` mit Unit-Tests je Art (gültig, mit Zusatzfeld, mit fehlendem Feld, Kopplungen).
**Sichtbare Fälle** in `faelle/pruefe.json`, angehängt (die alten Fälle bleiben Byte für Byte gleich): je Art ein gültiger Fall, ein
Fall mit Zusatzfeld `vorschau`, einer mit fehlendem Feld und einer in der freien Form von vor dem Bau (`form_falsch`); die
Kopplungen von `fall`, `bis`, `ergebnis` und `person`; `zweiter` gleich `person`; eine Kette aus allen Arten (grün) und dieselbe
Kette mit von Hand geänderter Kennung in Zeile 2 (`kette_gebrochen`).
**Mutanten des Modells:** S14 lässt beim abgelaufenen Zugang eine Person zu, S15 lässt in `pflicht.aenderung` als zweite Person die
erste zu.

### 6.19 Die Zeile „Sitzung gefaltet“

Stand 21.12.2026 (Nachtrag; Vertrag `dienst`, Nachtrag 08.12.2026, DI-R5 Punkt 5, und Nachtrag 21.12.2026; Team-Punkt „Protokollzeile der
Faltung“). Eine pausierte oder ausgeschaltete Sitzung P wacht auf: Der Dienst startet eine Nachfolgerin S, und sobald S die Zeile
`laeuft` gemeldet hat, faltet er P in S. S steht dann an der Stelle von P in der Liste, P verschwindet. Bisher stand davon nur eine feste
Zeile im Journal des Dienstes (`wb-dienst: gefaltet <alt> <neu>`, stderr). Die Zeile `sitzung.gefaltet` hält dieselbe Tatsache in der Kette
fest, damit eine spätere Prüfung die Verbindung beider Kennungen auch dann belegen kann, wenn das Journal fehlt. Anforderungen: A102
(Kette), A104 (keine Nachricht, kein Name, kein Pfad in der Zeile).

```
{"aktionsname":"sitzung.gefaltet","alt":"s-1","eingang":2,"ergebnis":"gefaltet","fassung":2,"grund":"wecken","neu":"s-3","platz":0,"vorher":"<64 hex>","zeit":"2026-12-21T00:00:00.000Z"}
```

| Feld | Wert |
|---|---|
| `aktionsname` | genau `sitzung.gefaltet` |
| `ergebnis` | genau `gefaltet` |
| `alt` | Kennung der Sitzung P, die verschwindet, Schlüsselform wie in Abschnitt 1 |
| `neu` | Kennung der Sitzung S, die an ihre Stelle tritt, Schlüsselform; nie gleich `alt` |
| `grund` | warum P geweckt wurde: `wecken` (das Ereignis `Wecken`, ein Klick auf die Zeile einer pausierten Sitzung, DI-R4), `nachricht` (eine direkte Nachricht an eine pausierte Sitzung, DI-R7 Punkt 3), `fortsetzen` (das Ereignis `Fortsetzen` einer pausierten oder ausgeschalteten Sitzung, DI-L3 Punkt 2) oder `unbekannt` (der Dienst weiß den Grund nicht mehr, etwa weil das Aufwachen vor einem Neustart des Dienstes begann) |
| `platz` | die Stelle von S in der Liste, die die Betrachter sehen, von 0 an gezählt: die Zahl der Sitzungen vor S, die diese Liste zeigt; ganze Zahl von 0 bis 4294967295 |
| `eingang` | die Zahl der Nachrichten, die auf P warteten und mit der Faltung an S übergehen (DI-R7 Punkt 5), ganze Zahl von 0 bis 999; nie ein Text einer Nachricht |
| `fassung` | genau `2` |
| `vorher`, `zeit` | wie in Abschnitt 1 |

- **Geschlossene Form.** Genau diese zehn Felder, kein weiteres. Die Zeile nennt keinen Text einer Nachricht, keinen Namen der Sitzung (den
  Namen von P erbt S, er steht nicht in der Kette), keinen Ordner, keinen Pfad und keine Person (A104, A12).
- **Kopplungen.** `alt` und `neu` sind zwei verschiedene Kennungen. Alle übrigen Werte prüft der Prüfer nur nach Form. Ob `neu` je gestartet
  wurde oder `alt` je pausierte, prüft er nicht; das prüft der Dienst nach seinem Vertrag.
- **Wer schreibt wann.** Der Dienst schreibt die Zeile, wenn er faltet, nach dem Umstellen von Liste und Bestand und neben der Zeile im
  Journal (DI-R5 Punkt 5): je Faltung genau eine Zeile; ohne Faltung keine. `Pausieren`, `Abschalten` und `Wecken` schreiben keine Zeile.
- **Quelle.** Eine eigene Quelle `sitzung` im Protokollordner des Dienstes (`lauf.protokoll`, derselbe Schlüssel wie bei `vorgabe`, `kosten`
  und `admin`; kein neuer Schlüssel `lauf.kette`), Dateien `sitzung-<JJJJ-MM>.jsonl`, Monate und Anker nach Abschnitt 5. Grund: Die Quelle
  `stelle` gehört der Entscheidungsstelle (6.8, ihr eigener Ordner), die Quelle `vorgabe` trägt nur die zwei Arten aus 6.10.
- **Fehlt der Ordner oder scheitert das Schreiben.** Der Dienst faltet trotzdem, denn die Faltung ändert nur Namen und Plätze und gibt kein
  Recht; hielte er sie an, bliebe S für immer außerhalb der Liste. Er schreibt dann auf stderr eine zweite Zeile
  `wb-dienst: sitzung.gefaltet nicht geschrieben: <code>` mit dem festen Code von `formate`. Ohne `lauf.protokoll` entsteht keine Zeile in der
  Kette; die Zeile im Journal bleibt.

**Bibliothek und Prüfen.** Die Art steht im Register (Abschnitt 3) in der Gruppe „geschlossene Form, hier geprüft“, die Quelle `sitzung` in
`quelle_ok` von `rust/crates/formate/src/kette.rs`. `kette pruefe` und `kette pruefe-quelle` prüfen die Form nach dem Schritt
„`aktionsname` ist `ausgabe.gesperrt`“ aus Abschnitt 3 (`gefaltet_form` in `rust/crates/formate/src/kette/faltungszeile.rs`); weicht die
Zeile ab oder ist sie nicht Fassung 2, gilt `form_falsch`. `anhaengen_zeile` und `anhaengen_zeilen` lehnen eine solche Zeile ab.
Code im Dienst: `rust/crates/dienst/src/faltungszeile.rs` (die Felder) und `falten` in `rust/crates/dienst/src/ruhe.rs` (der Zeitpunkt).

**Sichtbare Fälle** in `faelle/pruefe.json` (Erzeuger `bau-faelle.mjs`, Modell `geschlossenFaltung`), angehängt hinter die bestehenden
Fälle (die alten Fälle bleiben Byte für Byte gleich; die Quelle `brain` ist nur der Behälter): je ein gültiger Fall für jeden der vier
Gründe, einer mit `platz` und `eingang` an den Grenzen und einer mit Nullen; je eine Zeile ohne Feld für jedes der neun Felder außer
`aktionsname`, `fassung`, `vorher` und `zeit`, dazu ohne `aktionsname` und ohne `fassung`; Zusatzfelder `nachricht`, `text`, `pfad`, `name`,
`vorschau`; `alt` gleich `neu`; `alt` und `neu` als Text mit Großbuchstaben, leer, als Pfad und als Zahl; `grund` außerhalb der Liste, `null`
und mit Großbuchstaben; `platz` negativ, gebrochen, als Text und über der Grenze; `eingang` 1000, negativ, gebrochen und als Text;
`ergebnis` `ok` und `gefaltet ` mit Leerzeichen; `fassung` 1 und 3; die Nachbarformen `sitzung.falten` und `sitzung.gefaltet.x`; eine
Kette aus drei Zeilen (grün) und dieselbe Kette mit von Hand geänderter Kennung in Zeile 2 (`kette_gebrochen` in Zeile 3).
**Mutanten des Modells** (zur Gegenprobe, `STELLE_MUTANT`): S16 nimmt `alt` gleich `neu` an, S17 nimmt in `eingang` auch 1000, S18 kennt
den Grund `unbekannt` nicht, S19 nimmt ein Zusatzfeld an.

## 7. Nicht in diesem Vertrag (folgt nach der Vorführung)

- Die Zeilenarten der Entscheidungsstelle stehen seit dem 23.11.2026 in Abschnitt 6.8 und sind nicht mehr offen; die Zeile für das Zeigen einer Marke (`werkbank-ordnermarke zeigen`) ändert nichts und hat keine Zeile; Monate der Fassungen 1g und 1s werden nicht geschrieben.
- Eine Begrenzung bei einer Flut gleichartiger Abweisungen (`kanal.abgewiesen`, Abschnitt 6): offen, braucht eine Entscheidung (etwa eine Zeile je Zeitfenster mit Zähler, was `anzahl` und eine zweite Zeilenform verlangte).
- Eine Begrenzung der Zeilen `suche.rueckfall` bei dauerhaftem Ausfall der Einbettung (Abschnitt 6.5): offen wie bei `kanal.abgewiesen`; heute eine Zeile je Rückfall-Antwort.
- Lückenglied `audit.luecke` (A102): gehört zu Vertrag 5, nach der Vorführung, zusammen mit dem Gateway (Projektentscheid, 20.11.2026).
- alt: „Pflege der Aufbewahrung, also das Löschen ganzer Monatsdateien nach `protokoll.aufbewahrung_tage` (Vorgabe 365; Feld des Vertrags Regelebenen, Block `protokoll`, nicht von Vertrag 2; nur die Firma setzt es, Befund B10): gehört zu Vertrag 5, nach der Vorführung (Projektentscheid, 20.11.2026).“ Seit 17.12.2026 steht sie in Abschnitt 5.8.
- Auskunft und Löschen je Person (A12): Vertrag 9; weitere Zeilenarten.
- Zeilenart `sitzung.gefaltet` für das Aufwachen einer pausierten oder ausgeschalteten Sitzung (E10, E11; Vertrag `dienst`, Nachtrag 08.12.2026, DI-R5 Punkt 5): seit dem 21.12.2026 in Abschnitt 6.19 festgelegt und im Dienst gebaut (Entscheid: Schlüssel `lauf.protokoll` statt eines neuen `lauf.kette`, Quelle `sitzung`). alt: OPEN mit eigener Spur; bis dahin schrieb der Dienst die feste Zeile `wb-dienst: gefaltet <alt> <neu>` nur in sein Journal.
- Eine Sperre über Rechner hinweg (Netzlaufwerk); die Sperre gilt für Prozesse auf einem Rechner.
- Rechte der neuen Datei unter Windows; neu kanonisieren der Fassungen 1g und 1s; Zeilen der Fassung 1g mit einsamen Surrogaten (das alte Gateway schreibt sie als `\udxxx`).

<!-- vom Bauvorgang angefuegt -->
> Hinweis: Dieser Text nennt Werkzeuge, die in diesem Klon nicht liegen: `brain` `pi`.
> Sie gehoeren zum Setup der Maschine, aus der dieser Baum stammt; hier fehlen
> sie mit Absicht. Wer sie braucht, schreibt sich seine eigenen.
> *Named here, not shipped here.*
