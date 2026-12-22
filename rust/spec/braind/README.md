# Vertrag `braind`: Brain-Dienst mit HTTP, Rechten, Schreibweg und Chat (Fassung 1, Entwurf)

Stand 16.12.2026. Entwurf vor dem Code. Gebaut wird nach diesem Vertrag in drei getrennten Teilen (Abschnitt 13).
Grundlage sind die Anforderungen A05, A13, A34, A38, A44, A49, A53, A58, A104, A124 und A125 der Anforderungsliste, dazu
A12, A15, A36, A37 und A102. „(V)“ heißt: in diesem Vertrag festgelegt. „(H)“ heißt: aus den Anforderungen oder den
genannten Verträgen hergeleitet. „(F)“ heißt: offene Frage an den Betreiber, gebaut wird nach der Empfehlung.

Der Dienst ersetzt den früheren Brain-Dienst in Python. Sein Verhalten ist die Vorlage, seine bekannten Fehler sind es nicht.
Was der frühere Dienst anders machte und warum, steht in Abschnitt 12.

| Vertrag | Ablage | Was dieser Vertrag daraus nimmt |
|---|---|---|
| 2 Einstellungsdatei | `rust/spec/einstellungen/` | Klassen, Vorgabestufe, Routen, Kunden, `leseklassen` (Fassung 3) |
| 3 `darf` | `rust/spec/datentor/` | `darf_modell`; Teilvertrag `person`: `darf_person` und `lesen_person` (P1 bis P7) |
| 4 Such-Socket | `rust/spec/such-socket/` | Protokoll und Tor der Suche; Rückfall der Einbettung (`fallback`) |
| 5 Protokollzeile | `rust/spec/protokollzeile/` | Kette, RFC 8785, Anhängen; die Zeile `ausgabe.gesperrt` |
| 6 Entscheidungsstelle | `rust/spec/stelle/fassung2/` | Art `brain_mensch`, `mcp.anfragen`, `mcp.stand`, `mcp.einloesen`; Pseudonym |
| 8 Modellweg | `rust/spec/modellweg/` | jeder Modellaufruf des Chats über einen Weiterreicher |
| 9 Personenbezug | `rust/spec/personenbezug/` | Pseudonym, Auskunft und Löschen je Person |
| `modellwahl` | `rust/spec/modellwahl/` | Regel „wählbar“ für das Modell einer Route |
| `schreibtor` | `rust/spec/schreibtor/` | jedes Schreiben, Herkunft `mensch`; E6 (Senken) und E7 (Pflichten der Stelle) |
| `klassenerbe` | `rust/spec/klassenerbe/` | nur als Grenze: der Chat schreibt nie selbst (Abschnitt 8) |
| `regelebenen` | `rust/spec/regelebenen/` | `rollen`, `gruppen` und Pseudonyme der Firmenvorgabe |

## 1. Schnitt

`braind` ist ein eigenes Programm außerhalb jeder Sitzung und außerhalb jedes Einschlusses. Es spricht HTTP/1.1 mit dem
Browser der Person und ist der Aufrufer `brain-dienst` aus dem Vertrag `schreibtor` (Abschnitt 1, E7). Es führt keine
eigene Kopie einer Regel, die ein anderer Vertrag schon führt:

- Klassen, Routen, Kunden und Leseklassen liest es aus derselben Vorgabe wie das Tor der Werkbank (A44). Es gibt keinen
  zweiten Stand. Die Entscheidung je Einheit trifft nur das Crate `datentor`.
- Pflichten zu Freigabe und zweiter Person führt nur die Stelle (E7). `braind` fragt sie.
- Jedes Schreiben geht über das Schreibtor (Abschnitt 7). Es gibt keinen Schreibweg daran vorbei.
- Jeder Modellaufruf geht über die Registry und den Modellweg (Abschnitt 8). Es gibt keinen festen Anbieter.

**Grundsatz Fail closed (V).** Fehlt ein Feld, das ein Recht gibt, gibt es kein Recht. Ist ein Wert unbekannt, gilt der
strengere. Kann `braind` eine Prüfung nicht ausführen (Forgejo stumm, Stelle stumm, Protokoll nicht schreibbar), gibt es
nichts aus. Ein Fehler wird nie in eine Erlaubnis umgedeutet.

**Was nicht in diesem Vertrag steht:** Klone und Spiegel der Räume (der Dienst liest über Forgejo, Abschnitt 3), Pipeline,
Review und Gärtner, die Schnellerfassung mit eigenem Token, die Abo-Brücke, die Oberfläche selbst (Vertrag `seite`).
Sie folgen in eigenen Nachträgen.

## 2. Transport, Grenzen und Fehler

### 2.1 Transport (V)

- `braind` hört nur auf `127.0.0.1` (Option `--adresse`, Vorgabe `127.0.0.1:8470`). Eine andere Adresse als Loopback ist ein
  Aufruffehler (`braind.aufruf`, Exit 64). TLS beendet ein Vorschaltdienst des Betreibers (F1).
- Es spricht HTTP/1.1 mit einem eigenen, eng begrenzten Kern (Abschnitt 11). Kein HTTP/2, kein `Upgrade`, keine
  `Transfer-Encoding` in Anfragen. Ein Körper braucht `Content-Length`. `Expect: 100-continue` wird nicht beantwortet,
  sondern mit 417 abgelehnt.
- Je Verbindung eine Anfrage. Die Antwort trägt `Connection: close`. So gibt es kein Pipelining und keinen Rest im Puffer.
- Jede Antwort trägt `Cache-Control: no-store`, `X-Content-Type-Options: nosniff`, `Referrer-Policy: no-referrer` und
  `Content-Security-Policy: default-src 'none'; frame-ancestors 'none'`. Antworten mit JSON tragen
  `Content-Type: application/json`.

### 2.2 Grenzen (V)

| Grenze | Wert | Antwort bei Verletzung |
|---|---|---|
| Anfragezeile | 8 192 Byte | 414 `braind.zeile_zu_lang` |
| Kopf gesamt | 16 384 Byte, höchstens 64 Felder | 431 `braind.kopf_zu_gross` |
| Körper JSON | 2 097 152 Byte | 413 `braind.koerper_zu_gross` |
| Körper beim Hochladen | 52 428 800 Byte | 413 `braind.koerper_zu_gross` |
| Inhalt einer Notiz | 1 048 576 Byte UTF-8 (wie `schreibtor` 3.1) | 400 `braind.anfrage_ungueltig` |
| Tiefe JSON | 64 Ebenen, keine doppelten Schlüssel | 400 `braind.anfrage_ungueltig` |
| Zeit bis zum Ende des Kopfes | 10 s | Verbindung zu, keine Antwort |
| Zeit für den Körper | 30 s, beim Hochladen 300 s | 408 `braind.zeit_ueberschritten` |
| Gleichzeitige Verbindungen | 64 | 503 `braind.ausgelastet` |
| Anfragen je Person | 120 je 60 s, gleitendes Fenster | 429 `braind.zu_viele` |
| Anmelden je Quelladresse des Vorschaltdienstes | 30 je 60 s | 429 `braind.zu_viele` |
| Hochladen je Person | 10 je 60 s | 429 `braind.zu_viele` |
| Chat je Person | 1 laufender Chat, 20 Starts je 60 s | 429 `braind.zu_viele` |
| Chat gesamt | 600 s, höchstens 8 Runden, höchstens 100 Nachrichten, je Nachricht 32 768 Byte | Ereignis `ende` mit `grund` |
| Treffer `k` | 1 bis 50, Vorgabe 5 | 400 `braind.anfrage_ungueltig` |

Die Quelladresse der Anmelderate ist der letzte Eintrag von `X-Forwarded-For`, nur wenn der Peer auf der Loopback liegt; sonst und ohne das Feld ist es die Adresse des Peers.

Die Fristen gehen über das Crate `frist` (jede Lesefrist bekommt die Restzeit, `EINTR` wird wiederholt). Das Fenster der
Rate zählt je Pseudonym im Speicher des Prozesses. Es gibt nur einen Prozess `braind` je Rechner (Abschnitt 10.4), darum ist
das Fenster nicht über Prozesse geteilt; der frühere Dienst hatte dort eine Lücke.

### 2.3 Fehlerform (V)

Jeder Fehler ist `{"fehler": "<code>"}`, ohne weiteres Feld. Ein Code folgt `^braind\.[a-z0-9_]{1,48}$`. Die vollständige
Liste steht in `braind.schema.json` (`$defs.fehlercode`). Eine Fehlerantwort nennt nie Pfad, Titel, Raum, Kunde, Klasse
oder Anfragetext.

**404 statt 403 (V).** Darf die Person eine Notiz oder einen Raum nicht lesen, ist die Antwort 404 `braind.nicht_gefunden`,
genau wie bei einer Notiz, die es nicht gibt. 403 gibt es nur, wo die Person den Gegenstand lesen darf und eine weitere
Handlung fehlt (`braind.schreibrecht_fehlt`, `braind.csrf`, `braind.admin_fehlt`), oder für die Person selbst
(`braind.person_ohne_leseklasse`, `braind.konto_form`).

## 3. Anmeldung und Person (A1, A2, A12)

### 3.1 Anmeldung über Forgejo (V)

- Die Person meldet sich über Forgejo an: OAuth 2.0 mit Code und PKCE (`S256`), `state` mit 32 Byte Zufall, gültig 600 s,
  einmal verwendbar. Den Client und sein Geheimnis liest `braind` aus der Konfiguration (Abschnitt 10.1), nie aus einer
  Anfrage.
- Nach dem Rückruf fragt `braind` `GET /api/v1/user` mit dem Token der Person. Der Anmeldename wird zur Kennung der Person,
  wenn er nach Kleinschreibung (nur ASCII) der Form `^[a-z0-9][a-z0-9._-]{0,63}$` folgt und nicht mit `ps_`, `ft_` oder
  `eh_` beginnt (Vertrag 9, Abschnitt 3). Sonst endet die Anmeldung mit 403 `braind.konto_form`.
- Das Pseudonym der Person fragt `braind` bei der Stelle (Vertrag 9, Abschnitt 2: Eigentümer ist die Stelle). Ist die
  Stelle stumm, endet die Anmeldung mit 503 `braind.stelle_stumm`. `braind` bildet nie selbst ein Pseudonym.
- **Sitzung.** `braind` setzt das Cookie `braind_sitzung` mit 32 Byte Zufall (Base64url), `HttpOnly`, `Secure`,
  `SameSite=Strict`, `Path=/`, ohne `Domain`. Die Sitzung gilt höchstens 12 Stunden und endet nach 60 Minuten ohne Anfrage.
- **Token nur im Speicher (V).** Das Zugriffstoken der Person liegt nur im Speicher von `braind`, nie auf der Platte, nie in
  einer Protokollzeile, nie in einer Antwort. Ein Neustart beendet alle Sitzungen. Ein abgelaufenes Token frischt `braind`
  mit dem Auffrischtoken auf; lehnt Forgejo ab, ist die Antwort 401 `braind.anmeldung_abgelaufen` und die Sitzung endet.
- **CSRF.** Jede Anfrage außer `GET` braucht den Kopf `X-Braind-Csrf` mit dem Wert aus `GET /ich`, verglichen in konstanter
  Zeit, und einen Kopf `Origin` gleich dem konfigurierten Ursprung. Sonst 403 `braind.csrf`.

### 3.2 Was die Person ausmacht (V)

Je Anfrage hat `braind` aus der Sitzung genau diese Werte: das Token, die Kennung, das Pseudonym. Daraus folgen:

- **Gruppen:** die Gruppen der Firmenvorgabe, in deren `mitglieder` das Pseudonym steht (Vertrag `regelebenen`).
- **Leseklasse:** nur `datentor::person::Personen::leseklasse` nach P4. `braind` rechnet sie nie nach. Ohne Leseklasse
  antwortet jede Wissensroute 403 `braind.person_ohne_leseklasse` (P2, fail closed; es gibt keine Vorgabe-Leseklasse).
- **Rolle Admin:** nur aus der Liste `admins` der Firmenvorgabe (`rollen` spiegelt sie, Abschnitt 10.3). `braind` fragt
  die Liste bei jeder Anfrage, die die Rolle braucht; ein Entzug gilt sofort, auch in laufenden Sitzungen. Forgejo-Rechte
  machen niemanden zum Admin dieses Dienstes.
- Kein Wert kommt aus der Anfrage. Ein Feld `person`, `pseudonym`, `gruppen`, `leseklasse` oder `rolle` in einem Körper
  macht die Anfrage ungültig (400 `braind.anfrage_ungueltig`).

### 3.3 Rechte je Raum aus Forgejo (A2, Befund 0r)

Ein Raum ist ein Repository in Forgejo. Die Rolle der Person je Raum kommt aus `GET /api/v1/user/repos` mit ihrem Token,
Feld `permissions`:

| `permissions` | Rolle |
|---|---|
| `admin` ist genau `true` | `admin` |
| sonst `push` ist genau `true` | `schreiben` |
| sonst `pull` ist genau `true` | `lesen` |
| sonst, auch wenn `permissions` fehlt, kein Objekt ist oder ein Wert ein Text wie `"true"` ist | keine Rolle |

- Nur ein ausdrückliches `true` gibt ein Recht (V, aus dem Befund 0r). Ein Raum ohne Rolle existiert für die Person nicht.
- Die Liste gilt höchstens 60 s je Person. Ein Ereignis aus Forgejo (Abschnitt 6.6) verwirft sie für den Raum sofort.
- Jede Lese- und jede Schreibanfrage an Forgejo läuft mit dem Token der Person, nie mit einem Dienstkonto. Forgejo prüft so
  ein zweites Mal. Ein Dienstkonto hat `braind` nur für das Lesen der Indizes der Suche (Abschnitt 9) und nie für eine Route.
- Ist Forgejo stumm, antwortet jede Route, die eine Rolle braucht, 503 `braind.forgejo_stumm`. Eine Liste aus einem
  abgelaufenen Zwischenspeicher gilt nicht.

## 4. Rechte auf jeder Wissensroute (A05, A34, A49)

### 4.1 Die Regel R (V)

Eine Einheit (Notiz oder hochgeladene Datei mit ihrer Begleitnotiz) wird nur ausgegeben, wenn alle drei gelten:

1. **R1, Raum:** Die Person hat im Raum der Einheit eine Rolle (Abschnitt 3.3).
2. **R2, Person:** Ohne Modell, also beim Lesen im Browser, gibt `lesen_person` (P7) `frei`. Mit Modell, also im Chat,
   gibt `darf_person` mit der Route des Chats `frei`. Route und Person müssen beide zulassen; es gilt der strengere Wert.
3. **R3, Boden der Cloud (V):** Im Chat über eine Route der Art `cloud` geht keine Einheit mit Kunde und keine Einheit der
   höchsten Klasse an das Modell, auch wenn eine Freigabe je Kunde aus Vertrag 3 (D11) sie zuließe. Grund: A34 und die
   Vorgabe „Kundendaten gehen nie an ein Cloud-Modell“. Dieser Boden ist strenger als Vertrag 3 und lockert ihn nie (F4).

Klasse und Kunde der Einheit sind die Felder `datenklasse` und `kunde` ihres Frontmatters, gelesen wie in Vertrag 4
(„Suche mit Tor“, Schritt 2): fehlt `datenklasse` oder ist es `null`, gilt die Vorgabestufe; ein leerer Text, eine unbekannte
Klasse oder ein Wert, der kein Text ist, sperrt (`einheit-ohne-klasse`). Ein `kunde`, der da ist, aber kein Schlüssel ist,
sperrt auf jedem Weg. Ab M3 gilt statt des rohen Werts die gespeicherte wirksame Klasse aus Vertrag 4, Abschnitt „Ab M3“.
Ist die Vorgabestufe die höchste Klasse, geht eine Notiz ohne `datenklasse` und ohne `kunde` im Chat an kein Modell (D7 aus
Vertrag 3, `kunde-fehlt`); im Browser liest sie, wer die höchste Leseklasse hat.

`status` und `abgeloest_durch` stehen ebenfalls im Frontmatter. `status` ist ein Text; fehlt er, gilt `aktiv`. `abgeloest_durch`
ist eine Liste in Flow-JSON-Form von Objekten `{"raum", "pfad"}`, also `abgeloest_durch: [{"raum": "r-eins", "pfad": "a/neu.md"}]`;
fehlt sie, ist die Liste leer. Ein Wert in anderer Form zählt als nicht vorhanden.

#### 4.1.1 Kopf einer Notiz (Nachtrag 22.12.2026)

- **Byte Order Marks (V).** Byte Order Marks und Leerzeilen vor dem Kopf zählen nicht, auch mehrere. Lesen und Schreiben teilen
  den Kopf mit derselben Funktion.
- **Unlesbarer Kopf sperrt (V).** Beginnt der Text nach Byte Order Marks und Leerraum mit `---` und lässt sich dieser Kopf nicht
  lesen (kein Ende, oder die erste Zeile ist kein `schluessel: wert`), sind Klasse und Kunde unbekannt. Es gilt nie die
  Vorgabestufe; die Einheit ist auf jedem Weg gesperrt (`einheit-ohne-klasse`). Ein geschlossener Kopf nur aus Kommentaren und
  Leerzeilen hat kein Feld und sperrt nicht; was hinter ihm steht, prüft dieselbe Regel.
- **Text nach dem Kopf (V).** Der Text direkt nach dem Kopf darf nicht mit `---` beginnen, auch nicht nach Leerzeilen und auch
  nicht als Trennlinie; sonst ist die Notiz gesperrt. Abhilfe: eine Textzeile davor.
- **Antwort (V).** `GET /notiz` antwortet wie bei jeder gesperrten Notiz mit 404 `braind.nicht_gefunden`; die Zeile
  `braind.zugriff` trägt `gesperrt: 1`. Das Werkzeug `lesen` im Chat antwortet wie bei der Notiz eines anderen Kunden: „nicht
  gefunden“, ohne das Ereignis `gesperrt`, denn die Notiz kann einem anderen Kunden gehören. Der Admin sieht im Protokoll die
  Zeile `ausgabe.gesperrt` mit dem Grund `einheit-ohne-klasse`, der Route und der Kennung der Unterhaltung, ohne Pfad und ohne
  Inhalt (Abschnitt 5.2).
- **Suche.** Der Such-Prozess liest den Kopf selbst, und `braind` prüft R mit den Feldern des Treffers. Darum gilt die Regel auch
  dort: Eine Notiz mit unlesbarem Kopf gehört in keinen Korpus, ist kein Treffer und kein Nachfolger und zählt nicht in `gesperrt`.
- **Doppelte Felder.** Unverändert gilt die letzte Zeile eines Feldes.
- **Reparatur.** `braind` ändert eine Notiz mit unlesbarem Kopf nicht (404). Wer im Raum schreiben darf, berichtigt sie in Forgejo.
- **Bestand nach dem Einspielen.** Ein Neustart von `braind` genügt; neu eingelesen oder neu gebaut wird nichts. `braind` liest
  Notizen bei jedem Zugriff aus Forgejo und hält keine Klasse. Die Such-Prozesse starten mit `braind`, lesen die Notizen dann neu
  und halten Klasse und Kunde nur im Speicher; die Datenbanken der Vektoren tragen keines der beiden Felder. Befehl auf dem
  Server, mit dem Namen der eingerichteten Dienstdatei: `systemctl restart <dienst-von-braind>`. Eine Notiz, die ein anderes
  Werkzeug nach der falsch gelesenen Klasse in den Ordner einer Stufe gelegt hat, bleibt dort liegen; ihre Ausgabe sperrt R
  nach dem Neustart trotzdem.
- **Fälle.** `kopf-bom-behaelt-kunde`, `kopf-offen-sperrt`, `kopf-ohne-feldzeile-sperrt` und `kopf-weiterer-block-sperrt`. Eine Notiz mit dem Feld `roh` steht dort
  mit ihren ganzen Bytes; Felder und Text liest jeder Prüfer aus `roh`. `kopf-formen.json` nennt je Form, ob der Kopf sperrt;
  die Tests von `braind` und `rangkern` und die Referenz lesen dieselbe Datei, damit alle drei gleich entscheiden.

### 4.2 Jede Ausgabe einzeln (A05, A34)

`braind` prüft R für **jede** Ausgabe einer Einheit gesondert, mit derselben Person und im Chat mit derselben Route:

- für den Treffer einer Suche, seinen Titel, Pfad und Auszug;
- für ein Zitat und für jede Quelle im Ereignis `quellen` des Chats;
- für jeden Verweis auf einen Nachfolger (`abgeloest_durch`). Ein Nachfolger ist eine eigene Einheit. Ein gesperrter
  Nachfolger erscheint nicht, auch nicht als Pfad. Bleibt keiner, fehlt das Feld; `status` bleibt.
- für jeden Verweis zwischen Notizen (Rückverweise, Wikilinks), wo eine Route Verweise ausgibt.

Eine gesperrte Einheit gibt nichts her: keinen Titel, keinen Pfad, keinen Auszug, keinen Raum, keinen Kunden, keine
Klasse, keinen Grund. Das gilt für die Antwort an den Browser und für alles, was an ein Modell geht.

### 4.3 Hinweis auf gesperrte Treffer (A49)

- Die Option `hinweis_gesperrt` der Konfiguration hat die Werte `zahl` (Vorgabe), `nie_kundendaten` und `aus`.
- Bei `zahl` trägt eine Antwort der Suche und das Ereignis `gesperrt` des Chats die Zahl der Treffer, die R2 oder R3 unter
  den ersten `k` gesperrt hat, wie `gesperrt` in Vertrag 4. Bei `nie_kundendaten` zählt eine Einheit mit Kunde nicht mit.
  Bei `aus` fehlt die Zahl ganz: In der Antwort der Suche ist `gesperrt` dann `null`, das Ereignis `gesperrt` entfällt.
- **Was R1 sperrt, zählt nie (V).** Ein Raum ohne Rolle existiert für die Person nicht. Eine Zahl dazu würde verraten, dass
  es ihn gibt.
- Die Zahl geht an die Person und, im Chat, an das Modell. Grund, Klasse und Kunde gehen nie mit. Das Modell bekommt die Zahl
  immer ohne die Einheiten mit Kunde, auch bei `zahl`; bei `aus` bekommt es keine.

## 5. Betrieb, Protokoll und Personenbezug

### 5.1 Betriebsschalter (Befund 43)

- Die Konfiguration trägt `betrieb` mit den Werten `werkbank`, `angebunden` und `aus` (F2: in Vertrag 2 als `vault.betrieb`).
  Fehlt der Wert oder ist er unbekannt, gilt `aus`.
- Bei `aus` antwortet jede Route, auch `/gesund`, 503 `braind.betrieb_aus`. `braind` startet dann keinen Such-Prozess und
  keinen Modellweg, fragt weder Forgejo noch die Stelle und schreibt keine Zeile. Laufende Such-Prozesse beendet es.
- Der Schalter wirkt auf alle Wege zugleich: Browser, Chat, Hochladen, Suche und die Ereignisse aus Forgejo. Der frühere
  Dienst sperrte CLI und MCP, aber nicht den Suchdienst eines Raums; das darf hier nicht vorkommen.
- `braind` liest den Schalter beim Start und bei jeder Änderung der Datei (Abschnitt 10.2). Ein Wechsel auf `aus` gilt
  für jede Anfrage, die danach ankommt. Ein Wechsel weg von `aus` braucht einen Neustart.
- `angebunden` verhält sich für jede Route wie `werkbank`. Die Quelle der Suche ist dann eine fremde Lösung hinter dem
  Such-Prozess (Abschnitt 9); Stelle, Klassen, Routen und Zähler gelten unverändert.

### 5.2 Protokollzeile `braind.zugriff` (A102, A104, A12)

Jede Anfrage an eine Route aus Abschnitt 6, außer `/gesund`, schreibt vor dem Absenden der Antwort genau eine Zeile nach
Vertrag 5, Fassung 2, Quelle `brain` (Datei `brain-<JJJJ-MM>.jsonl`, gemeinsame Kette mit der Suche):

```
{"aktionsname":"braind.zugriff","anzahl":3,"ergebnis":"geliefert","fassung":2,"gesperrt":1,"handelnd":"ps_0123456789abcdef0123456789abcdef","status":200,"vorher":"<64 hex>","weg":"suche","zeit":"2026-12-16T00:00:00.000Z"}
```

| Feld | Wert |
|---|---|
| `aktionsname` | genau `braind.zugriff` |
| `anzahl` | Zahl der ausgegebenen Einheiten, 0 bis 4294967295 |
| `ergebnis` | `geliefert` bei Status 200 bis 299, sonst `abgelehnt` |
| `fassung` | genau `2` |
| `gesperrt` | Zahl der Einheiten, die R2 oder R3 gesperrt hat, 0 bis 4294967295; unabhängig von `hinweis_gesperrt` |
| `handelnd` | Pseudonym der Person oder `null` ohne Sitzung |
| `status` | der HTTP-Status der Antwort, 100 bis 599 |
| `weg` | Schlüssel der Route aus Abschnitt 6 (Spalte „Weg“), Form wie in Vertrag 5 |
| `vorher`, `zeit` | wie in Vertrag 5, Abschnitt 1 |

- **Anzahl bei Ablehnung.** Bei `ergebnis: abgelehnt` ist `anzahl` immer 0.
- **Geschlossene Form.** Genau diese zehn Felder. Kein Pfad, kein Titel, kein Raum, kein Kunde, kein Anfragetext, keine
  Kennung und kein Anmeldename (A104, A12). Ein Raumname kann einen Kunden oder eine Person nennen, darum fehlt er.
