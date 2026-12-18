#!/usr/bin/env python3
"""Build of a rollback bundle (contract rust/spec/paket, "Gemeinsam: Rueckweg beim Update", A76).

  python3 -I -B rust/paket/rueckweg.py bauen --ziel windows|deb --alt <commit> --ueber <B> --version <C> --ausgabe <ordner>
      [--schritt 1|2] [--bauschritt <befehl>] [--repo <ordner>] [--formen <datei>]

The state of the last good version A (commit --alt) is built with the higher version C as a normal update over the broken
version B. The build exports A with git archive, changes exactly the version of the crate `dienst` (two files, four diff lines),
reads from A the numbers of `fassung` each reader of a long-lived file takes, runs the build steps of A and writes the bundle:
the package, the check and install program, rueckweg.json and SHA256SUMS.

Exit codes: 0 bundle written; 64 usage; 65 a rueckweg.* code or code 65 of the build steps; 70 a build step fails; 127 a tool is
missing. On every code other than 0 --ausgabe holds no bundle.
"""

import hashlib
import io
import json
import os
import re
import shutil
import subprocess
import sys
import tarfile

HIER = os.path.dirname(os.path.abspath(__file__))
FASSUNG_RE = re.compile(r"^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$")
DIENST_TOML = "rust/crates/dienst/Cargo.toml"
WORKSPACE_TOML = "rust/Cargo.toml"
LOCK = "rust/Cargo.lock"
SH_HUELLE = (
    "#!/bin/sh\n"
    "# Check and install program of a rollback bundle (contract rust/spec/paket, A76). Run as root.\n"
    "set -u\n"
    'command -v python3 >/dev/null 2>&1 || { echo "rueckweg.python3_fehlt" >&2; exit 127; }\n'
    'hier=$(cd "$(dirname "$0")" && pwd) || exit 13\n'
    'exec python3 -I -B "$hier/werkbank-rueckweg.py" "$@"\n'
)


class Abbruch(Exception):
    def __init__(self, code, text):
        super().__init__(text)
        self.code = code
        self.text = text


def fassung(text, name):
    m = FASSUNG_RE.match(text or "")
    if not m:
        raise Abbruch(64, "rueckweg.aufruf %s ist keine Fassung a.b.c" % name)
    t = tuple(int(x) for x in m.groups())
    if t[0] > 255 or t[1] > 255 or t[2] > 65535:
        raise Abbruch(64, "rueckweg.aufruf %s liegt ueber 255.255.65535" % name)
    return t


def git(repo, *args, roh=False, pruefen=True):
    try:
        p = subprocess.run(["git", "-C", repo] + list(args), stdout=subprocess.PIPE, stderr=subprocess.PIPE, check=False)
    except OSError:
        raise Abbruch(127, "rueckweg.werkzeug git")
    if pruefen and p.returncode != 0:
        return None
    return p.stdout if roh else p.stdout.decode("utf-8", "replace")


def toml_abschnitt_fassung(text, abschnitt):
    """The value of `version = "..."` in the section [abschnitt]; None if missing; 'workspace' for version.workspace = true."""
    drin = False
    for z in text.splitlines():
        s = z.strip()
        if s.startswith("["):
            drin = s == "[%s]" % abschnitt
            continue
        if not drin:
            continue
        m = re.match(r'^version\s*=\s*"([^"]*)"\s*$', s)
        if m:
            return m.group(1)
        if re.match(r"^version\.workspace\s*=\s*true\s*$", s):
            return "workspace"
    return None


def dienst_fassung(repo, commit):
    """(version, file that holds it) of the crate dienst at commit, or None."""
    text = git(repo, "show", "%s:%s" % (commit, DIENST_TOML))
    if text is None:
        return None
    v = toml_abschnitt_fassung(text, "package")
    if v == "workspace":
        ws = git(repo, "show", "%s:%s" % (commit, WORKSPACE_TOML))
        v = toml_abschnitt_fassung(ws or "", "workspace.package")
        return (v, WORKSPACE_TOML) if v else None
    return (v, DIENST_TOML) if v else None


def formen_lesen(pfad):
    orte, leser = {}, {}
    try:
        with open(pfad, encoding="utf-8") as f:
            zeilen = f.read().splitlines()
    except OSError:
        raise Abbruch(127, "rueckweg.formen_fehlt %s" % pfad)
    for nr, z in enumerate(zeilen, 1):
        if not z.strip() or z.startswith("#"):
            continue
        teile = z.split("\t")
        if teile[0] == "ort" and len(teile) == 3:
            orte.setdefault(teile[1], []).append(teile[2])
        elif teile[0] == "leser" and len(teile) == 4:
            leser.setdefault(teile[1], []).append((teile[2], teile[3]))
        else:
            raise Abbruch(65, "rueckweg.formen_zeile %d" % nr)
    return orte, leser


