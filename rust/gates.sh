#!/usr/bin/env bash
# gates.sh -- the build gates of the Rust workspace, one script, one exit code per gate.
#
#   ./gates.sh fmt        cargo fmt --check
#   ./gates.sh clippy     cargo clippy, every warning is an error
#   ./gates.sh test       under Linux first the probe `unshare -Ur true` (red with exit 127 and the diagnosis, no test runs, when it
#                         fails); then cargo test --no-fail-fast, its test programs side by side (WB_TEST_JOBS, default 4); then the
#                         seam tests (`--test naht`) of the delivered programs without any feature, as the package
#                         builds them (rust/paket.sh)
#   ./gates.sh licenses   cargo-deny (licences, bans, sources) and a CycloneDX SBOM per crate
#   ./gates.sh notices    every row of "Code taken from other projects" in README.md has its notice
#                         (file or file head, names the SPDX id, ships in `cargo package --list`);
#                         a file under crates/*/src with a foreign licence head that no row lists is red;
#                         a crate with a bin target and a row runs each bin with `--licenses`: exit 0, and
#                         each notice file of its rows appears in the output byte for byte
#   ./gates.sh vertraege  the checkers and the case builders of every contract below spec/ (rust/spec/<name>/), one after
#                         the other, in a mktemp copy: `pruefen.py` with jsonschema (uv, offline, pinned version), a
#                         rebuild of the cases must give no difference, the mutation catalogue checks; no uv, no node or
#                         no jsonschema in the uv cache is red (exit 127), never skipped; as a second step the
#                         unit tests of the runner (the previous implementation*.py) under `env -i` with their own
#                         HOME, short TMPDIR and fixed PATH; every skipped test is counted and printed; as a third step the
#                         tests of the page (seite/test/lauf.sh, node) and of the recorder (the previous implementation*.py,
#                         `python3 -I -B`), no node is red, never skipped (decision of the orchestrator, 02.12.2026; alt: two steps,
#                         these tests ran by hand only); in the same step the comparison of the copied lints of a crate with
#                         [workspace.lints] (tools/test_lints_abgleich.py; decision of the orchestrator, 02.12.2026; alt: no
#                         check, a copy could differ silently); as a fourth step a fresh wasm build of the browser view equals
#                         the checked-in output (ansicht/test/gleichheit.sh); no wasm32-unknown-unknown, no wasm-bindgen of the
#                         pinned version or no node is red (exit 127), never skipped; not on macOS, one line says so (decision of
#                         the orchestrator, 02.12.2026; alt: the comparison ran by hand only)
#   ./gates.sh mutants    cargo-mutants, one run per crate (`-p`), one after the other; red if a mutant of a security
#                         crate (MUTANTS_PFLICHT) survives or times out, a run fails, or a security crate caught no
#                         mutant; the other crates only report (target/mutants/bericht.tsv). A second run covers the
#                         crates with seams (NAHT_CRATES) with the feature `pruefbau`. WB_MUTANTS_BASIS=<git ref> runs
#                         only the crates changed since the merge base with it, each limited to the changed lines
#                         (`--in-diff`); without it every security crate runs, in full. A changed file whose reader is
#                         another gate (TORLESER in MUTANTS_PLAN_PY: paket.sh, the gate paket) runs that gate, no crate;
#                         before any run, every pattern of the kind `re` of mutants/<crate>.liste of a crate that runs must
#                         match exactly one mutant of `cargo mutants --list`, or the number <n> of a line `# treffer: <n>
#                         <reason>` directly above it, else red with file, line, pattern, count and the mutants matched
#                         (decisions of the orchestrator, 10.12.2026; alt: first only the patterns anchored by function
#                         were counted, before that none, and a pattern could leave out a second mutant or none)
#   ./gates.sh paket      the checker of the delivered foreign files (`paket/bau.py fremd`) for every platform below paket/ whose
#                         positive list has a line with a foreign source (`fremd:` or `fremd-ordner:`); red if one check is red or
#                         if a positive list cannot be read; green with a note if no platform has such a line; then the unit tests
#                         of the package build (`paket/test_bau.py`, red if missing or not exit 0; decision of the orchestrator,
#                         02.12.2026; alt: only the checkers). Part of `all`, after `vertraege`.
#   ./gates.sh advisories  the merge mode: `cargo deny check advisories` against the pinned local copy of the RustSec database
#                         in $CARGO_HOME/advisory-dbs, without network (tools/advisories-erneuern.sh renews it, with network,
#                         outside the gate); a finding is a report: YELLOW (exit 10, one line) when a vulnerability is found or
#                         the copy is missing or fetched more than 14 days ago; red only when the copy is tampered with (the pin
#                         does not fit), an exception in deny.toml lacks reason and date, or the check does not give a result;
#                         the last gate of `all`, whose exit code a yellow result does not change
#   ./gates.sh advisories-streng  the mode of the delivery build (paket.sh) and the export (publish/baue-repo.sh): a vulnerability,
#                         an unsound advisory, a missing, old or tampered copy is red; unmaintained, notice and yanked are listed,
#                         never red (decision of the orchestrator, 08.12.2026; alt: unsound was listed and never red here too)
#   ./gates.sh advisories-pin  not a gate: only the checks of the copy against its pin, no cargo-deny run
#   ./gates.sh mutants-plan  not a gate: prints which crates `mutants` would run, starts no cargo-mutants
#   ./gates.sh mutants-list  not a gate: `cargo mutants --list` for each run of the plan, with its count
#   ./gates.sh mutants-muster  not a gate: the check of every pattern of the kind `re` for every list of mutants/, one line
#                         per pattern with its count (tools/muster-gegenprobe.sh is its counter-test)
#   ./gates.sh all        every gate in this order; prints one line per gate
#   ./gates.sh tools      not a gate: checks the tool folder (~/.local/share/wb-rust-werkzeuge), the toolchain
#                         and the three tools in their pinned versions; every gate makes the same checks first
#
# Exit codes: 0 green; 10 yellow (only `advisories`, a report, not red); the exit code of the failing tool for a single gate (at least 1);
# 1 for `all` when any gate is red; 64 usage error; 127 the tool folder, the toolchain or a required tool
# is missing or has another version than pinned (for `advisories-streng` and `advisories-pin`: the database copy or its pin is missing).
# The script works from its own directory and writes only below it (target/, sbom/).
# The notices gate writes only its cargo build (target/) there; its scratch files live in a mktemp directory, as do those of the
# unit tests of the gate paket.
# Runs on bash 3.2 (macOS) and current bash; no associative arrays.

set -u
set -o pipefail

HERE="$(cd "$(dirname "$0")" && pwd)" || exit 64
cd "$HERE" || exit 64

GATES="fmt clippy test licenses notices mutants"
# The gate `vertraege` follows `mutants` in `all`; it is added in its own line, so the line above keeps its form.
GATES="$GATES vertraege"
# The gate `paket` follows `vertraege` in `all` (decision of the orchestrator, 01.12.2026); its own line, as above.
GATES="$GATES paket"
# The gate `advisories` is the last one in `all`; again its own line.
GATES="$GATES advisories"
# Test seam: WB_GATES_LISTE replaces the list of `all` only while WB_TESTUMGEBUNG=1 (tools/advisories-gegenprobe.sh runs `all` with the
# one gate `advisories` to see that a yellow result does not turn `all` red).
if [ "${WB_TESTUMGEBUNG:-}" = "1" ] && [ -n "${WB_GATES_LISTE:-}" ]; then GATES="$WB_GATES_LISTE"; fi

# ---- fixed places of three helpers --------------------------------------------
# Three helpers live in fixed folders below ~/.local/share, outside every scratch folder that is cleaned:
#   wb-uv-cache/         the uv cache that holds jsonschema (gate `vertraege`, which runs `uv --offline`); the gate chooses it
#                        itself (vertraege_uv_cache_waehlen) and only when it holds jsonschema in the pinned version
#   wb-pwsh-<version>/   PowerShell 7 (paket/test_rueckweg.py, RW-W*, reads WB_PWSH)
#   wb-ms-playwright/    the Playwright browsers of the pinned Playwright (gate `vertraege`, laeufer test_sitzung_klick;
#                        PLAYWRIGHT_BROWSERS_PATH)
# A folder is used only when it exists and the variable is not set; a variable set by the caller always wins.
# A missing folder changes nothing: the check that needs it stays red (exit 127 or a failed test), it is never skipped.
# Without HOME (env -i with a PATH only) none of the folders is set and the script goes on: the usage text and every check
# that needs no helper work as before, and a check that needs a helper stays red.
# WB_PWSH: no gate runs paket/test_rueckweg.py yet (OPEN 61 i of rust/spec/paket/README.md); the variable is set for the day
# a gate does, and for a run of that file by hand.
WB_PWSH_VERSION="7.7.1"
if [ -n "${HOME:-}" ]; then
  if [ -z "${WB_PWSH:-}" ] && [ -x "$HOME/.local/share/wb-pwsh-$WB_PWSH_VERSION/pwsh" ]; then
    WB_PWSH="$HOME/.local/share/wb-pwsh-$WB_PWSH_VERSION/pwsh"
    export WB_PWSH
  fi
  if [ -z "${PLAYWRIGHT_BROWSERS_PATH:-}" ] && [ -d "$HOME/.local/share/wb-ms-playwright" ]; then
    PLAYWRIGHT_BROWSERS_PATH="$HOME/.local/share/wb-ms-playwright"
    export PLAYWRIGHT_BROWSERS_PATH
  fi
fi

# ---- tool place -----------------------------------------------------------
# The gates run only with the tools of one fixed folder, never with a cargo found in PATH (Homebrew, mise,
# a rustup of the user). The folder is made by tools/werkzeuge-installieren.sh and holds
#   rustup/  RUSTUP_HOME with the toolchain of rust-toolchain.toml
#   cargo/   CARGO_HOME (cargo, rustc and the other proxies in cargo/bin)
#   tools/   `cargo install --root` of cargo-deny, cargo-cyclonedx and cargo-mutants (tools/bin)
# PATH, RUSTUP_HOME and CARGO_HOME are set for this script only; no shell profile is touched.
# The folder is fixed below. WB_RUST_WERKZEUGE_ORT replaces it only while WB_TESTUMGEBUNG=1 (test seam).
# A missing folder, a missing toolchain or a tool of another version stops the gate with exit 127.
# The versions are pinned here, in tools/werkzeuge-installieren.sh and in README.md; the toolchain
# version is the channel of rust-toolchain.toml. test-rust-werkzeuge.sh holds the copies together.
TOOL_DENY="0.21.0"
TOOL_CYCLONEDX="0.5.10"
TOOL_MUTANTS="27.1.0"
TOOLS_ITEMS="toolchain deny cyclonedx mutants"
TOOLS_ORT=""
TOOLS_ENV_READY=0

tools_default_ort() {
  if [ "${WB_TESTUMGEBUNG:-}" = "1" ] && [ -n "${WB_RUST_WERKZEUGE_ORT:-}" ]; then
    printf '%s\n' "$WB_RUST_WERKZEUGE_ORT"
  else
    printf '%s\n' "${HOME:-}/.local/share/wb-rust-werkzeuge"
  fi
}

# Sets TOOLS_ORT, RUSTUP_HOME, CARGO_HOME and PATH, once. Exit 127 with a message when the folder is missing.
tools_prepare() {
  [ "$TOOLS_ENV_READY" -eq 1 ] && return 0
  local ort
  ort="$(tools_default_ort)"
  case "$ort" in
    /*) ;;
    *) echo "gates.sh: the tool folder '$ort' is not an absolute path (HOME not set?)" >&2; return 127 ;;
  esac
  if [ ! -d "$ort" ]; then
    echo "gates.sh: tool folder $ort not found; install it with: bash $HERE/tools/werkzeuge-installieren.sh --install --target $ort (README.md, section Tools)" >&2
    return 127
  fi
  TOOLS_ORT="$ort"
  unset RUSTUP_TOOLCHAIN CARGO RUSTC RUSTDOC RUSTFMT RUSTC_WRAPPER RUSTC_WORKSPACE_WRAPPER CARGO_INSTALL_ROOT CARGO_BUILD_RUSTC
  # The config forms of the same tools (cargo reference, environment variables and config: build.rustc-wrapper,
  # build.rustc-workspace-wrapper, build.rustdoc), the target (build.target) and, for every target, its linker and the
  # runner that starts each test program (target.<tuple>.linker and .runner). test_parallel sets its own runner per call.
  unset CARGO_BUILD_RUSTC_WRAPPER CARGO_BUILD_RUSTC_WORKSPACE_WRAPPER CARGO_BUILD_RUSTDOC CARGO_BUILD_TARGET
  local v
  for v in $(compgen -e); do
    case "$v" in CARGO_TARGET_*_LINKER|CARGO_TARGET_*_RUNNER) unset "$v" ;; esac
  done
  export RUSTUP_HOME="$ort/rustup" CARGO_HOME="$ort/cargo" RUSTUP_AUTO_INSTALL=0
  PATH="$ort/cargo/bin:$ort/tools/bin:$PATH"
  export PATH
  TOOLS_ENV_READY=1
}

tools_channel() {
  sed -n 's/^channel[[:space:]]*=[[:space:]]*"\([^"]*\)".*/\1/p' rust-toolchain.toml 2>/dev/null | head -n 1
}

# One item of TOOLS_ITEMS: prints the reason to stderr and returns 127 when it is missing or of another version.
tools_item() {
  tools_prepare || return
  local item="$1" ort="$TOOLS_ORT" want out chan found dir resolved
  case "$item" in
    toolchain)
      chan="$(tools_channel)"
      if [ -z "$chan" ]; then
        echo "gates.sh: rust-toolchain.toml names no channel; the toolchain version is unknown" >&2
        return 127
      fi
      found=""
      for dir in "$ort/rustup/toolchains/$chan"-*; do
        [ -d "$dir" ] && found="$dir"
      done
      if [ -z "$found" ]; then
        echo "gates.sh: toolchain $chan not found in $ort/rustup; run tools/werkzeuge-installieren.sh --install --target $ort" >&2
        return 127
      fi
      resolved="$(command -v cargo 2>/dev/null)"
      if [ "$resolved" != "$ort/cargo/bin/cargo" ]; then
        echo "gates.sh: cargo resolves to '${resolved:-nothing}', not to $ort/cargo/bin/cargo" >&2
        return 127
      fi
      out="$(cargo --version 2>&1 | head -n 1)"
      case "$out" in
        "cargo $chan "*) ;;
        *) echo "gates.sh: cargo reports '$out', expected version $chan (rust-toolchain.toml)" >&2; return 127 ;;
      esac
      out="$(rustc --version 2>&1 | head -n 1)"
      case "$out" in
        "rustc $chan "*) ;;
        *) echo "gates.sh: rustc reports '$out', expected version $chan (rust-toolchain.toml)" >&2; return 127 ;;
      esac
      return 0
      ;;
    deny) want="$TOOL_DENY" ;;
    cyclonedx) want="$TOOL_CYCLONEDX" ;;
    mutants) want="$TOOL_MUTANTS" ;;
    *) echo "gates.sh: unknown tool item '$item'" >&2; return 127 ;;
  esac
  tools_item toolchain || return
  resolved="$(command -v "cargo-$item" 2>/dev/null)"
  if [ "$resolved" != "$ort/tools/bin/cargo-$item" ]; then
    echo "gates.sh: cargo-$item not found at $ort/tools/bin/cargo-$item (found: ${resolved:-nothing}); run tools/werkzeuge-installieren.sh --install --target $ort" >&2
    return 127
  fi
  out="$(cargo "$item" --version 2>&1 | head -n 1)"
  case " $out " in
    *" $want "*) ;;
    *) echo "gates.sh: cargo $item reports '$out', expected version $want (README.md, section Tools)" >&2; return 127 ;;
  esac
}

# ./gates.sh tools: checks the folder, the toolchain and the three tools; one line each, exit 127 if one is not ok.
gate_tools() {
  local item rc=0
  if ! tools_prepare; then
    for item in $TOOLS_ITEMS; do echo "tools: $item MISSING (tool folder)"; done
    return 127
  fi
  for item in $TOOLS_ITEMS; do
    if tools_item "$item"; then echo "tools: $item ok"; else echo "tools: $item MISSING"; rc=127; fi
  done
  return "$rc"
}

need() {
  # Every gate needs the toolchain of the tool folder; no other cargo is accepted.
  tools_item toolchain
}

need_subcommand() {
  # cargo-<name> is taken from the tool folder only, in the pinned version.
  tools_item "$1"
}

gate_fmt() {
  need cargo || return
  cargo fmt --all --check
}

gate_clippy() {
  need cargo || return
  cargo clippy --workspace --all-targets --all-features --locked -- -D warnings || return
  # The delivered build has no features: code behind `#[cfg(not(feature = ...))]` is linted only here.
  cargo clippy --workspace --all-targets --locked -- -D warnings
}

# Crates whose program has seams of the test build (feature `pruefbau`); `tests/naht.rs` of each also runs without
# the feature and proves that the delivered program reads no seam. The second mutation run of each has the feature.
# OHNE_NAHTTEST are the crates of this list that have no `tests/naht.rs` (yet); the test gate skips them with a message.
# Any other crate of the list without that file is red.
NAHT_CRATES="anmelden werkbank-pruefen dienst halter lauf"
OHNE_NAHTTEST="lauf"

# The test programs run side by side (25.11.2026). `cargo test` starts its test programs one after the other; that took
# about 7.5 of the 9 to 14 minutes of a gate run (measured on the Linux build host: 175 programs, 449 s in sum, the longest
# lauf/tests/einschluss.rs with 133 s, the build 28 s). Now cargo builds and starts every program as before, but through a
# runner (CARGO_TARGET_<host>_RUNNER) that only writes down what cargo starts: the program, its arguments, its folder and
# its environment. Then up to TEST_JOBS of these programs run at once, each in the folder and with the environment that
# cargo gave it, without the runner variable. Only whole programs run side by side: the tests of one program still share
# one process and its test threads, so a lock inside a program (such as BIND_PLATZ of modellweg) holds as before; a tool
# that starts every test in a process of its own (cargo-nextest) would undo that. The output of each program stands in one
# block, in the order of cargo. WB_TEST_JOBS sets the number (1: one after the other).
TEST_JOBS="${WB_TEST_JOBS:-4}"
# Started first, because they run longest (measured 25.11.2026); each as <folder of the package>/<program without hash>.
TEST_ZUERST="lauf/einschluss"
# Run alone, after the others, with nothing beside them (as before 25.11.2026), same names. Empty: rangkern/embed stood here
# from 25.11.2026 until its port check counted only a listener of its own program (tests/embed.rs, `own_listener`); under the
# parallel run another program had got the port of its stand-in from `bind 0` once (embed.rs:443).
TEST_ALLEIN=""

TEST_PARALLEL_PY='import json, os, re, subprocess, sys
art = sys.argv[1]
if art == "merken":
    # The runner: cargo starts one program at a time, so the count of the folder is the place in the order of cargo.
    d = os.path.join(os.environ["WB_GATES_TEST_MERKEN"], "l")
    r = os.path.join(d, "%05d" % len(os.listdir(d)))
    os.mkdir(r)
    with open(os.path.join(r, "lauf.json.neu"), "w", encoding="utf-8") as f:
        json.dump({"argv": sys.argv[2:], "ordner": os.getcwd(), "umgebung": dict(os.environ)}, f)
    os.rename(os.path.join(r, "lauf.json.neu"), os.path.join(r, "lauf.json"))
elif art == "ordnen":
    d = os.path.join(sys.argv[2], "l")
    alle = sorted(os.listdir(d))
    def name(n):
        l = json.load(open(os.path.join(d, n, "lauf.json"), encoding="utf-8"))
        return os.path.basename(l["ordner"]) + "/" + re.sub(r"-[0-9a-f]{16}$", "", os.path.basename(l["argv"][0]))
    namen = {n: name(n) for n in alle}
    # argv: the folder, `parallel` or `allein`, then the names of TEST_ZUERST, `--`, the names of TEST_ALLEIN.
    rest = sys.argv[4:]
    zuerst, allein = (rest[:rest.index("--")], rest[rest.index("--") + 1:]) if "--" in rest else (rest, [])
    if sys.argv[3] == "allein":
        wahl = [n for n in alle if namen[n] in allein]
    else:
        frei = [n for n in alle if namen[n] not in allein]
        vorn = [n for z in zuerst for n in frei if namen[n] == z]
        wahl = vorn + [n for n in frei if n not in vorn]
    for n in wahl:
        print(os.path.join(d, n))
elif art == "spielen":
    ohne, r = sys.argv[2], sys.argv[3]
    l = json.load(open(os.path.join(r, "lauf.json"), encoding="utf-8"))
    env = {k: v for k, v in l["umgebung"].items() if k not in (ohne, "WB_GATES_TEST_MERKEN")}
    with open(os.path.join(r, "aus"), "wb") as aus:
        try:
            rc = subprocess.run(l["argv"], cwd=l["ordner"], env=env, stdin=subprocess.DEVNULL, stdout=aus,
                                stderr=subprocess.STDOUT).returncode
            rc = rc if rc >= 0 else 128 - rc
        except OSError as e:
            aus.write(("gates.sh: test: cannot start %s: %s\n" % (l["argv"][0], e)).encode())
            rc = 127
    with open(os.path.join(r, "rc"), "w") as f:
        f.write("%d\n" % rc)
elif art == "kopf":
    l = json.load(open(os.path.join(sys.argv[2], "lauf.json"), encoding="utf-8"))
    print("     Running %s (folder %s)" % (os.path.relpath(l["argv"][0], sys.argv[3]),
                                         os.path.relpath(l["ordner"], sys.argv[3])))'

# cargo test with the given arguments, its programs side by side (see TEST_JOBS). $1 the scratch folder, then the
# arguments of cargo test. The exit code is that of cargo when it fails (such as a build error), else 101 when a program
# failed, else 0. Red as well: the runner wrote down another number of programs than cargo named.
test_parallel() {
  local tmp="$1" host var py rc=0 r prc gesehen gemerkt kopf
  shift
  if ! command -v python3 >/dev/null 2>&1; then
    echo "gates.sh: python3 not found (see README.md, section Tools)" >&2
    return 127
  fi
  py="$(command -v python3)"
  case "$tmp$py" in *[[:space:]]*) echo "gates.sh: test: a path with a space ($tmp, $py)" >&2; return 64 ;; esac
  host="$(rustc -vV | sed -n 's/^host: //p')"
  [ -n "$host" ] || { echo "gates.sh: test: rustc -vV names no host" >&2; return 127; }
  var="CARGO_TARGET_$(printf '%s' "$host" | tr 'a-z.-' 'A-Z__')_RUNNER"
  printf '%s\n' "$TEST_PARALLEL_PY" > "$tmp/parallel.py"
  mkdir "$tmp/l" || return 64
  # The Running lines of cargo name programs that have not run yet; each block below brings its own.
  env "$var=$py -I $tmp/parallel.py merken" WB_GATES_TEST_MERKEN="$tmp" cargo test "$@" 2>&1 | tee "$tmp/cargo.txt" \
    | sed '/^ *Running /d' || rc=$?
  gesehen="$(grep -c -E '^ +Running ' "$tmp/cargo.txt")"
  gemerkt="$(find "$tmp/l" -name lauf.json | wc -l | tr -d ' ')"
  if [ "$gesehen" != "$gemerkt" ] || [ "$gemerkt" -eq 0 ]; then
    echo "gates.sh: test: cargo named $gesehen programs, the runner wrote down $gemerkt" >&2
    [ "$rc" -ne 0 ] || rc=1
  fi
  echo "gates.sh: test: $gemerkt programs, $TEST_JOBS at once"
  python3 -I "$tmp/parallel.py" ordnen "$tmp" parallel $TEST_ZUERST -- $TEST_ALLEIN \
    | xargs -n 1 -P "$TEST_JOBS" python3 -I "$tmp/parallel.py" spielen "$var"
  if [ -n "$TEST_ALLEIN" ]; then
    python3 -I "$tmp/parallel.py" ordnen "$tmp" allein $TEST_ZUERST -- $TEST_ALLEIN \
      | xargs -n 1 -P 1 python3 -I "$tmp/parallel.py" spielen "$var"
  fi
  for r in "$tmp"/l/*; do
    [ -f "$r/lauf.json" ] || continue
    kopf="$(python3 -I "$tmp/parallel.py" kopf "$r" "$HERE")"
    printf '%s\n' "$kopf"
    cat "$r/aus" 2>/dev/null
    prc="$(cat "$r/rc" 2>/dev/null)"
    if [ "$prc" != 0 ]; then
      echo "gates.sh: test: exit ${prc:-none}: ${kopf#*Running }"
      [ "$rc" -ne 0 ] || rc=101
    fi
  done
  return "$rc"
}

# The prerequisite of the test programs that make a user namespace (the outside cases of lauf, einschluss, dienst,
# modellweg and rangkern), probed once before every test of `./gates.sh test`, under Linux only (decision of the
# orchestrator, 18.12.2026). Ubuntu 24.04 and later with `kernel.apparmor_restrict_unprivileged_userns=1` refuse a user
# namespace with rights to a program without a profile; such a case then fails with an error that reads like a finding of
# the product. Without the prerequisite the gate ends here with the diagnosis (exit 127, as for a missing tool) and runs no
# test; it is never green and never skipped. The same diagnosis stands in the helpers of the crates (`userns_voraussetzung`).
# First line: the probe and its standard error (one line, at most 200 characters); then the value of the lock, then the hint.
userns_vorpruefung() {
  [ "$(uname -s)" = Linux ] || return 0
  local aus rc=0 zeile sperre
  aus="$(unshare -Ur true 2>&1 < /dev/null)" || rc=$?
  [ "$rc" -ne 0 ] || return 0
  # With the test profile of tools/userns-testprofil.sh this probe stays red (the shell runs outside the profile); the
  # profile file of the target folder hands the probe to the helpers of the crates, which run inside the profile and stay
  # red without it.
  local profil=""
  if [ -f tools/userns-testprofil.sh ]; then
    if [ -n "${CARGO_TARGET_DIR:-}" ]; then
      profil="$(bash tools/userns-testprofil.sh zeigen "$CARGO_TARGET_DIR" 2>/dev/null | sed -n 's/^file: //p')" || profil=""
    else
      profil="$(bash tools/userns-testprofil.sh zeigen 2>/dev/null | sed -n 's/^file: //p')" || profil=""
    fi
  fi
  if [ -n "$profil" ] && [ -f "$profil" ]; then
    printf 'gates.sh: userns test profile %s is present; the helpers of the crates probe the prerequisite\n' "$profil" >&2
    return 0
  fi
  zeile="$(printf '%s\n' "$aus" | sed -n '/[^[:space:]]/{s/^[[:space:]]*//;p;q;}')"
  [ -n "$zeile" ] || zeile="exit status $rc"
  sperre="$(cat /proc/sys/kernel/apparmor_restrict_unprivileged_userns 2>/dev/null)" || sperre=""
  [ -n "$sperre" ] || sperre=unbekannt
  {
    printf 'userns prerequisite missing: unshare -Ur true failed: %s\n' "${zeile:0:200}"
    printf '%s\n' 'on Ubuntu with AppArmor (kernel.apparmor_restrict_unprivileged_userns=1) load the test profile with rust/tools/userns-testprofil.sh laden (as root) or allow user namespaces for the test runner; this is not a finding of the product'
    printf 'kernel.apparmor_restrict_unprivileged_userns: %s\n' "$sperre"
  } >&2
  return 127
}

# The test programs of lauf start the `node` of their PATH as a real file: they resolve every link of it and run the result
# (rust/crates/lauf/tests/marke_kanal.rs). A version manager (mise, asdf) puts a shim `node` first in PATH that is a link to its
# own program; resolved, that is the manager, which does not know the arguments of node and fails. The enclosure of the tests binds
# /usr and nothing else of the host, so the real file must lie below /usr as well. So, only when the first `node` of PATH is not
# a real one (its resolved file is not named node, or lies outside /usr), this makes a folder of its own (the argument) that
# holds nothing but a link `node` to the first real node below /usr (/usr/local/bin/node, then /usr/bin/node; a candidate whose
# resolved file is named otherwise or lies outside /usr is passed over), and puts only that folder in front of PATH. Every other
# tool of PATH stays as it was. A node that is already real, or no real node there, leaves PATH as it is; a missing node stays
# red in the test, the gate never hides it. A swap writes one line: the path of the chosen node and its `--version`.
# The caller removes the folder and restores PATH (node_ordner_lauf does both for the gates test and mutants).
# Test seam: WB_NODE_WURZEL replaces /usr and WB_NODE_KANDIDATEN the two candidates, only while WB_TESTUMGEBUNG=1
# (the previous implementation, a folder of its own in place of /usr).
node_echt_ist() {
  local echt wurzel=/usr
  if [ "${WB_TESTUMGEBUNG:-}" = "1" ] && [ -n "${WB_NODE_WURZEL:-}" ]; then wurzel="$WB_NODE_WURZEL"; fi
  echt="$(realpath "$1" 2>/dev/null)" || return 1
  case "$echt" in "$wurzel"/*) ;; *) return 1 ;; esac
  case "${echt##*/}" in node | node[0-9]* | nodejs) return 0 ;; esac
  return 1
}

node_echt_voranstellen() {
  local ziel="$1" erster echt kandidat version kandidaten="/usr/local/bin/node /usr/bin/node"
  if [ "${WB_TESTUMGEBUNG:-}" = "1" ] && [ -n "${WB_NODE_KANDIDATEN:-}" ]; then kandidaten="$WB_NODE_KANDIDATEN"; fi
  erster="$(command -v node 2>/dev/null)" || erster=""
  if [ -n "$erster" ] && node_echt_ist "$erster"; then return 0; fi
  for kandidat in $kandidaten; do
    [ -x "$kandidat" ] && [ -f "$kandidat" ] || continue
    node_echt_ist "$kandidat" || continue
    echt="$(realpath "$kandidat" 2>/dev/null)" || continue
    mkdir -p "$ziel" && ln -s "$echt" "$ziel/node" || return 0
    version="$("$echt" --version 2>&1 < /dev/null | head -n 1)" || version=""
    printf 'gates.sh: node: %s (%s) in front of PATH instead of the first node of PATH (%s)\n' "$echt" "${version:-version unknown}" "${erster:-none}"
    PATH="$ziel:$PATH"
    export PATH
    return 0
  done
  return 0
}

# Runs the command of its arguments with the real node in front of PATH (node_echt_voranstellen), then restores PATH and removes
# the folder; the exit code of the command is the result. Used by the gates test and mutants.
node_ordner_lauf() {
  local rc=0 node_ordner alter_pfad
  # PATH is saved after the tool folder is in it: the restore must not take it out again for the gates that follow in `all`
  # (tools_prepare runs once). A missing tool folder is reported by the gate itself, so its message here stays unsaid.
  tools_prepare 2> /dev/null || true
  alter_pfad="$PATH"
  # Without a scratch folder the command runs with PATH as it is; the gate reports a scratch folder that cannot be made itself.
  if node_ordner="$(mktemp -d "${TMPDIR:-/tmp}/gates-node.XXXXXX" 2>/dev/null)"; then
    node_echt_voranstellen "$node_ordner/bin"
  else
    node_ordner=""
  fi
  "$@" || rc=$?
  PATH="$alter_pfad"
  export PATH
  case "$node_ordner" in */gates-node.??????) rm -rf -- "$node_ordner" ;; esac
  return "$rc"
}

gate_test() {
  need cargo || return
  userns_vorpruefung || return
  node_ordner_lauf gate_test_lauf
}

gate_test_lauf() {
  local rc=0 crate tmp
  tmp="$(mktemp -d "${TMPDIR:-/tmp}/gates-test.XXXXXX")" || return 64
  test_parallel "$tmp" --workspace --all-targets --all-features --locked --no-fail-fast || rc=$?
  case "$tmp" in */gates-test.??????) rm -rf -- "$tmp" ;; esac
  for crate in $NAHT_CRATES; do
    case " $OHNE_NAHTTEST " in
      *" $crate "*)
        if [ ! -f "crates/$crate/tests/naht.rs" ]; then
          echo "gates.sh: test: $crate has no tests/naht.rs; its seam test without the feature is skipped"
          continue
        fi ;;
    esac
    cargo test --locked --no-fail-fast -p "$crate" --test naht || rc=$?
  done
  return "$rc"
}

