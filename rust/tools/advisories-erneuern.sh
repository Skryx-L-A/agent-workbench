#!/usr/bin/env bash
# advisories-erneuern.sh -- renews the pinned copy of the RustSec advisory database that `./gates.sh advisories` checks.
#
#   advisories-erneuern.sh        fetches the database once with network, checks it, writes the pin
#   advisories-erneuern.sh --nur-pin   no fetch: checks the copy that lies there and writes the pin for it (a copy that was
#                                 advanced by `cargo deny fetch db` without a new pin; the gate is red until the pin fits)
#
# This is the only place that fetches the database; the gate never does. The script runs outside the gate, by hand or
# under a board slot, and needs network for the fetch only. It has no time limit of its own: the caller sets one.
#
# What it does, in this order:
#   1. `./gates.sh tools` must be green: the tool folder, the toolchain and cargo-deny in the pinned version.
#   2. `cargo deny --config deny.toml fetch db` fetches https://github.com/rustsec/advisory-db into
#      <tool folder>/cargo/advisory-dbs (the db-path of deny.toml; cargo-deny names the subfolder itself and keeps a
#      shallow clone, about 8 MB). Only the one URL of deny.toml is fetched.
#   3. It checks the result: exactly one folder advisory-db-*, origin is the URL of deny.toml, git finds no broken
#      object, no changed, untracked or ignored file, at least MIN_ADVISORIES advisory files, and the newest commit is
#      not older than the limit of the gate (a frozen mirror would otherwise be pinned as fresh).
#   4. It writes `<tool folder>/cargo/advisory-dbs/pin` (commit, commit time, time of the fetch, number of files and
#      a SHA-256 over every tracked file), then runs `./gates.sh advisories-pin`, which recomputes everything with the
#      code of the gate. The script ends green only when the gate accepts the pin.
# A failure between step 2 and step 4 leaves a copy that no longer matches the old pin: the gate is red until this
# script has run through (fail closed). Nothing outside <tool folder>/cargo/advisory-dbs is written.
#
# Tool folder: ~/.local/share/wb-rust-werkzeuge; WB_RUST_WERKZEUGE_ORT replaces it only while WB_TESTUMGEBUNG=1,
# like in gates.sh. On a second machine (the build host) run the script there with network, or copy the folder
# advisory-dbs (copy and pin together, with `cp -pR`) from the Mac; the gate there checks the same pin.
# Exit codes: 0 pin written and accepted; 1 failure; 64 usage error; 127 tools missing.
# Runs on bash 3.2 (macOS) and current bash.

set -u
set -o pipefail

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)" || exit 64
RUST_DIR="$(cd "$SCRIPT_DIR/.." && pwd)" || exit 64
GATES="$RUST_DIR/gates.sh"
MIN_ADVISORIES=500

die() { echo "advisories-erneuern: $*" >&2; exit 1; }

NUR_PIN=0
case "${1:-}" in
  "") [ "$#" -eq 0 ] ;;
  --nur-pin) NUR_PIN=1; [ "$#" -eq 1 ] ;;
  *) false ;;
esac || { echo "usage: $0 [--nur-pin]" >&2; exit 64; }
[ "$(id -u)" -ne 0 ] || die "do not run as root"
[ -f "$GATES" ] && [ -f "$RUST_DIR/deny.toml" ] || die "gates.sh or deny.toml not found below $RUST_DIR"

if [ "${WB_TESTUMGEBUNG:-}" = "1" ] && [ -n "${WB_RUST_WERKZEUGE_ORT:-}" ]; then
  ORT="$WB_RUST_WERKZEUGE_ORT"
else
  ORT="${HOME:-}/.local/share/wb-rust-werkzeuge"
