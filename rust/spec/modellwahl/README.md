# Vertrag modellwahl: erkannte Modelle und Efforts je Harness und Anbieter (Fassung 1, Entwurf, Stand 29.11.2026)

Herkunft: Entscheid des Betreibers, 28.11.2026:

- „Ich will, dass die Werkbank automatisch erkennt bei jedem Harness, den wir unterstützen, bei jeder CLI und Anbieter, der
  verbunden ist, welche Modelle mit welchen Effortstufen verfügbar sind und diese selbst wählen kann und dass man die dann in den
  Einstellungen selbst auswählen kann, nicht in einem komplizierten Pfeil, sondern per normalem Schalter.“
- „Bei einem Worker soll das Starten nicht funktionieren. Da bekommt der Orchestrator dann einen Fehler zurück. Wenn der Mensch
  einen Orchestrator startet und dieser Fehler passiert, dann soll die Vorgabe der CLI ohne Effort starten und das Modell, das die
  CLI wählt, einfach genommen werden. Der Mensch soll dann durch einen Hinweis darauf hingewiesen werden.“

Dazu die Festlegung des Projekts vom selben Tag: Wählbar ist ein Modell, wenn es nach der jüngsten Messung verfügbar ist. Eine
Denkstufe (hier wie in Vertrag 1 und 2 „Effort“) ist nur wählbar, wenn sie in der gemessenen Liste des Modells steht. Die Erkennung
gilt für jeden Harness des Pilots: `copilot`, `pi` und `opencode`.

Dieser Vertrag legt fest: die Form der erkannten Liste, die Regeln der Messung je Harness, die Regel „wählbar“, das Verhalten beim
Start und was der Einstellungs-Teil liest. Er legt keine Ansicht fest. Gebaut ist der Schreiber der Liste von `copilot` im Halter
(Abschnitt 3); die Fälle `messung-copilot-*` rechnet dort `modellwahl::tests::faelle_messung_copilot` nach. Gebaut ist auch der
gemeinsame Leser im Crate `rust/crates/modellwahl` (Abschnitte 1, 2, 3 für `pi` und `opencode`, 4 und der Entscheid von Abschnitt 5 mit der Regel „tragfähig“, `modellwahl::tragfaehig`)
und mit ihm Schritt 4b von „Lauf starten“ (Vertrag 1). Alle 100 Fälle laufen durch den Leser
(`tests::the_100_cases_of_the_contract_run_through_the_reader`; alt (bis 30.11.2026): 95 Fälle, `the_95_cases_…`; davor 89 Fälle, `the_89_cases_…`; davor 74 Fälle, `the_74_cases_…`): die Listen, die Wahlen und
die Wahlen der Werkbank (`modellwahl::wahl_der_werkbank`) nachgerechnet, die lokalen Messungen
nachgerechnet, bei `messung-copilot-*` die erwartete Liste gelesen (die Rechnung ist die des Halters). Gebaut ist auch der Teil des
Dienstes (Rückfall, Hinweis, `--worker` setzen; Abschnitt 9, Zeilen `dienst`); nicht gebaut ist dort nur „zuletzt
angefragt“ in der Sitzungsliste. alt: „Nicht gebaut ist der Teil des Dienstes (Rückfall, Hinweis, `--worker` setzen).“ `pruefen.py` prüft die Fälle weiter mit einer eigenen Umsetzung der Regeln. alt: „Alles
andere ist nicht gebaut; die Fälle prüft `pruefen.py` mit einer eigenen Umsetzung der Regeln.“
Nachtrag A196 (Abschnitt 13, 18.12.2026): Wählbar ist nur ein Modell, das der Admin für seinen Anbieter freigegeben hat
(Schlüssel `modellfreigabe`, Vertrag `regelebenen`, Abschnitt 15.25). Gebaut sind dafür im Leser `freigabe::nur_freigegebene`,
`erkennung::entfallen` mit dem Hinweis für den Admin-Bereich und `erkennung::faellig`, die Regel der Messung für den Halter. Die 36
Fälle in `faelle-freigabe/` laufen durch den Leser
(`tests_freigabe::the_36_cases_of_release_and_recognition_run_through_the_reader`; alt: 33 Fälle, `the_33_cases_…`). Nicht gebaut sind die Aufrufe im Dienst, im
Halter und in der Konsole (OPEN M22 und M23).

## Dateien

| Datei | Inhalt |
|---|---|
| `README.md` | dieser Vertrag |
| `modellwahl.schema.json` | JSON-Schema der Liste (Fassung 1) |
| `bau-faelle.py` | erzeugt `faelle/` und `erwartet/`; die erwarteten Werte stehen dort von Hand |
| `pruefen.py` | prüft jeden Fall gegen das Schema und rechnet das Ergebnis mit den Regeln dieses Vertrags nach |
| `faelle/`, `erwartet/` | je Fall eine Eingabe und das erwartete Ergebnis, gleicher Dateiname |
| `glieder.json` | die Namen der Regel „`auto` als eigenes Glied“ (Abschnitt 4, Nachtrag 2), `gesperrt` und `frei`; erzeugt von `bau-faelle.py` |
| `faehigkeiten.json` | die feste Tabelle der Fähigkeiten je Harness mit Fassung und die Ränge der Modelle (Abschnitt 10.1); erzeugt von `bau-faelle.py` |
| `faelle-paar/`, `erwartet-paar/` | die Fälle der Art `paar` (Abschnitt 10.7) |
| `faelle-freigabe/`, `erwartet-freigabe/` | die Fälle der Arten `freigabe`, `wegfall`, `wiederkehr` und `erkennung` (Abschnitt 12.5) |

## 1. Die erkannte Liste

Eine Liste gilt für genau einen Harness und einen Anbieter. Sie ist ein JSON-Objekt mit genau diesen Schlüsseln:

| Schlüssel | Typ | Bedeutung |
|---|---|---|
| `fassung` | `1` | Fassung der Form |
| `harness` | `copilot`, `pi` oder `opencode` | der Harness |
| `anbieter` | Kennung `^[a-z0-9][a-z0-9._-]{0,63}$` | `copilot` für das Ziel des Halters; `wb-lokal` für den lokalen Server der Route (Vertrag 1, Anbieter von `pi` und `opencode`) |
| `quelle` | `halter-get-models`, `lokal-v1-models`, `lokal-api-tags` | woher die Liste kommt (Abschnitt 3) |
| `stand` | `gemessen` oder `nicht_geprueft` | ob eine brauchbare Messung vorliegt |
| `grund` | `null`, `keine_messung`, `quelle_nicht_erreichbar`, `antwort_ungueltig`, `nicht_berechtigt` | `null` genau bei `gemessen` |
| `gemessen_ms` | Ganzzahl (Unix-Zeit in ms) oder `null` | Zeitpunkt der Messung oder des gescheiterten Versuchs; `null` nur bei `keine_messung` und nie bei `gemessen` |
| `verworfen` | Ganzzahl ab 0 | Zahl der Namen, die die Namensregel verwarf (Abschnitt 2), auch doppelte |
| `abgeschnitten` | Wahrheitswert | `true`, wenn die Quelle mehr als 200 gültige Namen hatte |
| `modelle` | Liste, höchstens 200 Einträge | leer bei `nicht_geprueft` |

Die Gründe einer Liste `nicht_geprueft`: `keine_messung` (es gab keinen Versuch), `quelle_nicht_erreichbar` (kein Kopf der
Quelle), `nicht_berechtigt` (die Quelle antwortete auf `GET /models` mit 401 oder 403) und `antwort_ungueltig` (jede andere
Antwort ohne brauchbare Liste). Herkunft von `nicht_berechtigt`: Entscheid des Orchestrators, 29.11.2026; gemessen im Lauf mit Konto
vom 29.11.2026 (die eigene Abfrage des Halters am Modell-Host von business bekam 401, die Liste hieß `antwort_ungueltig`). Wer liest,
behandelt `nicht_berechtigt` wie jeden Grund von `nicht_geprueft`: Es gibt keine wählbare Liste (Abschnitt 4, Lage 1). Fälle:
`messung-copilot-status-401`, `messung-copilot-status-403`, `messung-pi-status-401`, `messung-opencode-status-403`; Gegenprobe
`messung-copilot-status-500` und `messung-pi-status-500` (`antwort_ungueltig`). Gebaut: `halter::modellwahl::grund_ohne_liste`,
`modellwahl::lokal::liste`. alt (bis
29.11.2026): Gründe nur `keine_messung`, `quelle_nicht_erreichbar` und `antwort_ungueltig`; 401 und 403 hießen `antwort_ungueltig`.

Ein Eintrag in `modelle` hat genau diese Schlüssel:

| Schlüssel | Typ | Bedeutung |
|---|---|---|
| `modell` | Name nach der Namensregel | der Name, wie die Quelle ihn liefert; je Liste einmal |
| `verfuegbar` | `ja`, `nein`, `nicht_geprueft` | Ergebnis der Messung für dieses Modell |
| `grund` | `null` oder ein Grund der Tabelle unten | `null` genau bei `ja` |
| `efforts` | Liste von Werten des Harness oder `null` | die gemessenen Efforts des Modells, in der Reihenfolge der Werte des Harness (Vertrag 2, „Werte je Harness“); `[]` heißt: das Modell kennt keinen Effort; `null` heißt: nicht geprüft |

| Grund | `verfuegbar` | Harness | Bedeutung |
|---|---|---|---|
| `policy_disabled` | `nein` | `copilot` | `policy.state` ist `disabled` |
| `policy_anderer` | `nein` | `copilot` | `policy.state` hat einen anderen Wert (`anderer` in der Zeile des Halters) |
| `picker_aus` | `nein` | `copilot` | `policy.state` ist `enabled`, `model_picker_enabled` ist `false` |
| `policy_fehlt` | `nicht_geprueft` | `copilot` | `policy.state` fehlt |
| `picker_fehlt` | `nicht_geprueft` | `copilot` | `policy.state` ist `enabled`, `model_picker_enabled` fehlt oder ist kein Wahrheitswert |
| `kein_chat` | `nein` | `pi`, `opencode` | der Server nennt Fähigkeiten, aber nicht `completion` (etwa ein reines Einbettungsmodell) |

Eine Liste, die das Schema oder eine dieser Regeln verletzt, ist ungültig (`modellwahl.liste_ungueltig`). Wer sie liest, behandelt
sie wie `nicht_geprueft` (fail closed).

Beispiel (gekürzt; die Werte stammen aus einer Messung mit Konto am 28.11.2026, Abschnitt 8):

```json
{"fassung": 1, "harness": "copilot", "anbieter": "copilot", "quelle": "halter-get-models", "stand": "gemessen", "grund": null,
 "gemessen_ms": 1000000000, "verworfen": 0, "abgeschnitten": false,
 "modelle": [{"modell": "gpt-6-luna", "verfuegbar": "nein", "grund": "picker_aus",
              "efforts": ["none", "low", "medium", "high", "xhigh", "max"]},
             {"modell": "gpt-4o-mini", "verfuegbar": "nein", "grund": "policy_disabled", "efforts": []}]}
```

**Je Ziel eine Liste (Entscheid des Orchestrators, 29.11.2026).** Haben zwei oder mehr Ziele des Halters den Schlüssel
`anmeldung.copilot`, bekommt jedes seine eigene Liste, eine Datei je Harness und Ziel. Der Halter fragt jedes Ziel selbst ab
(Abschnitt 3). Grund: Das Erststart-Profil hat zwei Modell-Hosts mit `anmeldung.copilot` (`api.individual.githubcopilot.com`,
`api.business.githubcopilot.com`); eine gemeinsame Datei gab dem Leser die Modelle des zuletzt gemessenen Ziels (gemessen im Test
`zwei_ziele_mit_anmeldung_copilot_teilen_die_liste`, abgelöst durch `zwei_ziele_bekommen_zwei_listen`).

**Ort.** Die Liste liegt je Harness und Anbieter als eigene Datei `<harness>-<anbieter>.json`, bei `copilot` je Ziel des Halters
als `copilot-<ziel>.json` (Entscheid des Orchestrators, 29.11.2026; alt: `copilot-copilot.json` für alle Ziele). Wer sie schreibt,
steht in Abschnitt 3.
Ort und Rechte legt der Bau fest, mit Messung (Entscheid des Orchestrators, 28.11.2026). Gebaut ist der Ort für `copilot` (Vertrag
`halter`, Abschnitt 4, Punkt „Modellliste ablegen“): unter Linux in Schritt I der Ordner `modellwahl` neben der Kette des Halters,
etwa `/heim/beispiel/.local/state/agent-workbench/halter/modellwahl/copilot-api.individual.githubcopilot.com.json`, Ordner 0700 und
Datei 0600 der Kennung der Person. alt: „im Zustandsordner der Installation (Vertrag 1), etwa `/heim/beispiel/zustand/modellwahl/copilot-copilot.json`“. Grund: Der
Halter schreibt nur in seinen eigenen Ordner, den der Einschluss sperrt; in Schritt II (Systemnutzer) erreicht er den Zustandsordner der
Person nicht. Ein Leser nimmt die Datei nur, wenn der Ordner ein Ordner der eigenen Kennung mit genau 0700 und kein Verweis ist und die
Datei eine reguläre Datei der eigenen Kennung mit 0600; sonst gilt „nicht geprüft“.

- **Name des Ziels.** `<ziel>` ist der Name des Ziels in `halter.json`; das Paket nennt jedes Ziel nach seinem Host. Der Name hat
  die Form `^[a-z0-9][a-z0-9._-]{0,63}$`, enthält kein `..`, endet nicht auf `.zuletzt` und ist nicht tokenähnlich nach Abschnitt 2
  (Anfänge, Wörter, Teile zwischen `.`, `_`, `-` höchstens 19 Zeichen). Der Halter prüft dazu, dass kein gehaltenes Geheimnis im
  Namen steht. Grund: kein `/` und kein Verweis aus dem Ordner, keine Verwechslung der Liste eines Ziels `x.zuletzt` mit der Datei
  „zuletzt angefragt“ des Ziels `x`, kein Geheimnis im Dateinamen. Ein Name, der die Regel verletzt, gibt keine Datei; der Leser
  sieht „nicht geprüft“ (Vertrag `halter`, Abschnitt 4, Punkt „Ort und Rechte“).
- **Ziel der Route.** Der Leser nimmt als Ziel der Route jedes gebundene Netzziel der Route (`kopf-einsetzen` mit
  `schluessel: true`, keine Unterdomäne), dessen Host das Ziel des Halters nennt (Vertrag 8, Abschnitt 12, `halter_ziel`); jeder
  Host zählt einmal. Hat die Route genau ein solches Ziel, liest er dessen Datei. Hat sie mehrere, nimmt er die eine Liste unter
  ihnen, die `gemessen` ist und höchstens 24 h vor dem Zeitpunkt der Wahl und nicht danach gemessen wurde. Kein Ziel, oder bei
  mehreren keine oder mehr als eine solche Liste, heißt „nicht geprüft“: ohne eindeutiges Ziel keine Wahl (fail closed). Grund:
  Die Route `copilot` des Erststart-Profils hat vier gebundene Netzziele, davon zwei Modell-Hosts; mit einem Konto antwortet
  gewöhnlich nur einer mit einer Liste (hergeleitet, nicht mit Konto gemessen). Diese Lesart von „eindeutig“ ist ein
  Projektentscheid, bestätigt (Entscheid des Orchestrators, 03.12.2026; OPEN M14). alt: „Projektentscheid zur Bestätigung (OPEN M14).“
- **Übergang.** Die alte Datei `copilot-copilot.json` gehört nur noch zu einem Ziel, das wirklich `copilot` heißt; im Paket heißt
  keines so. Sie verfällt nach 24 h, und `postrm purge` räumt jede reguläre Datei in `modellwahl`.

Gebaut (`modellwahl::datei::copilot_lesen`, `modellwahl::copilot_liste`, `modellwahl::datei::route_ziele`): Der
Leser öffnet den Ordner und die Datei ohne Verweis zu folgen, die Datei auch ohne zu blockieren (ein FIFO an ihrer Stelle hält ihn nicht
auf), prüft beides mit `fstat` und nimmt höchstens 262 144 Byte; eine größere oder ungültige Datei und eine Liste eines anderen Harness
gelten als „nicht geprüft“. Für `pi` und `opencode` misst der Leser selbst (Abschnitt 3); einen Ort dafür gibt es noch nicht (OPEN M4).

