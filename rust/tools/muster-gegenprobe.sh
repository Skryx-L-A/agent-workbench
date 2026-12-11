#!/usr/bin/env bash
# muster-gegenprobe.sh -- counter-test of the count of the patterns in the mutation gate (gates.sh, mutants_muster_pruefen
# and mutants_listen_lesen): every pattern of the kind `re` of mutants/<crate>.liste, anchored by line and column or by
# function, must match exactly one mutant of `cargo mutants --list`, or the number <n> of a line `# treffer: <n> <reason>`
# directly above it. The real list of anmelden is green; the same list with a pattern of two mutants, of no mutant (by
# function and by line), or that cargo-mutants cannot read is red; an exception with the right number is green, one with
# another number, without a reason, with the number 1 or not directly above its entry is red.
#
#   muster-gegenprobe.sh        runs every case
#
# The lists come from a mktemp folder through the test seam of gates.sh (WB_TESTUMGEBUNG=1, WB_MUTANTS_LISTEN); the folder
# mutants/ is only read. The cases run in the real folder rust/, though: the green case of `./gates.sh mutants-list` empties
# target/mutants/bericht.tsv and writes target/mutants/<crate>/liste.txt there, as every green run of mutants-list does, so a
# report of an earlier run of the gate in this tree is lost. Two ways into the check: `./gates.sh mutants-muster` (every list of the folder) and
# `./gates.sh mutants-list`, the gate in the mode that lists the runs of the plan, which must stop before its first list when
# a pattern is red. Neither builds nor runs a mutant: cargo-mutants only lists (`--list`). WB_MUTANTS_BASIS is unset, so the
# plan holds every security crate.
#
# Cases (expected exit in brackets):
#   the real list of anmelden [0, every pattern matches 1 mutant]
#   plus a pattern by function of the two mutants `replace == with != in unix::lauf` [1, "matches 2 mutants", both named]
#   the gate in the mode list with that pattern [1, stops before the first list]
#   plus a pattern by function of no mutant [1, "matches 0 mutants"]
#   plus a pattern by line and column of no mutant (line 1) [1, "matches 0 mutants"]
#   plus a pattern that is no regular expression [1, "cannot be counted (fail closed)"]
#   the pattern of two mutants under `# treffer: 2 <reason>` [0]; under `# treffer: 3 <reason>` [1]; under `# treffer: 2`
#   without a reason [1]; under `# treffer: 1 <reason>` [1]; with an empty line between line and entry [1]
#   the gate in the mode list with the real list [0]
# Exit codes: 0 every case behaved as expected; 1 a case did not; 64 usage. Needs the tool folder of gates.sh.
# Runs on bash 3.2 (macOS) and current bash.

set -u
set -o pipefail

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)" || exit 64
RUST_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"
GATES="$RUST_DIR/gates.sh"
[ "$#" -eq 0 ] || { echo "usage: $0   (no arguments)" >&2; exit 64; }
[ -f "$RUST_DIR/mutants/anmelden.liste" ] || { echo "muster-gegenprobe: $RUST_DIR/mutants/anmelden.liste is missing" >&2; exit 64; }

TMP="$(mktemp -d "${TMPDIR:-/tmp}/muster-gegenprobe.XXXXXX")" || exit 64
case "$TMP" in */muster-gegenprobe.??????) ;; *) echo "muster-gegenprobe: unexpected scratch folder $TMP" >&2; exit 64 ;; esac
trap 'case "$TMP" in */muster-gegenprobe.??????) rm -rf -- "$TMP" ;; esac' EXIT INT TERM HUP
LISTEN="$TMP/listen"
mkdir -p "$LISTEN" || exit 64

ZWEI='erster re crates/anmelden/src/main.rs:[0-9]+:[0-9]+: replace == with != in unix::lauf$'
KEINER='erster re crates/anmelden/src/main.rs:[0-9]+:[0-9]+: replace == with != in unix::gibt_es_nicht$'
ZEILE_KEINER='erster re crates/anmelden/src/main.rs:1:1: replace == with != in unix::lauf$'
KAPUTT='gleichwertig re crates/anmelden/src/main.rs:[0-9]+:[0-9]+: replace ( with'
GRUND='both comparisons of the probe, case of the counter-test'

