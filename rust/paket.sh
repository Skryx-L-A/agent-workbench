#!/usr/bin/env bash
# paket.sh -- builds the package of the Rust workspace (contract rust/spec/paket, part A: the deb for Ubuntu 26.04).
#
#   ./paket.sh deb [--version <a.b.c>] [--ausgabe <folder>] [--geruest] [--schritt 1|2]
#
# The host is an Ubuntu 26.04 on x86_64 (the linked libraries must match the target; the deb is built where it will run).
# Steps (contract, "Der Befehl zum Bauen"): 1 tools, 2 cargo build (and the static build of the starter and the forwarder of the enclosure), 3 licence gate and bill of materials, 3a advisories check of the libraries (strict: a vulnerability, or a missing, old or tampered copy of the database, stops the build), 4 stage the tree and
# check the lists and the profiles, 5 control file, 6 manifest, 7 dpkg-deb, 7a group of each setgid file, 7b gate on the deb, 8 checksum.
# `--geruest` builds the skeleton: it holds the programs that exist on this branch, names the missing ones in the report
# `werkbank_<version>_amd64.bericht.json` and is a test build (`bau: test`); a skeleton is never for the company laptop.
# Without `--geruest` a missing source stops the build (exit 65).
# `--schritt` picks the form of the package (contract, part A2, "Schritt I und Schritt II"): 2 (default) builds step II with the
# setgid role program and preinst for wb-halter and the role groups; 1 builds step I for comparison and the way back. The value goes
# to `bau.py stufen` and `bau.py deb-tor`; any other value ends with exit 2 before any build step.
#
# Result in --ausgabe (default target/paket-ausgabe, below the ignored build folder):
#   werkbank_<version>_amd64.deb, .deb.sha256, .manifest.json, .stueckliste.tsv, .bericht.json
#   (with --geruest the version in every name is <a.b.c>~geruest, as in the control file)
# Exit codes: 0 built and checked; 2 a value of --schritt other than 1 or 2; 64 usage error; 65 the package violates the contract (a `paket.*` code on stderr);
# 70 build error; 127 a tool is missing or has another version than pinned.

set -u
# The modes of the package do not depend on the umask of the builder: the build runs under 022 and `paket/bau.py` sets and checks
# the mode of every entry (contract, stage 9 of the check of the lists).
umask 022

HERE="$(cd "$(dirname "$0")" && pwd)" || exit 64
cd "$HERE" || exit 64

usage() {
  echo "usage: ./paket.sh deb [--version <a.b.c>] [--ausgabe <folder>] [--geruest] [--schritt 1|2]" >&2
  exit 64
}
schritt_fehler() {
  echo "paket.sh: --schritt takes 1 or 2" >&2
  exit 2
}

[ "${1:-}" = "deb" ] || usage
shift
VERSION="0.1.0"
AUSGABE="$HERE/target/paket-ausgabe"
GERUEST=0
SCHRITT=2
while [ $# -gt 0 ]; do
  case "$1" in
    --version) [ $# -ge 2 ] || usage; VERSION="$2"; shift 2 ;;
    --ausgabe) [ $# -ge 2 ] || usage; AUSGABE="$2"; shift 2 ;;
    --geruest) GERUEST=1; shift ;;
    --schritt) [ $# -ge 2 ] || schritt_fehler; SCHRITT="$2"; shift 2 ;;
    *) usage ;;
  esac
done
case "$SCHRITT" in
  1 | 2) ;;
  *) schritt_fehler ;;
esac
case "$VERSION" in
  *[!0-9.]* | "" | .* | *. | *..*) usage ;;
