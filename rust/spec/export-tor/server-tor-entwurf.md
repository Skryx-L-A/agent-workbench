# `exporttor` als Tor am Git-Server (Pre-Receive): Vorlage für die Firma

Stand: 18.12.2026, gebaut, mit den Anwenderrückmeldungen. Die Schnittstelle steht verbindlich im Vertrag
`export-tor` (README.md in diesem Ordner), Abschnitt 13.8; dieses Blatt fasst sie für die Firma zusammen. Den Hook auf dem Server
richtet die Firma ein; das Produkt liefert das Programm `wb-export-tor`, den Vertrag, die Fälle und ein Beispielskript
(`server-pre-receive.sh`). Was der Vertrag in den Abschnitten 6 bis 9 festlegt, gilt unverändert; dieses Blatt nennt nur, was der
Server anders macht.

## 1. Zweck und Grenze

- Der Server entscheidet, ob ein Stand in ein Zielrepo darf (Anforderung A160). Der lokale Hook `pre-push` bleibt die frühe Warnung;
  ein Push ohne lokalen Hook wird am Server geprüft. Die Entscheidung des Servers gilt unabhängig vom lokalen Hook.
- Server: GitLab Community Edition, selbst betrieben. Die Push-Regeln von GitLab sind Premium; das Tor läuft als Server-Hook
  `pre-receive`, zuerst je Repo, später global. Erstes Lieferziel ist Linux x86-64.
- Der Server prüft denselben Inhalt wie der lokale Hook: gesperrte Zweige mit Freigabe (Stufe 5), Branchmodell und Ticket-Schlüssel
  am Commit-Anfang (Stufen 6 und 7), Agenten-Dateien, Sperrliste, Geheimnisse, Schlüsselpfade, Fragen an Personen, Kennzeichnung,
  Entwurfsmarkierung, Identität und Trailer (Stufen 11 bis 18).
- Dazu nur am Server: kein Ersetzen von Commits (kein Nicht-Vorspulen), höchstens ein Release-Zweig `release/<X.Y.Z>` zugleich und
  Jira-Befehle in Commit-Nachrichten nur mit eigener Freigabe (Abschnitt 5).
- Jedes Repo mit dem Hook ist erfasst: Ein Ziel, das nicht in `push_tor.zielrepos` steht, und ein fehlendes Projekt lehnen ab.
- Nicht am Server: die Stufen, die nur der lokale Hook kennt (`et.agentenref`, `et.entwurf_offen`, die Startprüfung
  `einrichtung-pruefen`). Sie hängen am Rechner des Nutzers.
- Anmeldung und Rechte am Server (wer pushen darf) bleiben beim Git-Server. Das Tor prüft den Inhalt, nicht die Person.

## 2. Aufruf

Der Hook `pre-receive` ruft das Programm einmal je Push auf und gibt ihm stdin unverändert weiter:

```
wb-export-tor hook pre-receive --optionen <pfad> [--pflichten <pfad>] [--verbraucht <pfad>] [--zuordnung <pfad>]
                               [--freigaben <ordner>]
```

- `--optionen`: die Optionen des Tors für dieses Repo, im Schema `optionen` des Vertrags (Abschnitt 5). Pflicht.
- `--pflichten`: die Pflichtendatei (Abschnitt 10.1), wenn Kennzeichnung oder Entwurfsmarkierung gelten.
- `--verbraucht`: die Liste der verbrauchten Freigaben, eine JSON-Liste von Texten (Anfang `[]`). Pflicht, sobald ein Push eine
  Freigabe nennt.
- `--zuordnung`: die zentrale Liste Repo-ID → Adresse, Projekt und Kunde (Abschnitt 3).
- `--freigaben`: der Ordner, in den die Freigabestelle die Freigaben schreibt (Abschnitt 6). Pflicht, sobald ein Push eine Freigabe
  nennt.
- Das Programm liest nur diese Dateien, stdin, `GL_REPOSITORY` und die Push-Optionen von git. Es läuft im Repo, das den Push empfängt.
- Alle Dateien liegen auf dem Server und sind für Nutzer nicht schreibbar.

Beispiel: `server-pre-receive.sh` in diesem Ordner. Es nimmt je Repo-ID einen Ordner mit Optionen und Pflichten an, eine zentrale
Zuordnung und begrenzt die Laufzeit auf 60 Sekunden.

## 3. Zuordnung des Repos

Die Datei `--zuordnung` ist die zentral versionierte, serverseitig verwaltete Liste, strenges JSON:

```json
{"fassung": 1, "repos": [{"repo_id": "42", "url": "https://git.example.invalid/team/produkt.git", "projekt": "p-beispiel", "kunde": null}]}
```

