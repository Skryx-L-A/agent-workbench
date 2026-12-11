# gate

The hook program `wb-gate`. The contract is `rust/spec/gate/README.md`; its cases are `rust/spec/gate/faelle/`.

## Parts

| File | Content |
|---|---|
| `src/kern.rs` | the core `entscheide(regeln, ereignis)`: the tool tables per harness and stages 5 to 11 of the contract |
| `src/pfad.rs` | the lexical path rule of section 5.3, the same on every platform |
| `src/regeln.rs` | the fixed default and the rules file of version 1, which only makes the default stricter |
| `src/eingabe.rs` | the reader of stdin in the formats `copilot` and `wb` |
| `src/aufruf.rs`, `src/ausgabe.rs`, `src/code.rs` | the call, the lines and the codes with their exit codes |
| `src/programm.rs` | the shell: rules file, stdin, the watch of 2000 ms, the panic hook (`gate.intern`), the exit code of a line without a reader |
| `src/sys/` | whether stdout reaches a reader: the null device under Unix, a missing handle under Windows (`src/sys/windows.rs`); the one write of the report channel (a Unix stream socket; nothing under Windows) |
| `src/melden.rs` | the report channel of `--melden <ort>` (section 15.3): the line in its own thread, a wait of at most 200 ms |
| `src/pruefen.rs` | the check command `pruefen --harness copilot --ordner <pfad> [--melden <ort>]` with its two probes |
| `src/json.rs` | the strict JSON reader without duplicate keys (copy of `datentor`) |

## Decisions of the build

- The limit of 2000 ms is an own watch on every platform: a thread sleeps until the end and then writes `gate.frist` and ends the
  process, unless the decision was written first (section 6.3 left the choice to the build). No `unsafe`, no signal.
- A path that starts with a single `\` lies outside (contract, section 5.3, point 2, addendum of the build).
- A panic is answered by a panic hook, the same with `panic = "unwind"` and `panic = "abort"` (section 5.1). Without a format
  (check command, `--version`) it ends with rc 70 and `wb-gate: gate.intern` (addendum of the build).
- The places of a test panic stand behind `cfg(test)` and the feature `pruefbau`; the package builds without both.
- The report channel (section 15.3) sends after the answer is written: for `vor` the line of stderr, for `start` and `nach`
  the line `gesehen` after stdin is read. Connect and write run in their own thread; the main thread waits for it at most
  200 ms and never past the limit, then ends with the exit code of the decision. The watch and the panic hook never send.
  Under Windows the option is taken and nothing is sent.

## Tests

- `tests/faelle.rs` runs every probe of the cases with `plattform` `beide` (and `posix` outside Windows) against the built
  program, with the rule of G-16 on every probe. Probes of a VM (G-19) and the cases of the shells (G-21, G-22) do not run here.
  The stand-in of the report channel (section 15.4.1) lives below a short fresh folder `/tmp/wbg-<pid>-<n>`; the kind
  `rueckstau_voll` needs `python3`, which binds a socket with a backlog of 1 and fills it.
- `tests/pruefen.rs` (Unix): stand-ins of a hook program for the probes of the check command, and the form of entries and files;
  with `--melden` the entries that count and the probes without the pair.
- `tests/programm.rs`: the limit of the rules file, the version line, `nach` and `start` with stdin held open, and a
  refusal of copilot whose line reaches no reader (pipe without a reader, closed stdout, null device; Unix).
- The unit tests of `src/programm.rs` also hold the report thread for good (`WB_GATE_TESTHALT_MELDEN`): the program ends
  after 200 ms with the answer of the decision.
- `tests/panik.rs` (feature `pruefbau`): a panic of the main thread, of the watch and of both; `GATE_PROGRAMM` may name a build
  with `panic = "abort"`. The unit tests of `src/programm.rs` run the same panics in a child process without the feature.

For a run on another machine (the Windows VM of G-23) the test of the cases reads `GATE_FAELLE` (the case folder),
`GATE_PROGRAMM` (the program) and `GATE_ARBEIT` (a folder for its files).
