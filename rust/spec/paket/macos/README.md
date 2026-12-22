# Vertrag Paketbau, Teil C2: macOS-Paket (pkg) für Schritt II (Fassung 2, Entwurf)

Stand 04.12.2026. Anforderungen A146 (Paket ohne Netz und ohne Eingabe, unsigniert), A147 (Installer legt Dienstkonto, Dienste und
Ordner an; die Dienste selbst regelt `../../dienst/macos/README.md`), A144 (Halter unter `_wbhalter`, `../../halter/macos/README.md`) und
A149 (Pfade). Dieser Teil vertieft Teil C des Paket-Vertrags (`../README.md`, „Teil C: macOS-Paket (pkg)“) auf die Tiefe der Teile A2
und B. Wo er einem Satz von Teil C widerspricht, steht dort der alte Satz mit „alt:“ und ein Verweis hierher.

Der Vertrag steht vor dem Code. alt: „Alle Fälle sind heute rot, weil es kein macOS-Paket gibt.“ neu (21.12.2026): Der Bauweg steht
(`rust/paket/macos/bau_macos.py`, Abschnitt „Bauweg“). Seine Tests lassen die Skripte und das gebaute Paket durch die Referenz dieser Fälle
laufen (`rust/paket/macos/test_bau_macos.py`); die Außentests in der Gast-VM sind weiter nicht gelaufen. „Gemessen“ nennt eine Messung mit
Befehl (Abschnitt „Messungen“). Alles andere ist festgelegt oder hergeleitet; was nur eine Messung klärt, steht unter OPEN.

## Dateien

| Datei | Zweck |
|---|---|
| `README.md` | dieser Vertragstext |
| `faelle/<name>.json` | Eingabe; der Name beginnt mit `macos-` und der Form: `macos-nutzlast-`, `macos-paketinfo-`, `macos-konto-`, `macos-entfernen-` |
| `erwartet/<name>.json` | `{"gueltig": true}` oder `{"gueltig": false, "code": "paket.<code>"}` |
| `bau-faelle.py` | erzeugt `faelle/` und `erwartet/`; die Erwartungen stehen dort von Hand |
| `pruefen.py` | prüft Paarung, strenges JSON-Lesen, jeden Fall gegen die Referenz in derselben Datei und die Deckung der Codes |

Die Fälle liegen nicht in `../faelle/`, damit `../pruefen.py` und `../referenz.py` unverändert bleiben (andere Teile des Paket-Vertrags
ändern sich gleichzeitig).

## Entscheidungen

1. **Ein pkg, gebaut mit `pkgbuild` und `productbuild`** (wie Teil C, Entscheidung 1). Beide liegen auf dem Messrechner unter `/usr/bin`
   (gemessen mit `which`). Der Bau braucht kein Netz.
2. **Unsigniert, ohne Developer-Konto, ohne Notarisierung** (A146; Entscheid des Betreibers, 20.11.2026). Weder `pkgbuild` noch
   `productbuild` bekommt `--sign`. `pkgutil --check-signature` meldet `Status: no signature` und Rückgabe 1 (gemessen am Test-pkg).
   Eine feste eigene Signatur kommt nicht dazu (P6, entschieden). alt: „Ob eine feste eigene Signatur dazukommt, bleibt offen (A146, „Offen“).“
3. **Programme mit Ad-hoc-Signatur.** Der Linker signiert unter arm64 ad hoc (gemessen: `flags=0x20002(adhoc,linker-signed)`). Der Bau
   signiert jedes Programm danach mit `codesign -s - -o runtime --force` neu, damit Hardened Runtime gilt (OPEN M4 des Halter-Teils).
   Keine Team-Kennung.
8. **cdhash-Liste je Rolle (Nachtrag 16.12.2026; Entscheid des Orchestrators, 16.12.2026, E2).** Die Rolle eines Programms folgt
   aus Option A der Fassung 2 des Einschluss-Vertrags (`../../macos-einschluss/fassung-2/README.md`, Abschnitt 5.3). Der Bau liest
   nach dem Signieren aus Entscheidung 3 den cdhash jedes Rollenprogramms (`codesign -d -vvv`, Zeile `CDHash=`; alt: `codesign -d -v`, das
   druckt die Zeile nicht, gemessen am 21.12.2026 an einem ad hoc signierten Programm) und schreibt die Datei
   `./Library/Werkbank/share/rollen-cdhash.json` in die Nutzlast: `{"fassung": 1, "rollen": {"halter": [<cdhash>], "hub": [...],
   "bruecke": [...], "oberflaeche": [...]}}`, je cdhash 40 kleine Hex-Zeichen, geschlossene Form, kein cdhash in zwei Rollen. Sie
   gehört wie jede Datei der Nutzlast `root:wheel` mit 0644 (Annahme 3 der Fassung 2, Abschnitt 8). Grund für die Nutzlast statt
   `postinstall`: Der cdhash steht nach dem Bau fest; eine Liste aus der Nutzlast trägt die Prüfsumme des Pakets mit, und
   `postinstall` muss nichts messen. Jede Aktualisierung bringt eine neue Liste mit (Preis von Option A). Ein Bau ohne
   `-o runtime` fällt in der Rollenprüfung durch (Punkt 3 dort). Die Datei ist ab Option A Pflicht; die Positivliste unten führt
   sie. alt: „die Referenz in `pruefen.py` und die Fälle `macos-nutzlast-*` ziehen erst mit dem nächsten Lauf des Generators nach (OPEN P7).“
   neu (21.12.2026): Referenz und Fälle führen sie als Pflichtdatei (OPEN P7 geschlossen). **Welches Programm welche Rolle trägt** (hergeleitet,
   OPEN P11): `halter` ist `werkbank-halter`, `bruecke` ist `werkbank-modellweg`, `hub` ist `werkbank-mcp-hub` (wie die Rollenprogramme unter Linux),
   `oberflaeche` ist `werkbank-anmelden` (der Vertrag der Anmeldung nennt dessen Rolle `oberflaeche`). Wird ein Programm einer Rolle nicht geliefert,
   steht die Rolle mit leerer Liste in der Datei.
4. **Installation ohne Netz und ohne Eingabe.** Der Weg ist `installer -pkg <datei> -target /` als root: über ein Verwaltungswerkzeug
   (MDM), über `sudo` im Terminal oder über eine Fernsitzung. Das Paket selbst fragt nichts: kein Skript liest von der Standardeingabe,
   ruft `osascript` oder ein anderes Programm mit Fenster auf oder wartet auf eine Antwort. Das Kennwort für `sudo` gehört zum Weg der
   IT, nicht zum Paket.