fi
case "$ORT" in /*) ;; *) die "the tool folder '$ORT' is not an absolute path (HOME not set?)" ;; esac
[ -d "$ORT" ] || { echo "advisories-erneuern: tool folder $ORT not found; install it first (tools/werkzeuge-installieren.sh)" >&2; exit 127; }

URL="$(sed -n 's/^db-urls = \["\(https:\/\/[^"]*\)"\]$/\1/p' "$RUST_DIR/deny.toml")"
[ -n "$URL" ] || die "deny.toml names no single db-urls entry"
FRIST="$(sed -n 's/^ADVISORIES_FRIST_TAGE=\([0-9][0-9]*\)$/\1/p' "$GATES")"
[ -n "$FRIST" ] || die "gates.sh names no ADVISORIES_FRIST_TAGE"

unset RUSTUP_TOOLCHAIN CARGO RUSTC RUSTDOC RUSTFMT RUSTC_WRAPPER RUSTC_WORKSPACE_WRAPPER CARGO_INSTALL_ROOT CARGO_BUILD_RUSTC
export RUSTUP_HOME="$ORT/rustup" CARGO_HOME="$ORT/cargo" RUSTUP_AUTO_INSTALL=0
PATH="$ORT/cargo/bin:$ORT/tools/bin:$PATH"
export PATH

echo "advisories-erneuern: step 1: ./gates.sh tools"
bash "$GATES" tools || { echo "advisories-erneuern: the tool check is red; no fetch" >&2; exit 127; }

DIR="$CARGO_HOME/advisory-dbs"
mkdir -p "$DIR" || die "cannot create $DIR"
SPERRE="$DIR/.erneuern.sperre"
mkdir "$SPERRE" 2>/dev/null || die "another run holds $SPERRE (remove the folder only when no run is active)"
trap 'rmdir "$SPERRE" 2>/dev/null' EXIT INT TERM HUP

alt=""
[ -f "$DIR/pin" ] && alt="$(sed -n 's/^commit=//p' "$DIR/pin" | head -n 1)"

if [ "$NUR_PIN" = 1 ]; then
  echo "advisories-erneuern: step 2: no fetch (--nur-pin), the copy that lies in $DIR is checked and pinned"
else
  echo "advisories-erneuern: step 2: cargo deny fetch db ($URL)"
  ( cd "$RUST_DIR" && cargo deny --config "$RUST_DIR/deny.toml" fetch db ) || die "cargo deny fetch db failed; the old pin does not match the copy any more if the fetch stopped half way, run this script again"
fi

n="$(find "$DIR" -mindepth 1 -maxdepth 1 -name 'advisory-db-*' | wc -l | tr -d ' ')"
[ "$n" = 1 ] || die "$DIR holds $n folders advisory-db-*, exactly one is expected; look at them and remove the wrong ones by hand"
REPO="$(find "$DIR" -mindepth 1 -maxdepth 1 -name 'advisory-db-*')"
VERZ="$(basename "$REPO")"

echo "advisories-erneuern: step 3: checks of $VERZ"
origin="$(git -C "$REPO" remote get-url origin 2>/dev/null)" || die "the copy has no remote origin"
[ "$(printf '%s' "$origin" | tr 'A-Z' 'a-z')" = "$URL" ] || die "origin of the copy is '$origin', deny.toml names $URL"
git -C "$REPO" fsck --connectivity-only --no-dangling >/dev/null 2>&1 || die "git fsck finds a broken object in $REPO"
[ -z "$(git -C "$REPO" status --porcelain --ignored 2>&1)" ] || die "the copy has changed, untracked or ignored files (git status --porcelain --ignored)"
COMMIT="$(git -C "$REPO" rev-parse HEAD)" || die "no HEAD in $REPO"
ZEIT="$(git -C "$REPO" log -1 --format=%cI HEAD)" || die "no commit time"
EPOCH="$(git -C "$REPO" log -1 --format=%ct HEAD)" || die "no commit time"
JETZT="$(date +%s)"
GEHOLT="$JETZT"
if [ "$NUR_PIN" = 1 ]; then
  # The time of the fetch is the time of FETCH_HEAD in the copy, never "now": the pin must not make an old copy look fresh.
  [ -f "$REPO/.git/FETCH_HEAD" ] || die "--nur-pin: the copy has no .git/FETCH_HEAD, the time of its fetch is unknown; fetch it with network (without --nur-pin)"
  GEHOLT="$(python3 -I -c 'import os, sys; print(int(os.path.getmtime(sys.argv[1])))' "$REPO/.git/FETCH_HEAD")" || die "cannot read the time of FETCH_HEAD"
  [ "$GEHOLT" -le $((JETZT + 3600)) ] || die "--nur-pin: FETCH_HEAD lies in the future"
  [ $((JETZT - GEHOLT)) -le $((FRIST * 86400)) ] || die "--nur-pin: the copy was fetched more than $FRIST days ago, fetch it with network (without --nur-pin)"
fi
[ $((JETZT - EPOCH)) -le $((FRIST * 86400)) ] || die "the newest commit of the database ($ZEIT) is older than $FRIST days; the source is not current, no pin written"
[ "$EPOCH" -le $((JETZT + 3600)) ] || die "the newest commit ($ZEIT) lies in the future, no pin written"
ADV="$(git -C "$REPO" ls-files 'crates/*.md' | wc -l | tr -d ' ')"
[ "$ADV" -ge "$MIN_ADVISORIES" ] || die "only $ADV advisory files below crates/, at least $MIN_ADVISORIES expected; no pin written"

# The same computation as advisories_baum_summe in gates.sh; the gate recomputes it right below.
if command -v sha256sum >/dev/null 2>&1; then
  DATEIEN="$(cd "$REPO" && git -c core.quotePath=false ls-files -z | LC_ALL=C sort -z | xargs -0 sha256sum | sha256sum | cut -d' ' -f1)" || die "checksum failed"
else
  DATEIEN="$(cd "$REPO" && git -c core.quotePath=false ls-files -z | LC_ALL=C sort -z | xargs -0 shasum -a 256 | shasum -a 256 | cut -d' ' -f1)" || die "checksum failed"
fi
ANZAHL="$(git -C "$REPO" -c core.quotePath=false ls-files -z | tr -dc '\0' | wc -c | tr -d ' ')"
[ -n "$DATEIEN" ] && [ "$ANZAHL" -gt 0 ] || die "no files to pin"

echo "advisories-erneuern: step 4: write the pin"
{
  echo "# Pin of the advisory database copy; written by tools/advisories-erneuern.sh, never edit by hand."
  echo "# ./gates.sh advisories is red when the copy beside this file differs from it or is older than $FRIST days."
  echo "url=$URL"
  echo "verzeichnis=$VERZ"
  echo "commit=$COMMIT"
  echo "commit_zeit=$ZEIT"
  echo "geholt=$GEHOLT"
  echo "dateien=$ANZAHL"
  echo "sha256=$DATEIEN"
} > "$DIR/pin.neu" || die "cannot write $DIR/pin.neu"
mv -f "$DIR/pin.neu" "$DIR/pin" || die "cannot move the pin into place"

echo "advisories-erneuern: commit ${alt:-none} (old pin) -> $COMMIT (new pin), $ADV advisories, $ANZAHL files"
bash "$GATES" advisories-pin || die "the gate does not accept the new pin"
echo "advisories-erneuern: done; the pin lives in $DIR/pin"
