# Vertrag 8, Teil E: Modellwege eines Firmenkunden (Fassung 1)

Stand 18.12.2026. Entscheid des Orchestrators, 18.12.2026: Ein Firmenkunde nutzt zwei Modellwege, the test account und ein
OpenAI-kompatibles Gateway der Firma. Dieser Teil legt die Schnittstelle zwischen dem Firmenkunden und uns fest. Er baut
keinen neuen Weiterreicher. Er ordnet die beiden Wege den vorhandenen Betriebsarten zu und legt eine reine Prüfung mit
festen Diagnosen fest.

Kennzeichen wie im Vertrag 8 (`README.md`, Kopf): „(V)“ festgelegt, „(H)“ hergeleitet, „(F)“ Annahme.

Grundlage, nicht wiederholt:
- Betriebsart 1 `openai-lokal`: `README.md`, Teil B (Abschnitte 10 und 11), Weg zum Ziel in Abschnitt 6, Schlüsseldatei in
  Abschnitt 5.2.
- Betriebsart 2 `kopf-einsetzen`: `README.md`, Teil C (Abschnitte 12 und 13), Halterweg in Abschnitt 5.1.
- Routen, Netzziele, Vorgabe der Firma und Plan Business: Vertrag 2, `rust/spec/einstellungen/README.md`, Abschnitte
  „Plan Business“, „Fassung 2“ und „Vorgabe der Firma für die Netzziele“.
- Modellliste je Weg: Vertrag `modellwahl`, `rust/spec/modellwahl/README.md`, Abschnitte 1 und 3.
- Befehle der Admins `werkbank-gateway` und `werkbank-ca-zulassung`: Paketvertrag, `rust/spec/paket/README.md`.

## E1. Die zwei Wege (V)

| Weg | Kennung | Route in Vertrag 2 | Betriebsart | Anmeldung |
|---|---|---|---|---|
| the test account | `copilot-business` | `art: cloud` mit einem Netzziel `api.business.githubcopilot.com`, Port 443, `zugriff: kopf-einsetzen`, `schluessel: true` | `kopf-einsetzen` (Teil C) | Token der Geräte-Anmeldung beim Halter, wahlweise das eingeschränkte Token der Admins |
| Gateway der Firma | `firmen-gateway` | `art: lokal` mit einem `ziel` der Form `https://<host>:<port>[<präfix>]/v1` (Port Pflicht nach Vertrag 2) | `openai-lokal` (Teil B) über den Halter (`--halter-ziel`) | persönlicher Schlüssel der Person beim Halter, `anmeldung.gateway` (Nachtrag 18.12.2026; alt: „Schlüssel je Rechner in der Schlüsseldatei der Route“) |

- **Ein Weg ist genau eine Route.** Eine Route, die keiner Zeile der Tabelle entspricht, ist kein Firmenweg. Das betrifft
  etwa die lokale Route mit `http://127.0.0.1…` (Ollama auf dem Rechner) und eine Cloud-Route nur mit den Zielen des Plans
  individual. Diese Routen bleiben gültig; sie fallen nur nicht unter diesen Teil.
- **Eine Route trägt beide Zeilen nie.** Die Art der Route schließt das aus: `ziel` ist an einer Cloud-Route verboten, und
  eine lokale Route hat keine Netzziele (Vertrag 2, Fassung 2).
- **Die Wahl trifft der Start, nicht der Modellweg (V).** Die Startdatei nennt die Route (Vertrag 1). Es gibt keinen
  Rückfall von einem Weg auf den anderen, auch nicht bei einem Fehler des Ziels (A13). Grund: Ein stiller Wechsel schickte
  Daten an einen Dienst, den die Person nicht gewählt hat.
- **Klassen der Daten.** Welche Klasse ein Weg sehen darf, steht im Feld `klasse` der Route und entscheidet das Datentor
  (Vertrag 3). Für the test account gilt beim Firmenkunden höchstens die Klasse für interne Daten; Kundendaten gehen dort nie
  hin. Das trägt die Vorgabe der Firma, nicht dieser Teil.

