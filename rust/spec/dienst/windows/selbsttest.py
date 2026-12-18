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

`UnixSocket.bind`: the address and the error of `ws2_32.bind` as for `connect`, on the same stand-in for `ctypes.WinDLL`.

`SystemRoot` in the expectation (section 21g): `erwartung_systemroot` adds the entry of the system to every line `ENV={...}` of the child and
raises every line `ANZAHL=<n>` by one; exactly the 16 expectations of the repo that name the environment of the child change. Counter-checks: a
different value, a different name and a missing entry are not the expectation.

The own account: `eigenes_konto` runs against a stand-in of the token calls (`OpenProcessToken`, `GetTokenInformation`, `ConvertSidToStringSidW`,
`LookupAccountSidW`) that works on real memory: name `DOMAIN\\name` and SID as the service forms them, the environment (`USERDOMAIN`) is no
source, the handle is closed and the SID text freed. `wer_ersetzen` and the mapping of the expectations (`werform.py`): `sid` becomes `@sid`
only when it is the own one, `uid` must stay `null`, an unknown form of the placeholder is `Passt`.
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
    ("alle Bahnen nehmen denselben Pipe-Namen", "    return kanal[:1] + text\n", "    return kanal\n"),
    ("das Verbinden nimmt den Namen des Falls", "    pfad = PIPE + lokal_name(kanal)\n    h = ", "    pfad = PIPE + kanal\n    h = "),
    ("das Belegen nimmt den Namen des Falls", "k32.CreateNamedPipeW(PIPE + lokal_name(kanal), ", "k32.CreateNamedPipeW(PIPE + kanal, "),
    ("das Entfernen fragt nach dem Namen des Falls", "    pfad = PIPE + lokal_name(kanal)\n    ende", "    pfad = PIPE + kanal\n    ende"),
    ("ein verbotener Name wird ersetzt", 'not re.fullmatch(r"[a-z0-9][a-z0-9._-]{0,63}", kanal)', "False"),
    ("der Name des Dienstes wird ersetzt", 'dienst.get("name") == kanal + ".sock"', "False"),
    ("die Startdatei behaelt den Namen des Falls", "lokal=dict(lokal, kanal=lokal_name(kanal))", "lokal=dict(lokal)"),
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
    # the name of the pipe: another one for each process, never longer than `fenster`, always the form of a channel
    with mock.patch("os.getpid", return_value=4808):
        eins = w.lokal_name("fenster")
    with mock.patch("os.getpid", return_value=99999999):
        zwei = w.lokal_name("fenster")
    if (eins, zwei) != ("f3pk", "f1njchr"):
        rot.append("Name der Pipe: %r und %r" % (eins, zwei))
    # the start file gets that name; what the service must refuse stays, and the case itself is not changed
    fall = {"socket": {"name": "dienst.sock"}, "lokal": {"kanal": "fenster"}, "x": 1}
    if w.lokal_setzen(fall) != {"socket": {"name": "dienst.sock"}, "lokal": {"kanal": w.lokal_name("fenster")}, "x": 1}:
        rot.append("Startdatei: lokal.kanal ist %r" % w.lokal_setzen(fall)["lokal"])
    if fall["lokal"] != {"kanal": "fenster"}:
        rot.append("Startdatei: der Fall selbst ist veraendert")
    for lokal in ({"kanal": "Fenster"}, {"kanal": "dienst"}, {"kanal": ""}, {"kanal": 7}, {}, [], None):
        bleibt = {"socket": {"name": "dienst.sock"}, "lokal": lokal}
        if w.lokal_setzen(bleibt) != bleibt:
            rot.append("Startdatei: %r wird ersetzt" % (lokal,))
    if w.lokal_setzen({"x": 1}) != {"x": 1}:
        rot.append("Startdatei: ohne lokal geaendert")
    # connecting asks for that name
    kern.CreateFileW.return_value = None
    with mock.patch("ctypes.get_last_error", create=True, return_value=2):
        try:
            w.lokal_verbinden("fenster")
            rot.append("Verbinden: ohne Pipe kein Fehler")
        except FileNotFoundError:
            pass
    if kern.CreateFileW.call_args[0][0] != "\\\\.\\pipe\\" + w.lokal_name("fenster"):
        rot.append("Verbinden: Name %r" % kern.CreateFileW.call_args[0][0])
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
        if name != "\\\\.\\pipe\\" + w.lokal_name("fenster"):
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
    if kern.WaitNamedPipeW.call_args[0][0] != "\\\\.\\pipe\\" + w.lokal_name("fenster"):
        rot.append("Entfernt: Name %r" % kern.WaitNamedPipeW.call_args[0][0])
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


# ---------- `lauf.gespraeche` at F1 (contract `dienst`, addendum 10.12.2026 point 7): the branch of `start_fuer_windows` and the rule of the mark
# the mutants of `win_anpassung.py` for F1: (name, text, replacement); each must turn `gespraeche_pruefen` red
GESPRAECHE_MUTANTEN = [
    ("gespraeche geht nie nach F1", '        lauf["gespraeche"], lauf["laufkonfig"] = gespraeche_nach_f1(gs)', "        pass"),
    ("auch mit laufkonfig nach F1", 'and "laufkonfig" not in lauf:', ":"),
    ("auch ein relativer Text nach F1", 'and gs.startswith("/") and', "and"),
    ("F1 ohne Marke wird entfernt", "    if not os.path.isfile(marke):\n        raise", "    if False:\n        raise"),
    ("die Marke bleibt nach dem Entfernen", "        raise OSError(\"F1 der Gespraeche: der Rest %s bleibt\" % pfad)\n    os.unlink(marke)",
     "        raise OSError(\"F1 der Gespraeche: der Rest %s bleibt\" % pfad)"),
    ("ein fremder Eintrag gilt als eigen", "return sorted(set(os.listdir(ebene)) - GS_EIGEN)", "return []"),
]


