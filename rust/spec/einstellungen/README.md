# Vertrag 2: Einstellungsdatei (Fassung 1 bis 3)

Nachtrag 18.12.2026: Drei optionale Felder in `mcp.<server>` (Abschnitt „Fassung 2: Block `mcp`“): die Liste `umkehrbar`, das
Prüfdatum `review_by` und der Schalter `inventar_freigegeben` (Vorgabe `false`), wortgleich nach Vertrag 6, Abschnitt 19 (Entscheid des Orchestrators, 18.12.2026). Neue Stufe 48
(`einst.datum_form`). Keine Erwartung eines bestehenden Falls ändert sich.

Nachtrag 21.12.2026: Fassung 3 mit dem optionalen Feld `geteilte_raeume` der Firmenebene (Abschnitt „Fassung 3: Feld `geteilte_raeume`“;
Vertrag `braind`, Abschnitt 18.1, F8). Vorgabe aus. Neue Stufen keine. Keine Erwartung eines bestehenden Falls ändert sich.

Nachtrag 18.12.2026: Fassung 3 mit dem optionalen Feld `strenge_klassen` der Admins (Abschnitt „Feld `strenge_klassen`“; getrennte
höchste Klasse, Regel D17 des Datentors). Neue Stufe 49 (`einst.strenge_route`). Keine Erwartung eines bestehenden Falls ändert sich.

Nachtrag 17.12.2026: Fassung 3 mit dem optionalen Block `schreiben` der Admins und der optionalen Liste `orte` der Ortsklassen
(Abschnitt „Fassung 3: Block `schreiben` und Liste `orte`“; Entscheid 4 des Werkbank-Orchestrators vom 17.12.2026; A32, A36, A37).
Der Block hat die Form, in der das Schreibtor ihn liest (`rust/spec/schreibtor/VERTRAG.md`, Abschnitt 7). Neue Stufen 46
(`einst.vorbelegung_unbekannt`) und 47 (`einst.ordner_form`). Keine Erwartung eines bestehenden Falls ändert sich.

Nachtrag 16.12.2026: Fassung 3 mit den optionalen Feldern `rollen` und `gruppen` (Abschnitt „Fassung 3“, Felder `rollen` und `gruppen`;
Stufen 42 bis 45). Die Felder tragen die Admins, die Rollen und die Gruppen mit den Pseudonymen des Dienstes (Art `kern`) und sind für den Dienst
bestimmt. `braind` liest sie nicht: Es liest die Firmenvorgabe selbst und bildet seine Pseudonyme mit der Art `brain_mensch`. Beide Felder
spiegeln die Firmendatei von `regelebenen` (Abschnitt 3.1) und gehören damit zu demselben Gesetz; der Lader von `regelebenen` schreibt
sie, wie `leseklassen` und `herabstufen`. Ohne die Felder gibt es keinen Admin und keine Gruppe (fail closed). Keine Erwartung eines
bestehenden Falls ändert sich.

Nachtrag 10.12.2026: Fassung 3 mit dem Admin-Schalter `protokoll_pfad_voll` an jeder Route (Abschnitt „Fassung 3“, Schalter
`protokoll_pfad_voll`; Entscheid des Vertragsinhabers vom 10.12.2026 zu Vertrag 8 OPEN 26). Ort an der Route, Erweiterung der Fassung 3,
kein eigener Code.

Nachtrag 03.12.2026: Fassung 3 mit dem optionalen Feld `leseklassen` und dem Admin-Schalter `ziel_oeffentlich` (Abschnitt
„Fassung 3“; Entscheide des Orchestrators E2 und E3 vom 03.12.2026). Dazu die Entscheide E4 (wer die Werte der Admins in die Datei
schreibt), E5 (Werte der Admins nur streichen oder verengen) und E6 (Versionen der Harnesses). Die Fälle der Fassung 3 stehen seit dem Bau
in `faelle/` und `erwartet/`. alt: „stehen bis zum Bau in `faelle-ausstehend/`“; Titel „Fassung 1 und Fassung 2“.

Nachtrag 26.11.2026: Block `effort` in Fassung 2 mit den Grenzen der Admins und den Effort-Werten je Harness (Abschnitt „Fassung 2:
Block `effort`“; Entscheid des Betreibers E2).

Stand 20.11.2026, Durchstich Schritt 1; Fassung 2 als Nachtrag vom 20.11. (Abschnitt „Fassung 2: Ziel, Modell
und Netzziele“). Das Produkt schreibt die Datei. Der Kern-Dienst, das Programm „Lauf starten“,
die Wissenssuche und das Tor (`darf`) lesen sie. Es gibt nur diese eine Datei; das Tor der Suche und der Start lesen
denselben Stand (A44).

Der Vertrag steht vor dem Code. Alle Fälle sind heute rot, weil es noch keine Umsetzung gibt. Verdeckte Fälle und
Mutanten folgen mit dem Bau.

## Dateien

| Datei | Zweck |
|---|---|
| `README.md` | dieser Vertragstext |
| `einstellungen.schema.json` | Form als JSON Schema 2020-12 |
| `vorfuehrung.json` | die Vorführdatei des Durchstichs (Fassung 2) |
| `erststart.json` | das Erststart-Profil für den ersten echten Start mit Token (Fassung 2, Abschnitt „Erststart-Profil“) |
| `faelle/<name>.json` | Eingabe: `beschreibung` und die Datei als `text` (UTF-8) oder `b64` (rohe Bytes) |
| `erwartet/<name>.json` | `{"gueltig": true}` oder `{"gueltig": false, "code": "einst.<code>"}`; ein gültiger Fall zum Block `effort` trägt dazu `efforts`, eine Liste von `{"harness", "route", "modell", "erlaubt"}` mit den erlaubten Efforts nach der Regel des Blocks |
| `faelle-ausstehend/<name>.json`, `erwartet-ausstehend/<name>.json` | Fälle, deren Bau noch aussteht, in derselben Form wie `faelle/` und `erwartet/`; heute leer, die Ordner fehlen. Die neun Fälle zu den Betreiberpflichten (Abschnitt „Betreiberpflichten“) sind mit dem Bau am 04.12.2026 nach `faelle/` und `erwartet/` gezogen. alt: „seit dem 04.12.2026 die neun Fälle zu den Betreiberpflichten (Abschnitt „Betreiberpflichten“).“ Die Fälle der Fassung 3 (Nachtrag 03.12.2026) sind mit dem Bau nach `faelle/` und `erwartet/` gezogen, und `faelle/fassung-3` ist entfallen (ersetzt durch `fassung-4` und `fassung-3-form-1`). alt: „die Fälle der Fassung 3 (Nachtrag 03.12.2026) bis zu ihrem Bau“ |
| `bau-faelle.py` | erzeugt `faelle/`, `erwartet/`, `faelle-ausstehend/`, `erwartet-ausstehend/`, `vorfuehrung.json` und `erststart.json`. Die Fälle zum Block `effort` (Nachtrag 26.11.2026) standen bis zum Bau in `faelle-ausstehend/` und `erwartet-ausstehend/`; seit dem 27.11.2026 stehen sie in `faelle/` und `erwartet/`. Seit dem 03.12.2026 standen dort bis zum Bau die Fälle der Fassung 3; seit dem Bau stehen sie in `faelle/` und `erwartet/` |
| `pruefen.py` | prüft Paarung, Größe, JSON-Lesen und Schema gegen die Fälle, auch gegen die ausstehenden, falls es welche gibt |

## Form

Ein JSON-Objekt, UTF-8 ohne BOM, höchstens 65536 Byte. Geschlossene Form: Ein unbekannter Schlüssel macht die Datei
ungültig, auf jeder Ebene. Ein doppelter Schlüssel im selben JSON-Objekt macht sie ungültig. Eine Ebene ohne
Regelebenen und ohne Konsole; beides folgt in einer späteren Fassung.

**Kennung** heißt überall: Text der Form `^[a-z0-9][a-z0-9._-]{0,63}$` (1 bis 64 Zeichen). Es ist dieselbe Form wie
in der Start-Struktur und in der Protokollzeile.

| Feld | Typ | Grenzen | Bedeutung |
|---|---|---|---|
| `fassung` | Ganzzahl | `1`, `2` oder `3` (alt: `1` oder `2`) | Fassung des Vertrags; nur das Zahlwort `1`, `2` oder `3` ohne Bruchteil und Exponent: `1.0`, `1e0`, `2.0`, `3.0` sind `einst.typ_falsch`, `-0` ist die Ganzzahl 0 und damit `einst.fassung_unbekannt` |
| `klassen` | Liste von Kennungen | 1 bis 16, ohne Doppel | Datenklassen, **geordnet, die niedrigste zuerst**. Die höchste gilt als Kundendaten. Das Tor vergleicht nur Positionen und kennt keinen Klassennamen (A29). Die Texte sind dieselben wie im Notiz-Frontmatter der Suche (`datenklasse: intern`). |
| `vorgabestufe` | Kennung, optional | muss in `klassen` stehen | Klasse für eine Notiz ohne Klasse (A35). Fehlt das Feld, gilt die höchste Klasse; `null` ist kein gültiger Wert (`einst.typ_falsch`). Leser ist das Tor: `darf` setzt die Vorgabestufe selbst ein, schon im Durchstich (Zusage, 20.11.2026). In der Vorführdatei `kundendaten`. |
| `routen` | Liste von Routen | 1 bis 64, Schlüssel ohne Doppel | siehe unten |
| `kunden` | Liste von Kunden | 0 bis 256, Schlüssel ohne Doppel | siehe unten |
| `kundendaten_an_cloud` | Objekt, Pflicht in jeder Fassung | siehe unten | Regel „Kundendaten nie an Cloud“ (A50, A52). Fehlt das Objekt, ist die Datei `einst.schluessel_fehlt`; es gibt keine stille Vorgabe. |

**Route:** `schluessel` (Kennung), `art` (`cloud` oder `lokal`), `klasse` (Kennung aus `klassen`). Alle drei sind
Pflicht. `klasse` ist die **höchste Datenklasse, die die Route sehen darf**. `art` entscheidet nur über die Regel
„Kundendaten nie an Cloud“. Eine Route ohne `klasse` oder mit `klasse: null` ist ungültig; das Tor sperrt sie (A42).

**Kunde:** `schluessel` (Kennung, Pflicht), `erlaubt` und `verboten` (je optional, Liste von Routenschlüsseln, höchstens
64, ohne Doppel, jede Route muss in `routen` stehen). Fehlt `erlaubt`, bekommt der Kunde keine Route für seine Daten
(A51). `verboten` geht vor `erlaubt`. Die erlaubten Werkzeuge je Kunde aus A51 folgen in einer späteren Fassung.

**kundendaten_an_cloud:** `{"vorgabe": "nie", "freigaben": [...]}`. Beide Felder sind Pflicht; fehlt eines oder das ganze Objekt, ist die Datei `einst.schluessel_fehlt` (Fassung 1 und 2, Nachtrag 21.11.2026). `vorgabe` nimmt in
Fassung 1 nur den Text `nie` an. `freigaben` ist eine Liste von `{"route": <Kennung>, "kunde": <Kennung>}`, höchstens
1024, ohne Doppel; `route` muss eine Route der Art `cloud` sein, `kunde` ein eingetragener Kunde. Das ist der spätere
Admin-Schalter je Route und Kunde (A50). Im Durchstich ist die Liste leer. Die Form steht schon fest, damit der
Schalter keine neue Fassung braucht. Die Bedienung durch Admins (Konsole, Protokoll) gehört nicht zu diesem Vertrag.

### Basis der Fälle (Fassung 1)

```json
{
 "fassung": 1,
 "klassen": ["oeffentlich", "intern", "kundendaten"],
 "vorgabestufe": "kundendaten",
 "routen": [
  {"schluessel": "cloud-beispiel", "art": "cloud", "klasse": "intern"},
  {"schluessel": "lokal-beispiel", "art": "lokal", "klasse": "kundendaten"}
 ],
 "kunden": [{"schluessel": "k-beispiel", "erlaubt": ["lokal-beispiel"], "verboten": []}],
 "kundendaten_an_cloud": {"vorgabe": "nie", "freigaben": []}
}
```

Das ist `VORFUEHRUNG` in `bau-faelle.py`, die Basis aller abgeleiteten Fälle (Fall `gueltig-fassung-1`). Vertrag 1
bettet diese Basis ein. Damit gilt: Die Cloud-Route sieht `intern`, aber keine Kundennotiz. Die lokale Route sieht die
Notiz von `k-beispiel`, weil sie dort erlaubt ist.

### Vorführdatei (Fassung 2)

`vorfuehrung.json` trägt die Werte der Vorführung und ist ein eigener Datensatz (`VORFUEHRDATEI_MIT_WERKZEUGEN`, Fall
`gueltig-vorfuehrung-mit-werkzeugen`; der Fall `gueltig-vorfuehrung` behält den Stand ohne `harness`):

```json
{
 "fassung": 2,
 "klassen": ["public", "internal", "confidential", "customer"],
 "vorgabestufe": "customer",
 "routen": [
  {"schluessel": "copilot", "art": "cloud", "klasse": "internal", "netzziele": [
   {"host": "api.github.com", "port": 443, "zugriff": "kopf-einsetzen", "schluessel": true,
    "pfade": [{"methode": "GET", "pfad": "/copilot_internal/user"}, {"methode": "GET", "pfad": "/copilot/mcp_registry"}]},
   {"host": "api.githubcopilot.com", "port": 443, "zugriff": "kopf-einsetzen", "schluessel": true,
    "pfade": [{"methode": "GET", "pfad": "/agents/swe/internal/memory/v0/enabled"}]},
   {"host": "api.individual.githubcopilot.com", "port": 443, "zugriff": "kopf-einsetzen", "schluessel": true,
    "pfade": [{"methode": "GET", "pfad": "/models"}, {"methode": "GET", "pfad": "/responses"}, {"methode": "POST", "pfad": "/auto"},
     {"methode": "POST", "pfad": "/models/session"}, {"methode": "POST", "pfad": "/models/session/intent"},
     {"methode": "POST", "pfad": "/chat/completions"}, {"methode": "POST", "pfad": "/agents/sessions"}]},
   {"host": "telemetry.individual.githubcopilot.com", "port": 443, "zugriff": "kopf-einsetzen", "schluessel": false,
    "pfade": [{"methode": "POST", "pfad": "/telemetry"}]},
   {"host": "exp.individual.githubcopilot.com", "port": 443, "zugriff": "kopf-einsetzen", "schluessel": false,
    "pfade": [{"methode": "POST", "pfad": "/api/v1/assignments"}]},
   {"host": "api.business.githubcopilot.com", "port": 443, "zugriff": "kopf-einsetzen", "schluessel": true,
    "pfade": ["... dieselben sieben Pfade wie an api.individual.githubcopilot.com ..."]},
   {"host": "telemetry.business.githubcopilot.com", "port": 443, "zugriff": "kopf-einsetzen", "schluessel": false,
    "pfade": [{"methode": "POST", "pfad": "/telemetry"}]},
   {"host": "exp.business.githubcopilot.com", "port": 443, "zugriff": "kopf-einsetzen", "schluessel": false,
    "pfade": [{"methode": "POST", "pfad": "/api/v1/assignments"}]}]},
  {"schluessel": "lokal", "art": "lokal", "klasse": "customer",
   "ziel": "http://127.0.0.1:11434/v1", "modell": "qwen3:8b", "netzziele": []}
 ],
 "kunden": [
  {"schluessel": "k-nord", "erlaubt": ["lokal"], "verboten": []},
  {"schluessel": "k-sued", "erlaubt": [], "verboten": []}
 ],
 "kundendaten_an_cloud": {"vorgabe": "nie", "freigaben": []},
 "harness": {"copilot": {"werkzeuge_ohne_rueckfrage": ["shell", "write", "such-mcp"]}}
}
```

`k-nord` darf die lokale Route nutzen. `k-sued` ist eingetragen, hat aber keine Freigabe; `darf` ergibt für ihn
„Route für Kunde nicht erlaubt“. So zeigt die Datei die Beispielregel „lokale Route nur für Kunden mit Freigabe“
(Abgleich mit dem Drehbuch, Projektentscheid, 20.11.2026). Die Klassen sind vier frei gewählte Beispiel-Datenklassen in Kennungsform, geordnet; `customer` ist die höchste und gilt als
Kundendaten. Die Netzziele der Route `copilot` sind gemessen (Messung zum Token der Copilot CLI, Copilot CLI 1.0.88, ohne echtes
Konto): `api.github.com` nur mit der Pfadliste, sonst hätte der Agent über den
Schlüssel das ganze Konto. Dort stehen nur genaue Pfade, kein Teilbaum: `GET /copilot_internal/user` und
`GET /copilot/mcp_registry` (Entscheid der Leitung, 25.11.2026). Damit ist `GET /copilot_internal/v2/token` gesperrt; der Pfad
gäbe ein abgeleitetes Token aus, das die Leck-Sperre des Halters nicht kennt (Halter-Vertrag, Abschnitt 8, A93). Braucht die CLI
den Pfad, scheitert ihr Aufruf sichtbar (Halter `halter.pfad_verboten`, fail closed). alt: `GET /copilot_internal/*`; `api.githubcopilot.com` mit dem einen gemessenen Pfad; der Wert von `endpoints.api` mit
allen Pfaden, bis der echte Lauf die Pfade zeigt; der Wert von `endpoints.telemetry` ohne Schlüssel, nur
`POST /telemetry`; der Wert von `exp` ohne Schlüssel, nur `POST /api/v1/assignments`. `github.com` fehlt bewusst:
Die Anmeldung läuft außerhalb des Einschlusses.

Der echte Lauf (Copilot CLI 1.0.88, the test account, 20.11.2026) hat bestätigt:
- `endpoints.api` ist `https://api.individual.githubcopilot.com`, `endpoints.telemetry` ist
  `https://telemetry.individual.githubcopilot.com`. Der Plan `individual` ist damit gemessen.
- `exp.individual.githubcopilot.com` kam neu hinzu, mit `POST /api/v1/assignments` ohne `Authorization`.
- `Authorization` ging nur an `api.individual.githubcopilot.com`. Es gab keinen Cookie-Kopf und kein WebSocket; ein
  Modellaufruf kam in diesem Lauf nicht vor.
- `telemetry.individual.githubcopilot.com` lieferte NXDOMAIN, und die CLI lief weiter. Der Eintrag bleibt trotzdem
  (Projektentscheid), damit ein Netz, in dem der Name auflöst, die Telemetrie nur über die Pfadliste erreicht.
- `api.github.com` bekam in diesem Start 0 Verbindungen, weil die CLI Daten aus ihrem Cache nahm. Der Eintrag bleibt
  für einen Start ohne Cache.

Ein Lauf mit Modellaufrufen (1.0.88, Messung zum Token der CLI) hat an `api.individual.githubcopilot.com` die Pfade
`POST /auto`, `POST /models/session`, `POST /models/session/intent`, `POST /chat/completions` und
`POST /agents/sessions` gemessen. Alle Aufrufe kamen per `CONNECT` am Proxy an (Nachmessung). Die Pfade stehen
ausdrücklich in `pfade` (Projektentscheid).

**Nur genaue Pfade am Modell-Host (Nachtrag N1, Entscheid der Leitung, 25.11.2026).** An `api.individual.githubcopilot.com`
stehen nur noch genaue Pfade, kein Teilbaum. Grund: Ein Pfad, der ein Token ausgibt, steht nie in einer Regel eines gebundenen
Ziels (Halter-Vertrag, Abschnitt 4, „Abgeleitete Tokens“); ein Teilbaum `/*` kann das nicht halten. alt: `GET /*` und `POST /*`
dazu. Die Liste und die Herkunft jedes Pfads, am Wert von `endpoints.api` gemessen: alle außer `GET /meta` mit der Copilot CLI 1.0.88, `GET /meta` mit 1.0.117 (alt: „Die Liste und die Herkunft jedes Pfads, alle gemessen mit der Copilot CLI 1.0.88 am Wert von `endpoints.api`:“):

| Methode und Pfad | Zweck | Herkunft |
|---|---|---|
| `GET /models` | Modellliste | gemessen (Vertrag 8, Abschnitt zu den Copilot-Zielen) |
| `GET /responses` | Modellaufruf als WebSocket (101) | gemessen im zweiten angemeldeten Start (Projektentscheid, 20.11.2026) |
| `POST /auto`, `POST /models/session`, `POST /models/session/intent` | Modellwahl und Sitzung | gemessen (Messung zum Token der CLI, per `CONNECT` am Proxy) |
| `POST /chat/completions` | Chat | gemessen (ebenda und im zweiten Start) |
| `POST /agents/sessions` | Sitzung des Agenten | gemessen (Messung zum Token der CLI) |
| `GET /meta` | erster Abruf der Copilot CLI ab 1.0.117 | gemessen in der Windows-VM (M9, 12.12.2026) und lokal mit 1.0.117 (15.12.2026), Entscheid des Orchestrators 15.12.2026 |

Nicht aufgenommen, weil die Methode nicht gemessen oder nur ein Teilbaum bekannt ist: `/mcp/readonly` (entfällt mit
`--disable-builtin-mcps`) und `/.well-known/*` (Vertrag 8). Ein öffentlicher Endpunkt kam nicht dazu: Keiner ist für diesen
Host belegt, der über die gemessenen hinausgeht. Einen Pfad außerhalb der Liste lehnt der Halter mit `halter.pfad_verboten` ab
und schreibt eine Kettenzeile mit Methode und Pfad, nie Inhalt (Halter-Vertrag, Abschnitt 9). Die Leitung entscheidet beim
ersten Start jede fehlende Regel einzeln anhand der Kette. `pruefen.py` prüft: kein Teilbaum an einem Ziel mit Schlüssel,
jeder gemessene Pfad geht durch, und Pfade außerhalb der Liste (`GET /copilot_internal/v2/token` an beiden Hosts,
`POST /v1/fremd`, der Unterpfad `GET /models/x`, die falsche Methode `POST /models` und `GET /chat/completions`; seit 15.12.2026
an den drei Hosts `POST /meta`, `GET /meta/x` und `GET /metax`) gehen nicht
durch. Gegenprobe gemessen: Mit der alten Liste meldet `pruefen.py` 7 Fehler.

### Erststart-Profil (Entscheid der Leitung, 25.11.2026)

**Die Leitung hat für den ersten echten Start mit Token entschieden: Am gebundenen Ziel `api.individual.githubcopilot.com`
gelten zuerst nur `GET /models`, `POST /chat/completions` und `GET /meta` (Entscheid des Orchestrators, 15.12.2026; alt: nur
`GET /models` und `POST /chat/completions`), und das Modell ist fest gewählt, nie `auto`.**

**`GET /meta` im Erststart (Entscheid des Orchestrators, 15.12.2026).** Die Copilot CLI 1.0.117 ruft `GET /meta` als ersten
Modellabruf auf; ohne Antwort endet der Start mit „Access denied by policy settings“ (Lage des Orchestrators, Windows-VM, M9,
12.12.2026). Der Pfad steht in `erststart.json` an allen drei Hosts. Der Schalter `erststart_antwortform` des Postinst bleibt bei
`GET /models` und `POST /chat/completions`: Die Antwortform von `GET /meta` ist nicht gemessen, und der Postinst leitet die Regel
ohne diese Prüfung in `halter.json` ab. Offen: Entscheid des the maintainers, ob `GET /meta` den Schalter bekommt.

**„Fest gewählt“ heißt ab dem Entscheid des Orchestrators, 29.11.2026: Die Werkbank übergibt immer ein bestimmtes Modell mit
`--model <id>`, aus der Liste des Halters (Vertrag `modellwahl`).** Die Route `copilot` des Profils trägt dafür kein festes
`modell` mehr; das Modell ist der erste wählbare Eintrag der Liste, so wie das Konto es erlaubt. Der Kern vom 25.11.2026 bleibt:
nie `auto`, weil `POST /auto` der CLI ein `access_token` gibt. Auch kein Eintrag der Liste, dessen Name `auto` als eigenes
Glied führt (etwa `gpt-5.6-luna-free-auto`), ist wählbar (Vertrag `modellwahl`, Abschnitt 4, Nachtrag 2). alt: „fest gewählt“ hieß das feste Modell `gpt-6-luna` an der Route `copilot`. Grund des
Wechsels: Mit einem Konto, das `gpt-6-luna` sperrt, endete der Probelauf mit `modellwahl.modell_nicht_waehlbar`.

Grund für die zwei Pfade: „Gemessen“
heißt bei den sieben Pfaden des Nachtrags N1 nur, dass die CLI sie ruft, nicht, dass ihre Antwort kein Token trägt. Die übrigen
fünf Pfade (`GET /responses`, `POST /auto`, `POST /models/session`, `POST /models/session/intent`, `POST /agents/sessions`) sind
beim ersten Start nicht freigeschaltet. Eine Anfrage der CLI dorthin endet beim Halter mit `halter.pfad_verboten` und steht mit
Methode und Pfad in der Kette (Halter-Vertrag, Abschnitte 4 und 9). Für jeden weiteren Pfad misst der Halter vor der Freigabe
die Form der Antwort (Halter-Vertrag, Abschnitt 4, „Antwortform im Erststart“); enthält ein Feldname `token`, `secret`, `key`,
`session` oder `credential`, bleibt der Pfad zu, bis die Leitung entscheidet.

