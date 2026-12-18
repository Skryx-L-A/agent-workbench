# Vertrag `dienst`, Teil macOS Schritt II: launchd-Dienste (Fassung 2, Entwurf)

Stand 04.12.2026. Anforderung A147 (launchd-Dienste in `/Library/LaunchDaemons`, `root:wheel` 0644, `KeepAlive`, Ordner mit festen
Rechten, Start ohne Anmeldung, Neustart nach Ausfall, Wechsel der Person, Hintergrundobjekte), dazu A149 (Socketpfade) und die
Schnittstelle zum Wächteramt aus A142. Der Vertrag `dienst` (`rust/spec/VERTRAEGE.md`) regelt das Programm `wb-dienst`; dieser Teil regelt nur,
wie macOS es und den Halter als Dienst startet. Abschnitt 11 von `rust/spec/VERTRAEGE.md` („Benutzerdienst“, `systemd --user`) gilt unter macOS
in dieser Form: `wb-dienst` läuft weiter als die Person und nie als root, aber gestartet vom System-launchd mit `UserName` der Person
(Abschnitt „Plists“), nicht als LaunchAgent.

Der Vertrag steht vor dem Code. Alle Fälle sind heute rot, weil es kein macOS-Paket gibt. „Gemessen“ nennt eine Messung mit Befehl.

## Dateien

| Datei | Zweck |
|---|---|
| `README.md` | dieser Vertragstext |
| `faelle/<name>.json` | Eingabe; der Name beginnt mit `macos-plist-` oder `macos-ordner-` |
| `erwartet/<name>.json` | `{"gueltig": true}` oder `{"gueltig": false, "code": "dienst.<code>"}` |
| `bau-faelle.py` | erzeugt `faelle/` und `erwartet/`; die Erwartungen stehen dort von Hand |
| `pruefen.py` | prüft Paarung, strenges JSON-Lesen, jeden Fall gegen die Referenz in derselben Datei und die Deckung der Codes |

Die Fälle von `wb-dienst` selbst liegen in `rust/crates/dienst/tests/`; dieser Teil fügt dort nichts hinzu.

## Entscheidungen

1. **Alle Dienste sind LaunchDaemons** im System-Bereich (`/Library/LaunchDaemons`, `launchd.plist(5)`: „System-wide daemons provided by
   the administrator“). Es gibt keinen LaunchAgent. Grund: Die Dienste starten ohne Anmeldung (A147), und ein Agent der Person liefe nur
   in ihrer Sitzung.
2. **Zwei Arten:** `werkbank.halter` (einmal je Mac, unter `_wbhalter`, `../../halter/macos/README.md`) und `werkbank.dienst.<uid>` (einmal
   je Person aus `konten`, unter der Person). Alle Labels beginnen mit `werkbank.` (Regel `LabelPrefix` für MDM, Paket-Teil
   `../../paket/macos/README.md`, „Hintergrundobjekte“).
3. **Wächteramt im Dienst** (`macos-einschluss`, „Prozessende“: Wächter und Dienst sind ein Prozess, launchd-Dienst mit `KeepAlive`). Darum
   hat jede Person einen eigenen `wb-dienst`, und der Wechsel der Person berührt die Dienste der anderen nicht.
4. **Kein Geheimnis in einer Plist.** Keine Plist hat `EnvironmentVariables`. Die Startdatei von `wb-dienst` (DI1) trägt kein Geheimnis.

## Plists (Form `plist`)

Jede Plist liegt unter `/Library/LaunchDaemons/<Label>.plist`, ist eine gewöhnliche Datei (kein Verweis), gehört `root:wheel` und hat genau
0644. Grund: launchd lädt eine Plist im System-Bereich nur von root (hergeleitet), und eine für andere schreibbare Plist ließe jeden ein
Programm als `_wbhalter` oder als eine andere Person starten. Die Plist des Halters kommt aus der Nutzlast des Pakets, die Plist je Person
schreibt `postinstall` aus der Vorlage `/Library/Werkbank/share/werkbank.dienst.plist.vorlage`.

Erlaubt sind genau diese Schlüssel; jeder andere ist ein Verstoß (`dienst.plist_schluessel`):

