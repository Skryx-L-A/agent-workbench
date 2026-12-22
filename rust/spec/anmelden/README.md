# Vertrag 9: Anmeldung der Copilot CLI (`werkbank-anmelden`)

Stand 01.12.2026 (Bau unter Windows, Abschnitt 3d). alt: Stand 27.11.2026 (Nachtrag System-Truststore, Schritt 6). Befehl `werkbank-anmelden copilot [--uebernehmen] [--neu]`. Crate `rust/crates/anmelden/`, Programm `werkbank-anmelden`.
Grundlage: Vertrag 1 (`rust/spec/start/`, Harness `copilot`, Schlüsselweg Option (a)), Vertrag 8
(`rust/spec/modellweg/`, Abschnitt 5) und der Halter-Vertrag (`rust/spec/halter/README.md`, Abschnitt 2.3, Nachtrag B05).

**Nachtrag Halter (23.11.2026, Schritt I, Linux):** Das Ziel der Anmeldung ist das Geheimnis `anmeldung.copilot` in der
Ablage des Halters, nicht mehr die Datei `/var/lib/werkbank/<nutzer>/copilot.schluessel`. Grund: Ab Schritt I liegt der
Anmeldeschlüssel der Cloud-Route nur beim Halter (Weg A, Befund B05); unter Linux Schritt I schreibt `werkbank-anmelden` ihn
direkt in dessen Ablage (Projektentscheid, 23.11.2026, F7 b). Was sich ändert, steht an der Stelle mit „alt → neu“. Ablauf,
Codes, Exitcodes und feste Sätze bleiben; die Schlüsseldatei heißt in diesem Vertrag weiter so und meint jetzt diese Datei.

**Nachtrag Gateway (Entscheid des Orchestrators, 18.12.2026; Halter-Vertrag, Nachtrag Gateway-Schlüssel):** Der persönliche
Schlüssel des Gateways der Firma kommt mit `werkbank-anmelden gateway [--neu]` in die Ablage des Halters, als Datei
`anmeldung.gateway` derselben Form und mit demselben Schreibweg wie `anmeldung.copilot` (`O_EXCL`, 0600, `fsync`, Tausch; mit
`--neu` ersetzt ein Tausch eine vorhandene Datei, ohne `--neu` endet eine vorhandene mit `anmelden.datei_da`). Es gibt keinen
Gerätefluss und keine CLI: Der Befehl liest den Wert als genau eine Zeile von stdin, höchstens 4097 Byte, Form
`^[\x21-\x7e]{1,4096}$` mit oder ohne LF; ist stdin ein Terminal, schaltet er das Echo für die Eingabe ab; lässt sich das Echo nicht abschalten, endet er mit `anmelden.aufruf`, ohne zu lesen. Eine andere Form endet mit
Exit 65 `anmelden.gateway_form` und dem festen Satz `Schluessel des Gateways hat falsche Form`, ohne Datei. Der Wert steht nie in
argv, in der Umgebung, auf einer Ausgabe oder im Journal; der Puffer wird nach dem Schreiben genullt. `--uebernehmen` gibt es für
`gateway` nicht (`anmelden.aufruf`). Die Prüfung des echten Heims (Abschnitt 4) und der Schutz vor einem Kernabbild (Abschnitt 3c)
gelten unverändert. Unter Windows übergibt der Befehl den Wert mit `anmeldung.uebergeben` wie in Abschnitt 3d. Es ändern sich die
Abschnitte 2 und 5 (Aufrufsatz `Aufruf: werkbank-anmelden copilot [--uebernehmen] [--neu] | gateway [--neu]`).

**Nachtrag Windows (Entscheide des Orchestrators, 01.12.2026, W2, W5 und W7; Plan „Halter unter Windows“, Variante D):** Unter
Windows schreibt `werkbank-anmelden` nicht in die Ablage, sondern übergibt das Token mit der Op `anmeldung.uebergeben` über die Pipe an
den Halter (Abschnitt 3d). Alles Übrige dieses Vertrags beschreibt Linux; was unter Windows anders ist, steht nur in Abschnitt 3d.
Der Weg unter Windows ist gebaut (Abschnitt 3d, „Stand des Baus“). alt: „Gebaut ist unter Windows nichts; das Crate steht unter
`cfg(unix)`.“

## 1. Zweck und Grenze

Nach `copilot login` liegt das Token der Organisation sonst im Heim des Nutzers (`~/.copilot/config.json` oder im
Schlüsselbund unter `copilot-cli`). Im Produkt soll es nur in der Ablage des Halters liegen, als Datei `anmeldung.copilot`
(Abschnitt 2). Diese Datei liest nur der Halter, außerhalb des Einschlusses; der Modellweg erhält das Token nie, und im
Einschluss steht nur der feste Platzhalter. alt: „nur in `/var/lib/werkbank/<nutzer>/copilot.schluessel`; diese Datei liest
der Modellweg“.

Der Befehl meldet die CLI in einem Wegwerf-Heim an und legt das Token in die Schlüsseldatei. Er startet keine Sitzung
und kein Modell. Er prüft nie, ob das Token beim Dienst gilt.

Mit `--uebernehmen` (Abschnitt 3b) übernimmt er eine Anmeldung, die die CLI schon im Heim des Nutzers hält: Das Token
wandert aus `config.json` in die Schlüsseldatei, ohne neue Anmeldung und ohne Browser. Danach steht es nur noch in der
Schlüsseldatei. Der Gerätefluss bleibt der Weg für neue Nutzer; einen Weg über stdin gibt es nicht.

## 2. Aufruf

- `werkbank-anmelden copilot` legt die Datei an. Ist sie da, endet der Befehl mit `anmelden.datei_da`, bevor die CLI startet.
- `werkbank-anmelden copilot --neu` ersetzt eine vorhandene Datei atomar (rename).
- `werkbank-anmelden copilot --uebernehmen` und `werkbank-anmelden copilot --uebernehmen --neu` übernehmen die Anmeldung
  der CLI (Abschnitt 3b); `--neu` ersetzt dort eine Schlüsseldatei mit anderem Inhalt.
- Jede andere Form (kein Argument, anderes Harness, unbekannte Option, `--neu` vor `copilot`, `--neu` doppelt,
  `--neu` vor `--uebernehmen`, `--uebernehmen` doppelt oder vor `copilot`) endet mit `anmelden.aufruf`. Der Befehl liest
  nichts von stdin, nimmt kein Argument mit einem Geheimnis und kennt keine weitere Option.

**Ziel (Nachtrag Halter).** Der Zielordner ist die Ablage des Halters `<heim>/.local/state/agent-workbench/halter/geheim/`,
die Schlüsseldatei darin heißt `anmeldung.copilot` (Name des Geheimnisses nach dem Halter-Vertrag, Abschnitt 4). `<heim>` ist das
Feld 6 des Eintrags der eigenen Nutzerkennung in `/etc/passwd`; es muss ein absoluter Pfad sein. `HOME` und `XDG_STATE_HOME`
liest der Befehl nicht. Grund: Der Halter läuft als Benutzereinheit (`wb-halter.service`) mit der Umgebung des Nutzer-Managers,
der Befehl mit der Umgebung des Terminals und `postrm` als root; nur der Pfad aus `passwd` ist für alle drei derselbe (Halter-Vertrag
2.3). alt: „Der Zielordner ist `/var/lib/werkbank/<nutzer>`. Der Name des Nutzers kommt aus `/etc/passwd` nach der eigenen
Nutzerkennung und muss ein einfacher Kontoname sein (`[a-z_][a-z0-9_-]*`, höchstens 32 Zeichen). Den Ordner legt das Paket an
(Eigentümer der Nutzer, 0700); der Befehl legt ihn nie an.“

Regeln für die Ablage (Schritt 3 und 3b Schritt 6):

- Die Ebenen unter dem Heim sind `.local`, `.local/state`, `agent-workbench`, `halter` und `geheim`. Der Befehl öffnet das Heim
  (`O_DIRECTORY`) und jede Ebene relativ zur vorigen mit `O_NOFOLLOW`; er setzt nie einen Pfad zusammen.
- Das Heim und jede vorhandene Ebene ist ein Ordner, kein Verweis, gehört der eigenen Nutzerkennung und ist für andere nie
  schreibbar. Für die Gruppe schreibbar darf eine Ebene über `geheim` (und das Heim) nur sein, wenn ihre Gruppe (gid aus `fstat`)
  die private Gruppe der eigenen Kennung ist. `geheim` hat genau den Modus 0700. alt: „für Gruppe und andere nicht schreibbar“.
- **Private Gruppe (Entscheid des Orchestrators, 28.11.2026):** dieselbe Regel wie im Halter-Vertrag (`rust/spec/halter/README.md`,
  Punkt „Private Gruppe“). Die Gruppe ist privat, wenn alle drei Bedingungen zutreffen: (a) die gid ist die Hauptgruppe (Feld 4)
  des einen Eintrags der eigenen uid in `/etc/passwd`; (b) `/etc/group` hat genau eine Zeile mit dieser gid, und sie nennt kein
  Mitglied außer der eigenen Kennung; (c) kein anderer Eintrag in `/etc/passwd` hat diese gid als Hauptgruppe. Der Befehl liest
  beide Dateien selbst und streng wie der Halter: NIS-Zeilen, kaputte Zeilen mit Name, uid oder gid, doppelte Einträge und eine
  gid mit Vorzeichen heben die Ausnahme auf. Ist `/etc/group` nicht lesbar, gilt kein Gruppenschreibrecht. Sonst bleibt es bei
  `ziel_nicht_schreibbar` (fail closed). Grund: Ubuntu gibt einem Nutzer mit eigener Gruppe die umask 002; `~/.local` hat dann
  0775, und der Befehl endete auf dem Ubuntu-Cloud-Abbild 26.04.1 mit Exit 14 (gemessen in der Wegwerf-VM). Der Code
  (`src/gruppe.rs`) ist eine wortgleiche Kopie der Funktionen `private_gruppe`, `nss_nur_dateien` und `chmod_g_w` des
  Halters mit denselben Fällen; dieselbe Kopie
  trägt `werkbank-pruefen`. Grund der Kopie: Die drei Sicherheits-Crates haben kein gemeinsames Crate, das selbst ein
  Sicherheits-Crate des Mutantentors ist. Die Prüfnaht `WB_ANMELDEN_GROUP` (nur Testbau, nur mit `WB_TESTUMGEBUNG=1`) ersetzt
  `/etc/group` wie `WB_ANMELDEN_PASSWD` die Datei `/etc/passwd`.
- **Quellen der Namensdienste (Nachtrag 1 zum Entscheid des Orchestrators, 28.11.2026):** Was der Befehl nicht sieht, darf nicht
  zur Annahme einer privaten Gruppe führen (LDAP oder sssd auf Firmenrechnern). Der Befehl liest `/etc/nsswitch.conf` streng wie
  der Halter (`nss_nur_dateien`): Die Zeilen `passwd:` und `group:` stehen genau einmal, `initgroups:` höchstens einmal, jede nennt
  mindestens eine Quelle, und jede Quelle ist `files` oder `systemd`. Eine andere Quelle (`sss`, `ldap`, `nis`, `compat`), eine
  Aktion in eckigen Klammern, ein unbekanntes Wort, eine fehlende oder doppelte Zeile und eine fehlende oder nicht lesbare Datei
  machen die Gruppe nicht prüfbar: Gruppenschreibrecht führt dann zu `ziel_nicht_schreibbar` wie zuvor. Die Prüfnaht
  `WB_ANMELDEN_NSSWITCH` (nur Testbau, nur mit `WB_TESTUMGEBUNG=1`) ersetzt die Datei.
