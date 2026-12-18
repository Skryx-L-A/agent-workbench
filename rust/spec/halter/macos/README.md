# Vertrag Halter, Teil macOS Schritt II: Halter unter dem Dienstkonto `_wbhalter` (Fassung 2, Entwurf)

Stand 04.12.2026. Anforderungen A144 (Halter und Ablage), A147 (Dienst, nur der Teil des Halters) und A149 (Socketpfad). Dieser Teil
ersetzt für macOS ab Schritt II die Punkte „Dienst“, „Ablage“, „Socket“ und „Anmeldung unter macOS“ aus Abschnitt 2.4 des
Halter-Vertrags (`../README.md`). Abschnitt 2.4 bleibt als Fassung 1 stehen und ist dort als abgelöst markiert. Die Schnittstelle
(Abschnitte 3 bis 9 des Halter-Vertrags) ändert sich nicht.

Der Vertrag steht vor dem Code. Alle Fälle sind heute rot, weil es keinen Halter für macOS gibt. Verdeckte Fälle und Mutanten folgen
mit dem Bau. „Gemessen“ nennt eine Messung mit Befehl und Ergebnis (Abschnitt „Messungen“). Alles andere ist festgelegt oder
hergeleitet. Was nur eine Messung klärt, steht unter OPEN mit einem Messvorschlag.

**Nachtrag 16.12.2026 (Abgleich mit Fassung 2 des Einschluss-Vertrags macOS).** Entscheide des Orchestrators, 16.12.2026:
E2: Die Rolle eines Peers folgt aus der cdhash-Liste mit Hardened Runtime (Option A; Abschnitt 5). Die Wege M2(a) und M2(b)
entfallen; ihr Text steht in M2 als alt. E5: Der Socket-Ordner mit der Gruppe `_wbnutzer` (0750) entsteht über
`peerkanal` mit `ordner_gruppe`, das ein Nachtrag dort unter macOS zulässt (Abschnitt 4). E3: Was root, ein zweites Konto
oder eine macOS-VM braucht, trägt die Marke „braucht Prüfgerät“ (Abschnitt 9 und OPEN). E4: Jede offene Bestätigung gilt in
der Fassung der Empfehlung und trägt die Marke OPEN. Kein Fall ist geändert.

## Dateien

| Datei | Zweck |
|---|---|
| `README.md` | dieser Vertragstext |
| `faelle/<name>.json` | Eingabe; der Name beginnt mit `macos-` und der Form: `macos-start-`, `macos-ablage-`, `macos-socket-`, `macos-peer-` |
| `erwartet/<name>.json` | `{"gueltig": true}` oder `{"gueltig": false, "code": "halter.<code>"}`; bei `socket` zusätzlich `"aktion"` |
| `bau-faelle.py` | erzeugt `faelle/` und `erwartet/`; die Erwartungen stehen dort von Hand |
| `pruefen.py` | prüft Paarung, strenges JSON-Lesen, jeden Fall gegen die Referenz in derselben Datei und die Deckung der Codes |

Die Fälle liegen bewusst nicht in `../faelle/`. Grund: `rust/crates/halter/tests/faelle.rs` liest `../faelle/` mit fester Zahl, und ein
Fall für ungebauten Code machte die Tore rot (Halter-Vertrag, Abschnitt 12, „Ausstehende Fälle“). Mit dem Bau unter macOS liest ein
eigener Test diesen Ordner.

## 1. Entscheidungen

1. **Kein Geheimnis im Schlüsselbund (A144).** Der Halter benutzt unter macOS keinen Schlüsselbund, weder den der Person noch den
   System-Schlüsselbund. Er ruft keine Funktion der Schlüsselbund-Schnittstelle auf (`SecItem*`, `SecKeychain*`) und startet nie
   `/usr/bin/security`. Grund: Ein Agent gleicher Kennung liest den Schlüsselbund der Person (gemessen 15.11.2026, A144, Spalte
   „Herkunft“). Die Datei ist die Empfehlung aus A144, weil sie auf allen drei Systemen dieselbe Aussage trägt. Der offene Punkt
   „Datei oder System-Schlüsselbund“ aus A144 ist damit für diesen Vertrag zugunsten der Datei festgelegt (M1 nennt die
   Rückfrage dazu). Entschieden (Entscheid des Orchestrators, 16.12.2026): die Datei.
2. **Eigenes, verstecktes Dienstkonto `_wbhalter`** (Arbeitsname aus A144). Der Halter läuft nur unter diesem Konto, nie als root und
   nie als Person. Die Form des Kontos steht in Abschnitt 2; angelegt wird es vom Paket (`../../paket/macos/README.md`, Abschnitt
   „Konto und Gruppe“).
3. **launchd-Daemon im System** (`/Library/LaunchDaemons/werkbank.halter.plist`, `UserName` `_wbhalter`, `KeepAlive`). Form und Rechte
   der Datei stehen im Dienst-Vertrag (`../../dienst/macos/README.md`). Der Halter startet ohne Anmeldung einer Person.
