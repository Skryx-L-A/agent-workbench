# Einrichtung

Diese Anleitung führt Schritt für Schritt von einem frischen Rechner zu einer Installation, deren Prüfbefehl mit rc 0 oder rc 20 endet. Sie gilt für Linux (deb für Ubuntu 26.04.1 LTS, x86_64) und Windows (MSI, x64).

Die Quelle jeder Angabe ist der Paketvertrag `rust/spec/paket/README.md`. Das Ziel „rc 0 oder 20“ ist dort Annahme 8 im Abschnitt „Abstimmung mit den anderen Bausteinen“. Was der Vertrag offen lässt, steht hier am Ende jedes Teils als offen.

Der Prüfbefehl endet mit rc 0, wenn er keinen Befund hat; die letzte Zeile ist dann `pruef.ok`. Er endet mit rc 20, wenn er keinen Befund hat, die Entscheidungsstelle aber fehlt und der Rechner mindestens zwei menschliche Konten hat; die einzige Zeile ist dann `pruef.stelle_einrichten`. Unter Windows endet er auch mit rc 20, solange noch kein Projekt besteht; dann stehen Hinweiszeilen `pruef.<prüfung>_noch_nicht_anwendbar` da. rc 20 ist kein Fehlschlag. rc 1 heißt: Mindestens ein Befund ist da, und jede Zeile nennt einen. Dann behebt man den genannten Befund und ruft den Prüfbefehl erneut auf. Die Exitcodes stehen vollständig im Betriebshandbuch, Abschnitt 3.

Wie die IT die Firmenvorgabe von Hand ändert, steht im Paketvertrag, Abschnitt „Anleitung für die IT: die Firmenvorgabe von Hand ändern“. Die bekannten Grenzen des Pilots stehen dort im Abschnitt „Anleitung für die IT: bekannte Grenzen im Pilot“.

## 1. Linux

Ausgangslage: Ubuntu 26.04.1 LTS auf x86_64, ein Konto mit `sudo`, die Datei `werkbank_<version>_amd64.deb` und die 64 Hexzeichen ihrer Prüfsumme. Die Prüfsumme kommt auf einem zweiten Weg, nicht aus demselben Ordner wie das deb.

1. **Abhängigkeiten prüfen.** Der Befehl `dpkg -s python3 bubblewrap apparmor ca-certificates systemd libssl3t64` muss alle sechs Pakete als installiert zeigen. Fehlt eines, braucht `apt` im nächsten Schritt ein Netz.

2. **Prüfsumme vergleichen.** Der Vergleich läuft ohne Netz:

   ```sh
   echo "<die 64 Zeichen vom zweiten Weg>  werkbank_<version>_amd64.deb" | sha256sum -c -
   ```

   Die Ausgabe `werkbank_<version>_amd64.deb: OK` mit rc 0 heißt: gleich. `FAILED` mit rc 1 heißt: nicht installieren. `apt` prüft keine Signatur der Datei; darum steht dieser Vergleich vor der Installation.

