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
| – | `git-adapter` | The first provider adapter of the holder: git over HTTPS against a self-hosted Git server; the session holds only a placeholder, the holder swaps it for the token per target, and checks the git protocol, the branch model and the approval of each push (draft). | crate tests | `halter` (library, op `git.aufruf`, block `git` of `halter.json`, loopback front for the outside test); `modellweg` calls `git.aufruf` under Linux, not yet over the service part under Windows |
| – | `mcp-hub` | One MCP hub per session: the only MCP server of the harness, the list of tools read at every start and compared by itself, calls through the decision point and the key holder (draft). | `rust/spec/mcp-hub/` | `mcp-hub` (version 1: names, view and comparison of the list; no process yet) |
| – | `klassenerbe` | A result inherits the class of its sources (draft). | `rust/spec/klassenerbe/` | none yet |
| – | `macos-einschluss` | Enclosure of an agent run on macOS. | `rust/spec/macos-einschluss/` | none yet |
| – | `windows-einschluss` | Enclosure of an agent run on Windows. | `rust/spec/windows-einschluss/` | `winsys` (the Windows forms of the checks of the starter), `winpfad` (the path rule), `plattform` (the platform service), `plattform-helfer` (the admin helper), `dienstrahmen` (the service frame) and the Windows path of `lauf` and `start` |
| – | `peerkanal` | Local channel with a check of the other side; versions 1 and 2. | `rust/spec/peerkanal/` | `peerkanal` (version 1) |
| – | `regelebenen` | Rule levels: company, group, user; groups and roles from the identity service of the company (section 15.23). | `rust/spec/regelebenen/` | `regelebenen` (version 2) |
| – | `gate` | The hook program `wb-gate`: it decides on a tool call of a harness before the call runs and answers in the format of that harness (draft). | `rust/spec/gate/` | `gate` (the program `wb-gate`, its check command and the module `push` of `export-tor`) |
| – | `export-tor` | Export and push gate for company and customer repositories: agent files, block list, secrets, questions to persons, branch model, locked branches, AI labelling and draft mark, and the module of `gate` against push bypasses (draft; cases in `faelle-ausstehend/` until it is built). | `rust/spec/export-tor/` | `exporttor` (the stages, the program, the hook `pre-push`, the hook `pre-receive` on the git server and the start check; the cases still in `faelle-ausstehend/` are not built) |
| – | `schreibtor` | Every write into the knowledge store goes through one gate. | `rust/spec/schreibtor/` | `schreibtor` |
| – | `braind` | The brain service: HTTP/1.1 on `127.0.0.1` for the browser of a person, sign-in through Forgejo, the rule R (room, reading class of the person, route of a chat) on every output, every write through `schreibtor`, the chat only through the registry and the model path, the operating switch and the log line `braind.zugriff` (draft). | `rust/spec/braind/` | `braind` (skeleton: types and interfaces, not built) |
| – | `paket` | Package build, delivery list and the check command of the installed package. | `rust/spec/paket/` | `werkbank-pruefen` |
| – | `vorfuehrung` | The demonstration as outside tests: steps, runner and its configuration. | `rust/spec/vorfuehrung/` | none (runner in Python) |
| – | `unterlagen` | The product documents: every statement about protection names the requirement whose outside test proves it, checked against the results of the same state; no command name of the old stack. | `rust/spec/unterlagen/` | none (checker in Python) |
| – | `kosten-auswertung` | Evaluation of the cost lines, budgets per project or customer with a warning, and the export for project billing; an option, off by default (built: `werkbank-kosten`). | `rust/spec/kosten-auswertung/` | `kosten` |
| – | `frist` | Every reader and writer of a socket with a time limit goes through one adapter: each call gets the time left as its limit, and one that `EINTR` interrupted is tried again while time is left (contract in `rust/crates/frist/README.md`). | crate tests | `frist` |
| – | `freigabe-anker` | The approval anchor outside the reach of agents: anchor root, anchor service with the approval key, signed rollout of the core with build and rollout certificates, confirmation by the orchestrator under its own account, human proof by a device, and the counterpart of hook and guard (draft; all cases `gebaut: false`). | `rust/spec/freigabe-anker/` | `anker` (first cut: the platform-free core of the anchor service, the start checks, the rollout steps A1 to A12 against a platform trait, the client and the check command; every case still `gebaut: false`) |
| – | `uebergang` | Transition of a vault in schema 4: the class file of the admins (class per folder), rule file and class stamps outside the vault, the check command against the old state and the way back, byte for byte (draft). | `rust/spec/uebergang/` | `uebergang` (program with the commands plan, apply, check and rollback; all 68 visible cases green; hidden cases and mutants not built; entry `wb uebergang` not built) |
| – | `brain-hooks` | The hooks of the knowledge store in a harness: the interface and the recall through the search socket (draft). | `rust/spec/brain-hooks/` | `such-mcp` (the recall, `such-mcp hook recall`) |
| – | `fremdlaufzeit` | The foreign runtimes delivered with the package: the check of a Node version and the way a new version comes into the package (draft). | `rust/spec/fremdlaufzeit/` | none (a tool of the package upkeep in Python: `rust/paket/fremdlaufzeit.py`) |
| – | `kernabbild` | The limit of core images of a program and the planned seccomp hardening of its child (plan). | – (no contract yet; the limit is described in `rust/crates/kernabbild/`) | `kernabbild` (the limit), `kernsperre` (the filter) |
| – | `mutationskatalog` | The mutation catalogue and the check of every read file for owner and mode (draft). | `rust/spec/mutationskatalog/` | none (checked by `katalog-pruefen.py` and `gegenprobe.sh` in the gate `vertraege`) |
| – | `runner` | The runner at the work computer: it takes a run assigned by the server and hands it to the core service (draft). | `rust/spec/runner/` | `runner` |
| – | `sicherung` | Backup and checked restore of the installation: one encrypted file per backup, a positive list per system, restore into an empty check target through eight fixed stages, and the restore folder that a service takes over at its start. | `rust/spec/sicherung/` | `sicherung` (version 1: Linux; under Windows the restore folder of the decision point in `stelle`) |
| – | `vergabe` | The assignment point on the company server: coupling, assignment, abort, outcome and revocation (draft). | `rust/spec/vergabe/` | `vergabe` (the pure core) |
| – | `welt` | The agent carrier: worlds, agents, tickets, questions and messages. | `rust/spec/welt/` | `welt` (the core), `weltdienst` (the store) |
| 10 | `wissensquellen` | Existing knowledge stores of a person, several and of different kinds: sign-up, class and customer of each source and area through `datentor`, read only unless writing is set, the handovers to the stages behind (prepared document, separate rating `wb-bewertung/1`, hit with origin) and the adapters for a Markdown vault in Git, for the text files of a Git repository (limit per file, text kinds, no binary files) and the interface for a wiki behind a tool server (draft). | `rust/spec/wissensquellen/` | `wissensquellen` (the library; no program yet; the adapters `markdown-vault` and `git-repo`, the checks of the stages) |

"none yet" means that the cases exist and no crate of this workspace implements the contract so far. A note in brackets
after a crate names the part of the contract that the crate implements so far; the rest of the contract has no crate yet.
