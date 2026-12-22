# Vertrag `mcp-hub`: MCP-Hub je Sitzung (Fassung 1)

Stand 18.12.2026. Herkunft: Anwenderzusage (zentrales MCP-Gateway einer Firma) und die Festlegung im Vertrag `halter`,
Abschnitt 1 („Hub: ein eigener Prozess je Sitzung, nicht Teil des Halters“, Projektentscheid 20.11.2026). Verwandte Verträge:
`halter` (Abschnitt 15: Gateway, Klassen, `mcp.liste`), `stelle` (Vertrag 6, Abschnitt 19: drei Klassen, Prüfdatum).
Alle Namen, Schlüssel und Zahlen in Beispielen sind erfunden, außer den Werkzeugnamen und Schemata aus `faelle/` (Abschnitt 8).

## 1. Schnitt

Der Hub ist ein eigener Prozess je Sitzung, außerhalb des Einschlusses. Er hat drei Seiten:

| Seite | Weg | Was |
|---|---|---|
| Harness | stdio, MCP (JSON-RPC 2.0, eine Nachricht je Zeile) | genau ein MCP-Eintrag im Harness; der Hub ist dort der einzige MCP-Server |
| Halter | Socket des Halters, Rolle `hub` | `mcp.liste` (Liste der Werkzeuge), `mcp.aufruf` (Aufruf); den Schlüssel setzt der Halter ein |
| Stelle | Socket der Stelle, Art `hub` | `mcp.anfragen`, `mcp.stand`, `mcp.einloesen` (Vertrag 6, Abschnitt 4) |

- Der Hub kennt nie einen Schlüssel. Er liest keine Datei mit einem Geheimnis und setzt keinen Kopf `authorization`.
- Der Hub entscheidet nichts über Klassen. Die Klasse eines Werkzeugs sagt die Stelle (Vertrag 6, Abschnitt 2 und 19); der Halter prüft
  sie ein zweites Mal aus `halter.json` (Vertrag `halter`, Abschnitt 15.2). Ein Hub, der „lesend“ behauptet, öffnet nichts.
- Die Namen der Vorgänge im Auftrag (`mcp.anfrage`, `mcp.freigeben`, `mcp.ausgefuehrt`) stammen aus dem Entwurf zur Freigabe. Gebaut
  heißen sie `mcp.anfragen`, `mcp.entscheiden` (nur die Art `mensch`) und `mcp.einloesen`. Dieser Vertrag nennt die gebauten Namen.

## 2. Start

`werkbank-mcp-hub --start <datei>`. Die Startdatei legt der Kern-Dienst an; sie ist JSON nach RFC 8785, höchstens 65 536 Byte,
geschlossene Form:

| Feld | Form |
|---|---|
| `fassung` | genau `1` |
| `sitzung` | Kennung `^[a-z0-9][a-z0-9._-]{0,63}$` |
| `lauf` | Kennung, wie oben |
| `person` | `^ps_[0-9a-f]{32}$` |
| `server` | Liste von 1 bis 16 Kennungen ohne Doppel und ohne `__`; jede muss in `halter.json` und in `mcp` der Einstellungen stehen |
| `stand` | absoluter Pfad eines Ordners, der dem Konto des Hubs gehört (Modus 700); kein Segment `.` oder `..` |
| `stelle` | `{"ordner": <absoluter Pfad>, "uid": <Zahl 0 bis 2^32 − 1>}`: Ordner des Kanals `stelle-hub` und erwartete uid der Stelle (Vertrag 6, Abschnitt 14.1) |
| `daten_max` | wahlweise; Ganzzahl 1 bis 33 554 432, Vorgabe 1 048 576: größtes Ergebnis eines Aufrufs in Byte (RFC 8785), Abschnitt 5 |

