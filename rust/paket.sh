#!/usr/bin/env bash
# paket.sh -- builds the package of the Rust workspace (contract rust/spec/paket, part A: the deb for Ubuntu 26.04).
#
#   ./paket.sh deb [--version <a.b.c>] [--ausgabe <folder>] [--geruest] [--schritt 1|2] [--unsigniert]
#   ./paket.sh signieren --ausgabe <folder>
#   ./paket.sh windows [--version <a.b.c>] [--ausgabe <folder>] [--unsigniert]
#
# `windows` has its own block below (function windows_bau); the rest of this header is about the deb.
#
# The host is an Ubuntu 26.04 on x86_64 (the linked libraries must match the target; the deb is built where it will run).
# Steps (contract, "Der Befehl zum Bauen"): 1 tools, 2 cargo build (and the static build of the starter and the forwarder of the enclosure), 3 licence gate and bill of materials, 3a advisories check of the libraries (strict: a vulnerability, or a missing, old or tampered copy of the database, stops the build), 4 stage the tree and
# check the lists and the profiles, 5 control file, 6 manifest, 7 dpkg-deb, 7a group of each setgid file, 7b gate on the deb, 8 checksum,
# 9 SHA256SUMS and its detached signature SHA256SUMS.sig (contract, "Pruefsumme und Signatur", layer 1).
# Signing: the gpg folder that holds the signing key comes from the configuration of the build host, never from the repository:
# the variable WB_DEB_SIGNATUR, else the first line of ${XDG_CONFIG_HOME:-$HOME/.config}/werkbank-bau/deb-signatur. The key must be
# the one of paket/signatur/werkbank-signatur.asc; its fingerprint goes to the build log. Without a configured key the build stops
# with exit 70 before any build step; `--unsigniert` builds a development deb `werkbank_<version>_amd64-unsigniert.deb` without
# SHA256SUMS and signature, never a delivery. `signieren` signs such a folder later on a host that holds the key: it checks the
# .sha256 of the unsigned deb, drops `-unsigniert` from the name and writes steps 8 and 9.
# `--geruest` builds the skeleton: it holds the programs that exist on this branch, names the missing ones in the report
# `werkbank_<version>_amd64.bericht.json` and is a test build (`bau: test`); a skeleton is never for the company laptop.
# Without `--geruest` a missing source stops the build (exit 65).
# `--schritt` picks the form of the package (contract, part A2, "Schritt I und Schritt II"): 1 (default) builds step I with the
# holder as a user unit (part A); 2 builds step II with the setgid role program and preinst for wb-halter and the role groups. Step I
# stays the default until part A2 is built and measured in full, so that no half step II package comes out. The value goes to
# `bau.py stufen` and `bau.py deb-tor`; any other value ends with exit 2 before any build step.
#
# Result in --ausgabe (default target/paket-ausgabe, below the ignored build folder):
#   werkbank_<version>_amd64.deb, .deb.sha256, .manifest.json, .stueckliste.tsv, .bericht.json, SHA256SUMS, SHA256SUMS.sig and
#   werkbank-signatur.asc (with --unsigniert: werkbank_<version>_amd64-unsigniert.deb and its .sha256, no SHA256SUMS and no signature)
#   (with --geruest the version in every name is <a.b.c>~geruest, as in the control file)
# Exit codes: 0 built and checked; 2 a value of --schritt other than 1 or 2; 64 usage error; 65 the package violates the contract (a `paket.*` code on stderr);
# 70 build error, no configured signing key without --unsigniert, or the signature does not verify; 127 a tool is missing or has
# another version than pinned.

set -u
# The modes of the package do not depend on the umask of the builder: the build runs under 022 and `paket/bau.py` sets and checks
# the mode of every entry (contract, stage 9 of the check of the lists).
umask 022

HERE="$(cd "$(dirname "$0")" && pwd)" || exit 64
cd "$HERE" || exit 64

usage() {
  echo "usage: ./paket.sh deb [--version <a.b.c>] [--ausgabe <folder>] [--geruest] [--schritt 1|2] [--unsigniert]" >&2
  echo "       ./paket.sh signieren --ausgabe <folder>" >&2
  echo "       ./paket.sh windows [--version <a.b.c>] [--ausgabe <folder>] [--unsigniert]" >&2
  exit 64
}
schritt_fehler() {
  echo "paket.sh: --schritt takes 1 or 2" >&2
  exit 2
}

