# Vertrag `kosten-auswertung`: Auswertung der Kosten, Budgets und Export (Entwurf, Fassung 1)

Stand 04.12.2026. Anforderung A86: Auswertung, Budgets je Projekt oder Kunde mit Warnung und Export für die Projektabrechnung, als
Option „Kostenauswertung und Budgets“ mit Vorgabe „aus“. Dazu A85 (die Kostenzeilen, die dieser Vertrag liest), A12 und A104 (kein
Personenbezug außer als Pseudonym, kein Name in einer Ausgabe). Grundlage im Plan: Issue 8 des Teams; A86 kommt hinter den Pilot
(Entscheid des Betreibers, 01.12.2026, Fragerunde). Das Mitschreiben der Kosten (A85) bleibt im Pilot.

Der Vertrag legt Aufruf, Ausgabe, Codes und Rechnung fest, bevor Code entsteht. Es gibt noch keinen Code; gebaut wird nichts in diesem
Schritt. Die sichtbaren Fälle stehen in `faelle/`; verdeckte Fälle und der Mutationslauf folgen mit dem Bau. Alle Fälle sind heute rot.

Kennzeichen: „(V)“ heißt in diesem Vertrag festgelegt. „(H)“ heißt hergeleitet. „(N)“ heißt: Form der Kostenzeile aus dem Nachtrag
A85 zu Vertrag 8, Abschnitt 8a (Abschnitt 3.2). Ändert sich der Nachtrag, gilt er, und dieser Vertrag wird angepasst. Alle Kennungen
und Zahlen in Vertrag und Fällen sind erfunden.

## 1. Zweck und Grenzen

Der Befehl liest die Kostenzeilen der Kette offline, rechnet Summen, vergleicht sie mit den Budgets und schreibt auf Wunsch eine
Exportdatei für die Projektabrechnung.

- **Nur lesen (V).** Der Befehl ändert keine Zeile der Kette, schreibt keine Zeile in die Kette und liest keine Uhr. Er schreibt nur
  die Exportdatei, wenn der Aufruf sie nennt. Gleiche Kette, gleiche Einstellung und gleicher Aufruf ergeben dieselben Bytes.
- **Warnen, nie abbrechen (V).** Ein überschrittenes Budget ist eine Warnung in der Ausgabe. Der Befehl hält keinen Aufruf und keinen
  Lauf an; Exit bleibt 0. A86 verlangt eine Warnung, keine Sperre.
- **Nicht in diesem Vertrag:** das Mitschreiben der Kosten (A85, Vertrag 8 und Vertrag 7, Abschnitt 6); die Preise (Schlüssel
  `kosten.preise`); eine Warnung im laufenden Betrieb in der Ansicht (OPEN 2); eine Auswertung je Person (OPEN 3); Modellwahl nach
  Preis (A87).
- **Geld nie als Gleitkomma (V).** Jeder Betrag ist eine Ganzzahl in 10^-`einheit` der Währung. Der Bau rechnet mit vorzeichenlosen
  128-Bit-Ganzzahlen. In Ausgabe und Export steht jeder Betrag als Text aus Ziffern (`"11"`). Grund: Summen über viele Monate können
  2^53 übersteigen, und ein JSON-Leser mit Double verlöre dann Stellen. Ein Dezimaltext entsteht nur im Export (Abschnitt 8) und nur
  durch Einsetzen eines Punkts, nie durch Teilen.

## 2. Programm, Ort und Aufruf

**Ort (V; Entscheid des Orchestrators, 04.12.2026, OPEN 6).** Ein neues Crate `kosten` mit der Bibliothek und dem Programm `werkbank-kosten`. alt: „Ort (V, Vorschlag für den Bau).“

- Die Bibliothek hat einen reinen Kern ohne Datei, Uhr und Netz: `auswerten(einstellung, zeilen, zeitraum) -> Ergebnis` und
  `export_csv(&Ergebnis) -> String`. Der Mutationslauf (Abschnitt 11) läuft gegen diesen Kern.
- Das Programm liest die Kette über `formate` (Prüfung wie `kette pruefe-quelle`, Vertrag 5, Abschnitt 5.4) und die Einstellung über
  `vorgabe-leser` und den Lader in `regelebenen` (`auswertung::kosten(stand)`, Abschnitt 3.1). alt: „(`kosten::auswertung(stand)`)“.
- **Grund:** `formate` bleibt eine Bibliothek der Formate ohne Geldrechnung, und `regelebenen` bleibt rein. Der Modellweg und das
  Gateway schreiben nur; die Auswertung ist ein anderer Leser mit eigener Option. Ein eigenes Crate hält die Abhängigkeiten klein und
  den Mutationslauf auf den Kern begrenzt.

**Aufruf (V).**

```
werkbank-kosten auswertung --protokoll <ordner> --von <JJJJ-MM> --bis <JJJJ-MM> [--export <datei>]
werkbank-kosten aufrufe    --protokoll <ordner> --von <JJJJ-MM> --bis <JJJJ-MM>
```

- `--protokoll` ist der Ordner der Kette (Quelle `gateway`, Dateien `gateway-<JJJJ-MM>.jsonl`, Vertrag 5, Abschnitt 5.1).
- `--von` und `--bis` sind Monate in UTC, beide eingeschlossen. Der Zeitraum ist Pflicht, damit der Befehl keine Uhr liest.
- `--export` nennt eine neue Datei; nur bei `auswertung`.
- `aufrufe` gibt die Kosten je Aufruf aus (Abschnitt 6.3).
- Den Ort der Firmenvorgabe kennt `vorgabe-leser`; der Befehl hat dafür keinen Schalter. So kann kein Aufruf eine fremde Vorgabe
  unterschieben.

