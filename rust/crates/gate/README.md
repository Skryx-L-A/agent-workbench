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
| `src/programm.rs` | the shell: rules file, stdin, the watch of 2000 ms, panic as `gate.intern` |
| `src/pruefen.rs` | the check command `pruefen --harness copilot --ordner <pfad>` with its two probes |
| `src/json.rs` | the strict JSON reader without duplicate keys (copy of `datentor`) |

## Decisions of the build

- The limit of 2000 ms is an own watch on every platform: a thread sleeps until the end and then writes `gate.frist` and ends the
  process, unless the decision was written first (section 6.3 left the choice to the build). No `unsafe`, no signal, no `src/sys`.
- A path that starts with a single `\` lies outside (contract, section 5.3, point 2, addendum of the build).

## Tests

- `tests/faelle.rs` runs every probe of the cases with `plattform` `beide` (and `posix` outside Windows) against the built
  program, with the rule of G-16 on every probe. Probes of a VM (G-19) and the cases of the shells (G-21, G-22) do not run here.
- `tests/pruefen.rs` (Unix): stand-ins of a hook program for the probes of the check command, and the form of entries and files.
- `tests/programm.rs`: the limit of the rules file, the version line, `nach` and `start` with stdin held open.

For a run on another machine (the Windows VM of G-23) the test of the cases reads `GATE_FAELLE` (the case folder),
`GATE_PROGRAMM` (the program) and `GATE_ARBEIT` (a folder for its files).
