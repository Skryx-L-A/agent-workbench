# Vertrag `welt`: Agenten-Träger, Tickets und Welt (Fassung 2)

Stand: 16.12.2026. Grundlage ist `development`. Fundstellen ohne Präfix liegen unter `rust/`. Fundstellen mit
`shell/` oder `docs/` liegen im alten Stack desselben Repos; ihre Zeilennummern gelten für den Stand, auf dem dieser
Zweig beginnt. „(H)“ heißt hergeleitet, nicht aus einer Quelle übernommen. „(N)“ heißt neu in diesem Vertrag.

Der Vertrag legt die Logik der Welt fest: Agenten, Menschen, Tickets, Fragen, Kanal und Direktchats, dazu die
Ticketstände und die Rechte. Er ist ausführbar gemeint. Der Kern `crates/welt` setzt ihn um; die Tests des Crates
(`crates/welt/src/tests/`) sind die Abnahmefälle aus Abschnitt 9. Der Dienst `crates/weltdienst` hält den Kern und legt
die Welt ab (Abschnitte 6 und 10); seine Tests (`crates/weltdienst/src/tests/`) sind die Abnahmefälle aus 10.6.

## 1. Zweck und Abgrenzung

### 1.1 Agenten-Träger und Terminalträger

- Der **Agenten-Träger** hält den Zustand einer Welt und entscheidet, welcher Agent wann woran arbeitet. Er weckt
  Agenten, nimmt Ergebnisse an und führt die Tickets. Er ist neu im Neubau.
- Der **Terminalträger** ist der Crate `crates/traeger` mit dem Vertrag `spec/traeger`. Er hält PTY und Raster je
  Sitzung. Dieser Vertrag ändert ihn nicht und benutzt ihn nicht.
- Der Agenten-Träger besteht aus zwei Teilen. Der **Kern** (`crates/welt`) ist reine Logik: Handlungen hinein,
  Wirkungen hinaus. Er hat keine Uhr, keinen Zufall und kein I/O, wie `crates/zustandskern` (`spec/zustandskern/VERTRAG.md`,
  Abschnitt 1). Der **Dienst** liest und schreibt die Ablage, misst die Herkunft der Aufrufer und startet Läufe. Den
  Teil, der den Kern hält und die Ablage führt, baut der Crate `crates/weltdienst` (Abschnitt 10, Entscheid zu OPEN 1).
  Messen der Herkunft und Starten der Läufe kommen mit dem Anschluss in `lauf`, `start` und `dienst` (OPEN 1).

### 1.2 Welt und Raum

- Eine **Welt** ist ein Arbeitszusammenhang: ein Mensch, ein the maintainers, weitere Agenten, ihre Tickets, Fragen und
  Nachrichten. Sie entspricht der Weltablage des alten Stacks (`the previous implementation`).
- Ein **Raum** ist die Einheit am Firmenserver mit Modellweg und Rechten (A06, `spec/stelle`, `spec/gateway`). Ein Lauf
  eines Agenten findet in einem Raum statt. Eine Welt kennt den Raum ihrer Läufe nur als Namen in der
  Laufanforderung (Abschnitt 5.1). Ob eine Welt genau einen Raum hat, ist OPEN 2.

### 1.3 Pilot und Ausbau

- **Pilot** (Projektentscheid 16.11.2026, Anforderungsliste Zeile 49): Von Tickets und Welt gehört nur das Ticket als
  Ergebnisablage des Zugs zum Pilot. Der Pilot braucht die Handlungen `Anlegen`, `Uebernehmen`, `Ergebnis`,
  `Abnehmen`, `Zurueckgeben` und `Verwerfen`. Ein Zug legt sein Ergebnis als Ticket `zur Abnahme` ab, nie als
  `abgenommen` (Anforderungsliste, Tor der Stufe 3).
- **Im Kern schon jetzt**, weil die Sicherheitsregeln daran hängen: Prüfung, Risiko, Parken und Wecken, Fragen,
  Wiederöffnen, Unterbrechen und Fortsetzen, Hierarchie mit Elternfortschritt, Kanal und Direktchat.
- **Nach dem Pilot**: Fertig-Liste je Ticket, Grenzen (Frist, Runden), Zyklus, WIP-Grenze, Backlog-Reihenfolge,
  Datenklasse je Ticket (`the previous implementation`), fremde Ticketsysteme (`the previous implementation`),
  Rechteanträge, Agentenprofile, Gedächtnis, Skills, Ereignis-Abo, Mobilbeleg, Rückweg in die Sitzungs-Inbox,
  mehrere Menschen je Welt (OPEN 3).

## 2. Datenmodell

Alle Kennungen folgen der Form des alten Stacks: 1 bis 64 ASCII-Zeichen aus Buchstaben, Ziffern, Punkt,
Unterstrich und Bindestrich, das erste Zeichen ein Buchstabe oder eine Ziffer (`the previous implementation`).

### 2.1 Akteur

Jede Handlung trägt genau einen Akteur. Der Kern prüft die Herkunft nicht; das macht der Dienst (Abschnitt 5.3).

| Akteur | Bedeutung |
|---|---|
| `Mensch(k)` | Der Mensch der Welt mit Kennung `k`, gemessen vom Dienst. Ein anderer Name als der eingetragene Mensch gilt als unbekannt. |
| `Admin(k)` | Ein gemessener Mensch in der Rolle Admin des Betriebs. Er setzt Einstellungen der Welt, sonst nichts (N). |
| `Agent(k)` | Ein eingetragener Agent der Welt. Seine Stufe und sein Team liest der Kern aus dem Bestand. |
| `System` | Der Agenten-Träger selbst. Er weckt und unterbricht, sonst nichts (N). |

Eine Handlung nennt nie eine Rolle. Im alten Stack war `--rolle` ein Argument, das nur gegen das Profil geprüft
wurde (`the previous implementation`). Im Neubau entfällt das Argument ganz (Regel R-WELT-ROLLE).

### 2.2 Welt

| Feld | Inhalt |
|---|---|
| `kennung`, `name` | Kennung und Anzeigename. Die Kennung hängt nicht vom Namen ab (`the previous implementation`). |
| `zustand` | `laeuft`, `pausiert` oder `gestoppt` (`the previous implementation`). |
| `mensch` | Kennung des einen Menschen der Welt (`the previous implementation`). |
| `agenten` | Agenten nach Kennung. Genau einer hat die Stufe `hauptagent`. |
| `tickets`, `fragen` | Tickets und Fragen nach Kennung. |
| `kanal` | Nachrichten des Weltkanals in Reihenfolge. |
| `direktchats` | Nachrichten je Paar aus zwei Teilnehmern. |
| `dod` | Definition of Done der Welt als Liste von Punkten, leer erlaubt (`the previous implementationff.`). |
| `risiko_abnahme` | Einstellung `mensch` oder `pruefer_oder_mensch`, Vorgabe `pruefer_oder_mensch` (`the previous implementation`). |

Reserviert sind die Kennung des Menschen und die Namen `mensch`, `system` und `admin`. Kein Agent trägt sie
(`the previous implementation`, im Neubau gekürzt auf die Namen, die der Kern kennt).

### 2.3 Agent

| Feld | Inhalt |
|---|---|
| `kennung` | Kennung des Agenten. |
| `stufe` | `hauptagent`, `teamleiter` oder `mitglied` (`the previous implementation`). |
| `team` | Name des Teams oder leer. |
| `zustand` | `aktiv`, `pausiert`, `gestoppt` oder `archiviert` (`the previous implementation`). |

Modell, Werkzeuge und Rechte des Laufs gehören zum Profil und kommen nach dem Pilot (OPEN 6).

### 2.4 Ticket

