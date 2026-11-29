"""winpaket.py: the shared part of the two package builders `paket.py` (contract `dienst`, section 21d; contract `bruecke`, section 17).

A package builder makes the Windows copy of the outside cases of a contract from the files in the crate, which stay unchanged: the
check client and the runner become Windows copies by fixed text replacements, the cases and the expectations are copied byte for
byte. Every replacement must match exactly as often as it says, otherwise the builder stops with exit 1: a check client that changed
under Linux makes the builder red instead of a Windows copy that silently lacks a step. Standard library only.
"""
from __future__ import annotations

import json
import shutil
import sys
from pathlib import Path

HIER = Path(__file__).resolve().parent


class Passt(Exception):
    """A replacement did not match as often as it says."""


class Text:
    """A source text and its replacements; `r` replaces `a` by `b` and demands exactly `n` matches."""

    def __init__(self, name: str, text: str):
        self.name, self.s = name, text

    def r(self, a: str, b: str, n: int | None = 1) -> None:
        k = self.s.count(a)
        if (n is None and k == 0) or (n is not None and k != n):
            raise Passt("%s: %d statt %s Treffer: %r" % (self.name, k, "mindestens 1" if n is None else n, a[:90]))
        self.s = self.s.replace(a, b)

    def zwischen(self, anfang: str, ende: str, neu: str) -> None:
        """Replaces everything from `anfang` (included) up to `ende` (excluded) by `neu`; both must occur once."""
        for t in (anfang, ende):
            if self.s.count(t) != 1:
                raise Passt("%s: %d statt 1 Treffer: %r" % (self.name, self.s.count(t), t[:90]))
        i, j = self.s.index(anfang), self.s.index(ende)
        self.s = self.s[:i] + neu + self.s[j:]


def laeufer_windows(quelle: str, vs: str, tmp_vorsilbe: str) -> str:
    """The Windows copy of a runner `test_aussen.py` (variables with the prefix `vs`, `DI` or `BR`).

    Changes: the process tree of the check client ends with `taskkill /T /F` instead of the process group; `<vs>_AUS=<folder>` keeps the
    output of every case; the cases of `nicht_anwendbar.json` next to the runner are not run and count apart, never as green."""
    t = Text("test_aussen.py", quelle)
    t.zwischen("def gruppe_beenden(pgid):", "def kurz(x):", '''def baum_beenden(pid):
    """Ends the process `pid` and every process below it (Windows: `taskkill /T /F`)."""
    subprocess.run(["taskkill", "/T", "/F", "/PID", str(pid)], capture_output=True)


def lauf(befehl, env, limit):
    """Runs the check client with its own throw-away base folder; raises TimeoutExpired after `limit` seconds."""
    basis = tempfile.mkdtemp(prefix="%(tmp)s", dir=env.get("%(vs)s_TMP") or None)
    p = subprocess.Popen(befehl, stdout=subprocess.PIPE, stderr=subprocess.PIPE, env=dict(env, %(vs)s_TMP=basis),
                         creationflags=subprocess.CREATE_NEW_PROCESS_GROUP)
    try:
        out, err = p.communicate(timeout=limit)
    except subprocess.TimeoutExpired:
        baum_beenden(p.pid)
        try:
            p.communicate(timeout=5)
        except subprocess.TimeoutExpired:
            p.kill()
        raise
    finally:
        baum_beenden(p.pid)
        shutil.rmtree(basis, ignore_errors=True)
    return subprocess.CompletedProcess(befehl, p.returncode, out, err)


def nicht_anwendbar(alle):
    """The cases that do not apply under Windows (`nicht_anwendbar.json` next to this file): {name: reason}. A name that is no case
    of the set, a missing reason or a second entry of a name is a call error: a stale list would hide nothing, but it would no longer
    say what it hides."""
    liste = json.loads((Path(__file__).resolve().parent / "nicht_anwendbar.json").read_text(encoding="utf-8"))
    na = {}
    for e in liste["faelle"]:
        if e["fall"] not in alle or not e.get("grund") or e["fall"] in na:
            raise SystemExit("nicht_anwendbar.json: Eintrag %%r passt nicht zum Satz" %% (e["fall"],))
        na[e["fall"]] = e["grund"]
    return na


''' % {"tmp": tmp_vorsilbe, "vs": vs})
    t.r('''    dateien = sorted((basis / "faelle").glob("*.json"))
''', '''    dateien = sorted((basis / "faelle").glob("*.json"))
    try:
        na = nicht_anwendbar({d.stem for d in dateien})
    except SystemExit as e:
        print(e, file=sys.stderr)
        return 2
''')
    t.r('''    rot = []
    for d in dateien:
''', '''    rot, uebersprungen = [], []
    for d in dateien:
        if d.stem in na:
            uebersprungen.append(d.stem)
            print(f"NA   {d.stem}: {na[d.stem]}")
            continue
''')
    t.r('''        grund = None
        if p.returncode != erw["exit"]:''', '''        grund = None
        if os.environ.get("%s_AUS"):
            Path(os.environ["%s_AUS"], d.stem + ".txt").write_bytes(b"rc %%d\\n" %% p.returncode + p.stdout + b"\\n--stderr--\\n" + p.stderr)
        if p.returncode != erw["exit"]:''' % (vs, vs))
    t.r('''    print(f"{len(dateien) - len(rot)} gruen, {len(rot)} rot von {len(dateien)} ({basis.name})")''',
        '''    gruen = len(dateien) - len(rot) - len(uebersprungen)
    print(f"{gruen} gruen, {len(rot)} rot, {len(uebersprungen)} nicht anwendbar von {len(dateien)} ({basis.name})")
    if os.environ.get("%s_NA"):
        Path(os.environ["%s_NA"]).write_text("".join(f"{n}\\n" for n in uebersprungen), encoding="utf-8")''' % (vs, vs))
    return t.s