def mengen(repo, commit, orte, leser):
    """{form: {"liest": [..], "orte": [..], "leser": [..]}} from the readers of the old state.

    A form whose one reader file does not exist at the old state at all is unknown there: {"unbekannt": True}. The old state
    does not read such files, so they are dead remains for it (decision of the orchestrator, 16.12.2026). A missing file among
    several reader lines, or a file that is there without exactly one match, stays fail closed (rueckweg.leser_unbekannt).
    """
    aus = {}
    for form in sorted(set(orte) | set(leser)):
        if form not in orte or form not in leser:
            raise Abbruch(65, "rueckweg.leser_unbekannt %s" % form)
        menge, belege = None, []
        if len(leser[form]) == 1 and leser[form][0][0] != "-" and leser[form][0][1] != "-":
            if git_fehlt(repo, commit, leser[form][0][0]):
                aus[form] = {"unbekannt": True, "orte": orte[form], "leser": [leser[form][0][0]]}
                continue
        for datei, muster in leser[form]:
            if datei == "-" or muster == "-":
                raise Abbruch(65, "rueckweg.leser_unbekannt %s" % form)
            text = git(repo, "show", "%s:%s" % (commit, datei))
            if text is None:
                raise Abbruch(65, "rueckweg.leser_unbekannt %s" % form)
            try:
                treffer = list(re.finditer(muster, text))
            except re.error:
                raise Abbruch(65, "rueckweg.leser_unbekannt %s" % form)
            if len(treffer) != 1 or treffer[0].lastindex != 1:
                raise Abbruch(65, "rueckweg.leser_unbekannt %s" % form)
            zahlen = {int(x) for x in re.findall(r"\d+", treffer[0].group(1))}
            if not zahlen:
                raise Abbruch(65, "rueckweg.leser_unbekannt %s" % form)
            zeile = text.count("\n", 0, treffer[0].start()) + 1
            belege.append("%s:%d" % (datei, zeile))
            menge = zahlen if menge is None else menge & zahlen
        if not menge:
            raise Abbruch(65, "rueckweg.leser_unbekannt %s" % form)
        aus[form] = {"liest": sorted(menge), "orte": orte[form], "leser": belege}
    return aus


def git_fehlt(repo, commit, datei):
    """True only if the path does not exist at commit (no entry in its tree); a folder or any other entry is not missing."""
    aus = git(repo, "ls-tree", "--name-only", commit, "--", datei)
    if aus is None:
        raise Abbruch(127, "rueckweg.werkzeug git ls-tree")
    return aus.strip() == ""


def kollision(repo, c_text):
    if (git(repo, "tag", "-l", "v" + c_text) or "").strip():
        raise Abbruch(65, "rueckweg.fassung_vergeben v%s" % c_text)
    liste = git(repo, "log", "--all", "--format=%H", "--", DIENST_TOML, WORKSPACE_TOML)
    if liste is None:
        raise Abbruch(127, "rueckweg.werkzeug git log")
    for commit in liste.split():
        f = dienst_fassung(repo, commit)
        if f and f[0] == c_text:
            raise Abbruch(65, "rueckweg.fassung_vergeben %s" % commit)


def ersetze_einmal(text, alt, neu, name):
    if text.count(alt) != 1:
        raise Abbruch(65, "rueckweg.stand_abweichung %s" % name)
    return text.replace(alt, neu)


def geaenderte_zeilen(a, b):
    za, zb = a.split("\n"), b.split("\n")
    if len(za) != len(zb):
        return None
    return sum(1 for x, y in zip(za, zb) if x != y)


def stand_holen(repo, commit, ziel, a_text, c_text, toml_datei):
    roh = git(repo, "archive", "--format=tar", commit, roh=True)
    if roh is None:
        raise Abbruch(70, "rueckweg.archiv")
    with tarfile.open(fileobj=io.BytesIO(roh)) as t:
        if hasattr(tarfile, "data_filter"):
            t.extractall(ziel, filter="data")
        else:
            for m in t.getmembers():
                if m.name.startswith("/") or ".." in m.name.split("/") or m.issym() or m.islnk():
                    raise Abbruch(65, "rueckweg.stand_abweichung %s" % m.name)
            t.extractall(ziel)
    aenderungen = []
    p = os.path.join(ziel, toml_datei)
    with open(p, encoding="utf-8") as f:
        alt = f.read()
    abschnitt = "package" if toml_datei == DIENST_TOML else "workspace.package"
    neu = toml_version_setzen(alt, abschnitt, a_text, c_text)
    aenderungen.append((p, alt, neu))
    p = os.path.join(ziel, LOCK)
    try:
        with open(p, encoding="utf-8") as f:
            alt = f.read()
    except OSError:
        raise Abbruch(65, "rueckweg.stand_abweichung %s" % LOCK)
    kopf = '[[package]]\nname = "dienst"\nversion = "%s"\n' % a_text
    neu = ersetze_einmal(alt, kopf, '[[package]]\nname = "dienst"\nversion = "%s"\n' % c_text, LOCK)
    aenderungen.append((p, alt, neu))
    for p, alt, neu in aenderungen:
        if geaenderte_zeilen(alt, neu) != 1:
            raise Abbruch(65, "rueckweg.stand_abweichung %s" % os.path.relpath(p, ziel))
        with open(p, "w", encoding="utf-8") as f:
            f.write(neu)
    return [os.path.relpath(p, ziel) for p, _, _ in aenderungen]


