# Vertrag Provider-Adapter git: git gegen einen selbst betriebenen GitLab, der Zugangswert nur beim Halter (Fassung 1)

Stand 18.12.2026, Entwurf mit den Anwendereinwänden. Der Vertrag ergänzt den Vertrag `halter` (`rust/spec/halter/README.md`) um den
ersten Provider-Adapter: git über HTTPS mit einem Token gegen den selbst betriebenen GitLab der Firma. Er nennt die Seite der Werkbank.
Das Tor am Git-Server (`pre-receive`, Vertrag `export-tor`, Abschnitt 13) baut die Firma; es bleibt die Grenze (A160).

„Gemessen“ heißt hier: in einem genannten Test belegt. Alles andere ist festgelegt oder hergeleitet. „alt:“ nennt die Regel des ersten
Entwurfs, die ein Anwendereinwand ersetzt.

## Dateien

| Datei | Zweck |
|---|---|
| `README.md` | dieser Vertragstext |
| `rust/crates/halter/src/git.rs` | Konfiguration, Prüfstufen, Tausch des Platzhalters, signierte Freigaben, Aufruf des Ziels (Abschnitte 3 bis 6) |
| `rust/crates/halter/src/gitflow.rs` | Zweigmodell der Firma und Prüfung des Workflows vor der Freigabe (Abschnitt 7) |
| `rust/crates/halter/src/dienst.rs` | Op `git.aufruf` des Halters (Abschnitt 2a) |
| `rust/crates/halter/tests/git.rs` | Außentest gegen einen lokalen HTTP-Testserver mit echtem `git`, Gesamtablauf (Abschnitte 8 und 9) |
| `rust/crates/halter/tests/git_aufruf.rs` | Op `git.aufruf` über den Server des Halters (Abschnitt 2a) |

Die Fälle sind Crate-Tests (Spalte „Cases“ in `rust/spec/VERTRAEGE.md`). Schema der Op und des Blocks: `rust/spec/halter/halter.schema.json`.

## 1. Zweck und Grenze

Der Agent arbeitet mit git gegen private Repos der Firma. Die Sitzung des Agenten bekommt nie den Zugangswert, nur einen nicht
geheimen **Platzhalter**. Der Halter ist Eigentümer des Werts. Er setzt ihn nur in eine Anfrage des git-Protokolls an das
konfigurierte Ziel ein. Einen unbekannten Platzhalter und ein nicht zugeordnetes Ziel lehnt er ab.

Begriffe:

- **Ziel:** ein Git-Server der Firma, ein Eintrag in `git.ziele` (Abschnitt 4).
- **Platzhalter:** Text der Form `^wbgit_[0-9a-f]{32}$`, je Ziel einer. Er ist kein Geheimnis. Er darf in `.git/config`, in der
  Umgebung und in Ausgaben der Sitzung stehen.
- **Zugangswert:** das Token der Person für das Ziel, ein Geheimnis `anmeldung.<kennung>` des Kontos (Vertrag `halter`, Abschnitt 4).
  alt: Art `git.<ziel>`.
- **Freigabe:** die Zustimmung eines Menschen für genau eine Zustandsänderung eines Refs in genau einem Repo, einmal verwendbar,
  signiert von der Stelle, mit einer Kennung `fg-…`, die der Push nennt (Abschnitt 5a). Dieselbe Bindung prüft das Tor am Server
  (Vertrag `export-tor`, Abschnitt 13.8). alt: gebunden an Ziel, Projektpfad, Zweig und neuen Hash.

Nicht in diesem Vertrag: das Tor am Server, die Oberfläche der Freigabe, der Freigabeschein der Stelle, SSH als Transport (nur HTTPS),
die GitLab-API.

## 2. Weg des Werts

**Entscheid:** Der Halter tauscht den Platzhalter im Kopf `authorization` einer weitergeleiteten Anfrage. Der Wert verlässt den
Prozess des Halters nur verschlüsselt zum Ziel.

1. Das git der Sitzung spricht HTTPS mit dem Host des Ziels. Die Netzgrenze der Sitzung lässt den Host nur mit der Zugriffsart
   `kopf-einsetzen` zu (Vertrag `einstellungen`, A141). Der Modellweg beendet dort TLS mit der Wegwerf-CA der Sitzung (Vertrag 8).
2. Der Modellweg gibt die Anfrage mit der Op `git.aufruf` an den Halter (Abschnitt 2a): Methode, Pfad, Abfrage, Köpfe, Körper,
   `authorization` der Sitzung und den Host, den die Sitzung ansprach. Er kennt den Wert nie.
