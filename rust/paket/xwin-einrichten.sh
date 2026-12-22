#!/usr/bin/env bash
# xwin-einrichten.sh -- sets up the tool folder of the cross build x86_64-pc-windows-msvc (cargo-xwin) from pinned versions
# (contract rust/spec/paket, section "Kreuzbau fuer msvc und C-Laufzeit").
#
#   xwin-einrichten.sh einrichten [<folder>]   build <folder> (default $HOME/.local/share/wb-xwin); it must not exist
#   xwin-einrichten.sh pruefen [<folder>]      check every sha256 of an existing <folder>, change nothing, no network
#
# This is the only step of the Windows package build that opens a connection: `einrichten` loads the two programs and the packages of
# the C runtime and the SDK. `paket.sh windows` calls only `pruefen`, and the build itself runs with a proxy on a closed local
# address, so a cache that is not complete turns the build red instead of loading anything.
# Needs bash, curl, tar, sha256sum and the pinned channel manifest of Visual Studio in the configuration of the build host
# (WB_XWIN_KANAL or ~/.config/werkbank-bau/vs-17.14.45-channel.json). No sudo and no system package; nothing outside <folder> and the temporary folder
# <folder>.neu is written. The licence of the Visual Studio Build Tools and of the Windows SDK is accepted for the project (decision
# of the orchestrator, 30.11.2026), therefore xwin runs with --accept-license.
#
# Layout of <folder>:
#   bin/cargo-xwin, bin/xwin       the pinned programs (static musl builds of the releases)
#   manifest/channel.json          the pinned channel manifest (Visual Studio 17.14.45)
#   arbeit/dl/                     download cache of xwin (package manifest and payloads, each checked against its sha256)
#   cache/                         XWIN_CACHE_DIR of cargo-xwin; cache/xwin holds crt/ and sdk/ and the marker DONE
#   FASSUNGEN                      the versions and sha256 values below, for the record
# Exit codes: 0 done; 2 usage; 3 <folder> exists (einrichten) or is missing (pruefen); 4 a sha256 differs; 5 a step failed.

set -u
set -o pipefail

CARGO_XWIN_VERSION=0.24.2
CARGO_XWIN_URL=https://github.com/rust-cross/cargo-xwin/releases/download/v0.24.2/cargo-xwin-v0.24.2.x86_64-unknown-linux-musl.tar.gz
CARGO_XWIN_TGZ_SHA=b17075336a26dbbb11e6ad02c91b198da175f2fab7e252ca60cce532ab61337d
CARGO_XWIN_BIN_SHA=40f38f23a0668903b962d37af5fd103a1a6abcc1afce42df5e12ef1afe1ea3ad
XWIN_VERSION=0.10.0
XWIN_URL=https://github.com/Jake-Shadle/xwin/releases/download/0.10.0/xwin-0.10.0-x86_64-unknown-linux-musl.tar.gz
XWIN_TGZ_SHA=d870eb4b2f390878af6da1ccd3cf321d22fcb72720984853b4be732ae597fc88
XWIN_BIN_SHA=0cb5d482ccf9364d0e8f3349c96ec9d781a15cfd8b0c100f364c796599190415
# Visual Studio 17.14.45 (build 17.14.37906.3). The package manifest is the payload of the channel item
# Microsoft.VisualStudio.Manifests.VisualStudio; the sha256 the channel names for it is not the one of the file (xwin says so), so the
# sha256 of the file itself is pinned here.
CHANNEL_SHA=44a3e7dc44486c945abdc1fae97e7e22de4d05e80f03b00e9302ba4b72c3e0e3
VSMAN_URL=https://download.visualstudio.microsoft.com/download/pr/95995f57-8355-4ff5-8d90-a7e1669fb3b3/da49c304df0fff4e75c20849171840a06840e845ce814104d709dfb5cd461668/VisualStudio.vsman
VSMAN_NAME=pkg_manifest_da49c304df0fff4e75c20849171840a06840e845ce814104d709dfb5cd461668.vsman
VSMAN_SHA=d1d8109899558618035724949673f69f8c1b5704f542a2e76f31d87e425d5710
CRT_VERSION=14.44.17.14
SDK_VERSION=10.0.26100
# sha256 over the sorted lines "<sha256 or link target>  <path>" of every file and link below cache/xwin (without DONE)
BAUM_SHA=fa4571f9c181c022c7253389c0b3f66688ce026a430c7b003662dd50fcebeb17

