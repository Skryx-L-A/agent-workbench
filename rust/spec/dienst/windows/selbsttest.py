"""selbsttest.py: checks the two Windows runners of the packages on any system, without Windows (contract `dienst` section 21d).

  python3 -I -B selbsttest.py

It builds the runners of `dienst` and `bruecke` with `winpaket.laeufer_windows`, loads each as a module and replaces its function
`lauf` (the start of the check client) by a stand-in that answers from a table. A small set of three cases runs through `main`:
one green, one red and one that the list `nicht_anwendbar.json` of the test names. Checked: the summary line, the exit code, the
files `<vs>_ROT` and `<vs>_NA`, that the case of the list never starts, and that a list with an unknown name is a call error.

Counter-check: each mutant of the runner text below must turn at least one check red; a mutant that stays green is a finding.
Exit 0 all green and every mutant caught, 1 otherwise.
"""
from __future__ import annotations

import contextlib
import importlib.util
import io
import json
import os
import subprocess
import sys
import tempfile
from pathlib import Path

HIER = Path(__file__).resolve().parent
sys.path.insert(0, str(HIER))
import winpaket  # noqa: E402

RUST = HIER.parent.parent.parent
LAEUFER = {"DI": RUST / "crates" / "dienst" / "tests" / "werkzeug" / "test_aussen.py",
           "BR": RUST / "crates" / "bruecke" / "tests" / "aussen" / "test_aussen.py"}
VORSILBE = {"DI": "dl-", "BR": "bl-"}

# the mutants of the runner: (name, text in the Windows runner, replacement)
MUTANTEN = [
    ("nicht anwendbar zaehlt als gruen",
     "gruen = len(dateien) - len(rot) - len(uebersprungen)", "gruen = len(dateien) - len(rot)"),
    ("Fall der Liste laeuft doch",
     "            uebersprungen.append(d.stem)\n            print(f\"NA   {d.stem}: {na[d.stem]}\")\n            continue\n",
     "            uebersprungen.append(d.stem)\n            print(f\"NA   {d.stem}: {na[d.stem]}\")\n"),
    ("Liste wird nicht gelesen",
     "        na = nicht_anwendbar({d.stem for d in dateien})", "        na = {}"),
    ("unbekannter Name in der Liste gilt",
     "        if e[\"fall\"] not in alle or not e.get(\"grund\") or e[\"fall\"] in na:", "        if not e.get(\"grund\") or e[\"fall\"] in na:"),
    ("Fall der Liste zaehlt als rot",
     "            uebersprungen.append(d.stem)\n", "            uebersprungen.append(d.stem)\n            rot.append(d.stem)\n"),
]


def satz(ordner: Path) -> None:
    """Three cases with their expectations: `a_gruen`, `b_rot`, `c_na`."""
    (ordner / "faelle").mkdir(parents=True)
    (ordner / "erwartet").mkdir()
    for name in ("a_gruen", "b_rot", "c_na"):
        (ordner / "faelle" / (name + ".json")).write_text(json.dumps({"name": name}), encoding="utf-8")
        (ordner / "erwartet" / (name + ".json")).write_text(json.dumps({"exit": 0, "ausgabe": {"ok": True}}), encoding="utf-8")


def laden(text: str, ordner: Path, liste: list[str]):
    """The runner `text` as a module in `ordner`, next to its list `nicht_anwendbar.json` with the names `liste`."""
    (ordner / "test_aussen_win.py").write_text(text, encoding="utf-8")
    (ordner / "nicht_anwendbar.json").write_text(
        json.dumps({"faelle": [{"fall": n, "grund": "Probe", "quelle": "Probe"} for n in liste]}), encoding="utf-8")
    spec = importlib.util.spec_from_file_location("laeufer_probe_%d" % id(text), ordner / "test_aussen_win.py")
    modul = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(modul)
    return modul