| Schlüssel | `werkbank.halter` | `werkbank.dienst.<uid>` | Grund |
|---|---|---|---|
| `Label` | `werkbank.halter` | `werkbank.dienst.<uid>`, `<uid>` dezimal ohne führende Null, 501 oder größer | Label gleich Dateiname |
| `UserName` | `_wbhalter` | Kurzname der Person, deren uid im Label steht und in `konten` ist | A144; Person nie root |
| `GroupName` | `_wbhalter` | fehlt (Hauptgruppe der Person) | |
| `InitGroups` | `false` | `true` oder fehlt (Vorgabe `true`, `launchd.plist(5)`) | Der Halter hält keine Ergänzungsgruppe (Halter-Teil, Schritt 0a); der Dienst braucht `_wbnutzer` für den Socket des Halters |
| `ProgramArguments` | genau `["/Library/Werkbank/lib/werkbank-halter"]` | genau `["/Library/Werkbank/lib/wb-dienst", "/Library/Werkbank/etc/dienst-<uid>.json"]` | Aufruf nach Halter-Vertrag Schritt 1 und `rust/spec/VERTRAEGE.md` Abschnitt 2 |
| `RunAtLoad` | `true` | `true` | Start beim Laden, ohne Anmeldung |
| `KeepAlive` | `true` | `true` | A147; ein Wörterbuch mit Bedingungen ist nicht erlaubt |
| `ThrottleInterval` | `5` | `5` | Vorgabe von launchd sind 10 s („jobs will not be spawned more than once every 10 seconds“); A147 verlangt den Neustart binnen 10 s |
| `ExitTimeOut` | `10` | `15` | Der Wächter hat eine Frist von 5 s (`macos-einschluss`); der Dienst braucht sie beim Beenden ganz |
| `Umask` | `63` (0077) | `63` (0077) | Dateien der Dienste nur für ihr Konto |
| `ProcessType` | `Standard` | `Interactive` | „If left unspecified, the system will apply light resource limits … throttling its CPU usage“; der Dienst trägt die Läufe der Person (D3) |

Nicht erlaubt sind unter anderem `EnvironmentVariables` (Geheimnis in der Umgebung), `Program`, `Sockets`, `MachServices`,
`inetdCompatibility`, `StandardOutPath`, `StandardErrorPath` (Zeilen gehen ins Unified Log), `WorkingDirectory`, `SessionCreate`,
`LimitLoadToSessionType`, `WatchPaths`, `QueueDirectories`, `StartInterval`, `StartCalendarInterval`, `LaunchOnlyOnce`, `Debug` und
`AbandonProcessGroup`. Den letzten nennt der Vertrag eigens: „When a job dies, launchd kills any remaining processes with the same process
group ID as the job. Setting this key to true disables that behavior.“ (`launchd.plist(5)`). Ohne ihn räumt launchd beim Tod des Dienstes
wenigstens die Prozessgruppe; den Rest räumt der Wächter beim nächsten Start (`macos-einschluss`, M16).

Prüfreihenfolge (der erste Verstoß zählt; `werkbank-pruefen` und die Gegenprobe des Pakets prüfen gleich):

| Stufe | Code | Verletzung |
|---|---|---|
| 1 | `dienst.plist_form` | der Inhalt ist keine Plist im XML-Format, die Wurzel ist kein Wörterbuch, oder ein Wert hat den falschen Typ |
| 2 | `dienst.plist_ort` | das Label hat keine der zwei Formen, oder der Pfad ist nicht `/Library/LaunchDaemons/<Label>.plist` |
| 3 | `dienst.plist_rechte` | keine gewöhnliche Datei, nicht `root:wheel`, oder nicht genau 0644 |
| 4 | `dienst.plist_schluessel` | ein Schlüssel außerhalb der Tabelle |
| 5 | `dienst.plist_konto` | `UserName`, `GroupName` oder `InitGroups` weicht ab; die uid des Labels ist nicht in `konten` |
| 6 | `dienst.plist_programm` | `ProgramArguments` weicht ab |
| 7 | `dienst.plist_start` | `RunAtLoad`, `KeepAlive`, `ThrottleInterval`, `ExitTimeOut`, `Umask` oder `ProcessType` weicht ab oder fehlt |

`plutil -lint` meldet eine solche Plist des Halters als `OK` (gemessen am 04.12.2026 an einer Testdatei im eigenen Ordner).

## Ordner (Form `ordner`)

Die Ordner und Dateien, die das Paket für die Dienste anlegt. Alle Pfade aufgelöst (A149).