3. **Konto zuordnen.** Die IT nennt vor der Installation den Anmeldenamen der einen Person, die mit der Werkbank arbeitet. Nur dieses Konto wird eingerichtet; `sudo` und der erste Anmelder zählen nicht.

   ```sh
   echo 'werkbank werkbank/nutzer string <konto>' | sudo debconf-set-selections
   ```

   `<konto>` ist der Anmeldename, bei einem Verzeichnisdienst etwa `vorname.nachname` (auch `vorname.nachname@domäne`, in Kleinbuchstaben, höchstens 64 Zeichen vor dem `@`). Auf einem verwalteten Rechner steht dieselbe Zeile in der Preseed-Datei. Ein späterer Wechsel läuft mit `sudo dpkg-reconfigure werkbank`. Gibt es das Konto bei der Installation noch nicht oder fehlt sein Heimordner, richtet `postinst` es bei der ersten Anmeldung dieses Kontos ein; jedes andere Konto bleibt unberührt. `werkbank-nutzer-einrichten --stand` zeigt den Stand: `eingerichtet`, `teilweise`, `wartet` oder `keine-zuordnung`.

   Wer die Werkbank ohne `sudo` verteilt (als root, etwa aus einer Verwaltungssoftware oder einem apt-Spiegel), nennt zusätzlich den ersten Admin der Firmenvorgabe, gleich wie das Konto:

   ```sh
   echo 'werkbank werkbank/admin string <konto>' | sudo debconf-set-selections
   ```

   `<konto>` hat dieselbe Form wie bei `werkbank/nutzer`, darf nicht `root` und nicht das Konto mit der uid 0 sein und muss bei der Installation in `passwd` stehen (ein Konto eines Verzeichnisdienstes muss dort schon auflösbar sein). Die Zeile steht auch in der Preseed-Datei. Die Antwort gilt nur, solange noch keine Firmenvorgabe da ist; eine vorhandene Datei ändert `postinst` nie. Wirkt `sudo` mit, geht die Antwort vor dem Konto aus `sudo`.

4. **Installieren.** Als Administrator, mit `sudo` oder als root ohne Terminal (`DEBIAN_FRONTEND=noninteractive`):

   ```sh
   sudo apt install ./werkbank_<version>_amd64.deb
   ```

   Die Installation braucht kein Netz und keine Eingabe. `postinst` legt den Ordner `/var/lib/werkbank/<nutzer>/` für das zugeordnete Konto an. Ohne Zuordnung schreibt es eine Zeile `werkbank: keine Zuordnung` ins Journal und richtet niemanden ein. Es trägt als ersten Admin der Firmenvorgabe das Konto aus der Antwort `werkbank/admin` ein (Schritt 3), sonst das Konto, das `sudo` aufrief, aber nur, wenn noch keine Firmenvorgabe da ist. **Wichtig bei der Verteilung ohne `sudo`** (als root, etwa aus einer Verwaltungssoftware oder einem apt-Spiegel): Ohne die Antwort `werkbank/admin` entsteht keine Firmenvorgabe (Journal `werkbank: Firmenvorgabe nicht angelegt, kein Konto aus sudo, Code 28, Ausweg: sudo dpkg-reconfigure werkbank oder Preseed-Zeile werkbank/admin`), und die Entscheidungsstelle lehnt jede Sitzung ab (`stelle.route_nicht_freigegeben`), bis die Datei da ist. Das ist Absicht: Ohne Entscheidung der Firma gibt die Stelle keine Route frei. Ein Administrator holt die Datei mit `sudo dpkg-reconfigure werkbank` nach (die laufende Stelle startet dabei einmal neu, damit sie die Datei liest); das Konto, das `sudo` aufruft, wird erster Admin, oder er setzt vorher die Antwort `werkbank/admin` und ruft `dpkg-reconfigure` ohne Terminal auf (`sudo DEBIAN_FRONTEND=noninteractive dpkg-reconfigure werkbank`). Ist die Antwort kein Konto dieses Rechners, entsteht ebenfalls keine Datei (Journal `werkbank: Firmenvorgabe nicht angelegt, Antwort werkbank/admin ist kein Konto dieses Rechners, Code 32`); die Antwort fällt dann nicht auf das Konto aus `sudo` zurück. Es startet den Halter, wenn der Nutzer-Manager des Kontos läuft. Kern, Brücke und Halter starten nur für das eingerichtete Konto; in jedem anderen Konto bleiben sie ohne Fehler aus. Ein Fehler nach dem Entpacken bricht die Installation nicht ab; was fehlt, sagt der Prüfbefehl.