# ---- signing (step 9) --------------------------------------------------------------------------------------------------
# Only `gpg --homedir <folder> --list-keys` and `--detach-sign` touch the folder of the key; nothing reads, copies or exports it.
SIG_ASC="$HERE/paket/signatur/werkbank-signatur.asc"
SIG_KONF="${XDG_CONFIG_HOME:-${HOME:-/nonexistent}/.config}/werkbank-bau/deb-signatur"
PRUEF=""
aufraeumen() {
  if [ -n "$PRUEF" ] && [ -d "$PRUEF" ]; then
    gpgconf --homedir "$PRUEF/g" --kill all >/dev/null 2>&1
    rm -rf "$PRUEF"
  fi
}
trap aufraeumen EXIT

# Sets GNUPG and FPR, or ends with 70 (no key) or 127 (no gpg).
signatur_vorbereiten() {
  for t in gpg gpgv gpgconf sha256sum; do
    command -v "$t" >/dev/null 2>&1 || { echo "paket.sh: $t is missing (packages gpg, gpgv, coreutils)" >&2; exit 127; }
  done
  GNUPG="${WB_DEB_SIGNATUR:-}"
  if [ -z "$GNUPG" ] && [ -f "$SIG_KONF" ]; then GNUPG="$(head -n 1 "$SIG_KONF")"; fi
  if [ -z "$GNUPG" ] || [ ! -d "$GNUPG" ]; then
    echo "paket.sh: no signing key is configured (WB_DEB_SIGNATUR or $SIG_KONF names the gpg folder of the build host); a development build takes --unsigniert" >&2
    exit 70
  fi
  PRUEF="$(mktemp -d)" || exit 70
  mkdir -m 700 "$PRUEF/g" || exit 70
  [ "$(gpg --homedir "$PRUEF/g" --batch --with-colons --show-keys "$SIG_ASC" 2>/dev/null | grep -c '^pub:')" = "1" ] || {
    echo "paket.sh: $SIG_ASC does not hold exactly one public key" >&2; exit 70; }
  FPR="$(gpg --homedir "$PRUEF/g" --batch --with-colons --show-keys "$SIG_ASC" 2>/dev/null | awk -F: '$1 == "fpr" { print $10; exit }')"
  case "$FPR" in
    [0-9A-F][0-9A-F][0-9A-F][0-9A-F]*) ;;
    *) echo "paket.sh: no fingerprint in $SIG_ASC" >&2; exit 70 ;;
  esac
  gpg --homedir "$PRUEF/g" --batch --dearmor --output "$PRUEF/schluessel.gpg" "$SIG_ASC" 2>/dev/null || { echo "paket.sh: gpg --dearmor failed" >&2; exit 70; }
  gpg --homedir "$GNUPG" --batch --no-tty --with-colons --list-keys "$FPR" >/dev/null 2>&1 || {
    echo "paket.sh: the configured gpg folder does not hold the key $FPR of paket/signatur/werkbank-signatur.asc" >&2; exit 70; }
  echo "paket.sh: signing key $FPR" >&2
}

# Step 9 in folder $1 for the files werkbank_$2_amd64*: SHA256SUMS, SHA256SUMS.sig, the public key beside them; then gpgv against
# the key of the repository and sha256sum -c. Any failure ends with 70.
signatur_schreiben() {
  (
    cd "$1" || exit 70
    rm -f SHA256SUMS SHA256SUMS.sig werkbank-signatur.asc
    set -- werkbank_"$2"_amd64*
    [ -f "$1" ] || { echo "paket.sh: no file of the delivery for SHA256SUMS" >&2; exit 70; }
    LC_ALL=C sha256sum -- "$@" > SHA256SUMS || { echo "paket.sh: sha256sum for SHA256SUMS failed" >&2; exit 70; }
    gpg --homedir "$GNUPG" --batch --no-tty --yes --local-user "$FPR!" --output SHA256SUMS.sig --detach-sign SHA256SUMS || {
      echo "paket.sh: gpg --detach-sign failed" >&2; rm -f SHA256SUMS.sig; exit 70; }
    gpgv --homedir "$PRUEF/g" --keyring "$PRUEF/schluessel.gpg" SHA256SUMS.sig SHA256SUMS >&2 || {
      echo "paket.sh: gpgv does not verify SHA256SUMS.sig against paket/signatur/werkbank-signatur.asc" >&2; rm -f SHA256SUMS.sig; exit 70; }
    sha256sum -c --quiet SHA256SUMS >&2 || { echo "paket.sh: sha256sum -c SHA256SUMS is red" >&2; rm -f SHA256SUMS.sig; exit 70; }
    cp "$SIG_ASC" werkbank-signatur.asc || exit 70
  ) || exit 70
  echo "paket.sh: signed SHA256SUMS with $FPR" >&2
}