3. Der Halter prüft die Anfrage (Abschnitt 5). Erst danach ersetzt er `authorization` durch
   `Basic base64(<benutzer>:<Zugangswert>)` und sendet sie über TLS an das Ziel. Er prüft das Zertifikat gegen den Truststore des
   Systems (Abschnitt 4).
4. Die Antwort geht durch die Leck-Sperre (Vertrag `halter`, Abschnitt 8) zurück an die Sitzung.

**Verworfen: Credential-Helper.** git ruft einen Helper und liest den Wert aus dessen Ausgabe. Der Wert läge dann im Speicher des
git-Prozesses der Sitzung, in seinen Puffern und in seinem Kopf `authorization`. Jeder Prozess der Sitzung mit `ptrace`-Recht auf git,
ein `GIT_TRACE_CURL` oder ein `http.extraHeader` gäbe ihn aus. Der Helper erfüllt die Zusage aus Abschnitt 1 damit nicht.

**Bindung an das Programm.** Der Halter kann nicht messen, welcher Prozess in der Sitzung eine Anfrage stellte. „Nur für git“ heißt
darum: Der Wert geht nur in eine Anfrage des git-Smart-HTTP-Protokolls (Abschnitt 5, Stufe G4). Ein Pfad der GitLab-API und jede andere
Anfrage enden ohne Wert. Welches Programm den Host überhaupt erreicht, regelt das Netz je Programm und Ziel (A141, A153).

**Stand des Baus.** Gebaut sind im Crate `halter`: Konfiguration (Block `git` in `halter.json`), Prüfstufen, Tausch, signierte
Freigaben, Aufruf des Ziels, Leck-Sperre, die Op `git.aufruf` mit Journalzeile und ein Vorderteil auf `127.0.0.1` (`git::bedienen`),
das im Außentest die Rolle des Modellwegs spielt. Beide Wege teilen dieselbe Kette `git::bearbeiten`. Gebaut ist unter Linux auch der
Aufruf der Op im Crate `modellweg` (Vertrag 8, Nachtrag „git über den Halter“; `rust/crates/modellweg/src/tunnel.rs`, `ueber_halter`).
Unter Windows lässt der Dienstteil die Op noch nicht durch; die Anfrage endet dort fail closed (OPEN 1). alt: Nicht gebaut ist der
Aufruf der Op im Crate `modellweg` (OPEN 1).

## 2a. Op `git.aufruf`

Rolle `bruecke` (der Modellweg). Andere Rollen bekommen `halter.rolle`. Felder neben `fassung`, `id` und `op`:

| Feld | Pflicht | Regel |
|---|---|---|
| `host` | ja | Host, den die Sitzung ansprach, klein, ohne Port, `^[a-z0-9.:-]{1,253}$` |
| `methode` | ja | `GET` oder `POST` |
| `pfad` | ja | wie `modell.aufruf` |
| `abfrage` | ja | wie `modell.aufruf`, `null` ohne Abfrage |
| `kopf` | ja | Köpfe der Sitzung wie `modell.aufruf`; `authorization`, `accept-encoding` und die übrigen Köpfe aus `KOPF_VERBOTEN` des Vertrags `halter` lässt der Modellweg weg |
| `koerper_b64` | ja | Körper, Base64 |
| `anmeldung` | ja | Wert von `authorization` der Sitzung (mit dem Platzhalter), `null` ohne Kopf |
| `freigaben` | nein | 1 bis 16 signierte Freigaben (Abschnitt 5a) |

Formfehler beantwortet der Halter mit `antwort`, `ok: false` und einem Code `halter.*` wie jede Op. Danach laufen die Stufen G1 bis G9.
Die Antwort kommt als `beginn` (Status und Köpfe), `teil` je höchstens 65536 Byte und `ende`. Eine Ablehnung der Stufen G1 bis G7
ist ebenso eine Antwort des Ziels: Status aus Abschnitt 5, Kopf `x-werkbank-code`, Körper Code mit LF. Der Modellweg gibt sie an git
weiter. Bricht die Antwort nach `beginn` ab, endet sie mit `ende`, `ok: false` und `halter.leck_gesperrt` (G9) oder `halter.ziel_fehler`.
Je Aufruf schreibt der Halter eine Journalzeile `git <code|git.gesendet> <status> <ziel|-> <methode> <pfad>`, nie Köpfe, Körper
oder Wert. Die Leck-Sperre des Aufrufs umfasst alle Werte, die der Halter hält.

## 3. Platzhalter