5. **Dienste starten.** Kern-Dienst und Brücke starten mit der nächsten Anmeldung. Wer angemeldet bleibt, startet sie selbst:

   ```sh
   systemctl --user start werkbank-bruecke
   systemctl --user start wb-halter
   ```

   Der erste Befehl startet die Brücke und zieht den Kern-Dienst mit. Der zweite startet den Halter, falls er nicht schon läuft.

   Die Entscheidungsstelle der Person richtet die Einrichtung bei der ersten Anmeldung der zugeordneten Person ein; ein eigener Befehl ist nicht nötig. Sie legt unter `<heim>/.local/state/werkbank/stelle` die zwei Schlüsseldateien der Stelle an (Modus 0600, aus `/dev/urandom`, nie aus dem Paket) und schreibt `/etc/werkbank/stelle/<uid>.json` und den öffentlichen Schlüssel für Scheine in `/etc/werkbank/halter.json`. Die Benutzereinheit `werkbank-stelle.service` startet vor dem Kern-Dienst; ihren Zustand zeigt `systemctl --user status werkbank-stelle`. Fehlt sie, startet der Kern-Dienst trotzdem, doch ohne Entscheidungsstelle endet jede Freigabe sicher, und keine Sitzung bekommt Werkzeuge mit Freigabe. Bei `apt purge` bleiben die Schlüssel und der Speicher der Stelle im Heim der Person stehen, `/etc/werkbank/stelle` verschwindet.

6. **Copilot CLI anmelden.** `werkbank-anmelden copilot` meldet die Copilot CLI in einem Wegwerf-Heim an und legt die Anmeldung als `anmeldung.copilot` in die Ablage des Halters. Hält die Copilot CLI schon eine Anmeldung im Heim, übernimmt `werkbank-anmelden copilot --uebernehmen` sie ohne neue Anmeldung.

7. **Gateway und Schlüssel eintragen.** `werkbank-probelauf --ergebnis <heim>/probelauf-ergebnis.json` fragt beim ersten Aufruf nach der Adresse des Modell-Gateways und nach dem Schlüssel der Organisation. Der Schlüssel erscheint nie auf dem Bildschirm. Ein zweiter Aufruf fragt nicht erneut; `werkbank-probelauf --neu-einrichten --ergebnis <datei>` fragt wieder.

8. **Prüfen.**

   ```sh
   sudo werkbank-pruefen
   ```

   Erwartet ist rc 0 mit der letzten Zeile `pruef.ok` oder rc 20 mit der Zeile `pruef.stelle_einrichten`. Unter Ubuntu nennt diese Zeile den Befehl `sudo dpkg-reconfigure werkbank` (alt: `wb stelle einrichten`, das es unter Ubuntu nicht gibt); nach ihm ist die Einrichtung der Person erneut angelegt, und `sudo werkbank-pruefen` endet mit rc 0. Als Befehl steht dort auch `wb pruefen`; er startet `werkbank-pruefen` und gibt dieselben Codes.

Aktualisieren, Abbruch, Entfernen und Rückkehr unter Linux. Die IT des Kunden prüft jeden dieser Wege selbst; jeder hat einen Befehl und ein Zeichen für den Erfolg.

