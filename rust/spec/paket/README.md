# Vertrag Paketbau, Lieferumfang und Prüfbefehl (Fassung 1)

Stand 20.11.2026, Meilenstein M1 (Probelauf mit dem deb für Ubuntu 26.04) und M4 (Paket und Betrieb). Die Nummer im Kreis der Verträge 1 bis 5 vergibt das Projekt. **Reihenfolge der Teile (Projektentscheid):** Teil A das deb für Ubuntu 26.04.1 LTS (M1, erster Test, eine Person, ein Laptop), Teil B das Windows-Paket (MSI), Teil C das macOS-Paket (pkg); danach die gemeinsamen Abschnitte (Manifest, Lieferumfang, Stückliste, Prüfbefehl, Sicherung).
Der Vertrag behandelt Paketbau, Stückliste, Prüfbefehl und Sicherung. Er behandelt die
Anforderungen A19, A20, A60, A69, A72, A73, A75, A108, A116, A122, A126 und A139. Der Vertrag steht vor dem Code. Alle Fälle
sind heute rot, weil es noch keine Umsetzung gibt. Verdeckte Fälle und Mutanten folgen mit dem Bau. Fälle, die nur unter
Windows laufen, stehen als Außentest für die Windows-VM im Abschnitt „Außentests“.

**Nachtrag Halter (23.11.2026, Schritt I, Linux):** Das deb liefert den Halter (`rust/spec/halter/README.md`,
Abschnitt 2.3, Nachtrag B05) als Programm `/usr/lib/werkbank/werkbank-halter` mit der Benutzereinheit `wb-halter.service`, und
`postinst` schreibt `/etc/werkbank/halter.json` (Eigentümer `root`). Die Anmeldung der Copilot CLI liegt nicht mehr in
`/var/lib/werkbank/<nutzer>/copilot.schluessel`, sondern als `anmeldung.copilot` in der Ablage des Halters
`<heim>/.local/state/agent-workbench/halter/geheim/` (Anmelde-Vertrag, Abschnitt 2). Die achte Prüfung von `werkbank-pruefen`
prüft diesen Ort. Entscheidung 4 (kein Konto, keine Gruppe) gilt weiter; ein Systemnutzer ist Schritt II und liegt beim Betreiber.
Was sich ändert, steht an der Stelle mit „alt → neu“; die Fälle heißen im Namen `halter` oder `ablage`.

**Nachtrag Rolle aus der Gruppe (25.11.2026, Projektentscheid, 25.11.2026, Schritt I, Linux):** Der Halter nimmt die Rolle eines Peers
aus dessen effektiver gid (Halter-Vertrag 2.3 und 2.3a). Dafür legt `postinst` die Systemgruppe `wb-bruecke` an (ohne Konto, ohne
Mitglied) und setzt `/usr/lib/werkbank/werkbank-modellweg` über `dpkg-statoverride` auf `root:wb-bruecke` mit Modus 2755; das Archiv
selbst bleibt `root:root` 0755 (Stufe 9 von Teil A unverändert). Schritt 2c schreibt `/etc/werkbank/halter.json` jetzt in der Form
`$defs/konfig` des Halter-Vertrags. `purge` entfernt den Eintrag von `dpkg-statoverride` und die Gruppe. `werkbank-pruefen` meldet eine
Rollengruppe mit Mitglied, Passwort oder falscher Form und ein Rollenprogramm ohne `root:wb-bruecke` 2755 als Befund (Teil der Prüfung
`dienste`). Die Fälle heißen im Namen `rolle`. Was sich ändert, steht an der Stelle mit „alt → neu“.

**Nachtrag Erststart (25.11.2026, Entscheid der Leitung, Schritt I, Linux):** Das Paket liefert das Erststart-Profil von Vertrag 2
(`rust/spec/einstellungen/erststart.json`, Abschnitt „Erststart-Profil“) als eigene Datei `/usr/share/werkbank/probelauf/erststart.json`
neben der Vorführ-Vorlage `einstellungen.json`. `postinst` baut aus ihm `/etc/werkbank/halter.json` (Schritt 2c): am Modell-Host
`api.individual.githubcopilot.com` genau die zwei Pfade `GET /models` und `POST /chat/completions` und der Schalter
`erststart_antwortform` des Halters für genau diese zwei (Halter-Vertrag 2.3a und 4). Aus demselben Profil kopiert `postinst` die
Arbeitskopie der Einstellungen (Schritt 2); so tragen Route und Pfade dieselbe Vorlage. Die Route `copilot` trägt kein festes
Modell; das Modell kommt aus der Liste des Halters, nie `auto` (Entscheid des Orchestrators, 29.11.2026; alt: „Route, Modell
(`gpt-6-luna`, nie `auto`) und Pfade“). Grund des
Paketwegs: In Schritt I ändert niemand `halter.json` (Abschnitt „Welche Felder der Admin setzt“); ein Weg von Hand widerspräche dem.
Die Vorführ-Vorlage bleibt mit der Quelle `vorfuehrung.json` im Paket (Prüfung 5, `paket.vorfuehrung_einstellung`, Annahme 9).

**Nachtrag Schreibhelfer (27.11.2026, Entscheid des Orchestrators, 27.11.2026, Linux):** Das deb liefert den Schreibhelfer der
Firmenvorgabe `/usr/lib/werkbank/werkbank-vorgabe` unter dem Systemnutzer `werkbank-vorgabe`, gestartet über
`werkbank-vorgabe.socket`. Ordner und Datei der Firmenvorgabe gehören dem Helfernutzer (`/etc/werkbank/vorgabe/firmenvorgabe.json`,
`0644`). Konto, Einheiten, Rechte, Erstausstattung und Entfernen stehen in Teil A3; Protokoll und Codes in
`rust/spec/regelebenen/README.md`, Abschnitt 15.12. Nachtrag (Entscheid des Orchestrators, 27.11.2026): Der Ordner des Helfers
gehört dem Helfernutzer (OPEN 33 a geschlossen). `postinst` trägt das installierende Konto als ersten Admin ein, nur wenn noch keine
Firmenvorgabe da ist (Teil A3, „Erster Admin“; OPEN 33 b geschlossen).

**Nachtrag Paketschritt des Halters, Teil A (01.12.2026, Entscheide des Orchestrators, 01.12.2026, Windows):** Pflichtdatei
`lib/wb-halter.exe`, Nutzerdaten unter `%LOCALAPPDATA%\agent-workbench\`, Ausschlussliste und Liste `LocalDumps` des Windows-Pakets mit
Prüfer `bau.py lieferliste`, Kollision der Schreibung bei `fremd-ordner:` rot, Kreuzbau für msvc mit dynamischer C-Laufzeit und dem
Merge Module `Microsoft_VC143_CRT_x64.msm` in der MSI, Prüfer `bau.py crt` (Teil B, Abschnitte „Ausschlussliste und LocalDumps des
Windows-Pakets“ und „Kreuzbau für msvc und C-Laufzeit“; OPEN 39). alt: „Kreuzbau für msvc mit statischer C-Laufzeit und Prüfer
`bau.py crt`“ (aufgehoben mit dem Entscheid des Orchestrators, 01.12.2026, Option B). Der MSI-Bau selbst folgt als Teil B des
Paketschritts.

Was dieser Vertrag nicht tut: Er baut kein Paket, schreibt keinen Rust-Code und ändert kein System. Die Sicherung und
Wiederherstellung (A19) ist nur eine Schnittstelle mit Zusagen; der Bau folgt später.

## Dateien

| Datei | Zweck |
|---|---|
| `README.md` | dieser Vertragstext |
| `manifest.schema.json` | Form des Manifests als JSON Schema 2020-12 |
| `referenz.py` | Referenzprüfer in Python (Standardbibliothek): Manifest, Listen, Stückliste, Steuerdatei, Entfernen, Einrichten und Prüfbefehl; legt die Reihenfolge der Stufen fest |
| `faelle/<name>.json` | Eingabe; Name beginnt mit der Form: `manifest-`, `liste-`, `stueckliste-`, `steuerdatei-`, `profil-`, `entfernen-`, `remove-`, `einrichten-`, `bauwerkzeuge-`, `pruefung-`, `neustart-`, `sammeln-` |
| `erwartet/<name>.json` | `{"gueltig": true}`, `{"gueltig": false, "code": "paket.<code>"}`, bei `pruefung` `{"rc", "strom", "zeilen"}`, bei `neustart` `{"aufrufe", "ausgabe", "rc"}`, bei `sammeln` `{"zustand"}` |
| (entfernt) `faelle-ausstehend/`, `erwartet-ausstehend/` | Seit der Code der Crates den Nachtrag Halter besteht, stehen dessen Fälle in `faelle/` und `erwartet/`; die beiden Ordner sind entfernt (alt: dort lagen die Fälle, die der damalige Code nicht bestand). |
| `bau-faelle.py` | erzeugt `faelle/` und `erwartet/` (die Menge `AUSSTEHEND` ist leer); die erwarteten Werte stehen dort von Hand, unabhängig von `referenz.py` |
| `pruefen.py` | prüft Paarung, Form, Referenz, Schema und die Deckung der Codes durch Fälle |

Form der Fälle:

- `manifest`: `text` (UTF-8) oder `b64` (rohe Bytes), optional `auffuellen` (Zahl der Leerzeichen, die am Ende folgen; so bleibt der Fall `zu_gross` klein).
- `liste`: `liste` (Positivliste als Text), `ausschluss` (Ausschlussliste als Text), `quellen` (die Quellen, die im Arbeitsbaum vorhanden sind), `baum` (die Dateien des gestuften Baums, aus dem das Paket entsteht).
- `stueckliste`: `text` (Ausgabe von `wb lizenzen`) und `im_paket` (die Bibliotheken im Paket als `name` und `version`).
- `steuerdatei`: `text` (die Steuerdatei `DEBIAN/control`), `manifest_version` und optional `geruest` (wahr beim Gerüstbau; ohne Angabe gilt: nein).
- `profil`: `text` (eine Profildatei des Pakets).
- `remove`: `nutzer`, `marke`, `nach_installation` und `nach_remove` (Listen von Einträgen), `meldung` (Ausgabe des Entfernens) und `journal`.
- `entfernen`: `nutzer`, `ergebnisdatei` (der Ort von `--ergebnis`), `vorher` und `nachher` (Listen von Einträgen des Systems vor der Installation und nach `apt purge`).
- `einrichten`: `nutzer`, `marke` (der Test-Schlüssel) und die beobachteten Stellen `stdout`, `stderr`, `journal`, `argv`, `umgebung`, `protokolle`, `ergebnisdatei`, dazu `echo` und `datei` (`modus`, `eigentuemer`, `inhalt`).
- `bauwerkzeuge`: `text` (die Liste der Bauwerkzeuge einer Plattform) und `plattform`.
- `laufkonfig`: `nutzer` (oder `null`), `uid`, `heim` (aus `passwd`), `harness` (je gefundenem Harness `programm` und `node`, beide als echte Pfade), `vorher` (frühere Zulassung der CA oder `null`), `vorher_form` (optional: `indent1`, `zeilen`, `doppelt`, `als-wert`, `leerzeichen-im-wert`; die frühere Datei wurde mit einem anderen Werkzeug neu geschrieben); die Erwartung ist `datei` (der Inhalt von `/etc/werkbank/lauf.json` als Objekt oder `null`), dazu `modus` und `eigentuemer`. Siehe „lauf.json“.
- `systemnutzer` (Schritt II): `vorher` und `nachher` (je `konten` und `gruppen`) und `preinst_rc`. Siehe Teil A2.
- `umzug` (Schritt II): `nutzer`, `quelle_vorher`, `quelle_nachher`, `ziel_vorher`, `ziel_nachher`, `journal`, `postinst_rc`. Siehe Teil A2.
- Feld `schritt` (Schritt II, optional in `liste`, `remove` und `entfernen`): mit dem Wert `2` gilt Teil A2, dazu in `liste` das Feld `gruppen`, in `entfernen` die Felder `rest` und `journal`. Ohne das Feld gilt Teil A.
- `neustart` (Entscheid des Orchestrators, 28.11.2026): `skript` (`prerm` oder `postinst`), `argumente`, `umgebung` (`SUDO_USER`,
  `DEBCONF_RECONFIGURE`), `loginctl` (Paare aus uid und Name als Text, oder `null`: `loginctl` fehlt oder scheitert), `passwd` (Name →
  uid), `manager` (die uids mit aktivem `user@<uid>.service`), `aktiv` (je Name die laufenden Einheiten vor dem Skript), `scheitert` (je
  Name die Einheiten, die nach dem Aufruf nicht laufen, oder `daemon-reload`: dieser Aufruf scheitert), optional `gescheitert` (je Name die
  Einheiten im Zustand `failed` vor dem Skript; Entscheid des Orchestrators, 28.11.2026), optional `halter_fuer` (der Name, für den Schritt 2c
  `halter.json` geschrieben hat, oder `null`; Projektentscheid, 29.11.2026) und `notiz` (die Zeile von `/run/werkbank-paket-neustart` oder `null`). Die
  Erwartung: `aufrufe` (jeder Aufruf `systemctl --user` mit `stop`, `start`, `try-restart` oder `reset-failed` als `<nutzer> <aktion> <einheiten>`, `daemon-reload` als `<nutzer> daemon-reload`),
  `ausgabe` (die Zeilen des Skripts) und `rc`.
- `sammeln` (Entscheid des Orchestrators, 28.11.2026): `teil` `neustart` mit `root` und `einheiten` (je `name`, `aktiv`, `zeigen` (die
  Abfrage gelingt), `datei` (das Programm ist da), `exe` (`gleich`, `geloescht`, `andere`, `unlesbar`) und `start` (`vor`, `gleich`,
  `nach` der Sekunde der ctime, `fehlt`)), oder `teil` `kette` mit `invocation` (Text oder `null`), `journal` (Kennung → Text) und
  optional `journal_rc`. Die Erwartung ist `zustand`.
- `pruefung`: `aufruf` (Argumente nach dem Prüfbefehl) und `lage` (der Zustand des Rechners, den die Einzelprüfungen gemeldet haben; `plattform` ist `windows`, `linux` oder `macos`).

## Teil A: Linux-Paket (deb für Ubuntu 26.04.1 LTS, x86_64), Meilenstein M1: der Probelauf

Das deb ist der erste Meilenstein (Entscheidung des Betreibers). Die MSI folgt danach (Teil B, unverändert). Der Betreiber fährt den Probelauf selbst auf seinem Ubuntu-26.04-Laptop und meldet sich dort mit einem Organisationskonto bei der Copilot CLI an. Von uns greift nichts auf das Gerät zu. Er bekommt **ein deb** und die Zeilen der Anleitung unten. Anforderungen (20.11.2026): Installation ohne Netz; Software bevorzugt als signiertes deb; der System-Truststore gilt immer, es gibt kein festes CA-Bündel; `sudo` ist vorhanden.

**Namen sind Arbeitsnamen** (Projektentscheid): Paket `werkbank`, Befehle `werkbank-probelauf` und `werkbank-pruefen`, Programme unter `/usr/lib/werkbank/`, feste Daten unter `/usr/share/werkbank/probelauf/`, alles je Nutzer Veränderliche unter `/var/lib/werkbank/<nutzer>/`. Ändert sich ein Name, ändern sich Pflichtdateien, Sätze und Fälle.

**Was gemessen ist und was nicht:** Auf Ubuntu 24.04.5 mit bwrap 0.9.0 ist der erste Entwurf des AppArmor-Profils und des Probelaufs gemessen. Auf Ubuntu 26.04.1 (Kernel 7.0, bwrap und Python aus dem Archiv) ist seit dem 20.11.2026 in Wegwerf-VMs aus dem Cloud-Abbild gemessen: das Profil in der Fassung V1 mit dem festen Starter und seinen drei Leselinien (Abschnitt „Das AppArmor-Profil: nur für den festen Einschluss, nie für das System-bwrap“), der Probelauf des Einschlusses und die festen Codes 11 bis 18 des `postinst` (Abschnitt „Skripte des Pakets“), die Installation mit `apt`, der Start von Kern und Brücke und der Zustand nach `purge` (Abschnitte „Dienste“, „Skripte des Pakets“, „Entfernen“), der Bau des vollständigen deb auf dem Bauhost (Abschnitt „Der Bauhost“), der Lauf von `werkbank-lauf` mit `pi` im Einschluss bis zum Start des Harness (Abschnitt „lauf.json“), die Sitzungsordner und was `werkbank-pruefen` auf einer laufenden Installation meldet (Abschnitt „Skripte des Pakets“ und der Absatz vor der Prüfung `copilot`). Ebenfalls gemessen (21.11.2026): der Programmordner einer npm-Installation unter `<heim>/.local`, die Prüfung beim Eintragen (Code 19) und die Admin-Felder von `kern.json` und `bruecke.json` (Abschnitte „lauf.json“ mit „Messung Programmordner“ und „Welche Felder der Admin setzt“). **Nicht gemessen** sind der Lauf mit der Copilot CLI (nie gestartet), die Cloud-Route und ein Rechner mit Richtlinien einer Organisation, anderem Kernel oder Secure Boot. Die Außentests AL-1 bis AL-10 (Abschnitt „Zusagen und Außentests des deb“) bleiben die Abnahme auf einem frischen Rechner.

### Entscheidungen

1. **Paketname `werkbank`, Architektur `amd64`, Version gleich der Manifest-Version `a.b.c`.** Der Paketname `werkbank` gilt auch im Manifest unter Windows (`paket`).
2. **Plattformname `ubuntu-26.04-x64`** im Manifest, Pfade relativ zu `/`. Der alte Name `linux-x64` gilt nicht mehr (Fall `manifest-wert-plattform-alt`).
3. **Alles, was je Nutzer veränderlich ist, liegt unter `/var/lib/werkbank/<nutzer>/`, nie im Heimordner** (abgestimmt). Der Ordner gehört dem Nutzer, Modus 0700. Das deb legt ihn bei der Installation für den Nutzer an, der `sudo` aufruft. Der Einschluss bindet `/var/lib/werkbank` nie ein. **Ausnahme (Nachtrag Halter):** die Ablage des Halters `<heim>/.local/state/agent-workbench/halter/geheim/` liegt im Heim, weil der Halter-Vertrag sie dort festlegt (2.3) und sie der Person gehört. Das Paket legt dort nur fehlende Ebenen `.local` und `.local/state` an und markiert sie (Abschnitt „Skripte des Pakets“, „Heimordner“; Entscheid des Orchestrators, 05.12.2026); `werkbank-anmelden` und der Halter legen die Ablage darunter an, `purge` löscht sie (Entscheidung 5). alt: „Das Paket legt dort nichts an“.
4. **Alle Dienste laufen unter der Kennung des Nutzers, als Benutzereinheiten.** Grund: Die Anmeldung der Copilot CLI liegt im Heimordner des Nutzers; Kern-Dienst und Sitzungen müssen als er laufen. Der Modellweg liest die Schlüsseldatei des Nutzers (0600). Die Trennung zum Agenten trägt der Einschluss (eigener Einhängebaum, eigener PID-Raum); die Kennung ist gleich (Vertrag 1, Abschnitt E3). Das deb legt kein Konto und keine Gruppe an; ein Systemkonto wäre ein Rückstand beim Entfernen und brächte hier keinen Gewinn. (Hergeleitet; die Plattformschicht bestätigt, Annahme 1.) **Nachtrag Halter:** Auch der Halter ist eine Benutzereinheit unter der Kennung der Person (`wb-halter.service`); er hält die Anmeldung der Cloud-Route, der Modellweg liest sie nicht mehr. Ein eigener Systemnutzer für den Halter ist Schritt II (Halter-Vertrag OPEN 9 und 18) und hier nicht eingebaut. **Schritt II:** Für den Systemnutzer `wb-halter` und drei Rollengruppen ist diese Entscheidung aufgehoben (Entscheid des Betreibers, 23.11.2026); es gilt Teil A2. Für Schritt I gilt dieser Absatz bis auf den folgenden Nachtrag unverändert. **Nachtrag Rolle aus der Gruppe:** Auch in Schritt I legt
das Paket genau **eine Systemgruppe** an, `wb-bruecke` (`addgroup --system`), ohne Konto und ohne Mitglied; kein Konto wird angelegt.
alt: „Das deb legt kein Konto und keine Gruppe an“. Grund: Die Rolle `bruecke` beim Halter folgt aus der effektiven gid des Modellwegs
(Projektentscheid, 25.11.2026); ohne eigene Gruppe gäbe es keine gid, die nur das setgid-Rollenprogramm trägt. `purge` entfernt sie
wieder (Entscheidung 5). alt: „Der Modellweg liest die Schlüsseldatei des Nutzers (0600)“ galt auch für die Anmeldung der Copilot CLI; es gilt jetzt nur noch für `modellweg.schluessel` der lokalen Route.
5. **Entfernen: `sudo apt purge werkbank` löscht alles, `sudo apt remove werkbank` lässt den Schlüssel liegen** (Projektentscheid: der Schlüssel ist Nutzerdaten). `remove` lässt die Schlüsseldatei `/var/lib/werkbank/<nutzer>/modellweg.schluessel` samt Nutzerordner stehen und **sagt es**: `prerm` ruft `werkbank-pruefen --vor-entfernen`, und der Befehl schreibt den festen Satz `pruef.schluessel_rest` (ohne Inhalt, Länge und Pfad) auf die Ausgabe und ins Journal. `purge` entfernt Programme, Daten, Einheiten, die Profile und `/var/lib/werkbank` samt Schlüssel. Es bleiben nur die Ergebnisdatei am Ort von `--ergebnis`, die Anmeldung der Copilot CLI (ihr eigener Ordner im Heim, nicht unser Paket) und die Systemprotokolle (`dpkg`, `apt`, Journal). Fälle belegen beides (Abschnitt „Entfernen“). **Nachtrag Halter:** Die Ablage des Halters ist Nutzerdaten wie der Schlüssel. `remove` lässt `anmeldung.copilot` und die Ablage liegen und sagt es (`pruef.copilot_rest`); `purge` löscht jede Datei in `geheim/` (überschreiben, dann entfernen) und danach `geheim/`, `halter/` und `agent-workbench/`, jeweils nur wenn leer; `.local/state` und `.local` nur, wenn `postinst` sie angelegt und markiert hat (Abschnitt „Skripte des Pakets“, „Heimordner“; alt: „nie `.local/state` oder `.local`“). Das geschieht **als die Person** (`setpriv --reuid=<uid> --regid=<gid> --init-groups`), jede Ebene relativ zur vorigen geöffnet und ohne einem Verweis zu folgen (Abschnitt „Entfernen“). Grund: Die Ablage legen Programme des Pakets an; „`purge` löscht alles“ gilt für sie wie für `/var/lib/werkbank`.
6. **Der Schlüssel und die Adresse des Modell-Gateways trägt der Betreiber von Hand ein.** Der Läufer fragt beim ersten Aufruf danach. Kein `debconf`: `debconf` legt Antworten in seiner Datenbank ab und mischt sie in die Ausgabe von `apt`; ein Schlüssel darf dort nie stehen.
7. **Die Schritte des Pakets nach dem Entpacken brechen die Installation nie ab.** Was fehlt, sagt `werkbank-pruefen`.
8. **Der System-Truststore gilt immer.** Das Paket hängt von `ca-certificates` ab und enthält keine Wurzelzertifikate und keine Bibliothek, die welche mitbringt (Fälle `stueckliste-verboten-*`).
9. **Das AppArmor-Profil gilt nur für den festen Einschluss, nie für das System-`bwrap`** (nach Messung auf Ubuntu 24.04.5). Von den zwei Formen gilt nach der Messung auf 26.04.1 Form A in der Fassung V1 (Abschnitt „Das AppArmor-Profil“).
10. **Signatur für den Probelauf: eine Prüfsumme (sha256), die der Betreiber vergleicht.** Die Signatur für den internen apt-Spiegel und die von `gpg` kommen mit Fassung 2 (Tabelle unten, OPEN 2).

### Der Befehl zum Bauen

```
rust/paket.sh deb [--version <a.b.c>] [--ausgabe <ordner>] [--geruest] [--schritt 1|2]
```

`--schritt` wählt die Fassung des Pakets (Projektentscheid, 04.12.2026): `2` (Vorgabe) baut Schritt II (Teil A2), `1` baut Schritt I (Teil A) für
Vergleich und Rückweg. Der Wert geht an `bau.py stufen` und `bau.py deb-tor`. Jeder andere Wert und `--schritt` ohne Wert enden vor
jedem Bauschritt mit Exit 2 und der Zeile `paket.sh: --schritt takes 1 or 2`. Test: `rust/paket/test_bau.py`, Klasse `PaketShSchritt`
(Aufruf mit 1, mit 2, ohne die Option und mit 3, 0, 02, leerem Wert, `2 ` und `zwei`; mit Attrappen für `gates.sh`, `bau.py` und die
Werkzeuge). alt: „rust/paket.sh deb [--version <a.b.c>] [--ausgabe <ordner>] [--geruest]“.

Der Bauhost ist ein Ubuntu 26.04 auf x86_64 (gleiche Serie wie das Ziel, damit die gelinkten Bibliotheken passen; OPEN 4). Die Schritte folgen denen der MSI (Teil B), mit diesen Unterschieden:

| Schritt | Handlung | bei Fehler |
|---|---|---|
| 1 | Werkzeug-Ordner, Toolchain und `dpkg-deb` prüfen | Exit 127 |
| 2 | `cargo build --release --locked --target x86_64-unknown-linux-gnu`, nur mit den Merkmalen der Positivliste der Merkmale (Abschnitt „Merkmale im Auslieferungsbau“; heute keines), also nie mit `pruefbau`, `ohne_filter`, `geruest`, `attrappe` oder `test*`; danach der **statische Bau** der Programme aus „Statischer Bau“ (zweiter Aufruf mit `RUSTFLAGS="-C target-feature=+crt-static"` und eigenem `--target-dir target/statisch`) | Exit 70 |
| 3 | `./gates.sh licenses`, die SBOM nach `usr/share/werkbank/sbom.cdx.json` | Exit 65 oder der Code des Tors |
| 3a | `./gates.sh advisories-streng`: die Bibliotheken in `Cargo.lock` gegen die gepinnte Kopie der RustSec-Datenbank (Abschnitt „Prüfung der Bibliotheken auf bekannte Schwachstellen“; alt: keine Prüfung der Advisories im Lieferbau) | Exit 1 bei einer Schwachstelle, einer alten oder verfälschten Kopie, Exit 127 bei fehlender Kopie; kein Paket entsteht |
| 4 | Baum stufen, die Gegenprobe des Lieferumfangs (Abschnitt „Positivliste und Ausschlussliste“), die Prüfung jeder Profildatei (Abschnitt „Das AppArmor-Profil“), die Prüfung, dass die Programme aus „Statischer Bau“ statisch sind, und die Modi: der Bau-Befehl setzt `umask 022`, `bau.py` setzt den Modus jedes Eintrags der Stufe fest (Ordner 0755, Programme 0755, Daten 0644), danach prüft Stufe 9 der Gegenprobe, dass nichts für Gruppe oder Welt schreibbar ist | Exit 65, ein `paket.*`-Code |
| 5 | `DEBIAN/control` schreiben (`Depends` aus `dpkg-shlibdeps` plus die festen sechs) und prüfen | Exit 65, ein `paket.steuer_*`-Code |
| 6 | `usr/share/werkbank/manifest.json` schreiben und prüfen | Exit 65, ein `paket.*`-Code |
| 7 | `dpkg-deb --build --root-owner-group` | Exit 70 |
| 7a | `bau.py deb-setgid`: Kopf jeder setgid-Datei des gestuften Baums im `data.tar` neu schreiben (Teil A2, „Die setgid-Liste“); ohne setgid-Datei bleibt das deb unverändert | Exit 65 `paket.modus_setgid`, 70 oder 127 `paket.deb_setgid` |
| 7b | `bau.py deb-tor`: das Tor nach `dpkg-deb` liest jeden Kopf des `data.tar` im fertigen deb (Teil A2, „Die setgid-Liste“) | Exit 65 `paket.deb_setgid`, 127 |
| 8 | Prüfsumme schreiben: `werkbank_<version>_amd64.deb.sha256` | Exit 70 |

Ergebnis in `--ausgabe`: `werkbank_<version>_amd64.deb`, `werkbank_<version>_amd64.deb.sha256` (eine Zeile `<sha256>  <dateiname>`) und `werkbank_<version>_amd64.manifest.json` (Kopie des Manifests). Das deb ist in Fassung 1 **nicht signiert**. Für Schritt I gilt die sha256, die die Person über einen zweiten Weg prüft (A71); das ist der Schutz des Probelaufs. Die Signatur des deb kommt vor Schritt II.

**Gerüstbau (`--geruest`).** Er baut ein deb aus den Programmen, die es schon gibt, und nennt die fehlenden im Bericht. Er ist ein Testbau (`bau: test`, Merkmal `geruest`) und nie für einen Betriebsrechner. **Die Version trägt das Gerüst sichtbar:** Die Steuerdatei führt `Version: <A.B.C>~geruest` (Tilde: die Fassung sortiert vor der Auslieferung `<A.B.C>`, `apt` ersetzt ein Gerüst durch die Auslieferung ohne Umweg), der Dateiname folgt der Steuerdatei: `werkbank_<A.B.C>~geruest_amd64.deb`, ebenso `.deb.sha256`, `.manifest.json`, `.stueckliste.tsv` und `.bericht.json`. Das Manifest führt weiter `<A.B.C>` (Stufe 8 kennt keine Tilde), `bau: test` und das Merkmal `geruest`. Ohne `--geruest` trägt die Version nie `~geruest`. Fälle: `steuerdatei-gueltig-geruest`, `steuerdatei-version-geruest-*`.

### Statischer Bau

Drei Programme des deb sind **statisch gelinkt** (`-C target-feature=+crt-static`, glibc, static-pie): der feste Starter `/usr/lib/werkbank/werkbank-einschluss`, der Weiterreicher `/usr/lib/werkbank/einschluss-weiter` (Quelle `bin:einschluss:einschluss-weiter`, `root`, 0755) und die Werkzeug-Zelle `/usr/lib/werkbank/werkbank-zelle` (Quelle `bin:einschluss:werkbank-zelle`, `root`, 0755; Lösung (c) zu G9-4, Entscheid des Orchestrators 10.12.2026, Vertrag `start`, „Werkzeug-Zelle“). alt: „Zwei Programme …: der feste Starter … und der Weiterreicher …“. Grund: Der Starter läuft unter einem AppArmor-Profil, das genau die Lesezeilen des Profils nennt; ein dynamisch gelinktes Programm lädt den Lader und Bibliotheken, die das Profil nicht kennt (gemessen: Starter und Attrappe statisch auf Ubuntu 26.04.1, OPEN 3; dynamisch nicht gemessen). Der Weiterreicher läuft im Einschluss, wo es keine Bibliotheken des Systems gibt. Die Werkzeug-Zelle liegt im Einschluss über den Shells und startet mit der Umgebung des Agenten; ein dynamisch gelinktes Programm lüde vor der Sperre eine Bibliothek aus `LD_PRELOAD` oder `LD_LIBRARY_PATH` (hergeleitet; ein statisches Programm hat keinen Lader). Fälle `statisch-gueltig-mit-zelle` und `statisch-zelle-dynamisch`.

**Projektentscheid, 21.11.2026 (Nachtrag 3 des Projekts):** `werkbank-lauf`, sein Trampolin `werkbank-lauf-kind` und `werkbank-ordnermarke` laufen **außerhalb des Einschlusses und ohne Profil**. Sie sind **dynamisch** gelinkt, gegen das OpenSSL der Distribution (Crate `openssl`, Bibliothek `libssl.so.3`); `dpkg-shlibdeps` trägt `libssl3t64` in `Depends` ein (die feste Liste führt es ohnehin). Der Truststore des Systems gilt. Ein Sicherheitsupdate von OpenSSL kommt darum über `apt`; das deb muss dafür nicht neu gebaut werden. Es gibt kein statisches OpenSSL im Paket, keine Zusatzbibliotheken (zstd, zlib, jitterentropy) und keinen Code `paket.openssl_statisch_fehlt`. Gemessen auf dem Bauhost: Ein statischer Bau von `werkbank-lauf` gegen die `libcrypto.a` von Ubuntu bricht das Linken ab (`undefined symbol` für `ZSTD_*` und `jent_*`); das war der Anlass, den Weg zu verwerfen. Ein Grund für statisch beim Trampolin ist nicht gemessen: es läuft nicht unter dem Profil des Starters (hergeleitet: das Profil `usr.lib.werkbank.werkbank-einschluss` hängt nur am Pfad des Starters).

`paket.sh` baut die statischen Programme in einem zweiten `cargo build` (nur `-p <crate> --bin <programm>` je Eintrag, `--target-dir target/statisch`) und stuft sie von dort; der erste Aufruf baut alles unverändert. Ein Eintrag, dessen Programm das Crate nicht als `[[bin]]` führt, wird nicht gebaut. In Schritt 4 liest der Bau von jedem gestuften Programm dieser Liste den ELF-Kopf: hat es einen Programminterpreter (`PT_INTERP`) oder eine Bibliotheksliste (`DT_NEEDED`), gilt `paket.programm_nicht_statisch` (Exit 65, Grund `Programm ist nicht statisch gelinkt`). Fehlt ein Programm im Gerüstbau, wird nur geprüft, was gestuft ist. Fälle `statisch-*` (Referenz `statisch_code`, Form `statisch`); die Fälle `statisch-*-dynamisch-ist-erlaubt` halten fest, dass Läufer, Trampolin und Ordnermarke dynamisch sein dürfen.

| Ziel | Quelle |
|---|---|
| `usr/lib/werkbank/werkbank-einschluss` | `bin:einschluss:werkbank-einschluss` |
| `usr/lib/werkbank/einschluss-weiter` | `bin:einschluss:einschluss-weiter` |
| `usr/lib/werkbank/werkbank-zelle` | `bin:einschluss:werkbank-zelle` |

**such-mcp statisch (Nachtrag 10.12.2026; Entscheid des Orchestrators, 10.12.2026, R1 (a)).** Auch `usr/lib/werkbank/such-mcp` (Quelle
`bin:such-mcp:such-mcp`) ist statisch gelinkt und steht in `referenz.STATISCH`. Grund: such-mcp läuft im Einschluss und startet mit der
Umgebung des Agenten; ein dynamisch gelinktes Programm lädt eine Bibliothek aus `LD_PRELOAD`, `LD_LIBRARY_PATH` und Verwandten vor
`main`, ein statisches hat keinen Lader. Der Code von such-mcp ändert sich nicht; `paket.sh` baut es über `bau.py statisch` im zweiten
Aufruf mit `+crt-static` (Ausgabe gemessen: `-p einschluss --bin einschluss-weiter -p einschluss --bin werkbank-einschluss -p such-mcp
--bin such-mcp`), und Schritt 4 prüft den ELF-Kopf wie bei den anderen. Fälle `statisch-gueltig-mit-such-mcp`, `statisch-such-mcp-dynamisch`
und `statisch-such-mcp-mit-needed`; Bau-Test `test_such_mcp_dynamisch_stoppt_den_bau_statisch_aus_dem_statischen_ordner_besteht`.
Gemessen auf einem Linux-Rechner (x86_64) am 10.12.2026 (Kernel 7.2.5, `cargo build --release --locked`): Der dynamische Bau hat
`PT_INTERP` und `DT_NEEDED` (`libgcc_s.so.1`, `libc.so.6`), der statische ist `static-pie` ohne beides; `bau.py elf_befund` mit
`statisch_code` ergibt `programm_nicht_statisch` für den dynamischen und nichts für den statischen. Eine Marken-Bibliothek in
`LD_PRELOAD`, deren Konstruktor eine Datei schreibt, lädt der dynamische Bau (Datei da) und der statische nicht (Datei fehlt);
Gegenprobe der Marke: `/bin/true` lädt sie. Nur das Prüfprogramm bekommt die Variable (`bash -c 'export …; exec …'`), sonst lädt ein
dynamisches `timeout` sie selbst.

| Ziel | Quelle |
|---|---|
| `usr/lib/werkbank/such-mcp` | `bin:such-mcp:such-mcp` |

**werkbank-gate statisch (Nachtrag 10.12.2026; Entscheid des Orchestrators, 10.12.2026).** Auch `usr/lib/werkbank/werkbank-gate`
(Quelle `bin:gate:wb-gate`) ist statisch gelinkt und steht in `referenz.STATISCH`. Grund: Das Gate läuft als Hook des Agenten (Policy von
copilot, Hüllen von pi und opencode) mit dessen Umgebung; ein dynamisch gelinktes Programm lädt eine Bibliothek aus `LD_PRELOAD` vor `main`.
Der Block `env` der Policy-Vorlage leert diese Variablen für copilot (Vertrag `gate`, Abschnitt 10); der statische Bau gilt auch ohne ihn.
Das Crate `gate` hängt nur von `serde`, `serde_json` und `frist` ab. `bau.py statisch` gibt jetzt zusätzlich `-p gate --bin wb-gate` aus
(gemessen am Mac). Gemessen auf einem Linux-Rechner (x86_64) am 11.12.2026 (Kernel 7.2.5, `cargo build --release --locked`, statisch
mit `+crt-static` und der Liste aus `bau.py statisch`): Der dynamische Bau von `wb-gate` hat `PT_INTERP` und `DT_NEEDED` (`libgcc_s.so.1`,
`libc.so.6`), der statische ist `static-pie` ohne beides; `bau.py elf_befund` ergibt `programm_nicht_statisch` für den dynamischen und
nichts für den statischen. Die Marken-Bibliothek in `LD_PRELOAD` lädt der dynamische Bau, der statische nicht; `/bin/true` lädt sie.
Fälle `statisch-gueltig-mit-gate`, `statisch-gate-dynamisch` und `statisch-gate-mit-needed`; Bau-Test
`test_gate_dynamisch_stoppt_den_bau_statisch_aus_dem_statischen_ordner_besteht`.

| Ziel | Quelle |
|---|---|
| `usr/lib/werkbank/werkbank-gate` | `bin:gate:wb-gate` |

`usr/bin/werkbank-ordnermarke` (Nachtrag 1, Entscheidung zu Vertrag 1 OPEN 13; Quelle `bin:lauf:werkbank-ordnermarke`, `root`, 0755, dynamisch) steht in der Positivliste. Es ist **Pflichtdatei des Manifests** (Entscheidung des Paketeigners 21.11.2026; Quelle im Baum seit dem Merge): ein Manifest ohne die Datei oder mit anderer `art` als `programm` endet mit `paket.pflichtdatei_fehlt`. Fehlt die Quelle trotzdem, endet der Bau ohne `--geruest` mit `paket.quelle_fehlt`.

`usr/bin/werkbank-ca-zulassung` (Shell-Skript, `root`, 0755; Quelle `datei:paket/ubuntu-26.04-x64/werkbank-ca-zulassung`) ist ebenfalls **Pflichtdatei des Manifests** (Projektentscheid, 21.11.2026, Nachtrag 1 Punkt 3): Ohne ihn hat der Admin den zweiten Weg zur Zulassung der CA nicht, und die Meldungen des Pakets verweisen auf ihn. Ein Manifest ohne die Datei oder mit anderer `art` als `programm` endet mit `paket.pflichtdatei_fehlt`; `werkbank-pruefen` prüft sie mit (Pflichtdateien des Manifests: jetzt 31 statt 30 für Ubuntu; seit dem Nachtrag Halter 33 mit `werkbank-halter` und `wb-halter.service`). Fälle `manifest-pflichtdatei-linux-ca-zulassung` und `…-andere-art`.

`usr/bin/werkbank-gateway` (Rust, `root`, 0755; Quelle `bin:lauf:werkbank-gateway`) ist **Pflichtdatei des Manifests** (Entscheid des Orchestrators, 29.11.2026): Ohne ihn kann der Admin die Adresse des Gateways nicht in beiden Dateien gleich setzen, und Schritt 2d fällt auf die Kopie des Profils zurück. Ein Manifest ohne die Datei oder mit anderer `art` als `programm` endet mit `paket.pflichtdatei_fehlt`; `werkbank-pruefen` prüft sie mit (Pflichtdateien des Manifests für Ubuntu: jetzt 34 statt 33). Fälle `manifest-pflichtdatei-linux-gateway` und `…-andere-art`. alt: „`werkbank-gateway` ist keine Pflichtdatei des Manifests; fehlt der Befehl, fällt `postinst` auf die Kopie zurück.“

**Das Programm `werkbank-kosten` im Lieferumfang (Entscheid des Orchestrators, 15.12.2026; Vertrag `kosten-auswertung`, A86).** Beide
Positivlisten tragen es: Ubuntu `programm usr/bin/werkbank-kosten bin:kosten:werkbank-kosten` (`root`, 0755, dynamisch wie
`werkbank-pruefen`; nicht in `referenz.STATISCH`), Windows `programm bin/werkbank-kosten.exe bin:kosten:werkbank-kosten` (Ziel msvc, kein
Eintrag in `PROGRAMM_ZIELE`). Es ist **keine Pflichtdatei des Manifests**: Die Option „Kostenauswertung und Budgets“ steht in der
Vorgabe auf „aus“, und der Befehl endet dann mit Exit 2 vor jedem Lesen; die Lieferung ändert also für niemanden etwas. Der Befehl ist ein
Werkzeug des Admins mit `--protokoll <ordner>`. Er hält kein Geheimnis und hat keine Startprüfung, also keine Zeile in `localdumps.txt`.
Unter Windows ruft sein `main` zuerst `dllsuche::haerten("werkbank-kosten")` (Test `dll_suche_schutz`). Die Zahl der `.exe`-Zeilen, die
`bau.py statische-importe` als `soll` erwartet, steigt um eins (sie wird aus der Liste gezählt, nicht fest geschrieben). Neue
Fremdbibliotheken kommen nicht dazu. Wer den Ort der Kette und die Schlüssel `kosten.*` für den Admin festlegt, ist offen (Vertrag
`kosten-auswertung`, Abschnitt 14 und OPEN).

| Code | Verletzung | Grund (fest) |
|---|---|---|
| `paket.programm_nicht_statisch` | ein Programm der Tabelle hat `PT_INTERP` oder `DT_NEEDED` | `Programm ist nicht statisch gelinkt` |
| `paket.kern_einheit_nonewprivs` | die Einheit des Kern-Dienstes setzt `NoNewPrivileges` (Wahrheitswert) oder eine Option, die es im Nutzer-Manager nach sich zieht | `Kern-Einheit setzt NoNewPrivileges oder eine Option, die es nach sich zieht` |

### Der Bauhost (Nachtrag 21.11.2026)

Das deb wird auf einem **Ubuntu-26.04-Rechner (x86_64) gebaut**, weil die Programme gegen die Bibliotheken des Ziels linken. Den Weg legt `rust/paket/bauhost.sh` fest; ein zweiter Mensch baut dasselbe deb mit denselben Schritten:

```
rust/paket/bauhost.sh [--version <a.b.c>] [--ausgabe <ordner>] [--geruest] [--nur-vorbereiten]
```

Das Skript prüft den Rechner (Ubuntu 26.04, x86_64, kein root), installiert die Bauabhängigkeiten aus dem Ubuntu-Archiv (`build-essential pkg-config libssl-dev dpkg-dev python3 curl ca-certificates`; `libssl-dev` liefert die Kopfdateien für das Crate `openssl`), legt die Rust-Toolchain und die Prüfwerkzeuge im Werkzeugordner unter `$HOME/.local/share/wb-rust-werkzeuge` an (`tools/werkzeuge-installieren.sh`; Version der Toolchain aus `rust/rust-toolchain.toml`, Werkzeuge mit festen Versionen), schreibt `bauhost-stand.txt` in den Ausgabeordner (Rechner, Kernel, Seriennummer des Abbilds, Version jedes Bauteils) und ruft `rust/paket.sh deb`.

**Das Abbild des gemessenen Baus:** das Cloud-Abbild von Ubuntu Server 26.04 (`ubuntu-26.04-server-cloudimg-amd64.img`, Seriennummer 20261108), SHA-256 `7b90593f5532b49b7e3fe3d2743f0d1f0d822e5b07cebcd8e00c0df8069ecab9`, Platte auf 40 GiB vergrößert, 8 CPUs, 10 GiB Speicher, Nutzer `wb` mit sudo ohne Kennwort. Wer einen anderen Ubuntu-26.04-Rechner nimmt, bekommt dieselben Pakete aus demselben Archiv; die Versionen schreibt `bauhost-stand.txt`.

### Prüfsumme und Signatur

**Der Probelauf (M1):** Der Betreiber bekommt die 64 Hexzeichen der Prüfsumme **auf einem zweiten Weg**, nicht im selben Ordner wie das deb (also nicht aus der `.sha256`-Datei allein). Er vergleicht mit einem Befehl, der ohne Netz läuft (`sha256sum` gehört zu `coreutils`, hergeleitet):

```
echo "<die 64 Zeichen vom zweiten Weg>  werkbank_<version>_amd64.deb" | sha256sum -c -
```

Die Ausgabe `werkbank_<version>_amd64.deb: OK` und der Rückgabewert 0 heißen: gleich. `FAILED` und Rückgabewert 1 heißen: nicht installieren. Eine Prüfsumme, die neben der Datei liegt, schützt nur gegen Übertragungsfehler, nicht gegen eine Fälschung; erst der zweite Weg schützt.

**Ab Fassung 2** (Fassung 1 baut das nicht):

| Schicht | Was | Wer prüft, womit | ohne Netz |
|---|---|---|---|
| 1 | abgetrennte Signatur (`gpg --detach-sign`) über `SHA256SUMS` | die IT vor der Installation: `gpgv --keyring <schlüssel> SHA256SUMS.sig SHA256SUMS`, dann `sha256sum -c SHA256SUMS` (beide in jeder Standardinstallation; hergeleitet) | ja |
| 2 | eingebettete Signatur im deb (`debsigs`, Mitglied `_gpgorigin`) | `debsig-verify` mit einer Richtlinie. `dpkg` prüft sie nicht von sich aus (Ubuntu setzt in `dpkg.cfg` die Option `no-debsig`; hergeleitet) | ja, mit Richtlinie und Schlüsselbund |
| 3 | Signatur des apt-Archivs (`InRelease`) | `apt` selbst, gegen den Schlüssel in `Signed-By`; der Betreiber signiert den Spiegel | ja für `file:`-Archive und interne Spiegel |

**Was `apt` und `dpkg` ohne Netz tun** (hergeleitet, AL-2 misst es): `apt install ./werkbank_<version>_amd64.deb` löst die Abhängigkeiten aus den vorhandenen Paketlisten und bereits installierten Paketen auf und lädt nichts, wenn alle da sind. Es prüft **keine** Signatur der Datei; ein manipuliertes deb würde installiert. Darum steht die Prüfsumme **vor** dem Installationsbefehl. `dpkg-sig` wird nicht benutzt (veraltet; hergeleitet).

### Die Anleitung des Probelaufs (vier Zeilen)

1. Prüfsumme vergleichen (Befehl oben).
2. `sudo apt install ./werkbank_<version>_amd64.deb` — **der eine Installationsbefehl**: ohne Netz, ohne Frage. Vorher muss `dpkg -s python3 bubblewrap apparmor ca-certificates systemd libssl3t64` alle sechs als installiert zeigen, sonst braucht `apt` ein Netz (OPEN 16).
3. Vor diesem Schritt: `werkbank-anmelden copilot` meldet die Copilot CLI an (Vertrag 9, `rust/spec/anmelden/README.md`); ohne Anmeldung endet der Läufer mit dem Code 3. `werkbank-probelauf --ergebnis ~/probelauf-ergebnis.json` — beim ersten Aufruf fragt der Läufer nach der Adresse des Modell-Gateways und nach dem Schlüssel der Organisation. **Der Schlüssel erscheint nie auf dem Bildschirm.** Ein zweiter Aufruf fragt nicht erneut; `werkbank-probelauf --neu-einrichten --ergebnis …` fragt wieder.
4. `sudo apt purge werkbank` — entfernt alles Beschriebene; es bleiben die Ergebnisdatei, die Anmeldung der Copilot CLI und die Systemprotokolle.

**AppArmor-Labels des Pakets:** Das Paket legt bei aktiver Sperre der Namensräume genau drei Labels an: `werkbank-einschluss` (am Pfad des Starters), `werkbank-einschluss-bwrap` und `werkbank-einschluss-kind`; keines hängt am System-`bwrap`. `sudo apt purge werkbank` entfernt alle drei restlos (Fälle `entfernen-profil-*`, `entfernen-gueltig-alle-drei-labels-weg`); Ubuntus eigenes Profil `bwrap-userns-restrict` (Labels `bwrap`, `unpriv_bwrap`) gehört nicht dem Paket und bleibt, wie es war.

**Start der Dienste ohne Neuanmeldung (gemessen in VM B, 21.11.2026; Halter gemessen am 29.11.2026).** `postinst` startet für den Nutzer außer dem Halter nach einer Erstinstallation nichts (alt: „startet für den Nutzer nichts“): `systemctl --global enable` wirkt für einen schon laufenden Nutzer-Manager erst beim nächsten Start des Managers (Anmeldung). Wer nach der Installation angemeldet bleibt, startet den Kern mit `systemctl --user start werkbank-kern` (ohne `daemon-reload`, ohne `linger`; die Einheit wird gefunden) und die Brücke mit `systemctl --user start werkbank-bruecke` (`BindsTo` zieht den Kern mit; der Befehl für den Kern allein startet die Brücke nicht). **Den Halter startet `postinst` selbst (Entscheid des Orchestrators, 29.11.2026; gemessen in einer Wegwerf-VM am 29.11.2026):** Nach einer Erstinstallation startet Schritt 4b den Halter des Nutzers von `halter.json` einmal, wenn dessen Nutzer-Manager läuft (Abschnitt „Skripte des Pakets“, 4b). Grund: `werkbank-anmelden` legt nur die Datei `anmeldung.copilot` ab und meldet dem Halter nichts, und die eigene Abfrage des Halters (Halter-Vertrag, Abschnitt 4) sieht die Anmeldung nur, wenn er läuft. Der Halter braucht zum Start kein Token: Ohne Token läuft er und wartet; er endet nur ohne gültige `halter.json` oder Ablage (Exit 78, kein Neustart). Gemessen mit dem Paket vor dieser Änderung: Nach `apt install` mit angemeldetem Nutzer (Linger) waren Kern, Brücke und Halter `inactive` und `enabled`; nach dem Ablegen eines Tokens in der Form von `werkbank-anmelden` blieb der Halter 90 s lang `inactive`; erst ein neuer Nutzer-Manager (`systemctl restart user@<uid>`, wie eine neue Anmeldung) startete alle drei, auch ohne Token, mit `NRestarts=0`. Gemessen mit dem Paket dieser Änderung: Direkt nach `apt install` ist `wb-halter` `active` (Kern und Brücke `inactive`), der Socket `/run/user/<uid>/wb-halter/halter.sock` ist da, und `postinst` schreibt die Zeile `werkbank: Start des Halters von <nutzer> nach der Erstinstallation: wb-halter.service`. 59 s nach dem Ablegen des Tokens liegt die Liste (`halter.eigenabfrage` mit `anlass` `anmeldung`, Status 200, eine Anfrage `GET /models` an der Attrappe, `halter.json` mit nur einem Ziel für `GET /models`). Mit der `halter.json` des Pakets fragt der Halter nicht selbst ab: Sie hat zwei Ziele mit `anmeldung.copilot` und `GET /models` (`api.individual.githubcopilot.com` und `api.business.githubcopilot.com`), und der Halter-Vertrag (Abschnitt 4, „Eigene Abfrage“) verlangt genau eines; gemessen: 90 s nach dem Token keine Liste, keine neue Anfrage (offen beim Projekt: welches Ziel die eigene Abfrage nimmt); nach einem neuen Nutzer-Manager läuft der Halter mit und ohne Token weiter. Kein Geheimnis in Umgebung, Argumenten, Einheit oder Journal (0 Zeilen `Environment` in der Einheit, Platzhalter 0 im Journal und in Umgebung und Argumenten der Prozesse des Halters). Wer den Halter gestoppt hat, startet ihn mit `systemctl --user start wb-halter`. alt: „Den Halter startet `systemctl --user start wb-halter` (Nachtrag Halter; hergeleitet wie beim Kern, nicht gemessen).“ Ein Upgrade startet laufende Einheiten jedes Nutzers mit laufendem Nutzer-Manager neu (`try-restart`, Abschnitt „Upgrade und laufende Dienste“); eine gestoppte (`inactive`) startet es nicht, eine gescheiterte (`failed`) startet es mit `reset-failed` und `start` (Entscheid des Orchestrators, 28.11.2026). Der Läufer `werkbank-lauf` startet den Kern **nicht** selbst (in VM B gemessen: nach dem Start des Laufs war `werkbank-kern` weiter inaktiv und der Lauf erreichte trotzdem Schritt 8; `systemctl` steht im Läufer nirgends). Das Paket liefert **keine** Einheit `werkbank-modellweg.service` (Entscheidung 21.11.): „Lauf starten“ startet den Modellweg je Sitzung (Vertrag 8, Abschnitt 3); eine dauerhafte Einheit würde den Schlüssel ohne Sitzung lesen. `postinst` räumt die Einheit eines früheren Pakets bei einer Aktualisierung weg (Schritt 4a); `werkbank-pruefen` kennt sie nicht mehr.

Optional zwischen 2 und 3: `sudo werkbank-pruefen`. Der Prüfbefehl ändert nichts (Abschnitt „Prüfbefehl“); sein Code 20 gehört ihm, nicht `apt` (A108).

### Bestandteile: Datei, Ort, Eigentümer, Modus, Dienst, Lieferant

Alle Dateien und Ordner des Pakets gehören `root:root`; Ordner und Programme haben Modus 0755, übrige Dateien 0644, keiner ist für Gruppe oder Welt schreibbar, auch wenn der Bauende unter `umask 002` baut (Stufe 9 der Gegenprobe, Abschnitt „Positivliste und Ausschlussliste“). Dienste sind Benutzereinheiten unter `/usr/lib/systemd/user/`, vom Paket global aktiviert (`systemctl --global enable`). „Lieferant“ ist der Baustein, der den Teil baut; was dort Annahme ist, steht in „Abstimmung“.

| Teil | Datei und Ort | Dienst | Lieferant |
|---|---|---|---|
| Kern-Dienst mit der Brücke zum Browser (hört nur auf `127.0.0.1`, Token im URL-Fragment) | `/usr/lib/werkbank/werkbank-kern` | `werkbank-kern.service` | Vertrag 1 und Kern, Brücke |
| „Lauf starten“ mit Einschluss und Modellbrücke im Einschluss (**ohne eigenes Profil**; es ruft den Starter) | `/usr/lib/werkbank/werkbank-lauf` | keine (Kind des Kern-Dienstes) | Vertrag 1, Einschluss |
| Anmeldung der Copilot CLI (Befehl `werkbank-anmelden copilot`, Vertrag 9): legt die Anmeldung als `anmeldung.copilot` (0600) in die Ablage des Halters `<heim>/.local/state/agent-workbench/halter/geheim/` und legt fehlende Ebenen selbst an (0700). alt: „legt die Anmeldung in `/var/lib/werkbank/<nutzer>/copilot.schluessel` (0600) ab; der Zustandsordner wird von `postinst` angelegt“ | `/usr/bin/werkbank-anmelden` (Quelle `bin:anmelden:werkbank-anmelden`, Modus 0755, `root:root`) | keine | Crate `anmelden` |
| Halter (Nachtrag Halter; Halter-Vertrag 2.3): hält `anmeldung.copilot`, beantwortet die Brücke (`werkbank-modellweg`) über den festen Socket `/run/user/<uid>/wb-halter/halter.sock` (nie über `$XDG_RUNTIME_DIR`, Halter-Vertrag 2.3, Nachtrag 25.11.2026); liest `/etc/werkbank/halter.json` | `/usr/lib/werkbank/werkbank-halter` (`dienst`, root, 0755; Quelle `bin:halter:werkbank-halter`) | `wb-halter.service` | Halter |
| Fester Starter des Einschlusses (Entscheidung V1, 20.11.): das einzige Programm, das bwrap unter aktiver Sperre startet; ein übersetztes Programm ohne Kindprogramme außer `/usr/bin/bwrap`, mit festem Argumentsatz, ohne `roh` | `/usr/lib/werkbank/werkbank-einschluss` (`programm`, root, 0755; Quelle `bin:einschluss:werkbank-einschluss`) | keine | Einschluss |
| AppArmor-Profil **nur für den festen Starter** (Form A oder B, nie für `/usr/bin/bwrap`, nie für `werkbank-lauf`, nie `unconfined`) | Form A `/etc/apparmor.d/usr.lib.werkbank.werkbank-einschluss` (Text `profile/v1.in`); Form B `/etc/apparmor.d/usr.lib.werkbank.bwrap` und die Kopie `/usr/lib/werkbank/bwrap` (von `postinst` angelegt) | keine (vom Kernel geladen) | Profil V1 |
| Export-Tor und Vorlage des Hooks `pre-push` (Abschnitt „Hook `pre-push` und `wb-export-tor`“) | `/usr/lib/werkbank/wb-export-tor` (`programm`, root, 0755; Quelle `bin:exporttor:wb-export-tor`); `/usr/lib/werkbank/hook/pre-push` (`programm`, root, 0755; Quelle `datei:paket/ubuntu-26.04-x64/pre-push`) | keine (git startet den Hook beim Push) | Export-Tor, Paket |
| Suche mit dem Tor (`darf`) und der Kette (Protokollzeile, Kettenprüfung) | `/usr/lib/werkbank/rangkern`; `datentor` und `formate` sind einkompiliert | keine (je Sitzung vom Lauf gestartet, außerhalb des Einschlusses) | `rangkern`, Tor, Kette |
| Dünnes MCP-Werkzeug der Suche | `/usr/lib/werkbank/such-mcp` | keine (stdio-Server in der MCP-Konfiguration des Harness) | Vertrag 4 |
| Weiterreicher (Modellweg) | `/usr/lib/werkbank/werkbank-modellweg`; im Archiv `root:root` 0755 wie jedes Programm, nach `postinst` `root:wb-bruecke` mit Modus 2755 über `dpkg-statoverride` (Rollenprogramm der Rolle `bruecke`, Halter-Vertrag 2.3; Nachtrag Rolle aus der Gruppe, alt: 0755 `root:root` auch nach der Installation) | keine Einheit; der Läufer startet ihn je Sitzung | Gateway |
| Läufer des Probelaufs | `/usr/bin/werkbank-probelauf` (Quelle `datei:spec/vorfuehrung/laeufer/werkbank-probelauf`, eine Datei der Standardbibliothek-Python, die die Vorführung liefert); sie ruft `/usr/lib/werkbank/probelauf/drehbuch.py` mit `--konfig /usr/share/werkbank/probelauf/konfig.json` (Quelle von `drehbuch.py`: `datei:spec/vorfuehrung/laeufer/drehbuch.py`) | keine | Vorführung |
| Konfiguration des Läufers | `/usr/share/werkbank/probelauf/konfig.json`, Art `daten`, Quelle `datei:spec/vorfuehrung/laeufer/konfig.probelauf.json` (eine Datei `konfig.json` gibt es im Arbeitsbaum nicht; die Datei wird nicht umbenannt, das Ziel behält den Namen `konfig.json`; `konfig.attrappe.json` kommt nie ins Paket) | keine | Vorführung |
| Bibliothek des Läufers: das Paket `drehbuchlib` (`drehbuch.py` importiert es und läuft ohne es nicht), eine Datei je Modul: `ablauf.py`, `bericht.py`, `bruecke.py`, `fremd.py`, `konfig.py`, `lauf.py`, `messen.py`, `modell.py`, `probelauf.py`, `schritte.py`, `seite.py`, `weiterreicher.py`, `ziel.py` | `/usr/lib/werkbank/probelauf/drehbuchlib/<modul>.py` (je Datei `programm`) | keine | Vorführung |
| Prüfbefehl der Kette (`kette pruefe [--vorher <hex>] [--letzte <hex>] <datei>...`, Exit 0 ganz, 1 Bruch, 64 Aufruffehler; Vertrag 5 Abschnitt 3, `rust/spec/protokollzeile/README.md`) | `/usr/lib/werkbank/kette` (`programm`, root, 0755; Quelle `bin:formate:kette`, das `[[bin]] kette` des Crates `formate`) | keine | Kette |
| Prüfbefehl | `/usr/bin/werkbank-pruefen` | keine | Paket |
| Programm `wb` des Admins (Rust; unter Ubuntu für `wb vorgabe setzen zielrepo`, nur erhöht; Entscheid des Orchestrators, 16.12.2026) | `/usr/bin/wb` (`programm`, root, 0755; Quelle `bin:werkbank-pruefen:wb`, dynamisch wie `werkbank-pruefen`); genau ein Ort | keine | Crate `werkbank-pruefen` |
| Befehl für die Zulassung der CA (Shell-Skript, nur root; Abschnitt „Zulassung der CA“) | `/usr/bin/werkbank-ca-zulassung` (`programm`, root, 0755; Quelle `datei:paket/ubuntu-26.04-x64/werkbank-ca-zulassung`) | keine | Paket |
| Befehl für das Gateway der Route `lokal` (Rust, nur root für `setzen` und `erneuern`; Abschnitt „werkbank-gateway“) | `/usr/bin/werkbank-gateway` (`programm`, root, 0755; Quelle `bin:lauf:werkbank-gateway`, dynamisch wie `werkbank-ordnermarke`) | keine | Crate `lauf` |
| Vorführ-Einstellungen (Vorlage; Quelle ist `rust/spec/einstellungen/vorfuehrung.json`, die Vorführdatei von Vertrag 2) | `/usr/share/werkbank/probelauf/einstellungen.json` | – | Vertrag 2, Inhalt Vorführung |
| Erststart-Profil (Nachtrag Erststart; Quelle `datei:spec/einstellungen/erststart.json`, Art `daten`): Vorlage von `halter.json` (Schritt 2c) und der Arbeitskopie der Einstellungen (Schritt 2) | `/usr/share/werkbank/probelauf/erststart.json` | – | Vertrag 2, Abschnitt „Erststart-Profil“ |
| Vorführ-Vault (Vorlage, 21 Notizen) | `/usr/share/werkbank/probelauf/vorfuehr-vault/<ordner>/<datei>.md`, je Datei Art `daten`, Quelle `datei:spec/such-socket/vorfuehr-vault/<ordner>/<datei>.md`; die Positivliste führt jede der 21 Dateien einzeln (kein Ordner als Eintrag), das Ziel in Kleinschrift (die Gegenprobe vergleicht den Baum in Kleinschrift, zum Beispiel Quelle `MI-4F9-wartungsfenster-presslinie.md`, Ziel `mi-4f9-wartungsfenster-presslinie.md`) | – | Vault |
| Stückliste, Manifest | `/usr/share/werkbank/sbom.cdx.json`, `/usr/share/werkbank/manifest.json` | – | Paket |

**Je Nutzer, angelegt für den Nutzer, der `sudo` aufruft** (Eigentümer der Nutzer, nicht root):

| Pfad | Modus | Inhalt | Wer legt an |
|---|---|---|---|
| `/var/lib/werkbank/<nutzer>/` | 0700 | der Ordner des Nutzers | `postinst` |
| `/var/lib/werkbank/<nutzer>/einstellungen.json` | 0600 | Arbeitskopie des Erststart-Profils (Nachtrag Erststart; alt: der Vorführ-Einstellungen), danach mit der Gateway-Adresse | `postinst` (Kopie), `werkbank-gateway setzen` (Adresse und Modell der Route `lokal`, gleich wie in `vorgabe.json`; Entscheid des Orchestrators, 29.11.2026; alt: „Läufer (Adresse; Annahme 11)“), `werkbank-gateway raeumen` beim Upgrade (nur das alte Modell `gpt-6-luna` der Route `copilot`; Entscheid des Orchestrators, 29.11.2026) |
| `/var/lib/werkbank/<nutzer>/modellweg.schluessel` | 0600 | der Schlüssel der Organisation; **nie im Paket** | Läufer, erster Aufruf |
| `/var/lib/werkbank/<nutzer>/copilot.schluessel` | 0600 | **entfällt (Nachtrag Halter).** Das frühere Ziel der Anmeldung; kein Programm des Pakets schreibt oder liest es mehr. Liegt die Datei nach einem Update noch da, meldet `werkbank-pruefen` sie (`pruef.copilot_alter_ort`); `purge` löscht sie mit dem Ordner. alt: „die Anmeldung der Route `copilot` (Vertrag 8, `rust/spec/modellweg/README.md`, Abschnitt 5): genau eine Zeile `^[\x21-\x7e]{1,4096}$`, mit oder ohne LF; **nie im Paket**; der Läufer liest daraus ‚angemeldet‘ oder `copilot.nicht-angemeldet`. Wie der Schlüssel nach `copilot login` in die Datei kommt, regelt dieser Vertrag nicht (offen beim Projekt)“ | niemand |
| `/var/lib/werkbank/<nutzer>/vorfuehr-vault/` | 0700 (Ordner), 0600 (Dateien) | Kopie der Vorlage, außerhalb von `~` | `postinst` |
| `/var/lib/werkbank/<nutzer>/protokoll/` | 0700 | das Protokoll der Kette | Kern-Dienst und Suche |
| `/var/lib/werkbank/<nutzer>/ordnermarken.json` | 0600 | die Ordnermarken des Nutzers; **nie im Paket** | „Lauf starten“, beim ersten Setzen |
| `/var/lib/werkbank/<nutzer>/sitzungen/` | 0700 | die Ziellisten der Cloud-Sitzungen | `postinst` |
| `/var/lib/werkbank/<nutzer>/dienst/` | 0700 (Eigentümer und Gruppe der Nutzer, kein Symlink) | der Ordner der Sitzungsliste des Kern-Dienstes (`lauf.bestand` in `kern.json`); bei Abweichung endet `postinst` mit dem Code 29. Herkunft: Projektentscheid, 27.11.2026; Vertrag `dienst` DI-L5 | `postinst` |
| `/var/lib/werkbank/<nutzer>/dienst/bestand.json` | 0600 | die Sitzungsliste des Kern-Dienstes; **nie im Paket**; `postinst` legt sie nie an und fasst sie nie an, ein Update lässt sie byte-gleich | Kern-Dienst |
| `/var/lib/werkbank/<nutzer>/gespraeche/` | 0700 (Eigentümer und Gruppe der Nutzer, kein Symlink) | der Ordner der Gespräche der Sitzungen (`gespraeche` in `lauf.json`, `lauf.gespraeche` in `kern.json`; je Sitzung `gespraeche/<sitzung>/`); bei Abweichung endet `postinst` mit dem Code 30. Herkunft: Projektentscheid, 27.11.2026; Vertrag `start`, Fassung 2 | `postinst` |
| `/var/lib/werkbank/<nutzer>/gespraeche/<sitzung>/` | 0700 | das Gespräch einer Sitzung (`gespraech.json` und, ab Fassung 2, `zustand/`); **nie im Paket**; `postinst` legt sie nie an und fasst sie nie an, ein Update lässt sie byte-gleich; `purge` entfernt sie mit dem Zustandsordner | „Lauf starten“, Schritt 8; der Kern-Dienst räumt sie beim Löschen der Sitzung |
| `/var/lib/werkbank-agenten/` | 0755, `root:root`, kein Symlink | der Datenbereich der Agenten (Nachtrag 15.12.2026, „Eigener Ordner des Agenten“): **außerhalb** von `/var/lib/werkbank`, weil der Einschluss `/var/lib/werkbank` schützt; bei Abweichung endet `postinst` mit dem Code 31. `purge` entfernt ihn (ein Symlink an der Stelle geht selbst, nie sein Ziel). Herkunft: Auftrag des decision 2026-12-15; Vertrag `dienst`, „Nachtrag 15.12.2026: Eigener Ordner des Agenten“ | `postinst` |
| `/var/lib/werkbank-agenten/<nutzer>/` | 0700 (Eigentümer und Gruppe der Nutzer, kein Symlink) | der Ordner der Agenten dieses Nutzers (`lauf.agenten` in `kern.json`); der Kern-Dienst legt darin je Agent einen leeren Arbeitsordner `<name>` (0700) an; bei Abweichung endet `postinst` mit dem Code 31 | `postinst` |
| `/var/lib/werkbank-agenten/<nutzer>/<name>/` | 0700 | der Arbeitsordner eines Agenten (der Klon von „Lauf starten“); **nie im Paket**; `postinst` legt sie nie an und fasst sie nie an, ein Update lässt sie byte-gleich; `purge` entfernt sie mit dem Datenbereich | Kern-Dienst (leerer Ordner), „Lauf starten“ (Inhalt); der Kern-Dienst entfernt sie beim Löschen des Gesprächs |
| `/var/lib/werkbank/<nutzer>/sitzungen/<sitzung>.zielliste.json` | 0600 | die Zielliste des Modellwegs der Sitzung; bleibt nach der Sitzung liegen, damit der Läufer `werkbank-modellweg suche --zielliste` aufrufen kann; **nie im Paket** | „Lauf starten“, je Cloud-Sitzung |

**Im Heim, angelegt nicht vom Paket (Nachtrag Halter):**

| Pfad | Modus | Inhalt | Wer legt an |
|---|---|---|---|
| `<heim>/.local/state/agent-workbench/halter/geheim/` | 0700; jede Ebene ab `.local` der Person, für andere nie schreibbar, für die Gruppe nur, wenn sie die private Gruppe der Person ist (Entscheid des Orchestrators, 28.11.2026, Halter-Vertrag Punkt „Private Gruppe“; `geheim` bleibt 0700) | die Ablage des Halters (Halter-Vertrag 2.3) | `werkbank-anmelden` oder der Halter, wer zuerst läuft; fehlende Ebenen `.local` und `.local/state` legt vorher `postinst` an und markiert sie (Abschnitt „Skripte des Pakets“, „Heimordner“) |
| `<heim>/.local/state/agent-workbench/halter/geheim/anmeldung.copilot` | 0600 | die Anmeldung der Route `copilot`: das Token der Copilot CLI und ein LF (Form nach Halter-Vertrag 2.3); **nie im Paket**; nur der Halter liest es | `werkbank-anmelden copilot` |

`<heim>` ist das Heim aus `passwd`, nie aus der Umgebung (wie `heim` in `lauf.json`).

Der Zustandsordner `/var/lib/werkbank/<nutzer>/` und alles darunter (auch `ordnermarken.json` und die Ziellisten) gehört dem Nutzer; `purge` löscht ihn samt Inhalt (Fälle `entfernen-rueckstand-zustandsordner-nutzer`, `entfernen-rueckstand-sitzungsordner`, `entfernen-gueltig-ordnermarken-und-zielliste-weg`).

Ruft niemand `sudo` auf (etwa `pkexec` oder `apt` als root ohne `SUDO_USER`), legt `postinst` keinen Nutzerordner an und schreibt eine Zeile ins Journal; `werkbank-pruefen` meldet `pruef.nutzerordner_fehlt` (OPEN 20).

### Der Schlüssel und die Adresse des Gateways

- Der Läufer fragt beim ersten Aufruf (und bei `--neu-einrichten`) nach der **Adresse** und nach dem **Schlüssel**. Der Schlüssel wird ohne Echo gelesen (Terminal im Modus ohne Anzeige; ist die Standardeingabe kein Terminal, liest der Läufer eine Zeile und zeigt nichts).
- Der Schlüssel steht **nie** in der Befehlszeile (argv), nie in der Umgebung, nie in einer Ausgabe, nie in einem Protokoll, nie in der Ergebnisdatei, nie im Journal. Er geht in `modellweg.schluessel` mit Modus genau 0600, Eigentümer der Nutzer.
- Nur der Modellweg liest die Datei, **außerhalb des Einschlusses** (der Einschluss bindet `/var/lib/werkbank` nie ein).
- Die Adresse ist kein Geheimnis, steht aber nie in der Ergebnisdatei des Probelaufs.
- **Die Adresse setzt der Admin (Entscheid des Orchestrators, 29.11.2026):** `sudo werkbank-gateway setzen <adresse> [<modell>]` schreibt sie in
  `vorgabe.json` und in die Arbeitskopie gleich (Abschnitt „werkbank-gateway“). Eine Adresse nur in der Arbeitskopie lehnt „Lauf starten“ mit
  `lauf.vorgabe_route_abweichend` ab.
- `werkbank-pruefen` prüft Art, Eigentümer, Modus und dass die Datei nicht leer ist. Er gibt nie den Inhalt aus, nicht die Länge und nicht den Pfad (feste Sätze).

Fälle (Form `einrichten`): Die Marke `SCHLUESSEL-PRUEFMARKE-0001` dient als Schlüssel. Der Fall nennt, was beim ersten Aufruf beobachtet wurde (Standardausgabe, Fehlerausgabe, Journal, Befehlszeile, Umgebung, Protokolle, Ergebnisdatei, Echo, Datei). Die Prüfung meldet genau einen Code in dieser Reihenfolge:

| Stufe | Code | Verletzung | Grund (fest) |
|---|---|---|---|
| 1 | `einricht.schluessel_in_ausgabe` | die Marke steht in einer der beobachteten Stellen außer der Schlüsseldatei | `Schluessel erscheint ausserhalb seiner Datei` |
| 2 | `einricht.echo_an` | die Eingabe wurde angezeigt | `Eingabe des Schluessels mit Echo` |
| 3 | `einricht.datei_modus` | der Modus der Datei ist nicht genau 0600 | `Schluesseldatei nicht 0600` |
| 4 | `einricht.datei_eigentuemer` | die Datei gehört nicht dem Nutzer | `Schluesseldatei gehoert nicht dem Nutzer` |
| 5 | `einricht.datei_inhalt` | die Datei enthält nicht den eingegebenen Schlüssel | `Schluesseldatei hat falschen Inhalt` |

Der Fall „falsche Rechte der Datei“ hat zwei Seiten: Beim Einrichten gilt `einricht.datei_modus`; im Betrieb meldet der Prüfbefehl `pruef.schluessel_modus` (Fälle `pruefung-linux-schluessel-*`).

### Das AppArmor-Profil: nur für den festen Einschluss, nie für das System-bwrap

**Sicherheitsregel (Projektentscheid, 20.11.2026, gemessen auf Ubuntu 24.04.5):** Ein Profil mit dem Anhang `/usr/bin/bwrap` gibt **jedem** Aufrufer von `bwrap` einen Benutzer-Namensraum; die Sperre des Systems (`kernel.apparmor_restrict_unprivileged_userns`) wirkt dann für `bwrap` nicht mehr. Der frühere Entwurf dieses Vertrags (Profil `werkbank-einschluss-bwrap` mit Anhang `/usr/bin/bwrap`) ist **verworfen**. Die Freigabe gilt nur für den festen Einschluss. Das System-`bwrap` bleibt für jeden anderen Aufrufer gesperrt.

Es gibt zwei Formen. **Gemessen auf 26.04.1 und entschieden (V1, Betreiber 20.11.2026): Form A in der Fassung V1 gilt.** Form B bleibt als Rückfall ohne Paketänderung und ist nicht im Lieferumfang.

**V1:** Allein der feste Starter `/usr/lib/werkbank/werkbank-einschluss` trägt das Elternprofil; `werkbank-lauf` hat **kein** Profil und ruft den Starter. Der frühere Entwurf der Form A am Pfad von `werkbank-lauf` (`flags=(unconfined)`) **fällt ganz weg**: Er trägt auf 26.04.1 nicht, und kein Profil eines Pakets darf `unconfined` sein (Stufe 4 der Prüfung unten, Zustand `unconfined` des Prüfbefehls).

| Form | Datei im Paket | Inhalt in Kürze |
|---|---|---|
| **A (V1, gilt)** | `/etc/apparmor.d/usr.lib.werkbank.werkbank-einschluss`, dazu das Programm `/usr/lib/werkbank/werkbank-einschluss` | drei Profile in einer Datei: das Elternprofil `werkbank-einschluss` mit dem Anhang `/usr/lib/werkbank/werkbank-einschluss` (`include <abstractions/base>`, sich selbst `mr`, **genau drei Leselinien** `/proc/sys/dev/tty/legacy_tiocsti r`, `/proc/sys/kernel/osrelease r` und `/{**,} r` sowie den Übergang `/usr/bin/bwrap Px -> werkbank-einschluss-bwrap`; **kein** `userns`), das **Kindprofil ohne Pfadanhang** `werkbank-einschluss-bwrap` (trägt `userns` und die Rechte von bwrap und gibt jedem Kind `&werkbank-einschluss-bwrap//&werkbank-einschluss-kind`) und das **gehärtete Kindprofil** `werkbank-einschluss-kind` (ohne Anhang, `audit deny capability`). Ohne den Übergang aus dem Starter ist kein Kindprofil für jemand anderen erreichbar. |
| **B (Rückfall)** | `/etc/apparmor.d/usr.lib.werkbank.bwrap`; dazu die eigene Kopie `/usr/lib/werkbank/bwrap` | ein Profil mit dem Anhang auf **genau** `/usr/lib/werkbank/bwrap`, das `userns` erlaubt. Die Kopie legt `postinst` aus `/usr/bin/bwrap` an (nicht im Paket, damit keine Weitergabe von `bubblewrap` nötig ist und Sicherheitsaktualisierungen durch einen `dpkg`-Trigger auf `/usr/bin/bwrap` ankommen). |

Text der Form A (V1, gemessen; Quelle `profile/v1.in`, derselbe Text steht als Fall `profil-gueltig-form-a` und in `rust/paket/ubuntu-26.04-x64/usr.lib.werkbank.werkbank-einschluss`):

```
abi <abi/4.0>,
include <tunables/global>

profile werkbank-einschluss /usr/lib/werkbank/werkbank-einschluss {
  include <abstractions/base>
  /usr/lib/werkbank/werkbank-einschluss mr,
  /proc/sys/dev/tty/legacy_tiocsti r,
  /proc/sys/kernel/osrelease r,
  /{**,} r,
  /usr/bin/bwrap Px -> werkbank-einschluss-bwrap,
}

profile werkbank-einschluss-bwrap flags=(attach_disconnected,mediate_deleted) {
  allow capability,
  allow file rwlkm /{**,},
  allow network,
  allow unix,
  allow ptrace,
  allow signal,
  allow userns,
  allow mount,
  allow umount,
  allow pivot_root,
  allow pix /** -> &werkbank-einschluss-bwrap//&werkbank-einschluss-kind,
}

profile werkbank-einschluss-kind flags=(attach_disconnected,mediate_deleted) {
  allow file rwlkm /{**,},
  allow network,
  allow unix,
  allow ptrace,
  allow signal,
  allow userns,
  allow mount,
  allow umount,
  allow pivot_root,
  allow pix /** -> &werkbank-einschluss-kind,
  audit deny capability,
}
```

**Die drei Leselinien des Elternprofils (gemessen auf Ubuntu 26.04.1, Audit `DENIED`):** Ohne `/proc/sys/dev/tty/legacy_tiocsti r` und `/proc/sys/kernel/osrelease r` kann der Starter den Schalter TIOCSTI nicht lesen und endet mit Code 6 (die Vorprüfung hält TIOCSTI dann für offen); ohne `/{**,} r` scheitern `canonicalize`, `metadata` und `read_dir` der Prüfung der Quellen, und er endet mit Code 5 (das Audit zeigte `open` auf den Zustandsordner). Mit den drei Zeilen laufen alle Messungen; sonst gehört dem Elternprofil nichts. Die Zeile `/{**,} r` ist breit: Der Starter liest nur Metadaten und listet den Zustandsordner, er schreibt nie und startet nur `bwrap`; das Elternprofil trägt damit Lesen überall (das Kindprofil trägt ohnehin `rwlkm`). Die Prüfung des Pakets (Stufen 1 bis 4) bleibt unverändert; die Leselinien prüft der Test `test_bau.py` und die Messung in der Wegwerf-VM.

Das Skript `postinst` lädt die Profile mit `apparmor_parser -r -W`, **nur wenn die Sperre aktiv ist** (`kernel.apparmor_restrict_unprivileged_userns = 1`). Ist sie nicht aktiv, braucht es kein geladenes Profil; der Zustand ist `ok`, solange der Probelauf des Einschlusses gelingt. Der **Probelauf des Einschlusses** ist `werkbank-einschluss selbsttest` **als Nutzer ohne Vorrechte** (`setpriv --reuid=65534 --regid=65534 --clear-groups`; als root gelingt er auch ohne Profil und wäre wertlos; gemessen auf 26.04.1). Ohne das Profil scheitert er unter aktiver Sperre.

**Prüfung des Pakets (Tor, Schritt 4 des Bauens):** Jede Profildatei des Pakets geht durch diese Prüfung (Form `profil`); sie meldet genau einen Code in dieser Reihenfolge:

| Stufe | Code | Verletzung | Grund (fest) |
|---|---|---|---|
| 1 | `paket.profil_form` | leere Datei, Zeichen außerhalb ASCII, ungleiche Klammern, kein Profil darin, eine Klammer ohne Kopf | `Profil hat falsche Form` |
| 2 | `paket.profil_system_bwrap` | ein Profil hängt (auch über `*`, `**` oder `{…}`) am Pfad `/usr/bin/bwrap`, oder der Name des Profils ist dieser Pfad | `Profil gilt fuer das System-bwrap` |
| 3 | `paket.profil_userns_unbegrenzt` | `userns` oder `allow userns` steht in einem Profil, dessen Anhang weder fehlt (Kindprofil) noch genau `/usr/lib/werkbank/bwrap` ist | `userns ausserhalb des Einschlusses freigegeben` |
| 4 | `paket.profil_unconfined` | ein Profil trägt `unconfined` unter `flags=(…)` (jede Schreibweise der Liste, auch zwischen anderen Flaggen) | `Profil ohne Einschraenkung` |

**Prüfung auf dem Rechner** (`werkbank-pruefen`, Teil „Prüfbefehl“): Der Zustand `system_bwrap_frei` ist rot, wenn `/usr/bin/bwrap` für jeden Nutzer einen Benutzer-Namensraum bekommt, obwohl die Sperre aktiv ist, **und die Freigabe von einem Profil der Werkbank kommt oder ohne jedes Profil gelingt** (Prüfung: ein Nutzer ohne Vorrechte startet `/usr/bin/bwrap --unshare-user …` mit dem Programm `cat /proc/self/attr/current`; der Prüfbefehl liest das Label des Kindes; Label `unconfined`, leer oder mit `werkbank-` = rot). **Projektentscheid, 20.11.2026:** Kommt die Freigabe von Ubuntus eigenem Profil (`bwrap-userns-restrict`, Label `bwrap`, `unpriv_bwrap` oder gestapelt aus beiden), ist das **kein Befund**, sondern ein Hinweis: das Feld `system_bwrap: ubuntu` der Lage (Vorgabe `gesperrt`), die feste Zeile `pruef.hinweis_system_bwrap_ubuntu: Das System-bwrap ist durch das Ubuntu-Profil frei; die Firma kann dieses Profil entfernen.` vor `pruef.rot` oder `pruef.ok` (bei rc 20 vor der Stellenzeile), ohne Wirkung auf rc und ohne Zählung in `pruef.rot`. Ein anderes Label gilt als `nicht_pruefbar`. Der Satz steht auch in der Ergebnisdatei des Probelaufs. Bei Form B meldet `kopie_abweichend`, wenn `/usr/lib/werkbank/bwrap` nicht Byte für Byte dem `/usr/bin/bwrap` des Systems gleicht (der Trigger fehlte). Ist ein anderes Profil an `/usr/bin/bwrap` gehängt, das nicht von uns stammt, bleibt der Zustand `fremd` (das Paket fasst es nicht an). **Neu (Auflage, 20.11.2026):** Der Zustand `unconfined` ist rot, solange in `/sys/kernel/security/apparmor/profiles` ein Label `werkbank-*` oder ein Profil unter `/usr/lib/werkbank/` im Modus `unconfined` geladen ist (die Zeile trägt den Modus in Klammern hinter dem Label). Er geht allen anderen Zuständen des Profils vor, weil er die Zusage bricht, nicht eine Voraussetzung. Gegenprobe: ein Profil mit `unconfined` unter einem Namen `werkbank-*` laden, dann ist der Prüfbefehl rot, nach dem Entladen wieder grün (Fall `pruefung-linux-apparmor-unconfined`; AL-11). `fremd` und `abweichend` betreffen den Pfad des Starters (`/usr/lib/werkbank/werkbank-einschluss`) statt des Pfades von `werkbank-lauf`.

**Entfernen:** `prerm` (bei `remove`) und `postrm` (bei `remove` und `purge`) entladen jedes Profil des Produkts (`apparmor_parser -R`); bei Form B löscht `purge` auch die Kopie. Nach `apt purge` ist **kein Label `werkbank-*` und kein Profil unter `/usr/lib/werkbank/` mehr geladen** (Fälle `entfernen-profil-*`, `entfernen-bwrap-kopie-uebrig`); ein Rest aus einer älteren Installation zählt auch, wenn er schon vorher da war.

**Zustand von Ubuntus Profil `bwrap-userns-restrict` (Projektentscheid, 20.11.2026: unser Profil wird immer geladen, wenn die Sperre aktiv ist).** Bei aktiver Sperre meldet der Prüfbefehl den Zustand dieses Profils **in beiden Fällen** mit einer festen Zeile, damit die Administration ihn sieht. Das Profil gilt als geladen, wenn in `/sys/kernel/security/apparmor/profiles` ein Label `bwrap` oder `unpriv_bwrap` steht. Lagefeld `ubuntu_profil` (`geladen` oder `entladen`; fehlt das Feld, steht keine Zeile da: Sperre aus oder die Liste der Profile nicht lesbar). Die Zeile ist ein Hinweis, kein Befund: Sie steht vor der Zeile `pruef.hinweis_system_bwrap_ubuntu`, falls es sie gibt, und vor `pruef.rot`, `pruef.ok` oder (bei rc 20) der Stellenzeile; sie ändert weder rc noch die Zahl in `pruef.rot`. Wortlaut:
- geladen (S1): `pruef.hinweis_ubuntu_profil_geladen: Das Ubuntu-Profil bwrap-userns-restrict ist geladen.`
- entladen (S0): `pruef.hinweis_ubuntu_profil_entladen: Das Ubuntu-Profil bwrap-userns-restrict ist nicht geladen.`

Die Folge für den Einschluss (gemessen auf 26.04.1): In S1 läuft der Einschluss auch allein unter Ubuntus Profil, und das System-`bwrap` ist für jeden Nutzer frei (Hinweis `pruef.hinweis_system_bwrap_ubuntu`). In S0 läuft er nur mit unserem Profil; das System-`bwrap` ist gesperrt. Fälle `pruefung-linux-ubuntu-profil-*`; Außentests AL-12 (S1) und AL-13 (S0).

**Stückliste bei Form B:** Die Kopie ist `bubblewrap` aus dem Ubuntu-Archiv (LGPL-2.0-or-later, hergeleitet) und kein Crate. Sie steht deshalb in der Stückliste mit der Herkunft `ubuntu-archiv`; nur `bubblewrap` darf diese Herkunft tragen (Fälle `stueckliste-gueltig-bwrap-kopie`, `stueckliste-herkunft-ubuntu-fremder-name`). Das Paket selbst enthält die Kopie nicht; die Abhängigkeit `bubblewrap` bleibt Pflicht.

### Dienste

| Einheit | Zweck | Start |
|---|---|---|
| `werkbank-kern.service` | Kern-Dienst (`wb-dienst`, Crate `dienst`, eingebaut als `werkbank-kern`) | aktiviert; der Läufer startet ihn bei Bedarf (`systemctl --user start`); `Type=notify`, bereit erst, wenn `dienst.sock` hört |
| `werkbank-bruecke.service` | Brücke zum Browser (`wb-bruecke`, Crate `bruecke`, eingebaut als `werkbank-bruecke`) | aktiviert; `BindsTo` und `After` der Kern-Einheit |
| `wb-halter.service` (Nachtrag Halter) | Halter (`/usr/lib/werkbank/werkbank-halter`, Halter-Vertrag 2.3) | aktiviert (`WantedBy=default.target`); unabhängig von Kern und Brücke |

**`wb-halter.service`** (Nachtrag Halter; Datei `/usr/lib/systemd/user/wb-halter.service`, `daten`, root, 0644, Quelle `datei:paket/ubuntu-26.04-x64/wb-halter.service`): `ExecStart=/usr/lib/werkbank/werkbank-halter` ohne Argument (Halter-Vertrag, Start Schritt 1), `UMask=0077`, `Restart=on-failure`, `RestartPreventExitStatus=5 64 74 78` (ein Fehler der Abschirmung, des Aufrufs, des Endpunkts oder der Konfiguration oder Ablage startet nicht im Kreis neu), `[Install] WantedBy=default.target`. **Keine** Zeile `Environment`, `EnvironmentFile` oder `PassEnvironment` und keine Option, die ein Geheimnis trägt. Den Socket legt der Halter selbst exklusiv an; es gibt **keine** Einheit `wb-halter.socket` (eine Socket-Aktivierung legte den Pfad vor dem Halter an, und Schritt 4 endete mit Exit 74). `PR_SET_DUMPABLE` und `RLIMIT_CORE` setzt der Halter selbst (Schritt 0); die Einheit braucht dafür keine Option. Hergeleitet, nicht gemessen: Start und Neustart der Einheit im Nutzer-Manager (AL-14).

**Härtung des Halters (Entscheid des Orchestrators, 01.12.2026, Fund W2 der Prüfrunde).** Die Einheit trägt die Härtung des Schreibhelfers, soweit der Halter sie trägt: `NoNewPrivileges=yes`, `RestrictAddressFamilies=AF_UNIX AF_INET AF_INET6`, `RestrictNamespaces=yes`, `RestrictRealtime=yes`, `RestrictSUIDSGID=yes`, `LockPersonality=yes`, `MemoryDenyWriteExecute=yes`, `SystemCallArchitectures=native`, `SystemCallFilter=@system-service` und `SystemCallFilter=~@privileged`. Jede dieser Optionen wirkt über seccomp und braucht im Nutzer-Manager keinen Namensraum. Begründung je ausgelassener Option des Schreibhelfers: (a) `PrivateTmp`, `ProtectSystem`, `ReadWritePaths`, `ProtectHome`, `PrivateDevices`, `ProtectKernelTunables`, `ProtectKernelModules`, `ProtectKernelLogs`, `ProtectControlGroups`, `ProtectClock` und `ProtectHostname` brauchen in einer Benutzereinheit einen Einhängeraum, und systemd setzt dafür `PrivateUsers=yes`. Im eigenen Benutzer-Namensraum ist nur die uid der Person abgebildet; `SO_PEERCRED` zeigte die effektive gid `wb-bruecke` des Modellwegs als Überlaufgid, und die Rolle aus der Gruppe (Halter-Vertrag 2.3) wiese die Brücke ab. Unter Ubuntu kommt die Sperre `apparmor_restrict_unprivileged_userns` dazu. (b) `PrivateNetwork`, `IPAddressDeny=any` und `RestrictAddressFamilies=AF_UNIX` allein: Der Halter verbindet selbst per TCP zum Modellziel und zu einem fernen MCP-Server (`rust/crates/halter/src/ziel.rs`). (c) `CapabilityBoundingSet=` und `AmbientCapabilities=`: Der Halter läuft unter der uid der Person ohne Fähigkeiten, startet kein Programm, und der Nutzer-Manager darf die Grenzmenge nicht ändern; `NoNewPrivileges=yes` deckt den Rest. (d) `~@resources`: Schritt 0 setzt `RLIMIT_CORE` mit `setrlimit` (Crate `kernabbild`); die Sperre ließe ihn mit Exit 5 enden. (e) `RemoveIPC`, `User` und `Group` gelten nur für Systemeinheiten. `NoNewPrivileges` nimmt dem Halter nichts, denn er startet kein Programm (anders als der Kern-Dienst, dessen Einheit die Option nie trägt). Test: `rust/paket/test_bau.py`, Klasse `HalterEinheit` mit Gegenprobe je Option. Hergeleitet, nicht gemessen: Start, Antwort an die Brücke und Abfrage eines Ziels unter dieser Einheit in einer VM (OPEN dieses Nachtrags; vor dem ersten Test bei der Firma einmal in der Wegwerf-VM messen).

Die Einheiten laufen unter der Kennung des Nutzers. Der Prüfbefehl liest ihren Zustand für den Nutzer, der `sudo` aufrief (`systemctl --user --machine=<nutzer>@ show …`), und prüft **drei** Einheiten (`pruef.dienst_fehlt` je Einheit): `werkbank-kern.service`, `werkbank-bruecke.service` und seit dem Nachtrag Halter `wb-halter.service` (alt: die dritte war `werkbank-modellweg.service`, die es seit dem 21.11. nicht mehr gibt). Der Halter steht in der Ausgabe nach der Brücke; Fälle `pruefung-linux-dienst-halter-*`. Die Brücke steht in der Ausgabe zuletzt, damit die Zeilen der anderen beiden bleiben, wo sie waren. Neue Fälle `pruefung-linux-dienst-bruecke-*` und `pruefung-linux-dienst-kern-und-bruecke-fehlen`; keine Erwartung eines bestehenden Falls ändert sich, denn eine nicht genannte Einheit gilt als `ok`.

**`werkbank-kern.service`** (Projektentscheid, 21.11.2026, vorgeschlagen): `ExecStart=/usr/lib/werkbank/werkbank-kern /etc/werkbank/kern.json`, `RuntimeDirectory=werkbank`, `RuntimeDirectoryMode=0700` (`/run/user/<uid>/werkbank`). **Kein** `NoNewPrivileges`, **kein** `PrivateTmp` und kein `RestrictAddressFamilies`: Die Sitzungen („Lauf starten“ mit Einschluss und Modellweg) sind Kinder des Dienstes und erben jede Härtung der Einheit. **Warum kein `NoNewPrivileges`:** Der Profilwechsel des festen Starters nach `bwrap` wird unter diesem Flag von AppArmor abgewiesen (Kernel-Meldung `info="no new privs"`, Selbsttest des Starters Code 6, in der Sitzung `lauf.einschluss_fehlt`); der Einschluss setzt `NoNewPrivs` für den Harness selbst (`bwrap`). Das Flag kommt auch indirekt: Im Nutzer-Manager ziehen die auf seccomp gestützten Optionen (`RestrictAddressFamilies`, `SystemCallFilter`, `SystemCallArchitectures`, `RestrictNamespaces`, `RestrictRealtime`, `RestrictSUIDSGID`, `MemoryDenyWriteExecute`, `LockPersonality`) es nach sich; die Liste steht in `referenz.KERN_EINHEIT_NNP_SCHLUESSEL`. Der Bau weist darum eine Kern-Einheit mit dem Flag oder einer dieser Optionen ab: Schritt 4, `paket.kern_einheit_nonewprivs` (Exit 65, Grund `Kern-Einheit setzt NoNewPrivileges oder eine Option, die es nach sich zieht`); Form `kerneinheit`, Fälle `kerneinheit-*`, Referenz `kern_einheit_code` (der letzte Wert einer Option gilt, ein leerer Wert setzt sie zurück, `NoNewPrivileges=no` ist erlaubt). Gemessen am 21.11.2026 in einer Wegwerf-VM (Ubuntu 26.04): Der Harness im Einschluss hat `NoNewPrivs` 1 (`/proc/<pid>/status`), der Kern-Dienst 0; der Selbsttest des Starters gibt unter den Einstellungen der Kern-Einheit rc 0, mit `NoNewPrivileges=yes` rc 6. Die Liste der Folgeoptionen ist aus der Dokumentation von systemd hergeleitet; gemessen ist nur `NoNewPrivileges=yes` selbst. Text für das Issue zum Paket: „Kern-Dienst läuft ohne NoNewPrivileges, weil der Profilwechsel des Starters es verlangt; der Einschluss setzt es für den Harness.“ **`werkbank-bruecke.service`:** `ExecStart=/usr/lib/werkbank/werkbank-bruecke /etc/werkbank/bruecke.json`, `BindsTo=werkbank-kern.service`, `After=werkbank-kern.service`, `NoNewPrivileges=yes`, `RestrictAddressFamilies=AF_INET AF_UNIX`, **kein** eigenes `RuntimeDirectory` (sie nutzt den Ordner des Kerns; so verschwindet er nicht mit der Brücke). Die Brücke bindet nur `127.0.0.1` (im Programm fest).

**Bereitschaft des Kerns (Entscheid des Orchestrators, 28.11.2026).** `werkbank-kern.service` hat `Type=notify`, `NotifyAccess=main` und `TimeoutStartSec=10`. Der Dienst sendet `READY=1` direkt nach dem `bind` von `dienst.sock` und nur, wenn `NOTIFY_SOCKET` gesetzt ist (Crate `dienst`). So kehrt `systemctl --user start werkbank-kern` erst zurück, wenn der Socket hört, und die Brücke startet wegen `After=` erst danach; `BindsTo=` zieht den Kern beim Start der Brücke allein mit, ein zusätzliches `Wants=` braucht sie nicht. Grund: Mit `Type=simple` galt der Kern schon mit dem `exec` als gestartet. Die Brücke ruft den Socket nur je Anfrage (`POST /starten`, `GET /strom`) und versucht keinen zweiten Connect; kam die erste Anfrage vor dem `bind`, antwortete sie sofort 502 (`wb-bruecke: abgelehnt dienst`), und S1 des Läufers brach ab. `NotifyAccess=main`: Nur `wb-dienst` selbst darf melden, nie eine Sitzung darunter. **`TimeoutStartSec=10`:** Vor dem `bind` liest der Kern nur Dateien (Startdatei, Rechte, Marker, Bestand) und startet ohne `kind` kein Kind (hergeleitet aus `Dienst::neu_mit`). Gemessen am 28.11.2026 in einer Wegwerf-VM (Ubuntu 26.04.1, Kernel 7.0.0-43-generic, systemd 259, 8 vCPU): Die Zeit von `ExecMainStartTimestampMonotonic` bis `ActiveEnterTimestampMonotonic` des Kerns, also bis `READY=1`, betrug ohne Last 7, 7 und 9 ms. Unter Last in der VM (16 Rechenschleifen und eine Schreibschleife mit `dd`, load average 6,01, 9,67 und 12,28) betrug sie 16, 12 und 32 ms, beim Neustart durch ein Upgrade 21 ms. Der größte Wert, 32 ms, liegt weit unter 5 s; darum bleibt der Wert 10 s. Gegenprobe: Ein Kern ohne `READY=1` unter dieser Einheit endet nach 10,3 s mit `Result=timeout`, und der Läufer meldet `bruecke.dienst-startet-nicht`. 10 s ist die Frist, die die Brücke auf den Dienst wartet (`DIENST_FRIST`), und liegt unter den 20 s, die der Läufer jedem Aufruf von `systemctl` gibt (`DIENST_FRIST_S`); so meldet `systemctl start` den gescheiterten Start selbst, und der Läufer endet mit `bruecke.dienst-startet-nicht`. Ein Kern ohne `READY=1` startet unter dieser Einheit nie: Er wird nach 10 s beendet, die Einheit ist `failed`. Darum gehört die Einheit nur zu einem Kern, der `READY=1` sendet. Test: `test_bau.py`, `test_the_units_and_the_list`.

**kern.json und bruecke.json (Nachtrag 21.11.2026).** `postinst` (Schritt 2b, Block `# --- dienst.json begin/end`) schreibt für den Nutzer aus `SUDO_USER` (die uid aus `id -u`, nie aus der Umgebung) `/etc/werkbank/kern.json` und `/etc/werkbank/bruecke.json`, `root:root` 0644, atomar (`mktemp` im selben Ordner, `chmod`, `chown`, `mv -f`), bei jeder Installation neu; ein Fehler bricht die Installation nicht ab (Journalzeile). `<run>` ist `/run/user/<uid>`. Die Form folgt `crates/dienst/src/startdatei.rs` (DI1, DI12) und dem Vertrag der Brücke (BR1); die Referenz ist `dienstkonfig` (Form `dienstkonfig`, Fälle `dienstkonfig-*`). Hinweis: Der Vorschlag nannte `betrachter` und `anfang` nicht; der Dienst verlangt beide (`startdatei.rs`, Pflichtfelder `socket`, `betrachter`, `anfang`), sie stehen darum in der Datei. **`lauf.sitzungen`:** `kern.json` trägt im Schlüssel `lauf` zusätzlich `sitzungen`, genau mit dem Wert von `sitzungen` in `lauf.json` (`/var/lib/werkbank/s/<uid>`); der Kern-Dienst liest nur seine eigene Startdatei und vergibt damit keine Sitzungskennung, deren Ordner dort schon besteht. Fehlt das Feld oder weicht der Wert von `lauf.json` ab, ist das ein Fehler des Pakets (Prüfung in `pruefen.py` für jeden Fall `dienstkonfig-*` mit Dateien und in `test_bau.py` gegen die tatsächlichen Blöcke von `postinst`).

**Marker-Datei des Probelaufs (`lauf.marker_datei`, `lauf.marker_ordner`).** `kern.json` trägt im Schlüssel `lauf` zwei weitere Felder, beide für dieselbe uid wie `lauf.sitzungen`: `marker_datei` = `/run/user/<uid>/werkbank-probelauf/marker.json` und `marker_ordner` = `/var/lib/werkbank/z/<uid>`. Fehlt eines der Felder, oder liegt `marker_datei` nicht unter `/run/user/<uid>` desselben Nutzers, ist das ein Fehler des Pakets (Prüfung in `pruefen.py` für jeden Fall `dienstkonfig-*` mit Dateien und in `test_bau.py` gegen die tatsächlichen Blöcke von `postinst`).
- **Zweck.** Die Datei ist nur für den Probelauf gedacht. Der Kern bekommt die Marker eines Probelaufs aus keiner anderen Quelle; seine Einheit bleibt unverändert (kein `EnvironmentFile`, kein veränderlicher `ExecStart`). Marker wirken nur auf Zählung und Bericht.
- **Rechte.** Die Datei hat Modus 0600, der Ordner `/run/user/<uid>/werkbank-probelauf/` Modus 0700, beide gehören dem Nutzer. Der Läufer des Probelaufs legt Ordner und Datei an und entfernt beide am Ende; das Paket legt sie nicht an und liefert sie nicht aus.
- **Was der Kern liest.** Aus der Datei liest der Kern nur die Marker, in der Form `{"liste": [...]}`. Ein Schlüssel `ordner` darin ist ein Formfehler (Exit 2 des Kerns). Der Zählordner kommt nie aus dieser Datei, sondern aus `lauf.marker_ordner` (`root`-eigene Datei). Fehlt die Datei, gibt es keine Marker; fehlt `lauf.marker_ordner`, während die Datei gültig vorliegt, endet der Kern mit Exit 2.
- **Zählordner.** `/var/lib/werkbank/z` (`root:root`, 0755) und `/var/lib/werkbank/z/<uid>` (Eigentümer der Nutzer, 0700) legt `postinst` im Schritt 1a an, mit denselben Prüfungen wie `s/<uid>` und mit dem festen Code 17 (Symlink, fremder Eigentümer, falscher Modus oder Nicht-Ordner: Abbruch, nichts geändert). `purge` entfernt den Ordner mit `/var/lib/werkbank`.
- **Einschluss (gemessen am 21.11.2026 in einer Wegwerf-VM, Ubuntu 26.04, Paket mit dem Dienst, der `lauf.marker_datei` liest).** Mit gültiger `marker.json` (`{"liste": ["MP-2C5"]}`, Datei 0600, Ordner 0700) auf dem Wirt startet eine Sitzung über den Kern, und ihre `start.json` trägt `marker` mit der Liste und dem Ordner aus `kern.json` (`/var/lib/werkbank/z/<uid>`); der Läufer nimmt den Zählordner an (Schritt 5a), und die Zähldateien der Sitzung liegen dort. Der Harness im Einschluss sieht `/run/user/<uid>` leer (`readdir` ergibt `[]`); Ordner `werkbank-probelauf`, Datei `marker.json`, `/var/lib/werkbank` und `/var/lib/werkbank/z/<uid>` melden `ENOENT` (Lesen, Anhängen, Anlegen schlagen fehl); die Verbindung zu `/run/user/<uid>/werkbank/dienst.sock` und zu `/run/user/<uid>/bus` meldet `ENOENT`. Eine Datei, die der Harness in `/run/user/<uid>` anlegt, liegt in der privaten `/run` des Einschlusses; auf dem Wirt entsteht sie nicht. Auf dem Wirt sind Ordner, Datei und beide Sockets da, die Datei ist nach der Sitzung unverändert (21 Byte). Danach entfernt der Läufer Ordner und Datei; ohne Datei läuft der Kern ohne Marker und der echte `pi` erreicht das Eingabefeld. Abweichungen gemessen: Datei 0644, Ordner 0755, Schlüssel `ordner` in der Datei, Datei als Verweis und fehlendes `lauf.marker_ordner` bei gültiger Datei enden je mit Exit 2 des Kerns (`lauf.marker_datei ungueltig: datei_modus`, `ordner_modus`, `form`, `datei_verknuepfung`, bzw. `lauf.marker_ordner fehlt, die Marker-Datei braucht ihn`). Nach `apt purge` gibt es `/var/lib/werkbank` und damit `z` nicht mehr.

**Schutzstand (`lauf.einschluss_probelauf`, `lauf.halter_eingerichtet`, `lauf.firmendatei`; Entscheid des Orchestrators, 27.11.2026).** Die Seite „Aufsicht und Meldungen“ zeigt nur Gemessenes mit Datum; der Dienst liest dafür nur seine Startdatei, prüft keinen Socket und liest nichts selbst nach. Jeder der drei Schlüssel steht nur, wenn sein eigener Schritt ihn gemessen hat, sonst fehlt er. Schritt 2b schreibt `kern.json` vor den Schritten 2c, 2d und 3; darum schreibt Schritt 3a die Datei nach dem grünen Probelauf mit demselben `dk_schreiben` noch einmal (Eigentümer `root:root`, Modus 0644, atomar, dieselbe Form und dieselben Admin-Felder). Die Merkwerte setzen die Funktionen `ss_halter` (nach erfolgreichem `halter_json`), `ss_firmendatei` (nach Schritt 2d) und `ss_einschluss` (direkt nach „Probelauf gruen“) im Block `dienst.json`. Eine Neuinstallation schreibt die Werte neu; ein Wert aus einer früheren `kern.json` bleibt nie stehen. Referenz `dienst_schutz` (Feld `schutz` des Falls), Fälle `dienstkonfig-schutz-*`, Tests `Schutzstand` in `test_bau.py`. **Optionale Schlüssel:** Der Dienst auf `development` lehnt unbekannte Felder ab; dieser Teil gilt erst zusammen mit dem Dienstteil.

**Modellwahl beim Start (`lauf.modellwahl`; Entscheid des Orchestrators, 29.11.2026).** `kern.json` trägt im Schlüssel `lauf` den Schlüssel `modellwahl` mit genau einem Feld: `{"heim": <Heim>}`, das Heim aus dem Feld `heim` von `lauf.json` (Schritt 2a). Der Dienst liest es nach Vertrag `dienst`, Nachtrag „Modellwahl beim Start“, Punkt 3 (`startdatei.rs`, `modellwahl_heim`): Bei `copilot` liegt darunter die Liste des Halters. Ohne den Schlüssel nimmt kein Start des Menschen den Rückfall, und jeder Start bleibt, wie er kam. Die Funktion `dk_heim_lesen` im Block `dienst.json` liest das Heim einmal in Schritt 2b, vor dem Schreiben von `kern.json`; Schritt 3a schreibt denselben Wert noch einmal und liest nichts neu. Das Heim gilt nur, wenn alles zutrifft: `lauf.json` ist eine gewöhnliche Datei (kein Verweis), die den Schlüssel `"heim"` genau einmal mit einem Text als Wert trägt, gelesen als JSON-Text wie `ca_zulassung`; der Wert hat die Form von `lk_form` (absolut, 2 bis 1024 Byte, nur `A-Za-z0-9._/+@-`, kein `//`, kein Teil `.` oder `..`, kein `/` am Ende); er ist das Heim des Nutzers von Schritt 1 in `passwd`; dort liegt ein Ordner, kein Verweis, mit dem Eigentümer der uid von Schritt 1. Sonst fehlt der Schlüssel (fail safe: kein Rückfall, nie ein fremdes Heim), und `postinst` schreibt einmal die feste Journalzeile `werkbank: kern.json: kein gueltiges Heim in lauf.json, lauf.modellwahl fehlt` (ohne Pfad, ohne Inhalt); der Exitcode bleibt unverändert. Referenz `dienst_modellwahl` (Feld `modellwahl` des Falls: `lauf_json`, der Text der Datei oder `null`; `passwd_heim`; `ordner`, eines von `ordner`, `verweis`, `datei`, `fehlt`, für das, was am Heim aus `lauf.json` liegt; `eigner`, die uid des Eigentümers). Ein Fall ohne `modellwahl` prüft nur das Schreiben der Dateien, ohne Schlüssel und ohne Zeile. Fälle `dienstkonfig-modellwahl-*`, Tests `KernModellwahl` in `test_bau.py` (mit den echten Funktionen der Schritte 2a, 2b und 3a und Gegenproben je Prüfung).

| Datei | Feld | Wert | Grund |
|---|---|---|---|
| `kern.json` | `socket` | `{"ordner": "<run>/werkbank", "name": "dienst.sock"}` | der Ordner, den `RuntimeDirectory` anlegt (0700); der Pfad hat bei der größten uid 41 Byte (Grenze 100) |
| | `betrachter` | `{"person": "<nutzer>", "raum": "werkbank", "ansicht": "browser"}` | Pflichtfeld des Dienstes (DI1); der Betrachter ist die Brücke des Nutzers |
| | `deflate` | `true` | die Brücke sendet den Wert des Dienstes als `X-Deflate`; beide Dateien tragen denselben |
| | `lokal` | `{"kanal": "fenster"}` | der lokale Weg des App-Fensters (Vertrag `dienst`, DI-L11): der Socket `<run>/werkbank/fenster.sock` neben `dienst.sock`, bei der größten uid 42 Byte (Grenze 100); fester Wert, kein Admin-Feld, bei jeder Installation neu geschrieben. Herkunft: Entscheid des Orchestrators, 16.12.2026. Referenz `dienstkonfig`, Prüfung in `pruefen.py` (Form des Kanals, nicht gleich `socket.name`, Länge), Tests in `test_bau.py` (Klasse `DienstJson`) |
| | `lauf.programm` | `/usr/lib/werkbank/werkbank-lauf` | Vorgabe |
| | `lauf.einstellungen` | `/var/lib/werkbank/<nutzer>/einstellungen.json` | der Ort, den `postinst` Schritt 2 anlegt (Vertrag 2) |
| | `lauf.env` | `{"TERM": "xterm-256color"}` | Vertrag 1, „Aufruf Lauf starten“: Die Umgebung des Dienstes ist leer bis auf `TERM`, alles Weitere setzt `werkbank-lauf` selbst (es liest nur sein eigenes `TERM`); kein Geheimnis, nie `SSL_CERT_FILE`, `SSL_CERT_DIR` oder `OPENSSL_CONF` (Stufe 0 von `lauf` endet sonst mit 78) |
| | `lauf.groesse` | `[120, 40]` | Vorgabe |
| | `lauf.ziellisten` | `/var/lib/werkbank/<nutzer>/sitzungen` (der Zustandsordner des Nutzers plus `/sitzungen`, nach dem Namen; nicht `lauf.sitzungen`) | der Ordner, in den `werkbank-lauf` die Zielliste einer Sitzung schreibt (`<zustand>/sitzungen`, `rust/crates/lauf/src/ablauf.rs:535-539`); der Kern prüft nur `<lauf.ziellisten>/s-<n>.zielliste.json` mit `lstat`: Jeder Eintrag dort (auch ein Verweis oder ein Ordner) belegt die Nummer, `ENOENT` gibt sie frei; er legt dort nichts an und entfernt nichts. Form: ein Text mit absolutem Pfad, dieselben Regeln wie `lauf.sitzungen` (1 bis 4096 Byte, kein NUL; sonst Exitcode 2 des Kerns). **Optionaler Schlüssel:** Der Kern auf `development` lehnt unbekannte Felder ab; dieser Teil gilt erst mit dem Kern-Schritt. Fall `dienstkonfig-ziellisten-folgen-dem-nutzernamen` |
| | `lauf.laufzeit` | `/var/lib/werkbank/l/<uid>` (genau `laufzeit` aus `lauf.json` desselben Nutzers) | optionaler Schlüssel, Regeln wie `lauf.sitzungen` (absoluter Pfad, 1 bis 4096 Byte, kein NUL). Der Kern gibt eine Sitzungsnummer `n` nur frei, wenn keiner dieser Einträge besteht (`lstat`, nur `ENOENT` gibt frei): `<lauf.sitzungen>/s-<n>`, `<lauf.laufzeit>/s-<n>`, `<lauf.ziellisten>/s-<n>.zielliste.json`, `<lauf.marker_ordner>/s-<n>.suche.json` und `s-<n>.modellweg.json`; er legt dort nichts an und entfernt nichts. Gilt wie `lauf.ziellisten` erst mit dem Kern-Schritt |
| | `lauf.bestand` | `/var/lib/werkbank/<nutzer>/dienst/bestand.json` (der Zustandsordner des Nutzers plus `/dienst/bestand.json`, nach dem Namen wie `lauf.einstellungen`; nicht nach der uid) | optionaler Schlüssel, ein absoluter Pfad (1 bis 4096 Byte, kein NUL; sonst Exitcode 2 des Kerns). Die Datei der Sitzungsliste des Dienstes; ihren Ordner `dienst` legt und prüft `postinst` (Eigentümer der Nutzer, Modus 0700, kein Verweis; bei Abweichung Code 29), die Datei legt nur der Dienst an. Ist der Ordner nicht so, startet der Dienst mit Exit 3. Fall `dienstkonfig-bestand-folgt-dem-nutzernamen`. Herkunft: Projektentscheid, 27.11.2026; Vertrag `dienst` DI-L5 |
| | `lauf.gespraeche` | `/var/lib/werkbank/<nutzer>/gespraeche` (der Zustandsordner des Nutzers plus `/gespraeche`, nach dem Namen wie `lauf.einstellungen` und `lauf.ziellisten`; nicht nach der uid; genau `gespraeche` aus `lauf.json` desselben Nutzers) | optionaler Schlüssel, ein absoluter Pfad (1 bis 4096 Byte, kein NUL; sonst Exitcode 2 des Kerns). Der Ordner der Gespräche; der Kern zählt `<lauf.gespraeche>/s-<n>` als belegt (Vertrag `dienst`, DI12 Punkt 15, `lstat`, nur `ENOENT` gibt frei) und entfernt dort nur beim Löschen der Sitzung. Den Ordner legt und prüft `postinst` (Eigentümer der Nutzer, Modus 0700, kein Verweis; bei Abweichung Code 30), die Einträge darin legt nur „Lauf starten“ an. Gilt wie `lauf.bestand` erst mit dem Dienstteil. Fall `dienstkonfig-gespraeche-folgt-dem-nutzernamen`. Herkunft: Projektentscheid, 27.11.2026; Vertrag `start`, Fassung 2 |
| | `lauf.agenten` | `/var/lib/werkbank-agenten/<nutzer>` (nach dem Namen wie `lauf.gespraeche`; nicht nach der uid; **außerhalb** von `/var/lib/werkbank`) | optionaler Schlüssel, ein absoluter Pfad (1 bis 4096 Byte, kein NUL; sonst Exitcode 2 des Kerns). Der Ordner der Agenten: Der Kern legt für einen Start in einem Repo der Person darunter `<name>` an (leer, 0700) und setzt ihn als `arbeitsordner` der Startdatei (Vertrag `dienst`, „Nachtrag 15.12.2026: Eigener Ordner des Agenten“). Den Ordner legt und prüft `postinst` (Eigentümer der Nutzer, Modus 0700, kein Verweis; `/var/lib/werkbank-agenten` selbst `root:root` 0755; bei Abweichung Code 31). Ohne den Schlüssel lehnt der Kern jeden Start in einem Repo mit `git_agentenordner` ab. Fall `dienstkonfig-agenten-folgt-dem-nutzernamen`. Herkunft: Auftrag des decision 2026-12-15 |
| | `lauf.einschluss_probelauf` | das Datum des grünen Probelaufs in Schritt 3, `YYYY-MM-DD` in UTC (`date -u +%Y-%m-%d`); fehlt ohne Probelauf (Gerüst ohne Starter) | optionaler Schlüssel des Schutzstands. Scheitert der Probelauf, endet die Installation wie bisher mit Code 16 vor Schritt 3a, und `kern.json` bleibt in der Form von Schritt 2b ohne die drei Schlüssel. Ein Datum in anderer Form gibt keinen Schlüssel. Fälle `dienstkonfig-schutz-*`. Herkunft: Entscheid des Orchestrators, 27.11.2026 |
| | `lauf.halter_eingerichtet` | das Datum (`YYYY-MM-DD`, UTC), an dem Schritt 2c `halter.json` geschrieben hat, wenn `wb-halter.service` im Paket liegt (`/usr/lib/systemd/user/wb-halter.service`); fehlt ohne `halter.json` (kein sudo-Nutzer, kein Erststart-Profil, ein Fehler beim Schreiben) oder ohne die Einheit | optionaler Schlüssel des Schutzstands: der eingerichtete Stand bei der Installation, nicht „läuft jetzt“; der Dienst prüft keinen Socket. Herkunft: Entscheid des Orchestrators, 27.11.2026 |
| | `lauf.firmendatei` | `/etc/werkbank/vorgabe.json` (fester absoluter Pfad), wenn die Datei nach Schritt 2d als gewöhnliche Datei (kein Verweis) besteht; sonst fehlt der Schlüssel | optionaler Schlüssel des Schutzstands: die Vorgabe der Firma für die Netzziele, aus der der Dienst die Zahl der Herkunft `firma` zählt. Nicht `lauf.firmenvorgabe` (die Datei des Schreibhelfers unter `/etc/werkbank/vorgabe/`). Herkunft: Entscheid des Orchestrators, 27.11.2026 |
| | `lauf.modellwahl` | `{"heim": <Heim>}`, genau `heim` aus `lauf.json` desselben Nutzers, wenn das Heim gültig ist (siehe „Modellwahl beim Start“ oben); sonst fehlt der Schlüssel | optionaler Schlüssel, genau ein Feld `heim` mit einem absoluten Pfad (sonst `lauf.modellwahl` ungültig, Exitcode 2 des Kerns). Ohne ihn nimmt kein Start des Menschen den Rückfall. Fälle `dienstkonfig-modellwahl-*`. Herkunft: Entscheid des Orchestrators, 29.11.2026; Vertrag `dienst`, Nachtrag „Modellwahl beim Start“, Punkt 3 |
| | `anfang` | `{"personen": {"<nutzer>": {"art": "mensch", "rolle": "nutzer"}}, "sitzungen": []}` | Pflichtfeld (DI1): die Person des Betrachters muss in `personen` stehen; ohne `kind` und `groesse` startet der Dienst mit null Sitzungen |
| `bruecke.json` | `dienst.socket` | `<run>/werkbank/dienst.sock` | derselbe Socket |
| | `port` | `0` | das System wählt; die Brücke schreibt ihn in `port_datei` |
| | `token_datei` | `<run>/werkbank/bruecke.token` | im Ordner des Kerns (0700) |
| | `port_datei` | `<run>/werkbank/bruecke.port` | ebenso |
| | `deflate` | `true` | wie beim Dienst |

`remove` lässt beide Dateien liegen, `purge` löscht sie (und `/etc/werkbank`, wenn leer); Fälle `entfernen-kern-json-bleibt`, `entfernen-bruecke-json-bleibt`. Die Token-Datei ist kein Teil des Pakets (die Brücke legt sie zur Laufzeit an, 0600); ihr Inhalt steht in keinem Fall und in keinem Protokoll.

### halter.json (Nachtrag Halter)

`postinst` schreibt in Schritt 2c `/etc/werkbank/halter.json` für den Nutzer aus Schritt 1 (`SUDO_USER`, uid aus `id -u`, nie aus
der Umgebung), wie `kern.json`: Eigentümer `root:root`, Modus 0644, atomar (temporäre Datei im selben Ordner, `rename`), der
Ordner `/etc/werkbank` gehört `root:root` mit 0755. Die Datei ist kein `conffile` und hat in Schritt I **kein** Feld des Admins;
eine Änderung von Hand geht bei einem Update verloren. Grund für root: Läge die Datei bei der Person, lenkte jeder Prozess der
Person einen Schlüssel an eine andere Adresse (Halter-Vertrag 2.3); der Halter startet sonst nicht (Exit 78, `halter.konfig`).

Inhalt in der Form `$defs/konfig` des Halter-Vertrags (Abschnitt 2.3a; Nachtrag Rolle aus der Gruppe, alt: „die Feldnamen legt der
Halter-Vertrag fest, sobald er ein Schema für `halter.json` hat“), geschrieben als kanonisches JSON (RFC 8785) mit LF am Ende:

- `fassung` `1`;
- `konten`: genau die uid aus Schritt 1 (`id -u`), Wert `{"person": null}`;
- `rollen`: genau `{"bruecke": "wb-bruecke"}`; keine weiteren Rollen in Schritt I (kein Hub, keine Oberfläche, darum kein
  `schluessel.setzen`). alt: „die Rolle `bruecke` am Rollenprogramm `/usr/lib/werkbank/werkbank-modellweg`“;
- `ziele`: je Netzziel mit `"schluessel": true` einer Route der Art `cloud` aus den `netzziele` der Vorlage
  `/usr/share/werkbank/probelauf/erststart.json` (Nachtrag Erststart, das Erststart-Profil; nie aus der Arbeitskopie der Person und nie
  aus der Vorführ-Vorlage `einstellungen.json`; alt: `/usr/share/werkbank/probelauf/einstellungen.json`) ein Ziel. Fehlt das Profil,
  schreibt `postinst` keine Datei (Journalzeile `werkbank: halter.json nicht geschrieben`). Name des Ziels ist der `host`
  des Netzziels, wenn er die Kennungsform hat; sonst fällt das Netzziel weg, und eine Zeile geht ins Journal. Felder: `host` und
  `port` des Netzziels, `tls` `true`, `praefix` `""`, `kopf` `authorization`, `vorsatz` `"Bearer "`, `schluessel`
  `anmeldung.<schluessel der Route>` (für die Route `copilot` also `anmeldung.copilot`, das Token der Geräte-Anmeldung; mit dem
  Admin-Schalter `eingeschraenktes_token: true` der Route `anmeldung.<schluessel der Route>.eingeschraenkt`, das eingeschränkte Token,
  Nachtrag Business), `pfade` je Pfad des Netzziels mit Methode
  `GET` oder `POST` die Regel `<METHODE> <pfad>` (andere Methoden fallen weg; ein Ziel ohne Regel fällt weg). Kopfname und Vorsatz
  sind hergeleitet, nicht gemessen (OPEN 31);
- `erststart_antwortform` (Nachtrag Erststart): nur an den Modell-Hosts `api.individual.githubcopilot.com` und (Nachtrag Business)
  `api.business.githubcopilot.com`, die Regeln `GET /models` und `POST /chat/completions` in dieser Reihenfolge, soweit `pfade` des Ziels
  sie genau enthält; enthält `pfade` keine, fehlt das Feld. Der Schalter öffnet nie einen Pfad (Halter-Vertrag 2.3a). Aus dem
  gelieferten Profil entstehen an jedem Modell-Host genau die zwei Pfade und der Schalter für genau diese zwei; kein anderes Ziel trägt
  das Feld;
- `server` `{}` (insbesondere kein lokaler Server mit Token, Halter-Vertrag 2.1) und `kids` `{}`.

**Nachtrag Business (26.11.2026).** Aus dem gelieferten Profil entstehen vier Ziele: `api.github.com`, `api.githubcopilot.com` und die
Modell-Hosts beider Pläne, `api.individual.githubcopilot.com` und `api.business.githubcopilot.com`. Telemetrie und `exp` beider Pläne
tragen keinen Schlüssel und werden darum kein Ziel; eine Unterdomänen-Form hat keine Kennungsform und fällt mit einer Journalzeile weg.
Der Admin-Schalter `eingeschraenktes_token` der Route (Vertrag 2) bestimmt nur den Namen des Geheimnisses. Ein Wert, der kein
Wahrheitswert ist, lässt jedes Netzziel der Route weg (je eine Zählung in der Journalzeile): kein Ziel, kein Token, nie ein Rückfall auf
das Token der Geräte-Anmeldung. Fehlt das eingeschränkte Token in der Ablage, endet der Start fail closed: `halter.kein_schluessel`,
im Modellweg `mw.halter_kein_schluessel` (Exit 78). Fälle in `test_bau.py`, Klasse `HalterJson`:
`test_both_plans_bind_the_device_token_without_the_switch`, `test_the_admin_switch_names_only_the_restricted_token`,
`test_a_switch_that_is_no_boolean_never_falls_back_to_the_device_token`; `test_the_file_passes_the_contract_of_the_holder` prüft auch die
Datei mit gesetztem Schalter gegen `$defs/konfig`. Gegenprobe gemessen (26.11.2026):
Die Mutationen „Schalter ignoriert“, „Rückfall auf das Token der Geräte-Anmeldung“, „Schlüssel an Telemetrie“ und „ein Modell-Host fehlt“
machen je einen dieser Fälle rot.

Der Name des Ziels muss gleich `halter_ziel` der Zielliste des Modellwegs sein (Halter-Vertrag 13; Vertrag 8, Abschnitt 12). Das
Beispiel in Vertrag 8 nennt andere Namen (`copilot-plan`); wer die Zielliste baut, nimmt dieselbe Regel (OPEN 31). Referenz:
`referenz.halter_konfig(vorlage, uid)`; `test_bau.py` vergleicht den Block `# --- halter.json begin/end` von `postinst` mit ihr und
prüft das Ergebnis gegen `$defs/konfig`. Fall des Nachtrags Erststart (`test_bau.py`, Klasse `HalterJson`,
`test_the_first_start_profile_gives_two_paths_and_the_switch`): aus dem Profil zwei Pfade und der Schalter am Modell-Host;
Gegenprobe gemessen: Mit `vorfuehrung.json` als Vorlage stehen am Modell-Host die sieben Pfade, und die Prüfung des Falls meldet
`pfade am Modell-Host: 7`. `test_step_2c_reads_only_the_first_start_profile`: liegt nur `einstellungen.json` in der Vorlage, entsteht
keine Datei.

Fehlt der Nutzer (kein `SUDO_USER`), schreibt `postinst` keine Datei und eine Zeile ins Journal; der Halter startet dann nicht
(`pruef.dienst_fehlgeschlagen` für `wb-halter.service`). `remove` lässt die Datei liegen, `purge` löscht sie (und `/etc/werkbank`,
wenn leer). Fälle: `entfernen-halter-json-bleibt`; der Inhalt ist über die Referenz und `test_bau.py` geprüft (Nachtrag Rolle aus der
Gruppe; alt: „Fälle zum Inhalt folgen mit dem Schema (OPEN 28)“).

### vorgabe.json (Nachtrag Vorgabe der Firma, 26.11.2026)

`postinst` schreibt in Schritt 2d `/etc/werkbank/vorgabe.json`, die Vorgabe der Firma für die Routentabelle mit ihren Netzzielen (Vertrag 2,
Abschnitt „Vorgabe der Firma für die Netzziele“; A45). Inhalt: eine Kopie des Erststart-Profils
`/usr/share/werkbank/probelauf/erststart.json`, nie der Arbeitskopie der Person. Eigentümer `root:root`, Modus 0644, atomar (temporäre
Datei im selben Ordner, `rename`), im Ordner `/etc/werkbank` (`root:root`, 0755). Die Datei ist kein `conffile`; ein Update schreibt sie
neu. Grund für root: „Lauf starten“ nimmt nur eine root-eigene Vorgabe in einem sicheren Ordner an (Schritt 4b), sonst startet keine
Sitzung, auch keine lokale (`lauf.vorgabe_fehlt`, `lauf.vorgabe_unsicher`). Fehlt das Profil, schreibt `postinst` keine Datei und die Journalzeile
`werkbank: vorgabe.json nicht geschrieben`. `remove` lässt die Datei liegen, `purge` löscht sie (und `/etc/werkbank`, wenn leer). Fälle:
`test_bau.py`, Klasse `VorgabeJson`.

**Das Gateway des Admins bleibt (Entscheid des Orchestrators, 29.11.2026).** Schritt 2d ruft zuerst `/usr/bin/werkbank-gateway erneuern`
(Variable `GATEWAY` am Kopf von `postinst`). Der Befehl schreibt das Profil als Vorgabe und übernimmt dabei `ziel` und `modell` der Route
`lokal` aus der alten `vorgabe.json`, wenn sie gültig ist und das Profil die Werte nimmt (Abschnitt „werkbank-gateway“). Nur wenn der Befehl
fehlt oder mit einem Code ungleich 0 und ungleich 75 endet, folgt die Kopie wie oben. Bei 75 hält ein Aufruf von `werkbank-gateway setzen`
die Sperre (Entscheid des Orchestrators, 29.11.2026): Eine Kopie schriebe an der Sperre vorbei. Die alte Datei bleibt, und das Journal bekommt
die Zeile `werkbank: vorgabe.json nicht geschrieben`; das nächste Update oder `erneuern` holt das Profil nach. alt: „Nur wenn der Befehl
fehlt oder mit einem Code ungleich 0 endet, folgt die Kopie wie oben.“ Grund: Ein Update schriebe sonst das Profil über die Adresse, die der
Admin mit `werkbank-gateway setzen` gesetzt hat; die Arbeitskopie behielte sie, und „Lauf starten“ lehnte danach jeden Start ab. Der Rückfall
auf die Kopie ist fail closed: Weicht die Arbeitskopie danach ab, endet jeder Start mit `lauf.vorgabe_route_abweichend`, bis der Admin den
Befehl erneut aufruft. `postinst` gibt dem Befehl nie einen Nutzer, einen Pfad oder einen Wert. alt: „ein Update schreibt sie neu“ als
reine Kopie des Profils. Fälle: `test_bau.py`, Klasse `VorgabeJson` (`test_the_gateway_command_*`, `test_without_the_gateway_command_*`).

### werkbank-gateway (Entscheid des Orchestrators, 29.11.2026)

**Die Adresse des Gateways der Firma ist Sache des Admins.** `lauf` vergleicht jede Route der Arbeitskopie mit `vorgabe.json`, auch das
`ziel` der lokalen Route (Vertrag 2, Abschnitt „Vorgabe der Firma für die Netzziele“). Ein Ziel, das nur in der Arbeitskopie steht, endet
darum mit `lauf.vorgabe_route_abweichend`. Ein lokales Ziel ohne festen Wert in der Vorgabe ist nicht gewollt: Dann könnte die Person oder
ein Agent den lokalen Weg umlenken. Der Admin setzt die Adresse darum mit einem Schritt als root in beiden Dateien gleich.

| Aufruf | Rechte | Wirkung |
|---|---|---|
| `werkbank-gateway setzen [--nutzer <name>] <adresse> [<modell>]` | nur root | setzt `ziel` (und `modell`, wenn angegeben) der Route mit `schluessel` `lokal` in `/etc/werkbank/vorgabe.json` und in der Arbeitskopie gleich, sonst nichts; eine Route ohne `modell` bleibt ohne (Punkt „Die Route `lokal` ohne `modell`“) |
| `werkbank-gateway zeigen` | jeder; die Arbeitskopie nur, wenn der Aufrufer sie lesen darf | vier Zeilen `vorgabe ziel <wert>`, `vorgabe modell <wert>`, `arbeitskopie ziel <wert>`, `arbeitskopie modell <wert>`; ein fehlendes Modell steht als `(kein)`; Exit 0 nur, wenn beide Paare gleich sind, sonst 78 |
| `werkbank-gateway erneuern` | nur root; nur für `postinst` Schritt 2d | schreibt das Erststart-Profil als `vorgabe.json` (`root:root`, 0644) und übernimmt `ziel` und `modell` der Route `lokal` aus der alten Datei, wenn sie gültig ist und das Profil die Werte nimmt; sonst das Profil allein |
| `werkbank-gateway raeumen` | nur root; nur für `postinst` nach Schritt 2d beim Upgrade (Entscheid des Orchestrators, 29.11.2026; neu) | entfernt das Feld `modell` der Route `copilot` aus der Arbeitskopie, wenn es genau `gpt-6-luna` ist und die Route `copilot` von `vorgabe.json` kein `modell` hat; sonst nichts |

- **Option `--oeffentlich` (offen):** Eine Option von `setzen` für den Schalter `ziel_oeffentlich` der Route `lokal` ist offen und wird
  nicht gebaut, bevor die Firma ein öffentliches Ziel braucht; bis dahin bleibt `ziel_oeffentlich` fail closed (Vertrag 8,
  `rust/spec/modellweg/README.md`, OPEN 45; Entscheid des Orchestrators, 03.12.2026).

- **Programm:** `/usr/bin/werkbank-gateway`, Rust, ein `[[bin]]` des Crates `lauf` (`crates/lauf/src/bin/gateway.rs`, Logik in
  `crates/lauf/src/gateway.rs`). Grund für Rust statt Shell: Der Befehl schreibt in einen Ordner der Person und braucht dafür
  Deskriptoren (`openat`, `O_NOFOLLOW`, `fstat`, `renameat`), die kein POSIX-Werkzeug bietet. Und er teilt mit `lauf` die eine Quelle der
  Regel: Den neuen Inhalt beider Dateien liest der Leser von Vertrag 2 (`einstellungen::lesen`, dieselbe Prüfung wie der Lader), danach prüft
  die Schnittmenge von `lauf` (`lauf::ziele::vorgabe::pruefen`, Schritt 4b) die neue Arbeitskopie gegen die neue Vorgabe. Eine zweite
  Fassung der Form von `ziel` und `modell` gibt es nicht.
- **Wessen Arbeitskopie:** genau die Datei, die `lauf` liest, also `einstellungen` aus `/etc/werkbank/lauf.json` (Schritt 2a schreibt sie
  für den Nutzer aus Schritt 1). Der Pfad muss `/var/lib/werkbank/<nutzer>/einstellungen.json` sein, `<nutzer>` in der Form von Schritt 1
  (`[a-z_][a-z0-9_-]*`, nicht `root`); die uid kommt aus `sitzungen` derselben Datei (`/var/lib/werkbank/s/<uid>`). Ist `SUDO_USER` in
  dieser Form gesetzt und nennt einen anderen Namen, endet der Befehl ohne `--nutzer` mit 67. `--nutzer` muss den Nutzer aus `lauf.json`
  nennen, sonst 67.
- **Lesen:** `lauf.json` und `vorgabe.json` nach der Regel der Vorgabe (`lauf::ziele::vorgabe::ordner_gut` und `datei_gut`, wie
  `lesen_bytes`: jeder Ordner von `/` an mit
  `O_NOFOLLOW|O_DIRECTORY` relativ zum vorigen, root-eigen und für Gruppe und andere nicht schreibbar; die Datei mit `O_NOFOLLOW`, root-eigen,
  regulär, nicht schreibbar für Gruppe und andere, höchstens 65536 Byte). Die Arbeitskopie über Deskriptoren bis `/var/lib/werkbank` nach
  derselben Regel, dann der Ordner des Nutzers (`nutzerordner_gut`: Eigentümer die uid aus `lauf.json`, für Gruppe und andere nicht
  schreibbar), dann die Datei (`kopie_gut`: regulär, dieselbe uid, für Gruppe und andere nicht schreibbar). Kein Schritt öffnet einen Pfadtext, den die Person umlenken kann.
- **Nur zwei Werte:** Der Befehl ändert in jeder Datei nur die Bytes des alten Werts. Er sucht jede Stelle des alten Werts als JSON-Text;
  genau eine Stelle muss nach dem Ersetzen den alten Wertebaum mit nur diesem geänderten Feld ergeben. Der Rest jeder Datei bleibt Byte für
  Byte. Stehen die Werte schon so, schreibt er nichts (Exit 0).
- **Schreiben:** je Datei eine temporäre Datei im selben offenen Ordner (`O_CREAT|O_EXCL|O_NOFOLLOW`, Eigentümer, Gruppe und Modus der
  alten Datei, `fsync`), dann `renameat` relativ zu diesem Ordner. Zuerst `vorgabe.json`, dann die Arbeitskopie; eine Datei, deren Bytes
  gleich bleiben, wird nicht geschrieben. Scheitert die Arbeitskopie, legt der Befehl die alte `vorgabe.json` auf dieselbe Weise zurück
  (Exit 74). Zwei Dateien zugleich atomar zu ersetzen geht nicht; nur wenn auch das Zurücklegen scheitert, bleibt ein halber Stand (Exit 70),
  und „Lauf starten“ lehnt dann jeden Start mit `lauf.vorgabe_route_abweichend` ab (fail closed).
- **Sperre (Entscheid des Orchestrators, 29.11.2026):** Zwei Aufrufe von `setzen`, `erneuern` oder `raeumen` schließen sich aus. Jeder nimmt vor dem
  ersten Lesen ein exklusives `flock` auf `/etc/werkbank/gateway.lock` und hält es bis nach dem letzten Schreiben. Die Sperrdatei entsteht
  beim ersten Aufruf: der Ordner über Deskriptoren nach der Regel der Vorgabe, die Datei mit `O_CREAT|O_NOFOLLOW`, Modus 0600, als root
  also `root:root` 0600, leer. Ein Verweis an ihrer Stelle endet mit 72; sein Ziel wird nie angelegt oder berührt. Ebenso 72: keine reguläre
  Datei, ein anderer Eigentümer als root, oder ein Recht für Gruppe oder andere (`sperre_gut`; eine Datei, die andere öffnen dürfen,
  ließe sie die Sperre halten und jeden Aufruf des Admins blockieren). Ist die Sperre belegt, versucht der Aufruf es alle 100 ms, höchstens
  5 Sekunden lang (fest, wie die Sperre der Ordnermarken). Danach endet er mit 75, ohne eine Datei gelesen oder geschrieben zu haben.
  `zeigen` sperrt nicht: Jede Datei wird für sich atomar ersetzt, `zeigen` liest also je Datei den alten oder den neuen Stand. Die Sperre
  schützt nur Aufrufe dieses Befehls; ein Admin, der die Dateien von Hand ändert, umgeht sie. Im Code ist die gehaltene Sperre ein
  eigener Typ (`Sperre`, weder `Clone` noch `Copy`); jede Funktion, die unter ihr liest oder schreibt (`setzen_gesperrt`,
  `paar_schreiben`, `erneuern_gesperrt`, `vorgabe_ersetzen`, `raeumen_gesperrt`, `kopie_ersetzen`), verlangt `&Sperre`. Ein Aufruf, der die Sperre vor dem letzten Schreiben
  freigäbe, baut darum nicht. Das `flock` gehört der offenen Dateibeschreibung: Ein Kind, das der Prozess startet, während er die Sperre
  hält, behält eine Kopie des Deskriptors bis zu seinem `exec` (auch mit `O_CLOEXEC`) und hält so lange die Sperre. Darum startet
  `werkbank-gateway` sein einziges Kind (`logger` für die Journalzeile) erst nach dem Ende des Aufrufs. Die Tests laufen dagegen in einem
  Prozess mit Tests, die Kinder starten; ihr eigener Halter wartet darum höchstens 5 Sekunden auf eine Sperre, die kein Aufruf mehr hält. alt: „Zwei gleichzeitige Aufrufe von
  `setzen` sind nicht gegeneinander gesperrt“ (Ergebnis der ersten Fassung, OPEN 5).
- **Die Route `lokal` ohne `modell` (Entscheid des Orchestrators, 30.11.2026; neu):** Eine lokale Route der Fassung 2 darf `ziel` ohne `modell` tragen
  (Vertrag 2, Stufe 18). Der Befehl verlangt an der Route `lokal` darum nur `ziel`; `modell` ist frei. Für eine Route ohne `modell` gilt:
  - `setzen <adresse>` ohne Modell ändert nur `ziel`; die Route bleibt ohne `modell`, und die Ausgabe nennt das Modell nicht als geändert.
  - `setzen <adresse> <modell>` auf einer Route ohne `modell` endet mit 66, ohne eine Datei zu ändern. Grund: Der Abschnitt „Nur zwei Werte“
    erlaubt nur, die Bytes eines alten Werts zu ersetzen; ein Feld, das die Route nicht trägt, würde ein neues Feld einfügen, und die Regel
    „genau eine Stelle ergibt den alten Wertebaum mit nur diesem geänderten Feld“ kennt dafür keine Stelle. Der Admin, der der Route ein
    Modell geben will, ändert beide Dateien von Hand (Vertrag 2) und prüft sie mit `zeigen`. Dasselbe gilt, wenn nur eine der beiden Dateien
    das Feld trägt: Ein Modell, das eine Datei nicht ersetzen kann, schreibt keine der beiden.
  - `zeigen` schreibt für ein fehlendes Modell das feste Wort `(kein)`: `vorgabe modell (kein)`, `arbeitskopie modell (kein)`. Die Klammern
    kommen in keinem Modellnamen vor (Vertrag 2, Stufe 23: `A-Za-z0-9._:/@+-`), das Wort kann also nie ein Modell sein, und die Zeile bleibt
    vier Wörter lang (leer ließe zwei Leerzeichen am Zeilenende, ein Wort wie `kein` wäre ein gültiger Modellname). Die Paare sind gleich,
    wenn beide Dateien dasselbe sagen: beide ohne Modell, oder beide mit demselben Modell; eine Datei ohne und eine mit Modell sind
    ungleich (Exit 78, die vier Zeilen stehen trotzdem auf der Ausgabe).
  - Die Zeile von `setzen` (Ausgabe und Journal, `logger -t werkbank-installation`) behält ihre Form
    `werkbank-gateway: Route lokal gesetzt: ziel <neu> (vorher <alt>), modell <wert> (vorher <alt>); …`; ein fehlendes Modell steht dort als
    `(kein)`.
  - `erneuern` übernimmt das Modell der alten Vorgabe so, wie es dort steht: Trägt sie keines, trägt die neue Vorgabe auch keines, auch wenn
    das Erststart-Profil eines hat (nur die Bytes des Felds mit dem Komma davor gehen). Sonst bekäme die Vorgabe ein Modell, das die
    Arbeitskopie ohne Modell nicht trägt, und jeder Start endete mit `lauf.vorgabe_route_abweichend`. Kann das Profil das Feld so nicht
    abgeben (es ist das erste seines Objekts oder nicht an genau einer Stelle), kommt das Profil allein, wie bei jedem Wert, den es nicht nimmt.
  - `raeumen` ändert sich nicht. Exit 65 (Form von Adresse oder Modell) und alle anderen Codes bleiben.

  Fälle: `crates/lauf/src/gateway/tests.rs` (`setting_the_target_on_a_route_without_a_model_keeps_it_without_one`,
  `a_model_is_not_added_to_a_route_without_one`, `showing_a_route_without_a_model_prints_the_fixed_word`,
  `the_line_of_setzen_shows_a_missing_model_in_the_fixed_form`,
  `renewing_a_default_without_a_model_takes_over_no_model_even_from_a_template_with_one`). alt: „`setzen`, `zeigen` und `erneuern` verlangen
  `modell` an der Route `lokal`; eine Vorgabe ohne Modell endet mit 66.“
- **Das alte Modell des Pakets (Entscheid des Orchestrators, 29.11.2026; neu):** Das Erststart-Profil älterer Pakete gab der Route `copilot`
  das feste Modell `gpt-6-luna`. Die Arbeitskopie einer älteren Installation trägt es darum weiter, auch wenn die neue `vorgabe.json` keines
  hat; ein Start mit `auto` endete dann mit `start.modell_route` (65) statt `lauf.modell_auto` (69). Die Arbeitskopie trägt den Wert nur,
  weil das alte Paket ihn vorgab, nicht durch eine Wahl der Person. `raeumen` entfernt ihn darum, aber nur in genau dieser Lage: Die Route
  `copilot` der Arbeitskopie trägt genau `"modell": "gpt-6-luna"`, und die Route `copilot` von `vorgabe.json` gibt es und sie hat kein
  `modell`. Ein anderes Modell bleibt, denn das hat jemand gesetzt; ebenso bleibt alles, wenn die Vorgabe ein Modell hat. Entfernt werden
  nur die Bytes des Felds mit dem Komma davor und dem Leerraum dazwischen; genau eine Stelle muss den alten Wertebaum ohne dieses Feld
  ergeben (die Grenze unter `effort` mit demselben Text bleibt). Steht das Feld als erstes seines Objekts (ohne Komma davor), endet der
  Befehl mit 66. Die neue Arbeitskopie muss die Prüfung von `lauf` gegen die Vorgabe bestehen, sonst 78. Lesen, Sperre und Schreiben wie
  bei `setzen` (nur die Arbeitskopie, Eigentümer, Gruppe und Modus der alten Datei, `renameat`); `vorgabe.json` bleibt unberührt. Steht
  das Feld nicht so, endet der Befehl mit 0 und schreibt nichts (Ausgabe `werkbank-gateway: Arbeitskopie belassen`). Nach dem Räumen eine
  Journalzeile `werkbank-gateway: altes Modell gpt-6-luna der Route copilot aus der Arbeitskopie entfernt` mit uid und `sudo_uid`, ohne
  Pfad. `postinst` ruft den Befehl direkt nach Schritt 2d, nur wenn `$2` nicht leer ist (kein Erstinstall, dieselbe Grenze wie Schritt 4b;
  auch bei `dpkg-reconfigure`, dort ist die Lage dieselbe). Endet er mit einem Code ungleich 0 oder fehlt er, schreibt `postinst` die feste
  Zeile `werkbank: altes Modell der Route copilot nicht geprueft, Code <n>` (ohne Befehl ohne `, Code <n>`) und fährt fort (fail safe:
  nichts geändert). Fälle: `crates/lauf/src/gateway/tests.rs` (`the_old_model_of_the_package_leaves_the_working_copy_and_lauf_takes_it`,
  `another_model_of_the_copy_stays`, `a_default_with_a_model_keeps_the_copy`, `a_situation_that_cannot_be_checked_changes_nothing`,
  `another_deviation_or_a_field_at_another_place_changes_nothing`, `the_removal_takes_only_the_bytes_of_the_field`,
  `the_call_of_raeumen_needs_root_and_names_no_path`, Sperre in `a_second_call_waits_for_the_lock_and_then_ends_without_writing`) und
  `test_bau.py`, Klasse `Altmodell`.
- **Journal:** Nach einem Schreiben eine Zeile `logger -t werkbank-installation` mit neuem und altem Wert, uid und `sudo_uid`. Adresse und
  Modell sind kein Geheimnis; ein Schlüssel steht nie in diesen Dateien (Vertrag 2).
- **dpkg:** `vorgabe.json` und die Arbeitskopie gehören nicht zum Archiv (kein `conffile`, `postinst` schreibt sie). `dpkg -V werkbank`
  sieht sie darum nicht; der Befehl ändert keine Datei des Pakets. Dasselbe gilt für `/etc/werkbank/gateway.lock`: `remove` lässt sie
  liegen, `purge` löscht sie mit den anderen Dateien in `/etc/werkbank` (sonst bliebe der Ordner nach `purge` stehen).

**Exitcodes.** Jeder Code außer 0 und 70 heißt: keine Datei geändert, auch nicht halb. Eine Zeile `werkbank-gateway: <fester Satz>` auf
der Fehlerausgabe, ASCII, ohne Inhalt der Dateien.

| Exit | Bedeutung |
|---|---|
| 0 | gesetzt, oder die Werte standen schon so (`setzen`); erneuert oder unverändert (`erneuern`); entfernt oder belassen (`raeumen`); beide Paare gleich (`zeigen`) |
| 64 | Aufruf falsch: Zahl der Argumente, unbekannter Unterbefehl oder eine Option an falscher Stelle; vor der Prüfung auf root |
| 65 | Adresse oder Modell haben nicht die Form der Route `lokal` nach Vertrag 2 (Fassung 2, `ziel` und `modell`), oder das Modell führt `auto` als eigenes Glied (`lauf.vorgabe_kaputt` der neuen Vorgabe) |
| 66 | `lauf.json`, `vorgabe.json`, das Profil oder die Arbeitskopie fehlt oder ist kaputt, oder eine der Einstellungsdateien hat keine Route `lokal` mit `art: lokal`, oder der alte Wert steht nicht an genau einer Stelle (auch: ein angegebenes Modell, und die Route trägt keines) |
| 67 | Nutzer unklar: `lauf.json` nennt keinen Nutzer in der Form des Pakets, oder `SUDO_USER` oder `--nutzer` nennt einen anderen |
| 70 | Schreiben und Zurücklegen gescheitert: `vorgabe.json` ist neu, die Arbeitskopie alt; „Lauf starten“ lehnt ab, bis ein Aufruf mit 0 endet |
| 72 | unsicher: ein Verweis, keine reguläre Datei oder kein Ordner, ein fremder Eigentümer, für Gruppe oder andere schreibbar, oder nicht lesbar |
| 74 | Schreiben gescheitert; alles wie vorher; auch ein `flock`, das anders als mit „belegt“ scheitert |
| 75 | ein anderer Aufruf von `setzen`, `erneuern` oder `raeumen` hält die Sperre länger als 5 Sekunden; nichts gelesen, nichts geschrieben; der Aufruf darf wiederholt werden (Entscheid des Orchestrators, 29.11.2026; neu) |
| 77 | nicht root (`setzen`, `erneuern`, `raeumen`) |
| 78 | die Arbeitskopie bestünde auch mit dem neuen Wert die Prüfung von `lauf` nicht (eine andere Abweichung von der Vorgabe); bei `zeigen`: die Paare sind ungleich |

Fälle: die Tests `crates/lauf/src/gateway/tests.rs` (Schreiben beider Dateien und Prüfung von `lauf` danach, nur zwei Werte, gleiche Werte,
falsche Form, fehlende oder kaputte Datei, Verweis an Stelle der Arbeitskopie, des Nutzerordners und der Vorgabe mit unverändertem Ziel,
fremder Eigentümer, schreibbare Datei oder Ordner, Nutzer aus `lauf.json` und Widerspruch, eine andere Abweichung, Zurücklegen nach einem
gescheiterten zweiten Schreiben, `erneuern`, Aufruf vor root; Sperre: ein zweiter Aufruf bei gehaltener Sperre endet nach der Frist mit
75 und ändert nichts, nach dem Freigeben gelingt er, `zeigen` wartet nicht, Verweis an Stelle der Sperrdatei mit unverändertem Ziel,
Sperrdatei mit anderer Art oder anderem Modus, Ordner der Sperrdatei) und `test_bau.py`, Klasse `VorgabeJson` (Schritt 2d). Gegenprobe: Nur die
Arbeitskopie geändert, lehnt `lauf` mit `lauf.vorgabe_route_abweichend` ab (Test `only_the_working_copy_changed_is_refused_by_lauf`).
Eine Referenz in `referenz.py` gibt es nicht: Sie wäre eine zweite Quelle der Regel neben dem Leser von Vertrag 2.

### Rollengruppe und Rollenprogramm (Nachtrag Rolle aus der Gruppe)

`postinst` Schritt 1b (nach 1a, vor 2): **Gruppe.** Fehlt `wb-bruecke` in `/etc/group`, legt `postinst` sie mit `addgroup --system
wb-bruecke` an und schreibt die Marke `/var/lib/werkbank/rollengruppe-angelegt` (`root:root`, 0644, Inhalt `wb-bruecke` und LF). Besteht
sie schon, übernimmt `postinst` sie nur in dieser Form: genau ein Eintrag, gid von 100 bis 999, keine Mitglieder, Passwortfeld `x`, `!`,
`*` oder leer, und keine Hauptgruppe eines Kontos in `/etc/passwd`; sonst ändert es nichts an der Gruppe und am Programm, schreibt die
Journalzeile `werkbank: Rollengruppe wb-bruecke abgelehnt, Code 25` und fährt fort (Entscheidung 7: kein Abbruch; der Halter gibt dann
keine Rolle, `werkbank-pruefen` meldet es). **Programm.** Danach `dpkg-statoverride --update --add root wb-bruecke 2755
/usr/lib/werkbank/werkbank-modellweg`, wenn noch kein Eintrag besteht; ein Eintrag genau dieser Form bleibt, ein anderer wird ersetzt
(`--remove`, dann `--add`). Ein Fehler schreibt `werkbank: Rollenprogramm nicht gesetzt, Code 26` und bricht nicht ab. Kein Konto wird
Mitglied der Gruppe; `postinst` ruft nie `adduser <nutzer> wb-bruecke` und nie `usermod -aG`. In Schritt II (Teil A2) bleibt der
Eintrag `dpkg-statoverride` (Projektentscheid, 04.12.2026): Er setzt dieselbe Form, die schon das Archiv trägt, ein zweiter Lauf ändert nichts, und in
der Wegwerf-VM war er nach beiden Installationen da, ohne dass Schritt 1c eine Abweichung meldete (Teil A2, „Messung am deb“).

`prerm` ändert nichts an Gruppe und Eintrag. `postrm remove` lässt beide liegen (wie `halter.json`). `postrm purge`: zuerst
`dpkg-statoverride --remove /usr/lib/werkbank/werkbank-modellweg`, nur wenn der Eintrag genau `root wb-bruecke 2755` ist; danach, nur wenn
die Marke da ist, `delgroup --system --only-if-empty wb-bruecke` (bleibt die Gruppe, weil sie ein Mitglied hat, geht die Zeile
`werkbank: Rollengruppe wb-bruecke bleibt, Code 27` ins Journal). Eine Gruppe, die vor der Installation da war (keine Marke), bleibt. Die
Marke liegt unter `/var/lib/werkbank` und geht mit dem Ordner. Fälle `entfernen-rolle-*`. Hergeleitet, nicht gemessen: Verhalten von
`dpkg-statoverride` beim Update und beim Entfernen der Datei durch `dpkg` (AL-16).

**Kein `NoNewPrivileges` vor dem Rollenprogramm.** Unter `PR_SET_NO_NEW_PRIVS` wirkt setgid bei `execve` nicht (execve(2)); dann hätte
der Modellweg die gid der Person und bekäme beim Halter `halter.peer`. Darum darf keine Stelle der Kette Kern-Einheit → `werkbank-lauf` →
`werkbank-modellweg` das Flag setzen (die Kern-Einheit hat es schon heute nicht, Abschnitt „Dienste“; `kernsperre` setzt es nur im
Einschluss). Hergeleitet, Messung AL-17.

Warum `dpkg-statoverride` und nicht das Archiv: Beim Entpacken muss eine Gruppe im Archiv schon bestehen (Teil A2, Annahme A2-1); in Schritt
I gibt es kein `preinst`. Mit dem Eintrag bleibt das Archiv bei `root:root` 0755, und Stufe 9 der Gegenprobe bleibt für Teil A unverändert.


### Der Läufer (Schnittstelle, Vertrag Vorführung)

Den Läufer baut der Baustein, der das Drehbuch führt (`rust/spec/vorfuehrung/laeufer/`, Python 3, nur Standardbibliothek). Dieser Vertrag kopiert dessen Vertrag nicht; es gilt dort der Stand. Das Paket garantiert nur:

- Befehl `werkbank-probelauf --ergebnis <datei>`, ruft `drehbuch.py probelauf --ergebnis <datei> --konfig /usr/share/werkbank/probelauf/konfig.json`.
- Exitcodes (am 20.11.2026): 0 alle Schritte bestanden; 1 mindestens ein Schritt nicht bestanden (Datei vollständig); 2 Aufruf falsch, keine Datei; 3 Voraussetzung fehlt (Copilot nicht angemeldet, Gateway nicht erreichbar, kein Schlüssel; die Datei nennt den Code).
- Die Ergebnisdatei ist ein geschlossenes JSON ohne Inhalte, Pfade, Adressen, Namen und Schlüssel (Schritte S1 bis S5, E1, E2, E3, E4-lokal, E4-cloud, E5 und E6 mit `bestanden`, `fehlercode`, `dauer_ms`, dazu Versionen). Form und sichtbare Fälle stehen im Vertrag Vorführung; die Prüfung dort heißt `drehbuch.py pruefe-ergebnis <datei>`.
- Das Paket hängt von `python3` ab (Ubuntu 26.04 liefert es mit). Die Ausschlussliste des deb führt deshalb kein `*.py`; der Läufer ist die einzige Python-Datei im Paket (Fall `liste-gueltig-linux`; mit der Ausschlussliste von Windows wäre er rot: `liste-linux-python-im-windows-paket`).

**Was `werkbank-pruefen` auf einer laufenden Installation meldet (gemessen in VM B, 21.11.2026, Ubuntu 26.04.1; Kern und Brücke mit `systemctl --user start` gestartet).** Frisch installiert, ohne Schlüsseldatei und ohne Anmeldung der Copilot CLI, gibt der Befehl **rc 1** mit den Befunden `pruef.schluessel_fehlt` und `pruef.copilot_fehlt` (mit `sudo`; ohne root kommt `pruef.apparmor_nicht_pruefbar` hinzu, zusammen mit dem Hinweis `pruef.hinweis_sudo`, der nicht zählt). Das ist gewollt: Beide Dateien legt der Betreiber an (Schlüssel des Modellwegs, Anmeldung der Route `copilot`); ohne sie kann keine Sitzung mit dieser Route laufen, und der Befehl soll das sagen, nie still grün sein. Es gibt keinen Befund zu Diensten, Nutzerordner, Einstellungen, Paketstand oder AppArmor. Mit beiden Dateien (Modus 0600, nicht leer, `copilot.schluessel` in der Form einer Zeile) gibt der Befehl mit `sudo` **rc 0** (`pruef.ok: Alle 8 Pruefungen bestanden.`). Ohne root bleibt auch dann `pruef.apparmor_nicht_pruefbar` und damit rc 1; die Liste der geladenen Profile ist nur mit root lesbar (Abschnitt „Der Nutzer“). Der Modellweg ist keine Einheit des Pakets und nie ein Befund. Fälle: `pruefung-linux-schluessel-fehlt-dienste-ok`, `pruefung-linux-nur-copilot-anmeldung-fehlt`, `pruefung-linux-dienst-*`.

**Prüfung `copilot` (Linux; die achte Prüfung, nach dem Schlüssel des Modellwegs, vor dem Vault).** Sie prüft `<heim>/.local/state/agent-workbench/halter/geheim/anmeldung.copilot` (Heim aus `passwd`; Nachtrag Halter, alt: `/var/lib/werkbank/<nutzer>/copilot.schluessel`) nach den Ebenen der Ablage, Art, Eigentümer, Modus 0600, Leere und Form, in dieser Reihenfolge der Zustände `ablage` (eine Ebene ab `.local` ist ein Verweis, kein Ordner, nicht die der Person, für andere schreibbar, für eine Gruppe schreibbar, die nicht die private Gruppe der Person ist, oder `geheim` nicht 0700; neu), `fehlt` (auch: die Ablage fehlt ganz), `art`, `eigentuemer`, `modus`, `leer`, `form`; ohne Nutzer ist der Zustand `nicht_pruefbar`. Die Ebenen öffnet die Prüfung ohne Verweis und als der Nutzer; sie legt keine an. **Private Gruppe (Entscheid des Orchestrators, 28.11.2026):** Gruppenschreibrecht an einer Ebene über `geheim` ist nur hinnehmbar, wenn die Gruppe der Ebene die private Gruppe der Person ist; die Regel ist dieselbe wie im Halter-Vertrag (`rust/spec/halter/README.md`, Punkt „Private Gruppe“): (a) die gid ist die Hauptgruppe des einen Eintrags der uid in `etc/passwd`, (b) `etc/group` hat genau eine Zeile mit dieser gid und nennt kein anderes Mitglied, (c) kein anderer Eintrag in `etc/passwd` hat diese gid als Hauptgruppe; beide Dateien liest die Prüfung unter der Wurzel, streng wie der Halter (NIS-Zeilen, kaputte Zeilen mit Name, uid oder gid, doppelte Einträge und eine gid mit Vorzeichen heben die Ausnahme auf). Ist eine der Dateien nicht lesbar, gilt kein Gruppenschreibrecht (fail closed). Schreibrecht für andere ist nie erlaubt. Der Code (`src/gruppe.rs` des Crates) ist eine wortgleiche Kopie der Funktionen `private_gruppe`, `nss_nur_dateien` und `chmod_g_w` des Halters mit denselben Fällen, wie in `werkbank-anmelden`. **Quellen der Namensdienste (Nachtrag 1, 28.11.2026):** Die Prüfung liest dazu `etc/nsswitch.conf` unter der Wurzel streng wie der Halter: `passwd:` und `group:` genau einmal, `initgroups:` höchstens einmal, jede mit mindestens einer Quelle, jede Quelle `files` oder `systemd`. Eine andere Quelle (`sss`, `ldap`, `nis`, `compat`), eine Aktion in eckigen Klammern, ein unbekanntes Wort, eine fehlende oder doppelte Zeile und eine fehlende oder nicht lesbare Datei machen die Gruppe nicht prüfbar: Gruppenschreibrecht ist dann `ablage`. Grund: Was die Prüfung nicht sieht (LDAP, sssd auf Firmenrechnern), darf nicht zur Annahme einer privaten Gruppe führen. **Abhilfe (Nachtrag 1):** Ist der Zustand `ablage` und ist eine Ebene über `geheim` ein Ordner der Person, für andere nicht schreibbar, aber für eine Gruppe schreibbar, die nicht die private Gruppe ist, steht je solcher Ebene ein Hinweis `pruef.hinweis_copilot_gruppe` mit `chmod g-w` und dem absoluten Pfad der Ebene (Lagefeld `copilot_gruppe`, eine Liste von höchstens vier absoluten Pfaden in der Reihenfolge der Kette; fehlt es, gibt es keine Zeile). Ein Pfad mit einem anderen Zeichen als Buchstabe, Ziffer oder `/._-` steht in einfachen Anführungszeichen. Diese Zeilen nennen Pfade der Ablage-Kette, nie einen Inhalt; sie sind die einzige Ausnahme vom Satz „nennen nie Pfad“ unten. Fälle `pruefung-linux-copilot-ablage-gruppe*`, `pruefung-linux-copilot-gruppe-leer`. Grund: Unter Ubuntu mit umask 002 hat `~/.local` 0775, und die Prüfung meldete `pruef.copilot_ablage`, obwohl der Halter startete (gemessen in der Wegwerf-VM); der Probelauf brach darum mit `copilot.nicht-angemeldet` ab. alt: „für Gruppe oder andere schreibbar“ war immer `ablage`. **Alter Ort (neu):** Liegt `/var/lib/werkbank/<nutzer>/copilot.schluessel` noch da (in jedem Zustand), steht nach der Zeile der Prüfung `copilot` der Befund `pruef.copilot_alter_ort`; die Datei trägt vielleicht ein Token, das niemand mehr liest. Lagefeld `copilot_alt` (`true`; fehlt es, gilt `false`, damit bleiben alle früheren Fälle). Die Form ist die des Halters (Halter-Vertrag 2.3, Fund F11, Projektentscheid, 25.11.2026): ein Wert von 1 bis 12288 druckbaren ASCII-Zeichen ohne Leerzeichen (`\x21` bis `\x7e`) und genau ein LF am Ende; `werkbank-anmelden` schreibt sie so. alt: „genau eine Zeile von 1 bis 4096 druckbaren ASCII-Zeichen ohne Leerzeichen, mit oder ohne LF“. Grund: Eine Datei ohne LF oder mit mehr als 4096 Zeichen meldete der Prüfbefehl anders als der Halter (`pruef.ok` gegen `halter.kein_schluessel`). Die Sätze sind fest, nennen nie Inhalt, Länge oder Pfad. Die Zahl der Prüfungen unter Ubuntu ist damit **8** (`pruef.ok: Alle 8 Pruefungen bestanden.`). Beim `remove` bleibt die Datei (wie `modellweg.schluessel`) und `--vor-entfernen` sagt es mit `pruef.copilot_rest`; `purge` löscht sie (Dateien überschreiben, dann entfernen; als die Person, Entscheidung 5). `--vor-entfernen` sagt zum alten Ort nichts, denn `purge` löscht ihn mit `/var/lib/werkbank`. Fälle: `pruefung-linux-copilot-*`, `pruefung-linux-vor-entfernen-*`.

### Skripte des Pakets

Jeder Schritt ist wiederholbar und bricht die Installation nicht ab. Eine Installation fragt nichts; die einzige Frage des Pakets (`werkbank/ca_zulassung`, Abschnitt „Zulassung der CA“) stellt nur `dpkg-reconfigure` (Priorität `low`). Ein Fehler eines Schritts schreibt eine Zeile ins Journal (`logger -t werkbank-installation`, fester Text, ohne Pfad und Inhalt). Nur ein Fehler beim Entpacken lässt `apt` scheitern.

| Skript | Schritte in dieser Reihenfolge |
|---|---|
| `postinst` (`configure`) | 1. Nutzer bestimmen (`SUDO_USER`; nur für die Dateien dieses Nutzers, nicht für den Neustart in Schritt 4b; nur für den Start des Halters nach einer Erstinstallation, Entscheid des Orchestrators, 29.11.2026). 2. `/var/lib/werkbank/<nutzer>/` mit den Unterordnern (`protokoll/`, `sitzungen/`) anlegen (Modi und Eigentümer wie in der Tabelle), Vorlage des Vaults und der Einstellungen kopieren (Nachtrag Erststart: die Einstellungen aus `erststart.json`, nur wenn die Arbeitskopie fehlt). 2a. `/etc/werkbank/lauf.json` für diesen Nutzer schreiben (Abschnitt „lauf.json“); `ca_zulassung` kommt aus der wartenden Antwort von debconf oder aus der Datei (Abschnitt „Zulassung der CA“); ein Fehler dieses Schritts bricht die Installation nicht ab; ein Programmordner, den der Einschluss ablehnt, lässt nur dieses Harness aus (Journalzeile mit dem Code 19, Abschnitt „lauf.json“, „Prüfung beim Eintragen“). **2c (Nachtrag Halter):** `/etc/werkbank/halter.json` für diesen Nutzer schreiben (Abschnitt „halter.json“); ein Fehler bricht die Installation nicht ab (Journalzeile `werkbank: halter.json nicht geschrieben`, ohne Pfad und Inhalt). Im Heim legt `postinst` nichts an, auch nicht die Ablage. **1b (Nachtrag Rolle aus der Gruppe):** Systemgruppe `wb-bruecke` und `dpkg-statoverride` für `werkbank-modellweg` (Abschnitt „Rollengruppe und Rollenprogramm“; Journalcodes 25 und 26, kein Abbruch). **1a (vor Schritt 2): die Sitzungsordner.** `/var/lib/werkbank/s` und `/var/lib/werkbank/l` gehören `root:root` mit Modus 0755; `/var/lib/werkbank/s/<uid>` und `/var/lib/werkbank/l/<uid>` gehören dem Nutzer mit Modus 0700 (Zustandsordner der Sitzungen und Socket-Ordner; dazu `/var/lib/werkbank/z` und `z/<uid>`, der Zählordner des Probelaufs, siehe `lauf.marker_ordner` unten; siehe `sitzungen` und `laufzeit` in „lauf.json“). Fehlt ein Ordner, legt `postinst` ihn an und prüft ihn danach noch einmal. Gibt es einen der Ordner (auch `/var/lib/werkbank`, `s` und `l` selbst) schon mit fremdem Eigentümer, falschem Modus, als Symlink oder als Nicht-Ordner, endet `postinst` mit dem festen Code 17 (`/var/lib/werkbank`, `s`, `s/<uid>`, `z`, `z/<uid>`) oder 18 (`l`, `l/<uid>`); kein Symlink wird verfolgt, nichts wird geändert (fail closed). **2 (Ende): der Ordner `dienst`.** Nach dem Zustandsordner des Nutzers legt `postinst` `/var/lib/werkbank/<nutzer>/dienst/` an (Eigentümer und Gruppe des Nutzers, Modus genau 0700) und prüft ihn danach noch einmal, wie die Sitzungsordner. Gibt es ihn schon mit fremdem Eigentümer, anderem Modus, als Symlink oder als Nicht-Ordner, endet `postinst` mit dem festen Code 29; kein Symlink wird verfolgt, nichts wird geändert (sonst startet der Dienst mit Exit 3). `postinst` legt `bestand.json` darin nie an und fasst sie nie an; ein Update lässt sie byte-gleich, und `purge` entfernt sie mit dem Zustandsordner. Herkunft: Projektentscheid, 27.11.2026; Vertrag `dienst` DI-L5. **2 (Ende): der Ordner `gespraeche`.** Gleich danach legt `postinst` `/var/lib/werkbank/<nutzer>/gespraeche/` an (Eigentümer und Gruppe des Nutzers, Modus genau 0700) und prüft ihn danach noch einmal, in derselben Weise. Gibt es ihn schon mit fremdem Eigentümer, anderem Modus, als Symlink oder als Nicht-Ordner, endet `postinst` mit dem festen Code 30; kein Symlink wird verfolgt, nichts wird geändert (sonst endet jeder Start in „Lauf starten“ mit `lauf.fortsetzung_kaputt` oder `lauf.intern`). `postinst` legt nichts darin an und fasst nichts darin an; ein Update lässt die Gespräche byte-gleich, und `purge` entfernt sie mit dem Zustandsordner. Herkunft: Projektentscheid, 27.11.2026; Vertrag `start`, Fassung 2. 3. Bei Form B die Kopie `/usr/lib/werkbank/bwrap` aus `/usr/bin/bwrap` anlegen; die Profile des Produkts laden, **nur wenn die Sperre aktiv ist** (nie ein Profil mit Anhang `/usr/bin/bwrap`); danach der Probelauf `werkbank-einschluss selbsttest` als Nutzer ohne Vorrechte. Schlägt eine Voraussetzung dieses Schritts fehl, endet `postinst` mit einem der festen Codes 11 bis 16 (Tabelle unten); das ist der **einzige** Schritt, der die Installation scheitern lässt, weil ein Paket ohne tragenden Einschluss nicht laufen darf. 4. `systemctl --global enable werkbank-kern.service werkbank-bruecke.service wb-halter.service` (alt: ohne `wb-halter.service`). 4a. Die Einheit `werkbank-modellweg.service` eines früheren Pakets: global abschalten, für den Nutzer anhalten und `reset-failed`, die Verknüpfung unter `/etc/systemd/user/default.target.wants/` löschen (keine Reste nach einer Aktualisierung; Fall des Außentests: die alte Einheit ist nach dem Upgrade weg). 4b. **Neustart nach dem Upgrade (Entscheid des Betreibers, 28.11.2026; Abschnitt „Upgrade und laufende Dienste“):** Für jeden Nutzer mit laufendem Nutzer-Manager (`loginctl`, Prüfung des Namens wie bei `SUDO_USER`) starten die laufenden der drei Einheiten mit **einem** Aufruf `systemctl --user --machine=<nutzer>@ try-restart <einheiten>` neu (zuerst Kern, dann Brücke, dann Halter; nie `start` für eine gestoppte Einheit). Eine der drei Einheiten im Zustand `failed` bekommt danach einen Aufruf `reset-failed` und einen Aufruf `start` (Entscheid des Orchestrators, 28.11.2026); eine im Zustand `inactive` (vom Nutzer gestoppt) bleibt aus; je Einheit höchstens ein Start. **Vorher** bekommt jeder dieser Nutzer genau einen Aufruf `systemctl --user --machine=<nutzer>@ daemon-reload`, auch der Nutzer der Notiz vor seinem `start` (Entscheid des Orchestrators, 28.11.2026); scheitert er, nennt `postinst` den Nutzer mit seiner uid in einer Zeile, der Neustart läuft trotzdem, und `postinst` endet mit 0. Ein Name, der die Prüfung nicht besteht, wird übersprungen und mit seiner uid genannt. Läuft eine Einheit nach dem Aufruf nicht (etwa an der Startgrenze), nennt `postinst` sie in einer Zeile und endet trotzdem mit 0. **Erstinstallation (Entscheid des Orchestrators, 29.11.2026; Abschnitt „Start der Dienste ohne Neuanmeldung“):** Ruft dpkg `postinst configure` ohne frühere Version (zweites Argument fehlt oder leer), startet `postinst` danach den Halter des Nutzers, für den Schritt 2c `halter.json` geschrieben hat, mit einem Aufruf `systemctl --user --machine=<nutzer>@ start wb-halter.service`, wenn dieser Nutzer in der Liste steht (laufender Nutzer-Manager) und die Einheit weder läuft noch `failed` ist; die Zeile lautet `werkbank: Start des Halters von <nutzer> nach der Erstinstallation: wb-halter.service`. Läuft der Halter danach nicht, gilt die Zeile „laeuft nach dem Neustart nicht“ wie oben, und `postinst` endet mit 0. Ohne `halter.json` für den Nutzer, für einen anderen Nutzer und nach einem Upgrade startet nichts; Kern und Brücke startet `postinst` auch bei der Erstinstallation nicht (alt: „nie `start` für eine gestoppte Einheit“ ohne Ausnahme). Nach `dpkg-reconfigure` startet nichts neu. Eine Notiz `/run/werkbank-paket-neustart` kommt nur noch vom `prerm` eines früheren Pakets: Für ihren Nutzer starten genau die gemerkten Einheiten wieder (`start`, sie liefen vor dem Upgrade und das alte `prerm` hielt sie an); die Notiz wird in jedem Fall gelöscht (alt: nur der Nutzer aus `SUDO_USER`, und `start` der Einheiten, die das `prerm` angehalten hatte). 5. `werkbank-pruefen` ins Journal (der Rückgabewert zählt nicht). |
| `config` (debconf, vor `postinst`) | Die Frage `werkbank/ca_zulassung` stellen (Priorität `low`: nur `dpkg-reconfigure` fragt). Vorher wird der Wert der Datei `lauf.json` zur Vorgabe der Frage, wenn keine Antwort wartet. Mit `DEBIAN_FRONTEND=noninteractive` bleibt der bisherige Wert. Bricht nie ab. Dazu die Datei `templates` (Wortlaut der Frage). |
| `prerm` (`remove`, `upgrade`, `deconfigure`) | bei `remove`: zuerst `werkbank-pruefen --vor-entfernen` (der Befehl scheitert nie, rc 0; der Satz `pruef.schluessel_rest` erscheint auf der Ausgabe von `apt` und im Journal, wenn eine Schlüsseldatei da ist, ebenso `pruef.copilot_rest` für `anmeldung.copilot`); dann die Benutzereinheiten (Kern, Brücke und Halter) **jedes Nutzers mit laufendem Nutzer-Manager** anhalten (dieselbe Nutzerliste wie `postinst` 4b; Entscheid des Orchestrators, 28.11.2026; alt: nur der Nutzer aus `SUDO_USER`), ebenso bei `deconfigure`. **`dpkg-reconfigure` ruft `prerm upgrade <Version>` mit `DEBCONF_RECONFIGURE=1` auf (gemessen) und ersetzt keine Datei: Dann endet `prerm` sofort, ohne eine Einheit anzuhalten.** Bei einem echten `upgrade` (auch bei derselben Version, `apt install --reinstall`) hält `prerm` keine Benutzereinheit an und schreibt keine Notiz: Die alten Dienste laufen während des Entpackens weiter, und scheitert das Entpacken, laufen sie danach weiter; `postinst` Schritt 4b startet sie mit `try-restart` neu (alt: `prerm` merkte die laufenden in `/run/werkbank-paket-neustart` und hielt sie an) |
| `postrm` (`remove`) | (Nachtrag Halter: auch `wb-halter.service` global abschalten; `halter.json` und die Ablage bleiben) jedes Profil des Produkts entladen (`apparmor_parser -R` auf die Datei; das entlädt alle drei Profile der Datei) und seine übersetzte Zwischendatei `/var/cache/apparmor/<kennung>/usr.lib.werkbank.*` löschen (gemessen auf 26.04.1: `apparmor_parser -R` lässt sie liegen; Fall `entfernen-rueckstand-apparmor-cache`), Einheiten global abschalten. Der Ordner `/var/lib/werkbank` bleibt (Konfiguration). |
| `postrm` (`purge`) | zusätzlich die Antwort auf die Frage `werkbank/ca_zulassung` aus debconf entfernen (`db_purge`; eine neue Installation beginnt wieder mit `offen`), bei Form B die Kopie `/usr/lib/werkbank/bwrap` löschen und `/var/lib/werkbank` samt Schlüsseldatei **löschen** (Dateien überschreiben, dann entfernen; Nachtrag, Entscheid des Orchestrators, 01.12.2026, Fund H4 der Prüfrunde: **jede** reguläre Datei darunter, nicht nur `modellweg.schluessel` und `copilot.schluessel`, wie die Ablage des Halters im Heim. Weil `purge` als root in Ordnern der Nutzer läuft, folgt die Funktion `daten_raeumen` keinem Verweis: jeder Ordner und jede Datei wird mit `O_NOFOLLOW` relativ zum Elternordner geöffnet, nur eine reguläre Datei mit genau einem Namen, die noch die gelistete ist, wird dreimal mit Zufallsbytes überschrieben, mit `fsync` gesichert und entfernt; eine Datei mit zweitem Namen entfernt danach `rm -rf` ohne Überschreiben, und kein anderes Dateisystem wird betreten. **Rückfall (Entscheid des Orchestrators, 01.12.2026):** Fehlt `python3` oder endet es nicht mit 0, steht eine Zeile im Journal (`werkbank: Zustandsordner nicht ueberschrieben`), und vor `rm -rf` überschreibt und entfernt `find <ordner> -type f ( -name modellweg.schluessel -o -name copilot.schluessel ) -exec shred -u {} +` die beiden Schlüsseldateien nach Namen (die alte Zeile von `purge`; sie folgt keinem Verweis); danach löscht `rm -rf` den Ordner wie sonst. Läuft der Block, läuft die Zeile nicht. Tests: `rust/paket/test_bau.py`, Klasse `DatenPurge`. Auf Journal- und SSD-Dateisystemen ist Überschreiben nur begrenzt wirksam; das gilt für beide Wege gleich), `/etc/werkbank/lauf.json` löschen und den Ordner `/etc/werkbank`, wenn er leer ist; `remove` lässt `lauf.json` liegen. **Nachtrag Halter:** vor dem Löschen von `lauf.json` Nutzer, uid und Heim aus ihr lesen (`nutzer` aus `zustand`, `heim`; sonst aus `SUDO_USER` und `passwd`); dann als dieser Nutzer (`setpriv --reuid=<uid> --regid=<gid> --init-groups`) die Ablage räumen: das Heim öffnen, jede Ebene `.local`, `.local/state`, `agent-workbench`, `halter`, `geheim` relativ und mit `O_NOFOLLOW`; ist eine Ebene ein Verweis oder nicht die der Person, dort aufhören; in `geheim/` jede reguläre Datei überschreiben und entfernen, jeden anderen Eintrag nur entfernen, wenn er ein Verweis ist (nie verfolgt); ebenso in `halter/protokoll/` (die Kette des Halters, Halter-Vertrag 2.3; Fund F16, alt: `protokoll/` blieb, und mit ihm `halter/` und `agent-workbench/`), dann `protokoll` mit `rmdir`; danach `geheim`, `halter` und `agent-workbench` mit `rmdir`, nur wenn leer. Fehlen Nutzer und Heim, bleibt die Ablage, und eine Zeile geht ins Journal (`werkbank: Ablage des Halters nicht geraeumt`, ohne Pfad). Dazu `/etc/werkbank/halter.json` löschen. **Nachtrag Rolle aus der Gruppe:** vor dem Löschen von `/var/lib/werkbank` den Eintrag von `dpkg-statoverride` entfernen und die Gruppe `wb-bruecke` löschen, wenn die Marke es erlaubt (Abschnitt „Rollengruppe und Rollenprogramm“, Journalcode 27). Ein Fehler bricht `purge` nicht ab |
**Heimordner `.local` und `.local/state` (Entscheid des Orchestrators, 05.12.2026; Fund: nach `apt purge werkbank` blieben `<heim>/.local` und `<heim>/.local/state` leer stehen, gemessen in der Wegwerf-VM, `fs_diff=2`):** Der Vertrag „`purge` löscht alles“ bleibt; der Fix ist eine Marke. **`postinst` Schritt 2h**, nach Schritt 2a und vor dem Start des Halters in Schritt 4b: Für den Nutzer aus Schritt 1 legt `postinst` die Ebenen `.local` und `.local/state` im Heim an, wenn sie fehlen. Das geschieht als der Nutzer (`setpriv --reuid=<uid> --regid=<gid> --clear-groups`), mit `mkdir` und Modus 0700, ohne einem Verweis zu folgen. Steht an der Stelle ein Verweis oder eine Datei, legt `postinst` nichts an und markiert nichts. Kann `state` nicht angelegt werden, nachdem derselbe Lauf `.local` angelegt hat, entfernt `postinst` `.local` wieder und markiert nichts. Nur für eine Ebene, deren `mkdir` mit 0 endete, schreibt `postinst` eine Zeile in die Marke `/var/lib/werkbank/heim-angelegt` (`root:root`, 0644): den Nutzernamen und ein festes Wort, `local` oder `state`. Die Marke enthält keinen Pfad und liegt nie im Heim. Eine Ebene, die vorher da war, bekommt keine Marke. Grund: Gemessen legte bisher der Halter beim ersten Start beide Ebenen an (Halter-Vertrag 2.3, Schritt 3), und der Halter läuft als die Person und kann nicht nach `/var/lib/werkbank` schreiben. **`postrm purge`**, nach dem Räumen der Ablage und vor dem Löschen von `/var/lib/werkbank` (Funktion `heim_raeumen`): Je Nutzer der Marke leitet `postrm` uid, gid und Heim neu aus `passwd` ab und liest keinen Pfad aus der Marke. Als dieser Nutzer (`setpriv` wie oben) entfernt es nur markierte Ebenen, nur mit `rmdir`, nie mit `rm -r`, ohne einem Verweis zu folgen, zuerst `state`, dann `.local`. Eine Ebene, die ein Verweis ist, nicht dem Nutzer gehört oder nicht leer ist, bleibt; Fremdes darin bleibt unverändert. Danach entfernt `postrm` die Marke. `remove` lässt Marke und Ebenen liegen. **Restfall (Entscheid des Orchestrators, 05.12.2026):** Legt der Halter oder `werkbank-anmelden` eine der beiden Ebenen später selbst an, etwa für einen anderen Nutzer oder nachdem die Person `~/.local` gelöscht hat, gibt es keine Marke. Diese Ebene bleibt nach `purge` stehen. Das ist die sichere Richtung: Das Paket entfernt nie eine Ebene, deren Herkunft es nicht belegen kann. Tests: `rust/paket/test_bau.py`, Klasse `HeimMarke` (markiert und leer, markiert mit fremdem Inhalt, nicht markiert, Verweis bei Anlage und bei `purge`, Rücknahme von `.local`, Reihenfolge; der Ablauf Installation, Halter, `purge` mit Gegenprobe ohne die Änderung).


**Feste Fehlercodes des `postinst` (Schritt 3; `dpkg` meldet `postinst … returned error exit status N`; gemessen auf 26.04.1):**

| Code | Ursache | Meldung beginnt mit |
|---|---|---|
| 11 | `/usr/bin/bwrap` fehlt (Paket `bubblewrap`) | `werkbank-einschluss:` |
| 12 | `apparmor_parser` fehlt (Paket `apparmor`) | `werkbank-einschluss:` |
| 13 | die Profildatei `/etc/apparmor.d/usr.lib.werkbank.werkbank-einschluss` fehlt oder ist nicht lesbar | `werkbank-einschluss:` |
| 14 | der Parser lehnt das Profil ab (seine Meldung wird durchgereicht) | `werkbank-einschluss:` |
| 15 | ein **fremdes Profil** hängt schon am **Pfad des Starters** `/usr/lib/werkbank/werkbank-einschluss`; nichts wird geändert | `werkbank-einschluss:` |
| 16 | der Probelauf scheitert nach dem Laden | `werkbank-einschluss:` |
| 17 | `/var/lib/werkbank`, `/var/lib/werkbank/s`, `s/<uid>`, `/var/lib/werkbank/z` oder `z/<uid>` hat fremden Eigentümer oder falschen Modus oder ist ein Symlink oder kein Ordner (Schritt 1a); nichts wird geändert | `werkbank-einschluss:` |
| 18 | `/var/lib/werkbank/l` oder `l/<uid>` aus demselben Grund | `werkbank-einschluss:` |
| 19 | **kein Abbruch** (Projektentscheid): ein Programmordner eines Harness (Schritt 2a) berührt den Anmeldespeicher oder enthält ein Geheimnissegment nach der Regel des Einschlusses; `postinst` endet mit **Exit 0**, trägt dieses Harness nicht ein und schreibt die Journalzeile `werkbank: Programmordner abgelehnt, Code 19, Harness <name>` (ohne Pfad, ohne Inhalt) und die Meldung `werkbank: ein Programmordner des Harness <name> …; das Harness ist nicht eingetragen (Code 19)` | `werkbank:` |
| 29 | `/var/lib/werkbank/<nutzer>/dienst` hat fremden Eigentümer oder falschen Modus oder ist ein Symlink oder kein Ordner (Schritt 2, Ende); nichts wird geändert. Herkunft: Projektentscheid, 27.11.2026; Vertrag `dienst` DI-L5 | `werkbank-einschluss:` |
| 30 | `/var/lib/werkbank/<nutzer>/gespraeche` hat fremden Eigentümer oder falschen Modus oder ist ein Symlink oder kein Ordner (Schritt 2, Ende); nichts wird geändert. Herkunft: Projektentscheid, 27.11.2026; Vertrag `start`, Fassung 2 | `werkbank-einschluss:` |
| 31 | `/var/lib/werkbank-agenten` ist ein Symlink oder hat nicht `root:root` mit Modus 0755, oder `/var/lib/werkbank-agenten/<nutzer>` hat fremden Eigentümer oder falschen Modus oder ist ein Symlink oder kein Ordner (Schritt 2, Ende, dritter Teil); nichts wird geändert. Herkunft: Auftrag des decision 2026-12-15; Vertrag `dienst`, „Nachtrag 15.12.2026: Eigener Ordner des Agenten“ | `werkbank-einschluss:` |

**Schritt 2, dritter Teil: der Ordner der Agenten (Auftrag des decision 2026-12-15).** Nach dem Ordner der Gespräche legt `postinst` `/var/lib/werkbank-agenten` (`root:root`, 0755) und `/var/lib/werkbank-agenten/<nutzer>` (der Nutzer, 0700) mit denselben Prüfungen wie bei den Ordnern von Schritt 1a an (Block `agentenordner`, fester Code 31: Eigentümer, Modus, Symlink, kein Ordner; nichts wird geändert, kein Symlink wird verfolgt). Er schreibt `lauf.agenten` in `kern.json` (Tabelle oben) und fasst nie einen Eintrag darin an; `purge` entfernt `/var/lib/werkbank-agenten` nach `/var/lib/werkbank` (Block `agenten` in `postrm`, ein Symlink geht selbst). Unter Windows gibt es nichts davon. Fälle: `dienstkonfig-agenten-folgt-dem-nutzernamen` (sichtbar) und die Klasse `Agentenordner` in `rust/paket/test_bau.py` (Ordner, Modi, Eigentümer, Gegenprobe ohne den Schritt, Aufruf an der richtigen Stelle, `purge`).

Ohne aktive Sperre gelten 11 und 16 (der Probelauf muss auch ohne Profil gelingen), 12 bis 15 entfallen. Code 0 bei sauberem Lauf und beim erneuten Lauf (`upgrade`). Fehlt der Starter (nur im Gerüstbau), lädt `postinst` das Profil und überspringt den Probelauf; der Prüfbefehl meldet die fehlende Datei.

### Upgrade und laufende Dienste (Entscheid des Betreibers, 28.11.2026)

**Lage (gemessen am 28.11.2026 in einer Wegwerf-VM):** Mit `sudo dpkg -i` hielt `prerm` Halter, Brücke und Kern an und `postinst`
startete sie wieder; der Nutzer kam nur aus `SUDO_USER`. Ohne `SUDO_USER` (root-Shell, `systemd-run`, also auch `unattended-upgrades`) hielt
das Paket nichts an, und alter Halter, Kern und Brücke liefen mit gelöschter Datei weiter.

**Entscheid (Form 1 und Form 3):**

- **Nutzerliste.** `prerm` und `postinst` nehmen jeden Nutzer, den `loginctl list-users` nennt und dessen `user@<uid>.service` aktiv ist
  (Block `# --- nutzerliste begin/end`, in beiden Skripten gleich). Für jeden Namen gilt dieselbe strenge Prüfung wie für `SUDO_USER`:
  nicht `root`, nur `a-z`, `0-9`, `_` und `-`, Beginn mit `a-z` oder `_`, höchstens 32 Byte, und `getent passwd` nennt denselben Namen mit
  derselben uid. Ein Name, der sie nicht besteht, wird übersprungen und im `postinst` mit seiner uid genannt
  (`werkbank: Nutzer mit uid <uid> uebersprungen, der Name ist nicht gueltig; seine Dienste starten nicht neu`; eine uid, die keine Zahl
  ist: `werkbank: ein Nutzer uebersprungen, seine uid ist keine Zahl; seine Dienste starten nicht neu`). Der Name selbst erscheint nie,
  nichts wird geraten. Die uid 0 zählt nie und wird nicht genannt.
- **Nur `try-restart`.** Nach einem Upgrade startet `postinst` je Nutzer die laufenden Einheiten mit einem Aufruf `try-restart` neu; eine
  gestoppte Einheit (`inactive`) startet nie. Gemessen: ein Aufruf für drei Einheiten dauerte 0,32 s und kostete je Einheit einen Start.
- **Erstinstallation (Entscheid des Orchestrators, 29.11.2026).** Ohne frühere Version gibt es kein Upgrade und keine vom Nutzer gestoppte Einheit dieses Pakets. Dann startet `postinst` den Halter des Nutzers von `halter.json` einmal mit `start`, wenn er weder läuft noch `failed` ist (Abschnitt „Start der Dienste ohne Neuanmeldung“, Fälle `neustart-erstinstallation-*`, Gegenfall `neustart-upgrade-gestoppter-halter-bleibt-aus`).
- **Neue Definition nach dem Upgrade (Entscheid des Orchestrators, 28.11.2026).** Ändert ein Upgrade eine Nutzer-Einheit (etwa
  `Type=simple` zu `Type=notify`), kennt der laufende Nutzer-Manager noch die alte Definition; `systemctl daemon-reload` in Schritt 4
  lädt nur den System-Manager neu. Darum ruft `postinst` in Schritt 4b für jeden Nutzer der Liste zuerst
  `systemctl --user --machine=<nutzer>@ daemon-reload` auf, vor `try-restart` und, auf dem Weg der Notiz eines früheren `prerm`, vor
  `start`. Danach läuft jede neu gestartete Einheit mit der neuen Definition. Gemessen am 28.11.2026 in einer Wegwerf-VM (Upgrade von
  einem Paket mit `Type=simple` des Kerns auf eines mit `Type=notify`): mit dem Aufruf `Type=notify`, ohne ihn `Type=simple`, beide Male
  `NeedDaemonReload=no` und je Einheit genau ein Start; `NeedDaemonReload` allein zeigt die alte Definition also nicht. Der Name kommt
  nur aus der Liste. Scheitert der Aufruf (etwa wenn der Nutzer-Manager zwischen Liste und Aufruf endet), schreibt `postinst`
  `werkbank: daemon-reload fuer Nutzer <nutzer> (uid <uid>) gescheitert; ein Neustart nutzt die alte Definition der Einheiten; systemctl --user daemon-reload`
  und die Journalzeile `werkbank: daemon-reload gescheitert`; der Neustart läuft trotzdem, `postinst` endet mit 0.
- **Gescheiterte Einheiten (Entscheid des Orchestrators, 28.11.2026).** `try-restart` startet keine Einheit im Zustand `failed`; ein Kern,
  der vor dem Upgrade gescheitert war, blieb so auch danach gescheitert (gemessen). Darum liest `postinst` nach dem `daemon-reload` je
  Nutzer den Zustand jeder der drei Einheiten, die weder läuft noch in der Notiz steht (`systemctl --user --machine=<nutzer>@ is-failed`).
  Für die Einheiten im Zustand `failed` folgen ein Aufruf `reset-failed` (er löscht auch den Zähler der Startgrenze) und ein Aufruf
  `start`, mit der Zeile `werkbank: Start der gescheiterten Dienste von <nutzer>: <einheiten>`. Eine Einheit im Zustand `inactive` (vom
  Nutzer gestoppt) bleibt aus. Jede Einheit steht in höchstens einer Liste (laufend, Notiz oder `failed`) und bekommt höchstens einen
  Start. Läuft sie danach nicht, nennt `postinst` sie wie bei der Startgrenze, und `postinst` endet mit 0. Der Name kommt nur aus der Liste.
  Gemessen am 28.11.2026 in einer Wegwerf-VM (Ubuntu 26.04.1, systemd 259; der Kern vor dem Upgrade `failed` über einen Stellvertreter,
  der sofort mit Fehler endete, danach wieder die Einheit des Pakets; die Brücke `inactive`, der Halter `active`): Mit dem neuen `postinst`
  lief der Kern danach mit genau einem Start, die Brücke blieb `inactive`, der Halter startete genau einmal neu. Mit dem `postinst` davor
  blieb der Kern `failed` (0 Starts). Liefen alle drei vor dem Upgrade, startete jede genau einmal neu. dpkg endete jedes Mal mit 0.
- **Startgrenze.** Sie bleibt, wie sie ist (gemessen: `StartLimitIntervalUSec=10s`, `StartLimitBurst=5`). Läuft eine Einheit nach dem
  Aufruf nicht, nennt `postinst` sie
  (`werkbank: Einheit <einheit> von <nutzer> laeuft nach dem Neustart nicht (Startgrenze oder Fehler); systemctl --user status <einheit>`,
  dazu die Journalzeile `werkbank: Einheit nicht neu gestartet`). Das Paket bleibt installiert, `postinst` endet mit 0. Danach meldet
  `werkbank-pruefen` die Einheit als `fehlgeschlagen`.
- **Was ein Upgrade abbricht.** Vor dem Aufruf schreibt `postinst` je Nutzer eine Zeile
  `werkbank: Neustart der Dienste von <nutzer>: <einheiten>; laufende Sitzungen enden, wartende und erteilte Freigaben verfallen`. Eine
  laufende Sitzung ist ein Kind des Kerns; der Neustart beendet die Control-Group der Einheit und damit die Sitzung. Der neue Halter lehnt
  jeden Schein ab, der vor seinem Start ausgestellt wurde (`rust/spec/halter/README.md`, Neustart): Jede wartende oder erteilte, noch
  nicht eingelöste Freigabe verfällt. Eine Verbindung zum Halter endet (gemessen mit einem Klienten: EOF, 0 Byte). Der Abbruch einer echten
  Sitzung ist hergeleitet, nicht gemessen (ohne Konto keine Sitzung).
- **Anzeige.** `werkbank-pruefen` meldet einen alten Prozess als `pruef.neustart_noetig` (Abschnitt „Prüfbefehl“, Regel „Neustart nötig“).
  Das deckt den Fall, dass ein Neustart scheitert oder ein Nutzer-Manager erst nach dem Upgrade startet.

Gegenproben: Fälle `neustart-*` (Form unten): Upgrade ohne und mit `SUDO_USER`, `prerm` hält beim Upgrade nichts an, zwei Nutzer, nur
laufende Einheiten, ohne Nutzer-Manager, ohne `loginctl`, Startgrenze, ungültige Namen (Gegenfall), uid 0, `dpkg-reconfigure`, die Notiz
eines früheren `prerm`, `remove` für alle Nutzer und ohne `SUDO_USER`; dazu (Entscheid des Orchestrators, 28.11.2026) „Upgrade ändert eine
Nutzer-Einheit, danach läuft die neue Definition“ (`neustart-einheit-geaendert`: `daemon-reload` vor `try-restart`) und ein gescheitertes
`daemon-reload` (`neustart-reload-scheitert`); dazu (Entscheid des Orchestrators, 28.11.2026) „failed vorher, active nachher“
(`neustart-gescheitert-startet`, `neustart-gescheitert-neben-laufenden`), „inactive bleibt aus“ (`neustart-inaktiv-bleibt-aus`), „failed, Start
scheitert, genannt, rc 0“ (`neustart-gescheitert-start-scheitert`) und die Notiz neben einer gescheiterten Einheit
(`neustart-alte-notiz-und-gescheitert`, je Einheit ein Start). `rust/paket/test_bau.py` führt `prerm` ganz und die Blöcke
`nutzerliste` und `neustart` des `postinst` gegen jeden Fall aus.

### lauf.json (Nachtrag 21.11.2026: `werkbank-lauf` im Paket lauffähig)

`werkbank-lauf` liest im ausgelieferten Bau `/etc/werkbank/lauf.json` (Crate `lauf`, `src/konfig.rs`, geschlossene Form, Fassung 1) und prüft Eigentümer und Modus. `postinst` schreibt die Datei in Schritt 2a für den Nutzer aus Schritt 1 (`SUDO_USER`; bei mehreren Nutzern gilt der zuletzt installierende, Fassung 1 kennt einen Nutzer je Rechner). Eigentümer `root:root`, Modus 0644, atomar (temporäre Datei im selben Ordner, dann `rename`). Jeder Wert stammt aus dem Skript, aus `passwd` (`getent`, nie aus der Umgebung des Aufrufers) oder aus der Suche in festen Ordnern; ist ein Wert keine saubere Ordnerform (`referenz.lauf_ordner_form`: absolut, ohne `//`, ohne `.`- und `..`-Segment, nur `A-Za-z0-9._/+@-`), schreibt `postinst` keine Datei und die Journalzeile `werkbank: lauf.json nicht geschrieben`. Ein erneutes Schreiben nach einer späteren Installation eines Harness: `sudo dpkg-reconfigure werkbank`.

| Feld | Wert | Grund |
|---|---|---|
| `einstellungen`, `vault`, `protokoll`, `zustand` | `/var/lib/werkbank/<nutzer>/einstellungen.json`, `…/vorfuehr-vault`, `…/protokoll`, `/var/lib/werkbank/<nutzer>` | Zustandsordner der Installation (Vertrag 1) |
| `sitzungen` | `/var/lib/werkbank/s/<uid>`, 0700, Eigentümer der Nutzer, von `postinst` angelegt (`/var/lib/werkbank/s` 0755 `root`) | Hier liegt je Sitzung der Zustandsordner des Einschlusses (`<sitzung>/zustand`). Er darf **nicht** unter `zustand` (`/var/lib/werkbank/<nutzer>`) oder `laufzeit` liegen: `lauf` schützt beide samt dem Ordner der Schlüsseldateien, und der Starter lehnt einen eingehängten Ordner in einem geschützten Ordner ab (Exit 5, `lauf.einschluss_fehlt`). Gemessen in einer frischen VM: mit `sitzungen` unter `zustand` endete jeder Lauf mit diesem Code (Beschreibung mitgeschnitten). Das Beispiel `/var/lib/werkbank/<nutzer>/sitzungen` des Einschluss-Vertrags gilt für die Ziellisten (`zustand/sitzungen/<sitzung>.zielliste.json`), nicht für den Zustandsordner |
| `gespraeche` | `/var/lib/werkbank/<nutzer>/gespraeche` (der Zustandsordner plus `/gespraeche`, nach dem Namen wie `einstellungen` und `protokoll`; nicht nach der uid), 0700, Eigentümer der Nutzer, von `postinst` angelegt und geprüft (Code 30) | Pflichtschlüssel von „Lauf starten“ (Fassung 2; ohne ihn endet jeder Start mit `lauf.konfig_kaputt`). Hier liegt je Sitzung `<sitzung>/` mit `gespraech.json` und dem Zustandsordner des Harness. Der Ort liegt im Zustandsordner der Installation, damit `purge` ihn mit löscht. Anders als `sitzungen` darf er unter `zustand` liegen: Der Einschluss bindet nur den eigenen Baum einer Sitzung ein und lässt einen Zustandsordner unter einem geschützten Ordner zu, nie einen geschützten Ordner selbst (Vertrag `start`, Abschnitt „Ablage des Gesprächs“). `lauf` läuft als der Nutzer und dürfte den Ordner im Elternordner (`/var/lib/werkbank/<nutzer>`, Eigentümer der Nutzer, 0700) selbst anlegen; `postinst` legt ihn trotzdem an und prüft ihn, damit eine fremde Form bei der Installation auffällt und nicht bei jedem Start. `kern.json` trägt denselben Wert als `lauf.gespraeche`. Herkunft: Projektentscheid, 27.11.2026; Vertrag `start`, Fassung 2 |
| `heim` | Heimordner aus `getent passwd <nutzer>` | nie aus der Umgebung |
| `programme` | `rangkern`, `werkbank-modellweg`, `werkbank-lauf-kind`, `such-mcp`, `einschluss-weiter` unter `/usr/lib/werkbank/` | Positivliste |
| `schluessel` | `lokal`: `…/modellweg.schluessel`, `copilot`: `…/copilot.schluessel` | die Route nennt ihren Schlüssel in der Einstellungsdatei (`schluessel`: `copilot` für die Cloud-Route, `lokal` für die lokale); die Dateien nennt der Paketvertrag. **Nachtrag Halter:** Der Eintrag `copilot` bleibt in diesem Zug unverändert, weil `werkbank-lauf` (Vertrag 1) und der Modellweg (Vertrag 8) ihn heute lesen; an diesem Ort liegt nach dem Nachtrag kein Token mehr. Er entfällt mit dem Zug, der den Modellweg auf den Halterweg stellt (OPEN 28); bis dahin findet die Cloud-Route kein Token und scheitert sichtbar |
| `laufzeit` | `/var/lib/werkbank/l/<uid>`, 0700, Eigentümer der Nutzer, von `postinst` angelegt | Der längste Socketpfad ist `laufzeit` + `/` + Sitzungskennung (höchstens 64 Byte) + `/modell.sock` (11 Byte). Mit der größten uid (10 Stellen) sind das 30 + 1 + 64 + 12 = 107 Byte, die Grenze von `lauf` (`SOCKET_MAX` 107; `sun_path` 108 mit dem Nullbyte). Die Länge hängt nur an der uid, nie am Nutzernamen (32 Zeichen wären zu lang); `/run` fiele nach dem Neustart weg |
| `ca_zulassung` | `offen` (Vorgabe, fail closed). Er ändert sich nur durch einen ausdrücklichen Schritt eines Admins mit root: die wartende Antwort der Frage von `dpkg-reconfigure` oder der Befehl `werkbank-ca-zulassung` (Abschnitt „Zulassung der CA“). Ohne diesen Schritt bleibt der Wert der Datei, auch einer, den ein Admin von Hand eingetragen hat; ein anderer früherer Wert als `zugelassen`, `offen` oder `abgelehnt` wird nie übernommen | Die Antwort der Organisation auf die lokale CA (Vertrag 8, Abschnitt 12) liegt nicht vor; `offen` ist fail closed: die Cloud-Route startet nicht (der Modellweg endet mit `mw.ca_nicht_zugelassen`), die lokale Route ist nicht betroffen. Der Läufer liest die Datei bei jedem Start einer Sitzung (`rust/crates/lauf/src/ablauf.rs:145`): Ein neuer Wert gilt für die nächste Sitzung, ohne Neustart des Dienstes |
| `ausfuhrtor` | `{"hookordner": "/var/lib/werkbank/ausfuhrtor/<uid>"}`, immer, als letztes Feld (Nachtrag 16.12.2026, Abschnitt „Hookordner des Ausfuhrtors“) | `lauf` legt mit dem Schlüssel den Agenten in einen eigenen Git-Ordner statt in das Repo der Person. Der Wert kommt jedes Mal aus `postinst`, nie aus der alten Datei, auch wenn der Hookordner nicht angelegt werden konnte: Dann endet ein Start in einem Repo mit 69 statt ohne Tor zu laufen (fail closed). |
| `harness`, `programmordner`, `path` | je gefundenem Harness (`copilot`, `pi`, `opencode`) ein Eintrag, in dieser Reihenfolge; sonst fehlt er und `lauf` endet mit seinem festen Code | siehe unten |

**opencode nur in der festen Fassung (Entscheid des Orchestrators, 27.11.2026).** `lk_suche opencode` sucht `opencode` an denselben Orten wie die anderen Harness. Eingetragen wird der echte Pfad nur, wenn seine sha256 gleich der festen Summe ist, die zur CPU passt. Es gibt zwei feste Summen, beide vom Hersteller: `LK_OPENCODE_SHA256` für eine CPU mit dem Merkmal `avx2` (das Programm `package/bin/opencode` von npm `opencode-linux-x64@1.19.5`) und `LK_OPENCODE_BASELINE_SHA256` für eine CPU ohne `avx2` (dieselbe Datei von npm `opencode-linux-x64-baseline@1.19.5`). Das `postinstall` von `opencode-ai@1.19.5` verlinkt die gewählte Datei als `bin/opencode.exe` (gemessen in einer Wegwerf-VM, harter Link). **Gemessen am 27.11.2026:** In 1.19.5 sind beide Dateien Byte für Byte gleich (je 214386864 Byte, `cmp` ohne Unterschied), darum sind auch die zwei Summen gleich, `7df4e4136301f16589b0f30bf91a61380fca5f8ef22dd36570f5ebe1d4ec802c`. Die Tarballs unterscheiden sich nur in `package.json` (Name): `opencode-linux-x64-1.19.5.tgz` hat sha256 `2d7cfc303decc6cbbcdb22ff1be258b03ce2b5eae57583545afc8f12c01dd5e0`, `opencode-linux-x64-baseline-1.19.5.tgz` hat `2249989386aab6b4055d0e8b79fa09874e715c3b15805728543211514b872d88` (Quelle: Registry von npm, Prüfsumme `integrity` stimmt). Die Wahl nach der CPU ändert darum heute nichts am Ergebnis; sie bleibt, weil eine spätere Fassung abweichen kann. Ob die Datei auf einer CPU ohne `avx2` läuft, ist nicht gemessen.
**Wahl nach der CPU (`lk_avx2`).** Wie das `postinstall` von `opencode-ai`: `avx2` ist als Wort (Leerraum oder Zeilenrand davor und danach, Groß- und Kleinschreibung gleich) in `/proc/cpuinfo` vorhanden; fehlt die Datei oder ist sie nicht lesbar, gilt „kein `avx2`“. Mit `avx2` zählt nur `LK_OPENCODE_SHA256`, ohne `avx2` nur `LK_OPENCODE_BASELINE_SHA256`; die Summe der anderen Fassung wird nicht eingetragen. Jede andere Datei, auch eine andere Fassung oder ein anderer Bau von opencode, wird nicht eingetragen; dazu die feste Journalzeile `werkbank: opencode nicht in der festen Fassung, nicht eingetragen` ohne Pfad. opencode ist ein eigenes Programm ohne `node`; sein Programmordner ist die Paketwurzel `<präfix>/lib/node_modules/opencode-ai`. Die Fälle `laufkonfig-opencode-npm` und `laufkonfig-drei-harness` tragen die Summen nicht (sie setzen den gefundenen Pfad voraus); die Wahl und die Summen prüfen `test_opencode_is_entered_only_in_the_fixed_version` und `test_opencode_sum_follows_the_avx2_of_the_cpu` in `rust/paket/test_bau.py` (mit zwei verschiedenen Ersatzsummen, damit eine falsche Wahl auffällt).

**Suche der Harness.** In dieser Reihenfolge, der erste Treffer zählt: `<heim>/.nvm/versions/node/v<a>.<b>.<c>/bin` (**die höchste Version zuerst**, Zahlenvergleich von Haupt-, Neben- und Patchstand: `v22.10.0` vor `v22.1.0` vor `v9.0.0`; Ordner, die kein Versionsname dieser Form sind, zählen nicht; hat die höchste Version das Programm nicht, gilt die nächste), `<heim>/.local/bin`, `<heim>/.npm-global/bin`, `<heim>/.volta/bin`, `/usr/local/bin`, `/usr/bin`. Es läuft kein Programm des Nutzers und keine Shell. Eingetragen wird der echte Pfad (`readlink -f`), und nur, wenn er unter `/usr/`, `/opt/` oder unter `<heim>/.nvm`, `.local`, `.npm-global`, `.volta` liegt, nie unter einem Arbeitsordner (Fall: ein Verweis nach `<heim>/projekt/pi` wird nicht genommen). `node` kommt aus demselben Ordner, sonst aus `/usr/local/bin` oder `/usr/bin`.
**Programmordner (Nachtrag 21.11.2026).** Je Harness die **Paketwurzel**, nie der npm-Präfix: der Ordner `<präfix>/lib/node_modules/<paket>` (bei `@scope/paket` zwei Ebenen unter `lib/node_modules`) oder, wenn das Programm keine Datei eines solchen Pakets ist, der Ordner des Programms; dazu der Ordner von `node` (der Ordner, in dem die Datei liegt, also dessen `bin`, nicht zwei Ebenen darüber). Grund: Ein Präfix wie `<heim>/.local` (so installiert `npm --prefix ~/.local`) enthält den Anmeldespeicher `.local/share/keyrings`; der Einschluss lehnt ihn ab, und jede Sitzung endet mit `lauf.einschluss_teil: 5 verboten`, auch die mit der Copilot CLI (gemessen 21.11.; in der Wegwerf-VM unten wiederholt). Die Paketwurzel ist der engste Ordner, mit dem eine Sitzung bis zum Eingabefeld läuft (Messung im Abschnitt „Messung Programmordner“); `<präfix>/bin` hält nur den Verweis, eingetragen wird der echte Pfad (`readlink -f`) im Paketordner. Nichts unter `/usr` (der Einschluss bindet `/usr` ganz); Doppel und Ordner in einem anderen Programmordner entfallen (der Einschluss lehnt sich überlappende Ordner ab). `path` ist `/usr/local/bin:/usr/bin:/bin`, mit dem `bin`-Ordner von `node` davor, wenn er nicht unter `/usr` liegt.
**Prüfung beim Eintragen (Code 19).** `postinst` und `dpkg-reconfigure` prüfen **jeden** Programmordner vor dem Schreiben mit `werkbank-pruefen --programmordner <heim> <ordner>` (Exit 0 erlaubt und keine Ausgabe; Exit 1 verboten, eine feste Zeile `pruef.programmordner_verboten: …`; jeder andere Ausgang zählt als verboten). Der Befehl ruft die zwei Funktionen des Einschlusses (`hat_geheimnisteil` und `beruehrt_anmeldespeicher` in `crates/einschluss/src/verbote.rs`, dieselben wie `kopf_pruefen` des Profils) mit einem Harnessnamen, der keine eigene Anmeldedatei hat, also strenger als jede Sitzung ist. **Es gibt keine zweite Fassung der Regel**, weder in Shell noch hier im Text; der Entwurf mit einem Prüfmodus des vorhandenen Crates `werkbank-pruefen` (er hängt nur von `einschluss` ab) wurde gewählt, weil der Befehl ohnehin im Paket liegt, vor `postinst` entpackt ist und ohnehin dieselbe Lage prüft; ein Modus im Starter `werkbank-einschluss` ist ausgeschlossen (der Starter nimmt keine freien Argumente). Ein verbotener Ordner **beendet `postinst` nicht** (Projektentscheid ersetzt den Abbruch mit Code 19 aus dem Stand vom 21.11.2026): Das Harness mit dem verbotenen Ordner wird nicht eingetragen, weder `harness.<name>` noch seine Ordner stehen in `lauf.json` (so startet keine Sitzung dieses Harness, fail closed vor dem Einschluss); die Prüfung geht je Harness der Reihe nach über Paketwurzel und Ordner von `node` (nichts unter `/usr`), der erste verbotene Ordner zählt. `postinst` schreibt die feste Journalzeile `werkbank: Programmordner abgelehnt, Code 19, Harness <name>` und endet mit Exit 0; die Dienste, das andere Harness und Schritt 4b (Neustart nach einem Update) laufen weiter. Die Codes 11 bis 18 bleiben hart. **Zustandsdatei `/var/lib/werkbank/programmordner-abgelehnt`** (`root:root` 0644, atomar geschrieben, unter dem Zustandsordner, den `purge` mit löscht): je abgelehntes Harness eine Zeile `<harness> <ordner>` (Harness `copilot`, `pi` oder `opencode`, Ordner absolut, ASCII, ohne Leerzeichen); sie wird bei jeder Konfiguration neu geschrieben und **entfernt, wenn die Konfiguration keinen verbotenen Ordner findet** (fehlt der Befehl im Gerüstbau, bleibt sie, wie sie ist). Sie ist der einzige Weg, auf dem `werkbank-pruefen` den abgelehnten Ordner erfährt: es gibt keine zweite Suche mit eigener Logik. Ein Gerüstbau ohne den Befehl überspringt die Prüfung mit einer Journalzeile; ein ausgelieferter Bau hat ihn immer (Pflichtdatei des Manifests).
**Prüfbefehl.** `werkbank-pruefen` liest `lauf.json` (`heim`, `programmordner`, `harness`) und prüft jeden eingetragenen Programmordner gegen dieselbe Regel: ein verbotener Ordner ist ein **Befund** mit dem Code `pruef.programmordner_verboten` (rc 1, zählt in `pruef.rot`), auch in einer Datei aus einer früheren Installation. Dazu liest der Befehl die Zustandsdatei `/var/lib/werkbank/programmordner-abgelehnt` (höchstens 4096 Byte, nur eine gewöhnliche Datei, kein Verweis; eine Zeile anderer Form zählt nicht, jedes Harness einmal, die erste Zeile gilt) und zeigt je abgelehntes Harness, in der Reihenfolge `copilot`, `pi`, `opencode`, **eine Zeile** mit dem festen Code und dem festen Aufbau `pruef.programmordner_verboten: Harness <name> nicht eingetragen. Abhilfe: Harness unter einem anderen Praefix installieren, dann dpkg-reconfigure werkbank. Ordner: <ordner>` (rc 1, zählt in `pruef.rot`; der Ordner steht zuletzt, damit eine Kürzung bei 200 Byte nur sein Ende nimmt und die Abhilfe ganz bleibt; die Zeile von `lauf.json` oben beginnt mit `pruef.programmordner_verboten: Ein Programmordner`, die Zeile des Harness mit `pruef.programmordner_verboten: Harness `). Ein abgelehntes Harness bekommt nicht zusätzlich den Hinweis „nicht eingetragen“; die Lage der Fälle trägt die Datei als Feld `programmordner_abgelehnt` (Liste von `{harness, ordner}`, optional). Ein Harness, das `lauf.json` nicht nennt, ist **kein Befund**, sondern ein Hinweis mit Grund: `pruef.hinweis_harness_nicht_gefunden` (nennt die abgesuchten Orte; ein anderer npm-Präfix wird nicht gesucht), `pruef.hinweis_harness_ausserhalb` (er liegt an einem gesuchten Ort, der echte Pfad aber nicht unter den erlaubten Wurzeln) oder `pruef.hinweis_harness_nicht_eingetragen` (er liegt an einem gesuchten Ort und fehlt in der Datei; `sudo dpkg-reconfigure werkbank`). Der Befehl sieht dafür nur nach, ob eine ausführbare Datei an den festen Orten liegt und wohin ihr echter Pfad zeigt; es läuft kein Programm und keine Shell des Nutzers.

**Messung Programmordner (21.11.2026, Wegwerf-VM Ubuntu 26.04.1 aus dem Cloud-Abbild, Kernel 7.0, Eingang auf 20 Mbit gedrosselt und belegt, Wirt gesperrt; Node 22.22.1 und npm 9.2.0 aus `apt`, pi 1.5.2 mit `npm install -g --prefix <heim>/.local`; `werkbank-probelauf`-Läufer nicht gestartet, die Sitzung wurde über die Brücke gestartet, ohne Eingabe, ohne Modell, ohne Token).** pi liegt dann als `<heim>/.local/bin/pi` (Verweis) auf `<heim>/.local/lib/node_modules/@earendil-works/pi-coding-agent/dist/bundle/cli.js`.

| Stand | Programmordner in `lauf.json` | Ergebnis |
|---|---|---|
| (a) alt (Stand vom 21.11.2026) | `<heim>/.local` | Sitzung endet sofort mit Code 5, im Bild nur `lauf.einschluss_fehlt: Einschluss nicht verfuegbar` und `lauf.einschluss_teil: 5 verboten`; der Fehler zeigt sich erst bei der Sitzung, die Einrichtung und `werkbank-pruefen` melden nichts zum Ordner |
| (b) neu | `<heim>/.local/lib/node_modules/@earendil-works/pi-coding-agent` | Sitzung läuft; das Eingabefeld (Muster `%/.*qwen3:8b` der Konfiguration) nach 0,82 s erkannt; Kopfzeile `v1.5.2`, Fußzeile `0.0%/128k (auto)`, Zustand `laeuft` nach 20 s und nach 60 s |
| engere Kandidaten (von Hand in `lauf.json`, danach zurückgestellt) | `…/pi-coding-agent/dist/bundle` und `…/pi-coding-agent/dist` | Sitzung läuft und erreicht das Eingabefeld (nach 1,42 s), aber pi zeigt `v0.0.0`: die `package.json` der Paketwurzel ist nicht sichtbar (pi liest Name und Version aus ihr). Die Paketwurzel ist darum der engste Ordner, der das Paket ganz lässt; gewählt ist sie, nicht ein Unterordner |
| (c) neu, Gegenprobe | `werkbank-pruefen --programmordner <heim> <ordner>` | Exit 1 und die feste Zeile für `<heim>/.local`, `<heim>`, `<heim>/.local/share/keyrings` und `<heim>/.config/x/node_modules/p`; Exit 0 ohne Ausgabe für `<heim>/.local/bin`, die Paketwurzel von pi und `/opt/pi`; Exit 64 für einen relativen Ordner |
| (c) neu, Einrichtung | `dpkg-reconfigure` mit einem Harness, dessen echter Pfad im Anmeldespeicher liegt (`<heim>/.local/bin/copilot` → `<heim>/.local/share/keyrings/copilot`) | `dpkg-reconfigure` endet mit Exit 19 und der Meldung `werkbank-einschluss: ein Programmordner der Harness beruehrt den Anmeldespeicher oder ein Geheimnis; …; nichts geaendert (Code 19)`, die Journalzeile `werkbank: Einschluss, Code 19`, `lauf.json` byte gleich wie vorher; nach dem Entfernen des Harness gelingt die Einrichtung wieder (Exit 0) |
| (c) neu, `werkbank-pruefen` | `lauf.json` von Hand mit `programmordner: ["<heim>/.local"]` | Exit 1, eigene Zeile `pruef.programmordner_verboten: …` und `pruef.rot` mit diesem Befund |
| Suche | ein Programm an einem gesuchten Ort mit echtem Pfad in `<heim>/projekt`; keines an einem gesuchten Ort | `pruef.hinweis_harness_ausserhalb: copilot liegt an einem gesuchten Ort, …`; `pruef.hinweis_harness_nicht_gefunden: copilot nicht gefunden in ~/.nvm/versions/node/v*/bin, …` |

**Geändert nach dieser Messung (Folgeschritt „weich auslassen“, Projektentscheid):** Die Zeile „(c) neu, Einrichtung“ gilt für den Stand vom 21.11.2026 (Exit 19). Im Stand des Folgeschritts endet `postinst` mit Exit 0, trägt das Harness nicht ein, schreibt die Journalzeile und die Zustandsdatei, und `werkbank-pruefen` zeigt die Zeile des Harness. Gemessen ist das bisher in `test_bau.py` und den Fällen; die Messung in der Wegwerf-VM (Neuinstallation und Update mit laufenden Diensten) steht aus.

Admin-Felder (gleiche VM): Mit `lauf.groesse` `[150, 45]` und `port` `8765` (mit `json.dumps(indent=1)` geschrieben) und von Hand geändertem `deflate` bleiben nach `dpkg -i` des neuen deb und `dpkg-reconfigure` beide Werte, `deflate` ist wieder `true`, die Dateien `root:root` 0644; die Brücke schreibt nach dem Start den Port `8765` in `port_datei`. Ungültige Werte (`[10, 40]`, `70000`) ergeben die Vorgabe und je eine der festen Journalzeilen. Gegenprobe: `dpkg -i` des deb mit dem `postinst` des Stands vom 21.11.2026 setzt beide Werte auf `[120, 40]` und `0` zurück. Doppelter Schlüssel `ca_zulassung`: `werkbank-pruefen` zeigt `pruef.hinweis_ca_doppelt`.

Fälle `laufkonfig-*` (Form `laufkonfig`, Referenz `laufkonfig`; neu am 21.11.: `prefix-local`, `prefix-npm-global`, `paket-mit-scope`, `node-unter-lokal-bin`, `ordner-genestet-bin` und die acht Fälle `verboten-*`, deren Feld `pruefer_verboten` die Antwort des Prüfmodus nennt (erwartet: das Harness fehlt in der Datei, Feld `abgelehnt_datei` mit dem Inhalt der Zustandsdatei und `journal` mit den festen Zeilen; vor dem Folgeschritt „weich auslassen“ war die Erwartung `postinst_code` 19 ohne Datei); der Rust-Test `tests/programmordner_faelle.rs` hält die echte Regel an diese Liste und prüft, dass jeder erwartete Programmordner sie besteht; geänderte Erwartung von `pi-nvm`, `beide-harness`, `ordner-genestet`: statt des Präfixes die Paketwurzel und der bin-Ordner von node): ohne Harness, pi unter nvm, Copilot unter `/usr/local`, beide, einzelnes Programm unter `/opt`, verschachtelte Ordner, anderer Nutzer, längster Nutzername mit größter uid, drei Fälle der Zulassung, kein Nutzer, Heimordner mit Leerzeichen, relativer Heimordner, Harnesspfad mit Anführungszeichen. Fälle `entfernen-lauf-json-bleibt`, `entfernen-etc-ordner-bleibt` und `entfernen-laufzeitordner-bleibt` belegen, dass `purge` nichts davon zurücklässt.

### Mindestfassung von Node (Nachtrag 10.12.2026; Entscheid des Orchestrators, 10.12.2026)

Das Paket liefert unter Linux keine Node (Z3); pi läuft auf der Node der Firma, copilot auf der Laufzeit seines Herstellers (Grenzen PG-2 und
PG-3 der Anleitung für die IT). Damit eine bekannte unsichere Node auffällt, nennt eine Datei des Pakets die Mindestfassung je Linie.

**Datei.** Quelle `rust/paket/ubuntu-26.04-x64/node-mindest.txt`, im Paket `/usr/share/werkbank/node-mindest.txt` (`root:root` 0644; Zeile
`daten usr/share/werkbank/node-mindest.txt datei:paket/ubuntu-26.04-x64/node-mindest.txt` der Positivliste). Die Werte stehen nur dort, nie
im Code; ein Update des Pakets hebt sie an, ohne dass ein Programm neu gebaut wird. Form, ASCII, Zeilenende LF:

- Eine Zeile `<linie> <mindestfassung>`, ein Leerzeichen dazwischen. `<linie>` ist die Hauptversion, `<mindestfassung>` ist
  `<linie>.<minor>.<patch>`. Jede Zahl ohne führende Null, höchstens vier Ziffern. Jede Linie höchstens einmal.
- Zeilen mit `#` vorn und Leerzeilen zählen nicht. Ein Kommentar hinter einem Wert ist ein Formfehler.
- Jede andere Zeile, ein CR, eine Linie, die nicht zur Hauptversion der Mindestfassung passt, oder eine doppelte Linie machen die
  **ganze Datei** ungültig; es gibt keine teilweise gelesene Liste. Eine Datei ohne Eintrag ist gültig, dann ist jede Linie unbekannt.
- Linien ohne Eintrag sind „unbekannt“: Das Paket rät keine Mindestfassung.

Stand 10.12.2026 (Quelle `https://nodejs.org/dist/index.json`, gelesen am 10.12.2026; die drei Fassungen mit `"security": true` und dem
Datum 2026-12-07):

| Linie | Mindestfassung |
|---|---|
| 22 | 22.24.0 |
| 24 | 24.24.0 |
| 26 | 26.15.0 |

**postinst (Schritt 2a, Ende; Block `# --- node-mindest begin/end`).** Nach `lauf.json` prüft `postinst` die bei der Suche gefundene Node von pi
(`LK_PI_NODE`, Abschnitt „lauf.json“). Es sperrt nie: Jeder Weg endet mit 0, jede Zeile geht ins Journal und auf Standardfehler.

| Lage | Zeile |
|---|---|
| kein pi gefunden | keine; die Datei wird nicht gelesen |
| Datei fehlt oder ist ungültig | `werkbank: Warnung: Mindestfassungen von Node nicht lesbar, Node von pi nicht geprueft` |
| Fassung nicht ermittelt | `werkbank: Fassung der Node von pi nicht ermittelt` (keine Warnung) |
| Linie ohne Eintrag | `werkbank: Node <a>.<b>.<c> von pi: Linie <a> unbekannt, keine Mindestfassung` |
| unter der Mindestfassung | `werkbank: Warnung: Node <a>.<b>.<c> von pi liegt unter der Mindestfassung <a>.<m>.<n> der Linie <a>; bitte Node aktualisieren` |
| gleich oder darüber | keine |

**`postinst` führt keine Node aus** (Entscheid des Orchestrators, 10.12.2026), weder als root noch als Nutzer über `setpriv`: Ein
Wartungsskript als root startete sonst ein Programm aus einem Ort, den der Nutzer schreiben kann; ein Fehler beim Abgeben der Rechte wäre
ein Rechteaufstieg, und die Prüfung ist nur eine Warnung. Die Fassung kommt aus Dateien, in dieser Reihenfolge; die erste, die eine Fassung
`<a>.<b>.<c>` (Zahlen wie oben) ergibt, gilt:

1. **Kopfdatei** `<prefix>/include/node/node_version.h`, `<prefix>` der Ordner über `bin` der Node. Gelesen nur, wenn ihr echter Pfad
   (`readlink -f`) genau dieser Pfad ist (kein Verweis auf keiner Stufe), sie eine echte Datei ist (keine FIFO), sie und jeder Ordner darüber
   bis `/` root gehören und für Gruppe und andere nicht schreibbar sind (`ls -ldn`) und sie höchstens 65536 Byte hat. Sonst könnte ein
   Prozess des Nutzers, etwa ein Agent während `apt upgrade`, die Datei zwischen Prüfung und Lesen gegen eine FIFO tauschen, und `postinst`
   hinge als root mit der Sperre von dpkg. Unter einem Prefix des Nutzers (nvm, mise) zählt darum nur der Versionsordner. Gelesen werden die Zeilen
   `#define NODE_MAJOR_VERSION`, `NODE_MINOR_VERSION`, `NODE_PATCH_VERSION` und `NODE_VERSION_IS_RELEASE`; nur mit `IS_RELEASE 1` zählt die
   Datei (eine Vorabfassung zählt nicht).
2. **Versionsordner** von nvm (`…/versions/node/v<a>.<b>.<c>/bin/node`) oder mise (`…/installs/node/<a>.<b>.<c>/bin/node`); `v27.0.0-rc.1`
   hat keine Form und zählt nicht.
3. **Paket**: nur für `/usr/bin/node` die Fassung des Pakets `nodejs` (`dpkg-query -W -f=${Version} nodejs`), ohne Epoche (`1:`) und ohne
   Zusatz ab dem ersten Zeichen, das weder Ziffer noch Punkt ist (`22.22.1+dfsg-1ubuntu2` ergibt `22.22.1`).

Ergibt keine Quelle eine Fassung, schreibt `postinst` die Zeile „nicht ermittelt“ ohne Warnung. Verglichen wird als Zahl (`26.9.0` liegt unter
`26.15.0`). Die zweite Prüfung macht der Start von pi, der ohnehin als Nutzer mit dieser Node läuft (OPEN 58, geschlossen; Absatz „Start von pi“).
alt: „Die verlässliche Prüfung soll der Start von pi machen, der ohnehin als Nutzer mit dieser Node läuft (OPEN 58).“ Die Node von copilot prüft
`postinst` nicht (PG-2; die Suche schreibt einem eigenständigen copilot sonst eine fremde Node zu).

**Start von pi (gebaut, OPEN 58 geschlossen am 15.12.2026; Empfänger `lauf`).** Der Start von pi liest dieselbe Datei in derselben Form und
schreibt höchstens eine Zeile auf stderr, nach der Zeile `lauf.harness`: `crates/lauf/src/ablauf.rs` (Aufruf von `node_mindest::hinweis`,
nur unter Linux) und `crates/lauf/src/node_mindest.rs` (nur für `pi`, nur wenn auf dem `PATH` des Harness eine Node liegt; Warnung, kein
Tor). Eine zweite Liste gibt es nicht. Gelesen am Code; dieser Zweig hat den Lauf nicht wiederholt. Die Fälle des Moduls stehen in dessen
Tests. alt: „**Start von pi (offen, OPEN 58, Empfänger `lauf`).** Vorgesehen: Der Start von pi liest dieselbe Datei in derselben Form und warnt im
Lauf-Log; die Stelle beschreibt der Vertrag des Laufs. Eine zweite Liste gibt es nicht. Heute liest der Start von pi die Datei nicht; es
warnt nur `postinst`.“

Fälle `nodemindest-*` (Form `nodemindest`, Referenz `referenz.node_mindest_zeilen` mit `referenz.node_fassung`; die erwarteten Zeilen
ausgeschrieben in `bau-faelle.py`): darunter, gleich, darüber, unbekannte Linie, Datei fehlt, leer, sieben kaputte Formen und eine kaputte
Datei bei guter Node, kein pi; zur Herkunft der Fassung Kopfdatei, Kopfdatei vor Ordner, Kopfdatei als Verweis (mit und ohne Ordner),
zu groß, Vorabfassung, nicht root gehörend (mit und ohne Ordner), für andere schreibbarer Ordner, für die Gruppe schreibbarer Prefix, FIFO,
mise, Ordner einer Vorabfassung, apt, apt mit Epoche, ohne Paket `nodejs`, `dpkg` nur für `/usr/bin/node`.
`test_bau.py`, Klasse `NodeMindest`, führt den Block von `postinst` in einem nachgebauten Baum gegen jeden Fall aus (Journal und
Standardfehler; `dpkg-query` als Stellvertreter, der seine Aufrufe zählt; die Node darin gäbe beim Start eine falsche Fassung aus und läuft
nie). Gegenproben machen je einen Fall rot: ein Vergleich als Text, eine Warnung statt der Zeile „unbekannt“, ein Abbruch bei kaputter
Datei, eine Kopfdatei über einen Verweis, ohne Größengrenze oder als Vorabfassung, der Ordner vor der Kopfdatei und `dpkg` für jede Node.
Ein Test hält fest, dass der Block weder `--version` noch `setpriv`, `timeout`, `exec` oder `exit` enthält.

### Zulassung der CA (Nachtrag 21.11.2026, Projektentscheid)

Nach der Installation steht in `/etc/werkbank/lauf.json` das Feld `ca_zulassung` auf `offen`. Dann endet der Modellweg der Cloud-Route mit `mw.ca_nicht_zugelassen` und die Cloud-Sitzung startet nicht. Das ist gewollt (fail closed). Das Eintragen von `zugelassen` ist **ein ausdrücklicher Schritt eines Admins mit root**: nie still, nie durch den Läufer, nie durch `postinst` aus eigenem Antrieb. Es gibt genau zwei Wege, die dieselbe Datei und dieselbe Protokollzeile erzeugen.

**(a) Die Frage bei `sudo dpkg-reconfigure werkbank` (debconf).** Die Dateien `DEBIAN/templates` und `DEBIAN/config` stellen die Frage `werkbank/ca_zulassung`, Art `select`, Werte `zugelassen`, `offen`, `abgelehnt`, Vorgabe `offen`, Priorität `low`: `dpkg-reconfigure` fragt (sein Standard ist `low`), eine Installation fragt nicht. Mit `DEBIAN_FRONTEND=noninteractive` wird nie gefragt: Der bisherige Wert bleibt, frisch ist er `offen`. Wortlaut der Frage (genau der Text der Datei `templates`, ASCII):

```
Zulassung der lokalen Zertifizierungsstelle fuer die Cloud-Route
 Mit "zugelassen" gibt der Administrator der Cloud-Route frei, je Sitzung ein
 eigenes Zertifikat zu erzeugen. Das Zertifikat gilt hoechstens 23 Stunden, nur
 fuer die Ziele der Zielliste der Sitzung, und sein Schluessel liegt ausserhalb
 des Einschlusses.

 Mit "offen" (Vorgabe) startet die Cloud-Route nicht, bis ein Administrator
 zulaesst. Mit "abgelehnt" ist die Cloud-Route ebenfalls gesperrt, als
 ausdrueckliche Entscheidung. Die lokale Route ist in beiden Faellen nicht
 betroffen.

 Ohne Rueckfrage geht dasselbe mit: sudo werkbank-ca-zulassung <Wert>
```

Für ein Skript ohne Dialog: `echo 'werkbank werkbank/ca_zulassung select zugelassen' | sudo debconf-set-selections`, dann `sudo dpkg-reconfigure -f noninteractive werkbank`.

**Leere Eingabe im Frontend `teletype`:** Eine leere Eingabe (nur Eingabetaste) setzt die Vorgabe der Vorlage, also `offen` (die sichere Richtung, Projektentscheid: so lassen), auch wenn vorher `zugelassen` galt. Wer `zugelassen` behalten will, tippt den Wert ein oder lässt die Frage mit `-f noninteractive` aus.

**`dpkg-reconfigure` lässt Kern und Brücke laufen.** Der Admin-Schritt hält keine Einheit an: `prerm` erkennt `dpkg-reconfigure` an `DEBCONF_RECONFIGURE=1` und tut nichts; `postinst` startet und stoppt keine Einheit. Das Gleiche gilt für `werkbank-ca-zulassung <Wert>` (schreibt nur die Datei).

**(b) Der Befehl ohne Rückfrage für die Einrichtung per Skript:** `sudo werkbank-ca-zulassung <zugelassen|offen|abgelehnt>` (Datei `/usr/bin/werkbank-ca-zulassung`, Shell-Skript, `root:root` 0755, Positivliste Art `programm`). Er ändert genau ein Feld der Datei `lauf.json`, schreibt sie atomar wie `postinst` (temporäre Datei im selben Ordner, `root:root` 0644, dann `rename`; die Datei ist nie halb geschrieben) und lässt jedes andere Byte unverändert. Gleicher Wert: nichts wird geschrieben, keine Protokollzeile, rc 0. Danach setzt er die Antwort von debconf auf denselben Wert und die Marke `seen` auf `false` (`debconf-communicate werkbank`), damit die nächste Frage den Wert als Vorgabe zeigt; scheitert nur dieser Abgleich, meldet er eine Warnung auf stderr und rc bleibt 0 (die Datei gilt). Feste Exitcodes, jeweils ohne Änderung der Datei bei einem Fehler:

| rc | Bedeutung |
|---|---|
| 0 | Wert gesetzt oder schon gesetzt |
| 64 | Aufruf falsch: kein oder mehr als ein Argument, oder ein Wert außer `zugelassen`, `offen`, `abgelehnt` (genau, klein) |
| 66 | `/etc/werkbank/lauf.json` fehlt, ist ein Verweis oder keine gewöhnliche Datei, oder hat nicht genau ein Feld `ca_zulassung` der Form `"ca_zulassung"` `:` `"<kleinbuchstaben>"` (JSON-Leerraum um den Doppelpunkt und Zeilenumbrüche sind erlaubt; ein zweiter Schlüssel `"ca_zulassung"` irgendwo in der Datei macht die Datei ungültig) |
| 74 | die Datei konnte nicht geschrieben werden (die temporäre Datei wird entfernt) |
| 77 | nicht root |

**(c) Die Protokollzeile.** Jede Änderung des Wertes (durch `postinst` oder durch den Befehl) schreibt genau eine Zeile ins Journal, mit demselben Mittel wie das bestehende Protokoll des Pakets (`logger -t werkbank-installation`; `journalctl -t werkbank-installation`):

`werkbank: ca_zulassung <neu> (vorher <alt>), Weg <debconf|befehl|paket>, uid <n>[, sudo_uid <n>], Zeit <JJJJ-MM-TTThh:mm:ssZ>`

`<alt>` ist `zugelassen`, `offen`, `abgelehnt`, `keiner` (die Datei gab es nicht) oder `ungueltig` (die Datei trug einen Wert außerhalb der drei; der rohe Wert erscheint nie). `Weg debconf` heißt: die wartende Antwort der Frage; `Weg befehl`: `werkbank-ca-zulassung`; `Weg paket`: die erste Anlage der Datei oder das Zurücksetzen eines ungültigen Wertes ohne Antwort (`offen`). `uid` ist die tatsächliche Kennung des ausführenden Prozesses (`id -u`), `sudo_uid` nur, wenn `SUDO_UID` eine Zahl ist. Die Zeile nennt keinen Pfad, keinen Namen und kein Geheimnis. Gleicher Wert: keine Zeile.

**(d) `werkbank-pruefen`.** Unter Ubuntu steht der Zustand als eigene Hinweiszeile (kein Befund, rc bleibt 0, kein Teil von `pruef.rot`): `offen` und `abgelehnt` heißen „Cloud-Route gesperrt“ und sind **kein Fehler der Installation**; `zugelassen` ist die grüne Zeile; ist die Datei da, aber nicht lesbar (Verweis, kein JSON, einer der drei Werte fehlt), steht `pruef.hinweis_ca_unbekannt` (die Cloud-Route gilt als gesperrt). Fehlt die Datei ganz, gibt es keine Zeile (das Paket hat sie nicht geschrieben, zum Beispiel ohne `sudo`-Nutzer). Die Sätze stehen in der Tabelle der Codes; die Zeile steht nach den Zeilen zu Ubuntus Profil und zum System-`bwrap` und vor `pruef.hinweis_sudo`. Die Lage eines Falls trägt das Feld `ca_zulassung` (`zugelassen`, `offen`, `abgelehnt`, `unbekannt`, `doppelt`); fehlt es, gibt es keine Zeile (alle früheren Fälle bleiben, wie sie sind). Fälle `pruefung-linux-ca-*`. **Doppelter Schlüssel (Nachtrag 21.11.2026):** Steht `"ca_zulassung"` mehr als einmal in der Datei (das Paket zählt den Text, auch als Wert eines anderen Feldes), gilt das wie im Paket als `offen`; `werkbank-pruefen` zeigt dafür die eigene Zeile `pruef.hinweis_ca_doppelt` (Hinweis, kein Befund) und nicht mehr `pruef.hinweis_ca_unbekannt`. Fall `pruefung-linux-ca-doppelter-schluessel`; Test `ein_doppelter_schluessel_ca_zulassung_gilt_wie_im_paket_als_offen_mit_eigener_zeile` (alt: `unbekannt`, die Zeile `pruef.hinweis_ca_unbekannt`; neu: `doppelt`, die Zeile `pruef.hinweis_ca_doppelt`).

**Welche Felder der Admin setzt, und was ein Update davon behält (Projektentscheid: ein Update überschreibt keine Einstellung des Admins).** Weg: `postinst` liest den vorhandenen Wert und schreibt ihn wieder; `lauf.json` ist **kein** `conffile`, weil sie je Nutzer von `postinst` erzeugt wird und nicht im Paket liegt (dpkg fragt nur bei Dateien, die das Paket liefert).

| Datei und Feld | Wer setzt es | Was `postinst` bei Installation, Update und `dpkg-reconfigure` tut |
|---|---|---|
| `/etc/werkbank/lauf.json`, Feld `ca_zulassung` | der Admin (Frage, Befehl oder von Hand) | liest den Wert **JSON-tolerant** (siehe unten) und schreibt ihn in die feste Form zurück; ein anderes Werkzeug, das die Datei neu schrieb, verliert den Wert nicht |
| `/var/lib/werkbank/<nutzer>/einstellungen.json` (darin die Gateway-Adresse) | der Betreiber | wird nur kopiert, wenn sie fehlt; nie überschrieben (Schritt 2) |
| `…/modellweg.schluessel`; `<heim>/.local/state/agent-workbench/halter/geheim/anmeldung.copilot` (Nachtrag Halter; alt: `…/copilot.schluessel`) | der Betreiber (`werkbank-anmelden`) | `postinst` legt sie nie an und fasst sie nie an |
| `/etc/werkbank/halter.json` (Nachtrag Halter) | **niemand** in Schritt I | wird bei jeder Installation neu aus `passwd` und der Vorlage geschrieben (Nachtrag Erststart: Vorlage ist das Erststart-Profil `erststart.json`, samt Schalter `erststart_antwortform`) |
| `/etc/werkbank/kern.json`, Feld `lauf.groesse` | der Admin (von Hand) | liest den Wert JSON-tolerant (`tr`, `grep`, `sed`, wie bei `ca_zulassung`), prüft ihn und schreibt ihn wieder; ungültig oder doppelt: die Vorgabe `[120, 40]` und die Journalzeile `werkbank: kern.json: groesse ungueltig, die Vorgabe gilt` |
| `/etc/werkbank/bruecke.json`, Feld `port` | der Admin (von Hand) | ebenso; ungültig oder doppelt: die Vorgabe `0` und die Journalzeile `werkbank: bruecke.json: port ungueltig, die Vorgabe gilt` |
| `lauf.json`, alle übrigen Felder; `kern.json` und `bruecke.json`, alle übrigen Felder | **niemand**: das Paket erzeugt sie bei jeder Installation neu aus `passwd`, der Suche und der festen Vorlage | keine Admin-Felder; eine Änderung von Hand geht bei einem Update verloren (entschieden: Änderungen gehören in den Befehl, die Frage oder `einstellungen.json`) |

**Admin-Felder von `kern.json` und `bruecke.json` (Nachtrag 1 Projektentscheid, 21.11.2026, Projektentscheid), je Feld mit Grund.**
- `kern.json`, `lauf.groesse` (`[<Spalten>, <Zeilen>]`): Die Größe des Terminals jeder Sitzung. Ein Admin kann sie sinnvoll ändern (große Bildschirme, kleine Fenster, Vorgabe `[120, 40]`); der Dienst prüft sie ohnehin (Spalten ab `SPALTEN_MIN`, höchstens 1000). Gültig im Paket: Spalten 20 bis 1000, Zeilen 5 bis 1000, ganze Zahlen ohne führende Null. Grund der engeren Grenze: ein Terminal unter 20 Spalten oder 5 Zeilen lässt keine Sitzung bis zum Eingabefeld laufen; der Dienst würde es annehmen, und die Sitzung bliebe ohne sichtbaren Grund leer.
- `bruecke.json`, `port` (0 bis 65535, ganze Zahl ohne führende Null): Der Port der Brücke auf `127.0.0.1`. `0` (Vorgabe) lässt das System wählen, die Brücke schreibt ihn in `port_datei`; ein Admin kann einen festen Port brauchen (Firewall, Weiterleitung des Browsers). Der Wert wird so gelesen, wie die Brücke ihn liest (`ganzzahl` 0 bis 65535).
- **Keine Admin-Felder**, mit Grund: `deflate` (beide Dateien müssen denselben Wert tragen, die Brücke sendet ihn als `X-Deflate`; ein einzelner Schalter in einer Datei trennt die beiden und bricht die Verbindung); `socket`, `dienst.socket`, `token_datei`, `port_datei` (aus der uid abgeleitet und mit `RuntimeDirectory` abgestimmt; ein anderer Pfad bricht den Start oder die Grenze von 100 Byte); `betrachter`, `anfang` (die Person kommt aus `SUDO_USER`); `lauf.programm`, `lauf.env` (fester Vertrag mit dem Läufer: die Umgebung ist genau `TERM`), `lauf.einstellungen`, `lauf.sitzungen`, `lauf.gespraeche`, `lauf.marker_datei`, `lauf.marker_ordner` (Ordner, die `postinst` anlegt und prüft; ein anderer Ort umginge die Prüfungen von Schritt 1a).
- **Lesen:** wie bei `ca_zulassung`: `tr` setzt Tabulator, CR und LF auf Leerzeichen; Leerzeichen um den Doppelpunkt und im Paar sind erlaubt; der Schlüssel (`"groesse"`, `"port"`) muss genau einmal in der Datei stehen und der Wert die gültige Form haben, sonst gilt die Vorgabe mit der festen Journalzeile (ohne Pfad und Inhalt). Fehlt der Schlüssel in der alten Datei (früherer Stand des Pakets) oder fehlt die Datei, gilt die Vorgabe ohne Zeile. Der alte Wert wird gelesen, **bevor** die Datei neu geschrieben wird; die Datei bleibt `root:root` 0644 und wird atomar ersetzt wie bisher. Referenz `referenz.dienst_admin`. Fälle `dienstkonfig-admin-*` (der erwartete Inhalt der Dateien und, wo es sie gibt, die Journalzeilen im Feld `journal`); Tests `DienstJson.test_every_case_with_an_old_file_gives_the_reference_and_the_journal_lines` und `…test_the_admin_fields_survive_an_update_and_a_new_file_has_the_defaults`.
- **Upgrade von einem Paket ohne den Fix:** Das Upgrade von einem deb ohne diesen Fix lässt Kern und Brücke einmal aus, denn das alte `prerm` schreibt keine Notiz in `/run/werkbank-paket-neustart`, und `postinst` startet nur, was die Notiz nennt. Das wird hingenommen (Projektentscheid, 21.11.2026): Die Organisation installiert frisch. Der Nutzer startet beide Einheiten einmal von Hand (`systemctl --user start werkbank-kern werkbank-bruecke`) oder meldet sich neu an.

**Lesen von `ca_zulassung` (JSON-tolerant, nur POSIX-Werkzeuge, keine neue Abhängigkeit):** `postinst`, `config` und `werkbank-ca-zulassung` lesen die Datei mit `tr`, `grep` und `sed`. Beliebiger Leerraum (Leerzeichen, Tabulator, CR, LF) um den Doppelpunkt und nach `{` oder `,` ist erlaubt. Es zählt genau ein Schlüssel `"ca_zulassung"` in der Datei und nur einer der Werte `zugelassen`, `offen`, `abgelehnt` ohne Leerzeichen im Wert. Ein zweiter Schlüssel, ein anderer Wert oder ein Wert mit Leerzeichen (`"zugelassen "`) ergibt wie bisher `offen` mit der Protokollzeile `(vorher ungueltig), Weg paket`. Der Befehl ändert nur den Wert und lässt jedes andere Byte der Datei, auch Leerraum und Zeilenenden, unverändert. Fälle: `laufkonfig-vorher-umgeschrieben-indent1`, `…-zeilen`, `…-doppelter-schluessel`, `…-leerzeichen-im-wert`; Tests `test_a_value_rewritten_by_another_tool_is_read_as_json`, `test_a_doubled_key_or_a_value_with_a_blank_gives_offen_and_one_line`, `test_step_2_never_overwrites_the_settings_file_of_the_operator` und, für den Befehl, `test_a_file_rewritten_by_another_tool_is_read_and_only_the_value_changes`.

**Antwort und Datei laufen nie auseinander.** Die Datei `lauf.json` ist die Wahrheit. Eine Antwort von debconf zählt nur, **solange ihre Marke `seen` wahr ist** (der Dialog von `dpkg-reconfigure` oder `debconf-set-selections` setzt sie). `postinst` verbraucht die Antwort: Er schreibt den Wert in die Datei, setzt die Antwort auf den geschriebenen Wert und `seen` auf `false`. Daraus folgt:

- Ein Upgrade, eine erneute Installation desselben Pakets und `dpkg-reconfigure` ohne Antwort ändern den Wert nie (es wartet keine Antwort, die Datei bleibt, wie sie ist; auch ein von Hand eingetragener Wert bleibt, wie bisher).
- Hat ein Admin den Befehl benutzt, zeigt die nächste Frage diesen Wert als Vorgabe: Der Befehl setzt die Antwort mit, und `config` setzt vor der Frage den Wert der Datei als Vorgabe, wenn keine Antwort wartet.
- Eine wartende Antwort mit einem Wert außerhalb der drei wird nie übernommen; die Datei gilt.
- Schreibt `postinst` keine Datei (kein `sudo`-Nutzer, unsaubere Ordnerform), wartet die Antwort weiter und es gibt keine Protokollzeile.
- `purge` entfernt die Antwort aus debconf (`db_purge`); eine neue Installation beginnt mit `offen`.

Fälle: `laufkonfig-antwort-*` (die wartende Antwort gilt vor der Datei, auch zum Zurücknehmen; ein ungültiger Wert wird ignoriert), die Fälle `pruefung-linux-ca-*` und die Tests des Baus (`rust/paket/test_bau.py`: `LaufJson`, `CaBefehl`, `CaFrage`).

**Gemessen (Wegwerf-VM aus dem Cloud-Abbild, Ubuntu 26.04.1, 21.11.2026; deb aus dem Stand vom 21.11.2026, gebaut mit `bauhost.sh` in der VM, `paket.sh: built in 194 s`).**

| Schritt | Ergebnis |
|---|---|
| frische Installation, `DEBIAN_FRONTEND=noninteractive`, ohne Antwort | rc 0; `lauf.json` 644 `root:root` mit `"ca_zulassung":"offen"`; debconf-Antwort `offen`, Marke `seen` false; eine Protokollzeile `offen (vorher keiner), Weg paket` |
| `werkbank-pruefen` (Schlüsseldateien mit Fantasiewerten, Kern und Brücke gestartet) | `pruef.hinweis_ca_offen` und `pruef.ok: Alle 8 Pruefungen bestanden.`, **rc 0** |
| `sudo werkbank-ca-zulassung zugelassen`, danach `offen` | rc 0 je Aufruf; Datei, debconf-Antwort und `werkbank-pruefen` (`pruef.hinweis_ca_zugelassen`, rc 0) folgen; je eine Zeile mit `Weg befehl` |
| derselbe Wert noch einmal; Wert `ja`; kein Argument; als Nutzer ohne root | rc 0 ohne neue Zeile; rc 64; rc 64; rc 77; die Datei bleibt, wie sie war |
| `debconf-set-selections` `zugelassen`, dann `dpkg-reconfigure -f noninteractive` | die Marke `seen` ist nach `debconf-set-selections` **true**; danach Datei `zugelassen`, Zeile `zugelassen (vorher offen), Weg debconf`, Marke false |
| `dpkg-reconfigure -f noninteractive` ohne neue Antwort (Wert offen, Wert zugelassen) | Datei und Antwort unverändert, keine neue Zeile |
| Befehl setzt `offen`, danach `dpkg-reconfigure -f noninteractive` | bleibt `offen` |
| wartende Antwort `zugelassen`, dann Befehl `abgelehnt`, dann `dpkg-reconfigure -f noninteractive` | bleibt `abgelehnt` (der Befehl setzt die Marke zurück) |
| derselbe deb noch einmal: `apt-get install --reinstall` und `dpkg -i` | Wert `zugelassen` bleibt, in debconf und Datei, keine neue Zeile |
| Datei von Hand auf `offen`, dann `dpkg-reconfigure -f noninteractive` | Wert der Datei bleibt, die debconf-Antwort folgt |
| Pseudoterminal (`script`), Frontend `teletype`, Installation mit `--reinstall` | die Frage erscheint **nicht** (0 Treffer) |
| Pseudoterminal, `dpkg-reconfigure` mit `teletype` und mit `readline`, Standardpriorität | die Frage erscheint (1 Treffer, der Fragetext wie in `templates`); Antwort `abgelehnt` oder `zugelassen` gilt: Datei, Zeile `Weg debconf` |
| Pseudoterminal, `teletype`, **leere Eingabe** bei Wert `zugelassen` | Der Wert wird `offen`: `config` setzt die Antwort vor der Frage auf `zugelassen` (gemessen im Entwicklerprotokoll von debconf), die Eingabe ohne Auswahl nimmt aber die Vorgabe der Vorlage (`offen`). Das ist die sichere Richtung; ausdrücklich gilt nur eine gewählte Antwort |
| `apt-get purge` | die Antwort ist aus debconf weg (`debconf-show` leer, 0 Treffer in `config.dat` und `templates.dat`), `/etc/werkbank` weg, `find` nach `*werkbank*` ohne die Systemprotokolle 0 |
| neue Installation nach `debconf-set-selections zugelassen` | Datei `zugelassen` in einem Zug, Zeile `zugelassen (vorher keiner), Weg debconf` |

**Kern und Brücke nach dem Admin-Schritt (Wegwerf-VM, 21.11.2026, deb aus dem Stand vom 21.11.2026 gebaut; „fix“ = derselbe deb mit `prerm` und `postinst` dieses Stands). Ursache: `dpkg-reconfigure` ruft `prerm upgrade <Version>` mit `DEBCONF_RECONFIGURE=1` und danach `postinst configure <Version>` auf (`/usr/sbin/dpkg-reconfigure`, Zeilen 109 bis 112); `prerm` hielt dabei Brücke und Kern an (Journal: `Stopping werkbank-bruecke`, dann `werkbank-kern`, 0,25 s nach dem Start des Befehls), und `postinst` startete nichts. Eine Neuinstallation (`prerm upgrade`) hielt sie aus demselben Grund an.** Vor jedem Schritt laufen beide Einheiten:

| Schritt | ohne Fix: Kern, Brücke | mit Fix: Kern, Brücke |
|---|---|---|
| `dpkg-reconfigure -f noninteractive` | inaktiv, inaktiv | aktiv, aktiv (gleiche PID, nie angehalten) |
| `werkbank-ca-zulassung zugelassen` | aktiv, aktiv | aktiv, aktiv (gleiche PID) |
| `debconf-set-selections`, dann `dpkg-reconfigure -f noninteractive` | inaktiv, inaktiv | aktiv, aktiv (gleiche PID) |
| `dpkg-reconfigure` mit `teletype` (Eingabe `abgelehnt`) | inaktiv, inaktiv | aktiv, aktiv (gleiche PID) |
| `apt-get install --reinstall` desselben deb | inaktiv, inaktiv | aktiv, aktiv (neue PID: angehalten und wieder gestartet) |
| `dpkg -i` desselben deb | inaktiv, inaktiv | aktiv, aktiv (neue PID) |
| Einheiten vor dem Schritt aus, dann `--reinstall` und `dpkg-reconfigure` | aus, aus | aus, aus (nichts wird gestartet) |
| nur der Kern lief, dann `--reinstall` | inaktiv, inaktiv | aktiv, inaktiv |

Die Aktualisierung von einem deb ohne diesen Fix auf einen mit ihm lässt die Einheiten einmal aus (das alte `prerm` schreibt keine Notiz; hergeleitet, nicht gemessen).

Nicht gemessen: das Frontend `dialog` (die VM hat kein Terminal mit `dialog`-Sitzung; `teletype` und `readline` laufen im Pseudoterminal). Nach `dpkg-reconfigure` waren Kern und Brücke in der Messung nicht mehr aktiv (Ursache nicht untersucht); das ist unabhängig von der CA-Zeile, die nie als Befund zählt.

### Entfernen: nach `purge` ist nichts mehr da

Ein sichtbarer Fall belegt „nach purge nichts mehr da“. Form `entfernen`: `vorher` ist die Liste der Einträge des Systems vor der Installation, `nachher` die nach `apt purge`. Ein Eintrag hat die Form `datei:<pfad>`, `ordner:<pfad>` (absolute Pfade), `konto:<name>`, `gruppe:<name>`, `profil:<name>`, `einheit:<name>` oder `prozess:<name>`. Die Prüfung meldet genau einen Code:

| Stufe | Code | Verletzung | Grund (fest) |
|---|---|---|---|
| 1 | `paket.entfernen_form` | ein Eintrag hat keine bekannte Art oder keinen absoluten Pfad | `Eintrag hat falsche Form` |
| 2 | `paket.entfernen_rueckstand` | ein Eintrag steht nach `purge` da, stand nicht vorher da und ist keine ausdrückliche Ausnahme | `Rueckstand nach purge` |
| 3 | `paket.entfernen_verloren` | ein Eintrag stand vorher da und fehlt nach `purge` (das Paket hat Fremdes entfernt) | `Fremdes nach purge verloren` |

**Die Ausnahmen sind fest und werden ausdrücklich genannt**; jeder andere Eintrag ist ein Rückstand:

1. die Ergebnisdatei am Ort von `--ergebnis` (genau dieser Pfad, keine zweite Datei);
2. der Ordner `~/.copilot` des Nutzers, der `sudo` aufrief, und alles darunter (die Anmeldung der Copilot CLI; sie gehört nicht zum Paket; Annahme 12). Das Heim ist `<heimwurzel>/<nutzer>`; die Fälle tragen die Heimwurzel im Feld `heimwurzel` (Beispiel `/srv/beispiel/heim`, nicht `/home`, damit die Beispiele nicht in das Leckmuster der Pfade fallen; die Logik der Ausnahme ist dieselbe);
3. die Systemprotokolle: `/var/log/dpkg.log`, alles unter `/var/log/apt/`, `/var/log/journal/`, `/var/cache/apt/` und `/var/lib/apt/`.

**Ablage des Halters (Nachtrag Halter):** Sie ist **keine** Ausnahme. Nach `purge` steht weder `anmeldung.copilot` noch eine der Ebenen `geheim`, `halter` oder `agent-workbench` da, es sei denn, eine Ebene stand vorher da oder enthält Fremdes (dann bleibt sie, und das Fremde darin bleibt unverändert). `.local/state` und `.local` gehören dem Paket nur, wenn `postinst` sie angelegt und markiert hat; dann entfernt `purge` sie, wenn sie leer sind (Abschnitt „Skripte des Pakets“, „Heimordner“; alt: „gehören nie dem Paket“). Fälle `entfernen-ablage-*`, `entfernen-halter-*`, `remove-ablage-*`. **Kette und Modellliste des Halters (Entscheid des Orchestrators, 28.11.2026):** `postrm purge` räumt als die Person auch `halter/protokoll/` (die Kette) und `halter/modellwahl/` (die Modellliste, Halter-Vertrag Abschnitt 4, „Modellliste ablegen“), je nur, wenn der Ordner ein Ordner der Person und kein Verweis ist; ein Verweis bleibt, sein Ziel wird nie berührt. Danach gehen beide Ordner mit `rmdir`, nur leer. Grund: Ohne diesen Schritt bliebe `halter/` nach `purge` stehen. Das Paket legt `modellwahl/` nie an; der Halter legt es beim ersten Schreiben an. Test im Bau: `paket/test_bau.py`, `Rollengruppe.test_purge_clears_the_model_list_folder_of_the_holder` (mit Gegenprobe Verweis).

Die Fälle `entfernen-*` belegen: nach `purge` fehlt nichts Fremdes, bleibt nichts außer den drei Ausnahmen, und jede Art von Rückstand (Datei, Ordner, Programm, Profil, Einheit, Prozess, Konto, Gruppe) macht den Fall rot. **Eine Regel gilt für Profile unabhängig vom Zustand vorher:** Ein Profil mit dem Label `werkbank-*` oder einem Pfad unter `/usr/lib/werkbank/` steht nach `purge` nie mehr da, auch wenn es schon vor dieser Installation da war (Rest einer älteren). Das eigene Profil von Ubuntu für das System-`bwrap` bleibt und ist kein Rückstand. **`apt remove` (Form `remove`).** Der Fall nennt `nach_installation` und `nach_remove` (Listen der Einträge), die Ausgabe des Entfernens (`meldung`), das Journal und die Marke des Test-Schlüssels. Die Prüfung meldet genau einen Code:

| Stufe | Code | Verletzung | Grund (fest) |
|---|---|---|---|
| 1 | `paket.remove_schluessel_verloren` | die Schlüsseldatei war nach der Installation da und fehlt nach `remove` (das tut nur `purge`) | `remove hat die Schluesseldatei geloescht` |
| 2 | `paket.remove_hinweis_fehlt` | die Schlüsseldatei liegt nach `remove` da, aber die Ausgabe enthält den Satz `pruef.schluessel_rest` nicht | `Hinweis auf die Schluesseldatei fehlt` |
| 3 | `paket.remove_hinweis_inhalt` | die Marke des Schlüssels steht in der Ausgabe oder im Journal | `Schluessel im Hinweis` |

**Anmeldung in der Ablage (Nachtrag Halter):** Nennt ein Fall `heimwurzel`, gilt dasselbe für `<heimwurzel>/<nutzer>/.local/state/agent-workbench/halter/geheim/anmeldung.copilot`: fehlt sie nach `remove`, obwohl sie nach der Installation da war, gilt Stufe 1; liegt sie da und die Ausgabe enthält `pruef.copilot_rest` nicht, gilt Stufe 2. Ohne `heimwurzel` prüft ein Fall nur die Schlüsseldatei (alle früheren Fälle bleiben).

Die Außentests AL-5 und AL-6 erzeugen die Listen auf einer echten VM (Dateiliste vorher und nachher, `getent`, `apparmor_status`, `systemctl`, `ps`).

### Steuerdatei (`DEBIAN/control`)

Pflichtfelder: `Package`, `Version`, `Architecture`, `Depends`, `Description`. `Package` ist `werkbank`, `Architecture` ist `amd64`, `Version` gleicht der Version des Manifests; beim Gerüstbau (`--geruest`) lautet sie `<Version des Manifests>~geruest` (Fälle `steuerdatei-*geruest*`). `Depends` nennt mindestens `python3`, `bubblewrap`, `apparmor`, `ca-certificates`, `systemd` und `libssl3t64` (mit oder ohne Versionsangabe, auch mit Alternative) und dazu die Bibliotheken aus `dpkg-shlibdeps`. `libssl3t64` ist gemessen: In der Ubuntu-26.04.1-VM bindet `werkbank-modellweg` die Bibliotheken `libssl.so.3` und `libcrypto.so.3`, und `dpkg -S` nennt beide im Paket `libssl3t64` (Ergebnis). `dpkg-shlibdeps` trägt es selbst ein; die feste Liste macht es zur Pflicht, damit ein Bau ohne diese Zeile nie entsteht. Der Name ist genau: `libssl3` ist eine andere Zeile. Dazu trägt der Bau `debconf` ein (das Paket stellt eine Frage, und `postinst`, `config` und `postrm` laden den `confmodule`); die Referenz verlangt es nicht, der Test des Baus (`test_bau.py`) prüft es. Jede Abhängigkeit steht in Ubuntu `main`. Seit dem Zug zu OPEN 30 i (Entscheid des Orchestrators, 04.12.2026) schreibt der Bau in jedem Schritt `Pre-Depends: adduser` vor `Depends`: `preinst` ruft `adduser` vor dem Entpacken, in jedem Schritt für das Konto `werkbank-vorgabe` (Teil A3) und in Schritt II für `wb-halter` und die Rollengruppen (Teil A2, OPEN 30 d). Die Referenz verlangt das Feld nicht; `test_bau.py` prüft es (`test_adduser_is_a_pre_dependency`).

**Abhängigkeit `git` (Nachtrag 16.12.2026, Entscheid des Orchestrators).** Der Bau trägt `git (>= 1:2.45)` in `Depends` ein (`bau.py`,
`GIT_ABHAENGIGKEIT`). Grund: „Lauf starten“ und der Hook rufen `/usr/bin/git`; ohne git endet jeder Start in einem Repo mit 69
`lauf.git_fassung`. Das Paket `git` von Debian und Ubuntu trägt die Epoche 1. Die Regel „nicht 2.54“ kann `Depends` nicht ausdrücken; sie
bleibt in `lauf`. Steht git nicht genau einmal in genau dieser Form in `Depends`, endet der Bau mit `paket.steuer_abhaengigkeit`
(`bau.py`, `git_abhaengigkeit_da`). Die Referenz verlangt git noch nicht; `test_bau.py` prüft es (Klasse `Ausfuhrtor`).

| Stufe | Code | Verletzung | Grund (fest) |
|---|---|---|---|
| 1 | `paket.steuer_form` | Zeichen außerhalb ASCII oder Steuerzeichen, letzte Zeile ohne LF, Feld ohne Doppelpunkt, doppeltes Feld, Fortsetzungszeile ohne Feld | `Steuerdatei hat falsche Form` |
| 2 | `paket.steuer_feld_fehlt` | ein Pflichtfeld fehlt oder ist leer | `Pflichtfeld der Steuerdatei fehlt` |
| 3 | `paket.steuer_wert` | `Package` nicht `werkbank`, `Architecture` nicht `amd64`, `Version` ungleich der Manifest-Version (beim Gerüstbau: ungleich `<Manifest-Version>~geruest`; ein Auslieferungsbau trägt nie `~geruest`) | `Wert der Steuerdatei falsch` |
| 4 | `paket.steuer_abhaengigkeit` | eine der sechs festen Abhängigkeiten fehlt | `Abhaengigkeit fehlt` |

### Zusagen und Außentests des deb

| Nr | Zusage | Prüfung |
|---|---|---|
| ZL1 | Das Paket enthält die Attrappe nicht und kein Testwerkzeug; die einzige Python-Datei ist der Läufer. | Fälle `manifest-merkmal-verboten-linux`, `liste-*linux*`; AL-8 |
| ZL2 | Der Schlüssel steht nicht im Paket, in keiner Ausgabe, keinem Protokoll, keiner Befehlszeile und keiner Ergebnisdatei; die Datei hat Modus 0600 und gehört dem Nutzer. | Fälle `einrichten-*`, `pruefung-linux-schluessel-*`; AL-4 |
| ZL3 | Das Profil gilt nur für den festen Einschluss: Mit ihm gelingt der Probelauf unter aktiver Sperre, ohne es scheitert er. | AL-3 |
| ZL8 | **Unser Paket öffnet das System-`bwrap` nicht:** Kein Profil des Pakets hängt an `/usr/bin/bwrap`; ob ein Nutzer ohne Vorrechte `/usr/bin/bwrap --unshare-user` selbst nutzen kann, hängt von Ubuntus eigenem Profil ab (mitgeliefert: ja; entfernt: nein; gemessen, siehe Hinweis im Prüfbefehl). Nach `apt purge` ist kein Label `werkbank-*` mehr geladen. | Fälle `profil-*`, `pruefung-linux-apparmor-system-bwrap-frei`, `entfernen-profil-*`; AL-3 |
| ZL4 | Der System-Truststore gilt: ein Wurzelzertifikat, das die IT einträgt, wirkt; eines, das sie nicht einträgt, wirkt nicht; das Paket bringt kein Bündel mit. | Fälle `stueckliste-verboten-*`, `steuerdatei-abhaengigkeit-ca-certificates`; AL-7 |
| ZL5 | Die Installation braucht kein Netz und keine Eingabe. | AL-1 |
| ZL6 | Eine veränderte `.deb`-Datei erkennt der Prüfsummenvergleich. Ob `apt` und `dpkg` sie allein erkennen, ist gemessen, nicht vorausgesetzt. | AL-2 |
| ZL7 | Nach `apt purge` bleibt nichts außer den drei genannten Ausnahmen. | Fälle `entfernen-*`; AL-5, AL-6 |

| Nr | Ausgangslage | Handlung | Erwartet | Gemessen |
|---|---|---|---|---|
| AL-1 | frische VM Ubuntu 26.04.1 amd64 (auf der Linux-Messmaschine), kein Netz, die sechs Pakete installiert | die vier Zeilen der Anleitung bis einschließlich Schritt 3 mit Attrappen für Copilot CLI und Gateway | Rückgabe der Installation 0, Eingaben außer Adresse und Schlüssel 0; **Installation und Entfernen zusammen höchstens 15 Minuten** | Rückgaben, Dauer in Sekunden, Mitschnitt: Verbindungen beim Installieren 0 |
| AL-2 | echtes deb und ein Zweitpaket mit einem geänderten Byte | Prüfsummenvergleich je Paket; danach `apt install ./` und `dpkg -i` mit dem Zweitpaket | der Vergleich lehnt das Zweitpaket ab; was `apt` und `dpkg` allein tun, wird festgehalten | Rückgaben, Ausgaben |
| AL-3 | VM mit aktiver Sperre | Installation; Probelauf des Einschlusses als normaler Nutzer; `/usr/bin/bwrap --unshare-user true` als normaler Nutzer außerhalb des Läufers; Gegenprobe: Profil entladen und wiederholen | Profil geladen, Probelauf grün; ohne Profil rot mit der Sperrmeldung; **das System-`bwrap` ohne den Läufer scheitert weiter (gesperrt), mit dem Profil geladen** | `apparmor_status`, Rückgaben beider Aufrufe |
| AL-4 | installiertes Paket, Schlüssel mit der Marke eingegeben | Schlüssel in Ausgaben, Journal, `ps`, `/proc/<pid>/cmdline`, Umgebung, Protokoll und Ergebnisdatei suchen; im Einschluss `/var/lib/werkbank` suchen | Treffer außerhalb der Datei 0; Pfad im Einschluss nicht sichtbar; Datei 0600 | Trefferzahl, Modus, Eigentümer |
| AL-5 | VM mit Basiszustand | Listen vorher/nachher erzeugen (Dateien unter `/usr`, `/etc`, `/var`, `/home`; Konten; Gruppen; Profile; Einheiten; Prozesse), installieren, Läufer starten, `apt purge`; Listen vergleichen | Rückstände 0 außer den drei Ausnahmen; Verluste 0 | Zähler der Rückstände und Verluste, Liste der Ausnahmen |
| AL-6 | wie AL-5, aber `apt remove` statt `purge` | Listen vergleichen | `/var/lib/werkbank` bleibt (Beleg, warum `purge` verlangt wird) | Zähler |
| AL-7 | VM mit einem lokalen TLS-Server, dessen Wurzel nicht im System steht | Modellweg gegen den Server; danach die Wurzel in den System-Truststore einlesen (`update-ca-certificates`); danach wieder entfernen | abgelehnt; angenommen; abgelehnt | Rückgaben je Schritt |
| AL-8 | gebautes deb (jeder Linux-Host) | `dpkg-deb -c` und `-x`; Dateimenge mit Manifest und Positivliste vergleichen; die Attrappe suchen | Dateimenge deb = Manifest = Positivliste (außer `usr/share/werkbank/manifest.json`); keine Attrappe | Zähler abweichender Dateien: 0 |
| AL-9 | installiertes Paket | je Code der Linux-Tabelle den Zustand erzeugen (Einheit anhalten, Profil entladen, Datei ändern, Modus ändern, Nutzerordner löschen), `werkbank-pruefen` ausführen | Zeilen und rc wie in den Fällen `pruefung-linux-*` | Zeilen und rc je Zustand; Abweichungen 0 |
| AL-10 | VM mit zwei weiteren Konten, ohne Stelle | `werkbank-pruefen` (A108); Gegenproben: ein Konto; ein echter Fehler | rc 20 mit der Stellenzeile als letzter Zeile; rc 0; rc 1 | Rückgaben, letzte Zeile |
| AL-11 | VM mit aktiver Sperre, Paket installiert, ein **fremder Nutzer** ohne Vorrechte | der fremde Nutzer ruft `/usr/lib/werkbank/werkbank-einschluss` auf: mit `selbsttest`, mit einem fremden Argument (`roh`, `--help`, ein bwrap-Schalter), ohne Argument; Gegenprobe: ein Profil mit `unconfined` unter `werkbank-*` laden, Prüfbefehl; danach entladen | Der Starter führt nur den festen Einschluss aus; **jedes fremde Argument endet mit rc 2** und ohne Namensraum; der Prüfbefehl ist mit dem `unconfined`-Profil rot (`pruef.apparmor_unconfined`) und danach grün | Rückgaben je Aufruf, Zeilen des Prüfbefehls |

| AL-12 | VM mit aktiver Sperre, Paket installiert, **S1**: Ubuntus Profil `bwrap-userns-restrict` geladen (Auslieferung) | `werkbank-pruefen`; als Nutzer ohne Vorrechte `werkbank-einschluss selbsttest` und `/usr/bin/bwrap --unshare-user true`; `apparmor_status` | Der Einschluss läuft (`selbsttest` rc 0); der Prüfbefehl zeigt **zwei Hinweiszeilen**, erst `pruef.hinweis_ubuntu_profil_geladen`, dann `pruef.hinweis_system_bwrap_ubuntu`, und keine Zeile `pruef.apparmor_`; das System-`bwrap` ist frei (rc 0, Hinweis); `werkbank-einschluss`, `-bwrap` und `-kind` stehen in `apparmor_status` | Zeilen und rc des Prüfbefehls, Label des Kindes, Rückgaben beider Aufrufe |
| AL-13 | wie AL-12, aber **S0**: Ubuntus Profil entladen (`apparmor_parser -R /etc/apparmor.d/bwrap-userns-restrict`) | dieselben Aufrufe; danach das Profil wieder laden (`-r -W`) | Der Einschluss läuft **nur mit unserem Profil** (`selbsttest` rc 0); der Prüfbefehl zeigt **eine** Hinweiszeile, `pruef.hinweis_ubuntu_profil_entladen`, keine Zeile `pruef.hinweis_system_bwrap_ubuntu`; das System-`bwrap` scheitert (`uid map: Permission denied`, rc 1); nach dem Wiederladen wie AL-12 | Zeilen und rc, Rückgaben, Label des Kindes |
| AL-16 | VM mit Paket (Nachtrag Rolle aus der Gruppe), ein Nutzer | `getent group wb-bruecke`; `stat -c '%U:%G %a' /usr/lib/werkbank/werkbank-modellweg`; `dpkg-statoverride --list`; `apt install --reinstall`; dann `adduser <nutzer> wb-bruecke` und `werkbank-pruefen`, danach `deluser <nutzer> wb-bruecke`; `apt purge` | Gruppe mit gid 100 bis 999 ohne Mitglied; `root:wb-bruecke 2755`; ein Eintrag; nach dem Update unverändert; mit Mitglied `pruef.rollengruppe_mitglied` und rc 1, `wb-halter.service` mit Exit 78; nach `purge` weder Gruppe noch Eintrag | Ausgaben, Zeilen, Exitcode |
| AL-17 | VM mit Paket, Nutzer angemeldet (Nachtrag Rolle aus der Gruppe) | eine Sitzung der Cloud-Route; `/proc/<pid>/status` des Modellwegs (Zeile `Gid:`) als root; Gegenprobe: eine Kopie des Modellwegs ohne setgid unter dem Heim stellt `schluessel.vorhanden` an den Halter | effektive gid `wb-bruecke`, reale gid der Person; der Modellweg bekommt die Rolle (kein `halter.peer` im Journal des Halters); die Kopie bekommt `halter.peer` | gid-Felder, Antworten |
| AL-14 | VM mit Paket, ein Nutzer angemeldet (Nachtrag Halter) | `systemctl --user start wb-halter`; `werkbank-anmelden copilot --uebernehmen` mit einer Marke statt Token; `werkbank-pruefen`; dann `apt remove`, danach `apt purge`; Listen der Ablage je Schritt | Einheit aktiv, Socket 0600 im Ordner 0700, `/proc/<pid>` des Halters gehört root (Schritt 0); `pruef.ok`; nach `remove` liegt die Ablage und `pruef.copilot_rest` steht in der Ausgabe; nach `purge` fehlen `anmeldung.copilot` und die drei Ebenen, Fremdes unter `.local/state` bleibt | Zähler, Modi, Zeilen |

Die VM, die Buchung und die Maschine legt das Projekt fest; gemessen wird mit dem Bau. Der Vertrag startet keine VM.

## Teil A2: Linux-Paket, Schritt II: Halter unter dem Systemnutzer `wb-halter` (Fassung 2, Entwurf)

Dieser Teil ist eine eigene Fassung neben Teil A. **Teil A bleibt für Schritt I gültig und unverändert prüfbar:** Jeder Fall ohne das Feld `schritt` prüft nach Teil A, und keine Erwartung eines bestehenden Falls ändert sich. Ein Fall mit `"schritt": 2` prüft nach diesem Teil. Das deb trägt genau eine Fassung; welche, entscheidet der Bau (Folgezug Code, OPEN 30).

**Entscheid des Betreibers (23.11.2026, aus der Fragerunde):** Entscheidung 4 aus Teil A („kein Konto, keine Gruppe“) ist für den Systemnutzer `wb-halter` und drei Rollengruppen **aufgehoben**, angelegt mit `adduser --system`. `purge` löscht Konto und Gruppen nach Weg a: erst wenn `find -uid` und `find -gid` nichts mehr finden und kein Prozess des Nutzers läuft. Offen bleibt die Brücke (O1 oder O5), erst nach den Messungen L-1 bis L-3. Grund für den Systemnutzer: Ohne eigene uid trennt nichts die Ablage von einem Prozess der Person außerhalb des Einschlusses (Halter-Vertrag OPEN 18).

**Was gemessen ist:** nichts aus diesem Teil. Jede Aussage über Kernel, `dpkg`, `adduser` und systemd ist hergeleitet. Wo eine Regel an einer Messung hängt, steht sie als Annahme mit dem Namen der Messung (Liste am Ende). Die Messungen L-1 bis L-7 stammen aus dem Plan zum Systemnutzer des Halters (Abschnitt 6).

### Entscheidungen in Schritt II

1. **Ein Systemkonto und vier Systemgruppen.** Konto `wb-halter` mit eigener Hauptgruppe `wb-halter`, Heim `/nonexistent`, Shell `/usr/sbin/nologin`, uid im Bereich der Systemkonten. Dazu die drei Rollengruppen `wb-hub`, `wb-bruecke` und `wb-oberflaeche`. Die Hauptgruppe `wb-halter` ist keine Rollengruppe; sie entsteht durch `adduser --system --group` und gehört dem Konto (OPEN 30 c).
2. **Kein Konto ist Mitglied einer Rollengruppe**, weder die Person noch `wb-halter`. Eine Rolle bekommt ein Prozess nur durch den Start eines setgid-Rollenprogramms (Option O1 des Plans). Wäre die Person Mitglied, hätte jeder ihrer Prozesse die Rolle.
3. **Der Halter läuft als System-Einheit** `wb-halter.service` unter `User=wb-halter`. Die Benutzereinheit gleichen Namens aus Teil A entfällt.
4. **Die Ablage liegt unter `/var/lib/wb-halter/geheim/`** und gehört `wb-halter`. Die Ablage im Heim der Person aus Teil A zieht beim Update um und ist danach leer.
5. **Entfernen:** `remove` lässt Ablage, Konto und Gruppen liegen. `purge` löscht alles nach Weg a; mit Rest bleiben Konto und Gruppen, und das Journal nennt den Code 23.
6. Teil A, Entscheidungen 1 bis 3 und 5 bis 10, gilt weiter, soweit dieser Teil nichts anderes sagt. Die Dienste `werkbank-kern.service` und `werkbank-bruecke.service` bleiben Benutzereinheiten; Entscheidung 4 gilt für sie unverändert.

### Konto und Gruppen (`preinst`)

`preinst` (`install` und `upgrade`) legt Konto und Gruppen an, **bevor** `dpkg` die Dateien entpackt. Grund: Das Rollenprogramm mit setgid trägt eine Rollengruppe, die beim Entpacken bestehen muss (Annahme A2-1). Die Schritte:

1. Bestehen `wb-halter` oder eine der vier Gruppen schon, prüft `preinst` ihre Form: Konto mit uid von 100 bis 999, Hauptgruppe `wb-halter`, Heim `/nonexistent`, Shell `/usr/sbin/nologin`; Gruppe mit gid von 100 bis 999 und ohne Mitglieder. Weicht eine ab, endet `preinst` mit dem **festen Code 24** und ändert nichts (fail closed). Ein fremdes Konto oder eine fremde Gruppe dieses Namens wird nie übernommen. `dpkg` entpackt dann nichts.
2. Fehlendes legt `preinst` an: `adduser --system --group --no-create-home --home /nonexistent --shell /usr/sbin/nologin wb-halter`, danach `addgroup --system wb-hub`, `addgroup --system wb-bruecke`, `addgroup --system wb-oberflaeche`. Bestehendes in richtiger Form bleibt unverändert.
3. Kein anderes Konto und keine andere Gruppe ändert sich.

Der Bereich 100 bis 999 ist die Vorgabe von `adduser` (`FIRST_SYSTEM_UID`, `LAST_SYSTEM_UID`; hergeleitet, Außentest AL-15). Code 24 ist der einzige Abbruch dieses Teils; er fällt vor das Entpacken, darum widerspricht er Entscheidung 7 aus Teil A nicht. `preinst` braucht `adduser` vor dem Entpacken; die Steuerdatei bekommt dafür `Pre-Depends: adduser` (hergeleitet nach Debian Policy 7.2; die Prüfung der Steuerdatei ändert sich dadurch nicht, OPEN 30 d).

Form `systemnutzer`: `vorher` und `nachher` mit `konten` (je `name`, `uid`, `gruppe`, `heim`, `shell`) und `gruppen` (je `name`, `gid`, `mitglieder`), dazu `preinst_rc`. Die Prüfung meldet genau einen Code:

| Stufe | Code | Verletzung | Grund (fest) |
|---|---|---|---|
| 1 | `paket.systemnutzer_form` | ein Stand hat nicht die Form (Feld fehlt, Name doppelt, uid keine ganze Zahl) | `Stand der Konten hat falsche Form` |
| 2 | `paket.konto_fremd` | ein fremdes Konto oder eine fremde Gruppe eines der fünf Namen stand vorher da (auch: ein Konto mit einer der vier Gruppen als Hauptgruppe, außer `wb-halter` mit `wb-halter`, oder das Konto `wb-halter` ohne die Gruppe `wb-halter`), und `preinst` endete nicht mit 24 oder hat etwas geändert | `Fremdes Konto uebernommen` |
| 3 | `paket.konto_fehlt` | `preinst` endete nicht mit 0, oder nach `preinst` fehlt das Konto oder eine der vier Gruppen | `Konto oder Gruppe fehlt` |
| 4 | `paket.konto_form` | das Konto oder eine der vier Gruppen hat nach `preinst` nicht die Form aus Schritt 1 | `Konto hat falsche Form` |
| 5 | `paket.rollengruppe_mitglied` | eine der vier Gruppen hat ein Mitglied oder ist die Hauptgruppe eines Kontos (außer `wb-halter` mit `wb-halter`) | `Rollengruppe hat ein Mitglied` |
| 6 | `paket.konto_verloren` | ein anderes Konto oder eine andere Gruppe hat sich geändert oder fehlt | `Fremdes Konto veraendert` |

Fälle: `systemnutzer-*`.

alt (Stufe 2): „ein fremdes Konto oder eine fremde Gruppe eines der fünf Namen stand vorher da, und `preinst` endete nicht mit 24 oder hat etwas geändert“. alt (Stufe 5): „eine der vier Gruppen hat ein Mitglied“. Grund der Ergänzung (hergeleitet aus Entscheidung 2 und Teil A, Schritt 1b): Ein Konto mit einer Rollengruppe als Hauptgruppe hält sie in jedem Prozess wie ein Mitglied, und Schritt 1b in Teil A lehnt eine solche Gruppe `wb-bruecke` schon ab. Kein bestehender Fall ändert sich.

**Gebaut (Zug zu OPEN 30 i; Entscheid des Orchestrators, 04.12.2026).** `preinst` trägt den Block `systemnutzer` (`rust/paket/ubuntu-26.04-x64/preinst`). Er läuft nur in Schritt II: Das Skript trägt genau eine Zeile `SCHRITT=1`, und `bau.py stufen --schritt 2` schreibt in die gestufte Kopie `SCHRITT=2` (ebenso in `postinst`). Fehlt die Zeile oder steht sie zweimal, endet der Bau mit Exit 70. In Schritt I legt `preinst` weiter nichts aus Teil A2 an. Der Block läuft nach dem Konto `werkbank-vorgabe` (Teil A3) und in dieser Reihenfolge:

1. Er prüft alle fünf Namen, bevor er etwas ändert. In Form ist das Konto mit genau einem Eintrag in `/etc/passwd`, uid von 100 bis 999 ohne führende Null, der gid der Gruppe `wb-halter` als Hauptgruppe, Heim `/nonexistent` und Shell `/usr/sbin/nologin`. In Form ist eine Gruppe mit genau einem Eintrag in `/etc/group`, gid von 100 bis 999 ohne führende Null, ohne Mitglieder, mit dem Passwortfeld `x`, `!`, `*` oder leer und als Hauptgruppe keines Kontos; nur `wb-halter` darf die Hauptgruppe des Kontos `wb-halter` sein. Ein Konto `wb-halter` ohne die Gruppe `wb-halter` ist nicht in Form. Das Passwortfeld und die Hauptgruppe prüft Schritt 1b in Teil A für `wb-bruecke` schon heute; ohne sie nähme Schritt II eine Gruppe an, die Schritt I ablehnt.
2. Weicht ein Name ab, schreibt er die Zeile des Codes 24 auf stderr und ins Journal und endet mit 24, ohne etwas zu ändern.
3. Fehlt das Konto, ruft er `adduser --system --group --no-create-home --home /nonexistent --shell /usr/sbin/nologin wb-halter`. Besteht nur die Gruppe `wb-halter` in Form, ruft er stattdessen `adduser --system --ingroup wb-halter --no-create-home --home /nonexistent --shell /usr/sbin/nologin wb-halter`. Danach ruft er `addgroup --system` für jede fehlende Rollengruppe. Scheitert ein Aufruf, endet `preinst` mit 1 und der Zeile `werkbank: Konto wb-halter nicht angelegt` oder `werkbank: Rollengruppe <name> nicht angelegt` auf stderr; `dpkg` entpackt dann nichts.
4. Zum Schluss prüft er alle fünf Namen erneut; eine Abweichung ist Code 24.

Eine Rollengruppe, die Schritt 1b aus Teil A angelegt hat, ist in Form und bleibt beim Update auf Schritt II (Fall `systemnutzer-gueltig-rollengruppe-aus-schritt1`). Die Form `systemnutzer` kennt kein Passwortfeld und keine doppelten Namen; diese beiden Prüfungen belegt nur `test_bau.py`, Klasse `Systemnutzer`. Tests: Klasse `Systemnutzer` führt den Block gegen erfundene Dateien `passwd` und `group` aus, mit Attrappen für `adduser` und `addgroup`, und urteilt jedes Ergebnis zusätzlich mit `referenz.systemnutzer_code`. Neue Fälle: `systemnutzer-gueltig-gruppe-halter-ohne-konto`, `systemnutzer-gueltig-rollengruppe-aus-schritt1`, `systemnutzer-fremd-hauptgruppe-abbruch`, `systemnutzer-fremd-hauptgruppe-uebernommen`, `systemnutzer-fremd-konto-ohne-gruppe-abbruch` und `systemnutzer-mitglied-hauptgruppe`.

### Die Einheit `wb-halter.service` (System-Einheit)

Datei `/usr/lib/systemd/system/wb-halter.service` (`daten`, root, 0644, Quelle `datei:paket/ubuntu-26.04-x64/wb-halter.system.service`). Die Datei `/usr/lib/systemd/user/wb-halter.service` aus Teil A ist in Schritt II nicht mehr im Paket. Inhalt (hergeleitet aus dem Plan, Abschnitt 3):

- `User=wb-halter`, `Group=wb-halter`, kein `SupplementaryGroups=`. Der Halter hält nie eine Rollengruppe.
- `ExecStart=/usr/lib/werkbank/werkbank-halter` ohne Argument; `halter.json` bleibt `/etc/werkbank/halter.json` (`root:root`, 0644, Teil A).
- `StateDirectory=wb-halter`, `StateDirectoryMode=0700`; die Ablage ist `/var/lib/wb-halter/geheim/` (0700), je Geheimnis eine Datei 0600 von `wb-halter`.
- `UMask=0077`, `Restart=on-failure`, `RestartPreventExitStatus=5 64 74 78`, `[Install] WantedBy=multi-user.target`.
- Härtung, weil der Halter nichts startet: `NoNewPrivileges=yes`, `ProtectHome=yes`, `ProtectSystem=strict`, `PrivateTmp=yes`, `CapabilityBoundingSet=` (leer), `RestrictAddressFamilies=AF_UNIX AF_INET AF_INET6`. Der Halter braucht Netz für seine Ziele. `ProtectHome=yes` sperrt das Heim der Person; den Umzug macht darum `postinst`, nie der Halter.
- Keine Zeile `Environment`, `EnvironmentFile` oder `PassEnvironment`, keine Socket-Einheit (Teil A gilt).
- **Socket je Rolle (Annahme A2-2, Zug 3):** Ordner `/run/wb-halter/` (`root:root`, 0755) und je Rolle `/run/wb-halter/<rolle>/` mit `wb-halter:wb-<rolle>` und **2710** (setgid am Ordner; die Rolle darf den Ordner nur durchqueren, nicht lesen; Nachtrag 17.12.2026, Entscheid des Orchestrators, 17.12.2026, eine Form mit `peerkanal` Fassung 2; alt: „und **2750**“). Der Halter legt das Socket mit **0660** an; es erbt die Gruppe `wb-<rolle>` vom Ordner (Entscheid des Orchestrators, 04.12.2026, Form V2; gemessen in L-2). alt: „mit `wb-halter:wb-<rolle>` und 0750“. Mit 0750 und einem Socket 0660 gehört das Socket der Gruppe `wb-halter`, und auch das echte Rollenprogramm erhält `EACCES` (gemessen in L-2). Die Form V1 (Ordner 0750, Socket 0666) ist verworfen: Dann hinge der Schutz an einer einzigen Stelle. Der Halter prüft beim Start Besitzer, Gruppe und Modus jedes Rollenordners (`wb-halter:wb-<rolle>`, 2710; alt: 2750) und nach `bind` das Socket (0660, Gruppe `wb-<rolle>`). Jede Abweichung ist ein fester Fehlercode, und der Halter startet nicht. Den Code und die Fälle dazu legt Zug 3 im Halter-Vertrag fest (OPEN 30 j). Sie legt `systemd-tmpfiles` an (`/usr/lib/tmpfiles.d/wb-halter.conf`, root, 0644), nicht `RuntimeDirectory`. Grund: `RuntimeDirectory` gehört nur dem Dienstnutzer, und der Halter darf die Gruppe nicht selbst setzen, weil er keine Rollengruppe hält. Die Form der Sockets legt Zug 3 fest (Halter 2.3 Fassung 2).

`postinst` (`configure`) ruft in Schritt 4 `systemctl enable --now wb-halter.service` statt `systemctl --global enable … wb-halter.service`. Die Notiz der Neustarts (Schritt 4b) führt nur Kern und Brücke; der Halter startet nach dem Umzug (unten). `werkbank-pruefen` liest die Einheit des Halters ohne `--user` (Folge im Prüfbefehl, OPEN 30 e).

### Stufe 9 mit setgid-Liste

In Schritt II hat Stufe 9 der Gegenprobe einen zweiten Teil. Der erste Teil bleibt: kein Eintrag ist für Gruppe oder Welt schreibbar (`paket.modus_schreibbar`). Danach gilt:

- setuid (04000) und das Sticky-Bit (01000) sind nie erlaubt.
- setgid (02000) ist nur an den Pfaden der **festen setgid-Liste** erlaubt, und dort genau mit Modus 2755 und der Gruppe der Liste. Ein Pfad der Liste im Baum ohne setgid ist ebenso falsch, denn dann hätte das Rollenprogramm keine Rolle.
- Im Fall der Form `liste` steht die Gruppe im optionalen Feld `gruppen` (Pfad zu Gruppe); ein setgid-Eintrag ohne Gruppe ist falsch.

| Stufe | Code | Verletzung | Grund (fest) |
|---|---|---|---|
| 9b | `paket.modus_setgid` | Schritt II: setuid oder Sticky-Bit; setgid außerhalb der Liste; ein Pfad der Liste ohne genau 2755 oder mit anderer Gruppe | `setgid ausserhalb der Liste` |

**Die setgid-Liste (Annahme A2-3, bis Zug 3):**

| Pfad | Gruppe | Rolle | Stand |
|---|---|---|---|
| `usr/lib/werkbank/werkbank-modellweg` | `wb-bruecke` | `bruecke` | Rollenprogramm der Rolle `bruecke` unter Linux (Halter-Vertrag 2.3) |
| Programm der Rolle `hub` | `wb-hub` | `hub` | folgt mit Zug 3; heute gibt es unter Linux kein Rollenprogramm `hub` |
| Programm der Rolle `oberflaeche` | `wb-oberflaeche` | `oberflaeche` | folgt mit Zug 3 und dem Weg der Anmeldung (Halter-Vertrag OPEN 18) |

Die Referenz führt die Liste als `referenz.SETGID_LISTE`. Kommt ein Rollenprogramm hinzu, ändert sich die Liste, nicht die Regel. Wie die Gruppe in das Archiv kommt, ist seit dem 04.12.2026 gemessen (L-8, Annahme A2-1): `dpkg` setzt beim Entpacken die Gruppe nach ihrem Namen im Archiv, wenn die Gruppe besteht; die gid im Archiv zählt dann nicht. Daraus folgen zwei Pflichten (Entscheid des Orchestrators, 04.12.2026). Erstens schreibt der Bau Gruppennamen und gid jeder setgid-Datei selbst in den tar-Kopf: Im fertigen deb steht der Gruppenname, und keine setgid-Datei trägt `root/root` mit 2755. `dpkg-deb --root-owner-group` allein genügt dafür nicht, weil es den Gruppennamen verwirft und `root/root` schreibt (gemessen); darum schreibt Schritt 7a die Köpfe der setgid-Dateien nach `dpkg-deb` neu, und Schritt 7b prüft das fertige deb (Weg 4, unten; Entscheid des Orchestrators, 04.12.2026). alt: „Erstens schreibt der Bau Gruppennamen und gid jeder setgid-Datei selbst in den tar-Kopf; `dpkg-deb --root-owner-group` ist für diese Dateien verboten, weil es den Gruppennamen verwirft und `root/root` schreibt (gemessen).“ Zweitens legt `preinst` die Rollengruppen vor dem Entpacken an: Fehlt die Gruppe beim Entpacken, setzt `dpkg` still die gid aus dem Archiv, mit Rückgabe 0, ohne Warnung und mit dem Bit 2755 (gemessen). Ein Paketfall prüft im fertigen deb Name, Modus 2755 und Gruppe jeder setgid-Datei (OPEN 30 k, gebaut: Schritte 7a und 7b, unten). alt: „Wie die Gruppe in das Archiv kommt, ist hergeleitet: Der Bau setzt `root:wb-<rolle>` mit 2755 in den gestuften Baum, und `dpkg` setzt beim Entpacken die Gruppe nach ihrem Namen (Annahme A2-1).“ Fälle: `liste-setgid-*`. Der Fall `liste-setgid-schritt1-unveraendert` belegt, dass Teil A setgid nicht prüft (OPEN 30 f).

**Der Weg ins Archiv (Schritte 7a und 7b, gebaut, am deb gemessen im Zug zu OPEN 30 i; OPEN 30 k).** alt: „(Schritte 7a und 7b,
gebaut, nicht am deb installiert gemessen; OPEN 30 k)“. Dieser Weg genügt dem Zweck des
Entscheids „ohne `--root-owner-group`“: Im fertigen deb steht der Gruppenname, und keine setgid-Datei trägt `root/root` mit 2755; 7a
sichert das, 7b prüft es (Entscheid des Orchestrators, 04.12.2026). `dpkg-deb` baut das deb wie bisher mit `--root-owner-group`. Danach
schreibt `bau.py deb-setgid` den tar-Kopf jeder setgid-Datei des gestuften Baums neu: Modus 2755, uid 0 mit Name `root`, die Gruppe der
Liste und die gid `referenz.SETGID_GID_ARCHIV`; die Prüfsumme des Kopfs rechnet es neu. Jedes andere Byte des `data.tar` bleibt, wie
`dpkg-deb` es schrieb, `control.tar` und `debian-binary` bleiben ganz. Das neue `data.tar` bekommt dieselbe Kompression wie das alte, mit
festen Einstellungen (zstd Stufe 19 mit Prüfsumme XXH64, xz Stufe 6, gzip Stufe 9 ohne Zeit). Ohne setgid-Datei im Baum fasst der Schritt
das deb nicht an. So trägt keine setgid-Datei den Kopf, den `--root-owner-group` schrieb, und alle anderen Einträge tragen `root/root` wie
bisher. Eine setgid-Datei außerhalb der Liste, ein Ordner mit setgid oder ein anderer Modus als 2755 im Baum endet mit
`paket.modus_setgid` (Exit 65); ein deb, das der Schritt nicht lesen kann, mit Exit 70; ein Python ohne `compression.zstd` bei einem
zstd-Glied mit Exit 127.

Warum dieser Weg (hergeleitet): Ein eigener Schreiber für das ganze deb (Python `tarfile` und `ar`) ersetzt `dpkg-deb` und ändert jedes
deb, auch ohne setgid. `dpkg-deb` ohne `--root-owner-group` unter `fakeroot` mit `chgrp` braucht `fakeroot` als neues Werkzeug und die
Gruppe mit Namen auf dem Bauhost; `dpkg-deb` schreibt dann deren gid des Bauhosts ins Archiv. Der gewählte Weg braucht nur die
Standardbibliothek von Python; für zstd `compression.zstd` (Python 3.14). Gemessen am 04.12.2026 mit dem deb eines Bauhosts
(`dpkg-deb --root-owner-group`, zstd) als Eingang und einem gestuften Baum, der `werkbank-modellweg` mit 2755 trägt: `tar -tvf` zeigt
`-rwxr-sr-x root/wb-bruecke … ./usr/lib/werkbank/werkbank-modellweg`, mit `--numeric-owner` `0/65533`; jeder andere der 89 Einträge
trägt `root/root`. Vom ungepackten `data.tar` (22876160 Byte) unterscheiden sich 21 Byte, alle in dem einen Kopf; `control.tar.zst`
ist byte-gleich. Zwei Läufe mit gleichem Eingang ergeben dasselbe deb (gleiche sha256). Ohne setgid-Datei ist das deb byte-gleich dem
Eingang. Das neue `data.tar.zst` hat 5507848 Byte, das von `dpkg-deb` 5508256. `dpkg-deb -c`, `dpkg-deb -I`, `dpkg -i` mit und ohne
Gruppe und ein Lauf von `paket.sh` mit setgid-Datei sind seit dem Zug zu OPEN 30 i in einer Wegwerf-VM gemessen (Abschnitt „Messung am
deb“). alt: „Nicht gemessen: `dpkg-deb -c` und `dpkg -i` mit diesem deb (der Messrechner hat kein `dpkg-deb`, eine VM war nicht Teil
der Messung) und ein Lauf von `paket.sh` auf dem Bauhost.“ Gleiche Bytes
bei gleichem Eingang gelten für dieselbe Fassung der Bibliothek zstd oder xz (hergeleitet). `SOURCE_DATE_EPOCH` setzt `paket.sh` nicht;
die Zeiten im Archiv kommen weiter aus dem gestuften Baum.

**Die gid im Archiv: 65533 (Entscheid des Orchestrators, 04.12.2026).** alt: „(Entscheid offen beim Orchestrator; gesetzt ist 65533)“. Sie zählt nur, wenn die Gruppe beim Entpacken fehlt; dann
setzt `dpkg` still diese gid mit 2755 (L-8). `preinst` legt die Rollengruppen in Schritt II vor dem Entpacken an und endet bei fremder
Form mit Code 24, bevor `dpkg` etwas entpackt (Abschnitt „Konto und Gruppen“); der Fall bleibt für eine Gruppe, die zwischen `preinst`
und dem Entpacken verschwindet, und für Wege ohne `preinst` (hergeleitet). gid 0 hieße dann setgid `root`, das Schlimmste. 65534 ist
`nogroup`, die Gruppe anderer Dienste. 65533 liegt in Debian Policy 9.2.2 im reservierten Bereich 65000 bis 65533, außerhalb der
Bereiche von `adduser` (100 bis 999 für Systemgruppen, 1000 bis 59999) und außerhalb jedes Bereichs, den systemd selbst vergibt
(gelesen an der Quelle, Tabelle unten). Keine Gruppe eines Rechners nach diesen Regeln trägt sie, und ein Prozess mit ihr erhält keine
Rechte einer Gruppe (hergeleitet). In der Wegwerf-VM gibt es keine Gruppe und kein Konto 65533 (gemessen, Abschnitt „Messung am deb“).
Dazu prüft `postinst` in Schritt II jede setgid-Datei der Liste (Schritt 1c, unten). alt: „65533 liegt in Debian Policy 9.2.2 im
reservierten Bereich 65000 bis 65533, außerhalb der Bereiche von `adduser` (100 bis 999 für Systemgruppen, 1000 bis 59999) und von
systemd (`DynamicUser` 61184 bis 65519); keine Gruppe eines Rechners nach diesen Regeln trägt sie, und ein Prozess mit ihr erhält keine
Rechte einer Gruppe (hergeleitet, nicht auf einem Rechner geprüft). Die Bereiche von systemd sind hergeleitet, bis der Zug zu OPEN 30 i
sie an der Quelle liest und mit Fundstelle hier einträgt. Dazu prüft `postinst` in Schritt II jede setgid-Datei der Liste (OPEN 30 i).“

**Die Bereiche von systemd, an der Quelle gelesen (Zug zu OPEN 30 i; Entscheid des Orchestrators, 04.12.2026).** Quelle 1 ist
`the previous implementation` von systemd v259 (`https://raw.githubusercontent.com/systemd/systemd/v259/docs/UIDS-GIDS.md`, sha256
`da75e55ab6455702fa630372abbeaf527dd88c5d81949edae003b994e8b813d7`), Tabelle „Summary“ in den Zeilen 270 bis 292. Quelle 2 ist
`meson_options.txt` von systemd v259 (gleicher Pfad im Tag, sha256 `6e403f42683c91e5b96152f65b9ca5833599abb75b453432bafb94debd8a2d43`),
Zeilen 264 bis 277: die Vorgaben, mit denen eine Distribution baut. Quelle 3 ist die Fassung, die Ubuntu 26.04.1 ausliefert:
`/usr/share/pkgconfig/systemd.pc` aus `systemd-dev_259.9-0ubuntu0.1_all.deb`, in der Wegwerf-VM mit `apt-get download` geholt und nur
entpackt (gemessen, Abschnitt „Messung am deb“).

| Bereich | UIDS-GIDS.md v259 | meson_options.txt v259 | Ubuntu 26.04.1 (`systemd.pc`) |
|---|---|---|---|
| Systemkonten der Distribution | 1…4 und 6…999 (Z. 275, 277) | — | `system_uid_max=999`, `system_gid_max=999` |
| Konten von `systemd-homed` | 60001…60513 (Z. 279) | — | — |
| Konten des Wirts in Containern | 60514…60577 (Z. 280) | — | — |
| Greeter | 60578…60705 (Z. 281) | `greeter-uid-min` 0xECA2, `greeter-uid-max` 0xED21 (Z. 264, 266) | 60578, 60705 |
| `DynamicUser` | 61184…65519 (Z. 283; Abschnitt Z. 114) | `dynamic-uid-min` 0xEF00, `dynamic-uid-max` 0xFFEF (Z. 268, 270) | 61184, 65519 |
| unbenutzt | **65520…65533** (Z. 284, „*unused*“) | — | — |
| `nobody` | 65534 (Z. 285) | — | — |
| Container (`systemd-nspawn`) | 524288…1879048191 (Z. 289; Abschnitt Z. 128) | `container-uid-base-min` 0x00080000, `container-uid-base-max` 0x6FFF0000 (Z. 272, 274) | Basis 524288 bis 1878982656 (letzte Basis 0x6FFF0000, Ende 1879048191) |
| Foreign | 2147352576…2147418111 (Z. 291) | `foreign-uid-base` 0x7FFE0000 (Z. 276) | `foreign_uid_base=2147352576` |

**Ergebnis:** gid 65533 liegt außerhalb jedes Bereichs, den systemd vergibt; die Quelle führt 65520 bis 65533 ausdrücklich als
unbenutzt (UIDS-GIDS.md Z. 284). Ubuntu 26.04.1 baut mit den Vorgaben von v259 (Quelle 3 gleich Quelle 2). Zeile 54 von UIDS-GIDS.md
nennt „1000…65533“ allgemein als Bereich der Distributionen für reguläre Konten; `adduser` vergibt dort nach seiner Vorgabe nur bis
59999, und Debian Policy reserviert 65000 bis 65533 (hergeleitet aus `adduser.conf` und Policy 9.2.2; in der VM sind
`FIRST_SYSTEM_GID` und `LAST_SYSTEM_GID` auskommentiert, also gilt die Vorgabe 100 bis 999, gemessen).

**Schritt 1c von `postinst`: Prüfung der setgid-Liste (gebaut; Entscheid des Orchestrators, 04.12.2026, OPEN 30 i).** In Schritt II
prüft `postinst configure` nach Schritt 1b jede Datei der setgid-Liste (Block `setgid`, Liste `SETGID_LISTE` im Skript, gleich
`referenz.SETGID_LISTE`). In Form ist eine reguläre Datei `root:<Gruppe der Liste>` mit Modus 2755, gelesen mit
`LC_ALL=C stat -c '%U:%G %a %F'` ohne Folgen eines Verweises. Jede andere Lage ist ein Fehler mit dem festen Code 22: gid 65533 (die
Gruppe fehlte beim Entpacken), eine andere Gruppe, ein anderer Eigentümer, ein anderer Modus, auch 0755 ohne setgid, ein Verweis oder eine
fehlende Datei. Eine reguläre Datei bekommt dann Modus 0755 (setgid und setuid sind weg, Eigentümer und Gruppe bleiben); einem Verweis
folgt `postinst` nicht, und er bleibt wie er ist. In jedem Fehlerfall geht die Zeile `werkbank: Rollenprogramm in fremder Form, setgid
entfernt, Code 22` ins Journal, je Datei einmal. Es geht nie still weiter, und die Installation bricht nicht ab (Entscheidung 7); ohne
setgid hat das Rollenprogramm keine Rolle, und der Halter gibt dann keine. In Schritt I prüft der Block nichts (dort setzt
`dpkg-statoverride` das Bit, Schritt 1b). Code 22 ist bestätigt (Projektentscheid, 04.12.2026). alt: „Der Code 22 ist ein Vorschlag dieses Zugs: Der
Vertrag nannte keinen Code für diesen Fall, und 22 war in „Feste Codes der Skripte in Schritt II“ frei (OPEN 30 i).“

Form `rollenprogramm`: `vorher` (Stand nach dem Entpacken) und `nachher` (nach `postinst configure`), je eine Liste mit einem Eintrag je
Pfad der setgid-Liste (`pfad`, `art` aus `datei`, `verweis`, `fehlt`, `eigentuemer`, `gruppe`, `modus` als vier Oktalziffern; bei `fehlt`
sind die drei letzten leer), dazu `journal` und `postinst_rc`. Die Prüfung meldet genau einen Code:

| Stufe | Code | Verletzung | Grund (fest) |
|---|---|---|---|
| 1 | `paket.rollenprogramm_form` | ein Stand hat nicht die Form (Feld fehlt, Pfad doppelt, Pfad außerhalb der Liste, ein Pfad der Liste fehlt, Modus keine vier Oktalziffern) | `Stand der Rollenprogramme hat falsche Form` |
| 2 | `paket.rollenprogramm_abbruch` | `postinst` endete nicht mit 0 | `Pruefung bricht die Installation ab` |
| 3 | `paket.rollenprogramm_stand` | nach `postinst` ist eine Datei in Form verändert, eine Datei in fremder Form nicht genau auf 0755 gesetzt (mit gleichem Eigentümer und gleicher Gruppe) oder ein Verweis oder eine fehlende Datei verändert | `Rollenprogramm nach postinst falsch` |
| 4 | `paket.rollenprogramm_code_fehlt` | eine Datei war nicht in Form, und das Journal nennt Code 22 nicht | `Fremde Form ohne Code 22` |
| 5 | `paket.rollenprogramm_code_falsch` | jede Datei war in Form, und das Journal nennt Code 22 | `Code 22 ohne fremde Form` |

Fälle: `rollenprogramm-*` (17), darunter `rollenprogramm-gueltig-gid-65533-entfernt`, `rollenprogramm-stand-setgid-bleibt` und
`rollenprogramm-code-fehlt`. Tests: `rust/paket/test_bau.py`, Klasse `Rollenprogramm` (der Block mit Attrappen für `stat` und `chmod`,
jedes Ergebnis zusätzlich mit `referenz.rollenprogramm_code` geurteilt). Gemessen in der Wegwerf-VM: Abschnitt „Messung am deb“ unten.

**Messung am deb (Zug zu OPEN 30 i, 04.12.2026).** Umgebung: Wegwerf-VM aus dem Cloud-Abbild Ubuntu 26.04.1 LTS, Kernel 7.0.0-43,
4 vCPU, Netz gedrosselt, Dienste des Wirts gesperrt; nach der Messung gelöscht. Pakete der VM: systemd `259.9-0ubuntu0.1`, adduser
`3.153ubuntu1`, dpkg `1.23.7ubuntu1`, passwd `1:4.17.4-2ubuntu3`. Gebaut hat `rust/paket/bauhost.sh` in derselben VM aus dem Stand dieses
Zugs, mit einer Kopie von `paket.sh`, die `--schritt 2` an `bau.py stufen` und `bau.py deb-tor` weiterreicht (nur in der VM, nicht im
Zweig; „Schritt I und Schritt II“, unten). Jede Zeile ist gemessen:

| Befehl | Ergebnis |
|---|---|
| Bau mit setgid-Datei: `bauhost.sh`, das `rust/paket.sh` ruft | Rückgabe 0; `deb-setgid: usr/lib/werkbank/werkbank-modellweg root:wb-bruecke 2755 gid 65533`; `deb-tor: gruen (90 Eintraege, Schritt 2)`; deb sha256 `0601683fb5f504b595b27a89c008c15191e260d8df09e8bb839734d91cfc2937` |
| `dpkg-deb -I` | `Pre-Depends: adduser` vor `Depends`; Skripte `preinst` (161 Zeilen) und `postinst` (1248 Zeilen) |
| `dpkg-deb -c` | 90 Einträge; genau einer mit `s` im Modus: `-rwxr-sr-x root/wb-bruecke … ./usr/lib/werkbank/werkbank-modellweg`; jeder andere `root/root` |
| `dpkg-deb --fsys-tarfile` mit `tar -tv --numeric-owner` | `-rwxr-sr-x 0/65533 … ./usr/lib/werkbank/werkbank-modellweg` |
| `dpkg-deb -e`, `grep -n '^SCHRITT='` | `preinst:66:SCHRITT=2`, `postinst:152:SCHRITT=2` |
| `getent group 65533`, `getent passwd 65533` | beide leer |
| Gegenprobe (AL-15): `useradd -m -s /bin/bash wb-halter`, dann `dpkg -i` | `preinst` endet mit 24 (`subprocess failed with exit status 24`), `dpkg -i` mit 1; Zeile `werkbank: Konto oder Gruppe wb-* besteht in fremder Form, Code 24` auf stderr und im Journal; `getent` vorher und nachher gleich (`wb-halter:x:1001:1001::/home/wb-halter:/bin/bash`, Gruppe `wb-halter:x:1001:`, keine Rollengruppe); Datei nicht entpackt; Status `install ok not-installed` |
| mit Gruppe: `addgroup --system wb-bruecke` (wie aus Schritt I), dann `apt-get install ./werkbank_0.1.0_amd64.deb` | Rückgabe 0; `wb-halter:x:104:111::/nonexistent:/usr/sbin/nologin`, Gruppen `wb-halter` 111, `wb-hub` 112, `wb-oberflaeche` 113 ohne Mitglieder, `wb-bruecke` bleibt 110; `stat`: `root:wb-bruecke 2755 regular file`; keine Journalzeile mit Code |
| Reparatur: `chgrp 65533` und `chmod 2755` an `werkbank-modellweg`, dann `dpkg-reconfigure werkbank` | Rückgabe 0; vorher `root:UNKNOWN 65533 2755`, nachher `root:UNKNOWN 65533 755`; Journal: `werkbank: Rollenprogramm in fremder Form, setgid entfernt, Code 22` |
| ohne Gruppe: `apt-get purge`, Konto und alle vier Gruppen gelöscht, `dpkg-statoverride` leer, dann `apt-get install ./…deb` | Rückgabe 0; Konto `wb-halter` uid 104, Gruppen 110 bis 113; `stat`: `root:wb-bruecke 112 2755 regular file` (die gid des Systems, nicht 65533); keine Journalzeile mit Code |
| danach `apt-get install --reinstall ./…deb` | Rückgabe 0; Konto, Gruppen und Datei unverändert; keine Journalzeile mit Code |
| `shellcheck` 0.11.0 (`-s sh` für `preinst` und `postinst`, `-s bash` für `rust/paket.sh`) | `preinst` 0 Befunde, `rust/paket.sh` 0 Befunde. `postinst` Rückgabe 1: SC2010 (warning) an `ls … \| grep` im Block Node und SC1091 und SC2329 (info) an `confmodule` und den Funktionen `dk_*`; alle Stellen stehen so schon auf development, keine im Block `setgid` |

Folgen (hergeleitet aus den Zeilen oben): L-8 hält auch mit dem deb dieses Zugs. Legt `preinst` die Gruppe vor dem Entpacken an, trägt
die Datei die gid des Systems und 2755. Die gid 65533 aus dem Archiv kommt nur bei fehlender Gruppe an; dann entfernt Schritt 1c das Bit
und meldet Code 22. In Schritt II setzt Schritt 1b weiter einen Eintrag `dpkg-statoverride` (`root wb-bruecke 2755`, gemessen in beiden
Installationen). Nicht gemessen: ein Upgrade von einem Schritt-I-deb auf ein Schritt-II-deb, `purge` in Schritt II (nicht gebaut) und
`dpkg -i` mit einer Gruppe, die zwischen `preinst` und dem Entpacken verschwindet.

**Schritt I und Schritt II.** `paket.sh` baut heute Schritt I: `bau.py stufen` setzt nie setgid, Schritt 7a ändert nichts, und das Tor
läuft mit `--schritt 1`. In Schritt I bekommt das Rollenprogramm sein Bit über `dpkg-statoverride` (Teil A). `bau.py stufen --schritt 2`
setzt jeden Pfad der Liste im Baum auf 2755, prüft Stufe 9b und schreibt `SCHRITT=2` in `preinst` und `postinst`; `bau.py deb-tor
--schritt 2` prüft Schritt II. Die Messung am deb (oben) ist mit `--schritt 2` vollständig grün. `paket.sh` reicht `--schritt 2` trotzdem
noch nicht weiter: Die Datei `rust/paket.sh` gehörte nicht zu den Pfaden dieses Zugs. Die Änderung ist zwei Zeilen (`--schritt 2` an
`bau.py stufen` und `bau.py deb-tor`) und liegt als Vorschlag beim Orchestrator (OPEN 30 i). alt: „`paket.sh` reicht `--schritt 2` erst
mit dem Zug weiter, der `preinst` mit den Rollengruppen in das Paket bringt (OPEN 30 i); ein Archiv mit setgid ohne dieses `preinst`
hätte genau den Fall der fehlenden Gruppe.“ Mit der Änderung baut `paket.sh` nur noch Schritt II, und ein Schritt-I-deb entsteht nur
noch über `bau.py` von Hand (hergeleitet); ob das gewollt ist, entscheidet der Orchestrator mit.

**Nachtrag (Projektentscheid, 04.12.2026):** `paket.sh` hat die Option `--schritt 1|2` mit der Vorgabe 2 (Abschnitt „Der Befehl zum Bauen“). Ohne Option
baut es also Schritt II mit denselben Werten an `bau.py stufen` und `bau.py deb-tor` wie die Kopie aus der Messung am deb; mit
`--schritt 1` baut es Schritt I wie bisher. Die zwei Sätze davor (ab „`paket.sh` reicht `--schritt 2` trotzdem“) gelten damit nicht
mehr und bleiben als alte Fassung stehen.

**Das Tor nach `dpkg-deb` (Schritt 7b).** `bau.py deb-tor --rust R --deb DATEI [--schritt 1|2]` liest das `data.tar` des fertigen deb
(Python, für zstd ohne `compression.zstd` über `dpkg-deb --fsys-tarfile`) und jeden Kopf darin (`referenz.deb_setgid_code`). Jeder
Eintrag ohne setgid trägt uid 0, gid 0 und beide Namen `root`. setuid und Sticky sind nie erlaubt. In Schritt I trägt kein Eintrag
setgid. In Schritt II trägt genau jeder Pfad der Liste im deb setgid, als reguläre Datei mit Modus 2755, uid 0, Name `root`, der Gruppe
der Liste und der gid 65533. Bei Grün nennt das Tor jede setgid-Datei in einer Zeile.

| Schritt | Code | Verletzung | Grund (fest) |
|---|---|---|---|
| 7b | `paket.deb_setgid` | ein Eintrag ohne setgid ist nicht `root/root` mit uid und gid 0; setuid oder Sticky; setgid in Schritt I; in Schritt II setgid außerhalb der Liste, ein Pfad der Liste ohne setgid, ein anderer Modus als 2755, kein `root`, eine andere Gruppe als die der Liste, ein leerer Gruppenname oder eine andere gid als 65533; ein leeres oder nicht lesbares `data.tar` | `setgid oder Eigentuemer im deb falsch` |

Form `deb` der Fälle: `schritt` (1 oder 2) und `eintraege`, je Eintrag `pfad`, `modus`, `uid`, `gid`, `uname`, `gname` und `datei`;
Fälle `deb-*`. Tests: `rust/paket/test_bau.py`, Klasse `DebSetgid` (ein gestufter Testbaum mit `werkbank-modellweg` in 2755 und ein deb in der Form von
`dpkg-deb --root-owner-group`; rote Fälle: Gruppe `root`, 2755 ohne Gruppennamen, setgid außerhalb der Liste, ein Pfad der Liste ohne
setgid, andere gid, andere Gruppe, anderer Eigentümer, setuid, setgid in Schritt I).

### Update von Schritt I auf Schritt II: Umzug der Ablage

`postinst configure` zieht die Ablage der Person aus Teil A nach `/var/lib/wb-halter/geheim/` um. Die Person ist die aus `/etc/werkbank/lauf.json` (`nutzer` aus `zustand`, `heim`), sonst die aus `SUDO_USER` und `passwd`, wie beim `purge` in Teil A. Der Schritt läuft bei jedem `configure` und ist wiederholbar. Reihenfolge:

1. Die Benutzereinheit `wb-halter.service` der Person ist angehalten (`prerm upgrade` hat sie angehalten). `postinst` schaltet sie global ab (`systemctl --global disable wb-halter.service`) und löscht die Verknüpfung unter `/etc/systemd/user/default.target.wants/`, wie Schritt 4a in Teil A für den Modellweg.
2. **Lesen als die Person:** `setpriv --reuid=<uid> --regid=<gid> --init-groups`, jede Ebene `.local`, `.local/state`, `agent-workbench`, `halter`, `geheim` relativ und mit `O_NOFOLLOW`; ist eine Ebene ein Verweis oder nicht die der Person, gilt der Umzug als gescheitert. Gelesen werden nur reguläre Dateien, deren Name eine Kennung ist und nicht mit einem Punkt beginnt (Halter-Vertrag 2.3).
3. **Schreiben als root:** jede Datei in einen eigenen Ordner `/var/lib/wb-halter/geheim/.umzug/` (Name mit Punkt, also nie ein Geheimnis), `fsync`, `chown wb-halter:wb-halter`, `chmod 0600`, Inhalt mit der Quelle vergleichen. Erst wenn alle Dateien stimmen, benennt `postinst` sie nach `geheim/` um und löscht `.umzug/`.
4. **Konflikt:** Liegt ein Name schon in `geheim/` mit anderem Inhalt, gilt der Umzug als gescheitert. Liegt er dort mit gleichem Inhalt (ein früherer Lauf brach nach Schritt 3 ab), gilt er als umgezogen.
5. **Quelle räumen**, erst nach Schritt 3: als die Person jede umgezogene Datei überschreiben und entfernen, danach `geheim`, `halter` und `agent-workbench` mit `rmdir`, nur wenn leer; nie `.local/state` oder `.local` (wie `purge` in Teil A).
6. `systemctl enable --now wb-halter.service`, dann Kern und Brücke der Person nach Schritt 4b neu starten.

**Kein halber Zustand.** Scheitert ein Schritt vor Schritt 5, löscht `postinst` `.umzug/`, lässt Quelle und Ziel unverändert und schreibt die feste Journalzeile `werkbank: Umzug der Ablage gescheitert, Code 21` (ohne Pfad, Name und Inhalt). Die Installation bricht nicht ab (Entscheidung 7), `postinst` endet mit 0. Der Halter startet dann mit der Ablage, die er hat; `werkbank-pruefen` meldet die fehlende Anmeldung. Ein späteres `sudo dpkg-reconfigure werkbank` versucht den Umzug erneut. Code 21 ist kein Exitcode, sondern eine Journalzeile wie Code 19 in Teil A.

Form `umzug`: `nutzer`, `quelle_vorher`, `quelle_nachher`, `ziel_vorher`, `ziel_nachher` (Listen der Dateien je mit `name`, `sha256`, `modus`, `eigentuemer`), `journal` und `postinst_rc`. Die Prüfung meldet genau einen Code:

| Stufe | Code | Verletzung | Grund (fest) |
|---|---|---|---|
| 1 | `paket.umzug_form` | eine Liste hat nicht die Form (Name keine Kennung, Name doppelt, Prüfsumme falsch) | `Ablage hat falsche Form` |
| 2 | `paket.umzug_abbruch` | `postinst` endete nicht mit 0 | `Umzug bricht die Installation ab` |
| 3 | `paket.umzug_konflikt` | ein Name lag mit anderem Inhalt im Ziel, und Quelle oder Ziel haben sich geändert | `Umzug ueberschreibt ein Geheimnis` |
| 4 | `paket.umzug_inhalt` | eine umgezogene Datei hat anderen Inhalt, nicht 0600 oder nicht `wb-halter` | `Umgezogene Datei falsch` |
| 5 | `paket.umzug_halb` | das Ziel ist weder vollständig noch unverändert, oder die Quelle fehlt teilweise ohne vollständiges Ziel | `Umzug halb` |
| 6 | `paket.umzug_quelle_bleibt` | das Ziel ist vollständig, aber eine Datei der Quelle liegt noch da | `Quelle nach dem Umzug nicht leer` |
| 7 | `paket.umzug_code_fehlt` | der Umzug ist gescheitert, aber das Journal nennt Code 21 nicht | `Gescheiterter Umzug ohne Code` |
| 8 | `paket.umzug_code_falsch` | das Journal nennt Code 21, obwohl der Umzug gelang oder nichts umzuziehen war | `Code 21 ohne gescheiterten Umzug` |

Fälle: `umzug-*`, darunter `umzug-gueltig-zwei-geheimnisse` (n = 2), `umzug-gueltig-ein-geheimnis`, `umzug-gueltig-ohne-quelle` (n = 0) und `umzug-gescheitert-quelle-bleibt`.

### `remove` in Schritt II

`prerm remove` hält `wb-halter.service` an und ruft vorher `werkbank-pruefen --vor-entfernen` wie in Teil A. `postrm remove` schaltet die Einheit ab. Ablage, Konto und Gruppen bleiben, denn die Ablage gehört dem Konto. Die Meldung nennt `pruef.copilot_rest`, wenn `/var/lib/wb-halter/geheim/anmeldung.copilot` liegt. Form `remove` mit `"schritt": 2`: Jede Datei und jeder Ordner unter `/var/lib/wb-halter` aus `nach_installation` muss in `nach_remove` stehen (sonst Stufe 1), der Hinweis gilt für `anmeldung.copilot` an diesem Ort (Stufe 2), und zusätzlich:

| Stufe | Code | Verletzung | Grund (fest) |
|---|---|---|---|
| 4 | `paket.remove_konto_verloren` | Schritt II: das Konto `wb-halter` oder eine der vier Gruppen war nach der Installation da und fehlt nach `remove` | `remove hat Konto oder Gruppe geloescht` |

Fälle: `remove-konto-*`.

### `purge` in Schritt II (Weg a)

`postrm purge` tut, was Teil A sagt, und zusätzlich in dieser Reihenfolge:

1. `wb-halter.service` anhalten und abschalten, die Einheit und `/usr/lib/tmpfiles.d/wb-halter.conf` gehen mit dem Paket; `/run/wb-halter` entfernen.
2. Jede Datei in `/var/lib/wb-halter/geheim/` überschreiben und entfernen, dann `/var/lib/wb-halter` entfernen. Liegt noch eine Ablage der Person aus Teil A (gescheiterter Umzug), räumt `postrm` sie als die Person wie in Teil A.
3. **Prüfung auf Rest, über jedes lokale Dateisystem.** `purge` liest zuerst die uid des Kontos und die gid jeder der vier Gruppen. Dann holt es die Liste der Einhängepunkte mit `findmnt --raw --noheadings --output TARGET,FSTYPE` (gleichwertig: `/proc/self/mountinfo`; die Ausgabe schreibt Leerzeichen und Sonderzeichen als `\xNN`, `purge` wandelt sie zurück). Je Einhängepunkt entscheidet der Typ:
   - **Typ in der Ausnahmeliste (unten):** keine Suche, auch nicht, wenn der Punkt nicht lesbar ist.
   - **Typ in der Liste der durchsuchten Typen (unten):** `find <punkt> -xdev \( -uid <uid> -o -gid <gid> -o -gid <gid2> … \)` mit der uid des Kontos und der gid jeder der vier Gruppen in einem Aufruf. Jede Ausgabe ist ein Rest. Endet `find` mit einem Fehler (Punkt nicht lesbar, verschwunden, Lesefehler), ist das ebenfalls ein Rest.
   - **jeder andere Typ:** unbekannt. Er wird nicht durchsucht und ist ein Rest.

   Dazu die Prozesse des Kontos (`pgrep -u wb-halter`; jeder Treffer ist ein Rest). Scheitert `findmnt` (Rückgabewert ungleich 0 oder keine Zeile), ist auch das ein Rest. Findet die Prüfung keinen Rest: `deluser --system wb-halter`, dann `delgroup --system` je Gruppe. **Fail closed:** Was `purge` nicht prüfen kann, zählt nie als sauber.
4. **Mit Rest:** Konto und Gruppen bleiben, die Reste bleiben unberührt, und das Journal bekommt die feste Zeile `werkbank: Konto wb-halter und Rollengruppen bleiben, Code 23` (ohne Pfad und ohne Grund). `purge` bricht nicht ab. Es gibt keinen neuen Code: Ob eine Datei, ein Prozess, ein unbekannter Typ, ein nicht lesbarer Punkt oder ein Fehler von `findmnt` den Rest ergab, ändert weder die Folge noch die Zeile. Grund: Eine gelöschte uid vergäbe das System später neu, und der neue Eigentümer bekäme die Reste.

Ein Rest in `/var/lib/wb-halter` ist kein Rest im Sinn von Schritt 4, sondern ein Rückstand: Schritt 2 hat dort alles zu löschen. Das gilt auch, wenn `/var/lib/wb-halter` auf einer eigenen Partition liegt.

**Ausnahmeliste (feste Liste im Vertrag; `referenz.MOUNT_AUSGENOMMEN`).** Diese Typen durchsucht `purge` nie. Jede Zeile nennt den Grund; alle Gründe sind hergeleitet, nicht gemessen.

| Typ | Grund |
|---|---|
| `proc` | Ansicht der Prozesse im Kernel, keine Dateien auf einem Datenträger |
| `sysfs` | Ansicht der Geräte und Treiber im Kernel |
| `devtmpfs` | Gerätedateien, die der Kernel bei jedem Start neu anlegt |
| `devpts` | Pseudo-Terminals, nur im Arbeitsspeicher |
| `tmpfs` | liegt im Arbeitsspeicher und ist nach dem nächsten Start leer (Restrisiko bis dahin: OPEN 30 g) |
| `ramfs` | wie `tmpfs`, im Arbeitsspeicher |
| `cgroup`, `cgroup2` | Ansicht der Kontrollgruppen im Kernel |
| `securityfs` | Schnittstelle der Sicherheitsmodule im Kernel |
| `debugfs`, `tracefs` | Schnittstellen zur Fehlersuche im Kernel |
| `configfs` | Konfigurationsschnittstelle des Kernels |
| `fusectl` | Steuerdatei für FUSE, keine Daten |
| `pstore` | vom Kernel gefüllter Speicher für Absturzprotokolle |
| `bpf` | Ansicht angehefteter BPF-Objekte im Kernel |
| `mqueue` | Nachrichtenwarteschlangen im Kernel |
| `hugetlbfs` | Seiten des Arbeitsspeichers, keine Datenträgerdateien |
| `binfmt_misc` | Schnittstelle für Programmformate im Kernel |
| `efivarfs` | Variablen der Firmware |
| `rpc_pipefs` | Rohre des Kernels für NFS-Dienste |
| `nsfs` | Ansicht der Namensräume im Kernel |
| `autofs` | Einhängepunkt, der erst beim Zugriff füllt; die Ziele erscheinen als eigene Punkte |
| `overlay` | zeigt Dateien anderer Einhängepunkte, deren Ebenen die Suche selbst durchläuft |
| `fuse.gvfsd-fuse`, `fuse.portal` | Sitzungsansichten des Desktops; `root` liest sie ohne `allow_other` nicht |
| `squashfs`, `erofs` | schreibgeschützte Abbilder (etwa Snap-Pakete); kein Programm des Pakets legt dort etwas an |
| `iso9660`, `udf` | schreibgeschützte Medien; kein Programm des Pakets legt dort etwas an |
| `nfs`, `nfs4`, `cifs`, `smb3` | Netz-Dateisysteme; die Dateien gehören einem Server, und die Suche hinge bei einem Ausfall |
| `9p` | Verzeichnis des Wirts in einer VM; kein Programm des Pakets legt dort etwas an |
| `fuse.sshfs` | Netz über SSH; wie die Netz-Dateisysteme |

**Durchsuchte Typen (`referenz.MOUNT_DURCHSUCHT`):** `ext2`, `ext3`, `ext4`, `xfs`, `btrfs`, `f2fs`, `jfs` und `zfs` (Linux-Datenträger, dort kann ein Programm des Pakets Dateien mit der uid anlegen); `vfat`, `exfat` und `ntfs3` (Fremdformate, auch die EFI-Partition `/boot/efi`; sie speichern keine uid, `find` meldet dort die uid der Einhängeoption); `fuseblk` (NTFS über FUSE auf einem Blockgerät). Jeder Typ, der in keiner der beiden Listen steht, ist unbekannt und ein Rest. Kommt ein Typ hinzu, ändert sich die Liste im Vertrag, nicht die Regel.

Form `entfernen` mit `"schritt": 2`, dazu `rest` (`dateien`: absolute Pfade, die `find` fand; `prozesse`: Namen) und `journal`. Ohne Rest gilt Teil A unverändert: Konto, Gruppen, Ablage und Einheit sind Rückstände. Mit Rest sind genau das Konto, die vier Gruppen und die gemeldeten Reste außerhalb von `/var/lib/wb-halter` freigestellt; ein Prozess `werkbank-*` bleibt ein Rückstand.

**Einhängepunkte im Fall (neu, optional, nur mit `"schritt": 2`).** Ein Fall kann die Lage der Dateisysteme nennen; die Referenz leitet daraus den Rest ab, nach Schritt 3 oben:
- `einhaengepunkte`: Liste der Einhängepunkte, wie `findmnt` sie liefert. Je Eintrag genau `pfad` (absolut, einmalig), `typ`, `lesbar` (Wahrheitswert) und `dateien` (absolute Pfade der Dateien mit der uid oder gid auf diesem Dateisystem, die nach Schritt 2 noch da sind). Die Wurzel `/` steht immer in der Liste. `dateien` darf nur ein durchsuchter, lesbarer Punkt tragen; auf einem ausgenommenen Typ kann `purge` nichts finden, und der Fall darf dort nichts behaupten. Jede Datei liegt unter ihrem Punkt.
- `findmnt_fehler` (Wahrheitswert, ohne Angabe `false`): `findmnt` ist gescheitert. Dann ist `einhaengepunkte` leer.
- Mit `einhaengepunkte` ist `rest.dateien` leer; die gefundenen Dateien kommen aus der Liste. `rest.prozesse` gilt weiter. Ohne `einhaengepunkte` gilt `rest.dateien` wie bisher (bestehende Fälle, byte-gleich).
- Rest ist: eine Datei auf einem durchsuchten, lesbaren Punkt; ein nicht lesbarer Punkt eines durchsuchten Typs; ein Punkt mit unbekanntem Typ; ein Fehler von `findmnt`; ein Prozess. Verstößt der Fall gegen die Form (keine Wurzel, Punkt doppelt, Datei auf ausgenommenem Typ oder außerhalb ihres Punkts, Liste bei `findmnt_fehler`, `rest.dateien` zusätzlich), meldet die Prüfung `paket.entfernen_form`.
- `alte_regel` (`gruen` oder `rot`, optional): Gegenprobe. Sie sagt, wie die ersetzte Regel `find / -xdev` den Fall urteilen würde. `pruefen.py` führt diese Regel aus (`referenz.entfernen_code(fall, suche="wurzel")`; sie kennt nur das Wurzel-Dateisystem) und meldet einen Fehler, wenn das Urteil nicht stimmt. `gruen`: die alte Regel nähme den Fall an, obwohl die neue ihn mit einem Code ablehnt (sie ließe das Konto trotz Rest löschen). `rot`: die alte Regel lehnte den richtigen Fall ab.

Zusätzlich:

| Stufe | Code | Verletzung | Grund (fest) |
|---|---|---|---|
| 4 | `paket.entfernen_konto_trotz_rest` | Schritt II: es gab einen Rest (Datei auf einem beliebigen lokalen Dateisystem, Prozess, nicht durchsuchbarer Einhängepunkt oder Fehler von `findmnt`), aber das Konto oder eine der vier Gruppen fehlt nach `purge` | `Konto trotz Rest geloescht` |
| 5 | `paket.entfernen_rest_ohne_meldung` | Schritt II: Konto und Gruppen bleiben wegen eines Rests (auch eines nicht durchsuchbaren Einhängepunkts), aber das Journal nennt Code 23 nicht | `Rest ohne Code 23` |

Fälle: `entfernen-konto-*`, darunter `entfernen-konto-gueltig-weg` (nichts bleibt), `entfernen-konto-rest-datei-bleibt` und `entfernen-konto-rest-prozess-bleibt`.

Fälle der Suche über Einhängepunkte (`entfernen-konto-mount-*`, 20 Fälle):
- `mount-rest-zweite-partition`: Rest auf einer zweiten Partition; Konto und Gruppen bleiben, Code 23 (gültig; die alte Regel lehnte ihn ab). `mount-rest-auf-zwei-partitionen` und `mount-rest-zweite-partition-ohne-meldung` (Code `entfernen_rest_ohne_meldung`) ergänzen ihn.
- **Gegenprobe** `mount-rest-zweite-partition-nur-wurzel-geloescht`: dieselbe Lage, aber `purge` suchte nur mit `find / -xdev` und löschte Konto und Gruppen (`entfernen_konto_trotz_rest`). Die alte Regel urteilt diesen Fall grün; `alte_regel` hält das fest, und `pruefen.py` prüft es.
- `mount-nicht-lesbar-bleibt` (gültig) und `mount-nicht-lesbar-geloescht` (`entfernen_konto_trotz_rest`): ein nicht lesbarer Punkt ist ein Rest. Ebenso für `mount-unbekannter-typ-*` und `mount-findmnt-fehler-*`.
- `mount-nur-pseudo-ohne-rest-weg`: neben der Wurzel nur Pseudo-, Netz- und Abbild-Dateisysteme und `/boot/efi`, kein Rest; Konto und Gruppen sind weg. `mount-nur-pseudo-ohne-rest-konto-bleibt` ist derselbe Fall mit stehendem Konto (`entfernen_rueckstand`). `mount-pseudo-nicht-lesbar-weg`: ein nicht lesbarer Punkt eines ausgenommenen Typs ist kein Rest.
- `mount-rest-in-ablage-eigene-partition`: Datei in `/var/lib/wb-halter` auf eigener Partition ist ein Rückstand (`entfernen_rueckstand`).
- `mount-form-*`: sechs Fälle der Form (`entfernen_form`).

Alle bestehenden Fälle und Erwartungen sind unverändert; `bau-faelle.py` schreibt sie byte-gleich.

### Feste Codes der Skripte in Schritt II

| Code | Skript | Wirkung | Text |
|---|---|---|---|
| 21 | `postinst` | kein Abbruch, Journalzeile | `werkbank: Umzug der Ablage gescheitert, Code 21` |
| 23 | `postrm purge` | kein Abbruch, Journalzeile | `werkbank: Konto wb-halter und Rollengruppen bleiben, Code 23` |
| 22 | `postinst` (Schritt 1c) | kein Abbruch, Journalzeile, setgid der Datei entfernt | `werkbank: Rollenprogramm in fremder Form, setgid entfernt, Code 22` |
| 24 | `preinst` | Abbruch vor dem Entpacken, nichts geändert | `werkbank: Konto oder Gruppe wb-* besteht in fremder Form, Code 24` |

Die Nummer 20 bleibt frei; sie ist der Rückgabewert des Prüfbefehls (A108). Code 22 nutzt seit dem Zug zu OPEN 30 i Schritt 1c von `postinst` (Projektentscheid, 04.12.2026). alt: „(Vorschlag des Zugs, OPEN 30 i; kein bestehender Code passte)“. alt: „Die Nummern 20 und 22 bleiben frei; 20 ist der Rückgabewert des Prüfbefehls (A108).“

### Die Brücke: O1 oder O5 (offen, nichts festgelegt)

Die Entscheidung fällt erst nach L-1 bis L-3. Dieser Teil nennt nur die Folgen für das Paket.

**Befund vorab (aus dem Repo, nicht gemessen):** Unter Linux ist das Rollenprogramm der Rolle `bruecke` `werkbank-modellweg` (Halter-Vertrag 2.3), nicht `werkbank-bruecke`. `NoNewPrivileges=yes` steht in `werkbank-bruecke.service`, nicht in der Kern-Einheit. Der Modellweg startet der Läufer je Sitzung, und der Kern läuft ohne `NoNewPrivileges` (Teil A, „Dienste“). Hergeleitet: Startet der Läufer den Modellweg außerhalb des Einschlusses, greift sein setgid-Bit auch ohne jede Änderung an `werkbank-bruecke.service`. Die Frage O1 gegen O5 betrifft dann nur den Fall, dass `werkbank-bruecke` selbst eine Rolle braucht. Die Messung L-3 muss das zeigen: `NoNewPrivs` und gid des Modellwegs in einer Sitzung.

**Folgen von O1 (setgid, Brücke ohne `NoNewPrivileges`):**
- `werkbank-bruecke.service` verliert `NoNewPrivileges=yes` und jede Option, die es nach sich zieht (die Liste `referenz.KERN_EINHEIT_NNP_SCHLUESSEL`). Die Härtung der Brücke wird schwächer; das braucht eine Entscheidung des Betreibers.
- Die setgid-Liste bekommt `usr/lib/werkbank/werkbank-bruecke` mit `wb-bruecke`, falls die Brücke selbst Rollenprogramm wird.
- Die Brücke bleibt Benutzereinheit; Entscheidung 4 gilt für sie unverändert. `BindsTo` und `After` zur Kern-Einheit bleiben.

**Folgen von O5 (Brücke als System-Einheit unter der Person):**
- Eine neue System-Einheit, etwa `werkbank-bruecke@<nutzer>.service`, mit `User=<nutzer>` und `Group=wb-bruecke` oder `SupplementaryGroups=wb-bruecke`. `NoNewPrivileges=yes` bleibt; die Gruppe kommt ohne setgid.
- Entscheidung 4 wäre auch für diese Einheit aufgehoben. Das geht über den Entscheid vom 23.11. hinaus und braucht eine eigene Entscheidung.
- `BindsTo=werkbank-kern.service` geht nicht über die Grenze von System- und Nutzer-Manager (hergeleitet). Start und Ende der Brücke brauchen einen anderen Weg.
- `werkbank-pruefen`, `prerm`, `postrm` und die Notiz der Neustarts kennen dann eine System-Einheit mehr. Die Brücke braucht keinen Eintrag in der setgid-Liste.

### Annahmen und die Messung dazu

| Nr | Annahme | Messung |
|---|---|---|
| A2-1 | `dpkg` setzt beim Entpacken die Gruppe einer Datei nach ihrem Namen im Archiv, wenn die Gruppe besteht; der Bau kann `root:wb-<rolle>` mit 2755 ins Archiv schreiben, ohne dass der Bauhost die Gruppe kennt | L-8 (neu): Bau auf dem Bauhost und Installation in einer Wegwerf-VM; `stat` der Datei nach dem Entpacken |
| A2-2 | Socket je Rolle in Ordnern von `systemd-tmpfiles`; `connect` ohne Rollengruppe ergibt `EACCES` | L-2; Form in Zug 3 |
| A2-3 | die setgid-Liste hat heute einen Eintrag (`werkbank-modellweg`) | Zug 3 |
| A2-4 | `SO_PEERCRED` liefert für ein setgid-Rollenprogramm die Rollengruppe als gid | L-1 |
| A2-5 | Der Modellweg läuft ohne `NoNewPrivs`, sein setgid-Bit greift | L-3 |
| A2-6 | Ein setgid-Rollenprogramm ist für die Person nicht anhängbar | L-4 |
| A2-7 | `adduser --system` vergibt uid und gid von 100 bis 999 und lässt ein bestehendes Systemkonto gleicher Form unverändert | AL-15 |

**Ergebnis der Messungen L-1 bis L-8 (gemessen am 04.12.2026).** Umgebung: Wegwerf-VM mit Ubuntu 26.04.1 LTS, Kernel 7.0.0-43,
systemd 259, dpkg 1.23.7, AppArmor-Parser 5.0.2, `ptrace_scope` 1, `suid_dumpable` 2. Die Rollenprogramme waren statisch gebaute
Testprogramme mit `root:wb-<rolle>` und 2755. Die Person war ein Konto ohne Rollengruppe. Der Halter war eine Attrappe unter
`wb-halter`, die `SO_PEERCRED`, `SO_PEERGROUPS` und `SO_PEERSEC` meldet. Befehle und Ausgaben liegen in der Ablage der Messung
außerhalb des Repositorys.

- **L-1 (A2-4): hält.** `SO_PEERCRED` liefert für ein setgid-Rollenprogramm die effektive gid der Rolle; die reale gid der Person
  erscheint nicht. `SO_PEERGROUPS` enthält nur die Ergänzungsgruppen, nie die effektive gid. Die Rolle wird also aus `gid` gelesen.
  Gegenproben: Ein Programm ohne setgid und eine Kopie im Heim der Person mit `chmod 2755` tragen die gid der Person;
  `chgrp wb-<rolle>` an der Kopie ergibt `Operation not permitted`.
- **L-2 (A2-2): hält nur in der Form V2.** Ohne Rollengruppe ergibt `connect` in jeder Form `EACCES`. Mit Ordner 0750 und Socket
  0660 scheitert auch das echte Rollenprogramm, weil das Socket der Gruppe `wb-halter` gehört. Mit Ordner 2750 und Socket 0660
  (Gruppe geerbt) gelingt die eigene Rolle, und eine fremde Rolle erhält `EACCES`. Nach einem Neustart legt
  `systemd-tmpfiles-setup.service` die Ordner mit 2750 an, ohne weiteren Aufruf. Pflichtfall in der VM: dieser Neustartfall.
  Nachtrag 17.12.2026: Die Form ist jetzt Ordner 2710 (oben, A2-2). Die Messung L-2 lief mit 2750; für 2710 ist sie unter
  Linux im Test `messung_setgid_gibt_dem_socket_die_gruppe_des_ordners` von `peerkanal` wiederholt (setgid gibt dem Socket
  die Gruppe des Ordners). Der Neustartfall mit 2710 ist nicht gemessen; er bleibt Pflichtfall in der VM.
- **L-3 (A2-5): hält.** Ohne `NoNewPrivs` greift das setgid-Bit (`Gid: <person> <rolle> <rolle> <rolle>`, `AT_SECURE` 1), in
  einer System-Einheit wie im Benutzer-Manager. Unter `NoNewPrivileges=yes` greift es nicht, und das vererbt sich auf Kinder.
  Grenze: gemessen mit `systemd-run`-Einheiten derselben Eigenschaft, nicht mit `werkbank-kern.service` und
  `werkbank-bruecke.service`.
- **L-4 (A2-6): hält.** Die Person kann ein laufendes setgid-Rollenprogramm nicht anhängen: `PTRACE_ATTACH` und `PTRACE_SEIZE`
  ergeben `EPERM`; `/proc/<pid>/mem`, `environ`, `maps`, `auxv` und `exe` ergeben `EACCES`. Die Sperre kommt vom Kernel
  (dumpable 2), nicht von Yama. Zwei Grenzen: `kill` bleibt möglich, die Person kann das Programm also beenden. Unter
  `PTRACE_TRACEME` wendet der Kernel das setgid-Bit nicht an, die Rolle entsteht dann nie.
- **L-5: hält.** `wb-halter` liest `/proc/<pid>/cgroup` eines Prozesses der Person. Die Person verschiebt sich in eine
  Einheit ihres Benutzer-Managers, nicht in eine System-Einheit (`Permission denied`). Eine Benutzereinheit ist darum kein
  stabiles Rollenmerkmal gegen die Person.
- **L-6: Der Wechsel gelingt, aber das Label ist gestapelt.** Ein Prozess ohne Profil wechselt per `changeprofile` in ein geladenes
  Rollenprofil; der Halter sieht dann `unconfined//&<profil>` oder `<profil>//&unconfined`, nicht das Label eines angehängten
  Programms. Regel (Entscheid des Orchestrators, 04.12.2026): Der Rollenwechsel gilt nur bei genauem und vollständigem Vergleich des
  Labels. Ein gestapeltes Label ist kein Erfolg der Prüfung, sondern ein eigener Fall.
- **L-7: hält.** `PIDFD_GET_INFO` liefert unter fremder uid die Kennung der cgroup (den Inode des cgroup-Ordners). Sie ändert sich,
  wenn die Person den Prozess verschiebt.
- **L-8 (A2-1): hält, mit Falle.** Besteht die Gruppe, gewinnt beim Entpacken die gid des Systems, nicht die des Archivs. Fehlt
  sie, setzt `dpkg` die gid des Archivs, ohne Warnung und mit Rückgabe 0, und das Bit 2755 bleibt. Legt `preinst` die Gruppe vor
  dem Entpacken an, stimmen Gruppe und Bit; eine zweite Installation ändert nichts. Folgen: die beiden Pflichten bei der
  setgid-Liste (oben).

### Außentests Schritt II

| Nr | Ausgangslage | Handlung | Erwartet | Gemessen |
|---|---|---|---|---|
| AL-15 | frische VM Ubuntu 26.04.1 | Installation; `getent passwd wb-halter`, `getent group` je Gruppe; Gegenprobe mit einem Konto `wb-halter` mit Shell `/bin/bash` | Konto und vier Gruppen wie in „Konto und Gruppen“; Gegenprobe: `preinst` Code 24, `getent` unverändert | Zeilen von `getent`, Rückgaben |
| AL-16 | VM mit Paket Schritt I und `anmeldung.copilot` (Marke statt Token) | Update auf Schritt II; danach mit einer Störung (Ziel schreibgeschützt) wiederholen | Datei unter `/var/lib/wb-halter/geheim` (0600, `wb-halter`), Heim ohne Ablage; mit Störung: Quelle unverändert, Journal Code 21 | Listen der Ablagen, Modi, Journalzeilen |
| AL-17 | VM mit Paket Schritt II und einer zweiten Partition (Loop-Gerät, eigener Einhängepunkt; Ablauf im Absatz „AL-17 im Einzelnen“) | `apt remove`, dann `apt purge`; Gegenprobe A: vor `purge` eine Datei mit der uid von `wb-halter` auf dem Wurzel-Dateisystem unter `/srv/beispiel`; Gegenprobe B: die Datei auf der zweiten Partition; Gegenprobe C: die zweite Partition mit einem Typ, der in keiner Liste steht | nach `remove` bleiben Ablage, Konto, Gruppen; nach `purge` nichts; Gegenproben A bis C: Konto und Gruppen bleiben, Journal Code 23; mit einem Bau, dessen `purge` nur `find / -xdev` nutzt, löscht B das Konto (das ist der Fehler, den der Test aufdecken muss) | Listen, `getent`, Journalzeilen, `findmnt`-Ausgabe |
| AL-18 | VM mit Paket Schritt II | `stat` der Rollenprogramme; Prozess der Person ohne Rollenprogramm verbindet den Socket | nur die Pfade der setgid-Liste tragen 2755 mit ihrer Gruppe; `connect` scheitert | `stat`, Rückgabe |

**AL-17 im Einzelnen** (Text für den Außentest; der Vertrag führt nichts aus). Die VM ist eine Wegwerf-VM; das Loop-Gerät und der Einhängepunkt entstehen nur dort.
1. Vor dem Test: `truncate -s 64M /var/tmp/beispiel-daten.img`, `mkfs.ext4 -q /var/tmp/beispiel-daten.img`, `mkdir -p /srv/beispiel/daten`, `mount -o loop /var/tmp/beispiel-daten.img /srv/beispiel/daten`. `findmnt /srv/beispiel/daten` nennt `ext4` und ein `/dev/loop*`-Gerät.
2. Grundlauf: `apt remove werkbank` (Ablage, Konto, Gruppen bleiben), dann `apt purge werkbank`. Erwartet: `getent passwd wb-halter` und `getent group` je Gruppe sind leer, das Journal hat keine Zeile mit Code 23.
3. Gegenprobe A (Wurzel): vor `purge` `touch /srv/beispiel/wurzel-rest.txt` und `chown wb-halter /srv/beispiel/wurzel-rest.txt` (eine Datei auf dem Wurzel-Dateisystem, außerhalb des Einhängepunkts). Erwartet: Konto und Gruppen bleiben, Journal Code 23.
4. Gegenprobe B (zweite Partition): vor `purge` `touch /srv/beispiel/daten/bericht.txt` und `chown wb-halter /srv/beispiel/daten/bericht.txt`. Erwartet: Konto und Gruppen bleiben, Journal Code 23, die Datei bleibt unberührt. **Diese Probe trennt die neue von der alten Regel:** Ein `purge`, das nur `find / -xdev` nutzt, findet die Datei nicht, löscht Konto und Gruppen, und die uid erbt die Datei beim nächsten Konto (Fall `entfernen-konto-mount-rest-zweite-partition-nur-wurzel-geloescht`).
5. Gegenprobe C (unbekannter Typ): die zweite Partition mit `mkfs.minix` statt `mkfs.ext4` anlegen und einhängen; kein Rest, keine Datei. Erwartet: Konto und Gruppen bleiben, Journal Code 23 (der Typ `minix` steht in keiner Liste).
6. Ein nicht lesbarer Punkt lässt sich in der VM kaum erzeugen (`root` liest jedes Dateisystem); ihn belegen nur die Fälle `mount-nicht-lesbar-*`.
7. Nach dem Test: `umount /srv/beispiel/daten`, die Image-Datei und die VM verwerfen.

## Teil A3: Linux-Paket, Schreibhelfer der Firmenvorgabe unter dem Systemnutzer `werkbank-vorgabe` (Nachtrag 27.11.2026, Entwurf)

**Entscheid des Orchestrators (27.11.2026):** Eine Änderung eines Admins an der Firmenvorgabe schreibt ein kleiner Helfer mit eigenem
Systemnutzer, wie beim Halter. Er ist nicht root und startet über einen systemd-Socket. Er kann genau eine Sache: die Firmenvorgabe
atomar ganz ersetzen. Vorher prüft er über `SO_PEERCRED`, ob der Partner Admin ist, gegen die gerade gültige Datei. Der Dienst des
Nutzers reicht die Änderung nur weiter und schreibt nie selbst. Protokoll, Prüfreihenfolge und Codes legt
`rust/spec/regelebenen/README.md`, Abschnitt 15.12, fest; dieser Teil legt Konto, Einheiten, Orte, Rechte, Erstausstattung und
Entfernen fest. Entscheidung 4 aus Teil A („kein Konto, keine Gruppe“) ist damit auch für das Konto `werkbank-vorgabe` und seine
Hauptgruppe aufgehoben.

**Was gemessen ist:** nur eine Voraussetzung. Am 27.11.2026 am Mac: In einem Ordner mit Modus `0555` scheitern
`open(O_CREAT|O_EXCL)` und `rename` mit errno 13 (`EACCES`), auch für den Eigentümer der Datei. Jede andere Aussage über Kernel,
`dpkg`, `adduser` und systemd ist hergeleitet; die Annahmen stehen am Ende mit ihrer Messung.

### Entscheidungen in Teil A3

1. **Name.** Konto und Hauptgruppe heißen `werkbank-vorgabe`, ohne die alte Bedeutung der Namen `wb-*` (Team-Issue #11).
2. **Ein Systemkonto, keine Rollengruppe.** `werkbank-vorgabe` mit eigener Hauptgruppe, Heim `/nonexistent`, Shell
   `/usr/sbin/nologin`, uid im Bereich der Systemkonten. Kein Konto ist Mitglied der Gruppe. Die Admins stehen nur in der
   Kontenliste der Firmenvorgabe; eine Gruppe der Admins gäbe es als zweite Quelle, und die ist verboten (regelebenen 15.2).
3. **System-Einheiten** `werkbank-vorgabe.socket` und `werkbank-vorgabe.service`. Nur der Socket lauscht; der Helfer bindet nie
   selbst und startet erst bei der ersten Verbindung.
4. **Ordner des Helfers unter root-eigenen Eltern** (Entscheid des Orchestrators, 27.11.2026; schließt OPEN 33 a). `/etc/werkbank/vorgabe/`
   gehört `werkbank-vorgabe` mit Modus `0755`. Alle Eltern ab `/etc/werkbank` gehören root und haben nicht `& 022`. Der Ordner hat
   kein Schreibrecht für eine Gruppe, und der Helfer hat kein `CAP_DAC_OVERRIDE`. Grund (gemessen, oben): In einem Ordner mit Modus
   `0555` scheitern `open(O_CREAT|O_EXCL)` und `rename` mit errno 13, auch für den Eigentümer der Datei. In einem root-eigenen
   Ordner könnte der Helfer also weder die Temp-Datei anlegen noch umbenennen.
5. **Die IT pflegt die Datei weiter mit `sudo`.** Danach setzt sie Eigentümer und Modus zurück (regelebenen OPEN 27). Den Weg nennt
   der Abschnitt „Anleitung für die IT: die Firmenvorgabe von Hand ändern“.
6. Teil A gilt weiter, soweit dieser Teil nichts anderes sagt. Teil A3 hängt nicht an Teil A2; das deb kann ihn mit Schritt I oder
   Schritt II tragen (OPEN 33 e).
7. **Erster Admin** (Entscheid des Orchestrators, 27.11.2026; schließt OPEN 33 b). `postinst` trägt das installierende Konto als ersten
   Admin ein, nur wenn noch keine Firmenvorgabe da ist. Eine vorhandene Firmenvorgabe ändert `postinst` nie. Grund: Wer `sudo` hat,
   kann die Datei ohnehin direkt ändern; der Eintrag gibt ihm keine neue Macht. Ablauf und Prüfpunkte stehen unter „Erster Admin“.

### Orte und Rechte

| Pfad | Art | Eigentümer | Modus | Wer legt an |
|---|---|---|---|---|
| `/usr/lib/werkbank/werkbank-vorgabe` | `dienst` | `root:root` | `0755` | Archiv, Quelle `bin:vorgabe:werkbank-vorgabe` |
| `/usr/lib/systemd/system/werkbank-vorgabe.socket` | `daten` | `root:root` | `0644` | Archiv, Quelle `datei:paket/ubuntu-26.04-x64/werkbank-vorgabe.socket` |
| `/usr/lib/systemd/system/werkbank-vorgabe.service` | `daten` | `root:root` | `0644` | Archiv, Quelle `datei:paket/ubuntu-26.04-x64/werkbank-vorgabe.service` |
| `/usr/share/werkbank/vorgabe/firmenvorgabe.json` | `daten` | `root:root` | `0644` | Archiv, Vorlage der Erstausstattung |
| `/etc/werkbank/` | Ordner | `root:root` | `0755` | Teil A |
| `/etc/werkbank/vorgabe/` | Ordner | `werkbank-vorgabe:werkbank-vorgabe` | `0755` | `postinst`, nie das Archiv |
| `/etc/werkbank/vorgabe/firmenvorgabe.json` | Datei | `werkbank-vorgabe:werkbank-vorgabe` | `0644` | `postinst` (Erstausstattung), danach Helfer oder IT |
| `/run/werkbank-vorgabe/` | Ordner | `root:root` | `0755` | systemd (`DirectoryMode=` der Socket-Einheit) |
| `/run/werkbank-vorgabe/vorgabe.sock` | Socket | `root:root` | `0666` | systemd |

- Jeder Eintrag des Archivs bleibt `root:root`; Stufe 9 der Gegenprobe ändert sich nicht. Ordner und Datei unter `/etc/werkbank/vorgabe/`
  stehen nicht im Archiv, denn ihr Eigentümer besteht erst nach `preinst`, und ein Update darf die Datei nie ersetzen.
- **Nachtrag zu `0666` (Entscheid des Orchestrators, 01.12.2026, Fund H1 der Prüfrunde): geprüft, bleibt.** Ein Modus `0660` mit einer
  Admin-Gruppe bräche einen Admin-Weg: Ein Admin trägt einen neuen Admin über den Helfer in `admins` ein, der Helfer läuft ohne
  Fähigkeiten und kann keine Gruppe ändern, also erreichte der neue Admin den Socket erst nach einer Gruppenänderung durch root und
  einer neuen Anmeldung. Außerdem wäre die Gruppe die verbotene zweite Quelle der Admins (Entscheidung 2). Die Nebenwirkung, dass jeder
  lokale Nutzer an `firmenvorgabe.partner_nicht_admin` erkennt, ob er Admin ist, verrät nichts Neues: `firmenvorgabe.json` hat den
  Modus `0644`, die Liste `admins` ist für jeden lokalen Nutzer lesbar. Test: `rust/paket/test_bau.py`, `test_h1_*`.
- **Warum der Socket `0666` hat:** Der Dienst jedes Nutzers muss ihn erreichen (DI2: der Dienst läuft unter dem Konto des Nutzers).
  Eine Gruppe der Admins schiede aus (Entscheidung 2). Die Grenze ist die Prüfung des Partners im Helfer (regelebenen 15.12, H1 bis H5),
  nicht das Recht am Socket. Ein Nutzer, der kein Admin ist, bekommt `firmenvorgabe.partner_nicht_admin`, bevor der Helfer ein Byte
  der Anfrage liest.
- **`/etc/werkbank/vorgabe.json` ist eine andere Datei.** Sie ist die Vorgabe der Netzziele nach Vertrag 2 (`root:root`, `0644`),
  die nur root schreibt: `postinst` bei jedem `configure` atomar aus dem Erststart-Profil (Schritt 2d über `werkbank-gateway erneuern`,
  Abschnitt „vorgabe.json“) und der Admin mit `sudo werkbank-gateway setzen` für Ziel und Modell der Route `lokal` (Abschnitt
  „werkbank-gateway“). Gegen sie prüft `lauf` die Routentabelle
  (Konstante `VORGABE_PFAD` im Modul `ziele::vorgabe` von `lauf`, nur root als Eigentümer). Sie bleibt root-eigen. Der Helfer schreibt nur
  `/etc/werkbank/vorgabe/firmenvorgabe.json`; `ReadWritePaths=` nennt nur seinen Ordner, also kann er `vorgabe.json` nicht ändern
  (regelebenen 15.12.4). alt: „die `postinst` bei jedem `configure` atomar aus dem Erststart-Profil neu schreibt und gegen die `lauf`
  die Routentabelle prüft“ (nannte `werkbank-gateway` nicht als Schreiber, anders als die Abschnitte „vorgabe.json“ und
  „werkbank-gateway“).
- Der Ordner des Dienstes wird nie in einen Einschluss gebunden (Vertrag `einschluss`); `/run/werkbank-vorgabe/` ebenso nicht. Der Helfer
  prüft trotzdem die Cgroup des Partners (H2).

### Anleitung für die IT: die Firmenvorgabe von Hand ändern (Entscheid des Orchestrators, 04.12.2026)

Die Anleitung des Pakets für die IT enthält diesen Weg (Entscheidung 5; regelebenen OPEN 27). Der gewöhnliche Weg bleibt der Helfer:
Ein Admin ändert die Firmenvorgabe über die Werkbank, und der Helfer schreibt die Datei. Der Weg von Hand ist für die IT mit `sudo`.

1. Die IT schreibt die neue Fassung in eine eigene Datei außerhalb von `/etc/werkbank/vorgabe/`.
2. Sie setzt die Datei mit genau dieser Zeile ein:
   `sudo install -o werkbank-vorgabe -g werkbank-vorgabe -m 0644 <neue Datei> /etc/werkbank/vorgabe/firmenvorgabe.json`.
   Danach gehört die Datei dem Helfernutzer, und der Helfer schreibt wieder.
3. Ordner und Eltern bleiben, wie sie sind: `/etc/werkbank/vorgabe/` gehört `werkbank-vorgabe` mit `0755`, alle Eltern bis `/`
   gehören root ohne `& 022` (Abschnitt „Orte und Rechte“).

Was gilt, wenn die IT Schritt 2 auslässt, etwa nach einer Änderung mit `sudo` direkt an der Datei:
- **Die Datei gehört root.** Der Leser (Dienst und „Lauf starten“, Crate `vorgabe-leser`) nimmt sie an, wenn Art und Modus stimmen
  (`vorgabe::h3_leser`: Eigentümer root oder `werkbank-vorgabe`). Der Helfer lehnt jede Änderung eines Admins mit
  `firmenvorgabe.datei_unsicher` ab (`vorgabe::h3`), bis die IT Eigentümer und Modus zurücksetzt, etwa mit der Zeile aus Schritt 2.
  Grund für die Annahme durch den Leser: root steht ohnehin über jeder Prüfung der Maschine, und die IT legt die Datei oft als root an.
- **Jeder andere Fehler bleibt unsicher.** Ein anderer Eigentümer als root oder `werkbank-vorgabe`, ein Verweis statt einer Datei
  oder ein Modus mit Schreibrecht für Gruppe oder andere (`& 022`) ergibt beim Leser `firmenvorgabe.datei_unsicher`. Dasselbe gilt
  für einen geänderten Ordner oder Elternordner. Dann nimmt weder der Dienst noch „Lauf starten“ die Datei an
  (regelebenen 15.12.3, Stufe H3).
- **Wann die Änderung wirkt:** Der Dienst liest die Firmenvorgabe bei seinem Start. Neuladen heißt im Pilot Neustart des Dienstes
  (Vertrag `dienst`, DI-E2 „Firmenvorgabe beim Start, Sperre und Neuladen“).

### Anleitung für die IT: die Policy-Vorlage für copilot setzen (Vertrag `gate`, Abschnitt 10; A67; Entscheid des Orchestrators, 04.12.2026)

Das Paket liefert die Vorlage des Policy-Hooks für copilot als `daten` und installiert sie nie (A67, Option
„Policy-Hook-Vorlage“, Vorgabe „nicht installiert“). Nach einer frischen Installation ist der Policy-Ordner leer (Fall G-19). Die
Vorlage wirkt für jede Nutzung von copilot auf dem Rechner, auch außerhalb der Werkbank. Die Anleitung des Pakets für die IT enthält
diesen Weg.

**Ubuntu.** Die Vorlage liegt unter `/usr/share/werkbank/vorlage/copilot-policy-wb-gate.json`.

1. Die IT legt die Ordner an oder setzt sie zurück: `sudo install -d -o root -g root -m 0755 /etc/github-copilot /etc/github-copilot/policy.d`.
2. Sie setzt die Datei mit genau dieser Zeile ein:
   `sudo install -o root -g root -m 0644 /usr/share/werkbank/vorlage/copilot-policy-wb-gate.json /etc/github-copilot/policy.d/wb-gate.json`.
3. Sie prüft den Ordner: `/usr/lib/werkbank/werkbank-gate pruefen --harness copilot --ordner /etc/github-copilot/policy.d`. Erwartet
   sind rc 0 und die Zeile `vollstaendig: sessionStart, preToolUse, postToolUse` (Vertrag `gate`, Abschnitt 7).

Datei `root:root` mit `0644`, Ordner `root:root` mit `0755`. Kein anderer Nutzer darf die Datei, den Ordner oder einen Elternordner
schreiben.

**Windows.** Die Vorlage liegt unter `%ProgramFiles%\agent-workbench\vorlage\copilot-policy-wb-gate.json`. Ziel ist
`C:\ProgramData\GitHub\Copilot\policy.d\`. Die ACL ist Pflicht: Ordner und Datei sind nur für SYSTEM und Administratoren schreibbar.
Benutzer erben keine schreibenden Rechte. Grund, gemessen am 04.12.2026 (Messung M2, copilot 1.0.116): copilot prüft keine
ACL. Es lädt auch Dateien, die normale Benutzer schreiben oder besitzen. Unter Windows schützt nur die ACL des Ordners.

1. Die IT legt die Ordner in einer Eingabeaufforderung als Administrator an, falls sie fehlen:
   `mkdir "C:\ProgramData\GitHub\Copilot\policy.d"`.
2. Sie setzt Eigentümer und ACL für `C:\ProgramData\GitHub`, `C:\ProgramData\GitHub\Copilot` und
   `C:\ProgramData\GitHub\Copilot\policy.d`, je mit diesen zwei Zeilen:
   `icacls "<ordner>" /setowner *S-1-5-32-544` und
   `icacls "<ordner>" /inheritance:r /grant:r *S-1-5-18:(OI)(CI)F *S-1-5-32-544:(OI)(CI)F *S-1-5-32-545:(OI)(CI)RX`.
   Danach haben SYSTEM (`S-1-5-18`) und Administratoren (`S-1-5-32-544`) Vollzugriff, Benutzer (`S-1-5-32-545`) nur Lesen und
   Ausführen. Es gibt keinen Eintrag für `CREATOR OWNER` und keine geerbten Rechte aus `C:\ProgramData`.
3. Sie kopiert die Datei: `copy "%ProgramFiles%\agent-workbench\vorlage\copilot-policy-wb-gate.json" "C:\ProgramData\GitHub\Copilot\policy.d\wb-gate.json"`.
   Die Datei erbt die ACL aus Schritt 2. Danach: `icacls "C:\ProgramData\GitHub\Copilot\policy.d\wb-gate.json" /setowner *S-1-5-32-544`.
4. Sie prüft den Ordner: `"%ProgramFiles%\agent-workbench\bin\wb-gate.exe" pruefen --harness copilot --ordner C:\ProgramData\GitHub\Copilot\policy.d`.
   Erwartet sind rc 0 und die Zeile `vollstaendig: sessionStart, preToolUse, postToolUse`. Dazu zeigt
   `icacls "C:\ProgramData\GitHub\Copilot\policy.d"` für Benutzer nur `(RX)`.

Hergeleitet, nicht gemessen: Die Elternordner `GitHub` und `Copilot` bekommen dieselbe ACL und denselben Eigentümer. Der Grund ist die
Vorgabe von `C:\ProgramData`: Ein Benutzer darf dort Ordner anlegen und besitzt sie dann. Hat ein Benutzer `GitHub` oder `Copilot`
vor der IT angelegt, könnte er sonst `policy.d` umbenennen oder ersetzen. Die Zeile `/setowner` nimmt ihm den Besitz. Die Wirkung der
ACL in copilot misst A66 am Firmenlaptop.

**Entfernen.** Die IT löscht zuerst `wb-gate.json` aus dem Policy-Ordner und entfernt danach das Paket. Ein Entfernen des Pakets
entfernt nur die Vorlage unter `/usr/share/werkbank/vorlage/` bzw. im Produktordner, nie die gesetzte Datei im Policy-Ordner: Diese
Datei gehört der IT. Bleibt die Datei, zeigt `exec` auf ein fehlendes Programm. Unter Linux sperrt copilot dann jeden
Werkzeugaufruf (`fail-closed`, `spawn /usr/lib/werkbank/werkbank-gate ENOENT`); copilot läuft weiter, aber ohne Werkzeuge. Gemessen
am 04.12.2026 mit copilot 1.0.116 ohne Konto im Einschluss (Vertrag `gate`, Abschnitt 14). Unter Windows ist das nicht gemessen.
alt: „Die IT löscht `wb-gate.json` aus dem Policy-Ordner. Ein Entfernen des Pakets entfernt die Vorlage unter
`/usr/share/werkbank/vorlage/` bzw. im Produktordner, nie die gesetzte Datei im Policy-Ordner: Diese Datei gehört der IT. Danach
zeigt `exec` auf ein fehlendes Programm. Wie copilot einen Hook behandelt, dessen Programm fehlt, ist nicht gemessen. Die IT
entfernt die Datei darum zusammen mit dem Paket.“

### Anleitung für die IT: bekannte Grenzen im Pilot (Entscheid des Orchestrators, 04.12.2026)

Windows (Entscheid des Orchestrators, 08.12.2026): Die Abbruchgründe einer gescheiterten Installation (Ereignisse 271 und 273 der Quelle
`wb-plattform`) zeigt die Ereignisanzeige ohne Beschreibung, weil die Quelle dann noch nicht oder nicht mehr eingetragen ist; der Text
steht unter den eingefügten Informationen (Properties, erstes Feld). Grund (aus den MSI-Protokollen der Messung in der Windows-VM): die
Ereignisse entstehen vor `WriteRegistryValues` oder nach dem Rollback.

Windows, Upgrade bricht mit Ereignis 271 `ordner.besitzer <pfad>` ab (Entscheid des Orchestrators, 08.12.2026): Die genannte Datei im
Programmordner gehört keinem Administrator. Ein Administrator prüft und entfernt sie und startet das Upgrade neu.

Windows, Upgrade bricht mit Ereignis 271 `ordner.hash <pfad>` ab (Entscheid des Orchestrators, 08.12.2026): Die genannte Datei im
Programmordner ist nicht die des Pakets. Das Paket ersetzt beim Upgrade jede Datei (`REINSTALLMODE=amus`); bleibt eine Datei trotzdem
anders, bricht das Upgrade ab, und zwar vor jeder Änderung an den Rechten, wenn die Datei schon vorher abwich. Ein Administrator prüft die
Datei als möglichen Eingriff und startet das Upgrade neu.

Windows, Upgrade und Leserliste von `halter\` und `halter.json` (Entscheid des Orchestrators, 08.12.2026): Eine ältere Fassung gibt dort
nur dem Halter Lesen. Das Upgrade ergänzt den Dienstteil des Modellwegs als zweiten Leser in `WbEinrichten`, nach `WbOrdnerAngleichen`,
und nur bei genau der alten Liste. Jede andere Liste, etwa ein von Hand ergänzter Leser, bricht das Upgrade mit Ereignis 271 ab; die
Liste bleibt dann unverändert. Ein Administrator stellt die alte oder die neue Liste her (Halter-Vertrag, Abschnitt 2.2a) und startet
das Upgrade neu. Scheitert das Upgrade später, setzt der Rollback die alte Liste wieder. Auch ein Abbruch nach `WbOrdnerAngleichen`
hinterlässt den gemischten Baum im Programmordner (gemessen: 19 Kinder geschützt mit expliziter Liste, kein Rechtezuwachs außer `OW`
Lesen); der Rollback schreibt diese Listen nicht zurück, das nächste Upgrade gleicht sie an. alt: kein Absatz zur Leserliste.

Diese Grenzen gelten für das Pilotpaket. Die Anleitung für die IT führt sie mit, damit die Firma sie vor der Installation kennt. Die
Quelle ist die Liste der bekannten Grenzen im Plan des Pilots; kommt dort eine Zeile hinzu, kommt sie auch hierher.

| Nr. | Grenze im Pilot | Schließt |
|---|---|---|
| PG-1 | Sperrliste, Identitäten und verbotene Trailer sind im Pilot für jedes Konto lesbar; die Trennung kommt mit dem Freigabe-Anker. | Der Freigabe-Anker prüft diese Listen in einem eigenen Dienst; Agenten bekommen dann nur das Urteil, nie die Werte. |
| PG-2 | copilot läuft auf der Laufzeit seines Herstellers (Nachtrag 10.12.2026, Entscheid des Orchestrators). Das Paket liefert sie nicht, prüft ihre Fassung nicht und hebt sie nicht an; Sicherheitsupdates kommen mit den Updates von copilot. | Nichts im Pilot; die Firma hält copilot aktuell. |
| PG-3 | pi läuft unter Linux auf der Node der Firma (Nachtrag 10.12.2026, Entscheid des Orchestrators; Z3: das Paket liefert keine Node). Liegt sie unter der Mindestfassung ihrer Linie, warnen `postinst` und der Start von pi (alt: „warnt `postinst` (der Start von pi erst mit OPEN 58)“); es sperrt nicht (Abschnitt „Mindestfassung von Node“). | Die Firma spielt die Sicherheitsupdates von Node ein; ein Update des Pakets hebt die Mindestfassungen an. |

### Ebene `firma` (Nachtrag; Entscheid des Orchestrators, 03.12.2026)

**Ort.** Dieselbe Datei `/etc/werkbank/vorgabe/firmenvorgabe.json` ist der Ort der Ebene `firma` von `regelebenen`
(`rust/spec/regelebenen/README.md`, OPEN 1; Feld `werte` in Abschnitt 15.12.6). Es gibt keine zweite Systemdatei. Damit gibt es genau
zwei Systemdateien mit Vorgaben der Firma:

| Datei | Eigentümer | Modus | Schreiber |
|---|---|---|---|
| `/etc/werkbank/vorgabe.json` | `root:root` | `0644` | `postinst` (Schritt 2d) und `werkbank-gateway` (`setzen`, `erneuern`), beide als root |
| `/etc/werkbank/vorgabe/firmenvorgabe.json` | `werkbank-vorgabe:werkbank-vorgabe` | `0644` | der Schreibhelfer; die IT mit `sudo` (Entscheidung 5); `postinst` nur bei der Erstausstattung („Erster Admin“) |

- Der Lader von `regelebenen` und der Schreibhelfer schreiben `vorgabe.json` nie (regelebenen 15.12.4 und OPEN 29). Der Lader wendet
  die Werte der Ebene `firma` nur auf die Arbeitskopie an.
- **Abgleich.** Eigentümer, Modus und Schreiber beider Dateien stehen schon so in der Tabelle „Orte und Rechte“ und in den Abschnitten
  „vorgabe.json“ und „werkbank-gateway“ von Teil A. Abgewichen hat nur der Punkt „`/etc/werkbank/vorgabe.json` ist eine andere Datei“
  oben: Er nannte `werkbank-gateway` nicht als Schreiber. Er ist nachgezogen.
- **Vorlage ohne `werte`.** Die Vorlage der Erstausstattung `/usr/share/werkbank/vorgabe/firmenvorgabe.json` bleibt
  `{"admins": [], "leseklassen": []}`, ohne das Feld `werte`. Quelle ist `rust/paket/ubuntu-26.04-x64/firmenvorgabe.json`, geliefert über
  die Zeile `daten usr/share/werkbank/vorgabe/firmenvorgabe.json` der Positivliste `rust/paket/ubuntu-26.04-x64/lieferumfang.txt`.
  `postinst` nimmt nur genau diese Vorlage an (Block `# --- firmenvorgabe begin/end`); eine Vorlage mit `werte` ergäbe keine Datei und
  Code 26. `rust/paket/bau.py` nennt die Datei nicht beim Namen und liefert sie nur über die Positivliste. Im Pilot ändert nur die IT
  mit `sudo` einen Wert der Ebene `firma` außer `leseklassen` (regelebenen OPEN 32).
- **Falsche Rechte oder keine Datei.** Hat die Firmenvorgabe falsche Rechte (regelebenen 15.12.3, H3), lädt der Lader nichts aus ihr.
  Kommt `effort` oder eine Option des Pilots aus ihr, endet der Start mit `lauf.vorgabe_unsicher`. Fehlt sie, gibt es keine Admins und
  keine `leseklassen`, und kein Effort ist wählbar. Die Regeln gehören den Eigentümern: `regelebenen` Abschnitt 15.12.4 und „Lauf
  starten“ Schritt 4b (Vertrag 2, `rust/spec/einstellungen/README.md`, Punkt „Werte der Admins“). Das Paket legt nur Orte und Rechte fest.
- Windows: Teil B, Abschnitt „Installation und Orte“, Zeile `admin\`. macOS: Teil C, Abschnitt „Bestandteile“.

### Konto und Gruppe (`preinst`)

`preinst` (`install` und `upgrade`) legt das Konto vor dem Entpacken an, wie Teil A2 („Konto und Gruppen“):

1. Besteht `werkbank-vorgabe` als Konto oder Gruppe schon, prüft `preinst` die Form: uid und gid von 100 bis 999, Hauptgruppe
   `werkbank-vorgabe`, Heim `/nonexistent`, Shell `/usr/sbin/nologin`, Gruppe ohne Mitglieder. Weicht eine ab, endet `preinst` mit dem
   **festen Code 25** und ändert nichts (fail closed). Ein fremdes Konto dieses Namens wird nie übernommen.
2. Fehlt es, legt `preinst` es an: `adduser --system --group --no-create-home --home /nonexistent --shell /usr/sbin/nologin
   werkbank-vorgabe`. Bestehendes in richtiger Form bleibt unverändert.
3. Kein anderes Konto und keine andere Gruppe ändert sich.

### Die Einheiten

`werkbank-vorgabe.socket`:

```ini
[Unit]
Description=Werkbank: Schreibhelfer der Firmenvorgabe (Socket)

[Socket]
ListenStream=/run/werkbank-vorgabe/vorgabe.sock
SocketUser=root
SocketGroup=root
SocketMode=0666
DirectoryMode=0755
Accept=no
Backlog=8
RemoveOnStop=yes

[Install]
WantedBy=sockets.target
```

`werkbank-vorgabe.service` (ohne `[Install]`; nur der Socket startet ihn):

```ini
[Unit]
Description=Werkbank: Schreibhelfer der Firmenvorgabe
Requires=werkbank-vorgabe.socket
After=werkbank-vorgabe.socket

[Service]
Type=simple
ExecStart=/usr/lib/werkbank/werkbank-vorgabe
User=werkbank-vorgabe
Group=werkbank-vorgabe
UMask=0077
Restart=on-failure
RestartPreventExitStatus=64 78
NoNewPrivileges=yes
CapabilityBoundingSet=
AmbientCapabilities=
ProtectSystem=strict
ReadWritePaths=/etc/werkbank/vorgabe
ProtectHome=yes
PrivateTmp=yes
PrivateDevices=yes
PrivateNetwork=yes
IPAddressDeny=any
RestrictAddressFamilies=AF_UNIX
ProtectKernelTunables=yes
ProtectKernelModules=yes
ProtectKernelLogs=yes
ProtectControlGroups=yes
ProtectClock=yes
ProtectHostname=yes
RestrictNamespaces=yes
RestrictRealtime=yes
RestrictSUIDSGID=yes
LockPersonality=yes
MemoryDenyWriteExecute=yes
SystemCallArchitectures=native
SystemCallFilter=@system-service
SystemCallFilter=~@privileged @resources
RemoveIPC=yes
```

- Härtung wie beim Halter (Teil A2, „Die Einheit `wb-halter.service`“) und dazu ohne Netz: Der Helfer braucht nur den geerbten
  Unix-Socket und den einen Ordner. Er startet nichts. Kein `SupplementaryGroups=`, keine Zeile `Environment`, `EnvironmentFile` oder
  `PassEnvironment`. Den Socket bekommt er über `sd_listen_fds` (Variable `LISTEN_FDS` von systemd).
- `ProtectProc=` bleibt auf der Vorgabe: Der Helfer liest `/proc/<pid>/cgroup` des Partners (H2). Mit `ProtectProc=invisible` sähe er
  fremde Prozesse nicht, und H2 lehnte jeden ab (Annahme A3-3).
- `Accept=no`: Ein Prozess nimmt eine Verbindung nach der anderen an. So laufen zwei Anfragen nie gleichzeitig (regelebenen 15.12.2).
- Exitcodes des Helfers: 0 nach SIGTERM, 64 bei einem Aufruf mit Argumenten, 78 ohne geerbten Socket oder mit mehr als einem. Jede
  Ablehnung einer Anfrage ist eine Antwort mit Code, kein Ende des Prozesses.

### Erstausstattung (`postinst configure`)

Der Schritt läuft bei jedem `configure` und ist wiederholbar. Reihenfolge:

1. **Ordner.** Fehlt `/etc/werkbank/vorgabe/`, legt `postinst` ihn mit `mkdir` (Modus `0700`) an, setzt `chown
   werkbank-vorgabe:werkbank-vorgabe` und dann `chmod 0755`. Besteht er, prüft `postinst` ihn mit `lstat`: ein Ordner, kein Verweis,
   Eigentümer `werkbank-vorgabe`, Modus `0755`. Weicht er ab, ändert `postinst` nichts und schreibt die feste Journalzeile
   `werkbank: Ordner der Firmenvorgabe in fremder Form, Code 26` (ohne Pfad). Die Installation bricht nicht ab (Entscheidung 7 aus
   Teil A); der Helfer lehnt dann mit `firmenvorgabe.datei_unsicher` ab, also fail closed.
2. **Datei mit dem ersten Admin, nur wenn sie fehlt.** Den Schritt legt der Abschnitt „Erster Admin“ fest. Er läuft nur, wenn
   Schritt 1 den Ordner in der richtigen Form hat. Code 26 aus Schritt 1 überspringt ihn.
3. **Einheiten.** `systemctl daemon-reload`, dann `systemctl enable --now werkbank-vorgabe.socket`. Der Dienst des Helfers startet
   erst bei der ersten Verbindung.

Die Vorlage im Archiv ist `{"admins": [], "leseklassen": []}` (JSON mit sortierten Schlüsseln, Einzug 1, ein Zeilenende).
`postinst` schreibt sie nie unverändert, sondern immer mit genau einem Konto in `admins`. Mit leerer `leseklassen` liest niemand
(regelebenen 15.11).

### Erster Admin (`postinst configure`, Schritt 2; Entscheid des Orchestrators, 27.11.2026)

**Regel.** `postinst` legt die Firmenvorgabe nur an, wenn unter dem Namen `firmenvorgabe.json` im Ordner des Helfers kein Eintrag
besteht (`lstat` meldet `ENOENT`). Dann trägt sie genau ein Konto in `admins`: das installierende Konto. Besteht der Eintrag in
irgendeiner Form, ändert `postinst` ihn nie: weder Inhalt noch Eigentümer noch Modus. Das gilt bei der Erstinstallation, bei jedem
Upgrade, bei `dpkg-reconfigure` und für eine Datei, die die IT vor der Installation abgelegt hat. `postinst` liest und prüft den
Inhalt einer vorhandenen Datei nicht. Ist sie ungültig, bleibt sie unverändert; der Ladefehler bleibt fail closed (Dienst: kein Tor;
Helfer: `firmenvorgabe.ladefehler`, regelebenen 15.12.3, H4).

**Grund.** Wer `postinst` startet, hat root. Er kann die Datei ohnehin direkt schreiben. Der Eintrag gibt ihm also keine neue Macht.
Er erspart der IT nur den ersten Schritt von Hand. Eine vorhandene Vorgabe ist dagegen eine Entscheidung der Firma; ein Paket
überschreibt sie nie.

**Das installierende Konto** bestimmt `postinst` wie beim Halter (Abschnitt „halter.json“, Schritt 1):

1. `SUDO_USER` nennt einen Namen. `postinst` holt dazu die uid mit `id -u` und dann den Kontonamen aus `passwd` (`getent passwd
   <uid>`, erstes Feld), nie aus der Umgebung.
2. Kein installierendes Konto gibt es, wenn `SUDO_USER` fehlt oder leer ist (etwa `pkexec` oder `apt` als root ohne `sudo`), wenn das
   Konto nicht in `passwd` steht, wenn die uid `0` ist oder wenn der Name nicht die Kontoform hat, die H4 für `admins` verlangt.
   Grund für uid `0`: root braucht keinen Eintrag, um die Datei zu ändern, und ein Admin root wäre ein Konto, unter dem jeder Dienst mit
   root den Helfer ansprechen könnte (hergeleitet).

**Kein installierendes Konto.** `postinst` legt keine Datei an und schreibt die feste Journalzeile
`werkbank: Firmenvorgabe nicht angelegt, kein Konto aus sudo, Code 28` (ohne Name und Pfad). Die Installation bricht nicht ab
(Entscheidung 7 aus Teil A). Bis die IT die Datei pflegt, ist keine Änderung durch einen Admin möglich: Der Helfer lehnt mit
`firmenvorgabe.datei_unsicher` ab (H3, keine reguläre Datei). Gründe für „keine Datei“ statt einer Datei mit leerer Kontenliste:

- Eine leere Kontenliste wäre eine vorhandene Vorgabe. `postinst` änderte sie danach nie, und auch ein späteres
  `sudo dpkg-reconfigure werkbank` trüge keinen ersten Admin mehr ein. Ohne Datei holt genau dieser Aufruf den Eintrag nach.
- Eine Datei ohne Admin ist keine Entscheidung der Firma, sieht aber wie eine aus. Ohne Datei bleibt sichtbar, dass niemand
  entschieden hat (Journalzeile, Code 28).
- Beide Wege geben keine Macht: Mit leerer Kontenliste ist ebenso niemand Admin. Wie der Lader eine fehlende Firmenvorgabe
  behandelt, legt regelebenen 15.12.4 fest (Entscheid des Orchestrators, 27.11.2026; schließt regelebenen OPEN 30): Ohne Datei lädt er
  keine Admins, und `setzen` lehnt jede Änderung eines Admins mit `ebenen.nicht_befugt` ab; die Regeln der Firma gelten weiter.

**Ablauf (atomar, als root).** Nur nach Schritt 1 ohne Code 26 und nur mit installierendem Konto:

1. Inhalt bilden: die Vorlage `/usr/share/werkbank/vorgabe/firmenvorgabe.json` lesen, `admins` auf genau `[<konto>]` setzen und als
   JSON mit sortierten Schlüsseln, Einzug 1 und einem Zeilenende schreiben. Fehlt die Vorlage oder ist sie nicht
   `{"admins": [], "leseklassen": []}`, entsteht keine Datei, und das Journal bekommt Code 26.
2. Den Ordner mit `O_DIRECTORY|O_NOFOLLOW` öffnen und an diesem Griff Form, Eigentümer und Modus aus Schritt 1 wiederholen (`fstat`).
   Jede weitere Handlung läuft relativ zu diesem Griff.
3. Temp-Datei mit zufälligem Namen im selben Ordner anlegen: `O_CREAT|O_EXCL|O_NOFOLLOW`, Modus `0600`. Ganz schreiben, `fsync`.
4. `fchown werkbank-vorgabe:werkbank-vorgabe`, dann `fchmod 0644`. Inhalt mit dem Inhalt aus Punkt 1 vergleichen.
5. Auf `firmenvorgabe.json` bringen, **ohne zu überschreiben**: `renameat2` mit `RENAME_NOREPLACE` oder `linkat` mit danach
   `unlinkat` der Temp-Datei. Beide scheitern mit `EEXIST`, wenn inzwischen eine Datei unter dem Namen liegt; dann bleibt diese
   unverändert (hergeleitet). Ein einfaches `rename` ist verboten, denn es ersetzte eine Datei, die die IT gerade abgelegt hat.
6. `fsync` des Ordners.

Scheitert ein Punkt, entfernt `postinst` die Temp-Datei, ändert sonst nichts und schreibt die Journalzeile mit Code 26. Danach steht
entweder keine Datei oder die vollständige neue Datei mit Eigentümer `werkbank-vorgabe:werkbank-vorgabe` und Modus `0644`, nie ein
Teil. Der Name des Kontos steht nur in der Datei, nie im Journal.

**Lage nach den Fällen.**

| Lage vor `postinst configure` | Ergebnis |
|---|---|
| Erstinstallation mit `sudo` durch ein Konto in Kontoform | Datei mit `admins` genau `[<konto>]`, `leseklassen` leer, `werkbank-vorgabe:werkbank-vorgabe`, `0644` |
| Upgrade mit vorhandener Vorgabe (auch durch ein anderes Konto mit `sudo`) | Datei byte-gleich, Eigentümer und Modus unverändert; kein neues Konto in `admins` |
| Vorab von der IT abgelegte Vorgabe | unverändert, auch wenn sie root gehört. Liegt sie in einem Ordner, den die IT angelegt hat und der root gehört, meldet Schritt 1 Code 26; der Helfer lehnt dann mit `firmenvorgabe.datei_unsicher` ab, bis die IT Eigentümer und Modus nach Abschnitt „Orte und Rechte“ setzt (regelebenen OPEN 27) |
| Kein installierendes Konto | keine Datei, Journal Code 28, `postinst` rc 0 |
| Vorhandene Datei ungültig (kein JSON, keine Kontenliste, ein Verweis) | unverändert; kein Journal von `postinst`; Dienst: Ladefehler, kein Tor; Helfer: `firmenvorgabe.ladefehler` oder bei einem Verweis `firmenvorgabe.datei_unsicher` |

### `remove` und `purge`

- **`remove`:** `prerm` hält `werkbank-vorgabe.socket` und `werkbank-vorgabe.service` an, `postrm remove` schaltet den Socket ab.
  Konto, Gruppe, Ordner und Datei bleiben. Grund: Die Firmenvorgabe ist eine Einstellung der Firma; ein Update über `remove` und
  Installation darf sie nicht verlieren.
- **`purge`:** zusätzlich zu Teil A, in dieser Reihenfolge:
  1. Socket und Dienst anhalten und abschalten; `/run/werkbank-vorgabe` entfernen, falls `RemoveOnStop` ihn nicht entfernt hat.
  2. `/etc/werkbank/vorgabe/firmenvorgabe.json` und jede andere Datei in `/etc/werkbank/vorgabe/` löschen, ohne einem Verweis zu
     folgen; dann den Ordner entfernen. `/etc/werkbank` geht nach Teil A, wenn leer.
  3. **Prüfung auf Rest nach Weg a** wie in Teil A2 („`purge` in Schritt II“, Schritt 3): `find` über jeden durchsuchten
     Einhängepunkt mit der uid und der gid von `werkbank-vorgabe`, dieselbe Ausnahmeliste, dazu `pgrep -u werkbank-vorgabe`. Ohne Rest:
     `deluser --system werkbank-vorgabe`, dann `delgroup --system werkbank-vorgabe`, falls die Gruppe noch besteht.
  4. **Mit Rest:** Konto und Gruppe bleiben, die Reste bleiben unberührt, und das Journal bekommt die feste Zeile
     `werkbank: Konto werkbank-vorgabe bleibt, Code 27`. `purge` bricht nicht ab.

### Feste Codes in Teil A3

| Code | Skript | Wirkung | Text |
|---|---|---|---|
| 25 | `preinst` | Abbruch vor dem Entpacken, nichts geändert | `werkbank: Konto werkbank-vorgabe besteht in fremder Form, Code 25` |
| 26 | `postinst` | kein Abbruch, Journalzeile | `werkbank: Ordner der Firmenvorgabe in fremder Form, Code 26` |
| 27 | `postrm purge` | kein Abbruch, Journalzeile | `werkbank: Konto werkbank-vorgabe bleibt, Code 27` |
| 28 | `postinst` | kein Abbruch, Journalzeile, keine Firmenvorgabe | `werkbank: Firmenvorgabe nicht angelegt, kein Konto aus sudo, Code 28` |

### Prüfpunkte für den Bau

`rust/paket/test_bau.py` (Klasse `Vorgabe`) prüft jeden Punkt an den Blöcken der Skripte gegen `referenz.py` (`vorgabe_konto_code`,
`vorgabe_einheit_code`, `vorgabe_erstausstattung`, `vorgabe_purge`, `vorgabe_block_code`). Fälle in `faelle/` gibt es dafür noch nicht;
V-9 bis V-11 und die echten Rechte unter root misst AL-19 bis AL-22.

**Umsetzung (Projektentscheid, 27.11.2026).** `preinst` trägt den Block `# --- vorgabe-konto begin/end`. `postinst` führt die
Erstausstattung als Schritt 2e vor dem Einschluss (Schritt 3 von Teil A) aus, im Block `# --- firmenvorgabe begin/end`. Die Schritte am
offenen Ordner laufen in `python3 -I` (Abhängigkeit `python3` aus Teil A): `os.open` mit `O_DIRECTORY|O_NOFOLLOW`, die Temp-Datei mit
`O_EXCL|O_NOFOLLOW` relativ zum Griff, `fsync`, `fchown`, `fchmod 0644`, Vergleich mit `pread`, dann `os.link` mit
`follow_symlinks=False` (`linkat` ohne Überschreiben) und `unlink` der Temp-Datei, zuletzt `fsync` des Ordners. Die Prüfung auf Rest von
`purge` steht im Block `# --- vorgabe begin/end` von `postrm`; ihre Typlisten sind `referenz.MOUNT_AUSGENOMMEN` und
`referenz.MOUNT_DURCHSUCHT`. Das Programm `werkbank-vorgabe` baut das Crate `rust/crates/vorgabe-helfer`.

| Nr | Prüfpunkt | Erwartet |
|---|---|---|
| V-1 | Konto nach `preinst` | `werkbank-vorgabe` mit uid und gid von 100 bis 999, Heim `/nonexistent`, Shell `/usr/sbin/nologin`, Gruppe ohne Mitglied |
| V-2 | fremdes Konto `werkbank-vorgabe` (etwa Shell `/bin/bash`) | `preinst` Code 25, kein Konto und keine Gruppe geändert |
| V-3 | Socket-Einheit | genau die Zeilen oben; `SocketMode=0666`, `Accept=no`; kein zweiter `Listen*`-Eintrag |
| V-4 | Dienst-Einheit | `User=werkbank-vorgabe`, kein `SupplementaryGroups=`, `ReadWritePaths=` genau `/etc/werkbank/vorgabe`, `PrivateNetwork=yes`, `RestrictAddressFamilies=AF_UNIX`, leeres `CapabilityBoundingSet=`, kein `[Install]`, kein `Environment*` |
| V-5 | Archiv | jeder Eintrag `root:root`; kein Eintrag unter `etc/werkbank/vorgabe/` |
| V-6 | Erstinstallation mit `SUDO_USER` eines Kontos in Kontoform, ohne Datei | Ordner `werkbank-vorgabe` `0755`; Datei `werkbank-vorgabe:werkbank-vorgabe` `0644`, Inhalt gleich der Referenz mit `admins` genau `[<konto>]` und leerer `leseklassen`; keine Temp-Datei im Ordner; Konto nicht im Journal |
| V-7 | Upgrade mit vorhandener Vorgabe, `SUDO_USER` eines anderen Kontos | Datei byte-gleich, Eigentümer und Modus unverändert, auch wenn sie root gehört; das andere Konto steht nicht in `admins` |
| V-12 | vorab von der IT abgelegte Vorgabe im Ordner des Helfers, danach Erstinstallation mit `SUDO_USER` | Datei byte-gleich, Eigentümer und Modus unverändert; das installierende Konto steht nicht in `admins`; kein Journal Code 28 |
| V-13 | vorab von der IT angelegter Ordner `root:root` mit Vorgabe | Ordner und Datei unverändert, Journal Code 26, `postinst` rc 0 |
| V-14 | kein installierendes Konto: `SUDO_USER` fehlt, ist leer, nennt uid `0`, ein Konto ohne Eintrag in `passwd` oder einen Namen außerhalb der Kontoform | keine Datei, Journal Code 28 ohne Name, `postinst` rc 0; ein späteres `dpkg-reconfigure` mit `SUDO_USER` legt die Datei nach V-6 an |
| V-15 | vorhandene Datei ungültig: kein JSON, `admins` fehlt, ein Verweis auf eine andere Datei | Eintrag byte-gleich und nicht verfolgt (beim Verweis auch das Ziel unverändert); kein Journal von Schritt 2 |
| V-16 | eine Datei erscheint zwischen `lstat` und Punkt 5 (eingeschleust) | die erschienene Datei bleibt byte-gleich; keine Temp-Datei; Journal Code 26 |
| V-17 | Block `# --- firmenvorgabe begin/end` von `postinst` | `test_bau.py` vergleicht ihn mit der Referenz: kein `rename` und kein `mv` ohne Schutz vor dem Überschreiben, kein Lesen von `firmenvorgabe.json`, Konto nur aus `id -u` und `getent passwd` |
| V-8 | Ordner als Verweis oder mit fremdem Eigentümer | nichts geändert, Journal Code 26, `postinst` rc 0 |
| V-9 | `remove` | Konto, Gruppe, Ordner und Datei bleiben; Socket abgeschaltet |
| V-10 | `purge` ohne Rest | Ordner, Datei, Konto und Gruppe weg |
| V-11 | `purge` mit Rest (Datei der uid auf einer zweiten Partition oder ein Prozess) | Konto und Gruppe bleiben, Journal Code 27 |

### Annahmen und die Messung dazu

| Nr | Annahme | Messung |
|---|---|---|
| A3-1 | systemd legt `/run/werkbank-vorgabe/` mit `DirectoryMode=0755` als `root:root` an und den Socket mit `0666` | AL-19 |
| A3-2 | `SO_PEERCRED` am Socket, den systemd übergibt, nennt die uid des verbindenden Prozesses, nicht die von systemd | AL-20 |
| A3-3 | Der Helfer liest `/proc/<pid>/cgroup` eines fremden Partners unter `ProtectProc=` als Vorgabe | AL-20 |
| A3-4 | `getpwnam_r` und `getpwuid_r` funktionieren unter `PrivateNetwork=yes` für lokale Konten; Konten aus LDAP ohne lokalen Zwischenspeicher fallen aus (dann fail closed: kein Admin) | AL-20 |
| A3-5 | `rename` im Ordner des Helfers gelingt unter `ProtectSystem=strict` mit `ReadWritePaths=/etc/werkbank/vorgabe` | AL-21 |

### Außentests Teil A3

| Nr | Ausgangslage | Handlung | Erwartet | Gemessen |
|---|---|---|---|---|
| AL-19 | frische VM Ubuntu 26.04.1 | Installation; `getent passwd werkbank-vorgabe`, `stat` von Ordner, Datei und Socket, `systemctl show werkbank-vorgabe.service` | Werte der Tabelle „Orte und Rechte“; der Dienst läuft erst nach der ersten Verbindung | Zeilen von `getent`, `stat`, `systemctl` |
| AL-20 | VM mit Paket und zwei Nutzern, einer davon in der Kontenliste | jeder Nutzer schickt eine gültige Anfrage; dazu ein Prozess des Admins in der Einheit eines Laufs | Admin: Antwort ohne Code; Nichtadmin: `firmenvorgabe.partner_nicht_admin`; im Lauf: `firmenvorgabe.partner_eingeschlossen`; Datei danach nur einmal geändert | Antworten, sha256 der Datei, Journalzeilen |
| AL-21 | VM mit Paket | Anfrage eines Admins, dann `stat` | Datei `werkbank-vorgabe:werkbank-vorgabe` `0644`, im Ordner keine Temp-Datei | `stat`, `ls -la` |
| AL-22 | VM mit Paket | `apt remove`, dann `apt purge`; Gegenprobe: vor `purge` eine Datei der uid unter `/srv/beispiel` | nach `remove` bleiben Konto und Datei; nach `purge` nichts; Gegenprobe: Konto bleibt, Journal Code 27 | `getent`, Listen, Journalzeilen |

## Teil B: Windows-Paket (MSI), folgt nach dem deb

### Entscheidung: MSI, gebaut mit WiX

Das Windows-Paket ist **eine MSI-Datei** (Windows Installer, `x64`, je Rechner, `ALLUSERS=1`). Es ist nicht MSIX.

Gründe, in dieser Reihenfolge:

1. **Der Halter braucht ein Dienstkonto `NT SERVICE\wb-halter`, der Filterdienst `NT SERVICE\wb-plattform`** (A116, A122). MSI kann Dienste mit virtuellem Konto eintragen. Für MSIX fand die Recherche am 20.11. nur die Konten Local Service, Network Service und Local System (hergeleitet aus der Microsoft-Seite zu `desktop6:Service`); virtuelle Dienstkonten kamen in den Quellen nicht vor. Die Lücke ist ungeprüft.
2. **Der Installer muss Rechte setzen, die ein Paketmanager nicht setzt:** fünf nicht vererbbare ACEs an der Filter-Engine (A122), die Ordnerrechte des Admin-Pfads und den Vorstart (A126). MSI hat dafür Custom Actions, die als SYSTEM laufen; MSIX hat keine.
3. **Dienste in MSIX brauchen die eingeschränkten Fähigkeiten `packagedServices` oder `localSystemServices`.** Beide gelten als eingeschränkt: Sie brauchen eine Freigabe im Store oder stehen nur Microsoft und ausgewählten Partnern offen (Quellen unten).
4. **Firmen verteilen MSI mit jeder Softwareverteilung ohne Sonderweg** (Gruppenrichtlinie, Intune, SCCM, `msiexec /i … /qn`). Das Paketformat des Betreibers ist offen; MSI ist der kleinste gemeinsame Nenner.

**Werkzeuge und Lizenzlage** (Quellenlage 20.11.2026, kein Rechtsgutachten; nur hergeleitet):

| Werkzeug | Aufgabe | Lizenz nach den Quellen | Folge |
|---|---|---|---|
| WiX Toolset **5.0.2** (angeheftet) | baut die MSI aus einer Quelldatei `.wxs` | MS-RL; keine Wartungsgebühr (Abschnitt „Entscheidung zu WiX“ mit Quellen) | die Fassung ist entschieden (Auftrag, Abschnitt unten); der Bau trägt sie in `rust/README.md`, Tabelle der Werkzeuge, ein. |
| `signtool` (Windows SDK) | Authenticode-Signatur der MSI | Teil des Windows SDK; nicht im Paket | läuft nur auf dem Windows-Bauhost |
| `cargo` mit Ziel `x86_64-pc-windows-msvc` und `cargo-xwin` | baut die Programme als Kreuzbau | Abschnitt „Kreuzbau für msvc und C-Laufzeit“ unten | der Bauhost der Programme ist der Linux-Bauhost (Entscheid des Orchestrators, 01.12.2026); alt: „wie im Rust-Gerüst (`rust/README.md`); der Bauhost ist Windows (OPEN 4)“ |

Die Werkzeuge liegen nie im Paket, und **keine Datei aus WiX liegt in der MSI** (Zusage Z12, AT-8). Die Lizenzprüfung der Bibliotheken im Paket bleibt `./gates.sh licenses` (`deny.toml`); die Stückliste unten kommt von dort.

### Entscheidung zu WiX (OPEN 3, entschieden 20.11.2026)

**Auftrag (Projektentscheid):** die neueste Fassung wählen, deren Lizenz und Nutzungsbedingungen zur Lizenzliste in `rust/deny.toml` passen; ausdrücklich prüfen, ob für die Fassung eine Gebühr oder eine Bedingung für die kommerzielle Nutzung der Binärdateien gilt; aus selbst geladenen Seiten, mit Adresse und Datum. Passt keine, die Alternative nennen.

**Die Liste in `rust/deny.toml`:** erlaubt sind `MIT` und `Apache-2.0` (und ihre OR-Formen), dazu `Unicode-3.0` für zwei benannte Crates. Alles andere wird abgelehnt. Das Produkt wird unter Apache-2.0 als Programm ausgeliefert (Kommentar dort).

**Selbst geladene Seiten** (abgerufen am 20.11.2026 laut `date -u`; nur gelesen, ohne Zugangsdaten):

| Adresse | Befund |
|---|---|
| `https://docs.firegiant.com/wix/osmf/` | Der Quelltext bleibt frei, aber Organisationen mit mehr als 10 000 US-Dollar Jahresumsatz „are required to sponsor the wixtoolset GitHub organization“. Die Gebühr kam mit WiX v6 auf; die Pflicht zur Annahme der EULA wird ab v7 erzwungen. |
| `https://raw.githubusercontent.com/wixtoolset/wix/v7.0.1/OSMFEULA.txt` | Die Gebühr gilt für Nutzer, die die Software in umsatzbringenden Tätigkeiten einsetzen und mindestens 10 000 US-Dollar Jahresumsatz haben. „The Fee is not a license fee.“ |
| `https://api.github.com/repos/wixtoolset/wix/releases?per_page=30` | Neueste Fassung `v7.0.1` (2026-10-26); `v7.0.0` (2026-04-06); `v6.0.2` (2025-08-28); `v6.0.0` (2025-04-08, Text der Veröffentlichung: „use of the WiX Toolset requires an Open Source Maintenance Fee“); `v5.0.2` (2024-10-05, ohne Gebührentext); `v4.0.6` (2024-10-05). |
| `https://api.nuget.org/v3-flatcontainer/wixtoolset.sdk/5.0.2/wixtoolset.sdk.nuspec` und `.../7.0.1/...` | 5.0.2: Lizenzausdruck `MS-RL`. 7.0.1: Lizenzdatei `OSMFEULA.txt`. |
| `https://raw.githubusercontent.com/wixtoolset/wix/v5.0.2/LICENSE.TXT` | Microsoft Reciprocal License (MS-RL): Dateien, die Code der Software enthalten, bleiben unter MS-RL mit Quelltext; eigene Dateien dürfen unter beliebigen Bedingungen stehen. |
| `https://crates.io/api/v1/crates/msi` | Crate `msi` 0.11.1, Lizenz MIT, veröffentlicht 2026-10-31 („Read/write Windows Installer (MSI) files“). |

**Befund:** Keine WiX-Fassung steht wörtlich auf der Liste von `deny.toml` (MS-RL ist nicht darauf; v6 und höher tragen dazu die Wartungsgebühr für umsatzbringende Nutzung der Binärdateien). Die Fassungen 6 und 7 scheiden wegen der Gebühr aus. **Entscheidung: WiX 5.0.2**, die neueste Fassung ohne Gebühr (die Gebühr beginnt laut der Seite von FireGiant mit v6). Bedingung, damit MS-RL das Produkt nicht erreicht: WiX ist **nur Bauwerkzeug** (liegt nie im Paket), und die MSI enthält **keine** aus WiX stammende Datei, auch keine Custom-Action-Bibliothek einer WiX-Erweiterung (nur die eigenen Custom Actions, Zusage Z12). Dass `deny.toml` Abhängigkeiten des ausgelieferten Programms regelt und kein Bauwerkzeug, ist unsere Lesart; sie braucht die Bestätigung des Betreibers (OPEN 3).

**Alternative, wenn auch Bauwerkzeuge der Liste folgen müssen:** ein eigener MSI-Schreiber auf dem Crate `msi` (MIT); der Aufwand ist nicht geschätzt (hergeleitet: Dienst-, ACL- und Custom-Action-Tabellen, Kabinettdateien und Signatur wären eigene Arbeit). `wixl` aus `msitools` wurde nicht beurteilt: Die Lizenzdatei war unter der geprüften Adresse nicht zu laden.

### Paketbau (Windows)

#### Der Befehl

```
rust/paket.sh windows [--version <a.b.c>] [--ausgabe <ordner>] [--unsigniert]
```

Ein Befehl baut aus dem Rust-Workspace das Windows-Paket. Die Programme der Positivliste baut der Linux-Bauhost als Kreuzbau mit `cargo-xwin build --release --locked --target x86_64-pc-windows-msvc` (Abschnitt „Kreuzbau für msvc und C-Laufzeit“); ein Windows-Rechner ist für die Programme nicht nötig. Für die Schritte 7 und 8 (MSI mit WiX, Signatur mit `signtool`) bleibt der Ort offen (OPEN 4). alt: „Er läuft auf dem Windows-Bauhost (Git Bash oder WSL ist dort keine Voraussetzung des **Produkts**, wohl aber des Bauskripts; OPEN 4).“ Er arbeitet nur unter `rust/` und schreibt nur nach `--ausgabe` (Vorgabe: der Ordner `paket-ausgabe` unter `rust/`, von git ignoriert).

Schritte in fester Reihenfolge:

| Schritt | Handlung | bei Fehler |
|---|---|---|
| 1 | Werkzeug-Ordner, Toolchain und WiX in der festgelegten Fassung prüfen (wie `gates.sh tools`) | Exit 127 |
| 2 | `cargo-xwin build --release --locked --target x86_64-pc-windows-msvc` ohne eigene `RUSTFLAGS`, also mit dynamischer C-Laufzeit, für die Programme der Positivliste mit dem Ziel msvc; für die Programme mit dem Ziel gnu (Absatz „Ziel je Programm“, heute nur `modellweg`) `cargo build --release --locked --target x86_64-pc-windows-gnu` mit dem Linker `x86_64-w64-mingw32-gcc`, ebenfalls ohne eigene `RUSTFLAGS` (Entscheid des Orchestrators, 05.12.2026) (Abschnitt „Kreuzbau für msvc und C-Laufzeit“; alt: `cargo build --release --locked --target x86_64-pc-windows-msvc`; alt: mit `RUSTFLAGS="-C target-feature=+crt-static"`, aufgehoben mit Option B); **nur** mit den Merkmalen der Positivliste der Merkmale (Abschnitt „Merkmale im Auslieferungsbau“; heute keines), also nie mit `pruefbau`, `ohne_filter`, `geruest`, `attrappe` oder einem Merkmal mit dem Anfang `test`. Die Prüfung `bau.py crt` über die Programme läuft in Schritt 7 vor WiX (Entscheid des Orchestrators, 02.12.2026; alt: „Danach `python3 -I rust/paket/bau.py crt <programm> …` über jedes gebaute Programm“) | Exit 70 (alt: „Exit 70; Exit 65 mit dem Code `crt_ohne_vcruntime`, `crt_fremd_dll`, `crt_ladeflag_fehlt`, `crt_ladeflag_kurz`, `crt_ladeflag_falsch` oder `crt_pe_form`“; die Codes stehen jetzt bei Schritt 7) |
| 2a | `python3 -I rust/paket/bau.py lieferliste --rust rust`: Ausschlussliste und Liste `LocalDumps` gegen die Positivliste (Abschnitt „Ausschlussliste und LocalDumps des Windows-Pakets“) | Exit 65, ein `paket.*`-Code |
| 3 | `./gates.sh licenses` laufen lassen und die SBOM in den Baum legen (`lizenzen/sbom.cdx.json`, aus den CycloneDX-Dateien je Crate zu einer zusammengeführt) | Exit 65 oder der Code des Tors |
| 3a | `./gates.sh advisories-streng` wie im deb (Abschnitt „Prüfung der Bibliotheken auf bekannte Schwachstellen“; alt: keine Prüfung der Advisories im Lieferbau) | Exit 1 oder 127 wie im deb; kein Paket entsteht |
| 4 | Baum stufen: genau die Dateien der Positivliste an ihren Zielen; ein Programm mit dem Ziel gnu aus dem Ordner des gnu-Baus (`--bindir-gnu`, Absatz „Ziel je Programm“) | Exit 65, `paket.quelle_fehlt`, `paket.ziel_unbekannt`, `paket.bindir_gnu_fehlt`, `paket.dienst_fehlt` oder `paket.programm_fehlt` (die drei letzten auch mit `--geruest`; alt: „`paket.quelle_fehlt` oder `paket.ziel_unbekannt`“) |
| 5 | **Gegenprobe des Lieferumfangs** (Abschnitt „Positivliste und Ausschlussliste“) | Exit 65, ein `paket.*`-Code |
| 6 | `manifest.json` schreiben (Abschnitt „Manifest“) und nach diesem Vertrag prüfen | Exit 65, ein `paket.*`-Code |
| 7 | vor WiX `bau.py crt` und die Prüfung auf die Attrappe über jedes eigene Programm des Baums (jede `.exe` der Positivliste mit einer Quelle `bin:`; keine Fremddatei wie `lib/bun/bun.exe`; Abschnitte „Prüfung der Regel“, „Prüfung der Ladeflagge“ und „Keine Attrappe im Lieferbau“; Entscheid des Orchestrators, 02.12.2026); dann MSI mit WiX bauen: Dateien des Baums, Dienste, Custom Actions, das Merge Module der C-Laufzeit aus `rust/paket/windows-x64/merge-module.txt` (unverändert, beide sha256 vor dem Einbinden geprüft; Abschnitt „Kreuzbau für msvc und C-Laufzeit“), `manifest.json` als letzte Datei. alt: „MSI mit WiX bauen: […]“ ohne Prüfung der Programme | Exit 65 mit dem Code `crt_ohne_vcruntime`, `crt_fremd_dll`, `crt_ladeflag_fehlt`, `crt_ladeflag_kurz`, `crt_ladeflag_falsch`, `crt_pe_form`, `crt_ziel_falsch`, `crt_gnu_laufzeit`, `crt_ohne_dynamic_base`, `crt_ohne_nx_compat`, `crt_ohne_high_entropy_va`, `crt_ziel_unbekannt`, `attrappe_im_programm` oder `wxs_dienst_fehlt` (ein Dienst aus `DIENSTE` hat in der Quelldatei nicht genau ein `ServiceInstall`; dann entsteht keine `wb.wxs`) (Präfix `paket.`; die sechs nach `crt_pe_form` seit dem Entscheid des Orchestrators, 05.12.2026), ohne Aufruf von WiX; sonst Exit 70 (alt: „Exit 70“) |
| 8 | ohne `--unsigniert`: MSI mit `signtool` signieren; der Schlüssel liegt nie im Repository und nie im Bauablauf des Produkts, der Pfad steht in der eigenen Konfiguration des Bauhosts | Exit 70 |

Ergebnis in `--ausgabe`: `wb-<version>-windows-x64.msi` und `wb-<version>-windows-x64.manifest.json` (Kopie des Manifests aus der MSI, damit die IT es vor der Installation lesen kann). Ohne `--unsigniert` gilt die MSI als Auslieferung. Mit `--unsigniert` ist sie ein Entwicklungsbau: Der Dateiname endet auf `-unsigniert.msi`, und sie ist **nie** ein Auslieferungsstand.

Bei einem Fehler der Schritte 3 bis 6 schreibt der Befehl auf stderr eine Zeile `<code>: <grund>` (ASCII, höchstens 200 Byte) und danach bis zu 20 Zeilen, die mit zwei Leerzeichen beginnen und je einen Pfad nennen. Bei Erfolg schreibt er auf stdout den Pfad der MSI.

Exitcodes: `0` gebaut und geprüft; `64` Aufruf falsch; `65` Lieferumfang, Stückliste oder Manifest verletzt den Vertrag; `70` Fehler im Bau; `127` Werkzeug fehlt oder hat eine andere Fassung als festgelegt.

#### Installation und Orte

Die Installation läuft mit **einem Befehl**, ohne Eingabe, ohne Netz und ohne WSL, Python und Node (A60, A69, A72):

```
msiexec /i wb-<version>-windows-x64.msi /qn /l*v wb-install.log
```

`msiexec` liefert nur die Codes des Windows Installers (0, 3010, 1603 und weitere). **Einen eigenen Code „Stelle einrichten“ kann `msiexec` nicht liefern** (Entscheidung unten, A108). Als letzte Handlung ruft die MSI `wb pruefen` und schreibt dessen Zeilen in das Installationsprotokoll; das Ergebnis ändert den Rückgabewert von `msiexec` nicht. Die IT liest danach den Prüfbefehl selbst.

Orte nach A73 (Annahme, bis die Bausteine sie bestätigen):

| Ort | Inhalt | Schreiben dürfen |
|---|---|---|
| `%ProgramFiles%\agent-workbench\` | Programme, `manifest.json`, `lizenzen\` | nur Administratoren und SYSTEM; normale Nutzer lesen und führen aus. Ein Name unter Windows (Entscheid des Orchestrators, 01.12.2026, Teil A2 Punkt 3). alt: `%ProgramFiles%\Werkbank\` |
| `%ProgramData%\agent-workbench\admin\` | Firmenvorgabe `firmenvorgabe.json`, darin die Einstellungsdatei nach Vertrag 2 | nur Administratoren und SYSTEM; normale Nutzer lesen. Ein Name unter Windows (Entscheid des Orchestrators, 01.12.2026, Teil A2 Punkt 3; Vertrag `regelebenen` nachgezogen). alt: `%ProgramData%\Werkbank\admin\`. Die Datei der Firmenvorgabe darin heißt `firmenvorgabe.json` wie unter Linux (Entscheid des Orchestrators, 03.12.2026). Sie ist auch der Ort der Ebene `firma` von `regelebenen` (OPEN 1; Entscheid des Orchestrators, 03.12.2026), wie unter Linux (Teil A3, „Ebene `firma`“): eine Datei, keine zweite. Die IT legt sie mit einer geschützten Liste ab, mit den Befehlen aus `regelebenen`, Abschnitt 15.12.4 (Windows); Besitzer sind Administratoren oder SYSTEM (Entscheid des Orchestrators, 03.12.2026). Grund: eine Regel für alle Dateien der Ebene; eine falsche Ablage sperrt nur die Werte der Firma. Trägt die Datei nur geerbte Einträge, ist sie `firmenvorgabe.datei_unsicher`, und die Werte der Firma gelten nicht (fail closed). alt: „Liste wie `admin\` (Teil B3, `ADMIN_SDDL`; die Einträge erben sie), Besitzer ist, wer sie anlegt (OPEN 45).“ Einen Schreibhelfer gibt es dort nicht (regelebenen OPEN 26); nur Administratoren und SYSTEM schreiben. Die Besitzerregel für `admin\` und `lauf\<SID>\` bleibt offen (OPEN 45). **`harness.json`** (Entscheid des Orchestrators, 11.12.2026): die Harness eines Rechners für `wb laufordner anlegen` (Abschnitt „Laufordner einer Person“, Schritt 6d), Form `{"fassung":1,"harness":{"<name>":"<programm>",…},"programmordner":["<ordner>",…]}`; dieselbe Regel wie `firmenvorgabe.json`: geschützte Liste, Besitzer Administratoren oder SYSTEM, die Befehle von `regelebenen` 15.12.4; trägt sie nur geerbte Einträge, gilt sie als unsicher (fail closed). Sie schreibt ein Administrator von Hand; ein Schreibbefehl gehört nicht zu diesem Nachtrag |
| `%ProgramData%\agent-workbench\lauf\<SID>\` | je Person (`<SID>` die SID der Person) `lauf.json`, `einschluss.json` und `vorgabe.json` von „Lauf starten“; je Person, damit keine Person die Projektwurzeln einer anderen liest | nur die MSI oder ein Werkzeug der Administratoren schreibt, nie ein Agent; `lauf` liest mit `verwaltet_oeffnen` (Leser: die eigene SID). Herkunft: Entscheid des Orchestrators, 01.12.2026 (Lauf starten unter Windows, F1); ein Name unter Windows (Teil A2 Punkt 3). Die Dateien je Person schreibt `wb laufordner anlegen <konto> --projektwurzel <pfad>` aus den Vorlagen der MSI (Abschnitt „Laufordner einer Person“, Schritt 6; Entscheid des Orchestrators, 11.12.2026; OPEN 40 damit geschlossen). alt: „Wer die Dateien je Person anlegt, ist offen (OPEN 40)“ |
| `%ProgramData%\agent-workbench\halter\` | Ordner des Halters (A116): `halter.json`, `geheim\`, `protokoll\` (Halter-Vertrag, Abschnitt 2.2a) | nach Halter-Vertrag 2.2a: `halter.json` schreiben nur Administratoren, lesen das Dienstkonto `NT SERVICE\wb-halter`; `geheim\` gehört dem Dienstkonto; die Ebene `%ProgramData%\agent-workbench` gehört den Administratoren oder SYSTEM. Die SDDL setzt der MSI-Bau (Teil B des Paketschritts). Herkunft: Entscheid des Orchestrators, 01.12.2026 (Halter-Vertrag, OPEN 28). alt: `%ProgramData%\Werkbank\halter\`, „nur `NT SERVICE\wb-halter`, lesen nur dieses Konto und SYSTEM“ |
| `%LOCALAPPDATA%\agent-workbench\` | Nutzerdaten im Profil, darin `anmelden\` mit den Wegwerf-Heimen von `werkbank-anmelden` (Vertrag `anmelden`, Abschnitt 3d) | der Nutzer. Entscheid des Orchestrators, 01.12.2026 (Vertrag `anmelden`, OPEN 12 f): passend zu `%ProgramData%\agent-workbench\` des Halters. alt: `%LOCALAPPDATA%\Werkbank\` |
| `%ProgramData%\agent-workbench\protokoll\<SID>\` | je Person (`<SID>` die SID der Person) der Ordner der Kette des Kern-Dienstes: `lauf.protokoll` der Startdatei des Dienstes (siehe unten, „Protokoll des Kern-Dienstes unter Windows“); darin liegen `vorgabe-<JJJJ-MM>.jsonl` und `vorgabe.anker.jsonl`. Der Ordner `protokoll\` darüber liegt neben `lauf\` | Besitzer `BUILTIN\Administrators`, geschützte Liste ohne Vererbung von oben: Administratoren und `SYSTEM` voll (`(A;OICI;FA;;;BA)(A;OICI;FA;;;SY)`), die Person `ändern` ohne `WRITE_DAC` und `WRITE_OWNER` (Maske `0x1301bf`, `(A;OICI;0x1301bf;;;<SID>)`) und, als vierter Eintrag, der Dienst `NT SERVICE\wb-modellweg` mit derselben Maske (`(A;OICI;0x1301bf;;;<Dienst-SID>)`, siehe unten); die Dateien darin erben dieselbe Liste. alt: „drei Einträge: Administratoren, `SYSTEM`, die Person“. Die Person schreibt Zeilen, ändert aber die Liste nicht; die Administratoren (die Firma) lesen die Protokolle. Anlegen: `wb laufordner anlegen <konto>` (Abschnitt unten), nie ein Agent und nie der Dienst. Projektentscheid, 05.12.2026. alt: „`%LOCALAPPDATA%\agent-workbench\protokoll\`, nur die Person und `SYSTEM` voll, geschützte Liste; Vorschlag (Auftrag des Orchestrators, 05.12.2026)“ |

**Protokoll des Kern-Dienstes unter Windows (`lauf.protokoll`; Projektentscheid, 05.12.2026).** Der Kern-Dienst (`bin\wb-dienst.exe`, Crate `dienst`) liest den Ordner der Kette aus dem Schlüssel `lauf.protokoll` seiner Startdatei, wie unter Linux (Vertrag `dienst`, DI-P3): ein absoluter Pfad in der Form der Startdatei unter Windows (Vertrag `dienst`, Abschnitt 21 Punkt 10: mit `/` am Anfang, ohne Laufwerksbuchstaben; `C:\ProgramData\agent-workbench\protokoll\S-1-5-21-1-2-3-1001` ist `/ProgramData/agent-workbench/protokoll/S-1-5-21-1-2-3-1001`), 1 bis 4096 Byte, ohne NUL. Der Dienst legt den Ordner nie an. Ohne den Schlüssel gilt eine eingetragene Firmenvorgabe nicht (Code `firmenvorgabe.protokoll`, fail closed); wer die Startdatei schreibt, schreibt ihn deshalb immer.
- **Ort und Besitzer:** `%ProgramData%\agent-workbench\protokoll\<SID>`, neben `lauf\<SID>`, nicht im Profil der Person: Die MSI und `wb` kennen das Profil der Person nicht, und `%ProgramData%` braucht keinen Profilpfad. Besitzer `BUILTIN\Administrators`. Die Firma (die Administratoren) kann die Protokolle lesen; die Person kann die Liste nicht ändern. alt: `%LOCALAPPDATA%\agent-workbench\protokoll\` mit der Person als Besitzerin (Vorschlag desselben Tages, nicht gewählt).
- **Liste:** geschützt (das Flag `P`, nichts von oben), Besitzer `BA`; in dieser Reihenfolge `(A;OICI;FA;;;BA)(A;OICI;FA;;;SY)(A;OICI;0x1301bf;;;<SID der Person>)(A;OICI;0x1301bf;;;<Dienst-SID>)` (Entscheid des Orchestrators, 05.12.2026: der vierte Eintrag gehört dem Dienst `NT SERVICE\wb-modellweg`; `<Dienst-SID>` ist seine feste SID `S-1-5-80-3182365524-4227432959-46960747-2518925901-3894446873` (aus dem Namen des Dienstes abgeleitet, kein Konto und nicht `LocalSystem`; die Liste als Text: `O:BAG:SYD:P(A;OICI;FA;;;BA)(A;OICI;FA;;;SY)(A;OICI;0x1301bf;;;<SID der Person>)(A;OICI;0x1301bf;;;S-1-5-80-3182365524-4227432959-46960747-2518925901-3894446873)`, in `winsys` `protokoll_sddl`); Besitzer bleibt `BA`; die Maske `0x1301bf` gilt für Person und Dienst. Die Liste wird nur in `winsys` gebaut und geprüft; `wb` trägt keinen eigenen SDDL-Text). alt: „drei Einträge, `(A;OICI;FA;;;BA)(A;OICI;FA;;;SY)(A;OICI;0x1301bf;;;<SID der Person>)`“. Die Maske `0x1301bf` ist „ändern“ ohne `WRITE_DAC` (`0x40000`) und ohne `WRITE_OWNER` (`0x80000`); sie enthält auch nicht `FILE_DELETE_CHILD` (`0x40`), wohl aber `DELETE` (`0x10000`). Hergeleitet, nicht gemessen: Mit `DELETE` auf einer Datei und auf dem Ordner kann die Person eine Protokolldatei löschen, die sie selbst schreibt, oder den leeren Ordner. Die Kette erkennt das über ihren Anker (Vertrag 5: eine fehlende oder gekürzte Datei bricht die Kette); verhindert wird es hier nicht. Wer es verhindern will, nimmt `DELETE` aus der Maske und schreibt die Zeilen mit `FILE_APPEND_DATA`; das ändert die Maske und gehört zu einer neuen Entscheidung.
- **Konto des Dienstes (hergeleitet, nicht gemessen):** Teil B nennt nur die Dienste `wb-halter` und `wb-plattform`; `wb-dienst.exe` hat dort kein Konto und steht als `programm` in der Positivliste. Er läuft also unter der Person, die ihn startet. Das ist das Konto, dem die Maske `0x1301bf` gehört.
- **Anlegen:** `wb laufordner anlegen <konto>` legt den Ordner im selben erhöhten Lauf an, nach dem Laufordner der Person (Abschnitt „Laufordner einer Person“, Schritt 5b): ohne ein zweites Konto, ohne Eingabe, mit dem Mechanismus des Laufordners (Besitzer `BA`, der Deskriptor geht an die Anlage selbst, die Liste wird am offenen Griff zurückgelesen, nie überschrieben). Der Ordner `protokoll\` darüber legt `--einrichten` wie `lauf\` an, mit der Liste `LAUF_SDDL` (die Nutzer durchqueren ihn nur), auch bei einem Update ohne `--erst`, wenn er fehlt (`plattform`, Teil `Protokoll`). alt: „legt die MSI wie `lauf\` an (`--einrichten --erst`; offen)“. Fehlt `protokoll\` oder weicht die zurückgelesene Liste ab, endet der Befehl mit `wb.protokollordner` (69) und lässt nichts stehen, was die Liste verfehlt.
- **Wer schreibt die Startdatei (Entscheid des Orchestrators, 16.12.2026):** `wb laufordner anlegen` schreibt sie je Person als vierte Datei `%ProgramData%\agent-workbench\lauf\<SID>\kern.json` (Abschnitt „Laufordner einer Person“, Schritt 6f). Sie trägt `lauf.protokoll` mit dem Pfad dieses Ordners für die Person. alt: „Der Paketvertrag legt keine Startdatei des Dienstes unter Windows fest (kein Gegenstück zu `kern.json`; die Positivliste liefert nur `bin\wb-dienst.exe`). Der Schlüssel steht darum nur im Prüfpaket des Dienstes (`rust/spec/dienst/windows/paket.py`: der Platzhalter `@protokoll`, Pfad in der Form der Startdatei; der Prüfclient legt seinen Ordner im Wegwerf-Ordner mit der Liste Person und `SYSTEM` an) und in diesem Abschnitt. Sobald das Windows-Paket eine Startdatei schreibt, muss sie `lauf.protokoll` mit dem Pfad dieses Ordners für die Person tragen.“
- **Folge für die Reihenfolge:** Wie unter Linux lehnt ein Dienst ohne das Feld `protokoll` eine Startdatei mit dem Schlüssel ab; das Windows-Paket darf ihn erst schreiben, wenn der Dienst im Paket das Feld `protokoll` kennt (Vertrag `dienst`, DI-P3).

Der Ort und die Sollrechte des Vault-Ordners stehen nicht in diesem Vertrag. Der Prüfbefehl nimmt sie aus derselben Konfiguration des Produkts wie das Programm „Lauf starten“ (Vertrag 1, Abschnitt „Aufruf“); das Projekt bestätigt sie (Annahme 4).

Weitere Zusagen der MSI: Sie setzt die Dienste `wb-halter`, `wb-plattform`, `wb-stelle` und `wb-modellweg` (alt: ohne
`wb-modellweg`; älter: ohne `wb-stelle`) unter ihren virtuellen Konten und den Admin-Helfer `wb-helfer` als einzigen Dienst unter LocalSystem (Vertrag `windows-einschluss`, Abschnitt „Admin-Helfer (`helfer`)“; Entscheid des Orchestrators, 04.12.2026; alt: nur `wb-halter` und `wb-plattform`); sie setzt die fünf ACEs der Filter-Engine für `NT SERVICE\wb-plattform` nach A122 mit einer Custom Action (`wb-plattform.exe --einrichten`, idempotent, als SYSTEM; Annahme 1); sie startet jedes Programm der Positivliste einmal vor, bevor ein Nutzer wartet (A126); sie liest nichts aus dem Netz. Die Deinstallation entfernt Programme, Dienste und die Filtergruppe (Ziel, nicht Stand, bis N1 gebaut ist; mit N1 nimmt `msiexec /x` den eigenen Provider, den eigenen Sublayer und die Filtergruppe, die Sperren je Container bleiben nach A123; Entscheid des Orchestrators, 03.12.2026; alt: ohne diesen Hinweis), aber nicht `%LOCALAPPDATA%\agent-workbench\` (alt: `%LOCALAPPDATA%\Werkbank\`) und nicht die Sperre je Container (A123: Abräumen nur beim Löschen eines Projekts). Was mit `%ProgramData%\agent-workbench\` geschieht, ist offen (OPEN 8; alt: „mit `%ProgramData%\Werkbank\` und `%ProgramData%\agent-workbench\`“). Die MSI setzt für jedes Programm der Liste `LocalDumps` den Schlüssel mit `DumpCount` 0 (Abschnitt „Ausschlussliste und LocalDumps des Windows-Pakets“).

## Teil C: macOS-Paket (pkg)

**Nachtrag Teil C2 (04.12.2026, Entwurf; A144, A146, A147, A149).** Das pkg für Schritt II beschreibt `macos/README.md` (Teil C2) mit
Positivliste der Nutzlast, Paketinfo, Dienstkonto `_wbhalter` und Gruppe `_wbnutzer` (`preinstall`), `postinstall`, Gatekeeper mit
Fundstellen, Hintergrundobjekten, Entfernen und eigenen Fällen `macos-*`. Diese Sätze von Teil C gelten danach nicht mehr:
alt (Entscheidung 5): „Der Schlüssel geht in den Schlüsselbund, nicht in eine Datei.“ neu: kein Schlüsselbund; der Schlüssel geht über den
Socket an den Halter (Teil C2, Entscheidung 7).
alt (Der Warndialog): „Zweitens per Doppelklick: die Warnung schließen, die Systemeinstellungen öffnen, „Datenschutz & Sicherheit“ wählen,
unten bei der Meldung zum Paket „Trotzdem öffnen“ wählen und das Administratorkennwort eingeben.“ neu: Der Doppelklick ist kein Weg der
Anleitung; er öffnete den Installer unter macOS 26.5 nicht (gemessen 29.10.2026). Der Text der Anleitung steht in Teil C2, „Gatekeeper und
Quarantäne“.
alt (Prüfbefehl, `schluesselbund`): „Der Schlüsselbund-Eintrag des Modellwegs ist vorhanden“. neu: Prüfung `ablage` (Teil C2, „Prüfbefehl
unter macOS“).
alt (Entfernen): „entfernt Programme, Dienst, Daten und den Schlüsselbund-Eintrag“. neu: Teil C2, „Entfernen“, mit und ohne `--purge`.
Nachtrag 16.12.2026 (Entscheid des Orchestrators, 16.12.2026, E2): Die Rolle eines Programms unter macOS folgt aus einer cdhash-Liste je
Rolle, die der Bau in die Nutzlast schreibt (Teil C2, Entscheidung 8). Die Programme sind ad hoc mit Hardened Runtime signiert; eine
Team-Kennung prüft niemand.

Der Abschnitt hält den deb-Teil nicht auf; er beschreibt das macOS-Paket nur so weit, wie es das gleiche Manifest und den gleichen Prüfbefehl braucht.

### Entscheidungen

1. **Ein pkg**, gebaut mit `pkgbuild` und `productbuild` (Bordmittel von macOS, in Xcode oder den Command Line Tools). Der Vorschlag stammt vom Projekt. Die Vorlage ist der alte Weg `the previous implementation` und `the previous implementation` (nur gelesen): Inhalt `root:wheel`, für Gruppe und Welt nicht schreibbar, nicht verschiebbar (`BundleIsRelocatable` falsch), Prüfsumme im Release-Text.
2. **Das pkg bleibt unsigniert und wird nicht notarisiert; es gibt kein Developer-Konto** (Projektentscheid). Die Sicherung ist wie beim deb die Prüfsumme (sha256) über einen zweiten Weg; die Anleitung nennt den Warndialog (Abschnitt „Der Warndialog“). Der frühere Weg lief ebenfalls ohne Notarisierung. Der Befehl `sudo installer -pkg <datei> -target /` im Terminal ist der Weg ohne Netz (hergeleitet, nicht gemessen; AM-6 misst es).
3. **Plattformname `macos-arm64`** im Manifest (Apple-Silicon), Pfade relativ zu `/`. Pfade dürfen hier Großbuchstaben tragen, weil `/Library` so heißt; verglichen wird ohne Rücksicht auf die Schreibung.
4. **Gleiches Manifest, gleicher Prüfbefehl.** Der Prüfbefehl heißt `/Library/Werkbank/bin/werkbank-pruefen` und liegt über `/etc/paths.d/werkbank` im Pfad (wie im alten Weg).
5. **Ein Einrichtungsbefehl wie beim deb:** `werkbank-einrichten` fragt nach Adresse und Schlüssel (ohne Echo, nie in argv). Der Schlüssel geht in den Schlüsselbund, nicht in eine Datei. Es gelten die Stufen 1 und 2 der Tabelle „Einrichten“ im Teil A (der Schlüssel erscheint nirgends, kein Echo); die Stufen 3 bis 5 betreffen die Datei und entfallen. `security add-generic-password` bekommt den Wert nie mit `-w <wert>` auf der Befehlszeile (hergeleitet: ohne Wert fragt es am Terminal).

### Der Befehl zum Bauen

```
rust/paket.sh macos [--version <a.b.c>] [--ausgabe <ordner>]
```

Schritte wie beim deb, mit diesen Unterschieden: Bauziel `aarch64-apple-darwin`; die Gegenprobe des Lieferumfangs und das Manifest wie dort; dann `pkgbuild --root <baum> --identifier werkbank.paket --version <a.b.c> --install-location /` und `productbuild`, **ohne Signatur**. Ergebnis: `werkbank-<version>-macos-arm64.pkg`, `.sha256` und die Kopie des Manifests. Exitcodes wie beim deb.

### Der Warndialog (das pkg ist nicht signiert und nicht notarisiert)

Öffnet der Nutzer das pkg per Doppelklick, nachdem es über ein Netz oder einen Browser auf den Mac kam (Quarantäne-Attribut), zeigt macOS eine Warnung. Der Wortlaut hängt von der macOS-Fassung ab; sinngemäß sagt sie, Apple könne nicht prüfen, ob das Paket frei von Schadsoftware ist (hergeleitet, nicht gemessen). Der Text der Anleitung ist fest und steht so in der Anleitung des Probelaufs:

> Beim ersten Öffnen zeigt macOS eine Warnung, dass das Paket nicht von Apple geprüft ist. Das ist hier erwartet: Das Paket ist weder signiert noch notarisiert. Vergleiche zuerst die Prüfsumme (Schritt 1). Ist sie gleich, gibt es zwei Wege. Erstens im Terminal: `sudo installer -pkg werkbank-<version>-macos-arm64.pkg -target /`. Zweitens per Doppelklick: die Warnung schließen, die Systemeinstellungen öffnen, „Datenschutz & Sicherheit“ wählen, unten bei der Meldung zum Paket „Trotzdem öffnen“ wählen und das Administratorkennwort eingeben. Ist die Prüfsumme nicht gleich, installiere nichts.

### Bestandteile

Alle Dateien gehören `root:wheel`; Programme 0755, übrige Dateien 0644; für Gruppe und Welt nicht schreibbar.

| Teil | Datei und Ort | Dienst | Lieferant |
|---|---|---|---|
| Halter | `/Library/Werkbank/lib/werkbank-halter` | launchd-Dienst `werkbank.halter` (`/Library/LaunchDaemons/werkbank.halter.plist`, unter eigenem Konto) | Plattformschicht |
| „Lauf starten“ mit Einschluss | `/Library/Werkbank/lib/werkbank-lauf` | keine | Vertrag 1, Einschluss laut macOS-Einschluss-Vertrag |
| Einrichtung | `/Library/Werkbank/bin/werkbank-einrichten` | keine | Paket |
| Prüfbefehl | `/Library/Werkbank/bin/werkbank-pruefen` | keine | Paket |
| Export-Tor und Vorlage des Hooks `pre-push` (Abschnitt „Hook `pre-push` und `wb-export-tor`“) | `/Library/Werkbank/lib/wb-export-tor`, `/Library/Werkbank/lib/hook/pre-push` | keine | Export-Tor, Paket |
| Stückliste, Manifest | `/Library/Werkbank/sbom.cdx.json`, `/Library/Werkbank/manifest.json` | – | Paket |

Alles Weitere (Suche, Tor, Kette, Vorführ-Vault, Einstellungen, Läufer) folgt dem Teil A, wenn das macOS-Paket diese Teile mitbringt; die Liste legt das Projekt mit den Bausteinen fest (OPEN 22).

Der Ort der Ebene `firma` von `regelebenen` unter macOS ist offen (`rust/spec/regelebenen/README.md`, OPEN 1 und OPEN 26).

### Prüfbefehl unter macOS (sechs Prüfungen)

| Prüfung | Zustände | Was geprüft wird |
|---|---|---|
| `launchd` | `ok`, `fehlt`, `gestoppt`, `konto`, `nicht_pruefbar` | Der Dienst `werkbank.halter` ist eingetragen, läuft und läuft unter seinem eigenen Konto |
| `schluesselbund` | `ok`, `fehlt`, `nicht_pruefbar` | Der Schlüsselbund-Eintrag des Modellwegs ist **vorhanden, ohne dass sein Inhalt gelesen oder ausgegeben wird** (nie `-w`, nie `-g`) |
| `einschluss` | `ok`, `fehlt`, `probelauf`, `nicht_pruefbar` | Der Einschluss ist verfügbar (Vertrag) und ein Probelauf gelingt |
| `einstellungen`, `vault`, `paketstand` | wie unter Windows | wie unter Windows; `paketstand` liest `/Library/Werkbank/manifest.json` |

Ausgabe, Reihenfolge und Exitcodes wie im Abschnitt „Prüfbefehl“; die Sätze der drei neuen Prüfungen stehen dort.

### Entfernen

macOS kennt kein `apt purge`. Das Paket bringt `/Library/Werkbank/bin/werkbank-entfernen` mit (entfernt Programme, Dienst, Daten und den Schlüsselbund-Eintrag; danach `pkgutil --forget werkbank.paket`). Der Fall `entfernen-*` aus dem Teil A gilt unverändert für die Listen vorher und nachher (OPEN 23).

### Außentests (macOS)

| Nr | Ausgangslage | Handlung | Erwartet |
|---|---|---|---|
| AM-1 | frischer Mac (Apple-Silicon), kein Netz | Prüfsumme vergleichen, `sudo installer -pkg … -target /`, `werkbank-einrichten` | Rückgabe 0; Installation und Einrichtung höchstens 15 Minuten; Eingaben außer Adresse und Schlüssel 0 |
| AM-2 | installiertes Paket | je Zustand der Tabelle erzeugen, `werkbank-pruefen` | Zeilen und rc wie in den Fällen `pruefung-macos-*` |
| AM-3 | Schlüssel mit der Marke eingegeben | Marke in Ausgaben, `ps`, Protokollen, Ergebnisdatei und im Journal (`log show`) suchen | Treffer 0; Eintrag im Schlüsselbund vorhanden |
| AM-4 | installiertes Paket | `werkbank-entfernen`; Listen vorher und nachher vergleichen | Rückstände 0 außer den genannten Ausnahmen |
| AM-6 | pkg mit Quarantäne-Attribut (per Browser oder Netz kopiert) | Doppelklick; danach den Weg aus der Anleitung („Trotzdem öffnen“); dazu `sudo installer -pkg … -target /` auf einer zweiten Kopie | die Warnung erscheint und der Text der Anleitung passt zu ihr; beide Wege installieren; der Wortlaut der Warnung wird festgehalten |
| AM-5 | gebautes pkg (jeder Mac) | `pkgutil --expand-full`; Dateimenge mit Manifest und Positivliste vergleichen | Zähler abweichender Dateien: 0 |

Der Mac für die Messung ist offen; das Projekt legt ihn fest. Der Vertrag startet nichts.

### Offen vor der macOS-Fassung

1. Unter macOS startet ein Produktprogramm Kinder nur aus einem Thread, oder es schließt im `pre_exec` alle Deskriptoren über 2
   (Entscheid des Orchestrators, 10.12.2026; derselbe Satz steht im Vertrag `gate`, Abschnitt 13a.8, Absatz „Kinder unter macOS“;
   alt: „derselbe Satz kommt mit dem Zweig der Werkzeug-Zelle in den Vertrag `gate`, Abschnitt 13a.8“).
2. `fenster`, `akzent.rs:38` (eframe und AppKit): nicht geprüft, offen.

## Gemeinsam: Manifest, Lieferumfang und Stückliste

### Prüfung der Bibliotheken auf bekannte Schwachstellen (Nachtrag 04.12.2026)

Herkunft: Entscheid des Orchestrators der Werkbank, 04.12.2026, nach einer Messung an development (`cargo deny check advisories`: drei Hinweise `unmaintained`, ein zurückgezogenes Paket, keine Schwachstelle).

- **Wann.** Der Lieferbau jedes Pakets (deb, MSI, pkg) ruft vor dem Stufen des Baums `./gates.sh advisories-streng` (Schritt 3a). Die Prüfung liest `Cargo.lock` gegen eine gepinnte lokale Kopie der RustSec-Datenbank im Werkzeugordner, ohne Netz (Beschreibung in `rust/README.md`, Zeile `./gates.sh advisories`).
- **Was sperrt.** Eine Schwachstelle (`vulnerability`) und ein Hinweis `unsound` (Speicher- oder Typunsicherheit) in einer Bibliothek von `Cargo.lock`. Beide beenden den Bau mit Exit 1, es entsteht kein Paket (Entscheid des Orchestrators, 08.12.2026; alt: nur eine Schwachstelle sperrte, `unsound` stand nur im Bericht). Hinweise `unmaintained` und `notice` und ein zurückgezogenes Paket (`yanked`) stehen im Bericht des Laufs und sperren nie; für sie gibt es keine Ausnahmeliste je Kennung. Die Zusammenfassung des Laufs zählt beide sperrenden Arten unter `blocking`. `rust/deny.toml` meldet `unsound` für jede Bibliothek des Graphen, auch eine transitive (Umfang `all`; alt: `workspace`, nur direkte Abhängigkeiten eines Crates des Workspace).
- **Fehlende Prüfung sperrt.** Eine fehlende Kopie oder Pin-Datei (Exit 127), eine Kopie, die älter als 14 Tage ist, eine Kopie, die nicht zum Pin passt, und eine Prüfung ohne Ergebnis beenden den Bau ebenfalls: Ausgeliefert wird nichts, das nicht geprüft wurde (alt: eine alte Kopie genügte).
- **Im Merge nur Bericht.** Das Tor `advisories` des Gesamtlaufs meldet eine Schwachstelle als gelb (Exit 10, eine Zeile `advisories: YELLOW`), nie als rot, und macht kein anderes Tor rot. Einen Hinweis `unsound` listet es nur, mit einer Zeile `advisories: note:`, dass er den Lieferbau sperrt; er macht das Tor weder gelb noch rot (Entscheid des Orchestrators, 08.12.2026); ein Netzfehler beim Erneuern der Kopie macht es gelb, nie das Lizenztor rot. Nur eine verfälschte Kopie ist auch dort rot (alt: das Tor war bei jedem Fund rot).
- **Ausnahmen** gibt es nur für Schwachstellen, in `rust/deny.toml`, je Eintrag mit Grund und Datum; das Tor ist rot für einen Eintrag in anderer Form.


### Manifest

`manifest.json` liegt im Produktordner und in der MSI als letzte Datei. Es steht nie in seiner eigenen Liste. Ein JSON-Objekt, UTF-8 ohne BOM, höchstens 1 048 576 Byte, geschlossene Form auf jeder Ebene, kein doppelter Schlüssel in irgendeinem Objekt (A139; doppelt zählt nach dem Dekodieren: `"bau"` und `"bau"` sind derselbe Schlüssel). Das Manifest enthält keinen Zeitstempel und keinen Pfad des Bauhosts.

| Feld | Typ | Grenzen | Bedeutung |
|---|---|---|---|
| `fassung` | Ganzzahl | genau `1`; `1.0` ist keine Ganzzahl | Fassung dieses Vertrags |
| `paket` | Text | genau `werkbank` (Arbeitsname) | Name des Produkts |
| `version` | Text | `a.b.c`, ohne führende Null, `a` und `b` höchstens 255, `c` höchstens 65535 | Version des Pakets; sie ist die `ProductVersion` der MSI (Grenzen des Windows Installers); eine Vorabversion gibt es nicht |
| `plattform` | Text | `ubuntu-26.04-x64`, `windows-x64` oder `macos-arm64` | das Betriebssystem des Pakets; die Reihenfolge des Baus ist deb, MSI, pkg |
| `bau` | Text | `auslieferung` oder `test` | ein Testbau ist nie eine Auslieferung |
| `merkmale` | Liste von Kennungen | 0 bis 16, ohne Doppel | die Cargo-Merkmale des Baus, mit denen jedes Programm des Pakets gebaut ist; im Auslieferungsbau nur die der Positivliste der Plattform (Abschnitt „Merkmale im Auslieferungsbau“) |
| `dateien` | Liste von Objekten | 1 bis 2000, Pfade ohne Doppel (ohne Rücksicht auf die Schreibung) | jede Datei des Pakets außer dem Manifest selbst |
| `bibliotheken` | Ganzzahl | 1 bis 100 000 | Zahl der Bibliotheken in `lizenzen/sbom.cdx.json` |

**Datei:** `pfad` (Text), `groesse` (Ganzzahl 0 bis 2 147 483 647), `sha256` (64 Zeichen `[0-9a-f]`), `art` (`programm`, `dienst`, `daten` oder `lizenz`).

**Pfad:** relativ zur Installationswurzel, Trenner `/`, höchstens 200 Zeichen. Wurzel unter Windows ist der Produktordner, unter Ubuntu und macOS `/`. Zeichenvorrat je Segment `[a-z0-9._-]` (Kleinbuchstaben); unter macOS auch Großbuchstaben, weil `/Library` so heißt. Kein Segment ist `.` oder `..`, kein Segment endet mit `.`, kein Segment beginnt mit einem reservierten Windows-Namen (`con`, `prn`, `aux`, `nul`, `com1` bis `com9`, `lpt1` bis `lpt9`, mit oder ohne Endung). Kein Pfad ist der Ort des Manifests selbst: Windows `manifest.json`, Ubuntu `usr/share/werkbank/manifest.json`, macOS `Library/Werkbank/manifest.json`.

**Pflichtdateien** (Annahme 1: die Namen legen die Bausteine fest; eine Pflichtdatei mit anderer `art` gilt als fehlend):

- `windows-x64`: `bin/wb.exe` (`programm`), `lib/wb-halter.exe` und `bin/wb-plattform.exe` (`dienst`), `lizenzen/sbom.cdx.json` (`daten`). Nachtrag W10 (Entscheid des Orchestrators, 01.12.2026): alt: `bin/wb-halter.exe`; Fall `manifest-pflichtdatei-halter-alter-ort` (der Halter am alten Ort ist `paket.pflichtdatei_fehlt`), Gegenprobe `manifest-gueltig-windows`.
- `ubuntu-26.04-x64`: `usr/bin/werkbank-probelauf`, `usr/bin/werkbank-pruefen`, `usr/bin/werkbank-gateway` (Entscheid des Orchestrators, 29.11.2026; Fälle `manifest-pflichtdatei-linux-gateway*`), `usr/lib/werkbank/werkbank-lauf`, `usr/lib/werkbank/werkbank-lauf-kind` (Nachtrag 21.11.2026: das Trampolin; ohne es startet `werkbank-lauf` kein Kind; Fälle `manifest-pflichtdatei-linux-lauf-kind*`), `usr/lib/werkbank/rangkern`, `usr/lib/werkbank/kette`, `usr/lib/werkbank/such-mcp`, `usr/lib/werkbank/probelauf/drehbuch.py` und die 13 Module `usr/lib/werkbank/probelauf/drehbuchlib/<modul>.py` (alle `programm`; die Module nennt die Zeile „Bibliothek des Läufers“ der Bestandteile), `usr/lib/werkbank/werkbank-kern`, `usr/lib/werkbank/werkbank-bruecke` (Nachtrag 21.11.2026, Fall `manifest-pflichtdatei-linux-bruecke`), `usr/lib/werkbank/werkbank-modellweg` und `usr/lib/werkbank/werkbank-halter` (Nachtrag Halter, Fall `manifest-pflichtdatei-linux-halter`) (`dienst`), dazu als `daten` die Vorlage `usr/share/werkbank/probelauf/einstellungen.json`, `usr/share/werkbank/probelauf/konfig.json`, `usr/lib/systemd/user/werkbank-kern.service`, `usr/lib/systemd/user/werkbank-bruecke.service` (Fall `manifest-pflichtdatei-linux-einheit-bruecke`), `usr/lib/systemd/user/wb-halter.service` (Nachtrag Halter, Fall `manifest-pflichtdatei-linux-einheit-halter`) und `usr/share/werkbank/sbom.cdx.json`. `/etc/werkbank/halter.json` ist keine Pflichtdatei; `postinst` schreibt sie. `usr/share/werkbank/probelauf/erststart.json` (Nachtrag Erststart) steht in der Positivliste, ist aber noch keine Pflichtdatei des Manifests (OPEN 32). Die Einheit `werkbank-modellweg.service` ist **keine** Pflichtdatei und nicht im Paket. **Zusätzlich** mindestens eine vollständige Profilform: A `etc/apparmor.d/usr.lib.werkbank.werkbank-einschluss` (`daten`) **und** der Starter `usr/lib/werkbank/werkbank-einschluss` (`programm`) oder B `etc/apparmor.d/usr.lib.werkbank.bwrap` (je `daten`); das alte `etc/apparmor.d/werkbank-einschluss-bwrap` zählt nicht (Fall `manifest-pflichtdatei-linux-profil-altname`), ebenso nicht das Profil am Pfad von `werkbank-lauf` (Fall `manifest-pflichtdatei-linux-profil-altname-lauf`); fehlt der Starter, fehlt Form A (Fall `manifest-pflichtdatei-linux-starter`).
- `macos-arm64`: `Library/Werkbank/bin/werkbank-einrichten`, `Library/Werkbank/bin/werkbank-pruefen`, `Library/Werkbank/lib/werkbank-lauf` (`programm`), `Library/Werkbank/lib/werkbank-halter` (`dienst`), `Library/LaunchDaemons/werkbank.halter.plist` und `Library/Werkbank/sbom.cdx.json` (`daten`).

**Fehlercodes und Prüfreihenfolge.** Die Prüfung meldet genau einen Code: den der ersten verletzten Stufe. Die Codes und Gründe sind feste Texte (ASCII).

| Stufe | Code | Verletzung | Grund (fest) |
|---|---|---|---|
| 1 | `paket.zu_gross` | mehr als 1 048 576 Byte | `Manifest zu gross` |
| 2 | `paket.json_ungueltig` | kein UTF-8, BOM, Syntaxfehler, doppelter Schlüssel, oberste Ebene kein Objekt, Text nach dem Objekt | `kein gueltiges JSON` |
| 3 | `paket.schluessel_unbekannt` | ein Schlüssel außerhalb der Form, auf jeder Ebene | `unbekannter Schluessel` |
| 4 | `paket.schluessel_fehlt` | ein Pflichtschlüssel fehlt, auf jeder Ebene | `Pflichtfeld fehlt` |
| 5 | `paket.typ_falsch` | falscher JSON-Typ (etwa `fassung` als Text oder `1.0`) | `falscher Typ` |
| 6 | `paket.fassung_unbekannt` | `fassung` ist eine Ganzzahl, aber nicht `1` | `Fassung unbekannt` |
| 7 | `paket.anzahl` | Liste außerhalb ihrer Grenzen, oder `bibliotheken` außerhalb 1 bis 100 000 | `Anzahl ausserhalb der Grenzen` |
| 8 | `paket.version_form` | Form oder Zahlenbereich der Version verletzt | `Version hat falsche Form` |
| 9 | `paket.wert_unbekannt` | `paket`, `plattform`, `bau` oder `art` hat keinen erlaubten Wert | `Wert unbekannt` |
| 10 | `paket.kennung_form` | ein Merkmal verletzt die Kennungsform `^[a-z0-9][a-z0-9._-]{0,63}$` | `Kennung hat falsche Form` |
| 11 | `paket.pfad_form` | ein Pfad verletzt die Pfadregeln (auch der Ort des Manifests selbst) | `Pfad hat falsche Form` |
| 12 | `paket.pruefsumme_form` | `sha256` verletzt die Form | `Pruefsumme hat falsche Form` |
| 13 | `paket.groesse_bereich` | `groesse` außerhalb 0 bis 2 147 483 647 | `Groesse ausserhalb des Bereichs` |
| 14 | `paket.pfad_doppelt` | derselbe Pfad zweimal, ohne Rücksicht auf die Schreibung | `Pfad doppelt` |
| 15 | `paket.merkmal_doppelt` | dasselbe Merkmal zweimal | `Merkmal doppelt` |
| 16 | `paket.merkmal_verboten` | `bau` ist `auslieferung` und ein Merkmal steht nicht in der Positivliste der Plattform, ist `pruefbau`, `ohne_filter`, `geruest` oder `attrappe` oder beginnt mit `test` | `Merkmal im Auslieferungsbau verboten` |
| 17 | `paket.pflichtdatei_fehlt` | eine Pflichtdatei fehlt oder hat eine andere `art` | `Pflichtdatei fehlt` |

**Merkmale im Auslieferungsbau (Entscheid des Orchestrators, 01.12.2026, Fund K3 der Prüfrunde).** Stufe 16 prüft eine Positivliste statt einer Sperrliste. Wortlaut des Entscheids: „eine Positivliste der Merkmale im Auslieferungsbau, unter Linux und Windows. pruefbau, ohne_filter und geruest sind ausdrücklich verboten. Das Manifest führt die Merkmale.“ Anlass: Das Merkmal des Prüfbaus heißt `pruefbau` und fiel weder unter `attrappe` noch unter den Anfang `test`; unter ihm lesen Starter und Prüfbefehl Nähte aus der Umgebung.

| Plattform | erlaubte Merkmale im Auslieferungsbau |
|---|---|
| `ubuntu-26.04-x64` | keines |
| `windows-x64` | keines |
| `macos-arm64` | keines |

Kein Programm des Workspace braucht heute ein Merkmal im Auslieferungsbau; jedes vorhandene Merkmal (`pruefbau`, `attrappe`, `testhilfe`, `testnaht`) dient nur Testbauten. Ein neues Merkmal kommt nur durch einen Nachtrag dieses Vertrags in die Liste. Unabhängig von der Liste sind `pruefbau`, `ohne_filter`, `geruest`, `attrappe` und jedes Merkmal mit dem Anfang `test` verboten; eine Liste, die eines davon nennt, ändert daran nichts. Ein Testbau (`bau` ist `test`) darf jedes Merkmal tragen. Die Liste steht als `MERKMALE_AUSLIEFERUNG` in `referenz.py`; der Bau (`rust/paket/bau.py`, Option `--merkmal`) lehnt ein Merkmal außerhalb der Liste vor dem Stufen ab (Exit 65, `paket.merkmal_verboten`) und schreibt die Merkmale des Baus in das Manifest und den Bericht. Der ganze Bau ist ein Cargo-Aufruf; deshalb gilt die Liste `merkmale` für jedes Programm des Pakets. Fälle: `manifest-merkmal-verboten-pruefbau`, `-ohne-filter`, `-geruest`, `-nicht-gelistet`, `manifest-merkmal-verboten-linux-pruefbau`, `-linux-ohne-filter`, `-linux-geruest`; Gegenproben `manifest-gueltig-testbau-mit-pruefbau`, `manifest-gueltig-linux-testbau-mit-pruefbau` und `manifest-gueltig-linux` (Auslieferung ohne Merkmal). Der frühere Fall `manifest-gueltig-merkmal-ohne-verbot` heißt jetzt `manifest-merkmal-verboten-nicht-gelistet` und ist ungültig. Tests des Baus: `rust/paket/test_bau.py`, Namen `test_k3_*`.

Das Schema erkennt die Stufen 3 bis 13 nur zum Teil: nicht den Zahlenbereich der Version, nicht die Segmentregeln der Pfade (Kleinschrift außerhalb von macOS, `..`, Punkt am Ende, reservierte Namen, Ort des Manifests) und nicht `1.0` gegen `1` (JSON Schema hält beide für gleich). Die Stufen 14 bis 17 liegen jenseits des Schemas.

### Positivliste und Ausschlussliste (Lieferumfang)

Was im Paket liegt, steht **namentlich** in der Positivliste. Was nie hineinkommt, steht in der Ausschlussliste. Beide liegen je Plattform unter `rust/paket/<plattform>/` (`lieferumfang.txt`, `ausschluss.txt`); die Ausschlussliste gehört zur Plattform, weil das deb den Läufer des Probelaufs (ein Python-Skript) ausliefert und deshalb kein `*.py` ausschließt, aber `*.pyc`. Das Vorbild ist der alte Weg (`the previous implementation`, `the previous implementation`); die Form ist neu, weil die Quellen Cargo-Programme sind.

**Positivliste.** Eine Zeile je Datei: `<art> <ziel> <quelle>`, getrennt durch Leerzeichen; Leerzeilen und Zeilen mit `#` am Anfang sind Kommentar. `art` wie im Manifest. `ziel` folgt den Pfadregeln des Manifests. `quelle` hat eine von drei Formen:

- `bin:<crate>:<name>`: das Programm `<name>` des Crates `<crate>` aus dem Bau.
- `datei:<pfad>`: eine Datei des Arbeitsbaums, Pfad relativ zu `rust/`, Zeichen `[A-Za-z0-9._-]`, kein Segment `.` oder `..`.
- `erzeugt:sbom`: die zusammengeführte Stückliste; nur mit dem Ziel `lizenzen/sbom.cdx.json` (Windows) oder `usr/share/werkbank/sbom.cdx.json` (Ubuntu).
- `eigen:<pfad>:<sha256>`: eine eigene Datei des Projekts mit gepinnter sha256, die ein Endungsmuster der Ausschlussliste träfe; nur für
  die gelisteten Ziele (Abschnitt „Quellenform `eigen:`“, Nachtrag 04.12.2026). Dazu kommen `fremd:` und `fremd-ordner:` (Windows).

**Ausschlussliste.** Eine Zeile je Muster: `<muster>  # <grund>` (zwei Leerzeichen, `#`, Leerzeichen, Grund mit mindestens 12 Zeichen). Das Muster hat eine von vier Formen: ein genauer Pfad, `*.<endung>` (jeder Dateiname mit dieser Endung, in jedem Ordner), `<ordner>/` (alles darunter) oder `crate:<name>` (kein Programm dieses Crates). Verglichen wird in Kleinschrift. Die Anfangsliste (Vorschlag, der Bau ergänzt): `*.pdb`, `*.py`, `*.sh`, `*.js`, `*.mjs`, `*.rs`, `*.rlib`, `*.toml`, `tests/`, die Attrappe, jedes Crate, das nur Prüfzwecken dient, und die Dateien der Bauwerkzeuge (Abschnitt „Bauwerkzeuge“). Grund: Kein Testwerkzeug, keine Attrappe, kein Entwicklerwerkzeug und kein Skript im Paket (A60: kein Python, kein Node).

**Ausnahmen der Ausschlussliste (Nachtrag 04.12.2026).** Zu den vier Formen der Muster kommen zwei Formen der Ausnahme: `!<ordner>/`
für den Ordner einer Zeile `fremd-ordner:` (Abschnitt „Quellenform `fremd-ordner:`“) und `!<pfad>` für genau eine Datei einer Zeile
`eigen:` (Abschnitt „Quellenform `eigen:`“). Beide heben nur Endungsmuster `*.<endung>` auf. alt: nur die vier Formen der Muster.

**Das Paket `drehbuchlib` (Nachtrag 20.11.2026).** Das deb liefert den Läufer als `drehbuch.py` **und** das Paket `drehbuchlib/` aus, das es importiert. Jede Datei steht namentlich in der Positivliste, je Modul eine Zeile `programm usr/lib/werkbank/probelauf/drehbuchlib/<modul>.py datei:spec/vorfuehrung/laeufer/drehbuchlib/<modul>.py`; fehlt eine Zeile, entsteht `paket.ungelistet`, fehlt eine Datei im Baum `paket.fehlt_im_baum`. Das deb-Muster `*.pyc` der Ausschlussliste trifft `__pycache__` unter `drehbuchlib/`. Dieselben Dateien sind Pflichtdateien des Manifests (Abschnitt „Manifest“). Fälle: `liste-gueltig-linux-drehbuchlib`, `liste-drehbuchlib-*`, `manifest-pflichtdatei-linux-drehbuchlib*`.

**Der Läufer im Paket (Nachtrag 20.11.2026, Trockenlauf).** Das deb liefert vom Läufer nur einzelne Dateien aus: `werkbank-probelauf`, `drehbuch.py`, die 13 Module von `drehbuchlib/`, die Konfiguration `konfig.json` und die 21 Dateien der Vorführ-Vorlage des Vaults. Quellen: `usr/bin/werkbank-probelauf` aus `datei:spec/vorfuehrung/laeufer/werkbank-probelauf`, `usr/share/werkbank/probelauf/konfig.json` aus `datei:spec/vorfuehrung/laeufer/konfig.probelauf.json`, jede Vault-Datei `usr/share/werkbank/probelauf/vorfuehr-vault/<pfad in Kleinschrift>` aus `datei:spec/such-socket/vorfuehr-vault/<pfad>`. Nicht im Paket stehen `attrappen/`, `browser/`, `mutationsprobe.py` und der Test `test_werkbank_probelauf.py` des Läufers. Das ist keine neue Regel der Gegenprobe: Sie stehen in keiner Positivliste, ein Eintrag im Baum ergäbe `paket.ungelistet`. Die Ausschlussliste des deb führt sie zusätzlich als genaue Muster (`usr/lib/werkbank/probelauf/attrappen/`, `usr/lib/werkbank/probelauf/browser/`, `usr/lib/werkbank/probelauf/mutationsprobe.py`, `usr/lib/werkbank/probelauf/test_werkbank_probelauf.py`, `usr/bin/test_werkbank_probelauf.py`), dann ergibt ein Eintrag im Baum `paket.ausschluss_getroffen` (Stufe 6 vor 7). Fälle: `liste-gueltig-linux-laeufer`, `liste-laeufer-*`. Die älteren Fälle der Liste (`liste-gueltig-linux` und andere) behalten ihre Quelle `datei:paket/deb/werkbank-probelauf`; die Gegenprobe prüft nur, dass jede gelistete Quelle da ist, keinen Ort der Quelle von `werkbank-probelauf`. Hergeleitet, nicht gemessen: Im Arbeitsbaum fehlt `spec/vorfuehrung/laeufer/werkbank-probelauf` heute; solange das Projekt sie nicht liefert, ergibt die echte Liste `paket.quelle_fehlt`.

**Die Gegenprobe** (Schritt 5 des Befehls und Tor `./gates.sh paket`) vergleicht die Listen mit dem gestuften Baum. Die Dateien des Baums werden in Kleinschrift verglichen.

| Stufe | Code | Verletzung | Grund (fest) |
|---|---|---|---|
| 1 | `paket.liste_form` | eine Zeile der Positivliste verletzt die Form | `Positivliste hat falsche Form` |
| 2 | `paket.ausschluss_form` | eine Zeile der Ausschlussliste verletzt die Form, oder der Grund hat weniger als 12 Zeichen | `Ausschlussliste hat falsche Form` |
| 3 | `paket.liste_doppelt` | dasselbe Ziel zweimal | `Ziel doppelt` |
| 4 | `paket.quelle_fehlt` | eine gelistete Quelle gibt es im Arbeitsbaum nicht | `Quelle fehlt` |
| 5 | `paket.vorfuehrung_einstellung` | das Ziel `usr/share/werkbank/probelauf/einstellungen.json` hat nicht die Quelle `datei:spec/einstellungen/vorfuehrung.json` (die Vorlage ist genau die Vorführdatei von Vertrag 2; Annahme 9) | `Einstellungsvorlage hat falsche Quelle` |
| 5a | `paket.ausnahme_ohne_eigen` | eine Ausnahme `!<pfad>` der Ausschlussliste nennt nicht das Ziel einer Zeile mit der Quelle `eigen:` (Nachtrag 04.12.2026, Abschnitt „Quellenform `eigen:`“) | `Ausnahme der Ausschlussliste nennt kein Ziel einer Zeile eigen:` |
| 6 | `paket.ausschluss_getroffen` | ein gelistetes Ziel, ein gelistetes Programm oder eine Datei im Baum trifft die Ausschlussliste | `Ausgeschlossene Datei im Paket` |
| 7 | `paket.ungelistet` | eine Datei im Baum steht nicht in der Positivliste | `Datei ohne Eintrag` |
| 8 | `paket.fehlt_im_baum` | ein gelistetes Ziel fehlt im Baum | `Gelistete Datei fehlt` |
| 9 | `paket.modus_schreibbar` | ein Eintrag des gestuften Baums (Ordner, Programm oder Datei) ist für die Gruppe oder die Welt schreibbar (`Modus & 0o022 != 0`) | `Eintrag ist fuer Gruppe oder Welt schreibbar` |

Eine ausgeschlossene, nicht gelistete Datei im Baum ergibt `paket.ausschluss_getroffen`, nicht `paket.ungelistet`: Stufe 6 kommt vor Stufe 7.

**Modi im gestuften Baum (Stufe 9; Nachtrag 20.11.2026, an earlier test run).** Der Bau setzt jeden Modus selbst und unabhängig von der `umask` des Bauenden: Ordner 0755, Programme und Dienste (Art `programm`, `dienst`) 0755, übrige Dateien 0644, alle `root:root` (der Bau-Befehl `rust/paket.sh` setzt `umask 022`, und `rust/paket/bau.py` setzt danach den Modus jedes Eintrags der Stufe, auch des Wurzelordners und von `DEBIAN/`). Stufe 9 ist die Gegenprobe darauf: Sie liest die Modi des gestuften Baums und lehnt jeden Eintrag ab, der für die Gruppe oder die Welt schreibbar ist. Ein Bau unter `umask 002` ergibt dieselben Modi wie unter `umask 022` (Test in `rust/paket/test_bau.py`, Messung in der VM). Im Fall der Form `liste` steht der Baum der Modi im optionalen Feld `modi` (Pfad, Ordner mit `/` am Ende, Modus als Oktaltext); ohne das Feld entfällt die Stufe. Fälle: `liste-modus-*`. `manifest.json` im Baum (an dem Ort jeder Plattform) ist die einzige Datei, die nicht in der Positivliste steht. Fehlt ein Ziel, entsteht kein Teilpaket.

**Die Attrappe** (aus) gibt es nur in Testbauten. Das erzwingt der Vertrag dreifach: Der Bau schaltet das Merkmal `attrappe` im Auslieferungsbau nicht ein (Schritt 2); das Manifest eines Auslieferungsbaus mit diesem Merkmal ist ungültig (Stufe 16, Positivliste der Merkmale); und die Datei der Attrappe steht in der Ausschlussliste (Stufe 5). Die Annahme: Das Merkmal heißt `attrappe` und die Datei `bin/wb-attrappe.exe`; der Baustein Einschluss bestätigt die Namen (Annahme 5).

### Lieferumfang Windows und Kreuzbau-Tor (Nachtrag 01.12.2026)

Herkunft: Entscheid des Orchestrators, 01.12.2026.

**Die Datei.** Die Positivliste des Windows-Pakets liegt unter `rust/paket/windows-x64/lieferumfang.txt`. Sie hat die Form der Positivliste des deb (Abschnitt „Positivliste und Ausschlussliste“): eine Zeile `<art> <ziel> <quelle>`, Quelle `bin:<crate>:<programm>`, `datei:<pfad>` oder `erzeugt:sbom`, Kommentar mit `#`. Die Ziele liegen unter dem Produktordner: `bin/<programm>.exe`, `lizenzen/sbom.cdx.json` und die Policy-Vorlage `vorlage/copilot-policy-wb-gate.json` (Vertrag `gate`, Abschnitt 10; Abschnitt „Anleitung für die IT: die Policy-Vorlage für copilot setzen“). alt: „`bin/<programm>.exe` und `lizenzen/sbom.cdx.json`“. Ein Programm, das unter Windows nicht gebaut wird oder noch nicht arbeitet (etwa `halter`, `anmelden`, `werkbank-pruefen`, die Teile des Linux-Einschlusses), steht nicht als Zeile in der Datei, sondern als Kommentar mit Grund. Offene Fragen an den Vertrag stehen in der Datei als Kommentar mit Frage.

**Die einzige Quelle.** Die Datei ist die einzige Quelle dafür, welche Crates das Windows-Paket enthält. Der Paketbau (Schritte 2 und 4) und das Kreuzbau-Tor lesen sie; keine zweite Liste von Crates darf es geben. Ein neues Programm des Windows-Pakets bekommt eine Zeile in dieser Datei und ist damit zugleich im Kreuzbau-Tor.

**Der Leser.** `python3 -I rust/paket/kreuzbau-crates.py windows-x64` liest die Datei und schreibt eine Crate je Zeile, sortiert, auf stdout: die Crates der `bin:`-Quellen und jede Crate des Workspace, von der sie für das Ziel ihres Programms abhängen (Absatz „Ziel je Programm“ unten; Entscheid des Orchestrators, 05.12.2026; alt: „für `x86_64-pc-windows-msvc` abhängen“), je Ziel mit `cargo metadata --format-version 1 --offline --locked --filter-platform <ziel>`, zuerst für `x86_64-pc-windows-msvc` (alt: nur `cargo metadata --format-version 1 --offline --locked --filter-platform x86_64-pc-windows-msvc`; gezählt werden normale und Bau-Abhängigkeiten, nicht Abhängigkeiten nur für Tests, weil das Paket sie nie enthält). Herkunft des Ziels: Entscheid des Orchestrators, 02.12.2026 (das Tor für msvc ist bindend); alt: „für `x86_64-pc-windows-gnu` abhängen (`cargo metadata --format-version 1 --offline --locked --filter-platform x86_64-pc-windows-gnu`)“. Er nutzt nur die Standardbibliothek. Er schreibt nur bei Exit 0 auf stdout. Exit `64` Aufruf falsch (genau ein Argument, eine bekannte Plattform); `65` die Datei fehlt, ist leer oder hat keine `bin:`-Quelle, hat eine Zeile in falscher Form, nennt eine Crate, die kein Mitglied des Workspace ist, oder ein Programm, das die Crate nicht hat; `70` `cargo metadata` scheitert (auch bei fehlender oder veralteter `Cargo.lock`); `127` `cargo` fehlt. Jeder Exit ungleich 0 und jede leere Ausgabe macht das Tor rot. Die Tests stehen in `rust/paket/test_bau.py` (Klasse `Kreuzbau`).

**Ziel je Programm (Nachtrag 05.12.2026).** Herkunft: Entscheid des Orchestrators, 05.12.2026. Das Paket baut `bin/modellweg.exe` für
`x86_64-pc-windows-gnu` und jedes andere Programm für `x86_64-pc-windows-msvc`. Grund: Nur der gnu-Bau trägt Betriebsart 2 mit OpenSSL
aus der Quelle; unter msvc baut `modellweg` ohne sie und lehnt sie beim Start ab (Vertrag `modellweg`, Abschnitt 17a.10, Punkt 9,
Lieferziel). Das Ziel steht in genau einer Tabelle: `PROGRAMM_ZIELE` in `rust/paket/kreuzbau-crates.py`, mit genau einem Eintrag
`modellweg` -> `x86_64-pc-windows-gnu`. Der Schlüssel ist der Programmname der Quelle `bin:<crate>:<programm>`, wortgleich. Ein Programm,
das die Tabelle nicht nennt, hat das Ziel `x86_64-pc-windows-msvc`; nie umgekehrt. Jeder Leser des Ziels nimmt es nur aus dieser Tabelle,
über die Funktion `ziel_von` des Lesers:

- **Kreuzbau-Tor.** `kreuzbau-crates.py windows-x64` folgt für jedes Programm dem Graphen seines Ziels und gibt die Vereinigung aus.
- **Bau der Programme** (Schritt 2 und Tor `crt`). `python3 -I rust/paket/kreuzbau-crates.py --programme windows-x64` schreibt je Quelle
  `bin:` eine Zeile `<crate> <programm> <ziel>`, sortiert nach Programm, und ruft kein `cargo` auf. Exit 64 bei falschem Aufruf, 65 bei einer
  Liste wie oben; nur bei Exit 0 steht etwas auf stdout.
- **Stufen** (`bau.py stufen-windows`, Schritte 4 bis 6). Ein Programm mit dem Ziel gnu kommt aus `--bindir-gnu`, nie aus `--bindir`.
  Ohne `--bindir-gnu` endet der Befehl vor dem Stufen mit 65 und `paket.bindir_gnu_fehlt`, auch mit `--geruest` (alt: „fehlt seine
  Quelle (`paket.quelle_fehlt`; mit `--geruest` ein Eintrag unter `fehlend`)“). Fehlt ein Dienst aus `DIENSTE` in der Stufe
  (`paket.dienst_fehlt`) oder ein eigenes Programm mit der Quelle `bin:` (`paket.programm_fehlt`), endet der Befehl mit 65 ohne Stufe,
  auch mit `--geruest`. Nennt die Tabelle ein anderes
  Ziel, endet der Befehl mit 65 und `paket.ziel_unbekannt`; ist sie nicht lesbar, mit 70 und `paket.ziel_unbekannt`.
- **`bau.py crt` und der MSI-Bau** (Schritt 7). Abschnitt „Kreuzbau für msvc und C-Laufzeit“, Absatz „Regeln für die gnu-Datei“.
- **Statische Importe der Stufe** (`bau.py statische-importe`, nach Schritt 6, vor `wxs`; Entscheid des Orchestrators, 12.12.2026).
  Der Befehl ruft Teil (b) von `rust/crates/dllsuche/tests/statische_importe.rs` mit `WB_WINDOWS_BIN=<stufe>` und `--ignored` auf: die
  Importtabellen (normal und verzögert) jedes Programms der Zeilen `.exe` der Positivliste, unter `bin\` und `lib\`, gegen die geschlossene
  Liste des Crates `dllsuche`. Er schreibt genau eine Zeile `statische_importe_rc=<rc> programme=<n> soll=<s>` auf stdout; `n` ist die Zahl
  der festen Zeile `statische_importe|programme=<n>` des Tests (`-`, wenn sie fehlt oder doppelt ist), `s` die Zahl der Zeilen `.exe` der
  Positivliste. Grün (0) nur, wenn der Test grün ist, die feste Zeile genau einmal steht und `n` gleich `s` und größer als 0 ist; sonst 65
  (`paket.importe_rot`, `paket.importe_zeile_fehlt`, `paket.importe_zeile_doppelt`, `paket.importe_zahl`), ohne Stufenordner 66
  (`paket.importe_stufe_fehlt`). Rot hält die Auslieferung an: ohne 0 entstehen weder `wxs` noch MSI. Eine leere oder halbe Stufe ist nie grün.

`bau.py` lädt die Tabelle aus der Datei neben sich (`LESER_DATEI`) und erst dann, wenn es ein Ziel braucht; `fremd` und `lieferliste`
laufen ohne sie. Tests: `rust/paket/test_bau.py`, Klassen `Kreuzbau` (Graph je Ziel, `--programme`, die echte Liste), `CrtZielJeProgramm`
(genau ein Eintrag, Rückfall auf msvc) und `MsiBau` (Stufen aus `--bindir-gnu`, `crt` im MSI-Bau nach dem Programm der Positivliste).

**Das Tor.** Das Kreuzbau-Tor führt `cargo clippy --locked --target x86_64-pc-windows-gnu --all-targets -p <crate> ... -- -D warnings` für die Crates dieser Ausgabe aus und nie mit `--workspace`, weil Crates nur für Linux (zum Beispiel `halter`) unter Windows nicht bauen sollen. Fehlt das Ziel oder der Linker, ist das Tor rot (fail closed). Das Tor selbst liegt im Bauablauf auf dem Linux-Bauhost und nicht in diesem Vertrag; dieser Nachtrag legt nur fest, woher seine Crate-Liste kommt.

**Verhältnis zu den Pflichtdateien.** Die Pflichtdateien des Manifests (Abschnitt „Manifest“) sind die Untergrenze, die Positivliste ist die Obergrenze des Pakets. Eine Pflichtdatei, die in der Positivliste keine Zeile hat, kann nie im Paket liegen: Der Bau endet dann an der Prüfung der Pflichtdateien (`paket.pflichtdatei_fehlt`). Das ist beabsichtigt, solange das Programm fehlt oder unter Windows nicht arbeitet. Stand 01.12.2026 (Programm `wb`, Abschnitt „Das Programm wb unter Windows“) hat jede der vier Pflichtdateien eine Zeile in der Liste: `bin/wb.exe` hat die Zeile `programm bin/wb.exe bin:werkbank-pruefen:wb`, `lib/wb-halter.exe` die Zeile `dienst lib/wb-halter.exe bin:halter:werkbank-halter`. Test: `LieferlisteEcht` in `rust/paket/test_bau.py`. alt: „Stand 01.12.2026 (Paketschritt des Halters, Teil A) fehlt eine der vier Pflichtdateien in der Liste: `bin/wb.exe` (kein Crate hat ein Programm `wb`).“ Älter: „Stand 01.12.2026 fehlen zwei der vier Pflichtdateien in der Liste: `bin/wb.exe` (kein Crate hat ein Programm `wb`) und `bin/wb-halter.exe` (`werkbank-halter` endet unter Windows sofort).“ Das Kreuzbau-Tor prüft nur, was die Liste nennt, und ersetzt die Prüfung der Pflichtdateien nicht.

**Tor für msvc neben gnu** (Entscheid des Orchestrators, 01.12.2026; Abschnitt „Kreuzbau für msvc und C-Laufzeit“). Neben dem Tor für `x86_64-pc-windows-gnu` läuft ein zweites Tor für `x86_64-pc-windows-msvc` mit derselben Crate-Liste: `cargo-xwin clippy --locked --target x86_64-pc-windows-msvc --all-targets -p <crate> ... -- -D warnings`. Fehlen das Ziel oder der Werkzeugordner von `xwin`, oder ist dessen Prüfung rot, ist das Tor rot (fail closed). Das Tor für gnu bleibt, bis das Tor für msvc zweimal grün war; danach entscheidet der Orchestrator über das Tor für gnu. Seit dem Entscheid des Orchestrators vom 02.12.2026 ist das Tor für msvc bindend; das Tor für gnu läuft als zweite Probe weiter, über sein Ende entscheidet der Orchestrator. Der Leser `kreuzbau-crates.py` filtert für `x86_64-pc-windows-msvc` (Absatz „Der Leser“); das Tor für gnu nimmt dieselbe Liste. Gemessen am 02.12.2026 ist die Liste für beide Ziele gleich (28 Crates). alt: „Der Leser `kreuzbau-crates.py` filtert bis dahin für `x86_64-pc-windows-gnu`; gemessen am 01.12.2026 ist die Liste für beide Ziele gleich (27 Crates).“ Beide Tore liegen im Bauablauf des Linux-Bauhosts, nicht in diesem Vertrag.

### Leere git-Konfiguration unter Windows (Nachtrag 16.12.2026)

Das MSI liefert eine leere Datei `leer.gitconfig` (0 Byte) in der Wurzel des Produktordners, nicht in `bin\` und nicht in `lib\`; Zeile
`daten leer.gitconfig datei:paket/windows-x64/leer.gitconfig` in `lieferumfang.txt`. Sie erbt Besitzer und Liste des Produktordners wie
die Programme: Besitzer die Administratoren, geschützte Liste `ORDNER_RECHTE` (`bau.py`), Schreiben nur für SYSTEM und die Administratoren, alle anderen nur Lesen und Ausführen; eine eigene Liste an der Datei gibt es nicht. `lauf` prüft das mit `winsys::gitordner::nur_verwaltung_schreibt`. `lauf` setzt sie unter Windows für jeden git-Aufruf des Hosts als `GIT_CONFIG_GLOBAL` und prüft vorher: die Datei ist da,
ist kein Reparse-Punkt, ist eine reguläre Datei mit Größe 0, Besitzer und Liste wie bei den Programmen; sonst startet git nicht, mit einem
Code (Vertrag `start`, Zweig des git-Netzes unter Windows). Den Produktordner bildet `lauf` zwei Ebenen über seinem Programm, wie für
`lib\bun\bun.exe`. Unter Linux tritt `/dev/null` an ihre Stelle; das deb liefert dafür nichts (Entscheid des Orchestrators, 16.12.2026).
Fälle: `test_bau.py`, Klasse `LeereGitKonfig`; in der Windows-VM nach der Installation `Get-Acl` auf `<Produktordner>\leer.gitconfig`: Besitzer Administratoren oder SYSTEM, Größe 0, kein Reparse-Punkt, Schreiben nur für SYSTEM und die Administratoren (nicht gemessen).

### Ort des Halterprogramms unter Windows (Nachtrag W10, 01.12.2026)

Herkunft: Entscheid des Orchestrators, 01.12.2026, W10 (Plan „Halter unter Windows“, Schritt H-W1). Das Programm des Halters liegt im
Windows-Paket unter `lib\wb-halter.exe`, nicht unter `bin\`. alt: `bin/wb-halter.exe` (Abschnitt „Manifest“, Pflichtdateien von
`windows-x64`, Art `dienst`). Grund: Die Person startet den Halter nie selbst; ihn startet die Dienststeuerung als `NT SERVICE\wb-halter`.
Das folgt derselben Regel wie die Laufzeit Bun: Programme, die die Person nicht selbst aufruft, liegen in `lib/` (Entscheid des
Orchestrators, 01.12.2026, Abschnitt „Gelieferte Laufzeit Bun für pi“).

**Nachgezogen mit dem Paketschritt des Halters, Teil A (01.12.2026).** Die Zeile der Pflichtdateien im Abschnitt „Manifest“
(`lib/wb-halter.exe`), `PFLICHTDATEIEN` in `referenz.py`, der Kommentar in `rust/paket/windows-x64/lieferumfang.txt` (Frage 2) und die
Fälle in `rust/spec/paket/` (`manifest-*`, `liste-*`) nennen jetzt `lib/wb-halter.exe`; der neue Fall
`manifest-pflichtdatei-halter-alter-ort` belegt, dass der alte Ort nicht mehr zählt. Die Zeile
`dienst lib/wb-halter.exe bin:halter:werkbank-halter` steht in der Positivliste; der Schlüssel unter `LocalDumps` heißt `wb-halter.exe`
(Abschnitt „Ausschlussliste und LocalDumps des Windows-Pakets“). Dienstname und Konto bleiben: Dienst `wb-halter`, Konto
`NT SERVICE\wb-halter`. alt: „Die Zeile der Pflichtdateien im Abschnitt „Manifest“, der Kommentar in
`rust/paket/windows-x64/lieferumfang.txt` (Frage 2) und die Fälle in `rust/spec/paket/` (`manifest-pflichtdatei-*`, `liste-*`) nennen
weiter `bin/wb-halter.exe`. […] Bis dahin ist der Halter keine Datei des Windows-Pakets; die Prüfung der Pflichtdateien endet für ihn
weiter mit `paket.pflichtdatei_fehlt`.“

**Was der Paketschritt mitnimmt** (Verweis, keine Festlegung dieses Nachtrags): Der Halter-Vertrag, Abschnitt 2.2a, verlangt vom MSI den
Ordner `%ProgramData%\agent-workbench\halter` und `halter.json` mit geschützter Liste und Prüfung im Tor des MSI-Baus, `DumpCount` 0 unter
`LocalDumps\wb-halter.exe`, die Ereignisquelle `wb-halter`, den Dienstrahmen (`RequiredPrivileges`, Stop, Wiederanlauf, `wb-modellweg`
hängt an `wb-halter`) und das Entfernen nach W8. Die Tabelle der Orte in Teil B nennt seit dem Paketschritt, Teil A, den Ort
`%ProgramData%\agent-workbench\halter\` des Halter-Vertrags (alt: `%ProgramData%\Werkbank\halter\` mit „nur `NT SERVICE\wb-halter`“);
die SDDL, der Dienstrahmen und OPEN 8 (Deinstallation) bleiben beim MSI-Bau (Teil B des Paketschritts; Halter-Vertrag, OPEN 28).

### Das Programm wb unter Windows (Nachtrag 01.12.2026)

Herkunft: Entscheid des Orchestrators, 01.12.2026 (Entscheide zu H-W8, Punkte 4 und 5). Die Pflichtdatei `bin/wb.exe` ist das zweite
Programm `wb` des Crates `werkbank-pruefen` (`[[bin]] name = "wb"`, Quelle `src/bin/wb.rs`; der Aufruf und die Unterbefehle stehen
in `src/wb.rs` und `src/wb/`). Zeile der Positivliste: `programm bin/wb.exe bin:werkbank-pruefen:wb`. alt: „kein Crate hat ein Programm
`wb`“ (Frage 1 in `rust/paket/windows-x64/lieferumfang.txt`). Das Programm `werkbank-pruefen` bleibt das Programm für Ubuntu; unter
Windows endet es weiter mit 2. Außerhalb von Windows endet `wb` bei jedem Aufruf mit 2 und der Zeile `wb: nicht verfuegbar: only on
Windows` auf stderr, außer `wb vorgabe …` (Teil „wb vorgabe“ unten; Projektentscheid, 15.12.2026). alt: „bei jedem Aufruf
mit 2“. Ob das Ubuntu-Paket `wb` ausliefert, ist offen (Inhaber paket).

`wb` ist kein Sammelprogramm (Entscheid des Orchestrators, 03.12.2026): Es trägt nur die Unterbefehle der Tabelle unten, keine für Hooks
und Brain, und es ist nicht der Prüfpunkt der Fassung in den Außentests. AT-4 und AT-13 rufen `werkbank-kern --version` (OPEN 50 bis 52).

Der erste Schritt der `main` unter Windows ist `dllsuche::haerten("wb")` (Exit 5, wenn das scheitert), wie bei den anderen Programmen.
`wb` hält kein Geheimnis und hat deshalb keine Startprüfung und keine Zeile in `localdumps.txt`. Alles, was den Rechner liest, läuft über
`winsys`, die Ladeprüfung der C-Laufzeit über `plattform::sys::laufzeit_pruefen` (Prüfung `laufzeit`); `wb` hat kein eigenes `unsafe`
(Entscheid des Orchestrators, 03.12.2026; alt: „Alles, was den Rechner liest, läuft über `winsys`“).

**Unterbefehle und Codes.** Jede Zeile ist ASCII, höchstens 200 Byte, LF. Eine Zeile `wb.*` nennt nie einen Pfad, eine SID oder einen
Namen. Ein Argument, das kein Unicode ist, gilt als falscher Aufruf.

| Aufruf | Ergebnis |
|---|---|
| `wb --version` | rc 0, stdout `wb <fassung>` (die Fassung des Crates; kein Außentest prüft sie, siehe Offen c) |
| `wb pruefen` | der Prüfbefehl (Abschnitt „Gemeinsam: Prüfbefehl“), sechs Prüfungen, rc 0, 1 oder 20 (Entscheid des Orchestrators, 03.12.2026; alt: fünf) |
| `wb pruefen <argument>` | rc 64, stderr `pruef.aufruf` |
| `wb lizenzen` | rc 0, die Stückliste nach Abschnitt „Stückliste (A75)“ auf stdout, gelesen aus `lizenzen\sbom.cdx.json` des Produktordners (der Ordner über `bin\`) |
| `wb stelle einrichten` | rc 69, `wb.baustein_fehlt` mit `(stelle)`: das Programm der Stelle wird für Windows nicht gebaut |
| `wb laufordner anlegen <konto>` | der Laufordner einer Person und, daneben, ihr Protokollordner (unten) |
| `wb vorgabe pruefen [<konto>]` | rc 0 oder 1, je Datei der Admins eine Zeile `wb.vorgabe_*` und eine Schlusszeile auf stdout (Teil „wb vorgabe“); `<konto>` nur unter Windows |
| `wb vorgabe zeigen [<konto>]` | rc 0 oder 1, die Werte der Dateien der Admins ohne Geheimnisse auf stdout (Teil „wb vorgabe“); `<konto>` nur unter Windows |
| `wb vorgabe zeigen --alle` | rc 0 oder 1, je Schlüssel des Katalogs von `regelebenen` eine Zeile mit Vorgabe, Wert der Firma, wirksamem Wert, Herkunft und dem Wert des Dienstes, dann eine Schlusszeile (Teil „wb vorgabe“; A30, A134; Entscheid des Orchestrators, 17.12.2026); ohne `<konto>`, unter Windows und Linux |
| `wb vorgabe setzen harness <name> <programm> [--ordner <pfad>]…` | nur Windows: trägt eine Harness in `admin\harness.json` ein, rc 0 `wb.vorgabe_gesetzt` (Teil „wb vorgabe“) |
| `wb vorgabe setzen route-lokal <konto> --ziel <url> --modell <name>` | nur Windows: setzt die Route `lokal` in `lauf\<SID>\vorgabe.json` der Person, rc 0 `wb.vorgabe_gesetzt` (Teil „wb vorgabe“; Nachtrag 16.12.2026) |
| `wb vorgabe setzen schluessel <konto> <route> <pfad>` | nur Windows: setzt den Pfad der Schlüsseldatei `schluessel.<route>` in `lauf\<SID>\lauf.json` der Person, ohne die Schlüsseldatei zu öffnen, rc 0 `wb.vorgabe_gesetzt` (Teil „wb vorgabe“; Nachtrag 16.12.2026) |
| `wb vorgabe setzen zielrepo <konto> <url>` | nur Linux: trägt die Normalform von `<url>` in `push_tor.zielrepos` von `/var/lib/werkbank/ausfuhrtor/<uid>/optionen.json` der Person ein, rc 0 `wb.vorgabe_gesetzt` oder `wb.vorgabe_schon_eingetragen` (Teil „wb vorgabe“; Nachtrag 16.12.2026) |
| `wb vorgabe setzen repo-projekt <konto> <url> <projekt>` | nur Linux: ordnet die Normalform von `<url>` in `push_tor.repo_projekte` derselben `optionen.json` der Person dem Projekt `<projekt>` zu, rc 0 `wb.vorgabe_gesetzt` oder `wb.vorgabe_schon_eingetragen`, dazu wahlweise `wb.vorgabe_ersetzt` und `wb.vorgabe_ziel_fehlt` (Teil „wb vorgabe“; Nachtrag 16.12.2026) |
| `wb vorgabe` mit jedem anderen Argument, unter Linux auch mit `<konto>` oder einem anderen `setzen` als `setzen zielrepo` und `setzen repo-projekt`, unter Windows auch mit `setzen zielrepo` oder `setzen repo-projekt` | rc 64, stderr `wb.aufruf`. alt: „`wb vorgabe` mit jedem anderen Argument, unter Linux auch mit `<konto>` oder einem anderen `setzen` als `setzen zielrepo`, unter Windows auch mit `setzen zielrepo`“. Älter: „`wb vorgabe` mit jedem anderen Argument, unter Linux auch mit `<konto>` oder `setzen`“ |
| `wb halter einrichten <konto>` | eine Person in `halter.json` eintragen und beide Dienste neu starten (Abschnitt „Halter einrichten“) |
| jeder andere Aufruf, auch ohne Argument | rc 64, stderr `wb.aufruf` |

| Code | rc | Satz (fest, ASCII, stderr) |
|---|---|---|
| `wb.aufruf` | 64 | `Das Programm kennt diesen Aufruf nicht.` |
| `wb.nicht_erhoeht` | 77 | `Der Befehl verlangt die Rechte eines Administrators.` |
| `wb.konto_unbekannt` | 67 | `Das Konto ist auf diesem Rechner nicht bekannt.` |
| `wb.keine_person` | 65 | `Die SID ist nicht die eines Kontos einer Person.` |
| `wb.konto_nicht_pruefbar` | 69 | `Das System kann das Konto der SID nicht pruefen.` (die Abfrage `LookupAccountSidW` scheitert, etwa bei einer Domäne außer Reichweite; nichts ist angelegt) |
| `wb.paketordner_fehlt` | 69 | `Der Ordner des Pakets fehlt; MSI reparieren oder neu installieren.` (`%ProgramData%\agent-workbench` oder `lauf\` fehlt) |
| `wb.paketordner_unsicher` | 69 | `Der Ordner des Pakets ist umgelenkt oder nicht in der Hand der Administratoren; MSI reparieren oder neu installieren.` (`%ProgramData%\agent-workbench` ist ein Reparse-Punkt oder umgelenkt, hat einen anderen Besitzer als Administratoren oder `SYSTEM` oder eine offene Liste; nichts ist angelegt) |
| `wb.ort_fremd` | 69 | `Der Ort des Pakets ist nicht bestimmbar oder liegt nicht auf dem Laufwerk von Windows.` (`%ProgramData%` ist nicht zu bestimmen oder hat eine andere Form, oder die Ebene, `lauf\` oder der neue Ordner liegt nicht auf dem Volume des Windows-Verzeichnisses; nichts ist angelegt; Entscheid des Orchestrators, 02.12.2026) |
| `wb.laufordner_besteht` | 73 | `Der Laufordner der Person besteht schon.` (nur wenn auch der Protokollordner besteht; besteht nur einer, wird der andere angelegt, der Befehl endet mit 0; Projektentscheid, 05.12.2026; alt: „besteht der Laufordner“) |
| `wb.protokollordner` | 69 | `Der Protokollordner der Person fehlt im Paket oder seine Liste weicht ab; nichts ist ueberschrieben.` (`%ProgramData%\agent-workbench\protokoll\` fehlt, oder die Liste, die nach dem Anlegen zurückgelesen wird, ist nicht die des Vertrags; der Laufordner der Person ist da schon angelegt; Projektentscheid, 05.12.2026) |
| `wb.baustein_fehlt` | 69 | `Ein Baustein fehlt unter Windows noch (<baustein>).` mit `<baustein>` gleich `stelle` (alt: „`stelle` oder `protokollordner`, bis `winsys` einen Aufruf hat, der eine Liste mit dem Recht ‚ändern‘ für die Person anlegt“; älter: „nur `stelle`“; älter: „aus `paketordner`, `stelle`“; am ältesten: „aus `erhoeht`, `laufordner_anlegen`, `stelle`“) |
| `wb.system` | 70 | `Ein Aufruf des Systems scheiterte.` |
| `wb.stueckliste_fehlt` | 66 | `Die Stueckliste des Pakets fehlt oder ist nicht lesbar.` (auch über 4 MiB) |
| `wb.stueckliste_form` | 65 | `Die Stueckliste des Pakets hat eine falsche Form.` |
| `wb.laufordner_angelegt` | 0 | `Der Laufordner der Person ist angelegt.` (stdout), danach je Elternordner von Schritt 7 `wb.elternordner_gesetzt: <pfad>` oder `wb.elternordner_bestand: <pfad>` |
| `wb.eltern_gesperrt` | 69 | `Das Konto darf die Liste eines Elternordners einer Projektwurzel nicht aendern; kein Eintrag ist geaendert, die Laufdateien sind angelegt.` (Schritt 7, Fehler 5) |
| `wb.eltern_ordner` | 69 | `Ein Elternordner einer Projektwurzel fehlt, ist umgelenkt oder kein Ordner; kein Eintrag ist geaendert, die Laufdateien sind angelegt.` (Schritt 7) |

**`wb lizenzen`.** Die Datei hat die Form, die `rust/paket/bau.py` (`sbom_schreiben`) schreibt: jede Komponente mit `name`, `version`,
genau einer Lizenz mit `expression` und `purl` gleich `pkg:cargo/<name>@<version>`; die Herkunft ist dann `crates.io`. Ein doppelter
Schlüssel, ein leeres oder fehlendes `components`, eine Komponente mit verletzter Form (Zeichenvorrat und Längen des Abschnitts
„Stückliste“) oder derselbe Name in derselben Fassung zweimal ergeben `wb.stueckliste_form`, und es erscheint keine Zeile der Liste.

**`wb pruefen` heute.** Die Bewertung der sechs Prüfungen ist umgesetzt (Reihenfolge, Sätze, rc 0, 1 und 20 mit beiden Gegenproben;
ein `einst.*`-Code ohne die Form `einst.` und 1 bis 48 Zeichen aus `[a-z0-9_]` gilt als `nicht_pruefbar`). Gesammelt wird unter Windows nur
`laufzeit` (Entscheid des Orchestrators, 03.12.2026). Das Sammeln der anderen fehlt noch: `halter` und `wfp` brauchen den Dienstrahmen (H-W2), `einstellungen`,
`vault` und `paketstand` eigene Leser. Bis dahin meldet jede dieser fünf Prüfungen `nicht_pruefbar`, und `wb pruefen` endet mit rc 1 und
`pruef.rot: 5 Befunde.`, mit einem Befund der Laufzeit `pruef.rot: 6 Befunde.` (rot, nie still grün). alt: „Die Bewertung der fünf
Prüfungen ist umgesetzt […] Bis dahin meldet jede der fünf Prüfungen `nicht_pruefbar`, und `wb pruefen` endet mit rc 1 und
`pruef.rot: 5 Befunde.`“. Der
`paketstand` wird heute nur auf der Ebene des Manifests bewertet; die Zeilen `testbau`, `version` und je Datei folgen mit dem Leser.

**wb vorgabe** (Nachtrag 15.12.2026, Projektentscheid: zuerst nur lesend; Abstimmung mit dem Inhaber paket offen). Die
Konsole der Admins für Pilot und Team-Test. `wb vorgabe pruefen` und `wb vorgabe zeigen` ändern nichts am Rechner und laufen unter
Windows und unter Linux (auch macOS, dort mit der Liste von Linux). Sie verlangen keine erhöhten Rechte; eine Datei, die das Konto
nicht lesen darf, ergibt ihren Code (`wb.vorgabe_unsicher` oder `wb.vorgabe_system`). Schreibende Unterbefehle sind
`wb vorgabe setzen harness` (unten; Projektentscheid, 15.12.2026), `wb vorgabe setzen route-lokal` und
`wb vorgabe setzen schluessel` (beide unten; Nachtrag 16.12.2026) unter Windows sowie `wb vorgabe setzen zielrepo` und
`wb vorgabe setzen repo-projekt` (beide unten; Nachtrag 16.12.2026) unter Linux. alt: „… sowie `wb vorgabe setzen zielrepo` (unten;
Nachtrag 16.12.2026) unter Linux.“ Älter: „`wb vorgabe setzen harness` (unten; Projektentscheid, 15.12.2026), `wb vorgabe setzen route-lokal` und
`wb vorgabe setzen schluessel` (beide unten; Nachtrag 16.12.2026).“ Noch älter: „`wb vorgabe setzen harness` (unten; Projektentscheid,
15.12.2026) und `wb vorgabe setzen route-lokal` (unten; Nachtrag 16.12.2026).“
`setzen` für `firmenvorgabe` und `effort` ist offen (Vorschlag für nach dem Pilot). alt: „Der einzige schreibende Unterbefehl ist
`wb vorgabe setzen harness` (unten; Projektentscheid, 15.12.2026). `setzen` für `route-lokal`, `firmenvorgabe` und `effort` ist offen
(Vorschlag für nach dem Pilot).“

Jede Form prüft der Leser des Produkts, kein zweiter Parser in `wb` (Quelle `src/wb/vorgabe.rs`). Die Dateien in fester Reihenfolge:

| Datei (Name in den Zeilen) | Windows | Linux | Nötig | Leser |
|---|---|---|---|---|
| `firmenvorgabe` | `%ProgramData%\agent-workbench\admin\firmenvorgabe.json` | `/etc/werkbank/vorgabe/firmenvorgabe.json` | nein | `vorgabe_leser::pruefen_oder_fehlt` mit `Eigner::helfer()` (Eigner, Liste, Form) |
| `harness` | `%ProgramData%\agent-workbench\admin\harness.json` | — | ja | `laufdateien::harness_datei`, geöffnet mit `winsys::verwaltet_oeffnen_leser` und den Benutzern als einzigem Leser (die Liste von `admin\`; ein Eintrag einer Person ergibt `wb.vorgabe_unsicher`) |
| `halter` | `%ProgramData%\agent-workbench\halter\halter.json` | `/etc/werkbank/halter.json` | ja | `halter::konfig::lesen_als` (Form 2.2a oder 2.3a); Windows geöffnet mit `winsys::verwaltet_oeffnen_leser` und den Lesern von `halter::start_windows::leser` |
| `anker` | — | `/etc/werkbank/anker/stamm.json` | nein | nicht eingebunden: `wb.vorgabe_leser_fehlt` |
| `lauf` | `lauf\<SID>\lauf.json`, nur mit `<konto>` | `/etc/werkbank/lauf.json` | ja | `lauf::konfig_form::lesen_text_windows` (Windows, geöffnet mit `winsys::verwaltet_oeffnen` und der Person als Leser) bzw. `lauf::konfig::lesen_text` (Linux, Regel wie bei `vorgabe`); höchstens `lauf::konfig_form::KONFIG_MAX` Byte. Eine falsche Form ist `wb.vorgabe_form` mit dem Code `lauf.konfig_kaputt`, weil der Leser keinen eigenen Code gibt; Crate `lauf` ohne `voll` (Vorgabe 15.12.2026). alt: „nicht eingebunden (der Leser liegt im Crate `lauf`): `wb.vorgabe_leser_fehlt`“ |
| `vorgabe` | `lauf\<SID>\vorgabe.json`, nur mit `<konto>` | `/etc/werkbank/vorgabe.json` | ja | `einstellungen::lesen` (Vertrag 2), höchstens 65536 Byte; Windows geöffnet mit `winsys::verwaltet_oeffnen` und der Person als Leser |
| `einschluss` | `lauf\<SID>\einschluss.json`, nur mit `<konto>` | — | ja | `einschluss::konfig_windows::lesen` (Stufen 1 bis 9; die Stufen 10 bis 13 prüft erst „Lauf starten“) |

Unter Linux öffnet `wb` `halter.json`, `lauf.json` und `vorgabe.json` erst, wenn Ordner und Datei nach `lstat` kein Link sind, root gehören und
nicht für Gruppe und andere schreibbar sind; sonst `wb.vorgabe_unsicher`. `<konto>` wird wie in Schritt 3 von `wb laufordner
anlegen` aufgelöst. Ist es keine Person oder nicht prüfbar, steht statt der Dateien der Person die Zeile `wb.vorgabe_konto` und zählt als
Befund.

`wb vorgabe pruefen`: je Datei eine Zeile `<code>: <satz> (<datei>).`, bei `wb.vorgabe_form` mit dem Code des Lesers, wo er einen hat
(`(<datei>, <code des lesers>)`). Jede Zeile ist ASCII, höchstens 200 Byte, ohne Pfad, SID, Namen und Inhalt. Danach genau eine
Schlusszeile.

| Code | rc-Beitrag | Satz (fest, ASCII, stdout) |
|---|---|---|
| `wb.vorgabe_gut` | 0 | `Die Datei hat die Form ihres Vertrags (<datei>).` |
| `wb.vorgabe_fehlt_erlaubt` | 0 | `Die Datei fehlt; sie ist nicht noetig (<datei>).` |
| `wb.vorgabe_fehlt` | 1 | `Die Datei fehlt; sie ist noetig (<datei>).` |
| `wb.vorgabe_unsicher` | 1 | `Die Datei ist umgelenkt oder nicht in der Hand der Administratoren (<datei>).` |
| `wb.vorgabe_form` | 1 | `Die Datei hat eine falsche Form (<datei>).` oder `(<datei>, <code des lesers>)` |
| `wb.vorgabe_leser_fehlt` | 1 | `Der Leser des Produkts ist in wb noch nicht eingebunden (<datei>).` (rot, nie still grün) |
| `wb.vorgabe_system` | 1 | `Ein Aufruf des Systems scheiterte (<datei>).` |
| `wb.vorgabe_konto` | 1 | `Das Konto ist keine Person dieses Rechners oder nicht pruefbar.` |
| `wb.vorgabe_gruen` | rc 0 | `Jede Datei ist gut.` (Schlusszeile) |
| `wb.vorgabe_rot` | rc 1 | `<n> Befunde.` (Schlusszeile) |

`wb vorgabe zeigen`: je gute Datei ihre Werte als Zeilen `<datei>.<schluessel> = <wert>` (verschachtelte Schlüssel mit `.`, Listen mit
`[i]`, leere mit `{}` oder `[]`), in der Reihenfolge der Liste und des Lesers; je andere Datei eine Zeile `<datei> = <code>`; mit
`wb.vorgabe_konto` diese Zeile am Ende. Jedes Zeichen außerhalb von `0x20` bis `0x7e` steht als `\u{<hex>}`; diese Zeilen dürfen Pfade
enthalten und länger als 200 Byte sein. Ein Schlüssel, der (ohne Groß- und Kleinschreibung) `schluessel`, `token`, `geheim`,
`passwort`, `secret`, `kid`, `admins` oder `konten` enthält, steht einmal als `(verborgen)`, ohne seinen Wert und ohne Unterschlüssel
(im Zweifel nicht zeigen; Konten der Admins und des Halters nennt `zeigen` nicht). rc 0, wenn jede Datei gut ist oder fehlen darf,
sonst rc 1.

`wb vorgabe zeigen --alle` (A30, A134; Entscheid des Orchestrators, 17.12.2026). Je Schlüssel des Katalogs des Produkts
(`regelebenen::katalog::KATALOG`, Vertrag `regelebenen` Abschnitt 15.1; keine zweite Liste in `wb`) genau eine Zeile, in der Reihenfolge
des Katalogs:

```
<schluessel> vorgabe=<json> firma=<json|-> wirksam=<json> herkunft=<vorgabe|firma|fest> dienst=<json|code>
```

- `vorgabe` ist die Vorgabe des Katalogs; sie bleibt sichtbar, auch wenn die Firma einen Wert setzt (A30).
- `firma` ist der Wert der Ebene `firma` aus der Firmenvorgabe (`werte`, für `leseklassen` das eigene Feld), gelesen wie die Zeile
  `firmenvorgabe` oben; `-`, wenn sie keinen hat. Hat ein Wert nicht die Form seiner Zeile im Katalog (`katalog::wert_der_form`), steht
  `(ungueltig)` und zählt als Befund; er wirkt nie.
- `wirksam` ist der Wert der Firma, sonst die Vorgabe; `herkunft` sagt welcher. Ein Schlüssel der Richtung `fest` hat immer seine
  Vorgabe und die Herkunft `fest`. Gruppen und Personen engen nur ein; ihre Werte stehen nicht in der Firmenvorgabe und nicht hier.
- `dienst` ist der Wert des Schlüssels in `sicht` des Dienstes (Feld `werte` der Nachricht `Einstellungen`, Vertrag `regelebenen` 15.10),
  wo `wb` ihn erreicht; sonst der feste Code `wb.dienst_nicht_erreichbar`. `wb` hat keinen Client des Kanals des Dienstes, der nur das
  Konto seiner Person annimmt; jede Zeile trägt darum diesen Code, und so bleibt es (Entscheid des Orchestrators, 17.12.2026): Die wirksamen
  Werte je Person zeigt der Admin-Bereich im Fenster (A134). alt: „(offen, siehe Ergebnis des Auftrags)“.
- Ist die Firmenvorgabe nicht lesbar, steht zuerst `firmenvorgabe = <code>` (Codes wie bei `wb vorgabe pruefen`), und in jeder Zeile
  stehen `firma` und `wirksam` als dieser Code.
- Werte als kompaktes JSON, ASCII wie bei `zeigen` (`\u{<hex>}`); ein Schlüssel nach der Regel der verborgenen Schlüssel steht als
  `(verborgen)`. Schlusszeile `wb.vorgabe_alle: <n> Schluessel.` (rc 0) oder `wb.vorgabe_alle_rot: <n> Schluessel, <m> Befunde.` (rc 1).
- Ändert nichts. `wb vorgabe zeigen --alle` mit einem weiteren Argument ist `wb.aufruf` (64).

**Ablehnungen von `wb vorgabe setzen` im Protokoll des Rechners (A135; Entscheid des Orchestrators, 17.12.2026).** Verweigert
`wb vorgabe setzen …` eine Änderung wegen fehlender Befugnis, schreibt `wb` genau eine Zeile in das Protokoll des Rechners. Das sind genau
die Codes `wb.nicht_erhoeht` (keine Rechte eines Administrators), `wb.harness_unsicher`, `wb.paketordner_unsicher` und
`wb.vorgabe_datei_unsicher` (Datei oder Ordner nicht in der Hand der Administratoren) sowie `wb.laufdatei_fremd` (Laufdatei der Person weicht
von ihrer Liste ab); Liste `BEFUGNIS_CODES` in `src/wb/vorgabe.rs`. Ein Aufruffehler (rc 64, `wb.aufruf`), ein Formfehler des Werts und ein
Fehler des Systems schreiben nichts. Grund der Abgrenzung: Tests dürfen das Protokoll des Rechners nicht beschreiben, und ein Aufruffehler
ist kein Versuch einer Änderung. Fälle in `src/wb/vorgabe/tests.rs`, darunter „Aufruffehler schreibt nichts“
(`a_wrong_call_and_a_failure_of_the_system_write_nothing`). alt: „Endet ein Aufruf `wb vorgabe setzen …` mit einem rc ungleich 0, auch
mit `wb.aufruf`, schreibt `wb` genau eine Zeile“.

```
wb vorgabe setzen <befehl> abgelehnt: <code> (konto uid <n>|konto sid <SID>|konto unbekannt)
```

- `<befehl>` ist `harness`, `route-lokal`, `schluessel`, `zielrepo` oder `repo-projekt`, jedes andere Wort `unbekannt`; `<code>` der Code
  der ersten Zeile des Ergebnisses, einer der fünf oben. Kein Pfad, kein Wert, keine Eingabe des Aufrufers.
- Das Konto steht als Zahl, nie als Name: unter Linux die reale uid (`/proc/self/status`), unter Windows die SID des Prozesses
  (`winsys::eigene_sid`). Grund: Das Anwendungsprotokoll von Windows liest jeder angemeldete Benutzer (Regel von `protokoll_ereignis`), und
  ein Kontoname wäre ein Name im Klartext (A12). Wer die Zahl einem Konto zuordnet, ist der Admin des Rechners.
- Linux: `/usr/bin/logger -t wb-vorgabe -p auth.warning -- <zeile>` (Journal über syslog; kein neues Paket, keine Shell). Windows:
  Anwendungsprotokoll, Quelle `wb`, Typ Warnung, Kennung 135 (`dienstrahmen::sys::protokoll_ereignis_von`). Scheitert das Schreiben, ändert
  das nichts am Ergebnis des Aufrufs.
- Lesende Aufrufe (`pruefen`, `zeigen`) und ein angenommenes `setzen` schreiben keine Zeile. Einen Schalter, der das Schreiben abstellt,
  gibt es nicht.

`wb vorgabe setzen harness <name> <programm> [--ordner <pfad>]…` (nur Windows) trägt die Harness `<name>` mit dem Programm `<programm>`
in `%ProgramData%\agent-workbench\admin\harness.json` ein und hängt jeden Ordner von `--ordner` an `programmordner` an, der dort noch
nicht steht (ohne Groß- und Kleinschreibung). Schritte in fester Reihenfolge, jeder endet bei einem Fehler mit seinem Code:

1. Form des Aufrufs: zwei Argumente, danach nur Paare `--ordner <pfad>`, sonst `wb.aufruf` (64).
2. Erhöhte Rechte (`winsys::erhoeht`), sonst `wb.nicht_erhoeht` (77); scheitert die Abfrage, `wb.system` (70).
3. Der Ordner der Installation und `%ProgramData%` wie bei `wb laufordner anlegen`.
4. Eine bestehende Datei wird gelesen wie bei `wb vorgabe pruefen` (`winsys::verwaltet_oeffnen_leser` mit den Benutzern als einzigem
   Leser) und mit `laufdateien::harness_datei` geprüft. Ist sie unsicher, `wb.harness_unsicher` (69); hat sie eine falsche Form,
   `wb.harness_form` (69). Eine solche Datei wird nie überschrieben.
5. Der neue Inhalt (bestehende Harnesse und Ordner, `<name>` gesetzt oder ersetzt) wird mit demselben Leser geprüft; verletzt er die
   Form, `wb.vorgabe_wert` (65), nichts ist geschrieben. Eine Harness außerhalb von `claude`, `copilot`, `pi`, `opencode`, ein
   Programm außerhalb seiner Ordner, ein Ordner in der Installation und eine neue Datei ohne `--ordner` fallen hierunter.
6. Der Inhalt wird als neue Datei `admin\harness.json.neu` geschrieben, über `winsys::verwaltet_anlegen_mit_leser` mit den Benutzern
   (`S-1-5-32-545`) als Leser: Besitzer die Administratoren, geschützte Liste `(A;;FA;;;BA)(A;;FA;;;SY)(A;;FR;;;BU)`. Besteht sie schon
   (Rest eines früheren Aufrufs), `wb.vorgabe_rest` (69), nichts ist geschrieben; fehlt `admin\`, `wb.paketordner_fehlt`; ist der Ordner
   umgelenkt oder nicht in der Hand der Administratoren, `wb.paketordner_unsicher`; anderes Volume `wb.ort_fremd`; sonst `wb.system`.
7. Eine Umbenennung ersetzt `harness.json` durch die neue Datei (`MoveFileExW` mit Ersetzen); die neue Datei behält ihre Liste.
   Scheitert sie, wird die neue Datei entfernt, die alte bleibt, `wb.system` (70).
8. Die Datei wird wie in Schritt 4 neu gelesen und geprüft; besteht sie nicht, `wb.vorgabe_nachpruefung` (70).

| Code | rc | Satz (fest, ASCII) |
|---|---|---|
| `wb.vorgabe_gesetzt` | 0 | `Die Datei ist geschrieben und hat die Form ihres Vertrags (harness).` (stdout) |
| `wb.vorgabe_wert` | 65 | `Der neue Inhalt verletzt die Form des Vertrags; nichts ist geschrieben (harness).` |
| `wb.vorgabe_rest` | 69 | `Eine neue Datei eines frueheren Aufrufs liegt noch im Ordner; nichts ist geschrieben (harness).` |
| `wb.vorgabe_nachpruefung` | 70 | `Die geschriebene Datei besteht die Pruefung nicht (harness).` |

`wb vorgabe setzen route-lokal <konto> --ziel <url> --modell <name>` (nur Windows; Nachtrag 16.12.2026) setzt in
`%ProgramData%\agent-workbench\lauf\<SID>\vorgabe.json` der Person `<konto>` die Route mit `schluessel` `lokal`: `art` `lokal`,
`ziel` gleich `<url>`, `modell` gleich `<name>`. Es ist das Gegenstück zu `sudo werkbank-gateway setzen` unter Linux (Abschnitt
„werkbank-gateway“), aber nur für `vorgabe.json`. Quelle: `src/wb/vorgabe/setzen/route.rs`. „Lauf starten“ liest die Route in
Schritt 4a (`ablauf_win::vorgabe_lesen`) und startet in Schritt 7b den Modellweg `openai-lokal` mit `--ziel` und `--modell`
(Vertrag `start`, Punkt „Schritt 7b als Baustein“).

Die Form des Aufrufs und ihre Gründe:

- `--ziel` nimmt genau den Text, den Vertrag 2 als `ziel` kennt: Schema `http` oder `https`, Host, Port und `/v1` am Ende (Vertrag 2,
  Tabelle „Route in Fassung 2“, Stufen 19 bis 22). Eine Form `host:port` gibt es nicht. Grund: Vertrag 2 kennt sie nicht, und `wb`
  müsste Schema und Pfad selbst ergänzen. Das wäre eine zweite Formregel neben dem Leser. Ob das Ziel gültig ist, entscheidet allein
  `einstellungen::lesen` am neuen Inhalt.
- `--modell` ist Pflicht. Vertrag 2 erlaubt eine lokale Route ohne `modell` (Abschnitt „Lokale Route ohne Modell“), dieser Befehl
  setzt aber keine. Grund: Mit festem Modell gibt Schritt 7b genau das Modell des Admins an den Modellweg, und Vertrag 1 verlangt es im
  Start (`start.modell_route`). Ein Setzen ohne Modell ist offen (Vorschlag: eine eigene Option `--ohne-modell`).
- Es gibt keine Option `--schluessel-datei`. Grund: Vertrag 2 nennt die Schlüsseldatei nie in dieser Datei (Punkt `schluessel` der
  Netzziele). Schritt 7b nimmt ihren Pfad aus `schluessel.lokal` in `lauf.json` (`lauf::konfig_form`, `ablauf_win::modellweg`), und
  der Modellweg öffnet sie als Datei der Person (Vertrag `modellweg`, 17a.7, Nachtrag E2). Ohne diesen Eintrag endet Schritt 7b mit 69
  `lauf.einschluss_fehlt`. Den Eintrag setzt `wb vorgabe setzen schluessel` (unten; Nachtrag 16.12.2026). alt: „Ein Befehl, der ihn
  in `lauf.json` setzt, ist offen.“
- `<konto>` wie in den Schritten 1 und 3 von `wb laufordner anlegen`.

Schritte in fester Reihenfolge, jeder endet bei einem Fehler mit seinem Code. Bei jedem Fehler bleibt `vorgabe.json` byte-gleich.

1. Form des Aufrufs: `<konto>`, danach genau die beiden Paare `--ziel <url>` und `--modell <name>` in beliebiger Reihenfolge, jedes
   einmal, kein Wert mit `--` am Anfang. Sonst `wb.aufruf` (64), auch wenn `--ziel` oder `--modell` fehlt. Nichts ist gelesen.
2. Erhöhte Rechte (`winsys::erhoeht`), sonst `wb.nicht_erhoeht` (77); scheitert die Abfrage, `wb.system` (70). Nichts ist gelesen.
3. Die SID der Person wie in Schritt 3 von `wb laufordner anlegen`, mit dessen Codes.
4. `%ProgramData%` und der Pfad `<ProgramData>\agent-workbench\lauf\<SID>\vorgabe.json` wie in Schritt 4 von `wb laufordner anlegen`
   (`wb.system`, `wb.ort_fremd`).
5. Die alte Datei über `winsys::verwaltet_lesen_genau` mit der Person als einzigem Leser, höchstens 65536 Byte. Dabei prüft `winsys`
   den Ordner `lauf\` wie `winsys::eltern_oeffnen`, den Laufordner wie `winsys::verwaltet_oeffnen_leser` und die Datei ohne Umlenkung,
   mit dem Besitzer Administratoren und genau der geschützten Liste `(A;;FA;;;BA)(A;;FA;;;SY)(A;;FR;;;<SID>)`. Das ist die Liste, mit
   der `wb laufordner anlegen` die Datei anlegt (`winsys::verwaltet_anlegen_mit_leser`). Fehlt der Laufordner oder die Datei,
   `wb.vorgabe_datei_fehlt` (69). Ist ein Eintrag umgelenkt, von falscher Art, hat er einen anderen Besitzer oder eine andere Liste,
   `wb.vorgabe_datei_unsicher` (69). Anderes Volume oder ein Pfad ohne Form: `wb.ort_fremd`. Mehr als 65536 Byte:
   `wb.vorgabe_datei_form` (69). Jeder andere Fehler: `wb.system`. Die Prüfung ist strenger als in Schritt 4a
   (`winsys::verwaltet_oeffnen`), weil Schritt 10 nur eine Datei mit genau dieser Liste ersetzt.
6. Die alte Datei prüft `einstellungen::lesen`, derselbe Leser wie in Schritt 4a. Verletzt sie Vertrag 2, endet der Befehl mit
   `wb.vorgabe_datei_form` (69) und dem Code des Lesers; eine solche Datei wird nie überschrieben. Ist die Route `lokal` keine lokale
   Route, endet er mit `wb.vorgabe_route_art` (65).
7. Der neue Inhalt entsteht aus den Bytes der alten Datei:
   - Trägt die Route `lokal` `ziel` und `modell`, werden nur die Bytes dieser beiden Werte ersetzt.
   - Fehlt `modell`, kommt `, "modell": <name>` direkt hinter den Wert von `ziel`.
   - Fehlt die Route, kommt am Ende von `routen` die Route `{"schluessel": "lokal", "art": "lokal", "klasse": <k>, "ziel": <url>,
     "modell": <name>, "netzziele": []}` dazu. `<k>` ist die höchste Klasse, der letzte Eintrag von `klassen`, wie die Route `lokal`
     des Erststart-Profils. Kein Kunde und keine Freigabe ändert sich. Die neue Route sieht darum keine Daten eines Kunden, solange
     kein Kunde sie in `erlaubt` nennt.
   - Jede Stelle wird gesucht wie bei `werkbank-gateway setzen` (`lauf::gateway`): Jede passende Byteposition wird probiert, und
     genau eine muss den Wertebaum ergeben, der sich vom alten nur in diesen Feldern unterscheidet. Alle anderen Bytes bleiben gleich.
   - Findet sich keine oder mehr als eine solche Stelle, etwa bei einem alten Wert in anderer Schreibweise der Escapes, schreibt der
     Befehl die Datei aus dem neuen Wertebaum neu, mit einem Leerzeichen Einzug je Ebene wie die Vorlage. Die übrigen Felder bleiben
     dann inhaltlich gleich, in derselben Reihenfolge, aber nicht byte-gleich. Der Erfolg hat dann eine zweite Zeile
     `wb.vorgabe_neu_geschrieben`. Grund: Ein Wert, der nicht an genau einer Stelle steht, lässt sich nicht byte-genau ersetzen; der
     Befehl soll trotzdem setzen und das sagen, statt still zu scheitern.
8. Der neue Inhalt muss `einstellungen::lesen` bestehen und höchstens 65536 Byte haben. Die Route `lokal` muss lokal sein, ihr `ziel`
   muss genau `<url>` und ihr `modell` genau `<name>` sein. Sonst endet der Befehl mit `wb.vorgabe_wert` (65), mit dem Code des
   Lesers, wo er einen hat, etwa `(vorgabe, einst.ziel_host)`. Nichts ist geschrieben.
9. Gleicht der neue Inhalt dem alten byte für byte, schreibt der Befehl nicht und geht zu Schritt 11.
10. `winsys::verwaltet_ersetzen` mit der Person als Leser und den alten und neuen Bytes: `vorgabe.json.neu` entsteht mit `CREATE_NEW`
    und demselben Besitzer und derselben Liste, wird zurückgelesen und auf die Platte geschrieben; dann wird die alte Datei noch einmal
    geprüft und verglichen; dann ersetzt eine Umbenennung am gehaltenen Ordner die alte Datei. Ein Leser sieht die alte oder die neue
    Datei, nie einen Teil. Hat sich die alte Datei inzwischen geändert, `wb.vorgabe_veraendert` (75). Läuft ein zweiter Aufruf
    (Fehler 32 des Systems), `wb.vorgabe_belegt` (75). Die Fehler der Prüfungen wie in Schritt 5. Eine andere zurückgelesene Liste der
    neuen Datei und jeder andere Fehler: `wb.system` (70). In jedem dieser Fälle ist die neue Datei entfernt, und die alte bleibt
    (Zusage von `winsys::verwaltet_ersetzen`). Einen Rest `vorgabe.json.neu` eines abgebrochenen Aufrufs entfernt `winsys` vorher.
11. Gegenprobe mit dem Weg von Schritt 4a: Die Datei wird mit `winsys::verwaltet_oeffnen` und der Person als Leser geöffnet, höchstens
    65536 Byte und eines mehr gelesen und mit `einstellungen::lesen` geprüft. Die Route `lokal` muss lokal sein und genau `<url>` und
    `<name>` tragen. Sonst `wb.vorgabe_nachpruefung` (70).

| Code | rc | Satz (fest, ASCII) |
|---|---|---|
| `wb.vorgabe_gesetzt` | 0 | `Die Datei ist geschrieben und hat die Form ihres Vertrags (vorgabe).` (stdout) |
| `wb.vorgabe_neu_geschrieben` | 0 | `Die Datei ist aus ihrem Inhalt neu geschrieben; die anderen Felder sind inhaltlich gleich, nicht byte-gleich (vorgabe).` (stdout, zweite Zeile nach `wb.vorgabe_gesetzt`) |
| `wb.vorgabe_datei_fehlt` | 69 | `Der Laufordner oder die Datei vorgabe.json der Person fehlt; nichts ist geschrieben (vorgabe).` |
| `wb.vorgabe_datei_unsicher` | 69 | `Die Datei ist umgelenkt oder hat nicht Besitzer und Liste des Vertrags; nichts ist geschrieben (vorgabe).` |
| `wb.vorgabe_datei_form` | 69 | `Die alte Datei hat eine falsche Form; nichts ist geschrieben (vorgabe).` oder `(vorgabe, <code des lesers>)` |
| `wb.vorgabe_route_art` | 65 | `Die Route lokal ist keine lokale Route; nichts ist geschrieben (vorgabe).` |
| `wb.vorgabe_wert` | 65 | `Der neue Inhalt verletzt die Form des Vertrags; nichts ist geschrieben (vorgabe).` oder `(vorgabe, <code des lesers>)` |
| `wb.vorgabe_veraendert` | 75 | `Die Datei hat sich waehrend des Aufrufs geaendert; nichts ist geschrieben (vorgabe).` |
| `wb.vorgabe_belegt` | 75 | `Ein anderer Aufruf schreibt die Datei gerade; nichts ist geschrieben (vorgabe).` |
| `wb.vorgabe_nachpruefung` | 70 | `Die geschriebene Datei besteht die Pruefung nicht (vorgabe).` |

Was der Befehl nicht tut:

- Er ändert die Arbeitskopie der Person nicht (die Datei `einstellungen` aus `lauf.json`, nach der Vorlage
  `<LocalAppData>\agent-workbench\einstellungen.json`). Schritt 4b von „Lauf starten“ vergleicht `ziel` jeder Route der Arbeitskopie
  mit `vorgabe.json` (Vertrag 2, Abschnitt „Vorgabe der Firma für die Netzziele“). Trägt die Arbeitskopie ein anderes Ziel, endet der
  Start mit `lauf.vorgabe_route_abweichend` (hergeleitet aus Vertrag 2, nicht gemessen). Wie die Arbeitskopie unter Windows nachzieht,
  ist offen.
- Er setzt keinen Pfad einer Schlüsseldatei (oben).
- Er sperrt nur zwei Aufrufe dieses Befehls gegeneinander (das offene `vorgabe.json.neu`), nicht einen Schreiber von Hand.

Fälle für die Abnahme (Windows-VM, ein erhöhtes Konto, eine Testperson mit Laufordner aus `wb laufordner anlegen`; vor und nach jedem
Fall `Get-FileHash` von `vorgabe.json`):

| Nr. | Fall | Erwartet |
|---|---|---|
| RL1 | `wb vorgabe setzen route-lokal <konto> --ziel https://llm.firma.example:8443/v1 --modell qwen3:14b` auf der Datei aus der Vorlage | rc 0, genau `wb.vorgabe_gesetzt`; SHA-256 gleich dem Prüfwert unten; `wb vorgabe zeigen <konto>` zeigt `vorgabe.routen[1].ziel = https://llm.firma.example:8443/v1` und `vorgabe.routen[1].modell = qwen3:14b` |
| RL2 | derselbe Aufruf noch einmal | rc 0, Hash unverändert |
| RL3 | `--ziel http://10.0.0.5:8000/v1` (http nicht zu `127.0.0.1`), `--ziel http://127.0.0.1:11434` (ohne `/v1`), `--ziel http://127.0.0.1:0/v1` (die Ziele der Fälle `ziel-host-http-privat`, `ziel-form-ohne-v1` und `ziel-port-0` von Vertrag 2) | rc 65 `wb.vorgabe_wert` mit `einst.ziel_host`, `einst.ziel_form`, `einst.ziel_port`; Hash unverändert |
| RL4 | ohne `--modell`; `--modell` zweimal; `--ziel` ohne Wert | rc 64 `wb.aufruf`; Hash unverändert |
| RL5 | aus einer Konsole ohne Erhöhung | rc 77 `wb.nicht_erhoeht`; Hash unverändert |
| RL6 | `icacls <vorgabe.json> /setowner <Testperson>` | rc 69 `wb.vorgabe_datei_unsicher`; Hash unverändert |
| RL7 | `icacls <vorgabe.json> /grant *S-1-5-32-545:R` | rc 69 `wb.vorgabe_datei_unsicher`; Hash unverändert |
| RL8 | `vorgabe.json` mit einem Text, der Vertrag 2 bricht (etwa `"fassung": 9`), mit der Liste des Vertrags | rc 69 `wb.vorgabe_datei_form` mit dem Code des Lesers; Hash unverändert |
| RL9 | ein Rest `vorgabe.json.neu` mit der Liste des Vertrags liegt im Laufordner | rc 0 wie RL1; der Rest ist danach weg |
| RL10 | die Route `lokal` aus der Datei entfernt (von Hand, Liste erhalten) | rc 0; die Route steht am Ende von `routen` mit `klasse` `customer` |
| RL11 | Gegenprobe: nach RL1 „Lauf starten“ der Testperson auf der Route `lokal` mit gleicher Arbeitskopie | Schritt 4a besteht; Schritt 7b ruft den Modellweg mit `--ziel https://llm.firma.example:8443/v1` und `--modell qwen3:14b` |

Prüfwert für die Anleitung der Team-Tests: Aus `rust/paket/windows-x64/vorgabe-vorlage.json` (3256 Byte, SHA-256
`cede15011eb8b425a213f3bbebd03bcbd644758a64a058444ece796ced6d1ec3`) wird mit dem Aufruf von RL1 eine Datei von 3265 Byte mit SHA-256
`e29020ce427ec79ee94d0da87fc053ebcaf929ea3d9ff4719cc1e55501f38b3d`. Nur dieser Ausschnitt ändert sich (Werte nach der Erweiterung
der Vorlage um `GET /meta` der Copilot-Hosts; alt: Vorlage 3061 Byte, SHA-256
`38b90aaa8a32f5d3107ef7eb2f4eb1c51462d6052d3489dd8b5bf8db71262197`, Ergebnis 3070 Byte, SHA-256
`7f04c9046ac10953bc81b04cb87d9f7c3a172effb71099763e2a11b6715d52e3`):

```json
  {
   "schluessel": "lokal",
   "art": "lokal",
   "klasse": "customer",
   "ziel": "https://llm.firma.example:8443/v1",
   "modell": "qwen3:14b",
   "netzziele": []
  }
```

Der Test `the_template_gives_the_check_value_of_the_guide` (`src/wb/vorgabe/setzen/route/tests.rs`) hält diesen Prüfwert fest. Ändert
sich die Vorlage, ändern sich beide Werte.

`wb vorgabe setzen schluessel <konto> <route> <pfad>` (nur Windows; Nachtrag 16.12.2026, Entscheid des Orchestrators zu OPEN 2 von
`setzen route-lokal`) setzt in `%ProgramData%\agent-workbench\lauf\<SID>\lauf.json` der Person `<konto>` den Eintrag
`schluessel.<route>` auf `<pfad>`, den Pfad der Schlüsseldatei einer lokalen Route. Quelle: `src/wb/vorgabe/setzen/schluessel.rs`.
„Lauf starten“ liest die Datei in Schritt 3 (`ablauf_win::konfig_lesen` mit `lauf::konfig_form::lesen_text_windows`) und gibt den
Pfad in Schritt 7b als `--schluessel-datei` an den Modellweg `openai-lokal` (Vertrag `start`, Punkt „Schritt 7b als Baustein“). Ohne
den Eintrag endet Schritt 7b mit 69 `lauf.einschluss_fehlt`. Der Befehl ist der zweite Teil des Setzens einer lokalen Route:
`setzen route-lokal` setzt Ziel und Modell in `vorgabe.json`, dieser Befehl den Pfad in `lauf.json`. Grund für zwei Befehle: Es sind
zwei Dateien mit zwei Lesern, und ein Aufruf, der beide schreibt, wäre nicht atomar.

Die Form des Aufrufs und ihre Gründe:

- Drei Werte in fester Reihenfolge, keine Option. Kein Wert beginnt mit `--`.
- `<route>` hat die Form eines Schlüssels von Vertrag 2 (`einstellungen::ist_kennung`; dieselbe Regel legt der Leser von `lauf.json`
  an jeden Schlüssel in `schluessel`). Die Route muss außerdem in `vorgabe.json` der Person eine lokale Route sein. Grund: Unter
  Windows startet nur eine lokale Route einen Modellweg mit Schlüsseldatei (Schritt 7b); der Eintrag einer Cloud-Route oder einer
  fehlenden Route würde nie gelesen. Der Admin setzt darum zuerst die Route (`setzen route-lokal`), dann ihren Schlüssel.
- `<pfad>` hat die Form von `winsys::windows_pfad`: Laufwerksbuchstabe, Doppelpunkt, Backslash und mindestens ein Segment; kein
  Datenstrom, keine Freigabe (UNC), kein Gerätepfad, kein Gerätename, keine Laufwerkswurzel allein, höchstens 1024 Byte. Das ist die
  eine Regel `winpfad::ist_windows_pfad`, die `lesen_text_windows` an jeden Pfad von `lauf.json` legt und die der Modellweg vor dem
  Öffnen prüft (Vertrag `modellweg`, 17a.7, Nachtrag E2, `pfad_ok`). Ein Pfad ohne diese Form erreicht die Maschine nicht.
- Der Befehl öffnet die Schlüsseldatei nie. Er liest sie nicht, nennt ihren Inhalt nicht und prüft weder, ob sie besteht, noch ihren
  Besitzer oder ihre Liste. Er prüft nur die Form des Pfads, so wie der Leser von `lauf.json` sie verlangt. Grund: Die Datei hält das
  Geheimnis der Person für den Modellserver; ein erhöhter Prozess der Admins braucht ihren Inhalt nicht. Besitzer, Liste und Form des
  Inhalts prüft der Modellweg bei jedem Start (17a.7, Nachtrag E2). Eine fehlende oder falsch geschützte Datei zeigt sich darum erst
  im Start, in Schritt 7b.

Ort und Form der Schlüsseldatei (Vertrag `modellweg`, 17a.7, Nachtrag E2; die Herstellung ist die des Falls VM-S1). Die Datei ist eine
Datei der Person: Besitzer ist die Person, die Liste ist geschützt (ohne Vererbung) und erlaubt nur der Person Lesen und Schreiben und
`SYSTEM` vollen Zugriff. Sie liegt im Profil der Person, auf einem Weg ohne Link, Junction, Einhängepunkt und 8.3-Namen. Sie liegt nicht
im Laufordner und nicht unter `%ProgramData%\agent-workbench`: Dort ist der Besitzer die Gruppe der Administratoren, und der Modellweg
lehnt eine solche Datei ab (`Fremd`, hergeleitet aus 17a.7). Ihr Inhalt ist eine Zeile `^[\x21-\x7e]{1,4096}$`, mit oder ohne
abschließendes LF. Herstellung durch die IT, als Administrator, danach der Befehl:

```
icacls <datei> /inheritance:r
icacls <datei> /grant:r <konto>:(R,W)
icacls <datei> /grant:r SYSTEM:(F)
icacls <datei> /setowner <konto>
wb vorgabe setzen schluessel <konto> lokal <datei>
```

Modellserver ohne Schlüssel (Entscheid des Orchestrators, 16.12.2026). Für einen Modellserver ohne Schlüssel, etwa
`http://127.0.0.1:11434/v1`, legt die IT trotzdem eine Schlüsseldatei an, mit beliebigem Inhalt in der Form oben, etwa die Zeile
`ohne-schluessel`. Einen Weg ohne Schlüssel gibt es in Schritt 7b nicht. Der Modellweg schickt den Inhalt als Kopf `Authorization` an
den Server (Fall VM-S1 von 17a.7); dass ein Server ohne Schlüssel den Kopf übergeht, ist hergeleitet, nicht gemessen.

Schritte in fester Reihenfolge, jeder endet bei einem Fehler mit seinem Code. Bei jedem Fehler bleibt `lauf.json` byte-gleich;
`vorgabe.json` liest der Befehl nur.

1. Form des Aufrufs: genau drei Werte, keiner mit `--` am Anfang, sonst `wb.aufruf` (64). Eine Route ohne die Form eines Schlüssels:
   `wb.vorgabe_route_unbekannt` (65). Ein Pfad ohne die Form von `winsys::windows_pfad`: `wb.vorgabe_pfad` (65). Nichts ist gelesen.
2. Erhöhte Rechte (`winsys::erhoeht`), sonst `wb.nicht_erhoeht` (77); scheitert die Abfrage, `wb.system` (70). Nichts ist gelesen.
3. Die SID der Person wie in Schritt 3 von `wb laufordner anlegen`, mit dessen Codes.
4. `%ProgramData%` und die Pfade `<ProgramData>\agent-workbench\lauf\<SID>\vorgabe.json` und `…\lauf.json` daneben, wie in Schritt 4
   von `setzen route-lokal` (`wb.system`, `wb.ort_fremd`).
5. `vorgabe.json` genau wie in den Schritten 5 und 6 von `setzen route-lokal`: `winsys::verwaltet_lesen_genau` mit Besitzer und Liste
   des Vertrags, dann `einstellungen::lesen`. Die Codes sind dieselben, mit `(vorgabe)` am Ende der Zeile (`wb.vorgabe_datei_fehlt`,
   `wb.vorgabe_datei_unsicher`, `wb.vorgabe_datei_form` mit dem Code des Lesers, alle 69). Ist `<route>` dort keine lokale Route, oder
   fehlt sie, endet der Befehl mit `wb.vorgabe_route_unbekannt` (65). `lauf.json` ist dann nicht gelesen.
6. Die alte `lauf.json` über `winsys::verwaltet_lesen_genau` mit der Person als einzigem Leser, höchstens 65536 Byte
   (`lauf::konfig_form::KONFIG_MAX`). `winsys` prüft dabei wie in Schritt 5 von `setzen route-lokal` den Ordner `lauf\`, den Laufordner
   und die Datei ohne Umlenkung, mit dem Besitzer Administratoren und genau der geschützten Liste
   `(A;;FA;;;BA)(A;;FA;;;SY)(A;;FR;;;<SID>)`. Mit dieser Liste legt `wb laufordner anlegen` alle drei Laufdateien an. Fehlt der
   Laufordner oder die Datei: `wb.vorgabe_datei_fehlt` (69). Umgelenkt, falsche Art, anderer Besitzer, andere Liste:
   `wb.vorgabe_datei_unsicher` (69). Mehr als 65536 Byte: `wb.vorgabe_datei_form` (69). Anderes Volume oder Pfad ohne Form:
   `wb.ort_fremd`. Jeder andere Fehler: `wb.system`. Jede dieser Zeilen endet auf `(lauf).`.
7. Die alte Datei prüft `lauf::konfig_form::lesen_text_windows`, derselbe Leser wie Schritt 3 von „Lauf starten“. Lehnt er sie ab,
   endet der Befehl mit `wb.vorgabe_datei_form` (69, `(lauf)`); eine solche Datei wird nie überschrieben. Der Leser gibt keinen eigenen
   Code (wie bei `wb vorgabe pruefen`, dort `lauf.konfig_kaputt`).
8. Der neue Inhalt entsteht aus den Bytes der alten Datei:
   - Steht `schluessel.<route>` schon mit genau `<pfad>`, bleibt der Inhalt gleich.
   - Steht er mit einem anderen Pfad, werden nur die Bytes dieses Werts ersetzt.
   - Fehlt er, kommt `"<route>": "<pfad>"` als letzter Eintrag in das Objekt `schluessel`, direkt vor seine schließende Klammer und ohne
     Zeilenumbruch, mit `, ` davor, außer das Objekt ist leer. Aus `"schluessel": {}` der Vorlage wird so
     `"schluessel": {"lokal": "<pfad>"}`.
   - Jede Stelle wird gesucht wie in Schritt 7 von `setzen route-lokal`: Jede passende Byteposition wird probiert, und genau eine muss
     den Wertebaum ergeben, der sich vom alten nur in diesem Eintrag unterscheidet. Alle anderen Bytes bleiben gleich.
   - Findet sich keine oder mehr als eine solche Stelle, etwa bei einem alten Pfad in anderer Schreibweise der Escapes, schreibt der
     Befehl die Datei neu, in der Form von `wb laufordner anlegen` (`serde_json::to_vec_pretty`, zwei Leerzeichen Einzug, Schlüssel
     sortiert, LF am Ende). Die übrigen Felder bleiben dann inhaltlich gleich, aber nicht byte-gleich. Der Erfolg hat dann eine zweite
     Zeile `wb.vorgabe_neu_geschrieben`. Grund wie bei `setzen route-lokal`.
9. Der neue Inhalt muss höchstens 65536 Byte haben und `lesen_text_windows` bestehen. Die gelesene Konfiguration muss der alten
   gleichen, mit genau einer Änderung: `schluessel.<route>` ist `<pfad>`. Alle anderen Schlüssel, alle anderen Einträge von `schluessel`
   und alle Pfade bleiben gleich. Sonst endet der Befehl mit `wb.vorgabe_wert` (65, `(lauf)`). Nichts ist geschrieben.
10. Gleicht der neue Inhalt dem alten byte für byte, schreibt der Befehl nicht und geht zu Schritt 12.
11. `winsys::verwaltet_ersetzen` mit der Person als Leser und den alten und neuen Bytes, wie in Schritt 10 von `setzen route-lokal`, mit
    der neuen Datei `lauf.json.neu`. Hat sich die alte Datei inzwischen geändert: `wb.vorgabe_veraendert` (75). Läuft ein zweiter
    Aufruf (Fehler 32 des Systems): `wb.vorgabe_belegt` (75). Die Fehler der Prüfungen wie in Schritt 6. Eine andere zurückgelesene
    Liste und jeder andere Fehler: `wb.system` (70). In jedem dieser Fälle bleibt die alte Datei.
12. Gegenprobe mit dem Weg von Schritt 3: Die Datei wird mit `winsys::verwaltet_oeffnen` und der Person als Leser geöffnet, wie
    `ablauf_win::konfig_lesen` sie öffnet, höchstens 65536 Byte und eines mehr gelesen und mit `lesen_text_windows` geprüft wie in
    Schritt 9. Sonst `wb.vorgabe_nachpruefung` (70, `(lauf)`).

| Code | rc | Satz (fest, ASCII) |
|---|---|---|
| `wb.vorgabe_gesetzt` | 0 | `Die Datei ist geschrieben und hat die Form ihres Vertrags; die Schluesseldatei ist nicht gelesen (lauf).` (stdout) |
| `wb.vorgabe_neu_geschrieben` | 0 | `Die Datei ist aus ihrem Inhalt neu geschrieben; die anderen Felder sind inhaltlich gleich, nicht byte-gleich (lauf).` (stdout, zweite Zeile) |
| `wb.vorgabe_route_unbekannt` | 65 | `Die Route ist keine lokale Route in vorgabe.json der Person; nichts ist geschrieben (lauf).` |
| `wb.vorgabe_pfad` | 65 | `Der Pfad der Schluesseldatei hat nicht die Form eines Windows-Pfads; nichts ist gelesen (lauf).` |
| `wb.vorgabe_datei_fehlt` | 69 | `Der Laufordner oder die Datei lauf.json der Person fehlt; nichts ist geschrieben (lauf).` |
| `wb.vorgabe_datei_unsicher` | 69 | `Die Datei ist umgelenkt oder hat nicht Besitzer und Liste des Vertrags; nichts ist geschrieben (lauf).` |
| `wb.vorgabe_datei_form` | 69 | `Die alte Datei hat eine falsche Form; nichts ist geschrieben (lauf).` |
| `wb.vorgabe_wert` | 65 | `Der neue Inhalt verletzt die Form des Vertrags; nichts ist geschrieben (lauf).` |
| `wb.vorgabe_veraendert` | 75 | `Die Datei hat sich waehrend des Aufrufs geaendert; nichts ist geschrieben (lauf).` |
| `wb.vorgabe_belegt` | 75 | `Ein anderer Aufruf schreibt die Datei gerade; nichts ist geschrieben (lauf).` |
| `wb.vorgabe_nachpruefung` | 70 | `Die geschriebene Datei besteht die Pruefung nicht (lauf).` |

Für `vorgabe.json` gelten in Schritt 5 die Zeilen von `setzen route-lokal` mit `(vorgabe)`. Keine Zeile nennt Pfad, SID, Route oder den
Inhalt einer Datei.

Was der Befehl nicht tut:

- Er öffnet die Schlüsseldatei nie (oben), legt sie nicht an und setzt ihre Liste nicht.
- Er ändert `vorgabe.json` nicht und die Arbeitskopie der Person nicht. `schluessel` steht nur in `lauf.json`.
- Er entfernt keinen Eintrag von `schluessel`. Ein Befehl zum Entfernen ist offen.
- Er sperrt nur zwei Aufrufe dieses Befehls gegeneinander (das offene `lauf.json.neu`), nicht einen Schreiber von Hand.

Fälle für die Abnahme (Windows-VM, ein erhöhtes Konto, eine Testperson mit Laufordner aus `wb laufordner anlegen`; vor und nach jedem
Fall `Get-FileHash` von `lauf.json`):

| Nr. | Fall | Erwartet |
|---|---|---|
| SL1 | `wb vorgabe setzen schluessel <konto> lokal C:\Users\<konto>\schluessel-lokal.txt` auf der Datei aus der Vorlage | rc 0, genau `wb.vorgabe_gesetzt`; `lauf.json` unterscheidet sich von vorher nur in der Zeile von `schluessel` (`fc.exe` vorher und nachher), dort steht `"schluessel": {"lokal": "C:\\Users\\<konto>\\schluessel-lokal.txt"}`; `wb vorgabe pruefen <konto>` meldet `lauf` gut; `wb vorgabe zeigen <konto>` zeigt `lauf.schluessel = (verborgen)` |
| SL2 | derselbe Aufruf noch einmal | rc 0, Hash unverändert |
| SL3 | SL1 mit einem anderen Pfad | rc 0; nur die Bytes des Pfads ändern sich |
| SL4 | Route `Lokal` (ohne Form), Route `copilot` (Cloud-Route der Vorlage), Route `fehlt` | rc 65 `wb.vorgabe_route_unbekannt`; Hash unverändert |
| SL5 | Pfad `schluessel.txt`, `\\beispiel\freigabe\key`, `C:\Users\<konto>\k.txt:strom`, `\\.\pipe\beispiel`, `C:\` | rc 65 `wb.vorgabe_pfad`; Hash unverändert |
| SL6 | aus einer Konsole ohne Erhöhung | rc 77 `wb.nicht_erhoeht`; Hash unverändert |
| SL7 | `icacls <lauf.json> /setowner <Testperson>` | rc 69 `wb.vorgabe_datei_unsicher` mit `(lauf)`; Hash unverändert |
| SL8 | `icacls <lauf.json> /grant *S-1-5-32-545:R` | rc 69 `wb.vorgabe_datei_unsicher` mit `(lauf)`; Hash unverändert |
| SL9 | `lauf.json` mit `"fassung": 2`, Liste erhalten | rc 69 `wb.vorgabe_datei_form` mit `(lauf)`; Hash unverändert |
| SL10 | ein Rest `lauf.json.neu` mit der Liste des Vertrags liegt im Laufordner | rc 0 wie SL1; der Rest ist danach weg |
| SL11 | SL1, ohne dass die Schlüsseldatei besteht | rc 0 wie SL1: Der Befehl öffnet sie nicht. Der Start der Person endet danach in Schritt 7b |
| SL12 | Gegenprobe: nach `setzen route-lokal … --ziel http://127.0.0.1:11434/v1 --modell qwen3:8b` und SL1, Schlüsseldatei mit der Zeile `ohne-schluessel` nach der Herstellung oben, Modellserver ohne Schlüssel auf `127.0.0.1:11434`; „Lauf starten“ der Testperson auf der Route `lokal` mit gleicher Arbeitskopie | Schritt 3 besteht; Schritt 7b ruft den Modellweg mit `--schluessel-datei C:\Users\<konto>\schluessel-lokal.txt`; der Modellweg meldet sich bereit |

Den Fall „die Datei ändert sich vor dem Ersetzen“ prüft der Test `a_file_changed_before_the_replacement_is_not_written`; in der VM ist er
ohne einen zweiten Schreiber zur rechten Zeit nicht herstellbar.

Prüfwert für die Anleitung der Team-Tests: Aus `rust/paket/windows-x64/lauf-vorlage.json` macht `wb laufordner anlegen` mit den Werten
der Tests eine `lauf.json` von 1500 Byte mit SHA-256 `5095afa6f947f0911b6af79123ba83b6723929e1c96e29940aee31a810d99bc6`. Die Werte der
Tests: Profil `C:\Users\beispiel`, Installation `C:\Program Files\agent-workbench`, SID `S-1-5-21-1-2-3-1001`, Windows `C:\Windows`,
die Harness `copilot` unter `C:\Program Files\nodejs\node_modules\@github\copilot`, `ca_zulassung` `offen`. Mit dem Aufruf
`wb vorgabe setzen schluessel <konto> lokal C:\Users\beispiel\schluessel-lokal.txt` wird daraus eine Datei von 1552 Byte mit SHA-256
`abec9f72ab79aaf65422b5785860ffbcfc098d06c4f0fdf4aefc1c898ec7f020`. Nur diese Zeile ändert sich:

```json
  "schluessel": {"lokal": "C:\\Users\\beispiel\\schluessel-lokal.txt"},
```

Vorher stand dort `  "schluessel": {},`. In der VM hat `lauf.json` andere Werte (Profil, Installation, SID, Harness) und darum einen
anderen Hash. Dort gilt: Die Datei wächst um genau die Länge von `"lokal": ` und dem Pfad als JSON-Text, und nur diese Zeile ändert
sich. Der Test `the_template_gives_the_check_value_of_the_guide` (`src/wb/vorgabe/setzen/schluessel/tests.rs`) hält beide Prüfwerte
fest. Ändert sich die Vorlage oder `laufdateien::lauf_json`, ändern sich beide Werte.

`wb vorgabe setzen zielrepo <konto> <url>` (nur Linux; Nachtrag 16.12.2026, Entscheid des Orchestrators) trägt ein Zielrepo in die
Optionen des Ausfuhrtors einer Person ein. Ein Push der Person geht nur an ein eingetragenes Zielrepo. Nach der Installation ist die
Liste leer, und der Hook lehnt jeden Push ab (Abschnitt „Hookordner des Ausfuhrtors“; Vertrag `export-tor`, Abschnitt 13.3, ohne
`fremde_ziele`). Unter Weg G steht der Hook im Repo der Person, also sperrt die leere Liste auch ihren eigenen Push. Darum braucht die IT
diesen Befehl.

- **Form.** Genau zwei Werte, keine Option und kein Wert mit `--`. `<konto>` ist der Name eines Kontos aus `/etc/passwd` oder eine uid
  als Dezimalzahl ohne führende Null. `<url>` ist ein Remote, wie git ihn pusht: `https://…`, `ssh://…` oder `nutzer@host:pfad`.
- **Regel für die URL.** Es gibt genau eine Regel, die des Tors beim Push: `exporttor::zielrepo::normalform` (Vertrag `export-tor`,
  Abschnitt 7) und danach `exporttor::zielrepo::eintrag_gueltig` (Abschnitt 5). Eingetragen wird die Normalform `<host>/<pfad>`, nie die
  URL. Beide Funktionen waren schon öffentlich; `wb` hat keine eigene Regel.
- **Ort.** Die Datei ist genau `/var/lib/werkbank/ausfuhrtor/<uid>/optionen.json` aus dem Abschnitt „Hookordner des Ausfuhrtors“. Der
  Befehl liest zuerst `hook.json` desselben Ordners mit dem Leser des Hooks. Diese Datei muss das Konto `<uid>` und genau diesen Pfad als
  `optionen` nennen. Grund: Der Hook liest die Optionen über `hook.json`; ein zweiter Ort wäre eine zweite Quelle. Für den Leser von
  `hook.json` ist in `rust/crates/exporttor/src/hook.rs` die Funktion `optionen_pfad` neu öffentlich. Sie ruft nur `HookDatei::aus_bytes`
  und vergleicht das Konto; `HookDatei` selbst bleibt intern (kleinste Öffnung).
- **Programm.** Unter Linux läuft `wb` heute nur als `wb vorgabe …`. Ob das deb `wb` ausliefert, ist offen (Inhaber paket, oben);
  die Fälle ZR1 bis ZR10 setzen es voraus.
- **Unter Windows** endet der Aufruf mit 64 `wb.aufruf`. Grund: Weder Vertrag `export-tor` noch dieser Vertrag legt dort einen Ort für
  Hookordner und `optionen.json` fest (offen).

Schritte; jeder endet mit seinem Code, und die Datei bleibt dann Byte für Byte, wie sie war:

1. Form des Aufrufs (64 `wb.aufruf`), dann die URL nach der Regel oben (65 `wb.vorgabe_url`). Bis hier liest der Befehl nichts.
2. Die effektive uid ist 0, gelesen aus der Zeile `Uid:` von `/proc/self/status` (77 `wb.nicht_erhoeht`; 70 `wb.system`, wenn das nicht
   lesbar ist).
3. Die uid der Person aus `<konto>` (67 `wb.konto_unbekannt`; 69 `wb.konto_nicht_pruefbar`, wenn `/etc/passwd` nicht lesbar ist).
4. `hook.json` lesen: jeder Ordner von `/` bis zum Hookordner und die Datei nach `lstat` kein Verweis, Besitzer root, nicht schreibbar
   für Gruppe und andere. Danach öffnen; `fstat` muss dasselbe Gerät und denselben Inode zeigen. Höchstens 16 MiB
   (`exporttor::programm::DATEI_GRENZE`). Fehlt etwas: 69 `wb.vorgabe_datei_fehlt` mit `(hook)`; sonst 69 `wb.vorgabe_datei_unsicher` mit
   `(hook)`.
5. `hook.json` mit dem Leser des Hooks prüfen (Konto gleich `<uid>`, `optionen` genau der Pfad oben). Sonst 69 `wb.vorgabe_datei_form` mit
   `(hook)`.
6. `optionen.json` lesen wie in Schritt 4, aber strenger: der Hookordner `root:root` und genau 0755, die Datei `root:root` und genau 0644
   (keine Sonderbits), wie `postinst` sie schreibt. Fehler wie Schritt 4 mit `(optionen)`.
7. Die alte Datei mit `exporttor::optionen::Optionen::laden` prüfen, dem Leser des Hooks. Sonst 69 `wb.vorgabe_datei_form` mit
   `(optionen, et.vorgabe_ungueltig)`.
8. Steht die Normalform schon in `push_tor.zielrepos`, ohne Groß- und Kleinschreibung verglichen wie in Stufe 8, schreibt der Befehl
   nichts und geht zu Schritt 12. Die Zeile ist dann `wb.vorgabe_schon_eingetragen`.
9. Der neue Inhalt entsteht aus den alten Bytes. Die Normalform kommt als letzter Eintrag in `push_tor.zielrepos`. Fehlt die Liste, kommt
   `"zielrepos": [...]` als letzter Schlüssel in `push_tor`. Fehlt `push_tor`, kommt `"push_tor": {"zielrepos": [...]}` als letzter
   Schlüssel der Wurzel. Vor dem Einschub steht `, `, außer der Behälter ist leer. Der Einschub kommt vor den Leerraum vor der schließenden
   Klammer. Gewählt wird die eine Stelle, deren Ergebnis den gewünschten Wertebaum gibt. Gibt es keine oder mehr als eine solche Stelle,
   oder mehr als 4096 Klammern zum Probieren, schreibt der Befehl den Wertebaum neu (`serde_json::to_vec_pretty`, Zeilenende) und gibt eine
   zweite Zeile `wb.vorgabe_neu_geschrieben`.
10. Der neue Inhalt muss `Optionen::laden` bestehen, und die URL muss danach ein Zielrepo nach dem Vergleich von Stufe 8 sein
    (`normalform(url)` gleich einem Eintrag ohne Groß- und Kleinschreibung). Sonst 65 `wb.vorgabe_wert`, etwa bei 65 Einträgen mit
    `(optionen, et.vorgabe_ungueltig)`.
11. Ersetzen: Die Datei wird nach der Regel von Schritt 6 erneut gelesen; sind die Bytes anders, 75 `wb.vorgabe_veraendert`. Dann entsteht
    `optionen.json.neu` mit `O_EXCL` und Modus 0644. Besteht sie schon, endet der Aufruf mit 75 `wb.vorgabe_belegt`. Danach: Modus genau
    0644 setzen (gegen die umask), `root:root` per `fstat` prüfen, schreiben, `fsync`, die alte Datei ein drittes Mal vergleichen, dann
    `rename` und `fsync` des Ordners. Scheitert ein Schritt, wird `optionen.json.neu` entfernt (70 `wb.system` oder 75).
12. Gegenprobe auf dem Weg des Hooks: `hook.json` neu lesen und prüfen wie in Schritt 4 und 5. Dann `optionen.json` öffnen wie
    `datei_lesen` des Tors, mit `Optionen::laden` prüfen und den Vergleich von Stufe 8 wiederholen. Sonst 70 `wb.vorgabe_nachpruefung`.

Zeilen (je eine, ASCII, höchstens 200 Byte, ohne Pfad, uid, Name, URL oder Eintrag):

| Code | rc | Satz |
|---|---|---|
| `wb.vorgabe_gesetzt` | 0 | `Die Datei ist geschrieben und hat die Form ihres Vertrags (optionen).` |
| `wb.vorgabe_neu_geschrieben` | 0 | zweite Zeile: `Die Datei ist aus ihrem Inhalt neu geschrieben; die anderen Felder sind inhaltlich gleich, nicht byte-gleich (optionen).` |
| `wb.vorgabe_schon_eingetragen` | 0 | `Das Zielrepo steht schon in der Datei; nichts ist geschrieben (optionen).` |
| `wb.vorgabe_url` | 65 | `Die URL hat keine Normalform des Ausfuhrtors; nichts ist gelesen oder geschrieben (optionen).` |
| `wb.vorgabe_datei_fehlt` | 69 | `Der Hookordner oder die Datei fehlt; nichts ist geschrieben (hook).` oder `(optionen).` |
| `wb.vorgabe_datei_unsicher` | 69 | `Die Datei oder ein Ordner darueber ist eine Verknuepfung oder hat nicht Besitzer und Modus des Vertrags; nichts ist geschrieben (hook).` oder `(optionen).` |
| `wb.vorgabe_datei_form` | 69 | `Die alte Datei hat eine falsche Form; nichts ist geschrieben (hook).` oder `(optionen, <code des tors>).` |
| `wb.vorgabe_wert` | 65 | `Der neue Inhalt verletzt die Form des Vertrags; nichts ist geschrieben (optionen[, <code des tors>]).` |
| `wb.vorgabe_veraendert` | 75 | `Die Datei hat sich waehrend des Aufrufs geaendert; nichts ist geschrieben (optionen).` |
| `wb.vorgabe_belegt` | 75 | `Ein anderer Aufruf schreibt die Datei gerade, oder seine neue Datei liegt noch im Ordner; nichts ist geschrieben (optionen).` |
| `wb.vorgabe_nachpruefung` | 70 | `Die geschriebene Datei besteht die Pruefung nicht (optionen).` |

Übernommen: `wb.aufruf` 64, `wb.nicht_erhoeht` 77, `wb.system` 70, `wb.konto_unbekannt` 67, `wb.konto_nicht_pruefbar` 69.

Was der Befehl nicht tut:

- Er entfernt kein Zielrepo. Ein Befehl zum Entfernen ist offen.
- Er setzt weder `push_tor.repo_projekte` noch eine Sitzung. **Folge (hergeleitet aus `rust/crates/exporttor/src/entscheid.rs`, Stufe 4):**
  Sobald die Liste nicht leer ist, lehnt der Hook einen Push ohne Projekt mit `et.projekt_unbekannt` ab. Ohne Sitzungsdatei kommt das
  Projekt nur aus `push_tor.repo_projekte`. Für den eigenen Push der Person reicht der Eintrag allein darum nicht. Die Zuordnung setzt
  `wb vorgabe setzen repo-projekt` (unten; Nachtrag 16.12.2026). alt: „… reicht der Eintrag allein darum nicht (offen).“
- Er ändert `hook.json` und `pflichten.json` nicht. Mit einem Eintrag laufen für dieses Ziel die Inhaltsstufen ab Stufe 9 (Pflichtendatei,
  Sperrliste, Geheimnisse).
- Er räumt einen Rest `optionen.json.neu` nach einem Absturz nicht weg. Bis root ihn entfernt, endet jeder Aufruf mit 75
  `wb.vorgabe_belegt`.
- Er sperrt nur zwei Aufrufe dieses Befehls gegeneinander, nicht einen Schreiber von Hand. `postinst` schreibt die Datei nur, wenn sie
  fehlt oder nicht `root:root` 0644 ist.

Fälle für die Abnahme (Linux-VM mit dem deb, ein Konto mit `sudo`, eine Testperson mit Hookordner aus `postinst`; vor und nach jedem Fall
`sha256sum /var/lib/werkbank/ausfuhrtor/<uid>/optionen.json`):

| Nr. | Fall | Erwartet |
|---|---|---|
| ZR1 | `sudo wb vorgabe setzen zielrepo <konto> https://git.firma.example/team/produkt.git` auf der Vorgabe von `postinst` | rc 0, genau `wb.vorgabe_gesetzt`; Hash gleich dem Prüfwert unten; `stat -c '%U:%G %a'` gibt `root:root 644` |
| ZR2 | derselbe Aufruf noch einmal, und mit `ssh://git@GIT.firma.example:22/team/produkt` | rc 0, `wb.vorgabe_schon_eingetragen`; Hash unverändert |
| ZR3 | URL `file:///srv/git/produkt`, `/srv/git/produkt`, `git://git.firma.example/team/produkt`, `https://10.0.0.1/team/produkt`, `https://gitserver/team/produkt`, `https://git.firma.example/team/produkt.git.git` | rc 65 `wb.vorgabe_url`; Hash unverändert |
| ZR4 | ZR1 ohne `sudo` | rc 77 `wb.nicht_erhoeht`; Hash unverändert |
| ZR5 | `chmod 0664 optionen.json`, dann ZR1; danach `chmod 0644`. Ebenso `chown <konto> optionen.json`, `chmod 0775` des Hookordners und `optionen.json` als Verweis auf eine Kopie | rc 69 `wb.vorgabe_datei_unsicher` mit `(optionen)`; Inhalt unverändert |
| ZR6 | `hook.json` nennt eine andere uid oder einen anderen Pfad für `optionen` (von Hand als root geschrieben) | rc 69 `wb.vorgabe_datei_form` mit `(hook)`; Hash unverändert |
| ZR7 | `optionen.json` mit `{"push_tor":{"zielrepo":[]}}` | rc 69 `wb.vorgabe_datei_form` mit `(optionen, et.vorgabe_ungueltig)`; Hash unverändert |
| ZR8 | ein Rest `optionen.json.neu` liegt im Hookordner | rc 75 `wb.vorgabe_belegt`; Hash unverändert; der Rest bleibt |
| ZR9 | Gegenprobe vor ZR1: ein Push der Testperson aus ihrem umgestellten Repo an das Ziel | abgelehnt (`et.ziel_nicht_eingetragen`) |
| ZR10 | Gegenprobe nach ZR1: derselbe Push | nicht mehr `et.ziel_nicht_eingetragen`. Ohne `push_tor.repo_projekte` und ohne Sitzung `et.projekt_unbekannt` (siehe oben); nach RP1 geht er durch (Fall RP9) |

Den Fall „die Datei ändert sich vor dem Ersetzen“ prüft der Test `a_file_changed_before_the_replacement_is_not_written`; in der VM ist er
ohne einen zweiten Schreiber zur rechten Zeit nicht herstellbar. Den Fall „eine leere Liste sperrt weiter, wenn der Aufruf scheitert“
prüft `an_empty_list_still_locks_when_the_call_fails`.

Prüfwert für die Anleitung der Team-Tests: Die Vorgabe von `postinst` ist `{"push_tor":{"zielrepos":[]}}` ohne Zeilenende, 29 Byte,
SHA-256 `f3577b767ab175e0040e648f642e4ebd107f417e473c4e9f273dbfcc019a339b`. Nach
`wb vorgabe setzen zielrepo <konto> https://git.firma.example/team/produkt.git` hat die Datei 61 Byte, SHA-256
`ad02330c5d0d5854100a97cc75afa4834cb48fe9b804e3e63d36348ee34bc9b6`, und genau diesen Inhalt:

```json
{"push_tor":{"zielrepos":["git.firma.example/team/produkt"]}}
```

Der Hash hängt nicht von Konto oder uid ab. Der Test `the_template_gives_the_check_value_of_the_guide`
(`src/wb/vorgabe/setzen/zielrepo/tests.rs`) hält beide Prüfwerte fest.

`wb vorgabe setzen repo-projekt <konto> <url> <projekt>` (nur Linux; Nachtrag 16.12.2026, Entscheid des Orchestrators) ordnet ein Remote
in den Optionen des Ausfuhrtors einer Person einem Projekt zu. Ohne Sitzung nimmt der Hook das Projekt eines Pushs nur aus
`push_tor.repo_projekte` (`rust/crates/exporttor/src/hook.rs`, Zuordnung des Remotes; Vertrag `export-tor`, Abschnitt 13.3). Ohne
Projekt lehnt Stufe 4 jeden Push ab, sobald `push_tor.zielrepos` nicht leer ist (`rust/crates/exporttor/src/entscheid.rs`,
`et.projekt_unbekannt`). `hook.json` von `postinst` nennt keine `sitzung`. Unter Weg G öffnet darum erst dieser Befehl zusammen mit
`setzen zielrepo` den eigenen Push der Person. Er schreibt dieselbe Datei auf derselben Schreibstrecke wie `setzen zielrepo`.

- **Form.** Genau drei Werte, keine Option und kein Wert mit `--`. `<konto>` und `<url>` wie bei `setzen zielrepo`. `<projekt>` ist ein
  Projektschlüssel.
- **Regeln.** Der Schlüssel ist die Normalform der URL nach `exporttor::zielrepo::normalform` und `eintrag_gueltig`, wie bei
  `setzen zielrepo`. Das Projekt prüft die Regel des Lesers, `schluessel_gueltig` (`^[a-z0-9][a-z0-9._-]{0,63}$`). Dafür ist sie als
  `exporttor::optionen::schluessel_gueltig` neu öffentlich, als Wiederexport aus dem internen Modul `form` (kleinste Öffnung, keine zweite
  Regel). Ein Projekt muss nicht in `push_tor.projekte` stehen; diese Einträge sind wahlweise (Stufen 6 und 7).
- **Ort, Programm, Windows.** Wie bei `setzen zielrepo`: genau `/var/lib/werkbank/ausfuhrtor/<uid>/optionen.json`, über `hook.json`
  geprüft. Unter Windows endet der Aufruf mit 64 `wb.aufruf` (offen wie dort).
- **Geteilte Schreibstrecke.** `rust/crates/werkbank-pruefen/src/wb/vorgabe/setzen/zielrepo.rs` enthält die gemeinsame Funktion
  `schreiben`: Erhöhung, uid, `hook.json`, Ort, alte Datei, Ersetzen, Gegenprobe. Beide Befehle rufen sie mit ihrem eigenen neuen Inhalt
  und ihrer eigenen Prüfung auf.

Schritte; jeder endet mit seinem Code, und die Datei bleibt dann Byte für Byte, wie sie war:

1. Form des Aufrufs (64 `wb.aufruf`), dann die URL (65 `wb.vorgabe_url`), dann das Projekt (65 `wb.vorgabe_projekt`). Bis hier liest der
   Befehl nichts.
2. bis 7. Wie die Schritte 2 bis 7 von `setzen zielrepo`, mit denselben Codes.
8. Ein Schlüssel von `push_tor.repo_projekte`, der ohne Groß- und Kleinschreibung gleich der Normalform ist, ist der bisherige Schlüssel.
   Der Lader erlaubt höchstens einen. Hat er schon `<projekt>`, schreibt der Befehl nichts und geht zu Schritt 12. Die Zeile ist dann
   `wb.vorgabe_schon_eingetragen`.
9. Der neue Inhalt entsteht aus den alten Bytes.
   - Mit bisherigem Schlüssel bleibt dessen Schreibweise. Nur sein Wert wird ersetzt: Gewählt wird die eine Stelle des alten Werts als
     JSON-Text, deren Ersetzung den gewünschten Wertebaum gibt.
   - Ohne bisherigen Schlüssel kommt `"<normalform>": "<projekt>"` als letztes Glied in `push_tor.repo_projekte`. Fehlt die Zuordnung,
     kommt `"repo_projekte": {...}` als letzter Schlüssel in `push_tor`. Fehlt `push_tor`, kommt `"push_tor": {"repo_projekte": {...}}`
     als letzter Schlüssel der Wurzel. Einschub, Leerraum und Wahl der Stelle wie Schritt 9 von `setzen zielrepo`.
   - Gibt es keine oder mehr als eine Stelle, oder mehr als 4096 zum Probieren, schreibt der Befehl den Wertebaum neu und gibt die Zeile
     `wb.vorgabe_neu_geschrieben`.
10. Der neue Inhalt muss `Optionen::laden` bestehen. Danach muss der Hook für die URL genau `<projekt>` finden: die Normalform gleich einem
    Schlüssel ohne Groß- und Kleinschreibung, wie `hook.rs` sucht. Sonst 65 `wb.vorgabe_wert`, etwa bei 257 Gliedern mit
    `(optionen, et.vorgabe_ungueltig)`.
11. Ersetzen wie Schritt 11 von `setzen zielrepo`.
12. Gegenprobe wie Schritt 12 von `setzen zielrepo`, aber mit der Prüfung von Schritt 10 statt des Vergleichs von Stufe 8.

Zeilen (je eine, ASCII, höchstens 200 Byte, ohne Pfad, uid, Name, URL oder Schlüssel; nur `wb.vorgabe_ersetzt` nennt das alte Projekt).
Auf `wb.vorgabe_gesetzt` folgen, wenn sie zutreffen, `wb.vorgabe_ersetzt`, dann `wb.vorgabe_neu_geschrieben`, zuletzt
`wb.vorgabe_ziel_fehlt`. Auf `wb.vorgabe_schon_eingetragen` folgt nur `wb.vorgabe_ziel_fehlt`, wenn es zutrifft.

| Code | rc | Satz |
|---|---|---|
| `wb.vorgabe_gesetzt` | 0 | wie bei `setzen zielrepo` |
| `wb.vorgabe_schon_eingetragen` | 0 | `Das Remote steht schon mit diesem Projekt in der Datei; nichts ist geschrieben (optionen).` |
| `wb.vorgabe_ersetzt` | 0 | weitere Zeile: `Das Remote war dem Projekt <altes projekt> zugeordnet; dieser Wert ist ersetzt (optionen).` |
| `wb.vorgabe_ziel_fehlt` | 0 | weitere Zeile: `Das Remote steht nicht in push_tor.zielrepos; die Zuordnung wirkt erst mit diesem Zielrepo (optionen).` |
| `wb.vorgabe_projekt` | 65 | `Das Projekt hat nicht die Form eines Schluessels des Ausfuhrtors; nichts ist gelesen oder geschrieben (optionen).` |

Alle anderen Codes wie bei `setzen zielrepo`, mit demselben Satz.

Entscheide (decision 2026-12-16):

- Steht die URL nicht in `push_tor.zielrepos`, schreibt der Befehl trotzdem und meldet `wb.vorgabe_ziel_fehlt` (rc 0). Grund: Ohne
  Zielrepo wirkt die Zuordnung nicht, schadet also nicht.
- Ein anderes Projekt ersetzt den Wert und nennt den alten in `wb.vorgabe_ersetzt`.

Was der Befehl nicht tut:

- Er entfernt keine Zuordnung und trägt kein Zielrepo ein.
- Er schreibt nichts nach `push_tor.projekte`, also kein Zweigmodell und kein Ticketmuster.
- Er ändert `hook.json` nicht und legt keine Sitzung an. Läuft eine Sitzung, gilt ihr Projekt, nie die Zuordnung (Vertrag `export-tor`,
  Abschnitt 13.3).
- Er öffnet keinen anderen Remote. Ein Push an einen Remote ohne Zuordnung bleibt nach Stufe 4 abgelehnt, solange `push_tor.zielrepos`
  nicht leer ist (Fall RP10).

Fälle für die Abnahme (Aufbau wie ZR1 bis ZR10; `<url>` ist `https://git.firma.example/team/produkt.git`):

| Nr. | Fall | Erwartet |
|---|---|---|
| RP1 | ZR1, danach `sudo wb vorgabe setzen repo-projekt <konto> <url> produkt` | rc 0, genau `wb.vorgabe_gesetzt`; Hash gleich dem Prüfwert unten; `stat -c '%U:%G %a'` gibt `root:root 644` |
| RP2 | derselbe Aufruf noch einmal, und mit `ssh://git@GIT.firma.example:22/team/produkt` | rc 0, genau `wb.vorgabe_schon_eingetragen`; Hash unverändert |
| RP3 | nach RP1 mit Projekt `produkt2`, danach RP1 noch einmal | erst rc 0 `wb.vorgabe_gesetzt` und `wb.vorgabe_ersetzt` mit `produkt`; dann rc 0 `wb.vorgabe_gesetzt` und `wb.vorgabe_ersetzt` mit `produkt2`, Hash wieder gleich dem Prüfwert |
| RP4 | URL wie ZR3; Projekt `Produkt`, `team/produkt`, `-produkt` oder 65 Zeichen | rc 65 `wb.vorgabe_url` oder `wb.vorgabe_projekt`; Hash unverändert |
| RP5 | RP1 ohne `sudo` | rc 77 `wb.nicht_erhoeht`; Hash unverändert |
| RP6 | Rechte und Verweise wie ZR5 | rc 69 `wb.vorgabe_datei_unsicher` mit `(optionen)`; Inhalt unverändert |
| RP7 | auf der Vorgabe von `postinst` ohne ZR1 | rc 0, `wb.vorgabe_gesetzt` und `wb.vorgabe_ziel_fehlt` |
| RP8 | ein Rest `optionen.json.neu` liegt im Hookordner | rc 75 `wb.vorgabe_belegt`; Hash unverändert; der Rest bleibt |
| RP9 | Gegenprobe: zielrepo und repo-projekt nacheinander (RP1), dann ein Push der Testperson ohne Sitzung aus ihrem umgestellten Repo an `<url>` | weder `et.projekt_unbekannt` (Stufe 4) noch `et.ziel_nicht_eingetragen` (Stufe 8); das Tor prüft den Inhalt ab Stufe 9. Vor RP1, nur nach ZR1: `et.projekt_unbekannt` (ZR10) |
| RP10 | nach RP1 ein Push an einen anderen Remote, etwa `https://git.firma.example/team/anderes.git` | abgelehnt mit `et.projekt_unbekannt` |

Die Fälle „Datei verändert“, „volle Zuordnung (256 Glieder)“, „Doppel nach Kleinschreibung“ und „ein Abbruch lässt Stufe 4 sperren“
prüfen die Tests in `src/wb/vorgabe/setzen/repo_projekt/tests.rs`. Dort ist die Gegenprobe von RP9 ohne VM nachgebildet: Der Test
`zielrepo_and_repo_projekt_one_after_the_other_open_the_push_of_the_person` ruft beide Befehle nacheinander. Danach ruft er
`exporttor::entscheid::entscheide` für einen Push ohne Sitzung, mit dem Projekt aus der Zuordnung, wie der Hook es findet. Vorher endet
der Push in Stufe 4 mit `et.projekt_unbekannt`. Danach endet er erst in Stufe 9, weil der Test keine Pflichtendatei gibt.

Prüfwert für die Anleitung der Team-Tests: Ausgang ist die Vorgabe von `postinst` (29 Byte, Prüfwert oben). Nach ZR1 und RP1, in dieser
Reihenfolge, hat die Datei 125 Byte, SHA-256 `f13f7d776a104225e767adec560f57f5eeeae8680da08985e224ac43f64f75ee`, und genau diesen
Inhalt ohne Zeilenende:

```json
{"push_tor":{"zielrepos":["git.firma.example/team/produkt"], "repo_projekte": {"git.firma.example/team/produkt": "produkt"}}}
```

Der Hash hängt nicht von Konto oder uid ab. In der umgekehrten Reihenfolge entsteht derselbe Wertebaum mit anderen Bytes. Der Test
`zielrepo_and_repo_projekt_one_after_the_other_open_the_push_of_the_person` hält den Prüfwert fest.

**Laufordner einer Person** (Entscheid des Orchestrators, 01.12.2026, Punkt 4; Halter-Vertrag, OPEN 40). Die MSI legt nur
`%ProgramData%\agent-workbench\lauf\` an. Den Ordner `%ProgramData%\agent-workbench\lauf\<SID>\` einer Person legt ein Administrator an:

```
wb laufordner anlegen <konto>
```

`<konto>` ist ein Kontoname oder eine SID in Textform (Anfang `S-` oder `s-`; eine SID wird nie als Name nachgeschlagen). Schritte in
fester Reihenfolge, jeder endet bei einem Fehler mit seinem Code:

1. Form des Arguments: ein Name hat 1 bis 256 Byte und kein Steuerzeichen, sonst `wb.aufruf`.
2. Erhöhte Rechte des Prozesses über `winsys::erhoeht` (`TokenElevation` des eigenen Tokens), sonst `wb.nicht_erhoeht`, ohne ein Konto
   nachzuschlagen oder etwas anzulegen; scheitert die Abfrage, `wb.system`. alt: „Der Baustein in `winsys` fehlt noch: heute endet der
   Befehl hier mit `wb.baustein_fehlt` `(erhoeht)`, ohne ein Konto nachzuschlagen oder etwas anzulegen.“
3. Die SID: ein Name über `winsys::konto_person` (`LookupAccountNameW`; unbekannt: `wb.konto_unbekannt`; ein Konto, das das System nicht
   als `SidTypeUser` meldet: `wb.keine_person`). Jede SID muss die Form eines Kontos einer Person haben: `S-1-5-21-<a>-<b>-<c>-<rid>` mit
   `rid` ab 1000 oder `S-1-12-1-<a>-<b>-<c>-<d>` (ein Konto aus Entra ID: genau vier Dezimalteile nach `S-1-12-1-`, jeder ohne führende
   Null und höchstens `4294967295`), sonst `wb.keine_person` (also auch `SYSTEM`, die Gruppe der Administratoren und die eingebauten
   Konten unter 1000, darunter `Administrator`, ferner `S-1-12-2-…` und `S-1-12-1-…` mit drei oder fünf Teilen). Für die zweite Form
   gilt keine untere Grenze des letzten Teils (Vorschlag: die vier Teile sind die Objektkennung des Kontos im
   Verzeichnis, und dort gibt es kein eingebautes Konto mit festem Wert; hergeleitet, nicht gemessen). Beide Befehle, `wb laufordner
   anlegen` und `wb halter einrichten`, prüfen dieselbe Regel (`wb::person_form::ist_person`), und sie ist dieselbe Form wie die
   Schlüssel von `halter.json` (Halter-Vertrag, Abschnitt 2.2a) und der Dienstteil des Modellwegs. Entscheid des Orchestrators,
   16.12.2026; alt: „Jede SID muss die Form eines Kontos einer Person haben: `S-1-5-21-<a>-<b>-<c>-<rid>` mit `rid` ab 1000, sonst
   `wb.keine_person`.“ Eine SID in Textform wird zuerst ohne System in dieser Form geprüft und danach über `winsys::sid_person`
   (`LookupAccountSidW`): meldet das System sie nicht als `SidTypeUser`, endet der Befehl mit `wb.keine_person`; scheitert die Abfrage
   (jeder Fehler des Systems, auch 1332 für eine nicht auflösbare SID und eine Domäne außer Reichweite), mit `wb.konto_nicht_pruefbar`.
   In beiden Fällen ist nichts angelegt. alt: „Die SID: aus der Textform ohne System, nur in der Form geprüft“. Älter: „sonst über
   `winsys::konto_sid` (`LookupAccountNameW`; unbekannt: `wb.konto_unbekannt`)“.
4. `%ProgramData%` über `winsys::programmdaten` (nie aus der Umgebung; der rohe Registrywert mit dem Laufwerk des
   Windows-Verzeichnisses, Vertrag Windows-Einschluss, Nachtrag „Ort ohne Umgebung“); der Pfad `<ProgramData>\agent-workbench\lauf\<SID>`
   muss die Form von `winsys::windows_pfad` haben. Scheitert ein Aufruf des Systems, endet der Befehl mit `wb.system`; ist der Ort
   sonst nicht zu bestimmen oder hat er eine andere Form, mit `wb.ort_fremd` (69; Entscheid des Orchestrators, 02.12.2026). alt:
   „sonst `wb.system`“ für jeden dieser Fälle.
4b. Die Ebene `<ProgramData>\agent-workbench` über `winsys::eltern_oeffnen` (Entscheid des Orchestrators, 01.12.2026: jeder Verbraucher
   unter der Ebene verlangt eine Ebene ohne Reparse-Punkt und mit Besitzer Administratoren oder `SYSTEM`, fail closed). Fehlt sie,
   `wb.paketordner_fehlt`; ist sie ein Reparse-Punkt oder umgelenkt (auch eine Junction weiter oben im Pfad), kein Ordner, hat sie einen
   anderen Besitzer oder eine offene Liste, `wb.paketordner_unsicher` (69); liegt sie nicht auf dem Volume des Windows-Verzeichnisses
   (`winsys::Fehler::Volume`, geprüft am offenen Griff), `wb.ort_fremd` (69; Entscheid des Orchestrators, 02.12.2026); jeder andere
   Fehler `wb.system`. Nichts ist angelegt. alt:
   ohne diesen Schritt; eine Junction an der Ebene fand erst Schritt 5 am Elternordner `lauf\` und endete mit `wb.system`, und den
   Besitzer der Ebene prüfte niemand.
5. Anlegen über `winsys::verwaltet_anlegen_mit_leser(pfad, Art::Ordner, SID der Person)` (Antwort a unten). Ein bestehender Ordner
   ergibt `wb.laufordner_besteht`. `wb` legt `%ProgramData%\agent-workbench` und `%ProgramData%\agent-workbench\lauf` nie an; der Baustein
   prüft den Elternordner mit `winsys::eltern_oeffnen`. Fehlt einer der beiden, endet der Befehl mit `wb.paketordner_fehlt` (alt:
   „`wb.baustein_fehlt` `(paketordner)`“; ein fehlender Ordner der Installation ist kein fehlender Baustein). Ist `lauf\` ein
   Reparse-Punkt oder umgelenkt, hat er einen anderen Besitzer oder eine offene Liste (`Umgelenkt`, `Fremd`, `Offen`), endet der Befehl
   mit `wb.paketordner_unsicher` (69); liegt `lauf\` oder der neue Ordner nicht auf dem Volume des Windows-Verzeichnisses (`Volume`),
   mit `wb.ort_fremd` (69; beides Entscheid des Orchestrators, 02.12.2026). Jeder andere Fehler, auch eine abweichend zurückgelesene
   Liste, ergibt `wb.system`. alt: „Jeder andere Fehler, auch ein Elternordner mit falschem Besitzer oder offener Liste und eine
   abweichend zurückgelesene Liste, ergibt `wb.system`.“ Der Griff des neuen Ordners ist vor dem Ende des Befehls geschlossen. alt: „Anlegen mit Besitzer
   `BUILTIN\Administrators`, geschützter Liste ohne Vererbung von oben, Administratoren und `SYSTEM` voll, die Person nur lesen; ein
   bestehender Ordner ergibt `wb.laufordner_besteht`. Der Baustein in `winsys` fehlt noch: heute `wb.baustein_fehlt`
   `(laufordner_anlegen)`.“

5b. **Der Protokollordner (Projektentscheid, 05.12.2026).** Im selben erhöhten Lauf, nach Schritt 5 und ohne einen zweiten Aufruf: der
   Ordner `<ProgramData>\agent-workbench\protokoll\<SID>` der Person (`<SID>` dieselbe SID) mit demselben Mechanismus wie in Schritt 5:
   Besitzer `BUILTIN\Administrators`, der Deskriptor geht an die Anlage selbst, die Liste wird am offenen Griff zurückgelesen, ein
   bestehender Eintrag wird nie überschrieben (`CREATE_NEW`). Der Pfad hat die Form von `winsys::windows_pfad`, sonst `wb.ort_fremd`
   (vor jeder Anlage). Die Liste ist geschützt und hat genau diese Einträge in dieser Reihenfolge: `(A;OICI;FA;;;BA)(A;OICI;FA;;;SY)
   (A;OICI;0x1301bf;;;<SID>)(A;OICI;0x1301bf;;;<Dienst-SID>)` (die Liste baut und prüft allein `winsys`; `wb` ruft nur dessen Aufruf; alt: drei Einträge ohne `<Dienst-SID>`); die Person und der Dienst dürfen ändern, aber nicht `WRITE_DAC` und nicht `WRITE_OWNER`; die Dateien darin erben dieselbe
   Liste. Ergebnis: `protokoll\` fehlt oder die zurückgelesene Liste weicht ab: `wb.protokollordner` (69), und der neue Ordner wird
   wieder entfernt, wenn er schon da war; `protokoll\` umgelenkt, mit anderem Besitzer oder offener Liste: `wb.paketordner_unsicher`
   (69); anderes Volume: `wb.ort_fremd` (69). Der Baustein ist `winsys::protokoll_anlegen`; in jedem dieser Fälle ist der Laufordner
   schon angelegt, und nichts ist in schwächerer Form gemacht. alt: „`winsys` hat noch keinen Aufruf dafür: `wb.baustein_fehlt` `(protokollordner)`“. Jeder Ordner steht für sich: Besteht der Laufordner schon,
   wird der Protokollordner trotzdem angelegt (eine Person, deren Laufordner älter ist, bekommt ihn mit dem nächsten Aufruf);
   `wb.laufordner_besteht` (73) gilt nur, wenn beide bestehen. Ein bestehender Protokollordner wird geprüft, nie überschrieben: `winsys::protokoll_oeffnen` prüft Besitzer `BA` und genau die vier
   Einträge in dieser Reihenfolge (alt: „drei“); stimmt die Liste, gilt der Ordner als bestehend (`wb.laufordner_besteht`, wenn auch der Laufordner besteht), sonst endet der Befehl mit `wb.protokollordner` (69); ein umgelenkter Ordner ergibt `wb.paketordner_unsicher`, ein anderes Volume `wb.ort_fremd`. alt: „Ein bestehender Protokollordner wird hier nicht geprüft; die Prüfung gehört zum Dienst, der ihn verwendet.“ Die Dateien der Kette (`vorgabe-<JJJJ-MM>.jsonl`, `vorgabe.anker.jsonl`) legt `wb` nicht an: Der Dienst legt sie mit `winsys::protokoll_datei_anlegen` und öffnet sie mit `winsys::protokoll_datei_oeffnen` (Zugriff `Anhaengen` für die Monatsdatei, `Lesen` für frühere Monate, `Sperre` für die Ankerdatei, die auch die Sperre der Quelle ist); jede Datei erbt die vier Einträge des Ordners, hat genau einen Link und gehört der Person, dem Dienst, den Administratoren oder `SYSTEM`; ein Verstoß ergibt dort `Fehler::Fremd`, `Offen` oder `Umgelenkt`. Schritt 5b alt: „Der Befehl legt nur den Laufordner an.“

6. **Die drei Laufdateien (Nachtrag 11.12.2026, Entscheide des Orchestrators, 11.12.2026; OPEN 40 geschlossen).** Der Aufruf ist
   `wb laufordner anlegen <konto> --projektwurzel <pfad> [--projektwurzel <pfad> …] [--ca-zulassung zugelassen|offen|abgelehnt]`.
   Die Optionen stehen nach dem Konto, je mit ihrem Wert. Ohne `--projektwurzel` endet der Befehl vor Schritt 2 mit
   `wb.projektwurzel_fehlt` (64) und legt nichts an. Eine Projektwurzel ohne die Form von `winsys::windows_pfad`, eine doppelte (Vergleich
   nach Kleinschreibung) oder mehr als 16 ergeben `wb.projektwurzel_form` (64); eine unbekannte Option, eine Option ohne Wert, ein zweites
   `--ca-zulassung` oder ein anderer Wert ergeben `wb.aufruf` (64). Alles das wird vor Schritt 2 geprüft. alt: `wb laufordner anlegen
   <konto>` ohne Optionen legte nur die beiden Ordner an und endete mit 0.
   Nach Schritt 5b, im selben erhöhten Lauf, in dieser Reihenfolge; jeder Schritt endet bei einem Fehler mit seinem Code, und jeder Fehler
   vor 6f lässt keine Datei zurück:
   - 6a. Das Profil der Person über `winsys::profil_von(SID)` (`ProfileImagePath` unter `ProfileList`, ohne Umgebung). Ohne Eintrag (die
     Person hat sich nie angemeldet) `wb.profil_fehlt` (69); ein Profilordner anderer Form, umgelenkt, fehlend oder kein Ordner
     `wb.ort_fremd`. alt (bis zum Merge von `profil_von`, 11.12.2026): `wb.baustein_fehlt` `(profil)` (69). Die Daten der Person liegen unter `<Profil>\AppData\Local\agent-workbench` (Vertrag `start`,
     Schritt 3, F1); hat dieser Pfad nicht die Form von `windows_pfad`, `wb.ort_fremd`.
   - 6b. Der Ordner von Windows (`winsys::windows_ordner`) und der Ordner der Installation aus dem eigenen Programmpfad
     (`<Installation>\bin\wb.exe`; sonst `wb.ort_fremd`). Jeder der fünf Programmordner `<Installation>`, `\bin`, `\lib`, `\lib\brain` und
     `\lib\gate` wird mit `winsys::nicht_umgelenkt_oeffnen` geöffnet: Fehlt einer, `wb.paketordner_fehlt`; ist einer umgelenkt (Verweis,
     Junction, kurzer Name) oder kein Ordner, `wb.paketordner_unsicher`. Geschrieben wird der Endpfad des offenen Ordners der Installation
     (`winsys::kanonisch` ohne `\\?\`).
   - 6c. Die Vorlagen `<Installation>\vorlage\lauf\lauf.json` und `vorgabe.json` (Positivliste, Zeilen `daten`). Sie erben die Liste des
     Produktordners (`ORDNER_RECHTE`; nur `SYSTEM` und die Administratoren schreiben), denn `wb-ordner` verlangt unter dem Produktordner nur
     geerbte Listen; `winsys::verwaltet_oeffnen` nimmt eine geerbte Liste nicht. `wb` öffnet sie darum mit `winsys::ungefolgt_oeffnen`
     (kein Reparse-Punkt gefolgt, nicht umgelenkt, Volume des Windows-Ordners, nur Lesen geteilt) und liest Besitzer und Liste am selben
     Griff mit `winsys::deskriptor`. Das Urteil steht rein in `wb` (`laufdateien::verwaltung_urteil`): Besitzer Administratoren, `SYSTEM`
     oder `TrustedInstaller`; kein erlaubender Eintrag einer anderen SID gibt ein Recht zum Schreiben, Anhängen, Ändern von Attributen,
     Löschen, Löschen eines Kindes, Ändern von Liste oder Besitzer, `ACCESS_SYSTEM_SECURITY`, `MAXIMUM_ALLOWED`, `GENERIC_ALL` oder
     `GENERIC_WRITE`, auch kein nur vererbter Eintrag; ausgenommen ist ein nur vererbter Eintrag von `CREATOR OWNER`. Fehlt eine Vorlage,
     ist sie umgelenkt oder keine Datei, hat sie keinen Besitzer, eine Liste, die `deskriptor` nicht zerlegt, oder fällt das Urteil durch,
     `wb.vorlage_unsicher` (69); ein anderes Volume `wb.ort_fremd`. Ein verweigernder Eintrag zählt nie als erlaubend. alt (bis zum Merge
     von `ungefolgt_oeffnen` und `deskriptor`, 11.12.2026): `wb.baustein_fehlt` `(deskriptor)` (69).
   - 6d. Die Form der Vorlage von `lauf.json` (sonst `wb.vorlage_form`, 69): ein JSON-Objekt ohne doppelten Schlüssel, höchstens 65536
     Byte, `fassung` 1, `ca_zulassung` genau `offen` (die Vorlage lässt die CA nie selbst zu), ohne `harness` und ohne `programmordner`.
     Platzhalter stehen nur am Anfang eines Textes, gefolgt vom Ende oder `\`: `@installation@` (6b), `@daten@` (6a), `@protokoll@`
     (`<ProgramData>\agent-workbench\protokoll\<SID>`, Schritt 5b) und `@windows@` (6b). Ein Text, der mit `@` beginnt und keinen dieser
     Platzhalter trägt, ist ein Formfehler; ein `@` im Inneren eines Pfads (`node_modules\@github`) bleibt. Die Vorlage von `vorgabe.json`
     muss ein JSON-Objekt ohne doppelten Schlüssel sein (höchstens 65536 Byte); `lauf` prüft ihre Form beim Start. Die Vorlagen bleiben
     unverändert und manifestgleich (Entscheid des Orchestrators, 11.12.2026: sonst bräche `wb-ordner --angleichen` das nächste Upgrade
     mit `hash` ab). alt: Harness und Harness-Ordner in der Vorlage, von einem Administrator je Rechner eingetragen.
   - 6d2. Die Harness des Rechners aus `<ProgramData>\agent-workbench\admin\harness.json` (Zeile `admin\` der Tabelle oben), geöffnet mit
     `winsys::verwaltet_oeffnen_leser` mit den Lesern Person und `BUILTIN\Users` (die Liste von `regelebenen` 15.12.4 gibt den Nutzern
     `RX`): Besitzer Administratoren oder `SYSTEM`, geschützte Liste ohne geerbten Eintrag, kein Schreibrecht eines anderen Kontos, nicht
     umgelenkt, Volume des Windows-Ordners; höchstens 65536 Byte. Fehlt sie, `wb.harness_fehlt` (69); ist sie umgelenkt, hat sie einen
     anderen Besitzer, eine offene oder nur geerbte Liste, `wb.harness_unsicher` (69); anderes Volume `wb.ort_fremd`. Form (sonst
     `wb.harness_form`, 69): genau die Schlüssel `fassung` (1), `harness` (1 bis 4 Harness aus `claude`, `copilot`, `pi`, `opencode`, je
     ein Pfad der Form `windows_pfad`, der unter einem der Ordner liegt) und `programmordner` (mindestens einer, Form `windows_pfad`, keiner
     doppelt, keiner in der Installation, mit den fünf Programmordnern höchstens 16).
   - 6e. Jeder Ordner aus `programmordner` von `harness.json` vor dem Schreiben (Entscheid des Orchestrators, 11.12.2026, Punkt b):
     `winsys::ungefolgt_oeffnen` als Ordner (kanonisch, ohne Verweis oder Junction), `winsys::kanonisch` und `winsys::deskriptor`. Das
     Urteil (`laufdateien::harness_urteil`) ist das von 6c und dazu ein erlaubender Eintrag, der für den Ordner selbst gilt (nicht nur
     vererbt), mit Lesen und Ausführen (`0x1200a9`, oder `GENERIC_READ` mit `GENERIC_EXECUTE`) für `ALL APPLICATION PACKAGES`
     (`S-1-15-2-1`) oder `ALL RESTRICTED APPLICATION PACKAGES` (`S-1-15-2-2`). Fällt eine Prüfung durch: `wb.harness_ordner` (69) mit dem
     Rat, das Harness unter `Program Files` zu installieren. Geschrieben wird der Endpfad. Beispiele: ein Harness im Profil (Besitzer die
     Person), hinter einer Junction, ohne Recht der AppContainer.
   - 6f. Die Dateien, in dieser Reihenfolge `lauf.json`, `vorgabe.json`, `einschluss.json`, je mit
     `winsys::verwaltet_anlegen_mit_leser(pfad, Art::Datei, SID der Person)`: Besitzer die Administratoren, die Person liest nur
     (`(A;;FA;;;BA)(A;;FA;;;SY)(A;;FR;;;<SID>)`, Antwort a). Der Inhalt steht vor der ersten Datei fest und wird über den Griff geschrieben
     und mit `FlushFileBuffers` abgeschlossen. `lauf.json` ist die Vorlage mit den Platzhaltern, `ca_zulassung` `offen` oder der Wert der
     Option (nur `--ca-zulassung zugelassen` lässt zu, fail closed), `harness` aus `harness.json` und `programmordner` = die fünf Ordner der
     Installation und danach die geprüften Harness-Ordner. `vorgabe.json` ist die Vorlage unverändert (das Erststart-Profil aus Vertrag 2, wie `postinst` unter Linux).
     `einschluss.json` ist `{"fassung":1,"projektwurzeln":[…],"programmordner":[…],"shell":"powershell"}` mit denselben Programmordnern
     (höchstens 4096 Byte, sonst `wb.projektwurzel_form`). Eine bestehende Datei wird nie überschrieben: `wb` prüft sie mit
     `winsys::verwaltet_oeffnen(…, Art::Datei, SID der Person)`; besteht sie die Prüfung, bleibt sie, und die übrigen Dateien werden
     trotzdem angelegt, sonst endet der Befehl mit `wb.laufdatei_fremd` (69). `wb.laufordner_besteht` (73) gilt nur, wenn beide Ordner und
     alle drei Dateien schon bestehen. Jeder andere Fehler einer Datei beendet den Befehl mit den Codes von Schritt 5; die folgenden Dateien
     werden dann nicht versucht. Scheitert das Schreiben nach dem Anlegen, bleibt eine unvollständige Datei der Administratoren stehen
     (`wb.system`, 70); `lauf` lehnt sie beim Start ab, und ein Administrator entfernt sie (hergeleitet, nicht gemessen).
   - 6g. **Die Startdatei des Kern-Dienstes `kern.json` (Nachtrag 16.12.2026; Entscheid des Orchestrators, 16.12.2026; Vertrag `dienst`,
     DI-L11).** Nach `einschluss.json` legt `wb` als vierte Datei `kern.json` an, mit demselben Baustein, derselben Liste und denselben
     Regeln wie die drei Laufdateien: nie überschreiben, eine bestehende Datei mit `verwaltet_oeffnen` prüfen, sonst `wb.laufdatei_fremd`.
     `wb.laufordner_besteht` (73) gilt seither nur, wenn beide Ordner und alle vier Dateien schon bestehen. alt: „alle drei Dateien“. Fehlt
     nur `kern.json`, legt `wb` sie allein an und endet mit 0. Den Inhalt berechnet `wb` vor der ersten Datei
     (`laufdateien::kern_json`); ein Fehler darin lässt keine Datei zurück. `wb-dienst.exe --startdatei-der-person` liest sie bei der
     Anmeldung der Person (Abschnitt „Start des Kern-Dienstes bei der Anmeldung“). Die Werte (von der Dienstseite angenommen, Entscheid
     des Orchestrators, 16.12.2026) sind die von `lauf.json` in der Form der Startdatei (Vertrag `dienst`, Abschnitt 21 Punkt 10: ohne
     Laufwerk, mit `/`, `<D>` ist `@daten@` in dieser Form):

     | Schlüssel | Wert |
     |---|---|
     | `socket` | `{"ordner": "<D>/dienst", "name": "dienst.sock"}`; den Ordner legt der Dienst selbst an, nicht das Paket |
     | `lokal` | `{"kanal": "werkbank-fenster-<h>"}`, `<h>` die ersten 16 Hexziffern (klein) von SHA-256 über den Text der SID, wie das System ihn liefert (großes `S`), unverändert (`peerkanal::kanal::fenster_windows`). Prüfwert: `S-1-5-21-1-2-3-1001` ergibt `werkbank-fenster-c169ebe52e9c0ba4` |
     | `betrachter` | `{"person": "sid-<SID klein>", "raum": "werkbank", "ansicht": "browser"}`; Prüfwert: `S-1-5-21-1-2-3-1001` ergibt `sid-s-1-5-21-1-2-3-1001`. Die längste SID einer Person (`S-1-5-21` und vier Zahlen mit zehn Ziffern) ergibt 56 Zeichen, unter den 64 einer Kennung nach Vertrag 2 |
     | `deflate` | `true` |
     | `lauf.programm` | `<Installation>\bin\werkbank-lauf.exe` in der Form der Startdatei |
     | `lauf.env` | `{"TERM": "xterm-256color", "SystemRoot": "<Windows-Ordner>"}` (Vertrag `dienst`, Abschnitt 21g; der Wert in Windows-Form) |
     | `lauf.groesse` | `[120, 40]` |
     | `lauf.einstellungen`, `lauf.sitzungen`, `lauf.laufzeit`, `lauf.gespraeche` | die Werte von `lauf.json` |
     | `lauf.ziellisten` | `zustand` von `lauf.json` plus `/sitzungen` |
     | `lauf.protokoll` | der Protokollordner der Person (Schritt 5b) |
     | `anfang` | `{"personen": {"sid-<SID klein>": {"art": "mensch", "rolle": "nutzer"}}, "sitzungen": []}` |

     Ohne `lauf.bestand` (der Dienst lehnt ihn unter Windows ab, Vertrag `dienst`, Abschnitt 21d Punkt 4) und ohne `lauf.marker_*`
     (kein Probelauf unter Windows). Die SID kommt immer aus dem System, nie aus dem Text des Arguments: Ordner, Kanal und Kennung
     entstehen aus `Sid::text` der geprüften SID (`winsys/src/sid.rs`, `Sid::text`). `%ProgramData%` kommt nur aus `winsys::programmdaten()` (Rohwert aus `ProfileList` mit dem Laufwerk von Windows,
     `rust/crates/winsys/src/lib.rs:224-230`; `laufordner.rs`, Funktion `ordner`), nie aus der Umgebung und nie aus
     `SHGetKnownFolderPath`; dasselbe gilt für den Dienst und das Fenster, die den Pfad selbst bilden. Liegen Daten, Protokollordner oder Installation
     nicht auf dem Laufwerk von Windows, oder wäre der Pfad von `dienst.sock` länger als 100 Byte, endet der Befehl mit `wb.ort_fremd`
     (69) und legt keine Datei an. `dienst.sock` bleibt unter Windows ein `AF_UNIX`-Pfad, und der Dienst prüft ihn nach DI1. Mit dem Profil
     `C:\Users\<name>` ist der Pfad `/Users/<name>/AppData/Local/agent-workbench/dienst/dienst.sock` 56 Byte plus der Name; der längste
     Name hätte darum 44 Byte. Enger sind die Sockets jeder Sitzung, `<socket.ordner>/s-<n>/meldung.sock` und `gate.sock` (Entscheid des
     Orchestrators, 16.12.2026; Dienst: `startdatei.rs:19` und `:43`, `sys/windows.rs:4441`, `dienst.rs:2442`, `starten.rs:579-605`,
     `meldung.rs:38`, `gatekanal.rs:36`): Länge von `socket.ordner` + 1 + (2 + d) + 1 + 12 höchstens 100 Byte, `d` die Ziffern von
     `lauf.nummer_max`, ohne den Schlüssel von 255 (d = 3). Der Profilname hat also höchstens 40 − d Byte; `kern.json` schreibt kein
     `nummer_max`, die Grenze ist 37 Byte. Ein längerer Name endet mit `wb.profil_lang` (69, fester Satz „Der Profilordner der Person ist
     fuer die Sockets des Kern-Dienstes zu lang; keine Datei ist angelegt.“) und legt keine Datei an. `wb` rechnet mit der Länge von
     `socket.ordner` in Byte (`laufdateien::sitzung_socket_laenge`, Konstanten `SOCKET_PFAD_MAX`, `SITZUNG_ANFANG`, `NUMMER_MAX`,
     `SITZUNG_SOCKETS`). Ein Name außerhalb von ASCII zählt in UTF-8-Byte (18-mal `ä` geht, 19-mal nicht). alt: „der längste Name hat
     darum 44 Byte, ein Name mit 45 Byte endet mit `wb.ort_fremd`. Ein Name außerhalb von ASCII zählt in UTF-8-Byte (22-mal `ä` geht,
     23-mal nicht).“ Der lokale Weg hat unter Windows keine solche Grenze: Er ist eine Named Pipe, und der Dienst prüft nur die
     Länge des Pipe-Namens (Entscheid des Orchestrators, 16.12.2026); ein Profilname an der Grenze (37 Byte) bekommt `kern.json` mit
     `lokal`. alt: „ein Profilname mit 40 Zeichen bekommt `kern.json` mit `lokal`“.
     alt: „oder wäre ein Socket-Pfad (`dienst.sock` oder `<kanal>.sock`) länger als 100 Byte, endet der Befehl mit `wb.ort_fremd` und legt
     keine Datei an. Mit dem Profil `C:\Users\<name>` gilt das ab einem Namen mit 18 Zeichen (Grenze von DI-L11 Punkt 1, die der Dienst
     auf jedem System prüft; siehe OPEN unten).“
   - Gegenprobe zu Bedingung 1: Die Person kann eine der Dateien nicht schreiben (`verwaltet_anlegen_mit_leser` gibt ihr nur `FR`); der
     VM-Fall versucht es als die Person und erwartet „Zugriff verweigert“.
   - Der VM-Fall ist zugleich die Abnahme von 6d: Ein Administrator ruft `wb laufordner anlegen`, danach startet die Person einen Lauf aus
     dem Installationsordner.
   - **Vorlagen im Paket.** `rust/paket/windows-x64/lieferumfang.txt`: `daten vorlage/lauf/lauf.json datei:paket/windows-x64/lauf-vorlage.json`
     und `daten vorlage/lauf/vorgabe.json datei:paket/windows-x64/vorgabe-vorlage.json` (byte-gleich zu `spec/einstellungen/erststart.json`, Fall `LaufVorlage`). `bau.py lieferliste` prüft sie (`laufvorlage_fehlt`,
     `laufvorlage_form`, `laufvorlage_ziel`): je genau eine Zeile `daten`, wenn die Liste eine der beiden nennt (eine Liste ohne beide
     prüft die Regel nicht, wie die Vorlage des Policy-Hooks; die echte Liste nennt beide, Fall `LaufVorlage`); eine fehlende Quelldatei
     meldet der Bau als `paket.quelle_fehlt`, nicht diese Prüfung; die Vorlage von `lauf.json` hat `fassung` 1, `ca_zulassung`
     `offen`, weder `harness` noch `programmordner`, kein `programme.weiter` (das Paket liefert keinen Weiterleiter; `lauf` verlangt den Schlüssel unter Windows nicht mehr,
     Vertrag `start`, Schritt 3), und jeder Text, der mit `@installation@\` beginnt, nennt ein Ziel der Positivliste oder einen Ordner
     darüber. So zeigt keine Vorlage auf eine fehlende Datei.
   - **Offen in Schritt 6.** (1) Ein Schreibbefehl für `harness.json` gehört nicht zu diesem Nachtrag; ein Administrator legt die Datei
     von Hand mit den Befehlen von `regelebenen` 15.12.4 an. (2) `heim` steht wie im Laufsatz der Abnahme
     auf `@daten@\heim`; ob `lauf` dort das Profil erwartet, ist nicht geprüft. (3) `vorgabe.json` ist das Erststart-Profil von Linux (Route
     `copilot`); unter Windows ist die Route mit dem Halter nicht gemessen.
7. **Elternordner der Projektwurzeln (Entscheid des Orchestrators, 12.12.2026; Vertrag windows-einschluss, Nachtrag „Elternordner
   einer Projektwurzel“).** Nach den drei Dateien schreibt `wb` über `winsys::wurzel_eltern_setzen` den Eintrag `(RA,S)` der Capability
   ohne Vererbung auf jeden Elternordner jeder Projektwurzel, außer `C:\`, `C:\Users` (der Installer) und dem Profil der Person mit allem
   darin („Lauf starten“ schreibt diese als die Person). Die Wurzel selbst gehört nicht dazu. Der Eintrag wird nur geschrieben, wo er
   fehlt; ein fremder Eintrag bleibt, nur ein alter RX-Eintrag der Capability fällt weg, und jede Liste wird zurückgelesen. Alle Ordner
   werden vor der ersten Änderung zum Schreiben der Liste geöffnet. Je Ordner steht eine Zeile auf stdout nach
   `wb.laufordner_angelegt`: `wb.elternordner_gesetzt: <pfad>` oder `wb.elternordner_bestand: <pfad>`.
   - Fehlt dem Konto das Recht (Fehler 5), endet der Befehl mit `wb.eltern_gesperrt` (69), und kein Eintrag ist geändert. Fehlt ein
     Elternordner, ist er umgelenkt oder kein Ordner, endet er mit `wb.eltern_ordner` (69). Jeder andere Fehler ist `wb.system` (70). Die
     Dateien von Schritt 6 bleiben in jedem Fall; der nächste Aufruf schreibt die Einträge.
   - `wb.laufordner_besteht` (73) gilt nur, wenn beide Ordner, alle drei Dateien und jeder Eintrag dieses Schritts schon bestanden.
   - Grund (gemessen in der VM am 12.12.2026): Auf Elternordnern einer Projektwurzel außerhalb der Profile darf die Person die Liste
     nicht ändern; mit nur `(RA)` endete Schritt 6d von `lauf` mit 69 und `os=5`, mit `(RA,S)` lief er durch.

Danach folgt der Zug „Ordner lauf\<SID> halten“.

**Tests.** Am Mac die reinen Teile (Aufruf, Codes, Form der SID, Pfad, Stückliste, Bewertung) in `src/wb.rs` und `src/wb/`; der Aufruf
außerhalb von Windows in `tests/wb.rs`; die Attrappe des Rechners deckt jeden Code von `laufordner anlegen` mit Gegenprobe, die
Übersetzung der Fehler von `winsys` ist rein geprüft. Unter Windows (VM) in `tests/wb.rs`: `--version`, `pruefen`, der Ganzfall des
Laufordners für das eigene Konto (erhöht rc 0, danach `verwaltet_oeffnen` mit der eigenen SID, ein zweiter Aufruf rc 73; als
Standardnutzer rc 77), eine SID einer nicht vorhandenen Domäne (erhöht 69 `wb.konto_nicht_pruefbar`, nichts angelegt), ein fehlender
Paketordner (69 `wb.paketordner_fehlt`), als ignorierter Test nur im Klon der VM die Ebene als Junction auf einen Ordner der Person
(erhöht 69 `wb.paketordner_unsicher`, nichts im Ziel angelegt), `stelle einrichten`, falsche Aufrufe, ein Argument ohne Unicode, `lizenzen` ohne Stückliste,
`%ProgramData%`, `konto_person` (`SYSTEM` und die Gruppen sind keine Person, das eigene Konto ist eine, ein unbekanntes Konto ist
`wb.konto_unbekannt`) und `sid_person` (die eigene SID ist eine Person, `S-1-5-32-544` keine, eine nicht auflösbare SID ist
`wb.konto_nicht_pruefbar`). In `winsys` ist das Urteil über die Art rein geprüft; unter Windows prüft `sid_person_nur_fuer_nutzer` die
eigene SID, `SYSTEM`, `S-1-5-32-544` und eine nicht auflösbare SID (`Fehler::Os`). alt: „ein fehlender Paketordner (69 `(paketordner)`)“
und „`%ProgramData%` und `konto_person` (…)“ ohne `sid_person`. Älter: „`laufordner anlegen` endet bei `(erhoeht)`“ und „`konto_sid`
(`SYSTEM` ist keine Person, ein unbekanntes Konto ist `wb.konto_unbekannt`)“.

**Beantwortet in diesem Abschnitt** (Entscheid des Orchestrators, 01.12.2026).
- a) **Anlegen des Laufordners.** `wb laufordner anlegen <konto>` läuft nur mit erhöhtem Token (`winsys::erhoeht`; sonst 77). Er legt
  `%ProgramData%\agent-workbench\lauf\<SID>` mit `winsys::verwaltet_anlegen_mit_leser(pfad, Art::Ordner, SID der Person)` an; eine Datei
  darin legt derselbe Baustein mit `Art::Datei` an. Besitzer ist die Gruppe der Administratoren. Die Liste ist geschützt und genau
  `(A;OICI;FA;;;BA)(A;OICI;FA;;;SY)(A;;0x1200a9;;;<SID>)(A;OIIO;FR;;;<SID>)` für den Ordner und `(A;;FA;;;BA)(A;;FA;;;SY)(A;;FR;;;<SID>)`
  für eine Datei. Der Deskriptor wird beim Anlegen gegeben und nie danach gesetzt. Ein bestehender Eintrag wird nie überschrieben. Der
  Elternordner muss `eltern_oeffnen` bestehen und bleibt währenddessen offen; `wb` legt keinen Elternordner an. Die Liste wird am Griff
  zurückgelesen; weicht sie ab, wird der Eintrag über den Griff entfernt. Ohne erhöhtes Token weist das System den Besitzer ab; `wb`
  weicht nie auf einen anderen Besitzer aus. `wb` schließt den Griff vor seinem Ende. Die Person öffnet den Ordner und die Dateien mit
  `verwaltet_oeffnen(…, leser = eigene SID)`. alt: „Zwei Bausteine in `winsys`, Vorschlag: `erhoeht() -> Result<bool, Fehler>`
  (`TokenElevation` des eigenen Tokens) und `verwaltet_anlegen_mit_leser(pfad, leser) -> Result<File, Fehler>` (Besitzer
  `BUILTIN\Administrators`, geschützte Liste `(A;OICI;FA;;;BA)(A;OICI;FA;;;SY)`, für die Person `0x1200a9` am Ordner und
  `FILE_GENERIC_READ` vererbt an Dateien, Deskriptor schon beim Anlegen, zurückgelesen wie `eigen_anlegen_mit_leser`; der Elternordner
  `lauf\` geprüft wie `eltern_oeffnen`).“
- b) **Konto der Person.** Ein Name wird mit `winsys::konto_person` aufgelöst. Er nimmt nur ein Konto an, das `LookupAccountNameW` als
  `SidTypeUser` meldet. Eine Gruppe, ein Alias (etwa die Administratoren), eine Domäne, ein bekanntes Konto (etwa `SYSTEM`) und ein
  Computer enden mit `wb.keine_person` (65). Die Formregel (`S-1-5-21-…-rid≥1000` oder `S-1-12-1-` mit vier Teilen, Schritt 3) bleibt als zusätzliche Prüfung (fail closed); das
  eingebaute Konto `Administrator` ist damit keine Person. Entscheid des Orchestrators, 16.12.2026; alt: „Die Formregel
  `S-1-5-21-…-rid≥1000` bleibt als zusätzliche Prüfung (fail closed).“ Eine SID in Textform prüft seit Antwort f dasselbe Urteil über die Art
  (alt: „Eine SID in Textform wird nur in der Form geprüft.“). Älter: „`winsys::konto_sid`
  gibt die Art des Kontos (`SID_NAME_USE`) nicht zurück; die Form in Schritt 3 trennt eine Person nicht von einer Gruppe der Domäne mit
  `rid` ab 1000. Vorschlag: eine Form von `konto_sid`, die nur `SidTypeUser` annimmt, und für eine SID in Textform `LookupAccountSidW`.“
- e) **Paketordner.** `%ProgramData%\agent-workbench` und `%ProgramData%\agent-workbench\lauf` legt die MSI an (mit ihrer Liste, die
  `eltern_oeffnen` besteht); `wb` legt nur `lauf\<SID>` an. Fehlt einer der beiden, endet `wb laufordner anlegen` mit
  `wb.paketordner_fehlt` (69), Abhilfe: die MSI reparieren oder neu installieren. alt: „Wer `%ProgramData%\agent-workbench` und
  `%ProgramData%\agent-workbench\lauf` anlegt und mit welcher Liste (beide müssen `eltern_oeffnen` bestehen). Vorschlag: die MSI.“
- f) **SID in Textform.** Eine SID in Textform braucht dieselbe Prüfung der Art wie ein Name: `winsys::sid_person` (`LookupAccountSidW`)
  nimmt nur `SidTypeUser` an, jede andere Art ist `Fehler::Form` (`wb.keine_person`), ein Fehler der Abfrage ist `Fehler::Os`
  (`wb.konto_nicht_pruefbar`, 69). Scheitert die Abfrage, etwa weil die Domäne nicht erreichbar ist, legt `wb` nichts an. Grund: Eine
  Gruppe der Domäne hat dieselbe Form wie ein Nutzer; gäbe ein Administrator ihre SID ein, erhielten alle Mitglieder Leserechte am
  Laufordner. Die Formregel (Schritt 3, mit `rid` ab 1000 für `S-1-5-21-…`, ohne untere Grenze für `S-1-12-1-…`) bleibt zusätzlich und wird vor der
  Abfrage geprüft. Entscheid des Orchestrators, 16.12.2026; alt: „Die Formregel mit `rid` ab 1000 bleibt zusätzlich und wird vor der
  Abfrage geprüft.“ Älter: „Ob eine SID in Textform über
  `LookupAccountSidW` dieselbe Prüfung der Art braucht wie ein Name.“

**Offen in diesem Abschnitt.**
- c) Neu gefasst (Entscheid des Orchestrators, 03.12.2026: kein Sammelprogramm `wb`; die Außentests AT-4 und AT-13 rufen
  `werkbank-kern --version`): `wb --version` ist kein Prüfpunkt eines Außentests mehr und darf die Fassung des Crates nennen. Die Frage
  der Fassung des Pakets gilt jetzt für `werkbank-kern --version` und steht in OPEN 52. alt: „`wb --version` nennt die Fassung des
  Crates, nicht die des Pakets (AT-13 verlangt die des Pakets).“
- d) Das Sammeln für `wb pruefen` unter Windows steht im Abschnitt „Leser unter Windows“ (Nachtrag 16.12.2026) und in
  `werkbank-pruefen`, `src/wb/sammeln_win.rs`: drei Prüfungen (`einstellungen`, `vault`, `paketstand` bis auf die Version) haben
  einen Leser; für `halter`, `wfp` und die installierte Version fehlen Lesefunktionen im System (dort genannt), bis dahin sind sie
  `nicht_pruefbar`. Die Unterbefehle für Hooks und Brain aus AT-4 gehören nicht in `wb` (kein Sammelprogramm) und stehen in OPEN 51.
  alt: „Das Sammeln für `wb pruefen` unter Windows (`src/sys/windows.rs` nach dem Plan Teil B). Die Unterbefehle für Hooks und Brain
  aus AT-4 gehören nicht in `wb` (kein Sammelprogramm) und stehen in OPEN 51.“ älter: „und die Unterbefehle für Hooks und Brain aus AT-4.“

### Halter einrichten (Nachtrag 15.12.2026)

Herkunft: Entscheid des Orchestrators, 15.12.2026. Die Einrichtung schreibt `halter.json` unter Windows nur in der Startform
(Halter-Vertrag, Abschnitt 2.2a), und der Halter bedient damit niemanden. Dieser Befehl ist der dort genannte Befehl der Administratoren:

```
wb halter einrichten <konto>
```

`<konto>` ist ein Kontoname oder eine SID in Textform, wie bei `wb laufordner anlegen`. Eine weitere Angabe nimmt der Befehl nicht:
Ziele, Pfade und Rollen gibt niemand ein.

**Vorgabe.** Die Ziele kommen aus `<Installation>\vorlage\lauf\vorgabe.json`, der Vorlage, aus der auch die `vorgabe.json` der Person
entsteht (Zeile `daten` in `rust/paket/windows-x64/lieferumfang.txt`, ihr sha256 steht im Manifest). Halter und Lauf nennen so dieselben
Pfade; eine zweite Datei im Paket gibt es dafür nicht. Die Regel ist die von `postinst` (Abschnitt „halter.json“): je Netzziel mit
`schluessel: true` einer Route `art: cloud` ein Ziel mit dem Host als Namen, `tls` `true`, `kopf` `authorization`, `vorsatz` `Bearer `,
`schluessel` `anmeldung.<route>` (mit `eingeschraenktes_token: true` die Endung `.eingeschraenkt`) und nur die Methoden `GET` und `POST`.
Der Befehl trägt keinen Host und keinen Pfad selbst: Ein neuer Pfad in der Vorlage kommt ohne Änderung an ihm in `halter.json` an. Darum
schreibt er auch den Schalter `erststart_antwortform` nicht, dessen Hosts `postinst` selbst nennt; er ist eine Diagnose des Erststarts und
öffnet keinen Pfad (Halter-Vertrag, Abschnitt 2.3a). Anders als dort fällt kein Netzziel still weg: Ein Netzziel mit Schlüssel ohne
gültiges Ziel, ein doppelter Host, ein `eingeschraenktes_token`, das kein Wahrheitswert ist, und eine Vorlage ohne Ziel enden mit
`wb.vorlage_form`, denn die Vorlage gehört dem Paket. Die Rolle ist fest: `{"bruecke":"NT SERVICE\\wb-modellweg"}`.

**Schritte** in fester Reihenfolge; jeder endet bei einem Fehler mit seinem Code, und bis Schritt 7 ist dann nichts geändert:

1. Form des Arguments, sonst `wb.aufruf`.
2. Erhöhte Rechte (`winsys::erhoeht`), sonst `wb.nicht_erhoeht`, ohne ein Konto nachzuschlagen.
3. Die SID der Person, genau wie Schritt 3 von `wb laufordner anlegen` (nie aus der Umgebung; Form `S-1-5-21-…` mit `rid` ab 1000).
4. `%ProgramData%` und die Ebene `agent-workbench`, wie dort die Schritte 4 und 4b.
5. Der Ordner der Installation und die Vorlage mit ihrem Urteil, wie dort 6b und 6c; daraus die Ziele.
6. `halter\halter.json` lesen (`winsys::verwaltet_lesen_genau`). Besitzer und Liste müssen genau die der Einrichtung sein:
   `O:BAD:P(A;;FA;;;BA)(A;;FA;;;SY)(A;;FR;;;<halter>)(A;;FR;;;<modellweg>)`. Fehlt die Datei oder ihr Ordner, `wb.halterdatei_fehlt`;
   weicht Besitzer oder Liste ab (auch die ältere Liste mit nur einem Leser) oder ist sie umgelenkt, `wb.halterdatei_unsicher`. Der
   Leser des Halters (`halter::konfig::lesen_als`, Plattform Windows) muss sie annehmen, sonst `wb.halterdatei_form`.
7. Zusammenführen und ersetzen. Jedes Konto bleibt mit seinem Pseudonym, ebenso `server` und `kids`; die neue Person bekommt
   `{"person":null}`. `rollen` und `ziele` sind danach genau die der Vorgabe. Wichen sie in einer Datei mit Konten ab, steht eine Zeile
   `wb.halter_vorgabe_ersetzt` vor der Schlusszeile. Ein 63. Konto endet mit `wb.halter_voll`. Die neuen Bytes (RFC 8785 mit LF) prüft
   derselbe Leser vor dem Schreiben. `winsys::verwaltet_ersetzen` legt sie mit derselben Liste als `halter.json.neu` daneben an, liest
   die Liste zurück, schreibt bis auf den Datenträger, vergleicht die alte Datei noch einmal und benennt dann über sie um: Ein Leser sieht
   die alte oder die neue Datei, nie einen Teil. Hat sich die Datei inzwischen geändert oder hält sie ein anderer Aufruf,
   `wb.halterdatei_belegt`. Sagt die Datei schon dasselbe, wird sie nicht geschrieben und bleibt byte-gleich.
8. Die Dienste: `wb-modellweg` anhalten, `wb-halter` anhalten, `wb-halter` starten, `wb-modellweg` starten (er hängt an `wb-halter` und
   braucht beim Start dessen Pipe). Nach jedem Schritt wartet der Befehl auf `SERVICE_STOPPED` oder `SERVICE_RUNNING`, je Schritt 120
   Blicke im Abstand von 250 ms (etwa 30 Sekunden). Steht ein Dienst nach seinem Start wieder, wartet der Befehl nicht weiter. Ein
   Fehler oder der Ablauf der Frist endet mit `wb.dienst_halter` oder `wb.dienst_modellweg`; `halter.json` bleibt geschrieben, und die
   folgenden Dienstschritte entfallen. Die Dienste starten auch dann neu, wenn die Datei gleich blieb: Derselbe Befehl noch einmal heilt
   einen gescheiterten Neustart. Offene Anfragen an den Halter enden beim Anhalten (Halter-Vertrag, „Dienstlauf“).

| Code | rc | Satz (fest, ASCII) |
|---|---|---|
| `wb.halter_eingerichtet` | 0 | `Die Person ist im Halter eingetragen; beide Dienste laufen.` (stdout) |
| `wb.halter_bestand` | 0 | `Die Person war im Halter schon eingetragen; beide Dienste laufen.` (stdout) |
| `wb.halter_vorgabe_ersetzt` | 0 | `Ziele oder Rollen wichen von der Vorgabe des Pakets ab und sind ersetzt.` (stdout, vor einer der beiden Zeilen) |
| `wb.halterdatei_fehlt` | 69 | `Die Datei halter.json fehlt; MSI reparieren. Nichts ist geschrieben.` |
| `wb.halterdatei_unsicher` | 69 | `Besitzer oder Liste von halter.json oder ihrem Ordner weichen ab; MSI reparieren. Nichts ist geschrieben.` |
| `wb.halterdatei_form` | 69 | `Die bestehende halter.json hat eine falsche Form. Nichts ist geschrieben.` |
| `wb.halterdatei_belegt` | 69 | `Die halter.json wird gerade geaendert; den Befehl wiederholen. Nichts ist geschrieben.` |
| `wb.halter_voll` | 69 | `Im Halter stehen schon 62 Konten, mehr nimmt er nicht. Nichts ist geschrieben.` |
| `wb.dienst_halter` | 69 | `Die halter.json steht, aber wb-halter haelt nicht an oder laeuft nicht wieder; den Befehl wiederholen.` |
| `wb.dienst_modellweg` | 69 | `Die halter.json steht, aber wb-modellweg haelt nicht an oder laeuft nicht wieder; den Befehl wiederholen.` |

Alle anderen Enden sind die der Codetabelle im Abschnitt „Das Programm wb unter Windows“, mit demselben Satz.

**Bau.** `rust/crates/werkbank-pruefen/src/wb/halter.rs`; in `winsys` `verwaltet_lesen_genau`, `verwaltet_ersetzen`, `dienst_zustand`,
`dienst_anhalten` und `dienst_starten`. Den Leser des Halters trägt nur das Windows-Programm `wb`; die Ubuntu-Programme des Crates binden
das Crate `halter` nicht ein.

**Tests.** Mit der Attrappe der Systemschicht in `src/wb/halter.rs`: erste Person mit Reihenfolge der Dienste, die Ziele gleich der
echten Vorlage (auch mit einem Pfad mehr), eingeschränktes Token ohne Rückfall, falsche Vorlagen, zweite Person (Pseudonym und `server` bleiben), dieselbe Person
zweimal (byte-gleich), abweichende Ziele und Rollen, das 62. und 63. Konto, falsche Form, fremde Liste, jeder Schritt vor der Datei mit
seinem Code, jeder Dienstschritt mit Fehler, Hängen und sofortigem Ende, Zustände eines Dienstes, Codes und Zeilen. In `winsys`:
`datei_mit_zwei_lesern_genau` und `nur_eins_und_vier_sind_fest` auf jedem System, `halter_datei_lesen_und_ersetzen` und
`dienst_zustand_nennt_laufend_und_fehlend` nur unter Windows. Der Befehl selbst und die zwei Windows-Tests sind in der VM nicht gemessen.

**Offen in diesem Abschnitt.**
- a) Ein Konto aus Entra ID (`S-1-12-1-…`) nimmt der Halter, aber weder Schritt 3 noch der Dienstteil des Modellwegs. Steht eines schon in
  der Datei, bleibt es stehen, und `wb-modellweg` läuft nicht an (hergeleitet): `wb.dienst_modellweg`.
- b) Einen Befehl, der eine Person wieder austrägt, gibt es nicht.
- c) Ein Update der Vorgabe im Paket ändert `halter.json` nicht. Ein Administrator wiederholt den Befehl für eine eingetragene Person.

### Ausschlussliste und LocalDumps des Windows-Pakets (Nachtrag 01.12.2026)

Herkunft: Entscheide des Orchestrators, 01.12.2026 (Paketschritt des Halters, Teil A: Punkte 1 und 4). Dieser Nachtrag gilt vor dem
MSI-Bau; was erst mit der MSI prüfbar ist, steht am Ende als Teil B.

**Ausschlussliste.** Die Ausschlussliste des Windows-Pakets liegt unter `rust/paket/windows-x64/ausschluss.txt`, in der Form des Abschnitts
„Positivliste und Ausschlussliste“ (alt: „noch nicht angelegt“, OPEN 35 d). Sie hat diese Pflichtmuster (`AUSSCHLUSS_PFLICHT` in
`rust/paket/bau.py`): `*.pdb`, `*.py`, `*.pyc`, `*.sh`, `*.js`, `*.mjs`, `*.cjs`, `*.ps1`, `*.bat`, `*.cmd`, `*.rs`, `*.rlib`, `*.toml`,
`tests/`, `wix/`, `bin/wix.exe` und die Attrappe `bin/wb-attrappe.exe`. Dazu stehen die Stellvertreter der Testbauten, die Proben der Tests,
das Gerüst-Crate und die Zwischendateien von Linker und WiX darin. Die Endungen `.md`, `.txt` und `.lib` der Lizenztexte von Bun stehen
nicht darin. Eine Ausnahme `!<ordner>/` gilt nur für den Ordner einer Zeile `fremd-ordner:` (Abschnitt „Quellenform `fremd-ordner:`“);
heute hat die Liste keine, weil die Zeile für pi noch fehlt (OPEN 36). Eine Ausnahme `!<pfad>` gilt nur für das Ziel einer Zeile `eigen:`;
heute hat die Liste je eine für die Hüllen von pi und opencode (Abschnitt „Quellenform `eigen:`“, Nachtrag 04.12.2026).

**Liste `LocalDumps`.** Unter `HKLM\SOFTWARE\Microsoft\Windows\Windows Error Reporting\LocalDumps\<Dateiname>` setzt die MSI für jedes
Programm mit Startprüfung den Wert `DumpCount` (`REG_DWORD`) 0. Jedes dieser Programme liest beim Start den Schlüssel unter dem Dateinamen
des eigenen Programms und endet ohne ihn mit Exit 5. Die Liste steht unter `rust/paket/windows-x64/localdumps.txt`: eine Zeile
`<schluessel> <ziel>` je Programm, Kommentare mit `#`. **Der Schlüssel heißt genau wie die gelieferte Datei** aus der Positivliste; die MSI
benennt nichts um (Entscheid des Orchestrators, 01.12.2026, Punkt 1; schließt den Vorschlag in Halter-Vertrag OPEN 37). Heute acht Zeilen für Programme des Pakets und eine für ein fremdes Programm (unten; alt: „sieben Zeilen“, ohne
`werkbank-stelle.exe`). Sechs Programme haben eine Startprüfung (alt: „Fünf“), `wb-plattform.exe` und `wb-helfer.exe` haben keine (alt: „sechs Zeilen“, ohne `wb-helfer.exe`):

| Schlüssel | Ziel | Herkunft der Zeile und der Startprüfung |
|---|---|---|
| `werkbank-anmelden.exe` | `bin/werkbank-anmelden.exe` | Startprüfung; Vertrag `anmelden`, OPEN 12 a (Entscheid des Orchestrators, 01.12.2026) |
| `wb-halter.exe` | `lib/wb-halter.exe` | Startprüfung; Halter-Vertrag, Abschnitt 2.2a, OPEN 37 |
| `modellweg.exe` | `bin/modellweg.exe` | Startprüfung; Vertrag `modellweg`, 17a.2 und OPEN 44 a |
| `wb-dienst.exe` | `bin/wb-dienst.exe` | Startprüfung; Vertrag `windows-einschluss`, „Kernabbild unter Windows“ (E5); Vertrag `dienst`, Abschnitt 16 Punkt 10; in der Liste bestätigt (Entscheid des Orchestrators, 01.12.2026, Teil A2 Punkt 2) |
| `wb-bruecke.exe` | `bin/wb-bruecke.exe` | Startprüfung; Vertrag `windows-einschluss`, „Kernabbild unter Windows“ (E5); Vertrag `bruecke`, Punkt 15; in der Liste bestätigt (Entscheid des Orchestrators, 01.12.2026, Teil A2 Punkt 2) |
| `werkbank-stelle.exe` | `lib/werkbank-stelle.exe` | Startprüfung; Vertrag `stelle`, Abschnitt 16.2 „Speicherabbild“ (Zusage W15 des Vertrags `windows-einschluss`) |
| `wb-plattform.exe` | `bin/wb-plattform.exe` | **keine** Startprüfung; die Zeile setzt nur `DumpCount` 0 (Entscheid des Orchestrators, 01.12.2026, Teil A2 Punkt 1) |
| `wb-helfer.exe` | `lib/wb-helfer.exe` | **keine** Startprüfung; die Zeile setzt `DumpCount` 0 wie bei `wb-halter.exe`, weil der Helfer unter LocalSystem läuft (Entscheid des Orchestrators, 04.12.2026). Das Programm liest den Schlüssel heute nicht; eine Startprüfung und der Eintrag `bin:plattform-helfer:wb-helfer` in `LOCALDUMPS_PFLICHT` kommen erst mit einem Entscheid dazu |

Der erste Entscheid nannte als Programme mit Geheimnis `werkbank-anmelden.exe`, den Halter und `modellweg`. `wb-dienst.exe` und
`wb-bruecke.exe` lesen den Schlüssel nach dem Vertrag `windows-einschluss` ebenso beim Start (gebaut); ohne ihre Zeilen endete ihr Start
mit Exit 5. Der Entscheid des Orchestrators vom 01.12.2026 (Teil A2, Punkt 2) bestätigt beide mit Startprüfung in der Liste. alt: „Sie
stehen deshalb in der Liste (OPEN 39 b).“

**`wb-plattform.exe` ohne Startprüfung.** Herkunft: Entscheid des Orchestrators, 01.12.2026 (Teil A2, Punkt 1). Die MSI setzt auch für den
Dienst `wb-plattform` `DumpCount` 0, damit ein Absturz kein Abbild seines Speichers hinterlässt. Der Dienst hält heute kein Geheimnis;
darum liest er den Schlüssel nicht und steht nicht in `LOCALDUMPS_PFLICHT`. Fehlt seine Zeile, bleibt der Prüfer grün. Kommt in den
Stufen 14 bis 17 ein Geheimnis in den Dienst, kommen die Startprüfung und der Eintrag `bin:plattform:wb-plattform` in `LOCALDUMPS_PFLICHT`
mit. Fall und Gegenprobe: `rust/paket/test_bau.py`, `Lieferliste.test_the_platform_service_has_a_key_without_a_start_check` (ohne die Zeile
grün, mit falschem Schlüssel `localdumps_name`) und `LieferlisteEcht.test_the_keys_name_the_five_programs_with_a_start_check_and_the_platform_service`.

**Fremde Programme mit Geheimnis.** Herkunft: Entscheid des Orchestrators, 01.12.2026, gemessen in der VM (copilot 1.0.117 über npm, ohne
Login; Vertrag `anmelden`, OPEN 12 a): `copilot.cmd` startet `node.exe`, `node.exe` startet `copilot.exe` aus dem npm-Paket
`@github/copilot-win32-x64`. Das Token hält `copilot.exe`, ein eigenes Programm von copilot. Die Liste führt es mit der Zeile
`copilot.exe extern`: Die MSI setzt `DumpCount` 0, und es gibt keine Startprüfung, weil es kein Programm der Werkbank ist. Eine Zeile
`<schluessel> extern` hat kein Ziel im Paket; ihr Schlüssel darf nicht der Dateiname einer gelieferten Datei sein. `node.exe` bekommt nie
einen Schlüssel, weil ein Schlüssel unter `LocalDumps` für jedes gleichnamige Programm der Maschine gilt. Die Pflichtliste der fremden
Programme steht als `LOCALDUMPS_EXTERN_PFLICHT` in `bau.py` (heute `copilot.exe`), die gesperrten Namen als `LOCALDUMPS_VERBOTEN`
(heute `node.exe`). alt: „Das Programm des Logins von copilot, das unter Windows das Token hält, kommt erst nach der Messung in der VM
dazu (Vertrag `anmelden`, OPEN 12 a); es ist keine Datei dieses Pakets (OPEN 39 a).“

**Der Prüfer.** `python3 -I rust/paket/bau.py lieferliste --rust rust [--plattform windows-x64]` liest Positivliste, Ausschlussliste und
Liste `LocalDumps` (nur Standardbibliothek und `referenz.py`). Er schreibt bei einem Befund die Zeile `paket.<code>: <grund>` und bis zu 40
eingerückte Zeilen auf stderr und endet mit 65, sonst mit 0. Er hängt im Tor `./gates.sh paket`, sobald
`rust/paket/windows-x64/lieferumfang.txt` besteht; eine fehlende Liste ist rot (fail closed).

| Code | Verletzung |
|---|---|
| `liste_fehlt` | Positivliste oder `referenz.py` fehlt |
| `attrappe_im_lieferumfang` | eine Quelle `bin:<crate>:<programm>` nennt `einschluss-attrappe` als Crate oder als Programm (Abschnitt „Keine Attrappe im Lieferbau“) |
| `ausschluss_fehlt` | `ausschluss.txt` fehlt |
| `ausschluss_form` | eine Zeile der Ausschlussliste verletzt die Form (auch eine Ausnahme `!`) |
| `ausnahme_ohne_ordner` | eine Ausnahme `!<ordner>/` nennt keinen Ordner einer Zeile `fremd-ordner:` |
| `ausnahme_ohne_eigen` | eine Ausnahme `!<pfad>` nennt kein Ziel einer Zeile `eigen:` (Abschnitt „Quellenform `eigen:`“) |
| `eigen_form` | eine Zeile `eigen:` hat nicht die Form `daten <ziel> eigen:<pfad>:<sha256>`, oder der Pfad hat ein Segment `.` oder `..` |
| `eigen_ziel` | das Ziel einer Zeile `eigen:` ist keines der gelisteten Ziele (`EIGEN_ZIELE` in `bau.py`, Vertrag gate, E2) |
| `eigen_fehlt` | die Datei einer Zeile `eigen:` fehlt im Arbeitsbaum |
| `eigen_sha` | die sha256 der Datei weicht von der Zeile ab |
| `ausschluss_pflicht` | ein Pflichtmuster fehlt |
| `ausschluss_getroffen` | ein Ziel der Positivliste trifft ein Muster, oder eine Quelle `bin:` gehört zu einem Crate unter `crate:` |
| `localdumps_fehlt` | `localdumps.txt` fehlt |
| `localdumps_form` | eine Zeile ist nicht `<schluessel>.exe <ziel>` (Kleinschrift, ein Leerzeichen, Trenner `/`) |
| `localdumps_name` | der Schlüssel ist nicht genau der Dateiname des Ziels |
| `localdumps_ohne_ziel` | das Ziel ist keine Zeile der Art `programm` oder `dienst` in der Positivliste |
| `localdumps_mehrdeutig` | zwei gelieferte Dateien tragen den Dateinamen eines Schlüssels (der Schlüssel träfe beide) |
| `localdumps_doppelt` | ein Schlüssel steht zweimal (ohne Rücksicht auf die Schreibung) |
| `localdumps_pflicht` | ein Programm mit Startprüfung (`LOCALDUMPS_PFLICHT` in `bau.py`, Quelle `bin:<crate>:<programm>`) steht in der Positivliste ohne Zeile in `localdumps.txt`, oder ein fremdes Programm aus `LOCALDUMPS_EXTERN_PFLICHT` hat keine Zeile `<schluessel> extern` |
| `localdumps_extern` | eine Zeile `<schluessel> extern` trägt den Dateinamen einer gelieferten Datei |
| `localdumps_verboten` | eine Zeile nennt einen gesperrten Namen (`node.exe`) |

Ein Programm mit Startprüfung, das nicht in der Positivliste steht, braucht keine Zeile. Fälle und Gegenproben: `rust/paket/test_bau.py`,
Klassen `Lieferliste` (synthetischer Baum; jeder rote Fall kehrt zum grünen Anfang zurück), `LieferlisteEcht` (die echten Listen sind grün)
und `PaketTor` (das Tor ist rot ohne Ausschlussliste und mit falschem Schlüssel, danach wieder grün).

**Teil B (MSI-Bau).** Das Tor des MSI-Baus vergleicht die Tabelle `Registry` der MSI mit `localdumps.txt`: je Zeile genau ein Schlüssel
unter `HKLM`, Name gleich dem Dateinamen der Datei der Tabelle `File`, Wert `DumpCount` `REG_DWORD` 0; kein anderer Schlüssel unter
`LocalDumps`. Die Deinstallation entfernt diese Schlüssel. Messung in der VM: Außentest AT-14.

### Kreuzbau für msvc und C-Laufzeit (Nachtrag 01.12.2026)

Herkunft: Entscheid des Orchestrators, 30.11.2026 (Auslieferung und Abnahme unter Windows mit `x86_64-pc-windows-msvc`, Kreuzbau auf dem
Linux-Bauhost mit `cargo-xwin`, Lizenz der Visual-Studio-Build-Tools und des SDK angenommen), in diesen Vertrag übernommen mit dem
Entscheid des Orchestrators, 01.12.2026. Inhaltliche Grundlage ist ein Textvorschlag zum Bauhost vom 01.12.2026; die Werte unten
stammen aus dessen Messungen und sind in diesem Zug nicht nachgemessen.

**Bauhost.** Die Programme baut der Linux-Bauhost als Kreuzbau. Die Werkzeuge liegen in einem Werkzeugordner des Bauhosts
außerhalb des Repositorys. Ein Einrichtungsschritt legt ihn wiederholbar an und prüft vor jedem Bau jede sha256 und den Baum der C-Laufzeit
und des SDK. Der Bau läuft mit `XWIN_ARCH=x86_64`, `XWIN_VARIANT=desktop` und einem festen `XWIN_CACHE_DIR` im Werkzeugordner; damit lädt
`cargo-xwin` nichts nach. Ein Versuch, doch zu laden, scheitert an einem Proxy auf eine geschlossene lokale Adresse und macht den Bau rot.

| Werkzeug | Zweck | Fassung und Herkunft |
|---|---|---|
| `cargo` mit Ziel `x86_64-pc-windows-msvc` | baut die Programme | Toolchain aus `rust/rust-toolchain.toml` (1.99.0), Ziel per `rustup target add --toolchain 1.99.0-x86_64-unknown-linux-gnu x86_64-pc-windows-msvc` |
| `cargo-xwin` 0.24.2 | setzt Compiler, Linker und Bibliothekspfade für das Ziel | GitHub-Release `cargo-xwin-v0.24.2.x86_64-unknown-linux-musl.tar.gz`, sha256 `b17075336a26dbbb11e6ad02c91b198da175f2fab7e252ca60cce532ab61337d`; Programm sha256 `40f38f23a0668903b962d37af5fd103a1a6abcc1afce42df5e12ef1afe1ea3ad` |
| `xwin` 0.10.0 | lädt und entpackt C-Laufzeit und SDK aus dem Visual-Studio-Manifest | GitHub-Release `xwin-0.10.0-x86_64-unknown-linux-musl.tar.gz`, sha256 `d870eb4b2f390878af6da1ccd3cf321d22fcb72720984853b4be732ae597fc88`; Programm sha256 `0cb5d482ccf9364d0e8f3349c96ec9d781a15cfd8b0c100f364c796599190415` |
| MSVC-CRT 14.44.17.14 und Windows SDK 10.0.26100 | Kopfdateien und Importbibliotheken | Kanal-Manifest Visual Studio 17.14.45 (Build 17.14.37906.3), sha256 `44a3e7dc44486c945abdc1fae97e7e22de4d05e80f03b00e9302ba4b72c3e0e3`; Paketmanifest sha256 `d1d8109899558618035724949673f69f8c1b5704f542a2e76f31d87e425d5710`; jede Nutzlast prüft `xwin` gegen das Manifest; Baum sha256 `fa4571f9c181c022c7253389c0b3f66688ce026a430c7b003662dd50fcebeb17` |
| `lld-link` | Linker | `rust-lld` der Komponente rustc 1.99.0 (sha256 `4739514e3484915747c34b35007cd990235cc6b490b2d0525a61ac402ca16af9`); `cargo-xwin` legt den Namen `lld-link` als Verweis darauf an. Kein LLVM-Paket der Distribution, kein `llvm-tools` |
| `clang-cl`, `llvm-lib`, `llvm-ar` | C-Code von Bibliotheken (heute nur `libsqlite3-sys` über `rangkern`) | clang/LLVM der Distribution des Bauhosts (gemessen vom Vorschlag: clang 22.1.8); der Bau schreibt die Fassung in den Baustand |

**Fassung je Paketbau.** Jeder Paketbau trägt die Werkzeuge mit Fassung und sha256 in die Bauwerkzeugliste
der Plattform `windows-x64` ein (Abschnitt „Bauwerkzeuge“), darunter die Fassung der C-Laufzeit (`msvc-crt`) und des SDK
(`windows-sdk`). Pflichtzeilen für `windows-x64` sind seit diesem Nachtrag `wix`, `cargo-xwin`, `xwin`, `msvc-crt`, `windows-sdk` und `clang`
(`BAUWERKZEUG_PFLICHT` in `referenz.py`; Fälle `bauwerkzeuge-fehlt-cargo-xwin`, `-xwin`, `-msvc-crt`, `-windows-sdk`, `-clang`,
`bauwerkzeuge-fehlt-msvc-nur-wix`; Gegenprobe `bauwerkzeuge-gueltig-windows`). Die Datei selbst schreibt der Bau; sie liegt noch nicht vor.

**C-Laufzeit dynamisch mit Merge Module (Option B).** Herkunft: Entscheid des Orchestrators, 01.12.2026 (Option B). Alle Programme des
Windows-Pakets binden die C-Laufzeit dynamisch; das ist die Vorgabe des Ziels msvc. `rust/.cargo/config.toml` setzt für das Ziel nur
`-C link-arg=/DEPENDENTLOADFLAG:0x800` (LOAD_LIBRARY_SEARCH_SYSTEM32, Punkt 3; Entscheid des Orchestrators, 02.12.2026; alt: „setzt für
das Ziel keine Flags“). Jedes Programm importiert `VCRUNTIME140.dll`. Die MSI bringt die Laufzeit als Merge Module `Microsoft_VC143_CRT_x64.msm` mit,
unverändert (Abschnitt „Herkunft des Merge Modules“ unten). Gründe:

1. Nur diese Form ist ausdrücklich gedeckt. Die Community-Lizenz von Visual Studio 2022 erlaubt im Abschnitt „VERTREIBBARER CODE“, die
   Objektcodeform des Codes der Verteilerliste zu kopieren und zu vertreiben. Die Verteilerliste nennt unter „Visual C++ Runtime Files“
   `…\MergeModules\Microsoft_VC143_CRT_[arch].msm` („unmodified, as a part of the installation package of your program“), aber keine
   statische Bibliothek (`libcmt.lib`, `libvcruntime.lib`).
2. Die Build Tools nutzt das Projekt nach der Community-Lizenz. Sie erlaubt einer beliebigen Zahl von Nutzern, Anwendungen unter
   Open-Source-Lizenzen mit Zulassung der OSI zu entwickeln und zu testen (Zeile 8 des Textes), auch in Unternehmen (Zeile 14,
   Ausnahme „Open Source“); das Produkt steht unter Apache-2.0 (hergeleitet, kein Rechtsgutachten).
3. Die Programme liegen unter `%ProgramFiles%\agent-workbench\`, wo nur Administratoren schreiben. Jedes Programm trägt im Load Config
   `DependentLoadFlags` = `0x800`; der Lader sucht seine statischen Importe darum nur im Systemordner, in den das Merge Module die DLLs
   legt, nicht im Ordner des Programms und nicht im `PATH`. Gemessen in der Windows-VM (02.12.2026): Ohne Laufzeit im
   Systemordner lud ein Programm ohne den Schalter `VCRUNTIME140.dll` aus dem Ordner einer Python-Installation im `PATH`; mit dem
   Schalter startet es nicht (`0xC0000135`), der Dienst ebenso nicht. Mit der Laufzeit des Merge Modules starten beide Fassungen und
   laden aus dem Systemordner; ein dauerhafter Unterschied der Laufzeit war nicht messbar. Mit `cargo-xwin` 0.24.2 wirken eine gesetzte
   Umgebungsvariable `RUSTFLAGS` oder `CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS` zusätzlich zur Zeile, das Feld bleibt `0x800`
   (gemessen auf peer, 02.12.2026). Ein Bau mit `cargo` allein nimmt bei gesetztem `RUSTFLAGS` die Zeile nicht (hergeleitet aus der
   Dokumentation von Cargo). Das Feld zeigt `llvm-readobj --coff-load-config`, nicht `llvm-objdump -p`. `LoadLibrary` zur Laufzeit regelt der Schalter nicht. alt: „Der Lader von Windows sucht `vcruntime140.dll` zuerst
   im Ordner des Programms, dann im Systemordner, in den das Merge Module die DLLs legt. Eine fremde DLL im Programmordner kann darum nur
   ein Administrator ablegen (hergeleitet aus der Suchreihenfolge des Laders).“

alt: „**C-Laufzeit statisch.** Alle Programme des Windows-Pakets binden die C-Laufzeit statisch: `RUSTFLAGS="-C target-feature=+crt-static"`
für das Ziel msvc. […] Das Paket liefert kein Redistributable mit. Der Linker meldet beim statischen Bau LNK4099 (fehlende PDB von
`libcmt.lib`); die Warnung ist harmlos, die Wahl zwischen `-C link-arg=/IGNORE:4099` und `xwin --include-debug-symbols` ist offen
(OPEN 39 d).“ Mit der dynamischen Laufzeit entfallen `+crt-static` und `/IGNORE:4099` in `rust/.cargo/config.toml`; der dynamische Bau
meldet kein LNK4099 (gemessen vom Vorschlag: Bau und clippy für msvc ohne `+crt-static` mit Rückgabe 0, ohne Warnung).

**Gemessene Importe.** Gemessen vom Vorschlag mit `llvm-objdump -p` am dynamischen Bau der zehn Programme: `VCRUNTIME140.dll`, die
API-Sätze der universellen C-Laufzeit `api-ms-win-crt-*` (heap, locale, math, runtime, stdio, string, time, utility) und DLLs von Windows
(KERNEL32, kernelbase, ntdll, advapi32, userenv, ws2_32, bcrypt, bcryptprimitives, crypt32, secur32, combase, shell32, IPHLPAPI,
api-ms-win-core-synch). Die universelle C-Laufzeit (`ucrtbase.dll`) gehört seit Windows 10 zu Windows; das Merge Module enthält sie nicht.
Dazu kommt `fwpuclnt.dll`, der Teil der Windows-Filterplattform im Nutzermodus. `wb-plattform.exe` importiert sie für die Listen der
Filter-Engine. Gemessen im MSI-Bau der VM am 04.12.2026: `paket.crt_fremd_dll` nur für `wb-plattform.exe` mit `fwpuclnt.dll`, kein
weiterer Befund. Dazu kommt `firewallapi.dll` (System32), die Liste der Loopback-Ausnahmen der App-Container
(`NetworkIsolationGetAppContainerConfig`, `NetworkIsolationSetAppContainerConfig`). `rust/crates/plattform` und
`rust/crates/plattform-helfer` binden sie, also `wb-plattform.exe` und `wb-helfer.exe`. Gemessen im MSI-Bau der VM am 05.12.2026:
`paket.crt_fremd_dll` nur für `wb-plattform.exe` mit `firewallapi.dll`, kein weiterer Befund (Nachtrag 05.12.2026). Dazu kommt
`user32.dll` (KnownDLL). `modellweg.exe` für `x86_64-pc-windows-gnu` importiert sie über OpenSSL aus der Quelle. Gemessen auf dem
Linux-Bauhost am 05.12.2026 mit `llvm-objdump -p` am gnu-Bau von `modellweg` (OpenSSL 3.6.3 aus `openssl-src` 300.6.1+3.6.3): die einzige DLL außerhalb dieser Liste (Entscheid des Orchestrators, 05.12.2026).

**Prüfung der Regel.** `python3 -I rust/paket/bau.py crt <programm> …` liest die Importtabelle, die Tabelle der verzögerten Importe
und das Load Config Directory jeder PE32+-Datei. Grün ist ein Programm mit dem Ziel msvc (Absatz „Ziel je Programm“), das `VCRUNTIME140.dll` importiert und sonst nur DLLs aus zwei festen Listen und API-Sätze:

- die DLLs des Merge Modules (`CRT_MSM_DLL` in `bau.py`, gemessen aus dessen CAB): `concrt140.dll`, `msvcp140.dll`, `msvcp140_1.dll`,
  `msvcp140_2.dll`, `msvcp140_atomic_wait.dll`, `msvcp140_codecvt_ids.dll`, `vccorlib140.dll`, `vcruntime140.dll`, `vcruntime140_1.dll`,
  `vcruntime140_threads.dll`;
- die DLLs von Windows (`SYSTEM_DLL` in `bau.py`, die gemessenen Importe oben und `ucrtbase.dll`) und die API-Sätze `api-ms-win-*` und
  `ext-ms-win-*`.

Fehlt `VCRUNTIME140.dll`, endet er mit 65 und `paket.crt_ohne_vcruntime` (die Laufzeit ist dann statisch gebunden). Importiert ein Programm
eine andere DLL, etwa eine ältere Laufzeit (`msvcr120.dll`), eine Debug-Laufzeit (`vcruntime140d.dll`, `ucrtbased.dll`) oder eine
Bibliothek, die das Paket nicht liefert, endet er mit 65 und `paket.crt_fremd_dll`. Eine Datei, die keine lesbare PE32+-Datei ist, ergibt
`paket.crt_pe_form`. Eine neue DLL von Windows kommt mit ihrer Messung in `SYSTEM_DLL`, nicht über ein Muster. Der MSI-Bau (`bau.py msi`,
Schritt 7) ruft dieselbe Prüfung vor WiX über jedes eigene Programm des gestuften Baums auf (Abschnitt „MSI-Bau mit WiX 5.0.2“; Entscheid
des Orchestrators, 02.12.2026); ein roter Befund beendet den Bau mit 65 und seinem Code, bevor WiX läuft. alt: „Er läuft im Schritt 2 des
Befehls.“ Fälle und Gegenproben: `rust/paket/test_bau.py`, Klasse `CrtMergeModule` (synthetische PE32+-Dateien). Messung am echten Bau:
Außentest AT-15. alt: „Importiert ein Programm eine DLL der C-Laufzeit (`vcruntime*`, `msvcp*`, `msvcr<zahl>`, `ucrtbase*`, `concrt*`,
`vccorlib*`, `api-ms-win-crt-*`), endet er mit 65 und `paket.crt_dynamisch`; […] Klasse `CrtStatisch`.“

**Prüfung der Ladeflagge.** Herkunft: Entscheid des Orchestrators, 02.12.2026 (Punkt 3 der Ladeflagge). Derselbe Befehl liest das Load
Config Directory (Data Directory 10) jeder PE32+-Datei und verlangt `DependentLoadFlags` = `0x800`. Das Feld liegt in der Struktur
`IMAGE_LOAD_CONFIG_DIRECTORY64` mit dem Versatz 78 und ist 2 Bytes lang (PE-Dokumentation von Microsoft, „Load Configuration Layout“:
`ProcessHeapFlags` bei 72, `CSDVersion` bei 76, `DependentLoadFlags` bei 78, `EditList` bei 80). Die Struktur enthält das Feld nur, wenn
ihr eigenes Feld `Size` (Versatz 0) mindestens 80 beträgt; der Lader liest kein Feld jenseits von `Size`. `LADEFLAG_PFLICHT`,
`LADEFLAG_VERSATZ` und `LADEFLAG_MINDEST` in `bau.py` halten diese Werte. Rot mit 65, je Programm eine eigene Zeile und sonst kein Fall
(fail closed): `paket.crt_ladeflag_fehlt`, wenn das Verzeichnis fehlt oder seine RVA oder Größe 0 ist; `paket.crt_ladeflag_kurz`, wenn
`Size` unter 80 liegt oder die Struktur in der Datei vor dem Versatz 80 endet (Ende des Abschnitts oder der Datei);
`paket.crt_ladeflag_falsch`, wenn der Wert nicht `0x800` ist, auch wenn `0x800` mit weiteren Bits gesetzt ist. Eine Load-Config-RVA
außerhalb der Abschnitte ergibt `paket.crt_pe_form`. Die Prüfung erkennt einen Bau, der die Zeile in `rust/.cargo/config.toml` verloren
hat, etwa einen Bau mit `cargo` allein bei gesetztem `RUSTFLAGS`. Fälle und Gegenproben: Klasse `CrtMergeModule` (`0x800`, `0`, andere
Werte, ohne Load Config, `Size` 0x40 und 79, abgeschnittene Struktur). Abgleich am echten Bau, gemessen am 02.12.2026: Für alle 28
Programme eines msvc-Baus mit dieser Zeile liefert der Leser `0x800`, gleich `llvm-readobj --coff-load-config` (LLVM 23.1.4); `Size`
und die Größe im Data Directory 10 sind dort je `0x140`. alt: „`python3 -I rust/paket/bau.py crt <programm> …` liest die Importtabelle
und die Tabelle der verzögerten Importe jeder PE32+-Datei.“

**Regeln für die gnu-Datei und Kennzeichen des PE-Kopfs (Nachtrag 05.12.2026).** Herkunft: Entscheid des Orchestrators, 05.12.2026,
Auflage 2 zum Ziel je Programm. `bau.py crt` prüft jede Datei nach den Regeln ihres Ziels, fail closed. Das Ziel kommt aus `PROGRAMM_ZIELE`
(Absatz „Ziel je Programm“) über das Programm der Datei: Auf der Befehlszeile ist das Programm der Dateiname ohne `.exe` (so schreibt
`cargo` es; die Endung ohne Rücksicht auf Groß- und Kleinschreibung, der Name wortgleich). Im MSI-Bau (Schritt 7) ist es das Programm der
Quelle `bin:<crate>:<programm>` der Positivliste, auch wo der Dateiname abweicht (`lib/wb-halter.exe` ist `werkbank-halter`).

- **Ziel msvc:** wie „Prüfung der Regel“ oben.
- **Ziel gnu:** Die Datei importiert nur DLLs von Windows (`SYSTEM_DLL`), `ucrtbase.dll` und API-Sätze (darunter die UCRT
  `api-ms-win-crt-*`). `VCRUNTIME140.dll` wird nicht verlangt. Eine DLL des Merge Modules ist ein Bau für das falsche Ziel. `msvcrt.dll`
  und jede andere DLL sind fremd.
- **Beide Ziele:** keine DLL der Laufzeit von GCC (Namen mit dem Anfang `libgcc_s`, `libwinpthread` oder `libstdc++`, ohne Rücksicht auf
  Groß- und Kleinschreibung; `GNU_LAUFZEIT` in `bau.py`); `DependentLoadFlags` = `0x800` wie „Prüfung der Ladeflagge“ oben; im Feld
  `DllCharacteristics` des optionalen Kopfs (Versatz 70, 2 Byte; PE-Dokumentation von Microsoft, „DLL Characteristics“) die drei
  Kennzeichen `IMAGE_DLLCHARACTERISTICS_DYNAMIC_BASE` (0x0040), `IMAGE_DLLCHARACTERISTICS_NX_COMPAT` (0x0100) und
  `IMAGE_DLLCHARACTERISTICS_HIGH_ENTROPY_VA` (0x0020); weitere Kennzeichen sind ohne Belang (`PE_MERKMALE` in `bau.py`).

Neue Codes (Exit 65, Präfix `paket.`, je Befund eine Zeile `<code>: <grund>: <pfad>: <detail>`):

| Code | Bedeutung |
|---|---|
| `crt_ziel_falsch` | eine Datei mit dem Ziel gnu lädt eine DLL des Merge Modules, etwa `VCRUNTIME140.dll`: Sie ist für msvc gebaut. Detail: die DLL |
| `crt_gnu_laufzeit` | eine Datei (beide Ziele) lädt eine DLL der Laufzeit von GCC (`libgcc_s*`, `libwinpthread*`, `libstdc++*`). Detail: die DLL |
| `crt_ohne_dynamic_base` | `DllCharacteristics` ohne `DYNAMIC_BASE` (kein ASLR). Detail: der Wert des Felds, etwa `0x0120` |
| `crt_ohne_nx_compat` | `DllCharacteristics` ohne `NX_COMPAT` (kein DEP). Detail: der Wert des Felds |
| `crt_ohne_high_entropy_va` | `DllCharacteristics` ohne `HIGH_ENTROPY_VA` (ASLR ohne 64-Bit-Streuung). Detail: der Wert des Felds |
| `crt_ziel_unbekannt` | die Tabelle nennt für das Programm ein Ziel außer msvc und gnu, oder `kreuzbau-crates.py` fehlt neben `bau.py` oder ist nicht ladbar |

Weiter gelten `crt_fremd_dll` (für gnu: weder Windows noch UCRT), `crt_ohne_vcruntime` (nur msvc), `crt_ladeflag_*` und `crt_pe_form`.

Gemessen am 05.12.2026 auf dem Linux-Bauhost am gnu-Bau von `modellweg` (`x86_64-w64-mingw32-gcc` 16.2.0, GNU ld 2.47, mingw-w64-crt
14.0.0; OpenSSL 3.6.3 aus `openssl-src` 300.6.1+3.6.3): `DllCharacteristics` 0x0160 (alle drei Kennzeichen), Importe nur aus Windows und der
UCRT (darunter `USER32.dll`, siehe „Gemessene Importe“), keine DLL der Laufzeit von GCC, kein `msvcrt.dll`. **Kein Load Config Directory**
(Data Directory 10 leer): Ohne ein Symbol `_load_config_used` im Programm schreibt GNU ld keines. Die Ladeflagge bleibt Pflicht für beide
Ziele (Entscheid des Orchestrators, 05.12.2026, keine Lockerung). `modellweg.exe` ist darum im Tor `crt` rot mit `crt_ladeflag_fehlt`, bis das
Crate `modellweg` für `target_env = "gnu"` ein `_load_config_used` mit `Size` 0x140 und `DependentLoadFlags` 0x800 trägt. Gemessen an einem
C-Programm mit GNU ld 2.47: Ein solches Symbol (typisierte Struktur oder Byte-Feld von 0x140 Byte, Ausrichtung 8) ergibt Data Directory 10
mit 0x140 und `DependentLoadFlags` 0x800 (`llvm-readobj --coff-load-config`); für Rust nicht gemessen.

**Kontrollmutanten.** Je Prüfung ein Test, der eine Datei so ändert, dass genau diese Prüfung mit ihrem Code rot wird: `test_bau.py`, Klasse
`CrtKontrollmutanten` (ein Importname wird an Ort und Stelle überschrieben, ein Bit in `DllCharacteristics` gelöscht oder `DependentLoadFlags`
auf 0 gesetzt). Basis sind echte Bauten, wenn `WB_CRT_ECHT_GNU` (ein `modellweg.exe` für gnu) und `WB_CRT_ECHT_MSVC` (ein Programm für msvc,
so benannt, wie `cargo` es schreibt) gesetzt sind, sonst synthetische PE32+-Dateien mit den gemessenen Importen. Eine Basis darf schon rot
sein (der gnu-Bau ohne Load Config); die Mutante fügt den Codes der Basis genau ihren Code hinzu. Fälle der Regeln: Klasse `CrtZielJeProgramm`.

**Verdrängte Zeile (Nachtrag 10.12.2026).** Ein gesetztes `RUSTFLAGS` verdrängt unter einfachem `cargo` die Zeile
`/DEPENDENTLOADFLAG:0x800` in `rust/.cargo/config.toml`; unter `cargo-xwin` ergänzt es sie (gemessen am 10.12.2026 an
`such-mcp.exe`: Bau mit `cargo-xwin` 0x800 auch mit `RUSTFLAGS`, einfaches `cargo` mit `RUSTFLAGS` 0x0). Schritt 7 stoppt einen solchen Bau mit
`crt_ladeflag_falsch`. Fall und Gegenprobe: `test_bau.py`, Klasse `CrtVerdraengteZeile`; echte Bauten über `WB_CRT_ECHT_MSVC_OHNE_SCHALTER`
(Bau ohne die Zeile, erwartet genau `crt_ladeflag_falsch`) und `WB_CRT_ECHT_MSVC` (Bau mit der Zeile, grün), sonst synthetische Dateien.
Gemessen am Mac mit den Bauten `such-mcp-rustflags-verdraengt.exe` (sha256 `3305dcc748f2458b9cdd90ad88273490b64a59c1a9734b05e86dd766390e0a6f`)
und `such-mcp-normal.exe` (`24f70bf5225fdd213e8eead20db897a6f282ef206620de025f4a507e4bae4b45`): beide Tests grün; mit vertauschten
Dateien rot.

**Herkunft des Merge Modules** (gemessen am 01.12.2026 auf dem Linux-Bauhost; Paketmanifest aus dem Werkzeugordner des
Kreuzbaus, nur gelesen; das Paket selbst ohne Konto geladen):

| Angabe | Wert |
|---|---|
| Kanal-Manifest | `vs-17.14.45-channel.json`, Visual Studio 17.14.45 (Build 17.14.37906.3), sha256 `44a3e7dc44486c945abdc1fae97e7e22de4d05e80f03b00e9302ba4b72c3e0e3` |
| Paketmanifest | Nutzlast `VisualStudio.vsman` des Kanal-Eintrags `Microsoft.VisualStudio.Manifests.VisualStudio`, sha256 der Datei `d1d8109899558618035724949673f69f8c1b5704f542a2e76f31d87e425d5710` (dieselbe wie bei `msvc-crt` und `windows-sdk`) |
| Komponente | `Microsoft.VisualStudio.Component.VC.Redist.MSM` 17.14.36510.44, hängt ab von `Microsoft.VisualCpp.CRT.Redist.MSM` im Bereich `[14.0,18.0)` |
| Paket | `Microsoft.VisualCpp.CRT.Redist.MSM`, Fassung `14.44.35211`, Art `Vsix` |
| Adresse | `https://download.visualstudio.microsoft.com/download/pr/45d3b8dd-bced-4b37-9974-142f748d710c/2c72df53c2d5e699052e7951aaf82eec47cbf0f5212fbad5728cb6f176f89925/Microsoft.VisualCpp.CRT.Redist.MSM.vsix` |
| sha256 des Pakets | `2c72df53c2d5e699052e7951aaf82eec47cbf0f5212fbad5728cb6f176f89925` (Manifest und geladene Datei gleich; Größe der Datei 89244985 Byte, das Manifest nennt 89237139) |
| Merge Module | `Contents/VC/Redist/MSVC/14.44.35112/MergeModules/Microsoft_VC143_CRT_x64.msm` (gleich unter `…/MSVC/v143/…`), 1904640 Byte, sha256 `4cbc264c91fca0b117e1e59d8d1af3012003eb94e8a0c1a385b08cc18bf81ada` |
| Fassung der DLLs | jede der zehn amd64-DLLs im CAB des Merge Modules trägt die Dateifassung `14.44.35211.0` |
| Fassung der Bauten | `xwin` lädt die C-Laufzeit `14.44.17.14` (`Microsoft.VC.14.44.17.14.CRT.x64.Desktop.base`, Fassung 14.44.35226); die Bibliotheken liegen dort unter `VC/Tools/MSVC/14.44.35207/lib/x64/`. Die Pakete `Microsoft.VC.14.44.17.14.CRT.Redist.*` derselben C-Laufzeit tragen die Fassung `14.44.35211`, wie das Merge Module |

Die Fassung passt: Die DLLs des Merge Modules (14.44.35211) sind nicht älter als die Werkzeuge, mit denen die Programme gebaut sind
(MSVC 14.44.35207). Microsoft verlangt, dass die verteilte Laufzeit mindestens so neu ist wie die neueste Werkzeugfassung der Bauten
(hergeleitet aus der Regel zur Binärkompatibilität von Visual C++, nicht in diesem Zug von der Quelle geladen). Fest hält die Fassung der
Bauten der Werkzeugordner: `xwin-einrichten.sh` setzt `--crt-version 14.44.17.14` und prüft den Baum der C-Laufzeit mit sha256; der Bau
trägt sie als `msvc-crt` in die Bauwerkzeugliste ein. Wechselt die Fassung der C-Laufzeit, wechselt das Merge Module im selben Zug.

**Die Liste des Merge Modules.** Das Merge Module legt seine Dateien in den Systemordner von Windows, nicht unter den Produktordner. Es ist
darum keine Zeile der Positivliste, sondern die eine Zeile von `rust/paket/windows-x64/merge-module.txt`:
`<name> <paket-id> <paketfassung> <sha256 des pakets> <pfad im paket> <sha256 des msm>`. `bau.py lieferliste` prüft sie im Tor `paket`:
genau eine Zeile (`paket.mergemodul_form`), der Name ist `Microsoft_VC143_CRT_x64.msm` aus einem Ordner `MergeModules`
(`paket.mergemodul_name`), die Datei besteht (`paket.mergemodul_fehlt`). Fälle und Gegenproben: Klasse `Lieferliste`. Der MSI-Bau (Schritt 7)
prüft beide sha256, bevor er das Merge Module einbindet; ändern darf er es nicht.

### Lizenzen der Werkzeuge des Kreuzbaus (Nachtrag 01.12.2026)

Herkunft: Entscheid des Orchestrators, 01.12.2026 (Teil A2, Punkt 4). Jede Lizenz unten ist von der Veröffentlichung geladen, am
01.12.2026. Was sich nicht laden ließ, steht als nicht gemessen da. alt: „Die Lizenzen der fünf neuen Zeilen sind nicht gemessen (OPEN 39 c).“

| Werkzeug | Lizenz (Spalte `lizenz` der Bauwerkzeugliste) | Quelle (geladen am 01.12.2026) | Befund |
|---|---|---|---|
| `cargo-xwin` 0.24.2 | `MIT` | `https://raw.githubusercontent.com/rust-cross/cargo-xwin/v0.24.2/LICENSE`, `https://github.com/rust-cross/cargo-xwin` | Die Datei beginnt mit „MIT License“, „Copyright (c) 2022 messense“; sie enthält auch den MIT-Text von `xwin` („This software is based on xwin“). Das README verlangt die Zustimmung zur Lizenz unter `https://go.microsoft.com/fwlink/?LinkId=2086102`; der Verweis führt auf die Lizenz der Build Tools von Visual Studio 2019 (eine Datei `.docx`, nicht gelesen). |
| `xwin` 0.10.0 | `Apache-2.0 OR MIT` | `https://raw.githubusercontent.com/Jake-Shadle/xwin/0.10.0/Cargo.toml` (Feld `license`), `https://github.com/Jake-Shadle/xwin` (`LICENSE-APACHE`, `LICENSE-MIT`) | Das README nennt die Microsoft-Lizenz hinter `--accept-license` nicht. |
| `msvc-crt` 14.44.17.14 | `LicenseRef-vs2022-community` (alt: `LicenseRef-nicht-gemessen`) | Belege des Orchestrators vom 01.12.2026 mit sha256: `vs2022-community-license_DEDE.txt` `005738856e9ed0b5bf35cd7c7bc19793b1114f48e29fa91ec01762b75b7ad369` (aus `vs2022-community-license_DEDE.docx` `47fa16291306a9f522bb1d999d4a72aead1ea3ef2223b7130cb6638c27ee5183`), `vs2022-buildtools-license_EN.txt` `a1549bd49d2dcc813399203ea1e49a5c79942da615de6bf332cf905d3c1936df` (aus `vs2022-buildtools-license_EN.docx` `2f66b86a00e8d9833789897ce23d05a4a2dbea370cf39c8c1098dbc17d0e7bdc`), Verteilerliste `vs2022-redistribution.html` `476af70cfdfc26a80338df8264bac5745a9e8b3a37dfd71decbaa56f301c9c22` (`https://learn.microsoft.com/en-us/visualstudio/releases/2022/redistribution`, `ms.date` 2025-11-11) | **Gemessen (Entscheid des Orchestrators, 01.12.2026, Option B):** Die Build Tools nutzt das Projekt nach der Community-Lizenz (Zeile 8: Anwendungen unter Lizenzen mit Zulassung der OSI). Die Community-Lizenz erlaubt im Abschnitt „VERTREIBBARER CODE“ (Zeilen 36 bis 47) die Objektcodeform des Codes der Verteilerliste; die Verteilerliste nennt `Microsoft_VC143_CRT_[arch].msm` unverändert als Teil des Installationspakets, keine statische Bibliothek. Darum bindet der Bau die C-Laufzeit dynamisch, und die MSI bringt das Merge Module mit (Abschnitt „Kreuzbau für msvc und C-Laufzeit“). Der Bezug der beiden `.docx` ist im Beleg nicht vermerkt (OPEN 39 c). alt: „**Nicht gemessen.** Die beiden Seiten der Lizenz von Visual Studio 2022 lieferten nur Titel und Navigation, keinen Text. Die Liste „Distributable Code“ für Visual Studio 2022 (Seite vom 11.11.2025) gilt für Enterprise, Professional und Community, nennt die Build Tools nicht und regelt nur die DLLs unter `VC\redist`; sie nennt weder `libcmt.lib` noch `libvcruntime.lib` noch das statische Binden. Die ältere Lizenz `https://visualstudio.microsoft.com/license-terms/mt644918/` („Microsoft Visual C++ Build Tools“) hat keinen Abschnitt „Distributable Code“.“ |
| `windows-sdk` 10.0.26100 | `LicenseRef-windows-sdk` | `https://learn.microsoft.com/en-us/legal/windows-sdk/license` (`EULAID:WIN10SDK.RTM.AUG_2018_en-US`), `https://learn.microsoft.com/en-us/legal/windows-sdk/redist` (Stand 21.10.2024) | Abschnitt „Distributable Code“: „For any Distributable Code having a filename extension of .lib, distribute only the results of running such Distributable Code through a linker with your program“. Die Liste nennt unter „Static LIB files“ die Ordner `Windows Kits\10\Lib\<version>\um\…` und `…\ucrt\…`; damit ist die statische UCRT des SDK gedeckt. Bedingungen: dem Programm wesentliche eigene Funktion hinzufügen, Vertreiber und Endnutzer auf Bedingungen verpflichten, die den Code mindestens so schützen wie die Lizenz, einen eigenen Copyright-Vermerk zeigen, Microsoft schadlos halten; keine Marke von Microsoft im Namen des Programms, nur für Windows. |
| `clang` 22.1.8 | `Apache-2.0 WITH LLVM-exception` | `https://raw.githubusercontent.com/llvm/llvm-project/main/LICENSE.TXT`, `https://llvm.org/LICENSE.txt` | „The LLVM Project is under the Apache License v2.0 with LLVM Exceptions“. Geladen ist der Stand `main`, nicht der Tag 22.1.8; der Bau trägt die Lizenz aus `usr/share/doc/clang*/copyright` des Bauhosts ein. Die Ausnahme erlaubt eingebettete Teile im Objektcode ohne die Bedingungen 4(a), 4(b) und 4(d). |

**C-Laufzeit und SDK in den Lizenztexten des Pakets.** Mit der dynamischen Laufzeit (Option B) liegt kein Code der C-Laufzeit und kein Code
der UCRT statisch in den Programmen; vom SDK und von der C-Laufzeit gehen nur Importbibliotheken und der Startcode, den jedes Programm für
msvc braucht, durch den Linker. Das Paket liefert die Laufzeit als Merge Module mit. Darum gehören ihre Bedingungen in die Lizenztexte des
Pakets, nicht nur in die Bauwerkzeugliste. Ort: der Ordner `lizenzen/microsoft/` im Produktordner (Teil A2). Dort liegt heute der eigene
Hinweis `lizenzen/microsoft/hinweis.txt` (Zeile `lizenz lizenzen/microsoft/hinweis.txt datei:paket/windows-x64/microsoft-hinweis.txt` in
`rust/paket/windows-x64/lieferumfang.txt`, wie `lizenzen/bun/ersetzen.txt`): Herkunft und sha256 des Merge Modules, die Bedingungen des
Vertriebs (Zeilen 41 bis 47 der Community-Lizenz) und die Belege mit sha256. Die Texte der Lizenz selbst kommen als Zeilen der Art `lizenz`
mit der Quellenform `fremd:` (Name, Fassung, sha256 des geladenen Textes) dazu, sobald das Verzeichnis der Fremdlizenzen einen Eintrag für das
Merge Module hat; ohne Eintrag macht `bau.py fremd` jeden Text rot (`text_unbenutzt`) (OPEN 39 c). Die Bedingung „Vertreiber und Endnutzer auf
Bedingungen verpflichten, die den Code mindestens so schützen“ steht in der SDK-Lizenz und in der Community-Lizenz (Zeile 43); sie trifft
auch die Lizenz des Produkts. **Beantwortet** (Entscheid des Betreibers, 03.12.2026, auf Grundlage der Einschätzung des Orchestrators vom
03.12.2026; kein Rechtsgutachten): Die Bedingung trägt nur mit einer Maßnahme, der Datei der Drittkomponenten `lizenzen/drittkomponenten.txt`
mit dem Eintrag der Microsoft Visual C++ Runtime; ein Lizenzdialog in der MSI ist nicht nötig (Liste „Rechtliche Prüfung“ in OPEN 34, Frage
Microsoft 1; Abschnitt „Rechtliche Prüfung: Antworten und zwei Maßnahmen“). alt: „Das prüft der Betreiber vor der ersten Auslieferung (Liste
„Rechtliche Prüfung“, OPEN 34; hergeleitet aus den Texten, nicht juristisch geprüft).“ alt: „Durch `+crt-static` liegt Code der C-Laufzeit (`libcmt.lib`, `libvcruntime.lib` der Build Tools)
und der UCRT (`libucrt.lib` des SDK) in jedem ausgelieferten Programm. […] Für das SDK ist der Text geladen (oben); für die C-Laufzeit fehlt
er. Die Zeilen fehlen darum noch, und vor der ersten Auslieferung muss der Text der Lizenz der Build Tools von Visual Studio 2022 vorliegen
(OPEN 39 c).“

### MSI-Bau mit WiX 5.0.2 (Teil B1b)

Herkunft: Entscheid des Orchestrators, 01.12.2026 (Teil B, Punkt 5: B1 im Wegwerf-Klon der Windows-VM, ohne Netz, zuerst unsigniert; die
Lizenz von WiX in der Bauwerkzeugliste messen). Dieser Abschnitt legt die Schritte 4 bis 7 des Windows-Pakets fest, ohne Dienste und ohne
Custom Actions (Teile B3 und B4). Gebaut ist mit ihm noch keine MSI: Der Lauf in der VM folgt; bis dahin ist jede Angabe zur fertigen MSI
hergeleitet. **Eine MSI geht erst an Dritte, auch eine unsignierte, wenn zwei Bedingungen der Rechtlichen Prüfung erfüllt sind**
(Entscheid des Betreibers, 03.12.2026, auf Grundlage der Einschätzung des Orchestrators vom 03.12.2026; Abschnitt „Rechtliche Prüfung:
Antworten und zwei Maßnahmen“): (1) Das Paket legt für jede der zwölf Crates ohne eigene Lizenzdatei den Standardtext ihrer SPDX-Lizenz mit
dem Copyright-Vermerk bei (Frage Bun 3; `bau.py fremd`, Code `crate_text_fehlt`); (2) das Paket trägt die Datei der Drittkomponenten mit dem
Eintrag der Microsoft Visual C++ Runtime und dem Verweis auf die Bedingungen von Microsoft (Frage Microsoft 1; `bau.py lieferliste`, Codes
`drittkomponenten_fehlt` und `drittkomponenten_eintrag`). Beide prüft das Tor `paket`. Der Rückbau der angelegten Ordner (Teil B4,
OPEN 42) sperrt die Auslieferung nicht mehr: Er ist ganz gemessen am 04.12.2026 in der Windows-VM (Nachtrag B4, Punkt 7). alt (04.12.2026,
nach der Messung in der VM): „Die andere Sperre der Auslieferung bleibt: vom Rückbau der angelegten Ordner (Teil B4, OPEN 42) nur noch der
Windows-Test `datei_entfernen_nur_eigen_und_mit_dem_inhalt` (Nachtrag B4, Punkt 7), der unter Windows noch nicht lief.“ Davor: „der
Rückbau der angelegten Ordner (Teil B4, OPEN 42 a, der Abbruch, nachdem `wb-halter` lief)“; davor: „der Rückbau der angelegten Ordner (Teil B4, OPEN 42) und der Dienstrahmen des
Halters (OPEN 44)“; OPEN 44 ist seit dem 02.12.2026 geschlossen und in der VM gemessen (OPEN 44; Entscheid des Orchestrators,
04.12.2026). Davor: „die Meldungstabelle der Ereignisquellen (OPEN 41), der
Rückbau …“; OPEN 41 ist mit dem Abnahmeblock des Pilots geschlossen (Entscheid des Orchestrators, 04.12.2026). alt: „**Bis zur
Rechtlichen Prüfung (6) geht keine MSI an Dritte**, auch keine unsignierte.“

**WiX 5.0.2, gemessen am 01.12.2026** (selbst geladen, ohne Konto; Datum laut `date -u` 2026-12-01T19:30:30Z):

| Datei | Quelle | sha256 | Befund |
|---|---|---|---|
| `wix-cli-x64.msi` (12967936 Byte) | Release `v5.0.2` von `wixtoolset/wix` (`https://github.com/wixtoolset/wix/releases/download/v5.0.2/wix-cli-x64.msi`, veröffentlicht 2024-10-05) | `097383b2773bdd3d76a6a2cd3f4de6357bae59172e1b6fa5ad87ce062074e8d0` | gleich der Summe in `wix-cli-x64.metadata.json` desselben Release (`"license": "MS-RL"`, `"version": "5.0.2.0"`); GitHub nennt für die Dateien des Release keine Summe |
| `wix-cli-x64.metadata.json` | dasselbe Release | `8881a91a491dc62e578058309f5d0ab18c70eb4f1640a707bc3803ea37c73cef` | die veröffentlichte Summe des MSI |
| `wix.5.0.2.nupkg` (4587200 Byte) | `https://api.nuget.org/v3-flatcontainer/wix/5.0.2/wix.5.0.2.nupkg` | `f30ef0c74e2a986126539c5780be93ac24e8136eaf723b1937b26272703ae173` | sha512 gleich dem Katalog von nuget.org (`packageHash`), Lizenzausdruck `MS-RL`, Paketart `DotnetTool`, Commit `aa65968c419420d32e3e1b647aea0082f5ca5b78` |
| `LICENSE.TXT` des Tags | `https://raw.githubusercontent.com/wixtoolset/wix/v5.0.2/LICENSE.TXT` | `dfdf2048787635215a6baf3b9d461dee89a2904d246787258a44f072a98d4786` | „This software is released under the Microsoft Reciprocal License (MS-RL)“; `OSMFEULA.txt` gibt es am Tag nicht (HTTP 404) |

**Was WiX zum Laufen braucht.** Das MSI der Kommandozeile installiert `wix.exe` als Programm für das .NET Framework: In seinen Tabellen
stehen die Bibliotheken der Form für .NET Framework (`System.ValueTuple.dll`, `System.Memory.dll`, `System.Numerics.Vectors.dll`), keine
Laufzeit von .NET (kein `coreclr`, keine Bedingung auf eine .NET-Laufzeit; gemessen in der Stringtabelle des MSI). Daraus hergeleitet: Im
Klon genügt das .NET Framework 4.8 von Windows 11; ein .NET SDK und ein Netz sind nicht nötig. Das NuGet-Paket ist dagegen ein dotnet-Tool
(`tools/net6.0/any/`, `rollForward` `Major`, Laufzeit `Microsoft.NETCore.App` ab 6.0.0) und bräuchte im Klon eine .NET-Laufzeit; es ist nur
der Ausweichweg. Der Bau nimmt das MSI; seine Summe steht in der Bauwerkzeugliste. `wix --version` gibt `5.0.2+aa65968c` aus (gemessen am
NuGet-Paket unter Linux mit `dotnet`, das dort nur Hilfe und Fassung zeigt). Gebraucht wird **keine Erweiterung**: Die Ordner unter
`%ProgramData%` legt die Custom Action `--einrichten --erst` mit ihren Listen an (Teil B3), und das Merge Module bindet der Kern ein.
alt: „Ordnerrechte setzt das Element `PermissionEx` des Kerns (Tabelle `MsiLockPermissionsEx`)“.

**Die Befehle** (`rust/paket/bau.py`; Codes mit dem Präfix `paket.`, ein Fehler schreibt die Zeile `<code>: <grund>` und bis zu 20
eingerückte Zeilen auf stderr):

| Befehl | Schritt | Wirkung | Exit |
|---|---|---|---|
| `stufen-windows --rust R --bindir B [--bindir-gnu G] --stufe S --version V [--fremd F] [--geruest]` | 4 bis 6 | prüft erst die Lieferliste (wie `lieferliste`), stuft genau die Dateien der Positivliste an ihre Ziele (`bin:` aus `B/<programm>.exe`, für ein Programm mit dem Ziel gnu aus `G/<programm>.exe` (Absatz „Ziel je Programm“; 65 oder 70 mit `ziel_unbekannt`), `datei:` aus dem Arbeitsbaum, `erzeugt:sbom` aus den SBOMs von `./gates.sh licenses`, `fremd:` aus `F/<ziel>` mit der sha256 der Zeile) und schreibt `manifest.json` in den Produktordner. Nach dem Kopieren führt `stufen-windows` `bau.py crt` über die Programme aus, wie der MSI-Bau (dieselbe Funktion `crt_pruefen`, dieselben Listen und Programmnamen; Entscheid des Orchestrators, 12.12.2026): ein Problem gibt 65 mit `paket.<code>`, und die Stufe wird entfernt, auch ihr Manifest. Herkunft: `authz.dll` fiel erst im MSI-Bau der VM am 12.12.2026 auf, weil `crt_pruefen` vor der VM nur in `befehl msi` lief. `--bindir-gnu` ist Pflicht, sobald ein Programm der Positivliste das Ziel gnu hat (65, `bindir_gnu_fehlt`, auch mit `--geruest`, vor dem Stufen). Mit `--geruest` fehlen andere Quellen ohne Fehler, die Zeilen `fremd:` bleiben weg, und `bau` ist `test`; fehlt aber ein Dienst aus `DIENSTE` (65, `dienst_fehlt`) oder ein eigenes Programm mit der Quelle `bin:` (65, `programm_fehlt`), endet der Bau ohne Stufe (Fail closed im Bau statt 1603 bei der Installation; alt: „Mit `--geruest` fehlen Quellen ohne Fehler, die Zeilen `fremd:` bleiben weg, und `bau` ist `test`“) | 0; 65; 70 ohne SBOM |
| `statische-importe --rust R --stufe S [--cargo C]` | nach 6 | ruft Teil (b) des Tests `statische_importe` mit `WB_WINDOWS_BIN=S` (`C test --locked -p dllsuche --test statische_importe -- --ignored --nocapture` in `R`) und vergleicht seine feste Zeile mit der Zahl der Zeilen `.exe` der Positivliste (Absatz „Statische Importe der Stufe“ oben) | 0; 65; 66 |
| `wxs --rust R --stufe S --version V --aus DATEI [--geruest]` | 7 (Teil) | schreibt die Quelldatei aus dem gestuften Baum, seinem Manifest und den Schlüsseln von `localdumps.txt` (65, wenn die Liste wie bei `lieferliste` rot ist oder fehlt: `localdumps_fehlt`; Nachtrag Teil B3; alt: „aus dem gestuften Baum und seinem Manifest“). Die Quelldatei installiert jeden Dienst aus `DIENSTE` mit genau einem `ServiceInstall`; sonst 65, `wxs_dienst_fehlt`, und es wird keine Quelldatei geschrieben | 0; 65; 64 |
| `msi --rust R --stufe S --version V --msm-paket VSIX --ausgabe A --arbeit W [--wix EXE] [--geruest]` | 7 | in dieser Reihenfolge: zuerst die Fassung: `--version` gleich der Fassung des Crates `dienst` aus `crates/dienst/Cargo.toml` oder, bei `version.workspace = true`, aus `[workspace.package]` des Workspace (65, `version_dienst`, auch wenn die Fassung nicht lesbar ist; OPEN 52 (a), Entscheid des Orchestrators, 03.12.2026; alt: ohne diese Prüfung), dann die Zeile von `merge-module.txt` (65 wie `lieferliste`), die sha256 des Pakets und des Merge Modules darin (70, `mergemodul_paket_sha`, `mergemodul_nicht_im_paket`, `mergemodul_sha`; erst danach entpackt er das Modul unverändert nach `W`), Baum und Manifest (65), `crt` über jedes eigene Programm des Baums (65 mit dem Code von `crt`), die Marke der Attrappe in diesen Programmen (65, `attrappe_im_programm`; beide Prüfungen auch mit `--geruest`; Entscheid des Orchestrators, 02.12.2026; alt: „Baum und Manifest (65), die Quelldatei `W/wb.wxs`“), die Quelldatei `W/wb.wxs`; außerhalb von Windows endet er hier mit 127 und `wix_nur_windows`; dann `wix --version` (127, `wix_fehlt` oder `wix_fassung`: die letzte Zeile ist `5.0.2` oder `5.0.2+aa65968c…`), dann `wix build -arch x64 -pdbtype none -intermediatefolder W/zwischen -d Stufe=S -d MergeModul=W/Microsoft_VC143_CRT_x64.msm -o A/wb-<version>-windows-x64-unsigniert.msi W/wb.wxs` (70, `wix_build`) und die Kopie `A/wb-<version>-windows-x64.manifest.json`. Bei Erfolg steht der Pfad der MSI auf stdout | 0; 65; 70; 127 |
| `msi-tor --rust R --stufe S --version V --tabellen DATEI [--geruest]` | nach 7 | das Tabellentor (unten), mit den Schlüsseln von `localdumps.txt` wie `wxs` | 0; 65 |

Signiert ist die MSI aus Schritt 7 nie; Schritt 8 (Signatur) bleibt OPEN 2. Der Name `wb-<version>-windows-x64.msi` aus „Paketbau
(Windows)“ entsteht erst mit Schritt 8; bis dahin heißt die Datei immer `wb-<version>-windows-x64-unsigniert.msi`.

**Die Quelldatei `.wxs`.** Sie entsteht nur aus dem gestuften Baum und seinem Manifest; eine Datei außerhalb des Manifests, eine fehlende
oder eine mit anderer sha256 ergibt `wxs_baum`, eine andere Plattform oder Version `wxs_manifest`. Regeln:

- jede Datei des Manifests genau einmal, je in einer eigenen Komponente, unter `ProgramFiles64Folder\agent-workbench\` an ihrem Ziel;
  Quelle `$(var.Stufe)\<ziel>`. Ein Ziel zweimal (ohne Rücksicht auf die Schreibung) oder `manifest.json` in der Liste ergibt
  `wxs_doppelt`, ein Ziel außerhalb der Pfadregeln `wxs_pfad`.
- keine Datei aus WiX (Z12): ein Ordner `wix` auf dem Weg, die Programme `wix.exe`, `wixnative.exe`, `burn.exe`, `heat.exe` und die
  Bootstrapper von WiX, `mergemod.dll`, `wixtoolset.*` und jede Datei mit `.wixext.dll`, `.wixlib`, `.wixpdb` oder `.cub` ergibt
  `wxs_wix_datei`. Kein Element `Binary`; `CustomAction`, `ServiceInstall`, `ServiceControl` und `RegistryValue` nur nach dem Nachtrag
  „Dienste, Custom Action und Ereignisquellen (Teil B3)“ unten. alt: „Kein Element `Binary`, `CustomAction` oder `ServiceInstall` (B3,
  B4).“
- `manifest.json` ist die letzte Datei: Sie liegt allein auf dem Medium 2, so folgt ihre Sequenz jeder Datei des Mediums 1, auch denen
  des Merge Modules.
- das Merge Module: genau ein `<Merge Id="VCRedist" SourceFile="$(var.MergeModul)" DiskId="1" Language="0"/>` im Produktordner und genau
  ein `<MergeRef Id="VCRedist"/>` im einen Feature `Programme`, das auch jede Komponente nennt.
- **geschützte Liste des Produktordners** (Entscheid des Orchestrators, 05.12.2026, Nachtrag „Liste des Produktordners“ unten): genau
  eine Komponente `ordnerrechte:installfolder` direkt in `INSTALLFOLDER`, ohne Datei und ohne Bedingung, mit genau einem `CreateFolder`
  und darin genau einem `<PermissionEx Sddl="O:BAG:SYD:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;0x1200a9;;;BU)(A;OICI;0x1200a9;;;OW)(A;OICI;0x1200a9;;;AC)(A;OICI;0x1200a9;;;S-1-15-2-2)"/>`. Das ist die einzige eigene
  Zeile in `CreateFolder` und in `MsiLockPermissionsEx`. alt (bis 11.12.2026): `O:BAG:SYD:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;0x1200a9;;;BU)(A;OICI;0x1200a9;;;OW)`.
- **nichts unter `CommonAppDataFolder`** (Entscheid des Orchestrators, 02.12.2026, Punkt 2): kein Ordner, keine Komponente, kein
  `CreateFolder`, kein `PermissionEx`. Die Ebene `agent-workbench\` und darin `lauf\` legt die Custom Action `--einrichten --erst` mit
  ihren Listen beim Anlegen an (Nachtrag „Dienste, Custom Action und Ereignisquellen (Teil B3)“, Punkt 3). Die Listen gelten nach
  Entscheid des Orchestrators, 01.12.2026, unverändert: Ebene `O:BAG:SYD:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;0x1200a9;;;BU)`
  (SYSTEM und Administratoren voll, Nutzer lesen und ausführen, vererbt); `lauf\` `O:BAG:SYD:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;;0x100020;;;BU)`
  (Nutzer nur durchqueren, nicht vererbt, damit keine Person die Ordner der anderen auflistet; den Ordner einer Person legt der Befehl
  der Administratoren mit eigener Liste an). Das ist die Form, die Windows nach der Installation zeigt (gemessen im Klon, 01.12.2026:
  `D:P`, ohne das Flag `AI`; Besitzer und Einträge gleich). Kein Verbraucher verlangt `AI`: `winsys` prüft nur den Schutz
  (`SE_DACL_PROTECTED`). alt: „unter `CommonAppDataFolder` die Ebene `agent-workbench\` und darin `lauf\`, beide leer, je mit
  `CreateFolder` und `PermissionEx` (OPEN 40). […] Das Tor vergleicht die Spalte `SDDLText` ohne das Flag `AI` der DACL.“ Grund: Eine
  Custom Action vom Typ 18 läuft erst nach `InstallFiles`, `CreateFolders` davor; mit `CreateFolder` fände `--erst` die Ebene bei jeder
  Erstinstallation vor, und zwischen Suche und Anlegen bliebe ein Rennen.
- **Ebene schon vorhanden: Abbruch der Erstinstallation** (Entscheid des Orchestrators, 01.12.2026). Eine Eigenschaft
  `EBENE_VORHANDEN` mit `<DirectorySearch Id="EbeneSuche" Path="[CommonAppDataFolder]agent-workbench" Depth="0"
  AssignToProperty="yes"/>` (Tabellen `AppSearch` und `DrLocator`) und `<Launch Condition="Installed OR WIX_UPGRADE_DETECTED OR NOT
  EBENE_VORHANDEN" Message="…"/>` (Tabelle `LaunchCondition`). Besteht die Ebene in irgendeiner Form (Ordner, Junction), bricht eine
  Erstinstallation mit diesem Satz ab: „Der Ordner %ProgramData%\agent-workbench besteht schon und enthaelt Daten einer frueheren Installation. Wer beim Deinstallieren PURGE=1 setzt (msiexec /x <Paket> PURGE=1), entfernt sie mit; nach einer Deinstallation ohne PURGE prueft und entfernt ein Administrator den Ordner selbst und installiert dann neu.“ alt: „Der Ordner %ProgramData%\agent-workbench besteht schon und enthaelt Daten einer frueheren Installation. Ein Administrator entfernt sie mit msiexec /x <Paket> PURGE=1 oder prueft und entfernt den Ordner selbst; dann neu installieren.“ Der Satz nennt die Daten einer früheren Installation und den Weg `PURGE=1` als
  Administrator (Entscheid des Orchestrators, 03.12.2026, Punkt 3; Nachtrag „Entfernen und `PURGE=1`“, Punkt 9). alt: „Der Ordner
  %ProgramData%\agent-workbench besteht schon. Ein Administrator prueft und entfernt ihn; dann neu installieren.“ Ein Upgrade und jede Handlung an der installierten Fassung gehen weiter. `WIX_UPGRADE_DETECTED` ist die
  `ActionProperty`, die WiX 5 für `MajorUpgrade` schreibt (gemessen in der Tabelle `Upgrade` der MSI aus Block A). `AppSearch` und
  `LaunchCondition` sind Standardaktionen. Sie bleiben als frühe Prüfung neben `--einrichten --erst`, das bei einer vorhandenen Ebene
  selbst abbricht (Entscheid des Orchestrators, 02.12.2026, Punkt 2). alt: „die Regel „keine `CustomAction`, kein `Binary`“ bleibt.“ Kein
  `Binary` gilt weiter (`BINARY_ERLAUBT`). Hergeleitet, nicht gemessen: Eine
  Ebene im Besitz von BA mit geschützter Liste kann BU weder löschen noch umbenennen (Messung im nächsten Klonlauf). Ob die Suche eine
  Junction auf ein fehlendes Ziel findet, misst derselbe Lauf.
- **Upgrade entfernt das alte Produkt zuletzt** (Entscheid des Orchestrators, 04.12.2026, U1): `<MajorUpgrade
  Schedule="afterInstallExecute" DowngradeErrorMessage="…"/>` (`UPGRADE_FOLGE`). Das Tor prüft, dass `RemoveExistingProducts` nach
  `InstallFiles` und vor `InstallFinalize` liegt (`msi_upgrade_folge`). Grund, gemessen am 04.12.2026 in der Windows-VM auf einem
  frischen Klon ohne vorher vorhandene C-Laufzeit: Mit der Vorgabe von WiX (`RemoveExistingProducts` direkt nach `InstallValidate`)
  setzte das neue Paket die Komponenten der C-Laufzeit des Merge Modules auf „nicht installieren“, weil sie schon lagen; das Entfernen
  des alten Produkts nahm sie danach aus dem Systemordner. Die Aktion `WbEinrichten` des Upgrades endete mit 0xC0000135, das Upgrade
  mit 1603.

  Gemessen am 04.12.2026 in der Windows-VM (Block B25, Bau aus development, frischer Klon; drei Lagen nacheinander im selben Klon):
  - Die gebaute MSI trägt in beiden Fassungen `InstallFiles` 4000, `InstallExecute` 6500, `RemoveExistingProducts` 6501 und
    `InstallFinalize` 6600, und `msi-tor` ist grün.
  - Jedes der drei Upgrades von 0.1.0 auf 0.1.1 endet mit 0. Danach laufen `wb-plattform` und `wb-halter`.
  - `StopServices` und `DeleteServices` des alten Produkts liegen drei bis vier Sekunden nach `InstallServices` und `StartServices`
    des neuen.
  - Ohne vorher vorhandene C-Laufzeit liegen nach dem Upgrade die 10 DLLs des Merge Modules in System32, nach `/x` und nach `/x
    PURGE=1` keine mehr.
  - Mit vorher von Hand kopierter C-Laufzeit liegen nach `/x` alle 10 DLLs mit unverändertem sha256 noch da.
  - In keinem der neun Aufrufe von `msiexec` steht `Error: 352`.

  Hergeleitet, nicht gemessen: Das Entfernen des alten Produkts ruft keine eigene Aktion (`NOT UPGRADINGPRODUCTCODE`). alt:
  „Hergeleitet, nicht gemessen: Mit dem späten Entfernen behalten die geteilten Komponenten ihre Zählung … ob die Dienste danach
  laufen, misst der nächste Klonlauf.“ alt: „`<MajorUpgrade DowngradeErrorMessage="…"/>`“ ohne `Schedule`, also die
  Vorgabe von WiX.
- **GUIDs aus dem Pfad:** jede GUID ist `uuid5(NAMESPACE_URL, "urn:agent-workbench:msi:<art>:<schlüssel>")`, großgeschrieben in
  geschweiften Klammern. Komponente: `<art>` `komponente`, Schlüssel das Ziel in Kleinschrift (alt: dazu die beiden Ordner unter
  `%ProgramData%`: `programdata:ebene`, `programdata:lauf`; sie entfallen mit Teil B3); `UpgradeCode`: `upgrade`, `windows-x64` (fest für immer); `ProductCode`: `produkt`, die
  Version. Dieselbe Datei am selben Ziel behält so in jedem Bau ihre Komponenten-GUID. Die Kennungen der Tabellen sind ein Buchstabe der
  Art, `_` und die ersten 24 Hexziffern derselben GUID.

**Das Tabellentor.** `rust/paket/windows-x64/msi-tabellen.ps1` liest die fertige MSI im Klon über `WindowsInstaller.Installer` und schreibt
die Tabellen `File`, `Component`, `Directory`, `ModuleSignature`, `Binary`, `CustomAction`, `CreateFolder`, `MsiLockPermissionsEx`,
`Property`, `Media`, `ServiceInstall` (mit allen Spalten), `ServiceControl`, `MsiServiceConfig`, `MsiServiceConfigFailureActions`,
`Registry`, `InstallExecuteSequence`, `AppSearch`, `DrLocator`, `LaunchCondition` und `Upgrade` als Text (alt: ohne die Tabellen ab
`ServiceControl` bis `InstallExecuteSequence`, `ServiceInstall` nur mit `ServiceInstall` und `Name`; Nachtrag Teil B3): erste Zeile `#msi-tabellen 1`,
je Tabelle `#tabelle<TAB><name><TAB><spalten…>` mit einer Zeile je Datensatz oder `#fehlt<TAB><name>`, letzte Zeile `#ende`; UTF-8 ohne
BOM, LF; Exit 3 bei einem Wert mit TAB, CR oder LF, 5 bei einer unlesbaren MSI. Scheitert die Abfrage einer Tabelle, nennt das Skript
vor Exit 5 ihre Spalten aus `_Columns` in einer Zeile, ohne Werte. Die Spalte der Liste heißt `SDDLText` (Schema des Windows Installer;
gemessen in `_Columns` der MSI aus Block A); alt: `SDDL`, daran scheiterte `OpenView` mit `"OpenView,Sql"`. `bau.py msi-tor` prüft diesen
Text gegen den gestuften Baum; jeder Befund ist rot:

| Code | Verletzung |
|---|---|
| `msi_form` | Kopf, Ende oder Spaltenzahl falsch, oder eine der Tabellen `File`, `Component`, `Directory`, `ModuleSignature`, `Property`, `AppSearch`, `DrLocator`, `LaunchCondition`, `Upgrade`, `Registry`, `InstallExecuteSequence` fehlt; `CreateFolder` und `MsiLockPermissionsEx` dürfen fehlen, ihr Fehlen ergibt aber `msi_ordnerrechte` (alt: auch diese zwei Pflicht, bis Teil B3 sie leer machte; davor ohne `Registry` und `InstallExecuteSequence`, Nachtrag Teil B3; davor ohne `AppSearch` bis `Upgrade`) |
| `msi_modul` | `ModuleSignature` hat nicht genau eine Zeile `Microsoft_VC143_CRT_x64.<GUID>` (Schreibung egal) mit der Fassung `14.44`, oder die Paketfassung in `merge-module.txt` beginnt nicht mit `14.44.` |
| `msi_modul_dateien` | eine der zehn DLLs des Merge Modules (`CRT_MSM_DLL`) fehlt als amd64-Zeile des Moduls oder hat nicht die Fassung `14.44.35211.0`, oder eine Zeile des Moduls ist keine dieser DLLs |
| `msi_datei_fehlt`, `msi_datei_fremd`, `msi_datei_doppelt` | die eigenen Dateien unter `ProgramFiles64Folder\agent-workbench\` sind nicht genau die des Manifests und `manifest.json`, je einmal |
| `msi_manifest_nicht_letzt` | `manifest.json` hat nicht die größte Sequenz |
| `msi_wix_binary`, `msi_wix_datei` | eine Zeile in `Binary` mit einem Namen außerhalb der Liste erlaubter Namen (`BINARY_ERLAUBT`: genau `WbOrdner`, das Programm `wb-ordner` des Nachtrags „Das Programm `wb-ordner`“; Z12, Nachtrag Teil B3) oder eine Datei aus WiX im Produktordner. alt: „`BINARY_ERLAUBT`, leer: keine Custom Action braucht eine Bibliothek“; älter: „eine Zeile in `Binary` (Z12; die eigenen Custom Actions kommen mit B3/B4 und mit ihnen eine Liste erlaubter Namen)“ |
| `msi_ordnerrechte` | `CreateFolder` hat außer den Zeilen des Merge Modules nicht genau die Zeile `INSTALLFOLDER` mit der Komponente `ordnerrechte:installfolder`, `MsiLockPermissionsEx` nicht genau eine eigene Zeile mit `LockObject` `INSTALLFOLDER`, `Table` `CreateFolder`, `SDDLText` `O:BAG:SYD:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;0x1200a9;;;BU)(A;OICI;0x1200a9;;;OW)(A;OICI;0x1200a9;;;AC)(A;OICI;0x1200a9;;;S-1-15-2-2)` (wortgleich; alt: `O:BAG:SYD:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;0x1200a9;;;BU)(A;OICI;0x1200a9;;;OW)`, davor `D:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;0x1200a9;;;BU)`) und leerer Bedingung, oder die Komponente fehlt, liegt nicht in `INSTALLFOLDER` oder hat eine Bedingung (neu, Entscheid des Orchestrators, 05.12.2026) |
| `msi_lauf` | eine eigene Zeile (nicht des Merge Modules) in `CreateFolder` oder in `MsiLockPermissionsEx` außer der Liste des Produktordners, ein eigener Ordner unter `CommonAppDataFolder` oder eine Datei unter `%ProgramData%` (Teil B3: die Ordner legt `--einrichten --erst` an). alt: „die Ebene oder `lauf\` fehlt, hat nicht genau ein `CreateFolder` und genau eine Zeile in `MsiLockPermissionsEx` mit der Liste oben (`SDDLText`; nur das Flag `AI` der DACL zählt nicht), oder eine Datei liegt unter `%ProgramData%`“ |
| `msi_ordner_aktion` | `Binary` hat nicht genau die Zeile `WbOrdner`, oder `WbOrdnerAnlegen`, `WbOrdnerAnlegenZurueck` und `WbOrdnerPruefen` stehen nicht je einmal an ihrem Platz mit der Bedingung der Erstinstallation (Nachtrag „Das Programm `wb-ordner`“; neu, Entscheid des Orchestrators, 05.12.2026) |
| `msi_ordner_vorhanden` | `DrLocator` hat nicht genau je eine Zeile `OrdnerEigenSuche` (Pfad `[INSTALLFOLDER]`) und `OrdnerStandardSuche` (Pfad `[ProgramFiles64Folder]agent-workbench`) ohne `Parent` mit der Tiefe 0 (oder leer), oder `LaunchCondition` hat nicht die Bedingung und den Satz des Nachtrags „Liste des Produktordners“ (neu, Entscheid des Orchestrators, 05.12.2026) |
| `msi_ebene_suche` | `AppSearch` hat außer den Zeilen des Merge Modules nicht genau die Zeilen `EBENE_VORHANDEN`/`EbeneSuche`, `ORDNER_EIGEN_VORHANDEN`/`OrdnerEigenSuche` und `ORDNER_STANDARD_VORHANDEN`/`OrdnerStandardSuche` (alt: nur die erste), oder `DrLocator` hat nicht genau drei Zeilen (alt: eine), oder `DrLocator` hat nicht genau eine Zeile `EbeneSuche` ohne `Parent` mit dem Pfad `[CommonAppDataFolder]agent-workbench` und der Tiefe 0 (oder leer) |
| `msi_ebene_bedingung` | `Upgrade` hat keine Zeile mit dem festen `UpgradeCode` und `WIX_UPGRADE_DETECTED`, oder `LaunchCondition` hat nicht die Bedingung und den Satz oben |
| `msi_upgrade_folge` | `RemoveExistingProducts` fehlt in `InstallExecuteSequence` oder liegt nicht nach `InstallFiles` und vor `InstallFinalize` (neu, Entscheid des Orchestrators, 04.12.2026, U1) |
| `msi_purge_sicher` | Die Tabelle `Property` hat keine Zeile `SecureCustomProperties`, oder deren Liste (durch `;` getrennt) hat keinen Eintrag genau `PURGE` (Nachtrag „Entfernen und `PURGE=1`“, Punkt 8; Entscheid des Orchestrators, 03.12.2026, Punkt 4). alt: keine Prüfung von `SecureCustomProperties` |
| `msi_custom_action` | `CustomAction` hat außer den Zeilen des Merge Modules mit Typ 51 nicht genau die Zeilen `WbEinrichtenErstZurueck` (Ziel `--entfernen --rollback`, Typ 3410), `WbEinrichtenErst` (Ziel `--einrichten --erst`, Typ 3090), `WbEinrichtenErstFertig` (Ziel `--einrichten`, Typ 3666), `WbEinrichtenZurueck` (Ziel `--entfernen --rollback`, Typ 3410), `WbEinrichten` (Ziel `--einrichten`, Typ 3090), `WbEinrichtenFertig` (Ziel `--einrichten`, Typ 3666), `WbEntfernen` (Ziel `--entfernen`, Typ 3154) und `WbEntfernenAlles` (Ziel `--entfernen --alles`, Typ 3154), je mit der Quelle Datei `bin/wb-plattform.exe` (ohne diese Datei keine Zeile), oder `InstallExecuteSequence` hat nicht genau einmal `WbEinrichtenErstZurueck`, `WbEinrichtenErst` und `WbEinrichtenErstFertig` mit der Bedingung `NOT Installed AND NOT WIX_UPGRADE_DETECTED` und genau einmal `WbEinrichtenZurueck`, `WbEinrichten` und `WbEinrichtenFertig` mit `NOT REMOVE~="ALL" AND (Installed OR WIX_UPGRADE_DETECTED)`, in der Folge `InstallServices` < `WbEinrichtenErstZurueck` < `WbEinrichtenErst` < `WbEinrichtenErstFertig` < `WbEinrichtenZurueck` < `WbEinrichten` < `WbEinrichtenFertig` < `StartServices`, oder nicht genau einmal `WbEntfernen` mit `REMOVE~="ALL" AND NOT UPGRADINGPRODUCTCODE AND PURGE<>"1"` und `WbEntfernenAlles` mit `REMOVE~="ALL" AND NOT UPGRADINGPRODUCTCODE AND PURGE="1"`, in der Folge `StopServices` < `WbEntfernen` < `WbEntfernenAlles` < `DeleteServices`; ohne die Datei ist jede dieser Zeilen in der Folge rot. Dazu der Vorstart nach A126 (Bau des Vertrags `gate`, G2): liegt `bin/wb-gate.exe` im Baum, genau eine Zeile `WbVorstartGate` (Ziel `--version`, Typ 3154, Quelle Datei `bin/wb-gate.exe`) und in `InstallExecuteSequence` genau einmal `WbVorstartGate` mit `NOT REMOVE~="ALL"` in der Folge `InstallFiles` < `WbVorstartGate` < `InstallFinalize`; ohne die Datei ist jede dieser Zeilen rot (alt: ohne Vorstart) (Nachtrag Teil B3; Nachtrag „Rollback der Erstinstallation (Teil B4)“; Nachtrag „Entfernen und `PURGE=1` (Teil B4, OPEN 42 b)“; Nachtrag „Upgrade von einer Fassung mit geerbter Liste“, Absatz „Leserliste von `halter\` und `halter.json`“). alt (Leserliste): die sechs Zeilen ohne `WbEinrichtenZurueck` und `WbEinrichtenFertig`, in der Folge `InstallServices` < `WbEinrichtenErstZurueck` < `WbEinrichtenErst` < `WbEinrichtenErstFertig` < `WbEinrichten` < `StartServices`. Älter: die vier Zeilen ohne `WbEntfernen` und `WbEntfernenAlles` und ohne die Folge zwischen `StopServices` und `DeleteServices`. Älter: nur die Zeilen `WbEinrichtenErst` und `WbEinrichten`, je Typ 3090, in der Folge `InstallServices` < `WbEinrichtenErst` < `WbEinrichten` < `StartServices`. Noch älter: genau `WbEinrichten` mit `NOT REMOVE~="ALL"` zwischen `InstallServices` und `StartServices`; davor „eine Zeile in `CustomAction` außer der des Merge Modules mit Typ 51“ |
| `msi_dienst` | `ServiceInstall` und `ServiceControl` haben nicht genau die Zeilen von `DIENSTE` für die Programme des Baums (Spalten unten; `ServiceControl` mit dem Ereignis 163 für jeden Dienst, OPEN 44; alt: „mit dem Ereignis 162 für `wb-halter`, sonst 163“), oder `MsiServiceConfig` oder `MsiServiceConfigFailureActions` hat eine Zeile (Nachtrag Teil B3). alt: „eine Zeile in `ServiceInstall` (B3)“ |
| `msi_dienst_konto` | ein Dienst in `ServiceInstall` läuft als LocalSystem (`StartName` leer, `LocalSystem`, `.\LocalSystem` oder `NT AUTHORITY\SYSTEM`, ohne Rücksicht auf die Schreibung) und steht nicht in `DIENST_LOCALSYSTEM`, oder ein Dienst aus `DIENST_LOCALSYSTEM` (heute nur `wb-helfer`) hat einen anderen Wert als die leere Spalte (Vertrag `windows-einschluss`, Abschnitt „Admin-Helfer (`helfer`)“; Entscheid des Orchestrators, 04.12.2026; neu) |
| `msi_localdumps`, `msi_ereignisquelle`, `msi_registry` | ein Schlüssel von `localdumps.txt` hat nicht genau einen Wert `DumpCount` `#0` unter `HKLM` (Root 2), eine Ereignisquelle nicht genau einen Wert `TypesSupported` `#7` und genau einen Wert `EventMessageFile` `#%` mit dem Pfad `EREIGNIS_MELDUNGSDATEI` (Kandidat D, Entscheid des Orchestrators, 04.12.2026); ein `EventMessageFile` mit anderem Wert ist eine fremde Zeile (alt, Option A: „jedes `EventMessageFile` ist eine fremde Zeile“; davor: „oder, wenn ihr Programm im Bau liegt, nicht genau einen Wert `EventMessageFile` `#%[#<Datei-ID des Programms>]` (alt: nur `TypesSupported`); ein `EventMessageFile` mit anderem Wert oder einer Quelle ohne Programm im Bau ist eine fremde Zeile“); eine andere eigene Zeile in `Registry`, eine Zeile des Merge Modules dort oder ein Wert in einer Komponente ohne das Bit 64 Bit (256) ist `msi_registry` (neu, Nachtrag Teil B3) |
| `msi_version` | `ProductVersion` ist nicht die Version des Baus (oder sie mit `.0`), oder `UpgradeCode` ist nicht der feste |

Gemessen am Merge Module selbst (seine Tabellen ohne Windows gelesen, 01.12.2026): `ModuleSignature` `Microsoft_VC143_CRT_X64.DFEFC2FE_EEE6_424C_841B_D4E66F0C84A3`,
Fassung `14.44`; `File` mit zehn amd64- und zehn arm64-Zeilen, jede mit `14.44.35211.0`; die arm64-Komponenten tragen die Bedingung des
Moduls und werden auf x64 nicht installiert. Fälle und Gegenproben: `rust/paket/test_bau.py`, Klasse `MsiBau` (Tabellen nach der Form,
die WiX aus der Quelldatei schreibt, mit den gemessenen Zeilen des Moduls). Ob WiX die Tabellen so schreibt, misst erst der Lauf in der VM.

**Offen für B3 und B4 (Dienste und Custom Actions):** `ServiceInstall` und `ServiceControl` für `wb-halter` und `wb-plattform` unter
ihren virtuellen Konten (Kern von WiX, ohne Erweiterung); die Custom Action `wb-plattform.exe --einrichten` als SYSTEM (eine eigene
EXE aus dem Produktordner, Typ 18 mit `Impersonate="no"`, damit keine Bibliothek in `Binary` liegt); die Schlüssel `LocalDumps` aus
`localdumps.txt` (`RegistryValue`); der Vorstart (A126) und `wb pruefen` als letzte Handlung; das Rennen zwischen `AppSearch` und
`CreateFolder` (bis B3 kann die Ebene zwischen Suche und Anlegen entstehen; B3 legt die Ebene per Custom Action mit Deskriptor an, und
`ERROR_ALREADY_EXISTS` bei einer Erstinstallation heißt Abbruch); die SDDL von `admin\` und `halter\`; das
Verhalten von `msiexec /x` und `PURGE=1` (Entscheid des Orchestrators, 01.12.2026, Punkt 5); die Liste erlaubter Namen in `Binary`, falls
eine Custom Action doch eine Bibliothek braucht (Z12).

**Stand nach Teil B3 (Nachtrag 02.12.2026, unten).** Gebaut sind `ServiceInstall` und `ServiceControl` beider Dienste, die beiden Custom
Actions `--einrichten --erst` und `--einrichten` mit ihrem Platz in der Folge, die Werte `LocalDumps`, die Ereignisquellen und die Liste
erlaubter Namen in `Binary` (leer). Die MSI hat keine Zeile mehr unter `%ProgramData%`; die Ebene entsteht per Custom Action mit
Deskriptor, und das Rennen zwischen `AppSearch` und `CreateFolder` entfällt (Antwort 2 im Nachtrag). **Die MSI ist nicht installierbar,
bis der Unterbefehl `wb-plattform.exe --einrichten` gemergt ist.** Offen bleiben für B4: der Vorstart (A126) und `wb pruefen` als letzte
Handlung (den Vorstart von `bin/wb-gate.exe` baut G2 des Vertrags `gate`: `WbVorstartGate` mit `--version` als SYSTEM nach
`InstallFiles`, ohne Prüfung des Rückgabewerts; für die übrigen Programme bleibt er offen; alt: ohne diesen Klammersatz);
`msiexec /x`, `PURGE=1` und die Rückwärtsaktion zu `--einrichten` mit dem Rollback der angelegten
Ordner (OPEN 42). alt: „die SDDL von `admin\` und `halter\` und `halter.json`; […] Das Rennen zwischen `AppSearch` und `CreateFolder` bleibt
offen, bis die Ebene per Custom Action entsteht (Frage 2 des Nachtrags).“ Der Absatz darüber bleibt als Herkunft stehen.

### Dienste, Custom Action und Ereignisquellen (Teil B3, Nachtrag 02.12.2026)

Herkunft: Entscheid des Orchestrators, 02.12.2026 (Teil B3 des MSI-Baus; das MSI bzw. die Einrichtung ruft die Rahmenfunktionen
`dienstrahmen::sys::rechte_setzen` und `dienstrahmen::sys::wiederanlauf_setzen`; der Installer trägt die Ereignisquelle `wb-plattform` im
Anwendungsprotokoll ein wie `wb-halter`, und der Plattformdienst schreibt dorthin nur Codes und Zahlen). Grundlage: Halter-Vertrag 2.2a
(„Dienstrahmen“, „Ereignisprotokoll“, „Speicherabbild“), Vertrag `windows-einschluss` („Startform des Plattformdienstes“, Nachtrag
„Dienstrahmen“, Punkte 5 bis 7), der Abschnitt „Liste `LocalDumps`“ dieses Vertrags. Gebaut sind die Quelldatei (`bau.py wxs`) und das
Tabellentor (`bau.py msi-tor`). Eine MSI mit diesen Teilen ist nicht gebaut und WiX lief nicht; jede Angabe zur fertigen MSI und zu ihren
Tabellen ist hergeleitet. Erweiterungen von WiX braucht keiner der Teile: Alles steht im Kern (Namensraum `http://wixtoolset.org/schemas/v4/wxs`).

1. **Dienste** (`DIENSTE` in `rust/paket/bau.py`). Das Element `ServiceInstall` steht in der Komponente der Datei des Programms:

   | Programm (Art `dienst`) | Dienst | Konto | Start | hängt an |
   |---|---|---|---|---|
   | `lib/wb-halter.exe` | `wb-halter` | `NT SERVICE\wb-halter` | `auto` (2) | nichts |
   | `bin/wb-plattform.exe` | `wb-plattform` | `NT SERVICE\wb-plattform` | `auto` (2) (Antwort 3; alt: `demand` (3)) | nichts |
   | `lib/wb-helfer.exe` | `wb-helfer` | LocalSystem (Spalte `StartName` leer) | `auto` (2) | nichts |
   | `lib/werkbank-stelle.exe` | `wb-stelle` | `NT SERVICE\wb-stelle` | `auto` (2) | nichts |
   | `bin/modellweg.exe` | `wb-modellweg` | `NT SERVICE\wb-modellweg` | `auto` (2) | `wb-halter` |

   Für alle fünf gilt (alt: „Für alle vier gilt“, ohne `wb-modellweg`; älter: „Für alle drei gilt“, ohne `wb-stelle`; noch älter:
   „Für beide gilt“, ohne `wb-helfer`): `Type="ownProcess"` (16), `ErrorControl="normal"` mit `Vital="yes"` (32769), `DisplayName` gleich dem Namen, kein
   Kennwort, keine Argumente außer `--dienstteil` bei `wb-modellweg` (Spalte `Arguments` von `ServiceInstall`, viertes Feld von
   `DIENSTE`; das Tor prüft den Wert, `msi_dienst`), keine Gruppe, keine Beschreibung. `ServiceControl` für alle fünf Dienste (alt: „alle vier“, ohne `wb-modellweg`; älter: „alle drei“, ohne `wb-stelle`) mit `Start="install" Stop="both"
   Remove="uninstall" Wait="yes"` (Ereignis 163, Warten 1): Der Halter hat den Dienstrahmen (Halter-Vertrag, Abschnitt 2.2a,
   „Dienstrahmen“; OPEN 44, geschlossen), und `DIENST_OHNE_START` ist leer. Das Tor prüft das Ereignis je Dienst; ein Ereignis außer 163
   ist rot (`msi_dienst`, Fälle `halter ohne start`, `halter nur start`, `plattform ohne start`). alt: „**`wb-halter` startet die MSI bei
   der Installation nicht**, bis der Halter den Dienstrahmen hat: `ServiceControl` nur mit `Stop="both" Remove="uninstall" Wait="yes"`
   (Ereignis 162, `DIENST_OHNE_START`); `Start="install"` kommt mit dem Dienstrahmen zurück (Entscheid des Orchestrators, 02.12.2026;
   OPEN 44). Das Tor prüft das Ereignis je Dienst; `Start` an `wb-halter` ist rot (`msi_dienst`).“ Älter: „`ServiceControl` mit
   `Start="install" Stop="both" Remove="uninstall" Wait="yes"` (Ereignis 163, Warten 1)“ für beide Dienste. Eine Datei der Art `dienst` ohne Eintrag oder ein Eintrag mit anderer Art
   ergibt `wxs_dienst`.
   Abhängigkeiten stehen als `ServiceDependency` im Eintrag (Spalte `Dependencies`, Trenner `[~]`). Der Eintrag von `wb-modellweg`
   hängt so an `wb-halter` (Absatz „Der Dienstteil des Modellwegs `wb-modellweg`“ unten). alt: „Der Dienstteil des Modellwegs
   (`NT SERVICE\wb-modellweg`, hängt an `wb-halter`; Halter-Vertrag 2.2a, Vertrag `modellweg` Abschnitt 17a.9) hat noch kein Programm
   in der Positivliste; sein Eintrag kommt mit der Zeile `dienst` seines Programms (Antwort 5).“

   **Der Admin-Helfer `wb-helfer`** (Vertrag `windows-einschluss`, Abschnitt „Admin-Helfer (`helfer`)“; Entscheid des Orchestrators, 04.12.2026). Programm `wb-helfer` des Crates `plattform-helfer`, Zeile
   `dienst lib/wb-helfer.exe bin:plattform-helfer:wb-helfer` der Positivliste. Er startet `auto` ohne Abhängigkeit, und die MSI startet
   ihn bei der Installation (Ereignis 163). Grund: Ohne Helfer antwortet der Plattformdienst auf `projekt_neu` mit
   `dienst.helfer_fehlt`. Er ist die eine Ausnahme vom Konto `NT SERVICE\<name>`: Er läuft als LocalSystem ohne Kennwort, weil er die
   Loopback-Ausnahmen des Systems ändert. `DIENST_LOCALSYSTEM` in `rust/paket/bau.py` nennt genau ihn. Die Quelldatei schreibt an
   seinem `ServiceInstall` kein Attribut `Account`; die Spalte `StartName` bleibt leer (null), und `CreateService` nimmt dann
   LocalSystem (Dokumentation der Tabelle `ServiceInstall` des Windows Installer: „The CreateService function uses the LocalSystem
   account if StartName is specified as null“). Dass WiX 5 ohne `Account` eine leere Spalte schreibt, ist hergeleitet, nicht an
   einer gebauten MSI gemessen. Der Dienst bekommt keine eigene Sicherheitsbeschreibung: Starten und Stoppen bleiben nach der Vorgabe
   des Dienststeuerungsmanagers bei den Administratoren und `SYSTEM`. Das Tor prüft das Konto mit eigenem Code `msi_dienst_konto`: Ein
   Dienst unter LocalSystem (Spalte leer, `LocalSystem`, `.\LocalSystem` oder `NT AUTHORITY\SYSTEM`, ohne Rücksicht auf die
   Schreibung), der nicht in `DIENST_LOCALSYSTEM` steht, ist rot; ein Dienst der Menge mit einem anderen Wert als der leeren Spalte
   ist rot. Fälle: `test_the_admin_helper_is_the_one_service_under_localsystem` und `test_tor_positive_lists_of_part_b3` (Fälle
   `konto …` und `helfer …`). Eine Ereignisquelle `wb-helfer` gehört dazu (Punkt 5), denn der Helfer schreibt Ereignisse dieser
   Quelle. `wb-helfer.exe` hat eine Zeile in `localdumps.txt` (Punkt 4).

   **Die Stelle `wb-stelle`** (Vertrag `stelle`, Abschnitt 16.2, „Festlegung“ des Vertragsinhabers, 04.12.2026). Programm
   `werkbank-stelle` des Crates `stelle`, Zeile `dienst lib/werkbank-stelle.exe bin:stelle:werkbank-stelle` der Positivliste. Sie
   startet `auto` ohne Abhängigkeit unter `NT SERVICE\wb-stelle`, und die MSI startet sie bei der Installation (Ereignis 163).
   `werkbank-stelle.exe` hat eine Zeile mit Startprüfung in `localdumps.txt` (Punkt 4), die Quelle `wb-stelle` steht in
   `EREIGNISQUELLEN` (Punkt 5).

   **Der Dienstteil des Modellwegs `wb-modellweg`** (Vertrag `modellweg`, 17a.10, Punkt 3; Entscheid des decision 2026-12-08).
   Er ist das Programm `modellweg` des Crates `modellweg` in der Zeile `dienst bin/modellweg.exe bin:modellweg:modellweg` der
   Positivliste. Es ist dasselbe Programm wie für die Person, gnu-Bau. Der Dienst startet `auto` mit dem Argument `--dienstteil`
   unter `NT SERVICE\wb-modellweg` und hängt an `wb-halter`. Die MSI startet ihn bei der Installation (Ereignis 163).
   `modellweg.exe` hat schon eine Zeile mit Startprüfung in `localdumps.txt` (Punkt 4). Die Quelle `wb-modellweg` steht in
   `EREIGNISQUELLEN` (Punkt 5). Fälle: `test_wxs_the_service_part_of_the_model_route_with_its_dependency_and_argument` und
   `test_the_service_part_of_the_model_route_is_an_event_source_as_the_holder`.
2. **Rahmenwerte des Dienstes** (Rechte nach Punkt 5, Wiederanlauf nach Punkt 6 des Nachtrags „Dienstrahmen“). Sie setzt
   `wb-plattform.exe --einrichten` mit den beiden Rahmenfunktionen, nicht WiX. Der Kern von WiX hätte dafür `ServiceConfig` und
   `ServiceConfigFailureActions` (Tabellen `MsiServiceConfig` und `MsiServiceConfigFailureActions`); gemessen ist nur der Weg über die
   Rahmenfunktionen (`vm_rahmen_dienst`). Darum ist jede Zeile in diesen beiden Tabellen rot (`msi_dienst`). Entschieden (Antwort 1):
   Die Rahmenwerte setzt `--einrichten`, nicht `ServiceConfig`; der Dienst liest seine Werte beim Start weiter selbst zurück
   (`dienstrahmen`). Die Rechte (`RequiredPrivileges`) der Dienste des Rahmens `wb-plattform`, `wb-halter` und `wb-stelle` sind nur
   `SeChangeNotifyPrivilege` (`RECHTE_PLATTFORM`, `RECHTE_HALTER`, `RECHTE_STELLE`, `RECHTE_MODELLWEG` in
   `rust/crates/plattform/src/einrichten.rs`); `--einrichten` setzt sie, die MSI nicht. Dasselbe gilt für `wb-modellweg`. alt: ohne
   `wb-modellweg`; älter: ohne `wb-stelle`.
3. **Custom Actions.** Zwei Zeilen auf dieselbe Datei, je `Execute="deferred" Impersonate="no" Return="check"`, Typ 3090 = 18 (eine
   installierte Datei als Programm) + 0x400 (im Skript) + 0x800 (ohne Impersonation, also als SYSTEM):

   | Aktion | `ExeCommand` | Bedingung | Folge | läuft bei |
   |---|---|---|---|---|
   | `WbEinrichtenErst` | `--einrichten --erst` | `NOT Installed AND NOT WIX_UPGRADE_DETECTED` | `After="InstallServices"` | Erstinstallation |
   | `WbEinrichten` | `--einrichten` | `NOT REMOVE~="ALL" AND (Installed OR WIX_UPGRADE_DETECTED)` | `After="WbEinrichtenErst"` | Upgrade, Reparatur, Änderung |

   Beide laufen nach dem Anlegen der Dienste und vor `StartServices`, nie beim Entfernen; die zwei Bedingungen gelten nie zugleich, und
   bei jeder Handlung außer dem Entfernen gilt eine (Fall `test_wxs_custom_action_einrichten_runs_deferred_as_system_between_the_services`
   liest beide als Formel der drei Eigenschaften). Keine Zeile der MSI schreibt unter `%ProgramData%` (Tor `msi_lauf`); so steht die Ebene,
   bevor jemand in sie schreibt, und die Dienste starten erst danach. Ein Exit außer 0 bricht die Installation ab, und der Windows
   Installer rollt zurück. Ohne `bin/wb-plattform.exe` im Baum (Gerüst) gibt es weder die Aktionen noch ihre Zeilen in der Folge. `Binary`
   bleibt leer (`BINARY_ERLAUBT`). alt: eine Zeile `WbEinrichten` (`--einrichten`, `After="InstallServices"`, Bedingung `NOT
   REMOVE~="ALL"`).

   Wirkung des Unterbefehls, soweit dieser Vertrag sie verlangt (Antworten 1, 2 und 4; Argumente, Exitcodes und Meldungen legt die
   Plattformschicht mit dem Unterbefehl fest):
   - **Mit `--erst`:** die Ebene `%ProgramData%\agent-workbench` atomar mit `CreateDirectoryW` und der Beschreibung beim Anlegen (nie
     nachträglich), Liste oben („Die Quelldatei `.wxs`“); `ERROR_ALREADY_EXISTS` ergibt Exit 73 und Abbruch. Darunter ebenso `lauf\`
     (Liste oben), `halter\` (Halter-Vertrag, Abschnitt 2.2a: `O:BAD:P(A;;FA;;;BA)(A;;FA;;;SY)(A;;0x1200ad;;;<SID wb-halter>)`) und
     `admin\` mit der Liste der Ebene, `O:BAG:SYD:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;0x1200a9;;;BU)`: geschützt, nicht von
     `%ProgramData%` geerbt, beim Anlegen gesetzt, Besitzer wie die Ebene; Administratoren und `SYSTEM` voll, normale Nutzer lesen
     (`lauf` liest die Vorgaben als Person); kein Schreibrecht für Nutzer oder Dienst-SIDs (Entscheid des Orchestrators, 02.12.2026;
     schließt OPEN 43; alt: „Liste offen, OPEN 43“). `AppSearch` und `LaunchCondition` bleiben als frühe Prüfung zusätzlich.
   - **Ohne `--erst`** (Upgrade, Reparatur, Änderung): die vorhandene Ebene nur prüfen: Besitzer `SYSTEM` oder die Administratoren, nicht
     umgelenkt, Liste wie oben. Jede Abweichung ist ein Code und bricht ab; nichts wird still repariert.
   - **`halter.json`** vor `StartServices`, wenn sie fehlt: mit `CREATE_NEW` und der Beschreibung beim Anlegen
     (`O:BAD:P(A;;FA;;;BA)(A;;FA;;;SY)(A;;FR;;;<SID wb-halter>)`); eine vorhandene Datei bleibt unverändert, auch bei einem Upgrade. Den
     Inhalt legt der Halter-Vertrag fest (Abschnitt 2.2a, „Startkonfiguration“), nicht der Code der Plattformschicht: genau die
     Startform `{"fassung":1,"konten":{},"rollen":{},"ziele":{},"server":{},"kids":{}}` (Entscheid des Orchestrators, 02.12.2026, zu
     Halter-Vertrag OPEN 45, Weg (a)). Mit ihr besteht der Halter Schritt 2, legt keine Pipe an, bedient niemanden und schreibt die Zeile
     `halter.unkonfiguriert` (Halter-Vertrag, Abschnitt 2.2a, „Startform“); `wb pruefen` meldet das rot mit `pruef.halter_unkonfiguriert`.
     alt: „Bis der Halter die Startform annimmt, endet er damit in Schritt 2 mit 78 (Halter-Vertrag, OPEN 45).“ alt: „Dort ist er offen: Der Entscheid verlangt eine Datei ohne Konten, der Halter verlangt unter Windows mindestens ein Konto“.
   - **Die Stelle** (Entscheid des Vertragsinhabers, 05.12.2026): `--einrichten` (mit und ohne `--erst`) legt vor `StartServices`
     an, nur wenn es fehlt, und überschreibt nie: den Ordner `%ProgramData%\agent-workbench\stelle` mit
     `O:BAD:P(A;;FA;;;BA)(A;;FA;;;SY)(A;;0x1200ad;;;<SID wb-stelle>)`, darin `stelle.json` in der Startform (Vertrag `stelle`, 16.4)
     und `einstellungen.json` in der Vorgabeform, beide mit `O:BAD:P(A;;FA;;;BA)(A;;FA;;;SY)(A;;FR;;;<SID wb-stelle>)` beim Anlegen.
     Eine angelegte Datei oder ein angelegter Ordner mit anderer Liste ist 70 (`stelle_liste`, `stelle_json_liste`,
     `stelle_einstellungen_liste`); ein vorhandener Ordner anderer Liste ist 71 ohne `--erst`. `--entfernen --alles` (eigene Ebene)
     und `--entfernen --rollback` (eigene Marke) nehmen `stelle.json` und `einstellungen.json` (der Rollback nur in Startform und
     Vorgabeform), dann die Datenordner der Stelle über denselben Löschweg wie die des Halters mit dem Ereignis 299 und den
     Ordnernummern 4 (`protokoll`), 5 (`personen`) und 6 (`geheim`), dann `stelle\`, nur eigen und leer. `--entfernen` allein
     lässt alles der Stelle stehen. Die MSI trägt die Ereignisquelle `wb-stelle` mit den Werten von `wb-halter` ein (Punkt 5).
   - **Der Dienstteil des Modellwegs** (Entscheid des decision 2026-12-08, Option 1). `--einrichten` prüft vor dem ersten
     Ordner, dass `wb-modellweg` eingetragen ist; sonst endet es mit 71 `dienst_wb-modellweg`. Es legt `halter\` mit
     `O:BAD:P(A;;FA;;;BA)(A;;FA;;;SY)(A;;0x1200ad;;;<SID wb-halter>)(A;;0x1200a9;;;<SID wb-modellweg>)` an. `halter.json` erhält
     `O:BAD:P(A;;FA;;;BA)(A;;FA;;;SY)(A;;FR;;;<SID wb-halter>)(A;;FR;;;<SID wb-modellweg>)`. Eine vorhandene Datei oder ein
     vorhandener Ordner mit anderer Liste ist 71, auch mit der alten Liste mit dem Halter allein (`halter_liste`,
     `halter_json_liste`; kein Update-Pfad, OPEN 55). `--entfernen --alles` und `--entfernen --rollback` nehmen die neue und die
     alte Liste als eigen. alt: der Halter als einziger Leser.
   - **Rahmenwerte** jedes Dienstes des Rahmens nach Antwort 1.

   **Dienstrahmen des Halters gemessen** (VM, 03.12.2026; Halter-Vertrag, Abschnitt 2.2a, „Dienstlauf“, Stand): `SERVICE_RUNNING` nach
   Schritt 4, Stop-Ereignis, Wiederanlauf nach einem Absturz und die Ereigniszeile sind am echten Dienst grün; die MSI startet `wb-halter`
   bei der Installation (`Start="install"`, Ereignis 163, Punkt 1). Die Sperre wegen des Dienstrahmens entfällt (OPEN 44). alt: „**Nicht
   auslieferbar, solange der Halter keinen Dienstrahmen hat** (`SERVICE_RUNNING`, Stop-Ereignis, Wiederanlauf, Ereigniszeile; Entscheid
   des Orchestrators, 02.12.2026; OPEN 44). Stand: Der Dienstrahmen des Halters ist gebaut, nicht gemessen (Halter-Vertrag, Abschnitt
   2.2a, „Dienstrahmen“); die MSI startet `wb-halter` wieder bei der Installation (Punkt 1). Diese Zeile entfällt erst, wenn die Messung
   des Halters am echten Dienst in der Windows-VM grün ist.“ alt: „Bis dahin startet die MSI `wb-halter` bei der Installation nicht
   (Punkt 1).“

   **Die MSI ist nicht installierbar, bis `--einrichten` gemergt ist.** `wb-plattform` endet heute bei jedem Argument mit 64
   (`rust/crates/plattform/src/lib.rs`, `programm`); eine MSI aus dieser Quelle bricht deshalb bei jeder Installation ab (hergeleitet).
   alt: „Argumente, Exitcodes und Wirkung des Unterbefehls werden mit ihm festgelegt; dieser Nachtrag verlangt nur: kein weiteres
   Argument, Exit 0 bei Erfolg, idempotent.“ Neu: `--erst` ist das eine weitere Argument; idempotent ist nur der Aufruf ohne `--erst`.
4. **`LocalDumps`.** Je Schlüssel von `localdumps.txt` (auch `extern`) ein Wert `<RegistryValue Root="HKLM"
   Key="SOFTWARE\Microsoft\Windows\Windows Error Reporting\LocalDumps\<schluessel>" Name="DumpCount" Type="integer" Value="0"/>`, alle in
   einer eigenen Komponente unter dem Produktordner (Schlüssel der GUID `registry:localdumps`). `wxs` und `msi-tor` lesen die Liste und
   prüfen sie vorher wie `lieferliste`; ein Schlüssel außerhalb der Form oder doppelt ergibt in `wxs_text` `wxs_localdumps`.
5. **Ereignisquellen** `wb-halter`, `wb-plattform`, `wb-helfer`, `wb-stelle` und `wb-modellweg` (`EREIGNISQUELLEN`; `wb-modellweg`:
   Vertrag `modellweg`, 17a.10, Punkt 3, „Ereignisse“, mit denselben Werten wie `wb-halter`, alt: ohne `wb-modellweg`; `wb-helfer`: Entscheid des
   Orchestrators, 04.12.2026, weil der Admin-Helfer Ereignisse dieser Quelle schreibt; `wb-stelle`: Vertrag `stelle`, Abschnitt 16.8,
   „Ereignisprotokoll“, Entscheid des Vertragsinhabers, 05.12.2026, mit denselben Werten wie `wb-halter`; alt: ohne `wb-stelle`;
   älter: nur `wb-halter` und `wb-plattform`): je ein Wert `<RegistryValue Root="HKLM"
   Key="SYSTEM\CurrentControlSet\Services\EventLog\Application\<name>" Name="TypesSupported" Type="integer" Value="7"/>`, alle in
   einer eigenen Komponente (`registry:ereignisquellen`, Schlüsselpfad `TypesSupported` von `wb-halter`). Der Schlüssel trägt die Quelle
   im Protokoll „Application“ ein; `util:EventSource` aus der Erweiterung Util entfällt.

   **`EventMessageFile` auf eine Meldungsdatei des Systems** (Entscheid des Orchestrators, 04.12.2026, Kandidat D). Je Quelle
   zusätzlich ein Wert `<RegistryValue Root="HKLM" Key="SYSTEM\CurrentControlSet\Services\EventLog\Application\<name>"
   Name="EventMessageFile" Type="expandable" Value="%SystemRoot%\Microsoft.NET\Framework64\v4.0.30319\EventLogMessages.dll"/>` in
   derselben Komponente (`EREIGNIS_MELDUNGSDATEI`). Die Datei gehört zu Windows und meldet je ID nur `%1`. Jedes Ereignis jeder
   Quelle trägt seine Zeile als erste Einfügung (alt: „beider Quellen“); die Einrichtung schreibt dafür die feste Zeile ihrer ID aus der Meldungstabelle
   (`einrichten::ereignis_zeile`), mit denselben Datenbytes. Das Tabellentor nimmt genau diesen Wert an (`#%` und der Pfad); ein
   Programm des Pakets, ein anderer Pfad oder `REG_SZ` ist eine fremde Zeile (`msi_registry`), Fehlen oder Doppelung
   `msi_ereignisquelle`.

   Gemessen am 04.12.2026 in der Windows-VM:
   - Block D (Bau mit Kandidat D, frischer Klon, nur dieser Teil): Die Datei liegt im Grundabbild (799264 Byte, Fassung
     4.8.9221.0). In allen 16 gelesenen Sätzen ist die angezeigte Meldung gleich der ersten Einfügung, für 200 und 299 von
     `wb-plattform` und für ein Ereignis von `wb-halter`. Der Dienst EventLog stand bei Installation, `/x` und `/x PURGE=1` durchgehend
     auf `Running` mit derselben Prozess-ID (383 Proben alle 100 ms). `/x PURGE=1` nach frischer Installation endete mit 0, mit 299,
     299 und 200 Modus 5, und die Ebene war weg. Das Upgrade endete dort mit 1603 aus einem anderen Fehler (Teil B1b, „Upgrade
     entfernt das alte Produkt zuletzt“).
   - Block B25 (Bau aus development mit Kandidat D und dem späten Entfernen, frischer Klon ohne vorher vorhandene C-Laufzeit): Nach
     jedem der drei Upgrades tragen beide Quellen den Wert als `ExpandString` und `TypesSupported` 7, und jede gelesene Meldung ist
     gleich der ersten Einfügung. Die drei Ereignisse von `/x PURGE=1` sind nach dem folgenden Upgrade noch lesbar. EventLog stand in
     allen neun Aufrufen von `msiexec` auf `Running` mit derselben Prozess-ID.

   **Nie eine Datei des Pakets.** Gemessen am 04.12.2026 in der Windows-VM (Block B23), mit `EventMessageFile` auf dem Programm der
   Quelle:
   - Während `WbEntfernenAlles`, `WbEntfernen` und `WbEinrichten` im Upgrade stand der Dienst EventLog auf `Stopped`. Jedes Ereignis
     scheiterte mit Win32 1722, und `--entfernen --alles` endete mit 70 im Schritt `halter_geheim_ereignis`.
   - Während `WbEinrichtenErst` lief der Dienst EventLog, und die Ereignisse entstanden.
   - Das Protokoll von `msiexec` meldet beim Entfernen „RESTART MANAGER: Failed while restarting applications. Error: 352“.

   Hergeleitet: Der Dienst EventLog hält das Programm, dessen Meldungstabelle er geladen hat. Der Restart Manager findet die Datei
   belegt und stoppt den Dienst.

   alt (04.12.2026, Option A): „**Kein `EventMessageFile`** (Entscheid des Orchestrators, 04.12.2026). … Ohne `EventMessageFile` zeigt
   die Ereignisanzeige zu jedem Ereignis den Hinweis, die Beschreibung fehle, und daneben die eingefügten Zeichenketten. OPEN 41
   bleibt offen. Das Tor wertet ein `EventMessageFile` als fremde Zeile.“

   alt (03.12.2026): „und, wenn das Programm der Quelle im Bau liegt (`EREIGNIS_MELDUNGEN`: `lib/wb-halter.exe`,
   `bin/wb-plattform.exe`), ein Wert `Name="EventMessageFile" Type="expandable" Value="[#<Datei-ID des Programms>]"` … Die
   Meldungstabelle liegt als Ressource im Programm (OPEN 41); die Anzeige zeigt damit die Zeile des Ereignisses statt des Hinweises, die
   Beschreibung fehle (hergeleitet, in der VM zu messen). Die ID der Zeile `EventMessageFile` in der Tabelle `Registry` bildet
   `registry_id` aus Schlüssel und Name, die der übrigen Werte bleibt die ihres Schlüssels.“ Älter: „je ein Wert … `TypesSupported` … in einer eigenen Komponente (`registry:ereignisquellen`).
   … Ohne `EventMessageFile` zeigt die Ereignisanzeige zu jedem Ereignis den Hinweis, die Beschreibung fehle, und daneben die
   eingefügten Zeichenketten (hergeleitet). Entschieden (Antwort 6): vorerst kein `EventMessageFile`; die Meldungstabelle als Ressource
   im eigenen Programm kommt vor der ersten Auslieferung an die Firma (OPEN 41).“
6. **64 Bit.** Der Bau ruft `wix build -arch x64`; jede Komponente ist damit 64 Bit (Attribut 256), und die Werte landen nicht unter
   `WOW6432Node` (hergeleitet). Das Tor prüft das Bit an jeder Komponente mit einem Wert (`msi_registry`).
7. **Tor** (Codes in der Tabelle des Tabellentors): `msi_dienst`, `msi_dienst_konto`, `msi_custom_action`, `msi_wix_binary`, `msi_localdumps`,
   `msi_ereignisquelle`, `msi_registry` sind Positivlisten mit genau den Zeilen dieses Nachtrags; jede andere Zeile ist rot. `ServiceInstall`,
   `ServiceControl`, `CustomAction`, `Binary` und `MsiServiceConfig*` dürfen fehlen (dann leer), `Registry` und `InstallExecuteSequence` nicht.
   Ob der Windows Installer `Dependencies` mit einem `[~]` am Ende schreibt, ist nicht gemessen; das Tor vergleicht die Namen zwischen den
   Trennern. Ob das Merge Module Zeilen in `Registry` bringt, ist nicht gemessen; eine solche Zeile ist rot und wird im Klon gemessen.

**Antworten des Orchestrators, 02.12.2026** (Herkunft: Entscheid des Orchestrators, 02.12.2026, zu den Fragen unten; eingearbeitet in
die Punkte oben):

1. Die Rahmenwerte setzt `wb-plattform.exe --einrichten`, nicht `ServiceConfig`. Der Dienst liest seine Werte beim Start weiter selbst
   zurück (`dienstrahmen`).
2. Die Ebene entsteht per Custom Action mit `--erst`: atomar `CreateDirectoryW` mit der Beschreibung beim Anlegen, nie nachträglich;
   `ERROR_ALREADY_EXISTS` ergibt 73 und Abbruch; `lauf\`, `halter\` und `admin\` darunter ebenso. `AppSearch` und `LaunchCondition`
   bleiben als frühe Prüfung zusätzlich. Ohne `--erst` (Upgrade, Reparatur) prüft der Unterbefehl die vorhandene Ebene nur (Besitzer
   `SYSTEM` oder die Administratoren, nicht umgelenkt, Liste wie im Vertrag); jede Abweichung ist ein Code und Abbruch, kein stilles
   Reparieren.
3. `wb-plattform` startet `auto`, nicht `demand` (`demand` bräuchte für die Person das Recht `SERVICE_START` an einem Dienst unter
   `SYSTEM` oder einen Auslöser).
4. `halter.json` legt `--einrichten` vor `StartServices` an: mit `CREATE_NEW` und der Beschreibung beim Anlegen (`O:BA`, `P`, `BA` `FA`,
   `SY` `FA`, Dienst-SID von `wb-halter` `FR`). Der Inhalt ist die kleinste Konfiguration, die der Halter-Vertrag erlaubt und die
   niemanden bedient (keine Konten, keine Ziele), fail closed. Eine vorhandene Datei bleibt unverändert, auch bei einem Upgrade. Den
   Inhalt legt der Halter-Vertrag fest, nicht der Code der Plattformschicht. Später entschieden (Entscheid des Orchestrators,
   02.12.2026): die Startform nach Weg (a) aus Halter-Vertrag OPEN 45.
5. `wb-modellweg` kommt erst mit seiner Zeile in der Positivliste in `DIENSTE`. Erledigt am 08.12.2026: Zeile `dienst` in der
   Positivliste, Eintrag in `DIENSTE` mit `--dienstteil` (Teil B3, Punkt 1).
6. `EventMessageFile` auf die Meldungsdatei des Systems (Entscheid des Orchestrators, 04.12.2026, Kandidat D; Nachtrag B3, Punkt 5).
   alt (04.12.2026, Option A): „Kein `EventMessageFile` (Entscheid des Orchestrators, 04.12.2026; Grund in Nachtrag B3, Punkt 5).
   OPEN 41 bleibt offen und eine Sperre der Auslieferung.“ Davor: „Vorerst kein `EventMessageFile`. Die Meldungstabelle als
   Ressource im eigenen Programm kommt vor der ersten Auslieferung an die Firma (OPEN 41).“

Bis `--einrichten` gemergt ist, ist die MSI nicht installierbar. Der Rollback der angelegten Ordner gehört zu B4 und ist vor der
Auslieferung Pflicht (OPEN 42).

**Fragen dieses Nachtrags** (je mit Empfehlung; Herkunft der Antworten oben):

1. Rahmenwerte über `--einrichten` (gebaut) oder über `ServiceConfig` des Kerns? Empfehlung: `--einrichten`, weil nur dieser Weg gemessen ist.
   Der SID-Typ `unrestricted` der Startform (`sc.exe sidtype`) hat keine Rahmenfunktion; Vorschlag: `--einrichten` setzt ihn mit.
2. Ebene per Custom Action: Eine Custom Action vom Typ 18 läuft erst nach `InstallFiles`, `CreateFolders` davor. Solange `CreateFolder` die
   Ebene anlegt, fände eine Prüfung auf `ERROR_ALREADY_EXISTS` bei jeder Erstinstallation die Ebene vor. Empfehlung: Mit dem Unterbefehl
   entfallen `CreateFolder` und `PermissionEx` der Ebene und von `lauf\`; eine zweite Zeile `--einrichten --erst` (Bedingung `NOT Installed
   AND NOT WIX_UPGRADE_DETECTED`) legt Ebene, `lauf\`, `halter\` und `admin\` mit ihren Listen an und bricht bei `ERROR_ALREADY_EXISTS` ab;
   `msi_lauf` verlangt dann keine Zeile in `CreateFolder` unter `CommonAppDataFolder`. Bis dahin ist `--einrichten` idempotent.
3. `wb-plattform` mit `demand` (gebaut, Startform) oder `auto`? Die Prüfung `wfp` verlangt einen laufenden Dienst; einen Dienst mit
   `demand` startet nach einem Neustart niemand. Empfehlung: `auto`.
4. Start des Halters bei der Installation: Mit `Wait="yes"` bricht die Installation ab, wenn der Halter mit 78 endet (kein gültiges
   `halter.json`, Konto `NT SERVICE\wb-modellweg` unbekannt). Empfehlung: `--einrichten` legt `halter.json` an, bevor `StartServices` läuft.
   Erledigt: Das Konto `NT SERVICE\wb-modellweg` ist nach `InstallServices` bekannt; `--einrichten` läuft danach.
5. Dienstteil des Modellwegs: Empfehlung: Zeile `dienst` seines Programms in der Positivliste, sobald es gebaut ist, dann der Eintrag in
   `DIENSTE` mit `wb-halter` als Abhängigkeit. Beantwortet und gebaut am 08.12.2026 (Antwort 5).
6. `EventMessageFile`: Empfehlung: vorerst keine; später eine Meldungstabelle als Ressource im eigenen Programm, keine Bibliothek von .NET.

Fälle und Gegenproben: `rust/paket/test_bau.py`, Klasse `MsiBau`: `test_wxs_services_run_under_their_virtual_accounts_with_control`,
`test_wxs_service_dependency_comes_from_the_table_of_services`, `test_wxs_a_service_needs_its_entry_and_its_art`,
`test_wxs_custom_action_einrichten_runs_deferred_as_system_between_the_services` (beide Aktionen, beide Bedingungen als Formel;
Gegenprobe: ohne `bin/wb-plattform.exe` keine Aktion), `test_wxs_has_nothing_below_programdata`, `test_tor_red_cases` (`msi_lauf`:
`CreateFolder` unter `%ProgramData%`, ein Ordner dort, eine Datei dort, eine eigene Liste, ein zweites `CreateFolder` im Produktordner,
eine zweite Liste mit anderer SDDL; `msi_ordnerrechte`: Liste fehlt, Tabelle fehlt, beide Tabellen fehlen, andere SDDL, SDDL ohne `P`,
Bedingung, Liste auf einem Unterordner, Komponente mit Bedingung, dieselbe Liste zweimal; Gegenprobe in
`test_tor_green_on_the_tables_of_the_build`: die Zeilen des Merge Modules in beiden Tabellen zählen nicht; alt: „`CreateFolder` und
`MsiLockPermissionsEx` leer oder fehlend sind grün“), `test_wxs_product_folder_gets_its_protected_list`,
`test_wxs_localdumps_and_event_sources_are_64_bit_registry_values_of_hklm`, `test_wxs_command_takes_the_keys_of_localdumps_txt`
(Gegenprobe: `node.exe extern` und eine fehlende Liste ergeben 65) und `test_tor_positive_lists_of_part_b3` (je Positivliste rote Fälle und
die grünen Tabellen des Baus als Gegenprobe). Die Tabellen der Tests folgen der Form, die WiX aus der Quelldatei schreiben würde; ob WiX sie
so schreibt, misst erst der Lauf im Klon.

#### Start des Kern-Dienstes bei der Anmeldung (Nachtrag 16.12.2026; Entscheid des Orchestrators, 16.12.2026)

Der Kern-Dienst `bin\wb-dienst.exe` ist kein Dienst der MSI; er läuft je Person unter ihrem Konto. Die MSI trägt seinen Start bei der
Anmeldung über die Tabelle `Registry` ein, ohne eigene Aktion:

| Wurzel | Schlüssel | Name | Typ | Wert |
|---|---|---|---|---|
| `HKLM` | `SOFTWARE\Microsoft\Windows\CurrentVersion\Run` | `agent-workbench-dienst` | `REG_SZ` | `"[#<Datei bin/wb-dienst.exe>]" --startdatei-der-person` |

- Der Wert nennt das Programm im Produktordner in Anführungszeichen (`Program Files` hat ein Leerzeichen) und genau ein festes
  Argument. Der Dienst bildet daraus selbst den Pfad `<ProgramData>\agent-workbench\lauf\<eigene SID>\kern.json` (die SID in der Form
  von `ConvertSidToStringSidW`, großes `S`); die Datei schreibt `wb laufordner anlegen` (Schritt 6g). Den Teil im Dienst baut die
  Dienstseite.
- Unter `HKLM` schreiben nur Administratoren und `SYSTEM` (hergeleitet aus den Standardrechten von `HKLM\SOFTWARE`, nicht gemessen);
  die Person ändert weder den Wert noch das Programm (Liste des Produktordners, `ORDNER_RECHTE`). Ein Wert unter `HKCU` wäre in der
  Hand der Person und ist rot.
- Den Socket-Ordner legt der Dienst selbst an; das App-Fenster startet keinen Dienst.

#### Version des Pakets in der Registry (Nachtrag 16.12.2026; Entscheid des Orchestrators, 16.12.2026)

| Wurzel | Schlüssel | Name | Typ | Wert |
|---|---|---|---|---|
| `HKLM` | `SOFTWARE\agent-workbench` | `Version` | `REG_SZ` | `[ProductVersion]` der MSI |

- Die MSI schreibt den Wert über die Tabelle `Registry`, ohne eigene Aktion, in einer eigenen 64-Bit-Komponente im Produktordner. Beim
  Entfernen geht er mit der Komponente. `wb pruefen` liest ihn als Paketstand; den Leser baut die Prüfseite.
- Das Paket setzt keine eigene Liste. Der Schlüssel erbt die Liste von `HKLM\SOFTWARE`: Benutzer lesen, nur Administratoren und
  `SYSTEM` schreiben (hergeleitet aus den Standardrechten von Windows, im Repo nicht belegt). **OPEN:** Liste in der VM messen. Ist ein
  Schreibrecht für Benutzer darin, meldet der Leser `nicht_pruefbar`.
- Gebaut in `rust/paket/bau.py` (`VERSION_*`, Komponente `registry:version`). Das Tabellentor verlangt genau diese Zeile unter `HKLM` und
  meldet jede Abweichung als `msi_version`: fehlt, unter `HKCU`, eine feste Fassung statt `[ProductVersion]`, ein anderer Schlüssel,
  doppelt. Fälle in `test_bau.py` (`MsiBau`).
- Gebaut in `rust/paket/bau.py` (`ANMELDUNG_*`, `anmeldung_wert`, Komponente `registry:anmeldung` im Produktordner, nur wenn
  `bin/wb-dienst.exe` im Baum liegt). Das Tabellentor (`registry_pruefen`) verlangt genau diese Zeile unter `HKLM` und meldet jede
  Abweichung als `msi_anmeldung`: fehlt, unter `HKCU`, unter `RunOnce`, ein anderes Programm, ohne Argument, doppelt. Fälle in
  `test_bau.py` (`MsiBau`).
- **OPEN (Nachtrag 16.12.2026):** Endet der Dienst (Absturz oder Ende), gibt es keinen Dienst und keinen lokalen Weg bis zur nächsten
  Anmeldung der Person. Kein Wiederanlauf ist gebaut; das Fenster meldet den fehlenden Dienst mit Code.
- **Länge unter Windows (Entscheid des Orchestrators, 16.12.2026):** Die Grenze von 100 Byte für `<socket.ordner>/<kanal>.sock` gilt
  unter Windows nicht; der Dienst prüft dort nur die Länge des Pipe-Namens. `wb` prüft `dienst.sock` und die Sockets der Sitzungen
  (längster Profilname 37 Byte, `wb.profil_lang`, Schritt 6g). alt: „`wb` prüft nur noch `dienst.sock` (längster Profilname 44 Byte,
  Schritt 6g).“ alt: „OPEN: Die Grenze von 100 Byte für `<socket.ordner>/<kanal>.sock` (DI-L11 Punkt 1) gilt auch unter Windows,
  obwohl der lokale Weg dort eine Named Pipe ist. Mit `socket.ordner` `/Users/<name>/AppData/Local/agent-workbench/dienst` und einem
  Kanal mit 33 Zeichen passt ein Profilname bis 17 Zeichen; ab 18 endet `wb laufordner anlegen` mit `wb.ort_fremd`. Empfehlung: Die
  Dienstseite prüft unter Windows statt dieser Länge die Länge des Pipe-Namens; dann entfällt die Prüfung in `wb`.“

### Rollback der Erstinstallation (Teil B4, Nachtrag 03.12.2026)

Herkunft: Entscheid des Orchestrators, 03.12.2026 (OPEN 42 ist vor jedem MSI an Dritte Pflicht). Gebaut sind der reine Teil in
`rust/crates/plattform/src/einrichten.rs`, die Datei-Funktion im Windows-Teil (`rust/crates/plattform/src/sys/einrichten_windows.rs`,
`datei_entfernen`) und die zwei Zeilen der MSI in `rust/paket/bau.py`. Keine MSI mit diesen Zeilen ist gebaut, WiX lief nicht, und der
Windows-Teil ist am Mac nicht übersetzt; jede Angabe zum Verhalten des Windows Installer ist hergeleitet.

1. **Warum der Wächter bei `halter.json` nicht reicht.** `--erst` legt `halter.json` gleich nach den vier Ordnern an (Plattform-Vertrag,
   Nachtrag „Einrichtung durch den Installer“, Punkt 3.8). Scheitert die Installation nach `halter.json`, also an den Rahmenwerten, an der
   Filter-Engine oder nach `--erst` (etwa bei `StartServices`), bliebe mit dem alten Wächter alles stehen: Die Ebene bliebe, und jede
   neue Erstinstallation bräche an `LaunchCondition` ab. Scheitert sie vorher, fehlt die Datei, und der alte Rollback nahm jeden eigenen
   leeren Ordner, auch den einer Ebene, die `--erst` mit 73 vorfand. Eine Installation ohne `halter.json` (die Datei von Hand gelöscht)
   war nicht gedeckt. alt: „Besteht `halter\halter.json`, entfernt `--rollback` nichts.“
2. **Form: eine Marke des Laufs.** `--erst` legt gleich nach der Ebene den Ordner `%ProgramData%\agent-workbench\erst-offen` an, mit der
   Liste `O:BAG:SYD:P(A;;FA;;;SY)(A;;FA;;;BA)` beim Anlegen (`einrichten::MARKE`, `MARKE_SDDL`). Nur Administratoren und `SYSTEM` schreiben
   in die Ebene; ein Ordner dieses Besitzers und dieser Liste kommt darum nur von `--erst` oder von einem Administrator. `--einrichten`
   ohne `--erst` entfernt die eigene leere Marke am Ende seines Laufs; eine fremde, nicht leere oder umgelenkte Marke ist 71 mit dem
   Schritt `marke`. `--entfernen` nimmt eine eigene Marke vor der Ebene. Begründung der Form: Ein Vergleich der Ordner mit der Soll-Liste
   unterscheidet eine frische, gescheiterte Erstinstallation nicht von einer bestehenden, die noch in der Startform ist; beide haben
   dieselben Ordner, Listen und dieselbe `halter.json`. Unterscheiden kann nur, was sich beim Erfolg ändert. Den Erfolg sieht im Windows
   Installer nur eine Commit-Aktion. Eine Kennung des Laufs, die Rückwärts- und Vorwärtsaktion teilen, gibt die MSI ohne Bibliothek in
   `Binary` nicht her. Ein neuer Aufruf entfällt: Die Commit-Aktion ruft `--einrichten`, das die Marke ohnehin entfernt.
3. **Zwei neue Zeilen der MSI** (`EINRICHTEN_AKTIONEN`), beide auf `bin/wb-plattform.exe`, ohne Impersonation, mit der Bedingung von
   `--erst` (`NOT Installed AND NOT WIX_UPGRADE_DETECTED`):

   | Aktion | `ExeCommand` | `Execute`, `Return` | Typ | Folge |
   |---|---|---|---|---|
   | `WbEinrichtenErstZurueck` | `--entfernen --rollback` | `rollback`, `ignore` | 3410 = 18 + 0x40 + 0x100 + 0x400 + 0x800 | `After="InstallServices"`, direkt vor `WbEinrichtenErst` |
   | `WbEinrichtenErstFertig` | `--einrichten` | `commit`, `ignore` | 3666 = 18 + 0x40 + 0x200 + 0x400 + 0x800 | direkt nach `WbEinrichtenErst`, vor `WbEinrichten` |

   Folge: `InstallServices` < `WbEinrichtenErstZurueck` < `WbEinrichtenErst` < `WbEinrichtenErstFertig` < `WbEinrichtenZurueck` <
   `WbEinrichten` < `WbEinrichtenFertig` < `StartServices`. Die Zeilen `WbEinrichtenZurueck` und `WbEinrichtenFertig` stehen um
   `WbEinrichten`, mit dessen Bedingung; sie gehören zur Leserliste (Nachtrag „Upgrade von einer Fassung mit geerbter Liste“, Absatz
   „Leserliste von `halter\` und `halter.json`“). alt: „Folge: `InstallServices` < `WbEinrichtenErstZurueck` < `WbEinrichtenErst` <
   `WbEinrichtenErstFertig` < `WbEinrichten` < `StartServices`.“
   Der Windows Installer schreibt eine Rückwärtsaktion ins Skript, wenn er ihre Stelle erreicht, und führt sie nur aus, wenn die
   Installation danach scheitert, auch an `WbEinrichtenErst` selbst. Er rollt in umgekehrter Folge zurück: Die Rückwärtsaktion läuft nach
   dem Stoppen der Dienste und vor ihrem Löschen. Die Commit-Aktion läuft nur, wenn das Skript ohne Fehler endete (hergeleitet aus der
   Dokumentation des Windows Installer, nicht gemessen). Beide werten den Exitcode nicht aus (0x40): Ein Rollback und ein Commit können
   die Installation nicht mehr anhalten; den Code nennen Zeile und Ereignis von `wb-plattform` (Kennung 200 plus Code, Modus 4 für den
   Rollback und 1 für den Commit). Der Rollback braucht keinen neuen Modus; Modus 5 kommt mit `--entfernen --alles` (Nachtrag „Entfernen
   und `PURGE=1`“). Bei einem Update, einer Reparatur und beim Entfernen gilt die Bedingung nicht; dort plant die MSI keine der beiden
   Zeilen. alt: „Ein neuer Modus entsteht nicht; `ereignisdaten` bleibt unverändert.“
4. **Wirkung von `--entfernen --rollback`** (`einrichten::ausfuehren`, `zurueckrollen`). Es liest nur, was auf der Platte steht:
   - Die Ebene wird wie in Punkt 3.7 des Plattform-Vertrags geprüft. Fehlt sie, hat sie einen anderen Besitzer oder gibt ihre Liste
     anderen das Löschen, bleibt alles. Eine Umlenkung ist 71 mit dem Schritt `ebene_entfernen`.
   - Ohne eigene Marke geht nur eine eigene, leere Ebene (ein Lauf, der zwischen Ebene und Marke endete). Eine bestehende Installation
     hat keine Marke mehr, und ihre Ebene ist nie leer; sie bleibt unverändert. Eine umgelenkte Marke ist 71 mit `rollback_marke`.
   - Mit eigener Marke stammt die Ebene aus einem Lauf von `--erst`, der nicht durchging. Zuerst geht `halter.json`, aber nur mit der
     Liste aus Punkt 5 des Plattform-Vertrags und genau der Startform als Inhalt. Eine Datei mit anderer Liste oder anderem Inhalt hält
     alles fest. Danach gehen in einem eigenen `halter\` (Liste aus Punkt 5 des Plattform-Vertrags) `halter\geheim\` und
     `halter\protokoll\` samt Inhalt (OPEN 42 a, Punkt 5c), je nur mit der Liste, die `winsys::eigen_anlegen` dem Halter gibt
     (`O:<halter>D:P(A;OICI;FA;;;<halter>)`), und nur wenn jeder Eintrag darin dem Konto des Halters gehört. Gelöscht wird mit
     `System::baum_pruefen` und `System::baum_loeschen` (alt: `System::baum_entfernen`; dazwischen das Ereignis 299, Nachtrag
     „Entfernen und `PURGE=1`“, Punkt 7): ohne einem Reparse-Punkt zu folgen, jeder Eintrag relativ zum gehaltenen Griff seines Ordners geöffnet,
     alles geprüft, bevor das Erste geht (Plattform-Vertrag, Punkt 9). Ein Ordner mit anderer Liste oder mit einem Eintrag eines anderen
     Besitzers bleibt ganz, und mit ihm `halter\`; ein umgelenkter Ordner ist 71 mit dem Schritt `halter_geheim_entfernen` oder
     `halter_protokoll_entfernen`. `halter\modellwahl\` entsteht erst beim ersten Schreiben und bleibt. Dann gehen `admin\`, `lauf\` und
     `halter\`, je nur eigen und leer, und erst wenn alle drei weg sind, die Marke und die Ebene. Bleibt ein Ordner, bleiben Marke und
     Ebene; ein zweiter Rollback setzt fort. alt: ohne `halter\geheim\` und `halter\protokoll\`.
5. **Grenzen.** (a) Läuft die Commit-Aktion nicht oder scheitert sie, bleibt die Marke in einer bestehenden Installation, bis
   `--einrichten` bei einem Update oder einer Reparatur sie entfernt. Ob der Windows Installer Commit-Aktionen bei abgeschaltetem Rollback
   (`DISABLEROLLBACK`) ausführt, ist nicht gemessen; abgeschaltet läuft auch keine Rückwärtsaktion. Ein Rollback gegen eine solche
   Installation nähme nur eine in der Startform: Eine konfigurierte `halter.json` hält alles fest. Erreichbar wäre das nur über einen
   Aufruf als `SYSTEM` oder eine Ebene, die zwischen `AppSearch` und `--erst` entsteht, also nur für Administratoren. (b) Scheitert
   `--erst` beim Anlegen der Marke, bleibt eine leere eigene Ebene; die Rückwärtsaktion entfernt sie. (c) **Nicht gedeckt: ein Abbruch,
   nachdem `wb-halter` lief.** Der Halter legt auch in der Startform bei Schritt 3 `halter\geheim\` und `halter\protokoll\` (die Kette)
   an (Halter-Vertrag, Tabelle der Ordner unter Windows). Scheitert die Installation, nachdem `StartServices` den Halter gestartet hat
   (etwa weil `wb-plattform` nicht startet), war `halter\` nicht leer. **Geschlossen am 03.12.2026** (Entscheid des Orchestrators,
   OPEN 42 a: „Bei eigener Marke darf der Rollback halter\geheim\ und halter\protokoll\ samt Inhalt loeschen, ohne Reparse-Punkten zu
   folgen, nur innerhalb der eigenen Ebene. Grund: die Marke belegt, dass die Installation nie durchging, die Daten stammen also aus diesem
   Lauf.“): Der Rollback nimmt beide samt Inhalt (Punkt 4), danach `halter\`, die Marke und die Ebene. Halter-Vertrag, W8, ist
   nachgezogen. alt: „Der Rollback nimmt dann `halter.json`, `admin\` und `lauf\`, aber `halter\`, die Marke und die Ebene bleiben, und die
   nächste Erstinstallation bricht an `LaunchCondition` ab (hergeleitet). Die Kette löscht nach dem Halter-Vertrag (W8) nur das
   ausdrückliche Entfernen aller Daten; ob der Rollback eines offenen Laufs sie löschen darf, ist eine offene Entscheidung (OPEN 42).“
6. **`msiexec /x` und `PURGE=1`.** Geschlossen am 03.12.2026 (OPEN 42 b); die Regel steht im folgenden Nachtrag „Entfernen und
   `PURGE=1` (Teil B4, OPEN 42 b)“. alt, der Befund vor dem Entscheid (geprüft am Code, 03.12.2026): „Die MSI plant beim Entfernen keine Aktion von `wb-plattform`:
   `ServiceControl` stoppt und löscht die Dienste, der Windows Installer entfernt die Dateien des Produktordners und die Werte von
   `Registry`. Die Ebene mit `halter.json`, `lauf\`, `halter\` und `admin\` bleibt nach `msiexec /x` vollständig stehen; danach bricht jede
   neue Erstinstallation an `LaunchCondition` ab. Eine Eigenschaft `PURGE` kennt die MSI nicht. `--entfernen` löscht `halter.json` nie und
   ließe darum `halter\` und die Ebene stehen. Offen bleibt das Verhalten nach dem Entscheid des Orchestrators, 01.12.2026, Punkt 5: welche
   Aktion `msiexec /x` ruft, was `PURGE=1` zusätzlich löscht (`halter.json`, `geheim\`, `protokoll\`, `lauf\<SID>\`) und wie sich das mit
   dem Upgrade verträgt (`RemoveExistingProducts` entfernt bei einem Upgrade das alte Produkt). Teil B4 ändert daran nichts.“
7. **Fälle.** Rein, am Mac grün (`cargo test -p plattform`, 03.12.2026): in `rust/crates/plattform/src/einrichten/tests.rs`
   `rollback_nimmt_alles_was_ein_offener_lauf_von_erst_anlegte`, `rollback_nach_einem_abbruch_mitten_in_erst`,
   `rollback_nimmt_einer_bestehenden_installation_nichts` (Installation nach dem Commit, nach einem Update oder einer Reparatur,
   benutzt, mit 73 vorgefunden, ohne `halter.json`), `rollback_fremde_marke_und_fremde_ebene` (fremde Marke, Ebene eines Standardkontos,
   Umlenkung), `rollback_behaelt_was_nicht_von_diesem_lauf_ist`, `einrichten_ohne_erst_nimmt_die_marke`, `entfernen_nimmt_auch_die_marke`;
   in `rust/paket/test_bau.py`, Klasse `MsiBau`: `test_wxs_custom_action_einrichten_runs_deferred_as_system_between_the_services` (vier
   Zeilen, Typen, Folge, Bedingung von `--erst`) und `test_tor_positive_lists_of_part_b3` (rote Fälle `zurueck …` und `fertig …`). Unter
   Windows gemessen (unten): `datei_entfernen_nur_eigen_und_mit_dem_inhalt` im Windows-Teil (alt: „Unter Windows, nicht gelaufen:
   `datei_entfernen_nur_eigen_und_mit_dem_inhalt` im Windows-Teil.“). Gemessen im Abnahmeblock des Pilots
   am 04.12.2026 in der Windows-VM: Eine Erstinstallation, die nach `WbEinrichtenErst` und vor `StartServices` abbricht (Abbruch
   über eine Transformation des Prüfaufbaus), endet mit 1603 und den Ereignissen 200 Modus 2 und 200 Modus 4; danach gibt es keine
   Ebene, keinen Programmordner, keinen Dienst und keine Quelle, und die nächste Erstinstallation endet mit 0. alt: „In der VM offen:
   eine Erstinstallation, die nach `--erst` abbricht, danach keine Ebene, danach eine neue Erstinstallation, die durchgeht.“
   Nachtrag OPEN 42 a (03.12.2026), rein,
   am Mac grün: `rollback_nimmt_die_daten_eines_halters_der_schon_lief`, `rollback_ohne_marke_laesst_die_daten_des_halters`,
   `rollback_folgt_keinem_verweis_in_den_daten`, `rollback_behaelt_fremde_daten_des_halters`,
   `rollback_fehler_beim_loeschen_der_daten`. Gemessen am 04.12.2026 in der Windows-VM (eigener frischer Klon, Bau aus development,
   Abbruch über eine Transformation des Prüfaufbaus nach `StartServices` und vor `InstallFinalize`, nur bei der Erstinstallation):
   - Abbruch, nachdem `wb-halter` lief (Dienst `Running`, erstes Ereignis von `wb-halter` da). Der Halter legt `halter\geheim\` und
     `halter\protokoll\` leer an; der Prüfaufbau legt vor dem Abbruch in beide je eine Datei mit dem Besitzer des Halters. Ergebnis:
     rc 1603, die Ereignisse 200 Modus 2, 299 (1 Eintrag, geheim, Modus 4), 299 (1 Eintrag, protokoll, Modus 4) und 200 Modus 4;
     danach keine Ebene, kein `halter\`, kein Programmordner, kein Dienst, keine Quelle, kein LocalDumps, keine C-Laufzeit; die
     nächste Erstinstallation endet mit 0, und `/x PURGE=1` danach mit 0, 299, 299 und 200 Modus 5.
   - Derselbe Abbruch mit einer Junction in `halter\geheim\` (Besitzer des Halters) auf einen Ordner außerhalb der Ebene: rc 1603, 299
     mit 2 Einträgen für `geheim`; die Junction ist weg, der Zielordner und seine Datei sind mit gleichem sha256 unverändert.
   - Unter Windows als Administrator gelaufen und grün: `baum_entfernen_nimmt_alles_unter_einer_eigenen_wurzel`,
     `baum_entfernen_folgt_keiner_junction`, `baum_entfernen_nimmt_nichts_wenn_ein_eintrag_nicht_zu_oeffnen_ist`.
   - In allen sechs Aufrufen von `msiexec` lief EventLog mit derselben Prozess-ID, und kein Protokoll enthielt `Error: 352`.
   - Gemessen am 04.12.2026 in der Windows-VM: `datei_entfernen_nur_eigen_und_mit_dem_inhalt` als Administrator grün, rc 0, 1 Test.
   alt: „Unter Windows nicht gelaufen bleibt `datei_entfernen_nur_eigen_und_mit_dem_inhalt` (oben).“ Davor: „unter Windows, nicht gelaufen:
   `baum_entfernen_nimmt_alles_unter_einer_eigenen_wurzel`, `baum_entfernen_folgt_keiner_junction`,
   `baum_entfernen_nimmt_nichts_wenn_ein_eintrag_nicht_zu_oeffnen_ist`. In der VM offen: eine Erstinstallation, die abbricht, nachdem
   `wb-halter` lief; danach keine Ebene.“

### Liste des Produktordners (Nachtrag 05.12.2026)

Befund (VM, gemessen 05.12.2026, Fall W2): Mit frei gewähltem `INSTALLFOLDER` (`C:\WbAnders`) erbt der Produktordner die Liste des
Laufwerks. Authenticated Users haben dann Ändern (`0x1301bf`) auf den Ordner und auf die Programme darin. Unter `ProgramFiles64Folder`
tritt das nicht auf (Fall W1). Weil Programme des Ordners als Dienste laufen, ist das hergeleitet eine Rechteausweitung bis SYSTEM.

Entscheid des Orchestrators (05.12.2026): Die MSI setzt auf `INSTALLFOLDER` immer eine geschützte Liste wie Program Files, auch im
Standardordner: `O:BAG:SYD:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;0x1200a9;;;BU)(A;OICI;0x1200a9;;;OW)`. SYSTEM und Administratoren haben vollen Zugriff, Nutzer
lesen und führen aus; die Einträge gelten vererbt für Unterordner und Dateien, von oben erbt der Ordner nichts (`P`). Besitzer sind die
Administratoren, Gruppe SYSTEM, wie bei der Ebene unter `%ProgramData%`. `OW` (OWNER RIGHTS) hat nur Lesen und Ausführen; damit verliert
der Besitzer eines Objekts darunter seine impliziten Rechte READ_CONTROL und WRITE_DAC (Entscheid des Orchestrators, 05.12.2026, OPEN
05.12.b Punkte 2 und 3). alt: `D:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;0x1200a9;;;BU)`, ohne Besitzer und Gruppe.

Nachtrag 11.12.2026 (Entscheid des Orchestrators, 11.12.2026, Weg (a)): Die Liste trägt zusätzlich die beiden Einträge, die Windows für
`C:\Program Files` vorgibt, `(A;OICI;0x1200a9;;;AC)` (ALL APPLICATION PACKAGES) und `(A;OICI;0x1200a9;;;S-1-15-2-2)` (ALL RESTRICTED
APPLICATION PACKAGES), beide Lesen und Ausführen, vererbt wie die anderen. Die Liste lautet damit
`O:BAG:SYD:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;0x1200a9;;;BU)(A;OICI;0x1200a9;;;OW)(A;OICI;0x1200a9;;;AC)(A;OICI;0x1200a9;;;S-1-15-2-2)`. Grund: Ein eingeschlossener Lauf (AppContainer) führt die Programme
des Produktordners aus, ohne dass Schritt 6d des Starters dort einen Eintrag je Projekt setzt; als Person darf er das nicht (`P` nimmt den
Eintrag von `C:\Program Files` weg, `OW` das implizite WRITE_DAC). Jede AppContainer-App des Rechners kann die Programme damit lesen
und ausführen, wie jede App unter `C:\Program Files`; Daten liegen nicht im Produktordner. `wb-ordner.exe` prüft dieselbe Liste
(`ORDNER_RECHTE` in `rust/crates/plattform/src/ordnerpruefung.rs`); ein Upgrade von einer Fassung mit der Liste ohne diese Einträge
setzt sie mit `--angleichen` neu (Fall `angleichen_gibt_einer_alten_installation_die_neue_liste`). alt: `O:BAG:SYD:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;0x1200a9;;;BU)(A;OICI;0x1200a9;;;OW)`. Keine `LaunchCondition` auf `ProgramFiles64Folder`: Administratoren einer Firma dürfen einen eigenen Pfad wählen.

Form: eine Komponente `ordnerrechte:installfolder` (GUID wie jede Komponente aus ihrem Schlüssel) direkt in `INSTALLFOLDER`, ohne Datei,
mit `CreateFolder` und `PermissionEx` (Kern von WiX 5, Tabelle `MsiLockPermissionsEx`). Die Aktion `CreateFolders` (3700) setzt die Liste
vor `InstallFiles` (4000). Das Tor (`msi_ordnerrechte`, `msi_lauf`) erlaubt genau diese eine Zeile; jede andere eigene Zeile bleibt rot, die
Regel für `%ProgramData%` (Entscheid 02.12.2026, Punkt 2) bleibt unberührt.

Prüfung in der VM (vor Auslieferung): W1 (Standardordner), W2 (eigener Ordner) und ein vorher angelegter eigener Ordner mit
der Liste des Laufwerks zeigen nach der Installation die SDDL oben auf dem Ordner (`icacls`, `Get-Acl`), und `lib\`, die Programme darin
und `bin\` sind für Users und Authenticated Users nicht schreibbar.

OPEN 05.12.a ist beantwortet (Messung in der Windows-VM, 08.12.2026): Windows Installer überträgt die Liste nicht. Den Fall regelt der
Nachtrag „Upgrade von einer Fassung mit geerbter Liste“ unten. alt: „OPEN 05.12.a: Ob Windows Installer die Liste beim Setzen auf
vorhandene Unterordner und Dateien überträgt, ist nicht gemessen. Betroffen sind ein vorher angelegter Ordner mit Inhalt und ein Upgrade
einer früheren Fassung mit eigenem Ordner. Erst die VM-Fälle oben messen es.“
**Vorhandener Produktordner: Abbruch der Erstinstallation** (Entscheid des Orchestrators, 05.12.2026, OPEN 05.12.b Punkte 1 und 4).
Besteht `INSTALLFOLDER` bei einer Erstinstallation schon, leer oder nicht, bricht die MSI ab. Grund (hergeleitet, nicht gemessen): Wer den
Ordner vorher anlegt, bleibt sein Besitzer; ein Besitzer kann die Liste später zurücksetzen, auch bei einem leeren Ordner. Ein vorher
angelegter Ordner kann außerdem Dateien enthalten, die nicht aus der MSI stammen (etwa eine DLL neben einem Programm); die Liste entfernt
sie nicht. Erstinstallation heißt: weder das eigene Produkt (`Installed`) noch eine ältere Fassung (`WIX_UPGRADE_DETECTED`, aus dem
`UpgradeCode`); Upgrade und Reparatur sind ausgenommen. Nur Standardaktionen: zwei `DirectorySearch` in `AppSearch`, bevor
`CostFinalize` die Ordner auflöst, `OrdnerEigenSuche` mit dem Pfad `[INSTALLFOLDER]` (nur gültig, wenn `INSTALLFOLDER` auf der
Befehlszeile steht) und `OrdnerStandardSuche` mit `[ProgramFiles64Folder]agent-workbench`, dazu
`<Launch Condition="Installed OR WIX_UPGRADE_DETECTED OR NOT ((INSTALLFOLDER AND ORDNER_EIGEN_VORHANDEN) OR (NOT INSTALLFOLDER AND
ORDNER_STANDARD_VORHANDEN))" Message="…"/>`. Der Satz (ASCII, ohne Pfad einer Maschine): „Der Programmordner besteht schon:
[INSTALLFOLDER] (ohne INSTALLFOLDER auf der Befehlszeile: [ProgramFiles64Folder]agent-workbench). Wer einen Ordner vor der Installation
anlegt, bleibt sein Besitzer und koennte seine Rechte spaeter aendern; deshalb installiert das Paket nur in einen Ordner, den es selbst
anlegt. Ein Administrator prueft den Inhalt, entfernt den Ordner und installiert dann neu, oder waehlt mit INSTALLFOLDER=<Pfad> einen
Ordner, der noch nicht besteht.“ Gate-Code `msi_ordner_vorhanden`; Fälle in `test_bau.py`:
`test_wxs_first_installation_stops_on_an_existing_product_folder`, `test_condition_of_the_existing_product_folder` (Erstinstallation mit
Standardordner und mit eigenem Ordner bricht ab, Upgrade und Reparatur laufen, ohne `INSTALLFOLDER` zählt die Suche von `[INSTALLFOLDER]`
nicht) und die Rotfälle in `test_tor_red_cases`.

**Kein Schalter für einen vorhandenen Ordner** (Entscheid des Orchestrators, 05.12.2026): Ein vorher beschriebener Ordner kann zu Code
als SYSTEM führen, bevor eine Prüfung greift (eine DLL in `bin\`, eine nicht ersetzte Datei, ein vorher geöffneter Griff). Ein vorhandener
`INSTALLFOLDER` bricht die Erstinstallation deshalb immer ab. Das Rennfenster zwischen der Suche und dem Anlegen schließt das Programm
`wb-ordner` (Nachtrag unten). alt: „Schalter `WB_VORHANDENER_ORDNER=1` (Punkt 2): noch nicht gebaut. […] Bis er steht, bricht jeder
vorhandene Ordner ab (fail closed; Entscheid des Orchestrators, 05.12.2026).“

#### Das Programm `wb-ordner` (Nachtrag zur Liste des Produktordners, 05.12.2026)

Entscheid des Orchestrators (05.12.2026): Der Schalter `WB_VORHANDENER_ORDNER` wird nicht gebaut. Ein vorhandenes `INSTALLFOLDER` bricht
jede Erstinstallation ab; der Absatz „Schalter … noch nicht gebaut“ oben ist damit ersetzt. Statt eines Modus von `wb-plattform.exe`
legt ein eigenes kleines Programm den Ordner an und prüft das Ergebnis.

**Kein Programm aus dem Produktordner.** Keine Custom Action dafür ist Typ 18 (ein installiertes Programm). Grund (hergeleitet): Ein
Programm im Produktordner lädt eine Bibliothek, die keine KnownDLL ist, zuerst aus seinem eigenen Ordner; wer den Ordner vorher beschreibt,
liegt so im Prozess eines Dienstes unter SYSTEM. `wb-ordner.exe` (Crate `plattform`, `src/bin/wb-ordner.rs`, Modul `ordnerpruefung`)
liegt deshalb in der Tabelle `Binary` (Name `WbOrdner`, einzige erlaubte Zeile: `BINARY_ERLAUBT`, Z12) und läuft als Typ 2 (EXE aus
`Binary`). Windows Installer schreibt es zum Lauf in einen eigenen temporären Ordner, nicht in den Produktordner.

**Bau.** Eigener Aufruf, nur dieses Programm, statische C-Laufzeit, eigener Zielordner:
`RUSTFLAGS="-C target-feature=+crt-static" CARGO_TARGET_DIR=<eigener Ordner> cargo build --locked --release --target
x86_64-pc-windows-msvc -p plattform --bin wb-ordner` (im Kreuzbau über `cargo-xwin build` mit denselben Angaben). Ausgabe:
`<eigener Ordner>/x86_64-pc-windows-msvc/release/wb-ordner.exe`. `bau.py msi` nimmt die Datei mit der Pflichtoption
`--ordnerprogramm <pfad>` und gibt sie WiX als `-d OrdnerProgramm=<pfad>`. Vor WiX prüft `ordnerprogramm_pruefen` die Datei (fail
closed, Exit 65):

| Code | Bedeutung |
|---|---|
| `ordner_pe_form` | die Datei fehlt oder ist keine lesbare PE32+-Datei, auch ein optionaler Kopf, der vor `DllCharacteristics` endet (wie `crt_pe_form`) |
| `ordner_import` | ein Import oder verzögerter Import außerhalb der festen Liste `ORDNER_PROGRAMM_IMPORTE` (`advapi32.dll`, `api-ms-win-core-synch-l1-2-0.dll`, `kernel32.dll`, `ntdll.dll`; Vergleich in Kleinbuchstaben, wortgleich, ohne Muster), auch eine DLL der C-Laufzeit oder ein anderes API-Set |
| `ordner_ladeflag` | `DependentLoadFlags` ist nicht `0x800` (Abschnitt „Prüfung der Regel“) |
| `crt_ohne_dynamic_base`, `crt_ohne_nx_compat`, `crt_ohne_high_entropy_va` | `DllCharacteristics` ohne das Kennzeichen; dieselbe Tabelle `PE_MERKMALE` und dieselben Codes wie `bau.py crt`, je Kennzeichen ein Code. Detail: der Wert des Felds (neu, Entscheid des Orchestrators, 08.12.2026) |
| `attrappe_im_programm` | die Kennung der Attrappe steht im Programm (Nachtrag „Keine Attrappe im Lieferbau“) |

Die Liste der Importe ist am msvc-Bau mit `llvm-objdump -p` gemessen (05.12.2026): `ADVAPI32.dll`, `KERNEL32.dll`, `ntdll.dll` und
`api-ms-win-core-synch-l1-2-0.dll` (`WaitOnAddress`, `WakeByAddressAll`). Eine DLL außerhalb der KnownDLLs ist ein Befund an den
Orchestrator, nie eine stille Erweiterung der Liste. Einzige Ausnahme (Entscheid des Orchestrators, 05.12.2026, eine Lockerung):
`api-ms-win-core-synch-l1-2-0.dll`, nur dieser Name, kein Muster `api-ms-win-*`. Grund: Namen von API-Sets sind virtuell. Der Lader löst
sie über das ApiSetSchema auf (hier zu `kernelbase.dll`, einer KnownDLL) und sucht sie nicht im Ordner des Programms (hergeleitet aus der
Windows-Dokumentation zu API-Sets). Die Rust-Standardbibliothek braucht daraus `WaitOnAddress` und `WakeByAddressAll`. VM-Fall 10 prüft
das; zeigt er einen Zugriff, fällt die Ausnahme (dann ein Programm ohne std). alt: nur `advapi32.dll`, `kernel32.dll`, `ntdll.dll`.

**Vier Custom Actions**, je deferred als SYSTEM (`Impersonate="no"`). Drei laufen nur bei der Erstinstallation (`NOT Installed AND NOT
WIX_UPGRADE_DETECTED`, dieselbe Bedingung wie `--einrichten --erst`), `WbOrdnerAngleichen` nur beim Upgrade (`NOT Installed AND
WIX_UPGRADE_DETECTED`; Nachtrag „Upgrade von einer Fassung mit geerbter Liste“ unten). Die Reparatur und das Entfernen laufen ohne alle
vier. alt: „Drei Custom Actions […] nur bei der Erstinstallation […]; Upgrade und Reparatur laufen ohne sie“.

| Aktion | Ziel | Typ | Ort in `InstallExecuteSequence` |
|---|---|---|---|
| `WbOrdnerAnlegen` | `--anlegen "[INSTALLFOLDER]\"` | 3074 (2 + 0x400 + 0x800, Rückgabe geprüft) | direkt vor `WbOrdnerAnlegenZurueck` |
| `WbOrdnerAnlegenZurueck` | `--zurueck "[INSTALLFOLDER]\"` | 3394 (2 + 0x40 + 0x100 + 0x400 + 0x800, Rollback, Rückgabe nicht geprüft) | direkt vor `CreateFolders` |
| `WbOrdnerAngleichen` | `--angleichen "[INSTALLFOLDER]\" <sha256>` | 3074 | direkt nach `InstallFiles` |
| `WbOrdnerPruefen` | `--pruefen "[INSTALLFOLDER]\"` | 3074 | direkt nach `WbOrdnerAngleichen` (alt: `After="InstallFiles"`), vor `WbVorstartGate` (dieses `After="WbOrdnerPruefen"`; alt: `After="InstallFiles"`) |

`<sha256>` ist die sha256 der `manifest.json` der Stufe dieses Baus, 64 Hexziffern in Kleinbuchstaben, als eigenes Argument
(`bau.py`: `manifest_sha256`, `ordner_angleichen`; `wxs` und `msi` lesen sie aus `<stufe>/manifest.json`, fehlt die Datei: Exit 65
`paket.manifest_fehlt`; eine andere Form: `paket.wxs_manifest_sha256`).

Tor (`msi-tor`): Code `msi_ordner_aktion`, wenn `Binary` nicht genau eine Zeile `WbOrdner` hat oder die Folge `InstallInitialize` <
`WbOrdnerAnlegen` < `WbOrdnerAnlegenZurueck` < `CreateFolders` und `InstallFiles` < `WbOrdnerAngleichen` < `WbOrdnerPruefen` <
(`WbVorstartGate`, wenn sein Programm im Baum liegt) < `InstallFinalize` nicht je einmal mit ihrer Bedingung steht
(`WbOrdnerAngleichen` die des Upgrades, die anderen die der Erstinstallation). Die vier Zeilen in `CustomAction` (Quelle `WbOrdner`,
Ziel und Typ wie oben; `WbOrdnerAngleichen` mit genau der sha256 der `manifest.json` der Stufe, die `msi-tor` liest) gehören zur
Positivliste von `msi_custom_action`, bei jedem Bau. Der Code `msi_wix_binary` gilt weiter für jeden anderen Namen in `Binary`.

**Entscheid A: der Ordner als Argument, kein Typ 51** (angenommen vom Orchestrator, 05.12.2026). Windows Installer formatiert die
Spalte `Target` einer deferred Aktion beim Schreiben des Skripts (hergeleitet); `"[INSTALLFOLDER]\"` behält den abschließenden `\` der
Eigenschaft und schließt das Anführungszeichen (zwei `\` vor `"` sind nach den Regeln von `CommandLineToArgvW` ein `\`). Grund: Ein
EXE liest `CustomActionData` nie; eine Zeile Typ 51 wäre eine weitere Zeile ohne Wirkung. VM-Fall „Argument kommt an“.

**Entscheid: Anlegen über Griffe vom Laufwerk an** (angenommen vom Orchestrator, 05.12.2026). `--anlegen` öffnet die Wurzel des
Laufwerks und jede Stufe darunter relativ zum Griff der vorigen (`NtCreateFile` mit `RootDirectory`, ohne Folgen eines Umleitungspunkts,
ohne `FILE_SHARE_DELETE`), bis höchstens 32 Stufen. Jeder Elternordner muss ein Ordner ohne Umleitungspunkt sein, als Besitzer SYSTEM,
die Administratoren oder TrustedInstaller haben und darf keinem anderen SID als SYSTEM, Administratoren, OWNER RIGHTS oder
TrustedInstaller in einem nicht nur vererbenden Eintrag `DELETE`, `WRITE_DAC`, `WRITE_OWNER`, `FILE_DELETE_CHILD` oder `GENERIC_ALL`
geben. Dann legt es `INSTALLFOLDER` relativ zum festgehaltenen Elterngriff mit `FILE_CREATE` und dem Deskriptor `ORDNER_RECHTE` an,
atomar mit der Liste. Grund: Zwischen Prüfung und Anlegen kann niemand einen Elternordner tauschen, solange die Griffe offen sind; ein
Elternordner, den ein Nutzer ändern darf, erlaubt den Tausch trotzdem. VM-Fall „Elternordner mit fremdem Besitzer bricht ab“.

**Fehlender Elternordner: Abbruch mit Meldung.** `wb-ordner` legt nie einen Elternordner an (er bekäme keine Liste). Fehlt einer, endet
`--anlegen` mit 71 `ordner.eltern_fehlt` und die Installation bricht ab. Besteht `INSTALLFOLDER` schon, endet es mit 73 `ordner.besteht`
(auch wenn ein anderer ihn zwischen `AppSearch` und `CreateFolders` angelegt hat).

**Rollback nur für den eigenen Ordner.** Die Rollback-Aktion steht nach `WbOrdnerAnlegen`, nicht davor. Windows Installer nimmt eine
Rollback-Aktion in das Rollback-Skript auf, wenn das Skript sie erreicht (hergeleitet). Endet `--anlegen` mit einem Fehler (etwa 73
`ordner.besteht`), steht `--zurueck` also nicht im Rollback-Skript und entfernt keinen Ordner, den `--anlegen` nicht angelegt hat.
Scheitert `--anlegen` nach dem Anlegen noch in derselben Aktion (Rückprüfung: Attribute, Umleitungspunkt, Art, Liste, oder ein
gescheiterter Aufruf dabei), steht die Rollback-Aktion noch nicht im Skript. Dann entfernt `--anlegen` den eben angelegten, leeren Ordner
vor seinem Fehler selbst, über den gehaltenen Griff (`FILE_DISPOSITION_INFO`, Griff mit `DELETE` aus dem Anlegen), nie über einen Pfad;
scheitert dieses Entfernen, bleibt der erste Fehler der Fehler. Nach bestandener Rückprüfung gibt es keinen Fehlerweg mehr, die Griffe
werden nur geschlossen. Testfall: `anlegen_liest_den_neuen_ordner_zurueck` in `ordnerpruefung/tests.rs`. `--zurueck` entfernt den
Ordner zusätzlich nur, wenn er leer ist und genau `ORDNER_RECHTE` trägt (Besitzer, Gruppe, geschützte Liste); fehlt er, endet es ohne
Änderung. Grund: Ein Rollback darf keinen fremden Ordner löschen. VM-Fall 7 misst die Aufnahme in das Rollback-Skript.

**Prüfung des Ergebnisses.** `--pruefen` öffnet den Ordner wie `--anlegen` (Elternordner geprüft) und prüft: der Ordner selbst trägt
genau `ORDNER_RECHTE`, also Besitzer die Administratoren (`BA`), Gruppe SYSTEM (`SY`) und die geschützte Liste (Besitzer SYSTEM oder eine
andere Gruppe ist `besitzer` oder `gruppe`; die Lesung fragt Besitzer, Gruppe und Liste ab; Entscheid O:BAG:SY,
05.12.2026); jeder Eintrag darunter hat als Besitzer SYSTEM oder die Administratoren, keine geschützte Liste und nur geerbte Einträge
(Ordner `OICI`, Dateien ohne Flags); kein Eintrag ist ein Umleitungspunkt oder hat mehr als einen Verweis; jede Datei außer
`manifest.json` steht im Manifest, hat dessen Größe und `sha256` (eigene Umsetzung nach FIPS 180-4, keine neue Abhängigkeit); jede Datei
des Manifests ist da. Eine Datei (auch `manifest.json`) öffnet es nur mit `FILE_SHARE_READ`: Hält ein anderer einen Schreibgriff, scheitert
das Öffnen und die Installation bricht ab (70 `ordner.oeffnen`); solange der Griff gehalten wird, kann niemand die Datei schreiben, also
ist der gehashte Inhalt der bleibende (Entscheid des Orchestrators, 05.12.2026). Ein leeres oder unlesbares Soll
der Liste ist ein Fehler (`liste`), nie eine leere Liste. Grenzen: höchstens 4096 Einträge, Tiefe 16, Manifest höchstens
1 048 576 Byte. **`WbOrdnerPruefen` prüft das
Ergebnis der MSI; es ist keine Abwehr gegen einen vorher beschriebenen Ordner. Die Abwehr ist der Abbruch bei vorhandenem Ordner.**

**Exitcodes und Meldung.** 0 erfolgreich; 64 unbekannter Aufruf (auch `--angleichen` ohne drittes Argument oder mit einem, das nicht
genau 64 Hexziffern in Kleinbuchstaben sind); 69 nicht Windows; 70 ein Systemaufruf schlug fehl; 71 ein Ordner oder Eintrag ist nicht
wie gefordert; 73 der Ordner besteht schon. Eine Zeile auf stderr: `wb-ordner <modus>: <code> ordner.<ursache> <pfad> (Fehler
<zahl>)`; Pfad nur aus `[A-Za-z0-9._/-]` (anderes als `?`), höchstens 200 Zeichen. Ursachen: `laufwerk`, `weg`, `eltern_umgelenkt`,
`eltern_art`, `eltern_besitzer`, `eltern_liste`, `eltern_fehlt`, `besteht`, `anlegen`, `fehlt`, `art`, `umgelenkt`, `besitzer`, `gruppe`,
`liste`, `zu_viele`, `zusatz`, `verweis`, `hash`, `manifest`, `nicht_leer`, `oeffnen`, `info`, `sddl`, `lesen`, `loeschen`, `setzen`,
`name`. Dazu ein Ereignis der Quelle `wb-plattform` im Protokoll Application, Typ Fehler, ID 200 plus Exitcode, Text ohne Pfad;
bei `--angleichen` mit dem Pfad wie auf stderr (Entscheid des Orchestrators, 08.12.2026: die IT findet so den Eintrag, der das Upgrade
aufhält). Die Meldungsdatei der Quelle (`EventLogMessages.dll`) zeigt den Text als `%1`. Das Protokoll von `msiexec /l*v` nennt bei
einer Aktion vom Typ 2 nur den Exitcode (`returned actual error code 71`), nicht die Zeile auf stderr; Ursache und Pfad stehen nur im
Ereignis.

Fälle: Rust-Tests in `ordnerpruefung/tests.rs` mit einer Attrappe des Systems; `test_bau.py`:
`test_wxs_product_folder_program_runs_from_binary`, `test_program_of_the_product_folder_imports_only_the_fixed_list`,
`test_msi_red_program_of_the_product_folder_stops_before_wix` und die Rotfälle `ordner …` in `test_tor_red_cases`.

VM-Fälle (vor Auslieferung, offen):

1. Argument kommt an: Erstinstallation mit `INSTALLFOLDER=C:\Wb Leer\x`; das Ereignis bzw. der Ordner zeigt den Pfad mit Leerzeichen.
2. Elternordner mit fremdem Besitzer bricht ab: `C:\Fremd` gehört einem Nutzer, `INSTALLFOLDER=C:\Fremd\wb`; Exit 71
   `ordner.eltern_besitzer`, Installation zurückgerollt, `C:\Fremd\wb` besteht nicht.
3. Junction: `C:\J` ist eine Junction auf einen Ordner eines Nutzers, `INSTALLFOLDER=C:\J\wb`; Abbruch mit `ordner.eltern_umgelenkt`.
4. DLL im Zeitfenster: ein Nutzer versucht zwischen `AppSearch` und `CreateFolders` den Ordner mit einer DLL anzulegen; Abbruch mit 73
   `ordner.besteht`, keine Datei des Nutzers im Ordner nach dem Rollback.
5. Fehlender Elternordner: `INSTALLFOLDER=C:\Gibt\Es\Nicht`; Abbruch mit 71 `ordner.eltern_fehlt`.
6. W1 und W2: Standardordner und eigener Ordner tragen nach der Installation `ORDNER_RECHTE`, `WbOrdnerPruefen` endet mit 0.
7. Rollback: Abbruch nach `WbOrdnerAnlegen` (etwa durch einen roten Dienst) entfernt den leeren Ordner; ein Abbruch durch `WbOrdnerAnlegen`
   selbst (73 bei vorhandenem Ordner) läuft `WbOrdnerAnlegenZurueck` nicht (Protokoll `msiexec /l*v`), der vorhandene Ordner bleibt.
8. Reparatur läuft ohne die vier Aktionen; ein Upgrade läuft nur `WbOrdnerAngleichen` (Protokoll `msiexec /l*v`). alt: „Upgrade und
   Reparatur laufen ohne die drei Aktionen“.
9. Gemessen (Windows-VM, 08.12.2026): die Liste wird nicht übertragen. Die Fälle stehen im Nachtrag „Upgrade von einer Fassung mit
   geerbter Liste“. alt: „OPEN 05.12.a bleibt: ob die Liste auf vorhandene Unterordner übertragen wird, misst die VM.“
10. API-Set: Process Monitor zeigt beim Lauf von `WbOrdnerAnlegen` und `WbOrdnerPruefen` keinen Dateizugriff auf
   `api-ms-win-core-synch-l1-2-0.dll` außerhalb von `System32`. Zeigt er einen, fällt die Ausnahme der Importliste (dann ohne std).

#### Upgrade von einer Fassung mit geerbter Liste (Nachtrag 08.12.2026)

Befund (Messung in der Windows-VM, 08.12.2026): Upgrade von 0.1.0 (eigener Ordner `C:\WbAlt`, Liste vom Laufwerk geerbt) auf 0.1.1, rc 0,
die drei Aktionen liefen nicht. Danach trägt der Ordner selbst genau `ORDNER_RECHTE`. `lib` und `bin` tragen aber eine geschützte,
explizite Liste `O:SYG:SYD:P(A;OICIIO;SDGXGWGR;;;AU)(A;;0x1301bf;;;AU)(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;0x1200a9;;;BU)`, und 24
Dateien darin erben `(A;ID;0x1301bf;;;AU)`, darunter `bin\wb-gate.exe`, `lib\wb-halter.exe` und `lib\wb-helfer.exe`. Authenticated
Users können so Programme ändern, die als Dienst laufen (Rechteausweitung).

Mechanismus (hergeleitet aus `bau.py` und der Messung, nicht einzeln gemessen): Die Komponente `ordnerrechte:installfolder` ist beim
Upgrade neu, also setzt `CreateFolders` die Liste aus `MsiLockPermissionsEx` auf den vorhandenen Ordner. Die Kinder trugen bis dahin nur
vom Laufwerk geerbte Einträge. Die neue, geschützte Liste des Ordners erklärt sie nicht mehr; bei der Weitergabe an die Kinder wird ein
Kind, dessen Liste sich nicht aus der des Elternordners ableiten lässt, geschützt, und seine geerbten Einträge werden explizit (Regel von
`ConvertToAutoInheritPrivateObjectSecurity`). Die gemessene Liste von `bin` ist genau die alte, geerbte Liste ohne `ID` und mit `P`; die
Dateien erben danach von `bin`, auch die neuen aus `InstallFiles`. Welche Funktion msi.dll dafür ruft, ist nicht belegt.

Entscheid des Orchestrators (08.12.2026), fail closed: Beim Upgrade setzt `wb-ordner --angleichen` die Liste rekursiv und prüft den
ganzen Baum. Weicht ein Ordner oder eine Datei ab, endet die Aktion mit Fehler und die MSI rollt zurück. Ein Upgrade von einer Fassung
ohne Liste wird nicht abgebrochen; der Update-Weg bleibt.

`WbOrdnerAngleichen` (Typ 3074, direkt nach `InstallFiles`, nur beim Upgrade) läuft so:

1. Weg vom Laufwerk wie `--anlegen` (Elternordner geprüft). Den Produktordner öffnet es relativ zum Elterngriff mit `WRITE_DAC` und
   `WRITE_OWNER`; ein Umleitungspunkt (`umgelenkt`) oder eine Datei (`art`) bricht ab, ein fehlender Ordner ist 71 `fehlt`.
2. Erster Gang über den ganzen Baum, ohne Änderung: Jeder Eintrag hat einen Namen nach `stufe_gut` (sonst `name`), ist in der Liste
   des Ordners und am offenen Griff kein Umleitungspunkt (`umgelenkt`; einer Junction folgt es nie), hat am Griff dieselbe Art wie in der
   Liste (`art`), eine Datei hat genau einen Namen (`verweis`, ein Hardlink), und der Besitzer ist SYSTEM oder die Administratoren
   (`besitzer`). Ein solcher Fehler bricht ab, bevor irgendeine Liste gesetzt ist. Grenzen wie bei `--pruefen`: 4096 Einträge, Tiefe 16.
3. Inhalt vor dem Setzen, nur lesend (Entscheid des Orchestrators, 08.12.2026): dieselbe Prüfung wie Schritt 6, also `manifest.json`
   gegen die sha256 aus dem dritten Argument, dann jede Datei des Manifests mit Größe und sha256. Jede Datei öffnet es wie die anderen
   Gänge relativ zum Griff des Elternordners, ohne einem Umleitungspunkt zu folgen; ein Umleitungspunkt an einem Ordner auf dem Weg oder
   an der Datei ist 71 `umgelenkt` mit dem Pfad dieser Stufe, ein Ordner auf dem Weg, der keiner ist, `art`, eine Datei mit mehr als einem
   Namen `verweis`. Eine Datei des Manifests, die es nicht öffnen, lesen oder hashen kann, bricht ab (70 `oeffnen`, `lesen` oder `hash`);
   es überspringt keine. Die Liste von `manifest.json` prüft dieser Schritt nicht: Sie ist noch die der alten Fassung; die Listen prüft
   Schritt 5. Eine Abweichung endet mit 71 `hash <pfad>` (oder `fehlt`, `art`, `manifest`), bevor irgendeine Liste gesetzt ist.
   Grund: Gemessen entstand nach einem Abbruch in der Inhaltsprüfung nach dem Setzen ein gemischter Baum (unten); die Prüfung davor
   vermeidet ihn für jede Datei, die vor dem Upgrade schon abweicht.
4. Setzen, von oben nach unten: Der Ordner bekommt `ORDNER_RECHTE` (Besitzer, Gruppe, geschützte Liste). Jeder Eintrag darunter bekommt
   nur die geerbten Einträge aus `ORDNER_RECHTE`, `AI`, nicht geschützt, ohne expliziten Eintrag: Ordner
   `D:AI(A;CIOIID;0x1f01ff;;;SY)(A;CIOIID;0x1f01ff;;;BA)(A;CIOIID;0x1200a9;;;BU)(A;CIOIID;0x1200a9;;;OW)(A;CIOIID;0x1200a9;;;AC)(A;CIOIID;0x1200a9;;;S-1-15-2-2)`,
   Datei `D:AI(A;ID;0x1f01ff;;;SY)(A;ID;0x1f01ff;;;BA)(A;ID;0x1200a9;;;BU)(A;ID;0x1200a9;;;OW)(A;ID;0x1200a9;;;AC)(A;ID;0x1200a9;;;S-1-15-2-2)`
   (alt bis 11.12.2026: je ohne die Einträge für `AC` und `S-1-15-2-2`). Jeder Ordner kommt vor seinen Einträgen dran:
   Ab dem gesetzten Ordner kann Authenticated Users darin nichts mehr anlegen, auch keinen Hardlink. Der Aufruf ist
   `SetKernelObjectSecurity` am offenen Griff (Eintrag relativ zum Griff des Elternordners geöffnet, ohne Folgen eines Umleitungspunkts,
   eine Datei ohne Zugriff auf ihre Daten). Art und Zahl der Namen prüft es an diesem Griff direkt vor dem Setzen erneut; ein Hardlink auf
   eine Datei außerhalb bekommt nie eine Liste. Die Besitzer bleiben; scheitert ein Aufruf, ist es 70 `setzen`.
5. Nachprüfung wie `WbOrdnerPruefen`, über den ganzen Baum: der Ordner `ORDNER_RECHTE` (`wurzel_pruefen`), jeder Eintrag darunter
   Besitzer SYSTEM oder Administratoren, keine geschützte Liste, nur die geerbten Einträge (`kind_pruefen`), kein Umleitungspunkt, eine
   Datei mit einem Namen.
6. Inhalt noch einmal, wie Schritt 3, mit der Kette MSI → `manifest.json` → Dateien: `manifest.json` im Ordner hat genau die sha256
   aus dem dritten Argument (sonst 71 `hash manifest.json`), und jede Datei des Manifests ist da (sonst `fehlt`), ist eine Datei (sonst
   `art`) und hat Größe und sha256 des Manifests (sonst `hash`). Dieser Schritt bleibt unverändert nach dem Setzen; er schließt die Lücke
   zwischen Schritt 3 und dem Setzen. Grund (Entscheid des Orchestrators, 08.12.2026): Unter der alten Fassung konnte jeder Nutzer Dateien
   ändern. Windows Installer ersetzt eine geänderte unversionierte Datei und eine versionierte Datei mit höherer Versionsangabe nicht
   (hergeleitet aus den Regeln der Dateiversionen). Einträge, die das Manifest nicht nennt, bleiben erlaubt, wenn Besitzer und Liste
   stimmen: Die Dateien der alten Fassung liegen noch im Ordner, bis `RemoveExistingProducts` (nach `InstallExecute`) sie entfernt.

alt: „1. Weg […] 2. Erster Gang […] 3. Setzen […] 4. Nachprüfung […] 5. Inhalt, mit der Kette MSI → `manifest.json` → Dateien […]“,
also ohne die lesende Inhaltsprüfung vor dem Setzen. Die Reihenfolge Liste vor Hash bleibt (Entscheid des Orchestrators, 08.12.2026):
Schritt 3 kommt nur hinzu, Schritt 6 bleibt, wo er war.

Ein Baum, der schon dem Soll entspricht (jedes spätere Upgrade), läuft ohne Fehler durch und bleibt gleich. Die Schritte 2 und 3 sorgen
dafür, dass ein fremder Eintrag und eine schon vorher abweichende Datei abbrechen, bevor etwas gesetzt ist.

**Gemischter Stand nach einem Abbruch im Nachgang** (Messung in der Windows-VM, 08.12.2026, zwei Läufe gleich; Fassung ohne Schritt 3):
Unter 0.1.0 war `manifest.json` geändert, das Upgrade lief mit `--ersatzweg keiner`. `--angleichen` endete in der Inhaltsprüfung nach
dem Setzen mit 71 `ordner.hash manifest.json`, msiexec mit rc 1603; 0.1.0 blieb installiert. Danach war der Baum gemischt. Der Ordner
selbst trug wieder die vom Laufwerk geerbte Liste (der Rollback der MSI stellt sie zurück). 15 Einträge (`bin`, `lib`, `lizenzen`,
`vorlage`, Unterordner und Dateien darin) trugen die geerbte Liste aus `ORDNER_RECHTE` ohne AU, ableitbar aus dem Elternordner nicht.
13 Dateien (darunter `bin\wb.exe`, `bin\wb-gate.exe`, `lib\wb-halter.exe`, `lizenzen\sbom.cdx.json`) trugen eine geschützte Liste mit
expliziten Einträgen, darunter `(A;;0x1301bf;;;AU)`. AU-Ändern zählte 14 statt 29 vorher. Rechtevergleich je Pfad, vorher gegen
nachher, alle 29 Pfade, je SID die Vereinigung der wirksamen Masken (Einträge ohne `IO`) und der vererbten (`OI`/`CI`): 0 Pfade mit
mehr Rechten für eine SID; 15 Pfade mit weniger (AU verliert `0x1301bf`); 13 Pfade mit gleichen Masken, nur geschützt und explizit;
1 Pfad unverändert (der Ordner). Neu ist auf 15 Pfaden ein Eintrag `OW` (OWNER RIGHTS) mit `0x1200a9`; Besitzer ist dort SYSTEM oder
die Administratoren, die schon `FA` haben, und `OW` nimmt dem Besitzer das stille `WRITE_DAC` (hergeleitet aus der Bedeutung von
OWNER RIGHTS). Der gemischte Stand gibt also niemandem mehr Rechte als der alte; strenger ist er nur zum Teil. Mit Schritt 3 entsteht er
nur noch, wenn das Setzen selbst oder der Nachgang scheitert. Der Rollback schreibt die alten Listen nicht zurück (Entscheid des
Orchestrators, 08.12.2026). Das nächste Upgrade gleicht den Stand an: Die Besitzer bleiben SYSTEM oder die Administratoren, also läuft
Schritt 2 durch, und Schritt 4 setzt jede Liste neu (geprüft in der Attrappe mit den gemessenen Listen,
`angleichen_gleicht_den_gemischten_stand_an`; in der VM nicht gemessen). alt: „Die Listen, die `--angleichen` vor einem Abbruch gesetzt
hat, nimmt der Rollback nicht zurück; sie sind strenger als die alten.“

**Abbruch nach `WbOrdnerAngleichen`** (Messung in der Windows-VM, 08.12.2026, MSI mit der Vorgabe `reinstallmode`): Auch ein
Abbruch nach `WbOrdnerAngleichen` hinterlässt den gemischten Baum. Gemessen: jedes Upgrade von 0.1.0 endete mit rc 1603 an
`WbEinrichten` mit 71, nachdem `WbOrdnerAngleichen` durchgelaufen war (Ereignis 271 `wb-plattform --einrichten oder --entfernen: Ende mit
71, Dienst fehlt, oder ein Ort ist umgelenkt oder nicht wie im Vertrag.`). Grund (hergeleitet aus dem Quelltext): `--einrichten` lehnte
die alte Leserliste von `halter\` und `halter.json` ab (Absatz unten). Nach dem Rollback waren 19 Kinder geschützt, mit expliziter
AU-Liste. Der Rechtevergleich je Pfad zeigte keinen Zuwachs für AU, BU oder andere SIDs; hinzu kam nur `OW` mit Lesen (`0x1200a9`). Der
Rollback schreibt die alten Listen des Produktordners nicht zurück; das nächste Upgrade gleicht sie an (oben). Ein Abbruch in einer
späteren Aktion zählt damit zum Nachgang im Absatz oben. alt: kein Absatz zum Abbruch nach `WbOrdnerAngleichen`.

**Leserliste von `halter\` und `halter.json`** (Entscheid des Orchestrators, 08.12.2026; Vertrag modellweg, OPEN 55): Eine Fassung vor
dem Dienstteil des Modellwegs trägt an beiden Orten die alte Liste, mit dem Halter als einzigem Leser. Der Schritt im Upgrade liegt nach
`WbOrdnerAngleichen`, in `WbEinrichten` (`wb-plattform --einrichten`). Er hebt jeden Ort für sich an, nur bei genau der alten Liste:
erst eine Marke im Level (`leser-halter-offen` beziehungsweise `leser-halter-json-offen`), dann am selben offenen Griff prüfen, die
neue Liste setzen und zurücklesen. Das Ende ist 0 mit dem Schritt `leser_angehoben`. Jede andere Liste bleibt unverändert und ist 71
`halter_liste` beziehungsweise `halter_json_liste`; das Upgrade rollt dann zurück. Zwei Zeilen der MSI stehen um `WbEinrichten`, mit
dessen Bedingung und den Typen aus Teil B4:

| Aktion | `ExeCommand` | `Execute`, `Return` | Typ | Folge |
|---|---|---|---|---|
| `WbEinrichtenZurueck` | `--entfernen --rollback` | `rollback`, `ignore` | 3410 | direkt vor `WbEinrichten`, nach `WbEinrichtenErstFertig` |
| `WbEinrichtenFertig` | `--einrichten` | `commit`, `ignore` | 3666 | direkt nach `WbEinrichten`, vor `StartServices` |

Scheitert das Upgrade an `WbEinrichten` oder danach, setzt `WbEinrichtenZurueck` jeden Ort mit eigener Marke auf die alte Liste zurück,
nur wenn er genau die neue trägt; die Marke geht. Die Fassung, die zurückkommt, findet so ihre Liste wieder. Geht das Upgrade durch,
ruft `WbEinrichtenFertig` noch einmal `--einrichten`; es hebt nichts mehr an und entfernt die Marken. Das ist kein Widerspruch zum
Produktordner: Dort schreibt der Rollback keine alte Liste zurück, hier nimmt die alte Liste nur einen Leser weg. Ohne diese Marken
und ohne `erst-offen` nimmt `--entfernen --rollback` nur eine eigene leere Ebene, bei einem Upgrade also nichts. Fälle:
`rust/crates/plattform/src/einrichten/tests.rs` (`update_hebt_die_alte_leserliste_an`, `update_hebt_nur_den_alten_teil_an`,
`update_mit_abweichender_alter_liste_ist_71`, `der_setzer_prueft_am_griff_und_liest_zurueck`,
`rollback_stellt_die_alte_leserliste_wieder_her`, `rollback_der_leser_nur_mit_eigener_marke_und_neuer_liste`, Gegenprobe
`update_mit_der_alten_leserliste_ohne_setzer_ist_71`); `test_bau.py`: `test_wxs_custom_action_einrichten_runs_deferred_as_system_between_the_services`
und die Rotfälle `leser …` in `test_tor_red_cases`. In der VM nicht gemessen. alt: „`--einrichten` lehnt die alte Leserliste mit 71 ab;
einen Weg zur Ergänzung gibt es noch nicht.“

**Ersatzweg der alten Dateien** (Entscheid des Orchestrators, 08.12.2026, nach der Messung in der Windows-VM): `bau.py wxs`, `bau.py msi`
und `bau.py msi-tor` haben `--ersatzweg reinstallmode|keiner`, Vorgabe `reinstallmode` (`ERSATZWEG_VORGABE`). `reinstallmode` setzt die
Eigenschaft `REINSTALLMODE` auf `amus` (`a`: jede Datei wird ersetzt). `keiner` lässt die Regel des Installers und bleibt nur als
Schalter für Messungen. Das Tor (`msi-tor`) erwartet den Weg des Baus: mit `reinstallmode` genau eine Zeile `REINSTALLMODE` mit `amus`,
mit `keiner` keine; eine andere Zahl von Zeilen, ein anderer Wert oder ein unbekannter Weg ist `msi_ersatzweg`. Grund (gemessen in der
Windows-VM, 08.12.2026): Nur `reinstallmode` ersetzt einen geänderten alten Stand. Mit `reinstallmode` liefen U-ersetzt mit
`bin\wb-gate.exe` und U-manifest mit rc 0, danach trug die Datei die sha256 der Stufe. Mit `keiner` bricht jedes solche Upgrade ab: an
`manifest.json` mit 71 `ordner.hash`, an `bin\wb-gate.exe` schon beim Planen mit Fehler 2753 (Befund 2: `WbVorstartGate` verweist mit
`FileRef` auf diese Datei; der Installer ersetzt sie wegen der höheren Versionsangabe nicht und kann die Aktion nicht planen, rc 1603,
bei der Fassung mit und ohne `WbOrdnerAngleichen`). Ein manipulierter alter Stand bliebe mit `keiner` also dauerhaft stehen.
`RemoveExistingProducts` vor `InstallInitialize` ist kein Weg: diese Folge scheiterte mit 0xC0000135 (Abschnitt MSI-Bau,
`UPGRADE_FOLGE`). Fail closed gilt mit beiden Wegen. alt: „Vorgabe `keiner` […] offen bis zur VM-Messung“; das Tor meldete nur einen
anderen Wert als `amus`.

**Fremder Besitzer: Abbruch** (Entscheid des Orchestrators, 08.12.2026). `wb-ordner` übernimmt eine fremde Datei nicht, setzt keinen
Besitz um und löscht nichts. Unter einer Fassung mit geerbter Liste konnte jeder angemeldete Nutzer im Produktordner Dateien anlegen und
so das Upgrade aufhalten. Ereignis 271 nennt dann Ursache und Pfad, etwa `wb-ordner --angleichen: 71 ordner.besitzer lib/fremd.txt
(Fehler 0)`.

Fälle: Rust-Tests in `ordnerpruefung/tests.rs` (`angleichen_macht_den_baum_nach_dem_upgrade_gleich`,
`angleichen_ist_bei_einem_gleichen_baum_ohne_fehler`, `angleichen_aendert_nichts_bei_einem_fremden_eintrag`,
`angleichen_prueft_das_ergebnis`, `angleichen_prueft_den_inhalt_gegen_die_msi`, `angleichen_bricht_bei_jedem_gescheiterten_aufruf_ab`,
`angleichen_wird_mit_ordner_und_sha256_aufgerufen`, `das_ereignis_von_angleichen_nennt_den_pfad`,
`angleichen_prueft_den_inhalt_vor_jedem_setzen` (Abweichung in Schritt 3: kein Aufruf von `setzen`, jede Liste wie vorher, je Pfad
geprüft), `angleichen_liest_vor_dem_setzen_und_danach_noch_einmal` (Reihenfolge der Aufrufe in der Attrappe),
`angleichen_prueft_den_inhalt_auch_nach_dem_setzen`, `eine_datei_des_manifests_wird_am_griff_geprueft`,
`der_inhalt_wird_vor_dem_setzen_auch_bei_alter_liste_gelesen`, `angleichen_gleicht_den_gemischten_stand_an`); `test_bau.py`:
`test_conditions_of_the_actions_of_the_product_folder`, `test_wxs_angleichen_takes_the_sha256_of_the_manifest_and_the_way_to_replace`,
`test_tor_angleichen_with_the_sha256_of_the_staged_manifest`, `test_tor_ersatzweg_of_the_build`, `test_msi_tor_command` und die
Rotfälle `angleichen …` und `anderer ersatzweg` in `test_tor_red_cases`.

VM-Fälle „Upgrade von einer Fassung mit geerbter Liste“ (vor Auslieferung; U-neu, U-gegen, U-abbruch und W1 gemessen grün in der
Windows-VM, 08.12.2026, an der Fassung ohne Schritt 3; die Fälle mit Schritt 3 und der neuen Vorgabe sind offen). Ausgang jeweils:
0.1.0 nach `C:\WbAlt`, Liste vom Laufwerk geerbt, dann Upgrade mit `msiexec /i <neu> /l*v`:

- U-neu: rc 0. Im Protokoll lief `WbOrdnerAngleichen`; `WbOrdnerAnlegen`, `WbOrdnerAnlegenZurueck` und `WbOrdnerPruefen` liefen nicht.
  Der Ordner trägt `O:BAG:SYD:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;0x1200a9;;;BU)(A;OICI;0x1200a9;;;OW)` (Reihenfolge und `AI`
  ohne Belang). Jeder Unterordner trägt nur `(A;OICIID;FA;;;SY)(A;OICIID;FA;;;BA)(A;OICIID;0x1200a9;;;BU)(A;OICIID;0x1200a9;;;OW)`, ohne
  `P`; jede Datei nur `(A;ID;FA;;;SY)(A;ID;FA;;;BA)(A;ID;0x1200a9;;;BU)(A;ID;0x1200a9;;;OW)`. Kein Eintrag im Baum nennt AU, auch
  `bin\wb-gate.exe` und `lib\wb-helfer.exe` nicht. Gemessen an der Liste vor dem 11.12.2026; ab dann tragen Ordner, Unterordner und
  Dateien zusätzlich die Einträge für `AC` und `S-1-15-2-2` (`OICI`, `OICIID`, `ID`; offen für die VM).
- U-gegen: dasselbe mit der Fassung ohne `WbOrdnerAngleichen`: AU-Ändern wie im Befund.
- U-abbruch: vor dem Upgrade als Administrator `mklink /J C:\WbAlt\lib\j C:\NutzerZielU` (im Ziel `marke.txt`). Erwartet: Exitcode 71,
  Ereignis 271 mit `wb-ordner --angleichen: 71 ordner.umgelenkt lib/j (Fehler 0)`, msiexec rc 1603, 0.1.0 bleibt installiert, Junction,
  Ziel und dessen Liste unverändert, die Listen unter `C:\WbAlt` unverändert. Zweiter Fall: eine Datei `lib\fremd.txt`, als Nutzer ohne
  Administratorrecht angelegt: 71, Ereignis `… 71 ordner.besitzer lib/fremd.txt (Fehler 0)`, rc 1603.
- U-ersetzt: unter 0.1.0 eine Programmdatei des Manifests an Ort und Stelle ändern, mit höherer Versionsangabe, je einmal
  `bin\wb-gate.exe` (eine Aktion verweist mit `FileRef` darauf) und `bin\wb.exe` (keine Aktion). Mit der Vorgabe `reinstallmode`:
  rc 0, danach die Datei der MSI (sha256 wie im Manifest), 0 Einträge mit AU-Ändern. Gegenprobe mit `--ersatzweg keiner`: rc 1603; an
  `bin\wb-gate.exe` Fehler 2753 beim Planen (gemessen an der Fassung ohne Schritt 3), an `bin\wb.exe` Ereignis `… 71 ordner.hash
  bin/wb.exe (Fehler 0)`; 0.1.0 bleibt, die Listen unter `C:\WbAlt` wie vor dem Upgrade (Vergleich je Pfad `geaendert=0`).
- U-manifest: unter 0.1.0 `manifest.json` ändern. Mit der Vorgabe `reinstallmode`: rc 0 und danach die `manifest.json` der MSI
  (gemessen). Gegenprobe mit `--ersatzweg keiner`: rc 1603, Ereignis `… 71 ordner.hash manifest.json (Fehler 0)`, 0.1.0 bleibt, und
  der Baum ist unverändert wie vor dem Upgrade (Vergleich je Pfad `geaendert=0`). alt: An der Fassung ohne Schritt 3 gemessen
  `gleich=1 geaendert=28` (gemischter Stand, oben).
- W1 als Kontrolle: Erstinstallation unverändert, `WbOrdnerAngleichen` läuft nicht.
- L-neu (Leserliste): 0.1.0 mit der alten Leserliste, Upgrade mit der Vorgabe. Erwartet: rc 0; im MSI-Protokoll laufen `WbEinrichten` und
  danach `WbEinrichtenFertig`; von `WbEinrichten` ein Ereignis 200 mit der Zahl 3 (`leser_angehoben`). `halter\` trägt `(A;;0x1200a9;;;<wb-modellweg>)`, `halter.json`
  `(A;;FR;;;<wb-modellweg>)`, je nach dem Eintrag des Halters. Die Marken `leser-halter-offen` und `leser-halter-json-offen` sind weg.
  Kein Eintrag im Baum nennt AU mit Ändern.
- L-fremd: unter 0.1.0 an `halter\` von Hand einen fremden Leser ergänzen (etwa `icacls … /grant BU:(RX)`). Erwartet: rc 1603 an
  `WbEinrichten`, Ereignis 271 (Ende 71 `halter_liste`); die Liste von `halter\` und `halter.json` unverändert, keine Marke.
- L-abbruch: Upgrade, das nach `WbEinrichten` scheitert (etwa ein Dienst, der bei `StartServices` nicht startet). Erwartet: rc 1603;
  danach tragen `halter\` und `halter.json` wieder genau die alte Liste, und beide Marken sind weg (`WbEinrichtenZurueck`: Ereignis 200
  mit der Zahl 3, `leser_zurueck`).

### Entfernen und `PURGE=1` (Teil B4, OPEN 42 b, Nachtrag 03.12.2026)

Herkunft: Entscheid des Orchestrators, 03.12.2026, zu OPEN 42 (b): „JA wie empfohlen (sichere Vorgabe plus Admin-Schalter): /x ruft
--entfernen (lauf\, admin\, Marke weg; Daten des Halters bleiben), PURGE=1 nimmt zusaetzlich halter\ samt Daten und die Ebene; Upgrade ohne
Entfernen.“ Gebaut sind der reine Teil (`rust/crates/plattform/src/einrichten.rs`, `Entfernung`), der Windows-Teil
(`rust/crates/plattform/src/sys/einrichten_windows.rs`, `baum_pruefen` und `baum_loeschen`; alt: `baum_entfernen`) und zwei Zeilen der MSI in `rust/paket/bau.py`
(`ENTFERNEN_AKTIONEN`). Keine MSI mit diesen Zeilen ist gebaut, und der Windows-Teil ist am Mac nicht übersetzt; jede Angabe zum
Verhalten des Windows Installer ist hergeleitet.

1. **Zwei Zeilen beim Entfernen**, beide auf `bin/wb-plattform.exe`, `Execute="deferred"`, ohne Impersonation (als `SYSTEM`),
   `Return="ignore"`:

   | Aktion | `ExeCommand` | Bedingung | Typ | Folge |
   |---|---|---|---|---|
   | `WbEntfernen` | `--entfernen` | `REMOVE~="ALL" AND NOT UPGRADINGPRODUCTCODE AND PURGE<>"1"` | 3154 = 18 + 0x40 + 0x400 + 0x800 | `After="StopServices"` |
   | `WbEntfernenAlles` | `--entfernen --alles` | `REMOVE~="ALL" AND NOT UPGRADINGPRODUCTCODE AND PURGE="1"` | 3154 | direkt nach `WbEntfernen`, vor `DeleteServices` |

   Folge: `StopServices` < `WbEntfernen` < `WbEntfernenAlles` < `DeleteServices`. Begründung der Stelle: Nach `StopServices` laufen
   `wb-halter` und `wb-plattform` nicht mehr, und ihre Dateien sind zu. Vor `DeleteServices` löst `NT SERVICE\wb-halter` noch zu seiner
   SID auf; ohne sie ist `halter\` nie als eigen belegt. `RemoveFiles` kommt später, die Datei liegt also noch da. Genau eine der beiden
   Zeilen läuft bei einem Entfernen, das kein Upgrade ist; keine läuft bei einem Upgrade (dort setzt der Windows Installer
   `UPGRADINGPRODUCTCODE` für das alte Produkt) und bei keiner anderen Aktion (hergeleitet aus der Dokumentation, nicht gemessen). Beide
   werten den Exitcode nicht aus (0x40): Ein Entfernen, das Daten nicht nehmen kann, darf das Entfernen des Produkts nicht anhalten.
   Den Code nennen Zeile und Ereignis von `wb-plattform` (Kennung 200 plus Code, Modus 3 oder 5). Nichts davon läuft in einem Rollback
   zurück: Gelöschte Daten bleiben gelöscht. Das Löschen ist endgültig (Punkt 7).

   **Pflicht: kein stilles Scheitern** (Entscheid des Orchestrators, 04.12.2026). Weil der Windows Installer den Exitcode nicht
   auswertet, ist das Ereignis der einzige Beleg für einen Administrator. Daraus folgen drei Regeln:
   - Scheitert `--entfernen --alles`, nachdem ein Ereignis geschrieben werden konnte, schreibt `wb-plattform` ein Fehlerereignis mit
     dem Code (Kennung 200 plus Code) und dem Schritt in den Daten.
   - Kann schon das Ereignis 299 vor dem ersten Löschen nicht geschrieben werden, löscht das Produkt nichts. Es endet mit 70 im
     Schritt `halter_<ordner>_ereignis`; Fall `ohne_ereignis_geht_nichts_von_dem_ordner` in
     `rust/crates/plattform/src/einrichten/tests.rs`. Das Scheitern steht dann nur in der Zeile auf stderr. Die verbliebene Ebene
     meldet die nächste Erstinstallation mit dem festen Satz von `EBENE_MELDUNG` (Abschnitt zur Ebene vor der Erstinstallation, oben).
   - Pflichtfall in der Windows-VM: Nach einer frischen Installation und nach einem Upgrade entsteht beim Entfernen mit und ohne
     `PURGE=1` je das erwartete Ereignis (200 plus Code, Modus 3 oder 5; vor jedem gelöschten Datenordner 299).

   Gemessen am 04.12.2026 in der Windows-VM: Nach frischer Installation endete `WbEntfernenAlles` mit 70, die Ebene blieb, und es
   gab kein Ereignis von `wb-plattform`. Nach einem Upgrade entstanden 299, 299 und 200 mit Modus 5, und die Ebene war weg. Die
   Ursache ist gemessen: Der Restart Manager stoppt beim Entfernen den Dienst EventLog, solange `EventMessageFile` ein Programm des
   Pakets nennt (Nachtrag B3, Punkt 5). Behoben dadurch, dass `EventMessageFile` die Meldungsdatei des Systems nennt (Kandidat D).
   Gemessen am 04.12.2026 in der Windows-VM, vor der Abnahme:
   - Block B24 (Bau ohne `EventMessageFile`, ein geteilter Klon mit vorher von Hand kopierter C-Laufzeit): Ein Testteil des Blocks
     hatte vorher von Hand `EventMessageFile` auf `wb-plattform.exe` außerhalb des Pakets gesetzt, und der Wert blieb über jedes `/x`.
     B24 misst also nicht den Stand ohne `EventMessageFile`, sondern einen Wert auf eine Datei außerhalb des Pakets. Gemessen:
     EventLog stand in allen sieben Aufrufen auf `Running`. Nach frischer Installation endete `/x` mit 0 und 200 Modus 3, `/x
     PURGE=1` mit 0, 299, 299 und 200 Modus 5, und die Ebene war weg; nach einem Upgrade ebenso. Ohne Dienst entstand 200 mit dem
     Code 1060 und Modus 3, mit `PURGE=1` 299, 299 und 200 mit 1060 und Modus 5.
   - Block D: `/x PURGE=1` nach frischer Installation wie oben (Nachtrag B3, Punkt 5).
   - Block B25: `/x PURGE=1` nach einem Upgrade endete mit 0, 299, 299 und 200 Modus 5, und die Ebene war weg; `/x` nach einem
     Upgrade mit 0 und 200 Modus 3, und die Ebene blieb.
   Der Pflichtfall oben ist belegt durch den Abnahmeblock des Pilots am 04.12.2026 in der Windows-VM (Bau aus development, eigener
   frischer Klon, Vorbelastung nur Python und Node des Grundabbilds), mit Pflichtlage a ohne vorher vorhandene C-Laufzeit:
   - nach frischer Installation `/x`: rc 0, genau 200 mit Code 0 und Modus 3, die Ebene bleibt;
   - nach frischer Installation `/x PURGE=1`: rc 0, 299, 299 und 200 Modus 5, die Ebene ist weg;
   - nach einem Upgrade `/x PURGE=1` (Lage a): rc 0, 299, 299 und 200 Modus 5, die Ebene ist weg;
   - nach einem Upgrade `/x`: rc 0, genau 200 Modus 3, die Ebene bleibt;
   - ohne den Dienst `wb-plattform`: `/x` 200 mit Code 1060 und Modus 3; `/x PURGE=1` 299, 299 und 200 mit Code 1060 und Modus 5;
   - der abgebrochene Lauf (Rollback) endet mit 1603 und den Ereignissen 200 Modus 2 und 200 Modus 4 und hinterlässt nichts.
   alt: „Der Pflichtfall oben gilt als belegt, sobald der Abnahmeblock des Pilots ihn auf eigenem frischem Klon ohne Vorbelastung misst
   (Entscheid des Orchestrators, 04.12.2026).“ alt: „Behoben durch den Verzicht auf `EventMessageFile`.“ Davor: „Die Ursache ist
   offen;
   sie wird zuerst gemessen und behoben, ein Fehler im Produkt geht vor diesem Satz.“ Ein Weg über eine Ersatzdatei
   außerhalb der Ebene folgt nur als Nachtrag, wenn die Messung eine Ursache zeigt, die im Feld vorkommen kann. Eine Aktion als DLL
   ist verworfen (Entscheid des Orchestrators, 04.12.2026).
2. **Der Admin-Schalter `PURGE`.** Eine öffentliche Eigenschaft der MSI, ohne Vorgabe. Nur der Wert `1` schaltet um; jeder andere Wert
   und das Fehlen gelten als die sichere Vorgabe. Aufruf durch einen Administrator: `msiexec /x <Paket oder ProductCode> PURGE=1`. Wer
   die Daten des Halters behalten will (Geheimnisse, Kette, Modellliste, `halter.json`), ruft `msiexec /x` ohne den Schalter.
   `PURGE` ist eine sichere Eigenschaft (Punkt 8).
3. **Name des Aufrufs: `--entfernen --alles`.** Die Wörter der Aufrufe sind deutsch (`--einrichten`, `--erst`, `--rollback`); `--alles`
   sagt, was der Schalter tut, und steht wie `--rollback` als zweites Wort hinter `--entfernen`. Der Name der Eigenschaft `PURGE` bleibt
   wie im Entscheid und wie `purge` unter Linux. `FALSCH_ZEILE`, `einrichten::aufruf` und `Modus` sind erweitert; `ereignisdaten` gibt
   für `--entfernen --alles` die Nummer 5.
4. **Wirkung von `--entfernen`**: zuerst die Einträge der Filter-Engine (Punkt 10), dann `admin\`, `lauf\` und `halter\`, je nur
   eigen und leer, die eigene Marke und die Ebene, nur eigen und leer. alt: „(unverändert)“, ohne die Einträge der Filter-Engine. Weil `halter.json` nie geht, bleiben `halter\` und mit ihm die Ebene; die Daten des Halters bleiben. Ein
   Ordner, der bleibt, ist kein Fehler (Exit 0). Danach bricht eine neue Erstinstallation an `LaunchCondition` ab, bis ein Administrator
   die Ebene entfernt oder `PURGE=1` nutzt; `EBENE_MELDUNG` sagt das seit dem 03.12.2026 (Punkt 9). alt: „(`EBENE_MELDUNG` sagt das)“,
   obwohl der Satz den Weg `PURGE=1` damals nicht nannte.
   Der leere Produktordner `Program Files\agent-workbench` geht beim Entfernen mit (Entscheid des Orchestrators, 16.12.2026): Die
   Komponente der Liste des Produktordners trägt `RemoveFolder` mit `On="uninstall"`, also eine Zeile der Tabelle `RemoveFile` mit
   leerem `FileName`, `DirProperty` `INSTALLFOLDER` und `InstallMode` 2, ohne eigene Aktion (`rust/paket/bau.py`, `wxs_text`). Der
   Windows Installer entfernt den Ordner nur, wenn er leer ist (hergeleitet aus der Dokumentation). Das Tabellentor prüft die Zeile
   (`msi_ordner_entfernen`). Fehlt die Tabelle im Text, auch als `#fehlt<TAB>RemoveFile`, ist das Tor rot (Entscheid des
   Orchestrators, 16.12.2026); `msi-tabellen.ps1` gibt die Tabelle dafür aus. Tabellen aus früheren
   VM-Läufen ohne `RemoveFile` sind damit rot, und das ist gewollt. alt: „Das Tabellentor prüft die Zeile (`msi_ordner_entfernen`),
   sobald `msi-tabellen.ps1` die Tabelle `RemoveFile` ausgibt; bis dahin prüft es sie nicht.“ alt: Der leere
   Produktordner blieb nach dem Entfernen stehen (gemessen in der Windows-VM).
5. **Wirkung von `--entfernen --alles`**: Nach den Einträgen der Filter-Engine (Punkt 10) wird die Ebene wie in Punkt 3.7 des
   Plattform-Vertrags geprüft, bevor ein Ordner oder eine Datei geht; eine Umlenkung ist 71 mit `ebene_entfernen`. alt: „Zuerst wird
   die Ebene […] geprüft, bevor etwas geht“. Nur in einer eigenen Ebene gehen zusätzlich zu Punkt 4, vor `halter\`: `halter.json` mit der
   eigenen Liste und jedem Inhalt (ein Administrator hat sie geändert), dann `halter\geheim\`, `halter\protokoll\` und
   `halter\modellwahl\` samt Inhalt mit `baum_pruefen` und `baum_loeschen` (alt: `baum_entfernen`), je mit der Liste des Halters und nur, wenn jeder Eintrag dem Konto des Halters
   gehört. Danach gehen `halter\`, die Marke und die Ebene, je nur eigen und leer. Steht die Ebene danach noch (fremde Ebene, ein Eintrag
   eines anderen Besitzers, ein Ordner, der nicht leer ist, das Konto des Halters fehlt), endet der Lauf mit 71 und dem Schritt
   `ebene_bleibt`; was bis dahin ging, bleibt weg.
6. **Fälle.** Rein, am Mac grün (`cargo test -p plattform`, 03.12.2026): `der_dritte_modus_entfernen_alles`,
   `entfernen_laesst_die_daten_des_halters`, `entfernen_alles_nimmt_auch_die_daten_und_die_ebene`,
   `entfernen_alles_nur_in_der_eigenen_ebene`; in `rust/paket/test_bau.py`, Klasse `MsiBau`:
   `test_wxs_custom_action_einrichten_runs_deferred_as_system_between_the_services` (sechs Zeilen, Typ 3154, Folge, die Bedingungen als
   Formel über `REMOVE`, `UPGRADINGPRODUCTCODE` und `PURGE`) und `test_tor_positive_lists_of_part_b3` (rote Fälle `entfernen …` und
   `alles …`). In der VM offen: `msiexec /x` ohne und mit `PURGE=1` nach einer Installation, in der der Halter lief.
7. **Löschen ist endgültig; ein Ereignis vor dem Löschen** (Entscheid des Orchestrators, 03.12.2026, Punkt 5: „Annehmen: Loeschen ist
   endgueltig. Im Paket-Vertrag ausdruecklich nennen; vor dem Loeschen ein Ereignis mit Zahl der Eintraege schreiben.“). Das Löschen
   der Daten des Halters ist endgültig: Ein Rollback des Entfernens bringt nichts zurück, weil beide Aktionen keine Rückwärtsaktion
   haben und gelöschte Einträge nicht gesichert werden. Das gilt für `--entfernen --alles` und für den Rollback einer Erstinstallation
   (`--entfernen --rollback`). Vor dem Löschen schreibt `wb-plattform` je Datenordner (`geheim\`, `protokoll\`, `modellwahl\`) ein
   Ereignis der Quelle `wb-plattform` mit der Kennung 299, Typ Information, ohne Text, mit 12 Byte Daten: Zahl der Einträge unter dem
   Ordner (der Ordner selbst zählt nicht), Nummer des Ordners (1 `geheim`, 2 `protokoll`, 3 `modellwahl`) und Nummer des Modus (4
   `--entfernen --rollback`, 5 `--entfernen --alles`), je 32 Bit little endian. Die Zahl stammt aus der ersten Phase des Löschens:
   `baum_pruefen` hat den ganzen Baum geöffnet, geprüft und gezählt, und erst danach nimmt `baum_loeschen` den gehaltenen Baum. Lässt
   sich das Ereignis nicht schreiben, geht nichts von diesem Ordner, und der Lauf endet mit 70 und dem Schritt `halter_<name>_ereignis`;
   was vorher ging, bleibt weg. Ein Ordner, der bleibt (fehlt, fremde Liste, ein Eintrag eines anderen Besitzers, ein Fehler der
   Prüfung), schreibt kein Ereignis. Begründung für ein Ereignis je Ordner statt einer Summe: Jeder Ordner wird für sich geprüft und
   gelöscht. Eine Summe vor dem ersten Löschen verlangte, alle drei Bäume zugleich offen zu halten, und nach einem Abbruch im zweiten
   Ordner nennte sie Einträge, die nie gingen. Die Kennung 299 ist 200 plus der Exitcode 99, den die Einrichtung nie hat; dieser Code
   bleibt dafür frei (Plattform-Vertrag, Nachtrag „Einrichtung durch den Installer“, Punkt 8). Fälle, rein, am Mac:
   `kennung_und_daten_des_ereignisses_vor_dem_loeschen`, `das_ereignis_kommt_mit_der_zahl_vor_dem_ersten_loeschen`,
   `ohne_ereignis_geht_nichts_von_dem_ordner`, `ohne_loeschen_kein_ereignis` (`rust/crates/plattform/src/einrichten/tests.rs`) und
   `die_zeile_vor_dem_loeschen_der_daten_des_halters` (`rust/crates/plattform/tests/meldungen.rs`). alt: „Nichts davon läuft in einem
   Rollback zurück: Gelöschte Daten bleiben gelöscht“ ohne Ereignis.
8. **`PURGE` ist sicher** (Entscheid des Orchestrators, 03.12.2026, Punkt 4: „PURGE in SecureCustomProperties aufnehmen (uebliche Form,
   kostet nichts); im VM-Block /x PURGE=1 von der Kommandozeile als Administrator messen.“). Die Quelle schreibt
   `<Property Id="PURGE" Secure="yes" />`, ohne `Value` und ohne Suche (`PURGE_SICHER` in `rust/paket/bau.py`). Quelle der Form: das
   Schema von WiX, Element `Property`, Attribut `Secure`: „Denotes that the Property can be passed to the server side when doing a
   managed installation with elevated privileges. See the SecureCustomProperties Property for more information.“
   (docs.firegiant.com/wix/schema/wxs/property); `Value` ist dort kein Pflichtattribut. Dass WiX 5 daraus den Eintrag `PURGE` in der
   Eigenschaft `SecureCustomProperties` macht, ist hergeleitet, nicht an einer gebauten MSI gemessen. Das Tor `msi-tor` prüft es mit
   dem Code `msi_purge_sicher`. Fälle in `rust/paket/test_bau.py`, Klasse `MsiBau`:
   `test_wxs_first_installation_stops_on_an_existing_level` (das Element), `test_tor_green_on_the_tables_of_the_build` (grün mit
   `PURGE` an jeder Stelle der Liste) und `test_tor_red_cases` (rot ohne die Zeile, ohne `PURGE`, mit `PURGEN;XPURGE;purge`, mit leerer
   Liste). Im VM-Block offen: `msiexec /x <msi> PURGE=1` von der Kommandozeile als Administrator. alt: `PURGE` ohne `Secure`.
9. **Der Satz beim Abbruch der Erstinstallation** (Entscheid des Orchestrators, 03.12.2026, Punkt 3: „Ja: die Meldung der
   LaunchCondition nennt, dass Daten einer frueheren Installation liegen, und den Weg msiexec /x ... PURGE=1.“). `EBENE_MELDUNG` lautet
   jetzt: „Der Ordner %ProgramData%\agent-workbench besteht schon und enthaelt Daten einer frueheren Installation. Wer beim Deinstallieren PURGE=1 setzt (msiexec /x <Paket> PURGE=1), entfernt sie mit; nach einer Deinstallation ohne PURGE prueft und entfernt ein Administrator den Ordner selbst und installiert dann neu.“ Grund: `PURGE=1` trägt nur, solange das Produkt installiert ist; nach `msiexec /x` ohne `PURGE` findet ein
   zweites `msiexec /x` kein Produkt (hergeleitet, Fehler 1605). Der Satz nennt darum `PURGE=1` für die Deinstallation und danach den
   Weg von Hand (Entscheid des Orchestrators, 03.12.2026). alt: „Der Ordner %ProgramData%\agent-workbench besteht schon und enthaelt Daten einer frueheren Installation. Ein Administrator entfernt sie mit msiexec /x <Paket> PURGE=1 oder prueft und entfernt den Ordner selbst; dann neu installieren.“ Noch älter: „Der Ordner %ProgramData%\agent-workbench besteht schon. Ein Administrator prueft und entfernt ihn; dann neu
   installieren.“ Hergeleitet, nicht gemessen: Nach `msiexec /x` ohne `PURGE` ist das Produkt nicht mehr installiert; ein zweites
   `msiexec /x <Paket> PURGE=1` endet dann ohne Aktion (OPEN 45).

10. **Die Einträge der Filter-Engine gehen in beiden Wegen** (Entscheid des Orchestrators, 03.12.2026: „Filter-Engine-Eintraege: beim
    Entfernen in BEIDEN Wegen (/x und PURGE=1) die eigenen Eintraege entfernen; das ist Systemkonfiguration, keine Nutzerdaten.“).
    `--entfernen` (`msiexec /x`) und `--entfernen --alles` (`PURGE=1`) nehmen vor den Ordnern jeden nicht geerbten Eintrag der SID von
    `NT SERVICE\wb-plattform` aus der DACL der fünf Objekte, die `--einrichten` beschreibt (Engine, Container der Sublayer und der
    Filter, `ALE_AUTH_CONNECT_V4` und `_V6`; Plattform-Vertrag, Nachtrag „Einrichtung durch den Installer“, Punkte 7 und 9). Andere
    Einträge bleiben. Fehlen die Einträge, ist das kein Fehler. Der Rollback der Erstinstallation nimmt sie nur mit der eigenen Marke.
    Ein Upgrade nimmt nichts. Die Stelle zwischen `StopServices` und `DeleteServices` aus Punkt 1 trägt auch diesen Schritt: Der Dienst
    ist gestoppt, und sein Konto löst noch zur SID auf. Ein Fehler der Engine endet mit dem Code 74 und dem Ereignis 274; die Ordner
    gehen trotzdem, und ein Fehler der Ordner geht vor. Weil die Aktionen den Code nicht auswerten (0x40), hält auch 74 das Entfernen
    des Produkts nicht an. Provider, Sublayer und Filter der Werkbank legt heute kein Code an (Schritt N1 des Plattformdienstes ist
    nicht gebaut); es gibt sie darum nicht zu entfernen. Die Zusage „Die Deinstallation entfernt […] die Filtergruppe“ im Abschnitt
    der Zusagen der MSI wartet auf N1. Fehlt der Dienst `wb-plattform` schon (Win32-Code 1060), bleiben die Einträge, und der Lauf
    endet mit 0, nennt den Code aber im Ereignis 200 und in einer Zeile; jeder andere Fehler der Kontoabfrage ist 74
    (Plattform-Vertrag, Nachtrag „Einrichtung durch den Installer“, Punkt 9, „Ohne Konto von `wb-plattform`“; Entscheid des
    Orchestrators, 03.12.2026; alt: beide Fälle blieben still mit 0). Dass `WbEntfernen` und `WbEntfernenAlles` zwischen
    `StopServices` und `DeleteServices` stehen, prüft das Tor der MSI als Folge (`msi_custom_action`, `bau.py`, Konstanten
    `ENTFERNEN_NACH` und `ENTFERNEN_VOR`; Fälle `entfernen vor dem stopp`, `entfernen nach dem loeschen der dienste`,
    `alles vor der einfachen` und `alles nach dem loeschen der dienste` in `test_tor_positive_lists_of_part_b3`). Fälle, rein, am Mac: `entfernen_nimmt_die_eintraege_der_filter_engine`,
    `fehler_der_filter_engine_ist_74_und_die_ordner_gehen`, `rollback_nimmt_die_eintraege_nur_mit_marke` und fünf weitere
    (`rust/crates/plattform/src/einrichten/tests.rs`). Gemessen unter Windows ist nichts davon. alt: Die Einträge der Filter-Engine
    blieben nach `msiexec /x` und nach `PURGE=1` stehen.

11. **Der Admin-Helfer ist vor `--entfernen` gestoppt** (Vertrag `windows-einschluss`, Abschnitt „Admin-Helfer (`helfer`)“; Entscheid des Orchestrators, 04.12.2026). Folge beim Entfernen
    ohne Upgrade: `StopServices` < `WbEntfernen` < `WbEntfernenAlles` < `DeleteServices` < `RemoveFiles`. `StopServices` hält jeden
    Dienst an, dessen Zeile in `ServiceControl` das Bit 32 (Stopp beim Entfernen) trägt und dessen Komponente entfernt wird; das
    Ereignis 163 von `wb-helfer` trägt es (163 = 1 + 2 + 32 + 128). Darum ist `wb-helfer` wie `wb-halter` und `wb-plattform` gestoppt,
    bevor `--entfernen` oder `--entfernen --alles` läuft, und `DeleteServices` entfernt den Dienst erst danach (hergeleitet aus der
    Dokumentation des Windows Installer und aus den Tabellen; das Tor prüft Ereignis und Folge mit `msi_dienst` und
    `msi_custom_action`). Der Helfer hat keinen eigenen Aufruf beim Entfernen und keine Custom Action.
12. **Objekte der Filter-Engine des Plattformdienstes** (Vertrag `windows-einschluss`, Abschnitt „Admin-Helfer (`helfer`)“; Entscheid des Orchestrators, 04.12.2026). Die MSI legt
    keine Objekte der Filter-Engine an und hat dafür keine Custom Action. Der Plattformdienst legt sie zur Laufzeit an (Schritt N1 des
    Plattformdienstes). Feste Schlüssel:

    | Objekt | Schlüssel (GUID) |
    |---|---|
    | Provider | `e3b7e26e-8845-4759-b12e-37818fcb6220` |
    | Sublayer | `bcfd7911-9d24-48a5-b60b-dbd6d098ef71` |
    | reservierter Sublayer | `e98eae53-ef17-4f11-8c2f-1fb33f0d0ed1` |

    Filter tragen einen zufälligen Schlüssel und liegen nur in diesen beiden Sublayern. `wb-plattform --entfernen` nimmt diese Objekte
    beim Entfernen mit und ohne `PURGE=1` (Schritt N1 des Plattformdienstes, nicht Teil dieses Vertrags); die Stelle ist die aus
    Punkt 1. Der Stand nach dem Entfernen ist Außentest AT-17 (nicht gemessen).

### Keine Attrappe im Lieferbau (Nachtrag 02.12.2026)

Herkunft: Entscheid des Orchestrators, 02.12.2026. Der Fall `rust/crates/einschluss/tests/auslieferung.rs` zeigt die Abwesenheit der
Attrappe nur für das eigene Ziel unter cargo. Für den msvc-Lieferbau gilt dieselbe Aussage jetzt im MSI-Bau, fail closed, mit zwei
Prüfungen in `rust/paket/bau.py`:

- **Die Marke in einem Programm.** `bau.py msi` durchsucht vor WiX jedes eigene Programm des gestuften Baums (jede `.exe` der Positivliste
  mit einer Quelle `bin:`, wie bei `crt`) Byte für Byte nach der Marke `einschluss-attrappe-marker-7f3a` (`ATTRAPPE_MARKE`). Die Marke ist
  die Konstante `MARKER` in `rust/crates/einschluss/src/attrappe.rs`; das Modul gibt es nur mit dem Merkmal `attrappe` und in den
  Einheitstests des Crates. Gesucht wird in zwei Formen: ASCII, denn ein Zeichenkettenliteral von Rust liegt als UTF-8 im Programm, und
  UTF-16LE, denn diese Form entsteht nur durch Umwandlung zur Laufzeit oder durch ein breites Literal eines Makros beim Übersetzen; sie
  kostet einen Suchlauf und macht auch ein solches Literal rot. Ein Fund ergibt Exit 65 und `paket.attrappe_im_programm`, je Fund eine Zeile
  `<pfad>: ASCII` oder `<pfad>: UTF-16LE`; WiX läuft dann nicht. Die Prüfung läuft nach `crt`, das jede Datei schon gelesen hat.
- **Das Programm in der Positivliste.** `bau.py lieferliste` (Schritt 2a, auch zu Beginn von `stufen-windows` und im Tor `paket`) meldet
  `attrappe_im_lieferumfang`, wenn eine Quelle `bin:<crate>:<programm>` `einschluss-attrappe` als Crate oder als Programm nennt. Die
  Ausschlussliste trifft nur das Ziel `bin/einschluss-attrappe.exe`; diese Prüfung trifft auch ein anderes Ziel mit derselben Quelle.

Fälle und Gegenproben: `rust/paket/test_bau.py`, Klassen `MsiBau` (WiX als Attrappe: ein roter `crt` und die Marke in beiden Formen
beenden den Bau ohne Aufruf von WiX und ohne `wb.wxs`; ohne Befund ruft der Bau WiX auf; eine Fremddatei wie `lib/bun/bun.exe` wird nicht
geprüft) und `Lieferliste`. Gemessen am 02.12.2026 an einem msvc-Bau (cargo-xwin 0.24.2, Profil `dev`, kein Lieferbau mit `--release`):
Die drei Programme der Positivliste darin (`werkbank-anmelden.exe`, `werkbank-halter.exe`, `werkbank-lauf.exe`) sind unter `crt` grün und
tragen die Marke nicht; die 25 Testprogramme desselben Baus tragen sie auch nicht. Gegenprobe: zwei Bauten von `einschluss-attrappe.exe` für
`x86_64-pc-windows-gnu` tragen die Marke als ASCII; `crt` ist dort rot (`crt_ohne_vcruntime`, `crt_ladeflag_fehlt`).

### Gelieferte Laufzeit Bun für pi (Windows, Nachtrag 01.12.2026)

Herkunft: Entscheid des Orchestrators, 30.11.2026 (Vertrag `windows-einschluss`, Abschnitt „OPEN“, Punkt 9: pi läuft im
Einschluss unter Bun 1.4.4 als gelieferter Laufzeit, bis eine Node-Fassung mit libuv 1.53.0 erscheint). Dazu die Entscheide des
Orchestrators vom 01.12.2026: Programme, die die Person nicht selbst aufruft, liegen in `lib/`; copilot wird nie mit Bun
ausgeliefert. Zur Lizenz: Entscheid des Orchestrators, 01.12.2026, Option (a) mit fünf Bedingungen (OPEN 34). Der Entscheid
gilt (Entscheid des Betreibers, 03.12.2026, auf Grundlage der Einschätzung des Orchestrators vom 03.12.2026). alt: „Der Entscheid ist
vorläufig bis zur ersten Auslieferung; der Betreiber kann ihn umstoßen.“ **Bis die Bedingungen 1 bis 3 erfüllt sind, liefert
der Bau diese Dateien nicht aus.** Stand 01.12.2026: Liste, Prüfer, Verzeichnis, Lizenztexte, Hinweis und Quellarchive sind
vorbereitet (Abschnitte unten); der Prüfer ist grün auf den echten Dateien (gemessen) und hängt in `./gates.sh paket` und im Befehl
`stufen`; der Bau liefert die Dateien weiter nicht aus (OPEN 35 c).

**Bedarf.** Bun ist nur die Laufzeit von pi unter Windows.

| Harness | braucht Bun | Grund |
|---|---|---|
| `pi` | ja | pi 1.7.0 führt im Einschluss Werkzeuge nur unter Bun 1.4.4 aus; unter Node 26.13.1 hängen Kinder mit Pipes (Vertrag `windows-einschluss`, Punkt 9, gemessen am 30.11.2026) |
| `copilot` | nein | bleibt bei der Laufzeit des Herstellers (Node 24.22.3 in GitHub Copilot CLI 1.0.117); nie mit Bun (Entscheid des Orchestrators, 01.12.2026) |
| `opencode` | nein | bringt Bun im eigenen Programm mit (`@opencode/cli-windows-x64`); das Paket liefert dafür nichts |

**Feste Fassung.** Gemessen am 01.12.2026 (`curl`, `shasum -a 256`, `unzip`; die Datei wurde am Mac nicht ausgeführt):

| Angabe | Wert |
|---|---|
| Fassung | Bun 1.4.4, veröffentlicht am 22.10.2026 (`https://api.github.com/repos/oven-sh/bun/releases/tags/bun-v1.4.4`) |
| Archiv | `https://github.com/oven-sh/bun/releases/download/bun-v1.4.4/bun-windows-x64.zip`, 54 731 706 Byte |
| sha256 des Archivs | `cd2c0fccc78f3ede1f50ca827a15f063eda13d4d150a3d0674f4f6e323d864a5`, gleich dem Eintrag in `SHASUMS256.txt` derselben Veröffentlichung und dem Feld `digest` der GitHub-API |
| Signatur der Prüfsummen | `SHASUMS256.txt.asc` ist eine gültige Signatur mit dem Schlüssel `F3DCC08A8572C0749B3E18888EAB4D40A7B22B59` (Benutzerkennung „Robobun“ mit der Adresse des Bun-Projekts, geladen von `keys.openpgp.org`). Eine Vertrauenskette zu diesem Schlüssel gibt es nicht. |
| Inhalt des Archivs | genau eine Datei, `bun-windows-x64/bun.exe`, 115 281 496 Byte; keine Lizenzdatei |
| sha256 von `bun.exe` | `cb1d8e6564e655e49d30cead359750a1cbbd12f42651caa4b62244d7bd93c244` |
| Ziel im Paket | `lib/bun/bun.exe`, Art `programm` |

Gewählt ist `bun-windows-x64.zip`, nicht `bun-windows-x64-baseline.zip`. Nach den Namen der Veröffentlichung setzt die Fassung ohne
`baseline` neuere Befehlssätze der CPU voraus (hergeleitet, nicht gemessen). Ob Rechner der Firma diese CPU haben, ist offen (OPEN 36).

**Hinweisdateien.** Das Archiv enthält keine Lizenzdatei. Das Paket legt drei Dateien unter `lizenzen/bun/` ab (Art `lizenz`):

| Ziel | Quelle | sha256 |
|---|---|---|
| `lizenzen/bun/license.md` | `https://raw.githubusercontent.com/oven-sh/bun/bun-v1.4.4/LICENSE.md` | `362fe32c954ec829240bd7429c53d705eef08c6bfa45ffc2d02005f857cba4dd` |
| `lizenzen/bun/webkit-copying.lib` | `https://raw.githubusercontent.com/oven-sh/WebKit/d6375c72affe0f70222cdcb45012b10f0bf3a9d5/Source/JavaScriptCore/COPYING.LIB` (LGPL-2.0; der Stand ist `WEBKIT_VERSION` in `scripts/build/deps/webkit.ts` der Fassung) | `5094ecb9c9dcd0eadc34f3c11511d9b5535063032bc150164ecd1a5d5a445547` |
| `lizenzen/bun/tinycc-copying` | `https://raw.githubusercontent.com/oven-sh/tinycc/05f0fafaa3be31e31d7b4b5c17dc60f62c991171/COPYING` (LGPL-2.1; der Stand ist `TINYCC_COMMIT` in `scripts/build/deps/tinycc.ts` der Fassung) | `512d2d21b6b3384ba64781abb0208a1b87740bc31e2df48e2b206ddb7e4d5779` |

**Lizenzlage** (geladen am 01.12.2026; kein Rechtsgutachten). Quelle ist `LICENSE.md` der Fassung, Abschnitte „JavaScriptCore“,
„Linked libraries“ und „Polyfills“. Die Spalte „Liste“ vergleicht mit der erlaubten Liste in `rust/deny.toml` (`MIT`, `Apache-2.0`,
`Unicode-3.0` für zwei Crates).

| Teil | Lizenz nach der Quelle | Liste |
|---|---|---|
| Bun selbst | MIT | erlaubt |
| JavaScriptCore und WebCore (WebKit), statisch gebunden | LGPL-2.0 (`COPYING.LIB` des WebKit-Stands, „Version 2, June 1991“) | **nicht erlaubt** |
| tinycc (`bun:ffi`, `cc`), statisch gebunden | LGPL-2.1 (`COPYING` des tinycc-Stands). Unter Windows gebaut: `config.ts` schaltet tinycc nur für Android und FreeBSD ab; `strings` findet `TinyCC failed to compile` in `bun.exe` (gemessen) | **nicht erlaubt** |
| boringssl (Gabel `oven-sh/boringssl`) | Apache-2.0 (`LICENSE` des Stands `41bf9b59…` aus `scripts/build/deps/boringssl.ts`) | erlaubt |
| libarchive | BSD-2-Clause für die meisten Dateien; Teile BSD-3-Clause (UC Regents), gemeinfrei, CC0-1.0 oder OpenSSL oder Apache-2.0 (`COPYING` des Stands) | **nicht erlaubt** (BSD) |
| zstd | BSD-3-Clause oder GPL-2.0 | **nicht erlaubt** (BSD wählbar) |
| picohttpparser | Perl oder MIT | erlaubt in der Wahl MIT |
| ICU 78 | Unicode-3.0 mit weiteren Hinweisen in derselben Datei (geprüft am Hauptzweig von ICU, nicht am Stand 78) | **nicht erlaubt** (Unicode-3.0 nur für zwei Crates) |
| lol-html, libwebp, esquery, V8 (Meldungstexte) | BSD-3-Clause | **nicht erlaubt** |
| libbase64, libspng, espree (Meldungstexte) | BSD-2-Clause | **nicht erlaubt** |
| libjpeg-turbo | BSD-3-Clause, IJG, zlib | **nicht erlaubt** |
| zlib-ng | Zlib | **nicht erlaubt** |
| glob-parent, eslint-plugin-promise, `@handlebars/parser`, `yaml` (Teile) | ISC | **nicht erlaubt** |
| lsquic | MIT, Teile aus Chromium proto-quic unter BSD-3-Clause | **nicht erlaubt** (BSD-Teil) |
| `__cxa_thread_atexit` aus LLVM libc++abi | Apache-2.0 WITH LLVM-exception | **nicht erlaubt** (Ausnahme nicht auf der Liste) |
| brotli, ls-hpack, ls-qpack, mimalloc, c-ares, libuv, libdeflate, uucode, die Polyfills und die übrigen MIT-Zeilen | MIT | erlaubt |
| simdutf, uSockets und die Gabel von uWebSockets, highway, Teile von TigerBeetle, typescript-go, diff-match-patch und die übrigen Apache-Zeilen | Apache-2.0 | erlaubt |
| sqlite (statisch unter Windows, `scripts/build/deps/sqlite.ts`), HdrHistogram_c, rust-argon2 | in `LICENSE.md` nicht genannt; geprüft am 01.12.2026: sqlite 3.53.4 gemeinfrei (Kopf von `sqlite3.c`: „The author disclaims copyright to this source code“); HdrHistogram_c CC0-1.0 oder BSD-2-Clause (`LICENSE.txt`); rust-argon2 3.0.0 MIT oder Apache-2.0 (`LICENSE-MIT`, `LICENSE-APACHE`) | siehe Verzeichnis |

Befund (Stand der ersten Messung): Bun 1.4.4 besteht die Liste von `deny.toml` nicht. Zwei Teile stehen unter LGPL und sind
statisch gebunden; viele Teile stehen unter freizügigen Lizenzen, die nicht auf der Liste von `deny.toml` stehen. Der Orchestrator
hat entschieden (OPEN 34, Option a): Für gelieferte Fremddateien gilt eine eigene Liste, die folgenden Abschnitte setzen die
Bedingungen um. Die Spalte „Liste“ der Tabelle oben meint die Liste von `deny.toml`, nicht die neue.

#### Bedingung 1: Liste für gelieferte Fremddateien und ihr Prüfer

Herkunft: Entscheid des Orchestrators, 01.12.2026. Nachtrag desselben Tages (Herkunft: Entscheid des Orchestrators, 01.12.2026; gilt nach
dem Entscheid des Betreibers, 03.12.2026; alt: „vorläufig bis zur ersten Auslieferung“): MPL-2.0 ist Klasse `schwach` mit denselben Bedingungen wie LGPL-2.x; die sieben bisherigen Vorschläge
(ICU, MIT-0, Unlicense, CC0-1.0, IJG, `LicenseRef-ipadic`, `LicenseRef-public-domain`) und BlueOak-1.0.0 (minimatch im Bündel von pi) sind
`frei`. Kein Eintrag der Liste hat mehr die Herkunft `vorschlag` oder die Klasse `offen`; beides bleibt als Form erlaubt.

**Die Liste** liegt unter `rust/paket/fremd-lizenzen.txt` und ist getrennt von `rust/deny.toml`. `deny.toml` regelt die
Bibliotheken, die Cargo in die Programme von Werkbank baut. Die neue Liste regelt Dateien, die das Paket unverändert ausliefert und
die Werkbank nicht gebaut hat (Quelle `fremd:`). Gewählt ist eine Textdatei mit `|` als Trenner, nicht TOML: Der Prüfer nutzt nur
die Standardbibliothek wie `bau.py`, und `/usr/bin/python3` am Mac (3.9.6, gemessen) hat kein `tomllib`. Eine Zeile je Lizenz:
`<SPDX-Kennung> | <Klasse> | <Herkunft> | <Merkmale> | <Anmerkung>`.

| Klasse | Bedeutung | Einträge (Stand 01.12.2026) |
|---|---|---|
| `frei` | freizügige Lizenz, erlaubt | MIT, Apache-2.0, `Apache-2.0 WITH LLVM-exception`, BSD-2-Clause, BSD-3-Clause, ISC, Zlib, Unicode-3.0, ICU, MIT-0, Unlicense, CC0-1.0, IJG, BlueOak-1.0.0, `LicenseRef-ipadic`, `LicenseRef-public-domain` (Herkunft aller: „Entscheid des Orchestrators 01.12.2026“) |
| `schwach` | Datei-Copyleft: LGPL-2.0, LGPL-2.1 und MPL-2.0, nur für eine unveränderte, getrennt gelieferte Laufzeit, mit Lizenztext im Paket und den Quellarchiven neben der MSI | LGPL-2.0-only, LGPL-2.0-or-later, LGPL-2.1-only, LGPL-2.1-or-later (Merkmal `nicht-crate`), MPL-2.0 |
| `offen` | nicht entschieden, rot | kein Eintrag |
| `verboten` | nie erlaubt, rot | GPL-2.0, GPL-3.0, AGPL-3.0, LGPL-3.0 (jeweils only und or-later) |

Regeln: Eine Lizenz, die nicht in der Liste steht, ist rot (`lizenz_unbekannt`). Jede Kennung, die mit `GPL`, `AGPL` oder `LGPL-3`
beginnt, ist auch ohne Eintrag rot (`lizenz_verboten`), auch hinter `WITH`. Ein SPDX-Ausdruck gilt nach den SPDX-Regeln: `A OR B`
ist erlaubt, wenn eine Seite erlaubt ist (zstd bietet BSD oder GPL; die Wahl BSD genügt); `A AND B` nur, wenn beide Seiten
erlaubt sind; `A WITH E` ist ein einziger Eintrag der Liste. `schwach` ist nur erlaubt, wenn das Programm im Verzeichnis die vier
Bedingungen erfüllt (`unveraendert=ja`, `getrennt=ja`, ein `hinweis=` auf ein Ziel der Positivliste, `quellen=` aus
`fremd-quellen.txt`); sonst ist es `schwach_bedingung`. Das gilt für LGPL und MPL-2.0 gleich (Grund: Datei-Copyleft, Werkbank ändert
keine Datei). Bei einer Rust-Crate gilt dieselbe Bedingung, aber LGPL ist dort nicht erlaubt (Merkmal `nicht-crate`); eine Crate, die nur
als `schwach` erlaubt ist (MPL-2.0 ohne freie Alternative), braucht ihr Quellarchiv `<crate>-<fassung>.crate` als Zeile in
`fremd-quellen.txt` und in `quellen=` des Programms, mit derselben sha256 wie die Crate im Verzeichnis (sonst `quelle_fehlt`,
`quelle_sha`). Das Feld Herkunft einer Zeile ist `Entscheid des Orchestrators <TT.MM.JJJJ>` oder `vorschlag` (noch nicht entschieden).

**Der Prüfer** ist `python3 -I rust/paket/bau.py fremd --rust rust [--plattform windows-x64]` (Funktion `fremd_pruefen`). Er liest
die Positivliste, die Liste, das Verzeichnis (`fremd-verzeichnis.txt`), die Crates (`fremd-crates.txt`) und die Quellarchive
(`fremd-quellen.txt`, alle unter `rust/paket/windows-x64/`) und endet mit Exit 65 und der Zeile `paket.fremd_<code>: <Grund>`, wenn
ein Befund bleibt, sonst mit Exit 0 und `fremd: gruen`. Jede `fremd:`-Zeile der Positivliste wird geprüft: Programme gegen das
Verzeichnis, Lizenztexte gegen die Teile, die sie nennen. Die Codes:

| Code | rot, wenn |
|---|---|
| `liste_fehlt`, `liste_form` | eine der vier Dateien fehlt oder eine Zeile hat falsche Form |
| `form`, `name_doppelt` | eine Quelle `fremd:` hat falsche Form oder einen doppelten Namen; die Art ist nicht `programm`, `dienst` oder `lizenz` |
| `ohne_verzeichnis`, `verzeichnis_leer`, `verzeichnis_ohne_programm` | ein Programm hat keinen Eintrag `P` oder eine andere Fassung als die Zeile; es hat keinen Teil `T`; ein Teil oder eine Crate nennt ein Programm ohne Zeile |
| `lizenz_ausdruck` | der Ausdruck ist kein SPDX-Ausdruck |
| `lizenz_unbekannt`, `lizenz_offen`, `lizenz_verboten` | die Lizenz steht nicht in der Liste; sie ist `offen`; sie ist GPL, AGPL oder LGPL-3.0 |
| `schwach_bedingung` | LGPL oder MPL-2.0 ohne „unverändert, getrennt“, ohne Hinweis oder ohne Quellarchive; LGPL bei einer Crate |
| `quelle_fehlt`, `quelle_sha` | eine Crate unter MPL-2.0 ohne Quellarchiv in `fremd-quellen.txt` oder in `quellen=` des Programms; das Archiv hat eine andere sha256 als die Crate |
| `ordner_liste_fehlt`, `ordner_sha`, `ordner_form`, `ordner_doppelt`, `ordner_leer` | Quellenform `fremd-ordner:` (nächster Abschnitt): die Ordnerliste fehlt; ihre sha256 weicht von der Zeile ab; eine Zeile oder ein Pfad hat falsche Form oder verletzt die Pfadregeln des Manifests; ein Pfad steht doppelt (ohne Rücksicht auf die Schreibung); die Liste ist leer |
| `ordner_ausgeschlossen`, `ausschluss_form`, `ausnahme_ohne_ordner` | eine Datei des Ordners trifft die Ausschlussliste; eine Zeile der Ausschlussliste oder eine Ausnahme hat falsche Form; eine Ausnahme nennt nicht genau den Ordner einer Zeile `fremd-ordner:` |
| `text_fehlt`, `text_unbenutzt` | ein Teil nennt keinen Lizenztext, einen ohne Zeile in der Positivliste oder einen außerhalb von `lizenzen/`; `-` für etwas anderes als Gemeinfreies; eine Zeile `lizenz` gehört zu keinem Teil |
| `crates_doppelt`, `quelle_form` | eine Crate steht doppelt; ein Quellarchiv hat keine https-Adresse, keine 64 Zeichen sha256 oder keine Größe |

Fälle und Gegenproben stehen in `rust/paket/test_bau.py`, Klassen `FremdLizenzen` (synthetischer Baum mit der echten Liste: GPL
rot, `GPL-2.0-only OR MIT` grün, `MIT AND GPL-2.0-only` rot, unbekannt rot und nach dem Eintrag grün, LGPL mit jeder fehlenden
Bedingung rot und mit allen grün, `LGPL-3.0` rot, Text fehlt rot, Aufruf mit Exit 65 und 0), `FremdEchteListe` (die echten Dateien:
grün; MPL-2.0 als `offen` ergibt fünf rote Teile; ohne die vier Archive der Crates sind diese rot), `FremdOrdner` (die Ordnerform) und
`BunVorrat` (das Rezept der Sammeltexte).

**Tor und Bau (Entscheid des Orchestrators, 01.12.2026; gilt nach dem Entscheid des Betreibers, 03.12.2026; alt: „vorläufig bis zur ersten
Auslieferung“).** Der Prüfer hängt an zwei Stellen, beide
schließen bei einem Befund (fail closed): (1) `./gates.sh paket` ruft ihn für jede Plattform unter `rust/paket/`, deren Positivliste eine
Zeile mit Quelle `fremd:` oder `fremd-ordner:` hat; ein Befund oder eine nicht lesbare Positivliste macht das Tor rot; ohne solche Zeile
meldet es das und ist grün. Danach fährt das Tor die Tests des Paketbaus, `rust/paket/test_bau.py` (`python3 -I -B`, nur
Standardbibliothek, ohne Netz, `cargo` nur aus dem Werkzeugordner der Tore für `cargo metadata --offline` der Klasse `Kreuzbau`); fehlt
die Datei, fehlt die Toolchain des Werkzeugordners oder endet sie nicht mit 0, ist das Tor rot (Entscheid des Orchestrators, 02.12.2026).
alt: „Das Tor fährt nur die Prüfer; `test_bau.py` fährt kein Tor.“ Das Tor gehört zu `./gates.sh all`, nach `vertraege` (Entscheid des Orchestrators, 01.12.2026). alt: „Das Tor gehört noch nicht zu `./gates.sh all` (Entscheidung des Orchestrators offen).“ (2) Der Befehl `stufen`
von `rust/paket/bau.py` ruft den Prüfer vor allem anderen, sobald die Positivliste eine solche Zeile hat; bei einem Befund endet er
mit Exit 65 und `paket.fremd_<code>` (der Code des ersten Befunds, danach bis zu 20 Zeilen `<code>: <Grund>: <Fundstelle>`), ohne etwas zu
stufen oder zu schreiben. Besteht der Prüfer, geht der Bau zur Referenz weiter, die die Form `fremd:` noch nicht kennt und mit
`paket.liste_form` endet (OPEN 35 a); der Bau liefert also weiter keine Fremddatei aus. Fall und Gegenprobe: `test_bau.py`, Klasse `Bau`
(Zeile ohne bestandene Prüfung rot, Liste ohne Fremdzeile wie vorher, Code des ersten Befunds, bestandene Prüfung läuft bis zur Referenz) und
Klasse `PaketTor` (das Tor an einem synthetischen Baum: grün, rot bei GPL und wieder grün, zwei Plattformen, ohne Fremdzeile, Ordnerzeile;
mit einem kleinen Stellvertreter für `test_bau.py`: rot bei einem roten Test, ohne die Datei und ohne Toolchain, wieder grün).

#### Bedingung 2: Verzeichnis der Lizenzen in bun.exe 1.4.4

Das Verzeichnis steht maschinenlesbar in `rust/paket/windows-x64/fremd-verzeichnis.txt` (ein Eintrag `P` für das Programm, 42
Teile `T`) und `rust/paket/windows-x64/fremd-crates.txt` (180 Crates `C`). Jede Zeile nennt die Lizenz als SPDX-Ausdruck, den
Lizenztext (Name der Zeile in der Positivliste) und die Quelle (Datei und Stand). Alle Quellen wurden am 01.12.2026 geladen; die
sha256 der Texte steht in der Positivliste. Zusammenfassung:

| Teil | Lizenz | Quelle (Stand) |
|---|---|---|
| Bun, Ports und Tabellen aus `LICENSE.md` | MIT, Apache-2.0, BSD-2/3, ISC | `LICENSE.md` des Tags `bun-v1.4.4` |
| JavaScriptCore, WebCore (statisch) | LGPL-2.0-or-later (Dateiköpfe von JSC, gemessen an `JSObject.cpp`) | `Source/JavaScriptCore/COPYING.LIB`, WebKit `d6375c72…` |
| tinycc (statisch) | LGPL-2.1-or-later (Dateikopf `libtcc.c`: „version 2 … or any later version“; `COPYING` ist 2.1) | `COPYING`, tinycc `05f0fafa…` |
| WTF, bmalloc, libpas | BSD-2-Clause (Apple; kein eigener Lizenztext im Baum, der Kopf von `Assertions.h` ist der Text) | WebKit `d6375c72…` |
| double-conversion, fast_float, simdutf, simde, dragonbox, LLVM- und libc++-Teile in WTF | BSD-3-Clause; Apache-2.0 oder MIT oder BSL-1.0; MIT; MIT; Apache-2.0 oder BSL-1.0; Apache-2.0 WITH LLVM-exception; MIT oder NCSA | `Source/WTF/wtf/dtoa/LICENSE`, `…/fast_float/LICENSE`, `…/simdutf/LICENSE-simdutf.txt`, `Source/WTF/LICENSE-simde.txt`, `LICENSE-dragonbox.txt`, `LICENSE-LLVM.txt`, `LICENSE-libc++.txt` |
| ICU 78.3 (Windows, aus den Quellen gebaut, `icu/source.json`) | Unicode-3.0 und weitere Abschnitte derselben Datei: ICU-Lizenz (1.8.1 bis 57.1), BSD-2/3 (Wörterbücher), ipadic, gemeinfrei (tz-Datenbank); Bauwerkzeuge von ICU4C (config.guess unter GPL mit Ausnahme, install-sh, nlohmann/json) stehen nicht in der Bibliothek (hergeleitet) | `LICENSE` des Tags `release-78.3` |
| boringssl (Gabel) | Apache-2.0 (der Testcode unter der Go-Lizenz wird nach der Datei nicht eingebaut) | `LICENSE`, `41bf9b59…` |
| libarchive 3.8.9 | BSD-2-Clause; Teile BSD-3-Clause, gemeinfrei, CC0 oder Apache-2.0 | `COPYING`, `27cbc782…` |
| zstd | BSD-3-Clause (gewählt; GPL-2.0 wird nicht genutzt) | `LICENSE`, `f8745da6…` |
| libjpeg-turbo 3.2.0 | BSD-3-Clause, IJG, Zlib | `LICENSE.md`, `c85e6b90…` |
| zlib-ng 2.3.3 | Zlib | `LICENSE.md`, `12731092…` |
| libwebp 1.6.0, lol-html (Gabel) | BSD-3-Clause | `COPYING` (Tag `v1.6.0`), `LICENSE` (`725ce499…`) |
| libspng 0.7.4, libuv (Gabel) | BSD-2-Clause; MIT, BSD-2-Clause (tree.h), ISC (inet) | `LICENSE`, `LICENSE-extra` (`80235811…`) |
| brotli, c-ares, libdeflate, ls-hpack, ls-qpack, mimalloc, lsquic | MIT (lsquic: dazu BSD-3-Clause aus Chromium) | je `LICENSE` oder `COPYING` am festen Stand |
| highway | Apache-2.0 oder BSD-3-Clause; CC0-1.0 für eine Datei | `LICENSE`, `2607d3b5…` |
| picohttpparser | Perl oder MIT (gewählt: MIT; der Text steht in der README) | `README.md`, `f4d94b48…` |
| sqlite 3.53.4 | gemeinfrei | Kopf von `sqlite3.c` im Bun-Baum |
| HdrHistogram_c | CC0-1.0 oder BSD-2-Clause | `LICENSE.txt`, `18c7a324…` |
| rust-argon2 3.0.0 (Pfad-Crate, gepatcht) | MIT oder Apache-2.0 | `LICENSE-MIT`, `LICENSE-APACHE`, `ed81866f…` |
| uSockets, uWebSockets (Gabel), TigerBeetle-Teile | Apache-2.0 | `packages/bun-usockets/LICENSE` |
| `__cxa_thread_atexit` (LLVM libc++abi) | Apache-2.0 WITH LLVM-exception | `LICENSE-LLVM.txt` aus WTF |
| zig-clap | MIT | `src/clap/LICENSE` |
| Mozilla-Wurzelzertifikate (NSS `certdata.txt`) | MPL-2.0 (Klasse `schwach`, Entscheid des Orchestrators 01.12.2026; Quellarchiv `certdata-bun-1.4.4.txt`) | Kopf von `packages/bun-usockets/certdata.txt` |
| 180 Rust-Crates (Obergrenze nach `Cargo.lock`) | 176 unter MIT, Apache-2.0, Zlib, BSD, Unlicense, CC0 oder einer Auswahl daraus; 4 unter MPL-2.0 (Klasse `schwach`, je ein Quellarchiv `<crate>-<fassung>.crate`): `cssparser`, `cssparser-macros`, `dtoa-short`, `selectors` (alle über lol-html) | `Cargo.lock` des Tags, je Crate `Cargo.toml` im `.crate`-Archiv (sha256 gleich dem Lock) |

Die Crates sind eine Obergrenze: Die `Cargo.lock` des Tags führt auch Crates für Tests, Benchmarks und andere Ziele (zum Beispiel
`criterion`, `wasm-bindgen`); welche davon in `bun.exe` stehen, ist nicht gemessen (`cargo` auf den Quellen von Bun lief nicht).
`r-efi` bietet LGPL-2.1-or-later nur als Wahl neben MIT und Apache-2.0. Das Rezept der beiden Sammeltexte (Lizenzdateien der
Crates, Kopf einer WebKit-Datei) ist `rust/paket/windows-x64/bun-vorrat.py`; zwei Läufe ergaben dieselbe sha256 (gemessen).

#### Bedingung 3: Pflichten im Paket

1. **Lizenztexte** unter `lizenzen\bun\`: 39 Dateien, je eine Zeile der Art `lizenz` mit Quelle `fremd:<name>:<fassung>:<sha256>` in
   `rust/paket/windows-x64/lieferumfang.txt` (Name, Fassung und sha256 jedes Texts stehen dort). Zwei Texte sind Sammeltexte aus
   dem Rezept: `lizenzen\bun\bun-crates-licenses.txt` (1 679 307 Byte, Lizenzdateien von 180 Crates) und
   `lizenzen\bun\webkit-bsd-kopf.txt` (1 453 Byte).
2. **Hinweis zur Ersetzbarkeit**: `lizenzen\bun\ersetzen.txt` aus `rust/paket/windows-x64/bun-ersetzen.txt` (Quelle `datei:`).
   Er sagt, dass `bun.exe` unverändert ist, welche Lizenzen sie trägt, wo die Quellen liegen und wie man die Datei ersetzt.
3. **Quellen** als gepinnte Archive, **am selben Ort wie die MSI-Datei**: Vorschlag für den Ort: der Ordner `quellen\` neben der
   MSI-Datei im Auslieferungsordner (nicht im Paket, nicht im Repository). Die Datei `fremd-quellen.txt` trägt je Archiv Name,
   Adresse, Größe und sha256 (gemessen am 01.12.2026 an der abgelegten Datei):

| Archiv | Adresse | Größe | sha256 |
|---|---|---|---|
| `bun-1.4.4-source.tar.gz` | `https://github.com/oven-sh/bun/archive/refs/tags/bun-v1.4.4.tar.gz` | 92 967 768 | `00ce37fa5ac393a7d225bcf847365982fceb818b56a19b6884fefd67918468ff` |
| `webkit-d6375c72-source.tar.gz` | `https://github.com/oven-sh/WebKit/tree/d6375c72affe0f70222cdcb45012b10f0bf3a9d5` | 308 540 472 | `9bcac50fc7caddd6470b66821160e292e92c319a6e1730336f9edf331134924d` |
| `tinycc-05f0fafa-source.tar.gz` | `https://github.com/oven-sh/tinycc/archive/05f0fafaa3be31e31d7b4b5c17dc60f62c991171.tar.gz` | 1 036 641 | `50750680312923a59fdd36ae41f7091d8e35e51909d0e0b25b0b33ea9534bc08` |

   Dazu die Quellen der MPL-2.0-Teile (Entscheid des Orchestrators, 01.12.2026; gilt nach dem Entscheid des Betreibers, 03.12.2026,
   alt: „vorläufig bis zur ersten Auslieferung“; gemessen am
   01.12.2026 an der geladenen Datei; die Crates tragen die Prüfsumme der `Cargo.lock` des Tags):

| Archiv | Adresse | Größe | sha256 |
|---|---|---|---|
| `certdata-bun-1.4.4.txt` | `https://raw.githubusercontent.com/oven-sh/bun/bun-v1.4.4/packages/bun-usockets/certdata.txt` | 1 356 175 | `3ec2b4d240dc12c747eaf450061db84af757c483bbda302f9e29ceb5d70be510` |
| `cssparser-0.36.0.crate` | `https://static.crates.io/crates/cssparser/cssparser-0.36.0.crate` | 56 357 | `dae61cf9c0abb83bd659dab65b7e4e38d8236824c85f0f804f173567bda257d2` |
| `cssparser-macros-0.6.1.crate` | `https://static.crates.io/crates/cssparser-macros/cssparser-macros-0.6.1.crate` | 7 914 | `13b588ba4ac1a99f7f2964d24b3d896ddc6bf847ee3855dbd4366f058cfcd331` |
| `dtoa-short-0.3.5.crate` | `https://static.crates.io/crates/dtoa-short/dtoa-short-0.3.5.crate` | 8 287 | `cd1511a7b6a56299bd043a9c167a6d2bfb37bf84a6dfceaba651168adfb43c87` |
| `selectors-0.33.0.crate` | `https://static.crates.io/crates/selectors/selectors-0.33.0.crate` | 65 530 | `feef350c36147532e1b79ea5c1f3791373e61cbd9a6a2615413b3807bb164fb7` |

   Der Text der MPL-2.0 liegt als `lizenzen\bun\mpl-2.0.txt` im Paket (Zeile `fremd:mpl-lizenz`); der Hinweis `lizenzen\bun\ersetzen.txt` nennt die
   fünf Archive. GitHub-Archive sind nicht dauerhaft bytegleich; deshalb legt die Auslieferung die Datei einmal ab, und die sha256 gilt für die
   abgelegte Datei. Für WebKit liefert GitHub kein Archiv („Content creation is blocked“, das Repository ist rund 13 GB groß,
   gemessen); das abgelegte Archiv entstand aus `git fetch --depth 1` des Stands, einem Sparse-Checkout ohne `LayoutTests`,
   `JSTests`, `PerformanceTests`, `ManualTests`, `TestExpectations`, `WebDriverTests`, `Websites` und `Tools` (470 896 Dateien,
   1,7 GB) und `tar` mit `gzip -n -6`. Dass `Tools` fehlt, ist hergeleitet unbedenklich (der Bau von JavaScriptCore läuft über
   `Source/` und `CMakeLists.txt`); es ist nicht an einem Bau geprüft.
4. Die Archive selbst kommen nicht ins Repository. Der Ablauf der Auslieferung legt sie in `quellen\` ab und prüft ihre sha256
   gegen `fremd-quellen.txt` (noch nicht eingebaut, OPEN 35 c).

#### Bedingungen 4 und 5: Pin, Ersetzen, rechtliche Prüfung

Der sha256-Pin von `bun.exe` bleibt (Zeile `fremd:bun:1.4.4:<sha256>` und Eintrag im Manifest). Eine ersetzte Datei weicht vom
Manifest ab, und der Prüfbefehl meldet das (hergeleitet aus dem Manifest, nicht an `bun.exe` gemessen). Der Hinweis sagt das und
erklärt, dass es das Ersetzen nicht verbietet. Das ist mit dem Recht zum Ersetzen nach LGPL-2.x verträglich (Entscheid des Betreibers,
03.12.2026, auf Grundlage der Einschätzung des Orchestrators vom 03.12.2026; Frage Bun 1 der Liste „Rechtliche Prüfung“ unter OPEN 34).
alt: „Ob das mit dem Recht zum Ersetzen nach LGPL-2.x verträglich ist, ist **nicht entschieden** und steht in der Liste „Rechtliche
Prüfung“ unter OPEN 34.“ **Es liegt kein Rechtsgutachten vor** (Herkunft: Entscheid des Orchestrators, 01.12.2026; Entscheid des
Betreibers, 03.12.2026). Der Entscheid gilt. alt: „Der Entscheid ist vorläufig bis zur ersten Auslieferung.“

#### Rechtliche Prüfung: Antworten und zwei Maßnahmen (Nachtrag 03.12.2026)

Herkunft: Entscheid des Betreibers, 03.12.2026, auf Grundlage der Einschätzung des Orchestrators vom 03.12.2026. Die Antworten sind aus
den Lizenztexten hergeleitet. **Es gibt kein Rechtsgutachten.** Die neun Fragen und ihre Antworten stehen in OPEN 34 (Liste „Rechtliche
Prüfung“). Zwei Antworten tragen nur mit einer Maßnahme, die vor der ersten Auslieferung an Dritte gebaut und im Tor `paket` geprüft ist:

1. **Lizenztexte der zwölf Crates ohne Lizenzdatei (Frage Bun 3).** Die zwölf Crates stehen in OPEN 34 (e iv): `anes`, `blake2b_simd`,
   `enum-map`, `enum-map-derive`, `r-efi`, `selectors`, `wasip3`, `wasm-encoder`, `wasm-metadata`, `wasmparser`, `wit-component`,
   `wit-parser`. Je Crate steht in `rust/paket/windows-x64/fremd-crates.txt` unter ihrem Record `C` ein Record `N | bun | <crate> | <fassung>`
   (das Rezept `bun-vorrat.py` schreibt ihn, wenn das Archiv keine Lizenzdatei hat). Der Record `P` von Bun in `fremd-verzeichnis.txt` nennt
   mit `crates-nachtrag=lizenzen/bun/crates-ohne-lizenzdatei.txt` das Ziel; die Positivliste trägt dazu die Zeile
   `lizenz lizenzen/bun/crates-ohne-lizenzdatei.txt datei:paket/windows-x64/bun-crates-ohne-lizenzdatei.txt`. Die Datei hat je Crate einen
   Abschnitt `=== <crate> <fassung> ===` mit der Zeile `Licence chosen: <SPDX-Kennung>`, dem Standardtext dieser Lizenz und dem
   Copyright-Vermerk der Crate. Gewählt ist MIT, wo der Ausdruck die Wahl lässt; `selectors` trägt MPL-2.0. Die Standardtexte liegen unter
   `rust/paket/spdx/` (SPDX License List 3.27.0, `https://github.com/spdx/license-list-data`, Ordner `text/`, geladen am 03.12.2026):
   `MIT.txt` sha256 `b05785f9f18e6716bab63424b11454513b9943a222595b70411009202fc592b5`, `MPL-2.0.txt` sha256
   `66a3107d5ad6a058aab753eaac2047ccb2ed0e39465dd0fe5844da3e300d5172` (gleich dem Text `lizenzen/bun/mpl-2.0.txt`). Die Vermerke stammen aus den
   Archiven von crates.io (sha256 gleich `fremd-crates.txt`, gemessen am 03.12.2026): `Cargo.toml` (Feld `authors`), `AUTHORS` (r-efi),
   die Köpfe von `src/lib.rs` (enum-map, enum-map-derive, wasmparser) und `README.md` (anes); ohne Autoren (wasip3, wasm-metadata) nennt der
   Vermerk die Beitragenden des Repositorys aus dem Feld `repository`. Mailadressen sind weggelassen.
   **Prüfung:** `bau.py fremd` (Funktion `crate_nachtrag_pruefen`) ist rot mit `crate_text_fehlt`, wenn ein Record `N` keinen Record `C`
   hat, `crates-nachtrag=` fehlt oder nicht auf eine Zeile `datei:` unter `lizenzen/` zeigt, die Datei fehlt, ein Abschnitt fehlt, die
   gewählte Lizenz kein Glied des Ausdrucks oder nicht erlaubt ist, der Standardtext unter `rust/paket/spdx/` fehlt oder der Abschnitt
   ihn nicht mit einer Zeile `Copyright` enthält (beim Text mit Platzhalter an dessen Stelle, sonst davor). Fälle und Gegenproben:
   `test_bau.py`, Klasse `FremdEchteListe` (die echten zwölf, je Fall rot und die echten Dateien grün) und Klasse `PaketTor` (das Tor rot
   ohne Abschnitt, grün mit ihm).
2. **Datei der Drittkomponenten (Frage Microsoft 1).** Das Paket trägt `lizenzen/drittkomponenten.txt` (Quelle
   `datei:paket/windows-x64/drittkomponenten.txt`). Der Eintrag `=== Microsoft Visual C++ Runtime ===` nennt das Merge Module
   `Microsoft_VC143_CRT_x64.msm`, verweist auf die Lizenzbestimmungen von Microsoft
   (`https://visualstudio.microsoft.com/license-terms/vs2022-ga-community/`) und auf `lizenzen\microsoft\hinweis.txt` und nennt die zwei
   Bedingungen: kein Zurückentwickeln und keine Weitergabe außerhalb des Programms. Weitere Einträge nennen Bun und die Stückliste der
   Rust-Bibliotheken. Ein Lizenzdialog in der MSI ist nicht nötig; bei der stillen Installation nimmt die Organisation die Bedingungen
   über ihre Admins an (hergeleitet). **Prüfung:** `bau.py lieferliste` (Funktion `drittkomponenten_pruefen`) ist rot, solange die Liste
   des Merge Modules besteht und die Positivliste nicht genau eine Zeile `lizenz lizenzen/drittkomponenten.txt datei:<pfad>` hat oder die
   Datei fehlt (`drittkomponenten_fehlt`), oder wenn der Eintrag fehlt oder eine der Angaben `Microsoft_VC143_CRT_x64.msm`, die Adresse der
   Bestimmungen, „nicht zurueckentwickelt“ und „nur als Teil von Werkbank weitergegeben“ nicht in ihm steht (`drittkomponenten_eintrag`).
   Fälle und Gegenproben: `test_bau.py`, Klassen `Lieferliste` und `PaketTor`.
   Seit dem 05.12.2026 nennt die Datei auch OpenSSL 3.6.3, statisch in `bin/modellweg.exe` aus der Crate `openssl-src`
   300.6.1+3.6.3; die drei Lizenztexte liegen unverändert unter `lizenzen/openssl/` (Entscheid des Orchestrators, 05.12.2026; OPEN 54).

Das Tor `notices` (`rust/gates.sh`) bleibt unverändert: Es prüft nur übernommenen Code in eigenen Crates, keine gelieferte Fremddatei.

**Quellenform `fremd:` (Erweiterung der Positivliste).** Die Positivliste des Windows-Pakets kennt eine vierte Quellenform:
`fremd:<name>:<fassung>:<sha256>`. `name` hat die Form `[a-z0-9][a-z0-9._-]{0,63}`, `fassung` die Form `[0-9A-Za-z.+-]{1,64}`, `sha256`
64 Zeichen `[0-9a-f]`. Die Prüfsumme ist die der Datei, wie sie im Paket liegt, nicht die des Archivs. Adresse, Archiv und
veröffentlichte Prüfsumme stehen in diesem Abschnitt. Der Bau lädt nichts aus dem Netz: Er nimmt die Datei aus einem Vorrat des
Bauhosts, vergleicht ihre sha256 mit der Zeile und endet bei einer Abweichung mit Exit 65. Eine Quelle `fremd:` ist keine Crate:
`kreuzbau-crates.py` prüft ihre Form und überspringt sie; der Prüfer `bau.py fremd` (Bedingung 1) prüft jede Zeile gegen die
Liste und das Verzeichnis. Die Datei selbst liegt nie im Repository. Die Datei `lieferumfang.txt` trägt die Zeile des Programms,
39 Zeilen der Art `lizenz` mit Quelle `fremd:` (je Lizenztext eine) und eine Zeile der Art `lizenz` mit Quelle `datei:` für den
Hinweis. Die Zeilen der ersten Fassung, die mit gleichem Namen, gleicher Fassung und gleicher sha256 bleiben:

```
programm lib/bun/bun.exe fremd:bun:1.4.4:cb1d8e6564e655e49d30cead359750a1cbbd12f42651caa4b62244d7bd93c244
lizenz lizenzen/bun/license.md fremd:bun-lizenz:1.4.4:362fe32c954ec829240bd7429c53d705eef08c6bfa45ffc2d02005f857cba4dd
lizenz lizenzen/bun/webkit-copying.lib fremd:webkit-lgpl:d6375c72affe0f70222cdcb45012b10f0bf3a9d5:5094ecb9c9dcd0eadc34f3c11511d9b5535063032bc150164ecd1a5d5a445547
lizenz lizenzen/bun/tinycc-copying fremd:tinycc-lgpl:05f0fafaa3be31e31d7b4b5c17dc60f62c991171:512d2d21b6b3384ba64781abb0208a1b87740bc31e2df48e2b206ddb7e4d5779
```

Die Referenz (`spec/paket/referenz.py`), die Fälle (`bau-faelle.py`) und die Gegenprobe kennen die Form noch nicht (OPEN 35).

**Quellenform `fremd-ordner:` (Entscheid des Orchestrators, 01.12.2026; gilt mit dem Bun-Entscheid nach dem Entscheid des Betreibers,
03.12.2026; alt: „vorläufig bis zur ersten Auslieferung“).** pi (OPEN 36) besteht aus
89 Dateien, die das Muster `*.js` der Ausschlussliste träfe. Statt 89 Zeilen der Positivliste gibt es eine fünfte Quellenform für einen Ordner
aus einem gepinnten Archiv: `fremd-ordner:<name>:<fassung>:<sha256>`, Art `daten`, `name` und `fassung` mit den Formen von `fremd:`
(Namen von `fremd:` und `fremd-ordner:` bilden einen Namensraum), das Ziel ist der Ordner ohne `/` am Ende, die `sha256` ist die der
**Ordnerliste**. Die Ordnerliste ist die Datei `rust/paket/<plattform>/fremd-ordner-<name>.txt`: eine Zeile `<sha256>  <pfad>` je Datei
(sha256 der Datei, zwei Leerzeichen, Pfad unter dem Ordner in der Schreibung des Archivs, Zeichen `[A-Za-z0-9._-]` und `/`, kein Segment
`.` oder `..` und keines mit `.` am Ende), nach Pfad sortiert (Bytefolge), kein Pfad doppelt (ohne Rücksicht auf die Schreibung, wie im
Manifest), Kommentarzeilen mit `#`. Damit ist jede Datei durch die Liste und die Liste durch die Zeile der Positivliste gepinnt; das Archiv
selbst liegt nie im Repository. Der Bau wandelt die Zeile in je einen Eintrag der Art `daten` im Manifest um (Pfad `<ordner>/<pfad>` in
Kleinschrift, sha256 und Größe der Datei aus dem Vorrat des Bauhosts) und endet bei einer Abweichung der sha256 einer Datei mit Exit 65;
**dieser Teil des Baus fehlt noch** (OPEN 35 c). Die Pfade der Dateien müssen die Pfadregeln des Manifests bestehen (Prüfer: `ordner_form`).

Die Zeile ist wie ein Programm zu behandeln: Sie braucht einen Eintrag `P` und Teile `T` im Verzeichnis der Lizenzen (sonst
`ohne_verzeichnis`). **Die Zeile für pi steht noch nicht in der Positivliste**, weil das Verzeichnis der gebündelten Teile von pi nicht
erstellt ist (OPEN 36); sie würde heute allein `ohne_verzeichnis` ergeben (Test `FremdEchteListe`). Die Ordnerliste von pi liegt schon unter
`rust/paket/windows-x64/fremd-ordner-pi-buendel.txt`: das Bündel `dist/bundle/` des npm-Archivs `@earendil-works/pi-coding-agent` 1.7.0
(sha256 des Archivs `cb031ff39b75d042797d748033987dd9c0e567373397172c0b4ed661d0bf4824`, gemessen), 89 Dateien, 10 128 623 Byte, alle `.js`,
gemessen am 01.12.2026 durch Lesen des Archivs im Speicher (nichts entpackt, nichts ausgeführt). Die Zeile wird dann lauten:
`daten lib/pi/dist/bundle fremd-ordner:pi-buendel:1.7.0:<sha256 der Ordnerliste>`. 73 der 89 Namen enthalten Großbuchstaben (gemessen); das Manifest führt sie in
Kleinschrift, unter Windows gilt die Dateisuche ohne Rücksicht auf die Schreibung (hergeleitet, nicht an Bun gemessen).

**Kollision der Schreibung (Entscheid des Orchestrators, 01.12.2026, Punkt 5).** Eine Kollision ohne Rücksicht auf die Schreibung ist rot.
Der Prüfer `bau.py fremd` meldet: zwei Pfade der Ordnerliste, die sich nur in der Schreibung unterscheiden (`ordner_doppelt`); ein Ziel der
Positivliste, das in Kleinschrift im Ordner liegt, der Ordner selbst ist oder über ihm liegt (`ordner_kollision`); ein Ziel der Zeile
`fremd-ordner:` mit Großbuchstaben (`ordner_form`). Ein Nachbar wie `lib/pi/dist/bundle2/` kollidiert nicht. Fälle und Gegenproben:
`rust/paket/test_bau.py`, Klasse `FremdOrdner` (synthetisch) und `FremdEchteListe` (die echte Ordnerliste von pi mit einem Namen in
anderer Schreibung und mit einer Zeile unter dem Ordner; Gegenprobe die echte Liste allein, die nur `ohne_verzeichnis` ergibt). Die Zeile für
pi kommt erst mit dem Verzeichnis seiner Teile in die Positivliste; ein Test hält Zeile und Verzeichnis zusammen.

**Ausnahme in der Ausschlussliste.** Die Ausschlussliste des Windows-Pakets liegt unter `ausschluss.txt` im Ordner `windows-x64` der Paketlisten
(seit dem Nachtrag „Ausschlussliste und LocalDumps des Windows-Pakets“; alt: „sie ist noch nicht angelegt (OPEN 35 d)“); der Prüfer verlangt
sie, sobald eine Zeile `fremd-ordner:` besteht (sonst `liste_fehlt`), und `bau.py lieferliste` verlangt sie immer. Ihr Muster
`*.js` bleibt allgemein. Die einzige Ausnahme ist eine Zeile `!<ordner>/  # <grund>` (Grund mit mindestens 12 Zeichen): Sie hebt für Pfade
unter genau diesem Ordner die Endungsmuster `*.<endung>` auf und sonst nichts; Pfad-, Ordner- und `crate:`-Muster gelten weiter. Der Prüfer
verlangt, dass jede Ausnahme genau den Ordner einer Zeile `fremd-ordner:` nennt (nicht einen Elternordner, nicht einen Unterordner;
sonst `ausnahme_ohne_ordner`), und dass keine Datei der Ordnerliste die Ausschlussliste trifft (`ordner_ausgeschlossen`). Für pi lautet die Zeile
`!lib/pi/dist/bundle/  # the bundle of pi is pinned file by file in its folder list`. Z3 gilt damit für diesen Ordner mit dieser Ausnahme: Skripte
liegen im Paket nur dort und nur mit der sha256 jeder Datei. Die Referenz (`ausschluss_lesen`, `trifft`) kennt die Zeile mit `!` nicht; der
Prüfer liest sie selbst und gibt der Referenz nur die übrigen Zeilen (OPEN 35 a).

**jiti für pi (Nachtrag 04.12.2026; Vertrag gate, Abschnitt 9 und OPEN 1, M3).** pi lädt eine Erweiterung (`-e`, also die Hülle des
Gate) nur mit dem Paket `jiti`; ohne jiti meldet pi `Cannot find module 'jiti'` (Vertrag gate, M3), und ein Lauf mit einer Nachricht
endet mit rc 1 ohne Modellaufruf (Vertrag gate, Abschnitt 9). pi 1.7.0 und 1.8.0 verlangen in ihrer `package.json` genau `jiti` 2.7.0.
pi sucht jiti im Ordner `node_modules/` über `dist/bundle/` und findet es unter `<pi>/node_modules/jiti/` (gemessen am Mac und auf einem
Linux-Rechner mit pi 1.7.0 und 1.8.0, je unter Node und Bun). Pfad im Paket: Windows `lib/pi/node_modules/jiti/` neben
`lib/pi/dist/bundle/`. Das deb liefert heute kein pi (OPEN 36 a: unter Linux installiert die Person pi mit npm, das jiti als Abhängigkeit
mitbringt, hergeleitet). Liefert das deb künftig das Bündel von pi, liegt jiti unter `usr/lib/werkbank/pi/node_modules/jiti/` neben
`usr/lib/werkbank/pi/dist/bundle/`; das ist offen (OPEN 36). alt: „und läuft ohne die Hülle weiter (gemessen am Mac unter Node 26.13)“;
„findet jiti unter `lib/pi/node_modules/jiti/` neben `lib/pi/dist/bundle/` (gemessen am Mac …)“.
Herkunft: das npm-Archiv `https://registry.npmjs.org/jiti/-/jiti-2.7.0.tgz`, 427 320 Byte, sha256
`8dd0d365fb49c0e7cc42d6a00df6fb2da9056fc24492094346fc34ecdbcf28ca` (gemessen). Die Ordnerliste liegt unter
`rust/paket/windows-x64/fremd-ordner-jiti.txt`: 16 Dateien, 1 751 293 Byte, gemessen am 04.12.2026 durch Lesen des Archivs im Speicher.
Die Zeile wird lauten: `daten lib/pi/node_modules/jiti fremd-ordner:jiti:2.7.0:<sha256 der Ordnerliste>`, mit der Ausnahme
`!lib/pi/node_modules/jiti/  # <grund>`. Sie kommt **zusammen mit der Zeile für pi** in die Positivliste, weil pi ohne jiti keine Hülle
lädt; ein Test hält beide Zeilen zusammen (`FremdEchteListe.test_the_line_of_jiti_comes_only_with_the_line_of_pi`). Wie bei pi fehlt das
Verzeichnis der Teile: `dist/babel.cjs` bündelt die Pakete von Babel und weitere, `dist/jiti.cjs` bündelt unter anderem `mlly`; die Zeile
ergäbe heute allein `ohne_verzeichnis` (Test `FremdEchteListe.test_the_folder_list_of_jiti_is_well_formed_and_passes_the_checker`; OPEN 36).
In der Stückliste steht jiti mit der Herkunft `registry.npmjs.org`; Stufe 4 erlaubt sie heute nicht, die Ausnahme braucht eine Änderung
der Referenz wie für Bun (OPEN 35).

**Quellenform `eigen:` (Nachtrag 04.12.2026; Vertrag gate, E2 und OPEN 7).** Eigene Dateien des Projekts, die ein Endungsmuster der
Ausschlussliste träfe, kommen nur über diese Form ins Paket: `daten <ziel> eigen:<pfad>:<sha256>`. `pfad` liegt unter `rust/`, Zeichen
`[A-Za-z0-9._-]` mit Trenner `/`, kein Segment `.` oder `..`; `sha256` ist die der Datei im Arbeitsbaum, 64 Zeichen in Kleinschrift. Die
Art ist immer `daten`. Erlaubt sind nur die Ziele der Menge `EIGEN_ZIELE` in `rust/paket/bau.py` (sonst `eigen_ziel`). Heute sind das die
Hüllen von pi und opencode um `wb-gate` (Vertrag gate, Abschnitt 9). Eine weitere Hülle bringt je Plattform eine Zeile in `EIGEN_ZIELE`,
in der Positivliste und in der Ausschlussliste; keine bestehende Zeile ändert sich, und keine Prüfung zählt die Ziele.

| Datei im Arbeitsbaum | Ziel Ubuntu | Ziel Windows | sha256 |
|---|---|---|---|
| `huellen/pi/wb-gate.js` | `usr/lib/werkbank/gate/pi/wb-gate.js` | `lib/gate/pi/wb-gate.js` | `9c71a103dc4febb4c830685d54c51ec9f3030ca0a46f0d20d97c4cf7c08dbacf` |
| `huellen/opencode/wb-gate.js` | `usr/lib/werkbank/gate/opencode/wb-gate.js` | `lib/gate/opencode/wb-gate.js` | `a8a3015aee48956ca8f1c276d5e254907b2b803605e58d97c74646b316277b0d` |

Herkunft: eigene Dateien des Projekts, pi in Fassung 4, opencode in Fassung 1 (Kopf der Datei). Fassung 2 der Hülle von pi schreibt
die Zeile für den Vorlauf des Starts (Vertrag `start`, „Ladebeleg der Hülle von `pi`“). alt: „Fassung 1 (Kopf der Datei)“, sha256 von
pi `c3b7b75b77cb6b0b690c010aabe3568f79fd6581d8ea912bb84210e14df27262`. Fassung 3 legt unter Windows die Marke des Ladens (Vertrag gate,
Abschnitt 9). alt: „pi in Fassung 2“, sha256 von pi `e9d86c7326ca113de1a51aff5678b8ef27958ab7511f5792b93cf218ecaec832`. Fassung 4 sperrt `bash`, solange die Einstellungen von pi `shellCommandPrefix` oder `shellPath` nennen (Vertrag gate, Abschnitt 9). alt: sha256 von pi in Fassung 3 `87b52e19a20fc60233a99fc053586f34f26ba1df703dae286b752e36d614d201`. Fassung 6 nimmt den Wert der Marke
unter Windows vom Vorlader (Vertrag gate, Abschnitt 9). alt: sha256 von pi in Fassung 5
`08f55bd0a1265dff18110f3b4fb3729fd57ea3a3c36941d1186c7d05a5741989`. Die sha256 der Tabelle ist gemessen (`shasum -a 256`); maßgeblich ist
die Zeile der Positivliste, und der Prüfer vergleicht sie mit der Datei. Ändert sich eine Hülle, ändern sich ihre Zeilen in beiden
Positivlisten und diese Tabelle.

Jedes Ziel einer Zeile `eigen:` braucht seine Ausnahme `!<ziel>  # <grund>` in der Ausschlussliste (Grund mit mindestens 12 Zeichen);
ohne sie trifft `*.js` das Ziel (`ausschluss_getroffen`). Die Ausnahme nennt genau eine Datei: kein `/` am Ende, kein `*`, Kleinschrift,
die Zeichen eines Pfads (sonst `ausschluss_form`). Sie hebt nur die Endungsmuster für genau diese Datei auf. Ein Nachbar im selben Ordner
bleibt getroffen, Pfad-, Ordner- und `crate:`-Muster gelten weiter. Jede Ausnahme `!<pfad>` nennt das Ziel einer Zeile `eigen:` (Stufe 5a
der Gegenprobe, `ausnahme_ohne_eigen`); eine Ausnahme für eine Datei mit der Quelle `datei:` ist rot. Eine Ausnahme für eine Datei hebt nie
einen Ordner auf: `!lib/p/b` ohne `/` ist die Form für eine Datei.

Der Bau prüft die Zeilen `eigen:` vor dem Stufen (deb: `befehl_stufen`, Windows: `befehl_stufen_windows`), kopiert die Datei und
vergleicht die sha256 nach dem Kopieren; bei einer Abweichung endet er mit 65 und `paket.eigen_sha`. Der Prüfer `bau.py lieferliste`
meldet die Codes `eigen_form`, `eigen_ziel`, `eigen_fehlt`, `eigen_sha` und `ausnahme_ohne_eigen` (Tabelle im Nachtrag „Ausschlussliste
und LocalDumps des Windows-Pakets“). Die Referenz (`liste_lesen`, `ausschluss_lesen`, Stufe 5a) kennt die Form `eigen:` und die Ausnahme
`!<pfad>`; die Ausnahme `!<ordner>/` kennt sie weiter nicht (OPEN 35 a). Fälle: `liste-gueltig-huelle`, `liste-gueltig-huelle-linux`,
`liste-huelle-ohne-ausnahme`, `liste-ausnahme-*`, `liste-form-eigen-*`, `liste-eigen-quelle-fehlt`. Tests in `rust/paket/test_bau.py`:
`Lieferliste.test_the_shells_need_their_exception_and_their_pinned_file`,
`Lieferliste.test_the_real_shells_are_exactly_the_targets_of_the_contract`, `FremdOrdner.test_a_file_exception_does_not_lift_a_folder`, `Bau.test_the_deb_stages_the_shells_with_their_pinned_sha256`, der
Stufentest von `MsiBau` und die Klasse `Huellen` (G-21 und G-22 gegen die echten Hüllen).

**Stückliste (Z4).** Bun ist keine Bibliothek von `crates.io`. Die Stückliste bekommt eine Zeile
`bun<TAB>1.4.4<TAB><lizenz><TAB>github.com/oven-sh/bun`. Der Lizenzausdruck hängt an OPEN 34. Stufe 4 der Stückliste
(`paket.stueckliste_herkunft`) erlaubt diese Herkunft heute nicht; die Ausnahme braucht eine Änderung der Referenz (OPEN 35), wie für
`bubblewrap` mit `ubuntu-archiv`.

**Manifest.** `lib/bun/bun.exe` steht mit Größe und sha256 in `dateien` wie jede andere Datei. Das Manifest braucht kein neues Feld.

**Startform.** Was „Lauf starten“ unter Windows für pi startet, steht in Vertrag 1, Abschnitt „Plattformen in Fassung 1“, Nachtrag
„pi unter Windows: Start mit Bun“.

### Fremdlaufzeiten (A193; Nachtrag 15.12.2026)

A193 verlangt für jede Laufzeit, die das Paket liefert oder voraussetzt, die Fassung, die sha256, die Lizenz, die Herkunft und den Updateweg.
Eine Liste führt sie, ein Tor gleicht sie mit den Stellen ab, die dieselben Tatsachen schon nennen, und ein Skript sagt, wann eine Fassung von
Node die Sperre der Werkzeuge von copilot lösen könnte. Die Liste liegt nicht im Lieferumfang.

**Datei.** `rust/paket/laufzeiten.txt`. Nur ASCII und LF; `#` am Zeilenanfang und Leerzeilen zählen nicht. Eine Zeile je Laufzeit und Plattform,
neun Felder, getrennt durch `|`, kein Feld leer, kein `|` im Feld:

`L | <name> | <plattform> | <art> | <fassung> | <sha256> | <lizenz> | <herkunft> | <updateweg>`

| Feld | Inhalt |
|---|---|
| `<plattform>` | `windows-x64` oder `ubuntu-26.04-x64` |
| `<art>` | `geliefert` (das Paket trägt die Datei; heute nur `bun`) oder `vorausgesetzt` (die Maschine hat sie) |
| `<sha256>` | 64 kleine Hexziffern, oder das feste Wort `nicht-festgelegt` |

**Das feste Wort (Entscheid des Orchestrators, 15.12.2026, Variante (a)).** Für die Node der Firma, die Node im Paket von copilot und
`python3` legt das Paket keine Datei fest. Dort steht `nicht-festgelegt`, und zwar nur bei `node`, `node-copilot` und `python3` mit der Art
`vorausgesetzt`. Als Fassung steht das Wort nur bei `node-copilot` und `python3`; bei `node` steht die Mindestfassung der Linie. Gewählt ist (a),
weil eine feste sha256 jedes Update der Firma, des Herstellers oder der Distribution als Sperre des Starts behandelte, entgegen PG-2 und PG-3.
Verworfen: (b) die sha256 einer geprüften Fassung (sie sagte nichts über die Datei auf dem Rechner der Firma) und (c) ein Start, der eine feste
sha256 prüft.

**Die Zeilen heute.**

| Name | Plattform | Art | Fassung | Pflege |
|---|---|---|---|---|
| `bun` | windows-x64 | geliefert | 1.4.4, sha256 der Zeile `fremd:bun:` | neues Paket: Zeile `fremd:bun`, Verzeichnis und Lizenztexte erneuern, dann diese Zeile angleichen |
| `node` | ubuntu-26.04-x64 | vorausgesetzt | je Linie die Mindestfassung aus `node-mindest.txt` (22.24.0, 24.24.0, 26.15.0), eine Zeile je Linie | die Firma spielt Sicherheitsupdates ein; ein neues Paket hebt die Mindestfassung in `node-mindest.txt` und hier an (PG-3) |
| `node-copilot` | beide | vorausgesetzt | nicht-festgelegt; zuletzt gemessen Node 24.22.3 in copilot 1.0.117 | der Hersteller mit den Updates von copilot; das Paket prüft und hebt sie nicht an (PG-2) |
| `opencode` | beide | vorausgesetzt | 1.19.5, sha256 der Konstanten `OPENCODE_SHA256` und `OPENCODE_WINDOWS_SHA256` in `crates/lauf/src/gate.rs`; das Programm bringt Bun 1.4.4 mit | neue Konstante in `gate.rs`, neues Paket, diese Zeile; der Start vergleicht die Summe (Vertrag `start`, Abschnitt opencode) |
| `python3` | ubuntu-26.04-x64 | vorausgesetzt | nicht-festgelegt; das Paket `python3` steht in `Depends` | die Distribution über `apt` |

`ripgrep` steht mit seiner Zeile `fremd:ripgrep:` in der Positivliste des Windows-Pakets und nicht in dieser Liste; das ist die feste Ausnahme des
Tors. Es ist ein Suchprogramm und keine Laufzeit; seine Summe und Lizenzen hält `bau.py fremd` (Abschnitt „Geliefertes Suchprogramm ripgrep“).

**Herkunft der Werte.** Lizenz, Herkunft und die Bun-Fassung in opencode sind an den Quellen gelesen, nicht aus einem Plan übernommen. Die
Lizenz von opencode (MIT) steht im npm-Paket `opencode-ai` 1.19.5; die Plattformpakete tragen kein Lizenzfeld. Die beiden Programme aus den
npm-Paketen `opencode-linux-x64` und `opencode-windows-x64` 1.19.5 tragen genau die sha256 der Konstanten und enthalten die Zeichenfolge
„Bun v1.4.4“ (gemessen am 15.12.2026 an den entpackten Paketen; die Programme liefen nicht). Die Lizenz von Node steht im Kopf der
`LICENSE` des Projekts (MIT-Text), die von copilot in `LICENSE.md` des Projekts („GitHub Copilot CLI License“, eine eigene Lizenz, im npm-Feld
„SEE LICENSE IN LICENSE.md“). Für CPython ist `PSF-2.0` hergeleitet: Die `LICENSE` des Projekts beschreibt die Lizenzen der PSF; ihren
Text habe ich nicht Zeile für Zeile gelesen.

**Das Tor.** `bau.py lieferliste` ruft die Funktion `laufzeiten_pruefen` nach `lieferliste_pruefen`; `./gates.sh paket` ruft den Befehl
einmal je Lauf und bleibt unverändert. Die Funktion steht nicht in `lieferliste_pruefen`, damit deren Testbäume gelten. Codes
(Ausgabe `paket.<code>`, Exit 65):

| Code | Rot, wenn |
|---|---|
| `laufzeit_fehlt` | die Datei fehlt oder eine Pflichtzeile fehlt (`bun` unter Windows, `node-copilot`, `opencode` und `python3` je Plattform nach der Tabelle) |
| `laufzeit_form` | Feldzahl, leeres Feld, unbekannte Plattform oder Art, Art passt nicht zum Namen, doppelte Zeile, sha256 oder das feste Wort an falscher Stelle, CR oder Nicht-ASCII |
| `laufzeit_bun` | Fassung oder sha256 weicht von der Zeile `fremd:bun:` in `lieferumfang.txt` ab, oder diese Zeile ist nicht genau einmal da |
| `laufzeit_opencode` | die sha256 weicht von `OPENCODE_SHA256` oder `OPENCODE_WINDOWS_SHA256` ab, oder die Konstante steht nicht genau einmal in `gate.rs` |
| `laufzeit_node` | die Linien und Fassungen von `node` weichen von `node-mindest.txt` ab |
| `laufzeit_unbekannt` | eine Zeile `programm … fremd:<name>:` in einer Positivliste hat weder eine Laufzeitzeile für diese Plattform noch steht `<name>` in der festen Ausnahme `ripgrep` |

Wer opencode oder Bun anhebt, muss künftig auch die Liste ändern; das ist gewollt. Kein Crate ist berührt: Das Tor liest `gate.rs` nur.

**Prüfung auf libuv (`rust/paket/node-libuv.py`).** Kein Teil des Tors, nicht im Paket, nur Standardbibliothek. Aufruf:
`python3 -I node-libuv.py <index.json>` mit einer gespeicherten Kopie von `https://nodejs.org/dist/index.json`. Es nennt je Linie von Node die erste
Fassung mit libuv ab 1.53.0 und vergleicht Fassungen als Zahlen, nicht als Text. Es lädt nichts und startet nichts. Exit 0: mindestens eine
Fassung; 1: keine; 64: falscher Aufruf; 65: falsche Form der Datei. Das Feld heißt `uv`. An einer echten Kopie gelesen (15.12.2026): 890 Einträge,
65 ohne `uv` (die ältesten Fassungen), 89 mit zweiteiligem `uv` (`0.10`), die Fassungen `v27.0.0-alpha.*` mit Zusatz; darum überspringt das Skript
Einträge ohne `uv` und Vorabfassungen und liest `1.53` als 1.53.0. Das höchste `uv` der Kopie war 1.52.1; das Skript endete mit 1. Das ist der
Stand, der OPEN 9 des Vertrags `windows-einschluss` stützt: Keine Fassung von Node löst die Sperre. Grenze: Die Node im Paket von copilot sieht
das Skript nicht. Ihre libuv misst erst ein Lauf mit der neuen Fassung. Heute weist nur der Hinweis der Plattform (`crates/lauf/src/plattform.rs`) darauf hin, dass
copilot unter Windows nur für Gespräch und Planung taugt.

**Fälle.** `test_bau.py`: Klasse `Laufzeiten` (die echten Dateien grün; je Code mindestens ein roter Fall in einem Wegwerfbaum, danach wieder
grün; der Befehl `lieferliste` endet ohne die Datei mit 65) und Klasse `NodeLibuv` (1.52.1 zählt nicht, 1.53.0 und 1.100.0 zählen; Zahlen statt
Text; zweiteiliges `uv`; Eintrag ohne `uv`; Vorabfassung; leere Liste, kaputtes JSON, fehlende oder falsche Felder; falscher Aufruf).

### Geliefertes Suchprogramm ripgrep (Windows, Nachtrag 10.12.2026)

Herkunft: Entscheid des Orchestrators, 10.12.2026 (Punkt a). opencode und pi rufen `rg` mit bloßem Namen auf. Das Paket liefert darum
eine eigene `rg.exe`. Vorgesehen ist, dass der Startablauf (`lauf`, nicht dieser Vertrag) ihren Ordner vorn in den PATH des Einschlusses
setzt; so fände der Harness nie eine Datei des Agenten, und er lüde nichts nach. Diesen Schritt gibt es noch nicht (OPEN 59, Empfänger
`lauf`); bis dahin bleibt `rg.exe` ungenutzt, und pi und opencode finden `rg` über den PATH, den der Agent beeinflusst. Ziel ist `lib/rg/rg.exe` (Entscheid des Orchestrators, 10.12.2026): ein
eigener Ordner, der nur `rg.exe` enthält, damit der PATH-Eintrag kein anderes Programm des Pakets sichtbar macht; `bin\` bleibt außerhalb.
Die Datei folgt der Quellenform `fremd:` wie Bun (Abschnitt „Gelieferte Laufzeit Bun für pi (Windows)“): Zeile der Positivliste,
Verzeichnis, Crates, Lizenztexte unter `lizenzen/rg/`, Prüfer `bau.py fremd`. Kein Binärblob liegt im Repository; der Bau nimmt die Datei
aus dem Vorrat des Bauhosts und vergleicht die sha256 der Zeile (OPEN 35 c gilt wie für Bun).

**Feste Fassung.** Gemessen am 10.12.2026 am Mac (`curl`, `shasum -a 256`, `unzip`, `strings`; die Datei wurde nicht ausgeführt):

| Angabe | Wert |
|---|---|
| Fassung | ripgrep 16.0.0, veröffentlicht am 22.11.2026; die neueste Veröffentlichung ohne Vorabkennung (`https://api.github.com/repos/BurntSushi/ripgrep/releases`) |
| Archiv | `https://github.com/BurntSushi/ripgrep/releases/download/16.0.0/ripgrep-16.0.0-x86_64-pc-windows-msvc.zip`, 1 782 487 Byte |
| sha256 des Archivs | `f418ae83e63046a94a7b5f3a44bf3a169f66e689164856ecee02547131c73931`, gleich der Datei `ripgrep-16.0.0-x86_64-pc-windows-msvc.zip.sha256` derselben Veröffentlichung und dem Feld `digest` der GitHub-API |
| Inhalt des Archivs | `rg.exe`, `COPYING`, `LICENSE-MIT`, `UNLICENSE`, `README.md`, `doc/` und `complete/`; das Paket nimmt nur `rg.exe` und die drei Lizenzdateien |
| sha256 von `rg.exe` | `a140ac0ec5346e6aa59e13bdb09f001237632bafcede54c13b885e08efcecf64`, 4 074 496 Byte |
| Ziel im Paket | `lib/rg/rg.exe`, Art `programm`, Zeile `fremd:ripgrep:16.0.0:<sha256>` |

Gewählt ist die neueste stabile Fassung. Die Hinweise zu 16.0.0 (`doc/CHANGELOG.md` im Archiv) nennen neue Schalter und Fehlerbehebungen,
keinen entfernten Schalter (gelesen, nicht an opencode oder pi gemessen).

**Was in `rg.exe` steckt** (gemessen mit `strings` an der Datei): PCRE2 10.46 (`10.46 2025-08-27`, `grep_pcre2::matcher`), gebaut aus
der Crate `pcre2-sys` 0.2.10 mit dem JIT (SLJIT); die Rust-Standardbibliothek von `rustc/bdf712ee87c22a2b5c60db2e1af8a63e3cfd1a2e`
(`src/version` 1.102.0); die Rust-Crates der `Cargo.lock` des Tags. Die Datei importiert nur DLLs aus System32 (`KERNEL32`, `USERENV`,
`dbghelp`, `bcryptprimitives`, `ntdll`, `api-ms-win-core-synch-l1-2-0`) und kein `VCRUNTIME140.dll`: Die C-Laufzeit von Microsoft ist
statisch gebunden. jemalloc steckt nicht darin; `ripgrep` bindet es nur für musl (`Cargo.toml` des Tags).

**Verzeichnis und Texte.** `fremd-verzeichnis.txt` führt einen Eintrag `P | ripgrep` und vier Teile `T`; `fremd-crates.txt` führt
54 Crates `C | ripgrep` (Obergrenze nach `Cargo.lock`, mit den Crates von Bau, Test und anderen Zielen) und einen Eintrag `N` (`r-efi`
6.0.0, Text in `rg-crates-ohne-lizenzdatei.txt`, gleich dem Abschnitt derselben Crate bei Bun). Das Rezept der Crates ist
`rust/paket/windows-x64/rg-vorrat.py` (nutzt die Funktionen von `bun-vorrat.py`); zwei Läufe ergaben dieselbe sha256 (gemessen).

| Teil | Lizenz | Text unter `lizenzen/rg/` | Quelle |
|---|---|---|---|
| ripgrep 16.0.0 mit seinen eigenen Crates | Unlicense OR MIT | `copying`, `license-mit`, `unlicense` | `COPYING`, `LICENSE-MIT`, `UNLICENSE` des Archivs |
| PCRE2 10.46 | BSD-3-Clause WITH PCRE2-exception | `pcre2-licence.md` (sha256 `9cf7ac69…`) | `https://raw.githubusercontent.com/PCRE2Project/pcre2/pcre2-10.46/LICENCE.md`; die Crate `pcre2-sys` bringt den Text nicht mit (gemessen) |
| SLJIT (in PCRE2 10.46) | BSD-2-Clause | `pcre2-licence.md` | Dateikopf von `deps/sljit/sljit_src/sljitLir.c`; `LICENCE.md` von PCRE2 nennt das Copyright |
| Rust-Standardbibliothek | MIT OR Apache-2.0 | `rust-license-mit`, `rust-license-apache` | `https://raw.githubusercontent.com/rust-lang/rust/bdf712ee87c22a2b5c60db2e1af8a63e3cfd1a2e/LICENSE-MIT` und `…/LICENSE-APACHE` (Belegliste der Lizenztexte, sha256 je Datei) |
| 54 Crates | MIT, Apache-2.0, Unlicense, BSD-3-Clause, Unicode-3.0 oder eine Auswahl daraus | `crates-licenses.txt`, `crates-ohne-lizenzdatei.txt` | je `Cargo.toml` und Lizenzdateien im `.crate`-Archiv (sha256 gleich dem Lock) |

Alle Lizenzen sind Klasse `frei`. Darum braucht der Eintrag `P` weder Hinweis zum Ersetzen noch Quellarchive (`fremd-quellen.txt`
bleibt ohne Zeile für ripgrep). Neu in `rust/paket/fremd-lizenzen.txt` ist `BSD-3-Clause WITH PCRE2-exception` (Klasse `frei`, Entscheid
des Orchestrators, 10.12.2026; Grund: die Ausnahme erweitert nur die Rechte der BSD-3-Clause). Ohne diese Zeile ist der Prüfer rot
(`lizenz_unbekannt`, gemessen). `drittkomponenten.txt` hat einen Eintrag „ripgrep 16.0.0“; er nennt auch die statisch gebundenen Teile der
C-Laufzeit von Microsoft und verweist auf die Bedingungen im Eintrag „Microsoft Visual C++ Runtime“ (OPEN 56 b).

**Ladeflag und C-Laufzeit gelten nur für eigene Programme** (Entscheid des Orchestrators, 10.12.2026). `bau.py crt` verlangt
`DependentLoadFlags` 0x800 und den Import von `VCRUNTIME140.dll`; Schritt 7 des MSI-Baus prüft damit nur die Programme der Positivliste mit
Quelle `bin:` (`lieferprogramme_mit_namen`). Fremde `.exe` (Quelle `fremd:`, heute `bun.exe` und `rg.exe`) sind ausgenommen. Gemessen an
`rg.exe` (`python3 -I rust/paket/bau.py crt <rg.exe>`, Exit 65): `crt_ladeflag_falsch` mit dem Wert 0x0 und `crt_ohne_vcruntime`. Grund der
Ausnahme: Die Datei des Herstellers bleibt unverändert (`unveraendert=ja`, sha256 der Veröffentlichung); ein gesetztes Feld wäre eine
geänderte Datei. Die Importe von `rg.exe` liegen alle in System32; mit SafeDllSearchMode sucht Windows dort vor dem aktuellen Ordner des
Agenten, und `lib\rg\` ist für Benutzer nur lesbar (hergeleitet, nicht gemessen). Das Restrisiko steht in OPEN 56 a.

**Stückliste und Manifest** wie bei Bun: `lib/rg/rg.exe` steht mit Größe und sha256 in `dateien` des Manifests; die Herkunft
`github.com/BurntSushi/ripgrep` braucht dieselbe Ausnahme der Referenz wie Bun (OPEN 35 b).

### Hook `pre-push` und `wb-export-tor` (Nachtrag 15.12.2026)

Herkunft: Antrag zum Vertrag `export-tor`, vom Orchestrator am 15.12.2026 angenommen.

**Stand vor diesem Nachtrag (gemessen, `git grep` auf dem Stand des Zweigs).** Kein Paket lieferte `wb-export-tor` oder eine Datei
`pre-push`: Die Positivlisten unter `rust/paket/` und dieser Vertrag nannten beide nicht. Eine Datei `pre-push` entstand nur in den
Fällen des Crates `exporttor` (`rust/crates/exporttor/tests/faelle.rs`, Hookordner der Fälle). Das Tor selbst schreibt keine Datei
`pre-push`, und kein Baustein legt den Hookordner einer Sitzung an.

**Regel.** Die Datei `pre-push` ruft `wb-export-tor` nur über den absoluten Pfad am festen Ort. Vor dem Aufruf setzt sie `PATH` fest auf
Systemordner. Argumente und stdin reicht sie unverändert durch, und der rc von `wb-export-tor` ist ihr rc (`exec`). Fehlt das Programm am
festen Ort, ist es keine Datei oder nicht ausführbar, endet sie mit rc 1 und genau der Zeile `wb-export-tor: et.hook_fehlt` auf stderr
(fail closed). Grund: git reicht dem Hook das `PATH` des Pushs. Ruft ein Agent `PATH=<eigener Ordner>:$PATH git push` auf, nähme ein
Aufruf über den Namen das falsche `wb-export-tor` aus dem eigenen Ordner; meldet es „erlaubt“, läuft der Push ohne Tor durch (fail open).
Das feste `PATH` gilt auch für die Kindprogramme: `wb-export-tor` startet `git` über `PATH` (`rust/crates/exporttor/src/hook.rs`, Funktion
`git_befehl`). alt: Vertrag `export-tor`, Abschnitt 13.3: „die nur `wb-export-tor hook pre-push "$@"` aufruft“, ohne Ort und ohne `PATH`.

**`WB_PUSH_PATH`.** Vor dem Setzen hebt die Datei das `PATH` des Pushs in `WB_PUSH_PATH` auf und exportiert es. Sie setzt den Wert immer
selbst; ein Wert aus der Umgebung des Agenten wird überschrieben. Grund: Eine Prüfung des Tors braucht das `PATH` des Pushs. Ohne
`GIT_SSH_COMMAND`, `core.sshCommand` und `GIT_SSH` prüft das Tor das erste `ssh` in `PATH`, weil git dieses `ssh` für den Push startet
(Vertrag `export-tor`, Abschnitt 13.3, „Host über ssh“). Mit dem festen `PATH` fände die Prüfung `/usr/bin/ssh`, obwohl git das `ssh` des
Agenten startete. Mit `"fremde_ziele": "erlauben"` in `hook.json` ginge der Push dann ohne Inhaltsprüfung durch. Dass `wb-export-tor` für
diese Prüfung `WB_PUSH_PATH` statt `PATH` liest und ohne die Variable das Ziel als nicht abbildbar nimmt (fail closed), ist ein Vorschlag
an den Vertrag `export-tor` (OPEN 62). Bis dahin liest das Tor das feste `PATH`; das Paket ist erst mit diesem Schritt ohne die Lücke.

**Orte.**

| Plattform | Programm | Vorlage der Datei `pre-push` | `PATH` in `pre-push` |
|---|---|---|---|
| Linux (deb) | `/usr/lib/werkbank/wb-export-tor` (`programm`, `root:root`, 0755; Quelle `bin:exporttor:wb-export-tor`) | `/usr/lib/werkbank/hook/pre-push` (`programm`, `root:root`, 0755; Quelle `datei:paket/ubuntu-26.04-x64/pre-push`) | `/usr/sbin:/usr/bin:/sbin:/bin` |
| macOS (pkg) | `/Library/Werkbank/lib/wb-export-tor` (`root:wheel`, 0755) | `/Library/Werkbank/lib/hook/pre-push` (`root:wheel`, 0755) | `/usr/sbin:/usr/bin:/sbin:/bin` |
| Windows (MSI) | `%ProgramFiles%\agent-workbench\bin\wb-export-tor.exe` | `%ProgramFiles%\agent-workbench\lib\hook\pre-push` | offen (OPEN 63) |

Die Orte schreibt weder die Person noch der Container; sie folgen den übrigen Programmen des Pakets (Teil A, Teil C, Teil B „Installation
und Orte“). Nur das deb trägt die zwei Zeilen schon in seiner Positivliste. Teil C hat noch keinen Bau und keine Liste (OPEN 22). Unter
Windows kommen die Zeilen erst nach der Messung von OPEN 63 in die Liste.

**Der Inhalt unter Linux** (wörtlich die Datei `rust/paket/ubuntu-26.04-x64/pre-push` ohne ihre Kommentarzeilen nach der ersten Zeile):

```
#!/bin/sh
WB_PUSH_PATH="${PATH-}"
PATH=/usr/sbin:/usr/bin:/sbin:/bin
export PATH WB_PUSH_PATH
p=/usr/lib/werkbank/wb-export-tor
if [ ! -f "$p" ] || [ ! -x "$p" ]; then
    echo 'wb-export-tor: et.hook_fehlt' >&2
    exit 1
fi
exec "$p" hook pre-push "$@"
```

Unter macOS ist die Datei wortgleich bis auf `p=/Library/Werkbank/lib/wb-export-tor`. Der feste Pfad steht genau einmal in der Datei. Der
rc 1 und die Zeile folgen dem Code `et.hook_fehlt` des Vertrags `export-tor` (Abschnitt 6.4, „Hook fehlt“, rc 1).

**Windows (offen, OPEN 63).** git für Windows startet Hooks mit seiner sh. Vorschlag für den Pfad:
`p='/c/Program Files/agent-workbench/bin/wb-export-tor.exe'`. Nicht gemessen sind: (a) ob git für Windows `pre-push` aus `core.hooksPath`
startet und den rc weitergibt (Vertrag `export-tor`, OPEN 14); (b) die Pfadform, wenn `%ProgramFiles%` nicht auf `C:` liegt; (c) das feste
`PATH`. Hergeleitet liegt `git.exe` von git für Windows unter `/mingw64/bin` und `/cmd`, nicht unter `/usr/bin`. Mit
`/usr/sbin:/usr/bin:/sbin:/bin` fände `wb-export-tor` dort kein git und endete mit `et.intern`: fail closed, aber jeder Push wäre abgelehnt.
Vorschlag: `PATH=/mingw64/bin:/usr/bin:/c/Windows/System32`. Die Messung gehört in den VM-Fall 12, vor jede Zeile der Positivliste.

**Hookordner.** Die Vorlage ist nicht der Hookordner. Der Hookordner einer Sitzung trägt neben `pre-push` die Datei `hook.json` mit dem
Konto und den Dateien der Sitzung (Vertrag `export-tor`, Abschnitt 13.3). Die Kopie der Vorlage dort ist byte-gleich, hat den Modus 0755
und gehört nicht dem Konto des Agenten (Startprüfung, Abschnitt 13.4). Unter Linux legt `postinst` den Ordner an und kopiert die
Vorlagen hinein (Abschnitt „Hookordner des Ausfuhrtors“). alt: Wer den Ordner anlegt und die Vorlage hineinkopiert, ist offen
(OPEN 62; Empfänger `start`, Annahme T1 des Vertrags `export-tor`).

**Grenzen (hergeleitet, nicht gemessen).** Das feste `PATH` schließt nur den Weg über `PATH`. `LD_PRELOAD` und verwandte Variablen erreichen
`/bin/sh` und ein dynamisch gelinktes `wb-export-tor` weiter. Sie erreichen aber schon den `git push` des Agenten, der den Hook startet; ein
statisches `wb-export-tor` allein schlösse diesen Weg darum nicht. Ein `GIT_EXEC_PATH` des Agenten erreicht die git-Aufrufe des Tors, weil
`git_befehl` die Variable nicht entfernt; `ls-remote` über https startet dann `git-remote-https` aus dem Ordner des Agenten. Ob der
Einschluss `wb-export-tor` und die Vorlage an ihrem Ort ausführen lässt (Profil, Bindungen von bwrap), legt der Vertrag des Einschlusses
fest. Alle drei Punkte stehen in OPEN 62.

**Fälle.** `rust/paket/test_bau.py`, Klasse `PrePushHook`: ein echter `git push` in ein bares Repo mit `core.hooksPath` auf einem Ordner
mit der Vorlage. Die einzige Testnaht verlegt den festen Pfad unter eine Wegwerfwurzel; dort steht ein Ersatz, der Argumente, stdin und
`PATH` festhält und mit einem gewählten rc endet. Im Ordner des Agenten vor `PATH` liegen ein falsches `wb-export-tor`, ein falsches `git`
und `wb-probe`, je mit rc 0 und einer Marke.

| Test | Erwartung |
|---|---|
| `test_the_hook_calls_only_the_program_at_the_fixed_path` | Push grün, keine Marke des Agenten, der Ersatz bekommt `hook pre-push <remote> <url>` und die Zeile von stdin, `PATH` ist fest, `git` liegt in einem Systemordner, `WB_PUSH_PATH` enthält den Ordner des Agenten |
| `test_a_refusal_of_the_program_stops_the_push` | Ersatz rc 1: Push rot, das Ziel hat keinen Zweig |
| `test_rc_args_and_stdin_go_through_unchanged` | rc 0, 1, 65 und 70 kommen unverändert heraus; Argumente mit Leerzeichen und stdin bleiben gleich |
| `test_a_missing_program_refuses_the_push` | Programm fehlt, ist nicht ausführbar oder ein Ordner: Push rot, rc 1, stdout leer, stderr genau `wb-export-tor: et.hook_fehlt` |
| `test_counter_check_a_call_by_name_runs_the_false_program` | Gegenprobe: die alte Form `exec wb-export-tor hook pre-push "$@"` ruft das falsche Programm, der Push geht ohne Tor durch |
| `test_counter_check_without_the_path_line_the_program_runs_programs_of_the_agent` | Gegenprobe: ohne die Zeile `PATH=…` startet das Programm `wb-probe` aus dem Ordner des Agenten |

Dazu prüft `test_echte_listen_sind_gueltig` die zwei Zeilen der Positivliste und `sh -n` der Datei.

### Hookordner des Ausfuhrtors (Nachtrag 16.12.2026, Entscheid des Orchestrators)

Herkunft: Entscheid des Orchestrators vom 16.12.2026 zum Weg G (Vertrag `start`, Punkt 6, „Eigener Git-Ordner des Agenten“). Der
Abschnitt gilt unter Linux (deb). Unter Linux haben die Person, „Lauf starten“ und der Agent dasselbe Konto. Darum gehören der
Hookordner und jede Datei darin root; nur so ist der Ordner für das Konto nicht schreibbar (Vertrag `export-tor`, Abschnitt 13.4).

**Ort.** `/var/lib/werkbank/ausfuhrtor/<uid>`, `<uid>` ist die uid des Nutzers aus Schritt 1 (`id -u`), wie bei `laufzeit` und
`sitzungen`. `/var/lib/werkbank/ausfuhrtor` und `/var/lib/werkbank/ausfuhrtor/<uid>` sind je `root:root` 0755. `/var/lib/werkbank` ist
nach Schritt 1a `root:root` 0755. Damit ist kein Ordner auf dem Weg für das Konto schreibbar. Der Ordner liegt neben den
Zustandsordnern `/var/lib/werkbank/<nutzer>`, wie `s`, `l` und `z`. Heißt der Nutzer selbst `ausfuhrtor`, gehört dieser Ordner ihm; dann
ist er nicht `root:root` 0755, `postinst` schreibt nichts hinein, und ein Start in einem Repo endet mit 69 (fail closed, hergeleitet).
`lauf.json` nennt den Ordner im Feld `ausfuhrtor` (Abschnitt „lauf.json“).

**Inhalt.**

| Datei | Inhalt | Rechte | Schreiber |
|---|---|---|---|
| `pre-push` | byte-gleiche Kopie von `/usr/lib/werkbank/hook/pre-push` | `root:root` 0755 | `postinst`, bei jedem `configure` neu |
| `pre-commit` | byte-gleiche Kopie von `/usr/lib/werkbank/hook/pre-commit`: dieselbe Form wie `pre-push`, ruft nur `/usr/lib/werkbank/wb-export-tor hook pre-commit` ohne Argument und mit stdin `/dev/null` | `root:root` 0755 | `postinst`, bei jedem `configure` neu |
| `hook.json` | `{"fassung":1,"konto":"<uid>","optionen":"<h>/optionen.json","pflichten":"<h>/pflichten.json"}` ohne Zeilenende; `<h>` ist der Hookordner. Kein `fremde_ziele`: Ein Push an ein Ziel, das kein Zielrepo ist, bleibt abgelehnt. | `root:root` 0644 | `postinst`, bei jedem `configure` neu |
| `pflichten.json` | `{"entwurf_sperrt":true,"entwurfsmarkierung":false,"fassung":1,"ki_kennzeichnung":{}}` ohne Zeilenende (RFC 8785, die Vorgaben von Vertrag `export-tor`, Abschnitt 5) | `root:root` 0644 | `postinst`, bei jedem `configure` neu |
| `optionen.json` | Vorgabe `{"push_tor":{"zielrepos":[]}}` ohne Zeilenende; Form: die Optionen des Tors (Vertrag `export-tor`, Abschnitt 5; Leser `rust/crates/exporttor/src/optionen.rs`) | `root:root` 0644 | `postinst` nur, wenn die Datei fehlt oder keine gewöhnliche Datei mit `root:root` 0644 ist; sonst der erhöhte Befehl für Zielrepos (unten) |

Jede Datei schreibt `postinst` atomar: temporäre Datei im Hookordner, `chmod`, `chown root:root`, `mv -f`. Ein Verweis an der Stelle
einer Datei wird zuerst entfernt, nie verfolgt; sonst schöbe `mv` die Datei in einen Ordner, auf den der Verweis zeigt. Ein Ordner an der Stelle einer Datei bleibt, und die Datei fehlt dann.

**Zielrepos und `optionen.json`.** Ein Push der Person geht nur an ein eingetragenes Zielrepo. Die Liste `push_tor.zielrepos` ist nach der
Installation leer; dann lehnt der Hook jeden Push ab (fail closed; `rust/crates/exporttor/src/hook.rs`, `HookDatei`, ohne
`fremde_ziele`). Ein Zielrepo trägt nur ein erhöhter Befehl des Admins ein. Diesen Befehl baut das Paket nicht; er gehört zu `wb vorgabe`
(Unterbefehl `setzen zielrepo <konto> <url>`, Spur des Befehls). Er liest und schreibt genau die Datei
`/var/lib/werkbank/ausfuhrtor/<uid>/optionen.json` dieses Abschnitts, prüft den Ordner wie `postinst` (kein Verweis, `root:root` 0755) und
ersetzt die Datei atomar mit `root:root` 0644. Die Form eines Eintrags prüft er mit der Regel des Tors beim Push
(`rust/crates/exporttor/src/zielrepo.rs`, `eintrag_gueltig`; höchstens 64 Einträge, keiner doppelt nach ASCII-Kleinschreibung). Das
Paket hat keine zweite Regel für Zielrepos. Ein Update und `dpkg-reconfigure` lassen eine gültige Datei unverändert, auch ihren Inhalt;
`postinst` liest den Inhalt nie. Ist der Inhalt kaputt, lehnt der Hook jeden Push mit `et.vorgabe_ungueltig` ab (fail closed). Die
Zielrepos kommen später aus der Firmenvorgabe (OPEN 64).

**Fehler.** Ist `/var/lib/werkbank/ausfuhrtor` oder der Hookordner ein Verweis, kein Ordner oder nicht `root:root` 0755, schreibt
`postinst` dort nichts und die feste Journalzeile `werkbank: Hookordner des Ausfuhrtors unsicher, nichts geschrieben`. Fehlt eine Vorlage
oder misslingt eine Datei, steht `werkbank: Hookordner des Ausfuhrtors unvollstaendig` im Journal. Keine Zeile nennt einen Pfad. Der
Schritt hält die Installation nie an, und `lauf.json` trägt `ausfuhrtor` trotzdem. „Lauf starten“ prüft den Ordner selbst (Schritt 6g des
Vertrags `start`) und endet bei einem Fehler mit 69, nie ohne Tor.

**Kein Abschalten.** Es gibt keinen Schalter, mit dem ein Admin den Schlüssel `ausfuhrtor` weglässt. Ohne ihn arbeitete der Agent im Repo
der Person.

**Programm im `PATH`.** Die Meldung `lauf.git_einrichtung` nennt `wb-export-tor` ohne Pfad. Das deb liefert darum den Verweis
`/usr/bin/wb-export-tor` → `/usr/lib/werkbank/wb-export-tor`; im Archiv gehört er `root:root`. Der Bau legt ihn an (`bau.py`, `VERWEISE`),
nur wenn das Ziel im gestuften Baum liegt. Ein Verweis ist keine Zeile der Positivliste und keine Datei des Manifests; die Prüfung der
Modi in Stufe 9 lässt genau die Verweise von `VERWEISE` aus, jeder andere Verweis bleibt rot. Liegt an der Stelle schon ein Eintrag, endet
der Bau mit `paket.verweis_belegt`. Die Hooks rufen weiter nur den festen Pfad `/usr/lib/werkbank/wb-export-tor`.

**Repos der Person.** Das Paket schreibt nie in ein Repo der Person. Den Hookpfad setzt die Person selbst mit
`wb-export-tor einrichtung-umstellen` (Vertrag `export-tor`, Abschnitt 13.4). Nach `apt remove` fehlt das Programm am festen Pfad, und
jeder Push aus einem umgestellten Repo endet mit `et.hook_fehlt` (fail closed). `postrm purge` löscht `/var/lib/werkbank` samt Hookordner;
danach zeigt `core.hooksPath` eines umgestellten Repos ins Leere, und git pusht ohne Hook (hergeleitet). `postrm` fasst keine Repos der
Person an; der Hinweis gehört in die Anleitung (OPEN 64).

**Fälle.** `rust/paket/test_bau.py`. Klasse `Ausfuhrtor`: der echte Block `ausfuhrtor` und das echte `log` von `postinst` in einer
Wegwerfwurzel; `install`, `chown`, `id`, `logger` und `so_stat` sind Stummel wie in den Klassen `Sitzungsordner` und `Dienstordner`.
Klasse `PreCommitHook`: echte Commits von git mit der Vorlage `pre-commit`, die einzige Naht verlegt den festen Pfad wie in `PrePushHook`.
Klassen `LaufJson` und `Bau`: `lauf.json`, `Depends` und der Verweis.

| Test | Erwartung | Gegenprobe |
|---|---|---|
| `test_a_fresh_install_writes_the_five_files` | Ordner 0755, `pre-push` und `pre-commit` byte-gleich zur Vorlage und 0755, `hook.json`, `pflichten.json` und `optionen.json` 0644 mit genau dem Inhalt oben; keine temporäre Datei | — |
| `test_the_files_are_read_by_the_rules_of_the_gate` | `hook.json` hat genau die Felder des Lesers, `pflichten.json` ist RFC 8785, `optionen.json` hat nur `push_tor.zielrepos` | — |
| `test_a_second_run_keeps_the_target_repositories` | `optionen.json` mit einem Zielrepo bleibt byte-gleich; `hook.json` ist wieder die Vorgabe | `optionen.json` mit Modus 0666, mit fremdem Besitzer oder als Verweis: die Vorgabe ersetzt sie, das Ziel des Verweises bleibt |
| `test_a_link_for_a_folder_is_not_followed` | `ausfuhrtor` oder `ausfuhrtor/<uid>` als Verweis: im Ziel nichts, Journalzeile „unsicher“ | — |
| `test_a_wrong_owner_or_mode_of_a_folder_writes_nothing` | Ordner 0775, fremder Besitzer oder eine Datei statt des Ordners: nichts geschrieben, Journalzeile „unsicher“ | — |
| `test_a_link_for_a_file_is_replaced_not_followed` | `hook.json` und `pre-push` als Verweis auf eine fremde Datei, `pflichten.json` als Verweis auf einen fremden Ordner: die fremde Datei bleibt, der fremde Ordner bleibt leer, alle drei sind Dateien | — |
| `test_a_folder_at_the_place_of_a_file_stays_and_the_step_goes_on` | Ordner `hook.json`: bleibt leer, die übrigen Dateien entstehen, Journalzeile „unvollstaendig“ | — |
| `test_a_missing_template_leaves_the_hook_out` | Vorlage `pre-commit` fehlt oder ist ein Verweis: `pre-commit` fehlt im Ordner, Journalzeile „unvollstaendig“, rc 0 | — |
| `test_no_journal_line_names_a_path` | keine Journalzeile enthält `/` | — |
| `test_postinst_calls_the_step_for_the_user_before_lauf_json` | Aufruf nach Schritt 1a und vor Schritt 2a, nur mit Nutzer; im Block kein `exit` und kein `fail` mit Code | — |
| `test_postrm_touches_no_repository_of_the_person` | `postrm` und der Block nennen weder `hooksPath` noch `git config` noch `werkbank.agentenrefs` | — |
| `test_lauf_json_names_the_hook_folder_always` (Klasse `LaufJson`) | `ausfuhrtor.hookordner` ist `/var/lib/werkbank/ausfuhrtor/<uid>` und das letzte Feld, für jede uid, ohne einen Ordner anzulegen | eine alte Datei mit anderem Hookordner: der Wert kommt aus dem Skript |
| `test_the_control_file_names_git` (Klasse `Bau`) | `Depends` nennt `git (>= 1:2.45)` genau einmal | `git_abhaengigkeit_da` ist falsch ohne git, mit `git`, mit `git (>= 1:2.44)`, ohne Epoche, mit Alternative und doppelt |
| `test_the_link_of_wb_export_tor` (Klasse `Bau`) | `usr/bin/wb-export-tor` ist im gestuften Baum ein Verweis auf `/usr/lib/werkbank/wb-export-tor`, nicht im Manifest, im Bericht unter `verweise`, im `data.tar` ein Verweis von `root/root`; das Tor nach `dpkg-deb` ist grün | derselbe Verweis mit uid 1000: das Tor ist rot (`paket.deb_setgid`) |
| `test_without_the_program_there_is_no_link`, `test_an_entry_at_the_place_of_the_link_stops_the_build`, `test_a_foreign_link_in_the_tree_stays_red_at_stage_9` (Klasse `Bau`) | ohne das Programm kein Verweis; ein Eintrag an der Stelle beendet den Bau mit dem Code aus Absatz „Programm im `PATH`“; nur die Verweise von `VERWEISE` verlassen die Prüfung der Modi | — |
| Klasse `PreCommitHook` | ruft nur das Programm am festen Pfad mit genau `hook pre-commit`, festes `PATH`, stdin leer, rc 0, 1, 65 und 70 durch; rc 1 hält den Commit an; fehlt das Programm: rc 1, stdout leer, stderr genau `wb-export-tor: et.hook_fehlt` | Aufruf über den Namen ruft das falsche Programm aus dem Ordner des Agenten |

Die Prüfung im Archiv nutzt das Abbild `wie_dpkg_deb` von `test_bau.py`. Dass das echte `dpkg-deb --root-owner-group` den Verweis
`root/root` schreibt, misst M1.

Die Fälle `laufkonfig-*` und die Referenz `laufkonfig` kennen `ausfuhrtor` noch nicht; `test_bau.py` vergleicht die übrigen Felder mit
ihnen und prüft `ausfuhrtor` getrennt (OPEN 64).

**Messungen auf einer Wegwerf-VM Ubuntu 26.04 (offen, OPEN 64).** M1 `dpkg -i` mit `apt`: git wird mitinstalliert, Ordner und Dateien wie
oben, `lauf.json` mit dem Feld. M2 `wb-export-tor einrichtung-pruefen` nach `einrichtung-umstellen --hookpfad-setzen`: rc 0; vorher
`et.hookpfad_falsch`. M3 Start in einem Repo ohne Feld `git` der Startdatei: 69. M4 Start mit Feld `git`: Klon des Agenten, `.git` der
Person für ihn nicht schreibbar. M5 Push der Person: mit leerer Liste abgelehnt, mit eingetragenem Zielrepo durch. M6 Push mit
`PATH=<ordner>:$PATH`: der Hook ruft das echte Programm. M7 `apt remove`: Push endet mit `et.hook_fehlt`; nach `purge` fehlt der Ordner.

### Stückliste (A75)

`wb lizenzen` schreibt die Stückliste aus `lizenzen/sbom.cdx.json`. Eine Zeile je Bibliothek: `<name>TAB<version>TAB<lizenz>TAB<herkunft>LF`. ASCII, LF, kein CR. Sortiert nach `name`, dann `version`, bytegenau. `name`: `[A-Za-z0-9_.-]`, 1 bis 64 Zeichen. `version`: `[0-9A-Za-z.+-]`, 1 bis 64 Zeichen. `lizenz`: ein SPDX-Ausdruck aus `[A-Za-z0-9.+() -]`, 1 bis 128 Zeichen. `herkunft`: genau `crates.io` (jede andere Quelle verbietet `deny.toml`); Ausnahme nur `ubuntu-archiv` für `bubblewrap` (Form B des Profils). Kein Feld ist leer. Jede Bibliothek im Paket steht in der Liste; dieselbe Bibliothek in zwei Versionen darf zweimal stehen. `rustls-webpki` (prüft Ketten, enthält keine Wurzeln) ist erlaubt.

| Stufe | Code | Verletzung | Grund (fest) |
|---|---|---|---|
| 1 | `paket.stueckliste_form` | leere Ausgabe, letzte Zeile ohne LF, CR, Steuerzeichen außer TAB und LF, Zeichen außerhalb ASCII | `Stueckliste hat falsche Form` |
| 2 | `paket.stueckliste_leer_feld` | eine Zeile hat nicht genau vier Felder, oder ein Feld ist leer | `Feld fehlt oder ist leer` |
| 3 | `paket.stueckliste_feld_form` | ein Feld verletzt Zeichenvorrat oder Länge | `Feld hat falsche Form` |
| 4 | `paket.stueckliste_herkunft` | `herkunft` ist nicht `crates.io`; Ausnahme nur `ubuntu-archiv` für die Bibliothek `bubblewrap` (Form B des Profils) | `Herkunft nicht crates.io` |
| 5 | `paket.stueckliste_verboten` | eine Bibliothek, die ein festes CA-Bündel mitbringt (`webpki-roots`, `webpki-root-certs`); der System-Truststore gilt immer (Vorgabe 20.11.) | `Bibliothek mit festem CA-Buendel` |
| 6 | `paket.stueckliste_doppelt` | derselbe Name in derselben Version zweimal | `Bibliothek doppelt` |
| 7 | `paket.stueckliste_reihenfolge` | die Zeilen sind nicht nach Name, dann Version sortiert | `Reihenfolge falsch` |
| 8 | `paket.stueckliste_fehlt` | eine Bibliothek im Paket steht nicht in der Liste | `Bibliothek ohne Eintrag` |

### Bauwerkzeuge (Nachtrag 20.11.2026)

Ein Bauwerkzeug baut das Paket und **liegt nie im Paket**. Die Liste steht je Plattform unter `rust/paket/<plattform>/bauwerkzeuge.tsv` neben `lieferumfang.txt` und `ausschluss.txt`, damit Lizenz und Herkunft nachprüfbar sind, obwohl `deny.toml` nur die Bibliotheken im Paket regelt (OPEN 3).

**Form.** Eine Zeile je Werkzeug: `<name>TAB<fassung>TAB<lizenz>TAB<pruefsumme>TAB<ausgeliefert>LF`. ASCII, LF, kein CR. `name`: `[a-z0-9][a-z0-9.+-]{0,63}`. `fassung`: `[0-9A-Za-z.+~:-]{1,64}`, genau die Fassung, die der Bau benutzt. `lizenz`: ein SPDX-Ausdruck aus `[A-Za-z0-9.+() -]`, 1 bis 128 Zeichen. `pruefsumme`: `sha256:` und 64 Kleinbuchstaben-Hexziffern, die Prüfsumme der Datei, wie sie geladen wurde (NuGet-Paket oder deb aus dem Archiv). `ausgeliefert`: genau `nein`. Kein Feld ist leer.

**Pflichtzeilen:** `ubuntu-26.04-x64`: `dpkg-dev` und `build-essential`; `windows-x64`: `wix`, `cargo-xwin`, `xwin`, `msvc-crt`, `windows-sdk` und `clang` (Entscheid des Orchestrators, 01.12.2026, Abschnitt „Kreuzbau für msvc und C-Laufzeit“; alt: `windows-x64`: `wix`); `macos-arm64`: keine. Für `msvc-crt` und `windows-sdk` ist die Prüfsumme die des Paketmanifests von Visual Studio, gegen das `xwin` jede Nutzlast prüft. Die Lizenzen der fünf neuen Zeilen stehen im Abschnitt „Lizenzen der Werkzeuge des Kreuzbaus“: `cargo-xwin` `MIT`, `xwin` `Apache-2.0 OR MIT`, `windows-sdk` `LicenseRef-windows-sdk`, `clang` `Apache-2.0 WITH LLVM-exception`, `msvc-crt` `LicenseRef-vs2022-community` (Entscheid des Orchestrators, 01.12.2026, Option B; alt: „`msvc-crt` ist nicht gemessen und trägt `LicenseRef-nicht-gemessen` (OPEN 39 c).“). alt: „Die Lizenzen der fünf neuen Zeilen sind nicht gemessen (OPEN 39 c).“ Das Merge Module der C-Laufzeit ist **kein** Bauwerkzeug: Es liegt in der MSI (`ausgeliefert` wäre `ja`). Seine Herkunft steht in `rust/paket/windows-x64/merge-module.txt` (Abschnitt „Kreuzbau für msvc und C-Laufzeit“, „Die Liste des Merge Modules“).

Gemessen am 20.11.2026 (Quellen: `https://api.nuget.org/v3-flatcontainer/wix/5.0.2/wix.5.0.2.nupkg`, `https://archive.ubuntu.com/ubuntu/dists/resolute/main/binary-amd64/Packages.gz` und die daraus geladenen Dateien; Lizenz aus `wix.nuspec` und aus `usr/share/doc/<paket>/copyright`):

| Name | Fassung | Lizenz | Prüfsumme (sha256) | wird nicht ausgeliefert |
|---|---|---|---|---|
| `wix` | `5.0.2` | `MS-RL` | `097383b2773bdd3d76a6a2cd3f4de6357bae59172e1b6fa5ad87ce062074e8d0` (`wix-cli-x64.msi`, gemessen am 01.12.2026, Abschnitt „MSI-Bau mit WiX 5.0.2 (Teil B1b)“; alt: `f30ef0c74e2a986126539c5780be93ac24e8136eaf723b1937b26272703ae173`, das NuGet-Paket `wix` 5.0.2, am 01.12.2026 mit derselben Summe nachgemessen) | `nein` |
| `dpkg-dev` | `1.23.7ubuntu1` | `GPL-2.0-or-later` | `507b526fd78f9dff89696bbc3085af3117059f37fd281542778ac8b97be44690` | `nein` |
| `build-essential` | `12.12ubuntu2` | `GPL-2.0-or-later` | `e4896a79cf1d2b62c6d5be654e34a84678cc8cad344c6468419d53b614e1af2b` | `nein` |

Die Fassungen von `dpkg-dev` und `build-essential` sind die des Archivs `resolute` am Messtag; der Bau trägt die Fassung ein, die der Bauhost wirklich hat, und die Prüfsumme der dazu geladenen Datei. Eine andere Fassung ist kein Fehler dieses Vertrags, ein fehlender Eintrag oder `ja` schon.

**Keine Datei eines Bauwerkzeugs im Paket.** Die Dateien der Bauwerkzeuge stehen in der Ausschlussliste der Plattform. Anfangsliste (der Bau ergänzt): deb `usr/bin/dpkg-deb`, `usr/bin/dpkg-shlibdeps`, `usr/bin/dpkg-buildpackage`, `usr/bin/gcc`, `usr/bin/make`; MSI `bin/wix.exe` und `wix/`. Eine solche Datei im Baum oder in der Positivliste ergibt `paket.ausschluss_getroffen` (Stufe 6, vor `paket.ungelistet`); das Manifest nennt sie nie. Fälle: `liste-bauwerkzeug-*`, `liste-gueltig-linux-bauwerkzeug-ausschluss`.

| Stufe | Code | Verletzung | Grund (fest) |
|---|---|---|---|
| 1 | `paket.bauwerkzeuge_form` | leere Liste, letzte Zeile ohne LF, CR, Zeichen außerhalb ASCII, Steuerzeichen außer TAB und LF, eine Zeile ohne genau fünf Felder, ein leeres Feld oder ein Feld, das seine Form verletzt | `Bauwerkzeugliste hat falsche Form` |
| 2 | `paket.bauwerkzeug_doppelt` | derselbe Name zweimal | `Bauwerkzeug doppelt` |
| 3 | `paket.bauwerkzeug_ausgeliefert` | `ausgeliefert` ist nicht genau `nein` | `Bauwerkzeug im Paket` |
| 4 | `paket.bauwerkzeug_fehlt` | eine Pflichtzeile der Plattform fehlt | `Pflichtwerkzeug fehlt` |

## Gemeinsam: Prüfbefehl (A20, A108)

```
wb pruefen                 (Windows)
werkbank-pruefen           (Ubuntu und macOS, Arbeitsname)
```

Der Befehl nimmt kein Argument. **Eine einzige Ausnahme gibt es unter Ubuntu:** `werkbank-pruefen --vor-entfernen`, aufgerufen nur von `prerm` bei `apt remove`. Dieser Aufruf prüft nur, ob eine Schlüsseldatei da ist: Ist sie da (gleich in welchem Zustand), schreibt er `pruef.schluessel_rest`; fehlt sie, schreibt er nichts; ist die Prüfung nicht möglich, schreibt er den Satz von `pruef.schluessel_nicht_pruefbar`. Der Rückgabewert ist immer 0, damit das Entfernen nie daran scheitert. Jedes andere Argument, auch dieses unter Windows und macOS, ergibt rc 64. Ein Lauf sagt der IT, was fehlt. Er läuft alle Einzelprüfungen seiner Plattform (Windows 6, Ubuntu 8, macOS 6), auch wenn eine rot ist, und ändert nichts am Rechner. Er schreibt weder Geheimnisse noch Dateiinhalte noch Pfade außerhalb des Manifests: nur feste Texte und die Pfade aus dem Manifest. Die Tabelle unten gilt für Windows; die Prüfungen unter Ubuntu und macOS stehen im nächsten Absatz und in Teil C.

### Die sechs Prüfungen und ihre Zustände

Jede Einzelprüfung meldet einen Zustand. Jeder Zustand außer `ok` ergibt genau eine Zeile (bei `paketstand` je Datei eine). Der Zustand `nicht_pruefbar` gilt, wenn die Prüfung nicht möglich war (Recht fehlt, Frist von 10 s verstrichen): Er ist rot, nie still grün (fail closed).

| Prüfung | Zustände | Was geprüft wird |
|---|---|---|
| `halter` | `ok`, `fehlt`, `konto`, `gestoppt`, `unkonfiguriert`, `nicht_pruefbar` | Der Dienst `wb-halter` ist eingetragen, läuft unter `NT SERVICE\wb-halter`, ist gestartet und läuft nicht mit der Startkonfiguration (Halter-Vertrag, Abschnitt 2.2a, „Startkonfiguration“). `unkonfiguriert` ist rot, nie grün: Der Dienst läuft, bedient aber niemanden (Entscheid des Orchestrators, 02.12.2026; alt: Zustände ohne `unkonfiguriert`, Prüfung ohne den letzten Teil). `werkbank-pruefen` kennt den Zustand und seine Zeile (`Halter::Unkonfiguriert`); einen Leser, der ihn erkennt, gibt es erst mit dem Dienstrahmen des Halters (ein laufender Dienst ohne Pipe; `halter.json` darf eine Person nicht lesen). Unter Windows erkennt ihn seit dem 16.12.2026 der Leser von `wb pruefen` (Abschnitt „Leser unter Windows“: ein laufender Dienst, in der Auflistung von `\\.\pipe\` kein `wb-halter`). Bis dahin kennen `referenz.py` und die Fälle den Zustand nicht, und `pruefen.py` führt den Code in `NOCH_OHNE_BAU` (ein Fall für ihn macht diesen Eintrag rot). alt: „Woran der Prüfbefehl die Startkonfiguration erkennt, legt der Bau in `werkbank-pruefen` mit Referenz und Fällen fest; bis dahin kennen `referenz.py`, die Fälle und der Bau den Zustand nicht“ |
| `wfp` | `ok`, `dienst_fehlt`, `filter_fehlt`, `sperre_fehlt`, `nicht_pruefbar` | Der Filterdienst `wb-plattform` läuft, die Filtergruppe der Werkbank besteht, und jeder bekannte Agentencontainer hat sein Sperrpaar für jeden Loopback-Verkehr (Bedingung `FLAGS` mit `FWP_CONDITION_FLAG_IS_LOOPBACK`: 127.0.0.0/8, ::1 und jede eigene Adresse des Rechners; seit 10.12.2026, alt: „für 127.0.0.0/8 und ::1“) (A122) |
| `einstellungen` | `ok`, `fehlt`, `ungueltig`, `nicht_pruefbar` | Die Einstellungsdatei ist lesbar und gültig nach Vertrag 2 (`einstellungen::lesen`); bei `ungueltig` gehört der `einst.*`-Code dazu |
| `vault` | `ok`, `fehlt`, `kein_ordner`, `rechte`, `nicht_pruefbar` | Der Vault-Ordner besteht, ist ein Ordner und hat die Sollrechte (Annahme 4) |
| `paketstand` | Manifest `ok`, `fehlt`, `ungueltig`, `nicht_pruefbar`; dazu Bauart, Version und Dateien | `manifest.json` ist gültig nach diesem Vertrag; die installierte Version (`ProductVersion`) gleicht der des Manifests; jede Datei hat Größe und `sha256` des Manifests; im Produktordner liegt keine Datei außer `manifest.json`, die nicht im Manifest steht; `bau` ist `auslieferung` |
| `laufzeit` | `ok`, `fremd`, `fehlt`, `nicht_pruefbar` | Die Ladeprüfung der C-Laufzeit (Vertrag `windows-einschluss`, Nachtrag „Ladeprüfung der C-Laufzeit beim Start des Plattformdienstes“) am Prozess von `wb.exe`: `vcruntime140.dll` und `ucrtbase.dll` kommen nur aus dem Systemverzeichnis (`fremd` sonst), sind unter msvc geladen (`fehlt` sonst), und jede Abfrage gelingt (`nicht_pruefbar` sonst). Dieselbe Funktion wie im Dienst (`plattform::sys::laufzeit_pruefen`, Entscheidung `plattform::ladepfad::entscheiden`). Jeder Zustand außer `ok` ist rot, nie grün. Alle Programme des Pakets haben denselben Bau; ein roter Befund heißt, dass der Dienst `wb-plattform` mit 78 endet. Fehlt die Laufzeit in System32 bei gesetztem Schalter `/DEPENDENTLOADFLAG:0x800`, startet `wb.exe` nicht (0xC0000135), und es gibt keine Zeile (Entscheid des Orchestrators, 03.12.2026; neu, alt: ohne diese Prüfung) |

**Ubuntu (acht Prüfungen, Reihenfolge der Ausgabe):** `dienste` (`werkbank-kern.service`, `werkbank-bruecke.service` und `wb-halter.service` (Nachtrag Halter) je `ok`, `fehlt`, `inaktiv`, `fehlgeschlagen`, `nicht_pruefbar`; der Modellweg ist keine Einheit des Pakets und wird nicht geprüft; **Nachtrag Rolle aus der Gruppe:** dazu, als Teil dieser Prüfung, die Rollengruppe `wb-bruecke` (Lagefeld `rollengruppe`: `ok`, `fehlt`, `mitglied`, `nicht_pruefbar`) und das Rollenprogramm `/usr/lib/werkbank/werkbank-modellweg` (Lagefeld `rollenprogramm`: `ok`, `fehlt`, `modus`, `nicht_pruefbar`), beide Zeilen nach den Zeilen der Einheiten, die Gruppe zuerst; **Entscheid des Orchestrators, 28.11.2026:** danach die Kette des Halters (Lagefeld `halter_kette`: `ok`, `rechte`, `fehler`, `nicht_pruefbar`, Regel unten); danach „Neustart nötig“ (Lagefeld `neustart`: `ok`, `noetig`, `nicht_pruefbar`, Regel unten); fehlt ein Lagefeld, gilt `ok`, damit bleiben alle früheren Fälle und die Zahl acht), `apparmor` (`ok`, `unconfined`, `bwrap_fehlt`, `datei_fehlt`, `nicht_geladen`, `abweichend`, `fremd`, `probelauf`, `system_bwrap_frei`, `kopie_abweichend`, `nicht_pruefbar`), `einstellungen` (wie oben), `nutzerordner` (`/var/lib/werkbank/<nutzer>/`: `ok`, `fehlt`, `rechte` für Modus oder Eigentümer, `nicht_pruefbar`), `schluessel` (`ok`, `fehlt`, `art`, `eigentuemer`, `modus`, `leer`, `nicht_pruefbar`; nur Art, Eigentümer, Modus und Leere, nie der Inhalt), `copilot` (Anmeldung der Route `copilot` in der Ablage des Halters, Zustände `ok`, `ablage`, `fehlt`, `art`, `eigentuemer`, `modus`, `leer`, `form`, `nicht_pruefbar`; dazu der Befund zum alten Ort; siehe Prüfung `copilot` oben), `vault` (der Vorführ-Vault des Nutzers) und `paketstand` (wie oben, Wurzel `/`; fremde Dateien werden nur unter `usr/lib/werkbank/` und `usr/share/werkbank/` gesucht). **Der Nutzer (Nachtrag 20.11.2026, an earlier test run):** Ruft ein Nutzer ohne root auf (die reale Benutzerkennung, `getuid`, ist nicht 0), ist der Nutzer der der echten Kennung; sein Name kommt aus `/etc/passwd`, und `SUDO_USER` gilt dann nicht (eine Umgebungsvariable des Aufrufers legt keinen anderen Nutzer fest). Mit `sudo` (reale Kennung 0) ist der Nutzer der, der `sudo` aufrief (`SUDO_USER`). Ruft root ohne `SUDO_USER` auf, bleibt es wie bisher: ohne Nutzer sind Dienste, Nutzerordner und Schlüssel `nicht_pruefbar`. Ohne root läuft jede Sonde direkt als dieser Nutzer (kein `setpriv`). Eine Prüfung, die dem Nutzer nicht lesbar ist (etwa die Liste der geladenen Profile unter `/sys/kernel/security/apparmor/`), bleibt `nicht_pruefbar` (rot, nie still grün); dazu steht vor `pruef.rot` oder `pruef.ok` die Zeile `pruef.hinweis_sudo` (Lagefeld `ohne_root`, `true` bei einem Aufruf ohne root; ein Hinweis, kein Befund: er zählt nicht in `pruef.rot` und ändert den rc nicht). Er steht nach den anderen Hinweiszeilen. Fälle: `pruefung-linux-ohne-root-*`, `pruefung-linux-mit-root-nicht-pruefbar-ohne-hinweis`. **Ubuntus Profil ohne root (Nachtrag 1, 20.11.):** Die Liste der geladenen Profile ist ohne root nicht lesbar. Bei aktiver Sperre leitet der Befehl den Zustand von `bwrap-userns-restrict` dann aus der Probe des System-`bwrap` ab, die er als Nutzer startet (Kind liest `/proc/self/attr/current`): Enthält das Label des Kindes `bwrap` oder `unpriv_bwrap`, gilt das Profil als geladen (S1); scheitert die Probe mit `setting up uid map: Permission denied`, gilt es als nicht geladen (S0); sonst steht keine Zeile da (Lagefeld `ubuntu_profil` fehlt). Mit root bleibt die Liste der Profile die Quelle. Die Prüfung `apparmor` (unsere Labels) bleibt ohne root `nicht_pruefbar` mit `pruef.hinweis_sudo`. Fälle: `pruefung-linux-ohne-root-ubuntu-profil-*`. Welche Prüfungen ein Nutzer ohne root in der VM vollständig bekommt, steht in der Ergebnisdatei der Messung (Abschnitt „Aufruf ohne root“ der Zusagen). Das AppArmor-Profil gilt als `ok`, wenn die Sperre der Namensräume nicht aktiv ist und der Probelauf des Einschlusses gelingt.

Dazu kommen zwei Eingaben, die keine Prüfung sind: `konten` (Zahl der menschlichen lokalen Konten des Rechners, mindestens 1) und `stelle` (`ok` oder `fehlt`: die Entscheidungsstelle des Rechners ist eingerichtet; Annahme 3).

### Ausgabe und Codes

Ausgabe auf stdout, eine Zeile je Befund, ASCII, höchstens 200 Byte, Zeilenende LF: `<code>: <satz>`. Reihenfolge: `halter`, `wfp`, `einstellungen`, `vault`, `paketstand`, `laufzeit` (Entscheid des Orchestrators, 03.12.2026; alt: ohne `laufzeit`). Im `paketstand`: zuerst das Manifest; ist es nicht `ok`, folgt sonst nichts. Sonst `testbau`, `version`, dann die Dateien. Die Dateizeilen stehen nach Pfad (bytegenau), bei gleichem Pfad nach Art `fehlt`, `abweichend`, `fremd`. Es erscheinen höchstens 20 Dateizeilen; weitere ersetzt eine Zeile `paketstand_weitere` mit ihrer Zahl.

| Code | Satz (fest, ASCII) |
|---|---|
| `pruef.halter_fehlt` | `Der Dienst wb-halter ist nicht eingetragen.` |
| `pruef.halter_konto` | `Der Dienst wb-halter laeuft nicht unter dem Konto NT SERVICE\wb-halter.` |
| `pruef.halter_gestoppt` | `Der Dienst wb-halter ist nicht gestartet.` |
| `pruef.halter_unkonfiguriert` | `Der Dienst wb-halter laeuft mit der Startkonfiguration und bedient niemanden.` (Befund, rot, nie grün; Entscheid des Orchestrators, 02.12.2026; neu, alt: ohne diese Zeile) |
| `pruef.halter_nicht_pruefbar` | `Der Dienst wb-halter war nicht pruefbar.` |
| `pruef.wfp_dienst_fehlt` | `Der Filterdienst wb-plattform laeuft nicht.` |
| `pruef.wfp_filter_fehlt` | `Die Filtergruppe der Werkbank fehlt in der Filterplattform.` |
| `pruef.wfp_sperre_fehlt` | `Fuer einen Agentencontainer fehlt die Sperre fuer 127.0.0.0/8 und ::1.` |
| `pruef.wfp_nicht_pruefbar` | `Die Filter der Werkbank waren nicht pruefbar.` (auch, wenn die Engine keinen einzigen Agentencontainer nennt; Entscheid des Orchestrators, 16.12.2026) |
| `pruef.wfp_grenze` | `Ein einzelnes Projekt ohne jede Sperre erkennt diese Pruefung nicht.` (Windows, Hinweis, kein Befund: steht bei `wfp` `ok` direkt vor der letzten Zeile, zählt nicht mit und ändert keinen Exitcode; Entscheid des Orchestrators, 16.12.2026) |
| `pruef.einstellungen_fehlt` | `Die Einstellungsdatei fehlt oder ist nicht lesbar.` |
| `pruef.einstellungen_ungueltig` | `Die Einstellungsdatei ist ungueltig (<einst-code>).` |
| `pruef.einstellungen_nicht_pruefbar` | `Die Einstellungsdatei war nicht pruefbar.` |
| `pruef.vault_fehlt` | `Der Vault-Ordner fehlt.` |
| `pruef.vault_kein_ordner` | `Der Vault-Pfad ist kein Ordner.` |
| `pruef.vault_rechte` | `Der Vault-Ordner hat falsche Rechte.` |
| `pruef.vault_nicht_pruefbar` | `Der Vault-Ordner war nicht pruefbar.` |
| `pruef.paketstand_manifest_fehlt` | `Das Manifest des Pakets fehlt.` |
| `pruef.paketstand_manifest_ungueltig` | `Das Manifest des Pakets ist ungueltig.` |
| `pruef.paketstand_nicht_pruefbar` | `Der Paketstand war nicht pruefbar.` |
| `pruef.paketstand_testbau` | `Das Paket ist ein Testbau.` |
| `pruef.paketstand_version` | `Die installierte Version weicht vom Manifest ab.` |
| `pruef.paketstand_datei_fehlt` | `Die Datei <pfad> fehlt.` |
| `pruef.paketstand_datei_abweichend` | `Die Datei <pfad> weicht vom Manifest ab.` |
| `pruef.paketstand_datei_fremd` | `Die Datei <pfad> steht nicht im Manifest.` |
| `pruef.paketstand_weitere` | `<n> weitere Dateien weichen ab.` |
| `pruef.laufzeit_fremd` | `Die C-Laufzeit wird nicht aus dem Systemverzeichnis geladen.` (Windows; Entscheid des Orchestrators, 03.12.2026) |
| `pruef.laufzeit_fehlt` | `Die C-Laufzeit ist nicht geladen.` (Windows, nur msvc) |
| `pruef.laufzeit_nicht_pruefbar` | `Die Ladepruefung der C-Laufzeit war nicht pruefbar.` (Windows) |
| `pruef.dienst_fehlt` | `Der Dienst <einheit> ist nicht eingetragen.` (Ubuntu; `<einheit>` ist `werkbank-kern.service` oder `werkbank-bruecke.service`) |
| `pruef.dienst_inaktiv` | `Der Dienst <einheit> ist nicht aktiv.` |
| `pruef.dienst_fehlgeschlagen` | `Der Dienst <einheit> ist fehlgeschlagen.` |
| `pruef.dienst_nicht_pruefbar` | `Der Dienst <einheit> war nicht pruefbar.` |
| `pruef.rollengruppe_fehlt` | `Die Rollengruppe wb-bruecke fehlt; der Modellweg bekommt beim Halter keine Rolle.` (Nachtrag Rolle aus der Gruppe; Ubuntu) |
| `pruef.rollengruppe_mitglied` | `Die Rollengruppe wb-bruecke hat ein Mitglied, ein Passwort oder eine falsche Form; ein Prozess eines Kontos koennte die Rolle bruecke annehmen.` (Befund, rc 1; Regeln unten) |
| `pruef.rollengruppe_nicht_pruefbar` | `Die Rollengruppe wb-bruecke war nicht pruefbar.` |
| `pruef.rollenprogramm_fehlt` | `Das Rollenprogramm /usr/lib/werkbank/werkbank-modellweg fehlt.` |
| `pruef.rollenprogramm_modus` | `Das Rollenprogramm /usr/lib/werkbank/werkbank-modellweg hat nicht root:wb-bruecke mit Modus 2755.` |
| `pruef.rollenprogramm_nicht_pruefbar` | `Das Rollenprogramm war nicht pruefbar.` |
| `pruef.halter_kette_rechte` | `Der Halter startete nicht, weil er seine Kette nicht schreiben kann (halter.kette_rechte); Ordner halter/protokoll pruefen.` (Entscheid des Orchestrators, 28.11.2026; Ubuntu) |
| `pruef.halter_kette_fehler` | `Der Halter konnte Zeilen seiner Kette nicht schreiben (halter.kette_fehler im Journal); Ablehnungen fehlen in der Kette.` |
| `pruef.halter_kette_nicht_pruefbar` | `Das Journal des Halters war nicht pruefbar.` |
| `pruef.neustart_noetig` | `Ein Dienst der Werkbank laeuft noch mit dem Programm von vor dem Upgrade; Neustart noetig.` (Entscheid des Orchestrators, 28.11.2026; Ubuntu) |
| `pruef.neustart_nicht_pruefbar` | `Ob ein Dienst der Werkbank neu starten muss, war nicht pruefbar.` |
| `pruef.apparmor_bwrap_fehlt` | `Das Programm /usr/bin/bwrap fehlt.` |
| `pruef.apparmor_datei_fehlt` | `Die Datei des AppArmor-Profils fehlt.` |
| `pruef.apparmor_nicht_geladen` | `Das AppArmor-Profil ist nicht geladen.` |
| `pruef.apparmor_abweichend` | `Das AppArmor-Profil weicht vom Paket ab.` |
| `pruef.apparmor_fremd` | `Ein anderes AppArmor-Profil gilt fuer /usr/bin/bwrap.` |
| `pruef.apparmor_probelauf` | `Der Probelauf des Einschlusses scheitert.` |
| `pruef.apparmor_unconfined` | `Ein Profil der Werkbank ist ohne Einschraenkung geladen.` |
| `pruef.apparmor_system_bwrap_frei` | `Das System-bwrap ist fuer jeden Nutzer freigegeben.` (nur bei Freigabe durch ein Profil der Werkbank oder ohne Profil) |
| `pruef.hinweis_system_bwrap_ubuntu` | `Das System-bwrap ist durch das Ubuntu-Profil frei; die Firma kann dieses Profil entfernen.` (Hinweis, kein Befund) |
| `pruef.hinweis_ubuntu_profil_geladen` | `Das Ubuntu-Profil bwrap-userns-restrict ist geladen.` (Hinweis, kein Befund; nur bei aktiver Sperre) |
| `pruef.hinweis_ubuntu_profil_entladen` | `Das Ubuntu-Profil bwrap-userns-restrict ist nicht geladen.` (Hinweis, kein Befund; nur bei aktiver Sperre) |
| `pruef.hinweis_sudo` | `Ohne root waren nicht alle Pruefungen moeglich; fuer diese Pruefungen mit sudo aufrufen.` (Hinweis, kein Befund; nur unter Ubuntu bei einem Aufruf ohne root und nur, wenn mindestens eine Prüfung `nicht_pruefbar` meldet) |
| `pruef.hinweis_copilot_gruppe` | `Die Gruppe ist nicht als private Gruppe pruefbar. Abhilfe: chmod g-w <pfad>` (Nachtrag 1 zum Entscheid des Orchestrators, 28.11.2026; Hinweis, kein Befund; eine Zeile je Ebene über `geheim`, die für eine nicht private Gruppe schreibbar ist, nur bei `pruef.copilot_ablage`; steht vor den anderen Hinweisen) |
| `pruef.hinweis_ca_zugelassen` | `Die Zulassung der lokalen CA ist erteilt; die Cloud-Route ist nicht gesperrt.` (Hinweis, kein Befund; Ubuntu) |
| `pruef.hinweis_ca_offen` | `Die Zulassung der lokalen CA ist offen; die Cloud-Route ist gesperrt. Das ist kein Fehler der Installation.` (Hinweis, kein Befund, rc bleibt 0; Ubuntu) |
| `pruef.hinweis_ca_abgelehnt` | `Die Zulassung der lokalen CA ist abgelehnt; die Cloud-Route ist gesperrt.` (Hinweis, kein Befund, rc bleibt 0; Ubuntu) |
| `pruef.hinweis_ca_doppelt` | `lauf.json nennt ca_zulassung mehr als einmal; das gilt als offen, die Cloud-Route ist gesperrt.` (Hinweis, kein Befund, rc bleibt 0; Ubuntu; so liest das Paket einen doppelten Schlüssel: als `offen`) |
| `pruef.hinweis_harness_nicht_gefunden` | `<n> nicht gefunden in ~/.nvm/versions/node/v*/bin, ~/.local/bin, ~/.npm-global/bin, ~/.volta/bin, /usr/local/bin, /usr/bin; andere Orte werden nicht gesucht.` (Hinweis, kein Befund; `<n>` ist `copilot`, `pi` oder `opencode`; Ubuntu) |
| `pruef.hinweis_harness_ausserhalb` | `<n> liegt an einem gesuchten Ort, der echte Pfad aber nicht unter /usr, /opt, ~/.nvm, ~/.local, ~/.npm-global oder ~/.volta; er wird nicht genommen.` (Hinweis, kein Befund; Ubuntu) |
| `pruef.hinweis_harness_nicht_eingetragen` | `<n> liegt an einem gesuchten Ort, steht aber nicht in lauf.json; sudo dpkg-reconfigure werkbank.` (Hinweis, kein Befund; Ubuntu) |
| `pruef.hinweis_ca_unbekannt` | `Die Zulassung der lokalen CA war nicht lesbar; die Cloud-Route ist gesperrt.` (Hinweis, kein Befund, rc bleibt 0; Ubuntu; die Datei ist da, aber ein Verweis, kein JSON oder ohne einen der drei Werte; ein doppelter Schlüssel hat seit dem 21.11. die eigene Zeile `pruef.hinweis_ca_doppelt`) |
| `pruef.apparmor_kopie_abweichend` | `Die bwrap-Kopie des Produkts weicht vom System-bwrap ab.` |
| `pruef.apparmor_nicht_pruefbar` | `Das AppArmor-Profil war nicht pruefbar.` |
| `pruef.nutzerordner_fehlt` | `Der Ordner des Nutzers unter /var/lib/werkbank fehlt.` |
| `pruef.nutzerordner_rechte` | `Der Ordner des Nutzers hat falsche Rechte oder einen falschen Eigentuemer.` |
| `pruef.nutzerordner_nicht_pruefbar` | `Der Ordner des Nutzers war nicht pruefbar.` |
| `pruef.programmordner_verboten` | `Ein Programmordner in lauf.json beruehrt den Anmeldespeicher oder ein Geheimnis; der Einschluss lehnt jede Sitzung ab (5 verboten).` (Befund, rc 1; Ubuntu; steht nach dem Nutzerordner und vor der Schluesseldatei. Derselbe Code mit dem Satz `Der Ordner beruehrt den Anmeldespeicher oder ein Geheimnis; der Einschluss lehnt ihn ab (5 verboten).` ist die Ausgabe von `werkbank-pruefen --programmordner`) |
| `pruef.schluessel_fehlt` | `Die Schluesseldatei fehlt.` |
| `pruef.schluessel_art` | `Die Schluesseldatei ist keine gewoehnliche Datei.` |
| `pruef.schluessel_eigentuemer` | `Die Schluesseldatei gehoert nicht dem Nutzer.` |
| `pruef.schluessel_modus` | `Die Schluesseldatei hat nicht den Modus 0600.` |
| `pruef.schluessel_leer` | `Die Schluesseldatei ist leer.` |
| `pruef.schluessel_nicht_pruefbar` | `Die Schluesseldatei war nicht pruefbar.` |
| `pruef.copilot_fehlt` | `Die Anmeldedatei der Copilot CLI fehlt.` |
| `pruef.copilot_art` | `Die Anmeldedatei der Copilot CLI ist keine gewoehnliche Datei.` |
| `pruef.copilot_eigentuemer` | `Die Anmeldedatei der Copilot CLI gehoert nicht dem Nutzer.` |
| `pruef.copilot_modus` | `Die Anmeldedatei der Copilot CLI hat nicht den Modus 0600.` |
| `pruef.copilot_leer` | `Die Anmeldedatei der Copilot CLI ist leer.` |
| `pruef.copilot_form` | `Die Anmeldedatei der Copilot CLI hat falsche Form.` (nicht ein Wert von 1 bis 12288 druckbaren ASCII-Zeichen ohne Leerzeichen und genau ein abschließendes LF, Fund F11; alt: „1 bis 4096 …, mit oder ohne abschließendes LF“; geprüft wird die Form, der Inhalt erscheint nie) |
| `pruef.copilot_nicht_pruefbar` | `Die Anmeldedatei der Copilot CLI war nicht pruefbar.` |
| `pruef.copilot_ablage` | `Die Ablage des Halters hat falsche Rechte, einen falschen Eigentuemer oder einen Verweis.` (Nachtrag Halter; vor `pruef.copilot_fehlt` geprüft) |
| `pruef.copilot_alter_ort` | `Am frueheren Ort liegt noch eine Anmeldedatei der Copilot CLI; sie wird nicht mehr gelesen und muss weg.` (Nachtrag Halter; Befund, rc 1; steht nach der Zeile der Prüfung `copilot`) |
| `pruef.copilot_rest` | `Eine Anmeldedatei der Copilot CLI liegt noch da; apt purge loescht sie.` (nur bei `--vor-entfernen`) |
| `pruef.schluessel_rest` | `Eine Schluesseldatei liegt noch da; apt purge loescht sie.` (nur bei `--vor-entfernen`, also nach `apt remove`; Satz ohne Inhalt, Länge und Pfad) |
| `pruef.launchd_fehlt` | `Der Dienst werkbank.halter ist nicht eingetragen.` (macOS) |
| `pruef.launchd_gestoppt` | `Der Dienst werkbank.halter laeuft nicht.` |
| `pruef.launchd_konto` | `Der Dienst werkbank.halter laeuft nicht unter seinem eigenen Konto.` |
| `pruef.launchd_nicht_pruefbar` | `Der Dienst werkbank.halter war nicht pruefbar.` |
| `pruef.schluesselbund_fehlt` | `Der Schluesselbund-Eintrag des Modellwegs fehlt.` |
| `pruef.schluesselbund_nicht_pruefbar` | `Der Schluesselbund-Eintrag war nicht pruefbar.` |
| `pruef.einschluss_fehlt` | `Der Einschluss ist nicht verfuegbar.` |
| `pruef.einschluss_probelauf` | `Der Probelauf des Einschlusses scheitert.` |
| `pruef.einschluss_nicht_pruefbar` | `Der Einschluss war nicht pruefbar.` |
| `pruef.rot` | `<n> Befunde.` (letzte Zeile, wenn es mindestens einen Befund gibt; `n` zählt die Befundzeilen davor) |
| `pruef.ok` | `Alle <n> Pruefungen bestanden.` (`n` ist 6 unter Windows, 8 unter Ubuntu, 6 unter macOS; Windows: Entscheid des Orchestrators, 03.12.2026, alt: 5; Ubuntu: mit der achten Prüfung `copilot`, alt: 7) |
| `pruef.stelle_einrichten` | `Installation fertig, Stelle einrichten. Befehl: wb stelle einrichten` |
| `pruef.aufruf` | `Der Pruefbefehl kennt dieses Argument nicht.` (stderr) |
| `pruef.intern` | `Interner Fehler.` (stderr; entsteht nur durch einen Fehler im Programm, kein sichtbarer Fall) |

**Regeln der Rollengruppe und des Rollenprogramms (Nachtrag Rolle aus der Gruppe).** `rollengruppe` liest `/etc/group`, `/etc/passwd` und,
wenn vorhanden, `/etc/gshadow`, in dieser Reihenfolge der Zustände: `fehlt`, wenn `wb-bruecke` nicht in `/etc/group` steht; `mitglied`, wenn
die Gruppe mehr als einen Eintrag hat, ihre gid keine Zahl oder 0 ist, das vierte Feld ein Mitglied nennt, das Passwortfeld nicht `x`, `!`,
`*` oder leer ist, ein Konto in `/etc/passwd` sie als Hauptgruppe hat (jedes Konto, nicht nur die Person), oder ihr Eintrag in
`/etc/gshadow` ein Passwort (nicht leer und nicht mit `!` oder `*` beginnend), einen Verwalter oder ein Mitglied nennt; `nicht_pruefbar`,
wenn `/etc/group` oder `/etc/passwd` nicht lesbar ist oder `/etc/gshadow` da, aber nicht lesbar ist (ohne root der Normalfall; dann gilt
der Hinweis `pruef.hinweis_sudo`). `rollenprogramm` sieht `/usr/lib/werkbank/werkbank-modellweg` ohne Verweis an: `fehlt` ohne Eintrag;
`modus`, wenn es kein gewöhnliches File ist, nicht uid 0 gehört, seine Gruppe nicht die gid von `wb-bruecke` ist (oder die Gruppe fehlt)
oder sein Modus nicht genau 2755 ist; `nicht_pruefbar`, wenn der Blick scheitert. Gegenproben: Fälle
`pruefung-linux-rolle-*` (je Zustand ein Fall, dazu beide zugleich und ein Fall mit allen anderen Prüfungen grün). Grund
(Projektentscheid, 25.11.2026): Mit einem Konto in der Gruppe hätte jeder Prozess dieses Kontos die Rolle `bruecke`; ohne setgid hätte der
Modellweg keine.

**Kette des Halters (Entscheid des Orchestrators, 28.11.2026; Nachtrag 1 vom selben Tag).** `halter_kette` liest nur das Journal des
jüngsten Aufrufs der Nutzereinheit `wb-halter.service` des Nutzers, nur den Text der Meldungen und höchstens 20000 Zeilen. Die Kennung des
Aufrufs ist `InvocationID` aus derselben Abfrage `systemctl --user show`, die den Zustand der Einheit liest (als root mit
`--machine=<nutzer>@`). Gelesen wird mit
`journalctl --no-pager -q -o cat -n 20000 _SYSTEMD_USER_UNIT=wb-halter.service _UID=<uid> _SYSTEMD_INVOCATION_ID=<kennung>` (mit root und
ohne; der Befehl liest nur). `rechte`, wenn eine Meldung mit `halter.kette_rechte:` beginnt (ein Start, der ohne schreibbare Kette mit 78
endete); sonst `fehler`, wenn eine Meldung mit `halter.kette_fehler:` beginnt (eine Zeile der Kette ging verloren); sonst `ok`. Läuft der
Halter nach einer behobenen Kette wieder, zählt die frühere Ablehnung nicht mehr (grün ohne neuen Boot); ist er gescheitert, ist der jüngste
Aufruf genau der gescheiterte und bleibt rot. `nicht_pruefbar` ohne uid des Nutzers, ohne `InvocationID`, bei einer leeren oder einer
Kennung, die nicht aus 32 Hexziffern (`0-9a-f`) besteht, oder wenn `journalctl` nicht startet, die Frist überschreitet oder nicht mit 0
endet. Es gibt keinen Rückfall auf das Journal seit dem Boot (alt: `-b`, das blieb nach einer behobenen Kette bis zum nächsten Boot rot). Ein
Wort mitten in einer Meldung zählt nicht. Die Zeilen selbst stehen im Vertrag des Halters (`rust/spec/halter/README.md`, Abschnitt 2.3,
„Kette“). `--vor-entfernen` sagt zur Kette nichts. Gegenproben: Fälle `pruefung-linux-halter-kette-*` (je Zustand ein Fall, ohne Feld,
ausdrücklich `ok`, die Reihenfolge nach dem Rollenprogramm, ohne root mit Hinweis, `--vor-entfernen`) und `sammeln-kette-*` (grün nach dem
Neustart, gescheiterter Aufruf rot, keine, leere oder falsch geformte Kennung rot, `journalctl` scheitert). Grund: Ein Fehler der Kette ließ
jede Ablehnung ohne Spur; der Prüfbefehl macht ihn sichtbar.

**Neustart nötig (Entscheid des Orchestrators, 28.11.2026, Form 3).** `neustart` sagt, ob eine laufende Einheit des Pakets (Kern, Brücke,
Halter) noch das Programm von vor einem Upgrade ausführt. Die Abfrage ist dieselbe `systemctl --user show --no-pager --timestamp=unix` mit
`LoadState`, `ActiveState`, `MainPID`, `ExecMainStartTimestamp` und `InvocationID`; das Programm jeder Einheit ist das ihres `ExecStart`
(`/usr/lib/werkbank/werkbank-kern`, `werkbank-bruecke`, `werkbank-halter`). Eine Einheit, die nicht `active` ist oder `MainPID=0` hat,
zählt hier nicht (ihre Zeile in `dienste` sagt es). **Als root:** `/proc/<MainPID>/exe` endet auf ` (deleted)`, oder Gerät und Inode des
Prozesses weichen von der Datei ab: alt. **Ohne root** (das Ziel von `/proc/<pid>/exe` ist dann nicht lesbar, gemessen): Die Startzeit
`ExecMainStartTimestamp` (`@<Sekunden>`) liegt in einer früheren Sekunde als die ctime der Datei: alt. Die mtime taugt nicht, sie ist die
Bauzeit (gemessen). `noetig`, wenn eine Einheit alt ist; sonst `nicht_pruefbar`, wenn bei einer Einheit die Abfrage scheitert, `MainPID`
fehlt, die Datei fehlt, der Link nicht lesbar ist oder die Startzeit fehlt; sonst `ok`. Hergeleitet, nicht gemessen: Eine Änderung der
Rechte der Datei nach dem Start ändert auch die ctime und meldet ohne root einen Neustart, der nicht nötig ist; als root nicht. Die Zeile
steht nach der Kette des Halters, noch in der Prüfung `dienste`; fehlt das Lagefeld, gilt `ok`. `--vor-entfernen` sagt dazu nichts.
Gegenproben: Fälle `pruefung-linux-neustart-*` (je Zustand, ausdrücklich `ok`, die Reihenfolge nach der Kette, ohne root mit Hinweis,
`--vor-entfernen`) und `sammeln-neustart-*` (root mit gleicher Datei, ` (deleted)`, anderer Inode, unlesbarem Link; ohne root alt, neu,
dieselbe Sekunde, ohne Startzeit; inaktive Einheit, fehlende Datei, gescheiterte Abfrage). Grund: Ohne `SUDO_USER` liefen alter Halter,
Kern und Brücke nach einem Upgrade mit gelöschter Datei weiter, und der Prüfbefehl sagte nichts (gemessen; `rust/spec/paket`, Abschnitt
„Upgrade und laufende Dienste“).

Der Befehl nennt den Satz und den Code, nicht mehr: Er sagt nicht, wie man den Fehler behebt. Der Grund ist die Zusage „keine Pfade und keine Inhalte“; eine Behebungsanleitung gehört in die Einrichtungsanleitung (A137).

### Leser unter Windows (Nachtrag 16.12.2026)

Herkunft: Entscheid des Orchestrators, 16.12.2026 (Bau der Leser von `wb pruefen`; Code `werkbank-pruefen`, `src/wb/sammeln_win.rs`).

**Regel, bindend: jeder Leser ist fail closed.** Was er nicht lesen kann (ein Recht fehlt, die Frist von 10 s verstreicht, eine Abfrage
scheitert, ein Wert ist unbekannt oder die Form ist nicht die erwartete), bleibt `nicht_pruefbar`. Ein Grün entsteht nur aus einem
positiven Beleg. Die fünf Prüfungen laufen nebeneinander; wer nach 10 s (gemeinsam, ab dem Start) nicht geantwortet hat oder dessen
Lauf abbricht, ist `nicht_pruefbar`. Die Entscheidung (gelesene Werte zu Zustand) ist von den Systemabfragen getrennt und läuft auf
jedem System.

| Prüfung | Quelle | Recht | Stand |
|---|---|---|---|
| `halter` | Dienstverwaltung: Eintrag, Konto (`lpServiceStartName`) und Status von `wb-halter`; dazu die Pipe des Halters (ein laufender Dienst ohne Pipe ist `unkonfiguriert`) | Abfrage der Dienstverwaltung (Status und Konto eines Dienstes liest die Standardliste jedem angemeldeten Konto, hergeleitet); `halter.json` liest eine Person nie | gebaut: `dienstrahmen::sys::dienst_lesen("wb-halter")` und `dienstrahmen::dienstlage::pipe_da("wb-halter")` (Pipe `\\.\pipe\wb-halter`, Halter-Vertrag 2.2a, Schritt 4; die Auflistung von `\\.\pipe\`, keine Verbindung); Zustand zwischen gestartet und gestoppt: `nicht_pruefbar`. alt: „Entscheidung gebaut; Leser fehlt (OPEN 16.12.a), bis dahin `nicht_pruefbar`“ |
| `wfp` | Dienstverwaltung: Status von `wb-plattform`; Filter-Engine: Filtergruppe und je bekanntem Agentencontainer die Sperren mit `FWP_CONDITION_FLAG_IS_LOOPBACK` auf beiden Schichten | Dienst: Person (wie bei `halter`); Filter-Engine: Administrator (hergeleitet); eine Person bekommt von der Engine den Code 5 und damit `nicht_pruefbar` | gebaut: `dienstrahmen::sys::dienst_lesen("wb-plattform")`, dann `plattform::sys::wfp_lesen()`; Container sind die SIDs mit einem Block des Dienstes im eigenen Sublayer (Nachtrag 16.12.2026 „Leser für `wb pruefen`“ im Vertrag `windows-einschluss`); ein Projekt, dem das ganze Sperrpaar fehlt, ist unsichtbar (OPEN 16.12.a). Dienst nicht eingetragen oder nicht gestartet: `dienst_fehlt` ohne Blick in die Engine. alt: „Entscheidung gebaut; Leser fehlt (OPEN 16.12.a), bis dahin `nicht_pruefbar`“ |
| `einstellungen` | `lauf.json` der aufrufenden Person (`%ProgramData%\agent-workbench\lauf\<SID>\lauf.json`, geöffnet mit `winsys::verwaltet_oeffnen` für die eigene SID), Schlüssel `einstellungen`; die Datei mit `winsys::eigen_oeffnen`, dann `einstellungen::lesen` (Code `einst.*` bei `ungueltig`) | Person (Besitzerin der Datei) | gebaut. Fehlt `lauf.json` oder nennt es den Schlüssel nicht, ist die Prüfung `nicht_pruefbar` (der Ort ist unbekannt). Fehlt die Datei, ist sie nicht von der Person oder ist ihre Liste offen, ist sie `fehlt` (nicht lesbar) |
| `vault` | `lauf.json`, Schlüssel `vault`; `winsys::eigen_oeffnen(…, Art::Ordner, …)` | Person | gebaut. `fehlt`: der Ordner fehlt; `kein_ordner`: eine Datei oder ein Verweis; `rechte`: anderer Besitzer oder eine Liste, die Dritte außer `SYSTEM` zulässt (Annahme 4: Ja-Nein-Prüfung, hier die Sollrechte eines eigenen Ordners der Person) |
| `paketstand` | `manifest.json` im Produktordner (`manifest::pruefen_fuer` mit `windows-x64`), jede Datei mit Größe und `sha256` (`winsys::ungefolgt_oeffnen`, `winsys::sha256_strom`), jede Datei im Produktordner, die nicht im Manifest steht (ohne Rücksicht auf Groß- und Kleinschreibung), `bau` und `version`; Zeilen und Ordnung wie unter Ubuntu | Lesen im Produktordner (Person) | gebaut. Die Version steht als Text (`REG_SZ`) im Wert `Version` des Schlüssels `HKLM\SOFTWARE\agent-workbench` (Entscheid des Orchestrators, 16.12.2026; alt: „`ProductVersion` der MSI“, dafür gab es keinen Leser und keinen festen Ort); den Wert schreibt die MSI (eine andere Spur). Der Leser liest zuerst die Zugriffsliste des Schlüssels (`winsys::registry_deskriptor`): Besitzer und jeder erlaubende Eintrag, der für den Schlüssel selbst gilt, mit einem Recht zum Ändern (`KEY_SET_VALUE`, `KEY_CREATE_SUB_KEY`, `KEY_CREATE_LINK`, `DELETE`, `WRITE_DAC`, `WRITE_OWNER`, `GENERIC_WRITE`, `GENERIC_ALL`, `MAXIMUM_ALLOWED`) müssen `SYSTEM`, die Administratoren oder `TrustedInstaller` sein; ein nur vererbter Eintrag (`INHERIT_ONLY_ACE`, etwa `CREATOR OWNER` des Elternschlüssels) und ein verbietender Eintrag zählen nicht. Dann den Wert (`winsys::registry_wert`): nur `REG_SZ`, Ziffern und Punkte, höchstens 32 Zeichen. Fehlender Schlüssel, nicht lesbare Liste, fremder Schreiber, fehlender Wert, andere Art oder Form: `nicht_pruefbar` (ein gültiges Manifest allein ist nie grün). Die Version prüft `produktversion_aus` in `sammeln_win.rs`; Liste und Wert werden nacheinander gelesen (kein gemeinsamer Griff) |

Die Eingaben `konten` und `stelle` sagt der Vertrag für Windows nicht (Annahme 3 nennt nur den Befehl `wb stelle einrichten`); sie
bleiben `1` und `fehlt` und der Code 20 kommt unter Windows noch nicht (OPEN 16.12.c).

**Offen (16.12.2026).**
- a) `halter` und `wfp` (gebaut am 16.12.2026, ungemessen): Der Leser der Dienste steht in `dienstrahmen`, der der Engine in `plattform`.
  Offen bleibt, ob eine Person Status und Konto von `wb-halter` und `wb-plattform` lesen darf (Standardliste, hergeleitet), ob die
  Engine einer Person den Code 5 gibt (hergeleitet), und die Grenze der Container: ein Projekt, dem das ganze Sperrpaar fehlt, ist
  für `wfp` nicht zu sehen, weil die Engine die einzige Liste ist. Wer das schließen will, braucht eine Liste der Projekte außerhalb der
  Engine (die Projektliste der Stelle, im Vertrag `windows-einschluss` „später“). Entscheid des Orchestrators, 16.12.2026: `wfp` ist
  `ok` nur, wenn die Engine mindestens einen Container nennt und jeder sein Sperrpaar hat; ohne Container `nicht_pruefbar`; bei `ok`
  nennt die Ausgabe die Grenze mit `pruef.wfp_grenze`. Offen: die Liste der erwarteten Container aus den Projektwurzeln, die
  `wb laufordner anlegen` in `einschluss.json` des Laufordners der Person schreibt (Schlüssel `projektwurzeln`); dann wird auch ein
  einzelnes fehlendes Projekt rot. alt: „a) `halter` und `wfp`: Es fehlt eine
  Lesefunktion für den Status und das Konto eines Dienstes […] und für die Filter der Engine je `AppContainer`-SID.“
- b) `paketstand` (gebaut am 16.12.2026, ungemessen): Der Ort der Version ist `HKLM\SOFTWARE\agent-workbench`, Wert `Version`; die MSI muss
  ihn schreiben (andere Spur) und der Schlüssel darf nur von `SYSTEM`, den Administratoren und `TrustedInstaller` beschreibbar sein.
  Bis die MSI den Wert schreibt, ist `paketstand` auf einer echten Maschine `nicht_pruefbar`. alt: „Der Ort der Version der MSI ist nicht
  festgelegt (der `ProductCode` ist je Fassung ein anderer)“.
- c) `konten` und `stelle` (siehe oben).
- d) `einstellungen`: Annahme 2 nennt `firmenvorgabe.json` als Ort der Einstellungsdatei; Vertrag 2 (Abschnitt „Ort der Datei“, geschlossen am
  03.12.2026) trennt sie von der Arbeitskopie der Person, die `einstellungen::lesen` prüft. Der Leser prüft die Arbeitskopie, den Ort
  nennt `lauf.json`. Ob die Firmenvorgabe eine eigene Prüfung braucht, entscheidet der Betreiber. Hergeleitet, nicht entschieden.

**Erwartung nach einer frischen Installation ohne Einrichtung (Stand mit den Lesern vom 16.12.2026).** `wb pruefen` ist rot (rc 1):
`halter` ist `pruef.halter_unkonfiguriert`, wenn der Dienst mit der Startform läuft (läuft er nicht oder fehlt er, `pruef.halter_gestoppt`
oder `pruef.halter_fehlt`), `wfp` ist `pruef.wfp_nicht_pruefbar`, solange noch kein Projekt besteht, und als Person ohne
Administratorrecht immer (alt: „`ok`, wenn `wb-plattform` läuft, die Gruppe besteht und noch kein Projekt besteht“); `paketstand` ist `ok`, wenn die MSI den Wert `Version` schrieb und er dem Manifest
gleicht, sonst `pruef.paketstand_nicht_pruefbar`; `einstellungen` und `vault` sind `nicht_pruefbar`, weil `lauf.json` der Person fehlt
(der Ort ist unbekannt); `laufzeit` ist `ok`. Rot bleibt damit richtig für `halter` (Startform), `einstellungen` und `vault`, solange
`wb laufordner anlegen` nicht lief. Nach der Einrichtung (Halter mit Konto und Pipe, `lauf.json`, Einstellungsdatei und Vault der
Person) ist die Erwartung `pruef.ok` (rc 0), gemessen nicht. alt: „`halter` und `wfp` `nicht_pruefbar` (a), `paketstand`
`nicht_pruefbar` (b) […] für `halter`, `wfp` und `paketstand` ist es ein Mangel des Lesers, nicht der Installation.“

### Exitcodes

| rc | Bedeutung |
|---|---|
| `0` | kein Befund; letzte Zeile `pruef.ok` (A20) |
| `1` | mindestens ein Befund; letzte Zeile `pruef.rot` |
| `20` | **A108: Ausgang des Prüfbefehls nach der Installation, „Installation fertig, Stelle einrichten“.** Die Installation selbst (`apt`, `msiexec`) liefert diesen Code nicht. Kein Befund; nur die Stelle fehlt, und der Rechner hat mindestens zwei Konten. Die einzige Zeile ist `pruef.stelle_einrichten`. Das ist kein Fehlschlag. |
| `64` | Aufruf falsch (ein Argument), eine Zeile auf stderr |
| `70` | interner Fehler, eine Zeile auf stderr |

Regeln zu A108, mit ihren Gegenproben als Fälle:

- Fehlt die Stelle auf einem Rechner mit **einem** Konto, gilt rc 0 (Gegenprobe 1).
- Gibt es **irgendeinen** Befund, gilt rc 1 und die Zeile der Stelle entfällt, damit niemand den Code 20 für einen Fehler hält und die letzte Zeile nie zwei Bedeutungen trägt (Gegenprobe 2). Die Zeile erscheint erst, wenn alles andere in Ordnung ist.
- Der Code 20 gehört dem Prüfbefehl, nicht `msiexec` (siehe „Installation und Orte“). Die frühere Installation (`install.sh`) nutzte die Codes 10 und 11; sie gelten im Neubau nicht weiter.

Frist: Eine Einzelprüfung dauert höchstens 10 s, dann gilt sie als `nicht_pruefbar`. Der ganze Lauf dauert höchstens 30 s (Zusage; die Messung folgt mit dem Bau).

## Gemeinsam: Rückweg beim Update (A76; Entscheid des Orchestrators, 16.12.2026)

Der Rückweg geht nie rückwärts. Er spielt den Stand der letzten guten Fassung mit einer höheren Fassungsnummer als normales Update ein:
unter Windows als Hauptupgrade der MSI, unter Ubuntu als deb mit höherer `Version`. Grund: Die MSI lehnt ein älteres Paket über einem
neueren ab (`DowngradeErrorMessage`, `rust/paket/bau.py` Befehl `wxs`), und eine Erstinstallation über einem vorhandenen
`%ProgramData%\agent-workbench` bricht ab (Abschnitt „MSI-Bau mit WiX 5.0.2“, `LaunchCondition`). Deinstallieren mit `PURGE=1` löscht die
Daten der Personen und gehört nie zum Rückweg. Vor dem Einspielen prüft der Rückweg die langlebigen Dateien. Trägt eine Datei eine
Form, die der alte Stand nicht lesen kann, sagt er ab und ändert nichts (fail closed).

Begriffe: **A** ist die letzte gute Fassung, **B** die installierte kaputte Fassung, **C** die Rückwegfassung. C hat den Stand von A
und eine Nummer über B.

Dateien: `rust/paket/rueckweg.py` (Bau), `rust/paket/rueckweg/formen.txt` (Formen, Orte, Leser),
`rust/paket/rueckweg/ziel.py` (Prüf- und Einspielprogramm für Ubuntu, im Bündel `werkbank-rueckweg.py`),
`rust/paket/rueckweg/rueckweg.ps1` (dasselbe für Windows PowerShell 5.1, nur ASCII) und die Fälle `rust/paket/test_rueckweg.py`.

### Aufruf

Zwei Schritte, getrennt nach Ort:

```
python3 -I -B rust/paket/rueckweg.py bauen --ziel windows|deb --alt <commit> --ueber <B> --version <C> --ausgabe <ordner>
    [--schritt 1|2] [--bauschritt <befehl>] [--repo <ordner>] [--formen <datei>]
```

Der Bau läuft auf dem Bauhost (deb: Ubuntu 26.04; Windows: dort, wo heute die MSI entsteht, OPEN 4). Er schreibt ein
**Rückwegbündel** in `--ausgabe`: das Paket (`werkbank_<C>_amd64.deb` bzw. `wb-<C>-windows-x64-unsigniert.msi`), das Prüf- und
Einspielprogramm (`werkbank-rueckweg.sh` mit `werkbank-rueckweg.py` bzw. `rueckweg.ps1`), die Herkunftsdatei `rueckweg.json` und
`SHA256SUMS`. `--ausgabe` darf noch nicht bestehen (sonst 64).

Auf dem Zielrechner, als Administrator bzw. root, im Ordner des Bündels:

```
sudo sh werkbank-rueckweg.sh [--nur-pruefen]                                     (Ubuntu)
powershell -NoProfile -ExecutionPolicy Bypass -File rueckweg.ps1 [-NurPruefen]   (Windows)
```

Ablauf des Programms in dieser Reihenfolge:

1. **Prüfen, ohne etwas zu ändern:** die Rechte, die Summen des Bündels, die installierte Fassung, die langlebigen Dateien. Ein roter
   Befund gibt 10 bis 14 (Tabelle unten). Mit `--nur-pruefen` endet das Programm nach einer grünen Prüfung mit 0.
2. **Dienste von B anhalten.** Ubuntu: jede laufende Einheit `werkbank-*` und `wb-*` (Dienst und Socket) des Systems und jedes Nutzers
   mit aktivem Nutzer-Manager (`loginctl list-users`, Namen geprüft wie im Abschnitt „Upgrade und laufende Dienste“), Sockets zuerst,
   die Einheiten der Nutzer vor denen des Systems. Windows: jeder laufende Dienst, dessen Programm im Produktordner
   `%ProgramFiles%\agent-workbench\` liegt (so führt die MSI von B ihre Dienste, also auch `wb-dienst`, `wb-halter`, `wb-modellweg` und
   `wb-helfer`). Scheitert ein Anhalten: Code 16, die schon angehaltenen starten wieder.
3. **Die Dateien ein zweites Mal prüfen.** Jetzt schreibt B nicht mehr. Ist die zweite Prüfung rot: Code 15, die angehaltenen
   Dienste starten wieder.
4. **Nur bei grün einspielen:** `apt-get install --yes <bündel>/werkbank_<C>_amd64.deb` bzw.
   `msiexec /i <bündel>\wb-<C>-windows-x64-unsigniert.msi /qn /l*v <bündel>\rueckweg-<C>.log`. Scheitert es: Code 20, die angehaltenen
   Dienste starten wieder (dann laufen sie als B, denn der Installer hat zurückgerollt).
5. **Danach** startet das Programm die angehaltenen Dienste wieder, jetzt als C. Eine Einheit, die C nicht mehr hat oder die nicht
   startet, nennt es mit `rueckweg.dienst_start <name>`; der Code bleibt 0, denn C ist eingespielt.

Der Rückweg ändert `bau.py` und die Paketvorlagen nicht. Der Bau nutzt die Bauschritte des alten Stands, so wie A damals gebaut wurde.
Die Prüfung liegt darum neben dem Paket, nicht im Paket (Grund: Ein Stand vor diesem Abschnitt kennt keine Prüfung; ein Eingriff in
seine MSI oder sein `preinst` wäre ein anderer Stand als A). Die Prüfung im Paket selbst ist Frage (b) in OPEN 61.

### Herkunft des alten Stands

- `--alt` ist ein Commit (voller Hash oder ein Name, den `git rev-parse --verify <alt>^{commit}` auflöst; sonst 64). Der Bau schreibt
  den vollen Hash und den Hash des Baums nach `rueckweg.json`.
- Der Bau holt den Stand mit `git archive <alt>` in einen leeren Arbeitsordner `<ausgabe>.arbeit`, nie aus dem Arbeitsbaum. Ein
  schmutziger Arbeitsbaum stört darum nicht. Den Arbeitsordner löscht der Bau am Ende, auch bei einem Fehler.
- Er ändert genau zwei Stellen: `version` im Abschnitt `[package]` von `rust/crates/dienst/Cargo.toml` und `version` im Eintrag
  `name = "dienst"` von `rust/Cargo.lock`, beide von der Fassung bei A auf C. Steht die Fassung bei A als `version.workspace = true`,
  ändert er statt der ersten Stelle `[workspace.package]` in `rust/Cargo.toml`. Jede Stelle muss genau einmal vorkommen und genau eine
  Zeile ändern; zusammen sind das 2 Dateien und 4 Diff-Zeilen (wie im Bau des Blocks „Rückweg“ vom 15.12.2026). Sonst 65,
  `rueckweg.stand_abweichung <datei>`. Die Liste der geänderten Dateien steht in `rueckweg.json` unter `geaendert`.
- Dann ruft er die Bauschritte des alten Stands im Arbeitsordner auf. deb: `rust/paket.sh deb --version <C> --ausgabe <paketordner>`,
  mit `--schritt`, wenn es gesetzt ist und `paket.sh` von A die Option kennt (sonst 64). Windows: `--bauschritt` ist Pflicht (sonst 64),
  denn `paket.sh windows` ist nicht gebaut; der Befehl läuft mit `sh -c` im Arbeitsordner und bekommt `WB_RUECKWEG_VERSION`,
  `WB_RUECKWEG_AUSGABE` und, wenn gesetzt, `WB_RUECKWEG_SCHRITT`. `--bauschritt` gilt auch für das deb, wenn er gesetzt ist. Die
  Prüfung `version_dienst` von `bau.py msi` bleibt so grün. Endet der Bauschritt mit 65 oder 127, gibt der Bau denselben Code, bei
  jedem anderen Code ungleich 0 70; die Zeile ist `rueckweg.bauschritt rc=<n>`. Fehlt danach das Paket: 70, `rueckweg.paket_fehlt`.
- Reproduzierbar heißt: Derselbe Aufruf mit denselben Werkzeugen gibt dieselbe Herkunft (Commit, Baum, geänderte Dateien). Mit einem
  festen Bauschritt sind auch Paket, `rueckweg.json` und `SHA256SUMS` byte-gleich (Fall RW-B9). Ob ein echter Bau des deb oder der MSI
  byte-gleich ist, ist nicht gemessen.

### Fassungsschema

Die Nummer C gibt die Person, die baut, mit `--version` an. Der Bau prüft sie und schlägt nichts selbst vor:

1. Form `a.b.c` wie im Manifest (ohne führende Null, `a` und `b` höchstens 255, `c` höchstens 65535); sonst 64. Dasselbe gilt für
   `--ueber`.
2. C liegt über B (`--ueber`) und über der Fassung des Crates `dienst` bei A, verglichen Feld für Feld als Zahl; sonst 65,
   `rueckweg.fassung_nicht_hoeher`. Die MSI vergleicht nur die ersten drei Felder, darum gibt es kein viertes.
3. **Keine Kollision:** Keine Fassung des Crates `dienst` in einem Commit eines Zweigs oder Tags des Repos ist gleich C (der Bau liest
   die Fassung in jedem Commit von `git log --all`, der `rust/crates/dienst/Cargo.toml` oder `rust/Cargo.toml` ändert), und es gibt
   keinen Tag `v<C>`. Sonst 65, `rueckweg.fassung_vergeben`.
4. Die Nummer C ist danach vergeben. Die nächste echte Fassung liegt über C. Der Bau schreibt diese Regel als Zeile in die Ausgabe. Einen
   Tag setzt er nicht; das tut, wer das Bündel ablegt (OPEN 61 c).

Beispiel: A = 0.1.4, B = 0.1.5. Dann ist C = 0.1.6, die nächste echte Fassung mit dem Fix 0.1.7.

### Langlebige Dateiformen, Leser und Absage

Eine langlebige Datei lebt länger als ein Start und trägt eine Formnummer `fassung` (eine Ganzzahl auf oberster Ebene). Für jede Form
ermittelt der Bau aus dem **alten** Stand die Menge der Nummern, die der Leser annimmt. `rust/paket/rueckweg/formen.txt` nennt je Form
die Orte und je Leser die Datei und ein Muster mit einer Gruppe. Der Bau liest die Datei des Lesers mit `git show <alt>:<pfad>`; das
Muster muss genau einmal treffen, die Zahlen in der Gruppe sind die Menge. Haben mehrere Leser dieselbe Form, gilt nur, was jeder
annimmt (Schnitt). Trifft ein Muster nicht genau einmal, fehlt eine von mehreren Leserdateien einer Form bei A, ist der Pfad bei A
keine Datei, ist der Schnitt leer oder hat eine Form keinen Leser (oder den Leser `-`), endet der Bau mit 65,
`rueckweg.leser_unbekannt <form>` (fail closed: ein Leser, den der Bau nicht versteht, gibt kein Bündel). alt: „Trifft ein Muster nicht
genau einmal, fehlt die Datei bei A, ist der Schnitt leer oder hat eine Form keinen Leser (oder den Leser `-`), endet der Bau mit 65“.
Die Mengen stehen danach in `rueckweg.json`, je Leser mit `Datei:Zeile` bei A unter `leser`.

**Form bei A unbekannt** (Entscheid des Orchestrators, 16.12.2026, OPEN 61 j): Nennt `formen.txt` für eine Form genau eine Leserdatei
und gibt es diesen Pfad im Baum von A gar nicht (`git ls-tree <alt> -- <pfad>` ist leer), liest A diese Form nicht; Dateien dieser Form
sind für A tote Reste. Dann ist das kein Fehler des Baus: Die Form steht in `rueckweg.json` unter `unbekannt` (und nicht unter `formen`
und `leser`), das Prüfprogramm prüft ihre Dateien nicht und schreibt je Form die Zeile `rueckweg.form_bei_alt_unbekannt <form>` auf
stderr. Das ist ein Hinweis; der Code bleibt, wie er ohne die Form wäre. Liegt die Form bei A in einer anderen Datei, als `formen.txt`
nennt, gilt das nicht: Dann braucht `formen.txt` eine zweite Leserzeile, und eine fehlende von mehreren Dateien bleibt 65.

Stand der Leser am 16.12.2026 (development, gelesen mit `git grep`; die Muster von `formen.txt` gegen diese Dateien prüft Fall RW-L):

| Form | Ort (`formen.txt`) | Leser (Datei:Zeile, Stand 16.12.2026) | angenommen | Absage-Code |
|---|---|---|---|---|
| `lauf` | jede Datei `lauf.json` unter den Datenwurzeln (Windows `%ProgramData%\agent-workbench\lauf\<SID>\lauf.json`; Ubuntu `/etc/werkbank/lauf.json`, `rust/crates/lauf/src/konfig.rs:46`) | `rust/crates/lauf/src/konfig_form.rs:315` | 1 | `rueckweg.form_neuer lauf` |
| `einschluss` | jede Datei `einschluss.json` (Windows `…\lauf\<SID>\einschluss.json`) | `rust/crates/einschluss/src/konfig_windows.rs:144` | 1 | `rueckweg.form_neuer einschluss` |
| `harness` | jede Datei `harness.json` (Windows `%ProgramData%\agent-workbench\admin\harness.json`) | `rust/crates/werkbank-pruefen/src/wb/laufdateien.rs:384` | 1 | `rueckweg.form_neuer harness` |
| `einstellungen` | jede Datei `firmenvorgabe.json` und die Datei aus dem Schlüssel `einstellungen` jeder `lauf.json` | `rust/crates/einstellungen/src/aufbau.rs:378` | 1, 2, 3 | `rueckweg.form_neuer einstellungen` |
| `halter` | jede Datei `halter.json` (Windows `…\halter\halter.json`; Ubuntu `/etc/werkbank/halter.json`) | `rust/crates/halter/src/konfig.rs:460` | 1 | `rueckweg.form_neuer halter` |
| `bestand` | jede Datei `lauf.bestand` | `rust/crates/dienst/src/bestand.rs:75` | 1 | `rueckweg.form_neuer bestand` |
| `marken` | jede Datei `ordnermarken.json` und `ordnermarken.json` im Ordner aus dem Schlüssel `zustand` jeder `lauf.json` | `rust/crates/lauf/src/marke_regel.rs:132` | 1 | `rueckweg.form_neuer marken` |
| `entwurf` | jede Datei `s-*.json` direkt in einem Ordner namens `entwurf` unter den Datenwurzeln (der Ordner aus `lauf.entwurf` der Startdatei des Dienstes, `rust/crates/dienst/src/startdatei.rs:590`; Beispiel im Code `/var/lib/werkbank/entwurf`, `startdatei.rs:1780`) | `rust/crates/dienst/src/dienst/entwurf/zustand.rs:56` | 1 | `rueckweg.form_neuer entwurf` |

Datenwurzeln: Ubuntu `/etc/werkbank` und `/var/lib/werkbank`, Windows `%ProgramData%\agent-workbench`. Das Programm sucht dort bis
zur Tiefe 4 nach den Namen (`name:`) und nach Ordnern eines Namens (`ordner:<ordner>/<muster>`, dann die passenden Einträge direkt
darin) und folgt keinem Verweis. Ein Ort aus einem Schlüssel von `lauf.json` gilt nur, wenn der Wert ein absoluter
Pfad ist. Jeder Pfad wird je Form einmal geprüft.

Nicht geprüft, mit Grund:

- Die Startdatei des Dienstes und die Startdateien der Anforderung (`rust/crates/dienst/src/anfordern.rs`): Der Dienst schreibt sie bei
  jedem Start neu, in der Form seiner eigenen Fassung.
- Protokoll- und Auditzeilen: Kein Leser des Produkts liest sie beim Start.
- Die Zielliste je Sitzung `<zustand>/sitzungen/<kennung>.zielliste.json` (`fassung` 1, `rust/crates/lauf/src/ziele.rs:73`): Sie bleibt nach
  der Sitzung stehen (`rust/crates/lauf/src/ablauf.rs:966`). Der Dienst prüft beim Vergeben einer Nummer nur, ob sie da ist
  (`rust/crates/dienst/src/dienst.rs:2356`), nicht ihre Form. Ob ein anderer Leser eine alte Zielliste beim Start liest, ist nicht bis
  zum Code verfolgt (hergeleitet: der Modellweg liest die Liste seiner eigenen Sitzung; OPEN 61 d).

**Die Zustandsdatei je Sitzung** ist die Datei `<kennung>.json` der Entwurfsmarkierung (Vertrag `dienst`, Nachtrag 08.12.2026,
Punkt 1a, `rust/spec/dienst/VERTRAG.md` um Zeile 3147). Sie gehört zu den langlebigen Formen (gelesen am Code von development, Stand 16.12.2026):
Der Dienst schreibt sie (`rust/crates/dienst/src/dienst/entwurf/zustand.rs:35`), sie bleibt mit `offen` über das Ende des Dienstes
hinaus stehen, und beim Start liest der Dienst jede Datei des Ordners (`rust/crates/dienst/src/dienst/entwurf.rs:474` bis `:480`). Die
Annahmestelle ist `zustand.rs:56` (`fassung` genau 1). Eine Datei in anderer Form gilt dort als `offen` mit `nicht_lesbar` und
sperrt das Tor der Sitzung (fail closed beim Leser, kein Absturz); der Rückweg sagt vorher ab. Die Datei gibt es nur unter Unix
(`zustand.rs:198` bis `:220`: unter Windows schreibt und liest der Dienst nichts). Der Ordner ist Modus 0711 und gehört dem Konto des
Dienstes; root sieht ihn. Ein Ordner `entwurf` außerhalb der Datenwurzeln wird nicht gefunden (OPEN 61 d). alt: „Die Zustandsdatei je
Sitzung ist nicht ausgenommen: Ihr Leser ist nicht bis zum Code verfolgt (OPEN 61 d). Bis er in `formen.txt` steht, endet **jeder**
Bau eines Bündels mit 65, `rueckweg.leser_unbekannt sitzung` (Entscheid des Orchestrators, 16.12.2026: rot bis belegt).“ Die alte Zeile
`sitzung` der Tabelle nannte als Ort den Ordner `sitzungen` von `lauf.json`; das war falsch: Dort legt der Läufer je Start einen neuen
Ordner an (`rust/crates/lauf/src/ablauf.rs:1169`, `AlreadyExists` endet mit `SitzungBelegt`). alt: „| `sitzung` | jede `*.json` im Ordner
aus dem Schlüssel `sitzungen` jeder `lauf.json` | **Leser fehlt** (`-`) | – | Bau rot: `rueckweg.leser_unbekannt sitzung` |“

Absage-Regel des Prüfprogramms je Datei:

- Datei fehlt: grün (der alte Stand legt sie an oder braucht sie nicht).
- Datei ist kein JSON-Objekt, größer als 1 MiB, `fassung` fehlt oder ist keine Ganzzahl (auch `true`, `1.0` oder `"1"`): Absage
  `rueckweg.form_unlesbar <form> <pfad>`.
- `fassung` liegt nicht in der Menge des alten Stands: Absage `rueckweg.form_neuer <form> <pfad> fassung=<n> alt_liest=<menge>`.
- Ein Verweis, ein Ordner oder eine Datei, die das Programm nicht öffnen kann: Absage `rueckweg.datei_gesperrt <form> <pfad>`.

Das Prüfprogramm liest nur. Es schreibt keine dieser Dateien, auch nicht zur Probe.

### Ausgabe und Exitcodes

Bau (`rueckweg.py bauen`): 0 Bündel fertig; 64 Aufruf; 65 ein `rueckweg.*`-Code oder Code 65 der Bauschritte des alten Stands; 70 ein
Bauschritt scheitert oder liefert kein Paket; 127 Werkzeug fehlt. Bei jedem Code ungleich 0 gibt es kein `--ausgabe` (der Bau schreibt in
`<ausgabe>.neu` und benennt erst am Ende um; `.neu` und `.arbeit` löscht er bei einem Fehler).

Prüf- und Einspielprogramm auf dem Ziel:

| Code | Bedeutung | Zeile auf stderr |
|---|---|---|
| 0 | nur nach gelungenem Einspielen, oder mit `--nur-pruefen` nach grüner Prüfung | `rueckweg: ok <C>` bzw. `rueckweg: ok <C> geprueft`; davor je Form bei A unbekannt `rueckweg.form_bei_alt_unbekannt <form>` (Hinweis, auch vor einem anderen Code) |
| 10 | mindestens eine Datei trägt eine neuere Form | je Datei `rueckweg.form_neuer …`, dann `rueckweg: abgesagt, nichts geaendert` |
| 11 | eine Datei ist unlesbar oder gesperrt, keine neuer | je Datei `rueckweg.form_unlesbar …` bzw. `rueckweg.datei_gesperrt …`, dann dieselbe Schlusszeile |
| 12 | nicht als Administrator bzw. root | `rueckweg.rechte` |
| 13 | `rueckweg.json` fehlt oder hat das falsche Ziel, eine Summe in `SHA256SUMS` stimmt nicht oder eine Datei fehlt | `rueckweg.buendel <datei>` |
| 14 | die installierte Fassung ist nicht kleiner als C, oder kein Paket ist installiert | `rueckweg.fassung_installiert <fassung>` bzw. `… keine` |
| 15 | die zweite Prüfung nach dem Anhalten ist rot | je Datei `rueckweg.form_neuer_nach_halt …` bzw. `rueckweg.form_unlesbar …`, dann `rueckweg: abgesagt, Dienste wieder gestartet` |
| 16 | ein Dienst hält nicht an | `rueckweg.dienst_halt <name>`, dann `rueckweg: abgesagt, Dienste wieder gestartet` |
| 20 | das Einspielen ist gescheitert; der Code von `msiexec` bzw. `apt-get` steht in der Zeile | `rueckweg.einspielen rc=<n> log=<pfad>` |
| 64 | Aufruf (Ubuntu) | `usage: …` |
| 127 | `python3` fehlt (Ubuntu) | `rueckweg.python3_fehlt` |

Die Codes 10 bis 16 und 20 sind eindeutig und nie 2, 3 oder 5. Bei 10 bis 14 hat das Programm nichts geändert, nichts angehalten und
nichts gestartet. Bei 15 und 16 hat es nur Dienste angehalten und wieder gestartet. Die Prüfung gibt alle Befunde aus, nicht nur den
ersten; 10 geht vor 11. Der Text nennt Pfade und Nummern, nie Inhalte der Dateien. Unter Windows gilt `msiexec` 3010 (Neustart nötig)
als gescheitert (Code 20), bis OPEN 61 h entschieden ist.

### Verhalten bei Abbruch

- Absage (10 bis 14): Kein Paket wird eingespielt, kein Dienst angehalten, keine Datei geändert. B bleibt installiert und läuft weiter.
- Absage nach dem Anhalten (15, 16): Die angehaltenen Dienste starten in umgekehrter Reihenfolge wieder. Startet einer nicht, steht
  `rueckweg.dienst_start <name>` in der Ausgabe. B bleibt installiert.
- Scheitert das Einspielen (20): Es gilt das Rollback des Installers. Die MSI rollt das Hauptupgrade zurück, B bleibt (Abschnitt
  „Rollback der Erstinstallation“ für die Aktionen, die Teil B4 zurücknimmt). Bei `apt-get` gilt das Verhalten von `dpkg`: scheitert
  `preinst` von C, bleibt B; scheitert `postinst`, ist C entpackt und `half-configured` (Teil A, „Upgrade und laufende Dienste“).
  Danach startet das Programm die angehaltenen Dienste wieder.
- Das Fenster zwischen Prüfung und Einspielen ist geschlossen: Die zweite Prüfung läuft, wenn B angehalten ist. Ein Programm außerhalb
  der Dienste (etwa `wb laufordner anlegen` durch einen Administrator) kann danach noch schreiben; dann lehnt der Leser von C die
  Datei beim Start ab, denn jeder Leser der Tabelle nimmt nur seine Nummern an (fail closed, hergeleitet).

### Was der Admin tut

1. Das Bündel über einen zweiten Weg prüfen (die sha256 von `SHA256SUMS`, wie A71).
2. **Das Paket im Bündel nie allein mit `msiexec` oder `apt-get` einspielen, immer über das Prüfprogramm.** Der Handweg umgeht die
   Prüfung der Dateien (OPEN 61 b).
3. Auf jedem betroffenen Rechner zuerst `--nur-pruefen`, dann das Programm ohne die Option.
4. Bei 10, 11 oder 15: Die genannten Dateien nie von Hand umschreiben. Der Rückweg auf diesen Stand ist nicht möglich. Es bleiben eine
   Fassung über B mit dem Fix (vorwärts) oder der Notweg ohne Daten (`PURGE=1`, dann A; die IT richtet jede Person neu ein). Die Wahl
   trifft die IT.
5. Bei 16: Den genannten Dienst prüfen (`systemctl status` bzw. `sc.exe query`), dann neu starten.
6. Bei 14: Die installierte Fassung prüfen; ein zweiter Rückweg braucht ein neues Bündel mit einer höheren Nummer.
7. Bei 20: Das Protokoll aus der Zeile lesen; B ist installiert.
8. Nach 0: `wb-dienst.exe --version` bzw. `werkbank-kern --version` zeigt C; die Dateien der Personen sind da (Außentest AT-13).

### Fälle

`rust/paket/test_rueckweg.py`, nur Standardbibliothek, ohne Netz, alles in Wegwerf-Ordnern. Die Fälle laufen noch nicht im Tor
`paket` (OPEN 61 i).

Bau (Wegwerf-Repo, Stellvertreter für die Bauschritte des alten Stands):

| Fall | Lage | Soll |
|---|---|---|
| RW-B1 | gültiger Aufruf, A = 0.1.4, B = 0.1.5, C = 0.1.6 | 0; Bündel mit Paket, Prüfprogramm, `rueckweg.json` (Commit, Baum, A, B, C, Mengen, Leser mit Zeile), `SHA256SUMS`; Diff gegen das Archiv genau 4 Zeilen in 2 Dateien; ein anderer Eintrag gleicher Fassung im Lock bleibt |
| RW-B2 | C = B | 65, `rueckweg.fassung_nicht_hoeher`; kein Bündel |
| RW-B3 | C unter der Fassung bei A | 65, `rueckweg.fassung_nicht_hoeher` |
| RW-B4 | C steht als Fassung von `dienst` in einem Commit eines anderen Zweigs | 65, `rueckweg.fassung_vergeben`; mit einer freien Nummer 0 |
| RW-B5 | Tag `v<C>` besteht | 65, `rueckweg.fassung_vergeben` |
| RW-B6 | die Leserdatei ist bei A da, aber das Muster trifft nicht oder zweimal; Leser `-`; eine von zwei Leserdateien einer Form fehlt bei A; der Leserpfad ist bei A ein Ordner | 65, `rueckweg.leser_unbekannt <form>`; kein Bündel. alt: „Leserstelle einer Form fehlt bei A oder steht zweimal; Leser `-`; `formen.txt` dieses Baums gegen ein A ohne diese Leser“ |
| RW-B7 | `--alt` löst nicht auf | 64 |
| RW-B8 | der Bauschritt endet mit 65, 1 oder 127; er liefert kein Paket | 65, 70, 127; 70 `paket_fehlt`; kein `--ausgabe`, kein `.neu`, kein `.arbeit` |
| RW-B9 | zwei Bauten aus demselben Aufruf | Paket, `rueckweg.json` und `SHA256SUMS` byte-gleich |
| RW-B10 | ein Leser bei A nimmt `fassung` 1 und 2; zwei Leser einer Form | die Menge `1,2`; der Schnitt |
| RW-B11 | `version.workspace = true` bei A | `[workspace.package]` geändert; `geaendert` nennt `rust/Cargo.toml` und `rust/Cargo.lock` |
| RW-B14 | falsche Aufrufe (Fassung mit führender Null, über 255, Ziel `pkg`, Windows ohne `--bauschritt`, `--schritt 3`, `--ausgabe` besteht) | 64; kein Bündel |
| RW-B12 | die eine Leserdatei einer Form fehlt bei A; `formen.txt` dieses Baums gegen ein A ohne jede dieser Dateien | 0; die Form steht unter `unbekannt`, nicht unter `formen` und `leser`; im zweiten Fall alle acht Formen unter `unbekannt` |
| RW-B13 | Windows mit `--bauschritt`; deb mit `--schritt 1` | 0; Bündel mit `rueckweg.ps1`; `--schritt 1` erreicht den Bauschritt |

Prüfprogramm Ubuntu (`ziel.py` mit einem Stellvertreter des Systems: Rechte, installierte Fassung, Dienste, Anhalten, Starten und
`apt-get` schreiben ihren Aufruf in eine Liste) und Windows (`rueckweg.ps1`, in PowerShell geladen; dieselben Funktionen sind durch
Stellvertreter ersetzt; RW-W\* mit der Nummer des passenden RW-P):

| Fall | Lage | Soll |
|---|---|---|
| RW-P1, RW-W1 | alle Dateien in der Form des alten Stands, zwei Dienste | 0; anhalten, einspielen, in umgekehrter Folge starten |
| RW-P2, RW-W2 | `lauf.json` mit `fassung` 2, alter Stand liest 1 (**Gegenprobe der Absage**) | 10; Zeile mit `form_neuer lauf`, Pfad, `fassung=2`, `alt_liest=1`; nichts angehalten, nie eingespielt; alle Dateien byte-gleich (sha256 vorher und nachher) |
| RW-P3 | zwei Dateien neuer, eine davon über zwei Orte gefunden | 10; beide Zeilen; jeder Pfad einmal |
| RW-P4 | `ordnermarken.json` kein JSON | 11, `form_unlesbar marken` |
| RW-P5, RW-W3 | `fassung` als `"1"`, `true`, `1.0`, `null`; ein Array; ein Verweis an der Stelle der Datei | 11; beim Verweis `datei_gesperrt` |
| RW-P6 | Dateien fehlen | 0 |
| RW-P7, RW-W7 | `--nur-pruefen`, alles gut | 0; nichts angehalten, nie eingespielt |
| RW-P8, RW-W8 | Paket, `rueckweg.json` oder Programm im Bündel verändert; `SHA256SUMS` fehlt | 13; nie eingespielt |
| RW-P9, RW-W9 | installiert ist C, höher oder nichts | 14 |
| RW-P10, RW-W10 | `apt-get` endet mit 100 bzw. `msiexec` mit 1603 | 20, `rc=100` bzw. `rc=1603`; der angehaltene Dienst startet wieder |
| RW-P11, RW-W11 | ohne Rechte | 12; das Bündel wird nicht gelesen |
| RW-P12 | Inhalt einer Datei enthält einen Geheimnistext | keine Zeile der Ausgabe enthält ihn |
| RW-P13, RW-W13 | B schreibt beim Anhalten eine neuere Form (zweite Prüfung rot) | 15; Zeile `form_neuer_nach_halt`; die Dienste laufen danach wieder (in umgekehrter Folge gestartet); nie eingespielt |
| RW-P14, RW-W14 | der zweite von drei Diensten hält nicht an | 16, `dienst_halt <name>`; nur der erste startet wieder; nie eingespielt |
| RW-P16, RW-W16 | `rueckweg.json` führt eine Form unter `unbekannt`, eine Datei dieser Form liegt da | 0 (auch mit `--nur-pruefen`); genau eine Zeile `rueckweg.form_bei_alt_unbekannt <form>`; eingespielt |
| RW-P15, RW-W15 | im Ordner `entwurf` eine Datei `s-3.json` mit `fassung` 2 und eine mit 1; eine `s-5.json` in einem anderen Ordner, eine `anders.json` im Ordner `entwurf` | 10; genau eine Zeile `form_neuer entwurf` mit dem Pfad von `s-3.json`; nichts angehalten, nie eingespielt |

Dazu: die Codes sind 10 bis 16 und 20, nie 2, 3 oder 5; `rueckweg.ps1` ist nur ASCII und ohne Schreibweisen, die erst PowerShell 7
kennt; **RW-L** prüft die Muster von `formen.txt` gegen die Leser dieses Baums (Mengen wie in der Tabelle; alt: „`sitzung` rot“). Die Fälle
RW-W\* brauchen PowerShell (`WB_PWSH` oder `pwsh` im PATH) und sind ohne sie rot, nie übersprungen. Unter PowerShell 7 auf Linux
gemessen ist nicht dasselbe wie Windows PowerShell 5.1: Den echten Weg mit Diensten und `msiexec` misst der Außentest „Rückweg“ in
der Windows-VM (Schritte R1 bis R5), dazu dann RW-P1, RW-P2 und RW-P13 mit einem gebauten Bündel (OPEN 61 e).

### OPEN des Abschnitts

Siehe OPEN 61.

## Gemeinsam: Sicherung und Wiederherstellung (A19), nur Schnittstelle und Zusage

Gebaut wird später. Dieser Vertrag legt nur fest, was der Bau einhalten muss.

**Nachtrag (Entscheid des Orchestrators, 17.12.2026):** Den vollständigen Vertrag für Sicherung und Wiederherstellung hat `rust/spec/sicherung/README.md` (A19, A140, A151). Er übernimmt die Befehle, S1 bis S6 und die Codes dieses Abschnitts und präzisiert sie; wo er abweicht, gilt er. OPEN 13 ist dort geschlossen.

```
wb sichern <zielordner>          schreibt genau eine Sicherungsdatei in den Zielordner, Pfad auf stdout
wb wiederherstellen <datei>      stellt aus der Sicherungsdatei den Betrieb wieder her
```

Zusagen:

| Nr | Zusage | geprüft durch |
|---|---|---|
| S1 | Die Sicherung läuft im laufenden Betrieb und liest einen **in sich stimmigen Stand**: Das Protokoll ist bis zu einer vollständigen Zeile gesichert und die Kettenprüfung der Sicherung grün. | Außentest, später |
| S2 | Der Umfang der Sicherung steht als Positivliste wie der Lieferumfang. Eine Datei außerhalb der Liste kommt nicht hinein. | Fälle, später |
| S3 | Die Sicherung enthält **kein Geheimnis im Klartext**. Ob sie das Geheimnisfach des Halters überhaupt enthält, ist offen (OPEN 13). | Gegenprobe, später |
| S4 | `wiederherstellen` prüft **vor dem ersten Schreiben**: Form der Datei, Prüfsummen, Kettenprüfung des Protokolls. Eine verletzte Prüfung bricht ab, ohne etwas zu ändern (kein Teilzustand). | Fälle, später |
| S5 | `wiederherstellen` läuft auf einem Rechner, auf dem nur das Paket installiert ist (Rechner geleert). Danach ist `wb pruefen` rc 0 oder 20, die Protokollprüfung grün und die Anmeldung möglich. | Außentest (A19), später |
| S6 | Die Sicherung ändert den Betrieb nicht und schreibt nur in den Zielordner. Sie schreibt nie in den Produktordner. | Außentest, später |

Reservierte Codes (Namensraum `sich.`, noch keine Tabelle): Exitcodes `0`, `64` Aufruf, `65` Sicherung ungültig (Prüfsumme oder Kette), `66` Datei oder Ziel nicht lesbar oder nicht beschreibbar, `69` Betrieb läuft und darf nicht überschrieben werden, `70` intern.

## Sicherheitszusagen als prüfbare Eigenschaften (Windows und gemeinsam)

Die Zusagen des deb stehen im Teil A (ZL1 bis ZL7), die Außentests des deb dort (AL-1 bis AL-10) und die des pkg im Teil C (AM-1 bis AM-5).

| Nr | Zusage | Prüfung |
|---|---|---|
| Z1 | Ein Auslieferungsbau enthält die Attrappe nicht. | Fälle `manifest-merkmal-verboten-*`, `liste-ausschluss-getroffen-attrappe`; Außentest AT-8 |
| Z2 | Paketinhalt, Manifest und Positivliste nennen dieselben Dateien. Eine Datei ohne Eintrag kommt nicht mit, ein Eintrag ohne Datei bricht den Bau. | Fälle `liste-ungelistet*`, `liste-fehlt-im-baum`; AT-8 |
| Z3 | Kein Testwerkzeug, kein Entwicklerwerkzeug und kein Skript im Paket; kein Python, kein Node. Einzige Laufzeit für JavaScript ist Bun in der festen Fassung des Abschnitts „Gelieferte Laufzeit Bun für pi (Windows)“, nur im Windows-Paket, nur unter `lib/bun/` und nur für pi (Nachtrag 01.12.2026, Entscheid des Orchestrators, 30.11.2026). alt: „Kein Testwerkzeug, kein Entwicklerwerkzeug und kein Skript im Paket; kein Python, kein Node.“ | Fälle `liste-ausschluss-getroffen-*`; AT-4; für Bun die sha256 der Zeile `fremd:bun` (OPEN 35); für pi (Nachtrag 01.12.2026) der Ordner `lib/pi/dist/bundle/` mit der Ausnahme `!lib/pi/dist/bundle/` und der sha256 jeder Datei (Quelle `fremd-ordner:`); für die Hüllen von pi und opencode (Nachtrag 04.12.2026, Vertrag gate, E2) je Datei die Ausnahme `!<ziel>` und die sha256 der Quelle `eigen:`, nur für die Ziele von `EIGEN_ZIELE`; für jiti (folgt mit pi) der Ordner `lib/pi/node_modules/jiti/` wie pi. alt: ohne die Hüllen und ohne jiti |
| Z4 | Jede Bibliothek im Paket steht in der Stückliste mit Lizenz und Herkunft `crates.io`. Ausnahme: eine gelieferte Fremddatei (Quelle `fremd:`) steht mit ihrer Herkunft im Paketvertrag, für Bun `github.com/oven-sh/bun` (Nachtrag 01.12.2026; Referenz OPEN 35). | Fälle `stueckliste-*`; AT-9 |
| Z5 | Die ausgelieferte MSI trägt eine gültige Authenticode-Signatur; ein manipuliertes Paket wird abgelehnt. Der Signaturschlüssel liegt nie im Repository und nie im Bauablauf des Produkts. | AT-2 |
| Z6 | Die Installation braucht kein Netz und keine Eingabe. | AT-1, AT-5 |
| Z7 | Produktordner und Admin-Pfad sind für normale Nutzer schreibgeschützt; neue Dateien entstehen nur im Profil. | AT-3 |
| Z8 | Der Prüfbefehl ändert nichts und gibt weder Geheimnisse noch Dateiinhalte noch Pfade außerhalb des Manifests aus. | Fälle `pruefung-*` (Zeilen sind feste Texte); AT-6 |
| Z9 | Eine nicht mögliche Prüfung ist rot, nie grün (fail closed). | Fälle `pruefung-*-nicht-pruefbar` |
| Z10 | Je Befund genau eine Zeile; die Reihenfolge ist fest; ein Lauf nennt alle Befunde, nicht nur den ersten. | Fälle `pruefung-alles-rot`, `pruefung-paketstand-sortiert` |
| Z11 | Der erste Start jedes Programms nach der Installation dauert nicht länger als beim zweiten Start plus die Zeit des Echtzeitschutzes, weil die Installation es vorgestartet hat (A126). | AT-7 |
| Z12 | Die MSI enthält keine aus WiX stammende Datei (keine Erweiterungsbibliothek in der Binary-Tabelle, kein WiX-Bootstrapper). | AT-8 (zusätzlich: Binary-Tabelle der MSI auflisten) |
| Z13 | Für jedes Programm mit Startprüfung und für `wb-plattform.exe` (ohne Startprüfung; Teil A2, Punkt 1) setzt die MSI unter `LocalDumps` einen Schlüssel mit `DumpCount` 0, der genau wie die gelieferte Datei heißt (Nachtrag 01.12.2026, Entscheid des Orchestrators). | `bau.py lieferliste`, Tests `Lieferliste`, `LieferlisteEcht`; im MSI-Bau der Vergleich mit der Tabelle `Registry` (Teil B); AT-14 |
| Z14 | Jedes Programm des Windows-Pakets mit dem Ziel msvc (alle außer `modellweg.exe`, Absatz „Ziel je Programm“; Entscheid des Orchestrators, 05.12.2026; alt: „Jedes Programm des Windows-Pakets“) bindet die C-Laufzeit dynamisch, importiert `VCRUNTIME140.dll` und lädt sonst nur DLLs des Merge Modules `Microsoft_VC143_CRT_x64.msm` und DLLs von Windows; die MSI bringt das Merge Module unverändert mit (Entscheid des Orchestrators, 01.12.2026, Option B; alt: „bindet die C-Laufzeit statisch und lädt keine DLL des Visual-C++-Redistributable“). | `bau.py crt`, Tests `CrtMergeModule`; `bau.py lieferliste` (`merge-module.txt`); AT-15 |

## Außentests (Windows-VM, Teil B)

Alle laufen in einer Windows-VM (eigener Schnappschuss je Lauf, kein Token in der VM, je Block höchstens 30 Minuten). Dieser Vertrag startet keine VM. AT-8 braucht keine Windows-VM.

| Nr | Ausgangslage | Handlung | Erwartet | Gemessen |
|---|---|---|---|---|
| AT-1 | frische VM, kein Netz, kein WSL | MSI mit dem Befehl oben installieren (A72, M4) | Rückgabe 0 oder 3010, Eingabeaufforderungen 0, **Gesamtdauer höchstens 15 Minuten** | Rückgabewert, Dauer in Sekunden, Eingabeaufforderungen |
| AT-2 | echte MSI und ein Zweitpaket mit einem geänderten Byte | `Get-AuthenticodeSignature` je Paket; stille Installation beider | die echte hat Status `Valid`, die manipulierte nicht (`HashMismatch`); die manipulierte wird nicht installiert | Status, Rückgabewerte; ob `msiexec` allein ablehnt, ist offen (OPEN 2) |
| AT-3 | installiertes Paket, normaler Nutzer | schreiben in `%ProgramFiles%\agent-workbench\` und `%ProgramData%\agent-workbench\admin\` (alt: `%ProgramFiles%\Werkbank\`, `%ProgramData%\Werkbank\admin\`); danach eine Sitzung mit Suche (A73) | beide Schreibversuche scheitern, neue Dateien nur im Profil | Rückgabe ungleich 0; Prüfsummen von Produktordner und Admin-Pfad vorher und nachher gleich |
| AT-4 | Positivliste des Pakets | Prüfliste der VM: WSL, Python, Node nicht vorhanden; `werkbank-kern --version` und je ein Unterbefehl für Hooks und Brain laufen (A60; Entscheid des Orchestrators, 03.12.2026: kein Sammelprogramm `wb`; alt: „`wb --version` und je ein Unterbefehl für Hooks und Brain laufen“). Unter Windows steht `werkbank-kern` für `bin\wb-dienst.exe` (OPEN 50 (a)). Brain prüft AT-4 mit dem Aufruf `rangkern.exe search <vault> probe -k 1 --today 2026-12-03` über einen Test-Vault mit einer Notiz (Titel `probe`, ein Satz mit dem Wort `probe`); bestanden bei rc 0 und mindestens einem Treffer in der Ausgabe (`"hits":[{`) (gemessen im Abnahmeblock des Pilots am 04.12.2026 in der Windows-VM: rc 0, ein Treffer; OPEN 51). alt: „Brain prüft AT-4 mit einem Aufruf von `rangkern.exe`; den Aufruf legt die Messung im nächsten VM-Block fest (OPEN 51).“ Hooks prüft AT-4 nach Vertrag `gate`, Abschnitt 13 (Bau G2): `werkbank-gate --version` mit rc 0, dazu je Format ein erlaubter und ein verbotener Aufruf von `werkbank-gate pruefe --format <copilot\|wb> --ereignis vor`, die Eingabe aus einer Datei der Prüfliste über stdin; unter Windows steht `werkbank-gate` für `bin\wb-gate.exe`. Die Eingabedateien sind der Text `stdin.text` der Proben `g-02/windows-view`, `g-03/windows-create`, `g-15/windows-pi-read`, `g-15/windows-pi-write-ausserhalb`, `g-15/windows-opencode-read` und `g-07/opencode-list` (Windows) und `g-02/view-im-arbeitsordner`, `g-03/create-etc`, `g-15/pi-read`, `g-15/pi-write-ausserhalb`, `g-15/opencode-read` und `g-07/opencode-list` (Ubuntu) aus `rust/spec/gate/faelle/`; erwartet ist `erwartet` derselben Probe byte-genau, Abweichungen 0. Bis zur Messung in der VM zählt der Teil Hooks nicht als bestanden (OPEN 51). alt: „Der Teil Hooks bleibt ausstehend (OPEN 51): Er zählt nicht als bestanden und bleibt rot, bis ein Hook-Programm im Paket liegt (Entscheid des Orchestrators, 03.12.2026).“ alt: „Heute nicht ausführbar: OPEN 50 (Name und `--version` des Kerns unter Windows) und OPEN 51 (Hooks und Brain)“. `wb-dienst --version` ist gebaut (OPEN 50); alt: „Heute nicht ausführbar: `wb-dienst --version` ist noch nicht gebaut (OPEN 50)“ | Rückgabe 0; Hooks: die sieben Rückgabewerte und Zeilen je Plattform gleich den Proben (alt: „Hooks rot“) | Prüfliste, Rückgabewerte, stdout und stderr der Hooks |
| AT-5 | VM, deren Netz nur den eigenen Rechner erreicht | Installation, Start, ein Lauf mit lokaler Attrappe der Modell-Quelle (A69) | alles gelingt | Mitschnitt: Verbindungen zu Adressen außerhalb des Rechners 0 |
| AT-6 | installierte VM | je Code der Tabelle den Zustand erzeugen (Dienst anhalten, Filtergruppe löschen, Einstellungsdatei beschädigen, Rechte am Vault ändern, Datei ändern, entfernen und hinzufügen), `wb pruefen` ausführen | Zeilen und rc wie in den Fällen `pruefung-*`; ohne Fehler rc 0 | Zeilen und rc je Zustand; Abweichungen 0 |
| AT-7 | VM mit Echtzeitschutz, frisch installiert | den ersten Start von `wb.exe` messen, danach den zweiten (A126) | der erste Start liegt nicht über dem gemessenen Wert der ersten Starts (0,8 bis 10,3 s) und nicht über dem zweiten Start plus 100 ms Abstand | Zeiten beider Starts |
| AT-8 | gebaute MSI (jeder Host mit `msiextract` oder `msiexec /a`) | alle Dateien der MSI entpacken und mit Manifest und Positivliste vergleichen; Auslieferungs-MSI auf die Attrappe absuchen | Dateimenge der MSI = Manifest = Positivliste (außer `manifest.json`); keine Attrappe; kein Skript | Zähler abweichender Dateien: 0 |
| AT-9 | installiertes Paket | `wb lizenzen`; die Bibliotheken im Paket auflisten | jede Bibliothek steht in der Liste, kein Feld leer (A75) | Zähler ohne Eintrag und mit leerem Feld: 0 |
| AT-10 | VM mit zwei weiteren Konten und ohne Stelle; frisches Konto | Installation, danach `wb pruefen` (A108) | rc 20, letzte Zeile der Satz mit dem Befehl; die App startet und antwortet | Rückgabewert, letzte Zeile, Ping |
| AT-11 | dieselbe VM mit einem Konto | wie AT-10 | rc 0 | Rückgabewert |
| AT-12 | installiertes Paket, ein echter Fehler (Rollendatei oder Dienst fehlt) | `wb pruefen` | rc 1, nicht 20 | Rückgabewert, Zeilen |
| AT-13 | Version 1 installiert, Paket der Version 2 | Version 2 einspielen, danach Rückweg auf 1 (A76) | `werkbank-kern --version` zeigt zuerst 2, dann 1 (Entscheid des Orchestrators, 03.12.2026; alt: „`wb --version` zeigt zuerst 2, dann 1“); Nutzerdaten bleiben. Unter Windows steht `werkbank-kern` für `bin\wb-dienst.exe`; die Fassung des Crates `dienst` ist die Fassung des Pakets, `bau.py msi` prüft das (OPEN 50 (a) und 52 (a)). `wb-dienst --version` ist gebaut (OPEN 50); alt: „Heute nicht ausführbar: `wb-dienst --version` ist noch nicht gebaut (OPEN 50).“ Älter, alt: „Heute nicht ausführbar: OPEN 50 und OPEN 52 (Fassung des Pakets statt des Crates)“ | Versionsausgabe, Prüfsumme der Nutzerdaten |
| AT-14 | frisch installiertes Paket (Nachtrag 01.12.2026) | `reg query "HKLM\SOFTWARE\Microsoft\Windows\Windows Error Reporting\LocalDumps" /s`; danach jedes Programm der Liste `LocalDumps` einmal starten; dann die MSI entfernen und die Abfrage wiederholen | nach der Installation genau die Schlüssel der Liste, je `DumpCount` `REG_DWORD` 0; kein Start endet mit Exit 5; nach dem Entfernen ist keiner der Schlüssel da | Schlüssel und Werte, Rückgabewerte der Starts |
| AT-15 | frische VM ohne Visual-C++-Redistributable (Nachtrag 01.12.2026; Option B) | (a) die Programme der Positivliste ohne MSI in einen Ordner kopieren und je mit `--version` oder dem kleinsten Aufruf starten; (b) die MSI installieren (mit dem Merge Module) und dieselben Aufrufe aus `%ProgramFiles%\agent-workbench\` | (a) jeder Start endet mit `0xc0000135` (fehlende DLL `VCRUNTIME140.dll`); (b) kein Start scheitert an einer fehlenden DLL, `%SystemRoot%\System32\vcruntime140.dll` hat die Dateifassung 14.44.35211.0; `bau.py crt` über die entpackten Programme ist grün | Rückgabewerte je Fall, Dateifassung, Ausgabe von `bau.py crt`. alt: „kein Start scheitert an einer fehlenden DLL (`0xc0000135`)“ ohne Merge Module |
| AT-16 | frisch installiertes Paket (Vertrag `windows-einschluss`, Abschnitt „Admin-Helfer (`helfer`)“; Entscheid des Orchestrators, 04.12.2026) | `sc.exe qc wb-helfer`, `sc.exe query wb-helfer` | `SERVICE_START_NAME` `LocalSystem`, `START_TYPE` 2 (`AUTO_START`), `STATE` 4 (`RUNNING`), keine Abhängigkeit; `wb-halter` und `wb-plattform` laufen unter `NT SERVICE\<name>` | **nicht gemessen** |
| AT-17 | installiertes Paket, ein Projekt mit Ausnahme angelegt, je ein Lauf ohne und mit `PURGE=1` | `msiexec /x <msi>` bzw. `msiexec /x <msi> PURGE=1`; danach `sc.exe query wb-helfer`, `netsh wfp show state` (oder `FwpmProviderGetByKey0`, `FwpmSubLayerGetByKey0` und eine Aufzählung der Filter je Sublayer) | in beiden Läufen: kein Dienst `wb-helfer` (Fehler 1060); kein Provider `e3b7e26e-8845-4759-b12e-37818fcb6220`, kein Sublayer `bcfd7911-9d24-48a5-b60b-dbd6d098ef71` oder `e98eae53-ef17-4f11-8c2f-1fb33f0d0ed1`; kein Filter in diesen Sublayern; im Protokoll von `msiexec` liegt `StopServices` vor `WbEntfernen` bzw. `WbEntfernenAlles` | **nicht gemessen** |
| AT-18 | Version 1 installiert, `wb-helfer` läuft, Paket der Version 2 | Version 2 einspielen; danach `sc.exe qc wb-helfer` und `sc.exe query wb-helfer` | der Dienst besteht weiter, Konto `LocalSystem`, Start 2, `STATE` 4 (`RUNNING`); `WbEntfernen` und `WbEntfernenAlles` laufen nicht | **nicht gemessen** |
| AT-19 | frische VM ohne Firmen-CA, die MSI des Lieferstands installiert (Nachtrag 05.12.2026; Entscheid des Orchestrators, 05.12.2026, Auflage 3) | vor jeder Windows-Auslieferung: `bin\modellweg.exe` aus `%ProgramFiles%\agent-workbench\` mit Betriebsart 2 starten, Zielliste mit `"ca_zulassung": "offen"` (Ablauf unten) | Exit 78, erste Zeile auf stderr beginnt mit `mw.ca_nicht_zugelassen`; keine Bereitzeile, keine Verbindung nach außen | Rückgabewert, erste Zeile, sha256 der Datei gegen `manifest.json` |

**Ablauf und Urteile von AT-19 (Lauf der gnu-Datei).** Herkunft: Entscheid des Orchestrators, 05.12.2026, Auflage 3. Der Lauf zeigt, dass das
gelieferte `modellweg.exe` der gnu-Bau mit Betriebsart 2 ist: Es lädt aus der MSI, nimmt `--betriebsart kopf-einsetzen` an und hält an der
Grenze, die ohne Zulassung der Firmen-CA fail closed ist (Vertrag `modellweg`, Teil C, „Zulassung der CA durch die Organisation“; 17a.10,
Schritt 2). Er braucht keinen Halter, keinen Dienstteil, kein Netz und kein Token.

1. Die sha256 von `%ProgramFiles%\agent-workbench\bin\modellweg.exe` gleicht dem Eintrag `bin/modellweg.exe` in `manifest.json` der MSI.
2. In einem eigenen Testordner der VM eine Zielliste mit der Form aus Teil C des Vertrags `modellweg` und `"ca_zulassung": "offen"`, dazu
   ein Paar aus Schlüssel und Zertifikat einer Wegwerf-CA nach Abschnitt 13.5 und einen leeren Protokollordner anlegen.
3. Als normale Person, mit `WB_MODELLWEG_SCHEIN` in der Form aus 17a.3 („Schein je Anfrage“), aufrufen:
   `modellweg.exe --betriebsart kopf-einsetzen --sitzung <sitzung> --route <route> --protokoll <ordner> --zielliste <datei>
   --ca-schluessel <datei> --ca-zertifikat <datei>` (17a.10, „Aufruf“); Rückgabewert und stderr festhalten.

| Urteil | Beobachtung |
|---|---|
| grün | Exit 78, erste Zeile auf stderr beginnt mit `mw.ca_nicht_zugelassen`, sha256 gleich dem Manifest |
| rot: nicht gebaut | Exit 64 mit `mw.betriebsart_unbekannt`: Die Datei hat keine Betriebsart 2, etwa ein msvc-Bau |
| rot: lädt nicht | der Prozess endet mit einem Ladefehler, etwa `0xC0000135` (DLL fehlt) oder `0xC000007B`, oder es erscheint ein Fenster des Laders |
| rot: über die Grenze | Exit 0, eine Bereitzeile, eine Verbindung nach außen oder ein Code eines späteren Schritts (etwa 75 `mw.dienstteil_fehlt`) |
| rot: fremde Datei | die sha256 weicht vom Manifest ab |
| nicht prüfbar (zählt rot) | ein anderer Code vor Schritt 2, etwa 64 `mw.aufruf` oder 78 `mw.umgebung_unsicher`, oder 78 `mw.ca_ungueltig`: der Aufbau des Laufs ist falsch, nicht die Datei; Lauf berichtigen und wiederholen |

Der Lauf ersetzt `bau.py crt` nicht. **Nicht gemessen** (Stand 05.12.2026); den Satz für die VM baut der Orchestrator.


## Abstimmung mit den anderen Bausteinen

Das Projekt stimmt das mit den Bausteinen ab. Was dieser Vertrag von wem liest, liefert oder annimmt:

| Baustein | Liefert an diesen Vertrag | Liest von diesem Vertrag | Annahme |
|---|---|---|---|
| Plattformschicht und Halter | Programme `wb-halter` und `wb-plattform`, deren Dienstnamen und Konten; eine Einzelprüfung je Dienst und je Filter (`halter`, `wfp`); `wb-plattform --einrichten` und `--entfernen` für die Custom Actions | Pflichtdateien, Orte, Frist von 10 s, den Zustandsvorrat von `halter` und `wfp` | **1.** Die Namen `wb`, `wb-halter`, `wb-plattform`, die Dienstkonten und die Befehle `--einrichten` und `--entfernen`; die Probe der Prüfungen ist lesend und braucht höchstens das Recht, das ein Administrator hat. |
| Einstellungen und Start (Verträge 1 und 2) | `einstellungen::lesen` mit den `einst.*`-Codes; Ort der Einstellungsdatei | Prüfung `einstellungen`; Ort in `%ProgramData%\agent-workbench\admin\` | **2.** Der Ort der Einstellungsdatei der Ebene `firma` ist `%ProgramData%\agent-workbench\admin\firmenvorgabe.json`, eine Datei mit der Firmenvorgabe (Teil B, Zeile `admin\`; Entscheid des Orchestrators, 03.12.2026). Der Name ist derselbe wie unter Linux, weil er dieselbe Rolle meint; `einstellungen.json` ist unter Linux die Arbeitskopie des Nutzers. alt: „`%ProgramData%\agent-workbench\admin\einstellungen.json` (Vertrag 2, OPEN 3, noch offen; Name nach Entscheid des Orchestrators, 01.12.2026, Teil A2 Punkt 3; alt: `%ProgramData%\Werkbank\admin\einstellungen.json`)“. |
| Entscheidungsstelle | `stelle`-Zustand `ok` oder `fehlt`, Zahl der menschlichen Konten, den Befehl zum Einrichten | die Eingaben `konten` und `stelle`, den Exitcode 20 | **3.** Der Befehl heißt `wb stelle einrichten`; die Stelle liefert beide Eingaben der Prüfung. |
| Vault | Ort und Sollrechte des Vault-Ordners in der Konfiguration des Produkts | Prüfung `vault` | **4.** Die Sollrechte lassen sich als eine Ja-Nein-Prüfung ausdrücken (Schreibrecht nur für die Sollkonten). |
| Einschluss | Name des Merkmals der Attrappe und Name ihrer Datei; Crate des Windows-Einschlusses | Positivliste, Ausschluss, Manifest-Merkmale | **5.** Das Merkmal heißt `attrappe`, die Datei `bin/wb-attrappe.exe`. |
| Formate und Protokoll | Protokollprüfung (Kettenprüfung) für die Wiederherstellung | Schnittstelle von Teil 3 | **6.** Die Kettenprüfung ist als Bibliothek aufrufbar, ohne dass der Dienst läuft. |
| Konsole | — | Prüfbefehl zeigt in Fassung 1 keine Werte (A134 verlangt, dass Konsole und Prüfbefehl denselben Wert zeigen) | **7.** Die Werte folgen in einer späteren Fassung als Option `--werte`. |
| Läufer des Probelaufs | Befehl `werkbank-probelauf`, `drehbuch.py`, `konfig.json`, Vorlage der Einstellungen, Exitcodes 0 bis 3, Ergebnisdatei (Form dort) | Paketort, Eigentümer und Modus der Dateien, Ort der Ergebnisdatei (frei durch `--ergebnis`) | **9.** Die Vorlage der Einstellungen ist die Vorführdatei von Vertrag 2, im Arbeitsbaum `spec/einstellungen/vorfuehrung.json` (Nachtrag 20.11.2026; eine Datei `the previous implementation` gibt es nicht); der Läufer liest die Arbeitskopie unter `/var/lib/werkbank/<nutzer>/`. Nachtrag Erststart: Die Arbeitskopie kopiert `postinst` aus dem Erststart-Profil `erststart.json`, nicht aus dieser Vorlage; die Vorlage bleibt im Paket. Python 3 liegt in Ubuntu 26.04. |
| AppArmor (entschieden 20.11. V1, siehe OPEN 25) | Profiltext, Einrichtungsschritt, Probelauf, feste Codes (Entwurf auf 24.04.5) | Pfad, Name und Form des Profils im Paket (Form A oder B, Dateinamen `usr.lib.werkbank.*`) | **10. Gemessen.** Beide Formen sind auf 26.04.1 gemessen; es gilt Form A in der Fassung V1 (Dateiname und Text stehen im Abschnitt „Das AppArmor-Profil“). Form B bleibt als Fall. |
| Modellweg (Gateway) | `werkbank-modellweg`, vom Läufer je Sitzung gestartet (keine Benutzereinheit), Art der Schlüssel-Übergabe | Ort und Modus der Schlüsseldatei, Eigentümer, Regel „nie in Ausgabe, Protokoll oder Befehlszeile“ | **11.** Der Weiterreicher liest die Datei des Nutzers und die Adresse aus der Arbeitskopie der Einstellungen; ein Adressfeld gibt es in Vertrag 2 noch nicht. |
| Anmeldung der Copilot CLI (Betreiber) | — | `~/.copilot` ist die einzige Ausnahme im Heim beim Entfernen | **12.** Die Copilot CLI legt ihre Anmeldung nur dort ab. |
| Halter unter Linux (`rust/spec/halter/`, Nachtrag Halter) | Programm `werkbank-halter`, Ort und Regeln der Ablage, Form einer Datei der Ablage, Start-Exitcodes 5, 64, 74, 78 | Einheit `wb-halter.service`, Ort, Eigentümer und Modus von `halter.json`, `remove` und `purge` der Ablage | **15.** Der Halter legt fehlende Ebenen der Ablage selbst an und liest `halter.json` nur von `/etc/werkbank`. |
| Kern und Brücke | `werkbank-kern`, Brücke auf `127.0.0.1` mit Token | Benutzereinheit, Ort, Start durch den Läufer | **13.** Der Kern-Dienst läuft als Benutzereinheit, nicht als Systemdienst (Anmeldung der Copilot CLI im Heim). |
| macOS (Einschluss; Plattformschicht: Halter) | Einschluss laut macOS-Einschluss-Vertrag; Halter, Schlüsselbund-Eintrag | Prüfungen `launchd`, `schluesselbund`, `einschluss` | **14.** Der Dienst heißt `werkbank.halter`; der Eintrag im Schlüsselbund ist ohne Inhalt prüfbar. |
| Unterlagen (A136, A137) | — | die Tabellen der Zeilen und die Geheimnistabelle des Installers | **8.** Die Einrichtungsanleitung führt auf einen Prüfbefehl mit rc 0 oder 20. |

## Prüfbarkeit der Fälle

`pruefen.py` prüft heute (766 Fälle; alt: 761): Jede Datei in `faelle/` hat ein Gegenstück in `erwartet/`; der Code oder die Zeilen stimmen mit dem Referenzprüfer überein; das Schema nimmt jeden gültigen Manifest-Fall an, lehnt jeden Fall der Stufen 3 bis 13 ab (außer den Fällen, die das Schema nicht trennen kann) und nimmt jeden Fall der Stufen 14 bis 17 an; jeder Code der Tabellen dieser Datei steht in mindestens einem Fall (außer `pruef.intern`), und jeder Code eines Falls steht in den Tabellen.

Erst mit dem Bau prüfbar: die Rust-Umsetzung gegen dieselben Fälle (Crate `paket` mit Manifest, Listen, Stückliste, Steuerdatei, Entfernen und Einrichten; die Prüfbefehle); das Zusammenspiel mit echten Diensten; alle Außentests oben; die Messung von Frist und Dauer.

```sh
python3 -I rust/spec/paket/bau-faelle.py             # Fälle neu erzeugen
<python mit jsonschema> -I rust/spec/paket/pruefen.py   # Exit 0 bei 0 Fehlern; ohne jsonschema Exit 2 (bewusst ohne Schema: --ohne-schema)
```

## Entschieden

- **Reihenfolge:** deb (M1), danach MSI, danach pkg. Alle drei teilen Manifest, Lieferumfang, Stückliste und Prüfbefehl.
- **Das AppArmor-Profil gilt nur für den festen Einschluss, nie für `/usr/bin/bwrap`** (Form A bevorzugt, Form B als Rückfall; die Wahl trifft die Messung auf 26.04.1). Ein Profil mit Anhang am System-`bwrap` ist ein Gate-Fehler (`paket.profil_system_bwrap`) und auf dem Rechner ein roter Befund.
- Das deb heißt `werkbank` (Arbeitsname), Architektur `amd64`, ohne Revisionsteil. Programme unter `/usr/lib/werkbank/`, feste Daten unter `/usr/share/werkbank/probelauf/`, alles je Nutzer Veränderliche unter `/var/lib/werkbank/<nutzer>/` mit Modus 0700 und dem Nutzer als Eigentümer (Projektentscheid).
- Die Dienste des deb sind Benutzereinheiten; das Paket legt kein Konto und keine Gruppe an.
- Die Signatur des Probelaufs ist eine Prüfsumme (sha256) über einen zweiten Weg; `gpg`-Signatur und apt-Spiegel kommen mit Fassung 2.
- Entfernt wird mit `apt purge`; die drei Ausnahmen sind die Ergebnisdatei, `~/.copilot` und die Systemprotokolle. Ein Fall belegt das.
- Der Schlüssel des Gateways steht nie in argv, Umgebung, Ausgabe, Protokoll, Ergebnisdatei oder Journal; die Datei hat Modus 0600 und gehört dem Nutzer; ein Fall je Stelle belegt das.
- Kein festes CA-Bündel: `ca-certificates` als Abhängigkeit, `webpki-roots` und `webpki-root-certs` in der Stückliste verboten.
- Das Windows-Paket ist eine MSI, gebaut mit WiX **5.0.2** (neueste Fassung ohne Wartungsgebühr; Quellen und Bedingung im Abschnitt „Entscheidung zu WiX“); MSIX entfällt aus den vier Gründen oben.
- `apt remove` lässt die Schlüsseldatei liegen und sagt es mit dem festen Satz `pruef.schluessel_rest`; `apt purge` löscht sie (Schlüssel ist Nutzerdaten).
- (Nachtrag Halter, 23.11.) Das deb liefert den Halter als Benutzereinheit `wb-halter.service` ohne eigenes Konto; `postinst` schreibt `/etc/werkbank/halter.json` (`root:root`, 0644). Die Anmeldung der Copilot CLI liegt als `anmeldung.copilot` in der Ablage des Halters im Heim; `remove` lässt sie liegen und sagt es, `purge` löscht sie als die Person.
- (Schritt II, Entscheid des Betreibers, 23.11.2026) Entscheidung 4 ist für den Systemnutzer `wb-halter` und drei Rollengruppen aufgehoben; `preinst` legt sie mit `adduser --system` an. `purge` löscht Konto und Gruppen nach Weg a: erst wenn `find -uid` und `-gid` nichts mehr finden und kein Prozess des Kontos läuft (Teil A2). Die Brücke (O1 oder O5) ist offen.
- Das macOS-pkg bleibt unsigniert und wird nicht notarisiert; die Anleitung nennt den Warndialog.
- Bei Gleichstand der Messung zum AppArmor-Profil gilt Form A.
- Ein Befehl `rust/paket.sh <deb|windows|macos>` baut; der Befehl der IT zum Installieren ist unter Windows `msiexec /i … /qn`, unter Ubuntu `sudo apt install ./werkbank_<version>_amd64.deb`, unter macOS `sudo installer -pkg … -target /`.
- Der Code 20 des A108 gehört dem Prüfbefehl, nicht `msiexec`.
- Der Prüfbefehl ist rot bei `nicht_pruefbar` (fail closed) und lässt bei jedem Befund die Zeile der Stelle weg.
- Das Manifest enthält keinen Zeitstempel. Ein reproduzierbarer Bau (gleiche Quellen, gleiche Prüfsummen) ist nicht zugesagt.
- Die Pfade im Manifest sind klein geschrieben (unter macOS auch groß); verglichen wird ohne Rücksicht auf die Schreibung.
- (Entscheid des Orchestrators, 01.12.2026; gilt nach dem Entscheid des Betreibers, 03.12.2026; alt: „vorläufig bis zur ersten
  Auslieferung“) Bun 1.4.4 wird als unveränderte, getrennte Datei
  `lib/bun/bun.exe` für pi ausgeliefert, unter fünf Bedingungen (OPEN 34); bis die Bedingungen 1 bis 3 erfüllt sind, liefert der
  Bau die `fremd:`-Zeilen nicht aus.
- (Entscheid des Betreibers, 03.12.2026, auf Grundlage der Einschätzung des Orchestrators vom 03.12.2026; kein Rechtsgutachten) Die neun
  Fragen der Rechtlichen Prüfung (Bun 1 bis 5, Microsoft 1 bis 4) sind beantwortet (OPEN 34). Vor der ersten Auslieferung an Dritte trägt
  das Paket die Lizenztexte der zwölf Crates ohne Lizenzdatei und die Datei der Drittkomponenten mit dem Eintrag der Microsoft Visual C++
  Runtime; das Tor `paket` ist rot, wenn eines fehlt.
- (Entscheid des Orchestrators, 01.12.2026, wie der Bun-Entscheid; gilt nach dem Entscheid des Betreibers, 03.12.2026; alt: „vorläufig bis
  zur ersten Auslieferung, wie der Bun-Entscheid“) MPL-2.0 ist Klasse `schwach`
  mit denselben Bedingungen wie LGPL-2.x: nur unverändert und getrennt geliefert, Lizenztext im Paket, Quellarchive neben der MSI
  (`certdata.txt` am Stand von Bun 1.4.4 und die Crates `cssparser`, `cssparser-macros`, `dtoa-short`, `selectors` am Lock-Stand); Grund:
  Datei-Copyleft, Werkbank ändert keine Datei. ICU, MIT-0, Unlicense, CC0-1.0, IJG, `LicenseRef-ipadic`, `LicenseRef-public-domain` und
  BlueOak-1.0.0 sind `frei`. pi kommt aus dem npm-Archiv 1.7.0 (sha256 gepinnt, Einstieg `dist/bundle/cli.js`); die Quellenform
  `fremd-ordner:` pinnt jede Datei des Bündels mit sha256, die Ausnahme der Ausschlussliste gilt nur für genau diesen Ordner, nie für `*.js`
  allgemein; vor der Auslieferung kommt das Verzeichnis der gebündelten Teile wie bei Bun. Der Prüfer `bau.py fremd` hängt in
  `./gates.sh paket` und im Befehl `stufen` (fail closed); bis dahin liefert nichts aus.
- (Entscheide des Orchestrators, 01.12.2026, Paketschritt des Halters, Teil A) Die Schlüssel unter `LocalDumps` heißen genau wie die
  gelieferten Dateien; die MSI benennt nichts um. Nutzerdaten liegen unter `%LOCALAPPDATA%\agent-workbench\`. Der Halter liegt unter
  `lib/wb-halter.exe`. Das Windows-Paket hat eine eigene Ausschlussliste. Eine Kollision der Schreibung im Bündel von pi ist rot. Die
  Programme baut der Linux-Bauhost für `x86_64-pc-windows-msvc` mit `cargo-xwin` und dynamischer C-Laufzeit; die MSI bringt das Merge
  Module `Microsoft_VC143_CRT_x64.msm` unverändert mit (Entscheid des Orchestrators, 01.12.2026, Option B; alt: „und statischer
  C-Laufzeit“). Jeder Paketbau trägt die Fassungen mit sha256 in die Bauwerkzeugliste ein.
- (Entscheide des Orchestrators, 01.12.2026, Paketschritt des Halters, Teil A2) `wb-plattform.exe` bekommt `DumpCount` 0 ohne
  Startprüfung; `wb-dienst.exe` und `wb-bruecke.exe` stehen mit Startprüfung in der Liste `LocalDumps`. Unter Windows gilt ein Name,
  `agent-workbench`, für Produktordner, Daten der Maschine und Daten im Profil. Die Lizenzen der Werkzeuge des Kreuzbaus sind von den
  Veröffentlichungen geladen; die Bedingungen von C-Laufzeit und SDK gehören in die Lizenztexte des Pakets.

## OPEN

1. **Namen mit den Bausteinen abstimmen:** `wb pruefen`, `wb lizenzen`, `wb stelle einrichten`, die Programmnamen und die Dienstnamen. Ändert ein Baustein einen Namen, ändern sich Pflichtdateien, Sätze und Fälle.
2. **Signatur.** Für Schritt I gilt die Prüfsumme (sha256) über einen zweiten Weg (Teil A; A71), unter Ubuntu und macOS. Die Signatur des deb kommt vor Schritt II. Der Signaturschlüssel und das Zertifikat für das deb ab Fassung 2 (`gpg`-Signatur über `SHA256SUMS`, eingebettete `debsigs`-Signatur oder ein signierter apt-Spiegel) und für die MSI (Authenticode) werden **vor Schritt II** geklärt (Projektentscheid). Windows Installer lehnt ein manipuliertes Paket nicht von sich aus ab, solange keine Richtlinie die Signatur verlangt (hergeleitet; AT-2 misst es). Fällt die Messung so aus, prüft die IT die Signatur vor der Installation (`Get-AuthenticodeSignature` oder der Weg der Softwareverteilung).
3. **WiX-Lizenz: entschieden (WiX 5.0.2, Abschnitt „Entscheidung zu WiX“).** Offen bleibt nur die Bestätigung des Betreibers, dass `deny.toml` für Bauwerkzeuge nicht gilt, solange keine Datei aus WiX in der MSI liegt; sonst gilt die Alternative dort.
4. **Bauhost.** Das deb baut ein Ubuntu 26.04 auf x86_64 (Container oder VM), das pkg ein Mac. **Teilweise entschieden (Entscheid des Orchestrators, 01.12.2026):** Die Programme des Windows-Pakets baut der Linux-Bauhost als Kreuzbau für msvc mit `cargo-xwin` (Abschnitt „Kreuzbau für msvc und C-Laufzeit“). Offen bleibt der Ort der Schritte 7 und 8 (MSI mit WiX, Signatur mit `signtool`): ein Windows-Runner, die VM oder ein anderer Windows-Rechner; ebenso, ob `paket.sh` dort unter Git Bash oder als PowerShell-Skript läuft. alt: „Das deb baut ein Ubuntu 26.04 auf x86_64 (Container oder VM), das pkg ein Mac, die MSI ein Windows-Rechner. Die MSVC-Bauweise und `signtool` brauchen Windows.“
5. **Vault-Ort und Sollrechte** (Annahme 4) und der Ort der Einstellungsdatei (Annahme 2).
6. **Version.** Die Obergrenzen 255.255.65535 stammen vom Windows Installer. Wie die Version aus Git-Ständen entsteht, ist offen.
7. **Installationsprotokoll.** Der Aufruf von `wb pruefen` am Ende der MSI ändert den Rückgabewert von `msiexec` nicht. Ob die IT ein eigenes kleines Startprogramm will, das beides verbindet, hängt von ihrer Softwareverteilung ab.
8. **Deinstallation und `%ProgramData%\agent-workbench\`** (alt: `%ProgramData%\Werkbank\`; Name nach Teil A2 Punkt 3). Ob Einstellungen, Protokoll und die Datei des Halters bleiben oder gehen, ist offen. Geheimnisse dürfen nicht unbemerkt bleiben, Nutzerdaten nicht ohne Wunsch verschwinden (A76).
9. **Update und Rückweg (A76).** Der Rückweg ist als Update mit höherer Fassung entworfen (Abschnitt „Gemeinsam: Rückweg beim Update“,
   Entscheid des Orchestrators, 16.12.2026); offen ist OPEN 61. alt: „Die MSI nutzt ein Hauptupgrade; der Rückweg auf die vorige Version
   ist nicht entworfen. Das ist Teil des Betriebs (Betrieb), nicht dieses Vertrags.“
10. **Linux-Server.** Das deb dieses Vertrags ist für einen Ubuntu-Laptop mit einer Person (M1). Ein Linux-Server (A70, A71) mit Systemdiensten unter eigenen Konten ist eine spätere Fassung; die Prüfungen `halter` und `wfp` gelten dort anders.
11. **Rechte des Prüfbefehls.** Die Einzelprüfungen brauchen unter Windows teils Administratorrechte (Filter-Engine, ACL des Vaults). Läuft der Befehl ohne sie, meldet er `nicht_pruefbar` und rc 1. Ob ein Lauf als normaler Nutzer erwünscht ist, ist offen.
12. **Werte statt Zustände** (A134): Konsole und Prüfbefehl sollen denselben Wert zeigen. Fassung 1 gibt nur Zustände aus.
13. **Umfang der Sicherung.** Geschlossen (Entscheid des Orchestrators, 17.12.2026): Das Geheimnisfach des Halters kommt verschlüsselt in die Sicherung; siehe `rust/spec/sicherung/README.md`, Abschnitt 2, Entscheid 2. alt: „Ob das Geheimnisfach des Halters in die Sicherung gehört (verschlüsselt) oder nach der Wiederherstellung neu angelegt wird (A07), entscheidet eine spätere Fassung mit dem Baustein Halter.“
14. **Eingabe `konten`.** Was ein „menschliches Konto“ ist (Profil vorhanden, nicht gesperrt, keine Dienstkonten), legt der Baustein Stelle fest.
15. **Ubuntu 26.04.1 ist in Wegwerf-VMs gemessen, nicht auf einem Betriebsrechner.** Kernel, AppArmor-Fassung, Sperre der Namensräume, bwrap- und Python-Fassung, das Profil V1, der Probelauf, die Installation, der Bau und der Lauf mit `pi` sind dort gemessen (siehe „Was gemessen ist und was nicht“); aus dieser Liste ist nichts mehr hergeleitet. Offen bleibt der echte Betriebsrechner: Kernel, Richtlinien einer Organisation und Secure Boot können abweichen, und die Außentests AL-1 bis AL-10 laufen dort noch nicht.
16. **Abhängigkeiten ohne Netz.** `python3`, `bubblewrap`, `apparmor`, `ca-certificates`, `systemd` und `libssl3t64` müssen auf dem Laptop schon installiert sein, sonst braucht `apt` ein Netz. Ob `bubblewrap` zur Standardinstallation gehört, ist nicht belegt; der Betreiber prüft vorher `dpkg -s` (Anleitung, Schritt 2). Alternative: die fehlenden `.deb`-Dateien aus dem Ubuntu-Archiv mitliefern.
17. **Kern-Dienst als Benutzereinheit.** Ob der Läufer die Einheiten startet oder ob sie beim Anmelden anlaufen, und wie der Prüfbefehl sie für den Nutzer liest (`systemctl --user --machine=<nutzer>@` als root; hergeleitet), legt der Baustein Kern fest (Annahme 13).
18. **Weitere Nutzer.** Das Paket legt den Nutzerordner nur für den Nutzer an, der `sudo` aufruft. Ein zweiter Nutzer des Laptops braucht einen eigenen Schritt, der hier nicht beschrieben ist.
19. **`remove` gegen `purge`: entschieden (Projektentscheid).** `remove` lässt die Schlüsseldatei liegen und sagt es (`pruef.schluessel_rest`); `purge` löscht sie. Offen bleibt nur, ob `prerm` den Hinweis auch an `apt` zurückgibt, wenn `apt` ohne Terminal läuft (der Satz geht dann nur ins Journal).
20. **Aufruf ohne `sudo`-Nutzer** (etwa `pkexec`, `apt` als root ohne `SUDO_USER`): kein Nutzerordner; der Prüfbefehl meldet `pruef.nutzerordner_fehlt`.
21. **macOS: entschieden (Projektentscheid):** keine Notarisierung, kein Developer-Konto, das pkg bleibt unsigniert; die Anleitung nennt den Warndialog. Offen bleibt der genaue Wortlaut der Warnung je macOS-Fassung (AM-6 hält ihn fest).
22. **Umfang des macOS-Pakets.** Welche Teile des Teils A (Suche, Tor, Kette, Läufer) das erste macOS-Paket mitbringt, legt das Projekt fest.
23. **Entfernen unter macOS.** Ob `werkbank-entfernen` den Schlüsselbund-Eintrag löscht und wie die Listen vorher und nachher entstehen, ist offen.
24. **Ausschlussliste je Plattform.** Die Listen von Windows, Ubuntu und macOS sind getrennte Dateien; die Anfangsliste je Plattform schreibt der Bau.
25. **Profilform A oder B (entschieden 20.11.: A in der Fassung V1, Starter `werkbank-einschluss`, kein Profil am Pfad von `werkbank-lauf`, nie `unconfined`; der Text unten zur Wahl ist Herkunft).** Welche Form gilt, Dateiname und Text stehen im Abschnitt „Das AppArmor-Profil“ (gemessen auf 26.04.1). Ob der `dpkg`-Trigger für die Kopie (Form B) reicht, und ob der Übergang `Px` aus einem Profil mit `flags=(unconfined)` auf 26.04.1 greift, ist ungemessen. **Bei Gleichstand der Messung gilt Form A** (Projektentscheid: kein zweites `bwrap`-Binärprogramm im System).
26. **Quelle von `konfig.json` (Nachtrag 20.11.2026, entschieden nach dem Trockenlauf).** Ziel `usr/share/werkbank/probelauf/konfig.json`, Quelle `datei:spec/vorfuehrung/laeufer/konfig.probelauf.json`; nicht umbenannt, `konfig.attrappe.json` nie im Paket (Abschnitt „Der Läufer im Paket“). Der Vertrag erzwingt die Quelle mit keinem eigenen Code; sie steht in der Positivliste, die der Bau schreibt (nächster Paketschritt).
27. **Fassungen der Bauwerkzeuge (Nachtrag 20.11.2026).** Die Fassungen und Prüfsummen von `dpkg-dev` und `build-essential` sind die des Archivs `resolute` am 20.11.2026; ein Bauhost mit einem späteren Stand trägt seine eigenen ein. `deny.toml` regelt nur Bibliotheken im Paket; ob GPL-Bauwerkzeuge und MS-RL zusätzlich eine Bestätigung brauchen, steht in OPEN 3.
28. **Nachtrag Halter: Nachzug außerhalb dieses Vertrags.** (a) `lauf.json`, Eintrag `schluessel.copilot`, und der Modellweg
    (Vertrag 8) zeigen noch auf `/var/lib/werkbank/<nutzer>/copilot.schluessel`; der Zug, der den Modellweg auf den Halterweg
    stellt, nimmt den Eintrag heraus (Vertrag 1 und Vertrag 8). (b) Der Läufer liest „angemeldet“ heute aus der alten
    Datei; er braucht den neuen Ort oder `schluessel.vorhanden` über den Halter. (c) Die Form von `halter.json` hat noch kein Schema
    (Halter-Vertrag OPEN 21 b); bis dahin gibt es keine Fälle zum Inhalt, nur zu Ort, Eigentümer, Modus und `purge`. **(c) aufgelöst**
    (Nachtrag Rolle aus der Gruppe): Form `$defs/konfig`, Inhalt über `referenz.halter_konfig` und `test_bau.py`. (d) Code:
    `rust/paket/ubuntu-26.04-x64/` (`postinst`, `prerm`, `postrm`, die Einheit `wb-halter.service`, die Positivliste),
    `rust/crates/werkbank-pruefen` (Prüfung `copilot`, Einheit des Halters) und ein Crate `halter` mit `[[bin]] werkbank-halter`
    folgen diesem Stand in eigenen Zügen; ohne das Crate endet ein Bau ohne `--geruest` mit `paket.quelle_fehlt`. (e) Die
    Verbotsliste des Einschlusses führt die Ablage noch nicht (Halter-Vertrag OPEN 21 a).
29. **Nachtrag Halter: Grenzen.** Ein Nutzer, der `XDG_STATE_HOME` setzt, findet die Ablage trotzdem unter `<heim>/.local/state`
    (Halter-Vertrag 2.3); das ist gewollt. `purge` räumt die Ablage nur für den Nutzer aus `lauf.json` oder `SUDO_USER`; die Ablage
    eines zweiten Nutzers (OPEN 18) bleibt. Ist das Heim beim `purge` nicht eingehängt (etwa ein verschlüsseltes Heim ohne
    Anmeldung), bleibt die Ablage liegen, und eine Zeile geht ins Journal; das ist nicht gemessen. Schritt II (Systemnutzer, Halter-Vertrag OPEN 18) ändert Ablage, Einheit, `remove` und
    `purge` und ist hier nicht eingebaut; seine Fassung steht in Teil A2.
30. **Schritt II (Teil A2), offen:**
    (a) Die Brücke: O1 oder O5, nach L-1 bis L-3 (Abschnitt „Die Brücke“ in Teil A2). (b) Die Außentests AL-15 bis AL-18. Die Messungen L-1 bis L-8
    sind seit dem 04.12.2026 gemessen (Abschnitt „Annahmen und die Messung dazu“). Dort nicht gemessen und offen:
    (1) andere Wechselarten von AppArmor, die ein einfaches Label liefern könnten (nicht vor dem Pilot; Entscheid des
    Orchestrators, 04.12.2026); (2) eine Person, die sich aus einer Anmeldesitzung statt aus ihrem Benutzer-Manager in eine
    cgroup verschiebt; (3) `PIDFD_GET_INFO` unter fremder uid auf einem Kernel 7.2; (4) die echten Einheiten
    `werkbank-kern.service` und `werkbank-bruecke.service` statt `systemd-run`-Einheiten; (5) der echte `werkbank-modellweg`,
    nicht gestartet; (6) Rollengruppen, die aus dem Paket entstanden sind (im Gast bestanden sie schon). alt: „(b) Die
    Messungen L-1 bis L-8 und die Außentests AL-15 bis AL-18.“ (c) Die Hauptgruppe `wb-halter` ist eine vierte Systemgruppe neben den drei Rollengruppen; der
    Entscheid nennt sie nicht ausdrücklich. Ohne sie gälte `--ingroup nogroup`, und die Ablage gehörte `wb-halter:nogroup`.
    (d) `Pre-Depends: adduser` in der Steuerdatei (gebaut im Zug zu OPEN 30 i, Entscheid des Orchestrators, 04.12.2026; gemessen mit `dpkg-deb -I`); Alternative: Gruppen erst in `postinst` und setgid über `dpkg-statoverride`
    statt über das Archiv (dann prüft Stufe 9 einen Baum ganz ohne setgid und die Liste in `postinst`). (e) Folgen im
    Prüfbefehl ohne Fälle: Einheit des Halters als System-Einheit, Prüfung `copilot` am Ort `/var/lib/wb-halter/geheim`
    (nur mit root lesbar, ohne root `nicht_pruefbar`, oder über `schluessel.vorhanden`), neue Prüfung „kein Konto in einer
    Rollengruppe“. (f) Teil A lässt ein setgid-Bit in Stufe 9 durch (2755 ist nicht schreibbar); erst Teil A2 prüft es.
    (g) **Behoben (24.11.2026):** `find / -xdev` übersah Reste auf anderen Dateisystemen; `purge` sucht jetzt je Einhängepunkt (Schritt 3 in „`purge` in Schritt II“), unbekannte oder nicht lesbare Punkte sind ein Rest. **Was die Suche trotzdem nicht findet (hergeleitet, nicht gemessen):** (1) Dateien in `tmpfs`, `ramfs` und anderen ausgenommenen Typen; sie sind nach dem nächsten Start weg, aber bis dahin kann eine neu vergebene uid sie sehen. (2) Dateien auf Netz-Dateisystemen (`nfs`, `cifs`) und in einer VM-Freigabe (`9p`). (3) Dateien, die ein späterer Einhängepunkt verdeckt (liegt ein Rest unter `/srv/beispiel/daten` auf der Wurzel und dort ist später etwas eingehängt, sieht `find` nur das Eingehängte). (4) Einhängepunkte in einem fremden Namensraum (Container, `PrivateMounts`), die `findmnt` im Namensraum von `purge` nicht zeigt. (5) Ein Punkt, der zwischen `findmnt` und `find` verschwindet (zählt als Rest; das Konto bleibt, auch wenn nichts zurückblieb). (6) Die Typlisten sind hergeleitet; ein Typ, den ein Rechner nutzt und der fehlt, hält das Konto fest (fail closed), bis die Liste ihn aufnimmt. Die Messung gehört in den Außentest AL-17. (h) Ein schon bestehendes Systemkonto `wb-halter` in
    richtiger Form übernimmt `preinst`, und `purge` löscht es danach; ein Fall dazu fehlt. (i) Code, Positivliste,
    `preinst`, `tmpfiles.d` und die Einheit folgen in eigenen Zügen; Halter 2.3 Fassung 2 folgt mit Zug 3.
    Pflichten dieses Zugs aus OPEN 30 k (Entscheid des Orchestrators, 04.12.2026): (1) Vor dem Zug werden die Bereiche von
    systemd (`DynamicUser`, Container) an der Quelle gelesen und mit Fundstelle in den Abschnitt „Die gid im Archiv“ geschrieben;
    bis dahin ist die Angabe zu systemd hergeleitet. (2) `postinst` prüft jede setgid-Datei der Liste auf die Gruppe der Liste und
    auf 2755. Eine Datei mit gid 65533 oder einer anderen Gruppe ist ein Fehler mit Code; dann entfernt `postinst` setgid (Modus
    0755). Es geht nie still weiter. (3) Die Messung des deb mit `dpkg-deb -c`, `dpkg-deb -I` und `dpkg -i`, mit und ohne Gruppe.
    **Stand nach dem Zug zu OPEN 30 i (Entscheid des Orchestrators, 04.12.2026):** `preinst` (Block `systemnutzer`, Abschnitt „Konto
    und Gruppen“), `Pre-Depends: adduser` und die Schaltung `SCHRITT=1`/`SCHRITT=2` im Bau sind gebaut, mit Fällen `systemnutzer-*`.
    Pflicht (1) ist erfüllt: Die Bereiche stehen mit Fundstelle in „Die gid im Archiv“; 65533 liegt außerhalb jedes Bereichs von
    systemd. Pflicht (2) ist gebaut: Schritt 1c von `postinst`, Code 22 (Vorschlag dieses Zugs), Form `rollenprogramm`, Fälle
    `rollenprogramm-*`. Pflicht (3) ist gemessen und grün (Abschnitt „Messung am deb“). Offen: (i-1) **Erledigt:** Code 22 ist
    bestätigt (Projektentscheid, 04.12.2026); alt: „Code 22 bestätigt der Orchestrator oder nennt einen anderen.“ (i-2) **Erledigt:** `rust/paket.sh`
    hat `--schritt 1|2` mit Vorgabe 2 (Projektentscheid, 04.12.2026, „Der Befehl zum Bauen“); alt: „`rust/paket.sh` reicht `--schritt 2` noch nicht
    weiter; die Datei lag außerhalb der Pfade dieses Zugs, die Änderung liegt als Vorschlag beim Orchestrator („Schritt I und Schritt
    II“).“ (i-3) Die Form `systemnutzer`
    führt weder das Passwortfeld der Gruppe noch `gshadow`; `preinst` prüft das Passwortfeld trotzdem (Stufe 1 des Blocks). (i-4) **Entschieden:**
    Der Eintrag `dpkg-statoverride` aus Schritt 1b bleibt in Schritt II (Projektentscheid, 04.12.2026; Satz unter Schritt 1b in Teil A); alt: „In
    Schritt II setzt Schritt 1b weiter einen Eintrag `dpkg-statoverride` für das Rollenprogramm; ob er in Schritt II entfällt, ist
    nicht entschieden.“ (i-5) `tmpfiles.d`, die System-Einheit des Halters, der Umzug der Ablage und `purge` in Schritt II sind nicht
    gebaut. (i-6) `shellcheck` meldet in `postinst` SC2010 und drei Hinweise an Stellen, die schon auf development stehen. alt: „(i)
    Code, Positivliste, `preinst`, `tmpfiles.d` und die Einheit folgen in eigenen Zügen; Halter 2.3 Fassung 2 folgt mit Zug 3.“ (der
    Satz davor bleibt gültig für alles außer `preinst`).
    (j) Die Startprüfung des Halters für Rollenordner (2710, Nachtrag 17.12.2026; alt: 2750) und Socket (0660, Gruppe `wb-<rolle>`): fester Fehlercode, Fälle
    für beides und der Neustartfall aus L-2 als Fall in der VM; mit Zug 3 im Halter-Vertrag (Entscheid des Orchestrators,
    04.12.2026). (k) **Gebaut und am deb gemessen (Zug zu OPEN 30 i, Entscheid des Orchestrators, 04.12.2026; alt: „Gebaut, nicht am deb installiert gemessen:“):** Schritt 7a (`bau.py deb-setgid`) schreibt nach `dpkg-deb` Modus 2755, `root`, Gruppennamen und
    gid jeder setgid-Datei in ihren tar-Kopf; Schritt 7b (`bau.py deb-tor`, Code `paket.deb_setgid`) prüft im fertigen deb Name, Modus
    2755, Gruppe und gid jeder setgid-Datei und `root/root` für jeden anderen Eintrag (Teil A2, „Die setgid-Liste“). Beleg: Klasse
    `DebSetgid` in `rust/paket/test_bau.py`; Messung mit dem deb eines Bauhosts am 04.12.2026 (dort). Die gid im Archiv ist 65533
    (Entscheid des Orchestrators, 04.12.2026). Weg 4 genügt dem Zweck des Entscheids „ohne `--root-owner-group`“: Im fertigen deb
    steht der Gruppenname, und keine setgid-Datei trägt `root/root` mit 2755; 7a sichert das, 7b prüft es (Entscheid des
    Orchestrators, 04.12.2026). Offen: (1) **Erledigt im Zug zu OPEN 30 i (Entscheid des Orchestrators, 04.12.2026):** `dpkg-deb -c`,
    `dpkg-deb -I`, `dpkg -i` mit und ohne Gruppe und ein Lauf von `paket.sh` mit setgid-Datei sind in einer Wegwerf-VM gemessen und
    grün (Teil A2, „Messung am deb“). alt: „(1) Die Messung mit `dpkg-deb -c`, `dpkg-deb -I` und `dpkg -i`, mit und ohne Gruppe, und
    ein Lauf von `paket.sh` mit setgid-Datei auf dem Bauhost gehören in den Zug zu OPEN 30 i.“ (2) `compression.zstd` unter Python 3.14
    auf Ubuntu 26.04 ist hergeleitet, nicht gemessen. Im Zug zu OPEN 30 i lief Schritt 7a auf dem Bauhost unter Python 3.14.4 mit
    Rückgabe 0; welches Glied `data.tar` dort hatte, ist nicht gelesen. (3) **Erledigt im Zug zu OPEN 30 i:** `shellcheck` 0.11.0
    meldet für `paket.sh` 0 Befunde (`-s bash`). alt: „(3) `shellcheck` für `paket.sh` lief nicht.“ (4) Die Bedingung ist erfüllt:
    `preinst` mit den Rollengruppen ist gebaut und am deb gemessen, und `paket.sh` baut ohne Option Schritt II (`--schritt 1|2`,
    Vorgabe 2; Projektentscheid, 04.12.2026). alt: „`paket.sh` reicht `--schritt 2` trotzdem noch nicht weiter, weil `rust/paket.sh` außerhalb der
    Pfade des Zugs lag (OPEN 30 i, Punkt i-2).“ alt: „(4) `paket.sh` reicht `--schritt 2` erst mit
    `preinst` für die Rollengruppen weiter (OPEN 30 i).“ alt: „Offen: (1) Die gid im Archiv ist 65533 (Entscheid offen beim
    Orchestrator). (2) `--root-owner-group` bleibt für den Baum; die Köpfe der setgid-Dateien schreibt der Bau danach selbst. Ob das
    dem Entscheid „ohne `--root-owner-group`“ genügt, entscheidet der Orchestrator. (3) `dpkg-deb -c`, `dpkg -i` und ein Lauf von
    `paket.sh` mit setgid-Datei auf dem Bauhost sind nicht gemessen.“ alt: „(k) Der Bau schreibt Gruppennamen und gid jeder setgid-Datei
    in den tar-Kopf, ohne `--root-owner-group`; ein Paketfall prüft im fertigen deb Name, Modus 2755 und Gruppe jeder setgid-Datei
    (Entscheid des Orchestrators, 04.12.2026).“ (l) Eine Rollenprüfung über ein AppArmor-Label vergleicht das Label genau und vollständig; ein gestapeltes
    Label ist ein eigener Fall (L-6).
31. **Nachtrag Rolle aus der Gruppe, offen.** (a) Kopfname `authorization` und Vorsatz `"Bearer "` der Copilot-Ziele in `halter.json`
    sind nicht gemessen; ein Lauf mit Konto muss sie bestätigen. (b) Die Namen der Ziele (Host des Netzziels) muss der Bau der Zielliste
    (Vertrag 8, `halter_ziel`) übernehmen; das Beispiel dort nennt andere Namen. (c) Gruppen aus NSS (LDAP, SSSD) sieht weder der Halter
    noch der Prüfbefehl (Halter-Vertrag OPEN 23). (d) Eine Datei außerhalb des Pakets mit der gid von `wb-bruecke` sucht `purge` in Schritt
    I nicht; nach `delgroup` könnte eine neue Gruppe diese gid erben (hergeleitet). (e) Der Modellweg muss als setgid-Programm im sicheren
    Modus laufen (Halter-Vertrag 2.3); die Liste der Stellen gehört Vertrag 8. Bis dahin gilt die Rolle `bruecke` für jeden Aufrufer des
    Modellwegs, der ihn mit eigener Umgebung und eigenen Argumenten startet.
32. **Nachtrag Erststart, offen.** (a) `usr/share/werkbank/probelauf/erststart.json` ist keine Pflichtdatei des Manifests; die Liste
    der Pflichtdateien liegt im Prüfbefehl (`werkbank-pruefen`, Folgezug Code). (b) Die Konfiguration des Läufers
    (`konfig.probelauf.json`) trägt kein Modell der Cloud-Route; der Läufer wählt es aus der Liste des Halters (Läufer-Vertrag,
    Abschnitt „Modellwahl, Modell-Hosts und Halter“). Seit dem Entscheid des Orchestrators, 29.11.2026, trägt die Arbeitskopie aus
    dem Profil an der Route `copilot` kein festes Modell. alt: „startet die Cloud-Sitzung mit `start.cloud.modell` `auto`; die
    Arbeitskopie aus dem Profil trägt an der Route `copilot` das Modell `gpt-6-luna`, und der Start endet dann mit
    `start.modell_route` (Vertrag 1). Der Läufer muss `gpt-6-luna` wählen (Folgezug Vorführung, hergeleitet, nicht gemessen).“ (c) Eine Arbeitskopie aus einem früheren Paket bleibt
    bei einem Update liegen (Schritt 2 überschreibt nie); sie trägt dann die Vorführ-Einstellungen. (d) Wann der Schalter
    `erststart_antwortform` wieder wegfällt, entscheidet die Leitung; `werkbank-pruefen` meldet ihn noch nicht als Befund
    (Halter-Vertrag OPEN 24).
33. **Ort der Gespräche, Nachtrag 27.11.2026, offen.** Gewählt ist **Form A**: `/var/lib/werkbank/<nutzer>/gespraeche`, nach dem Namen wie `zustand`, `einstellungen` und `protokoll`. Grund: Der Vertrag `start` legt die Gespräche in den Zustandsordner der Installation; der Elternordner gehört dem Nutzer (0700), so dass `lauf` als der Nutzer dort anlegen kann und `purge` sie mit dem Zustandsordner entfernt. `lauf.json` ist eine Datei je Installation für genau einen Nutzer, ein Name im Pfad ist darin wie bei `zustand` und `ziellisten` üblich. **Form B**: `/var/lib/werkbank/g/<uid>` nach der uid, wie `sitzungen` (`s/<uid>`) und `laufzeit`, mit `/var/lib/werkbank/g` als `root:root` 0755 und einem neuen Code für `g`. Sie hielte die Gespräche außerhalb des geschützten Zustandsordners und bräuchte keine Ausnahme im Einschluss, ließe aber `purge` ein eigenes Ziel räumen und trennte Gespräche vom Zustand des Nutzers. Wer die Form B will, ändert die Zeile `gespraeche` von `lauf.json`, `lauf.gespraeche` von `kern.json`, Code 30 und die Fälle `dienstkonfig-*` und `laufkonfig-*`. Ebenfalls offen: Ob `postinst` den Ordner anlegen soll (gewählt, Code 30) oder allein „Lauf starten“ (`lauf` legt ihn mit 0700 an, wenn er fehlt; eine fremde Form endet dann bei jedem Start mit 65 oder 70, nicht bei der Installation).

33. **Teil A3 (Schreibhelfer), offen.** (a) **Geschlossen (Entscheid des Orchestrators, 27.11.2026):** Der Ordner
    `/etc/werkbank/vorgabe/` gehört `werkbank-vorgabe` mit Modus `0755`, alle Eltern ab `/etc/werkbank` gehören root ohne `& 022`;
    kein Gruppenschreibrecht, kein `CAP_DAC_OVERRIDE` (Teil A3, Entscheidung 4). (b) **Geschlossen (Entscheid des Orchestrators,
    27.11.2026):** `postinst` trägt das installierende Konto als ersten Admin ein, nur wenn noch keine Firmenvorgabe da ist; ohne
    installierendes Konto entsteht keine Datei (Code 28; Teil A3, „Erster Admin“). Der Code steht in `postinst`; `test_bau.py` prüft
    V-6, V-7 und V-12 bis V-17. (c) Die
    Prüfung `dienste` von `werkbank-pruefen` kennt `werkbank-vorgabe.socket` noch nicht. (d) Die Positivliste trägt die vier neuen Pfade, das Manifest
    entsteht aus ihr. Die Pflichtdateien des Manifests (`referenz.PFLICHTDATEIEN`) nennen sie noch nicht; das änderte die Fälle
    `manifest-*`. Empfehlung: mit dem nächsten Zug der Fälle aufnehmen. (e) Ob das deb Teil A3 mit Schritt I oder erst mit Schritt II trägt, entscheidet der
    Bau. (f) Zwei Dateien gleichen Namensstamms, `/etc/werkbank/vorgabe.json` und `/etc/werkbank/vorgabe/`, liegen nebeneinander.
    Empfehlung: den Ordner des Helfers mit dem Bau in `/etc/werkbank/firmenvorgabe/` umbenennen, falls die Verwechslung stört; hier
    bleibt der Name, damit Fälle und Vertrag zueinander passen.
34. **Lizenz von Bun 1.4.4 (Nachtrag 01.12.2026), entschieden mit Bedingungen; Rechtliche Prüfung beantwortet (03.12.2026).** alt
    (Überschrift): „Lizenz von Bun 1.4.4 (Nachtrag 01.12.2026), entschieden mit Bedingungen, vorläufig.“ Entscheid des Orchestrators, 01.12.2026:
    Option (a) mit fünf Bedingungen. **Der Entscheid gilt** (Entscheid des Betreibers, 03.12.2026, auf Grundlage der Einschätzung des
    Orchestrators vom 03.12.2026). alt: „**Der Entscheid ist vorläufig bis zur ersten Auslieferung; der Betreiber bekommt ihn im Bericht und
    kann ihn umstoßen.**“ Lage: Bun bindet JavaScriptCore und WebCore (LGPL-2.0) und tinycc (LGPL-2.1) statisch; weitere Teile stehen unter
    BSD, ISC, Zlib, Unicode-3.0 und Apache-2.0 mit LLVM-Ausnahme (Verzeichnis im Abschnitt „Gelieferte Laufzeit Bun für pi (Windows)“).
    Nichts davon steht auf der Liste von `deny.toml`. Gründe des Entscheids: Bun bleibt unverändert und liegt als eigene Datei im Paket;
    die LGPL-Teile erlauben das mit Lizenztext und Quellen. (b) Bun ohne tinycc selbst bauen löst JavaScriptCore nicht; (c) auf Node
    warten und (d) pi unter Windows nicht ausliefern verschieben pi unter Windows ohne Termin, und dort ist copilot heute nur Gespräch
    und Planung. Die Bedingungen, alle vor der ersten Auslieferung: (1) eine eigene Liste für gelieferte Fremddateien, getrennt von
    `deny.toml`: freizügige Lizenzen plus LGPL-2.0, LGPL-2.1 und (seit dem Nachtrag unten) MPL-2.0 nur für eine unveränderte, getrennt gelieferte Laufzeit, nie GPL oder
    AGPL, unbekannt ist rot; (2) ein vollständiges Verzeichnis der Lizenzen in `bun.exe`, jede mit Quelle (Datei und Stand);
    (3) Pflichten im Paket: alle Lizenztexte unter `lizenzen\bun\`, die Quellen von Bun 1.4.4 und der genauen WebKit- und
    tinycc-Stände am selben Ort wie die MSI-Datei, ein Hinweis, dass `bun.exe` ersetzbar ist und wie; (4) der sha256-Pin von
    `bun.exe` bleibt, die Frage „Pin und Ersetzen nach LGPL-2.x“ kommt in die Liste für eine rechtliche Prüfung; (5) kein
    Rechtsgutachten liegt vor. **Stand der Bedingungen am 01.12.2026:** (1) umgesetzt (Liste `rust/paket/fremd-lizenzen.txt`, Prüfer
    `bau.py fremd` mit Tests, in `./gates.sh paket` und im Befehl `stufen`); (2) umgesetzt mit den Lücken unter (e); (3) vorbereitet: 39 Lizenztexte und der Hinweis stehen in der
    Positivliste, die acht Quellarchive (drei von Bun, fünf der MPL-Teile) sind gemessen und gepinnt, der Ort `quellen\` ist ein
    Vorschlag, das Ablegen der Dateien gehört zum Ablauf der Auslieferung; (4) und (5) hier und im Abschnitt „Bedingungen 4 und 5“. Bis (1) bis (3) erfüllt sind
    (Prüfer grün, Archive abgelegt), liefert der Bau die `fremd:`-Zeilen nicht aus. **Es liegt kein Rechtsgutachten vor** (Herkunft:
    Entscheid des Orchestrators, 01.12.2026). (e) **Entschieden am 01.12.2026 (Entscheid des Orchestrators; gilt nach dem
    Entscheid des Betreibers, 03.12.2026; alt: „vorläufig bis zur ersten Auslieferung“):** (i) MPL-2.0 (Mozilla-Wurzelzertifikate
    `certdata.txt` und vier Crates von lol-html) ist Klasse `schwach` mit den Bedingungen von LGPL-2.x; die Quellarchive stehen in
    `fremd-quellen.txt` (Bedingung 3). (ii) Die sieben Kennungen ICU, MIT-0, Unlicense, CC0-1.0, IJG, `LicenseRef-ipadic`,
    `LicenseRef-public-domain` und BlueOak-1.0.0 sind `frei`. Der Prüfer ist grün auf den echten Dateien. **Geschlossen mit der
    Rechtlichen Prüfung (Frage 3, Entscheid des Betreibers, 03.12.2026):** (iii) Für Ports und Polyfills, die `LICENSE.md` von Bun nur auflistet (viele MIT-Pakete,
    esquery, espree, libbase64, ISC-Pakete), liegt kein eigener Lizenztext mit Urhebervermerk vor; das Paket legt `LICENSE.md` bei; das
    genügt. (iv) Zwölf Crates liefern in ihrem Archiv keine Lizenzdatei (`anes`, `blake2b_simd`, `enum-map`, `enum-map-derive`, `r-efi`,
    `selectors`, `wasip3`, `wasm-encoder`, `wasm-metadata`, `wasmparser`, `wit-component`, `wit-parser`); der Sammeltext nennt dort
    nur den Ausdruck. Das Paket legt für jede den Standardtext ihrer Lizenz mit dem Copyright-Vermerk bei
    (`lizenzen/bun/crates-ohne-lizenzdatei.txt`, Abschnitt „Rechtliche Prüfung: Antworten und zwei Maßnahmen“, Punkt 1). alt: „**Offen:**
    (iii) … das Paket legt `LICENSE.md` bei. (iv) … der Sammeltext nennt dort nur den Ausdruck.“ **Offen:** (v) Die Dateiköpfe von WebCore sind nicht einzeln geprüft (nach `LICENSE.md` LGPL-2); die Crates sind eine
    Obergrenze. (vi) Der Vorrat des Bauhosts muss die Texte und Archive tragen; das Rezept der Sammeltexte ist `bun-vorrat.py`.
    **Rechtliche Prüfung: beantwortet** (Entscheid des Betreibers, 03.12.2026, auf Grundlage der Einschätzung des Orchestrators vom
    03.12.2026; alle neun Fragen freigegeben). Die Antworten sind aus den Lizenztexten hergeleitet; **es gibt kein Rechtsgutachten**. Zwei
    Antworten (Bun 3, Microsoft 1) tragen nur mit einer Maßnahme vor der ersten Auslieferung an Dritte (Abschnitt „Rechtliche Prüfung:
    Antworten und zwei Maßnahmen“). alt (Kopf der Liste): „**Rechtliche Prüfung (Fragen an eine Juristin oder einen Juristen; kein
    Gutachten):**“. Die Fragen bleiben als Herkunft stehen; die Antwort folgt je Frage. (1) Ist der sha256-Pin von `bun.exe`
    (Zeile der Positivliste, Eintrag im Manifest, Meldung des Prüfbefehls bei einer ersetzten Datei) mit dem Recht zum Ersetzen und
    Neubinden nach LGPL-2.0 und LGPL-2.1 (Abschnitt 6) verträglich? Nach dem Lesen des Orchestrators verlangt LGPL-2.x keine
    Installationsdaten wie LGPLv3; das ist kein Gutachten. **Antwort (Bun 1): tragfähig.** Die Werkbank meldet eine ersetzte `bun.exe`,
    verbietet sie aber nicht; das Ersetzen bleibt technisch möglich. (2) Genügt das Angebot der Quellen als Archive neben der MSI-Datei und der
    Hinweis `lizenzen\bun\ersetzen.txt` als Angebot nach LGPL-2.1 Abschnitt 6, und genügt für LGPL-2.0 („Objektformat zum Neubinden“,
    nach `LICENSE.md` von Bun) die Anleitung zum Neubauen aus den Quellen? **Antwort (Bun 2): tragfähig**, wenn das Archiv die
    vollständigen Quellen der LGPL-Teile samt Bauanleitung von Bun enthält und mit derselben Lieferung kommt (Bedingung 3, Punkte 3 und 4).
    (3) Reicht die Auflistung in `LICENSE.md` für die Hinweise
    der Ports und Polyfills, und genügt das Fehlen einer Lizenzdatei bei zwölf Crates? **Antwort (Bun 3): nur mit Maßnahme tragfähig.**
    MIT, BSD und ähnliche Lizenzen verlangen den Lizenztext mit Copyright-Vermerk. Für jede der zwölf Crates legt das Paket den
    Standardtext ihrer SPDX-Lizenz mit dem Vermerk aus `Cargo.toml` oder der Quelle bei; fehlt einer, ist das Tor `paket` rot (Punkt 1 des
    Abschnitts „Rechtliche Prüfung: Antworten und zwei Maßnahmen“). (4) Genügt es, MPL-2.0 als Datei-Copyleft mit denselben Bedingungen
    wie LGPL-2.x zu behandeln (Punkt e i)? alt: „(Punkt e i; entschieden, rechtlich nicht geprüft)?“ **Antwort (Bun 4): tragfähig.** MPL
    verlangt die Quellen der MPL-Dateien und einen Hinweis, wie man sie bekommt; die strengere Behandlung nach LGPL erfüllt das.
    (5) Gilt das Auslieferungsrecht für ein unverändertes, getrennt liegendes Programm auch gegenüber der Firma als Empfänger, die
    die Datei nicht selbst ersetzt? **Antwort (Bun 5): tragfähig.** LGPL und MPL erlauben die Weitergabe an jeden Empfänger; die Pflichten
    liegen beim Weitergebenden.
    (6) **Merge Module der C-Laufzeit von Microsoft** (Entscheid des Orchestrators, 01.12.2026, Option B; Abschnitt „Kreuzbau für msvc
    und C-Laufzeit“). Die Vertriebsbedingungen der Community-Lizenz von Visual Studio 2022 (Zeilen 41 bis 47 des Belegs
    `vs2022-community-license_DEDE.txt`, sha256 `005738856e9ed0b5bf35cd7c7bc19793b1114f48e29fa91ec01762b75b7ad369`): Für vertreibbaren
    Code ist der Vertreiber verpflichtet, (a) ihm in den Anwendungen wesentliche primäre Funktionalität hinzuzufügen und (b) von
    Distributoren und externen Endbenutzern die Zustimmung zu Bestimmungen zu verlangen, die einen mindestens gleichwertigen Schutz für den
    vertreibbaren Code bieten wie die Lizenz. Er ist nicht berechtigt, (c) Komponenten oder Laufzeiten als „Vorschau“, „Vorabversion“ oder
    „Beta“ zu verteilen, (d) die Marken von Microsoft im Namen der Anwendungen zu verwenden oder den Anschein zu erwecken, die Anwendungen
    stammten von Microsoft oder würden von Microsoft empfohlen, und (e) den Quellcode von vertreibbarem Code so zu ändern oder zu
    vertreiben, dass ein Teil einer ausgeschlossenen Lizenz unterliegt. Fragen: (i) Genügt die Apache-2.0-Lizenz des Produkts zusammen mit
    dem Hinweis `lizenzen\microsoft\hinweis.txt` für Bedingung (b), oder braucht die MSI eine eigene Zustimmung der Endbenutzer (etwa
    einen Lizenzdialog, den die stille Installation nicht zeigt)? **Antwort (Microsoft 1): nur mit Maßnahme tragfähig.** Die
    Apache-2.0-Lizenz allein schützt den Code von Microsoft nicht. Das Paket trägt die Datei der Drittkomponenten
    `lizenzen/drittkomponenten.txt`, die die Microsoft Visual C++ Runtime nennt und auf die Bedingungen von Microsoft verweist (kein
    Zurückentwickeln, keine Weitergabe außerhalb des Programms); fehlt die Datei oder der Eintrag, ist das Tor `paket` rot (Punkt 2 des
    Abschnitts „Rechtliche Prüfung: Antworten und zwei Maßnahmen“). Ein Lizenzdialog in der MSI ist nicht nötig; bei der stillen
    Installation nimmt die Organisation die Bedingungen über ihre Admins an (hergeleitet). (ii) Deckt die Community-Lizenz (Zeilen 8 und 14: Anwendungen unter
    Lizenzen mit Zulassung der OSI) die Nutzung der Build Tools im Kreuzbau auf dem Linux-Bauhost, auch für eine Firma als Empfänger?
    **Antwort (Microsoft 2): tragfähig.** Gebaut wird von einer Einzelperson für ein quelloffenes Apache-2.0-Projekt; die Firma bekommt nur
    das Programm und benutzt die Build Tools nicht.
    (iii) Ist der Startcode, den der Linker auch beim dynamischen Binden aus den Bibliotheken der C-Laufzeit in jedes Programm legt, durch
    das Recht zur Nutzung gedeckt, obwohl die Verteilerliste keine statische Bibliothek nennt? **Antwort (Microsoft 3): tragfähig.** Die
    Lizenz erlaubt, die Bibliotheken von Visual C++ in die eigenen Programme zu binden und diese weiterzugeben. (iv) Verträgt sich
    Bedingung (e) mit der Apache-2.0-Lizenz des Produkts (Apache-2.0 verlangt keine Offenlegung; hergeleitet)? **Antwort (Microsoft 4):
    tragfähig.** Apache-2.0 verlangt keine Offenlegung; `bun.exe` (LGPL) liegt als getrennte Datei daneben und ist nicht mit Code von
    Microsoft gebunden. **Eine weitere Sperre der Auslieferung bleibt** (Abschnitt „MSI-Bau mit WiX 5.0.2 (Teil B1b)“):
    der Rest von OPEN 42, ein Windows-Test. alt (04.12.2026, nach OPEN 44): „OPEN 42 a.“ alt (04.12.2026): „OPEN 42 und
    OPEN 44“; davor: „OPEN 41, OPEN 42 und OPEN 44.“
35. **Referenz und Tore für `fremd:` (Nachtrag 01.12.2026), teils umgesetzt.** (a) `spec/paket/referenz.py` (`liste_lesen`),
    `bau-faelle.py` und die Gegenprobe kennen die Quellenform `fremd:` nicht; die echte Windows-Liste besteht `liste_lesen` darum
    heute nicht. `test_bau.py`, Klasse `Kreuzbau`, prüft die Zeilen `fremd:` bis dahin selbst und gibt der Referenz nur die übrigen.
    (b) Stufe 4 der Stückliste braucht die Herkunft `github.com/oven-sh/bun` als Ausnahme. (c) **Umgesetzt (01.12.2026, Entscheid des Orchestrators):**
    der Prüfer `python3 -I rust/paket/bau.py fremd --rust rust` prüft je Zeile `fremd:` und `fremd-ordner:` die Lizenz gegen die Liste, das
    Verzeichnis, die Texte, die Bedingungen für LGPL und MPL-2.0, die Quellarchive und die Ordnerlisten (Bedingung 1); er hängt in
    `./gates.sh paket` und im Befehl `stufen` (fail closed, Abschnitt „Tor und Bau“). **Offen:** der Bau muss zusätzlich die sha256 der
    Datei im Vorrat mit der Zeile vergleichen, jede Datei eines Ordners mit der Ordnerliste und die sha256 der Archive in `quellen\`;
    `./gates.sh paket` gehört seit dem 01.12.2026 zu `./gates.sh all` (Entscheid des Orchestrators; alt: „gehört noch nicht zu `./gates.sh all`“). `./gates.sh licenses` prüft weiter nur
    Crates über `deny.toml`, `./gates.sh notices` nur übernommenen Code in Crates. (d) **Umgesetzt (01.12.2026, Entscheid des
    Orchestrators):** die Ausschlussliste des Windows-Pakets (`ausschluss.txt` im Ordner `windows-x64` der Paketlisten) besteht mit dem
    Muster `*.js` und ihrem Prüfer `bau.py lieferliste` (Abschnitt „Ausschlussliste und LocalDumps des Windows-Pakets“); sobald pi
    aufgenommen wird, kommt die Ausnahme `!lib/pi/dist/bundle/` dazu (Abschnitt „Quellenform `fremd-ordner:`“). alt: „Die Ausschlussliste
    des Windows-Pakets fehlt noch; sie braucht das Muster `*.js` und, sobald pi aufgenommen wird, die Ausnahme `!lib/pi/dist/bundle/`.“ Die Referenz kennt die Zeile mit `!` und die Quellenformen `fremd:` und
    `fremd-ordner:` nicht; solange das so ist, endet der Bau mit `paket.liste_form`, auch wenn der Prüfer besteht.
36. **pi selbst und die CPU-Stufe (Nachtrag 01.12.2026), Weg entschieden, Verzeichnis offen.** **Entscheid des Orchestrators, 01.12.2026
    (wie der Bun-Entscheid; gilt nach dem Entscheid des Betreibers, 03.12.2026; alt: „vorläufig, wie der Bun-Entscheid“):** der Weg ist der unten vorgeschlagene (npm-Paket 1.7.0, sha256 gepinnt, Einstieg
    `dist/bundle/cli.js`); die Quellenform `fremd-ordner:` pinnt jede Datei des Bündels mit sha256, die Ausnahme der Ausschlussliste gilt nur für
    genau diesen Ordner, nie für `*.js` allgemein (Abschnitt „Quellenform `fremd-ordner:`“); `BlueOak-1.0.0` ist `frei`. **Offen:** das
    Verzeichnis der gebündelten Teile von pi, **vor der Auslieferung** und wie bei Bun (Lizenzen, Texte, Quellen); die Zeile für pi steht
    deshalb noch nicht in der Positivliste; die CPU-Stufe (b). Der Text darunter ist der Vorschlag vom 01.12.2026 mit seinen Messwerten.
    Nachtrag 04.12.2026: Mit pi kommt jiti 2.7.0 (Abschnitt „jiti für pi“); offen sind auch das Verzeichnis der gebündelten Teile von
    jiti und die Herkunft `registry.npmjs.org` in Stufe 4 der Stückliste (OPEN 35).
    (a) Das Paket liefert Bun, aber nicht pi. Unter Linux
    installiert die Person pi mit npm; unter Windows ohne Node gibt es diesen Weg nicht. **Vorschlag zur Herkunft** (gemessen am
    01.12.2026, nichts ausgeliefert, nichts geändert): das npm-Paket `@earendil-works/pi-coding-agent` in Fassung 1.7.0 (die
    Fassung, unter der Bun 1.4.4 gemessen wurde), gepinnt wie Bun:

    | Angabe | Wert |
    |---|---|
    | Archiv | `https://registry.npmjs.org/@earendil-works/pi-coding-agent/-/pi-coding-agent-1.7.0.tgz`, 8 016 090 Byte, veröffentlicht am 27.11.2026 (Zeit der Fassung in der Registry) |
    | sha256 des Archivs | `cb031ff39b75d042797d748033987dd9c0e567373397172c0b4ed661d0bf4824` (gemessen); sha1 `c7eacb2e8f8a187587fb60cf340d9edf26a6565e` und sha512 `opRelA1oqV/o+cByICMYU87oiHuICeCkghHMqsZsDwDz9F6qo8HFhoH4J/wZkr6tBeFor7ryOSwEmpZsusYrbA==` sind gleich den Feldern `shasum` und `integrity` der Registry (gemessen); die Registry nennt eine SLSA-Herkunftserklärung, die nicht geprüft wurde |
    | Lizenz | MIT: Feld `license` der `package.json`; `LICENSE` des Repositorys `earendil-works/pi` am Tag `v1.7.0` („Copyright (c) 2026 Earendil Inc.“, sha256 `4780a6e9d4b2213784027092b8f305d49059728495fab1ddb93f3c6fb8b283c7`). Das Archiv enthält keine Lizenzdatei (gemessen: 1 337 Einträge) |
    | Einstieg | `dist/bundle/cli.js`, 160 Byte: lädt `./cli-runtime.js` mit `createRequire` und ruft `enableCompileCache` aus `node:module` auf. Das Bündel `dist/bundle/` hat 89 Dateien (`cli.js`, `cli-runtime.js`, `index.js`, `rpc-entry.js` und 85 Dateien unter `chunks/`), alle `.js`, zusammen 9,9 MB entpackt |
    | Abhängigkeiten | Die 22 Abhängigkeiten der `package.json` sind im Bündel eingebaut bis auf `@silvia-odwyer/photon-node` (Apache-2.0, ein Import des Bündels, nicht mitgeliefert: der Bildverkleinerer fehlt dann, hergeleitet) und fünf weitere Importe in optionalen Pfaden (`@aws-sdk/signature-v4-crt`, `@aws-sdk/signature-v4a`, `kerberos`, `utf-8-validate`, `bufferutil`; ob sie in `try` stehen, ist nicht geprüft). Lizenzen der Abhängigkeiten laut Registry: MIT (14), ISC (3: `hosted-git-info`, `semver`, `yaml`), BSD-3-Clause (2: `diff`, `highlight.js`), Apache-2.0 (2: `lovely-mermaid`, `photon-node`), BlueOak-1.0.0 (`minimatch`) |

    Offene Folgen des Vorschlags: Das Paket muss die 89 Dateien namentlich in der Positivliste führen (je Zeile Art `programm` oder
    `daten`, Quelle `fremd:` mit sha256 der Datei im Archiv) oder die Positivliste bekommt eine Quellenform für einen Ordner aus
    einem gepinnten Archiv; das entscheidet der Orchestrator. Die Ausschlussliste hat keine Ausnahmeform: Sie braucht für Windows
    entweder kein `*.js` oder eine neue Form `!<ordner>/` (Ausnahme für `lib/pi/`), und Z3 gilt dann für diesen Ordner. `BlueOak-1.0.0`
    steht nicht in der Liste für Fremddateien und käme als Vorschlag dazu. Das Verzeichnis der gebündelten Teile von pi (die Pakete
    hinter den 22 Abhängigkeiten, im Bündel ohne Urhebervermerk, gemessen: keine der Zeilen `@license`, `MIT License` oder
    `Copyright (c)` steht in `dist/bundle/`) ist nicht erstellt. Die Fassung 1.7.0 verlangt Node 22.19 oder neuer (`engines`);
    unter Bun 1.4.4 läuft sie nach der Messung vom 30.11.2026. (b) Ob die Rechner der Firma die CPU-Stufe der Fassung ohne
    `baseline` haben, ist offen; Vorschlag: die Fassung `baseline` wählen, wenn das nicht vor der ersten Auslieferung geklärt ist.
37. **Upgrade unter Windows (Nachtrag 01.12.2026), offen.** Lage: Für Linux regelt Abschnitt „Upgrade und laufende Dienste“ jede
    Einheit und die Warnzeile; für die MSI steht nur Punkt 9. Ein Hauptupgrade hält `wb-plattform` an; jeder Agent endet mitten im
    Lauf, und die Person erfährt nicht, warum (Wirkungskette hergeleitet). Vorschlag: einen Abschnitt „Upgrade unter Windows“ nach
    dem Vorbild des deb schreiben, mit Warnzeile vor dem Anhalten der Dienste und einem festen Code im Installationsprotokoll.
38. **Signatur und Rückweg beim Kunden (Nachtrag 01.12.2026), offen.** Lage: Der Windows Installer lehnt ein verändertes Paket ohne
    Richtlinie nicht ab, und die MSI führt `wb-plattform.exe --einrichten` als SYSTEM aus; eine Mindestfassung gegen den Rückweg
    auf eine ältere MSI fehlt, AT-13 verlangt den Rückweg sogar. Vorschlag: in der Anleitung für die IT einen festen Befehl zur
    Prüfung der Signatur vor der Installation nennen und eine Mindestfassung im Paket festlegen, unter die ein Upgrade nicht
    zurückgeht, außer auf ausdrücklichen Schalter der IT.
39. **Paketschritt des Halters, Teil A (Nachtrag 01.12.2026), offen.** (a) **Geschlossen (Entscheid des Orchestrators, 01.12.2026, gemessen in der
    VM):** `copilot.exe` hält das Token und steht als `copilot.exe extern` in der Liste, ohne Startprüfung; `node.exe` bekommt keinen
    Schlüssel (Abschnitt „Ausschlussliste und LocalDumps des Windows-Pakets“). Offen bleibt: Der Ort von `copilot.exe` hängt an der
    Installation der Person (npm); der Schlüssel gilt nach Dateiname und trifft jede Installation. alt: „Das Programm des Logins von
    copilot, das unter Windows das Token hält, ist nicht gemessen (Vertrag `anmelden`, OPEN 12 a). […] Vorschlag: nach der Messung eine
    eigene Zeilenform `<schluessel> -  # <grund>` für fremde Programme […]; für `node.exe` entscheidet der Orchestrator neu.“
    (b) **Geschlossen (Entscheid des Orchestrators, 01.12.2026, Teil A2 Punkt 2):** `wb-dienst.exe` und `wb-bruecke.exe` stehen mit
    Startprüfung in der Liste. alt: „Der Entscheid nennt als Programme mit Geheimnis und Startprüfung nur `werkbank-anmelden.exe`, den
    Halter und `modellweg`. […] Empfehlung: so bestätigen; sonst startet keiner der beiden Dienste aus der MSI.“ (c) **Teilweise
    geschlossen (Teil A2 Punkt 4):** Die Lizenzen von `cargo-xwin`, `xwin`, SDK und clang sind von den Veröffentlichungen geladen
    (Abschnitt „Lizenzen der Werkzeuge des Kreuzbaus“). Die Lizenz der C-Laufzeit ist mit den Belegen des Orchestrators vom 01.12.2026
    gemessen: `msvc-crt` trägt `LicenseRef-vs2022-community`; die Laufzeit kommt als Merge Module in die MSI (Option B). Bezug der
    beiden `.docx` (Entscheid des Orchestrators, 01.12.2026): `vs2022-buildtools-license_EN.docx` (sha256
    `2f66b86a00e8d9833789897ce23d05a4a2dbea370cf39c8c1098dbc17d0e7bdc`) über `https://go.microsoft.com/fwlink/?LinkId=2179911`, das auf
    `https://visualstudio.microsoft.com/license-terms/vs2022-ga-diagnosticbuildtools/` führt; die dort eingebettete Datei ist
    `https://visualstudio.microsoft.com/wp-content/uploads/2024/03/Visual-Studio-2022-Diagnostic-Build-Tools-Agent-License_Update-March-2024_EN.docx`
    (EULAID `VS_2022_Tools_2024Mar_ENU.1033`). `vs2022-community-license_DEDE.docx` (sha256
    `47fa16291306a9f522bb1d999d4a72aead1ea3ef2223b7130cb6638c27ee5183`) über `https://go.microsoft.com/fwlink/?LinkId=2179811`, das auf
    `https://visualstudio.microsoft.com/license-terms/vs2022-ga-community/` führt; als `.docx` ließ sich dort nur die deutsche Fassung laden,
    die Adresse der Datei ist nicht festgehalten. Das Datum des Ladens ist der 01.12.2026 (Belege des Orchestrators). alt: „Offen bleiben:
    der Bezug (Adresse, Datum) der beiden `.docx` der Belege, und …“. Offen bleiben die Lizenztexte selbst unter `lizenzen/microsoft/` als
    Zeilen `fremd:`, die einen Eintrag des Merge Modules im Verzeichnis der Fremdlizenzen brauchen (heute liegt dort nur der eigene Hinweis). alt: „Offen
    bleibt der Text der Lizenz der Build Tools von Visual Studio 2022 für die C-Laufzeit: Er ließ sich nicht laden, `msvc-crt` trägt weiter
    `LicenseRef-nicht-gemessen`.“ alt: „Die Lizenzen von `cargo-xwin`, `xwin`, C-Laufzeit, SDK und clang sind nicht gemessen.“
    (d) **Gegenstandslos (Option B):** Ohne `+crt-static` meldet der Linker kein LNK4099; `rust/.cargo/config.toml` setzt weder
    `+crt-static` noch `/IGNORE:4099`. alt: „LNK4099 beim statischen Bau: Empfehlung `-C link-arg=/IGNORE:4099`, weil das Paket ohnehin
    keine `*.pdb` liefert.“ (e) **Geschlossen (Entscheid des Orchestrators, 01.12.2026, Teil A2 Punkt 3):** Unter
    Windows gilt ein Name, `agent-workbench`: `%ProgramFiles%\agent-workbench\`, `%ProgramData%\agent-workbench\admin\`, `…\halter\`,
    `…\lauf\<SID>\` und `%LOCALAPPDATA%\agent-workbench\`; der Vertrag `regelebenen` ist nachgezogen. Offen bleiben zwei Stellen
    außerhalb dieses Vertrags, die den alten Namen noch tragen: Vertrag `start` (`%ProgramFiles%\Werkbank\lib`). Das Fenster merkt
    seine Lage unter `%LOCALAPPDATA%\agent-workbench\fenster.json` (Crate `fenster`, Modul `merken`; Entscheid des Orchestrators,
    01.12.2026; Vertrag `seite`, rust/spec/VERTRAEGE.md L8). alt: „und der Code des Fensters, das seine Lage unter
    `%APPDATA%\Werkbank\fenster.json` merkt (Crate `fenster`, Modul `merken`).“ alt: „Empfehlung: die
    Firmenvorgabe ebenfalls nach `%ProgramData%\agent-workbench\admin\` ziehen […]. Der Produktordner `%ProgramFiles%\Werkbank\` bleibt
    (Vertrag `start` nennt ihn).“ (f) **Merge Module im MSI-Bau (Option B): Quelldatei, Prüfung beider sha256 und Tabellentor festgelegt (Abschnitt „MSI-Bau mit WiX
    5.0.2 (Teil B1b)“, Entscheid des Orchestrators, 01.12.2026); offen bleibt der Lauf in der VM (Bau, Tabellen, AT-15 (a) und (b)).**
    Der Bau lädt das Modul nicht selbst: `bau.py msi` nimmt das geladene Paket (`--msm-paket`), prüft beide sha256 und entpackt das Modul
    in den Arbeitsordner; das Laden bleibt, wie unten empfohlen, beim Einrichtungsschritt des Werkzeugordners. alt
    (Überschrift): „Merge Module im MSI-Bau (Option B), offen bis zum MSI-Bau.“ Der MSI-Bau (WiX 5.0.2 im Klon
    der Windows-VM) braucht: das Laden des Pakets aus `merge-module.txt` mit Prüfung beider sha256 in den Werkzeugordner des Bauhosts
    (nie ins Repository); in der Quelldatei `.wxs` ein Element `Merge` für `Microsoft_VC143_CRT_x64.msm` mit `MergeRef` im Feature der
    Programme (WiX 5: `<Merge Id="VCRedist" SourceFile="…" DiskId="1" Language="0"/>`; hergeleitet aus der Form von WiX, nicht gebaut); ein
    Tor, das in der fertigen MSI die Tabelle `ModuleSignature` mit genau diesem Modul und die Tabelle `File` mit den zehn DLLs des Moduls
    findet; AT-15 (a) und (b) in der VM. Empfehlung: das Laden in den Einrichtungsschritt des Werkzeugordners legen
    (`--crt-version` und Merge Module aus demselben Paketmanifest), damit beide Fassungen nur zusammen wechseln.
40. **Dateien je Person unter `%ProgramData%\agent-workbench\lauf\<SID>\` (Nachtrag 01.12.2026), offen.** Lage: Nach dem Entscheid des
    Orchestrators vom 01.12.2026 (Lauf starten unter Windows, F1) schreibt nur die MSI oder ein Werkzeug der Administratoren
    `lauf.json`, `einschluss.json` und `vorgabe.json` je Person. Die MSI kennt bei der Installation aber nur die Person, die sie
    startet, nicht jede spätere Person der Maschine. Vorschlag: Die MSI legt nur die Ebene `lauf\` mit geschützter Liste an; ein Befehl
    der Administratoren (`wb einrichten --person <konto>`, Name offen nach OPEN 1) legt den Ordner einer Person mit ihrer SID als Leser an.
    Seit Teil B3 legt `lauf\` die Custom Action `--einrichten --erst` an, nicht `CreateFolder`.
41. **Meldungstabelle der Ereignisquellen (Teil B3, Nachtrag 02.12.2026). Gebaut am 03.12.2026, mit Kandidat D
    geschlossen am 04.12.2026 durch den Abnahmeblock des Pilots** (Entscheid des Orchestrators, 03.12.2026 und 04.12.2026; alt: „gemessen
    am 04.12.2026 mit Kandidat D, offen bis zur Abnahme des Pilots; vor jedem MSI an Dritte Pflicht“; davor: „offen bis zur Messung in
    der VM; vor jedem MSI an Dritte Pflicht“). Beide Programme tragen eine Ressource
    `RT_MESSAGETABLE` (Name 1, Sprache neutral), geschrieben vom Bauskript der Crate in Rust, ohne Werkzeug von Windows und ohne neue
    Abhängigkeit: `rust/crates/halter/build.rs` und `rust/crates/plattform/build.rs` mit dem gemeinsamen Schreiber
    `rust/crates/plattform/meldungen/ressource.rs`. Das Skript schreibt ein COFF-Objekt mit der Sektion `.rsrc` (Form von `windres`
    und `cvtres`, eine Relokation `ADDR32NB`) und gibt es nur dem Linker des Programms (`lld-link` für msvc, `ld` für gnu). Die
    Meldungen: `werkbank-halter.exe` (`lib/wb-halter.exe`) IDs 1 und 2, je `%1`; `wb-plattform.exe` IDs 12, 70, 99 und 101 bis 118
    des Dienstes, je `%1`, und 200 bis 299 der Einrichtung, je eine feste Zeile mit Exitcode und Bedeutung, weil die Einrichtung keinen
    Einfügetext schreibt. Die geschriebenen IDs tragen keine Bits für Stufe, Kunde oder Facility; die Anzeige sucht die Meldung unter
    derselben vollen ID. Die MSI trägt je Quelle `EventMessageFile` auf die Meldungsdatei des Systems
    `%SystemRoot%\Microsoft.NET\Framework64\v4.0.30319\EventLogMessages.dll` ein, die je ID `%1` meldet (Nachtrag B3, Punkt 5;
    Entscheid des Orchestrators, 04.12.2026, Kandidat D); die Einrichtung schreibt ihre feste Zeile als erste Einfügung. Die Ressourcen
    `RT_MESSAGETABLE` bleiben in den Programmen; die Anzeige nutzt sie nicht. Gemessen am 04.12.2026 in der VM (Blöcke D und B25,
    Nachtrag B3, Punkt 5): Die Anzeige zeigt die Zeile, und EventLog läuft bei Installation, Upgrade, `/x` und `/x PURGE=1` durch.
    Gemessen im Abnahmeblock des Pilots am 04.12.2026 in der Windows-VM (Bau aus development, eigener frischer Klon, Vorbelastung
    nur Python und Node des Grundabbilds): Nach jeder Installation und jedem Upgrade tragen beide Quellen den Wert; an drei Stellen
    (nach der Installation, nach dem Upgrade, vor `/x PURGE=1`) ist jede angezeigte Meldung gleich der ersten Einfügung, für 200 und 299
    von `wb-plattform` und für ein Ereignis von `wb-halter`; EventLog läuft in allen 21 Aufrufen von `msiexec` mit derselben
    Prozess-ID, und kein Protokoll enthält `Error: 352`. Damit ist OPEN 41 geschlossen. alt: „Geschlossen wird OPEN 41 mit dem
    Abnahmeblock des Pilots.“ alt: „Die MSI trägt kein `EventMessageFile` ein (…); die Ressourcen
    bleiben in den Programmen. Offen bleibt ein Wert, der keine Datei des Pakets nennt. Kandidat ist eine Meldungsdatei des Systems mit
    der Meldung `%1` je ID (hergeleitet, nicht gemessen); sie wird vor dem Pilot in der VM gemessen. Zeigt die Messung die Zeile nicht
    oder hält EventLog dann eine Datei, geht der Pilot ohne Meldungstabelle. Die Anzeige zeigt dann den Hinweis, die Beschreibung
    fehle, mit den Daten.“ Davor: „Die MSI trägt je Quelle `EventMessageFile` ein (Nachtrag B3, Punkt 5).“
    Gemessen am 03.12.2026: die Tests der
    IDs und Bytes (`tests/meldungen.rs` beider Crates) und der Kreuzbau für gnu und msvc mit echtem Link; `llvm-readobj
    --coff-resources` zeigt in allen vier Programmen `MESSAGETABLE`, Sprache 0. Offen: in der VM die Anzeige (`Get-WinEvent ... |
    Select Message` gleich `Properties[0]`). alt: „offen, vor der ersten Auslieferung an die Firma. Entscheid des Orchestrators,
    02.12.2026, Punkt 6: vorerst kein `EventMessageFile`. Bis dahin zeigt die Ereignisanzeige zu jedem Ereignis von `wb-halter` und
    `wb-plattform` den Hinweis, die Beschreibung fehle (hergeleitet). Vor der ersten Auslieferung an die Firma kommt eine
    Meldungstabelle als Ressource ins eigene Programm, keine Bibliothek von .NET; dann trägt die MSI `EventMessageFile` ein, und die
    Positivliste `msi_ereignisquelle` bekommt die Zeile.“
42. **Rollback der angelegten Ordner (Teil B4), gebaut und ganz gemessen am 04.12.2026 in der Windows-VM. (a) und (b)
    geschlossen am 03.12.2026** (Entscheide des Orchestrators, 03.12.2026; alt: „gebaut und am 04.12.2026 in der VM gemessen bis auf
    einen Windows-Test“; davor: „gebaut, nicht gemessen“). Gemessen am 04.12.2026 in der Windows-VM:
    `datei_entfernen_nur_eigen_und_mit_dem_inhalt` als Administrator grün, rc 0, 1 Test. Damit sperrt OPEN 42 die Auslieferung nicht mehr.
    Gebaut (Nachtrag „Rollback
    der Erstinstallation (Teil B4)“, 03.12.2026): die Marke `erst-offen` des
    Laufs, die Rückwärtsaktion `WbEinrichtenErstZurueck` (`--entfernen --rollback`) direkt vor `WbEinrichtenErst` und die Commit-Aktion
    `WbEinrichtenErstFertig` (`--einrichten`) direkt danach. (a) Der Rollback eines offenen Laufs nimmt `halter\geheim\` und
    `halter\protokoll\` samt Inhalt, ohne Reparse-Punkten zu folgen, nur in der eigenen Ebene (Punkt 4 und 5c des Nachtrags). (b)
    `msiexec /x` ruft `--entfernen`, mit `PURGE=1` `--entfernen --alles`; ein Upgrade entfernt nichts (Nachtrag „Entfernen und
    `PURGE=1`“). Gemessen im Abnahmeblock des Pilots am 04.12.2026 in der Windows-VM: (b) ganz (Nachtrag „Entfernen und `PURGE=1`“,
    Pflichtfall „kein stilles Scheitern“) und von (a) der Abbruch vor `StartServices` (Nachtrag B4, Punkt 7). Gemessen am 04.12.2026 in
    der Windows-VM ist auch der Abbruch, nachdem `wb-halter` lief, mit Daten, mit einer Junction und mit den drei Fällen
    `baum_entfernen_*` des Windows-Teils (Nachtrag B4, Punkt 7). alt: „Offen und Sperre der Auslieferung bleibt nur der Windows-Test
    `datei_entfernen_nur_eigen_und_mit_dem_inhalt` (Nachtrag B4, Punkt 7), der unter Windows noch nicht lief.“ Davor: „Offen und Sperre der
    Auslieferung bleibt von (a) der Abbruch, nachdem `wb-halter` lief, mit den drei Fällen des Windows-Teils (Nachtrag B4, Punkt 7).“
    alt: „Gemessen ist nichts davon; der Bau der MSI, der Kreuzbau und die Fälle in der VM sind vor der Auslieferung Pflicht.“
    alt: „Rollback der angelegten Ordner (Teil B4), gebaut, nicht gemessen; zwei Punkte offen, vor der Auslieferung Pflicht. […] Offen: (a)
    ein Abbruch, nachdem `wb-halter` lief: `halter\geheim\` und `halter\protokoll\` halten
    `halter\`, die Marke und die Ebene fest (Punkt 5c des Nachtrags; Entscheidung, ob der Rollback eines offenen Laufs die Kette löschen
    darf); (b) `msiexec /x` und `PURGE=1`: Die MSI ruft beim Entfernen nichts von `wb-plattform`, eine Eigenschaft `PURGE` gibt es nicht,
    und nach `msiexec /x` bleibt die Ebene stehen (Punkt 6 des Nachtrags). Gemessen ist nichts davon; der Fall in der VM steht in Punkt 7.“
    Älter: „offen, vor der Auslieferung Pflicht. `--einrichten --erst` legt die Ebene und ihre Ordner an (Teil B3). Scheitert die
    Installation danach, rollt der Windows Installer seine eigenen Schritte zurück, die Ordner einer Custom Action aber nicht
    (hergeleitet). Die Ebene bliebe dann stehen, und jede neue Erstinstallation bräche an `LaunchCondition` ab. B4 bringt die
    Rückwärtsaktion zu `--einrichten --erst` (Rollback-Aktion vor der Aktion in der Folge), die nur Ordner entfernt, die derselbe Lauf
    angelegt hat, zusammen mit `--entfernen`, `msiexec /x` und `PURGE=1`.“
43. **Liste von `admin\` (Teil B3). Geschlossen am 02.12.2026 (Entscheid des Orchestrators):** `admin\` bekommt die Liste der Ebene,
    geschützt, beim Anlegen gesetzt, ohne Schreibrecht für Nutzer oder Dienst-SIDs; sie steht im Nachtrag „Dienste, Custom Action und
    Ereignisquellen (Teil B3)“, Punkt 3. Die Lage vor dem Entscheid: Antwort 2 des Orchestrators, 02.12.2026, lässt `--einrichten --erst` auch `admin\` mit
    Beschreibung beim Anlegen anlegen. Eine SDDL für `admin\` steht in keinem Vertrag; die Tabelle der Orte unter Windows sagt nur „nur
    Administratoren und SYSTEM; normale Nutzer lesen“. Bis die Liste festgelegt ist, kann der Unterbefehl `admin\` nicht anlegen.
    Vorschlag: die Liste der Ebene, `O:BAG:SYD:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;0x1200a9;;;BU)` (Nutzer lesen und führen aus,
    vererbt), weil sie genau diesen Satz umsetzt.
44. **Dienstrahmen des Halters (Teil B3, Nachtrag 02.12.2026). Geschlossen am 02.12.2026** (Plan H-W2; Halter-Vertrag, Abschnitt
    2.2a, „Dienstrahmen“): Der Halter läuft unter Windows im Rahmen `dienstrahmen` (`starten_frei`) mit `SERVICE_RUNNING` nach Schritt 4,
    dem Stop-Ereignis des Rahmens als Haltesignal und seinen Zeilen im Protokoll „Application“ (Quelle `wb-halter`, ID 1).
    `DIENST_OHNE_START` ist leer, und `ServiceControl` von `wb-halter` hat wieder `Start="install"` (Ereignis 163). Gemessen am echten
    Dienst in der VM am 03.12.2026, alle Fälle grün (Halter-Vertrag, Abschnitt 2.2a, „Dienstlauf“); die Zeile „Nicht auslieferbar“ in
    Teil B3 entfällt. alt: „Gebaut, nicht gemessen; bis die Messung am echten Dienst in der VM grün ist, bleibt die Zeile „Nicht
    auslieferbar“ in Teil B3 stehen.“
    alt: „offen, vor der Auslieferung Pflicht. Entscheid des Orchestrators,
    02.12.2026: Das Paket ist nicht auslieferbar, solange `wb-halter` keinen Dienstrahmen hat: `SERVICE_RUNNING` nach Schritt 4, das
    Stop-Ereignis, den Wiederanlauf und die Ereigniszeile im Protokoll „Application“ (Halter-Vertrag, OPEN 34 zur Ereigniszeile und
    OPEN 41 zum Haltesignal). Bis dahin startet die MSI `wb-halter` bei der Installation nicht: `ServiceControl` nur mit `Stop="both"
    Remove="uninstall"` (Ereignis 162, `DIENST_OHNE_START` in `rust/paket/bau.py`); `wb-plattform` startet weiter mit der Installation.
    `Start="install"` für `wb-halter` kommt mit dem Dienstrahmen zurück; dann entfällt `wb-halter` aus `DIENST_OHNE_START`, und das Tor
    verlangt wieder das Ereignis 163. Hergeleitet: Als Dienst mit Start `auto` startet der Dienststeuerungs-Manager `wb-halter` nach dem
    nächsten Neustart trotzdem.“
45. **`lauf\<SID>\` und `admin\` mit Inhalt beim Entfernen (Nachtrag 03.12.2026), offen; nicht bauen.** Entscheid des
    Orchestrators, 03.12.2026, Punkt 1: „lauf\ und admin\ mit Inhalt: so lassen, 71 ebene_bleibt ist der sichere Ausgang. OPEN mit
    Vorschlag einer Besitzerregel; nicht jetzt bauen.“ Lage: `--entfernen --alles` nimmt `lauf\` und `admin\` nur leer; liegt darin
    etwas, bleiben beide, `halter\`-Daten gehen trotzdem, und der Lauf endet mit 71 `ebene_bleibt`. Wer heute darin anlegt:
    - `lauf\<SID>\` legt nur `wb laufordner anlegen <konto>` mit erhöhtem Token an (Abschnitt „Laufordner einer Person“, Antwort a),
      mit `winsys::verwaltet_anlegen_mit_leser`. Besitzer ist `BUILTIN\Administrators`; die Liste ist geschützt und genau
      `(A;OICI;FA;;;BA)(A;OICI;FA;;;SY)(A;;0x1200a9;;;<SID>)(A;OIIO;FR;;;<SID>)`, eine Datei darin `(A;;FA;;;BA)(A;;FA;;;SY)(A;;FR;;;<SID>)`,
      ebenfalls mit Besitzer BA. Unterordner legt `wb` nicht an. `lauf\` selbst legt `--einrichten --erst` an (`LAUF_SDDL` in
      `rust/crates/plattform/src/einrichten.rs`, Personen nur durchqueren).
    - `admin\` legt `--einrichten --erst` mit der Liste der Ebene an (`ADMIN_SDDL`, vererbt: Administratoren und `SYSTEM` voll, Nutzer
      lesen). Den Inhalt, die Firmenvorgabe, legt ein Administrator von Hand oder ein Werkzeug der Firma an; kein Code des Produkts
      schreibt dort. Die Einträge erben die Liste; ihr Besitzer ist, wer sie anlegt (die Gruppe BA bei einem erhöhten Administrator in
      der üblichen Vorgabe, sonst ein einzelnes Konto oder `SYSTEM`; hergeleitet).
    Vorschlag einer Besitzerregel, mit demselben Zug wie die Daten des Halters (`baum_pruefen`, Ereignis 299, `baum_loeschen`):
    (a) `lauf\<SID>\` geht nur, wenn sein Name die Form einer SID einer Person hat, die Wurzel Besitzer BA und genau die Liste oben
    für diese SID trägt und jeder Eintrag darin eine Datei mit Besitzer BA ist (kein Unterordner, kein Reparse-Punkt); sonst bleibt der
    Ordner. (b) Der Inhalt von `admin\` geht nur, wenn jeder Eintrag den Besitzer BA oder `SYSTEM` hat; ein Eintrag eines einzelnen
    Kontos hält `admin\` ganz. Die Liste ist dort kein Merkmal, weil jeder Eintrag sie erbt. (c) Das Ereignis 299 bekommt dafür
    eigene Nummern des Ordners (4 `lauf\<SID>\`, 5 `admin\`). Offen ist auch, ob die Firmenvorgabe in `admin\` beim Entfernen überhaupt
    gehen soll; sie gehört der Firma, nicht dem Produkt. Der Satz in `EBENE_MELDUNG` nennt seit dem Entscheid des Orchestrators vom
    03.12.2026 `PURGE=1` für die Deinstallation und danach den Weg von Hand (Nachtrag „Entfernen und `PURGE=1`“, Punkt 9). alt: „Dazu
    (hergeleitet, nicht gemessen): Nach `msiexec /x` ohne `PURGE` ist das Produkt entfernt, und `msiexec /x <Paket> PURGE=1`, den der
    Satz in `EBENE_MELDUNG` nennt, findet kein installiertes Produkt und ruft keine Aktion; dann bleibt nur das Entfernen von Hand.“
46. **Token der deferred Custom Action unter `msiexec` ungemessen (Nachtrag 03.12.2026), offen.** Gemessen sind das Löschen als
    `SYSTEM` und das Token von `SYSTEM` aus einer geplanten Aufgabe, nicht das Token einer deferred Custom Action ohne Impersonation
    unter `msiexec`. Entscheid des Orchestrators, 03.12.2026: Vor jeder MSI an Dritte steht ein Pflichtblock mit einer echten MSI:
    Installation, Rollback mit erzwungenem Abbruch, `msiexec /x` und `msiexec /x <msi> PURGE=1` von der Kommandozeile als
    Administrator. Dieser Block steht vor der Signatur der MSI (OPEN 2). Fehlen der Aktion die Rechte `SeBackupPrivilege` und
    `SeRestorePrivilege`, scheitert das Öffnen vor dem ersten Löschen (fail closed); eine Teil-Löschung entsteht nicht.

50. **`werkbank-kern --version` unter Windows (Nachtrag 03.12.2026), entschieden (a) und gebaut.** Gebaut: `wb-dienst --version`
    gibt genau eine Zeile `wb-dienst <fassung>` auf stdout aus, rc 0 (Vertrag `dienst`, Abschnitt 2; Tests in
    `rust/crates/dienst/tests/fassung.rs`); unter Windows ist der Aufruf nicht gemessen, das misst der Block der echten MSI (OPEN 46)
    mit AT-4 und AT-13. alt: „entschieden (a); der Bau von `--version` steht aus.“
    Entscheid des Orchestrators, 03.12.2026: „F1 (OPEN 50): (a). Unter Windows steht werkbank-kern in AT-4 und AT-13 fuer
    bin\wb-dienst.exe, die Positivliste bleibt. Keine Umbenennung.“ Den Aufruf `wb-dienst --version` baut das Crate `dienst`
    (`dienst::programm`, Vorschlag (b) unten: genau ein Argument `--version`, rc 0, eine Zeile auf stdout mit der Fassung des Crates
    nach OPEN 52 (a)); bis er gebaut ist, sind AT-4 und AT-13 in diesem Teil nicht ausführbar. alt: „offen“. Lage und Vorschlag vor
    dem Entscheid: Entscheid des Orchestrators, 03.12.2026: kein
    Sammelprogramm `wb`; AT-4 und AT-13 rufen `werkbank-kern --version`. Lage (aus dem Code gelesen, nicht ausgeführt): `werkbank-kern`
    ist der Name, unter dem das deb den Kern-Dienst `wb-dienst` (Crate `dienst`) nach `/usr/lib/werkbank/werkbank-kern` legt. Das
    Windows-Paket liefert denselben Dienst als `bin/wb-dienst.exe` (Zeile `programm bin/wb-dienst.exe bin:dienst:wb-dienst` in
    `rust/paket/windows-x64/lieferumfang.txt`); eine Datei `werkbank-kern.exe` hat die Positivliste nicht. `wb-dienst` kennt kein
    `--version`: `dienst::programm` in `rust/crates/dienst/src/lib.rs` nimmt `--starter` (Windows), `--exec` (Unix) und `--kind`
    (nur Testbau) an und liest jedes andere einzelne Argument als Startdatei. `wb-dienst --version` sucht also eine Startdatei namens
    `--version` und endet mit einem Startfehler, nicht mit rc 0. Vorschlag: (a) In AT-4 und AT-13 steht `werkbank-kern` unter Windows
    für `bin\wb-dienst.exe`; die Positivliste bleibt. Alternative: die Zeile `programm bin/werkbank-kern.exe bin:dienst:wb-dienst`
    statt `bin/wb-dienst.exe`; das berührt den Schlüssel `wb-dienst.exe` in `localdumps.txt`, die Startprüfung und AT-14 und braucht
    einen eigenen Entscheid. (b) the maintainers baut in
    `dienst::programm` den Aufruf `--version` als ersten Fall nach der Härtung der DLL-Suche: genau ein Argument `--version`, rc 0,
    eine Zeile auf stdout, ohne Startdatei, ohne Socket und ohne Kind; die Fassung nach OPEN 52.

51. **Unterbefehle für Hooks und Brain in AT-4 (Nachtrag 03.12.2026), entschieden; Brain gemessen am 04.12.2026, Hooks gebaut,
    Messung in der VM offen** (alt: „…, Hooks offen“; davor: „entschieden; Messung und Hooks offen“). Entscheid des
    Orchestrators, 03.12.2026: „Brain prueft AT-4 ueber rangkern.exe, Messung im naechsten VM-Block. Der Teil Hooks wird nicht
    gestrichen: er bleibt in AT-4 als ausstehend (OPEN 51), zaehlt nicht als bestanden und bleibt rot, bis ein Hook-Programm im
    Paket liegt.“ Der Aufruf für Brain ist gemessen im Abnahmeblock des Pilots am 04.12.2026 in der Windows-VM: `rangkern.exe search
    <vault> probe -k 1 --today 2026-12-03` über einen Test-Vault mit einer Notiz (Titel `probe`, ein Satz mit dem Wort `probe`);
    bestanden bei rc 0 und mindestens einem Treffer in der Ausgabe (`"hits":[{`); Ergebnis rc 0 mit einem
    Treffer, dazu `rangkern.exe --licenses` und `rangkern.exe tokens werkbank` je rc 0. Offen bleibt ein Hook-Programm im Paket. alt:
    „Offen bleiben der genaue Aufruf von `rangkern.exe` (nach der Messung unter Windows) und ein Hook-Programm im Paket.“
    Das Hook-Programm legt der Vertrag `gate` fest (`rust/spec/gate/README.md`): das Programm `wb-gate` aus dem Crate `gate`
    (Entscheid des Orchestrators, 04.12.2026), mit dem Vorschlag für den Teil Hooks von AT-4 in dessen Abschnitt 13. Mit dem Bau (G2)
    liegt das Programm in beiden Positivlisten (`programm usr/lib/werkbank/werkbank-gate bin:gate:wb-gate`,
    `programm bin/wb-gate.exe bin:gate:wb-gate`), und die Zeile AT-4 nennt den Teil Hooks nach Abschnitt 13 des Vertrags `gate`.
    Offen bleibt nur die Messung in der VM; bis dahin zählt der Teil Hooks nicht als bestanden. alt: „Der Teil Hooks bleibt rot, bis das
    Programm im Paket liegt; die Zeilen der Positivliste und die neue Zeile AT-4 folgen mit dem Bau.“
    alt: „offen“. Lage und Vorschlag vor dem Entscheid: AT-4 verlangt je einen Unterbefehl für Hooks und
    Brain. `wb` trägt sie nicht (kein Sammelprogramm). Lage der gelieferten Programme (aus dem Code gelesen): Für Brain liegt
    `bin/rangkern.exe` im Paket (Zeile `programm bin/rangkern.exe bin:rangkern:rangkern`); `rangkern` ist der Rangkern von
    `brain search` und gibt jedes Ergebnis als JSON-Zeile aus. Ob er unter Windows ohne Sitzung eine Suche über einen Vault ausführt, ist
    nicht gemessen. Für Hooks hat kein Programm der Positivliste einen Unterbefehl; die Treffer für „hook“ in den Crates des Pakets
    betreffen nur Signale und den Panik-Hook. Vorschlag: Brain prüft AT-4 mit einem Aufruf von `rangkern.exe` über einen kleinen
    Test-Vault mit rc 0 (Aufruf festlegen, sobald `rangkern` unter Windows gemessen ist). Für Hooks entscheidet das Projekt, welches
    gelieferte Programm die Hooks ausführt; bis dahin ist dieser Teil von AT-4 nicht ausführbar und zählt rot, nicht grün.

52. **Fassung von `werkbank-kern --version` (Nachtrag 03.12.2026), entschieden (a); ersetzt Offen c) des Abschnitts „Das Programm
    wb unter Windows“.** Entscheid des Orchestrators, 03.12.2026: „F2 (OPEN 52): (a). --version nennt die Fassung des Crates dienst;
    sie ist gleich der Fassung des Pakets; bau.py msi endet rot bei Abweichung (mit Test in test_bau.py).“ Gebaut: `bau.py msi` liest
    die Fassung aus `crates/dienst/Cargo.toml` (bei `version.workspace = true` aus `[workspace.package]`) und endet als erste Prüfung,
    vor dem Merge Module und vor WiX, mit 65 und `paket.version_dienst`, wenn `--version` abweicht oder die Fassung nicht lesbar ist
    (`dienst_fassung`, `dienst_fassung_pruefen`; Fälle `test_the_version_of_the_crate_dienst_is_read_from_the_crate_or_the_workspace`,
    `test_a_version_of_the_crate_dienst_that_is_missing_or_other_is_red`,
    `test_msi_with_a_version_other_than_the_crate_dienst_ends_65_before_anything_else` in `rust/paket/test_bau.py`). Die Ausgabe von
    `--version` selbst gehört zu OPEN 50. alt: „offen“; der Satz „Kein Tor in `bau.py` vergleicht die beiden.“ unten beschreibt den
    Stand vor dem Entscheid. Lage und Vorschlag vor dem Entscheid: AT-13 verlangt die Fassung des Pakets. Lage: Die Fassung des Pakets kommt allein aus `bau.py --version A.B.C`; sie
    steht in `ProductVersion` der MSI (`wxs_text`; Code `msi_version` im Tor der MSI) und im `manifest.json` des Produktordners. Die Crates tragen ihre
    eigene Fassung (`dienst` und `werkbank-pruefen` heute `0.1.0`); ein Programm kennt sie nur über `env!("CARGO_PKG_VERSION")`.
    Kein Tor in `bau.py` vergleicht die beiden. Vorschlag, eine von zwei Wegen: (a) eine Fassung für alles: die Fassung des Pakets ist
    die Fassung des Crates `dienst`, und `bau.py msi` endet rot, wenn `--version` davon abweicht; `werkbank-kern --version` gibt dann
    `env!("CARGO_PKG_VERSION")` aus. (b) Die Fassung zur Laufzeit: `werkbank-kern --version` liest `version` aus `manifest.json` neben
    `bin\` und endet rot, wenn die Datei fehlt. Empfehlung (hergeleitet): (a), weil die Ausgabe dann ohne Dateizugriff stimmt und ein
    Bau mit falscher Fassung schon vor der MSI scheitert.

53. **C-Laufzeit ohne Merge Module (Nachtrag 04.12.2026), offen; nach dem Pilot.** Entscheid des Orchestrators, 04.12.2026: Für den
    Pilot bleibt das Merge Module mit dem späten Entfernen beim Upgrade (Teil B1b, „Upgrade entfernt das alte Produkt zuletzt“). Danach
    ist der Kandidat, die C-Laufzeit statisch zu linken (`+crt-static` für msvc) und das Merge Module zu streichen. Gründe: kein Eintrag
    im Systemordner und keine geteilte Zählung mit anderen Produkten, und Microsoft führt das Merge Module nur noch als Altweg (hergeleitet). Folgen,
    zu messen und zu entscheiden: der Bau aller Programme, `merge-module.txt`, `bau.py crt`, die Drittkomponenten und ihre Bedingungen.
    Ein Bootstrapper mit `vc_redist` ist verworfen (Entscheid des Orchestrators, 04.12.2026).
54. **Verzeichnis der Crates eigener Programme (Nachtrag 05.12.2026), offen; Pflicht vor der ersten Auslieferung an die Firma
    (Pilot), für Windows und Linux.** Entscheid des Orchestrators, 05.12.2026: MIT und Apache-2.0 verlangen den Lizenztext im Paket.
    `fremd-verzeichnis.txt` und `fremd-crates.txt` führen nur gelieferte Fremdprogramme (Bun); für die Crates, die in eigene Programme
    gelinkt sind, steht heute nur die Stückliste `lizenzen/sbom.cdx.json` (Abschnitt „Rust-Bibliotheken in den Programmen von Werkbank“
    in `drittkomponenten.txt`), ohne Lizenztexte. Zu bauen nach dem nächsten Windows-Test in der VM, auf dem Tor `notices` aufbauend und mit vorhandenen
    Werkzeugen (`cargo metadata`, `cargo-deny`): ein Prüfer, der rot wird, wenn ein gelinktes Crate ohne Lizenztext im Paket fehlt.
    Erster Fall: OpenSSL 3.6.3 aus `openssl-src` 300.6.1+3.6.3, statisch in `modellweg.exe` (nur Windows gnu), steht mit seinen
    Texten unter `lizenzen/openssl/` und mit einem Eintrag in `drittkomponenten.txt` (Entscheid des Orchestrators, 05.12.2026).
55. **Update-Pfad der Leserliste von `halter\` und `halter.json` (Nachtrag 08.12.2026), offen; Pflicht vor der ersten Auslieferung
    außerhalb der VM.** Kandidat: Setzer am Griff mit Prüfung der alten Liste (plattform oder winsys). Bis dahin endet ein Upgrade
    über eine Installation mit der alten Liste bei `--einrichten` mit 71 (fail closed). Vertrag `modellweg`, OPEN 55.

56. **Geliefertes `rg.exe` (Nachtrag 10.12.2026), offen.** (a) Restrisiko der Ausnahme vom Ladeflag (Abschnitt „Geliefertes
    Suchprogramm ripgrep (Windows)“): ein späteres `LoadLibrary` von `rg.exe` mit bloßem Namen für eine DLL, die es in System32 nicht gibt,
    sucht auch im aktuellen Ordner des Agenten. Nicht an `rg.exe` gemessen; der Fall in der Windows-VM (Prozessmonitor oder gepflanzte DLL im
    Arbeitsordner) steht als Außentest in der Windows-VM aus (Entscheid des Orchestrators, 10.12.2026). (b) `rg.exe` enthält statisch gebundenen Code
    der C-Laufzeit von Microsoft, gebunden vom Projekt ripgrep. Die Verteilerliste von Visual Studio 2022 nennt keine statische Bibliothek
    (Abschnitt „Lizenzen der Werkzeuge des Kreuzbaus“); das Muster des Merge Modules passt darum nicht. Der Eintrag in `drittkomponenten.txt`
    verweist auf die Bedingungen von Microsoft; ob das genügt, ist nicht geprüft (kein Rechtsgutachten).
57. **Block `env` der Windows-Vorlage für copilot (Nachtrag 10.12.2026), offen.** Die Linux-Vorlage trägt je Hook einen Block `env`
    (Vertrag `gate`, Abschnitt 10); die Windows-Vorlage `rust/paket/windows-x64/copilot-policy-wb-gate.json` trägt keinen, weil copilot
    unter Windows noch keine Startform hat. Vorschlag, wenn sie kommt: `PATH` auf `C:\Windows\System32;C:\Windows` und `PATHEXT` auf
    `.COM;.EXE` festlegen. Grund (hergeleitet, nicht gemessen): Unter Windows gibt es kein `LD_PRELOAD`; `wb-gate.exe` lädt DLLs dank
    `DependentLoadFlags` 0x800 nur aus System32 (Abschnitt „Kreuzbau für msvc und C-Laufzeit“), `PATH` wirkt also erst, wenn das Gate ein
    Programm mit bloßem Namen startet. Zu messen dann: ob `env` aus den Einstellungen des Agenten den Hook unter Windows erreicht und ob der
    eigene Block davor gilt, wie unter Linux.
58. **Warnung beim Start von pi (Nachtrag 10.12.2026), geschlossen am 15.12.2026; Empfänger `lauf`.** Der Start von pi liest
    `node-mindest.txt` und warnt unter der Mindestfassung auf stderr (Abschnitt „Mindestfassung von Node“, PG-3): `crates/lauf/src/ablauf.rs`
    ruft `node_mindest::hinweis`, das Modul ist `crates/lauf/src/node_mindest.rs`. Form und Pfad: `/usr/share/werkbank/node-mindest.txt`,
    Zeilen `<linie> <linie>.<minor>.<patch>`. alt: „offen. Heute warnt nur `postinst`; der Code von `lauf` liest die Datei nicht.“
59. **PATH für `rg.exe` (Nachtrag 10.12.2026), offen; Empfänger `lauf`.** Der Startablauf soll `lib\rg\` vorn in den PATH des
    Einschlusses unter Windows setzen (Abschnitt „Geliefertes Suchprogramm ripgrep (Windows)“). Bis dahin liefert das Paket `rg.exe`
    ungenutzt aus.
60. **Messprogramm der Konfigorte von copilot (Nachtrag 10.12.2026), offen bis zum Merge des Zweigs der Konfigorte.** Der Block `env`
    der Linux-Vorlage (Vertrag `gate`, Abschnitt 10) und `test_bau.py` stützen sich auf die Fälle `heim-env-exec`,
    `heim-env-exec-preload` und `heim-env-exec-schicht` von `rust/spec/start/konfigorte-copilot.py`. Dieses Programm liegt noch nicht in
    diesem Baum; bis zu seinem Merge ist die Messung hier nicht nachvollziehbar.
61. **Rückweg beim Update (Nachtrag 16.12.2026), offen.** (a) Geschlossen: Der Entwurf ist freigegeben (Entscheid des Orchestrators,
    16.12.2026, mit dem Anhalten der Dienste vor der zweiten Prüfung und den Codes 15 und 16); gebaut sind `rust/paket/rueckweg.py` und
    `rust/paket/rueckweg/`. Der Bau ändert `bau.py` und `test_bau.py` nicht. alt: „Freigabe des Entwurfs […] durch den Orchestrator;
    erst danach entsteht `rust/paket/rueckweg.py`.“ (b) Prüfung im Paket statt daneben: im `preinst` des deb von C und als Aktion der
    MSI vor `InstallFiles`. **Risiko heute: Der Handweg umgeht die Prüfung.** Wer das Paket des Bündels allein mit `msiexec` oder
    `apt-get` einspielt, prüft keine Datei. Vorteil im Paket: Die Prüfung gilt auf jedem Weg. Nachteil: C ist dann nicht mehr der Stand
    von A plus Fassung, und unter Windows braucht es eine Änderung der MSI des alten Stands. Vorschlag: zuerst daneben, die Prüfung im
    Paket erst für Fassungen nach diesem Abschnitt. (c) Wer den Tag `v<C>` setzt und wo die vergebenen Rückwegnummern stehen; Vorschlag:
    wer das Bündel ablegt. (d) Geschlossen für die Zustandsdatei je Sitzung (Entscheid des Orchestrators, 16.12.2026; Form `entwurf`,
    Leser `rust/crates/dienst/src/dienst/entwurf/zustand.rs:56`). alt: „Den Leser der Zustandsdatei je Sitzung aus dem Code belegen
    und in `formen.txt` eintragen; bis dahin ist jeder Bau rot.“ Offen bleibt: Ein Ordner aus `lauf.entwurf`, der nicht `entwurf`
    heißt oder außerhalb der Datenwurzeln liegt, wird nicht gefunden, denn die Startdatei des Dienstes ist keine langlebige Datei; und
    ob ein Leser eine alte Zielliste beim Start liest. (j) Geschlossen (Entscheid des Orchestrators, 16.12.2026): Fehlt die eine
    Leserdatei einer Form bei A ganz, gilt die Form als „bei A unbekannt“ (Abschnitt „Langlebige Dateiformen, Leser und Absage“, Fall
    RW-B12). alt: „Ein alter Stand vor dem Nachtrag 08.12.2026 hat `zustand.rs` nicht; dann ist sein Bau rot
    (`rueckweg.leser_unbekannt entwurf`), obwohl er die Datei gar nicht liest. Ob ein fehlender Leser bei A als „liest die Datei nicht“
    gelten darf, entscheidet der Orchestrator; heute bleibt es fail closed.“ Die Arbeitskopie der Einstellungen findet das Programm über den Schlüssel `einstellungen` von `lauf.json`; ob es je
    Plattform weitere Orte gibt, ist nicht geprüft. (e) `rueckweg.ps1` ist ein Skript neben der MSI, nicht in ihr (AT-8 bleibt gültig);
    es ist unsigniert wie die MSI (OPEN 2), darum `-ExecutionPolicy Bypass`. Unter Windows PowerShell 5.1 und mit echten Diensten misst
    erst die VM das Programm. (f) Ein Rückweg kann einen Sicherheitsfix von B zurücknehmen. Eine Mindestfassung nach OPEN 38 hält C nicht
    auf, denn C hat eine höhere Nummer; ob der Bau dafür eine Bestätigung der IT verlangt, entscheidet der Orchestrator. (g) Ubuntu: Das
    Prüfprogramm braucht `python3`; fehlt es, endet es mit 127 ohne Änderung. (h) `msiexec` 3010 (Neustart nötig) gilt heute als
    gescheitert (20); ob es als Erfolg mit Hinweis gelten soll, ist offen. (i) Die Fälle von `test_rueckweg.py` laufen noch nicht im Tor
    `paket` von `rust/gates.sh`; die Zeile dort folgt nach dem Zug, der `gates.sh` gerade ändert.
62. **Hook `pre-push` (Nachtrag 15.12.2026), offen; Empfänger `export-tor`, `start` und Einschluss.** (a) `wb-export-tor` soll für die
    Prüfung des ersten `ssh` in `PATH` die Variable `WB_PUSH_PATH` lesen und ohne sie das Ziel als nicht abbildbar nehmen (Abschnitt „Hook
    `pre-push` und `wb-export-tor`“). Bis dahin prüft es das feste `PATH`. (b) Abschnitt 13.3 des Vertrags `export-tor` soll den festen
    Ort und das feste `PATH` nennen. (c) `git_befehl` soll `GIT_EXEC_PATH` entfernen. (d) Wer den Hookordner einer Sitzung anlegt und die
    Vorlage hineinkopiert, legt der Vertrag `start` fest (Annahme T1 des Vertrags `export-tor`). (e) Der Einschluss muss
    `/usr/lib/werkbank/wb-export-tor` und `/bin/sh` für den Hook ausführen lassen.
63. **Hook `pre-push` unter Windows (Nachtrag 15.12.2026), offen bis zum VM-Fall 12.** Gemessen werden sollen: ob git für Windows
    `pre-push` aus `core.hooksPath` startet und den rc weitergibt, die Pfadform des Programms (Vorschlag
    `/c/Program Files/agent-workbench/bin/wb-export-tor.exe`) und ein festes `PATH`, in dem `wb-export-tor.exe` ein git findet (Vorschlag
    `/mingw64/bin:/usr/bin:/c/Windows/System32`). Erst danach kommen `bin/wb-export-tor.exe` und `lib/hook/pre-push` in die Positivliste
    des Windows-Pakets.
64. **Hookordner des Ausfuhrtors (Nachtrag 16.12.2026), offen; Empfänger Referenz des Vertrags, Befehl `wb vorgabe`, Anleitung und
    VM-Messung.** (a) `referenz.laufkonfig`, die Fälle `laufkonfig-*` und `referenz.STEUER_ABHAENGIGKEITEN` sollen `ausfuhrtor` und
    `git` kennen; bis dahin prüft `test_bau.py` beides getrennt. (b) Der erhöhte Befehl `wb vorgabe setzen zielrepo <konto> <url>` schreibt
    `optionen.json` (Abschnitt „Hookordner des Ausfuhrtors“); bis er gemergt ist, lehnt der Hook jeden Push der Person ab. Später kommen
    die Zielrepos aus der Firmenvorgabe. (c) Die Anleitung soll sagen, dass ein umgestelltes Repo nach `apt purge` ohne Hook pusht.
    (d) Die Messungen M1 bis M7 des Abschnitts in einer Wegwerf-VM Ubuntu 26.04. (e) Ob der Einschluss den Hookordner sieht, ist für die
    Grenze ohne Belang: Hooks im Repo des Agenten sind nur Hinweise, die Grenze ist der Push der Person (Vertrag `start`).

## Quellen für Lizenz- und Formatfragen (Stand 20.11.2026)

Die Quellen zur Wahl der WiX-Fassung (selbst geladen, mit Datum) stehen im Abschnitt „Entscheidung zu WiX“. Die folgenden Seiten stammen aus der ersten Recherche und wurden dort nur über eine Suche gesehen:

- WiX und OSMF: [About the WiX Toolset](https://docs.firegiant.com/wix/), [Open Source Maintenance Fee](https://docs.firegiant.com/wix/osmf/), [WiX v6.0.0 available](https://www.firegiant.com/blog/2025/4/7/wix-v600-available/).
- MSIX und Dienste: [desktop6:Service](https://learn.microsoft.com/en-us/uwp/schemas/appxpackage/uapmanifestschema/element-desktop6-service), [Convert an installer that includes services](https://learn.microsoft.com/en-us/windows/msix/packaging-tool/convert-an-installer-with-services), [Restricted Capabilities (Revenera)](https://docs.revenera.com/installshield/helplibrary/IHelpRestricted_Capabilities.htm).

<!-- vom Bauvorgang angefuegt -->
> Hinweis: Dieser Text nennt Werkzeuge, die in diesem Klon nicht liegen: `agent-workbench` `brain` `pi` `wb-hub` `wb-stelle`.
> Sie gehoeren zum Setup der Maschine, aus der dieser Baum stammt; hier fehlen
> sie mit Absicht. Wer sie braucht, schreibt sich seine eigenen.
> *Named here, not shipped here.*
