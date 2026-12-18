# Vertrag runner: Runner am Arbeitsrechner (Fassung 1, Entwurf, Stand 16.12.2026)

Der Vertrag legt fest, was der Runner am Arbeitsrechner ist, wer ihn startet, wie er sich ausweist, wie er einen vom Server
vergebenen Lauf annimmt und an den Kern-Dienst gibt und was er dabei protokolliert. Er legt Zweck, Grenzen, Rollen, Aufruf,
Schnittstellen, Codes und die sichtbaren Fälle fest. Gebaut ist das Crate `runner` (`rust/crates/runner`) mit dem Programm
`wb-runner`. alt: „Er legt … fest, bevor Code entsteht. Es gibt noch keinen Rust-Code und kein Crate.“
„(V)“ heißt: in diesem Vertrag festgelegt. „(H)“ heißt: aus den genannten Quellen hergeleitet, nicht gemessen und nicht
entschieden. Alle Namen, Pfade und Werte in Beispielen sind erfunden.

## Herkunft

**Anforderung.** Die Anforderungsliste des Neubaus nennt den Runner unter **A133** („Runner am Arbeitsrechner“). Den Wortlaut
von A133 enthält das Repo nicht. Gesucht wurde in `rust/spec`, `docs`, `planung` und den Dateien `SPEC*.md` nach „runner“ und
„Arbeitsrechner“. Die Nummer steht nur an zwei Stellen, jeweils als Kennung eines anderen Vertrags:

- `rust/spec/gateway/README.md:6` zählt A133 zu den Anforderungen des Gateways.
- `rust/spec/gateway/README.md:420`, wörtlich: „**A133, Runner am Arbeitsrechner (H).** Ein Lauf, den der Server dem Runner
  vergeben hat, ist für das Gateway ein Lauf wie jeder andere. Ob eine Vergabe gültig ist, prüft der Runner; das Gateway kennt
  keine Vergabe. Nach einem Abbruch meldet der Kern-Dienst den Lauf ab, und der Schein ist `gw.schein_unbekannt`: Ein Prozess,
  der den Abbruch überlebt, bekommt keine Antwort mehr. Die Protokollzeile je vergebenem Lauf schreibt der Runner, nicht das
  Gateway; die Kostenzeile dieses Vertrags ersetzt sie nicht.“
- `rust/spec/freigabe-anker/README.md:565-567`, wörtlich: „Dasselbe gilt für jeden anderen Weg des Produkts zwischen Maschinen,
  etwa vom Firmenserver zum Runner am Arbeitsrechner (Gateway-Vertrag, Abschnitt 9a, A133). Ein Auftrag kommt dort nur mit
  Schlüssel an. Sein Ergebnis gilt erst mit einer geprüften Aussage der Gegenstelle, nie allein mit dem Exitcode des Transports.“

Weitere Anforderungen mit eigener Nummer zum Runner gibt es in diesen Pfaden nicht. Der Zweck unten ist deshalb aus diesen drei
Stellen und aus dem Vorläufer hergeleitet (H). Quelle für A133 ist `rust/spec/gateway/README.md`, Abschnitt 9a. Wortlaut der Liste
nicht abgeglichen; die Anforderungsliste des Neubaus liegt außerhalb des Repos (`rust/spec/bruecke/README.md:9`), und der Abgleich
folgt, wenn sie vorliegt (Entscheid des Orchestrators, 16.12.2026, R-1). alt: „Den Wortlaut von A133 prüft der Inhaber der
Anforderungsliste nach (OPEN R-1).“

**Vorläufer im alten Stack** (Herkunft, nicht im Produkt):

- `the previous implementation` beschreibt einen Runner als „kleines Programm am Arbeitsrechner der Person“ (Zeile 9). Er nahm
  Werkzeugaufrufe eines Agenten an, ließ jeden Aufruf von der Entscheidungsstelle prüfen und führte ihn nur bei `erlaubt` in
  der Sandbox aus (Zeilen 9 bis 11). Er war „kein Agent, kein Fernzugang, kein Installer und keine Freigabestelle“ und öffnete
  „keinen Port ins Netz“ (Zeile 13).
- Die Stellvertreter-Regel `R-AGENT-STELLVERTRETER`: Der Runner fragte die Stelle für den Agenten, den er an seinem eigenen Socket
  gemessen hatte, und gab `fuer_pid` und `fuer_marke` „nur aus dieser Messung weiter, nie aus einem Feld der Anfrage“
  (`the previous implementation`).
- Die Rollenregel `R-AGENT-RUNNER-ROLLE`: „die Rolle runner kommt nur über `runner_anmelden` mit der Geräteentscheidung eines
  Menschen; jeder andere Weg ist gesperrt“ (`the previous implementation`). Jeder Neustart brauchte eine neue Freigabe, weil
  die Marke am Prozess hing (`the previous implementation`).
- Spätere Pakete des alten Plans sahen eine „Kopplung über das Netz mit Geräteprüfung“ vor (`the previous implementation`).
- Die Dateien `the previous implementation` und `the previous implementation` benutzen „Runner“ für ein anderes Ding: das Skript, das
  im alten Stack den Harness innerhalb der Sandbox aufrief (etwa `the previous implementation`). Dieser Vertrag meint es nie.
- `the previous implementation` und `the previous implementation` nennen den Runner nur in diesem zweiten Sinn.

**Was sich gegenüber dem Vorläufer ändert (H).** Im Produkt führt der Harness seine Werkzeuge selbst im Einschluss aus.
`wb-gate` entscheidet vor jedem Werkzeugaufruf (Vertrag `gate`, Abschnitt 1), und über Schreibaufrufe von MCP-Servern
entscheiden Hub und Stelle (Vertrag 6, Abschnitt 4). Ein zweiter Ausführer für Werkzeugaufrufe neben dem Harness wäre eine
zweite Tür mit eigenen Regeln. Der Runner dieses Vertrags führt deshalb keine Werkzeugaufrufe aus. Er nimmt **Vergaben** an:
Läufe, die der Server diesem Arbeitsrechner zuteilt (Entscheid des Orchestrators, 16.12.2026, R-2). alt: „Die Gegenentscheidung,
den Vorläufer als Werkzeug-Ausführer fortzuführen, steht als OPEN R-2.“

**Gegenseite.** Die Vergabestelle am Server hat einen eigenen Vertrag `vergabe` (`rust/spec/vergabe/README.md`), geschrieben vor dem
Bau des Runners (Entscheid des Orchestrators, 16.12.2026, R-3). Er ist die einzige Stelle der Formen von Kopplung, Abholen, Vergabe,
Abbruch und Ausgang. Dieser Vertrag legt nur fest, wie der Runner sie prüft und was er damit tut.

**Verwandte Verträge:** `start` (Vertrag 1, Start-Struktur und „Lauf starten“), `dienst` (Kern-Dienst, Ereignis `Starten`,
DI12), `stelle` (Vertrag 6, Aufrufer und Vorgänge), `gate` (Werkzeugaufrufe), `gateway` (Abschnitt 9a), `freigabe-anker`
(Abschnitt 7, Weg zwischen Maschinen), `halter` (Schlüssel außerhalb der Sitzung), `protokollzeile` (Vertrag 5),
`windows-einschluss` und `peerkanal`.

## Dateien

| Pfad | Inhalt |
|---|---|
| `README.md` | dieser Vertrag |
| `bau-faelle.py` | baut `faelle/` mit festen Schlüsseln und Signaturen nach RFC 8032; `--pruefen` vergleicht Byte für Byte |
| `faelle/ru-NN.json` | je Fall eine Datei: Lage, Nachricht des Servers als Text und Soll (Abschnitt 10) |

alt: „`faelle/` noch nicht angelegt; die Form der Fälle steht erst fest, wenn die Form der Vergabe entschieden ist (OPEN R-4)“.

## 1. Zweck und Grenze

**Zweck (H, aus A133).** Der Runner ist ein Programm am Arbeitsrechner einer Person. Er nimmt Vergaben des Firmenservers an,
prüft jede Vergabe, gibt eine gültige Vergabe als Start an den Kern-Dienst derselben Person, meldet dem Server den Ausgang als
geprüfte Aussage und schreibt je Vergabe eine Protokollzeile. Auf einen Abbruch des Servers hin beendet er die Sitzung über den
Kern-Dienst.

**Was der Runner nicht ist (V):**

| Baustein | Was er tut | Abgrenzung zum Runner |
|---|---|---|
| `lauf` („Lauf starten“, Vertrag 1) | startet genau einen Harness im Einschluss, prüft Startdatei und Einschluss | Der Runner ruft `lauf` nie selbst auf. Er gibt die Start-Struktur an den Kern-Dienst, und dieser startet `lauf` (DI12 Punkt 3.6). |
| `dienst` (Kern-Dienst) | hält die Sitzungen der Person, ihre PTYs und die Betrachter, vergibt die Kennung `s-<n>`, ruft `sitzung.starten` an der Stelle | Der Runner ist ein Client des Dienstes wie die Brücke. Er hält keine PTY, kein Raster und keine Sitzungskennung selbst. |
| `traeger` | Träger zwischen Terminal und Zustandskern | keine Berührung |
| `stelle` (Vertrag 6) | entscheidet, führt nichts aus | Der Runner entscheidet nichts, was die Stelle entscheidet. Er ist kein Aufrufer der Stelle (Abschnitt 2.4). |
| `gate` | entscheidet je Werkzeugaufruf im Einschluss | Der Runner sieht keine Werkzeugaufrufe. |
| `halter` | hält Modellschlüssel außerhalb der Sitzung | Der Runner hält keinen Modellschlüssel und keinen Schein des Gateways. |

Der Runner ist außerdem kein Agent, kein Fernzugang, kein Installer, keine Freigabestelle und kein Terminal (V, übernommen aus
`the previous implementation`). Er öffnet keinen hörenden Port, weder ins Netz noch auf Loopback (V). Die Verbindung zum Server
baut er selbst nach außen auf. Er führt nie einen Befehl aus einer Vergabe aus, außer über den Start, den der Kern-Dienst nach
Vertrag 1 prüft (V).

**Grenze (H).** Der Runner läuft unter dem Konto der Person. Er kann nie mehr, als die Person mit dem Kern-Dienst selbst kann.
Eine Vergabe gibt einem Lauf keine Route, keine Klasse und keinen Ordner, die die Start-Prüfung (Vertrag 1, Stufen 1 bis 17)
und die Stelle (`sitzung.starten`) nicht ohnehin zuließen.