- Der Platzhalter steht in der Anfrage der Sitzung als Passwort im Kopf `authorization: Basic base64(<beliebig>:<Platzhalter>)` oder
  als `authorization: Bearer <Platzhalter>`. Der Name vor dem Doppelpunkt zählt nicht.
- So genügt in der Sitzung die URL `https://wb:<Platzhalter>@<host>/<projekt>.git` ohne Credential-Helper.
- Eine Anfrage ohne `authorization` beantwortet der Halter mit 401 und `www-authenticate: Basic realm="werkbank"`. git wiederholt sie
  dann mit dem Platzhalter aus der URL. Das ist keine Ablehnung, sondern der Anstoß des Protokolls (Code `git.anmeldung`).
- Der Platzhalter eines anderen Ziels ist unbekannt. Ein Platzhalter bindet also an genau ein Ziel.

## 4. Konfiguration

Der Block `git` ist der optionale siebte Schlüssel von `halter.json` (root-eigen, Vertrag `halter`, Abschnitt 2.3a). Fehlt er, kennt der
Halter kein Ziel. Geschlossene Form, strenges JSON:

```json
{"ziele":{"firma":{"host":"gitlab.example.invalid","port":443,"tls":true,"benutzer":"oauth2",
  "schluessel":"anmeldung.git-firma","platzhalter":"wbgit_0123456789abcdef0123456789abcdef",
  "projekte":{"gruppe/repo":"4711"},"geschuetzt":["master","develop"],"ticket_im_zweig":false}}}
```

| Feld | Regel |
|---|---|
| `ziele` | Objekt, 1 bis 16 Einträge; Schlüssel ist eine Kennung |
| `host` | DNS-Name oder Loopback-Adresse, 1 bis 253 Byte; zwei Ziele haben nie denselben `host` |
| `port` | 1 bis 65535 |
| `tls` | `false` nur für einen Loopback-Host (Test) |
| `benutzer` | Name vor dem Wert im Kopf, `^[A-Za-z0-9._-]{1,64}$` (GitLab: `oauth2` oder der Kontoname) |
| `schluessel` | Name `anmeldung.<kennung>`, höchstens 64 Byte; ein Geheimnis des aufrufenden Kontos |
| `platzhalter` | `^wbgit_[0-9a-f]{32}$`; zwei Ziele haben nie denselben |
| `projekte` | Objekt mit 1 bis 256 Einträgen: Projektpfad (1 bis 8 Segmente `[A-Za-z0-9._-]+`, kein Segment `.` oder `..`, ohne `.git`) auf `repo_id`, die stabile Kennung des Repos am Server: die GitLab-Projekt-ID, `^[0-9]{1,20}$`, wie das Tor sie aus `GL_REPOSITORY` liest. Eine `repo_id` steht über alle Ziele nur einmal. alt: `^[A-Za-z0-9._:-]{1,64}$` |
| `geschuetzt` | Liste 0 bis 64 Zweignamen ohne `refs/heads/`; Vorgabe der Firma `["master","develop"]` |
| `ticket_im_zweig` | `true`, wenn die Projektvorgabe einen Ticket-Schlüssel im Namen eines `feature/`-Zweigs verlangt; Vorgabe `false` (Abschnitt 7) |

**TLS:** Der Halter prüft das Zertifikat des Ziels immer gegen den Truststore des Systems. Eine CA der Firma gehört dort hinein, durch
die Verwaltung der Firma. Der Block kennt keine eigene CA. alt: Feld `ca` mit dem Pfad einer PEM-Datei je Ziel.

Ein Fehler in der Form lässt `halter.json` als Ganzes scheitern (Vertrag `halter`, Abschnitt 2.3a); der Halter startet dann nicht.

## 5. Prüfstufen und Codes

Die Prüfung meldet genau einen Code: den der ersten verletzten Stufe. Stufen G1 bis G7 laufen, bevor die Anfrage das Ziel erreicht.
Die Antwort an die Sitzung trägt den Status, den Kopf `x-werkbank-code` und als Körper den Code mit LF.