**Wer das Profil einsetzt (Entscheid der Leitung, 25.11.2026): das Paket.** Das deb liefert `erststart.json` als
`/usr/share/werkbank/probelauf/erststart.json` neben der Vorführ-Vorlage. `postinst` baut daraus `/etc/werkbank/halter.json`
(Schritt 2c: zwei Pfade am Modell-Host und der Schalter `erststart_antwortform` des Halters für genau diese zwei) und kopiert daraus
die Arbeitskopie der Einstellungen, aus der „Lauf starten“ die Route nimmt (alt: „Route und Modell“; Paketvertrag `rust/spec/paket/README.md`,
Nachtrag Erststart und Abschnitt „halter.json“). Die Vorführdatei bleibt unverändert. Der Läufer setzt nichts ein.

Das Profil ist die eigene Datei `erststart.json` neben `vorfuehrung.json`, ein Datensatz der Fassung 2 ohne neues Feld. Sie
entsteht in `bau-faelle.py` (`ERSTSTARTDATEI`) aus der Vorführdatei, ändert genau eine Stelle an der Route `copilot` und
fügt den Block `effort` hinzu (alt: „ändert genau zwei Stellen“, mit `modell`):

| Stelle | Vorführdatei | Erststart-Profil |
|---|---|---|
| `pfade` am Ziel `api.individual.githubcopilot.com` | die acht Pfade: die sieben des Nachtrags N1 und `GET /meta` (alt: „die sieben Pfade des Nachtrags N1“) | nur `GET /models`, `POST /chat/completions` und `GET /meta` (alt: „nur `GET /models` und `POST /chat/completions`“) |
| `modell` der Route | fehlt | fehlt (Entscheid des Orchestrators, 29.11.2026; alt: `gpt-6-luna`); das Modell kommt aus der Liste des Halters |
| Block `effort` | fehlt (kein Effort wählbar) | eine Grenze: `copilot`, Klasse `internal`, Modell `gpt-6-luna`, erlaubt `none` und `low` |

Herkunft der Grenze im Block `effort` (Entscheid des Orchestrators, 28.11.2026): Ohne Option sendet die Copilot CLI 1.0.88 mit
`gpt-6-luna` das Feld `reasoning_effort` mit `medium`; mit `--reasoning-effort none` fehlt das Feld (gemessen am 27.11.2026
ohne Konto, über den Halter). Der Block hat keine Vorgabe: Ein Start ohne `effort` bleibt gültig, und „Lauf starten“ gibt dann
`--reasoning-effort none` weiter (Nachtrag 28.11.2026, Vertrag 1, Abschnitt „Effort immer ausdrücklich“; alt: „setzt dann keine
Option“). Ein Start mit `effort` `none` oder `low` geht durch; jeder andere Wert endet mit `start.effort_grenze` (Vertrag 1).

Herkunft des Modellnamens der Grenze: Die Copilot CLI 1.0.88 wählte mit `--model auto --auto-tier efficiency` das Modell
`gpt-6-luna` und verbrauchte eine Chat-Einheit, kein Premium-Modell (gemessen am 20.11.2026, Vertrag 1,
`rust/spec/start/README.md`, Abschnitt zu `copilot`). Die Grenze bleibt nach dem Entscheid vom 29.11.2026 unverändert und greift
nur, wenn die Wahl `gpt-6-luna` trifft. Grund: Für `gpt-6-luna` ist gemessen, dass die CLI ohne Option `medium` sendet und mit
`none` kein Feld; diese Grenze hält den Effort dort bei `none` oder `low`. Für ein anderes Modell gilt keine Grenze: Die Wahl
nimmt keinen Effort aus der Grenze, und „Lauf starten“ gibt den Rückfall `none` weiter (Vertrag 1, „Effort immer ausdrücklich“;
Läufer, `rust/spec/vorfuehrung/laeufer/README.md`, Punkt „Effort“). Die Grenze behält darum ihr `modell`: Eine Grenze ohne
`modell` lehnt einen Start ohne Modell mit `start.effort_grenze` ab (gemessen, Vertrag `modellwahl`, Abschnitt 5, Punkt „Grenze“).
alt: „Herkunft des Modellnamens“ begründete das feste Modell der Route. Mit `modell` an der Route legte Vertrag 1 das Modell
fest: Der Start musste `modell` gleich `gpt-6-luna` tragen (`start.modell_route`), und „Lauf starten“ hängte
`--model gpt-6-luna` an, nie `--model auto`. Dass der Plan des Kontos dieses Modell anbietet, war nicht gemessen.

Ohne `modell` an der Route prüft Stufe 15 von Vertrag 1 nicht mehr; das Modell des Starts setzt der Läufer oder der Dienst aus
der Liste (Vertrag `modellwahl`, Abschnitt 5, Weg (b); Läufer, Punkt „Wahl“). Die Vorgabe der Firma (`vorgabe.json`, eine Kopie
des Profils) legt damit auch kein Modell fest (Abschnitt „Vorgabe der Firma für die Netzziele“, Punkt `modell`). Alle anderen Ziele (`api.github.com` mit
den zwei genauen Pfaden, `api.githubcopilot.com`, Telemetrie, `exp`), Klassen, Kunden und der Block `harness` sind wie in der
Vorführdatei.

Fall: `gueltig-erststart` (gültig). `pruefen.py` prüft zusätzlich (`erststart_pruefen`): Schema, genau die zwei Pfade am
Modell-Host, jeder der fünf übrigen Pfade geht nicht durch, die Route `copilot` trägt kein `modell` (alt: „`modell` ist ein
Text und nicht `auto`“), der Block `effort` ist genau der oben genannte, und außer den Pfaden und dem Block gleicht die Datei
`vorfuehrung.json`. Bei jedem Lauf prüft `pruefen.py` als Gegenprobe dasselbe Profil mit `modell: gpt-6-luna` und mit
`modell: auto` an der Route; beide müssen durchfallen. Die Erwartung des Falls nennt unter `efforts` für `copilot` mit
`gpt-6-luna` an der Route `copilot` genau `none` und `low`, für `gpt-4.1`, für `auto` und für `pi` keinen Wert (alt: ohne
`gpt-4.1`). Gegenprobe gemessen (Fassung vom 25.11.2026): Mit `modell: auto`, einem zusätzlichen `POST /auto` und einer
geänderten Kundenfreigabe meldete `pruefen.py` 4 Fehler. Dass jeder der fünf Pfade im Halter `halter.pfad_verboten` mit
Kettenzeile ergibt, prüfen die Halter-Fälle `s15-erststart-*` und der Test
`tests/dienst.rs` `erststart_sperrt_die_fuenf_pfade_mit_kettenzeile` im Crate `halter`.

Der echte Lauf hat an `api.individual.githubcopilot.com` zusätzlich `GET /responses` gemessen, ein
WebSocket-Upgrade. Der Pfad steht seit dem Nachtrag N1 als genauer Pfad in der Liste (alt: `GET /*` traf ihn), und
`pruefen.py` prüft, dass die Datei ihn zulässt. Ziel und Modell der Route `lokal` zeigen
bis zum Bau des Gateway-Wegs auf ein kleines Modell über Ollama auf dem Vorführrechner. Am Ende werden nur diese zwei Werte
getauscht: die Basis-URL eines OpenAI-kompatiblen Modell-Gateways (`https`, im Firmennetz) und sein Modellname (Form
`namensraum/modell:groesse`). Der Schlüssel des Gateways steht nie in dieser Datei (OPEN 8). Den Tausch macht der Admin
(Entscheid des Orchestrators, 29.11.2026): `sudo werkbank-gateway setzen <adresse> [<modell>]` setzt beide Werte in der Vorgabe der Firma
und in der Arbeitskopie gleich (Abschnitt „Vorgabe der Firma für die Netzziele“, Punkt „Gateway setzen“; Paketvertrag, Abschnitt
„werkbank-gateway“). Die Form prüft der Befehl mit dem Leser dieses Vertrags; eine zweite Fassung der Regel gibt es nicht. alt: ohne
Angabe, wer tauscht.

### Plan Business (Nachtrag Business, 26.11.2026)

**Die Route `copilot` trägt die Ziele der Pläne individual und Business nebeneinander.** Die Ziele des Plans individual bleiben
unverändert (eigene Tests); die Ziele des Plans Business kommen hinzu, in `vorfuehrung.json` und in `erststart.json`, und damit in die
Vorgabe der Firma (Abschnitt „Vorgabe der Firma für die Netzziele“).

Quelle ist die GitHub-Doku „Copilot allowlist reference“
(`https://docs.github.com/en/copilot/reference/copilot-allowlist-reference`, gelesen am 26.11.2026). Für den Plan Business nennt sie genau
einen Eintrag, `https://*.business.githubcopilot.com` („Allows access to authorized users via a the test account plan“), und keinen
einzelnen Host. Ebenso nennt sie für individual nur `https://*.individual.githubcopilot.com`.

**Form: einzelne Hosts unter der Unterdomänen-Form, nicht die Form selbst.** Die Form der Doku träfe jeden Namen unter
`business.githubcopilot.com`, auch einen, den erst der Agent wählt. Die einzelnen Hosts liegen alle unter ihr, also trägt die Doku sie;
sie sind die engere Form. Der Schlüssel steht nie an einer Unterdomänen-Form (Stufe 31, Fälle `schluessel-unterdomaene-business*`).

| Ziel | Schlüssel | Pfade | Herkunft |
|---|---|---|---|
| `api.business.githubcopilot.com` | ja | dieselben genauen Pfade wie am Modell-Host `api.individual.githubcopilot.com` (Vorführdatei: sieben, Erststart-Profil: zwei) | hergeleitet: der Wert von `endpoints.api` nach dem gemessenen Muster des Plans individual; mit Business nicht gemessen |
| `telemetry.business.githubcopilot.com` | nein | `POST /telemetry` | aus dem Betrieb mit dem Plan Business gemeldet, nicht selbst gemessen; Pfad wie bei individual |
| `exp.business.githubcopilot.com` | nein | `POST /api/v1/assignments` | hergeleitet aus `exp.individual.githubcopilot.com` (gemessen), mit Business nicht gemessen |

`api.github.com` (zwei genaue Pfade) und `api.githubcopilot.com` (ein Pfad) gelten für beide Pläne und bleiben, wie sie sind. Ruft die
CLI mit Business einen Host oder Pfad, der hier fehlt, scheitert der Aufruf sichtbar (Halter `halter.pfad_verboten` oder 403 des
Modellwegs, fail closed); die Leitung entscheidet die Regel dann anhand der Kette.

`pruefen.py` prüft an beiden Dateien (`plaene_pruefen`): Der Schlüssel steht genau an `api.github.com`, `api.githubcopilot.com` und den
beiden Modell-Hosts, nie an einer Unterdomänen-Form. Beide Modell-Hosts tragen dieselben Pfade. Beide Telemetrie-Ziele stehen ohne
Schlüssel mit genau `POST /telemetry`. Die gemessenen Pfade und die Pfade außerhalb der Liste prüft es an beiden Modell-Hosts; im
Erststart-Profil gelten an beiden genau die zwei Pfade.

## Fassung 2: Ziel, Modell und Netzziele (Nachtrag 20.11.2026)

**Entscheidung: neue Fassung statt Erweiterung der Fassung 1.** Fassung 1 bleibt unverändert gültig; eine Datei mit
`fassung: 1` kennt `ziel`, `modell` und `netzziele` an einer Route nicht (`einst.schluessel_unbekannt`). Fassung 2 macht
`netzziele` an jeder Route zur Pflicht und `ziel` an jeder lokalen Route; `modell` ist an jeder Route optional (Abschnitt
„Lokale Route ohne Modell“; alt: `ziel` und `modell` an jeder lokalen Route). Gründe: Die Crates `einstellungen` und `start` werden gerade
nach Fassung 1 gebaut; ihre Fälle und Codes bleiben gleich, Fassung 2 kommt als Zusatz dazu. Optionale Felder in
Fassung 1 hätten eine fehlende Liste mehrdeutig gemacht („vergessen“ oder „nichts erlaubt“). In Fassung 2 steht die
Netzgrenze immer ausdrücklich in der Datei. Eine Leserin der Fassung 1 lehnt eine Datei der Fassung 2 mit
`einst.fassung_unbekannt` ab, nie still mit falscher Netzgrenze.

**Fassung 1 im Betrieb.** Eine Route der Fassung 1 hat keine Netzziele: Der Einschluss lässt nichts hinaus. Eine
lokale Route der Fassung 1 hat kein Ziel: „Lauf starten“ startet darauf keinen Harness (`lauf.ziel_fehlt`,
Vertrag 1).

**Route in Fassung 2:** zusätzlich zu `schluessel`, `art` und `klasse`:

| Feld | Typ | Grenzen | Bedeutung |
|---|---|---|---|
| `ziel` | Text | nur bei `art: lokal`, dort Pflicht; bei `art: cloud` verboten | Basisadresse des Modells im OpenAI-Sinn, mit `/v1` am Ende; der Modellweg (Vertrag 1, `rust/spec/modellweg/`) ruft `<ziel>/chat/completions` auf. Siehe unten |
| `modell` | Text | optional (alt: bei `art: lokal` Pflicht); 1 bis 128 Zeichen aus `[A-Za-z0-9._:/@+-]` wie `modell` in Vertrag 1 | lokal: steht es, das einzige Modell, das der Modellweg durchlässt; fehlt es, kommt das Modell aus dem Start (Abschnitt „Lokale Route ohne Modell“). Cloud: fehlt das Feld, wählt der Harness das Modell (Copilot); steht es, legt die Route das Modell fest. Steht `modell` an der Route, muss `modell` im Start gleich sein (Vertrag 1, `start.modell_route`) |
| `netzziele` | Liste von Netzzielen | Pflicht, 0 bis 64, ohne Doppel; bei `art: lokal` genau 0 | Ziele, die der Agent der Route außerhalb des Rechners erreichen darf |
| `eingeschraenktes_token` | Wahrheitswert, optional, Vorgabe `false` | `true` nur an einer Route mit mindestens einem Ziel mit `schluessel: true` (Stufe 37) | Admin-Schalter (Nachtrag Business, Abschnitt „Admin-Schalter `eingeschraenktes_token`“) |

**Lokale Route ohne Modell (Entscheid der Leitung, 30.11.2026).** Eine lokale Route der Fassung 2 darf `ziel` ohne
`modell` tragen. Das Modell kommt dann aus dem Start: Vertrag 1 Schritt 4a verlangt nur `ziel`, und der Aufruf gibt das
Modell des Starts an den Modellweg und an den Harness. Welche Modelle ein Start dort nennen darf, regelt der Vertrag
`modellwahl` („wählbar“); den Rückfall und die Liste der Startwahl baut der Dienst. Ein Start ohne Modell endet auf einer
solchen Route vor jedem Kind (Vertrag 1, Schritt 4a). Ohne `ziel` bleibt eine lokale Route ungültig, mit oder ohne
`modell` (Stufe 18, `einst.ziel_art`). Grund: Ein Server mit mehreren Modellen braucht eine Route, an der der Nutzer das
Modell wählt; nur Fassung 2 kennt ein Ziel und die Netzgrenze. Fälle: `modell-fehlt-lokal` (gültig), `ziel-fehlt-lokal`
und `ziel-fehlt-lokal-ohne-modell` (je `einst.ziel_art`). alt: `modell` war an einer lokalen Route Pflicht, und
`modell-fehlt-lokal` erwartete `einst.ziel_art`.

**Netzziel:** `{"host": <Text>, "port": <Ganzzahl>, "zugriff": <Text>, "schluessel": <bool>, "pfade": [...]}`.
`host`, `port` und `zugriff` sind Pflicht; `schluessel` und `pfade` stehen genau bei `zugriff: kopf-einsetzen` und sind
dort Pflicht. Geschlossene Form. Doppelt heißt: dasselbe Paar `host`/`port` zweimal, gleich mit welcher Zugriffsart.

- `zugriff` ist die Zugriffsart nach A141 und **Pflicht**. Eine fehlende Angabe ist ein Ladefehler
  (`einst.schluessel_fehlt`); es gibt keine Vorgabe, damit nichts still offen steht.
  - `verbinden`: nur der Aufbau einer TCP-Verbindung, für TLS als Tunnel ohne Prüfung des Inhalts.
  - `http-lesen`: nur `GET` und `HEAD` über unverschlüsseltes HTTP.
  - `kopf-einsetzen`: Der Modellweg (Vertrag 1; Vertrag 8 `rust/spec/modellweg/`, Betriebsart `kopf-einsetzen`)
    beendet TLS für diesen Host mit der Wegwerf-CA der Sitzung und lässt nur die Paare aus `pfade` durch. Bei
    `schluessel: true` ersetzt er `Authorization: Bearer <Platzhalter>` durch den Schlüssel der Route. Bei
    `schluessel: false` beantwortet er jede Anfrage mit einem Kopf `Authorization` mit 403 und schreibt eine
    Protokollzeile. Nach außen prüft er TLS mit dem Truststore des Wirts.
- `schluessel` (Wahrheitswert) sagt, ob der Schlüssel der Route an dieses Ziel gebunden ist. Die Schlüsseldatei selbst
  nennt nie diese Datei; ihren Pfad nimmt das Startprogramm aus seiner Konfiguration.
- `pfade`: 1 bis 32 Einträge `{"methode": <Text>, "pfad": <Text>}`, ohne Doppel. `methode` ist `GET`, `HEAD`, `POST`,
  `PUT`, `PATCH` oder `DELETE`, groß geschrieben. `pfad` ist eine Folge von `/<teil>` mit Teilen aus
  `[A-Za-z0-9._~-]`, ohne `.` und `..`, höchstens 256 Zeichen. Er trifft genau diesen Pfad. Endet er auf `/*`,
  trifft er jeden Pfad darunter (`/copilot_internal/*` trifft `/copilot_internal/user`, nicht
  `/copilot_internal`). `/*` allein trifft jeden Pfad. Andere Platzhalter, `/` allein, `/` am Ende,
  `?` und `%` gibt es nicht.
- Der Modellweg vergleicht den Pfad der Anfrage ohne den Anfrageteil nach `?`. Eine Anfrage mit `.` oder `..` als
  Teil, mit `//` oder mit `%` im Pfad lehnt er ab, bevor er vergleicht. Methode und Pfad setzt er an jedem Ziel mit
  `kopf-einsetzen` durch. Ein Verstoß bekommt 403 und eine Protokollzeile, die ihn von einer erlaubten Anfrage
  unterscheidet (Vertrag 8, Protokollzeile).

**Kein Tunnel zu einem Git-Host** (`einst.verbinden_git_host`, Stufe 41, Nachtrag 08.12.2026, Entscheid des Inhabers des
Export-Tors): Ein Ziel mit `verbinden` darf nicht Port 22, 2222, 7999 (Bitbucket Server) oder 29418 (Gerrit; D6) haben und nicht `github.com`, `gitlab.com`, `bitbucket.org`,
`codeberg.org`, `dev.azure.com`, `vs-ssh.visualstudio.com`, `gitea.com`, `sr.ht` (sourcehut) oder eine Unterdomäne davon sein
(`altssh.bitbucket.org`, `ssh.dev.azure.com`, `git.sr.ht`), auch nicht in Unterdomänen-Form (`*.github.com`); ebenso kein Name,
dessen erster Teil `git` ist (`git.firma.example`; Nachtrag 08.12.2026, G3, Fälle `verbinden-git-…`). Die Liste ist Bequemlichkeit,
die Grenze ist E5; selbst gehostete Git-Server fängt nur die Netzgrenze (OPEN 20 bleibt).
alt: nur Port 22, `github.com` und `gitlab.com`; bis D6 ohne 7999 und 29418. Der Vergleich nimmt den Host ohne `*.`, ohne Punkte am Ende und ohne
Groß- und Kleinschreibung; eine solche Schreibweise meldet zuvor Stufe 25 (Fälle `verbinden-git-…`). Grund: Durch einen
Tunnel ginge ein `git push` am Export-Tor vorbei, das nur den Push über den Hook sieht. `http-lesen` und `kopf-einsetzen`
bleiben erlaubt, denn dort sieht der Modellweg jede Anfrage (Fall `gueltig-kopf-github`). alt: Ein Tunnel durfte jeden Host
erreichen.

**Zwei Regeln für eine Cloud-Route mit Schlüssel** (mindestens ein Ziel mit `schluessel: true`):

- **Kein Ziel mit `verbinden`** (`einst.verbinden_mit_schluessel`). Grund: Ein Tunnel ist ungeprüft. Durch ihn kann der
  Agent unter einem erlaubten Namen einen anderen `Host`-Kopf schicken. Ein CDN leitet die Anfrage dann an einen
  fremden Dienst weiter (Domain Fronting). So entstünde neben dem geprüften Weg ein Ausweg, den weder Pfadliste noch
  Protokoll sehen. `http-lesen` bleibt erlaubt, denn dort sieht der Modellweg jede Anfrage.
- **Kein Schlüssel an einem Ziel in Unterdomänen-Form** (`einst.schluessel_unterdomaene`). Grund: Der Schlüssel ginge
  an jeden Namen unter der Domäne, auch an einen, den erst der Agent wählt. Ein Ziel ohne Schlüssel darf die Form
  tragen.

**Form von `host` und `port`:**

- `host` ist ein Name aus mindestens zwei Teilen, getrennt durch `.`. Jeder Teil hat 1 bis 63 Zeichen aus `[a-z0-9-]`
  und beginnt und endet nicht mit `-`. Der letzte Teil beginnt mit einem Buchstaben, damit keine IPv4-Adresse als Name
  durchgeht. Höchstens 253 Zeichen. Kein Großbuchstabe, kein Schema, kein Port im Text, kein Punkt am Ende.
- Verboten sind `localhost` und jeder Name, der auf `.localhost` endet.
- **Unterdomänen-Form:** `*.` vor einem Namen aus mindestens zwei Teilen, etwa `*.githubcopilot.com`. Sie trifft jeden
  Namen, der auf `.githubcopilot.com` endet und davor mindestens einen Teil hat (`api.githubcopilot.com`,
  `api.business.githubcopilot.com`), aber nicht `githubcopilot.com` selbst. Andere Platzhalter gibt es nicht: kein `*`
  allein, kein `*` in der Mitte, kein `*.com`.
- `port` ist eine Ganzzahl von 1 bis 65535. Ein Netzziel trifft nur genau diesen Port.

Grund für „0 Netzziele bei lokaler Route“: Eine lokale Route darf Kundendaten sehen. Jedes weitere Ziel wäre ein Weg,
auf dem Kundendaten den Rechner verlassen. Der Einschluss kennt für eine lokale Sitzung kein Ziel außer dem
Modellweg aus Vertrag 1; nur dieser verbindet zum Ziel. Ein weiteres Ziel im Firmennetz braucht eine spätere Fassung (OPEN 6).

**Ziel:** ein Text, höchstens 256 Byte, ASCII, in der Form `<schema>://<host>:<port><pfad>`.

- `schema` ist der Text vor dem ersten `:`; erlaubt sind nur `http` und `https`, klein geschrieben.
- `host` ist ein Name nach den Regeln oben (auch ein einzelner Teil ist hier der Form nach erlaubt) oder eine IPv4-Adresse
  aus vier Dezimalteilen von 0 bis 255 ohne führende Null. Besteht ein Host nur aus Ziffern und Punkten, muss er eine
  solche IPv4-Adresse sein. IPv6, Nutzerteil (`nutzer@`), Anfrage (`?`) und Anker (`#`) gibt es nicht.
- `port` ist Pflicht: Dezimalziffern ohne führende Null, höchstens fünf Stellen, Wert 1 bis 65535.
- `pfad` ist eine Folge von `/<teil>` mit Teilen aus `[A-Za-z0-9._~-]`, ohne `.` und `..` als Teil. Der letzte Teil ist
  genau `v1`, ohne `/` danach. Beispiele: `/v1`, `/api/v1`.
- **Hostregel:** Eine IPv4-Adresse muss Loopback (`127.0.0.0/8`) oder privat (`10.0.0.0/8`, `172.16.0.0/12`,
  `192.168.0.0/16`) sein. `http` gilt nur für genau `127.0.0.1`; jedes andere Ziel braucht `https`, auch `localhost`
  und eine private Adresse. Das folgt Vertrag 8 (Abschnitt 6: `http` nur für `127.0.0.1` und `[::1]`; IPv6 kennt
  diese Fassung nicht). Klartext bleibt so auf dem Rechner, und ein öffentliches Ziel kann sich nicht als lokale Route
  ausgeben. Für `https` nutzt der Modellweg immer den Truststore des Systems; die Datei kennt kein eigenes CA-Bündel (Vorgabe der
  Organisation).