def gespraeche_pruefen(text: str) -> list[str]:
    """The checks of F1 on the text of `win_anpassung.py`; returns the failed checks (empty: green). `gespraeche_nach_f1` is replaced by
    a stand-in for the branch of `start_fuer_windows`; `_gs_weg` and `_gs_fremd` run on a throw-away folder (no Windows call on the way)."""
    import copy
    rot = []
    w, _ = win_anpassung_laden(text)
    gerufen = []
    w.gespraeche_nach_f1 = lambda wert: (gerufen.append(wert), ("/F1", "/b/lauf.json"))[1]
    start = {"lauf": {"gespraeche": "/b/gespraeche", "x": 1}, "pruefmodus": True}
    neu = w.start_fuer_windows(copy.deepcopy(start))
    if gerufen != ["/b/gespraeche"] or neu != {"lauf": {"gespraeche": "/F1", "laufkonfig": "/b/lauf.json", "x": 1}, "pruefmodus": True}:
        rot.append("gespraeche als Text mit / geht nicht nach F1: %r, gerufen %r" % (neu, gerufen))
    # with `laufkonfig`, as a relative text, as no text, or without the key: unchanged, and F1 stays untouched
    for fremd in ({"lauf": {"gespraeche": "/b/g", "laufkonfig": "/l.json"}}, {"lauf": {"gespraeche": "b/g"}}, {"lauf": {"gespraeche": 3}},
                  {"lauf": {"gespraeche": None}}, {"lauf": {}}, {}):
        gerufen.clear()
        if w.start_fuer_windows(copy.deepcopy(fremd)) != fremd or gerufen:
            rot.append("eine andere Form von gespraeche wurde veraendert: %r" % (fremd,))
    w._icacls = lambda *a: None
    with tempfile.TemporaryDirectory() as t:
        ebene = Path(t) / "agent-workbench"
        f1, marke = ebene / "gespraeche", ebene / w.GS_MARKE
        if w._gs_fremd(str(ebene)) != []:
            rot.append("ein fehlender Ordner agent-workbench hat fremde Eintraege")
        (f1 / "s-1").mkdir(parents=True)
        (ebene / w.GS_SPERRE).write_text("")
        if w._gs_fremd(str(ebene)) != []:
            rot.append("F1 und die Sperre gelten als fremd")
        # F1 without the mark: nothing goes
        try:
            w._gs_weg(str(f1), str(marke))
            rot.append("F1 ohne Marke wird ohne Fehler behandelt")
        except OSError as e:
            if "gehoert nicht dem Pruefclient" not in str(e):
                rot.append("F1 ohne Marke: falsche Meldung %r" % (str(e),))
        if not (f1 / "s-1").is_dir():
            rot.append("F1 ohne Marke wurde entfernt")
        # F1 with the mark: F1 and the mark go
        marke.write_text("x")
        w._gs_weg(str(f1), str(marke))
        if f1.exists() or marke.exists():
            rot.append("F1 mit Marke bleibt (F1 %s, Marke %s)" % (f1.exists(), marke.exists()))
        # a mark without F1 goes too
        marke.write_text("x")
        w._gs_weg(str(f1), str(marke))
        if marke.exists():
            rot.append("eine Marke ohne F1 bleibt")
        # anything of the product next to F1 is foreign
        (ebene / "lauf").mkdir()
        if w._gs_fremd(str(ebene)) != ["lauf"]:
            rot.append("ein Eintrag des Produkts gilt nicht als fremd: %r" % (w._gs_fremd(str(ebene)),))
    return rot


# ---------- `SystemRoot` in `lauf.env` and `kind.env` (contract `dienst` section 21g)
def systemroot_pruefen(text: str) -> list[str]:
    """The checks of `systemroot_setzen` and its call in `start_fuer_windows`; returns the failed checks (empty: green)."""
    import copy
    rot = []
    w, _ = win_anpassung_laden(text)
    start = {"lauf": {"env": {"A": "1", "systemroot": "D:\\x", "SYSTEMROOT": "y"}, "programm": "/p"},
             "kind": {"env": {}, "argv": ["/a"]}, "x": 1}
    soll = {"lauf": {"env": {"A": "1", "SystemRoot": "C:\\Windows"}, "programm": "/p"},
            "kind": {"env": {"SystemRoot": "C:\\Windows"}, "argv": ["/a"]}, "x": 1}
    if w.systemroot_setzen(copy.deepcopy(start), "C:\\Windows") != soll:
        rot.append("lauf.env und kind.env bekommen nicht genau ein SystemRoot: %r" % (w.systemroot_setzen(copy.deepcopy(start), "C:\\Windows"),))
    with mock.patch.dict(os.environ, {"SystemRoot": "C:\\Windows"}):
        if w.start_fuer_windows(copy.deepcopy(start)) != soll:
            rot.append("start_fuer_windows setzt SystemRoot nicht aus der Umgebung")
    # an `env` that is no object, a missing `env` and any other form stay as the case wrote them, so an invalid case stays invalid
    for fremd in ({"lauf": {"env": []}}, {"kind": {"env": "x"}}, {"lauf": {}}, {"kind": 3}, {"x": {"env": {}}}, {}, [], None):
        if w.systemroot_setzen(copy.deepcopy(fremd), "C:\\Windows") != fremd:
            rot.append("eine fremde Form wurde veraendert: %r" % (fremd,))
    return rot


SYSTEMROOT_MUTANTEN = [
    ("kind.env fehlt", 'for teil in ("lauf", "kind"):', 'for teil in ("lauf",):'),
    ("lauf.env fehlt", 'for teil in ("lauf", "kind"):', 'for teil in ("kind",):'),
    ("der alte Name bleibt", "                del env[name]\n", "                pass\n"),
    ("Gross/Klein des Namens zaehlt", 'if n.lower() == "systemroot"', 'if n == "SystemRoot"'),
    ("der Wert kommt nicht aus der Umgebung", 'env["SystemRoot"] = os.environ["SystemRoot"] if wert is None else wert', 'env["SystemRoot"] = wert'),
    ("start_fuer_windows ruft nicht", "    systemroot_setzen(start)\n", ""),
]


