#!/usr/bin/env python3
"""Check and install program of a rollback bundle on Ubuntu (contract rust/spec/paket, "Gemeinsam: Rueckweg beim Update", A76).

Shipped in the bundle as `werkbank-rueckweg.py`, called by `werkbank-rueckweg.sh` as root. Order:
  1. rights, bundle sums, installed version, long-lived files; nothing is changed (exit 12, 13, 14, 10, 11);
  2. with --nur-pruefen: exit 0 after a green check;
  3. stop the running units of the package (exit 16 if one does not stop; the stopped ones start again);
  4. check the files a second time (exit 15 if red; the stopped units start again);
  5. install the package with apt-get (exit 20 if it fails; the stopped units start again), then start the stopped units.
Exit 0 only after a successful install or, with --nur-pruefen, after a green check. Lines name paths and numbers, never contents.
"""

import fnmatch
import hashlib
import json
import os
import re
import stat
import subprocess
import sys

OK = 0
FORM_NEUER = 10
FORM_UNLESBAR = 11
RECHTE = 12
BUENDEL = 13
FASSUNG_INSTALLIERT = 14
FORM_NEUER_NACH_HALT = 15
DIENST_HALT = 16
EINSPIELEN = 20
WERKZEUG = 127

DATEI_MAX = 1 << 20
TIEFE_MAX = 4
# Account names as in the package: `name` or `name@domain` (account of a directory service).
NAME_RE = re.compile(r"^[a-z_][a-z0-9._-]{0,63}(@[a-z0-9.-]{1,190})?\Z")
FASSUNG_RE = re.compile(r"^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$")


def zeile(text):
    sys.stderr.write(text + "\n")
    sys.stderr.flush()


def fassung_tupel(text):
    m = FASSUNG_RE.match(text or "")
    return tuple(int(x) for x in m.groups()) if m else None


class Umgebung:
    """The real Ubuntu system. Tests replace this class; the program itself has no switch for a test."""

    wurzeln = ("/etc/werkbank", "/var/lib/werkbank")

    def ist_root(self):
        return os.geteuid() == 0

    def _lauf(self, befehl):
        try:
            p = subprocess.run(befehl, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, timeout=120, check=False)
        except (OSError, subprocess.TimeoutExpired):
            return 127, ""
        return p.returncode, p.stdout.decode("utf-8", "replace")

    def installiert(self):
        rc, aus = self._lauf(["dpkg-query", "-W", "-f=${Version}", "werkbank"])
        return aus.strip() if rc == 0 and aus.strip() else None

    def kleiner(self, a, b):
        rc, _ = self._lauf(["dpkg", "--compare-versions", a, "lt", b])
        return rc == 0

    def _einheiten(self, vorsatz):
        rc, aus = self._lauf(
            vorsatz
            + ["list-units", "--plain", "--no-legend", "--state=active", "--type=service,socket", "werkbank-*", "wb-*"]
        )
        if rc != 0:
            return []
        namen = [z.split()[0] for z in aus.splitlines() if z.split()]
        # Sockets first: a socket left running would start its service again.
        return sorted(namen, key=lambda n: (not n.endswith(".socket"), n))

    def nutzer(self):
        rc, aus = self._lauf(["loginctl", "list-users", "--no-legend"])
        if rc != 0:
            return []
        liste = []
        for z in aus.splitlines():
            teile = z.split()
            if len(teile) < 2 or not teile[0].isdigit() or teile[0] == "0" or not NAME_RE.match(teile[1]):
                continue
            rc, aktiv = self._lauf(["systemctl", "is-active", "user@%s.service" % teile[0]])
            if rc == 0 and aktiv.strip() == "active":
                liste.append(teile[1])
        return liste

    def dienste(self):
        """The running units of the package: (user or None, unit), user units first."""
        liste = []
        for n in self.nutzer():
            liste += [(n, e) for e in self._einheiten(["systemctl", "--user", "--machine=%s@" % n])]
        liste += [(None, e) for e in self._einheiten(["systemctl"])]
        return liste

    def _systemctl(self, dienst, handlung):
        nutzer, einheit = dienst
        vorsatz = ["systemctl"] if nutzer is None else ["systemctl", "--user", "--machine=%s@" % nutzer]
        return self._lauf(vorsatz + [handlung, einheit])[0] == 0

    def halten(self, dienst):
        return self._systemctl(dienst, "stop")

    def starten(self, dienst):
        return self._systemctl(dienst, "start")

    def einspielen(self, paket):
        try:
            p = subprocess.run(["apt-get", "install", "--yes", paket], timeout=1800, check=False)
        except (OSError, subprocess.TimeoutExpired):
            return 127
        return p.returncode


def dienst_name(dienst):
    nutzer, einheit = dienst
    return einheit if nutzer is None else "%s@%s" % (einheit, nutzer)