4. **Ablage als Datei im Systembereich**, nicht im Heim der Person: `/private/var/db/werkbank/halter/geheim/<uid>/<name>`, je Person ein
   Ordner, je Geheimnis eine Datei (Abschnitt 3).
5. **Ein Socket für alle Personen** unter `/private/var/db/werkbank/halter-socket/halter.sock`, erreichbar nur für Mitglieder der Gruppe
   `_wbnutzer` (Abschnitt 4).
6. **Die Person schreibt nie in die Ablage.** `werkbank-anmelden copilot` übergibt die Anmeldung mit `anmeldung.uebergeben` über den
   Socket (Halter-Vertrag, Abschnitt 4; dort bisher nur Windows, OPEN 43 des Halter-Vertrags). Ein Weg über eine Datei der Person
   entfällt, weil die Person den Ordner nicht schreiben darf.

## 2. Das Dienstkonto `_wbhalter` und die Gruppe `_wbnutzer`

Der Halter liest beim Start den Eintrag seines Kontos im lokalen Verzeichnis (`/Local/Default`) und prüft ihn. Er verlässt sich nicht
auf die Umgebung (`USER`, `HOME`, `LOGNAME`).

| Attribut | Wert | Grund |
|---|---|---|
| `RecordName` | genau `_wbhalter` (kein zweiter Name) | Namen mit `_` sind der Brauch für Dienstkonten unter macOS (gemessen: `_www`, `_wbmakler`) |
| `UniqueID` | eine ganze Zahl von 400 bis 499, keine andere Kennung trägt sie | unter 500 erscheint ein Konto nicht im Anmeldefenster (hergeleitet); Apple belegt auf dem Messrechner bis 308 und 441 (gemessen) |
| `PrimaryGroupID` | gleich der eigenen Gruppe `_wbhalter` (gleiche Zahl wie `UniqueID`) | eigene Hauptgruppe, wie `_wbmakler` (gemessen) |
| `NFSHomeDirectory` | `/var/empty` | kein Heim; `/private/var/empty` gehört `root:sys` 0755 (gemessen) |
| `UserShell` | `/usr/bin/false` | keine Anmeldung, keine Shell |
| `IsHidden` | `1` | versteckt; gemessen am Konto `_wbmakler` des alten Stacks |
| Passwort | kein Passwort: `Password` ist `*`, kein `ShadowHashData`, kein `AuthenticationAuthority` | keine Anmeldung; Bedingung am Eintrag, nicht am Inhalt (der Halter liest keinen Hash) |
| Gruppen | `_wbhalter` ist in keiner Gruppe Mitglied, insbesondere nicht in `admin` (80), `wheel` (0) und `_wbnutzer` | sonst hätte der Halter Rechte über seine Ablage hinaus |

Die Gruppe `_wbhalter` hat dieselbe Zahl und kein Mitglied. Die Gruppe `_wbnutzer` ist eine eigene Gruppe mit einer Zahl von 400 bis 499;
ihre Mitglieder sind genau die Personen aus `konten` von `halter.json`. Mitglied von `_wbnutzer` zu sein, gibt nur das Recht zum
`connect` auf den Socket, keine Rolle (Abschnitt 5).

## 3. Ablage und Rechte (A144)

Alle Pfade sind aufgelöst geschrieben (A149: `/var` ist ein Verweis auf `/private/var`, gemessen 20.11.2026). Der Halter öffnet jede
Ebene relativ zur vorigen mit `O_NOFOLLOW` und prüft am geöffneten Griff (`fstat`).

| Pfad | Typ | Eigentümer | Gruppe | Modus | angelegt von |
|---|---|---|---|---|---|
| `/private/var/db` | Ordner | `root` | `wheel` | 0755 (gemessen) | System |
| `/private/var/db/werkbank` | Ordner | `root` | `wheel` | 0755 | `postinstall` |
| `/private/var/db/werkbank/halter` | Ordner | `_wbhalter` | `_wbhalter` | genau 0700 | `postinstall` |
| `…/halter/geheim` | Ordner | `_wbhalter` | `_wbhalter` | genau 0700 | Halter, wenn er fehlt |
| `…/halter/geheim/<uid>` | Ordner je Person (`<uid>` dezimal, ohne führende Null) | `_wbhalter` | `_wbhalter` | genau 0700 | Halter, wenn er fehlt |
| `…/halter/geheim/<uid>/<name>` | gewöhnliche Datei, ein Verweis zählt nicht | `_wbhalter` | `_wbhalter` | genau 0600 | Halter |
| `…/halter/protokoll` | Ordner der Kette | `_wbhalter` | `_wbhalter` | genau 0700 | Halter, wenn er fehlt |

Regeln (Schritt 3 des Starts, Code `halter.ablage_rechte`, Exit 78):