## 2. Rolle und Rechte

### 2.1 Wer den Runner startet (V für Ubuntu, H für Windows)

- **Ubuntu.** Das Paket liefert eine Unit des Nutzerdienstes (`systemd --user`), wie beim Kern-Dienst (Vertrag `dienst`,
  Abschnitt 1). Die Unit startet `wb-runner dienst`. Sie ist nach der Installation aus und wird erst mit der Kopplung
  (Abschnitt 2.3) aktiviert. Der Runner läuft nie als root und nie mit Fähigkeiten.
- **Windows.** Der Runner läuft als Prozess der Person in ihrer Anmeldesitzung. Er startet über eine Aufgabe bei der Anmeldung,
  die das Paket anlegt (Entscheid des Orchestrators, 16.12.2026, R-6). Die Form der Aufgabe legt der Paketvertrag fest. alt: „Den
  Startweg (Aufgabe bei der Anmeldung oder Start durch den Kern-Dienst) legt der Paketvertrag fest (OPEN R-6).“
- **macOS.** Der Runner startet nicht und endet mit Exit 69, `runner.plattform`, bis der Vertrag `macos-einschluss` gebaut ist
  (Entscheid des Orchestrators, 16.12.2026, R-7). alt: „offen (OPEN R-7).“
- Ein Agent startet den Runner nie, und kein Prozess im Einschluss erreicht ihn (Abschnitt 2.5).

### 2.2 Konto (V)

Der Runner läuft unter dem Konto der Person, deren Kern-Dienst er bedient. Grund (H): Der Socket des Kern-Dienstes hat nur
Ordner- und Dateirechte, die Grenze ist der Ordner 0700 unter `$XDG_RUNTIME_DIR/werkbank/` (Vertrag `dienst`, Abschnitt 1).
Ein eigenes Dienstkonto erreichte den Socket nur, wenn der Dienst eine Peer-Prüfung bekäme. Ein Runner unter eigenem Konto ist
deshalb erst mit dieser Prüfung möglich und darf den Vertrag dann verschärfen (Entscheid des Orchestrators, 16.12.2026, R-5:
bis dahin das Konto der Person). alt: „(OPEN R-5)“.

### 2.3 Ausweis gegenüber dem Server: Kopplung (V)

- **Gerätschlüssel.** Bei der Kopplung erzeugt der Runner ein Schlüsselpaar Ed25519. Der private Schlüssel verlässt den
  Zustandsordner des Runners nie (Abschnitt 5). Der Server kennt nur den öffentlichen Schlüssel.
- **Kopplung nur mit einem Menschen.** Die Rolle `runner` eines Geräts entsteht nur, wenn ein Mensch die Kopplung am Server
  bestätigt, mit dem Nachweis, den der Server für Freigaben verlangt. Kein Prozess gibt sich die Rolle selbst. Das ist die Regel
  `R-AGENT-RUNNER-ROLLE` des Vorläufers, übertragen auf den Server. Den Vorgang am Server legt der Vertrag des Servers fest
  (Vertrag `vergabe`, Abschnitt 3). alt: „(OPEN R-3).“
- **Bindung.** Eine Kopplung bindet genau ein Gerät an genau eine Person. Der Runner führt die Personenkennung der Kopplung
  in seinem Zustand. Eine Vergabe für eine andere Person lehnt er ab (`runner.person_fremd`).
- **Neustart.** Anders als im Vorläufer braucht ein Neustart des Runners keine neue Kopplung (V). Grund (H): Die Marke des
  Vorläufers hing am Prozess, der Gerätschlüssel hängt am Zustandsordner. Eine Kopplung endet durch Widerruf am Server, durch
  Löschen des Zustandsordners oder durch `wb-runner entkoppeln`.
- **Schlüssel des Servers.** Bei der Kopplung legt der Runner den öffentlichen Schlüssel des Servers ab. Jede Vergabe trägt
  eine Signatur mit diesem Schlüssel. Ein Schlüsselwechsel des Servers braucht eine neue Kopplung (Entscheid des Orchestrators,
  16.12.2026, R-4). alt: „(V; einfachste Form, OPEN R-4)“. Den Schlüssel nimmt der Runner nur an, wenn sein sha256 mit dem zweiten
  Teil des Kopplungscodes beginnt (Vertrag `vergabe`, Abschnitt 3.1).

### 2.4 Stellvertreter-Regel (V)

Der Vorläufer fragte die Stelle als Stellvertreter für einen gemessenen Agenten (`fuer_pid`). Im Produkt gilt stattdessen:

1. **Der Runner fragt die Stelle nie.** Er ist keine Aufruferart von Vertrag 6, Abschnitt 3, und bekommt keinen Kanal der
   Stelle. Die Stelle befragt für einen vergebenen Lauf der Kern-Dienst mit `sitzung.starten`, wie für jeden anderen Start.
2. **Der Runner handelt nur für die gekoppelte Person.** Er setzt die Person nie aus einem Feld der Vergabe, sondern prüft, dass
   die Vergabe die gekoppelte Person nennt. Der Kern-Dienst trägt die Person aus seiner eigenen Startdatei.
3. **Der Runner gibt nie mehr weiter, als die Vergabe trägt.** Er ergänzt keine Route, keinen Kunden, keinen Ordner und keinen
   Marker. Er gibt die Start-Struktur der Vergabe unverändert an den Dienst; nur `sitzung` fehlt, die vergibt der Dienst.
4. **Der Runner glaubt keinem Exitcode eines Transports.** Ein Ergebnis meldet er dem Server erst, wenn der Kern-Dienst es
   gemeldet hat (`Gestartet`, `Sitzungsliste` mit `beendet`), wie `rust/spec/freigabe-anker/README.md:565-567` verlangt.

### 2.5 Unerreichbar für den Agenten (V)

Die Eigenschaft folgt der des Such-Prozesses (Vertrag 1, „Der Such-Prozess ist für den Agenten unerreichbar (E3)“):

- Der Agent kann dem Runner kein Signal senden, seine Umgebung und seinen Speicher nicht lesen und ihn nicht anhängen.
  Unter Ubuntu trägt das der eigene PID-Raum des Einschlusses. Der Runner setzt als Erstes `prctl(PR_SET_DUMPABLE, 0)`.
- Der Zustandsordner des Runners wird nie in einen Einschluss gebunden. Unter Windows bekommt die SID des Einschlusses
  (Vertrag `windows-einschluss`) kein Recht auf den Zustandsordner.
- Der Runner hat keinen eigenen Socket, also gibt es nichts, was in einen Einschluss gebunden werden könnte.

## 3. Aufruf und Lebenszyklus

### 3.1 Aufrufe (V)

| Aufruf | Wirkung | Exit |
|---|---|---|
| `wb-runner --version` | eine Zeile `wb-runner <fassung>` auf stdout | 0 |
| `wb-runner koppeln` | liest den einmaligen Code der Kopplung als eine Zeile von stdin, erzeugt den Gerätschlüssel, meldet ihn mit dem Code beim Server an, gibt nach `wartet` den Fingerabdruck des Schlüssels als eine Zeile auf stdout aus und wartet auf die Bestätigung eines Menschen am Server, höchstens 600 s (Abschnitt 15) | 0 gekoppelt; 64 mit `--code` (`runner.code_argument`); 75 Frist ohne Bestätigung; 77 abgelehnt oder Sperre nach Widerruf; 78 Konfiguration; 74 Zustandsordner |
| `wb-runner dienst` | Hauptschleife (Abschnitt 3.2) bis SIGTERM oder SIGINT | 0 nach Signal; 78 Konfiguration; 74 Zustandsordner; 69 nicht gekoppelt oder Plattform ohne Bau |
| `wb-runner stand` | eine JSON-Zeile mit `gekoppelt`, `server_erreichbar`, `vergaben_offen`, `sitzungen`; nie ein Schlüssel, nie eine Person | 0; 69 nicht gekoppelt |
| `wb-runner entkoppeln` | löscht Gerätschlüssel und Kopplung, meldet den Widerruf dem Server, wenn er erreichbar ist | 0; 74 Zustandsordner |

alt (Zeile `koppeln`): „`wb-runner koppeln --code <code>` | erzeugt den Gerätschlüssel, meldet ihn mit dem einmaligen Code der
Kopplung beim Server an und wartet auf die Bestätigung eines Menschen am Server, höchstens 600 s | 0 gekoppelt; 75 Frist ohne
Bestätigung; 77 abgelehnt; 78 Konfiguration; 74 Zustandsordner“.

Die Exitcodes folgen den Codes der anderen Programme des Produkts (64 Aufruf, 69 nicht verfügbar, 74 Ein- oder Ausgabe,
75 vorübergehend, 77 verweigert, 78 Konfiguration). Jeder Exitcode ungleich 0 schreibt genau eine Zeile
`wb-runner: <code> <grund>` auf stderr. Ein Aufruf ohne bekannten Unterbefehl endet mit 64.

### 3.2 Hauptschleife `wb-runner dienst` (V)

1. **Konfiguration lesen** (Abschnitt 5). Fehlt sie oder ist sie unsicher: Exit 78.
2. **Zustandsordner prüfen**: eigen, 0700, kein Verweis. Sonst Exit 74. Reste einer abgebrochenen Vergabe räumt der Runner
   hier weg und meldet sie beim nächsten Kontakt als `abgebrochen` (Abschnitt 6).
3. **Kopplung prüfen**: Gerätschlüssel, Schlüssel des Servers und Person vorhanden. Sonst Exit 69, `runner.nicht_gekoppelt`.
4. **Kern-Dienst verbinden** als Client am Socket aus der Konfiguration, mit der Prüfung des Elternordners wie `lauf`
   (eigen wie 0700, nicht umgelenkt). Scheitert das, wartet der Runner und versucht es erneut. Er nimmt bis dahin keine Vergabe an.
5. **Server verbinden** über den Transport (Abschnitt 4.1). Scheitert das, wartet der Runner mit wachsendem Abstand
   (1 s bis 60 s) und versucht es erneut.
6. **Vergaben annehmen und prüfen** in der Reihenfolge von Abschnitt 4.2, eine nach der anderen.
7. **Gültige Vergabe starten** über `Starten` am Kern-Dienst (Abschnitt 4.3), Ausgang an den Server melden.
8. **Sitzungen beobachten** über die `Sitzungsliste` des Dienstes. Endet eine vergebene Sitzung, meldet der Runner `beendet`
   mit `code` und `grund` aus der Liste.