| Feld | Inhalt |
|---|---|
| `kennung`, `titel`, `ziel` | Kennung, Titel (höchstens 500 Zeichen), Ziel (höchstens 20 000 Zeichen; `the previous implementation`). |
| `art` | `vorhaben`, `story`, `task`, `subtask`, `auftrag` (Vorgabe), `fehler`, `recherche`, `pruefung`, `skill_vorschlag` (`the previous implementation`). |
| `stand` | Einer der Stände aus Abschnitt 3. |
| `absender` | Der Akteur, der das Ticket angelegt hat. |
| `adressaten`, `team` | Wer das Ticket übernehmen darf: die genannten Agenten und die Agenten des Teams. |
| `bearbeiter` | Der Agent, der es übernommen hat, oder leer. |
| `rueckgabe_an` | Das Rückgabeziel: nach Rückgabe, Wecken oder Antwort die Agenten, an die das Ticket allein geht. |
| `eltern`, `abhaengigkeiten` | Elternticket und Tickets, die vorher abgenommen sein müssen. |
| `risiko` | Menge aus `schnittstelle`, `datenaufbau`, `zugangsdaten`, leer heißt normal (`the previous implementation`). |
| `ergebnis`, `fassung` | Das letzte Ergebnis (Text, Commit, Verfasser) und die Zahl der Ergebnisfassungen. |
| `pruefung` | Prüfer, Fassung, Anfordernder, Urteil `bestanden` oder `maengel` oder noch leer. |
| `abnahme` | Wer abgenommen hat, in welcher Rolle (`mensch`, `pruefer`, `fuehrung`), Grund, Bemerkung. |
| `parken` | Grund und Weckbedingung: Zeitpunkt (Sekunden, vom Aufrufer) oder Warteticket. |
| `frage` | Die offene Frage, an der das Ticket hängt. |
| `version` | Zähler, der mit jeder Änderung des Tickets um 1 steigt (`the previous implementation`). |

Erlaubte Elternketten: `vorhaben > story > task > subtask`, höchstens drei Ebenen (`the previous implementation`).
Ein Eltern ist nicht `abgenommen` und nicht `verworfen` (`the previous implementation`).

### 2.5 Frage, Kanal, Direktchat

- Eine **Frage** hat Kennung, Fragesteller, Text und Stand `offen`, `beantwortet` oder `zurueckgenommen`
  (`the previous implementationff.`). Die Antwort trägt den Menschen als Absender.
- Eine **Nachricht** hat eine laufende Nummer je Welt, den Absender (immer der Akteur der Handlung), den Text und
  die benannten Empfänger. Im Kanal sieht sie jeder; geweckt werden nur die Empfänger.
- Ein **Direktchat** gehört genau zwei Teilnehmern. Der Schlüssel ist das sortierte Paar ihrer Kennungen.

## 3. Ticketstände und Übergänge

### 3.1 Stände

`triage`, `offen`, `laeuft`, `wartet`, `braucht_dich`, `zur_abnahme`, `in_pruefung`, `abgenommen`,
`zurueckgegeben`, `verworfen`, `unterbrochen` (`the previous implementation`). Endstände sind `abgenommen` (nur über
Wiederöffnen verlassbar) und `verworfen` (endgültig).

### 3.2 Übergänge

„Führung“ heißt: der the maintainers der Welt oder der Teamleiter des Teams, das am Ticket steht. „Abnehmer“ heißt:
der Mensch oder die Führung, nie der Bearbeiter und nie der Verfasser des Ergebnisses.

| Handlung | Von | Nach | Wer | Herkunft |
|---|---|---|---|---|
| `Anlegen` ohne Adressaten und Team | neu | `triage` | Mensch, jeder aktive Agent | `the previous implementation` |
| `Anlegen` mit Adressaten oder Team | neu | `offen` | Mensch, jeder aktive Agent | `the previous implementation` |
| `Annehmen` | `triage` | `offen` | Mensch, the maintainers | `the previous implementation` |
| `Uebernehmen` | `offen`, `zurueckgegeben` | `laeuft` | der Agent selbst, adressiert, aktiv | `the previous implementation` |
| `Ergebnis` | `laeuft` | `zur_abnahme` | nur der Bearbeiter | `the previous implementation` |
| `Parken` | `laeuft` | `wartet` | nur der Bearbeiter | `the previous implementation` |
| `Wecken` | `wartet` | `offen` | System | `the previous implementation` |
| `BrauchtDich` | `laeuft`, `wartet` | `braucht_dich` | Mensch, the maintainers | `the previous implementation` |
| `FrageBeantworten` | `braucht_dich` | `offen` | nur der Mensch | `the previous implementation` |
| `FrageZuruecknehmen` | `braucht_dich` | `offen` | Fragesteller, Mensch | (H), OPEN 8 |
| `PruefungAnfordern` | `zur_abnahme` | `in_pruefung` | Abnehmer | `the previous implementation` |
| `Pruefnotiz` | `in_pruefung` | `zur_abnahme` | nur der eingetragene Prüfer | `the previous implementation` |
| `Abnehmen` | `zur_abnahme` | `abgenommen` | Abnehmer; bei Risiko Abschnitt 4.3 | `the previous implementation` |
| `Zurueckgeben` | `zur_abnahme` | `zurueckgegeben` | Abnehmer | `the previous implementation` |
| `WiederOeffnen` | `abgenommen` | `zurueckgegeben` | Abschnitt 4.4 | `the previous implementation` |
| `Verwerfen` | jeder Stand außer `abgenommen`, `verworfen` | `verworfen` | Absender, the maintainers, Mensch | `the previous implementation` |
| `Umadressieren` | `offen`, `zurueckgegeben`, `laeuft`, `wartet`, `braucht_dich`, `unterbrochen` | gleich, aus `laeuft` nach `offen` | Abschnitt 4.2 | `the previous implementation` |
| `Unterbrechen` | `laeuft`, `zur_abnahme`, `in_pruefung` | `unterbrochen` | System, Mensch, the maintainers | `the previous implementation` |
| `Fortsetzen` | `unterbrochen` | `in_pruefung`, `zur_abnahme` oder `offen` | Mensch, Führung | `the previous implementation` |
| Elternfortschritt | Eltern in `triage`, `offen`, `zurueckgegeben` | `zur_abnahme` | Folge einer Abnahme | `the previous implementation` |

Jeder andere Übergang wird mit `falscher_stand` abgelehnt.

### 3.3 Regeln, die bleiben

1. **Exklusive Übernahme.** Nur der Agent selbst übernimmt, nur aus `offen` oder `zurueckgegeben`, nur wenn er
   adressiert ist, aktiv ist und kein anderes Ticket in `laeuft` hält; die Welt muss laufen; alle Abhängigkeiten sind
   abgenommen (`the previous implementation`). Eine verworfene Abhängigkeit erfüllt nie (`the previous implementation`).
2. **Prüfer nie der Bearbeiter.** Der Prüfer ist ein aktiver Agent und weder Bearbeiter noch Verfasser des
   Ergebnisses (`the previous implementation`, `:2418-2419`). Bei einem Risikoticket ist er außerdem weder der
   Anfordernde der Prüfung noch der Absender des Tickets (`the previous implementation`).
3. **Rückgabe nur an den Rückgeber.** Nach `Zurueckgeben`, `WiederOeffnen`, `Wecken` und `FrageBeantworten` steht
   das Rückgabeziel: der Bearbeiter, der das Ticket zurückbekommt, sonst die Adressaten. Die Zustellung geht nur
   dorthin (`the previous implementation`, `the previous implementation`). Der Vertrag liest
   „Rückgeber“ als den Bearbeiter, der das Ergebnis abgegeben hat (OPEN 4).
4. **Elternfortschritt.** Ist das letzte nicht verworfene Kind abgenommen, geht das Eltern aus `triage`, `offen` oder
   `zurueckgegeben` nach `zur_abnahme`; das Ergebnis schreibt `System`. Nur verworfene Kinder heben das Eltern nicht
   (`the previous implementation`).
5. **Abnahme nie aus dem Endstand.** `abgenommen` wird nie verworfen (`the previous implementation`).
6. **Pflichtbemerkungen.** Abnahme mit Grund `teilweise` und Abnahme trotz Urteil `maengel` brauchen eine Bemerkung
   (`the previous implementation`, `:2513`). Hat die Welt eine Definition of Done, bestätigt die Abnahme sie
   (`the previous implementation`).
7. **Rest bei `teilweise`.** Die Abnahme mit Grund `teilweise` legt ein Rest-Ticket `<kennung>-rest` an, sonst
   `<kennung>-rest-2` bis `-rest-99` (`the previous implementation`).
8. **Wecken.** Ein geparktes Ticket wird geweckt, wenn seine Weckzeit erreicht ist oder sein Warteticket abgenommen
   oder verworfen ist (`the previous implementation`).