- `repo_id`: die stabile GitLab-Repo-ID als Text. Das Programm nimmt den Eintrag, den `GL_REPOSITORY` (`project-<id>`) nennt; die
  Zuordnung stammt nie aus dem Push.
- `url`: die Adresse des Repos in https- oder ssh-Form. Sie ist `ziel.url` der Eingabe; mit ihr vergleicht das Tor die Einträge
  in `push_tor.zielrepos`.
- `projekt`: der Schlüssel des Projekts oder `null`. Mit `null` gilt `push_tor.repo_projekte` der Optionen.
- `kunde`: der Schlüssel des Kunden oder `null`.
- Ohne `--zuordnung` gilt der einzige Eintrag von `push_tor.zielrepos` als Ziel. Mit keinem oder mehreren Einträgen, bei einer
  ungültigen Datei, ohne `GL_REPOSITORY` und für eine ID ohne Eintrag lehnt das Programm ab (`et.vorgabe_ungueltig`, rc 66).

## 4. Eingabe, die das Programm baut

Das Programm baut je Ref-Zeile (`<alt> <neu> <ref>`) das JSON aus Abschnitt 6.2 des Vertrags:

| Feld | Quelle am Server |
|---|---|
| `fassung`, `seite` | `1`, `push` |
| `projekt`, `kunde` | aus der Zuordnung (Abschnitt 3) |
| `ziel.url` | `url` der Zuordnung |
| `ziel.zweig` | `<ref>` ohne `refs/heads/`; ein anderer Ref mit vollem Namen |
| `ziel.hauptzweig` | der Zweig, auf den HEAD des Server-Repos zeigt |
| `commits` | die Commits, die `<neu>` erreicht und der Ausgangsstand nicht, je mit Hash, Nachricht, Autor und Committer roh; ein annotierter Tag wie in Abschnitt 6.2 |
| `aenderungen` | der Unterschied der Bäume vom Ausgangsstand zum neuen Kopf mit vollem Inhalt, dazu jede Fassung, die ein neuer Commit schrieb |
| `freigabe` | die passende Freigabe dieses Refs (Abschnitt 6), sonst `null` |

- Ausgangsstand: Für einen bestehenden Ref ist er `<alt>`. Für einen neuen Zweig oder Tag ist er der Hauptzweig des Servers vor dem
  Push. So prüft der Server je Zielref alle neuen Inhalte, auch Commits, die ein anderer Ref schon hat, und jeden Zwischenstand.
- Ein Löschpush (`<neu>` ist der Null-Hash) steht wie in Abschnitt 6.2 („Löschpush“) in der Eingabe: Er prüft Ziel und Zweigsperre;
  ein gesperrter Zweig braucht auch zum Löschen eine Freigabe.
- Tags: Ein neuer Tag wird wie ein neuer Ref geprüft; ein Tag, der auf einen anderen Commit wechselt, lehnt ab (kein Vorspulen).
- Die neuen Objekte liegen während `pre-receive` in der Quarantäne von git; das Programm liest sie über die Variablen, die git dem
  Hook setzt.

## 5. Entscheidung, Ausgabe und Exitcodes

Ausgabe und Codes sind die des Vertrags (Abschnitte 6.3 und 6.4). git nimmt den Push nur mit rc 0 an.

| rc | Bedeutung | Folge am Server |
|---|---|---|
| 0, `erlaubt` | Inhalt geprüft, nichts gefunden | Push angenommen |
| 1 | Ablehnung, Code in `code` | ganzer Push abgelehnt |
| 64, 65, 66 | Aufruf, Eingabe oder Optionen ungültig | ganzer Push abgelehnt (fail closed); dem Betrieb melden |
| 70 | interner Fehler | ganzer Push abgelehnt (fail closed); dem Betrieb melden |
| jeder andere rc, Abbruch, Zeitüberschreitung | nicht vorgesehen | ganzer Push abgelehnt (fail closed) |

- Ein Push ist eine Einheit (Anregung T1): Das Programm prüft alle Ref-Änderungen und gibt eine Entscheidung für den ganzen Satz.
  Lehnt ein Ref ab, ändert der Server keinen Ref. Der Code ist der des abgelehnten Refs mit der frühesten Stufe; die Reihenfolge der
  Zeilen ändert nichts.
- Stufen nur am Server: `et.kein_vorspulen` (ein Push ersetzt Commits eines Zweigs oder verschiebt einen Tag; für jeden Zweig),
  `et.release_offen` (ein zweiter Release-Zweig, solange einer am Server besteht oder derselbe Push zwei anlegt), `et.zweig_modell`
  auch für `release/<name>` ohne die Form `X.Y.Z`, `et.jira_befehl` (ein Jira-Befehl wie `PRJ-1 #close` ohne eigene Freigabe) und
  `et.ziel_nicht_eingetragen`.