- **Zeile vor Antwort (V).** Schlägt das Schreiben fehl, ist die Antwort 503 `braind.protokoll` ohne Inhalt. Eine Ausgabe
  bleibt nie unprotokolliert.
- Im Chat schreibt `braind` zusätzlich die Zeilen `ausgabe.gesperrt` nach Vertrag 5, Abschnitt 1, mit der Route des Chats
  und der Kennung der Unterhaltung als `sitzung`, nach den Regeln von Vertrag 4, Abschnitt „Protokollzeile“.
- Schreiben, Senken und Freigaben protokollieren Schreibtor und Stelle nach ihren eigenen Verträgen. `braind` schreibt
  dafür keine zweite Zeile außer `braind.zugriff`.
- Die Art `braind.zugriff` steht noch nicht im Register von Vertrag 5. Bis zum Eintrag lehnt `kette` sie als `form_falsch`
  ab; der Eintrag ist eine Vorbedingung des Baus (Abschnitt 14, Bedarf 1).

### 5.3 Personenbezug (Vertrag 9)

- `braind` speichert nichts zu einer Person auf der Platte. Im Speicher hält es je Sitzung Token, Kennung und Pseudonym und
  je Pseudonym das Fenster der Rate. Ein Neustart löscht alles.
- Der Verlauf eines Chats liegt nur im Browser der Person. `braind` hält eine Unterhaltung nur, solange ihre Anfrage läuft,
  und einen Vorschlag nur bis zu seiner Frist (Abschnitt 8.4).
- Auskunft und Löschen je Person laufen über die Stelle (Vertrag 9). `braind` braucht dafür keine eigene Route; seine
  einzige Spur im Protokoll ist das Pseudonym in `handelnd`.
- Notizen und Dateien, die eine Person schreibt, tragen in Forgejo ihren Commit-Autor. Das ist Sache von Forgejo und der
  Aufbewahrung der Räume, nicht dieses Vertrags (F5).

## 6. Routen

Alle Körper sind JSON außer beim Hochladen. Die Formen stehen in `braind.schema.json` unter `$defs.<Weg>.anfrage` und
`$defs.<Weg>.antwort`. „S“ heißt: Sitzung nötig. „C“ heißt: Sitzung und CSRF nötig (Abschnitt 3.1). Jeder Weg prüft in
dieser Reihenfolge, der erste Fehler bestimmt die Antwort:

1. Betrieb (`braind.betrieb_aus`), 2. Rahmen und Grenzen (Abschnitt 2), 3. Weg bekannt (404 `braind.weg_unbekannt`,
405 `braind.methode`), 4. Sitzung (401 `braind.anmeldung_fehlt`), 5. CSRF, 6. Rate, 7. Form des Körpers (400),
8. Leseklasse (403 `braind.person_ohne_leseklasse`), 9. Rolle im Raum (404 oder 403), 10. der Weg selbst.

### 6.1 Ohne Sitzung

| Methode und Pfad | Weg | Antwort |
|---|---|---|
| `GET /gesund` | – | 200 `{"betrieb": "werkbank"|"angebunden", "fassung": 1}`; bei `aus` 503 |
| `GET /anmelden` | `anmelden` | 302 zu Forgejo mit `state` und `code_challenge` |
| `GET /anmelden/rueckruf?code=…&state=…` | `anmelden` | 302 nach `/` mit Cookie; 400 `braind.zustand_unbekannt`, 403 `braind.konto_form`, 502 `braind.forgejo_fehler`, 503 `braind.stelle_stumm` |
| `POST /ereignis/forgejo` | `ereignis` | Abschnitt 6.6 |

### 6.2 Person und Räume

| Methode und Pfad | Auth | Weg | Antwort |
|---|---|---|---|
| `POST /abmelden` | C | `abmelden` | 204, Cookie gelöscht, Token verworfen |
| `GET /ich` | S | `ich` | `{"pseudonym", "kennung", "leseklasse", "admin", "csrf"}`; `leseklasse` ist `null`, wenn die Person keine hat |
| `GET /raeume` | S | `raeume` | `{"raeume": [{"raum", "rolle"}]}`, nur Räume mit Rolle, sortiert nach `raum` |

`GET /ich` geht auch ohne Leseklasse, damit die Oberfläche den Grund zeigen kann. Es ist die einzige Wissensroute dieser
Art und gibt keinen Inhalt.

### 6.3 Suche und Lesen

| Methode und Pfad | Auth | Weg | Antwort |
|---|---|---|---|
| `GET /suche?q=…&k=…&raum=…` | S | `suche` | `{"treffer": [...], "gesperrt": n|null, "rueckfall": bool}`, mit LLM-Sortierung dazu `"sortierung": {"sortiert", "grund"}` (Abschnitt 9, Nachtrag 18.12.2026) |
| `GET /notiz/<raum>/<pfad>` | S | `notiz.lesen` | `{"raum", "pfad", "inhalt", "sha256", "klasse", "kunde", "status", "abgeloest_durch"}` |
| `GET /datei/<raum>/<pfad>` | S | `datei.lesen` | die Datei mit ihrem `Content-Type`, `Content-Disposition: attachment` |

- `q` ist Pflicht, 1 bis 1 024 Byte UTF-8. `raum` ist optional und darf mehrfach stehen; ein Raum ohne Rolle wird still
  übergangen, wie ein Raum, den es nicht gibt. Ohne `raum` gelten alle Räume mit Rolle.
- Ein Treffer hat `raum`, `pfad`, `titel`, `auszug`, `klasse`, `kunde`, `status` und optional `abgeloest_durch` (Liste von
  `{"raum", "pfad"}`). Die Reihenfolge ist die des Rangkerns nach Abschnitt 9; ist die LLM-Sortierung an, gilt für die
  ersten Treffer die Reihenfolge der Route (Abschnitt 9, Nachtrag 18.12.2026).
- `<pfad>` folgt der Form von `ziel` aus `schreibtor` 3.1 (bei `datei` mit beliebiger Endung aus der Liste in 6.4).
  Ein Pfad außerhalb dieser Form ist 404 `braind.nicht_gefunden`, nicht 400; so verrät die Form nichts.
- `GET /notiz` liest über Forgejo mit dem Token der Person (`GET /api/v1/repos/{owner}/{repo}/contents/{pfad}`). `sha256`
  ist der Wert über die Rohbytes der Notiz, den das Schreibtor als `vorher_sha256` erwartet.

### 6.4 Schreiben und Hochladen (A58, A37, `schreibtor`)

| Methode und Pfad | Auth | Weg | Antwort |
|---|---|---|---|
| `POST /notiz/<raum>` | C | `notiz.anlegen` | 201 `{"raum", "pfad", "klasse", "kunde", "sha256"}` |
| `PUT /notiz/<raum>/<pfad>` | C | `notiz.aendern` | 200 wie oben; 409 `braind.stand_veraltet` |
| `POST /klasse/<raum>/<pfad>` | C | `klasse.setzen` | 200 wie oben; 202 `{"freigabe": {"kennung", "stand"}}` |
| `PUT /datei/<raum>/<pfad>?klasse=…&kunde=…&grund=…` | C | `hochladen` | 201 `{"raum", "pfad", "begleitnotiz", "klasse", "kunde"}` |
| `GET /freigabe/<kennung>` | S | `freigabe.stand` | `{"kennung", "stand"}`, `stand` aus der Stelle |
| `POST /freigabe/<kennung>/einloesen` | C | `freigabe.einloesen` | wie `klasse.setzen` nach der Freigabe |

Abschnitt 7 regelt den Weg. Das Hochladen nimmt den Körper roh; die Metadaten stehen in der Abfrage, prozentkodiert in UTF-8.
Erlaubt sind die Endungen `png`, `jpg`, `jpeg`, `gif`, `webp`, `pdf`, `mp3`, `m4a`, `wav`, `mp4`, `mov`, `docx`, `xlsx` und
`pptx`, jeweils mit passenden ersten Bytes (Tabelle in `braind.schema.json`, `$defs.dateiarten`). Eine andere Endung oder
abweichende erste Bytes ergeben 415 `braind.dateiart`. `svg` und `heic` des früheren Dienstes fallen weg: SVG trägt Skript,
HEIC hat keine feste Signatur in den ersten Bytes (F6).

### 6.5 Chat (A13, A34, A38, A53)

| Methode und Pfad | Auth | Weg | Antwort |
|---|---|---|---|
| `GET /chat/routen` | S | `chat.routen` | `{"routen": [{"route", "art", "klasse", "modell"}]}`, nur Routen der Registry (Abschnitt 8.1) |
| `POST /chat` | C | `chat` | `text/event-stream`, Ereignisse in Abschnitt 8.3 |
| `POST /chat/vorschlag/<kennung>/bestaetigen` | C | `vorschlag.bestaetigen` | wie `klasse.setzen` (Abschnitt 8.4) |
| `POST /chat/vorschlag/<kennung>/verwerfen` | C | `vorschlag.verwerfen` | 204 |

### 6.6 Betrieb und Ereignisse

| Methode und Pfad | Auth | Weg | Antwort |
|---|---|---|---|
| `GET /diagnose` | S, Admin | `diagnose` | `{"betrieb", "suche": [{"stufe", "erreichbar", "rueckfall"}], "modellweg": [{"route", "erreichbar"}]}` |
| `POST /ereignis/forgejo` | Signatur | `ereignis` | 204; 401 `braind.signatur` |

- `GET /diagnose` ohne Admin ist 403 `braind.admin_fehlt`. `rueckfall` zählt die Antworten der Suche mit `fallback: true`
  seit dem Start (A125). Der Rückfall erscheint nur über `fallback` der Suche, nie über `stderr`.
- `POST /ereignis/forgejo` prüft HMAC-SHA256 über den rohen Körper mit dem Geheimnis aus der Konfiguration. Die Signatur
  steht in `X-Forgejo-Signature` als 64 kleine Hexziffern. Fehlt sie, ist sie nicht ASCII, hat sie eine andere Form oder
  passt sie nicht, ist die Antwort 401 `braind.signatur`, nie 500 (Befund 86). Ein leeres Geheimnis ist ein Ladefehler beim
  Start, keine immer offene Tür. Ein gültiges Ereignis verwirft die Rechte des Raums im Zwischenspeicher. Inhalt nimmt
  `braind` aus dem Ereignis nicht an; es liest immer neu über Forgejo.

## 7. Schreibweg über das Schreibtor (E6, E7, A37, A58)

- **Ein Tor (V).** `braind` ruft für jedes Anlegen, Ändern, Umklassieren und Hochladen das Schreibtor mit
  `kontext.herkunft = mensch`, `sitzung = null`, `route = null` und `person` = Pseudonym der Person. Die `lage` liest es im
  Augenblick der Anfrage (Bestand über Forgejo, Ortsklasse, Kennzeichen, Erkennung). Felder der Anfrage, die das Tor
  verbietet (`herkunft`, `route`, `sitzung`, `freigabe`, `werkzeug`, `datenklasse`), lehnt schon `braind` mit 400 ab.
  Die Einstellungen des Aufrufs (`vorgabe`) gibt `braind` dem Tor bei jedem Aufruf mit, nie eine Kopie vom Start (10.3). Aus
  demselben Stand nimmt es den Block `schreiben` der Admins (Regeln, `vorbelegung_mensch`) und die Ortsklasse `lage.ort` aus der
  Liste `orte` (Vertrag 2, Fassung 3, Nachtrag 17.12.2026). Die Ortsklasse ist die höchste Klasse aller Einträge, deren Raum der
  Raum der Notiz ist und deren Ordner fehlt oder ein Ordner ihres Pfads ist. Fehlt der Block, gilt der fehlende Block des Tors;
  fehlt die Liste, hat kein Ort eine Klasse. Eine Datei, deren Block oder Liste die Form bricht, ist ungültig (Start 78, im
  Betrieb `aus`, 10.3); sie wird nie ohne den Block gelesen. Ein Objekt, das die Form von Vertrag `schreibtor`, Abschnitt 3.2
  oder 3.3, bricht, ist `braind.tor_abgelehnt`. alt (bis 17.12.2026): „Der Block `schreiben` und die Ortsklassen kennt Vertrag 2
  noch nicht: bis dahin gilt der Block als fehlend, und kein Ort hat eine Klasse.“
- **Rolle zuerst (V).** Ohne Rolle im Raum 404. Mit Rolle `lesen` 403 `braind.schreibrecht_fehlt`. Ein Pfad unter einem
  geschützten Ort (die Ablage der Quellen und die Sitzungsnotizen nach der Liste der Konfiguration) ist 403
  `braind.ziel_gesperrt`, wie das Tor mit `ziel-gesperrt`.
- **Antwort des Tors.** `schreiben`: `braind` schreibt über Forgejo mit dem Token der Person (`change_files`, ein Commit) und
  setzt `datenklasse` und `kunde` im Frontmatter auf die Werte des Tors. `abgelehnt`: 400 mit
  `braind.tor_<grund>`, Grund mit `_` statt `-`. `freigabe-noetig` mit `brain_senken`: weiter wie unten.