# ---------- `SystemRoot` in the expectation (contract `dienst` section 21g): the lines `ENV=` and `ANZAHL=` of the child
SYSTEMROOT_FAELLE = [
    "di12_kennung_start_json", "di12_marker_4096", "di12_marker_eine", "di12_marker_ohne_schluessel", "di12_marker_ordner_ohne_datei",
    "di12_marker_anfrage_abgelehnt", "di12_marker_geaendert_nach_dem_start", "di12_marker_ordner_fehlt",
    "di12_marker_ordner_ohne_datei_ohne_schluessel", "di12_marker_datei_fehlt", "di12_marker_zwei_sitzungen", "di12_starten_bericht",
    "di12_starten_groesste", "dil3_fortsetzen", "di8_umgebung_cwd", "di8_umgebung_cwd_vorgabe"]
ERWARTET_ORDNER = RUST / "crates" / "dienst" / "tests" / "erwartet"
ENV_OHNE = 'ENV={"LC_ALL":"C.UTF-8","PATH":"/usr/bin:/bin","TERM":"xterm-256color"}'
ENV_MIT = 'ENV={"LC_ALL":"C.UTF-8","PATH":"/usr/bin:/bin","SystemRoot":"C:\\\\WINDOWS","TERM":"xterm-256color"}'


def systemroot_erwartung_pruefen(text: str) -> list[str]:
    """`erwartung_systemroot`: the expectation in Windows form, strict on the value of the system; returns the failed checks."""
    import copy
    rot = []
    w, _ = win_anpassung_laden(text)
    if not hasattr(w, "erwartung_systemroot"):
        return ["win_anpassung.py kennt erwartung_systemroot nicht: die Erwartung hat kein SystemRoot"]
    erw = {"exit": 0, "ausgabe": {"ergebnisse": [{"ok": True}, {"abbild": {"groesse": [120, 14], "zeilen": ["BEREIT", ENV_OHNE, "CWD=/", "ANZAHL=4"]}}],
                                  "antwort": {"traeger_zeilen": {"s-1": [ENV_OHNE]}}, "text": "ENV und ANZAHL=4 im Satz", "n": 4}}
    soll = copy.deepcopy(erw)
    soll["ausgabe"]["ergebnisse"][1]["abbild"]["zeilen"] = ["BEREIT", ENV_MIT, "CWD=/", "ANZAHL=5"]
    soll["ausgabe"]["antwort"]["traeger_zeilen"]["s-1"] = [ENV_MIT]
    vorher = copy.deepcopy(erw)
    # the entry joins the object in the order of the child (sorted keys), the value is escaped as JSON, the count grows by one
    if w.erwartung_systemroot(erw, "C:\\WINDOWS") != soll:
        rot.append("die Erwartung bekommt SystemRoot und ANZAHL+1 nicht genau so: %r" % (w.erwartung_systemroot(erw, "C:\\WINDOWS"),))
    if erw != vorher:
        rot.append("die Erwartung der Eingabe wurde veraendert")
    with mock.patch.dict(os.environ, {"SystemRoot": "C:\\WINDOWS"}):
        if w.erwartung_systemroot(erw) != soll:
            rot.append("der Wert kommt nicht aus der Umgebung des Systems")
    # strict: the output of the child with another value, with another name or without the entry is not the expectation
    ist_anders = copy.deepcopy(soll)
    ist_anders["ausgabe"]["ergebnisse"][1]["abbild"]["zeilen"][1] = ENV_MIT.replace("C:\\\\WINDOWS", "C:\\\\Temp")
    ist_klein = copy.deepcopy(soll)
    ist_klein["ausgabe"]["ergebnisse"][1]["abbild"]["zeilen"][1] = ENV_MIT.replace("SystemRoot", "SYSTEMROOT")
    ist_ohne = copy.deepcopy(erw)
    ist_ohne["ausgabe"]["ergebnisse"][1]["abbild"]["zeilen"][3] = "ANZAHL=5"
    for was, ist in (("ein anderer Wert", ist_anders), ("ein anderer Name", ist_klein), ("ein fehlender Eintrag", ist_ohne), ("die alte Erwartung", erw)):
        if w.erwartung_systemroot(erw, "C:\\WINDOWS") == ist:
            rot.append("%s gilt als erwartet" % was)
    # a second mapping would write the entry twice: that is an error, not a silent second entry
    try:
        w.erwartung_systemroot(w.erwartung_systemroot(erw, "C:\\WINDOWS"), "C:\\WINDOWS")
        rot.append("eine Erwartung mit SystemRoot wird noch einmal abgebildet")
    except ValueError:
        pass
    # exactly the 16 cases of the repo change, no other expectation (ENV and ANZAHL stand only there)
    geaendert = sorted(e.stem for e in ERWARTET_ORDNER.glob("*.json")
                       if w.erwartung_systemroot(json.loads(e.read_text(encoding="utf-8")), "C:\\WINDOWS") != json.loads(e.read_text(encoding="utf-8")))
    if geaendert != sorted(SYSTEMROOT_FAELLE):
        rot.append("geaendert werden %d Erwartungen statt der 16 Faelle: %s" % (len(geaendert), sorted(set(geaendert) ^ set(SYSTEMROOT_FAELLE))))
    return rot


SYSTEMROOT_ERWARTUNG_MUTANTEN = [
    ("der Eintrag kommt nicht in ENV", '        env["SystemRoot"] = wert\n', "        pass\n"),
    ("ANZAHL waechst nicht", "int(m.group(1)) + 1", "int(m.group(1))"),
    ("der Wert kommt nicht aus der Umgebung", 'wert = os.environ["SystemRoot"] if wert is None else wert\n    if isinstance(erw, dict):', "wert = wert\n    if isinstance(erw, dict):"),
    ("die Schluessel sind nicht sortiert", "separators=(\",\", \":\"), sort_keys=True)", "separators=(\",\", \":\"))"),
    ("das Doppelte wird nicht erkannt", 'if any(n.lower() == "systemroot" for n in env):', "if False:"),
    ("Listen werden nicht besucht", "        return [erwartung_systemroot(v, wert) for v in erw]\n", "        return erw\n"),
    ("Objekte werden nicht besucht", "        return {k: erwartung_systemroot(v, wert) for k, v in erw.items()}\n", "        return erw\n"),
    ("ANZAHL im Satz wird auch geaendert", 're.fullmatch(r"ANZAHL=(\\d+)", erw)', 're.search(r"ANZAHL=(\\d+)", erw)'),
]