- **Name im Firmennetz (Entscheid des Orchestrators E2, 03.12.2026).** Die Datei prüft nur die Form eines Namens. Der Modellweg
  verbindet zu einem Ziel mit Namen nur, wenn **jede** Adresse, auf die der Name auflöst, Loopback oder privat ist: IPv4
  `127.0.0.0/8`, `10.0.0.0/8`, `172.16.0.0/12`, `192.168.0.0/16`, IPv6 `::1` und `fc00::/7`. Steht in der Antwort eine andere
  Adresse, verbindet er nicht (fail closed). Er prüft **jede Auflösung neu** und hält keine frühere private Antwort fest; er verbindet
  genau zu einer geprüften Adresse, ohne zweite Auflösung dazwischen. So rutscht ein späterer Wechsel des Namens auf eine öffentliche
  Adresse nicht durch. Das gilt in jeder Fassung. Nur der Admin-Schalter `ziel_oeffentlich` der Fassung 3 (Abschnitt „Fassung 3“)
  erlaubt einem Ziel mit Namen eine öffentliche Adresse. Nicht privat sind auch `100.64.0.0/10` (Shared Address Space, den auch
  Tailscale nutzt) und Link-Local (`169.254.0.0/16`, `fe80::/10`); ein Firmennetz über Tailscale braucht darum den Admin-Schalter
  (Entscheid des Orchestrators, 03.12.2026). Der Modellweg lehnt mit Exit 69 `mw.ziel_oeffentlich` ab (Vertrag 8, Schritt 6 und Abschnitt 6;
  OPEN 16). alt: „Ob ein Name im Firmennetz auflöst, prüft die Datei nicht (OPEN 7).“ alt (Code): „Den Code der Ablehnung legt
  Vertrag 8 fest (OPEN 16).“

**Bezugsfassung für die Stufen 3 und 5.** Die Stufen 3 und 5 laufen vor der Typprüfung der Fassung. Sie nehmen die Form
der Fassung 2, wenn `fassung` eine JSON-Zahl mit dem Wert 2 ist (auch `2.0`); sonst die Form der Fassung 1. So bleibt
der Code jeder Datei der Fassung 1 gleich, und `2.0` mit den Feldern der Fassung 2 ergibt `einst.typ_falsch`.

## Fassung 2: Block `mcp` (Nachtrag 20.11.2026)

Der Block ist **optional** und steht nur in Fassung 2 (in Fassung 1 ist `mcp` ein unbekannter Schlüssel). Er gibt der
Entscheidungsstelle (Vertrag 6) die Zuordnung der Werkzeuge je MCP-Server. Die Form ist wortgleich aus Vertrag 6,
Abschnitt 2 übernommen; ändert sich dort etwas, ändert sich diese Stelle mit.

**Fehlt der Block, ist kein MCP-Server freigegeben (fail closed).** Jede bisherige Datei der Fassung 2 bleibt gültig;
keine Erwartung eines bestehenden Falls ändert sich.

```json
"mcp": {"tickets":  {"lesen": ["get"], "schreiben": ["update"], "freigabe": true, "frist_ms": 60000, "einloesefrist_ms": 30000},
        "notizen":  {"lesen": [], "schreiben": ["anlegen"], "freigabe": false},
        "such-mcp": {"lesen": ["brain_suche"], "schreiben": []}}
```

| Feld in `mcp.<server>` | Form | Bedeutung |
|---|---|---|
| Schlüssel des Servers | Kennung, höchstens 64 Server | nie ein Anzeigename; für den Such-Server von Vault ist es `such-mcp` |
| `lesen`, `schreiben` | Liste von Werkzeugnamen, Pflicht, je höchstens 256, ohne Doppel | Werkzeugname: `^[A-Za-z0-9][A-Za-z0-9._-]{0,127}$`; kein Name in mehr als einer der drei Listen |
| `umkehrbar` | Liste von Werkzeugnamen, optional (fehlt: leer), höchstens 256, ohne Doppel (Nachtrag 18.12.2026) | Werkzeuge, deren Wirkung sich rückgängig machen lässt; Form des Namens wie `lesen`. Was die Stelle damit tut, steht in Vertrag 6, Abschnitt 19.1 |
| `inventar_freigegeben` | Wahrheitswert, Vorgabe `false` (Nachtrag 18.12.2026) | Freigabe des Inventars dieses Servers durch einen Admin; ohne `true` erreicht kein Aufruf des Servers sein Backend (Vertrag 6, fail closed). Die Datei schreiben nur Admins |
| `review_by` | Text `JJJJ-MM-TT`, optional (Nachtrag 18.12.2026) | ein gültiger Kalendertag ab dem Jahr 1970: der letzte Tag, an dem der Server gilt (Vertrag 6, Abschnitt 19.2); ohne Feld keine Sperre |
| `freigabe` | Wahrheitswert, Vorgabe `true` | Freigabe je Schreibaufruf für diesen Server |
| `frist_ms` | Ganzzahl 1 bis 86 400 000, Vorgabe 60 000 | längste Frist für die Entscheidung eines Menschen |
| `einloesefrist_ms` | Ganzzahl 1 bis 86 400 000, Vorgabe 300 000 | Frist zum Einlösen nach der Erteilung. Die Vorgabe ist 5 min, ein Admin darf bis 24 h erhöhen (Entscheidung vom 23.11.2026). alt: Vorgabe 60 000 |

- Die Form ist geschlossen: ein unbekannter Schlüssel im Block oder in einem Server ist `einst.schluessel_unbekannt`.
- Es gibt keinen Sammelcode für den Block. Die Fehler fallen in die vorhandenen Stufen, in deren Reihenfolge über die
  ganze Datei: `einst.schluessel_unbekannt`, `einst.schluessel_fehlt` (`lesen` oder `schreiben` fehlt), `einst.typ_falsch`
  (auch `mcp` als Liste und eine Frist, die keine Ganzzahl ist), `einst.anzahl` (mehr als 64 Server, mehr als 256
  Werkzeuge in einer Liste), `einst.kennung_form` (Server oder Werkzeug), `einst.kennung_doppelt` (derselbe Name zweimal
  in einer Liste).
- Nachtrag 18.12.2026: `umkehrbar` als Text ist `einst.typ_falsch`, ein Name zweimal darin `einst.kennung_doppelt`, ein Name in
  zwei der drei Listen `einst.mcp_doppelt`. `review_by`, das kein Text ist, ist `einst.typ_falsch`; ein Text, der kein Kalendertag
  `JJJJ-MM-TT` ab 1970 ist (auch `2027-02-29`, `2027-04-31`, `1969-12-31`, eine einstellige Zahl), ist `einst.datum_form` (Stufe 48,
  nach allen bisherigen Stufen).
- Zwei Codes sind neu und stehen nach allen bisherigen Stufen: `einst.frist_bereich` (Stufe 32: eine Frist außerhalb von
  1 bis 86 400 000) und `einst.mcp_doppelt` (Stufe 33: ein Werkzeug steht in `lesen` und in `schreiben` zugleich). Ein
  Server, der zweimal im Objekt `mcp` steht, ist ein doppelter JSON-Schlüssel und damit `einst.json_ungueltig`
  (Stufe 2); ein Wert für `einst.mcp_doppelt` entsteht dort nicht.
- Dieser Vertrag legt nur die Form fest. Was die Stelle mit der Zuordnung tut (ein Werkzeug ohne Zuordnung gilt als
  schreibend), steht in Vertrag 6. `zweite_person` und `senken_zweite_person` gehören nicht zu Fassung 2.
- Fälle: `gueltig-mcp*`, `gueltig-ohne-mcp`, `mcp-*` (dazu seit 18.12.2026 `mcp-pruefdatum-*`, `mcp-*-umkehrbar*`, `mcp-*-vor-pruefdatum`).
- Typisierte Sicht (Crate `einstellungen`): `Einstellungen::mcp()` liefert die Server in der Reihenfolge der Datei,
  `Einstellungen::mcp_server(name)` den Server mit genau diesem Schlüssel. Der Typ `McpServer` hat die Methoden `name`,
  `lesen`, `schreiben`, `umkehrbar`, `freigabe`, `frist_ms`, `einloesefrist_ms`, `review_by` (der Text der Datei) und
  `inventar_freigegeben` (Vorgabe `false`), `gesperrt_ab_ms` (Beginn des Folgetags von `review_by` in Millisekunden seit 1970-01-01 00:00:00 UTC; ab diesem Zeitpunkt ist
  der Server gesperrt; ohne Feld `None`); fehlende Felder haben die Vorgaben der Tabelle
  (`freigabe` wahr, `frist_ms` 60 000, `einloesefrist_ms` 300 000). Fehlt der Block (oder ist die Datei der Fassung 1), ist `mcp()` leer und
  `mcp_server` liefert nie einen Server: fail closed. Tests: `crates/einstellungen/tests/mcp.rs`.

## Fassung 2: Block `harness` (Nachtrag 20.11.2026, Projektentscheid)

Der Block ist **optional** und steht nur in Fassung 2 (in Fassung 1 ist `harness` ein unbekannter Schlüssel). Er trägt je
Harness Einstellungen für Läufe im Einschluss. Heute kennt er nur `copilot`. Die Copilot CLI fragt vor jedem Werkzeug
nach; diese Rückfrage bleibt die Vorgabe. Der Block darf sie für eine feste Liste von Werkzeugarten abschalten, und
nur für Läufe im Einschluss.

**Fehlt der Block, bleibt die Rückfrage (fail closed).** Jede bisherige Datei der Fassung 2 bleibt gültig; keine
Erwartung eines bestehenden Falls ändert sich.

```json
"harness": {"copilot": {"werkzeuge_ohne_rueckfrage": ["shell", "write", "such-mcp"]}}
```

| Feld | Form | Bedeutung |
|---|---|---|
| `harness` | Objekt, geschlossen, heute nur der Schlüssel `copilot` | Einstellungen je Harness |
| `harness.copilot.werkzeuge_ohne_rueckfrage` | Liste, Pflicht im Eintrag `copilot`, ohne Doppel | die Werkzeugarten, für die die Copilot CLI nicht zurückfragt |

- **Erlaubte Werte, genau drei:** `shell`, `write`, `such-mcp`. Der Vergleich ist wörtlich: `Shell`, ein leerer Text,
  ein Muster wie `shell(git:*)` und jede Option sind keine erlaubten Werte. Das gilt besonders für `allow-all-tools`,
  `allow-all-paths`, `allow-all-urls`, `allow-all` und `yolo`: Sie sind ein Ladefehler, weil sie der Einschluss nie
  freigibt. Ein einziger falscher Wert macht die ganze Datei ungültig.
- Die leere Liste ist gültig und heißt: Die Rückfrage bleibt für alles. Die Reihenfolge der Werte ist die der Datei;
  Vertrag 1 hängt sie in dieser Reihenfolge an den Startbefehl.
- Die Form ist geschlossen: ein unbekannter Schlüssel in `harness` (auch `claude` oder `pi`) oder in `copilot` ist
  `einst.schluessel_unbekannt`. Es gibt keinen Sammelcode: `einst.schluessel_fehlt` (`werkzeuge_ohne_rueckfrage` fehlt),
  `einst.typ_falsch` (`harness` oder `copilot` kein Objekt, die Werte keine Liste, ein Wert kein Text) und
  `einst.kennung_doppelt` (derselbe Wert zweimal) fallen in die vorhandenen Stufen. Der Code `einst.werkzeug_wert`
  ist neu und steht als Stufe 34 nach allen anderen: ein Text, der keiner der drei Werte ist.
- Vertrag 1 legt fest, was „Lauf starten“ damit tut: für jeden Wert genau `--allow-tool <wert>` am Startbefehl von
  `copilot`, sonst nichts, nie eine Option `--allow-all*`.
- Steht der Block, startet „Lauf starten“ unter Linux nur einen Harness, dessen eigene Lesewerkzeuge abgeschaltet und gemessen
  sind (heute nur `copilot`), solange die Werkzeug-Zelle verbotene Orte hat; sonst endet der Start mit
  `lauf.harness_form: lesewerkzeug` (Vertrag 1, Absatz „Sperre des Lesewerkzeugs“; Nachtrag 18.12.2026, Entscheid des
  Orchestrators, 18.12.2026). Fehlt der Block, ändert sich nichts. Der Lader liest dafür nur, ob der Block steht
  (`Einstellungen::harness_block`); Form und Codes bleiben.
- Steht der Block, startet „Lauf starten“ unter Linux pi mit `--tools bash,mcp__such_mcp__brain_suche` und opencode mit dem
  Eintrag `permission`, der jedes Werkzeug außer der Shell und der Suche verbietet (Vertrag 1, Absatz „Sperre des
  Lesewerkzeugs“, Punkt 3; Nachtrag 21.12.2026). Diese Schalter heben die Sperre nicht auf; sie sind nicht gemessen.
- Die Vorführdatei (`vorfuehrung.json`) setzt alle drei Werte.
- Fälle: `gueltig-harness*`, `gueltig-vorfuehrung-mit-werkzeugen`, `harness-*`.

## Fassung 2: Admin-Schalter `eingeschraenktes_token` (Nachtrag Business, 26.11.2026)

Das Feld ist **optional** und steht nur an einer Route der Fassung 2 (in Fassung 1 ist es ein unbekannter Schlüssel). Es bestimmt nur,
welches Token der Halter an den Zielen der Route mit `schluessel: true` einsetzt. Sonst ändert es nichts: nicht die Ziele, nicht die Pfade,
nicht den Start.

- **Fehlt das Feld oder ist es `false` (Vorgabe aus), ändert sich nichts.** Der Halter setzt das Token der Geräte-Anmeldung ein, das
  Geheimnis `anmeldung.<route>` (Halter-Vertrag, Abschnitt 1). Jede bisherige Datei der Fassung 2 bleibt gültig; keine Erwartung eines
  bestehenden Falls ändert sich.
- **`true`:** Der Halter setzt das eingeschränkte Token der Admins ein, ein fine-grained Token mit der Berechtigung „Copilot Requests“.
  Es ist das Geheimnis `anmeldung.<route>.eingeschraenkt`. `postinst` schreibt diesen Namen in `halter.json` (Paketvertrag, Abschnitt
  „halter.json“); kein Ziel nennt dann `anmeldung.<route>`.
- **Gesetzt ohne vorhandenes Token: fail closed.** Fehlt das Geheimnis, meldet der Halter `halter.kein_schluessel`, und der Modellweg
  startet nicht (`mw.halter_kein_schluessel`, Exit 78, Vertrag 8). Es gibt keinen Rückfall auf das Token der Geräte-Anmeldung, denn
  `halter.json` nennt je Ziel genau ein Geheimnis.
- Ein Wert, der kein Wahrheitswert ist, ist `einst.typ_falsch` (Stufe 6), auch `1`, `"ja"` und `null`. `true` an einer Route ohne Ziel mit
  `schluessel: true` (auch an jeder lokalen Route) ist der neue Code `einst.token_ohne_schluessel` (Stufe 37, nach allen anderen): Der
  Schalter liefe ins Leere.
- Wie das eingeschränkte Token in die Ablage des Halters kommt, legt dieser Vertrag nicht fest (OPEN 14). Die Vorführdatei und das
  Erststart-Profil setzen den Schalter nicht.
- Typisierte Sicht: `Route::eingeschraenktes_token()` liefert `true` nur, wenn die Datei `true` sagt. Tests:
  `crates/einstellungen/tests/token.rs`.
- Fälle: `gueltig-eingeschraenktes-token*`, `gueltig-erststart-eingeschraenktes-token`, `eingeschraenktes-token-*`.

## Fassung 2: Block `effort` (Nachtrag 26.11.2026, Entscheid des Betreibers E2)

Der Block trägt die **Grenzen des Efforts**, die die Admins setzen (E2, `rust/spec/seite/OBERFLAECHE.md` OF9 Punkt 4 und L10). Er ist
**optional** und steht nur in Fassung 2. In Fassung 1 ist `effort` ein unbekannter Schlüssel. Den Effort einer Sitzung wählt der
Nutzer im Start (Vertrag 1, Feld `effort`); seine Vorgabe ist eine Einstellung des Nutzers (`rust/spec/regelebenen/README.md`,
Abschnitt 15.1, `sitzung.effort`) und steht nicht in dieser Datei.

```json
"effort": {"grenzen": [{"harness": "copilot", "erlaubt": ["low", "medium", "high"]},
                       {"harness": "copilot", "klasse": "intern", "modell": "gpt-6-luna", "erlaubt": ["low", "medium"]},
                       {"harness": "pi", "klasse": "kundendaten", "erlaubt": ["off", "low"]}]}
```

| Feld | Form | Bedeutung |
|---|---|---|
| `effort` | Objekt, geschlossen, nur der Schlüssel `grenzen` | Grenzen der Admins |
| `effort.grenzen` | Liste, Pflicht im Block, 0 bis 64 Einträge | je Eintrag eine Grenze |
| Eintrag `harness` | Kennung, Pflicht, aus der Harness-Tabelle von Vertrag 1 (`claude`, `copilot`, `pi`, `opencode`; dieselbe Liste wie das Schema, Definition `effort_grenze`, und die Werte-Tabelle unten; Entscheid des Orchestrators, 01.12.2026, Fund 7 der Prüfrunde vom 01.12.2026; alt: „(`claude`, `copilot`, `pi`)“) | für welchen Harness |
| Eintrag `klasse` | Kennung, optional, aus `klassen` | gilt nur für Routen dieser Klasse; fehlt sie, für jede Klasse |
| Eintrag `modell` | Text nach der Regel von `modell` (Vertrag 1), optional | gilt nur für dieses Modell im Start; fehlt es, für jedes |
| Eintrag `erlaubt` | Liste, Pflicht, 1 bis 7 Werte ohne Doppel | die erlaubten Werte; jeder muss ein Wert des Harness sein |
| Eintrag `vorgabe` | Text, optional, ein Wert des Harness (Stufe 36) | die Vorgabe der Admins: der Effort, den „Lauf starten“ für einen Start ohne `effort` weitergibt (Nachtrag 28.11.2026) |

**Werte je Harness** (gemessen am 26.11.2026 auf dem Entwicklungsrechner mit `<programm> --help`). **Versionen (Entscheid des
Orchestrators E6, 03.12.2026):** Das Paket legt die Versionen der Harnesses fest (Paketvertrag). Der Bau misst die Optionen und
Werte mit genau diesen Versionen neu und trägt das Ergebnis in diese Tabelle ein; eine Abweichung ist ein Befund vor der Auslieferung.
alt: „die Versionen sind neuer als die in Vertrag 1 genannten, siehe OPEN 10“.

| Harness | Option im Startbefehl | Werte in dieser Reihenfolge | Quelle |
|---|---|---|---|
| `claude` | `--effort <wert>` | `low`, `medium`, `high`, `xhigh`, `max` | `claude --help`, Version 2.1.332 |
| `copilot` | `--reasoning-effort <wert>` | `none`, `minimal`, `low`, `medium`, `high`, `xhigh`, `max` | `copilot --help`, Version 1.0.116; „supported levels depend on the model“ |
| `pi` | `--thinking <wert>` | `off`, `minimal`, `low`, `medium`, `high`, `xhigh`, `max` | `pi --help`, Version 1.6.1 |
| `opencode` | kein argv-Paar; Eintrag `options.reasoningEffort` am Modell der Konfigurationsdatei (Vertrag 1) | `none`, `minimal`, `low`, `medium`, `high`, `xhigh`, `max` | gemessen am 27.11.2026 mit Version 1.19.5: jeder Wert erscheint als `reasoning_effort` im Anfragekörper (Entscheid des Orchestrators, 27.11.2026) |

Die Werte werden wörtlich verglichen. Es gibt keine gemeinsame Liste: `none` gilt nur für `copilot` und `opencode`, `off` nur für `pi`.

**Erlaubte Efforts eines Starts.** Für Harness `h`, Route `r` mit Klasse `k` und Modell `m` des Starts gilt:
- Passend ist jeder Eintrag mit `harness` gleich `h`, ohne `klasse` oder mit `klasse` gleich `k`, ohne `modell` oder mit `modell`
  gleich `m`. Bei `modell` gleich `auto` passt nur ein Eintrag ohne `modell` oder mit `modell` `auto`.
- Gibt es keinen passenden Eintrag, ist **kein Effort wählbar**. Fehlt der Block, gilt das für jeden Harness (fail closed). Der Start
  bleibt ohne Effort gültig; der Harness nimmt dann seine eigene Vorgabe (Vertrag 1).
- Sonst sind die Werte des Harness erlaubt, die in **jedem** passenden Eintrag stehen, in der Reihenfolge der Tabelle oben.
  Jeder weitere Eintrag kann die Wahl also nur verengen.

Grund für fail closed: Ohne Entscheid der Admins wählt niemand einen teuren Effort. Jede bisherige Datei bleibt gültig, und jeder
bisherige Start (ohne `effort`) ebenso.

**Vorgabe eines Starts (Nachtrag 28.11.2026, Entscheid des Orchestrators).** Für Harness `h`, Route `r` und Modell `m` ist die Vorgabe
die `vorgabe` des ersten passenden Eintrags (Regel oben), der eine trägt, in der Reihenfolge der Datei. Trägt keiner eine, gibt es
keine Vorgabe. „Lauf starten“ gibt sie für einen Start mit `effort` `null` weiter (Vertrag 1, Abschnitt „Effort immer
ausdrücklich“).
- Die Vorgabe muss ein Wert des Harness sein (Stufe 36, `einst.effort_wert`), sonst `einst.typ_falsch` (6) für einen Wert, der kein
  Text ist; `null` ist kein gültiger Wert. Sie muss nicht in `erlaubt` stehen: Ob sie erlaubt ist, prüft Stufe 18 von Vertrag 1, und
  eine Vorgabe außerhalb der Grenze endet dort mit `start.effort_grenze`. Grund: Die Prüfung gilt dem Wert, der wirklich gesendet
  wird, und sie steht an einer Stelle.
- Grund der Vorgabe: Ohne Option sendet die Copilot CLI 1.0.88 mit `gpt-6-luna` selbst `reasoning_effort` `medium`, mit
  `--reasoning-effort none` fehlt das Feld (gemessen am 27.11.2026 ohne Konto, über den Halter). Die Grenze muss also für den
  weitergegebenen Wert gelten.
- Typisierte Sicht: `EffortGrenze::vorgabe() -> Option<&str>` und `Einstellungen::effort_vorgabe(harness, route, modell) ->
  Option<&str>`; eine unbekannte Route ergibt `None`.
- Fälle: `gueltig-effort-vorgabe`, `gueltig-effort-vorgabe-ausserhalb`, `effort-vorgabe-*`; die gültigen nennen in `erwartet/` je
  Eintrag von `efforts` dazu `vorgabe` (oder `null`).

- Codes in den vorhandenen Stufen: `einst.schluessel_unbekannt` (3), `einst.schluessel_fehlt` (5, `grenzen`, `harness` oder
  `erlaubt` fehlt), `einst.typ_falsch` (6), `einst.anzahl` (8, `erlaubt` leer oder mit mehr als 7 Werten, mehr als 64 Einträge),
  `einst.kennung_form` (9, `harness` oder `klasse`), `einst.kennung_doppelt` (10, ein Wert zweimal, oder zwei Einträge mit demselben
  `harness`, derselben `klasse` und demselben `modell`), `einst.klasse_unbekannt` (12) und `einst.modell_form` (23).
- Neu stehen nach allen anderen Stufen: 35 `einst.effort_harness` (ein `harness` steht nicht in der Harness-Tabelle von Vertrag 1, also keiner von `claude`, `copilot`, `pi`, `opencode`; Fälle `effort-harness-unbekannt` und `gueltig-effort-opencode`) und 36
  `einst.effort_wert` (ein Wert in `erlaubt` ist kein Wert dieses Harness).
- Wer den Block schreibt (Entscheid des Orchestrators E4, 03.12.2026): Die Admins setzen `effort.grenzen` als Einstellung im Lauf auf
  der Ebene der Firma (`rust/spec/regelebenen/README.md`, Abschnitt 15). Der **Lader von `regelebenen`** übernimmt den Wert unverändert
  in diese Datei, ebenso die Optionen des Pilots (OPEN 12) und das Feld `leseklassen` (Fassung 3). Er liest dabei wie heute. Der
  Dienst ruft den Lader genau einmal bei seinem eigenen Start, nach dem Laden der Firmenvorgabe, und schreibt das Ergebnis in die Datei
  unter `lauf.einstellungen` (Vertrag `dienst`, Nachtrag „Arbeitskopie nach E4“). Sonst schreibt er nichts hinein. Eine spätere Änderung
  der Datei durch den Nutzer fängt nicht der Lader, sondern der Vergleich vor dem Anwenden (Abschnitt „Vorgabe der Firma für die
  Netzziele“, Punkt „Werte der Admins“, „Lauf starten“ Schritt 4b). Bis der Lader gebaut ist,
  trägt die Datei der Firma den Block selbst. Der Lader schreibt nur die Arbeitskopie, nie `vorgabe.json` (Entscheid des Orchestrators
  zu OPEN 17, 03.12.2026); den Vergleich mit der Quelle regelt der Abschnitt „Vorgabe der Firma für die Netzziele“, Punkt „Werte der
  Admins“. alt: „Wie der Lader die Werte auch in die Vorgabe der Firma bringt, steht im Abschnitt „Vorgabe der Firma für die
  Netzziele“, Punkt „Werte der Admins“.“ Davor alt: „Der Lader der Ebenen übernimmt den Wert unverändert in diese
  Datei. Bis er gebaut ist, trägt die Datei der Firma den Block selbst (OPEN 11).“ Älter alt: „Der Dienst liest weiter nur die Datei
  unter `lauf.einstellungen` (Vertrag `dienst`) und schreibt nichts hinein.“