- **Senken durch den Menschen (E6).** `braind` fragt als Art `brain_mensch` mit dem Nachweis der Person `mcp.anfragen` für
  Server `brain` und Werkzeug `brain_senken`. Antwortet die Stelle `ohne_freigabe`, ruft `braind` das Tor ein zweites Mal
  mit `freigabe` und `entscheidend` aus der Antwort und schreibt. Antwortet sie `offen`, ist die Antwort 202 mit der
  Kennung der Anfrage. Die zweite Person erteilt in der Oberfläche der Stelle, nicht über `braind`. Danach löst die erste
  Person mit `POST /freigabe/<kennung>/einloesen` ein; `braind` fragt `mcp.einloesen` und ruft das Tor zum zweiten Mal.
- **Hochladen ohne Modellchat (A58, V).** Das Hochladen ruft kein Modell und keinen Modellweg auf, auch nicht für die
  Erkennung oder die Klasse. Die Erkennung des Inhalts (`lage.erkannt`) ist beim Hochladen leer; eine Datei, die keine Notiz
  ist, hat keinen Text für sie. Die Klasse ist `auto` oder die Wahl der Person (A37); `auto` ergibt im Tor die Ortsklasse,
  ohne Ortsklasse die Vorgabestufe. Neben die Datei legt `braind` eine Begleitnotiz `<pfad>.md` mit `datenklasse` und
  `kunde`; sie ist die Einheit für Suche und Rechte. Datei und Begleitnotiz gehen in einem Commit.
- **Begleitnotiz nur über das Hochladen.** Eine Notiz der Form `<datei>.md`, deren `<datei>` eine erlaubte Endung hat
  (Abschnitt 6.4, ohne Rücksicht auf Groß- und Kleinschreibung), legt nur das Hochladen an. `notiz.anlegen` lehnt sie vor
  dem Tor mit `braind.ziel_gesperrt` ab. Sonst setzte eine neue Notiz die Klasse einer vorhandenen Datei ohne
  Begleitnotiz, und das Tor sähe darin kein Senken. Die Klasse einer solchen Datei ändert `klasse.setzen` an ihrer
  Begleitnotiz, sobald es eine gibt.
- **Begleitnotiz nicht lesbar.** Antwortet Forgejo beim Lesen der Begleitnotiz mit 403, gilt die Datei als nicht vorhanden
  (404 `braind.nicht_gefunden`) und nicht als Datei ohne Begleitnotiz mit der Vorgabestufe (fail closed).
- **Stand.** `notiz.aendern` und `klasse.setzen` brauchen `vorher_sha256`. Weicht der Bestand ab, ist die Antwort 409
  `braind.stand_veraltet` ohne Inhalt des Bestands. Einen Zusammenführer gibt es in Fassung 1 nicht.

## 8. Chat (A13, A34, A38, A53)

### 8.1 Registry und Modellweg (A13)

- Der Chat bietet genau die Routen der Vorgabe (Vertrag 2), die in der Registry der Konfiguration (`chat.routen`) mit
  einem Modell stehen und deren Modell nach `modellwahl` Abschnitt 4 wählbar ist. Es gibt keine Vorgaberoute.
- Eine Anfrage nennt die Route (`route`). Fehlt sie, ist die Antwort 400 `braind.anfrage_ungueltig`. Steht sie nicht in der
  Registry, ist die Antwort 404 `braind.route_unbekannt`. Ist die Route in der Vorgabe ohne Klasse, gilt D3 und die Antwort
  ist 503 `braind.route_ohne_klasse`.
- Jeder Modellaufruf geht über einen Modellweg nach Vertrag 8, den `braind` je Route startet (Betriebsart `openai-lokal`
  für lokale Routen; für Cloud-Routen die Betriebsart, die Vertrag 7 für die Route nennt). `--sitzung` ist ein fester
  Schlüssel je Route (`braind-<route>`), `--route` die Route. Den Schlüssel des Ziels setzt der Modellweg ein; `braind`
  kennt ihn nie.
- **Kein Rückfall (V).** Ist der Modellweg der Route stumm oder antwortet das Ziel mit einem Fehler, endet der Chat mit dem
  Ereignis `fehler` (`braind.modellweg_stumm` oder `braind.modell_fehler`) und `ende`. `braind` versucht nie eine andere
  Route, ein anderes Modell oder einen anderen Anbieter.
- Am Rechner muss es kein Programm eines Anbieters geben. `braind` startet keinen Harness.

### 8.2 Was das Modell sieht (A34, A53)

- Eine Unterhaltung ist an genau eine Route und genau einen Kunden gebunden (`kunde`: Schlüssel oder `null`). Den Kunden
  nennt die Anfrage. Die Person muss den Kunden auf der Route erreichen dürfen (D7 bis D11 der Route), sonst 404
  `braind.nicht_gefunden`.
- Werkzeuge des Modells sind nur `suche` und `lesen`. `braind` führt sie aus und gibt dem Modell nur Einheiten, für die R
  mit der Route des Chats `frei` gibt und deren Kunde der Kunde der Unterhaltung oder `null` ist. Einheiten eines anderen
  Kunden kommen nie in den Kontext und zählen nicht als gesperrt; sie gehören zu einem anderen Kundenraum (A53).
- Der Verlauf kommt mit jeder Anfrage aus dem Browser. `braind` hält keine Treffer, Kontexte oder Zwischenspeicher über das
  Ende einer Anfrage hinaus. Ein Wechsel des Kunden ist eine neue Unterhaltung ohne Übertrag.
- Notizinhalt geht als Daten an das Modell, eingeschlossen in einen Block, den der Systemtext als Daten erklärt. Das ist
  eine Hilfe gegen eingeschleuste Anweisungen, keine Grenze. Die Grenze ist R: Was R sperrt, erreicht das Modell nie.

### 8.3 Ereignisse

`text/event-stream`, je Ereignis eine Zeile `event:` und eine Zeile `data:` mit JSON:

| Ereignis | `data` |
|---|---|
| `route` | `{"route", "modell", "unterhaltung"}` (Kennung `u-` und 32 kleine Hexziffern) |
| `text` | `{"text"}` |
| `werkzeug` | `{"name": "suche"|"lesen"}` ohne Argumente |
| `quellen` | `{"quellen": [{"raum", "pfad", "titel"}]}`, nur Einheiten, die R für Person und Route freigibt |
| `gesperrt` | `{"anzahl"}`, nur bei `hinweis_gesperrt` ungleich `aus` und `anzahl` größer 0 |
| `vorschlag` | `{"kennung", "raum", "pfad", "klasse", "kunde", "klasse_alt", "gueltig_s"}` (Abschnitt 8.4) |
| `fehler` | `{"fehler": "<code>"}` |
| `ende` | `{"grund": "fertig"|"max_runden"|"max_zeit"|"fehler"}` |

### 8.4 Klasse per Chat erst nach bestätigter Freigabe (A38)

- Das Modell hat kein Werkzeug, das schreibt. Es hat nur das Werkzeug `klasse_vorschlagen` mit `raum`, `pfad`, `klasse`,
  `kunde` und `grund`. Fehlt `kunde`, bleibt der Kunde der Notiz; erst ein ausdrückliches `null` entfernt ihn. `braind`
  prüft es wie `klasse.setzen` mit dem Schreibtor, schreibt aber nichts. Daraus wird das
  Ereignis `vorschlag` mit einer Kennung (`vs-` und 32 kleine Hexziffern, Zufall), gültig 120 s, gebunden an das Pseudonym
  der Person und an den sha256 der Werte des Vorschlags samt `vorher_sha256`.
- Nur die Person selbst bestätigt, mit `POST /chat/vorschlag/<kennung>/bestaetigen` aus ihrer Sitzung mit CSRF. Danach
  läuft der Weg von `klasse.setzen` mit Herkunft `mensch` (Abschnitt 7). Senkt der Vorschlag, gelten Grund und die Pflicht
  zur zweiten Person der Stelle wie beim Menschen (Vertrag `schreibtor`, Abschnitt 2a, Punkt 6).
- Was das Modell in den Text schreibt („bestätigt“, eine Kennung, ein Befehl), bestätigt nichts. Kein Werkzeug und kein
  Ereignis des Modells erreicht eine Route. Eine fremde Sitzung, eine abgelaufene oder schon verwendete Kennung und
  geänderte Werte ergeben 404 `braind.nicht_gefunden`; die Klasse bleibt.
- Ist die Notiz im Chat nicht frei (R mit der Route des Chats gibt nicht `frei`, oder ihr Kunde ist nicht der des Chats),
  antwortet `klasse_vorschlagen` wie `lesen` mit „nicht gefunden“, und es entsteht kein Vorschlag. So verrät ein geratener Pfad
  dem Modell nicht, ob es die Notiz gibt. Ein Vorschlag zu einer Notiz, die die Person nicht lesen darf, wird ebenso verworfen
  und erscheint nicht.
- Lehnt das Schreibtor den Vorschlag bei dieser Prüfung ab (etwa ein Senken ohne `grund`), wird er verworfen und erscheint
  nicht; das Modell erhält `{"fehler": "das Schreibtor lehnt ab: <code>"}` mit dem Fehlercode von `klasse.setzen`. Verlangt
  das Tor die Freigabe `brain_senken`, erscheint der Vorschlag; die Freigabe folgt nach der Bestätigung (Abschnitt 7).
- Eine Person mit der Raumrolle `lesen` im Raum der Notiz bekommt keinen Vorschlag, denn ihre Bestätigung würde am fehlenden
  Schreibrecht scheitern: kein Ereignis `vorschlag`, der Strom bleibt 200, das Modell erhält `{"fehler": "kein Schreibrecht"}`.
  Eine Bestätigung ohne Vorschlag ist 404 `braind.nicht_gefunden`. Fall `chat-vorschlag-rolle-lesen`.

## 9. Suche je Klasse (Vertrag 4, Rangkern, A124, A125)

- **Ein Such-Prozess je Stufe (V).** Je Klasse der Vorgabe und für die Kundendaten je Kunde startet `braind` einen
  Such-Prozess `rangkern sitzung` mit einem Korpus, der nur Einheiten bis zu dieser Stufe enthält. Die IDF eines Prozesses
  kennt so keine höhere Klasse. Die Stufe einer Anfrage ist die Leseklasse der Person, im Chat der strengere Wert aus
  Leseklasse und Klasse der Route.
- **Zwei Kunden.** Darf eine Person zwei Kunden sehen, fragt `braind` die Stufe jedes Kunden getrennt und mischt mit RRF
  (`k` 15 wie der Rangkern), nie nach Score, weil jeder Prozess eigene IDF hat. Jeder Treffer nennt seinen Kunden. Der Chat
  fragt nur die Stufe seines Kunden (Abschnitt 8.2).
- **Nach der Suche wieder R (V).** `braind` prüft jeden Treffer und jeden Verweis eines Treffers erneut mit R (Abschnitt
  4), auch wenn die Stufe ihn schon ausgeschlossen hätte. Ein Fehler beim Aufbau eines Korpus darf so nie zu einer Ausgabe
  führen.
- **Bedarf an Vertrag 4.** Dafür braucht `braind` je Treffer `klasse`, `kunde` und `space`, und je Nachfolger dieselben
  Felder. Vertrag 4 gibt sie an einen Agenten nie. Der Nachtrag „Anfrage des Dienstes“ (Abschnitt 14, Bedarf 2) gibt sie nur
  auf einem Socket, dessen Peer das Programm `braind` ist.
- **Starter.** `braind` startet die Such-Prozesse wie Vertrag 1 den Such-Prozess je Sitzung: mit leerer Umgebung, unter
  Windows mit `SYSTEMROOT` (A124), unter macOS mit genau den gemessenen Variablen. Es beendet sie bei `betrieb: aus` und
  beim eigenen Ende.
- **Rückfall.** Antwortet ein Such-Prozess mit `fallback: true`, steht in der Antwort der Suche `rueckfall: true` und der
  Zähler der Diagnose steigt (A125). Antwortet er nicht, ist die Antwort 503 `braind.suche_stumm`; Treffer anderer Stufen
  ersetzen ihn nicht.

### 9.1 LLM-Sortierung hinter den Toren (Nachtrag 18.12.2026, A138)

Projektentscheid vom 17.12.2026: Die Suche darf ihre ersten Treffer durch eine Route der Registry
neu ordnen lassen. Die Sortierung läuft hinter den Toren: Die Route sieht nur Kandidaten, die sie sehen darf, und nie einen
Kandidaten eines Kunden. Die Option steht in Vertrag 2 (Fassung 3, Feld `llm_sortierung`), Vorgabe aus. alt: „Keine
LLM-Sortierung“ (Vertrag 4, Abschnitt „Nicht in diesem Vertrag“).

