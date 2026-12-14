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
- `<kind>` is `re` (passed as `--exclude-re`, a regular expression on the name of the mutant), `datei` (passed as
  `--exclude`, a glob on the file) or `skip` (no exclusion; it names the place of a `mutants::skip`, see below).
- `<pattern>` is the rest of the line, spaces included, without quotes. It starts with `crates/<crate>/` of its own
  file (or `^crates/<crate>/`). A pattern of the kind `re` may stand for the line and the column
  (`crates/<crate>/src/main.rs:[0-9]+:[0-9]+: replace seam -> Option<PathBuf> with None$`); it is then anchored by
  function and does not go stale when the line moves. That fits only when it matches exactly one mutant (measured with
  `cargo mutants --list -p <crate>`, with and without the pattern as `--exclude-re`); otherwise the entry keeps its line
  and column, with the reason in its comment.

## Exactly one mutant per pattern

Every pattern of the kind `re`, anchored by line and column or by function, must match exactly one mutant of its crate
(decision of the orchestrator, 10.12.2026). The gate counts it with cargo-mutants itself before any run: the mutants of
`cargo mutants --list -p <crate>` without the exclusions of the lists, less those with the one pattern as
`--exclude-re` (`./gates.sh mutants-muster` prints the count of every pattern of every list). A pattern that matches no
mutant has gone stale and leaves out nothing; one that matches more leaves out a second mutant without a word. Entries
of the kind `datei` are not counted.