**Aufruffehler, Exit 64, stdout leer (V).** Kein oder ein unbekannter Unterbefehl; ein unbekannter Schalter; ein Schalter ohne Wert
oder doppelt; ein Argument ohne Schalter; `--protokoll`, `--von` oder `--bis` fehlt; `--von` oder `--bis` folgt nicht
`^[0-9]{4}-(0[1-9]|1[0-2])$`; `--von` liegt nach `--bis`; der Zeitraum umfasst mehr als 120 Monate; `--export` bei `aufrufe`. Auf
stderr steht eine Zeile `ka.aufruf`. Ein Argument, das mit `--` beginnt, ist ein Schalter (wie Vertrag 5, Abschnitt 3).

## 3. Eingaben

### 3.1 Einstellung (Festlegung des Orchestrators, 04.12.2026)

Die Schlüssel gehören dem Katalog in `regelebenen` (Abschnitt 15.1) und der Einstellungsdatei (Vertrag 2). Dieser Vertrag ändert sie
nicht; er legt nur fest, wie der Befehl sie liest.

| Schlüssel | Form | Bereich, Ebene | Vorgabe |
|---|---|---|---|
| `kosten.auswertung` | Wahrheitswert | admin, nur firma | `false` („aus“) |
| `kosten.budgets` | Liste von Einträgen mit genau einem Schlüssel `projekt` oder `kunde` (Kennung) und `grenze` (Ganzzahl 1 bis 10^15 in 10^-`einheit` der Währung aus `kosten.preise`); höchstens 256; kein Doppel | admin, nur firma | `[]` |
| `kosten.kunden` | Objekt `{"<projekt>": "<kunde>"}`, Kennungen wie Routen; höchstens 256 Einträge | admin, nur firma | `{}` |
| `kosten.preise` (A85) | `waehrung` und `einheit` daraus | admin, nur firma | `{}` |

Der Lader ist `regelebenen::auswertung::kosten(stand) -> Result<Kosten, Kostenfehler>` (`regelebenen`, Abschnitt 15.18). `Kosten`
trägt `an`, `budgets`, `kunden` und dazu `waehrung` und `einheit` von `kosten.preise`, oder keine, wenn der Wert `{}` ist oder fehlt.
In den Fällen steht das als Objekt `einstellung` mit den Feldern `an`, `budgets`, `kunden`, `waehrung` und `einheit`. alt: „Der
Lader liefert `kosten::auswertung(stand) -> {an, budgets, kunden}`; den genauen Rust-Typ legt der Bau der Gegenstelle fest. Dazu
liest der Befehl `waehrung` und `einheit` von `kosten.preise` […].“

**Herkunft des Stands (V; Bau des Anschlusses, 08.12.2026).** Alle vier Schlüssel sind `admin`, Ebene `firma`,
Richtung `nur_firma`. Ihre einzige Quelle ist das Feld `werte` der Firmenvorgabe (`regelebenen`, Abschnitt 15.12.6); aus der Ansicht
gibt es keinen Schreibweg dorthin. Der Befehl liest die Firmenvorgabe mit dem Leser des Crates `vorgabe-leser`
(`pruefen_oder_fehlt`, Prüfungen H3 und H4), denselben wie der Dienst und „Lauf starten“.

- **Ort.** Unter Linux `/etc/werkbank/vorgabe/firmenvorgabe.json`, Eigner der Helfernutzer, Eltern bis `/` geprüft. Unter Windows
  `%ProgramData%\agent-workbench\admin\firmenvorgabe.json`, `%ProgramData%` vom System. Einen Schalter dafür gibt es nicht
  (Abschnitt 2).
- **Stand.** `werte` der Datei wird die Ebene `firma` eines sonst leeren Stands: ohne Klassen, Gruppen, Admins und ohne Werte auf
  Gruppen oder Personen. Die vier Schlüssel brauchen nichts davon. Den Wert eines anderen Schlüssels prüft der Befehl nicht; das tut
  der Dienst. Grund: Der Befehl läuft offline und kennt die Firmendatei mit Klassen und Gruppen nicht.
- **Fehler, fail closed.** Jeder Fehler endet mit `ka.vorgabe` (Exit 78) und dem festen Code als `grund`:
  `firmenvorgabe.datei_unsicher` (H3, auch ein fehlender Ordner, ein fehlender Helfernutzer oder ein gescheiterter Aufruf),
  `firmenvorgabe.ladefehler` (H4) oder `ebenen.wert_ungueltig` (ein Wert der vier Schlüssel verletzt seine Zeile im Katalog). Ein
  stiller Rückfall auf die Vorgaben entsteht bei keinem Fehler.
- **Datei fehlt.** Fehlt genau die Datei und bestehen Ordner und Eltern H3, hat die Firma keinen Wert gesetzt. Der Lader gibt dann die
  Vorgaben, und der Befehl meldet `ka.aus`. Grund: So unterscheidet der Leser „fehlt“ auch für „Lauf starten“ (Entscheid des
  Orchestrators, 04.12.2026); die Vorgabe der Option ist „aus“.

- **Ein Projekt ohne Eintrag in `kosten.kunden` hat keinen Kunden (V).** In Ausgabe und Export steht dann `kunde` `null` bzw. ein
  leeres Feld. Seine Kosten zählen zu keinem Kundenbudget, nur zu einem Projektbudget. Der Befehl meldet dafür keinen Fehler.
  Grund: Interne Projekte haben keinen Kunden; ein Fehler machte die Auswertung für sie unbrauchbar. Die Summe ohne Kunden steht in
  `je_kunde` unter `kunde` `null`, damit nichts verloren geht.