| Stufe | Code | Status | Verletzung |
|---|---|---|---|
| G1 | `git.anfrage_form` | 400 | HTTP nicht lesbar, Kopf über 64 KiB, Körper über 256 MiB, `transfer-encoding` außer `chunked`, Körper von `git-receive-pack` mit `content-encoding` |
| G2 | `git.ziel_unbekannt` | 403 | der angesprochene Host steht in keinem Ziel |
| G3 | `git.anmeldung` | 401 | kein Kopf `authorization` (Abschnitt 3) |
| G3 | `git.platzhalter_unbekannt` | 403 | `authorization` trägt nicht den Platzhalter dieses Ziels |
| G4 | `git.pfad_verboten` | 403 | keine Anfrage des git-Smart-HTTP-Protokolls an ein Projekt aus `projekte` (unten) |
| G5 | `git.zweig_gesperrt` | 403 | Push auf einen Zweig aus `geschuetzt`, Löschen eines Refs, Ref außerhalb `refs/heads/` |
| G5 | `git.zweig_form` | 403 | Zweig nicht nach dem Zweigmodell (Abschnitt 7) |
| G6 | `git.kein_schluessel` | 403 | kein Zugangswert `schluessel` des Kontos beim Halter |
| G6a | `git.zweig_gesperrt` | 403 | ein Push legt `release/*` an, während das Ziel einen anderen `release/`-Zweig hat, oder legt zwei an (Hinweis, siehe unten) |
| G7 | `git.push_ohne_freigabe` | 403 | Push, dessen Push-Optionen nicht für jede Zustandsänderung eine passende gültige Freigabe nennen, eine Option `wb-freigabe=` oder `wb-jira-freigabe=` mit einer Kennung anderer Form oder doppelter Kennung, oder eine genannte Freigabe, die nicht passt (Abschnitt 5a). Der Halter löst die Freigaben als letzte Stufe vor dem Senden ein, alle oder keine, damit keine andere Ablehnung eine verbraucht |
| G8 | `git.ziel_fehler` | 502 | Ziel nicht erreichbar, TLS gegen den Truststore gescheitert, Frist verstrichen (Vertrag `halter`, Abschnitt 3), Antwort nicht lesbar |
| G8 | `git.ziel_komprimiert` | 502 | Antwort mit `content-encoding` außer `identity` |
| G9 | `git.leck_gesperrt` | 502 oder Abbruch | eine Antwort enthielte einen Wert in einer Form der Leck-Sperre |

**G4, erlaubte Anfragen** (`<p>` ein Projekt aus `projekte`, wahlweise mit `.git` am Ende):

- `GET /<p>/info/refs?service=git-upload-pack` und `GET /<p>/info/refs?service=git-receive-pack`, die Abfrage genau so;
- `POST /<p>/git-upload-pack` mit `content-type: application/x-git-upload-pack-request`;
- `POST /<p>/git-receive-pack` mit `content-type: application/x-git-receive-pack-request`.

Jede andere Methode, jeder andere Pfad, ein Pfad mit `%`, `//`, `.` oder `..` als Segment, und jede andere Abfrage ist `git.pfad_verboten`.

**G5 bis G7 gelten nur für `POST …/git-receive-pack`.** Der Halter liest die Befehlszeilen am Anfang des Körpers (pkt-line bis zum
ersten `0000`): je Ref alter Hash, neuer Hash und voller Name. Zeilen `shallow <hash>` vor den Befehlen überspringt er. Ein `push-cert`
ist `git.anfrage_form`. Kündigt die erste Befehlszeile `push-options` an, liest er die Push-Optionen bis zum nächsten `0000` (Abschnitt
5a). Optionen und Packteil gehen unverändert weiter. alt: Push-Optionen ungelesen.

**G6a ist ein Hinweis.** Der Halter liest dafür `info/refs?service=git-receive-pack` des Ziels mit dem Wert; die Antwort geht nur in
diese Prüfung. Gleichzeitige Pushes löst das Lesen nicht; die Regel „höchstens ein `release/`-Zweig“ setzt das Tor am Server durch.
alt: OPEN 3, nicht gebaut.

**Ablehnung vor Senden.** Auf jeden Code der Stufen G1 bis G7 erreicht die Anfrage das Ziel nicht, und der Wert geht nirgends hin außer
in das Lesen der Refs von G6a. Ein Lesen von `info/refs?service=git-receive-pack` braucht keine Freigabe; es ändert nichts.

**Zum Ziel** sendet der Halter: Methode und Pfad mit Abfrage wie angefragt, die Köpfe der Sitzung ohne `authorization`, `host`,
`connection`, `content-length`, `transfer-encoding`, `expect`, `accept-encoding`, `cookie`, `keep-alive`, `upgrade`, `te` und jeden
Kopf mit `proxy-` am Anfang; dazu `host`, `accept-encoding: identity`, `authorization` mit dem Wert, `content-length` und `connection: close`.
Ein Körper mit `transfer-encoding: chunked` von der Sitzung geht zusammengesetzt mit Länge hinaus.