- **Hinweis mit der Abhilfe (Nachtrag 1):** Endet der Befehl mit `ziel_nicht_schreibbar` und sind das Heim oder Ebenen über
  `geheim` Ordner der eigenen Kennung, für andere nicht schreibbar, aber für eine Gruppe schreibbar, die nicht die private Gruppe
  ist, steht vor der Zeile des Codes auf stderr genau eine Zeile `Hinweis: Ordner der Ablage sind fuer ihre Gruppe schreibbar, und
  die Gruppe ist nicht als private Gruppe pruefbar. Abhilfe: chmod g-w <pfade>` (ein Satz auf einer Zeile). `<pfade>` sind die
  absoluten Pfade dieser Ordner in der Reihenfolge der Kette, durch Leerzeichen getrennt; ein Pfad mit einem anderen Zeichen als
  Buchstabe, Ziffer oder `/._-` steht in einfachen Anführungszeichen (`chmod_g_w`, wortgleich mit dem Halter). Die Zeile nennt nur
  Pfade der Ablage-Kette, nie einen Inhalt. Ohne solchen Ordner (etwa bei o+w oder einem Verweis) fehlt die Zeile.
- Fehlt eine Ebene, legt der Befehl sie an (`mkdirat`, Modus 0700, unter `umask` 077) und prüft sie danach wie eine vorhandene.
  Legt ein anderer Prozess sie zugleich an (`EEXIST`), gilt die Prüfung der vorhandenen Ebene. alt: Der Befehl legte den Zielordner
  nie an.
- Verletzt eine Ebene eine Regel, fehlt das Heim oder hat `passwd` keinen Eintrag mit absolutem Heim: `ziel_nicht_schreibbar`. Der
  Befehl ändert dann keine Ebene, keinen Modus und keinen Eigentümer.
- Die Ablage gehört derselben Nutzerkennung wie der Halter unter Linux Schritt I (Halter-Vertrag 2.3). Der Halter beachtet nur
  Dateien, deren Name die Form eines Geheimnisses hat; Temp-Dateien mit einem Punkt am Anfang sieht er nie als Geheimnis.
- Die Datei `/var/lib/werkbank/<nutzer>/copilot.schluessel` des früheren Ziels liest, ändert und löscht der Befehl nie. Sie
  wird nicht mehr gelesen; `werkbank-pruefen` meldet sie (Paketvertrag, Prüfung `copilot`), `apt purge` löscht sie.

## 3. Ablauf

Der Befehl führt diese Schritte in dieser Reihenfolge aus und bricht beim ersten Fehler ab.

1. Aufruf prüfen (`aufruf`).
1a. Reste früherer Läufe räumen (Abschnitt 3a, `rest_nicht_loeschbar`). Das geschieht vor jedem weiteren Schritt, auch wenn danach `datei_da` folgt.
2. Ist die Datei da und fehlt `--neu`: `datei_da`. Ein Link an dieser Stelle zählt als Datei.
3. Ablage prüfen und fehlende Ebenen anlegen (Abschnitt 2, „Regeln für die Ablage“; `ziel_nicht_schreibbar`). alt:
   „Zielordner prüfen: ein Ordner, die eigene Kennung als Eigentümer, Schreibrecht des Eigentümers“.
4. `copilot` im PATH des Aufrufers suchen (`cli_fehlt`).
5. Wegwerf-Heim anlegen (`heim_nicht_anlegbar`): Ordner 0700 im Ordner des Halters `<heim>/.local/state/agent-workbench/halter`
   (die Ebene über `geheim`, Schritt 3 hat sie angelegt und geprüft) mit dem Namen `wb-anmelden-<pid>-<nanos>`, angelegt relativ
   zum ohne Verweis geöffneten Ordner, darin `heim/` und `heim/.copilot/` (beide 0700) und `heim/.copilot/settings.json` (0600)
   mit genau `{"storeTokenPlaintext":true}`. alt: unter `/var/tmp`. Grund: `/var/tmp` darf ein Agent als Projektwurzel einbinden
   und sah dort während des Logins und nach einem harten Abbruch `heim/.copilot/config.json` mit dem Token im Klartext. Den Ordner
   des Halters bindet der Einschluss für keinen Harness ein (`ANMELDE_ORDNER` in `rust/crates/einschluss/src/verbote.rs`).
   Verworfen: `$XDG_RUNTIME_DIR`, weil der Ort aus der Umgebung des Aufrufers käme und ein kleines tmpfs ist; das Heim kommt
   wie die Ablage allein aus `passwd`.
6. `copilot login --device-code` mit leerer Umgebung außer:
   - `HOME` = `heim/`, `COPILOT_HOME` = `heim/.copilot/`;
   - `NODE_USE_SYSTEM_CA` = `1`, fest gesetzt; ein Wert des Aufrufers gilt nie. Herkunft „Projektentscheid, 27.11.2026“: Die CLI
     1.0.88 nutzt für Login und Anfragen rustls über ihre native Laufzeit mit dem System-Truststore. Die Variable schadet nicht und
     hält, falls eine spätere CLI auf TLS von Node wechselt;
   - `PATH` des Aufrufers ohne jeden Ordner, der ein ausführbares `gh` enthält;
   - aus der Umgebung des Aufrufers nur `HTTPS_PROXY`, `HTTP_PROXY`, `ALL_PROXY`, `NO_PROXY` (je groß und klein),
     `SSL_CERT_FILE`, `SSL_CERT_DIR`, `NODE_EXTRA_CA_CERTS`, `TERM`, `LANG`, `LC_ALL`.
   Es gibt also keine D-Bus-Adresse, keinen Schlüsselbund, kein `gh` und kein Token der Umgebung (`COPILOT_GITHUB_TOKEN`,
   `GH_TOKEN`, `GITHUB_TOKEN`). stdin, stdout und stderr der CLI sind die des Befehls: Der Nutzer sieht Adresse und Code
   des Geräteflusses. Endet die CLI mit einem Exit ungleich 0 oder durch ein Signal: `login_abgebrochen`.
7. `heim/.copilot/config.json` lesen (höchstens 1 MiB). Fehlt sie, ist sie kein JSON (Lesart nach M1), hat sie kein Token oder
   mehr als ein Token im Feld: `kein_token`.
8. Form prüfen (Annahme M2, `form_falsch`): Präfix `gho_`, `ghu_` oder `github_pat_`, danach nur `[A-Za-z0-9_]`, im Ganzen 20 bis 255
   Zeichen, und nicht der feste Platzhalter von Vertrag 1 (`gho_` und 36 Zeichen `0`). Ein klassisches Token `ghp_` fällt hier durch.
9. Schlüsseldatei schreiben: Temp-Datei `.anmeldung.copilot.<pid>.tmp` im Zielordner mit `O_EXCL` und 0600, Inhalt Token und
   ein LF (Form einer Datei der Ablage nach dem Halter-Vertrag, Abschnitt 2.3), fsync. Dann ohne `--neu` ein Hardlink auf den
   Zielnamen (ist die Datei inzwischen da: `datei_da`), mit `--neu` ein rename; danach fsync des Zielordners. Die Temp-Datei wird
   in jedem Fall gelöscht. Eigentümer ist der aufrufende Nutzer. Kein Schritt davor und danach gibt das Token aus. alt: Temp-Datei
   `.copilot.schluessel.<pid>.tmp`, Form nach Vertrag 8 Abschnitt 5, kein fsync des Ordners genannt.
10. Wegwerf-Heim löschen.
11. Echtes Heim prüfen (Abschnitt 4). Nur wenn alles stimmt: stdout `Anmeldung gespeichert.`, Exit 0.

Das Wegwerf-Heim wird auf jedem Weg gelöscht: Erfolg, jeder Fehler, SIGINT, SIGTERM, SIGHUP und Panik. Bei SIGKILL oder
Stromausfall bleibt es liegen; der nächste Start räumt es (Abschnitt 3a).

## 3a. Reste früherer Läufe

Wird `werkbank-anmelden` hart beendet (SIGKILL, Stromausfall), bleibt das Wegwerf-Heim liegen und kann ein Token enthalten.
Der Befehl sucht deshalb beim Start (Schritt 1a) in der Wurzel der Wegwerf-Heime (dem Ordner des Halters, Schritt 5; alt:
`/var/tmp`; nicht flach durchsucht: nur die direkten Einträge) nach Resten und löscht sie vor dem Login. Ein Eintrag ist ein Rest, wenn alle Bedingungen gelten:

- Der Name hat genau die Form `wb-anmelden-<pid>-<nanos>`: `<pid>` und `<nanos>` sind nichtleere Ziffernfolgen, die Zahl `<pid>` ist größer als 0.
- Der Eintrag ist ein regulärer Ordner. Ein Verweis (auch auf einen Ordner) ist nie ein Rest, wird nie verfolgt und nie gelöscht.
- Der Eigentümer des Ordners ist die eigene Nutzerkennung. Ordner anderer Nutzer bleiben.
- Der Prozess `<pid>` lebt nicht mehr (`kill(pid, 0)` meldet ESRCH) oder gehört dem Nutzer nicht (EPERM). Die eigene pid des Befehls zählt als nicht lebend:
  ein Ordner mit ihr ist beim Start schon alt. Bei einer unklaren Antwort gilt der Prozess als lebend, der Ordner bleibt.

Lebt der Prozess, bleibt der Ordner: Er gehört einem laufenden Lauf (OPEN 6 nennt die Grenze).

Temp-Dateien (Nachtrag 21.11.2026) sind ebenfalls Reste: im Zielordner `.anmeldung.copilot.<pid>.tmp` (beide Wege; sie kann
das Token tragen; alt: `.copilot.schluessel.<pid>.tmp`; Temp-Dateien mit dem alten Namen unter `/var/lib/werkbank/<nutzer>` sucht
der Befehl nicht mehr) und mit `--uebernehmen` im Ordner der CLI `.config.json.wb-anmelden-<pid>.tmp`. Es gelten dieselben
Bedingungen: genau diese Namensform mit einer Ziffernfolge größer 0 als `<pid>`, eine reguläre Datei (ein Verweis ist nie ein
Rest), Eigentümer der Nutzer, Prozess tot. Der Ordner wird ohne Verweis geöffnet; Ansehen und Löschen geschehen relativ zu
ihm (`fstatat` ohne Verweis, `unlinkat`). Fehlt er oder ist er nicht lesbar, gibt es dort keine Reste. Die Suche nach Resten legt
keine Ebene der Ablage an. Sie zählen in dieselbe
Zahl `<n>` des Hinweises. Gelöscht wird nur über Deskriptoren: Die Wurzel wird einmal ohne Verweis geöffnet, jede Ebene des
Rests relativ zur Ebene darüber mit `O_NOFOLLOW`, jeder Eintrag mit `fstatat` ohne Verweis angesehen und mit `unlinkat` relativ zu
seinem Ordner entfernt; ein Verweis im Baum wird als Verweis entfernt, sein Ziel bleibt. Dasselbe gilt für das Löschen des eigenen
Wegwerf-Heims (Schritt 10). alt: „mit dem Löschen eines Verzeichnisbaums, das nie einem Verweis im Baum folgt“. Fehlt die Wurzel oder ist sie nicht lesbar, gibt es keine Reste (kein Fehler;
das Anlegen des Heims meldet dann `heim_nicht_anlegbar`).