- **Update und erste Anmeldung zugleich.** Dazu ist nichts zu tun: Das Paket und die Einrichtung der Person nehmen dieselbe Sperre und laufen nacheinander. Erfolg: `sudo /usr/lib/werkbank/werkbank-nutzer-einrichten --stand` gibt `eingerichtet`, und `journalctl -t werkbank-installation --since today` zeigt bei einem echten Zusammentreffen die Zeile `Sperre der Einrichtung belegt, wartet` oder `nutzer-einrichten: Sperre belegt, wartet`; endet die Anmeldung mit `naechste Anmeldung`, versucht sie es bei der nächsten Anmeldung neu. Beginnt `apt` genau in dem Augenblick, in dem die Einrichtung der ersten Anmeldung läuft, endet es mit `E: Could not get lock /var/lib/dpkg/lock-frontend` (der Halter heißt `dpkg-reconfigur`); das Paket bleibt unverändert und ganz, und derselbe Befehl nach einigen Sekunden gelingt.
- **`werkbank-ca-zulassung` während eines Paketlaufs.** Der Befehl wartet auf dieselbe Sperre wie das Paket und die Einrichtung (höchstens 120 Sekunden; im Journal steht dann `werkbank: ca-zulassung: Sperre belegt, wartet`). Bleibt die Sperre belegt, endet er mit dem Code 75, schreibt nichts, und derselbe Befehl nach dem Ende des Paketlaufs gelingt.
- **Abbruch während der Installation** (Strom weg, `kill`). Der Weg zurück ist `sudo dpkg --configure -a`; ein zweites `sudo apt install ./werkbank_<version>_amd64.deb` tut dasselbe. Erfolg: `dpkg -s werkbank` zeigt `Status: install ok installed`, `--stand` gibt `eingerichtet`, und als die Person gibt `systemctl --user is-active werkbank-stelle werkbank-kern werkbank-bruecke wb-halter` viermal `active`.
- **`remove` oder `purge`, dann sofort wieder installieren.** `sudo apt remove werkbank` lässt die Antwort `werkbank/nutzer` stehen; nach `sudo apt purge werkbank` ist sie weg, und die Zeile aus Schritt 3 muss vor der Installation neu gesetzt werden. Die angemeldete Person muss sich nicht abmelden. Erfolg: dieselben vier Einheiten `active` und `systemctl --user --failed` ohne Zeile. Die Hub-Einheiten der laufenden Sitzungen hält `remove` an. Der Kern lässt höchstens drei Starts in 60 Sekunden zu; wer entfernt und installiert öfter als dreimal in einer Minute, sieht `werkbank-kern.service` als `failed` (`start-limit-hit`), und `systemctl --user reset-failed werkbank-kern.service werkbank-bruecke.service` mit anschließendem `systemctl --user start werkbank-kern.service` behebt es.
- **Zurück zur älteren Fassung, ohne Netz.** `sudo apt install --allow-downgrades ./werkbank_<ältere-version>_amd64.deb`. Das Journal nennt die Rückkehr mit der Zeile `Rueckkehr von Version <neu> auf <alt>, Code 40` (`journalctl -t werkbank-installation --since today`); eine Einheit, die die ältere Fassung nicht kennt, hält das Paket an und schaltet sie ab (`Code 41`). Erfolg: `dpkg -s werkbank` nennt die ältere Version, Kern, Brücke und Halter sind `active`. Ein Ordner `/etc/werkbank/stelle` und die Schlüssel der Stelle bleiben liegen, die ältere Fassung kennt sie nicht; ein `purge` der älteren Fassung lässt `/etc/werkbank/stelle` stehen, die IT löscht ihn mit `sudo rm -r /etc/werkbank/stelle`. Wieder aufwärts geht es mit `sudo apt install ./werkbank_<neue-version>_amd64.deb`.

Offen unter Linux:

- Wie die Copilot CLI auf den Rechner kommt, nennt der Paketvertrag nicht. Schritt 6 setzt sie voraus.
- Unter Linux richtet die Einrichtung bei der ersten Anmeldung die Entscheidungsstelle der Person ein (Paketvertrag, Abschnitt „Die Stelle der Person“); `wb stelle einrichten` ist dafür nicht nötig. Der Nachweis der Person und ihr öffentlicher Schlüssel für Scheine in `halter.json` stehen nach der Einrichtung da. Der Prüfbefehl meldet eine fehlende Stelle unter Linux mit rc 20 und dem Satz `Befehl: sudo dpkg-reconfigure werkbank` (alt: Er las den Zustand der Stelle unter Linux nicht).
- Ruft niemand `sudo` auf (etwa `pkexec`), legt `postinst` keinen Ordner der Person an, und der Prüfbefehl meldet `pruef.nutzerordner_fehlt`. Eine Anleitung für diesen Fall gibt es nicht.

## 2. Windows

Ausgangslage: Windows x64, ein Konto mit Administratorrecht, die Datei `wb-<version>-windows-x64.msi`. Die Installation braucht kein Netz, kein WSL, kein Python und kein Node.

