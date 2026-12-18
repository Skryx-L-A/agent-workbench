"""paket.py: builds the Windows package of the outside cases of the contract `dienst` (section 21d). Standard library only.

  python3 -I -B paket.py <ziel>       writes the package into <ziel> (a folder that must not exist yet)
  python3 -I -B paket.py --pruefe     applies every replacement in memory and checks nicht_anwendbar.json; writes nothing

The sources stay unchanged: `rust/crates/dienst/tests/werkzeug/` (check client, runner, reference decoder, settings) and the cases
`tests/faelle/` with `tests/erwartet/`. The package holds byte-for-byte copies of the decoder and the settings, the cases and the
expectations with every working folder in Windows form (`pfadform.py`, contract section 21 point 18) and every answer `wer` in Windows form
(`werform.py`, DI-L11 point 4; every other case byte for byte), and the Windows copies `pruefclient_win.py` and `test_aussen_win.py` made by the replacements below, together with
`win_anpassung.py`, `nicht_anwendbar.json` and `lauf.ps1` from this folder. Exit 0 done, 1 a replacement or the list does not fit,
2 call error.
"""
from __future__ import annotations

import sys
from pathlib import Path

HIER = Path(__file__).resolve().parent
sys.path.insert(0, str(HIER))
import pfadform  # noqa: E402
import werform  # noqa: E402
import winpaket  # noqa: E402

CRATE_TESTS = HIER.parent.parent.parent / "crates" / "dienst" / "tests"
WERKZEUG = CRATE_TESTS / "werkzeug"


def lokal_weg_windows(t: winpaket.Text) -> None:
    """The local way of DI-L11 under Windows: the named pipe `\\\\.\\pipe\\<kanal>` instead of the socket `<ordner>/<kanal>.sock`. The
    replacements stand apart from the others and run first; the logic stands in `win_anpassung.py`. No placeholder with `@` comes in."""
    # the step `Verbinden` with `weg: lokal`: the pipe through a socket pair, retried as the socket until the deadline
    t.r('''                sk = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
                sk.settimeout(10)
                try:
                    sk.connect(ziel)
                    break
                except (ConnectionRefusedError, FileNotFoundError):
                    sk.close()
''', '''                sk = None if s.get("weg") == "lokal" else socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
                try:
                    if sk is None:
                        sk = win.lokal_verbinden(kanal)
                    else:
                        sk.settimeout(10)
                        sk.connect(ziel)
                    break
                except (ConnectionRefusedError, FileNotFoundError):
                    if sk is not None:
                        sk.close()
''')
    # `lokal_entfernt`: the pipe is gone, not the file
    t.r('''            r["lokal_entfernt"] = not os.path.lexists(os.path.join(self.pfad_ordner, lokal["kanal"] + ".sock"))''',
        '''            r["lokal_entfernt"] = win.lokal_entfernt(lokal["kanal"])''')
    # `dil11_lokal_belegt`: the entry `<kanal>.sock` does not hold a pipe, so the run holds the pipe itself before the start
    t.r('''            for u in sp.get("unter", []):          # DI12: folders inside the socket folder before the start (a name Starten wants to use)
                os.mkdir(os.path.join(self.o, u), 0o700)
''', '''            for u in sp.get("unter", []):          # DI12: folders inside the socket folder before the start (a name Starten wants to use)
                os.mkdir(os.path.join(self.o, u), 0o700)
            win.lokal_belegen((self.fall.get("start") or {}).get("lokal"), sp.get("unter", []))
''')
    # ... and lets it go after the case, once the end has been measured
    t.r('''        if self.vorzeuge:
            self.vorzeuge.wait()
''', '''        if self.vorzeuge:
            self.vorzeuge.wait()
        win.lokal_freigeben()
''')


