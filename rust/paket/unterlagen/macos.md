# macOS: Installation, erster Start und Entfernen

Diese Anleitung gilt für das Paket `werkbank-<version>-macos-arm64.pkg` (Apple Silicon). Das Paket ist nicht signiert und nicht von Apple geprüft. Darum zeigt macOS beim ersten Öffnen eine Warnung; der Abschnitt 2 nennt sie und den Weg daran vorbei.

Die Quelle jeder Angabe ist der Vertrag `rust/spec/paket/macos/README.md` (Teil C2). Was dort offen ist, steht hier im Abschnitt 7.

Ausgangslage: ein Mac mit Apple Silicon, ein Konto mit Administratorrechten und `sudo`, die Datei `werkbank-<version>-macos-arm64.pkg` und die 64 Hexzeichen ihrer Prüfsumme. Die Prüfsumme kommt auf einem zweiten Weg, nicht aus demselben Ordner wie das Paket. Die Installation braucht kein Netz und fragt nichts; nur `sudo` fragt nach dem Kennwort.

## 1. Prüfsumme vergleichen

```sh
shasum -a 256 werkbank-<version>-macos-arm64.pkg
```

Die Ausgabe muss genau die 64 Zeichen vom zweiten Weg zeigen. Sind sie nicht gleich, installiere nichts.

## 2. Die Warnung beim ersten Start

macOS zeigt beim Doppelklick auf dieses Paket eine Warnung, weil es weder signiert noch von Apple geprüft ist. Das ist hier erwartet; installiere nicht per Doppelklick. Vergleiche zuerst die Prüfsumme: `shasum -a 256 werkbank-<version>-macos-arm64.pkg` muss genau den Wert aus dieser Anleitung ergeben. Ist sie gleich, installiere im Terminal mit `sudo installer -pkg werkbank-<version>-macos-arm64.pkg -target /`. Ist sie nicht gleich, installiere nichts.

Hintergrund: Gatekeeper prüft nur Dateien mit dem Attribut `com.apple.quarantine`, also Dateien, die über einen Browser oder ein Netz auf den Mac kamen. `installer -pkg … -target /` als root installiert auch ein unsigniertes Paket mit diesem Attribut. Unter macOS 26.5 öffnete der Doppelklick den Installer gar nicht. Der Weg über „Trotzdem öffnen“ in „Datenschutz & Sicherheit“ ist darum kein Weg dieser Anleitung; ob er unter der neuesten macOS-Fassung geht, ist nicht gemessen (Abschnitt 7). Seit macOS 15 gibt es außerdem den Weg über Ctrl-Klick und „Öffnen“ nicht mehr.

## 3. Installieren

```sh
sudo installer -pkg werkbank-<version>-macos-arm64.pkg -target /
```

Rückgabe 0 heißt: installiert. Das Paket legt an:

- die Programme unter `/Library/Werkbank/bin` und `/Library/Werkbank/lib` (Eigentümer `root:wheel`, für andere nicht schreibbar);
- das Dienstkonto `_wbhalter` mit gleichnamiger Gruppe und die Gruppe `_wbnutzer`; beide Konten sind versteckt, haben keine Anmeldeshell und kein Kennwort;
- den Dienst `werkbank.halter` in `/Library/LaunchDaemons`;
- `/Library/Werkbank/etc/halter.json`, den Ordner `/private/var/db/werkbank` und für die Person an der Konsole einen eigenen Dienst `werkbank.dienst.<uid>` mit eigenem Ordner.

Das Paket schreibt nie in das Heim einer Person, in einen Schlüsselbund oder in die Systemeinstellungen. Der Ordner `/Library/Werkbank/bin` steht über `/etc/paths.d/werkbank` im Pfad, so dass `werkbank-pruefen` nach dem nächsten Öffnen des Terminals ohne Pfad läuft.

Besteht schon ein Konto oder eine Gruppe `_wbhalter` oder `_wbnutzer` in anderer Form (zum Beispiel mit Anmeldeshell), bricht die Installation vor dem Entpacken mit Code 24 ab, und nichts ist verändert. Die Zeile im Protokoll lautet `werkbank: Konto oder Gruppe _wb* besteht in fremder Form, Code 24`. Ein fremdes Konto dieses Namens übernimmt das Paket nie.

Eine Aktualisierung ist derselbe Befehl mit dem neuen Paket. Die Ablage und die Konten bleiben, die Dienste starten neu.

## 4. Hintergrundobjekte

Nach der Installation meldet macOS neue Hintergrundobjekte der Werkbank; das ist erwartet, schalte sie in den Systemeinstellungen nicht aus.

Für eine Verwaltung (MDM) gibt es eine Regel, die die Meldung vorab freigibt: die Regelart `LabelPrefix` mit dem Wert `werkbank.`. Alle Dienste des Pakets tragen ein Label, das so beginnt. Ob die Meldung eine Eingabe verlangt und ob eine Person ohne Adminrechte die Dienste dort abschalten kann, ist nicht gemessen (Abschnitt 7).

Ein verwaltetes Gerät kann ein Paket ohne Developer-ID ablehnen. Ob die Geräte der Firma verwaltet sind, ist offen. Über MDM installiert die IT das Paket als root, wie `installer -pkg`.

## 5. Person eintragen und prüfen

Die Person an der Konsole bei der Installation (uid 501 oder größer) trägt das Paket selbst ein. Läuft die Installation ohne angemeldete Person (Anmeldefenster, Installation über MDM), bleibt die Liste leer. Dann trägt ein Administrator die Person später ein:

```sh
sudo werkbank-einrichten --person <kurzname>
```

Danach prüft `werkbank-pruefen` den Stand. Die Prüfung `ablage` fragt den Halter, ob der Anmeldeschlüssel der Person vorhanden ist; sie liest seinen Wert nie.

## 6. Entfernen

```sh
sudo /Library/Werkbank/bin/werkbank-entfernen
```

Der Befehl hält die Dienste an, löscht die Plists, jede Datei des Pakets, die leeren Ordner unter `/Library/Werkbank` und `/Library/Werkbank/etc` und vergisst den Beleg des Installers (`pkgutil --forget werkbank.paket`). Die Ablage unter `/private/var/db/werkbank` und die Konten bleiben, weil die Ablage dem Konto gehört.

```sh
sudo /Library/Werkbank/bin/werkbank-entfernen --purge
```

Mit `--purge` überschreibt und löscht der Befehl zusätzlich jede Datei unter `/private/var/db/werkbank/halter/geheim`, löscht die Ablage und danach das Konto `_wbhalter` und die Gruppen. Das Konto und die Gruppen bleiben, wenn noch ein Prozess von `_wbhalter` läuft oder auf einem lokalen Volume eine Datei mit der uid oder gid dieser Konten liegt. Dann steht im Protokoll `werkbank: Konto _wbhalter und Gruppen bleiben, Code 23`; entferne die Reste und rufe `--purge` erneut auf.

## 7. Offen (nicht gemessen)

- Ob „Trotzdem öffnen“ das Paket unter der neuesten macOS-Fassung freigibt, und der genaue Wortlaut der Warnung (Außentest AP-4).
- Ob die Meldung der Hintergrundobjekte eine Eingabe verlangt (Außentest AP-5).
- Der Lauf der Installation, der Aktualisierung und des Entfernens in einer frischen macOS-Gast-VM (Außentests AP-1 bis AP-7). Bis dahin ist nur der Bau und das Verhalten der Skripte gegen Attrappen der Systemwerkzeuge geprüft.