def fahren(modul, vs: str, ordner: Path, namen: list[str]):
    """Runs `main` with the stand-in for `lauf`; returns (exit code, output, started cases, red file, na file)."""
    gestartet = []

    def lauf(befehl, env, limit):
        name = Path(befehl[-1]).stem
        gestartet.append(name)
        aus = b'{"ok": true}' if name != "b_rot" else b'{"ok": false}'
        return subprocess.CompletedProcess(befehl, 0, aus, b"")

    modul.lauf = lauf
    rot, na = ordner / "rot.txt", ordner / "na.txt"
    for f in (rot, na):
        if f.exists():
            f.unlink()
    alt = dict(os.environ)
    os.environ.update({vs + "_BIN": "probe.exe", vs + "_FAELLE": str(ordner / "satz"), vs + "_ROT": str(rot), vs + "_NA": str(na)})
    for k in (vs + "_NUR", vs + "_AUS", vs + "_ERSTROT"):
        os.environ.pop(k, None)
    puffer, fehler = io.StringIO(), io.StringIO()
    try:
        with contextlib.redirect_stdout(puffer), contextlib.redirect_stderr(fehler):
            code = modul.main(["test_aussen_win.py", *namen])
    finally:
        os.environ.clear()
        os.environ.update(alt)
    lesen = (lambda f: f.read_text(encoding="utf-8") if f.exists() else None)
    return code, puffer.getvalue() + fehler.getvalue(), gestartet, lesen(rot), lesen(na)


def pruefen(text: str, vs: str) -> list[str]:
    """All checks of one runner text; returns the failed checks (empty: green)."""
    rot = []
    with tempfile.TemporaryDirectory() as t:
        ordner = Path(t)
        satz(ordner / "satz")
        m = laden(text, ordner, ["c_na"])
        code, aus, gestartet, r, na = fahren(m, vs, ordner, [])
        if "1 gruen, 1 rot, 1 nicht anwendbar von 3 (satz)" not in aus:
            rot.append("Zusammenfassung mit drei Faellen: %r" % aus.strip().splitlines()[-1:])
        if code != 1:
            rot.append("Exitcode mit einem roten Fall: %r statt 1" % code)
        if "c_na" in gestartet:
            rot.append("der Fall der Liste wurde gestartet")
        if r != "b_rot\n":
            rot.append("%s_ROT: %r statt 'b_rot'" % (vs, r))
        if na != "c_na\n":
            rot.append("%s_NA: %r statt 'c_na'" % (vs, na))
        if "NA   c_na: Probe" not in aus:
            rot.append("keine Zeile NA fuer c_na")
        code, aus, gestartet, r, na = fahren(m, vs, ordner, ["a_gruen", "c_na"])
        if code != 0 or "1 gruen, 0 rot, 1 nicht anwendbar von 2 (satz)" not in aus:
            rot.append("ohne roten Fall: Exitcode %r, %r" % (code, aus.strip().splitlines()[-1:]))
        m = laden(text, ordner, ["gibt_es_nicht"])
        code, aus, gestartet, r, na = fahren(m, vs, ordner, [])
        if code != 2 or gestartet:
            rot.append("Liste mit unbekanntem Namen: Exitcode %r, %d gestartet" % (code, len(gestartet)))
    return rot


def main() -> int:
    fehler = 0
    for vs, quelle in LAEUFER.items():
        text = winpaket.laeufer_windows(quelle.read_text(encoding="utf-8"), vs, VORSILBE[vs])
        befund = pruefen(text, vs)
        print("%s Laeufer: %s" % (vs, "gruen" if not befund else "ROT " + "; ".join(befund)))
        fehler += bool(befund)
        for name, a, b in MUTANTEN:
            if text.count(a) != 1:
                print("%s Mutant %r: Stelle %d mal statt 1" % (vs, name, text.count(a)))
                fehler += 1
                continue
            befund = pruefen(text.replace(a, b), vs)
            if befund:
                print("%s Mutant %r: rot (%s)" % (vs, name, befund[0]))
            else:
                print("%s Mutant %r: UEBERLEBT" % (vs, name))
                fehler += 1
    print("selbsttest: %s" % ("gruen" if not fehler else "%d Befunde" % fehler))
    return 1 if fehler else 0


if __name__ == "__main__":
    sys.exit(main())