gate_licenses() {
  need cargo || return
  need_subcommand deny || return
  need_subcommand cyclonedx || return
  cargo deny --locked --all-features check licenses bans sources || return

  # One SBOM per workspace crate. cargo-cyclonedx writes next to each Cargo.toml;
  # the files are moved to sbom/ so the source tree stays clean.
  rm -rf sbom && mkdir -p sbom || return
  cargo cyclonedx --all-features --format json --spec-version 1.6 --override-filename sbom.cdx || return
  local count=0 file crate
  for file in crates/*/sbom.cdx.json; do
    [ -f "$file" ] || continue
    crate="${file#crates/}"
    crate="${crate%%/*}"
    mv "$file" "sbom/$crate.cdx.json" || return
    count=$((count + 1))
  done
  local members
  members="$(find crates -mindepth 2 -maxdepth 2 -name Cargo.toml | wc -l | tr -d ' ')"
  if [ "$count" -ne "$members" ]; then
    echo "gates.sh: SBOM for $count of $members crates" >&2
    return 1
  fi
  for file in sbom/*.cdx.json; do
    if ! grep -q '"bomFormat": *"CycloneDX"' "$file"; then
      echo "gates.sh: $file is not a CycloneDX document" >&2
      return 1
    fi
  done
  echo "gates.sh: SBOM written for $count crates in sbom/"
}

# ---- advisories gate ------------------------------------------------------
# Known vulnerabilities and unmaintained notices of the packages in Cargo.lock: `cargo deny check advisories`
# against a pinned local copy of the RustSec advisory database (https://github.com/rustsec/advisory-db), without
# network. Why a gate of its own and not a part of `licenses`: the licence gate must stay green when the copy is
# missing or old (it also runs on machines that never fetch the database), and the copy has its own renewal.
#
# The copy lies in $CARGO_HOME/advisory-dbs of the tool folder (deny.toml: db-path = "$CARGO_HOME/advisory-dbs"),
# next to the file `pin`. Only tools/advisories-erneuern.sh writes both, once, with network. The pin holds
# the commit, the number of files and a SHA-256 over the content of all tracked files (every file's SHA-256, sorted
# by path, then one SHA-256 over that list), plus the time of the fetch. The gate is red (fail closed) when
#   - the folder or the pin is missing (exit 127: nothing to check against),
#   - the pin is malformed, names another URL than deny.toml, or the copy is not the pinned commit,
#   - a file of the copy differs from the pin, or the copy holds a file that git does not track (exit 1),
#   - the fetch is older than ADVISORIES_FRIST_TAGE days (exit 1).
# The limit of 14 days: measured on 2026-12-01, the database had 954 commits since 2026-01-01 and a longest gap
# of 5.8 days between two commits, so 14 days is more than twice the longest quiet time and still renews the pin
# at least every second week. Then cargo-deny runs with `--offline`; it never fetches in the gate.
ADVISORIES_FRIST_TAGE=14
# Why the last check of the copy failed: fehlt (folder, pin or copy missing), alt (older than the limit), eingriff (anything else).
ADVISORIES_GRUND=eingriff
ADVISORIES_URL="https://github.com/rustsec/advisory-db"

advisories_sha256_stdin() {
  if command -v sha256sum >/dev/null 2>&1; then sha256sum | cut -d' ' -f1; else shasum -a 256 | cut -d' ' -f1; fi
}

advisories_sha256_files() {
  if command -v sha256sum >/dev/null 2>&1; then xargs -0 sha256sum; else xargs -0 shasum -a 256; fi
}

# advisories_baum_summe <repo>: prints "<files> <sha256>" for the tracked files of the work tree.
advisories_baum_summe() {
  local repo="$1" n sum
  n="$(git -C "$repo" -c core.quotePath=false ls-files -z | tr -dc '\0' | wc -c | tr -d ' ')" || return 1
  sum="$(cd "$repo" && git -c core.quotePath=false ls-files -z | LC_ALL=C sort -z | advisories_sha256_files | advisories_sha256_stdin)" || return 1
  [ -n "$sum" ] && [ "$n" -gt 0 ] || return 1
  printf '%s %s\n' "$n" "$sum"
}

# advisories_pin_value <pin file> <key>: the value of the one line key=value; fails when the key is absent or repeated.
advisories_pin_value() {
  local n
  n="$(grep -c "^$2=" "$1")"
  [ "$n" = 1 ] || return 1
  grep "^$2=" "$1" | sed "s/^$2=//"
}

# ./gates.sh advisories-pin: not a gate; checks the copy of the database against the pin, no cargo-deny run.
gate_advisories_pin() {
  tools_prepare || return
  local dir="$CARGO_HOME/advisory-dbs" pin url verz commit zeit geholt dateien summe repo n now age ist ist_n ist_sum ist_commit ist_zeit
  pin="$dir/pin"
  ADVISORIES_GRUND=eingriff
  if [ ! -d "$dir" ] || [ ! -f "$pin" ]; then
    ADVISORIES_GRUND=fehlt
    echo "gates.sh: advisories: the pinned database copy is missing ($dir, file pin); fetch it once with network: bash $HERE/tools/advisories-erneuern.sh" >&2
    return 127
  fi
  url="$(advisories_pin_value "$pin" url)" && verz="$(advisories_pin_value "$pin" verzeichnis)" \
    && commit="$(advisories_pin_value "$pin" commit)" && zeit="$(advisories_pin_value "$pin" commit_zeit)" \
    && geholt="$(advisories_pin_value "$pin" geholt)" && dateien="$(advisories_pin_value "$pin" dateien)" \
    && summe="$(advisories_pin_value "$pin" sha256)" || {
    echo "gates.sh: advisories: $pin lacks one of the keys url, verzeichnis, commit, commit_zeit, geholt, dateien, sha256, or repeats one" >&2
    return 1
  }
  # The whole value must have the form (no pipe into grep: under pipefail a grep -q that ends early makes printf fail with
  # SIGPIPE). The patterns stand in variables, so that bash 3.2 and later read them alike.
  local form_commit='^[0-9a-f]{40}$' form_summe='^[0-9a-f]{64}$' form_geholt='^[0-9]{9,11}$' form_dateien='^[0-9]{1,6}$'
  local form_verz='^advisory-db-[0-9a-f]{16}$'
  if ! [[ $commit =~ $form_commit ]] || ! [[ $summe =~ $form_summe ]] || ! [[ $geholt =~ $form_geholt ]] \
    || ! [[ $dateien =~ $form_dateien ]] || ! [[ $verz =~ $form_verz ]]; then
    echo "gates.sh: advisories: $pin holds a value in a wrong form" >&2
    return 1
  fi
  if [ "$(printf '%s' "$url" | tr 'A-Z' 'a-z')" != "$ADVISORIES_URL" ] || ! grep -Fq "db-urls = [\"$ADVISORIES_URL\"]" deny.toml; then
    echo "gates.sh: advisories: the pin names '$url'; the gate and deny.toml name $ADVISORIES_URL only" >&2
    return 1
  fi
  repo="$dir/$verz"
  if [ ! -d "$repo/.git" ]; then
    ADVISORIES_GRUND=fehlt
    echo "gates.sh: advisories: the pinned copy $repo is missing; renew it: bash $HERE/tools/advisories-erneuern.sh" >&2
    return 127
  fi
  n="$(find "$dir" -mindepth 1 -maxdepth 1 -name 'advisory-db-*' | wc -l | tr -d ' ')"
  if [ "$n" != 1 ]; then
    echo "gates.sh: advisories: $dir holds $n copies named advisory-db-*, exactly one (the pinned) is allowed" >&2
    return 1
  fi
  ist_commit="$(git -C "$repo" rev-parse HEAD 2>/dev/null)"
  if [ "$ist_commit" != "$commit" ]; then
    echo "gates.sh: advisories: the copy is at ${ist_commit:-no commit}, the pin says $commit" >&2
    return 1
  fi
  ist_zeit="$(git -C "$repo" log -1 --format=%cI "$commit" 2>/dev/null)"
  if [ "$ist_zeit" != "$zeit" ]; then
    echo "gates.sh: advisories: the commit time of the copy is '$ist_zeit', the pin says '$zeit'" >&2
    return 1
  fi
  if [ -n "$(git -C "$repo" status --porcelain --ignored 2>&1)" ]; then
    echo "gates.sh: advisories: the copy has changed, untracked or ignored files (git status --porcelain --ignored is not empty)" >&2
    return 1
  fi
  if ! ist="$(advisories_baum_summe "$repo")"; then
    echo "gates.sh: advisories: the checksum of the copy could not be computed" >&2
    return 1
  fi
  ist_n="${ist%% *}"
  ist_sum="${ist#* }"
  if [ "$ist_n" != "$dateien" ] || [ "$ist_sum" != "$summe" ]; then
    echo "gates.sh: advisories: the content of the copy differs from the pin: $ist_n files, sha256 $ist_sum; the pin says $dateien files, $summe" >&2
    return 1
  fi
  now="$(date +%s)"
  age=$((now - geholt))
  if [ "$age" -lt -3600 ]; then
    echo "gates.sh: advisories: the pin is dated in the future (fetch time $geholt, now $now)" >&2
    return 1
  fi
  if [ "$age" -gt $((ADVISORIES_FRIST_TAGE * 86400)) ]; then
    ADVISORIES_GRUND=alt
    echo "gates.sh: advisories: the copy was fetched $((age / 86400)) days ago, the limit is $ADVISORIES_FRIST_TAGE days; renew it: bash $HERE/tools/advisories-erneuern.sh" >&2
    return 1
  fi
  ADVISORIES_GRUND=""
  echo "advisories: copy ok: commit ${commit:0:12} of $zeit, $dateien files, sha256 ${summe:0:12}, fetched $((age / 86400)) days ago (limit $ADVISORIES_FRIST_TAGE)"
}

# Exceptions only for vulnerabilities, only with a reason and a date (decision of the orchestrator of the Werkbank, 04.12.2026):
# every entry of `ignore` in [advisories] of deny.toml is one line `{ id = "RUSTSEC-YYYY-NNNN", reason = "DD.MM.YYYY: <why>" },`.
# A bare string, an entry without the date or with a reason shorter than ten characters, two entries on one line: red (exit 1).
# WB_ADVISORIES_DENY_TOML replaces the file only while WB_TESTUMGEBUNG=1 (test seam of tools/advisories-gegenprobe.sh).
advisories_ausnahmen_pruefen() {
  local datei="deny.toml" bad
  if [ "${WB_TESTUMGEBUNG:-}" = "1" ] && [ -n "${WB_ADVISORIES_DENY_TOML:-}" ]; then datei="$WB_ADVISORIES_DENY_TOML"; fi
  bad="$(awk '
    /^\[/ { im_abschnitt = ($0 == "[advisories]"); in_liste = 0; next }
    !im_abschnitt { next }
    /^[ \t]*#/ || /^[ \t]*$/ { next }
    in_liste && /^[ \t]*\]/ { in_liste = 0; next }
    in_liste {
      if ($0 !~ /^[ \t]*\{ id = "RUSTSEC-[0-9][0-9][0-9][0-9]-[0-9][0-9][0-9][0-9]", reason = "[0-9][0-9]\.[0-9][0-9]\.[0-9][0-9][0-9][0-9]: [^"][^"][^"][^"][^"][^"][^"][^"][^"][^"]+" \},[ \t]*(#.*)?$/) print NR ": " $0
      next
    }
    /^ignore[ \t]*=[ \t]*\[[ \t]*\]/ { next }
    /^ignore[ \t]*=[ \t]*\[[ \t]*$/ { in_liste = 1; next }
    /^ignore[ \t]*=/ { print NR ": " $0 }
    /^ignore[-_]yanked[ \t]*=/ { print NR ": " $0 }
  ' "$datei")" || { echo "gates.sh: advisories: cannot read $datei" >&2; return 1; }
  if [ -n "$bad" ]; then
    echo "gates.sh: advisories: an exception in [advisories] of $datei has no reason with a date, or is not one entry per line:" >&2
    printf '%s\n' "$bad" | sed 's/^/  /' >&2
    echo "  the form: { id = \"RUSTSEC-YYYY-NNNN\", reason = \"DD.MM.YYYY: <why, at least ten characters>\" }," >&2
    return 1
  fi
}

# The advisories gate, two modes (decision of the orchestrator of the Werkbank, 04.12.2026; alt: one mode, red on every finding
# and on a missing copy, which made the merge depend on a copy of the database that only one machine renews):
#   bericht  (./gates.sh advisories, in `all`): the merge. A finding is a report. Yellow (exit 10, one line "advisories: YELLOW")
#            when the copy is missing or older than the limit (nothing was checked) and when a vulnerability is found (the
#            delivery build and the export would be blocked). Red when the copy was tampered with (the pin does not fit) or the
#            check itself fails. No other gate turns red because of a yellow one, and the licence gate does not look at it.
#            An unsound advisory is listed here and never yellow or red.
#   streng   (./gates.sh advisories-streng): the delivery build (paket.sh) and the export (publish/baue-repo.sh). A vulnerability
#            or an unsound advisory is red (exit 1); a missing, old or tampered copy is red too: nothing is delivered that was not
#            checked.
# What blocks: a vulnerability in both modes (yellow in bericht, red in streng), an unsound advisory only in streng (decision of
# the orchestrator, 08.12.2026; alt: only a vulnerability blocked, unsound was listed in both modes). Unmaintained and notice
# advisories and yanked packages are listed and never block (decision of the orchestrator of the Werkbank, 04.12.2026, after a
# measurement of development: 3 unmaintained notices of the Linux graph, no safe upgrade, and one yanked package). cargo-deny 0.21
# has no level "warn" for unmaintained and unsound, only a scope, so tools/advisories-urteil.py reads the JSON output and sorts by
# the code of each finding; this function gives it the mode.
ADVISORIES_GELB=10
advisories_lauf() {
  local modus="$1" rc=0 tmp drc urc was
  need cargo || return
  need_subcommand deny || return
  if ! command -v python3 >/dev/null 2>&1; then
    echo "gates.sh: python3 not found (see README.md, section Tools)" >&2
    return 127
  fi
  advisories_ausnahmen_pruefen || return
  gate_advisories_pin || rc=$?
  if [ "$rc" -ne 0 ]; then
    case "$ADVISORIES_GRUND" in
      fehlt) was="missing" ;;
      alt) was="older than $ADVISORIES_FRIST_TAGE days" ;;
      *) was="tampered with or not readable" ;;
    esac
    if [ "$modus" = bericht ] && [ "$ADVISORIES_GRUND" != eingriff ]; then
      echo "advisories: YELLOW (exit $ADVISORIES_GELB): the pinned database copy is $was; nothing was checked, this is a report and no gate is red; the delivery build and the export stay red until the copy is renewed (bash tools/advisories-erneuern.sh)"
      return "$ADVISORIES_GELB"
    fi
    echo "advisories: RED (exit $rc): the pinned database copy is $was; nothing was checked"
    return "$rc"
  fi
  tmp="$(mktemp -d "${TMPDIR:-/tmp}/gates-advisories.XXXXXX")" || return 64
  cargo deny --locked --offline --all-features --format json check advisories > "$tmp/stdout" 2> "$tmp/deny.json"
  drc=$?
  python3 -I -B "$HERE/tools/advisories-urteil.py" "$modus" "$tmp/deny.json" "$drc"
  urc=$?
  if [ "$urc" -ne 0 ] && [ "$urc" -ne 3 ]; then
    echo "advisories: cargo-deny exit $drc, first lines of its output:" >&2
    head -n 5 "$tmp/deny.json" | cut -c1-300 >&2
    # cargo-deny runs `cargo metadata --offline`: a crate of Cargo.lock that is not in the local cargo registry ends the check
    # without a result. Name that cause on a line of its own (the export shows only lines that start with "advisories: ").
    if grep -q -e 'but --offline was specified' "$tmp/deny.json"; then
      echo "advisories: a crate of Cargo.lock is not in the local cargo registry (cargo-deny runs offline); fetch it once with network: cargo fetch --locked" >&2
    fi
  fi
  case "$tmp" in "${TMPDIR:-/tmp}"/gates-advisories.??????) rm -rf -- "$tmp" ;; esac
  case "$urc" in
    0)
      if [ "$modus" = bericht ]; then
        echo "advisories: green: no vulnerability in Cargo.lock ($modus)"
      else
        echo "advisories: green: no vulnerability and no unsound advisory in Cargo.lock ($modus)"
      fi
      return 0 ;;
    3)
      if [ "$modus" = bericht ]; then
        echo "advisories: YELLOW (exit $ADVISORIES_GELB): a vulnerability is in Cargo.lock; this is a report and no gate is red; the delivery build and the export are blocked until it is gone"
        return "$ADVISORIES_GELB"
      fi
      echo "advisories: RED (exit 1): a vulnerability or an unsound advisory is in Cargo.lock; the delivery build and the export are blocked"
      return 1 ;;
    *) echo "advisories: RED (exit 1): the check did not give a result"; return 1 ;;
  esac
}

gate_advisories() { advisories_lauf bericht; }
gate_advisories_streng() { advisories_lauf streng; }

# ---- notices gate ---------------------------------------------------------
# Why a gate of its own: deny.toml ignores the workspace crates (`private.ignore`), and cargo-cyclonedx writes
# no licence and no notice for them. Source that was copied or ported into a crate is therefore invisible to
# the licence gate and to the SBOM. README.md keeps the list (section "Code taken from other projects"); this
# gate holds the list to its promises, in both directions.
#
# Per row (columns Where | What | Origin | Licence | Notice):
#   1. the Where file (or directory) exists and lies inside a crate under crates/;
#   2. every file named in backticks in the Notice column exists, names the SPDX id of the Licence column
#      (the text before the first " (") and names the Where file relative to its crate;
#      "head of the file" in the Notice column means the first NOTICE_HEAD_LINES lines of the Where file
#      name the SPDX id;
#   3. each notice file lies inside the crate of the Where file and appears in `cargo package --list` of that
#      crate, as does the Where file itself. Why this proof and not the SBOM: the SBOM that `./gates.sh
#      licenses` writes holds neither a notice nor a licence for a workspace crate (measured 2026-11-18,
#      cargo-cyclonedx 0.5.10), so it cannot prove anything about a notice; the package listing is what cargo
#      ships, and it names the file.
# Reverse direction: a file under crates/*/src whose head (NOTICE_HEAD_LINES lines) carries a foreign licence
# marker and that no row covers is red. A file is own code, and is skipped, only if its head carries the licensor's
# copyright line (after the comment marker exactly OWN_COPYRIGHT, an optional full stop allowed), every line of the head
# that contains "Copyright" is such a line, and every SPDX-License-Identifier line names the own licence
# (OWN_SPDX, at least one). Since 2026-11-24 the own licence is Apache-2.0, the licence of much third-party code; an
# Apache head without the licensor's copyright line, or with a further copyright holder, stays foreign.
# A missing README.md, a missing section, a malformed header or no data row is red, never green.
# Output direction (notices_bins): a crate that has a bin target (cargo metadata, --locked) and a row is
# built with `cargo build --bins`; each of its bins must exit 0 on `--licenses`, and its output must contain
# every notice file of the crate's rows byte for byte. A library crate gets no run; its check is the listing.

NOTICE_HEAD_LINES=40
OWN_SPDX="Apache-2.0"
OWN_COPYRIGHT="Copyright Skryx-L-A"
NOTICE_SECTION="Code taken from other projects"
NOTICE_HEADER="Where|What|Origin|Licence|Notice"
FOREIGN_HEAD_PATTERN='SPDX-License-Identifier|Copyright[[:space:]]*(\(c\)|\(C\)|©|[0-9])|Licensed under|Redistribution and use in source|Permission is hereby granted|This Source Code Form|GNU (Lesser |Affero )?General Public|Apache License|MIT License|BSD [0-9]-Clause'

# Prints the data rows of the table as "where<US>licence<US>notice" (US = 0x1f), one per line.
# A malformed or empty table gives "ERR <text>" lines instead.
notices_rows() {
  awk -v section="$NOTICE_SECTION" -v want="$NOTICE_HEADER" '
    function trim(s) { gsub(/^[ \t]+|[ \t]+$/, "", s); return s }
    BEGIN { insec = 0; state = 0; rows = 0; found = 0 }
    /^#+[ \t]/ {
      insec = 0
      title = $0; sub(/^#+[ \t]+/, "", title)
      if (trim(title) == section) { insec = 1; found = 1 }
      next
    }
    insec && /^\|/ {
      n = split($0, c, "|")
      if (state == 0) {
        h = ""
        for (i = 2; i < n; i++) h = h (i > 2 ? "|" : "") trim(c[i])
        if (n != 7 || h != want) print "ERR the table header is not \"" want "\""
        state = 1; next
      }
      if (state == 1) {
        if ($0 !~ /^\|[ \t:|-]+\|?[ \t]*$/ || $0 !~ /-/) print "ERR the table has no separator row after the header"
        state = 2; next
      }
      rows++
      if (n != 7) { print "ERR row " rows " has " (n - 2) " columns, expected 5"; next }
      printf "%s\037%s\037%s\n", trim(c[2]), trim(c[5]), trim(c[6])
      next
    }
    END {
      if (!found) print "ERR README.md has no section \"" section "\""
      else if (rows == 0) print "ERR the table of section \"" section "\" has no data row"
    }
  ' README.md
}

# First backticked token of a string, without the backticks.
bt_first() { printf '%s\n' "$1" | sed -n 's/^[^`]*`\([^`]*\)`.*/\1/p'; }
# All backticked tokens of a string, one per line.
bt_all() { printf '%s\n' "$1" | grep -o '`[^`]*`' | tr -d '`'; }

# True if a row of the table names a directory that contains the file. $1 scratch dir, $2 file.
notices_dir_covered() {
  local c
  while IFS= read -r c; do
    [ -d "$c" ] || continue
    case "$2" in "${c%/}"/*) return 0 ;; esac
  done < "$1/covered"
  return 1
}

# Is path $3 in `cargo package --list` of crate $2? The list is cached per crate in scratch dir $1.
# $4 and $5 only name the row in the message.
notices_in_package() {
  local tmp="$1" crate="$2" want="$3" rowno="$4" wpath="$5" list
  list="$tmp/pkg.$crate"
  if [ ! -f "$list" ]; then
    if ! cargo package --list --locked --manifest-path "crates/$crate/Cargo.toml" > "$list" 2> "$list.err" < /dev/null; then
      echo "notices: row $rowno ($wpath): cargo package --list failed for crate $crate: $(tail -n 1 "$list.err")" >&2
      rm -f "$list"
      return 1
    fi
  fi
  if [ -d "crates/$crate/$want" ]; then
    grep -q -- "^${want%/}/" "$list" && return 0
  else
    grep -qxF -- "$want" "$list" && return 0
  fi
  echo "notices: row $rowno ($wpath): $want is not in the package of crate $crate (cargo package --list)" >&2
  return 1
}

# One row. $1 scratch dir, $2 row number, $3 Where cell, $4 Licence cell, $5 Notice cell. Returns 1 per defect.
notices_row() {
  local tmp="$1" rowno="$2" where="$3" lic="$4" notice="$5"
  local rc=0 wpath crate="" rel="" nfile nrel has_head=0 has_file=0
  wpath="$(bt_first "$where")"
  lic="${lic%% (*}"
  lic="$(printf '%s' "$lic" | tr -d '`')"
  if [ -z "$wpath" ] || [ -z "$lic" ]; then
    echo "notices: row $rowno: Where (a path in backticks) or Licence is empty" >&2
    return 1
  fi
  case "$wpath" in
    /* | *..*) echo "notices: row $rowno ($wpath): the path must be relative and stay inside the workspace" >&2; return 1 ;;
  esac
  printf '%s\n' "$wpath" >> "$tmp/covered"
  if [ ! -e "$wpath" ]; then
    echo "notices: row $rowno ($wpath): the listed file does not exist" >&2
    return 1
  fi
  case "$wpath" in
    crates/*/*) crate="${wpath#crates/}"; crate="${crate%%/*}"; rel="${wpath#crates/"$crate"/}" ;;
    *) echo "notices: row $rowno ($wpath): not inside a crate under crates/, so no package can carry its notice" >&2; rc=1 ;;
  esac
  if [ -n "$crate" ]; then printf '%s\t%s\t%s\n' "$crate" "$rowno" "$wpath" >> "$tmp/rowcrates"; fi
  if [ -z "$notice" ]; then
    echo "notices: row $rowno ($wpath): the Notice column is empty" >&2
    return 1
  fi
  if grep -qi 'head of the file' <<<"$notice"; then has_head=1; fi
  bt_all "$notice" > "$tmp/nfiles"
  while IFS= read -r nfile; do
    [ -n "$nfile" ] || continue
    has_file=1
    if [ ! -f "$nfile" ]; then
      echo "notices: row $rowno ($wpath): notice file $nfile does not exist" >&2; rc=1; continue
    fi
    if [ -n "$crate" ]; then printf '%s\t%s\t%s\t%s\n' "$crate" "$rowno" "$wpath" "$nfile" >> "$tmp/bin_notices"; fi
    if ! grep -qF -- "$lic" "$nfile"; then
      echo "notices: row $rowno ($wpath): $nfile does not name the licence $lic" >&2; rc=1
    fi
    if [ -n "$rel" ] && ! grep -qF -- "$rel" "$nfile"; then
      echo "notices: row $rowno ($wpath): $nfile does not name the file $rel" >&2; rc=1
    fi
    if [ -n "$crate" ]; then
      case "$nfile" in
        crates/"$crate"/*)
          nrel="${nfile#crates/"$crate"/}"
          notices_in_package "$tmp" "$crate" "$nrel" "$rowno" "$wpath" || rc=1 ;;
        *) echo "notices: row $rowno ($wpath): $nfile lies outside the crate $crate and ships in no package of it" >&2; rc=1 ;;
      esac
    fi
  done < "$tmp/nfiles"
  if [ "$has_head" -eq 1 ]; then
    if [ -d "$wpath" ]; then
      echo "notices: row $rowno ($wpath): \"head of the file\" cannot apply to a directory" >&2; rc=1
    elif ! grep -qF -- "$lic" <<<"$(head -n "$NOTICE_HEAD_LINES" "$wpath")"; then
      echo "notices: row $rowno ($wpath): the first $NOTICE_HEAD_LINES lines do not name the licence $lic" >&2; rc=1
    fi
  fi
  if [ "$has_head" -eq 0 ] && [ "$has_file" -eq 0 ]; then
    echo "notices: row $rowno ($wpath): the Notice column names neither a file in backticks nor the head of the file" >&2; rc=1
  fi
  # The listed file must ship, too.
  if [ -n "$crate" ]; then
    notices_in_package "$tmp" "$crate" "$rel" "$rowno" "$wpath" || rc=1
  fi
  return "$rc"
}

# Reverse direction: files under crates/*/src with a foreign licence head that no row covers.
notices_reverse() {
  local tmp="$1" rc=0 f hit id own line
  find crates -mindepth 3 -path 'crates/*/src/*' -type f 2>/dev/null | LC_ALL=C sort > "$tmp/srcfiles"
  while IFS= read -r f; do
    grep -qI . "$f" 2>/dev/null || continue
    if grep -qxF -- "$f" "$tmp/covered" || notices_dir_covered "$tmp" "$f"; then continue; fi
    head -n "$NOTICE_HEAD_LINES" "$f" > "$tmp/head"
    hit="$(grep -E -m1 -- "$FOREIGN_HEAD_PATTERN" "$tmp/head")" || continue
    own=1
    grep -o 'SPDX-License-Identifier:[[:space:]]*[^[:space:]]*' "$tmp/head" | sed 's/^[^:]*:[[:space:]]*//' > "$tmp/ids"
    [ -s "$tmp/ids" ] || own=0
    while IFS= read -r id; do
      [ "$id" = "$OWN_SPDX" ] || own=0
    done < "$tmp/ids"
    # Copyright lines: each one must be exactly the own line after the comment marker (an optional final full stop).
    grep -F -- "Copyright" "$tmp/head" | sed 's/^[[:space:]/*#!;-]*//; s/[[:space:]]*$//' > "$tmp/copy" || true
    [ -s "$tmp/copy" ] || own=0
    while IFS= read -r line; do
      [ "$line" = "$OWN_COPYRIGHT" ] || [ "$line" = "$OWN_COPYRIGHT." ] || own=0
    done < "$tmp/copy"
    [ "$own" -eq 1 ] && continue
    echo "notices: $f carries a foreign licence head ($(printf '%s' "$hit" | cut -c1-60)) and no row of \"$NOTICE_SECTION\" in README.md lists it" >&2
    rc=1
  done < "$tmp/srcfiles"
  return "$rc"
}

# Metadata of the workspace: "TARGET<TAB>target directory" and "BIN<TAB>crate directory<TAB>bin name" per bin.
# Paths are relative to the working directory, so they match the crate paths of the table.
NOTICES_BINS_PY='import json, os, re, sys
m = json.load(open(sys.argv[1], encoding="utf-8"))
cwd = os.path.realpath(os.getcwd())
print("TARGET\t" + m["target_directory"])
for p in m["packages"]:
    d = os.path.relpath(os.path.realpath(os.path.dirname(p["manifest_path"])), cwd)
    for t in p["targets"]:
        if "bin" in t["kind"]:
            print("BIN\t" + d + "\t" + t["name"])'

# Exit 0 if the notice file (argv 1) is non-empty and occurs in the output file (argv 2), byte for byte.
NOTICES_CONTAINS_PY='import sys
notice = open(sys.argv[1], "rb").read()
out = open(sys.argv[2], "rb").read()
sys.exit(0 if notice and notice in out else 1)'

# Output direction. $1 scratch dir. Returns 1 per defect, 127 when python3 is missing.
notices_bins() {
  local tmp="$1" rc=0 crate bins bin tdir rowno wpath code c nrowno nwpath nfile
  [ -s "$tmp/rowcrates" ] || return 0
  if ! command -v python3 >/dev/null 2>&1; then
    echo "gates.sh: python3 not found (see README.md, section Tools)" >&2
    return 127
  fi
  if ! cargo metadata --no-deps --format-version 1 --locked > "$tmp/meta.json" 2> "$tmp/meta.err"; then
    echo "notices: cargo metadata failed: $(tail -n 1 "$tmp/meta.err")" >&2
    return 1
  fi
  if ! python3 -I -c "$NOTICES_BINS_PY" "$tmp/meta.json" > "$tmp/bins" 2> "$tmp/bins.err"; then
    echo "notices: cargo metadata cannot be read: $(tail -n 1 "$tmp/bins.err")" >&2
    return 1
  fi
  tdir="$(awk -F '\t' '$1 == "TARGET" { print $2; exit }' "$tmp/bins")"
  for crate in $(cut -f1 "$tmp/rowcrates" | LC_ALL=C sort -u); do
    bins="$(awk -F '\t' -v d="crates/$crate" '$1 == "BIN" && $2 == d { print $3 }' "$tmp/bins")"
    [ -n "$bins" ] || continue
    rowno="$(awk -F '\t' -v c="$crate" '$1 == c { print $2; exit }' "$tmp/rowcrates")"
    wpath="$(awk -F '\t' -v c="$crate" '$1 == c { print $3; exit }' "$tmp/rowcrates")"
    if ! cargo build --locked --bins --manifest-path "crates/$crate/Cargo.toml" > "$tmp/build.log" 2>&1; then
      echo "notices: row $rowno ($wpath): cargo build of crate $crate failed: $(tail -n 1 "$tmp/build.log")" >&2
      rc=1
      continue
    fi
    while IFS= read -r bin; do
      [ -n "$bin" ] || continue
      code=0
      "$tdir/debug/$bin" --licenses < /dev/null > "$tmp/out" 2> "$tmp/err" || code=$?
      if [ "$code" -ne 0 ]; then
        echo "notices: row $rowno ($wpath): $bin --licenses exits $code: $(tail -n 1 "$tmp/err")" >&2
        rc=1
        continue
      fi
      while IFS=$'\t' read -r c nrowno nwpath nfile; do
        [ "$c" = "$crate" ] || continue
        if ! python3 -I -c "$NOTICES_CONTAINS_PY" "$nfile" "$tmp/out"; then
          echo "notices: row $nrowno ($nwpath): $bin --licenses does not print $nfile byte for byte" >&2
          rc=1
        fi
      done < "$tmp/bin_notices"
    done <<< "$bins"
  done
  return "$rc"
}

notices_check() {
  local tmp="$1" rc=0 rowno=0 where lic notice
  if [ ! -f README.md ]; then
    echo "notices: README.md not found next to gates.sh" >&2
    return 1
  fi
  notices_rows > "$tmp/rows"
  if grep -q '^ERR ' "$tmp/rows"; then
    sed -n 's/^ERR /notices: /p' "$tmp/rows" >&2
    return 1
  fi
  : > "$tmp/covered"
  : > "$tmp/rowcrates"
  : > "$tmp/bin_notices"
  while IFS=$'\037' read -r where lic notice; do
    rowno=$((rowno + 1))
    notices_row "$tmp" "$rowno" "$where" "$lic" "$notice" || rc=1
  done < "$tmp/rows"
  notices_reverse "$tmp" || rc=1
  notices_bins "$tmp" || rc=$?
  return "$rc"
}

gate_notices() {
  need cargo || return
  local tmp rc=0
  tmp="$(mktemp -d "${TMPDIR:-/tmp}/gates-notices.XXXXXX")" || return 64
  notices_check "$tmp" || rc=$?
  case "$tmp" in */gates-notices.??????) rm -rf -- "$tmp" ;; esac
  if [ "$rc" -eq 0 ]; then
    echo "gates.sh: notices ok"
  fi
  return "$rc"
}