Die Bytes müssen genau RFC 8785 sein; damit ist auch ein doppelter Schlüssel ausgeschlossen. Eine Datei außerhalb der Form, ein
Ordner `stand`, der kein Ordner der eigenen uid mit Modus genau 0700 ist, und andere Argumente beenden den Hub mit Exit 78, bevor er
stdio liest. Code `hub.start_ungueltig` (eine Zeile auf stderr). alt: ohne `stelle` und `daten_max`; ein Server mit `__` war erlaubt.

Den Halter erreicht der Hub unter Linux über den festen Socket `/run/user/<eigene uid>/wb-halter/halter.sock` (wie der Modellweg,
Vertrag 8, Abschnitt 5.1). Vor dem ersten Byte prüft er: Ordner 0700 und Socket 0600 der eigenen uid, uid der Gegenseite aus
`SO_PEERCRED` gleich der eigenen (`peerkanal`, ohne Hallo). Scheitert das, sendet er nichts (`halter.dienst_unecht`). Die Stelle
erreicht er über `peerkanal` mit Hallo am Kanal `stelle-hub` und der uid aus `stelle`. Nur der Prüfbau (Feature `pruefbau`, nur mit
`WB_TESTUMGEBUNG=1`) liest den Ordner des Halters aus `WB_HUB_HALTER_ORDNER`.

**Neubewertung.** `werkbank-mcp-hub --start <datei> --neu-bewerten <server>` macht die wartende Liste des Servers zum Pin
(Abschnitt 4, Punkt 6) und endet; Exit 0, sonst 1 mit `hub.nichts_zu_bewerten` oder `hub.stand_ungueltig`. Der Befehl läuft unter
dem Konto des Hubs außerhalb des Einschlusses; der Agent erreicht weder ihn noch den Ordner `stand`.

## 3. Namen am Harness

- Ein Werkzeug `w` des Servers `s` heißt am Harness `s__w` (zwei Unterstriche). Der Name hat höchstens 128 Zeichen und die Form
  `^[A-Za-z0-9_.-]{1,128}$`; ein längerer Name erscheint nicht am Harness und steht als `hub.name_zu_lang` im Protokoll.
- Ein Werkzeugname, der selbst `__` enthält, ist eindeutig, weil der Server eine Kennung ohne `_` am Anfang ist und der Hub nur am
  **ersten** `__` trennt.
- Am Harness zeigt der Hub je Werkzeug nur `name`, `title`, `description`, `inputSchema` und `outputSchema`, unverändert. Er lässt
  `annotations`, `_meta` und `execution` weg. Grund: `annotations` sind nur Hinweise des Servers und am Gateway der Firma uneinheitlich; die Klasse kommt allein aus dem Inventar.

## 4. Liste der Werkzeuge

1. **Bei jedem Sitzungsstart** ruft der Hub für jeden Server `mcp.liste` beim Halter, bevor er am Harness `initialize` beantwortet.
   Scheitert der Aufruf für einen Server, fehlt dieser Server am Harness (Protokoll `hub.liste_fehler`); die anderen gelten. Scheitert
   ein späteres Lesen, bleibt die zuletzt gelesene Liste.
2. **Fingerabdruck (Pin).** Je Werkzeug die Definition: die Felder `name`, `title`, `description`, `inputSchema` und
   `outputSchema`, wie der Server sie sendet (Abschnitt 3); Hinweise (`annotations`, `_meta`, `execution`) zählen nicht. Je Server:
   SHA-256 (hex klein) über RFC 8785 der Liste der Definitionen, nach `name` byte-genau aufsteigend; je Werkzeug SHA-256 über RFC 8785
   seiner Definition. alt: „nur `{"inputSchema", "name"}`; eine geänderte Beschreibung ist keine Änderung.“ Grund: Anwendereinwand: Eine Prüfsumme nur über Namen und Eingabeschema erkennt geänderte Beschreibungen und Ausgabeschemas
   nicht.