def buendel_pruefen(buendel, angaben):
    """SHA256SUMS lists the package, rueckweg.json and the programs; each listed file is there with its sum."""
    try:
        with open(os.path.join(buendel, "SHA256SUMS"), "rb") as f:
            zeilen = f.read().decode("ascii").splitlines()
    except (OSError, UnicodeDecodeError):
        return ["SHA256SUMS"]
    soll = {}
    for z in zeilen:
        teile = z.split("  ", 1)
        if len(teile) != 2 or not re.match(r"^[0-9a-f]{64}$", teile[0]) or "/" in teile[1]:
            return ["SHA256SUMS"]
        soll[teile[1]] = teile[0]
    fehler = []
    pflicht = {angaben.get("paket", ""), "rueckweg.json"} | set(angaben.get("programme", []))
    for name in sorted(pflicht | set(soll)):
        pfad = os.path.join(buendel, name)
        try:
            with open(pfad, "rb") as f:
                ist = hashlib.sha256(f.read()).hexdigest()
        except OSError:
            fehler.append(name)
            continue
        if soll.get(name) != ist:
            fehler.append(name)
    return fehler


def lies_objekt(pfad):
    """('ok', object) | ('unlesbar', None) | ('gesperrt', None); never follows a link."""
    try:
        st = os.lstat(pfad)
    except FileNotFoundError:
        return "fehlt", None
    except OSError:
        return "gesperrt", None
    if not stat.S_ISREG(st.st_mode):
        return "gesperrt", None
    if st.st_size > DATEI_MAX:
        return "unlesbar", None
    try:
        fd = os.open(pfad, os.O_RDONLY | getattr(os, "O_NOFOLLOW", 0))
        with os.fdopen(fd, "rb") as f:
            roh = f.read(DATEI_MAX + 1)
    except OSError:
        return "gesperrt", None
    try:
        obj = json.loads(roh.decode("utf-8"))
    except (UnicodeDecodeError, ValueError):
        return "unlesbar", None
    if not isinstance(obj, dict):
        return "unlesbar", None
    return "ok", obj


def suche(wurzel, muster, tiefe=0):
    """Regular files below wurzel whose name matches muster, without following a link."""
    treffer = []
    try:
        eintraege = sorted(os.scandir(wurzel), key=lambda e: e.name)
    except OSError:
        return treffer
    for e in eintraege:
        try:
            if e.is_symlink():
                if fnmatch.fnmatchcase(e.name, muster):
                    treffer.append(e.path)
                continue
            if e.is_dir(follow_symlinks=False):
                if tiefe < TIEFE_MAX:
                    treffer += suche(e.path, muster, tiefe + 1)
            elif fnmatch.fnmatchcase(e.name, muster):
                treffer.append(e.path)
        except OSError:
            continue
    return treffer


def ordner_suche(wurzel, name, tiefe=0):
    """Folders named name below wurzel (depth at most 4), without following a link."""
    treffer = []
    try:
        eintraege = sorted(os.scandir(wurzel), key=lambda e: e.name)
    except OSError:
        return treffer
    for e in eintraege:
        try:
            if e.is_dir(follow_symlinks=False):
                if e.name == name:
                    treffer.append(e.path)
                if tiefe < TIEFE_MAX:
                    treffer += ordner_suche(e.path, name, tiefe + 1)
        except OSError:
            continue
    return treffer


def orte(formen, wurzeln):
    """[(form, path)] of all long-lived files that are there, each path once."""
    gefunden = []
    for form, angabe in formen_orte(formen):
        if angabe.startswith("name:"):
            for w in wurzeln:
                gefunden += [(form, p) for p in suche(w, angabe[5:])]
        elif angabe.startswith("ordner:"):
            name, _, muster = angabe[7:].partition("/")
            for w in wurzeln:
                for o in ordner_suche(w, name):
                    try:
                        namen = sorted(e.name for e in os.scandir(o) if fnmatch.fnmatchcase(e.name, muster))
                    except OSError:
                        namen = []
                    gefunden += [(form, os.path.join(o, n)) for n in namen]
    lauf = sorted({p for f, p in gefunden if os.path.basename(p) == "lauf.json"})
    for form, angabe in formen_orte(formen):
        if not angabe.startswith("lauf:"):
            continue
        schluessel, _, name = angabe[5:].partition("/")
        for lp in lauf:
            zustand, obj = lies_objekt(lp)
            if zustand != "ok" or not isinstance(obj.get(schluessel), str) or not os.path.isabs(obj[schluessel]):
                continue
            ziel = obj[schluessel]
            if not name:
                gefunden.append((form, ziel))
            elif "*" in name:
                try:
                    namen = sorted(e.name for e in os.scandir(ziel) if fnmatch.fnmatchcase(e.name, name))
                except OSError:
                    namen = []
                gefunden += [(form, os.path.join(ziel, n)) for n in namen]
            else:
                gefunden.append((form, os.path.join(ziel, name)))
    gesehen, liste = set(), []
    for form, p in gefunden:
        if (form, p) not in gesehen:
            gesehen.add((form, p))
            liste.append((form, p))
    return liste


