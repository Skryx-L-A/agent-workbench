#!/bin/bash
# Counter-test of tests/schnappschuss_ohne_open.rs: a failing snapshot test must not start a program.
#
# It copies the workspace (without target/) into a throw-away folder, puts a wrong reference picture into the COPY (the picture
# of the six tiles in place of the one of the single tile; the branch is never touched), and runs the snapshot tests there
# with a throw-away HOME. The tests must be red because of the picture, and no program may have been started:
#   - Linux and macOS: shims for open, xdg-open, gio, gnome-open, kde-open*, wslview, gvfs-open and exo-open come first in PATH
#     and write every call into a log. The package `open` calls `xdg-open` (then `gio`, ...) by name on Linux.
#   - macOS: the package `open` calls /usr/bin/open by its absolute path, which a PATH shim cannot catch. So the test run is
#     wrapped in sandbox-exec with a profile that denies process-exec of /usr/bin/open (nothing can start), and the unified log
#     of the system (log show) is searched for the denial lines of the run. A control call before the run shows that this
#     detection works.
#
# Usage: schnappschuss_open_gegenprobe.sh        (from anywhere; CARGO_TARGET_DIR optional, default <workspace>/target)
# Exit 0: the tests were red because of the picture and nothing started a program. Exit 1: a program was started, the control
# failed, or the tests were red for another reason. Exit 2: setup failed.
#
# On Linux the snapshot tests start themselves as a child process on llvmpipe (WGPU_BACKEND=gl LIBGL_ALWAYS_SOFTWARE=1
# __EGL_VENDOR_LIBRARY_FILENAMES=/usr/share/glvnd/egl_vendor.d/50_mesa.json, see tests/gemeinsam/mod.rs); this script sets none
# of that, the test does.

set -u

aqui=$(cd "$(dirname "$0")" && pwd) || exit 2
rust=$(cd "$aqui/../../.." && pwd) || exit 2
cargo=$(command -v cargo) || { echo "no cargo in PATH"; exit 2; }
# The tools of the caller keep their folders although HOME changes.
CARGO_HOME=${CARGO_HOME:-$HOME/.cargo}
RUSTUP_HOME=${RUSTUP_HOME:-$HOME/.rustup}
export CARGO_HOME RUSTUP_HOME
export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-$rust/target}

w=$(mktemp -d "${TMPDIR:-/tmp}/schnappschuss-open.XXXXXX") || exit 2
trap 'rm -rf "$w"' EXIT
mkdir -p "$w/kopie" "$w/shim" "$w/home" || exit 2

sums() { (cd "$rust/crates/fenster/tests/snapshots" && cksum ./*.png); }
vorher=$(sums)

# 1. The copy and the wrong reference (in the copy only). The build folder of cargo is left out; its name is a tar pattern,
# not a path of the tree (it does not exist in a fresh checkout).
build_folder=target
(cd "$rust/.." && tar -cf - --exclude="rust/$build_folder" --exclude='*.new.png' --exclude='*.diff.png' --exclude='*.old.png' rust) \
  | tar -xf - -C "$w/kopie" || { echo "copy failed"; exit 2; }
snap="$w/kopie/rust/crates/fenster/tests/snapshots"
for sfx in "" "_macos_gpu"; do
  [ -f "$snap/kacheln_sechs_dunkel$sfx.png" ] || continue
  cp "$snap/kacheln_sechs_dunkel$sfx.png" "$snap/kacheln_einzeln_hell$sfx.png" || exit 2
done
if cmp -s "$snap/kacheln_einzeln_hell.png" "$rust/crates/fenster/tests/snapshots/kacheln_einzeln_hell.png"; then
  echo "the wrong reference equals the right one; setup is wrong"; exit 2
fi

# 2. The shims and their control.
log="$w/aufrufe.log"
: > "$log"
for p in open xdg-open gio gnome-open kde-open kde-open5 kde-open6 wslview gvfs-open exo-open; do
  printf '#!/bin/sh\nprintf "%%s %%s\\n" "%s" "$*" >> "%s"\nexit 0\n' "$p" "$log" > "$w/shim/$p"
  chmod +x "$w/shim/$p"
done
PATH="$w/shim:$PATH" xdg-open control-call
if [ "$(wc -l < "$log")" -ne 1 ]; then echo "CONTROL FAILED: the shim did not log a call"; exit 1; fi
: > "$log"
echo "control shim: ok (one logged call, log emptied)"

# 3. macOS: the sandbox profile and the control of the log.
sandbox=""
if [ "$(uname -s)" = Darwin ] && command -v sandbox-exec > /dev/null; then
  printf '(version 1)\n(allow default)\n(deny process-exec (literal "/usr/bin/open"))\n' > "$w/deny-open.sb"
  marke() { date '+%Y-%m-%d %H:%M:%S'; }
  zaehle() { /usr/bin/log show --start "$1" --style compact --predicate 'eventMessage CONTAINS "process-exec" AND eventMessage CONTAINS "/usr/bin/open"' 2> /dev/null | grep -c 'deny(1) process-exec'; }
  t0=$(marke)
  sandbox-exec -f "$w/deny-open.sb" /usr/bin/open -h > /dev/null 2>&1
  sleep 3
  n=$(zaehle "$t0")
  if [ "$n" -lt 1 ]; then echo "CONTROL FAILED: the denial of /usr/bin/open is not visible in the log"; exit 1; fi
  echo "control sandbox: ok ($n denial line(s) in the log for a call of /usr/bin/open)"
  sandbox="sandbox-exec -f $w/deny-open.sb"
fi

# 4. Build outside the sandbox, then the run.
cd "$w/kopie/rust" || exit 2
HOME="$w/home" PATH="$w/shim:$PATH" "$cargo" test -p fenster --locked --test schnappschuss --no-run > "$w/build.log" 2>&1 \
  || { echo "the build failed:"; tail -20 "$w/build.log"; exit 2; }
t1=$(date '+%Y-%m-%d %H:%M:%S')
# shellcheck disable=SC2086
HOME="$w/home" PATH="$w/shim:$PATH" $sandbox "$cargo" test -p fenster --locked --test schnappschuss --no-fail-fast > "$w/lauf.log" 2>&1
rc=$?
sleep 3

# 5. The verdict.
rot=nein; [ "$rc" -ne 0 ] && rot=ja
bild=nein; grep -q "Image did not match snapshot" "$w/lauf.log" && bild=ja
aufrufe=$(wc -l < "$log" | tr -d ' ')
sperren=0
[ -n "$sandbox" ] && sperren=$(zaehle "$t1")
nachher=$(sums)
echo "test run red: $rot (exit $rc); red because of the picture ('Image did not match snapshot' in the output): $bild"
echo "logged calls of the shims (open, xdg-open, gio, ...): $aufrufe"
if [ -n "$sandbox" ]; then
  echo "denials of /usr/bin/open in the log since the start of the run: $sperren"
else
  echo "no sandbox on this system; /usr/bin/open is not observed here (it does not exist on Linux)"
fi
[ "$vorher" = "$nachher" ] && echo "references of the branch unchanged: ja" || echo "references of the branch unchanged: NEIN"
if [ "$rot" = ja ] && [ "$bild" = ja ] && [ "$aufrufe" -eq 0 ] && [ "$sperren" -eq 0 ] && [ "$vorher" = "$nachher" ]; then
  echo "RESULT: ok, the failing snapshot test started no program"
  exit 0
fi
echo "RESULT: NOT ok; output of the run:"
tail -40 "$w/lauf.log"
exit 1
