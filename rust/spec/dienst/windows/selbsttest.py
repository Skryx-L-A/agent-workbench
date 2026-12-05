"""selbsttest.py: checks the two Windows runners of the packages on any system, without Windows (contract `dienst` section 21d).

  python3 -I -B selbsttest.py

It builds the runners of `dienst` and `bruecke` with `winpaket.laeufer_windows`, loads each as a module and replaces its function
`lauf` (the start of the check client) by a stand-in that answers from a table. A small set of three cases runs through `main`:
one green, one red and one that the list `nicht_anwendbar.json` of the test names. Checked: the summary line, the exit code, the
files `<vs>_ROT` and `<vs>_NA`, that the case of the list never starts, and that a list with an unknown name is a call error.

Counter-check: each mutant of the runner text below must turn at least one check red; a mutant that stays green is a finding.
Exit 0 all green and every mutant caught, 1 otherwise.

The local way under Windows (named pipe): `win_anpassung.py` is loaded with a stand-in for `ctypes.WinDLL`; the pump, the occupying of the
way and the check that the pipe is gone run on in-memory ends, and the Windows copy of the check client must hold the four calls.

`lauf.stelle` under Windows: the SID of a virtual service account is checked against two known answers of `peerkanal::Sid::dienst`, the Unix
form of the key becomes the Windows form, every other form stays.
"""
from __future__ import annotations

import contextlib
import importlib.util
import io
import json
import os
import socket
import subprocess
import sys
import tempfile
from pathlib import Path
from unittest import mock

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


# ---------- the local way under Windows (named pipe): the replacements in the Windows copy and the logic of `win_anpassung.py`
WIN_ANPASSUNG = HIER / "win_anpassung.py"

# the mutants of `win_anpassung.py` for the local way: (name, text, replacement); each must turn a check below red
LOKAL_MUTANTEN = [
    ("die Pumpe gibt nichts an den Socket", "                sock.sendall(daten)\n                tat = True", "                tat = True"),
    ("die Pumpe schreibt nichts in die Pipe", "                ea.schreiben(daten)\n    except OSError:", "                pass\n    except OSError:"),
    ("die Pumpe schliesst die Pipe nicht", "        ea.schliessen()\n        sock.close()", "        sock.close()"),
    ("die Pumpe schliesst den Socket nicht", "        ea.schliessen()\n        sock.close()", "        ea.schliessen()"),
    ("das Belegen ist nicht die erste Instanz", "PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE", "PIPE_ACCESS_DUPLEX"),
    ("das Belegen gilt auch ohne den Eintrag", 'or kanal + ".sock" not in unter', "or False"),
    ("die eigene Belegung gilt als entfernt", "    if kanal in _BELEGT:\n        return False", "    if kanal in _BELEGT:\n        return True"),
    ("das Freigeben schliesst nichts", "        k32.CloseHandle(h)\n    _BELEGT.clear()", "        pass\n    _BELEGT.clear()"),
    ("fehlende Pipe heisst nicht entfernt", "return ctypes.get_last_error() != 2", "return True"),
]


# the mutants of `win_anpassung.py` for `lauf.stelle`: (name, text, replacement); each must turn `stelle_pruefen` red
STELLE_MUTANTEN = [
    ("die SID wird nicht gross geschrieben", "hashlib.sha1(name.upper()", "hashlib.sha1(name"),
    ("die SID liest big endian", 'struct.unpack("<5I", h)', 'struct.unpack(">5I", h)'),
    ("die SID nimmt UTF-8", 'encode("utf-16-le")', 'encode("utf-8")'),
    ("die Form bleibt unter Unix-Form", 'lauf["stelle"] = neu', "pass"),
    ("der Ordner bleibt", '"ordner" in st:', "True:"),
    ("auch eine falsche Form wird ersetzt", 'set(st["erwartet"]) == {"uid"}', "True"),
    ("der Nachweis geht verloren", '        if "nachweis" in st:\n            neu["nachweis"] = st["nachweis"]\n', ""),
    ("die Stelle ist ein anderes Konto", 'dienst_sid("wb-stelle")', 'dienst_sid("wb-halter")'),
]


