# Netzziele für die IT

Diese Liste nennt je Route die Hosts und Ports, die die Werkbank nach außen erreicht. Ein Programm erzeugt sie aus den Vorlagen der Routentabelle beider Pakete und aus der geschlossenen Liste der Telemetrie-Hosts. Sie gilt für den Stand des Pakets, mit dem sie ausgeliefert wird.

Erzeugt von `rust/paket/netzziele.py` aus diesen Quellen:

- Linux: `rust/spec/einstellungen/erststart.json`, im Paket `usr/share/werkbank/probelauf/erststart.json`; `postinst` kopiert sie nach `/etc/werkbank/vorgabe.json`.
- Windows: `rust/paket/windows-x64/vorgabe-vorlage.json`, im Paket `vorlage/lauf/vorgabe.json`; `wb laufordner anlegen` schreibt sie als `vorgabe.json` in `%ProgramData%\agent-workbench\lauf\<SID>\`.
- Telemetrie-Hosts: `TELEMETRIE_HOSTS` in `rust/crates/regelebenen/src/einstellungsdatei.rs` (Option `copilot_telemetrie`).

Die Einstellungen der Person dürfen Ziele dieser Vorlagen nur streichen (`rust/paket/ubuntu-26.04-x64/postinst`, Schritt 2d). Steht die Option `copilot_telemetrie` der Firma auf aus oder fehlt sie, streicht der Lader jedes Ziel mit einem Telemetrie-Host aus der Routentabelle der Einstellungen. Eine Mitschnittmessung je Route folgt mit dem Abnahmelauf von A189.

## Linux (ubuntu-26.04-x64)

### Route `copilot` (cloud)

| Host | Port | Zweck |
|---|---|---|
| `api.github.com` | 443 | beide Tarife; mit Anmeldung der Person; `GET /copilot_internal/user`, `GET /copilot/mcp_registry` |
| `api.githubcopilot.com` | 443 | beide Tarife; mit Anmeldung der Person; `GET /agents/swe/internal/memory/v0/enabled`, `GET /meta` |
| `api.individual.githubcopilot.com` | 443 | Copilot Individual; mit Anmeldung der Person; `GET /models`, `POST /chat/completions`, `GET /meta` |
| `telemetry.individual.githubcopilot.com` | 443 | Copilot Individual; Telemetrie, nur mit Option `copilot_telemetrie` an; ohne Anmeldung der Person; `POST /telemetry` |
| `exp.individual.githubcopilot.com` | 443 | Copilot Individual; ohne Anmeldung der Person; `POST /api/v1/assignments` |
| `api.business.githubcopilot.com` | 443 | the test account; mit Anmeldung der Person; `GET /models`, `POST /chat/completions`, `GET /meta` |
| `telemetry.business.githubcopilot.com` | 443 | the test account; Telemetrie, nur mit Option `copilot_telemetrie` an; ohne Anmeldung der Person; `POST /telemetry` |
| `exp.business.githubcopilot.com` | 443 | the test account; ohne Anmeldung der Person; `POST /api/v1/assignments` |

### Route `lokal` (lokal)

Kein Netzziel nach außen.

Ziel des Modells: `http://127.0.0.1:11434/v1` (Host `127.0.0.1`, Port 11434; Loopback, der Weg verlässt den Rechner nicht).

## Windows (windows-x64)

### Route `copilot` (cloud)

| Host | Port | Zweck |
|---|---|---|
| `api.github.com` | 443 | beide Tarife; mit Anmeldung der Person; `GET /copilot_internal/user`, `GET /copilot/mcp_registry` |
| `api.githubcopilot.com` | 443 | beide Tarife; mit Anmeldung der Person; `GET /agents/swe/internal/memory/v0/enabled`, `GET /meta` |
| `api.individual.githubcopilot.com` | 443 | Copilot Individual; mit Anmeldung der Person; `GET /models`, `POST /chat/completions`, `GET /meta` |
| `telemetry.individual.githubcopilot.com` | 443 | Copilot Individual; Telemetrie, nur mit Option `copilot_telemetrie` an; ohne Anmeldung der Person; `POST /telemetry` |
| `exp.individual.githubcopilot.com` | 443 | Copilot Individual; ohne Anmeldung der Person; `POST /api/v1/assignments` |
| `api.business.githubcopilot.com` | 443 | the test account; mit Anmeldung der Person; `GET /models`, `POST /chat/completions`, `GET /meta` |
| `telemetry.business.githubcopilot.com` | 443 | the test account; Telemetrie, nur mit Option `copilot_telemetrie` an; ohne Anmeldung der Person; `POST /telemetry` |
| `exp.business.githubcopilot.com` | 443 | the test account; ohne Anmeldung der Person; `POST /api/v1/assignments` |

### Route `lokal` (lokal)

Kein Netzziel nach außen.

Ziel des Modells: `http://127.0.0.1:11434/v1` (Host `127.0.0.1`, Port 11434; Loopback, der Weg verlässt den Rechner nicht).

## Telemetrie-Hosts

Die geschlossene Liste der Telemetrie-Hosts von Copilot. Ein Host zählt nur, wenn er Byte für Byte gleicht.

- `telemetry.individual.githubcopilot.com`, Port 443
- `telemetry.business.githubcopilot.com`, Port 443