def stelle_weg_windows(t: winpaket.Text) -> None:
    """`lauf.stelle` under Windows (contract `stelle`, section 16.11): the cases write the Unix form, the service reads under Windows
    only `{"erwartet": {"sid": <SID>}}`. The start file of the Windows copy gets that form (`win.start_fuer_windows`) and a name of the
    local pipe that no other lane uses (`win.lokal_setzen`); the case files stay as they are. No placeholder with `@` comes in."""
    t.r('''            daten = json.dumps(self.ersetze(self.fall["start"]), ensure_ascii=False).encode("utf-8")''',
        '''            daten = json.dumps(win.lokal_setzen(win.start_fuer_windows(self.ersetze(self.fall["start"]))), ensure_ascii=False).encode("utf-8")''')


def pruefclient_windows(quelle: str) -> str:
    """The Windows copy of `pruefclient.py` (contract section 21 point 13 and section 21b)."""
    t = winpaket.Text("pruefclient.py", quelle)
    lokal_weg_windows(t)
    stelle_weg_windows(t)
    t.r("import ra_ref  # noqa: E402\n",
        "import ra_ref  # noqa: E402\nsys.path.insert(0, HIER)\nimport win_anpassung as win  # noqa: E402\nwin.einsetzen()\n")
    # the modes become access lists
    t.r("os.chmod(", "win.chmod(", None)
    # paths of the start file: with `/` at the start, without drive (point 10)
    t.r('''            if x == "@dienst":
                return os.path.abspath(os.environ["DI_BIN"])''', '''            if x == "@dienst":
                return win.unix_pfad(os.environ["DI_BIN"])''')
    t.r('''            if x == "@bestand":
                return self.bestand_datei
            if x == "@gespraeche":
                return self.gs_dir
            if x == "@firmenvorgabe":
                return self.fv_datei
            if x == "@protokoll":
                return self.pk_dir
            return x.replace("@ziellisten", self.zl_dir).replace("@laufzeit", self.lz_dir).replace("@marker_zaehl", self.mz_dir).replace("@marker_datei", self.mk_datei).replace("@sitzungen", self.sitz_dir).replace("@ordner", self.pfad_ordner)''',
        '''            if x == "@bestand":
                return win.u(self.bestand_datei)
            if x == "@gespraeche":
                return win.u(self.gs_dir)
            if x == "@firmenvorgabe":
                return win.u(self.fv_datei)
            if x == "@protokoll":
                return win.u(self.pk_dir)
            return x.replace("@ziellisten", win.u(self.zl_dir)).replace("@laufzeit", win.u(self.lz_dir)).replace("@marker_zaehl", win.u(self.mz_dir)).replace("@marker_datei", win.u(self.mk_datei)).replace("@sitzungen", win.u(self.sitz_dir)).replace("@ordner", win.unix_pfad(self.pfad_ordner))''')
    # @einstellungen is always a copy in the throw-away folder (addendum "Arbeitskopie nach E4" point 10); the start file gets its path
    # in the form of point 10. The source of the copy is only read here, so it keeps the Windows form.
    t.r('''                    win.chmod(f, 0o600)
                return f''',
        '''                    win.chmod(f, 0o600)
                return win.u(f)''')
    # the service in a process group of its own: CTRL_BREAK_EVENT reaches only it (point 5)
    t.r('''        self.proc = subprocess.Popen([*beobacht_praefix(), os.environ["DI_BIN"], f], stdin=subprocess.DEVNULL, stdout=self.so, stderr=self.se,
                                     env=env, cwd=self.base)''', '''        self.proc = subprocess.Popen([*beobacht_praefix(), os.environ["DI_BIN"], f], stdin=subprocess.DEVNULL, stdout=self.so, stderr=self.se,
                                     env=env, cwd=self.base, creationflags=subprocess.CREATE_NEW_PROCESS_GROUP)''')
    t.r('''            try:
                if stat.S_ISSOCK(os.stat(self.pfad_socket).st_mode):
                    break
            except OSError:
                pass''', '''            if win.ist_socket(self.pfad_socket):
                break''')
    # measurement: access lists and `netstat` (netstat shows no AF_UNIX socket, so the positive control of lsof has no counterpart)
    t.r('''        st = os.stat(self.pfad_socket)
        od = os.stat(self.pfad_ordner)
        # positive control: lsof must see this program, shown by its own Unix socket in the same kind of output; without that, a count of 0
        # network sockets would mean nothing (a program that is not observable shows 0 lines for everything)
        unix = lsof_zeilen(self.proc.pid, "-U")
        ordner, name = os.path.basename(os.path.dirname(self.pfad_socket)), os.path.basename(self.pfad_socket)
        if not any(ordner in z and name in z for z in unix):
            raise Umgebung("Positivkontrolle: lsof sieht den Unix-Socket des Dienstes nicht (%d Zeilen mit -U); der Dienst waere fuer die "
                           "Pruefung der Netzwerk-Sockets unsichtbar" % len(unix))
        zeilen = lsof_zeilen(self.proc.pid, "-i")
        self.gemessen = {"ordner_modus": "%04o" % (od.st_mode & 0o7777), "socket_modus": "%04o" % (st.st_mode & 0o7777),
                         "netz_sockets": len(zeilen)}''', '''        self.gemessen = {"ordner_modus": win.modus(self.pfad_ordner), "socket_modus": win.modus(self.pfad_socket),
                         "netz_sockets": win.netz_sockets(self.proc.pid)}''')
    t.r('''            self.proc.send_signal(signal.SIGTERM)''', '''            self.proc.send_signal(signal.CTRL_BREAK_EVENT)''')
    # `os.kill(pid, 0)` ends the process under Windows; `lebt` only asks
    t.r('''            try:
                os.kill(self.pid_kind, 0)
                kind = False
            except ProcessLookupError:
                kind = True
            except PermissionError:
                kind = False''', '''            kind = not win.lebt(self.pid_kind)''')
    t.r('''                try:
                    os.kill(pid, 0)
                    weg = False
                except ProcessLookupError:
                    pass
                except PermissionError:
                    weg = False''', '''                if win.lebt(pid):
                    weg = False''')
    # no exec under Windows: a copy of the program named laufkind.exe is the fixed child `lauf` (test build, point 13)
    t.r('''        if self.laufkind is None:
            self.laufkind = os.path.join(self.base, "laufkind")
            dienst = os.path.abspath(os.environ["DI_BIN"])
            with open(self.laufkind, "w") as h:
                h.write("#!/usr/bin/python3 -I\\nimport os, sys\\nos.execv(%r, [%r, \\"--kind\\", \\"lauf\\"] + sys.argv)\\n" % (dienst, dienst))
            win.chmod(self.laufkind, 0o755)
        return self.laufkind''', '''        if self.laufkind is None:
            self.laufkind = os.path.join(self.base, "laufkind.exe")
            shutil.copyfile(os.path.abspath(os.environ["DI_BIN"]), self.laufkind)
        return win.unix_pfad(self.laufkind)''')
    t.r('''        shutil.rmtree(self.base, ignore_errors=True)''', '''        if not os.environ.get("DI_BEHALTEN"):
            shutil.rmtree(self.base, ignore_errors=True)''')
    t.r('''    except (Umgebung, KeyError, OSError) as e:
        print("pruefclient: Umgebung: %r" % (e,), file=sys.stderr)''', '''    except (Umgebung, KeyError, OSError) as e:
        if os.environ.get("DI_SPUR"):
            import traceback
            traceback.print_exc()
        print("pruefclient: Umgebung: %r" % (e,), file=sys.stderr)''')
    # a folder of another owner whose list allows only it (point 13: SYSTEM)
    t.r("""        elif art == "absolut":
            for k in sp["absolut"]:""", """        elif art == "absolut" and os.name == "nt":
            pfad = "C:\\\\System Volume Information"
            if not os.path.isdir(pfad):
                raise Umgebung("kein Ordner eines anderen Besitzers")
        elif art == "absolut":
            for k in sp["absolut"]:""")
    t.r("            os.mkfifo(self.mk_datei, 0o600)", "            raise Umgebung(\"FIFO gibt es unter Windows nicht\")")
    # an elevated account makes files with the owner Administrators; under Unix they belong to the user
    t.r("""    def start(self):
        self.ordner()
""", """    def start(self):
        self.ordner()
        win.besitz_alles(self.base)
""")
    # DI-L11: the account of this run is the own token (name `DOMAIN\name` and SID as the service forms them, `win.eigenes_konto`), the
    # system `windows`. Windows has no uid: the service reports `uid: null` and the expectation of the Windows copy says `null` too
    # (`werform.py`), so `uid` is never a placeholder; `sid` becomes `@sid` only when it is the SID of the own token (`win.wer_ersetzen`)
    t.r('''                import pwd
                # under Linux the service runs in the user namespace of beobacht_praefix (section 16): there the own uid is 0
                eigen_uid = 0 if beobacht_praefix() else os.geteuid()
                eigen = {"uid": eigen_uid, "name": pwd.getpwuid(eigen_uid).pw_name,
                         "system": "linux" if sys.platform.startswith("linux") else "macos"}''',
        '''                eigen = win.eigenes_wer()''')
    t.r('''                        for k, platz in (("uid", "@uid"), ("name", "@konto"), ("system", "@system")):
                            if w.get(k) == eigen[k]:
                                w[k] = platz''',
        '''                        win.wer_ersetzen(w, eigen)''')
    # DI-L5: the Bestand names paths in the form of the start file; its mode is the access list
    t.r('''                    r["bestand"] = json.loads(h.read().replace(self.pfad_ordner, "@ordner"))
                r["bestand_modus"] = "%04o" % stat.S_IMODE(os.lstat(self.bestand_datei).st_mode)''',
        '''                    r["bestand"] = json.loads(h.read().replace(win.unix_pfad(self.pfad_ordner), "@ordner"))
                r["bestand_modus"] = win.modus(self.bestand_datei)''')
    # DI-L3: the mode of lauf.gespraeche that the case set comes back from the case (st_mode has no Unix mode under Windows)
    t.r('''            modus = os.stat(self.gs_dir).st_mode & 0o7777''',
        '''            modus = int((self.fall.get("gespraeche") or {}).get("modus", "0700"), 8)''')
    # DI-L3: the names below the outside folder with `/` as under Unix (os.path.normpath gives `\` under Windows)
    t.r('''            r["aussen_inhalt"] = sorted(aussen) if os.path.isdir(self.aussen_dir) else None''',
        '''            r["aussen_inhalt"] = sorted(a.replace("\\\\", "/") for a in aussen) if os.path.isdir(self.aussen_dir) else None''')
    # DI-P3: the folder of lauf.protokoll gets the access list of the mode 0700 (the person and SYSTEM, full, protected, nothing inherited);
    # `os.mkdir` ignores the mode under Windows and the folder would carry what the folder above passes down
    t.r('''        os.mkdir(self.pk_dir, 0o700)
''',
        '''        os.mkdir(self.pk_dir)
        win.chmod(self.pk_dir, 0o700)
''')
    # DI-E2: `os.rename` onto an existing file fails under Windows; `os.replace` is the rename of POSIX
    t.r('''            os.rename(neu, self.fv_datei)''', '''            os.replace(neu, self.fv_datei)''')
    # the replacements above check only that the old text is there; these lines check that the Windows form of each path placeholder and of the
    # folder of the log is in the result (a dropped replacement would otherwise pass the check and put a Unix path into the start file)
    for platzhalter, pfad in (("@bestand", "self.bestand_datei"), ("@gespraeche", "self.gs_dir"), ("@firmenvorgabe", "self.fv_datei"), ("@protokoll", "self.pk_dir")):
        if 'if x == "%s":\n                return win.u(%s)' % (platzhalter, pfad) not in t.s:
            raise winpaket.Passt("pruefclient.py: der Platzhalter %s hat keinen Pfad in der Form der Startdatei" % platzhalter)
    if "        os.mkdir(self.pk_dir)\n        win.chmod(self.pk_dir, 0o700)\n" not in t.s:
        raise winpaket.Passt("pruefclient.py: der Ordner von lauf.protokoll bekommt keine Zugriffsliste")
    if "win.eigenes_wer()" not in t.s or "win.wer_ersetzen(w, eigen)" not in t.s or "@uid" in t.s or "os.environ.get(\"USERDOMAIN\"" in t.s:
        raise winpaket.Passt("pruefclient.py: wer nimmt das Konto nicht aus dem eigenen Token oder kennt noch den Platzhalter @uid")
    return t.s