5. **Ein Dienstkonto und zwei Gruppen** legt `preinstall` an: Konto `_wbhalter` mit Gruppe `_wbhalter` und die Gruppe `_wbnutzer`
   (Abschnitt „Konto und Gruppen“). Kein anderes Konto und keine andere Gruppe ändert sich.
6. **Lieferumfang fest, alles `root:wheel`**, Ordner 0755, Programme 0755, übrige Dateien 0644 (wie Teil C); was `postinstall` anlegt,
   steht nicht in der Nutzlast und hat eigene Rechte (Abschnitt „Was postinstall anlegt“).
7. **Kein Schlüsselbund.** alt (Teil C, Entscheidung 5): „Der Schlüssel geht in den Schlüsselbund, nicht in eine Datei.“ neu: Kein Programm
   des Pakets schreibt oder liest einen Schlüsselbund. Ein Schlüssel geht über den Socket an den Halter (A144; Halter-Teil, Entscheidung 6).

## Der Befehl zum Bauen

```
rust/paket.sh macos [--version <a.b.c>] [--ausgabe <ordner>]
```

Wie Teil C, mit diesen Schritten im Einzelnen:

1. Bauziel `aarch64-apple-darwin`; Programme ad hoc mit Hardened Runtime signieren (Entscheidung 3).
2. Gestuften Baum nach der Positivliste (unten) anlegen, Eigentümer und Modi setzen.
3. `pkgbuild --root <baum> --identifier werkbank.paket --version <a.b.c> --install-location / --ownership recommended --scripts <skripte>
   <komponente>.pkg`.
4. `productbuild --distribution <Distribution> --package-path <ordner> werkbank-<a.b.c>-macos-arm64.pkg`. Die Datei `Distribution` liegt im
   Repo und hat die Form aus „Paketinfo und Distribution“.
5. Gegenprobe am Ergebnis: `pkgutil --expand` in einen leeren Ordner, `lsbom` der Komponente gegen die Positivliste (Form `nutzlast`),
   `PackageInfo` und `Distribution` gegen die Regeln (Form `paketinfo`). Rot ist ein Abbruch mit Exit 1, und es entsteht kein Paket.
6. `shasum -a 256` schreibt `werkbank-<a.b.c>-macos-arm64.pkg.sha256`.

**Kein reproduzierbarer Bau.** Zwei Läufe von `pkgbuild` mit demselben Baum ergaben verschiedene sha256 (gemessen). Die Prüfsumme gilt
darum für genau das veröffentlichte Paket, nicht für einen Neubau. Ein Zweitpaket mit geändertem Byte besteht die Prüfsumme nicht
(A146; hergeleitet aus sha256).

**AppleDouble-Einträge (`._*`) in der Nutzlast.** Trägt eine Datei des Baums ein erweitertes Attribut, schreibt `pkgbuild` je Eintrag eine
Datei `._<name>` in die Nutzlast. Gemessen: Auf dem Messrechner trägt jede neue Datei `com.apple.provenance`; `xattr -cr` entfernt es
nicht, `ditto --noextattr --noqtn --norsrc` auch nicht, `COPYFILE_DISABLE=1` und `pkgbuild --filter '/\._'` helfen nicht. Das Test-pkg
hatte 6 solche Einträge bei 13 Einträgen. Regel: Die Nutzlast hat keinen Eintrag mit `._` am Anfang eines Namens
(`paket.nutzlast_appledouble`). Ob ein Bauhost ohne `com.apple.provenance` (etwa ein Läufer, der nicht aus einer App gestartet ist) eine
saubere Nutzlast baut, ist offen (OPEN P1). Bis dahin ist der Bau am Mac rot, und das ist gewollt: Ein solcher Eintrag würde beim Entpacken
wieder zum Attribut (Wissensnotiz vom 29.10.2026, `pkgutil --expand-full` und `cpio -id`) und wäre ein ungeprüfter Teil des Lieferumfangs.
alt (Absatz davor, letzte Sätze): „Bis dahin ist der Bau am Mac rot, und das ist gewollt“. neu (21.12.2026): Der Bauweg räumt die Einträge aus
dem Ergebnis von `pkgbuild` selbst auf (Abschnitt „Bauweg“, Punkt 4); rot bleibt jede Nutzlast, die nach dem Aufräumen noch einen Eintrag
`._` trägt. Gemessen am 21.12.2026 auf dem Messrechner (macOS 27.2.1): Eine Datei, die ein über `launchctl submit` gestarteter Prozess anlegt,
trägt `com.apple.provenance` ebenfalls (`xattr -l`); der Weg über einen anderen Bauhost bleibt offen (OPEN P1).

## Bauweg (gebaut 21.12.2026)

`rust/paket/macos/bau_macos.py` baut aus fertigen Programmen das pkg; er braucht kein Netz und kein Rust:

```
python3 -I rust/paket/macos/bau_macos.py bauen --programme <ordner> --sbom <datei> [--version a.b.c] [--ausgabe <ordner>] [--test]
python3 -I rust/paket/macos/bau_macos.py pruefen <pkg>
```

1. Eingabe ist ein Ordner mit den Programmen `werkbank-halter`, `werkbank-lauf`, `wb-dienst` (alle drei nach `lib`), `werkbank-einrichten`,
   `werkbank-pruefen`, `werkbank-anmelden` (nach `bin`) und beliebig vielen weiteren (nach `lib`; Name `^[a-z0-9][a-z0-9._-]*$`). Jedes muss
   ein Mach-O für arm64 sein. `werkbank-entfernen`, die Plist des Halters, die Vorlagen, `paths.d` und die Skripte liegen im Repo
   (`rust/paket/macos/`). `--sbom` ist die CycloneDX-Datei der gelieferten Bibliotheken (Pflicht, außer mit `--test`).
2. Jedes Programm wird mit `codesign -s - -o runtime --force` neu signiert (Entscheidung 3) und mit `codesign --verify --strict` geprüft.
3. `pkgbuild --root … --identifier werkbank.paket --version … --install-location / --ownership recommended --scripts …`, danach
   `productbuild --distribution Distribution.xml --package-path … --version …`. Weder `pkgbuild` noch `productbuild` bekommt `--sign`.
4. Trägt die Komponente `._`-Einträge (Abschnitt „AppleDouble“), schreibt der Bauweg `Payload` (cpio, Format odc) und `Bom` (`mkbom -i`) ohne
   diese Einträge neu, passt `numberOfFiles` in `PackageInfo` an und packt die Komponente mit `pkgutil --flatten` wieder. Alles andere
   an der Komponente (PackageInfo, Skripte) bleibt, wie `pkgbuild` es schrieb. Ohne solche Einträge läuft dieser Schritt nicht. Gemessen am
   21.12.2026 auf dem Messrechner: 24 bis 25 Einträge `._`, nach dem Schritt 0.