- **Die Zuordnung gilt zum Zeitpunkt der Auswertung (V).** Ändert ein Admin `kosten.kunden`, rechnet die nächste Auswertung auch
  frühere Monate nach der neuen Zuordnung. Grund: Die Kette trägt keinen Kunden je Projekt (Vertrag 2 hat kein Feld Kunde am
  Projekt); eine Abrechnung nach einer berichtigten Zuordnung ist der übliche Fall. Wer einen abgerechneten Monat festhalten will,
  bewahrt dessen Exportdatei auf.
- **Budgets ohne Preise (V).** Nennt `kosten.budgets` mindestens einen Eintrag und ist `kosten.preise` `{}`, fehlt die Währung der
  Grenze. Der Befehl endet mit `ka.budget_ohne_preise` (Exit 78).

### 3.2 Kostenzeilen (Nachtrag A85)

Die Kostenzeile von A85 steht im Nachtrag zu Vertrag 8 (`rust/spec/modellweg/README.md`, Abschnitt 8a, Zeile `modellweg.aufruf` der
Betriebsart 1 mit 20 Feldern). Dieser Vertrag liest daraus nur die folgenden Felder:

| Feld | Form, Einheit | Herkunft | Warum A86 es braucht |
|---|---|---|---|
| `aktionsname` | `modellweg.aufruf` oder `modell.aufruf` | Vertrag 8, Abschnitt 8; Vertrag 7, Abschnitt 6 | Auswahl der Kostenzeilen |
| `ergebnis` | `weitergereicht` (Vertrag 8); `ok`, `ohne_angabe` (Vertrag 7) | Vertrag 8 und 7 | nur Aufrufe, die das Ziel erreicht haben, zählen |
| `startlast` | Wahrheitswert; `true` genau auf der ersten 2xx-Zeile einer Sitzung | (N), Punkt 4 | Startlast getrennt summieren |
| `zeit` | UTC mit Millisekunden, wie Vertrag 5 | Vertrag 5 | Monat, Zeitraum, Zeitpunkt der Warnung |
| `sitzung` | Kennung; der Worker ist die Sitzung | Vertrag 8; (N), Punkt 3 | Summe je Worker, Kosten je Aufruf |
| `projekt` | Kennung oder `null` | (N), Punkt 2 | Summe je Projekt, Kunde über `kosten.kunden`, Budgets |
| `route` | Kennung | Vertrag 8 und 7 | Summe je Route |
| `kosten` | Ganzzahl 0 bis 2^53-1 in 10^-`einheit` der Währung, oder `null` | (N), Punkt 2; Vertrag 7, Abschnitt 6 | Summen und Budgets |
| `waehrung` | `^[A-Z]{3}$` oder `null` | (N), Punkt 2 | eine Währung je Auswertung |
| `einheit` | Ganzzahl 0 bis 9 oder `null` | (N), Punkt 2 | Angleichen der Einheit |

- `kosten`, `waehrung` und `einheit` sind zugleich gesetzt oder zugleich `null` ((N), Punkt 2). Eine Zeile, die das verletzt, ist
  `ka.zeile_form`.
- **Fehlende Felder (V).** Eine Zeile ohne `kosten`, `waehrung`, `einheit`, `projekt` oder `startlast` liest der Befehl wie mit `null`
  bzw. `false`. Das betrifft die Zeile der Betriebsart 2 (16 Felder, ohne Kosten; Vertrag 8, OPEN 50), die Zeile der Betriebsart 1 vor
  dem Nachtrag (15 Felder) und `modell.aufruf` von Vertrag 7 (ohne `projekt` und `startlast`). Solche Aufrufe zählen mit, und zwar in
  `ohne_preis`, wenn ihnen der Betrag fehlt. Grund: Ein Aufruf ohne Betrag ist eine Lücke der Abrechnung und soll sichtbar sein, nicht
  verschwinden.
- Das Feld `kunde` von `modell.aufruf` liest der Befehl nicht; der Kunde kommt allein aus `kosten.kunden` (Abschnitt 3.1). Grund: eine
  Quelle für die Zuordnung. Vertrag 7 trägt das Projekt nach (OPEN 4).
- Der Befehl liest kein anderes Feld. Tokenzahlen, Modell und Status gehen nicht in die Auswertung ein.
- **Abgleich mit der früheren Annahme.** Vor dem Nachtrag führte dieser Entwurf ein Feld `art` (`aufruf`, `startlast`) und ein Feld
  `worker`. Der Nachtrag hat stattdessen `startlast` als Wahrheitswert und den Worker als `sitzung`; dieser Vertrag folgt ihm. In
  Ausgabe und Export heißt die Unterscheidung weiter `art` mit den Werten `aufruf` und `startlast` (Abschnitte 6.3 und 8).

### 3.3 Kette

- **Prüfen, fail closed (V).** Der Befehl prüft die ganze Quelle `gateway` im Ordner wie `kette pruefe-quelle` (Vertrag 5, Abschnitt
  5.4), alle Monate, nicht nur den Zeitraum. Er liest die Zeilen im selben Durchgang. Bei einem Bruch endet er mit `ka.kette_bruch`
  (Exit 65) und nennt Datei, Zeile und Grund des Bruchs; es entsteht keine Ausgabe der Summen und kein Export. Grund: Eine Abrechnung
  aus einer geänderten Kette wäre falsch, und ein Bruch vor dem Zeitraum zeigt, dass auch spätere Anker nicht mehr tragen.