# ---- mutation gate ----------------------------------------------------------
# The frame of the mutation gate (decision of 25.11.2026):
# - MUTANTS_PFLICHT are the security crates. Each of their runs must end with 0 missed, 0 timeouts and at least one
#   caught mutant (for the first run of a seam crate after the seam rule below); otherwise the gate is red. Every other workspace crate is a report crate: its missed mutants go into
#   target/mutants/bericht.tsv and the log, and the gate stays green. The report crates come from `cargo metadata`, never
#   from a list by hand, so a new crate lands among them and the log names it. A security crate that `cargo metadata`
#   does not know (renamed, removed) is red.
# - Never one run over the whole workspace: one `cargo mutants -p <crate>` per crate, one after the other, each with its
#   own output folder target/mutants/<crate> (the seam run: target/mutants-naht/<crate>). This script never starts two
#   mutation runs at the same time. On peer the board (wb-tafel) holds the one mutation run of the machine; whoever
#   starts the gate there takes the place first.
# - Only changed crates run. WB_MUTANTS_BASIS names a git ref; the crates are those whose folder holds a file that
#   differs from that ref (working tree against the ref, untracked files included), together with every crate that uses
#   one of them (a path dependency in its Cargo.toml, or a text `../<folder>/` in one of its files, as with
#   `include_str!`). A changed file below this folder but outside every crate folder (spec/, ansicht/, README.md, ...)
#   selects the crates whose files (source, tests, build.rs, benches, README, case files) name its path relative to this
#   folder, or name a folder above it as a whole path (`../../spec/start` for spec/start/README.md; a crate that loops
#   over the folder reads the file), together with the crates that use them; the log gives each crate the first place
#   (`reads spec/start/ at crates/start/tests/faelle.rs:109`). Comments and prose count, because the search cannot tell
#   them from code: when in doubt, more crates run. A single word (`spec`, `README.md`) is a path only after `../` or
#   `rust/`, or in quotes on a line that builds a path. When no crate names the file or a folder above it, every
#   security crate runs (fail closed). Cargo.lock, Cargo.toml, gates.sh, deny.toml, rust-toolchain*, everything below
#   .cargo/ and everything below crates/ that no crate of `cargo metadata` owns select every security crate at once,
#   whatever a crate names. One exception for Cargo.lock: when its diff against the merge base changes nothing but the
#   entries of the `dependencies` lists of workspace packages (packages without a `source` line), each entry a workspace
#   package, and no version, checksum or other line, it selects the crates whose list changed, like a change of their own
#   files (with the crates that use them); any other change of Cargo.lock, or a diff the plan cannot read, selects every
#   security crate as before (fail closed). Files outside this folder are not in the copy that cargo-mutants tests, so they select
#   nothing. A changed list of exclusions mutants/<folder>.liste selects the crate of that folder, in full (a list
#   with no crate of its name selects every security crate).
# - The base is meant as a fork point: the change is the working tree against `git merge-base HEAD <base>`, so newer
#   commits of the base branch do not count. When there is no merge base, every security crate runs in full (fail closed).
# - With a base, each chosen crate runs `cargo mutants -p <crate> --in-diff target/mutants-diff.patch`: only the mutants on
#   the changed lines (the diff of the same change, untracked files included), also for the second run with the feature
#   `pruefbau`. A crate chosen only because it reads or uses a changed file has no mutant in the diff and ends green with
#   a note. A crate chosen by a shared file (Cargo.lock, gates.sh, ...) or because no crate names the file runs in full:
#   a diff of such a file holds no mutant, and that case fails closed.
# - cargo-mutants names a file that a crate reaches through `#[path]` (for example from src/bin/) by the joined path with
#   `..` and compares that name with the diff as it is. Before the runs, the gate asks `cargo mutants --list-files --json`
#   for the names of the crates that run in the diff and adds each changed file to the diff under its name as well. A
#   failed list or a name that does not resolve to the same file inside this folder is red (MUTANTS_NAMEN_PY).
# - The seam rule (decision of the orchestrator, 29.11.2026). For a crate of NAHT_CRATES the first run (without features) is
#   judged after the second run (with the feature `pruefbau`). A missed mutant of the first run counts as caught when the
#   gate finds all of this in mutants.out/outcomes.json of both runs and in the source: the second run has exactly one
#   mutant of the same name, and its record is the same (file, line, column, replacement, span, function); that one is
#   caught (a TIMEOUT never counts this way); and the mutated function is the same in both builds. The last means that
#   neither the function with its attributes nor an item or block around it, an inner attribute of its file or a
#   declaration of a module on the way from the crate root names `pruefbau` (so no `cfg(feature = "pruefbau")` and no
#   `cfg(not(feature = "pruefbau"))`; comments do not count). A mutant outside a function is judged by the item around
#   it. In doubt nothing counts (fail closed): results that cannot be read, results older than the run, a missed.txt
#   that names other mutants than outcomes.json, a name that is not unique, a file that no module declaration reaches.
#   The log gives per crate the number of mutants counted this way and, for every other missed mutant, the reason. The
#   second run still needs 0 missed mutants and 0 timeouts that are not listed below. Code behind the feature stays in
#   the list erster (mutants/README.md).
#   alt: "MUTANTS_PFLICHT are the security crates. Each of their runs must end with 0 missed, 0 timeouts and at least one
#   caught mutant" held for the first run of a seam crate as well, so that every mutant caught only by the seam tests
#   (behind the feature since 23.11.2026) made it red.
# - A TIMEOUT counts as caught only when it is listed in MUTANTS_TIMEOUT_BEGRUENDET (exact mutant name, with its reason)
#   and the log of that mutant (mutants.out/log/) holds the line of a failed test (`test ... FAILED`): the mutant makes the
#   test process hang after a test has already failed. An entry whose name no longer fits (line moved) counts for nothing.
# - Without WB_MUTANTS_BASIS every security crate runs: this is the run before a state is published. When the change
#   cannot be determined (no git, an unknown ref, a failing diff), every security crate runs as well (fail closed).
#   Report crates run only when they changed against a base.
# - Windows code is left out in .cargo/mutants.toml; its mutants run on the Windows test machine, before every delivery
#   under Windows.
# frist is in the list because the security crates read and write their sockets with a time limit through it, and a run
# of `cargo mutants -p <crate>` does not mutate a crate it depends on (decision of 29.11.2026).
# plattform and plattform-helfer are in the list because they are the security boundary of the Windows enclosure: the
# platform service and its helper parse every request line and decide which run a caller may start (decision of
# 30.11.2026).
# winsys is in the list because its pure parts make the security decisions of the Windows enclosure (own list, redirection,
# owner of the control pipe, grants, limits of the helper job); its Win32 calls in src/sys/windows.rs are left out like
# every Windows file (decision of 30.11.2026).
# winpfad is in the list because it holds the rule for a Windows path that winsys, einschluss and start take from it
# (contract windows-einschluss, addendum "eine Stelle der Pfadregel"); a run of `cargo mutants -p winsys` or
# `-p einschluss` does not mutate it (decision of the orchestrator, 30.11.2026).
# vorgabe-leser is in the list because it checks the rights of the company default and opens it for the service and for
# "Lauf starten" (H3 at the descriptors, the owner, the bound); a run of `cargo mutants -p dienst` or `-p lauf` does not
# mutate it (decision of the orchestrator on E5, 03.12.2026).
# gate is in the list because the hook program wb-gate decides about every tool call of an agent before it runs (contract
# rust/spec/gate, E7; decision of the orchestrator, 04.12.2026).
# rahmen is in the list because it holds the frame codec of the service socket (moved out of dienst); a run of
# `cargo mutants -p dienst` no longer mutates it (decision of the orchestrator, 16.12.2026).
# kosten is in the list because its core sums the cost lines, decides the budget warning and maps the code to the exit, and the
# export for project billing writes from it (contract rust/spec/kosten-auswertung, section 11: 0 MISSED in the core and in the
# mapping of code to exit; decision of the orchestrator, 15.12.2026). Its Windows branches in src/anschluss.rs and src/datei.rs
# fall under the Windows run, not under this rule. The first run may name mutants for a list kosten.liste in rust/mutants;
# none is listed yet, and the file does not exist.
MUTANTS_PFLICHT="anmelden einschluss stelle datentor modellweg halter dienst rahmen peerkanal werkbank-pruefen lauf vorgabe-helfer vorgabe-leser frist plattform plattform-helfer winsys winpfad dienstrahmen gate anker exporttor kosten sicherung"

# The merge base of HEAD and WB_MUTANTS_BASIS, set by mutants_plan; empty means every run is a full run.
MUTANTS_GABEL=""

# TIMEOUTs that count as caught (see the header above). Each entry is the exact name of the mutant as cargo-mutants prints it
# in timeout.txt, with its reason and the measurement. A line that moved makes the entry useless: the TIMEOUT is red again;
# the entry is then moved to the new line (`./gates.sh mutants-list`). Add an entry only with the proof of a run.
MUTANTS_TIMEOUT_BEGRUENDET=(
  # halter, `Dienst::anfrage -> bool with true`: the service then accepts every request and keeps the connections open, so
  # the test process does not end; its log already holds failed tests (annahme_bedient_haelt_die_grenze_und_endet_mit_halt
  # and five more). The hang is the right catch; the failed tests prove it. Measured in the full run of halter without the
  # feature (results of the halter mutant run, section "TIMEOUT mit Grund"); the line is that of the list at the state of
  # 25.11.2026.
  'crates/halter/src/dienst.rs:378:9: replace Dienst::anfrage -> bool with true'
  # halter, `Dienst::eigenabfrage_bei -> Option<String>` with None, Some(String::new()) and Some("xyzzy".into()): the
  # service then never finds the target of its own query, so no query comes; the loop tests (`eigenabfrage_*` in
  # tests/dienst.rs) wait up to HAENGEGRENZE (60 s) for one, and the test process outlives the timeout of the run after 8
  # failed tests. Measured in the run over the diff of the rule after nicht_berechtigt (29.11.2026): 3 TIMEOUT with 8 failed
  # tests in each log, and with --timeout 180 all three caught.
  'crates/halter/src/dienst.rs:476:9: replace Dienst::eigenabfrage_bei -> Option<String> with None'
  'crates/halter/src/dienst.rs:476:9: replace Dienst::eigenabfrage_bei -> Option<String> with Some(String::new())'
  'crates/halter/src/dienst.rs:476:9: replace Dienst::eigenabfrage_bei -> Option<String> with Some("xyzzy".into())'
)

# argv: cargo metadata (JSON), then `alle` or a file with the changed paths (relative to this folder), then
# MUTANTS_PFLICHT, then the diff of Cargo.lock (`git diff -U0`) and the Cargo.lock of the merge base (both empty when there
# is none: a changed Cargo.lock then selects every security crate). Prints FEHLT <crate> per unknown security crate, LISTE <crate> per report crate, then
# WAHL <crate> <reason> per crate to run: security crates in the order of MUTANTS_PFLICHT, then report crates; last
# TOR <gate> <reason> per gate of this file that reads a changed file without a crate reader (TORLESER below).
MUTANTS_PLAN_PY='import json, os, re, sys
m = json.load(open(sys.argv[1], encoding="utf-8"))
mode = sys.argv[2]
pflicht = sys.argv[3].split()
root = os.path.realpath(m["workspace_root"])
ids = set(m["workspace_members"])
pakete = [p for p in m["packages"] if p["id"] in ids]
crates = {}
for p in pakete:
    crates[p["name"]] = os.path.relpath(os.path.realpath(os.path.dirname(p["manifest_path"])), root)
for n in pflicht:
    if n not in crates:
        print("FEHLT\t" + n)
bericht = sorted(n for n in crates if n not in pflicht)
for n in bericht:
    print("LISTE\t" + n)
reihe = [n for n in pflicht if n in crates] + bericht
if mode == "alle":
    for n in pflicht:
        if n in crates:
            print("WAHL\t" + n + "\tno base: every security crate")
    sys.exit(0)
def immer_alle(f):
    # Files that steer the build or this gate itself: no text search, whatever a crate names.
    name = f.split("/")[-1]
    if f.startswith(".cargo/") or f.startswith("crates/") or name in ("Cargo.toml", "Cargo.lock"):
        return True
    return "/" not in f and (name in ("gates.sh", "deny.toml") or name.startswith("rust-toolchain"))
# Cargo.lock (see the header): the workspace packages whose dependency list is the only thing the diff changes, or None
# (every security crate runs). Each hunk of the diff (-U0) lies inside the list of one package, in the old and in the new
# file; its lines are entries of a workspace package; the package has no source and is a crate of cargo metadata.
LOCK_EINTRAG = re.compile(r" \"([A-Za-z0-9_-]+)\",")
def lock_lesen(zeilen):
    # Per line: the package whose dependency list holds it (opening line included), and the names of the packages
    # without source; None when a list does not close.
    lage, pakete, ohne_quelle, paket, offen = [None] * len(zeilen), [], set(), None, False
    for i, z in enumerate(zeilen):
        if offen:
            if z == "]":
                offen = False
            else:
                lage[i] = paket
        elif z == "[[package]]":
            paket = {}
            pakete.append(paket)
        elif z.startswith("["):
            paket = None
        elif paket is not None and z == "dependencies = [":
            offen = True
            lage[i] = paket
        elif paket is not None and re.fullmatch(r"[a-z]+ = .*", z):
            paket.setdefault(z.split(" = ")[0], z.split(" = ", 1)[1].strip("\""))
    if offen:
        return None
    for p in pakete:
        if "source" not in p and "name" in p:
            ohne_quelle.add(p["name"])
    return lage, ohne_quelle
def lf_zeilen(text):
    # Split at the line feed only, as git counts lines: splitlines() also splits at a form feed, \x1c to \x1e, \x85 and the
    # separators of Unicode, so one such character in a file would shift every line number after it (a hunk would then hold other
    # lines than git names). A carriage return stays at the end of its line: a file with CRLF then fails to match, and every
    # security crate runs in full (fail closed). No empty last element after the final line feed.
    z = text.split("\n")
    if z and z[-1] == "":
        z.pop()
    return z
def lock_kanten(diffpfad, altpfad):
    try:
        diff = lf_zeilen(open(diffpfad, encoding="utf-8", newline="").read())
        alt = lf_zeilen(open(altpfad, encoding="utf-8", newline="").read())
        neu = lf_zeilen(open(os.path.join(root, "Cargo.lock"), encoding="utf-8", newline="").read())
    except (OSError, UnicodeDecodeError):
        return None
    la, ln = lock_lesen(alt), lock_lesen(neu)
    if la is None or ln is None:
        return None
    kopf = ["diff --git a/Cargo.lock b/Cargo.lock", None, "--- a/Cargo.lock", "+++ b/Cargo.lock"]
    if len(diff) < 5 or not re.fullmatch(r"index [0-9a-f]+\.\.[0-9a-f]+( 100644)?", diff[1]) or diff[0] != kopf[0] or diff[2:4] != kopf[2:4]:
        return None
    kanten, i = set(), 4
    while i < len(diff):
        h = re.fullmatch(r"@@ -(\d+)(?:,(\d+))? \+(\d+)(?:,(\d+))? @@.*", diff[i])
        if not h:
            return None
        s, n, t, m = int(h.group(1)), int(h.group(2) or 1), int(h.group(3)), int(h.group(4) or 1)
        weg, dazu = diff[i + 1:i + 1 + n], diff[i + 1 + n:i + 1 + n + m]
        i += 1 + n + m
        if [z[:1] for z in weg] != ["-"] * n or [z[:1] for z in dazu] != ["+"] * m:
            return None
        # The package in each file: for removed or added lines the list that holds them all, for an empty side the list
        # that holds the line before the gap (git counts the gap after line s, or t).
        seiten = []
        for zeilen, (lage, namen), start, zahl, teil in ((alt, la, s, n, weg), (neu, ln, t, m, dazu)):
            nummern = range(start - 1, start - 1 + zahl) if zahl else [start - 1]
            if min(nummern) < 0 or max(nummern) >= len(zeilen):
                return None
            if [zeilen[k] for k in nummern][:zahl] != [z[1:] for z in teil]:
                return None
            pakete = set(id(lage[k]) if lage[k] is not None else None for k in nummern)
            if len(pakete) != 1 or None in pakete:
                return None
            for z in teil:
                e = LOCK_EINTRAG.fullmatch(z[1:])
                if not e or e.group(1) not in namen:
                    return None
            seiten.append(lage[nummern[0]])
        pa, pn = seiten
        if pa.get("name") != pn.get("name") or pa.get("version") != pn.get("version") or "source" in pa or "source" in pn:
            return None
        name = pn.get("name")
        if name not in crates:
            return None
        kanten.add(name)
    return kanten or None
kanten = None
if len(sys.argv) > 5 and sys.argv[4] and sys.argv[5]:
    try:
        kanten = lock_kanten(sys.argv[4], sys.argv[5])
    except Exception:
        kanten = None
grund = {}
# A reason that runs a crate in full (gate_mutants reads these prefixes) always wins over a reason that limits it to the
# diff, whatever the order of the changed files; between two reasons of the same kind the first one stays.
VOLL = ("shared file changed", "exclusion list changed")
def waehle(n, g):
    if n not in grund or (g.startswith(VOLL) and not grund[n].startswith(VOLL)):
        grund[n] = g
alle = None
fremd = []
for f in open(mode, encoding="utf-8").read().splitlines():
    if not f:
        continue
    # The exclusions of one crate (mutants/<folder>.liste): that crate runs, in full; an unknown name selects every
    # security crate (gate_mutants then refuses the file).
    liste = re.fullmatch(r"mutants/([A-Za-z0-9_-]+)\.liste", f)
    if liste:
        eigen = [n for n, d in crates.items() if d == "crates/" + liste.group(1)]
        for n in eigen:
            waehle(n, "exclusion list changed: " + f)
        if not eigen and alle is None:
            alle = "shared file changed: " + f + " (no crate of this name)"
        continue
    if f == "Cargo.lock" and kanten is not None:
        for n in sorted(kanten):
            waehle(n, "changed: Cargo.lock (dependency list of " + n + ")")
        continue
    treffer = [n for n, d in crates.items() if f.startswith(d + "/")]
    for n in treffer:
        waehle(n, "changed: " + f)
    if not treffer:
        if immer_alle(f):
            if alle is None:
                alle = "shared file changed: " + f
        else:
            fremd.append(f)
texte = {}
for n, d in crates.items():
    texte[n] = []
    for ordner, unter, dateien in os.walk(os.path.join(root, d)):
        unter[:] = sorted(u for u in unter if u != "target")
        for datei in sorted(dateien):
            try:
                text = open(os.path.join(ordner, datei), encoding="utf-8", errors="replace").read()
            except OSError:
                continue
            texte[n].append((os.path.relpath(os.path.join(ordner, datei), root), text))
def nadeln(f):
    # The file itself, then every folder above it (below rust/), the nearest first.
    teile = f.split("/")
    return [(f, True)] + [("/".join(teile[:i]), False) for i in range(len(teile) - 1, 0, -1)]
def muster(nadel, datei):
    # A path is named when it is not the tail of a longer name (no name character before it), and for a folder
    # when no further name follows it. A single word (spec, README.md) is a path only after ../ or rust/, or in
    # quotes on a line that builds a path (see suche); otherwise a JSON key or a word of prose would count.
    vor = "(?<![A-Za-z0-9_\\-])" if "/" in nadel else "(?:(?<=\\.\\./)|(?<=rust/)|(?<=[\"\\x27`]))"
    nach = "(?![A-Za-z0-9_\\-])" if datei else "(?!/?[A-Za-z0-9_\\-])"
    return re.compile(vor + re.escape(nadel) + nach)
def suche(mu, text, einzeln):
    for m in mu.finditer(text):
        vorn = text[max(0, m.start() - 5):m.start()]
        if not einzeln or vorn.endswith("../") or vorn.endswith("rust/"):
            return m
        a = text.rfind("\n", 0, m.start()) + 1
        b = text.find("\n", m.end())
        zeile = text[a:] if b < 0 else text[a:b]
        if any(k in zeile for k in ("join(", "Path", "push(", "MANIFEST_DIR")):
            return m
    return None
gelesen = {}
def leser(f):
    treffer = {}
    for nadel, datei in nadeln(f):
        if nadel not in gelesen:
            mu = muster(nadel, datei)
            gelesen[nadel] = {}
            for n in crates:
                for pfad, text in texte[n]:
                    if nadel not in text:
                        continue
                    m = suche(mu, text, "/" not in nadel)
                    if m:
                        gelesen[nadel][n] = "reads " + nadel + ("" if datei else "/") + " at " + pfad + ":" + str(text.count("\n", 0, m.start()) + 1)
                        break
        for n, g in gelesen[nadel].items():
            treffer.setdefault(n, g)
    return treffer
# Files below rust/ whose reader is a gate of this file, not a crate (decision of the orchestrator, 05.12.2026): rust/paket.sh
# is read by the unit tests of the package build (gate paket, paket/test_bau.py). Such a file selects no crate; the gate runs.
# The gate counts as reader only while its file names the changed file as a path (as in leser); otherwise the file has no
# reader and every security crate runs, in full (fail closed). Any other file without a crate reader still selects them all.
TORLESER = {"paket.sh": ("paket", "paket/test_bau.py")}
tore = {}
def torleser(f):
    eintrag = TORLESER.get(f)
    if eintrag is None:
        return None
    tor, pfad = eintrag
    try:
        text = open(os.path.join(root, pfad), encoding="utf-8", errors="replace").read()
    except OSError:
        return None
    m = suche(muster(f, True), text, "/" not in f)
    if not m:
        return None
    return tor, "reads " + f + " at " + pfad + ":" + str(text.count("\n", 0, m.start()) + 1)
for f in fremd:
    gefunden = leser(f)
    tor = torleser(f)
    if tor is not None:
        tore.setdefault(tor[0], tor[1])
    if not gefunden and tor is None and alle is None:
        alle = "shared file changed: " + f + " (no crate names it)"
    for n, g in gefunden.items():
        grund.setdefault(n, g)
uses = {n: set() for n in crates}
for p in pakete:
    for d in p["dependencies"]:
        if d.get("path"):
            dp = os.path.relpath(os.path.realpath(d["path"]), root)
            for q, qd in crates.items():
                if qd == dp and q != p["name"]:
                    uses[p["name"]].add(q)
for n in crates:
    marken = [(q, "../" + os.path.basename(qd) + "/") for q, qd in crates.items() if q != n]
    for pfad, text in texte[n]:
        for q, marke in marken:
            if marke in text:
                uses[n].add(q)
neu = True
while neu:
    neu = False
    for n in crates:
        if n in grund:
            continue
        for q in sorted(uses[n]):
            if q in grund:
                grund[n] = "uses " + q
                neu = True
                break
if alle is not None:
    for n in pflicht:
        if n in crates:
            waehle(n, alle)
for n in reihe:
    if n in grund:
        print("WAHL\t" + n + "\t" + grund[n])
for t in sorted(tore):
    print("TOR\t" + t + "\t" + tore[t])'

# Writes the plan to $1/plan (lines of MUTANTS_PLAN_PY). Returns 1 when the crates cannot be listed.
mutants_plan() {
  local tmp="$1" basis="${WB_MUTANTS_BASIS:-}" mode=alle gabel
  MUTANTS_GABEL=""
  if ! command -v python3 >/dev/null 2>&1; then
    echo "gates.sh: python3 not found (see README.md, section Tools)" >&2
    return 127
  fi
  if ! mutants_cargo_ziel metadata --no-deps --format-version 1 --locked > "$tmp/meta.json" 2> "$tmp/meta.err"; then
    echo "gates.sh: cargo metadata failed: $(tail -n 1 "$tmp/meta.err")" >&2
    return 1
  fi
  if [ -z "$basis" ]; then
    echo "gates.sh: mutants: no WB_MUTANTS_BASIS, every security crate runs"
  elif ! git rev-parse --verify --quiet "$basis^{commit}" > /dev/null 2>&1; then
    echo "gates.sh: mutants: WB_MUTANTS_BASIS '$basis' does not resolve to a commit; every security crate runs (fail closed)"
  elif ! gabel="$(git merge-base HEAD "$basis" 2> "$tmp/gabel.err")" || [ -z "$gabel" ]; then
    echo "gates.sh: mutants: HEAD and '$basis' have no merge base ($(tail -n 1 "$tmp/gabel.err")); every security crate runs, in full (fail closed)"
  elif ! { git diff --name-only --no-renames --relative "$gabel" -- && git ls-files --others --exclude-standard; } \
      > "$tmp/changed" 2> "$tmp/changed.err"; then
    echo "gates.sh: mutants: the change against '$basis' cannot be determined ($(tail -n 1 "$tmp/changed.err")); every security crate runs, in full (fail closed)"
  else
    mode="$tmp/changed"
    MUTANTS_GABEL="$gabel"
    echo "gates.sh: mutants: base $basis, merge base ${gabel:0:12}, $(grep -c . "$tmp/changed") changed files below rust/"
  fi
  # A changed Cargo.lock: its diff (-U0, the same fixed options as mutants_diff) and its state at the merge base, for the
  # exception of the dependency lists (MUTANTS_PLAN_PY). Either one missing: empty names, and every security crate runs.
  local lock_diff="" lock_alt=""
  if [ -n "$MUTANTS_GABEL" ] && grep -qxF Cargo.lock "$tmp/changed" \
      && git diff --no-ext-diff --no-color --no-textconv --src-prefix=a/ --dst-prefix=b/ --no-renames --relative -U0 \
        "$MUTANTS_GABEL" -- Cargo.lock > "$tmp/lock.diff" 2> /dev/null \
      && git show "$MUTANTS_GABEL:./Cargo.lock" > "$tmp/lock.alt" 2> /dev/null; then
    lock_diff="$tmp/lock.diff"
    lock_alt="$tmp/lock.alt"
  fi
  if ! python3 -I -c "$MUTANTS_PLAN_PY" "$tmp/meta.json" "$mode" "$MUTANTS_PFLICHT" "$lock_diff" "$lock_alt" > "$tmp/plan" 2> "$tmp/plan.err"; then
    echo "gates.sh: cargo metadata cannot be read: $(tail -n 1 "$tmp/plan.err")" >&2
    return 1
  fi
}

# Writes the diff of the change (merge base against the working tree below this folder, untracked files as new files) to $1.
# The paths are relative to this folder, as cargo-mutants names its mutants. The prefixes are fixed to a/ and b/: cargo-mutants
# strips only those, and a git configuration such as diff.mnemonicPrefix (prefixes c/, w/, i/) or diff.noprefix would leave a
# path that names no file, so that --in-diff finds no mutant and the run ends green without testing anything (measured on
# 25.11.2026: 0 instead of 33 mutants of dienst). External diff programs and colour are switched off for the same reason.
# Afterwards every header of a file must carry these prefixes (or /dev/null); otherwise the diff is refused (fail closed).
mutants_diff() {
  local out="$1" f
  local fest=(--no-ext-diff --no-color --no-textconv --src-prefix=a/ --dst-prefix=b/)
  mkdir -p "$(dirname "$out")" || return
  git diff "${fest[@]}" --no-renames --relative "$MUTANTS_GABEL" -- . > "$out" || return
  while IFS= read -r f; do
    [ -n "$f" ] || continue
    git diff "${fest[@]}" --no-index -- /dev/null "$f" >> "$out" || [ "$?" -eq 1 ] || return
  done < <(git ls-files --others --exclude-standard)
  mutants_diff_pruefen "$out"
}

# Checks the headers of the diff in $1: in each file section (from `diff --git` to its first `@@`), a line `--- ` must name
# a/<path> or /dev/null and a line `+++ ` must name b/<path> or /dev/null. Lines inside the hunks are not headers (a removed
# line `-- x` reads `--- x` there) and are not checked.
mutants_diff_pruefen() {
  local schlecht
  schlecht="$(awk '
    /^diff --git / { kopf = 1; next }
    /^@@/ { kopf = 0; next }
    kopf && /^--- / && $0 !~ /^--- (a\/|\/dev\/null$)/ { print NR ": " $0; next }
    kopf && /^\+\+\+ / && $0 !~ /^\+\+\+ (b\/|\/dev\/null$)/ { print NR ": " $0 }
  ' "$1")" || return
  if [ -n "$schlecht" ]; then
    echo "gates.sh: mutants: the diff $1 has a header without the prefix a/ or b/; cargo-mutants would find no mutant (fail closed):" >&2
    printf '%s\n' "$schlecht" | head -n 5 >&2
    return 1
  fi
}

# cargo-mutants names a file that a crate reaches through `#[path]` by the joined path, without resolving `..`: the module
# `#[path = "../ordnerpruefung.rs"]` of `crates/plattform/src/bin/wb-ordner.rs` is `crates/plattform/src/bin/../ordnerpruefung.rs`
# (cargo-mutants 27.1.0, src/visit.rs find_mod_source). `--in-diff` compares that name with the paths of the diff as they are
# (src/in_diff.rs), so a changed file under such a name matches nothing, and its mutants would not run while the run ends
# green. MUTANTS_NAMEN_PY reads the names of `cargo mutants --list-files --json` and appends, for each name that is not
# normalized and whose normalized path is in the diff, a copy of that file section under the name of cargo-mutants. A name
# that does not resolve to the same file inside the folder (absolute, above the folder, missing, through a link) is refused
# (fail closed).
MUTANTS_NAMEN_PY='import json, os, posixpath, sys
# argv: the diff, the list of cargo-mutants (JSON). Appends to the diff; prints the added names, one per line.
# A name that cannot be resolved or a list that cannot be read: FEHLER<TAB>reason on stdout, exit 1.
diff, liste = sys.argv[1], sys.argv[2]
def fehler(grund):
    print("FEHLER\t" + grund)
    sys.exit(1)
try:
    namen = json.load(open(liste, encoding="utf-8"))
except Exception as e:
    fehler("the list of cargo-mutants cannot be read: %s" % e)
if not isinstance(namen, list) or not all(isinstance(n, dict) and isinstance(n.get("path"), str) for n in namen):
    fehler("the list of cargo-mutants has no path per entry")
text = open(diff, encoding="utf-8", errors="surrogateescape").read()
abschnitte, pfad = {}, None
for zeile in text.splitlines(True):
    if zeile.startswith("diff --git "):
        pfad = None
        aktuell = [zeile]
        continue
    if pfad is None and zeile.startswith("+++ b/"):
        pfad = zeile[6:].rstrip("\n")
        abschnitte.setdefault(pfad, aktuell)
    aktuell.append(zeile)
neu = []
for name in sorted(set(n["path"] for n in namen)):
    norm = posixpath.normpath(name)
    if norm == name:
        continue
    if name.startswith("/") or norm == ".." or norm.startswith("../"):
        fehler("%s does not resolve to a path inside the folder" % name)
    try:
        gleich = os.path.samefile(name, norm) and os.path.realpath(name) == os.path.realpath(norm)
    except OSError as e:
        fehler("%s does not resolve to %s: %s" % (name, norm, e))
    if not gleich or os.path.islink(norm) or os.path.realpath(norm) != os.path.join(os.path.realpath("."), norm):
        fehler("%s does not resolve to %s (link)" % (name, norm))
    if norm not in abschnitte or name in abschnitte:
        continue
    kopf, teil = True, []
    for zeile in abschnitte[norm]:
        if zeile.startswith("@@"):
            kopf = False
        if kopf and zeile.startswith("diff --git "):
            zeile = "diff --git a/%s b/%s\n" % (name, name)
        elif kopf and zeile.rstrip("\n") == "--- a/" + norm:
            zeile = "--- a/%s\n" % name
        elif kopf and zeile.rstrip("\n") == "+++ b/" + norm:
            zeile = "+++ b/%s\n" % name
        teil.append(zeile)
    neu.append((name, teil))
with open(diff, "a", encoding="utf-8", errors="surrogateescape") as f:
    for name, teil in neu:
        if not text.endswith("\n"):
            f.write("\n"); text += "\n"
        f.write("".join(teil))
        print(name)
'

# Appends to the diff $1 the sections under the names of cargo-mutants (MUTANTS_NAMEN_PY) for the crates $2...: one call of
# `cargo mutants --list-files --json` (no build). A failed call or a name that does not resolve is red (return 1).
mutants_diff_namen() {
  local diff="$1" tmp rc=0 c grund
  shift
  [ "$#" -gt 0 ] || return 0
  local pargs=()
  for c in "$@"; do pargs+=(-p "$c"); done
  tmp="$(mktemp -d "${TMPDIR:-/tmp}/gates-namen.XXXXXX")" || return 1
  if ! mutants_cargo "" "${pargs[@]}" --list-files --json > "$tmp/liste.json" 2> "$tmp/liste.err"; then
    echo "gates.sh: mutants: cargo mutants --list-files failed ($(tail -n 1 "$tmp/liste.err")); the names of the diff cannot be checked (fail closed)" >&2
    rc=1
  elif ! python3 -I -c "$MUTANTS_NAMEN_PY" "$diff" "$tmp/liste.json" > "$tmp/neu" 2>&1; then
    grund="$(tail -n 1 "$tmp/neu")"
    echo "gates.sh: mutants: the names of cargo-mutants do not fit the diff: ${grund#FEHLER$'\t'} (fail closed)" >&2
    rc=1
  else
    echo "gates.sh: mutants: diff sections added under the names of cargo-mutants: $(grep -c . "$tmp/neu")$(sed 's/^/ /' "$tmp/neu" | tr -d '\n')"
  fi
  case "$tmp" in */gates-namen.??????) rm -rf -- "$tmp" ;; esac
  return "$rc"
}

# The Python for mutants_code_zeilen: it reads .cargo/mutants.toml with tomllib, so it must be Python 3.11 or later
# (/usr/bin/python3 of macOS is older). The first of python3, python3.14, python3.13, python3.12 and python3.11 on PATH
# that imports tomllib; printed as its path. None: a message that names tomllib, and 1 (the caller is red, not silent).
mutants_python() {
  local p pfad
  for p in python3 python3.14 python3.13 python3.12 python3.11; do
    pfad="$(command -v "$p" 2> /dev/null)" || continue
    if "$pfad" -I -c "import tomllib" > /dev/null 2>&1; then
      printf '%s\n' "$pfad"
      return 0
    fi
  done
  echo "gates.sh: mutants: no tomllib: no python3, python3.14, python3.13, python3.12 or python3.11 on PATH imports tomllib (Python 3.11 or later); the exclude_globs of .cargo/mutants.toml cannot be read, so the changed lines of code cannot be counted (fail closed)" >&2
  return 1
}

