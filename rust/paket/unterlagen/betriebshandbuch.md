# Betriebshandbuch

Dieses Handbuch beschreibt den Betrieb der Werkbank unter Linux und Windows. Es nennt die Dienste mit ihren Konten und ihrem Start, den Prüfbefehl mit seinen Exitcodes, die Orte der Dateien, das Entfernen und den Weg für ein Sicherheitsupdate einer Fremdlaufzeit.

Die Quelle jeder Angabe ist der Paketvertrag `rust/spec/paket/README.md`, soweit kein anderer Ort genannt ist. Was der Vertrag als hergeleitet führt, steht hier als hergeleitet. Was er offen lässt, steht hier als offen. Die Namen der Programme und Pakete sind Arbeitsnamen; ändert sich ein Name, ändert sich dieses Handbuch.

Begriffe: Die **Person** ist das Konto, das mit der Werkbank arbeitet. Der **Halter** ist der Dienst, der die Anmeldungen der Cloud-Routen außerhalb der Sitzung hält. Der **Kern-Dienst** führt die Sitzungen; die **Brücke** stellt sie im Browser dar. Der **Modellweg** reicht die Anfragen einer Sitzung an ihr Modell weiter. Die **Entscheidungsstelle** (kurz: die Stelle) entscheidet über die Freigaben der Person; sie führt nichts aus. Der **MCP-Hub** führt die Aufrufe der MCP-Server einer Sitzung aus, nachdem die Stelle sie freigegeben hat. Zu Härtung, Sitzungsende und Datenfluss des MCP-Hubs gilt sein Vertrag `rust/spec/mcp-hub/`; dieses Handbuch nennt von ihm nur Einheiten, Orte und Entfernen.

## 1. Linux (deb für Ubuntu 26.04.1 LTS, x86_64)

Das Paket heißt `werkbank`, Architektur `amd64`. Die Paketversion gleicht der Version im Manifest.

### 1.1 Dienste und Start

| Einheit | Art | Konto | Programm | Start |
|---|---|---|---|---|
| `werkbank-stelle.service` | Benutzereinheit | die Person | `/usr/lib/werkbank/werkbank-stelle --konfig /etc/werkbank/stelle/<uid>.json` | global aktiviert; `Before=` der Kern-Einheit; `Restart=on-failure`, kein Neustart nach Exit 64 oder 78; startet nur, wenn die Marke der Einrichtung, die Installationskonfiguration und die Einstellungsdatei der Person da sind |
| `werkbank-kern.service` | Benutzereinheit | die Person | `/usr/lib/werkbank/werkbank-kern /etc/werkbank/kern.json` | global aktiviert (`WantedBy=default.target`); `Wants=` und `After=` der Stelle; `Type=notify`, bereit erst, wenn `dienst.sock` hört; Frist für den Start 10 s; `Restart=on-failure` mit höchstens 3 Starten in 60 s |
| `werkbank-bruecke.service` | Benutzereinheit | die Person | `/usr/lib/werkbank/werkbank-bruecke /etc/werkbank/bruecke.json` | global aktiviert; `BindsTo`, `PartOf` und `After` der Kern-Einheit, die Kern-Einheit hält sie mit `Upholds=`; `Restart=on-failure` mit derselben Grenze; bindet nur `127.0.0.1` |
| `wb-halter.service` | Benutzereinheit | die Person | `/usr/lib/werkbank/werkbank-halter` ohne Argument | global aktiviert; `Restart=on-failure`, kein Neustart nach Exit 5, 64, 74 oder 78 |
| `werkbank-mcp-hub@<sitzung>.service` und `.socket` | Vorlage einer Benutzereinheit je Sitzung | die Person | `/usr/lib/werkbank/werkbank-mcp-hub --start /run/user/<uid>/werkbank/hub/<sitzung>/start.json` | nicht aktiviert; der Kern-Dienst startet die Instanz je Sitzung; `Restart=no`, Steckdose `mcp.sock` mit Modus 0600 |
| `werkbank-vorgabe.socket` | Systemeinheit | `root` | Socket `/run/werkbank-vorgabe/vorgabe.sock` | lauscht ab der Installation |
| `werkbank-vorgabe.service` | Systemeinheit | `werkbank-vorgabe` | `/usr/lib/werkbank/werkbank-vorgabe` | startet erst bei der ersten Verbindung am Socket |

Die Benutzereinheiten liegen unter `/usr/lib/systemd/user/`, die Systemeinheiten unter `/usr/lib/systemd/system/`. Die Quellen der Einheiten stehen unter `rust/paket/ubuntu-26.04-x64/`.

