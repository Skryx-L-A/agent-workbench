# Vertrag Sicherung und Wiederherstellung (Fassung 1, Entwurf)

Stand 17.12.2026. Entwurf, nicht gebaut. Der Vertrag steht vor dem Code; den Bau beschreibt Abschnitt 17.

Er setzt die Anforderungen A19, A140 und A151 um. Er übernimmt die Schnittstelle und die Zusagen S1 bis S6 aus
`rust/spec/paket/README.md`, Abschnitt „Gemeinsam: Sicherung und Wiederherstellung (A19)“, und präzisiert sie. Wo dieser
Vertrag und jener Abschnitt sich unterscheiden, gilt dieser Vertrag. Er schließt OPEN 13 des Paketvertrags (Entscheid 2).

Dateien dieses Ordners:

| Datei | Inhalt |
|---|---|
| `README.md` | dieser Vertrag |
| `bau-faelle.py` | baut `faelle/` und `codes.json` reproduzierbar, nur Standardbibliothek, kein Netz, kein Zufall |
| `codes.json` | die Codes aus Abschnitt 13 mit Exitcode, fester Zeile und Stufe |
| `faelle/*.json` | die sichtbaren Fälle (Abschnitt 15) |

## 1. Zweck und Grenze

Die Werkbank sichert ihren Betrieb mit einem Befehl und stellt ihn geprüft wieder her. Eine Wiederherstellung geht immer
zuerst in ein leeres, getrenntes Prüfziel. Erst wenn jede Prüfstufe dort grün ist, ersetzt sie den Stand des Betriebs.
Besteht eine Stufe nicht, bleibt der Betrieb byteweise unverändert.

Nicht in diesem Vertrag: Sicherung von Arbeitsordnern der Agenten und von Repos, ein eigener Netzclient, ein Cloud-Ziel,
macOS (Nachtrag später, OPEN 1), eine Sicherung, die einzelne Personen auswählt.

## 2. Entscheide des Orchestrators, 17.12.2026

1. **Verschlüsselung:** XChaCha20-Poly1305 (Crate `chacha20poly1305`, RustCrypto). Je Sicherung eine 24-Byte-Nonce aus dem
   Zufall des Systems. Das Manifest ist mitauthentisiert; es gibt kein unverschlüsseltes, ungeprüftes Manifest. Kein eigenes
   `unsafe`.
2. **Halter:** Das Geheimnisfach des Halters kommt verschlüsselt in die Sicherung. Das schließt OPEN 13 des Paketvertrags.
3. **Ziel:** In Fassung 1 ist das Ziel nur ein Pfad: lokal, ein eingehängtes Laufwerk oder ein UNC-Pfad. Es gibt keinen
   eigenen Netzclient und damit keinen Weg zu einem Cloud-Dienst.
4. **Schlüssel:** unter Linux `/etc/werkbank/sicherung/schluessel` (root, 0600, Ordner 0700), unter Windows
   `%ProgramData%\agent-workbench\sicherung\schluessel` (nur `SYSTEM` und Administratoren). Ein Befehl gibt den Schlüssel auf
   ein getrenntes Medium aus. Der Schlüssel liegt nie in der Sicherung, und kein Agentenlauf erreicht ihn. Eine
   Wiederherstellung auf einem frischen Rechner nimmt den Schlüssel aus einer genannten Datei.
5. **30 Tage:** Eine Sicherung mit `zuordnung.json` oder `schluessel.json` (Vertrag `personenbezug`, Abschnitt 4a) wird nach
   höchstens 30 Tagen ganz gelöscht. Die Anleitung nennt das.
6. **Umfang:** die Systemebene (Firmenvorgabe, Stelle mit Protokoll, Freigabe-Anker, Halter verschlüsselt) und die
   Datenordner je Person (Wissen, Einstellungen, Gespräche). Keine Arbeitsordner, keine Repos. Die Positivliste je System
   steht in Abschnitt 7; ihre Orte stammen aus den Verträgen `paket`, `dienst`, `halter`, `stelle` und `freigabe-anker`. Ein
   Ort, den diese Verträge nicht nennen, ist OPEN.

## 2a. Entscheide vom 17.12.2026 nach dem ersten Entwurf

- **a. Ketten (Entscheid des Orchestrators).** Die Präfix-Regel aus Abschnitt 10.3 gilt. Zusatz: Ist die Kette des Betriebs selbst gebrochen,
  ersetzt die Kette der Sicherung sie. Die gebrochene Kette wird nie gelöscht, sondern in einen Quarantäneordner verschoben.
  Die Löschmarken (`person.geloescht`) aus dem lesbaren Teil der gebrochenen Kette gelten weiter; der Abgleich läuft auch über
  sie. Eine Wiederherstellung holt nie eine gelöschte Person zurück. Zwei gültige, auseinanderlaufende Ketten: `sich.kette`.
- **b. Anker (Entscheid des Orchestrators).** Der Freigabeschlüssel des Ankers bleibt draußen; nur `stamm.json` und das Protokoll kommen hinein.
- **c. `modellweg.schluessel` (Entscheid des Orchestrators).** Er bleibt draußen und wird nach der Wiederherstellung neu gesetzt.
- **d. Größe (Entscheid des Orchestrators).** Fassung 1 nimmt höchstens 1 GiB Klartext. Darüber endet `wb sichern` mit `sich.zu_gross`, bevor
  ein Byte ins Ziel geht; es gibt nie eine halbe Sicherung.
- **Rückspielweg A unter Windows (Entscheid des Orchestrators).** Daten der Klasse `eigen` (Dienste Stelle, Halter, Anker) legt
  `wb wiederherstellen` in einen Rückspielordner je Dienst; der Dienst übernimmt sie beim nächsten Start (Abschnitt 20). Ein Weg
  über ein Programm mit Rechten des Dienstes wird nicht gebaut.
- **Schlüssel `h1` der Stelle (Entscheid des Vertragsinhabers der Stelle).** Er bleibt draußen. Die Stelle legt ihn nach der
  Wiederherstellung neu an, wenn er fehlt; Brücke und Stelle teilen ihn neu. Grund wie bei b. Dasselbe gilt für die
  Schlüsseldateien anderer Dienste, solange kein Vertrag sagt, dass ohne sie Daten unlesbar werden.
- **Orte (Antworten der Spuren, Entscheid des Orchestrators).** Wissen liegt am Server und ist nicht Teil von `wb sichern`; der
  Index der Suche wird nie gesichert, sondern neu gebaut (A12); die Stelle unter Linux steht erst in der Liste, wenn ihr Ort
  feststeht, und eine eingerichtete Stelle ohne Ort hält `wb sichern` an (Abschnitt 7.1).

## 3. Befehle

Alle Befehle hängen am Programm `wb` (Crate `werkbank-pruefen`, neben `wb vorgabe setzen`). Unter Linux ist das
`/usr/bin/wb`, unter Windows `bin\wb.exe`.

```
wb sichern [<zielordner>]
wb wiederherstellen <datei> [--schluessel <datei>] [--pruefziel <ordner>] [--nur-pruefen]
wb wiederherstellen --zurueck
wb sicherung aufraeumen [<zielordner>]
wb sicherung schluessel anlegen
wb sicherung schluessel ausgeben <datei>
```

- **Erhöht.** Jeder Befehl verlangt erhöhte Rechte: unter Linux die effektive uid 0, unter Windows ein erhöhtes Token der
  Administratoren. Sonst endet er mit `sich.nicht_erhoeht` (77), bevor er etwas liest. Grund: Die Sicherung liest Ordner, die
  nur ihren Konten gehören (`/var/lib/werkbank/<nutzer>/` 0700, die Ablage des Halters).
- **`wb sichern`** schreibt genau eine Sicherungsdatei in den Zielordner. Ohne Argument gilt `sicherung.ziel` der
  Firmenvorgabe (Abschnitt 12); fehlt beides, endet er mit `sich.ziel_fehlt`. Danach räumt er das Ziel nach Abschnitt 11 auf.
- **`wb wiederherstellen <datei>`** prüft die Datei in Stufen im Prüfziel und ersetzt danach den Betrieb (Abschnitt 10).
  `--schluessel` nennt eine Schlüsseldatei; ohne die Option gilt der Schlüssel des Rechners. `--pruefziel` nennt das Prüfziel;
  Vorgabe siehe Abschnitt 10.1. `--nur-pruefen` läuft alle Stufen und ersetzt nichts.
- **`wb wiederherstellen --zurueck`** stellt nach einer unterbrochenen Wiederherstellung den Stand davor her (Abschnitt 10.4).
- **`wb sicherung aufraeumen`** räumt nur auf (Abschnitt 11). Ohne Argument gilt `sicherung.ziel`.
- **`wb sicherung schluessel anlegen`** legt den Schlüssel an, nur wenn er fehlt (Abschnitt 6).
- **`wb sicherung schluessel ausgeben <datei>`** schreibt die Schlüsseldatei auf ein getrenntes Medium (Abschnitt 6).
- **Keine Option schaltet eine Prüfstufe ab.** Jede Option außer den genannten ist `sich.aufruf` (64), auch `--force`,
  `--ohne-pruefung` und `--skip-verify` (Fall `a140-keine-option-ohne-pruefung`). Einen Halt nach einer Stufe gibt es nur
  in der Schnittstelle der Bibliothek für die Fälle (Abschnitt 17), nie als Option. alt: „Testoption `--halt-nach-stufe <n>`
  im Prüfbau“.
- **Ausgabe.** Erfolg: `wb sichern` schreibt den absoluten Pfad der neuen Datei als eine Zeile auf stdout. Jeder Befehl
  schreibt auf stderr am Ende genau eine Zeile mit Code und fester Zeile aus
  `codes.json`, zum Beispiel `sich.pruefsumme: Stufe 2: Die Pruefsumme der Sicherung stimmt nicht.` Die Zeilen sind ASCII. Sie
  nennen nie einen Schlüssel, ein Geheimnis oder den Inhalt einer Datei. `wb wiederherstellen` schreibt je Stufe eine Zeile
  `sich.stufe: <n> gruen` oder `sich.stufe: <n> rot`; das Aufräumen je gelöschter Datei `sich.geloescht: <name>`; die
  Quarantäne je Datei `sich.quarantaene: <name>`. alt: „je Schritt eine Zeile `sich.schritt: <name>`“.
- **Exitcodes:** `0` Erfolg, `64` Aufruf, `65` eine Prüfstufe hat abgelehnt, `66` Datei, Ziel, Prüfziel oder Schlüssel nicht
  nutzbar, `69` Betrieb läuft, `70` intern, `73` etwas besteht schon oder ist zu groß, `75` unstimmig oder unterbrochen,
  `77` nicht erhöht, `78` Einstellung ungültig. Jeder Code hat genau einen Exitcode (Abschnitt 13).