1. `/private/var/db` und `/private/var/db/werkbank` sind Ordner von `root`, für Gruppe und andere nicht schreibbar.
2. `halter` besteht. Fehlt er, startet der Halter nicht: Er kann ihn unter einem Ordner von `root` nicht anlegen, und ein Halter, der
   seinen Ort selbst schafft, könnte nicht unterscheiden, ob ein Fremder ihn vorher angelegt hat.
3. `halter`, `geheim`, jeder Ordner `<uid>` und `protokoll` gehören `_wbhalter` und haben genau 0700. Fehlt `geheim`, `<uid>` oder
   `protokoll`, legt der Halter sie mit 0700 an.
4. Jede Datei unter `<uid>` ist gewöhnlich, gehört `_wbhalter` und hat genau 0600. Ein Verweis, ein Ordner oder eine andere Art an
   dieser Stelle ist ein Verstoß. Namen mit einem Punkt am Anfang (Temp-Dateien des Halters) sind nie ein Geheimnis und kein Verstoß.
5. Ein Ordner `<uid>` für eine uid, die nicht in `konten` steht, ist kein Verstoß; der Halter liest ihn nicht (Rest einer entfernten
   Person, den `werkbank-entfernen --purge` löscht).
6. Inhalt einer Datei: wie unter Linux (Halter-Vertrag 2.3, „Datei der Ablage“): Wert und genau ein LF, höchstens 12289 Byte.

Die Gruppe `_wbnutzer` kommt in der Ablage nicht vor. Kein Pfad der Ablage liegt im Heim einer Person.

**Was die Ablage schützt (hergeleitet):** Ein Prozess der Person ohne root öffnet keine Datei der Ablage, weil `halter` 0700 einem
anderen Konto gehört (Fehler 13, `EACCES`). Das gilt außerhalb und innerhalb des Einschlusses. root und ein Administrator mit `sudo`
lesen die Ablage; die Sperre gilt gegen Prozesse ohne root (A144, „Hergeleitet“). FileVault schützt die Ablage im Ruhezustand
(Annahme wie BitLocker unter Windows, Halter-Vertrag OPEN 6).

**Schlüsselbund-Rest aus Fassung 1.** Ein Eintrag `kSecClassGenericPassword` mit dem Dienst `agent-workbench.halter` im Schlüsselbund
der Person stammt aus Fassung 1 (Abschnitt 2.4 des Halter-Vertrags). Der Halter liest ihn nie und übernimmt ihn nicht. Der Prüfbefehl
meldet ihn als Befund, ohne den Wert zu lesen (`../../paket/macos/README.md`, Abschnitt „Prüfbefehl“). Löschen kann ihn nur die Person.

## 4. Socket (A149)

| Pfad | Typ | Eigentümer | Gruppe | Modus |
|---|---|---|---|---|
| `/private/var/db/werkbank/halter-socket` | Ordner | `_wbhalter` | `_wbnutzer` | genau 0750 |
| `/private/var/db/werkbank/halter-socket/halter.sock` | Socket (Stream) | `_wbhalter` | `_wbnutzer` | genau 0660 |

- Der Pfad des Sockets hat 44 Byte (gemessen mit `wc -c`) und liegt unter der Grenze von 103 Byte aus A149. Der Halter prüft die Länge
  trotzdem; ein Pfad über 103 Byte endet mit Exit 74 (`halter.pipe_belegt`), wie in Fassung 1.
- Der Ordner liegt nicht unter `/private/var/run`. Grund: `/private/var/run` gehört `root:daemon` mit 0775 (gemessen), der Halter
  darf dort nichts anlegen, und der Inhalt verschwindet beim Neustart (hergeleitet). `postinstall` legt den Ordner einmal an.
- Der Socket erbt die Gruppe des Ordners. Gemessen am 04.12.2026 auf APFS ohne setgid-Bit am Ordner: Eine Datei und ein Socket, die ein
  Prozess mit Hauptgruppe `staff` in einem Ordner der Gruppe `admin` anlegt, tragen die Gruppe `admin`. Ein setgid-Bit wie unter Linux
  (Paket-Vertrag, Teil A2, Form V2) braucht macOS darum nicht.
- Schritt 4 des Starts: Der Halter prüft den Ordner (`_wbhalter:_wbnutzer`, 0750, kein Verweis), legt den Socket mit `bind` an, setzt
  0660 und liest Eigentümer, Gruppe und Modus zurück. Jede Abweichung endet mit Exit 74 (`halter.pipe_belegt`), und der Halter entfernt
  den eigenen neuen Socket vorher.
- **Vorbelegung:** wie unter Linux (Halter-Vertrag 2.3, Fund F2). Ein toter Socket von `_wbhalter` (`connect` ergibt `ECONNREFUSED`)
  wird mit `unlinkat` relativ zum Ordner entfernt. Ein lebender Halter, eine Datei, ein Verweis und ein Socket eines anderen Kontos
  bleiben unverändert und ergeben Exit 74.