- Typisierte Sicht (Crate `einstellungen`, gebaut 27.11.2026): `Einstellungen::efforts(harness, route, modell) -> Vec<&str>` liefert die
  erlaubten Werte nach der Regel oben; `route` ist der Schlüssel der Route, eine unbekannte Route oder ein unbekannter Harness ergibt eine
  leere Liste. `Einstellungen::effort_grenzen()` gibt die Grenzen in der Reihenfolge der Datei, `effort_werte(harness)` die Werte je
  Harness (Tabelle oben; `None` außerhalb der Harness-Tabelle).
- Fälle: `faelle/` (`gueltig-effort*`, `gueltig-ohne-effort`, `effort-*`); die gültigen Fälle nennen in `erwartet/` unter `efforts` die
  erlaubten Werte für einige Starts, und der Falltest des Crates prüft sie.


## Fassung 3: Feld `leseklassen` und Schalter `ziel_oeffentlich` (Nachtrag 03.12.2026)

**Entscheidung: neue Fassung (Entscheid des Orchestrators E3, 03.12.2026).** Fassung 3 ist Fassung 2 mit vier optionalen Feldern
der Admins; das dritte ist `herabstufen` (unten, Entscheid des Orchestrators, 04.12.2026), das vierte der Schalter
`protokoll_pfad_voll` an einer Route (unten, Nachtrag 10.12.2026); dazu kommen die Felder `rollen` und `gruppen` (unten, Nachtrag
16.12.2026). alt: „mit drei optionalen Feldern der Admins“; davor „mit zwei
optionalen Feldern der Admins.“ Jede Regel der Fassung 2 gilt unverändert, auch die Blöcke `mcp`, `harness` und `effort`. Eine Datei der Fassung 3 ohne
diese Felder wirkt wie dieselbe Datei mit `fassung: 2`. In Fassung 1 und 2 ist jedes dieser Felder ein unbekannter Schlüssel
(`einst.schluessel_unbekannt`). alt: „ohne beide Felder … sind beide Felder ein unbekannter Schlüssel“. Grund: Eine Leserin der Fassung 2 meldet für eine Datei mit Leseklassen `einst.fassung_unbekannt`, nie
einen Formfehler, und sie gibt nie ohne die Leseklassen frei. Die Vorführdatei und das Erststart-Profil bleiben Fassung 2.

**Feld `leseklassen`** (oberste Ebene, optional): die Leseklasse je Person oder Gruppe in der Form von
`rust/spec/datentor/person/VERTRAG.md`, Abschnitt 3.

```json
"leseklassen": [{"ebene": "nutzer", "wer": "ps_0123456789abcdef0123456789abcdef", "klasse": "intern"},
                {"ebene": "gruppe", "wer": "g-a", "klasse": "oeffentlich"}]
```

| Feld | Form | Bedeutung |
|---|---|---|
| `leseklassen` | Liste, 0 bis 1024 Einträge | je Eintrag eine Leseklasse; die leere Liste ist gültig und gibt niemandem eine Leseklasse |
| Eintrag `ebene` | Text, Pflicht, `nutzer` oder `gruppe` | wem die Klasse gilt |
| Eintrag `wer` | Kennung, Pflicht; bei `nutzer` ein Pseudonym `^ps_[0-9a-f]{32}$` | bei `nutzer` das Pseudonym der Person, nie ein Konto (die Zuordnung macht der Dienst vorher); bei `gruppe` der Schlüssel der Gruppe |
| Eintrag `klasse` | Kennung, Pflicht, aus `klassen`, byte-genau | die höchste Klasse, die die Person oder Gruppe lesen darf |

- Die Form ist geschlossen, auf jeder Ebene; `null` ist für kein Feld gültig. Dasselbe Paar aus `ebene` und `wer` darf nur einmal
  stehen, auch mit derselben Klasse. Ein Schlüssel als Nutzer und derselbe als Gruppe sind kein Doppel.
- **Fehlt das Feld, liest niemand** (fail closed, `rust/spec/datentor/person/VERTRAG.md` Regel P2). Es gibt keine Vorgabe-Leseklasse.
- Was die Klasse bewirkt (Regel P4: der eigene Eintrag vor den Gruppen, sonst die höchste Klasse der Gruppen), steht im Teilvertrag
  `datentor person`. Der Lader reicht die Liste unverändert an das Tor durch.
- **Grenze 1024 statt 4096.** OPEN 13 schlug 4096 Einträge vor. Die Datei hat höchstens 65536 Byte (Stufe 1); ein Eintrag mit
  Pseudonym braucht ohne Leerzeichen etwa 70 Byte. 4096 Einträge wären also nie erreichbar, und Stufe 8 wäre für das Feld tot.
  1024 Gruppeneinträge passen ohne Leerzeichen gerade noch (Fall `gueltig-leseklassen-1024`). Der Teilvertrag `datentor person`
  nimmt weiter bis 4096 Einträge an; die Einstellungsdatei liefert höchstens 1024 (OPEN 18).

**Schalter `ziel_oeffentlich`** (an einer Route, optional, Vorgabe `false`; Entscheid des Orchestrators E2, 03.12.2026): Bei `true`
darf der Modellweg das Ziel dieser lokalen Route verbinden, auch wenn sein Name auf eine öffentliche Adresse auflöst (Hostregel,
Punkt „Name im Firmennetz“). TLS prüft er weiter mit dem Truststore des Systems. `true` steht nur an einer lokalen Route, deren Ziel
einen Namen trägt; an einer Cloud-Route oder an einem Ziel mit IPv4-Adresse liefe der Schalter ins Leere (`einst.oeffentlich_ohne_name`).
`false` ist überall gültig und ändert nichts. Den Schalter setzt nur root, mit `werkbank-gateway setzen <adresse> [<modell>]
[--oeffentlich]` in `vorgabe.json` und gleich in der Arbeitskopie; `erneuern` übernimmt ihn beim Upgrade (Entscheid des Orchestrators zu
OPEN 17, 03.12.2026). Die Option `--oeffentlich` baut das Paket erst, wenn die Firma ein öffentliches Ziel braucht; bis dahin gibt es
sie nicht, und der Schalter bleibt aus (fail closed; Entscheid zu Vertrag 8, OPEN 45). alt: „die Option baut das Paket“. Die Datei des
Nutzers darf ihn nur ausschalten (E5).

**Schalter `protokoll_pfad_voll`** (an einer Route, optional, Vorgabe `false`; Nachtrag 10.12.2026, Entscheid des Vertragsinhabers zu
Vertrag 8 OPEN 26): Bei `true` reicht „Lauf starten“ (Vertrag 1) dem Modellweg einer Sitzung auf dieser Route die Option
`--protokoll-pfad-voll` weiter (Vertrag 8, `rust/spec/modellweg/README.md`, Abschnitt 4). Das Feld `pfad` der Protokollzeile trägt dann
den ganzen Pfad ohne Abfrage und ohne Fragment. Die Grenzen des Vertrags 8 bleiben: ein Segment außerhalb von `[A-Za-z0-9._~-]` als
`*`, ein Pfad über 512 Zeichen als `*` (Vertrag 8, Abschnitt 8, Feld `pfad`).

- **Fehlt das Feld oder ist es `false`, ändert sich nichts.** Der Modellweg schreibt dann höchstens zwei Segmente mit je höchstens
  32 Zeichen. Jede bisherige Datei bleibt gültig; keine Erwartung eines bestehenden Falls ändert sich.
- **Ort an der Route.** Gründe: Der Modellweg läuft je Sitzung für genau eine Route (`--route`), die Option gilt also ohnehin je Route.
  Der Grund der Grenze (Vertrag 8: ein abgelehnter Pfad auf einem fremden Dienst trägt Namen von Organisation und Repo) trifft die
  Routen verschieden; an der Route kann ein Admin den ganzen Pfad etwa nur für das eigene Gateway der lokalen Route einschalten. Der
  Vergleich nach E5 geht schon Route für Route gegen `vorgabe.json`. Verworfen: ein Schalter auf oberster Ebene für alle Routen.
- **Gültig an jeder Route, ohne eigenen Code.** Der Schalter wirkt in beiden Betriebsarten des Modellwegs. Eine lokale Route hat immer
  einen Modellweg (Betriebsart `openai-lokal`). Ins Leere liefe der Schalter nur an einer Cloud-Route ohne Ziel mit `kopf-einsetzen`.
  Eine solche Route startet aber nie: „Lauf starten“ endet vor dem Modellweg mit `lauf.zielliste` (Vertrag 1, Schritt 7a0, Exit 73).
  Ein eigener Code wiederholte nur diese Regel. Fall: `gueltig-protokoll-pfad-voll-ohne-kopf`.
- **Typ:** nur ein Wahrheitswert. Jeder andere Wert ist `einst.typ_falsch` (Stufe 6), auch `null`, `1`, `"ja"` und `"true"`.
- **Fassung 3, keine Fassung 4.** Vorbild ist `herabstufen`: ein optionales Feld der Admins, und eine Datei der Fassung 3 ohne das
  Feld wirkt unverändert. Eine Fassung 4 erreichte weder das Erststart-Profil noch die Vorführdatei (beide Fassung 2). In Fassung 1
  und 2 ist das Feld ein unbekannter Schlüssel (`einst.schluessel_unbekannt`, Stufe 3), auch mit `false`. Eine Leserin der Fassung 3
  ohne dieses Feld lehnt eine Datei mit dem Feld darum mit Stufe 3 ab, nie still mit ganzem Pfad.
- **Wer ihn setzt:** nur root, in `vorgabe.json` und gleich in der Arbeitskopie, wie `ziel_oeffentlich`. Eine Option von
  `werkbank-gateway` baut das Paket erst, wenn die Firma den ganzen Pfad braucht; bis dahin bleibt der Schalter aus. Die Datei des
  Nutzers darf ihn nur ausschalten (E5): `true` gilt nur, wo `vorgabe.json` an derselben Route `true` sagt. **Fehlt der Schalter in
  `vorgabe.json`, gilt `false`, auch wenn die Datei des Nutzers `true` sagt (fail closed).** Den Vergleich macht „Lauf starten“ in
  Schritt 4b (Abschnitt „Vorgabe der Firma für die Netzziele“, Punkt „Werte der Admins“); dieser Vertrag prüft nur eine Datei und
  kennt `vorgabe.json` nicht. Der Fall dazu gehört zu Vertrag 1 (OPEN 21).
- **Lader:** Der Lader von `regelebenen` (`regelebenen::einstellungsdatei::schreiben`) liest die Datei mit diesem Crate und ändert an
  einer Route nur die Netzziele der Telemetrie. Der Schalter geht also unverändert durch; der Lader setzt ihn nie.
- Typisierte Sicht: `Route::protokoll_pfad_voll()` ist `true` nur, wenn die Datei `true` sagt; in Fassung 1 und 2 immer `false`.
  Tests: `crates/einstellungen/tests/fassung3.rs` und der Unit-Test in `src/fassung3.rs`.
- Fälle: `gueltig-protokoll-pfad-voll-*` (lokal, Cloud mit `kopf-einsetzen`, Cloud ohne, aus, zusammen mit `ziel_oeffentlich`),
  `protokoll-pfad-voll-in-fassung-1`, `-in-fassung-2`, `-aus-in-fassung-2` (Stufe 3), `-null`, `-text`, `-zahl` und
  `-typ-vor-oeffentlich` (Stufe 6), zusammen zwölf Fälle.

**Feld `strenge_klassen`** (oberste Ebene, optional, nur Fassung 3; Nachtrag 18.12.2026, getrennte höchste Klasse): Klassen, die eine
Einheit nur auf eine Route genau dieser Klasse lassen. Die Klassen bilden sonst eine lineare Ordnung, und eine Route nimmt jede Klasse bis
zu ihrer eigenen an (Regel D6 des Datentors). Eine strenge Klasse ist davon ausgenommen: Auch eine Route einer höheren Klasse nimmt sie
nicht an (Regel D17 `klasse-nur-eigene-route`, `rust/spec/datentor/VERTRAG.md`, Nachtrag 18.12.2026).

```json
"strenge_klassen": ["streng-vertraulich"]
```

| Feld | Form | Bedeutung |
|---|---|---|
| `strenge_klassen` | Liste von 0 bis 16 Kennungen, ohne Doppel, jede aus `klassen` | Klassen, die nur auf eine Route genau ihrer Klasse gehen |

- **Fehlt das Feld, ist die Liste leer**, und alles gilt wie bisher. Eine leere Liste wirkt gleich.
- Stufen: 3 (das Feld in Fassung 1 oder 2), 6 (keine Liste, `null`, ein Element kein Text), 8 (mehr als 16 Klassen), 9 (Kennungsform),
  10 (eine Klasse zweimal), 12 (eine Klasse nicht in `klassen`) und neu 49: Eine Route, deren Klasse in `strenge_klassen` steht, ist eine
  Cloud-Route, oder ihr Ziel ist der Arbeitsplatz selbst (ein Host aus 127.0.0.0/8, `localhost` oder ein Name unter `localhost`, Groß-
  und Kleinschreibung gleich). Grund: Die strenge Klasse liegt nur auf Servern unter Firmenkontrolle; Cloud und Arbeitsplatz sind
  gesperrt. Eine strenge Klasse ohne eigene Route ist gültig; sie geht dann auf keine Route.
- **Wer den Wert schreibt:** der Admin in der Einstellungsdatei. Der Lader von `regelebenen` übernimmt das Feld unverändert, wie
  `leseklassen` (`regelebenen::einstellungsdatei::schreiben` ändert nur die Felder, die er nennt).
- **Wer den Wert liest:** das Datentor über `datentor::einst::vorgabe_aus` (`Vorgabe::mit_strengen_klassen`), also Start, Stelle,
  Dienst und `braind`, dazu `rangkern`. Typisierte Sicht: `Einstellungen::strenge_klassen()`.
- Fälle: `gueltig-strenge-klassen`, `gueltig-strenge-leer`, `gueltig-strenge-ohne-route`, `gueltig-strenge-privat`,
  `strenge-fassung-2` (Stufe 3), `strenge-null`, `strenge-text`, `strenge-zahl` (Stufe 6), `strenge-zu-viele` (Stufe 8),
  `strenge-kennung-form` (Stufe 9), `strenge-doppelt` (Stufe 10), `strenge-klasse-unbekannt` (Stufe 12), `strenge-route-cloud`,
  `strenge-route-arbeitsplatz`, `strenge-route-localhost` und `strenge-route-schleife` (Stufe 49). Referenz: `strenge_code` in
  `bau-faelle.py`.

**Feld `herabstufen`** (oberste Ebene, optional; Entscheid des Orchestrators, 04.12.2026, zu `regelebenen` OPEN 17): der wirksame
Wert der Option `optionen.herabstufen` (`rust/spec/regelebenen/README.md`, Katalog der Optionen) für die Person dieser Datei.

```json
"herabstufen": {"an": true}
```

| Feld | Form | Bedeutung |
|---|---|---|
| `herabstufen` | Objekt mit genau dem Schlüssel `an` | Schalter „Herabstufen“ (A39) |
| `an` | Wahrheitswert, Pflicht | `true`: Die Automatik darf eine Klasse senken, nur Arten der Liste. `false`: Sie senkt keine Klasse. |

- Die Form ist geschlossen; `null` ist für kein Feld gültig. **Fehlt das Feld, gilt `an: false`**, wie die Vorgabe der Option und wie
  `herabstufen.an` im Teilvertrag Klassen (`rust/spec/datentor/klassen/VERTRAG.md`, Abschnitt 2).
- Nur der Schalter steht hier. Die Liste der Arten und die Gruppen (`herabstufen.arten`, `herabstufen.gruppen`) bleiben im Teilvertrag
  Klassen. `aufteilen` steht nicht in Vertrag 2; es gilt seine Vorgabe dort.
- **Wer den Wert schreibt:** nur der Lader von `regelebenen`, wie den Block `effort` (Punkt „Wer den Block schreibt“ oben). Er schreibt
  den wirksamen Wert nach der Regel `aus_strenger` über die Ebenen des Stands. Eine Ebene unter der Firma kann ihn nur ausschalten.
  Der Lader schreibt das Feld nur in eine Datei der Fassung 3, und dort immer, auch mit `an: false`. In eine Datei der Fassung 2 schreibt
  er es nicht; dort bleibt Herabstufen aus (fail closed). Der Lader hebt keine Datei der Fassung 2 auf Fassung 3 (OPEN 19,
  geschlossen). alt: „Ob der Lader eine Datei der Fassung 2 auf Fassung 3 heben darf, ist für `leseklassen` und dieses Feld gemeinsam
  offen (OPEN 19).“
- **Wer den Wert liest:** der Dienst, wenn er dem Tor die Optionen `tiefe` von Vertrag 3 gibt. Er gibt `herabstufen.an: true` nur dann,
  wenn die Datei `true` trägt und auch der wirksame Wert aus seinem Stand der Ebenen `true` ist; sonst gibt er `false`. Grund: Ändert der
  Nutzer die Arbeitskopie nach dem Start des Dienstes (Vertrag `dienst`, Nachtrag „Arbeitskopie nach E4“, Punkt 8), darf der
  Schalter dadurch nicht angehen. Ein eigener Code entsteht dafür nicht; das Tor senkt dann nichts (Regel H1 des Teilvertrags Klassen).
- Typisierte Sicht (Crate `einstellungen`, gebaut): `Einstellungen::herabstufen_an()` ist `true` nur, wenn die Datei `true` sagt. alt: „mit dem Bau“.
- Fälle (gebaut, in `faelle/`; alt: „mit dem Bau in `faelle-ausstehend/`“): `gueltig-herabstufen-an` und `gueltig-herabstufen-aus` (Fassung 3);
  `herabstufen-fassung-2` (`einst.schluessel_unbekannt`); `herabstufen-null` und `herabstufen-an-text` (`einst.typ_falsch`);
  `herabstufen-ohne-an` (`einst.schluessel_fehlt`); `herabstufen-feld-fremd` (`einst.schluessel_unbekannt`).

**Felder `rollen` und `gruppen`** (oberste Ebene, beide optional; Nachtrag 16.12.2026, Entscheid „ein Gesetz an einer Stelle“): die
Rollen je Person und die Gruppen mit ihren Mitgliedern, in der Form der Firmendatei von `regelebenen`
(`rust/spec/regelebenen/README.md`, Abschnitt 3.1, Zeilen `rollen` und `gruppen`; Beschluss B09, die einzige Quelle der Admins).

```json
"rollen": {"ps_0123456789abcdef0123456789abcdef": ["admin", "einsicht"],
           "ps_fedcba9876543210fedcba9876543210": ["einsicht"]},
"gruppen": [{"schluessel": "g-a", "mitglieder": ["ps_fedcba9876543210fedcba9876543210"]}]
```

| Feld | Form | Bedeutung |
|---|---|---|
| `rollen` | Objekt, 1 bis 1024 Einträge | Schlüssel ist das Pseudonym `^ps_[0-9a-f]{32}$` der Person, nie ein Konto; Wert ist die Liste ihrer Rollen. Mindestens eine Person ist `admin` (Stufe 44). |
| Wert einer Person | Liste mit einer oder zwei Rollen | `admin` oder `einsicht`, byte-genau, keine Rolle doppelt |
| `gruppen` | Liste, 0 bis 256 Einträge | je Eintrag eine Gruppe; die leere Liste ist gültig |
| Eintrag `schluessel` | Kennung, Pflicht | der Schlüssel der Gruppe; derselbe Schlüssel steht nur einmal (Stufe 10) |
| Eintrag `mitglieder` | Liste, Pflicht, 0 bis 4096 Pseudonyme `^ps_[0-9a-f]{32}$` | die Mitglieder; ein Pseudonym steht in höchstens einer Gruppe und dort nur einmal (Stufe 45) |

- Die Form ist geschlossen, auf jeder Ebene; `null` ist für kein Feld gültig. Die Grenzen sind die von `regelebenen`; der Weg von der
  Firmendatei in diese Datei ist ein Schreiben ohne Umformen.
- **Fehlt das Feld, gilt der leere Zustand** (fail closed): ohne `rollen` ist niemand Admin und niemand hat die Rolle `einsicht`, ohne
  `gruppen` gibt es keine Gruppe. `rollen: {}` ist kein leerer Zustand, sondern Stufe 8: die Firmendatei kennt keinen Stand ohne Admin.
- **Grenze der Mitglieder.** Die Datei hat höchstens 65536 Byte (Stufe 1). Ein Pseudonym mit Anführungszeichen und Komma braucht ohne
  Leerzeichen 38 Byte; 4096 Mitglieder wären etwa 155 KB. Die Grenze 4096 ist darum für eine einzelne Datei nie erreichbar und wird nicht
  mit einem Fall belegt (anders als bei `leseklassen` ist sie hier nicht gesenkt, damit die Zahl die von `regelebenen` bleibt). Die
  Grenzen 1024 Personen und 256 Gruppen teilen sich ebenso die 65536 Byte. Fälle: `gueltig-rollen-1024`, `gueltig-gruppen-256` und
  `gueltig-gruppe-1500-mitglieder`. Offen: OPEN 22.
- **Wer die Felder schreibt:** nur der Lader von `regelebenen`, wie `leseklassen` und `herabstufen`. Er schreibt sie nur in eine
  Datei der Fassung 3; in eine Datei der Fassung 2 schreibt er sie nicht (OPEN 19). Dieser Vertrag legt nur die Form fest; die
  Ableitung steht in `regelebenen`.
- **Die Felder spiegeln nur, sie sind keine zweite Quelle** (Bedingung des Vertragsinhabers, 16.12.2026). Die einzige Quelle der Admins
  bleibt die Liste `admins` der Firmenvorgabe, so auch für die Admin-Konsole. Der Lader leitet `rollen` nur aus dieser Liste ab (und
  die Rolle `einsicht` aus der Firmendatei, wie dort beschrieben). Gibt es einen Unterschied zwischen der Datei und der Firmenvorgabe,
  gilt die Firmenvorgabe. Wird die Firmenvorgabe neu geladen, schreibt der Lader die Spiegelung neu. Kein Leser und keine Oberfläche
  ändert `rollen` oder `gruppen` in dieser Datei.
- **Wer die Felder liest:** der Dienst (Art `kern`), aus der Datei, die der Lader schreibt, und nie aus der Arbeitskopie eines Nutzers.
  `braind` liest diese Felder nicht; es liest die Firmenvorgabe selbst, und jeder Nutzer bildet sein Pseudonym aus der Kontenliste `admins`
  der Firmenvorgabe mit der Art `brain_mensch`. Wer die
  Arbeitskopie ändern darf, könnte sonst `rollen` ergänzen und Admin werden (E5: Die Datei des Nutzers darf nur verengen). Dieser
  Vertrag prüft nur die Form einer Datei. **Bedingung (Vertragsinhaber, 16.12.2026):** Bevor ein Leser `rollen` oder `gruppen`
  auswertet, prüft er die Herkunft der Datei: Eigner ist root oder das Dienstkonto, und der Nutzer hat kein Schreibrecht an der Datei
  und ihrem Ordner (wie bei der Prüfung von `vorgabe.json`). Besteht die Prüfung nicht oder fehlt sie, wertet der Leser beide Felder
  nicht aus: niemand ist Admin, es gibt keine Gruppe (fail closed). Die Bedingung gilt für jeden Leser dieser Felder. Die Gegenprobe
  „Eine Arbeitskopie mit `rollen` ergibt keinen Admin" steht im Vertrag des jeweiligen Lesers (für `braind` in dessen Vertrag; OPEN 22).
- **`gruppen` und `leseklassen`:** Ein Eintrag mit `ebene: gruppe` in `leseklassen` nennt den Schlüssel einer Gruppe (Teilvertrag
  `datentor person`, Abschnitt 3). Ob der Schlüssel in `gruppen` steht, prüft dieser Vertrag nicht (keine neue Stufe, damit sich kein
  bestehender Fall ändert); eine Gruppe ohne Mitglieder gibt niemandem eine Klasse.
- Typisierte Sicht (Crate `einstellungen`): `Einstellungen::rollen()` gibt die Personen mit ihren Rollen in der Reihenfolge der Datei,
  `admins()` die Pseudonyme mit der Rolle `admin`, `ist_admin(pseudonym)` und `hat_rolle(pseudonym, rolle)` beantworten die Frage für eine
  Person, `gruppen()` gibt die Gruppen, `gruppen_von(pseudonym)` die Schlüssel der Gruppen, in denen das Pseudonym steht. Ohne das Feld
  und in Fassung 1 und 2 sind alle leer oder `false`. Das sind die Admins und die Gruppen für den Dienst (Art `kern`), nicht die Lage von `braind`.
- Fälle (in `faelle/`): `gueltig-rollen-*`, `gueltig-gruppe*`, `gueltig-gruppen*`; `rollen-in-fassung-1`, `-2`, `gruppen-in-fassung-1`,
  `-2` und `gruppen-eintrag-feld-fremd` (Stufe 3); `gruppen-ohne-schluessel` und `gruppen-ohne-mitglieder` (Stufe 5); `rollen-null`,
  `-liste`, `-wert-text`, `-rolle-zahl`, `-rolle-null`, `-typ-vor-anzahl` und die `gruppen-*` zu Typen (Stufe 6); `rollen-leer`, `-1025`,
  `-liste-leer`, `-drei-rollen` und `gruppen-257` (Stufe 8); `gruppen-schluessel-gross` und `-leer` (Stufe 9);
  `gruppen-schluessel-doppelt`, `rollen-rolle-doppelt` und `-vor-unbekannt` (Stufe 10); `rollen-pseudonym-*`, `gruppen-mitglied-konto`
  und `-kurz` (Stufe 42); `rollen-rolle-unbekannt`, `-gross` und `-leer` (Stufe 43); `rollen-ohne-admin` (Stufe 44);
  `gruppen-mitglied-zwei-gruppen` und `-zweimal` (Stufe 45); dazu die Fälle der Reihenfolge (`rollen-pseudonym-vor-rolle`,
  `rollen-rolle-vor-admin`, `rollen-admin-vor-mitglied`, `gruppen-pseudonym-vor-mitglied-doppel`, `rollen-typ-vor-pseudonym`,
  `leseklasse-pseudonym-vor-rollen`, `oeffentlich-vor-rollen`, `klasse-vor-admin`). Das Crate besteht sie alle (`tests/faelle.rs`;
  Randfälle in `tests/rollen.rs`).

