#!/usr/bin/env python3
"""Adds the catalogue keys `einsicht.regel`, `einsicht.zwecke` and `einsicht.antrag_frist_ms` (contract section 15.1.4, A102,
A103) to the expected outputs that carry the message `Einstellungen` or the result of `sicht`, and nothing else. Same pattern as
`aufbewahrung-nachtragen.py`, which must have run before (its key is the anchor here).

Idempotent: a file that already carries the key stays byte-equal, so the script may run again on any later state (for example
after a merge with another branch that added other keys to the same files). It only adds; it never changes or removes a line
that is there. A file whose bytes are not reproduced exactly by its own JSON form is left alone and named (exit 1), so a manual
edit is never overwritten.

Files:
- `rust/crates/dienst/tests/erwartet/*.json` (sorted keys, indent 1): every map of settings, recognised by the key
  `protokoll.aufbewahrung_tage` whose value is an object with `wert`, `herkunft`, `aenderbar` and `grund`;
- `rust/spec/regelebenen/erwartet*/*.json` (order of the catalogue, indent 1): the same maps; the new keys go right after
  `protokoll.aufbewahrung_tage`, the last line of the table before them. `bau-faelle.py` builds the same result; this is the way
  back after a merge;
- `rust/crates/bruecke/tests/aussen/referenz/dienst_ref.py`: three tuples in `KATALOG_F2` after `effort.grenzen`, and the sha256
  of that file in `rust/crates/bruecke/tests/aussen/README.md`.

Each new entry takes `aenderbar` and `grund` from the sibling `kosten.auswertung` (an admin key only of the company, like the new
ones): a viewer who is an admin sees `true` and `null`, any other `false` and `nur_admin`. `wert` is the default and `herkunft` is
`firma`, since no expected output sets the new keys.

Usage: python3 rust/spec/regelebenen/einsicht-nachtragen.py [--pruefen]
  --pruefen  changes nothing; exit 1 if a file still lacks a key.
"""

import hashlib
import json
import pathlib
import re
import sys

NEU = {"einsicht.regel": "rolle-vier-augen", "einsicht.zwecke": ["pruefung", "vorfall", "auskunft"],
       "einsicht.antrag_frist_ms": 600000}
NACH = "protokoll.aufbewahrung_tage"
GESCHWISTER = "kosten.auswertung"
RUST = pathlib.Path(__file__).resolve().parents[2]


def ist_karte(o):
    """A map of settings: it holds the anchor key with the four fields of a value of `sicht`."""
    return (isinstance(o, dict) and isinstance(o.get(NACH), dict)
            and set(o[NACH]) == {"wert", "herkunft", "aenderbar", "grund"})


def eintrag(karte, wert):
    g = karte.get(GESCHWISTER)
    if not isinstance(g, dict):
        raise ValueError(f"map without {GESCHWISTER}")
    return {"aenderbar": g["aenderbar"], "grund": g["grund"], "herkunft": "firma", "wert": list(wert) if isinstance(wert, list) else wert}


def ergaenzen(o, sortiert):
    """Returns the value with the key added in every map that lacks it, and the number of additions."""
    n = 0
    if isinstance(o, dict):
        neu = {}
        for k, v in o.items():
            neu[k], m = ergaenzen(v, sortiert)
            n += m
        fehlen = [s for s in NEU if s not in neu] if ist_karte(neu) else []
        if fehlen:
            eintraege = {s: eintrag(neu, NEU[s]) for s in fehlen}
            if sortiert:
                neu.update(eintraege)
            else:
                # keep the order of the catalogue: right after the anchor key
                geordnet = {}
                for k, v in neu.items():
                    geordnet[k] = v
                    if k == NACH:
                        geordnet.update(eintraege)
                neu = geordnet
            n += 1
        return neu, n
    if isinstance(o, list):
        aus = []
        for v in o:
            w, m = ergaenzen(v, sortiert)
            aus.append(w)
            n += m
        return aus, n
    return o, 0


def json_text(o, sortiert):
    return json.dumps(o, indent=1, sort_keys=sortiert, ensure_ascii=False) + "\n"


def datei(pfad, sortiert, pruefen):
    """0 when nothing is to do, 1 when the key was added (or is missing with --pruefen), 2 when the file is left alone."""
    text = pfad.read_text(encoding="utf-8")
    if NACH not in text:
        return 0
    wert = json.loads(text)
    if json_text(wert, sortiert) != text:
        print(f"left alone (own form differs): {pfad.relative_to(RUST)}")
        return 2
    neu, n = ergaenzen(wert, sortiert)
    if n == 0:
        return 0
    if not pruefen:
        pfad.write_text(json_text(neu, sortiert), encoding="utf-8")
    return 1


ZEILE_F2 = ('("einsicht.antrag_frist_ms", 600000, False, "nur_admin"), ("einsicht.regel", "rolle-vier-augen", False, "nur_admin"), '
            '("einsicht.zwecke", ["pruefung", "vorfall", "auskunft"], False, "nur_admin")')
NACH_F2 = '("effort.grenzen", [], False, "nur_admin"),'


def referenz(pruefen):
    ref = RUST / "crates/bruecke/tests/aussen/referenz/dienst_ref.py"
    readme = RUST / "crates/bruecke/tests/aussen/README.md"
    text = ref.read_text(encoding="utf-8")
    geaendert = 0
    if ZEILE_F2 not in text:
        if text.count(NACH_F2) != 1:
            print("left alone: KATALOG_F2 without exactly one line of effort.grenzen")
            return 2
        geaendert = 1
        if not pruefen:
            text = text.replace(NACH_F2, NACH_F2 + " " + ZEILE_F2 + ",", 1)
            ref.write_text(text, encoding="utf-8")
    alt_text = readme.read_text(encoding="utf-8")
    soll = hashlib.sha256(ref.read_bytes()).hexdigest()
    zeile = re.compile(r"(\| `referenz/dienst_ref\.py` \|.*\| `)([0-9a-f]{64})(` \|)")
    treffer = zeile.findall(alt_text)
    if len(treffer) != 1:
        print("left alone: README.md without exactly one row of referenz/dienst_ref.py")
        return 2
    if treffer[0][1] != soll:
        geaendert = 1
        if not pruefen:
            readme.write_text(zeile.sub(lambda m: m.group(1) + soll + m.group(3), alt_text), encoding="utf-8")
    return geaendert


def main():
    pruefen = sys.argv[1:] == ["--pruefen"]
    if sys.argv[1:] not in ([], ["--pruefen"]):
        print(__doc__)
        return 64
    ergebnisse = []
    for pfad in sorted((RUST / "crates/dienst/tests/erwartet").glob("*.json")):
        ergebnisse.append(datei(pfad, True, pruefen))
    for pfad in sorted((RUST / "spec/regelebenen").glob("erwartet*/*.json")):
        ergebnisse.append(datei(pfad, False, pruefen))
    ergebnisse.append(referenz(pruefen))
    ergaenzt = ergebnisse.count(1)
    print(f"{ergaenzt} files {'lack' if pruefen else 'got'} the keys, {ergebnisse.count(2)} left alone")
    if 2 in ergebnisse or (pruefen and ergaenzt):
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