9. **Fortsetzen.** Ein unterbrochenes Ticket mit offener Prüfung geht nach `in_pruefung`, eines mit Ergebnis nach
   `zur_abnahme`, sonst nach `offen` (`the previous implementation`).
10. **Optimistische Version.** Eine Handlung kann die erwartete Version des Tickets nennen. Weicht sie ab, lehnt der
    Kern mit `version_konflikt` ab (`the previous implementation`).

### 3.4 Was sich ändert, mit Grund

1. **Keine Rolle im Aufruf** (R-WELT-ROLLE). Grund: Das alte Argument war nie ein Beleg (`the previous implementation`).
2. **Der Mensch übernimmt kein Ticket.** Im alten Stack durfte ein externer Akteur für einen Agenten übernehmen
   (`the previous implementation`). Grund: Arbeit und Abnahme bleiben getrennt; ein Mensch, der übernimmt, könnte sein
   eigenes Ergebnis abnehmen.
3. **Niemand nimmt die eigene Arbeit ab** (R-WELT-ABNAHME). Im alten Stack nahm ein Teamleiter ein selbst
   bearbeitetes Ticket eines Mitglieds ab (`the previous implementation`). Grund: Das ist dieselbe Gefahr wie ein
   Prüfer, der Bearbeiter ist.
4. **Abnahme nur aus `zur_abnahme`.** Im alten Stack auch aus `zurueckgegeben` (`the previous implementation`). Grund:
   Eine Rückgabe verlangt eine neue Fassung; eine Abnahme der alten Fassung hebt die Rückgabe stumm auf.
5. **Rückgabe aus `zur_abnahme` geht an den Bearbeiter.** Im alten Stack ging sie an alle Adressaten
   (`the previous implementation`). Grund: Regel 3.3.3 gilt dann für jede Rückgabe gleich.
6. **Übernahme aus `zurueckgegeben` nur durch das Rückgabeziel** (R-WELT-RUECKGABE). Im alten Stack prüfte die
   Übernahme nur die Adressaten (`the previous implementation`), obwohl die Zustellung nur an das Ziel ging.
   Grund: Zustellung und Übernahme folgen derselben Regel.
7. **Risiko senkt nur der Mensch** (R-WELT-RISIKO-SENKEN). Im alten Stack senkte bei `pruefer-oder-mensch` auch der
   the maintainers (`the previous implementation`). Grund: Ein the maintainers, der das Risiko entfernt, nimmt danach ohne
   fremden Prüfer ab; das umgeht R-WELT-RISIKO.
8. **Prüferregel schon bei der Anforderung.** Der Kern prüft R-WELT-PRUEFER-FREMD bei `PruefungAnfordern` und bei
   `Abnehmen`. Grund: früh ablehnen; die Prüfung bei der Abnahme bleibt, weil Risiko und Bearbeiter sich danach
   ändern können (`the previous implementation`).
9. **Wiederholung über die Version.** Im alten Stack war fast jede Handlung bei gleichen Argumenten idempotent. Der
   Kern ist es nur für `Uebernehmen` und `Ergebnis` (die zwei Handlungen eines Laufs); sonst nennt der Aufrufer die
   erwartete Version. Grund: Weniger Sonderwege, gleiche Sicherheit.
10. **Admin und System sind eigene Akteure** (N). Grund: Im alten Stack waren Betreiber-Einstellung und Träger nur
    Namen (`the previous implementation`); im Neubau misst der Dienst sie getrennt.

## 4. Rechte

### 4.1 Übersicht

| Handlung | Mensch | the maintainers | Teamleiter | Mitglied | Admin | System |
|---|---|---|---|---|---|---|
| Anlegen | ja | ja | ja | ja | nein | nein |
| Annehmen | ja | ja | nein | nein | nein | nein |
| Uebernehmen, Ergebnis, Parken | nein | selbst | selbst | selbst | nein | nein |
| BrauchtDich | ja | ja | nein | nein | nein | nein |
| PruefungAnfordern, Zurueckgeben | ja | ja | eigenes Team | nein | nein | nein |
| Pruefnotiz | nein | eingetragen | eingetragen | eingetragen | nein | nein |
| Abnehmen ohne Risiko | ja | ja | eigenes Team | nein | nein | nein |
| Abnehmen mit Risiko | ja | nur als Prüfer | nur als Prüfer | nur als Prüfer | nein | nein |
| WiederOeffnen | ja | ja, außer Mensch-Abnahme | Prüfer, außer Mensch-Abnahme | Prüfer, außer Mensch-Abnahme | nein | nein |
| Verwerfen | ja | ja | als Absender | als Absender | nein | nein |
| Risiko heben | ja | ja | als Absender | als Absender | nein | nein |
| Risiko senken | ja | nein | nein | nein | nein | nein |
| Wecken | nein | nein | nein | nein | nein | ja |
| Unterbrechen | ja | ja | nein | nein | nein | ja |
| Fortsetzen | ja | ja | eigenes Team | nein | nein | nein |
| AgentAnlegen, AgentZustand | ja | ja, nicht sich selbst | nein | nein | nein | nein |
| WeltZustand | ja | nein | nein | nein | nein | nein |
| DodSetzen | ja | ja | nein | nein | nein | nein |
| RisikoAbnahmeSetzen | nein | nein | nein | nein | ja | nein |
| FrageStellen | ja | ja | ja | ja | nein | nein |
| FrageBeantworten | ja | nein | nein | nein | nein | nein |
| FrageZuruecknehmen | ja | Fragesteller | Fragesteller | Fragesteller | nein | nein |
| Senden (Kanal, Direktchat) | ja | ja | ja | ja | nein | nein |

„Selbst“ heißt: Der Agent handelt für sich, nie für einen anderen. „Als Prüfer“ heißt: Er ist der fremde Prüfer mit
Urteil zur aktuellen Fassung (4.3). Ein Agent im Stand `pausiert`, `gestoppt` oder `archiviert` übernimmt nicht und
legt nichts an.

### 4.2 Umadressieren

Aus `laeuft` adressiert nur der Bearbeiter um, oder der Mensch; das Ticket geht nach `offen` ohne Bearbeiter. Aus
`wartet` und `braucht_dich` adressieren Bearbeiter, Absender, the maintainers und Mensch um; der Stand bleibt, der
Bearbeiter wird leer. Aus `offen`, `zurueckgegeben` und `unterbrochen` adressieren Absender, the maintainers und Mensch
um. Das Rückgabeziel wird leer, die neuen Adressaten bekommen eine Zustellung (`the previous implementation`).

### 4.3 Abnahme eines Risikotickets

Trägt das Ticket ein Risiko, nehmen nur ab (`the previous implementation`):

- der Mensch;
- der eingetragene Prüfer, wenn er zur aktuellen Fassung ein Urteil abgegeben hat, nicht befangen ist (3.3.2) und
  die Einstellung `risiko_abnahme` auf `pruefer_oder_mensch` steht.

Steht die Einstellung auf `mensch`, nimmt nur der Mensch ab. Die Rückgabe aus `zur_abnahme` folgt der Regel ohne
Risiko.

### 4.4 Wiederöffnen

Der Mensch öffnet jedes abgenommene Ticket wieder. Ein Ticket, das der Mensch abgenommen hat, öffnet nur der Mensch
wieder. Ein von einer KI abgenommenes Ticket öffnen auch der Prüfer der abgenommenen Fassung und der the maintainers
(`the previous implementation`, `the previous implementation`). Die Bemerkung ist Pflicht.

### 4.5 Sicherheitsregeln nach A23

Diese Regeln sind Sicherheitsregeln. Jede bekommt mindestens einen Eintrag im Mutationskatalog
(`spec/mutationskatalog/README.md`, Teil A). Der Anker ist eine Zeile in `crates/welt/src/`, der rote Test ein Test in
`crates/welt/src/tests/sicherheit.rs`. Die Einträge selbst trägt ein Folgeschritt ein, sobald der Kern auf dem Prüfplatz kompiliert
(OPEN 7). Die Spalte „Teil“ nennt den Teil des Trägers aus A23.