**Anwendereinwände (V, Nachtrag 18.12.2026; Entscheid des Orchestrators, 18.12.2026).** Ein Anwender hat dem Entwurf
zugestimmt und Bedingungen genannt. Sie gelten so:

| Bedingung | Regel | Wo |
|---|---|---|
| Gateway: HTTPS-Basis-URL bis `/v1` | `ziel` der Route `lokal` hat die Form `https://<host>:<port>[<präfix>]/v1`; `http` ist kein Firmenweg | E1, Vertrag 2 |
| Gateway: TLS gegen den Truststore des Systems | Kette und Hostname gegen den Truststore, nie abgeschaltet; Fehler `mw.ziel_tls` | E1 „TLS beider Firmenwege“ |
| Gateway: kein Zugriff per IP | ein `ziel` mit einer Adresse statt eines Namens endet mit `fw.ziel_adresse` | E4, Stufe 2b |
| Gateway: eine freigegebene Modell-ID gepinnt, keine Modellliste im Produkt | ein Modell je Start: das Modell der Route, sonst das des Starts; der Modellweg lässt nur dieses durch (Vertrag 8, Abschnitt 10). Eine Liste in Produkt oder Vorgabe gibt es nicht | E2 „Modellliste“ |
| DNS, Verbindung und TLS getrennt, ohne Endpunkt und Zugangsdaten | `mw.ziel_unaufloesbar`, `mw.ziel_nicht_erreichbar`, `mw.ziel_tls`; Sätze ohne Host und Schlüssel | E4 |
| Copilot: nur persönliche Geräteanmeldung | der Halter setzt nur `anmeldung.copilot` ein; das eingeschränkte Token nur mit dem Schalter der Admins `eingeschraenktes_token` (die ausdrückliche Freigabe der Firma) | E1, Halter-Vertrag |
| Copilot: Telemetrie aus | eine Business-Route mit einem Telemetrie-Ziel endet mit `fw.telemetrie_offen`; die Vorgabe der Firma streicht die Telemetrie-Ziele | E4, Stufe 2a |
| Copilot: Sitzungsfreigabe aus | Ausgänge gibt es nur über die Zielliste. Die Sitzungsfreigabe ist aus, weil ihr Ziel in keiner Zielliste steht; jeder nicht gelistete Host wird mit `mw.ziel_nicht_erlaubt` abgewiesen. Einen geratenen Schalter in den Einstellungen der Copilot CLI gibt es nicht | E6 Außentest, E-3 |
| Außentest für Anmeldung, erlaubte Anfrage und gesperrte Ausgänge | Attrappe auf Loopback ohne echtes Konto | E6 |

Nicht in diesem Teil: die Datenklasse am Durchsetzungspunkt je Konto (Stelle und Firmenvorgabe) und der Schlüssel des
Gateways im Halter. Beides entscheidet und baut eine eigene Spur. Die Prüfung `firmenweg` ist eine Vorprüfung; sie ersetzt
keinen Durchsetzungspunkt.

## E2. Was der Firmenkunde einstellt (V)

Alle Einstellungen der Admins liegen außerhalb des Repos und außerhalb des Einschlusses. Kein Schlüssel und kein Token steht
in einer Datei dieses Repos, in der Vorgabe, in argv oder in der Umgebung eines Programms.