- **Kaputte Zeile (V).** Eine unlesbare Zeile ist ein Bruch der Kette (Vertrag 5: `zeile_unlesbar`) und endet wie oben. Eine lesbare
  Kostenzeile im Zeitraum, deren gelesene Felder die Form aus Abschnitt 3.2 verletzen, endet mit `ka.zeile_form` (Exit 65) und nennt
  Datei, Zeile und das erste falsche Feld in der Reihenfolge `zeit`, `startlast`, `sitzung`, `projekt`, `route`, `kosten`,
  `waehrung`, `einheit`; die Kopplung der drei Kostenfelder meldet `kosten`. Der Kern prüft das selbst, auch wenn `formate` die
  geschlossene Form schon geprüft hat. Grund: `formate` prüft `modell.aufruf` nicht auf seine Form (Vertrag 5, Register, dritte
  Gruppe), und ein Fehler im Geld darf nicht an einer einzigen Prüfung hängen. Der Befehl überspringt keine Zeile still. Eine Kennung
  mit der Vorsilbe `ps_`, `ft_` oder `eh_` verletzt die Form (A12; Vertrag 9, Abschnitt 3). `zeit` steht vorn, weil erst der Monat
  sagt, ob die Zeile im Zeitraum liegt (Bau, 04.12.2026); alt: „in der Reihenfolge `startlast`, `zeit`, `sitzung`, …“.
- **Welche Zeilen zählen (V).** Eine Zeile zählt, wenn sie Fassung 2 ist, `aktionsname` `modellweg.aufruf` oder `modell.aufruf` hat,
  `ergebnis` `weitergereicht`, `ok` oder `ohne_angabe` ist und der Monat ihrer `zeit` im Zeitraum liegt. Jede andere Zeile, auch eine
  Zeile der Fassung 1g, zählt nicht. Grund: Abgelehnte Anfragen erreichen kein Ziel und kosten nichts; sie in `ohne_preis` zu zählen,
  verfälschte den Hinweis auf fehlende Preise.
- **Reihenfolge (V).** Laufende Summen folgen der Reihenfolge der Kette, nicht der Sortierung nach `zeit`. Grund: Mehrere Schreiber
  ordnen sich über die Sperre aus Vertrag 5; die Kette ist die Folge, in der die Kosten entstanden sind.
- Ein Ordner, der fehlt oder nicht lesbar ist, ergibt `ka.protokoll_fehlt` (Exit 66). Ein lesbarer Ordner ohne Dateien der Quelle ist
  eine leere Kette mit Summen 0.

## 4. Währung und Einheit (V)

- Alle gezählten Zeilen mit `kosten` ungleich `null` haben dieselbe `waehrung`. Nennt `kosten.preise` eine Währung, ist es diese.
  Sonst endet der Befehl mit `ka.waehrung_gemischt` (Exit 65) und nennt die erste abweichende Zeile. Grund: Zwischen Währungen gibt es
  keinen festen Kurs.
- Die Einheit der Auswertung `E` ist die größte `einheit` unter den gezählten Zeilen und `kosten.preise`. Jeder Betrag mit Einheit
  `e` wird mit 10^(E-e) malgenommen; die Grenzen der Budgets ebenso mit der Einheit von `kosten.preise`. Malnehmen mit einer
  Zehnerpotenz ist exakt; es gibt kein Teilen und keine Rundung. Ohne Zeile und ohne Preise ist `E` `null` und `waehrung` `null`.
- Beispiel: Eine Zeile mit `einheit` 6 und `kosten` 2 zählt bei `E` = 9 als 2000.

## 5. Summen

**Gruppe (V).** Jede Summe hat dieselben Felder:

| Feld | Wert |
|---|---|
| `aufrufe` | Anzahl der gezählten Zeilen mit `startlast` `false` |
| `startlaeufe` | Anzahl der gezählten Zeilen mit `startlast` `true` |
| `ohne_preis` | Anzahl der gezählten Zeilen mit `kosten` `null` |
| `aufrufkosten` | Summe der Kosten der Zeilen mit `startlast` `false`, Text |
| `startlast` | Summe der Kosten der Zeilen mit `startlast` `true`, Text |
| `summe` | `aufrufkosten` plus `startlast`, Text |

Die Startlast steht so in jeder Summe als eigene Zahl (A85, „Startlast als eigene Zeile“) und im Export als eigene Zeile (Abschnitt 8).
`ohne_preis` zeigt, dass eine Summe unvollständig ist; eine Zeile ohne Preis zählt mit 0.

**Summen je Schlüssel (V).** Über den ganzen Zeitraum: `gesamt`, `je_monat` (`monat`), `je_projekt` (`projekt` und `kunde`),
`je_kunde` (`kunde`), `je_worker` (`sitzung`), `je_route` (`route`). Jede Liste enthält nur Schlüssel, die in einer gezählten Zeile
vorkommen, sortiert nach dem Schlüssel in Bytefolge, `null` zuletzt. Kosten je Aufruf liefert `aufrufe` (Abschnitt 6.3).

## 6. Ausgabe

### 6.1 `auswertung`, Exit 0

Genau eine Zeile auf stdout in RFC 8785, dann LF:

```
{"bis":"2026-12","budgets":[…],"einheit":9,"export":null,"gesamt":{…},"je_kunde":[…],"je_monat":[…],"je_projekt":[…],"je_route":[…],"je_worker":[…],"kostenzeilen":4,"ok":true,"von":"2026-12","waehrung":"EUR","warnungen":[]}
```

- `kostenzeilen` zählt die gezählten Zeilen. `export` ist `null` ohne `--export`, sonst `{"zeilen": <Datenzeilen der Datei>}`.
- `budgets` und `warnungen` stehen in Abschnitt 7. Ein vollständiges Beispiel steht in `faelle/an-summen.json`.

### 6.2 Option „aus“ (V)