| Regel | Inhalt | Teil | Roter Test (Vorschlag) |
|---|---|---|---|
| R-WELT-ROLLE | Stufe und Team kommen aus dem Bestand; ein unbekannter Agent wird mit `unbekannter_akteur` abgelehnt. | Herkunft | `tests::sicherheit::unbekannter_agent_wird_abgelehnt` |
| R-WELT-UEBERNAHME | Exklusive Übernahme (3.3.1). | Ticketkern | `tests::sicherheit::zweites_laufendes_ticket_wird_abgelehnt` |
| R-WELT-NUR-BEARBEITER | Ergebnis und Parken nur durch den Bearbeiter. | Ticketkern | `tests::sicherheit::fremdes_ergebnis_wird_abgelehnt` |
| R-WELT-PRUEFER-FREMD | Prüfer nie Bearbeiter oder Verfasser; bei Risiko auch nicht Anfordernder oder Absender. | Ticketkern | `tests::sicherheit::bearbeiter_als_pruefer_wird_abgelehnt` |
| R-WELT-ABNAHME | Abnahme nur durch Abnehmer; nie Mitglied, Admin, System, Bearbeiter, Verfasser. | Freigaben | `tests::sicherheit::bearbeiter_nimmt_nicht_ab` |
| R-WELT-RISIKO | Risikoticket nur Mensch oder fremder Prüfer mit Urteil; Einstellung `mensch` lässt nur den Menschen zu. | Freigaben | `tests::sicherheit::risiko_ohne_urteil_nur_mensch` |
| R-WELT-RISIKO-SENKEN | Risiko senkt nur der Mensch. | Freigaben | `tests::sicherheit::hauptagent_senkt_risiko_nicht` |
| R-WELT-RUECKGABE | Nach Rückgabe übernimmt nur das Rückgabeziel. | Sperren | `tests::sicherheit::rueckgabe_nur_an_bearbeiter` |
| R-WELT-WIEDEROEFFNEN | Eine Mensch-Abnahme öffnet nur der Mensch wieder. | Freigaben | `tests::sicherheit::mensch_abnahme_oeffnet_nur_mensch` |
| R-WELT-ENDSTAND | `abgenommen` wird nicht verworfen; `verworfen` ist endgültig. | Ticketkern | `tests::sicherheit::abgenommen_wird_nicht_verworfen` |
| R-WELT-ANTWORT | Eine Frage beantwortet nur der Mensch; eine Nachricht trägt immer den Akteur als Absender. | Herkunft | `tests::sicherheit::agent_beantwortet_keine_frage` |
| R-WELT-EINSTELLUNG | `risiko_abnahme` setzt nur der Admin. | Freigaben | `tests::sicherheit::hauptagent_setzt_keine_einstellung` |
| R-WELT-SYSTEM | `System` weckt und unterbricht, sonst nichts; `Wecken` darf nur `System`. | Sperren | `tests::sicherheit::system_nimmt_nicht_ab` |
| R-WELT-STILLSTAND | In einer pausierten oder gestoppten Welt übernimmt niemand. | Sperren | `tests::sicherheit::pausierte_welt_sperrt_uebernahme` |

Der fünfte Teil aus A23, der Modellproxy, liegt außerhalb dieses Kerns (`spec/modellweg`). Die Spalte „Teil“ ordnet
die Regeln den Teilen zu; die Zuordnung ist hergeleitet (H).

## 5. Schnittstellen nach außen

Dieser Abschnitt beschreibt nur. Gebaut wird in `crates/lauf`, `crates/start` und `crates/dienst` erst nach Absprache
mit den Inhabern dieser Crates (OPEN 1).

### 5.1 Läufe starten

1. Der Kern gibt für jedes Ticket, das ein Agent bekommen soll, eine Wirkung `Zustellen` mit Empfänger, Ticket und
   Anlass aus. Eine Zustellung ist ein Weckgrund.
2. Der Dienst sammelt die Weckgründe je Agent. Ist der Agent `aktiv` und hat er keinen laufenden Lauf, fordert der
   Dienst einen Lauf an: Agent, Welt, Ticket, Raum, Arbeitsordner. Den Prozess startet `crates/lauf` innerhalb der
   Prozessgrenze des Systems (A03, A117, A142); Geheimnisse stehen nie in Umgebung oder argv des Laufs (A14).
3. Der Lauf bekommt nur einen laufgebundenen Kommunikationsweg zur Stelle, keinen Zugriff auf die Ablage
   (`the previous implementation`).

### 5.2 Ergebnisse zurückbekommen

1. Der Lauf meldet über seinen Weg Handlungen: `Uebernehmen`, `Ergebnis`, `Parken`, `FrageStellen`, `Senden`. Der
   Dienst setzt den Akteur `Agent(k)` aus dem Lauf-Schein, nie aus dem Text der Anfrage (A121, A143).
2. Ein Exit-Code allein ist kein Ergebnis (`the previous implementation`). Endet ein Lauf ohne `Ergebnis` oder
   `Parken`, meldet der Dienst `Unterbrechen` als `System`.
3. Das Ergebnis geht als Wirkung `Ergebnis` an den Absender des Tickets. Ist der Absender der Mensch, landet es in
   seinem Postfach und weckt niemanden (`the previous implementation`).

### 5.3 Herkunft

- `Mensch` und `Admin` setzt der Dienst nur nach Messung (Peer-Prüfung am Socket, Nachweis des Menschen; A92,
  `spec/stelle`). Ein Agent kann diese Akteure nie erzeugen.
- `System` setzt nur der Dienst für seine eigenen Wecker und Laufenden.
- Der Kern vertraut dem Akteur. Darum ist der Weg zum Kern die Grenze: Nur der Dienst ruft ihn.
- Dasselbe gilt für `Weltdienst::handeln` (Abschnitt 10.2): Der Akteur kommt vom Aufrufer. Nur der Dienst ruft
  `handeln`, und nur mit gemessener Herkunft; der Akteur stammt nie aus dem Text einer Anfrage.

### 5.4 Zustellwege

| Weg | Wirkung | Ziel |
|---|---|---|
| Postfach des Agenten | `Zustellen`, `Nachricht` | weckt den Agenten |
| Postfach des Menschen | `Ergebnis`, `Nachricht` an den Menschen | weckt niemanden |
| Kanal | `Nachricht` mit Ziel Kanal | sichtbar für alle, weckt nur die Empfänger |
| Direktchat | `Nachricht` mit Ziel Direktchat | sichtbar für die zwei Teilnehmer |

### 5.5 Wecken

- Der Kern nennt mit `naechste_weckzeit` den frühesten Zeitpunkt eines geparkten Tickets. Der Dienst stellt seinen
  Wecker darauf und schickt dann `Wecken` mit der aktuellen Zeit als `System`.
- Ein Warteticket weckt sofort bei seiner Abnahme oder Verwerfung; dafür braucht es keinen Wecker.
- Ein Mensch wird nie geweckt; ein pausierter Agent bekommt seine Zustellung, wird aber erst gestartet, wenn er
  wieder `aktiv` ist.

## 6. Speicherform

Der Kern speichert nichts. Der Dienst legt die Welt so ab. Dieser Abschnitt ist Regel (Entscheid zu OPEN 5); umgesetzt in
`crates/weltdienst/src/ablage.rs` (Aufteilung, Stempel, strenge Form) und `crates/weltdienst/src/datei.rs` (Prüfung und
Schreiben).

1. **Ordner.** Ein Ordner je Welt mit den Unterordnern `tickets/`, `fragen/` und `direkt/`. Jeder Ordner hat Modus 0700
   und gehört dem Dienstkonto. Andere Einträge als die hier genannten sind ein Fehler (`ablage_kaputt`). Der Weltordner
   liegt unter der festen Wurzel des Dienstes (6.4); einen Weltordner außerhalb lehnt der Dienst ab
   (`ablage_ausserhalb`).