# Counts the changed lines of code of crate $1 in the diff $2: added lines in a .rs file below the folder of the crate, outside
# the exclude_globs of .cargo/mutants.toml, that are not blank, not a comment, not an attribute, not a `use` or `mod` line and
# not only brackets or punctuation. Prints the number (0 when the crate cannot be found: the caller then treats it as changed).
# Two kinds of lines no Linux build can test do not count either (see win_bereiche and sichtbar below): lines of a fn, impl,
# mod or block behind exactly `#[cfg(windows)]`, and a line that only changes its visibility. A removed `#[cfg(...)]` or
# `#[cfg_attr(...)]` counts the item it carried as changed code (cfg_item_zeilen below).
mutants_code_zeilen() {
  local py
  py="$(mutants_python)" || return 1
  mutants_cargo_ziel metadata --no-deps --format-version 1 2>/dev/null | "$py" -I -c '
import fnmatch, json, os, re, subprocess, sys
crate, patch = sys.argv[1], sys.argv[2]
gabel = sys.argv[3] if len(sys.argv) > 3 else ""
modus = sys.argv[4] if len(sys.argv) > 4 else ""
# Prints the number on the first line. When it is not 0, a second line names the first three counted lines (file:line)
# and, for a file whose lines under #[cfg(test)] could not be told apart, why each of its lines counted as code.
# With the fourth argument `riegel` it prints only the bar against weakened tests: the line `removed<TAB>added<TAB>doubts`
# when the diff removes more check lines than it adds in the areas that do not count as code (tests/, benches/ and examples/
# of the crate, lines under #[cfg(test)], see riegel_zaehlen below), else nothing; the gate then runs the crate in full.
# Lines under #[cfg(test)] are no code here, because cargo-mutants makes no mutant the gate must catch there: the lines of
# a module `#[cfg(test)] mod x { ... }` (from the module line to its closing brace) and every line of a file that is only
# reached through declarations `#[cfg(test)] mod x;`. Everything else counts, also in doubt (fail closed): a file that
# cannot be read as Rust source, a diff line that is not the line of the file, a declaration inside an inline module.
try:
    meta = json.load(sys.stdin)
except Exception:
    print(-1); sys.exit(0)
wurzel = os.getcwd()
ordner = None
wurzeln = set()
mut_wurzeln = set()
for p in meta.get("packages", []):
    if p.get("name") == crate:
        ordner = os.path.relpath(os.path.dirname(p["manifest_path"]), wurzel)
        wurzeln = set(os.path.relpath(t["src_path"], wurzel) for t in p.get("targets", []) if t.get("src_path"))
        # The targets cargo-mutants 27.1.0 mutates (src/package.rs, should_mutate_target): lib, bin, proc-macro and the
        # library kinds; not test, bench, example or custom-build.
        mut_wurzeln = set(os.path.relpath(t["src_path"], wurzel) for t in p.get("targets", []) if t.get("src_path")
                          and set(t.get("kind", [])) & {"lib", "bin", "proc-macro", "cdylib", "dylib", "rlib", "staticlib"})
if ordner is None:
    print(-1); sys.exit(0)
import tomllib
globs = []
try:
    with open(".cargo/mutants.toml", "rb") as f:
        globs = tomllib.load(f).get("exclude_globs", [])
except FileNotFoundError:
    pass
except Exception:
    print(-1); sys.exit(0)
CFG_TEST = re.compile(r"#\s*\[\s*cfg\s*\(\s*test\s*\)\s*\]")
zerlegt = {}
rein = {}
def zerlegen(pfad, text=None):
    # The text of the file (or, with text, of that text under the key "alt:" + pfad) with every comment blanked and every
    # bracket inside a literal blanked (offsets and lines stay), the pairs of brackets, the depth before each offset and the
    # offset of each line; None when that fails. rein[key] is the same text with the whole content of every literal
    # blanked as well.
    key = pfad if text is None else "alt:" + pfad
    if key in zerlegt:
        return zerlegt[key]
    zerlegt[key] = None
    if text is None:
        try:
            s = open(pfad, encoding="utf-8").read()
        except (OSError, UnicodeDecodeError):
            return None
    else:
        s = text
    c, n = list(s), len(s)
    r = list(s)
    def leer(a, b, nur_struktur):
        for k in range(a, min(b, n)):
            if r[k] != "\n":
                r[k] = " "
            if c[k] != "\n" and (not nur_struktur or c[k] in "{}[]();#"):
                c[k] = " "
    ident = re.compile(r"[A-Za-z0-9_]")
    roh = re.compile(r"r(#*)\x22")
    i = 0
    while i < n:
        ch = s[i]
        if s.startswith("//", i):
            j = s.find("\n", i)
            j = n if j < 0 else j
            leer(i, j, False)
            i = j
        elif s.startswith("/*", i):
            tiefe, j = 1, i + 2
            while j < n and tiefe:
                if s.startswith("/*", j):
                    tiefe, j = tiefe + 1, j + 2
                elif s.startswith("*/", j):
                    tiefe, j = tiefe - 1, j + 2
                else:
                    j += 1
            if tiefe:
                return None
            leer(i, j, False)
            i = j
        elif ch == "r" and roh.match(s, i) and (i == 0 or not ident.match(s[i - 1])
                or (s[i - 1] in "bc" and (i < 2 or not ident.match(s[i - 2])))):
            m = roh.match(s, i)
            ende = s.find("\x22" + m.group(1), m.end())
            if ende < 0:
                return None
            leer(m.end(), ende, True)
            i = ende + 1 + len(m.group(1))
        elif ch == "\x22":
            j = i + 1
            while j < n and s[j] != "\x22":
                j += 2 if s[j] == "\\" else 1
            if j >= n:
                return None
            leer(i + 1, j, True)
            i = j + 1
        elif ch == "\x27":
            if i + 1 < n and s[i + 1] == "\\":
                j = s.find("\x27", i + 3)
            elif i + 2 < n and s[i + 2] == "\x27":
                j = i + 2
            else:
                j = -1
            if j < 0:
                i += 1  # a lifetime or a label
            else:
                leer(i + 1, j, True)
                i = j + 1
        else:
            i += 1
    code = "".join(c)
    tiefe, vor, paar, offen = 0, [0] * (n + 1), {}, []
    for k, ch in enumerate(code):
        vor[k] = tiefe
        if ch in "{[(":
            offen.append(k)
            tiefe += 1
        elif ch in "}])":
            if not offen:
                return None
            paar[offen.pop()] = k
            tiefe -= 1
    if offen:
        return None
    zeilen = [0] + [k + 1 for k, ch in enumerate(s) if ch == "\n"]
    zerlegt[key] = (s, code, vor, paar, zeilen)
    rein[key] = "".join(r)
    return zerlegt[key]
def kopf(z, k):
    # The attributes and the visibility of the item at offset k: from after the last semicolon of the same depth, the
    # closing brace of the item before it or the opening bracket around it.
    s, code, vor, paar, zeilen = z
    d, j = vor[k], k - 1
    while j >= 0:
        ch = code[j]
        if (ch == ";" and vor[j] == d) or (ch == "}" and vor[j] == d + 1) or (ch in "{[(" and vor[j] == d - 1):
            break
        j -= 1
    return code[j + 1:k]
def zeile(z, k):
    return z[1].count("\n", 0, k) + 1
MODUL = re.compile(r"\bmod\s+(?:r#)?([A-Za-z_][A-Za-z0-9_]*)\s*([{;])")
def testbereiche(z):
    # The lines (first, last) of each module behind #[cfg(test)] with its body in the file.
    s, code, vor, paar, zeilen = z
    aus = []
    for m in MODUL.finditer(code):
        if m.group(2) == "{" and CFG_TEST.search(kopf(z, m.start())) and (m.end() - 1) in paar:
            aus.append((zeile(z, m.start()), zeile(z, paar[m.end() - 1])))
    return aus
# Lines behind exactly #[cfg(windows)] are not compiled under Linux, like the Windows files of exclude_globs: the lines of a
# fn, impl or mod with its body, or of a block, whose head is outer attributes with one #[cfg(windows)] and no other cfg or
# cfg_attr, then nothing (a block) or the head of the fn, impl or mod. Everything else counts (fail closed): cfg(any(..)),
# cfg(all(..)), cfg(not(unix)), cfg_attr, cfg!(windows) in an expression, other items, a head inside a macro call or
# macro_rules!, a file that cannot be read as Rust source; comments and literals are blanked before (zerlegen). A first or last
# line that holds other code too counts. These areas are no test areas: the bar against weakened tests (riegel_bereich) does
# not use them, so check lines added there never balance check lines removed from the tests.
CFG_WIN = re.compile(r"#\s*\[\s*cfg\s*\(\s*windows\s*\)\s*\]")
CFG_JEDE = re.compile(r"\bcfg(?:_attr)?\b")
WIN_KOPF = re.compile(r"(?:pub(?:\s*\([^()]*\))?\s+)?(?:(?:const|async|unsafe|default|extern(?:\s+\x22[^\x22]*\x22)?)\s+)*(?:fn|impl|mod)\b")
def win_kopf(h):
    # Whether the head h (kopf) is the attributes with exactly one #[cfg(windows)], then nothing or a fn, impl or mod.
    rest, win = h, 0
    while True:
        rest = rest.lstrip()
        if not rest.startswith("#"):
            break
        a = rest.find("[")
        if a < 0 or rest[1:a].strip() not in ("", "!"):
            return False
        tiefe, e = 0, a
        while e < len(rest):
            if rest[e] == "[":
                tiefe += 1
            elif rest[e] == "]":
                tiefe -= 1
                if tiefe == 0:
                    break
            e += 1
        if e >= len(rest):
            return False
        attr = rest[:e + 1]
        if CFG_WIN.fullmatch(attr):
            win += 1
        elif CFG_JEDE.search(attr):
            return False
        rest = rest[e + 1:]
    return win == 1 and (rest == "" or WIN_KOPF.match(rest) is not None)
def in_makro(z, k):
    # Whether offset k lies in the brackets of a macro call or of macro_rules! (a `!` before the opening bracket, perhaps
    # with a name between); a negation `if !x {` counts too (fail closed).
    s, code, vor, paar, zeilen = z
    for a, e in paar.items():
        if a < k < e and re.search(r"!\s*(?:[A-Za-z_][A-Za-z0-9_]*\s*)?$", code[max(0, a - 200):a]):
            return True
    return False
win_cache = {}
def win_bereiche(pfad):
    # The lines (first, last) behind exactly #[cfg(windows)] in the file pfad; [] when it cannot be read.
    if pfad in win_cache:
        return win_cache[pfad]
    aus = []
    z = zerlegen(pfad)
    if z is not None:
        s, code, vor, paar, zeilen = z
        for m in CFG_WIN.finditer(code):
            j, k = m.end(), -1
            while j < len(code):
                ch = code[j]
                if ch == "{":
                    k = j
                    break
                if ch in ";)]}":
                    break
                j = paar[j] + 1 if ch in "([" else j + 1
            if k < 0 or k not in paar or in_makro(z, k):
                continue
            h = kopf(z, k)
            if not win_kopf(h):
                continue
            anfang, ende = k - len(h.lstrip()), paar[k]
            za, ze = zeile(z, anfang), zeile(z, ende)
            if code[zeilen[za - 1]:anfang].strip():
                za += 1
            if code[ende + 1:(zeilen[ze] - 1 if ze < len(zeilen) else len(code))].strip() not in ("", ",", ";"):
                ze -= 1
            if za <= ze:
                aus.append((za, ze))
    win_cache[pfad] = aus
    return aus
nur_test_cache = {}
def nur_test(pfad, tiefe=0):
    # None when every declaration that reaches the file is behind #[cfg(test)] (directly, in a module behind it, or in a
    # file that is itself test only); otherwise (doubt, reason): doubt is True when it could not be decided.
    if pfad in nur_test_cache:
        return nur_test_cache[pfad]
    if pfad in wurzeln:
        grund = (False, "a root of the crate")
    elif tiefe > 20:
        grund = (True, "the chain of modules is too deep")
    else:
        name = os.path.splitext(os.path.basename(pfad))[0]
        if name == "mod":
            name = os.path.basename(os.path.dirname(pfad))
        grund, gefunden = None, False
        for o, unter, dateien in os.walk(ordner):
            unter[:] = sorted(u for u in unter if u != "target")
            for datei in sorted(dateien):
                if grund or not datei.endswith(".rs"):
                    continue
                d = os.path.normpath(os.path.join(o, datei))
                z = zerlegen(d)
                if z is None:
                    if ("mod " + name) in open(d, encoding="utf-8", errors="replace").read():
                        grund = (True, d + " cannot be read as Rust source")
                    continue
                s, code, vor, paar, zeilen = z
                for m in MODUL.finditer(code):
                    if m.group(1) != name or m.group(2) != ";":
                        continue
                    h = kopf(z, m.start())
                    pa = re.search(r"#\s*\[\s*path\s*=\s*\x22", h)
                    if any(code[a] == "{" and a < m.start() < e for a, e in paar.items()):
                        grund = (True, "the module " + name + " is declared inside an inline module (" + d + ":" + str(zeile(z, m.start())) + ")")
                        break
                    basis = os.path.dirname(d)
                    if pa:
                        b = s.find("\x22", pa.end())
                        ziele = [os.path.normpath(os.path.join(basis, s[pa.end():b]))]
                    else:
                        if not (d in wurzeln or os.path.basename(d) == "mod.rs"):
                            basis = os.path.join(basis, os.path.splitext(os.path.basename(d))[0])
                        ziele = [os.path.normpath(os.path.join(basis, name + ".rs")), os.path.normpath(os.path.join(basis, name, "mod.rs"))]
                    if pfad not in ziele:
                        continue
                    gefunden = True
                    if CFG_TEST.search(h):
                        continue
                    nr = zeile(z, m.start())
                    if any(a <= nr <= e for a, e in testbereiche(z)):
                        continue
                    oben = nur_test(d, tiefe + 1)
                    if oben is not None:
                        grund = (oben[0], "declared without #[cfg(test)] at " + d + ":" + str(nr) + (" (" + oben[1] + ")" if oben[0] else ""))
                        break
        if grund is None and not gefunden:
            grund = (True, "no declaration of the module found")
    nur_test_cache[pfad] = grund
    return grund
TESTORDNER = ("tests", "benches", "examples")
def im_testordner(pfad):
    rel = os.path.relpath(pfad, ordner).split(os.sep)
    return len(rel) > 1 and rel[0] in TESTORDNER
# The bar against weakened tests: the areas that do not count as code here (tests/, benches/ and examples/ of the crate, the
# modules `#[cfg(test)] mod x { ... }` and the files reached only through `#[cfg(test)] mod x;`, see info below) are
# compared for the check lines the diff removes and adds there. A check line has assert!, assert_eq!, assert_ne!,
# debug_assert!, debug_assert_eq!, debug_assert_ne!, assert_matches!, panic! or unreachable! (a line with assert!(matches!
# counts once, as every line counts once); .expect( and .unwrap( do not count. Comments and the content of literals do not
# count: the added lines are read in the file of the diff, the removed ones in the file at the merge base (the same
# breakdown, with the content of literals blanked). A removed line whose area or kind cannot be told counts as a check
# line in doubt (fail closed); an added line in doubt counts as none.
PRUEF = re.compile(r"(?<![A-Za-z0-9_])(?:assert|assert_eq|assert_ne|panic|unreachable|debug_assert|debug_assert_eq|debug_assert_ne|assert_matches)!")
alt_zeilen = {}
def alt_laden(pfad):
    # The file at the merge base as (its lines, its lines with the content of literals blanked); None when that fails.
    if pfad not in alt_zeilen:
        alt_zeilen[pfad] = None
        if gabel:
            try:
                g = subprocess.run(["git", "show", gabel + ":./" + pfad], capture_output=True)
                if g.returncode == 0:
                    text = g.stdout.decode("utf-8").replace("\r\n", "\n").replace("\r", "\n")
                    if zerlegen(pfad, text) is not None:
                        alt_zeilen[pfad] = (zerlegt["alt:" + pfad][0].split("\n"), rein["alt:" + pfad].split("\n"))
            except (OSError, UnicodeDecodeError):
                pass
    return alt_zeilen[pfad]
def zweifel_melden(zweifel_r, pfad, grund):
    if len(zweifel_r) < 2 and not any(x.startswith(pfad + ": ") for x in zweifel_r):
        zweifel_r.append(pfad + ": " + grund)
def pruefzeile(pfad, nr, roh, alt, zweifel_r):
    # Whether the line nr of pfad (the file of the diff, or at the merge base when alt) is a check line.
    if alt:
        z = alt_laden(pfad)
        grund = "the file at the merge base cannot be read as Rust source" if gabel else "no merge base"
    else:
        z = zerlegen(pfad)
        z = (z[0].split("\n"), rein[pfad].split("\n")) if z else None
        grund = "the file cannot be read as Rust source"
    if z is not None and 0 < nr <= len(z[0]) and z[0][nr - 1] == roh:
        return bool(PRUEF.search(z[1][nr - 1]))
    if not alt:
        return False
    if z is not None:
        grund = "the diff line does not fit the file at the merge base"
    if PRUEF.search(roh):
        zweifel_melden(zweifel_r, pfad, grund)
        return True
    return False
def im_crate(pfad):
    return (pfad + "/").startswith(ordner.rstrip("/") + "/")
def diff_zeilen():
    # Each line below a hunk as (sign, path at the merge base, line there, path in the diff, line there, the text without the
    # sign); the sign is "-", "+" or " ".
    kopfteil, alt, neu, anr, nnr = False, None, None, -1, -1
    for z in open(patch, encoding="utf-8", errors="replace"):
        z = z.rstrip("\n")
        if z.startswith("diff --git "):
            kopfteil, alt, neu = True, None, None
        elif kopfteil and z.startswith("--- "):
            alt = z[6:] if z.startswith("--- a/") else None
        elif kopfteil and z.startswith("+++ "):
            neu = z[6:] if z.startswith("+++ b/") else None
        elif z.startswith("@@"):
            kopfteil = False
            m = re.match(r"@@ -(\d+)(?:,\d+)? \+(\d+)(,0 )?", z)
            # A hunk without new lines (+t,0) names the line before the gap; nnr is then the line after it.
            anr, nnr = (int(m.group(1)), int(m.group(2)) + (1 if m.group(3) else 0)) if m else (-1, -1)
        elif kopfteil:
            pass
        elif z.startswith("-") or z.startswith("+") or z.startswith(" "):
            yield (z[0], os.path.normpath(alt) if alt else None, anr, os.path.normpath(neu) if neu else None, nnr, z[1:])
            if z[0] in "- ":
                anr += 1
            if z[0] in "+ ":
                nnr += 1
cfg_entfernt_cache = []
def cfg_entfernt():
    # The first place `path:line` where the diff removes a #[cfg(test)] attribute from a Rust file of the crate (a comment
    # counts too: fail closed), else "". Then the declarations in the file tree do not tell whether a file was reached only
    # through #[cfg(test)] at the merge base.
    if not cfg_entfernt_cache:
        erste = ""
        for art, p, anr, q, nnr, text in diff_zeilen():
            if art == "-" and p and p.endswith(".rs") and im_crate(p) and CFG_TEST.search(text):
                erste = p + ":" + str(anr)
                break
        cfg_entfernt_cache.append(erste)
    return cfg_entfernt_cache[0]
def riegel_bereich(pfad, nr, alt):
    # Whether the line nr of pfad (at the merge base when alt) lies in an area that does not count as code here, as
    # (certain, reason): a reason is set when the area cannot be told (the line then counts as removed, never as added).
    # The same analysis as mutants_code_zeilen: tests/, benches/ and examples/, lines under #[cfg(test)], files reached only
    # through #[cfg(test)]. Not the lines behind #[cfg(windows)] or with a changed visibility only: they are no code there, but
    # no test area either, so their check lines never count here (fail closed).
    if im_testordner(pfad):
        return True, ""
    if not im_crate(pfad):
        return False, ""
    if not alt:
        bereiche, ganz, grund, zweifel_datei = info(pfad)
        return grund is None and (ganz or any(a <= nr <= e for a, e in bereiche)), ""
    if alt_laden(pfad) is None:
        return True, "the file at the merge base cannot be read as Rust source" if gabel else "no merge base"
    if any(a <= nr <= e for a, e in testbereiche(zerlegt["alt:" + pfad])):
        return True, ""
    if pfad in wurzeln:
        return False, ""
    r = nur_test(pfad)
    if r is None:
        return True, ""
    if r[0]:
        return True, r[1]
    gestrichen = cfg_entfernt()
    if gestrichen:
        return True, "the diff removes a #[cfg(test)] attribute (" + gestrichen + "), so the file may have been test only at the merge base"
    return False, ""
def riegel_zaehlen():
    # (removed check lines, added check lines, doubts) of the diff in the areas of riegel_bereich.
    entfernt, hinzu, zweifel_r = 0, 0, []
    gesehen = set()  # a section added under another name of the same file (src/../tests/x.rs) counts once
    for art, p, anr, q, nnr, text in diff_zeilen():
        if art == "-" and p and p.endswith(".rs") and ("-", p, anr) not in gesehen and PRUEF.search(text):
            gesehen.add(("-", p, anr))
            ja, grund = riegel_bereich(p, anr, True)
            if not ja:
                continue
            if grund:
                zweifel_melden(zweifel_r, p, grund)
                entfernt += 1
            elif pruefzeile(p, anr, text, True, zweifel_r):
                entfernt += 1
        elif art == "+" and q and q.endswith(".rs") and ("+", q, nnr) not in gesehen and PRUEF.search(text):
            gesehen.add(("+", q, nnr))
            if riegel_bereich(q, nnr, False)[0] and pruefzeile(q, nnr, text, False, zweifel_r):
                hinzu += 1
    return entfernt, hinzu, zweifel_r
testordner_zweifel = []
def testordner_pruefen():
    # cargo-mutants walks from the roots in mut_wurzeln along their mod declarations (src/visit.rs, walk_package and
    # find_mod_source); a file below tests/, benches/ or examples/ of the crate is reached only when a root lies at the
    # top of the crate folder or in such a folder, or through #[path]. Then every file in these folders counts as code
    # (fail closed); the reason goes into testordner_zweifel. Also a file that cannot be read and names a path.
    if testordner_zweifel:
        return testordner_zweifel[0]
    grund = ""
    for w in sorted(mut_wurzeln):
        if os.path.dirname(w) == ordner.rstrip("/") or im_testordner(w):
            grund = "the target root " + w + " can reach tests/, benches/ or examples/"
    for o, unter, dateien in os.walk(ordner):
        unter[:] = sorted(u for u in unter if u != "target")
        for datei in sorted(dateien):
            d = os.path.normpath(os.path.join(o, datei))
            if grund or not datei.endswith(".rs") or im_testordner(d):
                continue
            z = zerlegen(d)
            if z is None:
                if re.search(r"\bpath\s*=", open(d, encoding="utf-8", errors="replace").read()):
                    grund = d + " cannot be read as Rust source and names a path"
                continue
            s, code = z[0], z[1]
            for m in re.finditer(r"\bpath\s*=\s*\x22", code):
                b = s.find("\x22", m.end())
                basis = os.path.dirname(d)
                for ziel in (os.path.join(basis, s[m.end():b]), os.path.join(basis, os.path.splitext(datei)[0], s[m.end():b])):
                    if im_testordner(os.path.normpath(ziel)):
                        grund = d + ":" + str(zeile(z, m.start())) + " includes " + os.path.normpath(ziel) + " by #[path]"
    testordner_zweifel.append(grund)
    return grund
datei_info = {}
def info(pfad):
    # (lines under #[cfg(test)] as ranges, whole file test only, doubt about every line, doubt about the whole file) of one
    # file of the diff.
    if pfad not in datei_info:
        z = zerlegen(pfad)
        if z is None:
            datei_info[pfad] = ([], False, "cannot be read as Rust source", None)
        else:
            r = nur_test(pfad)
            if im_testordner(pfad) and pfad not in mut_wurzeln:
                # Not mutated by cargo-mutants, unless a root or a #[path] can reach the folder.
                g = testordner_pruefen()
                r = None if not g else (True, g)
            datei_info[pfad] = (testbereiche(z), r is None, None, r[1] if r and r[0] else None)
    return datei_info[pfad]
leer = re.compile(r"^\s*$|^\s*(//|/\*|\*|#!?\[)|^\s*(pub(\([^)]*\))?\s+)?(use|mod)\s|^[\s{}()\[\];,]*$")
# A line that only changes its visibility carries no mutant: within one hunk, a group of changed lines (between context
# lines) with exactly one removed and one added line that are equal once `pub`, `pub(crate)`, `pub(super)`, `pub(self)` or
# `pub(in path)` is taken from the start of both. `pub(in path)` belongs here: it limits the same item like `pub(crate)`,
# and cargo-mutants makes no mutant of any visibility. Any other difference counts, so does a group of more lines.
SICHT = re.compile(r"^(\s*)pub(?:\s*\(\s*(?:crate|super|self|in\s+[A-Za-z_][A-Za-z0-9_]*(?:\s*::\s*[A-Za-z_][A-Za-z0-9_]*)*)\s*\))?\s+")
def sichtbar():
    aus, gruppe, kopfteil, neu, nnr = set(), [], False, None, -1
    def schliessen():
        minus = [g for g in gruppe if g[0] == "-"]
        plus = [g for g in gruppe if g[0] == "+"]
        if len(minus) == 1 and len(plus) == 1 and plus[0][1] and minus[0][3] != plus[0][3] \
                and SICHT.sub(r"\1", minus[0][3], count=1) == SICHT.sub(r"\1", plus[0][3], count=1):
            aus.add((plus[0][1], plus[0][2]))
        del gruppe[:]
    for z in open(patch, encoding="utf-8", errors="replace"):
        z = z.rstrip("\n")
        if z.startswith("diff --git "):
            schliessen()
            kopfteil, neu = True, None
        elif kopfteil and z.startswith("+++ "):
            neu = os.path.normpath(z[6:]) if z.startswith("+++ b/") else None
        elif z.startswith("@@"):
            schliessen()
            kopfteil = False
            m = re.match(r"@@ -\d+(?:,\d+)? \+(\d+)", z)
            nnr = int(m.group(1)) if m else -1
        elif kopfteil:
            pass
        elif z.startswith("-"):
            gruppe.append(("-", None, -1, z[1:]))
        elif z.startswith("+"):
            gruppe.append(("+", neu, nnr if nnr > 0 else -1, z[1:]))
            if nnr > 0:
                nnr += 1
        elif z.startswith(" "):
            schliessen()
            if nnr > 0:
                nnr += 1
    schliessen()
    return aus
def zaehlen(datei, hier, roh):
    # Counts the line hier of datei (its text roh in the diff) as changed code, unless it lies in an area that is no code here.
    global n
    pfad = os.path.normpath(datei)
    if (pfad, hier) in gezaehlt:
        return  # a section added under another name of the same file (src/../tests/x.rs): the line counts once
    gezaehlt.add((pfad, hier))
    bereiche, ganz, grund, zweifel_datei = info(pfad)
    if grund is None:
        if hier < 1:
            grund = "the diff has no line number here"
        else:
            zz = zerlegen(pfad)
            text = zz[0].split("\n")
            if hier > len(text) or text[hier - 1] != roh:
                grund = "the diff does not fit the file (line " + str(hier) + ")"
    if grund is None and (ganz or any(a <= hier <= e for a, e in bereiche)):
        return
    if grund is None and any(a <= hier <= e for a, e in win_bereiche(pfad)):
        return
    if grund is None and (pfad, hier) in nur_sichtbar:
        return
    if grund is None:
        grund = zweifel_datei
    n += 1
    if len(stellen) < 3:
        stellen.append(datei + ":" + str(hier))
    if grund is not None and len(zweifel) < 3 and not any(x.startswith(datei + ": ") for x in zweifel):
        zweifel.append(datei + ": " + grund)
# A removed attribute #[cfg(...)] or #[cfg_attr(...)] changes what is compiled without an added line of code: a removed
# #[cfg(windows)] or #[cfg(test)] makes its item built, and mutated, under Linux. So the item it carried counts as changed
# code: its lines in the file of the diff, from the line after the removed attribute to the end of the item (the closing
# brace of its first brace at the same depth, or its first semicolon there, or the closing bracket around it), with the
# same filters as an added line; for an inner attribute #![cfg(...)] the whole file. A line of a comment or literal is no attribute (read at the merge base, comments and the
# brackets of literals blanked). In doubt every code line of the file counts (fail closed): no merge base, a file that
# cannot be read as Rust source there or in the diff, a removed line that does not fit the file at the merge base.
CFG_ATTR = re.compile(r"^\s*#\s*(!?)\s*\[\s*cfg(_attr)?\s*\(")
def cfg_item_zeilen():
    aus = []
    for art, p, anr, q, nnr, text in diff_zeilen():
        if art != "-" or not p or not q or not q.endswith(".rs") or not im_crate(q):
            continue
        if any(fnmatch.fnmatch(q, g) for g in globs):
            continue
        a = alt_laden(p)
        if a is not None and 0 < anr <= len(a[0]) and a[0][anr - 1] == text:
            code_alt = zerlegt["alt:" + p][1].split("\n")
            m = CFG_ATTR.match(code_alt[anr - 1])
            if not m:
                continue
            # An inner attribute #![cfg(...)] carries the whole file (or module): the whole file counts.
            zweifel_item = bool(m.group(1))
        elif CFG_ATTR.match(text):
            zweifel_item = True
        else:
            continue
        zz = zerlegen(q)
        if zz is None or zweifel_item or nnr < 1 or nnr > len(zz[4]):
            if zz is None:
                try:
                    zeilen_q = open(q, encoding="utf-8", errors="replace").read().split("\n")
                except OSError:
                    continue
            else:
                zeilen_q = zz[0].split("\n")
            aus += [(q, i + 1, roh) for i, roh in enumerate(zeilen_q) if not leer.match(roh)]
            continue
        s, code, vor, paar, zeilen = zz
        k = zeilen[nnr - 1]
        while k < len(code) and code[k].isspace():
            k += 1
        d, ende = vor[k] if k < len(code) else 0, len(code) - 1
        j = k
        while j < len(code):
            ch = code[j]
            if ch == "#" and code[j + 1:j + 2] == "[" and (j + 1) in paar:
                j = paar[j + 1] + 1
                continue
            if vor[j] == d and ch == "{" and j in paar:
                ende = paar[j]
                break
            if vor[j] == d and ch in ";,":
                ende = j
                break
            if vor[j] == d and ch in "}])":
                ende = j
                break
            j += 1
        erste, letzte = zeile(zz, k), zeile(zz, ende)
        zeilen_q = s.split("\n")
        code_q = code.split("\n")
        treffer = [(q, i, zeilen_q[i - 1]) for i in range(erste, letzte + 1) if not leer.match(code_q[i - 1])]
        # An item without such a line (a declaration `mod x;`) still counts with its first line.
        aus += treffer or [(q, erste, zeilen_q[erste - 1])]
    return aus
if modus == "riegel":
    entfernt, hinzu, zweifel_r = riegel_zaehlen()
    if entfernt > hinzu:
        print(str(entfernt) + "\t" + str(hinzu) + "\t" + "; ".join(zweifel_r))
    sys.exit(0)
n, datei, kopfteil, nr, stellen, zweifel = 0, None, False, 0, [], []
gezaehlt = set()
nur_sichtbar = sichtbar()
for z in open(patch, encoding="utf-8", errors="replace"):
    if z.startswith("diff --git "):
        kopfteil, datei = True, None
        continue
    if kopfteil and z.startswith("+++ "):
        pfad = z[4:].rstrip("\n")
        datei = pfad[2:] if pfad.startswith("b/") else None
        continue
    if z.startswith("@@"):
        kopfteil = False
        m = re.match(r"@@ -\d+(?:,\d+)? \+(\d+)", z)
        nr = int(m.group(1)) if m else -1
        continue
    if kopfteil or datei is None or not datei.endswith(".rs"):
        continue
    if not (datei + "/").startswith(ordner.rstrip("/") + "/"):
        continue
    if any(fnmatch.fnmatch(datei, g) for g in globs):
        continue
    if not (z.startswith("+") or z.startswith(" ")):
        continue
    hier = nr if nr > 0 else -1
    if nr > 0:
        nr += 1
    if not z.startswith("+") or leer.match(z[1:]):
        continue
    zaehlen(datei, hier, z[1:].rstrip("\n"))
for datei, hier, roh in cfg_item_zeilen():
    zaehlen(datei, hier, roh)
print(n)
if n:
    print(", ".join(stellen) + ("; counted as code in doubt: " + "; ".join(zweifel) if zweifel else ""))
' "$1" "$2" "${MUTANTS_GABEL:-}" "${3:-}"
}

# Keeps the first non-zero exit code in rc of gate_mutants.
mutants_keep() {
  [ "$rc" -ne 0 ] || rc="$1"
}

mutants_is_pflicht() {
  case " $MUTANTS_PFLICHT " in *" $1 "*) return 0 ;; esac
  return 1
}

mutants_is_naht() {
  case " $NAHT_CRATES " in *" $1 "*) return 0 ;; esac
  return 1
}

# The number of jobs of cargo-mutants for a crate without an entry in MUTANTS_JOBS_JE_CRATE, set here only. mutants_one passes
# the number of mutants_jobs_waehlen as --jobs, so a CARGO_MUTANTS_JOBS of the caller does not count (cargo-mutants reads it
# when --jobs is missing). alt: "The number of jobs of cargo-mutants in each run of the gate, set here only".
MUTANTS_JOBS=1

