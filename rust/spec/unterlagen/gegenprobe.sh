#!/bin/bash
# Counter probe of the contract `unterlagen` (rust/spec/VERTRAEGE.md, section 7): every mutant of pruefen.py must make at least one case
# red. Exit 0 when each mutant is caught, 1 when one passes all cases. Runs under gates.sh vertraege.
set -u
hier=$(cd "$(dirname "$0")" && pwd)
rc=0
for m in U1 U2 U3 U4 U5; do
  if UNTERLAGEN_MUTANT=$m python3 -I -B "$hier/pruefen.py" > /dev/null 2>&1; then
    echo "gegenprobe unterlagen: Mutante $m besteht alle Faelle"
    rc=1
  else
    echo "gegenprobe unterlagen: Mutante $m rot"
  fi
done
exit $rc