2. **Dateien.** Jede Datei hat Modus 0600 und gehört dem Dienstkonto.
   - `welt.json`: Fassung des Formats (`format`, jetzt 1), Kennung, Name, Zustand, Mensch, the maintainers, Agenten,
     Definition of Done, Einstellung `risiko_abnahme`.
   - `kanal.json`: die Nachrichten des Kanals.
   - `tickets/<kennung>.json`: ein Ticket mit allen Feldern aus 2.4. Einzige Abweichung im Namen: Der Ticketstand aus 2.4
     steht unter `ticket_stand`, weil `stand` der Stempel der Datei ist (Nummer 3; Nachtrag 16.12.2026). alt: „mit allen
     Feldern aus 2.4“ ohne Ausnahme; das ließ sich mit dem Stempel `stand` nicht in einem Objekt erfüllen.
   - `fragen/<kennung>.json`: eine Frage. Ihr Stand steht unter `frage_stand`, aus demselben Grund.
   - `direkt/<a>+<b>.json`: ein Direktchat mit dem sortierten Paar seiner Teilnehmer. Das `+` kommt in keiner Kennung
     vor; der Trenner `--` aus Fassung 1 war mehrdeutig, weil Kennungen Bindestriche tragen dürfen.
   - `verlauf.jsonl`: der Verlauf, eine Zeile je angenommener Handlung (Nummer 6).
3. **Stempel.** Jede Datei außer dem Verlauf trägt das Feld `stand`: die Nummer der Verlaufszeile, deren Handlung
   sie zuletzt geschrieben hat.
4. **Prüfung vor dem Lesen** (A25, `spec/mutationskatalog/README.md` Teil B; Entscheid zu OPEN 13). Der Aufrufer setzt
   die feste Wurzel des Dienstes (`wurzel`, 10.2), nie eine Anfrage. Die Wurzel ist ein absoluter Pfad ohne `..`; der
   Weltordner liegt darunter, und jeder Teil dazwischen ist ein einfacher Name. Sonst lehnt der Dienst ab
   (`ablage_ausserhalb`).
   - **Abstieg über Deskriptoren.** Der Dienst öffnet die Wurzel mit `O_RDONLY | O_DIRECTORY | O_NOFOLLOW |
     O_NONBLOCK | O_CLOEXEC` und steigt dann Stufe für Stufe mit `openat` hinunter, jede Stufe relativ zum Deskriptor
     der Stufe darüber und mit denselben Flaggen. Den Weltordner hält er für die Dauer des Dienstes offen; Unterordner,
     Dateien und Verlauf öffnet er relativ zu dessen Deskriptor, Dateien mit `O_RDONLY | O_NOFOLLOW | O_NONBLOCK |
     O_CLOEXEC`. Kein Pfad wird ein zweites Mal aufgelöst. Eine Verknüpfung auf irgendeiner Stufe ist
     `ablage_verknuepfung`; eine benannte Pipe öffnet ohne Blockieren und ist dann `ablage_art`.
   - **Eltern.** Die Wurzel und jeder Ordner zwischen ihr und dem Weltordner gehören Root oder dem Dienstkonto und sind
     weder für die Gruppe noch für andere schreibbar (kein Bit aus 0022). Sonst lehnt der Dienst ab (`ablage_eltern`,
     fail closed).
   - **Ablage.** Der offene Deskriptor jedes Ordners und jeder Datei der Ablage wird mit `fstat` geprüft: reguläre
     Datei oder Ordner, Eigner das Dienstkonto, Modus genau 0600 oder 0700. Ein Vergleich von Gerät und Inode mit einem
     früheren `lstat` entfällt, weil es keine zweite Auflösung gibt.
   - Gibt es diese Prüfung auf dem System nicht, lehnt die Ablage ab (`ablage_ohne_pruefung`, OPEN 11).

   alt: Vor jedem Gebrauch prüft der Dienst den
   Pfad mit `lstat` (keine Verknüpfung, richtige Art), öffnet ihn und prüft dann den offenen Deskriptor mit `fstat`:
   dasselbe Gerät und derselbe Inode wie bei `lstat`, reguläre Datei oder Ordner, Eigner das Dienstkonto, Modus genau
   0600 oder 0700. Ein Pfad, der zwischen `lstat` und Öffnen getauscht wird, nennt einen anderen Inode und wird
   abgelehnt. Gibt es diese Prüfung auf dem System nicht, lehnt die Ablage ab (`ablage_ohne_pruefung`, OPEN 11).
5. **Strenge Form.** Der Dienst liest jede Datei mit dem Leser ihrer Art, schreibt den Wert erneut und vergleicht. Ein
   fehlendes, ein unbekanntes oder ein falsch getyptes Feld und ein Dateiname, der nicht zum Inhalt passt, sind
   `ablage_kaputt`. Eine unbekannte Fassung des Formats ist `ablage_fassung`.
6. **Verlauf.** Die erste Zeile ist die Anlage der Welt: `{"nummer": 1, "format": 1, "anlage": {kennung, name, mensch,
   hauptagent}}`. Jede weitere Zeile ist eine angenommene Handlung: Nummer, Akteur, Handlung, erwartete Version und die
   Ereignisse der Wirkungen `Verlauf` (Ticket, Art, Akteur). Der Verlauf wird nur angehängt. Er ist die Quelle der
   Wahrheit: Die Dateien müssen das sein, was das Nachspielen des Verlaufs ergibt.
7. **Atomar schreiben.** Jede Datei wird über eine Zwischendatei `.<name>.tmp` im selben Ordner geschrieben: exklusiv
   angelegt mit Modus 0600 (folgt nie einer Verknüpfung), `fsync`, Umbenennen auf das Ziel, `fsync` des Ordners. Eine
   Verlaufszeile wird mit einem Schreibaufruf angehängt und mit `fsync` gesichert. Anlegen, Umbenennen und Entfernen
   gehen relativ zum Deskriptor des Ordners (`openat` mit `O_CREAT | O_EXCL | O_NOFOLLOW`, `renameat`, `unlinkat`).
8. **Ablauf einer Handlung.** Eine Handlung schreibt alle berührten Dateien und hängt dann ihre Verlaufszeile an,
   bevor die Antwort geht (10.3). Bricht sie dazwischen ab, stellt der Dienst beim Öffnen den Stand vor der Handlung
   wieder her (10.4); die Handlung gilt als nicht geschehen, weil ihre Antwort nie ging.
9. **Ein Dienst je Welt.** Der Dienst hält den Verlauf offen und darauf eine exklusive Sperre. Ein zweiter Dienst
   bekommt `ablage_belegt`.
10. Das Format liest keine Ablage des alten Stacks (Entscheid zu OPEN 5).

## 7. Fehlercodes

Jede Ablehnung trägt einen Code und einen Text. Eine abgelehnte Handlung ändert nichts (atomar).

| Code | Bedeutung |
|---|---|
| `kennung_ungueltig` | Eine Kennung hat nicht die Form aus Abschnitt 2 oder ist reserviert. |
| `kennung_belegt` | Ticket, Agent oder Frage mit dieser Kennung gibt es schon. |
| `unbekannter_akteur` | Der Akteur ist weder der Mensch noch ein Agent der Welt. |
| `ticket_unbekannt`, `agent_unbekannt`, `frage_unbekannt` | Das genannte Objekt gibt es nicht. |
| `falscher_stand` | Der Übergang ist aus dem Stand nicht erlaubt. |
| `nicht_berechtigt` | Der Akteur darf die Handlung nicht (Abschnitt 4). |
| `welt_steht` | Die Welt ist pausiert oder gestoppt. |
| `agent_nicht_aktiv` | Der Agent oder der Prüfer ist nicht aktiv. |
| `nicht_adressiert` | Der Agent ist weder Adressat noch im Team noch Rückgabeziel. |
| `besetzt` | Der Agent hält schon ein Ticket in `laeuft`. |
| `abhaengigkeit_offen` | Eine Abhängigkeit ist nicht abgenommen oder verworfen. |
| `pruefer_befangen` | Der Prüfer ist Bearbeiter, Verfasser, Anfordernder oder Absender. |
| `risiko_nur_mensch` | Das Risikoticket nimmt nur der Mensch oder der fremde Prüfer ab. |
| `bemerkung_fehlt`, `text_fehlt` | Eine Pflichtbemerkung oder ein Pflichttext ist leer. |
| `zu_lang` | Ein Text überschreitet seine Grenze (Titel 500, Ziel und Ergebnis 20 000, Bemerkung 2 000 Zeichen). |
| `dod_offen` | Die Welt hat eine Definition of Done, die Abnahme bestätigt sie nicht. |
| `version_konflikt` | Die erwartete Version weicht ab. |
| `zyklus` | Warteticket oder Eltern bilden einen Zyklus. |
| `eltern_ungueltig` | Elternkette nicht erlaubt, zu tief oder Eltern im Endstand. |
| `frage_nicht_offen` | Die Frage ist beantwortet oder zurückgenommen. |