MODUS="${1:-}"
ZIEL="${2:-${HOME:-/nonexistent}/.local/share/wb-xwin}"
HIER="$(cd "$(dirname "$0")" && pwd)" || exit 2
# The channel manifest is a file of Microsoft and never in the repository: the build host keeps it in its own configuration
# (WB_XWIN_KANAL, else the file below), and only its pinned sha256 counts.
CHANNEL_DATEI="${WB_XWIN_KANAL:-${XDG_CONFIG_HOME:-${HOME:-/nonexistent}/.config}/werkbank-bau/vs-17.14.45-channel.json}"

nenne() { printf '%s\n' "$*" >&2; }
# <file> <expected sha256>: 0 equal, 4 different, 5 not readable
pruef_sha() {
  local ist
  ist=$(sha256sum "$1" 2>/dev/null | cut -d' ' -f1)
  [ -n "$ist" ] || { nenne "xwin-einrichten: cannot read $1"; return 5; }
  if [ "$2" != "$ist" ]; then nenne "xwin-einrichten: sha256 differs: $1: expected $2, is $ist"; return 4; fi
}
# <folder>: prints the sha256 of the tree
baum_sha() {
  ( cd "$1" && find . \( -type f -o -type l \) ! -path ./DONE -print0 | LC_ALL=C sort -z | while IFS= read -r -d '' p; do
      if [ -L "$p" ]; then printf 'L:%s  %s\n' "$(readlink "$p")" "$p"; else printf '%s  %s\n' "$(sha256sum < "$p" | cut -d' ' -f1)" "$p"; fi
    done ) | sha256sum | cut -d' ' -f1
}

pruefen() {
  local d="$1" baum
  [ -d "$d" ] || { nenne "xwin-einrichten: folder is missing: $d"; return 3; }
  pruef_sha "$d/bin/cargo-xwin" "$CARGO_XWIN_BIN_SHA" || return $?
  pruef_sha "$d/bin/xwin" "$XWIN_BIN_SHA" || return $?
  pruef_sha "$d/manifest/channel.json" "$CHANNEL_SHA" || return $?
  pruef_sha "$d/arbeit/dl/$VSMAN_NAME" "$VSMAN_SHA" || return $?
  [ "$(head -n 1 "$d/cache/xwin/DONE" 2>/dev/null)" = x86_64 ] || { nenne "xwin-einrichten: cache/xwin/DONE is missing or not x86_64"; return 4; }
  baum=$(baum_sha "$d/cache/xwin") || return 5
  if [ "$BAUM_SHA" != "$baum" ]; then nenne "xwin-einrichten: tree cache/xwin: expected $BAUM_SHA, is $baum"; return 4; fi
  nenne "xwin-einrichten: all sha256 values equal ($d)"
}