- **Option (V).** `llm_sortierung` nennt `an`, `route` (ein Schlüssel aus `routen`), `tiefe` (Vorgabe 30) und `frist_ms`
  (Vorgabe 8000). Die Route ist ein Eintrag der Registry (`chat.routen`): Das Modell kommt aus der Registry, nie aus der
  Option (A13, A29). Fehlt das Feld, steht `an: false` oder hat die Datei Fassung 1 oder 2, ordnet keine Route, und die
  Antwort hat kein Feld `sortierung`. Eine frische Installation (Erststart-Profil, Fassung 2) hat die Option also aus.
- **Kandidaten (V).** Kandidaten sind die ersten `tiefe` Treffer nach RRF, für die R mit der Weise der Anfrage `frei` gibt
  (Abschnitt 9). Gesperrte Treffer bleiben an ihrem Platz und zählen wie bisher (Abschnitt 4.3).
- **Tor vor dem Aufruf (V, fail closed).** In dieser Reihenfolge; jede Stufe, die greift, beendet die Prüfung:
  1. Fragt ein Chat mit einem Kunden (`kunde` nicht `null`), gibt es keinen Aufruf (`tor_kunde`).
  2. Trägt ein Kandidat einen Kunden (auch einen, der kein Text ist), hat er die höchste Klasse oder eine Klasse, die die
     Vorgabe nicht kennt, gibt es keinen Aufruf (`tor_kunde`). Ein Kandidat ohne Klasse hat die Vorgabestufe. Es geht kein
     Byte an die Route, auch nicht von den übrigen Kandidaten.
  3. Jeder übrige Kandidat braucht zwei Dinge: Die Klasse der Route reicht an seine Klasse heran (die Klassenregel der Zone
     der Route, A128; solange die Vorgabe keine Zonen kennt, ist die Klasse der Route diese Regel), und R mit der Route
     (`Weise::Chat` mit der Route und ohne Kunden, also `darf_person` samt Boden der Cloud) gibt `frei` (A34). Ein Kandidat,
     der eines davon nicht erfüllt, behält seinen Platz und geht nie an die Route. Eine Route ohne Klasse oder eine Route,
     die die Vorgabe nicht kennt, sieht keinen Kandidaten.
  4. Bleiben weniger als zwei Kandidaten für die Route, gibt es keinen Aufruf (`tor_route`, wenn einer ausgelassen wurde,
     sonst `zu_wenige`).
  5. Hat die Route keinen Modellweg oder steht sie nicht mehr in der Registry, gibt es keinen Aufruf (`route_fehlt`).
- **Was die Route sieht (V).** Eine Anfrage `POST /v1/chat/completions` über den Modellweg der Route (Abschnitt 8.1) mit
  zwei Nachrichten: dem Systemtext (Prompt v1 der Messung vom 19.11.2026) und der Frage mit den Kandidaten als
  `[<n>] Titel: <titel>` und dem Auszug (höchstens 1500 Zeichen), nummeriert ab 1. Kein Raum, kein Pfad, keine Klasse, kein
  Kunde, kein Status. Abweichung von der Messung (hergeleitet): Python sandte den Pfad und eine Passage; der Pfad entfällt
  hier, weil die Route nur Kennung, Titel und Auszug sehen soll.
- **Antwort (V).** Gültig ist nur eine Reihenfolge genau der Kandidaten: jede Nummer von 1 bis n genau einmal, getrennt
  durch Komma oder Leerraum; eckige Klammern um die Liste und ein Punkt am Ende sind erlaubt. Eine fremde oder doppelte
  Nummer, ein fehlender Kandidat oder anderer Text machen die Antwort ungültig (`antwort_ungueltig`). Die Kandidaten der
  Route nehmen dann ihre eigenen Plätze in der Reihenfolge der Route ein; danach stehen die gültigen vor den abgelösten
  (`status` `superseded`, `archived` oder `expired`), je Gruppe in der Reihenfolge der Route (wie gemessen, 30.09.2026:
  der Systemtext zeigt keinen Status).
- **Frist und Fehler (V).** Antwortet die Route nicht binnen `frist_ms` (`frist`), meldet der Modellweg einen Fehler
  (`fehler`) oder ist die Antwort ungültig, bleibt die Reihenfolge nach RRF. Ein Aufruf nach der Frist läuft im
  Hintergrund aus (höchstens 120 s, Abschnitt 8.1). Sind schon vier Aufrufe offen, gibt es keinen fünften (`belegt`).
  Kein Rückfall auf eine andere Route.
- **Sichtbar (V).** Ist die Option an, trägt die Antwort von `GET /suche` das Feld `"sortierung": {"sortiert": bool, "grund":
  code|null}`. `sortiert: true` mit `grund: null`: Die Route hat alle Kandidaten geordnet. `sortiert: true` mit `grund:
  "tor_route"`: Sie hat die Kandidaten geordnet, die sie sehen darf; die übrigen behielten ihren Platz. `sortiert: false`:
  Die Reihenfolge ist die nach RRF; `grund` ist einer von `tor_kunde`, `tor_route`, `zu_wenige`, `route_fehlt`, `belegt`,
  `frist`, `fehler`, `antwort_ungueltig`. Ist die Option aus, fehlt das Feld; die Form der übrigen Antwort bleibt.
- **Werte (V, begründet mit der Messung vom 19.11.2026).** `tiefe` 30: gemessen wurde die Stufe mit Tiefe 30; Tiefe 40
  fiel am 20.11.2026 durch (Top 5 −0,67 Fragen, Kosten je Suche +30 %). `frist_ms` 8000: Haiku 4.5 brauchte im Median 1,97
  bis 2,15 s je Frage, p90 2,27 bis 2,54 s, und 0 von 240 Aufrufen lagen über 8 s (Messung vom 19.11.2026,
  Abschnitt „Haiku 4.5 gegen Haiku 5.5“). Grenzen: `tiefe` 2 bis 50 (die Suche fragt je Stufe höchstens 50 Treffer),
  `frist_ms` 500 bis 60000.
- **Ein Modellweg je Route.** Chat und Sortierung teilen den Modellweg einer Route; `braind` startet keinen zweiten.
- **Fälle.** Die Fälle von A138 stehen als Tests in `crates/braind/src/suche/sortierung/tests.rs`, mit einer Attrappe der
  Route, die jede Anfrage mitschneidet: eigener Bestand (Aufruf, Rangliste nach der Antwort), Projekt eines Kunden (0
  Aufrufe, 0 Marker), frische Installation (aus), gemischte Liste, Klasse über der Route, Frist, Fehler, ungültige
  Antworten, `belegt`. Die Mutanten des Tors stehen im Mutationskatalog (Regel `R-SORTIERUNG-TOR`).

## 10. Konfiguration und Start

### 10.1 Aufruf

`braind --konfig <datei> --einstellungen <datei> --protokoll <ordner> [--adresse 127.0.0.1:<port>]`

Jede Option genau einmal, als zwei Argumente. Als Erstes schirmt sich `braind` mit `kernabbild::abschirmen` ab (wie
`bruecke`), dann liest es die Dateien. Ein Fehler vor der Bereitschaft endet mit einem Code und einem Exitcode:

| Exit | Code | Wann |
|---|---|---|
| 64 | `braind.aufruf` | Option fehlt, doppelt, unbekannt, Adresse nicht Loopback |
| 78 | `braind.konfig_ungueltig` | Konfiguration nicht nach `$defs.konfig`, leeres Geheimnis, Ursprung nicht `https://` |
| 78 | `braind.einstellungen_ungueltig` | Vorgabe nach Vertrag 2 oder `leseklassen` nach P0 ungültig; Herkunft der Datei nicht in Ordnung (Abschnitt 10.3) |
| 78 | `braind.protokoll_ordner` | Protokollordner fehlt oder ist kein Ordner |
| 5 | `braind.kernabbild` | Abschirmung abgelehnt |
| 69 | `braind.adresse_belegt` | Port belegt |

### 10.2 Konfiguration (`$defs.konfig`)

Geschlossene Form: `fassung` (1), `betrieb`, `ursprung` (der Ursprung der Oberfläche), `forgejo` (`basis`: die Adresse auf
der Loopback, `oeffentlich`: die Adresse, zu der der Browser für die Anmeldung geschickt wird, nur `https`, `client_id`,
`client_geheimnis_datei`, `ereignis_geheimnis_datei`), `stelle` (Pfad des Kanals), `chat` (`routen`: Liste von
`{"route", "modell"}`), `suche` (`rangkern`: Pfad des Programms, `stufen_ordner`), `socket_ordner` (der Ordner der Sockets der
Such-Prozesse und des Modellwegs), `modellweg` (`programm`: Pfad des Programms, `ziele`: Liste von `{"route", "ziel",
"schluessel_datei"}`, das Ziel jeder Route mit Modellweg nach Vertrag 8), `firmenvorgabe` (Pfad der Datei der Firmenvorgabe,
Abschnitt 10.3), `hinweis_gesperrt`, `geschuetzt` (Liste von
Pfadmustern), `teilen` (`zielraeume`, Abschnitt 18.1). Geheimnisse stehen nie in der Datei, nur Pfade zu Dateien mit Modus 0600 des Dienstkontos. Die Pfade der
Einstellungen und des Protokolls kommen aus dem Aufruf (`--einstellungen`, `--protokoll`), nicht aus der Datei.

**Nachtrag 17.12.2026 (Entscheid des Orchestrators, 17.12.2026, ergänzt nach dem Sicherheitsreview am selben Tag): Konto der Stelle und Nachweis `h1`.** `stelle` hat
drei Felder: `kanal` (Pfad des Kanals `stelle-brain-mensch.sock`), `uid` (Pflicht, 0 bis 4294967294) und
`schluessel_h1_bm` (wahlweise, absoluter Pfad). alt: „`stelle` (Pfad des Kanals)“ mit dem einzigen Feld `kanal`.

- `uid` ist das Konto der Stelle. `braind` erwartet diese uid am Server (`peerkanal`, Vertrag 6, Abschnitt 14.2) und als
  Eigentümer des Ordners des Kanals (`lstat`, ein Ordner, kein Link). Weicht der Eigentümer ab, ist jeder Aufruf
  `braind.stelle_stumm`, und kein Byte geht hinaus. Die uid kommt nie aus dem Eigentümer des Ordners. alt (Bau vom
  16.12.2026): Der Eigentümer des Ordners galt als Konto der Stelle.
- `schluessel_h1_bm` nennt die Schlüsseldatei des Nachweises `h1` von `braind` für `mcp.anfragen` (Vertrag 6, Abschnitt 6;
  Fassung 2, Abschnitt 5). Der Pfad kommt nur aus der Konfiguration, nie aus der Umgebung. `braind` liest die Datei wie die
  Stelle ihre eigene (`stelle::schluessel_h1`): eine einfache Datei, kein Link (`O_NOFOLLOW`), Eigentümer das eigene
  Konto, Modus genau 0600, genau 32 Byte. Fehlt der Schlüssel oder weicht etwas ab, gibt es keinen Nachweisgeber;
  `mcp.anfragen` bleibt dann stumm (`braind.stelle_stumm`), und der Start scheitert daran nicht. Kein Wert des Schlüssels
  oder eines Nachweises steht in einer Zeile oder einem Fehler. Die Stelle prüft diesen Nachweis nur mit ihrem eigenen
  Schlüssel für `brain_mensch` (`schluessel_h1_bm` ihrer Installationskonfiguration, Vertrag 6, Abschnitt 14.1, Punkt 3b).
  Das ist ein anderer Schlüssel als der der Brücke (`schluessel_h1`): `braind` kennt den Schlüssel der Brücke nicht, die
  Brücke nicht den von `braind`. Ein Nachweis mit dem Schlüssel der Brücke gilt bei `brain_mensch` nicht, einer mit dem
  Schlüssel von `braind` gilt bei keinem Vorgang von `mensch`. Damit gilt nur „angemeldet in `braind`“, kein Klick der
  Person (Restvertrauen). Entscheid des Orchestrators nach dem Sicherheitsreview, 17.12.2026; alt (Bau vom 17.12.2026
  vormittags): ein Schlüssel für beide.
- **E6 ist noch nicht erfüllt.** Die Pflicht zur zweiten Person beim Senken (E6) kann eine Firma noch nicht einstellen: Die
  Stelle liest die Blöcke `stelle` und `mcp.<server>.zweite_person` der Einstellungen nicht, und `braind` sendet
  `zweite_person` nie. Jede Senkung durch einen Menschen ist daher `ohne_freigabe`. Erfüllt ist E6 erst mit diesen Blöcken
  (Vertrag 2, Fassung 3; Vertrag 6, Fassung 2, Abschnitt 4.5).
- **Nachweis mit Zeit und Rahmen** (Nachtrag 17.12.2026, Befunde N1 und N2 des Sicherheitsreviews). `braind` setzt in jedem
  Rahmen `mcp.anfragen` das Feld `bis_ms` auf seine Uhrzeit plus 60 000 ms (`stelle::HANDELN_FENSTER_MS`) und signiert die
  Herausforderung, die `stelle::herausforderung_handeln` aus genau diesem Rahmen baut: `bis_ms`, `digest`, `frist_ms`, `nonce`,
  `sitzung`, `vorschau_sha256` und `zweite_person` (Vertrag 6, Fassung 2, Abschnitt 5, Nachtrag 17.12.2026). Ein Nachweis gilt
  so nach einem Neustart der Stelle nie wieder. Geht die Uhr von `braind` gegenüber der Stelle falsch, lehnt die Stelle ab.