Wurde mindestens ein Rest gelöscht, schreibt der Befehl vor dem Login genau eine Zeile auf stderr:
`Hinweis: Reste frueherer Anmeldungen wurden geloescht: <n>` und LF, mit der Zahl `<n>` der gelöschten Reste. Die Zeile nennt nie einen
Pfad, einen Namen oder einen Inhalt. Wurde nichts gelöscht, gibt es keine Zeile. Scheitert das Löschen eines Rests, endet der Befehl mit
`anmelden.rest_nicht_loeschbar` (Exit 18); es gibt dann keinen Hinweis, keinen Login und keine Schlüsseldatei (fail closed). Der Befehl
bricht beim ersten Rest ab, der nicht gelöscht werden kann.

## 3b. Übernahme einer bestehenden Anmeldung (`--uebernehmen`)

Nachtrag vom 21.11.2026. Bedingungen (alle Pflicht):

1. Der Befehl liest weiter kein stdin und kein Argument mit einem Geheimnis. Die Quelle ist nur die `config.json` der CLI
   des aufrufenden Nutzers im Ordner `COPILOT_HOME` (sonst `~/.copilot`), derselbe Ordner wie in Abschnitt 4. Die Datei ist
   regulär, gehört dem Nutzer, ist kein Verweis und hat genau einen Namen. Sie wird über einen Deskriptor geöffnet
   (`O_NOFOLLOW`, relativ zum geöffneten Ordner); der Ordner wird ebenfalls ohne Verweis geöffnet (`O_DIRECTORY`,
   `O_NOFOLLOW` am letzten Teil). Sie ist höchstens 1 MiB groß. Die Auslese folgt M1 (genau ein Token im Feld `authTokens`, gemessene Form), die
   Form Schritt 8 (M2).
2. Die Schlüsseldatei entsteht mit 0600 und atomar wie in Schritt 9: ohne `--neu` als Hardlink (ist die Datei da:
   `datei_da`), mit `--neu` als rename über die alte Datei. Der rename ist ein Tausch (`RENAME_EXCHANGE` unter Linux,
   `RENAME_SWAP` unter macOS), damit die alte Datei bei einem späteren Fehler zurückkommt.
3. Das Token wird nie ausgegeben, nie protokolliert und nie in eine Fehlermeldung gesetzt, auch nicht in Panik- oder
   Debug-Ausgaben. Der Typ des Tokens hat weder `Debug` noch `Display`.
4. Nach Erfolg steht das Token nicht mehr in `config.json`. Die übrigen Bytes der Datei bleiben unverändert: Entfernt werden
   genau Schlüssel, Doppelpunkt und Wert des einen Blatts (des Tokentexts) und ein angrenzendes Komma mit dem Leerraum dazwischen
   (beim einzigen Blatt bleibt sein Elternobjekt als leeres Objekt; leere Elternobjekte bleiben). Die führenden Kommentarzeilen
   und die Reihenfolge aller Schlüssel bleiben Byte für Byte erhalten. Die Datei wird atomar neu geschrieben, mit gleichem Eigentümer,
   gleicher Gruppe und gleichem Modus. Bei jedem Fehler bleibt alles wie vorher (alles oder nichts); für einen Abbruch
   dazwischen gilt der Wiederanlauf unten.
5. Reste wie beim Gerätefluss (Abschnitt 3a, Exit 18): Auch die Temp-Dateien dieses Wegs werden beim nächsten Start geräumt.
6. Fälle und Mutanten stehen in `faelle-uebernehmen/` und im Einschluss (Abschnitt 7).

Ablauf. Der Befehl führt diese Schritte in dieser Reihenfolge aus und bricht beim ersten Fehler ab. Alle Dateien werden
relativ zu einem geöffneten Ordner angelegt, verknüpft, umbenannt und gelöscht (`openat`, `linkat`, `renameat`, `unlinkat`),
nie über einen zusammengesetzten Pfad. Jeder Name besteht aus einem Teil ohne `/` und ist nicht `.` oder `..`.

1. Aufruf prüfen (`aufruf`).
1a. Reste räumen (Abschnitt 3a): Wegwerf-Heime, Temp-Dateien des Schlüssels im Zielordner und Temp-Dateien von
   `config.json` im Ordner der CLI (`rest_nicht_loeschbar`).
2. Ordner der CLI öffnen (ohne Verweis). Fehlt er: `quelle_ohne_token`. Ist er ein Verweis, gehört er nicht dem Nutzer
   oder ist er für Gruppe oder andere schreibbar: `quelle_unsicher`.
3. `config.json` relativ dazu öffnen (`O_NOFOLLOW`, `O_NONBLOCK`) und lesen. Fehlt sie: `quelle_ohne_token`. Ist sie ein
   Verweis, keine reguläre Datei, nicht die des Nutzers, hat sie mehr als einen Namen oder mehr als 1 MiB: `quelle_unsicher`.
4. Auslese nach M1. Kein JSON (nach den führenden Kommentarzeilen), kein oder mehr als ein Token, das Feld nicht genau einmal
   oben, oder bliebe nach dem Entfernen des Blatts eine Anmeldung nach Abschnitt 4 im Text (etwa ein weiterer tokenartiger Text):
   `quelle_ohne_token`.
5. Form nach Schritt 8 (`form_falsch`).
6. Ablage öffnen, prüfen und fehlende Ebenen anlegen wie Schritt 3 (`ziel_nicht_schreibbar`). Dann die Schlüsseldatei ansehen
   (ohne Verweis zu folgen): Fehlt sie, entsteht sie neu. Enthält sie genau dieses Token und LF (reguläre Datei des Nutzers,
   ein Name, 0600), ist es ein Wiederanlauf: Schritt 8 entfällt. Sonst endet der Befehl ohne `--neu` mit `datei_da`.
   Bis hier ist nichts geschrieben außer fehlenden Ebenen der Ablage. Ein Signal (SIGINT, SIGTERM, SIGHUP) bis zu diesem Punkt endet mit `signal`.
7. Neue `config.json` als Temp-Datei `.config.json.wb-anmelden-<pid>.tmp` im Ordner der CLI (`O_EXCL`, Modus und Gruppe der
   alten Datei), fsync. Scheitert das: `quelle_nicht_schreibbar`.
8. Schlüsseldatei: Temp-Datei `.anmeldung.copilot.<pid>.tmp` im Zielordner (`O_EXCL`, 0600, Token und LF), fsync. Dann
   `linkat` auf den Zielnamen (ersetzt nie). Ist der Name da: ohne `--neu` `datei_da`, mit `--neu` Tausch mit der alten Datei.
   Nach dem Hardlink wird der Temp-Name gelöscht, nach dem Tausch hält er die alte Datei bis Schritt 10. fsync des
   Zielordners. Scheitert ein Teil: `ziel_nicht_schreibbar`, die Temp-Dateien werden gelöscht.
9. `config.json` ersetzen: Nur wenn die Datei noch dieselbe ist wie beim Lesen (Gerät, Inode, Größe, Änderungszeit), wird
   die Temp-Datei per `renameat` an ihren Platz gesetzt, dann fsync des Ordners. Scheitert das oder hat sich die Datei
   geändert: Schritt 8 wird zurückgenommen (der neue Name gelöscht, sofern er noch dieselbe Inode ist; ein Tausch wird
   zurückgetauscht), die Temp-Dateien werden gelöscht, `quelle_nicht_schreibbar`.
10. Nach einem Tausch den Temp-Namen mit der alten Schlüsseldatei löschen, fsync des Zielordners.
11. Echtes Heim prüfen (Abschnitt 4). Nur wenn alles stimmt: stdout `Anmeldung gespeichert.`, Exit 0. War es ein
    Wiederanlauf, steht vorher auf stderr genau die Zeile `Hinweis: Eine unterbrochene Uebernahme wurde abgeschlossen.`

Ab Schritt 7 schließt der Befehl die Schritte bei einem Signal ab (sie dauern Millisekunden) und endet mit ihrem Ergebnis.

Wiederanlauf (Entscheidung). Zwei Dateien in zwei Ordnern lassen sich nicht in einem Schritt tauschen. Die Reihenfolge ist
deshalb: erst die Schlüsseldatei, dann `config.json`. So liegt das Token nach jedem Abbruch an mindestens einer dauerhaften
Stelle, nie an keiner. Was der nächste Aufruf mit `--uebernehmen` vorfindet:

- Abbruch vor dem Hardlink oder Tausch (Schritt 7 bis 8): `config.json` ist unverändert, die Schlüsseldatei fehlt oder ist die
  alte. Liegen Temp-Dateien da, räumt Schritt 1a sie (die des Schlüssels kann das Token tragen). Der Aufruf läuft dann wie neu.
- Abbruch nach dem Hardlink oder Tausch und vor dem Ersetzen von `config.json` (Schritt 8 bis 9): Das Token liegt in der
  Schlüsseldatei und noch in `config.json`. Der nächste Aufruf räumt die Temp-Dateien (nach einem Tausch die alte
  Schlüsseldatei) und findet in Schritt 6 eine Schlüsseldatei mit genau diesem Token. Er führt den Lauf vorwärts zu Ende:
  Er schreibt nur `config.json` neu (Schritt 7 und 9) und lässt die Schlüsseldatei unberührt, auch ohne `--neu`.
- Abbruch nach dem Ersetzen von `config.json` (Schritt 9 bis 11): Die Übernahme ist fertig. Ein neuer Aufruf räumt die
  Temp-Datei der alten Schlüsseldatei und endet mit `quelle_ohne_token`, weil das Token nur noch in der Schlüsseldatei liegt.

Begründung für vorwärts statt zurück: Die Schlüsseldatei ist in diesem Zustand vollständig und synchronisiert, und ihr
Inhalt gleicht dem Token in `config.json` Byte für Byte. Das ist die einzige Marke; ein Protokoll des Laufs gibt es nicht,
weil es selbst eine weitere Datei wäre. Vorwärts entfernt nur die doppelte Kopie aus `config.json` und erreicht das Ziel.
Zurück müsste die Schlüsseldatei löschen und wüsste nicht sicher, ob sie von diesem Lauf stammt. Das Token liegt also nur im
Fenster zwischen Schritt 8 und 9 doppelt (Millisekunden) oder nach einem harten Abbruch in diesem Fenster bis zum nächsten
Aufruf. Ein erneuter Aufruf von `werkbank-anmelden copilot --uebernehmen` schließt ihn ab (OPEN 7).

## 3c. Schutz vor einem Kernabbild

Nachtrag vom 21.11.2026, neu gefasst am 22.11.2026 (Vertragsbefunde B02, B03). Der Befehl hält das Token und den Text von
`config.json` im Speicher, das Kind `copilot login` hält das Token. Ein Kernabbild (etwa nach SIGQUIT oder SIGSEGV) legte es
außerhalb der Schlüsseldatei ab. Die Regel steht im Crate `rust/crates/kernabbild` („Kernabbild-Grenze 1/1“); dieser Abschnitt
legt nur fest, wie der Befehl sie anwendet. Sie gilt für beide Wege (Gerätefluss und `--uebernehmen`).