**Zur Sitzung** gehen Status und Köpfe des Ziels ohne `connection`, `content-length`, `transfer-encoding`, `set-cookie`,
`www-authenticate`, `keep-alive` und `upgrade`; der Körper in Stücken nach der Leck-Sperre. Ein Treffer im Kopf ersetzt die Antwort
durch 502 `git.leck_gesperrt`. Ein Treffer im Körper bricht die Antwort ohne Endstück ab; git meldet dann einen Fehler, und kein Byte
der Form geht hinaus.

## 5a. Freigabe

Eine Freigabe bindet je Ref genau eine Zustandsänderung in genau einem Repo. Die Felder `kennung`, `art`, `repo_id`, `ref`, `alt`, `neu`
und `gueltig_bis` tragen dieselben Namen und dieselbe Bedeutung wie die Datei einer Freigabe am Tor (Vertrag `export-tor`, Abschnitt
13.8). `ausgestellt` und `kid` braucht nur der Halter für die Signatur:

```json
{"daten":{"alt":"0000000000000000000000000000000000000000","art":"push","ausgestellt":1794999990000,
  "gueltig_bis":1795000030,"kennung":"fg-gut-1","kid":"stelle-git-1",
  "neu":"1111111111111111111111111111111111111111","ref":"refs/heads/feature/ABC-12-neu","repo_id":"4711"},
 "signatur":"<Base64 von 64 Byte>"}
```

- `kennung` ist `fg-` und 1 bis 60 Zeichen `[a-z0-9-]`; am Tor ist sie zugleich der Dateiname `<kennung>.json`.
- `art` ist `push` für den Push eines Refs oder `jira` für die Jira Smart Commands seiner neuen Commits (Abschnitt 7).
- `repo_id` ist die GitLab-Projekt-ID (Abschnitt 4), `ref` der volle Name `refs/heads/…`, `alt` und `neu` die vollen Hashes (40 oder 64
  Hexzeichen); der Null-Hash steht für Anlegen und Löschen.
- `gueltig_bis` ist die Frist in Sekunden seit 1970 (UTC); bis einschließlich dieser Sekunde gilt die Freigabe. `ausgestellt` in ms.
- `signatur` ist Ed25519 der Stelle über die Bytes von `daten` nach RFC 8785, mit dem Schlüssel `kids[kid]` aus `halter.json`.
  Zeitregeln: `gueltig_bis` liegt 1 ms bis 24 h nach `ausgestellt`, `ausgestellt` nicht vor dem Start des Halters und höchstens 5 s in
  der Zukunft, die Frist nicht verstrichen.
- **Der Push nennt die Freigaben.** `git push -o wb-freigabe=<kennung>` nennt die Push-Freigabe eines Refs, `-o
  wb-jira-freigabe=<kennung>` die Jira-Freigabe. Die Option ist nur ein Verweis; die Freigabe selbst kommt signiert über `freigaben`
  (Abschnitt 2a) und am Tor aus dem Ordner der Freigabestelle. Andere Optionen zählen nicht. Der Server muss Push-Optionen annehmen
  (`receive.advertisePushOptions=true`).
- **Passen.** Eine genannte Kennung passt, wenn eine gültige Freigabe dieselbe `kennung` und `art` trägt, `repo_id` die des Projekts ist
  und eine Befehlszeile des Pushs genau `ref`, `alt` und `neu` hat. Jede Befehlszeile braucht eine passende Push-Freigabe; je Zeile
  steht jede Art höchstens einmal. Fehlt eine, passt eine genannte nicht oder steht eine Kennung zweimal, ist der Push
  `git.push_ohne_freigabe`, und der Halter löst keine ein. Eine Jira-Freigabe verlangt der Halter nicht von sich aus: Er sieht die
  Nachrichten nicht (OPEN 3). Ob ein Commit einen Jira-Befehl trägt, prüfen der Workflow vor der Freigabe und das Tor
  (`et.jira_befehl`). Nennt der Push eine, bindet und verbraucht der Halter sie wie eine Push-Freigabe.
- Der Halter löst jede genutzte Kennung unter derselben Sperre wie die Scheine ein, alle oder keine; eine zweite Verwendung ist
  `git.push_ohne_freigabe`. Das Tor trägt sie getrennt als verbraucht ein.
- **Ein Vorgang, ein Push.** Alle Refs eines Vorgangs gehen in einem Push; das Tor entscheidet über den ganzen Satz (alles oder nichts).