Ist `kosten.auswertung` `false`, schreibt der Befehl genau `{"code":"ka.aus","ok":false}` und endet mit Exit 2. Er liest keine
Kostenzeile und schreibt keinen Export, auch wenn `--export` gesetzt ist. Das gilt für `auswertung` und `aufrufe` (A86: „Der Befehl
meldet aus“). Grund für Exit 2 statt 0: Ein Skript, das monatlich exportiert, erkennt so, dass keine Datei entstanden ist; 2 ist kein
Code der Fehlerklassen ab 64.

### 6.3 `aufrufe`, Exit 0

Je gezählter Zeile eine Zeile auf stdout in RFC 8785, in der Folge der Kette, ohne Kopf und ohne Summenzeile:

```
{"art":"aufruf","datei":"gateway-2026-12.jsonl","einheit":9,"kosten":"3","kunde":"k-eins","monat":"2026-12","projekt":"p-eins","route":"cloud-beispiel","sitzung":"s-1","waehrung":"EUR","zeile":2,"zeit":"2026-12-01T00:00:02.000Z"}
```

`art` ist `startlast` bei `startlast` `true`, sonst `aufruf`. `kosten` ist in Einheit `E` umgerechnet (Text) oder `null`; `einheit`
und `waehrung` sind die der Auswertung. Ohne gezählte Zeile ist stdout leer.

### 6.4 Fehler

Jeder Fehler außer Exit 64 schreibt genau eine Zeile `{"code":"<code>","ok":false, …}` mit den Feldern seiner Zeile in Abschnitt 9.

## 7. Budgets und Warnung (V)

- **Zeitraum eines Budgets ist der Kalendermonat in UTC.** Die Einstellung kennt keinen Zeitraum (Abschnitt 3.1). Grund: Die Kette
  ist in Monate geteilt, und eine Projektabrechnung ist monatlich üblich. Ein anderer Zeitraum braucht ein Feld in `kosten.budgets`
  (OPEN 1).
- **Laufende Summe.** Je Budget und Monat addiert der Befehl die Beträge der gezählten Zeilen in der Folge der Kette: für ein
  Projektbudget die Zeilen mit diesem `projekt`, für ein Kundenbudget die Zeilen, deren `projekt` in `kosten.kunden` auf diesen Kunden
  zeigt. Die Startlast zählt mit; sie ist echtes Geld.
- **Beim Überschreiten, nicht davor.** Die Warnung entsteht an der ersten Zeile, nach der die laufende Summe größer als die Grenze ist.
  Gleich der Grenze ist kein Überschreiten.
- **Einmal je Budget und Monat.** Jede weitere Zeile im selben Monat erzeugt keine weitere Warnung. Im nächsten Monat beginnt die
  Summe bei 0.
- **Wo.** In der Ausgabe von `auswertung`, Feld `warnungen`, in der Folge der Kette. Jeder Aufruf über denselben Monat zeigt dieselbe
  Warnung wieder; sie ist eine Eigenschaft der Daten, kein Ereignis. Nicht in der Kette, nicht im Export, nicht auf stderr.
- **Form einer Warnung:**
  `{"code":"ka.budget_ueberschritten","datei":…,"grenze":"10","kunde":null,"monat":"2026-12","projekt":"p-eins","summe":"11","zeile":4,"zeit":…}`.
  Genau eines von `projekt` und `kunde` ist gesetzt. `summe` ist die laufende Summe nach der Zeile; `datei`, `zeile` und `zeit` sind die
  der Zeile. So ist der Zeitpunkt der Warnung gegen die laufende Summe messbar (A86, „Gemessen“).
- **`budgets`** listet jedes Budget für jeden Monat des Zeitraums, auch ohne Zeile:
  `{"grenze":"10","kunde":null,"monat":"2026-12","projekt":"p-eins","summe":"16","ueberschritten":true}`. Sortiert nach Projektbudgets
  vor Kundenbudgets, dann nach Kennung, dann nach Monat. `summe` ist die Summe des Monats.

## 8. Export (V)

**Form: CSV mit Semikolon, UTF-8 ohne BOM, CRLF nach jeder Zeile, eine Kopfzeile.** Empfehlung mit Grund: Gängige Tabellen und
Abrechnungsprogramme lesen CSV direkt; das Semikolon öffnet sich in einer deutschen Tabellenkalkulation ohne Umweg. Kein Feld braucht
Anführungszeichen: Kennungen haben die Form `^[a-z0-9][a-z0-9._-]{0,63}$`, Zahlen sind Ziffern. Die Alternative JSON-Zeilen liefert
`aufrufe` schon. Ob das Abrechnungsprogramm der Firma diese Form liest, ist OPEN 5.

```
monat;projekt;kunde;art;anzahl;ohne_preis;waehrung;einheit;summe;betrag
2026-12;p-eins;k-eins;aufruf;1;0;EUR;9;3;0.000000003
2026-12;p-eins;k-eins;startlast;1;0;EUR;9;100;0.000000100
2026-12;p-zwei;;aufruf;2;1;EUR;9;5;0.000000005
```

- **Eine Zeile je Monat, Projekt und Art,** nur mit `anzahl` größer 0. Projekt, Kunde und Summe stehen in jeder Zeile (A86). Die
  Startlast ist eine eigene Zeile mit `art` `startlast`.
- Leeres Feld heißt `null` (Projekt ohne Kennung oder ohne Kunde).
- Sortiert nach `monat`, `projekt` (leer zuletzt), `art`.
- `summe` in 10^-`einheit`. `betrag` ist derselbe Wert als Dezimaltext: die Ziffern von `summe`, links mit Nullen auf mindestens
  `einheit`+1 Stellen aufgefüllt, mit einem Punkt vor den letzten `einheit` Stellen; bei `einheit` 0 ohne Punkt.