5. Gegenprobe am fertigen pkg (`pkgutil --expand` und `--expand-full`, `lsbom`): die Referenz der Form `nutzlast` an der Stückliste, die Referenz
   der Form `paketinfo` an `PackageInfo` und `Distribution`, `pkgutil --check-signature` meldet `no signature`, die Skripte sind genau
   `preinstall` und `postinstall` und fragen nichts, das Manifest besteht die Referenz des Manifests und seine Dateien stimmen mit der Nutzlast
   überein (Größe und sha256; Zähler abweichender Dateien 0, AM-5). Rot ist Exit 65 mit dem Code `paket.<code>`, und es bleibt kein Paket.
6. Ergebnis: `werkbank-<a.b.c>-macos-arm64.pkg`, `.pkg.sha256`, `.manifest.json` (Teststand `--test`: Namensteil `-test`, Manifest `bau` `test`,
   Merkmal `attrappe`, Stückliste aus den Programmen).

Der Einstieg `rust/paket.sh macos` und der Aufruf von `./gates.sh advisories-streng` vor dem Stufen (Teil C, „Gemeinsam“) gehören in `paket.sh`,
das dieser Zug nicht anfasst (OPEN P9).

Prüfung des Bauwegs: `python3 -I -m unittest discover -s rust/paket/macos -p 'test_bau_macos.py'` (nur macOS). Die Tests bauen mit Attrappen, lassen
die Nutzlast, die Plists (Referenz des Dienst-Teils) und die Skripte `preinstall`, `postinstall` und `werkbank-entfernen` durch die Referenz dieser
Fälle laufen und prüfen die Liste des Entfernens gegen die Stückliste des gebauten Pakets. Die Skripte laufen dort mit Attrappen für `dscl`,
`dseditgroup`, `chown`, `launchctl`, `stat`, `pgrep` und `pkgutil` und einem Ordner als Wurzel; diesen Prüfbetrieb nehmen die Skripte nur an,
wenn sie nicht als root laufen.

## Positivliste der Nutzlast (Form `nutzlast`)

Eingabe ist die Ausgabe von `lsbom` der Komponente: je Zeile Pfad, Modus (Oktal mit Typ), `uid/gid`, bei Dateien dazu Größe und
Prüfsumme, getrennt durch Tabulatoren. Pfade beginnen mit `./`.

| Pfad | Modus | Pflicht |
|---|---|---|
| `.`, `./Library`, `./Library/LaunchDaemons`, `./Library/Werkbank`, `./Library/Werkbank/bin`, `./Library/Werkbank/lib`, `./Library/Werkbank/share`, `./private`, `./private/etc`, `./private/etc/paths.d` | `40755` | alle außer `share` |
| `./Library/LaunchDaemons/werkbank.halter.plist` | `100644` | ja |
| `./Library/Werkbank/lib/werkbank-halter`, `./Library/Werkbank/lib/werkbank-lauf`, `./Library/Werkbank/lib/wb-dienst` | `100755` | ja |
| `./Library/Werkbank/bin/werkbank-einrichten`, `./Library/Werkbank/bin/werkbank-pruefen`, `./Library/Werkbank/bin/werkbank-entfernen`, `./Library/Werkbank/bin/werkbank-anmelden` | `100755` | ja |
| weitere Dateien in `./Library/Werkbank/bin/` und `./Library/Werkbank/lib/` (Name `^[a-z0-9][a-z0-9._-]*$`) | `100755` | nein |
| `./Library/Werkbank/share/werkbank.dienst.plist.vorlage` | `100644` | ja |
| `./Library/Werkbank/share/rollen-cdhash.json` (Nachtrag 16.12.2026, Entscheidung 8) | `100644` | ja (seit 21.12.2026 in Referenz und Fällen, OPEN P7 geschlossen) |
| weitere Dateien und Ordner unter `./Library/Werkbank/share/` (der Bauweg liefert dort `werkbank.dienst.start.vorlage`, die Vorlage der Startdatei je Person) | `100644`, Ordner `40755` | nein |
| `./Library/Werkbank/manifest.json`, `./Library/Werkbank/sbom.cdx.json` | `100644` | ja |
| `./private/etc/paths.d/werkbank` | `100644` | ja |

Jeder Eintrag gehört `0/0`. Kein Eintrag trägt setuid, setgid oder sticky (die Modi oben sind genau). Die Plist des Dienstes je Person
liegt nicht in der Nutzlast, weil sie die uid der Person nennt; sie entsteht aus der Vorlage (Dienst-Teil). Es gibt keine setgid-Liste:
Die Rolle kommt aus der cdhash-Liste (Entscheidung 8). alt: „Für Rollenprogramme mit setgid (Halter-Teil, OPEN M2 a) käme eine
setgid-Liste wie in Teil A2 dazu; bis zur Entscheidung gibt es keine.“ Grund: E2, Weg M2(a) entfällt.

Prüfreihenfolge, der erste Verstoß zählt:

| Stufe | Code | Verletzung | Grund (fest) |
|---|---|---|---|
| 1 | `paket.nutzlast_form` | eine Zeile hat nicht 3 oder 5 Felder, ein Pfad beginnt nicht mit `.`, ein Pfad steht doppelt, Modus oder `uid/gid` sind keine Zahlen | `Nutzlast hat falsche Form` |
| 2 | `paket.nutzlast_appledouble` | ein Name im Pfad beginnt mit `._` | `Nutzlast enthaelt AppleDouble` |
| 3 | `paket.nutzlast_verweisweg` | der erste Teil des Pfads ist `etc`, `var` oder `tmp` (Verweise nach `/private`, A149) | `Pfad ueber einen Verweis` |
| 4 | `paket.nutzlast_ausserhalb` | der Pfad steht nicht in der Positivliste | `Datei ausserhalb der Positivliste` |
| 5 | `paket.nutzlast_eigentuemer` | `uid/gid` ist nicht `0/0` | `Eigentuemer nicht root:wheel` |
| 6 | `paket.nutzlast_modus` | der Modus weicht von der Liste ab | `Modus falsch` |
| 7 | `paket.nutzlast_fehlt` | ein Pflichteintrag fehlt | `Pflichtdatei fehlt` |

Der Vergleich der Pfade geht ohne Rücksicht auf die Schreibung (Teil C, Entscheidung 3; A149). Zwei Einträge, die sich nur in der
Schreibung unterscheiden, sind doppelt (Stufe 1).

## Paketinfo und Distribution (Form `paketinfo`)

Eingabe sind die Texte von `PackageInfo` der Komponente und `Distribution` des Produkts nach `pkgutil --expand`.