ZIEL="${1:-}"
case "$ZIEL" in deb | signieren | windows) ;; *) usage ;; esac
shift
VERSION="0.1.0"
AUSGABE="$HERE/target/paket-ausgabe"
GERUEST=0
SCHRITT=1
UNSIGNIERT=0
AUSGABE_GESETZT=0
while [ $# -gt 0 ]; do
  case "$1" in
    --version) [ "$ZIEL" != signieren ] && [ $# -ge 2 ] || usage; VERSION="$2"; shift 2 ;;
    --ausgabe) [ $# -ge 2 ] || usage; AUSGABE="$2"; AUSGABE_GESETZT=1; shift 2 ;;
    --geruest) [ "$ZIEL" = deb ] || usage; GERUEST=1; shift ;;
    --schritt) [ "$ZIEL" = deb ] || usage; [ $# -ge 2 ] || schritt_fehler; SCHRITT="$2"; shift 2 ;;
    --unsigniert) [ "$ZIEL" != signieren ] || usage; UNSIGNIERT=1; shift ;;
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

# ---- paket.sh signieren: step 9 for a folder of an unsigned build ------------------------------------------------------------
if [ "$ZIEL" = signieren ]; then
  [ "$AUSGABE_GESETZT" -eq 1 ] && [ -d "$AUSGABE" ] || usage
  signatur_vorbereiten
  set -- "$AUSGABE"/werkbank_*_amd64-unsigniert.deb
  [ $# -eq 1 ] && [ -f "$1" ] && [ ! -L "$1" ] || { echo "paket.mehrdeutig: the folder must hold exactly one werkbank_<version>_amd64-unsigniert.deb" >&2; exit 65; }
  ALT="$(basename "$1")"
  DEBVERSION="${ALT#werkbank_}"
  DEBVERSION="${DEBVERSION%_amd64-unsigniert.deb}"
  DEB="werkbank_${DEBVERSION}_amd64.deb"
  (cd "$AUSGABE" && sha256sum -c --quiet "$ALT.sha256" >&2) || { echo "paket.pruefsumme: $ALT does not match $ALT.sha256" >&2; exit 65; }
  [ ! -e "$AUSGABE/$DEB" ] || { echo "paket.mehrdeutig: $DEB exists already" >&2; exit 65; }
  mv "$AUSGABE/$ALT" "$AUSGABE/$DEB" || exit 70
  rm -f "$AUSGABE/$ALT.sha256"
  (cd "$AUSGABE" && sha256sum "$DEB" > "$DEB.sha256") || { echo "paket.sh: sha256sum failed" >&2; exit 70; }
  signatur_schreiben "$AUSGABE" "$DEBVERSION"
  echo "$AUSGABE/$DEB"
  exit 0
fi

# ---- paket.sh windows: the Linux part of the Windows package (contract, "Paketbau (Windows)") -----------------------------------
# Steps 1 to 6 run here: tools, the cross build of the programs (msvc with cargo-xwin, gnu for the programs of PROGRAMM_ZIELE), the
# check of the lists, licences and advisories, the staged tree with manifest.json and the bill of materials, the check of the C runtime
# of every program and of its static imports, and a trial run of `bau.py wxs` (no WiX). The MSI (step 7, WiX 5 runs only on Windows)
# and its signature (step 8, signtool) run on the Windows package builder with `bau.py msi`, `bau.py msi-tor` and signtool.
# Result in --ausgabe: the folder wb-<version>-windows-x64-stufe (the staged tree, manifest.json inside) and wb-ordner.exe (the static
# program of the table Binary, for `bau.py msi --ordnerprogramm`). Standard output: the path of the staged tree.
# Signing: without --unsigniert the key of the Windows build host must be configured: the variable WB_WIN_SIGNATUR, else the first line
# of ${XDG_CONFIG_HOME:-$HOME/.config}/werkbank-bau/windows-signatur names a file or folder that exists. The key is never read here
# (signtool reads it on the builder); without it the build stops with exit 70 before any build step.
# The foreign files (Bun, ripgrep and their licence texts) come from the store of the build host: the variable WB_WIN_FREMD, else the
# first line of ${XDG_CONFIG_HOME:-$HOME/.config}/werkbank-bau/windows-fremd names the folder; without it step 4 ends with exit 65.
# The tool folder of cargo-xwin is ~/.local/share/wb-xwin (paket/xwin-einrichten.sh builds it, with network); the build only checks it
# (`pruefen`) and runs with XWIN_CACHE_DIR in it and a proxy on a closed local address, so cargo-xwin never loads anything.
# Exit codes: 0 staged and checked; 64 usage error; 65 the package violates the contract (a `paket.*` code on stderr); 70 build error
# or no configured signing key without --unsigniert; 127 a tool is missing or has another version than pinned.
windows_bau() {
  local konf="${XDG_CONFIG_HOME:-${HOME:-/nonexistent}/.config}/werkbank-bau"
  local ziel_msvc="x86_64-pc-windows-msvc" ziel_gnu="x86_64-pc-windows-gnu"
  local sig fremd xort ort programme crate prog ziel ordner_ziel stufe wxs_probe
  START=$(date +%s)
  # Without --unsigniert the key is checked before any build step: a missing key stops the build at once (exit 70).
  if [ "$UNSIGNIERT" -eq 0 ]; then
    sig="${WB_WIN_SIGNATUR:-}"
    if [ -z "$sig" ] && [ -f "$konf/windows-signatur" ]; then sig="$(head -n 1 "$konf/windows-signatur")"; fi
    if [ -z "$sig" ] || [ ! -e "$sig" ]; then
      echo "paket.sh: no signing key is configured (WB_WIN_SIGNATUR or $konf/windows-signatur names the key of the Windows build host); a development build takes --unsigniert" >&2
      exit 70
    fi
  fi

  # ---- step 1: tools
  mkdir -p "$HERE/target" || exit 70
  ./gates.sh tools > "$HERE/target/paket-werkzeuge.txt" 2>&1
  rc=$?
  if [ "$rc" -ne 0 ]; then
    echo "paket.sh: the tool folder is not complete (gates.sh tools exit $rc); see README.md, section Tools" >&2
    exit 127
  fi
  for t in python3 sha256sum clang-cl llvm-lib llvm-ar x86_64-w64-mingw32-gcc; do
    command -v "$t" >/dev/null 2>&1 || { echo "paket.sh: $t is missing (packages python3, coreutils, clang, llvm, gcc-mingw-w64-x86-64)" >&2; exit 127; }
  done
  [ "$(uname -m)" = "x86_64" ] || { echo "paket.sh: the host is not x86_64" >&2; exit 127; }
  xort="${HOME:-/nonexistent}/.local/share/wb-xwin"
  if [ "${WB_TESTUMGEBUNG:-}" = "1" ] && [ -n "${WB_XWIN_ORT:-}" ]; then xort="$WB_XWIN_ORT"; fi
  bash paket/xwin-einrichten.sh pruefen "$xort" >&2
  rc=$?
  if [ "$rc" -ne 0 ] || [ ! -x "$xort/bin/cargo-xwin" ]; then
    echo "paket.sh: the xwin folder $xort is not complete (xwin-einrichten.sh pruefen exit $rc); set it up once, with network: bash paket/xwin-einrichten.sh einrichten" >&2
    exit 127
  fi
  ort="${HOME}/.local/share/wb-rust-werkzeuge"
  if [ "${WB_TESTUMGEBUNG:-}" = "1" ] && [ -n "${WB_RUST_WERKZEUGE_ORT:-}" ]; then ort="$WB_RUST_WERKZEUGE_ORT"; fi
  unset RUSTUP_TOOLCHAIN CARGO RUSTC RUSTDOC RUSTFMT RUSTC_WRAPPER RUSTC_WORKSPACE_WRAPPER CARGO_INSTALL_ROOT CARGO_BUILD_RUSTC
  unset RUSTFLAGS CARGO_ENCODED_RUSTFLAGS CARGO_BUILD_RUSTFLAGS
  export RUSTUP_HOME="$ort/rustup" CARGO_HOME="$ort/cargo" RUSTUP_AUTO_INSTALL=0
  PATH="$ort/cargo/bin:$ort/tools/bin:$PATH"
  export PATH

  # ---- step 2: the programs. No RUSTFLAGS of our own and no feature of the workspace (contract, "Merkmale im Auslieferungsbau").
  # The crates of the three targets come into the cache of cargo first (with network, as for the deb); the builds then run with the
  # folder of xwin and a closed proxy.
  cargo fetch --locked --target "$ziel_msvc" --target "$ziel_gnu"
  rc=$?
  [ "$rc" -eq 0 ] || { echo "paket.sh: cargo fetch failed (exit $rc)" >&2; exit 70; }
  programme="$(python3 -I paket/kreuzbau-crates.py --programme windows-x64)"
  rc=$?
  [ "$rc" -eq 0 ] && [ -n "$programme" ] || { echo "paket.sh: the list of programs failed (rc $rc)" >&2; exit 70; }
  while read -r crate prog ziel; do
    [ -n "$crate" ] || continue
    case "$ziel" in
      "$ziel_msvc")
        env XWIN_CACHE_DIR="$xort/cache" XWIN_ARCH=x86_64 XWIN_VARIANT=desktop XWIN_CROSS_COMPILER=clang-cl \
          HTTPS_PROXY=http://127.0.0.1:9 https_proxy=http://127.0.0.1:9 HTTP_PROXY=http://127.0.0.1:9 http_proxy=http://127.0.0.1:9 \
          "$xort/bin/cargo-xwin" build --release --locked --target "$ziel_msvc" -p "$crate" --bin "$prog"
        ;;
      "$ziel_gnu")
        env CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc \
          cargo build --release --locked --target "$ziel_gnu" -p "$crate" --bin "$prog"
        ;;
      *) echo "paket.ziel_unbekannt: the program $prog has the target $ziel" >&2; exit 65 ;;
    esac
    rc=$?
    [ "$rc" -eq 0 ] || { echo "paket.sh: the build of $prog for $ziel failed (exit $rc)" >&2; exit 70; }
  done <<< "$programme"
  # wb-ordner.exe: its own call with the static C runtime in its own target folder (contract, "Das Programm wb-ordner").
  ordner_ziel="$HERE/target/paket-windows-ordner"
  env RUSTFLAGS="-C target-feature=+crt-static" CARGO_TARGET_DIR="$ordner_ziel" \
    XWIN_CACHE_DIR="$xort/cache" XWIN_ARCH=x86_64 XWIN_VARIANT=desktop XWIN_CROSS_COMPILER=clang-cl \
    HTTPS_PROXY=http://127.0.0.1:9 https_proxy=http://127.0.0.1:9 HTTP_PROXY=http://127.0.0.1:9 http_proxy=http://127.0.0.1:9 \
    "$xort/bin/cargo-xwin" build --release --locked --target "$ziel_msvc" -p plattform --bin wb-ordner
  rc=$?
  [ "$rc" -eq 0 ] || { echo "paket.sh: the build of wb-ordner failed (exit $rc)" >&2; exit 70; }

  # ---- step 2a: the exclusion list and LocalDumps against the positive list
  python3 -I paket/bau.py lieferliste --rust "$HERE"
  rc=$?
  [ "$rc" -eq 0 ] || exit "$rc"

  # ---- step 3: licences and bill of materials
  ./gates.sh licenses
  rc=$?
  [ "$rc" -eq 0 ] || exit "$rc"

  # ---- step 3a: known vulnerabilities of the libraries, strict as for the deb
  ./gates.sh advisories-streng
  rc=$?
  [ "$rc" -eq 0 ] || { echo "paket.sh: the advisories check is red (exit $rc); no package is built" >&2; exit "$rc"; }

  # ---- steps 4 to 6: stage the tree, check the lists and the C runtime, write manifest.json
  stufe="$AUSGABE/wb-${VERSION}-windows-x64-stufe"
  fremd="${WB_WIN_FREMD:-}"
  if [ -z "$fremd" ] && [ -f "$konf/windows-fremd" ]; then fremd="$(head -n 1 "$konf/windows-fremd")"; fi
  mkdir -p "$AUSGABE" || exit 70
  set -- --rust "$HERE" --bindir "$HERE/target/$ziel_msvc/release" --bindir-gnu "$HERE/target/$ziel_gnu/release" --stufe "$stufe" --version "$VERSION"
  [ -z "$fremd" ] || set -- "$@" --fremd "$fremd"
  python3 -I paket/bau.py stufen-windows "$@" > "$HERE/target/paket-windows-bericht.json"
  rc=$?
  [ "$rc" -eq 0 ] || exit "$rc"
  # step 6a: the static imports of the staged programs (contract, "Statische Importe der Stufe")
  python3 -I paket/bau.py statische-importe --rust "$HERE" --stufe "$stufe" --cargo cargo >&2
  rc=$?
  [ "$rc" -eq 0 ] || { rm -rf "$stufe"; exit "$rc"; }
  # step 7, first part: the source file of the MSI is written once as a trial; it ends with 65 and `wxs_dienst_fehlt` when a service is
  # missing. The MSI build on the Windows builder writes it again.
  wxs_probe="$HERE/target/paket-windows-probe.wxs"
  python3 -I paket/bau.py wxs --rust "$HERE" --stufe "$stufe" --version "$VERSION" --aus "$wxs_probe" >&2
  rc=$?
  rm -f "$wxs_probe"
  [ "$rc" -eq 0 ] || { rm -rf "$stufe"; exit "$rc"; }
  cp "$ordner_ziel/$ziel_msvc/release/wb-ordner.exe" "$AUSGABE/wb-ordner.exe" || { echo "paket.sh: wb-ordner.exe is missing after its build" >&2; exit 70; }
  echo "paket.sh: the staged tree and wb-ordner.exe are ready; step 7 (bau.py msi, bau.py msi-tor) and step 8 run on the Windows package builder" >&2
  echo "$stufe"
  echo "paket.sh: built in $(( $(date +%s) - START )) s" >&2
  exit 0
}
if [ "$ZIEL" = windows ]; then windows_bau; fi