- **Einrichtung.** Konto und Gruppe von `braind`, den Ordner des Kanals, die zwei Kopien von `schluessel_h1_bm` und die
  Einträge beider Konfigurationen legt Vertrag 6, Abschnitt 14.11 fest, mit den Prüfungen der Programme und denen der
  Einrichtung selbst (Entscheid des Orchestrators, 17.12.2026).
- `frist_ms` einer Anfrage ist `frist_ms` des Servers `brain` im Block `mcp` der Einstellungen; ohne diesen Server bleibt
  die Vorgabe 3 600 000 ms, und die Stelle antwortet ohnehin `stelle.server_unbekannt`.

### 10.3 Lesen der Vorgabe (A44)

`braind` liest die Einstellungsdatei mit dem Crate `einstellungen`, baut `datentor::Vorgabe` und `datentor::person::Personen`
daraus und hält sie unveränderlich. Ändert sich die Datei, baut es beides neu und tauscht es aus; ist die neue Datei
ungültig, gilt bis zur Korrektur `betrieb: aus` (fail closed), nicht der alte Stand.

**Herkunft der Einstellungsdatei (Bedingung, nicht Empfehlung).** Die Einstellungen tragen die Leseklassen. Darum prüft
`braind` ihre Herkunft, **bevor** es sie auswertet:

- Der Pfad kommt aus dem Aufruf (`--einstellungen`), den die Dienstdatei festlegt, nie aus der Umgebung einer Person.
- Die Datei ist eine einfache Datei, kein Link. Ihr Eigner ist root oder das Dienstkonto (der Eigner des Protokollordners);
  dasselbe gilt für ihren Ordner.
- Weder die Datei noch ihr Ordner ist für die Gruppe oder für andere schreibbar (Modus ohne `022`).
- Jeder Elternordner bis `/` ist ein Ordner (kein Link) von root ohne `022`, wie bei der Firmenvorgabe (`vorgabe-leser`). Ein
  relativer Pfad hat keine prüfbaren Eltern und gilt als ungültig.
- `braind` prüft die Datei an ihrem geöffneten Deskriptor (`fstat`, dieselbe Datei wie `lstat` vor dem Öffnen) und liest sie
  aus diesem Deskriptor, nie ein zweites Mal über den Pfad.
- **Annahme Dienstkonto:** `std` liefert die Kennung des laufenden Prozesses nicht, deshalb gilt der Eigner des Protokollordners
  als Dienstkonto. Der Betreiber muss den Protokollordner dem Dienstkonto geben. Gehört er einem anderen Konto als root oder
  dem Dienstkonto, oder ist er für die Gruppe oder für andere schreibbar, scheitert der Start mit 78
  `braind.einstellungen_ungueltig`.
- Weicht eine Bedingung ab, endet der Start mit 78 `braind.einstellungen_ungueltig`; beim Neulesen im Betrieb gilt `betrieb:
  aus` (fail closed).

**Admins: einzige Quelle ist die Firmenvorgabe.** `braind` wertet `rollen`, `gruppen` und `admins` der Einstellungen nie aus.
Die Admins stammen allein aus der Liste `admins` der Firmenvorgabe (Vertrag `regelebenen`; Vertrag 2 spiegelt sie nur):

1. `braind` liest die Datei mit `vorgabe-leser::pruefen(pfad, eigner)`. Der Pfad steht in der Konfiguration (`firmenvorgabe`),
   nie in der Umgebung. Der Leser prüft die Herkunft nach H3 (Eigner root oder der Helfernutzer, kein Schreibrecht für andere,
   die Eltern bis `/`) und die Form nach H4, **bevor** `braind` irgendein Feld auswertet.
2. Fehlt die Datei oder ist sie unsicher oder ungültig, endet der Start mit 78 `braind.einstellungen_ungueltig` (die strengere
   Form; ein Lauf ohne Admins ist nicht gewählt, er verbirgt den Fehler). Beim Neulesen im Betrieb gilt `betrieb: aus`.
3. Die Firmenvorgabe führt Konten, keine Pseudonyme. Für jedes Konto fragt `braind` die Stelle: `person.pseudonym`, Art
   `brain_mensch`, Kennung gleich Kontoname. Ein unbekanntes Konto, eine stumme Stelle oder eine Antwort, die kein Pseudonym ist,
   ergibt keinen Admin. Ein Konto mit `_` am Anfang ist kein Admin. `Lage.admins` ist die Menge der Pseudonyme, die die Stelle
   zurückgibt. `braind` fragt sie über den Kanal `stelle-brain-mensch` (Vertrag 6, 14.1 Punkt 1a). Erreicht es den Kanal
   nicht, hat es keine Admins (fail closed).
4. Eine Arbeitskopie, deren `rollen` oder `admins` eine Person zum Admin machen, ergibt keinen Admin. Die Pflichtprobe ist der
   Test `a_roles_field_in_the_settings_makes_no_admin` in `start.rs`; ein sichtbarer Fall entfällt, weil das Fallformat keinen
   Startfehler ausdrücken kann. Dazu kommen Tests für ein bekanntes Konto, ein unbekanntes, ein Konto mit `_`, eine stumme Stelle
   und eine Firmenvorgabe mit falschem Eigner.

**Gruppen.** In Fassung 1 kennt `braind` keine Gruppen: `Lage.gruppen` bleibt leer, und Leseklassen gelten je Person und
Rolle. Eine Leseklasse der Ebene `gruppe` in den Einstellungen wird geprüft (eine fehlerhafte verwirft die Datei), wirkt aber
nie; der Test `a_reading_class_of_the_level_group_gives_nobody_a_class` hält das fest. Die Rechte der Räume aus Forgejo
bleiben, wie sie sind; sie sind keine Leseklassen.

### 10.4 Ein Prozess (V)

Je Rechner läuft genau ein `braind`. Eine Sperrdatei im Protokollordner (`braind.sperre`, exklusiv) sichert das; ist sie
belegt, endet der Start mit 69 `braind.adresse_belegt`.

## 11. Wahl des HTTP-Wegs

Geprüft wurden drei Wege (Stand 16.12.2026, gelesen an `Cargo.lock`, `deny.toml` und den Crates):

| Weg | Befund | Urteil |
|---|---|---|
| `hyper` oder `axum` | Nicht im Graphen. `hyper` 1 bringt mindestens `hyper`, `h2` (für HTTP/2, abschaltbar), `httparse`, `httpdate`, `http-body`, `want`, `atomic-waker`; `axum` dazu `tower`, `tower-layer`, `tower-service`, `matchit`, `sync_wrapper`, `mime`, `serde_urlencoded`. Lizenzen meist MIT, `deny.toml` würde sie zulassen; jedes Paket kommt aber neu in Lizenzprüfung, Beratungsdatenbank und Mutantenumfang. `tokio` ist im Graphen. | nicht gewählt: großer neuer Graph für wenige Routen ohne HTTP/2 |
| `dienstrahmen` | Der Rahmen eines Windows-Dienstes: Dienststeuerung, Zustände, Named Pipe. Kein HTTP, kein TCP. | nicht tragfähig |
| eigener HTTP/1.1-Kern | `bruecke` spricht HTTP/1.1 schon mit `std` allein, mit Grenzen und Fristen über `frist`. `http` und `httparse` stehen im Lock (über `tungstenite`), werden aber nicht gebraucht. | **gewählt** |

Grund: Der Dienst braucht wenige Routen, je Verbindung eine Anfrage, keine Pipelines, kein HTTP/2 und keine Kodierung
`chunked` in Anfragen. Die Antwort des Chats ist ein Strom ohne Länge, der mit dem Schließen der Verbindung endet. Ein Kern
mit diesen Grenzen ist klein, ohne neues Paket und prüfbar mit Mutanten. Der Kern lebt im Modul `http` von `braind`,
nicht in einem gemeinsamen Crate, bis ein zweiter Dienst ihn braucht.

Ausgehend spricht `braind` HTTP/1.1 nur mit Forgejo. Fassung 1 verlangt Forgejo auf demselben Rechner über Loopback ohne
TLS (`forgejo.basis` mit `http://127.0.0.1:` oder `http://[::1]:`). Ein Forgejo auf einem anderen Rechner braucht einen
TLS-Client und damit eine neue Abhängigkeit (F3).

## 12. Was der frühere Dienst anders machte

| Früher | Hier | Grund |
|---|---|---|
| Rechte nur je Raum aus Forgejo | Raum **und** Leseklasse der Person **und** im Chat die Route (R1 bis R3) | A05, A34 |
| Chat mit festen Anbietern, unbekannte Wahl fiel auf einen Anbieter zurück | Registry, kein Rückfall | A13 |
| Chat-Werkzeuge legten Notizen an und änderten sie ohne Bestätigung | Das Modell schreibt nie; nur Vorschläge, die die Person bestätigt | A38 |
| Token der Person verschlüsselt in einer Datenbank auf der Platte | Token nur im Speicher | A2, Abschnitt 3.1 |
| Audit mit Anmeldename, Raum und Pfad | `braind.zugriff` ohne Namen, Raum und Pfad, in der Kette von Vertrag 5 | A104, A12 |
| Betriebsschalter sperrte nicht alle Wege | `betrieb: aus` sperrt jeden Weg und beendet die Suche | Befund 43 |
| Signatur mit Nicht-ASCII ergab 500 | 401 | Befund 86 |
| Fenster der Rate je Prozess, mehrere Prozesse | ein Prozess je Rechner | Abschnitt 10.4 |
| SVG beim Hochladen erlaubt | nicht erlaubt | Skript im Bild |

## 13. Aufteilung für den Bau

Das Crate `braind` trennt drei Teile mit festen Schnittstellen in `src/lib.rs` und `src/typen.rs`. Kein Teil ändert eine
Datei eines anderen Teils; geteilte Typen ändert nur ein Nachtrag dieses Vertrags.

| Teil | Module | Inhalt |
|---|---|---|
| a, HTTP und Routing | `http/`, `weg/`, `main.rs` | Kern HTTP/1.1, Grenzen, Fristen, Sitzung und CSRF, Rate, Prüfreihenfolge aus Abschnitt 6, Antworten und Fehlerform, `braind.zugriff` |
| b, Rechte und Schreibweg | `rechte/`, `schreiben/` | Forgejo-Client und Rollen (3.3), R1 bis R3 (4), Schreibtor und Stelle (7), Hochladen |
| c, Chat und Suche | `chat/`, `suche/` | Such-Prozesse je Stufe, RRF, Rückfall (9); Registry, Modellweg, Ereignisse, Vorschläge (8) |

Die Teile sprechen nur über die Traits `Rechte`, `Schreibweg`, `Suche` und `Chat` aus `src/lib.rs`. Teil a ruft alle
vier. Teil c ruft `Rechte::pruefe` für R und `Schreibweg::schreiben` für einen bestätigten Vorschlag; Teil b ruft keinen
anderen Teil. Ein Rumpf, der noch nicht gebaut ist, antwortet fail closed: `braind.intern`, eine leere Liste oder `None`,
nie eine Erlaubnis. `todo!()` steht nirgends, weil die Lints des Workspace `clippy::todo` mit `-D warnings` rot machen.

## 14. Bedarf an andere Verträge

1. **Vertrag 5:** die Art `braind.zugriff` (Abschnitt 5.2) ins Register, Gruppe „geschlossene Form, hier geprüft“.
2. **Vertrag 4:** ein Nachtrag „Anfrage des Dienstes“: dieselbe Suche mit `klasse`, `kunde` und `space` je Treffer und
   Nachfolger, nur für den Peer `braind`; ein Start mit einem Korpus je Stufe.
3. **Vertrag 2:** das Feld `vault.betrieb` (F2) und optional `hinweis_gesperrt`, wenn es eine Firmenvorgabe sein soll.
4. **Vertrag 6:** ein Vorgang, mit dem der Dienst das Pseudonym zu einer Kennung fragt, für die Art `brain_mensch`.
5. **Schreibtor:** ein Crate. Bis dahin ruft Teil b den Trait `Schreibtor` gegen eine Attrappe in den Tests.
6. **Vertrag 5 und `seite`:** die Wege `teilen.ansicht` und `teilen` (Abschnitt 18.9).

## 15. Fälle und Prüfer