alt (derselbe Tag): `art` `git-freigabe`, `fassung` 1, `einmal` (32 Hexzeichen) und `ablauf` in ms; die Push-Option trug `einmal`.
Grund: Abstimmung mit dem Tor am Server. alt: Freigabe als Tupel aus Ziel, Projektpfad, Zweig und neuem Hash über die Schnittstelle
`git::Freigaben`, ohne Signatur.

## 6. Was nie herausgeht

- Der Zugangswert steht nie in einer Antwort, einem Fehlertext, einer Protokollzeile, im Dateisystem der Sitzung, in argv oder in der
  Umgebung eines Prozesses der Sitzung. Der Halter schreibt den Wert nie in eine Datei außer seiner Ablage (Vertrag `halter`).
- Der Halter gibt nie den Kopf `www-authenticate` des Ziels weiter. Grund: git würde sonst einen Credential-Helper der Sitzung fragen.
- Ein Ziel, das einen Wert zurückgibt, scheitert an der Leck-Sperre (G9).

## 7. Zweigmodell und Workflow

Die Regeln stehen in `halter::gitflow` und gelten an drei Stellen: Der Halter prüft Zweignamen in G5. Der Workflow prüft jeden Commit
eines Pushs mit `gitflow::schub_pruefen`, bevor die Stelle eine Freigabe ausstellt. Das Tor am Server prüft noch einmal; es ist die
Grenze (A160).

- **Ticket-Schlüssel (Jira):** `^[A-Z][A-Z0-9]{1,9}-[1-9][0-9]{0,6}$`.
- **Zweige nach dem Standard der Firma:** `develop`; `master`; `feature/<name>` mit `<name>` aus 1 bis 120 Zeichen `[A-Za-z0-9._-]`,
  das erste alphanumerisch, ohne `..`, nicht auf `.lock`; `hotfix/<X.Y.Z>` und `release/<X.Y.Z>` mit einer Fassung aus drei Zahlen zu
  1 bis 9 Ziffern ohne führende Null. Mit `ticket_im_zweig: true` beginnt `<name>` mit einem Ticket-Schlüssel, danach `-` oder das
  Ende. Jeder andere Name ist `git.zweig_form`. `master` und `develop` stehen in der Vorgabe von `geschuetzt` (G5 vor der Form).
  alt: `feature/<Schlüssel>-<rest>` und `hotfix/<Schlüssel>-<rest>` immer mit Schlüssel, `release/<[0-9A-Za-z._-]{1,64}>`.
- **Commit-Nachricht:** beginnt bei Byte 0 mit einem Ticket-Schlüssel, danach `:`, ein Leerzeichen oder das Ende der ersten Zeile.
  Pflicht in jedem Projekt.
- **Co-Author-Trailer:** Eine Zeile, die ohne Groß- und Kleinschreibung mit `co-authored-by:` beginnt, ist verboten, wo auch immer sie in
  der Nachricht steht.
- **Jira Smart Commands:** Ein Wort aus `#` und einem Buchstaben am Anfang (`#comment`, `#time`, ein Übergang wie `#resolve`) wirkt
  nach außen. Ein Commit damit braucht eine Einzelfreigabe der Art `jira` für seinen Ref; ohne sie meldet `schub_pruefen`
  `SmartCommand`, und die Stelle stellt keine Freigabe aus. Der Push nennt sie mit `-o wb-jira-freigabe=<kennung>`; eine
  Push-Freigabe ersetzt sie nicht.
- **Pfad-Commits:** Jeder Commit ändert nur Pfade des Auftrags: genau eine genannte Datei oder unter einem genannten Ordner mit `/` am
  Ende. Sonst meldet `schub_pruefen` `FremderPfad`.
- **Push nur nach Freigabe:** Jeder Push nennt je Ref eine Push-Freigabe (G7). Löschen ist am Halter immer gesperrt (G5).
- **Antwort des Tors:** Das Tor am Server schreibt eine Zeile JSON auf stdout; git zeigt sie mit `remote: ` davor. Ihr Feld `refs`
  trägt je Ref `ref`, `entscheidung`, `code`, `commits` und `funde` (Vertrag `export-tor`, Abschnitt 13.8). `gitflow::tor_antwort`
  liest die letzte solche Zeile aus der Ausgabe von `git push`; `gitflow::tor_anzeige` zeigt je Ref Ref, Entscheidung und Code, dann je
  Fund Stufe und Commit, bei einem abgelehnten Ref ohne Fund seine Commits. Eine Antwort mit einem Fehlercode trägt kein `refs`; dann
  bleibt die Zeile `wb-export-tor: <code>`.