3. **Abgleich.** Der Pin je Server ist `<stand>/<server>.liste.json`: `{"fassung":1,"fingerabdruck":…,"namen":[…],"schemata":{<name>:<sha256>}}`
   (RFC 8785, Modus 0600, geschrieben über eine Zwischendatei und Umbenennen; `namen` sind genau die Schlüssel von `schemata`). Fehlt
   die Datei, wird die erste gelesene Liste der Pin (`erstmals`). Sonst vergleicht der Hub mit dem Pin. Das Ergebnis heißt `gleich`
   oder `geaendert` mit den Listen `neu`, `entfallen` und `schema_geaendert` (Namen mit anderer Definition; je nach Namen sortiert).
   Bei `geaendert` überschreibt der Hub den Pin **nicht**; er legt die gelesene Liste als `<stand>/<server>.neu.json` ab (wartet auf
   Neubewertung). Ein Pin außerhalb der Form (`hub.stand_ungueltig`) oder ein Pin, der sich nicht schreiben lässt (`hub.stand_fehler`),
   sperrt jedes Werkzeug des Servers (fail closed). alt: `{"fassung":1,"fingerabdruck":…,"namen":[…]}`, ohne Pin und ohne Sperre.
4. **Während der Sitzung** liest der Hub die Liste alle 300 s neu, und sofort, wenn der Server einen Aufruf mit dem JSON-RPC-Fehler
   `-32602` oder `-32601` beantwortet. Das Gateway sendet kein `notifications/tools/list_changed`; der Hub merkt die Änderung selbst.
5. **Änderung.** Bei `geaendert` schreibt der Hub die Zeile `hub.liste_geaendert` (Abschnitt 7) einmal je neuem Fingerabdruck und legt
   `<server>.neu.json` ab. Ändert sich dadurch, was der Harness sieht, sendet er
   `{"jsonrpc":"2.0","method":"notifications/tools/list_changed"}`, falls der Harness `notifications/initialized` schon gesendet hat.
   Der Hub meldet dafür in `initialize` die Fähigkeit `{"tools":{"listChanged":true}}`.
6. **Sperre bis zur Neubewertung.** Ein Werkzeug, das nicht im Pin steht (neu) oder dessen Definition vom Pin abweicht, ist gesperrt:
   Es erscheint nicht am Harness, und ein Aufruf ergibt `hub.werkzeug_gesperrt`, ohne Stelle und ohne Halter. Die Sperre endet erst,
   wenn die Neubewertung (Abschnitt 2, `--neu-bewerten`) den Pin erneuert. Dazu ordnet ein Admin ein neues Werkzeug zuvor im Inventar
   ein; bis dahin ist es bei der Stelle `unumkehrbar` (Vertrag 6, Abschnitt 19.1). alt: „er erscheint am Harness, aber jeder Aufruf
   braucht die Freigabe eines Menschen. Der Hub hält ihn nie zurück.“ Grund: Anwendereinwand: geänderte Werkzeuge bleiben bis
   zur Neubewertung gesperrt.

## 5. Aufruf (`tools/call`)

1. Der Name muss ein freies Werkzeug der zuletzt gelesenen Liste sein, sonst `hub.werkzeug_unbekannt` oder (gesperrt, Abschnitt 4)
   `hub.werkzeug_gesperrt`, beides ohne Stelle und ohne Halter. `params` ohne Text `name` oder mit `arguments`, das kein Objekt ist,
   ist der JSON-RPC-Fehler -32602.
2. `mcp.anfragen` bei der Stelle mit `server`, `werkzeug`, `argumente`, `sitzung`, `person`, `frist_ms` (60 000) und
   `vorschau` (eine Zeile `<server> <werkzeug>`, LF, die Argumente in RFC 8785, höchstens 65 536 Byte, sonst an einer Zeichengrenze
   gekürzt mit `…`).