**Codes.** In den vorhandenen Stufen:
- `einst.schluessel_unbekannt` (3): eines der Felder in Fassung 1 oder 2, ein unbekanntes Feld eines Eintrags oder von `herabstufen`.
- `einst.schluessel_fehlt` (5): ein Feld eines Eintrags fehlt, oder `an` fehlt in `herabstufen`.
- `einst.typ_falsch` (6): `herabstufen` kein Objekt oder `an` kein Wahrheitswert; `leseklassen` keine Liste (auch eine Karte Konto auf Klasse, Teilvertrag `datentor person` Abschnitt 10),
  ein Eintrag kein Objekt, ein Feld kein Text, `ziel_oeffentlich` oder `protokoll_pfad_voll` kein Wahrheitswert; jeweils auch `null`.
- `einst.anzahl` (8): mehr als 1024 Einträge.
- `einst.kennung_form` (9): `wer` oder `klasse` ohne Kennungsform.
- `einst.kennung_doppelt` (10): dasselbe Paar aus `ebene` und `wer`.
- `einst.klasse_unbekannt` (12): `klasse` steht nicht in `klassen`.

Neu stehen nach allen anderen Stufen:
- 38 `einst.leseklasse_ebene`: `ebene` ist ein Text, aber nicht `nutzer` oder `gruppe`.
- 39 `einst.leseklasse_pseudonym`: `wer` eines Eintrags mit `ebene: nutzer` ist eine Kennung, aber kein Pseudonym.
- 40 `einst.oeffentlich_ohne_name`: `ziel_oeffentlich: true` an einer Cloud-Route oder an einer lokalen Route mit IPv4-Ziel.

Mit den Feldern `rollen` und `gruppen` (Nachtrag 16.12.2026) gelten die vorhandenen Stufen 3, 5, 6, 8, 9 und 10 auch für sie, und es
kommen nach Stufe 41 vier Stufen hinzu (42 bis 45, Tabelle unten). Das Doppel der Stufe 10 gilt für den Schlüssel einer Gruppe und
für ein Wort der Rollen einer Person, verglichen als Text (`["boss","boss"]` ist Stufe 10, nicht 43).

- **Bezugsfassung für die Stufen 3 und 5:** die Form der Fassung 3, wenn `fassung` eine JSON-Zahl mit dem Wert 3 ist (auch `3.0`),
  die der Fassung 2 beim Wert 2, sonst die der Fassung 1. Eine Datei in der Form der Fassung 1 mit `fassung: 3` ist darum
  `einst.schluessel_fehlt` (die Netzziele fehlen), nicht mehr `einst.fassung_unbekannt`. alt: Fall `fassung-3` mit
  `einst.fassung_unbekannt`; er wird mit dem Bau durch `fassung-4` und `fassung-3-form-1` ersetzt.
- Typisierte Sicht (Crate `einstellungen`, gebaut; alt: „mit dem Bau“): `Einstellungen::leseklassen()` gibt die Einträge in der Reihenfolge der Datei,
  bei fehlendem Feld eine leere Liste; `Route::ziel_oeffentlich()` und `Route::protokoll_pfad_voll()` sind `true` nur, wenn die Datei
  `true` sagt.
- Fälle: `faelle/` (`gueltig-fassung-3*`, `gueltig-leseklassen*`, `gueltig-ziel-oeffentlich*`, `fassung-*`, `leseklassen-*`,
  `ziel-oeffentlich-*`, `pseudonym-vor-oeffentlich`), 41 Fälle, dazu die sieben Fälle zu `herabstufen` und die zwölf Fälle zu
  `protokoll_pfad_voll` (Nachtrag 10.12.2026). Das Crate besteht sie alle (`tests/faelle.rs`). alt: „`faelle-ausstehend/` … Bis zum Bau prüft `pruefen.py` Paarung, Größe, JSON-Lesen und Schema.“

## Fassung 3: Block `schreiben` und Liste `orte` (Nachtrag 17.12.2026)

**Entscheid 4 des Werkbank-Orchestrators (17.12.2026):** Der Block `schreiben` der Admins und die Ortsklassen nach A32 kommen in
Vertrag 2. Bis dahin las `braind` beide nicht: Für das Schreibtor galt der fehlende Block, und kein Ort hatte eine Klasse.

**Fassung 3, keine Fassung 2 und keine Fassung 4.** Gründe:

- Der einzige Leser ist `braind` (Vertrag `braind`, Abschnitt 7 und 10.3). Er braucht ohnehin Fassung 3, denn ohne `leseklassen`
  liest niemand (Regel P2); eine Datei der Fassung 2 gibt in `braind` niemandem Zugang, also auch kein Schreiben.
- Fassung 3 ist gebaut (Crate `einstellungen`, Fälle in `faelle/`). Neue Felder der Admins kamen bisher dort hinein: `herabstufen`,
  `protokoll_pfad_voll`, `rollen`, `gruppen`. Eine Datei der Fassung 3 ohne die beiden Felder wirkt unverändert.
- In Fassung 2 stünden die Felder im Erststart-Profil und in der Vorführdatei, die kein Schreibtor kennen. Eine Fassung 4 erreichte
  `braind` nicht ohne neuen Leser und deutete den Fall `fassung-4` um.
- In Fassung 1 und 2 sind beide Felder ein unbekannter Schlüssel (`einst.schluessel_unbekannt`, Stufe 3). Eine Leserin der
  Fassung 3 ohne diesen Nachtrag lehnt eine Datei mit einem der Felder darum mit Stufe 3 ab, nie still ohne Regeln.

**Block `schreiben`** (oberste Ebene, optional): genau die Form von `rust/spec/schreibtor/VERTRAG.md`, Abschnitt 7.

```json
"schreiben": {"vorbelegung_mensch": "auto",
              "regeln": [{"schluessel": "r-kunden-o", "ordner": "kunden/o", "kennzeichen": "k-markt", "klasse": "kundendaten"}]}
```

| Feld | Form | Fehlt | Bedeutung |
|---|---|---|---|
| `vorbelegung_mensch` | Text `auto` oder `keine` | `auto` | ob eine Person, die ohne Klasse schreibt, die Klasse des Orts bekommt (`auto`) oder eine wählen muss (`keine`, A37) |
| `regeln` | Liste, 0 bis 1024 Objekte | leer | die Regeln der Admins (A36) |
| Regel `schluessel` | Kennung, Pflicht, ohne Doppel in `regeln` | – | Name der Regel |
| Regel `ordner` | Ordner (unten), Pflicht | – | ein Ordner eines Raums; die Regel trifft das Ziel, wenn `ordner` ein Ordner des Ziels ist, ganze Segmente |
| Regel `kennzeichen` | Kennung, optional | jedes Kennzeichen | das Kennzeichen, das die neue Notiz tragen muss |
| Regel `klasse` | Kennung, Pflicht, aus `klassen`, byte-genau | – | die Klasse, die die Regel mindestens verlangt; eine Regel hebt nur |

- **Fehlt der Block, gilt der Block, den das Schreibtor für einen fehlenden Block nimmt:** `vorbelegung_mensch` `auto`, keine Regel.
  Dasselbe gilt für `{}`. `null` ist für kein Feld gültig.
- **Keine Pflichten im Block (E7 des Schreibtors).** `freigabe_modell` und `senken_zweite_person` sind unbekannte Schlüssel (Stufe 3).
  Die Pflichten führt die Stelle (Vertrag 6, Fassung 2, `mcp.brain.freigabe` und `senken_zweite_person`).
- Die Regel gilt im Schreibtor für jedes Ziel, gleich in welchem Raum. Ein Raum steht darum nicht in der Regel; dafür gibt es `orte`.

**Liste `orte`** (oberste Ebene, optional; A32): die Klasse eines Raums oder eines Ordners in einem Raum.

```json
"orte": [{"schluessel": "o-team", "raum": "r-team", "klasse": "intern"},
         {"schluessel": "o-team-kunden", "raum": "r-team", "ordner": "kunden", "klasse": "kundendaten"}]
```

| Feld | Form | Bedeutung |
|---|---|---|
| `orte` | Liste, 0 bis 1024 Objekte | die Orte mit Klasse; die leere Liste ist gültig |
| Eintrag `schluessel` | Kennung, Pflicht, ohne Doppel in `orte` | Name des Eintrags |
| Eintrag `raum` | Kennung, Pflicht | der Raum (in `braind` ein Repository in Forgejo, Vertrag `braind`, Abschnitt 6) |
| Eintrag `ordner` | Ordner (unten), optional | fehlt er, gilt der Eintrag für den ganzen Raum |
| Eintrag `klasse` | Kennung, Pflicht, aus `klassen`, byte-genau | die Klasse des Orts |

- Dasselbe Paar aus `raum` und `ordner` (auch zweimal ohne `ordner`) steht nur einmal (Stufe 10).
- **Pfadmuster:** Ein Eintrag trifft ein Ziel, wenn `raum` byte-genau der Raum des Ziels ist und `ordner` fehlt oder ein Ordner des Ziels
  ist, ganze Segmente: `kunden/o` trifft `kunden/o/x.md` und `kunden/o/a/x.md`, nicht `kunden/ox/x.md` und nicht `kunden/o.md`. Es gibt
  keine Platzhalter; dieselbe Regel gilt für `ordner` einer Regel im Schreibtor (Abschnitt 5, Punkt 2).
- **Ortsklasse:** die höchste Klasse (nach Position in `klassen`) aller Einträge, die das Ziel treffen; trifft keiner, ist die Ortsklasse
  `null`. Das ist `lage.ort` des Schreibtors (Abschnitt 3.3). Grund für das Maximum statt des nächsten Ordners: Ein Ort hebt nur, wie
  eine Regel der Admins, und die Reihenfolge der Liste zählt nicht. Ein Ordner mit niedrigerer Klasse in einem Raum mit Klasse bekommt
  darum nie die niedrigere; wer das will, gibt dem Raum keine Klasse und den Ordnern je eine.
- **Fehlt die Liste, hat kein Ort eine Klasse:** `lage.ort` ist `null`, und `auto` ergibt im Schreibtor die Vorgabestufe, wie bisher.

**Ordner** (für `regeln[].ordner` und `orte[].ordner`, Form des Schreibtors, Abschnitt 7): ein Text, nicht leer, ohne `/` am Anfang
und am Ende, ohne `//`, ohne ein Segment `..`, ohne Steuerzeichen (U+0000 bis U+001F, U+007F). Groß- und Kleinschreibung bleiben.
Ein Text, der diese Form bricht, ist Stufe 47; ein Wert, der kein Text ist, Stufe 6.

**Codes.** In den vorhandenen Stufen: 3 (ein Feld in Fassung 1 oder 2, ein unbekanntes Feld im Block, in einer Regel oder in einem
Eintrag von `orte`), 5 (ein Pflichtfeld einer Regel oder eines Eintrags fehlt), 6 (falscher Typ, auch `null`, etwa `schreiben` kein
Objekt, `regeln` oder `orte` keine Liste, `kennzeichen: null`), 8 (mehr als 1024 Regeln oder Einträge), 9 (Kennungsform von
`schluessel`, `kennzeichen`, `raum`, `klasse`), 10 (Doppel nach den Punkten oben), 12 (`klasse` nicht in `klassen`). Neu nach Stufe 45:

- 46 `einst.vorbelegung_unbekannt`: `vorbelegung_mensch` ist ein Text, aber weder `auto` noch `keine`.
- 47 `einst.ordner_form`: `ordner` einer Regel oder eines Eintrags ist ein Text, der die Form eines Ordners bricht.
- 48 `einst.datum_form` (Nachtrag 18.12.2026): `review_by` eines Servers in `mcp` ist ein Text, aber kein Kalendertag `JJJJ-MM-TT`
  ab dem Jahr 1970 (Abschnitt „Fassung 2: Block `mcp`“).

**Wer die Felder schreibt (Betreiberfrage, Empfehlung gebaut; Ergebnis vom 17.12.2026):** Nur die Admins. Die Werte gehören zur Ebene
`firma`, wie `herabstufen` und `rollen`. Der Leser `braind` liest nur seine eigene Einstellungsdatei und prüft vorher ihre Herkunft
(Eigner root oder das Dienstkonto, kein Schreibrecht für Gruppe und andere; Vertrag `braind`, Abschnitt 10.3). Eine Arbeitskopie einer
Person erreicht `braind` also nie. Bis der Lader von `regelebenen` die Felder aus der Firmenvorgabe spiegelt (offen, OPEN 23),
pflegt der Betreiber sie in der Einstellungsdatei von `braind`. Eine Gruppe oder ein Nutzer setzt keine Regel und keinen Ort.

- **Wer die Felder liest:** `braind` bei jedem Schreibaufruf aus dem Stand der Einstellungen dieses Aufrufs (Vertrag `braind`,
  Abschnitt 7). Ändert sich die Datei, gilt der neue Block ab dem nächsten Aufruf; eine ungültige Datei schaltet `braind` auf `aus`.
- Typisierte Sicht (Crate `einstellungen`): `Einstellungen::vorbelegung_mensch()`, `schreibregeln()`, `orte()` und
  `ortsklasse(raum, pfad)`; dazu die freie Funktion `einstellungen::ortsklasse(orte, raum, pfad)` für einen Leser, der nur die Liste hält.
  Ohne die Felder und in Fassung 1 und 2: `Vorbelegung::Auto`, keine Regel, kein Ort.
- Fälle (in `faelle/`, erzeugt von `bau-faelle.py`): `gueltig-schreiben-*`, `gueltig-orte-*`, `schreiben-*` und `orte-*`. Das Crate
  besteht sie (`tests/faelle.rs`; Randfälle und die Grenzen 1024 in `tests/schreiben.rs`).

## Block `gate` (Nachtrag 04.12.2026, Entscheid des Orchestrators E1 zu G7)

**Kein Feld in der Einstellungsdatei.** Die Regeln des Gate (`rust/spec/gate/README.md`, Abschnitt 5.4, Regeldatei der Fassung 1)
stehen in keiner Fassung dieser Datei. Die Regeldatei ist eine Ausgabe des Laders von `regelebenen`: Die Funktion
`regelebenen::gate::regeldatei(stand, wer)` baut sie aus den Schlüsseln `gate.sperrliste` und `gate.mcp` der Ebenen Firma, Gruppe und
Nutzer (`rust/spec/regelebenen/README.md`, Abschnitt 15.15). So gibt es eine Quelle, die Ebenen, und keine zweite in dieser Datei.

- **Unabhängig von der Fassung.** Die Regeldatei wirkt mit jeder Fassung der Einstellungsdatei, also auch mit dem Profil der Fassung 2
  (Erststart-Profil, Vorführdatei). Der Lader liest die Einstellungsdatei für sie nicht und hebt keine Datei auf eine neue Fassung.
- **`gate` bleibt ein unbekannter Schlüssel.** Ein Feld `gate` auf oberster Ebene ist in jeder Fassung `einst.schluessel_unbekannt`
  (Stufe 3). Fälle: `gate-in-fassung-3` und `gate-in-fassung-2`.
- **Kein Schalter.** Es gibt keinen Schlüssel, der das Gate abschaltet oder lockert, weder hier noch in den Ebenen (A02; Abschnitt 15.1 von
  `regelebenen`).

## Betreiberpflichten (Nachtrag 04.12.2026, Auftrag des Orchestrators; A77, A78, A94; gebaut)

alt: Titel „… A77, A78, A94; ausstehend)“; Abschnitt 15.19 von `regelebenen`, alt: „15.16“.

**Kein Feld in der Einstellungsdatei.** Die Optionen „KI-Kennzeichnung prüfen“ (A77) und „Entwurfsmarkierung“ (A78), die Option „Inventar“
und die Pflegefelder des Inventars (A94) sind Schlüssel der Ebene `firma` von `regelebenen` (`rust/spec/regelebenen/README.md`, Abschnitt
15.19: `optionen.ki_kennzeichnung`, `optionen.entwurfsmarkierung`, `export_tor.entwurf_sperrt`, `optionen.inventar`,
`inventar.pflege`; alt: ohne `export_tor.entwurf_sperrt`). Der Lader dort gibt zwei
Ausgaben: die **Pflichtendatei** (`regelebenen::pflichten::datei`) für Export-Tor, Gate und Betrieb und das **Inventar** mit Export
(`regelebenen::inventar::inventar`). Das folgt dem Muster „Block `gate`“ und dem Nachtrag des Orchestrators zum Auftrag vom 04.12.2026:
Neue Schlüssel kommen als Ausgabe des Laders, außer ein Leser braucht die Einstellungsdatei selbst.

- **Grund gegen eine neue Fassung (Muster Fassung 3).** Kein Leser der Pflichten liest diese Datei. Eine Fassung 4 brächte die Pflichten
  nur in Dateien der neuen Fassung, nicht in das Erststart-Profil der Fassung 2 (OPEN 19), und deutete den Fall `fassung-4`
  (`einst.fassung_unbekannt`) um. Die Ausgabe des Laders wirkt mit jeder Fassung (hergeleitet).
- **Unabhängig von der Fassung.** Die Pflichtendatei liest diese Datei nicht. Das Inventar liest sie (Routen, Modelle an Routen, Block
  `harness`, Block `mcp`) in jeder Fassung; eine Datei, die diesen Vertrag nicht besteht, ist dort `ebenen.datei_ungueltig` mit dem Code
  der Stufe hier.
- **Die Schlüssel bleiben unbekannt.** `pflichten`, `inventar` und `optionen` auf oberster Ebene, `ki_kennzeichnung` an einem Kunden und
  ein Pflegefeld (`zweck`, `verantwortlich`, `status`, `pruefdatum`) an einer Route, einem Server von `mcp` oder dem Eintrag `copilot` von
  `harness` sind in jeder Fassung `einst.schluessel_unbekannt` (Stufe 3). Es gibt keinen neuen Code und keine neue Stufe.
- **Leere Pflegefelder sperren nichts.** Weil kein Pflegefeld in dieser Datei steht, ändert die Pflege nichts an Routen, Netzzielen und
  Start.
- **Fälle** (in `faelle/` und `erwartet/`, erzeugt von `bau-faelle.py`): `gueltig-inventar-a94` (gültig; die Ausgangslage von A94 mit
  2 Routen, 2 Modellen, 1 Harness, 1 MCP-Server; `regelebenen` baut daraus das Inventar, und sein `pruefen.py` vergleicht beide Dateien),
  `pflichten-in-fassung-3`, `pflichten-in-fassung-2`, `inventar-in-fassung-3`, `optionen-in-fassung-3`, `kunde-mit-kennzeichnung`,
  `route-mit-zweck`, `mcp-mit-verantwortlich` und `harness-mit-status` (je `einst.schluessel_unbekannt`). Das Crate besteht sie
  (`tests/faelle.rs` liest `faelle/`). alt: „(ausstehend, `faelle-ausstehend/` und `erwartet-ausstehend/` …) Diese neun Fälle besteht das
  heutige Crate nach der Prüfreihenfolge schon (hergeleitet, nicht gemessen); sie stehen ausstehend, weil sie zur ungebauten
  Schnittstelle gehören. Rot sind die Fälle von `regelebenen` (Abschnitt 15.16). Mit dem Bau ziehen sie nach `faelle/` und `erwartet/`.“
- **Quelle der Datei des Inventars** (Entscheid P5, 04.12.2026): die Datei aus `lauf.einstellungen` der Startdatei,
  gelesen wie im Dienst (Pfad nur aus der Startdatei, höchstens 65 536 Byte, über dieses Crate). Eine Datei, die dieses Crate ablehnt,
  ist für das Inventar unlesbar und ergibt nie ein leeres Inventar (`regelebenen`, Abschnitt 15.19.3).
- **Kunden für die KI-Kennzeichnung** (Entscheid P3): `regelebenen::pflichten::datei` liest `kunden` dieser Datei. Ein Kunde der Option
  ohne Gegenstück hier gibt dort einen Hinweis mit seinem Index, nie mit dem Namen (`regelebenen`, Abschnitt 15.19.2).

## Preis je Route (Nachtrag 04.12.2026; Auftrag des Orchestrators, 04.12.2026; abgestimmt mit dem Vertrag modellweg)

**Kein Feld in der Einstellungsdatei.** Der Preis je Route und Modell (A85) steht in keiner Fassung dieser Datei. Er ist eine Ausgabe
des Laders von `regelebenen`: Die Funktion `regelebenen::kosten::preis(stand, route, modell)` liest ihn aus den Schlüsseln
`kosten.preise` und `kosten.mitschreiben` der Ebene `firma` (`rust/spec/regelebenen/README.md`, Abschnitt 15.16). „Lauf starten“
(Vertrag 1) nimmt den Preis von Route und Modell der Sitzung und reicht ihn als Optionen an den Modellweg weiter; der Modellweg liest
keine Datei.

- **Kein passender Eintrag:** keine Kosten in Geld, die Tokenfelder wie heute.
- **`kosten` bleibt ein unbekannter Schlüssel.** Ein Feld `kosten` auf oberster Ebene ist in jeder Fassung `einst.schluessel_unbekannt`
  (Stufe 3). Fall: `kosten-in-fassung-3`.

## Datenklassen je Anbieter und Modell (Nachtrag 04.12.2026; Entscheid zu A194, 04.12.2026)

**Kein Feld in der Einstellungsdatei.** Welche Datenklassen ein Modell je Anbieter und Modell sehen darf (A194, A196 b), steht in keiner
Fassung dieser Datei. Es ist der Schlüssel `modellklassen` des Katalogs von `regelebenen`; die Firma lockert, Gruppe und Nutzer engen
nur ein. Das Datentor liest die wirksame Auswahl über `regelebenen::modellklassen::wirksam(stand, wer)`
(`rust/spec/regelebenen/README.md`, Abschnitt 15.20; Wirkung im Vertrag `datentor`, Nachtrag A194). Grund: Ein Feld hier bräuchte eine
Fassung 4, die das Erststart-Profil (Fassung 2) nicht erreicht.

- **Bleibt:** `routen[].klasse` ist weiter die Höchstklasse der Route, `kundendaten_an_cloud.freigaben` weiter die Freigabe je Route
  und Kunde. Die Auswahl des Modells kommt im Datentor dazu.
- **`modellklassen` bleibt ein unbekannter Schlüssel.** Ein Feld `modellklassen` auf oberster Ebene ist in jeder Fassung
  `einst.schluessel_unbekannt` (Stufe 3). Fälle: `modellklassen-in-fassung-3` und `modellklassen-in-fassung-2`.

## Freigabe der Modelle je Anbieter und Modell (Nachtrag A196, Entscheid des Orchestrators, 18.12.2026)

**Kein Feld in der Einstellungsdatei.** Ob ein Modell eines Anbieters freigegeben ist (A196), steht in keiner Fassung dieser Datei. Es ist
der Schlüssel `modellfreigabe` des Katalogs von `regelebenen` (`rust/spec/regelebenen/README.md`, Abschnitt 15.25); die Firma gibt
frei, Gruppe und Nutzer ziehen nur zurück. Das Paket gibt die festen Paare des Erststart-Profils in der Vorlage der Firmenvorgabe frei,
nicht im Profil (Paketvertrag, Teil A3, „Ebene `firma`“). Grund: wie bei `modellklassen`; ein Feld hier bräuchte eine Fassung 4.

- **`modellfreigabe` bleibt ein unbekannter Schlüssel.** Ein Feld `modellfreigabe` auf oberster Ebene oder an einer Route ist in jeder
  Fassung `einst.schluessel_unbekannt` (Stufe 3), fail closed wie jeder fremde Schlüssel. Fälle: `modellfreigabe-in-fassung-3`,
  `modellfreigabe-in-fassung-2`, `modellfreigabe-in-fassung-1` und `modellfreigabe-in-route`.

## Kostenauswertung und Budgets (Nachtrag 04.12.2026, A86)

**Kein Feld in der Einstellungsdatei.** Die Option „Kostenauswertung und Budgets“ (A86, Vorgabe „aus“) steht in keiner Fassung dieser
Datei. Ihre Schlüssel `kosten.auswertung`, `kosten.budgets` und `kosten.kunden` stehen im Katalog von `regelebenen`, nur auf der Ebene
Firma (`rust/spec/regelebenen/README.md`, Abschnitt 15.18). Der Auswertungsbefehl liest sie dort über die Funktion
`regelebenen::auswertung::kosten(stand)`. So gibt es eine Quelle, die Ebenen, wie beim Block `gate`.

- **Kunde am Projekt.** Diese Datei kennt Kunden nur mit ihren Routen (Feld `kunden`), aber kein Projekt und keinen Kunden je Projekt.
  Die Zuordnung Projekt zu Kunde steht darum in `kosten.kunden`. Projekte und Kunden tragen dort Kennungen in der Form dieser Datei
  (Abschnitt „Form“, **Kennung**).
