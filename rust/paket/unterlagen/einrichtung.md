# Einrichtung

Diese Anleitung führt Schritt für Schritt von einem frischen Rechner zu einer Installation, deren Prüfbefehl mit rc 0 oder rc 20 endet. Sie gilt für Linux (deb für Ubuntu 26.04.1 LTS, x86_64) und Windows (MSI, x64).

Die Quelle jeder Angabe ist der Paketvertrag `rust/spec/paket/README.md`. Das Ziel „rc 0 oder 20“ ist dort Annahme 8 im Abschnitt „Abstimmung mit den anderen Bausteinen“. Was der Vertrag offen lässt, steht hier am Ende jedes Teils als offen.

Der Prüfbefehl endet mit rc 0, wenn er keinen Befund hat; die letzte Zeile ist dann `pruef.ok`. Er endet mit rc 20, wenn er keinen Befund hat, die Entscheidungsstelle aber fehlt und der Rechner mindestens zwei menschliche Konten hat; die einzige Zeile ist dann `pruef.stelle_einrichten`. rc 20 ist kein Fehlschlag. rc 1 heißt: Mindestens ein Befund ist da, und jede Zeile nennt einen. Dann behebt man den genannten Befund und ruft den Prüfbefehl erneut auf. Die Exitcodes stehen vollständig im Betriebshandbuch, Abschnitt 3.

Wie die IT die Firmenvorgabe von Hand ändert, steht im Paketvertrag, Abschnitt „Anleitung für die IT: die Firmenvorgabe von Hand ändern“. Die bekannten Grenzen des Pilots stehen dort im Abschnitt „Anleitung für die IT: bekannte Grenzen im Pilot“.

## 1. Linux

Ausgangslage: Ubuntu 26.04.1 LTS auf x86_64, ein Konto mit `sudo`, die Datei `werkbank_<version>_amd64.deb` und die 64 Hexzeichen ihrer Prüfsumme. Die Prüfsumme kommt auf einem zweiten Weg, nicht aus demselben Ordner wie das deb.

1. **Abhängigkeiten prüfen.** Der Befehl `dpkg -s python3 bubblewrap apparmor ca-certificates systemd libssl3t64` muss alle sechs Pakete als installiert zeigen. Fehlt eines, braucht `apt` im nächsten Schritt ein Netz.

2. **Prüfsumme vergleichen.** Der Vergleich läuft ohne Netz:

   ```sh
   echo "<die 64 Zeichen vom zweiten Weg>  werkbank_<version>_amd64.deb" | sha256sum -c -
   ```

   Die Ausgabe `werkbank_<version>_amd64.deb: OK` mit rc 0 heißt: gleich. `FAILED` mit rc 1 heißt: nicht installieren. `apt` prüft keine Signatur der Datei; darum steht dieser Vergleich vor der Installation.

3. **Installieren.** Als das Konto, das später mit der Werkbank arbeitet:

   ```sh
   sudo apt install ./werkbank_<version>_amd64.deb
   ```

   Die Installation braucht kein Netz und keine Eingabe. `postinst` legt den Ordner `/var/lib/werkbank/<nutzer>/` für das Konto an, das `sudo` aufrief. Es trägt dieses Konto als ersten Admin der Firmenvorgabe ein, wenn noch keine Firmenvorgabe da ist. Es startet den Halter, wenn der Nutzer-Manager des Kontos läuft. Ein Fehler nach dem Entpacken bricht die Installation nicht ab; was fehlt, sagt der Prüfbefehl.

4. **Dienste starten.** Kern-Dienst und Brücke starten mit der nächsten Anmeldung. Wer angemeldet bleibt, startet sie selbst:

   ```sh
   systemctl --user start werkbank-bruecke
   systemctl --user start wb-halter
   ```

   Der erste Befehl startet die Brücke und zieht den Kern-Dienst mit. Der zweite startet den Halter, falls er nicht schon läuft.

5. **Copilot CLI anmelden.** `werkbank-anmelden copilot` meldet die Copilot CLI in einem Wegwerf-Heim an und legt die Anmeldung als `anmeldung.copilot` in die Ablage des Halters. Hält die Copilot CLI schon eine Anmeldung im Heim, übernimmt `werkbank-anmelden copilot --uebernehmen` sie ohne neue Anmeldung.

6. **Gateway und Schlüssel eintragen.** `werkbank-probelauf --ergebnis <heim>/probelauf-ergebnis.json` fragt beim ersten Aufruf nach der Adresse des Modell-Gateways und nach dem Schlüssel der Organisation. Der Schlüssel erscheint nie auf dem Bildschirm. Ein zweiter Aufruf fragt nicht erneut; `werkbank-probelauf --neu-einrichten --ergebnis <datei>` fragt wieder.