3. Antwort `lesend` oder `ohne_freigabe`: `mcp.aufruf` beim Halter ohne Schein, mit `vorschau_sha256` gleich SHA-256 der Vorschau.
   Kein Aufruf erreicht den Halter ohne eine dieser Antworten oder ein `eingeloest`: Ist die Stelle nicht erreichbar oder antwortet sie
   außerhalb der Form, ist das `hub.stelle_fehler` (fail closed). Die Stelle prüft Inventar, Klasse und `review_by` (Vertrag 6,
   Abschnitt 19), der Halter den Servereintrag in `halter.json`.
4. Antwort `offen`: Der Hub fragt `mcp.stand` alle 2 s, bis zu 10 s über `frist_bis_ms` hinaus. `erteilt`: `mcp.einloesen`, dann
   `mcp.aufruf` mit dem Feld `schein` der Antwort (Vertrag 6, Abschnitt 20); der Hub hält den Schein nur im Speicher bis zu
   diesem Aufruf. `abgelehnt`, `abgelaufen`, `eingeloest` oder keine Entscheidung in der
   Frist: `hub.nicht_freigegeben`. Der Aufruf wartet in einem eigenen Faden; andere Zeilen des Harness bekommen ihre Antwort weiter.
5. Jede Ablehnung der Stelle (`stelle.*`, auch `stelle.pruefdatum_abgelaufen`) und des Halters (`halter.*`) geht als Ergebnis mit
   `isError: true` an den Harness, Inhalt genau ein Text: der Code. Nie der Text eines Servers, nie ein Schlüssel.
6. Das Ergebnis des Halters (`ergebnis`) geht unverändert als `result` an den Harness.
7. **Datenobergrenze.** Ist das Ergebnis in RFC 8785 länger als `daten_max` (Abschnitt 2), geht statt seiner `hub.daten_zu_gross` an
   den Harness. Der Halter begrenzt die Antwort des Servers zusätzlich auf 33 554 432 Byte (Vertrag `halter`, Abschnitt 15.4).
8. Meldet der Halter `halter.mcp_fehler` mit `mcp_code` -32601 oder -32602, liest der Hub die Liste dieses Servers sofort neu
   (Abschnitt 4, Punkt 4).

## 6. Codes

| Code | Wann |
|---|---|
| `hub.start_ungueltig` | Startdatei außerhalb der Form oder Ordner `stand` nicht der eigene mit 0700 (Exit 78) |
| `hub.einschraenkung_fehlt` | unter Linux: Landlock fehlt, eine Regel wird abgewiesen oder die Domäne greift nicht ganz (Exit 78; Abschnitt 9, Nachtrag 19.12.2026) |
| `hub.liste_fehler` | `mcp.liste` scheitert oder die Antwort ist keine Liste von Werkzeugen mit `name` und `inputSchema` |
| `hub.name_zu_lang` | Name am Harness länger als 128 Zeichen oder außerhalb der Form |
| `hub.werkzeug_unbekannt` | `tools/call` mit einem Namen, der nicht in der Liste steht |
| `hub.nicht_freigegeben` | Anfrage abgelehnt oder abgelaufen |
| `hub.werkzeug_gesperrt` | Werkzeug nicht im Pin oder mit anderer Definition, bis zur Neubewertung (Abschnitt 4, Punkt 6) |
| `hub.daten_zu_gross` | Ergebnis länger als `daten_max` (Abschnitt 5, Punkt 7) |
| `hub.stelle_fehler` | Stelle nicht erreichbar, nicht die erwartete oder Antwort außerhalb der Form |
| `hub.halter_fehler` | Halter nicht erreichbar oder Antwort außerhalb der Form |
| `halter.dienst_unecht` | Ordner, Socket oder uid der Gegenseite passen nicht zum Halter (Vertrag `halter`, Abschnitt 2.1) |
| `hub.stand_ungueltig` | Pin oder wartende Liste außerhalb der Form; alle Werkzeuge des Servers gesperrt |
| `hub.stand_fehler` | Pin oder wartende Liste nicht schreibbar |
| `hub.nichts_zu_bewerten` | `--neu-bewerten` ohne wartende Liste |