**Ort und Leseregel unter Windows** (Entscheid des Orchestrators, 01.12.2026; Vertrag `halter`, Abschnitt 2.2a, „Rechte der
Modellliste“). Der Halter legt die Liste je Konto und Ziel in `%ProgramData%\agent-workbench\halter\modellwahl\<SID>\copilot-<ziel>.json`
ab, etwa `%ProgramData%\agent-workbench\halter\modellwahl\S-1-5-21-1000-1000-1000-1001\copilot-api.individual.githubcopilot.com.json`.
`%ProgramData%` kommt vom System (`winsys::programmdaten`), nie aus der Umgebung; `<SID>` ist die eigene SID des Lesers
(`winsys::eigene_sid`) in der Form der Konten des Halters (`S-1-5-21-` oder `S-1-12-1-` und genau vier Zahlen). Ordner und Datei gehören
der Dienst-SID von `NT SERVICE\wb-halter`, die aus dem Namen folgt. Zuerst prüft der Leser die Ebene `%ProgramData%\agent-workbench`
mit `winsys::eltern_oeffnen` (kein Reparse-Punkt, nicht umgelenkt, Besitzer Administratoren oder `SYSTEM`; `datei::windows_ebene`) und
hält ihren Griff beim Lesen; eine Ablehnung ist „nicht geprüft“ (Entscheid des Orchestrators, 01.12.2026). alt: ohne Prüfung der Ebene.
Fortschreibung 02.12.2026 (Entscheid des Orchestrators, 02.12.2026; Vertrag Windows-Einschluss, Nachtrag „Ort ohne Umgebung“):
`winsys::programmdaten` liest den rohen Registrywert mit dem Laufwerk des Windows-Verzeichnisses und folgt `SystemDrive` nicht mehr.
Ebene, Ordner und Datei müssen auf dem Volume des Windows-Verzeichnisses liegen; `winsys` prüft das am offenen Griff
(`eltern_oeffnen`, `fremd_oeffnen`, `fremd_lesen`, Fehler `Volume`). Ein nicht bestimmbarer Ort und ein anderes Volume sind
„nicht geprüft“ wie jede andere Ablehnung. alt: `%ProgramData%` aus `SHGetKnownFolderPath`, ohne Prüfung des Volumes.
Ein Leser nimmt die Datei nur, wenn der Ordner `<SID>\` und dann
die Datei je ohne Reparse-Punkt geöffnet werden, die richtige Art haben und am Griff die Prüfung der Leser bestehen: Besitzer die
Dienst-SID, geschützte Liste ohne vererbten Eintrag, erlaubende Einträge nur für die Dienst-SID und die eigene SID, für die eigene SID
Lesen und kein Recht zum Schreiben, Anlegen, Löschen oder Ändern von Liste oder Besitzer (`winsys::fremd_oeffnen`,
`winsys::fremd_lesen`). Erst danach liest er höchstens 262 144 Byte. Jede Abweichung, eine größere oder ungültige Datei und eine Liste
eines anderen Harness gelten wie unter Unix als „nicht geprüft“. Die Regel über die Ziele der Route ist dieselbe wie unter Unix.
Gebaut: `modellwahl::copilot_liste(route, jetzt_ms)` und `modellwahl::liste_fuer(harness, route, schluessel, jetzt_ms)` unter Windows,
`modellwahl::datei::copilot_lesen_windows`; rein und auf jedem System geprüft: `datei::windows_ordner`, `datei::windows_datei`,
`datei::sid_gilt`, `datei::liste_aus`, `modellwahl::aus_zielen`. Für `pi` und `opencode` misst der Leser unter Windows wie unter Unix; die
Schlüsseldatei der Route liest er dort mit der Regel des Modellwegs unter Windows (Entscheid des Orchestrators, 01.12.2026; Vertrag 8,
Abschnitt 17a.7): Er ruft dieselbe Funktion (`modellweg::schluessel::lies`), also dieselbe Öffnung mit `winsys::eigen_oeffnen` (eigener
Besitzer, geschützte Liste nur für die eigene Kennung und `SYSTEM`), dieselbe Prüfung gegen eine Umlenkung mit
`winsys::nicht_umgelenkt`, dieselbe Grenze von 4097 Byte und dieselbe Form von einer Zeile `^[\x21-\x7e]{1,4096}$`. Er liest sie nur
nach einer Antwort 401 oder 403 und nur, wo der Schlüssel hingehen darf (Abschnitt 3); einen Ort legt er nicht fest, er nimmt den Pfad
der Einstellungen, den der Modellweg als `--schluessel-datei` bekommt. Jeder Fehler (fehlende Datei, Umlenkung, falsche Art, fremder
Besitzer, fremde oder geerbte Liste, falsche Form, zu lang, leer) heißt „nicht geprüft“, ohne Unterschied nach außen (fail closed);
ohne Schlüsseldatei in den Einstellungen bleibt es unverändert. Den Aufrufer in „Lauf starten“ (Schritt 4b) gibt es unter Windows noch
nicht (Vertrag `halter`, OPEN 30). alt: „die Schlüsseldatei liest er dort nicht.“ Nicht in der Windows-VM gemessen; die Messung braucht ein zweites Konto oder den Halter als Dienst. alt: „Unter Windows
gibt es weder Ort noch Leseregel; `copilot_liste` und `liste_fuer` gibt es nur unter Unix.“

**Zuletzt angefragt** (Entscheid des Orchestrators, 28.11.2026). Neben der Liste von copilot liegt eine zweite Datei mit dem Modell der
letzten Anfrage je Ziel, etwa
`/heim/beispiel/.local/state/agent-workbench/halter/modellwahl/copilot-api.individual.githubcopilot.com.zuletzt.json`:
`{"fassung": 1, "ziel": <Name des Ziels>, "modell": <Name der Liste oder "anderer">, "gemessen_ms": <Ganzzahl>}` (je Ziel eine
Datei, Entscheid des Orchestrators, 29.11.2026; alt: `copilot-copilot.zuletzt.json` mit `"ziel": "copilot"`). `modell` ist `anfrage.model`
der Zeile des Halters, also nur ein Name der gemessenen Liste, sonst `anderer` (Vertrag `halter`, Abschnitt 4, Punkt „Modell der
Anfrage“). Der Halter kennt keine Sitzung; die Ansicht zeigt den Wert darum als „zuletzt angefragt“, nicht als Modell einer Sitzung.

## 2. Grenzen: Namen, Werte, Geheimnisse

- **Nur Namen der Quelle.** Ein Name in der Liste stammt aus der Antwort der Quelle: `data[].id` von `GET /models` (copilot, über
  die Zeile des Halters) oder `data[].id` von `GET <ziel>/models` (lokaler Server). Ein Name aus einer Nutzereingabe, aus
  `Startwahl`, aus der Einstellungsdatei oder aus einer Startdatei kommt nie in die Liste.
- **Namensregel.** Ein Name gilt nur, wenn er (a) die Form von `modell` aus Vertrag 1 hat (1 bis 128 Zeichen aus
  `[A-Za-z0-9._:/@+-]`) und (b) nicht tokenähnlich ist: kein Anfang aus `gho_`, `ghu_`, `ghp_`, `ghs_`, `ghr_`, `github_pat_`, `sk-`
  (jede Schreibung), keines der Wörter `token`, `secret`, `key`, `session`, `credential` (jede Schreibung, auch als Teil), kein Teil
  zwischen den Trennern `.`, `_`, `:`, `/`, `@`, `+`, `-` länger als 19 Zeichen. Die Regel (b) ist die des Halters (Vertrag
  `halter`, Abschnitt 4, Punkt „Werte“), erweitert um die Trenner, die lokale Namen tragen (`qwen3:8b`, `huihui_ai/…`). Der
  Halter prüft dazu die gehaltenen Geheimnisse; die Liste übernimmt nur Namen, die er schon durchgelassen hat.
- **Keine Kürzung eines Namens.** Ein Name, der die Regel verletzt, fällt ganz weg und erhöht `verworfen`. Ein doppelter Name fällt
  weg und erhöht `verworfen`. Es gibt keine abgeschnittenen oder umgeschriebenen Namen.
- **Höchstens 200 Einträge** in der Reihenfolge der Quelle; danach `abgeschnitten: true`, weitere Namen zählen nicht.
- **Feste Werte statt Text.** `verfuegbar`, `grund` und `efforts` kommen nur aus festen Listen. Ein Wert der Quelle außerhalb dieser
  Listen wird nie übernommen: Er wird zu einem Grund (`policy_anderer`) oder fällt weg.
- **Keine Geheimnisse.** Die Liste trägt keinen Schlüssel, kein Token, keinen Kopf, keine Adresse mit Zugangsdaten und keinen Text
  der Antwort außer den Namen. Die Datei der Liste ist kein Geheimnis und darf in Ansicht und Protokoll stehen.
- **Vergleich.** Ein Start trifft einen Eintrag nur bei genau gleichem Namen (Byte für Byte, auch Groß- und Kleinschreibung).

## 3. Weg je Harness

### copilot

- **Quelle.** Die Antwort auf `GET /models` am Modell-Host des Ziels `copilot`, die die Copilot CLI bei jedem Start selbst abruft
  oder der Halter selbst abfragt (Punkt „Schreiber“). Nur der Halter sieht sie, denn nur er hält das Token. Er schreibt heute je gemessene Antwort eine Zeile `halter.antwortform` mit
  `modelle` (je Name `policy.state`, `model_picker_enabled`, `capabilities.supports.reasoning_effort`; Vertrag `halter`, Abschnitt
  4, Punkt „Modellliste“; `rust/crates/halter/src/antwortform.rs`, `Modell` und `modelle_json`).
- **Abbildung.** `verfuegbar` ist `ja` genau bei `policy.state` gleich `enabled` und `model_picker_enabled` gleich `true`. Die
  übrigen Fälle stehen in der Tabelle der Gründe. `efforts`: die Stufen des Halters (`none`, `low`, `medium`, `high`, `xhigh`, `max`)
  aus `capabilities.supports.reasoning_effort`; fehlt das Feld, `[]`; hat es eine andere Form, `null`.
- **Wann gemessen.** Während jedes Laufs von copilot, denn die CLI ruft `GET /models` bei jedem Start. Dazu fragt der Halter selbst
  ab, jedes Ziel mit `anmeldung.copilot` für sich: nach einer Anmeldung (das gehaltene Token ist neu) und wenn keine gültige Liste
  des Ziels vorliegt (fehlt, `nicht_geprueft` oder älter als die Höchstdauer), je Ziel höchstens einmal je 10 min und nach Fehlern
  mit wachsendem Abstand bis 6 h (Entscheid des Orchestrators, 29.11.2026; Vertrag `halter`, Abschnitt 4, Punkt „Eigene Abfrage“). Ohne Token gibt es keine Messung: `stand` ist
  `nicht_geprueft`, `grund` `keine_messung`. alt: „Nur während eines Laufs von copilot, denn erst die CLI ruft `GET /models`. Vor
  dem ersten Start gibt es keine Messung.“
- **Schreiber: der Halter** (Entscheid des Orchestrators, 28.11.2026). Er misst `GET /models` des Ziels `copilot` immer, nicht nur hinter
  dem Schalter `erststart_antwortform`, und legt die Liste nach Abschnitt 1 ab. Gebaut (Vertrag `halter`, Abschnitt 4, Punkt
  „Modellliste ablegen“): Gemessen wird jedes `GET /models` an einem Ziel mit dem Schlüssel `anmeldung.copilot`; jede Messung ersetzt
  die Liste ihres Ziels (Entscheid des Orchestrators, 29.11.2026; alt: „ersetzt die Liste“), eine gescheiterte mit `nicht_geprueft`
  (`antwort_ungueltig`, vor dem Kopf des Ziels `quelle_nicht_erreichbar`, nach 401 oder 403 mit vollständigem Körper
  `nicht_berechtigt`; alt: auch 401 und 403 `antwort_ungueltig`). Der
  Halter fragt auch selbst ab, nur mit genau `GET /models` und nie mit einem Chat-Aufruf (Entscheid des Orchestrators, 29.11.2026;
  Vertrag `halter`, Abschnitt 4, Punkt „Eigene Abfrage“); die Liste geht über denselben Schreiber. alt (bis 29.11.2026): „Der
  Halter fragt nie selbst ab.“ Grund: Die erste Messung darf nicht an einem Start der CLI hängen. Die Einträge stehen in Bytefolge
  der Namen, der Reihenfolge der Zeile des Halters. `verworfen` zählt auch die Namen, die der Halter schon verwarf, und jeden
  doppelten. alt: „Heute misst er nur hinter dem Schalter und hält die Liste nur bis zum Ende seines Laufs; beides ändert der Bau.“
- **Höchstdauer: 24 Stunden** (86 400 000 ms) ab `gemessen_ms`, an der Grenze einschließlich (Entscheid des Orchestrators,
  28.11.2026). Danach, und wenn `gemessen_ms` nach dem Zeitpunkt der Wahl liegt, gilt sie als `nicht_geprueft`. Grund: Die Freigabe
  eines Modells (`policy`) kann sich jederzeit ändern, und jeder Lauf von copilot misst neu.
- **Echtes Modell.** Welches Modell die CLI wirklich anfragt, nennt die Zeile des Halters als `anfrage.model`, nur als Eintrag der
  gemessenen Liste, sonst `anderer`. Der Halter legt den Wert der letzten Anfrage als „zuletzt angefragt“ neben die Liste (Abschnitt
  1); die Ansicht zeigt ihn beim Rückfall (Abschnitt 5).

### pi

- **Quelle.** Der lokale Server am `ziel` der lokalen Route (Vertrag 2), nur lesend: `GET <ziel>/models` (OpenAI-Form, `data[].id`)
  für die Namen, dazu, wenn der Server sie anbietet, `GET /api/tags` am selben Host und Port (Ollama-Form, `models[].name` und
  `models[].capabilities`) für die Fähigkeiten. Kein Modellstart, kein Laden. `quelle` ist `lokal-api-tags`, wenn die zweite Antwort
  brauchbar war, sonst `lokal-v1-models`. Scheitert die zweite Antwort, bleibt die erste gültig.
- **pi selbst ist keine Quelle.** `pi --list-models` und der RPC-Befehl `get_available_models` nennen nur, was in der
  Anbieter-Datei steht. Diese Datei schreibt „Lauf starten“ mit genau einem Modell, dem der Route (Vertrag 1, Startform `pi`). Die
  Liste von pi sagt also nichts über den Server.
- **Abbildung.** Jeder gültige Name aus `data[].id` ist ein Eintrag. Ohne Fähigkeiten: `ja`, `efforts: null`. Mit Fähigkeiten:
  `ja` bei `completion`, sonst `nein` mit `kein_chat`; `efforts` bei `thinking` gleich `off`, `minimal`, `low`, `medium`, `high`,
  sonst nur `off`. Die Stufen sind die, die pi 1.7.0 für ein Modell mit `"reasoning": true` anbietet (gemessen, Abschnitt 8).
- **Anbieter-Datei mit `reasoning`** (Entscheid des Orchestrators, 28.11.2026). „Lauf starten“ schreibt `"reasoning": true` an das
  Modell der Anbieter-Datei, wenn die Liste für dieses Modell `thinking` meldet (`efforts` mehr als `off`). Ohne das bietet pi nur
  `off` an, und ein `--thinking` hätte keine Wirkung (Abschnitt 8). Gebaut für den Worker (`harness::pi_anbieter`, Vertrag 1, „Startform
  `pi` mit `reasoning`“); ohne `--worker` misst „Lauf starten“ nicht und schreibt `reasoning` nicht (Vertrag 1, OPEN 46). alt: „Gebaut ist
  das nicht.“
- **Wann gemessen.** Der Leser misst bei jedem Start selbst, mit einer Frist von 2 s je Abruf: „Lauf starten“ beim Worker in Schritt 4b
  (Vertrag 1; gebaut, `modellwahl::lokal::messen`) und, noch nicht gebaut, der Dienst vor dem Schreiben der Startdatei (Abschnitt 5). Die
  Ansicht misst für die Einstellungen ebenso (OPEN M4). Damit ist eine lokale Liste nie älter als der Start. alt: „Vorschlag: der Leser
  misst bei jedem Start selbst, mit einer Frist von 2 s je Abruf: der Dienst vor dem Schreiben der Startdatei (Abschnitt 5) und „Lauf
  starten“ beim Worker vor Schritt 4b (Vertrag 1).“
- **Abruf, gebaut.** `GET` mit HTTP/1.1 und `Connection: close`, ohne Cookie, ohne Weiterleitung; eine Frist für den ganzen Abruf;
  höchstens 1 MiB Körper, `Content-Length` oder `chunked`; ein Ziel mit `https` mit dem Truststore des Systems. Der Name des Ziels
  wird einmal je Messung aufgelöst; jeder Abruf geht nur an diese Adressen. Den zweiten Abruf (`GET /api/tags`) gibt es nur nach einer
  brauchbaren ersten Antwort (Status 200, ein Objekt). Kein Faden: „Lauf starten“ bleibt vor seinen Kindern einfädig. Ohne Statuszeile
  gilt der Server als nicht erreichbar (`quelle_nicht_erreichbar`). alt: „`GET` mit HTTP/1.1 und `Connection: close`, ohne
  Schlüssel, ohne Cookie, ohne Weiterleitung; …“ (ohne die eine Auflösung).
- **Schlüssel der Route, gebaut** (Entscheid des Orchestrators, 29.11.2026). Antwortet `GET <ziel>/models` ohne Schlüssel mit 401 oder
  403, fragt der Leser genau einmal neu, mit dem Schlüssel der Route. Es ist dieselbe Datei, die „Lauf starten“ dem Modellweg als
  `--schluessel-datei` gibt (Feld `schluessel` je Route in `lauf.json`), mit derselben Regel (Vertrag 8, Abschnitt 5.2: `O_NOFOLLOW`,
  reguläre Datei der eigenen Kennung, Modus genau 0600, eine Zeile `^[\x21-\x7e]{1,4096}$`) und im selben Kopf
  `Authorization: Bearer <schluessel>` (Vertrag 8, Abschnitt 10). Regeln:
  - Der Schlüssel geht nur an `<ziel>/models`, nur an die Adressen der einen Auflösung, mit `https` oder mit `http` nur an
    `127.0.0.1` (wie der Modellweg, Vertrag 8, Abschnitt 6). Nie an `/api/tags` (der Pfad liegt nicht unter dem `ziel`), nie an einen
    anderen Host, nie bei einer Umleitung: Ein 3xx ist eine ungültige Antwort.
  - Jeder andere Status als 401 und 403 schickt keinen Schlüssel. Fehlt der Eintrag der Route, verletzt die Datei die Regel, ist der
    Schlüssel falsch oder kommt mit ihm keine brauchbare Antwort, bleibt die Liste `nicht_geprueft`. Es gibt keinen dritten Abruf.
    Den Grund gibt die letzte Antwort: 401 oder 403 (mit Schlüssel, oder ohne, wenn kein Schlüssel ging) ist `nicht_berechtigt`,
    jede andere `antwort_ungueltig` (Entscheid des Orchestrators, 29.11.2026, für die Antwort mit Schlüssel; dass ohne Schlüssel die
    erste Antwort ebenso zählt, ist eine Festlegung des Baus vom selben Tag). alt: immer `antwort_ungueltig`.
  - **Leck-Sperre** wie im Modellweg (Vertrag 8, Abschnitt 7): Enthält die Antwort auf den Abruf mit Schlüssel dessen Bytes, roh oder in
    einem Text des JSON-Körpers (auch nach einer Maskierung wie `\u004d`), ist sie ungültig. So kommt der Schlüssel nie als Name in die
    Liste.
  - Der Schlüssel liegt nur im Speicher des Lesers: im Lesepuffer der Datei (fester Puffer, nach der Prüfung genullt), im Schlüssel
    selbst und in der Anfrage (je ein Puffer fester Größe, beim Ende genullt) und in der rohen Antwort (danach genullt). Er wird direkt
    nach dem Abruf mit Schlüssel genullt, vor `GET /api/tags`. Er steht nie in der Liste, einem Text eines Fehlers, argv, der Umgebung
    oder einer Datei. Nicht steuerbar sind die Puffer des Kerns und der TLS-Bibliothek (hergeleitet).
  - Wer misst: „Lauf starten“ in Schritt 4b als die Person, also mit derselben uid wie der Modellweg (unter Linux trägt dieser dazu die
    egid `wb-bruecke`, die für die Prüfung „eigene Kennung, 0600“ nicht zählt). Der Dienst misst so nur, wenn er als dieselbe Person
    läuft und denselben Pfad übergibt; sonst bleibt es `nicht_geprueft` (fail closed).
  - Gebaut: `modellwahl::lokal::messen(harness, ziel, schluessel, uid, jetzt_ms)` und `modellwahl::liste_fuer(…, uid, schluessel, …)`
    mit `schluessel` als Pfad der Datei; `rust/crates/modellwahl/src/schluessel.rs`. Die Fähigkeiten hinter einem Schlüssel
    (`/api/tags`) misst der Leser noch nicht; ohne sie ist `efforts` `null`. Entschieden ist, dass der Schlüssel auch dorthin darf
    (Abschnitt OPEN, M15).
- **Gateway über den Halter (Entscheid des Orchestrators, 18.12.2026; Vertrag 8, Abschnitt 5.2, Nachtrag Gateway-Schlüssel).** Für
  eine Route mit einem `https`-Ziel misst der Leser nicht selbst und liest keine Schlüsseldatei. Er liest die Liste, die der Halter
  mit seiner eigenen Abfrage ablegt (Halter-Vertrag, Abschnitt 4, Punkt „Eigene Abfrage“): die Datei `pi-<ziel>.json` im Ordner der
  Listen des Halters, mit `<ziel>` gleich dem Namen des Ziels in `halter.json` (das Paket nennt es nach dem Host des `ziel`), mit
  derselben Regel der Leser und derselben Gültigkeit wie bei `copilot` (Abschnitt 1, „Ort“; höchstens 24 h alt). Die Liste hat die
  Form einer lokalen Messung: `harness` `pi`, `anbieter` `wb-lokal`, `quelle` `lokal-v1-models`; sie gilt für `pi` und `opencode`
  gleich, weil sie die Modelle des Gateways nennt. Eine Datei mit anderer Form, auch eine Liste von `copilot`, gilt nicht. Fehlt sie
  oder ist sie ungültig, ist die Liste `nicht_geprueft` (fail closed). Grund: Der Schlüssel ist ein Geheimnis der Person beim Halter, „Lauf
  starten“ hat die Rolle `bruecke` nicht, und kein Schlüssel soll im Leser liegen. Der Punkt „Schlüssel der Route“ oben gilt nur
  noch für die Loopback-Route mit `http`. alt: Auch eine Route mit `https` maß der Leser selbst und las bei 401 oder 403 die
  Schlüsseldatei der Route.
- **Andere Anbieter.** Im Pilot hat `pi` nur den Anbieter `wb-lokal` (Vertrag 1). Mit leerem `HOME` nennt pi keine Modelle („No
  models available“). Jeder andere Anbieter ist `nicht_geprueft` und für einen Worker nie wählbar.

### opencode

- **Quelle.** Derselbe lokale Server wie bei `pi`, auf demselben Weg, auch mit dem Schlüssel der Route (Entscheid des Orchestrators,
  29.11.2026). opencode selbst ist auch hier keine Quelle: Seine Liste
  (`opencode models`, `opencode api model.list`) nennt das Modell der Konfigurationsdatei von „Lauf starten“ und dazu eingebaute
  Cloud-Modelle des Anbieters `opencode`, auch mit leerem `HOME`, mit `OPENCODE_PURE=1` und ohne Abruf von models.dev (gemessen,
  Abschnitt 8). Die Liste dieses Vertrags übernimmt nur den Anbieter `wb-lokal`.
- **Abbildung.** Wie bei `pi`; `efforts` bei `thinking` gleich `low`, `medium`, `high`, sonst `[]`. Die Stufen sind die Varianten,
  die opencode 2.3.2 für ein Modell von `wb-lokal` anbietet (gemessen, Abschnitt 8). Der Eintrag `options.reasoningEffort` nimmt
  zwar alle sieben Werte an (Vertrag 2), wählbar sind aber nur diese drei, bis weitere an einer Anfrage gemessen sind (Entscheid des
  Orchestrators, 28.11.2026).

## 4. Regel „wählbar“

Für einen Start mit Harness `h`, Modell `m` und dem weitergegebenen Effort `e` (Vertrag 1, Abschnitt „Effort immer
ausdrücklich“) prüft der Leser in dieser Reihenfolge:

1. **nicht geprüft**: Es gibt keine Liste für `h` und den Anbieter, oder sie ist ungültig, hat `stand` `nicht_geprueft`, ist älter
   als die Höchstdauer oder stammt aus der Zukunft.
2. **keine wählbar**: Kein freigegebener Eintrag außer einem Eintrag `auto` hat `verfuegbar` `ja` (Freigabe: Abschnitt 13).
   alt (bis zum Nachtrag A196): „Kein Eintrag außer einem Eintrag `auto` hat `verfuegbar` `ja`.“ Davor: „Kein Eintrag hat
   `verfuegbar` `ja`.“
3. **Modell nicht wählbar**: Kein Eintrag heißt genau `m`, sein `verfuegbar` ist nicht `ja` (auch `nicht_geprueft`), `m`
   ist `auto`, oder `m` ist für den Anbieter der Liste nicht freigegeben (Abschnitt 13). alt (bis zum Nachtrag A196): ohne „oder
   `m` ist … nicht freigegeben“; davor ohne „oder `m` ist `auto`“.
4. **Effort nicht wählbar**: `e` ist gesetzt, nicht der neutrale Effort des Harness und steht nicht in `efforts` des Eintrags (auch
   bei `efforts: null`). Neutral ist bei `copilot` `none` (die CLI sendet dann kein Feld, Vertrag 1, gemessen am 27.11.2026) und bei
   `pi` `off`; `opencode` hat keinen neutralen Effort, denn er sendet jeden Wert als `reasoning_effort` (Vertrag 2).
5. Sonst ist der Start wählbar.

Die Grenze der Admins (Vertrag 1, Stufe 18) gilt daneben unverändert. Wählbar heißt nicht erlaubt; ein Start muss beides bestehen.

**`auto` ist nie wählbar** (Entscheid des Orchestrators, 29.11.2026). Ein Eintrag mit dem Namen `auto` ist nie wählbar, auch wenn
die Liste ihn mit `verfuegbar` `ja` führt, und auch nicht als festes Modell einer Route. Er zählt auch für Lage 2 nicht: Eine Liste,
in der nur `auto` `ja` hat, ist „keine wählbar“. Grund: `--model auto` lässt die CLI `POST /auto` rufen, und das gibt ihr ein
`access_token` (Vertrag `halter`, Abschnitt 4; Abschnitt 5 (c)). Die Regel gilt für jede Schreibweise (`auto`, `Auto`, `AUTO`;
Projektentscheid, 29.11.2026). Grund: Ob die CLI den Namen ohne Rücksicht auf die Schreibweise liest, ist nicht gemessen; fail closed.
**Nachtrag 2 (Entscheid des Orchestrators, 29.11.2026):** Nie wählbar ist jeder Name, der `auto` als eigenes Glied führt; Glieder
sind die Teile zwischen `.`, `-`, `_`, `:`, `/`, `@` und `+`. `auto`, `gpt-5.6-luna-free-auto` (am 29.11.2026 in der
gemessenen Liste von individual), `auto-x` und `a.auto.b` sind nie wählbar; `autopilot` und `gpt-auton` bleiben möglich. Grund:
Ob hinter solchen Namen eine Auswahl durch den Dienst steckt, ist nicht bekannt (fail closed). alt (Nachtrag 1): nur der Name
`auto` in jeder Schreibweise. Gebaut: `modellwahl::fuehrt_auto`, Test `a_name_with_auto_as_a_part_is_never_waehlbar`.
Die Namen der Regel stehen in `glieder.json`: `gesperrt` führt `auto` als eigenes Glied, `frei` nicht. Genau diese Datei lesen
und prüfen Name für Name (Entscheid des Orchestrators, 29.11.2026): der Test des Lesers oben, das native Fenster mit seiner eigenen
Fassung (`rust/crates/fenster`, Test `the_rule_of_the_window_holds_for_every_name_of_the_contract`) und `pruefen.py`. Zwei
Fassungen einer Regel sind so gleich belegt. Ein neuer Name der Regel kommt in `bau-faelle.py` hinzu. Der Läufer des Probelaufs
hat eine eigene Umsetzung und liest die Datei nicht. Er schließt `auto` seit dem 29.11.2026 mit eigener Regel aus (`fuehrt_auto`, `rust/spec/vorfuehrung/laeufer/drehbuchlib/konfig.py`; OPEN M16).
alt: „Der Läufer des Probelaufs hat eine eigene Umsetzung und liest die Datei nicht (OPEN M16).“
Fälle: `wahl-worker-auto`, `wahl-worker-auto-gross`, `wahl-mensch-nur-auto`, `wahl-worker-glied-auto`, `wahl-worker-autopilot`,
`werkbankwahl-auto-zuerst`, `werkbankwahl-auto-gross-zuerst`, `werkbankwahl-nur-auto`, `werkbankwahl-route-auto`,
`werkbankwahl-glied-auto-zuerst`, `werkbankwahl-route-glied-auto`. alt: Die Regel kannte `auto` nicht; ein
Eintrag `auto` mit `ja` war wählbar wie jeder andere.

Gebaut (`modellwahl::lage`): Lage 1 gilt auch für eine Liste eines anderen Anbieters als dem des Harness (`copilot` für `copilot`,
`wb-lokal` für `pi` und `opencode`); ein Start ohne Modell trifft keinen Eintrag (Lage 3). Die Höchstdauer rechnet ohne Überlauf.

**Freigabe (Nachtrag A196, Abschnitt 13).** Die Regel gilt auf der Liste ohne die Modelle, die nicht freigegeben sind
(`freigabe::nur_freigegebene`). Daraus folgen Lage 2 und Lage 3 für ein Modell ohne Freigabe; ein neuer Code entsteht nicht. Die
Freigabe ersetzt keine andere Bedingung: Ein freigegebenes Modell mit `verfuegbar` `nein` bleibt nicht wählbar, ebenso eine alte
Liste und ein Effort außerhalb von `efforts`.

## 5. Verhalten beim Start

### Worker

**Merkmal Worker** (Entscheid des Orchestrators, 28.11.2026): die Option `--worker` im Aufruf von „Lauf starten“ (Vertrag 1, Abschnitt
„Modell oder Effort beim Worker nicht wählbar“). Nur der Dienst setzt sie, bei `Starten` mit `orchestrator` und beim Start nach einer
Anforderung. Sie macht „Lauf starten“ nur strenger: Ohne sie prüft es keine Modellwahl.

Ein Worker startet nie mit einem Ausweichen. Auch „nicht geprüft“ bricht ab (Entscheid des Betreibers, 28.11.2026). Jede Lage außer 5 endet in „Lauf starten“ mit Exit 69 und einem eigenen Code: 1 mit
`lauf.modellwahl_nicht_geprueft`, 2 und 3 mit `lauf.modell_nicht_waehlbar`, 4 mit `lauf.effort_nicht_waehlbar`. Schritt, Codes,
Meldung an den Dienst und die Frist des Dienstes stehen in Vertrag 1, Abschnitt „Modell oder Effort beim Worker nicht wählbar“. Der
Dienst gibt den Grund unverändert an den Orchestrator (`abgelehnt lauf.modell_nicht_waehlbar`); der Weg geht über den Meldeweg und
die Stelle (Vertrag 1, „Worker anfordern“; Vertrag `dienst`, Nachtrag „Kanal zur Stelle“, Punkt 10). Ein Worker ohne Modell kommt
nicht bis zu dieser Prüfung: Ihn lehnt schon der Dienst mit `worker_ohne_modell` ab (Vertrag 1, derselbe Abschnitt).

### Vom Menschen gestartet

Ein Start ohne Merkmal Worker (auch ein Orchestrator, den ein Mensch startet) nimmt in den Lagen 1 bis 4 einen Rückfall, wenn es
einen tragfähigen gibt, und zeigt einen Hinweis. Gibt es keinen, endet er fail closed (Regel „tragfähig“ unten). **Der Dienst
entscheidet den Rückfall** vor dem Schreiben der Startdatei, mit den Regeln dieses Vertrags, und zeigt den Hinweis (Entscheid des
Orchestrators, 28.11.2026). Er schreibt die Startdatei gleich in der Form des Rückfalls; „Lauf starten“ prüft ohne `--worker` keine
Modellwahl und braucht keine neue Meldezeile.

Grundsatz (Wortlaut des Betreibers, Herkunft oben): die Vorgabe der CLI ohne Effort, das Modell, das die CLI wählt, und ein Hinweis.

**Der Weg ohne Modell ist nicht der Rückfall** (Entscheid des Orchestrators, 28.11.2026). Den Weg ohne Modell und ohne Effort beschreibt
Vertrag 1 (Nachtrag zum Start ohne Modell, nur `copilot`). Er ist gebaut, aber er ist kein Rückfall. Grund, gemessen mit Konto am
28.11.2026 (CLI 1.0.88): Ohne `--model` schickt die CLI keinen Chat-Aufruf; ihr Log meldet „Auto-mode unavailable and no fallback
model could be resolved.“. Die Wege des Rückfalls sind, in dieser Reihenfolge:

- **(a) Modell, ohne Effort.** Der Start trägt `--model` mit dem Modell der Route, sonst dem Modell des Starts, und keinen Effort: bei
  `copilot` kein `--reasoning-effort` (die Form `weglassen` von Vertrag 1), bei `pi` kein `--thinking`, bei `opencode` kein
  `options.reasoningEffort`. Weg `ohne_effort`. Gemessen mit Konto am 28.11.2026 (CLI 1.0.88, Startdatei `"modell": "gpt-6-luna"`,
  `"effort": "weglassen"`, argv `--model gpt-6-luna` ohne `--reasoning-effort`): Die CLI fiel auf `gpt-4o-mini` zurück, sandte selbst
  `reasoning_effort: medium` und bekam 400 `invalid_reasoning_effort`. Bei `copilot` ist (a) darum nicht tragfähig.
- **(b) Wahl der Werkbank.** Der Dienst nimmt ein Modell mit `verfuegbar` `ja` aus der Liste des Halters (Abschnitt 3) und zeigt den
  Hinweis „Wahl der Werkbank“. Die Wahl ergibt nie `auto` (Abschnitt 4, „`auto` ist nie wählbar“). Der Leser bietet sie als
  `modellwahl::wahl_der_werkbank(liste, harness, route_modell, effort, jetzt_ms)`: der erste Eintrag der Liste, der nach Abschnitt 4
  wählbar ist, mit festem Modell der Route nur dieses; `None` ist „kein waehlbares Modell“. Die Prüfung nach Stufe 18 von Vertrag 1
  bleibt beim Dienst. Gemessen mit demselben Konto am 28.11.2026: Die Liste hatte 46 Modelle, davon 0 mit `verfuegbar` `ja`.
  Mit diesem Konto findet (b) also kein Modell. Einträge mit `picker_aus` nimmt (b) nicht (Entscheid des Orchestrators, 03.12.2026, schließt OPEN M12). alt: „Eine
  Erweiterung auf Einträge mit `picker_aus` gibt es nur nach dem Wort des Betreibers (OPEN M12).“
- **(c) `auto` bleibt gesperrt.** `--model auto` und `POST /auto` sind nie ein Rückfall (Vertrag `halter`, `POST /auto` trägt ein
  `access_token`).

**Regel „tragfähig“** (Entscheid des Orchestrators, 28.11.2026 und 29.11.2026). Der Dienst prüft die Wege in dieser Reihenfolge und nimmt
den ersten tragfähigen:

1. **(a) ist tragfähig nach einer festen Tabelle je Harness**, nicht nach einer Messung beim Start: `copilot` nein (gemessen 400 mit
   CLI 1.0.88), `pi` ja, `opencode` ja. Erst eine in Abschnitt 8 eingetragene Messung mit Konto und Antwort 200 ändert die Zeile von
   `copilot`. Grund: Der Dienst sieht die Antwort eines Laufs nicht, und ein Wert je Harness ist ohne Zustand prüfbar. Die Zeile `copilot` nein
   beruht auf the test account; beim ersten Test in der Firma mit the test account wird Weg (a) neu gemessen, und trägt er dort, gilt der Satz
   des Betreibers vom 28.11.2026 wörtlich (Entscheid des Orchestrators, 30.11.2026).
2. **(b) ist tragfähig**, wenn die Liste gültig ist und nicht Lage 1 gilt, ein Eintrag `verfuegbar` `ja` hat und mit dem Effort des
   Rückfalls nach Abschnitt 4 wählbar ist (beim Weg `ohne_effort` und `copilot` zählt `medium`, Vertrag 1, Stufe 18) und der Start mit
   ihm Stufe 18 von Vertrag 1 besteht. Der Dienst nimmt den ersten solchen Eintrag in der Reihenfolge der Liste. Trägt die Route ein
   festes Modell, zählt nur dieses.
3. **Sonst endet der Start fail closed** mit `modellwahl.kein_waehlbares_modell` und dem Text „kein waehlbares Modell“. Der Dienst
   schreibt keine Startdatei. Er zeigt den Hinweis der Lage als Grund daneben (etwa `modellwahl.nicht_geprueft`). Grund für den einen
   Code: Der Mensch sieht ein Ende, und der Grund sagt, ob die Liste fehlt oder kein Modell passt; ein zweiter Endcode für „Liste
   noch nicht gemessen“ trüge nichts, was der Hinweis der Lage nicht schon trägt.

**Lage 1 bei `copilot`** (Entscheid des Orchestrators, 29.11.2026). Der Start bleibt fail closed, solange kein Modell wählbar ist. Er
wartet nicht auf eine Messung durch die CLI, denn ohne Startdatei gibt es keinen Lauf, der `GET /models` abriefe. Die erste Messung
ist darum ein eigener Schritt: Der Halter fragt `GET /models` selbst ab, nach der Anmeldung und immer, wenn keine gültige Liste
vorliegt (Bedarf an Vertrag `halter`, Abschnitt 9). Diese Abfrage ist nur lesend und sendet keine Chat-Anfrage (mit Konto am
28.11.2026 gemessen: 0 Einheiten). Ist danach kein Modell wählbar, endet der Start mit „kein waehlbares Modell“.

| Lage | Weg | Hinweis |
|---|---|---|
| 1 nicht geprüft | (a) nach der Tabelle, mit passender Grenze `neutraler_effort`; bei `copilot` Ende `modellwahl.kein_waehlbares_modell` | `modellwahl.nicht_geprueft` |
| 2 keine wählbar | (a) nach der Tabelle; bei `copilot` Ende `modellwahl.kein_waehlbares_modell`, denn (b) hat keinen Eintrag | `modellwahl.keine_waehlbar` |
| 3 Modell nicht wählbar | (a) nach der Tabelle, sonst (b), sonst Ende `modellwahl.kein_waehlbares_modell` | `modellwahl.modell_nicht_waehlbar` |
| 4 Effort nicht wählbar | wie 3 | `modellwahl.effort_nicht_waehlbar` |

alt: In allen vier Lagen „`ohne_effort`, mit passender Grenze `neutraler_effort`“; (a) galt ungemessen, (b) gab es erst nach einer
Messung von (a) mit 400.

**Route, festes Modell und Grenze beim Rückfall (Projektentscheid, 28.11.2026; Lesart bestätigt, Entscheid des Orchestrators, 03.12.2026, schließt OPEN M10).** Die Vorgabe der
Firma hebt der Rückfall nie still aus:

1. **Festes Modell der Route.** Trägt die Route ein `modell` (Vertrag 2), nimmt der Rückfall genau dieses Modell. Ein Start ohne Modell
   oder mit einem anderen endet dort mit `start.modell_route` (Vertrag 1, Stufe 15; gemessen mit der Vorgabe des Pakets, Route
   `copilot` mit festem Modell), und der Modellweg lässt nur das Modell der Route durch.
2. **Grenze.** Passt ein Eintrag der Grenze (Vertrag 2, Block `effort`) zu Harness und Klasse der Route, gleich welches `modell` er
   nennt, gibt der Rückfall den neutralen Effort ausdrücklich weiter (Weg `neutraler_effort`): bei `copilot` `--reasoning-effort none`
   (die CLI sendet dann kein Feld, gemessen am 27.11.2026), bei `pi` `--thinking off`, bei `opencode` keinen Eintrag. Grund: Ohne
   Option sendet die CLI selbst einen Effort (`medium`, Vertrag 1, „Effort immer ausdrücklich“), den die Grenze nicht prüfen könnte.
   Gemessen: Eine Grenze mit `modell` passt zu einem Start ohne Modell nicht (Stufe 18 bestanden); eine Grenze ohne `modell` lehnt ihn
   mit `start.effort_grenze` ab.
3. Der Rückfall durchläuft danach die Prüfung von Vertrag 1 unverändert, auch Stufe 18. Verbietet die Grenze `none` (OPEN 41 von
   Vertrag 1), endet auch der Start des Menschen mit `start.effort_grenze`: Die feste Vorgabe gilt. Der Rückfall übergeht nie die Route,
   das Modell der Route, die Grenze oder die Vorgabe der Firma (`lauf.vorgabe_route_abweichend`).

- Bei `copilot` ist (a) ohne Grenze die Form `weglassen` von Vertrag 1 (gebaut); Stufe 18 prüft sie als `medium`. Nach der
  Tabelle ist (a) bei `copilot` nicht tragfähig. alt: „Ohne Grenze weicht `ohne_effort` bei `copilot` von ‚Effort immer
  ausdrücklich‘ ab; Vertrag 1 übernimmt die Ausnahme mit dem Bau.“
- Ein Start, der schon ohne Modell kommt (`modell` fehlt), wird nicht geprüft (Vertrag 1, Nachtrag zum Start ohne Modell).
- **Hinweis und echtes Modell.** Der Dienst zeigt den Hinweis an der Sitzung und, sobald gemessen, das echte Modell: bei copilot den
  Wert „zuletzt angefragt“ des Halters (Abschnitt 1), bei `pi` und `opencode` das Modell der Route.

### „nicht geprüft“ je Fall

| Fall | Worker | vom Menschen gestartet |
|---|---|---|
| copilot vor der ersten Messung (keine Liste) | Abbruch `lauf.modellwahl_nicht_geprueft` | Ende `modellwahl.kein_waehlbares_modell`, Grund `modellwahl.nicht_geprueft`; die eigene Abfrage des Halters legt die Liste |
| copilot, Liste älter als 24 h | Abbruch `lauf.modellwahl_nicht_geprueft` | wie oben; der Halter fragt neu ab, denn es liegt keine gültige Liste vor |
| copilot, Antwort ungültig (Status, Form) | Abbruch `lauf.modellwahl_nicht_geprueft` | wie oben |
| lokaler Server nicht erreichbar oder Antwort ungültig | Abbruch `lauf.modellwahl_nicht_geprueft` | Rückfall (a), Hinweis; der Harness scheitert dann selbst an der ersten Anfrage |
| Eintrag `nicht_geprueft` (etwa `picker_fehlt`) | Abbruch `lauf.modell_nicht_waehlbar` | copilot: (b), sonst Ende `modellwahl.kein_waehlbares_modell`; `pi`, `opencode`: Rückfall (a); Hinweis `modellwahl.modell_nicht_waehlbar` |
| `efforts: null` und ein Effort außer dem neutralen | Abbruch `lauf.effort_nicht_waehlbar` | copilot: (b), sonst Ende; `pi`, `opencode`: Rückfall (a); Hinweis |

alt: In der Spalte des Menschen überall „Rückfall (a), Hinweis“, bei copilot vor dem ersten Lauf mit „dieser Lauf misst die Liste“.

Grund für den Abbruch bei „nicht geprüft“: Für einen Worker gibt es kein Ausweichen, und ein ungeprüftes Modell kann unverfügbar sein.
Grund für das Ende beim Menschen (copilot): (a) scheitert gemessen mit 400, und ohne gültige Liste hat (b) kein Modell. Ein Start, der
sicher mit 400 scheitert, kostet eine Chat-Anfrage; die eigene Abfrage des Halters misst dieselbe Liste ohne Chat-Anfrage. Bei `pi` und `opencode` misst der
Leser selbst bei jedem Start (Abschnitt 3); (a) bleibt dort tragfähig.

### Nachtrag: Regel „tragfähig“ im Leser (Entscheid des Orchestrators, 01.12.2026)

Herkunft: Fund 3 der Prüfrunde vom 01.12.2026. Die sichtbaren Fälle erwarteten bei `copilot` in Lage 1 und 2 den Rückfall (a), die
Tabelle oben das Ende. Es gilt die Tabelle (fail closed; der Entscheid vom 29.11.2026 zu Lage 1 bleibt bestätigt). Leser und Fälle
folgen ihr:

1. `modellwahl::entscheiden` sagt nur, ob ein Start des Menschen einen Rückfall braucht, und mit welchem Weg, Modell und Hinweis. Ein
   `Entscheid::Rueckfall` ist noch kein Start.
2. `modellwahl::tragfaehig(entscheid, start_modell, liste, harness, route_modell, jetzt_ms)` wendet die Regel an: (a) nach der
   Tabelle (`modellwahl::a_tragfaehig`), nie mit einem Modell, das `auto` als eigenes Glied führt (das des Starts oder das des
   Rückfalls); sonst (b) mit `wahl_der_werkbank` und dem Effort des Rückfalls (`modellwahl::effort_des_rueckfalls`: `ohne_effort`
   bei `copilot` `medium`, bei `pi` und `opencode` keiner; `neutraler_effort` der neutrale Effort), nie in Lage 1; sonst
   `Wahl::Ende` mit dem Hinweis der Lage als Grund.
3. Nicht im Leser: die Prüfung des gewählten Starts nach Stufe 18 von Vertrag 1 und die Regel der offenen lokalen Route (Vertrag
   `dienst`, Nachtrag 30.11.2026, Punkt 5). Beide bleiben beim Dienst; ein Fall der Art `wahl` kennt nur `grenze` als Ja oder Nein.
4. Fälle: In `wahl-mensch-*` endet `copilot` ohne gültige Liste, in Lage 1 und ohne passenden Eintrag mit `ende`
   (`wahl-mensch-keine-liste`, `-keine-waehlbar`, `-route-mit-modell`, `-route-mit-modell-nicht-geprueft`, `-grenze-nicht-geprueft`,
   `-nur-auto`, neu `-zu-alt`, `-route-werkbank-ende`); mit passendem Eintrag nimmt er (b) mit `"wahl": "werkbank"`
   (`wahl-mensch-modell`, `-effort`, `-grenze`, `-grenze-effort`, neu `-werkbank-effort`, `-route-werkbank`). Neu ist auch
   `wahl-mensch-pi-auto`: Weg (a) trägt bei `pi`, aber nicht mit `auto`. alt: „`wahl-mensch-keine-liste`, `-keine-waehlbar`,
   `-modell`, `-route-mit-modell` und die übrigen Fälle von `copilot` beim Menschen erwarten `rueckfall` mit Weg (a).“

## 6. Was der Einstellungs-Teil liest

Die Einstellungen bieten die Wahl per Schalter an. Die Form der Ansicht legt dieser Vertrag nicht fest. Sie liest je Harness und
Anbieter genau eine Liste nach Abschnitt 1 und daraus nur:

- `stand`, `grund` und `gemessen_ms` der Liste: ob es etwas zu wählen gibt und wie alt die Messung ist;
- je Eintrag `modell`, `verfuegbar`, `grund` und `efforts`: wählbar ist ein Eintrag mit `ja`; ein Effort nur aus `efforts` des
  gewählten Modells, dazu der neutrale Effort des Harness;
- `verworfen` und `abgeschnitten`: ob die Liste vollständig ist.

Die Grenze der Admins (Vertrag 2, Block `effort`) bleibt eine eigene Einschränkung. Eine Wahl des Nutzers ist kein Name für die
Liste: Gespeichert wird sie als Vorgabe des Nutzers (Vertrag `regelebenen`), und beim Start prüft Abschnitt 4 sie erneut.

## 7. Fälle

Vier Arten (alt: drei), je Fall `faelle/<name>.json` und `erwartet/<name>.json`:

| Art | Eingabe | Erwartet | Fälle |
|---|---|---|---|
| `messung` | copilot: `antwort` mit `status`, `form` und `modelle` wie in der Zeile des Halters; lokal: `v1_models` (die letzte Antwort auf `GET <ziel>/models`) und `api_tags` mit `status` und `koerper` | `liste` | `messung-*` (21; alt: 15) |
| `liste` | `liste` | `gueltig`, sonst `code` `modellwahl.liste_ungueltig` | `liste-*` (18) |
| `wahl` | `liste` (oder `null`), `jetzt_ms`, `start` mit `harness`, `modell`, `effort` (weitergegeben), `worker`, `arbeitsordner`, `route_modell` (Modell der Route oder `null`), `grenze` (ein Eintrag der Grenze passt zu Harness und Klasse) | `start`, `abbruch` mit `exit` und `code`, `rueckfall` mit `weg` (`ohne_effort`, `neutraler_effort`), `modell`, `hinweis` und nach Weg (b) `wahl` `werkbank`, oder `ende` mit `code` `modellwahl.kein_waehlbares_modell` und `grund` (der Hinweis der Lage); alt: ohne `ende` und ohne `wahl` | `wahl-*` (51; alt: 46, davor 41) |
| `werkbankwahl` | `liste` (oder `null`), `jetzt_ms`, `harness`, `route_modell` (oder `null`), `effort` (der Effort des Rückfalls) | `ergebnis` `modell` mit `modell`, oder `ergebnis` `kein_waehlbares_modell` mit `code` `modellwahl.kein_waehlbares_modell` | `werkbankwahl-*` (10) |

Dazu `glieder.json` mit den Namen der Regel „`auto` als eigenes Glied“ (Abschnitt 4, Nachtrag 2): `gesperrt` (17) und `frei` (9).

Eine fünfte Art, `paar` (18 Fälle), steht in eigenen Ordnern (Abschnitt 10.7, Nachtrag A199). `pruefen.py` prüft dazu
`faehigkeiten.json` und meldet einen Fall der Art `paar` außerhalb von `faelle-paar/` und jeden anderen Fall darin als Fehler.

Vier weitere Arten, `freigabe`, `wegfall`, `wiederkehr` und `erkennung` (36 Fälle; alt: 33), stehen in `faelle-freigabe/` und
`erwartet-freigabe/` (Abschnitt 12.5, Nachtrag A196). `pruefen.py` meldet ebenso einen solchen Fall außerhalb dieser Ordner, jeden
anderen Fall darin und jeden fehlenden Pflichtfall als Fehler. So bleiben die 100 Fälle der übrigen Arten, wie ihre Leser sie zählen.

Die Zeitpunkte sind neutrale Zahlen (`1000000000`), keine Daten. Prüfweg wie bei den anderen Verträgen (`rust/gates.sh vertraege`):

```sh
python3 -I rust/spec/modellwahl/bau-faelle.py            # Fälle neu erzeugen
<python mit jsonschema> -I rust/spec/modellwahl/pruefen.py  # Exit 0 bei 0 Fehlern; ohne jsonschema Exit 2 (--ohne-schema)
```

## 8. Messungen (28.11.2026, ohne Konto, ohne Schlüssel)

Alle Messungen liefen auf dem Entwicklungsrechner (macOS) mit eigenem, leerem `HOME` und eigener Konfiguration in der Form von
„Lauf starten“; die Basis-URL der Anbieter-Datei zeigte auf einen geschlossenen Port. Kein Anbieter wurde erreicht, kein Modell
geladen. Die Fassungen sind neuer als die des Pakets (pi 1.6.1, opencode 1.19.5); die Messungen sind darum dort zu wiederholen
(OPEN M6).

| Harness, Fassung | Befehl | Ausgabe (gekürzt) | Laufzeit |
|---|---|---|---|
| pi 1.7.0 | `pi --list-models`, leeres `HOME` | „No models available“, rc 0 | 0,18 s |
| pi 1.7.0 | `pi --list-models`, Anbieter-Datei wie „Lauf starten“ (ein Modell, ohne `reasoning`) | eine Zeile `wb-lokal qwen3:8b … thinking no`, rc 0 | 0,19 s |
| pi 1.7.0 | `pi --mode rpc --provider wb-lokal --model qwen3:8b`, Befehle `get_available_models` und `get_available_thinking_levels` | `"reasoning": false`; Stufen `["off"]` | unter 0,1 s ohne die 3 s Wartezeit des Skripts |
| pi 1.7.0 | wie oben, Modell mit `"reasoning": true` | Stufen `["off", "minimal", "low", "medium", "high"]` | wie oben |
| pi 1.7.0 | wie oben, `thinkingLevelMap` mit `minimal: null` | Stufen `["off", "low", "medium", "high"]` | wie oben |
| opencode 2.3.2 | `opencode models --standalone`, leeres `HOME`, Umgebung wie der Einschluss | 12 Modelle `opencode/*`, rc 0 | 1,91 s |
| opencode 2.3.2 | dasselbe mit der Konfigurationsdatei von „Lauf starten“ | dieselben 12 und `wb-lokal/qwen3:8b` | 0,86 bis 1,46 s |
| opencode 2.3.2 | `opencode api --standalone model.list` | je Modell `variants`; `wb-lokal/qwen3:8b`: `low`, `medium`, `high` (mit und ohne `reasoning`) | 2,41 s |
| Ollama 0.40.13 | `GET /v1/models`, `GET /api/tags` am lokalen Server | 21 Namen; `capabilities` je Name, etwa `["embedding"]` oder `["completion", "tools", "thinking"]` | 0,017 s und 0,018 s |
| lokaler Weiterleiter | `GET /v1/models`, `GET /api/tags` am Port 11434 | dieselben 21 Namen, je mit `capabilities` | 0,43 s und 0,040 s |

Copilot wurde nicht gestartet. Die Werte des Beispiels in Abschnitt 1 stammen aus einer Messung mit Konto über den Halter (CLI 1.0.88,
Konto Free): 46 Modelle, 7 mit `policy.state` `enabled`, alle 7 mit `model_picker_enabled` `false`; die CLI fiel auf `gpt-4o-mini`
zurück, das nicht freigegeben war, und bekam 400 `invalid_reasoning_effort`.

Folgen der Messung:

- **pi kennt heute nur `off`.** Die Anbieter-Datei von „Lauf starten“ nennt das Modell ohne `"reasoning": true`
  (`rust/crates/lauf/src/harness.rs`, `pi_anbieter`). pi bietet dann nur `off` an und senkt nach seiner Dokumentation jede andere
  Stufe auf eine unterstützte ab. Ein `--thinking low` hat damit heute keine Wirkung (hergeleitet aus der Dokumentation von pi, nicht
  an einer Anfrage gemessen). Bedarf an Vertrag 1 (Abschnitt 9).
- **opencode bietet Cloud-Modelle ohne Schlüssel an.** Die Liste von opencode nennt auch mit leerem `HOME` zwölf Modelle des
  Anbieters `opencode`. Der Einschluss sperrt deren Ziel (Vertrag 1, E5); diese Liste übernimmt sie nie.

## 9. Bedarf an andere Verträge

| Vertrag | Bedarf |
|---|---|
| `start` (Vertrag 1) | Schritt 4b, die Codes, `worker_ohne_modell` und die Option `--worker` stehen dort. Startform `pi`: `"reasoning": true`, wenn die Liste für das Modell `thinking` meldet (Abschnitt 3). Gebaut: `--worker`, Schritt 4b und `reasoning` beim Worker; Gebaut im Dienst: `worker_ohne_modell` (Vertrag `dienst`, DI-L1 Punkt 2). alt: „nicht gebaut: `worker_ohne_modell` (Dienst).“ |
| `halter` | gebaut: `GET /models` des Ziels `copilot` immer messen, nicht nur hinter `erststart_antwortform`; die Liste und „zuletzt angefragt“ nach Abschnitt 1 dauerhaft ablegen (Vertrag `halter`, Abschnitt 4, Punkt „Modellliste ablegen“). Gebaut: nach einer Anmeldung und ohne gültige Liste `GET /models` selbst abfragen, mit Begrenzung (Vertrag `halter`, Abschnitt 4, Punkt „Eigene Abfrage“; Entscheid des Orchestrators, 29.11.2026). Gebaut: je Ziel eine Liste und „zuletzt angefragt“, jedes Ziel selbst abgefragt, je Ziel mit eigenem Plan; Namensregel für den Namen des Ziels (Abschnitt 1, „Ort“; Entscheid des Orchestrators, 29.11.2026). |
| `dienst` | `--worker` setzen; Rückfall vor dem Schreiben der Startdatei entscheiden; Hinweis und „zuletzt angefragt“ in der Sitzungsliste; Frist und Antwort an den Orchestrator (Vertrag 1). Gebaut (Vertrag `dienst`, Nachtrag „Modellwahl beim Start“, Punkte 1 bis 3; `rust/crates/dienst/src/sitzung.rs`, `anfordern.rs`, `rueckfall.rs`): `--worker` setzen, der Rückfall vor dem Schreiben der Startdatei, der Hinweis im Feld `modellwahl` der Sitzungsliste, Frist und Antwort an den Orchestrator. Nicht gebaut: „zuletzt angefragt“ in der Sitzungsliste. alt: „Nicht gebaut.“ Der Leser bietet dafür `modellwahl::liste_fuer(harness, route, heim, uid, schluessel, jetzt_ms)` (alt: ohne `schluessel`) (bei `copilot` die Liste des Ziels der Route, Abschnitt 1, „Ort“), `modellwahl::lage(liste, harness, modell, effort, jetzt_ms)` und `modellwahl::entscheiden(lage, worker, modell, route_modell, grenze)` mit `Entscheid::Rueckfall { weg, modell, hinweis }`. |
| `einstellungen` | keiner; die Grenze bleibt, wie sie ist. |
| `regelebenen` (Abschnitt 13, Nachtrag A196) | der Schlüssel `modellfreigabe` und die Funktion `modellfreigabe::wirksam`. Gebaut (Vertrag `regelebenen`, Abschnitt 15.25). |
| `dienst` und `start` (Abschnitt 13.1) | vor `lage`, dem Rückfall und Schritt 4b die Liste mit `freigabe::nur_freigegebene` und der Freigabe der Person aus `regelebenen::modellfreigabe::wirksam` bilden; ohne gültige Freigabe nichts freigeben. Nicht gebaut (OPEN M22). |
| `halter` (Abschnitt 13.3) | messen beim Start, täglich nach `erkennung::faellig` und auf „Jetzt prüfen“; nach jeder Messung `erkennung::entfallen` gegen die Liste davor. Nicht gebaut (OPEN M23). |
| Konsole der Admins (Abschnitt 13.4) | den Hinweis `modellwahl.modell_entfallen` im Block des Anbieters zeigen und den Knopf „Jetzt prüfen“. Nicht gebaut (OPEN M23). |
| `regelebenen` (Abschnitt 10.2) | Katalogschlüssel `modellpaare`: Bereich `admin`, Ebenen `firma`, `gruppe`, `nutzer`, Kombination `schnitt` wie `modellklassen`, Liste von Einträgen genau `{"anbieter", "arbeitet", "beraet"}`, kein Eintrag doppelt, Vorgabe `[]`. Nicht gebaut. |
| `start` (Vertrag 1, Abschnitt 10.4) | das optionale Feld `berater`, die Stufe der Regel 10.3 vor Stufe 16a, die Codes `modellwahl.paar_ungueltig` und `modellwahl.paar_nicht_erlaubt`, zwei Empfänger in Stufe 16a, die Übergabe an `claude`. Nicht gebaut. |
| `datentor` (Abschnitt 10.5) | keiner über den Nachtrag A199 (Empfängerliste) hinaus. |
| `modellweg`, Protokollzeile (Abschnitt 10.6) | keiner in diesem Nachtrag; Vermerk an A85 (OPEN M20). |
| `halter` (Lage 1, Abschnitt 5) | eigene Abfrage `GET /models` des Ziels `copilot`, nur lesend und ohne Chat-Anfrage. Auslöser: nach der Anmeldung und immer, wenn keine gültige Liste vorliegt (keine, ungültig, `nicht_geprueft`, älter als die Höchstdauer). Das Ergebnis legt er wie jede Messung nach Abschnitt 1 ab. Ob der Dienst die Abfrage vor einem Start anstößt und wie lange er darauf wartet, legt Vertrag `halter` fest; auf eine Messung durch die CLI wartet kein Start. |
| `dienst` (Rückfall beim Menschen, Abschnitt 5) | die Regel „tragfähig“: Tabelle für (a), Prüfung für (b), sonst Ende `modellwahl.kein_waehlbares_modell` mit dem Text „kein waehlbares Modell“, ohne Startdatei und mit dem Hinweis der Lage als Grund. Bei (b) die Startdatei mit dem gewählten Modell und dem Hinweis „Wahl der Werkbank“. Gebaut im Dienst (Vertrag `dienst`, Nachtrag „Modellwahl beim Start“, Punkt 3a; `rueckfall.rs`, `a_tragfaehig` und `werkbank_wahl`). Der Leser bietet die Regel als `modellwahl::tragfaehig(entscheid, start_modell, liste, harness, route_modell, jetzt_ms)` mit `Wahl::Rueckfall { weg, modell, hinweis, werkbank }` oder `Wahl::Ende { grund }`; die Fälle `wahl-*` rechnen sie nach (Abschnitt 5, Nachtrag „Regel tragfähig im Leser“). Der Dienst hat eine eigene Umsetzung (`a_tragfaehig`, `werkbank_wahl`) und kann den Leser übernehmen; die Prüfung nach Stufe 18 und die Regel der offenen lokalen Route bleiben beim Dienst. alt: „Der Leser `modellwahl::entscheiden` und die Fälle `wahl-*` kennen heute nur den Rückfall (a) in allen vier Lagen (OPEN M13).“ |

## 10. Nachtrag A199: Fähigkeiten je Harness und Berater je Worker (Entscheid des Orchestrators, 04.12.2026)

Herkunft: A199 der Anforderungsliste. Ein günstiges Modell arbeitet, ein stärkeres berät (Advisor). Dieser Nachtrag legt fest:
die feste Tabelle der Fähigkeiten je Harness, die Paare je Anbieter, die Regel für ein Paar, das Feld `berater` am Start und die
Frage an das Datentor. Gebaut ist nichts davon; `pruefen.py` rechnet die Fälle mit einer eigenen Umsetzung nach.

### 10.1 Fähigkeiten je Harness: `faehigkeiten.json`

Die Tabelle ist eine feste Datei mit Fassung. Sie kommt nie aus dem Netz und wird nie beim Start gemessen. Eine neue Fassung
entsteht nur mit einer neuen Messung der Dokumentation oder des Harness, eingetragen in `bau-faelle.py` (`FAEHIGKEITEN`).

| Schlüssel | Typ | Bedeutung |
|---|---|---|
| `fassung` | `1` | Fassung der Form |
| `stand` | Text | Tag der Messung, aus der die Werte stammen |
| `harnesses` | Objekt, Schlüssel ein Harness | je Harness genau `version` (die gemessene Fassung) und die fünf Spalten unten |
| `raenge` | Objekt, Schlüssel ein Modellname | Rang je Modell als Ganzzahl ab 1; höher heißt stärker (Abschnitt 10.3) |

Die fünf Spalten: `advisor` (ein beratendes Modell), `subagent_modell` (ein eigenes Modell je Subagent), `effort`, `schnell` (ein
schneller Modus) und `json_tokens` (nicht interaktive Ausgabe als JSON mit Tokenzahlen). Jede Spalte ist ein Objekt mit genau:

- `verfuegbar`: `ja`, `nein` oder `nicht_belegt`. **Nur `ja` ist wählbar.** `nein` heißt: Die Quelle sagt, dass es fehlt.
  `nicht_belegt` heißt: Die Quelle nennt es nicht; es ist nicht widerlegt. Beides zählt gleich (fail closed).
- `weg`: Option, Einstellung oder Feld, über das der Harness es nimmt; Text genau bei `ja`, sonst `null`.
- `bedingung`: `null` oder ein Objekt mit einem oder mehreren dieser Schlüssel: `anbieter` (nur diese Anbieter der Route),
  `modelle` (nur diese Modelle), `experimentell` (`true`: der Harness nennt es experimentell).

Stand 04.12.2026 (Quelle: Dokumentation der Harnesses, gelesen am 04.12.2026; die Datei trägt die Werte):

| Harness, Fassung | `advisor` | `subagent_modell` | `effort` | `schnell` | `json_tokens` |
|---|---|---|---|---|---|
| `claude` 2.1.337 | `ja`, `--advisor <modell>`, Einstellung `advisorModel`; nur Anbieter `anthropic`, `anthropic-aws`, `anthropic-google`; experimentell | `ja` | `ja`, `--effort` | `ja`, nur `claude-fable-5-2`, `claude-opus-5-5`, `claude-opus-5` | `ja`, `-p --output-format json` |
| `codex` 0.174.0 | `nicht_belegt` | `ja` | `ja` | `ja` | `ja`, `exec --json` |
| `copilot` 1.0.120 | `nicht_belegt` | `ja` | `ja`, `--reasoning-effort` | `nicht_belegt` | `ja`, `--usage-output-file` |
| `opencode` 2.3.2 | `nicht_belegt` | `ja` | `ja`, Variante des Modells | `nicht_belegt` | `nicht_belegt` (Ausgabe ja, Tokenfelder nicht belegt) |
| `pi` 1.8.0 | `nicht_belegt` | `nein` | `ja`, `--thinking` | `nicht_belegt` | `ja`, `--mode json` |

Die Anbieter der Route von `claude`: `anthropic` (Anthropic API), `anthropic-aws` (Claude Platform on AWS), `anthropic-google`
(Google Cloud, von Anthropic betrieben). Ohne Advisor nach der Quelle: Bedrock, Google Cloud Agent Platform, Microsoft Foundry; sie
heißen hier `bedrock`, `google-agent-platform` und `foundry`. OpenRouter ist kein Harness, sondern ein Anbieter; seine Werte stehen
nicht in der Tabelle. Vertrag 2 nennt keinen Anbieter an der Route von `claude` (Abschnitt 4: Anbieter nur `copilot` und
`wb-lokal`). `start` leitet ihn aus dem gebundenen Ziel der Route ab (M18; alt: „woher der Anbieter kommt, ist OPEN M18“).

### 10.2 Paare je Anbieter

Ein Paar ist `{"anbieter", "arbeitet", "beraet"}`: Anbieter der Route nach der Form von `anbieter` (Abschnitt 1), `arbeitet` und
`beraet` je ein Modellname nach der Namensregel. Die Paare stellt der Admin, nie der Worker und nie die Liste der Messung. Quelle ist
der Katalogschlüssel `modellpaare` von Vertrag `regelebenen`, Bereich `admin`, Kombination `schnitt` wie `modellklassen`: Nur die
Ebene `firma` nimmt Paare auf; eine Gruppe oder Person nimmt nur Paare weg. Vorgabe ohne Eintrag: `[]`, also kein Berater (fail
closed). Ist der Wert nicht lesbar (`ebenen.wert_ungueltig`), gilt kein Paar. Der Vorschlag für die Zeile des Katalogs geht an
Vertrag `regelebenen` (Abschnitt 9 unten).

### 10.3 Regel für ein Paar

Ein Start mit Harness `h`, Anbieter `a` der Route, Modell `m` und Berater `b` (nicht `null`) prüft in dieser Reihenfolge; die erste
Verletzung entscheidet:

1. `b` führt `auto` als eigenes Glied (Abschnitt 4): `modellwahl.paar_ungueltig`, Grund `auto`.
2. `h` hat keine Zeile, oder `advisor` von `h` ist nicht `ja`: `modellwahl.paar_ungueltig`, Grund `advisor_nicht_ja`.
3. Die Bedingung von `advisor` nennt Anbieter, und `a` ist keiner davon: `modellwahl.paar_ungueltig`, Grund
   `anbieter_ohne_advisor`.
4. `m` oder `b` hat keinen Rang in `raenge`: `modellwahl.paar_ungueltig`, Grund `rang_unbekannt`. Der Vergleich ist Byte für
   Byte (Abschnitt 2); ein Kurzname wie `opus` hat keinen Rang.
5. Der Rang von `b` ist kleiner als der Rang von `m`: `modellwahl.paar_ungueltig`, Grund `berater_niedriger`. Gleicher Rang ist
   erlaubt.
6. Die Paare des Admins sind nicht lesbar: `modellwahl.paar_nicht_erlaubt`, Grund `paare_nicht_lesbar`.
7. Das Paar `{a, m, b}` steht nicht in den wirksamen Paaren: `modellwahl.paar_nicht_erlaubt`, Grund `paar_fehlt`.
8. Sonst besteht das Paar. Die Frage an das Tor trägt beide Empfänger (Abschnitt 10.5).

Zwei Codes, damit die Meldung sagt, wer handeln muss: `paar_ungueltig` heißt, der Harness oder die Route trägt das Paar nicht;
`paar_nicht_erlaubt` heißt, der Admin hat es nicht erlaubt. Die Regel lässt ein Paar nie still fallen: Ein Start mit Berater, der
eine Regel verletzt, startet nicht, auch nicht ohne Berater. Wählbar nach Abschnitt 4 muss daneben jedes Modell sein, für das es
eine Liste gibt; für `claude` gibt es keine.

**Ränge** (Projektentscheid, 04.12.2026): `claude-haiku-5-5` 1; `claude-sonnet-5`, `claude-sonnet-5-5` 2; `claude-opus-4-7`,
`claude-opus-5`, `claude-opus-5-5` 3; `claude-fable-5-2` 4. Belegt ist nach der Quelle nur die Zeile mit `claude-haiku-5-5` als
arbeitendem Modell (Berater Fable, Opus ab 4.7, Sonnet ab 5 oder Haiku 5.5). Die übrige Ordnung folgt der Familie und ist
hergeleitet (OPEN M19).

### 10.4 Wahl je Worker: Feld `berater` am Start

Der Start bekommt ein optionales Feld `berater`: ein Modellname oder `null`. Fehlt es oder ist es `null`, ist alles wie bisher: ein
Empfänger, keine Paarprüfung. Der Effort des Workers bleibt das Feld `effort` des Starts; einen eigenen Effort des Beraters gibt es
nicht, denn keine Quelle belegt ihn. Ein Paar, das die Regel 10.3 verletzt, sperrt den Start mit dem Code der Regel. Wo die Prüfung
in „Lauf starten“ steht und wie der Lauf den Berater an `claude` gibt (`--advisor` oder Einstellung `advisorModel`), legt Vertrag 1
fest (Abschnitt 9 unten).

### 10.5 Datentor: zwei Empfänger

Ein Start mit Berater fragt das Tor mit der Liste der Empfänger (Vertrag `datentor`, Nachtrag A199, Empfängerliste): das arbeitende
Modell mit `rolle: "arbeitet"`, der Berater mit `rolle: "beraet"`, beide mit dem Anbieter der Route. Das Tor erlaubt nur, wenn die
Klasse in der Auswahl jedes Empfängers liegt. Hat der Berater die Klasse des Kunden nicht, endet der Start mit
`start.kunde_route_gesperrt` und dem Grund `klasse-nicht-fuer-modell` (Stufe 16a von Vertrag 1). Ohne Berater fragt der Start wie
bisher mit einem Empfänger.

### 10.6 Kosten

Die Tokens des Beraters zählen zum Lauf und gehören in die Protokollzeile. Dieser Nachtrag ändert weder Vertrag `modellweg` noch
die Protokollzeile; es bleibt ein Vermerk an A85 (OPEN M20).

### 10.7 Fälle der Art `paar`

Die Fälle stehen in eigenen Ordnern `faelle-paar/` und `erwartet-paar/`, damit die 100 Fälle der übrigen Arten für ihre Leser gleich
bleiben. Eingabe: `art` `paar`, `harness`, `anbieter`, `modell`, `berater` (fehlt, `null` oder ein Name), `modellpaare` (die wirksame
Liste oder `{"code": "ebenen.wert_ungueltig"}`), `kunde` (`null` oder `{"klasse"}`) und `modellklassen` (die wirksamen Einträge).
Erwartet: `{"ergebnis": "start", "empfaenger": [...]}` oder `{"ergebnis": "gesperrt", "code", "grund"}`. Die Frage an das Tor
rechnet `pruefen.py` hier nur über die Einträge auf einer Cloud-Route nach (Eintrag des Modells vor dem Eintrag des Anbieters); die
volle Regel steht in Vertrag `datentor`.

| Fall | Ergebnis |
|---|---|
| `paar-erlaubt` | Haiku arbeitet, Opus berät, Paar erlaubt: Start mit zwei Empfängern |
| `paar-advisor-nicht-belegt` | `copilot`: `paar_ungueltig`, `advisor_nicht_ja` |
| `paar-advisor-bedrock` | `claude` über `bedrock`: `paar_ungueltig`, `anbieter_ohne_advisor` |
| `paar-berater-niedriger` | Opus arbeitet, Haiku berät: `paar_ungueltig`, `berater_niedriger` |
| `paar-nicht-erlaubt` | Haiku mit Fable, nicht in den Paaren: `paar_nicht_erlaubt`, `paar_fehlt` |
| `paar-berater-ohne-klasse` | Kunde, nur Haiku hat die Klasse: `start.kunde_route_gesperrt`, `klasse-nicht-fuer-modell` |
| `paar-ohne-berater` | `berater: null`, keine Paare: Start mit einem Empfänger, wie bisher |
| Gegenfälle | `paar-ohne-feld`, `paar-ohne-berater-mit-kunde`, `paar-beide-mit-klasse`, `paar-rang-gleich`, `paar-rang-familie` (Start); `paar-rang-unbekannt`, `paar-nicht-erlaubt-andere-richtung`, `paar-paare-nicht-lesbar`, `paar-pi-subagent-nein`, `paar-harness-unbekannt`, `paar-berater-auto` (gesperrt) |

Gegenprobe (gemessen, 04.12.2026): Schaltet man je eine Regel ab, werden Fälle rot: `advisor` von `claude` nicht `ja` 11, `bedrock`
zugelassen 1, Haiku mit Rang 3 1, `advisor` von `copilot` `ja` 1, jedes Paar erlaubt 2, keine Frage an das Tor 1.

## 11. Nachtrag A159: Merkmal „attestiert“ je Endpunkt und Ziel der Einbettung (Vormerkung nach dem Pilot)

Herkunft: A159 der Anforderungsliste (der Nutzer, 16.11.2026; `privatemode.md` der Recherche). Wortlaut: „Ein Endpunkt trägt in der
Registry das Merkmal attestiert (etwa privatemode.ai); einbindbar, aber verzichtbar; die Einbettung bleibt in der Vorgabe lokal.“
Gebaut ist der Leser im Crate `modellwahl` (`modellwahl::endpunkt`, Tests `src/tests_endpunkt.rs`). Die Liste der Fassung 1
(Abschnitt 1) bleibt unverändert.

### 11.1 Wo das Merkmal steht, und warum hier

Die Endpunkte trägt die Registry des Gateways (Vertrag 7, Abschnitt 3, Liste `anbieter[]`). Dort steht das Feld, denn ob ein
Endpunkt attestiert ist, ist eine Angabe des Admins zum Endpunkt und keine Messung. Die erkannte Liste dieses Vertrags ist gemessen
und hätte dafür keinen Platz. Den Leser und die Regeln legt dieser Vertrag fest, weil er schon je Anbieter die Wahl für die
Einstellungen liefert (Abschnitt 6) und dieselbe Kennung `anbieter` nutzt. Vertrag 7 führt das Feld mit derselben Form (Abschnitt 3:
das einzige freie Feld der Registry; ein anderer Typ als ein Wahrheitswert ist `reg.typ_falsch`, `true` bei `lokal` ist
`reg.attestiert_lokal`). Dort macht ein ungültiges Feld die ganze Registry ungültig, hier nur den einen Eintrag (Abschnitt 11.2).
alt (bis 17.12.2026): „Vertrag 7 bekommt das Feld mit derselben Form; bis dahin ist es dort ein unbekanntes Feld (Abschnitt 11.6).“

### 11.2 Form

- Ein Eintrag von `anbieter[]` darf das Feld `attestiert` tragen, einen Wahrheitswert. **Vorgabe: fehlt, also `false` (nicht
  attestiert).**
- `attestiert: true` gilt nur bei `art: "cloud"`. Bei `art: "lokal"` ist der Eintrag ungültig (fail closed): Ein lokaler Server ist
  kein fremder Dienst, und das Merkmal würde dort nur täuschen.
- Ein anderer Wert als ein Wahrheitswert, auch `null`, macht den Eintrag ungültig. Der Leser zeigt einen ungültigen Eintrag nicht
  und bietet ihn nicht zur Wahl an.
- Das Merkmal ist eine Angabe des Admins. Die Werkbank prüft in dieser Fassung keine Attestierung selbst (`privatemode.md`,
  Abschnitt 3: der Bereitschaftspunkt des Proxys sagt nichts darüber). Die Anzeige sagt das.
- Leser: `endpunkt(&Wert) -> Option<Endpunkt>` mit `anbieter` (aus `schluessel`), `standort` (`Lokal` oder `Cloud`) und
  `attestiert`. Er liest nur diese drei Felder; die geschlossene Form des ganzen Eintrags prüft Vertrag 7.
- Die Anzeige liest die Registry erst, nachdem sie die Prüfung von Vertrag 7 bestanden hat (Nachtrag 16.12.2026). Grund: Hier fällt
  nur der eine ungültige Eintrag weg; in Vertrag 7 macht ein ungültiger Eintrag die ganze Registry ungültig. Ohne diese Reihenfolge
  zeigte die Anzeige Endpunkte, die das Gateway ablehnt. Beides ist fail closed.

### 11.3 Anzeige

Je Endpunkt zeigt die Wahl ein Wort und einen Satz, was der Endpunkt nicht schützt (`Endpunkt::merkmal`, `Endpunkt::grenze`):

| Standort, Merkmal | Wort | Satz |
|---|---|---|
| cloud, attestiert | `attestiert` | „Cloud, attestiert laut Admin: Anfrage und Antwort sind für den Betreiber des Dienstes verschlüsselt. Sichtbar bleiben ihm Metadaten wie Modell, Zeit, Menge und Adresse. Die Werkbank prüft die Attestierung nicht selbst.“ |
| cloud | `nicht attestiert` | „Cloud: Der Anbieter sieht Anfrage und Antwort.“ |
| lokal | `lokal` | „Lokal: Anfrage und Antwort bleiben beim eigenen Server.“ |

### 11.4 Keine Wirkung auf die Klassen

Das Merkmal ändert keine Klasse. Das Datentor liest es nicht. Es ist Anzeige und Auswahlhilfe.
Der Vorschlag „bis ein Admin es ausdrücklich zur Klassenregel macht“ entfällt: Diese Regel gibt es schon. Der Admin gibt je Anbieter
und je Modell Klassen frei (Vertrag 3, Nachtrag A194, Katalogschlüssel `modellklassen`). Ein attestierter Endpunkt ist der
naheliegende Fall für eine solche Freigabe; eine zweite Regel „attestiert hebt die Klasse“ würde dieselbe Entscheidung an zwei
Stellen treffen und könnte die sichere Vorgabe ohne Eintrag lockern. Darum bleibt die Vorgabe auch für einen attestierten
Endpunkt: ohne Eintrag keine Kundendaten an die Cloud.

### 11.5 Ziel der Einbettung

- **Einstellung:** Katalogschlüssel `einbettung.anbieter` von `regelebenen`, Bereich `admin`, nur Ebene `firma` (Feldart
  `nur_firma`), Wert eine Kennung `^[a-z0-9][a-z0-9._-]{0,63}$` oder `null`. **Vorgabe: `null`, also lokal.**
- **Regel** (`einbettung(admin, endpunkte)`): `null` ergibt lokal. Eine Kennung, die byte-genau ein gültiger Endpunkt der Registry
  ist, ergibt diesen Endpunkt, attestiert oder nicht. Jede andere Kennung ergibt lokal und den Hinweis
  `modellwahl.einbettung_unbekannt`. Grund: Lokal ist die sichere Seite; die Daten bleiben im Haus, und ohne lokale Einbettung
  antwortet die Suche lexikalisch wie heute (Vertrag 4).
- **Datentor:** Jede Einheit, die zur Einbettung an einen Endpunkt geht, ist eine Ausgabe an diesen Anbieter. Sie braucht `darf`
  mit diesem Anbieter als Empfänger (Vertrag 3, Nachtrag A194). Eine gesperrte Einheit wird dort nicht eingebettet. Die Wahl des
  Ziels ersetzt das Tor nicht.
- **Verzichtbar:** Keine Funktion setzt einen attestierten Dienst voraus. Ein Wechsel des Ziels heißt neu einbetten, weil die
  Modelle verschiedene Dimensionen haben (`privatemode.md`, Abschnitt 3).

### 11.6 Fälle der Abnahme und Offen

| Test | Ausgangslage | Erwartet |
|---|---|---|
| `a159_abnahme_merkmal_und_einbettung` | Registry mit einem attestierten, einem normalen Cloud- und einem lokalen Endpunkt | Wort und Satz je Endpunkt; ohne Einstellung Ziel lokal; mit Einstellung der genannte Endpunkt |
| `einbettung_unbekannt_bleibt_lokal` | Kennung ohne Endpunkt, andere Schreibweise, Leerraum, leer, leere Registry | lokal mit Hinweis |
| `endpunkt_liest_fail_closed` | fehlendes Merkmal, `false`, falsche Typen, `true` bei `lokal`, falscher Schlüssel oder Art | nicht attestiert als Vorgabe; jeder Fehler ergibt keinen Endpunkt |

Offen:

- Erledigt (17.12.2026): Vertrag 7 (Gateway, Abschnitt 3) führt das Feld `attestiert` in der Form der Registry; die Fälle stehen
  dort in Abschnitt 10. alt: „Vertrag 7 (Gateway, Abschnitt 3) nimmt das Feld `attestiert` in die Form der Registry auf; heute ist
  es dort ein unbekanntes Feld.“
- Katalogschlüssel `einbettung.anbieter` in `regelebenen` mit einer Feldart für eine Kennung oder `null`; der Katalog hat heute keine.
- Die Einbettung selbst (Such-Prozess, Vertrag 4) fragt `einbettung` und das Datentor je Einheit.
- Ein Nachweis der Attestierung durch die Werkbank, bevor die Anzeige „attestiert“ ohne „laut Admin“ zeigen darf.

## 12. Nachtrag A29 und A87: Wahl des Modells in einer Stufe (Entscheid des Orchestrators, 17.12.2026)

Herkunft: A29 („Zonen, Stufen und die Modelle je Stufe sind reine Einstellung der Firma. Das Produkt enthält keinen festen Stufen-
oder Modellnamen.“) und A87 („Der Preis wählt nur innerhalb der Stufe, nie eine Stufe tiefer; ein kostenfreies Modell derselben Stufe
geht vor. Option ‚Modellwahl nach Preis‘, Vorgabe ‚aus‘.“). Die Stufen, ihre Reihenfolge und ihre Paare aus Route und Modell stehen
in der Firmenvorgabe: Schlüssel `modellwahl.stufen` und `modellwahl.nach_preis` (`rust/spec/regelebenen/README.md`, Abschnitt 15.22).
Im Programm steht kein Stufenname und kein Modellname.

### 12.1 Die Funktion

`modellwahl::stufe::waehlen(stufe, stufen, nach_preis, preise, waehlbar)` ist eine reine Funktion. Sie liest keine Datei, fragt kein
Netz und kennt keine Uhr. Eingaben:

- `stufe`: der Name der Stufe, wie ihn der Aufrufer nennt (byte-genau verglichen).
- `stufen`: die Stufen in der Reihenfolge der Firma. Eine Stufe trägt `name` und die Paare `(route, modell)` in der Reihenfolge der
  Liste; das erste Paar ist die erste Wahl.
- `nach_preis`: der Schalter `modellwahl.nach_preis`.
- `preise`: der Preis eines Paares, `None` ohne Preis. Ein Preis hat `ein` und `aus` (Ganzzahlen von 0, je Token in der Einheit von
  `kosten.preise`).
- `waehlbar`: ob ein Paar startbar ist. Die Regel „wählbar“ (Abschnitt 4) gehört dazu; der Aufrufer legt fest, was er zusätzlich
  verlangt (Punkt 12.3).

Ausgabe: ein Paar `(route, modell)` aus der Stufe, oder ein Fehler.

### 12.2 Regel

1. **Unbekannte Stufe.** Hat keine Stufe den Namen: Fehler `modellwahl.stufe_unbekannt`.
2. **Die Stufe ist die Grenze.** Nur die Paare der genannten Stufe zählen. Kein Paar einer anderen, auch keiner tieferen Stufe wird
   gelesen, bepreist oder auf „wählbar“ gefragt.
3. **Leere Stufe.** Hat die Stufe kein wählbares Paar: Fehler `modellwahl.stufe_leer`. Die Funktion steigt nie in eine andere Stufe ab.
4. **`nach_preis` aus (Vorgabe).** Das erste wählbare Paar der Liste.
5. **`nach_preis` an.** Zuerst ein kostenfreies Paar (`ein` 0 und `aus` 0), das erste in der Reihenfolge der Liste; gibt es keins, das
   Paar mit der kleinsten Summe `ein` + `aus`; bei gleicher Summe das frühere Paar der Liste. Ein Paar ohne Preis kommt nach allen
   Paaren mit Preis und gilt nie als kostenfrei; gibt es nur Paare ohne Preis, gilt das erste wählbare der Liste.
6. Die Summe rechnet ohne Überlauf (64 Bit).

Das Wort „kostenfrei“ ist Regel 5 und kein eigener Zweig: Ein Paar mit der Summe 0 hat den kleinsten Rang, und bei gleichem Rang gewinnt
das frühere Paar. Ein kleiner Preis und ein Preis ohne Eintrag sind nie gleich.

### 12.3 Aufrufer: `stufe:<name>` im Feld `modell` eines Worker-Starts

Wo ein Worker-Start sein Modell trägt, darf `modell` die Form `stufe:<name>` haben (`rust/spec/stelle/README.md`, `worker.anfordern`;
Meldezeile `anfordern <rolle> <harness> <modell> <effort>`). `stufe:<name>` passt in die Form von `modell` (Vertrag 1). Der Dienst löst
die Stufe in `Dienst::anforderungen_abholen` auf, **vor** der Anfrage an die Stelle; die Stelle prüft danach die konkrete Route und
Klasse (A170: nie eine höhere Routenklasse). Ein Mensch, der einen Orchestrator startet, bleibt bei A173 (unverändert).

- **Stufen, Schalter, Preise** liest der Dienst von der Ebene `firma` (`modellwahl.stufen`, `modellwahl.nach_preis`, `kosten.preise`).
  Ein Wert dort, der seine Zeile des Katalogs verletzt, ist `ebenen.wert_ungueltig`; ohne Wert gelten die Vorgaben (keine Stufe, aus,
  kein Preis). Den Schalter `kosten.mitschreiben` liest die Wahl nicht: Er entscheidet, ob Kosten geschrieben werden, nicht was ein
  Modell kostet.
- **Wählbar** ist ein Paar für diesen Worker genau dann, wenn ein direkter Worker-Start mit diesem Modell dieselbe Prüfung besteht
  (Entscheid des decision 2026-12-17). Das heißt: (a) die Route des Paars ist die Route des Orchestrators, denn der Worker erbt
  sie und nimmt nie eine höhere Klasse (A170; Vertrag `dienst`, „Worker-Start durch den Orchestrator“); Paare anderer Routen gelten als
  nicht wählbar und werden übersprungen, nie führt das in eine tiefere Stufe, und es gibt kein Feld `route` im Start; (b) die Route
  steht in der Einstellungsdatei, und trägt sie ein festes `modell`, ist nur dieses Modell wählbar (Stufe 15 von Vertrag 1); (c) das
  Modell führt `auto` nicht als eigenes Glied (Abschnitt 4); (d) die Startstruktur, die der Worker bekäme, hat die Form von Vertrag 1;
  (e) die Regel „wählbar“ (Abschnitt 4) gilt für Harness und den Effort dieses Starts (`start::effort`): `claude` hat keine Liste, also
  gilt (e) dort immer; `copilot` liest die Liste des Halters unter `lauf.modellwahl_heim`, ohne sie ist kein Paar wählbar; `pi` und
  `opencode` brauchen an einer lokalen Route mit `ziel` eine Messung des Ziels. Die Schleife misst nie: Sie legt die Anforderung
  beiseite, misst in einem Faden (derselbe Weg wie die Messung eines Starts, Vertrag `dienst`, „Messung im eigenen Faden“, mit
  derselben Höchstzahl gleichzeitiger Messungen) und entscheidet mit dem Ergebnis; ist der Orchestrator inzwischen weg, geht die
  Antwort nirgends hin. An einer Route ohne `ziel` haben `pi` und `opencode` keine Liste, also ist dort kein Paar wählbar. Der Dienst hält keine Schlüsseldatei
  (Entscheid des Orchestrators, 29.11.2026): Verlangt der Server einer lokalen Route für `GET /models` einen Schlüssel, misst die
  Stufenwahl ohne Schlüssel, die Liste bleibt „nicht geprüft“, und kein Paar dieser Route ist wählbar (`modellwahl.stufe_leer`, fail
  closed). Ein direkter Start mit festem Modell kann dort trotzdem gelingen, denn „Lauf starten“ misst in Schritt 4b mit dem Schlüssel.
  Diese Abweichung ist bekannt und fällt sicher aus (Entscheid des decision 2026-12-17; OPEN M24).
- **Fehler** gehen als `abgelehnt <code>` an den Orchestrator, ohne Start: `modellwahl.stufe_unbekannt`, `modellwahl.stufe_leer`,
  `ebenen.wert_ungueltig`, `einst_unlesbar`.
- **Protokoll.** Die Zeile des Starts (`lauf.harness`, Vertrag 5, Abschnitt 6.9) nennt das gewählte Modell. Der Name der Stufe steht in
  keiner Zeile, denn die Form der Zeilen ist geschlossen (OPEN M22).

### 12.4 Fälle

| Fall | Ausgangslage | Erwartet |
|---|---|---|
| `a87_default_off_takes_the_first_pair` | Stufe S: M1 (teuer, zuerst), M2 (kostenfrei); tiefere Stufe: M3 (günstiger als beide); `nach_preis` aus | M1 |
| `a87_on_takes_the_free_pair_of_the_stage_and_never_the_cheaper_one_below` | wie oben, `nach_preis` an | M2; M3 nie gelesen und nie bepreist (Zähler 0) |
| `an_unknown_stage_is_an_error` | Name ohne Stufe, auch andere Schreibweise, leer, `stufe:s` | `modellwahl.stufe_unbekannt` |
| `an_empty_stage_does_not_fall_to_the_stage_below` | kein Paar von S wählbar, M3 der tieferen Stufe wählbar und billig | `modellwahl.stufe_leer`, nie M3 |
| `a_tie_goes_to_the_earlier_pair_of_the_list` | gleiche Summe, auch bei ungleicher Verteilung auf `ein` und `aus` | das frühere Paar der Liste |
| `a_pair_without_a_price_comes_after_every_pair_with_one_and_is_never_free` | ein Paar ohne Eintrag in `kosten.preise` steht vor bepreisten Paaren | nie kostenfrei, nach allen bepreisten; nur unbepreiste: das erste |
| `a_route_whose_server_asks_for_a_key_has_no_pair` (Fall, nicht als Test gebaut: er braucht einen laufenden Server) | lokale Route, deren Server für `GET /models` einen Schlüssel verlangt, `pi` oder `opencode` | `modellwahl.stufe_leer`, kein Paar dieser Route wählbar |
| `modellwahl-form-ungueltig` (Fall) und `stufen_formen` (Test) | `modellwahl.stufen` mit Zusatzfeld, Doppel, 17 Stufen oder 17 Paaren, falschem Namen | `ebenen.wert_ungueltig` beim Setzen (Fälle `modellwahl-*` in `rust/spec/regelebenen`) |

Gebaut: `rust/crates/modellwahl/src/stufe.rs` (Tests `tests_stufe.rs`), der Aufrufer `rust/crates/dienst/src/stufenwahl.rs`
(Test `eine_stufe_steht_fuer_ein_modell_der_stufe` in `dienst.rs`: Vorgabe aus und an, fremde Route, unbekannte Stufe, Route mit festem
Modell, Messung für `pi`, Wert außerhalb des Katalogs). Die Fälle
oben rechnet `modellwahl::tests_stufe` nach (ohne JSON-Dateien; der Vertrag hat für Abschnitt 12 keine Fälle als Dateien). Ein Mutant, der die Stufengrenze entfernt (andere Stufe lesen, bei leerer Stufe absteigen,
den Namen nicht vergleichen), scheitert nach der Herleitung an `a87_on_takes_the_free_pair_of_the_stage_and_never_the_cheaper_one_below`,
`an_empty_stage_does_not_fall_to_the_stage_below` und `an_unknown_stage_is_an_error`;
ein Mutantenlauf steht aus; `modellwahl` steht nicht in `MUTANTS_PFLICHT`, eine Ausschlussliste gibt es darum nicht.

OPEN:

- **M22 Stufe im Protokoll.** Die Zeilen der Ketten (Vertrag 5) haben eine geschlossene Form ohne Feld für eine Stufe. Sollen Stufe
  und gewähltes Modell in einer Zeile stehen, braucht Vertrag 5 ein Feld; bis dahin steht nur das Modell in `lauf.harness`.
- **M24 Schlüssel bei der Stufenwahl.** Die Stufenwahl misst ohne Schlüssel (Abschnitt 12.3). Ein späterer Weg ist die Auflösung in „Lauf
  starten“, Schritt 4b, wo der Schlüssel ohnehin liegt; dann entscheiden Stufenwahl und direkter Start gleich. Bis dahin bleibt es
  beim sicheren Ausfall.
- **M23 (geschlossen, 17.12.2026).** Eine lokale Route mit festem Modell unter `pi` und `opencode` löst die Stufe auf: Die Wahl misst
  im Faden wie ein direkter Start. Ein kostenfreies lokales Paar auf der Route des Orchestrators geht vor einem bepreisten Paar derselben
  Route und Stufe; Paare einer anderen Route (etwa Cloud) sind für diesen Worker nicht wählbar (OPEN 4 des decision 2026-12-17).
  Ob ein direkter Start dort geht, belegt die Prüfung von Abschnitt 4 mit der Messung; die Wahl nimmt dafür keinen eigenen Weg.
## 13. Nachtrag A196: Freigabe neu erkannter Modelle und weggefallene Modelle (Auftrag des Orchestrators, 18.12.2026)

A196: Die Werkbank fragt jeden eingebundenen Endpunkt beim Start des Dienstes, danach täglich und jederzeit über „Jetzt prüfen“ im
Admin-Bereich nach Modellen. Je Anbieter stellt der Admin ein, ob neu erkannte Modelle sofort nutzbar sind oder erst nach seiner
Freigabe; die Vorgabe ist „erst nach Freigabe“. Fällt ein Modell weg, verschwindet es sofort aus der Auswahl, und der Admin erfährt
es im Admin-Bereich. Erkennt die Werkbank genau dieses Modell beim genau selben Anbieter wieder, gelten seine Einstellungen wieder.
Dieser Nachtrag ist Teil 1 von A196: Vertrag und Leser. Teil 2 (die Anlässe der Messung im Halter) und Teil 3 (Knopf und Hinweis in
der Konsole) baut er nicht; er legt ihre Schnittstelle fest (Abschnitte 13.3 und 13.4). Die Datenklassen neu erkannter Modelle
(A196 b) regelt `modellklassen` (Vertrag `regelebenen`, Abschnitt 15.20).

### 13.1 Freigabe

- **Quelle.** Der Schlüssel `modellfreigabe` der Ebenen (Vertrag `regelebenen`, Abschnitt 15.25): je Anbieter `neue_modelle`
  `sofort` oder `nach_freigabe`, je Paar aus Anbieter und Modell `freigegeben` `true` oder `false`. Die Firma gibt frei, Gruppe und
  Nutzer ziehen nur zurück. Der Dienst faltet die Ebenen mit `regelebenen::modellfreigabe::wirksam` für die Person des Starts.
- **Leser.** `freigabe::Freigaben::aus_wert` liest die Liste dieser Funktion (jeder Eintrag mit oder ohne `herkunft`);
  `Freigaben::aus_eintraegen` nimmt dieselben Einträge ohne JSON. Eine andere Form, auch ein Paar doppelt, gibt `None`; der Aufrufer
  gibt dann nichts frei (fail closed). Das Crate `modellwahl` hängt nicht an `regelebenen`.
- **Regel.** Ein Modell ist freigegeben nach dem Eintrag seines Paars, sonst nach dem Eintrag seines Anbieters (`sofort`), sonst
  nicht (`nach_freigabe`). Ohne Eintrag ist also kein Modell freigegeben. Anbieter ist `anbieter` der Liste (`copilot`, `wb-lokal`).
  Namen zählen byte-genau; dasselbe Modell bei einem anderen Anbieter ist ein anderes Paar und folgt der Vorgabe seines Anbieters.
- **Vorgabe des Pakets (Entscheid des Orchestrators, 18.12.2026; schließt den Teil „welcher Eintrag“ von OPEN M22).** Die Vorlage der
  Firmenvorgabe im Paket gibt genau die festen Paare des Erststart-Profils frei; für jeden Anbieter gilt `nach_freigabe`, keiner steht
  auf `sofort`. Ein festes Paar ist eine Route des Profils mit `modell`, mit dem Anbieter ihrer Art: heute nur `wb-lokal` mit
  `qwen3:8b`. Eine frische Installation wählt so das Modell des Erststarts; jedes neu erkannte Modell braucht die Freigabe eines Admins.
  Die Route `copilot` trägt seit dem Entscheid vom 29.11.2026 kein `modell`, hat also kein festes Paar: Sobald Dienst und Lauf die
  Freigabe anwenden, ist bei `copilot` ohne Freigabe eines Admins kein Modell wählbar (Fall `freigabe-erststart-copilot-ohne-festes-paar`).
  Ort und Test: Paketvertrag, Teil A3, „Ebene `firma`“; Fälle `freigabe-erststart-*`, Vertrag `regelebenen`
  `vorgabe-werte-modellfreigabe-paket`.
- **Wirkung.** `freigabe::nur_freigegebene(liste, freigaben)` gibt die Liste ohne die Modelle, die nicht freigegeben sind; jedes
  andere Feld bleibt. Auf diese Liste wenden `lage`, `wahl_der_werkbank` und `tragfaehig` ihre Regeln unverändert an (Abschnitt 4,
  Lage 2 und 3). Ein Modell ohne Freigabe ist so nicht wählbar und nie die Wahl der Werkbank. Einen neuen Code gibt es nicht.
- **Ein weggefallenes Modell ist sofort nicht wählbar.** Das gilt schon ohne diesen Nachtrag: Die jüngste Messung nennt es nicht,
  also gilt Lage 3 (Abschnitt 4). Belegt in den Fällen `wiederkehr-*`, Schritt 2.

### 13.2 Weggefallene Modelle und Wiederkehr

- **Wegfall.** `erkennung::entfallen(alt, neu)` gibt je Anbieter die Modelle, die eine gemessene Liste aus `alt` nennt und keine
  Liste aus `neu`. Sortiert nach Anbieter, dann nach Name, byte-genau, jeder Name einmal. Ein Anbieter zählt nur, wenn `neu` für
  jeden Harness seiner alten Listen eine Liste hat und jede neue Liste des Anbieters `gemessen` und nicht `abgeschnitten` ist. Grund:
  Eine gescheiterte, fehlende oder abgeschnittene Messung belegt keinen Wegfall (hergeleitet). Ein Modell, das nur `verfuegbar`
  `nein` wird, ist nicht weggefallen: Der Anbieter nennt es noch.
- **Hinweis.** Je Anbieter mit Wegfall ein Hinweis in fester Form, die Felder in dieser Reihenfolge (`Wegfall::als_wert`):
  `{"code": "modellwahl.modell_entfallen", "anbieter", "modelle", "gemessen_ms", "text"}`. `gemessen_ms` ist die jüngste Messung der
  neuen Listen des Anbieters. `text` ist fest: „Diese Modelle bietet der Anbieter nicht mehr an. Sie sind nicht mehr wählbar. Ihre
  Einstellungen bleiben gespeichert und gelten wieder, sobald der Anbieter das Modell wieder anbietet.“
- **Wiederkehr.** Die Einträge von `modellfreigabe` und `modellklassen` hängen an keiner Messung (Vertrag `regelebenen`, Abschnitte
  15.20 und 15.25). Sie bleiben stehen, solange ein Modell fehlt. Nennt eine spätere Messung genau dieses Modell beim genau selben
  Anbieter wieder, gelten seine Freigabe und seine Datenklassen wieder, ohne Handgriff des Admins. Das folgt aus der Trennung und
  braucht keinen eigenen Speicher. Belegt in `wiederkehr-freigabe-gilt-wieder` (die Freigabe gilt wieder), in
  `wiederkehr-sperre-gilt-wieder` (eine Sperre gilt wieder, obwohl der Anbieter `sofort` hat) und im Fall
  `mf-wiederkehr-mit-klassen` des Vertrags `regelebenen` (Freigabe und Klassen stehen ohne Messung im Stand).
  `wiederkehr-anderer-anbieter-zaehlt-nicht` belegt, dass die Freigabe eines Modells beim anderen Anbieter nicht gilt.

### 13.3 Wann gemessen wird (Teil 2 von A196, Schnittstelle)

**Vertragssatz:** Der Halter misst die Liste jedes Ziels beim Start des Halters, danach täglich, sobald seine letzte Messung 23
Stunden oder älter ist, und sofort, wenn ein Admin im Admin-Bereich „Jetzt prüfen“ wählt. „Jetzt prüfen“ gilt auch innerhalb der
Grenze von 10 min (Abschnitt 3); je Ziel läuft höchstens eine Messung zur selben Zeit.

- Die Regel ist `erkennung::faellig(anlass, letzte_ms, jetzt_ms)` mit `Anlass::Start`, `Anlass::Takt` und `Anlass::Anfrage`
  (Wörter der Fälle: `start`, `takt`, `anfrage`). Start und Anfrage sind immer fällig. Der Takt ist fällig ohne Messung, ab
  `TAKT_MS` (82 800 000 ms, 23 Stunden) nach der letzten und wenn die letzte Messung nach `jetzt_ms` liegt.
- Der Takt von 23 Stunden ist ein Entscheid des Orchestrators vom 18.12.2026. Grund: Eine Liste gilt höchstens 24 Stunden (Abschnitt
  3, „Höchstdauer“); mit einer Stunde Abstand altert eine täglich gemessene Liste nie zwischen zwei Messungen aus. alt: „Grund für 23
  statt 24 Stunden: … altert eine täglich gemessene Liste nie zwischen zwei Messungen aus (hergeleitet).“
- Die bestehenden Auslöser bleiben: nach einer Anmeldung und ohne gültige Liste (Abschnitt 3, copilot). Für lokale Server gilt
  dieselbe Regel, sobald Teil 2 sie dem Halter gibt (OPEN M4).
- Nach jeder Messung rechnet der Halter `erkennung::entfallen` gegen die Liste davor desselben Ziels (Abschnitt 13.2).
- Fälle: `erkennung-start`, `erkennung-anfrage-sofort`, `erkennung-takt-ohne-messung`, `erkennung-takt-zu-frueh`,
  `erkennung-takt-faellig`, `erkennung-takt-uhr-zurueck`.

### 13.4 Hinweis im Admin-Bereich (Teil 3 von A196, Schnittstelle)

**Vertragssatz:** Fällt ein Modell weg, zeigt der Admin-Bereich im Block des Anbieters über seiner Modellliste den Hinweis
`modellwahl.modell_entfallen` mit dem festen Text, den Namen der Modelle und der Zeit der Messung. Nur Admins sehen ihn (Bereich
`admin`). Er steht, bis ein Admin ihn bestätigt oder bis jedes genannte Modell wieder in einer gemessenen Liste des Anbieters steht.

- Die Form ist die von `Wegfall::als_wert` (Abschnitt 13.2); die Konsole zeigt `text` wörtlich und nennt jedes Modell aus `modelle`.
- Im selben Block steht der Knopf „Jetzt prüfen“; er löst `Anlass::Anfrage` aus (Abschnitt 13.3).
- Fälle: `wegfall-modell-weg` (Form des Hinweises), `wegfall-zwei-anbieter` (zwei Blöcke, je Anbieter ein Hinweis) und
  `wiederkehr-freigabe-gilt-wieder` (der Hinweis entsteht in Schritt 2; in Schritt 3 ist das Modell zurück, ein neuer Hinweis
  entsteht nicht).

### 12.5 Fälle

Je Fall `faelle-freigabe/<name>.json` und `erwartet-freigabe/<name>.json`; `bau-faelle.py` erzeugt sie, `pruefen.py` rechnet sie mit
einer eigenen Umsetzung nach.

| Art | Eingabe | Erwartet | Fälle |
|---|---|---|---|
| `freigabe` | `liste`, `freigaben` (die Liste von `modellfreigabe::wirksam`, auch ungültig), `jetzt_ms`, `harness`, `modell`, `effort` | `lage` (Wort der Lage auf der Liste der freigegebenen Modelle: `nicht_geprueft`, `keine_waehlbar`, `modell_nicht_waehlbar`, `effort_nicht_waehlbar` oder `waehlbar`), `freigegeben` (das Modell beim Anbieter der Liste), `werkbank` (die Wahl der Werkbank mit demselben Effort oder `null`) | `freigabe-*` (17; alt: 14) |
| `wegfall` | `alt`, `neu` (je eine Liste von Listen) | `hinweise` (Abschnitt 13.2) | `wegfall-*` (10) |
| `wiederkehr` | `freigaben`, `harness`, `modell`, `effort`, `messungen` (Listen in zeitlicher Folge) | `schritte`: je Messung `lage` 1000 ms nach ihr und `hinweise` gegen die Messung davor | `wiederkehr-*` (3) |
| `erkennung` | `anlass`, `letzte_ms` (oder `null`), `jetzt_ms` | `faellig` | `erkennung-*` (6) |

Pflichtfälle (`pruefen.py` meldet jeden fehlenden):

| Fall | Belegt |
|---|---|
| `freigabe-neu-nach-freigabe` | Ein neues Modell bei `nach_freigabe` ist nicht wählbar. |
| `freigabe-neu-sofort` | Ein neues Modell bei `sofort` ist wählbar. |
| `freigabe-ohne-eintrag` | Ohne Eintrag ist kein Modell wählbar. |
| `freigabe-modell-sperrt-trotz-sofort`, `freigabe-modell-frei-trotz-nach-freigabe` | Die Freigabe je Modell schlägt die Vorgabe des Anbieters, in beide Richtungen. |
| `freigabe-gleiches-modell-anderer-anbieter` | Dasselbe Modell bei einem anderen Anbieter folgt seinem Anbieter. |
| `wegfall-modell-weg` | Ein weggefallenes Modell ergibt den Hinweis. |
| `wiederkehr-freigabe-gilt-wieder`, `wiederkehr-sperre-gilt-wieder` | Ein weggefallenes Modell ist nicht wählbar; wiedererkannt bekommt es seine alte Freigabe zurück. |
| `erkennung-start`, `erkennung-anfrage-sofort`, `erkennung-takt-faellig` | Die drei Anlässe von Teil 2. |
| `freigabe-erststart-modell-waehlbar`, `freigabe-erststart-neues-modell-nicht` | Frische Installation: Mit den Freigaben der Vorlage des Pakets ist das Modell des Erststarts wählbar, ein neu erkanntes Modell desselben Anbieters nicht (Entscheid des Orchestrators, 18.12.2026). |

Gegenproben: `freigabe-anderer-anbieter-eigene-vorgabe`, `freigabe-form-von-wirksam`, `freigabe-gegenprobe-*` (die Freigabe ersetzt
weder `verfuegbar` noch die Höchstdauer noch den Effort; eine ungültige Freigabe, ein Paar doppelt und ein Name in anderer
Schreibweise geben nichts frei), `wegfall-nichts-weg`, `wegfall-nicht-verfuegbar-ist-nicht-weg`, `wegfall-anderer-harness-bietet-es`,
`wegfall-gegenprobe-*` (eine gescheiterte, fehlende, abgeschnittene oder alte ungeprüfte Messung belegt keinen Wegfall),
`wiederkehr-anderer-anbieter-zaehlt-nicht`, `erkennung-takt-ohne-messung`, `erkennung-takt-zu-frueh`,
`erkennung-takt-uhr-zurueck` und `freigabe-erststart-copilot-ohne-festes-paar` (ohne festes Paar gibt die Vorlage bei `copilot` nichts
frei). Die Freigaben der Fälle `freigabe-erststart-*` liest `bau-faelle.py` aus `rust/paket/ubuntu-26.04-x64/firmenvorgabe.json`;
`rust/paket/test_bau.py` vergleicht sie mit der Vorlage.

### 12.6 Gebaut

- Im Crate `rust/crates/modellwahl`: `src/freigabe.rs` (`Freigaben`, `nur_freigegebene`) und `src/erkennung.rs` (`faellig`,
  `entfallen`, `Wegfall`). Test `src/tests_freigabe.rs`: die 36 Fälle (alt: 33) und Einheitstests zu Form, Regel, Liste, Anlässen und Hinweis.
- Im Crate `rust/crates/regelebenen`: der Schlüssel `modellfreigabe` und `modellfreigabe::wirksam` (Vertrag `regelebenen`,
  Abschnitt 15.25).
- Nicht gebaut: die Aufrufe im Dienst und in „Lauf starten“ (OPEN M22), Teil 2 im Halter und Teil 3 in der Konsole (OPEN M23).

## Entscheid des Betreibers (28.11.2026) und Entscheide des Orchestrators (28. und 29.11.2026)

Die Zeile „nicht geprüft“ beim Worker ist der Entscheid des Betreibers; alle anderen Zeilen sind Entscheide des Orchestrators.

| Frage | Entscheid | Ort in diesem Vertrag |
|---|---|---|
| Merkmal Worker | Option `--worker`, nur vom Dienst gesetzt; sie macht „Lauf starten“ nur strenger | Abschnitt 5, Worker |
| Rückfall beim Menschen | der Dienst entscheidet vor dem Schreiben der Startdatei und zeigt den Hinweis | Abschnitt 5 |
| Weg des Rückfalls | nicht ohne Modell; (a) Modell der Route ohne Effort, (b) Wahl der Werkbank, (c) `auto` bleibt gesperrt; (a) bei `copilot` gemessen mit 400 (28.11.) | Abschnitt 5 |
| Ohne tragfähigen Rückfall (28.11.) | fail closed mit `modellwahl.kein_waehlbares_modell`; (b) ohne Einträge mit `picker_aus` | Abschnitt 5, Regel „tragfähig“ |
| Lage 1 bei `copilot` (29.11.) | der Start bleibt fail closed; die erste Messung ist die eigene Abfrage des Halters, nicht ein Start | Abschnitt 5, Abschnitt 9 |
| „nicht geprüft“ beim Worker | Abbruch | Abschnitt 5 |
| Messung copilot | der Halter misst immer und legt die Liste ab; Ort und Rechte legt der Bau mit Messung fest | Abschnitte 1 und 3 |
| Höchstdauer | 24 h | Abschnitt 3 |
| Frist des Dienstes | 330 s als Obergrenze | Vertrag 1 |
| Echtes Modell | „zuletzt angefragt“ je Ziel neben der Liste | Abschnitt 1 |
| pi | `"reasoning": true` nach der Liste | Abschnitt 3 |
| opencode | wählbar `low`, `medium`, `high`, bis gemessen | Abschnitt 3 |
| `auto` in der Liste (29.11.) | ein Eintrag, dessen Name `auto` als eigenes Glied führt, ist nie wählbar, auch nicht als festes Modell einer Route; die Wahl der Werkbank ergibt nie einen solchen Namen (Nachtrag 2: Glied statt genauer Name) | Abschnitt 4, Abschnitt 5 (b) |
| Lokaler Server mit Schlüssel (29.11.) | die Messung nimmt den Schlüssel der Route auf demselben Weg wie der Modellweg; er erscheint nie in Liste, Journal oder Fehlertext | Abschnitt 3, pi |

## OPEN

- **M4 Messung für die Einstellungen** bei lokalen Servern: wann und von wem.
- **M6 Fassungen des Pakets.** Die Messungen von pi und opencode sind mit den Fassungen des Pakets zu wiederholen (nächster Lauf in
  einer Wegwerf-VM).
- **M8 `none` bei copilot.** Die Copilot CLI meldete mit Konto „Reasoning effort 'none' is not supported for model 'gpt-6-luna'“,
  obwohl `GET /models` `none` für dieses Modell nennt. Ob `none` dort neutral ist, klärt ein Lauf mit Konto.
- **M9 `minimal` bei copilot.** Die Stufen des Halters kennen `minimal` nicht; nennt `GET /models` es, wird es in der Zeile zu
  `anderer` und fällt aus `efforts` heraus. Klärt ebenfalls ein Lauf mit Konto.
- **M10 Grenze beim Rückfall.** Bestätigt (Entscheid des Orchestrators, 03.12.2026): Jeder Eintrag der Grenze, der zu Harness und Klasse passt, auch einer mit `modell`,
  führt zum Weg `neutraler_effort` (Abschnitt 5). Das feste Modell der Route nimmt der Rückfall immer; ein Weg, der es übergeht, gibt es
  nicht (er höbe die feste Vorgabe der Firma still aus).
- **M11 Rückfall (a) messen.** Geschlossen am 28.11.2026: Mit Konto und CLI 1.0.88 fiel die CLI auf `gpt-4o-mini` zurück, sandte
  `reasoning_effort: medium` und bekam 400 `invalid_reasoning_effort`. Die Folgen stehen in Abschnitt 5 (Regel „tragfähig“).
- **M12 (b) mit `picker_aus`.** Geschlossen (Entscheid des Orchestrators, 03.12.2026): Die Wahl der Werkbank nimmt nur Einträge mit `verfuegbar` `ja`, nie
  Einträge mit `picker_aus`. alt: „Ob die Wahl der Werkbank auch Einträge mit `picker_aus` nimmt, entscheidet nur das Wort des
  Betreibers. Bis dahin nimmt (b) nur Einträge mit `verfuegbar` `ja`.“
- **M13 Leser und Fälle der Wahl.** Geschlossen am 01.12.2026 (Entscheid des Orchestrators, 01.12.2026; Fund 3 der Prüfrunde vom
  01.12.2026): Der Leser bietet die Regel „tragfähig“ als `modellwahl::tragfaehig`, und die Fälle `wahl-*` (`bau-faelle.py`,
  `pruefen.py`) bilden sie ab (Abschnitt 5, Nachtrag „Regel tragfähig im Leser“). alt: „`modellwahl::entscheiden` und die Fälle
  `wahl-*` bilden beim Menschen noch den Rückfall (a) in allen vier Lagen ab. […] Leser und Fälle sind nachzuziehen.“
- **M14 Ziel der Route bei mehreren Zielen.** Bestätigt (Entscheid des Orchestrators, 03.12.2026), ohne neues Feld an der Route: Hat die Route mehrere gebundene Netzziele, nimmt der Leser die eine
  Liste, die `gemessen` und frisch ist (Abschnitt 1, „Ort“). Antworten beide Modell-Hosts mit einer Liste (etwa ein Konto Business,
  das auch am Host individual 200 bekommt), gilt „nicht geprüft“. Ob das mit Konto vorkommt, ist nicht gemessen. Andere Lesart:
  ein ausdrückliches Feld für das Ziel der Modellliste an der Route (Vertrag 2), dann wäre „genau ein Ziel“ wörtlich.
- **M15 Fähigkeiten hinter einem Schlüssel.** Der Schlüssel der Route geht nur an `<ziel>/models`, nicht an `/api/tags` (Abschnitt 3,
  „Schlüssel der Route“). Verlangt ein Server den Schlüssel auch dort, fehlen die Fähigkeiten: `quelle` ist `lokal-v1-models`, `efforts`
  ist `null`, und ein Worker ist nur mit dem neutralen Effort wählbar. Ob der Schlüssel auch an `/api/tags` am selben Host und Port gehen
  darf, war offen. Entschieden (Entscheid des Orchestrators, 03.12.2026): Der Schlüssel darf auch an `/api/tags` gehen, aber nur an genau denselben Host
  und Port wie `<ziel>/models` und nie nach einer Weiterleitung auf einen anderen Host. Nicht gebaut: Der Leser fragt `/api/tags` noch
  ohne Schlüssel. alt: „darf, entscheidet der Betreiber.“
- **M16 `auto` beim Läufer und beim Dienst.** Der Läufer des Probelaufs wählt mit einer eigenen Umsetzung
  (`rust/spec/vorfuehrung/laeufer/drehbuchlib/konfig.py`, `waehle` und `lage`), nicht mit dem Leser. Der Läufer schließt `auto` seit dem
  29.11.2026 mit eigener Regel aus (`fuehrt_auto`, `traegt`); sein Test `test_modellwahl.py` rechnet die Fälle dieses
  Vertrags nach und ist grün (43 Tests, gemessen am 01.12.2026).
  alt: „Er nimmt ohne festes Modell den ersten Eintrag mit `ja` und schließt `auto` nicht aus; sein Test `test_modellwahl.py` rechnet die
  Fälle dieses Vertrags nach und ist mit den Fällen zu `auto` und `werkbankwahl-*` rot, bis der Läufer nachzieht.“ Der Dienst (Weg (b), `werkbank_wahl` in
  `rust/crates/dienst/src/rueckfall.rs`) ruft je Eintrag `modellwahl::lage` und schließt `auto` damit über den Leser aus;
  `wahl_der_werkbank` kann seine eigene Schleife ersetzen. Seit dem Nachtrag „Regel tragfähig im Leser“ (01.12.2026) erwarten die
  Fälle `wahl-mensch-*` bei `copilot` `ende` oder Weg (b) mit `"wahl": "werkbank"`. Der Läufer bildet die Regel seit dem 01.12.2026
  nach (`rust/spec/vorfuehrung/laeufer/drehbuchlib/konfig.py`, `tragfaehig`, aufgerufen nach `entscheiden`); sein Test
  `test_modellwahl.py` rechnet alle 100 Fälle nach, mit den Zahlen `(100, 18, 21, 10, 51, 10)`. alt: „Der Läufer bildet die Regel
  nicht nach: Sein Test `test_modellwahl.py` (`wahl_ist`, Zeile 36, und die Zahlen `(95, 18, 21, 10, 46, 10)` in Zeile 97) ist damit
  rot, bis `rust/spec/vorfuehrung/laeufer/drehbuchlib/konfig.py` (`entscheiden`, Zeile 559) die Regel „tragfähig“ übernimmt und die
  Zahlen `(100, 18, 21, 10, 51, 10)` lauten (gemessen am 01.12.2026 mit `rust/gates.sh vertraege`: 15 Fälle weichen ab).“
- **M17 copilot mit eigenem Modell-Ende (BYOK), gemessen 01.12.2026 (Probe unter Windows, copilot 1.0.117, ohne
  Konto).** copilot nimmt über `COPILOT_PROVIDER_BASE_URL` ein eigenes, OpenAI-kompatibles Modell-Ende an.
  GitHub-Anmeldung braucht es dafür nicht. Weitere Variablen laut Hilfetext von copilot: `COPILOT_PROVIDER_TYPE`
  (Vorgabe `openai`), `COPILOT_PROVIDER_API_KEY`, `COPILOT_PROVIDER_MODEL_ID`, `COPILOT_PROVIDER_WIRE_API`,
  `COPILOT_MODEL`, `COPILOT_OFFLINE`. Gemessen ist, dass copilot unter dieser Variable Anfragen mit Werkzeugen an eine
  Attrappe schickt. Damit könnte copilot auch auf der lokalen Route laufen. Offen sind die Liste der Modelle für diesen
  Weg, die Regel „wählbar“ und ob die Route das Modell-Ende stellt. Entscheid des Orchestrators: nicht jetzt bauen, nur
  festhalten. Der Beleg der Messung liegt ausserhalb dieses Repos.
- **M18 Anbieter der Route von `claude`.** Die Regel 10.3 braucht den Anbieter der Route (`anthropic`, `anthropic-aws`,
  `anthropic-google`, `bedrock`, …). Vertrag 2 trägt ihn an der Route nicht. Gebaut als Vorschlag (15.12.2026): `claude` hat den
  Anbieter `anthropic` genau dann, wenn die Route ein Netzziel mit dem Host `api.anthropic.com`, `zugriff` `kopf-einsetzen` und
  `schluessel` `true` trägt (`start::pruefen`, `ANTHROPIC_HOST`). Grund: Dorthin schickt Claude Code die Anfragen an das Modell, und
  ein eigenes Feld könnte dem Ziel widersprechen. Sonst hat `claude` keinen Anbieter, und kein Paar besteht (fail closed). OPEN:
  `anthropic-aws`, `anthropic-google`, `bedrock` und die übrigen; sie haben andere Hosts und andere Anmeldungen. alt: „Vertrag 2 trägt
  ihn an der Route noch nicht. Bis er dort steht, hat ein Start von `claude` keinen Anbieter, und kein Paar besteht (fail closed).“
- **M19 Ränge.** Belegt ist nur die Zeile mit `claude-haiku-5-5` als arbeitendem Modell. Die Ordnung der übrigen Modelle (etwa
  `claude-opus-4-7` gegen `claude-sonnet-5-5`) ist aus der Familie hergeleitet. Zu messen mit `--advisor` und je einem Paar; ein
  abgelehntes Paar senkt den Rang in einer neuen Fassung der Tabelle.
- **M20 Kosten des Beraters.** Die Tokens des Beraters gehören in die Protokollzeile (Abschnitt 10.6). Ob `claude -p --output-format
  json` sie getrennt ausweist, ist nicht gemessen. Vermerk an A85; keine Änderung an Vertrag `modellweg`.
- **M21 Advisor bei den übrigen Harnesses.** `codex`, `copilot`, `opencode` und `pi` haben `advisor` `nicht_belegt`: In den gelesenen
  Seiten nicht gefunden, nicht widerlegt. Ein Blick in die Änderungslisten kann eine neue Fassung der Tabelle bringen.
- **M22 Freigabe im Dienst und in „Lauf starten“ (Nachtrag A196).** Der Leser bietet `freigabe::nur_freigegebene`; noch ruft ihn
  kein Programm, und bis dahin gilt die Freigabe beim Start nicht. Sobald Dienst und Lauf sie anwenden, ist ohne Eintrag kein Modell
  wählbar, denn die Vorgabe ist `nach_freigabe` (A196). Entschieden (Entscheid des Orchestrators, 18.12.2026): Die Vorlage der
  Firmenvorgabe im Paket gibt genau die festen Paare des Erststart-Profils frei, kein Anbieter steht auf `sofort` (Abschnitt 13.1,
  „Vorgabe des Pakets“). alt: „Vorher braucht die Firmenvorgabe des Pakets oder das Erststart-Profil einen Eintrag, etwa
  `{"anbieter": "copilot", "neue_modelle": "sofort"}` oder die Freigabe des festen Modells des Erststarts. Welcher Eintrag das ist,
  entscheidet der Betreiber (Vertrag `regelebenen`, OPEN 39).“ Offen bleiben die Aufrufe selbst und zwei Folgen: Die Route `copilot`
  hat kein festes Paar, also gibt die Vorlage dort nichts frei; und unter Windows liefert das Paket keine Vorlage der Firmenvorgabe
  (Paketvertrag, Teil B, Zeile `admin\`), dort trägt die IT die Freigabe ein.
- **M23 Teil 2 und Teil 3 von A196.** Die Anlässe der Messung im Halter (Abschnitt 13.3) und der Hinweis mit dem Knopf „Jetzt
  prüfen“ in der Konsole (Abschnitt 13.4) sind festgelegt, nicht gebaut. Offen ist auch, wo der Halter die Liste davor je Ziel für
  `erkennung::entfallen` hält und wo der Hinweis bis zur Bestätigung liegt.

<!-- vom Bauvorgang angefuegt -->
> Hinweis: Dieser Text nennt Werkzeuge, die in diesem Klon nicht liegen: `pi`.
> Sie gehoeren zum Setup der Maschine, aus der dieser Baum stammt; hier fehlen
> sie mit Absicht. Wer sie braucht, schreibt sich seine eigenen.
> *Named here, not shipped here.*