def erwartung_systemroot_windows(quelle: str) -> str:
    """The runner of the Windows copy gives the expectation of every case the `SystemRoot` of the system (contract `dienst`, section 21g):
    the child reports the environment of `kind.env`, and `win_anpassung.systemroot_setzen` puts `SystemRoot` there. The mapping is
    `win_anpassung.erwartung_systemroot`; the runner takes the value from its own environment, as the check client does."""
    t = winpaket.Text("test_aussen.py", quelle)
    t.r("import tempfile\nimport time\nfrom pathlib import Path\n",
        "import tempfile\nimport time\nfrom pathlib import Path\nsys.path.insert(0, str(Path(__file__).resolve().parent))\nimport win_anpassung as win  # noqa: E402\n")
    t.r("""        if not sys.platform.startswith("linux"):
            erw = ohne_marker(erw)
""", """        if not sys.platform.startswith("linux"):
            erw = ohne_marker(erw)
        erw = win.erwartung_systemroot(erw)
""")
    return t.s


def bauen(ziel: Path | None) -> int:
    """Builds the package into `ziel` (None: only the check). Returns the exit code."""
    try:
        pc = pruefclient_windows((WERKZEUG / "pruefclient.py").read_text(encoding="utf-8"))
        ta = erwartung_systemroot_windows(winpaket.laeufer_windows((WERKZEUG / "test_aussen.py").read_text(encoding="utf-8"), "DI", "dl-"))
        na = winpaket.liste_pruefen(HIER / "nicht_anwendbar.json", CRATE_TESTS / "faelle")
        pf = pfadform.satz_abbilden(CRATE_TESTS, None, True)
        wf = werform.satz_abbilden(CRATE_TESTS, None)
    except winpaket.Passt as e:
        print("paket.py: passt nicht: %s" % e, file=sys.stderr)
        return 1
    faelle = sorted(p.stem for p in (CRATE_TESTS / "faelle").glob("*.json"))
    if ziel is None:
        print("paket.py --pruefe: %d Faelle, davon %d nicht anwendbar; alle Ersetzungen passen; %s; %s" % (len(faelle), len(na), pfadform.zeile(pf), werform.zeile(wf)))
        return 0
    ziel.mkdir(parents=True)
    winpaket.schreiben(ziel, "pruefclient_win.py", pc)
    winpaket.schreiben(ziel, "test_aussen_win.py", ta)
    for name in ("win_anpassung.py", "nicht_anwendbar.json", "lauf.ps1"):
        winpaket.schreiben(ziel, name, (HIER / name).read_text(encoding="utf-8"))
    n = winpaket.kopieren(WERKZEUG / "referenz", ziel / "referenz")
    n += winpaket.kopieren(WERKZEUG / "einstellungen", ziel / "einstellungen")
    n += winpaket.kopieren(CRATE_TESTS / "faelle", ziel / "aussentests" / "faelle")
    n += winpaket.kopieren(CRATE_TESTS / "erwartet", ziel / "aussentests" / "erwartet")
    pfadform.satz_abbilden(CRATE_TESTS, ziel / "aussentests", True)
    wf = werform.satz_abbilden(CRATE_TESTS, ziel / "aussentests")
    print("paket.py: %s: %d Faelle, davon %d nicht anwendbar, %d Dateien kopiert; %s; %s" % (ziel, len(faelle), len(na), n, pfadform.zeile(pf), werform.zeile(wf)))
    return 0


if __name__ == "__main__":
    sys.exit(bauen(winpaket.ziel_anlegen(sys.argv)))