- **`kosten` bleibt ein unbekannter Schlüssel.** Ein Feld `kosten` auf oberster Ebene ist in jeder Fassung `einst.schluessel_unbekannt`
  (Stufe 3). Fälle: `auswertung-in-fassung-3` und `auswertung-in-fassung-2`.

## Vorgabe der Firma für die Netzziele (Nachtrag, 26.11.2026)

**Die Routentabelle mit ihren Netzzielen kommt nur aus der Vorgabe der Firma; die Datei des Nutzers darf Routen, Ziele und Pfade
nur streichen.** Grund: A45, die Routentabelle ist Vorgabe der Firma, und ein Nutzer ändert sie nicht. Die Einstellungsdatei, die
„Lauf starten“ liest, gehört dem Nutzer (Arbeitskopie, 0600). Bisher folgten aus ihr die Zielliste des Modellwegs und die Namen der
Wegwerf-CA; nur die Ziele mit Schlüssel waren über die root-eigene `halter.json` gebunden. Ein Nutzer konnte so ein Ziel ohne Schlüssel
ergänzen, eine Route in eine höhere Klasse heben oder das Ziel einer lokalen Route ändern.

- **Vorgabe:** eine Einstellungsdatei dieses Vertrags (Fassung 2) unter `/etc/werkbank/vorgabe.json`, Eigentümer root, Modus 0644, im
  Ordner `/etc/werkbank` (root, 0755). Der Pfad steht an einer Stelle: `VORGABE_PFAD` in `rust/crates/lauf/src/ziele/vorgabe.rs`. Das
  Paket legt sie als Kopie des Erststart-Profils an (Paketvertrag, Abschnitt „vorgabe.json“). Die Ziele beider Pläne, auch des Plans
  Business, stehen damit in der Vorgabe.
- **Gateway setzen (Entscheid des Orchestrators, 29.11.2026):** Die Vorgabe bleibt streng; Schritt 4b vergleicht jede Route, auch beim
  Cloud-Start. Die Adresse des Gateways der Firma ist Sache des Admins. Er setzt `ziel` und `modell` der Route `lokal` mit
  `sudo werkbank-gateway setzen <adresse> [<modell>]` in `vorgabe.json` und in der Arbeitskopie gleich (Paketvertrag, Abschnitt
  „werkbank-gateway“). Der Befehl prüft den neuen Inhalt beider Dateien mit dem Leser dieses Vertrags und danach mit Schritt 4b; erst dann
  schreibt er. Ein Ziel nur in der Arbeitskopie endet mit `lauf.vorgabe_route_abweichend` (Gegenprobe im Test
  `gateway::tests::only_the_working_copy_changed_is_refused_by_lauf` des Crates `lauf`). Ein lokales Ziel ohne festen Wert in der
  Vorgabe gibt es nicht: Die Person oder ein Agent könnte sonst den lokalen Weg umlenken. Ein Update des Pakets behält die Werte des
  Admins (`werkbank-gateway erneuern` in Schritt 2d). alt: Die Vorgabe war bis zum nächsten Update eine reine Kopie des Profils, und
  kein Weg setzte das Ziel in beiden Dateien.
  **Eine Route `lokal` ohne `modell` (Entscheid des Orchestrators, 30.11.2026):** Der Befehl verlangt an der Route `lokal` nur `ziel`; `modell` ist
  frei, wie Stufe 18 es für die Fassung 2 sagt. `setzen <adresse>` ohne Modell lässt eine Route ohne `modell` ohne `modell`;
  `setzen <adresse> <modell>` auf einer Route ohne `modell` fügt kein Feld ein und endet mit 66 (der Befehl ersetzt nur die Bytes eines alten
  Werts); `zeigen` schreibt für das fehlende Modell das feste Wort `(kein)`; `erneuern` übernimmt das Modell der alten Vorgabe, auch wenn sie
  keines trägt. Einzelheiten und Gründe stehen im Paketvertrag, Abschnitt „werkbank-gateway“, Punkt „Die Route `lokal` ohne `modell`“.
  alt: Der Befehl verlangte `modell` an der Route `lokal`; `setzen`, `zeigen` und `erneuern` endeten ohne Modell mit 66.
- **Schritt 4b von „Lauf starten“ (Vertrag 1), bei jedem Start, auch einem lokalen:** Jede Route in der Datei des Nutzers wird über
  ihren `schluessel` in der Vorgabe gesucht.
  - Fehlt sie dort, endet der Start mit `lauf.vorgabe_route_fremd` (`Route nicht in der Vorgabe der Firma`). Das gilt auch für
    dieselbe Route unter einem neuen Schlüssel.
  - `art`, `klasse`, die Stelle der Klasse in `klassen` und `ziel` müssen gleich der Vorgabe sein, auch bei einer lokalen Route. Sonst
    endet der Start mit `lauf.vorgabe_route_abweichend` (`Route weicht von der Vorgabe der Firma ab`). Die Stelle zählt mit, weil ein
    Umordnen von `klassen` eine Route sonst höher stellt, obwohl ihr Klassenname gleich bleibt. Streicht ein Nutzer eine ungenutzte
    Klasse vor einer genutzten, ist das darum auch eine Ablehnung (fail closed).
  - `modell`: Legt die Vorgabe ein Modell fest, muss die Route genau dieses tragen; ein anderes oder keines ist
    `lauf.vorgabe_route_abweichend`. Legt die Vorgabe keines fest, wählt der Nutzer frei; das gilt auch für eine lokale Route (Abschnitt „Lokale Route
    ohne Modell“). alt: „Eine lokale Route hat nach Stufe 18 immer ein Modell; dort ist es also immer fest.“
  - **Modell mit `auto`-Glied (Entscheid des Orchestrators, 29.11.2026).** Legt eine Route der Vorgabe ein Modell fest, das `auto`
    als eigenes Glied führt (Glieder zwischen `.`, `-`, `_`, `:`, `/`, `@`, `+`, jede Schreibweise; `modellwahl::fuehrt_auto`),
    ist die ganze Vorgabe ungültig: `lauf.vorgabe_kaputt` (78), vor jedem Kind, auch wenn der Nutzer diese Route streicht (fail
    closed). `autopilot` ist kein solches Glied. Grund: `--model auto` lässt die CLI `POST /auto` rufen, und das gibt ihr ein
    `access_token`; eine Vorgabe der Firma kann so nie `auto` erzwingen. Wählt die Arbeitskopie bei einer Vorgabe ohne Modell
    selbst ein Modell mit `auto`-Glied, sperrt es „Lauf starten“ (Vertrag 1, Abschnitt „Sperre `auto`“, `lauf.modell_auto`).
    Fälle: Vertrag 1, `aufruf-vorgabe-modell-auto` und Gegenprobe `aufruf-vorgabe-modell-autopilot`; Test im Bau:
    `ziele::vorgabe::tests::a_default_with_a_model_that_carries_auto_is_invalid`. alt: Die Vorgabe galt mit jedem Modellnamen
    nach Vertrag 2.
  - `eingeschraenktes_token` muss gleich der Vorgabe sein, in beiden Richtungen; ein fehlendes Feld gilt als `false`. Sonst endet der
    Start mit `lauf.vorgabe_schalter` (`Schalter eingeschraenktes_token weicht von der Vorgabe der Firma ab`). Grund: Der Halter liest
    den Schalter aus der root-eigenen `halter.json`, nie aus dieser Datei; ein abweichender Wert würde sonst still übergangen.
  - Jedes Netzziel der Route steht in der Vorgabe mit gleichem `host` (auch gleicher Unterdomänen-Form) und `port`. Es hat dieselbe
    Zugriffsart und `schluessel: true` nur, wo die Vorgabe den Schlüssel bindet. Jedes Paar aus Methode und Pfad steht wörtlich an
    diesem Ziel der Vorgabe. Ein Teilbaum `/x/*` deckt dabei keinen Pfad, den die Vorgabe nicht wörtlich nennt. Sonst endet der Start
    mit `lauf.vorgabe_erweitert` (`Netzziel nicht in der Vorgabe der Firma`).
- **Streichen gilt:** eine Route, ein Ziel, einen Pfad oder die Schlüsselbindung weglassen. Zielliste und Namen der CA entstehen dann
  ohne das Gestrichene, wie bisher aus der Route des Nutzers.
- **Ergänzen oder Ändern ist eine Ablehnung, nie stilles Ignorieren.** Alle fünf Codes enden mit Exit 78 (alt: „Alle vier Codes“;
  dazu kam `lauf.vorgabe_admin_erweitert`).
- **Fail closed:** Fehlt die Vorgabe oder ein Ordner darüber, endet der Start mit `lauf.vorgabe_fehlt` (`Vorgabe der Firma fehlt`), auch
  ein lokaler. Ist sie nicht root-eigen, für Gruppe oder andere schreibbar, ein Verweis oder keine reguläre Datei, liegt sie in einem
  Ordner, der nicht root gehört oder für Gruppe oder andere schreibbar ist, ist sie größer als 65536 Byte oder nicht lesbar, endet er
  mit `lauf.vorgabe_unsicher`. Verletzt sie diesen Vertrag, endet er mit `lauf.vorgabe_kaputt`. Alle Exit 78. Es gibt keinen Rückfall
  auf die Datei des Nutzers.
- **Prüfung über Deskriptoren:** Von `/` an öffnet „Lauf starten“ jeden Ordner mit `O_NOFOLLOW` und `O_DIRECTORY` relativ zum vorigen und
  prüft ihn mit `fstat`. Die Datei öffnet es mit `O_NOFOLLOW` und prüft sie mit `fstat`, bevor es ein Byte liest. Ein Ordner über dem
  letzten darf schreibbar sein, wenn er das Sticky-Bit trägt (wie `/tmp`); der Ordner der Datei nie.
- **Werte der Admins: nur streichen oder verengen (Entscheid des Orchestrators E5, 03.12.2026; Bezug und Rechte: Entscheid des
  Orchestrators zu OPEN 17, 03.12.2026).** Für die Werte der Admins außerhalb der Routentabelle gilt dieselbe Regel wie für die
  Routentabelle: Die Datei des Nutzers darf sie streichen oder verengen, nie erweitern. **Bezug ist die Quelle jedes Werts**, eine Datei
  mit Systemrechten; der Lader von `regelebenen` schreibt nur die Arbeitskopie, nie `vorgabe.json` (E4; `rust/spec/regelebenen/README.md`
  Abschnitt 15.12.4 und OPEN 29).

  | Wert | Quelle | Wer vergleicht vor dem Anwenden |
  |---|---|---|
  | Routen, Netzziele, `eingeschraenktes_token`, `ziel_oeffentlich`, `protokoll_pfad_voll` | `vorgabe.json` | „Lauf starten“, Schritt 4b (für `protokoll_pfad_voll` noch nicht gebaut, OPEN 21) |
  | `leseklassen` | Firmenvorgabe `/etc/werkbank/vorgabe/firmenvorgabe.json`, nach der Zuordnung Konto zu Pseudonym durch den Dienst | der Dienst, bevor er die Liste an datentor gibt |
  | `herabstufen` | wirksamer Wert von `optionen.herabstufen` aus den Ebenen von `regelebenen`, gelesen vom Lader | der Dienst, bevor er `tiefe` an datentor gibt (Abschnitt „Fassung 3“, Feld `herabstufen`) |
  | Block `effort`, Optionen des Pilots (`harness.copilot.werkzeuge_ohne_rueckfrage`, Ziel der Telemetrie) | Feld `werte` der Firmenvorgabe (Ebene `firma`), von „Lauf starten“ selbst gelesen; der Inhalt der Werkzeugliste zusätzlich aus `vorgabe.json` | „Lauf starten“, Schritt 4b (Punkt „Vergleich in Schritt 4b“ unten; noch nicht gebaut) |

  Die Regel des Verengens je Wert:
  - **Block `effort`:** Für Harness, Route und Modell des Starts müssen die erlaubten Efforts nach der Datei des Nutzers (Regel
    „Erlaubte Efforts eines Starts“) eine Teilmenge der erlaubten Efforts nach der Quelle sein. Ein Eintrag zu streichen kann eine
    Wahl erweitern; darum zählt nur das Ergebnis, nicht die Einträge. Die `vorgabe` eines Starts prüft weiter Stufe 18 von
    Vertrag 1 gegen die Grenze der Datei des Nutzers; diese liegt dann in der Grenze der Quelle.
  - **`harness.copilot.werkzeuge_ohne_rueckfrage`:** Jeder Wert steht in der Liste von `vorgabe.json` an derselben Stelle; die
    Ebene `firma` entscheidet nur, ob die Liste gilt (`optionen.copilot_ohne_rueckfrage`). Ist der Schalter aus oder fehlt er, darf
    die Datei des Nutzers den Block nur mit leerer Liste tragen (Entscheid des Orchestrators zu E5, D1, 03.12.2026). Grund: Die Ebene
    `firma` trägt nur einen Schalter, keine Liste. alt: „jeder Wert steht auch in der Quelle. Nennt die Quelle keinen Wert, darf die Datei
    des Nutzers den Block nur mit leerer Liste tragen.“
  - **Ziel der Telemetrie:** Ist `optionen.copilot_telemetrie` aus oder fehlt der Wert, trägt keine Route der Datei des Nutzers ein
    Netzziel mit einem Host der geschlossenen Liste (OPEN 12). Grund: Schritt 4b vergleicht die Netzziele nur mit `vorgabe.json`, und
    `vorgabe.json` ist eine Kopie des Erststart-Profils mit beiden Telemetriezielen (gemessen am 03.12.2026: `postinst` kopiert
    `erststart.json`; `lauf/src/ziele/schnitt.rs` prüft nur die Teilmenge). Ohne diese Zeile hielte die Option nur der Lader beim
    Start des Dienstes (Entscheid des Orchestrators zu E5, 03.12.2026).
  - **`ziel_oeffentlich`:** `true` nur, wo `vorgabe.json` an derselben Route `true` sagt.
  - **`protokoll_pfad_voll` (Nachtrag 10.12.2026):** `true` nur, wo `vorgabe.json` an derselben Route `true` sagt. Fehlt der Schalter
    dort, gilt `false`, auch wenn die Datei des Nutzers `true` sagt (fail closed).
  - **`leseklassen`:** Jeder Eintrag `nutzer` der Quelle steht auch in der Datei des Nutzers, mit derselben oder einer niedrigeren
    Klasse; ihn zu streichen hieße, die Person auf ihre Gruppen zurückzustufen, und das kann sie heben. Jeder Eintrag der Datei des
    Nutzers steht in der Quelle mit demselben Paar aus `ebene` und `wer` und einer Klasse, die nicht niedriger liegt. Ein Eintrag
    `gruppe` darf fehlen. Jede Klasse eines Eintrags steht an derselben Stelle von `klassen` wie in `vorgabe.json`.

  Weitet die Arbeitskopie einen Wert, endet der Start mit `lauf.vorgabe_admin_erweitert` (`Wert der Admins weiter als die Vorgabe der
  Firma`, Exit 78). Der Dienst gibt dann keine `leseklassen` an datentor; es gilt P2, niemand liest.

  **Falsche Rechte: fail closed, ohne Rückfall.**
  - `vorgabe.json`: wie unten, `lauf.vorgabe_unsicher` oder `lauf.vorgabe_fehlt` (Exit 78).
  - Firmenvorgabe mit falschen Rechten (`rust/spec/regelebenen/README.md` Abschnitt 15.12.3, H3): Der Lader lädt keine Admins, keine
    `leseklassen` und keine Werte der Ebene `firma`. Es entsteht kein Tor. Ein Start endet mit `lauf.vorgabe_unsicher`, sobald die Datei des Nutzers einen Wert trägt, der aus dieser Datei kommen müsste: einen
    Block `effort` mit Grenzen, eine nicht leere Liste ohne Rückfrage oder ein Ziel der Telemetrie. Sonst läuft der Start, ohne Werte der
    Ebene `firma`. alt: „Ein Start endet mit `lauf.vorgabe_unsicher`, sobald `effort` oder eine Option des Pilots aus dieser Datei kommt.“
  - Fehlt die Firmenvorgabe, gilt regelebenen Abschnitt 15.12.4: keine Admins, leere `leseklassen`. Für den Block `effort` gilt dann
    „kein Effort wählbar“ wie bei einem fehlenden Block.

  alt: „Der Lader von `regelebenen` schreibt sie darum in die Vorgabe und gleich in die Arbeitskopie (E4, OPEN 17). Schritt 4b vergleicht
  bei jedem Start“, gefolgt von denselben vier Regeln, jeweils gegen „die Vorgabe“. „Der Dienst wendet `leseklassen` erst nach demselben
  Vergleich an (Vertrag `dienst`, OPEN 17).“
