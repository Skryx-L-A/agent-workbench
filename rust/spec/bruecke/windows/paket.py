"""paket.py: builds the Windows package of the outside cases of the contract `bruecke` (section 17). Standard library only.

  python3 -I -B paket.py <ziel>       writes the package into <ziel> (a folder that must not exist yet)
  python3 -I -B paket.py --pruefe     applies every replacement in memory and checks nicht_anwendbar.json; writes nothing

The sources stay unchanged: `rust/crates/bruecke/tests/aussen/` (check client, runner, references, settings, cases and expectations).
The package holds byte-for-byte copies of the references and the settings, the cases and the expectations with every working
folder in Windows form (`rust/spec/dienst/windows/pfadform.py`, contract `dienst` section 21 point 18; every other case byte for
byte), the Windows copies
`pruefclient_win.py` and `test_aussen_win.py` made by the replacements below, `nicht_anwendbar.json` and `lauf.ps1` from this
folder, and `win_anpassung.py` from `rust/spec/dienst/windows/`. The counterpart is the real `wb-dienst.exe` (test build, `BR_DIENST`)
instead of the Python reference, which needs a Unix PTY. Exit 0 done, 1 a replacement or the list does not fit, 2 call error.
"""
from __future__ import annotations

import sys
from pathlib import Path

HIER = Path(__file__).resolve().parent
DIENST_WINDOWS = HIER.parent.parent / "dienst" / "windows"
sys.path.insert(0, str(DIENST_WINDOWS))
import pfadform  # noqa: E402
import winpaket  # noqa: E402

AUSSEN = HIER.parent.parent.parent / "crates" / "bruecke" / "tests" / "aussen"

# the replacements of the check client, in order: (text, replacement, number of matches; None = at least one)
ERSETZUNGEN: list[tuple[str, str, int | None]] = []


def r(a: str, b: str, n: int | None = 1) -> None:
    ERSETZUNGEN.append((a, b, n))


# Changes: AF_UNIX over ctypes, modes as access lists, CTRL_BREAK_EVENT instead of SIGTERM, `netstat` instead of `lsof` (with the
# positive control), paths of the start files with `/` at the start, `laufkind.exe` (a copy of wb-dienst.exe) instead of the Python
# script with `exec`.
r("import ra_ref  # noqa: E402\n", "import ra_ref  # noqa: E402\nsys.path.insert(0, HIER)\nimport win_anpassung as win  # noqa: E402\nwin.einsetzen()\n")
r("os.chmod(", "win.chmod(", None)
r('''        if self.laufkind is None:
            self.laufkind = os.path.join(self.base, "laufkind")
            dienst = os.path.abspath(os.environ.get("BR_DIENST") or os.path.join(REFDIR, "dienst_ref.py"))
            with open(self.laufkind, "w") as h:
                a = aufruf(dienst)
                h.write("#!/usr/bin/python3 -I\\nimport os, sys\\nos.execv(%r, %r + [\\"--kind\\", \\"lauf\\"] + sys.argv)\\n" % (a[0], a))
            win.chmod(self.laufkind, 0o755)
        return self.laufkind''', '''        # Windows: no exec; a copy of wb-dienst.exe named laufkind.exe is the fixed child `lauf` (test build)
        if self.laufkind is None:
            self.laufkind = os.path.join(self.base, "laufkind.exe")
            shutil.copyfile(os.path.abspath(os.environ["BR_DIENST"]), self.laufkind)
        return win.unix_pfad(self.laufkind)''')
r('''            if x == "@dienst_socket":
                return os.path.join(self.ds, "dienst.sock")
            if x == "@token_datei":
                return os.path.join(self.tk, "token")
            if x == "@port_datei":
                return os.path.join(self.tk, "port")''', '''            if x == "@dienst_socket":
                return win.unix_pfad(os.path.join(self.ds, "dienst.sock"))
            if x == "@token_datei":
                return win.unix_pfad(os.path.join(self.tk, "token"))
            if x == "@port_datei":
                return win.unix_pfad(os.path.join(self.tk, "port"))''')
# the service: wb-dienst.exe, folder with the list of 0700, paths with /
r('''        os.mkdir(self.ds, 0o700)''', '''        os.mkdir(self.ds, 0o700)
        win.chmod(self.ds, 0o700)''')
r('''        st = {"socket": {"ordner": self.ds}''', '''        einst = win.u(einst)
        st = {"socket": {"ordner": win.unix_pfad(self.ds)}''')
r('''        dienst = os.environ.get("BR_DIENST") or os.path.join(REFDIR, "dienst_ref.py")
        self.dlog = open(os.path.join(self.base, "dienst.err"), "wb")
        self.dproc = subprocess.Popen([*aufruf(dienst), f], stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=self.dlog, cwd=self.base)''',
  '''        dienst = os.environ["BR_DIENST"]
        self.dlog = open(os.path.join(self.base, "dienst.err"), "wb")
        self.dproc = subprocess.Popen([dienst, f], stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=self.dlog, cwd=self.base,
                                      creationflags=subprocess.CREATE_NEW_PROCESS_GROUP)''')
r('''            try:
                if stat.S_ISSOCK(os.stat(os.path.join(self.ds, "dienst.sock")).st_mode):
                    return
            except OSError:
                pass''', '''            if win.ist_socket(os.path.join(self.ds, "dienst.sock")):
                return''')