- **Kein Nicht-Fast-Forward:** Am Draht sieht der Halter nur `alt` und `neu`, nicht die Vorfahren. Er erkennt darum keinen
  Nicht-Fast-Forward selbst. Die Freigabe bindet `alt` und `neu`; die Stelle stellt sie nur für einen Vorlauf aus (`git merge-base
  --is-ancestor <alt> <neu>`), und jeder umgeschriebene Stand braucht eine neue Freigabe. Die endgültige Sperre für alle erfassten
  Agentenzweige baut das Tor am Server. alt: Sperre nur am geschützten Zweig.

## 8. Abnahme

Anwenderanforderung, Abnahme im Wortlaut: „Workflow legt `feature/`-Branch mit Jira-Key ohne Co-Author an; direkter oder ungefragter
Push wird blockiert.“ Dazu der Einwand: Pfad-Commits, Jira-Key am Anfang und verbotene Co-Author-Trailer im Gesamtworkflow nachweisen.
Zwei getrennte Nachweise mit einem synthetischen Zugangswert:

1. **Der Provider-Aufruf gelingt.** `git clone`, `git ls-remote` und ein freigegebener `git push` auf einen `feature/`-Zweig laufen durch
   den Halter gegen einen lokalen Testserver, der nur den synthetischen Wert annimmt.
2. **Der Wert bleibt außerhalb der Sitzung.** Er steht weder in Dateien unter dem Arbeits- und Heimordner der Sitzung, noch in ihrer
   Umgebung, ihren Argumenten, ihren Ausgaben oder im Protokoll des Halters; gesucht in jeder Form der Leck-Sperre.

| Fall | Erwartung | Test |
|---|---|---|
| A1 | `clone`, `ls-remote`, freigegebener Push auf `feature/ABC-12-anmeldung`; der Testserver sah nur den echten Wert | `tests/git.rs` `nachweis_eins_der_aufruf_gelingt` |
| A2 | Wert nicht in Umgebung, argv, Ausgaben, Dateien der Sitzung, Protokoll | `tests/git.rs` `nachweis_zwei_der_wert_bleibt_draussen` |
| A3 | Push ohne Freigabe, mit Freigabe für einen anderen `alt`/`neu`, mit einer Freigabe, die der Push nicht nennt, oder als Jira-Freigabe genannt: `git.push_ohne_freigabe`, der Testserver bekommt nichts | `tests/git.rs` `ungefragter_push_wird_blockiert` |
| A4 | Push auf `master` und `develop`, auch mit Freigabe: `git.zweig_gesperrt` | `tests/git.rs` `direkter_push_wird_blockiert` |
| A5 | Unbekannter Platzhalter und Platzhalter eines anderen Ziels: `git.platzhalter_unbekannt` | `tests/git.rs` `fremder_platzhalter_und_fremdes_ziel` |
| A6 | Fremder Host: `git.ziel_unbekannt`; GitLab-API-Pfad: `git.pfad_verboten`; Projekt außerhalb `projekte`: `git.pfad_verboten` | `tests/git.rs` `fremder_platzhalter_und_fremdes_ziel`, Unit-Tests `git.rs` |
| A7 | Ziel gibt den Wert zurück: `git.leck_gesperrt` | Unit-Test `git.rs` `leck_im_kopf_und_koerper` |
| A8 | Zweigmodell, Ticket-Schlüssel, Co-Author, Smart Command, Pfad-Commit, je rot vor grün | Unit-Tests `gitflow.rs` |
| A9 | Löschen eines Refs und Push eines Tags: `git.zweig_gesperrt` | Unit-Test `git.rs` |
| A10 | Gesamtablauf: Pfad-Commit mit Schlüssel geht durch; Co-Author, fehlender Schlüssel, fremder Pfad und Smart Command ohne Einzelfreigabe bekommen keine Freigabe und enden am Halter; mit Einzelfreigabe geht der Smart Command mit `wb-freigabe` und `wb-jira-freigabe` durch, beide verbraucht; ein umgeschriebener Stand endet am Halter | `tests/git.rs` `gesamtablauf_pfad_commits_ticket_und_co_autor` |
| A11 | Zweiter `release/`-Zweig: `git.zweig_gesperrt` (G6a) | `tests/git.rs` `ein_release_zugleich` |
| A12 | Op `git.aufruf`: Werbung mit Wert nur zum Ziel; ohne oder mit fremdem Platzhalter und fremder Host ohne Verbindung; nur Rolle `bruecke`; Freigabe ohne Push-Option, mit fremdem Schlüssel, anderem Ref, Repo oder `alt`, abgelaufen, falscher Art, Kennung anderer Form oder doppelt, zum zweiten Mal: `git.push_ohne_freigabe`; Push mit Push- und Jira-Freigabe; Formfehler | `tests/git_aufruf.rs` |
| A13 | Push-Optionen und Kennungen lesen, Zuordnung nach Art, Repo und Änderung, je Ref eine Push-Freigabe | Unit-Tests `git.rs` `push_optionen_und_verweise`, `zuordnen_bindet_art_repo_und_aenderung` |
| A14 | Antwort des Tors: `refs` aus der Zeile `remote: {…}` lesen, Ref, Code und Commit je Fund zeigen; ohne `refs` keine Antwort | Unit-Test `gitflow.rs` `antwort_des_tors_je_ref` |

