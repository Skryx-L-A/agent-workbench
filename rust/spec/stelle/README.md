# Vertrag 6: Entscheidungsstelle, dünner Kern des Durchstichs (Fassung 1)

Stand 20.11.2026. Teil des Durchstichs Variante B (Meilensteinplanung, Abschnitt 5.3: „Entscheidungsstelle dünn“).
Anforderungen: A89 bis A93 (MCP-Schreibaufruf), A105 (Freigabe nur für genau diesen Aufruf), A102 (Hashkette), A12 und A104 (kein Personenname, kein Inhalt im Protokoll), A42 und A43 (Start über eine Route mit Klasse).
Grundlage der Freigabe ist der Entwurf zur Freigabe von MCP-Servern (am 18.11.2026 angenommen), Abschnitt 3 (Ops) und Abschnitt 4 (Audit-Zeile). Wo dieser Vertrag davon abweicht, steht es in Abschnitt 11.
Die Nummer 6 ist vorläufig.

Der Vertrag legt Entscheidungen, Rückgaben und Protokollbytes fest, bevor Code entsteht. Gebaut sind der Kern und die Hülle unter Unix (Crate `stelle`, `rust/crates/stelle/src/huelle.rs`); die Hülle unter Windows ist nicht gebaut (Abschnitt 16). alt: „Es gibt noch keinen Rust-Code.“ Die sichtbaren Fälle stehen in `faelle/`, die Fälle der Hülle unter Windows in `faelle-windows/` (Abschnitt 16.9); verdeckte Fälle und der Mutationslauf folgen mit dem Bau.
„(V)“ heißt: in diesem Vertrag festgelegt. Alle Namen, Schlüssel und Zahlen in Fällen sind erfunden.

Die Stelle entscheidet nur. Sie führt nichts aus, öffnet keinen Socket, liest keine Datei und keine Uhr. Ihre Schnittstellen zu Start (Vertrag 1), Einstellungen (Vertrag 2) und Protokollkette (Vertrag 5) sind unten festgelegt.

## 1. Schnitt

Der Kern ist eine Bibliothek ohne Ein- und Ausgabe (künftig Crate `stelle`). Er besteht aus zwei Funktionen:

```rust
pub fn laden(einstellungen: &[u8], laden_ms: i64, pruefer: Box<dyn Nachweispruefer>) -> Result<Zustand, Fehler>;
pub fn entscheide(zustand: &Zustand, ereignis: &Ereignis, jetzt_ms: i64) -> Ergebnis;

pub struct Ereignis { pub aufrufer: Aufrufer, pub vorgang: Vorgang }          // Vorgang trägt die Eingabe, Abschnitt 4
pub struct Ergebnis { pub zustand: Zustand, pub antwort: Antwort, pub zeilen: Vec<Protokollzeile>, pub zeit_ms: i64 }   // zeit_ms: wirksame Zeit, Abschnitt 5
pub enum Aufrufer { Kern, Hub, Mensch, Agent, Takt, Unbekannt }               // Abschnitt 3
pub trait Nachweispruefer { fn pruefe(&self, herausforderung: &[u8], nachweis: &str) -> Result<String, ()>; }   // Abschnitt 6
```

- **Reine Funktion.** Bei gleichem Zustand, gleichem Ereignis und gleicher Zeit liefert `entscheide` immer dasselbe. Sie ändert den übergebenen Zustand nicht, sondern gibt einen neuen zurück. Sie löst bei keiner Eingabe eine Panik aus.
- **Zeit.** Die Zeit kommt als Eingabe: `jetzt_ms` sind Millisekunden seit 1970 (V). Kein Fall hängt von der Uhr oder vom Ausführungstag ab. Jeder Fall legt die Zeit je Schritt fest.
- **Der Zustand wird im Durchstich nicht gesichert (E1, V).** Er lebt im Speicher der Stelle. Er enthält die gestarteten Sitzungen, alle Anfragen mit ihrem Zustand (auch die abgeschlossenen, denn die Einmaligkeit hängt daran), den Zähler der Anfragekennungen, `laden_ms`, die höchste gesehene Zeit, die geladene Vorgabe und den Prüfer. Er enthält nie ein Argument, nur dessen sha256. Die Vorschau steht nur so lange im Zustand, wie die Anfrage `offen` ist (höchstens 65 536 Byte); mit der Entscheidung oder dem Ablauf wird sie gelöscht. Im Protokoll steht sie nie.
  **Ein Neustart der Stelle macht alle Sitzungen und Anfragen ungültig (fail closed):** `mcp.einloesen` ergibt `stelle.anfrage_unbekannt`, `mcp.anfragen` ergibt `stelle.sitzung_unbekannt`, die Sitzung muss neu starten (Fall `neustart-macht-alles-ungueltig`). Damit eine Kennung über Neustarts nie doppelt vorkommt, trägt jede Anfragekennung die Ladezeit (Abschnitt 4, `mcp.anfragen`).
- **Antwort und Zeilen gelten zusammen (E2).** Erst die Zeilen, dann Zustand und Antwort: Die Hülle um den Kern schreibt die Zeilen eines Ereignisses (mit `sync`) in die Kette, bevor sie den neuen Zustand übernimmt und antwortet. Die Regeln der Hülle stehen in Abschnitt 7.6.
- **Transportschicht.** Sie liegt außerhalb des Kerns. Sie misst den Aufrufer (Abschnitt 3), liest die Einstellungsdatei aus ihrer eigenen Konfiguration, liest die Uhr, schreibt Zeilen und Zustand und spricht die Sockets. Der Kern kennt von alledem nichts.
- **Laden.** `laden` prüft die Einstellungsdatei: Vertrag 2 (Stufen 1 bis 17) und den Block `mcp` (Abschnitt 2). Ist sie ungültig, entsteht kein Zustand und die Stelle startet nicht. Sie lehnt dann nicht jede Anfrage ab, sondern läuft gar nicht (A42, fail closed). `laden` schreibt keine Zeile.
  `laden_ms` ist die Ladezeit (Ganzzahl 0 bis 253 402 300 799 999, sonst `stelle.zeit_ungueltig`); `laden` merkt sie im Zustand und setzt die höchste gesehene Zeit auf `laden_ms`. Die Fälle laden mit einem festen `laden_ms` (`laden_ms` im Fall).

## 2. Einstellungen und Zuordnung der Werkzeuge

Die Stelle liest dieselbe Einstellungsdatei wie Start, Suche und Tor (Vertrag 2, A44). Sie hat keine zweite Datei.
Für den MCP-Teil kündigt das Projekt eine **Fassung 2 von Vertrag 2** an (angekündigt, noch nicht geschrieben): Schlüssel `mcp` mit je Server zwei Listen von Werkzeugnamen, `lesen` und `schreiben`. Dieser Vertrag legt die Form auf diese Ankündigung fest. Gilt später etwas anderes, gilt Vertrag 2.

```json
{"fassung": 2, "klassen": ["oeffentlich", "intern", "kundendaten"], "vorgabestufe": "kundendaten",
 "routen": [{"schluessel": "cloud-beispiel", "art": "cloud", "klasse": "intern"},
            {"schluessel": "lokal-beispiel", "art": "lokal", "klasse": "kundendaten"}],
 "kunden": [{"schluessel": "k-beispiel", "erlaubt": ["lokal-beispiel"], "verboten": []}],
 "kundendaten_an_cloud": {"vorgabe": "nie", "freigaben": []},
 "mcp": {"tickets":  {"lesen": ["get"], "schreiben": ["update"], "freigabe": true, "frist_ms": 60000, "einloesefrist_ms": 30000},
         "notizen":  {"lesen": [], "schreiben": ["anlegen"], "freigabe": false},
         "such-mcp": {"lesen": ["brain_suche"], "schreiben": []}}}
```

| Feld in `mcp.<server>` | Form | Bedeutung |
|---|---|---|
| Schlüssel des Servers | Kennung (`^[a-z0-9][a-z0-9._-]{0,63}$`) | nie ein Anzeigename; für den Such-Server (Vertrag such-socket) ist es `such-mcp`; alt: nannte statt des Vertrags den Namen einer Spur |
| `lesen`, `schreiben` | Liste von Werkzeugnamen, Pflicht | Werkzeugname: `^[A-Za-z0-9][A-Za-z0-9._-]{0,127}$`; ohne Doppel; kein Name in beiden Listen |
| `freigabe` | Wahrheitswert, Vorgabe `true` | Option „Freigabe je Schreibaufruf“ für diesen Server (A90, Vorgabe an) |
| `frist_ms` | Ganzzahl 1 bis 86 400 000, Vorgabe 60 000 | längste Frist für die Entscheidung eines Menschen (A90, vom Admin) |
| `einloesefrist_ms` | Ganzzahl 1 bis 86 400 000, Vorgabe 300 000 | Frist zum Einlösen nach der Erteilung. Die Vorgabe ist 5 min; ein Admin darf bis 24 h erhöhen (Befund B15, Entscheidung vom 23.11.2026). Der Schein des Halters bildet die eingestellte Einlösefrist ab; die Form legt der Halter-Vertrag fest (`rust/spec/halter/README.md`, Felder `ausgestellt` und `ablauf`). Stellt die Stelle einen MCP-Schein aus, ist `ausgestellt` der Zeitpunkt der Erteilung und `ablauf` genau `einloesen_bis_ms` der Erteilung, also `ausgestellt` plus `einloesefrist_ms` des Servers. Die Stelle ist die einzige Quelle dieser Frist; der Halter liest die Einstellung nicht. alt: höchstens 300 000, Vorgabe 60 000 (Entscheidung vom 22.11.2026) |

- Die Form ist geschlossen. **Fassung 2 von Vertrag 2 (vereinbart am 20.11., geschrieben mit Beginn von B):** Je Server `freigabe` (Wahrheitswert, Vorgabe `true`), `frist_ms` (Ganzzahl 1 bis 86 400 000) und `einloesefrist_ms` (Ganzzahl 1 bis 86 400 000, Vorgabe 300 000, B15). Es gibt keinen Sammelcode für Fehler im Block `mcp`; sie fallen in die vorhandenen Stufen von Vertrag 2, in der Reihenfolge von Vertrag 2 über die ganze Datei:
  `einst.schluessel_unbekannt` (ein Schlüssel außerhalb der Form, auch `mcp` in einer Datei der Fassung 1), `einst.schluessel_fehlt` (`lesen` oder `schreiben` fehlt), `einst.typ_falsch` (falscher Typ, auch eine Frist, die keine Ganzzahl ist), `einst.anzahl` (mehr als 64 Server oder mehr als 256 Werkzeuge in einer Liste; die Grenzen sind ein Vorschlag dieses Vertrags), `einst.kennung_form` (Server oder Werkzeug verletzt die Form), `einst.kennung_doppelt` (ein Name doppelt in einer Liste),
  dazu zwei neue Codes nach den bisherigen Stufen: `einst.frist_bereich` (`frist_ms` außerhalb von 1 bis 86 400 000 oder `einloesefrist_ms` außerhalb von 1 bis 86 400 000) und `einst.mcp_doppelt` (ein Werkzeug in `lesen` und `schreiben` zugleich). Die festen Gründe der beiden neuen Codes (`Frist ausserhalb des Bereichs`, `Werkzeug in lesen und schreiben`) sind ein Vorschlag. Ohne `mcp` gilt jeder Server als unbekannt (Abschnitt 4). Je ein Fall zeigt `einst.mcp_doppelt`, `einst.frist_bereich`, `einst.schluessel_unbekannt`, `einst.typ_falsch` und `einst.anzahl`.
- **Ein Werkzeug ohne Zuordnung gilt als schreibend (A89, V).** Als lesend gilt nur ein Name in `lesen`. Das ist die einzige Regel; sie steht nirgends in der Transportschicht.
- Die Stelle ordnet zu, nicht der Hub. Ein Hub, der „lesend“ behauptet, entscheidet nichts. Der Hub darf dieselbe Zuordnung lesen, um zu wissen, ob er eine Vorschau bauen muss; verbindlich ist die Antwort der Stelle.
- Der Server `such-mcp` mit Werkzeug `brain_suche` steht in `lesen` (Projektentscheid, 20.11.2026). Er geht im Betrieb direkt an den Socket der Sitzung und nicht durch den Hub; der Fall `lesendes-werkzeug-frei` zeigt nur, dass er als lesend gilt und keine Anfrage entsteht.

## 3. Aufrufer

**Wer etwas aufruft, sagt die Transportschicht, nie ein Feld der Anfrage (V).** Sie misst ihn an der Verbindung (Kennung am Unix-Socket, Client am Named Pipe; Plattformschicht, Plan Abschnitt 4) und übergibt ihn dem Kern als `Aufrufer`.
Eine Eingabe mit einem Feld, das die Tabelle in Abschnitt 4 nicht nennt (etwa `aufrufer`), ist nicht geschlossen und wird abgelehnt (Abschnitt 4, Stufe 3; Fall `anfragen-gruende`).

| Art | Wer das ist | darf |
|---|---|---|
| `kern` | der Kern-Dienst der Sitzungen | `sitzung.starten` |
| `hub` | der MCP-Hub der Sitzung (eigener Prozess außerhalb des Einschlusses) | `mcp.anfragen`, `mcp.einloesen`, `mcp.stand` |
| `mensch` | die Brücke der Oberfläche (Kern-Dienst im Browserweg, außerhalb des Einschlusses) für den angemeldeten Menschen | `mcp.entscheiden`, `mcp.offene`, `entwurf.abnehmen` (Abschnitt 17) |
| `agent` | jeder Prozess im Einschluss eines Laufs, auch ein Worker | nichts |
| `takt` | der Taktgeber der Stelle selbst | `ablauf.pruefen` |
| `unbekannt` | Messung gescheitert oder nicht zuzuordnen | nichts |

- **Jeder Vorgang hat genau eine erlaubte Art (V).** Der Hub kann nie entscheiden, ein Mensch kann nicht einlösen, ein Agent oder Worker kann nie freigeben (A92). Eine Art ist nie eine Obermenge einer anderen.
- Die Art `mensch` allein genügt nicht für eine Freigabe. Dazu kommt der Nachweis mit Signatur (Abschnitt 6). Es sind zwei getrennte Sperren: Gelingt es einem Agenten, als `mensch` zu erscheinen, fehlt ihm der Schlüssel für den Nachweis (Abschnitt 6).
- **Der Aufrufer steht im Protokoll als feste Art** (`vorgang.abgelehnt`, Abschnitt 7), nie als Name.
- Wie die Plattformschicht die Arten misst, gehört nicht in diesen Vertrag (Grundsatz 8: Die Messung liefert sie als getypten Wert, die Entscheidung trifft die Stelle).

## 4. Vorgänge

Es gibt sieben Vorgänge in zwei Gruppen des Durchstichs: (a) Sitzung starten, (b) Freigabe je MCP-Schreibaufruf mit Anfragen, Offene lesen, Stand fragen, Entscheiden, Einlösen und Ablauf.

| Vorgang | Aufrufer | Eingabe (geschlossen) | Antwort bei Erfolg |
|---|---|---|---|
| `sitzung.starten` | `kern` | `{"start": <Bytes der Startdatei>}`, dazu `orchestrator` und `zusage` nach Abschnitt 15.2; im Fall als `{"text": …}` oder `{"b64": …}` | `{"ok":true,"ergebnis":"gestartet","sitzung":…,"route":…,"route_art":"cloud"\|"lokal"}` |
| `mcp.anfragen` | `hub` | `server`, `werkzeug`, `argumente`, `vorschau`, `frist_ms`, `sitzung`, `person` | lesend: `{"ok":true,"ergebnis":"lesend"}`; Option aus: `{"ok":true,"ergebnis":"ohne_freigabe","anfrage":…,"digest":…}`; sonst `{"ok":true,"ergebnis":"offen","anfrage":…,"digest":…,"frist_bis_ms":…,"vorschau_sha256":…}` |
| `mcp.entscheiden` | `mensch` | `anfrage`, `entscheidung` (`erteilen` oder `ablehnen`), `nachweis` | erteilt: `{"ok":true,"ergebnis":"erteilt","anfrage":…,"einloesen_bis_ms":…}`; abgelehnt: `{"ok":true,"ergebnis":"abgelehnt","anfrage":…}` |
| `mcp.einloesen` | `hub` | `anfrage`, `server`, `werkzeug`, `argumente` | `{"ok":true,"ergebnis":"eingeloest","anfrage":…,"digest":…}`, mit Schein-Schlüssel und Sitzung dazu `"schein":{"daten":…,"signatur":…}` (Abschnitt 20) |
| `mcp.offene` | `mensch` | `{}` | `{"ok":true,"ergebnis":"offene","offene":[{"anfrage":…,"server":…,"werkzeug":…,"vorschau":…,"vorschau_sha256":…,"digest":…,"frist_bis_ms":…}]}`, nach Kennung (der Zahl n) sortiert; lesend, keine Zeile im Protokoll |
| `mcp.stand` | `hub` | `anfrage` | `{"ok":true,"ergebnis":"stand","anfrage":…,"zustand":"offen"\|"erteilt"\|"abgelehnt"\|"abgelaufen"\|"eingeloest","frist_bis_ms":…}`; `frist_bis_ms` ist das Ende der laufenden Frist, in den Endzuständen `null`; lesend |
| `ablauf.pruefen` | `takt` | `{}` | `{"ok":true,"ergebnis":"geprueft","abgelaufen":<Zahl>}` |

Jede Ablehnung hat die Form `{"ok":false,"code":"<code>","grund":"<fester ASCII-Text>"}`. Die Codes stehen in Abschnitt 8.

### Prüfreihenfolge

Jeder Vorgang durchläuft dieselben Stufen in fester Reihenfolge. Die erste verletzte Stufe nennt den Code.

| Stufe | Prüfung | Code |
|---|---|---|
| 0 | `jetzt_ms` ist eine Ganzzahl von 0 bis 253 402 300 799 999 | `stelle.zeit_ungueltig` (**keine** Zeile, keine Änderung; die einzige Ablehnung ohne Zeile) |
| 1 | Fristen abarbeiten (Abschnitt 5); das ist keine Ablehnung und läuft bei jedem Ereignis | – |
| 2 | Der Aufrufer ist die erlaubte Art des Vorgangs (Abschnitt 3) | `stelle.aufrufer_nicht_erlaubt` |
| 3 | Die Eingabe hat genau die Felder der Tabelle, jedes mit Typ und Form | `stelle.eingabe_ungueltig` |
| 4 | die Stufen des Vorgangs, unten | siehe unten |

Stufe 3 im Einzelnen (V): `server` und `sitzung` sind Kennungen (Nachtrag 17.12.2026: `sitzung` ist bei `brain_mensch` auch `null`, Abschnitt 14.1, Punkt 3b; nur dort, und `mcp.offene` nennt solche Anfragen mit `sitzung` `null`, Abschnitt 14.3); `werkzeug` ein Werkzeugname; `argumente` ein JSON-Objekt, nach RFC 8785 höchstens 1 048 576 Byte; `vorschau` Text mit höchstens 65 536 Byte (UTF-8) oder `null`;
`frist_ms` Ganzzahl 1 bis 86 400 000; `person` ein Pseudonym `^ps_[0-9a-f]{32}$`; `anfrage` `^mf-[0-9]{1,15}-[1-9][0-9]{0,9}$`; `nachweis` Text mit 1 bis 4096 Zeichen. Eine Zahl wie `1.0` ist keine Ganzzahl.

**`sitzung.starten`, Stufe 4.** Die Stelle prüft die Startdatei mit derselben Bibliothek wie Kern-Dienst und Startprogramm (`start::pruefen`, Vertrag 1, Stufen 1 bis 14) und gibt deren Code unverändert zurück (Projektentscheid, 20.11.2026). Sie hat keine zweite Prüfregel.
Sie bekommt die **Startdatei** mit `sitzung`, die der Kern-Dienst vergeben hat, nicht die Startanfrage. Danach gilt als letzte Stufe: Die Kennung `sitzung` steht noch nicht im Zustand, sonst `stelle.sitzung_vergeben`.
Bei Erfolg steht die Sitzung (Route, Kunde, Harness) im Zustand. Es gibt in Fassung 1 kein Sitzungsende; eine Kennung bleibt belegt.
**Stufe 16a an der Stelle** (Entscheid des Orchestrators, 05.12.2026: Hausregel sichere Vorgabe plus Admin-Schalter; eine Lockerung des Admins über `modellklassen` muss auch an der Stelle wirken). Die Stelle prüft Stufe 16a mit `start::pruefen_mit` und den wirksamen Einträgen der Ebene `firma`, die ihre Hülle selbst aus der Firmenvorgabe liest (Abschnitt 14.1, Punkt 2a). Regeln:
- **Woher.** Die Einträge kommen nur aus der Firmenvorgabe, gelesen mit demselben Leser und derselben Prüfung wie im Kern-Dienst und in „Lauf starten“ (`vorgabe_leser::pruefen`: H3 mit dem Helfernutzer als Eigentümer und allen Elternordnern bis `/`, H4 für Form und Größe; Vertrag `regelebenen`, Abschnitt 15.12.3 und 15.12.4). Die Liste ist `regelebenen::modellklassen::wirksam(stand, None)`, also die Ebene `firma` allein (`stelle::modellklassen::der_firma`). Die Eingabe eines Vorgangs trägt nie Einträge: `sitzung.starten` bleibt geschlossen, ein Feld `modellklassen` ist `stelle.eingabe_ungueltig`, und in der Startdatei ist es ein unbekannter Schlüssel von Vertrag 1.
- **Warum eigene Lesung und nicht der Kanal des Kern-Dienstes.** Der Kanal `stelle-kern` prüft die Kennung der Gegenseite schon (Abschnitt 14.1, Punkt 4). Eine Liste aus seiner Nutzlast hieße aber, dem Dienst die Form der Lockerung zu glauben. Die eigene Lesung braucht das nicht; sie nimmt nur, was der Admin in die geschützte Datei geschrieben hat.
- **Warum die Ebene `firma` allein.** Gruppe und Person engen die Auswahl der Firma nur ein (Vertrag `regelebenen`, Abschnitt 15.20). Die Liste der Firma ist also die weiteste: Eine Person lockert an der Stelle nie, weil ihr Wert die Stelle gar nicht erreicht. Die Werte von Gruppe und Person liegen nur im Prozess des Dienstes; er prüft die engere Liste der Person vor der Stelle. Eine Maschinenebene für `modellklassen` gibt es nicht: Die zweite Datei mit Systemrechten, `vorgabe.json`, hat die Form von Vertrag 2, und dort ist `modellklassen` in jeder Fassung `einst.schluessel_unbekannt` (Vertrag 2, Abschnitt zu `modellklassen`; Vertrag `regelebenen`, OPEN 1). Die Werte der Ebene `firma` liegen nur in der Firmenvorgabe.
- **Fail closed.** Ohne Schlüssel `firmenvorgabe` in der Installationskonfiguration gibt es keinen Eintrag: Es gilt die sichere Vorgabe wie bisher (jeder Cloud-Start mit Kunde ist gesperrt, `start.kunde_route_gesperrt`). Nennt eine Konfiguration, die nicht geschützt ist (Abschnitt 14.1, Punkt 2a), die Firmenvorgabe, oder scheitert eine Stufe des Lesens (Datei fehlt, unsicher, Verweis, Form, Wert, eine Klasse, die die Einstellungsdatei nicht kennt), dann ist jeder Start mit Kunde gesperrt, auch ein lokaler. Ein Start ohne Kunde fragt das Tor nie.
- Die Hülle liest die Firmenvorgabe einmal beim Start, wie der Dienst; eine geänderte Datei wirkt nach einem Neustart der Stelle.

**Stufe 16b an der Stelle** (Nachtrag 18.12.2026: Routenfreigaben gelten persönlich; Vertrag `regelebenen`, Abschnitt 15.24). Nach `stelle.sitzung_vergeben` und vor Stufe 4 aus Abschnitt 15.2 prüft die Stelle, ob das Konto des Starts die Route benutzen darf (`regelebenen::routenfreigaben::darf`). Sonst `stelle.route_nicht_freigegeben` (`Route fuer dieses Konto nicht freigegeben`); die Zeile ist `sitzung.abgelehnt` wie jede Ablehnung des Starts (Abschnitt 7.2) und nennt kein Konto.
- **Konto.** `sitzung.starten` trägt optional `konto` (Form der Liste `admins` von `regelebenen`) und `konto_id` (`uid-` oder `sid-`, dann 1 bis 250 Zeichen aus `[a-z0-9-]`), immer beide zusammen; eines allein oder eine andere Form ist `stelle.eingabe_ungueltig` (Stufe 3). Der Kern-Dienst setzt das Konto, das er am Socket des Betrachters gemessen hat (DI-L11), nie einen Wert aus der Startanfrage. Ohne Konto gelten nur Routen mit `alle`.
- **Worker.** Ein Worker läuft für das Konto seines Orchestrators: Ohne `konto` übernimmt er es; ein anderes Konto ist `stelle.zusage_ungueltig`.
- **Woher.** Die Hülle liest die Firmenvorgabe beim Start wie für Stufe 16a (Abschnitt 14.1, Punkt 2a) und daneben `identitaet.json` mit demselben Eigner (`vorgabe_leser::identitaet_lesen`). Die Datei liest die Stelle bei jedem Start neu, dessen Eintrag Gruppen nennt, weil ihr Snapshot höchstens 15 Minuten gilt. Gruppen zählen nur mit einer gültigen Datei (`identitaet::pruefen`), deren Eintrag Konto und `konto_id` nennt.
- **Fail closed.** Ohne Schlüssel `firmenvorgabe` oder ohne Feld `routenfreigaben` ist jede Route frei, wie bisher. Ist die Firmenvorgabe konfiguriert, aber nicht lesbar, nicht sicher oder die Konfiguration ungeschützt, sperrt die Stelle jeden Start mit `stelle.route_nicht_freigegeben`.
- **Grenze.** Die Stelle vertraut dem Kern-Dienst beim Konto. Unter Windows liest die Hülle keine Firmenvorgabe (Abschnitt 16.4); dort ist jede Route frei.

**Stufe 15b an der Stelle** (Entscheid des Orchestrators, 16.12.2026: sichere Vorgabe, keine neue Regel). Die Stelle prüft Stufe 15b ohne Paare des Admins: `sitzung.starten` ruft die Prüfung mit leerer Liste `modellpaare` auf (Vertrag `modellwahl`, Abschnitt 10.3). Ein Start mit `berater` endet an der Stelle darum immer mit `modellwahl.paar_ungueltig` oder `modellwahl.paar_nicht_erlaubt`, je nach der ersten verletzten Bedingung der Regel 10.3. Die Form `stelle::start::pruefen_voll_nach` nimmt die Paare entgegen und ruft `start::pruefen_voll`. Sie dient nur den sichtbaren Fällen von Vertrag 1, die `modellpaare` tragen. So liest der Vertragstest der Stelle jeden Fall wie der Crate `start`. Eine Lesung der Paare aus der Firmenvorgabe gibt es an der Stelle nicht; sie bräuchte eine eigene Entscheidung, wie Stufe 16a oben.

alt: „**Stufe 16a an der Stelle** (Folge aus Vertrag 1, Abschnitt ‚Entscheidung zu `kunde: null`‘, Stufe 16a; keine neue Regel). Die Eingabe von `sitzung.starten` trägt keine Einträge `modellklassen`, und `start::pruefen` ist die Prüfung ohne Eintrag. Darum ist an der Stelle jeder Cloud-Start mit Kunde gesperrt (`start.kunde_route_gesperrt`, sichere Vorgabe), auch wenn der Kern-Dienst ihn mit den Einträgen seiner Ebenen zugelassen hat. Auf einer lokalen Route prüft die Stelle die Klasse der Route und `erlaubt`/`verboten` des Kunden, aber kein Eintrag, der die lokale Route enger fasst. Offen: ob die Stelle die wirksamen Einträge vom Kern-Dienst bekommt (Entscheid des Orchestrators nötig).“ Die sichtbaren Fälle starten die Cloud-Sitzung mit `kunde: null`; einen Kunden trägt die lokale Sitzung (Fall `start-16a-kunde`). Die Fälle `start-16a-*` mit dem Feld `modellklassen` zeigen die Einträge (Abschnitt 9).

**`mcp.anfragen`, Stufe 4**, in dieser Reihenfolge:

1. `server` steht nicht in `mcp` der Einstellungen: `stelle.server_unbekannt`.
2. `sitzung` steht nicht unter den gestarteten Sitzungen: `stelle.sitzung_unbekannt`.
3. Das Werkzeug steht in `lesen`: Antwort `lesend`, **keine** Anfrage, keine Zeile, der Zähler bleibt (A89). Die Stufen 4 bis 6 entfallen, auch eine zu große `frist_ms` stört nicht.
4. Das Werkzeug ist schreibend (in `schreiben` oder ohne Zuordnung) und `freigabe` des Servers ist `false`: Die Anfrage bekommt die nächste Kennung, die Zeile `mcp.schreibaufruf` mit Ergebnis `ohne_freigabe` entsteht, die Antwort heißt `ohne_freigabe`. Der Hub darf ausführen (Option aus, O3 des Entwurfs). Es entsteht kein Eintrag, der sich einlösen ließe.
5. `frist_ms` ist größer als `frist_ms` des Servers: `stelle.frist_ungueltig`. Der Hub darf die Frist verkürzen, nie verlängern.
6. Sonst entsteht die Anfrage mit der Kennung `mf-<laden_ms>-<n>` (`laden_ms` aus dem Zustand; n zählt ab 1, nur geschriebene Anfragen zählen) im Zustand `offen`. Frist bis `jetzt_ms + frist_ms`. Der Zustand speichert `digest`, `vorschau_sha256` und die Person; die Stelle berechnet `digest` und `vorschau_sha256` selbst aus der Eingabe.