## 8. Wirkungen

| Wirkung | Inhalt |
|---|---|
| `Zustellen` | Empfänger (Agent), Ticket, Anlass (`neu`, `angenommen`, `rueckgabe`, `geweckt`, `beantwortet`, `umadressiert`, `pruefung`, `geprueft`, `fortgesetzt`, `frei`, `kinder_fertig`). Ein Ticket ohne Empfänger (Triage) geht an den the maintainers. |
| `Ergebnis` | Empfänger (Absender des Tickets), Ticket, Fassung. |
| `Nachricht` | Empfänger, Nummer der Nachricht. |
| `Frage` | Der Mensch, die Kennung der neuen Frage. |
| `Antwort` | Der Agent, der gefragt hat, die Kennung der beantworteten Frage. |
| `Verlauf` | Ticket (leer bei einem Ereignis der Welt), Art des Ereignisses, Akteur. |

## 9. Abnahmefälle

Jeder Fall ist ein Test in `crates/welt/src/tests/`. `uebergaenge.rs` zeigt die Übergänge der Tabelle 3.2 mit ihren
Wirkungen, `verboten.rs` nimmt jeden Übergang aus jedem seiner Stände an und lehnt ihn aus jedem anderen ab, `sicherheit.rs` jede Regel aus 4.5 mit einem Fall, der ohne die Regel
grün würde. Fälle von außen über einen Befehl kommen mit dem Dienst (A23, Spalte Außentest).

1. Ein Zug legt sein Ergebnis ab: `Anlegen` mit Adressat, `Uebernehmen`, `Ergebnis`; der Stand ist `zur_abnahme`, nie
   `abgenommen` (Pilot).
2. Der Mensch nimmt ab; ein Mitglied, der Admin und `System` werden abgelehnt.
3. Zwei Agenten übernehmen dasselbe Ticket: der zweite bekommt `falscher_stand`. Ein Agent übernimmt ein zweites
   Ticket: `besetzt`.
4. Der Bearbeiter wird als Prüfer angefordert: `pruefer_befangen`. Bei Risiko auch der Anfordernde und der Absender.
5. Risikoticket: the maintainers ohne Prüferrolle `risiko_nur_mensch`; fremder Prüfer mit Urteil kommt durch; mit
   Einstellung `mensch` nur der Mensch.
6. Rückgabe an den Bearbeiter; ein anderer Adressat übernimmt nicht (`nicht_adressiert`).
7. Abnahme des letzten Kinds hebt das Eltern nach `zur_abnahme`; nur verworfene Kinder heben es nicht.
8. Wecken nach Zeit und nach Abnahme des Wartetickets; `naechste_weckzeit` nennt die früheste Weckzeit.
9. Eine abgelehnte Handlung lässt die Welt gleich (Vergleich vorher und nachher).
10. Jeder Übergang aus Tabelle 3.2 einmal erlaubt und aus jedem anderen Stand abgelehnt.

## 10. Der Dienst `weltdienst`

### 10.1 Zweck

`crates/weltdienst` hält den Kern einer Welt und führt ihre Ablage nach Abschnitt 6. Der Crate ist nur Bibliothek, hat
kein `unsafe` und hängt von `welt` und `serde_json` ab, unter Unix zusätzlich von `rustix` 1.1.6 mit dem Merkmal `fs`
(wie `crates/vorgabe-leser`, Entscheid zu OPEN 13).

alt: Der Crate ist nur Bibliothek, hat kein `unsafe` und hängt nur von `welt` und `serde_json` ab.

Die Umsetzung zwischen den Typen des Kerns und JSON steht
von Hand in `src/json.rs`, damit `welt` ohne Abhängigkeiten bleibt. Er misst keine Herkunft und startet keine Läufe; das
kommt mit dem Anschluss in `lauf`, `start` und `dienst` (OPEN 1).

### 10.2 Öffentliche Schnittstelle

| Aufruf | Wirkung |
|---|---|
| `Weltdienst::anlegen(wurzel, ordner, eigner, kennung, name, mensch, hauptagent)` | Prüft Wurzel und Eltern (6.4), legt den Ordner neu an (er darf nicht bestehen), schreibt die Dateien und die Anlagezeile des Verlaufs. |
| `Weltdienst::oeffnen(wurzel, ordner, eigner)` | Prüft Wurzel, Eltern, jeden Ordner und jede Datei, spielt den Verlauf nach und gleicht die Dateien ab (10.4). |
| `handeln(akteur, handlung, erwartet)` | Wendet eine Handlung an und gibt ihre Wirkungen zurück, sobald die Ablage sie hält (10.3). |
| `naechste_weckzeit()` | Die früheste Weckzeit eines geparkten Tickets (5.5). |
| `welt()`, `nummer()` | Die Welt, wie die Ablage sie hält; die Nummer der letzten Verlaufszeile. |

alt: `Weltdienst::anlegen(ordner, eigner, kennung, name, mensch, hauptagent)` und `Weltdienst::oeffnen(ordner, eigner)`.

- `wurzel` ist die feste Wurzel des Dienstes. Der Aufrufer setzt sie (der Anschluss in `dienst`), nie eine Anfrage.
  `ordner` muss darunter liegen (6.4).
- `eigner` ist die uid des Dienstkontos. Der Aufrufer misst sie (seine eigene effektive uid); jeder Ordner und jede
  Datei muss ihr gehören.
- Der Akteur kommt vom Aufrufer. Nur der Dienst ruft `handeln`, mit gemessener Herkunft (5.3). So steht es auch im
  Doc-Kommentar von `handeln`.
- Fehler sind `Fehler::Abgelehnt` mit einer Ablehnung des Kerns (Abschnitt 7) oder `Fehler::Ablage` mit einem Code
  aus 10.5, dem Pfad relativ zum Weltordner und einem Text. Bei Wurzel und Eltern fehlt der Pfad; der Text nennt die
  Stufe.

### 10.3 Ablauf einer Handlung

1. **Lesen.** Der Dienst hält die Welt im Speicher; sie ist beim Öffnen gelesen und geprüft worden.
2. **Kern anwenden.** Der Kern arbeitet auf einer Kopie. Eine Ablehnung schreibt nichts und ändert nichts.
3. **Prüfen.** Die neue Aufteilung in Dateien darf keine zwei Pfade haben, die sich nur in Groß- und Kleinschreibung
   unterscheiden (`ablage_namenskollision`; ein Dateisystem ohne Groß- und Kleinschreibung hielte sie als eine Datei).
   Sie darf keine Datei entfernen (`ablage_abweichung`). Beides wird vor jedem Schreiben geprüft.
4. **Dateien schreiben.** Jede Datei, deren Inhalt sich ändert oder die neu ist, wird atomar geschrieben (6.7), mit
   dem Stempel der neuen Verlaufsnummer.
5. **Verlauf anhängen.** Die Verlaufszeile der Handlung wird angehängt und gesichert.
6. **Antworten.** Erst jetzt übernimmt der Dienst die neue Welt und gibt die Wirkungen zurück.

Scheitert Schritt 4 oder 5, gibt der Dienst `ablage_schreiben` zurück und nimmt keine Handlung mehr an, bis die Welt neu
geöffnet ist. Das Öffnen stellt den Stand vor der Handlung her.

### 10.4 Wiederanlauf aus dem Verlauf

1. Der Dienst steigt von der Wurzel zum Weltordner hinab und prüft Wurzel und Eltern, dann Weltordner und
   Unterordner (6.4), öffnet den Verlauf geprüft und nimmt die Sperre (6.9).

   alt: Der Dienst prüft Weltordner und Unterordner (6.4), öffnet den Verlauf geprüft und nimmt die Sperre (6.9).

2. Endet der Verlauf ohne Zeilenende, ist die letzte Zeile ein abgebrochenes Anhängen. Der Dienst schneidet sie ab.
3. Der Dienst spielt jede Zeile von der Anlage an nach. Jede Zeile muss genau die Zeile sein, die das Nachspielen
   wieder schreibt: gleiche Handlung, gleiche erwartete Version, gleiche Ereignisse. Eine Zeile, die der Kern ablehnt
   oder die nicht passt, ist `ablage_abweichung`; eine Zeile, die kein JSON ist, ist `ablage_kaputt`.