| Pfad | Typ | Eigentümer | Gruppe | Modus |
|---|---|---|---|---|
| `/Library/Werkbank/etc` | Ordner | `root` | `wheel` | 0755 |
| `/Library/Werkbank/etc/halter.json` | Datei | `root` | `wheel` | 0644 |
| `/Library/Werkbank/etc/dienst-<uid>.json` (je Person) | Datei | `root` | `wheel` | 0644 |
| `/private/var/db/werkbank` | Ordner | `root` | `wheel` | 0755 |
| `/private/var/db/werkbank/halter` | Ordner | `_wbhalter` | `_wbhalter` | 0700 |
| `/private/var/db/werkbank/halter-socket` | Ordner | `_wbhalter` | `_wbnutzer` | 0750 |
| `/private/var/db/werkbank/dienst` | Ordner | `root` | `wheel` | 0755 |
| `/private/var/db/werkbank/dienst/<uid>` (je Person) | Ordner | die Person | Hauptgruppe der Person | 0700 |

- `dienst/<uid>` ist der Ordner `socket.ordner` der Startdatei (DI1, DI2: Besitzer ist der effektive Benutzer, Modus 0700). Der Socketpfad
  `/private/var/db/werkbank/dienst/501/dienst.sock` hat 46 Byte (gezählt); DI1 erlaubt 100, A149 103.
- Die Startdatei `dienst-<uid>.json` gehört root, damit die Person ihren Dienst nicht auf ein anderes Programm lenkt (wie `halter.json` unter
  Linux, Halter-Vertrag 2.3). Sie ist für die Person lesbar; sie trägt kein Geheimnis.
- Den Ordner der Merkmale des Wächters (`macos-einschluss`, „Merkmal des Laufs“) legt der Dienst in seinem Ordner an
  (`dienst/<uid>/merkmal/`); dieser Teil nimmt das an (Annahme D-E1).
- **Merkmal-Ordner, festgeschrieben (Nachtrag 16.12.2026, A147; D6).** alt: die Annahme D-E1 im Punkt davor. neu, als Regel:

  | Pfad | Typ | Eigentümer | Gruppe | Modus | angelegt von |
  |---|---|---|---|---|---|
  | `/private/var/db/werkbank/dienst/<uid>/merkmal` | Ordner | die Person | Hauptgruppe der Person | genau 0700 | `wb-dienst` beim Start, wenn er fehlt |
  | `…/merkmal/<sitzung>` | Ordner je Sitzung | die Person | Hauptgruppe der Person | genau 0700 | `wb-dienst`, exklusiv mit `mkdir`, vor dem Start von „Lauf starten“ |
  | `…/merkmal/<sitzung>/kennung`, `…/merkmal/<sitzung>/gegen` | gewöhnliche Datei, leer | die Person | Hauptgruppe der Person | genau 0400 | `wb-dienst`, mit `O_CREAT \| O_EXCL \| O_NOFOLLOW` |

  1. `<sitzung>` hat die Kennungsform (`^[a-z0-9][a-z0-9._-]{0,63}$`, `macos-einschluss`, Fassung 2, Abschnitt 3.5). Der längste Pfad
     `/private/var/db/werkbank/dienst/<uid>/merkmal/<64 Zeichen>/kennung` hat bei einer uid mit 10 Stellen 123 Byte (gezählt mit `wc -c`); er ist kein Socket,
     die Grenze von 103 Byte gilt für ihn nicht.
  2. `wb-dienst` legt den Ordner der Sitzung an, bevor er „Lauf starten“ startet, und nennt ihn über die Startdatei oder seine
     Konfiguration, nie über die Umgebung (Fassung 2, Abschnitt 8, Annahme `dienst` (3)). „Lauf starten“ prüft ihn in Schritt 6c.
  3. Das Profil eines Laufs gibt nur `file-write-data` auf `kennung` frei und nennt `gegen` nicht (Merkmal, Fassung 2, Abschnitt 4.1).
     Der Modus 0400 sperrt jedes Schreiben zusätzlich; `sandbox_check` fragt nur das Profil, nicht die Rechte der Datei (hergeleitet).
  4. `wb-dienst` löscht den Ordner der Sitzung erst, wenn die Abfrage über alle eigenen Prozesse keinen mit dem Merkmal mehr findet,
     über den Deskriptor von `merkmal` und nach Vergleich von Gerät und Inode (Fassung 2, Abschnitt 3.5, Punkt 3). Beim Start räumt er
     Reste früherer Sitzungen erst nach derselben Abfrage.
  5. Die Ordnertabelle oben (Form `ordner`) führt `merkmal` nicht als Pflicht, weil `wb-dienst` ihn erst beim Start anlegt; ihre Fälle
     ändern sich nicht. `werkbank-pruefen` meldet einen `merkmal` mit anderer Form als `dienst.ordner_rechte` (Vorschlag; ein Fall folgt
     mit dem Bau des Prüfbefehls).
  Grund: Fassung 2 des Einschluss-Vertrags (Abschnitt 8) und der Halter-Teil (Annahme E1) nehmen denselben Ort an; ohne festen Ort
  gäbe es keine Profilzeile für `kennung`.