Codes der Stelle (`stelle.*`) und des Halters (`halter.*`) gehen unverändert an den Harness (Abschnitt 5, Punkt 5).

## 7. Protokoll

Die Zeile `hub.liste_geaendert` trägt `sitzung`, `server`, `fingerabdruck` (neu), `vorher` (Fingerabdruck des Pins) und die drei
Listen aus Abschnitt 4, Punkt 3. Sie trägt keine Beschreibung und keine Argumente. Bis Vertrag 5 die Kettenform festlegt (OPEN 2),
schreibt der Hub jede Zeile seines Protokolls auf stderr in der Form `<code>: <RFC 8785>`, etwa
`hub.liste_geaendert: {"entfallen":[],"fingerabdruck":"…","neu":["x"],"schema_geaendert":[],"server":"gateway","sitzung":"s-1","vorher":"…"}`.
Ebenso `hub.liste_fehler`, `hub.name_zu_lang` (mit `werkzeug`), `hub.stand_ungueltig` und `hub.stand_fehler`, je mit `server` und
`sitzung`. Nie ein Schlüssel, ein Argument, eine Beschreibung oder ein Ergebnis.

## 8. Fälle

`faelle/gateway-tools-list.json` ist eine Beispielantwort von `tools/list` eines Gateways (Server
`gwdienst` 4.1.0, Protokoll `2025-06-18`, 14 Werkzeuge), reduziert auf `name`, `inputSchema` und `annotations`. Beschreibungen und
Titel fehlen. Die Namen von Jira und Wiki tragen den Vorsatz `firma_`; sonst sind Namen und Schemata
unverändert. Kein Schlüssel. `faelle/inventar-gateway.json` ist die Einordnung dazu (13 `lesen`, 1 `umkehrbar`).

Die Tests des Crates `mcp-hub` prüfen damit Fingerabdruck, Abgleich, Namen am Harness und das Weglassen der Hinweise; die Tests der
Stelle prüfen die Klassen (Vertrag 6, Abschnitt 19.4).

## 9. Gebaut

Gebaut (18.12.2026) ist das Crate `rust/crates/mcp-hub` mit dem Programm `werkbank-mcp-hub`:

- `src/lib.rs`: Namen, Sicht am Harness, Pin, Abgleich und Sperre (Abschnitte 3 und 4).
- `src/start.rs`: Startdatei (Abschnitt 2).
- `src/hub.rs`: JSON-RPC am Harness (`initialize` mit `tools.listChanged`, `notifications/initialized`, `tools/list`, `tools/call`,
  `ping`; sonst -32601, kein JSON -32700, kein Objekt -32600), Listen mit Pin, Ablauf eines Aufrufs (Abschnitt 5).
- `src/klient.rs` (Unix): Clients für Halter (Rolle `hub`, `mcp.liste`, `mcp.aufruf`) und Stelle (Art `hub`).
- `src/main.rs`: stdio, eine Nachricht je Zeile (höchstens 33 554 432 Byte, sonst -32700), Takt 300 s, Aufrufe in eigenen Fäden; am
  Ende von stdin wartet der Hub auf laufende Aufrufe und endet mit 0.

Tests: Einheitstests in `src/lib.rs`, `src/start.rs` und `src/hub/tests.rs` (Attrappen für Halter und Stelle: lesend, Ablehnung der
Stelle ohne Halter, Freigabe mit Einlösen und Schein, abgelehnt und abgelaufen, Frist ohne Entscheidung, `-32602`, Datenobergrenze,
geänderte Beschreibung gesperrt bis zur Neubewertung, kaputter Pin sperrt alles), `tests/gateway.rs` mit der echten Liste und
`tests/prozess.rs` (Prüfbau) mit dem Programm gegen einen Ersatz-Halter am eigenen Socket: Exit 78, stdio, 14 Werkzeuge ohne Hinweise,
ein Aufruf ohne erreichbare Stelle erreicht den Halter nicht.

