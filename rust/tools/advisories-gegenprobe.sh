#!/usr/bin/env bash
# advisories-gegenprobe.sh -- counter-test of the gate `./gates.sh advisories` (merge mode) and `./gates.sh advisories-streng`
# (delivery build and export): every mode must give the exit code and the line it promises for a good, a missing, an old and a
# tampered copy of the database, and for a forged database with a vulnerability, with an unmaintained notice, with an unsound
# advisory, and with none.
#
#   advisories-gegenprobe.sh        runs every case against a scratch tool folder
#
# Needs the real tool folder with a pinned copy (run tools/advisories-erneuern.sh first). It builds a scratch tool folder in a
# mktemp directory: links to the toolchain, the tools and the registry of the real folder (read only), a private copy of the
# database and of its pin, and for the forged cases a private database made of a few files in a git repository with its own pin.
# The cases change only that scratch folder; the real folder is only read. The gate runs through the test seam of gates.sh
# (WB_TESTUMGEBUNG=1, WB_RUST_WERKZEUGE_ORT). No network: cargo-deny runs with --offline.
#
# Cases (expected exit in brackets):
#   merge mode  `advisories`:        good copy, no finding [0]; vulnerability [10, YELLOW]; unmaintained only [0, listed];
#                                    unsound only [0, listed with a note]; copy missing [10, YELLOW]; copy old [10, YELLOW];
#                                    pin or content wrong [1]; `all` with a yellow gate [0, line "yellow:"]
#   delivery    `advisories-streng`: good copy, no finding [0]; vulnerability [1, RED]; unmaintained only [0, listed];
#                                    unsound only [1, RED], also of a transitive dependency (decision of the orchestrator,
#                                    08.12.2026; alt: [0, listed]);
#                                    copy missing [127]; copy old [1]; pin or content wrong [1]
#   exceptions in deny.toml: entries without reason or date are red [1]
# Exit codes: 0 every case behaved as expected; 1 a case did not; 64 usage; 127 the real folder or its pin is missing.
# Runs on bash 3.2 (macOS) and current bash.

set -u
set -o pipefail

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)" || exit 64
RUST_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"
GATES="$RUST_DIR/gates.sh"
[ "$#" -eq 0 ] || { echo "usage: $0   (no arguments)" >&2; exit 64; }

REAL="${HOME:-}/.local/share/wb-rust-werkzeuge"
[ -f "$REAL/cargo/advisory-dbs/pin" ] || { echo "advisories-gegenprobe: no pin in $REAL/cargo/advisory-dbs; run tools/advisories-erneuern.sh first" >&2; exit 127; }

TMP="$(mktemp -d "${TMPDIR:-/tmp}/advisories-gegenprobe.XXXXXX")" || exit 64
case "$TMP" in */advisories-gegenprobe.??????) ;; *) echo "advisories-gegenprobe: unexpected scratch folder $TMP" >&2; exit 64 ;; esac
trap 'case "$TMP" in */advisories-gegenprobe.??????) rm -rf -- "$TMP" ;; esac' EXIT INT TERM HUP

ORT="$TMP/ort"
mkdir -p "$ORT/cargo" || exit 64
ln -s "$REAL/rustup" "$ORT/rustup"
ln -s "$REAL/tools" "$ORT/tools"
ln -s "$REAL/cargo/bin" "$ORT/cargo/bin"
ln -s "$REAL/cargo/registry" "$ORT/cargo/registry"
DB="$ORT/cargo/advisory-dbs"

fail=0
pass=0
# frisch: a fresh private copy of the real database and its pin.
frisch() {
  [ -d "$DB" ] && rm -rf -- "$DB"
  cp -pR "$REAL/cargo/advisory-dbs" "$DB" || { echo "advisories-gegenprobe: cannot copy the database" >&2; exit 64; }
  rmdir "$DB/.erneuern.sperre" 2>/dev/null
  VERZ="$(sed -n 's/^verzeichnis=//p' "$DB/pin")"
}
# pin_setzen <key> <value>: replaces the line key=... in the private pin.
pin_setzen() {
  sed "s|^$1=.*|$1=$2|" "$DB/pin" > "$DB/pin.tmp" && mv -f "$DB/pin.tmp" "$DB/pin"
}