- Alle Benutzereinheiten außer der Vorlage des MCP-Hubs starten nur für das eingerichtete Konto (die Marke `/var/lib/werkbank/eingerichtet/<uid>`). In jedem anderen Konto bleiben sie ohne Fehler aus.
- Nach einer Erstinstallation startet `postinst` nur den Halter, und nur, wenn der Nutzer-Manager der Person schon läuft. Die Einrichtung bei der ersten Anmeldung der Person (`werkbank-nutzer-einrichten`) legt die Marke an und startet danach die Einheiten der Person, die Stelle zuerst. Ohne diese Einrichtung starten Stelle, Kern-Dienst und Brücke mit der nächsten Anmeldung der Person.
- Wer nach der Installation angemeldet bleibt, startet sie selbst: `systemctl --user start werkbank-kern` startet den Kern-Dienst und holt die Stelle mit (`Wants=`). `systemctl --user start werkbank-bruecke` startet die Brücke und zieht den Kern-Dienst mit. `systemctl --user status werkbank-stelle` zeigt den Zustand der Stelle.
- Fehlt die Stelle, startet der Kern-Dienst trotzdem. Dann bekommt keine Sitzung einen MCP-Hub, und jede Freigabe endet mit `stelle_nicht_erreichbar`. Der Weg endet damit sicher: Ohne Entscheidung gibt es keine Freigabe.
- Einen gestoppten Halter startet `systemctl --user start wb-halter`. Der Halter braucht zum Start keine Anmeldung; ohne Anmeldung läuft er und wartet.
- Der Modellweg ist keine Einheit. „Lauf starten“ startet ihn je Sitzung.
- Der Schreibhelfer `werkbank-vorgabe` schreibt die Firmenvorgabe, wenn ein Admin sie in der Werkbank ändert. Er prüft vorher, ob der Partner am Socket Admin ist.
- Ein Upgrade startet laufende Einheiten jeder Person mit laufendem Nutzer-Manager neu (`try-restart`). Eine gestoppte Einheit bleibt gestoppt. Eine gescheiterte Einheit setzt es zurück (`reset-failed`) und startet sie.

### 1.2 Konten und Gruppen

| Name | Art | Form | Wer legt an |
|---|---|---|---|
| `werkbank-vorgabe` | Systemkonto mit gleichnamiger Hauptgruppe | uid und gid von 100 bis 999, Heim `/nonexistent`, Shell `/usr/sbin/nologin`, Gruppe ohne Mitglieder | `preinst`, vor dem Entpacken |
| `wb-bruecke` | Systemgruppe ohne Konto und ohne Mitglied | gid von 100 bis 999 | `postinst` |
| `wb-hub` | Rollengruppe des MCP-Hubs: Systemgruppe ohne Konto und ohne Mitglied; der Paketvertrag nennt sie im Abschnitt „Rollengruppe und Rollenprogramm“ | gid von 100 bis 999 | `postinst` |

- Besteht `werkbank-vorgabe` schon in anderer Form, endet `preinst` mit dem Code 25 und ändert nichts. Ein fremdes Konto dieses Namens übernimmt das Paket nie.
- Das Rollenprogramm `/usr/lib/werkbank/werkbank-modellweg` gehört nach der Installation `root:wb-bruecke` mit Modus 2755, das Rollenprogramm `/usr/lib/werkbank/werkbank-mcp-hub` gehört `root` und der Rollengruppe `wb-hub` mit Modus 2755. Beide Einträge setzt `postinst` über `dpkg-statoverride`. Ein Konto wird nie Mitglied einer der beiden Gruppen.
- Besteht eine der beiden Gruppen schon in anderer Form, übernimmt `postinst` sie nicht, schreibt die Journalzeile `werkbank: Rollengruppe <name> abgelehnt, Code 25` (mit dem Namen der Gruppe) und fährt fort. Scheitert der Eintrag, steht `werkbank: Rollenprogramm nicht gesetzt, Code 26` im Journal. Beides bricht die Installation nicht ab; was fehlt, sagt der Prüfbefehl.
- Kern-Dienst, Brücke, Halter und Stelle laufen unter der Kennung der Person. Das Paket legt dafür kein Konto an.
- Offen: Der Paketvertrag beschreibt in Teil A2 eine zweite Fassung mit dem Systemkonto `wb-halter`, drei Rollengruppen und dem Halter als Systemeinheit. Diese Fassung ist ein Entwurf. Das Paket dieses Stands trägt die erste Fassung (`SCHRITT=1` in `rust/paket/ubuntu-26.04-x64/preinst`).

### 1.3 Orte der Dateien

Alle Dateien und Ordner des Pakets gehören `root:root`. Ordner und Programme haben Modus 0755, übrige Dateien 0644.