7. **Prüfen.**

   ```sh
   sudo werkbank-pruefen
   ```

   Erwartet ist rc 0 mit der letzten Zeile `pruef.ok` oder rc 20 mit der Zeile `pruef.stelle_einrichten`.

Offen unter Linux:

- Wie die Copilot CLI auf den Rechner kommt, nennt der Paketvertrag nicht. Schritt 5 setzt sie voraus.
- Den Befehl, der die Entscheidungsstelle unter Linux einrichtet, nennt der Paketvertrag nicht. Annahme 3 nennt nur `wb stelle einrichten`.
- Ruft niemand `sudo` auf (etwa `pkexec`), legt `postinst` keinen Ordner der Person an, und der Prüfbefehl meldet `pruef.nutzerordner_fehlt`. Eine Anleitung für diesen Fall gibt es nicht.

## 2. Windows

Ausgangslage: Windows x64, ein Konto mit Administratorrecht, die Datei `wb-<version>-windows-x64.msi`. Die Installation braucht kein Netz, kein WSL, kein Python und kein Node.

1. **Installieren.** In einer Eingabeaufforderung mit Administratorrecht:

   ```bat
   msiexec /i wb-<version>-windows-x64.msi /qn /l*v wb-install.log
   ```

   `msiexec` liefert nur die Codes des Windows Installer (etwa 0, 3010 oder 1603). Als letzte Handlung ruft die MSI `wb pruefen` und schreibt dessen Zeilen in das Protokoll `wb-install.log`. Dieses Ergebnis ändert den Rückgabewert von `msiexec` nicht.

2. **Erste Anmeldung der Person.** Jede Person, die mit der Werkbank arbeitet, meldet sich einmal am Rechner an. Ohne ihr Profil endet der nächste Schritt mit `wb.profil_fehlt` (rc 69).

3. **Laufordner anlegen.** Für jede Person, mit Administratorrecht:

   ```bat
   wb laufordner anlegen <konto> --projektwurzel <pfad>
   ```

   `<konto>` ist ein Kontoname oder eine SID. Bis zu 16 Projektwurzeln sind erlaubt, je mit eigenem `--projektwurzel`. Der Befehl legt `lauf.json`, `einschluss.json`, `vorgabe.json` und die Startdatei `kern.json` der Person an, dazu ihren Protokollordner. Ohne Administratorrecht endet er mit `wb.nicht_erhoeht` (rc 77).

4. **Halter einrichten.** Für jede Person, mit Administratorrecht:

   ```bat
   wb halter einrichten <konto>
   ```

   Der Befehl trägt die Person in `halter.json` ein und startet beide Dienste neu. Ziele und Pfade kommen aus der Vorlage des Pakets; niemand gibt sie ein.

5. **Neu anmelden.** Die Person meldet sich neu an. Mit der Anmeldung startet ihr Kern-Dienst.

6. **Prüfen.**

   ```bat
   wb pruefen
   ```

   Erwartet ist rc 0 mit der letzten Zeile `pruef.ok`.

Offen unter Windows:

- Dass `wb pruefen` nach diesen Schritten mit rc 0 endet, ist im Paketvertrag eine Erwartung, nicht gemessen.
- Die Prüfung `wfp` ist `nicht_pruefbar`, solange noch kein Projekt besteht, und immer, wenn eine Person ohne Administratorrecht aufruft. `einstellungen` und `vault` prüfen dagegen die Dateien der aufrufenden Person. Welcher Aufruf beides erfüllt, nennt der Paketvertrag nicht.
- Den Teil des Kern-Dienstes, der das Argument `--startdatei-der-person` auswertet, baut laut Paketvertrag die Dienstseite. Ob er in diesem Stand gebaut ist, sagt der Paketvertrag nicht.
- Wer den Vault-Ordner der Person anlegt, den `lauf.json` nennt, nennt der Paketvertrag nicht.
- Der Prüfbefehl liest unter Windows die Zahl der Konten und den Zustand der Stelle noch nicht; rc 20 kommt dort noch nicht. `wb stelle einrichten` endet unter Windows mit rc 69 und `wb.baustein_fehlt`, weil das Programm der Stelle für Windows nicht gebaut wird.
- Wie die IT die MSI vor der Installation prüft, nennt der Paketvertrag nicht. Er nennt nur die Authenticode-Signatur mit `signtool` beim Bau.