4. Zwischendateien `.<name>.tmp` stammen von einem Schreiben vor dem Umbenennen. Der Dienst entfernt sie.
5. Der Dienst liest jede Datei geprüft und streng (6.4, 6.5) und vergleicht sie mit dem Nachspielen nach der letzten
   Zeile `n`:
   - Eine Datei mit Stempel `n + 1` gehört zur abgebrochenen Handlung. Der Dienst schreibt sie aus dem Nachspielen neu
     (Stempel `n`) oder entfernt sie, wenn das Nachspielen sie nicht kennt.
   - Jede andere Datei trägt einen Stempel bis `n` und genau den Inhalt des Nachspielens.
   - Fehlt eine Datei, die das Nachspielen nennt, oder weicht eine ab, ist das `ablage_abweichung`. Der Dienst
     repariert nichts, was nicht zur einen abgebrochenen Handlung gehört.

Das Öffnen spielt den ganzen Verlauf nach. Ein Schnappschuss, der das abkürzt, ist OPEN 14.

### 10.5 Fehlercodes der Ablage

| Code | Bedeutung |
|---|---|
| `ablage_fehlt` | Ein Ordner oder eine Datei der Ablage fehlt, auch der Verlauf nach einer abgebrochenen Anlage. |
| `ablage_vorhanden` | Der Weltordner besteht schon, wenn eine Welt angelegt wird. |
| `ablage_verknuepfung` | Eine Stufe von der Wurzel an ist eine Verknüpfung. alt: Ein Pfad ist eine Verknüpfung, oder das geöffnete Objekt ist nicht das geprüfte. |
| `ablage_art` | Ein Pfad ist keine reguläre Datei oder kein Ordner, wo eines davon erwartet ist. |
| `ablage_eigner` | Ein Ordner oder eine Datei gehört nicht dem Dienstkonto. |
| `ablage_modus` | Ein Ordner hat nicht Modus 0700 oder eine Datei nicht 0600. |
| `ablage_zu_gross` | Eine Datei ist größer als 16 MiB, der Verlauf größer als 256 MiB. |
| `ablage_kaputt` | Eine Datei ist kein JSON, hat nicht die Form der Ablage, oder ein fremder Eintrag liegt im Ordner. |
| `ablage_fassung` | Die Fassung des Formats ist unbekannt. |
| `ablage_abweichung` | Dateien oder Verlauf passen nicht zum Nachspielen, über die eine abgebrochene Handlung hinaus. |
| `ablage_namenskollision` | Zwei Pfade der Ablage unterschieden sich nur in Groß- und Kleinschreibung. |
| `ablage_belegt` | Ein anderer Dienst hält die Welt offen. |
| `ablage_lesen`, `ablage_schreiben` | Ein Lese- oder Schreibaufruf ist gescheitert. Nach `ablage_schreiben` nimmt der Dienst nichts mehr an. |
| `ablage_ohne_pruefung` | Das System prüft Dateien nicht auf dem offenen Deskriptor; die Ablage lehnt ab (OPEN 11). |
| `ablage_eltern` | Die Wurzel oder ein Ordner zwischen ihr und dem Weltordner gehört weder Root noch dem Dienstkonto, oder er ist für die Gruppe oder andere schreibbar (6.4). |
| `ablage_ausserhalb` | Der Weltordner liegt nicht unter der Wurzel, ist die Wurzel selbst oder hat dazwischen einen Teil, der kein einfacher Name ist; oder die Wurzel ist kein absoluter Pfad ohne `..` (6.4). |

### 10.6 Abnahmefälle

Jeder Fall ist ein Test in `crates/weltdienst/src/tests/`. Die Tests laufen nur unter Unix; jeder arbeitet in einem
eigenen Ordner mit Modus 0700 unter dem temporären Ordner des Systems und bricht ab, wenn dieser im Arbeitsbaum liegt.
Dieser Ordner ist die Wurzel des Dienstes; sein Eigner ist das Konto des Tests.

1. Hin und zurück für jede Datei: Jede Datei wird streng gelesen und ergibt den Inhalt der Welt; das erneute Öffnen
   ergibt dieselbe Welt und schreibt nichts (`ablage::every_file_goes_there_and_back`). Jede Handlung und jeder Akteur
   übersteht JSON unverändert (`json::every_action_goes_there_and_back`, `json::every_actor_goes_there_and_back`).
2. Der Verlauf wird nur angehängt (`ablage::the_history_is_only_appended`).
3. Wiederanlauf nach Abbruch zwischen Dateien und Verlauf: eine neue Datei wird entfernt, eine geänderte aus dem
   Verlauf neu geschrieben, eine Zwischendatei entfernt; danach geht die Welt weiter
   (`ablage::restart_after_an_interruption_between_files_and_history`). Eine abgerissene letzte Zeile wird
   abgeschnitten (`ablage::a_torn_last_line_is_cut`).
4. Eine Ablehnung des Kerns schreibt nichts (`ablage::a_refusal_of_the_core_writes_nothing`); ebenso eine
   Namenskollision (`ablage::two_names_that_differ_in_case_are_refused_before_any_write`) und eine abgelehnte Anlage
   (`ablage::the_core_refuses_bad_identifiers_at_creation`).
5. Ein zweiter Dienst und eine zweite Anlage werden abgewiesen (`ablage::a_second_service_and_a_second_creation_are_refused`).
6. Falscher Modus von Datei, Verlauf, Unterordner und Weltordner (`schutz::a_wrong_mode_of_a_file_or_a_folder_is_refused`).
7. Verknüpfung statt Datei, Unterordner oder Weltordner (`schutz::a_link_is_refused`).
8. Fremder Eigner beim Öffnen und beim Anlegen (`schutz::another_owner_is_refused`). Ohne Root gehört die Wurzel
   dann einem anderen Konto als dem Dienstkonto; der Test erwartet `ablage_eltern`, als Root `ablage_eigner`. Die
   Regeln für jeden Eigner und Modus prüft `eltern::the_rules_decide_by_owner_and_mode` ohne Dateisystem.
9. Ordner statt Datei (`schutz::a_folder_where_a_file_belongs_is_refused`).
10. Kaputtes JSON, unbekanntes Feld, falscher Dateiname, kaputte Verlaufszeile, fremder Eintrag
    (`schutz::broken_json_and_unknown_fields_are_refused`, `json::unknown_names_and_missing_fields_are_errors`).
11. Inhalt, der vom Verlauf abweicht, ein Stempel weit voraus, eine fehlende Datei
    (`schutz::content_that_differs_from_the_history_is_refused`), eine Verlaufszeile, die der Kern ablehnt
    (`schutz::a_history_line_the_core_refuses_is_refused`).
12. Ein Elternordner oder die Wurzel, für Gruppe oder andere schreibbar, wird beim Öffnen und beim Anlegen abgelehnt;
    derselbe Aufbau mit 0700 und mit 0755 öffnet (`eltern::a_parent_writable_for_group_or_others_is_refused`).
13. Ein Weltordner außerhalb der Wurzel, über `..`, gleich der Wurzel oder mit relativer Wurzel wird abgelehnt; unter
    der Wurzel geht er (`eltern::a_store_folder_outside_the_root_is_refused`).
14. Eine Verknüpfung auf jeder Stufe: Wurzel, Elternordner, Weltordner, Unterordner, Datei im Unterordner,
    `welt.json`, Verlauf; nach dem Zurücksetzen öffnet die Welt (`eltern::a_link_on_every_level_is_refused`).
15. Eine benannte Pipe an Stelle von `welt.json`, einer Ticketdatei, des Verlaufs oder eines Unterordners wird mit
    `ablage_art` abgelehnt und blockiert nicht; der Test bricht nach zehn Sekunden ab
    (`eltern::a_named_pipe_is_refused_and_does_not_block`).

## OPEN

Jede Entscheidung braucht einen Projektentscheid oder den Betreiber. Die Empfehlung steht dabei.