def win_anpassung_laden(text: str):
    """`win_anpassung.py` under any system: the calls of `ctypes.WinDLL` are answered by a stand-in, so only the logic runs."""
    kern = mock.MagicMock()
    kern.WSAStartup.return_value = 0
    with mock.patch("ctypes.WinDLL", create=True, return_value=kern), mock.patch.dict(os.environ, {"USERNAME": "probe"}):
        with tempfile.TemporaryDirectory() as t:
            datei = Path(t) / "win_anpassung_probe.py"
            datei.write_text(text, encoding="utf-8")
            spec = importlib.util.spec_from_file_location("win_anpassung_probe_%d" % id(text), datei)
            modul = importlib.util.module_from_spec(spec)
            spec.loader.exec_module(modul)
    modul.k32 = kern
    return modul, kern


class AttrappeEA:
    """The end of a pipe in memory: what the service sends comes from `eingang`, what the check client sends lands in `ausgang`."""

    def __init__(self, eingang=b"", kaputt=False):
        self.eingang, self.ausgang, self.zu, self.kaputt = bytearray(eingang), bytearray(), False, kaputt

    def verfuegbar(self):
        return -1 if self.kaputt and not self.eingang else len(self.eingang)

    def lesen(self, hoechstens):
        d = bytes(self.eingang[:hoechstens])
        del self.eingang[:hoechstens]
        return d

    def schreiben(self, daten):
        self.ausgang += daten

    def schliessen(self):
        self.zu = True


def lokal_pruefen(text: str) -> list[str]:
    """The checks of the local way on the text of `win_anpassung.py`; returns the failed checks (empty: green)."""
    rot = []
    w, kern = win_anpassung_laden(text)
    # the pump: pipe to socket and back, an end of the check client ends the pipe, an end of the pipe ends the socket
    import threading
    a, b = socket.socketpair()
    ea = AttrappeEA(b"pk1\n")
    t = threading.Thread(target=w.pumpe, args=(ea, b), daemon=True)
    t.start()
    a.settimeout(5)
    try:
        if a.recv(4) != b"pk1\n":
            rot.append("Pumpe: die Antwort der Pipe kommt nicht am Socket an")
        a.sendall(b"hallo")
        for _ in range(500):
            if bytes(ea.ausgang) == b"hallo":
                break
            threading.Event().wait(0.01)
        if bytes(ea.ausgang) != b"hallo":
            rot.append("Pumpe: was der Socket sendet, kommt nicht in der Pipe an: %r" % bytes(ea.ausgang))
        a.close()
        t.join(5)
        if t.is_alive() or not ea.zu:
            rot.append("Pumpe: das Ende des Sockets schliesst die Pipe nicht")
    except OSError as e:
        rot.append("Pumpe: %r" % (e,))
    a, b = socket.socketpair()
    ea = AttrappeEA(b"x", kaputt=True)
    t = threading.Thread(target=w.pumpe, args=(ea, b), daemon=True)
    t.start()
    a.settimeout(5)
    try:
        if a.recv(1) != b"x" or a.recv(1) != b"":
            rot.append("Pumpe: das Ende der Pipe schliesst den Socket nicht")
    except OSError as e:
        rot.append("Pumpe: Ende der Pipe: %r" % (e,))
    t.join(5)
    if t.is_alive() or not ea.zu:
        rot.append("Pumpe: das Ende der Pipe wird nicht beendet")
    a.close()
    # occupying the way: the first instance of the same name, only for a case with the entry `<kanal>.sock`
    kern.CreateNamedPipeW.return_value = 77
    w.lokal_belegen(None, ["fenster.sock"])
    w.lokal_belegen({"kanal": "fenster"}, [])
    w.lokal_belegen({"kanal": "fenster"}, ["anders.sock"])
    if kern.CreateNamedPipeW.call_count:
        rot.append("Belegen: ein Fall ohne den Eintrag haelt die Pipe")
    w.lokal_belegen({"kanal": "fenster"}, ["fenster.sock"])
    if kern.CreateNamedPipeW.call_count != 1:
        rot.append("Belegen: der Fall mit dem Eintrag haelt die Pipe nicht")
    else:
        name, offen = kern.CreateNamedPipeW.call_args[0][:2]
        if name != "\\\\.\\pipe\\fenster":
            rot.append("Belegen: Name %r" % name)
        if not offen & w.FILE_FLAG_FIRST_PIPE_INSTANCE:
            rot.append("Belegen: nicht die erste Instanz, der Dienst koennte eine zweite machen")
    if w.lokal_entfernt("fenster") is not False:
        rot.append("Entfernt: die eigene Belegung gilt als entfernt")
    w.lokal_freigeben()
    if kern.CloseHandle.call_args is None or kern.CloseHandle.call_args[0][0] != 77:
        rot.append("Freigeben: die Pipe wird nicht geschlossen")
    # the pipe is gone: `WaitNamedPipeW` fails with ERROR_FILE_NOT_FOUND (2); a pipe that is there answers or times out (121)
    kern.WaitNamedPipeW.return_value = 0
    with mock.patch("ctypes.get_last_error", create=True, side_effect=[121, 2]):
        if w.lokal_entfernt("fenster") is not True:
            rot.append("Entfernt: eine Pipe, die verschwindet, gilt nicht als entfernt")
    with mock.patch("ctypes.get_last_error", create=True, return_value=2):
        if w.lokal_entfernt("fenster") is not True:
            rot.append("Entfernt: keine Pipe gilt nicht als entfernt")
    return rot