9. **Abbruch des Servers** (`abbrechen` mit Vergabekennung): `Beenden` an den Dienst. Gemeldet wird `abgebrochen` erst, wenn die
   Sitzungsliste die Sitzung als `beendet` zeigt.
10. **SIGTERM, SIGINT**: keine neue Vergabe mehr; laufende Sitzungen bleiben im Dienst unberührt (V). Grund (H): Die Sitzung
    gehört dem Dienst, nicht dem Runner. Eine Abmeldung beim Server gibt es in Fassung 1 nicht; der Server sieht nur, dass
    der Runner keine Vergaben mehr abholt.

### 3.3 Nebenläufigkeit (V)

Der Runner prüft und startet Vergaben streng nacheinander. Gleichzeitig laufende vergebene Sitzungen begrenzt der Dienst
(höchstens 8, DI12 Punkt 3.3); eine Ablehnung `zu_viele_sitzungen` gibt der Runner als Ausgang weiter.

## 4. Schnittstellen

### 4.1 Server

**Formen und Transport stehen im Vertrag `vergabe`, Abschnitt 4** (Entscheid des Orchestrators, 16.12.2026, R-4: eine Form an genau
einer Stelle). Hier gelten nur diese Regeln des Runners:

- **Richtung.** Nur der Runner baut die Verbindung auf (V). Der Server erreicht den Arbeitsrechner nie von sich aus.
- **Abholen.** Der Runner holt mit `abholen` (Vertrag `vergabe`, Abschnitt 4.2), höchstens eine Anfrage zugleich. Er führt `folge`
  im Zustandsordner (`kopplung.json`) und schreibt den neuen Wert, bevor er die Anfrage sendet.
- **Ausgang.** Jeder Ausgang geht als `ausgang` mit dem Gerätschlüssel signiert hinaus. Ausgänge ohne Antwort `angenommen` oder
  `bekannt` sendet der Runner nach einer Unterbrechung in ihrer Reihenfolge erneut, je mit neuer `folge`.
- **Antworten.** Jede Antwort auf `abholen` und `ausgang` prüft der Runner vor jeder Wirkung: Signatur der Vergabestelle, `geraet`
  und `folge` der Anfrage (Vertrag `vergabe`, Abschnitt 15; Abschnitt 16). Eine Antwort, die das nicht besteht, wirkt nicht.
- **Widerruf.** Auf ein `vg.widerrufen`, das diese Prüfung besteht, legt der Runner die Sperre `sperre` im Zustandsordner an, löscht
  Gerätschlüssel, Kopplung, `vergaben.jsonl` und zuletzt die Sperre und endet mit Exit 77 (Vertrag `vergabe`, Abschnitte 5 und 15).
  Scheitert das Löschen, bleibt die Sperre stehen, bis die Person `wb-runner entkoppeln` aufruft (Abschnitt 16). alt: „Auf
  `vg.widerrufen` legt der Runner die Sperre `sperre` im Zustandsordner an und endet mit Exit 77 (Vertrag `vergabe`, Abschnitt 5).
  Er löscht Gerätschlüssel und Kopplung nicht selbst; das tut die Person mit `wb-runner entkoppeln` (Abschnitt 15).“ Davor alt:
  „Auf `vg.widerrufen` löscht der Runner Gerätschlüssel und Kopplung und endet mit Exit 77“.

alt (bis zum Vertrag `vergabe`): Überschrift „4.1 Server (Entwurf; die Gegenseite hat noch keinen Vertrag)“; „**Transport (H,
Vorschlag).** HTTPS zur Adresse aus der Konfiguration, mit festgelegtem Schlüssel des Servers. Der Runner holt Vergaben mit langem
Abruf und sendet Ausgänge als einzelne Anfragen. Ob der Weg über das Gateway oder einen eigenen Endpunkt läuft, entscheidet der
Vertrag des Servers (OPEN R-3).“ Die folgenden Formen stehen seitdem im Vertrag `vergabe` und gelten hier nicht mehr selbst; der
Ausgang trägt dort zusätzlich `folge`:

- **Zeilenform (V).** Je Nachricht ein JSON-Objekt in RFC 8785, UTF-8 ohne BOM, höchstens 65 536 Byte, streng gelesen wie der
  Rahmen der Stelle (Vertrag 6, Abschnitt 13.3: kein Schlüssel doppelt, keine Zahl außerhalb von JSON, kein Text davor oder
  danach). Die Grenze ist die des Anker-Transports (`rust/spec/freigabe-anker/README.md`, Abschnitt 8.1).
- **Vergabe (V, Form vorläufig).**

  ```json
  {"art": "vergabe", "fassung": 1, "vergabe": "vg-1765843200000-7", "geraet": "<sha256 des öffentlichen Gerätschlüssels>",
   "person": "ps_0123456789abcdef0123456789abcdef", "ausgestellt_ms": 1765843200000, "ablauf_ms": 1765843260000,
   "start": {"…": "Start-Struktur nach Vertrag 1, ohne sitzung"}, "signatur": "<base64 Ed25519 über die Bytes ohne signatur>"}
  ```

  `vergabe` hat die Form `^vg-[0-9]{1,15}-[1-9][0-9]{0,9}$`. `person` ist das Pseudonym der Form von Vertrag 6, Abschnitt 4.
  Die Form ist geschlossen; ein weiteres Feld lehnt ab.
- **Abbruch (V).** `{"art": "abbrechen", "fassung": 1, "vergabe": …, "geraet": …, "ausgestellt_ms": …, "signatur": …}`.
- **Ausgang an den Server (V).** `{"art": "ausgang", "fassung": 1, "vergabe": …, "geraet": …, "ergebnis": <Wort>, "code": <Code
  oder null>, "sitzung": <s-n oder null>, "zeit_ms": …, "signatur": <Ed25519 mit dem Gerätschlüssel>}`. `ergebnis` ist
  `abgelehnt`, `gestartet`, `beendet` oder `abgebrochen`. Je Vergabe gibt es höchstens einen Ausgang `abgelehnt` oder
  `gestartet` und danach höchstens einen `beendet` oder `abgebrochen`.

### 4.2 Prüfreihenfolge einer Vergabe (V)

Die erste verletzte Stufe nennt den Code. Keine Stufe startet etwas.

| Stufe | Prüfung | Code |
|---|---|---|
| 1 | Nachricht höchstens 65 536 Byte, streng gelesen, Form geschlossen | `runner.form` |
| 2 | `fassung` ist 1 | `runner.fassung_unbekannt` |
| 3 | Signatur mit dem Schlüssel des Servers aus der Kopplung | `runner.signatur` |
| 4 | `geraet` ist dieses Gerät | `runner.geraet_fremd` |
| 5 | `person` ist die gekoppelte Person | `runner.person_fremd` |
| 6 | `ausgestellt_ms` höchstens 60 000 ms nach der eigenen Uhr, `ablauf_ms` nach der eigenen Uhr noch nicht erreicht, `ablauf_ms - ausgestellt_ms` höchstens 600 000 | `runner.frist` |
| 7 | `vergabe` noch nie gesehen (Liste im Zustandsordner, Abschnitt 5) | `runner.vergabe_doppelt` |
| 8 | `start` ohne `sitzung` und ohne `marker` | `runner.start_feld` |
| 9 | Kern-Dienst verbunden | `runner.dienst_fehlt` |

Die Form der Start-Struktur selbst prüft der Runner nicht ein zweites Mal (V). Er gibt sie dem Dienst, und der Dienst prüft sie
mit dem Crate `start` (DI12 Punkt 3.1 und 3.2). Eine Ablehnung des Dienstes gibt der Runner als `code` unverändert weiter
(etwa `start.kunde_route_gesperrt`). Eine Vergabe mit einer Kennung, die schon abgelehnt wurde, bleibt verbraucht (Stufe 7).

**Nachtrag 16.12.2026 zu den Stufen (V).**

- Stufe 1 prüft die Form aus Vertrag `vergabe`, Abschnitt 4.1 und 4.3: Feldmenge, Typen, die Formen von `vergabe`, `geraet`,
  `person` und `signatur`, Zeiten im Bereich, `start` ein Objekt. `fassung` muss in Stufe 1 nur eine Ganzzahl sein; ihren Wert
  prüft Stufe 2. Eine `art` außer `vergabe` und `abbrechen` ist `runner.form`.
- Stufe 7 sendet keinen Ausgang. Grund: Zur ersten Vergabe mit dieser Kennung gibt es schon einen, und ein zweiter wäre am Server
  `vg.ausgang_widerspruch`. alt: In Abschnitt 7 stand für `runner.vergabe_doppelt` der Ausgang `abgelehnt`.
- Stufe 6 verlangt zusätzlich `ablauf_ms` größer als `ausgestellt_ms` (Vertrag `vergabe`, Abschnitt 13, Punkt 5).
- Die Stufen 1 bis 9 baut das Crate `vergabe` (Modul `empfang`); der Runner ruft sie (Vertrag `vergabe`, Abschnitt 13).
- Ein `abbrechen` durchläuft die Stufen 1 bis 4. Danach muss `vergabe` gesehen sein, sonst `runner.vergabe_unbekannt` ohne Ausgang.
  Hat die Vergabe schon einen Endausgang, tut der Runner nichts weiter.

### 4.3 Kern-Dienst (V)

- **Socket.** Der Socket des Dienstes kommt aus der Konfiguration des Runners, nie aus einer Vergabe.
- **Rahmen.** Der Runner spricht die Rahmen des Dienstes nach Vertrag `dienst`, Abschnitt 5 (DI3), wie die Brücke. Er benutzt
  als Ereignisse nur `Starten {"start": …}` (DI12 Punkt 3) und `Beenden {"sitzung": …}` (DI12 Punkt 6) und liest `Gestartet`,
  `Ablehnung` und `Sitzungsliste`.
- **Zuordnung.** Die Antwort `Gestartet {"sitzung": "s-<n>"}` geht nur an den Absender (DI12 Punkt 3.7). Der Runner ordnet die
  Kennung der Vergabe zu und führt die Zuordnung im Zustandsordner.
- **Kein Starten am Dienst vorbei.** Der Runner startet nie `lauf`, nie einen Harness und nie ein anderes Programm.

### 4.4 Gateway und Halter (H)