- **Elternprozess.** Als erste Handlung, vor dem Prüfen des Aufrufs und bevor er etwas liest, ruft der Befehl
  `kernabbild::abschirmen`: unter Linux `PR_SET_DUMPABLE` 0, auf jedem System `RLIMIT_CORE` weich 1 und hart 1. Ist die
  geerbte harte Grenze schon 0, entscheidet das Crate nach `core_pattern`: Ein Muster mit `|` am Anfang oder ein nicht lesbares
  Muster bricht ab; ein Dateimuster oder kein Muster (macOS) läuft weiter mit der Zeile `Hinweis: <Text des Crates>` auf stderr,
  und die Grenze bleibt 0/0. Jeder Abbruch endet mit `anmelden.abschirmung` (Exit 5) und tut nichts weiter (fail closed).
  Unter macOS gibt es `PR_SET_DUMPABLE` nicht; dort gilt nur die Grenze.
- **Kind `copilot login` bis zum `exec`.** Das Kind entsteht durch fork (bzw. `clone` mit `CLONE_VM` in `posix_spawn`) aus dem
  abgeschirmten Elternprozess. Es erbt `PR_SET_DUMPABLE` 0 (Kennzeichen des Adressraums) und die Grenze 1/1 bis zum `exec`.
  Unmittelbar vor dem Start prüft der Befehl diesen Stand erneut (`schutz::vor_dem_kind`): nicht abzugsfähig und Grenze 1/1, oder
  0/0 mit einer Entscheidung des Crates ohne Abbruch. Jeder andere Stand endet mit `anmelden.abschirmung` (Exit 5); die CLI startet
  nicht, das Wegwerf-Heim wird gelöscht.
- **Kind nach dem `exec`.** `execve` setzt `PR_SET_DUMPABLE` für ein Programm ohne Rechtewechsel wieder auf 1; `RLIMIT_CORE` bleibt
  erhalten. Beleg am Kernel-Quelltext v7.0: `fs/exec.c`, `begin_new_exec` ruft `set_dumpable(current->mm, SUID_DUMP_USER)`, wenn
  effektive und reale Kennungen gleich sind und die Datei lesbar ist; dieselbe Funktion setzt nur `RLIMIT_STACK` neu. Gemessen
  (Test `the_device_flow_runs_undumpable_and_the_cli_inherits_rlimit_core_1`, Linux): Die Einträge unter `/proc/<pid>` der Attrappe
  gehören dem Nutzer, und ihr `/proc/self/limits` zeigt 1 und 1. Für das fremde Programm nach dem `exec` hält also allein die Grenze
  1/1.
- **Warum die Grenze 1 genügt (Quelltext).** `fs/coredump.c` v7.0, `coredump_pipe`: Bei einem Muster mit Pipe bricht der Kernel ab,
  wenn die weiche Grenze genau 1 ist (`RLIMIT_CORE is set to 1, aborting core`). Bei einem Dateimuster bricht er ab, wenn die Grenze kleiner
  als `min_coredump` ist (ELF: eine Seite). `coredump_skip` überspringt jeden Prozess mit `PR_SET_DUMPABLE` 0 vor beiden Wegen,
  unabhängig von `fs.suid_dumpable`; der Wert 2 von `fs.suid_dumpable` gilt nur für Prozesse, deren `exec` die Kennung gewechselt hat.
- **Gemessen in einer Wegwerf-VM (22.11.2026).** Ubuntu 26.04.1, Kernel 7.0.0-43-generic, apport 2.34.1 aktiv,
  `core_pattern` mit Pipe an apport, `fs.suid_dumpable` 2. Eine Attrappe der CLI (Python, eine feste Marke im Speicher, keine echte
  CLI und kein Token) stirbt an SIGSEGV. Ergebnis je Fall:
  - Ein ungeschützter Prozess (Grenzen der Shell, weich 0) und einer mit 0/0: apport wird aufgerufen (`called for global pid …,
    core limit 0`); ein eigener Pipe-Empfänger bekommt ein Abbild von 6,8 MB mit der Marke. Das ist die Positivkontrolle und
    zugleich die Gegenprobe zur bisherigen Grenze 0/0.
  - Kind des Befehls bis 21.11.2026 (Grenze 0/0): apport und der eigene Empfänger werden aufgerufen, das Abbild trägt die Marke.
  - Kind dieses Befehls (1/1): Weder apport noch der Empfänger wird aufgerufen; der Kernel meldet `coredump: <pid>(copilot):
    RLIMIT_CORE is set to 1, aborting core`. Bei einem Dateimuster entsteht keine Datei (ein ungeschützter Prozess mit
    unbegrenzter Grenze legt dort eine Datei mit der Marke ab).
  - Geerbte harte Grenze 0 mit Pipe-Muster: Exit 5 mit `kernabbild.muster_pipe`, die CLI startet nicht.
  - Der Befehl selbst (alter und neuer Bau): Das Kind schickt ihm SIGABRT. Er endet mit 134, weder apport noch der Empfänger wird
    aufgerufen. Positivkontrolle mit demselben Signal: Eine abzugsfähige Attrappe mit 0/0 erreicht apport (`signal 6`) und den
    Empfänger (Abbild mit der Marke). SIGSEGV per `kill` taugt dafür nicht: Die Laufzeit von Rust fängt es ab, der Befehl lief weiter.
- **Grenze des Schutzes (Entscheid vom 22.11.2026).** Das Kind startet mit der Grenze 1/1. Eine weitergehende
  Härtung des Kindes ist geplant und Pflicht vor Schritt II.
- **Prüfung am laufenden Programm.** Ob die echte Copilot CLI ihre Grenze ändert, prüft das Projekt in Teil B am laufenden Kind:
  `/proc/<pid>/limits`, Zeile `Max core file size`, erwartet weich 1 und hart 1. Dieser Vertrag startet die echte CLI nie.

## 3d. Windows (Nachtrag Windows, 01.12.2026)

Herkunft: Entscheid des Orchestrators, 01.12.2026, W2 (Übergabe nach Option b als Übergang), W5 (CA) und W7 (Speicherabbild, Ergebnis
E5); Halter-Vertrag, Abschnitte 2.2, 2.2a und 4 (`anmeldung.uebergeben`). Der Bau gehört zum Plan „Halter unter Windows“, Schritt H-W5.
Was hier nicht „gemessen“ trägt, ist festgelegt oder hergeleitet.

**Warum anders.** Unter Windows gehört die Ablage des Halters dem Dienstkonto `NT SERVICE\wb-halter`; die Person darf dort nicht
schreiben (Halter-Vertrag, Abschnitt 2.2). `schluessel.setzen` bleibt gesperrt, bis die Form des Menschen-Nachweises steht (Halter-Vertrag,
OPEN 1). Darum übergibt der Befehl das Token über die neue Op `anmeldung.uebergeben`: nur Rolle `oberflaeche`, nur `anmeldung.*` des
eigenen Kontos, nur schreiben, nie zurücklesen, mit Kettenzeile beim Halter. alt: Unter Windows nannte dieser Vertrag keinen Weg.

**Ablauf unter Windows** (Abweichungen von Abschnitt 3; die übrigen Schritte gelten sinngemäß):