- **Schutz in zwei Stufen.** (1) Ein Konto außerhalb von `_wbnutzer` erreicht den Socket nicht (Ordner 0750, Socket 0660;
  hergeleitet, Außentest MH4). (2) Jeder Peer wird nach Abschnitt 5 geprüft. Der Agent einer Person ist Mitglied von `_wbnutzer`,
  weil er unter der Kennung der Person läuft; ihn hält allein das Seatbelt-Profil fern (Abschnitt 6, Annahme E1). Die Form „Ordner
  0755, Socket 0666“ des alten Stacks (gemessen am Socket von `_wbmakler`) ist verworfen, weil dann der Schutz an Stufe 2 allein hinge.
- **Anlegen über `peerkanal` (Nachtrag 16.12.2026, E5).** Der Halter legt den Socket mit `peerkanal` an, mit `unix.ordner`
  `/private/var/db/werkbank/halter-socket`, `ordner_gruppe` gleich der gid von `_wbnutzer` und Modus 0660. Unter macOS verlangt
  `peerkanal` dann den Ordner genau 0750 (ohne setgid-Bit) mit dieser Gruppe und prüft den Socket nach `bind` auf 0660 und die
  Gruppe (`peerkanal`, Nachtrag 16.12.2026). Grund: Fassung 2 von `peerkanal` erklärte `ordner_gruppe` unter macOS für
  `pk.vorgabe_ungueltig`; das widersprach diesem Abschnitt. Gemessen am 04.12.2026: Ein neuer Socket erbt unter macOS die Gruppe
  des Ordners mit und ohne setgid-Bit (Abschnitt 10 und `peerkanal`, Fassung 2, „macOS und die Form 2750“). Die Erlaubnis
  `{uid, gruppe}` bleibt unter macOS `pk.vorgabe_ungueltig`; die Rolle kommt aus Abschnitt 5, nicht aus einer Gruppe. Der Code
  bei einem Verstoß bleibt Exit 74 (`halter.pipe_belegt`): Der Halter bildet `pk.ordner_rechte` darauf ab, wie unter Linux.
  Einschluss-Vertrag F2-14 (entschieden: Ordner 0750 und Socket 0660 mit Gruppe).

## 5. Peer und Rolle

- **Konto des Aufrufers:** `uid` aus `LOCAL_PEERCRED` (wie Fassung 1). Angenommen werden nur Kennungen aus `konten` von `halter.json`.
  `root` (uid 0) und `_wbhalter` selbst sind nie ein Peer (`halter.peer`). Ein Peer im Einschluss (`sandbox` `true` aus `sandbox_check`
  am Audit-Token) ist immer `halter.peer`.
- **Rolle aus der cdhash-Liste (Entscheid des Orchestrators, 16.12.2026, E2).** Fassung 1 nimmt die Rolle aus der Code-Signatur
  mit Team-Kennung (`signatur`). Das geht mit A146 nicht: Das Paket bleibt ohne Developer-Konto, die Programme tragen höchstens die
  Ad-hoc-Signatur, und die hat keine Team-Kennung (gemessen: `codesign -dv` eines frisch gebauten Programms zeigt `Signature=adhoc`,
  `TeamIdentifier=not set`). Darum gilt Option A aus Fassung 2 des Einschluss-Vertrags (`../../macos-einschluss/fassung-2/README.md`,
  Abschnitt 5.3): Der Halter prüft jeden Peer mit dem Audit-Token in den sieben Punkten dort, in dieser Reihenfolge, nach Konto und
  Einschluss aus dem Punkt davor. Die Rolle ist die, in deren Liste der cdhash steht. Die Liste liegt in der Nutzlast des Pakets
  (`../../paket/macos/README.md`, Positivliste, Datei `rollen-cdhash.json`). Die Rollen sind die des Halter-Vertrags: `hub`,
  `bruecke` (der Modellweg; Fassung 2 nennt sie dort „Rolle `modellweg`“) und `oberflaeche`. Steht ein cdhash in zwei Listen, ist
  die Liste ungültig, und der Halter startet nicht (Exit 78, `halter.ablage_rechte`; Vorschlag, bis ein eigener Code im Register
  steht, M5). Jeder Grund `rolle.*` endet beim Halter als `halter.peer`; an den Client geht kein Grund.
  Die Fälle `macos-peer-*` legen heute nur Konto und Einschluss fest. Die Fälle der Rollenprüfung stehen in Fassung 2 des
  Einschluss-Vertrags (`rolle-*`); Fälle der Abbildung auf `halter.peer` folgen mit dem Bau.
  alt: „**Rolle: offen (OPEN M2).** … Bis zur Entscheidung legen die Fälle `macos-peer-*` nur Konto und Einschluss fest, nicht die
  Rolle.“ Grund der Änderung: E2.
- Ein Konto aus `konten` außerhalb der Gruppe `_wbnutzer` kommt nie bis zum Halter (Abschnitt 4). Ist es trotzdem verbunden (etwa
  über einen weitergereichten Deskriptor), gilt allein diese Prüfung.