| Stufe | Code | Verletzung | Grund (fest) |
|---|---|---|---|
| 1 | `paket.paketinfo_form` | ein Text ist kein XML, die Wurzel ist nicht `pkg-info` beziehungsweise `installer-gui-script`, oder es gibt nicht genau eine Komponente | `Paketinfo hat falsche Form` |
| 2 | `paket.paketinfo_ort` | an `pkg-info` gilt nicht genau: `identifier` `werkbank.paket`, `install-location` `/`, `relocatable` `false`, `auth` `root`, `overwrite-permissions` `true` | `Ort oder Rechte der Installation falsch` |
| 3 | `paket.paketinfo_architektur` | `options/@hostArchitectures` ist nicht genau `arm64` | `Architektur falsch` |
| 4 | `paket.paketinfo_eingabe` | `options/@customize` ist nicht `never`, oder `Distribution` hat ein Element `license` oder `domains` mit `enable_currentUserHome="true"` | `Installation verlangt Eingabe` |
| 5 | `paket.paketinfo_skript` | `Distribution` hat ein Element `script`, `installation-check` oder `volume-check`, oder `options/@allow-external-scripts` ist gesetzt | `Distribution fuehrt Skript aus` |
| 6 | `paket.paketinfo_netz` | ein `pkg-ref` mit Inhalt nennt keine Datei im Paket (Inhalt beginnt nicht mit `#`), oder ein Attribut enthält `http://` oder `https://` | `Paket laedt aus dem Netz` |

`productbuild --package` ohne eigene `Distribution` schreibt `hostArchitectures="x86_64,arm64"` (gemessen). Der Bau gibt darum eine eigene
`Distribution` mit `arm64` vor (Schritt 4). `pkgbuild` mit `--root` schreibt `relocatable="false"`, `overwrite-permissions="true"` und
`auth="root"` (gemessen am Test-pkg).

## Konto und Gruppen (`preinstall`, Form `konto`)

`preinstall` läuft als root vor dem Entpacken. Grund für den Zeitpunkt: Die Plist des Halters nennt `_wbhalter`; das Konto muss bestehen,
bevor launchd die Plist sieht.

1. Bestehen `_wbhalter`, die Gruppe `_wbhalter` oder `_wbnutzer` schon, prüft `preinstall` ihre Form (Halter-Teil, Abschnitt 2; für
   `_wbnutzer`: gid von 400 bis 499). Weicht eine ab, endet `preinstall` mit dem **festen Code 24** und ändert nichts. Der Installer
   bricht dann ab, und nichts wird entpackt (hergeleitet; Außentest AP-3). Ein fremdes Konto dieses Namens wird nie übernommen.
2. Fehlendes legt `preinstall` mit `dscl . -create` an, wie das Konto `_wbmakler` des alten Stacks (gemessen an dessen Eintrag): erst die
   Gruppe, dann das Konto mit `UniqueID`, `PrimaryGroupID`, `NFSHomeDirectory /var/empty`, `UserShell /usr/bin/false`, `IsHidden 1`,
   `Password *`; kein Aufruf von `dscl . -passwd`.
3. **Zahl:** Für `_wbhalter` die höchste Zahl von 499 abwärts, die weder als uid noch als gid belegt ist; für `_wbnutzer` die nächste
   solche Zahl darunter. Ist keine frei, endet `preinstall` mit 24. Auf dem Messrechner wären das 499 und 498 (gemessen: belegt sind im
   Bereich nur 441 und 470).
4. **Mitglieder von `_wbnutzer`** sind genau die Personen aus `konten` (Abschnitt „Was postinstall anlegt“); `postinstall` setzt sie mit
   `dseditgroup -o edit -a <name> -t user _wbnutzer`. `_wbhalter` ist nie Mitglied.
5. Kein anderes Konto und keine andere Gruppe ändert sich.

Form `konto`: `vorher` und `nachher` mit `konten` (je `name`, `uid`, `gid`, `heim`, `shell`, `versteckt`, `passwort` mit `*` oder `hash`) und
`gruppen` (je `name`, `gid`, `mitglieder`), dazu `personen` (Namen aus `konten`) und `rc` von `preinstall`. Codes wie Teil A2, wo die
Bedeutung gleich ist:

| Stufe | Code | Verletzung | Grund (fest) |
|---|---|---|---|
| 1 | `paket.systemnutzer_form` | ein Stand hat nicht die Form (Feld fehlt, Name doppelt, Zahl keine ganze Zahl) | `Stand der Konten hat falsche Form` |
| 2 | `paket.konto_fremd` | `_wbhalter`, die Gruppe `_wbhalter` oder `_wbnutzer` stand vorher in anderer Form da, und `preinstall` endete nicht mit 24 oder hat etwas geändert | `Fremdes Konto uebernommen` |
| (2) | gültig | wie Stufe 2, aber `preinstall` endete mit 24 und nichts hat sich geändert (der richtige Abbruch) | – |
| 3 | `paket.konto_fehlt` | `rc` ist nicht 0, obwohl kein fremdes Konto da war, oder nachher fehlt Konto oder Gruppe | `Konto oder Gruppe fehlt` |
| 4 | `paket.konto_form` | Konto oder Gruppe hat nachher nicht die Form aus Schritt 1 bis 3, oder ein neues Konto hat nicht die Zahl aus Schritt 3 | `Konto hat falsche Form` |
| 5 | `paket.nutzergruppe_mitglieder` | `_wbnutzer` hat nachher nicht genau die Personen als Mitglieder, oder `_wbhalter` hat ein Mitglied | `Mitglieder der Nutzergruppe falsch` |
| 6 | `paket.konto_verloren` | ein anderes Konto oder eine andere Gruppe hat sich geändert oder fehlt (außer `_wbnutzer` durch Schritt 4) | `Fremdes Konto veraendert` |

## Was postinstall anlegt

`postinstall` läuft als root nach dem Entpacken, in dieser Reihenfolge:

1. **Personen bestimmen.** `konten` von `halter.json` ist die Person an der Konsole zur Zeit der Installation (`stat -f %u /dev/console`),
   wenn ihre uid 501 oder größer ist. Sonst (Anmeldefenster, Installation über MDM ohne angemeldete Person) bleibt `konten` leer; die
   Person trägt später `werkbank-einrichten --person <name>` als Administrator ein. `postinstall` fragt nie nach (P3).
2. `/Library/Werkbank/etc` (`root:wheel` 0755) und `/Library/Werkbank/etc/halter.json` (`root:wheel` 0644) schreiben, Form wie unter Linux
   (Halter-Vertrag 2.3a; `konten` als uids). Eine bestehende Datei bleibt, nur `konten` wird um neue Personen ergänzt.