**Unit unter Linux (Nachtrag 18.12.2026: kommt ins Paket, Entscheid des Orchestrators; den Paketteil baut der Paketvertrag).** Die Einheit trägt kein `NoNewPrivileges`: Damit ließe der Kern das setgid-Bit von `werkbank-mcp-hub` (`root:wb-hub` 2755) beim Start unwirksam, und der Halter gäbe dem Hub ohne die gid `wb-hub` keine Rolle. Ebenso kein Einhängeraum und kein `PrivateUsers` (sonst Überlaufgid in `SO_PEERCRED`). Die Einheit trägt auch keine Option, die in einer Nutzer-Einheit `NoNewPrivileges` nach sich zieht (Entscheid der Paketspur, 18.12.2026): ohne `CAP_SYS_ADMIN` setzt der Nutzer-Manager das Flag für `RestrictAddressFamilies`, `SystemCallFilter`, `SystemCallArchitectures`, `RestrictNamespaces`, `RestrictRealtime`, `LockPersonality`, `MemoryDenyWriteExecute` und die anderen Schlüssel der Liste der Kern-Einheit im Paketvertrag (`referenz.KERN_EINHEIT_NNP_SCHLUESSEL`), und dann wirkt das setgid-Bit nicht. alt: „`RestrictAddressFamilies=AF_UNIX` passt, weil der Hub nur Halter und Stelle über Unix-Sockets erreicht.“ Alter Text (Beschreibung; nicht im Paket): Der Paketvertrag führt in Schritt I keine Rolle `hub` (`rust/spec/paket/README.md`,
`rollen` nur `bruecke`; Rollenprogramm `hub` „folgt mit Zug 3“). Die Unit gehört darum nicht in dieses Paket. Vorgesehene Form, eine
Vorlage der Nutzer-Einheit je Sitzung, die der Kern-Dienst mit der Sitzung als Instanz startet:

```
# /usr/lib/systemd/user/werkbank-mcp-hub@.service
[Unit]
Description=werkbank MCP-Hub der Sitzung %i
[Service]
Type=exec
ExecStart=/usr/lib/werkbank/werkbank-mcp-hub --start %t/werkbank/hub/%i/start.json
StandardInput=socket
StandardOutput=socket
StandardError=journal
UMask=0077
Restart=no
```

dazu `werkbank-mcp-hub@.socket` mit `ListenStream=%t/werkbank/hub/%i/mcp.sock`, `Accept=no`, `SocketMode=0600`. Offen (OPEN 3): die
Rolle `hub` am Halter braucht die effektive gid der Rollengruppe `wb-hub`; eine Nutzer-Einheit kann `Group=` nicht setzen, das
Rollenprogramm (setgid `wb-hub`) liefert erst der Paketvertrag. Wie der Harness im Einschluss den Socket erreicht, legt der Vertrag des
Kern-Dienstes fest.

**Selbsteinschränkung unter Linux (Nachtrag 19.12.2026, Entscheid des Orchestrators).** Der Hub läuft als die Person und verarbeitet
fremde Antworten des Gateways. Direkt nach dem Lesen der Startdatei, vor jedem Faden, jedem Socket und jedem Lesen einer Liste,
legt er sich eine Landlock-Domäne auf (Crate `landlock` 0.4.8, wie der Einschluss; `src/einschraenkung.rs`): Lesen und Ausführen
nur unter `/usr`, `/etc`, `/proc` und `/dev`, alles nur im eigenen Ordner `stand`, sonst nichts im Dateisystem. Damit liest er
weder das Heim noch den Ordner und die Schlüssel der Stelle (Vertrag 6, Abschnitt 22), und er kann keinen Prozess außerhalb
seiner Domäne verfolgen. Die Domäne ist eine harte Forderung (Landlock ABI 2): Fehlt sie, wird eine Regel abgewiesen oder greift
sie nicht ganz, endet der Hub mit Exit 78 und `hub.einschraenkung_fehlt` (fail closed). Nicht erfasst sind `connect` auf einen
Unix-Socket nach Pfad, `stat` und die schon offenen Deskriptoren (stdio); die Restgrenze steht in Vertrag 6, Abschnitt 22.4.
Gemessen: `tests/einschraenkung.rs` (ein Kindprozess schränkt sich ein, liest und schreibt in `stand`, liest `/etc` und
`/proc/self`, und jeder Zugriff auf eine Schlüsseldatei daneben, ihren Ordner, eine neue Datei dort und den Ordner der
temporären Dateien endet mit `EACCES`).