# ---------- `UnixSocket.bind`
BIND_MUTANTEN = [
    ("bind ruft connect", "if ws.bind(self.s, ctypes.byref(a), ctypes.sizeof(a)) != 0:", "if ws.connect(self.s, ctypes.byref(a), ctypes.sizeof(a)) != 0:"),
    ("bind prueft den Rueckgabewert nicht", "if ws.bind(self.s, ctypes.byref(a), ctypes.sizeof(a)) != 0:", "ws.bind(self.s, ctypes.byref(a), ctypes.sizeof(a))\n        if False:"),
    ("die Familie fehlt", "a.sun_family = AF_UNIX", "a.sun_family = 0"),
    ("ein zu langer Pfad wird gebunden", "if len(b) >= 108:", "if False:"),
    ("bind ohne argtypes", "ws.bind.argtypes = [SOCKET, ctypes.c_void_p, ctypes.c_int]\n", ""),
    ("Adresse belegt ist ein anderer Fehler", "    if code == 10048:\n", "    if False:\n"),
    ("der Pfad ist nicht UTF-8", 'b = pfad.encode("utf-8")', 'b = pfad.encode("utf-16-le")'),
]


def ohne_fehlercode(f):
    """`ctypes.get_last_error` exists only under Windows; the stand-in answers 0 unless a check sets another code."""
    def umhuellt(*a, **k):
        with mock.patch("ctypes.get_last_error", create=True, return_value=0):
            return f(*a, **k)
    umhuellt.__name__, umhuellt.__doc__ = f.__name__, f.__doc__
    return umhuellt


@ohne_fehlercode
def bind_pruefen(text: str) -> list[str]:
    """The checks of `UnixSocket.bind` on the text of `win_anpassung.py`; returns the failed checks (empty: green)."""
    rot = []
    w, kern = win_anpassung_laden(text)
    kern.WSASocketW.return_value = 5
    pfad = "C:\\t\\b0\\dl-x\\di-y\\ziellisten\\e\\a.sock"
    kern.bind.return_value = 0
    sk = w.UnixSocket()
    sk.bind(pfad)
    if kern.bind.call_count != 1 or kern.connect.call_count:
        rot.append("bind: %d Aufrufe von bind, %d von connect" % (kern.bind.call_count, kern.connect.call_count))
    else:
        h, adresse, groesse = kern.bind.call_args[0]
        a = adresse._obj
        if h != 5 or a.sun_family != 1 or a.sun_path != pfad.encode("utf-8") or groesse != w.ctypes.sizeof(w.SOCKADDR_UN):
            rot.append("bind: Socket %r, Familie %r, Pfad %r, Groesse %r" % (h, a.sun_family, a.sun_path, groesse))
    if kern.bind.argtypes != [w.SOCKET, w.ctypes.c_void_p, w.ctypes.c_int]:
        rot.append("bind: argtypes %r" % (kern.bind.argtypes,))
    # an error of bind is raised, with the mapping of `_fehler`
    kern.bind.return_value = -1
    for code, art, name in ((10048, OSError, "WSAEADDRINUSE"), (10013, PermissionError, "WSAEACCES"), (10049, FileNotFoundError, "AF_UNIX path")):
        with mock.patch("ctypes.get_last_error", create=True, return_value=code):
            try:
                w.UnixSocket().bind(pfad)
                rot.append("bind: der Fehler %d wird nicht ausgeloest" % code)
            except OSError as e:
                if type(e) is not art or e.args[0] != code or e.args[1] != name:
                    rot.append("bind: Fehler %d ist %r statt %s(%r)" % (code, e, art.__name__, name))
    # a path that does not fit `sun_path` never reaches the call
    kern.bind.reset_mock()
    kern.bind.return_value = 0
    try:
        w.UnixSocket().bind("C:\\" + "x" * 110)
        rot.append("bind: ein zu langer Pfad wird nicht abgelehnt")
    except OSError as e:
        if e.args[0] != 22 or kern.bind.call_count:
            rot.append("bind: zu langer Pfad: %r, %d Aufrufe" % (e, kern.bind.call_count))
    # `connect` stays as it was: the same address, the call `connect`
    kern.connect.return_value = 0
    w.UnixSocket().connect(pfad)
    if kern.connect.call_count != 1 or kern.connect.call_args[0][1]._obj.sun_path != pfad.encode("utf-8"):
        rot.append("connect: Adresse oder Aufruf haben sich geaendert")
    return rot


# ---------- the own account from the own token, `wer_ersetzen`, and the mapping of the expectations (`werform.py`)
KONTO_MUTANTEN = [
    ("TokenUser ist eine andere Klasse", "TOKEN_USER = 1\n", "TOKEN_USER = 2\n"),
    ("das Token wird ohne Leserecht geoeffnet", "TOKEN_QUERY = 0x0008\n", "TOKEN_QUERY = 0\n"),
    ("das Konto hat keine Domaene", '(domaene.value + "\\\\" + name.value) if domaene.value else name.value', "name.value"),
    ("Name vor Domaene", '(domaene.value + "\\\\" + name.value) if domaene.value else name.value', '(name.value + "\\\\" + domaene.value) if domaene.value else name.value'),
    ("ohne Domaene bleibt der Strich", '(domaene.value + "\\\\" + name.value) if domaene.value else name.value', 'domaene.value + "\\\\" + name.value'),
    ("das Konto kommt aus der Umgebung", '_KONTO = ((domaene.value + "\\\\" + name.value) if domaene.value else name.value, sid_text)',
     '_KONTO = (os.environ.get("USERDOMAIN", "") + "\\\\" + os.environ.get("USERNAME", ""), sid_text)'),
    ("die SID-Zeichenkette wird nicht freigegeben", "        k32.LocalFree(text.value)\n", "        pass\n"),
    ("das Token wird nicht geschlossen", "        k32.CloseHandle(token)\n", "        pass\n"),
    ("die SID liegt an einer anderen Stelle", "ctypes.c_void_p.from_buffer(puffer).value", "ctypes.c_void_p.from_buffer(puffer, 8).value"),
    ("ein Fehler von OpenProcessToken gilt nicht", "    if not adv.OpenProcessToken(", "    if False and not adv.OpenProcessToken("),
    ("das System ist ein anderes", '"system": "windows"}', '"system": "linux"}'),
    ("eigenes_wer nennt eine uid", '{"sid": sid, "name": name, "system": "windows"}', '{"uid": 0, "sid": sid, "name": name, "system": "windows"}'),
    ("die SID ist nie ein Platzhalter", '("sid", "@sid"), ', ""),
    ("jede SID wird ein Platzhalter", 'if k in eigen and w.get(k) == eigen[k]:', "if k in eigen:"),
]