3. Ordner des Halters nach Halter-Teil, Abschnitte 3 und 4: `/private/var/db/werkbank` (`root:wheel` 0755),
   `/private/var/db/werkbank/halter` (`_wbhalter:_wbhalter` 0700), `/private/var/db/werkbank/halter-socket` (`_wbhalter:_wbnutzer` 0750).
   Bestehende Ordner bekommen Eigentümer und Modus neu gesetzt, weil der Installer bei vorhandenen Ordnern den Eigentümer behält
   (Wissensnotiz vom 29.10.2026, gemessen).
4. Je Person die Ordner und die Plist des Dienstes nach dem Dienst-Teil (`../../dienst/macos/README.md`, „Ordner“ und „Plists“). Die Plist
   entsteht aus `share/werkbank.dienst.plist.vorlage` (`@UID@`, `@NAME@`), die Startdatei `etc/dienst-<uid>.json` aus
   `share/werkbank.dienst.start.vorlage` (OPEN P10). Eine Person, deren Kurzname außer `A-Za-z0-9._-` etwas enthält, bekommt keinen Dienst
   (Zeile Code 21).
5. `_wbnutzer` mit den Personen füllen (Schritt 4 von „Konto und Gruppen“).
6. `launchctl bootstrap system /Library/LaunchDaemons/werkbank.halter.plist` und je Person die Plist des Dienstes; bei einer Aktualisierung
   vorher `launchctl bootout system/<label>`. Scheitert ein Schritt, schreibt `postinstall` eine Zeile `werkbank: <schritt> gescheitert, Code
   21` ins Unified Log und endet mit 0 (wie Teil A, Entscheidung 7: ein Fehler nach dem Entpacken bricht nicht ab; der Prüfbefehl meldet ihn).

Kein Schritt schreibt in das Heim einer Person, in einen Schlüsselbund oder in die Systemeinstellungen.

## Gatekeeper und Quarantäne (A146)

Belegt aus Dokumentation (Fundstellen):

- Gatekeeper prüft Software beim Öffnen: „When a user downloads and opens an app, a plug-in, or an installer package from outside the App
  Store“ (Apple, „Gatekeeper and runtime protection in macOS“, Platform Support Guide,
  `https://support.apple.com/guide/platform-support/gatekeeper-and-runtime-protection-supbb8762b42/web`, gelesen am 04.12.2026).
- Der Weg an der Warnung vorbei für Software ohne Notarisierung führt über die Systemeinstellungen: „Scroll down, and click the Open
  Anyway button to confirm your intent to open or install the app.“ (dieselbe Seite).
- Seit macOS 15 gibt es den Weg über Ctrl-Klick und „Öffnen“ nicht mehr (Apple Developer News, „Updates to runtime protection in macOS
  Sequoia“, `https://developer.apple.com/news/?id=saqachfa`; Inhalt aus der Suchauskunft, Seite nicht selbst gelesen).

Gemessen am 29.10.2026 in einer Wegwerf-VM mit macOS 26.5 (Wissensnotiz „Gatekeeper ohne Notarisierung“):

- Gatekeeper prüft nur Dateien mit dem Attribut `com.apple.quarantine`.
- `installer -pkg … -target /` als root installiert auch ein unsigniertes Paket mit Quarantäne. Die Nutzlast liegt danach ohne Attribut da.
- Ein Doppelklick (`open`) auf ein unsigniertes pkg mit Quarantäne öffnet den Installer nicht (LaunchServices -10673).

Gemessen am 04.12.2026 auf dem Messrechner (macOS 27.2.1): `spctl --assess --type install -vv` lehnt das unsignierte Test-pkg ab
(`rejected`, `source=no usable signature`, Rückgabe 3), mit und ohne Quarantäne-Attribut. Ein Erfolg von `spctl` wird darum nie
erwartet (A146).

**Was das für das Paket heißt:**

1. Der Weg der Anleitung ist `sudo installer -pkg werkbank-<version>-macos-arm64.pkg -target /`, nach dem Vergleich der Prüfsumme. Er
   braucht keinen Dialog von Gatekeeper (gemessen 29.10.2026, macOS 26.5; für die neueste Fassung OPEN P2).
2. Der Doppelklick ist kein Weg der Anleitung. alt (Teil C, „Der Warndialog“): „Zweitens per Doppelklick: die Warnung schließen, die
   Systemeinstellungen öffnen, … „Trotzdem öffnen“ wählen und das Administratorkennwort eingeben.“ neu: Die Anleitung nennt den Dialog in
   einem Satz und sagt, dass der Doppelklick nicht der Weg ist. Grund: Der Doppelklick öffnete den Installer unter macOS 26.5 gar nicht
   (gemessen); ob „Open Anyway“ ihn unter der neuesten Fassung freigibt, ist nicht gemessen (OPEN P2).
3. Der Text der Anleitung (fest, ersetzt den Text in Teil C):

   > macOS zeigt beim Doppelklick auf dieses Paket eine Warnung, weil es weder signiert noch von Apple geprüft ist. Das ist hier
   > erwartet; installiere nicht per Doppelklick. Vergleiche zuerst die Prüfsumme: `shasum -a 256 werkbank-<version>-macos-arm64.pkg`
   > muss genau den Wert aus dieser Anleitung ergeben. Ist sie gleich, installiere im Terminal mit
   > `sudo installer -pkg werkbank-<version>-macos-arm64.pkg -target /`. Ist sie nicht gleich, installiere nichts.

4. **Verwaltete Geräte.** Ein verwaltetes Gerät kann ein Paket ohne Developer-ID ablehnen (A146, Ergänzung 01.12.2026; hergeleitet). Ob die
   Geräte der Firma verwaltet sind, ist offen (A146). Über MDM installiert die IT das Paket als root wie `installer -pkg`.

## Hintergrundobjekte (A147)

Seit macOS 13 meldet das System neue Hintergrundobjekte; die Meldung „lets the user know that managed items are being installed“, und die
Einträge „can be viewed in System Settings“ (Apple, „Manage login items and background tasks on Mac“, Platform Deployment Guide,
`https://support.apple.com/guide/deployment/depdca572563`, gelesen am 04.12.2026). Eine Regel der Verwaltung kann sie vorab freigeben: „When
an item matches a rule, the item is automatically approved.“; die Regelart `LabelPrefix` passt auf „The prefix of the launchd .plist Label
parameter“ (dieselbe Seite). Damit geht die Freigabe ohne Team-Kennung.

- Die Anleitung nennt die Meldung in einem Satz: „Nach der Installation meldet macOS neue Hintergrundobjekte der Werkbank; das ist erwartet,
  schalte sie in den Systemeinstellungen nicht aus.“