**Grenze des Zählers (21.11.).** Die Form der Kennung lässt für `n` höchstens zehn Ziffern zu (`[1-9][0-9]{0,9}`, Abschnitt 4 oben), also höchstens 9 999 999 999. Steht der Zähler dort, lehnt die Stelle nach Punkt 3 und vor Punkt 4 jede weitere Anfrage mit `stelle.anfragen_erschoepft` ab: keine Kennung, kein neuer Eintrag, der Zähler bleibt, die Zeile ist `vorgang.abgelehnt` wie bei jeder Ablehnung. Ein lesendes Werkzeug (Punkt 3) braucht keine Kennung und antwortet weiter. Erst ein Neustart mit neuem `laden_ms` gibt wieder Kennungen (E1). Fail closed: Eine Kennung außerhalb ihrer Form wäre für `mcp.entscheiden`, `mcp.einloesen` und `mcp.stand` nie erreichbar. Kein sichtbarer Fall (er bräuchte 10^10 Anfragen); geprüft in der Bibliothek. Den Grund `Kennungen erschoepft, Neustart noetig` kennen seit 23.11.2026 auch beide Vergleichsimplementierungen (Befund B9): Sobald die Grenze erreichbar ist, lässt sich der Fall bauen. Die Grenze selbst bleibt dort außen vor, weil ein Fall 10^10 Anfragen fahren müsste.

**`mcp.entscheiden`, Stufe 4**, in dieser Reihenfolge:

1. `anfrage` steht nicht im Zustand: `stelle.anfrage_unbekannt`.
2. Zustand `abgelaufen`: `stelle.anfrage_abgelaufen`. Zustand `erteilt`, `abgelehnt` oder `eingeloest`: `stelle.bereits_entschieden`.
3. Der Nachweis besteht die Prüfung (Abschnitt 6): sonst `stelle.nachweis_ungueltig`. Die Anfrage bleibt dabei `offen`.
4. `ablehnen`: Zustand `abgelehnt`, Zeile `mcp.schreibaufruf` mit Ergebnis `abgelehnt`. `erteilen`: Zustand `erteilt`, Frist bis `jetzt_ms + einloesefrist_ms` des Servers, keine Zeile. Der Entscheidende ist das Pseudonym aus dem Nachweis.

**`mcp.einloesen`, Stufe 4**, in dieser Reihenfolge:

1. `anfrage` steht nicht im Zustand: `stelle.anfrage_unbekannt`.
2. Zustand `offen`: `stelle.nicht_freigegeben`; `abgelehnt`: `stelle.anfrage_abgelehnt`; `abgelaufen`: `stelle.anfrage_abgelaufen`; `eingeloest`: `stelle.bereits_eingeloest`.
3. Der `digest` aus `server`, `werkzeug` und `argumente` dieses Aufrufs ist nicht der gespeicherte: `stelle.digest_abweichend`. Die Freigabe bleibt gültig und lässt sich mit dem richtigen Aufruf noch einlösen.
4. Sonst Zustand `eingeloest`, Zeile `mcp.schreibaufruf` mit Ergebnis `eingeloest`. Die Antwort gibt dem Hub die Ausführung frei, genau einmal.

**`mcp.offene`, Stufe 4:** nichts weiter. Die Antwort nennt die Anfragen im Zustand `offen`, nach der Fristarbeit von Stufe 1 (eine abgelaufene steht nicht mehr darin; die Zeile `abgelaufen` entsteht dabei wie bei jedem Ereignis). Der Aufruf ändert sonst nichts und schreibt keine Zeile. Die Oberfläche zeigt die Vorschau aus dieser Antwort.

**`mcp.stand`, Stufe 4:** `anfrage` steht nicht im Zustand: `stelle.anfrage_unbekannt`. Sonst nennt die Antwort den Zustand nach der Fristarbeit von Stufe 1. Der Hub muss damit `mcp.einloesen` nicht wiederholen, um zu erfahren, ob eine Freigabe schon da ist. Ein **erfolgreicher** Aufruf schreibt keine Zeile (außer den Zeilen `abgelaufen` der Stufe 1); jede Ablehnung schreibt `vorgang.abgelehnt` wie bei allen Vorgängen.

**`ablauf.pruefen`, Stufe 4:** keine weitere Prüfung. Die Antwort `geprueft` nennt, wie viele Anfragen Stufe 1 dieses Ereignisses ablaufen ließ.

## 5. Zustandsmaschine, Fristen und Zeit

```
offen ──erteilen──> erteilt ──einloesen──> eingeloest
  │                    │
  ├──ablehnen──> abgelehnt
  └──Frist──> abgelaufen <──Frist──┘
```

- Endzustände sind `abgelehnt`, `eingeloest` und `abgelaufen`. Sie ändern sich nie mehr.
- **Frist (V).** Eine Anfrage `offen` hat die Frist `anfrage + frist_ms`, eine `erteilt` die Frist `erteilung + einloesefrist_ms`. Sie gilt, solange `jetzt_ms` **kleiner** als das Fristende ist. Zum Fristende selbst ist sie abgelaufen; eine Millisekunde davor gilt sie noch (Fall `frist-grenzen`).
- **Ablauf beim nächsten Zugriff und durch den Taktgeber (V).** Stufe 1 setzt jede Anfrage, deren Frist verstrichen ist, auf `abgelaufen` und schreibt für jede eine Zeile `mcp.schreibaufruf` mit Ergebnis `abgelaufen`, in aufsteigender Reihenfolge der Kennung (nach der Zahl), vor der Zeile des eigentlichen Vorgangs.
  Das gilt für jedes Ereignis, auch für ein abgelehntes. Der Vorgang `ablauf.pruefen` sorgt dafür, dass die Zeile auch dann entsteht, wenn niemand die Stelle anspricht (A90, A91). Eine Entscheidung oder ein Einlösen nach dem Fristende sieht also eine abgelaufene Anfrage und wird mit `stelle.anfrage_abgelaufen` abgelehnt; die Zeile `abgelaufen` steht davor.
- **Die Zeit geht nie zurück (V).** Der Zustand merkt sich die höchste gesehene Zeit. Ein Ereignis mit kleinerer `jetzt_ms` gilt mit der höchsten. Wird die Uhr zurückgestellt, lebt keine Frist wieder auf, und neue Fristen beginnen nicht in der Vergangenheit (Fall `uhr-geht-zurueck`).
- Die Einlösefrist beginnt mit der Erteilung und ist unabhängig von der Frist der Entscheidung. Der Mensch kann also bis zum Ende der Entscheidungsfrist erteilen und der Hub danach noch `einloesefrist_ms` einlösen.
- Eine Begrenzung der offenen Anfragen und das Löschen alter Endzustände gehören nicht zum Durchstich (Abschnitt 10).

## 6. Bindung an genau diesen Aufruf und Nachweis des Menschen

**`digest` (V, A105).** sha256 über die Bytes (UTF-8) der Form RFC 8785 von `{"argumente": …, "server": …, "werkzeug": …}`, kleine Hexziffern. Die Stelle berechnet ihn bei `mcp.anfragen` und bei `mcp.einloesen` selbst aus den übergebenen Werten; ein `digest` des Hubs zählt nie.
Eine Freigabe gilt für genau diesen `digest`. Ändert sich ein Argument, ein Werkzeug oder der Server, entsteht eine neue Anfrage.

**`vorschau_sha256`.** sha256 der UTF-8-Bytes der Vorschau, oder `null`, wenn der Hub keine Vorschau liefert (der Server hat keinen lesbaren Vorher-Stand, O2 des Entwurfs). Die Stelle rechnet ihn selbst. Sie speichert die Vorschau nur, solange die Anfrage offen ist, damit `mcp.offene` sie der Brücke zeigen kann.

**Herausforderung.** Der Nachweis des Menschen bezieht sich auf diese Bytes: RFC 8785 von
`{"anfrage": <Kennung>, "art": "mcp.entscheidung", "digest": <digest>, "entscheidung": "erteilen"|"ablehnen", "vorschau_sha256": <Hex oder null>}`.
Damit bindet der Nachweis den Aufruf, die Entscheidung und den Stand der Vorschau. Die Brücke rechnet `vorschau_sha256` selbst über genau die Bytes, die sie der Ansicht geschickt hat; die Ansicht ist keine Sicherheitsgrenze. Ein Nachweis für `erteilen` gilt nie für `ablehnen`.

**Schnittstelle des Prüfers.** `pruefe(herausforderung, nachweis) -> Ok(Pseudonym) | Err`. Der Kern ruft ihn genau einmal je `mcp.entscheiden`, nach den Stufen 0 bis 3 und den Zustandsprüfungen. `Ok` liefert den Entscheidenden als Pseudonym `^ps_[0-9a-f]{32}$`; liefert der Prüfer etwas anderes, gilt `Err`. Jedes `Err` ergibt `stelle.nachweis_ungueltig`.
Der Nachweis ist für **Erteilen und Ablehnen** nötig (Annahme, Abschnitt 11). Eine gültige Art `mensch` ohne Nachweis genügt nie. Das Pseudonym kommt aus dem Nachweis, nicht aus der Verbindung. **Ein Nachweis gilt nur einmal (V):** Er bindet die Anfragekennung, und `mcp.entscheiden` geht nur aus `offen`; nach der ersten Entscheidung ist jeder weitere Nachweis für diese Anfrage wirkungslos (`stelle.bereits_entschieden`).

**Prüfer `h1` (E3, echt im Durchstich).** Der Nachweis ist der Text `h1:<Pseudonym>:<hex>`. `hex` sind 64 kleine Hexziffern: HMAC-SHA256 mit dem Schlüssel (32 Byte) über die Bytes `Pseudonym`, LF (0x0A) und die Bytes der Herausforderung (UTF-8).
`pruefe` rechnet den HMAC mit demselben Schlüssel nach und vergleicht in konstanter Zeit. Er gibt das Pseudonym aus dem Text zurück, wenn der Vergleich gelingt, sonst `Err`; jede andere Form des Textes (Großbuchstaben, anderes Präfix, falsche Längen) ist `Err`.

**Schlüssel (V).** 32 Byte, in einer Datei mit Modus 0600 außerhalb des Einschlusses; der Pfad steht in der Installationskonfiguration von Stelle und Brücke. Der Schlüssel geht nie an die Ansicht, nie ins Protokoll und nie über einen Socket.

| Was im Durchstich | Stand |
|---|---|
| Aufbau von Herausforderung und `digest` | echt |
| Prüfer `h1` mit gemeinsamem Schlüssel | **echt** |
| Gerätesignatur (Passkey mit Anwesenheit oder Gerätesignatur nach dem Vorbild des Handy-Kerns, A92, A105) | später; sie ersetzt `h1` hinter derselben Schnittstelle |

**Ehrlich: Im Durchstich vertraut die Stelle der Brücke.** Den Schlüssel kennen nur die Stelle und die Brücke der Oberfläche (der Kern-Dienst im Browserweg, außerhalb des Einschlusses; die Schlüsseldatei ist nur für deren Dienstkonten lesbar). Die Brücke stellt den Nachweis nur nach einem Klick des angemeldeten Menschen in der Ansicht aus.
**Der Nachweis `h1` belegt „Klick in der Ansicht mit gültigem Token der Brücke“, nicht eine bestimmte Person.** Im Durchstich gibt es keine Anmeldung. Die Brücke trägt genau ein Pseudonym aus ihrer eigenen Installationskonfiguration; die Ansicht setzt es nie. Mehrere Menschen je Brücke gibt es erst mit Anmeldung oder Gerätesignatur.
Ein Agent kann nicht freigeben, weil er weder den Schlüssel kennt noch die Brücke erreicht (Einschluss, Netzgrenze). Eine Brücke, die den Nachweis ohne Klick ausstellt, kann jede Freigabe fälschen; das fängt der Durchstich nicht ab.
**Voraussetzung:** Der Agent erreicht 127.0.0.1 des Rechners nicht (Gegenprobe zu S2 in `rust/spec/vorfuehrung/DREHBUCH.md`). Ohne sie könnte er die Brücke selbst ansprechen und klicken. Die Art `mensch` in Abschnitt 3 ist die Verbindung der Brücke.
Der Schlüssel in den Fällen (32 Byte 0x01, im Fall als `pruefer.schluessel_hex`) ist ein Testschlüssel und gehört nie in den Betrieb. Ein Prüfer mit festem Schlüssel im Quelltext ist ein Fehler.

**Wer der Menschen-Nachweis nicht ist.** Ein geerbter Nachweis gilt nicht (A92): Der Nachweis gilt nur für die Herausforderung dieser Anfrage. Der Hub sieht den Token des Menschen nie (A93); das ist Sache von Halter und Hub, nicht der Stelle.

## 7. Protokoll

Die Stelle schreibt in die Kette der Quelle `stelle`: Datei `stelle-<JJJJ-MM>.jsonl`, den Monat bestimmt `zeit` (Vertrag 5, Abschnitt 1). Format, Kette (`vorher` als sha256 der Rohbytes der Vorzeile, 64 Nullen am Anfang), RFC 8785 und Zeilenende LF sind die von Vertrag 5.
Alle Zeilen sind Fassung 2, geschlossen, und tragen `fassung` 2, `vorher` und `zeit` (UTC mit Millisekunden, `jetzt_ms` nach Abschnitt 5). Es gibt vier Zeilenarten.
Jeder Wert ist ein Schlüssel nach `^[a-z0-9][a-z0-9._-]{0,63}$`, ein Werkzeugname, ein Pseudonym, ein sha256 oder eine Zeit; es braucht kein Escape.

**Nie in einer Zeile (A12, A104, V):** ein Argument, eine Vorschau, ein Personenname, ein Pfad, ein Wert aus einer Anfrage, der nicht seine Form besteht. Die Person steht nur als Pseudonym, ein Argument nur als `digest`.
Ein Wert, der die Form nicht besteht oder fehlt, steht als `null` (Fall `start-kennung-schreibt-null`).

### 7.1 `mcp.schreibaufruf`, eine Zeile je Anfrage am Ende (A91)

```
{"aktionsname":"mcp.schreibaufruf","anfrage":"mf-1795179540000-1","digest":"34b94b40…ba4ced","entscheidend":"ps_00000000000000000000000000000a01","ergebnis":"eingeloest","fassung":2,"person":"ps_00000000000000000000000000000001","server":"tickets","sitzung":"s-1","vorher":"e2bbd239…8070e1","werkzeug":"update","zeit":"2026-11-20T13:00:08.000Z","zeit_anfrage":"2026-11-20T13:00:01.000Z","zeit_entscheidung":"2026-11-20T13:00:05.000Z"}
```

| Feld | Wert |
|---|---|
| `anfrage` | Kennung `mf-<laden_ms>-<n>` |
| `digest` | sha256 nach Abschnitt 6 |
| `entscheidend` | Pseudonym des Menschen, der entschieden hat (erteilt oder abgelehnt); `null` bei `ohne_freigabe` und bei `abgelaufen` ohne Entscheidung |
| `ergebnis` | `eingeloest`, `abgelehnt`, `abgelaufen` oder `ohne_freigabe` |
| `person` | Pseudonym der Person, deren Lauf die Anfrage stellte (vom Hub, Abschnitt 11) |
| `server`, `werkzeug`, `sitzung` | Schlüssel, Name, Kennung |
| `zeit_anfrage` | Zeit der Anfrage |
| `zeit_entscheidung` | Zeit der Entscheidung des Menschen; `null`, wenn keine stattfand |
| `zeit` | Zeit der Zeile, also des Endzustands |

Geschlossene Form: genau diese Felder und `aktionsname`, `fassung`, `vorher`, `zeit`. Zusammenhänge, die der Prüfer der Fälle prüft: `entscheidend` und `zeit_entscheidung` sind beide null oder beide gesetzt; `eingeloest` und `abgelehnt` haben einen Entscheidenden; `ohne_freigabe` hat keinen.
Ein `abgelaufen` nach Erteilung nennt den Entscheidenden, einer vor der Entscheidung nicht. Das ist der Unterschied zwischen „der Mensch hat freigegeben, der Hub hat nicht eingelöst“ und „niemand hat entschieden“.
Je Anfrage steht genau eine Zeile. Offen und erteilt schreiben keine (Abschnitt 12, Punkt 1).

### 7.2 `sitzung.gestartet` und `sitzung.abgelehnt`

```
{"aktionsname":"sitzung.gestartet","ergebnis":"gestartet","fassung":2,"grund":null,"harness":"claude","kunde":null,"route":"cloud-beispiel","sitzung":"s-1","vorher":"0000…0000","zeit":"2026-11-20T13:00:00.000Z"}
{"aktionsname":"sitzung.abgelehnt","ergebnis":"abgelehnt","fassung":2,"grund":"start.route_unbekannt","harness":"claude","kunde":null,"route":"cloud-fremd","sitzung":"s-1","vorher":"0000…0000","zeit":"2026-11-20T13:00:00.000Z"}
```

alt (vor Stufe 16a): in beiden Zeilen `"kunde":"k-beispiel"`.

`grund` ist `null` bei `gestartet`, sonst der Code der Ablehnung (`start.*` aus Vertrag 1 oder ein `stelle.*`-Code, auch bei falschem Aufrufer oder ungültiger Eingabe). `harness`, `kunde`, `route` und `sitzung` stehen mit dem Wert aus der Startdatei, wenn sie lesbar ist und der Wert die Kennungsform besteht; sonst `null`.
Bei falschem Aufrufer, ungültiger Eingabe, zu großer oder nicht lesbarer Startdatei sind alle vier `null`. Der Aufrufer steht bei einer Startablehnung nicht in der Zeile; die Stelle erfährt ihn nur als Code.

### 7.3 `vorgang.abgelehnt`, jede Ablehnung der MCP-Vorgänge und des Ablaufs

```
{"aktionsname":"vorgang.abgelehnt","anfrage":"mf-1795179540000-1","aufrufer":"hub","ergebnis":"abgelehnt","fassung":2,"grund":"stelle.bereits_eingeloest","vorgang":"mcp.einloesen","vorher":"a3874f23…2401","zeit":"2026-11-20T13:00:04.000Z"}
```

`anfrage`: die Kennung aus der Eingabe, wenn sie die Form besteht, sonst `null` (sie wird nicht gegen den Zustand geprüft). `aufrufer`: die Art aus Abschnitt 3. `grund`: der Code. `vorgang`: der Name aus Abschnitt 4.
Dieser Vertrag verlangt (V): **Jede Ablehnung steht im Protokoll** (A92: „Protokollzeilen der Ablehnungen“), ausgenommen die Zeit der Stufe 0. Die Begrenzung bei Flut und das Zusammenfassen mit `anzahl` kommen später (Abschnitt 10).
Eine Ablehnung der Vorgänge `sitzung.starten` heißt immer `sitzung.abgelehnt`, nie `vorgang.abgelehnt`.

### 7.4 Reihenfolge der Zeilen in einem Ereignis

Zuerst die Zeilen `abgelaufen` der Stufe 1 (aufsteigend nach Kennung), dann die Zeile des Vorgangs. Ein Ereignis schreibt höchstens eine Zeile des Vorgangs selbst.

### 7.5 Bibliothek

Die Zeilen entstehen über die Kette aus Vertrag 5 (Crate `formate`, Modul `kette`). Die vier Zeilenarten dieses Abschnitts stehen seit dem 23.11.2026 in Vertrag 5, Abschnitt 6.8 (`rust/spec/protokollzeile/README.md`): Dort steht, was der Prüfer der Kette von ihrer Form verlangt.
`kette pruefe` und `kette pruefe-quelle` prüfen sie darum nicht mehr nur als Kettenglieder der Fassung 2 (Kopf, Kanonik, `vorher`), sondern auch auf ihre geschlossene Form; `anhaengen_zeile` und `anhaengen_zeilen` lehnen eine abweichende Zeile ab. Die sichtbaren Fälle dazu stehen in `rust/spec/protokollzeile/faelle/stellezeilen.json`, die Zeilenprüfer der Fälle dieses Vertrags weiter in `bau-faelle.mjs` (Abschnitt 9).

## 8. Fehlercodes

| Code | Grund (fest, ASCII) | Stufe |
|---|---|---|
| `stelle.zeit_ungueltig` | `Zeit ungueltig` | 0 |
| `stelle.aufrufer_nicht_erlaubt` | `Aufrufer nicht erlaubt` | 2 |
| `stelle.eingabe_ungueltig` | `Eingabe ungueltig` | 3 |
| `start.*` (Vertrag 1, Stufen 1 bis 14, ohne `start.sitzung_nicht_erlaubt`) | Grund aus Vertrag 1 | 4 |
| `stelle.sitzung_vergeben` | `Sitzung schon vergeben` | 4 |
| `stelle.server_unbekannt` | `Server unbekannt` | 4 |
| `stelle.sitzung_unbekannt` | `Sitzung unbekannt` | 4 |
| `stelle.frist_ungueltig` | `Frist ausserhalb der Vorgabe` | 4 |
| `stelle.anfragen_erschoepft` | `Kennungen erschoepft, Neustart noetig` | 4 (nur in der Bibliothek geprüft, kein Fall) |
| `stelle.anfrage_unbekannt` | `Anfrage unbekannt` | 4 |
| `stelle.anfrage_abgelaufen` | `Anfrage abgelaufen` | 4 |
| `stelle.bereits_entschieden` | `Anfrage schon entschieden` | 4 |
| `stelle.nicht_freigegeben` | `Anfrage nicht freigegeben` | 4 |
| `stelle.anfrage_abgelehnt` | `Anfrage abgelehnt` | 4 |
| `stelle.bereits_eingeloest` | `Freigabe schon eingeloest` | 4 |
| `stelle.digest_abweichend` | `Aufruf weicht von der Anfrage ab` | 4 |
| `stelle.nachweis_ungueltig` | `Nachweis ungueltig` | 4 |
| `einst.*` des Blocks `mcp` (nur beim Laden; Abschnitt 2) | Gründe aus Vertrag 2; neu: `einst.frist_bereich`, `einst.mcp_doppelt` | – |
| `stelle.protokoll_fehler` (nur die Hülle, Abschnitt 13) | `Protokoll nicht schreibbar` | – |
| `stelle.person_fehler` (Abschnitt 14) | `Pseudonym nicht bildbar` | 4 (nur die Hülle) |
| `stelle.vorgabe_fehlt` (Abschnitt 14) | `Vorgabe fehlt oder unsicher` | 4 |
| `stelle.harness_nicht_erlaubt` (Abschnitt 14) | `Harness nicht erlaubt` | 4 |
| `stelle.modell_nicht_erlaubt` (Abschnitt 14) | `Modell nicht erlaubt` | 4 |
| `stelle.effort_nicht_erlaubt` (Abschnitt 14) | `Effort nicht erlaubt` | 4 |
| `stelle.worker_hoechstzahl` (Abschnitt 14) | `Hoechstzahl der Worker erreicht` | 4 |
| `stelle.zusage_ungueltig` (Abschnitt 15) | `Zusage fehlt oder passt nicht` | 4 |
| `stelle.orchestrator_ist_worker` (Abschnitt 15) | `Orchestrator ist selbst ein Worker` | 4 |
| `stelle.route_unbekannt` (Abschnitt 15) | `Route unbekannt` | 4 |
| `stelle.worker_klasse_hoeher` (Abschnitt 15) | `Klasse hoeher als beim Orchestrator` | 4 |
| `stelle.worker_fremder_kunde` (Abschnitt 15) | `Kunde weicht vom Orchestrator ab` | 4 |
| `stelle.route_nicht_freigegeben` (Abschnitt 4, Stufe 16b) | `Route fuer dieses Konto nicht freigegeben` | 4 |
| `stelle.zusagen_erschoepft` (Abschnitt 15) | `Zusagen erschoepft, Neustart noetig` | 4 (nur in der Bibliothek geprüft, kein Fall) |
| `stelle.pruefdatum_abgelaufen` (Abschnitt 19) | `Pruefdatum des Servers abgelaufen` | 4 (Fall `server-pruefdatum-abgelaufen`, seit Vertrag 2 das Feld kennt; alt: nur in der Bibliothek geprüft) |
| `stelle.inventar_fehlt` (Abschnitt 21) | `Inventar des Servers nicht freigegeben` | 4 |

Codes und Gründe sind feste Texte; die Fälle prüfen beide. Eine Ablehnung nennt nie einen Wert aus der Eingabe, auch nicht den Namen eines Servers oder Werkzeugs. Ein Agent, der die Stelle nicht erreichen soll, bekommt von ihr nur `stelle.aufrufer_nicht_erlaubt`.

## 9. Sichtbare Fälle

`faelle/` entsteht mit `node rust/spec/stelle/bau-faelle.mjs` (Mac oder Linux-Baurechner, leicht, ohne Abhängigkeit, ohne Netz). Das Skript nimmt die kanonische Form aus `the previous implementation` und `node:crypto`.
Es enthält ein eigenes kleines Referenzmodell der Stelle und einen eigenen Zeilenprüfer. Jeder Fall trägt die Absicht von Hand: die Antwort, die Zeilenarten je Schritt und den Zustand am Ende. Das Modell rechnet jeden Schritt nach;
weicht es von der Absicht ab, bricht das Skript ab. Es prüft außerdem, dass `entscheide` den übergebenen Zustand nicht ändert, dass jede Zeile kanonisch, geschlossen und verkettet ist, dass kein Argument- und kein Vorschaumarker, kein Namensmarker und kein Pfad in einer Zeile steht, und eine von Hand geschriebene Zeile Byte für Byte.
Der zweite Lauf ergibt dieselben Bytes. Das Modell rechnet Vertrag 1 nur für die Stufen nach, die die Fälle brauchen, und Vertrag 2 nur für Routen ohne Klasse und den Block `mcp`; die vollständige Codematrix liegt in den Fällen jener Verträge.
Die Fälle der Hülle unter Windows (`faelle-windows/`) erzeugt dieses Skript nicht; sie prüft `pruefen.py` dieses Ordners (Abschnitt 16.9).
Grenze des Modells: Es liest JSON mit `JSON.parse` und unterscheidet darum `1.0` nicht von `1`; es nennt eine Route, die kein Objekt ist, oder eine Klasse als Zahl `route_ohne_klasse`. Kein sichtbarer Fall berührt das. Maßgeblich ist der Vertragstext: `1.0` ist keine Ganzzahl, und eine solche Route ist `einst.typ_falsch` (Vertrag 2). Der Bau prüft `1.0` in eigenen Tests (rust/crates/stelle/tests/kern.rs, einstellungen.rs); die Route, die kein Objekt ist, und die Klasse als Zahl folgen als verdeckte Fälle.

**Ein Fall** (`faelle/<name>.json`):

| Feld | Inhalt |
|---|---|
| `beschreibung`, `regeln` | Absicht und Anforderungen |
| `einstellungen.text` | die Einstellungsdatei (Abschnitt 2) als Text |
| `laden_ms` | Ladezeit, mit der der Zustand geladen wird (Abschnitt 1) |
| `modellklassen` | nur bei Fällen von Stufe 16a: die Einträge der Ebene `firma`, die die Hülle aus der Firmenvorgabe gelesen hat (Form `$defs/modellklassen_wirksam` von `regelebenen`), oder `{"code": "ebenen.wert_ungueltig"}` für eine Quelle, die nicht lesbar ist; ohne das Feld kein Eintrag (Abschnitt 4) |
| `pruefer` | `{"art":"h1","schluessel_hex":…}` (Abschnitt 6) |
| `erwartet_laden` | nur bei Fällen, in denen `laden` scheitert: `{"fehler", "grund"}`; dann gibt es keine Schritte |
| `schritte[]` | `aufrufer`, `vorgang`, `jetzt_ms`, `eingabe` und `erwartet`: die ganze `antwort` und `zeilen[]` mit `text` (die Zeile ohne LF) und `sha256` (der Hash dieser Zeile, zugleich `vorher` der nächsten) |
| `ende` | `sitzungen` (sortiert), `anfragen` (Kennung → Zustand), `zaehler`, `zeilen` (Zahl), `letzte` (sha256 der letzten Zeile oder `null`) |

Jeder Fall beginnt mit einer neuen Datei ohne Zeile (`vorher` der ersten Zeile sind 64 Nullen) und einem frisch geladenen Zustand. Ein Bau ist vertragstreu, wenn jeder Schritt dieselbe Antwort und dieselben Zeilenbytes liefert und der Zustand am Ende stimmt. Der Zeitpunkt `jetzt_ms` ist Teil des Falls.