START=$(date +%s)
# Without --unsigniert the key is checked before any build step: a missing key stops the build at once (exit 70).
[ "$UNSIGNIERT" -eq 1 ] || signatur_vorbereiten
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
# Leftovers of an earlier build in the same folder never mix with this one.
rm -f "$AUSGABE/SHA256SUMS" "$AUSGABE/SHA256SUMS.sig" "$AUSGABE/werkbank-signatur.asc" "$AUSGABE/$DEB.sha256" \
  "$AUSGABE/werkbank_${DEBVERSION}_amd64-unsigniert.deb" "$AUSGABE/werkbank_${DEBVERSION}_amd64-unsigniert.deb.sha256"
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
# An unsigned build says so in its name (contract, "Pruefsumme und Signatur"): werkbank_<version>_amd64-unsigniert.deb.
if [ "$UNSIGNIERT" -eq 1 ]; then
  mv "$AUSGABE/$DEB" "$AUSGABE/werkbank_${DEBVERSION}_amd64-unsigniert.deb" || exit 70
  DEB="werkbank_${DEBVERSION}_amd64-unsigniert.deb"
fi
(cd "$AUSGABE" && sha256sum "$DEB" > "$DEB.sha256")
rc=$?
[ "$rc" -eq 0 ] || { echo "paket.sh: sha256sum failed (exit $rc)" >&2; exit 70; }
rm -f "$AUSGABE/bau-bericht.json"

# ---- step 9: SHA256SUMS and SHA256SUMS.sig -------------------------------------------------------------------------------
[ "$UNSIGNIERT" -eq 1 ] || signatur_schreiben "$AUSGABE" "$DEBVERSION"

echo "$AUSGABE/$DEB"
echo "paket.sh: built in $(( $(date +%s) - START )) s" >&2
exit 0