# ---- the forged database -----------------------------------------------------------------------------------------------
# Packages of Cargo.lock that the forged advisories name, and one that is not in it. One unsound advisory names a direct
# dependency of a workspace crate, the other one a crate that no workspace crate names (itoa, through serde_json): deny.toml
# reports unsound advisories with the scope "all", so both must block in the strict mode.
paket_aus_lock() {
  grep -q "^name = \"$1\"\$" "$RUST_DIR/Cargo.lock" || { echo "advisories-gegenprobe: package $1 is not in Cargo.lock" >&2; exit 64; }
}
P_VULN="serde"
P_WARTUNG="serde_json"
P_UNSOUND="serde_json"
P_UNSOUND_T="itoa"
P_FREMD="paket-das-nicht-im-lock-steht"
paket_aus_lock "$P_VULN"
paket_aus_lock "$P_WARTUNG"
paket_aus_lock "$P_UNSOUND_T"
# The transitive one must stay transitive: no Cargo.toml of the workspace names it.
if grep -l -E "^$P_UNSOUND_T( |\.|=)" "$RUST_DIR/Cargo.toml" "$RUST_DIR"/crates/*/Cargo.toml >/dev/null 2>&1; then
  echo "advisories-gegenprobe: $P_UNSOUND_T is a direct dependency now; choose another transitive package" >&2; exit 64
fi

# advisory_datei <path> <id> <package> <vuln|unmaintained|unsound>: one advisory in the format of the RustSec database.
advisory_datei() {
  local pfad="$1" id="$2" paket="$3" art="$4"
  mkdir -p "$(dirname "$pfad")" || exit 64
  {
    echo '```toml'
    echo '[advisory]'
    echo "id = \"$id\""
    echo "package = \"$paket\""
    echo 'date = "2026-12-01"'
    echo 'url = "https://example.invalid/advisory"'
    case "$art" in
      vuln) echo 'categories = ["denial-of-service"]' ;;
      unsound) echo 'informational = "unsound"' ;;
      *) echo 'informational = "unmaintained"' ;;
    esac
    echo
    echo '[versions]'
    if [ "$art" = vuln ]; then echo 'patched = [">= 9999.0.0"]'; else echo 'patched = []'; fi
    echo '```'
    echo
    echo "# Forged advisory for the counter-test ($art)"
    echo
    echo "Not a real advisory; it exists only in a scratch folder."
  } > "$pfad"
}
sha_stdin() { if command -v sha256sum >/dev/null 2>&1; then sha256sum | cut -d' ' -f1; else shasum -a 256 | cut -d' ' -f1; fi; }
sha_dateien() { if command -v sha256sum >/dev/null 2>&1; then xargs -0 sha256sum; else xargs -0 shasum -a 256; fi; }

# falsch <clean|vuln|unmaintained|both|unsound|unsound-transitiv>: replaces the copy by a forged database (a git repository with one commit and one
# advisory per wanted kind) with its own, correct pin, fetched now. The gate must accept it as a copy and judge its content.
falsch() {
  local art="$1" repo n sum commit zeit url
  repo="$DB/$VERZ"
  [ -d "$DB" ] && rm -rf -- "$DB"
  mkdir -p "$repo/crates" || exit 64
  url="$(sed -n 's/^url=//p' "$REAL/cargo/advisory-dbs/pin")"
  advisory_datei "$repo/crates/$P_FREMD/RUSTSEC-2099-0001.md" RUSTSEC-2099-0001 "$P_FREMD" vuln
  case "$art" in vuln | both) advisory_datei "$repo/crates/$P_VULN/RUSTSEC-2099-0002.md" RUSTSEC-2099-0002 "$P_VULN" vuln ;; esac
  case "$art" in unmaintained | both) advisory_datei "$repo/crates/$P_WARTUNG/RUSTSEC-2099-0003.md" RUSTSEC-2099-0003 "$P_WARTUNG" unmaintained ;; esac
  case "$art" in unsound) advisory_datei "$repo/crates/$P_UNSOUND/RUSTSEC-2099-0004.md" RUSTSEC-2099-0004 "$P_UNSOUND" unsound ;; esac
  case "$art" in unsound-transitiv) advisory_datei "$repo/crates/$P_UNSOUND_T/RUSTSEC-2099-0005.md" RUSTSEC-2099-0005 "$P_UNSOUND_T" unsound ;; esac
  git init -q "$repo" || exit 64
  git -C "$repo" remote add origin "$url" || exit 64
  git -C "$repo" add -A || exit 64
  GIT_AUTHOR_NAME=gegenprobe GIT_AUTHOR_EMAIL=gegenprobe@example.invalid GIT_COMMITTER_NAME=gegenprobe GIT_COMMITTER_EMAIL=gegenprobe@example.invalid \
    git -C "$repo" -c commit.gpgsign=false commit -q -m "forged database" || exit 64
  commit="$(git -C "$repo" rev-parse HEAD)"
  zeit="$(git -C "$repo" log -1 --format=%cI HEAD)"
  n="$(git -C "$repo" -c core.quotePath=false ls-files -z | tr -dc '\0' | wc -c | tr -d ' ')"
  sum="$(cd "$repo" && git -c core.quotePath=false ls-files -z | LC_ALL=C sort -z | sha_dateien | sha_stdin)"
  {
    echo "# forged pin of the counter-test"
    echo "url=$url"
    echo "verzeichnis=$VERZ"
    echo "commit=$commit"
    echo "commit_zeit=$zeit"
    echo "geholt=$(date +%s)"
    echo "dateien=$n"
    echo "sha256=$sum"
  } > "$DB/pin" || exit 64
}

# fall <name> <expected exit> <expected text in the output> <gate>: runs the gate against the private folder.
fall() {
  local name="$1" want="$2" text="$3" gate="$4" out rc
  out="$(WB_TESTUMGEBUNG=1 WB_RUST_WERKZEUGE_ORT="$ORT" bash "$GATES" "$gate" 2>&1)"
  rc=$?
  if [ "$rc" = "$want" ] && grep -Fq -- "$text" <<<"$out"; then
    pass=$((pass + 1))
    echo "ok   $name: exit $rc, output has '$text'"
  else
    fail=$((fail + 1))
    echo "FAIL $name: exit $rc (expected $want), output:"
    printf '%s\n' "$out" | tail -n 8 | sed 's/^/     /'
  fi
}
# fall_ohne <name> <expected exit> <text that must NOT be in the output> <gate>
fall_ohne() {
  local name="$1" want="$2" text="$3" gate="$4" out rc
  out="$(WB_TESTUMGEBUNG=1 WB_RUST_WERKZEUGE_ORT="$ORT" bash "$GATES" "$gate" 2>&1)"
  rc=$?
  if [ "$rc" = "$want" ] && ! grep -Fq -- "$text" <<<"$out"; then
    pass=$((pass + 1))
    echo "ok   $name: exit $rc, output has no '$text'"
  else
    fail=$((fail + 1))
    echo "FAIL $name: exit $rc (expected $want), output:"
    printf '%s\n' "$out" | tail -n 8 | sed 's/^/     /'
  fi
}

NOW="$(date +%s)"

echo "== the real copy (the report of this run: what stands in Cargo.lock today)"
frisch
for g in advisories advisories-streng; do
  out="$(WB_TESTUMGEBUNG=1 WB_RUST_WERKZEUGE_ORT="$ORT" bash "$GATES" "$g" 2>&1)"; rc=$?
  echo "-- $g: exit $rc"
  printf '%s\n' "$out" | grep -E '^advisories: ' | sed 's/^/   /'
  if [ "$rc" = 0 ]; then pass=$((pass + 1)); else fail=$((fail + 1)); echo "FAIL real copy, $g: exit $rc (expected 0 while no vulnerability is in Cargo.lock)"; fi
done

echo "== the pin and the copy"
frisch; fall "intact copy is green" 0 "copy ok" advisories-pin

frisch; rm -rf -- "$DB"
fall "merge: database folder missing is yellow" 10 "YELLOW (exit 10): the pinned database copy is missing" advisories
fall "delivery: database folder missing is red (127)" 127 "the pinned database copy is missing" advisories-streng

frisch; rm -f -- "$DB/pin"
fall "merge: pin missing is yellow" 10 "YELLOW (exit 10): the pinned database copy is missing" advisories
fall "delivery: pin missing is red (127)" 127 "the pinned database copy is missing" advisories-streng

frisch; pin_setzen geholt "$((NOW - 15 * 86400))"
fall "merge: copy older than 14 days is yellow" 10 "older than 14 days" advisories
fall "delivery: copy older than 14 days is red" 1 "the limit is 14 days" advisories-streng

frisch; pin_setzen geholt "$((NOW - 13 * 86400))"
fall "copy of 13 days is still accepted" 0 "fetched 13 days ago" advisories-pin

frisch; pin_setzen commit 0123456789abcdef0123456789abcdef01234567
fall "merge: wrong pin (commit) is red" 1 "the pin says 0123456789abcdef0123456789abcdef01234567" advisories
fall "delivery: wrong pin (commit) is red" 1 "tampered with" advisories-streng

frisch; pin_setzen sha256 0000000000000000000000000000000000000000000000000000000000000000
fall "merge: wrong pin (checksum) is red" 1 "differs from the pin" advisories
fall "delivery: wrong pin (checksum) is red" 1 "differs from the pin" advisories-streng

frisch; pin_setzen dateien 1
fall "merge: wrong pin (number of files) is red" 1 "differs from the pin" advisories

# The form of each pin value (the whole value, checked before any value is used); the intact copy above is the green side.
frisch; pin_setzen commit 0123456789abcdef0123456789abcdef0123456
fall "pin value in a wrong form (commit of 39 digits) is red" 1 "holds a value in a wrong form" advisories
frisch; pin_setzen commit 0123456789ABCDEF0123456789abcdef01234567
fall "pin value in a wrong form (commit in capitals) is red" 1 "holds a value in a wrong form" advisories
frisch; pin_setzen sha256 000000000000000000000000000000000000000000000000000000000000000
fall "pin value in a wrong form (checksum of 63 digits) is red" 1 "holds a value in a wrong form" advisories
frisch; pin_setzen geholt 17650000x
fall "pin value in a wrong form (time with a letter) is red" 1 "holds a value in a wrong form" advisories-streng
frisch; pin_setzen dateien 1234567
fall "pin value in a wrong form (seven digit number of files) is red" 1 "holds a value in a wrong form" advisories
frisch; pin_setzen verzeichnis advisory-db-0123456789abcdeg
fall "pin value in a wrong form (folder name) is red" 1 "holds a value in a wrong form" advisories

frisch; pin_setzen url https://example.invalid/advisory-db
fall "merge: wrong pin (other URL) is red" 1 "name https://github.com/rustsec/advisory-db only" advisories

frisch; pin_setzen commit_zeit 2020-01-01T00:00:00+00:00
fall "wrong pin: commit time" 1 "the commit time of the copy" advisories-pin

frisch; echo "x" >> "$DB/$VERZ/README.md"
fall "merge: a file of the copy changed is red" 1 "changed, untracked or ignored files" advisories

frisch; echo "x" > "$DB/$VERZ/crates/EXTRA.md"
fall "an untracked file in the copy" 1 "changed, untracked or ignored files" advisories-pin

frisch; cp -pR "$DB/$VERZ" "$DB/advisory-db-0123456789abcdef"
fall "two copies" 1 "holds 2 copies" advisories-pin

frisch; pin_setzen geholt "$((NOW + 7200))"
fall "pin dated in the future" 1 "dated in the future" advisories-pin

echo "== a forged database: what the two modes do with a finding"
falsch clean
fall "merge: no finding is green" 0 "advisories: green" advisories
fall "delivery: no finding is green" 0 "advisories: green" advisories-streng

falsch vuln
fall "merge: a vulnerability is yellow, not red" 10 "YELLOW (exit 10): a vulnerability is in Cargo.lock" advisories
fall "merge: the vulnerability is listed" 10 "advisories: vulnerability RUSTSEC-2099-0002 $P_VULN" advisories
fall "delivery: a vulnerability is red" 1 "RED (exit 1): a vulnerability or an unsound advisory is in Cargo.lock" advisories-streng
fall "delivery: the vulnerability is listed" 1 "advisories: vulnerability RUSTSEC-2099-0002 $P_VULN" advisories-streng
# `all` with the one gate advisories: yellow does not turn it red, and says so in one line.
out="$(WB_TESTUMGEBUNG=1 WB_RUST_WERKZEUGE_ORT="$ORT" WB_GATES_LISTE=advisories bash "$GATES" all 2>&1)"; rc=$?
if [ "$rc" = 0 ] && grep -Fq "gate advisories exit 10 (YELLOW" <<<"$out" && grep -Fq "yellow: advisories" <<<"$out"; then
  pass=$((pass + 1)); echo "ok   all: a yellow gate leaves the exit code 0 and names itself"
else
  fail=$((fail + 1)); echo "FAIL all with a yellow gate: exit $rc (expected 0), output:"; printf '%s\n' "$out" | tail -n 6 | sed 's/^/     /'
fi

falsch unmaintained
fall "merge: an unmaintained notice is only listed (green)" 0 "advisories: unmaintained RUSTSEC-2099-0003 $P_WARTUNG" advisories
fall "delivery: an unmaintained notice never blocks" 0 "advisories: unmaintained RUSTSEC-2099-0003 $P_WARTUNG" advisories-streng

falsch both
fall "merge: both kinds: yellow for the vulnerability" 10 "advisories: unmaintained RUSTSEC-2099-0003" advisories
fall "delivery: both kinds: red for the vulnerability" 1 "advisories: summary: 1 blocking, 1 report" advisories-streng

falsch unsound
fall "merge: an unsound advisory is only listed (green)" 0 "advisories: unsound RUSTSEC-2099-0004 $P_UNSOUND" advisories
fall "merge: an unsound advisory gets a note" 0 "advisories: note: 1 unsound advisory(ies)" advisories
fall_ohne "merge: an unsound advisory is not yellow" 0 "YELLOW" advisories
fall "delivery: an unsound advisory is red" 1 "RED (exit 1): a vulnerability or an unsound advisory is in Cargo.lock" advisories-streng
fall "delivery: the unsound advisory is listed and counted" 1 "advisories: summary: 1 blocking, 0 report" advisories-streng
fall "delivery: the unsound advisory is named" 1 "advisories: unsound RUSTSEC-2099-0004 $P_UNSOUND" advisories-streng

falsch unsound-transitiv
fall "merge: an unsound advisory of a transitive dependency is only listed" 0 "advisories: unsound RUSTSEC-2099-0005 $P_UNSOUND_T" advisories
fall "delivery: an unsound advisory of a transitive dependency is red" 1 "advisories: unsound RUSTSEC-2099-0005 $P_UNSOUND_T" advisories-streng

echo "== a forged database that is old or wrong"
falsch vuln; pin_setzen geholt "$((NOW - 15 * 86400))"
fall "merge: old copy with a vulnerability is yellow for the age, not checked" 10 "nothing was checked" advisories
fall "delivery: old copy is red" 1 "older than 14 days" advisories-streng

falsch vuln; echo "x" > "$DB/$VERZ/crates/EXTRA.md"
fall "delivery: forged copy with an extra file is red" 1 "tampered with" advisories-streng

echo "== exceptions in deny.toml: reason and date"
frisch
AUS="$TMP/ausnahmen.toml"
ausnahme_datei() {
  { echo "[advisories]"; echo "ignore = ["; echo "$1"; echo "]"; echo "[sources]"; } > "$AUS"
}
ausfall() {
  local name="$1" want="$2" eintrag="$3" out rc
  ausnahme_datei "$eintrag"
  out="$(WB_TESTUMGEBUNG=1 WB_ADVISORIES_DENY_TOML="$AUS" WB_RUST_WERKZEUGE_ORT="$ORT" bash "$GATES" advisories 2>&1)"; rc=$?
  if { [ "$want" = rot ] && [ "$rc" = 1 ] && grep -Fq "an exception in [advisories]" <<<"$out"; } \
    || { [ "$want" = gut ] && ! grep -Fq "an exception in [advisories]" <<<"$out"; }; then
    pass=$((pass + 1)); echo "ok   $name"
  else
    fail=$((fail + 1)); echo "FAIL $name: exit $rc, output:"; printf '%s\n' "$out" | tail -n 5 | sed 's/^/     /'
  fi
}
ausfall "exception with reason and date is accepted" gut '    { id = "RUSTSEC-2099-0002", reason = "04.12.2026: patched version breaks the build, removed with the next release" },'
ausfall "exception without a date is red" rot '    { id = "RUSTSEC-2099-0002", reason = "patched version breaks the build, removed later" },'
ausfall "exception without a reason is red" rot '    { id = "RUSTSEC-2099-0002" },'
ausfall "bare string exception is red" rot '    "RUSTSEC-2099-0002",'
ausfall "exception with a short reason is red" rot '    { id = "RUSTSEC-2099-0002", reason = "04.12.2026: ok" },'

echo "advisories-gegenprobe: $pass ok, $fail failed"
[ "$fail" -eq 0 ]