def stelle_pruefen(text: str) -> list[str]:
    """The checks of `lauf.stelle` under Windows on the text of `win_anpassung.py`; returns the failed checks (empty: green)."""
    import copy
    rot = []
    w, _ = win_anpassung_laden(text)
    # the SID is the rule of `RtlCreateServiceSid`; two known answers of `peerkanal::Sid::dienst` (crate `peerkanal`, tests of `kennung.rs`)
    bekannt = {"trustedinstaller": "S-1-5-80-956008885-3418522649-1831038044-1853292631-2271478464",
               "wb-plattform": "S-1-5-80-3008460381-3285883375-3225195253-229837603-2978416923"}
    for name, soll in bekannt.items():
        if w.dienst_sid(name) != soll:
            rot.append("dienst_sid(%r) ist %r statt %r" % (name, w.dienst_sid(name), soll))
    if w.STELLE_SID != w.dienst_sid("wb-stelle") or w.STELLE_SID != "S-1-5-80-4143150232-4168335235-3987760852-921345538-1142926125":
        rot.append("STELLE_SID: %r" % w.STELLE_SID)
    unix = {"lauf": {"stelle": {"erwartet": {"uid": 0}, "ordner": "/a/b"}, "x": 1}, "y": 2}
    neu = w.start_fuer_windows(copy.deepcopy(unix))
    if neu != {"lauf": {"stelle": {"erwartet": {"sid": w.STELLE_SID}}, "x": 1}, "y": 2}:
        rot.append("Unix-Form wird nicht zur Windows-Form: %r" % (neu,))
    mit = copy.deepcopy(unix)
    mit["lauf"]["stelle"]["nachweis"] = {"schluessel": "C:\\\\k", "konten": {}}
    if w.start_fuer_windows(mit)["lauf"]["stelle"] != {"erwartet": {"sid": w.STELLE_SID}, "nachweis": {"schluessel": "C:\\\\k", "konten": {}}}:
        rot.append("der Nachweis bleibt nicht")
    # every other form stays as the case wrote it: a case that wants an invalid key stays invalid
    for fremd in ({"lauf": {"stelle": {"erwartet": {"sid": "x"}}}}, {"lauf": {"stelle": {"erwartet": {"uid": 0, "x": 1}, "ordner": "/a"}}},
                  {"lauf": {"stelle": {"erwartet": {"uid": 0}}}}, {"lauf": {"stelle": "x"}}, {"lauf": {}}, {"lauf": 3}, {}, [], None):
        kopie = copy.deepcopy(fremd)
        if w.start_fuer_windows(kopie) != fremd:
            rot.append("eine fremde Form wurde veraendert: %r" % (fremd,))
    return rot