| Was | Wo | Wer | Weg |
|---|---|---|---|
| Endpunkt des Gateways | Feld `ziel` der Route `lokal` in `/etc/werkbank/vorgabe.json` und in der Arbeitskopie | Admin | `sudo werkbank-gateway setzen <adresse> [<modell>]` |
| Modell des Gateways | Feld `modell` derselben Route; ohne Feld nennt der Start das Modell | Admin | wie oben |
| Schlüssel des Gateways | beim Halter, Geheimnis `anmeldung.gateway` der Person in der Ablage des Halters | Person | `werkbank-anmelden gateway`, Wert von stdin, nie über argv (Nachtrag 18.12.2026; alt: `/var/lib/werkbank/<nutzer>/modellweg.schluessel`, 0600, durch Admin oder Einrichten) |
| Ziel des Gateways beim Halter | Ziel in `/etc/werkbank/halter.json` mit `anmeldung.gateway`, Host, Port und Präfix aus `ziel` | Paket und Admin | `sudo werkbank-gateway setzen` schreibt Vorgabe und `halter.json` (Paketvertrag, Nachtrag Gateway-Schlüssel) |
| Firmen-CA | Truststore des Systems | IT der Firma | übliche Verteilung der Firma; das Paket ändert den Truststore nie |
| Netz außerhalb privater Adressen | Feld `ziel_oeffentlich` der Route `lokal` | Admin | Vorgabe; Vorgabe aus |
| Ziele von the test account | Netzziele der Route `copilot` in der Vorgabe | Paket und Admin | Vorgabe des Pakets; die Person kann nur streichen |
| Anmeldung bei GitHub | Ablage des Halters, `anmeldung.copilot` | Person | `werkbank-anmelden copilot` (Gerätefluss außerhalb der Sitzung) |
| Eingeschränktes Token | Feld `eingeschraenktes_token` der Route `copilot`, Ablage `anmeldung.copilot.eingeschraenkt` | Admin | Vorgabe; Vorgabe aus |
| Zulassung der lokalen CA | Feld `ca_zulassung` in `/etc/werkbank/lauf.json` | Admin | `sudo werkbank-ca-zulassung zugelassen` |

**Firmen-CA (V).** Der Modellweg prüft TLS zum Gateway nur gegen den Truststore des Systems (Abschnitt 6). Eine eigene
CA-Datei je Route nimmt er nicht an, und `SSL_CERT_FILE`, `SSL_CERT_DIR` und `OPENSSL_CONF` beenden seinen Start (Abschnitt 4,
Schritt 0). Grund: Eine CA-Datei je Route wäre ein zweiter Truststore, den ein Prozess der Person ändern könnte. Steht die
Firmen-CA nicht im Truststore, scheitert jede Anfrage an das Gateway mit 502 `mw.ziel_tls` und dem Text `TLS zum Ziel: Kette
unbekannt` (E4; Nachtrag 18.12.2026). alt: „mit 502 `mw.ziel_nicht_erreichbar`“.

**TLS beider Firmenwege (V, Entscheid des Orchestrators, 18.12.2026).** Maßstab ist der Arbeitsplatz der Firma: Die Firmen-CA
liegt im Truststore des Systems, und beide Firmenwege vertrauen ihr, ohne dass jemand eine Prüfung abschaltet. Kein Weg kennt
einen Schalter für unsichere Verbindungen oder ohne Prüfung des Hostnamens. Die ausgehende Verbindung macht für
`firmen-gateway` der Modellweg (`rust/crates/modellweg/src/tls.rs`, `SystemTls`) und für `copilot-business` der Halter
(`rust/crates/halter/src/ziel.rs`, `verbinden`). Beide bauen `native_tls::TlsConnector` mit den Vorgaben und mindestens
TLS 1.2: unter Linux OpenSSL mit den Pfaden des Systems, Prüfung von Kette und Hostname eingeschaltet. Ein TLS-Fehler zum
Gateway ist `mw.ziel_tls` (Vertrag 8, Abschnitt 6, Nachtrag 18.12.2026). Ein TLS-Fehler des Halters bleibt `halter.ziel_fehler`
und beim Modellweg `mw.halter_fehler`; einen eigenen Code dort gibt es nicht (E-4).

**Modellliste (V, nur Verweis).** Für das Gateway misst „Lauf starten“ `GET <ziel>/models` (Vertrag `modellwahl`,
Abschnitt 3, Weg `pi`, und Abschnitt 5.2 des Vertrags 8 für den Schlüssel). Für the test account liefert der Halter die Liste
des Kontos aus `GET /models` am Modell-Host. Eine Liste in der Vorgabe gibt es nicht.