einrichten() {
  local neu="$ZIEL.neu" baum
  if [ -e "$ZIEL" ] || [ -e "$neu" ]; then nenne "xwin-einrichten: exists already: $ZIEL or $neu"; return 3; fi
  for t in curl tar sha256sum; do
    command -v "$t" >/dev/null 2>&1 || { nenne "xwin-einrichten: $t is missing"; return 5; }
  done
  pruef_sha "$CHANNEL_DATEI" "$CHANNEL_SHA" || return $?
  mkdir -p -m 700 "$neu"/{bin,manifest,arbeit/dl,cache/xwin,tmp} || return 5
  cp "$CHANNEL_DATEI" "$neu/manifest/channel.json" || return 5
  nenne "xwin-einrichten: 1/4 load the programs"
  curl -sSfL --retry 3 -o "$neu/tmp/cx.tgz" "$CARGO_XWIN_URL" || return 5
  pruef_sha "$neu/tmp/cx.tgz" "$CARGO_XWIN_TGZ_SHA" || return $?
  curl -sSfL --retry 3 -o "$neu/tmp/xw.tgz" "$XWIN_URL" || return 5
  pruef_sha "$neu/tmp/xw.tgz" "$XWIN_TGZ_SHA" || return $?
  tar -xzf "$neu/tmp/cx.tgz" -C "$neu/tmp" cargo-xwin || return 5
  tar -xzf "$neu/tmp/xw.tgz" -C "$neu/tmp" "xwin-$XWIN_VERSION-x86_64-unknown-linux-musl/xwin" || return 5
  install -m 755 "$neu/tmp/cargo-xwin" "$neu/bin/cargo-xwin" || return 5
  install -m 755 "$neu/tmp/xwin-$XWIN_VERSION-x86_64-unknown-linux-musl/xwin" "$neu/bin/xwin" || return 5
  pruef_sha "$neu/bin/cargo-xwin" "$CARGO_XWIN_BIN_SHA" || return $?
  pruef_sha "$neu/bin/xwin" "$XWIN_BIN_SHA" || return $?
  nenne "xwin-einrichten: 2/4 load the package manifest (about 30 MB)"
  curl -sSfL --retry 3 -o "$neu/arbeit/dl/$VSMAN_NAME" "$VSMAN_URL" || return 5
  pruef_sha "$neu/arbeit/dl/$VSMAN_NAME" "$VSMAN_SHA" || return $?
  nenne "xwin-einrichten: 3/4 load, unpack and splat the C runtime $CRT_VERSION and the SDK $SDK_VERSION (xwin checks each payload against the manifest)"
  "$neu/bin/xwin" --accept-license --log-level warn --cache-dir "$neu/arbeit" --manifest "$neu/manifest/channel.json" \
    --arch x86_64 --variant desktop --crt-version "$CRT_VERSION" --sdk-version "$SDK_VERSION" --http-retry 3 \
    splat --output "$neu/cache/xwin" || return 5
  printf 'x86_64\n' > "$neu/cache/xwin/DONE" || return 5
  rm -rf "$neu/arbeit/unpack" "$neu/tmp" || return 5
  nenne "xwin-einrichten: 4/4 check the tree"
  baum=$(baum_sha "$neu/cache/xwin") || return 5
  if [ "$BAUM_SHA" != "$baum" ]; then
    nenne "xwin-einrichten: the tree differs: expected $BAUM_SHA, is $baum; $neu stays for inspection"
    return 4
  fi
  {
    echo "cargo-xwin $CARGO_XWIN_VERSION tgz=$CARGO_XWIN_TGZ_SHA bin=$CARGO_XWIN_BIN_SHA"
    echo "xwin $XWIN_VERSION tgz=$XWIN_TGZ_SHA bin=$XWIN_BIN_SHA"
    echo "vs-channel 17.14.45 sha256=$CHANNEL_SHA"
    echo "vsman sha256=$VSMAN_SHA"
    echo "crt $CRT_VERSION sdk $SDK_VERSION baum=$baum"
  } > "$neu/FASSUNGEN" || return 5
  mv "$neu" "$ZIEL" || return 5
  nenne "xwin-einrichten: done: $ZIEL"
}

case "$MODUS" in
  einrichten) einrichten ;;
  pruefen) pruefen "$ZIEL" ;;
  *) nenne "usage: $0 einrichten|pruefen [<folder>]"; exit 2 ;;
esac