| Fall | Zeigt |
|---|---|
| `start-cloud-gueltig`, `start-lokal-gueltig` | gültiger Start (cloud und lokal, beide ohne Kunde) und die Zeile `sitzung.gestartet`; alt: „cloud mit Kunde, lokal ohne Kunde“ |
| `start-16a-kunde` | Stufe 16a an der Stelle: Cloud-Start mit Kunde `start.kunde_route_gesperrt`, lokaler Start mit erlaubtem Kunden gültig |
| `start-16a-admin-lockert`, `start-16a-person-lockert-nicht`, `start-16a-nutzlast-gefaelscht`, `start-16a-quelle-unlesbar`, `start-16a-ohne-firmenvorgabe` | Stufe 16a mit den Einträgen der Ebene `firma` (Abschnitt 4): Lockerung des Admins wirkt; ein Eintrag mit `sichere_vorgabe` lockert nie; eine Eingabe mit `modellklassen` ist ungültig; eine unlesbare Quelle sperrt jeden Start mit Kunde; ohne Firmenvorgabe gilt die sichere Vorgabe |
| `start-route-unbekannt`, `start-ohne-route`, `start-kunde-unbekannt`, `start-harness-passt-nicht` | Code aus Vertrag 1 unverändert, `sitzung.abgelehnt` mit dem Code |
| `start-kennung-schreibt-null`, `start-bytes` | ungültige Werte und Bytes stehen als `null` in der Zeile |
| `start-sitzung-vergeben`, `start-nur-der-kern` | Kennung einmal; Aufrufer vor Eingabe |
| `laden-route-ohne-klasse` | die Stelle lädt nicht (A42) |
| `laden-mcp-doppelt`, `laden-mcp-frist-bereich`, `laden-mcp-unbekannter-schluessel`, `laden-mcp-typ-falsch`, `laden-mcp-anzahl` | Block `mcp` der Fassung 2 von Vertrag 2: neue Codes und vorhandene Stufen (A89, A90) |
| `freigabe-erteilt-und-eingeloest` | der ganze Weg, eine Zeile mit dem Freigebenden |
| `einloesen-zweimal`, `einloesen-nach-frist`, `frist-grenzen`, `einloesen-anderes-argument` | A105 Punkte 1 bis 3 |
| `agent-und-hub-geben-nicht-frei`, `nur-der-hub-loest-ein` | A92: jede falsche Art scheitert, auch mit gültigem Nachweis |
| `ablehnung-durch-mensch`, `einloesen-ohne-freigabe` | Ablehnung, offene Anfrage |
| `nachweis-ungueltig` | Prüfer `h1`: anderer Aufruf, andere Entscheidung (beide Richtungen), falsches Pseudonym im Text, falscher Schlüssel, Großbuchstaben, fremdes Format |
| `offene-liste`, `offene-nur-der-mensch` | `mcp.offene`: leer, drei offen, Erteilung und Ablehnung nehmen heraus, Ablauf nimmt heraus; Vorschau nur solange offen |
| `stand-fragen`, `stand-unbekannt-und-aufrufer` | `mcp.stand` in allen Zuständen; unbekannte Anfrage, falsche Aufrufer |
| `neustart-macht-alles-ungueltig` | E1: Neustart, neue Kennung mit anderem `laden_ms` |
| `werkzeug-ohne-zuordnung`, `lesendes-werkzeug-frei`, `server-ohne-freigabe-option` | A89 (inklusive `such-mcp`/`brain_suche`), Option aus: seit Abschnitt 21 eine offene Anfrage (alt: `ohne_freigabe`) |
| `server-ohne-inventarfreigabe` | Abschnitt 21: ohne `inventar_freigegeben` `stelle.inventar_fehlt`, auch für ein lesendes Werkzeug |
| `server-pruefdatum-abgelaufen` | Abschnitt 19.2: nach dem Tag `review_by` `stelle.pruefdatum_abgelaufen`, auch für ein lesendes Werkzeug |
| `ablauf-ohne-entscheidung`, `ablauf-erteilt-nicht-eingeloest`, `uhr-geht-zurueck` | Fristen, Takt, Zeit |
| `anfragen-gruende`, `drei-schreibaufrufe-im-protokoll`, `zeit-ungueltig` | Prüfreihenfolge der Anfrage, A91 mit drei Zeilen, Stufe 0 |
| `worker-frei`, `worker-gruende`, `worker-ohne-vorgabe`, `worker-hoechstzahl-grenzen` | `worker.anfordern` (Abschnitt 14.5) |
| `worker-klasse`, `worker-kunde`, `worker-nur-eine-ebene`, `worker-modellname`, `worker-start-mit-zusage`, `worker-start-zusage-gruende`, `worker-zusage-neustart` | Worker startet nur der Orchestrator (Abschnitt 15.5) |
| `entwurf-abnahme-mensch`, `entwurf-abnahme-nur-mensch`, `entwurf-abnahme-gruende` | `entwurf.abnehmen` (Abschnitt 17) |

## 10. Was im Durchstich echt ist und was später kommt

| | Im Durchstich | Später |
|---|---|---|
| Kern `entscheide` mit den sieben Vorgängen | echt, Rust | – |
| Messung des Aufrufers | Schnittstelle (Arten); Messung durch `peerkanal` in der Hülle unter Unix gebaut | Messung unter Windows: festgelegt in Abschnitt 16.3, nicht gebaut; VM-Fälle SW-V1 bis SW-V16 (alt: „Messung unter Linux und Windows (Plan 5.3)“) |
| Nachweis des Menschen | Herausforderung und Prüfer `h1` mit gemeinsamem Schlüssel echt; Brücke vertraut | Gerätesignatur, Anmeldung, Zuordnung zu mehreren Menschen |
| Einlösen | online bei der Stelle, durch den Hub, genau einmal; dazu der Schein mit Signatur für den Halter (Abschnitt 20) | Ausführung und `mcp.ausgefuehrt`; Schein unter Windows (Abschnitt 20.6) |
| Schnittstelle Hub zu Halter (Ausführung mit dem Token, A93) | **ausdrücklich offen**, Halter-Vertrag | Halter-Vertrag |
| Zeilen | drei Arten plus `mcp.schreibaufruf`, über die Kette von Vertrag 5 | Anker, Monatswechsel, `audit.luecke` (Vertrag 5, Abschnitt 5) |

**Der Durchstich garantiert:** Die Stelle lässt einen Schreibaufruf nur einmal, nur innerhalb der Frist, nur für den Aufruf, dessen `digest` sie bei der Anfrage sah, und nur nach der Entscheidung eines Menschen mit Nachweis ein, und sie schreibt jede Entscheidung und jede Ablehnung in die Kette.
**Der Durchstich garantiert nicht:** dass der Hub nach dem Einlösen genau diesen Aufruf ausführt. Dafür braucht der Halter den signierten Schein (Abschnitt 20, Nachtrag 18.12.2026: ausgestellt unter Linux und macOS, wenn der Schein-Schlüssel eingerichtet ist). Ohne Schein ist der Hub ein vertrauter Teil: Er liegt in der Vertrauensgrenze des Produkts (eigener Prozess außerhalb des Einschlusses). Ein Agent im Einschluss erreicht die Stelle nicht und kann nicht einlösen (A92).
**Restvertrauen in den Hub:** Die Stelle prüft nicht, ob die Vorschau zu den Argumenten passt. Der Mensch unterschreibt den Hash der Vorschau, die er sieht; ob sie den Aufruf wahr beschreibt, hängt am Hub.

**Nicht im Durchstich:**

- **Vier Augen für Schreibaufrufe** (Firmenoption, Vorgabe aus, A105): Der Kern trägt `person` in der Anfrage, aber die Prüfung „Entscheidender ist nicht die Person des Laufs“ fehlt. Sie braucht außerdem eine Zuordnung von Sitzung zu Person, die die Stelle selbst kennt, nicht der Hub.
- **Herstellerzugang** (A11), Einsicht ins Protokoll mit Rolle und zweiter Person (A102), Auskunft und Löschen je Person (A12), Pseudonymbildung (die Stelle bekommt Pseudonyme fertig), Notfallzugang, alle weiteren Vorgänge der heutigen Stelle (`wer`, `raum`, `rechte.*`, `person.*`, …).
- **Sitzungsende**, Begrenzung offener Anfragen, Löschen alter Endzustände, Zusammenfassen von Ablehnungen bei Flut (`anzahl`).
- Sicherung des Zustands (E1: Ein Neustart macht alles ungültig, Abschnitt 1).
- Mehrere Menschen je Anfrage, Sammelfreigabe (A105: gibt es nicht).
- Die Fassung 2 von Vertrag 2 in der echten Datei und im Schema.
- **Aufruferart `brain` (Fassung 2 von Vertrag 6, Wunsch, angenommen):** der Such-Prozess der Sitzung. Er darf nur `mcp.anfragen`, `mcp.einloesen` und `mcp.stand`, und nur für den Server `brain`; der Hub darf den Server `brain` nicht anfragen. Im Durchstich gibt es die Art nicht, und `such-mcp` gilt als lesender Server (Abschnitt 2). Kommt `brain` dazu, erweitert die Tabelle in Abschnitt 3 sich um eine Zeile und die Prüfreihenfolge um die Stufe „Server passt zur Art“.

## 11. Annahmen und Abweichungen vom Entwurf

Der Vertrag trifft diese Annahmen. Jede lässt sich ändern, ohne einen Fall abzuschwächen.

1. **Die Stelle ordnet die Werkzeuge zu, nicht der Hub.** Der Entwurf lässt den Hub die Klasse lesen (Abschnitt 1, Punkt 1). Hier fragt der Hub jeden Aufruf und die Stelle antwortet `lesend` oder legt eine Anfrage an. Grund: „Der Hub kann nie entscheiden.“ Ein Hub mit falscher Zuordnung darf keinen Schreibaufruf als lesend durchlassen.
2. **Digest aus `server`, `werkzeug` und `argumente`.** Der Entwurf bindet zusätzlich `person` und `vorschau_sha256` in den Digest. Der Halter kann beides nicht nachrechnen (Entwurf Halter, Abschnitt b: „den `digest` selbst aus dem Aufruf berechnen“). Hier binden die Herausforderung des Menschen (Vorschau-Hash, Entscheidung, Anfragekennung) und der gespeicherte Anfragesatz die beiden Werte; der Digest bleibt für den Halter nachrechenbar. Die Person der Anfrage steht im Zustand und in der Zeile.
3. **Einlösen online** durch den Hub bei der Stelle (Auftrag und Projektentscheid, 20.11.2026, Vorgang 2) statt Prüfung eines signierten Scheins beim Halter. Der Entwurf Halter nennt das als Alternative. Der signierte Schein folgt, wenn der Halter ihn braucht; dann ändert sich die Antwort von `mcp.einloesen` um das Feld `schein`. Nachtrag 18.12.2026: Das Feld kommt mit Abschnitt 20; das Einlösen bleibt online.
4. **Ergebnis `eingeloest` statt `ausgefuehrt`.** Der Entwurf kennt `ausgefuehrt` und `fehlgeschlagen` nach `mcp.ausgefuehrt` vom Halter. Dieser Vertrag hat den Vorgang nicht; die Zeile steht beim Einlösen. Kommt `mcp.ausgefuehrt`, schreibt die Stelle `ausgefuehrt` oder `fehlgeschlagen` an Stelle von `eingeloest` und der Zustand `eingeloest` wird zu einem Zwischenzustand. Das ändert dann Fälle, die Aussage „genau einmal“ bleibt.
5. **Ablehnung braucht ebenfalls den Nachweis.** Der Entwurf verlangt ihn nur für das Freigeben. Gründe: Ohne Nachweis könnte jeder, der die Oberfläche erreicht, alle Anfragen ablehnen (Störung), und die Zeile hätte keinen Entscheidenden. Der Handgriff ist derselbe.
6. **`person` kommt vom Hub** (Pseudonym der Person des Laufs). Vertrag 1 hat keine Person im Start. Der Hub ist als Aufrufer gemessen; ein ehrlicher Hub setzt sie richtig. Für Vier Augen später muss die Stelle sie selbst kennen (Abschnitt 10).
7. **Feldname `entscheidend`** statt `freigebend` des Entwurfs, weil auch eine Ablehnung einen Entscheidenden hat. Weiter: Die Zeile trägt `sitzung` (der Entwurf nennt `lauf`); sie bindet die Anfrage an die Sitzung des Starts. `mcp.anfragen` verlangt darum eine bekannte Sitzung. Die Zeilen `ausgefuehrt`, `ohne_freigabe` und `abgelaufen` des Entwurfs sind als `ergebnis` übernommen.
8. **Kennungen der Anfragen** tragen die Ladezeit (`mf-<laden_ms>-<n>`, E1), kein Zufall (der Kern hat keinen Zufall). Der Entwurf nennt `mf_<32 hex>`; der Halter prüft seit dem Nachtrag 18.12.2026 die Form dieses Vertrags (Abschnitt 20.2). Sie sind nicht geheim; der Schutz liegt am Aufrufer, am Digest und am Nachweis.
9. **Start**: Die Stelle bekommt die Startdatei vom Kern-Dienst nach `start::pruefen` und vor „Lauf starten“ (Projektentscheid, 20.11.2026). Sie prüft mit derselben Bibliothek ein zweites Mal und protokolliert Erfolg und Ablehnung. Das Protokoll des Starts trägt keine Person (Vertrag 1 hat keine).
10. **Die Option `freigabe` und die zwei Fristen** (`frist_ms`, `einloesefrist_ms`) je Server sind vereinbart (20.11.) und werden in Vertrag 2 Fassung 2 mit Beginn von B geschrieben.
11. **Die Stelle speichert die Vorschau, solange die Anfrage offen ist** (Projektentscheid, 20.11.2026, für `mcp.offene`). Im Protokoll steht sie nie.

## 12. Offene Punkte und Fragen

1. **Entschieden (E1, 20.11.): Der Zustand wird im Durchstich nicht gesichert.** Er ist Speicher; ein Neustart macht alles ungültig (Abschnitt 1). Es bleibt der Projektentscheid, 18.11.2026: `offen` und `erteilt` schreiben keine Zeile. Folge: Stirbt die Stelle nach einer Erteilung, bleibt von ihr keine Spur, die Anfrage ist danach unbekannt (fail closed). Mit der Sicherung des Zustands (später) ist die Frage neu zu stellen.
2. **Vertrag 2, Fassung 2:** vereinbart (Abschnitt 2); geschrieben mit Beginn von B. Die Grenzen von `einst.anzahl` (64 Server, 256 Werkzeuge) und die Gründe der neuen Codes sind Vorschlag dieses Vertrags.
3. **Vertrag 5:** `kette pruefe` kennt bisher nur eine geschlossene Zeilenart. Die Aktionsnamen `mcp.schreibaufruf`, `sitzung.gestartet`, `sitzung.abgelehnt` und `vorgang.abgelehnt` sind dort zu ergänzen, und `formate` braucht Funktionen zum Schreiben mehrerer Zeilen unter einer Sperre (Abschnitt 7.5, 13.1). Dieser Auftrag durfte Vertrag 5 nicht ändern.
4. **Entschieden (E2):** Erst die Zeilen, dann Zustand und Antwort; Regeln der Hülle in Abschnitt 13.1. Kennungen über Neustarts sind durch `laden_ms` eindeutig (E1).
5. **Peer-Messung (offen, Plattformschicht):** Wie die Plattformschicht die Aufruferart aus Socket und gemessener Kennung bestimmt (Abschnitt 13.2), besonders `hub` gegen `agent` bei gleicher Kennung (Entwurf Halter, Nachtrag 3: pidfd und Cgroup der Hub-Unit), und die Named Pipes unter Windows. Ohne sie bleibt A92 am Nachweis allein hängen.
   **Restrisiko bis zur Messung (Befund B23, 21.11.; gilt für Schritt I, Pflicht vor Schritt II):** Die Stelle trennt die Aufruferart heute nur über den Socket (Abschnitt 13.2). Ob an einem Socket wirklich der Hub spricht und nicht ein anderer Prozess mit derselben Nutzer-Kennung, misst die Plattformschicht noch nicht. „Der Agent gibt nicht selbst frei“ (A92) hängt bis dahin an diesen drei Punkten, die der Vertrag schon festlegt:
   (a) Freigeben ist nur `mcp.entscheiden` der Art `mensch` und braucht den Nachweis `h1` (Abschnitt 6). Seinen Schlüssel lesen nur die Dienstkonten von Stelle und Brücke, die Datei liegt außerhalb des Einschlusses.
   (b) Die Sockets der Stelle liegen in einem Ordner 0700 außerhalb des Einschlusses (Abschnitt 13.2); `agent` hat keinen Socket.
   (c) Der Agent erreicht 127.0.0.1 des Rechners nicht und damit auch die Brücke nicht (Abschnitt 6, Voraussetzung; Gegenprobe S2 im Drehbuch).
   Was bleibt: Ein Prozess der Person außerhalb des Einschlusses kann sich als `hub` ausgeben. Er kann dann anfragen, einlösen und den Stand lesen, aber nie freigeben. Ein Einlösen gelingt nur für eine Anfrage, die ein Mensch mit gültigem Nachweis erteilt hat, für genau diesen `digest` und nur einmal. Ein Agent im Einschluss erreicht keinen der Sockets.
   Das gilt in der ersten Fassung als tragbar, weil dort auf einem Rechner nur eine Person arbeitet und die Prozesse der Person ohnehin der Person gehören. Vor Schritt II misst die Plattformschicht `hub` gegen `agent`; erst dann trägt A92 auch die Unterscheidung der Prozesse und nicht nur den Nachweis.
   **Unter Windows (Nachtrag 04.12.2026, Abschnitt 16.3):** `hub` ist dort ein eigenes Dienstkonto (`S-1-5-80-…`), nicht die Kennung der Person; die DACL von `stelle-hub` lässt die Person und jeden AppContainer nicht zu. Die Trennung `hub` gegen `agent` hängt dort an der SID, nicht an pid oder Cgroup (hergeleitet; gemessen wird sie im VM-Fall SW-V7). Solange es keinen Hub als Dienst gibt, hat `stelle-hub` unter Windows keine Pipe. Unter Linux und macOS bleibt dieser Punkt offen.
6. **Suche (Vertrag 5 und such-mcp):** Die Zeile des Starts und die Sperrzeile der Suche (Vertrag 5) teilen `sitzung` und `route`; so lässt sich eine Sperre dem Start zuordnen. Keine Frage an den Such-Server bleibt offen; die Zuordnung von `such-mcp` ist übernommen. alt: Überschrift und Satz nannten statt der Sache den Namen einer Spur.
7. **Weitere Vorgänge** folgen, sobald Halter und Oberfläche sie brauchen (`mcp.ausgefuehrt`).

## 13. Hülle um den Kern

Die Hülle ist unter Linux und macOS gebaut (`rust/crates/stelle/src/huelle.rs`), unter Windows nicht; dort endet `werkbank-stelle` mit Exit 78 `plattform_gesperrt` bis zum Bau nach Abschnitt 16. alt: „Gebaut wird die Hülle später.“ Dieser Abschnitt legt ihre Regeln fest; sie sind kein Fall des Kerns und stehen nicht in `faelle/`.

### 13.1 Reihenfolge: erst die Zeilen, dann Zustand und Antwort (E2)

1. Die Hülle liest die Uhr und ruft `entscheide`.
2. Hat das Ergebnis Zeilen, ergänzt die Hülle jede um `fassung` 2, `vorher` und `zeit` (aus `zeit_ms`) und schreibt sie **in einem Schreibaufruf** mit `sync` an die Datei `stelle-<JJJJ-MM>.jsonl` (über die Kette aus Vertrag 5).
3. **Unter der Sperre** prüft sie vor dem Schreiben, dass der sha256 der letzten Zeile der Datei gleich dem Wert ist, den sie sich gemerkt hat (beim Start aus der Datei gelesen, 64 Nullen bei fehlender oder leerer Datei; nach jedem Schreiben der neue Wert). Weicht er ab, schreibt sie nichts. Das ist der Schutz gegen einen zweiten Schreiber.
4. Erst nach dem erfolgreichen Schreiben übernimmt sie den neuen Zustand, merkt sich den neuen Hash und sendet die Antwort.
5. Scheitert Schritt 3 oder das Schreiben, bleibt der alte Zustand, es bleibt nichts Neues in der Datei (Vertrag 5: bei jedem Fehler unverändert), und die Antwort ist `{"ok":false,"code":"stelle.protokoll_fehler","grund":"Protokoll nicht schreibbar"}`. Der Aufrufer bekommt keine Freigabe (fail closed).
6. Ein Ereignis ohne Zeilen (etwa `erteilen`, `lesend`, `mcp.offene` ohne Ablauf) schreibt nichts und prüft nichts.

Folge: Hat jemand anderes die Kette verändert, scheitert jedes Ereignis mit Zeilen mit `stelle.protokoll_fehler`, bis die Stelle neu startet und den Stand liest. Die Stelle stoppt also lieber, als an eine fremd veränderte Kette anzuhängen.


**Nachtrag 17.12.2026 (Befund M3).** Der Kern entscheidet ein Ereignis im Zustand selbst (`stelle::entscheide_mit`) und gibt mit der Antwort einen Rückweg zurück: die alten Zähler und den alten Wert jedes geänderten Eintrags. Scheitert das Schreiben der Zeilen, nimmt die Hülle den Rückweg; der Zustand ist dann derselbe wie vor dem Ereignis, und keine Nonce ist verbraucht. Die Regel dieses Abschnitts gilt unverändert: Eine Antwort gibt es erst nach den Zeilen. `stelle::entscheide` bleibt als reine Form mit einer Kopie des Zustands für Fälle und Tests. alt: Jedes Ereignis kopierte den ganzen Zustand.
### 13.2 Ein Socket je Aufruferart

- Die Stelle bietet **je Aufruferart einen eigenen Unix-Socket** (`kern`, `hub`, `mensch`) in einem Ordner mit Modus 0700, außerhalb des Einschlusses. `takt` ist intern und hat keinen Socket; `agent` und `unbekannt` haben keinen.
- **Die Art folgt aus dem Socket und aus der gemessenen Kennung des Gegenübers.** Die Kennung muss zu der für diese Art eingetragenen passen (Installationskonfiguration). Passt sie nicht, übergibt die Hülle dem Kern die Art `unbekannt`, und der Kern lehnt ab und protokolliert (`stelle.aufrufer_nicht_erlaubt`). Ein Gegenüber mit der Kennung eines Agenten gilt als `agent`.
- Die Art folgt nie aus einem Feld des Rahmens. Wie die Kennung gemessen wird (pidfd, Cgroup), gehört zur Plattformschicht (Abschnitt 12, Punkt 5).
- **Unter Windows** bietet die Stelle je Art eine Named Pipe mit einer DACL nur für die eigene SID und die SIDs dieser Art. Die Messung des Gegenübers macht `peerkanal` aus dem impersonierten Token; Konto, DACL und Regeln stehen in Abschnitt 16.3. alt: „Die Messung des Gegenübers folgt der Plattformschicht.“
- **Die Brücke ist Client am Socket `mensch`.** Sie hält den Schlüssel von `h1`, stellt den Nachweis nur nach einem Klick des angemeldeten Menschen aus und ruft `mcp.offene` und `mcp.entscheiden`.

### 13.3 Rahmen

- Eine JSON-Zeile je Anfrage, genau `{"vorgang": <Name>, "eingabe": <Eingabe des Vorgangs>}`; eine JSON-Zeile je Antwort in RFC 8785; Zeilenende LF; höchstens 2 097 152 Byte je Zeile (Anfrage und Antwort).
- Die Hülle reicht `vorgang` und `eingabe` unverändert an den Kern und setzt Aufrufer und Zeit selbst.
- **Die Hülle liest den Rahmen streng (V, Befund B6 vom 23.11.2026).** Streng heißt: genau ein JSON-Objekt, UTF-8 ohne BOM, kein Text vor oder nach dem Objekt, kein Schlüssel zweimal auf irgendeiner Ebene, keine Zahl außerhalb von JSON (`NaN`, `Infinity`, `1e999`), kein abgeschnittenes oder nachlässiges JSON (kein Komma am Ende, keine einfachen Anführungszeichen, kein Kommentar). Das ist dieselbe Lesung, die der Kern für die Startdatei und für die Einstellungsdatei verwendet; die Stelle hat sie schon (`rust/crates/stelle/src/form.rs`, `objekt_lesen` und `schluessel_doppelt`), die Hülle nimmt genau diese Funktion. Grund: Ein Rahmen mit `argumente` zweimal verkürzt ein üblicher Leser auf den letzten Wert, und Oberfläche, Hub und Stelle können dann verschiedene Werte gesehen haben, obwohl der `digest` nur den Wert der Stelle bindet.
- Ein Rahmenfehler (kein JSON, nicht streng gelesen im Sinne des Punktes darüber, mehr als 2 MiB, andere Felder als die zwei, ein Vorgangsname, den der Kern nicht kennt) beantwortet die Hülle mit `stelle.eingabe_ungueltig` und schließt die Verbindung. Sie schreibt dazu **keine** Zeile, denn der Rahmen liefert keinen Wert, der sicher ins Protokoll darf. Das ist die zweite Ausnahme neben Stufe 0 von der Regel „jede Ablehnung steht im Protokoll“; die Hülle meldet sie im Betriebsprotokoll (stderr) mit Art und Anzahl, nie mit Inhalt.
- Eine Verbindung trägt beliebig viele Anfragen nacheinander. Die Hülle verarbeitet Ereignisse eines Zustands streng nacheinander.

## 14. Nachtrag 27.11.2026: Transport und Vorgänge `person.pseudonym` und `worker.anfordern` (Nr. 98)

Grundlage: Abschnitt 1 („Transportschicht“), Abschnitt 3, Abschnitt 13, Vertrag `peerkanal` Fassung 1 (`rust/spec/peerkanal/README.md`), Vertrag `dienst` Nachtrag „Kanal zur Stelle (L6, Nr. 98)“ und die Regeln DI-L6 und DI-L11 des Vertrags `dienst`. Wo dieser Abschnitt nichts sagt, gelten die Abschnitte 1 bis 13 unverändert. Der Kern bleibt rein: Alles mit Socket, Datei, Uhr und Zufall gehört der Hülle (Abschnitt 13).

### 14.1 Kanäle