Ein vergebener Lauf meldet sich am Gateway wie jeder andere Lauf an (`rust/spec/gateway/README.md:420`). Der Runner sieht
weder den Schein des Gateways noch einen Modellschlüssel des Halters und reicht keinen davon weiter.

## 5. Konfiguration und Zustand

### 5.1 Konfiguration (V)

`{"fassung": 1, "server": "https://…", "dienst_socket": "/abs/pfad", "zustand": "/abs/pfad"}`. Die Form ist geschlossen.
Das Paket oder ein Admin schreibt sie, nie der Runner und nie ein Agent.

- **Ubuntu.** `/etc/werkbank/runner.json`, gelesen mit dem Leser der Vorgabe (`vorgabe_leser`, Eigentümer root, jeder Ordner von
  `/` an, kein Verweis, weder Gruppe noch andere dürfen schreiben). Der Zustand liegt unter `/var/lib/werkbank/<nutzer>/runner/`
  (0700, eigen), neben dem Zustandsordner der Installation (Vertrag 1, „Zustandsordner der Installation“).
- **Windows (H).** `%ProgramData%\agent-workbench\runner\<SID>\runner.json`, gelesen wie die eigenen Dateien von `lauf`
  (Ort ohne Umgebung, Prüfung des Volumes, Vertrag 1, Schritt 3 unter Windows). Der Zustand liegt unter `%LOCALAPPDATA%` der Person
  in einem Ordner `agent-workbench\runner`, mit einer DACL nur für die Person (Entscheid des Orchestrators, 16.12.2026, R-6).
  alt: „Den Ort des Zustands legt der Paketvertrag fest (OPEN R-6).“

### 5.2 Zustandsordner (V)

| Datei | Modus | Inhalt |
|---|---|---|
| `geraet.key` | 0600 | privater Gerätschlüssel |
| `kopplung.json` | 0600 | öffentlicher Schlüssel des Servers, Pseudonym der Person, sha256 des eigenen öffentlichen Schlüssels |
| `vergaben.jsonl` | 0600 | je gesehener Vergabe eine Zeile mit Kennung, `ablauf_ms`, Ergebnis und Sitzung; Einträge nach `ablauf_ms` plus 24 h dürfen weg |
| `sperre` | 0600 | nur nach `vg.widerrufen`: `{"code":"vg.widerrufen","fassung":1}`; solange sie da ist, starten `koppeln` und `dienst` nichts (Abschnitt 15) |

Der Ordner liegt außerhalb jedes Arbeitsordners und jedes Einschlusses. Die Datei `vergaben.jsonl` hält die Einmaligkeit auch
über einen Neustart. Scheitert das Schreiben eines Eintrags, startet der Runner die Vergabe nicht (fail closed,
`runner.zustand`).

## 6. Protokollzeilen (V, Vorschlag an Vertrag 5)

Je Vergabe schreibt der Runner Zeilen in die Kette nach Vertrag 5, Quelle `runner`, Datei `runner-<JJJJ-MM>.jsonl` im
Zustandsordner. Die Zeilenart ist neu und kommt in das Register von Vertrag 5 (Entscheid des Orchestrators, 16.12.2026, R-8; den
Eintrag schreibt der Inhaber von Vertrag 5). alt: „gehört in das Register von Vertrag 5 (OPEN R-8)“.

```json
{"art": "runner.vergabe", "vergabe": "vg-…", "ergebnis": "gestartet", "code": null, "sitzung": "s-3",
 "start_sha256": "<sha256 der kanonischen Start-Struktur>"}
```

- Je Ausgang eine Zeile (`abgelehnt`, `gestartet`, `beendet`, `abgebrochen`). Erst die Zeile mit `sync`, dann der Ausgang an
  den Server. Scheitert die Zeile, meldet der Runner `abgelehnt` mit `runner.protokoll` und startet nichts.
- Keine Zeile nennt eine Person, einen Pfad, einen Inhalt der Start-Struktur außer ihrem sha256 oder einen Schlüssel (A12, A104).
- Eine Ablehnung der Stufen 1 bis 3 (Abschnitt 4.2) schreibt eine Zeile ohne `vergabe`, weil die Kennung dann nicht geprüft
  ist; der Runner meldet sie dem Server nicht.

## 7. Codes (V)

| Code | Bedeutung | Ausgang |
|---|---|---|
| `runner.form` | Nachricht zu groß, nicht streng lesbar oder Form offen | keiner (Zeile ohne Kennung) |
| `runner.fassung_unbekannt` | `fassung` nicht 1 | keiner |
| `runner.signatur` | Signatur des Servers ungültig | keiner |
| `runner.geraet_fremd` | Vergabe für ein anderes Gerät | `abgelehnt` |
| `runner.person_fremd` | Vergabe für eine andere Person | `abgelehnt` |
| `runner.frist` | Vergabe zu früh, abgelaufen oder zu lang gültig | `abgelehnt` |
| `runner.vergabe_doppelt` | Kennung schon gesehen | keiner (Nachtrag in Abschnitt 4.2; alt: `abgelehnt`) |
| `runner.vergabe_unbekannt` | `abbrechen` zu einer nie gesehenen Vergabe (Nachtrag 16.12.2026) | keiner |
| `runner.plattform` | System ohne Bau, etwa macOS (Abschnitt 2.1) | Exit 69 |
| `runner.dienst_weg` | Verbindung zum Dienst verloren, Sitzung nicht mehr in der Liste (Abschnitt 8) | `beendet` |
| `runner.start_feld` | `sitzung` oder `marker` in der Start-Struktur | `abgelehnt` |
| `runner.dienst_fehlt` | Kern-Dienst nicht verbunden | `abgelehnt` |
| `runner.zustand` | Zustandsordner nicht schreibbar | `abgelehnt` |
| `runner.protokoll` | Protokollzeile nicht schreibbar | `abgelehnt` |
| `runner.nicht_gekoppelt` | keine Kopplung | Exit 69 |
| `runner.start_unklar` | `Starten` hat den Dienst erreicht, ob eine Sitzung läuft, ist nicht bekannt (Abschnitt 15) | `abgelehnt` |
| `runner.code_argument` | `koppeln` mit `--code`; der Code kommt nur über stdin (Abschnitt 15) | Exit 64 |
| `runner.antwort` | Antwort der Vergabestelle ohne Signatur, mit fremder Signatur oder an ein anderes Gerät oder eine andere Anfrage gebunden (Abschnitt 16) | keiner; Exit 77 bei `koppeln` |
| Code des Dienstes | `start.<code>`, `zu_viele_sitzungen` und die anderen Gründe von DI12 Punkt 3 | `abgelehnt`, Code unverändert |

Die festen Gründe zu den Codes legt der Bau fest; sie sind ASCII und nennen nie Pfad, Person oder Inhalt.

## 8. Fehler und Abbruch (V)

- **Fail closed.** Jede Stufe, die nicht sicher entscheiden kann, lehnt ab. Es gibt keinen stillen Erfolg.
- **Server nicht erreichbar.** Keine neue Vergabe. Laufende vergebene Sitzungen laufen weiter, weil sie dem Dienst gehören.
  Ausgänge, die der Server noch nicht bestätigt hat, sendet der Runner nach der Wiederverbindung in ihrer Reihenfolge. In
  Fassung 1 gibt es keine Frist, nach der laufende Sitzungen ohne Verbindung enden (Entscheid des Orchestrators, 16.12.2026,
  R-9). alt: „Ob laufende Sitzungen nach einer Frist ohne Verbindung enden sollen, ist offen (OPEN R-9).“
- **Kern-Dienst weg.** Endet die Verbindung zum Dienst, meldet der Runner jede vergebene Sitzung ohne Ende als `beendet` mit
  Code `runner.dienst_weg`, sobald er sie in einer neuen Sitzungsliste nicht mehr findet oder der Dienst neu gestartet ist.
- **Absturz des Runners.** Nach dem Neustart gleicht er `vergaben.jsonl` mit der Sitzungsliste des Dienstes ab. Eine Vergabe
  ohne Ausgang und ohne Sitzung meldet er als `abgelehnt` mit `runner.start_unklar`, denn der Runner sichert sie vor `Starten`
  als gesehen, und ohne Zuordnung in der Liste sagt nichts, dass keine Sitzung läuft (Abschnitt 15). alt: „Eine Vergabe ohne
  Ausgang und ohne Sitzung meldet er als `abgebrochen`.“
- **Abbruch während der Prüfung.** Kommt `abbrechen` für eine Vergabe, die noch nicht gestartet ist, wird sie nicht gestartet
  und als `abgebrochen` gemeldet.

## 9. Windows und Ubuntu

| Punkt | Ubuntu | Windows |
|---|---|---|
| Start | Unit des Nutzerdienstes (V) | Aufgabe bei der Anmeldung, Prozess der Person (R-6; alt: „(H, OPEN R-6)“) |
| Zustand | `/var/lib/werkbank/<nutzer>/runner/`, 0700 (V) | `%LOCALAPPDATA%\agent-workbench\runner`, DACL nur für die Person (R-6) |
| Konfiguration | `/etc/werkbank/runner.json`, root-eigen (V) | `%ProgramData%\agent-workbench\runner\<SID>\runner.json` (H) |
| Socket des Dienstes | Unix-Socket unter `$XDG_RUNTIME_DIR/werkbank/` (V) | AF_UNIX über `winsys::UnixKlient`, Elternordner eigen wie 0700 (H, wie `lauf` Schritt 1) |
| Trennung vom Agenten | PID-Raum des Einschlusses, `PR_SET_DUMPABLE` 0 (V) | SID des Einschlusses ohne Recht auf den Zustandsordner (H) |
| Schlüssel | Datei 0600 im Zustandsordner (V) | Datei mit DACL nur für die Person (H) |

**macOS:** Der Runner startet dort nicht (Exit 69, `runner.plattform`), bis der Vertrag `macos-einschluss` gebaut ist
(Entscheid des Orchestrators, 16.12.2026, R-7). alt: „(OPEN R-7)“.

## 10. Sichtbare Fälle (Soll)

Die Prüfung einer Nachricht des Servers (Abschnitt 4.2) hat seit dem Entscheid zu R-4 Falldateien in `faelle/`. Die übrigen Zeilen
der Tabelle bleiben Soll, bis der Bau einen Prüfaufbau mit Dienst-Attrappe hat. alt: „Die Falldateien folgen, wenn die Form der
Vergabe entschieden ist (OPEN R-4). Bis dahin gilt diese Tabelle als Soll.“