# The crates that may run with more than one job, as <crate>:<jobs>:<need in MiB>. Measured on the build machine (16 cores,
# 31 GiB) in the mutation environment on 11. and 14.12.2026 (mutants/README.md, section Jobs): with four jobs the md5 of the sorted
# lists caught, missed and unviable equal those of one job. The need is the highest sum of the RSS of all processes of the run
# with four jobs (shared pages count twice), rounded to a tenth of a GiB (decision of 14.12.2026); dienst measured 5.14 GiB with
# full debug info and at most 4.69 GiB with debug info 0, as the gate runs it. alt: "..., an upper bound (shared pages count
# twice)". Every other crate runs with MUTANTS_JOBS. An entry that is not <crate>:<2 to 9>:<need> gives one job.
MUTANTS_JOBS_JE_CRATE="frist:4:1229 anmelden:4:2765 dienst:4:5223"
# More than one job only when, right before the run, MemAvailable minus the need of the crate stays above MUTANTS_JOBS_FREI_KIB
# (8 GiB) and `some avg10` of the IO pressure is at most MUTANTS_JOBS_IO_MAX. Otherwise one job: either value not readable (a Mac
# has no /proc), a target folder set, or a crate without an entry. mutants_jobs_waehlen writes the choice and its reason in the log.
MUTANTS_JOBS_FREI_KIB=8388608
MUTANTS_JOBS_IO_MAX=50
# The lowest time limit of a test of cargo-mutants (--minimum-test-timeout, seconds) in every run. cargo-mutants takes five times
# the time of the tests of its baseline, at least 20 s. Crates with tests of 1 to 3 s got 20 s, and a mutant caught in 0.12 s
# ended as TIMEOUT after 49.7 s while the IO pressure of the machine stood at 96 % (measured 11.12.2026, anmelden with four jobs).
# The limit changes no caught or missed mutant, only when a run counts as TIMEOUT (measured for anmelden with four jobs; derived
# for the other crates). alt: "(measured: equal lists with and without it)".
MUTANTS_MIN_TEST_TIMEOUT=60

# Before the first call of cargo-mutants of a gate (also the counting calls of mutants_muster_pruefen): removes
# CARGO_MUTANTS_JOBS from the environment. More than one job runs only without a shared target folder: with CARGO_TARGET_DIR
# or CARGO_BUILD_TARGET_DIR set, every job builds into that one folder (cargo-mutants 27.1.0 does not separate it), and a
# test can start the program of another job, so a mutant that does not build counts as caught (measured with four jobs).
# Red (1) then. With one job the variables stay allowed. The test seam WB_MUTANTS_JOBS (only with WB_TESTUMGEBUNG=1, a
# number from 1 to 9) sets the number of jobs of every crate, so the suite can check the refusal; mutants_jobs_waehlen then
# takes that number without its checks. Without the seam the jobs of MUTANTS_JOBS_JE_CRATE fall to one job when a target
# folder is set (mutants_jobs_waehlen), so this refusal acts on the seam alone.
# Red as well (1), with the path: a file `config.toml` or `config` in CARGO_HOME, or `.cargo/config.toml` or `.cargo/config` in a
# parent folder of the working folder or of TMPDIR (or /tmp), each resolved with `cd -P`. alt: until 13.12.2026 cargo read such
# files without a word, and only the variables of the caller were removed. Red as well: a CARGO_TARGET_DIR or CARGO_BUILD_TARGET_DIR
# that is no absolute path (mutants_cargo_ziel hands them to the build of einschluss-weiter and to cargo metadata).
mutants_umgebung() {
  unset CARGO_MUTANTS_JOBS
  if [ "${WB_TESTUMGEBUNG:-}" = "1" ] && [ -n "${WB_MUTANTS_JOBS:-}" ]; then
    case "$WB_MUTANTS_JOBS" in
      [1-9]) MUTANTS_JOBS="$WB_MUTANTS_JOBS" ;;
      *) echo "gates.sh: mutants: WB_MUTANTS_JOBS=$WB_MUTANTS_JOBS is no number from 1 to 9 (test seam)" >&2; return 1 ;;
    esac
    MUTANTS_JOBS_NAHT=1
    echo "gates.sh: mutants: $MUTANTS_JOBS jobs from WB_MUTANTS_JOBS (test seam, WB_TESTUMGEBUNG=1)"
  fi
  if [ "$MUTANTS_JOBS" -gt 1 ] && [ -n "${CARGO_TARGET_DIR:-}${CARGO_BUILD_TARGET_DIR:-}" ]; then
    echo "gates.sh: mutants: $MUTANTS_JOBS jobs with CARGO_TARGET_DIR or CARGO_BUILD_TARGET_DIR set: every job would build into that one folder and a test could start the program of another job (fail closed); unset both, or run one job" >&2
    return 1
  fi
  # The config files of cargo outside rust/.cargo (mutants_listen_lesen checks that one): cargo reads CARGO_HOME/config.toml and
  # CARGO_HOME/config, and `.cargo/config.toml` and `.cargo/config` of every parent folder of the working folder; cargo-mutants
  # builds in a copy below TMPDIR (or /tmp), so the parents of that folder count too. Each file found is red, with its path.
  local f cfg_rc=0
  # CARGO_TARGET_DIR and CARGO_BUILD_TARGET_DIR reach the build of einschluss-weiter and cargo metadata (mutants_cargo_ziel): only as
  # an absolute path, so both calls take the same folder whatever their working folder is. Else red.
  for f in CARGO_TARGET_DIR CARGO_BUILD_TARGET_DIR; do
    case "${!f:-}" in
      '' | /*) ;;
      *) echo "gates.sh: mutants: $f=${!f} is not an absolute path; the build of einschluss-weiter and cargo metadata take it, so it must name the same folder for both (red)" >&2; cfg_rc=1 ;;
    esac
  done
  if [ -n "${CARGO_HOME:-}" ]; then
    for f in "$CARGO_HOME/config.toml" "$CARGO_HOME/config"; do
      if [ -e "$f" ] || [ -L "$f" ]; then
        echo "gates.sh: mutants: $f exists; cargo reads it in every run of cargo-mutants and it could change what is built and tested (red)" >&2; cfg_rc=1
      fi
    done
  fi
  mutants_config_ordner .. || cfg_rc=1
  mutants_config_ordner "${TMPDIR:-/tmp}" || cfg_rc=1
  [ "$cfg_rc" -eq 0 ] || return 1
}

# Every call of cargo-mutants of the gate (the runs, --list, --list-files and the counting calls of mutants_muster_pruefen):
# `cargo mutants "$@"` under `env -i` with a fixed list. cargo-mutants 27.1.0 hands its whole environment to cargo and to the
# tests (src/process.rs, .envs() without env_clear), so RUSTFLAGS, CARGO_PROFILE_*, CARGO_TARGET_*_RUNNER, CARGO_ALIAS_*, a
# test seam or any other variable of the caller would change what is built and tested. The list: PATH (with the tool
# folder of tools_prepare first), HOME, TMPDIR when set, RUSTUP_HOME, CARGO_HOME and RUSTUP_AUTO_INSTALL=0 (tools_prepare: the
# toolchain of the tool folder, never a download), LANG and LC_ALL fixed to C.UTF-8; CARGO_BUILD_JOBS and WB_TEST_JOBS only
# when set (the reduced load of the gate runner on the build machine sets them: cargo reads CARGO_BUILD_JOBS, WB_TEST_JOBS
# is the number of test programs of ./gates.sh test; both change the speed, not the result); LAUF_TEST_WEITER only in the
# second run of lauf, from MUTANTS_WEITER (never from the environment of the caller): tests/einschluss.rs and tests/paket.rs
# of lauf read it. CARGO_PROFILE_DEV_DEBUG=0 only for a crate of MUTANTS_OHNE_DEBUG and only here (not for cargo test, clippy
# or the other gates). $1 is the crate of the call (empty for a call over several crates, such as --list-files), then the
# arguments for cargo-mutants.
MUTANTS_WEITER=""
# The crates whose calls of cargo-mutants build without debug info (CARGO_PROFILE_DEV_DEBUG=0): their builds write about a
# third to disk. A crate joins this list only with its own measurement: the md5 of its sorted lists caught, missed and
# unviable, equal with and without debug info, of a full run or of the shards its line names as compared with and without debug
# info (dienst: a full run takes hours).
# alt: "of a full run". The measurement stands in mutants/README.md (section Debug info 0, a line per crate), and
# mutants_listen_lesen is red for a crate of this list without that line. Every other crate runs with full debug info.
MUTANTS_OHNE_DEBUG="frist anmelden dienst"
mutants_cargo() {
  local crate="$1" mehr=()
  shift
  case " $MUTANTS_OHNE_DEBUG " in *" $crate "*) if [ -n "$crate" ]; then mehr+=("CARGO_PROFILE_DEV_DEBUG=0"); fi ;; esac
  if [ -n "$MUTANTS_WEITER" ]; then mehr+=("LAUF_TEST_WEITER=$MUTANTS_WEITER"); fi
  mutants_cargo_fest ${mehr[@]+"${mehr[@]}"} -- mutants "$@"
}

# Every other call of cargo in the mutation gates under the same fixed list: the build of einschluss-weiter and each
# `cargo metadata` (the plan, the lines of code, the seam, the target folder). Without it they would inherit RUSTFLAGS,
# CARGO_ENCODED_RUSTFLAGS, CARGO_BUILD_RUSTFLAGS and CARGO_PROFILE_* (tools_prepare removes neither), and the program that lauf
# runs would be built with other flags than the gate takes. The target folder is the one exception: CARGO_TARGET_DIR and
# CARGO_BUILD_TARGET_DIR go, when set, to the build and to cargo metadata alone (not to cargo-mutants), so the program lies where
# cargo metadata names it; they change the place, not the result. mutants_umgebung allows only an absolute path there.
# $@ are the arguments for cargo.
mutants_cargo_ziel() {
  local mehr=()
  if [ -n "${CARGO_TARGET_DIR:-}" ]; then mehr+=("CARGO_TARGET_DIR=$CARGO_TARGET_DIR"); fi
  if [ -n "${CARGO_BUILD_TARGET_DIR:-}" ]; then mehr+=("CARGO_BUILD_TARGET_DIR=$CARGO_BUILD_TARGET_DIR"); fi
  mutants_cargo_fest ${mehr[@]+"${mehr[@]}"} -- "$@"
}

# `cargo "$@"` under `env -i` with the fixed list of mutants_cargo. Before `--` come the further assignments NAME=VALUE of the
# caller (mutants_cargo and mutants_cargo_ziel add their own), after it the arguments for cargo.
mutants_cargo_fest() {
  local mehr=()
  while [ "$#" -gt 0 ] && [ "$1" != -- ]; do
    mehr+=("$1")
    shift
  done
  [ "$#" -gt 0 ] && shift
  if [ -n "${TMPDIR+x}" ]; then mehr+=("TMPDIR=$TMPDIR"); fi
  if [ -n "${CARGO_BUILD_JOBS+x}" ]; then mehr+=("CARGO_BUILD_JOBS=$CARGO_BUILD_JOBS"); fi
  if [ -n "${WB_TEST_JOBS+x}" ]; then mehr+=("WB_TEST_JOBS=$WB_TEST_JOBS"); fi
  env -i PATH="$PATH" HOME="${HOME:-}" RUSTUP_HOME="${RUSTUP_HOME:-}" CARGO_HOME="${CARGO_HOME:-}" RUSTUP_AUTO_INSTALL=0 \
    LANG=C.UTF-8 LC_ALL=C.UTF-8 ${mehr[@]+"${mehr[@]}"} cargo "$@"
}

# Set by mutants_umgebung when the test seam WB_MUTANTS_JOBS gives the number of jobs (then mutants_jobs_waehlen checks nothing).
MUTANTS_JOBS_NAHT=""
# The number of jobs of the next run, set by mutants_jobs_waehlen.
MUTANTS_JOBS_LAUF=1

# The files that mutants_jobs_waehlen and mutants_swap_lesen read: $1 is meminfo, io or cgroup. The test seams WB_MUTANTS_MEMINFO,
# WB_MUTANTS_IO_DRUCK and WB_MUTANTS_CGROUP (a folder that stands for the cgroup of the gate) replace them only while
# WB_TESTUMGEBUNG=1. They exist for the previous implementation alone, so its cases see the same values on a Mac
# (no /proc) and on Linux. The cgroup comes from the line `0::<path>` of /proc/self/cgroup (cgroup v2), else it is empty.
mutants_proc_ort() {
  local var std
  case "$1" in
    meminfo) var=WB_MUTANTS_MEMINFO; std=/proc/meminfo ;;
    io) var=WB_MUTANTS_IO_DRUCK; std=/proc/pressure/io ;;
    *) var=WB_MUTANTS_CGROUP; std="$(sed -n 's|^0::\(/.*\)$|/sys/fs/cgroup\1|p' /proc/self/cgroup 2> /dev/null)" ;;
  esac
  if [ "${WB_TESTUMGEBUNG:-}" = "1" ] && [ -n "${!var:-}" ]; then printf '%s\n' "${!var}"; else printf '%s\n' "$std"; fi
}

# Sets MUTANTS_JOBS_LAUF for the run of the crate $1 and writes one line with the choice and its reason. The jobs of
# MUTANTS_JOBS_JE_CRATE count only when no target folder is set, MemAvailable and the IO pressure are readable, MemAvailable
# minus the need stays above MUTANTS_JOBS_FREI_KIB and the IO pressure is at most MUTANTS_JOBS_IO_MAX; else one job (fail safe).
mutants_jobs_waehlen() {
  local crate="$1" eintrag soll=1 bedarf=0 ma io grund="" mem_text io_text gefunden=""
  MUTANTS_JOBS_LAUF="$MUTANTS_JOBS"
  if [ -n "$MUTANTS_JOBS_NAHT" ]; then
    echo "gates.sh: mutants: jobs $crate: $MUTANTS_JOBS (WB_MUTANTS_JOBS, test seam)"
    return 0
  fi
  for eintrag in $MUTANTS_JOBS_JE_CRATE; do
    case "$eintrag" in "$crate":*) soll="${eintrag#*:}"; bedarf="${soll#*:}"; soll="${soll%%:*}"; gefunden="$eintrag" ;; esac
  done
  # Every number here goes into the arithmetic of bash: no leading zero (bash reads it as octal, 08 stops the whole command) and
  # at most nine digits for the need, sixteen for MemAvailable and eighteen for a swap file (no overflow).
  if [ -n "$gefunden" ] && ! [[ "$gefunden" =~ ^[a-z_-]+:[2-9]:[1-9][0-9]{0,8}$ ]]; then
    echo "gates.sh: mutants: jobs $crate: $MUTANTS_JOBS (entry $gefunden of MUTANTS_JOBS_JE_CRATE malformed)"
    return 0
  fi
  if [ "$soll" -le 1 ]; then
    echo "gates.sh: mutants: jobs $crate: $MUTANTS_JOBS (no entry in MUTANTS_JOBS_JE_CRATE)"
    return 0
  fi
  ma="$(awk '/^MemAvailable:/ {print $2; exit}' "$(mutants_proc_ort meminfo)" 2> /dev/null)"
  io="$(awk '/^some / {for (i = 2; i <= NF; i++) if ($i ~ /^avg10=/) {sub(/^avg10=/, "", $i); print $i; exit}}' "$(mutants_proc_ort io)" 2> /dev/null)"
  [[ "$ma" =~ ^(0|[1-9][0-9]{0,15})$ ]] || ma=""
  [[ "$io" =~ ^[0-9]+([.][0-9]+)?$ ]] || io=""
  if [ -n "$ma" ]; then mem_text="MemAvailable $((ma / 1024)) MiB"; else mem_text="MemAvailable not readable"; fi
  if [ -n "$io" ]; then io_text="io some avg10 $io"; else io_text="io pressure not readable"; fi
  if [ -n "${CARGO_TARGET_DIR:-}${CARGO_BUILD_TARGET_DIR:-}" ]; then grund="CARGO_TARGET_DIR or CARGO_BUILD_TARGET_DIR set (the gate hands neither to cargo-mutants; a second guard, should that change)"; fi
  if [ -z "$grund" ] && [ -z "$ma" ]; then grund="MemAvailable not readable"; fi
  if [ -z "$grund" ] && [ -z "$io" ]; then grund="io pressure not readable"; fi
  if [ -z "$grund" ] && ! [ "$((ma - bedarf * 1024))" -gt "$MUTANTS_JOBS_FREI_KIB" ]; then grund="MemAvailable minus need not above $((MUTANTS_JOBS_FREI_KIB / 1048576)) GiB"; fi
  if [ -z "$grund" ] && ! awk -v w="$io" -v m="$MUTANTS_JOBS_IO_MAX" 'BEGIN {exit !(w + 0 <= m + 0)}'; then grund="io pressure above $MUTANTS_JOBS_IO_MAX"; fi
  if [ -z "$grund" ]; then
    MUTANTS_JOBS_LAUF="$soll"
    grund="checks passed"
  fi
  echo "gates.sh: mutants: jobs $crate: $MUTANTS_JOBS_LAUF ($grund; $mem_text, need $bedarf MiB, $io_text)"
}

# Prints the file $1 (memory.swap.current or memory.swap.peak, in bytes) of the cgroup of the gate in KiB; returns 1 when it
# cannot be read.
mutants_swap_lesen() {
  local ort wert
  ort="$(mutants_proc_ort cgroup)"
  [ -n "$ort" ] || return 1
  wert="$(cat "$ort/$1" 2> /dev/null)" || return 1
  [[ "$wert" =~ ^(0|[1-9][0-9]{0,17})$ ]] || return 1
  printf '%s\n' "$((wert / 1024))"
}

# One line after each run: the swap of the cgroup of the gate, memory.swap.current before and after the run and memory.swap.peak.
# It is a record without a threshold and changes no result. The cgroup can hold other processes than the gate, and its peak
# counts from its start: on the build machine it is the whole login session (measured: session-<n>.scope), and a user cannot
# reset memory.peak or memory.swap.peak (Permission denied), so the number is an upper bound for the run.
# $1 crate, $2 memory.swap.current before the run (empty: not readable).
mutants_swap_beleg() {
  local nach peak ort
  ort="$(mutants_proc_ort cgroup)"
  if [ -n "$2" ] && nach="$(mutants_swap_lesen memory.swap.current)"; then
    if peak="$(mutants_swap_lesen memory.swap.peak)"; then peak="$peak KiB"; else peak="not readable"; fi
    echo "gates.sh: mutants: swap $1: cgroup $ort: memory.swap.current $2 KiB before, $nach KiB after the run, memory.swap.peak $peak"
  else
    echo "gates.sh: mutants: swap $1: not readable (memory.swap.current of the cgroup ${ort:-unknown}); the result stays as it is"
  fi
}

# One run: $1 crate, $2 output folder, $3 mode (run|list), then the arguments for cargo-mutants. Returns its exit code.
mutants_one() {
  local crate="$1" out="$2" mode="$3"
  shift 3
  # cargo-mutants does not create the parent of its output folder, and target/ may not exist yet.
  mkdir -p "$out" || return
  if [ "$mode" = list ]; then
    mutants_cargo "$crate" -p "$crate" --no-shuffle "$@" --list > "$out/liste.txt" || return
    echo "gates.sh: list: $crate $out $(grep -c . "$out/liste.txt") mutants"
    return 0
  fi
  local swap_vor rc=0
  mutants_jobs_waehlen "$crate"
  swap_vor="$(mutants_swap_lesen memory.swap.current)" || swap_vor=""
  mutants_cargo "$crate" -p "$crate" --no-shuffle --jobs "$MUTANTS_JOBS_LAUF" --minimum-test-timeout "$MUTANTS_MIN_TEST_TIMEOUT" "$@" --output "$out" || rc=$?
  mutants_swap_beleg "$crate" "$swap_vor"
  return "$rc"
}

# Counts the TIMEOUTs of the run in $1 that count as caught: each one is in MUTANTS_TIMEOUT_BEGRUENDET, and the log of its
# mutant holds the line of a failed test. Prints the number; returns 1 when any TIMEOUT does not count.
mutants_timeouts_gefangen() {
  local out="$1" name eintrag log gelistet n=0
  while IFS= read -r name; do
    [ -n "$name" ] || continue
    gelistet=0
    for eintrag in "${MUTANTS_TIMEOUT_BEGRUENDET[@]}"; do
      [ "$eintrag" = "$name" ] && gelistet=1
    done
    [ "$gelistet" -eq 1 ] || return 1
    # The first line of the log of a mutant is `*** <name>`; the file name does not carry the whole name.
    log="$(grep -l -F -x -e "*** $name" -- "$out"/mutants.out/log/*.log 2>/dev/null | head -n 1)"
    [ -n "$log" ] || return 1
    grep -q -E '^test .* \.\.\. FAILED$' "$log" || return 1
    n=$((n + 1))
  done < "$out/mutants.out/timeout.txt"
  echo "$n"
}

# The seam rule (decision of the orchestrator, 29.11.2026), see the header of this section. argv and output in the first lines.
MUTANTS_NAHT_PY='import datetime, json, os, re, sys
# argv: crate, output folder of the first run, output folder of the run with the feature pruefbau, start of the first
# run and start of the second run (seconds since 1970, taken by the gate right before each run). stdin: cargo metadata.
# Prints NICHT<TAB>name<TAB>reason per missed mutant of the first run that does not count, then
# GEZAEHLT<TAB>counted<TAB>missed. Data that cannot be read or that do not fit: FEHLER<TAB>reason, exit 1.
crate, erst, naht = sys.argv[1], sys.argv[2], sys.argv[3]
beginn = (int(sys.argv[4]), int(sys.argv[5]))
def fehler(grund):
    print("FEHLER\t" + grund)
    sys.exit(1)
def zeit(text):
    try:
        t = datetime.datetime.strptime(text.split(".")[0].rstrip("Z"), "%Y-%m-%dT%H:%M:%S")
    except (AttributeError, ValueError):
        return -1
    return t.replace(tzinfo=datetime.timezone.utc).timestamp()
def lauf(ordner, ab):
    pfad = os.path.join(ordner, "mutants.out", "outcomes.json")
    try:
        o = json.load(open(pfad, encoding="utf-8"))
        liste = o["outcomes"]
    except (OSError, ValueError, KeyError, TypeError):
        fehler(pfad + " cannot be read")
    # A file of an earlier run (cargo-mutants did not start) must not count.
    if zeit(o.get("start_time")) < ab:
        fehler(pfad + " is older than this run")
    aus = []
    for x in liste:
        s = x.get("scenario") if isinstance(x, dict) else None
        if isinstance(s, dict) and isinstance(s.get("Mutant"), dict):
            aus.append((s["Mutant"], x.get("summary")))
    return aus
eins = lauf(erst, beginn[0])
zwei = lauf(naht, beginn[1])
verfehlt = [m for m, s in eins if s == "MissedMutant"]
# The outcomes must name the same missed mutants as missed.txt, which the gate counts.
try:
    txt = [z for z in open(os.path.join(erst, "mutants.out", "missed.txt"), encoding="utf-8").read().splitlines() if z]
except OSError:
    fehler("missed.txt of the first run cannot be read")
if sorted(txt) != sorted(str(m.get("name")) for m in verfehlt):
    fehler("outcomes.json and missed.txt of the first run name different missed mutants")
try:
    meta = json.load(sys.stdin)
    wurzel = os.path.realpath(meta["workspace_root"])
    paket = [p for p in meta["packages"] if p["name"] == crate][0]
    crate_ordner = os.path.relpath(os.path.dirname(os.path.realpath(paket["manifest_path"])), wurzel)
    wurzeln = set(os.path.relpath(os.path.realpath(t["src_path"]), wurzel) for t in paket.get("targets", []))
except (ValueError, KeyError, IndexError, TypeError):
    fehler("cargo metadata cannot be read")
MARKE = "pruefbau"
zerlegt = {}
def zerlegen(pfad):
    # The text of a file with every comment blanked and every bracket or semicolon inside a literal blanked; the
    # length stays, so offsets and lines fit. The words of a literal stay: cfg(feature = "pruefbau") is a literal.
    if pfad in zerlegt:
        return zerlegt[pfad]
    try:
        s = open(os.path.join(wurzel, pfad), encoding="utf-8").read()
    except (OSError, UnicodeDecodeError):
        zerlegt[pfad] = None
        return None
    c = list(s)
    n = len(s)
    def leer(a, b, nur_struktur):
        for k in range(a, min(b, n)):
            if c[k] != "\n" and (not nur_struktur or c[k] in "{}[]();"):
                c[k] = " "
    ident = re.compile(r"[A-Za-z0-9_]")
    roh = re.compile(r"r(#*)\x22")
    i = 0
    while i < n:
        ch = s[i]
        if s.startswith("//", i):
            j = s.find("\n", i)
            j = n if j < 0 else j
            leer(i, j, False)
            i = j
        elif s.startswith("/*", i):
            tiefe, j = 1, i + 2
            while j < n and tiefe:
                if s.startswith("/*", j):
                    tiefe, j = tiefe + 1, j + 2
                elif s.startswith("*/", j):
                    tiefe, j = tiefe - 1, j + 2
                else:
                    j += 1
            if tiefe:
                zerlegt[pfad] = None
                return None
            leer(i, j, False)
            i = j
        elif ch == "r" and roh.match(s, i) and (i == 0 or not ident.match(s[i - 1])
                or (s[i - 1] in "bc" and (i < 2 or not ident.match(s[i - 2])))):
            m = roh.match(s, i)
            ende = s.find("\x22" + m.group(1), m.end())
            if ende < 0:
                zerlegt[pfad] = None
                return None
            j = ende + 1 + len(m.group(1))
            leer(m.end(), ende, True)
            i = j
        elif ch == "\x22":
            j = i + 1
            while j < n and s[j] != "\x22":
                j += 2 if s[j] == "\\" else 1
            if j >= n:
                zerlegt[pfad] = None
                return None
            leer(i + 1, j, True)
            i = j + 1
        elif ch == "\x27":
            if i + 1 < n and s[i + 1] == "\\":
                j = s.find("\x27", i + 3)
            elif i + 2 < n and s[i + 2] == "\x27":
                j = i + 2
            else:
                j = -1
            if j < 0:
                i += 1  # a lifetime or a label
            else:
                leer(i + 1, j, True)
                i = j + 1
        else:
            i += 1
    code = "".join(c)
    tiefe, vor, paar, offen = 0, [0] * (n + 1), {}, []
    for k, ch in enumerate(code):
        vor[k] = tiefe
        if ch in "{[(":
            offen.append(k)
            tiefe += 1
        elif ch in "}])":
            if not offen:
                zerlegt[pfad] = None
                return None
            paar[offen.pop()] = k
            tiefe -= 1
    vor[n] = tiefe
    if offen:
        zerlegt[pfad] = None
        return None
    zeilen = [0]
    for k, ch in enumerate(s):
        if ch == "\n":
            zeilen.append(k + 1)
    zerlegt[pfad] = (code, vor, paar, zeilen)
    return zerlegt[pfad]
def stelle(z, pos):
    code, vor, paar, zeilen = z
    try:
        z0, sp = int(pos["line"]), int(pos["column"])
    except (KeyError, TypeError, ValueError):
        return -1
    if z0 < 1 or z0 > len(zeilen) or sp < 1:
        return -1
    k = zeilen[z0 - 1] + sp - 1
    return k if k <= len(code) else -1
def grenze(z, k):
    # The start of the item or statement at offset k: after the last semicolon of the same depth, the closing
    # brace of the item before it or the opening bracket around it. A closing ] or ) does not end an item: the
    # attributes #[...] belong to the item after them.
    code, vor, paar, zeilen = z
    d = vor[k]
    j = k - 1
    while j >= 0:
        ch = code[j]
        if (ch == ";" and vor[j] == d) or (ch == "}" and vor[j] == d + 1) or (ch in "{[(" and vor[j] == d - 1):
            return j + 1
        j -= 1
    return 0
def umgebend(z, k, pfad, was):
    # The headers of every bracket open around offset k (impl, mod, a block behind cfg, ...) and the inner attributes
    # of the file.
    code, vor, paar, zeilen = z
    for o, e in paar.items():
        if o < k < e and MARKE in code[grenze(z, o):o]:
            return pfad + ": " + was + " stands in an item or block that names " + MARKE + " (line " + str(code.count("\n", 0, o) + 1) + ")"
    if re.search(r"#!\s*\[[^\]]*" + MARKE, code):
        return pfad + ": an inner attribute of the file names " + MARKE
    return None
def eingebunden(pfad, tiefe):
    # The chain of module declarations from the file up to a root of the crate; every declaration must be free of
    # the mark. A file that no declaration reaches counts as not free (fail closed).
    if pfad in wurzeln:
        return None
    if tiefe > 20:
        return pfad + ": the chain of modules is too deep"
    gefunden = False
    for ordner, unter, dateien in os.walk(os.path.join(wurzel, crate_ordner)):
        unter[:] = sorted(u for u in unter if u != "target")
        for datei in sorted(dateien):
            if not datei.endswith(".rs"):
                continue
            d = os.path.relpath(os.path.join(ordner, datei), wurzel)
            z = zerlegen(d)
            if z is None:
                continue
            name = os.path.splitext(os.path.basename(pfad))[0]
            if name == "mod":
                name = os.path.basename(os.path.dirname(pfad))
            for m in re.finditer(r"\bmod\s+(?:r#)?" + re.escape(name) + r"\s*;", z[0]):
                kopf = z[0][grenze(z, m.start()):m.start()]
                basis = os.path.dirname(d)
                p = re.search(r"#\s*\[\s*path\s*=\s*\x22([^\x22]*)\x22", kopf)
                if any(o < m.start() < e for o, e in z[2].items()):
                    ziele = []  # inside an inline module: not followed (fail closed)
                elif p:
                    ziele = [os.path.normpath(os.path.join(basis, p.group(1)))]
                else:
                    if not (d in wurzeln or os.path.basename(d) == "mod.rs"):
                        basis = os.path.join(basis, os.path.splitext(os.path.basename(d))[0])
                    ziele = [os.path.join(basis, name + ".rs"), os.path.join(basis, name, "mod.rs")]
                if pfad not in ziele:
                    continue
                gefunden = True
                if MARKE in kopf:
                    return d + ": the declaration of the module " + name + " names " + MARKE
                grund = umgebend(z, m.start(), d, "the declaration of the module " + name) or eingebunden(d, tiefe + 1)
                if grund:
                    return grund
    return None if gefunden else pfad + ": no declaration of the module found"
def frei(m):
    # None when the function of mutant m (without a function: the item around it, such as a const) is the same in
    # both builds; otherwise the reason.
    pfad, f = m.get("file"), m.get("function")
    if not isinstance(pfad, str):
        return "no file of the mutant known"
    if not (pfad + "/").startswith(crate_ordner + "/"):
        return pfad + " is not in the folder of the crate"
    z = zerlegen(pfad)
    if z is None:
        return pfad + " cannot be read as Rust source"
    if isinstance(f, dict) and isinstance(f.get("span"), dict):
        a, b = stelle(z, f["span"].get("start")), stelle(z, f["span"].get("end"))
        was = "the function " + str(f.get("function_name"))
    elif f is None and isinstance(m.get("span"), dict):
        # The item around the mutant: from its start to the next semicolon of the same depth.
        a = stelle(z, m["span"].get("start"))
        b = -1
        if a >= 0:
            b = next((j for j in range(a, len(z[0])) if z[0][j] == ";" and z[1][j] == z[1][a]), -1)
        was = "the item around the mutant"
    else:
        return "no function of the mutant known"
    if a < 0 or b < a:
        return "the span of " + was + " does not fit " + pfad
    if MARKE in z[0][grenze(z, a):b]:
        return pfad + ": " + was + " or its attributes name " + MARKE
    return umgebend(z, a, pfad, was) or eingebunden(pfad, 0)
namen = {}
for m, s in zwei:
    namen.setdefault(m.get("name"), []).append((m, s))
zahl = {}
for m, s in eins:
    zahl[m.get("name")] = zahl.get(m.get("name"), 0) + 1
n = 0
for m in verfehlt:
    name = str(m.get("name"))
    span = m.get("span") if isinstance(m.get("span"), dict) else {}
    start = span.get("start") if isinstance(span.get("start"), dict) else {}
    kopf = "%s:%s:%s: " % (m.get("file"), start.get("line"), start.get("column"))
    gleich = namen.get(name, [])
    if m.get("package") != crate:
        grund = "the mutant belongs to another package"
    elif not name.startswith(kopf):
        grund = "the name does not fit its file, line and column"
    elif zahl.get(name) != 1 or len(gleich) > 1:
        grund = "the name is not unique"
    elif not gleich:
        grund = "the run with the feature pruefbau has no mutant of this name"
    elif gleich[0][0] != m:
        grund = "the run with the feature pruefbau has a mutant of this name with another file, span, function or replacement"
    elif gleich[0][1] != "CaughtMutant":
        grund = "the run with the feature pruefbau did not catch it (" + str(gleich[0][1]) + ")"
    else:
        grund = frei(m)
    if grund:
        print("NICHT\t" + name + "\t" + grund)
    else:
        n += 1
print("GEZAEHLT\t%d\t%d" % (n, len(verfehlt)))'

# Counts the missed mutants of the first run of crate $1 (output folder $2) that count as caught by the run with the feature
# pruefbau (output folder $3); $4 and $5 are the starts of the two runs (seconds since 1970). Prints the lines of
# MUTANTS_NAHT_PY; returns 1 when the results cannot be compared (then nothing counts).
mutants_naht_gefangen() {
  mutants_cargo_ziel metadata --no-deps --format-version 1 2>/dev/null | python3 -I -c "$MUTANTS_NAHT_PY" "$@"
}