## E3. Was wir liefern (V)

1. **Die Prüfung `firmenweg`** im Crate `lauf`, Modul `firmenweg`. Sie ist rein: Sie öffnet keine Datei, startet kein Kind
   und berührt kein Netz. Eingaben sind die gelesenen Einstellungen (Vertrag 2), der Schlüssel der Route aus der Startdatei,
   ob die Ablage des Halters ein Geheimnis `anmeldung.gateway` hat (`gateway_angemeldet`, ein Wahrheitswert, den der Aufrufer
   misst; Nachtrag 18.12.2026) und der Wert `ca_zulassung` (Vertrag 1, Konfiguration). Der Aufrufer misst nur, ob die Datei
   `anmeldung.gateway` in der Ablage des Halters der Person liegt (`fstat`, nie den Inhalt). alt: „die Schlüsseldateien der
   Konfiguration (`schluessel`)“.
   - `wege(einstellungen)` nennt jede Route, die ein Firmenweg ist, mit ihrer Kennung aus E1, in der Reihenfolge der Datei.
   - `waehle(einstellungen, route, lage)` gibt den Weg der Route oder genau eine Diagnose aus E4.
   - `pruefe_route(route, lage)` prüft eine einzelne Route: kein Firmenweg ergibt „weiter wie bisher“, ein Firmenweg den Weg
     oder eine Diagnose der Stufen 2a bis 5.
   - `stand(einstellungen, lage)` nennt je Firmenweg den Schlüssel der Route und die Kennung aus E1 oder den Code aus E4.
2. **Die beiden Betriebsarten** nach Teil B und Teil C, unverändert.
3. **Die Befehle der Admins** nach dem Paketvertrag, unverändert.
4. **Aufruf in „Lauf starten“ (E-2, Entscheid des Orchestrators, 18.12.2026).** Schritt 7a (Vertrag 1) ruft
   `pruefe_route` für die Route des Starts als erste Handlung, vor der Zielliste, vor der CA und vor dem Start des Modellwegs.
   Eine Route, die kein Firmenweg ist, startet unverändert. Eine Diagnose beendet den Start; es gibt keinen Rückfall auf eine
   andere Route. Auf stderr stehen zwei Zeilen:

   | Diagnose | erste Zeile | Exit | zweite Zeile |
   |---|---|---|---|
   | `fw.schluessel_fehlt` | `lauf.modellweg_fehlt: Modellweg nicht startbar` | 69 | `lauf.firmenweg: fw.schluessel_fehlt: Kein Schluessel fuer das Gateway beim Halter` |
   | `fw.ca_offen` | `lauf.ca_nicht_zugelassen: Lokale CA nicht zugelassen` | 78 | `lauf.firmenweg: fw.ca_offen: Lokale CA nicht zugelassen, Admin fragen` |
   | `fw.ca_abgelehnt` | `lauf.ca_nicht_zugelassen: Lokale CA nicht zugelassen` | 78 | `lauf.firmenweg: fw.ca_abgelehnt: Lokale CA abgelehnt` |
   | `fw.telemetrie_offen` | `lauf.firmenweg_vorgabe: Vorgabe des Firmenwegs nicht zulaessig` | 78 | `lauf.firmenweg: fw.telemetrie_offen: Telemetrie-Ziel in der Route, Admin streicht es` |
   | `fw.ziel_adresse` | `lauf.firmenweg_vorgabe: Vorgabe des Firmenwegs nicht zulaessig` | 78 | `lauf.firmenweg: fw.ziel_adresse: Gateway nur ueber einen Namen, nicht per IP` |

   Grund für den alten Code bei `fw.schluessel_fehlt` (Nachtrag 18.12.2026: der Satz lautet jetzt `Kein Schluessel fuer das
   Gateway beim Halter`): Vertrag 1 nennt für eine lokale Route ohne Schlüsseldatei schon
   `lauf.modellweg_fehlt`; die zweite Zeile ergänzt nur die Diagnose. Grund für den neuen Code `lauf.ca_nicht_zugelassen`
   mit Exit 78: Bisher startete der Modellweg und endete mit `mw.ca_nicht_zugelassen`, „Lauf starten“ meldete dann nur
   `lauf.modellweg_nicht_bereit`; die Ursache ist eine Einstellung der Admins, kein Ausfall. Die Prüfung des Modellwegs bleibt
   als zweite Sperre.
   Die Codes `fw.route_unbekannt` und `fw.kein_firmenweg` erscheinen hier nie: Die Route prüft Schritt 4 vorher, und eine
   Route ohne Firmenweg startet wie bisher.
