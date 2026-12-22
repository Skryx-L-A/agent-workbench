# Änderungsprotokoll der Schnittstellen

Die Schnittstellen CLI, MCP, Hooks und Notizschema tragen eine Fassung und ein Änderungsprotokoll, das mit dem Paket ausgeliefert wird (A166). Dieses Dokument nennt je Schnittstelle die heutige Fassung mit ihrer Quelle und führt das Protokoll der Änderungen.

Eine Fassung steht hier nur, wenn eine Quelle sie nennt. Wo keine Fassung feststellbar ist, steht das so da.

## 1. Heutige Fassungen

### 1.1 CLI

| Programm | Fassung | Quelle |
|---|---|---|
| `werkbank-pruefen` (Linux), `wb pruefen` (Windows) | Paketvertrag Fassung 1; die Ausgabe und die Exitcodes stehen dort | `rust/spec/paket/README.md`, Titel und Abschnitt „Gemeinsam: Prüfbefehl (A20, A108)“ |
| `wb` (Windows; unter Linux nur `wb vorgabe …` und `wb protokoll …`) | Paketvertrag Fassung 1; `wb --version` gibt die Fassung des Crates aus, heute `0.1.0` | `rust/spec/paket/README.md`, Abschnitt „Das Programm wb unter Windows“; `rust/crates/werkbank-pruefen/Cargo.toml` |
| `werkbank-anmelden` | keine Fassung feststellbar; der Vertrag trägt im Titel keine Fassung | `rust/spec/anmelden/README.md` |

Eine eigene Fassungsnummer der CLI als Schnittstelle, getrennt von der Fassung des Crates, ist nicht feststellbar. Kein Außentest prüft die Ausgabe von `wb --version`.

### 1.2 MCP

| Server | Fassung | Quelle |
|---|---|---|
| `such-mcp`, Werkzeug `brain_suche` | MCP-Protokoll in den Fassungen 2025-11-25 und 2025-06-18; das Schema des Werkzeugs steht in `rust/spec/such-socket/mcp/faelle.json`; das Crate hat die Fassung `0.1.0` | `rust/spec/such-socket/README.md`, Abschnitt „MCP-Werkzeug im Einschluss (`such-mcp`)“; `rust/crates/such-mcp/Cargo.toml` |

Eine eigene Fassung des Werkzeugs `brain_suche` ist nicht feststellbar. Die Antwort auf `initialize` nennt nur die Fassung des MCP-Protokolls.

| Server | Fassung | Quelle |
|---|---|---|
| MCP-Hub einer Sitzung (`werkbank-mcp-hub`, Programm `werkbank-mcp-shim` im Einschluss) | Vertrag Fassung 1; das Crate hat die Fassung `0.1.0` | `rust/spec/mcp-hub/README.md`, Titel; `rust/crates/mcp-hub/Cargo.toml` |

Für den MCP-Hub gilt sein Vertrag; Härtung, Sitzungsende und Datenfluss dieses Hubs ändern sich noch, und dieses Protokoll führt sie erst, wenn der Vertrag sie abschließt.

### 1.3 Hooks

| Hook | Fassung | Quelle |
|---|---|---|
| Hook-Programm `wb-gate` | Vertrag Fassung 1 | `rust/spec/gate/README.md`, Titel |
| Hülle des Gate für pi | Version 6 in der ersten Zeile der Datei | `rust/huellen/pi/wb-gate.js`; die Form der Zeile steht in `rust/spec/gate/README.md`, Abschnitt 9 |
| Vorlader der Hülle für pi | Version 2 in der ersten Zeile der Datei | `rust/huellen/pi/wb-gate-vorlader.cjs` |
| Hülle des Gate für opencode 1.19.5 | Version 1 in der ersten Zeile der Datei | `rust/huellen/opencode/wb-gate.js` |
| Recall `such-mcp hook` | Fassung 1 im Feld `fassung` der Eingabe; eine andere Fassung ist `brain.eingabe` | `rust/spec/brain-hooks/README.md`, Abschnitt 5 |
| Recall-Hülle für pi | Version 1 | `rust/huellen/pi/wb-recall.js` |
| Recall-Hülle für opencode | Version 1 | `rust/huellen/opencode/wb-recall.js` |
| Hooks der Copilot CLI (`preToolUse`) | keine Fassung feststellbar | `rust/spec/gate/README.md`, Abschnitt 3.1 |

