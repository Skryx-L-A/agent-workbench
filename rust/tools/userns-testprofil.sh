#!/usr/bin/env bash
# userns-testprofil.sh -- the test setup for the outside cases that build a user namespace (`unshare -Ur...`, `bwrap
# --unshare-user`) on a Linux test machine whose AppArmor restricts unprivileged user namespaces (Ubuntu from 23.10:
# kernel.apparmor_restrict_unprivileged_userns = 1).
#
#   userns-testprofil.sh laden [<target folder>]      as root: writes and loads the profile of this work tree
#   userns-testprofil.sh entfernen [<target folder>]  as root: unloads the profile and deletes its file
#   userns-testprofil.sh zeigen [<target folder>]     prints the name, the file and the text of the profile; no root
#
# <target folder> is the cargo target folder of the tests; without it `<this work tree>/rust/target`. The folder is taken
# as an absolute path without links (`pwd -P`), so the profile of one work tree never covers another.
#
# The profile attaches only to programs below that folder (the test programs in `deps/` and the programs they start from
# there, such as the starter of the enclosure) and gives them, in the mode `unconfined`, the one right `userns`; every
# program they start inherits the profile (`ix`), so `unshare`, `setpriv`, `bwrap`, `mount` and `sh` started by a test
# build the namespace of that test. What it does not do, by design:
#   - no profile for /usr/bin/unshare, /usr/bin/bwrap or any other program of the system: such a profile would give every
#     caller of that program a user namespace (rust/spec/paket/README.md, the rule on `bwrap`);
#   - no change of the sysctl kernel.apparmor_restrict_unprivileged_userns: the restriction stays on for every other program.
# Limit: any program the user puts below the target folder gets the right too, as long as the profile is loaded. Load it on
# a test machine for the run of the tests and remove it afterwards.
#
# Exit codes: 0 done (also `entfernen` when nothing was loaded); 1 failure; 64 usage error or a target folder the profile
# cannot name; 69 no AppArmor on this machine (nothing to do: without AppArmor the restriction does not exist); 77 not root.
# The tests that need a user namespace check it themselves once (`userns_voraussetzung` in each crate) and end red with a
# fixed message that names this script; they are never skipped.

set -u
set -o pipefail

PREFIX="werkbank-userns-test"
PROFILORDNER="/etc/apparmor.d"

die() {
  echo "userns-testprofil: $1" >&2
  exit "${2:-1}"
}

usage() {
  echo "usage: userns-testprofil.sh laden|entfernen|zeigen [<target folder>]" >&2
  exit 64
}

[ "$#" -ge 1 ] && [ "$#" -le 2 ] || usage
befehl="$1"
case "$befehl" in
  laden | entfernen | zeigen) ;;
  *) usage ;;
esac

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd -P)" || exit 64
RUST_DIR="$(cd "$SCRIPT_DIR/.." && pwd -P)" || exit 64

if [ "$#" -eq 2 ]; then
  [ -d "$2" ] || die "the target folder does not exist: $2" 64
  ziel="$(cd "$2" && pwd -P)" || die "the target folder cannot be read: $2" 64
else
  ziel="$RUST_DIR/target"
fi

# The path stands in the profile as a quoted attachment with a glob after it: only characters that AppArmor reads as
# themselves are allowed (no quote, backslash, glob or brace character, no control character, no line feed).
case "$ziel" in
  /*) ;;
  *) die "the target folder is not absolute: $ziel" 64 ;;
esac
if printf '%s' "$ziel" | LC_ALL=C grep -q '[^A-Za-z0-9/._+@,=-]'; then
  die "the target folder holds a character the profile cannot name (allowed: A-Z a-z 0-9 / . _ + @ , = -)" 64
fi

hash_von() {
  if command -v sha256sum >/dev/null 2>&1; then
    printf '%s' "$1" | sha256sum | cut -c1-16
  else
    printf '%s' "$1" | shasum -a 256 | cut -c1-16
  fi
}

name="$PREFIX-$(hash_von "$ziel")"
datei="$PROFILORDNER/$name"

profil() {
  cat <<EOF
# $name: test setup of the user namespace outside cases, written by rust/tools/userns-testprofil.sh; remove it with
# "userns-testprofil.sh entfernen". Target folder: $ziel
abi <abi/4.0>,
include <tunables/global>

profile $name $ziel/** flags=(unconfined) {
  userns,
  /** ix,
}
EOF
}

if [ "$befehl" = "zeigen" ]; then
  echo "name: $name"
  echo "file: $datei"
  profil
  exit 0
fi

[ "$(uname -s)" = "Linux" ] || die "only on Linux" 69
[ -d /sys/kernel/security/apparmor ] || die "no AppArmor on this machine: the restriction does not exist here, nothing to do" 69
[ "$(id -u)" -eq 0 ] || die "$befehl needs root (sudo)" 77
command -v apparmor_parser >/dev/null 2>&1 || die "apparmor_parser is missing" 69

if [ "$befehl" = "laden" ]; then
  tmp="$(mktemp "$PROFILORDNER/.$name.XXXXXX")" || die "cannot write in $PROFILORDNER"
  if ! profil >"$tmp" || ! chmod 0644 "$tmp" || ! mv -f "$tmp" "$datei"; then
    rm -f "$tmp"
    die "cannot write $datei"
  fi
  apparmor_parser -r -W "$datei" || die "apparmor_parser did not load $datei (the file stays; run entfernen)"
  sperre="$(cat /proc/sys/kernel/apparmor_restrict_unprivileged_userns 2>/dev/null || echo -)"
  echo "loaded: $name for $ziel/** (kernel.apparmor_restrict_unprivileged_userns=$sperre)"
  exit 0
fi

# entfernen
if [ ! -e "$datei" ]; then
  echo "nothing to remove: $datei does not exist"
  exit 0
fi
apparmor_parser -R "$datei" 2>/dev/null || echo "userns-testprofil: $name was not loaded; the file is removed" >&2
rm -f "$datei" || die "cannot delete $datei"
echo "removed: $name"
exit 0