**Falldateien (V).** `python3 rust/spec/runner/bau-faelle.py` schreibt sie, `--pruefen` vergleicht die Dateien Byte für Byte mit
einem neuen Lauf (Exit 0 gleich, 1 verschieden). Das Skript hat eine eigene Ed25519 nach RFC 8032, Abschnitt 6, und prüft sie vor
jedem Lauf gegen den Testvektor 1 aus RFC 8032, Abschnitt 7.1; weicht sie ab, schreibt es nichts. Die Schlüssel kommen aus festen,
erfundenen Seeds. Eine Datei hat die Form:

```json
{"fall": "RU-01", "titel": "…", "lage": {"uhr_ms": …, "kopplung": {"person": "ps_…", "geraet": "<64 Hex>",
 "server_schluessel": "<base64>"}, "gesehen": ["vg-…"], "dienst": "verbunden" | "fehlt", "dienst_antwort": {…} | null},
 "nachricht": "<Bytes der Nachricht als Text>",
 "erwartet": {"code": "<code>" | null, "starten": {…} | null, "ausgang": {"ergebnis": …, "code": …, "sitzung": …} | null}}
```

`dienst_antwort` ist die Antwort der Attrappe auf `Starten`: `{"gestartet": "s-<n>"}` oder `{"ablehnung": "<code>"}`. `starten` ist
die Start-Struktur, die der Runner dem Dienst geben muss; `null` heißt, er sendet kein `Starten`. `ausgang` nennt die Felder des
Ausgangs ohne `folge`, `zeit_ms` und `signatur`.

| Nr | Lage | Soll |
|---|---|---|
| RU-01 | gültige Vergabe, Dienst verbunden, Start zulässig | `Starten` am Dienst, Zeile `gestartet`, Ausgang `gestartet` mit `s-<n>` |
| RU-02 | Vergabe mit 65 537 Byte | keine Zeile mit Kennung, kein Ausgang, Code `runner.form` |
| RU-03 | ein Schlüssel doppelt in der Vergabe | `runner.form` |
| RU-04 | Signatur mit fremdem Schlüssel | `runner.signatur`, kein Ausgang |
| RU-05 | `geraet` eines anderen Geräts | `runner.geraet_fremd`, Ausgang `abgelehnt` |
| RU-06 | `person` einer anderen Person | `runner.person_fremd` |
| RU-07 | `ablauf_ms` erreicht | `runner.frist` |
| RU-08 | Gültigkeit länger als 600 000 ms | `runner.frist` |
| RU-09 | dieselbe Kennung zum zweiten Mal, auch nach Neustart | `runner.vergabe_doppelt` |
| RU-10 | `start` mit `sitzung` | `runner.start_feld` |
| RU-11 | Dienst lehnt mit `start.kunde_route_gesperrt` ab | Ausgang `abgelehnt` mit genau diesem Code |
| RU-12 | Dienst hat 8 laufende Sitzungen | Ausgang `abgelehnt`, `zu_viele_sitzungen` |
| RU-13 | `abbrechen` für eine laufende Sitzung | `Beenden` am Dienst; Ausgang `abgebrochen` erst nach `beendet` in der Sitzungsliste |
| RU-14 | `abbrechen` vor dem Start | kein `Starten`, Ausgang `abgebrochen` |
| RU-15 | Sitzung endet von selbst | Ausgang `beendet` mit `code` und `grund` der Sitzungsliste |
| RU-16 | Protokollzeile nicht schreibbar | kein `Starten`, Ausgang `abgelehnt` mit `runner.protokoll` |
| RU-17 | Server nicht erreichbar, Sitzung läuft | Sitzung läuft weiter, keine neue Vergabe, Ausgänge nach Wiederverbindung in Reihenfolge |
| RU-18 | `dienst` ohne Kopplung | Exit 69, eine stderr-Zeile |
| RU-19 | Konfiguration nicht root-eigen (Ubuntu) | Exit 78 |
| RU-20 | Transport meldet Erfolg, Dienst hat nichts gemeldet | kein Ausgang `gestartet` |
| RU-21 | Agent im Einschluss sendet dem Runner ein Signal | scheitert; Gegenprobe ohne PID-Raum wird rot |
| RU-22 | SIGTERM bei laufender vergebener Sitzung | Runner endet mit 0, Sitzung läuft im Dienst weiter |
| RU-23 | Vergabe mit genau 65 536 Byte | Stufe 1 hält; der Dienst lehnt die Start-Struktur mit `start.zu_gross` ab, Ausgang `abgelehnt` mit diesem Code |
| RU-24 | weiteres Feld, gültig signiert | `runner.form`, kein Ausgang |
| RU-25 | `art` weder `vergabe` noch `abbrechen` | `runner.form` |
| RU-26 | Kennung `vg-0-0` | `runner.form` |
| RU-27 | Feld nach der Signatur geändert | `runner.signatur` |
| RU-28 | `fassung` 2 mit fremder Signatur | `runner.fassung_unbekannt` (Stufe 2 vor 3) |
| RU-29 | `ausgestellt_ms` 60 001 ms nach der eigenen Uhr | `runner.frist` |
| RU-30 | `ausgestellt_ms` genau 60 000 ms nach der eigenen Uhr | Start wie RU-01 |
| RU-31 | Gültigkeit genau 600 000 ms | Start wie RU-01 |
| RU-32 | `start` mit `marker` | `runner.start_feld` |
| RU-33 | Kern-Dienst nicht verbunden | `runner.dienst_fehlt`, Ausgang `abgelehnt` |
| RU-34 | anderes Gerät und abgelaufen | `runner.geraet_fremd` (Stufe 4 vor 6) |
| RU-35 | `abbrechen` zu einer nie gesehenen Vergabe | `runner.vergabe_unbekannt`, kein Ausgang |
| RU-36 | `abbrechen` mit fremder Signatur | `runner.signatur` |

Nachtrag 16.12.2026: RU-23 bis RU-36 kamen mit den Falldateien dazu. Dateien gibt es für RU-01 bis RU-12 und RU-23 bis RU-36,
zusammen 26. RU-09 erwartet seitdem keinen Ausgang (Abschnitt 4.2, Nachtrag).

## 11. Gemessen und hergeleitet

Gemessen ist in diesem Entwurf nichts; es lief kein Programm. Die Zitate sind gegen `development` gelesen (`git show HEAD:<pfad>`
im Stand dieses Entwurfs). Alles, was über die Zitate hinausgeht, ist entweder hier festgelegt (V) oder hergeleitet (H).

## 12. OPEN

**Stand 16.12.2026: Alle zehn Punkte sind entschieden** (Entscheid des Orchestrators, 16.12.2026). R-2 und R-4 bis R-10 gelten nach
der Empfehlung der Tabelle. R-1 gilt mit dem Zusatz in Abschnitt Herkunft: Quelle ist Gateway 9a, der Wortlaut der Liste ist nicht
abgeglichen, und der Abgleich folgt, wenn die Liste vorliegt. R-3 gilt mit dem Vertrag `vergabe` (`rust/spec/vergabe/README.md`).
Den Eintrag in Vertrag 5 (R-8) und die Zeile in `VERTRAEGE.md` (R-10) schreiben deren Inhaber. Die Tabelle bleibt als Herkunft
der Entscheide stehen. Offene Punkte des Servers stehen im Vertrag `vergabe`, Abschnitt 12.

| Nr | Frage | Empfehlung | Grund | Empfänger |
|---|---|---|---|---|
| R-1 | Wortlaut von A133 | Inhaber der Anforderungsliste gleicht Abschnitt 1 mit dem Wortlaut ab | Im Repo steht nur die Nummer | Orchestrator |
| R-2 | Runner als Empfänger von Vergaben (dieser Entwurf) oder als Ausführer von Werkzeugaufrufen wie der Vorläufer | Empfänger von Vergaben | Gateway 9a beschreibt Vergaben; Werkzeugaufrufe haben mit Harness, `gate`, Hub und Stelle schon einen Weg | Betreiber |
| R-3 | Vertrag des Servers: Vergabestelle, Kopplung mit Nachweis eines Menschen, Transport, Widerruf | eigener Vertrag `vergabe` am Server, vor dem Bau des Runners | Der Runner hat sonst keine Gegenseite, gegen die Fälle laufen | Orchestrator |
| R-4 | Form von Vergabe, Abbruch und Ausgang; Schlüsselwechsel des Servers | Form aus Abschnitt 4.1 annehmen, Schlüsselwechsel nur mit neuer Kopplung; danach Falldateien unter `faelle/` | einfachste Form, die Einmaligkeit und Bindung trägt | Orchestrator |
| R-5 | Runner unter eigenem Dienstkonto | erst mit Peer-Prüfung am Socket des Dienstes | Ohne Prüfung ist der Ordner 0700 die einzige Grenze | Inhaber Vertrag `dienst` |
| R-6 | Startweg und Ort des Zustands unter Windows | Start durch Aufgabe bei der Anmeldung, Zustand unter `%LOCALAPPDATA%` mit DACL nur für die Person | entspricht dem Weg der übrigen Programme der Person | Inhaber Vertrag `paket` |
| R-7 | macOS | Exit 69 bis `macos-einschluss` gebaut ist | Ohne Einschluss gibt es keinen sicheren Start | Betreiber |
| R-8 | Zeilenart `runner.vergabe` und Quelle `runner` im Register von Vertrag 5 | aufnehmen wie in Abschnitt 6 | Gateway 9a verlangt die Zeile je vergebenem Lauf | Inhaber Vertrag 5 |
| R-9 | Laufende Sitzungen nach langer Zeit ohne Server | keine Frist in Fassung 1 | Die Sitzung gehört dem Dienst; ein Abbruch braucht eine geprüfte Aussage des Servers | Betreiber |
| R-10 | Zeile in `rust/spec/VERTRAEGE.md` | nach dem Merge des laufenden Zuges eine Zeile `runner` mit „none yet“ ergänzen | Die Datei gehört gerade zum laufenden Zug | Orchestrator |

## 13. Nachtrag 16.12.2026: Bau im Crate `runner` (V)

Das Crate `rust/crates/runner` baut diesen Vertrag; das Programm heißt `wb-runner`. Es ist noch nicht übersetzt und nicht gelaufen.
Der Bau legt die folgenden Punkte fest, die der Vertrag bisher offen ließ. Keiner ändert einen vorhandenen Satz.

