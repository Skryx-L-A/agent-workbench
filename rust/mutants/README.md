# Exclusions of the mutation gate

`./gates.sh mutants` reads every file `mutants/<crate>.liste` of this folder. There is one file per crate, named after
its folder below `crates/`. The lists stood in `gates.sh` until 25.11.2026; three branches changed them on one day and
met in that file.

## Format

One entry per line:

```
<list> <kind> <pattern>
```

- `<list>` is one of three lists of the gate:
  - `erster`: left out of the first run only, which builds without the feature `pruefbau`. This is for code that stands
    only behind `cfg(feature = "pruefbau")` and code that is equivalent in the delivered build. The second run, with the
    feature, keeps these mutants.
  - `gleichwertig`: equivalent mutants, left out of both runs.
  - `testhilfe`: test help that is never delivered, left out of every run.
- `<kind>` is `re` (passed as `--exclude-re`, a regular expression on the name of the mutant) or `datei` (passed as
  `--exclude`, a glob on the file).
- `<pattern>` is the rest of the line, spaces included, without quotes. It starts with `crates/<crate>/` of its own
  file (or `^crates/<crate>/`). A pattern of the kind `re` may stand for the line and the column
  (`crates/<crate>/src/main.rs:[0-9]+:[0-9]+: replace seam -> Option<PathBuf> with None$`); it is then anchored by
  function and does not go stale when the line moves. That fits only when it matches exactly one mutant (measured with
  `cargo mutants --list -p <crate>`, with and without the pattern as `--exclude-re`); otherwise the entry keeps its line
  and column, with the reason in its comment.

## The seam rule

Since 29.11.2026 (decision of the orchestrator) the gate judges the first run of a crate with seams (`NAHT_CRATES` in
`gates.sh`) after the second run, with the feature `pruefbau`. A missed mutant of the first run counts as caught when the
second run caught the same mutant (same name, file, line, column and replacement) and the function of the mutant is the
same in both builds: neither it nor anything around it stands behind `cfg(feature = "pruefbau")` or
`cfg(not(feature = "pruefbau"))`. The gate checks this itself in `mutants.out/outcomes.json` and in the source; in doubt
the mutant stays missed. A timeout never counts this way. The header of the mutation gate in `gates.sh` has the details.

So `erster` is needed only for code whose function names the feature (a seam with `cfg` in its body, such as `seam` of
anmelden): the rule never counts its mutants, and the first run leaves them out.

alt: Before 29.11.2026 every missed mutant of the first run made the gate red, also when the second run caught it.

A line that starts with `#` is a comment; empty lines are skipped. Each entry has its reason in the comment lines above
it.

## Rules

- The gate is red, and names the file and the line, for a file whose name is no crate folder, an unknown list or kind,
  an empty pattern, a pattern of another crate, or a carriage return.
- A pattern with a line number that no longer fits leaves its mutant in the run. The run then reports it as missed and
  fails closed, unless the seam rule counts it; the entry is then moved to the new line, or anchored by function.
- A changed file in this folder selects the crate of its name for `WB_MUTANTS_BASIS`, in full.
- The exclusions of `.cargo/mutants.toml` (code behind `cfg(windows)` and `rangkern serve`) stay there: cargo-mutants
  reads that file itself.