- Für MDM nennt die Anleitung die Regel `LabelPrefix` mit dem Wert `werkbank.` (alle Labels des Pakets beginnen so, Dienst-Teil).
- Ob die Meldung eine Eingabe verlangt oder nur informiert und ob eine Person die Daemons dort abschalten kann, ist nicht gemessen
  (OPEN P4). Die Seite nennt für macOS 26 eine Rückfrage, wenn Hintergrundaufgaben nach dem Beenden einer App aktiv bleiben; ob sie für
  Daemons ohne App gilt, ist offen.

## Prüfbefehl unter macOS (Änderung gegenüber Teil C)

alt (Teil C, Prüfung `schluesselbund`): „Der Schlüsselbund-Eintrag des Modellwegs ist vorhanden, ohne dass sein Inhalt gelesen oder ausgegeben
wird“. neu: Die Prüfung `schluesselbund` heißt `ablage` und prüft:

- `ok`: Der Halter beantwortet `schluessel.vorhanden` für `anmeldung.copilot` der Person mit `true`, und im Schlüsselbund der Person steht
  kein Eintrag mit dem Dienst `agent-workbench.halter` (Abfrage ohne `-w` und ohne `-g`, nur Attribute).
- `fehlt`: Der Halter antwortet `false`.
- `schluesselbund_rest`: Ein Eintrag aus Fassung 1 steht im Schlüsselbund der Person. Der Satz nennt den Befehl zum Löschen, nie den Wert.
- `nicht_pruefbar`: Der Halter ist nicht erreichbar.

Die Prüfung `launchd` liest `launchctl print system/werkbank.halter` und je Person `system/werkbank.dienst.<uid>`; sie meldet zusätzlich
`konto`, wenn der Halter nicht unter `_wbhalter` läuft, und `neustart_schleife`, wenn launchd ihn seit dem letzten Start mehr als dreimal
neu gestartet hat (Dienst-Teil, OPEN D2). Die Fälle `pruefung-macos-*` in `../faelle/` ändern sich mit dem Bau dieser Prüfung; dieser Teil
ändert sie nicht (OPEN P5).

## Entfernen (Form `entfernen`)

`/Library/Werkbank/bin/werkbank-entfernen` läuft als root (`sudo`). Zwei Arten:

- **ohne `--purge`** (wie `apt remove`): `launchctl bootout` jedes Dienstes; die Plists `werkbank.halter.plist` und jede
  `werkbank.dienst.<uid>.plist` löschen; jede Datei aus `pkgutil --files werkbank.paket` löschen, danach leere Ordner des Lieferumfangs;
  `/Library/Werkbank/etc` löschen; `pkgutil --forget werkbank.paket`. Ablage, Konto und Gruppen bleiben, denn die Ablage gehört dem Konto.
- **mit `--purge`**: dazu jede Datei unter `/private/var/db/werkbank/halter/geheim` überschreiben und löschen, dann `/private/var/db/werkbank`
  löschen; danach Konto und Gruppen löschen (`dscl . -delete`), aber nur, wenn kein Prozess von `_wbhalter` läuft und auf keinem lokalen
  Volume eine Datei mit uid oder gid von `_wbhalter` oder gid von `_wbnutzer` liegt (wie Teil A2, Weg a). Mit Rest bleiben Konto und
  Gruppen, und die Zeile `werkbank: Konto _wbhalter und Gruppen bleiben, Code 23` geht ins Unified Log.

Die Plists je Person stehen nicht im Beleg des Installers, weil `postinstall` sie schreibt. Ein Entfernen, das nur `pkgutil --files` folgt,
lässt sie liegen; launchd startete den Dienst dann beim nächsten Neustart mit einem fehlenden Programm.

Form `entfernen`: `art` (`entfernen` oder `purge`), `vorher` (Pfade nach der Installation), `nachher` (Pfade danach), `konto_nachher`
(Konto und Gruppen bestehen noch), `rest_der_uid` (Dateien des Kontos außerhalb gefunden), `beleg_nachher` (`pkgutil --pkgs` nennt
`werkbank.paket` noch).

| Stufe | Code | Verletzung | Grund (fest) |
|---|---|---|---|
| 1 | `paket.entfernen_rest` | nachher steht ein Pfad unter `/Library/Werkbank/`, eine Datei `/Library/LaunchDaemons/werkbank.*.plist` oder `/private/etc/paths.d/werkbank` | `Rest nach dem Entfernen` |
| 2 | `paket.entfernen_beleg` | `beleg_nachher` ist wahr | `Beleg des Installers bleibt` |
| 3 | `paket.entfernen_ablage_verloren` | Art `entfernen`: ein Pfad unter `/private/var/db/werkbank/` aus `vorher` fehlt nachher | `Ablage ohne purge geloescht` |
| 4 | `paket.remove_konto_verloren` | Art `entfernen`: das Konto fehlt nachher | `remove hat Konto oder Gruppe geloescht` |
| 5 | `paket.entfernen_ablage_rest` | Art `purge`: nachher steht ein Pfad unter `/private/var/db/werkbank` | `Ablage nach purge vorhanden` |
| 6 | `paket.konto_rest_geloescht` | Art `purge`: `rest_der_uid` ist wahr und das Konto fehlt nachher | `Konto trotz Rest geloescht` |
| 7 | `paket.konto_bleibt` | Art `purge`: `rest_der_uid` ist falsch und das Konto besteht nachher | `Konto bleibt ohne Rest` |

## Feste Codes der Skripte

| Code | Skript | Wirkung | Text |
|---|---|---|---|
| 21 | `postinstall` | kein Abbruch, Zeile im Unified Log | `werkbank: <schritt> gescheitert, Code 21` |
| 23 | `werkbank-entfernen --purge` | kein Abbruch, Zeile im Unified Log | `werkbank: Konto _wbhalter und Gruppen bleiben, Code 23` |
| 24 | `preinstall` | Abbruch vor dem Entpacken, nichts geändert | `werkbank: Konto oder Gruppe _wb* besteht in fremder Form, Code 24` |

Die Nummern sind dieselben wie in Teil A2, damit `werkbank-pruefen` sie auf beiden Systemen gleich liest.

## Fälle

```sh
python3 -I rust/spec/paket/macos/bau-faelle.py   # Fälle neu erzeugen
python3 -I rust/spec/paket/macos/pruefen.py      # Exit 0 bei 0 Fehlern
```

`pruefen.py` prüft Paarung, strenges JSON-Lesen, jeden Fall gegen die Referenz und dass jeder Code dieser Datei in einem Fall steht. Erst mit
dem Bau prüfbar: das echte pkg, die Skripte und alle Außentests.