- **Vergleich in Schritt 4b (Entscheid des Orchestrators zu E5, 03.12.2026; noch nicht gebaut, Bau bis 09.12.2026).** Er gilt für die
  Liste ohne Rückfrage, den Block `effort` und das Ziel der Telemetrie, in dieser Reihenfolge. `leseklassen` folgt mit Fassung 3 im
  Dienst, weil die Datei des Nutzers das Feld heute nicht tragen kann.
  - **Ort:** „Lauf starten“ (`rust/crates/lauf/src/route_pruefung.rs`), direkt nach dem Vergleich der Routen mit `vorgabe.json` und vor
    der Modellwahl; unter Unix und Windows dieselbe Stelle. Es gibt keinen zweiten Vergleich im Dienst. Grund: „Lauf starten“ wendet
    die Werte an und liest die Datei des Nutzers selbst. Ein Bezug, den der Dienst über Dateien der Person reichte, ließe sich von der
    Person ändern.
  - **Bezug:** „Lauf starten“ liest die Firmenvorgabe selbst, mit denselben Rechten wie der Dienst (`regelebenen` 15.12.3, H3). Unter
    Unix dient beiden ein gemeinsamer Leser im Crate `vorgabe-leser` (neu, mit seinem Bau). Er ruft H3 und H4 von
    `regelebenen` wortgleich auf und öffnet über Deskriptoren. `regelebenen` bleibt eine reine Bibliothek ohne Dateizugriff
    (Entscheid des Orchestrators, 03.12.2026). Unter Linux ist das `/etc/werkbank/vorgabe/firmenvorgabe.json`, unter Windows die
    Datei `%ProgramData%\agent-workbench\admin\firmenvorgabe.json` über `verwaltet_oeffnen` mit der Liste von `admin\`. Unter Windows liest der Leser die Datei nur mit geschützter Liste und mit
    der Gruppe der Administratoren oder SYSTEM als Besitzer; den Schritt für die IT nennt `regelebenen` 15.12.4. Im Prüfbau liegt sie neben
    dem Programm und gehört der eigenen Kennung, wie `vorgabe.json`. Der Stand hat leere `admins` und `leseklassen`; ein Pseudonym
    braucht „Lauf starten“ nicht.
  - **Soll aus dem Lader:** „Lauf starten“ ruft `regelebenen::einstellungsdatei::schreiben` mit den Bytes der Datei des Nutzers und
    diesem Stand. Der Lader schreibt dabei nichts. Sein Ergebnis, gelesen mit diesem Vertrag, ist das Soll: die Datei, wie sie unter den
    Werten der Firma höchstens sein darf. Die Datei des Nutzers darf gegenüber dem Soll nichts erweitern:
    1. Jeder Wert der Liste ohne Rückfrage steht in der Liste des Solls und in der Liste von `vorgabe.json`.
    2. Für Harness, Route und Modell des Starts sind die erlaubten Efforts der Datei eine Teilmenge der erlaubten Efforts des Solls.
       Nur das Ergebnis zählt: Ein gestrichener Eintrag, der eine Wahl erweitert, fällt so auf.
    3. Jedes Netzziel der Datei steht an derselben Route im Soll. Das trifft nur die Ziele der Telemetrie, weil der Lader nur sie
       entfernt.
  - **Code:** der erste Treffer endet den Start mit `lauf.vorgabe_admin_erweitert` (Exit 78), vor jedem Kind.
  - **Fehler beim Bezug und im Lader** enden den Start vor jedem Kind, fail closed:
    - Der Lader meldet `ebenen.datei_nicht_tragbar` (die Datei kann einen Wert der Firma nicht tragen, etwa eine Grenze einer Klasse, die
      sie nicht kennt): `lauf.vorgabe_admin_erweitert` (Exit 78). Grund: Ohne Soll lässt sich nicht zeigen, dass die Datei nichts weitet.
    - Der Lader meldet `ebenen.firmenwert_ungueltig` (ein Wert der Firma außerhalb des Katalogs), oder der Leser meldet einen Ladefehler
      der Firmenvorgabe (H4): `lauf.vorgabe_unsicher`, auch wenn die Datei des Nutzers keinen dieser Werte trägt. Grund: Der Dienst
      lehnt in beiden Lagen jedes Starten ab (Vertrag `dienst`, Nachtrag „Arbeitskopie nach E4“, Punkte 3a und 7); `lauf` ist nicht
      weiter. Anders bei falschen Rechten (oben): Dort fehlen die Werte der Firma nur.
    - Ein Fehler der Eingabe beim Lader kann nach Schritt 3 nicht entstehen, weil Schritt 3 die Datei schon gelesen hat. Tritt er auf,
      endet der Start mit `lauf.intern`.
  - **Ohne Firmenvorgabe** gibt es keine Werte der Firma: kein Effort wählbar, die Liste muss leer sein, kein Ziel der Telemetrie.
    Falsche Rechte siehe oben.
  - **Pflichtfälle** (Tests der Regel mit eingespeistem Stand; Fälle von „Lauf starten“ mit Firmenvorgabe im Prüfbau). Jeder Fall nennt
    den erwarteten Ausgang; „erweitert“ heißt `lauf.vorgabe_admin_erweitert`.

    | Nr. | Fall | Erwartet |
    |---|---|---|
    | 1 | Liste leer, keine Firmenvorgabe | Start läuft |
    | 2 | Liste `[shell]`, Schalter an, `vorgabe.json` mit `shell` | Start läuft |
    | 3 | Liste `[shell]`, Schalter aus | erweitert |
    | 4 | Liste `[shell]`, Schalter fehlt | erweitert |
    | 5 | Liste `[shell, write]`, Schalter an, `vorgabe.json` nur mit `shell` | erweitert |
    | 6 | Liste `[shell]`, keine Firmenvorgabe | erweitert |
    | 7 | Efforts gleich der Firma | Start läuft |
    | 8 | ein Effort weniger als die Firma | Start läuft |
    | 9 | ein Effort mehr für Harness, Route und Modell des Starts | erweitert |
    | 10 | eine Grenze gestrichen, dadurch ein Effort wählbar | erweitert |
    | 11 | weiter nur für ein anderes Harness oder eine andere Route | Start läuft |
    | 12 | Firma ohne `effort.grenzen`, die Datei erlaubt für den Start einen Effort | erweitert |
    | 13 | Ende zu Ende über den Dienst: ungültige Datei beim Start des Dienstes, danach eine gültige mit nicht erlaubtem Effort (Vertrag `dienst`, Nachtrag „Arbeitskopie nach E4“, Punkt 9) | erweitert |
    | 14 | Telemetrie aus, Ziel `telemetry.individual.githubcopilot.com` | erweitert |
    | 15 | Telemetrie aus, Ziel `telemetry.business.githubcopilot.com` | erweitert |
    | 16 | Telemetrie an, beide Ziele | Start läuft |
    | 17 | Telemetrie aus, kein Ziel der Telemetrie | Start läuft |
    | 18 | Lader: Telemetrie aus entfernt beide Hosts, an lässt beide (`regelebenen` 15.14) | wie beschrieben |
    | 19 | Firmenvorgabe mit fremdem Eigner, falschem Modus oder als Verweis, die Datei mit Block `effort` | `lauf.vorgabe_unsicher` |
    | 20 | wie 19, die Datei ohne Block `effort`, ohne Liste, ohne Ziel der Telemetrie | Start läuft |
    | 21 | Firmenvorgabe fehlt, die Datei ohne diese drei Werte | Start läuft |
    | 22 | Prüfbau: Firmenvorgabe neben dem Programm mit eigener Kennung, Fälle 2 und 9; im ausgelieferten Bau gilt nur der feste Pfad | wie 2 und 9 |
    | 23 | Windows (Block der echten MSI): Firmenvorgabe in `admin\`, abgelegt mit den drei Befehlen aus `regelebenen` 15.12.4, ein erweiterter Effort. Dazu drei Lagen der Ablage: alle drei Befehle; ohne `/setowner`; verschoben mit einem fremden ausdrücklichen Eintrag, ohne `/reset`. Der gemeinsame Aufruf von `/grant:r` und `/setowner` ist gemessen (rc 87, `regelebenen` 15.12.4) und kein Teil des Falls mehr | Exit 78, erweitert; Ablage: gelesen; abgelehnt (oder gelesen, wenn der Besitzer schon passt, dann den gemessenen Besitzer nennen); abgelehnt |
    | 24 | Windows (Block der echten MSI): Firmenvorgabe in `admin\` nur mit den geerbten Einträgen; die Datei des Nutzers trägt einen Block `effort` | keine Werte der Firma, `lauf.vorgabe_unsicher` |

    Fall 13 kommt zuletzt, die Fälle 23 und 24 mit dem Block der echten MSI. Mutanten der Regel und des Lesers laufen nur im Einschluss.
- **Nicht verglichen** werden heute `klassen` über die Stellen der Routen und der Leseklassen hinaus, `vorgabestufe`, `kunden`,
  `kundendaten_an_cloud` und `mcp`. Keines davon öffnet ein Netzziel oder ändert eine Route. Für sie gilt E5 ebenso, sobald ein
  Leser sie als Wert der Admins nimmt; die genaue Regel des Verengens folgt dann. alt: „Nicht verglichen werden heute `klassen` über
  die Stellen der Routen hinaus, `vorgabestufe`, `kunden`, `kundendaten_an_cloud`, `harness`, `mcp` und der Block `effort`. Keines
  davon öffnet ein Netzziel oder ändert eine Route. Der Block `effort` trägt aber Grenzen der Admins; liest das Crate ihn, muss er
  ebenfalls aus der Vorgabe kommen (OPEN 15).“
- Der Prüfbau (Feature `pruefbau`) liest `vorgabe.json` neben dem Programm und nimmt neben root auch den eigenen Nutzer als Eigentümer;
  der ausgelieferte Bau nimmt nur root.
- Tests: `crates/lauf/src/ziele/vorgabe/tests.rs` (Regeln, Lesen, Routentabelle, Schnittmenge), `crates/lauf/src/ablauf/tests.rs`
  (Schritt 4b).


## Fassung 3: Feld `llm_sortierung` (Nachtrag 18.12.2026, A138)

Projektentscheid vom 17.12.2026: Die Option „LLM-Sortierung“ der Brain-Suche steht in dieser Datei,
Vorgabe aus. Was die Option bewirkt und welches Tor vor dem Aufruf steht, sagt der Vertrag `braind`, Abschnitt 9.1.

```json
"llm_sortierung": {"an": true, "route": "cloud-a", "tiefe": 30, "frist_ms": 8000}
```

| Feld | Form | Bedeutung |
|---|---|---|
| `llm_sortierung` | Objekt, optional, oberste Ebene | fehlt das Feld, ist die Option aus |
| `an` | Wahrheitswert, Pflicht | `true` schaltet die Sortierung ein; `false` lässt sie aus |
| `route` | Kennung, Pflicht, muss in `routen` stehen | die Route der Registry, die ordnet; das Modell kommt aus der Registry des Dienstes, nie aus dieser Datei (A13, A29) |
| `tiefe` | Ganzzahl, optional, 2 bis 50, Vorgabe 30 | so viele freie Treffer nach der Mischung gehen höchstens an die Route |
| `frist_ms` | Ganzzahl, optional, 500 bis 60000, Vorgabe 8000 | so lange wartet eine Suche höchstens auf die Reihenfolge |

- **Fassung 3, keine Fassung 4.** Vorbild ist `herabstufen`: ein optionales Feld, und eine Datei der Fassung 3 ohne das Feld wirkt
  unverändert. In Fassung 1 und 2 ist das Feld ein unbekannter Schlüssel (`einst.schluessel_unbekannt`, Stufe 3), auch mit
  `an: false`. Eine Leserin der Fassung 3 ohne dieses Feld lehnt eine Datei mit dem Feld mit Stufe 3 ab; sie sortiert also nie
  still. Das Erststart-Profil und die Vorführdatei bleiben Fassung 2: Nach einer frischen Installation ist die Option aus.
  Gewählt wurde Fassung 3 und keine eigene Fassung, weil der Nachtrag vom 17.12.2026 (`schreiben` und `orte`) dieselbe Fassung
  erweitert und alle drei Felder optional sind; sie stehen zusammen in einer Datei. Fassung 3 ist also die Fassung 3 mit
  `schreiben` und `orte` und dazu `llm_sortierung`.
- **Keine eigene Stufe.** Jede Verletzung fällt in eine Stufe, die es schon gibt: ein fremder Schlüssel im Objekt Stufe 3, `an`
  oder `route` fehlt Stufe 5, ein falscher Typ (auch `null`, `1.0` oder ein Text für eine Zahl) Stufe 6, `route` keine Kennung
  Stufe 9, `route` nicht in `routen` Stufe 14 (`einst.route_unbekannt`), `tiefe` außerhalb 2 bis 50 Stufe 8 (`einst.anzahl`:
  `tiefe` ist die Zahl der Kandidaten), `frist_ms` außerhalb 500 bis 60000 Stufe 32 (`einst.frist_bereich`). Darum braucht das Feld
  keine Stufe nach 47.
- **Werte.** Tiefe 30 und Frist 8000 ms sind die Werte der Messung vom 19.11.2026: Haiku 4.5 brauchte im Median 1,97 bis 2,15 s
  je Frage, 0 von 240 Aufrufen lagen über 8 s; Tiefe 40 fiel am 20.11.2026 durch (Vertrag `braind`, Abschnitt 9.1).
- **Wer es setzt.** Der Betreiber des Dienstes in der Datei, die `braind` liest. Für Kundendaten bleibt die Option aus; das Tor
  in `braind` ruft die Route für einen Kandidaten eines Kunden ohnehin nie (A50, A128). Ob eine Arbeitskopie des Nutzers das Feld
  nur ausschalten darf (E5), regelt der Vergleich der Arbeitskopie; er kennt das Feld noch nicht (offen).
- **Fälle.** `gueltig-llm-sortierung-*` und `llm-sortierung-*` in `faelle/` und `erwartet/`.

## Fassung 3: Feld `geteilte_raeume` (Nachtrag 21.12.2026, F8)

Entscheid des Orchestrators, 21.12.2026: Die Firmenoption „geteilte Räume freigeben“ steht in dieser Datei, Vorgabe aus. Was sie
bewirkt und welche Prüfung vor dem Teilen steht, sagt der Vertrag `braind`, Abschnitt 18.1. `braind` liest die Option von hier und hat
keine eigene mehr. Die Liste der Zielräume (`teilen.zielraeume` in der Konfiguration von `braind`) bleibt dort, weil sie Räume aus
dem Git-Server nennt, die dieser Vertrag nicht kennt.

```json
"geteilte_raeume": {"an": true}
```

| Feld | Form | Bedeutung |
|---|---|---|
| `geteilte_raeume` | Objekt, optional, oberste Ebene | fehlt das Feld, ist die Option aus |
| `an` | Wahrheitswert, Pflicht | `true` erlaubt das Teilen in einen Raum aus `zielraeume` von `braind`; `false` lehnt jedes Teilen ab (403 `braind.teilen_aus`) |

- **Fassung 3, keine Fassung 4.** Vorbild ist `herabstufen`: ein optionales Feld, und eine Datei der Fassung 3 ohne das Feld wirkt
  unverändert. In Fassung 1 und 2 ist das Feld ein unbekannter Schlüssel (`einst.schluessel_unbekannt`, Stufe 3). Das Erststart-Profil
  und die Vorführdatei bleiben Fassung 2: Nach einer frischen Installation teilt niemand.
- **Keine eigene Stufe.** Jede Verletzung fällt in eine Stufe, die es schon gibt: ein fremder Schlüssel im Objekt Stufe 3 (etwa
  `zielraeume` an dieser Stelle), `an` fehlt Stufe 5 (`einst.schluessel_fehlt`), ein falscher Typ, auch `null` oder ein Text für `an`,
  Stufe 6 (`einst.typ_falsch`).
- **Wer es setzt.** Die Admins der Firma schalten die Option in der Datei, die `braind` liest (F8: „damit die Admins sie schalten“).
- Typisierte Sicht (Crate `einstellungen`): `Einstellungen::geteilte_raeume_an()` ist `true` nur, wenn die Datei `an: true` sagt;
  ohne das Feld und in Fassung 1 und 2 ist sie `false`. Gleiche Form wie `herabstufen_an()`.
- **Fälle.** `gueltig-geteilte-raeume-*` und `geteilte-raeume-*` in `faelle/` und `erwartet/`.

## Fehlercodes und Prüfreihenfolge

Die Prüfung meldet genau einen Code: den der ersten verletzten Stufe in dieser Reihenfolge. Innerhalb einer Stufe ist
es gleich, welche Stelle verletzt ist, denn der Code ist derselbe. Die Codes sind feste Texte. Der Kern-Dienst reicht
sie unverändert an die Ansicht durch.

| Stufe | Code | Verletzung | Grund (fest, ASCII) |
|---|---|---|---|
| 1 | `einst.zu_gross` | mehr als 65536 Byte | `Einstellungsdatei zu gross` |
| 2 | `einst.json_ungueltig` | kein UTF-8, BOM, Syntaxfehler, doppelter Schlüssel in einem Objekt, oberste Ebene kein Objekt, Text nach dem Objekt, mehr als 127 Verschachtelungsebenen | `kein gueltiges JSON` |
| 3 | `einst.schluessel_unbekannt` | ein Schlüssel außerhalb der Form der Bezugsfassung, auf jeder Ebene (in Fassung 1 auch `ziel`, `modell` und `netzziele` einer Route; in Fassung 1 und 2 auch `leseklassen`, `herabstufen`, `rollen`, `gruppen`, `schreiben`, `orte`, `llm_sortierung`, `ziel_oeffentlich` und `protokoll_pfad_voll`; alt: ohne `llm_sortierung`, davor ohne `schreiben` und `orte`, davor „`leseklassen` und `ziel_oeffentlich`“) | `unbekannter Schluessel` |
| 4 | `einst.route_ohne_klasse` | eine Route ohne `klasse` oder mit `klasse: null` | `Route ohne Klasse` |
| 5 | `einst.schluessel_fehlt` | ein Pflichtschlüssel der Bezugsfassung fehlt (in beiden Fassungen `fassung`, `klassen`, `routen`, `kunden`, `kundendaten_an_cloud`, dazu `vorgabe` und `freigaben` darin, `route` und `kunde` einer Freigabe, `schluessel` und `art` einer Route, `schluessel` eines Kunden; in Fassung 2 `netzziele` einer Route, `host`, `port` oder `zugriff` eines Netzziels, `methode` oder `pfad` eines Pfadeintrags; `ziel` und `modell` der lokalen Route siehe Stufe 18) | `Pflichtfeld fehlt` |
| 6 | `einst.typ_falsch` | falscher JSON-Typ (etwa `fassung` als Text oder `1.0`, `kundendaten_an_cloud` als Text, `ziel` oder `modell` kein Text, `schluessel` kein Wahrheitswert, `port` kein Zahlwort einer Ganzzahl) | `falscher Typ` |
| 7 | `einst.fassung_unbekannt` | `fassung` ist eine Ganzzahl, aber nicht `1`, `2` oder `3` (alt: weder `1` noch `2`) | `Fassung unbekannt` |
| 8 | `einst.anzahl` | eine Liste außerhalb ihrer Grenzen (etwa keine Route, keine Klasse, mehr als 64 Netzziele, `pfade` leer oder mit mehr als 32 Einträgen) | `Anzahl ausserhalb der Grenzen` |
| 9 | `einst.kennung_form` | eine Kennung verletzt die Form | `Kennung hat falsche Form` |
| 10 | `einst.kennung_doppelt` | doppelt in `klassen`, in Routen- oder Kundenschlüsseln, in `erlaubt`, `verboten` oder `freigaben` (dort dasselbe Paar `route`/`kunde` zweimal) oder in `netzziele` einer Route (dasselbe Paar `host`/`port` zweimal) oder in `pfade` (dasselbe Paar `methode`/`pfad` zweimal). Routen- und Kundenschlüssel sind getrennte Namensräume: eine Route und ein Kunde dürfen denselben Schlüssel tragen | `Kennung doppelt` |
| 11 | `einst.art_unbekannt` | `art` ist weder `cloud` noch `lokal` | `Routenart unbekannt` |
| 12 | `einst.klasse_unbekannt` | `klasse` einer Route steht nicht in `klassen` | `Klasse unbekannt` |
| 13 | `einst.vorgabestufe_unbekannt` | `vorgabestufe` steht nicht in `klassen` | `Vorgabestufe unbekannt` |
| 14 | `einst.route_unbekannt` | `erlaubt`, `verboten` oder eine Freigabe nennt eine Route, die nicht in `routen` steht | `Route unbekannt` |
| 15 | `einst.kunde_unbekannt` | eine Freigabe nennt einen Kunden, der nicht in `kunden` steht | `Kunde unbekannt` |
| 16 | `einst.vorgabe_wert` | `kundendaten_an_cloud.vorgabe` ist ein Text, aber nicht `nie` | `Vorgabe nicht nie` |
| 17 | `einst.freigabe_route_lokal` | eine Freigabe nennt eine Route der Art `lokal` | `Freigabe fuer lokale Route` |
| 18 | `einst.ziel_art` | Fassung 2: eine lokale Route ohne `ziel`, oder eine Cloud-Route mit `ziel` (alt: auch eine lokale Route ohne `modell`; Abschnitt „Lokale Route ohne Modell“) | `Ziel oder Modell passt nicht zur Routenart` |
| 19 | `einst.ziel_schema` | das Schema des Ziels ist nicht `http` oder `https` (auch `HTTP`, auch ohne `://`) | `Ziel mit falschem Schema` |
| 20 | `einst.ziel_form` | das Ziel verletzt die Form (Host, Port fehlt oder mit führender Null, Pfad, `/v1` fehlt am Ende, Nutzerteil, Anfrage, Länge) | `Ziel hat falsche Form` |
| 21 | `einst.ziel_port` | der Port des Ziels ist 0 oder größer als 65535 | `Port des Ziels ausserhalb 1 bis 65535` |
| 22 | `einst.ziel_host` | die Hostregel ist verletzt (öffentliche IPv4, `0.0.0.0`, `http` zu einem anderen Host als `127.0.0.1`) | `Ziel nicht lokal` |
| 23 | `einst.modell_form` | `modell` einer Route verletzt Länge oder Zeichenvorrat | `Modell hat falsche Form` |
| 24 | `einst.netzziel_lokal` | eine lokale Route hat mindestens ein Netzziel | `Netzziel an lokaler Route` |
| 25 | `einst.netzziel_form` | ein `host` eines Netzziels verletzt die Form (IP, `localhost`, ein Teil, Platzhalter außer `*.`) | `Netzziel hat falsche Form` |
| 26 | `einst.netzziel_port` | ein `port` eines Netzziels liegt außerhalb 1 bis 65535 | `Port des Netzziels ausserhalb 1 bis 65535` |
| 27 | `einst.zugriff_unbekannt` | `zugriff` eines Netzziels ist nicht `verbinden`, `http-lesen` oder `kopf-einsetzen` | `Zugriffsart unbekannt` |
| 28 | `einst.zugriff_felder` | `schluessel` oder `pfade` fehlt bei `kopf-einsetzen`, oder eines von beiden steht bei einer anderen Zugriffsart | `Felder passen nicht zur Zugriffsart` |
| 29 | `einst.pfad_form` | `methode` oder `pfad` eines Pfadeintrags verletzt die Form | `Pfad hat falsche Form` |
| 30 | `einst.verbinden_mit_schluessel` | eine Route mit gebundenem Schlüssel hat ein Ziel mit `verbinden` | `Tunnel neben Schluessel` |
| 31 | `einst.schluessel_unterdomaene` | ein Ziel mit `schluessel: true` steht in Unterdomänen-Form | `Schluessel an Unterdomaene` |
| 32 | `einst.frist_bereich` | Fassung 2: `frist_ms` oder `einloesefrist_ms` eines Servers im Block `mcp` ist eine Ganzzahl außerhalb von 1 bis 86400000 | `Frist ausserhalb des Bereichs` |
| 33 | `einst.mcp_doppelt` | Fassung 2: ein Werkzeugname steht in `lesen` und in `schreiben` desselben Servers | `Werkzeug in lesen und schreiben` |
| 34 | `einst.werkzeug_wert` | Fassung 2: ein Wert in `harness.copilot.werkzeuge_ohne_rueckfrage` ist ein Text, aber nicht `shell`, `write` oder `such-mcp` | `Werkzeugwert nicht erlaubt` |
| 35 | `einst.effort_harness` | Fassung 2 (Nachtrag 26.11.2026): `harness` einer Grenze in `effort.grenzen` steht nicht in der Harness-Tabelle von Vertrag 1 | `Harness der Effort-Grenze unbekannt` |
| 36 | `einst.effort_wert` | Fassung 2 (Nachtrag 26.11.2026): ein Wert in `erlaubt` einer Grenze ist kein Effort-Wert dieses Harness | `Effort-Wert nicht erlaubt` |
| 37 | `einst.token_ohne_schluessel` | Fassung 2: `eingeschraenktes_token: true` an einer Route ohne Ziel mit `schluessel: true` | `eingeschraenktes Token ohne Ziel mit Schluessel` |
| 38 | `einst.leseklasse_ebene` | Fassung 3 (Nachtrag 03.12.2026): `ebene` eines Eintrags in `leseklassen` ist weder `nutzer` noch `gruppe` | `Ebene der Leseklasse unbekannt` |
| 39 | `einst.leseklasse_pseudonym` | Fassung 3: `wer` eines Eintrags mit `ebene: nutzer` ist kein Pseudonym `^ps_[0-9a-f]{32}$` | `Nutzer der Leseklasse ohne Pseudonym` |
| 40 | `einst.oeffentlich_ohne_name` | Fassung 3: `ziel_oeffentlich: true` an einer Cloud-Route oder an einer lokalen Route mit IPv4-Ziel | `oeffentliches Ziel ohne Namen` |
| 41 | `einst.verbinden_git_host` | Fassung 2 (Nachtrag 08.12.2026): ein Ziel mit `verbinden` hat Port 22, 2222, 7999 oder 29418, einen Host der Liste der Git-Hosts oder eine Unterdomäne davon, oder einen Namen mit `git` als erstem Teil | `Tunnel zu einem Git-Host` |
| 42 | `einst.pseudonym_form` | Fassung 3 (Nachtrag 16.12.2026): ein Schlüssel von `rollen` oder ein Mitglied in `gruppen` ist kein Pseudonym `^ps_[0-9a-f]{32}$` | `Pseudonym hat falsche Form` |
| 43 | `einst.rolle_unbekannt` | Fassung 3: eine Rolle in `rollen` ist ein Text, aber nicht `admin` oder `einsicht` | `Rolle unbekannt` |
| 44 | `einst.admin_fehlt` | Fassung 3: `rollen` hat Einträge, aber keine Person mit der Rolle `admin` | `kein Admin in den Rollen` |
| 45 | `einst.mitglied_doppelt` | Fassung 3: ein Pseudonym steht in `gruppen` mehr als einmal (in zwei Gruppen oder zweimal in einer) | `Mitglied mehrfach in den Gruppen` |
| 46 | `einst.vorbelegung_unbekannt` | Fassung 3 (Nachtrag 17.12.2026): `schreiben.vorbelegung_mensch` ist ein Text, aber weder `auto` noch `keine` | `Vorbelegung unbekannt` |
| 47 | `einst.ordner_form` | Fassung 3 (Nachtrag 17.12.2026): `ordner` einer Regel in `schreiben.regeln` oder eines Eintrags in `orte` bricht die Form eines Ordners | `Ordner hat falsche Form` |
| 48 | `einst.datum_form` | Fassung 2 (Nachtrag 18.12.2026): `review_by` eines Servers in `mcp` ist ein Text, aber kein Kalendertag `JJJJ-MM-TT` ab dem Jahr 1970 | `Datum hat falsche Form` |
| 49 | `einst.strenge_route` | Fassung 3 (Nachtrag 18.12.2026): eine Route, deren Klasse in `strenge_klassen` steht, ist eine Cloud-Route, oder ihr Ziel ist der Arbeitsplatz selbst (127.0.0.0/8, `localhost`) | `strenge Klasse auf Cloud oder Arbeitsplatz` |

Die Stufen 8, 9, 10 und 12 gelten in Fassung 3 auch für `leseklassen` (Abschnitt „Fassung 3“); die Stufen 3, 5, 6, 8, 9 und 10 gelten
auch für `rollen` und `gruppen`; die Stufen 3, 5, 6, 8, 9, 10 und 12 gelten auch für `schreiben` und `orte` (Nachtrag 17.12.2026); die
Stufen 3, 5, 6, 8, 9, 14 und 32 gelten auch für `llm_sortierung` (Nachtrag 18.12.2026); die Stufen 3, 6, 8, 9, 10 und 12 gelten auch für
`strenge_klassen` (Nachtrag 18.12.2026).

Dazu kommt ein Code, den nur das Programm „Lauf starten“ meldet, weil er den Dateizugriff betrifft:
`lauf.einst_unlesbar` (Datei fehlt oder ist nicht lesbar). Siehe Vertrag 1, Abschnitt „Aufruf“.

## Schnittstelle der Prüfstelle

Eine Bibliothek (künftig Crate `einstellungen` unter `rust/crates/einstellungen`) liest und prüft die Datei. Dieser
Vertrag beschreibt nur die Schnittstelle; gebaut wird sie in einer späteren Fassung.

- `lesen(bytes) -> Result<Einstellungen, Fehler>`: führt die Stufen 1 bis 34, 37 und 41 aus (mit dem Block `effort` 1 bis 37 und 41,
  mit Fassung 3 1 bis 49). alt: „1 bis 47“, davor „1 bis 45“, davor „1 bis 41“; davor ohne Stufe 41. Eine Leserin, die nur Fassung 1 kennt, führt die Stufen 1 bis 17 aus und meldet für `fassung: 2` den Code
  `einst.fassung_unbekannt`; eine Leserin bis Fassung 2 meldet ihn für `fassung: 3`.
- `Fehler::code() -> &'static str` gibt den Code aus der Tabelle; `Fehler::grund() -> &'static str` den festen
  Grund aus der Tabelle (ASCII, ohne Pfad und ohne Inhalt der Datei).
- `Einstellungen` gibt Routen (Schlüssel, Art, Position der Klasse, Ziel als Schema, Host, Port und Pfad, Modell, Netzziele mit Zugriffsart, Schlüsselbindung und Pfaden),
  Kunden, Vorgabeklasse und Freigaben getypt heraus. Bei Fassung 1 sind die Netzziele leer; Ziel und Modell fehlen.

Aufrufer: der Kern-Dienst (vor dem Start einer Sitzung), das Programm „Lauf starten“, die Wissenssuche und das Tor.

## Verschachtelungstiefe (Nachtrag 20.11.2026)

Eine Einstellungsdatei mit mehr als 127 Verschachtelungsebenen ist `einst.json_ungueltig` (Stufe 2, Stackschutz, fail
closed; die Grenze ist die von `serde_json` in der Voreinstellung, die höchstens 127 Ebenen liest). Gezählt wird, wie viele Objekte und Listen zugleich offen sind; das Objekt der obersten Ebene ist Ebene 1.
Die tiefste Form einer gültigen Datei hat 7 Ebenen (Objekt, `routen`, Route, `netzziele`, Netzziel, `pfade`,
Pfadeintrag); die Grenze liegt weit darüber. Klammern in Texten zählen nicht. Die Prüfung läuft ohne Rekursion vor dem Lesen des Wertes. Die
Form kennt keinen tief verschachtelten Wert; Fälle an der Grenze stehen darum unter einem unbekannten Schlüssel: Tiefe
127 scheitert erst an Stufe 3 (`einst.schluessel_unbekannt`), Tiefe 128 ist `einst.json_ungueltig`. Fälle:
`json-tiefe-*` (Listen und Objekte, 20000 Ebenen, Stufe 2 vor Stufe 3).

## Prüfbarkeit der Fälle

`pruefen.py` prüft heute: Jede Datei in `faelle/` hat ein Gegenstück in `erwartet/`; Größe und JSON-Lesen (BOM,
doppelter Schlüssel, UTF-8) stimmen mit dem erwarteten Code; das Schema nimmt jeden gültigen Fall an und lehnt jeden
Fall der Stufen 3 bis 9, 11, 16, 18 bis 20, 23 bis 32, 34, 37 bis 40, 42, 43, 46 und 47 ab; das gilt auch für die Fälle der Fassung 3 (alt: „die ausstehenden Fälle“; ohne 46 und 47 vor dem Nachtrag 17.12.2026).
Für `schreiben` und `orte` (Nachtrag 17.12.2026) erst mit dem Bau prüfbar: das Doppel (Stufe 10) und die Klasse in `klassen` (Stufe 12).
Für `leseklassen` erst mit dem Bau prüfbar (das Crate prüft sie, `tests/faelle.rs`): das Doppel (Stufe 10), die Klasse in `klassen` (Stufe 12) und `3.0` gegen `3`. Erst mit dem Bau prüfbar sind die Stufen 44 (ein Admin unter allen Personen) und 45 (ein Pseudonym nur einmal in allen Gruppen) und das Doppel der Stufe 10 bei den Schlüsseln der Gruppen und den Rollen einer Person. Erst mit dem Bau prüfbar sind außerdem: Stufe 33 (Querverweis zwischen `lesen` und `schreiben`) und das Doppel in `werkzeuge_ohne_rueckfrage` (Stufe 10, wie bei den Listen von `mcp`), Stufe 10 für Routen und Kunden (JSON Schema
vergleicht dort ganze Objekte), Stufen 12 bis 15 und 17 (Querverweise), Stufen 21 und 22 (Portwert und Hostregel des
Ziels), Stufe 41 (Git-Host eines Tunnels, Fälle `verbinden-git-…`), IPv4-Teile über 255 (Fall `ziel-form-ipv4-256`), die Reihenfolge der Stufen und `1.0` gegen `1` (JSON Schema
hält beide für gleich).