A pattern on a file that one of the `exclude_globs` of `.cargo/mutants.toml` leaves out (a file only another platform
compiles, such as `crates/dienst/src/sys/windows.rs`) is counted against a second pair of lists, made with `--no-config`
(`--list` and `--list --exclude-re <pattern>`): with the file, cargo-mutants lists no mutant of that file, and such a pattern
would always match 0 mutants. The gate tells which patterns these are by the file part alone. That is the pattern from after
a leading `^` up to the first `:`, with `\.` read as `.`. If the file part still holds a regex character (`[`, `(`, `*`, `+`,
`?`, `|`, `{` or `\`), the gate does not guess: the pattern is counted with the file, as before. Otherwise the file part must
fit one glob of `exclude_globs` (`*` also across `/`; braces are not read). The list without the file is made at most once per
crate, and only when a pattern needs it. The line of such a pattern says `(counted without .cargo/mutants.toml: excluded
file)`. Everything else stays: the count must be exactly one (or the number of the line `# treffer:`), and a list that cannot
be made is red (fail closed). The pattern still leaves out nothing in a run on Linux, where the file is not compiled; the entry
is a record for the run on the Windows test machine.

alt: Until 13.12.2026 every pattern was counted with `.cargo/mutants.toml`, so an entry on an excluded file matched 0 mutants
and the gate was always red for it.

An exception names its number. A comment line directly above the entry, with nothing between them, says how many
mutants the pattern matches and why:

```
# treffer: <n> <reason>
<list> re <pattern>
```

`<n>` is a number from 2 to 999999 (at most six digits), `<reason>` is not empty. The gate then requires exactly `<n>`
mutants, so the exception fails closed as well: a moved line or one more `|` in the lines of the pattern changes the
count, and the gate is red before any run. Not always: when one more `|` moves the last one beyond a range of lines of
the pattern (`(2[6-9]|3[0-6]):5`), the count can stay the same; the new mutant then stays in the run, which reports it as
missed (fail closed, but in the run and not before it). Example
(`winsys.liste`): `# treffer: 11 the eleven `|` of the constant `LESER_VERBOTEN` (twelve flags), one per line`.

alt: Until 10.12.2026 only the patterns anchored by function were counted, and a pattern by line that no longer fitted
left its mutant in the run without a word from the lists.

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
  an empty pattern, a pattern of another crate, a carriage return, or a line `# treffer:` that is not
  `# treffer: <n> <reason>` with a number from 2 to 999999 and a reason, or that does not stand directly above an entry
  of the kind `re`.
- The gate is red, and names the file, the line, the pattern, the count and the mutants matched, for a pattern of the
  kind `re` of a crate that runs that matches another number of mutants than one (or than the number of its line
  `# treffer:`), and when that count cannot be made (fail closed). It is red before any run of cargo-mutants.
- A pattern with a line number that no longer fits mostly matches no mutant, and the gate is red before the run of its
  crate; the entry is then moved to the new line when that line stands word for word as before, or removed. The gate
  counts; it does not check which mutants a pattern matches. A pattern that now matches exactly one other mutant (or as
  many as its line treffer says) stays green: it leaves that mutant out of the run, and the mutant it was meant for
  stays in the run, which reports it as missed unless the seam rule counts it. A pattern without a function name (the
  `|` of a constant) is the likeliest case.
  alt: until 10.12.2026 such a pattern left its mutant in the run, which reported it as missed unless the seam rule
  counted it.
- Each run of a crate gets the entries of the list of that crate only, never those of another list: the count sees
  the mutants of its own crate only, and a pattern with `|` on its top level could else leave out the mutants of another
  crate in its run without being counted.
- A changed file in this folder selects the crate of its name for `WB_MUTANTS_BASIS`, in full.
- `.cargo/mutants.toml` holds only whole files that another platform compiles, as `exclude_globs`; cargo-mutants reads that
  file itself in every run. The gate allows there only comments, empty lines, the line `exclude_globs = [`, lines of one glob
  each as `"<glob>",` in double quotes without a backslash, and the line `]`. Every other line is red before any count and any
  run, with its number: another key (`exclude_re`, `examine_re`, `examine_globs`, `skip_calls`, or one of a later version) could
  leave out mutants that no count sees, because the lists of the count are made with that file. A pattern on the names belongs
  in the list of its crate, where it is counted. A file that cannot be read is red.
  Each glob must also be one entry of `MUTANTS_GLOBS` in `gates.sh` (a list of words, seven entries). A glob that is not an
  entry is red with its line, before any count and any run. So a new glob changes `gates.sh`, which selects every security
  crate in full and gets its review. The gate checks the list itself: a star only in `crates/*/src/sys/windows.rs`, and `**`,
  `?` and `[` nowhere.
  alt: until 13.12.2026 every line `"<glob>",` was allowed, and a glob such as `crates/anmelden/src/*.rs` could leave out the
  mutants of a whole crate without any count seeing it.
  alt: until 10.12.2026 the file also held nine patterns `exclude_re` (`portable_key` without an anchor, for every crate); they
  stand in `peerkanal.liste`, `stelle.liste`, `such-mcp.liste` and `rangkern.liste`, the one of `ordner_windows.rs` is a glob.
- cargo reads its config files in every run of cargo-mutants (the counts, `--list` and the runs), and a `[build]`, `[env]`,
  `rustc-wrapper`, `runner` or `linker` there would change what is built and tested, as `RUSTFLAGS` would (the gate removes
  the variables; `mutants_cargo`). So `rust/.cargo/config.toml` holds only comments, empty lines and the two lines of
  `MUTANTS_CONFIG_ZEILEN` in `gates.sh` (the target of the Windows package); every other line is red with its number. The gate
  is red with the path as well when one of these exists: the older name `config` in `rust/.cargo/`, `config.toml` or `config` in
  `CARGO_HOME` (the tool folder), `.cargo/config.toml` or `.cargo/config` in a parent folder of `rust/` up to `/`, and the
  same in `TMPDIR` (or `/tmp`) and its parents, where cargo-mutants builds its copy (all paths resolved with `cd -P`). So an
  install below a home folder with `~/.cargo/config.toml` is red. Red before any count and any run.
  alt: until 13.12.2026 cargo read such files without a word.
- Every call of cargo in the mutation gates runs under `env -i` with one fixed list of variables (`PATH`, `HOME`, `RUSTUP_HOME`,
  `CARGO_HOME`, `RUSTUP_AUTO_INSTALL`, `LANG`, `LC_ALL`, and `TMPDIR`, `CARGO_BUILD_JOBS`, `WB_TEST_JOBS` when set): the calls of
  cargo-mutants, the build of `einschluss-weiter` and every `cargo metadata`. So `RUSTFLAGS`, `CARGO_ENCODED_RUSTFLAGS`,
  `CARGO_BUILD_RUSTFLAGS` and `CARGO_PROFILE_*` of the caller reach none of them. `CARGO_TARGET_DIR` and `CARGO_BUILD_TARGET_DIR`
  go, when set, to the build of `einschluss-weiter` and to `cargo metadata` alone, so the program lies where `cargo metadata`
  names it; they must be absolute paths, else the gate is red before any call of cargo.
  alt: until 13.12.2026 the build of `einschluss-weiter` and `cargo metadata` inherited the environment of the caller.

## `mutants::skip` in a security crate

An attribute `mutants::skip` (also within `cfg_attr`) leaves a function out of every run of cargo-mutants and out of every
count, and no pattern sees it. So each place in a security crate (`MUTANTS_PFLICHT` in `gates.sh`) needs an entry in the
list of its crate:

```
# the reason: why no test of the gate can fail for a change in this function
gleichwertig skip crates/<crate>/<file>:<line>
```

The entry stands in the list `gleichwertig`, names the line of the attribute, and a comment line with the reason stands
directly above it. The gate looks in every `.rs` file below `crates/` for `mutants`, `::` and `skip` (blanks and line breaks
between are allowed; a match in a comment counts too) before any count and any run. It is red, with the place, for a match
in a security crate without an entry, for an entry whose line carries no match (a line that has moved), for an entry
outside `gleichwertig` and for an entry without its comment line. In a crate that is no security crate the attribute needs
no entry. The kind `skip` is no exclusion: it is never passed to cargo-mutants and never counted.
alt: until 13.12.2026 the gate did not look for the attribute, and a `mutants::skip` in a security crate left a function
out of the gate without a word.

## Debug info 0 (`MUTANTS_OHNE_DEBUG`)

The calls of cargo-mutants of the crates in `MUTANTS_OHNE_DEBUG` (`gates.sh`) build with `CARGO_PROFILE_DEV_DEBUG=0`: their
builds write about a third less to disk. A crate joins that list only with its own measurement: the md5 of its sorted lists
`caught`, `missed` and `unviable` of a full run, equal with and without debug info. The measurement stands here, one line per
crate that starts with `- <crate>: ` and holds `caught <n> <md5>`, `missed <n>` (and its md5 when the list is not empty) and
`unviable <n> <md5>`. The gate is red before any count and any run for a crate of the list without such a line. The state of the
measurement is described, never a commit: cargo-mutants 27.1.0, development with the package of the mutation environment, 12.12.2026.

- frist: caught 48 e1143b941c0763aad404a38d051251f3, missed 0, unviable 28 079ee21b64c7658cea1926234a878747
- anmelden: caught 341 7abc270fad32674a27d0c772ec3ff096, missed 183 7f073130bec8a22afcd808ce1de4c6d2, unviable 39 a1564d9860bf0af02027a394cd60bda6
  (the first run, without the feature `pruefbau`; the second run with it: caught 526 2fcd6d0816699ec503eba06bbc72027e, missed 0, unviable 39)

## lauf with the feature `pruefbau` outside the gate

The tests `tests/einschluss.rs` and `tests/paket.rs` of lauf start the program `einschluss-weiter` of the crate
einschluss. Since 03.12.2026 they build it themselves when it is neither next to the test program nor named in
`LAUF_TEST_WEITER` (`crates/lauf/tests/vorbau/mod.rs`): once per test program, `--locked` and `--offline`, in
`<target>/vorbau-weiter`. A direct call such as `cargo mutants -p lauf --features pruefbau --in-diff <diff>` therefore
starts with a green baseline without a build beforehand (measured on peer, 03.12.2026). The gate still builds the
program first and names it in `LAUF_TEST_WEITER`; a set `LAUF_TEST_WEITER` goes first.

Mutants of lauf are start code and run only in the enclosure on peer. The test world of lauf lies below `$HOME/.cache`
(`crates/lauf/tests/gemeinsam/mod.rs`), so the home inside the enclosure must be writable. An enclosure that gives a
writable throw-away home needs nothing more. Fallback for an older form of the enclosure that binds the real home
read-only: the call names a home below the root of the enclosure, for the cargo call only:

```
bash <enclosure script> /var/tmp/<name> env HOME=/var/tmp/<name>/heim cargo mutants -d /var/tmp/<name>/rust \
  -p lauf --no-shuffle --features pruefbau --in-diff /var/tmp/<name>/lauf.diff --output /var/tmp/<name>/m
```

The folder `/var/tmp/<name>/heim` must exist before the call. With a read-only home and without this fallback, the
tests end red at `gemeinsam/mod.rs` with "Read-only file system" (measured on peer, 03.12.2026).