def lokal_text_pruefen() -> list[str]:
    """The Windows copy of the check client holds the four calls of the local way, once each, and is valid Python."""
    import paket
    rot = []
    text = paket.pruefclient_windows((paket.WERKZEUG / "pruefclient.py").read_text(encoding="utf-8"))
    for aufruf in ("win.lokal_verbinden(kanal)", "win.lokal_belegen(", "win.lokal_freigeben()", "win.lokal_entfernt(lokal[\"kanal\"])"):
        if text.count(aufruf) != 1:
            rot.append("Windows-Kopie: %d mal %s statt 1" % (text.count(aufruf), aufruf))
    if text.count("win.start_fuer_windows(self.ersetze(self.fall[\"start\"]))") != 1:
        rot.append("Windows-Kopie: die Startdatei wird nicht in die Windows-Form von lauf.stelle gesetzt")
    for alt in ('ziel = os.path.join(self.pfad_ordner, kanal + ".sock")',):
        if alt not in text:
            rot.append("Windows-Kopie: der Pfad des Sockets fehlt fuer die anderen Wege: %s" % alt)
    if "os.path.lexists(os.path.join(self.pfad_ordner, lokal" in text:
        rot.append("Windows-Kopie: lokal_entfernt sucht noch die Datei")
    try:
        compile(text, "pruefclient_win.py", "exec")
    except SyntaxError as e:
        rot.append("Windows-Kopie ist kein gueltiges Python: %s" % e)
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
    quelle = WIN_ANPASSUNG.read_text(encoding="utf-8")
    befund = lokal_pruefen(quelle) + lokal_text_pruefen()
    print("Lokaler Weg (Named Pipe): %s" % ("gruen" if not befund else "ROT " + "; ".join(befund)))
    fehler += bool(befund)
    for name, a, b in LOKAL_MUTANTEN:
        if quelle.count(a) != 1:
            print("Lokaler Weg, Mutant %r: Stelle %d mal statt 1" % (name, quelle.count(a)))
            fehler += 1
            continue
        befund = lokal_pruefen(quelle.replace(a, b))
        if befund:
            print("Lokaler Weg, Mutant %r: rot (%s)" % (name, befund[0]))
        else:
            print("Lokaler Weg, Mutant %r: UEBERLEBT" % name)
            fehler += 1
    befund = stelle_pruefen(quelle)
    print("lauf.stelle unter Windows: %s" % ("gruen" if not befund else "ROT " + "; ".join(befund)))
    fehler += bool(befund)
    for name, a, b in STELLE_MUTANTEN:
        if quelle.count(a) != 1:
            print("lauf.stelle, Mutant %r: Stelle %d mal statt 1" % (name, quelle.count(a)))
            fehler += 1
            continue
        befund = stelle_pruefen(quelle.replace(a, b))
        if befund:
            print("lauf.stelle, Mutant %r: rot (%s)" % (name, befund[0]))
        else:
            print("lauf.stelle, Mutant %r: UEBERLEBT" % name)
            fehler += 1
    print("selbsttest: %s" % ("gruen" if not fehler else "%d Befunde" % fehler))
    return 1 if fehler else 0


if __name__ == "__main__":
    sys.exit(main())