# The result of the run of a security crate: $1 crate, $2 output folder, $3 exit code of the run, $4 label, $5 `diff` when
# the run was limited to the diff. For the first run of a seam crate: $6 the output folder of the run with the feature
# pruefbau, $7 and $8 the starts of both runs (seconds since 1970); its missed mutants then go through the seam rule.
mutants_pflicht_result() {
  local crate="$1" out="$2" code="$3" label="$4" diff="${5:-}" naht="${6:-}" caught missed timeout gefangen note=""
  local vergleich art a b fehler n_naht=0 rest
  caught="$(grep -c . "$out/mutants.out/caught.txt" 2>/dev/null)" || caught=0
  missed="$(grep -c . "$out/mutants.out/missed.txt" 2>/dev/null)" || missed=0
  timeout="$(grep -c . "$out/mutants.out/timeout.txt" 2>/dev/null)" || timeout=0
  # The seam rule (see the header of this section): a missed mutant of the first run counts as caught when the run with
  # the feature caught the same mutant and its function is the same in both builds. A timeout never counts this way.
  if [ -n "$naht" ]; then
    if vergleich="$(mutants_naht_gefangen "$crate" "$out" "$naht" "$7" "$8")"; then
      while IFS=$'\t' read -r art a b; do
        case "$art" in
          NICHT) echo "gates.sh: mutants: security crate $crate: missed, does not count as caught: $a ($b)" >&2 ;;
          GEZAEHLT) n_naht="$a" ;;
        esac
      done < <(printf '%s\n' "$vergleich")
    else
      fehler="$(printf '%s\n' "$vergleich" | grep '^FEHLER' | head -n 1)"
      echo "gates.sh: mutants: security crate $crate: the first run cannot be compared with the run with the feature pruefbau (${fehler#FEHLER?}); no missed mutant counts as caught" >&2
    fi
    case "$n_naht" in '' | *[!0-9]*) n_naht=0 ;; esac
    echo "gates.sh: mutants: security crate $crate: $n_naht of $missed missed mutants count as caught (the run with the feature pruefbau caught the same mutant, and its function is the same in both builds)"
  fi
  rest=$((missed - n_naht))
  # Exit 2 is the exit of missed mutants. When the seam rule counts every one of them, the run goes on as one without
  # missed mutants: green, or with its timeouts (exit 3) to the rule below.
  if [ "$code" -eq 2 ] && [ "$missed" -gt 0 ] && [ "$rest" -eq 0 ]; then
    if [ "$timeout" -gt 0 ]; then code=3; else code=0; fi
    caught=$((caught + n_naht))
    note=" ($n_naht missed mutants count as caught by the run with the feature pruefbau)"
  fi
  # Exit 3 is the exit of timeouts without a missed mutant. When every timeout is listed and its log holds a failed test,
  # the run counts as green and those mutants as caught.
  if [ "$code" -eq 3 ] && [ "$rest" -eq 0 ] && [ "$timeout" -gt 0 ] && gefangen="$(mutants_timeouts_gefangen "$out")"; then
    code=0
    caught=$((caught + gefangen))
    note="$note ($gefangen timeouts count as caught: listed, a failed test in the log)"
  fi
  if [ "$code" -ne 0 ]; then
    echo "gates.sh: mutants: security crate $crate$label red: exit $code, $rest missed, $timeout timeouts ($out/mutants.out)" >&2
    return "$code"
  fi
  # A green run must have caught at least one mutant; otherwise it proved nothing. Limited to the diff, a crate can have
  # no mutant on the changed lines (it only reads or uses a changed file); that ends green with a note.
  if [ "$caught" -lt 1 ]; then
    if [ -n "$diff" ]; then
      # No mutant although the crate has changed lines of code: the diff did not reach cargo-mutants, or every mutant was
      # unviable. Either way the run proved nothing about the change (fail closed); a full run (without WB_MUTANTS_BASIS)
      # decides. A crate without changed code (it only uses a changed crate, or only comments changed) ends green.
      # Lines under #[cfg(test)] do not count (mutants_code_zeilen); the message names the first counted lines.
      # A crate whose tests (the areas that do not count as code) lost check lines is not run in the diff (the plan, see
      # mutants_riegel).
      local zeilen wo=""
      zeilen="$(mutants_code_zeilen "$crate" "$diff_datei")" || zeilen=-1
      case "$zeilen" in *$'\n'*) wo=" (${zeilen#*$'\n'})"; zeilen="${zeilen%%$'\n'*}" ;; esac
      if [ "$zeilen" != 0 ]; then
        echo "gates.sh: mutants: security crate $crate$label red: no mutant tested in the diff, but ${zeilen/#-1/an unknown number of} changed lines of code$wo; run it in full (without WB_MUTANTS_BASIS)" >&2
        return 1
      fi
      echo "gates.sh: mutants: security crate $crate$label: no mutant caught in the diff, none missed (no changed line of code)"
      return 0
    fi
    echo "gates.sh: mutants: security crate $crate$label: no mutant caught; the run proved nothing" >&2
    return 1
  fi
  echo "gates.sh: mutants: security crate $crate$label: $caught mutants caught, none missed$note"
}

# The result of the run of a report crate: missed mutants and timeouts go into the report; only a failed run is red.
mutants_bericht_result() {
  local crate="$1" out="$2" code="$3" bericht="$4" art datei zeile n=0
  case "$code" in
    0|2|3) ;;
    *) echo "gates.sh: mutants: the run of report crate $crate failed: exit $code ($out/mutants.out)" >&2; return "$code" ;;
  esac
  for art in missed timeout; do
    datei="$out/mutants.out/$art.txt"
    [ -f "$datei" ] || continue
    while IFS= read -r zeile; do
      [ -n "$zeile" ] || continue
      printf '%s\t%s\t%s\n' "$crate" "$art" "$zeile" >> "$bericht"
      echo "gates.sh: mutants: report $crate $art: $zeile"
      n=$((n + 1))
    done < "$datei"
  done
  echo "gates.sh: mutants: report crate $crate: $n missed or timed out (not blocking)"
}

# The bar against weakened tests for crate $1 and the diff $2: prints `<n> check lines removed, <m> added` (and the doubts)
# when the diff removes more check lines than it adds in the areas that do not count as code of the crate (tests/, benches/,
# examples/, lines under #[cfg(test)]; check lines: see mutants_code_zeilen), else nothing. Returns 1 when that cannot be told (fail closed: the caller runs the crate in full).
mutants_riegel() {
  local aus r a z
  aus="$(mutants_code_zeilen "$1" "$2" riegel)" || aus="?"
  [ -n "$aus" ] || return 0
  case "$aus" in
    *$'\t'*$'\t'*) IFS=$'\t' read -r r a z <<< "$aus"
      echo "tests weakened: $r check lines removed, $a added${z:+; counted in doubt: $z}" ;;
    *) echo "the check lines of the tests cannot be counted"; return 1 ;;
  esac
}

# Sets DARGS (an array of gate_mutants' scope, read by name) to the arguments that limit a run of crate $1 to the diff:
# empty without a base and for a crate in voll_wahl.
mutants_diff_args() {
  DARGS=()
  [ -n "$MUTANTS_GABEL" ] || return 0
  case " $voll_wahl " in *" $1 "*) return 0 ;; esac
  DARGS=(--in-diff "$diff_datei")
}

# The folder of the lists of exclusions. WB_MUTANTS_LISTEN replaces it only while WB_TESTUMGEBUNG=1 (test seam of
# tools/muster-gegenprobe.sh). When it does, mutants_listen_lesen says so in a line `lists from WB_MUTANTS_LISTEN=<folder>`.
mutants_listen_ort() {
  if [ "${WB_TESTUMGEBUNG:-}" = "1" ] && [ -n "${WB_MUTANTS_LISTEN:-}" ]; then
    printf '%s\n' "$WB_MUTANTS_LISTEN"
  else
    printf '%s\n' mutants
  fi
}

# The globs of the exclude_globs of .cargo/mutants.toml, one per line (the form that mutants_listen_lesen allows: one glob per
# line as `"<glob>",`); nothing without the file. Returns 1 when the file cannot be read.
mutants_toml_globs() {
  [ -e .cargo/mutants.toml ] || return 0
  sed -n 's/^[[:space:]]*"\([^"\\]*\)",[[:space:]]*$/\1/p' .cargo/mutants.toml
}

# Whether the pattern $1 of the kind `re` stands on a file that one glob of the file $2 (one glob per line) leaves out. The
# file part is the pattern from after a leading `^` up to the first `:`, with `\.` read as `.`. A file part that still holds a
# regex character (`[ ( * + ? | { \`) is no file name: the pattern does not count as excluded (no guess). Else it must fit a glob
# as cargo-mutants reads it (`*` also over `/`, no braces). Returns 0 when excluded.
mutants_muster_datei_ausgeschlossen() {
  local teil="${1#^}" glob
  teil="${teil%%:*}"
  teil="${teil//\\./.}"
  case "$teil" in
    *'['* | *'('* | *'*'* | *'+'* | *'?'* | *'|'* | *'{'* | *'\'*) return 1 ;;
  esac
  while IFS= read -r glob || [ -n "$glob" ]; do
    [ -n "$glob" ] || continue
    # shellcheck disable=SC2053
    [[ "$teil" == $glob ]] && return 0
  done < "$2"
  return 1
}

# Where the line of a marker `// mutants: <name>` stands in the file $2: prints `<ok> <all> <line> <total>`. <ok> counts the lines
# that hold nothing but the comment `// mutants: <name>` (blanks around it are allowed, a third slash is not), <all> the places of
# the words `mutants: <name>` anywhere in the file (a longer name does not count), <line> the number of the last line of the
# first kind, <total> the number of lines of the file. Returns 1 when the file cannot be read.
mutants_marke_suchen() {
  awk -v n="$1" '
    BEGIN { tok = "mutants: " n; ok = 0; alle = 0; z = 0 }
    {
      t = $0
      while ((p = index(t, tok)) > 0) {
        nach = substr(t, p + length(tok), 1)
        if (nach == "" || nach !~ /[a-z0-9_]/) alle++
        t = substr(t, p + length(tok))
      }
      if ($0 ~ ("^[ \t]*// mutants: " n "[ \t\r]*$")) { ok++; z = NR }
    }
    END { print ok, alle, z, NR }' "$2"
}

# Resolves the markers `{<name>}` and `{<name>+<k>}` of the pattern $3, the entry in line $2 of the list $1, and prints the pattern
# that goes to cargo-mutants (counting and run alike). A marker is `{` + a name of the signs a-z, 0-9 and _ that starts with a
# letter or `_` (so `{3}` and `{2,4}` stay quantifiers) + optionally `+` and a whole number k from 1 to 20 + `}`. The file is the
# file part of the pattern (as mutants_muster_datei_ausgeschlossen reads it: after a leading `^`, up to the first `:`, `\.` as `.`);
# in it the comment `// mutants: <name>` stands in its own line, and the marker becomes the number of the line below it, or of the
# line k further down. A marker is always one line, whatever a line `# treffer` says (that counts mutants only); more lines come
# from more markers. A pattern without a marker is printed as it is. Red (1, fail closed, with list, line and marker, nothing
# printed): the file part holds a regex sign or the file cannot be read; a marker stands behind `\`, `\x`, `\p`, `\P` or `\u` (a
# regex escape such as `\p{greek}`); the lookup returns no numbers; the marker is missing, stands in the file more than once, stands
# outside of a comment of its own (also in addition to a good one) or has no line below it; k is outside 1..20 or its target stands
# behind the end of the file; the target line is empty or a comment (`//`, `/*`, `*`, `*/`) (mutants/README.md).
mutants_marken_aufloesen() {
  local liste="$1" nr="$2" rest="$3" aus="" re='\{([a-z_][a-z0-9_]*)(\+([0-9]+))?\}' esc='\\[xpPu]?\{[a-z_][a-z0-9_]*(\+[0-9]+)?\}'
  local zahlen='^[0-9]+$' leer='^[[:space:]]*$' kommentar='^[[:space:]]*(//|/\*|\*([[:space:]]|/|$))'
  local marke name vers erste teil info ok alle zeile gesamt ziel inh
  [[ "$3" =~ $re ]] || { printf '%s\n' "$3"; return 0; }
  erste="${BASH_REMATCH[0]}"
  if [[ "$3" =~ $esc ]]; then
    echo "gates.sh: mutants: $liste:$nr: the marker stands behind a backslash escape (${BASH_REMATCH[0]}): it cannot be told from a regex escape (fail closed)" >&2
    return 1
  fi
  teil="${3#^}"; teil="${teil%%:*}"; teil="${teil//\\./.}"
  case "$teil" in
    '' | *'['* | *'('* | *'*'* | *'+'* | *'?'* | *'|'* | *'{'* | *'\'*)
      echo "gates.sh: mutants: $liste:$nr: the pattern holds a marker {...}, but its file part holds a regex sign; the marker cannot be resolved (fail closed): $3" >&2
      return 1 ;;
  esac
  if [ ! -f "$teil" ] || [ ! -r "$teil" ]; then
    echo "gates.sh: mutants: $liste:$nr: the pattern holds the marker $erste, but the file $teil cannot be read (fail closed)" >&2
    return 1
  fi
  while [[ "$rest" =~ $re ]]; do
    marke="${BASH_REMATCH[0]}"; name="${BASH_REMATCH[1]}"; vers="${BASH_REMATCH[3]}"
    if [ -n "$vers" ]; then
      case "$vers" in
        [1-9] | [1-9][0-9]) [ "$vers" -le 20 ] ;;
        *) false ;;
      esac || { echo "gates.sh: mutants: $liste:$nr: the offset of the marker $marke is outside 1..20 (fail closed)" >&2; return 1; }
    fi
    info="$(mutants_marke_suchen "$name" "$teil")" \
      || { echo "gates.sh: mutants: $liste:$nr: the marker $marke cannot be looked up in $teil (fail closed)" >&2; return 1; }
    read -r ok alle zeile gesamt <<< "$info" || return 1
    if ! [[ "$ok" =~ $zahlen && "$alle" =~ $zahlen && "$zeile" =~ $zahlen && "$gesamt" =~ $zahlen ]]; then
      echo "gates.sh: mutants: $liste:$nr: the lookup of the marker $marke in $teil returned no line numbers (fail closed)" >&2; return 1
    fi
    if [ "$ok" -eq 0 ] && [ "$alle" -eq 0 ]; then
      echo "gates.sh: mutants: $liste:$nr: the marker $marke is missing: no line '// mutants: $name' in $teil" >&2; return 1
    elif [ "$ok" -gt 1 ]; then
      echo "gates.sh: mutants: $liste:$nr: the marker $marke stands $ok times in $teil: '// mutants: $name' must stand once" >&2; return 1
    elif [ "$alle" -ne "$ok" ]; then
      echo "gates.sh: mutants: $liste:$nr: the marker $marke stands outside of a comment of its own in $teil ('// mutants: $name' alone in its line)" >&2; return 1
    elif [ "$zeile" -ge "$gesamt" ]; then
      echo "gates.sh: mutants: $liste:$nr: the marker $marke is the last line of $teil: no line below it" >&2; return 1
    fi
    ziel=$((zeile + 1 + ${vers:-0}))
    if [ "$ziel" -gt "$gesamt" ]; then
      echo "gates.sh: mutants: $liste:$nr: the marker $marke has its target line $ziel behind the end of $teil ($gesamt lines) (fail closed)" >&2; return 1
    fi
    inh="$(sed -n "${ziel}p" "$teil")" || return 1
    if [[ "$inh" =~ $leer ]] || [[ "$inh" =~ $kommentar ]]; then
      echo "gates.sh: mutants: $liste:$nr: the marker $marke has its target line $ziel in $teil empty or a comment (fail closed)" >&2; return 1
    fi
    aus="$aus${rest%%"$marke"*}$ziel"; rest="${rest#*"$marke"}"
  done
  printf '%s\n' "$aus$rest"
}

# Checks every entry of the kind `re` of the lists of the crates $@, in every list (erster, gleichwertig, testhilfe): its
# pattern must match exactly one mutant of its crate, a pattern anchored by line and column as well as one anchored by the
# function (`[0-9]+:[0-9]+` in place of line and column). Else a pattern by function leaves out a second mutant of the same
# kind without a word, and a pattern by line that no longer fits leaves out nothing (decisions of the orchestrator,
# 10.12.2026). The only exception is a line `# treffer: <n> <reason>` directly above the entry (mutants/README.md): the
# pattern must then match exactly <n> mutants, so the exception stays fail closed too; mutants_listen_lesen checks its form.
# Entries of the kind `datei` are not counted. The count uses cargo-mutants itself, so the semantics are its own
# (`--exclude-re`, a Rust regex searched in `<file>:<line>:<column>: <description>`): the mutants of `cargo mutants --list -p
# <crate>` without any exclusion of the lists, less those of the same list with the one pattern as `--exclude-re`. Neither
# a feature nor the diff limits the list; `.cargo/mutants.toml` applies, as in every run, except for a pattern on a file that
# one of its exclude_globs leaves out (mutants_muster_datei_ausgeschlossen): cargo-mutants lists no mutant of such a file, so
# that pattern is counted against a second pair of lists, made with `--no-config` (at most once per crate, and only when a
# pattern needs it); its line says `(counted without .cargo/mutants.toml: excluded file)`. alt: until now every pattern was
# counted with the file, and a pattern on an excluded file matched 0 mutants and was always red. Prints one line per pattern.
# Red (1), with file, line, pattern, count and the mutants matched: a pattern that matches another number of mutants than
# it must. Red as well, fail closed: a list of cargo-mutants that cannot be made, and a list with the pattern that is no part
# of the list without it. The lists are read and checked by mutants_listen_lesen first.
mutants_muster_pruefen() {
  local ort tmp crate datei nr zeile rest art muster n soll erwartet rc=0 nc nc_stand nc_arg hinweis ganz_sortiert
  ort="$(mutants_listen_ort)"
  tmp="$(mktemp -d "${TMPDIR:-/tmp}/gates-muster.XXXXXX")" || return 64
  # A trap removes the folder also when the gate is stopped (as for the scratch folder of laeufer); reset at the end.
  MUSTER_TMP="$tmp"
  trap 'case "$MUSTER_TMP" in */gates-muster.??????) rm -rf -- "$MUSTER_TMP" ;; esac' EXIT
  trap 'case "$MUSTER_TMP" in */gates-muster.??????) rm -rf -- "$MUSTER_TMP" ;; esac; exit 130' INT TERM HUP
  if ! mutants_toml_globs > "$tmp/globs"; then
    echo "gates.sh: mutants: .cargo/mutants.toml cannot be read; its patterns cannot be counted (fail closed)" >&2
    case "$tmp" in */gates-muster.??????) rm -rf -- "$tmp" ;; esac
    trap - EXIT INT TERM HUP
    return 1
  fi
  for crate in "$@"; do
    datei="$ort/$crate.liste"
    [ -f "$datei" ] || continue
    # Every write, sort and comparison below is checked: a file that stays empty or short would count wrong (fail closed).
    : > "$tmp/muster" || { echo "gates.sh: mutants: $datei: no file for its patterns under $tmp; the count fails closed" >&2; rc=1; continue; }
    nr=0
    erwartet=1
    while IFS= read -r zeile || [ -n "$zeile" ]; do
      nr=$((nr + 1))
      case "$zeile" in
        '# treffer: '*) rest="${zeile#\# treffer: }"; erwartet="${rest%% *}"; continue ;;
        '' | '#'*) erwartet=1; continue ;;
      esac
      rest="${zeile#* }"; art="${rest%% *}"; muster="${rest#* }"
      if [ "$art" = re ]; then
        # A marker {<name>} becomes the line number before anything is counted; the count and the run see the same pattern.
        muster="$(mutants_marken_aufloesen "$datei" "$nr" "$muster")" || { rc=1; erwartet=1; continue; }
        nc=0
        if mutants_muster_datei_ausgeschlossen "$muster" "$tmp/globs"; then nc=1; fi
        printf '%s\t%s\t%s\t%s\n' "$nr" "$erwartet" "$nc" "$muster" >> "$tmp/muster" \
          || { echo "gates.sh: mutants: $datei:$nr: the pattern cannot be written under $tmp; the count fails closed" >&2; rc=1; continue 2; }
      fi
      erwartet=1
    done < "$datei"
    [ -s "$tmp/muster" ] || continue
    # --list comes first here: a run of the mode list puts it last, so a run of a crate without exclusions differs from this call.
    if ! mutants_cargo "$crate" --list -p "$crate" --no-shuffle > "$tmp/alle" 2> "$tmp/fehler" < /dev/null; then
      echo "gates.sh: mutants: $datei: cargo mutants --list -p $crate failed ($(tail -n 1 "$tmp/fehler")); its patterns cannot be counted (fail closed)" >&2
      rc=1
      continue
    fi
    LC_ALL=C sort "$tmp/alle" > "$tmp/alle.sortiert" \
      || { echo "gates.sh: mutants: $datei: the list of cargo-mutants cannot be sorted; the count fails closed" >&2; rc=1; continue; }
    nc_stand=""
    while IFS=$'\t' read -r nr soll nc muster; do
      # A second guard behind mutants_listen_lesen, which checks the line treffer first: the number is from 1 to 999999.
      case "$soll" in
        '' | *[!0-9]* | 0* | ???????*)
          echo "gates.sh: mutants: $datei:$nr: no number from 1 to 999999 for the pattern (line treffer); the count fails closed: $muster" >&2
          rc=1
          continue ;;
      esac
      ganz_sortiert="$tmp/alle.sortiert"
      hinweis=""
      nc_arg=()
      if [ "$nc" = 1 ]; then
        hinweis=" (counted without .cargo/mutants.toml: excluded file)"
        nc_arg=(--no-config)
        ganz_sortiert="$tmp/alle-nc.sortiert"
        # The list without the file, made at most once per crate, when the first pattern on an excluded file needs it.
        if [ -z "$nc_stand" ]; then
          if mutants_cargo "$crate" --list -p "$crate" --no-shuffle --no-config > "$tmp/alle-nc" 2> "$tmp/fehler" < /dev/null \
            && LC_ALL=C sort "$tmp/alle-nc" > "$tmp/alle-nc.sortiert"; then
            nc_stand=ok
          else
            nc_stand=fehler
            echo "gates.sh: mutants: $datei: cargo mutants --list -p $crate --no-config failed ($(tail -n 1 "$tmp/fehler")); its patterns on an excluded file cannot be counted (fail closed)" >&2
          fi
        fi
        if [ "$nc_stand" != ok ]; then
          echo "gates.sh: mutants: $datei:$nr: no list without .cargo/mutants.toml; the pattern on an excluded file cannot be counted (fail closed): $muster" >&2
          rc=1
          continue
        fi
      fi
      if ! mutants_cargo "$crate" --list -p "$crate" --no-shuffle ${nc_arg[@]+"${nc_arg[@]}"} --exclude-re "$muster" > "$tmp/ohne" 2> "$tmp/fehler" < /dev/null; then
        echo "gates.sh: mutants: $datei:$nr: cargo mutants --list -p $crate with the pattern failed ($(tail -n 1 "$tmp/fehler")); the pattern cannot be counted (fail closed): $muster" >&2
        rc=1
        continue
      fi
      if ! LC_ALL=C sort "$tmp/ohne" > "$tmp/ohne.sortiert" || ! LC_ALL=C comm -13 "$ganz_sortiert" "$tmp/ohne.sortiert" > "$tmp/mehr"; then
        echo "gates.sh: mutants: $datei:$nr: the lists cannot be sorted or compared; the count fails closed: $muster" >&2
        rc=1
        continue
      fi
      if [ -s "$tmp/mehr" ]; then
        echo "gates.sh: mutants: $datei:$nr: the list with the pattern holds mutants that the list without it lacks; the pattern cannot be counted (fail closed): $muster" >&2
        rc=1
        continue
      fi
      LC_ALL=C comm -23 "$ganz_sortiert" "$tmp/ohne.sortiert" > "$tmp/treffer" \
        || { echo "gates.sh: mutants: $datei:$nr: the lists cannot be compared; the count fails closed: $muster" >&2; rc=1; continue; }
      n="$(grep -c . "$tmp/treffer")"
      if [ "$n" -eq "$soll" ] && [ "$soll" -eq 1 ]; then
        echo "gates.sh: mutants: $datei:$nr: the pattern matches 1 mutant$hinweis: $(cat "$tmp/treffer")"
      elif [ "$n" -eq "$soll" ]; then
        echo "gates.sh: mutants: $datei:$nr: the pattern matches $n mutants$hinweis, as its line treffer says: $muster"
      elif [ "$soll" -eq 1 ]; then
        echo "gates.sh: mutants: $datei:$nr: the pattern matches $n mutants$hinweis, not exactly one; anchor it by line and column, correct its line, or name the number in a line treffer (mutants/README.md): $muster" >&2
        sed 's/^/gates.sh: mutants:   matched: /' "$tmp/treffer" >&2
        rc=1
      else
        echo "gates.sh: mutants: $datei:$nr: the pattern matches $n mutants$hinweis, not the $soll of its line treffer: $muster" >&2
        sed 's/^/gates.sh: mutants:   matched: /' "$tmp/treffer" >&2
        rc=1
      fi
    done < "$tmp/muster"
  done
  case "$tmp" in */gates-muster.??????) rm -rf -- "$tmp" ;; esac
  trap - EXIT INT TERM HUP
  return "$rc"
}

