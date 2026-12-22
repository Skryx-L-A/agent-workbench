#!/usr/bin/env python3
"""Cases of the rollback as update (contract rust/spec/paket, "Gemeinsam: Rueckweg beim Update", A76).

Standard library only, no network, scratch files in temporary folders. RW-B* build a bundle from a scratch git repository with a
stand-in for the build steps of the old state; RW-P* run the check and install program of Ubuntu (ziel.py) against scratch
folders with a stand-in system; RW-W* run rueckweg.ps1 the same way under PowerShell (the program named by WB_PWSH, else pwsh in
PATH; without it the RW-W* cases fail, they are never skipped). RW-L checks the patterns of formen.txt against the readers of
this tree.

  python3 -I -B rust/paket/test_rueckweg.py
"""

import hashlib
import importlib.util
import json
import os
import shutil
import subprocess
import sys
import tempfile
import unittest

HIER = os.path.dirname(os.path.abspath(__file__))
RUST = os.path.dirname(HIER)
WERKZEUG = os.path.join(HIER, "rueckweg.py")
ZIEL = os.path.join(HIER, "rueckweg", "ziel.py")
PS1 = os.path.join(HIER, "rueckweg", "rueckweg.ps1")
FORMEN = os.path.join(HIER, "rueckweg", "formen.txt")

GIT_UMG = {
    "GIT_CONFIG_GLOBAL": os.devnull,
    "GIT_CONFIG_NOSYSTEM": "1",
    "GIT_AUTHOR_NAME": "Test",
    "GIT_AUTHOR_EMAIL": "test@example.invalid",
    "GIT_COMMITTER_NAME": "Test",
    "GIT_COMMITTER_EMAIL": "test@example.invalid",
    "GIT_AUTHOR_DATE": "2026-12-16T00:00:00Z",
    "GIT_COMMITTER_DATE": "2026-12-16T00:00:00Z",
}

TEST_FORMEN = (
    "ort\tlauf\tname:lauf.json\n"
    "leser\tlauf\trust/crates/lauf/src/leser.rs\tlauf_fassung == (\\d+);\n"
    "ort\tmarken\tname:ordnermarken.json\n"
    "ort\tmarken\tlauf:zustand/ordnermarken.json\n"
    "leser\tmarken\trust/crates/lauf/src/marke.rs\tmarke_fassung in \\[([^]]*)\\];\n"
)

PAKET_SH = (
    "#!/bin/sh\n"
    "# stand-in for the build steps of the old state; like rust/paket.sh it works in its own folder\n"
    'cd "$(dirname "$0")" || exit 64\n'
    'v=""; a=""; s=""\n'
    'while [ $# -gt 0 ]; do case "$1" in --version) v=$2; shift 2;; --ausgabe) a=$2; shift 2;;'
    " --schritt) s=$2; shift 2;; *) shift;; esac; done\n"
    'rc=${WB_TEST_BAU_RC:-0}; [ "$rc" = 0 ] || exit "$rc"\n'
    '{ cat crates/dienst/Cargo.toml; echo "schritt=$s"; } > "$a/werkbank_${v}_amd64.deb"\n'
)


def git(repo, *args):
    umg = dict(os.environ, **GIT_UMG)
    return subprocess.run(["git", "-C", repo] + list(args), env=umg, check=True, stdout=subprocess.PIPE).stdout.decode()


def schreibe(pfad, text, modus=None):
    os.makedirs(os.path.dirname(pfad), exist_ok=True)
    with open(pfad, "w", encoding="utf-8") as f:
        f.write(text)
    if modus:
        os.chmod(pfad, modus)


def sha(pfad):
    with open(pfad, "rb") as f:
        return hashlib.sha256(f.read()).hexdigest()


def lade_ziel():
    spec = importlib.util.spec_from_file_location("rueckweg_ziel", ZIEL)
    m = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(m)
    return m


ziel = lade_ziel()


def lade_werkzeug():
    spec = importlib.util.spec_from_file_location("rueckweg_werkzeug", WERKZEUG)
    m = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(m)
    return m


class BauRepo:
    """A scratch repository with the state A (dienst 0.1.4) and, on a second branch, a commit with dienst 0.1.9."""

    def __init__(self, wurzel, workspace=False, marke_text="marke_fassung in [1];", paket_sh=PAKET_SH):
        self.repo = os.path.join(wurzel, "repo")
        os.makedirs(self.repo)
        git(self.repo, "init", "-q", "-b", "development")
        if workspace:
            schreibe(os.path.join(self.repo, "rust/Cargo.toml"),
                     '[workspace]\nmembers = ["crates/dienst"]\n\n[workspace.package]\nversion = "0.1.4"\nedition = "2024"\n')
            schreibe(os.path.join(self.repo, "rust/crates/dienst/Cargo.toml"),
                     '[package]\nname = "dienst"\nversion.workspace = true\n')
        else:
            schreibe(os.path.join(self.repo, "rust/Cargo.toml"), '[workspace]\nmembers = ["crates/dienst"]\n')
            schreibe(os.path.join(self.repo, "rust/crates/dienst/Cargo.toml"),
                     '[package]\nname = "dienst"\nversion = "0.1.4"\nedition = "2024"\n\n[dependencies]\nserde = { version = "1" }\n')
        schreibe(os.path.join(self.repo, "rust/Cargo.lock"),
                 'version = 4\n\n[[package]]\nname = "anker"\nversion = "0.1.4"\n\n'
                 '[[package]]\nname = "dienst"\nversion = "0.1.4"\ndependencies = [\n "serde",\n]\n')
        # the reader file of state A lives only in this throwaway repository; the parts stay apart so the reference gate of the
        # export does not take the path for a file of this repository
        schreibe(os.path.join(self.repo, "rust", "crates", "lauf", "src", "leser.rs"), "if lauf_fassung == 1; {}\n")
        schreibe(os.path.join(self.repo, "rust/crates/lauf/src/marke.rs"), "fn f() {}\n" + marke_text + "\n")
        schreibe(os.path.join(self.repo, "rust/paket.sh"), paket_sh, 0o755)
        git(self.repo, "add", "-A")
        git(self.repo, "commit", "-q", "-m", "state A")
        self.a = git(self.repo, "rev-parse", "HEAD").strip()
        self.formen = os.path.join(wurzel, "formen.txt")
        schreibe(self.formen, TEST_FORMEN)

    def anderer_zweig(self, fassung):
        git(self.repo, "checkout", "-q", "-b", "anders")
        p = os.path.join(self.repo, "rust/crates/dienst/Cargo.toml")
        with open(p, encoding="utf-8") as f:
            t = f.read()
        schreibe(p, t.replace('"0.1.4"', '"%s"' % fassung))
        git(self.repo, "commit", "-q", "-am", "other")
        git(self.repo, "checkout", "-q", "development")