# the bridge in its own process group (CTRL_BREAK_EVENT reaches only it)
r('''        self.proc = subprocess.Popen([*beobacht_praefix(), os.environ["BR_BIN"], f], stdin=subprocess.DEVNULL, stdout=self.so, stderr=self.se, env=env, cwd=self.base)''',
  '''        self.proc = subprocess.Popen([*beobacht_praefix(), os.environ["BR_BIN"], f], stdin=subprocess.DEVNULL, stdout=self.so, stderr=self.se, env=env, cwd=self.base,
                                     creationflags=subprocess.CREATE_NEW_PROCESS_GROUP)''')
r('''            modus = "%04o" % (os.stat(tdat).st_mode & 0o7777)''', '''            modus = win.modus(tdat)''')
r('''                pdat = {"modus": "%04o" % (os.stat(start["port_datei"]).st_mode & 0o7777),''', '''                pdat = {"modus": win.modus(os.path.join(self.tk, "port")),''')
r('''                pr = open(start["port_datei"], "rb").read()''', '''                pr = open(os.path.join(self.tk, "port"), "rb").read()''')
r('''"ordner_modus": "%04o" % (os.stat(self.tk).st_mode & 0o7777)''', '''"ordner_modus": win.modus(self.tk)''')
HOERER = '''    def hoerer(self):
        """Windows: the listening TCP addresses of the bridge from `netstat -ano` (the form of `lsof -Fn`: the address, `!port` for
        another port); the positive control stays: no listening socket at all ends the run."""
        r = subprocess.run(["netstat", "-ano", "-p", "TCP"], capture_output=True, text=True)
        adr = set()
        for z in r.stdout.splitlines():
            t = z.split()
            if len(t) >= 5 and t[0] == "TCP" and t[3] == "LISTENING" and t[4] == str(self.proc.pid):
                a, _, p = t[1].rpartition(":")
                adr.add(a if p == str(self.port) else a + "!port")
        if not adr:
            raise Umgebung("Positivkontrolle: netstat sieht keinen hoerenden TCP-Socket der Bruecke (Port %s)" % self.port)
        return sorted(adr)

'''
r('''            self.proc.send_signal(signal.SIGTERM)''', '''            self.proc.send_signal(signal.CTRL_BREAK_EVENT)''')
r('''        shutil.rmtree(self.base, ignore_errors=True)''', '''        if not os.environ.get("BR_BEHALTEN"):
            shutil.rmtree(self.base, ignore_errors=True)''')


def pruefclient_windows(quelle: str) -> str:
    """The Windows copy of `pruefclient.py`."""
    t = winpaket.Text("pruefclient.py", quelle)
    for a, b, n in ERSETZUNGEN:
        t.r(a, b, n)
    t.zwischen("    def hoerer(self):", "    # ---------- HTTP", HOERER)
    return t.s


def bauen(ziel: Path | None) -> int:
    """Builds the package into `ziel` (None: only the check). Returns the exit code."""
    try:
        pc = pruefclient_windows((AUSSEN / "pruefclient.py").read_text(encoding="utf-8"))
        ta = winpaket.laeufer_windows((AUSSEN / "test_aussen.py").read_text(encoding="utf-8"), "BR", "bl-")
        na = winpaket.liste_pruefen(HIER / "nicht_anwendbar.json", AUSSEN / "aussentests" / "faelle")
        pf = pfadform.satz_abbilden(AUSSEN / "aussentests", None, False)
    except winpaket.Passt as e:
        print("paket.py: passt nicht: %s" % e, file=sys.stderr)
        return 1
    faelle = sorted(p.stem for p in (AUSSEN / "aussentests" / "faelle").glob("*.json"))
    if ziel is None:
        print("paket.py --pruefe: %d Faelle, davon %d nicht anwendbar; alle Ersetzungen passen; %s" % (len(faelle), len(na), pfadform.zeile(pf)))
        return 0
    ziel.mkdir(parents=True)
    winpaket.schreiben(ziel, "pruefclient_win.py", pc)
    winpaket.schreiben(ziel, "test_aussen_win.py", ta)
    for name in ("nicht_anwendbar.json", "lauf.ps1"):
        winpaket.schreiben(ziel, name, (HIER / name).read_text(encoding="utf-8"))
    winpaket.schreiben(ziel, "win_anpassung.py", (DIENST_WINDOWS / "win_anpassung.py").read_text(encoding="utf-8"))
    n = winpaket.kopieren(AUSSEN / "referenz", ziel / "referenz")
    n += winpaket.kopieren(AUSSEN / "einstellungen", ziel / "einstellungen")
    n += winpaket.kopieren(AUSSEN / "aussentests", ziel / "aussentests")
    pfadform.satz_abbilden(AUSSEN / "aussentests", ziel / "aussentests", False)
    print("paket.py: %s: %d Faelle, davon %d nicht anwendbar, %d Dateien kopiert; %s" % (ziel, len(faelle), len(na), n, pfadform.zeile(pf)))
    return 0


if __name__ == "__main__":
    sys.exit(bauen(winpaket.ziel_anlegen(sys.argv)))