1. **Je Aufruferart ein Kanal nach `peerkanal`** (Abschnitt 13.2 bleibt). Die Kanalnamen sind `stelle-kern`, `stelle-hub` und `stelle-mensch`. Unter Linux und macOS ist das der Unix-Socket `<ordner>/<name>.sock`, unter Windows die Named Pipe `\\.\pipe\<name>`. `takt` ist intern, `agent` und `unbekannt` haben keinen Kanal.
1a. **Kanal `stelle-brain-mensch`** (Nachtrag 16.12.2026, Entscheid des Orchestrators; `fassung2/pseudonym/README.md`). Unter Unix ist `brain_mensch` ein vierter, wahlweiser Schlüssel in `erlaubt` (Punkt 2), mit der uid eines eigenen Dienstkontos von `braind`. Nur mit ihm legt die Hülle den Kanal `stelle-brain-mensch` an (Punkt 3); fehlt er, gibt es den Kanal nicht, und keine Anfrage der Art `brain_mensch` erreicht die Stelle (fail closed). Gleicht eine uid von `brain_mensch` einer uid von `kern`, `hub` oder `mensch`, ist die Konfiguration ungültig (Exitcode 78). Grund: Ein Konto bekäme sonst beide Wege und umginge die Trennung durch `bm-`. Programm und Signatur von `braind` prüft `peerkanal` erst in einer späteren Fassung; bis dahin trägt allein das eigene Dienstkonto. Andere Schlüssel in `erlaubt` gibt es nicht. Unter Windows gibt es den Kanal nicht. Code: `huelle::KANAL_BRAIN_MENSCH`, `huelle/unix.rs` (`konfig_lesen`, `kanaele_anlegen`).
2. **Installationskonfiguration der Stelle** (eine Datei der Stelle, nicht die Einstellungsdatei von Vertrag 2): `{"fassung": 1, "ordner": "/abs/pfad", "erlaubt": {"kern": [<Erlaubnis>], "hub": [<Erlaubnis>], "mensch": [<Erlaubnis>]}, "einstellungen": "/abs/pfad", "schluessel_h1": "/abs/pfad", "protokoll": "/abs/pfad", "personenbezug": "/abs/pfad", "vorgabe": "/abs/pfad"}`, dazu unter Unix als einziger freier Schlüssel `"firmenvorgabe": "/abs/pfad"` (Punkt 2a). Eine Erlaubnis hat die Form von `peerkanal` (`{"uid": <Zahl>}` unter Unix ohne `gid`, `{"sid": "<SID>", "appcontainer_sid": null}` unter Windows). `ordner` gibt es nur unter Unix. Die Form ist geschlossen; jede Abweichung, ein fehlender Schlüssel oder eine leere Liste beendet den Start (Exitcode 78). Eine Erlaubnis mit einem AppContainer gibt es für keine Art. Unter Windows gilt die Form aus Abschnitt 16.4: fester Ort, kein `ordner`, eine leere Liste `hub` ist erlaubt, drei leere Listen sind die Startform.
2a. **Schlüssel `firmenvorgabe` und Schutz der Konfiguration** (Entscheid des Orchestrators, 05.12.2026; Abschnitt 4, „Stufe 16a an der Stelle“). Der Pfad nennt die Firmenvorgabe (unter Linux `/etc/werkbank/vorgabe/firmenvorgabe.json`, Vertrag `regelebenen`, OPEN 1). Die Hülle wertet ihn nur aus, wenn die Konfiguration selbst so geschützt ist wie die Vorgabe der Admins (`vorgabe`, Abschnitt 14.5): Sie liest die Konfiguration zuerst mit dem Leser der Vorgabe (`huelle::vorgabe::lesen`: jeder Ordner von `/` an und die Datei über Deskriptoren mit `O_NOFOLLOW`, Eigentümer root, im Prüfbau auch das eigene Konto, weder Gruppe noch andere dürfen schreiben). Besteht die Konfiguration das nicht, liest die Hülle sie wie bisher (`std::fs::read`), aber ein Schlüssel `firmenvorgabe` darin sperrt jeden Start mit Kunde. Grund: Ein Pfad aus einer schwächer geschützten Datei wäre eine Lockerung durch die Hintertür. Ohne den Schlüssel ändert sich nichts. Das Lesen gehört zum Unix-Teil der Hülle; unter Windows gibt es den Schlüssel nicht (Abschnitt 16.4), und es gilt ohne Firmenvorgabe die sichere Vorgabe: jeder Cloud-Start mit Kunde ist gesperrt. alt: „Die Form ist geschlossen“ ohne freien Schlüssel.
3. **Server.** Je Art `Server::anlegen` mit `erlaubt` dieser Art, `instanzen` 8, `hallo_frist` 2 s, `prozess_pflicht` true, unter Unix Modus 0600 im Ordner aus Punkt 2 (0700, Besitzer das Konto der Stelle, kein Link; `peerkanal`, Abschnitt „Server anlegen“). `pk.name_belegt` und `pk.ordner_rechte` beenden den Start mit Exitcode 74. Ein Kanal, der sich nicht anlegen lässt, lässt die Stelle nicht mit den anderen Kanälen laufen: Sie startet gar nicht. Unter Windows ist `prozess_pflicht` false (Abschnitt 16.3 Punkt 5).
3a. **Eigener Ordner für `stelle-brain-mensch`** (Nachtrag 17.12.2026, Entscheid des Orchestrators, 17.12.2026). Ein `braind`
   unter eigenem Dienstkonto erreicht den Ordner 0700 aus Punkt 3 nicht, denn `connect` braucht das Suchrecht auf den Ordner.
   Darum hat die Installationskonfiguration unter Linux und macOS (Nachtrag 18.12.2026; alt: „unter Linux“) den wahlweisen Schlüssel `"brain_mensch_ort": {"ordner": "/abs/pfad",
   "gruppe": <gid>}`, nur zusammen mit `erlaubt.brain_mensch`; `ordner` ist nicht der Ordner aus Punkt 2. `gruppe` ist eine
   eigene Gruppe des Dienstkontos von `braind`. Mit dem Schlüssel legt die Hülle den Kanal `stelle-brain-mensch` in diesem
   Ordner an, mit der ausdrücklichen Form von `peerkanal` (`ServerVorgabe::ordner_gruppe`, Fassung 2, Abschnitt „Ordner
   mit Gruppe“, Nachtrag 17.12.2026): Eigentümer das Konto der Stelle, Gruppe `gruppe`, Modus genau 2710, also setgid und
   für die Gruppe nur Durchqueren; der Socket genau 0660 mit der Gruppe des Ordners, per `lstat` vor `listen` geprüft. Weicht
   etwas ab, endet der Start mit `pk.ordner_rechte` (Exitcode 74). `gruppe` ist nie 0 (sonst `konfig_ungueltig`); die Gruppe
   enthält nur das Dienstkonto von `braind`. Die Hülle legt den Ordner nie an und ändert seine Rechte nie.
   Grund für das setgid-Bit: Unter Linux bekommt ein neuer Socket die Gruppe des Ordners nur mit diesem Bit, sonst die Gruppe
   des Servers, und `braind` bekäme `EACCES` (Messung L-2 von `peerkanal`, am 17.12.2026 erneut gemessen). Das ist keine
   Lockerung: Die Gruppe darf den Ordner nicht lesen, und den Socket erreicht nur ein Mitglied der Gruppe. Die Stelle prüft
   die uid jedes Clients weiter gegen `erlaubt.brain_mensch`. Die drei Kanäle aus Punkt 1 bleiben unverändert im Ordner 0700
   mit Socket 0600; die Vorgabe 0700 von `peerkanal` gilt für sie weiter. Ohne den Schlüssel liegt `stelle-brain-mensch` wie
   bisher im Ordner aus Punkt 2 und ist nur für das Konto der Stelle erreichbar. Unter macOS gilt die Form von `peerkanal`
   für dieses System (Nachtrag 18.12.2026, Folgebaustein zum Entscheid des Orchestrators vom 17.12.2026): Modus genau 0750,
   ohne setgid-Bit, weil dort ein neuer Socket die Gruppe des Ordners immer erbt; der Socket genau 0660 mit dieser Gruppe.
   `gruppe` ist unter macOS nie eine Gruppe, in der jedes Konto ist (12 `everyone`, 20 `staff`, 61 `localaccounts`);
   `peerkanal` weist sie beim Start mit `pk.vorgabe_ungueltig` ab (Exitcode 74). Jede andere Form, auch 2710, endet mit
   `pk.ordner_rechte`. Die Stelle führt keine eigene Liste dieser Gruppen. alt: „Unter macOS verlangt die Stelle die Form
   2710 ebenso; `peerkanal` nimmt sie dort nicht an, und der Start endet mit Exitcode 74 (fail closed). Die eigene Form von
   `peerkanal` für macOS (0750) nutzt die Stelle erst in einem Folgebaustein (Entscheid des Orchestrators, 17.12.2026).“ Unter
   Windows gibt es den Kanal nicht. alt: „Modus 0600 im Ordner aus Punkt 2“ galt
   auch für `stelle-brain-mensch`. Code: `huelle/unix.rs` (`konfig_lesen`, `kanaele_anlegen`).
3b. **Was `brain_mensch` darf** (Nachtrag 17.12.2026, Entscheid des Orchestrators, 17.12.2026). Neben `person.pseudonym`
   lässt der Kern `brain_mensch` die Vorgänge `mcp.anfragen`, `mcp.stand` und `mcp.einloesen` zu, wie Fassung 2,
   Abschnitt 3. Gebaut ist der Teil von Fassung 2, den diese Art braucht, nach dem Modell `fassung2/bau-faelle.mjs`: Eingabe
   mit `sitzung` `null` und `nachweis` und `nonce` (beide zusammen, `nonce` `^[0-9a-f]{32}$`), wahlweise `zweite_person`;
   Stufe 4.0 `stelle.server_nicht_erlaubt` für einen anderen Server als `brain`; Nachweis über `{"art":"mcp.handeln",
   "digest","nonce","sitzung"}` mit dem Pseudonym von `person`, sonst `stelle.nachweis_ungueltig`; jede Nonce nur einmal
   (`stelle.nonce_benutzt`; eine Nonce verfällt mit ihrem `bis_ms`, höchstens 262 144 gleichzeitig, sonst
   `stelle.anfragen_erschoepft`; höchstens 64 gültige Anfragen je Fenster, sonst `stelle.handeln_grenze`, Fassung 2,
   Abschnitt 5, Nachtrag M3 vom 17.12.2026); ohne Pflicht zur zweiten
   Person `ohne_freigabe` mit dem Menschen als `entscheidend`; mit `zweite_person: true` `offen`, und die Person der Anfrage
   erteilt nicht (`stelle.selbe_person`). Eine Anfrage gehört zur Art, die sie stellte: `mcp.stand` und `mcp.einloesen` einer
   anderen Art ergeben `stelle.anfrage_unbekannt`. Die Antworten auf eine Anfrage von `brain_mensch` tragen die vier Felder
   von Fassung 2 (`entscheidend`, `mitentscheidend`, `werkzeug`, `zweite_person`). Für `hub` ändert sich nichts; seine
   Antworten bleiben Byte für Byte die von Fassung 1. Nicht gebaut sind die Blöcke `stelle` und `mcp.<server>.zweite_person`
   der Einstellungen, Vier Augen, die Art `brain` und die Flutbegrenzung. Der Test `kern/mensch_tests.rs` spielt die Fälle
   `mensch-senkt-pflicht-aus`, `mensch-und-modell-gruende` und `mensch-senkt-pflicht-an` (dort mit dem Feld `zweite_person`
   statt der Einstellung) ohne die Schritte der Art `brain` nach und vergleicht Antwort und Zeile.
   **Ergänzt nach dem Sicherheitsreview** (Entscheid des Orchestrators, 17.12.2026):
   - **Eigener Schlüssel für `brain_mensch`.** Die Installationskonfiguration hat unter Unix den wahlweisen Schlüssel
     `schluessel_h1_bm` (absoluter Pfad, nur zusammen mit `erlaubt.brain_mensch`, ein anderer Pfad als `schluessel_h1`). Die
     Hülle liest die Datei wie `schluessel_h1` (einfache Datei, kein Link, eigenes Konto, 0600, 32 Byte); sind die Bytes
     dieselben wie in `schluessel_h1`, startet die Stelle nicht (`schluessel_ungueltig`). Die Herausforderung `mcp.handeln`
     von `brain_mensch` prüft die Stelle nur mit diesem Schlüssel, jeden Vorgang von `mensch` nur mit `schluessel_h1`.
     `braind` hält eine Kopie von `schluessel_h1_bm`, nie von `schluessel_h1`; die Brücke umgekehrt. Fehlt der Schlüssel,
     ergibt jedes `mcp.anfragen` von `brain_mensch` `stelle.nachweis_ungueltig` (fail closed). Grund: Ein Einbruch in
     `braind` darf keine Nachweise für `mcp.entscheidung` und die anderen Vorgänge von `mensch` ergeben. alt (Bau vom
     17.12.2026 vormittags): ein Schlüssel `schluessel_h1` für beide.
   - **Nachweis vor Sitzung und `lesend`.** Bei `brain_mensch` prüft die Stelle Nachweis und Nonce vor der Sitzung und vor
     `lesend`. Ohne gültigen Nachweis erfährt der Aufrufer nicht, ob eine Sitzung läuft oder ein Werkzeug lesend ist. Das
     Modell `fassung2/bau-faelle.mjs` folgt dieser Reihenfolge; kein sichtbarer Fall ändert sich.
   - **`zweite_person` vorerst nur mit Sitzung.** `zweite_person: true` mit `sitzung` `null` ergibt
     `stelle.eingabe_ungueltig`. Grund: Die Brücke liest in `mcp.offene` nur Einträge mit einer Sitzung; eine offene Anfrage
     ohne Sitzung leerte ihre ganze Liste. Nachtrag 17.12.2026 (Entscheid des Orchestrators): `dienst` liest `sitzung` `null`
     jetzt und lässt solche Einträge einzeln aus (Abschnitt 14.3). Die Sperre bleibt trotzdem, bis geregelt ist, wer eine
     Anfrage ohne Sitzung erteilt und wo die Oberfläche sie zeigt (Abschnitt 14.10). alt: „Die Sperre fällt, sobald `dienst`
     `sitzung` `null` liest.“
   - **Stufe 4.0 auch für `hub`.** `mcp.anfragen` des Hubs mit dem Server `brain` ergibt `stelle.server_nicht_erlaubt`
     (Fassung 2, Abschnitt 4.4). Kein sichtbarer Fall von Fassung 1 nutzt den Server `brain`; die Antworten des Hubs von
     Fassung 1 bleiben gleich.
   - **Nachweis mit Zeit und Rahmen** (Nachtrag 17.12.2026, N1 und N2). Der Kern baut die Herausforderung `mcp.handeln` mit
     `bis_ms`, `frist_ms`, `vorschau_sha256` und `zweite_person` (`stelle::herausforderung_handeln`) und nimmt den Nachweis nur
     im Fenster `jetzt < bis_ms ≤ jetzt + 60 000`, `bis_ms > max(laden_ms, kette_ms) + 60 000` an; `kette_ms` ist die Zeit der letzten Kettenzeile beim Start (Fassung 2, Abschnitt 5, Nachtrag
     17.12.2026). Ein vor einem Neustart angenommener Nachweis gilt danach nicht wieder.
   - **E6 ist noch nicht erfüllt.** Die Pflicht zur zweiten Person beim Senken kann eine Firma nicht einstellen, solange die
     Blöcke `stelle` und `mcp.<server>.zweite_person` der Einstellungen nicht gebaut sind; das Feld `zweite_person` setzt
     nur der Aufrufer, und `braind` setzt es nie.
4. **Die Art misst die Hülle, nie der Rahmen (V).** Die Art einer Verbindung ist die Art des Kanals, an dem sie angenommen wurde, und nur, wenn `peerkanal` die Kennung der Gegenseite gegen `erlaubt` dieser Art geprüft hat. Lässt `peerkanal` die Verbindung nicht durch, gibt es keine Verbindung und keinen Aufruf des Kerns. Die Hülle meldet die Ablehnung im Betriebsprotokoll (stderr) mit Art des Kanals, Code und Grund von `peerkanal`, nie mit einer Kennung, einem Namen oder einer pid. Vertrag 5 lässt `kanal.abgewiesen` mit `kanal` `stelle` in der Quelle `stelle` zu (Vertrag 5, Abschnitt 6.1); unter Windows schreibt die Hülle die Zeile (Abschnitt 16.3 Punkt 8), unter Unix bleibt es beim Betriebsprotokoll. alt: „Eine Zeile `kanal.abgewiesen` in der Kette (Vertrag 5) folgt, wenn Vertrag 5 sie für die Quelle `stelle` zulässt (Frage).“ Im Haken (peerkanal Stufe 7) bestätigt die Stelle sofort; die Unterscheidung `hub` gegen `agent` bei gleicher Kennung bleibt Abschnitt 12 Punkt 5 (Restrisiko B23).
5. **Der Rahmen** ist der von Abschnitt 13.3, unverändert: eine JSON-Zeile `{"vorgang", "eingabe"}`, streng gelesen, höchstens 2 097 152 Byte; eine Antwort je Anfrage in RFC 8785; Zeilenende LF. Eine Verbindung trägt beliebig viele Anfragen nacheinander. Liest die Hülle binnen 30 s kein ganzes LF-Zeilenende, schließt sie die Verbindung ohne Antwort und ohne Zeile.
6. **Reihenfolge.** Die Hülle verarbeitet die Ereignisse aller Kanäle über einen Zustand streng nacheinander (Abschnitt 13.3). Für jedes Ereignis gilt Abschnitt 13.1: erst die Zeilen mit `sync`, dann der Zustand, dann die Antwort. Scheitert das Schreiben, antwortet sie `stelle.protokoll_fehler`, und es gibt keine Freigabe.
7. **Takt.** Die Hülle ruft `ablauf.pruefen` als Art `takt` einmal je Sekunde und ohne Kanal.

### 14.2 Was die Gegenseite prüft

- **Die Stelle prüft den Dienst** über `erlaubt.kern` und `erlaubt.mensch`: die Kennung des Dienstkontos (uid oder SID), gemessen vom Kernel beim `connect`. Ein Pfad, ein Name und ein Feld des Rahmens zählen nie.
- **Der Dienst prüft die Stelle** als Client von `peerkanal` (`verbinden` mit `erwartet`, Vertrag `dienst` Nachtrag „Kanal zur Stelle“). Er sendet kein Nutzbyte, bevor die Kennung des Servers passt.
- **`braind` prüft die Stelle** (Nachtrag 17.12.2026, Entscheid des Orchestrators, 17.12.2026). Die erwartete uid der Stelle
  steht im eigenen Schlüssel `stelle.uid` der Konfiguration von `braind` (Vertrag `braind`, Abschnitt 10.2), nie im
  Eigentümer des Ordners. Gehört der Ordner des Kanals einem anderen Konto als dieser uid, ist `braind` stumm
  (`braind.stelle_stumm`) und sendet kein Byte. Die Stelle prüft die uid von `braind` weiter über `erlaubt.brain_mensch`.
  Den Nachweis für `mcp.anfragen` stellt `braind` mit seiner Kopie von `schluessel_h1_bm` aus (Abschnitt 14.1, Punkt 3b),
  nie mit dem Schlüssel der Brücke.
- Fällt eine der beiden Prüfungen, gibt es keine Verbindung. Kein Vorgang hat einen Weg ohne Prüfung, auch nicht im Prüfbau.

### 14.3 `mcp.offene` nennt die Sitzung

Die Antwort von `mcp.offene` trägt je Anfrage zusätzlich `sitzung` (die Kennung aus `mcp.anfragen`). Grund: Der Dienst gibt eine offene Anfrage nur dem Kern der Sitzung, zu der sie gehört (DI-L6 Punkt 3).

**Nachtrag 17.12.2026 (Entscheid des Orchestrators).** `sitzung` in `mcp.offene` ist eine Kennung oder `null`. `null` kommt nur bei einer Anfrage von `brain_mensch` vor, die ohne Sitzung gestellt wurde (Abschnitt 14.1, Punkt 3b). Der Dienst lässt solche Einträge einzeln aus; die übrigen Einträge bleiben, und eine Freigabe für einen ausgelassenen Eintrag ergibt `anfrage_unbekannt` (Vertrag `dienst`, DI-L6 „Freigabe im Lauf“, Punkt 3, Nachtrag zu `sitzung` `null`). Jede andere Form von `sitzung` macht die Antwort für den Dienst weiter ungültig. Solange `zweite_person: true` mit `sitzung` `null` abgelehnt wird (Abschnitt 14.10), steht ein solcher Eintrag nie in `mcp.offene`, denn eine Anfrage ohne zweite Person wartet nicht. alt: „trägt je Anfrage zusätzlich `sitzung` (die Kennung aus `mcp.anfragen`)“ galt nur für Kennungen. Die Fälle `offene-liste` und `offene-nur-der-mensch` ändern damit ihre Antworten (geänderte Erwartung); in Fassung 2 (`fassung2/faelle/`) ebenso `keine-sammelfreigabe`, `vier-augen-schreibaufruf`, `zweite-person-feld-bei-option-aus` und `zweite-person-senken`, nur um das Feld `sitzung`. Das Modell von Fassung 2 spielt im Gleichlauf auch `worker.anfordern` nach.

### 14.4 `person.pseudonym`

| Vorgang | Aufrufer | Eingabe (geschlossen) | Antwort bei Erfolg |
|---|---|---|---|
| `person.pseudonym` | `kern` | `{"kennung": <Kennung einer Person>}` | `{"ok":true,"ergebnis":"pseudonym","pseudonym":"ps_<32 hex>"}` |

- `kennung` hat die Form von Vertrag 9 Abschnitt 3; im Dienst ist sie `uid-<uid>` (Unix) oder `sid-<SID klein>` (Windows), nie ein Kontoname (Vertrag `dienst`, DI-L11 Punkt 4). Sonst `stelle.eingabe_ungueltig`.
- Die Hülle beantwortet den Vorgang aus dem Speicher von Vertrag 9 Abschnitt 4 (`oeffnen` beim Start, `person(kennung, zufall, jetzt_ms)` je Aufruf; der Zufall kommt vom Betriebssystem). Gebaut werden nur `oeffnen` und `person`, mit Ordner 0700, `schluessel.json`, `zuordnung.json`, Sperre und atomarem Ersetzen, jeder Zugriff über Deskriptoren. Text, Auskunft, Löschen, Wechsel und Abgleich fehlen in dieser Fassung. Der Kern sieht die Kennung nie. Ohne geöffneten Speicher startet die Stelle nicht (Vertrag 9).
- Ein Fehler des Speichers ergibt `stelle.person_fehler` und kein Pseudonym. Es gibt keinen Rückfall auf ein Pseudonym ohne Speicher.
- Eine Antwort ohne Fehler schreibt keine Zeile. Eine Ablehnung schreibt `vorgang.abgelehnt` (Abschnitt 7.3) mit `anfrage: null`.

### 14.5 `worker.anfordern`

Abschnitt 15.3 ändert Eingabe, Antwort, die Form von `modell` und die Stufe 4 dieses Vorgangs.

| Vorgang | Aufrufer | Eingabe (geschlossen) | Antwort bei Erfolg |
|---|---|---|---|
| `worker.anfordern` | `kern` | `{"sitzung", "rolle", "harness", "modell", "effort", "laufend"}` | `{"ok":true,"ergebnis":"frei","sitzung":…}` |

- `sitzung` ist die Kennung des Orchestrators (gestartet, Abschnitt 4), `rolle`, `harness` und `modell` sind Kennungen, `effort` ist eine Kennung, `laufend` ist die Zahl der laufenden Worker dieses Orchestrators, die der Dienst zählt (Ganzzahl 0 bis 1000). Die Stelle kennt kein Sitzungsende (Abschnitt 4) und nimmt den Wert darum vom Dienst, der als `kern` gemessen ist. Ein falscher Wert kommt nur vom Dienst des Nutzers, der Worker auch von Hand starten kann: Die Höchstzahl ist eine Betriebsgrenze, keine Sicherheitsgrenze.
- **Die Regeln kommen nur aus der Vorgabe der Admins** (`vorgabe` der Installationskonfiguration): `{"fassung": 1, "worker": {"hoechstzahl": <1..64>, "harness": [<Kennung>…], "modelle": [<Kennung>…], "effort": [<Kennung>…]}}`, geschlossen, jede Liste 1 bis 64 Einträge ohne Doppel, höchstens 65 536 Byte.
- **Prüfung der Vorgabe mit Deskriptoren** wie `lauf` für die Firmenvorgabe: von `/` abwärts jeder Ordner relativ zum vorigen mit `O_NOFOLLOW|O_DIRECTORY` geöffnet und mit `fstat` geprüft (Besitzer root, für Gruppe und andere nicht schreibbar, außer mit Sticky-Bit über dem letzten Ordner), die Datei mit `O_NOFOLLOW` geöffnet und mit `fstat` geprüft (gewöhnliche Datei, Besitzer root, für Gruppe und andere nicht schreibbar), dann gelesen. Kein Schritt prüft einen Pfadtext und öffnet danach. Im Prüfbau darf der Besitzer zusätzlich das eigene Konto sein, nie ein drittes.
- Die Hülle prüft die Vorgabe beim Start und gibt dem Kern die gelesenen Regeln oder „keine“. Fehlt die Vorgabe, ist sie unsicher oder ungültig, startet die Stelle trotzdem, und jedes `worker.anfordern` ergibt `stelle.vorgabe_fehlt`. Die Datei der Person (Vertrag 2) trägt keine Regel für Worker und wird dafür nie gelesen.
- **Stufe 4**, in dieser Reihenfolge: Regeln fehlen (`stelle.vorgabe_fehlt`); `sitzung` nicht gestartet (`stelle.sitzung_unbekannt`); `harness` nicht in `harness` (`stelle.harness_nicht_erlaubt`); `modell` nicht in `modelle` (`stelle.modell_nicht_erlaubt`); `effort` nicht in `effort` (`stelle.effort_nicht_erlaubt`); `laufend` nicht kleiner als `hoechstzahl` (`stelle.worker_hoechstzahl`). Sonst `frei`.
- `frei` schreibt keine Zeile; jede Ablehnung schreibt `vorgang.abgelehnt` mit `anfrage: null`. Was die Regeln nicht ausdrücklich erlauben, startet nicht (fail closed). Das ist Stufe 1.

### 14.6 Neue Codes (stehen in Abschnitt 8)

| Code | Grund (fest, ASCII) | Stufe |
|---|---|---|
| `stelle.person_fehler` | `Pseudonym nicht bildbar` | 4 (nur die Hülle) |
| `stelle.vorgabe_fehlt` | `Vorgabe fehlt oder unsicher` | 4 |
| `stelle.harness_nicht_erlaubt` | `Harness nicht erlaubt` | 4 |
| `stelle.modell_nicht_erlaubt` | `Modell nicht erlaubt` | 4 |
| `stelle.effort_nicht_erlaubt` | `Effort nicht erlaubt` | 4 |
| `stelle.worker_hoechstzahl` | `Hoechstzahl der Worker erreicht` | 4 |

### 14.7 Fälle (stehen in Abschnitt 9)

| Fall | Zeigt |
|---|---|
| `worker-frei`, `worker-gruende` | `worker.anfordern`: frei; jede Stufe der Prüfreihenfolge mit ihrem Code; Aufrufer außer `kern` |
| `worker-ohne-vorgabe` | ohne Regeln immer `stelle.vorgabe_fehlt`, auch für eine gültige Anfrage |
| `worker-hoechstzahl-grenzen` | `laufend` gleich `hoechstzahl` minus 1 ist frei, gleich `hoechstzahl` nicht |
| `offene-liste` (geändert) | `sitzung` je offener Anfrage |

Die Prüfung der Vorgabe, die Kanäle, die Peer-Prüfung und `person.pseudonym` sind Sache der Hülle. Sie stehen in Rust-Tests des Crates `stelle` (Abschnitt 13: kein Fall des Kerns).

### 14.8 Vertrag 5

Die Zeile `vorgang.abgelehnt` (Abschnitt 7.3) nennt in `vorgang` auch `person.pseudonym` und `worker.anfordern`. Vertrag 5 führt beide Namen in Abschnitt 6.8 (`rust/spec/protokollzeile/README.md`), und `kette pruefe` nimmt sie an.

### 14.9 Wer den Nachweis `h1` ausstellt (Nachtrag 27.11.2026)

Die Brücke von Abschnitt 6 ist für `mcp.entscheiden` der Dienst der Oberfläche (Vertrag `dienst`, Nachtrag „Kanal zur Stelle“, Punkt 17). Er stellt `h1` nur auf dem lokalen Weg aus, für das von `peerkanal` gemessene Konto und mit dem Pseudonym aus seiner Installationskonfiguration (`lauf.stelle.nachweis`); über `dienst.sock` gibt es keinen Nachweis. Herausforderung und HMAC stehen einmal in diesem Crate: `stelle::herausforderung` und `stelle::nachweis_h1` bilden, `PrueferH1` prüft. Der Schlüssel des Dienstes liegt in einer Datei mit Modus genau 0600 (`stelle::schluessel_h1`). Die Ansicht sendet keinen Nachweis mehr.

### 14.10 Offen

- Den Schlüssel `lauf.stelle` und die Meldezeile für `worker.anfordern` legt der Vertrag `dienst` fest (Nachtrag „Kanal zur Stelle (L6, Nr. 98)“). Die Seite von `lauf` fehlt noch. Wer `sitzung.starten` ruft, steht in Abschnitt 15.1.
- Stufe 2 von `worker.anfordern` (Projektentscheid, 27.11.2026): eine Rückfrage an einen Menschen im Inspektor, als Anfrage wie bei MCP mit Frist und Nachweis, und eine Regel in der Vorgabe, wann sie gilt. Sie ist nicht gebaut. alt bis 27.11.2026; seit dem Entscheid in Abschnitt 15 gibt es in diesem Weg keine menschliche Freigabe, Stufe 2 entfällt.
- Vom Speicher nach Vertrag 9 fehlen Text, Auskunft, Löschen, Wechsel und Abgleich.
- Anfrage ohne Sitzung (Nachtrag 17.12.2026, Entscheid des Orchestrators): Ungeregelt ist, wer eine Anfrage von `brain_mensch` ohne Sitzung erteilt und wo die Oberfläche sie zeigt. Bis das geregelt ist, bleibt `zweite_person: true` mit `sitzung: null` abgelehnt (`stelle.eingabe_ungueltig`, Abschnitt 14.1, Punkt 3b).
- Einrichtung für `brain_mensch` (Abschnitt 14.11): Die Schritte gehören in das Paket, sobald `braind` und die Stelle darin sind. Die Messung mit einem fremden Konto lief am 17.12.2026 mit Python-Sockets, nicht mit der Stelle und `braind`.

### 14.11 Einrichtung für `brain_mensch` (Nachtrag 17.12.2026)

Entscheid des Orchestrators, 17.12.2026: Die Einrichtung gehört in das Paket, sobald `braind` und die Stelle darin sind; Inhaber im Paket wird dann die Spur, die das Paket baut. Bis dahin legt dieser Abschnitt die Schritte und die Prüfungen fest. Er gilt nur unter Linux. Unter macOS endet der Start der Stelle mit `brain_mensch_ort` vorerst mit Exitcode 74, unter Windows gibt es den Kanal nicht (Abschnitt 14.1, Punkt 3a). Wer einrichtet, braucht root. Kein Schritt schreibt einen Schlüssel in eine Ausgabe, ein Protokoll oder eine Befehlszeile.
Nachtrag 18.12.2026: Der Abschnitt gilt unter Linux und macOS; die Unterschiede für macOS stehen bei den Schritten. alt: „Er gilt nur unter Linux. Unter macOS endet der Start der Stelle mit `brain_mensch_ort` vorerst mit Exitcode 74“.