- Ohne gezählte Zeile enthält die Datei nur die Kopfzeile.
- **Schreiben.** Die Datei darf es vorher nicht geben (`ka.export_vorhanden`, Exit 73, geprüft vor dem Lesen der Kette). Der Befehl
  schreibt in eine neue Datei mit Rechten 0600 im selben Ordner und benennt sie erst danach um, ohne zu ersetzen. Grund: Eine halbe
  Datei darf nie wie ein Export aussehen, und eine Abrechnung wird nie überschrieben. Scheitert das Schreiben, bleibt keine Datei, und
  der Befehl endet mit `ka.export_schreiben` (Exit 73).

## 9. Codes und Exit (V)

Prüfreihenfolge; der erste zutreffende Schritt nennt den Code.

| Schritt | Code | Exit | Felder | Wann |
|---|---|---|---|---|
| 1 | `ka.aufruf` | 64 | stdout leer | Aufruffehler (Abschnitt 2) |
| 2 | `ka.vorgabe` | 78 | `grund` (Code des Laders) | Firmenvorgabe oder Ebenen nicht ladbar; fail closed |
| 3 | `ka.budget_ohne_preise` | 78 | – | Budgets ohne `kosten.preise` (Abschnitt 3.1) |
| 4 | `ka.aus` | 2 | – | Option aus (Abschnitt 6.2) |
| 5 | `ka.export_vorhanden` | 73 | – | Exportdatei gibt es schon |
| 6 | `ka.protokoll_fehlt` | 66 | – | Ordner fehlt oder ist nicht lesbar |
| 7 | `ka.kette_bruch` | 65 | `bruch` (`datei`, `grund`, `zeile` wie Vertrag 5) | Bruch der Kette |
| 8 | `ka.zeile_form` | 65 | `datei`, `feld`, `zeile` | gelesenes Feld einer Kostenzeile verletzt die Form |
| 9 | `ka.waehrung_gemischt` | 65 | `datei`, `zeile` | zweite Währung (Abschnitt 4) |
| 10 | `ka.export_schreiben` | 73 | – | Export nicht schreibbar |
| – | (keiner) | 0 | Abschnitt 6.1 oder 6.3 | Erfolg, auch mit Warnungen |

Die Exitcodes folgen `sysexits.h` wie Vertrag 5 (64) und Vertrag 8. Schritt 4 liegt hinter 2 und 3, damit eine kaputte Vorgabe auch
bei „aus“ auffällt; er liegt vor 5 bis 10, damit „aus“ nichts liest.

## 10. Personenbezug (V)

- Ausgabe und Export tragen nur Kennungen von Projekt, Kunde, Route und Sitzung, Monate, Zeiten, Zahlen und Codes. Sie tragen
  nie ein Pseudonym, einen Namen, einen Pfad oder einen Titel (A12, A104).
- Eine Kennung mit der Vorsilbe `ps_`, `ft_` oder `eh_` ist `ka.zeile_form` (Abschnitt 3.3). So gelangt kein Pseudonym in einen Export,
  auch wenn ein Schreiber es falsch in ein Feld legt.
- Ein Worker ist eine Sitzung, keine Person ((N), Punkt 3). Eine Auswertung je Person gibt es nicht (OPEN 3).

## 11. Mutanten für den Bau (V)

Der Mutationslauf des Crates `kosten` verlangt **0 MISSED** im reinen Kern (`auswerten`, `export_csv` und ihre Helfer) und in der
Zuordnung von Code zu Exit. Grund: Jeder Fehler dort ändert einen Geldbetrag, eine Warnung oder die Erkennung von „aus“. Für das
Lesen von Dateien und Argumenten gilt das Tor des Workspace; ihre Fehler fangen die Aufruf- und Kettenfälle.

Pflichtmutanten, die die Fälle töten müssen:

| Mutant | Fall, der ihn tötet |
|---|---|
| `>` wird `>=` im Vergleich mit der Grenze | `budget-projekt-genau-grenze` |
| Warnung an jeder Zeile über der Grenze statt einmal | `budget-warnung-einmal` |
| Summe des Budgets nicht je Monat zurückgesetzt | `budget-monatswechsel` |
| Startlast nicht im Budget | `budget-startlast-zaehlt` |
| Projekt ohne Kunden zählt zum Kundenbudget | `budget-kunde` |
| keine Angleichung der Einheit oder Teilen statt Malnehmen | `einheit-angleichen`, `einheit-grenze-angleichen` |
| „aus“ nach der Prüfung der Exportdatei | `aus-vor-export` |
| Zeilen außerhalb des Zeitraums gezählt | `zeitraum-filter` |
| `ka.aus` nach dem Lesen der Kette oder mit Export | `aus-vorgabe` |
| abgelehnte Zeile gezählt, andere Zeilenart gezählt | `andere-zeilen` |
| Dezimaltext ohne aufgefüllte Nullen; Startlast nicht als eigene Exportzeile | `export-csv`, `export-betrag` |
| Fehler einer Kostenzeile übersprungen | `zeile-form` |
| Bruch der Kette ignoriert | `kette-bruch` |

## 12. Sichtbare Fälle

Je Datei in `faelle/` ein Fall, außer `aufruf-fehler.json` und `zeile-form.json` mit `varianten`. Felder:

- `einstellung`: `an`, `budgets`, `kunden`, `waehrung`, `einheit` (Abschnitt 3.1); oder `vorgabe_fehler` mit dem Code des Laders;
  oder `firmenvorgabe` mit dem Inhalt der Datei (`null`: die Datei fehlt). Mit `firmenvorgabe` läuft der Fall durch den Anschluss
  selbst: H4 (`regelebenen::vorgabe::laden`), dann `kosten::anschluss::abbilden` mit dem Lader (Abschnitt 3.1).