- Was der Nutzer sieht: git zeigt stdout und stderr des Hooks mit `remote:` davor. stdout ist die Antwortzeile aus Abschnitt 6.3 mit
  Code, festem Grund und Funden (Datei, Zeile, Stufe), nie ein gefundener Wert. Am Ende steht das Feld `refs`: je Ref Name,
  Entscheidung, Code, die Hashes seiner neuen Commits und seine Funde (Vertrag 13.8). stderr endet mit `wb-export-tor: <code>`.
- Eine Eingabe über 64 MiB endet mit `et.eingabe_gross`; der Push wird abgelehnt.

## 6. Freigaben am Server

- Die Freigabe eines Menschen stammt aus einer getrennten Freigabestelle, nicht aus dem Agentenkontext und nicht aus dem Push. Die
  Stelle schreibt je Freigabe eine Datei `<ordner>/<kennung>.json`:

  ```json
  {"kennung": "fg-beispiel-1", "art": "push", "repo_id": "42", "ref": "refs/heads/main",
   "alt": "<voller Hash>", "neu": "<voller Hash>", "gueltig_bis": <Sekunden seit 1970>}
  ```

- Die Freigabe ist je Ref an das Repo und die vollständige Zustandsänderung gebunden: Repo-ID, voller Ref-Name, alter und neuer
  Stand (Null-Hash für Anlegen und Löschen) und eine Frist in Sekunden seit 1970 (UTC). Der Git-Adapter nutzt dieselben Namen.
- Der Push nennt nur die Kennung: `git push -o wb-freigabe=<kennung> origin main`. Die Push-Option ist ein Verweis und bescheinigt
  selbst keine Zustimmung. Der Server muss Push-Optionen annehmen: `git config receive.advertisePushOptions true`.
- Jira-Befehle mit Außenwirkung in Commit-Nachrichten brauchen eine eigene Freigabe der Art `jira`, genannt mit
  `-o wb-jira-freigabe=<kennung>`. Eine Push-Freigabe ersetzt sie nicht.
- Eine Freigabe, die fehlt, nicht lesbar ist, abgelaufen ist oder nicht zu Repo, Ref, altem und neuem Stand passt, lehnt ab
  (`et.freigabe_ungueltig`). Eine Option in anderer Form, eine doppelte Kennung oder eine Freigabe ohne `--verbraucht` oder
  `--freigaben` lehnt den Push ab (`et.eingabe`).
- Nimmt der Server den ganzen Satz an, trägt das Programm jede genutzte Kennung **vor** dem Annehmen in die Liste `--verbraucht` ein,
  unter einer Sperre der Datei (auch bei parallelen Pushs). Lehnt ein Ref desselben Pushs ab, bleibt jede Freigabe unverbraucht.
  Dieselbe Kennung geht danach nie wieder durch; ein gescheiterter Push braucht eine neue Freigabe.

## 7. Prüfen gegen den Git-Server der Firma

- Die Fälle des Vertrags laufen ohne den Server der Firma: `h-server-inhalt`, `h-server-freigabe`, `h-server-refs`,
  `h-server-zuordnung`, `h-server-verlauf` und `h-server-firmenregeln` in `faelle/` und `erwartet/`. Ein Repo ohne Arbeitsbaum steht
  dort für den Server, sein Hook `pre-receive` setzt `GL_REPOSITORY` und ruft das gebaute Programm, und das Arbeitsrepo pusht ohne
  eigenen Hook.
- Abnahme der Firma (Vertragsreview): ein Testrepo mit synthetischen Daten; erlaubter Vorlauf, verweigerte Policy-Verletzung,
  fehlende und verbrauchte Freigabe, gemischter Mehrfach-Ref-Push und parallele Release-Anlagen.

## 8. Offene Punkte mit der Firma

1. Freigabestelle: Wer betreibt sie, und wie gelangen ihre Dateien in den Ordner `--freigaben` (Abschnitt 6)?
2. Parallele Release-Anlagen: git sperrt jeden Ref beim Schreiben; zwei Pushs mit zwei verschiedenen Release-Zweigen zugleich sieht der
   zweite Hook erst, wenn der erste angenommen ist. Ob GitLab die Hooks paralleler Pushs eines Repos nacheinander ausführt, zeigt das
   Testrepo der Firma.
3. Jira-Key im Zweignamen: nur dort, wo die Projektvorgabe ihn verlangt (Branchmodell des Projekts, Abschnitt 5 des Vertrags).