5. **Hinweiszeile in `werkbank-pruefen` (E-2).** Der Prüfbefehl liest `/etc/werkbank/vorgabe.json` mit dem Leser des
   Vertrags 2, dazu `schluessel` und `ca_zulassung` aus `/etc/werkbank/lauf.json`, und ruft `stand`. Je Firmenweg schreibt er
   eine Zeile `pruef.hinweis_firmenweg: Route <route>: <kennung oder code>`, in der Reihenfolge der Schlüssel der Routen. Das
   ist ein Hinweis, kein Befund: Er färbt das Ergebnis nicht rot und zählt nicht in `pruef.rot`. Fehlt die Vorgabe oder ist
   sie ungültig, steht keine Zeile da; das melden andere Prüfungen. Die Zeile nennt keinen Pfad, keinen Host und keinen
   Schlüssel. Im Feld `firmenwege` der Lage steht ein Objekt aus Schlüssel der Route und Stand.
6. **Fälle mit Attrappen:** nur Einstellungen im Speicher, keine echten Dienste, keine echten Schlüssel (Modul
   `firmenweg`, Tests).

## E4. Feste Diagnosen (V)

**Vor dem Start (`waehle`).** Die erste zutreffende Stufe nennt die Diagnose. Jede Diagnose endet fail closed: Der Weg wird
nicht gewählt, und es gibt keinen Ersatzweg.

| Stufe | Code | Bedingung | Satz (fest, ASCII) |
|---|---|---|---|
| 1 | `fw.route_unbekannt` | die Route steht nicht in den Einstellungen | `Route nicht in den Einstellungen` |
| 2 | `fw.kein_firmenweg` | die Route entspricht keiner Zeile von E1 | `Route ist kein Firmenweg` |
| 2a | `fw.telemetrie_offen` | Weg `copilot-business`, ein Netzziel der Route ist ein Telemetrie-Host beider Pläne, eine Unterdomänen-Form darüber oder trägt eine Pfadregel `/telemetry` oder darunter (Nachtrag 18.12.2026) | `Telemetrie-Ziel in der Route, Admin streicht es` |
| 2b | `fw.ziel_adresse` | Weg `firmen-gateway`, der Host von `ziel` ist eine Adresse statt eines Namens (Nachtrag 18.12.2026) | `Gateway nur ueber einen Namen, nicht per IP` |
| 3 | `fw.ca_offen` | Weg `copilot-business`, `ca_zulassung` ist `offen` | `Lokale CA nicht zugelassen, Admin fragen` |
| 4 | `fw.ca_abgelehnt` | Weg `copilot-business`, `ca_zulassung` ist ein anderer Wert als `zugelassen` und `offen` | `Lokale CA abgelehnt` |
| 5 | `fw.schluessel_fehlt` | Weg `firmen-gateway`, die Ablage des Halters hat kein `anmeldung.gateway` (Nachtrag 18.12.2026; alt: „die Konfiguration nennt keine Schlüsseldatei für die Route“, Satz `Keine Schluesseldatei fuer das Gateway`) | `Kein Schluessel fuer das Gateway beim Halter` |

- Die Sätze nennen keinen Pfad, keinen Host, keinen Schlüssel und keinen Namen der Firma.
- `fw.ca_offen` und `fw.ca_abgelehnt` sagen dasselbe wie `mw.ca_nicht_zugelassen` (Abschnitt 13.5), nur vor dem Start des
  Modellwegs. Der Modellweg prüft unverändert selbst; die Prüfung hier ersetzt seine Prüfung nicht.