```sh
python3 -I rust/spec/einstellungen/bau-faelle.py            # Fälle neu erzeugen
<python mit jsonschema> -I rust/spec/einstellungen/pruefen.py  # Exit 0 bei 0 Fehlern; ohne jsonschema Exit 2 (bewusst ohne Schema: --ohne-schema)
```

## Entschieden

- Die Vorgabestufe wendet das Tor an (`darf`); die Suche reicht die rohe Klasse oder `null` durch (Vorschlag,
  Zusage, 20.11.2026).
- Die Option „geteilte Räume“ ist das Feld `geteilte_raeume` der Fassung 3, Vorgabe aus (Entscheid des Orchestrators,
  21.12.2026; Abschnitt „Fassung 3: Feld `geteilte_raeume`“).

## OPEN

1. **Bedeutung der Klasse** ist abgestimmt (höchste erlaubte Klasse, geordnete Liste, Art eigenes Feld).
   Die endgültige Prüfung erfolgt gegen die Tabellenfälle von Vertrag 3 unter `rust/spec/datentor/`.
2. **Kunde der Sitzung gegen Kunde der Einheit.** `darf` nutzt den Kunden der Einheit. Ein Kundenraum je Sitzung (A53)
   folgt später; dieser Vertrag braucht dafür kein Feld.
3. **Ort der Datei: geschlossen (Entscheid des Orchestrators, 03.12.2026).**
   - Die Datei des Nutzers (die Arbeitskopie nach diesem Vertrag) nennt die Startdatei des Dienstes in `lauf.einstellungen`
     (Vertrag `dienst`). Das Programm „Lauf starten“ und die Suche nehmen den Pfad weiter nur aus ihrer eigenen Konfiguration, nie aus
     der Start-Struktur und nie vom Agenten.
   - Die Werte der Admins der Ebene `firma` liegen in genau einer Systemdatei, der Firmenvorgabe. Es gibt keine zweite Datei für die
     Einstellungen der Admins.
   - Unter Linux ist das `/etc/werkbank/vorgabe/firmenvorgabe.json` (`rust/spec/regelebenen/README.md`, Abschnitt 15.12.4).
   - Unter Windows ist das `%ProgramData%\agent-workbench\admin\firmenvorgabe.json` (Paketvertrag, Teil B, Zeile `admin\`), wie unter
     Linux eine Datei mit demselben Namen. Grund: Derselbe Name meint auf beiden Systemen dieselbe Rolle; `einstellungen.json` ist die
     Arbeitskopie der Person.
   - Unter macOS gilt OPEN 26 von `regelebenen`.
   - Daneben liegt die Vorgabe der Routen nach diesem Vertrag in einer eigenen Datei. Gegen sie vergleicht „Lauf starten“ Schritt 4b.
     Sie trägt keine Werte der Admins, und die Firmenvorgabe trägt keine Routen. Es sind also zwei Dateien unter Linux und unter
     Windows (Abschnitt 15.12.4 von `regelebenen`, „Zwei Dateien, nicht eine“):
     - unter Linux `/etc/werkbank/vorgabe.json` (root, `0644`);
     - unter Windows je Person `%ProgramData%\agent-workbench\lauf\<SID>\vorgabe.json`. Nur die MSI oder ein Werkzeug der
       Administratoren schreibt sie (Paketvertrag, Teil B, Abschnitt „Installation und Orte“, Zeile `lauf\<SID>\`).
   alt: „Das Programm „Lauf starten“ und die Suche nehmen den Pfad aus ihrer eigenen Konfiguration, nie aus der Start-Struktur und nie
   vom Agenten. Der Ort je Betriebssystem steht noch nicht fest.“
4. **Regelebenen, Konsole, Zonen (A26 bis A30, A45, A127)** folgen in einer späteren Fassung mit neuer `fassung`. Die
   Zonen stehen bis dahin im Teilvertrag `rust/spec/datentor/zonen/VERTRAG.md`, die Regelebenen in
   `rust/spec/regelebenen/README.md`; `vorgabestufe` ist schon Feld dieser Fassung (Tabelle der Felder).
5. **Copilot-Ziele.** Entschieden (Nachtrag N1, 25.11.2026): Am Modell-Host stehen nur die gemessenen genauen Pfade;
   jeder andere Pfad endet beim Halter mit `halter.pfad_verboten` und einer Kettenzeile. Offen: ob die CLI im Betrieb
   weitere Pfade braucht; die Leitung entscheidet jede fehlende Regel einzeln anhand der Kette. alt: „`GET /*` und `POST /*`
   bleiben, bis jemand entscheidet“. Für einen anderen Plan ist der Plan im Namen nicht gemessen. Für den ersten echten
   Start gilt das Erststart-Profil (`erststart.json`, Entscheid der Leitung, 25.11.2026): nur `GET /models` und
   `POST /chat/completions`, ohne festes Modell an der Route (Entscheid des Orchestrators, 29.11.2026; alt: Modell `gpt-6-luna`).
   Offen: welche der fünf übrigen Pfade nach der Messung ihrer Antwortform
   freigeschaltet werden; das entscheidet die Leitung je Pfad. Entschieden (Leitung, 25.11.2026): Das Paket setzt
   `erststart.json` ein (Abschnitt „Erststart-Profil“). alt: „Offen ist auch, wer `erststart.json` beim ersten Start statt
   `vorfuehrung.json` einsetzt (Paket oder Läufer); dieser Vertrag legt nur die Datei fest.“
6. **Weitere Ziele einer lokalen Route.** Fassung 2 erlaubt einer lokalen Route nur ihr Ziel. Braucht die Organisation
   mehr (etwa einen Paketspiegel), folgt das mit einer neuen Fassung.
7. **Firmennetz-Host: entschieden (Entscheid des Orchestrators E2, 03.12.2026).** Der Modellweg verbindet ein Ziel mit Namen nur,
   wenn jede Adresse der Auflösung Loopback oder privat ist, und prüft jede Auflösung neu; der Admin-Schalter `ziel_oeffentlich`
   (Fassung 3) erlaubt eine öffentliche Adresse (Hostregel, Punkt „Name im Firmennetz“). alt: „Vorschlag: Der Modellweg verbindet nur,
   wenn der Name auf eine private Adresse auflöst. Das entscheidet die Organisation (Art der Erreichbarkeit).“
8. **Schlüssel des Modell-Gateways.** Ein Modell-Gateway verlangt oft je Rechner einen virtuellen Schlüssel
   (`Authorization: Bearer`). Fassung 2 hat bewusst kein Feld dafür: Der Schlüssel steht nie in dieser Datei und nie im
   Einschluss. Der Modellweg liest ihn aus einer Datei 0600 außerhalb; den Pfad nimmt das Startprogramm aus seiner
   eigenen Konfiguration (Vertrag 1, `rust/spec/modellweg/`).
9. **Zugriffsart ohne Angabe: entschieden.** `zugriff` ist Pflicht (A141, fail closed; Projektentscheid, 20.11.2026).
   Die frühere Vorgabe `verbinden` entfällt.
10. **Neuere Versionen der Harnesses: entschieden (Entscheid des Orchestrators E6, 03.12.2026).** Das Paket legt die Versionen fest,
    und der Bau misst die Optionen mit diesen Versionen neu (Abschnitt „Block `effort`“, Werte je Harness). Offen bleibt nur die
    Messung selbst. alt: „Ob die älteren Versionen dieselben Optionen kennen, ist nicht gemessen. Empfehlung: das Paket legt die
    Versionen fest, und der Bau misst die Optionen dort neu.“
11. **Lader der Ebenen und Block `effort`: entschieden (Entscheid des Orchestrators E4, 03.12.2026).** Der Lader von `regelebenen`
    schreibt den Block; der Dienst liest nur `lauf.einstellungen`. Gebaut am 03.12.2026: `einstellungsdatei::schreiben` im Crate
    `regelebenen` (`rust/spec/regelebenen/README.md`, Abschnitt 15.14), eine reine Funktion. Der Aufruf im Dienst folgt. alt: „Wer den Wert aus `regelebenen` in diese Datei schreibt, legt der
    Bau des Laders fest. Empfehlung: der Lader, mit demselben Lesen wie heute; der Dienst liest weiter nur `lauf.einstellungen`.“
12. **Optionen des Pilots (Nachtrag 27.11.2026, Entscheid des Orchestrators).** Der Katalog von `regelebenen` (Abschnitt 15.1.1) nennt
    sechs Optionen mit Vorgabe „aus“. In diese Datei wirken heute nur zwei, beide hergeleitet: `optionen.copilot_ohne_rueckfrage` auf
    `harness.copilot.werkzeuge_ohne_rueckfrage` und `optionen.copilot_telemetrie` auf die Einträge mit einem Host
    der Telemetrie in `routen[].netzziele` (Liste unten). Für die übrigen vier hat Vertrag 2 kein Feld; es folgt mit dem
    Bau (`regelebenen` OPEN 17, 18, 20 und 21). Entschieden (Entscheid des Orchestrators E4, 03.12.2026): wie OPEN 11, der Lader von
    `regelebenen` schreibt die Optionen. Gebaut am 03.12.2026 für die zwei Optionen mit Feld (Abschnitt 15.14 dort): „aus“ schreibt die
    leere Liste und lässt jedes Ziel mit einem Host der Telemetrie weg, „an“ lässt die Werte der Datei gelten. Die übrigen vier bleiben
    draußen. alt: „Empfehlung: dieselbe Lösung wie OPEN 11.“
    **Hosts der Telemetrie: geschlossene Liste (Entscheid des Orchestrators, 03.12.2026).** `optionen.copilot_telemetrie` wirkt auf
    jedes Ziel von Copilot, das Telemetrie empfängt, nicht nur auf das des Plans individual. Grund: Firmenprodukt; die Vorgabe ist so
    sicher wie möglich, Telemetrie gibt es nur auf ein ausdrückliches „an“. Die Liste ist geschlossen und hat genau zwei Hosts:

    | Host | Herkunft |
    |---|---|
    | `telemetry.individual.githubcopilot.com` | gemessen mit dem Plan individual |
    | `telemetry.business.githubcopilot.com` | aus dem Betrieb mit dem Plan Business gemeldet, nicht selbst gemessen (Abschnitt „Plan Business“) |

    Bei „aus“ fehlt jedes Ziel mit einem dieser Hosts, in jeder Route. Der Vergleich ist byte-genau, ohne Unterdomänen-Form. Ein
    weiterer Host kommt nur über eine Änderung dieser Liste in den Vertrag; einen Host, der hier fehlt, erkennt der Lader nicht als
    Telemetrie. Die Liste wird mit jeder Messung eines Plans geprüft (OPEN 14). alt: „`optionen.copilot_telemetrie` auf den Eintrag
    mit Host `telemetry.individual.githubcopilot.com` in `routen[].netzziele`“ und „lässt jedes Ziel mit dem Host der Telemetrie weg“;
    der Bau vom 03.12.2026 ließ `telemetry.business.githubcopilot.com` stehen.
13. **Feld `leseklassen`: entschieden (Entscheid des Orchestrators E3, 03.12.2026), Fassung 3 (Abschnitt „Fassung 3“).** Abweichend vom
    Vorschlag: höchstens 1024 statt 4096 Einträge (Grenze der Datei), und die zwei neuen Codes heißen `einst.leseklasse_ebene` (38) und
    `einst.leseklasse_pseudonym` (39). Der Vorschlag bleibt als Herkunft stehen:
    alt: **Feld `leseklassen` (Nachtrag 27.11.2026, Projektentscheid, 27.11.2026).** Die Admins setzen die Leseklasse je Person oder Gruppe
    als Einstellung im Lauf (`rust/spec/regelebenen/README.md`, Abschnitt 15.11). Diese Datei hat das Feld noch nicht. Vorschlag für
    eine neue Fassung: ein optionales Feld `leseklassen` in der Form von `rust/spec/datentor/person/VERTRAG.md`, Abschnitt 3, mit
    höchstens 4096 Einträgen. Bei `ebene: nutzer` steht in `wer` das Pseudonym, nie ein Konto; die Zuordnung macht der Dienst vorher.
    Ladefehler in den vorhandenen Stufen: `einst.schluessel_unbekannt` (3, unbekanntes Feld eines Eintrags), `einst.schluessel_fehlt`
    (5), `einst.typ_falsch` (6, auch `null`), `einst.anzahl` (8, mehr als 4096), `einst.kennung_form` (9, `wer` einer Gruppe),
    `einst.kennung_doppelt` (10, dasselbe Paar aus `ebene` und `wer`) und `einst.klasse_unbekannt` (12, byte-genau). Neu wären ein
    Code für eine Ebene außer `nutzer` und `gruppe` und einer für ein `wer` ohne Pseudonymform. Fehlt das Feld, liest niemand
    (datentor P2). Fälle folgen mit der Fassung, wie beim Block `effort` bis zu seinem Bau in `faelle-ausstehend/`.
14. **Plan Business und eingeschränktes Token (Nachtrag Business, 26.11.2026).** Offen: welche Hosts und Pfade die CLI mit dem Plan
    Business wirklich ruft; die Ziele `api.business.githubcopilot.com` und `exp.business.githubcopilot.com` sind hergeleitet, nicht
    gemessen. Offen auch: wie ein Admin das eingeschränkte Token `anmeldung.<route>.eingeschraenkt` in die Ablage des Halters bringt
    (Anmelde- oder Halter-Vertrag) und wie ein Admin den Schalter im Betrieb setzt; heute liest `postinst` ihn aus dem Erststart-Profil
    des Pakets, und das Profil setzt ihn nicht.
15. **Felder der Admins außerhalb der Routentabelle (Nachtrag, 26.11.2026).** Schritt 4b vergleicht heute nur die Routentabelle mit
    der Vorgabe der Firma (Abschnitt „Vorgabe der Firma für die Netzziele“). Der Block `effort` (OPEN 11) und das Feld `leseklassen`
    (OPEN 13) sind Werte der Admins. Sie stehen in der Datei des Nutzers und werden nicht verglichen. Das Crate liest den Block
    `effort` seit dem 27.11.2026; Schritt 4b vergleicht ihn trotzdem nicht mit der Vorgabe. Das Feld `leseklassen` liest das Crate
    seit dem Bau von Fassung 3 (alt: „heute nicht“).
    Vorschlag: Sobald es sie liest, gilt für sie dieselbe Regel wie für die Routentabelle, also nur streichen oder verengen, nie
    erweitern.
    Entschieden (Entscheid des Orchestrators E5, 03.12.2026): so, mit dem Vergleich in Schritt 4b (Abschnitt „Vorgabe der Firma für die
    Netzziele“, Punkt „Werte der Admins“) und dem Code `lauf.vorgabe_admin_erweitert`.
16. **Geschlossen (Entscheid des Orchestrators, 03.12.2026): Code der Ablehnung am Modellweg.** Die Regel E2 setzt der Modellweg in
    Schritt 6 der Betriebsart 1 durch. Eine Adresse außerhalb des Firmennetzes beendet den Start mit Exit 69 `mw.ziel_oeffentlich`
    („Ziel ausserhalb des Firmennetzes“), vor dem Socket und ohne Verbindung. Eine Kettenzeile gibt es nicht, weil der Start vor der
    Bereitschaft endet; fest ist die stderr-Zeile wie bei `mw.ziel_unaufloesbar`. Den Schalter `ziel_oeffentlich` nimmt der
    Modellweg als `--ziel-oeffentlich`; „Lauf starten“ reicht ihn noch nicht weiter (Vertrag 8, OPEN 45). Fälle und Tests: Vertrag
    8, Abschnitt 16. alt: „Die Regel E2 (Name nur auf Loopback oder private Adressen, jede Auflösung neu, Schalter
    `ziel_oeffentlich`) setzt der Modellweg durch. Den Code, die Protokollzeile und die Fälle legt Vertrag 8
    (`rust/spec/modellweg/`) fest; bis dahin hat dieser Vertrag nur die Regel.“
17. **Lader und Vorgabe der Firma: entschieden (Entscheid des Orchestrators, 03.12.2026).** `vorgabe.json` schreibt nur root
    (`postinst`, `werkbank-gateway setzen … [--oeffentlich]`); der Lader und der Schreibhelfer nie. Der Vergleich nach E5 geht gegen die
    Quelle je Wert, falsche Rechte enden fail closed ohne Rückfall (Abschnitt „Vorgabe der Firma für die Netzziele“, Punkt „Werte der
    Admins“). Die Ebene `firma` von `regelebenen` liegt nach Empfehlung in der Datei der Firmenvorgabe (Schreibhelfer, `werkbank-vorgabe`,
    `0644`); den Eintrag machen `regelebenen` (OPEN 1) und der Paketvertrag. Offen bleiben dort: die Option `--oeffentlich` (Paket), die
    Fälle von Schritt 4b zu `lauf.vorgabe_admin_erweitert` (Vertrag 1 und Crate `lauf`) und der Vergleich im Dienst vor dem Anwenden von
    `leseklassen` (Vertrag `dienst`). alt: „Nach E4 und E5 schreibt der Lader von `regelebenen` die Werte der Admins in die Vorgabe der
    Firma (root, 0644) und gleich in die Arbeitskopie. Mit welchen Rechten er das tut, legen `regelebenen` und der Paketvertrag fest.“
18. **Grenze der Leseklassen im Teilvertrag `datentor person`: erledigt (03.12.2026).** Abschnitt 3 dort nennt 4096 jetzt als Grenze
    des Tors und verweist auf die Grenze von 1024 dieser Datei. alt: „Abschnitt 3 und 10 nennen 4096 Einträge als „die Grenze des
    Feldes in den Einstellungen“ … der Satz dort braucht eine Berichtigung durch den Eigentümer des Teilvertrags.“
19. **Hebt der Lader eine Datei der Fassung 2 auf Fassung 3? Geschlossen: nein (Entscheid des Orchestrators, 04.12.2026).** Eine Datei
    der Fassung 2 bleibt Fassung 2, und `leseklassen` und `herabstufen` bleiben dort aus. Das Erststart-Profil bleibt bis zum Pilot
    Fassung 2 (Entscheid des Orchestrators, 04.12.2026). Grund: Fassung 3 kommt nur über eine Datei, die ein Admin oder die Firmenvorgabe
    setzt; ein Profil der Fassung 3 hätte die Person über den Lader nicht mehr ändern können, solange er nur Fassung 2 schrieb. Neu
    entschieden wird, sobald der Lader Fassung 3 schreibt; das tut er seit dem Bau des Felds `herabstufen` (`rust/spec/regelebenen/README.md`,
    Abschnitt 15.14). alt: „Das Paket liefert das Erststart-Profil als Fassung 3, sobald Fassung 3 gebaut ist.“ Grund für das Nicht-Heben: Ein Lader, der Dateien still umschreibt, ändert Regeln ohne Zutun der IT oder der
    Person; aus ist die sichere Seite. Ein ausdrückliches Werkzeug zum Heben kann später kommen, wenn ein Bestand an Dateien der
    Fassung 2 es braucht; dann mit einem neuen OPEN. alt: „Die Felder `leseklassen` und `herabstufen` gibt es nur in Fassung 3. Die Vorführdatei und das Erststart-Profil sind Fassung 2. Heute schreibt der Lader beide Felder nur in eine Datei der Fassung 3; sonst liest niemand, und Herabstufen bleibt aus (fail closed). Ein Heben wäre eine Änderung, die die Person nicht geschrieben hat, und berührt Punkt 2a des Nachtrags „Arbeitskopie nach E4“ im Vertrag `dienst` (Fassung 1 bleibt unverändert). Empfehlung: kein Heben durch den Lader; das Paket liefert das Erststart-Profil als Fassung 3, sobald Fassung 3 gebaut ist. Entscheid beim Orchestrator.“
20. **Tunnel zu Git-Hosts (Nachtrag 08.12.2026, G3).** Stufe 41 sperrt eine feste Liste von Git-Hosts, jeden Namen mit `git` als erstem
    Teil und die Ports 22, 2222, 7999 und 29418. Ein selbst betriebener Git-Server unter einem anderen Namen, ein Name, der per DNS auf einen Git-Host
    zeigt, und die Hosts der Zielrepos des Export-Tors bleiben per `verbinden` erreichbar. Grund für den Aufschub: Die Grenze ist die
    Netzgrenze (E5); eine Liste von Namen bleibt Bequemlichkeit. Empfehlung: `verbinden` nur mit einer Erlaubnisliste des Admins oder
    gar nicht neben Kundendaten; Entscheidung beim Vertragsinhaber.
21. **Schalter `protokoll_pfad_voll` in „Lauf starten“ (Nachtrag 10.12.2026; Vertrag 8 OPEN 26).** Dieser Vertrag legt Feld, Form und
    Regel fest (Abschnitt „Fassung 3“). Offen in Vertrag 1 (`rust/spec/start/README.md`) sind zwei Teile: „Lauf starten“ vergleicht
    den Schalter in Schritt 4b mit `vorgabe.json` (`true` nur, wo die Vorgabe an derselben Route `true` sagt; fehlt er dort, gilt
    `false`; sonst `lauf.vorgabe_admin_erweitert`), und es reicht `true` als `--protokoll-pfad-voll` an den Modellweg weiter. Beides
    ist nicht gebaut. Bis dahin reicht „Lauf starten“ die Option nie weiter, und der Modellweg schreibt den begrenzten Pfad (fail
    closed). Offen im Paketvertrag: eine Option von `werkbank-gateway`, die den Schalter in `vorgabe.json` setzt.
22. **Felder `rollen` und `gruppen` (Nachtrag 16.12.2026).** Form, Stufen 42 bis 45 und die Lesezugriffe stehen hier und im Crate. Offen
    sind drei Punkte. (a) **Schreiber:** Der Lader von `regelebenen` schreibt die Felder noch nicht; er muss sie aus dem Stand ableiten
    (Admins der Firmenvorgabe, Einsichtsrechte, Gruppen) und nur in eine Datei der Fassung 3 schreiben. Bis dahin sind beide Felder leer,
    und der Dienst bleibt ohne Admin und ohne Gruppe aus dieser Datei (fail closed). (b) **Herkunft (Bedingung, nicht Empfehlung):** Der Leser
    muss die Datei lesen, die der Lader als Systemdatei schreibt, nie die Arbeitskopie eines Nutzers, und vor dem Auswerten die Herkunft
    prüfen (Eigner root oder Dienstkonto, kein Schreibrecht des Nutzers). Bis diese Prüfung steht, wertet kein Leser die Felder aus.
    Die Prüfung und ihre Gegenprobe stehen im Vertrag des jeweiligen Lesers, nicht in diesem Vertrag. Die Felder sind nur eine Spiegelung der
    Firmenvorgabe, nie eine zweite Quelle; bei einem Unterschied gilt die Firmenvorgabe. (c) **Größe:** Die Grenze von 65536 Byte (Stufe 1) lässt höchstens etwa
    1600 Mitglieder in `gruppen` oder 1300 Personen in `rollen` zu. Reicht das nicht, hebt ein späterer Nachtrag die Grenze für Fassung 3
    an. Empfehlung: erst heben, wenn eine Firma mit mehr als 1000 Personen die Felder nutzt; bis dahin keine Änderung.
    Entschieden (16.12.2026): Die Felder bleiben in dieser Datei und sind für den Dienst (Art `kern`) bestimmt.
    `braind` liest die Firmenvorgabe selbst und bildet seine Pseudonyme mit der Art `brain_mensch`; es liest `rollen` und `gruppen`
    dieser Datei nicht. alt: „braind liest genau diese Datei“.
23. **Block `schreiben` und Liste `orte` (Nachtrag 17.12.2026).** Form, Stufen 46 und 47, Crate und Leser `braind` sind gebaut. Offen:
    (a) **Schreiber:** Der Lader von `regelebenen` spiegelt die Felder noch nicht aus der Firmenvorgabe; dort fehlen die Schlüssel im
    Katalog. Bis dahin pflegt der Betreiber sie in der Einstellungsdatei von `braind`, deren Herkunft `braind` prüft. (b) **Kennzeichen:**
    `braind` gibt dem Schreibtor noch keine Kennzeichen (`lage.kennzeichen` ist leer, Vertrag `schreibtor` Offen 3); eine Regel mit
    `kennzeichen` trifft darum in `braind` heute nie, eine Regel ohne `kennzeichen` wirkt. (c) **Der Such-Prozess** (`rangkern sitzung`,
    Aufrufer `brain`) liest die Felder noch nicht; er hat heute keinen Schreibweg (Vertrag `schreibtor`, Abschnitt 10).

**Nachtrag 16.12.2026 (A162): Ansicht je Person.** Die Wahl von Fenster, Browser oder beiden steht nicht in der Einstellungsdatei. Sie ist ein Feld der Admin-Datei
(Vertrag `regelebenen`, Abschnitt 15.21); der Lader dieses Crates liest und schreibt sie nicht, und die Person setzt sie nie.


<!-- vom Bauvorgang angefuegt -->
> Hinweis: Dieser Text nennt Werkzeuge, die in diesem Klon nicht liegen: `brain` `pi`.
> Sie gehoeren zum Setup der Maschine, aus der dieser Baum stammt; hier fehlen
> sie mit Absicht. Wer sie braucht, schreibt sich seine eigenen.
> *Named here, not shipped here.*