1. **Ort des Dienstes.** Wo läuft der Agenten-Träger: als eigener Crate und Dienst oder in `crates/dienst`?
   Empfehlung: eigener Crate `weltdienst`, der den Kern hält und über die Stelle angesprochen wird. Grund: `dienst`
   liegt im großen Zug; ein eigener Crate trennt die Spuren.
   Entscheid des Orchestrators, 16.12.2026: Der Agenten-Träger ist ein eigener Crate `weltdienst` (Abschnitt 10). Der Anschluss in `lauf`, `start`
   und `dienst` kommt nach dem großen Zug, mit dem Inhaber dieser Crates.
2. **Welt und Raum.** Hat eine Welt genau einen Raum? Empfehlung: ja für den Pilot. Grund: Ein Lauf braucht genau
   einen Modellweg (A06); mehrere Räume je Welt kann ein späterer Vertrag öffnen.
   Entscheid des Orchestrators, 16.12.2026: Im Pilot hat eine Welt einen Raum.
3. **Menschen je Welt.** Im Pilot ein Mensch je Welt? Empfehlung: ja. Grund: Der alte Stack kennt genau einen
   (`the previous implementation`); mehrere Menschen brauchen eigene Regeln für Abnahme und Wiederöffnen.
   Entscheid des Orchestrators, 16.12.2026: Im Pilot hat eine Welt einen Menschen.
4. **Begriff „Rückgeber“.** Der Vertrag liest „Rückgabe nur an den Rückgeber“ als „an den Bearbeiter, der das Ergebnis
   abgegeben hat“. Empfehlung: so bestätigen. Grund: Das ist die Regel des alten Stacks (`the previous implementation`).
   Entscheid des Orchestrators, 16.12.2026: Rückgabe an den Bearbeiter, der das Ergebnis abgegeben hat.
5. **Speicherform und Übernahme.** Empfehlung: Ablage nach Abschnitt 6 in einem eigenen Crate mit `serde_json`
   (schon im Workspace), keine Übernahme alter Welten im Pilot. Grund: Der Pilot startet neu; ein Leser des alten
   Formats bindet den Neubau an `SCHEMA_VERSION = 1` des alten Stacks.
   Entscheid des Orchestrators, 16.12.2026: Ablage mit `serde_json` in einem eigenen Crate. Alte Welten werden nicht übernommen. Abschnitt 6 ist
   damit Regel.
6. **Profil des Agenten.** Modell, Werkzeuge, Rechte und Maschine fehlen im Kern. Empfehlung: Nach dem Pilot, mit
   dem Modellweg (`spec/modellweg`) als Quelle des Modells. Grund: Der Pilot startet Läufe mit dem Raum-Modell.
   Entscheid des Orchestrators, 16.12.2026: Das Profil des Agenten kommt nach dem Pilot.
7. **Einträge im Mutationskatalog.** `spec/mutationskatalog/katalog.json` liegt außerhalb der Pfade dieses
   Bauschritts. Empfehlung: ein Folgeschritt trägt die 14 Regeln aus 4.5 ein, sobald der Kern auf dem Prüfplatz grün
   ist. Grund: Ein Anker muss auf eine kompilierte Zeile zeigen.
   Entscheid des Orchestrators, 16.12.2026: Die Einträge im Mutationskatalog folgen nach grünem Bau.
8. **Zurückgenommene Frage.** Was geschieht mit einem Ticket in `braucht_dich`, dessen Frage zurückgenommen wird?
   Empfehlung: zurück nach `offen` an das Rückgabeziel, wie bei einer Antwort. Grund: Sonst bleibt das Ticket ohne
   Ausweg stehen. Die Quelle im alten Stack ist nicht gelesen (H).
   Entscheid des Orchestrators, 16.12.2026: Eine zurückgenommene Frage öffnet das Ticket, wie gebaut. Die Regel bleibt als hergeleitet (H)
   markiert, solange niemand die alte Quelle gelesen hat.
9. **Admin nimmt nicht ab.** Empfehlung: so lassen. Grund: Der Admin stellt den Betrieb ein; die Arbeit nimmt der
   Mensch der Welt ab.
   Entscheid des Orchestrators, 16.12.2026: Der Admin nimmt nicht ab.
10. **Geänderte Regeln aus 3.4.** Punkte 2 bis 7 verschärfen den alten Stack. Empfehlung: alle sechs annehmen.
    Grund: Jede schließt einen Weg, auf dem eine Rolle ihre eigene Arbeit freigibt.
    Entscheid des Orchestrators, 16.12.2026: Alle sechs Verschärfungen aus 3.4 sind angenommen.
11. **Ablage unter Windows.** Die Prüfung auf dem offenen Deskriptor (Eigner, Modus, keine Verknüpfung) gibt es mit
    `std` allein nur unter Unix; unter Windows braucht sie die geprüften Aufrufe von `crates/winsys` (Zugpfad). Bis dahin
    lehnt die Ablage unter Windows jeden Aufruf mit `ablage_ohne_pruefung` ab; nichts wird ungeprüft gelesen.
    Empfehlung: nach dem großen Zug mit dem Inhaber von `winsys` die Prüfung über dessen Aufrufe bauen (Eigner als
    SID, Zugriffsliste statt Modus). Grund: `winsys` liegt im großen Zug.
12. **Herkunft des Eigners.** Die uid des Dienstkontos kommt vom Aufrufer (`eigner`). Empfehlung: Der Anschluss in
    `dienst` misst seine effektive uid und übergibt sie. Grund: `std` hat keinen Aufruf dafür; ein Fremdaufruf in
    `weltdienst` brächte eine weitere Abhängigkeit in den Lock-Eintrag.
13. **Öffnen ohne `O_NOFOLLOW`.** Die Prüfung vergleicht `lstat` und `fstat` (6.4). Das schließt Verknüpfung und
    Tausch aus, nicht aber, dass ein Konto mit denselben Rechten zwischen `lstat` und Öffnen eine benannte Pipe
    unterschiebt; dann blockiert das Öffnen. Die Eltern des Weltordners prüft der Dienst nicht. Empfehlung: auf
    `rustix` mit `openat`, `O_NOFOLLOW` und `O_NONBLOCK` wechseln wie `crates/vorgabe-leser`, sobald der Lock-Eintrag von
    `weltdienst` `rustix` nennen darf (kein neues Paket, `rustix` 1.1.6 steht im Lock). Grund: Wer im Ordner 0700
    schreiben kann, ist schon das Dienstkonto; der Rest ist Verfügbarkeit, nicht Vertraulichkeit.
    Entscheid des Orchestrators, 16.12.2026: `weltdienst` nutzt `rustix` 1.1.6 mit dem Merkmal `fs` wie
    `crates/vorgabe-leser`: `openat` mit `O_NOFOLLOW` und `O_NONBLOCK`, danach `fstat` auf dem Deskriptor. Die Wurzel
    ist ein Parameter von `anlegen` und `oeffnen`; der Aufrufer setzt sie. Jeder Ordner von der Wurzel bis zum
    Weltordner gehört Root oder dem Dienstkonto und ist weder für die Gruppe noch für andere schreibbar, sonst
    `ablage_eltern`; ein Weltordner außerhalb ist `ablage_ausserhalb`. Umgesetzt in 6.4, 10.2, 10.4 und 10.5.
14. **Schnappschuss.** Das Öffnen spielt den ganzen Verlauf nach. Empfehlung: nach dem Pilot ein Schnappschuss, aus dem
    der Dienst die Welt baut. Grund: Dafür braucht `welt` einen Konstruktor aus Teilen, der keine Regel umgeht; das ist
    eine eigene Entscheidung am Kern.
15. **Grenzen und Kanal.** Jede Datei höchstens 16 MiB, der Verlauf höchstens 256 MiB; `kanal.json` und jeder Direktchat
    werden bei jeder Nachricht ganz neu geschrieben. Empfehlung: im Pilot so lassen, bei Bedarf Kanal und Direktchats
    als angehängte Dateien mit eigenem Stempel. Grund: Ein Muster für alle Dateien hält den Wiederanlauf einfach.
16. **Mutationskatalog für die Ablage.** Die Prüfungen aus 6.4 sind Sicherheitsregeln nach A25. Empfehlung: mit OPEN 7
    nach grünem Bau eintragen, je Prüfung ein Anker in `crates/weltdienst/src/datei.rs` und ein roter Test aus
    `src/tests/schutz.rs`.