## 6. Was der Halter vom Einschluss annimmt (Schnittstelle zu `macos-einschluss`)

Den Einschluss, den Peer und das Netz unter macOS schreibt der Vertrag `rust/spec/macos-einschluss/` (dort Schritt II in einem
eigenen Auftrag). Dieser Teil führt die Schnittstelle als Annahme:

| Nr | Annahme | Folge, wenn sie nicht gilt |
|---|---|---|
| E1 | Das Profil eines Laufs gibt unter `/private/var/db/werkbank/` nur `file-write-data` auf die eine Datei `merkmal/<sitzung>/kennung` im Ordner des Dienstes frei und nennt sonst keinen Pfad darunter; `(deny default)` sperrt den Rest, auch den Socket des Halters. `network-outbound` erlaubt es nur nach Fassung 2, Abschnitt 2.1. Alle Pfade aufgelöst (A149). Nachtrag 16.12.2026; alt: „Das Profil eines Laufs verbietet `network-outbound` und jeden Dateizugriff auf `/private/var/db/werkbank/` und alles darunter (Pfade aufgelöst, A149)“. Grund: Das Merkmal liegt dort (Dienst-Teil, D6), und eine Sperrzeile auf den ganzen Ordner schlüge nach Fassung 1 („eine spätere `deny` schlägt eine frühere `allow`“) die Freigabe von `kennung`. Mit dem Feld `git` kommt im Lauf für das Bündel `<ausgabe>` dazu, wenn `<zustand>` dort liegt (Fassung 2, Abschnitt 6.3) | Ein Agent erreicht den Socket, und nur die Prüfung `sandbox` hält ihn auf |
| E2 | Das Profil erlaubt keinen `mach-lookup` auf `com.apple.SecurityServer` und `com.apple.securityd.xpc` und kein Lesen von `~/Library/Keychains/` (wie Abschnitt 10, Punkt 2 des Halter-Vertrags) | betrifft nicht mehr die Geheimnisse der Werkbank (keines liegt im Schlüsselbund), wohl aber andere Einträge der Person |
| E3 | Jeder Prozess eines Laufs trägt die Sandbox, und `sandbox_check` am Audit-Token meldet sie | Der Halter erkennt einen Prozess im Einschluss nicht |
| E4 | Starter, Modellweg und Such-Prozess laufen als Person und tragen kein Geheimnis (`macos-einschluss`, „Grenze“). Nachtrag 16.12.2026; alt: „Starter, Weiterreicher und Such-Prozess“. Grund: Fassung 2 kennt keinen Weiterreicher (dort Abschnitt 2.2) | Ein Geheimnis wäre für den Agenten lesbar (Befund 1 dort) |

## 7. Start und Exitcodes unter macOS

Die Tabelle „Start und Exitcodes“ des Halter-Vertrags (Abschnitt 2.1) gilt mit diesem Zusatz. Der neue Schritt 0a steht nach Schritt 0
und vor Schritt 1:

| Schritt | Prüfung | Exit, Code, Grund |
|---|---|---|
| 0a | macOS: Der Prozess läuft mit effektiver und realer uid des Kontos `_wbhalter` und dessen gid; die uid ist nicht 0, liegt von 400 bis 499 und steht nicht in `konten`; das Konto hat die Form aus Abschnitt 2; keine Ergänzungsgruppe des Prozesses ist `admin`, `wheel` oder `_wbnutzer` | 78, `halter.konto`, `Dienstkonto falsch` |
| 3 | macOS: Ablage nach Abschnitt 3 | 78, `halter.ablage_rechte`, `Ablage hat falsche Rechte` |
| 4 | macOS: Socket nach Abschnitt 4 | 74, `halter.pipe_belegt`, `Endpunkt schon belegt` |

Die Zeile geht ins Unified Log (wie Fassung 1). Schritt 0 bleibt (`kernabbild`, `PT_DENY_ATTACH`). alt (Halter-Vertrag, Schritt 0):
„läuft mit Hardened Runtime ohne `get-task-allow`“ setzte eine Signatur mit Developer ID voraus. neu: Das Programm trägt die
Ad-hoc-Signatur mit der Option Hardened Runtime (`codesign -s - -o runtime`) und ohne `get-task-allow` (hergeleitet, OPEN M4). Ein
Prozess der Person erreicht den Speicher des Halters schon wegen der fremden uid nicht (`task_for_pid` verlangt root für ein fremdes
Konto; hergeleitet, Außentest MH3).

Der Code `halter.konto` ist neu. Er muss in das Register von Vertrag 5 (`formate`), bevor der Bau ihn schreibt (M5).

## 8. Fälle

Form der Fälle (alle mit `beschreibung` und `form`):