def liste_pruefen(datei: Path, faelle: Path) -> list[str]:
    """Checks `nicht_anwendbar.json` against the case folder: every name a case, every entry with a reason and a source in the
    contract, no name twice. Returns the names."""
    liste = json.loads(datei.read_text(encoding="utf-8"))
    alle = {p.stem for p in faelle.glob("*.json")}
    namen = []
    for e in liste["faelle"]:
        if set(e) != {"fall", "grund", "quelle"} or not e["grund"] or not e["quelle"]:
            raise Passt("%s: Eintrag %r braucht genau fall, grund und quelle" % (datei.name, e))
        if e["fall"] not in alle:
            raise Passt("%s: %r ist kein Fall unter %s" % (datei.name, e["fall"], faelle))
        if e["fall"] in namen:
            raise Passt("%s: %r steht zweimal" % (datei.name, e["fall"]))
        namen.append(e["fall"])
    return namen


def kopieren(quelle: Path, ziel: Path) -> int:
    """Copies the folder `quelle` byte for byte to `ziel` (which must not exist); returns the number of files."""
    shutil.copytree(quelle, ziel)
    return sum(1 for p in ziel.rglob("*") if p.is_file())


def ziel_anlegen(argv: list[str]) -> Path | None:
    """The target of `paket.py <ziel>`, or None for `paket.py --pruefe`; a target that exists is a call error (exit 2)."""
    if argv[1:] == ["--pruefe"]:
        return None
    if len(argv) != 2 or argv[1].startswith("-"):
        print("Aufruf: paket.py <ziel> | paket.py --pruefe", file=sys.stderr)
        raise SystemExit(2)
    ziel = Path(argv[1])
    if ziel.exists():
        print("paket.py: %s besteht schon" % ziel, file=sys.stderr)
        raise SystemExit(2)
    return ziel


def schreiben(ziel: Path, name: str, text: str) -> None:
    with open(ziel / name, "w", encoding="utf-8", newline="\n") as h:
        h.write(text)


def json_kurz(x) -> str:
    return json.dumps(x, ensure_ascii=False, sort_keys=True)