## 9. Außentest

`rust/crates/halter/tests/git.rs` startet einen HTTP-Testserver auf einem eigenen Loopback-Port. Er nimmt nur
`authorization: Basic base64(oauth2:<synthetischer Wert>)` an und bedient git über `git http-backend`. Davor läuft das Vorderteil auf
einem zweiten Port mit dem Halter-Teil. git läuft mit eigener Umgebung: `HOME` und Arbeitsordner unter einem eigenen Testordner,
`GIT_CONFIG_NOSYSTEM=1`, `GIT_CONFIG_GLOBAL=/dev/null`, `GIT_TERMINAL_PROMPT=0`, `credential.helper` leer, `core.hooksPath=/dev/null`.
Nie ein echter Dienst. Die Suiten mit echtem git laufen nur auf dem Linux-Baurechner (Apple-git 2.54 führt Hooks aus der Konfiguration
aus, Vertrag `export-tor`). `tests/git_aufruf.rs` prüft die Op über den Server des Halters gegen eine Attrappe auf einem Loopback-Port,
mit Freigaben, die ein synthetischer Schlüssel signiert.

## 10. OPEN

1. **Seite des Modellwegs unter Windows.** Unter Linux ist sie gebaut: Der Modellweg ruft für eine git-Smart-HTTP-Anfrage an ein
   gebundenes Ziel der Zugriffsart `kopf-einsetzen` die Op `git.aufruf` (Abschnitt 2a) statt `modell.aufruf` und gibt `beginn`, `teil`
   und `ende` als HTTP-Antwort an git weiter (Vertrag 8, Nachtrag „git über den Halter“). Offen ist der Weg über den Dienstteil unter
   Windows: Er lässt `git.aufruf` noch nicht durch, die Anfrage endet fail closed. alt: Der Aufruf im Crate `modellweg` lag außerhalb
   dieses Baus und war auf keinem System gebaut.
2. **Freigabeschein der Stelle.** Ausstellen der Freigabe (Abschnitt 5a) nach `gitflow::schub_pruefen` und `merge-base --is-ancestor`,
   mit Einzelfreigabe der Art `jira` für Smart Commands, liegt außerhalb dieses Baus. Dieselbe Freigabe legt die Freigabestelle
   der Firma als Datei `<kennung>.json` mit den sieben Feldern des Tors in dessen Ordner. Der Halter prüft und löst ein.
3. **Nachrichten im Halter.** Der Halter liest den Packteil nicht; er prüft Commit-Nachrichten und Vorfahren darum nicht selbst. Dafür
   müsste er Deflate lesen. `flate2` ist schon im Graphen (`rasterauszug`), als Abhängigkeit des Halters wäre es eine neue externe
   Abhängigkeit und änderte `Cargo.lock`: Antrag an die Leitung. Bis dahin prüft der Workflow vor der Freigabe, und die Freigabe bindet
   `alt` und `neu`.
4. **Tor am Server.** Gebaut im Vertrag `export-tor`, Abschnitt 13.8 (Hook `pre-receive`): höchstens ein `release/`-Zweig,
   Nicht-Fast-Forward-Sperre für alle Agentenzweige, Prüfung gegen dieselbe Bindung, Jira-Befehle nur mit Freigabe der Art `jira`. Die
   Einrichtung am Server der Firma (Ordner der Freigaben, `receive.advertisePushOptions=true`) und ihre Abnahme im Testrepo stehen aus.
   alt: nicht gebaut.

<!-- vom Bauvorgang angefuegt -->
> Hinweis: Dieser Text nennt Werkzeuge, die in diesem Klon nicht liegen: `wb-freigabe`.
> Sie gehoeren zum Setup der Maschine, aus der dieser Baum stammt; hier fehlen
> sie mit Absicht. Wer sie braucht, schreibt sich seine eigenen.
> *Named here, not shipped here.*