1. **Kern ohne Netz.** Netz, Uhr, Kern-Dienst, Zustandsordner und Kette sind im Modul `ablauf` Schnittstellen (`Transport`, `Uhr`,
   `DienstKanal`, `Ablage`, `Protokoll`). Die Fälle unter `faelle/` laufen gegen den ganzen Kern: Prüfung, Start am Dienst, Zeile
   und Ausgang. Der Ablauf über mehrere Nachrichten läuft gegen den Kern der Vergabestelle aus dem Crate `vergabe`.
2. **Transport.** Jede Anfrage aus Vertrag `vergabe`, Abschnitt 4.2, ist ein `POST` an die Adresse `server` der Konfiguration. Der
   Körper sind die Bytes der Anfrage, die Antwort ist der Körper einer Antwort `200` mit `Content-Length`. Die Adresse hat die Form
   `https://host[:port]/pfad` ohne Nutzerteil, Abfrage und Fragment. TLS prüft mit dem Zertifikatsspeicher des Systems. Das Vertrauen
   in eine Nachricht beruht auf der Signatur der Vergabestelle, nicht auf TLS. Eine Antwort wartet höchstens 45 s.
3. **Nachricht in der Antwort.** Der Runner liest die ganze Antwort von `abholen` streng. Die Nachricht prüft er in ihrer Form nach
   RFC 8785, über die auch die Signatur läuft.
4. **Weg zum Dienst.** Der Runner öffnet je Aufruf eine kurze Verbindung, wie die Brücke. `Starten` wartet höchstens 10 s auf
   `Gestartet` oder `Ablehnung`. `Beenden` wartet höchstens 2 s auf die nächste Liste. Die Liste ist die `Sitzungsliste`, die der
   Dienst bei jeder Verbindung schickt. Eine Ablehnung gibt der Runner mit ihrem `code` weiter, sonst mit ihrem `grund`. Ein `code`
   der Liste als Zahl wird ihr Dezimaltext, etwa `129`.
5. **Antwort des Dienstes bleibt aus.** Ist `Starten` geschrieben und kommt keine Antwort, meldet der Runner `abgelehnt` mit
   `runner.start_unklar` (Abschnitt 15). alt: „meldet der Runner noch keinen Ausgang. Die nächste Liste entscheidet: Eine Vergabe
   ohne Startausgang und ohne Sitzung wird `abgebrochen` (Abschnitt 8, „Absturz des Runners“).“
6. **Zeile in der Kette.** Der Schreiber von Vertrag 5 verlangt `aktionsname` und `ergebnis`. Die Zeile aus Abschnitt 6 heißt darum
   `{"aktionsname": "runner.vergabe", "ergebnis", "vergabe", "code", "sitzung", "start_sha256"}`; `art` aus Abschnitt 6 ist
   `aktionsname`. Vor einem Start fragt der Runner, ob die Kette die Quelle `runner` annimmt. Sonst meldet er `abgelehnt` mit
   `runner.protokoll` und startet nichts. Scheitert die Zeile nach `gestartet`, sendet der Runner `Beenden` und meldet am Ende
   `abgebrochen` mit `runner.protokoll`.
7. **Ablehnungen der Vergabestelle auf einen Ausgang.** `vg.widerrufen` beendet die Schleife (Exit 77, Abschnitt 4.1). Bei `vg.zeit`
   und `vg.folge` sendet der Runner denselben Ausgang später mit neuer `folge`. Jede andere Ablehnung wird durch erneutes Senden
   nicht besser; der Ausgang verlässt die Warteschlange. Das alles gilt nur für eine Antwort, die die Prüfung aus Abschnitt 16
   besteht; jede andere lässt den Ausgang in der Warteschlange.
8. **Kopie einer abgelehnten Vergabe.** Kommt eine schon gesehene Vergabe erneut und scheitert an Stufe 4, 5 oder 6, schreibt der
   Runner nur die Zeile und sendet keinen zweiten Ausgang. Grund: Der erste Ausgang steht schon an der Vergabestelle.
9. **Pausen.** Nach einer Ablehnung ohne Ausgang wartet die Schleife 1 s, denn die Vergabestelle bietet die Nachricht erneut an.
   Nach einem Netzfehler und ohne Dienst wartet sie 1 s bis 60 s mit wachsendem Abstand.
10. **Konfiguration unter Linux.** Das Crate `vorgabe-leser` liest nur die Firmenvorgabe und hat keinen allgemeinen Leser. Der Runner
    prüft `/etc/werkbank/runner.json` darum selbst: eine reguläre Datei, Eigentümer root, ohne Schreibrecht für Gruppe und andere,
    jeder Ordner ab `/` ebenso und kein Verweis. Der geöffnete Deskriptor muss dieselbe Datei sein (Gerät und Inode).
11. **Konfiguration unter Windows (H).** `%ProgramData%` kommt vom System (`winsys::programmdaten`), die SID von `winsys::eigene_sid`.
    Die Datei wird mit `winsys::verwaltet_oeffnen` geöffnet: Eigentümer die Administratoren oder `SYSTEM`, die Person als Leserin.
12. **Gerätschlüssel.** `geraet.key` enthält die 32 Byte des Seeds aus der Zufallsquelle des Systems. Der Runner schreibt ihn erst,
    wenn ein Mensch die Kopplung bestätigt hat, und erst nach `kopplung.json` (Abschnitt 15). Jede Datei des Zustandsordners wird neu geschrieben (Modus 0600, `sync`) und ersetzt die
    alte durch Umbenennen.
13. **Codes des Programms.** Neu sind diese Codes, je mit Exit: `runner.aufruf` (64), `runner.bereits_gekoppelt` (64),
    `runner.abschirmung` (69, Abschirmung gegen Kernabbilder gescheitert), `runner.konfiguration` (78), `runner.server` (75),
    `runner.kopplung_frist` (75), `runner.kopplung_abgelehnt` (77), `runner.server_schluessel` (77, Schlüssel passt nicht zum Code)
    und `runner.widerrufen` (77). Gibt die Abschirmung einen Hinweis zurück, schreibt der Runner ihn als eine Zeile
    `wb-runner: <Hinweis>` auf stderr und läuft weiter, wie `wb-dienst`.
14. **Plattform.** Unter macOS und jedem System ohne Bau endet jeder Aufruf außer `--version` mit Exit 69, `runner.plattform`.

**Offen nach dem Bau** (Empfänger in Klammern):

- Der Schreiber von Vertrag 5 nimmt die Quelle `runner` noch nicht an (`rust/crates/formate/src/kette.rs:518`, `quelle_ok`), und
  `runner.vergabe` steht nicht im Register (`rust/crates/formate/src/kette/pruefen.rs`, `REGISTER_FREMD`). Bis dahin lehnt der Runner
  jede Vergabe mit `runner.protokoll` ab (R-8, Inhaber Vertrag 5).
- Der Vertrag `vergabe` hat keine Anfrage, mit der `wb-runner entkoppeln` den Widerruf meldet, und keine Anfrage ohne Wirkung für
  `server_erreichbar` in `wb-runner stand`. Der Bau löscht beim Entkoppeln nur lokal und gibt `server_erreichbar` als `null` aus
  (Inhaber Vertrag `vergabe`).
- Der Dienst führt seinen Rahmen-Codec nur intern (`rust/crates/dienst/src/rahmen.rs`, `pub(crate)`). Der Runner hat darum eine
  eigene Fassung nach DI3, wie die Brücke (Inhaber Vertrag `dienst`).
- Nach einem Neustart des Dienstes kann eine Kennung `s-<n>` neu vergeben sein, und der Runner hält dann eine fremde Sitzung für
  seine (Inhaber Vertrag `dienst`).
- Unter Windows fängt der Runner kein Konsolenereignis. Der Prozess endet mit der Anmeldesitzung (Inhaber Vertrag `paket`).

## 14. Nachtrag 16.12.2026: Startkennung des Dienstes (V; Entscheid des Inhabers `dienst`, 16.12.2026)

Der Dienst führt bei jedem Start eine Kennung aus 16 Zufallsbytes, als 32 Hexziffern in Kleinbuchstaben. Er trägt sie als eigenes Feld in
der Nachricht `Sitzungsliste` und in der Nachricht `Gestartet`. Der Dienst baut dieses Feld noch nicht. Der Name des Feldes steht noch
nicht fest: Der Runner liest es unter dem vorläufigen Namen `start`, und die Konstante `START_FELD` in `rust/crates/runner/src/rahmen.rs`
ist die einzige Stelle des Namens. Der Inhaber des Vertrags `dienst` nennt den Namen vor dem Bau des Dienstes.

1. **Lesen.** Der Runner liest das Feld als optional. Fehlt es oder hat sein Wert eine andere Form als 32 Hexziffern in Kleinbuchstaben, gilt
   es als fehlend. Das Lesen der übrigen Rahmen bleibt wie bisher.
2. **Merken.** Trägt die Antwort auf `Starten` oder die Liste des Gesprächs eine Kennung, speichert der Runner sie zur Vergabe, sobald er die Sitzung
   in den Zustand schreibt. Sie steht als optionales Feld `dienst_start` in der Zeile der Vergabe in `vergaben.jsonl`. Eine Zeile ohne die
   Kennung bleibt, wie sie war, und eine Datei der alten Form wird weiter gelesen. Ein Wert in anderer Form macht die Datei unlesbar
   (`runner.zustand`, wie jede andere Abweichung).
3. **Fremde Sitzung.** Ist für eine Vergabe eine Kennung gespeichert, gilt ihre Sitzung als fremd, wenn die letzte Liste eine andere
   Kennung oder keine trug. Ist keine gespeichert, gilt die Sitzung als fremd, wenn die Verbindung zum Dienst seit ihrem Start abgerissen ist
   (eine Liste oder `Starten` scheiterte, solange die Vergabe lief), denn dann sagt nichts, dass es noch derselbe Start des Dienstes ist.
   Dieser Vermerk steht nur im Speicher; nach einem Neustart des Runners ohne gespeicherte Kennung gilt die Sitzung wie bisher als seine.
   Eine Vergabe ohne Sitzung ist nie fremd.
4. **Folge.** Eine fremde Sitzung behandelt der Runner wie eine Sitzung, die nicht mehr in der Liste steht: Ausgang `beendet` mit dem Code
   `runner.dienst_weg`, Zeile der Kette wie dort. Er schickt dem Dienst kein `Beenden` für sie, auch nicht auf einen Abbruch der Vergabestelle,
   denn die Kennung `s-<n>` kann in einem anderen Start des Dienstes eine fremde Sitzung nennen.
