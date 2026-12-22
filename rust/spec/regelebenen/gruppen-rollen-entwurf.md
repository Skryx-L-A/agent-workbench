# Entwurf: Schnittstelle für Gruppen und Rollen aus dem Identitätsdienst der Firma (A211)

Der Entwurf vom 18.12.2026 ist in den Vertrag übernommen und gebaut: `README.md` in diesem Ordner, Abschnitt 15.23 „Gruppen und Rollen
aus dem Identitätsdienst der Firma“. Dort stehen Datei, Abbildung, Regeln der Wirkung, Codes, Fälle und die offenen Fragen an den Anwender.
Diese Datei bleibt als Verweis, weil der Entwurf unter diesem Namen verteilt wurde.

Abweichungen vom Entwurf (Entscheide des Vertragsinhabers, 18.12.2026, je mit Grund in Abschnitt 15.23):

- Rollen binden nur an stabile Kennungen (Anwenderanregung): eine Gruppe ist das Paar aus `quelle` und `kennung`, `name` ist nur
  Anzeige; die Person steht mit einer verifizierten Kennung ihrer Quelle in der Datei. Die Abbildung nennt Gruppen als Objekte, `teams`
  ist eine Liste mit dem Schlüssel `gruppe`. Das Feld für den Anschluss heißt `anschluss`.
- Anwenderrückmeldung (18.12.2026): Die Datei ist ein atomar geschriebener Snapshot eines verwalteten Dienstes, gilt höchstens 15 Minuten
  (statt 24 Stunden) und wird mindestens alle 5 Minuten erneuert; der Dienst liest sie im Lauf neu. Die Person steht mit Aussteller und
  Subjekt (OIDC) und der Plattform-Konto-ID (`konto_id`), die das Produkt gegen das System prüft.
- Die Zeit ist nur UTC mit `Z`; zum Zeitpunkt `gueltig_bis` ist die Datei abgelaufen.
- Die Abbildung hat genau die Schlüssel `datei`, `admins`, `einsicht` und `teams`; ein anderer Schlüssel ist ein Ladefehler.
- Teams bleiben bei einer fehlenden oder ungültigen Datei aus der letzten gültigen Datei (Einschränkung, kein Recht).
- Mehrere Teams je Person verschärfen gemeinsam (gebaut). Offen sind die Gruppen im Dienst, der Leser unter Windows und die Zeilen in der
  Kette des Protokolls (Abschnitt 15.23.7).