WERFORM = HIER / "werform.py"
WERFORM_MUTANTEN = [
    ("die uid bleibt der Platzhalter", 'neu["uid"], neu["sid"] = None, SID', 'neu["uid"], neu["sid"] = UID, SID'),
    ("die sid wird nicht gesetzt", 'neu["uid"], neu["sid"] = None, SID', 'neu["uid"], neu["sid"] = None, None'),
    ("die uid wird eine Zahl", 'neu["uid"], neu["sid"] = None, SID', 'neu["uid"], neu["sid"] = 0, SID'),
    ("keine Restsuche", "    if _rest(neu):", "    if False:"),
    ("eine fremde Form gilt", "    if isinstance(w, dict) and (UID in w.values() or SID in w.values()):", "    if False:"),
    ("eine sid ohne null wird auch abgebildet", ' and "sid" in w and w["sid"] is None', ""),
    ("die Bloecke werden nicht gezaehlt", '        zaehler["bloecke"] += 1\n', ""),
    ("wer ausserhalb von wer", 'k == "wer"', 'k == "wer_"'),
]

TOKEN_SID = [21, 1111, 2222, 3333, 1000]


def _sid_binaer(teile) -> bytes:
    """The SID `S-1-5-<teile>` in the binary form of Windows: revision, count, authority (6 bytes, big endian), sub authorities (little endian)."""
    return bytes([1, len(teile), 0, 0, 0, 0, 0, 5]) + b"".join(int(t).to_bytes(4, "little") for t in teile)


def _sid_text(adresse: int) -> str:
    anzahl = w_bytes(adresse, 2)[1]
    roh = w_bytes(adresse, 8 + 4 * anzahl)
    return "S-1-%d-" % int.from_bytes(roh[2:8], "big") + "-".join(str(int.from_bytes(roh[8 + 4 * i:12 + 4 * i], "little")) for i in range(anzahl))


def w_bytes(adresse: int, n: int) -> bytes:
    import ctypes
    return ctypes.string_at(adresse, n)


def konto_aufbauen(kern, domaene: str = "the maintainers-WIN11", name: str = "messung", fehler: str = "", teile=None):
    """Sets the calls of the token on `kern` as stand-ins that work on real memory: what the service of Windows hands back, in the same
    forms (a pointer to the SID in front of the SID inside the buffer, a string made by the system that the caller frees). `fehler` names the
    call that fails. Returns the book: opened and closed handles, freed strings, the info class and the access asked for."""
    import ctypes
    teile = TOKEN_SID if teile is None else teile
    buch = {"offen": [], "zu": [], "frei": [], "klasse": None, "recht": None, "gehalten": [], "gesucht": None}
    kern.GetCurrentProcess.return_value = 0xFFFFFFFFFFFFFFFF

    def oeffnen(prozess, recht, ziel):
        buch["recht"] = recht
        if fehler == "OpenProcessToken":
            return 0
        ziel._obj.value = 4242
        buch["offen"].append(4242)
        return 1

    def info(token, klasse, puffer, groesse, laenge):
        buch["klasse"] = klasse
        if fehler == "GetTokenInformation" or klasse != 1 or (fehler != "OpenProcessToken" and token.value != 4242):
            return 0
        sid = _sid_binaer(teile)
        kopf = 2 * ctypes.sizeof(ctypes.c_void_p)
        daten = ctypes.addressof(puffer) + kopf
        ctypes.memmove(puffer, daten.to_bytes(ctypes.sizeof(ctypes.c_void_p), "little"), ctypes.sizeof(ctypes.c_void_p))
        ctypes.memmove(daten, sid, len(sid))
        laenge._obj.value = kopf + len(sid)
        return 1

    def umwandeln(sid, ziel):
        if fehler == "ConvertSidToStringSidW":
            return 0
        text = ctypes.create_unicode_buffer(_sid_text(sid))
        buch["gehalten"].append(text)
        ziel._obj.value = ctypes.addressof(text)
        return 1

    def suchen(system, sid, name_puffer, name_laenge, dom_puffer, dom_laenge, art):
        buch["gesucht"] = _sid_text(sid)
        if fehler == "LookupAccountSidW" or system is not None:
            return 0
        name_puffer.value, dom_puffer.value = name, domaene
        name_laenge._obj.value, dom_laenge._obj.value = len(name), len(domaene)
        art._obj.value = 1
        return 1

    kern.OpenProcessToken.side_effect = oeffnen
    kern.GetTokenInformation.side_effect = info
    kern.ConvertSidToStringSidW.side_effect = umwandeln
    kern.LookupAccountSidW.side_effect = suchen
    kern.CloseHandle.side_effect = lambda h: buch["zu"].append(h.value if hasattr(h, "value") else h)
    kern.LocalFree.side_effect = lambda a: buch["frei"].append(a)
    return buch