- `kette`: das Ergebnis der Prüfung nach Vertrag 5, `{"ok": true}` oder `{"ok": false, "bruch": {…}}`; `protokoll_fehlt` `true`
  heißt: Der Ordner fehlt.
- `zeilen`: die Zeilen der Kette in ihrer Folge, je `datei`, `zeile` und `wert`. `wert` nennt nur die Felder aus Abschnitt 3.2 und
  `fassung`; die volle geschlossene Form prüft `formate` vorher.
- `aufruf`: die Argumente nach dem Programmnamen; `@@` ist der Ordner der Kette, `@export` der Pfad der Exportdatei im Wegwerfordner.
- `export_vorhanden`: die Exportdatei gibt es vorher (Inhalt `alt`).
- `varianten`: je Variante `name` und entweder `aufruf` mit `erwartet` (`aufruf-fehler`) oder eine einzige Zeile `wert` an Zeile 1 mit
  dem erwarteten `feld` (`zeile-form`, Erwartung in `erwartet_je_variante`). Die übrigen Felder gelten für jede Variante.
- `erwartet`: `exit`; `stdout` als JSON-Wert (Bytes in RFC 8785) oder `stdout_zeilen` (je Zeile ein JSON-Wert) oder `stdout_leer`;
  `export` (Text der Datei, `null` heißt: es gibt keine Datei, `"alt"`: unverändert). Nennt ein Fall `felder`, vergleicht er nur
  diese Schlüssel der Ausgabe, jeden genau.

| Datei | A86-Prüfkriterium | Rolle |
|---|---|---|
| `aus-vorgabe` | Vorgabe: der Befehl meldet „aus“ | Fall |
| `aus-vor-export` | „aus“ vor der Prüfung der Exportdatei | Fall zur Prüfreihenfolge |
| `an-summen` | Option an: Summen je Projekt, Kunde, Worker, Route, Monat; Startlast eigen | Gegenprobe zu `aus-vorgabe` |
| `budget-projekt-ueberschritten` | Warnung beim Überschreiten von 10 (Budget 10, Aufrufe bis 11) | Fall |
| `budget-projekt-genau-grenze` | keine Warnung bei genau 10 | Gegenprobe |
| `budget-warnung-einmal` | Warnung einmal, nicht davor, nicht danach | Fall |
| `budget-kunde` | Kundenbudget über `kosten.kunden`; Projekt ohne Kunde zählt nicht | Fall und Gegenprobe |
| `budget-startlast-zaehlt` | Startlast zählt zum Budget | Fall |
| `budget-monatswechsel` | Summe beginnt je Monat neu | Gegenprobe |
| `budget-monat-gleich` | gleiche Beträge im selben Monat warnen | Fall zu `budget-monatswechsel` |
| `export-csv` | Export mit Projekt, Kunde und Summe je Zeile | Fall |
| `export-betrag` | Dezimaltext bei Einheit 2; Projekt ohne Kennung zuletzt | Fall |
| `export-vorhanden` | Export überschreibt nie | Gegenprobe |
| `einheit-angleichen` | Einheiten der Zeilen exakt angeglichen | Fall |
| `einheit-grenze-angleichen` | Grenze in die Einheit der Auswertung gehoben | Fall |
| `protokoll-fehlt` | Ordner fehlt | Fall |
| `zeitraum-filter` | nur der Zeitraum zählt | Gegenprobe |
| `andere-zeilen` | nur Kostenzeilen mit Ziel zählen; Vertrag-7-Zeile ohne Projekt | Fall |
| `aufrufe-liste` | Kosten je Aufruf | Fall |
| `kette-bruch` | Bruch endet ohne Summen | Fall |
| `zeile-form` | kaputte Kostenzeile endet ohne Summen | Fall |
| `waehrung-gemischt` | zwei Währungen | Fall |
| `budget-ohne-preise`, `vorgabe-fehler` | Einstellung fail closed | Fall |
| `aufruf-fehler` | Aufruffehler | Fall |
| `anschluss-an` | Einstellung aus der Firmenvorgabe über den Lader: Option an, Kundenbudget mit Warnung | Fall |
| `anschluss-aus` | `kosten.auswertung` `false` in der Firmenvorgabe: der Befehl meldet „aus“ | Gegenprobe zu `anschluss-an` |
| `anschluss-fehlt` | Firmenvorgabe fehlt: Vorgaben, „aus“ | Fall |
| `anschluss-wert-ungueltig` | ungültiger Wert in der Firmenvorgabe: `ka.vorgabe` mit `ebenen.wert_ungueltig` | Fall |

## 13. OPEN

Entscheide des Orchestrators vom 04.12.2026 zu den Punkten 1 bis 3 und 5 bis 7 stehen bei jedem Punkt; der Text davor folgt als „alt:“.

1. **Zeitraum eines Budgets: entschieden.** Der Kalendermonat in UTC gilt (Abschnitt 7); ein Feld `zeitraum` gibt es jetzt nicht
   (Entscheid des Orchestrators, 04.12.2026). alt: „Festgelegt ist der Kalendermonat (Abschnitt 7). Empfehlung: so lassen; braucht die
   Firma Quartal oder Laufzeit eines Projekts, ein Feld `zeitraum` (`monat`, `quartal`, `gesamt`) in `kosten.budgets`. Empfänger:
   Orchestrator, dann der Katalog in `regelebenen`.“