- Ob der Halter den Schlüssel für das Ziel einsetzen kann, prüft der Modellweg mit `schluessel.vorhanden`
  (`mw.halter_kein_schluessel`). Die Prüfung hier liest keine Datei. Eine Datei `modellweg.schluessel` der Person liest für das
  Gateway niemand mehr (Nachtrag 18.12.2026; alt: „Ob die Schlüsseldatei existiert und die richtige Form hat, prüft der Modellweg
  (`mw.schluessel_datei`, `mw.schluessel_form`)“).

**Im Betrieb (vorhandene Codes, nur zugeordnet).** Diese Tabelle führt keine neuen Codes ein. Sie sagt, was ein Code des
Modellwegs beim Firmenkunden bedeutet.

| Weg | Code | Status | Bedeutung für den Firmenkunden | Abhilfe |
|---|---|---|---|---|
| beide | `mw.ziel_unaufloesbar` (Start) | Exit 69 | Name nicht auflösbar, etwa ohne VPN | VPN und DNS prüfen |
| `firmen-gateway` | `mw.ziel_oeffentlich` (Start) | Exit 69 | Name löst auf eine öffentliche Adresse auf | Netz prüfen oder `ziel_oeffentlich` setzen |
| `firmen-gateway` | `mw.ziel_nicht_erreichbar` | 502 | keine Verbindung, Abbruch im Handshake | Erreichbarkeit prüfen |
| `firmen-gateway` | `mw.ziel_tls`, Text `TLS zum Ziel: Kette unbekannt` | 502 | die Kette führt zu keiner Wurzel des Truststores, etwa ohne Firmen-CA | Firmen-CA in den Truststore des Systems |
| `firmen-gateway` | `mw.ziel_tls`, Text `TLS zum Ziel: Hostname passt nicht` | 502 | das Zertifikat nennt den Host aus `ziel` nicht | Adresse des Gateways oder Zertifikat prüfen |
| `firmen-gateway` | `mw.ziel_frist` | 504 | kein Kopf binnen 600 s | Last des Gateways prüfen |
| `firmen-gateway` | `mw.modell_nicht_erlaubt` | 403 | das Modell der Anfrage ist nicht das Modell der Route | Modell der Route oder des Starts |
| `firmen-gateway` | Status des Gateways, etwa 401 oder 403 `policy_model_blocked` | unverändert | das Gateway lehnt Schlüssel oder Modell ab | Schlüssel oder Freigabe im Gateway |
| `copilot-business` | `mw.ca_nicht_zugelassen` (Start) | Exit 78 | lokale CA nicht zugelassen | `sudo werkbank-ca-zulassung zugelassen` |
| `copilot-business` | `mw.halter_kein_schluessel` (Start) | Exit 78 | keine Anmeldung beim Halter | `werkbank-anmelden copilot` |
| `copilot-business` | 403 oder 405 des Modellwegs, `halter.pfad_verboten` | 403, 405 | Host, Pfad oder Methode fehlt in der Zielliste | Kette lesen, Vorgabe ergänzen |

## E5. Grenzen (V, ehrlich)

- **Nicht gemessen:** der ganze Weg mit einem echten Konto des Plans Business und mit einem echten Gateway der Firma. Die
  Fälle dieses Teils laufen nur gegen Einstellungen im Speicher.
- **Ein Modell je Gateway-Route.** Der Modellweg lässt genau ein Modell durch (Abschnitt 10). Mehrere Modelle brauchen mehrere
  Starts oder das Gateway aus Vertrag 7.
- **Schlüssel des Gateways beim Halter (Nachtrag 18.12.2026).** Er liegt als Datei 0600 der Person in der Ablage des Halters
  (Halter-Vertrag, Abschnitt 2.3). Ein Prozess derselben Person außerhalb des Einschlusses kann sie lesen, bis der Halter als
  eigener Systemnutzer läuft (Halter-Vertrag, OPEN 9). Der Modellweg und der Agent halten ihn nie. alt: „Schlüssel des Gateways in
  einer Datei der Person (OPEN 5 und OPEN 17)“.