def toml_version_setzen(text, abschnitt, a_text, c_text):
    zeilen = text.split("\n")
    drin, treffer = False, []
    for i, z in enumerate(zeilen):
        s = z.strip()
        if s.startswith("["):
            drin = s == "[%s]" % abschnitt
            continue
        if drin and re.match(r'^version\s*=\s*"%s"\s*$' % re.escape(a_text), s):
            treffer.append(i)
    if len(treffer) != 1:
        raise Abbruch(65, "rueckweg.stand_abweichung %s" % abschnitt)
    i = treffer[0]
    zeilen[i] = zeilen[i].replace('"%s"' % a_text, '"%s"' % c_text, 1)
    return "\n".join(zeilen)


def sha256(pfad):
    h = hashlib.sha256()
    with open(pfad, "rb") as f:
        for stueck in iter(lambda: f.read(1 << 20), b""):
            h.update(stueck)
    return h.hexdigest()


def bauen(a):
    b = fassung(a.ueber, "--ueber")
    c = fassung(a.version, "--version")
    if a.ziel not in ("windows", "deb"):
        raise Abbruch(64, "rueckweg.aufruf --ziel windows|deb")
    if a.schritt not in (None, "1", "2"):
        raise Abbruch(64, "rueckweg.aufruf --schritt 1|2")
    if a.ziel == "windows" and not a.bauschritt:
        raise Abbruch(64, "rueckweg.aufruf --bauschritt ist fuer windows Pflicht")
    ausgabe = os.path.abspath(a.ausgabe)
    if os.path.lexists(ausgabe) or os.path.lexists(ausgabe + ".neu") or os.path.lexists(ausgabe + ".arbeit"):
        raise Abbruch(64, "rueckweg.aufruf --ausgabe besteht schon")
    repo = a.repo or os.path.dirname(os.path.dirname(HIER))
    commit = (git(repo, "rev-parse", "--verify", "--quiet", a.alt + "^{commit}") or "").strip()
    if not re.match(r"^[0-9a-f]{40}$", commit):
        raise Abbruch(64, "rueckweg.aufruf --alt loest nicht auf")
    baum = (git(repo, "rev-parse", commit + "^{tree}") or "").strip()
    fa = dienst_fassung(repo, commit)
    if not fa or not FASSUNG_RE.match(fa[0]):
        raise Abbruch(65, "rueckweg.fassung_alt")
    a_text, toml_datei = fa
    a_t = tuple(int(x) for x in a_text.split("."))
    if not (c > b and c > a_t):
        raise Abbruch(65, "rueckweg.fassung_nicht_hoeher %s ueber=%s alt=%s" % (a.version, a.ueber, a_text))
    kollision(repo, a.version)
    orte, leser = formen_lesen(a.formen or os.path.join(HIER, "rueckweg", "formen.txt"))
    formen = mengen(repo, commit, orte, leser)

    arbeit = ausgabe + ".arbeit"
    neu = ausgabe + ".neu"
    os.makedirs(arbeit)
    try:
        stand = os.path.join(arbeit, "stand")
        os.makedirs(stand)
        geaendert = stand_holen(repo, commit, stand, a_text, a.version, toml_datei)
        paketordner = os.path.join(arbeit, "paket")
        os.makedirs(paketordner)
        umg = dict(os.environ, WB_RUECKWEG_VERSION=a.version, WB_RUECKWEG_AUSGABE=paketordner)
        if a.bauschritt:
            befehl = ["sh", "-c", a.bauschritt]
            if a.schritt:
                umg["WB_RUECKWEG_SCHRITT"] = a.schritt
        else:
            befehl = [os.path.join(stand, "rust", "paket.sh"), "deb", "--version", a.version, "--ausgabe", paketordner]
            if a.schritt:
                try:
                    with open(befehl[0], encoding="utf-8") as f:
                        kennt = "--schritt" in f.read()
                except OSError:
                    kennt = False
                if not kennt:
                    raise Abbruch(64, "rueckweg.aufruf der alte Stand kennt --schritt nicht")
                befehl += ["--schritt", a.schritt]
        try:
            rc = subprocess.run(befehl, cwd=stand, env=umg, check=False).returncode
        except OSError:
            raise Abbruch(127, "rueckweg.werkzeug %s" % befehl[0])
        if rc != 0:
            raise Abbruch(65 if rc == 65 else 127 if rc == 127 else 70, "rueckweg.bauschritt rc=%d" % rc)
        if a.ziel == "deb":
            paket = "werkbank_%s_amd64.deb" % a.version
            programme = ["werkbank-rueckweg.sh", "werkbank-rueckweg.py"]
        else:
            paket = "wb-%s-windows-x64-unsigniert.msi" % a.version
            programme = ["rueckweg.ps1"]
        if not os.path.isfile(os.path.join(paketordner, paket)) or os.path.islink(os.path.join(paketordner, paket)):
            raise Abbruch(70, "rueckweg.paket_fehlt %s" % paket)
        os.makedirs(neu)
        shutil.copyfile(os.path.join(paketordner, paket), os.path.join(neu, paket))
        if a.ziel == "deb":
            with open(os.path.join(neu, "werkbank-rueckweg.sh"), "w", encoding="utf-8") as f:
                f.write(SH_HUELLE)
            os.chmod(os.path.join(neu, "werkbank-rueckweg.sh"), 0o755)
            shutil.copyfile(os.path.join(HIER, "rueckweg", "ziel.py"), os.path.join(neu, "werkbank-rueckweg.py"))
        else:
            shutil.copyfile(os.path.join(HIER, "rueckweg", "rueckweg.ps1"), os.path.join(neu, "rueckweg.ps1"))
        angaben = {
            "fassung": 1,
            "ziel": a.ziel,
            "alt": {"commit": commit, "baum": baum, "fassung": a_text},
            "ueber": a.ueber,
            "version": a.version,
            "geaendert": geaendert,
            "paket": paket,
            "paket_sha256": sha256(os.path.join(neu, paket)),
            "programme": programme,
            "formen": {f: {"liest": v["liest"], "orte": v["orte"]} for f, v in formen.items() if not v.get("unbekannt")},
            "leser": {f: v["leser"] for f, v in formen.items() if not v.get("unbekannt")},
            "unbekannt": sorted(f for f, v in formen.items() if v.get("unbekannt")),
        }
        if a.schritt:
            angaben["schritt"] = a.schritt
        with open(os.path.join(neu, "rueckweg.json"), "w", encoding="utf-8") as f:
            json.dump(angaben, f, indent=1, sort_keys=True, ensure_ascii=True)
            f.write("\n")
        namen = sorted(os.listdir(neu))
        with open(os.path.join(neu, "SHA256SUMS"), "w", encoding="ascii") as f:
            for n in namen:
                f.write("%s  %s\n" % (sha256(os.path.join(neu, n)), n))
        os.rename(neu, ausgabe)
    except BaseException:
        if os.path.isdir(neu):
            shutil.rmtree(neu)
        raise
    finally:
        shutil.rmtree(arbeit, ignore_errors=True)
    print("rueckweg: buendel %s" % ausgabe)
    print("rueckweg: SHA256SUMS sha256 %s" % sha256(os.path.join(ausgabe, "SHA256SUMS")))
    print("rueckweg: die Fassung %s ist vergeben; die naechste echte Fassung liegt ueber %s" % (a.version, a.version))
    return 0


class Argumente:
    pass


def argumente(argv):
    if not argv or argv[0] != "bauen":
        raise Abbruch(64, "usage: rueckweg.py bauen --ziel windows|deb --alt <commit> --ueber <B> --version <C> --ausgabe <ordner>")
    a = Argumente()
    werte = {"--ziel": None, "--alt": None, "--ueber": None, "--version": None, "--ausgabe": None, "--schritt": None,
             "--bauschritt": None, "--repo": None, "--formen": None}
    rest = argv[1:]
    while rest:
        k = rest.pop(0)
        if k not in werte or not rest or werte[k] is not None:
            raise Abbruch(64, "rueckweg.aufruf %s" % k)
        werte[k] = rest.pop(0)
    for k in ("--ziel", "--alt", "--ueber", "--version", "--ausgabe"):
        if werte[k] is None:
            raise Abbruch(64, "rueckweg.aufruf %s fehlt" % k)
    for k, v in werte.items():
        setattr(a, k[2:], v)
    return a


def main(argv):
    try:
        return bauen(argumente(argv))
    except Abbruch as e:
        sys.stderr.write(e.text + "\n")
        return e.code


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
