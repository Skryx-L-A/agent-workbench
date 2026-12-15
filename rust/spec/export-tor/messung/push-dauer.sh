#!/usr/bin/env bash
# Measures the duration of the hook `pre-push` of `wb-export-tor` for one push (contract rust/spec/export-tor, OPEN 17).
#
# usage: push-dauer.sh <program> <folder> <form> <mib> [<runs>]
#   <program>      the built `wb-export-tor` (absolute path)
#   <folder>       an empty or missing folder under /var/tmp of the run; nothing outside it is written
#   <form>         viele  = one commit with <mib> MiB in files of 64 KiB each
#                  gross  = one commit with one file of <mib> MiB
#   <mib>          the size of the content in MiB
#   <runs>         number of pushes, default 3; each push goes to a new bare repository on the same machine (no network)
#
# The text of the files is prose-like ASCII lines (words from a fixed list, every 9th line a question), the same for every run.
# One line per run on stdout: form, mib, run, hook_ms (the wrapper around the hook), hook_rc, rss_kib (peak of the program),
# push_ms (the whole `git push`), push_rc and the code of the program, if it refused. Nothing from the files is printed.
set -eu

programm=$1
wurzel=$2
form=$3
mib=$4
laeufe=${5:-3}

case $form in viele | gross) ;; *) echo "form: viele or gross" >&2; exit 64 ;; esac
[ -x "$programm" ] || { echo "program not executable" >&2; exit 66; }
mkdir -p "$wurzel"
wurzel=$(cd "$wurzel" && pwd)
ordner="$wurzel/$form-$mib"
[ ! -e "$ordner" ] || { echo "folder exists: $ordner" >&2; exit 73; }
mkdir -p "$ordner/hooks" "$ordner/daten" "$ordner/heim"
chmod 755 "$ordner" "$ordner/hooks" "$ordner/daten" "$ordner/heim"
uid=$(id -u)
konto=$((uid + 1))

# Data files of the hook, in canonical JSON (RFC 8785: sorted keys, no blanks).
printf '%s' '{"push_tor":{"gesperrte_zweige":[],"zielrepos":["git.example.invalid/team/produkt"]}}' >"$ordner/daten/optionen.json"
printf '%s' '{"entwurf_sperrt":true,"entwurfsmarkierung":false,"fassung":1,"ki_kennzeichnung":{}}' >"$ordner/daten/pflichten.json"
printf '%s' '{"kunde":null,"projekt":"p-beispiel"}' >"$ordner/daten/sitzung.json"
printf '{"fassung":1,"konto":"%s","optionen":"%s","pflichten":"%s","sitzung":"%s"}' "$konto" \
  "$ordner/daten/optionen.json" "$ordner/daten/pflichten.json" "$ordner/daten/sitzung.json" >"$ordner/hooks/hook.json"

# The hook: calls the program with the arguments and the stdin of git, and notes time, rc and peak memory in `hook-zeit`.
cat >"$ordner/hooks/pre-push" <<PY
#!/usr/bin/python3 -I
import resource, subprocess, sys, time
t = time.monotonic()
with open("$ordner/hook-aus", "wb") as aus, open("$ordner/hook-fehler", "wb") as fehler:
    rc = subprocess.run(["$programm", "hook", "pre-push"] + sys.argv[1:], stdout=aus, stderr=fehler).returncode
ms = int((time.monotonic() - t) * 1000)
kib = resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss
with open("$ordner/hook-zeit", "a") as z:
    z.write("%d %d %d\n" % (ms, rc, kib))
sys.exit(rc)
PY
chmod 755 "$ordner/hooks/pre-push"
# The hook folder needs pre-commit as well (contract 13.4); here it only ends with 0.
printf '#!/bin/sh\nexit 0\n' >"$ordner/hooks/pre-commit"
chmod 755 "$ordner/hooks/pre-commit"

export HOME="$ordner/heim" XDG_CONFIG_HOME="$ordner/heim/.config" GIT_CONFIG_NOSYSTEM=1 GIT_TERMINAL_PROMPT=0 LANG=C
repo="$ordner/repo"
git init -q -b main "$repo"
cd "$repo"
git config user.name Basis
git config user.email basis@example.invalid
git config commit.gpgsign false
git config extensions.worktreeConfig true
git commit -q --allow-empty -m Basis

# Prose-like text: `awk` with a fixed seed; argument 1 = bytes, argument 2 = seed.
text() {
  awk -v bytes="$1" -v seed="$2" 'BEGIN {
    srand(seed)
    n = split("the service reads a file and writes the result to a log when the cache is full so that each part of the plan stays small and every check runs once before the next step starts", w, " ")
    done = 0; line = 0
    while (done < bytes) {
      s = ""
      k = 8 + int(rand() * 7)
      for (i = 0; i < k; i++) s = s (i ? " " : "") w[1 + int(rand() * n)]
      line++
      s = s (line % 9 == 0 ? "?" : ".")
      print s
      done += length(s) + 1
    }
  }'
}

if [ "$form" = viele ]; then
  dateien=$((mib * 16))
  i=0
  while [ "$i" -lt "$dateien" ]; do
    d="doku/d$((i / 256))"
    mkdir -p "$d"
    text 65536 "$i" >"$d/datei-$i.txt"
    i=$((i + 1))
  done
else
  mkdir -p doku
  text $((mib * 1048576)) 7 >doku/gross.txt
fi
git checkout -q -b feature/x
git add -- doku
git commit -q -m "Content of $mib MiB ($form)"

# The hook only from here on: the seed of every target goes in without it.
git config --worktree core.hooksPath "$ordner/hooks"
n=1
while [ "$n" -le "$laeufe" ]; do
  ziel="$ordner/ziel-$n.git"
  git init -q --bare -b main "$ziel"
  git -c core.hooksPath=/dev/null push -q "$ziel" "main:main"
  : >"$ordner/hook-zeit"
  von=$(date +%s%N)
  rc=0
  git push -q "$ziel" feature/x >"$ordner/push-aus" 2>"$ordner/push-fehler" || rc=$?
  bis=$(date +%s%N)
  push_ms=$(((bis - von) / 1000000))
  zeit=$(tail -n 1 "$ordner/hook-zeit" 2>/dev/null || true)
  [ -n "$zeit" ] || zeit="0 -1 0"
  # shellcheck disable=SC2086
  set -- $zeit
  code=$(grep -o '"code":"[^"]*"' "$ordner/hook-aus" 2>/dev/null | head -n 1 || true)
  printf 'form=%s mib=%s lauf=%s hook_ms=%s hook_rc=%s rss_kib=%s push_ms=%s push_rc=%s %s\n' \
    "$form" "$mib" "$n" "$1" "$2" "$3" "$push_ms" "$rc" "${code:-code=none}"
  n=$((n + 1))
done