| Pfad | Zweck |
|---|---|
| `braind.schema.json` | Formen der Konfiguration, der Fälle, jeder Anfrage und Antwort, der Fehlercodes und der Zeile `braind.zugriff` |
| `bau-faelle.py` | schreibt `faelle/` aus Tabellen; jede Erwartung rechnet eine kleine Referenz der Abschnitte 3 bis 8 nach; weicht sie von der ausgeschriebenen Erwartung ab, schreibt es nichts und endet mit 1 |
| `pruefen.py` | prüft Schema und jeden Fall gegen das Schema, rechnet jeden Fall mit der Referenz nach und lässt jede Gegenprobe gegen die Fälle laufen; jede Gegenprobe muss mindestens einen Fall rot machen |
| `faelle/` | die sichtbaren Fälle |
| `faelle-ausstehend/` | Fälle, deren Bau aussteht, in derselben Form wie `faelle/`; heute die zwölf Fälle des Abschnitts 18 (Abschnitt 18.8). `pruefen.py` prüft sie mit, das Crate liest sie nicht |

```
python3 -I -B rust/spec/braind/bau-faelle.py
<python mit jsonschema> -I -B rust/spec/braind/pruefen.py
```

Ein Fall hat `name`, `regeln`, `beschreibung`, `lage` und `schritte`. `lage` beschreibt Vorgabe, Personen, Räume mit den
`permissions` je Person, Notizen mit Frontmatter, Registry, Stelle und Forgejo. Jeder Schritt hat eine `anfrage` (Methode,
Pfad, Person, CSRF, Körper) und eine `erwartung` (Status, Körper oder Ereignisse, Zahl der Modellaufrufe, die Einheiten im
Kontext des Modells und die Felder der Zeile `braind.zugriff` ohne `vorher` und `zeit`). Alle Daten sind erfunden.

Festlegungen für den Läufer:

- **Rohbytes einer Notiz.** Der Läufer schreibt eine Notiz als `---`, je Feld des Frontmatters eine Zeile
  `<schlüssel>: <JSON-Wert>` in der Reihenfolge des Objekts, `---`, dann den Text; Zeilenende LF. `sha256` in den
  Erwartungen ist der Wert über genau diese Bytes.
- **Platzhalter.** Der Wert `*` in einer Erwartung steht für einen Wert, den der Bau frei wählt (Zufall: CSRF, Kennungen von
  Unterhaltung, Vorschlag und Freigabe; Listen der Diagnose). Im Pfad einer Anfrage steht `{vorschlag:n}` für die Kennung
  des n-ten Vorschlags im Fall.
- **Hochladen.** `roh` nennt Länge und erste Bytes; der Läufer füllt den Rest mit Nullbytes auf.
- **Suche der Referenz.** Die Referenz nimmt als Rangfolge die Reihenfolge der Notizen in `lage.notizen` und als Treffer jede
  Notiz, deren Titel oder Text die Frage enthält. Der Läufer stellt den Such-Prozess darum als Attrappe mit genau dieser
  Liste; der echte Rangkern gehört nicht in diese Fälle.
- **Unbekannter Weg.** Eine Anfrage an einen Pfad, den keine Route kennt, schreibt die Zeile mit `weg: "unbekannt"`.
- **Reihenfolge beim Hochladen.** Die Größe prüft der Rahmen (413) vor der Rolle, Endung und erste Bytes (415) prüft der Weg
  nach der Rolle.

Die Fälle prüfen den Bau erst, wenn ein Läufer sie gegen das Programm stellt. Den Läufer bringt Teil a mit, die Attrappen
für Forgejo, Stelle, Such-Prozess und Modellweg bringen die Teile b und c (Abschnitt 13). Bis dahin sind die Fälle für den
Bau rot.

## 16. Offen (F)

- **F1** TLS: Vorschaltdienst des Betreibers (Empfehlung) oder TLS im Dienst.
- **F2** Ort des Betriebsschalters: Vertrag 2 `vault.betrieb` (Empfehlung) oder Konfiguration von `braind`.
- **F3** Forgejo auf einem anderen Rechner: in Fassung 1 nicht (Empfehlung), später mit TLS-Client.
- **F4** Boden der Cloud R3 strenger als D11: so lassen (Empfehlung) oder Freigaben je Kunde auch im Chat.
- **F5** Commit-Autor in Forgejo als Personenbezug: Sache der Aufbewahrung der Räume (Empfehlung).
- **F6** Dateiarten ohne SVG und HEIC (Empfehlung) oder mit HEIC über eine weitere Prüfung.
- **F7** Gruppen in `braind`, aus genau einer Quelle, nach dem Pilot. Als Option bleiben die Teams in Forgejo. Sie sind nicht
  gewählt: Sie wären eine zweite Quelle neben `gruppen` der Ebenen. Beide könnten auseinanderlaufen, und die Leseklassen hingen
  dann an den Rechten in Forgejo. Bis dahin gilt Abschnitt 10.3 (Gruppen).
- **F8 entschieden** (Entscheid des Orchestrators, 21.12.2026): Die Option steht als Feld `geteilte_raeume` der Firmenebene in
  Vertrag 2 (Fassung 3, Vorgabe aus), damit die Admins sie schalten. Abschnitt 18.1. Die Liste der Zielräume bleibt in der
  Konfiguration von `braind`.
- **Gemeinsamer HTTP-Kern.** Zwei Kopien desselben HTTP/1.1-Kerns, in `bruecke` und in `braind`, werden später ein gemeinsames Modul.

## 17. Nachtrag 18.12.2026: getrennte Achsen

Herkunft: Vertrag 3, Nachtrag 18.12.2026 (Entscheid des Betreibers, 18.12.2026). Klasse und Kunde prüft das Tor getrennt; der Kunde hebt die Klasse nicht
mehr, und eine Einheit ohne Klasse sperrt das Tor. Für `braind` heißt das:

1. **Einlesen.** Fehlt `datenklasse` oder ist es `null`, setzt `braind` beim Einlesen die Vorgabestufe ein (Abschnitt 4.1, wie
   bisher). Das gilt jetzt auch für die Frage an R2 (`sperre_person`); vorher gab `braind` dort `null` weiter, und das Tor setzte
   die Vorgabestufe ein.
2. **R2 mit eigener Klasse.** Inhalt eines Kunden zählt mit seiner eigenen Klasse. Eine Person mit Leseklasse `intern` liest im
   Browser Inhalt der Klasse `intern` eines Kunden, wenn sie im Raum eine Rolle hat (R1). alt (4.1, durch Vertrag 3): Inhalt mit
   Kunde galt als höchste Klasse. Die Kundenbindung hängt an Raum, Chat (8.2) und Korpus, nicht an der Leseklasse (Vertrag
   `datentor/person`, Abschnitt 11).
3. **R3 bleibt.** Im Chat über eine Cloud-Route geht weiter keine Einheit mit Kunde an das Modell, auch mit Freigabe (F4).
   Der Grund im Protokoll ist bei einer erlaubten Kundenroute mit oder ohne Freigabe jetzt `kundendaten-an-cloud`; vorher
   `klasse-nicht-fuer-modell` oder `klasse-ueber-route`, weil der Kunde die Klasse hob.
4. **`klasse.setzen` (Abschnitt 7).** Senken heißt: eine niedrigere Klasse als die eigene Klasse der Notiz, oder der Kunde der
   Notiz fällt weg (Vertrag `schreibtor`, Abschnitt 2a, Nachtrag 18.12.2026). alt: Die alte Klasse einer Notiz mit Kunde war
   die höchste, und eine neue Klasse mit Kunde ebenso.
5. **Suche je Stufe (Abschnitt 9), offen.** Die Stufe eines Kunden heißt weiter `<höchste Klasse>:<Kunde>`, und nur eine
   Person mit der höchsten Leseklasse fragt sie. Eine Person mit niedrigerer Leseklasse findet Inhalt eines Kunden darum über
   die Suche nicht, obwohl R2 ihn jetzt zuließe. Das ist strenger als R und lockert nichts. Die Referenz in `bau-faelle.py`
   rechnet R je Notiz ohne Stufen; ihr Satz zeigt Inhalt eines Kunden der Klasse `oeffentlich` auch der Person mit
   Leseklasse `intern`. Ob die Stufen dem folgen, entscheidet der Betreiber.
6. **Geänderte Fälle.** Die Notiz `a/kunde-eins.md` trägt jetzt `vertraulich` statt `intern`, damit `hinweis-nie-kundendaten`
   weiter eine gesperrte Einheit mit Kunde hat. `suche-leseklasse-und-raum`, `suche-eigener-eintrag-vor-gruppe`,
   `hinweis-nie-kundendaten` und `hinweis-aus` zeigen jetzt `a/kunde-zwei.md` (`oeffentlich`, `k-zwei`) der Person mit
   Leseklasse `intern` beziehungsweise `oeffentlich`. Die übrigen 33 Fälle ändern nur die mitgeführte Fixture.

## 18. Nachtrag 21.12.2026: Empfängerkreis beim Teilen

Herkunft: Anregung aus dem Team, vom Vertragsinhaber als Entwurf aufgenommen. Der Name eines Raums sagt der prüfenden Person
nicht, wer eine Notiz nach dem Teilen finden kann. Darum zeigt `braind` vor dem Teilen eine Kurzansicht des Empfängerkreises,
und die Bestätigung gilt nur für genau diese Ansicht. Der Nachtrag baut auf zwei bestehenden Regeln auf: Die Abnahme eines
Entwurfs bindet den geprüften Inhalt über seinen sha256 (Vertrag 6, Abschnitt 17.2). Das Senken einer Klasse prüft die
Schreibanfrage beim Einlösen erneut am Tor (Abschnitt 7). Teilen übernimmt beides: Die Bestätigung bindet eine Fassung, und
`braind` rechnet sie beim Bestätigen neu.

„Teilen“ heißt hier: Die Person legt eine Kopie einer Notiz, die sie lesen darf, in einem geteilten Raum an (Projektraum oder
Firmenraum). Die Quelle bleibt, wie sie ist. Eine Datei mit Begleitnotiz teilt Fassung 1 nicht.

### 18.1 Firmenoption, Vorgabe aus (V)

- Die Option steht in der Einstellungsdatei als Feld `geteilte_raeume` der Firmenebene (Vertrag 2, Fassung 3, Vorgabe aus),
  also als `{"an": true}` oder `{"an": false}`. Fehlt das Feld oder ist `an` nicht genau `true`, antworten beide Wege 403
  `braind.teilen_aus`. Eine frische Installation teilt also nicht. `braind` liest die Option von dort und hat keine eigene mehr.
- Die Konfiguration trägt nur die Zielräume: `teilen` mit `zielraeume` (Liste von `{"raum", "art"}`, `art` ist `projekt` oder
  `firma`, höchstens 256 Einträge; `$defs.teilen_option`). Ein Schlüssel `an` in `teilen` ist ungültig (Start 78), damit die
  Option nicht doppelt steht.
- Nur ein Raum aus `zielraeume` ist ein geteilter Raum. Ein anderer Raum, in dem die Person schreiben darf, ist kein Ziel:
  403 `braind.teilen_aus`. Hat die Person im Raum keine Rolle, gilt zuerst 404 (18.3).
- Die Option wird aus der Einstellungsdatei gelesen wie die übrigen Werte der Firmenebene (Abschnitt 10.3). Ein Block der
  Konfiguration, der die Form bricht, ist ungültig (Start 78).

### 18.2 Die Kurzansicht (V)

`GET /teilen/<raum>/<pfad>?ziel=<zielraum>`, Auth S, Weg `teilen.ansicht`. Antwort 200 (`$defs.teilen.ansicht.antwort`):

```
{"quelle": {"raum": "r-eins", "pfad": "a/notiz.md"}, "ziel": "r-projekt", "art": "projekt",
 "kreis": [{"art": "team", "name": "projektteam", "rolle": "schreiben"}, {"art": "einzeln", "rolle": "lesen", "anzahl": 1}],
 "klasse": "oeffentlich", "kunde": null, "fassung": "<64 hex>"}
```

- **Kreis.** `braind` fragt den Git-Server mit dem Token der Person nach dem Repository des Zielraums und dessen Teams und
  Mitarbeitern (Quellen unten). Daraus wird `kreis`, in dieser Reihenfolge: je Team
  `{"art": "team", "name", "rolle"}` nach `name` sortiert; eine Zeile `{"art": "einzeln", "anzahl"}`, wenn mindestens eine Person
  einzeln eingetragen ist; und `{"art": "alle_angemeldeten"}`, wenn der Raum für jede angemeldete Person sichtbar ist (unten).
- **Quellen (V, Entscheid des Vertragsinhabers, 21.12.2026).** Die Teams kommen nur aus `GET /repos/{o}/{r}/teams`, mit Name und
  Recht je Team; nie aus der Teamliste der Organisation. Teams ohne Zugriff (Recht `leer`) erscheinen nicht. Ein Team mit dem Recht
  `owner` oder `admin` ist die Rolle `admin`, `write` ist `schreiben`, `read` ist `lesen` (`owner` und `write` und `read` gemessen,
  `admin` hergeleitet). Die einzeln Eingetragenen kommen nur aus `GET /repos/{o}/{r}/collaborators`; `braind` übernimmt daraus
  die Zahl und verwirft alle anderen Felder der Antwort.
