# Geheimnistabelle

Die Tabelle entsteht aus der Tabelle des Installers (A07) und wird mit ihr verglichen (A137).

Offen: Der Installer liefert diese Tabelle noch nicht aus dem Code. Bis dahin enthält dieses Dokument keinen Eintrag.

Zur Orientierung, nicht als Tabelle im Sinn von A07: Diese Dateien mit Geheimnissen nennt der Paketvertrag. Keine liegt im Paket; jede entsteht auf dem Rechner. Dieses Dokument nennt nie einen Inhalt.

| Ort | Was | Wer legt sie an |
|---|---|---|
| `/var/lib/werkbank/<nutzer>/modellweg.schluessel` (Linux) | der Schlüssel der Organisation für das Modell-Gateway | `werkbank-probelauf` beim ersten Aufruf |
| `<heim>/.local/state/agent-workbench/halter/geheim/anmeldung.copilot` (Linux) | die Anmeldung der Route `copilot` in der Ablage des Halters | `werkbank-anmelden copilot` |
| `<heim>/.local/state/werkbank/stelle/h1.schluessel` und `schein.schluessel` (Linux) | die zwei Schlüssel der Entscheidungsstelle, je 32 Byte, Modus 0600 | `postinst` bei der Einrichtung der Person, aus `/dev/urandom` |
| `%ProgramData%\agent-workbench\halter\geheim\` (Windows) | die Ablage des Halters | der Halter unter `NT SERVICE\wb-halter` |
| eine Schlüsseldatei im Profil der Person (Windows) | der Schlüssel der Route `lokal`; `wb vorgabe setzen schluessel` trägt nur ihren Pfad ein | die IT, vor dem Eintragen |

Quellen: `rust/spec/paket/README.md`, Abschnitte „Der Schlüssel und die Adresse des Gateways“, „halter.json (Nachtrag Halter)“ und „Die Stelle der Person“; Betriebshandbuch, Abschnitte 1.3 und 2.2.

<!-- vom Bauvorgang angefuegt -->
> Hinweis: Dieser Text nennt Werkzeuge, die in diesem Klon nicht liegen: `agent-workbench`.
> Sie gehoeren zum Setup der Maschine, aus der dieser Baum stammt; hier fehlen
> sie mit Absicht. Wer sie braucht, schreibt sich seine eigenen.
> *Named here, not shipped here.*