- **Zwei Auflösungen am Gateway.** Der Modellweg prüft das Firmennetz an seiner Auflösung; der Halter verbindet mit eigener
  Auflösung (Vertrag 8, OPEN 79).
- **Nur Linux.** Unter Windows und macOS gelten die Grenzen aus Abschnitt 17a.
- **TLS-Fehler mit eigenem Code nur am Gateway und nur unter Linux.** `mw.ziel_tls` trennt seit dem 18.12.2026 eine fehlende
  Firmen-CA und einen falschen Hostnamen von einem abgelehnten Verbindungsaufbau. Die Unterscheidung liest den Text von
  OpenSSL; unter macOS und Windows bleibt `mw.ziel_nicht_erreichbar`. Für the test account bleibt es bei `mw.halter_fehler`
  (E-4). alt: „Eine fehlende Firmen-CA und ein abgelehnter Verbindungsaufbau zeigen beide `mw.ziel_nicht_erreichbar` (OPEN E-1).“

## E6. Fälle (V)

Die Fälle stehen als Tests im Modul `firmenweg` des Crates `lauf`, in den Tests von Schritt 7a und im Prüfbefehl:

| Fall | Erwartung |
|---|---|
| Vorführdatei-artige Einstellungen: Route `copilot` mit Business-Zielen, Route `lokal` mit `http://127.0.0.1…` | `wege` nennt nur `copilot` als `copilot-business` |
| Route `lokal` mit `https://…/v1` | `wege` nennt `lokal` als `firmen-gateway` |
| Cloud-Route nur mit Zielen des Plans individual | kein Firmenweg |
| Business-Ziel mit `schluessel: false` | kein Firmenweg |
| unbekannte Route | `fw.route_unbekannt` |
| `copilot-business` mit `offen`, `abgelehnt`, anderem Wert, `zugelassen` | `fw.ca_offen`, `fw.ca_abgelehnt`, `fw.ca_abgelehnt`, Weg |
| `firmen-gateway` ohne und mit `anmeldung.gateway` beim Halter (alt: Schlüsseldatei) | `fw.schluessel_fehlt`, Weg |
| Betriebsart 1 über den Halter (`rust/crates/modellweg/tests/`): Attrappe des Halters mit `beginn`, `teil`, `ende` | 200, Körper und Tokens wie vom Halter, eine Zeile `modell.aufruf` mit `ziel` gleich `--halter-ziel`, ohne Anmeldekopf |
| derselbe Aufbau, Halter ohne Schlüssel beim Start | Exit 78 `mw.halter_kein_schluessel` |
| derselbe Aufbau, Halter antwortet `halter.ziel_tls_kette`, `halter.ziel_tls_name`, `halter.ziel_fehler` | 502 `mw.ziel_tls` mit Kette, mit Hostname, 502 `mw.ziel_nicht_erreichbar` |
| Gegenprobe: Betriebsart 1 mit `https`-Ziel und `--schluessel-datei` | Exit 64 `mw.aufruf`; die Datei wird nicht gelesen |
| `firmen-gateway` mit `ca_zulassung` `abgelehnt` | Weg (die CA betrifft nur the test account) |
| jeder Satz | ASCII, ohne `/`, höchstens 80 Byte |
| `pruefe_route` an einer Route ohne Firmenweg, mit jedem Wert von `ca_zulassung` | weiter wie bisher |
| `stand` mit Business und Gateway, ohne Schlüsseldatei und mit `offen` | `fw.ca_offen`, `fw.schluessel_fehlt` |
| Schritt 7a: Gateway ohne Schlüsseldatei, Business mit `offen` | die zwei Zeilen aus E3, Punkt 4, Exit 69 und 78, kein Modellweg (`rust/crates/lauf/src/ablauf/tests.rs`) |
| `werkbank-pruefen` mit Vorgabe aus Business und Gateway, `ca_zulassung` `offen` | zwei Hinweiszeilen, Exit 0 (`rust/crates/werkbank-pruefen/tests/sammeln.rs`) |
| TLS zum Gateway, Test-CA über `SSL_CERT_FILE`, richtige CA und richtiger Hostname | 200 (`rust/crates/modellweg/tests/tls.rs`) |
| dieselbe Attrappe, fremde CA oder leere Umgebung | 502 `mw.ziel_tls`, `TLS zum Ziel: Kette unbekannt`, Zeile `ziel_fehler` |
| richtige CA, Zertifikat für einen anderen Hostnamen | 502 `mw.ziel_tls`, `TLS zum Ziel: Hostname passt nicht` |
| Business mit Telemetrie-Host, mit `*.githubcopilot.com`, mit Pfad `/telemetry`; Gegenprobe ohne Telemetrie | `fw.telemetrie_offen` vor der CA; Gegenprobe: Weg |
| Gateway mit `https://10.20.30.40:8443/v1`, mit und ohne Schlüsseldatei; Gegenprobe mit Namen | `fw.ziel_adresse`; Gegenprobe: Weg |
| Außentest the test account auf Loopback (`rust/crates/modellweg/tests/kopf.rs`, `copilot_business_lets_the_model_request_through_and_blocks_every_other_exit`): Anmeldung beim Halter, `POST /chat/completions` | 200, genau eine Zeile an den Halter |
| derselbe Aufbau ohne Anmeldung (`halter.kein_schluessel`) | 503 `mw.halter_kein_schluessel` |
| `POST /telemetry` am Modell-Host; CONNECT an den Telemetrie-Host und an einen fremden Host | 403 `mw.pfad_nicht_erlaubt` und 403 `mw.ziel_nicht_erlaubt`, nichts an den Halter |

