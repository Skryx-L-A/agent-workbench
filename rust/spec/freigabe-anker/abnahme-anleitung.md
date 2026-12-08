# Abnahme mit echter Eingabe (Befund W3)

Diese Anleitung gehört zum Vertrag Freigabe-Anker, Abschnitt 5.6 und 11.4. Sie beschreibt die Abnahmen
`abnahme-echte-eingabe-macos`, `-windows` und `-linux`. Erst wenn alle drei bestanden sind, darf ein Fall `gebaut: true`
tragen. Die Person startet, berührt und liest ab. Alles andere bereitet der Bau vor.

## Stand

Der erste Schnitt baut nur den Kern ohne Plattform (Crate `rust/crates/anker`). Er prüft eine echte Assertion mit
Ed25519-Schlüssel (EdDSA). Noch fehlen:

- der Anker-Dienst je System mit Endpunkt, der Client `werkbank-freigabe` als Programm und die Brücke mit der Anzeige des
  Bezugs: kommt mit Schnitt 2;
- die Prüfung von ES256 (P-256). Touch ID und Windows Hello signieren in der Regel mit ES256: kommt mit Schnitt 2;
- der Befehl `werkbank-anker geraet-eintragen` (Entscheidung E7) und die Einrichtung auf dem Testrechner: kommt mit
  Schnitt 3.

Bis dahin ist keine der drei Abnahmen durchführbar. Jede trägt `nicht gemessen`.

## Ablauf, gleich auf jedem System

Vorbereitet vom Bau, ohne die Person: Testrechner mit gebautem Anker, eingetragenes Gerät, ein Testkernstand im Eingang,
ein Terminal ohne Agenten. Der Befehl der Abnahme schreibt jedes Ergebnis selbst in eine Datei. Er kommt mit Schnitt 2.

Die Person macht drei Versuche:

1. **Normal.** Sie startet den Befehl. Die Brücke zeigt Paket, Fassung und Quelle. Die Person liest die Anzeige mindestens
   eine Sekunde lang und bestätigt dann am Gerät.
2. **Ohne Berührung.** Sie startet den Befehl erneut und berührt das Gerät nicht. Nach Ablauf der Zeit endet der Versuch
   von selbst.
3. **Zu schnell.** Sie startet den Befehl erneut und bestätigt sofort, in weniger als einer Sekunde.

Danach liest sie die Datei mit den Ergebnissen ab. Erwartet ist:

| Versuch | Antwort des Ankers | Flags UP und UV | Zeit bis zur Antwort | Zeilen der Kette |
|---|---|---|---|---|
| 1 | `bestaetigt` | beide gesetzt | ab 1000 ms | genau eine Zeile `kern.bestaetigt` |
| 2 | keine Assertion, keine Bestätigung | – | – | keine neue Zeile `kern.bestaetigt` |
| 3 | `anker.nachweis_zu_schnell` | beide gesetzt | unter 1000 ms | genau eine Zeile `kern.abgelehnt` |

Die Person trägt die vier Messwerte je Versuch in das Ergebnis der Abnahme ein. Weicht ein Wert ab, ist die Abnahme rot.

## macOS

- **Starten:** den Befehl der Abnahme im Terminal ohne Agenten. Kommt mit Schnitt 2.
- **Berühren:** den Touch-ID-Sensor der Tastatur des Testrechners, nur wenn Versuch 1 oder 3 es verlangt.
- **Ablesen:** die Datei mit den Ergebnissen, Pfad nennt der Befehl. Kommt mit Schnitt 2.

## Windows

- **Starten:** den Befehl der Abnahme in einer Eingabeaufforderung ohne Agenten. Kommt mit Schnitt 2.
- **Berühren:** den Fingerabdrucksensor, oder die PIN von Windows Hello eingeben, wenn das Fenster von Windows Hello
  erscheint.
- **Ablesen:** die Datei mit den Ergebnissen, Pfad nennt der Befehl. Kommt mit Schnitt 2.

## Linux

- **Starten:** den Befehl der Abnahme im Terminal ohne Agenten, der FIDO2-Schlüssel steckt am USB. Kommt mit Schnitt 2.
- **Berühren:** erst die PIN des Schlüssels eingeben, dann den Schlüssel berühren, wenn er blinkt.
- **Ablesen:** die Datei mit den Ergebnissen, Pfad nennt der Befehl. Kommt mit Schnitt 2.

## Was die Person nicht tut

Sie bestätigt nie in einem Fenster eines Agenten. Sie tippt keinen Befehl in ein Fenster, in dem ein Agent läuft. Sie
gibt keine PIN und kein Kennwort in eine Datei.