def bau(repo, ausgabe, *extra, ziel_art="deb", alt=None, ueber="0.1.5", version="0.1.6", umg=None):
    befehl = [sys.executable, "-I", "-B", WERKZEUG, "bauen", "--ziel", ziel_art, "--alt", alt or repo.a, "--ueber", ueber,
              "--version", version, "--ausgabe", ausgabe, "--repo", repo.repo, "--formen", repo.formen] + list(extra)
    e = dict(os.environ, **GIT_UMG)
    e.update(umg or {})
    p = subprocess.run(befehl, env=e, stdout=subprocess.PIPE, stderr=subprocess.PIPE, check=False)
    return p.returncode, p.stdout.decode(), p.stderr.decode()


class Bau(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.mkdtemp(prefix="wb-rueckweg-bau-")
        self.aus = os.path.join(self.tmp, "aus")

    def tearDown(self):
        shutil.rmtree(self.tmp)

    def kein_buendel(self):
        for n in ("aus", "aus.neu", "aus.arbeit"):
            self.assertFalse(os.path.lexists(os.path.join(self.tmp, n)), n)

    def test_rw_b1_gueltig(self):
        r = BauRepo(self.tmp)
        rc, out, err = bau(r, self.aus)
        self.assertEqual(rc, 0, err)
        namen = sorted(os.listdir(self.aus))
        self.assertEqual(namen, ["SHA256SUMS", "rueckweg.json", "werkbank-rueckweg.py", "werkbank-rueckweg.sh",
                                 "werkbank_0.1.6_amd64.deb"])
        with open(os.path.join(self.aus, "rueckweg.json"), encoding="utf-8") as f:
            j = json.load(f)
        self.assertEqual(j["alt"], {"commit": r.a, "baum": git(r.repo, "rev-parse", r.a + "^{tree}").strip(), "fassung": "0.1.4"})
        self.assertEqual((j["ueber"], j["version"], j["ziel"]), ("0.1.5", "0.1.6", "deb"))
        self.assertEqual(j["geaendert"], ["rust/crates/dienst/Cargo.toml", "rust/Cargo.lock"])
        self.assertEqual(j["formen"]["lauf"], {"liest": [1], "orte": ["name:lauf.json"]})
        self.assertEqual(j["formen"]["marken"]["liest"], [1])
        self.assertEqual(j["leser"]["marken"], ["rust/crates/lauf/src/marke.rs:2"])
        with open(os.path.join(self.aus, "werkbank_0.1.6_amd64.deb"), encoding="utf-8") as f:
            self.assertIn('version = "0.1.6"', f.read())
        self.assertEqual(j["paket_sha256"], sha(os.path.join(self.aus, "werkbank_0.1.6_amd64.deb")))
        with open(os.path.join(self.aus, "SHA256SUMS"), encoding="ascii") as f:
            zeilen = f.read().splitlines()
        self.assertEqual(len(zeilen), 4)
        for z in zeilen:
            s, n = z.split("  ")
            self.assertEqual(s, sha(os.path.join(self.aus, n)))
        self.assertIn("die naechste echte Fassung liegt ueber 0.1.6", out)
        self.assertFalse(os.path.lexists(self.aus + ".arbeit"))
        self.assertTrue(os.access(os.path.join(self.aus, "werkbank-rueckweg.sh"), os.X_OK))

    def test_rw_b1_diff_genau_vier_zeilen(self):
        r = BauRepo(self.tmp)
        roh = os.path.join(self.tmp, "roh")
        os.makedirs(roh)
        stand = os.path.join(self.tmp, "stand")
        os.makedirs(stand)
        rueckweg = lade_werkzeug()
        geaendert = rueckweg.stand_holen(r.repo, r.a, stand, "0.1.4", "0.1.6", rueckweg.DIENST_TOML)
        self.assertEqual(geaendert, ["rust/crates/dienst/Cargo.toml", "rust/Cargo.lock"])
        subprocess.run(["git", "-C", r.repo, "archive", "--format=tar", "-o", os.path.join(self.tmp, "a.tar"), r.a], check=True)
        subprocess.run(["tar", "-xf", os.path.join(self.tmp, "a.tar"), "-C", roh], check=True)
        p = subprocess.run(["diff", "-r", roh, stand], stdout=subprocess.PIPE, check=False)
        zeilen = [z for z in p.stdout.decode().splitlines() if z.startswith(("<", ">"))]
        self.assertEqual(len(zeilen), 4, p.stdout.decode())
        # The lock entry of another crate with the same version stays.
        with open(os.path.join(stand, "rust/Cargo.lock"), encoding="utf-8") as f:
            self.assertIn('name = "anker"\nversion = "0.1.4"', f.read())

    def test_rw_b2_gleich_b(self):
        rc, _, err = bau(BauRepo(self.tmp), self.aus, version="0.1.5")
        self.assertEqual(rc, 65)
        self.assertIn("rueckweg.fassung_nicht_hoeher", err)
        self.kein_buendel()

    def test_rw_b3_unter_a(self):
        rc, _, err = bau(BauRepo(self.tmp), self.aus, ueber="0.1.0", version="0.1.3")
        self.assertEqual(rc, 65)
        self.assertIn("rueckweg.fassung_nicht_hoeher", err)
        self.kein_buendel()

    def test_rw_b4_anderer_zweig(self):
        r = BauRepo(self.tmp)
        r.anderer_zweig("0.1.6")
        rc, _, err = bau(r, self.aus)
        self.assertEqual(rc, 65)
        self.assertIn("rueckweg.fassung_vergeben", err)
        self.kein_buendel()
        rc, _, err = bau(r, self.aus, version="0.1.7")
        self.assertEqual(rc, 0, err)

    def test_rw_b5_tag(self):
        r = BauRepo(self.tmp)
        git(r.repo, "tag", "v0.1.6")
        rc, _, err = bau(r, self.aus)
        self.assertEqual(rc, 65)
        self.assertIn("rueckweg.fassung_vergeben v0.1.6", err)
        self.kein_buendel()

    def test_rw_b6_leser_fehlt_oder_zweimal(self):
        for text in ("kein Muster;", "marke_fassung in [1];\nmarke_fassung in [1];"):
            with self.subTest(text=text):
                t = tempfile.mkdtemp(dir=self.tmp)
                rc, _, err = bau(BauRepo(t, marke_text=text), os.path.join(t, "aus"))
                self.assertEqual(rc, 65)
                self.assertIn("rueckweg.leser_unbekannt marken", err)
                self.assertFalse(os.path.lexists(os.path.join(t, "aus")))

    def test_rw_b6_leser_strich(self):
        r = BauRepo(self.tmp)
        with open(r.formen, "a", encoding="utf-8") as f:
            f.write("ort\tsitzung\tlauf:sitzungen/*.json\nleser\tsitzung\t-\t-\n")
        rc, _, err = bau(r, self.aus)
        self.assertEqual(rc, 65)
        self.assertIn("rueckweg.leser_unbekannt sitzung", err)
        self.kein_buendel()

    def test_rw_b12_echte_formen_bei_alt_unbekannt(self):
        # formen.txt of this tree against an old state that has none of its reader files: every form is unknown there.
        r = BauRepo(self.tmp)
        shutil.copyfile(FORMEN, r.formen)
        rc, _, err = bau(r, self.aus)
        self.assertEqual(rc, 0, err)
        with open(os.path.join(self.aus, "rueckweg.json"), encoding="utf-8") as f:
            j = json.load(f)
        self.assertEqual(j["unbekannt"], ["bestand", "einschluss", "einstellungen", "entwurf", "halter", "harness", "lauf",
                                          "marken"])
        self.assertEqual((j["formen"], j["leser"]), ({}, {}))

    def test_rw_b12_leserdatei_fehlt(self):
        r = BauRepo(self.tmp)
        with open(r.formen, "a", encoding="utf-8") as f:
            f.write("ort\tneu\tname:neu.json\nleser\tneu\trust/crates/neu/src/leser.rs\tneu == (\\d+);\n")
        rc, _, err = bau(r, self.aus)
        self.assertEqual(rc, 0, err)
        with open(os.path.join(self.aus, "rueckweg.json"), encoding="utf-8") as f:
            j = json.load(f)
        self.assertEqual(j["unbekannt"], ["neu"])
        self.assertNotIn("neu", j["formen"])
        self.assertEqual(sorted(j["formen"]), ["lauf", "marken"])

    def test_rw_b6_eine_von_zwei_leserdateien_fehlt(self):
        # Several reader lines: a missing file is not "unknown to A" (the form may live in the other file); fail closed.
        r = BauRepo(self.tmp)
        with open(r.formen, "a", encoding="utf-8") as f:
            f.write("leser\tmarken\trust/crates/neu/src/leser.rs\tneu == (\\d+);\n")
        rc, _, err = bau(r, self.aus)
        self.assertEqual(rc, 65)
        self.assertIn("rueckweg.leser_unbekannt marken", err)
        self.kein_buendel()

    def test_rw_b6_leserpfad_ist_ordner(self):
        r = BauRepo(self.tmp)
        with open(r.formen, "a", encoding="utf-8") as f:
            f.write("ort\tneu\tname:neu.json\nleser\tneu\trust/crates/lauf/src\tneu == (\\d+);\n")
        rc, _, err = bau(r, self.aus)
        self.assertEqual(rc, 65)
        self.assertIn("rueckweg.leser_unbekannt neu", err)
        self.kein_buendel()

    def test_rw_b7_alt_unbekannt(self):
        rc, _, err = bau(BauRepo(self.tmp), self.aus, alt="gibt-es-nicht")
        self.assertEqual(rc, 64)
        self.kein_buendel()

    def test_rw_b8_bauschritt_rot(self):
        for rc_bau, soll in (("65", 65), ("1", 70), ("127", 127)):
            with self.subTest(rc=rc_bau):
                t = tempfile.mkdtemp(dir=self.tmp)
                rc, _, err = bau(BauRepo(t), os.path.join(t, "aus"), umg={"WB_TEST_BAU_RC": rc_bau})
                self.assertEqual(rc, soll, err)
                self.assertIn("rueckweg.bauschritt rc=%s" % rc_bau, err)
                for n in ("aus", "aus.neu", "aus.arbeit"):
                    self.assertFalse(os.path.lexists(os.path.join(t, n)), n)

    def test_rw_b8_paket_fehlt(self):
        r = BauRepo(self.tmp, paket_sh="#!/bin/sh\nexit 0\n")
        rc, _, err = bau(r, self.aus)
        self.assertEqual(rc, 70)
        self.assertIn("rueckweg.paket_fehlt werkbank_0.1.6_amd64.deb", err)
        self.kein_buendel()

    def test_rw_b9_zweimal_gleich(self):
        r = BauRepo(self.tmp)
        rc1, _, e1 = bau(r, self.aus)
        rc2, _, e2 = bau(r, self.aus + "2")
        self.assertEqual((rc1, rc2), (0, 0), e1 + e2)
        for n in ("rueckweg.json", "werkbank_0.1.6_amd64.deb", "SHA256SUMS"):
            self.assertEqual(sha(os.path.join(self.aus, n)), sha(os.path.join(self.aus + "2", n)), n)

    def test_rw_b10_menge(self):
        r = BauRepo(self.tmp, marke_text='marke_fassung in ["1" | "2"];')
        rc, _, err = bau(r, self.aus)
        self.assertEqual(rc, 0, err)
        with open(os.path.join(self.aus, "rueckweg.json"), encoding="utf-8") as f:
            self.assertEqual(json.load(f)["formen"]["marken"]["liest"], [1, 2])

    def test_rw_b10_schnitt_zweier_leser(self):
        r = BauRepo(self.tmp, marke_text='marke_fassung in ["1" | "2"];\nauch: [2, 3];')
        with open(r.formen, "a", encoding="utf-8") as f:
            f.write("leser\tmarken\trust/crates/lauf/src/marke.rs\tauch: \\[([^]]*)\\];\n")
        rc, _, err = bau(r, self.aus)
        self.assertEqual(rc, 0, err)
        with open(os.path.join(self.aus, "rueckweg.json"), encoding="utf-8") as f:
            self.assertEqual(json.load(f)["formen"]["marken"]["liest"], [2])

    def test_rw_b11_workspace(self):
        r = BauRepo(self.tmp, workspace=True)
        rc, _, err = bau(r, self.aus)
        self.assertEqual(rc, 0, err)
        with open(os.path.join(self.aus, "rueckweg.json"), encoding="utf-8") as f:
            self.assertEqual(json.load(f)["geaendert"], ["rust/Cargo.toml", "rust/Cargo.lock"])

    def test_aufruf(self):
        r = BauRepo(self.tmp)
        for extra, kw in (
            ([], {"version": "0.01.6"}),
            ([], {"version": "256.0.0"}),
            ([], {"ziel_art": "pkg"}),
            ([], {"ziel_art": "windows"}),
            (["--schritt", "3"], {}),
        ):
            with self.subTest(extra=extra, kw=kw):
                rc, _, _ = bau(r, self.aus, *extra, **kw)
                self.assertEqual(rc, 64)
                self.kein_buendel()
        os.makedirs(self.aus)
        rc, _, err = bau(r, self.aus)
        self.assertEqual(rc, 64)
        self.assertIn("besteht schon", err)

    def test_windows_mit_bauschritt(self):
        r = BauRepo(self.tmp)
        schritt = 'cp rust/crates/dienst/Cargo.toml "$WB_RUECKWEG_AUSGABE/wb-${WB_RUECKWEG_VERSION}-windows-x64-unsigniert.msi"'
        rc, _, err = bau(r, self.aus, "--bauschritt", schritt, ziel_art="windows")
        self.assertEqual(rc, 0, err)
        self.assertEqual(sorted(os.listdir(self.aus)),
                         ["SHA256SUMS", "rueckweg.json", "rueckweg.ps1", "wb-0.1.6-windows-x64-unsigniert.msi"])

    def test_schritt_weitergereicht(self):
        r = BauRepo(self.tmp, paket_sh=PAKET_SH + "# --schritt\n")
        rc, _, err = bau(r, self.aus, "--schritt", "1")
        self.assertEqual(rc, 0, err)
        with open(os.path.join(self.aus, "werkbank_0.1.6_amd64.deb"), encoding="utf-8") as f:
            self.assertIn("schritt=1", f.read())


def buendel_bauen(ordner, ziel_art, formen=None, version="0.1.6", unbekannt=None):
    os.makedirs(ordner, exist_ok=True)
    if ziel_art == "deb":
        paket, programme = "werkbank_%s_amd64.deb" % version, ["werkbank-rueckweg.sh", "werkbank-rueckweg.py"]
        shutil.copyfile(ZIEL, os.path.join(ordner, "werkbank-rueckweg.py"))
        schreibe(os.path.join(ordner, "werkbank-rueckweg.sh"), "#!/bin/sh\n")
    else:
        paket, programme = "wb-%s-windows-x64-unsigniert.msi" % version, ["rueckweg.ps1"]
        shutil.copyfile(PS1, os.path.join(ordner, "rueckweg.ps1"))
    schreibe(os.path.join(ordner, paket), "paket\n")
    angaben = {
        "fassung": 1, "ziel": ziel_art, "version": version, "paket": paket, "programme": programme,
        "unbekannt": unbekannt or [],
        "formen": formen or {
            "lauf": {"liest": [1], "orte": ["name:lauf.json"]},
            "marken": {"liest": [1], "orte": ["name:ordnermarken.json", "lauf:zustand/ordnermarken.json"]},
            "einstellungen": {"liest": [1, 2, 3], "orte": ["lauf:einstellungen"]},
            "entwurf": {"liest": [1], "orte": ["ordner:entwurf/s-*.json"]},
        },
    }
    schreibe(os.path.join(ordner, "rueckweg.json"), json.dumps(angaben))
    with open(os.path.join(ordner, "SHA256SUMS"), "w", encoding="ascii") as f:
        for n in sorted(os.listdir(ordner)):
            if n != "SHA256SUMS":
                f.write("%s  %s\n" % (sha(os.path.join(ordner, n)), n))
    return paket


class Stellvertreter(ziel.Umgebung):
    def __init__(self, wurzel, root=True, installiert="0.1.5", dienste=(), halt_rot=(), einspiel_rc=0, beim_halt=None):
        self.wurzeln = (wurzel,)
        self.root, self.ist, self.liste = root, installiert, list(dienste)
        self.halt_rot, self.einspiel_rc, self.beim_halt = set(halt_rot), einspiel_rc, beim_halt
        self.aufrufe = []

    def ist_root(self):
        return self.root

    def installiert(self):
        return self.ist

    def kleiner(self, a, b):
        return ziel.fassung_tupel(a) < ziel.fassung_tupel(b)

    def dienste(self):
        return list(self.liste)

    def halten(self, d):
        self.aufrufe.append(("halt", d))
        if self.beim_halt:
            self.beim_halt()
        return d not in self.halt_rot

    def starten(self, d):
        self.aufrufe.append(("start", d))
        return True

    def einspielen(self, paket):
        self.aufrufe.append(("einspielen", os.path.basename(paket)))
        return self.einspiel_rc


class Daten:
    """The data roots of a host: one lauf.json with zustand and einstellungen, the mark file and the settings copy."""

    def __init__(self, wurzel, lauf=1, marken=1, einstellungen=1):
        self.wurzel = os.path.join(wurzel, "daten")
        self.zustand = os.path.join(wurzel, "zustand")
        self.lauf = os.path.join(self.wurzel, "nutzer", "lauf.json")
        self.marken = os.path.join(self.zustand, "ordnermarken.json")
        self.einst = os.path.join(wurzel, "einst", "einstellungen.json")
        schreibe(self.lauf, json.dumps({"fassung": lauf, "zustand": self.zustand, "einstellungen": self.einst}))
        schreibe(self.marken, json.dumps({"fassung": marken, "marken": []}))
        schreibe(self.einst, json.dumps({"fassung": einstellungen, "routen": {}}))

    def summen(self):
        aus = {}
        for basis in (self.wurzel, self.zustand, os.path.dirname(self.einst)):
            for w, _, namen in os.walk(basis):
                for n in namen:
                    aus[os.path.join(w, n)] = sha(os.path.join(w, n))
        return aus


class Pruefprogramm(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.mkdtemp(prefix="wb-rueckweg-ziel-")
        self.b = os.path.join(self.tmp, "buendel")
        self.paket = buendel_bauen(self.b, "deb")

    def tearDown(self):
        shutil.rmtree(self.tmp)

    def lauf(self, u, nur=False):
        alt = sys.stderr
        import io
        sys.stderr = io.StringIO()
        try:
            rc = ziel.ausfuehren(self.b, nur, u)
            return rc, sys.stderr.getvalue()
        finally:
            sys.stderr = alt

    def test_rw_p1_gut(self):
        d = Daten(self.tmp)
        u = Stellvertreter(d.wurzel, dienste=[(None, "werkbank-vorgabe.socket"), ("anna", "werkbank-kern.service")])
        rc, err = self.lauf(u)
        self.assertEqual(rc, 0, err)
        self.assertEqual(
            u.aufrufe,
            [("halt", (None, "werkbank-vorgabe.socket")), ("halt", ("anna", "werkbank-kern.service")),
             ("einspielen", self.paket),
             ("start", ("anna", "werkbank-kern.service")), ("start", (None, "werkbank-vorgabe.socket"))])
        self.assertIn("rueckweg: ok 0.1.6", err)

    def test_rw_p2_gegenprobe_neuer(self):
        d = Daten(self.tmp, lauf=2)
        vorher = d.summen()
        u = Stellvertreter(d.wurzel, dienste=[(None, "werkbank-vorgabe.service")])
        rc, err = self.lauf(u)
        self.assertEqual(rc, 10, err)
        self.assertIn("rueckweg.form_neuer lauf %s fassung=2 alt_liest=1" % d.lauf, err)
        self.assertIn("rueckweg: abgesagt, nichts geaendert", err)
        self.assertEqual(u.aufrufe, [])
        self.assertEqual(d.summen(), vorher)

    def test_rw_p3_zwei_neuer(self):
        d = Daten(self.tmp, marken=2, einstellungen=4)
        u = Stellvertreter(d.wurzel)
        rc, err = self.lauf(u)
        self.assertEqual(rc, 10, err)
        self.assertIn("rueckweg.form_neuer marken %s fassung=2 alt_liest=1" % d.marken, err)
        self.assertIn("rueckweg.form_neuer einstellungen %s fassung=4 alt_liest=1,2,3" % d.einst, err)
        self.assertEqual(err.count("form_neuer marken"), 1, "a path found twice is checked once")
        self.assertEqual(u.aufrufe, [])

    def test_rw_p4_kein_json(self):
        d = Daten(self.tmp)
        schreibe(d.marken, "{kaputt")
        rc, err = self.lauf(Stellvertreter(d.wurzel))
        self.assertEqual(rc, 11)
        self.assertIn("rueckweg.form_unlesbar marken %s" % d.marken, err)

    def test_rw_p5_fassung_kein_zahlwert(self):
        for wert in ('"1"', "true", "1.0", "null"):
            with self.subTest(wert=wert):
                d = Daten(tempfile.mkdtemp(dir=self.tmp))
                schreibe(d.marken, '{"fassung": %s}' % wert)
                rc, err = self.lauf(Stellvertreter(d.wurzel))
                self.assertEqual(rc, 11, err)
        d = Daten(tempfile.mkdtemp(dir=self.tmp))
        schreibe(d.marken, "[1]")
        self.assertEqual(self.lauf(Stellvertreter(d.wurzel))[0], 11)

    def test_rw_p5_verweis(self):
        d = Daten(self.tmp)
        os.remove(d.marken)
        os.symlink(d.einst, d.marken)
        rc, err = self.lauf(Stellvertreter(d.wurzel))
        self.assertEqual(rc, 11)
        self.assertIn("rueckweg.datei_gesperrt marken %s" % d.marken, err)

    def test_rw_p15_ordner_entwurf(self):
        d = Daten(self.tmp)
        tief = os.path.join(d.wurzel, "nutzer", "entwurf")
        schreibe(os.path.join(tief, "s-3.json"), json.dumps({"fassung": 2, "sitzung": "s-3", "zustand": "offen", "gruende": []}))
        schreibe(os.path.join(tief, "s-4.json"), json.dumps({"fassung": 1, "sitzung": "s-4", "zustand": "offen", "gruende": []}))
        schreibe(os.path.join(tief, "anders.json"), '{"fassung": 9}')
        schreibe(os.path.join(d.wurzel, "sonst", "s-5.json"), '{"fassung": 9}')
        u = Stellvertreter(d.wurzel)
        rc, err = self.lauf(u)
        self.assertEqual(rc, 10, err)
        self.assertIn("rueckweg.form_neuer entwurf %s fassung=2 alt_liest=1" % os.path.join(tief, "s-3.json"), err)
        self.assertEqual(err.count("rueckweg.form_"), 1, err)
        self.assertEqual(u.aufrufe, [])

    def test_rw_p16_form_bei_alt_unbekannt(self):
        self.paket = buendel_bauen(self.b, "deb", unbekannt=["neu"])
        d = Daten(self.tmp)
        schreibe(os.path.join(d.wurzel, "neu.json"), '{"fassung": 9}')
        for nur in (True, False):
            with self.subTest(nur=nur):
                u = Stellvertreter(d.wurzel)
                rc, err = self.lauf(u, nur=nur)
                self.assertEqual(rc, 0, err)
                self.assertEqual(err.count("rueckweg.form_bei_alt_unbekannt neu\n"), 1, err)

    def test_rw_p6_fehlt(self):
        d = Daten(self.tmp)
        os.remove(d.marken)
        os.remove(d.einst)
        u = Stellvertreter(d.wurzel)
        self.assertEqual(self.lauf(u)[0], 0)
        self.assertEqual(u.aufrufe, [("einspielen", self.paket)])

    def test_rw_p7_nur_pruefen(self):
        d = Daten(self.tmp)
        u = Stellvertreter(d.wurzel, dienste=[(None, "werkbank-vorgabe.service")])
        rc, err = self.lauf(u, nur=True)
        self.assertEqual(rc, 0)
        self.assertIn("geprueft", err)
        self.assertEqual(u.aufrufe, [])

    def test_rw_p8_buendel(self):
        d = Daten(self.tmp)
        for name in (self.paket, "rueckweg.json", "werkbank-rueckweg.py"):
            with self.subTest(name=name):
                b = os.path.join(self.tmp, "b-" + name)
                buendel_bauen(b, "deb")
                with open(os.path.join(b, name), "a", encoding="utf-8") as f:
                    f.write(" ")
                u = Stellvertreter(d.wurzel)
                alt, self.b = self.b, b
                try:
                    rc, err = self.lauf(u)
                finally:
                    self.b = alt
                self.assertEqual(rc, 13, err)
                self.assertEqual(u.aufrufe, [])
        os.remove(os.path.join(self.b, "SHA256SUMS"))
        rc, err = self.lauf(Stellvertreter(d.wurzel))
        self.assertEqual(rc, 13)
        self.assertIn("rueckweg.buendel SHA256SUMS", err)

    def test_rw_p9_installiert(self):
        d = Daten(self.tmp)
        for ist in ("0.1.6", "0.2.0", None):
            with self.subTest(ist=ist):
                u = Stellvertreter(d.wurzel, installiert=ist)
                rc, err = self.lauf(u)
                self.assertEqual(rc, 14)
                self.assertIn("rueckweg.fassung_installiert %s" % (ist or "keine"), err)
                self.assertEqual(u.aufrufe, [])

    def test_rw_p10_einspielen_rot(self):
        d = Daten(self.tmp)
        u = Stellvertreter(d.wurzel, dienste=[(None, "werkbank-vorgabe.service")], einspiel_rc=100)
        rc, err = self.lauf(u)
        self.assertEqual(rc, 20)
        self.assertIn("rueckweg.einspielen rc=100", err)
        self.assertEqual(u.aufrufe[-1], ("start", (None, "werkbank-vorgabe.service")))

    def test_rw_p11_ohne_rechte(self):
        self.b = os.path.join(self.tmp, "gibt-es-nicht")
        u = Stellvertreter(os.path.join(self.tmp, "gibt-es-auch-nicht"), root=False)
        rc, err = self.lauf(u)
        self.assertEqual(rc, 12)
        self.assertEqual(err.strip(), "rueckweg.rechte")
        self.assertEqual(u.aufrufe, [])

    def test_rw_p12_kein_inhalt(self):
        d = Daten(self.tmp)
        schreibe(d.lauf, json.dumps({"fassung": 2, "schluessel": "GEHEIM-7f3a"}))
        schreibe(d.marken, '{"fassung": "GEHEIM-7f3a"}')
        rc, err = self.lauf(Stellvertreter(d.wurzel))
        self.assertEqual(rc, 10)
        self.assertNotIn("GEHEIM", err)

    def test_rw_p13_zweite_pruefung_rot(self):
        d = Daten(self.tmp)

        def b_schreibt():
            schreibe(d.marken, json.dumps({"fassung": 2, "marken": []}))

        dienste = [(None, "werkbank-vorgabe.socket"), ("anna", "werkbank-kern.service")]
        u = Stellvertreter(d.wurzel, dienste=dienste, beim_halt=b_schreibt)
        rc, err = self.lauf(u)
        self.assertEqual(rc, 15, err)
        self.assertIn("rueckweg.form_neuer_nach_halt marken %s fassung=2 alt_liest=1" % d.marken, err)
        self.assertIn("rueckweg: abgesagt, Dienste wieder gestartet", err)
        self.assertNotIn(("einspielen", self.paket), u.aufrufe)
        self.assertEqual([a for a in u.aufrufe if a[0] == "start"],
                         [("start", dienste[1]), ("start", dienste[0])])

    def test_rw_p14_anhalten_rot(self):
        d = Daten(self.tmp)
        dienste = [(None, "werkbank-vorgabe.socket"), ("anna", "werkbank-kern.service"), (None, "wb-halter.service")]
        u = Stellvertreter(d.wurzel, dienste=dienste, halt_rot=[dienste[1]])
        rc, err = self.lauf(u)
        self.assertEqual(rc, 16, err)
        self.assertIn("rueckweg.dienst_halt werkbank-kern.service@anna", err)
        self.assertIn("rueckweg: abgesagt, Dienste wieder gestartet", err)
        self.assertEqual(u.aufrufe, [("halt", dienste[0]), ("halt", dienste[1]), ("start", dienste[0])])

    def test_codes_eindeutig(self):
        codes = [ziel.FORM_NEUER, ziel.FORM_UNLESBAR, ziel.RECHTE, ziel.BUENDEL, ziel.FASSUNG_INSTALLIERT,
                 ziel.FORM_NEUER_NACH_HALT, ziel.DIENST_HALT, ziel.EINSPIELEN]
        self.assertEqual(codes, [10, 11, 12, 13, 14, 15, 16, 20])
        self.assertFalse({0, 2, 3, 5} & set(codes))


def pwsh():
    p = os.environ.get("WB_PWSH") or shutil.which("pwsh")
    return p if p and os.path.isfile(p) else None


PS_HUELLE = r"""
$ErrorActionPreference = 'Stop'
. $env:RW_PS1
$script:Protokoll = $env:RW_PROTOKOLL
function Write-RwAufruf([string]$t) { Add-Content -LiteralPath $script:Protokoll -Value $t }
function Test-WbAdmin { return ($env:RW_ADMIN -eq '1') }
function Get-WbWurzeln { return @($env:RW_WURZEL) }
function Get-WbInstalliert { if ($env:RW_IST -eq '') { return $null }; return $env:RW_IST }
function Get-WbDienste { if ($env:RW_DIENSTE -eq '') { return @() }; return @($env:RW_DIENSTE.Split(',')) }
function Stop-WbDienst([string]$Name) {
    Write-RwAufruf ('halt ' + $Name)
    if ($env:RW_BEIM_HALT -ne '') { Set-Content -LiteralPath $env:RW_BEIM_HALT -Value '{"fassung": 2, "marken": []}' }
    return ($Name -ne $env:RW_HALT_ROT)
}
function Start-WbDienst([string]$Name) { Write-RwAufruf ('start ' + $Name); return $true }
function Invoke-WbEinspielen([string]$Msi, [string]$Log) { Write-RwAufruf ('einspielen ' + (Split-Path -Leaf $Msi)); return [int]$env:RW_RC }
$nur = ($env:RW_NUR -eq '1')
exit (Invoke-WbRueckweg -Buendel $env:RW_BUENDEL -NurPruefen:$nur)
"""


class PowerShell(unittest.TestCase):
    def setUp(self):
        self.pwsh = pwsh()
        if not self.pwsh:
            self.fail("PowerShell fehlt: WB_PWSH setzen oder pwsh in PATH (RW-W* wird nie uebersprungen)")
        self.tmp = tempfile.mkdtemp(prefix="wb-rueckweg-ps-")
        self.b = os.path.join(self.tmp, "buendel")
        self.paket = buendel_bauen(self.b, "windows")
        self.huelle = os.path.join(self.tmp, "huelle.ps1")
        schreibe(self.huelle, PS_HUELLE)
        self.protokoll = os.path.join(self.tmp, "protokoll.txt")
        schreibe(self.protokoll, "")

    def tearDown(self):
        shutil.rmtree(self.tmp)

    def lauf(self, wurzel, admin=True, ist="0.1.5", dienste="", halt_rot="", rc=0, nur=False, beim_halt=""):
        heim = os.path.join(self.tmp, "heim")
        os.makedirs(heim, exist_ok=True)
        umg = {
            "PATH": os.environ.get("PATH", "/usr/bin:/bin"), "HOME": heim, "TMPDIR": heim,
            "POWERSHELL_TELEMETRY_OPTOUT": "1", "DOTNET_CLI_TELEMETRY_OPTOUT": "1", "POWERSHELL_UPDATECHECK": "Off",
            "RW_PS1": PS1, "RW_PROTOKOLL": self.protokoll, "RW_ADMIN": "1" if admin else "0", "RW_WURZEL": wurzel,
            "RW_IST": ist or "", "RW_DIENSTE": dienste, "RW_HALT_ROT": halt_rot, "RW_RC": str(rc),
            "RW_NUR": "1" if nur else "0", "RW_BUENDEL": self.b, "RW_BEIM_HALT": beim_halt,
        }
        p = subprocess.run([self.pwsh, "-NoProfile", "-NonInteractive", "-File", self.huelle], env=umg,
                           stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=120, check=False)
        with open(self.protokoll, encoding="utf-8") as f:
            aufrufe = f.read().split()
        schreibe(self.protokoll, "")
        return p.returncode, p.stderr.decode("utf-8", "replace"), " ".join(aufrufe)

    def test_rw_w1_gut(self):
        d = Daten(self.tmp)
        rc, err, auf = self.lauf(d.wurzel, dienste="wb-dienst,wb-halter")
        self.assertEqual(rc, 0, err)
        self.assertEqual(auf, "halt wb-dienst halt wb-halter einspielen %s start wb-halter start wb-dienst" % self.paket)

    def test_rw_w2_gegenprobe_neuer(self):
        d = Daten(self.tmp, lauf=2)
        vorher = d.summen()
        rc, err, auf = self.lauf(d.wurzel, dienste="wb-dienst")
        self.assertEqual(rc, 10, err)
        self.assertIn("rueckweg.form_neuer lauf %s fassung=2 alt_liest=1" % d.lauf, err)
        self.assertIn("rueckweg: abgesagt, nichts geaendert", err)
        self.assertEqual(auf, "")
        self.assertEqual(d.summen(), vorher)

    def test_rw_w3_unlesbar_und_menge(self):
        d = Daten(self.tmp, einstellungen=3)
        schreibe(d.marken, '{"fassung": "1"}')
        rc, err, auf = self.lauf(d.wurzel)
        self.assertEqual(rc, 11, err)
        self.assertIn("rueckweg.form_unlesbar marken %s" % d.marken, err)
        self.assertNotIn("einstellungen", err)
        self.assertEqual(auf, "")

    def test_rw_w15_ordner_entwurf(self):
        d = Daten(self.tmp)
        tief = os.path.join(d.wurzel, "nutzer", "entwurf")
        schreibe(os.path.join(tief, "s-3.json"), '{"fassung": 2, "sitzung": "s-3", "zustand": "offen", "gruende": []}')
        schreibe(os.path.join(tief, "s-4.json"), '{"fassung": 1, "sitzung": "s-4", "zustand": "offen", "gruende": []}')
        schreibe(os.path.join(d.wurzel, "sonst", "s-5.json"), '{"fassung": 9}')
        rc, err, auf = self.lauf(d.wurzel, dienste="wb-dienst")
        self.assertEqual((rc, auf), (10, ""), err)
        self.assertIn("rueckweg.form_neuer entwurf %s fassung=2 alt_liest=1" % os.path.join(tief, "s-3.json"), err)
        self.assertEqual(err.count("rueckweg.form_"), 1, err)

    def test_rw_w16_form_bei_alt_unbekannt(self):
        shutil.rmtree(self.b)
        self.paket = buendel_bauen(self.b, "windows", unbekannt=["neu"])
        d = Daten(self.tmp)
        rc, err, auf = self.lauf(d.wurzel, dienste="wb-dienst")
        self.assertEqual(rc, 0, err)
        self.assertEqual(err.count("rueckweg.form_bei_alt_unbekannt neu"), 1, err)
        self.assertIn("einspielen", auf)

    def test_rw_w7_nur_pruefen(self):
        d = Daten(self.tmp)
        rc, err, auf = self.lauf(d.wurzel, dienste="wb-dienst", nur=True)
        self.assertEqual((rc, auf), (0, ""), err)

    def test_rw_w8_buendel(self):
        d = Daten(self.tmp)
        with open(os.path.join(self.b, self.paket), "a", encoding="utf-8") as f:
            f.write(" ")
        rc, err, auf = self.lauf(d.wurzel)
        self.assertEqual((rc, auf), (13, ""), err)
        self.assertIn("rueckweg.buendel %s" % self.paket, err)

    def test_rw_w9_installiert(self):
        d = Daten(self.tmp)
        for ist in ("0.1.6", "1.0.0", ""):
            with self.subTest(ist=ist):
                rc, err, auf = self.lauf(d.wurzel, ist=ist)
                self.assertEqual((rc, auf), (14, ""), err)

    def test_rw_w10_einspielen_rot(self):
        d = Daten(self.tmp)
        rc, err, auf = self.lauf(d.wurzel, dienste="wb-dienst", rc=1603)
        self.assertEqual(rc, 20, err)
        self.assertIn("rueckweg.einspielen rc=1603", err)
        self.assertTrue(auf.endswith("start wb-dienst"), auf)

    def test_rw_w11_ohne_rechte(self):
        rc, err, auf = self.lauf(os.path.join(self.tmp, "nichts"), admin=False)
        self.assertEqual((rc, auf), (12, ""), err)

    def test_rw_w13_zweite_pruefung_rot(self):
        d = Daten(self.tmp)
        rc, err, auf = self.lauf(d.wurzel, dienste="wb-dienst,wb-halter", beim_halt=d.marken)
        self.assertEqual(rc, 15, err)
        self.assertIn("rueckweg.form_neuer_nach_halt marken %s fassung=2 alt_liest=1" % d.marken, err)
        self.assertIn("rueckweg: abgesagt, Dienste wieder gestartet", err)
        self.assertEqual(auf, "halt wb-dienst halt wb-halter start wb-halter start wb-dienst")

    def test_rw_w14_anhalten_rot(self):
        d = Daten(self.tmp)
        rc, err, auf = self.lauf(d.wurzel, dienste="wb-dienst,wb-halter,wb-modellweg", halt_rot="wb-halter")
        self.assertEqual(rc, 16, err)
        self.assertIn("rueckweg.dienst_halt wb-halter", err)
        self.assertEqual(auf, "halt wb-dienst halt wb-halter start wb-dienst")


class Kontoform(unittest.TestCase):
    """The names of `loginctl list-users` have the form of the account names of the package (also names of a directory service)."""

    def test_names_of_a_directory_service_are_listed_and_other_forms_are_not(self):
        zeilen = "\n".join(
            "%d %s" % (1000 + i, n)
            for i, n in enumerate(
                ("anna", "max.muster", "max.muster@firma.example", "a..b", "Max.Muster", ".max", "max/x", "a@b@c", "a@b_c", "a" * 65)
            )
        )

        class Eng(ziel.Umgebung):
            def __init__(self):
                self.wurzeln = ()

            def _lauf(self, kommando):
                if kommando[:2] == ["loginctl", "list-users"]:
                    return 0, zeilen
                return 0, "active"

        self.assertEqual(Eng().nutzer(), ["anna", "max.muster", "max.muster@firma.example", "a..b"])


class Form(unittest.TestCase):
    def test_ps1_ascii(self):
        with open(PS1, "rb") as f:
            roh = f.read()
        self.assertTrue(all(b < 128 for b in roh))
        text = roh.decode("ascii")
        for verboten in ("??", "?.", " ? ", "-AsHashtable", "&&", "||"):
            self.assertNotIn(verboten, text, verboten)

    def test_rw_l_leser_dieses_baums(self):
        # The patterns of formen.txt against the readers in this tree, through a scratch repository with exactly these files.
        rueckweg = lade_werkzeug()
        orte, leser = rueckweg.formen_lesen(FORMEN)
        tmp = tempfile.mkdtemp(prefix="wb-rueckweg-leser-")
        try:
            repo = os.path.join(tmp, "repo")
            os.makedirs(repo)
            git(repo, "init", "-q")
            for form in leser:
                for datei, _ in leser[form]:
                    if datei == "-":
                        continue
                    quelle = os.path.join(os.path.dirname(RUST), datei)
                    self.assertTrue(os.path.isfile(quelle), "Leser fehlt im Baum: " + datei)
                    os.makedirs(os.path.dirname(os.path.join(repo, datei)), exist_ok=True)
                    shutil.copyfile(quelle, os.path.join(repo, datei))
            git(repo, "add", "-A")
            git(repo, "commit", "-q", "-m", "leser")
            m = rueckweg.mengen(repo, "HEAD", orte, leser)
            self.assertEqual({f: v["liest"] for f, v in m.items()}, {
                "bestand": [1], "einschluss": [1], "einstellungen": [1, 2, 3], "entwurf": [1], "halter": [1],
                "harness": [1], "lauf": [1], "marken": [1]})
            self.assertEqual(m["entwurf"]["leser"], ["rust/crates/dienst/src/dienst/entwurf/zustand.rs:56"])
        finally:
            shutil.rmtree(tmp)


if __name__ == "__main__":
    unittest.main(verbosity=1)