## E7. OPEN

- **E-1:** erledigt (Vertrag 8, Abschnitt 6, Nachtrag 18.12.2026; E1 „TLS beider Firmenwege“). alt: „eigener Code für einen
  TLS-Fehler zum Gateway (`mw.ziel_tls`), getrennt von `mw.ziel_nicht_erreichbar`.“
- **E-2:** erledigt (E3, Punkte 4 und 5), nur in der Reihenfolge unter Linux und macOS (`ablauf.rs`). Die Reihenfolge unter
  Windows (`ablauf_win`) ruft die Prüfung noch nicht; dort startet die Cloud-Route ohnehin nicht (Abschnitt 17a). alt: „Aufruf
  der Prüfung in „Lauf starten“ vor dem Modellweg und in `werkbank-pruefen`. Gebaut ist nur die Prüfung.“
- **E-3:** Messung mit echtem Konto des Plans Business und echtem Gateway durch den Firmenkunden. Dazu (Nachtrag 18.12.2026):
  den Endpunkt der Sitzungsfreigabe der Copilot CLI am echten Konto messen und als Gegenprobe aufnehmen; ebenso klären,
  wozu `POST /agents/sessions` am Modell-Host dient, das die Zielliste der Vorgabe erlaubt.
- **E-4:** eigener Code für einen TLS-Fehler des Halters zu einem Ziel von the test account. Der Halter hat seit dem
  18.12.2026 `halter.ziel_tls_kette` und `halter.ziel_tls_name`; Betriebsart 2 bildet sie noch auf `mw.halter_fehler` ab.
- **E-5:** Messung des Halterwegs der Betriebsart 1 mit einem echten Gateway der Firma (Teil von E-3).

<!-- vom Bauvorgang angefuegt -->
> Hinweis: Dieser Text nennt Werkzeuge, die in diesem Klon nicht liegen: `pi`.
> Sie gehoeren zum Setup der Maschine, aus der dieser Baum stammt; hier fehlen
> sie mit Absicht. Wer sie braucht, schreibt sich seine eigenen.
> *Named here, not shipped here.*