| Schritt | Linux (Abschnitt 3) | Windows |
|---|---|---|
| 0 Abschirmung | `kernabbild::abschirmen` (Abschnitt 3c) | Nach dem ersten Schritt jedes Programms unter Windows (`dllsuche::haerten`) und vor dem Prüfen des Aufrufs ruft der Befehl `winsys::kernabbild_abschirmen`: erst `WerAddExcludedApplication(werkbank-anmelden.exe, FALSE)`, dann muss unter `HKLM\SOFTWARE\Microsoft\Windows\Windows Error Reporting\LocalDumps\werkbank-anmelden.exe` der Wert `DumpCount` (`REG_DWORD`) 0 sein; sonst Exit 5 `anmelden.abschirmung` und eine zweite Zeile `werkbank-anmelden: <Grund>: <Erklärung>` mit dem festen Grund des Crates (`kernabbild.wer_ausschluss`, `kernabbild.localdumps_fehlt`, `kernabbild.localdumps_typ` oder `kernabbild.localdumps_wert`). Grund: Jedes Programm mit Geheimnis prüft das beim Start (W7, E5); der Befehl hält das Token zwischen Schritt 7 und der Übergabe im Speicher. alt: nur `DumpCount`, ohne zweite Zeile. |
| 1 Aufruf | Abschnitt 2 | dieselben Formen; `--uebernehmen` endet unter Windows mit `anmelden.aufruf` (Exit 64), weil Abschnitt 3b nur für Linux gilt (OPEN 12 d) |
| 1a Reste | Abschnitt 3a | in der Wurzel der Wegwerf-Heime (Schritt 5) jeder direkte Eintrag mit der Namensform von Abschnitt 3a, dessen Prozess nicht lebt (`winsys::prozess_lebt`: beendet, keine solche pid oder ein Prozess, den die Person nicht öffnen darf; eine unklare Antwort gilt als lebend; die eigene pid gilt als nicht lebend), und der ein eigener Ordner ist (`winsys::eigen_oeffnen`: kein Analysepunkt, Besitzer die Person, geschützte Liste). Gelöscht wird nur über Griffe (`winsys::eigen_loeschen`, Schritt 10). Ein anderer Eintrag bleibt. Scheitert das Löschen: `anmelden.rest_nicht_loeschbar`. Die Suche legt keinen Ordner an; fehlt die Wurzel oder ist sie kein eigener Ordner, gibt es keine Reste. |
| 2 Datei schon da | `anmeldung.copilot` liegt in der Ablage | `schluessel.vorhanden` mit `name` `anmeldung.copilot` beim Halter (Rolle `oberflaeche`, eigenes Konto); `true` ohne `--neu` ist `anmelden.datei_da`. Die Zeile ist genau `{"fassung":1,"id":1,"name":"anmeldung.copilot","op":"schluessel.vorhanden"}` und LF. Erfolg ist nur eine Antwort mit genau `art` `antwort`, `fassung` 1, `id` 1, `ok` `true` und einem bool `vorhanden`; jede andere ist `anmelden.halter_abgelehnt`. |
| 3 Ablage prüfen | Ebenen der Ablage prüfen und anlegen | entfällt; statt dessen prüft `peerkanal::verbinden` die Gegenseite: Besitzer der Instanz von `\\.\pipe\wb-halter` gleich der SID von `NT SERVICE\wb-halter` (`peerkanal::Sid::dienst`, Halter-Vertrag, Abschnitt 2.2), vor dem ersten Byte, mit 5 s für das Verbinden und den Gruß `pk1`. Jede Anfrage hat eine eigene Verbindung; die Antwortzeile hat höchstens 4096 Byte und 30 s Frist. Scheitert das Verbinden, auch mit Zugriff verweigert (die Liste der Pipe lässt nur Konten aus `konten` zu): `anmelden.halter_fehlt`; weist der Halter den Gruß ab (`pk.abgewiesen`): `anmelden.halter_abgelehnt`. Grund: Die Person erfährt aus einem abgewiesenen Verbinden nicht, ob eine fremde Pipe oder der Halter sie abweist (Entscheid des Orchestrators, 01.12.2026, gemessen in der VM: ein Konto außerhalb von `konten` endet nach 42 ms mit 22). Die Prüfung `halter.peer` im Halter bleibt als zweiter Riegel. alt: „Scheitert das Verbinden: `anmelden.halter_fehlt`; weist der Halter den Gruß ab (`pk.abgewiesen`, etwa eine SID außerhalb von `konten`): `anmelden.halter_abgelehnt`.“ |
| 5 Wegwerf-Heim | Ordner im Ordner des Halters | `%LOCALAPPDATA%\agent-workbench\anmelden\wb-anmelden-<pid>-<nanos>`. `%LOCALAPPDATA%` nennt das System (`SHGetKnownFolderPath(FOLDERID_LocalAppData)`, `winsys::lokale_appdaten`), nie die Umgebung. `agent-workbench` darf nicht umgelenkt sein und entsteht, wenn er fehlt, mit `winsys::eigen_anlegen`. `anmelden` ist ein eigener Ordner mit geschützter Liste nur der Person (`winsys::eigen_oeffnen`) und entsteht ebenso. Der Ordner des Laufs, `heim`, `heim\.copilot` und `heim\.copilot\settings.json` (genau `{"storeTokenPlaintext":true}` und LF) entstehen mit `winsys::eigen_anlegen`: Besitzer die Person, geschützte Liste mit genau ihrem Eintrag. Der Griff des Laufordners teilt kein Löschen, solange der Lauf ihn hält. Die geschützte Liste hält vererbte Freigaben des Einschlusses fern (OPEN 12 e). alt: „der genaue Ort folgt mit dem Bau (Vorschlag: `%LOCALAPPDATA%\agent-workbench\anmelden\`)“. |
| 6 Login | Umgebung nach Abschnitt 3, Schritt 6 | leere Umgebung außer: die Variablen der Liste von Schritt 6, die der Aufrufer gesetzt hat; dann fest `HOME` und `USERPROFILE` auf `heim\`, `COPILOT_HOME` auf `heim\.copilot\`, `PATH` des Aufrufers ohne jeden Ordner mit einem `gh` (je Endung aus `PATHEXT`), `NODE_USE_SYSTEM_CA` `1`, dazu `SystemRoot` und `PATHEXT` aus der Umgebung des Aufrufers, wenn gesetzt. Arbeitsordner ist `heim\`. Die CLI sucht der Befehl in den Ordnern von `PATH` (Trenner `;`, Anführungszeichen entfernt) mit den Endungen von `PATHEXT` (fehlt es: `.COM;.EXE;.BAT;.CMD`); ein Name ohne Endung zählt nicht. `NODE_EXTRA_CA_CERTS` des Aufrufers geht weiter wie unter Linux; der Befehl setzt selbst keine CA (W5: der Zertifikatspeicher bleibt unverändert). alt: „`SystemRoot` und `PATHEXT` des Systems“. Die CLI startet angehalten in einem eigenen Job mit `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE` und ohne `BREAKAWAY_OK` (`winsys::im_job_starten`); erst im Job läuft ihr Faden weiter. Grund: Über `PATHEXT` findet der Befehl meist `copilot.cmd`; dann läuft `node` unter `cmd.exe`, und das Beenden eines Prozesses erreicht nur `cmd.exe`. Der Befehl schließt den Job, sobald die CLI endet oder er sie beendet, und vor dem Lesen von `config.json`; ein harter Abbruch des Befehls schließt ihn ebenso. Damit endet jeder Prozess, den die CLI gestartet hat, und kein Prozess hält das Token oder den Laufordner nach Schritt 6 (Herkunft: Entscheid des Orchestrators, 01.12.2026). alt: „die CLI startet als Kind ohne Job“. |
| 9 Schreiben | Temp-Datei, Hardlink oder rename in der Ablage | `anmeldung.uebergeben`, genau `{"fassung":1,"id":2,"name":"anmeldung.copilot","op":"anmeldung.uebergeben","wert_b64":"<Base64>"}` und LF; `wert_b64` ist das Token ohne LF in Base64 mit Auffüllung (RFC 4648). Nur `art` `antwort`, `fassung` 1, `id` 2, `ok` `true` ohne weiteres Feld ist Erfolg; jede andere Antwort und ein Abbruch der Verbindung sind `anmelden.halter_abgelehnt`. Mit `--neu` ersetzt der Halter einen vorhandenen Wert; ohne `--neu` hat Schritt 2 schon abgebrochen. Vor der Übergabe prüft der Befehl ein letztes Mal auf ein Konsolenereignis. |
| 10 Wegwerf-Heim löschen | Abschnitt 3a, über Deskriptoren | `winsys::eigen_loeschen`: der Laufordner wird ohne Folgen eines Analysepunkts geöffnet und als eigener Ordner geprüft, sein Pfad darf nicht umgelenkt sein. Die Einträge liest der Befehl am Griff (`FileFullDirectoryInfo`), öffnet jeden über seinen Namen im gehaltenen Ordner ohne Folgen eines Analysepunkts und löscht ihn am Griff (`FileDispositionInfoEx` mit POSIX-Semantik und ohne Rücksicht auf das Schreibschutz-Attribut, sonst `FileDispositionInfo`). Ein Ordner ohne Analysepunkt wird erst geleert und darf nicht umgelenkt sein; ein Analysepunkt geht als er selbst, sein Ziel bleibt. Das geschieht auf jedem Weg nach Schritt 5, auch bei einer Panik. Scheitert es, bleibt ein Rest für Schritt 1a des nächsten Laufs (wie unter Linux). |
| 11 Echtes Heim | `~/.copilot/config.json` | `config.json` in `COPILOT_HOME`, sonst `%USERPROFILE%\.copilot\`, mit der Lesart von Abschnitt 4. Fehlen beide Variablen, endet der Befehl vor Schritt 1a mit `anmelden.ziel_nicht_schreibbar` (wie unter Linux ohne `HOME`). Die Anmeldeinformationsverwaltung fragt der Befehl nicht (nicht gemessen, ob copilot sie nutzt); er schreibt darum den festen Hinweis von Abschnitt 4 über den nicht geprüften Schlüsselbund. |

**Stand des Baus (01.12.2026).** Gebaut: das Programm unter Windows. Die Reihenfolge der Schritte, die beiden Zeilen an den Halter und
ihre Antworten, die Umgebung des Kindes, die Suche über `PATH` und `PATHEXT`, die Namen der Reste und die Konsolenereignisse stehen rein
in `rust/crates/anmelden/src/halterweg.rs` (auf jedem System gebaut und geprüft); die Aufrufe des Systems stehen ohne `unsafe` in
`rust/crates/anmelden/src/sys/windows.rs` und nutzen `winsys` (Teil D: `lokale_appdaten`, `eigen_loeschen`, `prozess_lebt`,
`konsolenereignisse_fangen`, `konsolenereignis`) und `peerkanal`. Das Programm steht in der Positivliste des Windows-Pakets
(`bin/werkbank-anmelden.exe`). Nicht gelaufen ist es unter Windows: Der Kreuzbau übersetzt es, die Prüfung in der VM steht aus. Die Op
`anmeldung.uebergeben` des Halters ist nicht Teil dieses Baus (Halter-Vertrag, Abschnitt 4). alt: „Exit und Satz sind festgelegt, nicht
gebaut.“

**Eigene Codes unter Windows.** Sie gelten nur unter Windows und stehen darum nicht in der Tabelle von Abschnitt 5 (die Fälle des
Linux-Baus prüfen jene Tabelle vollständig).

| Code | Exit | Satz | Ursache |
|---|---|---|---|
| `anmelden.halter_fehlt` | 22 | `Der Halter ist nicht erreichbar.` | die Pipe des Halters fehlt, ist besetzt oder hat einen fremden Besitzer, oder das Konto steht nicht in `konten` (Zugriff verweigert beim Verbinden; Entscheid des Orchestrators, 01.12.2026; alt: ohne diesen Fall) |
| `anmelden.halter_abgelehnt` | 23 | `Der Halter hat die Anmeldung nicht angenommen.` | der Halter antwortet auf `schluessel.vorhanden` oder `anmeldung.uebergeben` mit einem Code oder weist den Gruß ab (alt: „mit einem Code (etwa `halter.peer`, wenn die SID nicht in `konten` steht)“; Entscheid des Orchestrators, 01.12.2026) |

Der Satz nennt den Code des Halters nicht; das Token steht nie in stdout, stderr oder einer Datei außerhalb des Wegwerf-Heims, das
Schritt 10 löscht. Signale: An die Stelle von SIGINT, SIGTERM und SIGHUP treten `CTRL_C_EVENT`, `CTRL_BREAK_EVENT` und
`CTRL_CLOSE_EVENT` (`winsys::konsolenereignisse_fangen`, vor Schritt 1a). Der Bau legt die Exitcodes nach dem Signal gleicher Bedeutung fest
und nutzt `anmelden.signal`: `CTRL_C_EVENT` wie SIGINT (130), `CTRL_BREAK_EVENT` wie SIGTERM (143), `CTRL_CLOSE_EVENT` wie SIGHUP (129). Das
erste Ereignis zählt. Bei einem Ereignis während des Logins wartet der Befehl bis zu 2 Sekunden auf die CLI (sie bekommt das Ereignis
selbst), beendet sie dann (`TerminateProcess`) und schließt ihren Job (Schritt 6), löscht das Wegwerf-Heim und übergibt nichts; ein Ereignis nach dem Login und vor Schritt 9
endet ebenso ohne Übergabe. Für `CTRL_CLOSE_EVENT` hält der Halter des Ereignisses das System bis zu 4,5 s auf, damit das Aufräumen fertig
wird. Lässt sich der Halter nicht setzen: `anmelden.heim_nicht_anlegbar` (wie unter Linux beim Registrieren der Signale). alt: „die
Exitcodes dafür legt der Bau fest“; alt: „beendet sie dann (`TerminateProcess`), löscht das Wegwerf-Heim“.

**Nicht gemessen** (Messweg: VM-Block ohne Konto bis zur Aufforderung, Übergabe mit Attrappen-Token; der Lauf mit Konto gehört zur
Abnahme, Plan H-W9): wo copilot 1.0.117 unter Windows das Token ablegt; ob `storeTokenPlaintext` dort wirkt; ob `--uebernehmen` unter
Windows aus `%USERPROFILE%\.copilot\config.json` übernehmen kann (Abschnitt 3b gilt bis dahin nur für Linux); ob copilot ohne `TEMP`,
`TMP`, `APPDATA` und `LOCALAPPDATA` anmeldet; ob ein `copilot.cmd` (Installation über npm) über `cmd.exe` mit der leeren Umgebung startet.
Scheitert der Login daran, endet der Befehl sichtbar mit `anmelden.login_abgebrochen`.

**Fälle.** Die Fälle der Seite des Halters (`anmeldung.uebergeben`: eigenes Konto, fremdes Konto, anderer Schlüsselname, Rolle
`bruecke` oder `hub`) stehen im Halter-Vertrag (`rust/spec/halter/faelle/`, Abschnitt 4; seit dem Server des Halters unter Windows
gebaut, alt: „`faelle-ausstehend/`“ im Ordner des Halter-Vertrags). Dieser Befehl hat unter Windows keine
Fälle in `faelle/`: Die Fälle dort starten das Programm unter Linux. Die Schritte unter Windows prüft
`rust/crates/anmelden/tests/halterweg.rs` mit einer Attrappe des Systems und des Halters auf jedem System: Reihenfolge, Abbruch bei jedem
Schritt, Löschen des Wegwerf-Heims nach Schritt 5 auf jedem Weg, keine Übergabe nach einem Fehler oder Ereignis, die beiden Zeilen Byte für
Byte, jede abweichende Antwort, die Grenze der Antwortzeile, Base64 nach den Vektoren von RFC 4648, die Umgebung des Kindes, die Suche über
`PATH` und `PATHEXT`, die Namen der Reste und die Exitcodes der Ereignisse. Die reinen Teile von `winsys` Teil D (Auslese der Einträge am
Griff, Abstieg nur in Ordner ohne Analysepunkt, Urteil über einen lebenden Prozess) prüft `rust/crates/winsys/src/aufraeumen.rs`. Die
Aufrufe des Systems prüft der VM-Block. alt: „Fälle dieses Befehls unter Windows kommen mit seinem Bau; dieser Stand erzeugt keine.“

## 4. Prüfung des echten Heims

Nach dem Ablegen prüft der Befehl, dass keine Anmeldung der CLI im echten Heim liegt. Er liest nichts davon in einen Text
der Ausgabe und zeigt nichts.

- `config.json` im Ordner `COPILOT_HOME` (sonst `~/.copilot`) des Aufrufers: Eine Anmeldung ist da, wenn das Feld `authTokens` (M1) in der Tiefe
  Objekt, Objekt, Text einen nichtleeren Text hat, oder irgendein Text im Dokument das Präfix eines Tokens trägt (länger als 19
  Zeichen), oder die Datei nach der Lesart von M1 kein JSON ist (fail closed; eine andere Form als die gemessene zählt so). Fehlt die Datei, gibt es dort nichts.
- Schlüsselbund (M3): `secret-tool lookup service copilot-cli` (Linux) oder `security find-generic-password -s copilot-cli`
  (macOS), je nachdem, was im PATH des Aufrufers steht. Ausgabe und Fehlerausgabe werden verworfen; allein der Exit zählt
  (0: Eintrag da), mit 10 Sekunden Frist (Fristablauf: nicht prüfbar). Findet ein Werkzeug einen Eintrag: Anmeldung da.
- Steht keines der beiden Werkzeuge im PATH oder antwortet keines: Der Befehl endet mit Exit 0 und schreibt auf stderr den
  festen Hinweis `Hinweis: Der Schluesselbund wurde nicht geprueft, weil secret-tool und security fehlen.`

Ist eine Anmeldung da, endet der Befehl mit `anmelden.echte_anmeldung`. Die Schlüsseldatei ist dann schon geschrieben und bleibt;
der Hinweis sagt, dass die Anmeldung im echten Heim weg muss. Es gibt kein stilles Weiter und keinen Exit 0.

## 5. Codes, Exitcodes und feste Sätze

Jeder Fehler schreibt genau eine Zeile auf stderr: `werkbank-anmelden: <code>: <Satz>` und LF. Der Satz enthält nie einen
Pfad, einen Namen oder einen Teil eines Tokens. Ausnahme: Bricht `kernabbild::abschirmen` ab, folgt auf die Zeile von
`anmelden.abschirmung` eine zweite Zeile `werkbank-anmelden: <Grund>: <Abhilfe>` mit dem festen Grund und der Abhilfe des
Crates (etwa `kernabbild.muster_pipe`); beide ohne Pfad und ohne Wert. stdout bleibt bei einem Fehler, was die CLI geschrieben hat.

| # | Code | Exit | Satz | Ursache |
|---|---|---|---|---|
| 1 | `anmelden.aufruf` | 64 | `Aufruf: werkbank-anmelden copilot [--uebernehmen] [--neu] | gateway [--neu]` | Aufruf nicht in einer Form aus Abschnitt 2 |
| 2 | `anmelden.cli_fehlt` | 10 | `Die Copilot CLI wurde nicht gefunden.` | kein ausführbares `copilot` im PATH |
| 3 | `anmelden.login_abgebrochen` | 11 | `Die Anmeldung wurde nicht abgeschlossen.` | die CLI endet mit Exit ungleich 0 oder startet nicht |
| 4 | `anmelden.kein_token` | 12 | `Die Anmeldung hat kein Token geliefert.` | `config.json` fehlt, ist kein JSON oder hat nicht genau ein Token |
| 5 | `anmelden.form_falsch` | 13 | `Das Token hat nicht die erwartete Form.` | Form nach Schritt 8 verfehlt |
| 6 | `anmelden.ziel_nicht_schreibbar` | 14 | `Der Zielordner ist nicht schreibbar.` | Heim aus `passwd` fehlt; eine Ebene der Ablage ist ein Verweis, kein Ordner, nicht die eigene, für andere schreibbar, für eine andere als die private Gruppe schreibbar oder nicht anlegbar; `geheim` nicht 0700; Temp-Datei oder rename scheitert (alt: Ordner fehlt, nicht der eigene oder nicht schreibbar) |
| 7 | `anmelden.datei_da` | 15 | `Die Schluesseldatei ist schon da. Mit --neu wird sie ersetzt.` | Datei da ohne `--neu` |
| 8 | `anmelden.echte_anmeldung` | 16 | `Im Heim des Nutzers liegt eine Anmeldung der Copilot CLI. Sie muss weg, bevor eine Sitzung startet.` | Abschnitt 4 |
| 9 | `anmelden.heim_nicht_anlegbar` | 17 | `Das Wegwerf-Heim ist nicht anlegbar.` | Wurzel fehlt oder ist nicht beschreibbar |
| 10 | `anmelden.signal` | 128 + n | `Abgebrochen durch ein Signal.` | SIGINT (130), SIGTERM (143), SIGHUP (129) |
| 11 | `anmelden.rest_nicht_loeschbar` | 18 | `Ein Rest eines frueheren Laufs ist nicht loeschbar.` | Abschnitt 3a: ein Rest eines toten Laufs lässt sich nicht löschen |
| 12 | `anmelden.quelle_ohne_token` | 19 | `In der Konfiguration der Copilot CLI liegt nicht genau ein Token.` | Abschnitt 3b, Schritt 2 bis 4: Ordner oder `config.json` fehlt, kein JSON, nicht genau ein Token, sonst bliebe eine Anmeldung |
| 13 | `anmelden.quelle_unsicher` | 20 | `Die Konfiguration der Copilot CLI ist keine eigene regulaere Datei bis 1 MiB.` | Abschnitt 3b, Schritt 2 und 3: Verweis, nicht regulär, fremder Eigentümer, zweiter Name, geteilter Ordner, größer als 1 MiB |
| 14 | `anmelden.quelle_nicht_schreibbar` | 21 | `Die Konfiguration der Copilot CLI ist nicht neu schreibbar.` | Abschnitt 3b, Schritt 7 und 9: Temp-Datei oder rename scheitert, oder die Datei hat sich geändert; Schritt 8 ist zurückgenommen |
| 15 | `anmelden.abschirmung` | 5 | `Der Schutz vor einem Kernabbild ist nicht setzbar.` | Abschnitt 3c: `kernabbild::abschirmen` bricht ab, oder der Stand vor dem Kind ist nicht abgeschirmt; geprüft in der Bibliothek und mit geerbter harter Grenze 0, kein Fall |
| 16 | `anmelden.gateway_form` | 65 | `Schluessel des Gateways hat falsche Form` | `werkbank-anmelden gateway` (Nachtrag Gateway): der Wert auf stdin ist nicht genau eine Zeile von 1 bis 4096 Zeichen `\x21` bis `\x7e` (auch: leere Eingabe, mehr als 4097 Byte, Lesefehler); keine Datei |

Bei einem Signal beendet der Befehl die CLI (SIGTERM, nach 2 Sekunden SIGKILL), wartet auf sie, löscht das Wegwerf-Heim und
schreibt keine Schlüsseldatei. Das Signal gilt bis zum Beginn von Schritt 9. Kommt es später, schließt der Befehl Schritt 9 bis 11
ab (sie dauern Millisekunden) und endet mit dem Ergebnis dieser Schritte.

## 6. Annahmen

- **M1 (gemessen, CLI 1.0.88, 21.11.).** `config.json` der echten CLI nach einer Anmeldung in der angemeldeten VM (inhaltsfreie
  Diagnose): 509 Byte, keine BOM, LF, 23 Zeilen. Die Zeilen 1 und 2 sind ganze Kommentarzeilen, die mit `//` beginnen. Ab Zeile 3
  steht mehrzeiliges, eingerücktes JSON ohne Komma vor `}` oder `]`. Die oberste Ebene hat die Felder `appTipShown`, `authTokens`
  (Objekt), `firstLaunchAt`, `lastLoggedInUser` (Objekt), `loggedInUsers` (Liste) und `reasoningSummariesCleanupDone`; die Reihenfolge ist nicht gemessen.
  `copilot_tokens` fehlt. Genau ein Text hat ein Token-Präfix: unter `authTokens` in der Tiefe Objekt, Objekt, Text (Klasse `gho_`,
  40 Zeichen). Die Schlüsselnamen darunter werden nicht gelesen und nicht ausgegeben. Die Lesart ist genau diese: Nur führende
  ganze Zeilen mit `//` vor dem ersten `{` werden übersprungen; jedes andere Nicht-JSON (Kommentar in der Mitte, Blockkommentar, Komma
  vor `}`) ist `kein_token` bzw. `quelle_ohne_token`. Das Token ist der eine nicht leere Text in dieser Tiefe, und kein weiterer Text der
  Datei hat ein Token-Präfix. **Eine andere Form (etwa die frühere Annahme `copilot_tokens`) endet mit Exit 19 bzw. 12 und ändert
  nichts: das ist ein gewollter Halt, kein Fehler.** Gemessen ist außerdem, dass `config.json` mit Modus 0600 entsteht und dass die
  CLI ohne Schlüsselbund ihr Token dort ablegt. Die Prüfung des echten Heims (Abschnitt 4) liest dieselbe Lesart; ein Text, der nach diesen
  Regeln kein JSON ist, zählt als Anmeldung (fail closed).
- **M2 (nicht gemessen).** Die Form des Tokens nach Schritt 8. Gemessen sind die Arten `gho_`, `ghu_` und `github_pat_`; die Grenzen
  20 und 255 sind gesetzt, nicht gemessen.
- **M3 (nicht gemessen).** Der Schlüsselbund-Eintrag trägt das Attribut `service` mit dem Wert `copilot-cli` (Linux), bzw. den
  Dienstnamen `copilot-cli` (macOS).

## 7. Fälle

`faelle/<name>.json` beschreibt einen Lauf, `erwartet/<name>.json` die Antwort. `bau-faelle.py` erzeugt beide;
`pruefen.py` prüft Paarung, Felder und die Übereinstimmung mit Abschnitt 5. Die Tests (`rust/crates/anmelden/tests/faelle.rs`)
bauen die Attrappe der CLI, das Wegwerf-Heim und das Zielverzeichnis aus dem Fall und vergleichen stdout, stderr und Exit
byte für byte.

**Fälle des Nachtrags Halter.** Seit der Code des Crates `anmelden` in die Ablage des Halters schreibt, stehen die Fälle des Nachtrags in
`faelle/`, `erwartet/`, `faelle-uebernehmen/` und `erwartet-uebernehmen/`; die Ordner `*-ausstehend/` sind entfernt (alt: dort lagen sie, bis
der Code folgte).

Felder eines Falls: `beschreibung`; `args` (Argumente des Befehls); `attrappe` (`erfolg`: die gemessene Form der CLI 1.0.88, `abbruch`, `ohne-config`, `config-ohne-feld`,
`zwei-tokens`, `config-defekt`, `alte-form`: die frühere Annahme `copilot_tokens`, `haengt`, `fehlt`); `token` (`praefix`, `fuell`, `laenge`: Text = Präfix und das Füllzeichen, aufgefüllt auf
die Länge; kein Token steht als Text in einer Datei); `ziel` (`frei`, `datei-da`, `ordner-fehlt`, `schreibgeschuetzt`, und seit dem
Nachtrag Halter `heim-fehlt`, `ebene-verweis`, `ebene-geteilt`, `alte-datei`, seit dem Entscheid des Orchestrators vom 28.11.2026
`ebene-privat`, `ebene-privat-mitglied`, `ebene-privat-sss` und `ebene-privat-ohne-nss`; Bedeutung unter „Ziel der Fälle“);
`echtes_heim` (`leer`, `config-mit-token`, `config-defekt`); `bundtool` (`keins`, `leer`, `gefunden`); `wegwerf_wurzel` (`ok`, `fehlt`);
`signal` (`null`, `INT`, `TERM`, `HUP`); `reste` (`keine`, `tot`, `lebend`, `verweis`, `nicht-loeschbar`: Inhalt der Wurzel des Wegwerf-Heims vor dem Lauf,
je ein Ordner mit dem Namen nach Abschnitt 3a: `tot` mit der pid eines beendeten Prozesses, `lebend` mit der pid eines laufenden Prozesses des Nutzers, `verweis` ein
Verweis auf einen Ordner außerhalb mit einer Probedatei, `nicht-loeschbar` ein toter Rest mit einem Unterordner ohne Schreibrecht).

**Ziel der Fälle (Nachtrag Halter).** Der Test baut ein Heim mit eigenem Eintrag für `passwd` (untergeschobene Lesart des
Heims, wie die untergeschobene Nutzerkennung in Abschnitt 8) und darin die Ablage. `frei`: alle Ebenen da, `geheim` 0700, keine
Schlüsseldatei. `datei-da`: dazu `anmeldung.copilot` mit einem anderen Inhalt. `ordner-fehlt`: keine Ebene ab `.local` ist da; der
Befehl legt alle an (alt: der Zielordner fehlt, Ergebnis `ziel_nicht_schreibbar`). `schreibgeschuetzt`: `geheim` hat den Modus 0500.
`heim-fehlt`: der Eintrag in `passwd` nennt ein Heim, das es nicht gibt. `ebene-verweis`: `.local/state` ist ein Verweis auf einen
Ordner des Nutzers außerhalb. `ebene-geteilt`: `agent-workbench` hat den Modus 0770. Die Datei `group` des Tests (Naht `WB_ANMELDEN_GROUP`) fehlt außer bei
`ebene-privat` und `ebene-privat-mitglied`; dann gilt kein Gruppenschreibrecht. `ebene-privat`: das Heim, `.local`, `.local/state`, `agent-workbench` und `halter` haben
0775, `group` des Tests nennt die Gruppe des Testordners ohne Mitglied, sie ist die Hauptgruppe des Eintrags in `passwd`;
Ergebnis wie `frei`. `ebene-privat-mitglied`: ebenso, aber `group` nennt das Mitglied `andere`; Ergebnis `ziel_nicht_schreibbar`.
`ebene-privat-sss`: ebenso mit privater Gruppe, aber `nsswitch.conf` des Tests (Naht `WB_ANMELDEN_NSSWITCH`, sonst
`passwd: files systemd` und `group: files systemd`) nennt `sss`; `ebene-privat-ohne-nss`: die Datei fehlt; beide
`ziel_nicht_schreibbar`. Bei `ebene-geteilt`, `ebene-privat-mitglied`, `ebene-privat-sss` und `ebene-privat-ohne-nss` steht vor dem Code
der Hinweis mit der Abhilfe; in `erwartet/` steht das Heim des Aufbaus dort als `<heim>`, der Test ersetzt es vor dem Vergleich. `alte-datei`: wie `frei`, dazu die Datei des
früheren Ziels `/var/lib/werkbank/<nutzer>/copilot.schluessel` (im Test unter dem Testordner); sie ist danach byte-gleich da.
Nach jedem Fall mit `ziel_nicht_schreibbar` ist keine Ebene neu, kein Modus geändert und das Ziel eines Verweises unverändert.

Fälle der Übernahme (Abschnitt 3b) stehen getrennt in `faelle-uebernehmen/` und `erwartet-uebernehmen/`; die Tests liegen in
`rust/crates/anmelden/tests/uebernehmen.rs`. Felder eines Falls: `beschreibung`; `args`; `quelle` (`erfolg`, `erfolg-letzter`,
`erfolg-allein`: das Blatt in der Mitte, am Ende oder allein, in einer Datei mit weiteren Feldern; `erfolg` hat die gemessene Form
mit zwei Kommentarzeilen; `ohne-config`, `kein-json`, `ohne-feld`, `zwei-tokens`, `weitere-anmeldung`, `token-ausserhalb`,
`token-andere-tiefe`, `kommentar-mitte`, `blockkommentar`, `komma-vor-klammer`, `alte-form`, `verweis`, `hardlink`, `zu-gross`, `fifo`, `ordner`); `quellordner`
(`ok`, `fehlt`, `verweis`, `gruppe-schreibbar`); `token`; `ziel` (`frei`, `datei-da`, `datei-gleich`: die Datei hat schon dieses
Token, `ordner-fehlt`, `schreibgeschuetzt`, `heim-fehlt`, `ebene-verweis`; Bedeutung wie oben unter „Ziel der Fälle“); `bundtool`; `reste` (`keine`, `schluessel-temp`, `config-temp`, `beide`, `lebend`,
`verweis`); `probe` (`null` oder `config-stoeren`: das Ersetzen von `config.json` scheitert). Felder der Antwort: `exit`, `code`,
`stdout`, `stderr`, `ziel_datei` (`token`, `alt`, `keine`), `config` (`ohne-token`: genau der Eintrag fehlt, alles andere ist
byte-gleich; `unveraendert`), `reste_geloescht`, `reste_uebrig` (Temp-Dateien in beiden Ordnern nach dem Lauf).

Die Probe der Tests heißt `WB_ANMELDEN_PROBE` und gilt nur mit `WB_TESTUMGEBUNG=1`: `toeten:<punkt>` beendet den Befehl mit
SIGKILL an einem Punkt zwischen den Schritten (`vor-schreiben`, `config-temp`, `schluessel-temp`, `schluessel`,
`temp-geloescht`, `config`), `warten:<punkt>` wartet dort auf ein Signal (mit der Marke `WB_ANMELDEN_PROBE_MARKE`),
`config-stoeren` lässt Schritt 9 scheitern, `grenze-weich-0` senkt nach der Abschirmung die weiche Grenze für Kernabbilder auf 0
(harte 1), damit die Prüfung vor dem Kind (Abschnitt 3c) abbricht. Ohne `WB_TESTUMGEBUNG=1` gibt es keine Probe.

Felder der Antwort: `exit`; `code` (oder `null`); `stdout`; `stderr`; `ziel_datei` (`neu`, `ersetzt`, `unveraendert`, `nicht-angelegt`);
`login_gestartet`; `reste_geloescht` (Zahl der gelöschten Reste, gleich der Zahl im Hinweis); `reste_uebrig` (Zahl der Einträge in der Wurzel des Wegwerf-Heims nach dem Lauf).
Das Wegwerf-Heim des Laufs selbst liegt nach jedem Fall nicht mehr dort; bei `verweis` ist das Ziel des Verweises unverändert.

Bei jedem gestarteten Login prüfen die Tests, dass die CLI genau `NODE_USE_SYSTEM_CA=1` sieht, obwohl der Aufrufer `NODE_USE_SYSTEM_CA=0`
setzt.

Die Attrappe der CLI gibt die gemessenen Zeilen des Geräteflusses aus (`To authenticate, visit https://github.com/login/device and enter
code ABCD-1234`, `Waiting for authorization...`), prüft in der Umgebung ihres Starts (HOME und COPILOT_HOME im Wegwerf-Heim, Modi 0700,
kein `gh` im PATH, keine D-Bus-Adresse, keine Token-Variable) und schreibt `config.json` in ihr `COPILOT_HOME` mit dem Token.

## 8. Weitere Prüfungen der Tests

Außer den Fällen prüfen die Tests: Das Token steht in keinem Byte von stdout, stderr, den Argumenten und der Umgebung des Befehls und der
CLI, in keiner Datei außer der Schlüsseldatei (und dem Skript der Attrappe). Die Schlüsseldatei ist 0600, gehört dem Nutzer und
enthält Token und LF. Nach Erfolg, jedem Fehler und jedem der drei Signale ist das Wegwerf-Heim weg und die Kind-Prozesse sind beendet.
Das Heim des Aufrufers bleibt unberührt. Die Fälle für den Fremdbesitz und für den Prozess eines anderen Nutzers (Rest bleibt bzw. wird gelöscht)
prüft die Bibliothek mit einer untergeschobenen Nutzerkennung, weil ein Test ohne Root keinen fremden Ordner anlegen kann.

Für die Übernahme prüfen die Tests außerdem: Nach einem SIGKILL an jedem Punkt zwischen den Schritten liegt das Token an
mindestens einer Stelle, und der nächste Aufruf führt zum Ziel (Schlüsseldatei mit Token, `config.json` ohne Token, keine
Temp-Datei); SIGINT, SIGTERM und SIGHUP vor Schritt 7 ändern nichts, danach endet der Lauf mit Erfolg. In keinem Lauf steht das
Token in stdout, stderr oder einer Datei außer der Schlüsseldatei (und `config.json`, solange die Übernahme nicht fertig ist).
Der fremde Eigentümer von Ordner, `config.json` und Zielordner wird mit einer untergeschobenen Nutzerkennung geprüft.

## 9. OPEN

1. (erledigt, 21.11.2026) Feld und Form des Tokens in `config.json` (M1) sind mit der CLI 1.0.88 gemessen (Abschnitt 6). Offen bleibt
   nur, ob `copilot login --device-code` mit `storeTokenPlaintext` ohne Rückfrage speichert und ob die CLI im Gerätefluss einen
   Browser öffnen will (Punkt 5). Ändert eine neuere CLI die Form, endet der Lauf mit Exit 19 (gewollter Halt) und ist neu zu messen.
2. Form und Grenzen des Tokens (M2) und der Eintrag im Schlüsselbund (M3) sind nicht gemessen.
3. (geändert, Nachtrag Halter) Der Paketeintrag `/usr/bin/werkbank-anmelden` liegt im Paket (`rust/spec/paket/README.md`). Die
   Ablage legt der Befehl selbst an (Abschnitt 2); das Paket legt im Heim nichts an. alt: „das Anlegen von
   `/var/lib/werkbank/<nutzer>` (0700) liegt im Paket; ohne diesen Ordner endet der Befehl mit `ziel_nicht_schreibbar`“.
4. (erledigt) Das Aufräumen von Resten nach SIGKILL oder Stromausfall steht in Abschnitt 3a.
5. Reicht der gefilterte PATH nicht für die CLI (sie braucht ein Werkzeug aus einem Ordner mit `gh`), scheitert der Login sichtbar
   mit `login_abgebrochen`. Eine CLI, die einen Browser öffnen will, ist nicht gemessen.
6. Grenzen des Aufräumens (Abschnitt 3a): Ein Rest, dessen pid ein anderer laufender Prozess des Nutzers übernommen hat, bleibt liegen, bis dieser
   Prozess endet. Zwei Läufe zugleich sind nicht ausgeschlossen; ein Lauf löscht nie den Ordner eines lebenden. Ein Rest unter einer anderen Wurzel
   wird nicht gesehen, auch kein Rest eines älteren Laufs unter `/var/tmp` (alte Wurzel, Schritt 5); ihn räumt der Neustart
   des Systems oder die Person. alt: „(anderes `/var/tmp`-Mapping, `PrivateTmp` eines Dienstes)“. Die Namensform ist die einzige Marke: ein Ordner des Nutzers mit
   gleichem Namen, der nicht von diesem Befehl stammt, wird ebenfalls gelöscht.
7. Übernahme (Abschnitt 3b): Die Form der Datei (M1) ist für CLI 1.0.88 gemessen; eine andere Form endet mit
   `quelle_ohne_token` und ändert nichts. Ein Stromausfall ist nicht getestet: Die Reihenfolge der fsync-Aufrufe ist
   hergeleitet, nicht gemessen. Schreibt die CLI selbst gerade `config.json`, erkennt Schritt 9 das nur über Inode, Größe und
   Änderungszeit; ein Schreiben in derselben Zeitmarke mit gleicher Größe bliebe unerkannt. Der Tausch mit `--neu` braucht ein
   Dateisystem mit `RENAME_EXCHANGE` bzw. `RENAME_SWAP`; fehlt es, endet der Aufruf mit `ziel_nicht_schreibbar` und ändert
   nichts. Ein Abbruch nach Schritt 9 lässt einen neuen Aufruf mit `quelle_ohne_token` enden, obwohl die Übernahme fertig ist.
   Scheitert bei einem Fehler nach dem Tausch der Rücktausch selbst, löscht das Aufräumen der Temp-Datei die alte
   Schlüsseldatei; der Zustand gleicht dann dem harten Abbruch zwischen Schritt 8 und 9 mit `--neu`, und der nächste Aufruf
   schließt ihn ab. Ersetzt die CLI `config.json` genau zwischen der Prüfung auf dieselbe Datei und dem `renameat` in Schritt 9,
   überschreibt Schritt 9 ihre neue Fassung: Deren Änderung geht verloren, ein Token wird dabei nicht offengelegt.
   Liegt nach einem harten Abbruch zwischen Schritt 8 und 9 das Token doppelt, meldet das nur ein neuer Aufruf mit
   `--uebernehmen` (er schließt den Zustand ab); eine Prüfung der `config.json` des Heims außerhalb dieses Befehls gibt es nicht.
8. Kernabbild (Abschnitt 3c, neu gefasst am 22.11.2026): Das Kind startet mit der Grenze 1/1. Eine weitergehende
   Härtung des Kindes ist geplant, Pflicht vor Schritt II und ein eigener Schritt. Ob die echte CLI ihre Grenze ändert, prüft das Projekt in Teil B am laufenden Kind.
9. **Nachtrag Halter: Folgen außerhalb dieses Vertrags.** (a) (erledigt) Der Code (`rust/crates/anmelden/`, Tests `faelle.rs` und
   `uebernehmen.rs`) folgt diesem Stand; das Programm schreibt in die Ablage des Halters, die Fälle stehen in den gelesenen Ordnern. (b) Der Modellweg (Vertrag 8) und `lauf.json`
   (`schluessel.copilot`, Paketvertrag) lesen bis zu ihrem Zug den alten Ort. Zwischen dem Bau dieses Stands und deren Zug findet
   die Cloud-Route also kein Token; sie scheitert dann sichtbar, nie still. (c) Der Läufer liest „angemeldet“ heute aus
   der alten Datei; er braucht den neuen Ort oder `schluessel.vorhanden` des Halters. (d) Unter Linux Schritt II gilt dieser Weg
   nicht: Dann schreibt `werkbank-anmelden` nicht mehr in die Ablage, sondern übergibt über `schluessel.setzen` an den Halter
   unter eigenem Konto (Halter-Vertrag, OPEN 18).
10. **Fremder Eigentümer einer Ebene der Ablage** lässt sich ohne root nicht als Fall bauen; die Bibliothek prüft ihn mit der
    untergeschobenen Nutzerkennung (Abschnitt 8). Nicht gemessen: Verhalten auf einem Heim unter NFS oder mit `root_squash`.
11. **Copilot-CLI über `PATH`, Copilot-Heim über `COPILOT_HOME` und `HOME` (Entscheid des Orchestrators, 01.12.2026, Fund H8 der
    Prüfrunde; offen ohne Codeänderung).** Im ausgelieferten Bau sucht `werkbank-anmelden` die CLI `copilot` über `PATH` und das
    bestehende Copilot-Heim über `COPILOT_HOME`, sonst `HOME/.copilot` (`rust/crates/anmelden/src/main.rs`, Aufbau der `Umgebung`). Das
    Heim der Person kommt dagegen nur aus `passwd`, nie aus `HOME`. Der Weg unterscheidet sich vom Modellweg, der seine Umgebung leert.
    Begründung, warum er bleibt: Der Befehl läuft in der Shell der Person, unter ihrer Kennung und ohne zusätzliches Recht (kein setuid,
    keine Rollengruppe). Die Variablen sind ihre eigenen; wer sie setzen kann, kann die CLI auch direkt mit derselben Kennung starten.
    Die CLI ist ein Programm der Person und kein Teil des Pakets, also gibt es keinen festen Pfad, den der Befehl stattdessen nehmen
    könnte. Ein fester Pfad oder eine geleerte Umgebung bräche die Anmeldung für jede Installation der CLI außerhalb dieses Pfads, und
    `COPILOT_HOME` ist der dokumentierte Ort der CLI für ein abweichendes Heim. Wieder aufnehmen, wenn `werkbank-anmelden` je mit
    mehr Recht als die Person läuft (etwa unter dem Systemnutzer des Halters, Halter-Vertrag OPEN 18).
12. **Windows (Abschnitt 3d).** (a) (entschieden, Entscheid des Orchestrators, 01.12.2026, Punkt 7) `werkbank-anmelden.exe` kommt in
    die Liste des Paketschritts mit `DumpCount` 0 und Startprüfung (Exit 5); gebaut ist die Startprüfung. **Das Programm des Logins
    ist geschlossen (Messung in der VM, 03.12.2026; Entscheid des Orchestrators):** Bei copilot 1.0.117 für win32-x64 ist es
    `copilot.exe`, ein eigenes Programm von copilot.
    - Gemessen ohne Konto und ohne Token, in einem Wegwerf-Klon ohne Netz: Der Weg über npm startet `cmd.exe`, darunter `node.exe` mit
      `npm-loader.js`, darunter `copilot.exe`. `copilot.exe --version` startet als Kind `copilot.exe --binary-version`. Ein Start ohne
      Konto endet in `copilot.exe` mit Exit 1 und `Error: No authentication information found.`; ein Gerätefluss beginnt nicht.
    - Hergeleitet aus dem Quelltext von `npm-loader.js` und dem Baum: `node.exe` startet nur `copilot.exe` und wartet auf dessen Ende.
      Das Token hält also `copilot.exe`. Ein Token gab es in der Messung nicht.
    - Folge nach dem Entscheid vom 01.12.2026: `copilot.exe` kommt in die Liste des Paketschritts `LocalDumps` mit `DumpCount` 0 und
      ohne Startprüfung. `node.exe` kommt nicht in die Liste. Den Paketschritt baut der Paketvertrag; sein Schlüssel wird im Block der
      echten MSI gemessen.
    alt: „Offen bleibt das Programm des Logins, das bei copilot 1.0.117 für win32-x64 das Token hält: Sein Schlüssel unter `LocalDumps`
    setzt niemand. Entschieden (Entscheid des Orchestrators, 01.12.2026): Den Namen misst die VM ohne Konto (Installation und
    Prozessbaum von `copilot --version`, kein Login). Ist es ein eigenes Programm von copilot, kommt es in die Liste des Paketschritts
    mit `DumpCount` 0 und ohne Startprüfung; ist es `node.exe`, entscheidet der Orchestrator neu, weil ein Schlüssel für `node.exe` für
    jedes `node.exe` der Maschine gilt.“ Davor alt: „Vorschlag: Der Paketschritt setzt `DumpCount` 0 auch für `copilot.exe`.“
    (b) Die Ablage des Tokens durch copilot unter Windows und `storeTokenPlaintext` sind nicht
    gemessen. (c) (erledigt mit dem Bau, 01.12.2026) Ort des Wegwerf-Heims und Exitcodes der Konsolenereignisse stehen in Abschnitt 3d.
    (d) (entschieden, Entscheid des Orchestrators, 01.12.2026) `--uebernehmen` bleibt unter Windows ausgeschlossen
    (`anmelden.aufruf`, Exit 64), bis die Tokenablage von copilot unter Windows in der Firma mit Konto gemessen ist; danach entscheidet
    der Orchestrator neu. Der Ausschluss schließt sicher und ist umkehrbar. alt: „Empfehlung: nach dem VM-Block mit Konto (Plan,
    Abnahme) Abschnitt 3b für Windows nachtragen oder den Weg ausdrücklich ausschließen.“
    (e) (entschieden, Entscheid des Orchestrators, 01.12.2026) Kein Arbeitsordner darf gleich `%LOCALAPPDATA%\agent-workbench` oder
    `%ProgramData%\agent-workbench` sein oder darunter liegen. Die Regel gehört in den Windows-Einschluss (`rust/spec/windows-einschluss/`,
    Schritt 6b von „Lauf starten“) und kommt mit dessen Nachtrag; bis dahin gilt die Lücke: Die geschützte Liste der Wegwerf-Heime hält
    vererbte Freigaben fern, ein Arbeitsordner, der genau ein Wegwerf-Heim oder einen Ordner darin nennt, bekäme aber eine direkte
    Freigabe. alt: „Empfehlung: den Ordner in die Liste der verbotenen Arbeitsordner des Windows-Einschlusses aufnehmen (Gegenstück zu
    `ANMELDE_ORDNER` unter Linux).“
    (f) (entschieden, Entscheid des Orchestrators, 01.12.2026) Es gilt `%LOCALAPPDATA%\agent-workbench\anmelden\`, wie gebaut, passend zu
    `%ProgramData%\agent-workbench\` des Halters. Der Paketvertrag nennt seit seinem Nachtrag vom 01.12.2026 ebenfalls
    `%LOCALAPPDATA%\agent-workbench\` (ein Name unter Windows); alt: „Der Paketvertrag nennt noch `%LOCALAPPDATA%\Werkbank\` und wird
    mit dem Paketschritt darauf gezogen.“ Älter: „Empfehlung: den Paketvertrag auf `agent-workbench` ziehen oder den Ort hier ändern, bevor die MSI entsteht.“
    (g) Die Op `anmeldung.uebergeben` baut der Halter erst mit seinem Server über die Pipe; bis dahin endet der Befehl unter
    Windows nach Schritt 1a mit `anmelden.halter_fehlt` (die Pipe fehlt).

<!-- vom Bauvorgang angefuegt -->
> Hinweis: Dieser Text nennt Werkzeuge, die in diesem Klon nicht liegen: `agent-workbench`.
> Sie gehoeren zum Setup der Maschine, aus der dieser Baum stammt; hier fehlen
> sie mit Absicht. Wer sie braucht, schreibt sich seine eigenen.
> *Named here, not shipped here.*