**Schritte.**

1. **Konto und Gruppe von `braind`.** `braind` läuft unter einem eigenen Dienstkonto. Seine uid gleicht keiner uid aus `erlaubt.kern`, `erlaubt.hub` und `erlaubt.mensch`. Dazu kommt eine eigene Gruppe mit einer gid außer 0, deren einziges Mitglied dieses Konto ist.
2. **Ordner des Kanals.** Ein eigener Ordner, nicht der Ordner aus Punkt 2 von Abschnitt 14.1, als einfacher Ordner ohne Link. Eigentümer ist das Konto der Stelle, Gruppe die Gruppe aus Schritt 1, Modus genau 2710 unter Linux und genau 0750 unter macOS (kein setgid-Bit; die Gruppe ist dort nie 12, 20 oder 61; Nachtrag 18.12.2026). Jeder Ordner darüber muss für das Konto von `braind` durchquerbar sein, sonst scheitert `connect`. Die Stelle legt den Ordner nicht an und ändert seine Rechte nie.
3. **Schlüssel `h1` für `brain_mensch`.** 32 zufällige Bytes aus dem Zufall des Systems, neu erzeugt, nie aus `schluessel_h1` der Brücke abgeleitet und nie gleich diesem. Es gibt genau zwei Kopien mit denselben Bytes:
   - eine Kopie der Stelle mit Eigentümer Konto der Stelle;
   - eine Kopie von `braind` mit Eigentümer Dienstkonto von `braind`.

   Beide Dateien sind einfache Dateien ohne Link, mit Modus genau 0600. Die Brücke bekommt keine Kopie, `braind` keine Kopie von `schluessel_h1`.
4. **Installationskonfiguration der Stelle.** Sie bekommt drei Einträge:
   - `erlaubt.brain_mensch` mit der uid aus Schritt 1;
   - `brain_mensch_ort` mit `ordner` aus Schritt 2 und `gruppe` aus Schritt 1;
   - `schluessel_h1_bm` mit dem Pfad der Kopie der Stelle aus Schritt 3.
5. **Konfiguration von `braind`** (Vertrag `braind`, Abschnitt 10.2). Sie bekommt drei Einträge:
   - `stelle.kanal` ist `<ordner>/stelle-brain-mensch.sock` mit dem Ordner aus Schritt 2;
   - `stelle.uid` ist die uid des Kontos der Stelle;
   - `stelle.schluessel_h1_bm` ist der Pfad der Kopie von `braind` aus Schritt 3.
6. **Einstellungen.** Der Block `mcp` der Einstellungen (Vertrag 2) nennt den Server `brain`. Ohne ihn antwortet die Stelle auf jedes `mcp.anfragen` `stelle.server_unbekannt`.
7. **Start.** Erst die Stelle, dann `braind`.

**Was die Programme beim Start prüfen.**

| Prüfung | Wer | Folge, wenn sie fällt |
|---|---|---|
| Form der Konfiguration; `brain_mensch_ort` und `schluessel_h1_bm` nur mit `erlaubt.brain_mensch`; `gruppe` nicht 0; `ordner` anders als der Ordner aus Punkt 2; Pfad von `schluessel_h1_bm` anders als `schluessel_h1` | Stelle | Exitcode 78, `konfig_ungueltig` |
| uid von `brain_mensch` gleicht keiner anderen Art | Stelle | Exitcode 78 |
| Schlüsseldatei: einfache Datei, kein Link, eigenes Konto, 0600, 32 Byte; Bytes anders als `schluessel_h1` | Stelle | Exitcode 78, `schluessel_ungueltig` |
| Ordner: Eigentümer das eigene Konto, Gruppe `gruppe`, genau 2710 unter Linux, genau 0750 unter macOS; Socket genau 0660 mit dieser Gruppe (`lstat` vor `listen`) | Stelle über `peerkanal` | Exitcode 74, `pk.ordner_rechte` |
| unter macOS: `gruppe` ist nicht 12, 20 oder 61 | Stelle über `peerkanal` | Exitcode 74, `pk.vorgabe_ungueltig` |
| uid jedes Clients gegen `erlaubt.brain_mensch` | Stelle über `peerkanal` | keine Verbindung |
| Eigentümer des Ordners gleich `stelle.uid`; uid des Servers gleich `stelle.uid` | `braind` | `braind.stelle_stumm`, kein Byte geht hinaus |
| Schlüsseldatei wie bei der Stelle | `braind` | kein Nachweisgeber; `mcp.anfragen` bleibt stumm, der Start scheitert nicht |

**Was die Einrichtung selbst prüfen muss.** Kein Programm prüft die folgenden Punkte. Die Einrichtung prüft sie darum selbst und bricht sonst ab:

- Die Gruppe aus Schritt 1 hat genau ein Mitglied, das Dienstkonto von `braind`. Die Stelle prüft nur, dass die gid nicht 0 ist.
- Die beiden Kopien aus Schritt 3 sind gleich. Der Vergleich gibt nur gleich oder ungleich aus, nie einen Wert.
- Ein Konto außerhalb der Gruppe erreicht den Socket nicht: `connect` ergibt `EACCES`. Die Einrichtung prüft das mit einem Konto ohne die Gruppe.

**Messung 17.12.2026** (tart-VM `wb-test-ubuntu`, Ubuntu arm64, drei eigene Konten: Server, Mitglied der Gruppe, fremd; Python-Sockets statt der Programme, gemessen wird das Verhalten des Kernels). Der Server legt den Socket mit Modus 0660 im Ordner an:

| Ordner | Gruppe des Sockets | Mitglied der Gruppe | fremdes Konto |
|---|---|---|---|
| 2710 (die Form aus Punkt 3a) | die des Ordners | verbunden | `EACCES` |
| 0710 (ohne setgid) | die Hauptgruppe des Servers | `EACCES` | `EACCES` |
| 2711 (andere dürfen durchqueren) | die des Ordners | verbunden | `EACCES` |

Die Zeile 2711 zeigt: Auch wenn der Ordner ein Durchqueren zuließe, hält der Modus 0660 des Sockets ein fremdes Konto ab. Die Zeile 0710 bestätigt den Grund für das setgid-Bit.

**Abnahme.** `braind` holt über den Kanal ein Pseudonym (`person.pseudonym`). Ein `mcp.anfragen` mit einem Nachweis aus der Kopie von `braind` ergibt `ohne_freigabe` mit der Person als `entscheidend`. Derselbe Rahmen mit einem Nachweis aus `schluessel_h1` der Brücke ergibt `stelle.nachweis_ungueltig`. Der Test `die_echte_huelle_gibt_ein_pseudonym_ueber_brain_mensch` von `braind` spielt diese Abnahme mit der echten Hülle nach, aber unter einem einzigen Konto; die Trennung der Konten zeigt erst die Einrichtung.

## 15. Nachtrag 27.11.2026: Worker startet nur der Orchestrator

Grundlage ist der Entscheid des Betreibers vom 27.11.2026: Einen Worker startet der Orchestrator, nie ein Mensch. Die Ausgestaltung ist ein Entscheid des Orchestrators vom 27.11.2026: Der Agent im Einschluss fordert über den Meldeweg von `lauf` an; der Dienst fragt die Stelle; die Stelle entscheidet allein nach den Regeln der Admins, ohne menschliche Freigabe. Ein Worker bekommt nie eine Route höherer Klasse als sein Orchestrator und nie einen Kunden, den der Orchestrator nicht hat. Die Schnittstelle ist mit den Eigentümern von Dienst und `lauf` abgestimmt. Dieser Abschnitt ergänzt 14.5 und ändert ihn, wo er es sagt.

### 15.1 Wer `sitzung.starten` ruft

Bis zu diesem Nachtrag rief kein Programm `sitzung.starten`; nur Tests taten es. Die Stelle kannte darum keine Sitzung, und jedes `worker.anfordern` hätte `stelle.sitzung_unbekannt` ergeben.

- Der Dienst ruft `sitzung.starten` bei jedem `Starten` mit `lauf.stelle` über den Kanal `stelle-kern` (Abschnitt 14.1). Er ruft nach seiner eigenen Prüfreihe und vor dem Start von `lauf`, mit genau den Bytes der Startdatei, die er danach schreibt.
- Lehnt die Stelle ab, endet der Start mit `stelle_abgelehnt`. Fällt sie aus oder antwortet sie nicht in der Form, endet er mit `stelle_nicht_erreichbar` oder `stelle_antwort_ungueltig`. Es gibt nie einen Start ohne Antwort der Stelle. Die Gründe stehen im Vertrag `dienst`.
- Ohne `lauf.stelle` ruft der Dienst die Stelle nicht. Dann ergibt jedes `worker.anfordern` beim Dienst `stelle_nicht_erreichbar` (Vertrag `dienst`, Nachtrag „Kanal zur Stelle“, Punkt 10), es entsteht also kein Worker.

### 15.2 `sitzung.starten` mit Orchestrator und Zusage

| Vorgang | Aufrufer | Eingabe (geschlossen) | Antwort bei Erfolg |
|---|---|---|---|
| `sitzung.starten` | `kern` | `{"start", ("orchestrator"), ("zusage"), ("konto", "konto_id")}` | unverändert (Abschnitt 4) |

- `orchestrator` ist die Kennung einer gestarteten Sitzung, `zusage` eine Kennung `^zs-[0-9]{1,15}-[1-9][0-9]{0,9}$`. Beide sind Felder des Vorgangs, nicht der Start-Struktur. Der Vertrag `start` ändert sich nicht, und `lauf` liest keine Zusage.
- `zusage` ohne `orchestrator` ist `stelle.eingabe_ungueltig` (Stufe 3).
- **Stufe 4**, nach `start::pruefen` und `stelle.sitzung_vergeben`, in dieser Reihenfolge, nur wenn `orchestrator` steht:
  1. `zusage` fehlt, steht nicht im Zustand oder ist abgelaufen: `stelle.zusage_ungueltig`.
  2. Die Zusage gehört zu einem anderen Orchestrator, oder `harness`, `modell`, `effort`, `route` oder `kunde` der Startdatei gleicht nicht genau dem Wert der Zusage: `stelle.zusage_ungueltig`. Fehlt `effort` (Start-Struktur Fassung 1), gleicht es nicht.
  3. Sonst startet die Sitzung wie in Abschnitt 4. Der Zustand merkt für sie den Orchestrator, und die Zusage ist verbraucht.
- Eine Ablehnung verbraucht die Zusage nicht; sie gilt bis zu ihrer Frist. Jede Ablehnung ist `sitzung.abgelehnt` mit dem Code (Abschnitt 7.2). Die Zeile ändert sich nicht.
- **Grenze.** Lässt ein fehlerhafter Dienst `orchestrator` und `zusage` weg, ist es für die Stelle eine gewöhnliche Sitzung. Die Stelle bindet den Worker nur, wenn der Dienst ihn als Worker nennt. Die Gegenprobe `worker_ohne_frei` des Dienstes prüft die andere Seite.

### 15.3 `worker.anfordern`, geändert

| Vorgang | Aufrufer | Eingabe (geschlossen) | Antwort bei Erfolg |
|---|---|---|---|
| `worker.anfordern` | `kern` | `{"sitzung", "rolle", "harness", "modell", "effort", "laufend", "route", "kunde"}` | `{"ok":true,"ergebnis":"frei","sitzung":…,"zusage":…,"zusage_bis_ms":…}` |

- `route` und `kunde` sind genau die Werte, die der Dienst danach startet: Er baut die Start-Struktur des Workers aus der des Orchestrators (`route`, `kunde`, `ordner` und `projekt` gleich) und setzt `harness`, `modell` und `effort` aus der Meldezeile. `route` ist eine Kennung, `kunde` eine Kennung oder `null`.
- **`modell` hat die Form von `modell` aus Vertrag 1**: 1 bis 128 Zeichen aus `[A-Za-z0-9._:/@+-]`. Das gilt auch für die Liste `modelle` der Vorgabe. Grund: Echte Modellnamen wie `qwen3:8b` oder `claude-sonnet-5.5` sind keine Kennungen. Die Form von 14.5 (Kennung) gilt für `modell` nicht mehr.
- **Stufe 4**, in dieser Reihenfolge; sie ersetzt die Reihe von 14.5:
  1. Regeln fehlen: `stelle.vorgabe_fehlt`.
  2. `sitzung` nicht gestartet: `stelle.sitzung_unbekannt`.
  3. `sitzung` ist selbst ein Worker (gestartet mit `orchestrator`): `stelle.orchestrator_ist_worker`. Es gibt nur eine Ebene.
  4. `route` steht nicht in `routen` der Einstellungen: `stelle.route_unbekannt`.
  5. Die Klasse von `route` steht in `klassen` hinter der Klasse der Route des Orchestrators: `stelle.worker_klasse_hoeher`. Verglichen werden nur Positionen in `klassen` (Vertrag 2, die niedrigste zuerst). Gleiche oder niedrigere Klasse ist erlaubt.
  6. `kunde` ist nicht genau der Kunde des Orchestrators, auch `null` gegen einen Kunden oder ein Kunde gegen `null`: `stelle.worker_fremder_kunde`.
  7. `harness` nicht in `harness`: `stelle.harness_nicht_erlaubt`.
  8. `modell` nicht in `modelle`: `stelle.modell_nicht_erlaubt`.
  9. `effort` nicht in `effort`: `stelle.effort_nicht_erlaubt`.
  10. `laufend` nicht kleiner als `hoechstzahl`: `stelle.worker_hoechstzahl`. `laufend` zählt nur Worker, die laufen; ein abgebrochener oder nie gestarteter Worker-Start zählt nicht, und eine nicht eingelöste Zusage belegt keinen Platz. Den Wert `laufend` zählt der Dienst, die Stelle prüft nur die Zahl.
  11. Der Zähler der Zusagen steht bei 9 999 999 999: `stelle.zusagen_erschoepft` (wie `stelle.anfragen_erschoepft` in Abschnitt 4; nur in der Bibliothek geprüft, kein Fall).
  12. Sonst `frei`. Die Zusage bekommt die Kennung `zs-<laden_ms>-<n>`; n zählt ab 1, nur ausgestellte Zusagen zählen. Sie gilt bis `jetzt_ms + 30 000` (V). Der Zustand speichert Orchestrator, `harness`, `modell`, `effort`, `route` und `kunde`.
- `frei` schreibt weiter keine Zeile; jede Ablehnung schreibt `vorgang.abgelehnt` mit `anfrage: null`.
- **Fristen.** Stufe 1 (Abschnitt 5) entfernt abgelaufene Zusagen, ohne Zeile. Eine Zusage gilt, solange `jetzt_ms` kleiner als ihr Fristende ist. Ein Neustart verwirft alle Zusagen (E1), und ihre Kennungen tragen das neue `laden_ms`.
- Die Prüfung von Klasse und Kunde ist eine Sicherheitsgrenze, anders als die Höchstzahl (14.5). Darum prüft die Stelle sie bei `worker.anfordern` und bindet das Ergebnis mit der Zusage an den Start.

### 15.4 Neue Codes (stehen in Abschnitt 8)

| Code | Grund (fest, ASCII) | Stufe |
|---|---|---|
| `stelle.zusage_ungueltig` | `Zusage fehlt oder passt nicht` | 4 |
| `stelle.orchestrator_ist_worker` | `Orchestrator ist selbst ein Worker` | 4 |
| `stelle.route_unbekannt` | `Route unbekannt` | 4 |
| `stelle.worker_klasse_hoeher` | `Klasse hoeher als beim Orchestrator` | 4 |
| `stelle.worker_fremder_kunde` | `Kunde weicht vom Orchestrator ab` | 4 |
| `stelle.zusagen_erschoepft` | `Zusagen erschoepft, Neustart noetig` | 4 (nur in der Bibliothek geprüft, kein Fall) |

### 15.5 Fälle (stehen in Abschnitt 9)

| Fall | Zeigt |
|---|---|
| `worker-frei`, `worker-gruende` (geändert) | `frei` mit Zusage und Frist; jede Stufe von 15.3 mit ihrem Code |
| `worker-klasse` | gleiche und niedrigere Klasse frei, höhere `stelle.worker_klasse_hoeher`; eine lokale Route höherer Klasse ebenso |
| `worker-kunde` | gleicher Kunde und beide `null` frei; anderer Kunde, `null` gegen Kunde und Kunde gegen `null` abgelehnt |
| `worker-nur-eine-ebene` | ein gestarteter Worker fordert an: `stelle.orchestrator_ist_worker` |
| `worker-modellname` | `qwen3:8b` und `claude-sonnet-5.5` als `modell` sind gültig; ein Leerzeichen ist `stelle.eingabe_ungueltig` |
| `worker-start-mit-zusage` | Start mit passender Zusage, danach ist sie verbraucht (zweiter Start `stelle.zusage_ungueltig`) |
| `worker-start-zusage-gruende` | ohne Zusage, unbekannt, abgelaufen (Frist genau erreicht), fremder Orchestrator, je ein abweichendes Feld, `effort` fehlt, `zusage` ohne `orchestrator` |
| `worker-zusage-neustart` | nach einem Neustart ist eine alte Zusage `stelle.zusage_ungueltig` |

Gegenproben für den Mutationslauf: `klasse_nicht_geprueft`, `kunde_nicht_geprueft`, `zusage_optional` (Start mit `orchestrator` ohne Zusage gelingt), `zusage_zweimal`, `zusage_ohne_frist`, `zusage_feld_ungeprueft` (je Feld). Jede muss einen roten Fall ergeben.

### 15.6 Offen

- Die Zeile `sitzung.gestartet` nennt den Orchestrator nicht. Ob sie es soll, entscheidet Vertrag 5 mit dem Inspektor; bis dahin ändert sich die Zeile nicht.
- Der Dienst baut den Aufruf von 15.1 und die Felder von 15.2 und 15.3 (Vertrag `dienst`). Die Meldezeile muss `modell` in der Form von 15.3 zulassen.
- Befund aus dem Bau (27.11.2026): `effort` von `worker.anfordern` ist eine Kennung, nie `null`, und ein fehlendes `effort` gleicht nach 15.2 nie. Ein Worker startet darum nur mit einer Startdatei der Fassung 2 (Vertrag 1) mit genau diesem `effort`, und nur mit Einstellungen, deren Block `effort` (Vertrag 2) den Wert für Harness, Klasse und Modell erlaubt. Die Fälle von 15.5 haben dafür Einstellungen mit einem Block `effort` und einer dritten Route `cloud-offen` der Klasse `oeffentlich`. Beide Vergleichsmodelle rechnen eine Startdatei der Fassung 2 nur für gültige Starts mit Effort nach (`name` und `fortsetzung_von` `null`); jede andere bricht das Skript ab, statt eine Erwartung zu raten. Die Prüfung im Bau macht das Crate `start`.
- Befund aus dem Bau (27.11.2026): `bau-faelle.mjs` hat jetzt den Schalter `--pruefen` wie `fassung2/bau-faelle.mjs` (im Speicher erzeugen, nichts schreiben, Byte für Byte mit `faelle/` vergleichen).

## 16. Nachtrag 04.12.2026: Stelle unter Windows (S-W1)

Herkunft: Entscheid des Orchestrators, 04.12.2026. Die Stelle läuft unter Windows als eigener Prozess; sie ist Pilotpfad, weil Abschnitt 15 („Worker startet nur der Orchestrator“) vor dem Pilot stehen muss. Dieser Nachtrag ist Vertragstext und Bauvorlage für die Hülle unter Windows (S-W2) und den Client im Dienst (S-W3). Gebaut ist nichts davon. Wo dieser Abschnitt nichts sagt, gelten die Abschnitte 1 bis 15 unverändert; der Kern ändert sich nicht, kein Fall in `faelle/` und `fassung2/faelle/` ändert sich.
Kleine und mittlere Fragen entscheidet dieser Nachtrag als „Entscheid des Vertragsinhabers, 04.12.2026“, je mit Grund. Fragen mit verschieden großer Wirkung stehen in 16.13 als Fragen an den Orchestrator, je mit Empfehlung.

**Bedrohung, an der jede Wahl gemessen wird.** Ein Agent im Einschluss (AppContainer mit Job) und ein Prozess der Person außerhalb des Einschlusses dürfen (a) nichts freigeben, (b) die Kette der Quelle `stelle` nicht verändern und (c) den Schlüssel von `h1` nicht lesen. Dazu darf (d) ein Agent keinen Vorgang der Stelle aufrufen (Abschnitt 3: `agent` darf nichts).

### 16.1 Bestand (gelesen am Quelltext, 04.12.2026)

**Stand 18.12.2026 (Richtigstellung des Vertragsinhabers).** Die Liste unten ist der Bestand vor dem Bau und gilt nicht mehr als
Beschreibung des Codes. Gebaut sind: das Programm als Dienst `wb-stelle` (`main` unter `cfg(windows)` ruft
`stelle::sys::windows::programm`, Abschnitt 16.8), seine Lieferung in der MSI (`rust/paket/windows-x64/lieferumfang.txt`, Zeile
`dienst lib/werkbank-stelle.exe`) und der Ordner mit `stelle.json` in der Startform durch `wb-plattform --einrichten` (16.5). Nicht
gebaut sind: der Befehl `wb stelle einrichten` (16.12; endet weiter mit rc 69 `wb.baustein_fehlt`) und der Schlüssel `h1` unter
Windows (`schluessel_h1` gibt außerhalb von Unix `None`, `rust/crates/stelle/src/lib.rs`); darum endet eine Freigabe über den Dienst
unter Windows weiter mit `schluessel_fehlt`. alt: Die Liste galt ohne diesen Satz als Stand.

- **Programm.** `werkbank-stelle` endet unter Windows sofort mit Exit 78 und dem Grund `plattform_gesperrt` (`rust/crates/stelle/src/bin/werkbank-stelle.rs`, `main` unter `cfg(not(unix))`). Das Paket nennt den Baustein als fehlend: `wb stelle einrichten` endet mit rc 69 `wb.baustein_fehlt` (`rust/spec/paket/README.md`, Abschnitt „Das Programm wb unter Windows“), und `rust/paket/windows-x64/lieferumfang.txt` führt `werkbank-stelle` nur im Kommentar.
- **Kern.** `kern`, `form`, `worker`, `zeile`, `pruefer`, `code`, `einstellungen` und `start` des Crates `stelle` haben kein `cfg(unix)`. Sie bauen für Windows mit, weil `wb-dienst` das Crate nutzt (`herausforderung`, `nachweis_h1`, `PrueferH1`). Das ist aus den Abhängigkeiten hergeleitet; ein eigener Kreuzbau des Crates ist nicht gemessen.
- **Hülle.** `huelle` mit `personen` und `vorgabe` steht ganz unter `cfg(unix)` (`rust/crates/stelle/src/lib.rs`). Gründe im Code: `rustix` (`openat` mit `O_NOFOLLOW`, `fstat`, `geteuid`, `fsync`, `renameat`, `unlinkat`), die Modusregeln 0600, 0700 und `& 0o077`, `peerkanal::UnixOrt` mit dem Ordner der Sockets, der Abstieg von `/` für die Vorgabe, `/dev/urandom` für den Zufall des Speichers von Vertrag 9. `schluessel_h1` gibt unter Windows immer `None` (`rust/crates/stelle/src/lib.rs`), darum endet im Dienst jede Freigabe unter Windows mit `schluessel_fehlt` (Vertrag `dienst`, Nachtrag „Kanal zur Stelle“, Punkt 17).
- **Kette.** `formate::kette` baut unter Windows: Die Sperre ist `std::fs::File::lock` (`LockFileEx`), `sync_data` ist unter Windows `FlushFileBuffers` (gelesen in der Standardbibliothek von Rust 1.99.1, `sys/fs/windows.rs`: `datasync` ruft `fsync`, `fsync` ruft `FlushFileBuffers`). Nur das Löschen einer eben angelegten Datei nach einem Schreibfehler hat unter Windows keine Form über den Griff; dort ruft `formate` `fs::remove_file` mit dem Namen (`rust/crates/formate/src/kette/monate.rs`). Eine neue Datei bekommt unter Windows keine eigene Liste; Vertrag 5 nennt „Rechte der neuen Datei unter Windows“ als offen (`rust/spec/protokollzeile/README.md`, Abschnitt 7).
- **Test des Dienstes.** Die Tests des Kanals zur Stelle im Dienst stehen unter `cfg(unix)` (`rust/crates/dienst/src/stelle/tests.rs`, Zeile 1).

### 16.2 Prozess, Konto und Lebensdauer

**Festlegung (Entscheid des Vertragsinhabers, 04.12.2026).** Unter Windows ist die Stelle der Windows-Dienst `wb-stelle` unter dem virtuellen Konto `NT SERVICE\wb-stelle` auf dem Rahmen `dienstrahmen`, mit dem Einstieg ohne Pipe des Rahmens (`dienstrahmen::sys::starten_frei`), wie der Halter (Halter-Vertrag, Abschnitt 2.2a, „Dienstlauf“). Ihre Pipes kommen aus `peerkanal` (16.3).

- **Wer startet.** Nur der Dienststeuerungs-Manager. Start automatisch, ohne Abhängigkeit. Startet etwas anderes das Programm, endet es mit 69 (16.8).
- **Lebensdauer.** Der Dienst läuft, solange der Rechner läuft, für alle Sitzungen aller Anmeldungen. Ein Neustart des Dienstes ist ein Neustart der Stelle: Alle Sitzungen, Anfragen und Zusagen werden ungültig (E1, Abschnitt 1). Wiederanlauf nur nach einem Absturz, nach 5 s, höchstens dreimal am Tag; ein Exit 74 oder 78 ist ein Fehler der Lage und startet nicht neu (Rahmenwerte wie beim Halter).
- **Rechte.** `RequiredPrivileges` nur `SeChangeNotifyPrivilege`. Grund: Die Messung der Gegenseite impersoniert erst nach dem ersten Lesen und nur auf der Stufe Identifikation; das gelang dem Halter mit genau diesem Recht in 100 von 100 Verbindungen (Vertrag `peerkanal`, Abschnitt „Messung durch einen Dienst unter `NT SERVICE`“, gemessen 03.12.2026).
- **Speicherabbild.** Die Stelle hält ein Geheimnis (Schlüssel `h1`, Schlüssel des Speichers von Vertrag 9). Darum gilt `winsys::kernabbild_abschirmen` mit `DumpCount` 0 unter `LocalDumps\werkbank-stelle.exe` (Zusage W15 des Vertrags `windows-einschluss`); eine Ablehnung endet mit Exit 5.

**Grund aus der Bedrohung.** Ein Prozess unter dem Konto der Person, etwa ein Kind von `wb-dienst`, verfehlt (a) bis (c): Jeder Prozess der Person außerhalb des Einschlusses öffnet einen anderen Prozess derselben Person mit vollen Rechten (hergeleitet, Halter-Vertrag, Abschnitt 2.2), liest also den Schlüssel aus dem Speicher, ändert den Zustand und schreibt jede Datei der Person, auch die Kette. Ein Dienst unter eigenem virtuellem Konto ist für die Person nicht zu öffnen (gemessen 18.11.2026: `OpenProcess` der Person gegen einen Dienst unter `NT SERVICE` scheitert mit Fehler 5), und seine Ordner gehören ihm (16.5). `LocalSystem` ist verworfen, weil die Stelle kein Recht über ihr eigenes Konto hinaus braucht. Ein Kind des Plattformdienstes ist verworfen, weil es Lebensdauer und Rechte zweier Dienste koppelte.

### 16.3 Kanäle, Arten und Erlaubnisse

1. **Pipes.** Je Art mit Erlaubnis eine Named Pipe `\\.\pipe\stelle-kern`, `\\.\pipe\stelle-hub`, `\\.\pipe\stelle-mensch` (Abschnitt 14.1 Punkt 1). Ohne Erlaubnis einer Art entsteht ihre Pipe nicht; das gilt unter Windows nur für `hub` (Punkt 3) und für die Startform (16.4).
2. **Wer welche Art ist (Entscheid des Vertragsinhabers, 04.12.2026).**

   | Art | Konto unter Windows | Form der SID | Grund |
   |---|---|---|---|
   | `kern` | die Person, unter deren Konto `wb-dienst` läuft | `S-1-5-21-…` oder `S-1-12-1-…` (Halter-Vertrag 2.2a, `konten`) | `wb-dienst` läuft unter Windows als die Person, nicht als Systemdienst (Vertrag `dienst`, Abschnitt 16 Punkt 10) |
   | `mensch` | dieselbe Person | wie `kern`, genau dieselbe SID | Brücke der Freigabe ist der Dienst der Oberfläche (Abschnitt 14.9), also wieder `wb-dienst` |
   | `hub` | das Dienstkonto des MCP-Hubs, wenn es eines gibt | `S-1-5-80-` und fünf Zahlen | der Hub läuft als eigener Dienst (Halter-Vertrag 2.2a, Rolle `hub`) |
   | `agent`, `unbekannt`, `takt` | keine Pipe | – | Abschnitt 14.1 Punkt 1 |

   Eine Fassung der Stelle bedient unter Windows **genau eine Person**: `kern` und `mensch` nennen je genau eine SID, und es ist dieselbe. Grund: Die Stelle bindet eine Sitzung nicht an das Konto, das sie gestartet hat. Bei zwei Personen sähe jede über `mcp.offene` die offenen Anfragen der anderen und könnte über `stelle-kern` Worker für deren Sitzungen anfordern. Mehrere Personen je Rechner sind Frage F2 (16.13).