@ohne_fehlercode
def konto_pruefen(text: str) -> list[str]:
    """The checks of the own account on the text of `win_anpassung.py`; returns the failed checks (empty: green)."""
    import ctypes
    rot = []
    # USERDOMAIN is WORKGROUP in an ssh session while the service names the computer: the environment is no source
    with mock.patch.dict(os.environ, {"USERDOMAIN": "WORKGROUP", "USERNAME": "probe"}):
        w, kern = win_anpassung_laden(text)
        buch = konto_aufbauen(kern)
        name, sid = w.eigenes_konto()
        soll_sid = "S-1-5-21-1111-2222-3333-1000"
        if (name, sid) != ("the maintainers-WIN11\\messung", soll_sid):
            rot.append("eigenes_konto: %r statt %r" % ((name, sid), ("the maintainers-WIN11\\messung", soll_sid)))
        if buch["klasse"] != 1 or buch["recht"] is None or not buch["recht"] & 0x0008:
            rot.append("eigenes_konto: Klasse %r (TokenUser ist 1), Recht %r (TOKEN_QUERY ist 8)" % (buch["klasse"], buch["recht"]))
        if buch["gesucht"] != soll_sid:
            rot.append("eigenes_konto: LookupAccountSidW sucht %r statt der SID des Tokens" % (buch["gesucht"],))
        if buch["zu"] != [4242]:
            rot.append("eigenes_konto: das Token wird nicht genau einmal geschlossen: %r" % (buch["zu"],))
        if len(buch["frei"]) != 1 or buch["frei"][0] != ctypes.addressof(buch["gehalten"][0]):
            rot.append("eigenes_konto: die SID-Zeichenkette des Systems wird nicht genau einmal freigegeben: %r" % (buch["frei"],))
        # read once
        kern.OpenProcessToken.reset_mock()
        if w.eigenes_konto() != (name, sid) or kern.OpenProcessToken.call_count:
            rot.append("eigenes_konto: wird nicht nur einmal gelesen")
        # eigenes_wer: sid, name and system; no uid
        if w.eigenes_wer() != {"sid": soll_sid, "name": "the maintainers-WIN11\\messung", "system": "windows"}:
            rot.append("eigenes_wer: %r" % (w.eigenes_wer(),))
        # a name without a domain stays the name
        w2, kern2 = win_anpassung_laden(text)
        konto_aufbauen(kern2, domaene="", name="lokal")
        if w2.eigenes_konto()[0] != "lokal":
            rot.append("eigenes_konto: Konto ohne Domaene ist %r statt 'lokal'" % (w2.eigenes_konto()[0],))
        # every failing call raises OSError, closes the handle and keeps nothing
        for aus in ("OpenProcessToken", "GetTokenInformation", "ConvertSidToStringSidW", "LookupAccountSidW"):
            w3, kern3 = win_anpassung_laden(text)
            b3 = konto_aufbauen(kern3, fehler=aus)
            with mock.patch("ctypes.get_last_error", create=True, return_value=1312):
                try:
                    w3.eigenes_konto()
                    rot.append("eigenes_konto: der Fehler von %s bleibt unbemerkt" % aus)
                except OSError as e:
                    if aus != "ConvertSidToStringSidW" and aus != "LookupAccountSidW" and e.args[0] != 1312:
                        rot.append("eigenes_konto: Fehler von %s: %r" % (aus, e))
            if aus != "OpenProcessToken" and b3["zu"] != [4242]:
                rot.append("eigenes_konto: nach dem Fehler von %s ist das Token nicht geschlossen: %r" % (aus, b3["zu"]))
            if aus == "LookupAccountSidW" and len(b3["frei"]) != 1:
                rot.append("eigenes_konto: nach dem Fehler von LookupAccountSidW ist die SID-Zeichenkette nicht freigegeben")
            if w3._KONTO is not None:
                rot.append("eigenes_konto: nach dem Fehler von %s steht ein Konto im Speicher" % aus)
    # wer_ersetzen: the own values become placeholders, every other value and the uid stay
    w, _ = win_anpassung_laden(text)
    eigen = {"sid": "S-1-5-21-1-2-3-1000", "name": "the maintainers-WIN11\\messung", "system": "windows"}
    gleich = {"uid": None, "sid": "S-1-5-21-1-2-3-1000", "name": "the maintainers-WIN11\\messung", "system": "windows"}
    w.wer_ersetzen(gleich, eigen)
    if gleich != {"uid": None, "sid": "@sid", "name": "@konto", "system": "@system"}:
        rot.append("wer_ersetzen: eigene Werte: %r" % (gleich,))
    fremd = {"uid": 0, "sid": "S-1-5-21-9-9-9-500", "name": "the maintainers-WIN11\\andere", "system": "linux"}
    kopie = dict(fremd)
    w.wer_ersetzen(fremd, eigen)
    if fremd != kopie:
        rot.append("wer_ersetzen: fremde Werte wurden veraendert: %r" % (fremd,))
    mit_uid = {"uid": 1000, "sid": None, "name": "x", "system": "windows"}
    w.wer_ersetzen(mit_uid, eigen)
    if mit_uid["uid"] != 1000 or mit_uid["sid"] is not None or mit_uid["system"] != "@system":
        rot.append("wer_ersetzen: uid und sid null: %r" % (mit_uid,))
    return rot


def werform_laden(text: str):
    """`werform.py` from `text` as a module (it imports `pfadform` and `winpaket` from this folder)."""
    with tempfile.TemporaryDirectory() as t:
        datei = Path(t) / "werform_probe.py"
        datei.write_text(text, encoding="utf-8")
        spec = importlib.util.spec_from_file_location("werform_probe_%d" % id(text), datei)
        modul = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(modul)
    return modul