1. **Installieren.** In einer Eingabeaufforderung mit Administratorrecht:

   ```bat
   msiexec /i wb-<version>-windows-x64.msi /qn /l*v wb-install.log
   ```

   `msiexec` liefert nur die Codes des Windows Installer (etwa 0, 3010 oder 1603). Als letzte Handlung ruft die MSI `wb pruefen` und schreibt dessen Zeilen in das Protokoll `wb-install.log`. Dieses Ergebnis ändert den Rückgabewert von `msiexec` nicht.

Nach der MSI folgt die Einrichtung als feste Folge. Jeder Schritt nennt den Befehl, das erwartete Ergebnis und einen Prüfschritt. Alle Befehle laufen in einer Eingabeaufforderung mit Administratorrecht, außer wo der Schritt etwas anderes sagt. Ohne Administratorrecht endet jeder schreibende Befehl mit `wb.nicht_erhoeht` (rc 77). Die Quellen sind der Paketvertrag `rust/spec/paket/README.md` (Abschnitte „Halter einrichten“, „Laufordner einer Person“, Teil „wb vorgabe“, „Gemeinsam: Prüfbefehl“) und der Vertrag `rust/spec/regelebenen/README.md`, Abschnitt 15.12.4. Die erwarteten Zeilen von `wb pruefen` zwischen den Schritten sind aus diesen Verträgen hergeleitet und nicht gemessen.

2. **Stand nach der MSI prüfen.**

   ```bat
   wb pruefen
   ```

   Erwartet (hergeleitet): rc 20. Solange es für die aufrufende Person noch keinen Laufordner gibt, stehen dort vier Hinweiszeilen: `pruef.halter_noch_nicht_anwendbar`, `pruef.wfp_noch_nicht_anwendbar`, `pruef.einstellungen_noch_nicht_anwendbar` und `pruef.vault_noch_nicht_anwendbar`. Jede Zeile hat die Form `<code>: <satz>`; sie sind Hinweise und keine Befunde. Eine Zeile `pruef.paketstand_…` oder `pruef.laufzeit_…`, `pruef.halter_fehlt`, `pruef.halter_konto`, `pruef.halter_gestoppt` oder `pruef.wfp_dienst_fehlt` ist ein Befund (rc 1) und zeigt einen Fehler des Pakets; dann die MSI reparieren, bevor die Einrichtung weitergeht. Die MSI selbst ruft `wb pruefen` als letzte Handlung auf.

3. **Firmenvorgabe ablegen (wahlweise).** Die Firmenvorgabe ist `%ProgramData%\agent-workbench\admin\firmenvorgabe.json`, eine Einstellungsdatei nach Vertrag 2. Die Datei ist nicht nötig. Einen Schreibbefehl gibt es dafür nicht; die IT legt die Datei von Hand ab und setzt danach Liste und Besitzer mit genau diesen drei Befehlen, je einzeln:

   ```bat
   icacls <datei> /reset
   icacls <datei> /inheritance:r /grant:r *S-1-5-18:F *S-1-5-32-544:F *S-1-5-32-545:RX
   icacls <datei> /setowner *S-1-5-32-544
   ```

   `/grant:r` und `/setowner` in einem Aufruf enden mit rc 87; darum bleiben die Befehle getrennt. Trägt die Datei nur geerbte Einträge, gelten die Werte der Firma nicht.

   Prüfschritt: `wb vorgabe pruefen` zeigt `wb.vorgabe_gut: Die Datei hat die Form ihres Vertrags (firmenvorgabe).`. Ohne Datei zeigt es `wb.vorgabe_fehlt_erlaubt: Die Datei fehlt; sie ist nicht noetig (firmenvorgabe).`; das ist kein Befund. Eine Datei mit falscher Liste ergibt `wb.vorgabe_unsicher`.