**Verkettung im Tor `vertraege` (Nachtrag 16.12.2026).** Das Tor startet je Vertragsordner nur `pruefen.py` und `bau-faelle.py` der
obersten Ebene (`rust/gates.sh`, Abschnitt „vertraege gate“). Die Prüfer dieses Ordners laufen darum heute im Tor nicht. Regel: Der
oberste `../pruefen.py` lädt nach seinem eigenen Lauf `macos/pruefen.py` mit `importlib` und ruft dessen `main()`; sein Exit ist der
höhere der beiden Werte. Ebenso ruft `../bau-faelle.py` nach seinem Lauf `macos/bau-faelle.py`. Vorbild ist
`rust/spec/macos-einschluss/pruefen.py`. Der Teil der obersten Dateien für die Teile A bis C ändert sich nicht. Die Änderung gehört zum
ersten Zug, der die obersten Dateien anfassen darf; dieser Abgleich ändert nur Text. Mit der Verkettung muss OPEN P7 im selben Zug
geschlossen werden, sonst führt die Positivliste dieses Texts eine Pflichtdatei, die die Referenz nicht kennt.

## Außentests (Mac-Gast-VM, frisch, ohne Netz; A150)

Keiner ist gelaufen. Sie ergänzen AM-1 bis AM-6 aus Teil C. Marke: braucht Prüfgerät (E3). Prüfgerät ist ein frischer Klon einer
macOS-VM, Gast 26.x, je Lauf neu und danach gelöscht, mit root und zwei Konten (Entscheid des Orchestrators, 16.12.2026). Gemessen
wird zuerst nur unter 26 (Einschluss-Vertrag, Fassung 2, F2-17).

| Nr | Ausgangslage | Handlung | Erwartet | Gemessen |
|---|---|---|---|---|
| AP-1 | VM ohne Netz, Paket mit Quarantäne, Prüfsumme in der Anleitung | Prüfsumme vergleichen; `sudo installer -pkg … -target /`; Mitschnitt aller Verbindungen | Rückgabe 0; 0 Verbindungen; 0 Dialoge außer dem Kennwort von `sudo` | Rückgabe, Mitschnitt, Bildschirmaufnahme der VM |
| AP-2 | wie AP-1, Zweitpaket mit geändertem Byte | Prüfsummenvergleich nach der Anleitung | Vergleich scheitert | Ausgabe von `shasum` |
| AP-3 | VM mit einem Konto `_wbhalter` mit Shell `/bin/zsh` | Installation | `preinstall` Code 24, nichts entpackt, `dscl` unverändert, `pkgutil --pkgs` ohne `werkbank.paket` | Rückgabe, Unified Log, `dscl` vorher und nachher |
| AP-4 | installiertes Paket | Doppelklick auf eine zweite Kopie mit Quarantäne; Systemeinstellungen „Datenschutz & Sicherheit“ ansehen | Wortlaut der Warnung festhalten; ob „Trotzdem öffnen“ erscheint (OPEN P2) | Bildschirmaufnahme |
| AP-5 | installiertes Paket | Meldung der Hintergrundobjekte; Systemeinstellungen „Anmeldeobjekte“ | Wortlaut und ob eine Eingabe verlangt wird (OPEN P4) | Bildschirmaufnahme, `sfltool dumpbtm` als root |
| AP-6 | installiertes Paket mit Ablage | `werkbank-entfernen`, dann `werkbank-entfernen --purge`; Gegenprobe: vor `--purge` eine Datei mit uid von `_wbhalter` unter `/Users/Shared` | nach dem ersten: Ablage und Konto bleiben, keine Plist, kein Beleg; nach `--purge`: nichts; Gegenprobe: Konto bleibt, Code 23 | Listen, `dscl`, `pkgutil --pkgs`, Unified Log |
| AP-7 | Vorversion installiert, Dienste laufen | Aktualisierung mit `installer -pkg` | Dienste neu gestartet, Ablage unverändert, Konto unverändert | `launchctl print`, `stat`, `dscl` |

## Messungen am 04.12.2026 (Mac, macOS 27.2.1, Build 26B131; Test-pkg im eigenen Ordner, nichts installiert)

- `pkgbuild --root <baum> --identifier werkbank.paket --version 0.0.1 --install-location / --ownership recommended --scripts <skripte>`,
  danach `productbuild --package`: `PackageInfo` mit `relocatable="false"`, `auth="root"`, `overwrite-permissions="true"`; `Distribution` mit
  `customize="never"` und `hostArchitectures="x86_64,arm64"`.
- `lsbom` der Komponente: alle Einträge `0/0`, Plist `100644`, Programm `100755`, Ordner `40755`; dazu 6 Einträge `._*`.
- `xattr -l` nach `xattr -cr`: `com.apple.provenance` bleibt. Mit `ditto --noextattr --noqtn --norsrc` und mit `pkgbuild --filter '/\._'`
  bleiben es 6 Einträge `._*`.
- Zwei Läufe von `pkgbuild` mit gleichem Baum: verschiedene sha256.
- `pkgutil --check-signature`: `Status: no signature`, Rückgabe 1.
- `spctl --assess --type install -vv`: `rejected`, `source=no usable signature`, Rückgabe 3, mit und ohne `com.apple.quarantine`.
- `syspolicy_check distribution <pkg>`: „does not work directly on installer packages“.

## Messungen am 21.12.2026 (Mac, macOS 27.2.1; eigene Ordner, nichts installiert, Verzeichnisdienst nur gelesen)

- `pkgbuild --root` über einen gestuften Baum aus 4 Dateien und 3 Ordnern: Stückliste mit 4 zusätzlichen Einträgen `._*` (9 Einträge, davon 4 AppleDouble);
  `Payload` ist ein gzip-cpio im Format odc; `pkgutil --expand` lässt `Payload` ein Archiv und entpackt `Scripts` zu einem Ordner.
- `mkbom -i <liste> <bom>` baut eine Stückliste aus Zeilen in der Form von `lsbom` (Pfad, Modus, `uid/gid`, Größe, Prüfsumme); mit dem Ordner des
  Baums als Arbeitsordner stimmen Größe und Prüfsumme. `pkgutil --flatten <ordner> <pkg>` packt `Bom`, `Payload`, `PackageInfo` und `Scripts` wieder
  zu einer Komponente.
- Das fertige Produkt aus dem Bauweg: `Distribution` mit `customize="never"` und `hostArchitectures="arm64"` (die eigene Datei bleibt, `productbuild`
  ergänzt `installKBytes`, ein zweites `pkg-ref` ohne Inhalt und `product`); `pkgutil --check-signature`: `Status: no signature`.
