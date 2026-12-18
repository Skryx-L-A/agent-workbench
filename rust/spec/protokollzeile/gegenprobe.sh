#!/usr/bin/env bash
# Gegenprobe der Mutanten des Modells bau-faelle.mjs (Vertrag 5, Abschnitt 6.8; Entscheid des Orchestrators, 17.12.2026:
# die Mutanten gehoeren fest in `gates.sh vertraege`, das dieses Skript je Vertrag aufruft).
#
#   bash rust/spec/protokollzeile/gegenprobe.sh
#
# Das Modell kennt Mutanten ueber die Umgebungsvariable STELLE_MUTANT. Jeder Mutant muss den Erzeuger an einem
# sichtbaren Fall anhalten: Exit ungleich 0 und eine Zeile "Error: ... Absicht ..." (die eigene Nachrechnung des Modells).
# Ohne die Variable muss der Erzeuger mit 0 enden. Die Liste der Mutanten liest das Skript aus bau-faelle.mjs; fehlt einer
# von S1 bis S8, ist das rot. Der Erzeuger laeuft in einer Kopie unter mktemp, nie im Arbeitsbaum; die Kopie wird geloescht.
# Exit 0: alle Laeufe wie erwartet; 1: ein Lauf weicht ab; 127: node fehlt.
set -u

HIER="$(cd "$(dirname "$0")" && pwd)"
WURZEL="$(cd "$HIER/../../.." && pwd)"
MODELL="$HIER/bau-faelle.mjs"
PFLICHT="S1 S2 S3 S4 S5 S6 S7 S8"

if ! command -v node > /dev/null 2>&1; then
  echo "gegenprobe.sh: node nicht gefunden; rot, nicht uebersprungen" >&2
  exit 127
fi
if [ ! -f "$MODELL" ] || [ ! -d "$WURZEL/spec/protokoll" ]; then
  echo "gegenprobe.sh: $MODELL oder $WURZEL/spec/protokoll fehlt; rot" >&2
  exit 1
fi

TMP="$(mktemp -d "${TMPDIR:-/tmp}/gegenprobe-protokollzeile.XXXXXX")" || exit 1
case "$TMP" in */gegenprobe-protokollzeile.??????) ;; *) echo "gegenprobe.sh: unerwarteter Ordner $TMP" >&2; exit 1 ;; esac
trap 'rm -rf -- "$TMP"' EXIT
mkdir -p "$TMP/rust/spec" "$TMP/spec" || exit 1
cp -R "$HIER" "$TMP/rust/spec/protokollzeile" || exit 1
cp -R "$WURZEL/spec/protokoll" "$TMP/spec/protokoll" || exit 1

mutanten="$(grep -o -E "ST_MUTANT [!=]== 'S[0-9]+'" "$MODELL" | grep -o -E 'S[0-9]+' | sort -u -V | tr '\n' ' ' | sed 's/ $//')"
fehler=0
for m in $PFLICHT; do
  case " $mutanten " in *" $m "*) ;; *) echo "FUND $m steht nicht mehr in bau-faelle.mjs"; fehler=1 ;; esac
done

lauf() { # <mutant oder leer>
  local m="$1" rc=0 log="$TMP/lauf.log"
  ( cd "$TMP" && STELLE_MUTANT="$m" node rust/spec/protokollzeile/bau-faelle.mjs ) > "$log" 2>&1 || rc=$?
  if [ -z "$m" ]; then
    if [ "$rc" -eq 0 ]; then echo "ok   ohne Mutant rc=0"; return 0; fi
    echo "FUND ohne Mutant rc=$rc (erwartet 0)"; tail -n 5 "$log" | sed 's/^/    | /'; return 1
  fi
  if [ "$rc" -ne 0 ] && grep -q -E '^Error: .*Absicht' "$log"; then
    echo "ok   $m haelt den Erzeuger an (rc=$rc): $(grep -m 1 -E '^Error: ' "$log" | cut -c 1-120)"
    return 0
  fi
  echo "FUND $m rc=$rc: der Mutant bleibt unerkannt oder bricht an anderer Stelle ab"
  tail -n 5 "$log" | sed 's/^/    | /'
  return 1
}

lauf "" || fehler=1
for m in $mutanten; do
  lauf "$m" || fehler=1
done

n=$(printf '%s\n' $mutanten | grep -c .)
if [ "$fehler" = 0 ]; then
  echo "gegenprobe.sh: ein Lauf ohne Mutant gruen, $n Mutanten ($mutanten) je erkannt"
else
  echo "gegenprobe.sh: mindestens ein Lauf weicht ab" >&2
fi
exit "$fehler"