# Not a gate: the check of mutants_muster_pruefen for every list in the folder of the lists, with no plan and no run.
gate_mutants_muster() {
  need cargo || return
  need_subcommand mutants || return
  mutants_umgebung || return 1
  local ausschluss=() datei crates=()
  mutants_listen_lesen || return 1
  for datei in "$(mutants_listen_ort)"/*.liste; do
    [ -f "$datei" ] || continue
    crates+=("$(basename "$datei" .liste)")
  done
  mutants_muster_pruefen ${crates[@]+"${crates[@]}"}
}

# The globs that `.cargo/mutants.toml` may hold as exclude_globs, whole files that only another platform compiles (mutants/README.md).
# cargo-mutants applies the file in every run and no count of mutants_muster_pruefen sees what a glob leaves out of its lists, so a
# new glob changes this line and with it gates.sh: every security crate then runs in full, and the change gets its review.
# Every line of the toml must equal one entry; a star stands only in `crates/*/src/sys/windows.rs` (mutants_listen_lesen checks
# the list itself: no `**`, `?` or `[` anywhere, no other star). Words, split at blanks; no entry holds one.
MUTANTS_GLOBS="crates/*/src/sys/windows.rs crates/plattform/src/sys/einrichten_windows.rs crates/plattform/src/sys/wfp_windows.rs crates/plattform/src/sys/helfer_windows.rs crates/modellweg/src/sys/start_windows.rs crates/plattform/src/bin/../sys/ordner_windows.rs crates/plattform/src/sys/ordner_windows.rs"

# The lines that `.cargo/config.toml` may hold besides comments and empty lines. cargo reads that file, a file `config` of the
# same name without the ending, and the same two files in every parent folder and in CARGO_HOME in every run of cargo-mutants (the
# counts, `--list` and the runs): a `[build]`, `[env]`, a `rustc-wrapper`, a `runner` or a `linker` of such a file would change what
# is built and tested, as RUSTFLAGS would (mutants_cargo removes the variables). So the file holds only the target of the Windows
# package (a line of its own), and mutants_listen_lesen, mutants_config_ordner and mutants_umgebung look for the others.
MUTANTS_CONFIG_ZEILEN=('[target.x86_64-pc-windows-msvc]' 'rustflags = ["-C", "link-arg=/DEPENDENTLOADFLAG:0x800"]')

# Red (1) with its path for every file `.cargo/config.toml` or `.cargo/config` in the folder $1 and in each of its parents up to /;
# $1 is resolved with `cd -P` first, and a folder that cannot be resolved is red (fail closed).
mutants_config_ordner() {
  local d f rc=0
  d="$(cd -P "$1" 2> /dev/null && pwd -P)" || { echo "gates.sh: mutants: the folder $1 cannot be resolved; the cargo config files above it cannot be looked for (fail closed)" >&2; return 1; }
  while :; do
    for f in "$d/.cargo/config.toml" "$d/.cargo/config"; do
      if [ -e "$f" ] || [ -L "$f" ]; then
        echo "gates.sh: mutants: $f exists; cargo reads it in every run of cargo-mutants and it could change what is built and tested (red)" >&2; rc=1
      fi
    done
    [ "$d" = / ] && break
    d="$(dirname "$d")"
  done
  return "$rc"
}

# A `mutants::skip` leaves a function out of every run of cargo-mutants and out of every count, so in a security crate it needs an
# entry that names its place (`gleichwertig skip crates/<crate>/<file>:<line>`, the reason in the comment line above; mutants/README.md).
# argv: the entries of mutants_listen_lesen, each `crate TAB list file TAB line number TAB place`. Python reads every .rs file below
# crates/<c>/ of every crate and looks for `mutants`, `::` and `skip` with blanks
# or line breaks between (the attribute, also within `cfg_attr`, also in a comment: fail closed). Red (1), with the place: a match
# in a security crate without an entry, an entry whose place carries no match, a file that cannot be read.
MUTANTS_SKIP_PY='import os, re, sys
pflicht = os.environ["MUTANTS_PFLICHT_LISTE"].split()
eintraege = [e.split("\t") for e in sys.argv[1:]]
crates = sorted(c for c in os.listdir("crates") if os.path.isdir(os.path.join("crates", c)))
treffer = set()
rot = False
for crate in crates:
    for ordner, unter, dateien in os.walk(os.path.join("crates", crate)):
        unter[:] = sorted(u for u in unter if u != "target")
        for name in sorted(dateien):
            if not name.endswith(".rs"):
                continue
            pfad = os.path.join(ordner, name)
            try:
                text = open(pfad, encoding="utf-8").read()
            except (OSError, UnicodeDecodeError) as fehler:
                print("gates.sh: mutants: %s cannot be read (%s); its mutants::skip cannot be looked for (fail closed)" % (pfad, type(fehler).__name__), file=sys.stderr)
                rot = True
                continue
            for m in re.finditer(r"mutants\s*::\s*skip", text):
                treffer.add("%s:%d" % (pfad, text.count("\n", 0, m.start()) + 1))
genannt = set(e[3] for e in eintraege)
for ort in sorted(treffer):
    crate = ort.split("/")[1]
    if crate in pflicht and ort not in genannt:
        print("gates.sh: mutants: %s: mutants::skip in the security crate %s has no entry `gleichwertig skip %s` in mutants/%s.liste (red)" % (ort, crate, ort, crate), file=sys.stderr)
        rot = True
for crate, liste, nr, ort in eintraege:
    if ort not in treffer:
        print("gates.sh: mutants: %s:%s: the entry skip names %s, which carries no mutants::skip (red)" % (liste, nr, ort), file=sys.stderr)
        rot = True
sys.exit(1 if rot else 0)
'
mutants_skip_pruefen() {
  MUTANTS_PFLICHT_LISTE="$MUTANTS_PFLICHT" python3 -I -c "$MUTANTS_SKIP_PY" "$@"
}

# Reads every mutants/<crate>.liste into the array ausschluss of the caller (its scope, extended by name), four elements per
# entry: crate, list, option, pattern; mutants_ausschluesse takes the entries of one crate from it. One entry per line, `<list> <kind> <pattern>`; `#` starts a comment line, empty lines are
# skipped (mutants/README.md). Red (1), with file and line: a file whose name is no crate folder below crates/, an unknown
# list or kind, an empty pattern, a pattern that does not start with crates/<crate>/ of its own file (also after `^`), a
# carriage return, or a line `# treffer:` that is not `# treffer: <n> <reason>` with a number from 2 to 999999 (at most six
# digits, so the shell can compare it) and a reason, or
# that does not stand directly above an entry of the kind `re` (mutants_muster_pruefen counts it).
# Red as well, with the line: `.cargo/mutants.toml` holds anything but its exclude_globs. cargo-mutants applies that file in every
# run, and no count of mutants_muster_pruefen sees it (its lists are made with that file); any other key (exclude_re, examine_re,
# examine_globs, skip_calls, or one of a later version) could leave out mutants. So the file may hold only comments, empty lines,
# the line `exclude_globs = [`, lines of one glob each as `"<glob>",` in double quotes without a backslash, and the line `]`;
# every other line is red. A pattern on the names belongs in mutants/<crate>.liste, where the gate counts it. A file that cannot
# be read is red too (fail closed). The exclude_globs stay: whole files that only another platform compiles (mutants/README.md).
# Red as well, with the line: a glob of the toml that is not one entry of MUTANTS_GLOBS, and an entry of MUTANTS_GLOBS with `**`,
# `?` or `[` or with a star outside `crates/*/src/sys/windows.rs`. alt: until 13.12.2026 every line `"<glob>",` was allowed.
# Red as well, with the line: an entry of the kind `skip` outside the list gleichwertig or without a comment line directly above
# it, and what mutants_skip_pruefen finds (a `mutants::skip` of a security crate without an entry, an entry without its place).
# Red as well, with the line: a line of `.cargo/config.toml` that is neither a comment, an empty line nor one of MUTANTS_CONFIG_ZEILEN,
# a file `.cargo/config`, and a `.cargo/config.toml` that cannot be read (mutants_umgebung looks for the other config files).
mutants_listen_lesen() {
  local datei crate nr zeile wahl rest art muster opt rc=0 ort zahl grund ausnahme toml_zeilen toml_rc toml_treffer
  local ohne_debug=() globliste=() g g_fehl g_nr g_glob g_ok toml_globs skip_e=() vor vor_neu cfg_zeilen cfg_rc cfg_z cfg_ok
  ort="$(mutants_listen_ort)"
  [ "$ort" = mutants ] || echo "gates.sh: mutants: lists from WB_MUTANTS_LISTEN=$ort (test seam, WB_TESTUMGEBUNG=1)"
  IFS=' ' read -r -a globliste <<< "$MUTANTS_GLOBS"
  for g in ${globliste[@]+"${globliste[@]}"}; do
    g_fehl=0
    case "$g" in
      *'**'* | *'?'* | *'['*) g_fehl=1 ;;
      *'*'*) [ "$g" = 'crates/*/src/sys/windows.rs' ] || g_fehl=1 ;;
    esac
    if [ "$g_fehl" -eq 1 ]; then
      echo "gates.sh: mutants: MUTANTS_GLOBS of gates.sh holds the glob \"$g\"; a star may stand only in crates/*/src/sys/windows.rs, and \`**\`, \`?\` and \`[\` nowhere (red)" >&2; rc=1
    fi
  done
  # Every crate of MUTANTS_OHNE_DEBUG needs its measurement in mutants/README.md: a line `- <crate>: caught <n> <md5>, missed <n>, unviable <n> <md5>`.
  IFS=' ' read -r -a ohne_debug <<< "$MUTANTS_OHNE_DEBUG"
  for g in ${ohne_debug[@]+"${ohne_debug[@]}"}; do
    if ! grep -q -E "^- $g: .*caught [0-9]+ [0-9a-f]{32}.*missed [0-9]+.*unviable [0-9]+ [0-9a-f]{32}" mutants/README.md 2> /dev/null; then
      echo "gates.sh: mutants: the crate $g stands in MUTANTS_OHNE_DEBUG without its measurement in mutants/README.md (a line \`- $g: caught <n> <md5>, missed <n>, unviable <n> <md5>\`, md5 of the sorted lists, equal with and without debug info) (red)" >&2; rc=1
    fi
  done
  if [ -e .cargo/mutants.toml ]; then
    toml_zeilen="$(grep -n -v -E '^[[:space:]]*(#|$)' .cargo/mutants.toml)"; toml_rc=$?
    if [ "$toml_rc" -gt 1 ]; then
      echo "gates.sh: mutants: .cargo/mutants.toml cannot be read; its patterns cannot be checked (fail closed)" >&2; rc=1
    else
      toml_treffer="$(printf '%s\n' "$toml_zeilen" | grep -v -E '^[0-9]+:(exclude_globs = \[|[[:space:]]*"[^"\\]+",|\])$')"
      if [ -n "$toml_treffer" ]; then
        echo "gates.sh: mutants: .cargo/mutants.toml holds a line that is neither a comment nor part of exclude_globs (one glob per line as \"<glob>\", without a backslash); another key could leave out mutants that no count sees; move a pattern on the names to mutants/<crate>.liste (mutants/README.md):" >&2
        printf '%s\n' "$toml_treffer" | sed 's/^/gates.sh: mutants:   .cargo\/mutants.toml:/' >&2
        rc=1
      fi
      toml_globs="$(printf '%s\n' "$toml_zeilen" | sed -n 's/^\([0-9][0-9]*\):[[:space:]]*"\([^"\\]*\)",$/\1 \2/p')"
      while read -r g_nr g_glob; do
        [ -n "$g_nr" ] || continue
        g_ok=0
        for g in ${globliste[@]+"${globliste[@]}"}; do
          [ "$g" = "$g_glob" ] && g_ok=1
        done
        if [ "$g_ok" -eq 0 ]; then
          echo "gates.sh: mutants: .cargo/mutants.toml:$g_nr: the glob \"$g_glob\" is not one of MUTANTS_GLOBS of gates.sh; a new glob changes gates.sh and gets its review (mutants/README.md)" >&2; rc=1
        fi
      done <<< "$toml_globs"
    fi
  fi
  # .cargo/config.toml: cargo reads it in every run (MUTANTS_CONFIG_ZEILEN); a file `config` of the older name is red as it is.
  if [ -e .cargo/config ] || [ -L .cargo/config ]; then
    echo "gates.sh: mutants: .cargo/config exists (the older name of config.toml); cargo reads it in every run of cargo-mutants (red)" >&2; rc=1
  fi
  if [ -e .cargo/config.toml ]; then
    cfg_zeilen="$(grep -n -v -E '^[[:space:]]*(#|$)' .cargo/config.toml)"; cfg_rc=$?
    if [ "$cfg_rc" -gt 1 ]; then
      echo "gates.sh: mutants: .cargo/config.toml cannot be read; what cargo would read from it cannot be checked (fail closed)" >&2; rc=1
    else
      while IFS= read -r cfg_z; do
        [ -n "$cfg_z" ] || continue
        cfg_ok=0
        for g in "${MUTANTS_CONFIG_ZEILEN[@]}"; do
          [ "${cfg_z#*:}" = "$g" ] && cfg_ok=1
        done
        if [ "$cfg_ok" -eq 0 ]; then
          echo "gates.sh: mutants: .cargo/config.toml:${cfg_z%%:*}: a line that is neither a comment nor one of MUTANTS_CONFIG_ZEILEN of gates.sh; cargo reads the file in every run of cargo-mutants (red)" >&2; rc=1
        fi
      done <<< "$cfg_zeilen"
    fi
  fi
  for datei in "$ort"/*.liste; do
    [ -f "$datei" ] || continue
    crate="$(basename "$datei" .liste)"
    if [ ! -d "crates/$crate" ]; then
      echo "gates.sh: mutants: $datei names no crate folder crates/$crate" >&2
      rc=1
      continue
    fi
    nr=0
    ausnahme=""
    vor=""; vor_neu=""
    while IFS= read -r zeile || [ -n "$zeile" ]; do
      nr=$((nr + 1))
      vor="$vor_neu"; vor_neu="$zeile"
      case "$zeile" in *$'\r'*) echo "gates.sh: mutants: $datei:$nr: carriage return" >&2; rc=1; ausnahme=""; continue ;; esac
      wahl="${zeile%% *}"; rest="${zeile#* }"; art="${rest%% *}"; muster="${rest#* }"
      # The line treffer stands directly above an entry of the kind `re`.
      if [ -n "$ausnahme" ] && [[ -z "$zeile" || "$zeile" == '#'* || "$wahl" == "$zeile" || "$art" != re ]]; then
        echo "gates.sh: mutants: $datei:$ausnahme: the line treffer does not stand directly above an entry of the kind re" >&2; rc=1
      fi
      ausnahme=""
      case "$zeile" in
        '# treffer:'*)
          rest="${zeile#\# treffer:}"; zahl=""; grund=""
          case "$rest" in ' '*) rest="${rest# }"; zahl="${rest%% *}"; [ "$zahl" = "$rest" ] || grund="${rest#* }" ;; esac
          case "$zahl" in '' | *[!0-9]* | 0* | ???????*) zahl="" ;; esac
          grund="$(printf '%s' "$grund" | tr -d '[:space:]')"
          if [ -z "$zahl" ] || [ "$zahl" -lt 2 ] || [ -z "$grund" ]; then
            echo "gates.sh: mutants: $datei:$nr: not '# treffer: <n> <reason>' with a number from 2 to 999999 and a reason" >&2; rc=1
          fi
          ausnahme="$nr"; continue ;;
        '' | '#'*) continue ;;
      esac
      if [ "$wahl" = "$zeile" ] || [ "$art" = "$rest" ] || [ -z "$muster" ]; then
        echo "gates.sh: mutants: $datei:$nr: not <list> <kind> <pattern>" >&2; rc=1; continue
      fi
      case "$muster" in
        crates/"$crate"/* | '^crates/'"$crate"/*) ;;
        *) echo "gates.sh: mutants: $datei:$nr: the pattern does not start with crates/$crate/" >&2; rc=1; continue ;;
      esac
      if [ "$art" = skip ]; then
        # An entry that names the place of a `mutants::skip` (mutants_skip_pruefen): no exclusion of cargo-mutants, so it never
        # reaches the array ausschluss. The place is `crates/<crate>/<file>:<line>` (the check of its form is the comparison with
        # the places found), the list is gleichwertig, and a comment line with the reason stands directly above.
        if [ "$wahl" != gleichwertig ]; then
          echo "gates.sh: mutants: $datei:$nr: the kind skip belongs in the list gleichwertig" >&2; rc=1; continue
        fi
        case "$vor" in
          '#'*[![:space:]#]*) ;;
          *) echo "gates.sh: mutants: $datei:$nr: the entry skip has no reason: a comment line must stand directly above it" >&2; rc=1 ;;
        esac
        skip_e+=("$crate"$'\t'"$datei"$'\t'"$nr"$'\t'"$muster")
        continue
      fi
      case "$art" in
        re) opt=--exclude-re
            # A marker {<name>} becomes the line number here too: the run gets the pattern that was counted.
            muster="$(mutants_marken_aufloesen "$datei" "$nr" "$muster")" || { rc=1; continue; } ;;
        datei) opt=--exclude ;;
        *) echo "gates.sh: mutants: $datei:$nr: unknown kind '$art' (re, datei, skip)" >&2; rc=1; continue ;;
      esac
      case "$wahl" in
        erster | gleichwertig | testhilfe) ausschluss+=("$crate" "$wahl" "$opt" "$muster") ;;
        *) echo "gates.sh: mutants: $datei:$nr: unknown list '$wahl' (erster, gleichwertig, testhilfe)" >&2; rc=1 ;;
      esac
    done < "$datei"
    if [ -n "$ausnahme" ]; then
      echo "gates.sh: mutants: $datei:$ausnahme: the line treffer does not stand directly above an entry of the kind re" >&2; rc=1
    fi
  done
  mutants_skip_pruefen ${skip_e[@]+"${skip_e[@]}"} || rc=1
  return "$rc"
}

# Sets the lists erster, gleichwertig and testhilfe of the caller (its scope) to the entries of the list of the crate $1 alone,
# from ausschluss (mutants_listen_lesen). A run gets only the exclusions of its own crate: the count of
# mutants_muster_pruefen sees only the mutants of that crate, and a pattern with `|` on its top level would else leave out
# mutants of another crate in its run without being counted. Every pattern starts with crates/<crate>/ of its own list
# (mutants_listen_lesen), and a run mutates only its own crate, so no entry is meant for the run of another crate.
mutants_ausschluesse() {
  local crate="$1"
  erster=() gleichwertig=() testhilfe=()
  set -- ${ausschluss[@]+"${ausschluss[@]}"}
  while [ "$#" -ge 4 ]; do
    if [ "$1" = "$crate" ]; then
      case "$2" in
        erster) erster+=("$3" "$4") ;;
        gleichwertig) gleichwertig+=("$3" "$4") ;;
        testhilfe) testhilfe+=("$3" "$4") ;;
      esac
    fi
    shift 4
  done
}

# $1 is `run` (the gate), `plan` (prints the plan, starts no cargo-mutants) or `list` (cargo mutants --list per run).
gate_mutants() {
  local mode="${1:-run}"
  need cargo || return
  if [ "$mode" != plan ]; then
    need_subcommand mutants || return
  fi
  mutants_umgebung || return 1
  local rc=0
  # Three lists of exclusions. Their entries stand in mutants/<crate>.liste, one file per crate (since 25.11.2026: three
  # branches met in this file on one day); mutants/README.md has the format. Each entry has its reason in its file.
  # - erster: the first run builds the delivered state, without the feature `pruefbau`. cargo-mutants reads the source
  #   as text and does not evaluate `cfg`, so a mutant in code that stands only behind `cfg(feature = "pruefbau")` is
  #   not compiled here, no test can fail for it, and it would always survive. These places are left out of this run,
  #   and of this run only; the second run below covers them with the feature (no exclusion there). Code behind
  #   `cfg(not(feature = "pruefbau"))` and code without `cfg` stays in this run.
  # - gleichwertig: equivalent mutants, left out of both runs (decision of 25.11.2026, list per place).
  # - testhilfe: test help that is never delivered, left out of every run (also the second one).
  # Every pattern of the kind `re` of a crate that runs must match exactly one mutant, or the number of its line
  # `# treffer:` (mutants_muster_pruefen, before any run); a pattern with a line number that no longer fits is red there.
  # Each run gets the entries of the list of its own crate only (mutants_ausschluesse).
  local ausschluss=() erster=() gleichwertig=() testhilfe=()
  mutants_listen_lesen || return 1
  local tmp code crate grund bericht=target/mutants/bericht.tsv pflicht_wahl="" bericht_wahl="" liste="" aus=""
  local voll_wahl="" diff_datei=target/mutants-diff.patch DARGS=() art_diff="" naht_extra=() weiter=""
  local code_erst=0 beginn_erst=0 beginn_naht=0 tor_wahl="" tor
  tmp="$(mktemp -d "${TMPDIR:-/tmp}/gates-mutants.XXXXXX")" || return 64
  mutants_plan "$tmp" || code=$?
  if [ "${code:-0}" -ne 0 ]; then
    case "$tmp" in */gates-mutants.??????) rm -rf -- "$tmp" ;; esac
    return "$code"
  fi
  local riegel
  if [ -n "$MUTANTS_GABEL" ]; then
    # Written here, before the choice, because the bar against weakened tests needs it; the plan alone writes it into tmp.
    mutants_diff "$tmp/riegel.patch" || {
      echo "gates.sh: mutants: the diff against the merge base cannot be written" >&2
      case "$tmp" in */gates-mutants.??????) rm -rf -- "$tmp" ;; esac
      return 1
    }
  fi
  while IFS=$'\t' read -r art crate grund; do
    case "$art" in
      FEHLT)
        echo "gates.sh: mutants: security crate $crate is not in the workspace (cargo metadata); red" >&2
        rc=1 ;;
      LISTE) liste="$liste $crate" ;;
      WAHL)
        # With a base, a crate runs limited to the diff; one chosen by a shared file or because no crate names the changed
        # file runs in full (a diff of such a file holds no mutant).
        art_diff=""
        if [ -n "$MUTANTS_GABEL" ]; then
          # A full reason stays; a reason for the diff gives way to the bar against weakened tests (security crates only).
          case "$grund" in
            "shared file changed"* | "exclusion list changed"*) ;;
            *) riegel=""
               if mutants_is_pflicht "$crate"; then riegel="$(mutants_riegel "$crate" "$tmp/riegel.patch")" || :; fi
               [ -z "$riegel" ] || grund="$riegel" ;;
          esac
          case "$grund" in
            "shared file changed"* | "exclusion list changed"* | "tests weakened"* | "the check lines"*) voll_wahl="$voll_wahl $crate"; art_diff=" [full]" ;;
            *) art_diff=" [in diff]" ;;
          esac
        fi
        echo "gates.sh: mutants: run $crate ($grund)$art_diff"
        if mutants_is_pflicht "$crate"; then pflicht_wahl="$pflicht_wahl $crate"; else bericht_wahl="$bericht_wahl $crate"; fi ;;
      TOR)
        # A gate of this file reads a changed file that no crate reads; it runs after the crates. Only known gates.
        case "$crate" in
          paket) tor_wahl="$tor_wahl $crate"; echo "gates.sh: mutants: gate $crate ($grund)" ;;
          *) echo "gates.sh: mutants: the plan names an unknown gate $crate; red" >&2; rc=1 ;;
        esac ;;
    esac
  done < "$tmp/plan"
  case "$tmp" in */gates-mutants.??????) rm -rf -- "$tmp" ;; esac
  echo "gates.sh: mutants: security crates:$(printf ' %s' $MUTANTS_PFLICHT)"
  echo "gates.sh: mutants: report crates (cargo metadata):${liste:- none}"
  for crate in $MUTANTS_PFLICHT $liste; do
    case " $pflicht_wahl $bericht_wahl " in *" $crate "*) ;; *) aus="$aus $crate" ;; esac
  done
  echo "gates.sh: mutants: not run:${aus:- none}"
  echo "gates.sh: mutants: gates as readers of changed files:${tor_wahl:- none}"
  if [ "$mode" = plan ]; then
    for crate in $pflicht_wahl; do
      echo "plan: security $crate"
      if mutants_is_naht "$crate"; then echo "plan: security $crate --features pruefbau"; fi
    done
    for crate in $bericht_wahl; do echo "plan: report $crate"; done
    for tor in $tor_wahl; do echo "plan: gate $tor"; done
    if [ -n "$MUTANTS_GABEL" ]; then
      echo "plan: merge base $MUTANTS_GABEL; every run limited to the diff (--in-diff) except:${voll_wahl:- none}"
    else
      echo "plan: every run in full (no base, or no merge base)"
    fi
    return "$rc"
  fi
  # Each pattern `re` of a crate that runs matches exactly one mutant, or its number (mutants_muster_pruefen); else red before any run.
  if ! mutants_muster_pruefen $pflicht_wahl $bericht_wahl; then
    echo "gates.sh: mutants: red: a pattern of a list does not match exactly one mutant (or the number of its line treffer), or cannot be counted" >&2
    return 1
  fi
  mkdir -p target/mutants || return
  if [ -n "$MUTANTS_GABEL" ]; then
    mutants_diff "$diff_datei" || { echo "gates.sh: mutants: the diff against the merge base cannot be written" >&2; return 1; }
    # The crates that run limited to the diff (not in voll_wahl) read it under the names of cargo-mutants.
    local im_diff=()
    for crate in $pflicht_wahl $bericht_wahl; do
      case " $voll_wahl " in *" $crate "*) ;; *) im_diff+=("$crate") ;; esac
    done
    mutants_diff_namen "$diff_datei" ${im_diff[@]+"${im_diff[@]}"} || { echo "gates.sh: mutants: the diff cannot be matched to the names of cargo-mutants" >&2; return 1; }
    echo "gates.sh: mutants: diff $diff_datei: $(grep -c '^+++ ' "$diff_datei") files, $(grep -c . "$diff_datei") lines"
  fi
  : > "$bericht" || return
  # One run after the other; never two at the same time.
  for crate in $pflicht_wahl; do
    code=0
    mutants_diff_args "$crate"
    mutants_ausschluesse "$crate"
    beginn_erst="$(date +%s)"
    mutants_one "$crate" "target/mutants/$crate" "$mode" ${erster[@]+"${erster[@]}"} ${gleichwertig[@]+"${gleichwertig[@]}"} ${testhilfe[@]+"${testhilfe[@]}"} ${DARGS[@]+"${DARGS[@]}"} || code=$?
    if [ "$mode" = list ]; then
      [ "$code" -eq 0 ] || rc="$code"
    elif ! mutants_is_naht "$crate"; then
      mutants_pflicht_result "$crate" "target/mutants/$crate" "$code" "" "${DARGS[0]:+diff}" || mutants_keep "$?"
    fi
    mutants_is_naht "$crate" || continue
    # The first run of a seam crate is judged after the second run (seam rule); without a second run, without the rule.
    code_erst="$code"
    # The run above has no features, so the seam tests of the crate are not built. A second run with the feature
    # `pruefbau` lets its seam tests catch mutants too (decision of 24.11.2026).
    code=0
    # lauf: tests/einschluss.rs and tests/paket.rs start the program `einschluss-weiter` of the crate einschluss, which
    # `cargo test -p lauf` does not build (measured on peer: 15 failed tests, the baseline of the run would be red). The
    # `--test-package` arguments alone do not help: cargo-mutants 27.1.0 builds its baseline with `cargo test --no-run
    # --package=lauf@0.1.0 --features=pruefbau`, and 7 tests in tests/einschluss.rs end with "build einschluss-weiter first"
    # (measured on peer). So the gate builds the program first, in its own target folder, and names its absolute path in
    # LAUF_TEST_WEITER, which both test files read when the program is not next to the test program (the copy of
    # cargo-mutants). A failed build or a missing program is red, and the run does not start.
    naht_extra=()
    weiter=""
    case "$crate" in lauf) naht_extra=(--test-package lauf --test-package einschluss) ;; esac
    if [ "$crate" = lauf ] && [ "$mode" != list ]; then
      if ! mutants_cargo_ziel build --locked -p einschluss --bin einschluss-weiter; then
        mutants_pflicht_result "$crate" "target/mutants/$crate" "$code_erst" "" "${DARGS[0]:+diff}" || mutants_keep "$?"
        echo "gates.sh: mutants: security crate lauf with the feature pruefbau red: cargo build of einschluss-weiter failed" >&2
        mutants_keep 1
        continue
      fi
      # The target folder as cargo itself takes it (`cargo metadata`, target_directory): CARGO_TARGET_DIR,
      # CARGO_BUILD_TARGET_DIR or build.target-dir of a config file, else target/. Not read from one variable only: the
      # program would be looked for in target/ while cargo built it elsewhere (an old program there would be tested).
      weiter="$(mutants_cargo_ziel metadata --no-deps --format-version 1 2> /dev/null | python3 -I -c "import json, sys; print(json.load(sys.stdin)[\"target_directory\"])")" || weiter=""
      case "$weiter" in
        /*) weiter="$weiter/debug/einschluss-weiter" ;;
        *) weiter="the target folder (cargo metadata names none)/debug/einschluss-weiter" ;;
      esac
      if [ ! -x "$weiter" ]; then
        mutants_pflicht_result "$crate" "target/mutants/$crate" "$code_erst" "" "${DARGS[0]:+diff}" || mutants_keep "$?"
        echo "gates.sh: mutants: security crate lauf with the feature pruefbau red: $weiter is missing after the build" >&2
        mutants_keep 1
        continue
      fi
      echo "gates.sh: mutants: lauf with the feature pruefbau: LAUF_TEST_WEITER=$weiter"
    fi
    # The variable stands only in the subshell of this one run.
    beginn_naht="$(date +%s)"
    ( MUTANTS_WEITER="$weiter"
      mutants_one "$crate" "target/mutants-naht/$crate" "$mode" --features pruefbau ${gleichwertig[@]+"${gleichwertig[@]}"} ${testhilfe[@]+"${testhilfe[@]}"} ${naht_extra[@]+"${naht_extra[@]}"} ${DARGS[@]+"${DARGS[@]}"} ) || code=$?
    if [ "$mode" = list ]; then
      [ "$code" -eq 0 ] || rc="$code"
    else
      mutants_pflicht_result "$crate" "target/mutants/$crate" "$code_erst" "" "${DARGS[0]:+diff}" "target/mutants-naht/$crate" "$beginn_erst" "$beginn_naht" || mutants_keep "$?"
      mutants_pflicht_result "$crate" "target/mutants-naht/$crate" "$code" " with the feature pruefbau" "${DARGS[0]:+diff}" || mutants_keep "$?"
    fi
  done
  for crate in $bericht_wahl; do
    code=0
    mutants_diff_args "$crate"
    mutants_ausschluesse "$crate"
    mutants_one "$crate" "target/mutants/$crate" "$mode" ${erster[@]+"${erster[@]}"} ${gleichwertig[@]+"${gleichwertig[@]}"} ${testhilfe[@]+"${testhilfe[@]}"} ${DARGS[@]+"${DARGS[@]}"} || code=$?
    if [ "$mode" = list ]; then
      [ "$code" -eq 0 ] || rc="$code"
    else
      mutants_bericht_result "$crate" "target/mutants/$crate" "$code" "$bericht" || mutants_keep "$?"
    fi
  done
  # The gates that read a changed file without a crate reader (TOR in the plan); a red gate makes this gate red.
  if [ "$mode" = run ]; then
    for tor in $tor_wahl; do
      code=0
      echo "gates.sh: mutants: gate $tor runs as the reader of a changed file"
      "gate_$tor" || code=$?
      if [ "$code" -ne 0 ]; then
        echo "gates.sh: mutants: gate $tor red (exit $code)" >&2
        rc=1
      fi
    done
  fi
  if [ "$mode" = run ]; then
    echo "gates.sh: mutants: report of the report crates: $bericht ($(grep -c . "$bericht") lines)"
    if [ "$rc" -eq 0 ]; then
      echo "gates.sh: mutants green: security crates run:${pflicht_wahl:- none}"
    fi
  fi
  return "$rc"
}

# ---- vertraege gate ---------------------------------------------------------
# The checkers and the case builders of every contract below spec/ (rust/spec/<name>/), one after the other, in the
# order of the folder names (LC_ALL=C). Everything runs in a mktemp copy of rust/spec and spec; the work tree is never
# written. What runs, found by file name in each folder:
#   pruefen.py                 with jsonschema: `uv run --offline --no-project --with jsonschema==<pin> python -I -B`;
#                              exit not 0 is red, and so is an output that says the schema was NOT checked
#   bau-faelle.py, faelle_bauen.py, bau-faelle.mjs
#                              rebuild in the copy; any difference to the folder is red (`diff -r`). A bau-faelle.mjs
#                              that knows `--pruefen` is run with it instead (it compares byte for byte, exit 0 equal)
#   katalog-pruefen.py, gegenprobe.sh   read-only checks of the mutation catalogue against the sources
# No uv, no node, a jsonschema that is not in the uv cache (offline) or another version than the pin: red with exit 127,
# never skipped. VERTRAEGE_AUSGENOMMEN names the folders that are not run, each with its reason; the gate prints them.
# The .mjs builders import ../../../spec/protokoll: spec/ must lie next to rust/ (a copy of rust/ alone makes them red).
VERTRAEGE_JSONSCHEMA="4.26.0"
VERTRAEGE_AUSGENOMMEN="such-socket"

vertraege_ausnahme() {
  case "$1" in
    such-socket) echo "needs the built program (RANGKERN_BIN) and the library braincli; the runner tests come as a second step" ;;
    *) return 1 ;;
  esac
}

vertraege_wurzel() {
  (cd "$HERE/.." && pwd)
}

# vertraege_schritt <kind> <contract> <folder> <command ...>: runs the command in the folder, prints one line,
# shows the last lines of the output when it is red, returns the exit code (1 when a zero exit says "schema not checked").
vertraege_schritt() {
  local art="$1" v="$2" dir="$3" log="$VT_TMP/schritt.log" rc=0 t0=$SECONDS
  shift 3
  ( cd "$dir" && "$@" ) > "$log" 2>&1 || rc=$?
  if [ "$rc" -eq 0 ] && grep -q 'NICHT gepr' "$log"; then rc=1; echo "vertraege: $v: the output says the schema was not checked" >&2; fi
  if [ "$rc" -eq 0 ]; then
    echo "vertraege: $art $v ok ($((SECONDS - t0)) s)"
  else
    echo "vertraege: $art $v RED exit $rc ($((SECONDS - t0)) s)"
    tail -n 15 "$log" | sed 's/^/    | /'
    VT_ROT="$VT_ROT $art:$v"
  fi
  return "$rc"
}

# The uv cache of the gate `vertraege`. A UV_CACHE_DIR of the caller always wins. Else the fixed folder ~/.local/share/wb-uv-cache
# is used, but only when it holds jsonschema in the pinned version: an archive folder jsonschema-<pin>.dist-info below
# archive-v*/ (the unpacked wheel; found with `find`, no uv call and no network). A folder that exists but lacks it (empty, or from
# an older pin) is passed over, so the default cache of uv, which may hold the package, is not hidden by it. Sets UV_CACHE_DIR when
# it chooses the fixed folder, and VT_UV_CACHE (the folder in use, empty for the default cache of uv) and VT_UV_UEBERSPRUNGEN (a
# fixed folder that was passed over) for the message of vertraege_lauf. Without HOME no fixed folder is looked at.
vertraege_uv_cache_waehlen() {
  local fest
  VT_UV_CACHE="${UV_CACHE_DIR:-}"
  VT_UV_UEBERSPRUNGEN=""
  [ -z "$VT_UV_CACHE" ] || return 0
  [ -n "${HOME:-}" ] || return 0
  fest="$HOME/.local/share/wb-uv-cache"
  [ -d "$fest" ] || return 0
  if [ -n "$(find "$fest" -maxdepth 3 -type d -name "jsonschema-$VERTRAEGE_JSONSCHEMA.dist-info" -path '*/archive-v*/*' 2>/dev/null | head -n 1)" ]; then
    UV_CACHE_DIR="$fest"
    export UV_CACHE_DIR
    VT_UV_CACHE="$fest"
  else
    VT_UV_UEBERSPRUNGEN="$fest"
  fi
}

vertraege_lauf() {
  local root spec v d probe_out probe_ver t0=$SECONDS nmal=0 nbau=0 naus=0 grund
  root="$(vertraege_wurzel)" || return 64
  spec="$root/rust/spec"
  if [ ! -d "$spec" ]; then
    echo "gates.sh: vertraege: $spec not found" >&2
    return 1
  fi
  if ! command -v uv > /dev/null 2>&1; then
    echo "gates.sh: vertraege: uv not found in PATH; the checkers run with 'uv run --offline --no-project --with jsonschema==$VERTRAEGE_JSONSCHEMA'. Red, not skipped." >&2
    return 127
  fi
  if ! command -v python3 > /dev/null 2>&1; then
    echo "gates.sh: vertraege: python3 not found in PATH. Red, not skipped." >&2
    return 127
  fi
  vertraege_uv_cache_waehlen
  VT_TMP="$(mktemp -d "${TMPDIR:-/tmp}/gates-vertraege.XXXXXX")" || return 64
  case "$VT_TMP" in */gates-vertraege.??????) ;; *) echo "gates.sh: vertraege: unexpected scratch folder $VT_TMP" >&2; return 64 ;; esac
  VT_ROT=""
  # The package must be in the uv cache in exactly the pinned version; one probe, before any checker.
  probe_out="$( { uv run --offline --no-project --with "jsonschema==$VERTRAEGE_JSONSCHEMA" python -I -B -c 'import importlib.metadata as m; print(m.version("jsonschema"))' 2> "$VT_TMP/probe.err"; } )" || {
    if [ -n "$VT_UV_CACHE" ]; then
      echo "gates.sh: vertraege: jsonschema==$VERTRAEGE_JSONSCHEMA is not available offline (uv cache in use: UV_CACHE_DIR=$VT_UV_CACHE). Fill that cache once with network: UV_CACHE_DIR=$(printf '%q' "$VT_UV_CACHE") uv run --no-project --with jsonschema==$VERTRAEGE_JSONSCHEMA python -c pass. Red, not skipped." >&2
    else
      echo "gates.sh: vertraege: jsonschema==$VERTRAEGE_JSONSCHEMA is not available offline (uv cache in use: the default cache of uv, UV_CACHE_DIR is not set). Fill it once with network: uv run --no-project --with jsonschema==$VERTRAEGE_JSONSCHEMA python -c pass. Red, not skipped." >&2
    fi
    if [ -n "$VT_UV_UEBERSPRUNGEN" ]; then
      echo "gates.sh: vertraege: the fixed folder $VT_UV_UEBERSPRUNGEN holds no jsonschema-$VERTRAEGE_JSONSCHEMA.dist-info and was not used; to fill it instead: UV_CACHE_DIR=$(printf '%q' "$VT_UV_UEBERSPRUNGEN") uv run --no-project --with jsonschema==$VERTRAEGE_JSONSCHEMA python -c pass" >&2
    fi
    sed 's/^/    | /' "$VT_TMP/probe.err" >&2
    rm -rf -- "$VT_TMP"
    return 127
  }
  probe_ver="$(printf '%s\n' "$probe_out" | tail -n 1)"
  if [ "$probe_ver" != "$VERTRAEGE_JSONSCHEMA" ]; then
    echo "gates.sh: vertraege: uv gave jsonschema '$probe_ver', the pin is $VERTRAEGE_JSONSCHEMA. Red, not skipped." >&2
    rm -rf -- "$VT_TMP"
    return 127
  fi
  echo "vertraege: jsonschema $probe_ver from the uv cache, $(uv --version 2>&1 | head -n 1)"
  # The copy: the checkers and the builders run here, never in the work tree.
  mkdir -p "$VT_TMP/kopie/rust" || return 64
  cp -R "$spec" "$VT_TMP/kopie/rust/spec" || return 64
  [ -d "$root/spec" ] && { cp -R "$root/spec" "$VT_TMP/kopie/spec" || return 64; }
  # Inputs outside rust/spec that a builder reads, each copied as it stands (a file, or a folder with all it holds); a missing
  # one is red (cp fails), never skipped. paket/ubuntu-26.04-x64/node-mindest.txt: the minimum
  # versions of Node: bau-faelle.py of paket writes the file into its cases nodemindest-*, and the values stand only in the
  # product file (contract paket, "Mindestfassung von Node"; Zug 44 on 12.12.2026 was red without it in the copy).
  # crates/modellweg/src: bau-faelle.mjs of modellweg reads every .rs file in it and holds the code lists against the codes
  # the sources write, so a copy without the folder cannot be checked.
  # paket/ubuntu-26.04-x64/firmenvorgabe.json: bau-faelle.py of regelebenen and of modellwahl hold the release of models of the
  # package template against their cases (contract regelebenen 15.25, modellwahl 13.1).
  local vt_ein
  for vt_ein in paket/ubuntu-26.04-x64/node-mindest.txt paket/ubuntu-26.04-x64/firmenvorgabe.json crates/modellweg/src; do
    mkdir -p "$VT_TMP/kopie/rust/${vt_ein%/*}" && cp -R "$root/rust/$vt_ein" "$VT_TMP/kopie/rust/$vt_ein" || {
      echo "gates.sh: vertraege: input of a builder missing: rust/$vt_ein. Red, not skipped." >&2
      rm -rf -- "$VT_TMP"
      return 64
    }
  done
  local kopie="$VT_TMP/kopie"
  # Checkers first (all of them), then the rebuilds.
  for d in "$spec"/*/; do
    v="$(basename "$d")"
    if grund="$(vertraege_ausnahme "$v")"; then
      echo "vertraege: $v excluded, not run: $grund"; naus=$((naus + 1)); continue
    fi
    [ -f "$d/pruefen.py" ] || continue
    nmal=$((nmal + 1))
    vertraege_schritt pruefen "$v" "$kopie" uv run --offline --no-project --with "jsonschema==$VERTRAEGE_JSONSCHEMA" python -I -B "rust/spec/$v/pruefen.py" || true
  done
  for d in "$spec"/*/; do
    v="$(basename "$d")"
    vertraege_ausnahme "$v" > /dev/null && continue
    if [ -f "$d/bau-faelle.mjs" ] && [ ! -d "$root/spec/protokoll" ]; then
      echo "vertraege: $v RED: $root/spec/protokoll is missing, the builder imports it (archive rust and spec together)"
      VT_ROT="$VT_ROT bau:$v"; nbau=$((nbau + 1)); continue
    fi
    if [ -f "$d/bau-faelle.mjs" ] && ! command -v node > /dev/null 2>&1; then
      echo "gates.sh: vertraege: node not found in PATH; $v/bau-faelle.mjs needs it. Red, not skipped." >&2
      VT_ROT="$VT_ROT bau:$v"; nbau=$((nbau + 1)); continue
    fi
    if [ -f "$d/bau-faelle.mjs" ] && grep -q -e '--pruefen' "$d/bau-faelle.mjs"; then
      nbau=$((nbau + 1))
      vertraege_schritt bau-pruefen "$v" "$kopie" node "rust/spec/$v/bau-faelle.mjs" --pruefen || true
    elif [ -f "$d/bau-faelle.mjs" ] || [ -f "$d/bau-faelle.py" ] || [ -f "$d/faelle_bauen.py" ]; then
      nbau=$((nbau + 1))
      if [ -f "$d/bau-faelle.py" ]; then
        vertraege_schritt bau "$v" "$kopie" python3 -I -B "rust/spec/$v/bau-faelle.py" || true
      elif [ -f "$d/bau-faelle.mjs" ]; then
        vertraege_schritt bau "$v" "$kopie" node "rust/spec/$v/bau-faelle.mjs" || true
      else
        vertraege_schritt bau "$v" "$kopie/rust/spec/$v" python3 -I -B faelle_bauen.py || true
      fi
      vertraege_schritt neubau-diff "$v" "$VT_TMP" diff -r -q -x __pycache__ "$spec/$v" "$kopie/rust/spec/$v" || true
      # The next builder starts from the original again.
      rm -rf -- "${kopie:?}/rust/spec/$v"
      cp -R "$d" "$kopie/rust/spec/$v" || return 64
    fi
    if [ -f "$d/katalog-pruefen.py" ] && [ -f "$d/katalog.json" ]; then
      nbau=$((nbau + 1))
      vertraege_schritt katalog "$v" "$VT_TMP" python3 -I -B "$d/katalog-pruefen.py" "$d/katalog.json" --wurzel "$root" || true
    fi
    if [ -f "$d/gegenprobe.sh" ]; then
      nbau=$((nbau + 1))
      vertraege_schritt gegenprobe "$v" "$VT_TMP" bash "$d/gegenprobe.sh" || true
    fi
  done
  # Second step: the unit tests of the runner, in the work tree (they read paths outside spec/), checked unchanged.
  vertraege_laeufer "$spec" || true
  # Third step: the tests of the page and of the recorder, in the work tree, before the overall diff (it sees their writes in spec/).
  vertraege_einzeln "$root/rust" || true
  # Fourth step: a fresh wasm build of the browser view equals the checked-in output (not on macOS, see vertraege_ansicht).
  vertraege_ansicht "$root" || true
  # A builder that wrote outside its own folder shows here.
  vertraege_schritt gesamt-diff rust/spec "$VT_TMP" diff -r -q -x __pycache__ "$spec" "$kopie/rust/spec" || true
  if [ -d "$root/spec" ]; then
    vertraege_schritt gesamt-diff spec "$VT_TMP" diff -r -q -x __pycache__ "$root/spec" "$kopie/spec" || true
  fi
  rm -rf -- "$VT_TMP"
  if [ -z "$VT_ROT" ]; then
    echo "gates.sh: vertraege green: $nmal checkers, $nbau rebuilds or checks, $naus not run (named above), runner tests: $LT_ZAHLEN, page and recorder tests: $VE_ZAHLEN, view build: $AN_ZAHLEN, $((SECONDS - t0)) s"
    return 0
  fi
  echo "gates.sh: vertraege RED:$VT_ROT ($((SECONDS - t0)) s)" >&2
  # A tool of the view build is missing: exit 127, as for the other missing tools of the gates.
  [ "$AN_127" -eq 1 ] && return 127
  return 1
}