def formen_orte(formen):
    for form in sorted(formen):
        for angabe in formen[form].get("orte", []):
            yield form, angabe


def dateien_pruefen(formen, wurzeln):
    """List of (code, line) of all findings; empty when every file is in a form of the old state."""
    befunde = []
    for form, pfad in orte(formen, wurzeln):
        liest = formen[form]["liest"]
        zustand, obj = lies_objekt(pfad)
        if zustand == "fehlt":
            continue
        if zustand == "gesperrt":
            befunde.append((FORM_UNLESBAR, "rueckweg.datei_gesperrt %s %s" % (form, pfad)))
            continue
        f = obj.get("fassung") if zustand == "ok" else None
        if zustand != "ok" or isinstance(f, bool) or not isinstance(f, int):
            befunde.append((FORM_UNLESBAR, "rueckweg.form_unlesbar %s %s" % (form, pfad)))
        elif f not in liest:
            befunde.append(
                (
                    FORM_NEUER,
                    "rueckweg.form_neuer %s %s fassung=%d alt_liest=%s" % (form, pfad, f, ",".join(map(str, liest))),
                )
            )
    return befunde


def befunde_melden(befunde):
    for _, z in befunde:
        zeile(z)
    return FORM_NEUER if any(c == FORM_NEUER for c, _ in befunde) else FORM_UNLESBAR


def wieder_starten(u, gehalten):
    fehler = []
    for d in reversed(gehalten):
        if not u.starten(d):
            fehler.append(d)
            zeile("rueckweg.dienst_start %s" % dienst_name(d))
    return fehler


def ausfuehren(buendel, nur_pruefen, u):
    if not u.ist_root():
        zeile("rueckweg.rechte")
        return RECHTE
    try:
        with open(os.path.join(buendel, "rueckweg.json"), "rb") as f:
            angaben = json.loads(f.read().decode("utf-8"))
    except (OSError, UnicodeDecodeError, ValueError):
        angaben = None
    if not isinstance(angaben, dict) or angaben.get("ziel") != "deb":
        zeile("rueckweg.buendel rueckweg.json")
        return BUENDEL
    fehler = buendel_pruefen(buendel, angaben)
    if fehler:
        for name in fehler:
            zeile("rueckweg.buendel %s" % name)
        return BUENDEL
    c = angaben["version"]
    ist = u.installiert()
    if ist is None or not u.kleiner(ist, c):
        zeile("rueckweg.fassung_installiert %s" % (ist or "keine"))
        return FASSUNG_INSTALLIERT
    formen = angaben["formen"]
    # A form unknown to the old state: it does not read such files; a note only, the code stays.
    for f in angaben.get("unbekannt", []):
        zeile("rueckweg.form_bei_alt_unbekannt %s" % f)
    befunde = dateien_pruefen(formen, u.wurzeln)
    if befunde:
        code = befunde_melden(befunde)
        zeile("rueckweg: abgesagt, nichts geaendert")
        return code
    if nur_pruefen:
        zeile("rueckweg: ok %s geprueft" % c)
        return OK
    gehalten = []
    for d in u.dienste():
        if not u.halten(d):
            zeile("rueckweg.dienst_halt %s" % dienst_name(d))
            wieder_starten(u, gehalten)
            zeile("rueckweg: abgesagt, Dienste wieder gestartet")
            return DIENST_HALT
        gehalten.append(d)
    befunde = dateien_pruefen(formen, u.wurzeln)
    if befunde:
        for _, z in befunde:
            zeile(z.replace("rueckweg.form_neuer ", "rueckweg.form_neuer_nach_halt ", 1))
        wieder_starten(u, gehalten)
        zeile("rueckweg: abgesagt, Dienste wieder gestartet")
        return FORM_NEUER_NACH_HALT
    rc = u.einspielen(os.path.join(buendel, angaben["paket"]))
    if rc != 0:
        zeile("rueckweg.einspielen rc=%d log=/var/log/apt/term.log" % rc)
        wieder_starten(u, gehalten)
        return EINSPIELEN
    wieder_starten(u, gehalten)
    zeile("rueckweg: ok %s" % c)
    return OK


def main(argv):
    nur_pruefen = False
    for a in argv:
        if a == "--nur-pruefen":
            nur_pruefen = True
        else:
            zeile("usage: werkbank-rueckweg.sh [--nur-pruefen]")
            return 64
    return ausfuehren(os.path.dirname(os.path.abspath(__file__)), nur_pruefen, Umgebung())


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