- **Keine Rolle je Person (V).** Die Zeile `einzeln` führt keine Rolle. Das Recht je Person liefert der Git-Server nur Admins
  (`/collaborators/{u}/permission`); ein Dienstkonto mit Admin-Recht auf jedes Zielrepository wird nicht eingeführt.
- **Sichtbar für alle Angemeldeten (V).** Die Zeile `alle_angemeldeten` gilt genau dann, wenn das Repository-Objekt `private`
  false hat und `owner.visibility` gleich `public` ist. Weder `private` allein noch `internal` genügt; eine begrenzte
  Organisation zählt nicht.
- **Vollständigkeit (V).** Alle Seiten der Teams- und Mitarbeiterlisten werden gelesen. Ist eine Liste nicht vollständig
  lesbar, oder hat ein Recht einen Wert außer `owner`, `admin`, `write`, `read` und `leer`, ist der Kreis nicht feststellbar (503).
- **Keine Mitgliederliste (V).** Die Antwort nennt kein Mitglied eines Teams, keine Kennung, keinen Anmeldenamen und kein
  Pseudonym. Einzelne Personen erscheinen nur als Zahl. Grund: Die Ansicht soll den Kreis zeigen, nicht ein
  Verzeichnis der Firma liefern (A12). Der Prüfer sucht jede Kennung und jedes Pseudonym der Lage in jeder Kurzansicht.
- **Klasse.** `klasse` ist die Klasse, die die Kopie im Zielraum trägt: die eigene Klasse der Notiz (Abschnitt 4.1), oder die
  Ortsklasse des Zielraums (Abschnitt 7), wenn diese höher ist. `kunde` ist der Kunde der Notiz. Die Oberfläche zeigt die
  Klasse neben dem Kreis, denn im Kreis liest die Notiz nur, wem R (Abschnitt 4) sie freigibt.
- **Nicht feststellbar (V, fail closed).** Antwortet der Git-Server auf eine der Fragen nicht, mit einem Fehler, mit 403 oder in
  einer Form, die nicht eindeutig ist, ist der Kreis nicht feststellbar. Die Antwort ist 503 `braind.kreis_unbekannt`. Ein
  leerer oder teilweiser Kreis wird nie angezeigt, und die Notiz bleibt privat.
- **Wortlaut der Aktion.** Die Oberfläche (Vertrag `seite`) nennt die Aktion nach `art`: „Für das Projektteam sichtbar machen“
  bei `projekt`, „Für die Firma sichtbar machen“ bei `firma`. Der Wortlaut ist kein Teil der Fassung.

### 18.3 Prüfreihenfolge (V)

Nach den Schritten 1 bis 8 aus Abschnitt 6 prüfen beide Wege in dieser Reihenfolge; der erste Fehler bestimmt die Antwort:

1. Option an (18.1), sonst 403 `braind.teilen_aus`.
2. Form: bei der Ansicht genau ein Parameter `ziel` und kein anderer, `ziel` in Schlüsselform. Sonst 400
   `braind.anfrage_ungueltig`. Den Körper beim Teilen (`$defs.teilen.anfrage`) prüft schon Schritt 7 aus Abschnitt 6, also
   vor der Option.
3. Die Quelle ist für die Person lesbar: R1 und R2 ohne Modell (Abschnitt 4). Sonst 404 `braind.nicht_gefunden`.
4. `ziel` ist nicht der Raum der Quelle, sonst 400 `braind.anfrage_ungueltig`.
5. Die Person hat im Zielraum eine Rolle (Abschnitt 3.3), sonst 404 `braind.nicht_gefunden`.
6. Der Zielraum steht in `zielraeume`, sonst 403 `braind.teilen_aus`.
7. Die Rolle im Zielraum ist `schreiben` oder `admin`, sonst 403 `braind.schreibrecht_fehlt`.
8. Der Kreis ist feststellbar (18.2), sonst 503 `braind.kreis_unbekannt`.

### 18.4 Teilen nach Bestätigung (V)

`POST /teilen/<raum>/<pfad>`, Auth C, Weg `teilen`. Körper genau `{"ziel", "fassung", "vorher_sha256"}`. Nach 18.3 gilt:

1. `vorher_sha256` ist der sha256 der Rohbytes der Quelle (wie `notiz.aendern`), sonst 409 `braind.stand_veraltet`.
2. `braind` baut die Kurzansicht neu und rechnet ihre Fassung (18.5). Weicht sie von `fassung` ab, ist die Antwort 409
   `braind.kreis_geaendert` ohne weiteres Feld. Die Oberfläche holt dann eine neue Ansicht und verlangt eine neue
   Bestätigung. Es wird nichts geschrieben.
3. Gibt es im Zielraum schon eine Notiz unter demselben Pfad, ist die Antwort 409 `braind.ziel_vorhanden`.
4. Sonst legt `braind` die Kopie unter demselben Pfad im Zielraum an, über das Schreibtor mit Herkunft `mensch` wie
   `notiz.anlegen` (Abschnitt 7), mit `datenklasse` gleich `klasse` und `kunde` aus der Ansicht. Antwort 201 nach
   `$defs.geschrieben`, `braind.zugriff` mit `anzahl` 1.

- **Teilen senkt nie (V).** Die Kopie trägt nie eine niedrigere Klasse als die Quelle oder als die Ortsklasse des Zielraums,
  und der Kunde fällt nie weg. Wer niedriger teilen will, senkt vorher die Quelle mit `klasse.setzen` (Abschnitt 7, E6). Ein
  Feld `klasse`, `kunde` oder `grund` im Körper ist darum 400.
- **Abnahme bleibt getrennt (V).** Teilen nimmt keinen Entwurf ab, und eine Abnahme teilt nicht. Eine Notiz mit der Zeile
  `Entwurf, KI-unterstützt` behält sie in der Kopie. Ein Feld zur Abnahme im Körper (etwa `abnehmen`) ist 400. Die Abnahme
  läuft weiter nur über `entwurf.abnehmen` der Stelle (Vertrag 6, Abschnitt 17).
- Die Ansicht hat bei 200 `anzahl` 0 in `braind.zugriff`: Sie gibt keinen Inhalt aus.

### 18.5 Fassung (V)

`fassung` ist der sha256 (64 kleine Hexziffern) über RFC 8785 dieses Objekts:

```
{"art": "teilen.ansicht", "quelle": {"raum", "pfad", "sha256"}, "ziel", "klasse", "kunde", "kreis", "vorgabe"}
```

`quelle.sha256` ist der sha256 der Rohbytes der Quelle, `kreis` die Liste aus 18.2, `vorgabe` der sha256 der Rohbytes der
Einstellungsdatei, aus der `braind` Klassen und Leseklassen gerade hält (Abschnitt 10.3). Die Fassung bindet die Bestätigung
damit an die Quelle, den Zielraum, den Kreis, die Klasse und den Stand der Zugriffsregeln. Ändert sich eines davon, gilt eine
alte Bestätigung nicht mehr. `braind` speichert keine Ansicht: Es rechnet die Fassung beim Teilen neu, wie das Tor beim
Einlösen erneut prüft. So gilt sie auch nach einem Neustart nur, wenn der Stand derselbe ist. Eine Frist braucht sie darum nicht.

### 18.6 Wechsel des Zielraums und geänderter Kreis (V)

- Wechselt die Person den Zielraum, holt die Oberfläche die Kurzansicht des neuen Zielraums, bevor sie die Bestätigung
  anbietet. Die Fassung enthält `ziel`: Eine Fassung des einen Raums gilt in keinem anderen, auch wenn Kreis und Klasse gleich
  sind (409 `braind.kreis_geaendert`).
- Ändert Forgejo den Kreis zwischen Ansicht und Bestätigung (neues Team, neue Person, Raum für alle sichtbar), ist die Antwort
  409 `braind.kreis_geaendert`. Ist der Kreis beim Bestätigen nicht mehr feststellbar, ist sie 503 `braind.kreis_unbekannt`.
  In beiden Fällen bleibt die Notiz privat.
- **Läufer.** Im Körper eines Falls steht `{fassung:n}` für die Fassung der n-ten Antwort 200 von `teilen.ansicht` im Fall.
  `lage.aenderungen` ändert den Kreis eines Raums in der Attrappe von Forgejo nach dem Schritt `nach_schritt`; `kreis: null`
  heißt nicht feststellbar. Ein Raum ohne `kreis` in der Lage hat einen nicht feststellbaren Kreis.

### 18.7 Was der Nachtrag nicht ändert

R (Abschnitt 4) gilt für die Kopie wie für jede Einheit; der Kreis gibt kein Recht. Die Rechte im Zielraum kommen weiter nur
aus Forgejo (Abschnitt 3.3). Teams erscheinen nur in der Ansicht; sie werden damit keine Quelle der Leseklassen (F7).

### 18.8 Fälle und Gegenproben

| Fall | Zeigt |
|---|---|
| `teilen-ansicht-ohne-mitglieder` | Gut: Ansicht für Projekt- und Firmenraum, Einzelne nur als Zahl, kein Name |
| `teilen-bestaetigt` | Gut: erst nach der Bestätigung liest das Team; die Ortsklasse hebt die Klasse; zweites Teilen 409 |
| `teilen-kreis-geaendert` | Schlecht: Kreis wächst nach der Ansicht, 409, Notiz bleibt privat; neue Ansicht, dann 201 |
| `teilen-kreis-unbekannt` | Schlecht: Kreis nicht feststellbar vor und nach der Ansicht, 503, Notiz bleibt privat |
| `teilen-option-aus`, `teilen-option-fehlt`, `teilen-nur-gelistete-raeume` | Schlecht: Option aus oder fehlend, Raum nicht gelistet: 403 |
| `teilen-zielwechsel` | Schlecht und gut: Fassung gilt in keinem anderen Raum, auch bei gleichem Kreis; neue Ansicht, dann 201 |
| `teilen-rechte-und-form` | Schlecht: Quelle nicht lesbar, Ziel ohne Rolle, nur Lesen, gleicher Raum, veralteter Stand, Abnahme- oder Klassenfeld |
| `teilen-einzeln-nur-zahl` | Gut: die Zeile für Einzelne ist nur eine Zahl, ohne Rolle, Anmeldenamen und E-Mail; ein Team ohne Zugriff erscheint nicht |
| `teilen-sichtbar-fuer-alle` | Gut und schlecht: „für alle Angemeldeten“ nur bei `private` false und öffentlichem Besitzer; eine begrenzte Organisation oder ein privates Repository zählt nicht |
| `teilen-kreis-nicht-feststellbar` | Schlecht: ein unbekanntes Recht oder eine nicht ganz lesbare Liste, 503, Notiz bleibt privat; ein vollständiger Kreis bleibt gültig |

Diese zwölf Fälle stehen in `faelle-ausstehend/`, bis der Bau des Teilen-Wegs folgt (Abschnitt 18.9); `faelle/` enthält sie erst danach.

Gegenproben in `bau-faelle.py`: `teilen_ohne_fassung`, `kreis_unbekannt_offen`, `teilen_option_ignoriert`,
`kreis_mit_mitgliedern`, `fassung_ohne_ziel` und `teilen_senkt`; dazu `angemeldet_nur_private`, `kreis_unvollstaendig_ok`,
`unbekanntes_recht_ok` und `leer_team_zeigen`. `pruefen.py` sucht zusätzlich jede Kennung und jedes
Pseudonym der Lage in jeder Kurzansicht und prüft Gegenformen der Option.

### 18.9 Bedarf und Bau

- **Vertrag 5:** die Werte `teilen.ansicht` und `teilen` in der Liste `weg` von `braind.zugriff` (Abschnitt 6.15). Bis dahin
  antwortet `braind` auf beiden Wegen 503 `braind.protokoll` (fail closed, Abschnitt 5.2).
- **Vertrag `seite`:** die Kurzansicht in der Maske, der Wortlaut nach `art`, das Neuholen beim Wechsel des Zielraums und
  bei 409 `braind.kreis_geaendert`.
- **Vertrag 2:** die Option ist das Feld `geteilte_raeume` (Fassung 3, Nachtrag 21.12.2026, Abschnitt „Fassung 3: Feld
  `geteilte_raeume`“). Vertrag 2 führt das Feld seit diesem Nachtrag. Das Crate `einstellungen` liest es seit dem Nachtrag
  (`Einstellungen::geteilte_raeume_an()`); `braind` wertet es noch nicht aus, das steht aus.
- **Crate `braind`:** Es hat noch keinen Weg zum Teilen und keinen Client für Teams, einzeln eingetragene Personen und
  Sichtbarkeit eines Raums in Forgejo (Teil b, `rechte/forgejo.rs`). Der Bau folgt in einem eigenen Schritt.

<!-- vom Bauvorgang angefuegt -->
> Hinweis: Dieser Text nennt Werkzeuge, die in diesem Klon nicht liegen: `brain`.
> Sie gehoeren zum Setup der Maschine, aus der dieser Baum stammt; hier fehlen
> sie mit Absicht. Wer sie braucht, schreibt sich seine eigenen.
> *Named here, not shipped here.*