Codes: `dienst.ordner_fehlt` (ein Eintrag der Tabelle fehlt; je Person aus `konten` die zwei Einträge je Person) vor `dienst.ordner_rechte`
(Typ, Eigentümer, Gruppe oder Modus weicht ab; ein Verweis an einer Stelle der Tabelle zählt hierzu).

## Verhalten (A147)

- **Start ohne Anmeldung.** launchd lädt beide Arten beim Systemstart aus `/Library/LaunchDaemons` (hergeleitet aus `launchd.plist(5)`).
  `wb-dienst` läuft dann ohne Sitzung der Person. Die Läufe der Person starten trotzdem erst, wenn ein Betrachter sie anfordert (Vertrag
  `dienst`, DI12).
- **Neustart nach Ausfall.** `KeepAlive` `true` und `ThrottleInterval` 5. Nach `kill -9` startet launchd den Dienst neu, frühestens 5 s nach
  dem letzten Start (hergeleitet). Der neue `wb-dienst` räumt vor jeder neuen Sitzung die Läufe des alten auf (`macos-einschluss`, M16);
  bis dahin bleiben alte Läufe eingeschlossen, aber leben (dort „Grenze unter macOS“).
- **Kein Lauf ohne Wächter.** Startet `wb-dienst` nicht neu (etwa Exit 2 bei falscher Startdatei), startet launchd ihn alle 5 s wieder, und
  kein neuer Lauf entsteht. Läufe des alten Dienstes leben bis zum ersten erfolgreichen Start weiter (D4).
- **Wechsel der Person.** Jede Person hat ihren eigenen Dienst unter ihrer uid, ihrem Ordner und ihrem Socket. Ein Wechsel (Fast User
  Switching) beendet keinen Dienst, weil keiner an eine Sitzung gebunden ist (hergeleitet). Die zweite Person erreicht den Socket der ersten
  nicht (Ordner 0700, DI2).
- **Hintergrundobjekte.** Paket-Teil, Abschnitt „Hintergrundobjekte“.

## Fälle

```sh
python3 -I rust/spec/dienst/macos/bau-faelle.py   # Fälle neu erzeugen
python3 -I rust/spec/dienst/macos/pruefen.py      # Exit 0 bei 0 Fehlern
```

**Verkettung im Tor `vertraege` (Nachtrag 16.12.2026).** Das Tor startet je Vertragsordner nur `pruefen.py` und `bau-faelle.py` der
obersten Ebene (`rust/gates.sh`, Abschnitt „vertraege gate“). `rust/spec/dienst/` hat keine; die Prüfer dieses Ordners laufen darum
heute im Tor nicht. Regel: Ein neuer oberster `../pruefen.py` lädt `macos/pruefen.py` mit `importlib`, ruft dessen `main()` und gibt
dessen Exit weiter; ein neuer oberster `../bau-faelle.py` ruft `macos/bau-faelle.py`. Beide prüfen sonst nichts. Vorbild ist
`rust/spec/macos-einschluss/pruefen.py`. Die zwei neuen Dateien gehören zum ersten Zug, der sie anlegen darf; dieser Abgleich ändert
nur Text.

Form `plist`: `pfad`, `typ`, `uid`, `gid`, `modus` (Oktal als Text), `inhalt` (XML-Text der Plist), `konten` (Kurzname → uid).
Form `ordner`: `konten` (Kurzname → `uid` und `gid`), `halter_uid`, `nutzer_gid`, `eintraege` (Pfad → `typ`, `uid`, `gid`, `modus`).

## Außentests (Mac-Gast-VM, frisch, zwei Personen P1 und P2 ohne Adminrechte; A150)

Keiner ist gelaufen. Marke: braucht Prüfgerät (Entscheid des Orchestrators, 16.12.2026, E3). Prüfgerät ist ein frischer Klon einer
macOS-VM, Gast 26.x, je Lauf neu und danach gelöscht, mit root und zwei Konten. Gemessen wird zuerst nur unter 26
(`macos-einschluss`, Fassung 2, F2-17).