def werform_pruefen(text: str) -> list[str]:
    """The checks of the mapping of `wer` on the text of `werform.py`; returns the failed checks (empty: green)."""
    import collections
    import copy
    rot = []
    m = werform_laden(text)
    unix = {"name": "@konto", "sid": None, "system": "@system", "uid": "@uid"}
    windows = {"name": "@konto", "sid": "@sid", "system": "@system", "uid": None}
    erw = {"ausgabe": {"ergebnisse": [{"antwort": {"dienst": {"betrachter": {"b1": {"stumm": False, "wer": dict(unix)},
                                                                                "b2": {"wer": dict(unix)}, "b3": {"stumm": True}}}}}]},
           "liste": [{"wer": dict(unix)}], "fremd": {"wer": {"uid": 0, "sid": None}}}
    zaehler = collections.Counter()
    neu = m.erwartung_abbilden("probe", copy.deepcopy(erw), zaehler)
    b = neu["ausgabe"]["ergebnisse"][0]["antwort"]["dienst"]["betrachter"]
    if b["b1"]["wer"] != windows or b["b2"]["wer"] != windows or neu["liste"][0]["wer"] != windows:
        rot.append("Abbildung: %r" % (b["b1"]["wer"],))
    if b["b1"]["stumm"] is not False or b["b3"] != {"stumm": True} or neu["fremd"] != erw["fremd"]:
        rot.append("Abbildung: ein anderer Teil der Erwartung hat sich geaendert")
    if zaehler["bloecke"] != 3:
        rot.append("Abbildung: %d Bloecke gezaehlt statt 3" % zaehler["bloecke"])
    if json.dumps(erw, sort_keys=True).count("@uid") != 3 or "@uid" in json.dumps(neu):
        rot.append("Abbildung: ein Platzhalter @uid bleibt oder die Eingabe wurde veraendert")
    # unknown forms are Passt, never a silent leftover
    for name, schlecht in (("uid-Platzhalter mit SID", {"wer": {"uid": "@uid", "sid": "S-1-5-21-1-2-3-1000"}}),
                           ("uid-Platzhalter ohne sid", {"wer": {"uid": "@uid"}}),
                           ("schon in Windows-Form", {"wer": dict(windows)}),
                           ("@uid ausserhalb von wer", {"x": ["@uid"]}),
                           ("@uid als wer", {"wer": "@uid"})):
        try:
            m.erwartung_abbilden("probe", copy.deepcopy(schlecht), collections.Counter())
            rot.append("Abbildung: %s wird nicht abgelehnt" % name)
        except winpaket.Passt:
            pass
    # the real set: five expectations, thirteen blocks, each in Windows form afterwards; the files in the repo stay as they are
    basis = RUST / "crates" / "dienst" / "tests"
    vorher = {p.name: p.read_bytes() for p in (basis / "erwartet").glob("*.json")}
    z = m.satz_abbilden(basis, None)
    if (z["erwartungen"], z["bloecke"]) != (5, 13):
        rot.append("Satz: %d Erwartungen und %d Bloecke statt 5 und 13" % (z["erwartungen"], z["bloecke"]))
    with tempfile.TemporaryDirectory() as t:
        ziel = Path(t)
        import shutil
        shutil.copytree(basis / "erwartet", ziel / "erwartet")
        m.satz_abbilden(basis, ziel)
        alle = []

        def sammeln(x):
            if isinstance(x, dict):
                for k, v in x.items():
                    if k == "wer" and isinstance(v, dict):
                        alle.append(v)
                    sammeln(v)
            elif isinstance(x, list):
                for v in x:
                    sammeln(v)
        for e in sorted((ziel / "erwartet").glob("*.json")):
            sammeln(json.loads(e.read_text(encoding="utf-8")))
        if len(alle) != 13 or any(v.get("uid") is not None or v.get("sid") != "@sid" or set(v) != set(windows) for v in alle):
            rot.append("Satz: %d Bloecke wer in der Kopie, nicht alle in Windows-Form" % len(alle))
        # a second pass over the mapped copy is refused (the form is already Windows)
        try:
            m.satz_abbilden(basis, ziel)
            rot.append("Satz: eine zweite Abbildung derselben Kopie wird nicht abgelehnt")
        except winpaket.Passt:
            pass
    if vorher != {p.name: p.read_bytes() for p in (basis / "erwartet").glob("*.json")}:
        rot.append("Satz: die Erwartungen im Repo haben sich geaendert")
    return rot


def wer_text_pruefen(text: str) -> list[str]:
    """The Windows copy of the check client takes the account from the token and knows no `@uid`; returns the failed checks."""
    rot = []
    for aufruf in ("eigen = win.eigenes_wer()", "win.wer_ersetzen(w, eigen)"):
        if text.count(aufruf) != 1:
            rot.append("Windows-Kopie: %d mal %s statt 1" % (text.count(aufruf), aufruf))
    for alt in ('"@uid"', 'os.environ.get("USERDOMAIN"', "import pwd", "eigen_uid"):
        if alt in text:
            rot.append("Windows-Kopie: %s steht noch im Pruefclient" % alt)
    return rot


def wer_text_gegenproben(text: str) -> list[str]:
    """Each broken Windows copy must turn `wer_text_pruefen` red; returns the ones that stay green."""
    ueberlebt = []
    for name, a, b in (("die Schleife mit @uid", "win.wer_ersetzen(w, eigen)", 'for k, platz in (("uid", "@uid"), ("name", "@konto")):\n                            pass'),
                       ("das Konto aus der Umgebung", "eigen = win.eigenes_wer()", 'eigen = {"name": os.environ.get("USERDOMAIN", "") + "\\\\" + os.environ["USERNAME"]}'),
                       ("das Konto fehlt", "eigen = win.eigenes_wer()", "eigen = {}")):
        if text.count(a) != 1:
            ueberlebt.append("%s: Stelle %d mal statt 1" % (name, text.count(a)))
        elif not wer_text_pruefen(text.replace(a, b)):
            ueberlebt.append(name)
    return ueberlebt


LAEUFER_ERWARTUNG = "        if not sys.platform.startswith(\"linux\"):\n            erw = ohne_marker(erw)\n        erw = win.erwartung_systemroot(erw)\n"


def laeufer_erwartung_text() -> str:
    """The runner of the Windows copy of `dienst` as `paket.py` builds it."""
    import paket
    text = winpaket.laeufer_windows(LAEUFER["DI"].read_text(encoding="utf-8"), "DI", VORSILBE["DI"])
    # without the function in `paket.py` the runner stays as `winpaket` makes it, and the check is red instead of the self test ending in an error
    return paket.erwartung_systemroot_windows(text) if hasattr(paket, "erwartung_systemroot_windows") else text


def laeufer_erwartung_pruefen(text: str) -> list[str]:
    """The runner of the Windows copy imports `win_anpassung` and maps the expectation with `win.erwartung_systemroot` right after
    `ohne_marker` and before the comparison; returns the failed checks."""
    rot = []
    for st in ("import win_anpassung as win  # noqa: E402\n", "erw = win.erwartung_systemroot(erw)\n"):
        if text.count(st) != 1:
            rot.append("Laeufer der Windows-Kopie: %d mal %r statt 1" % (text.count(st), st.strip()))
    if text.count(LAEUFER_ERWARTUNG) != 1:
        rot.append("Laeufer der Windows-Kopie: der Aufruf steht nicht unmittelbar nach ohne_marker")
    elif text.index(LAEUFER_ERWARTUNG) > text.index("grund = unterschied(ist, erw[\"ausgabe\"])"):
        rot.append("Laeufer der Windows-Kopie: der Aufruf steht nach dem Vergleich")
    try:
        compile(text, "test_aussen_win.py", "exec")
    except SyntaxError as e:
        rot.append("Laeufer der Windows-Kopie ist kein gueltiges Python: %s" % e)
    return rot