3. **Der Hub unter Windows.** Einen MCP-Hub als Dienst gibt es noch nicht. Darum darf unter Windows `erlaubt.hub` leer sein; dann legt die Stelle `stelle-hub` nicht an, und `mcp.anfragen`, `mcp.einloesen` und `mcp.stand` erreicht niemand (fail closed). alt (Abschnitt 14.1 Punkt 2, gilt unter Unix weiter): „eine leere Liste beendet den Start“.
4. **Server.** Je Pipe `Server::anlegen` mit `erlaubt` dieser Art, `instanzen` 8, `hallo_frist` 2 s, `job` keiner, `unix` keiner (Abschnitt 14.1 Punkt 3). Die Sicherheitsbeschreibung setzt `peerkanal` (Abschnitt „Server anlegen“): Besitzer die SID von `NT SERVICE\wb-stelle`, `D:P`, eine ACE `0x0012019F` für die eigene SID und je erlaubter SID eine ACE `0x0012019B`, keine Package-SID, also kein Label. Beispiel `stelle-kern`: `O:<stelle>D:P(A;;0x12019F;;;<stelle>)(A;;0x12019B;;;<person>)`. `PIPE_REJECT_REMOTE_CLIENTS` und `FILE_FLAG_FIRST_PIPE_INSTANCE` gelten wie in `peerkanal`.
5. **`prozess_pflicht` ist unter Windows `false` (Entscheid des Vertragsinhabers, 04.12.2026).** alt (Abschnitt 14.1 Punkt 3, gilt unter Unix weiter): `prozess_pflicht` true. Grund: Ein Dienst unter `NT SERVICE` darf den Prozess der Person nicht öffnen (Vertrag `peerkanal`, gemessen 18.11.2026); mit `true` wiese `peerkanal` darum jede Verbindung von `wb-dienst` mit `pk.prozess_nicht_offen` ab. Die Stelle nutzt pid und Startzeit nicht. Was `peerkanal` unter Windows dann misst und prüft: die SID aus dem impersonierten Token (`TokenUser`, gemessen 100 von 100), die Package-SID (`TokenAppContainerSid`) und Restricting SIDs (`IsTokenRestricted`), in der Reihenfolge `pk.eingeschraenkt`, `pk.sid_nicht_erlaubt`, `pk.appcontainer_falsch`. `startzeit` ist `null`, die Prüfung auf einen gewechselten Prozess entfällt.
6. **AppContainer.** Ein Agent kommt an zwei Sperren nicht vorbei. Erstens die DACL: Sie hat keine ACE für eine Package-SID und keine für `S-1-15-2-1`; ein AppContainer bekommt an dieser Pipe Fehler 5, also `pk.zugriff_verweigert` beim Client, und `peerkanal` sieht keine Verbindung (hergeleitet aus der DACL und Vertrag `peerkanal`, „Was der Server nicht sieht“; gemessen wird es in SW-V4). Zweitens die Liste: Jede Erlaubnis hat `appcontainer_sid` `null` (Abschnitt 14.1 Punkt 2), ein Token mit Package-SID ist also `pk.appcontainer_falsch`, auch wenn die DACL ihn durchließe.
7. **Die Art misst die Hülle (Abschnitt 14.1 Punkt 4, unverändert).** Die Art einer Verbindung ist die Art der Pipe, an der `peerkanal` sie nach der Prüfung gegen `erlaubt` angenommen hat. Ein Feld des Rahmens, der Name, den der Client nennt, oder eine pid zählen nie.
8. **Abweisungen.** Die Frage aus Abschnitt 14.1 Punkt 4 ist beantwortet: Vertrag 5, Abschnitt 6.1 lässt `kanal.abgewiesen` mit `kanal` `stelle` in der Quelle `stelle` zu. Unter Windows schreibt die Hülle für jedes Ereignis aus `bei_abweisung` eine Zeile `kanal.abgewiesen` mit `kanal` `stelle`, `route` `null` und `sitzung` `null` (Entscheid des Vertragsinhabers, 04.12.2026). Sie geht als Ereignis durch die Schleife und folgt Abschnitt 13.1; scheitert das Schreiben, bleibt nur das Ereignis im Protokoll des Systems (16.8). Was die DACL schon abweist, erreicht die Stelle nicht und steht nirgends (Vertrag `peerkanal`, „Was der Server nicht sieht“). Unter Unix bleibt es bis zu einem eigenen Auftrag beim Betriebsprotokoll.
9. **Restgrenze (hergeleitet).** Ein Prozess der Person außerhalb des Einschlusses hat dieselbe SID wie `wb-dienst` und erreicht `stelle-kern` und `stelle-mensch` wie der Dienst. Er kann also `sitzung.starten`, `worker.anfordern` und `person.pseudonym` rufen und `mcp.offene` lesen, wie unter Unix ein Prozess mit der uid der Person (Abschnitt 12 Punkt 5). Er kann nie freigeben: Dazu fehlt ihm der Schlüssel (16.5), und unter Windows stellt niemand `h1` aus (Frage F1). Er kann nie einlösen, weil `stelle-hub` nur das Dienstkonto des Hubs annimmt. Er erreicht die Kette nicht. Ein Agent im Einschluss erreicht keine Pipe (Punkt 6).

### 16.4 Installationskonfiguration unter Windows

Abschnitt 14.1 Punkt 2 nennt die Form; unter Windows gilt sie mit diesen Regeln (Entscheid des Vertragsinhabers, 04.12.2026). Jede Verletzung beendet den Start mit Exit 78 und dem Grund `konfig_ungueltig`, wie unter Unix.

- **Ort.** Die Datei ist `%ProgramData%\agent-workbench\stelle\stelle.json`, mit `winsys::programmdaten` bestimmt. Das Programm nimmt unter Windows kein Argument und keinen anderen Pfad an. alt (Unix, gilt dort weiter): `werkbank-stelle --konfig <pfad>`. Grund: Der Dienst hat eine Datei; ein Pfad im Aufruf wäre eine zweite Quelle, und eine feste Stelle unter der Ebene der Administratoren prüft `winsys` am Griff (16.5).
- **Lesen.** Streng wie jeder Rahmen (Abschnitt 13.3: ein Objekt, UTF-8 ohne BOM, kein Schlüssel doppelt, kein Rest), höchstens 65 536 Byte.
- **Schlüssel.** Genau `fassung`, `erlaubt`, `einstellungen`, `schluessel_h1`, `protokoll`, `personenbezug`, `vorgabe`. `ordner` gibt es unter Windows nicht; steht er da, ist die Datei ungültig. `fassung` ist die Ganzzahl 1 (`1.0` ist keine).
- **`erlaubt`.** Genau `kern`, `hub` und `mensch`, je eine Liste von Erlaubnissen in der Form von `peerkanal`, `{"sid": <SID>, "appcontainer_sid": null}`, genau diese zwei Schlüssel. `appcontainer_sid` ist immer `null`. Eine Erlaubnis `{"uid": …}` ist ungültig. Die SIDs von `kern` und `mensch` sind SIDs einer Person (`^S-1-5-21-` oder `^S-1-12-1-` mit genau vier Teilzahlen); die von `hub` sind virtuelle Dienstkonten (`^S-1-5-80-` mit genau fünf Teilzahlen). Jede Teilzahl hat 1 bis 10 Ziffern ohne führende Null außer `0` und ist höchstens 4294967295. Keine SID steht zweimal in einer Liste; `hub` nennt nie die eigene SID (`peerkanal::Sid::dienst("wb-stelle")`). `kern` und `mensch` haben je genau einen Eintrag mit derselben SID (16.3 Punkt 2); `hub` hat 0 bis 64 Einträge.
- **Startform.** Sind alle drei Listen leer, ist das die Startform: gültig, die Stelle lädt alles, legt aber keine Pipe an, schreibt einmal die Warnung `stelle.unkonfiguriert: Startkonfiguration, bedient niemanden` (16.8) und wartet bis zum Stopp. Jede andere leere Liste außer `hub` ist ungültig. Grund: Der Installer legt die Datei an, bevor eine Person eingetragen ist; das Muster ist die Startform des Halters (Halter-Vertrag 2.2a, „Startform“).
- **Pfade.** Jeder der fünf Pfade hat die Form von `winsys::windows_pfad` (Laufwerksbuchstabe, Doppelpunkt, Rückstrich, mindestens ein Segment; kein UNC, kein Gerätepfad, kein Datenstrom, kein Gerätename, kein Segment `.` oder `..`, höchstens 1024 Byte). Keine zwei Pfade nennen denselben Ort (`winpfad::pfad_gleich`). Die Lage der Pfade (unter welchem Ordner) prüft nicht das Lesen, sondern der Start am Griff (16.5).
- **Ergebnis des Lesens.** Die Listen je Art und die Pipes, die entstehen: `stelle-kern`, `stelle-hub` (nur mit Eintrag) und `stelle-mensch`, in dieser Reihenfolge; in der Startform keine.

Beispiel (eine Person, kein Hub; die Person-SID ist ein Beispielwert):

```json
{"fassung": 1,
 "erlaubt": {"kern": [{"sid": "S-1-5-21-1000-1000-1000-1001", "appcontainer_sid": null}], "hub": [],
             "mensch": [{"sid": "S-1-5-21-1000-1000-1000-1001", "appcontainer_sid": null}]},
 "einstellungen": "C:\\ProgramData\\agent-workbench\\stelle\\einstellungen.json",
 "schluessel_h1": "C:\\ProgramData\\agent-workbench\\stelle\\geheim\\h1",
 "protokoll": "C:\\ProgramData\\agent-workbench\\stelle\\protokoll",
 "personenbezug": "C:\\ProgramData\\agent-workbench\\stelle\\personen",
 "vorgabe": "C:\\ProgramData\\agent-workbench\\stelle\\vorgabe.json"}
```

Die Fälle stehen in `faelle-windows/konfig.json` (16.9).

### 16.5 Ordner, Dateien und ihre Zugriffslisten

Unter Windows tritt die Prüfung der Zugriffsliste am offenen Griff an die Stelle von Modus und uid, wie für die Schlüsseldatei des Modellwegs (Vertrag `modellweg`, 17a.7) und für `halter.json` (Halter-Vertrag 2.2a). Jeder Eintrag wird ohne Folgen eines Reparse-Punkts geöffnet und mit `winsys::nicht_umgelenkt` am selben Griff geprüft; erst dann liest die Stelle ein Byte. Kein Schritt prüft einen Pfadtext und öffnet danach. Die Regeln heißen wie die Funktionen von `winsys` (`rust/crates/winsys/src/liste.rs`); `kette_datei` ist neu.

| Eintrag | Regel | legt an | Fehler beim Start |
|---|---|---|---|
| `%ProgramData%\agent-workbench` | `eltern` (`winsys::eltern_oeffnen`: Besitzer Administratoren oder `SYSTEM`, kein anderes Konto darf löschen, umbenennen, Liste oder Besitzer ändern) | MSI | 78 `konfig_unsicher` |
| `…\stelle` (Ordner) | `verwaltet_ordner`, Leser die eigene SID; SDDL `O:BAD:P(A;;FA;;;BA)(A;;FA;;;SY)(A;;0x1200ad;;;<stelle>)` | Custom Action der MSI (`wb-plattform --einrichten`, mit und ohne `--erst`, nur wenn er fehlt) | 78 `konfig_unsicher` |
| `…\stelle\stelle.json` | `verwaltet_datei`, Leser die eigene SID; SDDL `O:BAD:P(A;;FA;;;BA)(A;;FA;;;SY)(A;;FR;;;<stelle>)` | Custom Action (Startform, 16.4; nur wenn sie fehlt) und Befehl der Administratoren | 78 `konfig_unsicher` |
| `einstellungen` | `verwaltet_datei`, Leser die eigene SID; SDDL wie `stelle.json` | Custom Action (Vorgabeform; nur wenn sie fehlt) und Administratoren (alt: Administratoren) | 78 `datei_unsicher` |
| `vorgabe` | `verwaltet_datei` | Administratoren | keiner: ohne sichere Vorgabe gibt es keine Regeln, jedes `worker.anfordern` ist `stelle.vorgabe_fehlt` (Abschnitt 14.5) |
| `protokoll`, `personenbezug` und der Ordner von `schluessel_h1` (Ordner) | `eigen_ordner` (`winsys::eigen_oeffnen`, Art Ordner: Besitzer die eigene SID, geschützt, nichts geerbt, erlaubt nur eigene SID und `SYSTEM`, eigene SID Vollzugriff) | die Stelle selbst mit `winsys::eigen_anlegen`, wenn er fehlt | 78 `ordner_unsicher` |
| `schluessel_h1` (Datei) | `eigen_datei` (Art Datei: eigene SID Lesen und Schreiben) | die Stelle selbst, wenn sie fehlt (unten) | 78 `schluessel_ungueltig` |
| `schluessel.json`, `zuordnung.json`, `zuordnung.sperre` im Personenbezug | `eigen_datei` | die Stelle (`.neu` mit `winsys::eigen_anlegen`, Inhalt, `FlushFileBuffers`, Umbenennen über den alten Namen) | 78 mit dem Code des Speichers (`speicher_unsicher` …, Abschnitt 14.4) |
| `stelle-<JJJJ-MM>.jsonl`, `stelle.anker.jsonl` | `kette_datei` (neu: Besitzer die eigene SID; jeder erlaubende Eintrag nennt die eigene SID oder `SYSTEM`, auch geerbt; die eigene SID hat Lesen und Schreiben; geschützt muss die Liste nicht sein, weil sie vom eigenen Ordner erbt) | `formate` beim Schreiben | 78 `protokoll_gebrochen` |

- **Erstinstallation und Entfernen (Entscheid des Vertragsinhabers, 05.12.2026).** Die Custom Action `wb-plattform --einrichten` (auch mit `--erst`) legt vor `StartServices` an, nur wenn es fehlt, und überschreibt nie: den Ordner `…\stelle` mit der SDDL dieser Tabelle; `stelle.json` in der Startform (16.4: alle drei Listen leer, die fünf Pfade in der festen Lage unter `…\stelle`: `einstellungen.json`, `geheim\h1`, `protokoll`, `personen`, `vorgabe.json`); die Datei `einstellungen.json` in der Vorgabeform mit der SDDL von `stelle.json`. Vorgabeform heißt die kleinste Datei, die `laden` (Abschnitt 1) annimmt, mit den Vorgabewerten von Vertrag 2: `{"fassung":1,"klassen":["intern"],"routen":[{"schluessel":"lokal","art":"lokal","klasse":"intern"}],"kunden":[],"kundendaten_an_cloud":{"vorgabe":"nie","freigaben":[]}}`. Bestehende Dateien bleiben, auch wenn sie keine Startform sind; ein Update ändert eine eingetragene Konfiguration nicht. Die Stelle selbst bleibt streng: Eine fehlende Datei bleibt 78. Grund: Ohne diese Dateien endet die Stelle bei der Erstinstallation in Schritt 4 und 7 mit 78, und die MSI rollt mit 1920 zurück (gemessen in der Windows-VM am 05.12.2026); das Muster ist `halter.json` in der Startform.
  Entfernen nach dem Muster des Halters: Die Datenordner der Stelle (`protokoll`, `personen`, `geheim` unter `…\stelle`) fallen nur bei `--entfernen --alles` in einer eigenen Ebene und beim Rollback einer Erstinstallation (eigene Marke), nie beim Rollback eines Updates und nie bei `--entfernen` allein. Sie gehen über denselben Löschweg wie die des Halters (Prüfung des ganzen Baums am Griff, Ereignis 299 vor dem ersten Löschen) mit den Nummern 4 (`protokoll`), 5 (`personen`) und 6 (`geheim`). Vorher gehen `stelle.json` und `einstellungen.json` mit ihrer Liste; beim Rollback nur, solange sie Startform und Vorgabeform sind, sonst bleibt `…\stelle` ganz. Danach geht `…\stelle`, nur eigen und leer.
- **Die eigenen Ordner legt die Stelle selbst an**, nie der Installer, damit ihr Besitzer ohne Ausnahme die Dienst-SID ist (wie der Halter, 2.2a, „Ablage, Kette und Modellliste“). Die Lage ist fest: `protokoll`, `personenbezug` und der Ordner von `schluessel_h1` müssen Kinder von `…\stelle` sein; sonst `konfig_ungueltig`. Grund: Nur dort kann die Stelle Ordner anlegen, und nur dort prüft der Start die Ebene darüber.
- **`einstellungen` ist eine Datei der Administratoren, nicht der Person (Entscheid des Vertragsinhabers, 04.12.2026).** alt (Unix, gilt dort weiter): eine Datei des eigenen Kontos der Stelle (`eigene_datei`). Grund: Die Einstellungen setzen Grenzen, die eine Person nicht für sich selbst setzen darf: welches Werkzeug als lesend gilt (A89) und welche Klasse eine Route hat (Abschnitt 15.3). Folge: Eine Einstellung, die die Person in der Oberfläche ändert, erreicht die Stelle unter Windows erst über den Lader, der die Datei der Stelle schreibt (Vertrag `dienst`, Nachricht `Fristen`, „Was sie nicht sagt“). Bis dahin gilt die Datei der Administratoren.
- **Schlüssel `h1` (Entscheid des Vertragsinhabers, 04.12.2026).** Fehlt die Datei beim Start, legt die Stelle sie mit `winsys::eigen_anlegen` an und schreibt 32 Byte aus dem Zufall des Systems (`ProcessPrng` oder `BCryptGenRandom`); besteht sie, öffnet die Stelle sie mit `winsys::eigen_oeffnen` (Datei, lesen) und verlangt genau 32 Byte. Den Schlüssel kennt damit nur die Stelle. alt (Abschnitt 6): Den Schlüssel kennen die Stelle und die Brücke; unter Windows gilt das nicht, solange F1 offen ist. Folge: Unter Windows besteht kein Nachweis `h1` den Prüfer, also gibt es dort keine Freigabe eines MCP-Schreibaufrufs (fail closed). Für Abschnitt 15 braucht es keine: `worker.anfordern` und `sitzung.starten` gehen über `stelle-kern`.
- **Zufall des Speichers von Vertrag 9.** `ProcessPrng` (oder `BCryptGenRandom`) statt `/dev/urandom`; scheitert er, ist das `speicher_io` wie unter Unix.
- **Sperre des Speichers.** `zuordnung.sperre` mit `std::fs::File::lock` (`LockFileEx`), wie die Kette.
- **Prüfung „außerhalb eines Repos“.** Unverändert: Kein Ordner auf dem aufgelösten Weg des Personenbezugs enthält `.git` (Abschnitt 14.4); aufgelöst wird über den Griff (`GetFinalPathNameByHandleW`), nicht über den Pfadtext.
- Die Fälle der Regeln stehen in `faelle-windows/rechte.json` (16.9). Die Masken sind festgelegt, nicht gemessen.

### 16.6 Kette und Sperre

Abschnitt 13.1 gilt unter Windows Wort für Wort; nur die Mittel heißen anders.

| Schritt von 13.1 | unter Windows | Stand |
|---|---|---|
| Zeilen in einem Schreibaufruf | `formate::kette::anhaengen_zeilen`, ein `WriteFile` | gebaut in `formate`, plattformfrei |
| unter der Sperre | Sperre auf der Ankerdatei mit `File::lock`, also `LockFileEx` exklusiv (Vertrag 5, Abschnitt 2 und 5.3) | gebaut |
| Hash der letzten Zeile unter der Sperre gegen den gemerkten Wert | `vorher_erwartet` von `anhaengen_zeilen`, sonst `vorher_abweichend` und nichts geschrieben | gebaut |
| `sync` | `sync_data`, unter Windows `FlushFileBuffers` | gebaut (Standardbibliothek) |
| Fehler: Datei unverändert | Kürzen auf die alte Länge mit `set_len`; eine eben angelegte Datei löscht `fs::remove_file` mit dem Namen | gebaut |

- **Vertrag 5 hat dafür schon eine Windows-Form** (Abschnitt 2: `LockFileEx`; Abschnitt 5.3). Es fehlt nur die Liste einer neuen Datei. **Annahme an Vertrag 5:** Unter Windows erbt eine neue Datei der Kette die geschützte Liste ihres Ordners, und der Ordner gehört dem Schreiber (für die Stelle: 16.5, `eigen_ordner` mit `(OI)(CI)`); der Leser prüft jede Datei mit `kette_datei`. Frage an den Eigentümer von Vertrag 5: Gilt diese Annahme als Windows-Form von „0600“ für alle Quellen? Bis zur Antwort gilt sie für die Quelle `stelle`.
- **Das Löschen mit dem Namen** (letzte Zeile der Tabelle) ist in einem Ordner, in dem nur die Stelle anlegt, ohne fremden Eintrag; ein Austausch der Datei zwischen Anlegen und Löschen setzt das Dienstkonto oder einen Administrator voraus (hergeleitet).
- **Zweiter Schreiber.** Ein Prozess der Person erreicht den Ordner nicht (16.5). Ein Administrator kann den Besitz übernehmen und anhängen; dann scheitert jedes weitere Ereignis mit Zeilen an `vorher_abweichend` mit `stelle.protokoll_fehler`, bis die Stelle neu startet (Abschnitt 13.1, Folge). Beim Neustart prüft `pruefe_quelle` die ganze Quelle; eine gebrochene Kette endet mit 78 `protokoll_gebrochen`.

### 16.7 Takt und Zeit

- **`zeit` und `jetzt_ms`** kommen aus `SystemTime::now()`, unter Windows `GetSystemTimePreciseAsFileTime` (UTC, ohne Zeitzone). Eine zurückgestellte Uhr fängt der Kern ab (Abschnitt 5, „Die Zeit geht nie zurück“); dafür braucht es unter Windows nichts Eigenes.
- **Der Takt** von `ablauf.pruefen` (einmal je Sekunde, Abschnitt 14.1 Punkt 7) misst mit `Instant`, unter Windows `QueryPerformanceCounter`, also monoton. Ob dieser Zähler während des Ruhezustands weiterläuft, ist nicht gemessen und ändert keine Entscheidung: Fristen rechnen mit `jetzt_ms`, und Stufe 1 lässt bei jedem Ereignis ablaufen, was abgelaufen ist (Abschnitt 5). Nach dem Aufwachen kommt der nächste Takt spätestens eine Sekunde Wachzeit später.

### 16.8 Start, Exitcodes, Ereignisse und `wb pruefen`

**Schritte des Starts**, in dieser Reihenfolge; der erste Fehler beendet den Start. Der Code ist `dwServiceSpecificExitCode` mit `ERROR_SERVICE_SPECIFIC_ERROR`, die Zeile `werkbank-stelle: <grund>` steht auf der Fehlerausgabe und als Ereignis (unten). Vor dem Ende eines Schritts meldet der Dienst kein `SERVICE_RUNNING`.