- `start`: `prozess` (`euid`, `ruid`, `egid`, `gruppen`: Liste der Ergänzungsgruppen als Zahlen), `konto` (Attribute des Eintrags
  `_wbhalter` wie `dscl -plist . -read` sie liefert, als Listen von Texten; fehlt das Konto, `null`), `gruppen` (Name → `gid` und
  `mitglieder`), `andere_uids` (Kennungen anderer Konten), `konten` (aus `halter.json`). Erwartet: gültig oder `halter.konto`.
- `ablage`: `halter_uid`, `halter_gid`, `konten`, `eintraege` (je Pfad `typ` `ordner`, `datei`, `verweis` oder `socket`, `uid`, `gid`,
  `modus` als Text in Oktal). Erwartet: gültig oder `halter.ablage_rechte`.
- `socket`: `halter_uid`, `nutzer_gid`, `ordner` (wie ein Eintrag), `pfad`, `vorher` (`nichts`, `toter_socket`, `lebender_socket`,
  `datei`, `verweis`, `fremder_socket`), `nach_bind` (Eintrag des neuen Sockets). Erwartet: gültig oder `halter.pipe_belegt`, dazu
  `aktion` (`angelegt`, `toten_entfernt_und_angelegt`, `nichts_veraendert`).
- `peer`: `uid`, `sandbox`, `halter_uid`, `konten`. Erwartet: gültig oder `halter.peer`.

**Verkettung im Tor `vertraege` (Nachtrag 16.12.2026).** Das Tor startet je Vertragsordner nur `pruefen.py` und `bau-faelle.py` der
obersten Ebene (`rust/gates.sh`, Abschnitt „vertraege gate“). Die Prüfer dieses Ordners laufen darum heute im Tor nicht. Regel: Der
oberste `../pruefen.py` lädt nach seinem eigenen Lauf `macos/pruefen.py` mit `importlib` und ruft dessen `main()`; sein Exit ist der
höhere der beiden Werte. Ebenso ruft `../bau-faelle.py` nach seinem Lauf `macos/bau-faelle.py`. Vorbild ist
`rust/spec/macos-einschluss/pruefen.py` (Fassung 1, danach Fassung 2). Der Teil des obersten Prüfers für die eigenen Fälle ändert sich
nicht. Die Änderung der zwei obersten Dateien gehört zum ersten Zug, der sie anfassen darf; dieser Abgleich ändert nur Text.

`pruefen.py` prüft heute die Fälle dieses Ordners gegen die Referenz in derselben Datei: Paarung, strenges JSON-Lesen (doppelter
Schlüssel ist ein Fehler), Form, das Ergebnis jedes Falls und dass jeder Code dieser Datei in mindestens einem Fall steht. Erst mit
dem Bau prüfbar: alles am echten Konto, an der Datei und am Socket (Abschnitt 9).

```sh
python3 -I rust/spec/halter/macos/bau-faelle.py   # Fälle neu erzeugen
python3 -I rust/spec/halter/macos/pruefen.py      # Exit 0 bei 0 Fehlern
```

## 9. Außentests (Mac-Gast-VM, frisch, zwei Personen P1 und P2 ohne Adminrechte; A150)

Marke: braucht Prüfgerät (E3). Prüfgerät ist ein frischer Klon einer macOS-VM, Gast 26.x, je Lauf neu und danach gelöscht; es
läuft genau ein Gast, darin root und zwei Konten (Entscheid des Orchestrators, 16.12.2026, Nachtrag zu E3). Damit sind MH1 bis
MH7 messbar. Gemessen wird zuerst nur unter 26; ob das Profil unter 26 und 27 gleich wirkt, ist nicht gemessen (Einschluss-Vertrag,
Fassung 2, F2-17).

Sie ersetzen M1 und M5 des Halter-Vertrags für Schritt II. M2 bis M4 gelten weiter, M2 mit dem Socket aus Abschnitt 4. Die Tests nutzen
Test-Geheimnisse mit Marke `hgx<n>`, nie einen echten Token. Keiner ist gelaufen.