LAEUFER_ERWARTUNG_MUTANTEN = [
    ("der Aufruf fehlt", "        erw = win.erwartung_systemroot(erw)\n", ""),
    ("der Import fehlt", "import win_anpassung as win  # noqa: E402\n", ""),
    ("der Aufruf steht vor ohne_marker", LAEUFER_ERWARTUNG,
     "        erw = win.erwartung_systemroot(erw)\n        if not sys.platform.startswith(\"linux\"):\n            erw = ohne_marker(erw)\n"),
    ("das Ergebnis des Aufrufs geht verloren", "        erw = win.erwartung_systemroot(erw)\n", "        win.erwartung_systemroot(erw)\n"),
]


def lokal_text_pruefen() -> list[str]:
    """The Windows copy of the check client holds the four calls of the local way, once each, and is valid Python."""
    import paket
    rot = []
    text = paket.pruefclient_windows((paket.WERKZEUG / "pruefclient.py").read_text(encoding="utf-8"))
    for aufruf in ("win.lokal_verbinden(kanal)", "win.lokal_belegen(", "win.lokal_freigeben()", "win.lokal_entfernt(lokal[\"kanal\"])"):
        if text.count(aufruf) != 1:
            rot.append("Windows-Kopie: %d mal %s statt 1" % (text.count(aufruf), aufruf))
    if text.count("win.lokal_setzen(win.start_fuer_windows(self.ersetze(self.fall[\"start\"])))") != 1:
        rot.append("Windows-Kopie: die Startdatei wird nicht in die Windows-Form von lauf.stelle und lokal.kanal gesetzt")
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


def mutanten(titel: str, quelle: str, liste, pruefen_fn) -> int:
    """Runs each mutant (name, text, replacement) of `quelle` through `pruefen_fn`; prints one line each; returns the number of findings
    (a text that does not occur exactly once, or a mutant that stays green)."""
    fehler = 0
    for name, a, b in liste:
        if quelle.count(a) != 1:
            print("%s, Mutant %r: Stelle %d mal statt 1" % (titel, name, quelle.count(a)))
            fehler += 1
            continue
        try:
            befund = pruefen_fn(quelle.replace(a, b))
        except Exception as e:  # noqa: BLE001 - a mutant that breaks the stand-in is as caught as one that fails a check
            befund = ["Ausnahme %s: %s" % (type(e).__name__, e)]
        if befund:
            print("%s, Mutant %r: rot (%s)" % (titel, name, befund[0]))
        else:
            print("%s, Mutant %r: UEBERLEBT" % (titel, name))
            fehler += 1
    return fehler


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
    befund = systemroot_pruefen(quelle)
    print("SystemRoot unter Windows: %s" % ("gruen" if not befund else "ROT " + "; ".join(befund)))
    fehler += bool(befund)
    fehler += mutanten("SystemRoot", quelle, SYSTEMROOT_MUTANTEN, systemroot_pruefen)
    befund = systemroot_erwartung_pruefen(quelle)
    print("SystemRoot in der Erwartung: %s" % ("gruen" if not befund else "ROT " + "; ".join(befund)))
    fehler += bool(befund)
    fehler += mutanten("SystemRoot in der Erwartung", quelle, SYSTEMROOT_ERWARTUNG_MUTANTEN, systemroot_erwartung_pruefen)
    befund = bind_pruefen(quelle)
    print("UnixSocket.bind: %s" % ("gruen" if not befund else "ROT " + "; ".join(befund)))
    fehler += bool(befund)
    fehler += mutanten("UnixSocket.bind", quelle, BIND_MUTANTEN, bind_pruefen)
    befund = konto_pruefen(quelle)
    print("Konto aus dem Token: %s" % ("gruen" if not befund else "ROT " + "; ".join(befund)))
    fehler += bool(befund)
    fehler += mutanten("Konto aus dem Token", quelle, KONTO_MUTANTEN, konto_pruefen)
    befund = gespraeche_pruefen(quelle)
    print("lauf.gespraeche an F1: %s" % ("gruen" if not befund else "ROT " + "; ".join(befund)))
    fehler += bool(befund)
    fehler += mutanten("lauf.gespraeche an F1", quelle, GESPRAECHE_MUTANTEN, gespraeche_pruefen)
    wf = WERFORM.read_text(encoding="utf-8")
    befund = werform_pruefen(wf)
    print("Wer-Form der Erwartungen: %s" % ("gruen" if not befund else "ROT " + "; ".join(befund)))
    fehler += bool(befund)
    fehler += mutanten("Wer-Form", wf, WERFORM_MUTANTEN, werform_pruefen)
    import paket
    text = paket.pruefclient_windows((paket.WERKZEUG / "pruefclient.py").read_text(encoding="utf-8"))
    befund = wer_text_pruefen(text)
    print("wer im Pruefclient der Windows-Kopie: %s" % ("gruen" if not befund else "ROT " + "; ".join(befund)))
    fehler += bool(befund)
    for name in wer_text_gegenproben(text):
        print("wer im Pruefclient, Gegenprobe %r: UEBERLEBT" % name)
        fehler += 1
    le = laeufer_erwartung_text()
    befund = laeufer_erwartung_pruefen(le)
    print("Erwartung im Laeufer der Windows-Kopie: %s" % ("gruen" if not befund else "ROT " + "; ".join(befund)))
    fehler += bool(befund)
    fehler += mutanten("Erwartung im Laeufer", le, LAEUFER_ERWARTUNG_MUTANTEN, laeufer_erwartung_pruefen)
    print("selbsttest: %s" % ("gruen" if not fehler else "%d Befunde" % fehler))
    return 1 if fehler else 0


if __name__ == "__main__":
    sys.exit(main())