| Ort | Inhalt |
|---|---|
| `/usr/lib/werkbank/` | die Programme, darunter `werkbank-kern`, `werkbank-bruecke`, `werkbank-halter`, `werkbank-stelle`, `werkbank-mcp-hub`, `werkbank-mcp-shim`, `werkbank-lauf`, `werkbank-einschluss`, `werkbank-zelle`, `werkbank-modellweg`, `werkbank-vorgabe`, `werkbank-gate`, `werkbank-nutzer-einrichten`, `rangkern`, `such-mcp`, `kette`, `wb-export-tor` und die Vorlagen der Hooks `hook/pre-push` und `hook/pre-commit` |
| `/usr/bin/` | `werkbank-pruefen`, `werkbank-anmelden`, `werkbank-probelauf`, `werkbank-gateway`, `werkbank-ca-zulassung`, `werkbank-ordnermarke`, `werkbank-kosten` und `wb` |
| `/usr/share/werkbank/` | `manifest.json`, die Stückliste `sbom.cdx.json` und unter `probelauf/` die Vorlagen des Probelaufs |
| `/etc/werkbank/` | `kern.json`, `bruecke.json`, `halter.json` und `vorgabe.json` (die Netzziele der Routen); `postinst` schreibt sie |
| `/etc/werkbank/vorgabe/firmenvorgabe.json` | die Firmenvorgabe; Ordner und Datei gehören `werkbank-vorgabe` |
| `/etc/werkbank/stelle/` | je Person `<uid>.json`, die Installationskonfiguration der Stelle, und `vorgabe.json`, die Regeln der Admins für Worker, falls ein Admin sie ablegt (`root:root`, 0644); das Paket schreibt `vorgabe.json` nie |
| `/etc/apparmor.d/usr.lib.werkbank.werkbank-einschluss` | das AppArmor-Profil des festen Starters `werkbank-einschluss` |
| `/var/lib/werkbank/<nutzer>/` | die Daten der Person, Modus 0700: `einstellungen.json`, `modellweg.schluessel`, `ordnermarken.json`, `protokoll/`, `sitzungen/`, `dienst/`, `gespraeche/` und `vorfuehr-vault/` |
| `/var/lib/werkbank-agenten/<nutzer>/` | die Arbeitsordner der Agenten der Person, Modus 0700 |
| `/var/lib/werkbank/ausfuhrtor/<uid>/` | der Hookordner des Ausfuhrtors der Person mit den Hooks `pre-push` und `pre-commit` und der Datei `optionen.json` |
| `/var/lib/werkbank/eingerichtet/<uid>` | die Marke der Einrichtung der Person; ohne sie starten die Benutzereinheiten nicht |
| `<heim>/.local/state/werkbank/stelle/` | die Daten der Stelle, Modus 0700: die Schlüssel `h1.schluessel` und `schein.schluessel` (je 32 Byte, 0600, aus `/dev/urandom` bei der Einrichtung, nie aus dem Paket), der Ordner `protokoll` (die Kette der Stelle) und der Ordner `personen` (der Personenspeicher) |
| `<heim>/.local/state/werkbank/hub-stand` | die Pins des MCP-Hubs |
| `<heim>/.local/state/agent-workbench/halter/geheim/` | die Ablage des Halters mit `anmeldung.copilot` (0600); `<heim>` ist das Heim der Person aus `passwd` |
| `/run/user/<uid>/werkbank/` | zur Laufzeit: `dienst.sock`, `bruecke.token` und `bruecke.port` |
| `/run/user/<uid>/wb-halter/halter.sock` | zur Laufzeit: der Socket des Halters |
| `/run/user/<uid>/werkbank-stelle/` | zur Laufzeit: die Sockets der Stelle (Modus 0600, Ordner 0700) für die Kanäle `kern`, `hub` und `mensch` |
| `/run/user/<uid>/werkbank/hub/<sitzung>/` | zur Laufzeit: `start.json` und `mcp.sock` des MCP-Hubs einer Sitzung |

Die Schlüsseldatei `modellweg.schluessel`, die Anmeldung `anmeldung.copilot` und die Schlüssel der Stelle liegen nie im Paket. Sie entstehen auf dem Rechner.

### 1.4 Entfernen

`sudo apt remove werkbank` entfernt die Programme und lässt Daten liegen:

- Die Schlüsseldatei und der Ordner `/var/lib/werkbank/<nutzer>/` bleiben. Die Ausgabe nennt das mit dem Satz von `pruef.schluessel_rest`.
- Die Ablage des Halters mit `anmeldung.copilot` bleibt. Die Ausgabe nennt das mit dem Satz von `pruef.copilot_rest`.
- `kern.json` und `bruecke.json` bleiben. Konto, Gruppe, Ordner und Datei der Firmenvorgabe bleiben ebenfalls; `prerm` hält Socket und Dienst des Schreibhelfers an. `/etc/werkbank/stelle` bleibt, und `prerm` hält die Stelle an.
- Beide Rollengruppen (die Gruppen `wb-bruecke` und `wb-hub`) und ihre Einträge in `dpkg-statoverride` bleiben.

**`sudo apt purge werkbank` entfernt Programme, Einheiten, Konfiguration, laufende Prozesse und Sockets des Pakets. Die Daten der Person in ihrem Heimordner bleiben stehen, wie es die Debian-Richtlinie verlangt: die Pins des MCP-Hubs (`~/.local/state/werkbank/hub-stand`) und die Schlüssel, die Kette und der Personenspeicher der Entscheidungsstelle (`~/.local/state/werkbank/stelle`). Wer auch diese Daten löschen will, entfernt den Ordner `~/.local/state/werkbank` als die Person selbst.**

Im Einzelnen löscht `purge` die Programme, die Einheiten (auch ihre Einträge unter `default.target.wants`), die AppArmor-Labels `werkbank-*`, `/var/lib/werkbank` samt Schlüssel und Marken, `/var/lib/werkbank-agenten`, `/etc/werkbank` samt `/etc/werkbank/stelle`, die Ablage des Halters, die Einträge in `dpkg-statoverride` und beide Rollengruppen. Eine Gruppe löscht es nur, wenn `postinst` sie angelegt hat und sie kein Mitglied hat. Danach bleiben nur:

1. die Ergebnisdatei des Probelaufs am Ort von `--ergebnis`;
2. der Ordner `<heim>/.copilot` der Person mit der Anmeldung der Copilot CLI; er gehört nicht zum Paket;
3. die Systemprotokolle: `/var/log/dpkg.log`, `/var/log/apt/`, `/var/log/journal/`, `/var/cache/apt/` und `/var/lib/apt/`;
4. die Daten der Person in ihrem Heimordner (siehe oben): `<heim>/.local/state/werkbank/hub-stand` und `<heim>/.local/state/werkbank/stelle/` mit den Ebenen `werkbank`, `state` und `.local` darüber, solange etwas davon darin liegt. Sind diese Ebenen leer und hat `postinst` sie angelegt und markiert, entfernt `purge` sie. Die Dateien gehören der Person, und die Kette ist ein Nachweis; deshalb löscht das Paket sie nicht.

„Nichts mehr da“ meint Programme, Einheiten, Prozesse und Sockets des Pakets. Nach `purge` läuft kein Prozess des Pakets mehr, und kein Socket des Pakets liegt mehr unter `/run` oder `/run/user/<uid>`. Die vierte Ausnahme betrifft nur Dateien im Heim.

Das Konto `werkbank-vorgabe` entfernt `purge` nur, wenn keine Datei und kein Prozess dieses Kontos mehr da ist. Sonst bleiben Konto und Gruppe, und das Journal erhält die Zeile `werkbank: Konto werkbank-vorgabe bleibt, Code 27`. `purge` bricht daran nicht ab.

Quelle: Paketvertrag `rust/spec/paket/README.md`, Abschnitt „Entfernen: nach `purge` ist nichts mehr da“, Ausnahme 4, und Abschnitt „Die Stelle der Person“. Die Fälle `entfernen-*` des Vertrags belegen den Zustand nach `purge` in einer VM.

### 1.5 Das Programm `wb` unter Linux

Unter Linux trägt `wb` nur die Befehle der Admins für Vorgabe und Protokoll. Die Quelle ist der Paketvertrag, Abschnitt „Das Programm wb unter Windows“, Tabelle der Aufrufe.

| Aufruf | Wirkung |
|---|---|
| `wb vorgabe pruefen`, `wb vorgabe zeigen`, `wb vorgabe zeigen --alle` | prüft die Dateien der Admins, zeigt ihre Werte ohne Geheimnisse, oder zeigt je Schlüssel des Katalogs Vorgabe, Wert der Firma, wirksamen Wert und Herkunft |
| `wb vorgabe setzen zielrepo <konto> <url>` | trägt ein Zielrepository für den Push-Tor in `optionen.json` des Hookordners der Person ein |
| `wb vorgabe setzen repo-projekt <konto> <url> <projekt>` | ordnet ein Repository einem Projekt zu |
| `wb protokoll einsicht`, `wb protokoll abholen`, `wb protokoll export` | Einsicht ins Protokoll über die Stelle (Art `konsole`) |
| jeder andere Aufruf | rc 64 mit `wb.aufruf` |

Offen: Ob `wb protokoll …` in diesem Stand auf einem Linux-Rechner mit dem deb eine Stelle erreicht, die die Art `konsole` kennt, ist nicht festgestellt. Die Installationskonfiguration der Stelle setzt `konsole` nicht (siehe „Die Stelle der Person“ im Paketvertrag).

## 2. Windows (MSI, x64)

Das Paket ist eine MSI-Datei für den ganzen Rechner (`ALLUSERS=1`). Die Abschnitte zur MSI im Paketvertrag führen viele Angaben als hergeleitet; die Messungen in einer Windows-VM nennt der Vertrag je Abschnitt.

### 2.1 Dienste, Konten und Start

| Dienst | Programm | Konto | Start | hängt an |
|---|---|---|---|---|
| `wb-halter` | `lib\wb-halter.exe` | `NT SERVICE\wb-halter` | automatisch | nichts |
| `wb-plattform` | `bin\wb-plattform.exe` | `NT SERVICE\wb-plattform` | automatisch | nichts |
| `wb-helfer` | `lib\wb-helfer.exe` | LocalSystem | automatisch | nichts |
| `wb-stelle` | `lib\werkbank-stelle.exe` | `NT SERVICE\wb-stelle` | automatisch | nichts |
| `wb-modellweg` | `bin\modellweg.exe --dienstteil` | `NT SERVICE\wb-modellweg` | automatisch | `wb-halter` |