esac
case "$AUSGABE" in /*) ;; *) AUSGABE="$PWD/$AUSGABE" ;; esac

START=$(date +%s)
STUFE="$HERE/target/paket-stufe"
TARGET="x86_64-unknown-linux-gnu"
BINDIR="$HERE/target/$TARGET/release"

# ---- step 1: tools --------------------------------------------------------------------------------------------------
mkdir -p "$HERE/target" || exit 70
./gates.sh tools > "$HERE/target/paket-werkzeuge.txt" 2>&1
rc=$?
if [ "$rc" -ne 0 ]; then
  echo "paket.sh: the tool folder is not complete (gates.sh tools exit $rc); see README.md, section Tools" >&2
  exit 127
fi
for t in python3 dpkg-deb dpkg-shlibdeps sha256sum; do
  command -v "$t" >/dev/null 2>&1 || { echo "paket.sh: $t is missing (packages python3, dpkg, dpkg-dev, coreutils)" >&2; exit 127; }
done
[ "$(uname -m)" = "x86_64" ] || { echo "paket.sh: the host is not x86_64" >&2; exit 127; }

# The gates run with the tools of the fixed folder; the build uses the same folder and the same toolchain.
ORT="${HOME}/.local/share/wb-rust-werkzeuge"
if [ "${WB_TESTUMGEBUNG:-}" = "1" ] && [ -n "${WB_RUST_WERKZEUGE_ORT:-}" ]; then ORT="$WB_RUST_WERKZEUGE_ORT"; fi
unset RUSTUP_TOOLCHAIN CARGO RUSTC RUSTDOC RUSTFMT RUSTC_WRAPPER RUSTC_WORKSPACE_WRAPPER CARGO_INSTALL_ROOT CARGO_BUILD_RUSTC
export RUSTUP_HOME="$ORT/rustup" CARGO_HOME="$ORT/cargo" RUSTUP_AUTO_INSTALL=0
PATH="$ORT/cargo/bin:$ORT/tools/bin:$PATH"
export PATH

# ---- step 2: build --------------------------------------------------------------------------------------------------
# No feature of the workspace is switched on: neither `attrappe` nor `pruefbau` (the seams of the tests) nor a feature that starts with `test`.
CRATES="$(python3 -I paket/bau.py crates --rust "$HERE")"
rc=$?
[ "$rc" -eq 0 ] && [ -n "$CRATES" ] || { echo "paket.sh: no crate to build (rc $rc)" >&2; exit 70; }
# shellcheck disable=SC2086
cargo build --release --locked --target "$TARGET" $CRATES
rc=$?
[ "$rc" -eq 0 ] || { echo "paket.sh: cargo build failed (exit $rc)" >&2; exit 70; }

# The programs of referenz.STATISCH (the fixed starter, einschluss-weiter) are linked static (contract, "Statischer Bau"): a second
# build with `-C target-feature=+crt-static` in its own target folder, so the dynamic build above stays as it is.
STATISCH="$(python3 -I paket/bau.py statisch --rust "$HERE")"
rc=$?
[ "$rc" -eq 0 ] || { echo "paket.sh: the list of static programs failed (rc $rc)" >&2; exit 70; }
BINDIR_STATISCH="$HERE/target/statisch/$TARGET/release"
if [ -n "$STATISCH" ]; then
  # shellcheck disable=SC2086
  RUSTFLAGS="-C target-feature=+crt-static" cargo build --release --locked --target "$TARGET" --target-dir "$HERE/target/statisch" $STATISCH
  rc=$?
  [ "$rc" -eq 0 ] || { echo "paket.sh: the static cargo build failed (exit $rc)" >&2; exit 70; }
fi

# ---- step 3: licences and bill of materials ---------------------------------------------------------------------------
./gates.sh licenses
rc=$?
[ "$rc" -eq 0 ] || exit "$rc"

# ---- step 3a: known vulnerabilities of the libraries ------------------------------------------------------------------
# A vulnerability in Cargo.lock stops the build, and so does a missing, old or tampered copy of the RustSec database: nothing is
# delivered that was not checked (decision of the orchestrator of the Werkbank, 04.12.2026; alt: no check of the advisories in the
# build). Unmaintained notices and yanked packages are listed and never stop it. The merge only reports the same finding.
./gates.sh advisories-streng
rc=$?
[ "$rc" -eq 0 ] || { echo "paket.sh: the advisories check is red (exit $rc); no package is built" >&2; exit "$rc"; }

# ---- steps 4 to 6: stage, check lists, profiles, bill of materials, control file and manifest ---------------------------
mkdir -p "$AUSGABE" || exit 70
OPT=""
[ "$GERUEST" -eq 1 ] && OPT="--geruest"
# shellcheck disable=SC2086
python3 -I paket/bau.py stufen --rust "$HERE" --bindir "$BINDIR" --bindir-statisch "$BINDIR_STATISCH" --stufe "$STUFE" --ausgabe "$AUSGABE" --version "$VERSION" --schritt "$SCHRITT" $OPT \
  > "$AUSGABE/bau-bericht.json"
rc=$?
[ "$rc" -eq 0 ] || exit "$rc"

# ---- step 7: dpkg-deb -------------------------------------------------------------------------------------------------
# The file name follows the version of the control file: a skeleton build is `werkbank_<a.b.c>~geruest_amd64.deb`.
DEBVERSION="$(python3 -I paket/bau.py version --version "$VERSION" $OPT)" || exit 70
DEB="werkbank_${DEBVERSION}_amd64.deb"
dpkg-deb --build --root-owner-group "$STUFE" "$AUSGABE/$DEB"
rc=$?
[ "$rc" -eq 0 ] || { echo "paket.sh: dpkg-deb failed (exit $rc)" >&2; exit 70; }
# step 7a: --root-owner-group writes root/root and drops the group of a setgid file (contract, "Die setgid-Liste"). bau.py writes
# owner root, the group of the setgid list, its fixed gid and 2755 into the header of each setgid file of the staged tree; without
# such a file the deb stays as dpkg-deb wrote it.
python3 -I paket/bau.py deb-setgid --rust "$HERE" --stufe "$STUFE" --deb "$AUSGABE/$DEB"
rc=$?
[ "$rc" -eq 0 ] || exit "$rc"
# step 7b: the gate after dpkg-deb reads the finished deb: every other entry is root/root, setgid only as the list says.
python3 -I paket/bau.py deb-tor --rust "$HERE" --deb "$AUSGABE/$DEB" --schritt "$SCHRITT" >&2
rc=$?
[ "$rc" -eq 0 ] || exit "$rc"

# ---- step 8: checksum -------------------------------------------------------------------------------------------------
(cd "$AUSGABE" && sha256sum "$DEB" > "$DEB.sha256")
rc=$?
[ "$rc" -eq 0 ] || { echo "paket.sh: sha256sum failed (exit $rc)" >&2; exit 70; }
rm -f "$AUSGABE/bau-bericht.json"

echo "$AUSGABE/$DEB"
echo "paket.sh: built in $(( $(date +%s) - START )) s" >&2
exit 0