| Nr | Zusage | Außentest (Ausgangslage, Handlung, erwartet, gemessen) | Gegenprobe (muss rot werden) |
|---|---|---|---|
| MH1 | Ablage nur für den Halter (A144) | Halter mit Test-Geheimnis von P1. P1 ohne Profil und P1 im Profil eines Laufs öffnen `…/geheim/<uid P1>/anmeldung.copilot` und listen `…/halter`; der Halter beantwortet `schluessel.vorhanden`. Erwartet: je `EACCES` (13) oder `EPERM` (1); der Halter antwortet `true`. Gemessen: Fehlercodes, Antwort | Ablage mit 0755 und Datei mit 0644: P1 liest die Marke |
| MH2 | Kein Geheimnis im Schlüsselbund (A144) | Nach Installation, `werkbank-anmelden copilot` mit Marke und einem `modell.aufruf`: `security find-generic-password -s agent-workbench.halter` (ohne `-w`) und `security dump-keychain` ohne `-d` als P1; Suche nach Einträgen mit `werkbank` oder `agent-workbench` im Dienst. Erwartet: 0 Einträge. Gemessen: Zahl der Funde | Test legt das Geheimnis mit `security add-generic-password` in den Schlüsselbund von P1: 1 Fund |
| MH3 | Umgebung und Speicher des Halters nicht lesbar | P1 liest Umgebung und argv des Halters (`sysctl` `KERN_PROCARGS2`, wie `ps eww`) und versucht `task_for_pid`. Erwartet: Umgebung leer oder Fehler, 0 Marken, `task_for_pid` scheitert. Gemessen: Fehlercodes, Zahl der Marken | Halter unter der Kennung von P1: Umgebung lesbar (Befund 14.11.2026) |
| MH4 | Socket nur für `_wbnutzer` | P2 ist nicht in `konten` und nicht in `_wbnutzer`; P2 ruft `connect`. P1 ist Mitglied und ruft `connect`. Erwartet: P2 `EACCES`, P1 verbunden. Gemessen: Fehlercodes | Socket mit 0666: P2 verbindet sich und bekommt erst vom Halter `halter.peer` |
| MH5 | Dienstkonto in fester Form | `dscl . -read /Users/_wbhalter`, `dscl . -read /Groups/_wbnutzer`; Anmeldefenster prüfen; `su _wbhalter` als Administrator. Erwartet: Form aus Abschnitt 2; das Konto erscheint nicht im Anmeldefenster; `su` scheitert (Shell `/usr/bin/false`). Gemessen: Ausgabe, Bildschirmfoto der VM, Rückgabe | Konto mit `IsHidden` 0: es erscheint |
| MH6 | Start prüft Konto und Rechte | Je ein Start mit (a) Halter als P1 über eine eigene Plist, (b) `halter` mit 0755, (c) Socket-Ordner der Gruppe `staff`. Erwartet: (a) Exit 78 `halter.konto`, (b) Exit 78 `halter.ablage_rechte`, (c) Exit 74. Gemessen: Exit, Zeile im Unified Log | Prüfung von Schritt 0a aus: (a) startet |
| MH7 | Anmeldung nur über den Socket | P1 übergibt mit `werkbank-anmelden copilot` eine Marke. Erwartet: Datei `…/geheim/<uid P1>/anmeldung.copilot` mit 0600 von `_wbhalter`; nichts unter `~/Library` von P1 enthält die Marke. Gemessen: `stat` als root, Zahl der Marken | Anmelden schreibt eine Datei im Heim: Marke gefunden |

## 10. Messungen am 04.12.2026 (Mac, macOS 27.2.1, Build 26B131, nur lesend und im Nutzerraum)

- `dscl . -read /Users/_wbmakler`: `IsHidden: 1`, `NFSHomeDirectory: /var/empty`, `UserShell: /usr/bin/false`, `UniqueID: 470`,
  `PrimaryGroupID: 470`; die Gruppe `_wbmakler` hat `Password: *` und kein Mitglied. Das Konto stammt aus dem alten Stack.
- `dscl . -read /Users/_www`: `UserShell: /usr/bin/false`, `Password: *`, kein `IsHidden`.
- `dscl . -list /Users UniqueID`: Kennungen von 200 bis 499 belegt bis 308, dazu 441 (`_oahd`) und 470 (`_wbmakler`).
  `dscl . -read /Users/_wbhalter`: `eDSRecordNotFound`.
- `stat`: `/private/var/db` `root:wheel` 755; `/private/var/run` `root:daemon` 775; `/private/var/empty` `root:sys` 755.
- Socket des alten Stacks: Ordner `_wbmakler:_wbmakler` 755, Socket 666.
- Gruppe erben: Ordner der Gruppe `admin` mit 0750 ohne setgid; Datei und Socket (Python, `bind`) eines Prozesses mit Hauptgruppe
  `staff` tragen danach die Gruppe `admin`.
- `cc` und `codesign -dv`: `flags=0x20002(adhoc,linker-signed)`, `Signature=adhoc`, `TeamIdentifier=not set`.
- Nicht gemessen: die Umgebung eines Prozesses eines anderen Kontos aus Sicht der Person. Die Messung war in dieser Umgebung gesperrt;
  sie gehört in die VM (MH3).

## 11. OPEN

- **M1. Datei oder System-Schlüsselbund (A144).** Dieser Teil legt die Datei fest, wie A144 empfiehlt. Entschieden (Entscheid des Orchestrators, 16.12.2026): die Datei.
  alt: „Bestätigt das Projekt die Empfehlung, entfällt der offene Satz in A144. Sonst braucht der Halter einen eigenen
  Abschnitt zum System-Schlüsselbund.“