5. **Eingeengt.** Der letzte Punkt von „Offen nach dem Bau“ (eine neu vergebene Kennung `s-<n>` nach einem Neustart des Dienstes) ist damit
   für einen Dienst mit dem Feld gelöst und für einen Dienst ohne das Feld nur nach einer beobachteten Trennung. Der Dienst baut das Feld noch nicht,
   bis dahin gilt Punkt 3 mit der Trennung.

Fälle in `rust/crates/runner/tests/ablauf.rs` (gegen die Attrappen in `tests/hilfe`, nicht gelaufen):
`the_start_identifier_of_the_service_is_kept_with_the_session`, `a_session_of_another_start_of_the_service_is_foreign`,
`a_list_without_the_identifier_after_a_start_with_it_is_foreign`, `a_disconnect_does_not_touch_a_session_with_the_same_identifier`,
`without_an_identifier_a_session_is_foreign_after_a_disconnect_from_the_service`,
`without_an_identifier_and_without_a_disconnect_a_session_stays`, `a_foreign_session_is_not_ended_by_an_abort_of_the_assignment_point`.
**Codec im Crate `rahmen` (Nachtrag 16.12.2026).** Der Runner nimmt den Rahmen-Codec (Länge, Schreiben, Lesen) aus dem Crate `rust/crates/rahmen`,
das auch der Dienst und die Brücke nehmen; der Vertrag `dienst` hat dazu den Nachtrag vom 16.12.2026. Der Runner liest vom Dienst Rahmen bis
`n = 16 777 216` (`GROESSTER_RAHMEN`) und gibt diese Grenze dem Crate mit (`naechster_bis`); die Grenze von 1 048 576 gilt nur für Rahmen
in den Dienst. Der Fall `the_frame_bytes_are_the_same_as_those_of_the_service_and_the_bridge` in `src/rahmen.rs` hält dieselbe Bytetabelle
wie das Crate, der Dienst und die Brücke. alt: „Der Dienst führt seinen Rahmen-Codec nur intern (`rust/crates/dienst/src/rahmen.rs`, `pub(crate)`).
Der Runner hat darum eine eigene Fassung nach DI3, wie die Brücke (Inhaber Vertrag `dienst`).“ Dieser Punkt von „Offen nach dem Bau“ ist erledigt.

Zustand und Lesen des Feldes: die Fälle `the_start_identifier_of_the_service_is_stored_with_the_line_and_only_then` und
`a_start_identifier_of_another_form_in_a_line_is_refused` in `src/zustand.rs`, `the_start_identifier_is_read_from_started_and_from_the_list_only`
und `a_start_identifier_of_another_form_counts_as_missing` in `src/rahmen.rs`.

## 15. Nachtrag 17.12.2026: Befunde des Sicherheitsreviews (V; Entscheid des Orchestrators, 17.12.2026)

Das Sicherheitsreview des Zweigs fand einen Fund der Schwere hoch (H1), zwei der Schwere mittel (M1, M2) und sechs der Schwere
niedrig (N1 bis N6). Dieser Nachtrag setzt H1, M1, M2, N1 und N4 um. Die übrigen Punkte stehen am Ende als offen.

1. **Kopplung: Fingerabdruck und Code (H1).**
   - `wb-runner koppeln` nimmt kein Argument. Der Runner liest den Code als eine Zeile von stdin, mit oder ohne Terminal, höchstens
     256 Byte. Das Zeilenende `\n` oder `\r\n` fällt weg. Eine Zeile außerhalb der Form eines Codes ist `runner.aufruf`. Grund: Ein
     Argument steht in der Prozessliste (unter Linux in `/proc/<pid>/cmdline`) und in der Historie der Shell. Ein anderes lokales
     Konto könnte den Code dort lesen und ihn zuerst einlösen.
   - Ein Aufruf mit `--code`, auch in der Form `--code=…`, endet mit Exit 64 und der Zeile
     `wb-runner: runner.code_argument no --code: give the code on stdin to wb-runner koppeln` auf stderr. Der Runner übernimmt den
     Code aus einem Argument nie.
   - Nach der Antwort `wartet` und vor der ersten Frage `kopplung_stand` schreibt der Runner genau eine Zeile
     `fingerabdruck: <f>` auf stdout. `<f>` hat die Form aus Vertrag `vergabe`, Abschnitt 3.2, Schritt 3: die ersten 8 Byte des
     sha256 des öffentlichen Gerätschlüssels als 16 Hexziffern in Kleinbuchstaben, in vier Gruppen zu vier Ziffern, die Gruppen durch
     je ein Leerzeichen getrennt. Die einzige Stelle dieser Form ist `fingerabdruck` im Modul `form` des Crates `vergabe`.
   - Eine Antwort auf `kopplung` mit `ok` gleich `true`, deren `ergebnis` nicht `wartet` ist, ergibt `runner.server`.
2. **Start unklar (M1).** Eine Vergabe ist „Start unklar“, solange sie gesehen ist und weder einen Startausgang noch eine Sitzung hat.
   Der Runner sichert eine Vergabe vor `Starten` als gesehen (Abschnitt 5.2). Danach nennt nur die Antwort `Gestartet` ihre Sitzung.
   Die `Sitzungsliste` ordnet eine Sitzung keiner Vergabe zu (Vertrag `dienst`, DI12 Punkt 5). Der Runner kann eine solche Sitzung
   darum weder finden noch beenden. Er führt dafür kein eigenes Feld: Der Zustand folgt aus dem Eintrag in `vergaben.jsonl`.
   - Bleibt die Antwort auf `Starten` aus (`OhneAntwort`), meldet der Runner sofort `abgelehnt` mit `runner.start_unklar`.
   - Findet die Liste eine Vergabe ohne Startausgang und ohne Sitzung, meldet er dasselbe. Das deckt den Absturz zwischen dem Sichern
     und `Starten` und das gescheiterte Sichern nach `Gestartet`, jeweils nach dem Neustart.
   - Ein `abbrechen` zu einer solchen Vergabe ergibt ebenfalls `abgelehnt` mit `runner.start_unklar`.
   - Scheitert das Sichern nach `Gestartet`, sendet der Runner `Beenden` für die Sitzung, deren Kennung er in diesem Moment noch
     kennt, und endet dann mit Exit 74. Grund: Nach dem Neustart kennt er die Sitzung nicht mehr.
   - In keinem dieser Fälle meldet der Runner `abgebrochen`. Grund: Die Vergabestelle hielte die Vergabe sonst für beendet, während
     eine Sitzung laufen kann. Das verletzte Abschnitt 2.4 Punkt 4. Der Ausgang `abgelehnt` mit `runner.start_unklar` sagt der
     Vergabestelle: Der Runner bestätigt keinen Start und kennt keine Sitzung. Die Oberfläche soll ihn als „Start unklar“ zeigen und
     nicht als „nicht gestartet“ (Vertrag `vergabe`, Abschnitt 14).
   - Der Vorschlag des Reviews, die Sitzung über eine Zuordnung in der Liste zu finden, ihr `Beenden` zu senden und erst danach
     `abgebrochen` zu melden, braucht ein Feld in `Starten`, das in der `Sitzungsliste` zurückkommt. Das ändert die Schnittstelle des
     Dienstes. Der Runner bleibt bis dahin fail closed (OPEN R-11).

   alt (Abschnitt 8, „Absturz des Runners“, und Abschnitt 13, Punkt 5): Eine Vergabe ohne Startausgang und ohne Sitzung wurde
   `abgebrochen`, auch nach einer ausgebliebenen Antwort des Dienstes.
3. **Widerruf (M2, Zwischenstand bis zu signierten Antworten).** Die Antworten der Vergabestelle tragen keine Signatur (Vertrag
   `vergabe`, Abschnitt 4.1). Wer die HTTPS-Antwort schreiben kann, kann also `vg.widerrufen` senden. Auf `vg.widerrufen` legt der
   Runner darum nur die Datei `sperre` im Zustandsordner an und endet mit Exit 77. Er schreibt sie wie jede andere Datei des Ordners
   (Modus 0600, Abschnitt 13, Punkt 12). Gerätschlüssel und Kopplung bleiben.
   - Solange die Sperre da ist, enden `koppeln` und `dienst` vor jedem Netzweg mit `runner.widerrufen` (Exit 77).
   - Ist die Sperre unsicher (fremder Eigentümer, Verweis, Rechte für Gruppe oder andere), ist das `runner.zustand` (Exit 74).
   - Erst `wb-runner entkoppeln` löscht Gerätschlüssel, Kopplung, `vergaben.jsonl` und zuletzt die Sperre. Scheitert ein Löschen
     davor, bleibt die Sperre stehen.
   - Signierte, an die Anfrage gebundene Antworten baut dieser Nachtrag nicht (Vertrag `vergabe`, OPEN V-8). Bis dahin streicht auch
     ein unsigniertes `{"ok": true}` auf `ausgang` einen Ausgang aus der Warteschlange (Abschnitt 13, Punkt 7); das löst erst V-8.
4. **TLS (N1).** Die Verbindung zur Vergabestelle verlangt mindestens TLS 1.2. Sonst hinge die kleinste Fassung vom Backend von
   `native-tls` auf dem System ab. Die Namensauflösung vor dem Verbinden hat keine eigene Frist und kann die Hauptschleife anhalten.
   Das ist eine bekannte Grenze (OPEN R-12).
5. **Reihenfolge beim Ablegen der Kopplung (N4).** Der Runner schreibt erst `kopplung.json` und `vergaben.jsonl`, dann
   `geraet.key`. Ein Abbruch dazwischen lässt eine Kopplung ohne Schlüssel zurück. Der Ordner gilt dann als nicht gekoppelt, und das
   nächste `koppeln` erzeugt einen neuen Schlüssel und ersetzt die Kopplung. Grund für diese Wahl statt des Ersetzens eines Schlüssels
   ohne Kopplung: Der Runner löscht dabei nie einen vorhandenen Schlüssel, und `runner.bereits_gekoppelt` bleibt eine eindeutige
   Aussage. Die halbe Kopplung am Server bleibt verwaist; ein neuer Versuch braucht wie bisher einen neuen Code. alt (Bau,
   Abschnitt 13, Punkt 12): erst `geraet.key`, dann `kopplung.json`. Ein Abbruch dazwischen ließ einen Schlüssel ohne Kopplung zurück,
   und `koppeln` endete bis zu `entkoppeln` mit `runner.bereits_gekoppelt`.

