# Contracts

Each building block of the product is written against a contract: a fixed set of rules with visible cases. A build counts as
conforming when it passes every visible case of its contract. The cases are data and live in the folders named below; the
crate tests read them from there. A contract with the cases folder "crate tests" keeps its cases next to the crate under
`rust/crates/<crate>/tests/`.

This file is the public index of the contracts. Where a comment in the code names a contract, a section or a rule number,
it refers to the contract listed here.

| Id | Contract | Purpose | Cases | Crate |
|---|---|---|---|---|
| 1 | `start` | Start structure of a run and the call "start run": what a start file must hold and in which order it is checked. | `rust/spec/start/` | `start` |
| 2 | `einstellungen` | Settings file, versions 1 to 3: form, defaults, the blocks per harness and the reading classes per person (version 3, cases in `faelle-ausstehend/` until it is built). | `rust/spec/einstellungen/` | `einstellungen` (versions 1 and 2) |
| 3 | `datentor` | The decision `darf(unit, route, customer)`, with the sub-contracts `klassen` (class depth), `person` (reading class of the person) and `zonen` (model zones). | `rust/spec/datentor/` | `datentor` |
| 4 | `such-socket` | One search socket per session (`rangkern sitzung`), with additions for macOS, Windows and the brain service. | `rust/spec/such-socket/` | `rangkern`, `such-mcp` |
| 5 | `protokollzeile` | The log line "output blocked", the check command of the chain and the register of line kinds. | `rust/spec/protokollzeile/` | `formate` |
| 6 | `stelle` | The decision point: it decides only and executes nothing; versions 1 and 2. | `rust/spec/stelle/` | `stelle` |
| 7 | `gateway` | Gateway with model path (draft). | `rust/spec/gateway/` | none yet |
| 8 | `modellweg` | Model path: one route and one model through, the key outside the enclosure. | `rust/spec/modellweg/` | `modellweg` |
| 9 | `anmelden` | Sign-in of a command-line harness (`werkbank-anmelden`). | `rust/spec/anmelden/` | `anmelden` |
| – | `personenbezug` | Personal data: information and deletion per person (draft). | `rust/spec/personenbezug/` | none yet |
| – | `modellwahl` | Detected models and efforts per harness and provider, the rule "selectable" and the behaviour at the start (draft). | `rust/spec/modellwahl/` | `modellwahl` (sections 1, 2 and 4) |
| – | `bruecke` | The bridge that serves the browser view on `127.0.0.1` only (rules BR). | crate tests | `bruecke` |
| – | `dienst` | The core service: one terminal per session and a view for every viewer (rules DI). | crate tests | `dienst` |
| – | `traeger` | The carrier between terminal and state core. | crate tests | `traeger` |
| – | `zustandskern` | The state core of a session. | crate tests | `zustandskern` |
| – | `rasterauszug` | The screen extract that sends only what changed. | crate tests | `rasterauszug` |
| – | `seite` | The browser page and its surface. | `rust/spec/seite/` | `ansicht` |
| – | `halter` | Keys held outside the session on Windows, Linux and macOS. | `rust/spec/halter/` | `halter` (version 1: Linux step I, under Windows the start steps 0 to 4) |
| – | `klassenerbe` | A result inherits the class of its sources (draft). | `rust/spec/klassenerbe/` | none yet |
| – | `macos-einschluss` | Enclosure of an agent run on macOS. | `rust/spec/macos-einschluss/` | none yet |
| – | `windows-einschluss` | Enclosure of an agent run on Windows. | `rust/spec/windows-einschluss/` | none yet |
| – | `peerkanal` | Local channel with a check of the other side; versions 1 and 2. | `rust/spec/peerkanal/` | `peerkanal` (version 1) |
| – | `regelebenen` | Rule levels: company, group, user. | `rust/spec/regelebenen/` | `regelebenen` (version 2) |
| – | `gate` | The hook program `wb-gate`: it decides on a tool call of a harness before the call runs and answers in the format of that harness (draft). | `rust/spec/gate/` | none yet |
| – | `export-tor` | Export and push gate for company and customer repositories: agent files, block list, secrets, questions to persons, branch model, locked branches, AI labelling and draft mark, and the module of `gate` against push bypasses (draft; cases in `faelle-ausstehend/` until it is built). | `rust/spec/export-tor/` | none yet |
| – | `schreibtor` | Every write into the knowledge store goes through one gate. | `rust/spec/schreibtor/` | `schreibtor` |
| – | `braind` | The brain service: HTTP/1.1 on `127.0.0.1` for the browser of a person, sign-in through Forgejo, the rule R (room, reading class of the person, route of a chat) on every output, every write through `schreibtor`, the chat only through the registry and the model path, the operating switch and the log line `braind.zugriff` (draft). | `rust/spec/braind/` | `braind` (skeleton: types and interfaces, not built) |
| – | `paket` | Package build, delivery list and the check command of the installed package. | `rust/spec/paket/` | `werkbank-pruefen` |
| – | `vorfuehrung` | The demonstration as outside tests: steps, runner and its configuration. | `rust/spec/vorfuehrung/` | none (runner in Python) |
| – | `unterlagen` | The product documents: every statement about protection names the requirement whose outside test proves it, checked against the results of the same state; no command name of the old stack. | `rust/spec/unterlagen/` | none (checker in Python) |
| – | `kosten-auswertung` | Evaluation of the cost lines, budgets per project or customer with a warning, and the export for project billing; an option, off by default (built: `werkbank-kosten`). | `rust/spec/kosten-auswertung/` | `kosten` |
| – | `frist` | Every reader and writer of a socket with a time limit goes through one adapter: each call gets the time left as its limit, and one that `EINTR` interrupted is tried again while time is left (contract in `rust/crates/frist/README.md`). | crate tests | `frist` |
| – | `freigabe-anker` | The approval anchor outside the reach of agents: anchor root, anchor service with the approval key, signed rollout of the core with build and rollout certificates, confirmation by the orchestrator under its own account, human proof by a device, and the counterpart of hook and guard (draft; all cases `gebaut: false`). | `rust/spec/freigabe-anker/` | none yet |
| – | `uebergang` | Transition of a vault in schema 4: the class file of the admins (class per folder), rule file and class stamps outside the vault, the check command against the old state and the way back, byte for byte (draft). | `rust/spec/uebergang/` | `uebergang` (skeleton, no body built) |
| – | `sicherung` | Backup and checked restore of the installation: one encrypted file per backup, a positive list per system, restore into an empty check target through eight fixed stages, and the restore folder that a service takes over at its start. | `rust/spec/sicherung/` | `sicherung` (version 1: Linux; under Windows the restore folder of the decision point in `stelle`) |

"none yet" means that the cases exist and no crate of this workspace implements the contract so far. A note in brackets
after a crate names the part of the contract that the crate implements so far; the rest of the contract has no crate yet.