4. **Harness eintragen.** `wb laufordner anlegen` braucht `admin\harness.json`. Diese Datei schreibt:

   ```bat
   wb vorgabe setzen harness copilot <programm> --ordner <programmordner>
   ```

   Erlaubte Namen sind `claude`, `copilot`, `pi` und `opencode`. Das Programm liegt in einem der Ordner von `--ordner`, nie in der Installation. Eine neue Datei braucht mindestens ein `--ordner`.

   Erwartet: rc 0 mit `wb.vorgabe_gesetzt: Die Datei ist geschrieben und hat die Form ihres Vertrags (harness).`. Ein Inhalt, der die Form verletzt, endet mit `wb.vorgabe_wert` (rc 65), und nichts ist geschrieben.

   Prüfschritt: `wb vorgabe pruefen` zeigt `wb.vorgabe_gut: Die Datei hat die Form ihres Vertrags (harness).`.

5. **Erste Anmeldung der Person.** Jede Person, die mit der Werkbank arbeitet, meldet sich einmal am Rechner an. Ohne ihr Profil endet Schritt 7 mit `wb.profil_fehlt` (rc 69).

6. **Halter einrichten.** Für jede Person:

   ```bat
   wb halter einrichten <konto>
   ```

   `<konto>` ist ein Kontoname oder eine SID. Der Befehl trägt die Person in `halter.json` ein und startet `wb-halter` und `wb-modellweg` neu. Ziele und Pfade kommen aus der Vorlage des Pakets; niemand gibt sie ein.

   Erwartet: rc 0 mit `wb.halter_eingerichtet: Die Person ist im Halter eingetragen; beide Dienste laufen.`, beim zweiten Aufruf `wb.halter_bestand: Die Person war im Halter schon eingetragen; beide Dienste laufen.`. Endet der Neustart eines Dienstes mit `wb.dienst_halter` oder `wb.dienst_modellweg`, bleibt `halter.json` geschrieben; derselbe Befehl noch einmal startet die Dienste erneut.

   Prüfschritt: `wb vorgabe pruefen` zeigt `wb.vorgabe_gut: Die Datei hat die Form ihres Vertrags (halter).`. Danach läuft der Halter mit einer Person; steht noch kein Laufordner da, bleibt `pruef.halter_noch_nicht_anwendbar` ein Hinweis (hergeleitet).

7. **Laufordner anlegen.** Für jede Person:

   ```bat
   wb laufordner anlegen <konto> --projektwurzel <pfad>
   ```

   Bis zu 16 Projektwurzeln sind erlaubt, je mit eigenem `--projektwurzel`. Der Befehl legt `lauf.json`, `einschluss.json`, `vorgabe.json` und die Startdatei `kern.json` der Person an, dazu ihren Protokollordner.

   Erwartet: rc 0 mit `wb.laufordner_angelegt: Der Laufordner der Person ist angelegt.`, danach je Elternordner einer Projektwurzel eine Zeile `wb.elternordner_gesetzt: <pfad>` oder `wb.elternordner_bestand: <pfad>`. Besteht der Laufordner schon, endet der Befehl mit `wb.laufordner_besteht` (rc 73).

   Prüfschritt: `wb vorgabe pruefen <konto>` endet mit rc 0 und der Schlusszeile `wb.vorgabe_gruen: Jede Datei ist gut.`, wenn `harness`, `halter`, `lauf`, `vorgabe` und `einschluss` gut sind.

8. **Route `lokal` und Schlüsseldatei setzen (nur für ein Modell der Firma).** Erst die Route, dann ihr Schlüssel; der zweite Befehl verlangt eine lokale Route in `vorgabe.json` der Person:

   ```bat
   wb vorgabe setzen route-lokal <konto> --ziel <url> --modell <name>
   wb vorgabe setzen schluessel <konto> lokal <datei>
   ```

   `<url>` hat Schema `http` oder `https`, Host, Port und `/v1` am Ende. `<datei>` liegt im Profil der Person, gehört der Person und erlaubt nur ihr Lesen und Schreiben und `SYSTEM` vollen Zugriff (die vier Befehle mit `icacls` stehen im Paketvertrag, Teil „wb vorgabe“). Auch ein Modellserver ohne Schlüssel braucht eine solche Datei.

   Erwartet: je rc 0 mit `wb.vorgabe_gesetzt`. Der zweite Befehl öffnet die Schlüsseldatei nicht; eine fehlende oder falsch eingerichtete Datei zeigt sich erst beim Start einer Sitzung.

   Prüfschritt: `wb vorgabe zeigen <konto>` zeigt `vorgabe.routen[<i>].ziel` und `vorgabe.routen[<i>].modell` mit den gesetzten Werten. Den Schlüssel zeigt der Befehl nie.