fail=0
pass=0
# liste [<line>...]: the folder of the lists holds the real list of anmelden, and the lines at its end when given.
liste() {
  cp "$RUST_DIR/mutants/anmelden.liste" "$LISTEN/anmelden.liste" || exit 64
  if [ "$#" -gt 0 ]; then printf '%s\n' "$@" >> "$LISTEN/anmelden.liste" || exit 64; fi
}
# zeilen: the number of lines of the list in the folder (the line of an entry added last).
zeilen() { wc -l < "$LISTEN/anmelden.liste" | tr -d ' '; }
# fall <name> <expected exit> <gate> <text>...: every text must be in the output.
fall() {
  local name="$1" want="$2" gate="$3" out rc text ok=1
  shift 3
  out="$(env -u WB_MUTANTS_BASIS WB_TESTUMGEBUNG=1 WB_MUTANTS_LISTEN="$LISTEN" bash "$GATES" "$gate" 2>&1)"
  rc=$?
  [ "$rc" = "$want" ] || ok=0
  for text in "$@"; do grep -Fq -- "$text" <<<"$out" || ok=0; done
  if [ "$ok" = 1 ]; then
    pass=$((pass + 1))
    echo "ok   $name: exit $rc"
  else
    fail=$((fail + 1))
    echo "FAIL $name: exit $rc (expected $want), output:"
    printf '%s\n' "$out" | tail -n 12 | sed 's/^/     /'
  fi
}
# fall_ohne <name> <expected exit> <gate> <text>: the text must not be in the output.
fall_ohne() {
  local name="$1" want="$2" gate="$3" text="$4" out rc
  out="$(env -u WB_MUTANTS_BASIS WB_TESTUMGEBUNG=1 WB_MUTANTS_LISTEN="$LISTEN" bash "$GATES" "$gate" 2>&1)"
  rc=$?
  if [ "$rc" = "$want" ] && ! grep -Fq -- "$text" <<<"$out"; then
    pass=$((pass + 1))
    echo "ok   $name: exit $rc, output has no '$text'"
  else
    fail=$((fail + 1))
    echo "FAIL $name: exit $rc (expected $want), output:"
    printf '%s\n' "$out" | tail -n 12 | sed 's/^/     /'
  fi
}

liste
fall "real list of anmelden is green" 0 mutants-muster \
  "anmelden.liste:10: the pattern matches 1 mutant: crates/anmelden/src/main.rs:" \
  "anmelden.liste:14: the pattern matches 1 mutant: crates/anmelden/src/main.rs:"
fall_ohne "real list of anmelden names no red pattern" 0 mutants-muster "not exactly one"

liste "$ZWEI"
fall "pattern of two mutants is red" 1 mutants-muster \
  "anmelden.liste:$(zeilen): the pattern matches 2 mutants, not exactly one" \
  "${ZWEI#erster re }" \
  "matched: crates/anmelden/src/main.rs:"
fall "gate in the mode list stops before its first list" 1 mutants-list \
  "the pattern matches 2 mutants" \
  "gates.sh: mutants: red: a pattern of a list does not match exactly one mutant"
fall_ohne "gate in the mode list lists nothing when red" 1 mutants-list "gates.sh: list: "

liste "$KEINER"
fall "pattern by function of no mutant is red" 1 mutants-muster "the pattern matches 0 mutants, not exactly one"

liste "$ZEILE_KEINER"
fall "pattern by line of no mutant is red" 1 mutants-muster \
  "anmelden.liste:$(zeilen): the pattern matches 0 mutants, not exactly one" "${ZEILE_KEINER#erster re }"

liste "$KAPUTT"
fall "pattern cargo-mutants cannot read is red" 1 mutants-muster "the pattern cannot be counted (fail closed)"

liste "# treffer: 2 $GRUND" "$ZWEI"
fall "exception with the right number is green" 0 mutants-muster \
  "anmelden.liste:$(zeilen): the pattern matches 2 mutants, as its line treffer says"

liste "# treffer: 3 $GRUND" "$ZWEI"
fall "exception with another number is red" 1 mutants-muster \
  "anmelden.liste:$(zeilen): the pattern matches 2 mutants, not the 3 of its line treffer" "matched: crates/anmelden/src/main.rs:"

liste "# treffer: 2" "$ZWEI"
fall "exception without a reason is red" 1 mutants-muster \
  "anmelden.liste:$(($(zeilen) - 1)): not '# treffer: <n> <reason>' with a number from 2 to 999999 and a reason"

liste "# treffer: 1 $GRUND" "$ZWEI"
fall "exception with the number 1 is red" 1 mutants-muster \
  "anmelden.liste:$(($(zeilen) - 1)): not '# treffer: <n> <reason>' with a number from 2 to 999999 and a reason"

liste "# treffer: 2 $GRUND" "" "$ZWEI"
fall "exception not directly above its entry is red" 1 mutants-muster \
  "anmelden.liste:$(($(zeilen) - 2)): the line treffer does not stand directly above an entry of the kind re"

liste
fall "gate in the mode list with the real list is green" 0 mutants-list \
  "anmelden.liste:10: the pattern matches 1 mutant" "gates.sh: list: anmelden "

echo "muster-gegenprobe: $pass ok, $fail failed"
[ "$fail" -eq 0 ]