2. **Warnung im laufenden Betrieb: offen für nach dem Pilot.** Nicht in diesem Bau; der Befehl ist offline (Entscheid des
   Orchestrators, 04.12.2026). Offen bleibt die Anzeige im Dienst. Empfehlung: Der Dienst ruft denselben reinen Kern nach jeder
   Kostenzeile und zeigt die Warnung den Admins in der Ansicht, einmal je Budget und Monat, ohne Abbruch. alt: „A86 verlangt die
   Warnung; dieser Vertrag liefert sie offline. Empfehlung: nach dem Bau ruft der Dienst denselben reinen Kern […]. Empfänger:
   Orchestrator.“
3. **Auswertung je Person: wird nicht gebaut** (Entscheid des Orchestrators, 04.12.2026). Bleibt offen mit Empfänger Betreiber.
   Empfehlung: nicht bauen. A86 verlangt sie nicht, und eine Kostenliste je Person ist eine Leistungsauswertung, die eine Mitbestimmung
   braucht. Falls doch: nur je Gruppe mit mindestens fünf Personen. alt: „Empfänger: Orchestrator, Entscheid des Betreibers.“
4. **Projekt in `modell.aufruf`.** Vertrag 7 trägt `kunde`, aber kein `projekt` und kein `startlast`. Empfehlung: Vertrag 7 übernimmt die
   Felder aus dem Nachtrag zu Vertrag 8, wenn das Gateway gebaut wird (Vertrag 8, OPEN 53). Empfänger: Vertrag 7.
5. **Export für das Abrechnungsprogramm der Firma: Form entschieden, Probe offen.** CSV mit Semikolon gilt (Abschnitt 8; Entscheid des
   Orchestrators, 04.12.2026). Offen bleibt die Probe mit dem Abrechnungsprogramm; ein Programm ist nicht bekannt. alt: „Empfehlung: CSV
   mit Semikolon wie Abschnitt 8; Probe mit einer echten Datei, bevor der Bau beginnt. Empfänger: Orchestrator.“
6. **Ort der Auswertung: entschieden.** Das eigene Crate `kosten` gilt (Abschnitt 2; Entscheid des Orchestrators, 04.12.2026). Vertrag
   8, OPEN 51 verweist auf diesen Vertrag; einen Unterbefehl `kette kosten` in `formate` gibt es nicht. alt: „Vertrag 8 schlägt in OPEN
   51 einen Unterbefehl `kette kosten` im Crate `formate` vor. Dieser Vertrag legt ein eigenes Crate `kosten` fest […]. Empfehlung:
   eigenes Crate; Vertrag 8, OPEN 51 verweist dann hierher. Empfänger: Orchestrator.“
7. **Betriebsart 2 ohne Betrag: bekannte Grenze, offen für nach dem Pilot.** Aufrufe über den Tunnel tragen keine Kosten (Vertrag 8,
   OPEN 50) und stehen hier in `ohne_preis`; das gilt als bekannte Grenze (Entscheid des Orchestrators, 04.12.2026). Eine Abrechnung der
   Cloud-Route braucht dafür eine Quelle; bis dahin ist jede Summe mit Cloud-Aufrufen unvollständig und zeigt das. alt: „Empfänger:
   Orchestrator.“

## 14. Bau (Fassung 1, 04.12.2026)

Gebaut im Crate `kosten` (Programm `werkbank-kosten`). Der reine Kern ist `kosten::kern::lauf(args, umgebung)`; Datei, Kette und
Export gehen über die Schnittstelle `Umgebung`. `kosten::datei::DateiUmgebung` ist sie über das Dateisystem. Die Tests
`tests/faelle.rs` lesen alle Fälle aus `faelle/`, `tests/programm.rs` prüft eine echte Kette und das Programm.

- **Einstellung.** `kosten::anschluss::einstellung` liest die Firmenvorgabe und ruft den Lader (Abschnitt 3.1);
  `kosten::anschluss::abbilden` ist derselbe Weg ohne Datei für die Fälle. Eine Einstellung außerhalb der Grenzen aus Abschnitt 3.1
  ergibt weiter `ka.vorgabe` mit dem Grund `kosten.einstellung_ungueltig`; der Kern prüft sie selbst. Den Grund
  `kosten.gegenstelle_fehlt` gibt es nicht mehr. alt: „**Einstellung bis zum Anschluss.** Der Lader in `regelebenen` ist noch nicht
  angeschlossen. Bis dahin endet das Programm nach dem Aufruf mit `ka.vorgabe` und dem Grund `kosten.gegenstelle_fehlt` (Exit 78,
  fail closed). […]“
- **Kette lesen.** Nach `pruefe_quelle` liest der Befehl die Monatsdateien noch einmal. Jede gelesene Zeile muss in `vorher` den
  sha256 der Zeile davor tragen, und die letzte gelesene Zeile muss die letzte geprüfte sein, mit derselben Zahl an Zeilen. Sonst
  endet er mit `ka.kette_bruch` und dem Grund `geaendert_nach_pruefung`. So zählen nur die geprüften Zeilen, auch wenn eine Datei
  dazwischen wächst oder sich ändert.
- **`startlast` `null`** gilt wie ein fehlendes Feld als `false`.
- **Export ohne Einheit.** Gibt es weder eine Zeile mit Betrag noch `kosten.preise`, sind `waehrung` und `einheit` im Export leer und
  `betrag` ist gleich `summe`.
- **Export schreiben.** Die neue Datei heißt `<datei>.neu`. Gibt es sie schon, schreibt der Befehl nichts (`ka.export_schreiben`).
  Das Verknüpfen ohne Ersetzen ist `hard_link`; danach wird `<datei>.neu` entfernt.
- **stdout nicht schreibbar:** Exit 74.