9. **Neu anmelden.** Die Person meldet sich neu an. Mit der Anmeldung startet ihr Kern-Dienst.

10. **Prüfen.**

   ```bat
   wb pruefen
   ```

   Erwartet vor der ersten Sitzung (Erwartung des Paketvertrags, nicht gemessen): rc 20 mit dem Hinweis `pruef.wfp_noch_nicht_anwendbar: Noch kein Agentencontainer; die Sperren prueft diese Pruefung ab dem ersten Projekt.`. Ohne Agentencontainer nennt die Filterplattform keinen Container, und `wfp` ist dann ein Hinweis und kein Befund. rc 20 ist hier kein Fehlschlag.

   Erwartet nach der ersten Sitzung (Erwartung des Paketvertrags, nicht gemessen): rc 0 mit `pruef.wfp_grenze: Ein einzelnes Projekt ohne jede Sperre erkennt diese Pruefung nicht.` als Hinweis und der letzten Zeile `pruef.ok: Alle 6 Pruefungen bestanden.`. Der Hinweis zählt nicht als Befund.

Offen unter Windows:

- Dass `wb pruefen` nach diesen Schritten mit rc 0 endet, ist im Paketvertrag eine Erwartung, nicht gemessen.
- Keine Zeile dieser Folge ist auf einem Windows-Rechner gemessen. Die Zeilen von `wb pruefen` zwischen den Schritten sind aus den Verträgen hergeleitet.
- Ein schreibender Befehl für die Firmenvorgabe unter Windows fehlt; `setzen` für `firmenvorgabe` ist im Paketvertrag offen.
- Ob `wb stelle einrichten` unter Windows weiter mit `wb.baustein_fehlt` endet, obwohl die MSI einen Dienst `wb-stelle` einträgt, ist nicht geklärt.
- Die Prüfung `wfp` ist ein Hinweis (`noch_nicht_anwendbar`), solange noch kein Projekt besteht, und immer `nicht_pruefbar`, wenn eine Person ohne Administratorrecht aufruft. `einstellungen` und `vault` prüfen dagegen die Dateien der aufrufenden Person. Welcher Aufruf beides erfüllt, nennt der Paketvertrag nicht.
- Den Teil des Kern-Dienstes, der das Argument `--startdatei-der-person` auswertet, baut laut Paketvertrag die Dienstseite. Ob er in diesem Stand gebaut ist, sagt der Paketvertrag nicht.
- Wer den Vault-Ordner der Person anlegt, den `lauf.json` nennt, nennt der Paketvertrag nicht.
- Der Prüfbefehl liest unter Windows die Zahl der Konten und den Zustand der Stelle noch nicht; rc 20 wegen der fehlenden Stelle kommt dort nicht. `wb stelle einrichten` endet unter Windows mit rc 69 und `wb.baustein_fehlt`; die Stelle selbst läuft dort als Dienst `wb-stelle`.
- Wie die IT die MSI vor der Installation prüft, nennt der Paketvertrag nicht. Er nennt nur die Authenticode-Signatur mit `signtool` beim Bau.

<!-- vom Bauvorgang angefuegt -->
> Hinweis: Dieser Text nennt Werkzeuge, die in diesem Klon nicht liegen: `pi` `wb-stelle`.
> Sie gehoeren zum Setup der Maschine, aus der dieser Baum stammt; hier fehlen
> sie mit Absicht. Wer sie braucht, schreibt sich seine eigenen.
> *Named here, not shipped here.*