**Start durch den Kern-Dienst (Nachtrag 18.12.2026).** Wann der Kern-Dienst den Hub einer Sitzung startet, was er in `start.json` schreibt, wie er die Socket-Einheit startet und stoppt, die Codes im Fehlerfall (fail closed: die Sitzung startet ohne MCP-Werkzeuge) und wie nur `mcp.sock` in den Einschluss kommt, steht im Vertrag `dienst`, Nachtrag „MCP-Hub je Sitzung (DI-H)“. Im Einschluss verbindet das zweite Programm dieses Crates, `werkbank-mcp-shim` (`src/bin/werkbank-mcp-shim.rs`), stdin und stdout des Harness Byte für Byte mit `/run/werkbank/mcp.sock`; `--socket <pfad>` nennt einen anderen absoluten Pfad (Tests). Exit 0 am Ende von stdin oder des Sockets, 69 wenn der Socket nicht erreichbar ist, 2 bei anderem Aufruf.

**stdio der Einheit (Befund 18.12.2026).** Mit `Accept=no` ist `StandardInput=socket` der hörende Socket, keine Verbindung (systemd.exec: `socket` ist für Dienste der Art inetd). `Accept=yes` ginge nicht: Die Instanz hieße dann nach der Verbindung, und `%i` wäre nicht die Sitzung. Darum nimmt der Hub, wenn fd 0 ein hörender Socket ist, genau eine Verbindung an und spricht stdio über sie (Abschnitt 9, `src/main.rs`).

**Windows.** Dienst `NT SERVICE\wb-hub` (Vertrag `halter`, Abschnitt 2.2): Der Hub-Dienst startet je Sitzung einen Hub-Prozess und
handelt als Vertreter (`mcp.liste` und `mcp.aufruf` mit `person`). Nicht gebaut: Unter Windows endet `werkbank-mcp-hub` mit Exit 78
(`hub.plattform`).

## 10. OPEN

1. Erledigt (Nachtrag 18.12.2026): Die Stelle gibt beim Einlösen den Schein aus (Vertrag 6, Abschnitt 20), unter Linux und macOS
   mit eingerichtetem Schein-Schlüssel. Ohne Schlüssel und unter Windows bleibt ein `unumkehrbar`-Aufruf mit `freigabe: true` am
   Halter fail closed (`halter.schein_fehlt`). alt: „Die Stelle gibt beim Einlösen noch keinen Schein aus“.
2. Die Zeile `hub.liste_geaendert` in Vertrag 5 (bis dahin stderr, Abschnitt 7).
3. Unit unter Linux im Paket mit Rollenprogramm `hub` (Abschnitt 9) und der Weg vom Harness zum Hub; Dienst unter Windows.
4. Erledigt 18.12.2026: Die Op `mcp.liste` am Halter ist gebaut (Vertrag `halter`, Abschnitt 15.4). alt: „noch nicht gebaut“.
5. Wer die Neubewertung auslöst (Admin der Firma, Person) und ob sie an eine Einordnung im Inventar der Stelle gebunden wird.

<!-- vom Bauvorgang angefuegt -->
> Hinweis: Dieser Text nennt Werkzeuge, die in diesem Klon nicht liegen: `wb-hub`.
> Sie gehoeren zum Setup der Maschine, aus der dieser Baum stammt; hier fehlen
> sie mit Absicht. Wer sie braucht, schreibt sich seine eigenen.
> *Named here, not shipped here.*