- **M2. Rolle ohne Team-Kennung: entschieden (E2, 16.12.2026).** Es gilt Option A aus Fassung 2 des Einschluss-Vertrags,
  Abschnitt 5.3 (Abschnitt 5 hier). Offen bleibt nur die Messung von Option A aus `_wbhalter` gegen einen Prozess der Person
  (Einschluss-Vertrag, OPEN F2-11; braucht Prüfgerät). alt: „**M2. Rolle ohne Team-Kennung.** Zwei Wege, beide ohne Developer-Konto. (a) Wie Linux (Halter-Vertrag 2.3a): Rollenprogramme mit
  setgid und je einer Rollengruppe (`_wbhub`, `_wbbruecke`, `_wboberflaeche`); die Rolle folgt aus der effektiven gid in
  `LOCAL_PEERCRED` (`cr_groups[0]`, hergeleitet). (b) Wie Windows (Halter-Vertrag 2.2a, W1): Hub und Brücke laufen als eigene Daemons
  unter eigenen Dienstkonten, die Rolle folgt aus deren uid, die Brücke ist Vertreter. Empfehlung: (a), weil Form von `halter.json`,
  Fälle und Prüfbefehl von Linux gelten und kein weiterer Daemon entsteht. Messvorschlag in der VM: ein ad-hoc signiertes Testprogramm
  `root:_wbbruecke` 2755 unter `/Library/Werkbank/lib`, als Person gestartet; ein Testhalter liest `xucred` am Socket. Erwartet:
  `cr_groups[0]` ist die gid von `_wbbruecke`. Dazu: Hält macOS den Prozess gegen `task_for_pid` der Person geschützt (`P_SUGID`)?
  Und erbt ein Kind im Einschluss die gid (Seatbelt hat kein `no_new_privs`)? Ohne diese Messung ist (a) nicht sicher.“ Grund des
  Wegfalls von (a) und (b): E2; Option A braucht weder setgid noch weitere Dienstkonten.
- **M3. Personen in `konten` und in `_wbnutzer`.** Wer eine Person einträgt, wenn das Paket ohne Eingabe installiert wird, legt der
  Paket-Teil fest (`../../paket/macos/README.md`, P3). Der Halter nimmt nur an, dass `konten` und die Mitglieder von `_wbnutzer`
  gleich sind; `werkbank-pruefen` meldet eine Abweichung. Entschieden (Entscheid des Orchestrators, 16.12.2026): der Vorschlag aus Paket P3.
- **M4. Hardened Runtime mit Ad-hoc-Signatur.** Ob `codesign -s - -o runtime` den Halter startbar lässt und `get-task-allow` fehlt, ist
  nicht gemessen. Messvorschlag: gebautes Programm mit dieser Option signieren, `codesign -d --entitlements - ` und
  `codesign -dv` lesen, als `_wbhalter` starten (VM). Signieren und `codesign -d` gehen ohne root; der Start als `_wbhalter` braucht
  Prüfgerät.
- **M5. Register.** Der Code `halter.konto` muss in Vertrag 5. Die Kettenzeile zum Start bleibt unverändert. Nachtrag 16.12.2026: Die
  ungültige cdhash-Liste (zwei Rollen mit demselben cdhash) endet vorläufig mit `halter.ablage_rechte`; ob sie einen eigenen Code
  bekommt, entscheidet das Register. Entschieden (Entscheid des Orchestrators, 16.12.2026): `halter.ablage_rechte`.
- **M6. Neustart des Halters durch launchd.** `KeepAlive` startet auch nach Exit 78 und 74 wieder, höchstens alle 10 s
  (`ThrottleInterval`, `man launchd.plist`). Linux verhindert das mit `RestartPreventExitStatus`; launchd kennt nur
  `SuccessfulExit`. Folge: Ein falsch eingerichteter Halter schreibt alle 10 s eine Zeile. Vorschlag: so lassen und im Prüfbefehl
  melden; der Dienst-Teil führt den Punkt (`../../dienst/macos/README.md`, D2). Entschieden (Entscheid des Orchestrators, 16.12.2026): so lassen und im
  Prüfbefehl melden.
- **M7. Ort `/private/var/db/werkbank`.** Ob eine Systemaktualisierung von macOS Ordner unter `/private/var/db` von Dritten erhält, ist
  nicht gemessen (hergeleitet: ja, `/private/var/db` liegt auf dem Daten-Volume). Messvorschlag: VM mit Ablage, Aktualisierung auf die
  nächste Fassung, `stat` vorher und nachher. Braucht Prüfgerät.
- **M8. Gruppe am Socket-Ordner (Nachtrag 16.12.2026, E5).** Der Ordner 0750 mit `_wbnutzer` entsteht über `peerkanal` (Abschnitt 4).
  Form bestätigt im Einschluss-Vertrag (F2-14). Entschieden (Entscheid des Orchestrators, 16.12.2026): Ordner 0750,
  Socket 0660, Gruppe `_wbnutzer`.

<!-- vom Bauvorgang angefuegt -->
> Hinweis: Dieser Text nennt Werkzeuge, die in diesem Klon nicht liegen: `agent-workbench`.
> Sie gehoeren zum Setup der Maschine, aus der dieser Baum stammt; hier fehlen
> sie mit Absicht. Wer sie braucht, schreibt sich seine eigenen.
> *Named here, not shipped here.*