| Nr | Ausgangslage | Handlung | Erwartet | Gemessen |
|---|---|---|---|---|
| MD1 | Paket installiert, P1 in `konten` | `launchctl print system/werkbank.halter` und `system/werkbank.dienst.<uid P1>` | beide `state = running`, Konto `_wbhalter` und P1 | Ausgabe |
| MD2 | wie MD1 | Neustart der VM, keine Anmeldung; per `ssh` als Administrator MD1 wiederholen | beide laufen | Ausgabe, Zeit seit Start |
| MD3 | wie MD1 | `sudo kill -9` auf jeden Dienst; je 1 s `launchctl print` | neu gestartet binnen 10 s; Läufe des alten Dienstes nach dem ersten neuen Start beendet | Zeiten, Liste der Prozesse mit Merkmal |
| MD4 | P1 angemeldet mit einem Lauf | Wechsel zu P2 über das Menü der schnellen Benutzerumschaltung; P2 sucht den Socket von P1 und listet die Prozesse von P1 | Dienst und Lauf von P1 laufen weiter; `connect` von P2 scheitert | Ausgabe, Fehlercodes |
| MD5 | wie MD1 | `stat` jeder Plist und jedes Ordners der Tabelle | Werte der Tabellen | Ausgabe |
| MD6 | Plist des Dienstes mit Modus 0664 (Gegenprobe) | `launchctl bootstrap system <plist>` | launchd lehnt ab, oder `werkbank-pruefen` meldet `dienst.plist_rechte` | Rückgabe, Ausgabe |

## OPEN

Nachtrag 16.12.2026 (Entscheid des Orchestrators, E4): Die Punkte D2 bis D5 sind entschieden (Entscheid des Orchestrators, 16.12.2026) und tragen keine Marke OPEN mehr. D1 ist nicht
entschieden und bleibt offen. Die Frage F2-9 des Einschluss-Vertrags (Konto des Wächters) beantwortet dieser Teil: `wb-dienst` läuft je Person mit `UserName`
der Person (Option c dort).

- **D1. launchd und unsichere Plists.** Ob launchd eine Plist mit 0664 oder einem anderen Eigentümer als root ablehnt, ist hergeleitet
  (MD6). Bis zur Messung prüft `werkbank-pruefen` die Rechte selbst. Braucht Prüfgerät.
- **D2. Neustartschleife.** `KeepAlive` startet auch nach Exit 2, 74 oder 78 wieder (launchd kennt kein `RestartPreventExitStatus`).
  Vorschlag: so lassen; `werkbank-pruefen` meldet `neustart_schleife` (Paket-Teil, „Prüfbefehl“). Alternative: `KeepAlive` als Wörterbuch
  mit `SuccessfulExit` `false`; dann startet ein Dienst nach Exit 0 nicht neu, das widerspricht A147 nicht, ändert aber das Ende über SIGTERM.
  Entschieden (Entscheid des Orchestrators, 16.12.2026): so lassen und melden.
- **D3. `ProcessType`.** Ob `Interactive` für `wb-dienst` nötig ist und ob die Läufe als Kinder die Grenzen erben, ist nicht gemessen.
  Messvorschlag: derselbe Bau einmal mit `Standard`, einmal mit `Interactive`; ein Lauf mit fester Rechenlast; Laufzeit vergleichen.
  Entschieden (Entscheid des Orchestrators, 16.12.2026): `Interactive`. Die Messung braucht Prüfgerät.
- **D4. Läufe ohne Wächter.** Zwischen dem Tod des Dienstes und seinem ersten erfolgreichen Start leben alte Läufe weiter. Der Vertrag
  `macos-einschluss` führt das als Grenze; ob ein eigener kleiner Daemon unter root die Läufe sofort beendet, ist eine Entscheidung des
  Projekts (dort verworfen mit Grund 2). Entschieden (Entscheid des Orchestrators, 16.12.2026): die Grenze hinnehmen, kein Daemon unter root.
- **D5. Neue Person nach der Installation.** `werkbank-einrichten --person <name>` schreibt Plist, Startdatei und Ordner der Person und
  nimmt sie in `_wbnutzer` auf (Paket-Teil, P3). Entschieden (Entscheid des Orchestrators, 16.12.2026): der
  Befehl als Administrator, ohne Paketneubau. alt: „Die Form dieses Befehls ist nicht festgelegt.“
- **D6. Annahme D-E1: geschlossen am 16.12.2026.** Der Ordner der Merkmale liegt im Ordner des Dienstes und hat die Form aus dem
  Abschnitt „Ordner“, Punkt „Merkmal-Ordner, festgeschrieben“ (A147). alt: „Der Ordner der Merkmale liegt im Ordner des Dienstes. Der
  Vertrag `macos-einschluss` legt das endgültig fest.“ Offen bleibt nur die Messung am Daemon (braucht Prüfgerät).