## 4. Dateiform der Sicherung (Fassung 1)

**Name:** `werkbank-<JJJJMMTT>-<hhmmss>-<8 hex>.wbs`, Zeit in UTC aus `erstellt_ms`, dazu 4 Byte Zufall in Hex. Die Datei hat
den Modus 0600 (Linux) oder die Liste `O:BAG:SYD:P(A;;FA;;;BA)(A;;FA;;;SY)` (Windows), soweit das Dateisystem des Ziels Rechte
trägt. Die Vertraulichkeit hängt nie an diesen Rechten, nur an der Verschlüsselung.

**Aufbau:** `Kopf (72 Byte) || Chiffrat (L + 16 Byte) || Prüfsumme (32 Byte)`. Die Länge der Datei ist genau `72 + L + 16 + 32`.

| Versatz | Länge | Feld | Wert |
|---|---|---|---|
| 0 | 8 | Magie | ASCII `WBSICHER` |
| 8 | 2 | Fassung | `1`, u16 big-endian |
| 10 | 1 | Verfahren | `1` = XChaCha20-Poly1305 |
| 11 | 1 | Merkmale | Bit 0: die Sicherung enthält Personenbezug (Abschnitt 11); jedes andere Bit 0 |
| 12 | 8 | `erstellt_ms` | Millisekunden seit 1970 (UTC), u64 big-endian |
| 20 | 16 | Schlüsselkennung | die ersten 16 Byte von `sha256("werkbank-sicherung-schluessel-id" \|\| 0x00 \|\| schluessel)` |
| 36 | 24 | Nonce | 24 Byte aus dem Zufall des Systems, je Sicherung neu |
| 60 | 8 | `L` | Länge des Klartexts, u64 big-endian, 4 bis 1 073 741 824 |
| 68 | 4 | reserviert | 0 |

- **Chiffrat:** `XChaCha20Poly1305::encrypt(schluessel, nonce, Payload { msg: klartext, aad: kopf })`, also Chiffrat und dahinter
  die 16 Byte der Marke von Poly1305. Der ganze Kopf ist die zusätzlich authentisierte Eingabe (AAD). Wer ein Feld des Kopfs
  ändert, bricht die Marke (Fall `kopf-stufen`, `zeit-geaendert-summe-neu`).
- **Prüfsumme:** `sha256(kopf || chiffrat)`. Sie erkennt Schaden auf dem Weg oder am Ziel ohne den Schlüssel (Stufe 2). Gegen
  Absicht schützt erst die Marke (Stufe 3).
- **Klartext:** `manifest_laenge (u32 big-endian) || manifest || daten`. `manifest` ist das Manifest aus Abschnitt 5 in der
  kanonischen Form nach RFC 8785 (UTF-8), 1 bis 16 777 216 Byte. `daten` sind die Bytes aller Einträge mit Inhalt, in der
  Reihenfolge des Manifests, ohne Trenner.
- **Grenze:** Ein Klartext über 1 073 741 824 Byte endet beim Sichern mit `sich.zu_gross` (73). Grund: Die AEAD-Funktion des
  Crates verschlüsselt den ganzen Klartext in einem Aufruf im Speicher. Eine Fassung 2 mit Abschnitten ist OPEN 2.
- **Testvektor:** `faelle/format-bekannt.json` gibt Schlüssel, Nonce, Zeit und Einträge vor und erwartet genau diese Datei
  (`datei_b64`). Das Bauskript rechnet XChaCha20-Poly1305 in reinem Python und prüft es vorher gegen die Testvektoren von
  RFC 8439 (2.5.2, 2.8.2) und draft-irtf-cfrg-xchacha-03 (2.2.1, A.3.1).

## 5. Manifest

```
{"eintraege":[…],"erstellt_ms":<ms>,"fassung":1,"personenbezug":<bool>,"produkt":"<Name und Version>","system":"linux"|"windows"}
```

Ein Eintrag ist entweder `{"art":"ordner","person":…,"pfad":…,"wurzel":…}` oder
`{"art":"datei"|"geheim"|"datenbank"|"protokoll","groesse":<n>,"person":…,"pfad":…,"sha256":"<64 hex>","wurzel":…}`.

- `wurzel` ist ein Schlüssel der Positivliste (Abschnitt 7). `person` ist bei Wurzeln `person.*` der Kontoname (Linux) oder
  die SID (Windows), sonst `null`.