- `codesign -d -v` druckt keine Zeile `CDHash=`, `codesign -d -vvv` druckt `CDHash=<40 Hexzeichen>`; ein mit `-s - -o runtime` signiertes Programm zeigt
  `flags=0x10002(adhoc,runtime)` und `TeamIdentifier=not set`.
- `dscl . -read /Users/<name> <schluessel>` für einen fehlenden Schlüssel: Zeile `No such key: <schluessel>`, Rückgabe 0; für einen fehlenden
  Eintrag: `DS Error: -14136 (eDSRecordNotFound)`, Rückgabe 56. Das Konto `nobody` zeigt `Password: *`, `UniqueID: -2`, kein `IsHidden`.
- `plutil -p` liest eine JSON-Datei und `plutil -insert konten.<uid> -json '{"person":null}' <datei>` ergänzt einen Eintrag (die Datei danach in einer
  Zeile).

## OPEN

- **P1. Saubere Nutzlast.** Messvorschlag: denselben Baum auf einem Bauhost ohne `com.apple.provenance` bauen (Läufer über `ssh` oder
  launchd, nicht aus einer App); `xattr -l` am Baum, `lsbom | grep -c '/\._'` an der Nutzlast. Erwartet 0. Sonst: Nutzlast mit `mkbom` und
  `cpio` selbst bauen (Vorschlag, nicht gemessen).
- **P2. Weg am Dialog vorbei unter der neuesten Fassung.** Gemessen ist nur macOS 26.5 (Doppelklick öffnet den Installer nicht). Messvorschlag
  AP-4 in einer VM mit der neuesten Fassung; danach steht der Wortlaut der Warnung fest in der Anleitung.
- **P3. Personen bei stiller Installation.** Bei Installation über MDM ist niemand an der Konsole, und `konten` bleibt leer. Vorschlag:
  `werkbank-einrichten --person <name>` als Administrator, ohne Paketneubau. Messvorschlag: `stat -f %u /dev/console` in einem
  `postinstall` bei Installation über `installer` im Terminal, über `ssh` und vor der Anmeldung; erwartet die uid der Person, die uid der
  Person (Sitzung an der Konsole) und 0. Entschieden (Entscheid des Orchestrators, 16.12.2026): der Vorschlag. Die Messung braucht Prüfgerät.
- **P4. Hintergrundobjekte.** Ob die Meldung eine Eingabe verlangt, ob eine Person ohne Adminrechte die Daemons in den Systemeinstellungen
  abschalten kann und wie unsignierte Daemons dort heißen (AP-5).
- **P5. Fälle des Prüfbefehls.** Die Prüfung `ablage` und der Zustand `neustart_schleife` brauchen neue Fälle `pruefung-macos-*` im
  Hauptordner und eine Änderung von `../referenz.py`; das gehört in den Bauschritt des Prüfbefehls.
- **P6. Eigene feste Signatur.** Wie A146, „Offen“; ohne Entscheidung bleibt jede Freigabe des Systems (TCC) an den `cdhash` gebunden und
  fragt nach jeder Aktualisierung neu. Nachtrag 16.12.2026: E2 legt Option A fest; Option C (eigenes Zertifikat) bleibt der Weg,
  wenn A146 sich ändert. Entschieden (Entscheid des Orchestrators, 16.12.2026): keine eigene Signatur.
- **P7. Fälle zur cdhash-Liste (Nachtrag 16.12.2026).** Geschlossen am 21.12.2026 für die Nutzlast: Die Referenz in `pruefen.py` führt
  `rollen-cdhash.json` als Pflichtdatei, die Fälle `macos-nutzlast-rollen-cdhash-fehlt` (`paket.nutzlast_fehlt`; vor der Änderung der Referenz rot,
  gemessen) und `macos-nutzlast-rollen-cdhash-0664` (`paket.nutzlast_modus`) und `macos-nutzlast-gut-start-vorlage` stehen im Generator. Offen
  bleibt die Form des Inhalts der Datei: Der Bauweg schreibt sie geschlossen (`fassung` 1, die vier Rollen, je Liste 40 kleine Hexzeichen, kein
  cdhash in zwei Rollen) und sein Test prüft das; ein Fall der Form dafür und ein Code brauchen eine Entscheidung.
- **P9. Einstieg in `paket.sh`.** Der Befehl `rust/paket.sh macos [--version] [--ausgabe]` (oben) ist nicht gebaut. Vorschlag für die Zeile in
  `paket.sh`: Rust bauen (`aarch64-apple-darwin`), `./gates.sh advisories-streng`, die Programme in einen Ordner stellen, dann
  `python3 -I paket/macos/bau_macos.py bauen --programme <ordner> --sbom <sbom-datei> --version <v> --ausgabe <ausgabe>`. `bau.py` bleibt unberührt.
- **P10. Inhalt der Startdatei `dienst-<uid>.json`.** Die Vorlage `werkbank.dienst.start.vorlage` nutzt die Form aus dem Dienst-Vertrag (DI1) und
  die Mindestform von `anfang` aus den Tests des Crates `dienst`; sie ist nicht gegen den gebauten `wb-dienst` gelaufen. Der Dienst-Teil legt den
  Inhalt nicht fest (nur Ort, Eigentümer und Modus).
- **P11. Rolle je Programm.** Die Zuordnung steht unter Entscheidung 8 (hergeleitet). Der Vertrag nennt nur die vier Rollen, nicht die Programme.
- **P12. Zusammengesetzte Komponente.** Die Komponente, aus der der Bauweg die `._`-Einträge entfernt hat (Punkt 4 des Bauwegs), ist am Mac
  nur entpackt und durch die Gegenprobe geprüft, nie mit `installer` installiert (keine VM, AP-1 bis AP-7 nicht gelaufen). Ein Bauhost ohne
  `com.apple.provenance` würde den Schritt ersparen (P1).
- **P13. `werkbank-einrichten --person`.** Der Vertrag (P3) und die Anleitung nennen den Befehl; das Programm gehört nicht zu diesem Bauweg
  und wurde nicht geprüft.
- **P8. `halter.json` und der Befehl für Konten unter Windows (Nachtrag 16.12.2026).** Unter Windows entsteht seit 15.12.2026 ein eigener
  Befehl, der `konten` mit Vorlage und Grenze schreibt; er steht noch nicht in diesem Stand des Paketvertrags. Unter macOS schreibt `postinstall` die Datei, und
  `werkbank-einrichten --person` ergänzt (P3). Entschieden (Entscheid des Orchestrators, 16.12.2026): getrennt lassen, bis der Windows-Befehl unter macOS gemessen
  ist.