# ---- vertraege, second step: the unit tests of the runner ------------------------------------------------
# Each file rust/spec/vorfuehrung/laeufer/test_*.py runs on its own, `python3 -I -B -m unittest discover -v -s .
# -p <file>`, VERTRAEGE_LAEUFER_JOBS (4) files side by side (xargs -P). The tests read files outside spec/ (paket/,
# seite/, crates/), so they run in the work tree, not in the copy; a checksum list of the runner folder before and
# after must be equal (a test that writes there is red). Nothing is inherited: `env -i` with PATH, HOME, TMPDIR and
# the locale only, and each file gets its own HOME and TMPDIR.
#   PATH    a fresh bin/ with links to the python3 and the node found in the caller's PATH, then /usr/bin:/bin
#           (fixed). The mock-ups start `#!/usr/bin/env python3`; test_sitzung_klick drives Playwright with node.
#           openssl, sh and bash must be found in /usr/bin:/bin.
#   HOME    a fresh folder per file, mode 0700; no test sees the caller's home. The exception are two links, made only
#           when the caller has them: the Playwright package named by browser.playwright_pfad of konfig.attrappe.json
#           (a path below ~) and the browser cache of Playwright (PLAYWRIGHT_BROWSERS_PATH of the caller, else macOS
#           ~/Library/Caches/ms-playwright, Linux ~/.cache/ms-playwright), at the place Playwright looks in the fresh
#           home. test_sitzung_klick passes only PATH, HOME and TMPDIR on, so a variable would not reach the browser.
#           Without them that test is red.
#   TMPDIR  a fresh folder per file below /tmp with a short path (/tmp/wbl.XXXXXX/<n>/t): the mock-ups bind Unix
#           sockets below it, and sun_path holds about 104 bytes (macOS); drehbuch.py refuses a work folder deeper
#           than 60 characters.
# A trap removes the scratch folder. No python3, node, openssl, sh or bash is red with a reason, never skipped. One
# line per file and a sum; a skipped test (unittest skip) is counted and printed with its reason. A file without the
# line `Ran N tests`, with N = 0, with a summary that is not OK or with an exit code not 0 is red, and so is the step.
# Tests that only mean something on Linux skip on macOS and are counted there.
# mutationsprobe.py is not part of this step: it runs the whole script once per built-in fault (about 50 runs,
# minutes in all); it is run by hand, as the runner README says.
VERTRAEGE_LAEUFER="vorfuehrung/laeufer"
VERTRAEGE_LAEUFER_JOBS=4
# The longest files start first (peer, 26.11.2026: 124, 60, 57 and 52 s of about 550 s in all); a name that is no
# longer there is ignored, every other file follows in name order.
VERTRAEGE_LAEUFER_ZUERST="test_positivkontrollen.py test_sitzung_grund.py test_diagnose_ende.py test_sitzung_klick.py"
LT_ZAHLEN="not run"

# Time mode of S1 (28.11.2026): WB_LAEUFER_ZEIT of the caller, only "ruhig" (the default, the hard limit grenzen.start_s)
# or "tor" (S1 against the mock-up without a verdict on seconds; the limit is measured in a quiet run, runner README).
# It is the one variable passed through `env -i`; test_sitzung_klick hands it on as `drehbuch.py --zeit`. Any other value
# is red. Without it the gate measures strictly, as before.
# One file, called by xargs: <scratch> <runner folder> <PATH> <time mode> <n> <file>. Writes <scratch>/<n>.log and
# <scratch>/<n>.rc ("<exit code> <seconds>"); always exits 0, so xargs runs every file.
LT_EINZEL='
tmp="$1"; dir="$2"; fest="$3"; zeit="$4"; n="$5"; datei="$6"; w="$tmp/$n"
if ! mkdir -m 700 "$w" "$w/t" || ! cp -R -P "$tmp/h" "$w/h" || ! chmod 700 "$w/h"; then
  echo "64 0" > "$tmp/$n.rc"; exit 0
fi
t0=$(date +%s); rc=0
( cd "$dir" && env -i PATH="$fest" HOME="$w/h" TMPDIR="$w/t" LANG=C.UTF-8 LC_ALL=C.UTF-8 WB_LAEUFER_ZEIT="$zeit" \
    python3 -I -B -m unittest discover -v -s . -p "$datei" ) > "$tmp/$n.log" 2>&1 || rc=$?
echo "$rc $(( $(date +%s) - t0 ))" > "$tmp/$n.rc"
exit 0
'

vertraege_laeufer_summe() {
  find "$1" -name __pycache__ -prune -o -type f -exec cksum {} + | LC_ALL=C sort
}

vertraege_laeufer() {
  local spec="$1" dir fest t0=$SECONDS rc=0 log werkzeug pfad ran zeile skips pw rel cache
  local f b n frc fs ok nfiles=0 nrot=0 sran=0 sskip=0 liste="" vorn=""
  local zeit="${WB_LAEUFER_ZEIT:-ruhig}"
  dir="$spec/$VERTRAEGE_LAEUFER"
  LT_ZAHLEN="RED"
  if [ ! -d "$dir" ]; then
    echo "vertraege: laeufer RED: $dir not found"; VT_ROT="$VT_ROT laeufer:fehlt"; return 1
  fi
  case "$zeit" in
    ruhig) echo "vertraege: laeufer time mode ruhig (S1 with the hard limit grenzen.start_s)" ;;
    tor) echo "vertraege: laeufer time mode tor (S1 without a verdict on seconds; the limit needs the quiet run)" ;;
    *) echo "vertraege: laeufer RED: WB_LAEUFER_ZEIT knows only ruhig or tor"; VT_ROT="$VT_ROT laeufer:zeit"; return 64 ;;
  esac
  LT_TMP="$(mktemp -d /tmp/wbl.XXXXXX)" || { VT_ROT="$VT_ROT laeufer:mktemp"; return 64; }
  case "$LT_TMP" in /tmp/wbl.??????) ;; *) echo "vertraege: laeufer RED: unexpected scratch folder $LT_TMP"; VT_ROT="$VT_ROT laeufer:mktemp"; return 64 ;; esac
  trap 'rm -rf -- "$LT_TMP"' EXIT
  trap 'rm -rf -- "$LT_TMP"; exit 130' INT TERM HUP
  mkdir -m 700 "$LT_TMP/h" "$LT_TMP/bin" || { VT_ROT="$VT_ROT laeufer:mktemp"; rm -rf -- "$LT_TMP"; return 64; }
  fest="$LT_TMP/bin:/usr/bin:/bin"
  for werkzeug in python3 node; do
    pfad="$(command -v "$werkzeug" 2> /dev/null)" || pfad=""
    # The link goes to the interpreter itself, not to a version-manager shim (mise, asdf) in front of it: under env -i
    # with a fresh HOME a shim reads its configuration again and, below the caller's home, can take a config file there
    # for an untrusted project file and refuse every start (peer, 22.12.2026). The interpreter names its own path.
    case "$pfad" in
      /*)
        case "$werkzeug" in
          python3) echt="$("$pfad" -I -B -c 'import sys; print(sys.executable)' 2> /dev/null < /dev/null)" || echt="" ;;
          node) echt="$("$pfad" -p 'process.execPath' 2> /dev/null < /dev/null)" || echt="" ;;
        esac
        case "$echt" in
          /*) if [ -x "$echt" ] && [ "$echt" != "$pfad" ]; then
                echo "vertraege: laeufer: $werkzeug $echt (named by $pfad)"; pfad="$echt"
              fi ;;
        esac ;;
    esac
    case "$pfad" in
      /*) ln -s "$pfad" "$LT_TMP/bin/$werkzeug" ;;
      *) echo "vertraege: laeufer RED: $werkzeug not found in PATH (as a file path). Red, not skipped."
         VT_ROT="$VT_ROT laeufer:$werkzeug"; rm -rf -- "$LT_TMP"; return 127 ;;
    esac
  done
  for werkzeug in openssl sh bash; do
    if ! PATH="$fest" command -v "$werkzeug" > /dev/null 2>&1; then
      echo "vertraege: laeufer RED: $werkzeug not found in the fixed PATH $fest. Red, not skipped."
      VT_ROT="$VT_ROT laeufer:$werkzeug"; rm -rf -- "$LT_TMP"; return 127
    fi
  done
  # The template of each HOME: the Playwright package below ~ as a link, the browsers from the caller's cache.
  pw="$(python3 -I -B -c 'import json, sys; print(json.load(open(sys.argv[1]))["browser"]["playwright_pfad"])' "$dir/konfig.attrappe.json" 2> /dev/null)" || pw=""
  case "$pw" in
    "~/"*)
      rel="${pw#\~/}"
      if [ -n "${HOME:-}" ] && [ -d "$HOME/$rel" ]; then
        mkdir -p "$LT_TMP/h/$(dirname "$rel")" && ln -s "$HOME/$rel" "$LT_TMP/h/$rel"
      fi ;;
  esac
  case "$(uname -s)" in
    Darwin) rel="Library/Caches/ms-playwright" ;;
    *) rel=".cache/ms-playwright" ;;
  esac
  cache="${PLAYWRIGHT_BROWSERS_PATH:-}"
  if [ -z "$cache" ] && [ -n "${HOME:-}" ]; then
    case "$(uname -s)" in
      Darwin) cache="$HOME/$rel" ;;
      *) cache="${XDG_CACHE_HOME:-$HOME/.cache}/ms-playwright" ;;
    esac
  fi
  if [ -n "$cache" ] && [ -d "$cache" ]; then
    mkdir -p "$LT_TMP/h/$(dirname "$rel")" && ln -s "$cache" "$LT_TMP/h/$rel"
  fi
  # The files, numbered in name order (LC_ALL=C); the queue starts with VERTRAEGE_LAEUFER_ZUERST.
  n=0
  for f in "$dir"/test_*.py; do
    [ -f "$f" ] || continue
    n=$((n + 1)); b="$(basename "$f")"
    case " $VERTRAEGE_LAEUFER_ZUERST " in
      *" $b "*) vorn="$vorn $n $b" ;;
      *) liste="$liste $n $b" ;;
    esac
  done
  liste="$vorn$liste"
  nfiles=$n
  if [ "$nfiles" -eq 0 ]; then
    echo "vertraege: laeufer RED: no file test_*.py in $dir"; VT_ROT="$VT_ROT laeufer:leer"; rm -rf -- "$LT_TMP"; trap - EXIT INT TERM HUP; return 1
  fi
  vertraege_laeufer_summe "$dir" > "$LT_TMP/vorher"
  # shellcheck disable=SC2086 # $liste is "<n> <file> ..." without blanks inside a field
  printf '%s\n' $liste | xargs -n 2 -P "$VERTRAEGE_LAEUFER_JOBS" bash -c "$LT_EINZEL" _ "$LT_TMP" "$dir" "$fest" "$zeit" || rc=$?
  if [ "$rc" -ne 0 ]; then
    echo "vertraege: laeufer: xargs ended with exit $rc"
  fi
  vertraege_laeufer_summe "$dir" > "$LT_TMP/nachher"
  n=0
  for f in "$dir"/test_*.py; do
    [ -f "$f" ] || continue
    n=$((n + 1)); f="$(basename "$f")"; log="$LT_TMP/$n.log"
    frc=1; fs="?"
    [ -f "$LT_TMP/$n.rc" ] && read -r frc fs < "$LT_TMP/$n.rc"
    ran=""; zeile=""; skips=0
    if [ -f "$log" ]; then
      ran="$(sed -n 's/^Ran \([0-9][0-9]*\) tests\{0,1\} in .*/\1/p' "$log" | tail -n 1)"
      zeile="$(grep -E '^(OK|FAILED)( \(.*\))?$' "$log" | tail -n 1)"
      skips="$(grep -c -E '\.\.\. skipped ' "$log")"
      grep -E '\.\.\. skipped ' "$log" | sed "s/^/vertraege: laeufer skipped: $f: /"
    fi
    ok=0
    if [ -n "$ran" ] && [ "$ran" -gt 0 ] && [ "$frc" = 0 ]; then
      case "$zeile" in OK|OK\ \(*) ok=1 ;; esac
    fi
    if [ "$ok" -eq 1 ]; then
      echo "vertraege: laeufer $f ok: $ran run, $skips skipped ($fs s)"
    else
      nrot=$((nrot + 1))
      echo "vertraege: laeufer $f RED exit $frc: ${ran:-no line Ran} run, $skips skipped, ${zeile:-no summary line} ($fs s)"
      if [ -f "$log" ]; then
        # The report blocks of unittest (each failing test with its traceback), then the last lines.
        awk '/^==========/ { an = 1 } /^Ran [0-9]+ tests? in / { an = 0 } an' "$log" | head -n 120 | sed 's/^/    | /'
        tail -n 5 "$log" | sed 's/^/    | /'
      else
        echo "    | no output of this file"
      fi
    fi
    sran=$((sran + ${ran:-0})); sskip=$((sskip + skips))
  done
  if ! cmp -s "$LT_TMP/vorher" "$LT_TMP/nachher"; then
    echo "vertraege: laeufer: the runner folder changed during the tests:"
    diff "$LT_TMP/vorher" "$LT_TMP/nachher" | head -n 20 | sed 's/^/    | /'
    nrot=$((nrot + 1))
  fi
  [ "$rc" -ne 0 ] && nrot=$((nrot + 1))
  LT_ZAHLEN="$sran run, $sskip skipped in $nfiles files"
  rm -rf -- "$LT_TMP"
  trap - EXIT INT TERM HUP
  if [ "$nrot" -eq 0 ]; then
    echo "vertraege: laeufer ok: $LT_ZAHLEN, $VERTRAEGE_LAEUFER_JOBS side by side ($((SECONDS - t0)) s)"
    return 0
  fi
  echo "vertraege: laeufer RED: $nrot red ($LT_ZAHLEN, $((SECONDS - t0)) s)"
  VT_ROT="$VT_ROT laeufer"
  return 1
}

# ---- vertraege, third step: the tests of the page and of the recorder (decision of the orchestrator, 02.12.2026) ------------------
# Four runs in the work tree (the tests read crates/ and spec/), with the caller's PATH and TMPDIR set to the scratch folder of the gate:
#   seite/test/lauf.sh                                      `sh lauf.sh`, the five node tests of the page (html, inflate, gleichheit,
#                                                           buendel, start); no npm package, no network
#   spec/vorfuehrung/aufnahme/test_aufnahme_merkmale.py     `python3 -I -B <file>`, standard library only
#   spec/vorfuehrung/aufnahme/test_aufnahme_urteil.py       the same
#   tools/test_lints_abgleich.py                            the same; the copied lints of the crates it names (KOPIE_PFLICHT) equal
#                                                           [workspace.lints] but `unsafe_code = "deny"`, and the files a contract
#                                                           names carry `#![forbid(unsafe_code)]` (FORBID_PFLICHT); a difference
#                                                           is red with crate, entry, value in the crate and in the workspace
#                                                           (decision of the orchestrator, 02.12.2026; alt: not in the gate). The
#                                                           log lines keep the words "page and recorder tests".
# No node is red with its own line, never skipped (python3 is checked at the start of the gate). A missing file is red. A Python file
# is red unless it exits 0 with a line `Ran N tests`, N > 0; skipped tests are printed. The folder seite/ is checked unchanged with a
# checksum list before and after; writes below spec/ show in the overall diff that follows.
VERTRAEGE_EINZELN="seite/test/lauf.sh spec/vorfuehrung/aufnahme/test_aufnahme_merkmale.py spec/vorfuehrung/aufnahme/test_aufnahme_urteil.py"
VERTRAEGE_EINZELN="$VERTRAEGE_EINZELN tools/test_lints_abgleich.py"
VE_ZAHLEN="not run"

vertraege_einzeln() {
  local rust="$1" f t0=$SECONDS nrot=0 nok=0 ran mitnode=1
  VE_ZAHLEN="RED"
  if command -v node > /dev/null 2>&1; then :; else
    mitnode=0
    echo "vertraege: test seite/test/lauf.sh RED: node not found in PATH; the five tests of the page need it. Red, not skipped."
    VT_ROT="$VT_ROT test:node"; nrot=$((nrot + 1))
  fi
  for f in $VERTRAEGE_EINZELN; do
    if [ ! -f "$rust/$f" ]; then
      echo "vertraege: test $f RED: the file is missing"
      VT_ROT="$VT_ROT test:$f"; nrot=$((nrot + 1)); continue
    fi
    case "$f" in
      *.sh)
        [ "$mitnode" -eq 1 ] || continue
        if [ -d "$rust/seite" ]; then vertraege_laeufer_summe "$rust/seite" > "$VT_TMP/seite.vorher"; else : > "$VT_TMP/seite.vorher"; fi
        if vertraege_schritt test "$f" "$rust/$(dirname "$f")" env TMPDIR="$VT_TMP" sh "$(basename "$f")"; then nok=$((nok + 1)); else nrot=$((nrot + 1)); fi
        if [ -d "$rust/seite" ]; then vertraege_laeufer_summe "$rust/seite" > "$VT_TMP/seite.nachher"; else : > "$VT_TMP/seite.nachher"; fi
        if ! cmp -s "$VT_TMP/seite.vorher" "$VT_TMP/seite.nachher"; then
          echo "vertraege: test $f RED: the folder seite/ changed during the tests:"
          diff "$VT_TMP/seite.vorher" "$VT_TMP/seite.nachher" | head -n 20 | sed 's/^/    | /'
          VT_ROT="$VT_ROT test:seite-geaendert"; nrot=$((nrot + 1))
        fi ;;
      *)
        if vertraege_schritt test "$f" "$rust/$(dirname "$f")" env TMPDIR="$VT_TMP" python3 -I -B "$(basename "$f")"; then
          ran="$(sed -n 's/^Ran \([0-9][0-9]*\) tests\{0,1\} in .*/\1/p' "$VT_TMP/schritt.log" | tail -n 1)"
          grep -E '^OK \(.*skipped=' "$VT_TMP/schritt.log" | sed "s|^|vertraege: test $f: |"
          if [ -n "$ran" ] && [ "$ran" -gt 0 ]; then
            nok=$((nok + 1))
          else
            echo "vertraege: test $f RED: no line 'Ran N tests' with N > 0"
            VT_ROT="$VT_ROT test:$f"; nrot=$((nrot + 1))
          fi
        else
          nrot=$((nrot + 1))
        fi ;;
    esac
  done
  if [ "$nrot" -eq 0 ]; then
    VE_ZAHLEN="$nok files ok"
    echo "vertraege: page and recorder tests ok: $VE_ZAHLEN ($((SECONDS - t0)) s)"
    return 0
  fi
  echo "vertraege: page and recorder tests RED: $nrot red, $nok ok ($((SECONDS - t0)) s)"
  return 1
}

# ---- vertraege, fourth step: the wasm build of the browser view equals the checked-in output (decision of the orchestrator, 02.12.2026) --
# `bash rust/ansicht/test/gleichheit.sh` from the root of the repository, TMPDIR in the scratch folder of the gate: it builds the view
# afresh into a throw-away folder (ansicht/bauen.sh --aus) and compares index.html, ansicht.js and ansicht_bg.wasm byte for byte with
# rust/ansicht/ausgabe/, and the fixed form; exit 0 equal, 1 different or form, else the exit of bauen.sh. bauen.sh takes its tools
# from the fixed tool folder. Before it, three checks, each with its own red line, never skipped: the target wasm32-unknown-unknown
# in the toolchain of the tool folder, wasm-bindgen of the version ANSICHT_WASM_BINDGEN (Cargo.lock must name the same) under
# wasm-bindgen-<version>/bin of the tool folder, and node in PATH. A missing tool makes the gate exit 127. The folder ansicht/ is
# checked unchanged with a checksum list before and after.
# Not on macOS while ANSICHT_GLEICHHEIT_MAC is aus: the target is not installed and checked there; the step prints one line
# "not run on this machine" and is not red. It runs on the Linux build host (the gates there) and on every other system.
# WB_ANSICHT_SYSTEM replaces `uname -s` only while WB_TESTUMGEBUNG=1 (test seam).
ANSICHT_WASM_BINDGEN="0.2.130"
ANSICHT_GLEICHHEIT_MAC="aus"
AN_ZAHLEN="not run"
AN_127=0

vertraege_ansicht() {
  local root="$1" t0=$SECONDS system ort chan found lock out wb nrot=0 rc=0
  AN_ZAHLEN="RED"
  system="$(uname -s)"
  if [ "${WB_TESTUMGEBUNG:-}" = "1" ] && [ -n "${WB_ANSICHT_SYSTEM:-}" ]; then system="$WB_ANSICHT_SYSTEM"; fi
  if [ "$system" = Darwin ] && [ "$ANSICHT_GLEICHHEIT_MAC" = aus ]; then
    AN_ZAHLEN="not run on this machine"
    echo "vertraege: ansicht gleichheit not run on this machine (Darwin): the target wasm32-unknown-unknown is not installed and checked here; it runs on the Linux build host"
    return 0
  fi
  if [ ! -f "$root/rust/ansicht/test/gleichheit.sh" ]; then
    echo "vertraege: ansicht gleichheit RED: rust/ansicht/test/gleichheit.sh is missing"
    VT_ROT="$VT_ROT ansicht:fehlt"; return 1
  fi
  # The tools, each with its own line; all three are checked before the step ends.
  ort="$(tools_default_ort)"
  chan="$(cd "$root/rust" && tools_channel)"
  found=""
  if out="$( (cd "$root/rust" && tools_item toolchain) 2>&1 )"; then
    for found in "$ort/rustup/toolchains/$chan"-*; do :; done
    if [ ! -d "$found/lib/rustlib/wasm32-unknown-unknown" ]; then
      echo "vertraege: ansicht gleichheit RED: the target wasm32-unknown-unknown is missing in $found/lib/rustlib (rustup target add wasm32-unknown-unknown with RUSTUP_HOME=$ort/rustup). Red, not skipped."
      nrot=$((nrot + 1))
    fi
  else
    echo "vertraege: ansicht gleichheit RED: the target wasm32-unknown-unknown cannot be checked, the toolchain of the tool folder is missing: $out. Red, not skipped."
    nrot=$((nrot + 1))
  fi
  wb="$ort/wasm-bindgen-$ANSICHT_WASM_BINDGEN/bin/wasm-bindgen"
  out="$("$wb" --version 2>&1 | head -n 1)" || out=""
  if [ "$out" != "wasm-bindgen $ANSICHT_WASM_BINDGEN" ]; then
    echo "vertraege: ansicht gleichheit RED: wasm-bindgen is not $ANSICHT_WASM_BINDGEN: $wb reports '${out:-nothing}' (cargo install --locked --root $ort/wasm-bindgen-$ANSICHT_WASM_BINDGEN wasm-bindgen-cli --version =$ANSICHT_WASM_BINDGEN). Red, not skipped."
    nrot=$((nrot + 1))
  fi
  command -v node > /dev/null 2>&1 || {
    echo "vertraege: ansicht gleichheit RED: node not found in PATH; ansicht/buendeln.mjs needs it. Red, not skipped."
    nrot=$((nrot + 1))
  }
  if [ "$nrot" -gt 0 ]; then
    VT_ROT="$VT_ROT ansicht:werkzeug"; AN_127=1; return 127
  fi
  lock="$(sed -n '/^name = "wasm-bindgen"$/{n;s/^version = "\(.*\)"$/\1/p;}' "$root/rust/Cargo.lock" 2> /dev/null)"
  if [ "$lock" != "$ANSICHT_WASM_BINDGEN" ]; then
    echo "vertraege: ansicht gleichheit RED: Cargo.lock names wasm-bindgen '${lock:-nothing}', the pin ANSICHT_WASM_BINDGEN is $ANSICHT_WASM_BINDGEN (change both together)"
    VT_ROT="$VT_ROT ansicht:pin"; return 1
  fi
  vertraege_laeufer_summe "$root/rust/ansicht" > "$VT_TMP/ansicht.vorher"
  vertraege_schritt ansicht gleichheit "$root" env TMPDIR="$VT_TMP" bash rust/ansicht/test/gleichheit.sh || rc=$?
  [ "$rc" -eq 127 ] && AN_127=1
  vertraege_laeufer_summe "$root/rust/ansicht" > "$VT_TMP/ansicht.nachher"
  if ! cmp -s "$VT_TMP/ansicht.vorher" "$VT_TMP/ansicht.nachher"; then
    echo "vertraege: ansicht gleichheit RED: the folder ansicht/ changed during the build:"
    diff "$VT_TMP/ansicht.vorher" "$VT_TMP/ansicht.nachher" | head -n 20 | sed 's/^/    | /'
    VT_ROT="$VT_ROT ansicht:geaendert"; [ "$rc" -ne 0 ] || rc=1
  fi
  [ "$rc" -eq 0 ] || return "$rc"
  AN_ZAHLEN="equal ($((SECONDS - t0)) s)"
  return 0
}

gate_vertraege() {
  ( export LC_ALL=C; vertraege_lauf )
}

# The checker of the delivered foreign files (contract rust/spec/paket, "Gelieferte Laufzeit Bun fuer pi (Windows)"), one run per
# platform whose positive list has a foreign source. The package build runs the same checker before it stages anything.
gate_paket() {
  local liste plattform n=0 rot=0 rc
  for liste in paket/*/lieferumfang.txt; do
    [ -f "$liste" ] || continue
    plattform="$(basename "$(dirname "$liste")")"
    rc=0
    awk '$0 !~ /^[[:space:]]*#/ && $3 ~ /^fremd(-ordner)?:/ { f = 1 } END { exit !f }' "$liste" || rc=$?
    if [ "$rc" -gt 1 ]; then
      echo "paket: $plattform RED: the positive list cannot be read (awk exit $rc)"
      rot=$((rot + 1))
    elif [ "$rc" -eq 0 ]; then
      n=$((n + 1))
      rc=0
      python3 -I -B paket/bau.py fremd --rust . --plattform "$plattform" || rc=$?
      if [ "$rc" -ne 0 ]; then
        echo "paket: $plattform RED (exit $rc)"
        rot=$((rot + 1))
      else
        echo "paket: $plattform ok"
      fi
    fi
  done
  if [ "$n" -eq 0 ] && [ "$rot" -eq 0 ]; then
    echo "paket: no platform has a foreign source in its positive list"
  fi
  # The exclusion list and the LocalDumps list of the Windows package against its positive list (contract rust/spec/paket, part B,
  # decisions of the orchestrator, 01.12.2026), whenever that positive list exists; a missing list file is red (fail closed).
  if [ -f paket/windows-x64/lieferumfang.txt ]; then
    rc=0
    python3 -I -B paket/bau.py lieferliste --rust . --plattform windows-x64 || rc=$?
    if [ "$rc" -ne 0 ]; then
      echo "paket: windows-x64 lieferliste RED (exit $rc)"
      rot=$((rot + 1))
    else
      echo "paket: windows-x64 lieferliste ok"
    fi
  fi
  # The unit tests of the package build, paket/test_bau.py (decision of the orchestrator, 02.12.2026): standard library only, no network,
  # scratch files in mktemp folders; a missing file or an exit other than 0 is red (fail closed). unittest prints the count of the
  # tests run and of the skipped ones. The tests of kreuzbau-crates.py call `cargo metadata --offline`: they get the cargo of the tool
  # folder (`need`), never one found in PATH; a missing toolchain is red, never skipped.
  if [ -f paket/test_bau.py ]; then
    rc=0
    need cargo || rc=$?
    if [ "$rc" -ne 0 ]; then
      echo "paket: test_bau.py RED: the toolchain of the tool folder is missing (exit $rc)"
      rot=$((rot + 1))
    else
      python3 -I -B paket/test_bau.py || rc=$?
      if [ "$rc" -ne 0 ]; then
        echo "paket: test_bau.py RED (exit $rc)"
        rot=$((rot + 1))
      else
        echo "paket: test_bau.py ok"
      fi
    fi
  else
    echo "paket: test_bau.py RED: the file is missing"
    rot=$((rot + 1))
  fi
  [ "$rot" -eq 0 ]
}

run_gate() {
  case "$1" in
    fmt) gate_fmt ;;
    clippy) gate_clippy ;;
    test) gate_test ;;
    licenses) gate_licenses ;;
    advisories) gate_advisories ;;
    advisories-streng) gate_advisories_streng ;;
    advisories-pin) gate_advisories_pin ;;
    notices) gate_notices ;;
    mutants) node_ordner_lauf gate_mutants run ;;
    vertraege) gate_vertraege ;;
    paket) gate_paket ;;
    mutants-plan) gate_mutants plan ;;
    mutants-list) gate_mutants list ;;
    mutants-muster) gate_mutants_muster ;;
    tools) gate_tools ;;
    *) echo "gates.sh: unknown gate '$1' (gates: $GATES all)" >&2; return 64 ;;
  esac
}

if [ "$#" -ne 1 ]; then
  echo "usage: $0 {$(echo "$GATES" | tr ' ' '|')|all}" >&2
  exit 64
fi

if [ "$1" != "all" ]; then
  run_gate "$1"
  exit $?
fi

summary=""
gelb=""
failed=0
for gate in $GATES; do
  echo "==> gate $gate"
  rc=0
  run_gate "$gate" || rc=$?
  if [ "$gate" = advisories ] && [ "$rc" -eq "$ADVISORIES_GELB" ]; then
    # Yellow is a report, never red: the exit code of `all` stays 0 because of it (decision of the orchestrator of the Werkbank, 04.12.2026).
    summary="${summary}gate $gate exit $rc (YELLOW: report, no gate is red)"$'\n'
    gelb="$gelb $gate"
    continue
  fi
  summary="${summary}gate $gate exit $rc"$'\n'
  [ "$rc" -eq 0 ] || failed=1
done
echo "==> summary"
printf '%s' "$summary"
[ -z "$gelb" ] || echo "yellow:$gelb"
exit "$failed"