| Nr. | Schritt | Exit, Grund |
|---|---|---|
| 0 | `dllsuche::haerten("werkbank-stelle")` als erste Anweisung | 5 (Zeile von `dllsuche`) |
| 1 | Aufruf ohne Argument | 64 `aufruf` |
| 2 | Start durch den Dienststeuerungs-Manager (`dienstrahmen::sys::starten_frei`) | 69, Zeile `werkbank-stelle: nur als Windows-Dienst startbar; der Dienststeuerungs-Manager hat das Programm nicht gestartet (Fehler <n>)` |
| 3 | Speicherabbild (`winsys::kernabbild_abschirmen`) | 5 `kernabbild.wer_ausschluss`, `kernabbild.localdumps_fehlt`, `kernabbild.localdumps_typ`, `kernabbild.localdumps_wert` |
| 3a | Rückspielordner `%ProgramData%\agent-workbench\rueckspiel\stelle\` übernehmen, wenn er ein `manifest.json` trägt (Vertrag `sicherung`, Abschnitt 20; Nachtrag 17.12.2026 unten) | 78 `rueckspiel.liste`, `rueckspiel.manifest`, `rueckspiel.pruefsumme`, `rueckspiel.schreiben`, `rueckspiel.abgleich` |
| 4 | Ebene, Ordner `stelle` und `stelle.json` nach 16.5 | 78 `konfig_unsicher` |
| 5 | `stelle.json` lesen nach 16.4 | 78 `konfig_ungueltig` |
| 6 | eigene Ordner anlegen oder öffnen (16.5) | 78 `ordner_unsicher` |
| 7 | Einstellungen lesen (16.5) und `laden` (Abschnitt 1) | 78 `datei_unsicher` oder der Code von `laden` |
| 8 | Schlüssel `h1` (16.5) | 78 `schluessel_ungueltig` |
| 9 | Speicher von Vertrag 9 öffnen | 78 mit dem Code des Speichers |
| 10 | Vorgabe lesen (16.5); ohne sichere Vorgabe keine Regeln | – |
| 11 | Kette prüfen (`pruefe_quelle`) | 78 `protokoll_gebrochen` |
| 12 | Startform: `SERVICE_RUNNING`, Warnung `stelle.unkonfiguriert`, warten bis zum Stopp | – |
| 13 | Pipes anlegen (16.3); jeder Fehler von `peerkanal` | 74 mit dem Code von `peerkanal` (`pk.name_belegt`, …) |
| 14 | `SERVICE_RUNNING`, Schleife (Abschnitt 14.1 Punkt 6) | endet die Schleife: 70 `schleife_beendet` |

- Die Codes 78, 74, 70 und 64 sind die von Unix (`rust/crates/stelle/src/bin/werkbank-stelle.rs`); 5 und 69 kommen dazu, wie beim Halter. `plattform_gesperrt` entfällt mit dem Bau.
- **Stopp und Herunterfahren.** `SERVICE_STOP_PENDING` mit dem Wartehinweis des Rahmens (`dienstrahmen::zustand::STOP_WARTEN_MS`, 9000 ms), keine neue Verbindung, das laufende Ereignis endet nach 13.1, dann `SERVICE_STOPPED` mit 0. Offene Anfragen und Zusagen verfallen (E1).
- **Panik.** Wie beim Halter: Jeder Faden der Annahme und die Schleife fangen eine Panik, schreiben das Ereignis ID 2 und enden mit 70 (`dienstrahmen::PANIK`) ohne `SERVICE_STOPPED`; der Dienststeuerungs-Manager startet nach den Rahmenwerten neu.
- **Ereignisprotokoll.** Quelle `wb-stelle` im Protokoll „Application“; die MSI trägt sie ein, mit denselben Werten wie `wb-halter` (`rust/paket/bau.py`, `EREIGNISQUELLEN`; Entscheid des Vertragsinhabers, 05.12.2026). ID 1, Typ Fehler für den Abbruch des Starts, Typ Warnung für `stelle.unkonfiguriert`, jede Abweisung (Zeile wie unter Unix: `werkbank-stelle: <kanal> abgewiesen: <code> <grund>`, ohne SID, pid und Namen) und jeden Rahmenfehler (`werkbank-stelle: rahmen abgewiesen`); ID 2, Typ Fehler, für eine Panik. Text ist die Zeile ohne LF. Ein gescheitertes Schreiben ins Protokoll ändert keine Entscheidung.
- **`wb pruefen` (Vorgabe an den Paketvertrag, hier nicht geändert).** Eine siebte Prüfung `stelle` nach dem Muster von `halter`, mit den Zuständen `ok`, `fehlt`, `konto` (läuft nicht unter `NT SERVICE\wb-stelle`), `gestoppt`, `unkonfiguriert` (Startform; rot, nie grün) und `nicht_pruefbar`. Die Eingabe `stelle` des Prüfbefehls (Paketvertrag, Annahme 3) ist dann `ok`, wenn die Prüfung `stelle` `ok` ist. `wb stelle einrichten` endet bis zum Bau weiter mit rc 69 `wb.baustein_fehlt`.

**Nachtrag 17.12.2026: Rückspielordner (Schritt 3a).** Entscheid des Orchestrators, 17.12.2026 (Vertrag `sicherung`, Rückspielweg A).
Die Stelle übernimmt nach einer Wiederherstellung ihre Dateien der Klasse `eigen` (`protokoll\`, `personenbezug\`) selbst, weil ein
Administrator sie mit ihrem Besitzer nicht anlegen kann. Die Schritte, Codes und Fälle stehen in Vertrag `sicherung`, Abschnitt 20;
gebaut mit `sicherung::rueckspiel::uebernehmen` in `rust/crates/stelle/src/sys/windows.rs`. Die Liste prüft `winsys::verwaltet_oeffnen`
mit der eigenen SID als Leser; jede Datei entsteht mit `winsys::eigen_anlegen` als `<pfad>.neu` und wird danach umbenannt. Den Abgleich
mit den Löschmarken (Schritt 6 dort) leistet Schritt 9 dieses Starts (der Speicher gleicht beim Öffnen ab, Vertrag `personenbezug`,
Abschnitt 6); die Marken einer Kette in der Quarantäne hat Stufe 8 der Wiederherstellung schon angewandt. Ohne `manifest.json` ändert
der Schritt nichts. alt: Der Start begann nach Schritt 3 mit Schritt 4.

### 16.9 Fälle

**Fälle der Hülle auf jedem System.** `faelle-windows/konfig.json` (42 Fälle: Form, Erlaubnisse, SIDs, Startform, Pfade, strenges Lesen) und `faelle-windows/rechte.json` (44 Fälle: die sechs Regeln aus 16.5 mit Besitzer, Schutz, geerbten, verweigernden und fremden Einträgen und den Rechten der eigenen SID). Jeder Fall trägt seine Erwartung von Hand. `pruefen.py` rechnet jeden Fall mit eigenem Modell nach (Regeln von `winpfad` und `winsys`, Abschnitt 16.4 und 16.5) und verlangt, dass jede Gegenprobe des Modells mindestens einen Fall rot macht (16.10). Aufruf wie das Tor `vertraege`: `pruefen.py` dieses Ordners mit `python -I -B`. Für den Bau sind alle Fälle rot, bis ein Rust-Test des Crates `stelle` sie liest; dieser Test läuft ohne Windows, weil die Regeln von `winsys` und `winpfad` reine Funktionen sind und die Liste als Beschreibung im Fall steht.

Form eines Falls von `rechte.json`: `regel` (`eigen_datei`, `eigen_ordner`, `kette_datei`, `verwaltet_datei`, `verwaltet_ordner`, `eltern`), `sd` mit `besitzer` (SID), `geschuetzt` (Wahrheitswert) und `liste` (`null` oder Einträge mit `typ` `erlaubt` oder `verboten`, `sid`, `maske` als Hex-Text und `flags` aus `oi`, `ci`, `nur_vererben`, `geerbt`), `erwartet` `ok`, `fremd` (Besitzer) oder `offen` (Liste). Ein Fall von `konfig.json` hat `text` und `erwartet`: `{"fehler": "konfig_ungueltig"}` oder `{"startform", "kern", "hub", "mensch", "kanaele"}`.

**Außentests in der VM (Windows 11, MSI mit Dienst, zwei Personen P1 und P2, P1 eingetragen).** Erwartet ist jeweils genau das Genannte; keine Zeile nennt eine SID, eine pid oder einen Namen.

| Nr. | Fall | Erwartet |
|---|---|---|
| SW-V1 | Dienst eingetragen | `sc qc wb-stelle`: Konto `NT SERVICE\wb-stelle`, Start automatisch, keine Abhängigkeit; `sc qprivs wb-stelle`: nur `SeChangeNotifyPrivilege`; der Prozess läuft mit der SID von `Sid::dienst("wb-stelle")` |
| SW-V2 | Liste der Pipes | SDDL von `stelle-kern` und `stelle-mensch` genau wie 16.3 Punkt 4; `stelle-hub` besteht nicht, solange `hub` leer ist |
| SW-V3 | Weg des Dienstes | `wb-dienst` von P1: `sitzung.starten` gelingt, `worker.anfordern` gibt `frei` mit Zusage, der Worker startet mit der Zusage (Abschnitt 15); in der Kette `sitzung.gestartet` zweimal |
| SW-V4 | Agent im AppContainer von P1 | Öffnen von `stelle-kern`, `stelle-mensch`: Fehler 5 (`pk.zugriff_verweigert`); keine Zeile, keine Antwort, kein Ereignis |
| SW-V5 | andere Person P2 | Fehler 5 an beiden Pipes |
| SW-V6 | eingeschränktes Token von P1 | Ereignis `stelle-kern abgewiesen: pk.kennung_nicht_erlaubt pk.eingeschraenkt`, eine Zeile `kanal.abgewiesen` mit diesem Grund in der Kette, kein Aufruf des Kerns |
| SW-V7 | `hub` gegen `agent` (Abschnitt 12 Punkt 5) | Ein Probedienst `wb-hub-probe` steht in `hub`. (a) Der Probedienst ruft `mcp.stand` an `stelle-hub`: `stelle.anfrage_unbekannt`, also Art `hub`. (b) P1 außerhalb des Einschlusses an `stelle-hub`: Fehler 5. (c) Agent im AppContainer von P1 an `stelle-hub`: Fehler 5. (d) P1 ruft `mcp.anfragen` an `stelle-kern`: `stelle.aufrufer_nicht_erlaubt`, Zeile `vorgang.abgelehnt` mit `aufrufer` `kern`. Je 100 Läufe, 100 von 100 wie erwartet |
| SW-V8 | Kette | P1 öffnet eine Datei der Kette zum Schreiben, benennt sie um, löscht sie, legt eine Datei im Ordner an: je Fehler 5; ein Administrator ohne Besitzübernahme ebenso |
| SW-V9 | Schlüssel | nach dem ersten Start besteht `geheim\h1` mit 32 Byte und `O:<stelle>D:P(A;;FA;;;<stelle>)`; P1 und ein Administrator ohne Besitzübernahme lesen nicht (Fehler 5) |
| SW-V10 | fremder Schreiber | Ein Administrator übernimmt den Besitz der Monatsdatei und hängt eine Zeile an. Das nächste Ereignis mit Zeilen ergibt `stelle.protokoll_fehler`, keine Zeile; ein Neustart endet mit 78 `protokoll_gebrochen` |
| SW-V11 | Vorbeleger | P1 legt `\\.\pipe\stelle-kern` vor dem Start des Dienstes an: der Dienst endet mit 74 `pk.name_belegt`, Ereignis Fehler, kein Wiederanlauf; `wb-dienst` mit `erwartet` der Stelle bekommt `pk.falscher_server` und sendet 0 Byte |
| SW-V12 | Konfiguration unsicher | je ein Start mit (a) einer ACE `Users` mit Schreibrecht an `stelle.json`, (b) P1 als Besitzer, (c) einer geerbten Liste, (d) einer Junction an Stelle des Ordners `stelle`: je 78 `konfig_unsicher` |
| SW-V13 | ohne Dienststeuerungs-Manager | `werkbank-stelle.exe` aus einer Konsole eines Administrators: 69 mit der Zeile aus 16.8 |
| SW-V14 | Speicherabbild | ohne `LocalDumps\werkbank-stelle.exe`: 5 `kernabbild.localdumps_fehlt` |
| SW-V15 | Stopp und Neustart | `sc stop`: `SERVICE_STOPPED` binnen 9000 ms, Exit 0; danach ist eine alte Zusage `stelle.zusage_ungueltig` und eine alte Anfrage `stelle.anfrage_unbekannt` (E1) |
| SW-V16 | Startform | `SERVICE_RUNNING`, Warnung `stelle.unkonfiguriert`, keine Pipe; `wb pruefen` rot mit Zustand `unkonfiguriert` der Prüfung `stelle` |

### 16.10 Gegenproben für den Bau

Jede muss mindestens einen Fall rot machen. Die mit „Modell“ markierten prüft schon `pruefen.py` gegen das eigene Modell; im Bau gelten sie für den Rust-Code ebenso.

| Mutant | Änderung | rot in |
|---|---|---|
| `art_aus_rahmen` | die Art kommt aus einem Feld des Rahmens oder dem Namen, den der Client nennt, statt aus der Pipe | Einheitstest der Hülle (ein Rahmen mit `aufrufer`), SW-V7 (d) |
| `appcontainer_angenommen` | eine Erlaubnis mit `appcontainer_sid` oder ein Token mit Package-SID gilt | Modell, `k-appcontainer-kern`; SW-V4 |
| `kette_ohne_hashpruefung` | Schreiben ohne Vergleich des Hashs der letzten Zeile unter der Sperre | Einheitstest der Hülle (fremde Zeile vor dem Schreiben), SW-V10 |
| `schluessel_fuer_person_lesbar` | die Schlüsseldatei trägt einen Eintrag der Person oder die Prüfung nimmt ihn hin | Modell, `r-schluessel-person-liest`; SW-V9 |
| `hub_person` | eine SID einer Person gilt als Hub | Modell, `k-hub-person` |
| `eigene_sid_im_hub` | die eigene SID gilt als Hub | Modell, `k-hub-eigene-sid` |
| `zwei_personen` | mehr als eine Person je Art | Modell, `k-zwei-personen` |
| `startform_teilweise` | eine leere Liste außer `hub` gilt | Modell, `k-kern-leer` |
| `ordner_erlaubt` | `ordner` gilt unter Windows | Modell, `k-ordner-unix` |
| `pfad_ohne_form` | ein Pfad gilt ohne die Form von `winsys::windows_pfad` | Modell, `k-pfad-strom` |
| `geerbt_erlaubt` | ein geerbter Eintrag an einer eigenen Datei gilt | Modell, `r-schluessel-geerbt` |
| `kette_fremder_schreiber` | ein Eintrag eines fremden Kontos an einer Datei der Kette gilt | Modell, `r-kette-person-schreibt`; SW-V8 |
| `leser_schreibt` | das Dienstkonto darf eine Datei der Administratoren schreiben | Modell, `r-konfig-leser-schreibt` |
| `besitzer_ungeprueft` | der Besitzer einer Datei der Administratoren zählt nicht | Modell, `r-konfig-besitzer-person` |
| `prozess_pflicht_windows` | `prozess_pflicht` true unter Windows | SW-V3 (jede Verbindung von `wb-dienst` wird `pk.prozess_nicht_offen`) |

### 16.11 Client im Dienst (S-W3)

- `wb-dienst` verbindet als Client von `peerkanal` (`verbinden` mit Hallo) an `stelle-kern` und `stelle-mensch`, eine Verbindung je Vorgang (Vertrag `dienst`, Nachtrag „Kanal zur Stelle“, Punkte 3 und 4; Punkt 12 für Windows).
- **Erwartete Kennung.** `lauf.stelle.erwartet.sid` ist genau `peerkanal::Sid::dienst("wb-stelle")`. `peerkanal` prüft den Besitzer der Pipe-Instanz (`GetSecurityInfo` am eigenen Griff), nicht den Prozess des Servers; das gelingt der Person gegen einen Dienst unter `NT SERVICE` (Vertrag `peerkanal`, S12, gemessen 18.11.2026). Vorgabe an den Vertrag `dienst`: Unter Windows nimmt der Dienst in `erwartet.sid` nur eine SID der Form `S-1-5-80-` mit fünf Teilzahlen an; sonst `lauf_stelle_ungueltig`. Grund: Eine SID der Person als Besitzer bewiese nur „ein Prozess der Person“ (Vertrag `peerkanal`, „Grenze“), also auch einen Vorbeleger.
- **Was der Dienst von der Stelle erwartet:** die Antwortformen aus Vertrag `dienst`, Punkt 6, unverändert; `person.pseudonym` mit `sid-<SID klein>` (Abschnitt 14.4).
- **Nachweis.** Unter Windows liest der Dienst weiter keinen Schlüssel; jede `Freigabe` endet mit `schluessel_fehlt`, bis F1 entschieden ist.
- **Fälle des Dienstes.** Die reinen Teile von `rust/crates/dienst/src/stelle/tests.rs` (Formen, Antwortformen, Meldezeile) laufen ohne `cfg(unix)`; die Verbindung zur Attrappe der Stelle bekommt eine Windows-Form mit einer Named Pipe. Ende zu Ende in der VM: SW-V3 und SW-V11.

### 16.12 Paket (Vorgabe; die Zeilen schreibt der Bau)

- **`lieferumfang.txt` (`rust/paket/windows-x64/lieferumfang.txt`):** `dienst lib/werkbank-stelle.exe bin:stelle:werkbank-stelle`. Ziel unter `lib/`, weil die Person das Programm nie startet (Paketvertrag, Nachtrag W10, wie `lib/wb-halter.exe`); Art `dienst`, weil die MSI einen Windows-Dienst einträgt. Der Kommentar „stelle (werkbank-stelle) … not built for Windows“ entfällt.
- **`localdumps.txt`:** `werkbank-stelle.exe`.
- **Dienst:** Name `wb-stelle`, Konto `NT SERVICE\wb-stelle`, Start automatisch, keine Abhängigkeit, `RequiredPrivileges` nur `SeChangeNotifyPrivilege` (gesetzt und zurückgelesen von `wb-plattform --einrichten`, wie `RECHTE_HALTER`), Wiederanlauf wie 16.2, Ereignisquelle `wb-stelle` mit `EventMessageFile` auf die Meldungsdatei des Systems, wie bei `wb-halter` (`EREIGNIS_MELDUNGSDATEI` in `rust/paket/bau.py`, Vertrag paket, OPEN 41, Kandidat D; Entscheid des Orchestrators, 04.12.2026). Nie eine Datei des Pakets: Ein Wert auf dem Programm ließ den Dienst EventLog die Datei halten, und beim Entfernen hielt der Restart Manager EventLog an (gemessen in der Windows-VM, 04.12.2026). alt: „Ereignisquelle `wb-stelle` mit `EventMessageFile` auf das Programm.“
- **Ordner und Datei:** `%ProgramData%\agent-workbench\stelle` und `stelle.json` in der Startform mit den Beschreibungen aus 16.5, angelegt von der Custom Action `wb-plattform.exe --einrichten`, je mit der Beschreibung beim Anlegen, nie nachträglich, und eine vorhandene Datei bleibt.
- **Befehl der Administratoren:** `wb stelle einrichten` trägt die SID der Person in `kern` und `mensch` ein, schreibt `stelle.json` atomar mit der Beschreibung aus 16.5 und startet den Dienst neu. Seine Form und Codes legt der Paketvertrag fest.
- **Abhängigkeit im Dienst:** keine Dienstabhängigkeit; `wb-dienst` ist kein Dienst und findet eine fehlende Stelle als `stelle_nicht_erreichbar` (fail closed).

### 16.13 Fragen an den Orchestrator

- **F1, wer `h1` unter Windows ausstellt.** Heute niemand (16.5): Unter Windows gibt es keine Freigabe von MCP-Schreibaufrufen. Optionen: (a) so lassen, bis die Gerätesignatur `h1` ersetzt (Abschnitt 6); (b) `wb-dienst` bekommt Leserecht am Schlüssel. Das wäre die Lage von Unix (Restrisiko B23), aber jeder Prozess der Person könnte dann freigeben, gegen (a) und (c) der Bedrohung; (c) ein eigener Dienst unter `NT SERVICE` stellt `h1` nach einem gemessenen Klick aus und bekommt einen Leser-Eintrag (`winsys::eigen_anlegen_mit_leser`). **Empfehlung: (a) für den Pilot.** Grund: Abschnitt 15 braucht keine Freigabe, der Hub fehlt unter Windows ohnehin (16.3 Punkt 3), und (b) nähme die Sperre weg, für die die Stelle ein eigenes Konto bekommt.
- **F2, mehrere Personen an einer Stelle.** Heute genau eine (16.3 Punkt 2). Für mehrere bräuchte der Kern eine Bindung von Sitzung und Anfrage an das gemessene Konto (die Art trüge dann eine Kennung) und `mcp.offene` je Konto. Das ändert die Schnittstelle des Kerns und Fälle. **Empfehlung: nach dem Pilot**, weil die Plätze des Teams je eine Person haben; bis dahin lehnt `wb stelle einrichten` eine zweite Person ab.
- **F3, Annahme an Vertrag 5** (16.6): Liste einer neuen Datei der Kette unter Windows. **Empfehlung:** als Windows-Form von „0600“ für alle Quellen übernehmen, Prüfung mit `kette_datei`.

## 17. Nachtrag 08.12.2026: Vorgang `entwurf.abnehmen` (A78)

Herkunft: Entscheid des Vertragsinhabers vom 08.12.2026 zum Auftrag „Entwurfsmarkierung im Betrieb“ (Vertrag `export-tor`, Abschnitt 10.3,
Annahme S2). Ergebnisse eines Agenten tragen bei eingeschalteter Pflicht `entwurfsmarkierung` die Zeile `Entwurf, KI-unterstützt`, bis ein
Mensch sie abnimmt. Die Abnahme nimmt im Betrieb die Stelle an, weil nur sie den Aufrufer gemessen bekommt (Abschnitt 3) und den Nachweis
eines Menschen prüft (Abschnitt 6). Die Stelle hängt nicht vom Crate `exporttor` ab; sie baut den Vorgang selbst. Die Funktion
`exporttor::kennzeichnung::abnehmen` bleibt die Referenz für Fälle und Tor. Der gemeinsame Fall `a78-abnahme` des Vertrags `export-tor`
bindet beide: gleiche Eingaben, gleiche Entscheidung (Test `rust/crates/stelle/tests/abnahme.rs`).

### 17.1 Der Vorgang

| Vorgang | Aufrufer | Eingabe (geschlossen) | Antwort bei Erfolg |
|---|---|---|---|
| `entwurf.abnehmen` | `mensch` | `inhalt` (sha256 des Ergebnisses, 64 kleine Hexziffern), `nachweis` (Text mit 1 bis 4096 Zeichen) | `{"ok":true,"ergebnis":"abgenommen","inhalt":…}` |

Prüfreihenfolge wie Abschnitt 4: Stufe 0 (Zeit), Stufe 1 (Fristen), Stufe 2 (nur `mensch`, sonst `stelle.aufrufer_nicht_erlaubt`),
Stufe 3 (genau die zwei Felder mit ihrer Form, sonst `stelle.eingabe_ungueltig`), dann Stufe 4:

1. Der Nachweis besteht die Prüfung für die Herausforderung der Abnahme (17.2), sonst `stelle.nachweis_ungueltig`.
2. Sonst entsteht die Zeile `entwurf.abgenommen` (17.3) mit dem Pseudonym aus dem Nachweis; die Antwort nennt den Inhalt.

- **Keine Sitzung nötig.** Die Abnahme geschieht meist nach dem Ende einer Sitzung, und ein Neustart der Stelle vergisst alle Sitzungen
  (E1). Die Stelle prüft darum keine Sitzung. Die Eingabe trägt keine Sitzung, keinen Pfad und keinen Namen.
- **Kein Zustand.** Die Stelle merkt sich keine Abnahme. Eine zweite Abnahme desselben Inhalts schreibt eine zweite Zeile (Fall
  `entwurf-abnahme-mensch`). Grund: Die Kette ist der Beleg; doppelte Zeilen schaden nicht, ein vergessener Zustand nach einem Neustart
  dagegen schon.
- **Agent und nicht gemessener Aufrufer.** Sie scheitern in Stufe 2. Die Referenz `abnehmen` nennt denselben Fall `et.abnahme_agent`;
  die Stelle bleibt bei ihrem Code `stelle.aufrufer_nicht_erlaubt` und schreibt `vorgang.abgelehnt` mit `vorgang` `entwurf.abnehmen`
  und `anfrage` `null`.

### 17.2 Herausforderung

RFC 8785 von `{"art": "entwurf.abnahme", "inhalt": <sha256>}`. Der Nachweis `h1` (Abschnitt 6) gilt damit nur für genau diesen Inhalt.
Ein Nachweis einer Freigabe (`"art": "mcp.entscheidung"`) gilt nie für eine Abnahme und umgekehrt. Den Nachweis stellt der Dienst
nach einem Ereignis `Abnahme` eines Betrachters auf dem lokalen Weg aus, wie bei einer Freigabe (Vertrag `dienst`, Kanal zur Stelle,
Punkt 4). Abnehmen kann damit nur ein Prozess der Person außerhalb jedes Einschlusses, der den lokalen Weg erreicht; das ist dasselbe
Restrisiko wie bei `Freigabe` (Abschnitt 12, Punkt 5). Einen Klick misst das Produkt nicht (17.5). Funktion:
`stelle::herausforderung_abnahme`. alt: „Den Nachweis stellt der Dienst nach einem Klick des Menschen aus, wie bei einer Freigabe …“
(Befund M2 des Sicherheitsreviews vom 10.12.2026, Entscheid des Vertragsinhabers).
`inhalt` ist der sha256 einer Datei oder, bei der Abnahme eines ganzen Arbeitsordners mit offenem Zustand, der sha256 der
Zustandsdatei des Dienstes (Vertrag `dienst`, Nachtrag 08.12.2026, Punkte 1a und 4). Die Stelle unterscheidet beides nicht.

### 17.3 Die Zeile `entwurf.abgenommen`

```
{"aktionsname":"entwurf.abgenommen","ergebnis":"abgenommen","fassung":2,"handelnd":"ps_00000000000000000000000000000e01","inhalt":"<64 hex>","vorher":"<64 hex>","zeit":"2026-11-20T13:00:00.100Z"}
```

Genau sieben Felder, Quelle `stelle`. `handelnd` ist das Pseudonym aus dem Nachweis, `inhalt` der sha256 der Eingabe. Die Form und
ihre Prüfung legt Vertrag 5 fest (`rust/spec/protokollzeile/README.md`, Abschnitt 6.12). Die Zeile entsteht vor der Antwort (E2,
Abschnitt 13.1). Abschnitt 7 nennt damit fünf Zeilenarten; `vorgang.abgelehnt` kennt den Vorgang `entwurf.abnehmen` (Vertrag 5,
Abschnitt 6.8).

### 17.4 Fälle

| Fall | Zeigt |
|---|---|
| `entwurf-abnahme-mensch` | Abnahme mit Nachweis, zweite Abnahme desselben Inhalts, ein zweiter Mensch mit anderem Inhalt; ohne Sitzung |
| `entwurf-abnahme-nur-mensch` | Agent, Hub, Kern, Takt und unbekannt scheitern auch mit gültigem Nachweis, vor der Prüfung der Eingabe |
| `entwurf-abnahme-gruende` | fehlendes und zusätzliches Feld, Inhalt in Großbuchstaben oder zu kurz; Nachweis für anderen Inhalt, falscher Schlüssel, fremdes Pseudonym, Nachweis einer Freigabe, fremdes Format, Großbuchstaben |

Dazu `rust/crates/stelle/tests/abnahme.rs`: der gemeinsame Fall `a78-abnahme` des Export-Tors und die festen Bytes der Herausforderung.
Gegenproben für den Mutationslauf: Abnahme ohne Prüfung des Nachweises, Abnahme durch `agent`, Zeile ohne `handelnd`.

### 17.5 Offen

- Die Anzeige in der Oberfläche (Knopf „Abnehmen“) ist nicht gebaut. Die Nachricht des Dienstes steht als Vorschlag im Ergebnis des
  Auftrags und gehört in den Vertrag `seite`.
- Die Gerätesignatur (Abschnitt 6) ersetzt `h1` später auch für die Abnahme, hinter derselben Schnittstelle.
- Ein Klick des Menschen ist nicht gemessen (10.12.2026, Befund M2). Grund: Im Produkt gibt es keinen Messweg, der einen Klick von einem
  Ereignis eines anderen Prozesses der Person auf dem lokalen Weg unterscheidet. Die Gerätesignatur schließt das; bis dahin gilt die
  Zusage aus 17.2 nur für Prozesse in einem Einschluss.

## 18. Nachtrag 16.12.2026: `person.pseudonym` für `brain_mensch`

Fassung 2 öffnet `person.pseudonym` (Abschnitt 14.4) für die Art `brain_mensch` (`fassung2/pseudonym/README.md`). Für die
Art `kern` ändert sich nur eines: Eine Kennung, die mit `bm-` beginnt, ist `stelle.eingabe_ungueltig`. Grund: Unter
`bm-` legt die Hülle die Kennungen von `brain_mensch` ab, und beide Wege dürfen nie dieselbe Person treffen.

## 19. Nachtrag 18.12.2026: Drei Werkzeugklassen und Prüfdatum je Server (zentrales MCP-Gateway der Firma)

Herkunft: Anwenderzusage (18.12.2026): Die Werkbank spricht das zentrale MCP-Gateway der Firma als MCP-Server an. Die
Klasse jedes Werkzeugs und das Prüfdatum `review_by` stehen im Inventar je Werkzeug, nie nach Namensmuster. Ein Werkzeug ohne Klasse
gilt als `unumkehrbar`. Ein abgelaufenes Prüfdatum sperrt den Server. Die Hinweise `annotations` des Servers wertet die Stelle nie aus.

### 19.1 Klassen

| Klasse | Quelle in `mcp.<server>` | Verhalten in `mcp.anfragen` |
|---|---|---|
| `lesen` | Liste `lesen` (wie bisher) | Antwort `lesend`, keine Anfrage, keine Zeile (Abschnitt 4, Punkt 3) |
| `umkehrbar` | neue Liste `umkehrbar` | wie Option aus (Abschnitt 4, Punkt 4): nächste Kennung, Zeile `mcp.schreibaufruf` mit Ergebnis `ohne_freigabe`, Antwort `ohne_freigabe`; kein Mensch, auch wenn `freigabe` `true` ist |
| `unumkehrbar` | Liste `schreiben` und jeder Name ohne Zuordnung | wie bisher ein schreibendes Werkzeug: mit `freigabe: true` die Freigabe eines Menschen (Punkt 5 und 6), mit `freigabe: false` `ohne_freigabe` |

- alt: zwei Klassen, `lesen` und `schreiben`; jedes Werkzeug ohne Zuordnung galt als schreibend. neu: `schreiben` heißt
  `unumkehrbar`; die Liste behält ihren Namen, damit jede vorhandene Datei unverändert gilt. Ein Name ohne Zuordnung, auch ein neuer
  Name, den der Server erst nach einer Freischaltung anbietet, gilt als `unumkehrbar` (A89 unverändert, fail closed).
- `umkehrbar` lockert nur für Namen, die ein Admin ausdrücklich in diese Liste schreibt. Ein Name steht in höchstens einer der drei
  Listen (`einst.mcp_doppelt`, wie bisher für `lesen` und `schreiben`).
- Die Stelle ordnet zu, nicht der Hub (Abschnitt 2 unverändert).

### 19.2 Prüfdatum

- Neues optionales Feld `review_by` in `mcp.<server>`: Datum `JJJJ-MM-TT` (gültiger Kalendertag ab dem Jahr 1970). Es ist der letzte
  Tag, an dem der Server gilt. Ab 00:00:00.000 UTC des Folgetags ist er **gesperrt**. Ohne Feld gibt es keine Sperre (wie bisher).
- Ein gesperrter Server lehnt `mcp.anfragen` des Hubs mit `stelle.pruefdatum_abgelaufen` ab, **für jede Klasse**, auch `lesen`.
  Die Stufe steht nach Punkt 1 (`stelle.server_unbekannt`) und vor Punkt 2 (`stelle.sitzung_unbekannt`) von Abschnitt 4. Die Zeile
  ist `vorgang.abgelehnt` wie bei jeder Ablehnung.
- `mcp.einloesen` lehnt eine erteilte Anfrage eines inzwischen gesperrten Servers mit demselben Code ab. Die Stufe steht nach Punkt 2
  (Zustand) und vor Punkt 3 (`digest`). Die Anfrage bleibt `erteilt` und läuft mit ihrer Frist ab.
- Die Stelle liest dafür keine Uhr: Sie vergleicht `jetzt_ms` des Ereignisses mit dem Beginn des Folgetags.
- Neuer Code (Abschnitt 8): `stelle.pruefdatum_abgelaufen`, Grund `Pruefdatum des Servers abgelaufen`.

### 19.3 Form in Vertrag 2 (Abstimmung)

Die beiden neuen Felder gehören zur Form von `mcp.<server>` in Vertrag 2: `umkehrbar` (Liste von Werkzeugnamen, optional, Vorgabe `[]`,
gleiche Grenzen wie `lesen`) und `review_by` (optional, Form oben). Bis Vertrag 2 und das Crate `einstellungen` sie kennen, lehnt das
Crate eine Datei mit ihnen ab (`einst.schluessel_unbekannt`), und die Stelle sieht jeden Server mit leerer Liste `umkehrbar` und ohne
Prüfdatum. Das Verhalten ist dann byte-gleich mit Fassung 1. Der Kern hat beide Felder schon (`einstellungen::Server`), geprüft mit
Tests der Bibliothek.

### 19.4 Fälle

Tests der Bibliothek (`rust/crates/stelle/src/kern/klassen_tests.rs`), gebaut gegen die Beispielliste von `tools/list`
(14 Werkzeuge; Namen mit dem Vorsatz `firma_`, Vertrag `mcp-hub`, Abschnitt 8):

- jedes der 13 lesenden Werkzeuge antwortet `lesend`; `fachwissen_new_conversation` als `umkehrbar` antwortet `ohne_freigabe`, obwohl
  `freigabe` `true` ist;
- ein Name, der nicht in der Liste steht (etwa `firma_jira_jira_create_issue`), ergibt eine offene Anfrage (`unumkehrbar`);
- am Tag `review_by` gilt der Server noch; ab Beginn des Folgetags (UTC) lehnt er jedes Werkzeug ab, auch `gwdienst_status`;
- eine erteilte Anfrage lässt sich nach Ablauf des Prüfdatums nicht einlösen.

Sichtbare Fälle in `faelle/` folgen, sobald Vertrag 2 die Felder kennt (19.3). Nachtrag 18.12.2026: Vertrag 2 kennt sie; der Fall `server-pruefdatum-abgelaufen` zeigt die Sperre, die Stelle liest `umkehrbar`, `review_by` und `inventar_freigegeben` aus der Datei (Abschnitt 21.2).

### 19.5 Offen

1. Vertrag 2 und Crate `einstellungen`: Felder `umkehrbar` und `review_by` (19.3). Gehört nicht zu dieser Spur.
2. `brain_mensch` (Fassung 2) prüft weiter nur `lesen`; die Klassen gelten dort nicht.
3. Ob `review_by` zusätzlich im Inventar (Vertrag `regelebenen`, 15.19.3, `pruefdatum`) erscheinen soll. Dort sperrt ein Pflegefeld
   ausdrücklich nichts; die Sperre steht darum hier und nicht im Inventar.

## 20. Nachtrag 18.12.2026: Schein für den Halter beim Einlösen

Herkunft: Auftrag des Orchestrators vom 18.12.2026 (Vertrag `mcp-hub`, OPEN 1). Ohne Schein scheitert jeder Aufruf, der eine
Freigabe brauchte (Klasse `unumkehrbar` auf einem Server mit `freigabe`), am Halter mit `halter.schein_fehlt` (fail closed). Der
Schein hat genau die Form, die der Halter heute prüft (Halter-Vertrag, Abschnitt 6, Stufen 19 bis 26); gebaut ist nur das.

### 20.1 Wann es einen Schein gibt

- Nur in der Antwort von `mcp.einloesen` mit `ergebnis` `eingeloest`, als Feld `schein`. Das ist genau einmal je Anfrage: Ein
  zweites Einlösen ergibt `stelle.bereits_eingeloest` ohne Schein, ein abweichender Aufruf `stelle.digest_abweichend` ohne Schein.
- Nur mit Schein-Schlüssel (20.3) und nur für eine Anfrage mit Sitzung. Eine Anfrage ohne Sitzung (`brain_mensch`, Abschnitt
  14.1, Punkt 3b) hat keinen Lauf beim Halter. Ohne Schlüssel bleibt die Antwort byte-gleich mit der bisherigen Form; die
  sichtbaren Fälle in `faelle/` laden keinen Schlüssel und ändern sich nicht.
- Der Schein steht nie in einer Zeile der Kette und nie im Zustand. Die Stelle hält ihn nicht; sie stellt ihn nur einmal aus.
  Der Hub hält ihn nur im Speicher, bis er `mcp.aufruf` beim Halter sendet (Vertrag `mcp-hub`, Abschnitt 5, Punkt 4).

### 20.2 Form

`schein` = `{"daten": …, "signatur": …}` nach Halter-Vertrag, Abschnitt 6:

| Feld in `daten` | Wert der Stelle |
|---|---|
| `art`, `fassung` | `mcp-schein`, `1` |
| `kid` | `stelle-mcp-` und die ersten 16 hex-Zeichen von sha256 über den öffentlichen Schlüssel (32 Byte) |
| `anfrage` | die Kennung `mf-<laden_ms>-<n>` (Abschnitt 4); der Halter prüft dafür seit diesem Nachtrag `^mf-[0-9]{1,15}-[1-9][0-9]{0,9}$` (alt: `mf_<32 hex>`) |
| `digest` | der `digest` des Halters: sha256 über RFC 8785 von `argumente` (aus der Eingabe von `mcp.einloesen`), `person`, `server`, `vorschau_sha256` und `werkzeug` der Anfrage. Er ist nicht der `digest` der Stelle (Abschnitt 11, Punkt 2), der Person und Vorschau nicht bindet |
| `lauf` | `sitzung` der Anfrage; der Hub nennt dieselbe Kennung dem Halter als `lauf` |
| `ausgestellt` | Zeitpunkt der Erteilung (`mcp.entscheiden`) |
| `ablauf` | `einloesen_bis_ms` der Erteilung, also `ausgestellt` plus `einloesefrist_ms` des Servers (Abschnitt 2) |
| `einmal` | die ersten 32 hex-Zeichen von sha256 über das Salz des Starts (32 Byte Zufall des Systems) und die Bytes der Anfragekennung |

`signatur`: Ed25519 (RFC 8032) über die RFC-8785-Bytes von `daten`, Base64 mit Auffüllung (88 Zeichen). Gebaut mit
`ed25519-compact` (Freigabe des Orchestrators, 18.12.2026); einen eigenen Signierer für den privaten Schlüssel gibt es nicht.

**Warum `einmal` aus einem Salz.** Der Kern hat keinen Zufall (Abschnitt 1, reine Funktion). Die Hülle zieht beim Start einmal
32 Byte Zufall; jede Anfragekennung kommt in einem Start nur einmal vor, also auch jedes `einmal`. Ohne das Salz ist `einmal`
nicht vorhersagbar. Ein Neustart der Stelle zieht ein neues Salz; der Halter lehnt ohnehin jeden Schein ab, der vor seinem
eigenen Start ausgestellt wurde.

### 20.3 Schlüssel

- Ein eigenes Schlüsselpaar der Stelle nur für Scheine, nie `schluessel_h1` oder `schluessel_h1_bm` (Halter-Vertrag, Abschnitt 6:
  „nicht der Ticket-Schlüssel der Stelle“).
- Unter Linux und macOS nennt die Installationskonfiguration (Abschnitt 14.1, Punkt 2) ihn mit dem wahlweisen Schlüssel
  `"schluessel_schein": "/abs/pfad"`. Der Pfad ist ein anderer als `schluessel_h1` und `schluessel_h1_bm`, sonst
  `konfig_ungueltig`. Die Datei hat die 32 Byte des Ed25519-Samens. Die Hülle liest sie wie `schluessel_h1` (einfache Datei,
  kein Link, eigenes Konto, 0600, 32 Byte); gleichen die Bytes einem der Schlüssel `h1`, startet die Stelle nicht
  (`schluessel_ungueltig`, Exitcode 78). Fehlt der Zufall für das Salz, ebenso.
- Ohne den Schlüssel startet die Stelle wie bisher und stellt keinen Schein aus.
- `halter.json` nennt den öffentlichen Schlüssel unter der `kid` (Halter-Vertrag, Abschnitt 2.2a und 3). Der Kern gibt beides
  heraus: `Scheinschluessel::kid` und `Scheinschluessel::oeffentlich_b64`.

### 20.4 Fälle

Die Bibliothek prüft den Weg mit Tests (`rust/crates/stelle/src/kern/schein_tests.rs`). Der Schein des gültigen Laufs ist genau
der Schein des Halter-Falls `a-mcp-schein-der-stelle` (Same `halter-vertrag-beispiel-stelle`, festes Salz 32 Byte `0x07`); der
Halter nimmt ihn an. Die Halter-Fälle `s20-schein-der-stelle-fremd-signiert`, `s23-schein-der-stelle-anderes-argument`,
`s25-schein-der-stelle-abgelaufen` und `s26-schein-der-stelle-zweimal` zeigen die Abweisungen. An der Stelle selbst: zweites
Einlösen `stelle.bereits_eingeloest`, anderes Argument `stelle.digest_abweichend`, Einlösen am Ende der Frist
`stelle.anfrage_abgelaufen`, jeweils ohne Schein; ohne Schlüssel bleibt die Antwort byte-gleich.

### 20.5 Grenze

Der Schein bindet den Aufruf an die Freigabe, nicht an den Hub: Wer den Schein vor dem Hub liest, kann denselben Aufruf einmal
ausführen lassen. Er liegt nur in der Antwort auf dem Kanal `stelle-hub`, den nur das Konto des Hubs erreicht (Abschnitt 14.1).

### 20.6 Offen

1. Unter Windows liest die Hülle keinen Schein-Schlüssel (Abschnitt 16.4 kennt den Schlüssel nicht); dort gibt es keinen Schein.
2. Einrichtung: Wer den Samen erzeugt und die `kid` mit dem öffentlichen Schlüssel in `halter.json` schreibt (Paket, Installer).
   Bis dahin richtet der Admin beides von Hand ein.
3. Wechsel des Schlüssels: `halter.json` kann mehrere `kid` tragen; die Stelle hat genau einen Schlüssel.

## 21. Nachtrag 18.12.2026: Kein Auto-Approve, Inventarfreigabe, Klasse in der Freigabeansicht

Herkunft: Anwenderrückmeldungen (18.12.2026) und Entscheid des Orchestrators vom selben Tag. Gefordert
ist: kein Auto-Approve für unumkehrbare Aufrufe, Einzelfreigabe für jedes Schreiben in Jira und Wiki, ohne
Inventarfreigabe und gültigen Servereintrag kein Aufruf zum Backend, und eine Freigabeansicht mit der Klasse.

### 21.1 Kein Auto-Approve für `unumkehrbar`

- `mcp.anfragen` des Hubs für ein Werkzeug der Klasse `unumkehrbar` (Abschnitt 19.1) legt immer eine offene Anfrage an. Die
  Option `freigabe` des Servers schaltet das nicht mehr ab; keine Option tut das. alt: Option aus ergab `ohne_freigabe`.
- `umkehrbar` antwortet weiter `ohne_freigabe`, `lesen` weiter `lesend`.
- Der Halter verlangt den Schein darum für jeden `unumkehrbar`-Aufruf, unabhängig von `freigabe` (Halter-Vertrag, Abschnitt 15.2).
- Der Fall `server-ohne-freigabe-option` erwartet jetzt eine offene Anfrage (alt: `ohne_freigabe` mit Zeile).
- Grenze: Jira- und Wiki-Schreiben bekommen die Einzelfreigabe, solange das Inventar sie nie als `umkehrbar` führt. Die Stelle
  erkennt nicht, welcher Server Jira oder Wiki ist; die Einordnung `umkehrbar` liegt beim Admin.
- Die Fassung 2 (`brain_mensch`, Server `brain`) behält ihre eigene Pflicht (`fassung2/README.md`); sie erreicht kein Backend der Firma.

### 21.2 Inventarfreigabe

- Jeder Server in `mcp` trägt in Vertrag 2 das Feld `inventar_freigegeben` (Wahrheitswert, Vorgabe `false`; Crate `einstellungen`,
  `McpServer::inventar_freigegeben`). Die Stelle liest es über das Crate, ebenso `umkehrbar` und `review_by` (Abschnitt 19.3).
- Fehlt das Feld oder ist es `false`, lehnt die Stelle jedes `mcp.anfragen` des Hubs für den Server mit `stelle.inventar_fehlt`
  ab, für jede Klasse, auch `lesen`. Die Stufe steht nach `stelle.server_unbekannt` und vor `stelle.pruefdatum_abgelaufen`
  (Abschnitt 19.2). Die Zeile ist `vorgang.abgelehnt` wie bei jeder Ablehnung; es entsteht keine Anfrage.
- Ein Server ohne Eintrag bleibt `stelle.server_unbekannt`. Zusammen gilt: ohne gültigen Servereintrag und ohne Inventarfreigabe
  erreicht kein Aufruf des Hubs das Backend (fail closed). Eine Datei ohne das Feld sperrt also jeden MCP-Server, bis der Admin
  das Inventar freigibt.
- Die Einstellungsdateien der Fälle in `faelle/` setzen `inventar_freigegeben: true` für `tickets`, `notizen` und `such-mcp` und
  haben dazu den Server `gesperrt` ohne das Feld (Fall `server-ohne-inventarfreigabe`). Die Fälle der Fassung 2 kennen das Feld
  nicht; ihre Tests der Bibliothek setzen es beim Laden für jeden Server auf `true`.

### 21.3 Freigabeansicht

- Jeder Eintrag von `mcp.offene` trägt zusätzlich `klasse` (`lesen`, `umkehrbar` oder `unumkehrbar`, aus den Einstellungen; ein
  Server, der nicht mehr in den Einstellungen steht, gilt als `unumkehrbar`). Eine offene Anfrage des Hubs ist immer
  `unumkehrbar`. Ziel (`server`), Aktion (`werkzeug`) und betroffene Daten (`vorschau`) standen schon in der Antwort; die Folgen
  beschreibt die Oberfläche.
- Der Dienst liest die Einträge ohne Prüfung auf weitere Felder (`rust/crates/dienst/src/stelle.rs`, `offene_lesen`); das neue
  Feld bricht ihn nicht.

### 21.4 Was die Firma zusätzlich nannte und wo es steht

- Der Schein bindet Person, Sitzung (`lauf`), Werkzeug, Argumente und Frist einmalig (Abschnitt 20).
- Protokolle tragen keine Rohargumente: `mcp.schreibaufruf` trägt nur den `digest` (Abschnitt 7.1).
- Der Agent erreicht die Rolle `mensch` nicht: Aufrufer werden am Kanal gemessen (Abschnitt 3, 14.1); `mcp.entscheiden` eines
  anderen Aufrufers ist `stelle.aufrufer_nicht_erlaubt`.
- Pinning der Werkzeugdefinitionen und Sperre geänderter Werkzeuge gehören zum Hub (Vertrag `mcp-hub`).

### 21.5 Fälle und Tests

`faelle/server-ohne-inventarfreigabe.json`, `faelle/server-ohne-freigabe-option.json` (Erwartung geändert), `mcp.offene` mit
`klasse` in `offene-liste` und `offene-nur-der-mensch`; Tests der Bibliothek in `rust/crates/stelle/src/kern/inventar_tests.rs`.
Mutationskatalog K14 ankert seit diesem Nachtrag auf `if klasse == Klasse::Umkehrbar {` (alt: `if !server.freigabe {`).

### 21.6 Offen

1. Das Modell der Fassung 2 (`fassung2/bau-faelle.mjs`) kennt `inventar_freigegeben` und `klasse` in `mcp.offene` noch nicht.
2. Ob auch `mcp.einloesen` eine inzwischen entzogene Inventarfreigabe prüfen soll. Heute ändert sich die Einstellung nur mit einem
   Neustart, und der macht jede Anfrage ungültig (Abschnitt 1).

## 22. Nachtrag 19.12.2026: Stelle unter Linux im Paket (Nutzerdienst je Person)

Entscheid des Orchestrators, 19.12.2026: Die Stelle kommt in die erste Fassung des Pakets für Ubuntu, weil ohne `lauf.stelle` kein
Hub startet (Vertrag `dienst`, Nachtrag „MCP-Hub je Sitzung“) und Einzelfreigabe, Routenfreigaben, Schein und Inventar nur über die
Stelle greifen. Den Paketteil baut der Paketvertrag (`rust/spec/paket/README.md`); dieser Abschnitt legt fest, was die Stelle dafür
verlangt.

### 22.1 Rolle

- Die Stelle läuft als Nutzereinheit `werkbank-stelle.service` im Nutzer-Manager der Person, wie Kern, Brücke und Halter. Es gibt
  kein eigenes Konto und keine eigene Gruppe. Der Aufruf ist `werkbank-stelle --konfig /etc/werkbank/stelle/<uid>.json`.
- Grund: Die Hülle legt die Kanäle `stelle-kern`, `stelle-hub` und `stelle-mensch` in einem Ordner 0700 des eigenen Kontos an,
  mit Socket 0600 (Abschnitt 14.1, Punkt 3). Kern-Dienst, Hub und der Kern-Dienst als Mensch laufen unter dem Konto der Person.
  Ein Systemkonto der Stelle bräuchte für alle drei Kanäle einen Ordner mit Gruppe wie `stelle-brain-mensch` (Punkt 3a), also
  neuen Code. Das ist Folgearbeit.
- `erlaubt.kern`, `erlaubt.hub` und `erlaubt.mensch` nennen je genau `{"uid": <uid der Person>}`. `lauf.stelle.erwartet.uid` des
  Kern-Dienstes ist dieselbe uid.

### 22.2 Ordner und Dateien

| Pfad | Eigentümer, Modus | Wer legt an |
|---|---|---|
| `/usr/lib/werkbank/werkbank-stelle` | `root:root` 0755, kein setgid | Paket |
| `/etc/werkbank/stelle/<uid>.json` (Installationskonfiguration, Abschnitt 14.1 Punkt 2) | `root:root` 0644, Ordner `root:root` 0755 | Einrichtung der Person |
| `/run/user/<uid>/werkbank-stelle` (`ordner`) | Person, 0700 | Einheit (`RuntimeDirectory=werkbank-stelle`) |
| `<ordner>/stelle-kern.sock`, `stelle-hub.sock`, `stelle-mensch.sock` | Person, 0600 | Stelle |
| `<heim>/.local/state/werkbank/stelle` | Person, 0700 | Einrichtung der Person |
| `…/stelle/h1.schluessel` (`schluessel_h1`, und `lauf.stelle.nachweis.schluessel`) | Person, genau 0600, 32 Byte | Einrichtung der Person |
| `…/stelle/schein.schluessel` (`schluessel_schein`, Abschnitt 20) | Person, genau 0600, 32 Byte | Einrichtung der Person |
| `…/stelle/protokoll`, `…/stelle/personen` | Person, 0700 | Stelle |
| `/var/lib/werkbank/<nutzer>/einstellungen.json` (`einstellungen`, dieselbe Datei wie `lauf.einstellungen` des Kern-Dienstes) | Person, 0600, Ordner 0700 | Paket aus dem Erststartprofil, nur wenn sie fehlt |
| `/etc/werkbank/stelle/vorgabe.json` (`vorgabe`, Abschnitt 14.5) | `root:root`, nicht für Gruppe oder andere schreibbar | nur der Admin; das Paket legt sie nicht an |

- Ohne `vorgabe.json` startet die Stelle; `worker.anfordern` ergibt dann `stelle.vorgabe_fehlt` (Abschnitt 14.5).
- Die Einstellungsdatei liest die Stelle als Datei des eigenen Kontos ohne Rechte für Gruppe und andere (`eigene_datei`).
  Schreibt ein Werkzeug sie mit einem weiteren Modus neu, startet die Stelle beim nächsten Mal nicht (Exit 78,
  `datei_unsicher`). Jeder Schreiber hält darum 0600. Die Einheit startet nur, wenn die Datei da ist (`ConditionPathExists`).
- Die Installationskonfiguration ist `root:root`, damit die Hülle sie geschützt liest und `firmenvorgabe` darin gilt (Punkt 2a).
- Beide Schlüssel sind Zufall des Betriebssystems, geschrieben als die Person mit `umask 077`, nie Teil des Pakets, nie in einer
  Ausgabe oder einem Log. Gleichen sich die Bytes, startet die Stelle nicht (Abschnitt 20).
- `brain_mensch`, `konsole` und `schluessel_h1_bm` stehen nicht in der Datei; `braind` gehört nicht zum Paket.
- `halter.json` nennt unter `kids` den öffentlichen Schein-Schlüssel der Person. Den Eintrag liefert
  `werkbank-stelle --schein-oeffentlich <pfad>`, als die Person aufgerufen: Die Hülle liest den Samen wie `schluessel_schein`
  (einfache Datei des Aufrufers, kein Link, genau 0600, 32 Byte) und schreibt eine Zeile `{"kid":"stelle-mcp-<16 hex>",
  "oeffentlich":"<Base64>"}`, Exit 0. Jede andere Datei ergibt Exit 78 mit `werkbank-stelle: schluessel_fehlt` und nichts auf
  stdout. Der Same verlässt die Datei nie. Code: `rust/crates/stelle/src/bin/werkbank-stelle.rs`, Test
  `der_oeffentliche_schein_schluessel_kommt_aus_dem_samen` in `rust/crates/stelle/tests/programm.rs`.
- Beim Entfernen und beim Löschen mit `purge` bleiben die Dateien im Heim stehen (Schlüssel, Kette, Personen), wie der Stand der
  Hub-Pins: Es sind Daten der Person, und die Kette ist ein Nachweis.

### 22.3 Einheit

- Erlaubt, weil die Stelle kein setgid braucht: `NoNewPrivileges`, `RestrictAddressFamilies=AF_UNIX`,
  `SystemCallArchitectures=native`, `LockPersonality`, `MemoryDenyWriteExecute`, `RestrictRealtime`, `RestrictNamespaces`,
  `SystemCallFilter=@system-service`, `UMask=0077`, `LimitCORE=0`.
- Verboten ist jede Option, die einen Mount-Namensraum braucht (etwa `PrivateUsers`, `ProtectSystem`, `ProtectHome`,
  `PrivateTmp`, `PrivateDevices`, `ProtectKernel*`, `ReadOnlyPaths`, `InaccessiblePaths`, `BindPaths`). Im Nutzer-Manager setzt
  systemd dann `PrivateUsers=yes`; die Stelle sähe die uid jedes Aufrufers als überzählige uid und lehnte ihn ab
  (`stelle.aufrufer_nicht_erlaubt`).
- `RestartPreventExitStatus=64 78`: Ein Aufruf- oder Konfigurationsfehler startet die Stelle nicht in einer Schleife neu.
- Der Kern-Dienst startet nach der Stelle (`Wants=` und `After=werkbank-stelle.service`).

### 22.4 Restgrenzen (nicht bestanden, ausdrücklich offen)

1. **Gleiches Konto.** Stelle, Kern-Dienst, Hub und Halter laufen unter dem Konto der Person. Gegen den Agenten im Einschluss
   schützt das voll: Er erreicht weder `/run/user/<uid>` noch das Heim außerhalb seines Arbeitsordners. Gegen einen
   kompromittierten Prozess der Person außerhalb des Einschlusses schützt es nicht: Er kann `h1` und den Schein-Schlüssel lesen
   und damit Nachweise und Scheine bilden. Für den Hub, der fremde Antworten des Gateways verarbeitet, gilt die
   Selbsteinschränkung des Vertrags `mcp-hub` (Abschnitt 9, Nachtrag 19.12.2026): Er liest das Heim nicht mehr.
2. **Sockets.** Landlock regelt `connect` auf einen Unix-Socket nach Pfad nicht. Auch der eingeschränkte Hub erreicht darum
   `stelle-kern` und `stelle-mensch`. Für `mcp.entscheiden` braucht er einen Nachweis mit `h1`, den er nicht lesen kann; die
   Vorgänge der Art `kern` (`person.pseudonym`, `worker.anfordern`, `sitzung.*`) kann er stellen.
3. Folgearbeit für beide Punkte: die Stelle unter einem Systemkonto `wb-stelle` mit Ordnern mit Gruppe für alle Kanäle.


## 23. Nachtrag 21.12.2026: Herstellerzugang und Pflichten im Kern (Fassung 2, Abschnitte 4.1 und 4.5)

Der Kern der Stelle baut die Vorgänge `hersteller.gewaehren`, `hersteller.beenden`, `hersteller.zugriff` und `pflicht.aendern`
sowie die Bestätigung eines Antrags auf eine Pflicht in `antrag.bestaetigen` nach Fassung 2 (`fassung2/README.md`, Abschnitte
4.1 und 4.5) und deren Modell `fassung2/bau-faelle.mjs`. Was Fassung 2 dort festlegt, gilt unverändert; dieser Abschnitt nennt
nur, was der Bau dazu festlegt.

### 23.1 Was gilt

- Codes, Gründe und Zeilen sind die von Fassung 2: `hersteller.zugang`, `hersteller.zugriff`, `pflicht.aenderung`,
  `regel.geaendert`; jede Ablehnung ist `vorgang.abgelehnt` und nennt `zugang` (`hz-<laden_ms>-<n>`) oder `antrag`.
- Stufe 1 lässt Anträge auf Einsicht und auf eine Pflicht gemeinsam nach Nummer ablaufen (geteilter Zähler `an-`), danach die
  Zugänge mit Ende. Ein Zugang mit Ende endet zur Frist mit `hersteller.zugang` `abgelaufen` und Person `null`.
- `antrag.offene` nennt beide Arten nach Nummer, je Eintrag mit `art` (`einsicht` oder `pflicht`).
- Die Pflicht `senken_zweite_person` der Regeldatei schaltet die zweite Person für die Werkzeuge der Liste `zweite_person` des
  Servers bei `brain_mensch` ein (Fassung 2, Abschnitt 4.3); das Feld `zweite_person` der Anfrage kann sie nur ein-, nie ausschalten.
- Nach einer wirksamen Änderung trägt das Ergebnis die neue Regeldatei der Ebene `firma` (RFC 8785, Feld `datei`). Sie gehört
  hinter die Zeile `regel.geaendert`.
- Codes: `rust/crates/stelle/src/kern/hersteller.rs`, `rust/crates/stelle/src/kern/pflicht.rs`. Außentest:
  `rust/crates/stelle/tests/vorgaenge_fassung2.rs` spielt jeden sichtbaren Fall `hersteller-*`, `pflicht-*` und `laden-mcp-*`
  sowie `verschaerfen-wirkt-sofort`, `laden-regel-absturz-nach-zeile` und `laden-stelle-typ-falsch` Schritt für Schritt nach, mit
  Zeilen Byte für Byte. Der Test `kein_fall_bleibt_ungespielt` zählt alle Fälle von `fassung2/faelle/` und nennt jeden, den dieser
  Bau noch nicht spielt, mit dem fehlenden Teil. Vorher stand hier: „spielt jeden sichtbaren Fall `hersteller-*` und `pflicht-*`
  sowie `verschaerfen-wirkt-sofort` und `laden-regel-absturz-nach-zeile` Schritt für Schritt nach“; der Prüfer zählte nur
  `hersteller-*` und `pflicht-*` (Entscheid des Orchestrators, 22.12.2026).
- **Listen der Regeldatei (Entscheid des Orchestrators, 22.12.2026).** `lesen` und `zweite_person` eines Servers sind Listen aus
  Texten; jede andere Form lehnt die Stelle beim Lesen der Regeldatei mit `einst.typ_falsch` ab, nie wird daraus eine leere Liste.
  Ein Werkzeug in `lesen` und `zweite_person` zugleich ist danach `einst.mcp_doppelt` (Fassung 2, Abschnitt 2).

### 23.2 Vorgaben (fail closed)

- **Herstellerzugang: Vorgabe `kein`.** Ohne Regeln des Herstellers lehnt `hersteller.gewaehren` jeden Antrag mit
  `stelle.hersteller_aus` ab, mit Zeile. Grund: Im Pilot gibt es keinen Herstellerzugang (Entscheid des Betreibers, Team-Anwenderwunsch W12);
  `optionen.herstellerzugang` bleibt fest `false` (Vertrag Regelebenen, offener Punkt 21). Die Hülle setzt die Regeln nicht.
- **Pflichten: ohne Regeldatei keine Pflicht.** Die Hülle übergibt dem Kern noch keine Regeldatei. Dann lehnt `pflicht.aendern`
  jeden Antrag mit `stelle.pflicht_unbekannt` ab, mit Zeile; keine Pflicht ändert sich. Den Block `stelle` liest Vertrag 2 nicht
  (`einst.schluessel_unbekannt`); die Regeldatei der Hülle kommt mit dem Vertrag Regelebenen.

### 23.3 Nicht gebaut (ausdrücklich offen)

1. Vier Augen für Schreibaufrufe (Fassung 2, Abschnitt 4.2). Der eine sichtbare Schritt, der sie braucht, ist im Außentest
   benannt und ausgelassen.
2. Hülle: Übergabe und Schreiben der Regeldatei, Regeln des Herstellers aus der Ebene `firma`.
3. Prüfer der Kette (`formate`, Vertrag 5): `vorgang_form` kennt die Vorgänge `hersteller.*` und `pflicht.aendern` sowie den
  Präfix `hz-` noch nicht. Bis dahin endet eine solche Ablehnung in der Hülle mit `stelle.protokoll_fehler`. Ohne Regeln
  des Herstellers und ohne Regeldatei betrifft das jede Ablehnung dieser Vorgänge.

**Nachtrag 21.12.2026, später am Tag.** Punkt 3 ist erledigt: Vertrag 5 prüft die Ablehnungen dieser Vorgänge mit der Kennung
`hz-` (Abschnitt 6.8) und die Zeilen `hersteller.zugang`, `hersteller.zugriff` und `pflicht.aenderung` in geschlossener Form
(Abschnitt 6.18). Eine Ablehnung antwortet mit ihrem Code, nicht mit `stelle.protokoll_fehler`; Test
`rust/crates/stelle/src/huelle/vorgaenge_tests.rs`. Entscheid des Orchestrators, 21.12.2026, zu Punkt 2: Die Hülle übergibt die Regeldatei der Ebene
`firma` später über den Vertrag Regelebenen (Block `stelle`), als eigenes Paket; bis dahin bleibt `pflicht.aendern` bei
`stelle.pflicht_unbekannt`. Entscheid des Orchestrators, 21.12.2026, zum Herstellerzugang: Er bleibt aus (Vorgabe `kein`, `stelle.hersteller_aus`)
bis nach dem Pilot (Team-Anwenderwunsch W12).

<!-- vom Bauvorgang angefuegt -->
> Hinweis: Dieser Text nennt Werkzeuge, die in diesem Klon nicht liegen: `brain` `wb-stelle`.
> Sie gehoeren zum Setup der Maschine, aus der dieser Baum stammt; hier fehlen
> sie mit Absicht. Wer sie braucht, schreibt sich seine eigenen.
> *Named here, not shipped here.*