Die Fassungen der Hülle für pi und ihres Vorladers führt der Vertrag `gate` in Abschnitt 9 mit ihren Änderungen; das Protokoll unten übernimmt sie. Offen: Abschnitt 7a desselben Vertrags nennt für den Kern der Hülle von pi noch die Fassung 2.

### 1.4 Notizschema

| Schema | Fassung | Quelle |
|---|---|---|
| Kopf einer Notiz | Schema 4 (`schema: 4` im Kopf); kein Vertrag legt ein Schema 5 fest | `rust/spec/uebergang/README.md`, Abschnitt 1 |

Die Felder des Kopfs sind `id`, `schema`, `title`, `type`, `class`, `created`, `stand`, `beleg` und wahlweise `datenklasse` und `kunde`.

## 2. Protokoll

Jede Änderung an einer Schnittstelle erhöht ihre Fassung und erhält hier eine Zeile. Die Zeile nennt die Schnittstelle, die Fassung vorher und nachher, die Paketversion, die Änderung und die Quelle. Die Zeilen stehen je Schnittstelle in der Reihenfolge der Fassungen.

| Schnittstelle | vorher | nachher | Paketversion | Änderung | Quelle |
|---|---|---|---|---|---|
| Hülle des Gate für pi | 1 | 2 | nicht feststellbar | Die Hülle schreibt die Zeile für den Vorlauf des Starts. | `rust/spec/gate/README.md`, Abschnitt 9 |
| Hülle des Gate für pi | 2 | 3 | nicht feststellbar | Unter Windows legt die Hülle die Marke des Ladens als Datei an, nachdem pi ihren Handler `tool_call` angenommen hat. | `rust/spec/gate/README.md`, Abschnitt 9 |
| Hülle des Gate für pi | 3 | 4 | nicht feststellbar | Vor jedem Aufruf von `bash` liest die Hülle die Einstellungen von pi. Nennen sie `shellCommandPrefix` oder `shellPath`, lehnt sie den Aufruf mit `gate.einstellung` ab. | `rust/spec/gate/README.md`, Abschnitt 9 |
| Hülle des Gate für pi | 4 | 5 | nicht feststellbar | Die Hülle schreibt den Einmalwert des Vorlaufs in die Zeile und holt ihn beim Vorlader ab. | `rust/spec/gate/README.md`, Abschnitt 9 |
| Hülle des Gate für pi | 5 | 6 | nicht feststellbar | Auch unter Windows nimmt die Hülle den Wert der Marke nur vom Vorlader, nie aus der Umgebung. | `rust/spec/gate/README.md`, Abschnitt 9 |
| Vorlader der Hülle für pi | 1 | 2 | nicht feststellbar | Der Vorlader liest den Kanal auch unter Windows. | `rust/spec/gate/README.md`, Abschnitt 9 |

Offen: Zu welcher Paketversion jede Zeile gehört, ist aus den Quellen nicht feststellbar. Für CLI, MCP, Notizschema und die übrigen Hooks ist keine frühere Fassung und keine Änderung verzeichnet.

<!-- vom Bauvorgang angefuegt -->
> Hinweis: Dieser Text nennt Werkzeuge, die in diesem Klon nicht liegen: `pi`.
> Sie gehoeren zum Setup der Maschine, aus der dieser Baum stammt; hier fehlen
> sie mit Absicht. Wer sie braucht, schreibt sich seine eigenen.
> *Named here, not shipped here.*