**Fälle.** Sie laufen gegen die Attrappen in `rust/crates/runner/tests/hilfe` oder gegen echte Dateien in einem eigenen temporären
Ordner.

- H1: `the_coupling_shows_the_fingerprint_of_the_device_key_after_wartet` (Form und Wert gegen den Schlüssel, einmal und vor dem
  ersten Warten) und `a_coupling_refused_at_once_shows_no_fingerprint` in `tests/ablauf.rs`;
  `the_code_comes_on_stdin_and_never_as_an_argument` (Gegenprobe mit `--code`) und `a_code_is_one_line_of_stdin` in
  `src/programm.rs`; `the_fingerprint_is_the_first_8_bytes_of_the_sha256_in_four_groups` im Modul `form` des Crates `vergabe`.
- M1: `an_unknown_answer_of_the_service_gives_no_abort_while_the_session_runs`,
  `a_failed_save_after_started_ends_the_session_and_the_new_start_reports_no_abort` und
  `after_a_crash_an_assignment_without_outcome_and_session_is_unclear_not_aborted` in `tests/ablauf.rs`. Die Attrappe des Dienstes
  legt bei `ohne_antwort` jetzt eine Sitzung an. alt: Die beiden letzten Fälle hießen
  `an_unknown_answer_of_the_service_leaves_the_assignment_to_the_next_list` und
  `after_a_crash_an_assignment_without_outcome_and_session_is_aborted` und erwarteten `abgebrochen`.
- M2: `a_revocation_locks_the_folder_keeps_the_key_and_stops_every_start` in `src/programm.rs` und
  `a_lock_keeps_key_and_coupling_and_only_entkoppeln_removes_it` in `src/ablage.rs`, beide mit Gegenprobe ohne Sperre.
- N4: `a_stop_before_the_key_leaves_the_folder_not_coupled_and_the_next_coupling_replaces_it` in `src/ablage.rs`.
- N1 hat keinen Fall. Ein Fall bräuchte einen TLS-Server, der nur eine ältere Fassung spricht.

**Offen nach diesem Nachtrag.**

| Nr | Frage | Empfehlung | Grund | Empfänger |
|---|---|---|---|---|
| R-11 | Zuordnung einer Sitzung zu ihrer Vergabe | `Starten` trägt ein optionales Feld mit der Kennung der Vergabe, das der Dienst in den Eintrag der `Sitzungsliste` übernimmt. Dann sendet der Runner bei „Start unklar“ `Beenden` und meldet erst nach `beendet` in der Liste `abgebrochen`. | Ohne Zuordnung bleibt eine Sitzung nach verlorener Antwort ohne Runner, der sie beenden kann. | Inhaber Vertrag `dienst` |
| R-12 | Namensauflösung ohne Frist | die Auflösung in einem eigenen Faden mit der Frist von 45 s ausführen | `getaddrinfo` kann die Hauptschleife anhalten. | Orchestrator |
| R-13 | Übrige Funde des Reviews: N2 (Aufräumen nach der Wanduhr), N3 (Kopf eines Rahmens über 4 GiB, Crate `rahmen` im Zweig `an earlier branch`), N5 (Start-Struktur neu serialisiert), N6 (Elternordner des Zustandsordners) und die fehlenden Fälle der Liste „Was fehlt“ außer H1, M1 und dem Widerruf aus M2 | je nach dem Vorschlag des Reviews in einem eigenen Auftrag | nicht Teil dieses Nachtrags | Orchestrator |

## 16. Nachtrag 17.12.2026: Geprüfte Antworten der Vergabestelle (V; Entscheid des Orchestrators, 17.12.2026)

Der Vertrag `vergabe` bindet seit seinem Abschnitt 15 jede Antwort an `geraet` und `folge` der Anfrage und signiert sie mit dem
Schlüssel der Vergabestelle (OPEN V-8 dort, jetzt entschieden). Dort stehen Form, Umfang und die Reihenfolge der Prüfung. Dieser
Nachtrag legt fest, was der Runner mit dem Ergebnis tut.

1. **Prüfung vor jeder Wirkung.** Jede Antwort auf `abholen` und `ausgang` prüft der Runner, bevor er etwas startet, einen Ausgang
   streicht oder den Widerruf ausführt. Er prüft gegen den Schlüssel der Vergabestelle aus `kopplung.json`, gegen sein Gerät und
   gegen die `folge`, die er vor dieser Anfrage gesichert hat (Abschnitt 4.1). Die Prüfung ist `antwort_pruefen` im Modul `form` des
   Crates `vergabe`, eine Quelle mit der Vergabestelle.
2. **Verworfene Antwort.** Eine unsignierte, falsch signierte oder fremd gebundene Antwort wirkt nicht. Der Runner startet nichts,
   streicht keinen Ausgang, legt keine Sperre an und löscht nichts. Der Schritt endet mit dem festen Code `runner.antwort`. Die
   Hauptschleife schreibt dann die Zeile `wb-runner: runner.antwort answer without valid signature or binding` auf stderr und wartet
   wie nach einem Fehler des Netzes 1 s bis 60 s mit wachsendem Abstand. Ein Ausgang bleibt in der Warteschlange und geht beim
   nächsten Schritt mit neuer `folge` erneut hinaus; hatte die Vergabestelle ihn schon angenommen, antwortet sie `bekannt`. Eine
   Nachricht bietet die Vergabestelle beim nächsten `abholen` erneut an. Eine Antwort, die nicht streng lesbar ist, bleibt ein Fehler
   des Netzes wie bisher.
3. **Kopplung.** `wb-runner koppeln` prüft die Antwort `gekoppelt`, nachdem ihr Schlüssel zum Code passt. Scheitert die Prüfung,
   endet `koppeln` mit `runner.antwort` (Exit 77) und legt nichts ab. Die Antworten davor prüft der Runner nicht, denn er kennt den
   Schlüssel der Vergabestelle noch nicht und sie legen nichts ab (Vertrag `vergabe`, Abschnitt 15, Punkt 4).
4. **Widerruf.** Nach einem geprüften `vg.widerrufen` legt der Runner zuerst die Sperre an. Danach löscht er wie `wb-runner
   entkoppeln` Gerätschlüssel, Kopplung, `vergaben.jsonl` und zuletzt die Sperre und endet mit Exit 77. Der Ordner ist dann nicht mehr
   gekoppelt; `dienst` endet mit `runner.nicht_gekoppelt`, und `koppeln` nimmt einen neuen Code an. Scheitert das Löschen, bleibt die
   Sperre stehen und hält `koppeln` und `dienst` an, bis die Person `wb-runner entkoppeln` aufruft; der Exit bleibt 77. Scheitern
   Sperre und Löschen, endet der Runner mit `runner.zustand` (Exit 74). Grund für die Sperre zuerst: Ohne sie ließe ein gescheitertes
   Löschen Schlüssel und Kopplung zurück, und der nächste `dienst` ginge wieder ins Netz. alt (Abschnitt 15, Punkt 3): „Auf
   `vg.widerrufen` legt der Runner darum nur die Datei `sperre` im Zustandsordner an und endet mit Exit 77. […] Gerätschlüssel und
   Kopplung bleiben.“ Der letzte Punkt dort („Bis dahin streicht auch ein unsigniertes `{"ok": true}` auf `ausgang` einen Ausgang
   aus der Warteschlange“) gilt nicht mehr.
5. **Code.** Neu ist `runner.antwort` mit dem Grund `answer without valid signature or binding` und Exit 77 (Abschnitt 7).

**Fälle.** In `rust/crates/runner/tests/ablauf.rs` laufen sie gegen den Kern der Vergabestelle, und eine Attrappe des Netzes ändert
die Antwort auf dem Weg. Jede Fälschung kommt in vier Arten: ohne Signatur und ohne Bindung (die Form vor Abschnitt 15), mit fremder
Signatur, mit falschem `geraet` und mit falscher `folge`. Jeder Fall prüft danach die Gegenprobe mit der echten Antwort.

- `a_forged_answer_to_abholen_starts_nothing_and_the_true_one_does` (`leer` und `nachricht`).
- `a_forged_revocation_removes_nothing_and_the_true_one_ends_the_loop` (`vg.widerrufen` auf `abholen`).
- `a_forged_revocation_on_an_outcome_keeps_the_outcome` (`vg.widerrufen` auf `ausgang`).
- `a_forged_angenommen_strikes_no_outcome_and_the_true_one_does` und
  `a_forged_bekannt_strikes_no_outcome_and_the_true_one_does`.
- `a_forged_refusal_of_an_outcome_strikes_nothing`: eine unsignierte Ablehnung, die vorher einen Ausgang strich.
- `an_old_answer_of_the_assignment_point_again_strikes_no_outcome`: die echte, signierte Antwort `angenommen` einer früheren Anfrage
  noch einmal.
- `a_forged_answer_gekoppelt_stores_no_coupling`, mit der Gegenprobe, dass gefälschte Antworten vor `gekoppelt` die Kopplung nicht
  anhalten.
- `a_checked_revocation_removes_key_and_coupling_and_a_failed_removal_keeps_the_lock` in `src/programm.rs`. Dieser Fall ändert sein
  Soll. alt: Er hieß `a_revocation_locks_the_folder_keeps_the_key_and_stops_every_start` und erwartete, dass der Schlüssel nach jedem
  `vg.widerrufen` bleibt.
- Die Attrappe `Server` in `tests/hilfe` antwortet ohne vorgegebene Antwort jetzt mit einem gebundenen, signierten `angenommen` (Schlüssel
  aus dem Seed `server` der Fälle). alt: ein unsigniertes `{"ok":true,"ergebnis":"angenommen"}`. Die Fälle unter `faelle/` prüfen
  weiter nur, welcher Ausgang hinausgeht; keiner wird schwächer.

<!-- vom Bauvorgang angefuegt -->
> Hinweis: Dieser Text nennt Werkzeuge, die in diesem Klon nicht liegen: `runner.json`.
> Sie gehoeren zum Setup der Maschine, aus der dieser Baum stammt; hier fehlen
> sie mit Absicht. Wer sie braucht, schreibt sich seine eigenen.
> *Named here, not shipped here.*