- `pfad` ist relativ zum Ordner der Wurzel, mit `/` getrennt, 1 bis 4096 Byte UTF-8. Kein Teil ist leer, `.` oder `..`; kein
  Byte ist ein Steuerzeichen; unter Windows auch kein `\` und kein `:`. Der Pfad muss zum Umfang der Wurzel passen.
- `art`: `datei` (gewöhnliche Datei), `geheim` (Datei mit den Rechten eines Geheimnisses), `datenbank` (SQLite, erkannt an den
  ersten 16 Byte `SQLite format 3\0`, nicht am Namen), `protokoll` (Datei einer Kette nach Vertrag 5), `ordner` (leerer oder
  nötiger Ordner).
- Die Einträge sind nach `wurzel`, dann `person` (`null` als leerer Text), dann `pfad` bytewise sortiert. Kein Paar aus
  `wurzel`, `person` und `pfad` kommt doppelt vor.
- `erstellt_ms` gleicht dem Feld im Kopf. `personenbezug` ist `true` genau dann, wenn ein Eintrag
  `system.stelle`/`personenbezug/zuordnung.json` oder `system.stelle`/`personenbezug/schluessel.json` ist, und gleicht Bit 0
  der Merkmale.
- Die Summe aller `groesse` ist die Länge von `daten`. Jede Datei hat genau die `sha256` und `groesse` ihres Eintrags.
- Rechte stehen nicht im Manifest. Die Rechte im Prüfziel und im Betrieb kommen nur aus der Positivliste (Abschnitt 7). Grund:
  Eine Sicherung soll keine lockeren Rechte einschleusen können.

Jede Verletzung dieses Abschnitts ist Stufe 4, `sich.manifest`. Eine Sicherung ohne Manifest (`manifest_laenge` 0) auch.

## 6. Schlüssel

- **Form:** eine Zeile ASCII `wb-sicherung-schluessel-1 <64 hex klein>` mit LF, genau 91 Byte. Die 32 Byte kommen aus dem
  Zufall des Systems (`getrandom` unter Linux, `BCryptGenRandom` unter Windows).
- **Ort:** Entscheid 4. Linux: Ordner `/etc/werkbank/sicherung/` `root:root` 0700, Datei `root:root` 0600, kein Symlink.
  Windows: Ordner und Datei mit der geschützten Liste `O:BAG:SYD:P(A;OICI;FA;;;BA)(A;OICI;FA;;;SY)`, gebaut und zurückgelesen in
  `winsys`. Eine andere Form, ein anderer Modus, ein anderer Eigentümer oder eine andere Liste ist `sich.schluessel_form`; der
  Befehl benutzt die Datei dann nicht.
- **Anlegen:** `wb sicherung schluessel anlegen` legt Ordner und Datei an (`O_CREAT|O_EXCL|O_NOFOLLOW`, `fsync` auf Datei und
  Ordner). Besteht die Datei, endet er mit `sich.schluessel_besteht` (73) und ändert nichts. Kein anderer Befehl legt einen
  Schlüssel an; `wb sichern` ohne Schlüssel endet mit `sich.schluessel_fehlt` (66). Grund: Ein still neu angelegter Schlüssel
  machte alle älteren Sicherungen unlesbar.
- **Ausgeben:** `wb sicherung schluessel ausgeben <datei>` schreibt die Schlüsseldatei byte-gleich nach `<datei>`
  (`O_CREAT|O_EXCL`, Modus 0600). Besteht `<datei>`, endet er mit `sich.ausgabe_besteht` (73). Liegt `<datei>` im eingestellten
  Ziel der Sicherung, im Prüfziel, im Betrieb oder in einem Bereich der Agenten (Abschnitt 9, Schritt 2), endet er mit
  `sich.ausgabe_verboten` (64). Die Anleitung sagt: Das Medium kommt danach getrennt von den Sicherungen unter Verschluss.
  Der Schlüssel geht nie auf stdout, nie auf stderr und nie in ein Protokoll.
- **Wiederherstellen auf einem frischen Rechner:** `--schluessel <datei>` mit der ausgegebenen Datei. Hat der Rechner danach
  keinen eigenen Schlüssel, legt eine erfolgreiche Wiederherstellung (nicht `--nur-pruefen`) die Datei an den Ort aus
  Entscheid 4. Einen vorhandenen Schlüssel überschreibt sie nie.
- **Nie in der Sicherung:** Die Positivliste enthält den Ordner des Schlüssels nicht, und Abschnitt 9, Schritt 2 sperrt ihn als
  Ziel. Der Bau prüft nach dem Versiegeln, dass weder die 32 Byte noch ihr Hex in der Datei stehen; ein Fund ist `sich.intern`.

## 7. Umfang: Positivliste je System

Nur was in dieser Liste steht, kommt in die Sicherung (S2). Fehlt ein Ort der Liste, fehlt sein Eintrag ohne Fehler. Ein Symlink
kommt nie hinein und wird nie verfolgt. Ein Gerät, eine Pipe und ein Socket kommen nie hinein. alt: „Ein Eintrag „wenn
vorhanden“ fehlt ohne Fehler, wenn sein Ort fehlt.“ Grund der Änderung: Jede Zeile der Liste ist in einer frischen Installation
noch leer; eine Pflichtzeile hielte die erste Sicherung an.

Die Liste folgt den Antworten der Spuren zu den Orten (Entscheide vom 17.12.2026, Abschnitt 2a). Die Rechteklasse jeder Zeile
kommt aus ihrem Quellvertrag; unter Windows ist sie eine der Klassen von `winsys` (`verwaltet`, `eigen`, `protokoll`) oder
`person` (Datei im Profil der Person).

### 7.1 Linux

| Wurzel | Ordner | Umfang | Art | Rechte im Betrieb und im Prüfziel | Quelle |
|---|---|---|---|---|---|
| `system.firmenvorgabe` | `/etc/werkbank/vorgabe/` | `firmenvorgabe.json` | datei | `werkbank-vorgabe:werkbank-vorgabe`, Datei 0644, Ordner 0755 | Vertrag `regelebenen`, 15.12.4 |
| `system.routen` | `/etc/werkbank/` | `vorgabe.json` | datei | `root:root` 0644 | Vertrag `einstellungen`, Vorgabe der Routen |
| `system.halter_konfig` | `/etc/werkbank/` | `halter.json` | datei | `root:root` 0644 | Paketvertrag, Teil A |
| `system.halter_geheim` | `/var/lib/wb-halter/geheim/` | alles darunter | geheim | `wb-halter:wb-halter`, Ordner 0700, Datei 0600 | Paketvertrag, Einheit `wb-halter.service` (Schritt II) |
| `system.anker_stamm` | `/etc/werkbank/anker/` | `stamm.json` | datei | `root:root` 0644 | Vertrag `freigabe-anker` |
| `system.anker_protokoll` | `/var/lib/werkbank-anker/protokoll/` | alles darunter | protokoll | wie im Vertrag `freigabe-anker` (OPEN 6) | Vertrag `freigabe-anker` |
| `person.daten` | `/var/lib/werkbank/<nutzer>/` | `einstellungen.json`, `ordnermarken.json`, `dienst/bestand.json`, `protokoll/` (alles), `gespraeche/` (alles) | datei; im Ordner `protokoll/` protokoll | Eigentümer und Gruppe die Person, Ordner 0700, Dateien 0600 | Paketvertrag, „Je Nutzer“ |
| `person.halter` | `<heim>/.local/state/agent-workbench/halter/` | `geheim/` (alles), `protokoll/` (alles) | geheim; im Ordner `protokoll/` protokoll | die Person, Ordner 0700, Datei 0600 | Vertrag `halter`, 2.3 (Schritt I); Paketvertrag, Zeile `anmeldung.copilot` |

alt: Zeile `person.daten` mit `vorfuehr-vault/` (Wissen) und Zeile `person.halter_geheim` nur mit `geheim/`.

`<nutzer>` ist jeder Ordner unter `/var/lib/werkbank/`, dessen Name ein Konto in `/etc/passwd` ist und der diesem Konto gehört.
`<heim>` ist das Heim dieses Kontos aus `/etc/passwd`.

**Stelle unter Linux.** Das deb richtet in Fassung 1 keine Stelle ein. Ihr Ort steht nur in ihrer Installationskonfiguration
(Vertrag `stelle`, Abschnitt 14.1, Punkt 2), und der Paketvertrag legt ihn noch nicht fest (OPEN 3). Die Liste hat darum für
Linux keine Zeile `system.stelle`. Findet `wb sichern` eine eingerichtete Stelle, endet es mit `sich.ort_unbekannt` (78) und
schreibt nichts; es überspringt sie nie still. Eine Stelle gilt als eingerichtet, wenn eine Einheit `werkbank-stelle.service`
unter `/etc/systemd/system/`, `/usr/lib/systemd/system/` oder `/usr/lib/systemd/user/` liegt oder ein Prozess läuft, dessen
Programm `werkbank-stelle` heißt (hergeleitet; Entscheid vom 17.12.2026, Abschnitt 2a).

**Regel `.neu.`** (alle Systeme). Eine Datei, deren Name mit `.neu.` beginnt, ist halb geschrieben (schreiben, dann
umbenennen) und kommt in keinem ganzen Teil in die Sicherung. Entscheid des Orchestrators, 17.12.2026.

Nicht in der Sicherung, je mit Grund:
- `/var/lib/werkbank-agenten/` (Arbeitsordner, Entscheid 6), `/var/lib/werkbank/s/<uid>` und die übrigen Laufzeitordner
  unter `/var/lib/werkbank/` (`z/`, `l/`, `g/`, `ausfuhrtor/`, `entwurf/`, Marken), alles unter `/run`.
- `/var/lib/werkbank/<nutzer>/sitzungen/` (Ziellisten; sie bleiben im Betrieb liegen und entstehen je Sitzung neu).
- Die Inbox je Sitzung (Ordner aus `lauf.eingang` der Startdatei, darunter `<id>/<marke>`; Vertrag `dienst`, DI-R7). Grund wie bei
  den Ziellisten: Sie gehört zu einer Sitzung, die nach der Wiederherstellung nicht mehr läuft; eine zurückgespielte Nachricht
  wäre ein zweites Mal zugestellt. Die Inbox liegt in keinem Ordner der Liste; liegt sie doch darunter, nimmt die Liste sie nur
  auf, wenn ein Teil sie nennt, und keiner tut das (Entscheid des Orchestrators, 17.12.2026).
- `/var/lib/werkbank/<nutzer>/vorfuehr-vault/` (Kopie einer Vorlage des Pakets).
- `/etc/werkbank/lauf.json`, `kern.json` und `bruecke.json`: Das Paket schreibt sie bei jeder Installation neu.
- `modellweg.schluessel` und `copilot.schluessel`: Der Schlüssel wird nach der Wiederherstellung neu gesetzt (Entscheid c).
- `/var/lib/werkbank-anker/geheim/` (Freigabeschlüssel des Ankers, Entscheid b) und die Schlüsseldateien anderer Dienste
  (`schluessel_h1`, `schluessel_h1_bm`, `client_geheimnis_datei`, `ereignis_geheimnis_datei`): Der Dienst legt sie nach der
  Wiederherstellung neu an. Grund wie bei b: Wer den Schlüssel der Sicherung hat, könnte sonst Nachweise fälschen.
- `/etc/werkbank/sicherung/` (Schlüssel der Sicherung), Programme und Dateien des Pakets (die liefert das Paket).
- **Wissen:** Die Notizen liegen in Forgejo am Server, nicht am Rechner (Vertrag `braind`). Ihre Sicherung ist Sache des
  Servers und nicht Teil von `wb sichern`.
- **Index der Suche:** Die SQLite-Datenbanken des Index werden nie gesichert und nach der Wiederherstellung neu gebaut. Grund
  (A12): Eine alte Kopie könnte Text einer gelöschten Person wieder auffindbar machen.

### 7.2 Windows

`<PD>` ist `%ProgramData%\agent-workbench`, bestimmt mit `winsys::programmdaten`. `<LAD>` ist `%LOCALAPPDATA%\agent-workbench`
der Person, bestimmt aus ihrem Profil (`winsys::profil_von`).

| Wurzel | Ordner | Umfang | Art | Klasse | Quelle |
|---|---|---|---|---|---|
| `system.firmenvorgabe` | `<PD>\admin\` | `firmenvorgabe.json`, `harness.json` | datei | verwaltet, Leser `BUILTIN\Users` | Paketvertrag, Teil B, „Orte“ |
| `system.halter_konfig` | `<PD>\halter\` | `halter.json` | datei | verwaltet, Leser `NT SERVICE\wb-halter` | Vertrag `halter`, 2.2a |
| `system.halter` | `<PD>\halter\` | `geheim\` (alles, auch `<SID>\`), `protokoll\` (alles) | geheim; im Ordner `protokoll\` protokoll | eigen, Dienst `wb-halter` | Vertrag `halter`, 2.2, 9 |
| `system.stelle` | `<PD>\stelle\` | `stelle.json`, `protokoll\` (alles), `personenbezug\schluessel.json`, `personenbezug\zuordnung.json` | datei; `protokoll\` protokoll; `personenbezug\` geheim | `stelle.json` verwaltet, Leser `NT SERVICE\wb-stelle`; sonst eigen, Dienst `wb-stelle` | Vertrag `stelle`, 16.4 und 16.5 (Tabelle); Vertrag `personenbezug`, 4 |
| `system.lauf` | `<PD>\lauf\<SID>\` | `lauf.json`, `einschluss.json`, `vorgabe.json`, `kern.json` | datei | verwaltet, Leser die Person | Paketvertrag, „Laufordner einer Person“ |
| `person.protokoll` | `<PD>\protokoll\<SID>\` | alles darunter | protokoll | protokoll (`winsys::protokoll_sddl`) | Paketvertrag, „Protokoll des Kern-Dienstes unter Windows“ |
| `person.profil` | `<LAD>\` | `einstellungen.json` (hergeleitet, Paketvertrag Teil B), `fenster.json`, `gespraeche\` (alles) | datei | person | Paketvertrag, Teil B; Vertrag `dienst`, Windows |

alt: Zeilen `system.halter_geheim` und `system.halter_protokoll` getrennt, `person.lauf` statt `system.lauf`; Wissen,
Einstellungen und Gespräche je Person ohne Ort (OPEN 4).

`<SID>` ist jeder Ordner unter `lauf\` oder `protokoll\`, dessen Name die SID eines Kontos einer Person ist. Die Gespräche
nimmt die Liste aus dem Feld `lauf.gespraeche` der Startdatei `<PD>\lauf\<SID>\kern.json`; der Ort oben ist die Vorgabe dieses
Felds. Der Ordner `lauf.bestand` entfällt unter Windows.

Nicht in der Sicherung: `zuordnung.sperre`; `<LAD>\anmelden\` (Wegwerf-Heime mit Anmeldedaten); `<PD>\halter\modellwahl\`;
`<PD>\stelle\geheim\` mit `h1` (Schlüssel des Nachweises h1; Entscheid vom 17.12.2026, Abschnitt 2a); `<PD>\sicherung\`;
`%ProgramFiles%\agent-workbench\`; die Arbeitsordner der Agenten; Ziellisten (Ort unter Windows offen, OPEN 4).

### 7.3 Rechte im Prüfziel und Rückspielweg

Das Prüfziel selbst: Linux `root:root` 0700; Windows nur Administratoren und `SYSTEM` mit der Funktion aus OPEN 17 (a).
alt: „Windows die Klasse `verwaltet` mit dem Leser `SYSTEM` (`winsys::verwaltet_anlegen_mit_leser`), also nur Administratoren
und `SYSTEM`.“ Grund: `winsys` lehnt den Leser `SYSTEM` und die Administratoren dort mit `Fehler::Form` ab.

**Linux.** Jede Datei und jeder Ordner im Prüfziel trägt die Rechte der Zeile ihrer Wurzel, wie im Betrieb: Modus, Eigentümer
und Gruppe, die Konten nach Namen auf dem Zielrechner aufgelöst. Ein Geheimnis ist im Prüfziel also nie für die Person oder einen
Agenten lesbar (A140, A116).

**Windows: nicht gebaut.** Unter Windows nicht gebaut; der Befehl endet mit `sich.intern` (fail closed). Jeder Befehl außer
einem falschen Aufruf (`sich.aufruf`) endet so, bevor er etwas liest oder schreibt (Entscheid des Vertragsinhabers, 18.12.2026;
OPEN 17). Die Regeln unten gelten, sobald `winsys` die Funktionen aus OPEN 17 hat; Übernahme im Dienst (Abschnitt 20) ist davon
unabhängig gebaut.

**Windows, Zielbild (Entscheid des Orchestrators, 17.12.2026, Rückspielweg A).** Im Prüfziel tragen alle Dateien die Klasse `verwaltet` mit dem Leser
`SYSTEM`. Das ist strenger als im Betrieb und nie lockerer. Beim Ersetzen gilt je Klasse:
- `verwaltet`: `winsys::verwaltet_anlegen_mit_leser` am Ort im Betrieb mit dem Leser der Zeile, Liste zurückgelesen.
- `protokoll`: `winsys::protokoll_datei_anlegen` mit der Person der Zeile.
- `eigen` (Dienste Stelle, Halter, Anker): Ein Administrator kann eine Datei mit dem Besitzer eines Dienstes nicht anlegen.
  `wb wiederherstellen` legt diese Dateien darum in den Rückspielordner des Dienstes (Abschnitt 20). Der Dienst übernimmt sie beim
  nächsten Start selbst.
- `person` (Dateien im Profil der Person): `winsys` hat keine Klasse dafür. `wb wiederherstellen` legt diese Dateien nach allen
  Stufen in den Rückspielordner der Person (Abschnitt 20.5). Der Dienst je Person übernimmt sie beim nächsten Start selbst in
  das Profil. alt: „Bis zum Entscheid (OPEN 13) endet Stufe 7 für diese Einträge mit `sich.rechte` (fail closed).“

alt (Windows): „Jede Datei und jeder Ordner darin trägt die Rechte der Zeile ihrer Wurzel, wie im Betrieb: … Windows die Liste aus
`winsys`, am offenen Griff gesetzt und zurückgelesen.“ Grund: `winsys` setzt keine beliebige Liste; es gibt nur die Klassen.

## 8. Stimmiger Stand im laufenden Betrieb (S1)

`wb sichern` läuft bei laufendem Betrieb und liest je Datei einen in sich stimmigen Stand.

- **Kette (`protokoll`):** Die Datei wird bis zum letzten LF gelesen; eine halbe Zeile am Ende kommt nicht hinein (Fall
  `s1-halbe-zeile`). Ob die Kette gültig ist, prüft erst die Wiederherstellung (Stufe 6); eine gebrochene Kette im Betrieb
  hält die Sicherung nicht an (Entscheid a). alt: „Die gesicherten Zeilen bestehen die Kettenprüfung (`formate::kette::pruefe`);
  sonst endet `wb sichern` mit `sich.unstimmig` nach drei Versuchen.“
- **Datenbank (`datenbank`):** über die Sicherungs-API von SQLite (`rusqlite`, Merkmal `backup`, alle Seiten in einem Schritt)
  in eine temporäre Datei im Ordner des Schlüssels; danach `journal_mode=DELETE` auf der Kopie. Die Positivliste der Fassung 1
  enthält keine Datenbank (der Index ist ausgeschlossen, Abschnitt 7.1); die Regel gilt für jede Datei einer Zeile, die mit dem
  Kopf von SQLite beginnt. Nie eine Byte-Kopie einer
  Datei, in die gerade geschrieben wird. Danach `PRAGMA integrity_check` auf der Kopie; nicht `ok` ist `sich.unstimmig`.
- **Andere Dateien:** Alle Schreiber des Produkts ersetzen ihre Dateien atomar (`rename`). Der Leser öffnet die Datei, liest
  sie ganz und vergleicht Größe und Änderungszeit am offenen Griff vor und nach dem Lesen. Weichen sie ab, liest er neu,
  höchstens dreimal; danach endet er mit `sich.unstimmig` (75) und schreibt nichts ins Ziel.

## 9. Ablauf von `wb sichern`

1. Erhöhung prüfen (`sich.nicht_erhoeht`), Marke einer unterbrochenen Wiederherstellung prüfen (`sich.unterbrochen`),
   Firmenvorgabe lesen (`sich.einstellung`), Schlüssel lesen (`sich.schluessel_fehlt`, `sich.schluessel_form`), unter Linux
   eine eingerichtete Stelle ohne Ort (`sich.ort_unbekannt`, Abschnitt 7.1).
2. **Ziel prüfen.** Absoluter Pfad; Linux beginnt mit `/`, Windows mit `X:\` oder `\\server\freigabe\`. Zuerst die Sperre,
   am Text des Pfads und, wenn er besteht, am aufgelösten Pfad. Dann: Das Ziel besteht, ist ein Ordner, ist im letzten Teil kein
   Symlink und kein Junction und ist beschreibbar; sonst `sich.ziel_unbeschreibbar`. alt: erst Bestand, dann Sperre.
   **Gesperrt** (`sich.ziel_verboten`) ist ein Ziel, das gleich einem der folgenden Orte ist oder darin liegt, nach
   Auflösung aller Symlinks: jeder Ordner der Positivliste; `/var/lib/werkbank/` und `<PD>\`; der Ordner des Schlüssels; das
   Vorgabe-Prüfziel; `/var/lib/werkbank-agenten/` und jeder Arbeitsordner eines Agenten; jede Projektwurzel aus `lauf.json`
   oder `vorgabe.json` einer Person; `%LOCALAPPDATA%\agent-workbench\` jeder Person. Grund: Kein Agentenlauf darf eine
   Sicherung erreichen (A151, A03).
3. Positivliste sammeln (Abschnitt 7, 8). Klartext bauen (Abschnitt 4, 5). Über der Grenze: `sich.zu_gross`.
4. Nonce ziehen, versiegeln. In `<ziel>/.<name>.neu` schreiben (`O_CREAT|O_EXCL|O_NOFOLLOW`, 0600), `fsync`, `rename` auf
   `<name>`, `fsync` auf den Ordner.
5. **Selbstprüfung:** die geschriebene Datei neu lesen und Stufe 1 bis 4 im Speicher laufen lassen. Ein Fehler löscht die
   Datei und endet mit `sich.intern`.
6. Aufräumen nach Abschnitt 11 in diesem Ziel.
7. Pfad auf stdout, `sich.ok` auf stderr, Exit 0.

`wb sichern` schreibt nur in den Zielordner und in einen temporären Ordner, den es selbst wieder entfernt. Es schreibt nie in
den Betrieb oder den Produktordner (S6). Es öffnet keinen Socket ins Netz (Entscheid 3, Fall `a151-keine-cloud`).

## 10. Ablauf von `wb wiederherstellen`

### 10.1 Prüfziel

`--pruefziel <ordner>` nennt den Ort. Vorgabe: Linux `/var/lib/werkbank-pruefziel/`, Windows
`%ProgramData%\agent-workbench-pruefziel\`, also ein leerer Ordner neben dem Betriebsordner. Das Prüfziel ist entweder nicht
vorhanden (dann legt der Befehl es mit den Rechten aus 7.3 an) oder ein leerer Ordner ohne Symlink. Ist es nicht leer, endet
der Befehl mit `sich.pruefziel_nicht_leer` (66) und schreibt nichts (Fall `a140-pruefziel-nicht-leer`). Liegt es in einem
gesperrten Ort aus Abschnitt 9, Schritt 2 (außer dem Vorgabe-Prüfziel selbst) oder im Zielordner einer Sicherung, endet er mit
`sich.pruefziel_verboten`.

Am Ende entfernt der Befehl das Prüfziel immer, bei Erfolg und bei Ablehnung, weil es entschlüsselte Geheimnisse trägt. Er
entfernt nur, was er selbst angelegt hat. Ein vorhandener leerer Ordner bleibt leer stehen.

### 10.2 Vorher

Vor dem ersten Schreiben, in dieser Reihenfolge: Aufruf (`sich.aufruf`), Erhöhung, Marke einer unterbrochenen
Wiederherstellung, Schlüssel (aus `--schluessel` oder vom Rechner; keiner: `sich.schluessel_fehlt`), Datei lesbar
(`sich.nicht_lesbar`), ohne `--nur-pruefen` Betrieb angehalten (`sich.betrieb_laeuft`), Prüfziel (10.1).

**Betrieb läuft** heißt: unter Linux läuft ein Prozess, dessen `/proc/<pid>/exe` ein Programm des Pakets ist (außer `wb`
selbst), oder eine Einheit des Pakets ist aktiv; unter Windows ist ein Dienst `wb-*` nicht `STOPPED`, oder ein Prozess läuft aus
`%ProgramFiles%\agent-workbench\`. Der Befehl hält den Betrieb nie selbst an; die Anleitung nennt die Befehle dafür.

### 10.3 Stufen im Prüfziel

Die Stufen laufen in dieser festen Reihenfolge. Die erste rote Stufe beendet den Befehl mit Exit 65 und ihrem Code. Bis zum
Ende von Stufe 8 schreibt der Befehl nur ins Prüfziel.

| Stufe | Code | Prüfung |
|---|---|---|
| 1 | `sich.form` | Länge mindestens 72 + 4 + 16 + 32; Magie, Fassung 1, Verfahren 1, nur Bit 0 der Merkmale, reserviert 0; `L` in den Grenzen; Länge der Datei genau `72 + L + 16 + 32` |
| 2 | `sich.pruefsumme` | `sha256(kopf \|\| chiffrat)` gleich den letzten 32 Byte (Vergleich in konstanter Zeit) |
| 3 | `sich.entschluesselung` | Schlüsselkennung gleich der des Schlüssels; Öffnen mit AAD = Kopf gelingt (Marke gültig) |
| 4 | `sich.manifest` | Abschnitt 5 ganz; danach jede Datei ins Prüfziel schreiben und ihre `sha256` und `groesse` gegen den Eintrag prüfen |
| 5 | `sich.datenbank` | jede `datenbank`: öffnen nur lesend, `PRAGMA integrity_check` gibt genau eine Zeile `ok` |
| 6 | `sich.kette` | Ketten zusammenführen (unten), dann `formate::kette::pruefe` über jede Kette im Prüfziel grün |
| 7 | `sich.rechte` | Rechte nach 7.3 setzen und zurücklesen; jede Abweichung rot |
| 8 | `sich.abgleich` | Abgleich mit den Löschmarken (unten), bevor eine Zeile der Stelle entsteht |

**Ketten zusammenführen (Stufe 6).** Eine Kette wird bei einer Wiederherstellung nie gekürzt. Für jede Kettendatei der
Sicherung gilt: Fehlt sie im Betrieb, gilt die der Sicherung. Ist die Datei der Sicherung ein Byte-Präfix der Datei im Betrieb,
gilt die des Betriebs (Fall `a140-kette-betrieb-laenger`). Ist die Datei des Betriebs ein Präfix der Datei der Sicherung, gilt
die der Sicherung. Sonst ist Stufe 6 rot (Fall `a140-kette-kein-praefix`). Eine Kettendatei, die nur im Betrieb liegt, kommt
unverändert ins Prüfziel. So bleiben Zeilen nach der Sicherung erhalten, auch jede Zeile `person.geloescht`.

Eine Kette ist die Menge der Monatsdateien einer Quelle in einem Ordner mit ihrem Anker (`<quelle>-<JJJJ-MM>.jsonl`,
`<quelle>.anker.jsonl`); geprüft wird sie mit `formate::kette::pruefe_quelle` ab `NULL_HASH`. Eine Datei in einem Ordner der Art
`protokoll`, die zu keiner Quelle des Vertrags 5 gehört, ist rot. Die Regel je Kette (Entscheid a):
1. Ist die Kette des Betriebs gültig oder fehlt sie, gilt die Präfix-Regel oben je Datei. Laufen zwei gültige Ketten
   auseinander, ist Stufe 6 rot.
2. Ist die Kette des Betriebs gebrochen, gilt die Kette der Sicherung. Jede Datei dieser Quelle im Betrieb kommt beim Ersetzen
   in die Quarantäne: Linux `/var/lib/werkbank-quarantaene/<jetzt_ms>/<wurzel>/<person>/<pfad>` (`root:root`, Ordner 0700,
   Datei 0600), Windows `%ProgramData%\agent-workbench-quarantaene\…` (Klasse `verwaltet`, Leser `SYSTEM`). `<person>` ist `-`
   für eine Wurzel des Systems. Dazu kommt eine Datei `GRUND.txt` mit dem Bruch nach `pruefe_quelle` und je Datei eine Zeile
   `sich.quarantaene: <name>` auf stderr. Die Quarantäne wird nie gelöscht; das tut die IT von Hand. Die Protokollzeile dazu
   folgt mit dem Register des Vertrags 5 (OPEN 10).
3. Danach muss jede Kette im Prüfziel gültig sein; sonst ist Stufe 6 rot (Fall `a140-kette-gebrochen`).

Fälle: `a140-kette-betrieb-laenger`, `a140-kette-kein-praefix` (zwei gültige, auseinanderlaufende Ketten),
`a140-kette-betrieb-gebrochen-loeschmarke`.

**Abgleich (Stufe 8).** Liegen `personenbezug/zuordnung.json` und `schluessel.json` im Prüfziel, läuft dort der Abgleich des
Vertrags `personenbezug`, Abschnitt 6, über alle Ketten der Stelle im Prüfziel (nach Stufe 6, also mit den Löschmarken des
Betriebs) und über die Löschmarken aus jeder lesbaren Zeile einer Kette, die in die Quarantäne geht (Entscheid a). Eine
Löschmarke ist eine Zeile mit `aktionsname` `person.geloescht`, `ergebnis` `geloescht` und `loeschmarke` aus 64 Hexziffern;
eine Person geht, wenn HMAC-SHA256(Schlüssel, `"wb-person-loeschung"` LF ‖ Geheimnis) unter irgendeinem Schlüssel aus
`schluessel.json` eine solche Marke ist. `zuordnung.json` wird danach in der kanonischen Form nach RFC 8785 geschrieben. Eine nach der Sicherung gelöschte Person bleibt gelöscht (Fall `a140-loeschmarke-abgleich`). Scheitert der Abgleich,
ist Stufe 8 rot. Auf einem frischen Rechner gibt es keine neueren Löschmarken; diese Grenze nennt Vertrag `personenbezug`,
Abschnitt 4a, mit der Frist von 30 Tagen.

Mit `--nur-pruefen` endet der Befehl hier: Prüfziel entfernen, `sich.ok`, Exit 0.

### 10.4 Ersetzen

Erst nach Stufe 8 und nur ohne `--nur-pruefen`:

1. Betrieb erneut prüfen (`sich.betrieb_laeuft`, dann ohne Änderung).
2. Marke `ersetzen.laeuft` im Ordner des Schlüssels anlegen (Linux `/etc/werkbank/sicherung/`, Windows `<PD>\sicherung\`), mit
   dem Pfad des Prüfziels.
3. Zuerst die Quarantäne nach Stufe 6, Regel 2 (Kopie, nie verschoben). Dann je Wurzel und Teil des Umfangs, der in der
   Sicherung steht: den jetzigen Inhalt nach `<pruefziel>/vorher/<wurzel>/<person>/…` verschieben und den Inhalt aus dem
   Prüfziel an seinen Ort bringen (gleiches Dateisystem: `rename`; sonst Kopie, `fsync`, `rename`). Rechte wie in 7.3, am Ziel
   zurückgelesen. Ein Teil, der nicht in der Sicherung steht, bleibt im Betrieb unberührt. Unter Windows gehen Einträge der
   Klasse `eigen` in den Rückspielordner des Dienstes (Abschnitt 20) statt an ihren Ort; ihr Ort im Betrieb bleibt, bis der
   Dienst sie übernimmt.
4. Scheitert ein Schritt, bringt der Befehl `vorher/` zurück, entfernt die Marke und endet mit `sich.intern` (70). Der Betrieb
   ist dann wie vor dem Aufruf.
5. Bei Erfolg: Schlüssel nach Abschnitt 6 ablegen, falls der Rechner keinen hat; `vorher/` und Prüfziel entfernen; Marke
   entfernen; `sich.ok`, Exit 0.

Stirbt der Prozess mitten in Schritt 3, bleibt die Marke. Jeder spätere `wb sichern` und `wb wiederherstellen` endet dann mit
`sich.unterbrochen` (75), bis `wb wiederherstellen --zurueck` den Stand aus `vorher/` zurückgebracht und Prüfziel und Marke
entfernt hat.

Danach prüft die IT der Firma mit `wb pruefen` und einer Anmeldung (S5; Außentest `a19-sichern-frischer-rechner`).

## 11. Aufbewahrung und Aufräumen

- **Wer räumt wann:** (a) `wb sichern` nach jeder erfolgreichen Sicherung im eigenen Ziel; (b) `wb sicherung aufraeumen` auf
  Aufruf; (c) ein täglicher Lauf des Systems, der nur (b) für `sicherung.ziel` aufruft (Linux: System-Timer, Windows: Aufgabe
  unter `SYSTEM`; Bedarf an den Paketvertrag, Abschnitt 18).
- **Was zählt:** nur gewöhnliche Dateien im Ziel (nicht in Unterordnern), deren Name `^werkbank-[0-9]{8}-[0-9]{6}-[0-9a-f]{8}\.wbs$`
  trifft und deren Kopf Stufe 1 besteht (Fall `a151-fremde-datei-bleibt`). Das Alter kommt aus `erstellt_ms` im Kopf, nicht aus
  der Zeit des Dateisystems. Das Aufräumen braucht den Schlüssel nicht.
- **Aufbewahrung (`sicherung.aufbewahrung`):** `{"anzahl": n}` behält die `n` neuesten (nach `erstellt_ms`, bei Gleichstand nach
  Name) und löscht die übrigen. `{"tage": n}` löscht jede mit `jetzt_ms - erstellt_ms > n * 86 400 000`. `null` löscht nach
  dieser Regel nichts.
- **30 Tage (Entscheid 5):** Unabhängig von der Aufbewahrung löscht jedes Aufräumen jede Sicherung mit Merkmal Bit 0 und
  `jetzt_ms - erstellt_ms > 30 * 86 400 000` (Fall `a151-personenbezug-30-tage`). Die Anleitung nennt die Regel und sagt, dass
  sie für eine Sicherung auf einem abgezogenen Laufwerk nur wirkt, wenn das Laufwerk wieder eingehängt und aufgeräumt wird.
- **Löschen:** `unlink` der ganzen Datei. Eine Datei, die gerade `wb sichern` geschrieben hat, löscht dasselbe Aufräumen nie.
  Gelöschte Namen stehen als Zeilen `sich.geloescht: <name>` auf stderr.

## 12. Einstellungen der Firma

Zwei neue Schlüssel im Katalog des Vertrags `regelebenen`, Abschnitt 15.1 (Nachtrag dort mit Verweis hierher):

| Schlüssel | Bereich | Ebenen | Typ | Vorgabe | Richtung |
|---|---|---|---|---|---|
| `sicherung.ziel` | admin | firma | `null` oder absoluter Pfad als Text, 1 bis 4096 Byte UTF-8, ohne Steuerzeichen, ohne Teil `..`; Linux beginnt mit `/`, Windows mit `X:\` oder `\\` | `null` | nur_firma |
| `sicherung.aufbewahrung` | admin | firma | `null` oder genau `{"anzahl": 1..1000}` oder genau `{"tage": 1..3650}` | `null` | nur_firma |

- Die Vorgaben sind `null`, weil A151 die Werte der IT der Firma überlässt (Abschnitt OPEN 8).
- Es gibt keinen Schlüssel, der die Verschlüsselung, eine Prüfstufe oder die Frist von 30 Tagen abschaltet. Jeder andere Schlüssel
  `sicherung.*` ist in `setzen` `ebenen.einstellung_unbekannt` und in `werte` der Firmenvorgabe `firmenvorgabe.ladefehler`.
- Ein Ziel in einem gesperrten Ort (Abschnitt 9, Schritt 2) prüft erst `wb sichern`; `setzen` prüft nur die Form.
- `wb` liest die Werte aus der Firmenvorgabe mit dem Leser von `regelebenen`. Eine ungültige Form dort ist `sich.einstellung`
  (78), und `wb sichern` schreibt nichts.

## 13. Codes

Namensraum `sich.`. Die feste Zeile steht in `codes.json`; das Bauskript prüft, dass dieser Abschnitt jeden Code nennt.

| Code | Exit | Bedeutung |
|---|---|---|
| `sich.ok` | 0 | fertig |
| `sich.aufruf` | 64 | unbekannter Aufruf oder unbekannte Option |
| `sich.ziel_fehlt` | 64 | weder Argument noch `sicherung.ziel` |
| `sich.ziel_verboten` | 64 | Ziel in einem gesperrten Ort (Abschnitt 9) |
| `sich.pruefziel_verboten` | 64 | Prüfziel in einem gesperrten Ort (Abschnitt 10.1) |
| `sich.ausgabe_verboten` | 64 | Ausgabe des Schlüssels in Ziel, Prüfziel, Betrieb oder Bereich der Agenten |
| `sich.nicht_erhoeht` | 77 | nicht erhöht |
| `sich.einstellung` | 78 | `sicherung.*` in der Firmenvorgabe ungültig oder Firmenvorgabe nicht lesbar |
| `sich.ort_unbekannt` | 78 | eine eingerichtete Stelle, deren Ort nicht in der Positivliste steht (Abschnitt 7.1) |
| `sich.schluessel_fehlt` | 66 | kein Schlüssel |
| `sich.schluessel_form` | 66 | Schlüsseldatei mit falscher Form oder unsicheren Rechten |
| `sich.ziel_unbeschreibbar` | 66 | Ziel fehlt, ist kein Ordner, ist ein Symlink oder nicht beschreibbar |
| `sich.nicht_lesbar` | 66 | Sicherungsdatei oder Quelle nicht lesbar |
| `sich.pruefziel_nicht_leer` | 66 | Prüfziel nicht leer |
| `sich.schluessel_besteht` | 73 | Schlüssel besteht schon |
| `sich.ausgabe_besteht` | 73 | Ausgabedatei besteht schon |
| `sich.zu_gross` | 73 | Klartext über der Grenze |
| `sich.unstimmig` | 75 | eine Quelle änderte sich beim Lesen dreimal |
| `sich.unterbrochen` | 75 | Marke einer unterbrochenen Wiederherstellung liegt |
| `sich.betrieb_laeuft` | 69 | Betrieb läuft |
| `sich.form` | 65 | Stufe 1 |
| `sich.pruefsumme` | 65 | Stufe 2 |
| `sich.entschluesselung` | 65 | Stufe 3 |
| `sich.manifest` | 65 | Stufe 4 |
| `sich.datenbank` | 65 | Stufe 5 |
| `sich.kette` | 65 | Stufe 6 |
| `sich.rechte` | 65 | Stufe 7 |
| `sich.abgleich` | 65 | Stufe 8 |
| `sich.intern` | 70 | interner Fehler; der Betrieb ist unverändert |

Das übernimmt die reservierten Exitcodes des Paketvertrags (0, 64, 65, 66, 69, 70) und ergänzt 73, 75, 77 und 78 nach
`sysexits.h`.

## 14. Sicherheitszusagen

| Nr | Zusage | Prüfung | Gegenprobe |
|---|---|---|---|
| SZ1 | Vor dem ersten Schreiben in den Betrieb sind Stufe 1 bis 8 grün. Eine rote Stufe lässt den Betrieb byteweise gleich. | Fälle `a140-*`: sha256 über jede Datei der Positivliste vor und nach | Mutant `vorpruefung_entfernt` (Ersetzen ohne Stufen): `a140-k1-byte-geaendert` wird rot. Mutationskatalog: je Stufe ein Mutant „Stufe n übersprungen“; je einer muss einen Fall rot machen |
| SZ2 | Keine Option und keine Einstellung schaltet eine Stufe ab. | `a140-keine-option-ohne-pruefung`; Katalog `regelebenen` ohne solchen Schlüssel | eine Option `--force` im Auslieferungsbau macht den Fall rot |
| SZ3 | Jede Sicherung ist verschlüsselt; kein Geheimnis steht im Klartext. | `a151-kein-klartext`, `format-bekannt` | Mutant `klartext_geschrieben`: Suche nach G wird rot |
| SZ4 | Der Schlüssel liegt nie in der Sicherung und nie im Ziel. | `a151-kein-schluessel-im-ziel`, `a151-schluessel-ausgabe-nicht-ins-ziel` | Schlüsseldatei ins Ziel kopiert: Suche wird rot |
| SZ5 | Kein Agentenlauf erreicht Sicherung, Schlüssel oder Prüfziel. | `a151-agentenlauf-erreicht-nichts` (Außentest), `a151-ziel-verboten` | Ziel eingebunden und gelockert: der Agent liest, die Prüfung wird rot |
| SZ6 | Keine Sicherung geht an einen Cloud-Dienst; `wb sichern` öffnet keine Netzverbindung. | `a151-keine-cloud` (Außentest); `cargo tree` des Crates `sicherung` enthält kein Netz-Crate | ein eingebauter HTTP-Aufruf zählt an der Attrappe 1 |
| SZ7 | Im Prüfziel tragen Geheimnisse die Rechte des Betriebs. | `a140-rechte-im-pruefziel` | Mutant `rechte_nicht_gesetzt`: Leseversuch als Person gelingt, Fall rot |
| SZ8 | Kopf und Manifest sind authentisiert. | `kopf-stufen` (`zeit-geaendert-summe-neu`, `chiffrat-byte-summe-neu`) | AAD leer gelassen: `zeit-geaendert-summe-neu` wird grün statt rot |
| SZ9 | Eine Kette wird bei einer Wiederherstellung nie gekürzt; eine gelöschte Person kommt nicht zurück. | `a140-kette-betrieb-laenger`, `a140-kette-kein-praefix`, `a140-loeschmarke-abgleich` | Ketten der Sicherung einfach übernommen: `a140-kette-betrieb-laenger` rot |
| SZ10 | Sicherungen mit Personenbezug sind nach 30 Tagen gelöscht, wenn das Ziel aufgeräumt wird. | `a151-personenbezug-30-tage` | Grenze auf `>=` 31 Tage: Fall rot |
| SZ11 | Die Rechte kommen nie aus der Sicherung, nur aus der Positivliste. | Abschnitt 5; `a140-rechte-im-pruefziel` | — |
| SZ12 | Eine Nonce wird nie wiederverwendet. | 24 Byte aus `getrandom`/`BCryptGenRandom` je Sicherung; Prüfbau: zwei Sicherungen desselben Stands haben verschiedene Nonces | Nonce fest im Auslieferungsbau: zwei Sicherungen gleich, Fall rot |

## 15. Fälle

`faelle/*.json` baut `bau-faelle.py`. Jeder Fall trägt `fall`, `anforderung`, `ebene`, `beschreibung`, `ausgangslage`,
`schritte`, `gemessen` und, wo es eine gibt, `gegenprobe`.

- `ebene`: `fall` läuft als Test des Crates mit Ordnern in einem temporären Verzeichnis; `aussentest` läuft in einer VM mit dem
  installierten Paket.
- `ausgangslage.betrieb` nennt Dateien je Wurzel. `text` oder `b64` ist der Inhalt; `kette` erzeugt eine gültige Kette nach
  Vertrag 5 mit `zeilen` Gliedern; `sqlite` erzeugt eine Datenbank mit einer Tabelle und `zeilen` Zeilen. `ausserhalb` sind
  Dateien, die nie in eine Sicherung kommen.
- Die Fälle laufen unter Linux mit der Positivliste aus 7.1 und zwei Zeilen nur für den Test: `system.stelle` (wie unter Windows,
  mit den Rechten von Linux) und `test.datenbank` (eine Datei `index.sqlite`), weil die Liste der Fassung 1 unter Linux weder
  eine Stelle noch eine Datenbank enthält. alt: Datenbank und Notiz unter `person.daten`/`vorfuehr-vault/`.
- Eine Datenbank vergleicht der Test über ihre Zeilen, nicht über ihre Bytes: Die Sicherungs-API schreibt eine Kopie mit gleichem
  Inhalt, aber nicht byte-gleich.
- Ein Schritt ist ein `befehl` mit `erwartet` (`rc`, `code`, dazu `betrieb`: `unveraendert` oder `gleich_ausgangslage`,
  `pruefziel_danach`: `fehlt` oder `unveraendert`), eine `handlung` des Tests oder eine `manipulation` der letzten Sicherung.
  `neu_versiegeln` öffnet die Sicherung mit dem Testschlüssel, ändert den Klartext und versiegelt neu mit der genannten Nonce;
  so prüfen K1b, K3, „ohne Manifest“ und „Kette gebrochen“ die Stufen hinter der Marke.
- Platzhalter: `@ziel/<name>`, `@medium/<name>`, `@pruefziel`, `@agenten/<name>`, `@betrieb/<wurzel>`, `@schluessel`,
  `@schluessel_ordner`, `@letzte` (die letzte geschriebene Sicherung), `@datei<n>` (die Sicherung des n-ten Schritts
  `sichern`), `@neue_datei` (der Pfad auf stdout).
- `nonce` und `jetzt_ms` in einem Schritt setzt der Prüfbau über die Schnittstelle aus Abschnitt 17; der Auslieferungsbau zieht
  die Nonce immer aus dem System.
- `format-bekannt.json` ist der Testvektor des Formats. `kopf-stufen.json` prüft Stufe 1 bis 3 an Abwandlungen dieser Datei,
  ohne Betrieb.

Liste (Anforderung): A19 `a19-sichern-frischer-rechner` (Außentest, Viererform), `s1-halbe-zeile`, `s1-datenbank-im-schreiben`,
`s2-positivliste`; A140 `a140-s1-gruen`, `a140-k1-byte-geaendert`, `a140-k1b-manifest-summe`, `a140-k2-falscher-schluessel`,
`a140-k2b-marke-gefaelscht`, `a140-k3-datenbank-abgeschnitten`, `a140-pruefziel-nicht-leer`, `a140-ohne-manifest`,
`a140-manifest-pfad-ausserhalb`, `a140-fassung-unbekannt`, `a140-kette-gebrochen`, `a140-kette-betrieb-laenger`,
`a140-kette-kein-praefix`, `a140-kette-betrieb-gebrochen-loeschmarke`, `a140-rechte-im-pruefziel`, `a140-nur-pruefen`, `a140-betrieb-laeuft`,
`a140-keine-option-ohne-pruefung`, `a140-loeschmarke-abgleich`; A151 `a151-drei-ziele`, `a151-aufbewahrung-anzahl`,
`a151-aufbewahrung-tage`, `a151-personenbezug-30-tage`, `a151-fremde-datei-bleibt`, `a151-kein-klartext`,
`a151-kein-schluessel-im-ziel`, `a151-schluessel-ausgabe-nicht-ins-ziel`, `a151-ohne-schluessel-abgelehnt`,
`a151-agentenlauf-erreicht-nichts` (Außentest), `a151-keine-cloud` (Außentest), `a151-ziel-verboten`, `a151-ziel-fehlt`,
`a151-einstellung-ungueltig`; Schlüssel und Aufruf `schluessel-anlegen`, `schluessel-unsicher`, `nicht-erhoeht`; Format
`format-bekannt`, `kopf-stufen`; Rückspielweg siehe 20.4.

Alle Schlüssel, Geheimnisse, Konten und Inhalte der Fälle sind erfunden und aus festen Texten abgeleitet.

## 16. Übernahme aus dem Paketvertrag

| Zusage dort | hier |
|---|---|
| S1 stimmiger Stand | Abschnitt 8 |
| S2 Positivliste | Abschnitt 7 |
| S3 kein Geheimnis im Klartext; Geheimnisfach offen | SZ3; Entscheid 2 (Geheimnisfach verschlüsselt in der Sicherung) |
| S4 vor dem ersten Schreiben prüfen | Abschnitt 10.3, SZ1 |
| S5 frischer Rechner, danach `wb pruefen` 0 oder 20, Anmeldung | Abschnitt 10.4, Fall `a19-sichern-frischer-rechner` |
| S6 schreibt nur ins Ziel | Abschnitt 9 |

Der Befehl `wb sichern <zielordner>` bleibt; das Argument ist jetzt wahlweise. `wb wiederherstellen <datei>` bleibt und bekommt
die Optionen aus Abschnitt 3.

## 17. Bau (Phase 2)

- **Crate:** `rust/crates/sicherung` (Bibliothek, kein Programm). `wb sichern`, `wb wiederherstellen` und `wb sicherung …`
  hängen in `rust/crates/werkbank-pruefen` (`src/wb.rs`, neben `wb vorgabe setzen`); `wb` liest nur die Argumente, prüft die
  Erhöhung und ruft das Crate.
- **Funktionen (Vorschlag der Schnittstelle):**
  - `versiegeln(eintraege, schluessel, nonce, erstellt_ms, system, produkt) -> Vec<u8>` und
    `oeffnen(datei, schluessel) -> Result<(Manifest, Vec<u8>), Stufe>` (Stufe 1 bis 4 ohne Dateisystem);
    `format-bekannt.json` und `kopf-stufen.json` prüfen genau diese beiden.
  - `sammeln(positivliste, wurzeln) -> Result<Vec<Eintrag>, Fehler>` (Abschnitt 7, 8).
  - `sichern(ziel, uhr, zufall, umgebung) -> Result<PathBuf, Code>`, `wiederherstellen(datei, optionen, umgebung) -> Result<(), Code>`,
    `aufraeumen(ziel, regel, jetzt_ms) -> Result<Vec<String>, Code>`, `schluessel_anlegen`, `schluessel_ausgeben`.
  - Ein Halt nach einer Stufe (`halt_nach_stufe`) ist ein Feld der Optionen der Bibliothek; `wb` setzt es nie. Der Fall
    `a140-rechte-im-pruefziel` nutzt es, um die Rechte im Prüfziel zu messen.
  - `umgebung` trägt die Ordner der Wurzeln, die Uhr, die Quelle des Zufalls und die Prüfung „Betrieb läuft“, damit die Fälle
    mit temporären Ordnern laufen. Die Quelle der Nonce ist im Auslieferungsbau fest `getrandom`; eine feste Nonce gibt es nur
    hinter `#[cfg(test)]` oder einem Merkmal des Prüfbaus, das der Auslieferungsbau nicht trägt (Prüfung wie Z1 im
    Paketvertrag: ein Merkmal im Manifest des Auslieferungsbaus ist verboten).
  - Rechte unter Windows nur über die Klassen von `winsys` (Abschnitt 7.3); kein SDDL-Text in `sicherung`.
- **Abhängigkeiten:** `chacha20poly1305 = "=0.10.1"` (feste Fassung, Merkmal `alloc`, ohne `default-features` außer dem nötigen
  Teil), `rusqlite` (schon im Lockfile, 0.43.0; Merkmale `backup` und `bundled` wie in `rangkern`), `formate` (Kette,
  `sha256_hex`, `kanonisch`; HMAC-SHA256 darauf im Crate), `getrandom` wie im Workspace, unter Windows `winsys`. Kein Netz-Crate (SZ6). Kein eigenes `unsafe`
  (`#![forbid(unsafe_code)]` im Crate). Die Fassung von `chacha20poly1305` prüft der Bau gegen den Advisory-Lauf
  (`gates.sh advisories-streng`); weicht die aktuelle Fassung ab, gilt die geprüfte (OPEN 9).
- **Mutationstor:** `sicherung` gehört zu den Crates mit Pflicht 0 MISSED (Bedarf, Abschnitt 18).
- **Tests:** ein Test liest `rust/spec/sicherung/faelle/*.json` und `codes.json` (wie andere Crates ihre Fälle lesen). Die
  Außentests laufen im Rahmen des Vertrags `vorfuehrung` in einer VM.

## 18. Bedarf an andere Verträge

| Vertrag | Bedarf |
|---|---|
| `paket` | Verweis auf diesen Vertrag (erledigt); Ordner `/etc/werkbank/sicherung/` und `<PD>\sicherung\` mit den Rechten aus Abschnitt 6 im Paket anlegen oder von `wb sicherung schluessel anlegen` anlegen lassen (Entscheidung beim Bau); Vorgabe-Prüfziel nie anlegen; täglicher Lauf des Aufräumens (System-Timer, geplante Aufgabe); Ort der Stelle unter Linux (OPEN 3); Orte von Wissen, Einstellungen und Gesprächen unter Windows (OPEN 4); `purge` und `msiexec /x` mit Schalter entfernen Schlüssel und Prüfziel; Anleitung: Schlüssel ausgeben und getrennt verwahren, Betrieb vor `wb wiederherstellen` anhalten, Regel der 30 Tage |
| `regelebenen` | Nachtrag in 15.1 mit `sicherung.ziel` und `sicherung.aufbewahrung` (erledigt als Verweis); Zeilen in den Katalog selbst, Fälle in `faelle-setzen/` und die Seite der Konsole im Bau |
| `halter` | bestätigen, dass `geheim\` und `geheim/` ohne Halt des Halters byte-gleich gelesen werden dürfen (atomares Ersetzen); Rechte der Ablage nach dem Zurückspielen (2.2a) |
| `personenbezug` | Verweis in 4a auf diesen Vertrag; Abgleich als Funktion, die auf einem Ordner außerhalb der laufenden Stelle läuft (Stufe 8) |
| `stelle` | Abgleich vor der ersten Zeile auch nach einer Wiederherstellung (schon 6 im Vertrag `personenbezug`); Ort und Rechte des Schlüssels `schluessel_h1` (OPEN 7) |
| `stelle`, `halter`, `freigabe-anker` | Übernahme aus dem Rückspielordner beim Start unter Windows (Abschnitt 20); der Schritt der Stelle entsteht in diesem Zweig, Halter und Anker bauen ihren in ihren Zweigen |
| `gates.sh` | `sicherung` in `MUTANTS_PFLICHT` (Pfad außerhalb dieses Zweigs) |
| `dienst` | keine Datei des Dienstes außer `bestand.json` gehört in die Sicherung; der Dienst verträgt, dass `bestand.json` und `gespraeche/` ersetzt werden, während er angehalten ist |
| `protokollzeile` | Zeilenarten `rueckspiel.uebernommen`, `rueckspiel.abgelehnt`, `sicherung.quarantaene`, `sicherung.angelegt`, `sicherung.abgelehnt`, `sicherung.wiederhergestellt`, `sicherung.geloescht` mit Code, Name der Datei und `erstellt_ms`, nie Pfad eines Geheimnisses; Quelle und Datei der Kette (OPEN 10) |
| `windows-einschluss`, `macos-einschluss`, Einschluss unter Linux | Ziel, Prüfziel und Ordner des Schlüssels sind nie im Einschluss sichtbar |
| `mutationskatalog` | Mutanten aus Abschnitt 14 |
| `VERTRAEGE.md` | Zeile `sicherung` im Index (erledigt mit dem Bau) |

## 19. OPEN

1. **macOS.** Positivliste, Ort des Schlüssels (Vorschlag `/Library/Application Support/agent-workbench/sicherung/`, root 0600)
   und Prüfziel außerhalb von Spotlight und Time Machine (A140, Ergänzung macOS) kommen als Nachtrag.
2. **Größe.** Fassung 1 verschlüsselt den Klartext in einem Aufruf und begrenzt ihn auf 1 GiB. Größere Bestände brauchen eine
   Fassung 2 in Abschnitten (STREAM-Form mit Zähler in der Nonce); das weicht von Entscheid 1 (eine Nonce je Sicherung) ab und
   braucht einen neuen Entscheid.
3. **Ort der Stelle unter Linux.** Das deb richtet in Fassung 1 keine Stelle ein; ihr Ort folgt mit dem Paketvertrag. Bis dahin
   hält eine eingerichtete Stelle `wb sichern` mit `sich.ort_unbekannt` an (Abschnitt 7.1). alt: „Die Zeile `system.stelle` für
   Linux folgt mit dem Paket.“
4. **Orte unter Windows.** Ziellisten haben noch keinen Ort; die Inbox je Sitzung ist unter Windows nicht gebaut und bleibt wie unter Linux draußen; `einstellungen.json` im Profil ist
   hergeleitet (Paketvertrag, Teil B). alt: „Wissen, Einstellungen der Person und Gespräche haben … keinen Ort.“
5. **`modellweg.schluessel`.** Geschlossen durch Entscheid c (Abschnitt 2a). alt: „Ob er verschlüsselt hinein soll … ist offen.“
6. **Freigabe-Anker.** Der Freigabeschlüssel bleibt draußen (Entscheid b). Offen bleiben die Rechte des Protokolls unter Linux, die
   der Anker-Vertrag nennt.
7. **`schluessel_h1` der Stelle.** Geschlossen: bleibt draußen (Abschnitt 2a). alt: „… ist offen.“
8. **Vorgaben der Firma.** A151: Ablageort, Aufbewahrung und Verschlüsselung gibt die IT der Firma vor. Bis dahin sind
   `sicherung.ziel` und `sicherung.aufbewahrung` `null`.
9. **Fassung von `chacha20poly1305`.** `=0.10.1`, vom Orchestrator freigegeben; der Bau prüft sie mit den Toren `licenses`,
   `advisories` und `notices`.
10. **Protokollzeilen.** Ob Sicherung und Wiederherstellung in die Kette einer Person, in eine eigene Kette des Systems oder in
    die des Halters schreiben, legt der Vertrag `protokollzeile` fest.
11. **Konten auf einem frischen Rechner.** Linux löst Eigentümer nach Namen auf; ein fehlendes Konto ist `sich.rechte`. Unter
    Windows gelten SIDs; ein lokales Konto hat auf einem neuen Rechner eine andere SID. Eine Umschreibung der SIDs ist offen;
    bis dahin ist eine fehlende SID `sich.rechte`.
12. **Prüfung „Betrieb läuft“.** Die Liste der Programme und Einheiten kommt aus dem Manifest des Pakets. Ob eine Benutzereinheit
    einer abgemeldeten Person zuverlässig erkannt wird, misst der Bau.
13. **Dateien im Profil der Person unter Windows.** Geschlossen durch den Entscheid des Orchestrators, 17.12.2026: Rückspielordner je
    Person (Abschnitt 20.5). Den Schritt im Dienst je Person baut dessen Zweig. alt: „Vorschlag: der Dienst der Person übernimmt
    sie wie in Abschnitt 20. Bis zum Entscheid endet Stufe 7 für diese Einträge mit `sich.rechte`.“
14. **Leser der Firmenvorgabe.** `sicherung.ziel` und `sicherung.aufbewahrung` stehen noch nicht im Katalog von `regelebenen`;
    der Lader dort lehnt unbekannte Schlüssel ab. Bis die Zeilen im Katalog stehen, liest `wb` die beiden Werte selbst aus
    `werte` der Firmenvorgabe, nach den Regeln aus Abschnitt 12. Die IT setzt sie erst, wenn der Katalog sie kennt.
15. **Orte von `braind`.** Protokollordner und Schlüsseldateien von `braind` haben keinen festen Ort; die Schlüssel bleiben nach
    Abschnitt 2a draußen.
16. **Ziel und Projektwurzeln.** Die Sperre der Projektwurzeln (Abschnitt 9, Schritt 2) braucht den Leser von `lauf.json`
    beziehungsweise `vorgabe.json` je Person; Fassung 1 des Baus sperrt die festen Orte und noch keine Projektwurzel.


17. **Windows-Umgebung (Empfänger: Inhaber von `winsys`, Windows).** Entscheid des Vertragsinhabers, 18.12.2026: bis dahin fail closed (Abschnitt 7.3).
    (a) Anlegen und Prüfen einer Datei und eines Ordners nur für Administratoren und `SYSTEM`, Besitzer `BA`, Liste
    `O:BAG:SYD:P(A;OICI;FA;;;BA)(A;OICI;FA;;;SY)` (Ordner) und `O:BAG:SYD:P(A;;FA;;;BA)(A;;FA;;;SY)` (Datei), zurückgelesen; für
    Schlüssel, Sicherungsdatei, Prüfziel, Arbeitsordner, `vorher\` und Quarantäne. (b) Auflisten eines Ordners der Klasse `eigen`
    eines Dienstes (`<PD>\halter\geheim\`, `protokoll\`; `<PD>\stelle\protokoll\`, `personenbezug\`) durch ein erhöhtes
    Token; das Recht dazu ist in der VM zu messen.

## 20. Übernahme im Dienst: Rückspielordner (Windows, Rückspielweg A)

Entscheid des Orchestrators, 17.12.2026. Der Abschnitt ist dienstneutral. Er gilt für jeden Dienst, dessen Daten die Klasse `eigen` tragen:
heute `wb-stelle` (Stelle), `wb-halter` (Halter) und der Anker. Jeder Dienst baut den Schritt in seinem Crate; der Schritt der
Stelle steht in `rust/crates/stelle` (Windows-Hülle).

### 20.1 Ort und Form

- **Ort:** `%ProgramData%\agent-workbench\rueckspiel\<dienst>\`, mit `<dienst>` = `stelle`, `halter` oder `anker`. Den Ordner
  `rueckspiel\` legt `wb wiederherstellen` an, wenn er fehlt.
- **Rechte:** Ordner und jede Datei in der Klasse `verwaltet` mit genau einem Leser, der SID des Dienstes
  (`winsys::dienst_sid("wb-<dienst>")`; `winsys::verwaltet_anlegen_mit_leser`). Schreiben dürfen nur Administratoren und `SYSTEM`.
- **Inhalt:** `manifest.json` und der Ordner `dateien\`. `dateien\<pfad>` trägt die Datei, `<pfad>` relativ zum Ordner des
  Dienstes im Betrieb (zum Beispiel `personenbezug\zuordnung.json`), mit `\` getrennt.
- **Manifest:** `{"dienst":"<dienst>","eintraege":[{"groesse":<n>,"pfad":"<pfad mit />","sha256":"<64 hex>"},…],"erstellt_ms":<ms>,"fassung":1}`,
  kanonisch nach RFC 8785, höchstens 16 777 216 Byte. Die Einträge sind nach `pfad` bytewise sortiert, ohne Doppel; die Regeln
  für `pfad` sind die aus Abschnitt 5. `dienst` ist der Name des Ordners.
- **Reihenfolge beim Schreiben:** `wb wiederherstellen` schreibt erst alle Dateien unter `dateien\`, dann `manifest.json` als
  letzte Datei. Ohne `manifest.json` ist der Ordner nicht fertig und wird nicht übernommen.
- Liegt beim Ersetzen schon ein Rückspielordner mit `manifest.json` für denselben Dienst, endet `wb wiederherstellen` vor dem
  ersten Schreiben in den Betrieb mit `sich.betrieb_laeuft` (69); die IT entscheidet über den alten Ordner.

### 20.2 Übernahme beim Start des Dienstes

Der Dienst prüft den Ordner beim Start, vor dem ersten Lesen seiner Daten und vor der ersten Zeile. In dieser Reihenfolge:

| Schritt | Prüfung | bei Verstoß |
|---|---|---|
| 1 | Ordner `rueckspiel\<dienst>\` fehlt, oder er ist leer, oder `manifest.json` fehlt | nichts übernehmen, normal starten |
| 2 | Ordner und `manifest.json` tragen genau die Liste aus 20.1 (`winsys::verwaltet_lesen_genau` mit dem Leser der eigenen SID) | `rueckspiel.liste` |
| 3 | Manifest hat die Form aus 20.1, `dienst` ist der eigene Name | `rueckspiel.manifest` |
| 4 | Jede Datei unter `dateien\` steht im Manifest, jeder Eintrag hat seine Datei, `groesse` und `sha256` stimmen; jede Datei mit `verwaltet_lesen_genau` gelesen | `rueckspiel.pruefsumme` |
| 5 | Jede Datei als `<pfad>.neu` mit `winsys::eigen_anlegen` anlegen und schreiben; danach jede auf `<pfad>` umbenennen | `rueckspiel.schreiben` |
| 6 | Nur Stelle: Abgleich mit den Löschmarken (Vertrag `personenbezug`, Abschnitt 6) über die eigene Kette und, wenn vorhanden, über die Ketten in der Quarantäne (Entscheid a) | `rueckspiel.abgleich` |
| 7 | Zeile `rueckspiel.uebernommen` in die eigene Kette | — |
| 8 | Ordner leeren: erst `dateien\`, zuletzt `manifest.json` | — |

- **Fail closed.** Bei `rueckspiel.liste`, `rueckspiel.manifest`, `rueckspiel.pruefsumme`, `rueckspiel.schreiben` oder
  `rueckspiel.abgleich` startet der Dienst nicht (Exit 78), schreibt die Zeile `rueckspiel.abgelehnt` mit dem Code, wenn seine
  Kette schreibbar ist, und ein Ereignis ins Ereignisprotokoll. Der Ordner bleibt für die IT stehen. Will die IT den alten Stand,
  entfernt sie den Ordner von Hand.
- **Abbruch mitten in der Übernahme.** Der Schritt ist wiederholbar: Solange `manifest.json` liegt, beginnt der nächste Start
  wieder bei Schritt 2. Eine vorhandene `<pfad>.neu` wird vorher entfernt; eine schon umbenannte Datei wird mit denselben Bytes
  noch einmal geschrieben. Stirbt der Dienst nach Schritt 8, aber bevor `manifest.json` fort ist, prüft der nächste Start einen
  Ordner ohne Dateien und mit Manifest: Schritt 4 ist dann rot, außer das Manifest hat keine Einträge. Darum leert Schritt 8
  `manifest.json` zuletzt und erst, wenn `dateien\` leer ist; ein Manifest mit Einträgen und ohne Dateien ist `rueckspiel.pruefsumme`.
- **Zeilen.** `rueckspiel.uebernommen` und `rueckspiel.abgelehnt` brauchen einen Eintrag im Register des Vertrags 5 (OPEN 10). Bis
  dahin schreibt der Dienst keine Zeile, sondern nur das Ereignis; die Übernahme hängt nicht an der Zeile.

### 20.3 Codes des Rückspielwegs

| Code | Bedeutung |
|---|---|
| `rueckspiel.liste` | Ordner oder Datei hat nicht die Liste aus 20.1 |
| `rueckspiel.manifest` | Manifest fehlt die Form, nennt einen anderen Dienst oder ist zu groß |
| `rueckspiel.pruefsumme` | Datei fehlt, ist zu viel oder hat eine andere Größe oder sha256 |
| `rueckspiel.schreiben` | Anlegen oder Umbenennen im eigenen Ordner gescheitert |
| `rueckspiel.abgleich` | Abgleich mit den Löschmarken gescheitert (nur Stelle) |

### 20.4 Fälle des Rückspielwegs

`faelle/rueckspiel-*.json`, je mit `dateien` (Inhalt unter `dateien\`), `manifest` (Text oder `null`), `liste` (`richtig` oder
`fremd`) und `erwartet` (`code` oder `null`, `uebernommen`, `ordner_danach`):
`rueckspiel-gut`, `rueckspiel-manifest-abweichung`, `rueckspiel-liste-fremd`, `rueckspiel-leer`, `rueckspiel-ohne-manifest`,
`rueckspiel-abbruch-mitte` (eine `.neu` und eine schon umbenannte Datei liegen; der zweite Start übernimmt sauber),
`rueckspiel-datei-zu-viel`, `rueckspiel-anderer-dienst`. Die Fälle prüft jeder Dienst in seinem Crate gegen seinen Schritt; die
Liste unter Windows prüft nur ein Lauf auf Windows, unter Linux bildet der Test die Klasse über eine Attrappe nach.

### 20.5 Rückspielordner je Person (Profil unter Windows)

Entscheid des Orchestrators, 17.12.2026. Die Einträge der Zeile `person.profil` (Abschnitt 7.2) gehören der Person; ein
Administrator kann sie mit den Klassen von `winsys` nicht mit ihren Rechten anlegen. Sie folgen darum derselben Form wie 20.1 bis
20.4, mit diesen Abweichungen:

- **Ort:** `%ProgramData%\agent-workbench\rueckspiel\person\<SID>\`, je Person ein Ordner. `<SID>` ist die SID der Person aus
  dem Manifest der Sicherung.
- **Rechte:** Klasse `verwaltet`, genau ein Leser: die SID der Person (`winsys::verwaltet_anlegen_mit_leser`). Schreiben dürfen
  nur Administratoren und `SYSTEM`.
- **Manifest:** wie 20.1, mit `"dienst":"person"`. `pfad` ist relativ zu `<LAD>\` der Person.
- **Übernahme:** Der Dienst je Person läuft als die Person. Er prüft beim Start den Ordner seiner eigenen SID nach 20.2,
  Schritte 1 bis 4 (in Schritt 2 mit der eigenen SID als Leser, in Schritt 3 mit `dienst` = `person`). Schritt 5 legt jede
  Datei als `<pfad>.neu` im eigenen Profil an, mit den Rechten, die das Profil vererbt, und benennt sie danach um. Ein Abgleich
  mit Löschmarken entfällt. Schritte 7 und 8 gelten wie in 20.2.
- **Fail closed:** wie 20.2; der Dienst je Person startet bei einem der Codes nicht, der Ordner bleibt für die IT stehen.
- **Ordner anderer Personen** liest der Dienst nie; ihre Liste gibt ihm kein Leserecht.
- **Fälle:** `rueckspiel-person-gut` und `rueckspiel-person-fremde-sid` (rust/spec/sicherung/faelle).
- Den Schritt baut der Zweig des Dienstes je Person.


<!-- vom Bauvorgang angefuegt -->
> Hinweis: Dieser Text nennt Werkzeuge, die in diesem Klon nicht liegen: `agent-workbench` `wb-stelle`.
> Sie gehoeren zum Setup der Maschine, aus der dieser Baum stammt; hier fehlen
> sie mit Absicht. Wer sie braucht, schreibt sich seine eigenen.
> *Named here, not shipped here.*