- Die Konten `NT SERVICE\…` sind virtuelle Dienstkonten. `wb-helfer` ist der einzige Dienst unter LocalSystem; er ändert die Loopback-Ausnahmen des Systems.
- Die MSI trägt die Dienste ein und startet sie bei der Installation. Vor dem Start ruft sie `wb-plattform.exe --einrichten --erst` bei einer Erstinstallation und `wb-plattform.exe --einrichten` bei Upgrade, Reparatur und Änderung auf, beide als SYSTEM. Dieser Aufruf setzt die Rechte und den Wiederanlauf der Dienste.
- Der Kern-Dienst ist kein Dienst der MSI. Er läuft je Person unter ihrem Konto. Die MSI trägt seinen Start bei der Anmeldung unter `HKLM` im Autostart-Schlüssel `Run` ein, Name `agent-workbench-dienst`, mit dem festen Argument `--startdatei-der-person`.
- Offen: Endet der Kern-Dienst, startet ihn nichts neu bis zur nächsten Anmeldung der Person.
- Die MSI schreibt ihre Version als Text in den Wert `Version` des Schlüssels `HKLM\SOFTWARE\agent-workbench`. Der Prüfbefehl liest ihn als Paketstand.

### 2.2 Orte der Dateien

| Ort | Inhalt | Schreiben |
|---|---|---|
| `%ProgramFiles%\agent-workbench\` | die Programme, `manifest.json`, `lizenzen\` | nur Administratoren und SYSTEM |
| `%ProgramData%\agent-workbench\admin\firmenvorgabe.json` | die Firmenvorgabe | nur Administratoren und SYSTEM |
| `%ProgramData%\agent-workbench\lauf\<SID>\` | je Person `lauf.json`, `einschluss.json`, `vorgabe.json` und die Startdatei `kern.json` | nur `wb laufordner anlegen` und Werkzeuge der Administratoren |
| `%ProgramData%\agent-workbench\protokoll\<SID>\` | je Person die Kette des Kern-Dienstes | Besitzer sind die Administratoren; die Person und der Dienst `wb-modellweg` schreiben Zeilen |
| `%ProgramData%\agent-workbench\halter\` | `halter.json`, `geheim\` und `protokoll\` des Halters | `halter.json` nur Administratoren; `geheim\` gehört `NT SERVICE\wb-halter` |
| `%LOCALAPPDATA%\agent-workbench\` | die Daten der Person in ihrem Profil | die Person |

### 2.3 Befehle der Administratoren

Das Programm `wb` trägt die Befehle der Administratoren. Jede Zeile von `wb` nennt weder einen Pfad noch eine SID noch einen Namen.

| Aufruf | Wirkung |
|---|---|
| `wb laufordner anlegen <konto> --projektwurzel <pfad> [--projektwurzel <pfad> …]` | legt den Laufordner und den Protokollordner einer Person an; verlangt erhöhte Rechte und ein Profil der Person |
| `wb halter einrichten <konto>` | trägt eine Person in `halter.json` ein und startet beide Dienste neu |
| `wb vorgabe pruefen [<konto>]`, `wb vorgabe zeigen [<konto>]` | prüft oder zeigt die Dateien der Admins |
| `wb vorgabe setzen …` | setzt eine Harness, die Route `lokal` oder den Pfad einer Schlüsseldatei (Formen im Paketvertrag, Abschnitt „Das Programm wb unter Windows“) |
| `wb vorgabe zeigen --alle` | zeigt je Schlüssel des Katalogs Vorgabe, Wert der Firma, wirksamen Wert und Herkunft |
| `wb lizenzen` | gibt die Stückliste aus (A75; gelesen aus `lizenzen\sbom.cdx.json` des Produktordners) |
| `wb --version` | gibt die Fassung des Programms aus |
| `wb protokoll …` | unter Windows rc 2; der Befehl läuft nur unter Unix |

### 2.4 Entfernen

`msiexec /x <Paket oder ProductCode>` entfernt Programme und Dienste. Die MSI ruft dabei `wb-plattform.exe --entfernen` als SYSTEM auf:

- Es entfernt die Einträge der Werkbank in der Filter-Engine, dann `admin\` und `lauf\`, je nur eigen und leer.
- Die Daten des Halters bleiben, mit ihnen `halter\` und die Ebene `%ProgramData%\agent-workbench\`.
- Danach bricht eine neue Erstinstallation ab, bis ein Administrator die Ebene entfernt oder `PURGE=1` nutzt. Die Meldung der abgebrochenen Installation nennt beide Wege.

`msiexec /x <Paket oder ProductCode> PURGE=1` entfernt zusätzlich `halter.json`, `halter\geheim\`, `halter\protokoll\`, `halter\modellwahl\` und die Ebene. Das Löschen ist endgültig; ein Rollback bringt nichts zurück.

- Vor jedem gelöschten Datenordner schreibt `wb-plattform` das Ereignis 299 ins Anwendungsprotokoll. Das Ergebnis meldet es als Ereignis mit der Kennung 200 plus Code.
- Der Windows Installer wertet den Exitcode dieser Aufrufe nicht aus. Ein Administrator liest das Ergebnis darum in der Ereignisanzeige.
- Kann `wb-plattform` vor dem ersten Löschen kein Ereignis schreiben, löscht es nichts.

Nach beiden Formen bleiben `%LOCALAPPDATA%\agent-workbench\` jeder Person und die Loopback-Ausnahme je Agentencontainer. Diese entfernt erst das Löschen des Projekts. Offen: Was mit `%ProgramData%\agent-workbench\protokoll\` geschieht, nennt der Paketvertrag nicht.

### 2.5 Der Dienst `wb-helfer` unter LocalSystem

`wb-helfer` ist der einzige Dienst der MSI unter LocalSystem. Er hat genau zwei Aufgaben. Die Quelle ist `rust/spec/windows-einschluss/README.md`, Abschnitt „Admin-Helfer (`helfer`)“, mit dem Entscheid zu `\\.\MountPointManager`. Beide Aufgaben verlangen ein Konto mit Adminrecht.

| Aufgabe | Warum LocalSystem |
|---|---|
| `SETZE <sid>` und `ENTFERNE <sid>`: die Loopback-Ausnahme einer AppContainer-SID | `NetworkIsolationGetAppContainerConfig` und `NetworkIsolationSetAppContainerConfig` lesen und schreiben die systemweite Liste der Windows-Firewall. Das Schreiben verlangt Administratorrechte (hergeleitet aus der Dokumentation der API). Der Plattformdienst läuft absichtlich ohne Adminrecht (`NT SERVICE\wb-plattform`, gemessen in W8). |
| Beim Systemstart ein Eintrag `FR` für die Capability-SID auf `\\.\MountPointManager`, nur wenn er fehlt | Die Liste des Geräts gibt Vollzugriff nur `SYSTEM` (`SY`) und den Administratoren (`BA`): `O:BAD:(A;;FX;;;WD)(A;;FA;;;SY)(A;;FA;;;BA)(A;;FX;;;RC)`, gemessen im Vertrag. Ein kleineres Konto kann sie nicht ändern. Der Eintrag gilt nur bis zum Neustart. |

Ein kleineres Konto ist nicht bekannt. Ein virtuelles Dienstkonto `NT SERVICE\wb-helfer` in der Gruppe der Administratoren wäre im Ergebnis nicht kleiner, denn ein Admin erlangt `SYSTEM`. Ein Konto ohne Adminrecht kann keine der beiden Aufgaben ausführen.

Was die Rechte des Dienstes heute begrenzt:

- Die Pipe `\\.\pipe\wb-helfer` nimmt nur `SYSTEM` und die Dienst-SID des Plattformdienstes an.
- Der Helfer prüft den Aufrufer doppelt, am Token und am Prozess.
- Er liest nur eine Textzeile von höchstens 512 Byte und kennt nur zwei Befehle, `SETZE` und `ENTFERNE`.
- Er ändert nur die eine SID der Anfrage und lässt die übrige Liste gleich.
- Er setzt nie eine Ausnahme ohne dauerhafte Sperre im Sublayer des Plattformdienstes (Stufe 6, Antwort `ABGELEHNT ohne_sperre`).

Offen: Eine Messung in der Windows-VM steht aus. Sie soll zeigen, dass unter `NT SERVICE\wb-helfer` ohne Adminrecht `NetworkIsolationSetAppContainerConfig` und das Ändern der Liste von `\\.\MountPointManager` mit Fehler 5 scheitern.

## 3. Prüfbefehl

```text
sudo werkbank-pruefen      (Linux)
wb pruefen                 (Windows)
```

Der Befehl nimmt kein Argument und ändert nichts am Rechner. Er läuft alle Einzelprüfungen seiner Plattform, auch wenn eine rot ist. Er schreibt nur feste Sätze und Pfade aus dem Manifest, nie Geheimnisse oder Dateiinhalte.

- **Linux, acht Prüfungen:** `dienste`, `apparmor`, `einstellungen`, `nutzerordner`, `schluessel`, `copilot`, `vault` und `paketstand`. Ohne `sudo` bleiben Prüfungen, die root brauchen, `nicht_pruefbar`, und die Zeile `pruef.hinweis_sudo` sagt das.
- **Windows, sechs Prüfungen:** `halter`, `wfp`, `einstellungen`, `vault`, `paketstand` und `laufzeit`.
- Jede Zeile hat die Form `<code>: <satz>`. Jeder Zustand außer `ok` ergibt eine Zeile. `nicht_pruefbar` gilt als rot.
- Eine Einzelprüfung dauert höchstens 10 s. Der ganze Lauf dauert höchstens 30 s; das ist eine Zusage, die Messung folgt.

| rc | Bedeutung |
|---|---|
| 0 | kein Befund; letzte Zeile `pruef.ok` |
| 1 | mindestens ein Befund; letzte Zeile `pruef.rot` |
| 20 | kein Befund, aber die Entscheidungsstelle fehlt auf einem Rechner mit mindestens zwei menschlichen Konten; einzige Zeile `pruef.stelle_einrichten`. Unter Windows auch ohne Befund, solange noch kein Projekt besteht: Dann stehen bis zu vier Hinweiszeilen `pruef.halter_noch_nicht_anwendbar`, `pruef.wfp_noch_nicht_anwendbar`, `pruef.einstellungen_noch_nicht_anwendbar` und `pruef.vault_noch_nicht_anwendbar`. Das ist kein Fehlschlag. |
| 64 | Aufruf falsch, eine Zeile auf stderr |
| 70 | interner Fehler, eine Zeile auf stderr |

- Unter Linux ruft nur `prerm` bei `apt remove` den Befehl mit `--vor-entfernen` auf. Dieser Aufruf endet immer mit 0.
- Die Installation selbst (`apt`, `msiexec`) liefert den Code 20 nie.
- Offen: Unter Windows liest der Befehl die Zahl der Konten und den Zustand der Stelle noch nicht. Der Code 20 wegen der fehlenden Stelle kommt dort nicht; der Code 20 vor dem ersten Projekt kommt dort (Zeile oben).
- Unter Windows ist `wfp` vor dem ersten Projekt ein Hinweis (`noch_nicht_anwendbar`) und kein Befund. Ruft eine Person ohne Administratorrecht auf, ist `wfp` immer `nicht_pruefbar`.
- Offen: Die Prüfung `dienste` unter Linux nennt die Stelle und den MCP-Hub nicht; sie prüft Kern-Dienst, Brücke und Halter. Auch die Rollengruppe `wb-hub` prüft der Befehl nicht. Fehlt die Stelle, zeigt das erst die Sitzung (`stelle_nicht_erreichbar`).

## 4. Sicherheitsupdate einer Fremdlaufzeit

Die Liste aller Laufzeitabhängigkeiten mit Lizenz und Herkunft (A75) ist die Stückliste `sbom.cdx.json` des Pakets: unter Linux die Datei `/usr/share/werkbank/sbom.cdx.json`, unter Windows die Ausgabe von `wb lizenzen` (eine Zeile je Bibliothek mit Name, Fassung, Lizenz und Herkunft). Gelieferte Fremddateien wie `bun.exe` stehen darin mit der Herkunft `geliefert`; die vorausgesetzten Laufzeiten stehen nur in der Liste dieses Abschnitts.

Fremdlaufzeiten sind Laufzeiten, die die Werkbank nicht baut. Das Paket liefert sie oder setzt sie voraus. Ihre Liste ist `rust/paket/laufzeiten.txt`. Sie führt je Laufzeit und Plattform die Fassung, die sha256, die Lizenz, die Herkunft und den Updateweg. Die Liste liegt nicht im Lieferumfang; ein Tor des Paketbaus gleicht sie mit der Positivliste und dem Code ab.

### 4.1 Die Laufzeiten dieses Stands

| Laufzeit | Plattform | Art | Fassung | sha256 | Lizenz | Herkunft |
|---|---|---|---|---|---|---|
| `bun` | Windows | geliefert | 1.4.4 | `cb1d8e6564e655e49d30cead359750a1cbbd12f42651caa4b62244d7bd93c244` | MIT, mit eingebundenen Teilen unter LGPL und weiteren Lizenzen (Verzeichnis `rust/paket/windows-x64/fremd-verzeichnis.txt`) | Veröffentlichung `bun-v1.4.4`, Archiv `bun-windows-x64.zip`, Datei `bun.exe` |
| `node` | Linux | vorausgesetzt | Mindestfassung je Linie: 22.24.0, 24.24.0, 26.15.0 | nicht festgelegt | MIT (`LICENSE` von Node.js) | die Node der Firma |
| `node-copilot` | Linux und Windows | vorausgesetzt | nicht festgelegt; zuletzt gemessen Node 24.22.3 in Copilot CLI 1.0.117 | nicht festgelegt | MIT (`LICENSE` von Node.js) | die Node im npm-Paket der Copilot CLI |
| `opencode` | Linux | vorausgesetzt | 1.19.5, bringt Bun 1.4.4 mit | `7df4e4136301f16589b0f30bf91a61380fca5f8ef22dd36570f5ebe1d4ec802c` | MIT (npm-Paket `opencode-ai` 1.19.5) | npm-Paket `opencode-linux-x64` 1.19.5 |
| `opencode` | Windows | vorausgesetzt | 1.19.5, bringt Bun 1.4.4 mit | `d7b473388cb62555970e400ce54cdfb6d6573608beea6f8fdf382cd1a698a3fa` | MIT (npm-Paket `opencode-ai` 1.19.5) | npm-Paket `opencode-windows-x64` 1.19.5 |
| `python3` | Linux | vorausgesetzt | nicht festgelegt | nicht festgelegt | PSF-2.0 | das Paket `python3` der Distribution (`Depends` des deb) |

Für `node`, `node-copilot` und `python3` legt das Paket keine sha256 fest. Eine feste Summe hielte jedes Update der Firma, des Herstellers oder der Distribution beim Start an.

### 4.2 Updateweg je Laufzeit

| Laufzeit | Updateweg |
|---|---|
| `bun` | nur über ein neues Paket (Abschnitt 4.3) |
| `node` | Die Firma spielt die Sicherheitsupdates von Node ein. Liegt die Node unter der Mindestfassung ihrer Linie (`rust/paket/ubuntu-26.04-x64/node-mindest.txt`), warnen `postinst` und der Start von pi; der Start geht weiter. Ein neues Paket hebt die Mindestfassung an. |
| `node-copilot` | Der Hersteller liefert sie mit den Updates der Copilot CLI. Das Paket prüft ihre Fassung nicht und hebt sie nicht an; die Firma hält die Copilot CLI aktuell. |
| `opencode` | nur über eine neue Konstante `OPENCODE_SHA256` oder `OPENCODE_WINDOWS_SHA256` in `rust/crates/lauf/src/gate.rs`, ein neues Paket und die Zeile in `rust/paket/laufzeiten.txt`; der Start vergleicht die Summe |
| `python3` | Die Distribution liefert Updates über `apt`. |

### 4.3 Weg für eine gelieferte Laufzeit

Der Weg gilt für jede Laufzeit der Art `geliefert`, heute nur `bun` unter Windows. Er steht im Vertrag `rust/spec/fremdlaufzeit/README.md`, Teil B. Seine Werkzeuge laufen bei der Paketpflege, nie auf dem Rechner der Firma.

1. **Eingang.** Anlass ist eine Sicherheitsmeldung des Herstellers mit Kennung (`GHSA-…` oder `CVE-…`), eine neue Fassung ohne Meldung oder ein eigener Befund. Das Projekt entscheidet, ob und wann die Fassung aufgenommen wird.
2. **Prüfung der neuen Fassung.** Ein Mensch lädt am Bauhost das Archiv. Er hält dessen sha256 gegen die Prüfsummen der Veröffentlichung und deren Signatur und misst die sha256 der Programmdatei. Er liest die Lizenzlage der Fassung neu.
3. **Änderung der Listen.** In einer Änderung: die Zeile `fremd:` und die Lizenztexte der Positivliste, das Verzeichnis der Fremdlizenzen, die Quellarchive, der Hinweis zum Austausch, die Zeile in `rust/paket/laufzeiten.txt` und eine neue Zeile in `rust/paket/fremdlaufzeit/aufnahmen.txt`. Der Befehl `python3 -I -B rust/paket/fremdlaufzeit.py aufnahme` prüft, dass diese Stellen zusammenpassen. Die zugelassenen Lizenzen stehen in `rust/paket/fremd-lizenzen.txt`.
4. **Paketbau.** Der normale Bau mit neuer Paketversion. Er vergleicht die sha256 der Programmdatei mit der Positivliste.
5. **Ausrollen beim Kunden.** Als normales Update: unter Windows ein Upgrade der MSI mit höherer Version. Die Firma spielt es ein wie jedes Update. Einen eigenen Kanal nur für die Laufzeit gibt es nicht, weil Positivliste und Startprüfungen die Datei an genau eine Paketversion binden.
6. **Rückweg.** Nach dem Paketvertrag, Abschnitt „Gemeinsam: Rückweg beim Update (A76)“. Ein Rückweg auf eine Paketversion mit der alten Laufzeit bringt deren Lücke zurück. Offen: Der Rückweg sagt das heute nicht an.

### 4.4 Prüfung auf libuv ab 1.53.0

Jede neue Fassung von Node und der Copilot CLI wird darauf geprüft, ob ihre Node libuv ab 1.53.0 trägt. Unter Windows hängt im AppContainer jeder Kindprozess mit Pipes, solange die Laufzeit eine ältere libuv trägt. Gemessen ist das für Node 26.13.1 mit libuv 1.52.1 und für Node 24.22.3 in Copilot CLI 1.0.117.

- `python3 -I -B rust/paket/fremdlaufzeit.py libuv --fassung <a.b.c> --quelle kopf` prüft eine Fassung von Node ohne Netz gegen einen abgelegten Beleg. Die Belege und ihre sha256 stehen in `rust/paket/fremdlaufzeit/belege.txt`.
- `python3 -I -B rust/paket/fremdlaufzeit.py holen --netz --fassung <a.b.c> --form kopf --ausgabe <ordner>` holt einen Beleg. Nur dieser Befehl öffnet eine Verbindung, und nur ein Mensch ruft ihn auf.
- `python3 -I rust/paket/node-libuv.py <index.json>` nennt je Linie von Node die erste Fassung mit libuv ab 1.53.0, aus einer gespeicherten Liste der Veröffentlichungen.
- Exitcodes von `fremdlaufzeit.py`: 0 grün, 64 Aufruf falsch, 65 ein Befund, 69 `holen` konnte nicht laden.
- Offen: Die Node im Paket der Copilot CLI sieht das Werkzeug nicht. Ihre libuv misst erst ein Lauf mit der neuen Fassung. Noch ist kein Beleg abgelegt.

## 5. Grenzen dieses Stands

**Linux:** Die Entwurfsmarkierung darf in diesem Stand nicht eingeschaltet werden: Mit `"entwurfsmarkierung": true` in `/etc/werkbank/pflichten.json` oder mit einer ungültigen Datei an diesem Ort startet keine Sitzung (`entwurf.zustand_fehlt`). Das Paket legt die Datei nicht an, und ohne sie ist die Markierung aus.

<!-- vom Bauvorgang angefuegt -->
> Hinweis: Dieser Text nennt Werkzeuge, die in diesem Klon nicht liegen: `agent-workbench` `wb-hub` `wb-stelle`.
> Sie gehoeren zum Setup der Maschine, aus der dieser Baum stammt; hier fehlen
> sie mit Absicht. Wer sie braucht, schreibt sich seine eigenen.
> *Named here, not shipped here.*
