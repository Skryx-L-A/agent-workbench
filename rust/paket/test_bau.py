#!/usr/bin/env python3
"""Tests of rust/paket/bau.py (stages 4 to 6 of the deb build) on a small synthetic tree. Standard library only.

Run: python3 -I rust/paket/test_bau.py
It needs no dpkg and no cargo: the synthetic tree holds no ELF file, so `dpkg-shlibdeps` is not called.
"""
import atexit
import hashlib
import json
import os
import re
import struct
import shlex
import shutil
import socket
import stat
import subprocess
import sys
import tempfile
import unittest

HIER = os.path.dirname(os.path.abspath(__file__))
RUST = os.path.dirname(HIER)
BAU = os.path.join(HIER, "bau.py")

# A163: `stufen`, `stufen-windows` and `msi` read the replacement table and the exclusion list of the machine and are red without them
# (bau.py, "No private defaults"). These tests run on synthetic trees, so the whole process gets one synthetic pair of files (patterns that
# occur in no staged file); test_vorgaben.py holds the cases of the check itself.
_VORGABEN_LAGE = tempfile.mkdtemp(prefix="wb-bau-vorgaben-lage-")
os.makedirs(os.path.join(_VORGABEN_LAGE, "agent-workbench"))
with open(os.path.join(_VORGABEN_LAGE, "agent-workbench", "depersonalize.rules"), "w", encoding="utf-8") as _f:
    _f.write("[rules]\nzqxtestname\tthe user\n")
with open(os.path.join(_VORGABEN_LAGE, "agent-workbench", "abgleich-sperrliste"), "w", encoding="utf-8") as _f:
    _f.write("zqxsperrwert\n")
os.environ["XDG_CONFIG_HOME"] = _VORGABEN_LAGE
os.environ.pop("WB_DEPERSONALIZE_RULES", None)
atexit.register(shutil.rmtree, _VORGABEN_LAGE, ignore_errors=True)
PLATTFORM = "ubuntu-26.04-x64"
PROFIL = os.path.join(HIER, PLATTFORM, "usr.lib.werkbank.werkbank-einschluss")

LISTE = """programm usr/bin/werkbank-pruefen bin:werkbank-pruefen:werkbank-pruefen
programm usr/lib/werkbank/werkbank-einschluss bin:einschluss:werkbank-einschluss
daten etc/apparmor.d/usr.lib.werkbank.werkbank-einschluss datei:paket/ubuntu-26.04-x64/usr.lib.werkbank.werkbank-einschluss
daten usr/share/werkbank/sbom.cdx.json erzeugt:sbom
"""
SBOM = {"components": [{"bom-ref": "registry+https://github.com/rust-lang/crates.io-index#serde@1.0.228", "name": "serde",
                        "version": "1.0.228", "licenses": [{"license": {"id": "MIT"}}]}]}


def elf(interp=False, needed=0):
    """A minimal ELF64 file: an optional PT_INTERP header and an optional dynamic section with `needed` DT_NEEDED entries."""
    koepfe = ([("interp", 3)] if interp else []) + ([("dyn", 2)] if needed else [])
    dyn = b"".join(struct.pack("<qQ", 1, 1) for _ in range(needed)) + struct.pack("<qQ", 0, 0)
    phoff = 64
    daten = phoff + 56 * len(koepfe)
    kopf = b"\x7fELF" + bytes([2, 1, 1, 0]) + bytes(8) + struct.pack("<HHIQQQIHHHHHH", 3, 62, 1, 0, phoff, 0, 0, 64, 56, len(koepfe), 64, 0, 0)
    tabelle = b"".join(struct.pack("<IIQQQQQQ", typ, 4, daten if name == "dyn" else 0, 0, 0, len(dyn) if name == "dyn" else 0, 0, 8)
                       for name, typ in koepfe)
    return kopf + tabelle + (dyn if needed else b"")


def lesen(pfad):
    with open(pfad, encoding="utf-8") as f:
        return f.read()


def ohne_eigene_ausnahmen(text):
    """An exclusion list without its file exceptions `!<path>` (the shells of pi and opencode, contract paket, "Quellenform eigen:"), for a
    synthetic positive list that does not ship the shells; the folder exceptions `!<folder>/` stay."""
    return "".join(z + "\n" for z in text.split("\n")[:-1] if not (z.startswith("!") and not z.split("  # ")[0].endswith("/")))


def eigene_zeilen(plattform):
    """The lines `eigen:` of the real positive list of a platform (the shells around wb-gate and the recall shells around such-mcp)."""
    return "".join(z + "\n" for z in lesen(os.path.join(HIER, plattform, "lieferumfang.txt")).split("\n")
                   if len(z.split()) == 3 and z.split()[2].startswith("eigen:"))


def huellen_kopieren(rust):
    """Copies the shells rust/huellen/ of the work tree into a synthetic tree, where the lines `eigen:` find them."""
    shutil.copytree(os.path.join(RUST, "huellen"), os.path.join(rust, "huellen"))


class Bau(unittest.TestCase):
    def setUp(self):
        self.wurzel = tempfile.mkdtemp(prefix="wb-bau-test-")
        self.rust = os.path.join(self.wurzel, "rust")
        ordner = os.path.join(self.rust, "paket", PLATTFORM)
        os.makedirs(ordner)
        os.makedirs(os.path.join(self.rust, "spec", "paket"))
        os.makedirs(os.path.join(self.rust, "sbom"))
        self.bindir = os.path.join(self.wurzel, "bin")
        os.makedirs(self.bindir)
        shutil.copy(os.path.join(RUST, "spec", "paket", "referenz.py"), os.path.join(self.rust, "spec", "paket"))
        for datei in ("ausschluss.txt", "preinst", "postinst", "prerm", "postrm", "config", "templates"):
            shutil.copy(os.path.join(HIER, PLATTFORM, datei), ordner)
        with open(os.path.join(ordner, "ausschluss.txt"), "w", encoding="utf-8") as f:
            f.write(ohne_eigene_ausnahmen(lesen(os.path.join(HIER, PLATTFORM, "ausschluss.txt"))))
        with open(os.path.join(ordner, "lieferumfang.txt"), "w", encoding="utf-8") as f:
            f.write(LISTE)
        shutil.copy(PROFIL, ordner)
        with open(os.path.join(self.bindir, "werkbank-pruefen"), "w", encoding="ascii") as f:
            f.write("#!/bin/sh\nexit 0\n")
        with open(os.path.join(self.bindir, "werkbank-einschluss"), "wb") as f:
            f.write(elf())
        for crate in ("werkbank-pruefen", "einschluss"):
            with open(os.path.join(self.rust, "sbom", crate + ".cdx.json"), "w", encoding="ascii") as f:
                json.dump(SBOM, f)
        self.stufe = os.path.join(self.wurzel, "stufe")
        self.ausgabe = os.path.join(self.wurzel, "ausgabe")

    def tearDown(self):
        shutil.rmtree(self.wurzel, ignore_errors=True)

    def stufen(self, *extra):
        return subprocess.run(
            [sys.executable, "-I", BAU, "stufen", "--rust", self.rust, "--bindir", self.bindir, "--stufe", self.stufe,
             "--ausgabe", self.ausgabe, "--version", "0.1.0", *extra], capture_output=True, text=True, check=False)

    def profil_ersetzen(self, text):
        with open(os.path.join(self.rust, "paket", PLATTFORM, os.path.basename(PROFIL)), "w", encoding="utf-8") as f:
            f.write(text)

    def test_version_ohne_und_mit_geruest(self):
        for argumente, erwartet in (([], "0.1.0"), (["--geruest"], "0.1.0~geruest")):
            r = subprocess.run([sys.executable, "-I", BAU, "version", "--version", "0.1.0", *argumente], capture_output=True, text=True, check=False)
            self.assertEqual((r.returncode, r.stdout.strip()), (0, erwartet))

    def test_the_deb_stages_the_shells_with_their_pinned_sha256(self):
        # contract paket, "Quellenform eigen:": the deb build checks the lines eigen: and the exceptions !<path> before it stages anything
        ordner = os.path.join(self.rust, "paket", PLATTFORM)
        huellen_kopieren(self.rust)
        with open(os.path.join(ordner, "ausschluss.txt"), "w", encoding="utf-8") as f:
            f.write(lesen(os.path.join(HIER, PLATTFORM, "ausschluss.txt")))
        with open(os.path.join(ordner, "lieferumfang.txt"), "w", encoding="utf-8") as f:
            f.write(LISTE + eigene_zeilen(PLATTFORM))
        r = self.stufen("--geruest")
        self.assertEqual(r.returncode, 0, r.stderr)
        manifest = json.loads(lesen(os.path.join(self.stufe, "usr", "share", "werkbank", "manifest.json")))
        eigene = {z.split()[1]: z.rsplit(":", 1)[1] for z in eigene_zeilen(PLATTFORM).splitlines()}
        self.assertEqual({d["pfad"]: (d["sha256"], d["art"]) for d in manifest["dateien"] if d["pfad"] in eigene},
                         {z: (s, "daten") for z, s in eigene.items()})
        # red: a changed shell (sha256), and an exception without its line
        with open(os.path.join(self.rust, "huellen", "pi", "wb-gate.js"), "a", encoding="utf-8") as f:
            f.write("// changed\n")
        r = self.stufen("--geruest")
        self.assertEqual((r.returncode, r.stderr.split(":")[0]), (65, "paket.eigen_sha"), r.stderr)
        huellen = os.path.join(self.rust, "huellen")
        shutil.rmtree(huellen)
        huellen_kopieren(self.rust)
        with open(os.path.join(ordner, "lieferumfang.txt"), "w", encoding="utf-8") as f:
            f.write(LISTE)
        r = self.stufen("--geruest")
        self.assertEqual((r.returncode, r.stderr.split(":")[0]), (65, "paket.ausnahme_ohne_eigen"), r.stderr)

    def test_geruest_traegt_die_version_in_steuerdatei_und_dateinamen(self):
        r = self.stufen("--geruest")
        self.assertEqual(r.returncode, 0, r.stderr)
        control = lesen(os.path.join(self.stufe, "DEBIAN", "control"))
        self.assertIn("Version: 0.1.0~geruest\n", control)
        self.assertEqual(sorted(n for n in os.listdir(self.ausgabe)),
                         ["werkbank_0.1.0~geruest_amd64.bericht.json", "werkbank_0.1.0~geruest_amd64.manifest.json",
                          "werkbank_0.1.0~geruest_amd64.stueckliste.tsv"])
        manifest = json.loads(lesen(os.path.join(self.stufe, "usr", "share", "werkbank", "manifest.json")))
        self.assertEqual((manifest["version"], manifest["bau"], manifest["merkmale"]), ("0.1.0", "test", ["geruest"]))

    def test_the_question_of_the_package_is_in_the_control_folder_and_debconf_is_a_dependency(self):
        r = self.stufen("--geruest")
        self.assertEqual(r.returncode, 0, r.stderr)
        debian = os.path.join(self.stufe, "DEBIAN")
        for name in ("config", "templates", "preinst", "postinst", "prerm", "postrm", "control"):
            self.assertTrue(os.path.isfile(os.path.join(debian, name)), name)
        depends = [z for z in lesen(os.path.join(debian, "control")).split("\n") if z.startswith("Depends:")][0]
        self.assertEqual(depends.count("debconf"), 1)
        for fest in ("python3", "bubblewrap", "apparmor", "ca-certificates", "systemd", "libssl3t64"):
            self.assertIn(fest, depends)
        for name in ("config", "templates"):
            self.assertEqual(lesen(os.path.join(debian, name)), lesen(os.path.join(HIER, PLATTFORM, name)))

    def test_adduser_is_a_pre_dependency(self):
        r = self.stufen("--geruest")
        self.assertEqual(r.returncode, 0, r.stderr)
        zeilen = lesen(os.path.join(self.stufe, "DEBIAN", "control")).split("\n")
        self.assertEqual([z for z in zeilen if z.startswith("Pre-Depends:")], ["Pre-Depends: adduser"])
        self.assertLess(zeilen.index("Pre-Depends: adduser"), [i for i, z in enumerate(zeilen) if z.startswith("Depends:")][0])

    def test_step_two_writes_schritt_2_into_preinst_and_postinst_only(self):
        for extra, wert in (((), "1"), (("--schritt", "2"), "2")):
            with self.subTest(wert):
                shutil.rmtree(self.stufe, ignore_errors=True)
                shutil.rmtree(self.ausgabe, ignore_errors=True)
                r = self.stufen("--geruest", *extra)
                self.assertEqual(r.returncode, 0, r.stderr)
                for skript in ("preinst", "postinst"):
                    quelle = lesen(os.path.join(HIER, PLATTFORM, skript))
                    gestuft = lesen(os.path.join(self.stufe, "DEBIAN", skript))
                    self.assertEqual(gestuft, quelle.replace("\nSCHRITT=1\n", f"\nSCHRITT={wert}\n"))
                    self.assertEqual(os.stat(os.path.join(self.stufe, "DEBIAN", skript)).st_mode & 0o7777, 0o755)
                for skript in ("prerm", "postrm", "config"):
                    self.assertEqual(lesen(os.path.join(self.stufe, "DEBIAN", skript)), lesen(os.path.join(HIER, PLATTFORM, skript)))

    def test_a_script_without_one_line_schritt_stops_the_build(self):
        pfad = os.path.join(self.rust, "paket", PLATTFORM, "postinst")
        quelle = lesen(pfad)
        for text in (quelle.replace("\nSCHRITT=1\n", "\n"), quelle + "SCHRITT=1\n"):
            with self.subTest(len(text)):
                with open(pfad, "w", encoding="utf-8") as f:
                    f.write(text)
                shutil.rmtree(self.stufe, ignore_errors=True)
                shutil.rmtree(self.ausgabe, ignore_errors=True)
                r = self.stufen("--geruest", "--schritt", "2")
                self.assertEqual((r.returncode, r.stderr.split(":")[0]), (70, "bau"), r.stderr)

    def test_feste_abhaengigkeit_libssl_steht_einmal(self):
        r = self.stufen("--geruest")
        self.assertEqual(r.returncode, 0, r.stderr)
        depends = [z for z in lesen(os.path.join(self.stufe, "DEBIAN", "control")).split("\n") if z.startswith("Depends:")][0]
        self.assertEqual(depends.count("libssl3t64"), 1)

    def test_the_control_file_names_git(self):
        # contract paket, "Steuerdatei", addendum 16.12.2026: git (>= 1:2.45) exactly once
        r = self.stufen("--geruest")
        self.assertEqual(r.returncode, 0, r.stderr)
        depends = [z for z in lesen(os.path.join(self.stufe, "DEBIAN", "control")).split("\n") if z.startswith("Depends:")][0]
        eintraege = [d.strip() for d in depends[len("Depends:"):].split(",")]
        self.assertEqual([d for d in eintraege if d.split(" ")[0] == "git"], ["git (>= 1:2.45)"])
        # counter-check: the check of the build is red for every other form
        bau = bau_modul()
        self.assertTrue(bau.git_abhaengigkeit_da("python3, git (>= 1:2.45), debconf"))
        for falsch in ("python3, debconf", "python3, git", "git (>= 1:2.44)", "git (>= 1:2.45) | git-neu", "git (>= 1:2.45), git",
                       "gitk (>= 1:2.45)", "git (>= 2.45)", ""):
            self.assertFalse(bau.git_abhaengigkeit_da(falsch), falsch)
        self.assertTrue(bau.git_abhaengigkeit_da("gitk, git (>= 1:2.45)"), "another package whose name starts with git is not git")

    def link_baum(self, extra=""):
        """The synthetic list with the line of wb-export-tor (and `extra`), the program as a small script and its bill of materials."""
        with open(os.path.join(self.rust, "paket", PLATTFORM, "lieferumfang.txt"), "w", encoding="utf-8") as f:
            f.write(LISTE + "programm usr/lib/werkbank/wb-export-tor bin:exporttor:wb-export-tor\n" + extra)
        with open(os.path.join(self.bindir, "wb-export-tor"), "w", encoding="ascii") as f:
            f.write("#!/bin/sh\nexit 0\n")
        with open(os.path.join(self.rust, "sbom", "exporttor.cdx.json"), "w", encoding="ascii") as f:
            json.dump(SBOM, f)

    def test_the_link_of_wb_export_tor(self):
        # contract paket, "Hookordner des Ausfuhrtors", "Programm im PATH": usr/bin/wb-export-tor -> /usr/lib/werkbank/wb-export-tor
        self.link_baum()
        r = self.stufen("--geruest")
        self.assertEqual(r.returncode, 0, r.stderr)
        link = os.path.join(self.stufe, "usr", "bin", "wb-export-tor")
        self.assertTrue(os.path.islink(link))
        self.assertEqual(os.readlink(link), "/usr/lib/werkbank/wb-export-tor")
        self.assertTrue(os.path.isfile(os.path.join(self.stufe, "usr", "lib", "werkbank", "wb-export-tor")))
        manifest = json.loads(lesen(os.path.join(self.stufe, "usr", "share", "werkbank", "manifest.json")))
        pfade = [d["pfad"] for d in manifest["dateien"]]
        self.assertIn("usr/lib/werkbank/wb-export-tor", pfade)
        self.assertNotIn("usr/bin/wb-export-tor", pfade, "a link is no file of the manifest")
        bericht = json.loads(lesen(os.path.join(self.ausgabe, "werkbank_0.1.0~geruest_amd64.bericht.json")))
        self.assertEqual(bericht["verweise"], ["usr/bin/wb-export-tor -> /usr/lib/werkbank/wb-export-tor"])
        # the deb as dpkg-deb --root-owner-group writes it: the link is a symlink entry of root/root, and the gate after dpkg-deb is green
        deb = os.path.join(self.wurzel, "werkbank.deb")
        wie_dpkg_deb(self.stufe, deb)
        bau = bau_modul()
        with open(deb, "rb") as f:
            glied = bau.daten_glied(bau.ar_lesen(f.read()))
        koepfe = {p: m for p, m, _ in bau.tar_koepfe(bau.entpacken(glied[1], glied[2]))}
        m = koepfe["usr/bin/wb-export-tor"]
        self.assertEqual((m.issym(), m.linkname, m.uid, m.gid, m.uname, m.gname), (True, "/usr/lib/werkbank/wb-export-tor", 0, 0, "root", "root"))
        t = subprocess.run([sys.executable, "-I", BAU, "deb-tor", "--rust", RUST, "--deb", deb, "--schritt", "1"],
                           capture_output=True, text=True, check=False)
        self.assertEqual(t.returncode, 0, t.stderr)
        # counter-check: a link entry that does not belong to root is red at the gate
        wie_dpkg_deb(self.stufe, deb, koepfe={"usr/bin/wb-export-tor": {"uid": 1000, "uname": "n"}})
        t = subprocess.run([sys.executable, "-I", BAU, "deb-tor", "--rust", RUST, "--deb", deb, "--schritt", "1"],
                           capture_output=True, text=True, check=False)
        self.assertEqual((t.returncode, t.stderr.split(":")[0]), (65, "paket.deb_setgid"), t.stderr)

    def test_without_the_program_there_is_no_link(self):
        r = self.stufen("--geruest")
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertFalse(os.path.lexists(os.path.join(self.stufe, "usr", "bin", "wb-export-tor")))
        bericht = json.loads(lesen(os.path.join(self.ausgabe, "werkbank_0.1.0~geruest_amd64.bericht.json")))
        self.assertEqual(bericht["verweise"], [])

    def test_an_entry_at_the_place_of_the_link_stops_the_build(self):
        self.link_baum("programm usr/bin/wb-export-tor bin:werkbank-pruefen:werkbank-pruefen\n")
        r = self.stufen("--geruest")
        self.assertEqual((r.returncode, r.stderr.split(":")[0]), (65, "paket.verweis_belegt"), r.stderr)
        self.assertTrue(os.path.isfile(os.path.join(self.stufe, "usr", "bin", "wb-export-tor")))
        self.assertFalse(os.path.islink(os.path.join(self.stufe, "usr", "bin", "wb-export-tor")))

    def test_a_foreign_link_in_the_tree_stays_red_at_stage_9(self):
        # only the links of VERWEISE leave the check of the modes; the mode of any other link counts (Linux: 0777, red)
        bau = bau_modul()
        self.assertTrue(bau.verweis_erlaubt("usr/bin/wb-export-tor", "/usr/lib/werkbank/wb-export-tor"))
        self.assertFalse(bau.verweis_erlaubt("usr/bin/wb-export-tor", "/tmp/wb-export-tor"))
        self.assertFalse(bau.verweis_erlaubt("usr/bin/git", "/usr/lib/werkbank/wb-export-tor"))

    def test_a_foreign_line_without_a_passed_check_stops_the_build_before_anything_is_staged(self):
        liste = os.path.join(self.rust, "paket", PLATTFORM, "lieferumfang.txt")
        for zeile in (f"programm lib/x/x.exe fremd:x:1.0:{SHA_A}\n", f"daten lib/p/b fremd-ordner:pb:1.0:{SHA_A}\n", f"daten lib/p/b fremd-ordner:pb:1.0:{SHA_A[:-1]}\n"):
            with self.subTest(zeile=zeile):
                with open(liste, "w", encoding="utf-8") as f:
                    f.write(LISTE + zeile)
                r = self.stufen("--geruest")
                self.assertEqual(r.returncode, 65, r.stderr)
                self.assertTrue(r.stderr.startswith("paket.fremd_"), r.stderr)
                self.assertFalse(os.path.exists(self.stufe), "nothing is staged")
                self.assertFalse(os.path.exists(self.ausgabe), "nothing is written")
        with open(liste, "w", encoding="utf-8") as f:
            f.write(LISTE)
        r = self.stufen("--geruest")
        self.assertEqual(r.returncode, 0, "counter-case: the list without a foreign line is built as before: " + r.stderr)

    def test_the_build_names_the_first_finding_of_the_checker_as_its_code(self):
        liste = os.path.join(self.rust, "paket", PLATTFORM, "lieferumfang.txt")
        with open(liste, "w", encoding="utf-8") as f:
            f.write(LISTE + FremdLizenzen.LIEFERUMFANG.replace("windows-x64", PLATTFORM))
        shutil.copy(os.path.join(HIER, "fremd-lizenzen.txt"), os.path.join(self.rust, "paket", "fremd-lizenzen.txt"))
        ordner = os.path.join(self.rust, "paket", PLATTFORM)
        for name, text in (("fremd-verzeichnis.txt", FremdLizenzen.VERZEICHNIS.replace("| MIT |", "| GPL-3.0-only |")), ("fremd-quellen.txt", FremdLizenzen.QUELLEN)):
            with open(os.path.join(ordner, name), "w", encoding="utf-8") as f:
                f.write(text)
        r = self.stufen("--geruest")
        self.assertEqual(r.returncode, 65, r.stderr)
        self.assertTrue(r.stderr.startswith("paket.fremd_lizenz_verboten:"), r.stderr)
        self.assertIn("  lizenz_verboten: ", r.stderr)

    def test_a_foreign_line_that_passed_its_check_goes_on_to_the_reference(self):
        # the check is green here; the reference of the contract does not know the source `fremd:` yet (contract, OPEN 35 a), so the build
        # still stops, at the reference and with its own code, not with a code of the foreign check
        liste = os.path.join(self.rust, "paket", PLATTFORM, "lieferumfang.txt")
        with open(liste, "w", encoding="utf-8") as f:
            f.write(LISTE + FremdLizenzen.LIEFERUMFANG.replace("windows-x64", PLATTFORM))
        shutil.copy(os.path.join(HIER, "fremd-lizenzen.txt"), os.path.join(self.rust, "paket", "fremd-lizenzen.txt"))
        ordner = os.path.join(self.rust, "paket", PLATTFORM)
        for name, text in (("fremd-verzeichnis.txt", FremdLizenzen.VERZEICHNIS), ("fremd-quellen.txt", FremdLizenzen.QUELLEN)):
            with open(os.path.join(ordner, name), "w", encoding="utf-8") as f:
                f.write(text)
        r = self.stufen("--geruest")
        self.assertEqual(r.returncode, 65, r.stderr)
        self.assertTrue(r.stderr.startswith("paket.liste_form:"), r.stderr)

    def test_profil_mit_unconfined_stoppt_den_bau_mit_dem_code(self):
        text = lesen(PROFIL).replace("profile werkbank-einschluss /usr/lib/werkbank/werkbank-einschluss {",
                                     "profile werkbank-einschluss /usr/lib/werkbank/werkbank-einschluss flags=(unconfined) {")
        self.profil_ersetzen(text)
        r = self.stufen("--geruest")
        self.assertEqual(r.returncode, 65)
        self.assertTrue(r.stderr.startswith("paket.profil_unconfined:"), r.stderr)

    def test_profil_am_system_bwrap_stoppt_den_bau(self):
        text = lesen(PROFIL).replace("profile werkbank-einschluss /usr/lib/werkbank/werkbank-einschluss {",
                                     "profile werkbank-einschluss /usr/bin/bwrap {")
        self.profil_ersetzen(text)
        r = self.stufen("--geruest")
        self.assertEqual((r.returncode, r.stderr.split(":")[0]), (65, "paket.profil_system_bwrap"))

    def test_profil_am_pfad_des_laeufers_ist_ungelistet(self):
        ziel = os.path.join(self.rust, "paket", PLATTFORM, "usr.lib.werkbank.werkbank-lauf")
        shutil.copy(PROFIL, ziel)
        # A profile at the path of werkbank-lauf is not in the list, so the staged tree never holds it.
        r = self.stufen("--geruest")
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertFalse(os.path.exists(os.path.join(self.stufe, "etc", "apparmor.d", "usr.lib.werkbank.werkbank-lauf")))

    def starter_schreiben(self, inhalt):
        with open(os.path.join(self.bindir, "werkbank-einschluss"), "wb") as f:
            f.write(inhalt)

    def test_statischer_starter_besteht(self):
        self.assertEqual(self.stufen("--geruest").returncode, 0)

    def test_starter_mit_interpreter_stoppt_den_bau(self):
        self.starter_schreiben(elf(interp=True))
        r = self.stufen("--geruest")
        self.assertEqual((r.returncode, r.stderr.split(":")[0]), (65, "paket.programm_nicht_statisch"))
        self.assertIn("usr/lib/werkbank/werkbank-einschluss", r.stderr)

    def test_starter_mit_bibliotheksliste_stoppt_den_bau(self):
        self.starter_schreiben(elf(needed=2))
        r = self.stufen("--geruest")
        self.assertEqual((r.returncode, r.stderr.split(":")[0]), (65, "paket.programm_nicht_statisch"))

    def test_starter_als_skript_ist_nicht_statisch(self):
        self.starter_schreiben(b"#!/bin/sh\nexit 0\n")
        r = self.stufen("--geruest")
        self.assertEqual((r.returncode, r.stderr.split(":")[0]), (65, "paket.programm_nicht_statisch"))

    def test_such_mcp_dynamisch_stoppt_den_bau_statisch_aus_dem_statischen_ordner_besteht(self):
        # contract paket, "Statischer Bau" (decision of the orchestrator, 10.12.2026, R1 (a)): such-mcp runs in the enclosure with the
        # environment of the agent; a dynamic build would read LD_PRELOAD there, so step 4 refuses it
        with open(os.path.join(self.rust, "paket", PLATTFORM, "lieferumfang.txt"), "a", encoding="utf-8") as f:
            f.write("programm usr/lib/werkbank/such-mcp bin:such-mcp:such-mcp\n")
        with open(os.path.join(self.rust, "sbom", "such-mcp.cdx.json"), "w", encoding="ascii") as f:
            json.dump(SBOM, f)
        with open(os.path.join(self.bindir, "such-mcp"), "wb") as f:
            f.write(elf(interp=True, needed=1))
        r = self.stufen("--geruest")
        self.assertEqual((r.returncode, r.stderr.split(":")[0]), (65, "paket.programm_nicht_statisch"), r.stderr)
        self.assertIn("usr/lib/werkbank/such-mcp", r.stderr)
        statisch = os.path.join(self.wurzel, "statisch")
        os.makedirs(statisch)
        for name in ("werkbank-einschluss", "such-mcp"):
            with open(os.path.join(statisch, name), "wb") as f:
                f.write(elf())
        shutil.rmtree(self.stufe, ignore_errors=True)
        r = self.stufen("--geruest", "--bindir-statisch", statisch)
        self.assertEqual(r.returncode, 0, r.stderr)

    def test_mcp_shim_dynamisch_stoppt_den_bau_statisch_aus_dem_statischen_ordner_besteht(self):
        # decision of the orchestrator, 18.12.2026: werkbank-mcp-shim runs in the enclosure like such-mcp; a dynamic build is refused in step 4
        with open(os.path.join(self.rust, "paket", PLATTFORM, "lieferumfang.txt"), "a", encoding="utf-8") as f:
            f.write("programm usr/lib/werkbank/werkbank-mcp-shim bin:mcp-hub:werkbank-mcp-shim\n")
        with open(os.path.join(self.rust, "sbom", "mcp-hub.cdx.json"), "w", encoding="ascii") as f:
            json.dump(SBOM, f)
        with open(os.path.join(self.bindir, "werkbank-mcp-shim"), "wb") as f:
            f.write(elf(interp=True, needed=1))
        r = self.stufen("--geruest")
        self.assertEqual((r.returncode, r.stderr.split(":")[0]), (65, "paket.programm_nicht_statisch"), r.stderr)
        self.assertIn("usr/lib/werkbank/werkbank-mcp-shim", r.stderr)
        statisch = os.path.join(self.wurzel, "statisch")
        os.makedirs(statisch)
        for name in ("werkbank-einschluss", "werkbank-mcp-shim"):
            with open(os.path.join(statisch, name), "wb") as f:
                f.write(elf())
        shutil.rmtree(self.stufe, ignore_errors=True)
        r = self.stufen("--geruest", "--bindir-statisch", statisch)
        self.assertEqual(r.returncode, 0, r.stderr)

    def test_gate_dynamisch_stoppt_den_bau_statisch_aus_dem_statischen_ordner_besteht(self):
        # contract paket, "Statischer Bau" (decision of the orchestrator, 10.12.2026): werkbank-gate runs as a hook of the agent; a dynamic
        # build would read LD_PRELOAD from the environment of the agent, so step 4 refuses it
        # wb-gate needs its policy template in the same list (contract gate, section 10; bau.py policy_vorlage_pruefen)
        with open(os.path.join(self.rust, "paket", PLATTFORM, "lieferumfang.txt"), "a", encoding="utf-8") as f:
            f.write("programm usr/lib/werkbank/werkbank-gate bin:gate:wb-gate\n"
                    f"daten usr/share/werkbank/vorlage/copilot-policy-wb-gate.json datei:paket/{PLATTFORM}/copilot-policy-wb-gate.json\n")
        shutil.copy(os.path.join(HIER, PLATTFORM, "copilot-policy-wb-gate.json"), os.path.join(self.rust, "paket", PLATTFORM))
        with open(os.path.join(self.rust, "sbom", "gate.cdx.json"), "w", encoding="ascii") as f:
            json.dump(SBOM, f)
        with open(os.path.join(self.bindir, "wb-gate"), "wb") as f:
            f.write(elf(interp=True, needed=1))
        r = self.stufen("--geruest")
        self.assertEqual((r.returncode, r.stderr.split(":")[0]), (65, "paket.programm_nicht_statisch"), r.stderr)
        self.assertIn("usr/lib/werkbank/werkbank-gate", r.stderr)
        statisch = os.path.join(self.wurzel, "statisch")
        os.makedirs(statisch)
        for name in ("werkbank-einschluss", "wb-gate"):
            with open(os.path.join(statisch, name), "wb") as f:
                f.write(elf())
        shutil.rmtree(self.stufe, ignore_errors=True)
        r = self.stufen("--geruest", "--bindir-statisch", statisch)
        self.assertEqual(r.returncode, 0, r.stderr)

    def kern_einheit_stufen(self, text):
        """Stages the tree with the unit of the core service as the second entry of the list; `text` is the content of the unit (None: the real file)."""
        ordner = os.path.join(self.rust, "paket", PLATTFORM)
        if text is None:
            shutil.copy(os.path.join(HIER, PLATTFORM, "werkbank-kern.service"), ordner)
        else:
            with open(os.path.join(ordner, "werkbank-kern.service"), "w", encoding="utf-8") as f:
                f.write(text)
        with open(os.path.join(ordner, "lieferumfang.txt"), "w", encoding="utf-8") as f:
            f.write(LISTE + "dienst usr/lib/systemd/user/werkbank-kern.service datei:paket/ubuntu-26.04-x64/werkbank-kern.service\n")
        return self.stufen("--geruest")

    def test_die_echte_kern_einheit_besteht(self):
        r = self.kern_einheit_stufen(None)
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertTrue(os.path.exists(os.path.join(self.stufe, "usr", "lib", "systemd", "user", "werkbank-kern.service")))

    def test_kern_einheit_mit_nonewprivileges_stoppt_den_bau(self):
        for zusatz in ("NoNewPrivileges=yes\n", "NoNewPrivileges=true\n", "RestrictAddressFamilies=AF_UNIX\n", "SystemCallFilter=@system-service\n"):
            with self.subTest(zusatz=zusatz):
                shutil.rmtree(self.stufe, ignore_errors=True)
                r = self.kern_einheit_stufen(lesen(os.path.join(HIER, PLATTFORM, "werkbank-kern.service")).replace("[Service]\n", "[Service]\n" + zusatz, 1))
                self.assertEqual((r.returncode, r.stderr.split(":")[0]), (65, "paket.kern_einheit_nonewprivs"), r.stderr)
                self.assertIn("usr/lib/systemd/user/werkbank-kern.service", r.stderr)

    def test_kern_einheit_ohne_neustart_stoppt_den_bau(self):
        echt = lesen(os.path.join(HIER, PLATTFORM, "werkbank-kern.service"))
        for alt in ("Restart=on-failure\n", "StartLimitBurst=3\n", "Upholds=werkbank-bruecke.service\n"):
            with self.subTest(ohne=alt):
                shutil.rmtree(self.stufe, ignore_errors=True)
                r = self.kern_einheit_stufen(echt.replace(alt, "", 1))
                self.assertEqual((r.returncode, r.stderr.split(":")[0]), (65, "paket.kern_einheit_neustart"), r.stderr)

    def test_starter_kommt_aus_dem_statischen_ordner(self):
        statisch = os.path.join(self.wurzel, "statisch")
        os.makedirs(statisch)
        with open(os.path.join(statisch, "werkbank-einschluss"), "wb") as f:
            f.write(elf())
        self.starter_schreiben(elf(interp=True))  # the dynamic copy in the normal folder must not be taken
        r = self.stufen("--geruest", "--bindir-statisch", statisch)
        self.assertEqual(r.returncode, 0, r.stderr)

    def modi(self):
        """Mode of every entry of the staged tree (folders with a `/` at the end), without the file type bits."""
        aus = {"./": os.lstat(self.stufe).st_mode & 0o7777}
        for wurzel, ordner, dateien in os.walk(self.stufe):
            for name in ordner + dateien:
                pfad = os.path.join(wurzel, name)
                rel = os.path.relpath(pfad, self.stufe)
                aus[rel + "/" if os.path.isdir(pfad) else rel] = os.lstat(pfad).st_mode & 0o7777
        return aus

    def stufen_umask(self, umask, *extra):
        """`stufen` in a process that runs under `umask`, whatever the umask of the test is."""
        return subprocess.run(
            [sys.executable, "-I", BAU, "stufen", "--rust", self.rust, "--bindir", self.bindir, "--stufe", self.stufe,
             "--ausgabe", self.ausgabe, "--version", "0.1.0", *extra], capture_output=True, text=True, check=False,
            preexec_fn=lambda: os.umask(umask))

    def test_modi_sind_fest_und_unabhaengig_von_der_umask(self):
        ergebnisse = {}
        for umask in (0o022, 0o002, 0o000, 0o077):
            r = self.stufen_umask(umask, "--geruest")
            self.assertEqual(r.returncode, 0, f"umask {umask:03o}: {r.stderr}")
            ergebnisse[umask] = self.modi()
        for umask, modi in ergebnisse.items():
            self.assertEqual(modi, ergebnisse[0o022], f"umask {umask:03o}")
        modi = ergebnisse[0o002]
        for eintrag, modus in modi.items():
            if eintrag.endswith("/") or eintrag == "./":
                self.assertEqual(modus, 0o755, eintrag)
            elif eintrag in ("usr/bin/werkbank-pruefen", "usr/lib/werkbank/werkbank-einschluss",
                             "DEBIAN/preinst", "DEBIAN/postinst", "DEBIAN/prerm", "DEBIAN/postrm", "DEBIAN/config"):
                self.assertEqual(modus, 0o755, eintrag)
            else:
                self.assertEqual(modus, 0o644, eintrag)
        self.assertEqual(modi["usr/lib/werkbank/"], 0o755)
        self.assertEqual(modi["DEBIAN/"], 0o755)
        self.assertEqual(modi["DEBIAN/control"], 0o644)
        self.assertEqual(modi["DEBIAN/templates"], 0o644)

    def test_schreibbarer_eintrag_stoppt_den_bau_mit_dem_code(self):
        sys.path.insert(0, HIER)
        import importlib.util
        spec = importlib.util.spec_from_file_location("bau", BAU)
        bau = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(bau)
        ref = bau.referenz_laden(self.rust)
        os.makedirs(os.path.join(self.stufe, "usr", "lib", "werkbank"))
        with open(os.path.join(self.stufe, "usr", "lib", "werkbank", "x"), "w", encoding="ascii") as f:
            f.write("x")
        for pfad, modus in (("usr/lib/werkbank", 0o775), ("usr/lib/werkbank/x", 0o664), ("usr/lib", 0o757), ("usr/lib/werkbank/x", 0o646)):
            bau.modi_setzen(self.stufe, {})
            bau.modi_pruefen(ref, self.stufe)
            os.chmod(os.path.join(self.stufe, pfad), modus)
            with self.assertRaises(SystemExit) as e:
                bau.modi_pruefen(ref, self.stufe)
            self.assertEqual(e.exception.code, 65, (pfad, modus))

    def test_elternprofil_hat_genau_die_drei_leselinien(self):
        text = lesen(PROFIL)
        eltern = text[text.index("profile werkbank-einschluss /usr"):text.index("profile werkbank-einschluss-bwrap")]
        regeln = [z.strip() for z in eltern.split("\n")[1:] if z.strip() and not z.strip().startswith("#") and z.strip() != "}"]
        self.assertEqual(regeln, ["include <abstractions/base>", "/usr/lib/werkbank/werkbank-einschluss mr,",
                                  "/proc/sys/dev/tty/legacy_tiocsti r,", "/proc/sys/kernel/osrelease r,", "/{**,} r,",
                                  "/usr/bin/bwrap Px -> werkbank-einschluss-bwrap,"])

    def test_fehlende_quelle_ohne_geruest_stoppt(self):
        os.remove(os.path.join(self.bindir, "werkbank-einschluss"))
        r = self.stufen()
        self.assertEqual((r.returncode, r.stderr.split(":")[0]), (65, "paket.quelle_fehlt"))

    def test_geruest_laesst_fehlenden_starter_weg_und_nennt_ihn(self):
        os.remove(os.path.join(self.bindir, "werkbank-einschluss"))
        r = self.stufen("--geruest")
        self.assertEqual(r.returncode, 0, r.stderr)
        bericht = json.loads(lesen(os.path.join(self.ausgabe, "werkbank_0.1.0~geruest_amd64.bericht.json")))
        self.assertEqual([f["ziel"] for f in bericht["fehlend"]], ["usr/lib/werkbank/werkbank-einschluss"])

    # Stage 16, positive list of the features in a delivery build (decision of the orchestrator, 01.12.2026, finding K3).
    def referenz_kopie_mit_liste(self, liste):
        """Rewrites the positive list of Ubuntu in the copy of referenz.py that the synthetic build reads."""
        pfad = os.path.join(self.rust, "spec", "paket", "referenz.py")
        text = lesen(os.path.join(RUST, "spec", "paket", "referenz.py"))
        alt = 'MERKMALE_AUSLIEFERUNG = {"ubuntu-26.04-x64": (),'
        self.assertEqual(text.count(alt), 1)
        with open(pfad, "w", encoding="utf-8") as f:
            f.write(text.replace(alt, 'MERKMALE_AUSLIEFERUNG = {"ubuntu-26.04-x64": %r,' % (tuple(liste),)))

    def test_k3_lieferbau_mit_pruefbau_ohne_filter_oder_geruest_wird_abgelehnt(self):
        for merkmal in ("pruefbau", "ohne_filter", "geruest", "attrappe", "testhilfe", "windows-dienst"):
            shutil.rmtree(self.stufe, ignore_errors=True)
            r = self.stufen("--merkmal", merkmal)
            self.assertEqual((r.returncode, r.stderr.split(":")[0]), (65, "paket.merkmal_verboten"), merkmal)
            self.assertIn(merkmal, r.stderr)
            self.assertFalse(os.path.exists(self.stufe), merkmal)  # refused before anything is staged

    def test_k3_gegenprobe_ein_merkmal_der_positivliste_geht_durch_stufe_16(self):
        # Without a feature the delivery build passes stage 16; the synthetic tree then lacks the required files (stage 17).
        r = self.stufen()
        self.assertEqual((r.returncode, r.stderr.split(":")[0]), (65, "paket.pflichtdatei_fehlt"), r.stderr)
        self.referenz_kopie_mit_liste(["erlaubt"])
        shutil.rmtree(self.stufe, ignore_errors=True)
        r = self.stufen("--merkmal", "erlaubt")
        self.assertEqual((r.returncode, r.stderr.split(":")[0]), (65, "paket.pflichtdatei_fehlt"), r.stderr)
        # a forbidden feature stays forbidden even when a list names it
        self.referenz_kopie_mit_liste(["erlaubt", "pruefbau"])
        r = self.stufen("--merkmal", "pruefbau")
        self.assertEqual((r.returncode, r.stderr.split(":")[0]), (65, "paket.merkmal_verboten"), r.stderr)

    def test_k3_gegenprobe_manifest_mit_merkmal_der_positivliste_ist_gueltig(self):
        sys.path.insert(0, os.path.join(RUST, "spec", "paket"))
        import referenz
        fall = json.loads(lesen(os.path.join(RUST, "spec", "paket", "faelle", "manifest-gueltig-linux.json")))
        m = json.loads(fall["text"])
        self.assertEqual((m["bau"], m["merkmale"]), ("auslieferung", []))
        self.assertIsNone(referenz.manifest_code(json.dumps(m).encode()))
        m["merkmale"] = ["erlaubt"]
        self.assertEqual(referenz.manifest_code(json.dumps(m).encode()), "merkmal_verboten")
        alt = referenz.MERKMALE_AUSLIEFERUNG
        try:
            referenz.MERKMALE_AUSLIEFERUNG = dict(alt, **{PLATTFORM: ("erlaubt",)})
            self.assertIsNone(referenz.manifest_code(json.dumps(m).encode()))
            for verboten in ("pruefbau", "ohne_filter", "geruest"):
                referenz.MERKMALE_AUSLIEFERUNG = dict(alt, **{PLATTFORM: ("erlaubt", verboten)})
                m["merkmale"] = ["erlaubt", verboten]
                self.assertEqual(referenz.manifest_code(json.dumps(m).encode()), "merkmal_verboten", verboten)
        finally:
            referenz.MERKMALE_AUSLIEFERUNG = alt

    def test_k3_testbau_fuehrt_seine_merkmale_im_manifest(self):
        r = self.stufen("--geruest", "--merkmal", "pruefbau")
        self.assertEqual(r.returncode, 0, r.stderr)
        manifest = json.loads(lesen(os.path.join(self.stufe, "usr", "share", "werkbank", "manifest.json")))
        self.assertEqual((manifest["bau"], manifest["merkmale"]), ("test", ["geruest", "pruefbau"]))
        bericht = json.loads(lesen(os.path.join(self.ausgabe, "werkbank_0.1.0~geruest_amd64.bericht.json")))
        self.assertEqual(bericht["merkmale"], ["geruest", "pruefbau"])

    def test_k3_die_positivliste_ist_leer_und_nennt_kein_verbotenes_merkmal(self):
        sys.path.insert(0, os.path.join(RUST, "spec", "paket"))
        import referenz
        self.assertEqual(referenz.MERKMALE_AUSLIEFERUNG, {"ubuntu-26.04-x64": (), "windows-x64": (), "macos-arm64": ()})
        self.assertEqual(set(referenz.MERKMALE_AUSLIEFERUNG), set(referenz.PLATTFORMEN))
        for verboten in ("pruefbau", "ohne_filter", "geruest", "attrappe", "test-harness"):
            for plattform in referenz.PLATTFORMEN:
                self.assertTrue(referenz.merkmal_verboten(plattform, verboten), (plattform, verboten))

    def test_echte_listen_sind_gueltig(self):
        sys.path.insert(0, os.path.join(RUST, "spec", "paket"))
        import referenz
        ordner = os.path.join(HIER, PLATTFORM)
        positiv = referenz.liste_lesen(lesen(os.path.join(ordner, "lieferumfang.txt")), PLATTFORM)
        referenz.ausschluss_lesen(lesen(os.path.join(ordner, "ausschluss.txt")))
        ziele = [z for _, z, _ in positiv]
        self.assertEqual(len(ziele), len(set(ziele)))
        self.assertIn("usr/lib/werkbank/werkbank-einschluss", ziele)
        self.assertIn(("programm", "usr/bin/werkbank-anmelden", "bin:anmelden:werkbank-anmelden"), positiv)
        self.assertIn(("programm", "usr/lib/werkbank/einschluss-weiter", "bin:einschluss:einschluss-weiter"), positiv)
        self.assertIn(("programm", "usr/lib/werkbank/werkbank-lauf", "bin:lauf:werkbank-lauf"), positiv)
        self.assertEqual(sorted(referenz.STATISCH),
                         ["usr/lib/werkbank/einschluss-weiter", "usr/lib/werkbank/such-mcp", "usr/lib/werkbank/werkbank-einschluss",
                          "usr/lib/werkbank/werkbank-gate", "usr/lib/werkbank/werkbank-mcp-shim", "usr/lib/werkbank/werkbank-zelle"])
        self.assertIn(("programm", "usr/lib/werkbank/such-mcp", "bin:such-mcp:such-mcp"), positiv)
        self.assertIn(("programm", "usr/lib/werkbank/werkbank-mcp-shim", "bin:mcp-hub:werkbank-mcp-shim"), positiv)
        self.assertIn(("programm", "usr/lib/werkbank/werkbank-gate", "bin:gate:wb-gate"), positiv)
        self.assertIn(("programm", "usr/lib/werkbank/werkbank-zelle", "bin:einschluss:werkbank-zelle"), positiv)
        self.assertIn("etc/apparmor.d/usr.lib.werkbank.werkbank-einschluss", ziele)
        self.assertFalse([z for z in ziele if z.endswith("werkbank-lauf") and z.startswith("etc/")])
        self.assertFalse([z for z in ziele if "test_werkbank_probelauf" in z])
        self.assertIsNone(referenz.profil_code({"text": lesen(PROFIL)}))
        self.assertIn(("programm", "usr/bin/werkbank-ca-zulassung", "datei:paket/ubuntu-26.04-x64/werkbank-ca-zulassung"), positiv)
        self.assertIn(("programm", "usr/bin/werkbank-gateway", "bin:lauf:werkbank-gateway"), positiv)
        # the program wb (wb vorgabe setzen zielrepo of the admin, decision of the orchestrator, 16.12.2026): exactly one line, at
        # usr/bin, from the crate werkbank-pruefen; no second place
        self.assertEqual([z for z in positiv if z[2] == "bin:werkbank-pruefen:wb"], [("programm", "usr/bin/wb", "bin:werkbank-pruefen:wb")])
        # contract paket, "Hook pre-push und wb-export-tor": the export gate at its fixed path and the hook that calls it
        self.assertIn(("programm", "usr/lib/werkbank/wb-export-tor", "bin:exporttor:wb-export-tor"), positiv)
        self.assertIn(("programm", "usr/lib/werkbank/hook/pre-push", "datei:paket/ubuntu-26.04-x64/pre-push"), positiv)
        # contract paket, "Hookordner des Ausfuhrtors": the template of pre-commit; the link usr/bin/wb-export-tor is no line of the list
        self.assertIn(("programm", "usr/lib/werkbank/hook/pre-commit", "datei:paket/ubuntu-26.04-x64/pre-commit"), positiv)
        self.assertNotIn("usr/bin/wb-export-tor", ziele)
        for skript in ("preinst", "postinst", "prerm", "postrm", "config", "werkbank-ca-zulassung", "pre-push", "pre-commit"):
            r = subprocess.run(["sh", "-n", os.path.join(ordner, skript)], capture_output=True, text=True, check=False)
            self.assertEqual(r.returncode, 0, r.stderr)


def bau_modul():
    import importlib.util
    spec = importlib.util.spec_from_file_location("bau_deb", BAU)
    modul = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(modul)
    return modul


def wie_dpkg_deb(stufe, deb, kompression="xz", koepfe=None):
    """A deb as `dpkg-deb --build --root-owner-group` writes it (measured on a deb of the build host: GNU tar, `./` in front, every
    entry `root/root` with uid and gid 0, the mode of the file system with the setgid bit): ar with `debian-binary`, `control.tar.xz`
    and `data.tar[.xz]`. `koepfe` maps a path to fields that replace those of its header (for the red cases)."""
    import io
    import lzma
    import tarfile

    def tar_von(wurzel, ausnahme):
        puffer = io.BytesIO()
        with tarfile.open(fileobj=puffer, mode="w", format=tarfile.GNU_FORMAT) as t:
            namen = [""]
            for w, ordner, dateien in os.walk(wurzel):
                ordner.sort()
                rel = os.path.relpath(w, wurzel)
                if ausnahme and (rel == ausnahme or rel.startswith(ausnahme + "/")):
                    continue
                namen += [os.path.normpath(os.path.join(rel, n)) for n in ordner + sorted(dateien)
                          if not (ausnahme and os.path.normpath(os.path.join(rel, n)) == ausnahme)]
            for rel in namen:
                pfad = os.path.join(wurzel, rel) if rel else wurzel
                info = t.gettarinfo(pfad, "./" + rel if rel else "./")
                info.uid, info.gid, info.uname, info.gname, info.mtime = 0, 0, "root", "root", 1795931146
                info.mode = os.lstat(pfad).st_mode & 0o7777
                for feld, wert in ((koepfe or {}).get(rel, {})).items():
                    setattr(info, feld, wert)
                if info.isreg():
                    with open(pfad, "rb") as f:
                        t.addfile(info, f)
                else:
                    t.addfile(info)
        return puffer.getvalue()

    daten = tar_von(stufe, "DEBIAN")
    steuer = tar_von(os.path.join(stufe, "DEBIAN"), None)
    glieder = [("debian-binary", b"2.0\n"), ("control.tar.xz", lzma.compress(steuer)),
               ("data.tar.xz", lzma.compress(daten)) if kompression == "xz" else ("data.tar", daten)]
    roh = b"!<arch>\n"
    for name, inhalt in glieder:
        roh += b"%-16s%-12d%-6d%-6d%-8s%-10d`\n" % (name.encode(), 1795931146, 0, 0, b"100644", len(inhalt)) + inhalt
        roh += b"\n" if len(inhalt) % 2 else b""
    with open(deb, "wb") as f:
        f.write(roh)


class DebSetgid(unittest.TestCase):
    """Steps 7a and 7b (contract paket, part A2, "Die setgid-Liste", OPEN 30 k): the build writes owner root, group name, gid and 2755
    of each setgid file into the header of data.tar; the gate reads the finished deb. The tree is staged by hand, the deb is written
    as dpkg-deb --root-owner-group writes it."""

    MODELLWEG = "usr/lib/werkbank/werkbank-modellweg"
    LANG = "usr/share/werkbank/probelauf/" + "x" * 90 + "/lang.txt"

    def setUp(self):
        self.wurzel = tempfile.mkdtemp(prefix="wb-deb-setgid-test-")
        self.stufe = os.path.join(self.wurzel, "stufe")
        self.deb = os.path.join(self.wurzel, "werkbank_0.1.0_amd64.deb")
        self.bau = bau_modul()
        self.ref = self.bau.referenz_laden(RUST)
        for rel, inhalt in ((self.MODELLWEG, b"\x7fELF modellweg"), ("usr/bin/werkbank-pruefen", b"#!/bin/sh\n"), (self.LANG, b"lang\n"),
                            ("DEBIAN/control", b"Package: werkbank\n")):
            pfad = os.path.join(self.stufe, rel)
            os.makedirs(os.path.dirname(pfad), exist_ok=True)
            with open(pfad, "wb") as f:
                f.write(inhalt)
        self.bau.modi_setzen(self.stufe, {self.MODELLWEG: "dienst", "usr/bin/werkbank-pruefen": "programm"}, self.ref.SETGID_LISTE)

    def tearDown(self):
        shutil.rmtree(self.wurzel, ignore_errors=True)

    def lauf(self, *argumente):
        return subprocess.run([sys.executable, "-I", BAU, *argumente], capture_output=True, text=True, check=False)

    def setgid(self):
        return self.lauf("deb-setgid", "--rust", RUST, "--stufe", self.stufe, "--deb", self.deb)

    def tor(self, schritt=2):
        return self.lauf("deb-tor", "--rust", RUST, "--deb", self.deb, "--schritt", str(schritt))

    def daten(self):
        with open(self.deb, "rb") as f:
            glied = self.bau.daten_glied(self.bau.ar_lesen(f.read()))
        return self.bau.entpacken(glied[1], glied[2])

    def kopf(self, pfad):
        return {p: m for p, m, _ in self.bau.tar_koepfe(self.daten())}[pfad]

    def test_setgid_datei_traegt_im_deb_root_gruppe_gid_und_2755(self):
        self.assertEqual(os.lstat(os.path.join(self.stufe, self.MODELLWEG)).st_mode & 0o7777, 0o2755)
        wie_dpkg_deb(self.stufe, self.deb)
        vorher = self.daten()
        self.assertEqual((self.kopf(self.MODELLWEG).gname, self.kopf(self.MODELLWEG).gid), ("root", 0))
        r = self.setgid()
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertEqual(r.stdout, f"deb-setgid: {self.MODELLWEG} root:wb-bruecke 2755 gid 65533\n")
        m = self.kopf(self.MODELLWEG)
        self.assertEqual((m.mode, m.uid, m.uname, m.gid, m.gname, m.isreg()), (0o2755, 0, "root", 65533, "wb-bruecke", True))
        nachher = self.daten()
        # only the one header changed; data, the GNU long name and every other header stay byte for byte
        _, _, o = [k for k in self.bau.tar_koepfe(nachher) if k[0] == self.MODELLWEG][0]
        self.assertEqual(len(vorher), len(nachher))
        self.assertEqual(vorher[:o] + vorher[o + 512:], nachher[:o] + nachher[o + 512:])
        self.assertNotEqual(vorher[o:o + 512], nachher[o:o + 512])
        for pfad, info, _ in self.bau.tar_koepfe(nachher):
            if pfad != self.MODELLWEG:
                self.assertEqual((info.uid, info.gid, info.uname, info.gname, info.mode & 0o7000), (0, 0, "root", "root", 0), pfad)
        self.assertIn(self.LANG, [p for p, _, _ in self.bau.tar_koepfe(nachher)])
        r = self.tor()
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertIn(f"deb-tor: {self.MODELLWEG} 2755 root/wb-bruecke 0/65533\n", r.stdout)
        self.assertIn("deb-tor: gruen (", r.stdout)

    def test_gleicher_eingang_gibt_gleiche_bytes(self):
        wie_dpkg_deb(self.stufe, self.deb)
        zweit = self.deb + ".2"
        shutil.copyfile(self.deb, zweit)
        self.assertEqual(self.setgid().returncode, 0)
        r = self.lauf("deb-setgid", "--rust", RUST, "--stufe", self.stufe, "--deb", zweit)
        self.assertEqual(r.returncode, 0, r.stderr)
        with open(self.deb, "rb") as a, open(zweit, "rb") as b:
            self.assertEqual(a.read(), b.read())

    def test_ohne_setgid_bleibt_das_deb_byte_gleich(self):
        os.chmod(os.path.join(self.stufe, self.MODELLWEG), 0o755)
        for kompression in ("xz", "keine"):
            wie_dpkg_deb(self.stufe, self.deb, kompression)
            with open(self.deb, "rb") as f:
                vorher = f.read()
            r = self.setgid()
            self.assertEqual((r.returncode, r.stdout), (0, ""), r.stderr)
            with open(self.deb, "rb") as f:
                self.assertEqual(f.read(), vorher)
            # Schritt I: green; Schritt II: the path of the list without setgid is red
            self.assertEqual(self.tor(1).returncode, 0, self.tor(1).stderr)
            r = self.tor(2)
            self.assertEqual((r.returncode, r.stderr.split(":")[0]), (65, "paket.deb_setgid"))
            self.assertIn(f"{self.MODELLWEG} 0755 root/root 0/0", r.stderr)

    def test_unkomprimiertes_data_tar_geht_auch(self):
        wie_dpkg_deb(self.stufe, self.deb, "keine")
        self.assertEqual(self.setgid().returncode, 0)
        self.assertEqual(self.tor().returncode, 0, self.tor().stderr)

    def rot(self, schritt=2, **koepfe):
        wie_dpkg_deb(self.stufe, self.deb, koepfe=koepfe)
        r = self.tor(schritt)
        self.assertEqual((r.returncode, r.stderr.split(":")[0]), (65, "paket.deb_setgid"), (koepfe, r.stdout))
        return r

    def test_rot_gruppe_root(self):
        # 2755 as --root-owner-group alone writes it: group root, gid 0
        r = self.rot()
        self.assertIn(f"{self.MODELLWEG} 2755 root/root 0/0", r.stderr)

    def test_rot_2755_ohne_gruppe(self):
        self.rot(**{self.MODELLWEG: {"gname": "", "gid": 65533}})
        self.rot(**{self.MODELLWEG: {"gname": "", "gid": 0}})

    def test_rot_andere_gid_oder_gruppe_oder_eigentuemer(self):
        for felder in ({"gname": "wb-bruecke", "gid": 0}, {"gname": "wb-bruecke", "gid": 4999}, {"gname": "wb-hub", "gid": 65533},
                       {"gname": "wb-bruecke", "gid": 65533, "uname": "<user>", "uid": 501},
                       {"gname": "wb-bruecke", "gid": 65533, "mode": 0o2775}, {"gname": "wb-bruecke", "gid": 65533, "mode": 0o6755}):
            self.rot(**{self.MODELLWEG: felder})

    def test_rot_setgid_ausserhalb_der_liste(self):
        pruefen = os.path.join(self.stufe, "usr/bin/werkbank-pruefen")
        os.chmod(pruefen, 0o2755)
        wie_dpkg_deb(self.stufe, self.deb)
        r = self.setgid()
        self.assertEqual((r.returncode, r.stderr.split(":")[0]), (65, "paket.modus_setgid"))
        self.assertIn("usr/bin/werkbank-pruefen 2755", r.stderr)
        # the gate sees it in the deb as well, also with the group of the list
        self.rot(**{"usr/bin/werkbank-pruefen": {"gname": "wb-bruecke", "gid": 65533}, self.MODELLWEG: {"gname": "wb-bruecke", "gid": 65533}})
        os.chmod(pruefen, 0o755)
        os.chmod(os.path.join(self.stufe, "usr/bin"), 0o2755)
        r = self.setgid()
        self.assertEqual((r.returncode, r.stderr.split(":")[0]), (65, "paket.modus_setgid"))

    def test_rot_liste_ohne_setgid(self):
        os.chmod(os.path.join(self.stufe, self.MODELLWEG), 0o755)
        self.rot()

    def test_rot_eintrag_nicht_root_root_und_setgid_in_schritt_eins(self):
        self.rot(**{"usr/bin/werkbank-pruefen": {"uname": "<user>"}, self.MODELLWEG: {"gname": "wb-bruecke", "gid": 65533}})
        self.rot(**{"usr/bin": {"gid": 20, "gname": "staff"}, self.MODELLWEG: {"gname": "wb-bruecke", "gid": 65533}})
        os.chmod(os.path.join(self.stufe, self.MODELLWEG), 0o755)
        self.rot(1, **{"usr/bin/werkbank-pruefen": {"mode": 0o4755}})
        # Schritt I: a setgid entry is red even with the group of the list (the role program gets it from dpkg-statoverride)
        os.chmod(os.path.join(self.stufe, self.MODELLWEG), 0o2755)
        wie_dpkg_deb(self.stufe, self.deb)
        self.assertEqual(self.setgid().returncode, 0)
        r = self.tor(1)
        self.assertEqual((r.returncode, r.stderr.split(":")[0]), (65, "paket.deb_setgid"))

    def test_rot_deb_nicht_lesbar(self):
        with open(self.deb, "wb") as f:
            f.write(b"kein deb")
        r = self.tor()
        self.assertEqual((r.returncode, r.stderr.split(":")[0]), (65, "paket.deb_setgid"))
        self.assertIn("deb nicht lesbar", r.stderr)
        self.assertEqual(self.setgid().returncode, 70)

    def test_referenz_direkt(self):
        gut = {"pfad": self.MODELLWEG, "modus": "2755", "uid": 0, "gid": 65533, "uname": "root", "gname": "wb-bruecke", "datei": True}
        ordner = {"pfad": "usr", "modus": "0755", "uid": 0, "gid": 0, "uname": "root", "gname": "root", "datei": False}
        self.assertIsNone(self.ref.deb_setgid_code([ordner, gut], 2))
        self.assertEqual(self.ref.deb_setgid_code([ordner, gut], 1), "deb_setgid")
        self.assertEqual(self.ref.deb_setgid_code([], 1), "deb_setgid")
        self.assertEqual(self.ref.deb_setgid_code([ordner, dict(gut, datei=False)], 2), "deb_setgid")
        self.assertIsNone(self.ref.deb_setgid_code([ordner], 2))
        self.assertEqual(self.ref.SETGID_GID_ARCHIV, 65533)

    def test_stufen_schritt_zwei_setzt_2755_und_stufe_9b(self):
        self.bau.modi_pruefen(self.ref, self.stufe, 2)
        self.bau.modi_setzen(self.stufe, {self.MODELLWEG: "dienst"})
        self.assertEqual(os.lstat(os.path.join(self.stufe, self.MODELLWEG)).st_mode & 0o7777, 0o755)
        self.bau.modi_pruefen(self.ref, self.stufe, 1)
        with self.assertRaises(SystemExit) as e:
            self.bau.modi_pruefen(self.ref, self.stufe, 2)
        self.assertEqual(e.exception.code, 65)

    def test_zstd_ohne_modul_ist_werkzeug_fehlt(self):
        if self.bau.zstd_modul() is not None:
            self.skipTest("python3 has compression.zstd; the zstd path is measured on the build host")
        wie_dpkg_deb(self.stufe, self.deb)
        with open(self.deb, "rb") as f:
            roh = f.read().replace(b"data.tar.xz ", b"data.tar.zst")
        with open(self.deb, "wb") as f:
            f.write(roh)
        r = self.setgid()
        self.assertEqual((r.returncode, r.stderr.split(":")[0]), (127, "paket.deb_setgid"), r.stderr)


class LaufJson(unittest.TestCase):
    """The block `lauf.json` of postinst against the reference `referenz.laufkonfig` (the cases `laufkonfig-*`) and a fake tree."""

    @classmethod
    def setUpClass(cls):
        sys.path.insert(0, os.path.join(RUST, "spec", "paket"))
        import referenz
        cls.ref = referenz
        text = open(os.path.join(HIER, PLATTFORM, "postinst"), encoding="utf-8").read()
        block = text[text.index("# --- lauf.json begin"):text.index("# --- lauf.json end")]
        cls.block = block
        cls.log = text[text.index("log() {"):text.index("fail() {")]  # the real function of postinst: the block writes its journal line through it
        cls.fail_text = text[text.index("fail() {"):text.index('[ "$1" = "configure" ]')]  # the real `fail` (code 19 of the check of the program folders)

    def pruefer(self, wurzel, verboten, ausgang=None):
        """The stand-in of `werkbank-pruefen --programmordner <heim> <ordner>`: refuses the folders of `verboten` (exit 1), allows every other (exit 0), or ends with `ausgang`.
        The real rule is in the Rust crate; the test `tests/programmordner_faelle.rs` holds it to the same list (`pruefer_verboten` of the cases). Logs every call."""
        pfad = os.path.join(wurzel, "pruefer.sh")
        faelle = "|".join(shlex.quote(v) for v in verboten)
        with open(pfad, "w", encoding="utf-8") as d:
            d.write("#!/bin/sh\n"
                    f"printf '%s|%s|%s\\n' \"$1\" \"$2\" \"$3\" >> {shlex.quote(os.path.join(wurzel, 'pruefer-aufrufe'))}\n"
                    + (f"exit {ausgang}\n" if ausgang is not None else "") +
                    ('[ "$1" = --programmordner ] || exit 64\n'
                     + (f"case \"$3\" in {faelle}) echo pruef.programmordner_verboten; exit 1 ;; esac\n" if verboten else "")
                     + "exit 0\n"))
        os.chmod(pfad, 0o755)
        return pfad

    def lauf(self, wurzel, lage, such=False, debconf=None, rc=0, verboten=None, ausgang=None, pruefer_da=True):
        """Runs the block with ETCW and DATEN below `wurzel` (root-only steps stubbed); returns the content of lauf.json or None.
        `debconf` (or `lage["antwort"]`) stubs the functions of the confmodule: {"seen": bool, "antwort": text}; the stubs write `journal` and `db` below `wurzel`."""
        wurzel = os.path.realpath(wurzel)
        if debconf is None and lage.get("antwort") is not None:
            debconf = {"seen": True, "antwort": lage["antwort"]}
        etc, daten = os.path.join(wurzel, "etc/werkbank"), os.path.join(wurzel, "var/lib/werkbank")
        block = self.block.replace("ETCW=/etc/werkbank", f"ETCW={etc}")
        stummel = self.pruefer(wurzel, lage.get("pruefer_verboten", []) if verboten is None else verboten, ausgang) if pruefer_da else os.path.join(wurzel, "fehlt-pruefen")
        block = block.replace("PRUEFEN=/usr/bin/werkbank-pruefen", f"PRUEFEN={stummel}")
        h = lage.get("harness", {})
        kopf = (
            'install() { while [ $# -gt 0 ]; do case "$1" in -d) ;; -m) m=$2; shift ;; -o|-g) shift ;; *) l=$1 ;; esac; shift; done; mkdir -p "$l"; chmod "$m" "$l"; }\n'
            "chown() { :; }\n"
            f"DATEN={daten}\n"
        )
        q = shlex.quote
        self.journal, self.db = os.path.join(wurzel, "journal"), os.path.join(wurzel, "db")
        kopf += f"logger() {{ printf '%s\\n' \"$*\" >> {q(self.journal)}; }}\n" + self.log + self.fail_text
        if debconf is not None:
            kopf += (f"db_fget() {{ RET={'true' if debconf['seen'] else 'false'}; return 0; }}\n"
                     f"db_get() {{ RET={q(debconf['antwort'])}; return 0; }}\n"
                     f"db_set() {{ printf 'SET %s %s\\n' \"$1\" \"$2\" >> {q(self.db)}; return 0; }}\n"
                     f"db_fset() {{ printf 'FSET %s %s %s\\n' \"$1\" \"$2\" \"$3\" >> {q(self.db)}; return 0; }}\n")
        werte = (f'nutzer={q(lage["nutzer"])}\ngruppe=g\nuid={lage["uid"]}\nheim={q(lage["heim"])}\n'
                 f'LK_PI={q(h.get("pi", {}).get("programm", ""))}\nLK_PI_NODE={q(h.get("pi", {}).get("node") or "")}\n'
                 f'LK_COPILOT={q(h.get("copilot", {}).get("programm", ""))}\nLK_COPILOT_NODE={q(h.get("copilot", {}).get("node") or "")}\n'
                 f'LK_OPENCODE={q(h.get("opencode", {}).get("programm", ""))}\n')
        if lage.get("vorher"):
            os.makedirs(etc, exist_ok=True)
            with open(os.path.join(etc, "lauf.json"), "w", encoding="utf-8") as d:
                d.write(self.vorher_text(lage["vorher"], lage.get("vorher_form")))
        aufruf = "lauf_json" if such else "lauf_schreiben"
        os.makedirs(daten, exist_ok=True)  # step 1a of postinst creates it (root:root 0755) before this block
        r = subprocess.run(["sh", "-c", kopf + block + werte + aufruf + "; echo WEITER"], capture_output=True, text=True, check=False)
        self.assertEqual(r.returncode, rc, r.stderr)
        self.stderr = r.stderr
        self.stdout = r.stdout
        self.zustand = self.zustandsdatei(daten)
        pfad = os.path.join(etc, "lauf.json")
        if not os.path.exists(pfad):
            return None
        self.assertEqual(os.stat(pfad).st_mode & 0o7777, 0o644)
        self.assertEqual([n for n in os.listdir(etc) if n.startswith(".lauf")], [])
        with open(pfad, encoding="utf-8") as d:
            text = d.read()
        self.assertTrue(text.endswith("\n") and text.count("\n") == 1)
        return json.loads(text.replace(daten, "/var/lib/werkbank"))

    def zustandsdatei(self, daten):
        """The state file of the refused program folders (`programmordner-abgelehnt` in the state folder) or None; checks mode and that no temporary file stays."""
        self.assertEqual([n for n in os.listdir(daten) if n.startswith(".abgelehnt")], [])
        pfad = os.path.join(daten, "programmordner-abgelehnt")
        if not os.path.exists(pfad):
            return None
        self.assertEqual(os.stat(pfad).st_mode & 0o7777, 0o644)
        with open(pfad, encoding="utf-8") as d:
            return d.read()

    @staticmethod
    def vorher_text(wert, form=None):
        """The text of an earlier lauf.json: byte-exact (default) or rewritten by another tool (`form`)."""
        if form == "indent1":
            return json.dumps({"fassung": 1, "ca_zulassung": wert}, indent=1) + "\n"
        if form == "zeilen":
            return '{\r\n\t"fassung" : 1 ,\r\n  "ca_zulassung"\n :\n\t"%s"\n}\n' % wert
        if form == "doppelt":
            return '{"ca_zulassung":"%s","fassung":1,"ca_zulassung":"%s"}\n' % (wert, wert)
        if form == "als-wert":
            return '{"ca_zulassung":"%s","fassung":1,"x":"ca_zulassung"}\n' % wert
        if form == "leerzeichen-im-wert":
            return '{"fassung": 1, "ca_zulassung": "%s "}\n' % wert
        return '{"fassung":1,"ca_zulassung":"%s"}\n' % wert

    def test_every_case_gives_the_reference_content(self):
        faelle = os.path.join(RUST, "spec", "paket", "faelle")
        namen = sorted(n for n in os.listdir(faelle) if n.startswith("laufkonfig-"))
        self.assertGreaterEqual(len(namen), 10)
        for n in namen:
            with open(os.path.join(faelle, n), encoding="utf-8") as d:
                fall = json.load(d)
            with open(os.path.join(RUST, "spec", "paket", "erwartet", n), encoding="utf-8") as d:
                erw = json.load(d)
            if fall["nutzer"] is None:
                continue  # postinst never calls the block without a user (step 1)
            with tempfile.TemporaryDirectory() as t:
                o = self.lauf(t, fall)
                # `ausfuhrtor` (contract paket, "Hookordner des Ausfuhrtors") is not in the reference yet (OPEN 64 a): checked on its own,
                # the other fields against the reference; a case without a file writes no lauf.json at all
                if erw["datei"] is None:
                    self.assertIsNone(o, n)
                else:
                    self.assertEqual(o.pop("ausfuhrtor"), {"hookordner": f"/var/lib/werkbank/ausfuhrtor/{fall['uid']}"}, n)
                    self.assertNotIn("ausfuhrtor", erw["datei"], n)
                    self.assertEqual(o, erw["datei"], n)
                # a refused program folder never stops postinst: the script goes on (WEITER), the state file and the journal lines are those of the case
                self.assertIn("WEITER", self.stdout, n)
                self.assertEqual(self.zustand, erw.get("abgelehnt_datei"), n)
                self.assertEqual([z.split(" ", 2)[2] for z in self.journal_zeilen() if "Programmordner abgelehnt" in z], erw.get("journal", []), n)
                self.assertEqual("(Code 19)" in self.stderr, "journal" in erw, n)
                self.assertNotIn("postinst_code", erw, n)

    def test_the_longest_socket_path_fits(self):
        with tempfile.TemporaryDirectory() as t:
            o = self.lauf(t, {"nutzer": "a" * 32, "uid": 4294967294, "heim": "/srv/h/" + "a" * 32})
            self.assertLessEqual(len(o["laufzeit"] + "/" + "s" * 64 + "/modell.sock"), 107)

    def test_the_form_of_the_lauf_crate(self):
        with tempfile.TemporaryDirectory() as t:
            o = self.lauf(t, {"nutzer": "n", "uid": 1, "heim": "/srv/h/n", "harness": {"pi": {"programm": "/opt/pi/pi", "node": None}}})
        self.assertEqual(sorted(o), sorted(["fassung", "einstellungen", "vault", "protokoll", "zustand", "laufzeit", "sitzungen", "gespraeche", "heim", "path",
                                            "programme", "harness", "programmordner", "schluessel", "ca_zulassung", "ausfuhrtor"]))
        self.assertEqual(sorted(o["programme"]), ["kind", "modellweg", "rangkern", "such_mcp", "weiter"])
        self.assertEqual(o["ca_zulassung"], "offen")
        self.assertEqual(o["ausfuhrtor"], {"hookordner": "/var/lib/werkbank/ausfuhrtor/1"})

    def test_lauf_json_names_the_hook_folder_always(self):
        """`ausfuhrtor` (contract paket, "Hookordner des Ausfuhrtors") is the last field, by the uid, in every run: also when the folder
        is missing (the block never looks at it), and also when the old file had no such field or another value."""
        for uid, vorher in ((1000, None), (4294967294, None), (0, None), (1000, "zugelassen")):
            with self.subTest(uid=uid, vorher=vorher), tempfile.TemporaryDirectory() as t:
                lage = {"nutzer": "n", "uid": uid, "heim": "/srv/h/n"}
                if vorher:
                    lage["vorher"] = vorher
                o = self.lauf(t, lage)
                self.assertEqual(list(o)[-1], "ausfuhrtor")
                self.assertEqual(o["ausfuhrtor"], {"hookordner": f"/var/lib/werkbank/ausfuhrtor/{uid}"})
                self.assertFalse(os.path.exists(os.path.join(os.path.realpath(t), "var/lib/werkbank/ausfuhrtor")), "the block makes no folder")
        # counter-check: an earlier file with another hook folder does not survive
        with tempfile.TemporaryDirectory() as t:
            etc = os.path.join(os.path.realpath(t), "etc/werkbank")
            os.makedirs(etc)
            with open(os.path.join(etc, "lauf.json"), "w", encoding="utf-8") as d:
                d.write('{"fassung":1,"ca_zulassung":"offen","ausfuhrtor":{"hookordner":"/tmp/x"}}\n')
            o = self.lauf(t, {"nutzer": "n", "uid": 7, "heim": "/srv/h/n"})
            self.assertEqual(o["ausfuhrtor"], {"hookordner": "/var/lib/werkbank/ausfuhrtor/7"})

    def test_the_folder_of_the_conversations_lies_in_the_state_folder_by_the_name_of_the_user(self):
        """`gespraeche` of lauf.json is `<zustand>/gespraeche` (by the name like `einstellungen`, not by the uid; contract start, "Ablage des Gesprächs"), for every user."""
        for nutzer, uid in (("n", 1000), ("anna-b", 1234), ("a" * 32, 4294967294), ("n", 0)):
            with self.subTest(nutzer=nutzer, uid=uid), tempfile.TemporaryDirectory() as t:
                o = self.lauf(t, {"nutzer": nutzer, "uid": uid, "heim": "/srv/h/" + nutzer})
                self.assertEqual(o["gespraeche"], f"/var/lib/werkbank/{nutzer}/gespraeche")
                self.assertEqual(o["gespraeche"], o["zustand"] + "/gespraeche")
                self.assertEqual(os.path.dirname(o["gespraeche"]), os.path.dirname(o["einstellungen"]))
                self.assertNotEqual(o["gespraeche"], o["sitzungen"])
                self.assertNotIn(str(uid), o["gespraeche"].split("/")[3:], "not by the uid")
                self.assertEqual(self.ref.laufkonfig({"nutzer": nutzer, "uid": uid, "heim": "/srv/h/" + nutzer})["gespraeche"], o["gespraeche"])

    def test_the_session_folder_lies_outside_every_folder_the_enclosure_must_not_meet(self):
        # the enclosure refuses a state folder inside a protected folder (measured in a fresh VM: exit 5 of the starter)
        with tempfile.TemporaryDirectory() as t:
            o = self.lauf(t, {"nutzer": "n", "uid": 1000, "heim": "/srv/h/n"})
        geschuetzt = [o["vault"], o["protokoll"], o["zustand"], o["laufzeit"], os.path.dirname(o["einstellungen"])]
        geschuetzt += [os.path.dirname(p) for p in o["schluessel"].values()]
        for g in geschuetzt:
            self.assertFalse(o["sitzungen"] == g or o["sitzungen"].startswith(g + "/") or g.startswith(o["sitzungen"] + "/"), (o["sitzungen"], g))

    def test_postinst_asks_the_check_for_every_folder_with_the_home_and_writes_after_the_answers(self):
        lage = {"nutzer": "n", "uid": 1000, "heim": "/srv/beispiel/heim/n",
                "harness": {"pi": {"programm": "/opt/pi/lib/node_modules/pi/cli.js", "node": "/opt/pi/bin/node"}}}
        with tempfile.TemporaryDirectory() as t:
            o = self.lauf(t, lage)
            aufrufe = open(os.path.join(os.path.realpath(t), "pruefer-aufrufe"), encoding="utf-8").read().splitlines()
        self.assertEqual(aufrufe, ["--programmordner|/srv/beispiel/heim/n|/opt/pi/lib/node_modules/pi", "--programmordner|/srv/beispiel/heim/n|/opt/pi/bin"])
        self.assertEqual(o["programmordner"], ["/opt/pi/lib/node_modules/pi", "/opt/pi/bin"])

    REFUSED = {"nutzer": "n", "uid": 1000, "heim": "/srv/beispiel/heim/n",
               "harness": {"pi": {"programm": "/opt/pi/lib/node_modules/pi/cli.js", "node": "/opt/pi/bin/node"}}, "pruefer_verboten": ["/opt/pi/bin"]}

    def test_nothing_at_or_below_usr_is_asked_of_the_check(self):
        # the enclosure binds /usr whole: a node under /usr and a package under /usr give no folder, so the check is never asked about them
        for harness, soll in (({"programm": "/opt/pi/lib/node_modules/pi/cli.js", "node": "/usr/bin/node"}, ["/opt/pi/lib/node_modules/pi"]),
                              ({"programm": "/usr/lib/node_modules/pi/cli.js", "node": "/usr/bin/node"}, [])):
            with tempfile.TemporaryDirectory() as t:
                self.lauf(t, {"nutzer": "n", "uid": 1000, "heim": "/srv/beispiel/heim/n", "harness": {"pi": harness}, "pruefer_verboten": ["/usr/bin", "/usr/lib/node_modules/pi"]})
                pfad = os.path.join(os.path.realpath(t), "pruefer-aufrufe")
                aufrufe = open(pfad, encoding="utf-8").read().splitlines() if os.path.exists(pfad) else []
                self.assertEqual([a.split("|")[2] for a in aufrufe], soll)
                self.assertIsNone(self.zustand)

    def test_a_refused_folder_skips_the_harness_and_postinst_ends_with_0_on_a_fresh_install(self):
        with tempfile.TemporaryDirectory() as t:
            o = self.lauf(t, self.REFUSED)
            # nothing of the harness is entered: no `harness.pi` (so no session of pi starts), no folder, PATH fixed
            self.assertEqual((o["harness"], o["programmordner"], o["path"]), ({}, [], "/usr/local/bin:/usr/bin:/bin"))
            self.assertIn("WEITER", self.stdout)
            self.assertEqual(self.zustand, "pi /opt/pi/bin\n")
            self.assertEqual([z.split(" ", 2)[2] for z in self.journal_zeilen() if "Programmordner abgelehnt" in z], ["werkbank: Programmordner abgelehnt, Code 19, Harness pi"])
            self.assertIn("(Code 19)", self.stderr)
            # the line holds no path and no content
            self.assertNotIn("/opt/pi", "".join(self.journal_zeilen()) + self.stderr)

    def test_a_refused_folder_leaves_the_other_harness_and_the_answer_of_the_firm_in_place(self):
        lage = dict(self.REFUSED, vorher="zugelassen")
        lage["harness"] = dict(lage["harness"], copilot={"programm": "/opt/c/bin/copilot", "node": None})
        with tempfile.TemporaryDirectory() as t:
            o = self.lauf(t, lage)
            self.assertEqual((sorted(o["harness"]), o["programmordner"], o["ca_zulassung"]), (["copilot"], ["/opt/c/bin"], "zugelassen"))
            self.assertEqual(self.zustand, "pi /opt/pi/bin\n")

    def test_the_refusal_goes_away_with_a_configuration_without_a_refused_folder(self):
        with tempfile.TemporaryDirectory() as t:
            self.lauf(t, self.REFUSED)
            self.assertEqual(self.zustand, "pi /opt/pi/bin\n")
            # the same machine, the next configuration: the folder passes now (installed under another prefix); the state file is removed
            gut = dict(self.REFUSED, pruefer_verboten=[])
            o = self.lauf(t, gut)  # same root: the state file of the first run is still there
            self.assertIsNone(self.zustand)
            self.assertEqual(sorted(o["harness"]), ["pi"])
            # a missing check command (skeleton build) keeps the file as it is
            self.lauf(t, self.REFUSED)
            self.lauf(t, self.REFUSED, pruefer_da=False)
            self.assertEqual(self.zustand, "pi /opt/pi/bin\n")

    def test_a_refused_folder_does_not_stop_the_steps_after_it_and_the_hard_codes_stay_hard(self):
        text = open(os.path.join(HIER, PLATTFORM, "postinst"), encoding="utf-8").read()
        region = text[text.index("lk_harness_pruefen() {"):text.index("lk_text() {")]
        # the program folder check has no `fail`, no `exit` and no `return 1` (the installation goes on: step 4b restarts the units after an upgrade)
        for verboten in ("fail ", "exit ", "return 1", "set -e"):
            self.assertNotIn(verboten, region)
        # the codes 11 to 18 stay hard: each still ends the script with `fail <code>` in its own step
        for code in list(range(11, 18)):
            self.assertRegex(text, rf"\bfail {code} ", code)
        self.assertRegex(text, r"so_sicher \"\$DATEN/l\" 0 0 755 18")  # code 18 goes through `fail "$sp_code"` of the session folders (tests of class Sitzungsordner)
        self.assertLess(text.index("lauf_json || log"), text.index("# Step 4b:"))

    def test_a_check_that_fails_or_answers_badly_counts_as_refused_and_a_missing_command_skips_the_check(self):
        lage = {"nutzer": "n", "uid": 1000, "heim": "/srv/beispiel/heim/n", "harness": {"pi": {"programm": "/opt/pi/pi", "node": None}}}
        for ausgang in (2, 64, 70, 127):
            with tempfile.TemporaryDirectory() as t:
                o = self.lauf(t, lage, ausgang=ausgang)  # fail closed: the harness is not entered, postinst ends with 0
                self.assertEqual(o["harness"], {}, ausgang)
                self.assertEqual(self.zustand, "pi /opt/pi\n", ausgang)
        with tempfile.TemporaryDirectory() as t:
            o = self.lauf(t, lage, pruefer_da=False)  # skeleton build: no command, one journal line, the file is written
            self.assertEqual(o["programmordner"], ["/opt/pi"])
            self.assertIn("Programmordner nicht geprueft", open(self.journal, encoding="utf-8").read())
            self.assertIsNone(self.zustand)

    def folder_of(self, t, harness_dateien, heim="/srv/beispiel"):
        """Builds a fake tree below `t` (files and symlinks of `harness_dateien`: {path: None (file) | target (symlink)}), runs the search for `pi` and prints the folders."""
        for pfad, ziel in harness_dateien.items():
            voll = os.path.join(t, pfad.lstrip("/"))
            os.makedirs(os.path.dirname(voll), exist_ok=True)
            if ziel is None:
                with open(voll, "w", encoding="utf-8") as d:
                    d.write("#!/bin/sh\n")
                os.chmod(voll, 0o755)
            else:
                os.symlink(ziel, voll)
        block = self.block.replace('LK_WURZEL=""', f"LK_WURZEL={t}")
        skript = (f'heim={heim}\nLK_PI="" LK_PI_NODE="" LK_COPILOT="" LK_COPILOT_NODE=""\nlk_suche copilot\nlk_suche pi\nlk_programmordner\n'
                  "printf '%s|%s|%s\\n' \"$LK_PI\" \"$LK_PI_NODE\" \"$LK_ORDNER\"\n")
        r = subprocess.run(["sh", "-c", block + skript], capture_output=True, text=True, check=False)
        self.assertEqual(r.returncode, 0, r.stderr)
        return r.stdout.strip()

    def test_the_folder_of_a_user_install_is_the_package_root_never_the_prefix(self):
        cli = "dist/bundle/cli.js"
        for praefix in (".local", ".npm-global"):
            for paket, bin_ziel in (("pi-coding-agent", f"../lib/node_modules/pi-coding-agent/{cli}"),
                                    ("@earendil-works/pi-coding-agent", f"../lib/node_modules/@earendil-works/pi-coding-agent/{cli}")):
                with tempfile.TemporaryDirectory() as t0:
                    t = os.path.realpath(t0)
                    wurzel = f"/srv/beispiel/{praefix}/lib/node_modules/{paket}"
                    aus = self.folder_of(t, {f"{wurzel}/{cli}": None, f"/srv/beispiel/{praefix}/bin/pi": bin_ziel})
                    # the bin folder holds only the link; the real path inside the package folder is entered and the folder is its root
                    self.assertEqual(aus, f"{wurzel}/{cli}||" + f" {wurzel}", (praefix, paket, aus))

    def test_node_in_the_local_bin_folder_gives_that_folder_and_not_the_two_levels_above(self):
        with tempfile.TemporaryDirectory() as t0:
            t = os.path.realpath(t0)
            aus = self.folder_of(t, {"/srv/beispiel/.local/bin/pi": None, "/srv/beispiel/.local/bin/node": None})
            self.assertEqual(aus, "/srv/beispiel/.local/bin/pi|/srv/beispiel/.local/bin/node| /srv/beispiel/.local/bin")
            self.assertNotIn(" /srv/beispiel/.local ", aus + " ")

    def test_the_search_in_a_fake_tree(self):
        with tempfile.TemporaryDirectory() as t0:
            t = os.path.realpath(t0)
            heim = "/srv/beispiel"
            bin_ = os.path.join(t, "srv/beispiel/.nvm/versions/node/v24.1.0/bin")
            lib = os.path.join(t, "srv/beispiel/.nvm/versions/node/v24.1.0/lib/node_modules/pi-coding-agent/dist")
            os.makedirs(bin_)
            os.makedirs(lib)
            for pfad in (os.path.join(bin_, "node"), os.path.join(lib, "cli.js")):
                with open(pfad, "w", encoding="utf-8") as d:
                    d.write("#!/bin/sh\n")
                os.chmod(pfad, 0o755)
            os.symlink("../lib/node_modules/pi-coding-agent/dist/cli.js", os.path.join(bin_, "pi"))
            os.makedirs(os.path.join(t, "etc"), exist_ok=True)
            block = self.block.replace('LK_WURZEL=""', f'LK_WURZEL={t}')
            skript = ('uid=1\nnutzer=wb\nheim=/srv/beispiel\nLK_PI="" LK_PI_NODE="" LK_COPILOT="" LK_COPILOT_NODE=""\n'
                      "lk_suche copilot\nlk_suche pi\nprintf '%s|%s|%s|%s\\n' \"$LK_PI\" \"$LK_PI_NODE\" \"$LK_COPILOT\" \"$LK_COPILOT_NODE\"\n")
            r = subprocess.run(["sh", "-c", block + skript], capture_output=True, text=True, check=False)
            self.assertEqual(r.returncode, 0, r.stderr)
            v = "/srv/beispiel/.nvm/versions/node/v24.1.0"
            self.assertEqual(r.stdout.strip(), f"{v}/lib/node_modules/pi-coding-agent/dist/cli.js|{v}/bin/node||", r.stdout)
        self.assertEqual(heim, "/srv/beispiel")

    def test_the_highest_nvm_version_wins(self):
        # Three versions with `pi`: the order of the glob would take v22.1.0 before v9.0.0 only by chance of the text order; here the
        # numbers decide (v9.0.0 < v22.1.0 < v22.10.0). A folder name that is no version is not taken.
        with tempfile.TemporaryDirectory() as t0:
            t = os.path.realpath(t0)
            for v in ("v9.0.0", "v22.1.0", "v22.10.0", "v99.0.0-rc1", "vlatest"):
                ordner = os.path.join(t, "srv/beispiel/.nvm/versions/node", v, "bin")
                os.makedirs(ordner)
                for name in ("pi", "node"):
                    with open(os.path.join(ordner, name), "w", encoding="utf-8") as d:
                        d.write("#!/bin/sh\n")
                    os.chmod(os.path.join(ordner, name), 0o755)
            block = self.block.replace('LK_WURZEL=""', f'LK_WURZEL={t}')
            skript = 'heim=/srv/beispiel\nLK_PI=""\nlk_suche pi\nprintf "%s" "$LK_PI"\n'
            r = subprocess.run(["sh", "-c", block + skript], capture_output=True, text=True, check=False)
            self.assertEqual(r.returncode, 0, r.stderr)
            self.assertEqual(r.stdout, "/srv/beispiel/.nvm/versions/node/v22.10.0/bin/pi")

    def test_the_lower_nvm_version_is_taken_when_the_higher_has_no_program(self):
        with tempfile.TemporaryDirectory() as t0:
            t = os.path.realpath(t0)
            for v, mit in (("v9.0.0", True), ("v22.1.0", False)):
                ordner = os.path.join(t, "srv/beispiel/.nvm/versions/node", v, "bin")
                os.makedirs(ordner)
                if mit:
                    with open(os.path.join(ordner, "pi"), "w", encoding="utf-8") as d:
                        d.write("#!/bin/sh\n")
                    os.chmod(os.path.join(ordner, "pi"), 0o755)
            block = self.block.replace('LK_WURZEL=""', f'LK_WURZEL={t}')
            skript = 'heim=/srv/beispiel\nLK_PI=""\nlk_suche pi\nprintf "%s" "$LK_PI"\n'
            r = subprocess.run(["sh", "-c", block + skript], capture_output=True, text=True, check=False)
            self.assertEqual(r.stdout, "/srv/beispiel/.nvm/versions/node/v9.0.0/bin/pi")

    def test_a_program_outside_the_allowed_roots_is_not_taken(self):
        with tempfile.TemporaryDirectory() as t0:
            t = os.path.realpath(t0)
            os.makedirs(os.path.join(t, "srv/beispiel/.local/bin"))
            os.makedirs(os.path.join(t, "srv/beispiel/projekt"))
            ziel = os.path.join(t, "srv/beispiel/projekt/pi")
            with open(ziel, "w", encoding="utf-8") as d:
                d.write("#!/bin/sh\n")
            os.chmod(ziel, 0o755)
            os.symlink("../../projekt/pi", os.path.join(t, "srv/beispiel/.local/bin/pi"))
            block = self.block.replace('LK_WURZEL=""', f'LK_WURZEL={t}')
            skript = 'heim=/srv/beispiel\nLK_PI=""\nlk_suche pi\nprintf "[%s]" "$LK_PI"\n'
            r = subprocess.run(["sh", "-c", block + skript], capture_output=True, text=True, check=False)
            self.assertEqual(r.stdout, "[]", r.stdout + r.stderr)

    def test_opencode_is_entered_only_in_the_fixed_version(self):
        """opencode (decision of the orchestrator, 27.11.2026): the real program behind `<prefix>/bin/opencode` must have the sha256 of the fixed version
        (`LK_OPENCODE_SHA256`); any other file is not entered and one fixed journal line without a path says so. The folder is the package root."""
        wurzel = "/srv/beispiel/.npm-global/lib/node_modules/opencode-ai"
        for fest in (False, True):
            with self.subTest(fest=fest), tempfile.TemporaryDirectory() as t0:
                t = os.path.realpath(t0)
                programm = os.path.join(t, wurzel.lstrip("/"), "bin/opencode.exe")
                os.makedirs(os.path.dirname(programm))
                with open(programm, "w", encoding="utf-8") as d:
                    d.write("#!/bin/sh\n")
                os.chmod(programm, 0o755)
                os.makedirs(os.path.join(t, "srv/beispiel/.npm-global/bin"))
                os.symlink("../lib/node_modules/opencode-ai/bin/opencode.exe", os.path.join(t, "srv/beispiel/.npm-global/bin/opencode"))
                block = self.block.replace('LK_WURZEL=""', f'LK_WURZEL={t}')
                # the stand-in for the fixed file: the sum of this fake file is the one of the fixed version (only in the case `fest`)
                stummel = 'lk_summe() { printf "%s\\n" "$LK_OPENCODE_SHA256"; }\n' if fest else ""
                skript = (stummel + 'log() { printf "LOG %s\\n" "$*"; }\nheim=/srv/beispiel\nLK_OPENCODE=""\nLK_PI="" LK_PI_NODE="" LK_COPILOT="" LK_COPILOT_NODE=""\n'
                          'lk_suche opencode\nlk_programmordner\nprintf "[%s][%s]\\n" "$LK_OPENCODE" "$LK_ORDNER"\n')
                r = subprocess.run(["sh", "-c", block + skript], capture_output=True, text=True, check=False)
                self.assertEqual(r.returncode, 0, r.stderr)
                if fest:
                    self.assertEqual(r.stdout.strip(), f"[{wurzel}/bin/opencode.exe][ {wurzel}]", r.stdout)
                else:
                    self.assertEqual(r.stdout.strip().splitlines(), ["LOG werkbank: opencode nicht in der festen Fassung, nicht eingetragen", "[][]"], r.stdout)
                    self.assertNotIn("/srv/", r.stdout.splitlines()[0])
        # the fixed sums are the ones of the program files of opencode-linux-x64 and opencode-linux-x64-baseline 1.19.5 (measured 27.11.2026:
        # sha256 of package/bin/opencode of each tarball; the two files are byte-identical in this version, so the sums are equal)
        self.assertIn("LK_OPENCODE_SHA256=7df4e4136301f16589b0f30bf91a61380fca5f8ef22dd36570f5ebe1d4ec802c\n", self.block)
        self.assertIn("LK_OPENCODE_BASELINE_SHA256=7df4e4136301f16589b0f30bf91a61380fca5f8ef22dd36570f5ebe1d4ec802c\n", self.block)

    def opencode_suche(self, flags, summe):
        """Runs `lk_suche opencode` in a fake root whose /proc/cpuinfo has the line `flags` (None: no file). The two fixed sums are
        replaced by two different fake sums (`fest-avx2`, `fest-baseline`), so that a wrong choice between them shows; the file has the sum `summe`.
        Returns (the entered program or "", the journal lines)."""
        wurzel = "/srv/beispiel/.npm-global/lib/node_modules/opencode-ai"
        with tempfile.TemporaryDirectory() as t0:
            t = os.path.realpath(t0)
            programm = os.path.join(t, wurzel.lstrip("/"), "bin/opencode.exe")
            os.makedirs(os.path.dirname(programm))
            with open(programm, "w", encoding="utf-8") as d:
                d.write("#!/bin/sh\n")
            os.chmod(programm, 0o755)
            os.makedirs(os.path.join(t, "srv/beispiel/.npm-global/bin"))
            os.symlink("../lib/node_modules/opencode-ai/bin/opencode.exe", os.path.join(t, "srv/beispiel/.npm-global/bin/opencode"))
            if flags is not None:
                os.makedirs(os.path.join(t, "proc"))
                with open(os.path.join(t, "proc/cpuinfo"), "w", encoding="utf-8") as d:
                    d.write(f"processor\t: 0\nmodel name\t: Beispiel\nflags\t\t: {flags}\n\nprocessor\t: 1\nflags\t\t: {flags}\n")
            block = self.block.replace('LK_WURZEL=""', f'LK_WURZEL={t}')
            skript = ("LK_OPENCODE_SHA256=fest-avx2\nLK_OPENCODE_BASELINE_SHA256=fest-baseline\n"
                      f'lk_summe() {{ printf "%s\\n" {shlex.quote(summe)}; }}\n'
                      'log() { printf "LOG %s\\n" "$*"; }\nheim=/srv/beispiel\nLK_OPENCODE=""\n'
                      'lk_suche opencode\nprintf "[%s]\\n" "$LK_OPENCODE"\n')
            r = subprocess.run(["sh", "-c", block + skript], capture_output=True, text=True, check=False)
            self.assertEqual(r.returncode, 0, r.stderr)
            zeilen = r.stdout.strip().splitlines()
            self.assertTrue(zeilen[-1].startswith("[") and zeilen[-1].endswith("]"), r.stdout)
            return zeilen[-1][1:-1].replace(wurzel, "<w>"), zeilen[:-1]

    def test_opencode_sum_follows_the_avx2_of_the_cpu(self):
        """opencode, decision of the orchestrator 27.11.2026: with the flag avx2 only the sum of the normal build is entered, without it (or without a readable
        /proc/cpuinfo) only the sum of the baseline build; the other sum, a wrong sum and the sum of the other build are not entered."""
        eingetragen = "<w>/bin/opencode.exe"
        abgelehnt = ["LOG werkbank: opencode nicht in der festen Fassung, nicht eingetragen"]
        mit = "fpu vme sse4_2 avx avx2 bmi2 avx512f"
        ohne = "fpu vme sse4_2 avx avx512f bmi2 xavx2 avx2x"  # avx, avx512f and words that only contain avx2 are no avx2
        for flags, richtig, fremd in ((mit, "fest-avx2", "fest-baseline"), (ohne, "fest-baseline", "fest-avx2"), (None, "fest-baseline", "fest-avx2")):
            with self.subTest(flags=flags):
                self.assertEqual(self.opencode_suche(flags, richtig), (eingetragen, []))
                self.assertEqual(self.opencode_suche(flags, fremd), ("", abgelehnt))
                self.assertEqual(self.opencode_suche(flags, "7df4e4136301f16589b0f30bf91a61380fca5f8ef22dd36570f5ebe1d4ec802d"), ("", abgelehnt))
                self.assertEqual(self.opencode_suche(flags, ""), ("", abgelehnt))
        # the flag counts in any case, as in the postinstall of opencode-ai (regular expression with the flag i)
        self.assertEqual(self.opencode_suche("FPU AVX2 BMI2", "fest-avx2"), (eingetragen, []))
        self.assertEqual(self.opencode_suche("FPU AVX2 BMI2", "fest-baseline"), ("", abgelehnt))
        # the flag at the end of the line counts too
        self.assertEqual(self.opencode_suche("fpu avx avx2", "fest-avx2"), (eingetragen, []))

    def test_a_dirty_value_writes_no_file(self):
        with tempfile.TemporaryDirectory() as t:
            self.assertIsNone(self.lauf(t, {"nutzer": "n", "uid": 1, "heim": "/srv/h/n", "harness": {"pi": {"programm": "/opt/p i/pi", "node": None}}}))

    def test_a_kept_answer_of_the_firm_and_no_other_value(self):
        for vorher, erwartet in (("zugelassen", "zugelassen"), ("abgelehnt", "abgelehnt"), ("ja", "offen")):
            with tempfile.TemporaryDirectory() as t:
                self.assertEqual(self.lauf(t, {"nutzer": "n", "uid": 1, "heim": "/srv/h/n", "vorher": vorher})["ca_zulassung"], erwartet)

    # ---- ca_zulassung: the answer of debconf, the journal line (contract "Zulassung der CA")
    ZEILE = re.compile(r"^-t werkbank-installation werkbank: ca_zulassung (zugelassen|offen|abgelehnt) \(vorher (zugelassen|offen|abgelehnt|keiner|ungueltig)\), "
                       r"Weg (debconf|paket|befehl), uid [0-9]+(, sudo_uid [0-9]+)?, Zeit [0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}Z$")

    def journal_zeilen(self):
        if not os.path.exists(self.journal):
            return []
        with open(self.journal, encoding="utf-8") as d:
            return d.read().splitlines()

    def db_zeilen(self):
        if not os.path.exists(self.db):
            return []
        with open(self.db, encoding="utf-8") as d:
            return d.read().splitlines()

    LAGE = {"nutzer": "n", "uid": 1, "heim": "/srv/h/n"}

    def test_step_2_never_overwrites_the_settings_file_of_the_operator(self):
        # Admin fields (contract "Welche Felder der Admin setzt"): einstellungen.json (the gateway address) is copied once, never over an existing file.
        text = lesen(os.path.join(HIER, PLATTFORM, "postinst"))
        block = text[text.index("nutzerordner() {"):text.index('if [ -n "$nutzer" ]; then\n    nutzerordner ||')]
        with tempfile.TemporaryDirectory() as t:
            t = os.path.realpath(t)
            daten, vorlage, bin_ = os.path.join(t, "daten"), os.path.join(t, "vorlage"), os.path.join(t, "bin")
            os.makedirs(vorlage)
            os.makedirs(bin_)
            with open(os.path.join(vorlage, "erststart.json"), "w", encoding="utf-8") as d:
                d.write('{"gateway":"vorlage"}\n')
            with open(os.path.join(vorlage, "einstellungen.json"), "w", encoding="utf-8") as d:
                d.write('{"gateway":"vorfuehrung"}\n')  # step I copies the first-start profile, never the demo settings
            # stand-ins: `install` without -o/-g (a test is no root) and `chown`
            with open(os.path.join(bin_, "install"), "w", encoding="utf-8") as d:
                d.write('#!/bin/sh\nargs=""\nwhile [ $# -gt 0 ]; do case "$1" in -o|-g) shift 2;; *) args="$args $1"; shift;; esac; done\nexec /usr/bin/install $args\n')
            os.chmod(os.path.join(bin_, "install"), 0o755)
            with open(os.path.join(bin_, "chown"), "w", encoding="utf-8") as d:
                d.write("#!/bin/sh\nexit 0\n")
            os.chmod(os.path.join(bin_, "chown"), 0o755)
            env = {"PATH": bin_ + ":/usr/bin:/bin"}
            kopf = f"DATEN={shlex.quote(daten)}\nVORLAGE={shlex.quote(vorlage)}\nnutzer=n\ngruppe=g\n"
            ziel = os.path.join(daten, "n", "einstellungen.json")
            r = subprocess.run(["sh", "-c", kopf + block + "nutzerordner"], capture_output=True, text=True, check=False, env=env)
            self.assertEqual(r.returncode, 0, r.stderr)
            self.assertEqual(lesen(ziel), '{"gateway":"vorlage"}\n')  # first install: the copy
            with open(ziel, "w", encoding="utf-8") as d:
                d.write('{"gateway":"https://gateway.beispiel"}\n')
            r = subprocess.run(["sh", "-c", kopf + block + "nutzerordner"], capture_output=True, text=True, check=False, env=env)
            self.assertEqual(r.returncode, 0, r.stderr)
            self.assertEqual(lesen(ziel), '{"gateway":"https://gateway.beispiel"}\n')  # update: what the operator set stays

    def test_a_value_rewritten_by_another_tool_is_read_as_json(self):
        # an administrator rewrote lauf.json (json.dumps(indent=1), blanks around the colon, line breaks): the value stays
        for form in ("indent1", "zeilen"):
            for wert in ("zugelassen", "abgelehnt", "offen"):
                with tempfile.TemporaryDirectory() as t:
                    lage = dict(self.LAGE, vorher=wert, vorher_form=form)
                    self.assertEqual(self.lauf(t, lage)["ca_zulassung"], wert, (form, wert))
                    self.assertEqual(self.journal_zeilen(), [], (form, wert, "no change, no line"))

    def test_a_doubled_key_or_a_value_with_a_blank_gives_offen_and_one_line(self):
        for form in ("doppelt", "als-wert", "leerzeichen-im-wert"):
            with tempfile.TemporaryDirectory() as t:
                lage = dict(self.LAGE, vorher="zugelassen", vorher_form=form)
                self.assertEqual(self.lauf(t, lage)["ca_zulassung"], "offen", form)
                zeilen = self.journal_zeilen()
                self.assertEqual(len(zeilen), 1, form)
                self.assertIn("ca_zulassung offen (vorher ungueltig), Weg paket", zeilen[0])

    def test_a_fresh_install_without_an_answer_writes_offen_and_logs_the_first_value(self):
        with tempfile.TemporaryDirectory() as t:
            o = self.lauf(t, dict(self.LAGE), debconf={"seen": False, "antwort": "offen"})
            self.assertEqual(o["ca_zulassung"], "offen")
            zeilen = self.journal_zeilen()
            self.assertEqual(len(zeilen), 1, zeilen)
            self.assertRegex(zeilen[0], self.ZEILE)
            self.assertIn("ca_zulassung offen (vorher keiner), Weg paket,", zeilen[0])
            # the answer shows the written value and stays consumed
            self.assertEqual(self.db_zeilen(), ["SET werkbank/ca_zulassung offen", "FSET werkbank/ca_zulassung seen false"])

    def test_a_waiting_answer_is_written_logged_and_consumed(self):
        with tempfile.TemporaryDirectory() as t:
            o = self.lauf(t, dict(self.LAGE), debconf={"seen": True, "antwort": "zugelassen"})
            self.assertEqual(o["ca_zulassung"], "zugelassen")
            zeilen = self.journal_zeilen()
            self.assertEqual(len(zeilen), 1, zeilen)
            self.assertRegex(zeilen[0], self.ZEILE)
            self.assertIn("ca_zulassung zugelassen (vorher keiner), Weg debconf,", zeilen[0])
            self.assertEqual(self.db_zeilen(), ["SET werkbank/ca_zulassung zugelassen", "FSET werkbank/ca_zulassung seen false"])

    def test_the_line_names_the_old_value(self):
        for vorher, antwort, alt in (("zugelassen", "offen", "zugelassen"), ("offen", "abgelehnt", "offen"), ("abgelehnt", "zugelassen", "abgelehnt"), ("ja", "zugelassen", "ungueltig")):
            with tempfile.TemporaryDirectory() as t:
                o = self.lauf(t, dict(self.LAGE, vorher=vorher), debconf={"seen": True, "antwort": antwort})
                self.assertEqual(o["ca_zulassung"], antwort)
                zeilen = self.journal_zeilen()
                self.assertEqual(len(zeilen), 1, zeilen)
                self.assertRegex(zeilen[0], self.ZEILE)
                self.assertIn(f"ca_zulassung {antwort} (vorher {alt}), Weg debconf,", zeilen[0])

    def test_an_answer_that_is_not_waiting_never_changes_the_value(self):
        # `seen` false: the question was not answered (an upgrade, a `dpkg-reconfigure` without an answer, DEBIAN_FRONTEND=noninteractive)
        for vorher in ("zugelassen", "abgelehnt"):
            with tempfile.TemporaryDirectory() as t:
                o = self.lauf(t, dict(self.LAGE, vorher=vorher), debconf={"seen": False, "antwort": "offen"})
                self.assertEqual(o["ca_zulassung"], vorher)
                self.assertEqual(self.journal_zeilen(), [], "no change, no line")
                self.assertEqual(self.db_zeilen(), [f"SET werkbank/ca_zulassung {vorher}", "FSET werkbank/ca_zulassung seen false"],
                                 "debconf follows the file")

    def test_the_same_answer_as_the_file_changes_nothing_and_writes_no_line(self):
        with tempfile.TemporaryDirectory() as t:
            o = self.lauf(t, dict(self.LAGE, vorher="zugelassen"), debconf={"seen": True, "antwort": "zugelassen"})
            self.assertEqual(o["ca_zulassung"], "zugelassen")
            self.assertEqual(self.journal_zeilen(), [])

    def test_an_answer_outside_the_three_values_is_ignored(self):
        for antwort in ("ja", "", "Zugelassen", "zugelassen offen", "zugelassen\nx"):
            with tempfile.TemporaryDirectory() as t:
                o = self.lauf(t, dict(self.LAGE, vorher="abgelehnt"), debconf={"seen": True, "antwort": antwort})
                self.assertEqual(o["ca_zulassung"], "abgelehnt", repr(antwort))
                self.assertEqual(self.journal_zeilen(), [], repr(antwort))

    def test_without_the_confmodule_the_file_value_stays(self):
        with tempfile.TemporaryDirectory() as t:
            o = self.lauf(t, dict(self.LAGE, vorher="zugelassen"))
            self.assertEqual(o["ca_zulassung"], "zugelassen")
            self.assertEqual(self.db_zeilen(), [])

    def test_when_no_file_is_written_the_answer_stays_and_nothing_is_logged(self):
        with tempfile.TemporaryDirectory() as t:
            lage = dict(self.LAGE, heim="/srv/h/n m")  # no folder form: no file
            self.assertIsNone(self.lauf(t, lage, debconf={"seen": True, "antwort": "zugelassen"}))
            self.assertEqual(self.journal_zeilen(), [])
            self.assertEqual(self.db_zeilen(), [], "the answer is not consumed")

    def test_the_line_holds_no_path_and_no_secret(self):
        with tempfile.TemporaryDirectory() as t:
            self.lauf(t, dict(self.LAGE), debconf={"seen": True, "antwort": "zugelassen"})
            zeile = self.journal_zeilen()[0]
            self.assertNotIn("/", zeile.replace("-t werkbank-installation ", ""))
            self.assertNotIn("schluessel", zeile)


class NodeMindest(unittest.TestCase):
    """The block `node-mindest` of postinst (addendum 10.12.2026, contract paket, "Mindestfassung von Node") against the cases `nodemindest-*`:
    the same lines in the journal and on stderr, exit 0 always. The block runs in a fake tree (NM_WURZEL) with the header file of the case and a
    stand-in of dpkg-query (NM_DPKG); postinst never runs a node, so the test needs none."""

    @classmethod
    def setUpClass(cls):
        text = open(os.path.join(HIER, PLATTFORM, "postinst"), encoding="utf-8").read()
        cls.text = text
        cls.block = text[text.index("# --- node-mindest begin"):text.index("# --- node-mindest end")]
        cls.log = text[text.index("log() {"):text.index("fail() {")]
        cls.faelle = sorted(n for n in os.listdir(os.path.join(RUST, "spec", "paket", "faelle")) if n.startswith("nodemindest-"))

    @staticmethod
    def fall_lesen(name):
        return (json.loads(lesen(os.path.join(RUST, "spec", "paket", "faelle", f"nodemindest-{name}.json"))),
                json.loads(lesen(os.path.join(RUST, "spec", "paket", "erwartet", f"nodemindest-{name}.json")))["zeilen"])

    def lauf(self, fall, block=None):
        with tempfile.TemporaryDirectory() as t0:
            t = os.path.realpath(t0)
            q = shlex.quote
            journal, datei, dpkg = os.path.join(t, "journal"), os.path.join(t, "node-mindest.txt"), os.path.join(t, "dpkg-query")
            if fall["datei"] is not None:
                with open(datei, "w", encoding="utf-8", newline="") as d:
                    d.write(fall["datei"])
            node = fall["node"]
            antwort = None
            eigner = os.getuid()  # stands for root (NM_EIGNER=0) in the fake tree
            if node is not None:
                voll = t + node["pfad"]
                os.makedirs(os.path.dirname(voll), exist_ok=True)
                with open(voll, "w", encoding="utf-8") as d:
                    d.write("#!/bin/sh\necho v99.0.0\n")  # never run: a run would give the line 99
                os.chmod(voll, 0o755)
                kopf = node.get("kopf")
                if kopf is not None:
                    ziel = t + os.path.dirname(os.path.dirname(node["pfad"])) + "/include/node/node_version.h"
                    os.makedirs(os.path.dirname(ziel), exist_ok=True)
                    inhalt = kopf["text"] + ("// " + "x" * 65536 + "\n" if kopf.get("gross") else "")
                    if kopf.get("verweis"):
                        os.makedirs(os.path.join(t, "aussen"))
                        with open(os.path.join(t, "aussen", "node_version.h"), "w", encoding="utf-8") as d:
                            d.write(inhalt)
                        os.symlink(os.path.join(t, "aussen", "node_version.h"), ziel)
                    elif kopf.get("fifo"):
                        os.mkfifo(ziel)  # a read would block the test as it would block postinst
                    else:
                        with open(ziel, "w", encoding="utf-8") as d:
                            d.write(inhalt)
                        os.chmod(ziel, 0o644)
                    # the tree below NM_WURZEL stands for root: own folders 0755 whatever the umask; the case may open one of them
                    o = os.path.dirname(ziel)
                    while o != t:
                        os.chmod(o, 0o755)
                        o = os.path.dirname(o)
                    prefix = t + os.path.dirname(os.path.dirname(node["pfad"]))
                    for wo, bit in (("andere", 0o002), ("gruppe", 0o020)):
                        if kopf.get("schreibbar") == wo:
                            # others: the folder of the file; group: the prefix two levels higher (the walk must reach it)
                            ort = os.path.dirname(ziel) if wo == "andere" else prefix
                            os.chmod(ort, os.stat(ort).st_mode & 0o777 | bit)
                    if kopf.get("eigner") == "nutzer":
                        eigner = os.getuid() + 1  # every file of the tree belongs to someone else than the required owner
                antwort = node.get("dpkg")
            with open(dpkg, "w", encoding="utf-8") as d:
                d.write("#!/bin/sh\n" + f"printf '%s\\n' \"$*\" >> {q(os.path.join(t, 'dpkg-aufrufe'))}\n"
                        + ("exit 1\n" if antwort is None else f"[ \"$*\" = '-W -f=${{Version}} nodejs' ] || exit 2\nprintf '%s' {q(antwort)}\n"))
            os.chmod(dpkg, 0o755)
            b = (block or self.block)
            for alt, neu in (("NODE_MINDEST=/usr/share/werkbank/node-mindest.txt", f"NODE_MINDEST={q(datei)}"), ('NM_WURZEL=""', f"NM_WURZEL={q(t)}"),
                             ("NM_DPKG=dpkg-query", f"NM_DPKG={q(dpkg)}"), ("NM_EIGNER=0", f"NM_EIGNER={eigner}")):
                self.assertEqual(b.count(alt), 1, alt)
                b = b.replace(alt, neu)
            skript = (f"logger() {{ shift 2; printf '%s\\n' \"$*\" >> {q(journal)}; }}\n" + self.log + b
                      + f"LK_PI_NODE={q(node['pfad']) if node is not None else ''}\n" + "node_mindest_pruefen; echo \"rc=$?\"\n")
            r = subprocess.run(["sh", "-c", skript], capture_output=True, text=True, check=False)
            zeilen = open(journal, encoding="utf-8").read().splitlines() if os.path.exists(journal) else []
            self.dpkg_aufrufe = open(os.path.join(t, "dpkg-aufrufe")).read() if os.path.exists(os.path.join(t, "dpkg-aufrufe")) else ""
            return r, zeilen

    def test_every_case_gives_its_lines_in_the_journal_and_on_stderr_and_exit_0(self):
        self.assertGreaterEqual(len(self.faelle), 30)
        for name in self.faelle:
            fall, zeilen_soll = self.fall_lesen(name[len("nodemindest-"):-len(".json")])
            with self.subTest(fall=name):
                r, zeilen = self.lauf(fall)
                self.assertEqual((r.returncode, r.stdout), (0, "rc=0\n"), r.stderr)
                self.assertEqual(zeilen, zeilen_soll)
                self.assertEqual(r.stderr.splitlines(), zeilen_soll)
                if fall["node"] is None or fall["node"]["pfad"] != "/usr/bin/node":
                    self.assertEqual(self.dpkg_aufrufe, "", "dpkg-query only for /usr/bin/node")

    def test_the_real_file_of_the_package_is_valid_and_names_the_three_lines(self):
        fall = {"datei": lesen(os.path.join(HIER, PLATTFORM, "node-mindest.txt")), "node": {"pfad": "/srv/x/.nvm/versions/node/v24.24.0/bin/node"}}
        self.assertEqual(self.lauf(fall)[1], [])
        bau = modul_laden("bau_node_mindest", BAU)
        positiv = bau.positiv_zeilen(lesen(os.path.join(HIER, PLATTFORM, "lieferumfang.txt")))
        self.assertIn(("daten", "usr/share/werkbank/node-mindest.txt", "datei:paket/ubuntu-26.04-x64/node-mindest.txt"), positiv)
        daten = [z for z in lesen(os.path.join(HIER, PLATTFORM, "node-mindest.txt")).split("\n") if z and not z.startswith("#")]
        self.assertEqual(daten, ["22 22.24.0", "24 24.24.0", "26 26.15.0"])

    def test_counter_cases_a_broken_block_is_red(self):
        def rot(name, alt, neu, wie="zeilen"):
            fall, soll = self.fall_lesen(name)
            self.assertEqual(self.block.count(alt), 1, alt)
            r, zeilen = self.lauf(fall, self.block.replace(alt, neu))
            self.assertNotEqual(r.returncode if wie == "rc" else zeilen, 0 if wie == "rc" else soll, name)
        rot("darunter-zahl-nicht-text", 'if [ "$nb" -lt "$mb" ] || { [ "$nb" -eq "$mb" ] && [ "$nc" -lt "$mc" ]; }; then',
            'if expr "$nb.$nc" \\< "$mb.$mc" >/dev/null; then')
        rot("linie-unbekannt", '"werkbank: Node $na.$nb.$nc von pi: Linie $na unbekannt, keine Mindestfassung"',
            '"werkbank: Warnung: Node $na.$nb.$nc von pi: Linie $na unbekannt"')
        rot("datei-zeile-kaputt", 'nicht geprueft"\n        return 0', 'nicht geprueft"\n        exit 1', wie="rc")
        # Under Linux `ls -ldn` shows a link as lrwxrwxrwx, so nm_sicher refuses the link too; the counter-case takes both guards away.
        rot("kopf-verweis", '[ -f "$nk" ] && [ "$(readlink -f "$nk" 2>/dev/null)" = "$nk" ] || return 0\n    nm_sicher "$nk" || return 0',
            '[ -f "$nk" ] || return 0')
        rot("kopf-zu-gross", '[ "$(wc -c <"$nk" 2>/dev/null | tr -d \' \')" -le "$NM_GROESSE" ] 2>/dev/null || return 0', ":")
        rot("kopf-vor-ordner", '    [ -n "$nm_fassung" ] || nm_fassung=$(nm_ordner "$LK_PI_NODE")\n',
            '    nm_fassung=$(nm_ordner "$LK_PI_NODE")\n')
        rot("dpkg-nur-usr-bin", '    [ "$1" = /usr/bin/node ] || return 0\n', "")
        rot("kopf-vorabfassung", '[ "$(nk_wert VERSION_IS_RELEASE)" = 1 ] || return 0', ":")
        rot("kopf-nutzer", '    nm_sicher "$nk" || return 0\n', "")
        rot("kopf-schreibbar-andere", "        case \"${ns_a#* }\" in ?????w*|????????w*) return 1 ;; esac\n", "")
        rot("kopf-schreibbar-gruppe", '        ns=$(dirname "$ns")\n', "        return 0\n")

    def test_postinst_runs_no_node_and_calls_the_check_after_lauf_json(self):
        # decision of the orchestrator, 10.12.2026: no node of the customer runs in postinst, not even as the user through setpriv
        for wort in ("--version", "setpriv", "timeout", '"$LK_PI_NODE" ', "exec", "exit"):
            self.assertNotIn(wort, self.block, wort)
        self.assertEqual(len(re.findall(r"\$\{?LK_PI_NODE", self.block)), 4, "read in four places only: test, prefix, folder, dpkg")
        self.assertNotIn("LK_COPILOT_NODE", self.block, "copilot runs on the runtime of its maker; its node is not checked")
        aufruf = self.text[self.text.index("# --- node-mindest end"):]
        self.assertTrue(aufruf.startswith('# --- node-mindest end\n\nif [ -n "$nutzer" ]; then\n    lauf_json || log "werkbank: lauf.json nicht geschrieben"\n'
                                          '    node_mindest_pruefen || true\nfi\n'), aufruf[:300])


class DienstJson(unittest.TestCase):
    """The block `dienst.json` of postinst (kern.json, bruecke.json) against the reference `referenz.dienstkonfig` (the cases `dienstkonfig-*`)."""

    @classmethod
    def setUpClass(cls):
        sys.path.insert(0, os.path.join(RUST, "spec", "paket"))
        import referenz
        cls.ref = referenz
        text = open(os.path.join(HIER, PLATTFORM, "postinst"), encoding="utf-8").read()
        cls.block = text[text.index("# --- dienst.json begin"):text.index("# --- dienst.json end")]
        LaufJson.setUpClass()

    def schreiben(self, nutzer, uid, vorher_kern=None, vorher_bruecke=None):
        with tempfile.TemporaryDirectory() as t0:
            t = os.path.realpath(t0)
            etc = os.path.join(t, "etc/werkbank")
            os.makedirs(etc)
            for n, text in (("kern.json", vorher_kern), ("bruecke.json", vorher_bruecke)):
                if text is not None:
                    with open(os.path.join(etc, n), "w", encoding="utf-8", newline="") as d:
                        d.write(text)
            journal = os.path.join(t, "journal")
            kopf = (f"logger() {{ printf '%s\\n' \"$*\" >> {shlex.quote(journal)}; }}\n" + LaufJson.log + 'install() { while [ $# -gt 0 ]; do case "$1" in -d) ;; -m) m=$2; shift ;; -o|-g) shift ;; *) l=$1 ;; esac; shift; done; mkdir -p "$l"; chmod "$m" "$l"; }\n'
                    "chown() { :; }\n" f"ETCW={shlex.quote(etc)}\nDATEN=/var/lib/werkbank\nAGENTEN=/var/lib/werkbank-agenten\n")
            werte = f"nutzer={shlex.quote(nutzer)}\nuid={uid}\n"
            r = subprocess.run(["sh", "-c", kopf + self.block + werte + "dk_schreiben kern.json && dk_schreiben bruecke.json"], capture_output=True, text=True, check=False)
            self.assertEqual(r.returncode, 0, r.stderr)
            aus = {}
            for n in ("kern", "bruecke"):
                pfad = os.path.join(etc, n + ".json")
                self.assertEqual(os.stat(pfad).st_mode & 0o7777, 0o644)
                aus[n] = json.loads(lesen(pfad))
            self.assertEqual(sorted(os.listdir(etc)), ["bruecke.json", "kern.json"], "no temporary file stays behind")
            self.journal = []
            if os.path.exists(journal):
                with open(journal, encoding="utf-8") as d:
                    self.journal = [z.removeprefix("-t werkbank-installation ") for z in d.read().splitlines()]
            return aus

    def test_the_files_equal_the_reference(self):
        for nutzer, uid in (("nutzer1", 1000), ("anna-b", 1234), ("n", 4294967294), ("a" * 32, 1000), ("n", 0)):
            with self.subTest(nutzer=nutzer, uid=uid):
                self.assertEqual(self.schreiben(nutzer, uid), self.ref.dienstkonfig({"nutzer": nutzer, "uid": uid}))

    def test_every_case_with_an_old_file_gives_the_reference_and_the_journal_lines(self):
        faelle = os.path.join(RUST, "spec", "paket", "faelle")
        namen = sorted(n for n in os.listdir(faelle) if n.startswith("dienstkonfig-admin-"))
        self.assertGreaterEqual(len(namen), 10)
        for n in namen:
            with open(os.path.join(faelle, n), encoding="utf-8") as d:
                fall = json.load(d)
            with open(os.path.join(RUST, "spec", "paket", "erwartet", n), encoding="utf-8") as d:
                erw = json.load(d)
            o = self.schreiben(fall["nutzer"], fall["uid"], fall.get("vorher_kern"), fall.get("vorher_bruecke"))
            self.assertEqual(o, erw["dateien"], n)
            self.assertEqual(self.journal, erw.get("journal", []), n)

    def test_the_admin_fields_survive_an_update_and_a_new_file_has_the_defaults(self):
        o = self.schreiben("n", 1000, '{"lauf":{"groesse":[200,50]}}', '{"port":8765}')
        self.assertEqual((o["kern"]["lauf"]["groesse"], o["bruecke"]["port"]), ([200, 50], 8765))
        # the second run reads what the first wrote: the values stay through any number of updates
        o = self.schreiben("n", 1000)
        self.assertEqual((o["kern"]["lauf"]["groesse"], o["bruecke"]["port"]), ([120, 40], 0))
        self.assertEqual(self.journal, [])

    def test_the_two_files_agree_and_the_socket_path_is_short(self):
        o = self.schreiben("nutzer1", 4294967294)
        socket = o["kern"]["socket"]["ordner"] + "/" + o["kern"]["socket"]["name"]
        self.assertEqual(o["bruecke"]["dienst"]["socket"], socket)
        self.assertLessEqual(len(socket), 100)
        self.assertEqual(o["kern"]["deflate"], o["bruecke"]["deflate"])
        self.assertEqual(os.path.dirname(o["bruecke"]["token_datei"]), o["kern"]["socket"]["ordner"])
        self.assertEqual(os.path.dirname(o["bruecke"]["port_datei"]), o["kern"]["socket"]["ordner"])

    def test_kern_json_carries_the_local_way_of_the_app_window(self):
        """Local way of the app window, case 1 (contract dienst, DI-L11 point 1; Entscheid des Orchestrators, 16.12.2026): kern.json carries exactly
        `lokal` = {"kanal": "fenster"} on the top level, for every user; the socket `<kanal>.sock` is not `socket.name`."""
        for nutzer, uid in (("nutzer1", 1000), ("anna-b", 1234), ("n", 4294967294), ("a" * 32, 1000), ("n", 0)):
            with self.subTest(nutzer=nutzer, uid=uid):
                kern = self.schreiben(nutzer, uid)["kern"]
                self.assertEqual(kern["lokal"], {"kanal": "fenster"})
                self.assertEqual(kern["lokal"], self.ref.dienstkonfig({"nutzer": nutzer, "uid": uid})["kern"]["lokal"])
                self.assertRegex(kern["lokal"]["kanal"], self.ref.LOKAL_KANAL_FORM)
                self.assertNotEqual(kern["lokal"]["kanal"] + ".sock", kern["socket"]["name"])
                self.assertNotIn("lokal", kern["lauf"], "the key of the model path in lauf.json is another key")
        # counter checks: a block without the line, or with the name of the socket of the service, differs from the reference
        zeile = """    printf '"lokal":{"kanal":"fenster"},'\n"""
        self.assertEqual(self.block.count(zeile), 1)
        soll = self.ref.dienstkonfig({"nutzer": "nutzer1", "uid": 1000})
        for falsch in ("", zeile.replace("fenster", "dienst")):
            with self.subTest(falsch=falsch):
                self.block = DienstJson.block.replace(zeile, falsch)
                try:
                    o = self.schreiben("nutzer1", 1000)
                finally:
                    del self.block
                self.assertNotEqual(o, soll)
                if falsch:
                    self.assertEqual(o["kern"]["lokal"]["kanal"] + ".sock", o["kern"]["socket"]["name"], "the counter check reaches the rule of pruefen.py")

    def test_the_socket_of_the_local_way_is_short_for_the_largest_uid(self):
        """Local way of the app window, case 2: `<socket.ordner>/fenster.sock` has 42 bytes for the uid 4294967294 (limit 100, DI-L11 point 1)."""
        kern = self.schreiben("n", 4294967294)["kern"]
        pfad = kern["socket"]["ordner"] + "/" + kern["lokal"]["kanal"] + ".sock"
        self.assertEqual(pfad, "/run/user/4294967294/werkbank/fenster.sock")
        self.assertEqual(len(pfad), 42)
        self.assertEqual(len(pfad), self.ref.dienstkonfig_lokal_laenge(4294967294))
        self.assertLessEqual(len(pfad), self.ref.SOCKET_PFAD_MAX)
        # counter check: a folder of 88 bytes before fenster.sock passes the limit
        self.assertGreater(len("/" + "o" * 87 + "/fenster.sock"), self.ref.SOCKET_PFAD_MAX)

    def test_step_3a_writes_the_local_way_again_through_the_same_text(self):
        """Local way of the app window, case 3: step 2b and step 3a both write kern.json through `dk_kern_text`, which holds the key once."""
        anfang = self.block.index("dk_kern_text() {")
        ende = self.block.index("\n}\n", anfang)
        self.assertIn('"lokal":{"kanal":"fenster"}', self.block[anfang:ende])
        self.assertEqual(self.block.count('"lokal":'), 1)
        self.assertEqual(self.block.count("dk_schreiben kern.json"), 2)

    def test_without_a_user_or_a_number_there_is_no_file_and_no_local_way(self):
        """Local way of the app window, case 4: `dienst_json` writes nothing for a user without a number (the reference gives None)."""
        with tempfile.TemporaryDirectory() as t0:
            etc = os.path.join(os.path.realpath(t0), "etc/werkbank")
            os.makedirs(etc)
            kopf = (LaufJson.log + "chown() { :; }\n" f"ETCW={shlex.quote(etc)}\nDATEN=/var/lib/werkbank\n")
            r = subprocess.run(["sh", "-c", kopf + self.block + "nutzer=wb-kein-konto-l11\ndienst_json"], capture_output=True, text=True, check=False)
            self.assertEqual(r.returncode, 0, r.stderr)
            self.assertEqual(os.listdir(etc), [])
        self.assertIsNone(self.ref.dienstkonfig({"nutzer": "", "uid": 1000}))
        self.assertIsNone(self.ref.dienstkonfig({"nutzer": "n", "uid": None}))

    def test_the_local_way_is_no_admin_field(self):
        """Local way of the app window, case 5: an administrator's own `lokal` in an old kern.json is replaced by the fixed value at the next installation."""
        for alt in ('{"lokal":{"kanal":"x"}}', '{"lokal":{"kanal":"dienst"},"lauf":{"groesse":[200,50]}}', '{"lokal":null}'):
            with self.subTest(alt=alt):
                kern = self.schreiben("n", 1000, alt)["kern"]
                self.assertEqual(kern["lokal"], {"kanal": "fenster"})
        self.assertEqual(self.schreiben("n", 1000, '{"lokal":{"kanal":"x"},"lauf":{"groesse":[200,50]}}')["kern"]["lauf"]["groesse"], [200, 50],
                         "the admin field next to it keeps its value")

    def test_the_environment_of_the_sessions_is_term_only_and_holds_no_tls_variable(self):
        env = self.schreiben("nutzer1", 1000)["kern"]["lauf"]["env"]
        self.assertEqual(env, {"TERM": "xterm-256color"})

    def test_the_core_service_hands_out_no_id_of_an_existing_session_folder(self):
        """kern.json `lauf.sitzungen` is exactly `sitzungen` of lauf.json (both written by the real blocks of postinst), for several users."""
        LaufJson.setUpClass()
        lauf = LaufJson("lauf")
        for nutzer, uid in (("nutzer1", 1000), ("anna-b", 1234), ("n", 4294967294)):
            with self.subTest(nutzer=nutzer, uid=uid), tempfile.TemporaryDirectory() as t:
                gelesen = lauf.lauf(t, {"nutzer": nutzer, "uid": uid, "heim": "/srv/beispiel/heim/" + nutzer})
                kern = self.schreiben(nutzer, uid)["kern"]["lauf"]
                self.assertIn("sitzungen", kern, "a missing field is an error of the package")
                self.assertEqual(kern["sitzungen"], gelesen["sitzungen"])
                self.assertEqual(kern["sitzungen"], f"/var/lib/werkbank/s/{uid}")

    def test_the_marker_fields_of_kern_json_follow_the_uid_of_the_user(self):
        """`lauf.marker_datei` lies under /run/user/<uid> of the same user, `lauf.marker_ordner` is /var/lib/werkbank/z/<uid> (a missing field is an error of the package)."""
        for nutzer, uid in (("nutzer1", 1000), ("anna-b", 1234), ("n", 4294967294)):
            with self.subTest(nutzer=nutzer, uid=uid):
                kern = self.schreiben(nutzer, uid)["kern"]["lauf"]
                self.assertIn("marker_datei", kern)
                self.assertIn("marker_ordner", kern)
                self.assertEqual(kern["marker_datei"], f"/run/user/{uid}/werkbank-probelauf/marker.json")
                self.assertEqual(kern["marker_ordner"], f"/var/lib/werkbank/z/{uid}")
                self.assertTrue(kern["marker_datei"].startswith(f"/run/user/{uid}/"))
                self.assertEqual(kern["marker_ordner"], kern["sitzungen"].replace("/s/", "/z/"))

    def test_the_core_service_gets_the_folder_of_the_target_lists(self):
        """kern.json `lauf.ziellisten` is `<zustand>/sitzungen` of lauf.json, the folder werkbank-lauf writes the target list to; not `lauf.sitzungen`."""
        LaufJson.setUpClass()
        lauf = LaufJson("lauf")
        for nutzer, uid in (("anna", 1000), ("b-c_d", 77), ("a" * 32, 4294967294)):
            with self.subTest(nutzer=nutzer, uid=uid), tempfile.TemporaryDirectory() as t:
                gelesen = lauf.lauf(t, {"nutzer": nutzer, "uid": uid, "heim": "/srv/beispiel/heim/" + nutzer})
                kern = self.schreiben(nutzer, uid)["kern"]["lauf"]
                self.assertEqual(kern["ziellisten"], gelesen["zustand"] + "/sitzungen")
                self.assertEqual(kern["ziellisten"], f"/var/lib/werkbank/{nutzer}/sitzungen")
                self.assertEqual(kern["laufzeit"], gelesen["laufzeit"])
                self.assertEqual(kern["laufzeit"], f"/var/lib/werkbank/l/{uid}")
                self.assertNotEqual(kern["ziellisten"], kern["sitzungen"])
                self.assertEqual(sorted(kern), ["agenten", "bestand", "einstellungen", "env", "firmenvorgabe", "gespraeche", "groesse", "laufzeit", "marker_datei", "marker_ordner",
                                                "programm", "protokoll", "sitzungen", "vorgabe_helfer", "ziellisten"])

    def test_kern_json_carries_the_file_of_the_session_list_by_the_name_of_the_user(self):
        """`lauf.bestand` of kern.json is $DATEN/<nutzer>/dienst/bestand.json (by the name like `lauf.einstellungen`, not by the uid), for every user, also after an update of an old file."""
        for nutzer, uid in (("nutzer1", 1000), ("anna-b", 1234), ("n", 4294967294), ("a" * 32, 1000), ("n", 0)):
            with self.subTest(nutzer=nutzer, uid=uid):
                kern = self.schreiben(nutzer, uid)["kern"]["lauf"]
                self.assertEqual(kern["bestand"], f"/var/lib/werkbank/{nutzer}/dienst/bestand.json")
                self.assertEqual(os.path.dirname(kern["bestand"]), kern["einstellungen"].rsplit("/", 1)[0] + "/dienst")
                self.assertEqual(self.ref.dienstkonfig({"nutzer": nutzer, "uid": uid})["kern"]["lauf"]["bestand"], kern["bestand"])
        kern = self.schreiben("n", 1000, '{"lauf":{"groesse":[200,50]}}')["kern"]["lauf"]
        self.assertEqual(kern["bestand"], "/var/lib/werkbank/n/dienst/bestand.json", "an update replaces an old file that lacks the key")

    def test_kern_json_and_lauf_json_carry_the_same_place_for_the_conversations(self):
        """`lauf.gespraeche` of kern.json is exactly `gespraeche` of lauf.json (both written by the real blocks of postinst), by the name of the user, also after an update of an old file."""
        LaufJson.setUpClass()
        lauf = LaufJson("lauf")
        for nutzer, uid in (("nutzer1", 1000), ("anna-b", 1234), ("n", 4294967294), ("a" * 32, 1000), ("n", 0)):
            with self.subTest(nutzer=nutzer, uid=uid), tempfile.TemporaryDirectory() as t:
                gelesen = lauf.lauf(t, {"nutzer": nutzer, "uid": uid, "heim": "/srv/beispiel/heim/" + nutzer})
                kern = self.schreiben(nutzer, uid)["kern"]["lauf"]
                self.assertIn("gespraeche", kern, "a missing field is an error of the package")
                self.assertEqual(kern["gespraeche"], gelesen["gespraeche"])
                self.assertEqual(kern["gespraeche"], f"/var/lib/werkbank/{nutzer}/gespraeche")
                self.assertEqual(kern["gespraeche"], gelesen["zustand"] + "/gespraeche")
                self.assertNotIn(kern["gespraeche"], (kern["sitzungen"], kern["ziellisten"], kern["laufzeit"], kern["bestand"]))
                self.assertEqual(self.ref.dienstkonfig({"nutzer": nutzer, "uid": uid})["kern"]["lauf"]["gespraeche"], kern["gespraeche"])
        kern = self.schreiben("n", 1000, '{"lauf":{"groesse":[200,50]}}')["kern"]["lauf"]
        self.assertEqual(kern["gespraeche"], "/var/lib/werkbank/n/gespraeche", "an update replaces an old file that lacks the key")

    def test_kern_json_carries_the_folder_of_the_agents_outside_the_data_area_by_the_name_of_the_user(self):
        """`lauf.agenten` of kern.json is /var/lib/werkbank-agenten/<nutzer> (by the name, not by the uid): outside $DATEN (the enclosure protects it) and overlapping no other place of kern.json; also after an update of an old file."""
        for nutzer, uid in (("nutzer1", 1000), ("anna-b", 1234), ("n", 4294967294), ("a" * 32, 1000), ("n", 0)):
            with self.subTest(nutzer=nutzer, uid=uid):
                kern = self.schreiben(nutzer, uid)["kern"]["lauf"]
                self.assertEqual(kern["agenten"], f"/var/lib/werkbank-agenten/{nutzer}")
                self.assertEqual(self.ref.dienstkonfig({"nutzer": nutzer, "uid": uid})["kern"]["lauf"]["agenten"], kern["agenten"])
                self.assertFalse((kern["agenten"] + "/").startswith("/var/lib/werkbank/"), "not below the protected data area")
                self.assertNotIn(str(uid), kern["agenten"].split("/")[3:], "not by the uid")
                for schluessel in ("einstellungen", "sitzungen", "ziellisten", "laufzeit", "bestand", "gespraeche", "marker_ordner"):
                    self.assertNotEqual(kern["agenten"], kern[schluessel])
                    self.assertFalse((kern[schluessel] + "/").startswith(kern["agenten"] + "/") or (kern["agenten"] + "/").startswith(kern[schluessel] + "/"), schluessel)
        kern = self.schreiben("n", 1000, '{"lauf":{"groesse":[200,50]}}')["kern"]["lauf"]
        self.assertEqual(kern["agenten"], "/var/lib/werkbank-agenten/n", "an update replaces an old file that lacks the key")

    def test_kern_json_carries_the_company_default_its_write_helper_and_the_chain(self):
        """`lauf.firmenvorgabe`, `lauf.vorgabe_helfer` (contract dienst, DI-E1 point 2) and `lauf.protokoll` (DI-P3 point 6): the file is the one of step 2e and of
        the decision point, the socket is the one of the system unit, the folder is exactly `protokoll` of lauf.json, which step 2 makes for the user with 0700."""
        LaufJson.setUpClass()
        lauf = LaufJson("lauf")
        postinst = lesen(os.path.join(HIER, PLATTFORM, "postinst"))
        ordner = re.search(r"^VG_ORDNER=(\S+)$", postinst, re.M).group(1)
        socket = re.search(r"^ListenStream=(\S+)$", lesen(os.path.join(HIER, PLATTFORM, "werkbank-vorgabe.socket")), re.M).group(1)
        self.assertIn('install -d -m 0700 -o "$nutzer" -g "$gruppe" "$o/protokoll"', postinst)
        for nutzer, uid in (("nutzer1", 1000), ("anna-b", 1234), ("n", 4294967294), ("a" * 32, 1000), ("n", 0)):
            with self.subTest(nutzer=nutzer, uid=uid), tempfile.TemporaryDirectory() as t:
                gelesen = lauf.lauf(t, {"nutzer": nutzer, "uid": uid, "heim": "/srv/beispiel/heim/" + nutzer})
                kern = self.schreiben(nutzer, uid)["kern"]["lauf"]
                self.assertEqual(kern.get("firmenvorgabe"), "/etc/werkbank/vorgabe/firmenvorgabe.json")
                self.assertEqual(kern["firmenvorgabe"], ordner + "/firmenvorgabe.json")
                self.assertEqual(kern["firmenvorgabe"], self.ref.stelle_konfig(nutzer, uid, "/srv/beispiel/heim")["firmenvorgabe"])
                self.assertEqual(kern.get("vorgabe_helfer"), "/run/werkbank-vorgabe/vorgabe.sock")
                self.assertEqual(kern["vorgabe_helfer"], socket)
                self.assertEqual(kern.get("protokoll"), gelesen["protokoll"])
                self.assertEqual(kern["protokoll"], f"/var/lib/werkbank/{nutzer}/protokoll")

    def test_an_update_adds_the_three_keys_to_an_old_kern_json_and_keeps_the_admin_field(self):
        """An old kern.json without the three keys (an earlier package) gets them at the next installation; `lauf.groesse` of the administrator stays, and there is no
        journal line. The three keys are no admin fields: another value in the old file is replaced by the fixed one."""
        soll = {"firmenvorgabe": "/etc/werkbank/vorgabe/firmenvorgabe.json", "vorgabe_helfer": "/run/werkbank-vorgabe/vorgabe.sock",
                "protokoll": "/var/lib/werkbank/n/protokoll"}
        neu = self.schreiben("n", 1000)["kern"]
        frueher = json.loads(json.dumps(neu))
        for k in soll:
            frueher["lauf"].pop(k, None)
        frueher["lauf"]["groesse"] = [200, 50]
        fremd = json.loads(json.dumps(frueher))
        fremd["lauf"].update(firmenvorgabe="/x/f.json", vorgabe_helfer="/x/v.sock", protokoll="/x/p")
        for name, alt in (("without the keys", frueher), ("with other values", fremd)):
            with self.subTest(name):
                kern = self.schreiben("n", 1000, json.dumps(alt))["kern"]
                self.assertEqual({k: kern["lauf"].get(k) for k in soll}, soll)
                self.assertEqual(kern["lauf"]["groesse"], [200, 50])
                self.assertEqual(self.journal, [])
                kern["lauf"]["groesse"] = neu["lauf"]["groesse"]
                self.assertEqual(kern, neu, "nothing else differs from a fresh installation")

    def test_the_units_and_the_list(self):
        kern = lesen(os.path.join(HIER, PLATTFORM, "werkbank-kern.service"))
        bruecke = lesen(os.path.join(HIER, PLATTFORM, "werkbank-bruecke.service"))
        for zeile in ("ExecStart=/usr/lib/werkbank/werkbank-kern /etc/werkbank/kern.json", "RuntimeDirectory=werkbank", "RuntimeDirectoryMode=0700",
                      "Type=notify", "NotifyAccess=main", "TimeoutStartSec=10", "Restart=on-failure", "RestartSec=2",
                      "StartLimitIntervalSec=60", "StartLimitBurst=3", "Upholds=werkbank-bruecke.service"):
            self.assertIn(zeile + "\n", kern)
        # the bridge itself carries no Upholds; the pair belongs to the core unit only
        self.assertNotIn("Upholds", bruecke)
        self.assertEqual([z for z in kern.split("\n") if z.startswith("Upholds=")], ["Upholds=werkbank-bruecke.service"])
        self.assertIn(("Upholds", "werkbank-bruecke.service"), self.ref.KERN_EINHEIT_NEUSTART)
        self.assertNotIn(("Upholds", "werkbank-bruecke.service"), self.ref.BRUECKE_EINHEIT_NEUSTART)
        # the core reports READY=1 after the bind of dienst.sock (decision of the orchestrator, 28.11.2026): exactly one Type, never simple
        self.assertEqual([z for z in kern.split("\n") if z.startswith("Type=")], ["Type=notify"])
        # the core unit carries no NoNewPrivileges and no option that implies it (the starter's profile change to bwrap would be refused)
        self.assertEqual(self.ref.kern_einheit_code({"text": kern}), None)
        for schluessel in self.ref.KERN_EINHEIT_NNP_SCHLUESSEL:
            self.assertNotIn(schluessel, [z.split("=")[0] for z in kern.split("\n")])
        for verboten in ("PrivateTmp", "RestrictAddressFamilies"):
            self.assertNotIn(verboten, [z.split("=")[0] for z in kern.split("\n")])
        self.assertEqual(self.ref.kern_einheit_code({"text": bruecke, "einheit": "bruecke"}), None)
        for zeile in ("ExecStart=/usr/lib/werkbank/werkbank-bruecke /etc/werkbank/bruecke.json", "BindsTo=werkbank-kern.service", "After=werkbank-kern.service",
                      "PartOf=werkbank-kern.service", "Restart=on-failure", "RestartSec=2", "StartLimitIntervalSec=60", "StartLimitBurst=3",
                      "NoNewPrivileges=yes", "RestrictAddressFamilies=AF_INET AF_UNIX"):
            self.assertIn(zeile + "\n", bruecke)
        self.assertNotIn("RuntimeDirectory", [z.split("=")[0] for z in bruecke.split("\n")])
        liste = lesen(os.path.join(HIER, PLATTFORM, "lieferumfang.txt"))
        self.assertIn("dienst usr/lib/werkbank/werkbank-kern bin:dienst:wb-dienst\n", liste)
        self.assertIn("dienst usr/lib/werkbank/werkbank-bruecke bin:bruecke:wb-bruecke\n", liste)
        # the model path is no unit of the package (the runner starts it for each session)
        self.assertNotIn("werkbank-modellweg.service", liste)
        self.assertFalse(os.path.exists(os.path.join(HIER, PLATTFORM, "werkbank-modellweg.service")))
        for skript in ("postinst", "prerm"):
            text = lesen(os.path.join(HIER, PLATTFORM, skript))
            for zeile in text.split("\n"):
                if zeile.startswith("EINHEITEN="):
                    self.assertNotIn("modellweg", zeile)
        self.assertIn('EINHEITEN="werkbank-stelle.service werkbank-kern.service werkbank-bruecke.service wb-halter.service"', lesen(os.path.join(HIER, PLATTFORM, "postinst")))
        self.assertIn("for e in wb-halter.service werkbank-bruecke.service werkbank-kern.service werkbank-stelle.service; do", lesen(os.path.join(HIER, PLATTFORM, "prerm")))

    def test_reconfigure_leaves_the_units_running_and_upgrade_restarts_them_with_try_restart(self):
        prerm = lesen(os.path.join(HIER, PLATTFORM, "prerm"))
        postinst = lesen(os.path.join(HIER, PLATTFORM, "postinst"))
        # dpkg-reconfigure runs `prerm upgrade` with DEBCONF_RECONFIGURE=1 (measured): it must stop nothing
        weiche = 'if [ "$1" = upgrade ] && [ "${DEBCONF_RECONFIGURE:-}" = 1 ]; then\n    exit 0\nfi'
        self.assertIn(weiche, prerm)
        self.assertLess(prerm.index(weiche), prerm.index("stop \"$e\""))
        # decision of the orchestrator, 28.11.2026: prerm stops on remove and deconfigure only and writes no note; postinst restarts
        self.assertIn('if [ "$1" != upgrade ] && command -v systemctl', prerm)
        self.assertNotIn("/run/werkbank-paket-neustart", prerm)
        self.assertNotIn("${SUDO_USER", "\n".join(z for z in prerm.split("\n") if not z.lstrip().startswith("#")))
        self.assertIn("# Step 4b:", postinst)
        self.assertLess(postinst.index("# Step 4a:"), postinst.index("# Step 4b:"))
        self.assertLess(postinst.index("# Step 4b:"), postinst.index("# Step 5:"))
        block = _block("postinst", "neustart")
        self.assertIn('systemctl --user --machine="$n@" --no-block "$art" $liste', block)
        self.assertIn("art=try-restart", block)
        self.assertIn('rm -f "$NEUSTART"', block)
        # postinst itself never stops a unit of the core service or the bridge
        for zeile in postinst.split("\n"):
            if " stop " in zeile and not zeile.lstrip().startswith("#"):
                self.assertIn("modellweg", zeile)
        # the list of the users is the same block in both scripts
        self.assertEqual(_block("prerm", "nutzerliste"), _block("postinst", "nutzerliste"))

    def test_postinst_removes_the_unit_of_the_earlier_package(self):
        text = lesen(os.path.join(HIER, PLATTFORM, "postinst"))
        for teil in ("systemctl --global disable werkbank-modellweg.service", "stop werkbank-modellweg.service",
                     "reset-failed werkbank-modellweg.service", "/etc/systemd/user/default.target.wants/werkbank-modellweg.service"):
            self.assertIn(teil, text)
        # postrm keeps the old name in its list, so that remove and purge leave no trace of an earlier unit
        self.assertIn("werkbank-modellweg.service", lesen(os.path.join(HIER, PLATTFORM, "postrm")))


FREMD_UID = 4242


class Sitzungsordner(unittest.TestCase):
    """The block `sitzungsordner` of postinst: the folders s/<uid>, l/<uid> and z/<uid>, fail closed with the fixed codes 17 and 18.
    The user is 4242 (`id` is stubbed), so a wrong variable (a root uid 0 leaking into the user folders) shows as a wrong path."""

    FREMD = 4242

    @classmethod
    def setUpClass(cls):
        text = open(os.path.join(HIER, PLATTFORM, "postinst"), encoding="utf-8").read()
        cls.block = text[text.index("# --- sitzungsordner begin"):text.index("# --- sitzungsordner end")]

    def lauf(self, daten, stat=None):
        """Runs the block against `daten`. `install` ignores the owner; `so_stat` answers the owner the block expects (0:0 for s and l,
        4242:4242 below) and the real mode, or `stat` as a fixed text. Returns (rc, stderr)."""
        u = self.FREMD
        kopf = (
            'fail() { echo "F $1" >&2; exit "$1"; }\n'
            f"DATEN={shlex.quote(daten)}\nnutzer=n\n"
            f"id() {{ case \"$1\" in -u) echo {u} ;; -g) echo {u} ;; esac; }}\n"
        )
        if stat:
            so = f'so_stat() {{ echo "{stat}"; }}\n'
        else:
            code = ('import os,sys;p=sys.argv[1];m=os.stat(p).st_mode&0o7777;'
                    f'o="0:0" if os.path.basename(p) in ("s","l","z") else "{u}:{u}";print(o+":%o"%m)')
            so = f"so_stat() {{ python3 -I -c '{code}' \"$1\"; }}\n"
        stub = ('install() { while [ $# -gt 0 ]; do case "$1" in -d) ;; -m) m=$2; shift ;; -o|-g) shift ;; *) l=$1 ;; esac; shift; done; '
                '[ -e "$l" ] || { mkdir "$l" && chmod "$m" "$l"; }; }\n')
        r = subprocess.run(["sh", "-c", kopf + self.block + stub + so + "sitzungsordner"], capture_output=True, text=True, check=False)
        return r.returncode, r.stderr

    def modi(self, daten):
        u = str(self.FREMD)
        return [oct(os.stat(os.path.join(daten, *p)).st_mode & 0o7777) for p in (("s",), ("s", u), ("l",), ("l", u), ("z",), ("z", u))]

    def test_fresh_install_creates_the_six_folders_for_the_user_not_for_root(self):
        with tempfile.TemporaryDirectory() as t:
            d = os.path.join(os.path.realpath(t), "werkbank")
            os.mkdir(d)
            self.assertEqual(self.lauf(d), (0, ""))
            self.assertEqual(self.modi(d), ["0o755", "0o700", "0o755", "0o700", "0o755", "0o700"])
            self.assertEqual(sorted(os.listdir(os.path.join(d, "s"))), [str(self.FREMD)], "no folder for uid 0")
            self.assertEqual(sorted(os.listdir(os.path.join(d, "l"))), [str(self.FREMD)], "no folder for uid 0")
            self.assertEqual(sorted(os.listdir(os.path.join(d, "z"))), [str(self.FREMD)], "no folder for uid 0")
            self.assertEqual(self.lauf(d)[0], 0, "a second run changes nothing and passes")

    def test_a_symlink_for_the_session_folder_stops_with_17_and_is_not_followed(self):
        with tempfile.TemporaryDirectory() as t:
            t = os.path.realpath(t)
            d, ziel = os.path.join(t, "werkbank"), os.path.join(t, "ziel")
            os.makedirs(os.path.join(d, "s"))
            os.mkdir(ziel)
            os.symlink(ziel, os.path.join(d, "s", str(self.FREMD)))
            self.assertEqual(self.lauf(d)[0], 17)
            self.assertEqual(os.listdir(ziel), [])

    def test_a_symlink_for_s_itself_stops_with_17(self):
        with tempfile.TemporaryDirectory() as t:
            t = os.path.realpath(t)
            d, ziel = os.path.join(t, "werkbank"), os.path.join(t, "ziel")
            os.makedirs(d)
            os.mkdir(ziel)
            os.symlink(ziel, os.path.join(d, "s"))
            self.assertEqual(self.lauf(d)[0], 17)
            self.assertEqual(os.listdir(ziel), [])

    def test_a_symlink_for_the_socket_folder_stops_with_18(self):
        with tempfile.TemporaryDirectory() as t:
            t = os.path.realpath(t)
            d, ziel = os.path.join(t, "werkbank"), os.path.join(t, "ziel")
            os.makedirs(os.path.join(d, "l"))
            os.mkdir(ziel)
            os.symlink(ziel, os.path.join(d, "l", str(self.FREMD)))
            self.assertEqual(self.lauf(d)[0], 18)
            self.assertEqual(os.listdir(ziel), [])

    def test_a_symlink_for_the_count_folder_stops_with_17_and_is_not_followed(self):
        for unter in (None, str(FREMD_UID)):
            with tempfile.TemporaryDirectory() as t:
                t = os.path.realpath(t)
                d, ziel = os.path.join(t, "werkbank"), os.path.join(t, "ziel")
                os.makedirs(os.path.join(d, "z") if unter else d)
                os.mkdir(ziel)
                os.symlink(ziel, os.path.join(d, "z", unter) if unter else os.path.join(d, "z"))
                self.assertEqual(self.lauf(d)[0], 17, unter)
                self.assertEqual(os.listdir(ziel), [])

    def test_a_wrong_mode_or_kind_of_the_count_folder_stops_with_17(self):
        with tempfile.TemporaryDirectory() as t:
            d = os.path.join(os.path.realpath(t), "werkbank")
            os.makedirs(os.path.join(d, "z", str(FREMD_UID)))
            os.chmod(os.path.join(d, "z"), 0o755)
            os.chmod(os.path.join(d, "z", str(FREMD_UID)), 0o755)
            self.assertEqual(self.lauf(d)[0], 17)
        with tempfile.TemporaryDirectory() as t:
            d = os.path.join(os.path.realpath(t), "werkbank")
            os.makedirs(os.path.join(d, "z"))
            os.chmod(os.path.join(d, "z"), 0o755)
            open(os.path.join(d, "z", str(FREMD_UID)), "w").close()
            self.assertEqual(self.lauf(d)[0], 17)

    def test_a_symlink_for_the_data_folder_stops_with_17(self):
        with tempfile.TemporaryDirectory() as t:
            t = os.path.realpath(t)
            ziel, d = os.path.join(t, "ziel"), os.path.join(t, "werkbank")
            os.mkdir(ziel)
            os.symlink(ziel, d)
            self.assertEqual(self.lauf(d)[0], 17)
            self.assertEqual(os.listdir(ziel), [])

    def test_a_wrong_mode_stops_with_17_for_s_and_18_for_l(self):
        for ordner, code in (("s", 17), ("l", 18)):
            with tempfile.TemporaryDirectory() as t:
                d = os.path.join(os.path.realpath(t), "werkbank")
                os.makedirs(os.path.join(d, ordner, str(self.FREMD)))
                os.chmod(os.path.join(d, ordner, str(self.FREMD)), 0o755)
                os.chmod(os.path.join(d, ordner), 0o755)
                self.assertEqual(self.lauf(d)[0], code, ordner)

    def test_a_folder_of_the_wrong_kind_stops_with_the_code(self):
        with tempfile.TemporaryDirectory() as t:
            d = os.path.join(os.path.realpath(t), "werkbank")
            os.makedirs(os.path.join(d, "l"))
            os.chmod(os.path.join(d, "l"), 0o755)
            open(os.path.join(d, "l", str(self.FREMD)), "w").close()
            self.assertEqual(self.lauf(d)[0], 18)

    def test_a_foreign_owner_stops(self):
        with tempfile.TemporaryDirectory() as t:
            d = os.path.join(os.path.realpath(t), "werkbank")
            os.mkdir(d)
            self.assertEqual(self.lauf(d)[0], 0)
            self.assertEqual(self.lauf(d, stat="1:1:755")[0], 17)
            self.assertEqual(self.lauf(d, stat="0:0:755")[0], 17, "root owns s but not s/<uid>: the user folder must belong to the user")

class Dienstordner(unittest.TestCase):
    """The block `dienstordner` of postinst (end of step 2): $DATEN/<nutzer>/dienst, the user, 0700, fail closed with the fixed code 29.
    The user is the one who runs the test (`id` is stubbed with the real uid and gid, `so_stat` reads the real owner and mode), so the owner check is real and needs no root;
    a foreign owner is a different uid in the stub. `install` ignores the owner (as in the class Sitzungsordner)."""

    UID, GID = os.getuid(), os.getgid()

    @classmethod
    def setUpClass(cls):
        text = open(os.path.join(HIER, PLATTFORM, "postinst"), encoding="utf-8").read()
        cls.so = text[text.index("# --- sitzungsordner begin"):text.index("# --- sitzungsordner end")]
        cls.block = text[text.index("# --- dienstordner begin"):text.index("# --- dienstordner end")]

    def lauf(self, daten, uid=None, block=None, nutzer="anna", gid=None):
        """Runs the block against `daten` (the user folder `daten/<nutzer>` exists, as after step 2). Returns (rc, stderr)."""
        u = self.UID if uid is None else uid
        g = self.GID if gid is None else gid
        kopf = (
            'fail() { echo "F $1" >&2; exit "$1"; }\n'
            f"DATEN={shlex.quote(daten)}\nnutzer={nutzer}\n"
            f"id() {{ case \"$1\" in -u) echo {u} ;; -g) echo {g} ;; esac; }}\n"
        )
        code = 'import os,sys;s=os.lstat(sys.argv[1]);print("%d:%d:%o"%(s.st_uid,s.st_gid,s.st_mode&0o7777))'
        so = f"so_stat() {{ python3 -I -c '{code}' \"$1\"; }}\n"
        stub = ('install() { while [ $# -gt 0 ]; do case "$1" in -d) ;; -m) m=$2; shift ;; -o|-g) shift ;; *) l=$1 ;; esac; shift; done; '
                '[ -e "$l" ] || { mkdir "$l" && chmod "$m" "$l"; }; }\n')
        r = subprocess.run(["sh", "-c", kopf + self.so + (block or self.block) + stub + so + "dienstordner"], capture_output=True, text=True, check=False)
        return r.returncode, r.stderr

    def frisch(self, t):
        d = os.path.join(os.path.realpath(t), "werkbank")
        os.makedirs(os.path.join(d, "anna"))
        return d, os.path.join(d, "anna", "dienst")

    def test_the_folder_is_made_with_the_mode_0700_and_the_user_as_owner_and_no_file_is_made(self):
        with tempfile.TemporaryDirectory() as t:
            d, dienst = self.frisch(t)
            self.assertEqual(self.lauf(d), (0, ""))
            s = os.lstat(dienst)
            self.assertTrue(stat.S_ISDIR(s.st_mode))
            self.assertEqual((s.st_uid, s.st_gid, s.st_mode & 0o7777), (self.UID, self.GID, 0o700))
            self.assertEqual(os.listdir(dienst), [], "postinst never makes bestand.json")
            self.assertEqual(sorted(os.listdir(os.path.join(d, "anna"))), ["dienst"], "no other folder: not by the uid, not for root")
            self.assertEqual(self.lauf(d), (0, ""), "a second run changes nothing and passes")

    def test_an_update_leaves_an_existing_bestand_json_byte_for_byte(self):
        with tempfile.TemporaryDirectory() as t:
            d, dienst = self.frisch(t)
            os.mkdir(dienst)
            os.chmod(dienst, 0o700)
            inhalt = b'{"fassung":1,"gestartet":3,"sitzungen":[]}\n\xff\x00 not even valid'
            datei = os.path.join(dienst, "bestand.json")
            rest = os.path.join(dienst, "bestand.json.neu.4242")
            for pfad, b in ((datei, inhalt), (rest, b"rest of a crashed run")):
                with open(pfad, "wb") as f:
                    f.write(b)
                os.chmod(pfad, 0o600)
            vorher = {n: (open(os.path.join(dienst, n), "rb").read(), os.lstat(os.path.join(dienst, n)).st_mtime_ns) for n in os.listdir(dienst)}
            self.assertEqual(self.lauf(d), (0, ""))
            self.assertEqual(self.lauf(d), (0, ""))
            nachher = {n: (open(os.path.join(dienst, n), "rb").read(), os.lstat(os.path.join(dienst, n)).st_mtime_ns) for n in os.listdir(dienst)}
            self.assertEqual(nachher, vorher, "content, name and time of every file stay")

    def test_a_foreign_owner_stops_with_28(self):
        with tempfile.TemporaryDirectory() as t:
            d, dienst = self.frisch(t)
            os.mkdir(dienst)
            os.chmod(dienst, 0o700)
            rc, fehler = self.lauf(d, uid=self.UID + 1)
            self.assertEqual(rc, 29)
            self.assertIn("F 29", fehler)
            self.assertEqual(os.listdir(dienst), [], "nothing is changed")
            self.assertEqual(self.lauf(d)[0], 0, "the same folder is fine for its owner")

    def test_a_foreign_group_stops_with_28(self):
        with tempfile.TemporaryDirectory() as t:
            d, dienst = self.frisch(t)
            os.mkdir(dienst)
            os.chmod(dienst, 0o700)
            self.assertEqual(self.lauf(d, gid=self.GID + 1)[0], 29, "the group comes from `id -g` of the user")
            self.assertEqual(self.lauf(d)[0], 0)

    def test_a_wrong_mode_stops_with_28_whatever_the_mode_is(self):
        for modus in (0o750, 0o755, 0o770, 0o701, 0o500, 0o2700):
            with self.subTest(modus=oct(modus)), tempfile.TemporaryDirectory() as t:
                d, dienst = self.frisch(t)
                os.mkdir(dienst)
                os.chmod(dienst, modus)
                self.assertEqual(self.lauf(d)[0], 29)
                self.assertEqual(os.lstat(dienst).st_mode & 0o7777, modus, "the mode is not corrected: nothing is changed")

    def test_a_symlink_stops_with_28_and_is_not_followed(self):
        with tempfile.TemporaryDirectory() as t:
            d, dienst = self.frisch(t)
            ziel = os.path.join(os.path.realpath(t), "ziel")
            os.mkdir(ziel)
            os.chmod(ziel, 0o700)
            os.symlink(ziel, dienst)
            self.assertEqual(self.lauf(d)[0], 29)
            self.assertEqual(os.listdir(ziel), [])
            self.assertTrue(os.path.islink(dienst))
        with tempfile.TemporaryDirectory() as t:
            d, dienst = self.frisch(t)
            os.symlink(os.path.join(os.path.realpath(t), "gibt-es-nicht"), dienst)
            self.assertEqual(self.lauf(d)[0], 29, "a dangling symlink is no free place either")

    def test_a_file_instead_of_a_folder_stops_with_28(self):
        with tempfile.TemporaryDirectory() as t:
            d, dienst = self.frisch(t)
            with open(dienst, "w", encoding="utf-8") as f:
                f.write("x")
            os.chmod(dienst, 0o700)
            self.assertEqual(self.lauf(d)[0], 29)
            self.assertEqual(open(dienst, encoding="utf-8").read(), "x")

    def test_a_missing_user_folder_stops_with_28(self):
        with tempfile.TemporaryDirectory() as t:
            d = os.path.join(os.path.realpath(t), "werkbank")
            os.makedirs(d)
            self.assertEqual(self.lauf(d)[0], 29, "the folder cannot be made: the installation does not go on without it")

    def test_without_the_check_the_deviations_pass(self):
        """Counter test: the same block with the call of `so_sicher` removed lets every deviation pass, so the tests above fail because of the check and nothing else."""
        ohne = self.block.replace('so_sicher "$DATEN/$nutzer/dienst" "$do_uid" "$do_gid" 700 29', ":")
        self.assertNotEqual(ohne, self.block)
        with tempfile.TemporaryDirectory() as t:
            d, dienst = self.frisch(t)
            os.mkdir(dienst)
            os.chmod(dienst, 0o750)
            self.assertEqual(self.lauf(d, block=ohne)[0], 0)
            self.assertEqual(self.lauf(d)[0], 29)
        with tempfile.TemporaryDirectory() as t:
            d, dienst = self.frisch(t)
            os.mkdir(dienst)
            os.chmod(dienst, 0o700)
            self.assertEqual(self.lauf(d, block=ohne, uid=self.UID + 1)[0], 0)

    def test_postinst_calls_the_block_after_the_user_folder_and_before_the_files_of_step_2a_and_2b(self):
        text = lesen(os.path.join(HIER, PLATTFORM, "postinst"))
        aufruf = text.index('if [ -n "$nutzer" ]; then\n    dienstordner\nfi\n')
        self.assertLess(text.index('nutzerordner || log "werkbank: Nutzerordner konnte nicht angelegt werden"'), aufruf)
        self.assertLess(aufruf, text.index("# Step 2a:"))
        self.assertLess(aufruf, text.index("# --- dienst.json begin"))
        self.assertEqual([z.strip() for z in text.split("\n")].count("dienstordner"), 1, "one call")
        self.assertEqual(text.count("dienstordner() {"), 1)
        # the file is never made by postinst: no command of postinst names bestand.json outside the comments and the text of kern.json
        for zeile in text.split("\n"):
            if "bestand.json" in zeile and not zeile.lstrip().startswith("#"):
                self.assertIn('"bestand":"%s/%s/dienst/bestand.json"', zeile)
                self.assertNotRegex(zeile, r"\b(touch|install|cp|mv|ln|tee)\b|>>?\s*\S*bestand")
        postrm = lesen(os.path.join(HIER, PLATTFORM, "postrm"))
        self.assertIn("        daten_raeumen /var/lib/werkbank\n", postrm, "purge removes bestand.json with the state folder")
        self.assertIn('    rm -rf -- "$1" 2>/dev/null\n', postrm)


class Gespraecheordner(unittest.TestCase):
    """The block `gespraecheordner` of postinst (end of step 2): $DATEN/<nutzer>/gespraeche, the user, 0700, fail closed with the fixed code 30.
    Same set-up as the class Dienstordner: `id` is stubbed with the real uid and gid, `so_stat` reads the real owner and mode, a foreign owner is a different uid in the stub,
    `install` ignores the owner."""

    UID, GID = os.getuid(), os.getgid()

    @classmethod
    def setUpClass(cls):
        text = open(os.path.join(HIER, PLATTFORM, "postinst"), encoding="utf-8").read()
        cls.so = text[text.index("# --- sitzungsordner begin"):text.index("# --- sitzungsordner end")]
        cls.block = text[text.index("# --- gespraecheordner begin"):text.index("# --- gespraecheordner end")]

    def lauf(self, daten, uid=None, block=None, nutzer="anna", gid=None):
        """Runs the block against `daten` (the user folder `daten/<nutzer>` exists, as after step 2). Returns (rc, stderr)."""
        u = self.UID if uid is None else uid
        g = self.GID if gid is None else gid
        kopf = (
            'fail() { echo "F $1" >&2; exit "$1"; }\n'
            f"DATEN={shlex.quote(daten)}\nnutzer={nutzer}\n"
            f"id() {{ case \"$1\" in -u) echo {u} ;; -g) echo {g} ;; esac; }}\n"
        )
        code = 'import os,sys;s=os.lstat(sys.argv[1]);print("%d:%d:%o"%(s.st_uid,s.st_gid,s.st_mode&0o7777))'
        so = f"so_stat() {{ python3 -I -c '{code}' \"$1\"; }}\n"
        stub = ('install() { while [ $# -gt 0 ]; do case "$1" in -d) ;; -m) m=$2; shift ;; -o|-g) shift ;; *) l=$1 ;; esac; shift; done; '
                '[ -e "$l" ] || { mkdir "$l" && chmod "$m" "$l"; }; }\n')
        r = subprocess.run(["sh", "-c", kopf + self.so + (block or self.block) + stub + so + "gespraecheordner"], capture_output=True, text=True, check=False)
        return r.returncode, r.stderr

    def frisch(self, t):
        d = os.path.join(os.path.realpath(t), "werkbank")
        os.makedirs(os.path.join(d, "anna"))
        return d, os.path.join(d, "anna", "gespraeche")

    def test_the_folder_is_made_with_the_mode_0700_and_the_user_as_owner_and_nothing_is_put_into_it(self):
        with tempfile.TemporaryDirectory() as t:
            d, g = self.frisch(t)
            self.assertEqual(self.lauf(d), (0, ""))
            s = os.lstat(g)
            self.assertTrue(stat.S_ISDIR(s.st_mode))
            self.assertEqual((s.st_uid, s.st_gid, s.st_mode & 0o7777), (self.UID, self.GID, 0o700))
            self.assertEqual(os.listdir(g), [], "postinst makes no conversation")
            self.assertEqual(sorted(os.listdir(os.path.join(d, "anna"))), ["gespraeche"], "no other folder: not by the uid, not for root")
            self.assertEqual(self.lauf(d), (0, ""), "a second run changes nothing and passes")

    def test_an_update_leaves_the_conversations_byte_for_byte(self):
        with tempfile.TemporaryDirectory() as t:
            d, g = self.frisch(t)
            os.mkdir(g)
            os.chmod(g, 0o700)
            s = os.path.join(g, "s-1")
            os.mkdir(s)
            os.chmod(s, 0o700)
            datei = os.path.join(s, "gespraech.json")
            with open(datei, "wb") as f:
                f.write(b'{"fassung": 1}\n\xff\x00 not even valid')
            os.chmod(datei, 0o600)

            def stand():
                return sorted((os.path.relpath(os.path.join(w, n), g), os.lstat(os.path.join(w, n)).st_mtime_ns,
                               open(os.path.join(w, n), "rb").read() if os.path.isfile(os.path.join(w, n)) else None)
                              for w, ds, fs in os.walk(g) for n in ds + fs)
            vorher = stand()
            self.assertEqual(self.lauf(d), (0, ""))
            self.assertEqual(self.lauf(d), (0, ""))
            self.assertEqual(stand(), vorher, "content, name and time of every entry stay")

    def test_a_foreign_owner_stops_with_30(self):
        with tempfile.TemporaryDirectory() as t:
            d, g = self.frisch(t)
            os.mkdir(g)
            os.chmod(g, 0o700)
            rc, fehler = self.lauf(d, uid=self.UID + 1)
            self.assertEqual(rc, 30)
            self.assertIn("F 30", fehler)
            self.assertEqual(os.listdir(g), [], "nothing is changed")
            self.assertEqual(self.lauf(d)[0], 0, "the same folder is fine for its owner")

    def test_a_foreign_group_stops_with_30(self):
        with tempfile.TemporaryDirectory() as t:
            d, g = self.frisch(t)
            os.mkdir(g)
            os.chmod(g, 0o700)
            self.assertEqual(self.lauf(d, gid=self.GID + 1)[0], 30, "the group comes from `id -g` of the user")
            self.assertEqual(self.lauf(d)[0], 0)

    def test_a_wrong_mode_stops_with_30_whatever_the_mode_is(self):
        for modus in (0o750, 0o755, 0o770, 0o701, 0o500, 0o2700):
            with self.subTest(modus=oct(modus)), tempfile.TemporaryDirectory() as t:
                d, g = self.frisch(t)
                os.mkdir(g)
                os.chmod(g, modus)
                self.assertEqual(self.lauf(d)[0], 30)
                self.assertEqual(os.lstat(g).st_mode & 0o7777, modus, "the mode is not corrected: nothing is changed")

    def test_a_symlink_stops_with_30_and_is_not_followed(self):
        with tempfile.TemporaryDirectory() as t:
            d, g = self.frisch(t)
            ziel = os.path.join(os.path.realpath(t), "ziel")
            os.mkdir(ziel)
            os.chmod(ziel, 0o700)
            os.symlink(ziel, g)
            self.assertEqual(self.lauf(d)[0], 30)
            self.assertEqual(os.listdir(ziel), [])
            self.assertTrue(os.path.islink(g))
        with tempfile.TemporaryDirectory() as t:
            d, g = self.frisch(t)
            os.symlink(os.path.join(os.path.realpath(t), "gibt-es-nicht"), g)
            self.assertEqual(self.lauf(d)[0], 30, "a dangling symlink is no free place either")

    def test_a_file_instead_of_a_folder_stops_with_30(self):
        with tempfile.TemporaryDirectory() as t:
            d, g = self.frisch(t)
            with open(g, "w", encoding="utf-8") as f:
                f.write("x")
            os.chmod(g, 0o700)
            self.assertEqual(self.lauf(d)[0], 30)
            self.assertEqual(open(g, encoding="utf-8").read(), "x")

    def test_a_missing_user_folder_stops_with_30(self):
        with tempfile.TemporaryDirectory() as t:
            d = os.path.join(os.path.realpath(t), "werkbank")
            os.makedirs(d)
            self.assertEqual(self.lauf(d)[0], 30, "the folder cannot be made: the installation does not go on without it")

    def test_an_unreadable_uid_or_gid_stops_with_30(self):
        for stub in ("id() { return 1; }", 'id() { case "$1" in -u) echo 1000 ;; -g) echo x ;; esac; }', 'id() { case "$1" in -u) echo "" ;; -g) echo 1000 ;; esac; }'):
            with self.subTest(stub=stub), tempfile.TemporaryDirectory() as t:
                d, g = self.frisch(t)
                r = subprocess.run(["sh", "-c", 'fail() { echo "F $1" >&2; exit "$1"; }\nDATEN=' + shlex.quote(d) + "\nnutzer=anna\n" + self.so + self.block + stub + "\ngespraecheordner"],
                                   capture_output=True, text=True, check=False)
                self.assertEqual(r.returncode, 30, r.stderr)
                self.assertFalse(os.path.exists(g), "nothing is made")

    def test_without_the_check_the_deviations_pass(self):
        """Counter test: the same block with the call of `so_sicher` removed lets every deviation pass, so the tests above fail because of the check and nothing else."""
        ohne = self.block.replace('so_sicher "$DATEN/$nutzer/gespraeche" "$go_uid" "$go_gid" 700 30', ":")
        self.assertNotEqual(ohne, self.block)
        with tempfile.TemporaryDirectory() as t:
            d, g = self.frisch(t)
            os.mkdir(g)
            os.chmod(g, 0o750)
            self.assertEqual(self.lauf(d, block=ohne)[0], 0)
            self.assertEqual(self.lauf(d)[0], 30)
        with tempfile.TemporaryDirectory() as t:
            d, g = self.frisch(t)
            os.mkdir(g)
            os.chmod(g, 0o700)
            self.assertEqual(self.lauf(d, block=ohne, uid=self.UID + 1)[0], 0)

    def test_postinst_calls_the_block_after_the_folder_dienst_and_before_the_files_of_step_2a_and_2b(self):
        text = lesen(os.path.join(HIER, PLATTFORM, "postinst"))
        aufruf = text.index('if [ -n "$nutzer" ]; then\n    gespraecheordner\nfi\n')
        self.assertLess(text.index('nutzerordner || log "werkbank: Nutzerordner konnte nicht angelegt werden"'), aufruf)
        self.assertLess(text.index('if [ -n "$nutzer" ]; then\n    dienstordner\nfi\n'), aufruf)
        self.assertLess(aufruf, text.index("# Step 2a:"))
        self.assertLess(aufruf, text.index("# --- dienst.json begin"))
        self.assertEqual([z.strip() for z in text.split("\n")].count("gespraecheordner"), 1, "one call")
        self.assertEqual(text.count("gespraecheordner() {"), 1)
        postrm = lesen(os.path.join(HIER, PLATTFORM, "postrm"))
        self.assertIn("        daten_raeumen /var/lib/werkbank\n", postrm, "purge removes the conversations with the state folder")
        self.assertIn('    rm -rf -- "$1" 2>/dev/null\n', postrm)

    def test_no_command_of_postinst_makes_or_reads_an_entry_of_the_folder(self):
        text = lesen(os.path.join(HIER, PLATTFORM, "postinst"))
        stellen = [z for z in text.split("\n") if "gespraeche" in z and not z.lstrip().startswith("#")]
        erlaubt = ('so_sicher "$DATEN/$nutzer/gespraeche"', '"gespraeche":"%s/gespraeche"', '"gespraeche":"%s/%s/gespraeche"', "gespraecheordner")
        for z in stellen:
            self.assertTrue(any(e in z for e in erlaubt), z)
            self.assertNotRegex(z, r"\b(touch|cp|mv|ln|tee|rm|find)\b")

    def test_the_code_30_is_in_the_header_and_free_in_the_other_scripts(self):
        text = lesen(os.path.join(HIER, PLATTFORM, "postinst"))
        self.assertRegex(text.split("\n\n")[0], r"fixed code 29 or 30")
        self.assertEqual(len(re.findall(r"\bfail 30\b", text)), 4, "the four checks of the block, nowhere else")
        for name in ("postrm", "prerm"):
            self.assertNotRegex(lesen(os.path.join(HIER, PLATTFORM, name)), r"\b(exit|fail) 30\b", name)


class Agentenordner(unittest.TestCase):
    """The block `agentenordner` of postinst (end of step 2, third part): $AGENTEN root:root 0755 and $AGENTEN/<nutzer> the user, 0700, fail closed with the fixed code 31.
    Same set-up as the class Gespraecheordner: `id` is stubbed with the real uid and gid, `so_stat` reads the real owner and mode (for $AGENTEN itself it says `0:0`, because a
    test is no root), a foreign owner is a different uid in the stub, `install` ignores the owner."""

    UID, GID = os.getuid(), os.getgid()

    @classmethod
    def setUpClass(cls):
        text = open(os.path.join(HIER, PLATTFORM, "postinst"), encoding="utf-8").read()
        cls.so = text[text.index("# --- sitzungsordner begin"):text.index("# --- sitzungsordner end")]
        cls.block = text[text.index("# --- agentenordner begin"):text.index("# --- agentenordner end")]

    def lauf(self, agenten, uid=None, block=None, nutzer="anna", gid=None, id_stub=None):
        """Runs the block against `agenten` (the place of $AGENTEN). Returns (rc, stderr)."""
        u = self.UID if uid is None else uid
        g = self.GID if gid is None else gid
        kopf = (
            'fail() { echo "F $1" >&2; exit "$1"; }\n'
            f"AGENTEN={shlex.quote(agenten)}\nnutzer={nutzer}\n"
            + (id_stub or f"id() {{ case \"$1\" in -u) echo {u} ;; -g) echo {g} ;; esac; }}\n"))
        code = ('import os,sys;s=os.lstat(sys.argv[1]);a=sys.argv[2];'
                'print("%d:%d:%o"%(0 if sys.argv[1]==a else s.st_uid,0 if sys.argv[1]==a else s.st_gid,s.st_mode&0o7777))')
        so = f"so_stat() {{ python3 -I -c '{code}' \"$1\" \"$AGENTEN\"; }}\n"
        stub = ('install() { while [ $# -gt 0 ]; do case "$1" in -d) ;; -m) m=$2; shift ;; -o|-g) shift ;; *) l=$1 ;; esac; shift; done; '
                '[ -e "$l" ] || { mkdir "$l" && chmod "$m" "$l"; }; }\n')
        r = subprocess.run(["sh", "-c", kopf + self.so + (block or self.block) + stub + so + "agentenordner"], capture_output=True, text=True, check=False)
        return r.returncode, r.stderr

    def frisch(self, t):
        a = os.path.join(os.path.realpath(t), "werkbank-agenten")
        return a, os.path.join(a, "anna")

    def test_the_folders_are_made_with_the_modes_and_the_user_as_owner_and_nothing_is_put_into_them(self):
        with tempfile.TemporaryDirectory() as t:
            a, n = self.frisch(t)
            self.assertEqual(self.lauf(a), (0, ""))
            self.assertEqual(os.lstat(a).st_mode & 0o7777, 0o755)
            s = os.lstat(n)
            self.assertTrue(stat.S_ISDIR(s.st_mode))
            self.assertEqual((s.st_uid, s.st_gid, s.st_mode & 0o7777), (self.UID, self.GID, 0o700))
            self.assertEqual(os.listdir(n), [], "postinst makes no agent folder")
            self.assertEqual(os.listdir(a), ["anna"], "no other folder: not by the uid, not for root")
            self.assertEqual(self.lauf(a), (0, ""), "a second run changes nothing and passes")

    def test_an_update_leaves_the_agents_byte_for_byte(self):
        with tempfile.TemporaryDirectory() as t:
            a, n = self.frisch(t)
            os.makedirs(n)
            os.chmod(a, 0o755)
            os.chmod(n, 0o700)
            agent = os.path.join(n, "a-0123456789abcdef0123456789abcdef")
            os.mkdir(agent)
            os.chmod(agent, 0o700)
            datei = os.path.join(agent, "arbeit.txt")
            with open(datei, "wb") as f:
                f.write(b"work\xff\x00")

            def stand():
                return sorted((os.path.relpath(os.path.join(w, x), n), os.lstat(os.path.join(w, x)).st_mtime_ns,
                               open(os.path.join(w, x), "rb").read() if os.path.isfile(os.path.join(w, x)) else None)
                              for w, ds, fs in os.walk(n) for x in ds + fs)
            vorher = stand()
            self.assertEqual(self.lauf(a), (0, ""))
            self.assertEqual(stand(), vorher, "content, name and time of every entry stay")

    def test_a_foreign_owner_or_group_of_the_user_folder_stops_with_31(self):
        for kw in ({"uid": self.UID + 1}, {"gid": self.GID + 1}):
            with self.subTest(kw=kw), tempfile.TemporaryDirectory() as t:
                a, n = self.frisch(t)
                os.makedirs(n)
                os.chmod(a, 0o755)
                os.chmod(n, 0o700)
                rc, fehler = self.lauf(a, **kw)
                self.assertEqual(rc, 31)
                self.assertIn("F 31", fehler)
                self.assertEqual(os.listdir(n), [], "nothing is changed")
                self.assertEqual(self.lauf(a)[0], 0, "the same folder is fine for its owner")

    def test_a_wrong_mode_stops_with_31_whatever_the_mode_is(self):
        for modus in (0o750, 0o755, 0o770, 0o701, 0o500, 0o2700):
            with self.subTest(modus=oct(modus)), tempfile.TemporaryDirectory() as t:
                a, n = self.frisch(t)
                os.makedirs(n)
                os.chmod(a, 0o755)
                os.chmod(n, modus)
                self.assertEqual(self.lauf(a)[0], 31)
                self.assertEqual(os.lstat(n).st_mode & 0o7777, modus, "the mode is not corrected: nothing is changed")
        for modus in (0o700, 0o775, 0o777, 0o1777):
            with self.subTest(oben=oct(modus)), tempfile.TemporaryDirectory() as t:
                a, n = self.frisch(t)
                os.makedirs(a)
                os.chmod(a, modus)
                self.assertEqual(self.lauf(a)[0], 31, "$AGENTEN itself must be 0755")
                self.assertEqual(os.listdir(a), [])

    def test_a_symlink_stops_with_31_and_is_not_followed(self):
        with tempfile.TemporaryDirectory() as t:
            a, n = self.frisch(t)
            os.makedirs(a)
            os.chmod(a, 0o755)
            ziel = os.path.join(os.path.realpath(t), "ziel")
            os.mkdir(ziel)
            os.chmod(ziel, 0o700)
            os.symlink(ziel, n)
            self.assertEqual(self.lauf(a)[0], 31)
            self.assertEqual(os.listdir(ziel), [])
            self.assertTrue(os.path.islink(n))
        with tempfile.TemporaryDirectory() as t:
            a, n = self.frisch(t)
            ziel = os.path.join(os.path.realpath(t), "ziel")
            os.mkdir(ziel)
            os.chmod(ziel, 0o755)
            os.symlink(ziel, a)
            self.assertEqual(self.lauf(a)[0], 31, "a link in place of $AGENTEN")
            self.assertEqual(os.listdir(ziel), [])
        with tempfile.TemporaryDirectory() as t:
            a, n = self.frisch(t)
            os.makedirs(a)
            os.chmod(a, 0o755)
            os.symlink(os.path.join(os.path.realpath(t), "gibt-es-nicht"), n)
            self.assertEqual(self.lauf(a)[0], 31, "a dangling symlink is no free place either")

    def test_a_file_instead_of_a_folder_stops_with_31(self):
        with tempfile.TemporaryDirectory() as t:
            a, n = self.frisch(t)
            os.makedirs(a)
            os.chmod(a, 0o755)
            with open(n, "w", encoding="utf-8") as f:
                f.write("x")
            os.chmod(n, 0o700)
            self.assertEqual(self.lauf(a)[0], 31)
            self.assertEqual(open(n, encoding="utf-8").read(), "x")

    def test_an_unreadable_uid_or_gid_stops_with_31(self):
        for stub in ("id() { return 1; }\n", 'id() { case "$1" in -u) echo 1000 ;; -g) echo x ;; esac; }\n', 'id() { case "$1" in -u) echo "" ;; -g) echo 1000 ;; esac; }\n'):
            with self.subTest(stub=stub), tempfile.TemporaryDirectory() as t:
                a, n = self.frisch(t)
                self.assertEqual(self.lauf(a, id_stub=stub)[0], 31)
                self.assertFalse(os.path.exists(a), "nothing is made")

    def test_without_the_check_the_deviations_pass(self):
        """Counter test: the same block without the two calls of `so_sicher` lets every deviation pass and makes nothing, so the tests above fail because of the step and nothing else."""
        ohne = self.block.replace('so_sicher "$AGENTEN" 0 0 755 31', ":").replace('so_sicher "$AGENTEN/$nutzer" "$ag_uid" "$ag_gid" 700 31', ":")
        self.assertEqual(ohne.count("so_sicher"), 0)
        with tempfile.TemporaryDirectory() as t:
            a, n = self.frisch(t)
            self.assertEqual(self.lauf(a, block=ohne)[0], 0)
            self.assertFalse(os.path.exists(a), "without the step no folder is made")
            self.assertEqual(self.lauf(a)[0], 0)
            self.assertTrue(os.path.isdir(n))
        with tempfile.TemporaryDirectory() as t:
            a, n = self.frisch(t)
            os.makedirs(n)
            os.chmod(a, 0o755)
            os.chmod(n, 0o750)
            self.assertEqual(self.lauf(a, block=ohne)[0], 0)
            self.assertEqual(self.lauf(a)[0], 31)

    def test_postinst_calls_the_block_after_the_conversations_and_before_the_files_of_step_2a_and_2b(self):
        text = lesen(os.path.join(HIER, PLATTFORM, "postinst"))
        aufruf = text.index('if [ -n "$nutzer" ]; then\n    agentenordner\nfi\n')
        self.assertLess(text.index('if [ -n "$nutzer" ]; then\n    gespraecheordner\nfi\n'), aufruf)
        self.assertLess(aufruf, text.index("# Step 2a:"))
        self.assertLess(aufruf, text.index("# --- dienst.json begin"))
        self.assertEqual([z.strip() for z in text.split("\n")].count("agentenordner"), 1, "one call")
        self.assertEqual(text.count("agentenordner() {"), 1)
        self.assertIn("\nAGENTEN=/var/lib/werkbank-agenten\n", text)
        self.assertFalse("/var/lib/werkbank-agenten".startswith("/var/lib/werkbank/"), "outside the protected data area")

    def test_no_command_of_postinst_makes_or_reads_an_entry_of_the_folder(self):
        text = lesen(os.path.join(HIER, PLATTFORM, "postinst"))
        stellen = [z for z in text.split("\n") if "AGENTEN" in z and not z.lstrip().startswith("#")]
        erlaubt = ('so_sicher "$AGENTEN', '"agenten":"%s/%s"', "AGENTEN=/var/lib/werkbank-agenten", '"$AGENTEN" "$nutzer"')
        for z in stellen:
            self.assertTrue(any(e in z for e in erlaubt), z)
            self.assertNotRegex(z, r"\b(touch|cp|mv|ln|tee|rm|find)\b")

    def test_the_code_31_is_in_the_header_and_free_in_the_other_scripts(self):
        text = lesen(os.path.join(HIER, PLATTFORM, "postinst"))
        self.assertRegex(text.split("\n\n")[0], r"with 31")
        self.assertEqual(len(re.findall(r"\bfail 31\b", text)), 4, "the four checks of the block, nowhere else")
        for name in ("postrm", "prerm"):
            self.assertNotRegex(lesen(os.path.join(HIER, PLATTFORM, name)), r"\b(exit|fail) 31\b", name)

    def test_purge_removes_the_folder_of_the_agents_and_never_follows_a_link(self):
        postrm = lesen(os.path.join(HIER, PLATTFORM, "postrm"))
        block = postrm[postrm.index("# --- agenten begin"):postrm.index("# --- agenten end")]
        self.assertIn("        agenten_raeumen\n", postrm, "purge calls it")
        self.assertLess(postrm.index("        daten_raeumen /var/lib/werkbank\n"), postrm.index("        agenten_raeumen\n"))

        def lauf(ort):
            r = subprocess.run(["sh", "-c", block.replace("/var/lib/werkbank-agenten", ort) + "\nagenten_raeumen"], capture_output=True, text=True, check=False)
            return r.returncode, r.stdout + r.stderr
        with tempfile.TemporaryDirectory() as t:
            ort = os.path.join(os.path.realpath(t), "agenten")
            os.makedirs(os.path.join(ort, "anna", "a-1"))
            with open(os.path.join(ort, "anna", "a-1", "x"), "w", encoding="utf-8") as f:
                f.write("x")
            self.assertEqual(lauf(ort), (0, ""))
            self.assertFalse(os.path.exists(ort))
            self.assertEqual(lauf(ort), (0, ""), "a missing folder is fine")
        with tempfile.TemporaryDirectory() as t:
            ziel = os.path.join(os.path.realpath(t), "ziel")
            os.makedirs(ziel)
            with open(os.path.join(ziel, "keep"), "w", encoding="utf-8") as f:
                f.write("keep")
            ort = os.path.join(os.path.realpath(t), "agenten")
            os.symlink(ziel, ort)
            self.assertEqual(lauf(ort), (0, ""))
            self.assertFalse(os.path.lexists(ort), "the link goes")
            self.assertEqual(os.listdir(ziel), ["keep"], "the target stays")


class CaBefehl(unittest.TestCase):
    """The command `werkbank-ca-zulassung` (contract "Zulassung der CA"): run as a copy of the script in a fake tree. Three lines of the copy differ from
    the file of the package: `ETCW`, the body of `ca_uid` (so a test needs no root) and `SPERRE`, a lock file in the fake tree (so a test never opens the
    lock of the host); the programs `logger`, `chown` and `debconf-communicate` are stand-ins on the PATH. Everything else is the real text."""

    SKRIPT = os.path.join(HIER, PLATTFORM, "werkbank-ca-zulassung")
    LAUF = ('{"fassung":1,"einstellungen":"/srv/beispiel/e.json","vault":"/srv/beispiel/v","protokoll":"/srv/beispiel/p","zustand":"/srv/beispiel/z",'
            '"laufzeit":"/srv/beispiel/l","sitzungen":"/srv/beispiel/s","heim":"/srv/beispiel/h","path":"/usr/bin","programme":{"rangkern":"/srv/beispiel/r"},'
            '"harness":{},"programmordner":[],"schluessel":{"copilot":"/srv/beispiel/c","lokal":"/srv/beispiel/m"},"ca_zulassung":"%s"}\n')

    def setUp(self):
        self.w = os.path.realpath(tempfile.mkdtemp(prefix="wb-ca-befehl-"))
        self.etc = os.path.join(self.w, "etc")
        os.makedirs(self.etc)
        self.bin = os.path.join(self.w, "bin")
        os.makedirs(self.bin)
        self.journal = os.path.join(self.w, "journal")
        self.db = os.path.join(self.w, "db")
        self.stub("logger", "#!/bin/sh\nprintf '%s\\n' \"$*\" >> " + shlex.quote(self.journal) + "\n")
        self.stub("chown", "#!/bin/sh\nexit 0\n")
        self.stub_db("0 ok")
        text = lesen(self.SKRIPT)
        self.assertIn("ETCW=/etc/werkbank\n", text)
        self.assertIn("ca_uid() {\n    id -u 2>/dev/null\n}\n", text)
        text = text.replace("ETCW=/etc/werkbank\n", "ETCW=" + shlex.quote(self.etc) + "\n", 1)
        text = text.replace("ca_uid() {\n    id -u 2>/dev/null\n}\n", 'ca_uid() {\n    echo "${WB_TEST_UID-0}"\n}\n', 1)
        text = _sperre_umlenken(text, self.w)
        self.stub("stat", SPERRE_STAT)
        self.skript = os.path.join(self.w, "werkbank-ca-zulassung")
        with open(self.skript, "w", encoding="utf-8") as d:
            d.write(text)

    def tearDown(self):
        os.chmod(self.etc, 0o755)
        shutil.rmtree(self.w, ignore_errors=True)

    def stub(self, name, text):
        pfad = os.path.join(self.bin, name)
        with open(pfad, "w", encoding="utf-8") as d:
            d.write(text)
        os.chmod(pfad, 0o755)

    def stub_db(self, antwort):
        self.stub("debconf-communicate", "#!/bin/sh\ncat >> " + shlex.quote(self.db) + "\necho " + shlex.quote(antwort) + "\n")

    def lauf_json(self, ca="offen"):
        pfad = os.path.join(self.etc, "lauf.json")
        with open(pfad, "w", encoding="utf-8") as d:
            d.write(self.LAUF % ca)
        os.chmod(pfad, 0o644)
        return pfad

    def aufruf(self, *args, uid="0", env=None):
        umgebung = {"PATH": self.bin + ":" + os.environ.get("PATH", "/usr/bin:/bin"), "WB_TEST_UID": uid, "LC_ALL": "C"}
        umgebung.update(env or {})
        return subprocess.run([UBUNTU_SH, self.skript, *args], capture_output=True, text=True, check=False, env=umgebung)

    def zeilen(self, pfad):
        return lesen(pfad).splitlines() if os.path.exists(pfad) else []

    def schreibe(self, text):
        pfad = os.path.join(self.etc, "lauf.json")
        with open(pfad, "w", encoding="utf-8", newline="") as d:
            d.write(text)
        os.chmod(pfad, 0o644)
        return pfad

    def test_a_file_rewritten_by_another_tool_is_read_and_only_the_value_changes(self):
        formen = {
            "indent1": json.dumps(json.loads(self.LAUF % "zugelassen"), indent=1) + "\n",
            "zeilen": '{\r\n\t"fassung" : 1 ,\r\n  "ca_zulassung"\n :\n\t"zugelassen"\n}\n',
        }
        for name, text in formen.items():
            pfad = self.schreibe(text)
            r = self.aufruf("zugelassen")
            self.assertEqual((r.returncode, "schon zugelassen" in r.stdout), (0, True), (name, r.stdout, r.stderr))
            with open(pfad, encoding="utf-8", newline="") as d:
                self.assertEqual(d.read(), text, name)
            self.assertEqual(self.zeilen(self.journal), [], name)
            r = self.aufruf("abgelehnt")
            self.assertEqual(r.returncode, 0, (name, r.stderr))
            with open(pfad, encoding="utf-8", newline="") as d:
                neu = d.read()
            self.assertEqual(neu, text.replace('zugelassen"', 'abgelehnt"'), name)  # every other byte stays
            self.assertIn("(vorher zugelassen)", self.zeilen(self.journal)[-1], name)
            os.remove(self.journal)

    def test_a_doubled_key_or_a_second_form_stops_the_command(self):
        for text in ('{"ca_zulassung":"offen","fassung":1,"ca_zulassung":"offen"}\n',
                     '{"ca_zulassung": "offen", "x": "ca_zulassung"}\n',
                     '{"ca_zulassung": 3}\n'):
            pfad = self.schreibe(text)
            r = self.aufruf("zugelassen")
            self.assertEqual(r.returncode, 66, (text, r.stderr))
            self.assertEqual(lesen(pfad), text)

    def test_it_sets_each_value_and_changes_nothing_else(self):
        pfad = self.lauf_json("offen")
        alt = "offen"
        for neu in ("zugelassen", "abgelehnt", "offen"):
            vorher = lesen(pfad)
            r = self.aufruf(neu)
            self.assertEqual((r.returncode, r.stderr), (0, ""), r.stdout)
            self.assertIn("ca_zulassung ist jetzt %s (vorher %s)" % (neu, alt), r.stdout)
            self.assertEqual(lesen(pfad), vorher.replace('"ca_zulassung":"%s"' % alt, '"ca_zulassung":"%s"' % neu), neu)
            alt = neu
            self.assertEqual(os.stat(pfad).st_mode & 0o7777, 0o644)
            self.assertEqual([n for n in os.listdir(self.etc) if n.startswith(".lauf")], [], "no temporary file stays")
        self.assertEqual(lesen(pfad), self.LAUF % "offen", "back to the first text, byte for byte")

    def test_it_writes_one_line_per_change_in_the_form_of_postinst(self):
        self.lauf_json("offen")
        self.assertEqual(self.aufruf("zugelassen").returncode, 0)
        self.assertEqual(self.aufruf("zugelassen").returncode, 0)  # unchanged: no line
        self.assertEqual(self.aufruf("abgelehnt", env={"SUDO_UID": "1000"}).returncode, 0)
        zeilen = self.zeilen(self.journal)
        self.assertEqual(len(zeilen), 2, zeilen)
        for z in zeilen:
            self.assertRegex(z, LaufJson.ZEILE)
        self.assertIn("ca_zulassung zugelassen (vorher offen), Weg befehl, uid 0, Zeit ", zeilen[0])
        self.assertNotIn("sudo_uid", zeilen[0])
        self.assertIn("ca_zulassung abgelehnt (vorher zugelassen), Weg befehl, uid 0, sudo_uid 1000, Zeit ", zeilen[1])

    def test_a_sudo_uid_that_is_no_number_is_not_written(self):
        self.lauf_json("offen")
        self.assertEqual(self.aufruf("zugelassen", env={"SUDO_UID": "1000; echo x"}).returncode, 0)
        self.assertNotIn("sudo_uid", self.zeilen(self.journal)[0])

    def test_the_same_value_changes_nothing_and_says_so(self):
        pfad = self.lauf_json("zugelassen")
        os.utime(pfad, (1, 1))
        r = self.aufruf("zugelassen")
        self.assertEqual(r.returncode, 0)
        self.assertIn("schon zugelassen", r.stdout)
        self.assertEqual(os.stat(pfad).st_mtime, 1, "the file was not written")
        self.assertEqual(self.zeilen(self.journal), [])

    def test_debconf_gets_the_same_value_and_the_answer_counts_as_consumed(self):
        self.lauf_json("offen")
        self.assertEqual(self.aufruf("zugelassen").returncode, 0)
        self.assertEqual(self.zeilen(self.db), ["SET werkbank/ca_zulassung zugelassen", "FSET werkbank/ca_zulassung seen false"])

    def test_a_failed_debconf_step_warns_but_the_file_counts(self):
        pfad = self.lauf_json("offen")
        self.stub_db("10 werkbank/ca_zulassung doesn't exist")
        r = self.aufruf("zugelassen")
        self.assertEqual(r.returncode, 0)
        self.assertIn("debconf wurde nicht abgeglichen", r.stderr)
        self.assertIn('"ca_zulassung":"zugelassen"', lesen(pfad))

    def test_a_wrong_call_changes_nothing_and_gives_64(self):
        pfad = self.lauf_json("offen")
        vorher = lesen(pfad)
        for args in ((), ("zugelassen", "offen"), ("ja",), ("",), ("Zugelassen",), ("zugelassen ",), ("zugelassen\n",), ("--hilfe",), ("-",), ("zugelassen;x",)):
            r = self.aufruf(*args)
            self.assertEqual(r.returncode, 64, args)
            self.assertEqual(r.stdout, "", args)
            self.assertEqual(lesen(pfad), vorher, args)
        self.assertEqual(self.zeilen(self.journal), [])
        self.assertEqual(self.zeilen(self.db), [])

    def test_only_root_may_use_it(self):
        pfad = self.lauf_json("offen")
        vorher = lesen(pfad)
        for uid in ("1000", "1", "65534", ""):
            r = self.aufruf("zugelassen", uid=uid)
            self.assertEqual(r.returncode, 77, uid)
            self.assertEqual(lesen(pfad), vorher)
        self.assertEqual(self.zeilen(self.journal), [])

    def test_a_missing_or_foreign_form_of_the_file_gives_66_and_changes_nothing(self):
        self.assertEqual(self.aufruf("zugelassen").returncode, 66, "no file")
        pfad = os.path.join(self.etc, "lauf.json")
        ziel = os.path.join(self.w, "ziel.json")
        with open(ziel, "w", encoding="utf-8") as d:
            d.write(self.LAUF % "offen")
        os.symlink(ziel, pfad)
        self.assertEqual(self.aufruf("zugelassen").returncode, 66, "link")
        self.assertEqual(lesen(ziel), self.LAUF % "offen")
        os.remove(pfad)
        zwei = self.LAUF.replace('"fassung":1', '"fassung":1,"ca_zulassung":"offen"') % "offen"
        for text in ('{"fassung":1}\n', zwei, self.LAUF % "Offen", '{"ca_zulassung":1}\n'):
            with open(pfad, "w", encoding="utf-8") as d:
                d.write(text)
            self.assertEqual(self.aufruf("zugelassen").returncode, 66, text)
            self.assertEqual(lesen(pfad), text)
        self.assertEqual(self.zeilen(self.journal), [])

    def test_a_broken_value_in_the_known_form_is_repaired_and_logged_as_invalid(self):
        pfad = self.lauf_json("ja")
        self.assertEqual(self.aufruf("offen").returncode, 0)
        self.assertEqual(lesen(pfad), self.LAUF % "offen")
        z = self.zeilen(self.journal)
        self.assertEqual(len(z), 1)
        self.assertRegex(z[0], LaufJson.ZEILE)
        self.assertIn("(vorher ungueltig)", z[0])

    @unittest.skipIf(os.geteuid() == 0, "root can write into a folder that has mode 0555")
    def test_a_write_error_gives_74_and_the_file_stays(self):
        pfad = self.lauf_json("offen")
        os.chmod(self.etc, 0o555)
        r = self.aufruf("zugelassen")
        os.chmod(self.etc, 0o755)
        self.assertEqual(r.returncode, 74, r.stderr)
        self.assertEqual(lesen(pfad), self.LAUF % "offen")
        self.assertEqual(self.zeilen(self.journal), [], "no change, no line")

    def test_a_failing_step_of_the_write_leaves_the_file_and_no_temporary_file(self):
        pfad = self.lauf_json("offen")
        self.stub("chown", "#!/bin/sh\nexit 1\n")
        r = self.aufruf("zugelassen")
        self.assertEqual(r.returncode, 74, r.stderr)
        self.assertEqual(lesen(pfad), self.LAUF % "offen")
        self.assertEqual([n for n in os.listdir(self.etc) if n != "lauf.json"], [])
        self.assertEqual(self.zeilen(self.journal), [])

    def test_the_script_reads_no_variable_of_the_environment_but_sudo_uid(self):
        text = lesen(self.SKRIPT)
        for name in re.findall(r"\$\{?([A-Z_][A-Z0-9_]*)", text):
            self.assertIn(name, ("ETCW", "SUDO_UID", "SPERRE", "SPERRE_ORDNER", "WARTE", "SPERRE_ZEILE"), name)
        # the four names of the lock block are variables of the script itself: each is assigned before it is read (decision of the orchestrator, 21.12.2026)
        for name in ("SPERRE", "SPERRE_ORDNER", "WARTE", "SPERRE_ZEILE"):
            zuweisung = re.search(r"^%s=" % name, text, re.M)
            lesen_ = re.search(r"\$\{?%s\b" % name, text)
            self.assertTrue(zuweisung and lesen_ and zuweisung.start() < lesen_.start(), name)


class CaFrage(unittest.TestCase):
    """The files `config` and `templates` of the debconf question (contract "Zulassung der CA")."""

    @classmethod
    def setUpClass(cls):
        cls.config = lesen(os.path.join(HIER, PLATTFORM, "config"))
        cls.templates = lesen(os.path.join(HIER, PLATTFORM, "templates"))
        cls.block = cls.config[cls.config.index("# --- ca-frage begin"):cls.config.index("# --- ca-frage end")]

    def test_the_template_has_the_three_values_and_the_default_offen(self):
        felder = {}
        # the first stanza is the question of the CA; the second one (werkbank/nutzer, "Verteilung ohne Handarbeit") has its own tests
        erste = self.templates.split("\n\n")[0]
        for z in erste.split("\n"):
            if z and not z.startswith(" ") and ":" in z:
                k, _, v = z.partition(":")
                felder[k] = v.strip()
        self.assertEqual(felder["Template"], "werkbank/ca_zulassung")
        self.assertEqual(felder["Type"], "select")
        self.assertEqual(felder["Choices"], "zugelassen, offen, abgelehnt")
        self.assertEqual(felder["Default"], "offen")
        self.assertEqual(erste.count("Template:"), 1)

    def test_the_text_says_what_is_approved(self):
        self.assertTrue(self.templates.isascii())
        glatt = " ".join(self.templates.split())
        for teil in ("Zertifikat", "hoechstens 23 Stunden", "Ziele der Zielliste", "Schluessel liegt ausserhalb des Einschlusses", "werkbank-ca-zulassung",
                     '"offen" (Vorgabe)'):
            self.assertIn(teil, glatt, teil)

    def test_the_question_is_asked_at_low_priority_so_an_installation_asks_nothing(self):
        self.assertIn("db_input low werkbank/ca_zulassung", self.config)
        for hoch in ("db_input high", "db_input critical", "db_input medium"):
            self.assertNotIn(hoch, self.config)

    def test_config_never_stops_the_installation(self):
        self.assertNotRegex(self.config, r"(?m)^\s*set -e")
        self.assertTrue(self.config.rstrip().endswith("exit 0"))

    def lauf(self, text, seen):
        """Runs the block against a file with `text` (or none) and stubs of the confmodule; returns the lines of the `db_set` calls."""
        with tempfile.TemporaryDirectory() as t0:
            t = os.path.realpath(t0)
            if text is not None:
                with open(os.path.join(t, "lauf.json"), "w", encoding="utf-8") as d:
                    d.write(text)
            db = os.path.join(t, "db")
            kopf = ("ETCW=" + shlex.quote(t) + "\ndb_fget() { RET=" + ("true" if seen else "false") + "; return 0; }\n"
                    "db_set() { printf 'SET %s %s\\n' \"$1\" \"$2\" >> " + shlex.quote(db) + "; return 0; }\n")
            r = subprocess.run(["sh", "-c", kopf + self.block + "ca_abgleich"], capture_output=True, text=True, check=False)
            self.assertEqual((r.returncode, r.stderr), (0, ""))
            return lesen(db).splitlines() if os.path.exists(db) else []

    def test_the_file_value_becomes_the_default_unless_an_answer_waits(self):
        for wert in ("zugelassen", "offen", "abgelehnt"):
            text = CaBefehl.LAUF % wert
            self.assertEqual(self.lauf(text, seen=False), ["SET werkbank/ca_zulassung " + wert])
            self.assertEqual(self.lauf(text, seen=True), [], "a waiting answer (flag seen) is not overwritten")

    def test_no_file_or_an_unclear_value_sets_nothing(self):
        self.assertEqual(self.lauf(None, seen=False), [])
        for text in ('{"fassung":1}\n', CaBefehl.LAUF % "ja", CaBefehl.LAUF % "Offen", "kein json\n"):
            self.assertEqual(self.lauf(text, seen=False), [], text)

    def test_a_file_rewritten_by_another_tool_gives_its_value_and_a_doubled_key_none(self):
        self.assertEqual(self.lauf(json.dumps(json.loads(CaBefehl.LAUF % "zugelassen"), indent=1) + "\n", seen=False), ["SET werkbank/ca_zulassung zugelassen"])
        self.assertEqual(self.lauf('{\n\t"ca_zulassung" :\r\n "abgelehnt"\n}\n', seen=False), ["SET werkbank/ca_zulassung abgelehnt"])
        for text in ('{"ca_zulassung":"zugelassen","fassung":1,"ca_zulassung":"zugelassen"}\n', '{"ca_zulassung":"zugelassen","x":"ca_zulassung"}\n'):
            self.assertEqual(self.lauf(text, seen=False), [], text)


# The scripts of the package run under dash (/bin/sh of Ubuntu). The bash 3.2 of macOS loses the arguments of a function that calls `command exec`.
UBUNTU_SH = shutil.which("dash") or "sh"

# A stand-in for `stat -c <format> <path>` (GNU form, no link followed): what the test user owns counts as root:root, WB_STAT_UID gives another owner.
SPERRE_STAT = (
    "#!/usr/bin/env python3\n"
    "import os, stat, sys\n"
    "try:\n"
    "    s = os.lstat(sys.argv[3])\n"
    "except OSError:\n"
    "    sys.exit(1)\n"
    "uid = os.environ.get('WB_STAT_UID') or (0 if s.st_uid == os.getuid() else s.st_uid)\n"
    "print(sys.argv[2].replace('%u', str(uid)).replace('%g', '0').replace('%a', '%o' % stat.S_IMODE(s.st_mode)))\n")


def _sperre_umlenken(text, w):
    """The lock of the setup (and the old lock of postinst) lies below the folder `w` of the test; no test opens a file under /run of the host."""
    for name, pfad, ziel in (("SPERRE_ORDNER", "/run/werkbank-einrichtung", "einrichtung"), ("ALTE_SPERRE", "/run/lock/werkbank-einrichten.lock", "alte-sperre")):
        zeile = f"\n{name}={pfad}\n"
        if name == "SPERRE_ORDNER" or zeile in text:
            if text.count(zeile) != 1:
                raise AssertionError(f"{name} stands {text.count(zeile)} times")
            text = text.replace(zeile, f"\n{name}={shlex.quote(os.path.join(w, ziel))}\n")
    return text


def _journal_kopf(journal):
    """A logger that writes to a file instead of the journal, and stubs for the root-only steps."""
    return (f"logger() {{ shift 2; printf '%s\\n' \"$*\" >> {shlex.quote(journal)}; }}\n"
            "log() { logger -t werkbank-installation \"$1\"; return 0; }\n"
            'install() { while [ $# -gt 0 ]; do case "$1" in -d) ;; -m) m=$2; shift ;; -o|-g) shift ;; *) l=$1 ;; esac; shift; done; mkdir -p "$l"; chmod "$m" "$l"; }\n'
            "chown() { :; }\n")


def _journal(pfad):
    if not os.path.exists(pfad):
        return []
    with open(pfad, encoding="utf-8") as d:
        return d.read().splitlines()


class HalterJson(unittest.TestCase):
    """Addendum "Rolle aus der Gruppe": step 2c of postinst writes halter.json in the form $defs/konfig of the holder, from the template."""

    @classmethod
    def setUpClass(cls):
        sys.path.insert(0, os.path.join(RUST, "spec", "paket"))
        import referenz
        cls.ref = referenz
        text = open(os.path.join(HIER, PLATTFORM, "postinst"), encoding="utf-8").read()
        cls.block = text[text.index("# --- halter.json begin"):text.index("# --- halter.json end")]
        # Addendum first start: the template of step 2c is the first-start profile; the demo settings are the counter-check
        with open(os.path.join(RUST, "spec", "einstellungen", "erststart.json"), encoding="utf-8") as d:
            cls.vorlage = json.load(d)
        with open(os.path.join(RUST, "spec", "einstellungen", "vorfuehrung.json"), encoding="utf-8") as d:
            cls.vorfuehrung = json.load(d)

    MODELL_HOST = "api.individual.githubcopilot.com"
    # addendum Business: the model host of the plan Business carries the same paths and the same switch
    BUSINESS_HOST = "api.business.githubcopilot.com"
    MODELL_HOSTS = (MODELL_HOST, BUSINESS_HOST)
    ZWEI = ["GET /models", "POST /chat/completions"]
    # Decision of the orchestrator, 15.12.2026: the first start also allows GET /meta at the model hosts (Copilot CLI 1.0.117 asks for it
    # first). The switch erststart_antwortform stays at ZWEI: the form of the answer to GET /meta is not measured (alt: PFADE = ZWEI).
    PFADE_ERSTSTART = ZWEI + ["GET /meta"]
    # the targets with a key from the profile: both plans, never telemetry, exp or a subdomain form
    GEBUNDEN = ["api.business.githubcopilot.com", "api.github.com", "api.githubcopilot.com", "api.individual.githubcopilot.com"]

    def erststart_fehler(self, wert):
        """The faults of a halter.json against the first start: at each model host exactly the paths PFADE_ERSTSTART and the switch for
        exactly ZWEI, no switch at any other target (empty: fine)."""
        fehler = []
        for host in self.MODELL_HOSTS:
            z = wert["ziele"].get(host)
            if z is None:
                fehler.append("kein Ziel an " + host)
                continue
            if z["pfade"] != self.PFADE_ERSTSTART:
                fehler.append("pfade an %s: %d" % (host, len(z["pfade"])))
            if z.get("erststart_antwortform") != self.ZWEI:
                fehler.append("Schalter an " + host)
        fehler += ["Schalter an " + n for n, x in wert["ziele"].items() if n not in self.MODELL_HOSTS and "erststart_antwortform" in x]
        return fehler

    def ziel_fehler(self, wert, geheimnis="anmeldung.copilot"):
        """The faults of a halter.json against the target list of both plans (addendum Business): exactly the bound hosts, each with the one
        secret `geheimnis`, never a target at telemetry or at a subdomain form (empty: fine)."""
        fehler = []
        if sorted(wert["ziele"]) != self.GEBUNDEN:
            fehler.append("Ziele: " + ",".join(sorted(wert["ziele"])))
        fehler += ["Unterdomaene " + n for n in wert["ziele"] if n.startswith("*.") or wert["ziele"][n]["host"].startswith("*.")]
        fehler += ["Telemetrie " + n for n in wert["ziele"] if n.startswith("telemetry.")]
        fehler += ["Geheimnis an %s: %s" % (n, z["schluessel"]) for n, z in wert["ziele"].items() if z["schluessel"] != geheimnis]
        return fehler

    def schreiben(self, vorlage, uid="1000", name="erststart.json", vorgabe=None, verweis=False):
        with tempfile.TemporaryDirectory() as t0:
            t = os.path.realpath(t0)
            etc = os.path.join(t, "etc")
            vl = os.path.join(t, "vorlage")
            os.makedirs(vl)
            if vorgabe is not None:
                # the default of the firm exists already (not at the first install): as text, or as value in JSON; `verweis` makes it a link
                os.makedirs(etc)
                ziel = os.path.join(t, "vorgabe-echt.json") if verweis else os.path.join(etc, "vorgabe.json")
                with open(ziel, "w", encoding="utf-8") as d:
                    d.write(vorgabe if isinstance(vorgabe, str) else json.dumps(vorgabe))
                if verweis:
                    os.symlink(ziel, os.path.join(etc, "vorgabe.json"))
            with open(os.path.join(vl, name), "w", encoding="utf-8") as d:
                json.dump(vorlage, d)
            journal = os.path.join(t, "journal")
            kopf = _journal_kopf(journal) + f"id() {{ printf '%s\\n' {shlex.quote(uid)}; }}\nETCW={shlex.quote(etc)}\nVORLAGE={shlex.quote(vl)}\nnutzer=nutzer1\n"
            r = subprocess.run(["sh", "-c", kopf + self.block + "halter_json"], capture_output=True, text=True, check=False)
            self.journal = _journal(journal)
            if r.returncode != 0:
                self.assertFalse(os.path.exists(os.path.join(etc, "halter.json")))
                return None, r.returncode
            pfad = os.path.join(etc, "halter.json")
            self.assertEqual(os.stat(pfad).st_mode & 0o7777, 0o644)
            self.assertEqual(sorted(os.listdir(etc)), sorted(["halter.json"] + (["vorgabe.json"] if vorgabe is not None else [])),
                             "no temporary file stays behind")
            with open(pfad, "rb") as d:
                return d.read(), 0

    def test_the_file_is_the_reference_in_canonical_form(self):
        roh, rc = self.schreiben(self.vorlage)
        self.assertEqual(rc, 0)
        wert, weg = self.ref.halter_konfig(self.vorlage, 1000)
        self.assertEqual(weg, 0)
        self.assertEqual(roh, (json.dumps(wert, sort_keys=True, separators=(",", ":"), ensure_ascii=False) + "\n").encode())
        self.assertEqual(self.journal, [])

    def test_the_first_start_profile_gives_two_paths_and_the_switch(self):
        # Addendum first start: from the profile in the package, two paths at the model host and the switch for exactly these two
        wert = json.loads(self.schreiben(self.vorlage)[0])
        self.assertEqual(self.erststart_fehler(wert), [])
        self.assertEqual(sorted(wert["ziele"]), self.GEBUNDEN)
        # counter-check: the demo settings as template give the eight paths at both model hosts (seven measured and GET /meta), so the case is red
        roh, rc = self.schreiben(self.vorfuehrung)
        self.assertEqual(rc, 0)
        gegen = json.loads(roh)
        self.assertEqual(len(gegen["ziele"][self.MODELL_HOST]["pfade"]), 8)
        self.assertEqual(self.erststart_fehler(gegen), ["pfade an %s: 8" % h for h in self.MODELL_HOSTS])
        self.assertEqual(gegen, self.ref.halter_konfig(self.vorfuehrung, 1000)[0])

    def test_step_2c_reads_only_the_first_start_profile(self):
        # the demo settings next to it are never the template of halter.json: without erststart.json no file is written
        self.assertEqual(self.schreiben(self.vorlage, name="einstellungen.json")[1], 1)
        self.assertIn('[ -f "$VORLAGE/erststart.json" ] || return 1', self.block)
        self.assertNotIn("einstellungen.json", self.block)
        self.assertEqual(self.ref.HALTER_VORLAGE, "/usr/share/werkbank/probelauf/erststart.json")

    def test_the_switch_never_names_a_rule_outside_pfade(self):
        # the switch opens no path: a model host without POST /chat/completions gets the switch only for GET /models, without rule no field
        v = json.loads(json.dumps(self.vorlage))
        nz = [x for x in v["routen"][0]["netzziele"] if x["host"] == self.MODELL_HOST][0]
        nz["pfade"] = [{"methode": "GET", "pfad": "/models"}]
        wert = json.loads(self.schreiben(v)[0])
        self.assertEqual(wert["ziele"][self.MODELL_HOST]["erststart_antwortform"], ["GET /models"])
        self.assertEqual(wert, self.ref.halter_konfig(v, 1000)[0])
        nz["pfade"] = [{"methode": "GET", "pfad": "/anderes"}]
        wert = json.loads(self.schreiben(v)[0])
        self.assertNotIn("erststart_antwortform", wert["ziele"][self.MODELL_HOST])
        self.assertEqual(wert, self.ref.halter_konfig(v, 1000)[0])

    def test_the_package_delivers_the_first_start_profile(self):
        liste = lesen(os.path.join(HIER, PLATTFORM, "lieferumfang.txt"))
        self.assertIn("daten usr/share/werkbank/probelauf/erststart.json datei:spec/einstellungen/erststart.json\n", liste)
        self.assertIn("daten usr/share/werkbank/probelauf/einstellungen.json datei:spec/einstellungen/vorfuehrung.json\n", liste)

    def test_the_rules_of_the_template_stay_unchanged(self):
        # F12: the path rules (also those of api.github.com) come from the template as they are; this step changes none
        wert = json.loads(self.schreiben(self.vorlage)[0])
        for route in self.vorlage["routen"]:
            for nz in route["netzziele"]:
                if route["art"] != "cloud" or nz["schluessel"] is not True:
                    self.assertNotIn(nz["host"], wert["ziele"])
                    continue
                z = wert["ziele"][nz["host"]]
                self.assertEqual(z["pfade"], [f"{r['methode']} {r['pfad']}" for r in nz["pfade"]])
                self.assertEqual(z["schluessel"], "anmeldung." + route["schluessel"])
        self.assertEqual(wert["rollen"], {"bruecke": "wb-bruecke", "hub": "wb-hub"})
        self.assertEqual(wert["konten"], {"1000": {"person": None}})
        self.assertEqual((wert["server"], wert["kids"]), ({}, {}))

    def test_the_file_passes_the_contract_of_the_holder(self):
        sys.path.insert(0, os.path.join(RUST, "spec", "halter"))
        import importlib
        pruefen = importlib.import_module("pruefen")
        # addendum Business: also the file with the admin switch, whose targets name anmeldung.copilot.eingeschraenkt
        mit_schalter = json.loads(json.dumps(self.vorlage))
        mit_schalter["routen"][0]["eingeschraenktes_token"] = True
        for vorlage in (self.vorlage, mit_schalter):
            self.vertrag_des_halters(pruefen, vorlage)

    def vertrag_des_halters(self, pruefen, vorlage):
        roh, _ = self.schreiben(vorlage)
        group = "root:x:0:\nnutzer1:x:1000:\nwb-bruecke:x:991:\nwb-hub:x:992:\n"
        passwd = "root:x:0:0:root:/root:/bin/sh\nnutzer1:x:1000:1000::/srv/beispiel/heim/nutzer1:/bin/sh\n"
        fall = {"form": "konfig", "umgebung": {"uid": 1000, "group": group, "passwd": passwd}}
        try:
            import jsonschema
        except ImportError:
            pruefer = None
        else:
            schema = json.loads(open(os.path.join(RUST, "spec", "halter", "halter.schema.json"), encoding="utf-8").read())
            pruefer = {"konfig": jsonschema.Draft202012Validator(dict(schema, **{"$ref": "#/$defs/konfig"}))}
        ist = pruefen.konfig_referenz(fall, roh, pruefer)
        if pruefer is None:
            self.assertEqual(ist, "BAU")
            self.assertIsNone(pruefen.rollengruppen(json.loads(roh), fall["umgebung"]))
        else:
            self.assertIsNone(ist)

    def test_a_target_without_identifier_or_rule_is_left_out_with_a_line(self):
        v = json.loads(json.dumps(self.vorlage))
        nz = v["routen"][0]["netzziele"]
        nz.append({"host": "Gross.Example", "port": 443, "zugriff": "kopf-einsetzen", "schluessel": True,
                   "pfade": [{"methode": "GET", "pfad": "/a"}]})
        nz.append({"host": "nur-put.example", "port": 443, "zugriff": "kopf-einsetzen", "schluessel": True,
                   "pfade": [{"methode": "PUT", "pfad": "/a"}]})
        roh, rc = self.schreiben(v)
        self.assertEqual(rc, 0)
        wert = json.loads(roh)
        self.assertNotIn("Gross.Example", wert["ziele"])
        self.assertNotIn("nur-put.example", wert["ziele"])
        self.assertEqual(wert, self.ref.halter_konfig(v, 1000)[0])
        self.assertEqual(self.journal, ["werkbank: halter.json: Netzziele ausgelassen: 2"])

    def test_both_plans_bind_the_device_token_without_the_switch(self):
        # addendum Business: the targets of both plans; the key only at the exact hosts, never at telemetry or a subdomain form; without
        # the admin switch every target names the device token, as before
        wert = json.loads(self.schreiben(self.vorlage)[0])
        self.assertEqual(self.ziel_fehler(wert), [])
        self.assertEqual(wert["ziele"][self.BUSINESS_HOST]["pfade"], wert["ziele"][self.MODELL_HOST]["pfade"])
        self.assertEqual(wert, self.ref.halter_konfig(self.vorlage, 1000)[0])
        # counter-check of the case itself: a key at telemetry, at the subdomain form, a missing plan each give a fault
        for aendern, erwartet in [
            (lambda nz: nz.append({"host": "telemetry.business.githubcopilot.com", "port": 443, "zugriff": "kopf-einsetzen",
                                   "schluessel": True, "pfade": [{"methode": "POST", "pfad": "/telemetry"}]}), "Telemetrie"),
            (lambda nz: nz.remove(next(x for x in nz if x["host"] == self.BUSINESS_HOST)), "Ziele"),
            (lambda nz: nz.remove(next(x for x in nz if x["host"] == self.MODELL_HOST)), "Ziele"),
        ]:
            v = json.loads(json.dumps(self.vorlage))
            aendern(v["routen"][0]["netzziele"])
            fehler = self.ziel_fehler(json.loads(self.schreiben(v)[0]))
            self.assertTrue(any(f.startswith(erwartet) for f in fehler), fehler)
        # a subdomain form never becomes a target of the holder: it has no identifier form, so it is left out with a line
        v = json.loads(json.dumps(self.vorlage))
        v["routen"][0]["netzziele"].append({"host": "*.business.githubcopilot.com", "port": 443, "zugriff": "kopf-einsetzen",
                                            "schluessel": True, "pfade": [{"methode": "POST", "pfad": "/chat/completions"}]})
        wert = json.loads(self.schreiben(v)[0])
        self.assertEqual(self.ziel_fehler(wert), [])
        self.assertEqual(self.journal, ["werkbank: halter.json: Netzziele ausgelassen: 1"])

    def test_the_admin_switch_names_only_the_restricted_token(self):
        # addendum Business: with eingeschraenktes_token true every target of the route names the restricted token, none the device token;
        # whether the secret exists decides the holder (halter.kein_schluessel, fail closed), never this step
        v = json.loads(json.dumps(self.vorlage))
        v["routen"][0]["eingeschraenktes_token"] = True
        wert = json.loads(self.schreiben(v)[0])
        self.assertEqual(self.ziel_fehler(wert, "anmeldung.copilot.eingeschraenkt"), [])
        self.assertEqual(self.erststart_fehler(wert), [])
        self.assertEqual(wert, self.ref.halter_konfig(v, 1000)[0])
        self.assertEqual(self.journal, [])
        # false is the default: the same file as without the field
        v["routen"][0]["eingeschraenktes_token"] = False
        self.assertEqual(self.schreiben(v)[0], self.schreiben(self.vorlage)[0])
        # counter-check: the switch ignored or a fallback to the device token each give a fault at every target
        self.assertEqual(len(self.ziel_fehler(wert, "anmeldung.copilot")), len(self.GEBUNDEN))

    def test_a_switch_that_is_no_boolean_never_falls_back_to_the_device_token(self):
        # a value outside true and false (also 1 and "true") drops every target of the route with a line: no target, no token, fail closed
        for wert in (1, 0, "true", None, [True]):
            v = json.loads(json.dumps(self.vorlage))
            v["routen"][0]["eingeschraenktes_token"] = wert
            roh, rc = self.schreiben(v)
            self.assertEqual(rc, 0, wert)
            erg = json.loads(roh)
            self.assertEqual(erg["ziele"], {}, wert)
            self.assertEqual(erg, self.ref.halter_konfig(v, 1000)[0], wert)
            self.assertEqual(self.journal, ["werkbank: halter.json: Netzziele ausgelassen: %d" % len(self.GEBUNDEN)], wert)

    def test_a_broken_template_or_uid_writes_no_file(self):
        self.assertEqual(self.schreiben({"routen": "kaputt"})[1], 1)
        self.assertEqual(self.schreiben(self.vorlage, uid="10a")[1], 1)

    # Decision of the orchestrator, 18.12.2026: the key of the company gateway lies with the holder (anmeldung.gateway); halter.json gets
    # the target of the gateway from the https ziel of the route lokal of /etc/werkbank/vorgabe.json, when that file exists.
    GATEWAY = "gw.firma.example"

    def vorgabe_mit(self, ziel):
        v = json.loads(json.dumps(self.vorlage))
        lokal = next(r for r in v["routen"] if r["schluessel"] == "lokal")
        lokal["ziel"] = ziel
        return v

    def test_the_gateway_target_comes_from_the_https_ziel_of_the_default(self):
        for ziel, port, praefix in [("https://gw.firma.example:8443/v1", 8443, ""), ("https://gw.firma.example:443/api/intern/v1", 443, "/api/intern")]:
            vorgabe = self.vorgabe_mit(ziel)
            roh, rc = self.schreiben(self.vorlage, vorgabe=vorgabe)
            self.assertEqual(rc, 0)
            wert = json.loads(roh)
            self.assertEqual(wert["ziele"][self.GATEWAY], {
                "host": self.GATEWAY, "port": port, "tls": True, "praefix": praefix, "kopf": "authorization", "vorsatz": "Bearer ",
                "schluessel": "anmeldung.gateway", "pfade": ["GET /v1/models", "POST /v1/chat/completions"]})
            self.assertEqual(sorted(wert["ziele"]), sorted(self.GEBUNDEN + [self.GATEWAY]))
            self.assertEqual(wert, self.ref.halter_konfig(self.vorlage, 1000, vorgabe)[0])
            self.assertEqual(roh, (json.dumps(wert, sort_keys=True, separators=(",", ":"), ensure_ascii=False) + "\n").encode())
            self.assertEqual(self.journal, [])
            # the cloud targets and the rest stay as without the default
            ohne = json.loads(self.schreiben(self.vorlage)[0])
            gleich = {n: z for n, z in wert["ziele"].items() if n != self.GATEWAY}
            self.assertEqual(gleich, ohne["ziele"])
            self.assertEqual({k: v for k, v in wert.items() if k != "ziele"}, {k: v for k, v in ohne.items() if k != "ziele"})

    def test_no_target_without_a_default_or_a_https_ziel(self):
        # the first install (no vorgabe.json), the loopback route and a default that is no JSON or has no route lokal: the file as before
        ohne = self.schreiben(self.vorlage)[0]
        self.assertEqual(self.schreiben(self.vorlage, vorgabe=self.vorgabe_mit("http://127.0.0.1:11434/v1"))[0], ohne)
        self.assertEqual(self.schreiben(self.vorlage, vorgabe="not json")[0], ohne)
        self.assertEqual(self.schreiben(self.vorlage, vorgabe=[1, 2])[0], ohne)
        self.assertEqual(self.schreiben(self.vorlage, vorgabe={"routen": "kaputt"})[0], ohne)
        self.assertEqual(self.schreiben(self.vorlage, vorgabe={"routen": [{"schluessel": "andere", "ziel": "https://gw.firma.example:443/v1"}]})[0], ohne)
        self.assertEqual(self.schreiben(self.vorlage, vorgabe={"routen": [{"schluessel": "lokal", "ziel": 7}]})[0], ohne)
        self.assertEqual(self.journal, [])
        # a link in place of the file is not read
        self.assertEqual(self.schreiben(self.vorlage, vorgabe=self.vorgabe_mit("https://gw.firma.example:8443/v1"), verweis=True)[0], ohne)

    def test_a_gateway_host_that_cannot_be_a_name_is_left_out_with_a_line(self):
        for ziel in ["https://GW.firma.example:8443/v1", "https://api.github.com:443/v1", "https://gw.firma.example:70000/v1",
                     "https://" + "a" * 70 + ".example:443/v1", "https://gw.firma.example:443/../v1"]:
            vorgabe = self.vorgabe_mit(ziel)
            roh, rc = self.schreiben(self.vorlage, vorgabe=vorgabe)
            self.assertEqual(rc, 0, ziel)
            wert = json.loads(roh)
            self.assertEqual(sorted(wert["ziele"]), self.GEBUNDEN, ziel)
            self.assertEqual(wert, self.ref.halter_konfig(self.vorlage, 1000, vorgabe)[0], ziel)
            self.assertEqual(self.journal, ["werkbank: halter.json: Netzziele ausgelassen: 1"], ziel)
            self.assertEqual(self.ref.halter_konfig(self.vorlage, 1000, vorgabe)[1], 1, ziel)

    def test_the_gateway_target_passes_the_contract_of_the_holder(self):
        sys.path.insert(0, os.path.join(RUST, "spec", "halter"))
        import importlib
        pruefen = importlib.import_module("pruefen")
        roh, _ = self.schreiben(self.vorlage, vorgabe=self.vorgabe_mit("https://gw.firma.example:8443/api/v1"))
        group = "root:x:0:\nnutzer1:x:1000:\nwb-bruecke:x:991:\n"
        passwd = "root:x:0:0:root:/root:/bin/sh\nnutzer1:x:1000:1000::/srv/beispiel/heim/nutzer1:/bin/sh\n"
        fall = {"form": "konfig", "umgebung": {"uid": 1000, "group": group, "passwd": passwd}}
        try:
            import jsonschema
        except ImportError:
            pruefer = None
        else:
            schema = json.loads(open(os.path.join(RUST, "spec", "halter", "halter.schema.json"), encoding="utf-8").read())
            pruefer = {"konfig": jsonschema.Draft202012Validator(dict(schema, **{"$ref": "#/$defs/konfig"}))}
        ist = pruefen.konfig_referenz(fall, roh, pruefer)
        self.assertEqual(ist, "BAU" if pruefer is None else None)

    def test_step_2c_reads_the_default_only_as_a_plain_file(self):
        self.assertIn('[ -f "$ETCW/vorgabe.json" ] && [ ! -L "$ETCW/vorgabe.json" ]', self.block)


class VorgabeJson(unittest.TestCase):
    """Addendum "Vorgabe der Firma": step 2d of postinst writes /etc/werkbank/vorgabe.json as a copy of the first-start profile."""

    @classmethod
    def setUpClass(cls):
        text = lesen(os.path.join(HIER, PLATTFORM, "postinst"))
        cls.block = text[text.index("# --- vorgabe.json begin"):text.index("# --- vorgabe.json end")]
        cls.profil = lesen(os.path.join(RUST, "spec", "einstellungen", "erststart.json"))

    def schreiben(self, mit_profil=True, gateway=None, vorher=None):
        """gateway: None (GATEWAY not set), "fehlt" (a path without a file), or the exit code of a stand-in that notes its
        arguments in the file `aufruf` and writes nothing. vorher: the text of an old vorgabe.json."""
        with tempfile.TemporaryDirectory() as t0:
            t = os.path.realpath(t0)
            etc, vl, bin_ = os.path.join(t, "etc"), os.path.join(t, "vorlage"), os.path.join(t, "bin")
            os.makedirs(vl)
            os.makedirs(bin_)
            if mit_profil:
                with open(os.path.join(vl, "erststart.json"), "w", encoding="utf-8") as d:
                    d.write(self.profil)
            if vorher is not None:
                os.makedirs(etc)
                with open(os.path.join(etc, "vorgabe.json"), "w", encoding="utf-8") as d:
                    d.write(vorher)
            kopf_gw = ""
            aufruf = os.path.join(t, "aufruf")
            if gateway == "fehlt":
                kopf_gw = f"GATEWAY={shlex.quote(os.path.join(t, 'kein-gateway'))}\n"
            elif gateway is not None:
                gw = os.path.join(t, "werkbank-gateway")
                with open(gw, "w", encoding="utf-8") as d:
                    d.write(f'#!/bin/sh\nprintf "%s\\n" "$*" > {shlex.quote(aufruf)}\nexit {int(gateway)}\n')
                os.chmod(gw, 0o755)
                kopf_gw = f"GATEWAY={shlex.quote(gw)}\n"
            # stand-ins: `install` without -o/-g and `chown` (a test is no root)
            with open(os.path.join(bin_, "install"), "w", encoding="utf-8") as d:
                d.write('#!/bin/sh\nargs=""\nwhile [ $# -gt 0 ]; do case "$1" in -o|-g) shift 2;; *) args="$args $1"; shift;; esac; done\nexec /usr/bin/install $args\n')
            os.chmod(os.path.join(bin_, "install"), 0o755)
            with open(os.path.join(bin_, "chown"), "w", encoding="utf-8") as d:
                d.write("#!/bin/sh\nexit 0\n")
            os.chmod(os.path.join(bin_, "chown"), 0o755)
            kopf = f"ETCW={shlex.quote(etc)}\nVORLAGE={shlex.quote(vl)}\n" + kopf_gw
            r = subprocess.run(["sh", "-c", kopf + self.block + "vorgabe_json"], capture_output=True, text=True, check=False,
                               env={"PATH": bin_ + ":/usr/bin:/bin"})
            self.aufruf = lesen(aufruf) if os.path.exists(aufruf) else None
            pfad = os.path.join(etc, "vorgabe.json")
            if not os.path.exists(pfad):
                return r.returncode, None, None
            self.assertEqual(sorted(os.listdir(etc)), ["vorgabe.json"], "no temporary file stays behind")
            return r.returncode, lesen(pfad), os.stat(pfad).st_mode & 0o7777

    def test_the_gateway_command_renews_the_default_and_keeps_the_gateway(self):
        # werkbank-gateway erneuern succeeds: the block writes no copy of its own over its result
        alt = self.profil.replace("http://127.0.0.1:11434/v1", "https://gw.example:8443/v1")
        self.assertNotEqual(alt, self.profil)
        rc, inhalt, _ = self.schreiben(gateway=0, vorher=alt)
        self.assertEqual((rc, inhalt, self.aufruf), (0, alt, "erneuern\n"))

    def test_without_the_gateway_command_or_when_it_fails_the_copy_follows(self):
        alt = self.profil.replace("http://127.0.0.1:11434/v1", "https://gw.example:8443/v1")
        for gw in (None, "fehlt", 1, 74):
            rc, inhalt, modus = self.schreiben(gateway=gw, vorher=alt)
            self.assertEqual((rc, inhalt, modus), (0, self.profil, 0o644), gw)
            self.assertEqual(self.aufruf, None if gw in (None, "fehlt") else "erneuern\n", gw)

    def test_when_another_call_holds_the_lock_of_the_gateway_command_no_copy_follows(self):
        # 75: `werkbank-gateway setzen` holds the lock; a copy would write past it, so the old default stays and rc is 1 (journal line)
        alt = self.profil.replace("http://127.0.0.1:11434/v1", "https://gw.example:8443/v1")
        rc, inhalt, modus = self.schreiben(gateway=75, vorher=alt)
        self.assertEqual((rc, inhalt, modus, self.aufruf), (1, alt, 0o644, "erneuern\n"))
        # without an old default the same: no file
        self.assertEqual(self.schreiben(gateway=75), (1, None, None))
        # the codes next to it still give the copy
        for gw in (74, 76):
            self.assertEqual(self.schreiben(gateway=gw, vorher=alt)[:2], (0, self.profil), gw)

    def test_the_gateway_command_is_the_one_of_the_package(self):
        text = lesen(os.path.join(HIER, PLATTFORM, "postinst"))
        self.assertIn("\nGATEWAY=/usr/bin/werkbank-gateway\n", text)
        self.assertLess(text.index("\nGATEWAY="), text.index("# --- vorgabe.json begin"))
        positiv = lesen(os.path.join(HIER, PLATTFORM, "lieferumfang.txt"))
        self.assertIn("\nprogramm usr/bin/werkbank-gateway bin:lauf:werkbank-gateway\n", positiv)
        # the command is never called with a user, a path or a value from postinst
        self.assertEqual(re.findall(r'"\$GATEWAY" [a-z][^\n]*', self.block), ['"$GATEWAY" erneuern >/dev/null 2>&1 || vj_rc=$?'])

    def test_the_default_is_the_profile_with_mode_0644(self):
        rc, inhalt, modus = self.schreiben()
        self.assertEqual((rc, inhalt, modus), (0, self.profil, 0o644))
        # the default carries the targets of both plans; the key never at telemetry
        ziele = {z["host"]: z for z in json.loads(inhalt)["routen"][0]["netzziele"]}
        self.assertTrue(ziele["api.business.githubcopilot.com"]["schluessel"])
        self.assertFalse(ziele["telemetry.business.githubcopilot.com"]["schluessel"])

    def test_without_the_profile_no_default_is_written(self):
        self.assertEqual(self.schreiben(mit_profil=False), (1, None, None))
        self.assertNotIn("einstellungen.json", self.block)

    def test_purge_removes_the_default(self):
        self.assertIn("/etc/werkbank/vorgabe.json", lesen(os.path.join(HIER, PLATTFORM, "postrm")))

    def test_purge_removes_the_lock_file_of_the_gateway_command_before_the_folder(self):
        text = lesen(os.path.join(HIER, PLATTFORM, "postrm"))
        zeile = next(z for z in text.splitlines() if z.strip().startswith("rm -f /etc/werkbank/lauf.json"))
        self.assertIn(" /etc/werkbank/gateway.lock", zeile)
        self.assertLess(text.index(zeile), text.index("rmdir /etc/werkbank 2>/dev/null"))


    def test_purge_removes_the_temporary_files_of_a_killed_postinst_so_the_folder_can_go(self):
        """Mechanism 2 (decision of the orchestrator, 21.12.2026): `.<name>.json.XXXXXX` left by a run that died between `mktemp` and `mv` would keep
        `rmdir /etc/werkbank` from removing the folder; only files of that form go, a file of another form stays."""
        text = lesen(os.path.join(HIER, PLATTFORM, "postrm"))
        zeile = next(z.strip() for z in text.splitlines() if z.strip().startswith("find /etc/werkbank -maxdepth 1"))
        self.assertLess(text.index(zeile), text.index("rmdir /etc/werkbank 2>/dev/null"))
        with tempfile.TemporaryDirectory() as t0:
            ordner = os.path.join(t0, "werkbank")
            os.makedirs(ordner)
            for n in (".lauf.json.a1B2c3", ".kern.json.xYz789", ".halter.json.QqQqQq", "eigene-datei", ".verborgen"):
                with open(os.path.join(ordner, n), "w") as d:
                    d.write("x\n")
            os.makedirs(os.path.join(ordner, ".ordner.json.abcdef"))
            r = subprocess.run(["sh", "-c", zeile.replace("/etc/werkbank", ordner)], capture_output=True, text=True, check=False)
            self.assertEqual(r.returncode, 0, r.stderr)
            self.assertEqual(sorted(os.listdir(ordner)), [".ordner.json.abcdef", ".verborgen", "eigene-datei"])


class Altmodell(unittest.TestCase):
    """Decision of the orchestrator, 29.11.2026: at an upgrade postinst calls `werkbank-gateway raeumen` after step 2d, which takes the
    old fixed model gpt-6-luna of the route copilot out of the working copy; never at the first install."""

    @classmethod
    def setUpClass(cls):
        cls.text = lesen(os.path.join(HIER, PLATTFORM, "postinst"))
        cls.block = cls.text[cls.text.index("# --- altmodell begin"):cls.text.index("# --- altmodell end")]

    def lauf(self, vorher, gateway=None):
        """vorher: the second argument of `postinst configure` ("" at the first install). gateway: None (GATEWAY not set),
        "fehlt" (a path without a file) or the exit code of a stand-in that notes its arguments. The journal: the lines of `log`."""
        with tempfile.TemporaryDirectory() as t0:
            t = os.path.realpath(t0)
            aufruf, journal = os.path.join(t, "aufruf"), os.path.join(t, "journal")
            kopf = f'log() {{ printf "%s\\n" "$1" >> {shlex.quote(journal)}; return 0; }}\n'
            if gateway == "fehlt":
                kopf += f"GATEWAY={shlex.quote(os.path.join(t, 'kein-gateway'))}\n"
            elif gateway is not None:
                gw = os.path.join(t, "werkbank-gateway")
                with open(gw, "w", encoding="utf-8") as d:
                    d.write(f'#!/bin/sh\nprintf "%s\\n" "$*" >> {shlex.quote(aufruf)}\necho text\nexit {int(gateway)}\n')
                os.chmod(gw, 0o755)
                kopf += f"GATEWAY={shlex.quote(gw)}\n"
            r = subprocess.run(["sh", "-c", kopf + self.block + 'altmodell "$1"', "postinst", vorher], capture_output=True,
                               text=True, check=False, env={"PATH": "/usr/bin:/bin"})
            return (r.returncode, r.stdout, lesen(aufruf) if os.path.exists(aufruf) else None,
                    lesen(journal).splitlines() if os.path.exists(journal) else [])

    def test_at_an_upgrade_the_command_clears_and_postinst_adds_no_line(self):
        # the command writes its own journal line when it clears; rc 0 also when the situation is another one
        self.assertEqual(self.lauf("0.1.0", gateway=0), (0, "", "raeumen\n", []))

    def test_at_the_first_install_nothing_is_called(self):
        for gw in (0, 66, "fehlt", None):
            self.assertEqual(self.lauf("", gateway=gw), (0, "", None, []), gw)

    def test_a_situation_the_command_cannot_check_is_one_fixed_line_and_never_stops(self):
        for code in (1, 64, 66, 67, 72, 74, 75, 77, 78):
            self.assertEqual(self.lauf("0.1.0", gateway=code),
                             (0, "", "raeumen\n", ["werkbank: altes Modell der Route copilot nicht geprueft, Code %d" % code]), code)
        for gw in ("fehlt", None):
            self.assertEqual(self.lauf("0.1.0", gateway=gw), (0, "", None, ["werkbank: altes Modell der Route copilot nicht geprueft"]), gw)

    def test_the_call_follows_step_2d_and_names_no_user_path_or_value(self):
        self.assertEqual(re.findall(r'"\$GATEWAY" [a-z][^\n]*', self.block), ['"$GATEWAY" raeumen >/dev/null 2>&1 || am_rc=$?'])
        # once, with the second argument of postinst, after the default of step 2d and before the restart of step 4b
        aufrufe = [z for z in self.text.splitlines() if z.startswith("altmodell ")]
        self.assertEqual(aufrufe, ['altmodell "${2:-}"'])
        stelle = self.text.index('\naltmodell "${2:-}"\n')
        self.assertLess(self.text.index('\nvorgabe_json || log "werkbank: vorgabe.json nicht geschrieben"\n'), stelle)
        self.assertLess(stelle, self.text.index('[ -z "${2:-}" ] && erstinstallation=1'))
        for zeile in re.findall(r'log "([^"]*)"', self.block):
            self.assertNotIn("/", zeile)


class Rollengruppe(unittest.TestCase):
    """Addendum "Rolle aus der Gruppe": step 1b of postinst (the group wb-bruecke and dpkg-statoverride) and its part in postrm purge."""

    @classmethod
    def setUpClass(cls):
        text = open(os.path.join(HIER, PLATTFORM, "postinst"), encoding="utf-8").read()
        cls.block = text[text.index("# --- rollengruppe begin"):text.index("# --- rollengruppe end")]
        rm = open(os.path.join(HIER, PLATTFORM, "postrm"), encoding="utf-8").read()
        cls.rm_block = rm[rm.index("# --- rolle begin"):rm.index("# --- rolle end")]
        cls.raeumen = rm[rm.index("ABLAGE_RAEUMEN='") + len("ABLAGE_RAEUMEN='"):rm.index("\nexit 0'") + len("\nexit 0")]

    def lauf(self, group, passwd="root:x:0:0:root:/root:/bin/sh\nnutzer1:x:1000:1000::/srv/beispiel/heim/nutzer1:/bin/sh\n",
             override="", override_rc=0):
        """Runs step 1b against made-up files; returns (calls, journal, group afterwards, mark there)."""
        with tempfile.TemporaryDirectory() as t0:
            t = os.path.realpath(t0)
            g, p, aufrufe, journal = (os.path.join(t, n) for n in ("group", "passwd", "aufrufe", "journal"))
            daten = os.path.join(t, "daten")
            with open(g, "w") as d:
                d.write(group)
            with open(p, "w") as d:
                d.write(passwd)
            kopf = _journal_kopf(journal) + (
                f"addgroup() {{ echo \"addgroup $*\" >> {shlex.quote(aufrufe)}; printf 'wb-bruecke:x:990:\\n' >> {shlex.quote(g)}; }}\n"
                f"dpkg_statoverride() {{ echo \"dpkg-statoverride $*\" >> {shlex.quote(aufrufe)}; "
                f"if [ \"$1\" = --list ]; then printf '%s' {shlex.quote(override)}; return 0; fi; return {override_rc}; }}\n"
                f"DATEN={shlex.quote(daten)}\n")
            block = self.block.replace("GROUP_DATEI=/etc/group", f"GROUP_DATEI={shlex.quote(g)}") \
                .replace("PASSWD_DATEI=/etc/passwd", f"PASSWD_DATEI={shlex.quote(p)}") \
                .replace("dpkg-statoverride", "dpkg_statoverride")
            r = subprocess.run(["sh", "-c", kopf + block + "rollengruppe"], capture_output=True, text=True, check=False)
            self.assertEqual(r.returncode, 0, r.stderr)
            with open(g) as d:
                nachher = d.read()
            marke = os.path.join(daten, "rollengruppe-angelegt")
            marke_text = open(marke).read() if os.path.exists(marke) else None
            return _journal(aufrufe), _journal(journal), nachher, marke_text

    def test_a_missing_group_is_made_marked_and_the_program_set(self):
        aufrufe, journal, nachher, marke = self.lauf("root:x:0:\n")
        self.assertEqual(aufrufe, ["addgroup --system wb-bruecke", "dpkg-statoverride --list /usr/lib/werkbank/werkbank-modellweg",
                                   "dpkg-statoverride --update --add root wb-bruecke 2755 /usr/lib/werkbank/werkbank-modellweg"])
        self.assertEqual((journal, marke), ([], "wb-bruecke\n"))
        self.assertIn("wb-bruecke:x:990:", nachher)

    def test_a_good_existing_group_is_taken_without_a_mark(self):
        aufrufe, journal, _, marke = self.lauf("root:x:0:\nwb-bruecke:!:991:\n")
        self.assertNotIn("addgroup --system wb-bruecke", aufrufe)
        self.assertIn("dpkg-statoverride --update --add root wb-bruecke 2755 /usr/lib/werkbank/werkbank-modellweg", aufrufe)
        self.assertEqual((journal, marke), ([], None))

    def lauf_hub(self, group, passwd="root:x:0:0:root:/root:/bin/sh\n", override="", override_rc=0):
        """Runs step 1b for the hub (`rollengruppe wb-hub <program> <mark>`) against made-up files: (calls, journal, group afterwards, marks, mark text)."""
        with tempfile.TemporaryDirectory() as t0:
            t = os.path.realpath(t0)
            g, p, aufrufe, journal = (os.path.join(t, n) for n in ("group", "passwd", "aufrufe", "journal"))
            daten = os.path.join(t, "daten")
            with open(g, "w") as d:
                d.write(group)
            with open(p, "w") as d:
                d.write(passwd)
            kopf = _journal_kopf(journal) + (
                f"addgroup() {{ echo \"addgroup $*\" >> {shlex.quote(aufrufe)}; printf 'wb-hub:x:989:\\n' >> {shlex.quote(g)}; }}\n"
                f"dpkg_statoverride() {{ echo \"dpkg-statoverride $*\" >> {shlex.quote(aufrufe)}; "
                f"if [ \"$1\" = --list ]; then printf '%s' {shlex.quote(override)}; return 0; fi; return {override_rc}; }}\n"
                f"DATEN={shlex.quote(daten)}\n")
            block = self.block.replace("GROUP_DATEI=/etc/group", f"GROUP_DATEI={shlex.quote(g)}") \
                .replace("PASSWD_DATEI=/etc/passwd", f"PASSWD_DATEI={shlex.quote(p)}").replace("dpkg-statoverride", "dpkg_statoverride")
            r = subprocess.run(["sh", "-c", kopf + block + "rollengruppe wb-hub /usr/lib/werkbank/werkbank-mcp-hub rollengruppe-wb-hub-angelegt"],
                               capture_output=True, text=True, check=False)
            self.assertEqual(r.returncode, 0, r.stderr)
            with open(g) as d:
                nachher = d.read()
            marken = sorted(os.listdir(daten)) if os.path.isdir(daten) else []
            marke = os.path.join(daten, "rollengruppe-wb-hub-angelegt")
            inhalt = lesen(marke) if os.path.exists(marke) else None
            return _journal(aufrufe), _journal(journal), nachher, marken, inhalt

    def test_the_hub_gets_its_own_group_its_own_mark_and_its_own_program(self):
        aufrufe, journal, nachher, marken, inhalt = self.lauf_hub("root:x:0:\n")
        self.assertEqual(aufrufe, ["addgroup --system wb-hub", "dpkg-statoverride --list /usr/lib/werkbank/werkbank-mcp-hub",
                                   "dpkg-statoverride --update --add root wb-hub 2755 /usr/lib/werkbank/werkbank-mcp-hub"])
        self.assertEqual((journal, marken, inhalt), ([], ["rollengruppe-wb-hub-angelegt"], "wb-hub\n"))
        self.assertIn("wb-hub:x:989:", nachher)

    def test_a_good_existing_hub_group_is_taken_without_a_mark_and_a_bad_one_is_refused_with_code_25(self):
        aufrufe, journal, _, marken, _ = self.lauf_hub("wb-hub:!:991:\n")
        self.assertNotIn("addgroup --system wb-hub", aufrufe)
        self.assertIn("dpkg-statoverride --update --add root wb-hub 2755 /usr/lib/werkbank/werkbank-mcp-hub", aufrufe)
        self.assertEqual((journal, marken), ([], []))
        passwd = "root:x:0:0:root:/root:/bin/sh\ndienst:x:1002:991::/srv/beispiel/d:/usr/sbin/nologin\n"
        for group, pw, grund in (("wb-hub:x:991:nutzer1\n", None, "member"), ("wb-hub:$6$a$b:991:\n", None, "password"),
                                 ("wb-hub:x:1000:\n", None, "gid outside"), ("wb-hub:x:991:\n", passwd, "primary group")):
            with self.subTest(grund):
                aufrufe, journal, nachher, marken, _ = self.lauf_hub(group, **({"passwd": pw} if pw else {}))
                self.assertEqual((aufrufe, journal, nachher, marken), ([], ["werkbank: Rollengruppe wb-hub abgelehnt, Code 25"], group, []))

    def test_a_failure_of_the_hub_entry_is_code_26_and_the_bridge_mark_is_never_touched(self):
        _, journal, _, marken, _ = self.lauf_hub("wb-hub:x:991:\n", override_rc=2)
        self.assertEqual((journal, marken), (["werkbank: Rollenprogramm nicht gesetzt, Code 26"], []))

    def test_postinst_runs_the_function_once_for_the_bridge_without_parameters_and_once_for_the_hub(self):
        text = lesen(os.path.join(HIER, PLATTFORM, "postinst"))
        self.assertIn("# --- rollengruppe end\nrollengruppe\nrollengruppe wb-hub /usr/lib/werkbank/werkbank-mcp-hub rollengruppe-wb-hub-angelegt\n", text)

    def entfernen_hub(self, marken, override, delgroup_rc=0):
        with tempfile.TemporaryDirectory() as t0:
            t = os.path.realpath(t0)
            aufrufe, journal, daten = (os.path.join(t, n) for n in ("aufrufe", "journal", "daten"))
            os.makedirs(daten)
            for name, inhalt in marken.items():
                with open(os.path.join(daten, name), "w") as d:
                    d.write(inhalt)
            kopf = (f"logger() {{ shift 2; printf '%s\\n' \"$*\" >> {shlex.quote(journal)}; }}\n"
                    f"dpkg_statoverride() {{ echo \"dpkg-statoverride $*\" >> {shlex.quote(aufrufe)}; [ \"$1\" = --list ] && printf '%s' {shlex.quote(override)}; return 0; }}\n"
                    "getent() { return 0; }\n"
                    f"delgroup() {{ echo \"delgroup $*\" >> {shlex.quote(aufrufe)}; return {delgroup_rc}; }}\n"
                    f"DATEN={shlex.quote(daten)}\n")
            block = self.rm_block.replace("DATEN=/var/lib/werkbank\n", "").replace("dpkg-statoverride", "dpkg_statoverride")
            r = subprocess.run(["sh", "-c", kopf + block + "rolle_entfernen wb-hub /usr/lib/werkbank/werkbank-mcp-hub rollengruppe-wb-hub-angelegt"],
                               capture_output=True, text=True, check=False)
            self.assertEqual(r.returncode, 0, r.stderr)
            return _journal(aufrufe), _journal(journal)

    def test_purge_removes_the_hub_entry_and_the_hub_group_only_with_its_own_mark(self):
        gut = "root wb-hub 2755 /usr/lib/werkbank/werkbank-mcp-hub"
        aufrufe, journal = self.entfernen_hub({"rollengruppe-wb-hub-angelegt": "wb-hub\n"}, gut)
        self.assertEqual(aufrufe, ["dpkg-statoverride --list /usr/lib/werkbank/werkbank-mcp-hub",
                                   "dpkg-statoverride --remove /usr/lib/werkbank/werkbank-mcp-hub", "delgroup --system --only-if-empty wb-hub"])
        self.assertEqual(journal, [])
        # the mark of the bridge does not delete the hub group, and a foreign entry stays
        aufrufe, _ = self.entfernen_hub({"rollengruppe-angelegt": "wb-bruecke\n"}, "root root 0755 /usr/lib/werkbank/werkbank-mcp-hub")
        self.assertEqual(aufrufe, ["dpkg-statoverride --list /usr/lib/werkbank/werkbank-mcp-hub"])
        # a hub group with a member stays, with code 27
        _, journal = self.entfernen_hub({"rollengruppe-wb-hub-angelegt": "wb-hub\n"}, gut, delgroup_rc=1)
        self.assertEqual(journal, ["werkbank: Rollengruppe wb-hub bleibt, Code 27"])

    def test_postrm_purge_calls_the_removal_for_both_roles(self):
        text = lesen(os.path.join(HIER, PLATTFORM, "postrm"))
        self.assertIn("        rolle_entfernen\n        rolle_entfernen wb-hub /usr/lib/werkbank/werkbank-mcp-hub rollengruppe-wb-hub-angelegt\n", text)

    def test_a_group_of_another_form_is_refused_with_code_25_and_nothing_set(self):
        passwd = "root:x:0:0:root:/root:/bin/sh\nnutzer1:x:1000:1000::/srv/beispiel/heim/nutzer1:/bin/sh\n"
        for group, pw, grund in (("wb-bruecke:x:991:nutzer1\n", passwd, "member"),
                                 ("wb-bruecke:$6$a$b:991:\n", passwd, "password"),
                                 ("wb-bruecke:x:1000:\n", passwd, "gid outside 100 to 999"),
                                 ("wb-bruecke:x:0991:\n", passwd, "leading zero"),
                                 ("wb-bruecke:x:991:\nwb-bruecke:x:992:\n", passwd, "twice"),
                                 ("wb-bruecke:x:991:\n", passwd + "dienst:x:1002:991::/srv/beispiel/d:/usr/sbin/nologin\n", "primary group")):
            with self.subTest(grund):
                aufrufe, journal, nachher, marke = self.lauf("root:x:0:\n" + group, pw)
                self.assertEqual(aufrufe, [])
                self.assertEqual(journal, ["werkbank: Rollengruppe wb-bruecke abgelehnt, Code 25"])
                self.assertEqual((nachher, marke), ("root:x:0:\n" + group, None))

    def test_the_entry_of_statoverride_is_kept_replaced_or_reported(self):
        gut = "root wb-bruecke 2755 /usr/lib/werkbank/werkbank-modellweg"
        aufrufe, journal, _, _ = self.lauf("wb-bruecke:x:991:\n", override=gut)
        self.assertEqual(aufrufe, ["dpkg-statoverride --list /usr/lib/werkbank/werkbank-modellweg"])
        aufrufe, journal, _, _ = self.lauf("wb-bruecke:x:991:\n", override="root root 0755 /usr/lib/werkbank/werkbank-modellweg")
        self.assertEqual(aufrufe[1:], ["dpkg-statoverride --remove /usr/lib/werkbank/werkbank-modellweg",
                                       "dpkg-statoverride --update --add root wb-bruecke 2755 /usr/lib/werkbank/werkbank-modellweg"])
        _, journal, _, _ = self.lauf("wb-bruecke:x:991:\n", override_rc=2)
        self.assertEqual(journal, ["werkbank: Rollenprogramm nicht gesetzt, Code 26"])

    def entfernen(self, marke, override, delgroup_rc=0):
        with tempfile.TemporaryDirectory() as t0:
            t = os.path.realpath(t0)
            aufrufe, journal = os.path.join(t, "aufrufe"), os.path.join(t, "journal")
            daten = os.path.join(t, "daten")
            os.makedirs(daten)
            if marke is not None:
                with open(os.path.join(daten, "rollengruppe-angelegt"), "w") as d:
                    d.write(marke)
            kopf = (f"logger() {{ shift 2; printf '%s\\n' \"$*\" >> {shlex.quote(journal)}; }}\n"
                    f"dpkg_statoverride() {{ echo \"dpkg-statoverride $*\" >> {shlex.quote(aufrufe)}; [ \"$1\" = --list ] && printf '%s' {shlex.quote(override)}; return 0; }}\n"
                    "getent() { return 0; }\n"
                    f"delgroup() {{ echo \"delgroup $*\" >> {shlex.quote(aufrufe)}; return {delgroup_rc}; }}\n"
                    f"DATEN={shlex.quote(daten)}\n")
            block = self.rm_block.replace("DATEN=/var/lib/werkbank\n", "").replace("dpkg-statoverride", "dpkg_statoverride")
            r = subprocess.run(["sh", "-c", kopf + block + "rolle_entfernen"], capture_output=True, text=True, check=False)
            self.assertEqual(r.returncode, 0, r.stderr)
            return _journal(aufrufe), _journal(journal)

    def test_purge_removes_the_own_entry_and_the_marked_group_only(self):
        gut = "root wb-bruecke 2755 /usr/lib/werkbank/werkbank-modellweg"
        aufrufe, journal = self.entfernen("wb-bruecke\n", gut)
        self.assertEqual(aufrufe, ["dpkg-statoverride --list /usr/lib/werkbank/werkbank-modellweg",
                                   "dpkg-statoverride --remove /usr/lib/werkbank/werkbank-modellweg",
                                   "delgroup --system --only-if-empty wb-bruecke"])
        self.assertEqual(journal, [])
        # a foreign entry and a group from before the installation (no mark) stay
        aufrufe, _ = self.entfernen(None, "root root 0755 /usr/lib/werkbank/werkbank-modellweg")
        self.assertEqual(aufrufe, ["dpkg-statoverride --list /usr/lib/werkbank/werkbank-modellweg"])
        # a group with a member stays, with code 27
        _, journal = self.entfernen("wb-bruecke\n", gut, delgroup_rc=1)
        self.assertEqual(journal, ["werkbank: Rollengruppe wb-bruecke bleibt, Code 27"])

    def test_purge_clears_the_chain_folder_of_the_holder(self):
        # F16: protokoll/ goes with the store, and with it halter/ and agent-workbench/; something foreign under .local/state stays
        with tempfile.TemporaryDirectory() as t0:
            heim = os.path.join(os.path.realpath(t0), "heim")
            h = os.path.join(heim, ".local", "state", "agent-workbench", "halter")
            for o in ("geheim", "protokoll"):
                os.makedirs(os.path.join(h, o))
                os.chmod(os.path.join(h, o), 0o700)
            for n, inhalt in (("geheim/anmeldung.copilot", "hgx-marke\n"), ("protokoll/halter-2026-11.jsonl", "{}\n"),
                              ("protokoll/halter.anker.jsonl", "{}\n")):
                with open(os.path.join(h, n), "w") as d:
                    d.write(inhalt)
            os.makedirs(os.path.join(heim, ".local", "state", "fremd"))
            r = subprocess.run(["sh", "-c", self.raeumen, "sh", heim], capture_output=True, text=True, check=False)
            self.assertEqual(r.returncode, 0, r.stderr)
            self.assertEqual(sorted(os.listdir(os.path.join(heim, ".local", "state"))), ["fremd"])
            # counter-check: a link instead of protokoll is not followed, and halter/ stays
            os.makedirs(os.path.join(h, "geheim"))
            ziel = os.path.join(os.path.realpath(t0), "ziel")
            os.makedirs(ziel)
            with open(os.path.join(ziel, "datei"), "w") as d:
                d.write("bleibt\n")
            os.symlink(ziel, os.path.join(h, "protokoll"))
            subprocess.run(["sh", "-c", self.raeumen, "sh", heim], capture_output=True, text=True, check=False)
            self.assertEqual(os.listdir(ziel), ["datei"])
            self.assertTrue(os.path.islink(os.path.join(h, "protokoll")))

    def test_purge_clears_the_model_list_folder_of_the_holder(self):
        # the model list of the holder (halter/modellwahl, contract halter, section 4) goes like protokoll/, and with it halter/;
        # also the lists of each target (copilot-<ziel>.json, decision of the orchestrator, 29.11.2026) and the old shared file
        with tempfile.TemporaryDirectory() as t0:
            heim = os.path.join(os.path.realpath(t0), "heim")
            h = os.path.join(heim, ".local", "state", "agent-workbench", "halter")
            for o in ("geheim", "protokoll", "modellwahl"):
                os.makedirs(os.path.join(h, o))
                os.chmod(os.path.join(h, o), 0o700)
            for n, inhalt in (("geheim/anmeldung.copilot", "hgx-marke\n"), ("protokoll/halter-2026-11.jsonl", "{}\n"),
                              ("modellwahl/copilot-copilot.json", "{}\n"), ("modellwahl/copilot-copilot.zuletzt.json", "{}\n"),
                              ("modellwahl/.copilot-copilot.json.neu", "{}\n"),
                              ("modellwahl/copilot-api.individual.githubcopilot.com.json", "{}\n"),
                              ("modellwahl/copilot-api.business.githubcopilot.com.zuletzt.json", "{}\n"),
                              ("modellwahl/.copilot-api.business.githubcopilot.com.json.neu", "{}\n")):
                with open(os.path.join(h, n), "w") as d:
                    d.write(inhalt)
            r = subprocess.run(["sh", "-c", self.raeumen, "sh", heim], capture_output=True, text=True, check=False)
            self.assertEqual(r.returncode, 0, r.stderr)
            self.assertEqual(os.listdir(os.path.join(heim, ".local", "state")), [])
            # counter-check: a link instead of modellwahl is not followed, and halter/ stays
            os.makedirs(os.path.join(h, "geheim"))
            ziel = os.path.join(os.path.realpath(t0), "ziel")
            os.makedirs(ziel)
            with open(os.path.join(ziel, "copilot-copilot.json"), "w") as d:
                d.write("bleibt\n")
            os.symlink(ziel, os.path.join(h, "modellwahl"))
            subprocess.run(["sh", "-c", self.raeumen, "sh", heim], capture_output=True, text=True, check=False)
            self.assertEqual(os.listdir(ziel), ["copilot-copilot.json"])
            self.assertTrue(os.path.islink(os.path.join(h, "modellwahl")))


class HeimMarke(unittest.TestCase):
    """Home levels `.local` and `.local/state` (decision of the orchestrator, 05.12.2026): postinst makes a missing level as the user and
    marks it under /var/lib/werkbank (user name and a fixed word); postrm purge removes only marked levels, with rmdir, as the user,
    without following a link, `state` before `.local`, and then the mark."""

    @classmethod
    def setUpClass(cls):
        cls.inst = open(os.path.join(HIER, PLATTFORM, "postinst"), encoding="utf-8").read()
        cls.rm = open(os.path.join(HIER, PLATTFORM, "postrm"), encoding="utf-8").read()
        cls.raeumen = cls.rm[cls.rm.index("ABLAGE_RAEUMEN='") + len("ABLAGE_RAEUMEN='"):cls.rm.index("\nexit 0'") + len("\nexit 0")]

    @staticmethod
    def _heim_block(text, ersatz):
        # without the block (the package before this change) the function does nothing: the counter-check runs the same flow
        if "# --- heim begin" not in text:
            return ersatz
        return text[text.index("# --- heim begin"):text.index("# --- heim end")]

    def _kopf(self, t, heim, aufrufe, mkdir_falsch=False):
        journal = os.path.join(t, "journal")
        kopf = _journal_kopf(journal) + (
            "id() { case \"$1\" in -u) echo 1000 ;; -g) echo 1000 ;; esac; }\n"
            f"getent() {{ echo \"anna:x:1000:1000::{heim}:/bin/sh\"; }}\n"
            f"setpriv() {{ printf 'setpriv %s %s %s %s\\n' \"$1\" \"$2\" \"$3\" \"$4\" >> {shlex.quote(aufrufe)}; "
            "while [ \"$1\" != -- ]; do shift; done; shift; \"$@\"; }\n"
            f"DATEN={shlex.quote(os.path.join(t, 'daten'))}\n")
        if mkdir_falsch:
            # a mkdir that refuses `state`: the run made `.local` and must take it back
            kopf += f"PATH={shlex.quote(os.path.join(t, 'bin'))}:$PATH\nexport PATH\n"
        return kopf

    def anlegen(self, t, heim, mkdir_falsch=False):
        """Runs step 2h of postinst for the user anna; returns the lines of the mark (None when it is missing)."""
        os.makedirs(os.path.join(t, "daten"), exist_ok=True)
        aufrufe = os.path.join(t, "aufrufe")
        block = self._heim_block(self.inst, "heim_anlegen() { :; }\n")
        skript = self._kopf(t, heim, aufrufe, mkdir_falsch) + "nutzer=anna\n" + block + "\nheim_anlegen\n"
        r = subprocess.run(["sh", "-c", skript], capture_output=True, text=True, check=False)
        self.assertEqual(r.returncode, 0, r.stderr)
        marke = os.path.join(t, "daten", "heim-angelegt")
        if not os.path.exists(marke):
            return None
        return open(marke, encoding="utf-8").read().splitlines()

    def entfernen(self, t, heim):
        """Runs the part of postrm purge for the home levels; returns the calls of setpriv."""
        os.makedirs(os.path.join(t, "daten"), exist_ok=True)
        aufrufe = os.path.join(t, "aufrufe")
        if os.path.exists(aufrufe):
            os.unlink(aufrufe)
        block = self._heim_block(self.rm, "heim_raeumen() { :; }\n")
        r = subprocess.run(["sh", "-c", self._kopf(t, heim, aufrufe) + block + "\nheim_raeumen\n"],
                           capture_output=True, text=True, check=False)
        self.assertEqual(r.returncode, 0, r.stderr)
        return open(aufrufe).read().splitlines() if os.path.exists(aufrufe) else []

    def _neu(self, t0):
        t = os.path.realpath(t0)
        heim = os.path.join(t, "heim")
        os.makedirs(heim)
        return t, heim

    def test_marked_and_empty_go(self):
        with tempfile.TemporaryDirectory() as t0:
            t, heim = self._neu(t0)
            self.assertEqual(self.anlegen(t, heim), ["anna local", "anna state", "anna werkbank"])
            self.assertEqual(_journal(os.path.join(t, "journal")), [])
            for p in (".local", ".local/state", ".local/state/werkbank"):
                st = os.lstat(os.path.join(heim, p))
                self.assertTrue(stat.S_ISDIR(st.st_mode))
                self.assertEqual(st.st_mode & 0o777, 0o700)
            self.assertEqual(os.stat(os.path.join(t, "daten", "heim-angelegt")).st_mode & 0o777, 0o644)
            # a second run (upgrade) marks nothing twice
            self.assertEqual(self.anlegen(t, heim), ["anna local", "anna state", "anna werkbank"])
            aufrufe = self.entfernen(t, heim)
            self.assertEqual(aufrufe, ["setpriv --reuid=1000 --regid=1000 --clear-groups --"])
            self.assertEqual(os.listdir(heim), [])
            self.assertFalse(os.path.exists(os.path.join(t, "daten", "heim-angelegt")))

    def test_a_name_of_a_directory_service_is_cleaned_up_and_a_bad_form_is_skipped(self):
        """Decision of the orchestrator, 18.12.2026: the form `^[a-z_][a-z0-9._-]{0,63}(@[a-z0-9.-]{1,190})?$` holds in the mark of the home levels too."""
        for name, erwartet in (("max.muster", True), ("max.muster@firma.example", True), ("a..b", True), ("Max.Muster", False), ("max/x", False),
                               (".max", False), ("a@", False), ("a@b@c", False), ("a@b_c", False)):
            with self.subTest(name=name), tempfile.TemporaryDirectory() as t0:
                t, heim = self._neu(t0)
                os.makedirs(os.path.join(t, "daten"))
                os.makedirs(os.path.join(heim, ".local", "state"))
                with open(os.path.join(t, "daten", "heim-angelegt"), "w", encoding="utf-8") as d:
                    d.write(f"{name} local\n{name} state\n")
                aufrufe = os.path.join(t, "aufrufe")
                block = self._heim_block(self.rm, "heim_raeumen() { :; }\n")
                r = subprocess.run(["sh", "-c", self._kopf(t, heim, aufrufe) + block + "\nheim_raeumen\n"], capture_output=True, text=True, check=False)
                self.assertEqual(r.returncode, 0, r.stderr)
                self.assertEqual(os.path.exists(aufrufe), erwartet)

    def test_the_form_of_the_person_in_postrm_for_the_folder_of_the_state(self):
        text = self.rm
        a = text.index("    # the form of the person:")
        e = text.index('    [ -n "$an_nutzer" ] || return 1', a)
        stueck = text[a:e]
        for name, erwartet in (("max.muster", "max.muster"), ("max.muster@firma.example", "max.muster@firma.example"), ("a..b", "a..b"),
                               ("a" + "b" * 63, "a" + "b" * 63), ("a" + "b" * 64, ""), ("a@" + "d" * 190, "a@" + "d" * 190), ("a@" + "d" * 191, ""),
                               ("Max.Muster", ""), ("max/x", ""), (".max", ""), ("a@", ""), ("@a", ""), ("a@b@c", ""), ("a@b_c", ""), ("anna", "anna")):
            with self.subTest(name=name[:30]):
                r = subprocess.run(["sh", "-c", 'an_nutzer=$1\n' + stueck + 'printf %s "$an_nutzer"', "sh", name], capture_output=True, text=True, check=False)
                self.assertEqual((r.returncode, r.stdout), (0, erwartet), r.stderr)

    def test_marked_with_foreign_content_stays(self):
        with tempfile.TemporaryDirectory() as t0:
            t, heim = self._neu(t0)
            self.anlegen(t, heim)
            os.makedirs(os.path.join(heim, ".local", "state", "fremd"))
            self.entfernen(t, heim)
            self.assertEqual(os.listdir(os.path.join(heim, ".local", "state")), ["fremd"])
            self.assertFalse(os.path.exists(os.path.join(t, "daten", "heim-angelegt")))
        with tempfile.TemporaryDirectory() as t0:
            # foreign content next to state: state goes, .local stays with the foreign folder
            t, heim = self._neu(t0)
            self.anlegen(t, heim)
            os.makedirs(os.path.join(heim, ".local", "share"))
            self.entfernen(t, heim)
            self.assertEqual(os.listdir(os.path.join(heim, ".local")), ["share"])

    def test_unmarked_and_empty_stays(self):
        with tempfile.TemporaryDirectory() as t0:
            # .local was there before: only state is marked, and .local stays after purge
            t, heim = self._neu(t0)
            os.makedirs(os.path.join(heim, ".local"))
            self.assertEqual(self.anlegen(t, heim), ["anna state", "anna werkbank"])
            self.entfernen(t, heim)
            self.assertEqual(os.listdir(heim), [".local"])
            self.assertEqual(os.listdir(os.path.join(heim, ".local")), [])
        with tempfile.TemporaryDirectory() as t0:
            # all three were there before: no mark, purge calls nothing and all stay
            t, heim = self._neu(t0)
            os.makedirs(os.path.join(heim, ".local", "state", "werkbank"))
            self.assertIn(self.anlegen(t, heim), (None, []))
            self.assertEqual(_journal(os.path.join(t, "journal")), [])
            self.assertEqual(self.entfernen(t, heim), [])
            self.assertEqual(os.listdir(os.path.join(heim, ".local", "state")), ["werkbank"])
        with tempfile.TemporaryDirectory() as t0:
            # `.local` and `.local/state` were there before, only `werkbank` is new: it alone is marked and alone goes
            t, heim = self._neu(t0)
            os.makedirs(os.path.join(heim, ".local", "state"))
            self.assertEqual(self.anlegen(t, heim), ["anna werkbank"])
            self.assertEqual(len(self.entfernen(t, heim)), 1)
            self.assertEqual(os.listdir(os.path.join(heim, ".local", "state")), [])

    def test_a_link_instead_of_a_folder_is_not_followed(self):
        with tempfile.TemporaryDirectory() as t0:
            # postinst: .local is a link, so nothing is made behind it and nothing is marked
            t, heim = self._neu(t0)
            ziel = os.path.join(t, "ziel")
            os.makedirs(ziel)
            os.symlink(ziel, os.path.join(heim, ".local"))
            self.assertIn(self.anlegen(t, heim), (None, []))
            self.assertEqual(os.listdir(ziel), [])
        with tempfile.TemporaryDirectory() as t0:
            # postinst: state is a link (or a file) in an own .local: nothing is made or marked
            for art in ("link", "datei"):
                t, heim = self._neu(os.path.join(t0, art))
                ziel = os.path.join(t, "ziel")
                os.makedirs(ziel)
                os.makedirs(os.path.join(heim, ".local"))
                if art == "link":
                    os.symlink(ziel, os.path.join(heim, ".local", "state"))
                else:
                    open(os.path.join(heim, ".local", "state"), "w").close()
                self.assertIn(self.anlegen(t, heim), (None, []))
                self.assertEqual(os.listdir(ziel), [])
        with tempfile.TemporaryDirectory() as t0:
            # postrm: the mark is there, but state is a link by now: not followed, the link and its empty target stay
            t, heim = self._neu(t0)
            self.anlegen(t, heim)
            ziel = os.path.join(t, "ziel")
            os.makedirs(ziel)
            shutil.rmtree(os.path.join(heim, ".local", "state"))
            os.symlink(ziel, os.path.join(heim, ".local", "state"))
            self.entfernen(t, heim)
            self.assertTrue(os.path.islink(os.path.join(heim, ".local", "state")))
            self.assertTrue(os.path.isdir(ziel))
        with tempfile.TemporaryDirectory() as t0:
            # postrm: the mark is there, but .local is a link by now to a folder with an empty state: nothing behind it goes
            t, heim = self._neu(t0)
            self.anlegen(t, heim)
            ziel = os.path.join(t, "ziel")
            os.makedirs(os.path.join(ziel, "state"))
            shutil.rmtree(os.path.join(heim, ".local"))
            os.symlink(ziel, os.path.join(heim, ".local"))
            self.entfernen(t, heim)
            self.assertTrue(os.path.islink(os.path.join(heim, ".local")))
            self.assertEqual(os.listdir(ziel), ["state"])

    def test_an_existing_werkbank_level_in_a_foreign_form_changes_nothing_and_says_so(self):
        """Decision of the orchestrator, 18.12.2026: `.local/state/werkbank` is the parent of the pins of the MCP hub. A link or a file at the
        place (a foreign owner is measured in the throwaway VM, a test as a user cannot make one) changes nothing: no mark for it, no
        step behind the link, one fixed journal line without a path."""
        zeile = "werkbank: Heimordner fuer den Stand des Hubs nicht angelegt"
        for art in ("link", "datei"):
            with self.subTest(art=art), tempfile.TemporaryDirectory() as t0:
                t, heim = self._neu(t0)
                ziel = os.path.join(t, "ziel")
                os.makedirs(ziel)
                os.makedirs(os.path.join(heim, ".local", "state"))
                ort = os.path.join(heim, ".local", "state", "werkbank")
                if art == "link":
                    os.symlink(ziel, ort)
                else:
                    open(ort, "w").close()
                self.assertIn(self.anlegen(t, heim), (None, []))
                self.assertEqual(_journal(os.path.join(t, "journal")), [zeile])
                self.assertEqual(os.listdir(ziel), [])
                self.assertEqual(os.path.islink(ort), art == "link")
        # the levels made in the same run stay marked (they are in the right form); only `werkbank` is not made
        with tempfile.TemporaryDirectory() as t0:
            t, heim = self._neu(t0)
            ziel = os.path.join(t, "ziel")
            os.makedirs(ziel)
            os.makedirs(os.path.join(heim, ".local"))
            os.makedirs(os.path.join(heim, ".local", "state"))
            os.symlink(ziel, os.path.join(heim, ".local", "state", "werkbank"))
            self.assertIn(self.anlegen(t, heim), (None, []))
        # a link at `state` or `.local` is the same finding: nothing behind the link, the journal line
        with tempfile.TemporaryDirectory() as t0:
            t, heim = self._neu(t0)
            ziel = os.path.join(t, "ziel")
            os.makedirs(ziel)
            os.symlink(ziel, os.path.join(heim, ".local"))
            self.assertIn(self.anlegen(t, heim), (None, []))
            self.assertEqual(_journal(os.path.join(t, "journal")), [zeile])
            self.assertEqual(os.listdir(ziel), [])

    def test_purge_removes_werkbank_only_when_it_is_empty(self):
        with tempfile.TemporaryDirectory() as t0:
            t, heim = self._neu(t0)
            self.anlegen(t, heim)
            os.makedirs(os.path.join(heim, ".local", "state", "werkbank", "hub-stand"))
            self.entfernen(t, heim)
            self.assertEqual(os.listdir(os.path.join(heim, ".local", "state", "werkbank")), ["hub-stand"])
            self.assertFalse(os.path.exists(os.path.join(t, "daten", "heim-angelegt")))
        with tempfile.TemporaryDirectory() as t0:
            # `werkbank` is a link by now: not followed, the link and its target stay
            t, heim = self._neu(t0)
            self.anlegen(t, heim)
            ziel = os.path.join(t, "ziel")
            os.makedirs(ziel)
            os.rmdir(os.path.join(heim, ".local", "state", "werkbank"))
            os.symlink(ziel, os.path.join(heim, ".local", "state", "werkbank"))
            self.entfernen(t, heim)
            self.assertTrue(os.path.islink(os.path.join(heim, ".local", "state", "werkbank")))
            self.assertTrue(os.path.isdir(ziel))

    def test_a_failed_state_takes_back_the_local_of_the_run(self):
        with tempfile.TemporaryDirectory() as t0:
            t, heim = self._neu(t0)
            b = os.path.join(t, "bin")
            os.makedirs(b)
            with open(os.path.join(b, "mkdir"), "w") as d:
                d.write('#!/bin/sh\nfor a in "$@"; do last=$a; done\n[ "$last" = state ] && exit 1\nexec /bin/mkdir "$@"\n')
            os.chmod(os.path.join(b, "mkdir"), 0o755)
            self.assertIn(self.anlegen(t, heim, mkdir_falsch=True), (None, []))
            self.assertEqual(os.listdir(heim), [])

    def test_the_mark_holds_no_path_and_purge_takes_the_home_from_passwd(self):
        inst = self._heim_block(self.inst, "")
        rm = self._heim_block(self.rm, "")
        self.assertIn("printf '%s %s\\n' \"$nutzer\" \"$ha_w\" >>\"$HEIM_MARKE\"", inst)
        self.assertIn('hr_heim=$(getent passwd "$hr_n" 2>/dev/null | cut -d: -f6)', rm)
        self.assertNotIn("lauf.json", rm)
        for block in (inst, rm):
            self.assertIn("--clear-groups", block)
            self.assertNotIn("rm -r", block)
            self.assertNotIn("--init-groups", block)
            for zeile in re.findall(r'(?:log|logger -t werkbank-paket) "([^"]*)"', block):
                self.assertNotIn("/", zeile)

    def test_order_in_postinst_and_postrm(self):
        # postinst: after the folder /var/lib/werkbank (step 1a), before the start of the holder (step 4b)
        aufruf = self.inst.index("\nif [ -n \"$nutzer\" ]; then\n    heim_anlegen\nfi\n")
        self.assertLess(self.inst.index("\nif [ -n \"$nutzer\" ]; then\n    sitzungsordner\nfi\n"), aufruf)
        self.assertLess(aufruf, self.inst.index('[ -z "${2:-}" ] && erstinstallation=1'))
        # postrm purge: after the store of the holder, before /var/lib/werkbank goes
        purge = self.rm[self.rm.index("    purge)\n        entladen"):]
        self.assertLess(purge.index("ablage_raeumen\n"), purge.index("heim_raeumen\n"))
        self.assertLess(purge.index("heim_raeumen\n"), purge.index("daten_raeumen /var/lib/werkbank"))
        remove = self.rm[self.rm.index("    remove)\n"):self.rm.index("    purge)\n        entladen")]
        self.assertNotIn("heim_raeumen", remove)

    def test_install_holder_purge_leaves_the_home_as_before(self):
        # the flow of the finding in the VM: install, the holder makes its store below, purge; afterwards the home is as before
        # (counter-check: without the change .local and .local/state stay, fs_diff=2)
        with tempfile.TemporaryDirectory() as t0:
            t, heim = self._neu(t0)
            self.anlegen(t, heim)
            h = os.path.join(heim, ".local", "state", "agent-workbench", "halter")
            for o in ("geheim", "protokoll"):
                os.makedirs(os.path.join(h, o), mode=0o700)
            with open(os.path.join(h, "geheim", "anmeldung.copilot"), "w") as d:
                d.write("hgx-marke\n")
            r = subprocess.run(["sh", "-c", self.raeumen, "sh", heim], capture_output=True, text=True, check=False)
            self.assertEqual(r.returncode, 0, r.stderr)
            self.entfernen(t, heim)
            self.assertEqual(os.listdir(heim), [])
        # a failed `werkbank` (mkdir refuses it) keeps the two levels made before in the same run, marked, and says so
        with tempfile.TemporaryDirectory() as t0:
            t, heim = self._neu(t0)
            b = os.path.join(t, "bin")
            os.makedirs(b)
            with open(os.path.join(b, "mkdir"), "w") as d:
                d.write('#!/bin/sh\nfor a in "$@"; do last=$a; done\n[ "$last" = werkbank ] && exit 1\nexec /bin/mkdir "$@"\n')
            os.chmod(os.path.join(b, "mkdir"), 0o755)
            self.assertEqual(self.anlegen(t, heim, mkdir_falsch=True), ["anna local", "anna state"])
            self.assertEqual(_journal(os.path.join(t, "journal")),
                             ["werkbank: Heimordner fuer den Stand des Hubs nicht angelegt"])


# --- The stand-ins of the tests are never delivered (decision of the line, 25.11.2026) ------------------------------
# The programs `einschluss-attrappe` and `lauf-attrappe` exist only with the features `attrappe` and `pruefbau`. Three
# conditions hold the delivery clean: (1) the positive list names no stand-in; (2) no call of the build scripts turns a
# feature on; (3) no crate turns the features on by default or through a dependency, and every stand-in program has
# `required-features`. Each check is a function on text, so the counter-checks below run it on a changed copy.
# The test-build features of the workspace and the ones the orchestrator forbade by name (01.12.2026, finding K3).
MERKMALE = ("attrappe", "pruefbau", "ohne_filter", "geruest", "testhilfe", "testnaht")
LIEFERBAU = ("paket.sh", os.path.join("paket", "bau.py"), os.path.join("paket", "bauhost.sh"))
FLAGGE = re.compile(r"(^|\s)(--features|--all-features|-F)(\s|=|$)")


def attrappen_in_liste(text):
    """The lines of the positive list that name a stand-in program or a source with `attrappe`."""
    return [z for z in text.splitlines() if not z.lstrip().startswith("#") and "attrappe" in z]


def merkmale_im_skript(text):
    """The non-comment lines of a build script that name a cargo feature option."""
    return [z for z in text.splitlines() if not z.lstrip().startswith("#") and FLAGGE.search(z)]


def merkmale_in_cargo_toml(text):
    """Findings in one Cargo.toml: a stand-in feature in `default`, in the features of a delivery dependency, or a
    stand-in program without `required-features`."""
    funde = []
    abschnitt = ""
    block = None  # (name, hat required-features) of the current [[bin]]
    for z in text.splitlines():
        t = z.strip()
        if t.startswith("["):
            if block is not None and "attrappe" in block[0] and not block[1]:
                funde.append(f"[[bin]] {block[0]} has no required-features")
            block = None
            abschnitt = t
            if t == "[[bin]]":
                block = ["", False]
            continue
        if block is not None:
            if t.startswith("name") and "=" in t:
                block[0] = t.split("=", 1)[1].strip().strip('"')
            if t.startswith("required-features"):
                block[1] = True
        if t.startswith("#") or not any(m in t for m in MERKMALE):
            continue
        if abschnitt == "[features]" and t.startswith("default"):
            funde.append(f"default feature: {t}")
        elif "features" in t and "dependencies" in abschnitt and "dev-dependencies" not in abschnitt:
            funde.append(f"dependency feature: {t}")
    if block is not None and "attrappe" in block[0] and not block[1]:
        funde.append(f"[[bin]] {block[0]} has no required-features")
    return funde


class OhneAttrappen(unittest.TestCase):
    def test_die_positivliste_nennt_keine_attrappe(self):
        text = lesen(os.path.join(HIER, PLATTFORM, "lieferumfang.txt"))
        self.assertEqual(attrappen_in_liste(text), [])
        self.assertIn("programm usr/lib/werkbank/werkbank-einschluss", text)  # the check reads a real list

    def test_gegenprobe_der_eintrag_einer_attrappe_macht_die_pruefung_rot(self):
        text = lesen(os.path.join(HIER, PLATTFORM, "lieferumfang.txt"))
        for zeile in ("programm usr/lib/werkbank/einschluss-attrappe bin:einschluss:einschluss-attrappe",
                      "programm usr/lib/werkbank/lauf-attrappe bin:lauf:lauf-attrappe"):
            self.assertEqual(attrappen_in_liste(text + zeile + "\n"), [zeile])
        # a comment that names the word stays free
        self.assertEqual(attrappen_in_liste(text + "# the attrappe is never delivered\n"), [])

    def test_kein_lieferbau_schaltet_ein_merkmal_ein(self):
        for name in LIEFERBAU:
            self.assertEqual(merkmale_im_skript(lesen(os.path.join(RUST, name))), [], name)

    def test_gegenprobe_ein_cargo_aufruf_mit_merkmal_ist_rot(self):
        for zeile in ("cargo build --release --locked --features pruefbau $CRATES",
                      "cargo build --release --all-features",
                      "RUSTFLAGS=x cargo build -F attrappe -p einschluss",
                      "cargo build --features=attrappe"):
            self.assertEqual(merkmale_im_skript(zeile + "\n"), [zeile])
        self.assertEqual(merkmale_im_skript("# cargo build --features pruefbau\ncargo build --release --locked\n"), [])

    def test_keine_kiste_schaltet_die_merkmale_ein_und_jede_attrappe_hat_required_features(self):
        crates = os.path.join(RUST, "crates")
        namen = sorted(os.listdir(crates))
        self.assertIn("einschluss", namen)
        self.assertIn("lauf", namen)
        for n in namen:
            toml = os.path.join(crates, n, "Cargo.toml")
            if os.path.isfile(toml):
                self.assertEqual(merkmale_in_cargo_toml(lesen(toml)), [], toml)
        wurzel = os.path.join(RUST, "Cargo.toml")
        self.assertEqual(merkmale_in_cargo_toml(lesen(wurzel)), [], wurzel)
        # the two stand-in programs exist and are the ones the checks are about
        for n, prog in (("einschluss", "einschluss-attrappe"), ("lauf", "lauf-attrappe")):
            self.assertIn(f'name = "{prog}"', lesen(os.path.join(crates, n, "Cargo.toml")))

    def test_gegenprobe_cargo_toml_mit_eingeschaltetem_merkmal_oder_ohne_required_features_ist_rot(self):
        basis = '[package]\nname = "x"\n\n[[bin]]\nname = "x-attrappe"\npath = "src/bin/attrappe.rs"\nrequired-features = ["attrappe"]\n\n[features]\nattrappe = []\n'
        self.assertEqual(merkmale_in_cargo_toml(basis), [])
        self.assertEqual(len(merkmale_in_cargo_toml(basis.replace("attrappe = []", 'default = ["attrappe"]'))), 1)
        self.assertEqual(len(merkmale_in_cargo_toml(basis + '\n[dependencies]\neinschluss = { path = "../einschluss", features = ["attrappe"] }\n')), 1)
        self.assertEqual(merkmale_in_cargo_toml(basis + '\n[dev-dependencies]\neinschluss = { path = "../einschluss", features = ["attrappe"] }\n'), [])
        ohne = basis.replace('required-features = ["attrappe"]\n', "")
        self.assertEqual(len(merkmale_in_cargo_toml(ohne)), 1)
        # a stand-in program as the last block of the file is checked too
        letzter = '[package]\nname = "x"\n\n[[bin]]\nname = "x-attrappe"\npath = "src/bin/attrappe.rs"\n'
        self.assertEqual(len(merkmale_in_cargo_toml(letzter)), 1)



# --- Hardening of the holder unit (decision of the orchestrator, 01.12.2026, finding W2) ----------------------------------------
# The holder gets the hardening of the write helper as far as a user unit carries it without a namespace. Each check is a function on
# text, so the counter-checks run it on a changed copy.
HALTER_HAERTUNG = {
    "NoNewPrivileges": ["yes"], "RestrictAddressFamilies": ["AF_UNIX AF_INET AF_INET6"], "RestrictNamespaces": ["yes"],
    "RestrictRealtime": ["yes"], "RestrictSUIDSGID": ["yes"], "LockPersonality": ["yes"], "MemoryDenyWriteExecute": ["yes"],
    "SystemCallArchitectures": ["native"], "SystemCallFilter": ["@system-service", "~@privileged"], "UMask": ["0077"],
}
# In a user unit each of these needs a namespace (systemd then adds PrivateUsers=yes, and SO_PEERCRED would show the group of the model
# path as the overflow gid), carries a secret, cuts the network the holder needs, or changes capabilities the user manager cannot change.
HALTER_OHNE = ("PrivateTmp", "PrivateDevices", "PrivateUsers", "PrivateNetwork", "PrivateIPC", "ProtectSystem", "ProtectHome",
               "ProtectKernelTunables", "ProtectKernelModules", "ProtectKernelLogs", "ProtectControlGroups", "ProtectClock", "ProtectHostname",
               "ProtectProc", "ReadWritePaths", "ReadOnlyPaths", "InaccessiblePaths", "TemporaryFileSystem", "BindPaths", "BindReadOnlyPaths",
               "CapabilityBoundingSet", "AmbientCapabilities", "IPAddressDeny", "Environment", "EnvironmentFile", "PassEnvironment")


def halter_einheit_funde(text):
    """The deviations of the holder unit from its hardening: a missing or other value, a forbidden key, an allowed family less."""
    werte = {}
    for z in text.splitlines():
        z = z.strip()
        if z and z[0] not in "#;" and "=" in z:
            k, _, v = z.partition("=")
            werte.setdefault(k.strip(), []).append(v.strip())
    funde = [f"{k}: {werte.get(k)} statt {v}" for k, v in HALTER_HAERTUNG.items() if werte.get(k) != v]
    funde += [f"verboten: {k}" for k in HALTER_OHNE if k in werte]
    return funde


class HalterEinheit(unittest.TestCase):
    def setUp(self):
        self.text = lesen(os.path.join(HIER, PLATTFORM, "wb-halter.service"))

    def test_w2_die_einheit_traegt_die_haertung(self):
        self.assertEqual(halter_einheit_funde(self.text), [])
        for zeile in ("ExecStart=/usr/lib/werkbank/werkbank-halter", "RestartPreventExitStatus=5 64 74 78", "WantedBy=default.target"):
            self.assertIn(zeile + "\n", self.text)

    def test_w2_gegenprobe_jede_fehlende_option_und_jede_namensraum_option_ist_rot(self):
        for k, v in HALTER_HAERTUNG.items():
            for w in v:
                ohne = self.text.replace(f"{k}={w}\n", "")
                self.assertNotEqual(ohne, self.text, k)
                self.assertEqual(len(halter_einheit_funde(ohne)), 1, k)
        self.assertEqual(len(halter_einheit_funde(self.text.replace("AF_UNIX AF_INET AF_INET6", "AF_UNIX AF_INET AF_INET6 AF_NETLINK"))), 1)
        for k in HALTER_OHNE:
            mit = self.text.replace("[Install]", f"{k}=yes\n\n[Install]")
            self.assertEqual(halter_einheit_funde(mit), [f"verboten: {k}"], k)

    def test_w2_der_halter_startet_kein_programm_und_setzt_rlimit_core(self):
        # NoNewPrivileges takes nothing from a program that starts none; @resources stays allowed for setrlimit (step 0).
        quellen = [os.path.join(RUST, "crates", "halter", "src", n) for n in sorted(os.listdir(os.path.join(RUST, "crates", "halter", "src")))]
        quellen = [q for q in quellen if q.endswith(".rs")]
        self.assertIn(os.path.join(RUST, "crates", "halter", "src", "main.rs"), quellen)
        for q in quellen:
            text = lesen(q).split("\n#[cfg(test)]\nmod tests")[0]  # the unit tests may start a child, the program never does
            for verboten in ("Command::new", "process::Command", "execv", "fchown", "chown("):
                self.assertNotIn(verboten, text, q)
        self.assertIn("setrlimit(Resource::Core", lesen(os.path.join(RUST, "crates", "kernabbild", "src", "lib.rs")))
        self.assertNotIn("~@privileged @resources", self.text)


class VorgabeSocket(unittest.TestCase):
    """Finding H1 (decision of the orchestrator, 01.12.2026): the socket of the write helper stays 0666 for root:root, with a reason in the
    contract. The answer `partner_nicht_admin` tells a local user nothing new, because the list `admins` is readable for every local user."""

    def test_h1_der_socket_bleibt_0666_ohne_admin_gruppe(self):
        sock = lesen(os.path.join(HIER, PLATTFORM, "werkbank-vorgabe.socket")).splitlines()
        self.assertEqual([z for z in sock if z.startswith(("SocketMode", "SocketUser", "SocketGroup"))],
                         ["SocketUser=root", "SocketGroup=root", "SocketMode=0666"])
        # no admin group: the account werkbank-vorgabe has no member (decision 2 of part A3), the units name no other group
        self.assertNotIn("SupplementaryGroups", lesen(os.path.join(HIER, PLATTFORM, "werkbank-vorgabe.service")))

    def test_h1_gegenprobe_die_liste_der_admins_ist_fuer_jeden_lesbar(self):
        # postinst writes the first file 0644, the helper replaces it with 0644: the answer of the helper reveals nothing new
        postinst = lesen(os.path.join(HIER, PLATTFORM, "postinst"))
        block = postinst[postinst.index('temp = ".firmenvorgabe.json."'):]
        self.assertIn("os.fchmod(t, 0o644)", block[:block.index("os.link(")])
        self.assertIn("pub const MODUS_DATEI: u32 = 0o644;", lesen(os.path.join(RUST, "crates", "vorgabe-helfer", "src", "ersetzen.rs")))
        readme = lesen(os.path.join(RUST, "spec", "paket", "README.md"))
        self.assertIn("Fund H1 der Prüfrunde): geprüft, bleibt.", readme)


class DatenPurge(unittest.TestCase):
    """Finding H4 (decision of the orchestrator, 01.12.2026): purge overwrites every regular file under /var/lib/werkbank, as the store of the
    holder, and never follows a link. The block `daten` of postrm runs on a folder of the test."""

    @classmethod
    def setUpClass(cls):
        rm = lesen(os.path.join(HIER, PLATTFORM, "postrm"))
        cls.block = rm[rm.index("# --- daten begin"):rm.index("# --- daten end")]
        cls.postrm = rm

    def setUp(self):
        self.wurzel = tempfile.mkdtemp(prefix="wb-daten-purge-")
        self.daten = os.path.join(self.wurzel, "werkbank")
        self.draussen = os.path.join(self.wurzel, "draussen")
        os.makedirs(os.path.join(self.daten, "beispiel", "gespraeche", "s1"))
        os.makedirs(os.path.join(self.daten, "z", "1000"))
        os.makedirs(self.draussen)

    def tearDown(self):
        shutil.rmtree(self.wurzel, ignore_errors=True)

    def schreiben(self, pfad, inhalt):
        with open(pfad, "wb") as f:
            f.write(inhalt)

    def lauf(self, ziel=None):
        r = subprocess.run(["sh", "-c", self.block + 'daten_raeumen "$1"', "sh", ziel or self.daten], capture_output=True, text=True, check=False)
        self.assertEqual((r.returncode, r.stdout, r.stderr), (0, "", ""))

    def test_h4_jede_regulaere_datei_wird_ueberschrieben_und_der_ordner_entfernt(self):
        namen = ("beispiel/modellweg.schluessel", "beispiel/gespraeche/s1/gespraech.json", "beispiel/ordnermarken.json", "z/1000/zaehler",
                 "rollengruppe-angelegt")
        for n in namen:
            self.schreiben(os.path.join(self.daten, n), b"geheim-" + n.encode() * 50)
        # watch the overwrite: a second open descriptor still sees the inode after the unlink
        offen = {n: open(os.path.join(self.daten, n), "rb") for n in namen}
        try:
            self.lauf()
            for n, f in offen.items():
                f.seek(0)
                inhalt = f.read()
                self.assertEqual(len(inhalt), len(b"geheim-" + n.encode() * 50), n)
                self.assertNotIn(b"geheim-", inhalt, n)
        finally:
            for f in offen.values():
                f.close()
        self.assertFalse(os.path.lexists(self.daten))

    def test_h4_gegenprobe_kein_verweis_und_kein_zweiter_name_wird_ueberschrieben(self):
        fremd = os.path.join(self.draussen, "fremd")
        hart = os.path.join(self.draussen, "hart")
        self.schreiben(fremd, b"fremd bleibt")
        self.schreiben(hart, b"hart bleibt")
        os.symlink(fremd, os.path.join(self.daten, "beispiel", "verweis"))
        os.symlink(self.draussen, os.path.join(self.daten, "beispiel", "ordnerverweis"))
        os.link(hart, os.path.join(self.daten, "beispiel", "zweiter-name"))
        self.lauf()
        self.assertFalse(os.path.lexists(self.daten))
        self.assertEqual((lesen(fremd), lesen(hart)), ("fremd bleibt", "hart bleibt"))
        self.assertEqual(sorted(os.listdir(self.draussen)), ["fremd", "hart"])
        # the root itself as a link: the link goes, its target stays
        self.schreiben(os.path.join(self.draussen, "x"), b"x")
        verweis = os.path.join(self.wurzel, "verweis")
        os.symlink(self.draussen, verweis)
        self.lauf(verweis)
        self.assertFalse(os.path.lexists(verweis))
        self.assertEqual(lesen(os.path.join(self.draussen, "x")), "x")

    def test_h4_purge_ruft_den_block_und_die_namensliste_steht_nur_im_rueckfall(self):
        purge = self.postrm[self.postrm.index("    purge)\n"):]
        self.assertIn("        daten_raeumen /var/lib/werkbank\n", purge)
        self.assertLess(purge.index("rolle_entfernen\n"), purge.index("daten_raeumen /var/lib/werkbank"))
        # the names appear once, in the fallback of the block, after the call of python3 and before rm -rf
        self.assertEqual(self.postrm.count("-name 'modellweg.schluessel'"), 1)
        self.assertEqual(self.block.count("-name 'modellweg.schluessel'"), 1)
        self.assertLess(self.block.index('python3 -I -c "$DATEN_RAEUMEN_PY"'), self.block.index("-name 'modellweg.schluessel'"))
        self.assertLess(self.block.index("-name 'modellweg.schluessel'"), self.block.index('rm -rf -- "$1"'))

    # ---- fallback: python3 is missing or does not end with 0 -> the old line shreds the two key files before rm -rf
    SCHLUESSEL = ("beispiel/modellweg.schluessel", "z/1000/copilot.schluessel")
    RUECKFALL = "-exec shred -u {} +"

    def werkzeuge(self, python=None, shred=None):
        """A folder that is the whole PATH of the test: find, rm, shred (the real one, or a stub that logs), a logger stub that appends to
        `log`, and python3 as the real one (`python="echt"`), as a stub that ends with 1 (`"scheitert"`) or not at all (None)."""
        ordner = os.path.join(self.wurzel, "werkzeuge")
        os.makedirs(ordner)
        self.log = os.path.join(self.wurzel, "journal")
        skripte = {"logger": '#!/bin/sh\nprintf "%s\\n" "$*" >> "$WB_LOG"\n'}
        if shred == "attrappe":
            skripte["shred"] = '#!/bin/sh\nprintf "shred %s\\n" "$*" >> "$WB_LOG"\n'
        if python == "scheitert":
            skripte["python3"] = "#!/bin/sh\nexit 1\n"
        for name, text in skripte.items():
            pfad = os.path.join(ordner, name)
            with open(pfad, "w", encoding="utf-8") as f:
                f.write(text)
            os.chmod(pfad, 0o755)
        links = ["find", "rm"] + (["shred"] if shred != "attrappe" else []) + (["python3"] if python == "echt" else [])
        for name in links:
            os.symlink(self.echt(name), os.path.join(ordner, name))
        return ordner

    def echt(self, name):
        """The real tool from PATH. A missing one fails the test with a reason (decision of the orchestrator, 02.12.2026): shred is not part of
        macOS, it comes with GNU coreutils (on macOS from Homebrew); the test is red, never skipped."""
        pfad = shutil.which(name)
        if pfad is None:
            if name == "shred":
                self.fail("needs shred (GNU coreutils) in PATH, not found; on macOS: brew install coreutils. Red, not skipped.")
            self.fail(f"needs {name} in PATH, not found. Red, not skipped.")
        return pfad

    def test_h4_ohne_shred_ist_der_test_laut_rot(self):
        # a PATH with find and rm only: werkzeuge() fails with the reason, it neither skips nor ends in a bare None check
        ohne = os.path.join(self.wurzel, "ohne-shred")
        os.makedirs(ohne)
        for name in ("find", "rm"):
            os.symlink(self.echt(name), os.path.join(ohne, name))
        alt = os.environ.get("PATH")
        os.environ["PATH"] = ohne
        try:
            with self.assertRaises(self.failureException) as fehler:
                self.werkzeuge()
        finally:
            if alt is None:
                del os.environ["PATH"]
            else:
                os.environ["PATH"] = alt
        self.assertIn("needs shred (GNU coreutils) in PATH", str(fehler.exception))
        self.assertIn("Red, not skipped.", str(fehler.exception))

    def lauf_mit(self, ordner, block=None):
        umgebung = {"PATH": ordner, "WB_LOG": self.log}
        r = subprocess.run(["/bin/sh", "-c", (block or self.block) + 'daten_raeumen "$1"', "sh", self.daten],
                           capture_output=True, text=True, check=False, env=umgebung)
        self.assertEqual((r.returncode, r.stdout, r.stderr), (0, "", ""))
        return lesen(self.log) if os.path.exists(self.log) else ""

    def schluessel_offen(self):
        offen = {}
        for n in self.SCHLUESSEL:
            pfad = os.path.join(self.daten, n)
            self.schreiben(pfad, b"geheim-" + n.encode() * 50)
            offen[n] = open(pfad, "rb")
        return offen

    def inhalte(self, offen):
        r = {}
        for n, f in offen.items():
            f.seek(0)
            r[n] = f.read()
            f.close()
        return r

    def test_rueckfall_python_fehlt_die_schluesseldateien_werden_geschreddert_und_der_ordner_ist_weg(self):
        ordner = self.werkzeuge()
        self.assertFalse(os.path.lexists(os.path.join(ordner, "python3")))
        offen = self.schluessel_offen()
        log = self.lauf_mit(ordner)
        inhalte = self.inhalte(offen)
        for n in self.SCHLUESSEL:
            self.assertNotIn(b"geheim-", inhalte[n], n)
        self.assertFalse(os.path.lexists(self.daten))
        self.assertEqual(log, "-t werkbank-paket werkbank: Zustandsordner nicht ueberschrieben\n")

    def test_rueckfall_python_endet_nicht_mit_0_dieselbe_folge(self):
        ordner = self.werkzeuge(python="scheitert")
        offen = self.schluessel_offen()
        log = self.lauf_mit(ordner)
        inhalte = self.inhalte(offen)
        for n in self.SCHLUESSEL:
            self.assertNotIn(b"geheim-", inhalte[n], n)
        self.assertFalse(os.path.lexists(self.daten))
        self.assertEqual(log, "-t werkbank-paket werkbank: Zustandsordner nicht ueberschrieben\n")

    def test_rueckfall_gegenprobe_ohne_die_zeile_bleiben_die_schluessel_unueberschrieben(self):
        ohne = "\n".join(z for z in self.block.split("\n") if self.RUECKFALL not in z)
        self.assertNotEqual(ohne, self.block, "the block has the fallback line")
        ordner = self.werkzeuge()
        offen = self.schluessel_offen()
        self.lauf_mit(ordner, ohne)
        inhalte = self.inhalte(offen)
        for n in self.SCHLUESSEL:
            self.assertIn(b"geheim-", inhalte[n], n)
        self.assertFalse(os.path.lexists(self.daten))

    def test_rueckfall_laeuft_der_block_so_bleibt_alles_wie_zuvor(self):
        ordner = self.werkzeuge(python="echt", shred="attrappe")
        offen = self.schluessel_offen()
        log = self.lauf_mit(ordner)
        inhalte = self.inhalte(offen)
        for n in self.SCHLUESSEL:
            self.assertNotIn(b"geheim-", inhalte[n], n)
        self.assertFalse(os.path.lexists(self.daten))
        self.assertEqual(log, "", "neither the log line nor the fallback runs")


class Neustart(unittest.TestCase):
    """The principle is a decision of the operator, 28.11.2026 ("Ja, immer Neustart"); the rules of the step are decisions of the
    orchestrator, 28.11.2026 (contract "Upgrade und laufende Dienste"). Every case `neustart-*` of the contract runs against the real scripts. prerm runs as a whole, postinst as the blocks `nutzerliste` and `neustart` (step 4b). `loginctl`, `getent`,
    `systemctl` and `logger` are stubs over a folder: the active units are files, every `systemctl --user` call with an action is logged as
    `<user> <action> <units>` (`<user> daemon-reload` without units; it fails when `scheitert` names `daemon-reload` for the user).
    The units in the state failed (field `gescheitert`, decision of the orchestrator, 28.11.2026) are files too; `reset-failed` clears them.
    The expectation is the one of the case file (written by bau-faelle.py)."""

    STUB = r"""
loginctl() { [ -f "$T/loginctl" ] || return 1; cat "$T/loginctl"; }
getent() { [ "$1" = passwd ] || return 2; z=$(awk -F: -v n="$2" '$1==n' "$T/passwd"); [ -n "$z" ] || return 2; printf '%s\n' "$z"; }
logger() { :; }
sleep() { printf x >> "$T/schlaf"; }
# the end of a start of the unit <user>.<unit>: failed, still activating, or active; a start makes a new main process
ergebnis() {
    echo 200 > "$T/pid/$1"
    if [ -e "$T/scheitert/$1" ]; then rm -f "$T/aktiv/$1"; : > "$T/gescheitert/$1"; echo 0 > "$T/pid/$1"; return 1; fi
    rm -f "$T/gescheitert/$1"
    if [ -e "$T/langsam/$1" ]; then rm -f "$T/aktiv/$1"; cp "$T/langsam/$1" "$T/wartet/$1"; else : > "$T/aktiv/$1"; fi
}
# alter_prozess <user>.<unit>: succeeds while the old process still answers (decision of the orchestrator, 22.12.2026); each question uses up one answer
alter_prozess() {
    [ -e "$T/nach/$1" ] || return 1
    c=$(cat "$T/nach/$1")
    if [ "$c" -gt 0 ]; then echo $((c - 1)) > "$T/nach/$1"; return 0; fi
    rm -f "$T/nach/$1"; ergebnis "$1"; return 1
}
id() { [ "$1" = -u ] || return 1; z=$(awk -F: -v n="$2" '$1==n {print $3}' "$T/passwd"); [ -n "$z" ] || return 1; printf '%s\n' "$z"; }
systemctl() {
    if [ "$1" = is-active ]; then
        u=${3#user@}; u=${u%.service}
        grep -qx -- "$u" "$T/manager"
        return
    fi
    [ "$1" = --user ] || return 0
    n=${2#--machine=}; n=${n%@}; shift 2; nb=""
    if [ "$1" = --no-block ]; then nb=" --no-block"; shift; fi
    a=$1; shift
    case "$a" in
        show)
            [ "$1 $2 $3" = "-p MainPID --value" ] || return 1
            if alter_prozess "$n.$4"; then echo 100
            elif [ -e "$T/pid/$n.$4" ]; then cat "$T/pid/$n.$4"
            elif [ -e "$T/aktiv/$n.$4" ]; then echo 100
            else echo 0; fi
            return ;;
        is-active)
            if alter_prozess "$n.$2"; then return 0; fi
            if [ -e "$T/stirbt/$n.$2" ] && [ -e "$T/pid/$n.$2" ] && [ -e "$T/aktiv/$n.$2" ]; then
                rm -f "$T/stirbt/$n.$2" "$T/aktiv/$n.$2"; : > "$T/gescheitert/$n.$2"; return 0
            fi
            if [ -e "$T/wartet/$n.$2" ]; then
                c=$(cat "$T/wartet/$n.$2")
                if [ "$c" -gt 0 ]; then echo $((c - 1)) > "$T/wartet/$n.$2"; return 1; fi
                rm -f "$T/wartet/$n.$2"; : > "$T/aktiv/$n.$2"
            fi
            [ -e "$T/aktiv/$n.$2" ]; return ;;
        is-failed) [ -e "$T/gescheitert/$n.$2" ]; return ;;
    esac
    printf '%s\n' "$n$nb $a${*:+ $*}" >> "$T/aufrufe"
    if [ "$a" = daemon-reload ]; then
        [ ! -e "$T/scheitert/$n.daemon-reload" ]
        return
    fi
    rc=0
    for e in "$@"; do
        case "$a" in
            stop) rm -f "$T/aktiv/$n.$e" ;;
            reset-failed) rm -f "$T/gescheitert/$n.$e" ;;
            start | restart | try-restart)
                if [ "$a" = try-restart ] && [ ! -e "$T/aktiv/$n.$e" ]; then continue; fi
                if [ "$a" = try-restart ] && [ -e "$T/altprozess/$n.$e" ]; then cp "$T/altprozess/$n.$e" "$T/nach/$n.$e"
                else ergebnis "$n.$e" || rc=1; fi ;;
        esac
    done
    return $rc
}
"""

    @classmethod
    def setUpClass(cls):
        cls.faelle = os.path.join(RUST, "spec", "paket", "faelle")
        cls.erwartet = os.path.join(RUST, "spec", "paket", "erwartet")
        cls.namen = sorted(n for n in os.listdir(cls.faelle) if n.startswith("neustart-"))

    def lauf(self, fall, prerm=None, postinst=None):
        with tempfile.TemporaryDirectory(prefix="wb-neustart-") as t:
            for o in ("aktiv", "scheitert", "gescheitert", "langsam", "wartet", "altprozess", "nach", "stirbt", "pid", "einheiten", "daten", os.path.join("daten", "eingerichtet")):
                os.mkdir(os.path.join(t, o))
            # decision of the orchestrator, 18.12.2026: step 4b handles only an account with the mark of the setup
            for uid in fall.get("marken", []):
                open(os.path.join(t, "daten", "eingerichtet", str(uid)), "w").close()
            for e in ("werkbank-stelle.service", "werkbank-kern.service", "werkbank-bruecke.service", "wb-halter.service"):
                open(os.path.join(t, "einheiten", e), "w").close()
            if fall["loginctl"] is not None:
                with open(os.path.join(t, "loginctl"), "w") as d:
                    d.write("".join(f" {u} {n} no active\n" for u, n in fall["loginctl"]))
            with open(os.path.join(t, "passwd"), "w") as d:
                d.write("".join(f"{n}:x:{u}:{u}::/srv/beispiel/{n}:/bin/sh\n" for n, u in fall["passwd"].items()))
            with open(os.path.join(t, "manager"), "w") as d:
                d.write("".join(u + "\n" for u in fall["manager"]))
            for art in ("aktiv", "scheitert", "gescheitert", "stirbt"):
                for n, liste in fall.get(art, {}).items():
                    for e in liste:
                        open(os.path.join(t, art, f"{n}.{e}"), "w").close()
            # decision of the orchestrator, 21.12.2026: `langsam` = polls during which the unit is still activating after its start
            # decision of the orchestrator, 22.12.2026: `altprozess` = questions that the old process still answers with `active` after `try-restart`
            for art in ("langsam", "altprozess"):
                for n, einheiten in fall.get(art, {}).items():
                    for e, abfragen in einheiten.items():
                        with open(os.path.join(t, art, f"{n}.{e}"), "w") as d:
                            d.write(str(abfragen))
            notiz = os.path.join(t, "notiz")
            if fall["notiz"] is not None:
                with open(notiz, "w") as d:
                    d.write(fall["notiz"] + "\n")
            ersetzen = (("/usr/lib/systemd/user", os.path.join(t, "einheiten")), ("/run/werkbank-paket-neustart", notiz),
                        ("/usr/bin/werkbank-pruefen", os.path.join(t, "fehlt")),
                        ("/etc/apparmor.d/usr.lib.werkbank.werkbank-einschluss", os.path.join(t, "fehlt")))
            if fall["skript"] == "prerm":
                text = prerm if prerm is not None else lesen(os.path.join(HIER, PLATTFORM, "prerm"))
                text = text.split("\n", 1)[1]
            else:
                text = postinst if postinst is not None else lesen(os.path.join(HIER, PLATTFORM, "postinst"))
                # halter_fuer comes from step 2c (the user of step 1 when halter.json was written); the case gives it or null
                # the mark of the person (step 4a2, between the two blocks) is the input `marke_neu` of the case, not run here
                text = ('log() { logger -t werkbank-installation "$1"; return 0; }\n'
                        'EINHEITEN="werkbank-stelle.service werkbank-kern.service werkbank-bruecke.service wb-halter.service"\n'
                        'DATEN="$T/daten"\n'
                        + "halter_fuer=" + shlex.quote(fall.get("halter_fuer") or "") + "\n"
                        + "nutzer=" + shlex.quote(fall.get("person") or "") + "\n"
                        + "marke_neu=" + ("1" if fall.get("marke_neu") else "") + "\n"
                        + text[text.index("# --- nutzerliste begin"):text.index("# --- nutzerliste end")]
                        + text[text.index("# --- neustart begin"):text.index("# --- neustart end")])
            for alt, neu in ersetzen:
                text = text.replace(alt, neu)
            umgebung = {k: v for k, v in os.environ.items() if k not in ("SUDO_USER", "DEBCONF_RECONFIGURE")}
            umgebung.update(fall["umgebung"])
            umgebung["T"] = t
            kopf = "set -- " + " ".join(shlex.quote(a) for a in fall["argumente"]) + "\n"
            r = subprocess.run(["sh", "-c", self.STUB + kopf + text], capture_output=True, text=True, check=False, env=umgebung)
            aufrufe = lesen(os.path.join(t, "aufrufe")).splitlines() if os.path.exists(os.path.join(t, "aufrufe")) else []
            # the waits of the check after the starts (one `x` per 0.5 s the script would have slept)
            self.schlaf = len(lesen(os.path.join(t, "schlaf"))) if os.path.exists(os.path.join(t, "schlaf")) else 0
            return {"aufrufe": aufrufe, "ausgabe": (r.stdout + r.stderr).splitlines(), "rc": r.returncode}

    def test_every_case_of_the_contract(self):
        self.assertGreaterEqual(len(self.namen), 15)
        for n in self.namen:
            with open(os.path.join(self.faelle, n), encoding="utf-8") as d:
                fall = json.load(d)
            with open(os.path.join(self.erwartet, n), encoding="utf-8") as d:
                erw = json.load(d)
            with self.subTest(fall=n):
                self.assertEqual(self.lauf(fall), erw)

    def test_a_list_of_sudo_user_only_turns_the_cases_red(self):
        """Counter test: the scripts with the user from SUDO_USER only (as before the decision) miss the cases without sudo and with
        several users."""
        nur_sudo = ('nutzer_liste() {\n    NL_GUT="" NL_AUS=""\n    case "${SUDO_USER:-}" in "" | root) ;; *[!a-z0-9_-]*) ;; [a-z_]*) NL_GUT=$SUDO_USER ;; esac\n'
                    "    return 0\n}\n")
        rot = set()
        for skript in ("prerm", "postinst"):
            text = lesen(os.path.join(HIER, PLATTFORM, skript))
            a, e = text.index("# --- nutzerliste begin"), text.index("# --- nutzerliste end")
            text = text[:a] + "# --- nutzerliste begin\n" + nur_sudo + text[e:]
            for n in self.namen:
                with open(os.path.join(self.faelle, n), encoding="utf-8") as d:
                    fall = json.load(d)
                if fall["skript"] != skript:
                    continue
                with open(os.path.join(self.erwartet, n), encoding="utf-8") as d:
                    erw = json.load(d)
                if self.lauf(fall, **{skript: text}) != erw:
                    rot.add(n[:-5])
        for n in ("neustart-upgrade-ohne-sudo", "neustart-zwei-nutzer", "neustart-name-ungueltig", "neustart-remove-alle-nutzer",
                  "neustart-remove-ohne-sudo"):
            self.assertIn(n, rot)

    def test_daemon_reload_of_each_user_comes_before_try_restart_and_start(self):
        """Decision of the orchestrator, 28.11.2026 (case `neustart-einheit-geaendert`): step 4b reloads the user manager of each user of
        nutzer_liste before its `try-restart`, and before `start` on the path of the old note, so that a changed unit restarts with the
        new definition."""
        block = _block("postinst", "neustart")
        reload = 'systemctl --user --machine="$n@" daemon-reload'
        self.assertEqual(block.count(reload), 1)
        self.assertLess(block.index("for n in $NL_GUT; do"), block.index(reload))
        self.assertLess(block.index(reload), block.index('systemctl --user --machine="$n@" --no-block "$art" $liste'))
        geprueft = 0
        for name in self.namen:
            with open(os.path.join(self.faelle, name), encoding="utf-8") as d:
                fall = json.load(d)
            if fall["skript"] != "postinst":
                continue
            with self.subTest(fall=name):
                gesehen = set()
                for zeile in self.lauf(fall)["aufrufe"]:
                    n, art = zeile.replace(" --no-block", "").split(" ")[:2]
                    if art == "daemon-reload":
                        gesehen.add(n)
                    elif art in ("try-restart", "start"):
                        self.assertIn(n, gesehen, zeile)
                        geprueft += 1
        self.assertGreaterEqual(geprueft, 10)

    def test_without_daemon_reload_the_cases_turn_red(self):
        """Counter test: step 4b without `daemon-reload` (as before the decision) misses the changed unit, the failed reload and the
        path of the old note."""
        text = lesen(os.path.join(HIER, PLATTFORM, "postinst"))
        alt = 'if ! systemctl --user --machine="$n@" daemon-reload >/dev/null 2>&1; then'
        self.assertEqual(text.count(alt), 1)
        text = text.replace(alt, "if false; then")
        rot = set()
        for name in self.namen:
            with open(os.path.join(self.faelle, name), encoding="utf-8") as d:
                fall = json.load(d)
            if fall["skript"] != "postinst":
                continue
            with open(os.path.join(self.erwartet, name), encoding="utf-8") as d:
                erw = json.load(d)
            if self.lauf(fall, postinst=text) != erw:
                rot.add(name[:-5])
        for n in ("neustart-einheit-geaendert", "neustart-reload-scheitert", "neustart-alte-notiz", "neustart-alte-notiz-nur-kern",
                  "neustart-upgrade-ohne-sudo"):
            self.assertIn(n, rot)
        for n in ("neustart-reconfigure", "neustart-ohne-loginctl", "neustart-ohne-manager"):
            self.assertNotIn(n, rot)

    def test_a_failed_unit_gets_reset_failed_and_one_start(self):
        """Decision of the orchestrator, 28.11.2026 (cases `neustart-gescheitert-*`, `neustart-inaktiv-bleibt-aus`): after the reload a unit in
        the state failed gets `reset-failed` and then `start`; each unit of a user gets at most one start, also with the old note."""
        block = _block("postinst", "neustart")
        self.assertEqual(block.count('systemctl --user --machine="$n@" is-failed --quiet "$e"'), 1)
        self.assertLess(block.index('reset-failed $kaputt'), block.index('start $kaputt'))
        geprueft = 0
        for name in self.namen:
            with open(os.path.join(self.faelle, name), encoding="utf-8") as d:
                fall = json.load(d)
            if fall["skript"] != "postinst":
                continue
            with self.subTest(fall=name):
                starts, zurueck = {}, set()
                for zeile in self.lauf(fall)["aufrufe"]:
                    n, art, *einheiten = zeile.replace(" --no-block", "").split(" ")
                    if art == "reset-failed":
                        zurueck.update((n, e) for e in einheiten)
                    elif art in ("try-restart", "start", "restart"):
                        for e in einheiten:
                            starts[(n, e)] = starts.get((n, e), 0) + 1
                self.assertTrue(all(z <= 1 for z in starts.values()), starts)
                markiert = {n for n, uid in fall["passwd"].items() if uid in fall["marken"]}
                for n, liste in fall.get("gescheitert", {}).items():
                    for e in liste:
                        if n not in markiert:
                            # decision of the orchestrator, 18.12.2026: an account without the mark is not touched at all
                            self.assertNotIn((n, e), starts)
                            continue
                        self.assertEqual(starts.get((n, e)), 1, (n, e))
                        geprueft += 1
                        if not (fall["notiz"] or "").startswith(n + " ") or e not in fall["notiz"].split():
                            self.assertIn((n, e), zurueck)
                erst = not (fall["argumente"][1:] and fall["argumente"][1])
                for n, liste in fall["aktiv"].items():
                    for e in set(EINHEITEN_DREI) - set(liste) - set(fall.get("gescheitert", {}).get(n, [])):
                        # the mark of the person is new: its units start after the setup (decision of the orchestrator, 18.12.2026)
                        # (21.12.2026: also a run without an earlier version, whose mark stands already after a break; `erst` is that run)
                        if (fall.get("marke_neu") or erst) and fall.get("person") == n:
                            continue
                        # project decision, 29.11.2026: the one start of the holder of halter.json after a first install
                        if erst and e == "wb-halter.service" and fall.get("halter_fuer") == n:
                            continue
                        if not (fall["notiz"] or "").startswith(n + " "):
                            self.assertNotIn((n, e), starts)
        self.assertGreaterEqual(geprueft, 6)

    def test_without_the_failed_path_the_cases_turn_red(self):
        """Counter test: step 4b without the check of the state failed (as before the decision, only `try-restart`) leaves the failed
        core off; the cases without a failed unit stay green."""
        text = lesen(os.path.join(HIER, PLATTFORM, "postinst"))
        alt = 'if systemctl --user --machine="$n@" is-failed --quiet "$e" >/dev/null 2>&1; then'
        self.assertEqual(text.count(alt), 1)
        text = text.replace(alt, "if false; then")
        rot = set()
        for name in self.namen:
            with open(os.path.join(self.faelle, name), encoding="utf-8") as d:
                fall = json.load(d)
            if fall["skript"] != "postinst":
                continue
            with open(os.path.join(self.erwartet, name), encoding="utf-8") as d:
                erw = json.load(d)
            if self.lauf(fall, postinst=text) != erw:
                rot.add(name[:-5])
        self.assertEqual(rot, {"neustart-gescheitert-startet", "neustart-gescheitert-neben-laufenden", "neustart-inaktiv-bleibt-aus",
                               "neustart-gescheitert-start-scheitert", "neustart-alte-notiz-und-gescheitert",
                               "neustart-erstinstallation-halter-gescheitert"})

    def rot_mit(self, alt, neu):
        """The names of the postinst cases that turn red when `alt` (once in postinst) becomes `neu`."""
        text = lesen(os.path.join(HIER, PLATTFORM, "postinst"))
        self.assertEqual(text.count(alt), 1, alt)
        text = text.replace(alt, neu)
        rot = set()
        for name in self.namen:
            with open(os.path.join(self.faelle, name), encoding="utf-8") as d:
                fall = json.load(d)
            if fall["skript"] != "postinst":
                continue
            with open(os.path.join(self.erwartet, name), encoding="utf-8") as d:
                erw = json.load(d)
            if self.lauf(fall, postinst=text) != erw:
                rot.add(name[:-5])
        return rot

    def test_the_holder_of_halter_json_starts_once_after_a_first_install(self):
        """Project decision, 29.11.2026 (contract "Start der Dienste ohne Neuanmeldung", cases `neustart-erstinstallation-*`): after a first
        install step 4b starts the holder of the user of halter.json once, when its user manager runs and the unit neither runs nor failed.
        halter_fuer is set only after step 2c wrote halter.json."""
        postinst = lesen(os.path.join(HIER, PLATTFORM, "postinst"))
        self.assertIn('    if halter_json; then ss_halter; halter_fuer=$nutzer; else log "werkbank: halter.json nicht geschrieben"; fi\n', postinst)
        self.assertLess(postinst.index('halter_fuer=""\n'), postinst.index("halter_fuer=$nutzer"))
        self.assertEqual(postinst.count("halter_fuer="), 2)
        block = _block("postinst", "neustart")
        self.assertIn('[ -z "${2:-}" ] && erstinstallation=1\n', block)
        self.assertEqual(block.count('systemctl --user --machine="$n@" --no-block start "$erst"'), 1)
        self.assertLess(block.index('start $kaputt'), block.index('start "$erst"'))
        erst = {n[:-5] for n in self.namen if n.startswith("neustart-erstinstallation-")}
        self.assertGreaterEqual(len(erst), 9)
        # counter tests: without the start, with the start after every configure, and for every user of the list
        self.assertEqual(self.rot_mit('[ -z "${2:-}" ] && erstinstallation=1\n', ":\n"),
                         {"neustart-erstinstallation-halter-startet", "neustart-erstinstallation-leere-version",
                          "neustart-erstinstallation-nur-der-nutzer-von-halter-json", "neustart-erstinstallation-start-scheitert",
                          "neustart-marke-neu-erstinstallation", "neustart-pruefung-start-nach-einrichtung-langsam", "neustart-wiederanlauf-nach-marke",
                          "neustart-wiederanlauf-nach-marke-leere-version",
                          "neustart-wiederanlauf-anderes-konto-bleibt-aus"})
        self.assertEqual(self.rot_mit('[ -z "${2:-}" ] && erstinstallation=1\n', "erstinstallation=1\n"),
                         {"neustart-upgrade-gestoppter-halter-bleibt-aus", "neustart-wiederanlauf-upgrade-startet-gestoppte-nicht"})
        self.assertEqual(self.rot_mit('[ -n "$halter_fuer" ] && [ "$n" = "$halter_fuer" ]', "true"),
                         {"neustart-erstinstallation-ohne-halter-json", "neustart-erstinstallation-nur-der-nutzer-von-halter-json",
                          "neustart-wiederanlauf-anderes-konto-bleibt-aus"})
        # a unit in a list never gets the second start
        self.assertEqual(self.rot_mit('*" wb-halter.service "*) ;;', "*\"never\"*) ;;"),
                         {"neustart-erstinstallation-halter-laeuft-schon", "neustart-erstinstallation-halter-gescheitert"})

    def test_a_rerun_after_the_mark_starts_the_units_of_the_person(self):
        """Decision of the orchestrator, 21.12.2026 (mechanism 2, `dpkg --configure -a` after a break between step 4a2 and step 4b): a run without an
        earlier version starts every unit of the person that is in no list, also when the mark stood already. Counter test: with the old
        condition (only a new mark) the three cases of the rerun turn red, and the cases of an upgrade stay green."""
        alt = 'if { [ -n "$marke_neu" ] || [ -n "$erstinstallation" ]; } && [ "$n" = "$nutzer" ]; then'
        self.assertEqual(self.rot_mit(alt, 'if [ -n "$marke_neu" ] && [ "$n" = "$nutzer" ]; then'),
                         {"neustart-wiederanlauf-nach-marke", "neustart-wiederanlauf-nach-marke-leere-version", "neustart-wiederanlauf-anderes-konto-bleibt-aus"})
        # the other way: starting for every run of the person (also an upgrade) turns the case of the stopped unit red
        self.assertEqual(self.rot_mit(alt, 'if [ "$n" = "$nutzer" ]; then'), {"neustart-wiederanlauf-upgrade-startet-gestoppte-nicht"})


class NeustartZaehlung(unittest.TestCase):
    """Decision of the orchestrator, 21.12.2026 (contract "Upgrade und laufende Dienste", "Startgrenze"; alt: no call): step 4b clears the count of the
    start limit of core and bridge with one `reset-failed` before the restart of each user. Measured in a throwaway VM: after three crashes within 60 s the
    restart of the upgrade was the fourth start, core `failed`, bridge `inactive`, `apt` ended with 0. The stub of `Neustart` plus a counter per unit that
    refuses the fourth start and sets its count to 0 at `reset-failed`; the seed `VOR_ZAEHLER` is the count before the upgrade."""

    STUB = Neustart.STUB
    lauf = Neustart.lauf
    rot_mit = Neustart.rot_mit
    AUFRUF = 'systemctl --user --machine="$n@" reset-failed werkbank-kern.service werkbank-bruecke.service >/dev/null 2>&1 || true'

    @classmethod
    def setUpClass(cls):
        Neustart.setUpClass.__func__(cls)
        zaehl = Neustart.STUB
        alt = 'reset-failed) rm -f "$T/gescheitert/$n.$e" ;;'
        assert zaehl.count(alt) == 1
        zaehl = zaehl.replace(alt, 'reset-failed) rm -f "$T/gescheitert/$n.$e"; mkdir -p "$T/zaehler"; echo 0 > "$T/zaehler/$n.$e" ;;')
        alt = 'if [ "$a" = try-restart ] && [ ! -e "$T/aktiv/$n.$e" ]; then continue; fi\n'
        assert zaehl.count(alt) == 1
        zaehl = zaehl.replace(alt, alt + (
            '                mkdir -p "$T/zaehler"\n'
            '                c=$(cat "$T/zaehler/$n.$e" 2>/dev/null) || case $e in werkbank-kern.service | werkbank-bruecke.service) c=${VOR_ZAEHLER:-0} ;; *) c=0 ;; esac\n'
            '                echo $((c + 1)) > "$T/zaehler/$n.$e"\n'
            '                if [ "$c" -ge 3 ]; then rm -f "$T/aktiv/$n.$e"; : > "$T/gescheitert/$n.$e"; rc=1; continue; fi\n'))
        cls.STUB_GRENZE = zaehl

    def fall(self, name):
        with open(os.path.join(self.faelle, name + ".json"), encoding="utf-8") as d:
            return json.load(d)

    def mit_grenze(self, name, text=None, vor=3):
        fall = self.fall(name)
        fall["umgebung"] = dict(fall["umgebung"], VOR_ZAEHLER=str(vor))
        stand = type("Stand", (), {"STUB": self.STUB_GRENZE})()
        return Neustart.lauf(stand, fall, postinst=text)

    def test_one_call_names_both_units_before_the_restart(self):
        block = _block("postinst", "neustart")
        self.assertEqual(block.count(self.AUFRUF), 1)
        self.assertLess(block.index('systemctl --user --machine="$n@" daemon-reload'), block.index(self.AUFRUF))
        self.assertLess(block.index(self.AUFRUF), block.index('systemctl --user --machine="$n@" --no-block "$art" $liste'))
        # the call sits in the branch of the units to restart: a user without a running unit gets none
        self.assertLess(block.index('if [ -n "$liste" ]; then'), block.index(self.AUFRUF))
        self.assertLess(block.index(self.AUFRUF), block.index('if [ -n "$kaputt" ]; then'))

    def test_after_three_crashes_the_upgrade_keeps_core_and_bridge_running(self):
        """Case S7 of the measurement: three starts within 60 s, then the upgrade. With the call both units run after it and no line says otherwise."""
        for name in ("neustart-upgrade-ohne-sudo", "neustart-upgrade-mit-sudo", "neustart-zwei-nutzer"):
            with self.subTest(fall=name):
                r = self.mit_grenze(name)
                self.assertEqual(r["rc"], 0)
                self.assertFalse([z for z in r["ausgabe"] if "laeuft nach dem Neustart nicht" in z], r["ausgabe"])
                self.assertEqual(self.mit_grenze(name, vor=0)["ausgabe"], r["ausgabe"])

    def test_without_the_call_the_fourth_start_is_refused(self):
        """Counter test: without the call (as before the decision) the restart is the fourth start; core and bridge stay off and the lines name both."""
        text = lesen(os.path.join(HIER, PLATTFORM, "postinst"))
        self.assertEqual(text.count(self.AUFRUF), 1)
        ohne = text.replace(self.AUFRUF, ":")
        r = self.mit_grenze("neustart-upgrade-ohne-sudo", ohne)
        genannt = [z for z in r["ausgabe"] if "laeuft nach dem Neustart nicht" in z]
        self.assertEqual(len(genannt), 2, r["ausgabe"])
        self.assertIn("werkbank-kern.service", genannt[0])
        self.assertIn("werkbank-bruecke.service", genannt[1])
        self.assertEqual(r["rc"], 0, "the installation goes on")
        # with the count below the limit the same script runs through, so the case above is the call and not the stub
        self.assertEqual([z for z in self.mit_grenze("neustart-upgrade-ohne-sudo", ohne, vor=2)["ausgabe"] if "laeuft nach dem Neustart nicht" in z], [])

    def test_a_call_for_the_core_alone_leaves_the_bridge_refused(self):
        """Counter test (measurement S6): `reset-failed` must name the bridge too, it keeps its own count."""
        text = lesen(os.path.join(HIER, PLATTFORM, "postinst"))
        nur_kern = text.replace(self.AUFRUF, self.AUFRUF.replace(" werkbank-bruecke.service", ""))
        genannt = [z for z in self.mit_grenze("neustart-upgrade-ohne-sudo", nur_kern)["ausgabe"] if "laeuft nach dem Neustart nicht" in z]
        self.assertEqual(len(genannt), 1, genannt)
        self.assertIn("werkbank-bruecke.service", genannt[0])

    def test_the_cases_turn_red_without_the_call(self):
        """Counter test: every case with a unit to restart lists the call; the cases without such a unit do not."""
        rot = self.rot_mit(self.AUFRUF, ":")
        for n in ("neustart-upgrade-ohne-sudo", "neustart-zwei-nutzer", "neustart-nur-laufende", "neustart-alte-notiz", "neustart-alte-notiz-nur-kern",
                  "neustart-marke-neu-upgrade-aus-alter-fassung", "neustart-upgrade-mit-stelle"):
            self.assertIn(n, rot)
        for n in ("neustart-reconfigure", "neustart-ohne-loginctl", "neustart-ohne-manager", "neustart-gescheitert-startet",
                  "neustart-inaktiv-bleibt-aus", "neustart-erstinstallation-halter-startet"):
            self.assertNotIn(n, rot)

    # --- decision of the orchestrator, 21.12.2026 (alt: the starts waited for their jobs, the check asked once): `--no-block` and a shared wait of 10 s

    def test_every_start_of_step_4b_is_no_block(self):
        block = _block("postinst", "neustart")
        offen = [z.strip() for z in block.split("\n") if not z.lstrip().startswith("#")
                 and re.search(r'systemctl --user --machine="\$n@" (start|restart|try-restart|"\$art")', z)]
        self.assertEqual(offen, [])
        self.assertEqual(len(re.findall(r'--machine="\$n@" --no-block ', block)), 4)

    def test_the_check_waits_while_the_unit_is_activating(self):
        r = self.lauf(self.fall("neustart-pruefung-activating-dann-active"))
        self.assertEqual([z for z in r["ausgabe"] if "laeuft nach dem Neustart nicht" in z], [])
        self.assertEqual(self.schlaf, 3, "three polls found the unit activating: three steps of 0.5 s")
        self.lauf(self.fall("neustart-upgrade-ohne-sudo"))
        self.assertEqual(self.schlaf, 0, "a unit that is active at once costs no wait")

    def test_the_wait_ends_after_ten_seconds_with_the_old_line(self):
        r = self.lauf(self.fall("neustart-pruefung-frist-ueberschritten"))
        self.assertEqual(self.schlaf, 20)
        self.assertEqual(r["rc"], 0)
        self.assertEqual([z for z in r["ausgabe"] if "laeuft nach dem Neustart nicht" in z],
                         ["werkbank: Einheit werkbank-kern.service von wb laeuft nach dem Neustart nicht (Startgrenze oder Fehler); systemctl --user status werkbank-kern.service"])
        r = self.lauf(self.fall("neustart-pruefung-frist-genau"))
        self.assertEqual((self.schlaf, [z for z in r["ausgabe"] if "laeuft nach dem Neustart nicht" in z]), (20, []))

    def test_ten_seconds_are_one_budget_for_all_units_and_users(self):
        r = self.lauf(self.fall("neustart-pruefung-frist-gemeinsam"))
        self.assertEqual(self.schlaf, 20, "not 20 steps for each unit")
        self.assertEqual(len([z for z in r["ausgabe"] if "laeuft nach dem Neustart nicht" in z]), 2)
        # a unit that never runs (case `neustart-startgrenze`) uses the budget once, and the line stays
        r = self.lauf(self.fall("neustart-startgrenze"))
        self.assertEqual((self.schlaf, len([z for z in r["ausgabe"] if "laeuft nach dem Neustart nicht" in z])), (20, 1))

    def test_a_unit_counts_only_with_a_new_main_process_and_is_asked_again_after_the_wait(self):
        """Decision of the orchestrator, 22.12.2026 (alt: the first `active` ended the check of a unit). Counter tests: without the comparison of the main process the
        decision point that fails at its new start counts as running, and without the second question a unit that ends right after `active` does."""
        for name, schlaf in (("alter-prozess-stelle-scheitert", 20), ("alter-prozess-dann-neuer", 2), ("alter-prozess-bleibt", 20), ("stelle-endet-nach-active", 0)):
            self.lauf(self.fall("neustart-pruefung-" + name))
            self.assertEqual(self.schlaf, schlaf, name)
        rot = self.rot_mit('case " $ns_alt " in *" $2=$ns_pid "*) return 1 ;; esac', ":")
        self.assertEqual(rot, {"neustart-pruefung-alter-prozess-bleibt"}, "the second question alone finds the failed start")
        rot = self.rot_mit('            ns_laeuft "$n" "$e" || ns_melden "$n" "$e"\n', "            :\n")
        self.assertEqual(rot, {"neustart-pruefung-stelle-endet-nach-active"}, "the main process alone finds the failed start")
        # both gone: the check as it was before the decision
        text = lesen(os.path.join(HIER, PLATTFORM, "postinst"))
        for alt, neu in (('until ns_laeuft "$n" "$e"; do', 'until systemctl --user --machine="$n@" is-active --quiet "$e" >/dev/null 2>&1; do'), ('            ns_laeuft "$n" "$e" || ns_melden "$n" "$e"\n', "            :\n")):
            self.assertEqual(text.count(alt), 1)
            text = text.replace(alt, neu)
        r = self.lauf(self.fall("neustart-pruefung-alter-prozess-stelle-scheitert"), postinst=text)
        self.assertEqual([z for z in r["ausgabe"] if "laeuft nach dem Neustart nicht" in z], [], "the failed decision point counted as running")

    def test_the_cases_of_the_wait_turn_red_without_the_budget_or_with_a_budget_per_unit(self):
        """Counter tests: no wait (as before the decision) and a fresh budget for every unit."""
        rot = self.rot_mit("frist_rest=20\n", "frist_rest=0\n")
        for n in ("neustart-pruefung-activating-dann-active", "neustart-pruefung-frist-genau", "neustart-pruefung-start-nach-einrichtung-langsam"):
            self.assertIn(n, rot)
        self.assertNotIn("neustart-upgrade-ohne-sudo", rot)
        rot = self.rot_mit("        for e in $liste $kaputt $erst $einr; do\n            until ", "        for e in $liste $kaputt $erst $einr; do\n            frist_rest=20\n            until ")
        self.assertIn("neustart-pruefung-frist-gemeinsam", rot)
        self.assertNotIn("neustart-pruefung-frist-ueberschritten", rot)


class Rueckkehr(unittest.TestCase):
    """Mechanism 4 (decision of the orchestrator, 21.12.2026): `prerm upgrade <target>` with a target older than the installed version prepares the return
    (block `ruecksprung` of prerm): one fixed line with code 40, and a unit that the target does not list is stopped and switched off (code 41); an
    unreadable list of the target changes nothing (code 42)."""

    EINHEITEN = ("werkbank-stelle.service", "werkbank-kern.service", "werkbank-bruecke.service", "wb-halter.service")

    def lauf(self, argumente, eigene="0.1.1", ziel_liste='EINHEITEN="werkbank-kern.service werkbank-bruecke.service wb-halter.service"\n', nutzer="anna", dpkg_query=True):
        """Runs the block against made-up files: (rc, journal lines, calls of systemctl)."""
        with tempfile.TemporaryDirectory() as t0:
            t = os.path.realpath(t0)
            journal, aufrufe, einheiten, ziel = (os.path.join(t, n) for n in ("journal", "aufrufe", "einheiten", "ziel-postinst"))
            os.makedirs(einheiten)
            for e in self.EINHEITEN:
                with open(os.path.join(einheiten, e), "w") as d:
                    d.write("[Unit]\n")
            if ziel_liste is not None:
                with open(ziel, "w") as d:
                    d.write("#!/bin/sh\n" + ziel_liste)
            block = _block("prerm", "ruecksprung").replace("/var/lib/dpkg/tmp.ci/postinst", ziel)
            kopf = (f"logger() {{ shift 2; printf '%s\\n' \"$*\" >> {shlex.quote(journal)}; }}\n"
                    f"systemctl() {{ printf '%s\\n' \"$*\" >> {shlex.quote(aufrufe)}; return 0; }}\n"
                    f"nutzer_liste() {{ NL_GUT={shlex.quote(nutzer)}; NL_AUS=''; }}\n"
                    + (f"dpkg_query() {{ printf '%s' {shlex.quote(eigene)}; }}\n" if dpkg_query else "dpkg_query() { return 1; }\n") +
                    "dpkg() { [ \"$1\" = --compare-versions ] || return 2; [ \"$3\" = lt ] || return 2; [ \"$2\" != \"$4\" ] && "
                    "[ \"$(printf '%s\\n%s\\n' \"$2\" \"$4\" | sort -V | head -n 1)\" = \"$2\" ]; }\n"
                    f"EINHEITEN_ORDNER={shlex.quote(einheiten)}\n")
            block = block.replace("dpkg-query", "dpkg_query")
            r = subprocess.run(["sh", "-c", kopf + block, "sh"] + argumente, capture_output=True, text=True, check=False)
            return r.returncode, _journal(journal), _journal(aufrufe)

    def test_an_older_target_notes_the_return_and_drops_the_unit_the_target_lacks(self):
        rc, journal, aufrufe = self.lauf(["upgrade", "0.1.0"])
        self.assertEqual(rc, 0)
        self.assertEqual(journal, ["werkbank: Rueckkehr von Version 0.1.1 auf 0.1.0, Code 40",
                                   "werkbank: Einheit werkbank-stelle.service gehoert nicht zur Version 0.1.0, gestoppt und abgeschaltet, Code 41"])
        self.assertEqual(aufrufe, ["--user --machine=anna@ stop werkbank-stelle.service", "--user --machine=anna@ reset-failed werkbank-stelle.service",
                                   "--global disable werkbank-stelle.service"])

    def test_remove_stops_the_hub_units_of_the_sessions_after_the_four_units_and_an_upgrade_stops_nothing(self):
        text = lesen(os.path.join(HIER, PLATTFORM, "prerm"))
        schleife = text[text.index('if [ "$1" != upgrade ] && command -v systemctl'):text.index("# --- ruecksprung begin")]
        self.assertLess(schleife.index('stop "$e"'), schleife.index("werkbank-mcp-hub@*.socket"))
        self.assertEqual(schleife.count("werkbank-mcp-hub@*.service"), 1)
        self.assertIn('[ "$1" != upgrade ]', schleife)

    def test_a_target_with_every_unit_changes_no_unit(self):
        rc, journal, aufrufe = self.lauf(["upgrade", "0.1.0"], ziel_liste='EINHEITEN="werkbank-stelle.service werkbank-kern.service werkbank-bruecke.service wb-halter.service"\n')
        self.assertEqual((rc, journal, aufrufe), (0, ["werkbank: Rueckkehr von Version 0.1.1 auf 0.1.0, Code 40"], []))

    def test_an_unreadable_list_of_the_target_changes_nothing_and_says_so_with_code_42(self):
        for liste in (None, "# no list here\n", 'EINHEITEN=""\n'):
            with self.subTest(liste=liste):
                rc, journal, aufrufe = self.lauf(["upgrade", "0.1.0"], ziel_liste=liste)
                self.assertEqual((rc, aufrufe), (0, []))
                self.assertEqual(journal, ["werkbank: Rueckkehr von Version 0.1.1 auf 0.1.0, Code 40",
                                           "werkbank: Rueckkehr auf Version 0.1.0, Einheiten der Zielfassung nicht lesbar, keine Einheit geaendert, Code 42"])

    def test_the_same_or_a_newer_target_and_the_other_calls_say_nothing(self):
        for argumente in (["upgrade", "0.1.1"], ["upgrade", "0.1.2"], ["upgrade"], ["remove"], ["deconfigure"]):
            with self.subTest(argumente=argumente):
                self.assertEqual(self.lauf(argumente), (0, [], []))

    def test_without_the_version_of_the_installed_package_nothing_happens(self):
        self.assertEqual(self.lauf(["upgrade", "0.1.0"], dpkg_query=False), (0, [], []))

    def test_the_block_stands_after_the_stop_of_remove_and_before_the_profile_and_never_stops_the_removal(self):
        text = lesen(os.path.join(HIER, PLATTFORM, "prerm"))
        self.assertLess(text.index("stop 'werkbank-mcp-hub@*.socket' 'werkbank-mcp-hub@*.service' >/dev/null 2>&1 || true\n    done\nfi\n# --- ruecksprung begin"),
                        text.index("# --- ruecksprung end"))
        self.assertLess(text.index("# --- ruecksprung end"), text.index('apparmor_parser -R "$profil"'))
        block = _block("prerm", "ruecksprung")
        self.assertNotIn("exit ", block)


EINHEITEN_DREI = ("werkbank-kern.service", "werkbank-bruecke.service", "wb-halter.service")


def _block(skript, name):
    text = open(os.path.join(HIER, PLATTFORM, skript), encoding="utf-8").read()
    return text[text.index(f"# --- {name} begin"):text.index(f"# --- {name} end")]


def _referenz():
    sys.path.insert(0, os.path.join(RUST, "spec", "paket"))
    import referenz
    return referenz


def _stand(passwd, group):
    """The form `systemnutzer` of rust/spec/paket from the texts of passwd and group."""
    gruppen = [z.split(":") for z in group.splitlines() if z]
    namen = {g[2]: g[0] for g in gruppen}
    konten = [{"name": f[0], "uid": int(f[2]), "gruppe": namen.get(f[3], f[3]), "heim": f[5], "shell": f[6]}
              for f in (z.split(":") for z in passwd.splitlines() if z)]
    return {"konten": konten, "gruppen": [{"name": g[0], "gid": int(g[2]), "mitglieder": [m for m in g[3].split(",") if m]} for g in gruppen]}


class Systemnutzer(unittest.TestCase):
    """Part A2, "Konto und Gruppen (`preinst`)": the block systemnutzer of preinst against made-up passwd and group files. The stubs of adduser
    and addgroup write the lines that the real tools would write; each result is judged by referenz.systemnutzer_code as well."""

    PERSON_P = "root:x:0:0:root:/root:/bin/sh\nnutzer1:x:1000:1000::/srv/beispiel/heim/nutzer1:/bin/bash\n"
    PERSON_G = "root:x:0:\nsudo:x:27:nutzer1\nnutzer1:x:1000:\n"
    HALTER_P = "wb-halter:x:998:998::/nonexistent:/usr/sbin/nologin\n"
    HALTER_G = "wb-halter:x:998:\n"
    ROLLEN_G = "wb-hub:x:997:\nwb-bruecke:x:996:\nwb-oberflaeche:x:995:\n"

    @classmethod
    def setUpClass(cls):
        cls.ref = _referenz()
        cls.block = _block("preinst", "systemnutzer")

    def lauf(self, passwd, group, schritt=2, adduser_rc=0):
        with tempfile.TemporaryDirectory() as t0:
            t = os.path.realpath(t0)
            p, g, aufrufe, journal = (os.path.join(t, n) for n in ("passwd", "group", "aufrufe", "journal"))
            for pfad, inhalt in ((p, passwd), (g, group)):
                with open(pfad, "w") as d:
                    d.write(inhalt)
            # adduser --system --group: account 998 with group 998; --ingroup: the gid of that group. addgroup --system: the next free gid
            # from 997 down.
            kopf = _journal_kopf(journal) + (
                f"P={shlex.quote(p)}; G={shlex.quote(g)}; A={shlex.quote(aufrufe)}\n"
                f"adduser() {{ echo \"adduser $*\" >> \"$A\"; [ {adduser_rc} -eq 0 ] || return {adduser_rc}; for n; do :; done; "
                "case \" $* \" in *' --ingroup '*) h=$(grep \"^$n:\" \"$G\" | cut -d: -f3) ;; "
                "*) h=998; printf '%s:x:998:\\n' \"$n\" >> \"$G\" ;; esac; "
                "printf '%s:x:998:%s::/nonexistent:/usr/sbin/nologin\\n' \"$n\" \"$h\" >> \"$P\"; }\n"
                "addgroup() { echo \"addgroup $*\" >> \"$A\"; for n; do :; done; i=997; "
                "while cut -d: -f3 \"$G\" | grep -qx $i; do i=$((i - 1)); done; printf '%s:x:%s:\\n' \"$n\" $i >> \"$G\"; }\n"
                f"SCHRITT={schritt}\n")
            block = self.block.replace("SN_PASSWD=/etc/passwd", "SN_PASSWD=\"$P\"").replace("SN_GROUP=/etc/group", "SN_GROUP=\"$G\"")
            r = subprocess.run(["sh", "-c", kopf + block + "systemnutzer\necho fertig"], capture_output=True, text=True, check=False)
            return r, _journal(aufrufe), _journal(journal), lesen(p), lesen(g)

    def urteil(self, vorher_p, vorher_g, r, p, g):
        return self.ref.systemnutzer_code({"vorher": _stand(vorher_p, vorher_g), "nachher": _stand(p, g), "preinst_rc": r.returncode})

    def test_installation_makes_the_account_and_the_three_role_groups(self):
        r, aufrufe, journal, p, g = self.lauf(self.PERSON_P, self.PERSON_G)
        self.assertEqual((r.returncode, r.stdout), (0, "fertig\n"), r.stderr)
        self.assertEqual(aufrufe, ["adduser --system --group --no-create-home --home /nonexistent --shell /usr/sbin/nologin wb-halter",
                                   "addgroup --system wb-hub", "addgroup --system wb-bruecke", "addgroup --system wb-oberflaeche"])
        self.assertEqual((p, g), (self.PERSON_P + self.HALTER_P, self.PERSON_G + self.HALTER_G + self.ROLLEN_G))
        self.assertEqual(journal, [])
        self.assertIsNone(self.urteil(self.PERSON_P, self.PERSON_G, r, p, g))

    def test_an_account_and_groups_in_the_form_stay_unchanged(self):
        vp, vg = self.PERSON_P + self.HALTER_P, self.PERSON_G + self.HALTER_G + self.ROLLEN_G
        r, aufrufe, journal, p, g = self.lauf(vp, vg)
        self.assertEqual((r.returncode, aufrufe, journal, p, g), (0, [], [], vp, vg), r.stderr)
        self.assertIsNone(self.urteil(vp, vg, r, p, g))

    def test_a_role_group_of_step_one_is_taken_and_the_rest_made(self):
        vg = self.PERSON_G + "wb-bruecke:x:996:\n"
        r, aufrufe, _, p, g = self.lauf(self.PERSON_P, vg)
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertNotIn("addgroup --system wb-bruecke", aufrufe)
        self.assertEqual(aufrufe[1:], ["addgroup --system wb-hub", "addgroup --system wb-oberflaeche"])
        self.assertIsNone(self.urteil(self.PERSON_P, vg, r, p, g))

    def test_the_group_wb_halter_without_the_account_becomes_its_primary_group(self):
        vg = self.PERSON_G + self.HALTER_G
        r, aufrufe, _, p, g = self.lauf(self.PERSON_P, vg)
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertEqual(aufrufe[0], "adduser --system --ingroup wb-halter --no-create-home --home /nonexistent --shell /usr/sbin/nologin wb-halter")
        self.assertIn(self.HALTER_P, p)
        self.assertIsNone(self.urteil(self.PERSON_P, vg, r, p, g))

    def test_a_foreign_form_stops_with_24_and_changes_nothing(self):
        zeile = "werkbank: Konto oder Gruppe wb-* besteht in fremder Form, Code 24"
        hp, hg, rg = self.HALTER_P, self.HALTER_G, self.ROLLEN_G
        faelle = [
            ("shell", hp.replace("/usr/sbin/nologin", "/bin/bash"), hg + rg),
            ("home", hp.replace("/nonexistent", "/var/lib/wb-halter"), hg + rg),
            ("uid 1001", hp.replace(":998:998:", ":1001:998:"), hg + rg),
            ("uid 99", hp.replace(":998:998:", ":99:998:"), hg + rg),
            ("uid 0998", hp.replace(":998:998:", ":0998:998:"), hg + rg),
            ("primary group nogroup", hp.replace(":998:998:", ":998:65534:"), hg + rg + "nogroup:x:65534:\n"),
            ("account without its group", hp, rg),
            ("account twice", hp + hp, hg + rg),
            ("member of wb-hub", hp, hg + rg.replace("wb-hub:x:997:", "wb-hub:x:997:nutzer1")),
            ("member of wb-halter", hp, hg.replace(":998:", ":998:nutzer1") + rg),
            ("gid of wb-oberflaeche 1003", hp, hg + rg.replace(":995:", ":1003:")),
            ("password of wb-bruecke", hp, hg + rg.replace("wb-bruecke:x:", "wb-bruecke:$6$a$b:")),
            ("group twice", hp, hg + rg + "wb-hub:x:994:\n"),
            ("role group alone, but with a member", "", rg.replace("wb-bruecke:x:996:", "wb-bruecke:x:996:nutzer1")),
            ("primary group of another account", hp + "dienst:x:1002:996::/srv/beispiel/d:/usr/sbin/nologin\n", hg + rg),
            ("wb-halter as primary group of another account", hp + "dienst:x:1002:998::/srv/beispiel/d:/usr/sbin/nologin\n", hg + rg),
        ]
        for grund, extra_p, extra_g in faelle:
            with self.subTest(grund):
                vp, vg = self.PERSON_P + extra_p, self.PERSON_G + extra_g
                r, aufrufe, journal, p, g = self.lauf(vp, vg)
                self.assertEqual((r.returncode, r.stdout, r.stderr.strip()), (24, "", zeile))
                self.assertEqual((aufrufe, journal, p, g), ([], [zeile], vp, vg))
                if grund not in ("account twice", "group twice", "password of wb-bruecke", "uid 0998"):
                    # the form `systemnutzer` has no password field and no double names; there the shell check alone holds
                    self.assertIsNone(self.urteil(vp, vg, r, p, g), grund)

    def test_a_failed_adduser_is_exit_1_and_makes_no_group(self):
        r, aufrufe, journal, p, g = self.lauf(self.PERSON_P, self.PERSON_G, adduser_rc=1)
        self.assertEqual((r.returncode, r.stderr.strip()), (1, "werkbank: Konto wb-halter nicht angelegt"))
        self.assertEqual(len(aufrufe), 1)
        self.assertEqual((p, g), (self.PERSON_P, self.PERSON_G))
        self.assertEqual(self.urteil(self.PERSON_P, self.PERSON_G, r, p, g), "konto_fehlt")

    def test_step_one_makes_nothing(self):
        r, aufrufe, journal, p, g = self.lauf(self.PERSON_P, self.PERSON_G, schritt=1)
        self.assertEqual((r.returncode, aufrufe, journal, p, g), (0, [], [], self.PERSON_P, self.PERSON_G), r.stderr)

    def test_preinst_carries_step_one_and_calls_the_block_after_part_a3(self):
        text = lesen(os.path.join(HIER, PLATTFORM, "preinst"))
        self.assertEqual(text.count("\nSCHRITT=1\n"), 1)
        self.assertTrue(text.endswith("\nvorgabe_konto\nsystemnutzer\nexit 0\n"))
        self.assertEqual(self.ref.PREINST_FREMD, 24)
        self.assertEqual(self.ref.SYSTEMGRUPPEN, ("wb-halter", "wb-hub", "wb-bruecke", "wb-oberflaeche"))
        self.assertIn('SN_ROLLEN="wb-hub wb-bruecke wb-oberflaeche"', self.block)


class HubImPaket(unittest.TestCase):
    """The MCP hub in the deb (decision of the orchestrator, 18.12.2026; contract rust/spec/paket, "Rollengruppe und Rollenprogramm", addendum role hub):
    program, role group, two template units that are not enabled, and the check that the unit carries no option implying NoNewPrivileges."""

    @classmethod
    def setUpClass(cls):
        cls.ref = _referenz()
        cls.ordner = os.path.join(HIER, PLATTFORM)
        cls.dienst = lesen(os.path.join(cls.ordner, "werkbank-mcp-hub-einheit.service"))
        cls.steckdose = lesen(os.path.join(cls.ordner, "werkbank-mcp-hub-steckdose.socket"))

    def test_program_and_both_units_are_in_the_list_with_the_right_kind(self):
        sys.path.insert(0, os.path.join(RUST, "spec", "paket"))
        positiv = self.ref.liste_lesen(lesen(os.path.join(self.ordner, "lieferumfang.txt")), PLATTFORM)
        self.assertIn(("dienst", "usr/lib/werkbank/werkbank-mcp-hub", "bin:mcp-hub:werkbank-mcp-hub"), positiv)
        self.assertIn(("daten", "usr/lib/systemd/user/werkbank-mcp-hub@.service", "datei:paket/ubuntu-26.04-x64/werkbank-mcp-hub-einheit.service"), positiv)
        self.assertIn(("daten", "usr/lib/systemd/user/werkbank-mcp-hub@.socket", "datei:paket/ubuntu-26.04-x64/werkbank-mcp-hub-steckdose.socket"), positiv)
        self.assertTrue(os.path.isfile(os.path.join(RUST, "crates", "mcp-hub", "Cargo.toml")))

    def test_the_unit_has_the_form_of_the_contract_of_the_hub(self):
        self.assertEqual(self.dienst, "[Unit]\nDescription=werkbank MCP-Hub der Sitzung %i\n\n[Service]\nType=exec\n"
                         "ExecStart=/usr/lib/werkbank/werkbank-mcp-hub --start %t/werkbank/hub/%i/start.json\n"
                         "StandardInput=socket\nStandardOutput=socket\nStandardError=journal\nUMask=0077\nRestart=no\n")
        for zeile in ("ListenStream=%t/werkbank/hub/%i/mcp.sock", "Accept=no", "SocketMode=0600"):
            self.assertIn(zeile + "\n", self.steckdose)
        self.assertNotIn("[Install]", self.dienst + self.steckdose)

    def test_the_unit_carries_no_option_that_implies_no_new_privileges_nor_a_sandbox_of_the_user_manager(self):
        schluessel = [z.split("=")[0] for z in self.dienst.split("\n") if "=" in z]
        for k in self.ref.KERN_EINHEIT_NNP_SCHLUESSEL + ("PrivateUsers", "ProtectSystem", "ProtectHome", "PrivateTmp"):
            self.assertNotIn(k, schluessel)
        self.assertIsNone(self.ref.kern_einheit_code({"text": self.dienst, "einheit": "hub"}))

    def test_the_check_of_the_build_refuses_each_option_of_the_list_in_the_hub_unit(self):
        for k in self.ref.KERN_EINHEIT_NNP_SCHLUESSEL:
            with self.subTest(k):
                text = self.dienst.replace("[Service]\n", f"[Service]\n{k}=yes\n", 1)
                self.assertEqual(self.ref.kern_einheit_code({"text": text, "einheit": "hub"}), "hub_einheit_nonewprivs")
        bau = bau_modul()
        with tempfile.TemporaryDirectory() as t0:
            stufe = os.path.join(t0, "stufe")
            rel = self.ref.HUB_EINHEIT
            os.makedirs(os.path.dirname(os.path.join(stufe, rel)))
            for text, erwartet in ((self.dienst, False), (self.dienst.replace("[Service]\n", "[Service]\nNoNewPrivileges=yes\n", 1), True)):
                with open(os.path.join(stufe, rel), "w", encoding="utf-8") as d:
                    d.write(text)
                try:
                    bau.kern_einheit_pruefen(self.ref, stufe, [rel])
                    gescheitert = False
                except SystemExit:
                    gescheitert = True
                self.assertEqual(gescheitert, erwartet)

    def test_the_units_of_the_hub_are_not_enabled_and_not_started_by_the_scripts(self):
        for skript in ("postinst", "prerm", "postrm"):
            text = lesen(os.path.join(self.ordner, skript))
            for zeile in text.split("\n"):
                if zeile.lstrip().startswith("#"):
                    continue
                if "enable" in zeile or zeile.startswith("EINHEITEN=") or "systemctl --user start" in zeile:
                    self.assertNotIn("mcp-hub", zeile, skript)
        self.assertIn('EINHEITEN="werkbank-stelle.service werkbank-kern.service werkbank-bruecke.service wb-halter.service"', lesen(os.path.join(self.ordner, "postinst")))

    def test_the_setgid_list_names_the_hub_with_its_group_in_the_reference_and_in_postinst(self):
        self.assertEqual(self.ref.SETGID_LISTE["usr/lib/werkbank/werkbank-mcp-hub"], "wb-hub")
        self.assertEqual(self.ref.SETGID_LISTE["usr/lib/werkbank/werkbank-modellweg"], "wb-bruecke")
        self.assertEqual(self.ref.HALTER_ROLLEN, {"bruecke": "wb-bruecke", "hub": "wb-hub"})

    def test_the_mode_of_the_program_is_0755_in_step_one_and_2755_in_step_two(self):
        bau = bau_modul()
        pfad = "usr/lib/werkbank/werkbank-mcp-hub"
        for setgid, modus in (((), 0o755), (self.ref.SETGID_LISTE, 0o2755)):
            with tempfile.TemporaryDirectory() as t0:
                os.makedirs(os.path.dirname(os.path.join(t0, pfad)))
                with open(os.path.join(t0, pfad), "w") as d:
                    d.write("x")
                os.chmod(os.path.join(t0, pfad), 0o600)
                bau.modi_setzen(t0, {pfad: "dienst"}, setgid)
                self.assertEqual(stat.S_IMODE(os.stat(os.path.join(t0, pfad)).st_mode), modus)


class EinheitenBedingung(unittest.TestCase):
    """The three units of the person start only for the set up account (decision of the orchestrator, 18.12.2026; contract rust/spec/paket, "Dienste"):
    `ConditionPathExists=/var/lib/werkbank/eingerichtet/%U` in `[Unit]` of the core, the bridge and the holder; the build refuses a unit without it."""

    ZEILE = "ConditionPathExists=/var/lib/werkbank/eingerichtet/%U\n"
    DATEIEN = {"kern": "werkbank-kern.service", "bruecke": "werkbank-bruecke.service", "halter": "wb-halter.service"}

    @classmethod
    def setUpClass(cls):
        cls.ref = _referenz()
        cls.ordner = os.path.join(HIER, PLATTFORM)
        cls.text = {k: lesen(os.path.join(cls.ordner, d)) for k, d in cls.DATEIEN.items()}

    def test_every_unit_carries_the_line_in_its_unit_section(self):
        for art, text in self.text.items():
            with self.subTest(art):
                self.assertEqual(text.count(self.ZEILE), 1)
                unit = text[text.index("\n[Unit]\n"):text.index("\n[Service]\n")]
                self.assertIn(self.ZEILE, unit + "\n")

    def test_the_real_units_pass_the_check_of_the_reference(self):
        for art, text in self.text.items():
            with self.subTest(art):
                fall = {"text": text}
                if art != "kern":
                    fall["einheit"] = art
                self.assertIsNone(self.ref.kern_einheit_code(fall))

    def test_without_the_line_the_reference_names_the_code_for_each_unit(self):
        for art, text in self.text.items():
            with self.subTest(art):
                fall = {"text": text.replace(self.ZEILE, "")}
                if art != "kern":
                    fall["einheit"] = art
                self.assertEqual(self.ref.kern_einheit_code(fall), "einheit_bedingung")

    def test_a_wrong_line_does_not_count(self):
        for falsch in ("ConditionPathExists=!/var/lib/werkbank/eingerichtet/%U\n", "ConditionPathExists=/var/lib/werkbank/eingerichtet/%i\n",
                       "ConditionPathExists=/var/lib/werkbank/eingerichtet\n", "ConditionPathExists=/var/lib/werkbank/eingerichtet/%U\nConditionPathExists=\n",
                       "# ConditionPathExists=/var/lib/werkbank/eingerichtet/%U\n"):
            with self.subTest(falsch):
                fall = {"text": self.text["halter"].replace(self.ZEILE, falsch), "einheit": "halter"}
                self.assertEqual(self.ref.kern_einheit_code(fall), "einheit_bedingung")

    def test_the_check_of_the_build_refuses_each_unit_without_the_line(self):
        bau = bau_modul()
        pfade = {"kern": self.ref.KERN_EINHEIT, "bruecke": self.ref.BRUECKE_EINHEIT, "halter": self.ref.HALTER_EINHEIT}
        for art, rel in pfade.items():
            for text, erwartet in ((self.text[art], False), (self.text[art].replace(self.ZEILE, ""), True)):
                with self.subTest(art=art, erwartet=erwartet), tempfile.TemporaryDirectory() as t0:
                    stufe = os.path.join(t0, "stufe")
                    os.makedirs(os.path.dirname(os.path.join(stufe, rel)))
                    with open(os.path.join(stufe, rel), "w", encoding="utf-8") as d:
                        d.write(text)
                    try:
                        bau.kern_einheit_pruefen(self.ref, stufe, [rel])
                        gescheitert = False
                    except SystemExit:
                        gescheitert = True
                    self.assertEqual(gescheitert, erwartet)

    def test_the_condition_does_not_replace_the_other_rules_of_the_core_and_bridge_units(self):
        self.assertIn("Upholds=werkbank-bruecke.service\n", self.text["kern"])
        self.assertIn("BindsTo=werkbank-kern.service\n", self.text["bruecke"])
        self.assertIn("NoNewPrivileges=yes\n", self.text["bruecke"])
        self.assertNotIn("NoNewPrivileges=yes", [z for z in self.text["kern"].split("\n") if not z.startswith("#")])


class Rollenprogramm(unittest.TestCase):
    """Part A2, "Die gid im Archiv": step 1c of postinst checks every file of the setgid list (stat and chmod are stubs); each result is judged
    by referenz.rollenprogramm_code as well."""

    @classmethod
    def setUpClass(cls):
        cls.ref = _referenz()
        cls.block = _block("postinst", "setgid")

    LISTE_ALT = 'SETGID_LISTE="/usr/lib/werkbank/werkbank-modellweg:wb-bruecke /usr/lib/werkbank/werkbank-mcp-hub:wb-hub"'

    def lauf(self, art, eigentuemer="root", gruppe="wb-bruecke", modus="2755", schritt=2, liste_gruppe="wb-bruecke"):
        """One file of the list is checked: the list of the block is cut to it (the group of the list is `liste_gruppe`)."""
        with tempfile.TemporaryDirectory() as t0:
            t = os.path.realpath(t0)
            pfad, aufrufe, journal = (os.path.join(t, n) for n in ("werkbank-modellweg", "aufrufe", "journal"))
            if art == "datei":
                with open(pfad, "w") as d:
                    d.write("x")
            elif art == "verweis":
                os.symlink("/bin/sh", pfad)
            typ = {"datei": "regular file", "verweis": "symbolic link"}.get(art)
            stat_text = f"{eigentuemer}:{gruppe} {int(modus, 8):o} {typ}" if typ else ""
            kopf = _journal_kopf(journal) + (
                f"stat() {{ echo \"stat $*\" >> {shlex.quote(aufrufe)}; [ -n {shlex.quote(stat_text)} ] || return 1; "
                f"printf '%s\\n' {shlex.quote(stat_text)}; }}\n"
                f"chmod() {{ echo \"chmod $*\" >> {shlex.quote(aufrufe)}; }}\nSCHRITT={schritt}\n")
            self.assertIn(self.LISTE_ALT, self.block)
            block = self.block.replace(self.LISTE_ALT, f'SETGID_LISTE="{pfad}:{liste_gruppe}"')
            r = subprocess.run(["sh", "-c", kopf + block + "setgid_pruefen\necho fertig"], capture_output=True, text=True, check=False)
            self.assertEqual((r.returncode, r.stdout), (0, "fertig\n"), r.stderr)
            aufrufe = [z.replace(pfad, "P") for z in _journal(aufrufe)]
            return aufrufe, _journal(journal)

    def urteil(self, art, eigentuemer, gruppe, modus, aufrufe, journal, hub=False):
        """The reference judges the whole list: the file under test and the other one, which is in form."""
        vor = {"pfad": "usr/lib/werkbank/werkbank-" + ("mcp-hub" if hub else "modellweg"), "art": art, "eigentuemer": eigentuemer, "gruppe": gruppe,
               "modus": modus}
        andere = {"pfad": "usr/lib/werkbank/werkbank-" + ("modellweg" if hub else "mcp-hub"), "art": "datei", "eigentuemer": "root",
                  "gruppe": "wb-bruecke" if hub else "wb-hub", "modus": "2755"}
        nach = dict(vor, modus="0755") if "chmod 0755 P" in aufrufe else dict(vor)
        return self.ref.rollenprogramm_code({"vorher": [vor, andere], "nachher": [nach, andere], "journal": "".join(z + "\n" for z in journal),
                                             "postinst_rc": 0})

    def test_a_file_in_the_form_stays_and_nothing_is_written(self):
        aufrufe, journal = self.lauf("datei")
        self.assertEqual((aufrufe, journal), (["stat -c %U:%G %a %F P"], []))
        self.assertIsNone(self.urteil("datei", "root", "wb-bruecke", "2755", aufrufe, journal))

    def test_every_other_file_loses_setgid_with_code_22(self):
        for eigentuemer, gruppe, modus in (("root", "UNKNOWN", "2755"), ("root", "wb-hub", "2755"), ("root", "wb-bruecke", "2750"),
                                           ("nutzer1", "wb-bruecke", "2755"), ("root", "wb-bruecke", "0755"), ("root", "wb-bruecke", "6755")):
            with self.subTest(f"{eigentuemer}:{gruppe} {modus}"):
                aufrufe, journal = self.lauf("datei", eigentuemer, gruppe, modus)
                self.assertEqual(aufrufe, ["stat -c %U:%G %a %F P", "chmod 0755 P"])
                self.assertEqual(journal, [self.ref.ROLLENPROGRAMM_ZEILE])
                self.assertIsNone(self.urteil("datei", eigentuemer, gruppe, modus, aufrufe, journal))

    def test_a_link_or_a_missing_file_is_not_touched_but_reported(self):
        for art in ("verweis", "fehlt"):
            with self.subTest(art):
                aufrufe, journal = self.lauf(art, modus="0777")
                self.assertEqual((aufrufe, journal), (["stat -c %U:%G %a %F P"], [self.ref.ROLLENPROGRAMM_ZEILE]))
                leer = art == "fehlt"
                self.assertIsNone(self.urteil(art, "" if leer else "root", "" if leer else "wb-bruecke", "" if leer else "0777", aufrufe, journal))

    def test_the_file_of_the_hub_is_judged_like_the_one_of_the_bridge_with_its_own_group(self):
        aufrufe, journal = self.lauf("datei", gruppe="wb-hub", liste_gruppe="wb-hub")
        self.assertEqual((aufrufe, journal), (["stat -c %U:%G %a %F P"], []))
        self.assertIsNone(self.urteil("datei", "root", "wb-hub", "2755", aufrufe, journal, hub=True))
        for gruppe in ("wb-bruecke", "UNKNOWN"):
            with self.subTest(gruppe):
                aufrufe, journal = self.lauf("datei", gruppe=gruppe, liste_gruppe="wb-hub")
                self.assertEqual(aufrufe, ["stat -c %U:%G %a %F P", "chmod 0755 P"])
                self.assertEqual(journal, [self.ref.ROLLENPROGRAMM_ZEILE])
                self.assertIsNone(self.urteil("datei", "root", gruppe, "2755", aufrufe, journal, hub=True))

    def test_both_files_of_the_list_are_checked_in_one_run(self):
        # the list of the block with both entries, pointed at two files: the bridge is in form, the hub carries the group of the bridge
        with tempfile.TemporaryDirectory() as t0:
            t = os.path.realpath(t0)
            mw, hub, aufrufe, journal = (os.path.join(t, n) for n in ("modellweg", "hub", "aufrufe", "journal"))
            for p in (mw, hub):
                with open(p, "w") as d:
                    d.write("x")
            kopf = _journal_kopf(journal) + (
                f"stat() {{ case \"$3\" in {hub}) echo 'root:wb-bruecke 2755 regular file' ;; *) echo 'root:wb-bruecke 2755 regular file' ;; esac; }}\n"
                f"chmod() {{ echo \"chmod $*\" >> {shlex.quote(aufrufe)}; }}\nSCHRITT=2\n")
            block = self.block.replace(self.LISTE_ALT, f'SETGID_LISTE="{mw}:wb-bruecke {hub}:wb-hub"')
            r = subprocess.run(["sh", "-c", kopf + block + "setgid_pruefen"], capture_output=True, text=True, check=False)
            self.assertEqual(r.returncode, 0, r.stderr)
            self.assertEqual(_journal(aufrufe), [f"chmod 0755 {hub}"])
            self.assertEqual(_journal(journal), [self.ref.ROLLENPROGRAMM_ZEILE])

    def test_step_one_checks_nothing(self):
        self.assertEqual(self.lauf("datei", gruppe="UNKNOWN", schritt=1), ([], []))

    def test_the_list_of_postinst_is_the_setgid_list_of_the_reference(self):
        zeile = next(z for z in self.block.splitlines() if z.startswith("SETGID_LISTE="))
        liste = dict(e.split(":") for e in zeile.split("=", 1)[1].strip('"').split())
        self.assertEqual(liste, {"/" + p: g for p, g in self.ref.SETGID_LISTE.items()})
        text = lesen(os.path.join(HIER, PLATTFORM, "postinst"))
        self.assertEqual(text.count("\nSCHRITT=1\n"), 1)
        self.assertIn("# --- setgid end\nsetgid_pruefen\n", text)
        self.assertLess(text.index("\nrollengruppe\n"), text.index("\nsetgid_pruefen\n"))
        self.assertIn('"werkbank: Rollenprogramm in fremder Form, setgid entfernt, Code 22"', self.block)


class PaketShSchritt(unittest.TestCase):
    """`paket.sh --schritt 1|2` (default 1 until part A2 is built and measured; decision of the orchestrator, 18.12.2026; before: 2)
    hands the step to `bau.py stufen` and `bau.py deb-tor`; any other value ends with exit 2 before any build step (project
    decision, 04.12.2026). A copy of paket.sh runs in a temporary folder with stand-ins for
    gates.sh, bau.py and the tools; each stand-in writes its call into one log."""

    BAU_ATTRAPPE = (
        "import os, sys\n"
        "with open(os.environ['WB_TEST_LOG'], 'a') as f: f.write('bau ' + ' '.join(sys.argv[1:]) + '\\n')\n"
        "art = sys.argv[1]\n"
        "if art == 'crates': print('-p werkbank')\n"
        "elif art == 'version': print('0.1.0')\n"
        "elif art == 'stufen': print('{}')\n"
    )
    # The step is handed on the same way in a signed build; these tests build without a key (class PaketShSignatur signs).
    ZUSATZ = ("--unsigniert",)

    def setUp(self):
        self.ort = tempfile.mkdtemp(prefix="wb-paketsh-")
        self.addCleanup(shutil.rmtree, self.ort, True)
        self.hier = os.path.join(self.ort, "rust")
        os.makedirs(os.path.join(self.hier, "paket"))
        shutil.copy2(os.path.join(RUST, "paket.sh"), self.hier)
        with open(os.path.join(self.hier, "paket", "bau.py"), "w", encoding="utf-8") as f:
            f.write(self.BAU_ATTRAPPE)
        self.log = os.path.join(self.ort, "aufrufe.log")
        werkzeuge = os.path.join(self.ort, "werkzeuge")
        os.makedirs(werkzeuge)
        # paket.sh puts the cargo/bin of the fixed tool folder before PATH. The test pins that folder to its own copy, so the
        # stand-in for cargo runs even when the environment names a tool folder with a real cargo.
        rust_werkzeuge = os.path.join(self.ort, "rust-werkzeuge")
        os.makedirs(os.path.join(rust_werkzeuge, "cargo", "bin"))
        skripte = {
            os.path.join(self.hier, "gates.sh"): 'echo "gates $*" >> "$WB_TEST_LOG"',
            os.path.join(rust_werkzeuge, "cargo", "bin", "cargo"): 'echo "cargo $*" >> "$WB_TEST_LOG"',
            os.path.join(werkzeuge, "dpkg-deb"): 'echo "dpkg-deb $*" >> "$WB_TEST_LOG"; for a; do z="$a"; done; : > "$z"',
            os.path.join(werkzeuge, "dpkg-shlibdeps"): "exit 0",
            os.path.join(werkzeuge, "sha256sum"): 'echo "0  $1"',
            os.path.join(werkzeuge, "uname"): "echo x86_64",
        }
        for pfad, rumpf in skripte.items():
            with open(pfad, "w", encoding="utf-8") as f:
                f.write("#!/bin/sh\n" + rumpf + "\n")
            os.chmod(pfad, 0o755)
        self.env = dict(os.environ, WB_TEST_LOG=self.log, HOME=self.ort, WB_TESTUMGEBUNG="1", WB_RUST_WERKZEUGE_ORT=rust_werkzeuge,
                        PATH=werkzeuge + os.pathsep + os.environ.get("PATH", ""))

    def lauf(self, *argumente):
        r = subprocess.run(["bash", os.path.join(self.hier, "paket.sh"), "deb", "--ausgabe", os.path.join(self.ort, "aus"), *argumente,
                            *self.ZUSATZ], cwd=self.ort, env=self.env, capture_output=True, text=True, timeout=60, check=False)
        zeilen = []
        if os.path.exists(self.log):
            with open(self.log, encoding="utf-8") as f:
                zeilen = f.read().splitlines()
        return r, zeilen

    def schritt_von(self, zeilen, art):
        treffer = [shlex.split(z) for z in zeilen if z.startswith("bau " + art + " ")]
        self.assertEqual(len(treffer), 1, zeilen)
        a = treffer[0]
        self.assertEqual(a.count("--schritt"), 1, a)
        return a[a.index("--schritt") + 1]

    def test_default_is_step_one(self):
        r, zeilen = self.lauf()
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertEqual(self.schritt_von(zeilen, "stufen"), "1")
        self.assertEqual(self.schritt_von(zeilen, "deb-tor"), "1")

    def test_step_two_is_handed_on(self):
        r, zeilen = self.lauf("--schritt", "2")
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertEqual(self.schritt_von(zeilen, "stufen"), "2")
        self.assertEqual(self.schritt_von(zeilen, "deb-tor"), "2")

    def test_the_stand_in_for_cargo_runs_even_with_another_tool_folder(self):
        # A decoy cargo in the default tool folder under HOME, where paket.sh looks without the pinned folder: it never runs, only
        # the stand-in of the pinned folder does.
        ort = os.path.join(self.ort, ".local", "share", "wb-rust-werkzeuge")
        os.makedirs(os.path.join(ort, "cargo", "bin"))
        pfad = os.path.join(ort, "cargo", "bin", "cargo")
        with open(pfad, "w", encoding="utf-8") as f:
            f.write('#!/bin/sh\necho "echte-cargo $*" >> "$WB_TEST_LOG"\nexit 1\n')
        os.chmod(pfad, 0o755)
        r, zeilen = self.lauf()
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertFalse(any(z.startswith("echte-cargo") for z in zeilen), zeilen)
        self.assertTrue(any(z.startswith("cargo build ") for z in zeilen), zeilen)

    def test_step_one_is_handed_on(self):
        r, zeilen = self.lauf("--schritt", "1")
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertEqual(self.schritt_von(zeilen, "stufen"), "1")
        self.assertEqual(self.schritt_von(zeilen, "deb-tor"), "1")
        self.assertTrue(any(z.startswith("bau deb-setgid ") for z in zeilen), zeilen)

    def test_any_other_value_ends_with_2_before_any_build_step(self):
        for wert in (["3"], ["0"], ["02"], [""], ["2 "], ["zwei"], []):
            with self.subTest(wert=wert):
                if os.path.exists(self.log):
                    os.remove(self.log)
                r, zeilen = self.lauf("--schritt", *wert)
                self.assertEqual(r.returncode, 2, r.stderr)
                self.assertIn("paket.sh: --schritt takes 1 or 2", r.stderr)
                self.assertEqual(zeilen, [])
                self.assertFalse(os.path.exists(os.path.join(self.ort, "aus")))
                self.assertFalse(os.path.exists(os.path.join(self.hier, "target")))


def _gpg(heim, *argumente, eingabe=None):
    return subprocess.run(["gpg", "--homedir", heim, "--batch", "--no-tty", *argumente], input=eingabe, capture_output=True,
                          timeout=60, check=False)


class PaketShSignatur(unittest.TestCase):
    """Step 9 of `paket.sh deb` and `paket.sh signieren` (contract, "Pruefsumme und Signatur", layer 1; decision of the orchestrator,
    18.12.2026): SHA256SUMS over the files of the delivery, SHA256SUMS.sig with `gpg --detach-sign`, the check with `gpgv` and
    `sha256sum -c`. Only throwaway keys in their own temporary gpg folders, removed at the end; never the real key."""

    @classmethod
    def setUpClass(cls):
        cls.schluessel = tempfile.mkdtemp(prefix="wb-sig-")
        cls.heime = {}
        for name in ("eigen", "fremd"):
            heim = os.path.join(cls.schluessel, name)
            os.mkdir(heim, 0o700)
            r = _gpg(heim, "--passphrase", "", "--quick-gen-key", "Wegwerf " + name, "ed25519", "sign", "1d")
            assert r.returncode == 0, r.stderr
            fpr = [z.split(":")[9] for z in _gpg(heim, "--with-colons", "--list-keys").stdout.decode().splitlines() if z.startswith("fpr:")][0]
            asc = os.path.join(cls.schluessel, name + ".asc")
            with open(asc, "wb") as f:
                f.write(_gpg(heim, "--armor", "--export", fpr).stdout)
            ring = os.path.join(cls.schluessel, name + ".gpg")
            assert _gpg(heim, "--dearmor", "--output", ring, asc).returncode == 0
            cls.heime[name] = (heim, fpr, asc, ring)
        cls.pruefheim = os.path.join(cls.schluessel, "pruef")
        os.mkdir(cls.pruefheim, 0o700)

    @classmethod
    def tearDownClass(cls):
        for heim in [h[0] for h in cls.heime.values()] + [cls.pruefheim]:
            subprocess.run(["gpgconf", "--homedir", heim, "--kill", "all"], capture_output=True, timeout=30, check=False)
        shutil.rmtree(cls.schluessel, True)

    ZUSATZ = ()
    lauf = PaketShSchritt.lauf
    BAU_ATTRAPPE = PaketShSchritt.BAU_ATTRAPPE

    def setUp(self):
        PaketShSchritt.setUp(self)
        # The real sha256sum: the delivery is checked with it.
        os.remove(os.path.join(self.ort, "werkzeuge", "sha256sum"))
        with open(os.path.join(self.ort, "werkzeuge", "dpkg-deb"), "w", encoding="utf-8") as f:
            f.write('#!/bin/sh\necho "dpkg-deb $*" >> "$WB_TEST_LOG"\nfor a; do z="$a"; done\nprintf deb-inhalt > "$z"\n')
        os.makedirs(os.path.join(self.hier, "paket", "signatur"))
        shutil.copyfile(self.heime["eigen"][2], os.path.join(self.hier, "paket", "signatur", "werkbank-signatur.asc"))
        for v in ("WB_DEB_SIGNATUR", "XDG_CONFIG_HOME"):
            self.env.pop(v, None)
        self.aus = os.path.join(self.ort, "aus")

    def mit_schluessel(self, name="eigen"):
        self.env["WB_DEB_SIGNATUR"] = self.heime[name][0]

    def gpgv(self, ring=None):
        return subprocess.run(["gpgv", "--homedir", self.pruefheim, "--keyring", ring or self.heime["eigen"][3], "SHA256SUMS.sig", "SHA256SUMS"],
                              cwd=self.aus, capture_output=True, timeout=60, check=False).returncode

    def summen(self):
        return subprocess.run(["sha256sum", "-c", "SHA256SUMS"], cwd=self.aus, capture_output=True, timeout=60, check=False).returncode

    def test_a_signed_build_verifies_with_gpgv_and_sha256sum(self):
        self.mit_schluessel()
        r, zeilen = self.lauf()
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertIn("paket.sh: signing key " + self.heime["eigen"][1], r.stderr)
        self.assertEqual(sorted(os.listdir(self.aus)), ["SHA256SUMS", "SHA256SUMS.sig", "werkbank-signatur.asc", "werkbank_0.1.0_amd64.deb",
                                                        "werkbank_0.1.0_amd64.deb.sha256"])
        self.assertIn("  werkbank_0.1.0_amd64.deb\n", lesen(os.path.join(self.aus, "SHA256SUMS")))
        self.assertEqual(lesen(os.path.join(self.aus, "werkbank-signatur.asc")), lesen(self.heime["eigen"][2]))
        self.assertEqual(self.gpgv(), 0)
        self.assertEqual(self.summen(), 0)

    def test_a_changed_byte_in_the_deb_turns_sha256sum_red(self):
        self.mit_schluessel()
        self.assertEqual(self.lauf()[0].returncode, 0)
        with open(os.path.join(self.aus, "werkbank_0.1.0_amd64.deb"), "r+b") as f:
            f.write(b"D")
        self.assertEqual(self.gpgv(), 0)
        self.assertNotEqual(self.summen(), 0)

    def test_a_changed_list_or_a_wrong_signature_turns_gpgv_red(self):
        self.mit_schluessel()
        self.assertEqual(self.lauf()[0].returncode, 0)
        summen = os.path.join(self.aus, "SHA256SUMS")
        echt = lesen(summen)
        with open(summen, "w", encoding="utf-8") as f:
            f.write(echt.replace(echt[0], "f" if echt[0] != "f" else "0", 1))
        self.assertNotEqual(self.gpgv(), 0)
        with open(summen, "w", encoding="utf-8") as f:
            f.write(echt)
        self.assertEqual(self.gpgv(), 0)
        # A signature by another key over the same list: gpgv against the delivered key is red.
        heim = self.heime["fremd"][0]
        os.remove(os.path.join(self.aus, "SHA256SUMS.sig"))
        self.assertEqual(_gpg(heim, "--output", os.path.join(self.aus, "SHA256SUMS.sig"), "--detach-sign", summen).returncode, 0)
        self.assertNotEqual(self.gpgv(), 0)
        self.assertEqual(self.gpgv(self.heime["fremd"][3]), 0)

    def test_a_foreign_key_against_the_delivered_key_is_red(self):
        self.mit_schluessel()
        self.assertEqual(self.lauf()[0].returncode, 0)
        self.assertNotEqual(self.gpgv(self.heime["fremd"][3]), 0)

    def test_a_folder_with_another_key_stops_with_70_before_any_build_step(self):
        self.mit_schluessel("fremd")
        r, zeilen = self.lauf()
        self.assertEqual(r.returncode, 70, r.stderr)
        self.assertIn("does not hold the key " + self.heime["eigen"][1], r.stderr)
        self.assertEqual(zeilen, [])
        self.assertFalse(os.path.exists(self.aus))

    def test_no_key_without_unsigniert_stops_with_70_before_any_build_step(self):
        for ort in (None, os.path.join(self.ort, "fehlt")):
            with self.subTest(ort=ort):
                if ort:
                    self.env["WB_DEB_SIGNATUR"] = ort
                r, zeilen = self.lauf()
                self.assertEqual(r.returncode, 70, r.stderr)
                self.assertIn("paket.sh: no signing key is configured", r.stderr)
                self.assertEqual(zeilen, [])
                self.assertFalse(os.path.exists(self.aus))

    def test_the_configuration_file_of_the_build_host_names_the_folder(self):
        konf = os.path.join(self.ort, "konf")
        os.makedirs(os.path.join(konf, "werkbank-bau"))
        with open(os.path.join(konf, "werkbank-bau", "deb-signatur"), "w", encoding="utf-8") as f:
            f.write(self.heime["eigen"][0] + "\n")
        self.env["XDG_CONFIG_HOME"] = konf
        r, _ = self.lauf()
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertEqual(self.gpgv(), 0)

    def test_unsigniert_builds_without_key_and_says_so_in_the_name(self):
        r, zeilen = self.lauf("--unsigniert")
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertEqual(sorted(os.listdir(self.aus)), ["werkbank_0.1.0_amd64-unsigniert.deb", "werkbank_0.1.0_amd64-unsigniert.deb.sha256"])
        self.assertEqual(r.stdout.strip(), os.path.join(self.aus, "werkbank_0.1.0_amd64-unsigniert.deb"))
        self.assertTrue(any(z.startswith("cargo build ") for z in zeilen), zeilen)

    def test_signieren_signs_an_unsigned_folder_and_refuses_a_changed_deb(self):
        self.assertEqual(self.lauf("--unsigniert")[0].returncode, 0)
        befehl = ["bash", os.path.join(self.hier, "paket.sh"), "signieren", "--ausgabe", self.aus]
        r = subprocess.run(befehl, cwd=self.ort, env=self.env, capture_output=True, text=True, timeout=60, check=False)
        self.assertEqual(r.returncode, 70, r.stderr)
        self.assertIn("werkbank_0.1.0_amd64-unsigniert.deb", os.listdir(self.aus))
        self.mit_schluessel()
        with open(os.path.join(self.aus, "werkbank_0.1.0_amd64-unsigniert.deb"), "r+b") as f:
            f.write(b"D")
        r = subprocess.run(befehl, cwd=self.ort, env=self.env, capture_output=True, text=True, timeout=60, check=False)
        self.assertEqual(r.returncode, 65, r.stderr)
        self.assertIn("paket.pruefsumme:", r.stderr)
        with open(os.path.join(self.aus, "werkbank_0.1.0_amd64-unsigniert.deb"), "r+b") as f:
            f.write(b"d")
        r = subprocess.run(befehl, cwd=self.ort, env=self.env, capture_output=True, text=True, timeout=60, check=False)
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertEqual(sorted(os.listdir(self.aus)), ["SHA256SUMS", "SHA256SUMS.sig", "werkbank-signatur.asc", "werkbank_0.1.0_amd64.deb",
                                                        "werkbank_0.1.0_amd64.deb.sha256"])
        self.assertEqual(self.gpgv(), 0)
        self.assertEqual(self.summen(), 0)


class PaketShWindows(unittest.TestCase):
    """`paket.sh windows` (contract, "Paketbau (Windows)"; Linux part: steps 1 to 6, the trial run of `wxs`; the MSI and the signature
    run on the Windows package builder). A copy of paket.sh runs in a temporary folder with stand-ins for gates.sh, bau.py,
    kreuzbau-crates.py, xwin-einrichten.sh, cargo, cargo-xwin and the tools; each stand-in writes its call into one log. A stand-in
    turns red through the variable WB_TEST_ROT=<name>:<exit code>."""

    BAU_ATTRAPPE = (
        "import os, sys\n"
        "with open(os.environ['WB_TEST_LOG'], 'a') as f: f.write('bau ' + ' '.join(sys.argv[1:]) + '\\n')\n"
        "art = sys.argv[1]\n"
        "name, _, rc = os.environ.get('WB_TEST_ROT', ':0').partition(':')\n"
        "def wert(flag): return sys.argv[sys.argv.index(flag) + 1]\n"
        "if art == 'stufen-windows': os.makedirs(wert('--stufe')); print('{}')\n"
        "if art == 'wxs':\n"
        "    with open(wert('--aus'), 'w') as f: f.write('wxs')\n"
        "if name == art: sys.exit(int(rc))\n"
    )
    KREUZBAU_ATTRAPPE = (
        "print('plattform plattform-prog x86_64-pc-windows-msvc')\n"
        "print('modellweg modellweg x86_64-pc-windows-gnu')\n"
        "print('werkbank-pruefen wb x86_64-pc-windows-msvc')\n"
    )
    CARGO_XWIN = (
        'echo "cargo-xwin $*" >> "$WB_TEST_LOG"\n'
        'echo "env XWIN_CACHE_DIR=${XWIN_CACHE_DIR:-} XWIN_ARCH=${XWIN_ARCH:-} XWIN_VARIANT=${XWIN_VARIANT:-} '
        'HTTPS_PROXY=${HTTPS_PROXY:-} https_proxy=${https_proxy:-} RUSTFLAGS=${RUSTFLAGS:-} CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-}" >> "$WB_TEST_LOG"\n'
        '[ "${WB_TEST_ROT%%:*}" = cargo-xwin ] && exit "${WB_TEST_ROT##*:}"\n'
        'case "$*" in *wb-ordner*) mkdir -p "$CARGO_TARGET_DIR/x86_64-pc-windows-msvc/release"; : > "$CARGO_TARGET_DIR/x86_64-pc-windows-msvc/release/wb-ordner.exe" ;; esac\n'
        "exit 0"
    )

    def setUp(self):
        self.ort = tempfile.mkdtemp(prefix="wb-paketsh-win-")
        self.addCleanup(shutil.rmtree, self.ort, True)
        self.hier = os.path.join(self.ort, "rust")
        os.makedirs(os.path.join(self.hier, "paket"))
        shutil.copy2(os.path.join(RUST, "paket.sh"), self.hier)
        for name, text in (("bau.py", self.BAU_ATTRAPPE), ("kreuzbau-crates.py", self.KREUZBAU_ATTRAPPE)):
            with open(os.path.join(self.hier, "paket", name), "w", encoding="utf-8") as f:
                f.write(text)
        self.log = os.path.join(self.ort, "aufrufe.log")
        werkzeuge = os.path.join(self.ort, "werkzeuge")
        os.makedirs(werkzeuge)
        rust_werkzeuge = os.path.join(self.ort, "rust-werkzeuge")
        os.makedirs(os.path.join(rust_werkzeuge, "cargo", "bin"))
        self.xwin = os.path.join(self.ort, "xwin")
        os.makedirs(os.path.join(self.xwin, "bin"))
        gates = ('echo "gates $*" >> "$WB_TEST_LOG"\n[ "${WB_TEST_ROT%%:*}" = "$1" ] && exit "${WB_TEST_ROT##*:}"\nexit 0')
        einrichten = ('echo "xwin $*" >> "$WB_TEST_LOG"\n[ "${WB_TEST_ROT%%:*}" = xwin ] && exit "${WB_TEST_ROT##*:}"\nexit 0')
        cargo = ('echo "cargo $*" >> "$WB_TEST_LOG"\necho "env CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=${CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER:-} '
                 'RUSTFLAGS=${RUSTFLAGS:-}" >> "$WB_TEST_LOG"\n[ "${WB_TEST_ROT%%:*}" = cargo ] && exit "${WB_TEST_ROT##*:}"\nexit 0')
        skripte = {
            os.path.join(self.hier, "gates.sh"): gates,
            os.path.join(self.hier, "paket", "xwin-einrichten.sh"): einrichten,
            os.path.join(self.xwin, "bin", "cargo-xwin"): self.CARGO_XWIN,
            os.path.join(rust_werkzeuge, "cargo", "bin", "cargo"): cargo,
            os.path.join(werkzeuge, "uname"): "echo ${WB_TEST_UNAME:-x86_64}",
            os.path.join(werkzeuge, "sha256sum"): 'echo "0  $1"',
        }
        for t in ("clang-cl", "llvm-lib", "llvm-ar", "x86_64-w64-mingw32-gcc"):
            skripte[os.path.join(werkzeuge, t)] = "exit 0"
        for pfad, rumpf in skripte.items():
            with open(pfad, "w", encoding="utf-8") as f:
                f.write("#!/bin/sh\n" + rumpf + "\n")
            os.chmod(pfad, 0o755)
        self.env = dict(os.environ, WB_TEST_LOG=self.log, HOME=self.ort, WB_TESTUMGEBUNG="1", WB_RUST_WERKZEUGE_ORT=rust_werkzeuge,
                        WB_XWIN_ORT=self.xwin, PATH=werkzeuge + os.pathsep + os.environ.get("PATH", ""))
        for v in ("WB_WIN_SIGNATUR", "WB_WIN_FREMD", "XDG_CONFIG_HOME", "WB_TEST_ROT", "RUSTFLAGS", "CARGO_TARGET_DIR", "WB_TEST_UNAME"):
            self.env.pop(v, None)
        self.aus = os.path.join(self.ort, "aus")

    def lauf(self, *argumente, unsigniert=True, **umgebung):
        env = dict(self.env, **umgebung)
        r = subprocess.run(["bash", os.path.join(self.hier, "paket.sh"), "windows", "--ausgabe", self.aus, *argumente,
                            *(["--unsigniert"] if unsigniert else [])], cwd=self.ort, env=env, capture_output=True, text=True,
                           timeout=60, check=False)
        zeilen = []
        if os.path.exists(self.log):
            with open(self.log, encoding="utf-8") as f:
                zeilen = f.read().splitlines()
        return r, zeilen

    @staticmethod
    def schritte(zeilen):
        """The calls without the lines `env ...` of the stand-ins."""
        return [z for z in zeilen if not z.startswith("env ")]

    def stelle(self, zeilen, anfang):
        treffer = [i for i, z in enumerate(zeilen) if z.startswith(anfang)]
        self.assertTrue(treffer, (anfang, zeilen))
        return treffer[0]

    def test_the_steps_run_in_the_order_of_the_contract(self):
        r, zeilen = self.lauf()
        self.assertEqual(r.returncode, 0, r.stderr)
        zeilen = self.schritte(zeilen)
        reihe = ["gates tools", "xwin pruefen ", "cargo fetch ", "cargo-xwin build ", "cargo build ", "bau lieferliste ", "gates licenses",
                 "gates advisories-streng", "bau stufen-windows ", "bau statische-importe ", "bau wxs "]
        stellen = [self.stelle(zeilen, a) for a in reihe]
        self.assertEqual(stellen, sorted(stellen), zeilen)
        # step 2 builds the three programs of the list and wb-ordner, before step 2a
        self.assertEqual(len([z for z in zeilen if z.startswith("cargo-xwin build ")]), 3, zeilen)
        self.assertEqual(len([z for z in zeilen if z.startswith("cargo build ")]), 1, zeilen)
        self.assertLess(max(i for i, z in enumerate(zeilen) if z.startswith(("cargo-xwin build ", "cargo build "))), stellen[5])
        stufe = os.path.join(self.aus, "wb-0.1.0-windows-x64-stufe")
        self.assertEqual(r.stdout.strip().splitlines(), [stufe])
        self.assertEqual(sorted(os.listdir(self.aus)), ["wb-0.1.0-windows-x64-stufe", "wb-ordner.exe"])

    def test_the_programs_are_built_as_the_contract_says(self):
        r, zeilen = self.lauf()
        self.assertEqual(r.returncode, 0, r.stderr)
        xwin = [z for z in zeilen if z.startswith("cargo-xwin build ")]
        self.assertEqual(xwin[0], "cargo-xwin build --release --locked --target x86_64-pc-windows-msvc -p plattform --bin plattform-prog")
        self.assertEqual(xwin[1], "cargo-xwin build --release --locked --target x86_64-pc-windows-msvc -p werkbank-pruefen --bin wb")
        self.assertIn("cargo build --release --locked --target x86_64-pc-windows-gnu -p modellweg --bin modellweg", zeilen)
        for z in zeilen:
            for verboten in ("--features", "--all-features", "pruefbau", "attrappe", "ohne_filter", "geruest"):
                self.assertNotIn(verboten, z)
        # the programs: no RUSTFLAGS, the folder of xwin, a closed proxy; the linker of the gnu build (the line after each call)
        for i, z in enumerate(zeilen):
            if z.startswith("cargo-xwin build ") and "wb-ordner" not in z:
                self.assertEqual(zeilen[i + 1], "env XWIN_CACHE_DIR=" + os.path.join(self.xwin, "cache") + " XWIN_ARCH=x86_64 XWIN_VARIANT=desktop "
                                 "HTTPS_PROXY=http://127.0.0.1:9 https_proxy=http://127.0.0.1:9 RUSTFLAGS= CARGO_TARGET_DIR=")
            if z.startswith("cargo build "):
                self.assertEqual(zeilen[i + 1], "env CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc RUSTFLAGS=")
        # wb-ordner: static C runtime, its own target folder
        ordner = [z for z in zeilen if z.startswith("cargo-xwin build ") and "wb-ordner" in z]
        self.assertEqual(ordner, ["cargo-xwin build --release --locked --target x86_64-pc-windows-msvc -p plattform --bin wb-ordner"])
        i = zeilen.index(ordner[0])
        self.assertIn("RUSTFLAGS=-C target-feature=+crt-static CARGO_TARGET_DIR=" + os.path.join(self.hier, "target", "paket-windows-ordner"), zeilen[i + 1])

    def test_the_stage_gets_both_bindirs_and_the_version(self):
        r, zeilen = self.lauf("--version", "1.2.3")
        self.assertEqual(r.returncode, 0, r.stderr)
        stufe = os.path.join(self.aus, "wb-1.2.3-windows-x64-stufe")
        self.assertIn(f"bau stufen-windows --rust {self.hier} --bindir {self.hier}/target/x86_64-pc-windows-msvc/release "
                      f"--bindir-gnu {self.hier}/target/x86_64-pc-windows-gnu/release --stufe {stufe} --version 1.2.3", zeilen)
        self.assertIn(f"bau statische-importe --rust {self.hier} --stufe {stufe} --cargo cargo", zeilen)
        self.assertEqual(r.stdout.strip(), stufe)

    def test_the_foreign_folder_is_handed_on_only_when_it_is_configured(self):
        r, zeilen = self.lauf()
        self.assertFalse(any(" --fremd" in z for z in zeilen), zeilen)
        os.remove(self.log)
        r, zeilen = self.lauf(WB_WIN_FREMD="/vorrat/fremd")
        self.assertTrue(any(z.startswith("bau stufen-windows ") and z.endswith(" --fremd /vorrat/fremd") for z in zeilen), zeilen)
        os.remove(self.log)
        konf = os.path.join(self.ort, "konf", "werkbank-bau")
        os.makedirs(konf)
        with open(os.path.join(konf, "windows-fremd"), "w", encoding="utf-8") as f:
            f.write("/aus/der/datei\n")
        r, zeilen = self.lauf(XDG_CONFIG_HOME=os.path.join(self.ort, "konf"))
        self.assertTrue(any(z.startswith("bau stufen-windows ") and z.endswith(" --fremd /aus/der/datei") for z in zeilen), zeilen)

    def test_without_a_key_and_without_unsigniert_it_stops_with_70_before_any_build_step(self):
        for umgebung in ({}, {"WB_WIN_SIGNATUR": os.path.join(self.ort, "gibt-es-nicht")}):
            with self.subTest(umgebung=umgebung):
                if os.path.exists(self.log):
                    os.remove(self.log)
                r, zeilen = self.lauf(unsigniert=False, **umgebung)
                self.assertEqual(r.returncode, 70, r.stderr)
                self.assertIn("paket.sh: no signing key is configured", r.stderr)
                self.assertEqual(zeilen, [])
                self.assertFalse(os.path.exists(self.aus))
                self.assertFalse(os.path.exists(os.path.join(self.hier, "target")))

    def test_a_configured_key_lets_the_build_run_and_is_never_read(self):
        schluessel = os.path.join(self.ort, "schluessel.pfx")
        with open(schluessel, "w", encoding="utf-8") as f:
            f.write("GEHEIMER-INHALT")
        r, zeilen = self.lauf(unsigniert=False, WB_WIN_SIGNATUR=schluessel)
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertTrue(any(z.startswith("bau stufen-windows ") for z in zeilen), zeilen)
        for text in (r.stdout, r.stderr, "\n".join(zeilen)):
            self.assertNotIn("GEHEIMER-INHALT", text)
        # the key named in the configuration file of the host works as well
        os.remove(self.log)
        shutil.rmtree(self.aus)
        konf = os.path.join(self.ort, "konf", "werkbank-bau")
        os.makedirs(konf)
        with open(os.path.join(konf, "windows-signatur"), "w", encoding="utf-8") as f:
            f.write(schluessel + "\n")
        r, zeilen = self.lauf(unsigniert=False, XDG_CONFIG_HOME=os.path.join(self.ort, "konf"))
        self.assertEqual(r.returncode, 0, r.stderr)

    def test_a_wrong_call_ends_with_64_before_any_build_step(self):
        for aufruf in (["--geruest"], ["--schritt", "1"], ["--bogus"], ["--version"], ["--version", "1..2"], ["--version", "a.b.c"],
                       ["--ausgabe"]):
            with self.subTest(aufruf=aufruf):
                if os.path.exists(self.log):
                    os.remove(self.log)
                r = subprocess.run(["bash", os.path.join(self.hier, "paket.sh"), "windows", *aufruf], cwd=self.ort, env=self.env,
                                   capture_output=True, text=True, timeout=60, check=False)
                self.assertEqual(r.returncode, 64, r.stderr)
                self.assertFalse(os.path.exists(self.log))
                self.assertFalse(os.path.exists(os.path.join(self.hier, "target")))

    def test_a_missing_tool_ends_with_127_before_any_build_step(self):
        for ursache, umgebung in (("gates tools", {"WB_TEST_ROT": "tools:3"}), ("xwin folder", {"WB_TEST_ROT": "xwin:4"}),
                                  ("host", {"WB_TEST_UNAME": "aarch64"})):
            with self.subTest(ursache):
                if os.path.exists(self.log):
                    os.remove(self.log)
                r, zeilen = self.lauf(**umgebung)
                self.assertEqual(r.returncode, 127, r.stderr)
                self.assertFalse(any(z.startswith(("cargo", "bau ")) for z in zeilen), zeilen)
                self.assertFalse(os.path.exists(self.aus))
        # an xwin folder without cargo-xwin
        os.remove(os.path.join(self.xwin, "bin", "cargo-xwin"))
        os.remove(self.log)
        r, zeilen = self.lauf()
        self.assertEqual(r.returncode, 127, r.stderr)
        self.assertFalse(any(z.startswith(("cargo", "bau ")) for z in zeilen), zeilen)

    def test_a_red_step_stops_the_later_steps_with_its_exit_code(self):
        # (stand-in, exit code, the first step that must not run any more, the exit code of paket.sh)
        faelle = [("cargo-xwin", 1, "bau lieferliste", 70), ("cargo", 1, "bau lieferliste", 70),
                  ("lieferliste", 65, "gates licenses", 65), ("licenses", 65, "gates advisories-streng", 65),
                  ("advisories-streng", 1, "bau stufen-windows", 1), ("stufen-windows", 65, "bau statische-importe", 65),
                  ("statische-importe", 65, "bau wxs", 65), ("wxs", 65, "", 65)]
        for rot, rc, danach, soll in faelle:
            with self.subTest(rot):
                if os.path.exists(self.log):
                    os.remove(self.log)
                shutil.rmtree(self.aus, True)
                r, zeilen = self.lauf(WB_TEST_ROT=f"{rot}:{rc}")
                self.assertEqual(r.returncode, soll, r.stderr)
                self.assertEqual(r.stdout, "")
                if danach:
                    self.assertFalse(any(z.startswith(danach) for z in zeilen), zeilen)
                # a red check leaves no staged tree and no wb-ordner.exe behind (a red build does not even create the folder)
                if rot in ("statische-importe", "wxs"):
                    self.assertFalse(os.path.exists(os.path.join(self.aus, "wb-0.1.0-windows-x64-stufe")))
                self.assertFalse(os.path.exists(os.path.join(self.aus, "wb-ordner.exe")))

    def test_the_deb_steps_are_not_run(self):
        r, zeilen = self.lauf()
        self.assertEqual(r.returncode, 0, r.stderr)
        for z in zeilen:
            for deb in ("dpkg", "deb-tor", "deb-setgid", "bau stufen ", "bau crates ", "bau statisch ", "--target x86_64-unknown-linux-gnu"):
                self.assertNotIn(deb, z)


class XwinEinrichten(unittest.TestCase):
    """`rust/paket/xwin-einrichten.sh` (contract, "Kreuzbau fuer msvc und C-Laufzeit"): the pins are the ones of the contract; `pruefen` and
    a wrong call open no connection and change nothing; the exit codes are 2, 3 and 4. The real `einrichten` loads about 600 MB and
    is not run here."""

    SKRIPT = os.path.join(HIER, "xwin-einrichten.sh")

    def setUp(self):
        self.ort = tempfile.mkdtemp(prefix="wb-xwin-")
        self.addCleanup(shutil.rmtree, self.ort, True)
        self.netz = os.path.join(self.ort, "netz.log")
        werkzeuge = os.path.join(self.ort, "werkzeuge")
        os.makedirs(werkzeuge)
        # a stand-in for curl that writes its call: no step except `einrichten` may call it
        with open(os.path.join(werkzeuge, "curl"), "w", encoding="utf-8") as f:
            f.write('#!/bin/sh\necho "curl $*" >> "$WB_TEST_NETZ"\nexit 7\n')
        os.chmod(os.path.join(werkzeuge, "curl"), 0o755)
        self.env = dict(os.environ, HOME=self.ort, WB_TEST_NETZ=self.netz, PATH=werkzeuge + os.pathsep + os.environ.get("PATH", ""))

    def lauf(self, *argumente):
        r = subprocess.run(["bash", self.SKRIPT, *argumente], cwd=self.ort, env=self.env, capture_output=True, text=True, timeout=60,
                           check=False)
        self.assertFalse(os.path.exists(self.netz), "a call of curl")
        return r

    def test_the_pins_are_the_ones_of_the_contract(self):
        vertrag = lesen(os.path.join(RUST, "spec", "paket", "README.md"))
        text = lesen(self.SKRIPT)
        pins = re.findall(r"^(?:CARGO_XWIN|XWIN)_(?:TGZ|BIN)_SHA=([0-9a-f]{64})$|^(?:CHANNEL|VSMAN|BAUM)_SHA=([0-9a-f]{64})$", text, re.M)
        summen = [a or b for a, b in pins]
        self.assertEqual(len(summen), 7, summen)
        for s in summen:
            self.assertIn(s, vertrag)
        for fassung in re.findall(r"^(?:CARGO_XWIN_VERSION|XWIN_VERSION|CRT_VERSION|SDK_VERSION)=(\S+)$", text, re.M):
            self.assertIn(fassung, vertrag)
        self.assertIn("--crt-version \"$CRT_VERSION\"", text)
        self.assertEqual(re.search(r"^CRT_VERSION=(\S+)$", text, re.M).group(1), "14.44.17.14")
        self.assertIn("--accept-license", text)

    def test_the_channel_manifest_comes_from_the_build_host_never_from_the_repository(self):
        text = lesen(self.SKRIPT)
        self.assertRegex(text, r"(?m)^CHANNEL_SHA=[0-9a-f]{64}$")
        self.assertIn('CHANNEL_DATEI="${WB_XWIN_KANAL:-${XDG_CONFIG_HOME:-', text)
        self.assertIn("/werkbank-bau/vs-17.14.45-channel.json}", text)
        self.assertNotIn("$HIER/xwin-manifest", text)
        self.assertFalse(os.path.exists(os.path.join(HIER, "xwin-manifest")))

    def test_a_wrong_call_ends_with_2(self):
        for argumente in ([], ["laden"], ["--help"]):
            with self.subTest(argumente=argumente):
                r = self.lauf(*argumente)
                self.assertEqual(r.returncode, 2, r.stderr)
                self.assertIn("usage:", r.stderr)

    def test_pruefen_of_a_missing_folder_ends_with_3_and_creates_nothing(self):
        ziel = os.path.join(self.ort, "gibt-es-nicht")
        r = self.lauf("pruefen", ziel)
        self.assertEqual(r.returncode, 3, r.stderr)
        self.assertFalse(os.path.exists(ziel))

    def test_pruefen_of_a_folder_with_another_program_ends_with_4_and_changes_nothing(self):
        ziel = os.path.join(self.ort, "xwin")
        os.makedirs(os.path.join(ziel, "bin"))
        with open(os.path.join(ziel, "bin", "cargo-xwin"), "w", encoding="utf-8") as f:
            f.write("ein anderes Programm")
        vorher = sorted(os.listdir(os.path.join(ziel, "bin")))
        r = self.lauf("pruefen", ziel)
        self.assertEqual(r.returncode, 4, r.stderr)
        self.assertIn("sha256 differs", r.stderr)
        self.assertEqual(sorted(os.listdir(os.path.join(ziel, "bin"))), vorher)
        self.assertEqual(sorted(os.listdir(ziel)), ["bin"])

    def test_einrichten_never_touches_an_existing_folder(self):
        ziel = os.path.join(self.ort, "xwin")
        os.makedirs(ziel)
        with open(os.path.join(ziel, "marke"), "w", encoding="utf-8") as f:
            f.write("bleibt")
        r = self.lauf("einrichten", ziel)
        self.assertEqual(r.returncode, 3, r.stderr)
        self.assertEqual(lesen(os.path.join(ziel, "marke")), "bleibt")
        self.assertFalse(os.path.exists(ziel + ".neu"))

    def test_the_default_folder_is_below_home(self):
        r = self.lauf("pruefen")
        self.assertEqual(r.returncode, 3, r.stderr)
        self.assertIn(os.path.join(self.ort, ".local", "share", "wb-xwin"), r.stderr)


class Vorgabe(unittest.TestCase):
    """Part A3: the account werkbank-vorgabe (preinst), the units, step 2d of postinst (folder and first admin) and purge (postrm), checks V-1 to
    V-17 against referenz.py. The blocks run against made-up files; the account of the helper is the user of the test."""

    @classmethod
    def setUpClass(cls):
        cls.ref = _referenz()
        cls.konto_block = _block("preinst", "vorgabe-konto")
        cls.block = _block("postinst", "firmenvorgabe")
        cls.rm_block = _block("postrm", "vorgabe")
        cls.uid, cls.gid = os.getuid(), os.getgid()

    # ---- V-1, V-2: preinst
    def konto(self, passwd, group, adduser_neu=None):
        with tempfile.TemporaryDirectory() as t0:
            t = os.path.realpath(t0)
            p, g, aufrufe, journal = (os.path.join(t, n) for n in ("passwd", "group", "aufrufe", "journal"))
            for pfad, inhalt in ((p, passwd), (g, group)):
                with open(pfad, "w") as d:
                    d.write(inhalt)
            neu = adduser_neu or ("werkbank-vorgabe:x:990:990::/nonexistent:/usr/sbin/nologin\n", "werkbank-vorgabe:x:990:\n")
            kopf = _journal_kopf(journal) + (
                f"adduser() {{ echo \"adduser $*\" >> {shlex.quote(aufrufe)}; printf '%s' {shlex.quote(neu[0])} >> {shlex.quote(p)}; "
                f"printf '%s' {shlex.quote(neu[1])} >> {shlex.quote(g)}; }}\n")
            block = self.konto_block.replace("PASSWD_DATEI=/etc/passwd", f"PASSWD_DATEI={shlex.quote(p)}") \
                .replace("GROUP_DATEI=/etc/group", f"GROUP_DATEI={shlex.quote(g)}")
            r = subprocess.run(["sh", "-c", kopf + block + "vorgabe_konto"], capture_output=True, text=True, check=False)
            return r, _journal(aufrufe), _journal(journal), lesen(p), lesen(g)

    def test_v1_a_missing_account_is_made_in_the_form(self):
        basis_p, basis_g = "root:x:0:0:root:/root:/bin/sh\n", "root:x:0:\n"
        r, aufrufe, journal, p, g = self.konto(basis_p, basis_g)
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertEqual(aufrufe, ["adduser --system --group --no-create-home --home /nonexistent --shell /usr/sbin/nologin werkbank-vorgabe"])
        self.assertIsNone(self.ref.vorgabe_konto_code(p, g))
        self.assertTrue(p.startswith(basis_p) and g.startswith(basis_g), "no other account changes")
        self.assertEqual(journal, [])
        # an account in the form stays as it is
        r, aufrufe, _, p2, g2 = self.konto(p, g)
        self.assertEqual((r.returncode, aufrufe, p2, g2), (0, [], p, g))

    def test_v2_a_foreign_account_stops_with_25_and_changes_nothing(self):
        gut_p = "werkbank-vorgabe:x:990:990::/nonexistent:/usr/sbin/nologin\n"
        gut_g = "werkbank-vorgabe:x:990:\n"
        faelle = [
            (gut_p.replace("/usr/sbin/nologin", "/bin/bash"), gut_g),
            (gut_p.replace("/nonexistent", "/var/lib/werkbank-vorgabe"), gut_g),
            (gut_p.replace(":990:990:", ":1000:1000:"), gut_g.replace("990", "1000")),
            (gut_p.replace(":990:990:", ":99:99:"), gut_g.replace("990", "99")),
            (gut_p.replace(":990:990:", ":990:991:"), gut_g),
            (gut_p, gut_g.replace("990:", "990:nutzer1")),
            (gut_p, ""),
            ("", gut_g),
            (gut_p + gut_p, gut_g),
            (gut_p.replace(":990:990:", ":0990:0990:"), gut_g.replace(":990:", ":0990:")),
        ]
        for p, g in faelle:
            with self.subTest(p=p, g=g):
                r, aufrufe, journal, p2, g2 = self.konto(p, g)
                self.assertEqual(r.returncode, 25, r.stderr)
                self.assertEqual(r.stderr.strip(), self.ref.VORGABE_ZEILE_25)
                self.assertEqual((aufrufe, p2, g2), ([], p, g))
                self.assertEqual(journal, [self.ref.VORGABE_ZEILE_25])
                self.assertEqual(self.ref.vorgabe_konto_code(p, g), "fremd")
        # adduser that makes something of another form: 25 as well
        r, _, _, _, _ = self.konto("", "", ("werkbank-vorgabe:x:990:990::/:/bin/sh\n", "werkbank-vorgabe:x:990:\n"))
        self.assertEqual(r.returncode, 25)
        self.assertIsNone(self.ref.vorgabe_konto_code(gut_p, gut_g))
        self.assertEqual(self.ref.vorgabe_konto_code("", ""), "fehlt")

    def test_preinst_runs_only_for_install_and_upgrade(self):
        text = lesen(os.path.join(HIER, PLATTFORM, "preinst"))
        self.assertIn('    install | upgrade) ;;\n    *) exit 0 ;;', text)
        r = subprocess.run(["sh", os.path.join(HIER, PLATTFORM, "preinst"), "abort-upgrade"], capture_output=True, text=True, check=False)
        self.assertEqual((r.returncode, r.stdout, r.stderr), (0, "", ""))

    # ---- V-3, V-4, V-5: units and the list
    def test_v3_v4_the_units_have_the_form_of_part_a3(self):
        sock = lesen(os.path.join(HIER, PLATTFORM, "werkbank-vorgabe.socket"))
        dienst = lesen(os.path.join(HIER, PLATTFORM, "werkbank-vorgabe.service"))
        self.assertIsNone(self.ref.vorgabe_einheit_code(sock, dienst))
        self.assertEqual([z for z in sock.splitlines() if z.startswith("Listen")], ["ListenStream=/run/werkbank-vorgabe/vorgabe.sock"])
        self.assertEqual([z for z in dienst.splitlines() if z.startswith("ReadWritePaths")], ["ReadWritePaths=/etc/werkbank/vorgabe"])
        # counter-checks: each deviation is found
        for alt, neu in (("SocketMode=0666", "SocketMode=0660"), ("Accept=no", "Accept=yes"),
                         ("WantedBy=sockets.target", "WantedBy=sockets.target\nListenStream=/tmp/x")):
            self.assertEqual(self.ref.vorgabe_einheit_code(sock.replace(alt, neu), dienst), "socket", neu)
        for alt, neu, code in (
                ("ReadWritePaths=/etc/werkbank/vorgabe", "ReadWritePaths=/etc/werkbank", "pflicht:ReadWritePaths"),
                ("PrivateNetwork=yes", "PrivateNetwork=no", "pflicht:PrivateNetwork"),
                ("RestrictAddressFamilies=AF_UNIX", "RestrictAddressFamilies=AF_UNIX AF_INET", "pflicht:RestrictAddressFamilies"),
                ("CapabilityBoundingSet=", "CapabilityBoundingSet=CAP_CHOWN", "pflicht:CapabilityBoundingSet"),
                ("User=werkbank-vorgabe", "User=root", "pflicht:User"),
                ("RemoveIPC=yes", "RemoveIPC=yes\nSupplementaryGroups=adm", "verboten:SupplementaryGroups"),
                ("RemoveIPC=yes", "RemoveIPC=yes\nEnvironment=A=1", "verboten:Environment"),
                ("RemoveIPC=yes", "RemoveIPC=yes\n[Install]\nWantedBy=multi-user.target", "install")):
            self.assertEqual(self.ref.vorgabe_einheit_code(sock, dienst.replace(alt, neu)), code, neu)

    def test_v5_the_list_has_the_four_paths_and_nothing_below_the_folder_of_the_helper(self):
        positiv = self.ref.liste_lesen(lesen(os.path.join(HIER, PLATTFORM, "lieferumfang.txt")), PLATTFORM)
        for eintrag in (("dienst", "usr/lib/werkbank/werkbank-vorgabe", "bin:vorgabe-helfer:werkbank-vorgabe"),
                        ("daten", "usr/lib/systemd/system/werkbank-vorgabe.socket", "datei:paket/ubuntu-26.04-x64/werkbank-vorgabe.socket"),
                        ("daten", "usr/lib/systemd/system/werkbank-vorgabe.service", "datei:paket/ubuntu-26.04-x64/werkbank-vorgabe.service"),
                        ("daten", "usr/share/werkbank/vorgabe/firmenvorgabe.json", "datei:paket/ubuntu-26.04-x64/firmenvorgabe.json")):
            self.assertIn(eintrag, positiv)
        self.assertFalse([z for _, z, _ in positiv if z.startswith("etc/werkbank/vorgabe")])
        self.assertEqual(json.loads(lesen(os.path.join(HIER, PLATTFORM, "firmenvorgabe.json"))), self.ref.VORGABE_VORLAGE)
        self.assertEqual(lesen(os.path.join(HIER, PLATTFORM, "firmenvorgabe.json")).encode(),
                         (json.dumps(self.ref.VORGABE_VORLAGE, indent=1, sort_keys=True) + "\n").encode())

    # ---- V-6 to V-8, V-12 to V-17: postinst step 2d
    def erst(self, *, ordner="fehlt", eintrag=None, sudo_user="nutzer1", konten=None, vg_uid=None, vorlage=None, erscheint=False, antwort=None):
        """Runs step 2d against a folder of the test; returns what the folder holds afterwards and the journal."""
        konten = {"nutzer1": 1000, "nutzer2": 1001, "root": 0} if konten is None else konten
        vg_uid = self.uid if vg_uid is None else vg_uid
        with tempfile.TemporaryDirectory() as t0:
            t = os.path.realpath(t0)
            eltern = os.path.join(t, "etc-werkbank")
            os.mkdir(eltern)
            vg = os.path.join(eltern, "vorgabe")
            vorlage_pfad = os.path.join(t, "vorlage.json")
            with open(vorlage_pfad, "w") as d:
                d.write(lesen(os.path.join(HIER, PLATTFORM, "firmenvorgabe.json")) if vorlage is None else vorlage)
            if ordner == "ordner":
                os.mkdir(vg)
                os.chmod(vg, 0o755)
            elif ordner == "ordner-0775":
                os.mkdir(vg)
                os.chmod(vg, 0o775)
            elif ordner == "verweis":
                os.mkdir(os.path.join(t, "anderswo"))
                os.symlink(os.path.join(t, "anderswo"), vg)
            ziel = os.path.join(vg, "firmenvorgabe.json")
            vorher = {"datei": b'{"admins": ["konto-it"], "leseklassen": []}', "kaputt": b"kein json",
                      "ohne-liste": b'{"leseklassen": []}'}.get(eintrag)
            if vorher is not None:
                with open(ziel, "wb") as d:
                    d.write(vorher)
                os.chmod(ziel, 0o600)
            if eintrag == "verweis":
                with open(os.path.join(t, "andere.json"), "wb") as d:
                    d.write(b"andere")
                os.symlink(os.path.join(t, "andere.json"), ziel)
            journal = os.path.join(t, "journal")
            passwd = "".join(f"{n}:x:{u}:{u}::/x:/bin/sh\n" for n, u in konten.items())
            getent = (
                "getent() { case \"$1:$2\" in "
                f"passwd:werkbank-vorgabe) echo 'werkbank-vorgabe:x:{vg_uid}:{self.gid}::/nonexistent:/usr/sbin/nologin' ;; "
                f"group:werkbank-vorgabe) echo 'werkbank-vorgabe:x:{self.gid}:' ;; "
                f"passwd:*) printf '%s' {shlex.quote(passwd)} | awk -F: -v u=\"$2\" '$3==u || $1==u' ;; *) return 2 ;; esac; }}\n"
                f"id() {{ [ \"$1\" = -u ] || return 1; printf '%s' {shlex.quote(passwd)} | awk -F: -v n=\"$2\" '$1==n {{print $3; f=1}} END {{exit !f}}'; }}\n")
            block = self.block.replace("VG_ORDNER=/etc/werkbank/vorgabe", f"VG_ORDNER={shlex.quote(vg)}") \
                .replace("VG_ELTERN=/etc/werkbank", f"VG_ELTERN={shlex.quote(eltern)}") \
                .replace("VG_VORLAGE=/usr/share/werkbank/vorgabe/firmenvorgabe.json", f"VG_VORLAGE={shlex.quote(vorlage_pfad)}")
            if erscheint:
                block = block.replace("    os.link(temp, name,", "    open(os.path.join(ordner, name), \"wb\").write(b\"von der IT\")\n    os.link(temp, name,")
                self.assertIn("von der IT", block)
            umgebung = {k: v for k, v in os.environ.items() if k not in ("SUDO_USER", "VG_ANTWORT")}
            if sudo_user is not None:
                umgebung["SUDO_USER"] = sudo_user
            antwort_zeile = "" if antwort is None else f"VG_ANTWORT={shlex.quote(antwort)}\n"
            r = subprocess.run(["sh", "-c", _journal_kopf(journal) + getent + block + antwort_zeile + "firmenvorgabe"], capture_output=True, text=True,
                               check=False, env=umgebung)
            self.assertEqual(r.returncode, 0, r.stderr)
            inhalt, modus, namen, uid = None, None, None, None
            if os.path.isdir(vg) and not os.path.islink(vg):
                namen = sorted(os.listdir(vg))
            if os.path.lexists(ziel):
                if os.path.islink(ziel):
                    inhalt = os.readlink(ziel).encode()
                else:
                    with open(ziel, "rb") as d:
                        inhalt = d.read()
                modus = os.lstat(ziel).st_mode & 0o7777
                uid = os.lstat(ziel).st_uid
            andere = None
            if eintrag == "verweis":
                with open(os.path.join(t, "andere.json"), "rb") as d:
                    andere = d.read()
            ordner_modus = os.lstat(vg).st_mode & 0o7777 if os.path.lexists(vg) else None
            return {"journal": _journal(journal), "inhalt": inhalt, "modus": modus, "namen": namen, "vorher": vorher, "andere": andere,
                    "ordner_modus": ordner_modus, "uid": uid}

    def soll(self, **fall):
        return self.ref.vorgabe_erstausstattung(fall)

    def test_every_erstadmin_case_matches_the_real_block(self):
        """Decision of the orchestrator, 19.12.2026: the answer of werkbank/admin comes before SUDO_USER; the cases of the form `erstadmin`."""
        ordner = os.path.join(RUST, "spec", "paket")
        namen = sorted(n for n in os.listdir(os.path.join(ordner, "faelle")) if n.startswith("erstadmin-"))
        self.assertGreaterEqual(len(namen), 19)
        for n in namen:
            with open(os.path.join(ordner, "faelle", n), encoding="utf-8") as d:
                f = json.load(d)
            with open(os.path.join(ordner, "erwartet", n), encoding="utf-8") as d:
                erw = json.load(d)
            with self.subTest(n):
                e = self.erst(ordner="ordner" if f["eintrag"] else "fehlt", eintrag=f["eintrag"], sudo_user=f["sudo_user"], konten=f["konten"],
                              antwort=f["antwort"])
                self.assertEqual(e["journal"], erw["journal"])
                if erw["datei"] == "neu":
                    self.assertEqual((e["inhalt"], e["modus"], e["uid"], e["namen"]), (self.ref.vorgabe_inhalt(erw["admin"]), 0o644, self.uid, ["firmenvorgabe.json"]))
                elif erw["datei"] == "keine":
                    self.assertEqual((e["inhalt"], e["namen"]), (None, []))
                else:
                    self.assertEqual((e["inhalt"], e["modus"]), (e["vorher"], 0o600))
                self.assertEqual(self.ref.vorgabe_erstadmin(f), erw)
                self.assertTrue(all(not any(k in z for k in f["konten"]) for z in e["journal"]), "no account name in a journal line")

    def test_the_answer_of_the_it_is_read_from_debconf_every_time_and_never_from_the_environment(self):
        post = lesen(os.path.join(HIER, PLATTFORM, "postinst"))
        self.assertIn('VG_NEU=""\nVG_ANTWORT=""\nif command -v db_get >/dev/null 2>&1 && db_get werkbank/admin >/dev/null 2>&1; then\n    VG_ANTWORT=$RET\nfi\nfirmenvorgabe\n', post)
        self.assertEqual(post.count("db_get werkbank/admin"), 1)

    def test_a_new_company_rules_file_from_dpkg_reconfigure_restarts_the_running_decision_point_of_the_person_once(self):
        post = lesen(os.path.join(HIER, PLATTFORM, "postinst"))
        block = post[post.index("# --- vorgabe-neustart begin"):post.index("# --- vorgabe-neustart end")]
        def lauf(vg_neu, reconfigure, aktiv, marke=True, nutzer="anna", link=False):
            with tempfile.TemporaryDirectory() as t0:
                t = os.path.realpath(t0)
                os.makedirs(os.path.join(t, "eingerichtet"))
                if marke:
                    ziel = os.path.join(t, "eingerichtet", "1001")
                    if link:
                        os.symlink("/etc/hostname", ziel)
                    else:
                        open(ziel, "w").close()
                aufrufe = os.path.join(t, "aufrufe")
                stub = ("id() { echo 1001; }\nlog() { echo \"journal: $1\"; }\n"
                        f"systemctl() {{ echo \"$*\" >> {shlex.quote(aufrufe)}; case \"$*\" in *is-active*) return {0 if aktiv else 3};; esac; return 0; }}\n")
                env = {k: v for k, v in os.environ.items() if k not in ("DEBCONF_RECONFIGURE", "VG_NEU")}
                if reconfigure:
                    env["DEBCONF_RECONFIGURE"] = "1"
                skript = f"DATEN={shlex.quote(t)}\nnutzer={shlex.quote(nutzer)}\nVG_NEU={shlex.quote(vg_neu)}\n" + stub + block
                r = subprocess.run(["sh", "-c", skript], capture_output=True, text=True, check=False, env=env)
                self.assertEqual(r.returncode, 0, r.stderr)
                gerufen = lesen(aufrufe).splitlines() if os.path.exists(aufrufe) else []
                return gerufen, r.stdout.splitlines()
        gerufen, ausgabe = lauf("1", True, True)
        self.assertEqual(gerufen, ["--user --machine=anna@ is-active --quiet werkbank-stelle.service", "--user --machine=anna@ try-restart werkbank-stelle.service"])
        self.assertEqual(ausgabe, ["werkbank: Neustart der Stelle von anna, die Firmenvorgabe ist neu"])
        # no restart: the file is not new, no reconfigure (first install and upgrade have their own starts), the unit does not run, no mark, a link as mark, no person
        for was, args in (("file not new", ("", True, True)), ("no reconfigure", ("1", False, True)), ("unit stopped", ("1", True, False)),
                          ("no mark", ("1", True, True, False)), ("mark is a link", ("1", True, True, True, "anna", True)), ("no person", ("1", True, True, True, ""))):
            with self.subTest(was):
                gerufen, ausgabe = lauf(*args)
                self.assertNotIn("--user --machine=anna@ try-restart werkbank-stelle.service", gerufen)
                self.assertEqual(ausgabe, [])
        # the new file marks VG_NEU only when the helper made it (exit 0), never for an existing file (exit 3)
        self.assertIn("        0) VG_NEU=1 ;;\n        3) ;;", post)

    def test_the_question_werkbank_admin_is_a_string_without_default_asked_only_at_low_priority(self):
        vorlage = lesen(os.path.join(HIER, PLATTFORM, "templates"))
        block = vorlage.split("Template: werkbank/admin\n", 1)[1].split("\n\n", 1)[0]
        self.assertTrue(block.startswith("Type: string\nDefault:\nDescription: "), block)
        self.assertNotIn("Choices", block)
        config = lesen(os.path.join(HIER, PLATTFORM, "config"))
        self.assertEqual(config.count("db_input low werkbank/admin || true\n"), 1)
        self.assertNotIn("db_input high werkbank/admin", config)
        self.assertNotIn("db_input critical werkbank/admin", config)

    def test_v6_a_fresh_install_makes_folder_and_file_with_the_installing_account(self):
        e = self.erst()
        self.assertEqual(e["ordner_modus"], 0o755)
        self.assertEqual(e["inhalt"], self.ref.vorgabe_inhalt("nutzer1"))
        self.assertEqual((e["modus"], e["uid"], e["namen"]), (0o644, self.uid, ["firmenvorgabe.json"]))
        self.assertEqual(e["journal"], [])
        s = self.soll(ordner=None, eintrag=None, sudo_user="nutzer1", uid_von={"nutzer1": 1000}, name_von={1000: "nutzer1"},
                      vorlage=self.ref.VORGABE_VORLAGE)
        self.assertEqual((s["datei"], s["journal"]), (e["inhalt"], e["journal"]))
        # an existing folder in the form is taken as it is
        e = self.erst(ordner="ordner")
        self.assertEqual((e["inhalt"], e["journal"]), (self.ref.vorgabe_inhalt("nutzer1"), []))
        # the name comes from passwd by the uid, never from the variable
        e = self.erst(sudo_user="nutzer2", konten={"nutzer2": 1001, "nutzer1": 1001})
        self.assertEqual(e["inhalt"], self.ref.vorgabe_inhalt("nutzer2"))

    def test_v7_v12_an_existing_company_default_stays_byte_for_byte(self):
        for sudo_user in ("nutzer2", "nutzer1", None):
            e = self.erst(ordner="ordner", eintrag="datei", sudo_user=sudo_user)
            self.assertEqual((e["inhalt"], e["modus"]), (e["vorher"], 0o600), sudo_user)
            self.assertEqual(e["journal"], [], "no code 28 for an existing file")
            self.assertNotIn(b"nutzer", e["inhalt"])
        self.assertEqual(self.soll(ordner={"art": "ordner", "eigner_helfer": True, "modus": 0o755}, eintrag="datei", sudo_user="nutzer2"),
                         {"datei": "unveraendert", "journal": []})

    def test_v8_v13_a_folder_of_another_form_changes_nothing_and_gives_26(self):
        fremd = {"verweis": {"art": "verweis", "eigner_helfer": True, "modus": 0o755},
                 "ordner": {"art": "ordner", "eigner_helfer": False, "modus": 0o755},
                 "ordner-0775": {"art": "ordner", "eigner_helfer": True, "modus": 0o775}}
        for ordner, vg_uid, eintrag in (("verweis", None, None), ("ordner", self.uid + 1, None), ("ordner", self.uid + 1, "datei"),
                                        ("ordner-0775", None, None)):
            with self.subTest(ordner=ordner, eintrag=eintrag):
                e = self.erst(ordner=ordner, vg_uid=vg_uid, eintrag=eintrag)
                self.assertEqual(e["journal"], [self.ref.VORGABE_ZEILE_26])
                self.assertEqual(e["inhalt"], e["vorher"])
                self.assertEqual(self.soll(ordner=fremd[ordner], eintrag=eintrag, sudo_user="nutzer1")["journal"], [self.ref.VORGABE_ZEILE_26])
        self.assertEqual(self.erst(ordner="ordner-0775")["ordner_modus"], 0o775, "nothing changed")

    def test_v14_without_an_installing_account_no_file_and_code_28(self):
        for sudo_user, konten in ((None, None), ("", None), ("root", None), ("fehlt", None), ("Nutzer1", {"Nutzer1": 1005}),
                                  ("nutzer1", {"nutzer1": 0}), ("x", {"1nutzer": 1005, "x": 1005})):
            with self.subTest(sudo_user=sudo_user):
                e = self.erst(sudo_user=sudo_user, konten=konten)
                self.assertEqual((e["inhalt"], e["journal"], e["namen"]), (None, [self.ref.VORGABE_ZEILE_28], []))
        # the admin may be an account of a directory service (the form of `ist_konto`), but not one in another form
        for name in ("vorname.nachname", "vorname.nachname@firma.example", "a..b", "a."):
            with self.subTest(konto=name):
                e = self.erst(sudo_user=name, konten={name: 1005})
                self.assertEqual((e["inhalt"], e["journal"]), (self.ref.vorgabe_inhalt(name), []))
        for name in ("Vorname.Nachname", ".vorname", "a/b", "a@", "a@b@c", "a@b_c", "a" * 65):
            with self.subTest(konto_abgelehnt=name):
                e = self.erst(sudo_user=name, konten={name: 1005})
                self.assertEqual((e["inhalt"], e["journal"], e["namen"]), (None, [self.ref.VORGABE_ZEILE_28], []))
        self.assertEqual(self.soll(ordner=None, sudo_user=""), {"datei": None, "journal": [self.ref.VORGABE_ZEILE_28]})
        self.assertEqual(self.soll(ordner=None, sudo_user="root", uid_von={"root": 0}, name_von={0: "root"})["datei"], None)
        # a later run with an account (dpkg-reconfigure) makes the file after V-6
        self.assertEqual(self.erst(sudo_user="nutzer1")["inhalt"], self.ref.vorgabe_inhalt("nutzer1"))

    def test_v15_an_invalid_existing_entry_stays_and_is_not_followed(self):
        for eintrag in ("kaputt", "ohne-liste", "verweis"):
            with self.subTest(eintrag=eintrag):
                e = self.erst(ordner="ordner", eintrag=eintrag)
                self.assertEqual(e["journal"], [])
                if eintrag == "verweis":
                    self.assertTrue(e["inhalt"].endswith(b"andere.json"))
                    self.assertEqual(e["andere"], b"andere")
                else:
                    self.assertEqual(e["inhalt"], e["vorher"])

    def test_v16_a_file_that_appears_before_the_link_stays_and_no_temporary_file(self):
        e = self.erst(ordner="ordner", erscheint=True)
        self.assertEqual(e["inhalt"], b"von der IT")
        self.assertEqual(e["namen"], ["firmenvorgabe.json"])
        self.assertEqual(e["journal"], [self.ref.VORGABE_ZEILE_26])
        self.assertEqual(self.soll(ordner=None, sudo_user="nutzer1", uid_von={"nutzer1": 1000}, name_von={1000: "nutzer1"},
                                   vorlage=self.ref.VORGABE_VORLAGE, erscheint=True)["journal"], [self.ref.VORGABE_ZEILE_26])

    def test_the_template_releases_exactly_the_fixed_pairs_of_the_first_start_profile(self):
        """Decision of the orchestrator, 18.12.2026: every fixed pair (provider, model) of the first-start profile is released in
        `werte.modellfreigabe` of the template, no other pair, and no provider stands at `sofort`."""
        with open(os.path.join(RUST, "spec", "einstellungen", "erststart.json"), encoding="utf-8") as d:
            paare = self.ref.erststart_feste_paare(json.load(d))
        self.assertTrue(paare)
        vorlage = json.loads(lesen(os.path.join(HIER, PLATTFORM, "firmenvorgabe.json")))
        self.assertEqual(sorted(vorlage), ["admins", "leseklassen", "werte"])
        self.assertEqual(sorted(vorlage["werte"]), ["modellfreigabe"])
        eintraege = vorlage["werte"]["modellfreigabe"]
        self.assertEqual([e for e in eintraege if "neue_modelle" in e], [])
        self.assertEqual([e for e in eintraege if e.get("freigegeben") is not True], [])
        self.assertEqual(sorted((e["anbieter"], e["modell"]) for e in eintraege), paare)
        self.assertEqual(len(eintraege), len(paare))
        for anbieter, modell in paare:
            self.assertTrue(self.ref.modellfreigabe_frei(eintraege, anbieter, modell), (anbieter, modell))
        # the counter-check of the rule: a provider at sofort or another pair would be seen
        self.assertTrue(self.ref.modellfreigabe_frei([{"anbieter": "copilot", "neue_modelle": "sofort"}], "copilot", "x"))
        self.assertFalse(self.ref.modellfreigabe_frei([], "copilot", "x"))

    def test_a_fresh_install_releases_the_model_of_the_first_start_and_no_newly_found_one(self):
        """The file a fresh install writes: the model of each fixed pair is released, a newly found model of the same provider is not,
        and no model of a provider without a fixed pair (copilot) is."""
        e = self.erst()
        self.assertEqual(e["journal"], [])
        eintraege = json.loads(e["inhalt"])["werte"]["modellfreigabe"]
        with open(os.path.join(RUST, "spec", "einstellungen", "erststart.json"), encoding="utf-8") as d:
            paare = self.ref.erststart_feste_paare(json.load(d))
        for anbieter, modell in paare:
            self.assertTrue(self.ref.modellfreigabe_frei(eintraege, anbieter, modell), (anbieter, modell))
            self.assertFalse(self.ref.modellfreigabe_frei(eintraege, anbieter, modell + "-neu"), (anbieter, modell))
        self.assertFalse(self.ref.modellfreigabe_frei(eintraege, "copilot", "gpt-6-luna"))
        # the cases of the contracts take the same entries: modellwahl runs them through its reader, regelebenen through its loader
        for vertrag, name, weg in (("modellwahl", "freigabe-erststart-modell-waehlbar", ("freigaben",)),
                                   ("modellwahl", "freigabe-erststart-neues-modell-nicht", ("freigaben",)),
                                   ("regelebenen", "vorgabe-werte-modellfreigabe-paket", ("firmenvorgabe", "werte", "modellfreigabe"))):
            ordner = "faelle-freigabe" if vertrag == "modellwahl" else "faelle-vorgabe"
            with open(os.path.join(RUST, "spec", vertrag, ordner, name + ".json"), encoding="utf-8") as d:
                fall = json.load(d)
            for k in weg:
                fall = fall[k]
            self.assertEqual(fall, eintraege, name)

    def test_a_wrong_template_gives_26_and_no_file(self):
        for vorlage in ('{"admins": ["x"], "leseklassen": []}', "kein json", '{"admins": [], "leseklassen": [], "y": 1}',
                        '{"admins": [], "leseklassen": []}',
                        '{"admins": [], "leseklassen": [], "werte": {"modellfreigabe": [{"anbieter": "wb-lokal", "neue_modelle": "sofort"}]}}'):
            e = self.erst(vorlage=vorlage)
            self.assertEqual((e["inhalt"], e["journal"], e["namen"]), (None, [self.ref.VORGABE_ZEILE_26], []))

    def test_v17_the_block_never_overwrites_never_reads_and_takes_the_account_from_passwd(self):
        self.assertIsNone(self.ref.vorgabe_block_code(self.block))
        for alt, neu, code in (
                ("os.link(temp, name,", "os.rename(temp, name,", "ueberschreiben"),
                ("os.link(temp, name, src_dir_fd=fd, dst_dir_fd=fd, follow_symlinks=False)",
                 "os.replace(temp, name, src_dir_fd=fd, dst_dir_fd=fd)", "ueberschreiben"),
                ("os.O_EXCL | ", "", "verlinken"),
                ("    return 0\n}\n\nvorgabe_einheiten", "    cat \"$VG_ORDNER/firmenvorgabe.json\" >/dev/null\n    return 0\n}\n\nvorgabe_einheiten",
                 "lesen"),
                ('vg_k=$(getent passwd "$vg_kuid"', 'vg_k=$(printf %s "$SUDO_USER"', "konto")):
            self.assertIn(alt, self.block)
            self.assertEqual(self.ref.vorgabe_block_code(self.block.replace(alt, neu)), code, neu)

    def test_postinst_runs_step_2d_before_the_enclosure_and_enables_the_socket(self):
        text = lesen(os.path.join(HIER, PLATTFORM, "postinst"))
        self.assertLess(text.index("\nfirmenvorgabe\nvorgabe_einheiten\n"), text.index("\neinschluss\n"))
        self.assertIn("systemctl enable --now werkbank-vorgabe.socket", self.block)
        self.assertNotIn("werkbank-vorgabe.service", self.block, "only the socket starts the helper")

    # ---- V-9 to V-11: remove and purge
    def purge(self, findmnt="/ ext4\n", findmnt_rc=0, find_aus="", find_rc=0, pgrep_rc=1, konto=True):
        with tempfile.TemporaryDirectory() as t0:
            t = os.path.realpath(t0)
            binordner = os.path.join(t, "bin")
            os.mkdir(binordner)
            aufrufe, journal = os.path.join(t, "aufrufe"), os.path.join(t, "journal")
            for name, aus, rc in (("findmnt", findmnt, findmnt_rc), ("find", find_aus, find_rc), ("pgrep", "", pgrep_rc)):
                with open(os.path.join(binordner, name), "w") as d:
                    d.write(f"#!/bin/sh\necho \"{name} $*\" >> {shlex.quote(aufrufe)}\nprintf '%s' {shlex.quote(aus)}\nexit {rc}\n")
                os.chmod(os.path.join(binordner, name), 0o755)
            vg = os.path.join(t, "vorgabe")
            os.mkdir(vg)
            with open(os.path.join(vg, "firmenvorgabe.json"), "w") as d:
                d.write("{}")
            os.symlink(os.path.join(t, "ziel"), os.path.join(vg, "verweis"))
            with open(os.path.join(t, "ziel"), "w") as d:
                d.write("bleibt")
            kopf = _journal_kopf(journal) + (
                f"systemctl() {{ echo \"systemctl $*\" >> {shlex.quote(aufrufe)}; }}\n"
                f"deluser() {{ echo \"deluser $*\" >> {shlex.quote(aufrufe)}; }}\n"
                f"delgroup() {{ echo \"delgroup $*\" >> {shlex.quote(aufrufe)}; }}\n"
                "getent() { case \"$1:$2\" in "
                + ("passwd:werkbank-vorgabe) echo 'werkbank-vorgabe:x:990:990::/nonexistent:/usr/sbin/nologin' ;; "
                   "group:werkbank-vorgabe) echo 'werkbank-vorgabe:x:990:' ;; " if konto else "")
                + "*) return 2 ;; esac; }\n")
            block = self.rm_block.replace("VG_ORDNER=/etc/werkbank/vorgabe", f"VG_ORDNER={shlex.quote(vg)}") \
                .replace("rm -rf /run/werkbank-vorgabe", "true")
            # step 2 uses the find of the system; the fake find in PATH answers only the rest check of python
            block = block.replace("        find \"$VG_ORDNER\"", "        /usr/bin/find \"$VG_ORDNER\"")
            self.assertIn("/usr/bin/find \"$VG_ORDNER\"", block)
            umgebung = dict(os.environ, PATH=binordner + os.pathsep + "/usr/bin:/bin")
            r = subprocess.run(["sh", "-c", kopf + block + "vorgabe_purge"], capture_output=True, text=True, check=False, env=umgebung)
            self.assertEqual(r.returncode, 0, r.stderr)
            return {"aufrufe": _journal(aufrufe), "journal": _journal(journal), "ordner": os.path.exists(vg),
                    "ziel": lesen(os.path.join(t, "ziel"))}

    def test_v10_purge_without_a_rest_removes_folder_account_and_group(self):
        e = self.purge(findmnt="/ ext4\n/boot/efi vfat\n/run tmpfs\n/proc proc\n")
        self.assertFalse(e["ordner"])
        self.assertEqual(e["ziel"], "bleibt", "a link in the folder is never followed")
        self.assertEqual(e["journal"], [])
        self.assertIn("deluser --system werkbank-vorgabe", e["aufrufe"])
        self.assertIn("delgroup --system werkbank-vorgabe", e["aufrufe"])
        self.assertIn("find / -xdev ( -uid 990 -o -gid 990 ) -print -quit", e["aufrufe"])
        self.assertIn("find /boot/efi -xdev ( -uid 990 -o -gid 990 ) -print -quit", e["aufrufe"])
        self.assertFalse([a for a in e["aufrufe"] if a.startswith(("find /run", "find /proc"))])
        self.assertIn("pgrep -u werkbank-vorgabe", e["aufrufe"])
        self.assertEqual(e["aufrufe"][:2], ["systemctl stop werkbank-vorgabe.socket werkbank-vorgabe.service",
                                            "systemctl disable werkbank-vorgabe.socket"])
        self.assertEqual(self.ref.vorgabe_purge({"punkte": [{"typ": "ext4"}, {"typ": "tmpfs"}]}), {"konto_bleibt": False, "journal": []})
        # a mount point with a blank comes back from the escape of findmnt
        e = self.purge(findmnt="/ ext4\n/mnt/mit\\x20leer ext4\n")
        self.assertIn("find /mnt/mit leer -xdev ( -uid 990 -o -gid 990 ) -print -quit", e["aufrufe"])

    def test_v11_purge_with_a_rest_keeps_account_and_group_with_code_27(self):
        faelle = (
            ({"find_aus": "/srv/beispiel/datei\n"}, {"punkte": [{"typ": "ext4", "treffer": True}]}),
            ({"find_rc": 1}, {"punkte": [{"typ": "ext4", "find_fehler": True}]}),
            ({"pgrep_rc": 0}, {"punkte": [{"typ": "ext4"}], "prozesse": True}),
            ({"pgrep_rc": 2}, {"prozesse": True}),
            ({"findmnt_rc": 1}, {"findmnt_fehler": True}),
            ({"findmnt": ""}, {"findmnt_fehler": True}),
            ({"findmnt": "/ ext4\n/daten neufs\n"}, {"punkte": [{"typ": "ext4"}, {"typ": "neufs"}]}),
            ({"findmnt": "/ ext4 zuviel\n"}, {"findmnt_fehler": True}),
        )
        for lage, fall in faelle:
            with self.subTest(lage=lage):
                e = self.purge(**lage)
                self.assertEqual(e["journal"], [self.ref.VORGABE_ZEILE_27])
                self.assertFalse([a for a in e["aufrufe"] if a.startswith(("deluser", "delgroup"))])
                self.assertEqual(self.ref.vorgabe_purge(fall), {"konto_bleibt": True, "journal": [self.ref.VORGABE_ZEILE_27]})
        # without the account there is nothing to delete and no line
        e = self.purge(konto=False)
        self.assertEqual((e["journal"], [a for a in e["aufrufe"] if a.startswith(("deluser", "find"))]), ([], []))

    def test_the_lists_of_the_rest_check_are_the_lists_of_the_reference(self):
        text = self.rm_block
        a = text.index("AUSGENOMMEN = {")
        d = text.index("DURCHSUCHT = {")
        aus = set(re.findall(r'"([a-z0-9._-]+)"', text[a:text.index("}", a)]))
        durch = set(re.findall(r'"([a-z0-9._-]+)"', text[d:text.index("}", d)]))
        self.assertEqual((aus, durch), (set(self.ref.MOUNT_AUSGENOMMEN), set(self.ref.MOUNT_DURCHSUCHT)))

    def test_v9_remove_and_prerm_stop_the_units_and_keep_account_folder_and_file(self):
        rm = lesen(os.path.join(HIER, PLATTFORM, "postrm"))
        teil = rm[rm.index("    remove)\n"):rm.index("    purge)\n")]
        self.assertIn("systemctl disable werkbank-vorgabe.socket", teil)
        self.assertNotIn("vorgabe_purge", teil)
        self.assertNotIn("deluser", teil)
        self.assertIn("vorgabe_purge", rm[rm.index("    purge)\n"):])
        pre = lesen(os.path.join(HIER, PLATTFORM, "prerm"))
        self.assertIn("systemctl stop werkbank-vorgabe.socket werkbank-vorgabe.service", pre)


class Schutzstand(unittest.TestCase):
    """The state of protection in kern.json (decision of the orchestrator, 27.11.2026): `lauf.einschluss_probelauf`, `lauf.halter_eingerichtet` and
    `lauf.firmendatei`, written by the real functions of the block `dienst.json` and the real function `einschluss` of step 3, against the
    cases `dienstkonfig-schutz-*` and the reference `dienst_schutz`. Each key is there only when its own step measured it."""

    DATUM = "2026-11-27"

    @classmethod
    def setUpClass(cls):
        sys.path.insert(0, os.path.join(RUST, "spec", "paket"))
        import referenz
        cls.ref = referenz
        cls.text = lesen(os.path.join(HIER, PLATTFORM, "postinst"))
        cls.block = cls.text[cls.text.index("# --- dienst.json begin"):cls.text.index("# --- dienst.json end")]
        cls.einschluss = cls.text[cls.text.index("\neinschluss() {") + 1:cls.text.index("\n}\neinschluss\n") + 3] + "einschluss\n"
        LaufJson.setUpClass()

    def lauf(self, schutz, block=None, einschluss=None, datum=None, starter="gruen"):
        """Runs the steps 2b, 2c, 2d, 3 and 3a as postinst does, with stand-ins for the system: the real functions decide every key."""
        block = block or self.block
        with tempfile.TemporaryDirectory() as t0:
            t = os.path.realpath(t0)
            etc = os.path.join(t, "etc/werkbank")
            os.makedirs(etc)
            einheit = os.path.join(t, "wb-halter.service")
            if schutz.get("halter_einheit"):
                open(einheit, "w", encoding="utf-8").close()
            if schutz.get("vorgabe_datei"):
                with open(os.path.join(etc, "vorgabe.json"), "w", encoding="utf-8") as d:
                    d.write("{}\n")
            bwrap = os.path.join(t, "bwrap")
            sysctl = os.path.join(t, "sysctl")
            starter_pfad = os.path.join(t, "werkbank-einschluss")
            with open(sysctl, "w", encoding="utf-8") as d:
                d.write("0\n")
            for pfad, rc in ((bwrap, 0), (starter_pfad, 0 if starter == "gruen" else 6)):
                with open(pfad, "w", encoding="utf-8") as d:
                    d.write(f"#!/bin/sh\nexit {rc}\n")
                os.chmod(pfad, 0o755)
            if starter == "geruest":
                os.remove(starter_pfad)
            journal = os.path.join(t, "journal")
            datum = self.DATUM if datum is None else datum
            kopf = (f"logger() {{ printf '%s\\n' \"$*\" >> {shlex.quote(journal)}; }}\n" + LaufJson.log
                    + 'fail() { echo "F $1" >&2; exit "$1"; }\n'
                    + 'install() { while [ $# -gt 0 ]; do case "$1" in -d) ;; -m) m=$2; shift ;; -o|-g) shift ;; *) l=$1 ;; esac; shift; done; mkdir -p "$l"; chmod "$m" "$l"; }\n'
                    + "chown() { :; }\n" + f"date() {{ printf '%s\\n' {shlex.quote(datum)}; }}\n"
                    + "setpriv() { shift 3; \"$@\"; }\n" + "id() { echo 1000; }\n"
                    + f"ETCW={shlex.quote(etc)}\nDATEN=/var/lib/werkbank\nAGENTEN=/var/lib/werkbank-agenten\nnutzer=nutzer1\n"
                    + f"STARTER={shlex.quote(starter_pfad)}\nSYSCTL={shlex.quote(sysctl)}\nPROFIL=/x\n")
            ablauf = ("SS_HALTER_EINHEIT=" + shlex.quote(einheit) + "\n" + "stelle_einrichten() { :; }\ndienst_json\n"
                      + ("ss_halter\n" if schutz.get("halter_json") else "") + "ss_firmendatei\n"
                      + (einschluss or self.einschluss).replace("/usr/bin/bwrap", bwrap) + "\n" + "kern_schutz_json\n")
            r = subprocess.run(["sh", "-c", kopf + block + ablauf], capture_output=True, text=True, check=False)
            pfad = os.path.join(etc, "kern.json")
            self.assertEqual(os.stat(pfad).st_mode & 0o7777, 0o644)
            self.assertEqual(sorted(n for n in os.listdir(etc) if n.startswith(".")), [], "no temporary file stays behind")
            return r.returncode, json.loads(lesen(pfad)), r.stderr

    def test_every_case_of_the_state_of_protection_gives_the_reference(self):
        faelle = os.path.join(RUST, "spec", "paket", "faelle")
        namen = sorted(n for n in os.listdir(faelle) if n.startswith("dienstkonfig-schutz-"))
        self.assertGreaterEqual(len(namen), 7)
        for n in namen:
            with self.subTest(fall=n):
                with open(os.path.join(faelle, n), encoding="utf-8") as d:
                    fall = json.load(d)
                with open(os.path.join(RUST, "spec", "paket", "erwartet", n), encoding="utf-8") as d:
                    erw = json.load(d)
                s = fall["schutz"]
                self.assertEqual(s["datum"], self.DATUM)
                starter = {"gruen": "gruen", "geruest": "geruest", "scheitert": "rot"}[s["probelauf"]]
                rc, o, fehler = self.lauf(s, starter=starter)
                self.assertEqual(rc, 16 if starter == "rot" else 0, fehler)
                self.assertEqual(o, erw["dateien"]["kern"])
                self.assertEqual(o, self.ref.dienstkonfig(fall)["kern"])

    def test_each_key_is_there_with_its_step_and_missing_without_it(self):
        alles = {"halter_json": True, "halter_einheit": True, "vorgabe_datei": True}
        rc, o, _ = self.lauf(alles)
        self.assertEqual(rc, 0)
        self.assertEqual({k: o["lauf"][k] for k in ("einschluss_probelauf", "halter_eingerichtet", "firmendatei")},
                         {"einschluss_probelauf": self.DATUM, "halter_eingerichtet": self.DATUM, "firmendatei": "/etc/werkbank/vorgabe.json"})
        for weg, schluessel, starter in (("halter_json", "halter_eingerichtet", "gruen"), ("halter_einheit", "halter_eingerichtet", "gruen"),
                                         ("vorgabe_datei", "firmendatei", "gruen"), (None, "einschluss_probelauf", "geruest")):
            with self.subTest(weg=weg, starter=starter):
                rc, o, _ = self.lauf(dict(alles, **({weg: False} if weg else {})), starter=starter)
                self.assertEqual(rc, 0)
                self.assertNotIn(schluessel, o["lauf"])
                self.assertEqual(len([k for k in ("einschluss_probelauf", "halter_eingerichtet", "firmendatei") if k in o["lauf"]]), 2)

    def test_a_failed_trial_run_stops_with_16_and_leaves_the_file_of_step_2b(self):
        rc, o, fehler = self.lauf({"halter_json": True, "halter_einheit": True, "vorgabe_datei": True}, starter="rot")
        self.assertEqual(rc, 16)
        self.assertIn("F 16", fehler)
        self.assertEqual(o, self.ref.dienstkonfig({"nutzer": "nutzer1", "uid": 1000})["kern"])

    def test_a_date_of_another_form_gives_no_key(self):
        for datum in ("2026-11-27T23:00", "27.11.2026", "", "2026-11-27\",\"x\":\"y"):
            with self.subTest(datum=datum):
                rc, o, _ = self.lauf({"halter_json": True, "halter_einheit": True, "vorgabe_datei": True}, datum=datum)
                self.assertEqual(rc, 0)
                self.assertNotIn("einschluss_probelauf", o["lauf"])
                self.assertNotIn("halter_eingerichtet", o["lauf"])
                self.assertEqual(o["lauf"]["firmendatei"], "/etc/werkbank/vorgabe.json")

    def test_a_link_at_the_file_of_the_firm_gives_no_key(self):
        with tempfile.TemporaryDirectory() as t0:
            t = os.path.realpath(t0)
            etc = os.path.join(t, "etc")
            os.makedirs(etc)
            open(os.path.join(t, "fremd.json"), "w", encoding="utf-8").close()
            os.symlink(os.path.join(t, "fremd.json"), os.path.join(etc, "vorgabe.json"))
            r = subprocess.run(["sh", "-c", f"ETCW={shlex.quote(etc)}\n" + self.block + 'ss_firmendatei\nprintf "[%s]" "$DK_FIRMENDATEI"'],
                               capture_output=True, text=True, check=False)
            self.assertEqual(r.stdout, "[]")

    def test_the_red_counterchecks_fail_against_the_reference(self):
        """Each mutation of the real functions makes the comparison with the reference fail (the checks above can see the error)."""
        fall = {"nutzer": "nutzer1", "uid": 1000, "schutz": {"datum": self.DATUM, "probelauf": "gruen", "halter_json": True, "halter_einheit": False, "vorgabe_datei": False}}
        soll = self.ref.dienstkonfig(fall)["kern"]
        self.assertEqual(self.lauf(fall["schutz"])[1], soll)
        mutanten = {
            "holder without the unit check": (self.block.replace('[ -f "$SS_HALTER_EINHEIT" ] || return 0', ":"), None),
            "firm file without the existence check": (self.block.replace('[ -f "$ETCW/vorgabe.json" ] && [ ! -L "$ETCW/vorgabe.json" ] || return 0', ":"), None),
            "no trial run date": (self.block, self.einschluss.replace("    ss_einschluss\n", "")),
            "date without its check": (self.block.replace("[0-9][0-9][0-9][0-9]-[0-1][0-9]-[0-3][0-9])", "*)"), None),
        }
        for name, (block, einschluss) in mutanten.items():
            with self.subTest(mutant=name):
                self.assertNotEqual(block + str(einschluss), self.block + "None", "the mutation changed the text")
                datum = "kaputt" if name == "date without its check" else None
                fall_m = fall if datum is None else dict(fall, schutz=dict(fall["schutz"], datum=datum))
                rc, o, _ = self.lauf(fall_m["schutz"], block=block, einschluss=einschluss, datum=datum)
                self.assertNotEqual(o, self.ref.dienstkonfig(fall_m)["kern"])

    def test_postinst_calls_the_functions_at_their_steps(self):
        text = self.text
        self.assertIn('    if halter_json; then ss_halter; halter_fuer=$nutzer; else log "werkbank: halter.json nicht geschrieben"; fi\n', text,
                      "the date of the holder (and the user of the start after a first install) only after halter.json was written")
        self.assertIn('vorgabe_json || log "werkbank: vorgabe.json nicht geschrieben"\nss_firmendatei\n', text)
        self.assertIn('    echo "werkbank-einschluss: Probelauf gruen"\n    ss_einschluss\n    return 0\n}\neinschluss\n', text, "the date only after the green trial run")
        nach = text.index("\n}\neinschluss\n")
        aufruf = text.index('    kern_schutz_json || log "werkbank: kern.json nicht geschrieben"\n')
        self.assertLess(nach, aufruf)
        self.assertLess(aufruf, text.index("# Step 4: the user units"))
        self.assertLess(text.index("    if halter_json; then ss_halter"), nach)
        self.assertLess(text.index("\nss_firmendatei\n"), nach)
        for n in ("ss_halter", "ss_firmendatei", "ss_einschluss", "kern_schutz_json"):
            aufrufe = [z for z in text.split("\n") if re.search(rf"(^|[ ;]){n}($|[ ;])", z) and not z.lstrip().startswith("#") and f"{n}()" not in z]
            self.assertEqual(len(aufrufe), 1, (n, aufrufe))
        self.assertEqual(self.block.count("dk_schreiben kern.json"), 2, "step 2b and step 3a use the same safe way")
        self.assertIn("SS_HALTER_EINHEIT=/usr/lib/systemd/user/wb-halter.service\n", self.block)
        self.assertIn("wb-halter.service", text[text.index("EINHEITEN="):text.index("\n", text.index("EINHEITEN="))])


class KernModellwahl(unittest.TestCase):
    """`lauf.modellwahl` of kern.json (Entscheid des Orchestrators, 29.11.2026): the real functions `dienst_json` (step 2b) and `kern_schutz_json`
    (step 3a) of the block `dienst.json` read the home of lauf.json, against the cases `dienstkonfig-modellwahl-*` and the reference
    `dienst_modellwahl`. Only a valid home of the user gives the key; otherwise it is missing (no fallback, fail safe) with one journal line."""

    ZEILE = "werkbank: kern.json: kein gueltiges Heim in lauf.json, lauf.modellwahl fehlt"

    @classmethod
    def setUpClass(cls):
        sys.path.insert(0, os.path.join(RUST, "spec", "paket"))
        import referenz
        cls.ref = referenz
        cls.text = lesen(os.path.join(HIER, PLATTFORM, "postinst"))
        cls.block = cls.text[cls.text.index("# --- dienst.json begin"):cls.text.index("# --- dienst.json end")]
        LaufJson.setUpClass()

    def faelle(self):
        faelle = os.path.join(RUST, "spec", "paket", "faelle")
        namen = sorted(n for n in os.listdir(faelle) if n.startswith(("dienstkonfig-modellwahl-", "dienstkonfig-stelle-")))
        self.assertGreaterEqual(len(namen), 21)
        for n in namen:
            with open(os.path.join(faelle, n), encoding="utf-8") as d:
                fall = json.load(d)
            with open(os.path.join(RUST, "spec", "paket", "erwartet", n), encoding="utf-8") as d:
                erw = json.load(d)
            yield n, fall, erw

    def lauf(self, t, fall, block=None, lauf_schreiben=True):
        """Runs step 2b and step 3a as postinst does below `t`, with stand-ins for passwd (`getent`), the owner (`stat -c %u`) and `id`.
        Returns (kern.json after step 2b, kern.json after step 3a, journal lines)."""
        nutzer, uid, mw = fall["nutzer"], fall["uid"], fall["modellwahl"]
        q = shlex.quote
        etc, wurzel = os.path.join(t, "etc/werkbank"), os.path.join(t, "w")
        os.makedirs(etc, exist_ok=True)
        os.makedirs(wurzel)
        if lauf_schreiben and mw["lauf_json"] is not None:
            with open(os.path.join(etc, "lauf.json"), "w", encoding="utf-8", newline="") as d:
                d.write(mw["lauf_json"])
        if fall.get("vorher_kern") is not None:
            with open(os.path.join(etc, "kern.json"), "w", encoding="utf-8", newline="") as d:
                d.write(fall["vorher_kern"])
        if fall.get("stelle"):
            # the decision point is set up: its install configuration exists (the real step is tested in StelleImPaket)
            os.makedirs(os.path.join(etc, "stelle"))
            with open(os.path.join(etc, "stelle", f"{uid}.json"), "w", encoding="utf-8", newline="") as d:
                d.write("{}\n")
        pw = mw["passwd_heim"]
        heim = self.ref.dienst_heim_wert(mw["lauf_json"]) or pw  # what lies at the home of lauf.json (or of passwd, when lauf.json has none)
        if heim is not None:
            ort = wurzel + heim  # the same joining as the block: DK_WURZEL in front of the home
            if mw["ordner"] == "ordner":
                os.makedirs(ort)
            elif mw["ordner"] in ("datei", "verweis"):
                os.makedirs(os.path.dirname(ort), exist_ok=True)
                if mw["ordner"] == "datei":
                    open(ort, "w", encoding="utf-8").close()
                else:
                    os.makedirs(os.path.join(t, "ziel"))
                    os.symlink(os.path.join(t, "ziel"), ort)
        pw_zeile = "" if pw is None else f"{nutzer}:x:{uid}:{uid}::{pw}:/bin/sh"
        journal = os.path.join(t, "journal")
        schutz = self.ref.dienst_schutz(fall)
        kopf = (f"logger() {{ printf '%s\\n' \"$*\" >> {q(journal)}; }}\n" + LaufJson.log
                + 'install() { while [ $# -gt 0 ]; do case "$1" in -d) ;; -m) m=$2; shift ;; -o|-g) shift ;; *) l=$1 ;; esac; shift; done; mkdir -p "$l"; chmod "$m" "$l"; }\n'
                + "chown() { :; }\n"
                + f"getent() {{ [ \"$1\" = passwd ] && [ \"$2\" = {q(nutzer)} ] && [ -n {q(pw_zeile)} ] || return 2; printf '%s\\n' {q(pw_zeile)}; }}\n"
                + f"stat() {{ [ \"$1\" = -c ] && [ \"$2\" = %u ] || return 1; [ -e \"$3\" ] || return 1; echo {int(mw['eigner'])}; }}\n"
                + f"id() {{ echo {int(uid)}; }}\n"
                + f"ETCW={q(etc)}\nDATEN=/var/lib/werkbank\nAGENTEN=/var/lib/werkbank-agenten\nnutzer={q(nutzer)}\n")
        block = (block or self.block).replace('DK_WURZEL=""', f"DK_WURZEL={q(wurzel)}")
        ablauf = (f"stelle_einrichten() {{ :; }}\ndienst_json || exit 41\ncp \"$ETCW/kern.json\" {q(os.path.join(t, 'kern-2b.json'))}\n"
                  + f"DK_EINSCHLUSS={q(schutz.get('einschluss_probelauf', ''))}\nDK_HALTER={q(schutz.get('halter_eingerichtet', ''))}\n"
                  + f"DK_FIRMENDATEI={q(schutz.get('firmendatei', ''))}\nkern_schutz_json || exit 42\n")
        r = subprocess.run(["sh", "-c", kopf + block + ablauf], capture_output=True, text=True, check=False)
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertEqual(os.stat(os.path.join(etc, "kern.json")).st_mode & 0o7777, 0o644)
        self.assertEqual(sorted(n for n in os.listdir(etc) if n.startswith(".")), [], "no temporary file stays behind")
        zeilen = []
        if os.path.exists(journal):
            zeilen = [z.removeprefix("-t werkbank-installation ") for z in lesen(journal).splitlines()]
        return json.loads(lesen(os.path.join(t, "kern-2b.json"))), json.loads(lesen(os.path.join(etc, "kern.json"))), zeilen

    def test_every_case_gives_the_reference_after_step_2b_and_step_3a(self):
        for n, fall, erw in self.faelle():
            with self.subTest(fall=n), tempfile.TemporaryDirectory() as t0:
                vorher, nachher, zeilen = self.lauf(os.path.realpath(t0), fall)
                self.assertEqual(nachher, erw["dateien"]["kern"])
                self.assertEqual(nachher, self.ref.dienstkonfig(fall)["kern"])
                self.assertEqual(vorher["lauf"].get("modellwahl"), nachher["lauf"].get("modellwahl"), "step 3a writes the same value as step 2b")
                self.assertEqual(zeilen, erw.get("journal", []), "one line, also when step 3a writes the file once more")

    def test_a_valid_home_gives_exactly_the_one_key_and_no_line(self):
        _, fall, erw = next(f for f in self.faelle() if f[0] == "dienstkonfig-modellwahl-heim-gilt.json")
        with tempfile.TemporaryDirectory() as t0:
            _, kern, zeilen = self.lauf(os.path.realpath(t0), fall)
        self.assertEqual(kern["lauf"]["modellwahl"], {"heim": "/heim/beispiel/nutzer1"})
        self.assertEqual(zeilen, [])
        self.assertNotIn("journal", erw)

    def test_the_home_comes_from_the_lauf_json_the_real_step_2a_wrote(self):
        """Steps 2a and 2b of postinst one after the other: the value of `heim` in lauf.json is the value of `lauf.modellwahl.heim`."""
        lauf = LaufJson("lauf")
        for heim in ("/heim/beispiel/nutzer1", "/heim/b-c_d.e@f+g"):
            with self.subTest(heim=heim), tempfile.TemporaryDirectory() as t0:
                t = os.path.realpath(t0)
                gelesen = lauf.lauf(t, {"nutzer": "nutzer1", "uid": 1000, "heim": heim})
                self.assertEqual(gelesen["heim"], heim)
                fall = {"nutzer": "nutzer1", "uid": 1000, "modellwahl": {"lauf_json": None, "passwd_heim": heim, "ordner": "ordner", "eigner": 1000}}
                _, kern, zeilen = self.lauf(t, fall, lauf_schreiben=False)
                self.assertEqual(kern["lauf"]["modellwahl"], {"heim": heim})
                self.assertNotIn(self.ZEILE, zeilen)  # the journal also holds the line of step 2a about ca_zulassung

    def test_the_red_counterchecks_fail_against_the_reference(self):
        """Each mutation of the real functions makes at least one case differ from the reference (the checks above can see the error)."""
        b = self.block
        mutanten = {
            "no form check": b.replace('dk_heim_form "$dh_w"', "true"),
            "no compare with passwd": b.replace('[ "$dh_w" = "$dh_pw" ]', "true"),
            "no folder check": b.replace('[ -d "$DK_WURZEL$dh_w" ]', "true"),
            "no symlink check": b.replace('[ ! -L "$DK_WURZEL$dh_w" ]', "true"),
            "no owner check": b.replace('[ "$(stat -c %u "$DK_WURZEL$dh_w" 2>/dev/null)" = "$uid" ]', "true"),
            "no count of the key": b.replace(' && [ "$DK_N" -eq 1 ]', ""),
            "fail open": b.replace('    log "werkbank: kern.json: kein gueltiges Heim', '    DK_HEIM=$dh_w\n    log "werkbank: kern.json: kein gueltiges Heim'),
            "the key never written": b.replace('    [ -z "$DK_HEIM" ] || printf \',"modellwahl":{"heim":"%s"}\' "$DK_HEIM"\n', ""),
            "not read in step 2b": b.replace("    dk_heim_lesen\n    stelle_einrichten\n    dk_schreiben kern.json || return 1\n", "    stelle_einrichten\n    dk_schreiben kern.json || return 1\n"),
            "read again in step 3a": b.replace("    dk_schreiben kern.json\n}", "    dk_heim_lesen\n    dk_schreiben kern.json\n}"),
        }
        for name, block in mutanten.items():
            with self.subTest(mutant=name):
                self.assertNotEqual(block, b, "the mutation changed the text")
                abweichung = 0
                for _, fall, erw in self.faelle():
                    with tempfile.TemporaryDirectory() as t0:
                        try:
                            _, kern, zeilen = self.lauf(os.path.realpath(t0), fall, block=block)
                        except json.JSONDecodeError:
                            abweichung += 1  # the mutation wrote a file that is no JSON
                            continue
                    abweichung += (kern != erw["dateien"]["kern"]) or (zeilen != erw.get("journal", []))
                self.assertGreater(abweichung, 0)

    def test_postinst_reads_the_home_once_in_step_2b_before_kern_json(self):
        self.assertIn('    case "$uid" in "" | *[!0-9]*) return 0 ;; esac\n    dk_heim_lesen\n    stelle_einrichten\n    dk_schreiben kern.json || return 1\n', self.block)
        self.assertEqual(self.block.count("    dk_heim_lesen\n"), 1)
        self.assertIn('DK_HEIM=""\nDK_WURZEL=""\n', self.block, "empty by default: without a reading there is no key")
        self.assertLess(self.text.index('    lauf_json || log "werkbank: lauf.json nicht geschrieben"'), self.text.index('    dienst_json || log'))


class ErststartEffort(unittest.TestCase):
    """Decision of the orchestrator, 28.11.2026: the first-start profile the package ships allows for copilot with gpt-6-luna on its
    route exactly the efforts none and low, without a default. Checked with the reference of contract 1 (start, stage 18) against
    the profile and against the expectation of the case gueltig-erststart (written by bau-faelle.py of contract 2). Decision of
    the orchestrator, 29.11.2026: the route copilot of the profile carries no fixed model; the model comes from the list of the
    holder, and the limit holds only when the choice is gpt-6-luna."""

    @classmethod
    def setUpClass(cls):
        import importlib.util
        pfad = os.path.join(RUST, "spec", "start", "bau-faelle.py")
        spec = importlib.util.spec_from_file_location("start_faelle", pfad)
        cls.start = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(cls.start)
        einst = os.path.join(RUST, "spec", "einstellungen")
        with open(os.path.join(einst, "erststart.json"), encoding="utf-8") as d:
            cls.profil = json.load(d)
        with open(os.path.join(einst, "erwartet", "gueltig-erststart.json"), encoding="utf-8") as d:
            cls.erwartet = json.load(d)
        cls.liste = lesen(os.path.join(HIER, PLATTFORM, "lieferumfang.txt"))

    def anfrage(self, effort, profil=None, modell="gpt-6-luna"):
        start = {"fassung": 2, "harness": "copilot", "modell": modell, "route": "copilot", "kunde": None,
                 "arbeitsordner": "/srv/beispiel/projekt", "effort": effort, "name": None}
        return self.start.code_f2(start, self.profil if profil is None else profil, form=self.start.A)

    def test_the_package_ships_the_profile_of_contract_2(self):
        self.assertIn("daten usr/share/werkbank/probelauf/erststart.json datei:spec/einstellungen/erststart.json\n", self.liste)

    def test_none_and_low_pass_medium_and_the_rest_end_with_the_effort_limit(self):
        self.assertIsNone(self.anfrage("none"))
        self.assertIsNone(self.anfrage("low"))
        self.assertIsNone(self.anfrage(None), "a start without an effort stays valid (no option)")
        for wert in ("minimal", "medium", "high", "xhigh", "max"):
            with self.subTest(wert=wert):
                self.assertEqual(self.anfrage(wert), "start.effort_grenze")

    def test_the_reference_agrees_with_the_expectation_of_the_case(self):
        efforts = self.erwartet["efforts"]
        self.assertIn({"harness": "copilot", "route": "copilot", "modell": "gpt-6-luna", "erlaubt": ["none", "low"]}, efforts)
        for e in efforts:
            with self.subTest(eintrag=e):
                self.assertEqual(self.start.erlaubte_efforts(self.profil, e["harness"], e["route"], e["modell"]), e["erlaubt"])

    def test_the_route_copilot_carries_no_fixed_model(self):
        route = next(r for r in self.profil["routen"] if r["schluessel"] == "copilot")
        self.assertNotIn("modell", route)
        # another model of the list passes stage 15 (no start.modell_route); the limit of gpt-6-luna does not apply to it
        self.assertIsNone(self.anfrage(None, modell="gpt-4.1"))
        self.assertEqual(self.start.erlaubte_efforts(self.profil, "copilot", "copilot", "gpt-4.1"), [])
        mit = json.loads(json.dumps(self.profil))
        next(r for r in mit["routen"] if r["schluessel"] == "copilot")["modell"] = "gpt-6-luna"
        self.assertEqual(self.anfrage(None, mit, modell="gpt-4.1"), "start.modell_route", "counter check: a fixed model binds")

    def test_counter_check_without_the_block_none_ends_with_the_effort_limit(self):
        ohne = json.loads(json.dumps(self.profil))
        ohne.pop("effort", None)
        self.assertEqual(self.anfrage("none", ohne), "start.effort_grenze")
        self.assertIsNone(self.anfrage(None, ohne))


class Kreuzbau(unittest.TestCase):
    """The reader of the cross-build gate, rust/paket/kreuzbau-crates.py (contract paket, "Lieferumfang Windows und Kreuzbau-Tor").
    It runs against a small synthetic workspace of path crates that `cargo metadata --offline --locked` reads for the target of
    Windows. Needs `cargo` on the path (no network, no build). Every failure ends with an exit code other than 0 and an empty
    standard output; the gate treats an empty output as red as well."""

    LESER = os.path.join(HIER, "kreuzbau-crates.py")
    LISTE = """# synthetic list
programm bin/a.exe bin:a:a-prog
dienst bin/e.exe bin:e:e-prog
daten lizenzen/sbom.cdx.json erzeugt:sbom
programm bin/x.exe datei:crates/a/NOTICE
programm lib/bun/bun.exe fremd:bun:1.4.4:cb1d8e6564e655e49d30cead359750a1cbbd12f42651caa4b62244d7bd93c244
"""
    FREMD = re.compile(r"^fremd:([a-z0-9][a-z0-9._-]{0,63}):([0-9A-Za-z.+-]{1,64}):([0-9a-f]{64})$")

    @staticmethod
    def crate(name, abhaengig="", binaer=None):
        text = f'[package]\nname = "{name}"\nversion = "0.1.0"\nedition = "2021"\n[lib]\npath = "src/lib.rs"\n{abhaengig}'
        if binaer:
            text += f'[[bin]]\nname = "{binaer}"\npath = "src/main.rs"\n'
        return text

    def schreiben(self, pfad, text):
        voll = os.path.join(self.rust, pfad)
        os.makedirs(os.path.dirname(voll), exist_ok=True)
        with open(voll, "w", encoding="utf-8") as f:
            f.write(text)

    def setUp(self):
        self.wurzel = tempfile.mkdtemp(prefix="wb-kreuzbau-test-")
        self.rust = os.path.join(self.wurzel, "rust")
        self.schreiben("Cargo.toml", '[workspace]\nresolver = "2"\nmembers = ["crates/*"]\n')
        # a: the program; needs b (normal) and w (only for Windows), dev-needs d, needs u only under Unix; b needs c
        self.schreiben(os.path.join("crates", "a", "Cargo.toml"), self.crate(
            "a", '[dependencies]\nb = { path = "../b" }\n[dev-dependencies]\nd = { path = "../d" }\n'
                 "[target.'cfg(windows)'.dependencies]\nw = { path = \"../w\" }\n"
                 "[target.'cfg(unix)'.dependencies]\nu = { path = \"../u\" }\n", "a-prog"))
        self.schreiben(os.path.join("crates", "b", "Cargo.toml"), self.crate("b", '[dependencies]\nc = { path = "../c" }\n'))
        self.schreiben(os.path.join("crates", "e", "Cargo.toml"), self.crate("e", '[build-dependencies]\nf = { path = "../f" }\n', "e-prog"))
        for name in ("c", "d", "f", "u", "w", "z"):
            self.schreiben(f"crates/{name}/Cargo.toml", self.crate(name))
        for name in ("a", "b", "c", "d", "e", "f", "u", "w", "z"):
            self.schreiben(f"crates/{name}/src/lib.rs", "")
        self.schreiben(os.path.join("crates", "a", "src", "main.rs"), "fn main() {}\n")
        self.schreiben(os.path.join("crates", "e", "src", "main.rs"), "fn main() {}\n")
        self.schreiben("paket/windows-x64/lieferumfang.txt", self.LISTE)
        shutil.copy(self.LESER, os.path.join(self.rust, "paket"))
        lock = subprocess.run(["cargo", "generate-lockfile", "--offline"], cwd=self.rust, capture_output=True, check=False)
        self.assertEqual(lock.returncode, 0, lock.stderr.decode())

    def tearDown(self):
        shutil.rmtree(self.wurzel, ignore_errors=True)

    def lauf(self, *argumente, leser=None, env=None):
        return subprocess.run([sys.executable, "-I", leser or os.path.join(self.rust, "paket", "kreuzbau-crates.py"), *argumente],
                              capture_output=True, text=True, check=False, env=env)

    def rot(self, ergebnis, teil=None):
        self.assertNotEqual(ergebnis.returncode, 0)
        self.assertEqual(ergebnis.stdout, "", "nothing on standard output unless the exit code is 0")
        if teil:
            self.assertIn(teil, ergebnis.stderr)

    def test_output_is_the_sorted_closure_of_the_bin_sources(self):
        ergebnis = self.lauf("windows-x64")
        self.assertEqual(ergebnis.returncode, 0, ergebnis.stderr)
        # a and e (the programs), b and c (normal dependencies), f (build dependency), w (dependency for Windows only); not d (dev),
        # not u (Unix only), not z (nobody needs it)
        self.assertEqual(ergebnis.stdout, "a\nb\nc\ne\nf\nw\n")
        self.assertEqual(ergebnis.stderr, "")

    def test_the_reader_asks_cargo_for_the_target_msvc(self):
        # contract paket, "Der Leser": the target of windows-x64 is x86_64-pc-windows-msvc (the binding gate). A stand-in cargo
        # records its arguments and fails, so the reader ends with 70 and the recorded call shows the filter.
        attrappe = os.path.join(self.wurzel, "attrappe")
        os.makedirs(attrappe)
        aufruf = os.path.join(self.wurzel, "aufruf.txt")
        cargo = os.path.join(attrappe, "cargo")
        with open(cargo, "w", encoding="utf-8") as f:
            f.write(f'#!/bin/sh\nprintf "%s\\n" "$@" > "{aufruf}"\nexit 1\n')
        os.chmod(cargo, 0o755)
        ergebnis = self.lauf("windows-x64", env={"PATH": attrappe + os.pathsep + "/usr/bin:/bin"})
        self.rot(ergebnis, "cargo metadata scheitert")
        self.assertEqual(ergebnis.returncode, 70)
        argumente = lesen(aufruf).split("\n")[:-1]
        self.assertEqual(argumente, ["metadata", "--format-version", "1", "--offline", "--locked",
                                     "--filter-platform", "x86_64-pc-windows-msvc"])

    def test_a_dependency_only_for_msvc_counts_and_one_only_for_gnu_does_not(self):
        # with the real cargo: e needs z only under target_env msvc and c only under target_env gnu
        self.schreiben(os.path.join("crates", "e", "Cargo.toml"), self.crate(
            "e", '[build-dependencies]\nf = { path = "../f" }\n'
                 "[target.'cfg(target_env = \"msvc\")'.dependencies]\nz = { path = \"../z\" }\n"
                 "[target.'cfg(target_env = \"gnu\")'.dependencies]\nc = { path = \"../c\" }\n", "e-prog"))
        lock = subprocess.run(["cargo", "generate-lockfile", "--offline"], cwd=self.rust, capture_output=True, check=False)
        self.assertEqual(lock.returncode, 0, lock.stderr.decode())
        self.schreiben("paket/windows-x64/lieferumfang.txt", "programm bin/e.exe bin:e:e-prog\n")
        ergebnis = self.lauf("windows-x64")
        self.assertEqual((ergebnis.returncode, ergebnis.stdout, ergebnis.stderr), (0, "e\nf\nz\n", ""))

    def modellweg_crate(self):
        # the program modellweg (the one entry of PROGRAMM_ZIELE, target gnu): needs c only under target_env gnu and z only under msvc
        self.schreiben(os.path.join("crates", "mw", "Cargo.toml"), self.crate(
            "mw", "[target.'cfg(target_env = \"msvc\")'.dependencies]\nz = { path = \"../z\" }\n"
                  "[target.'cfg(target_env = \"gnu\")'.dependencies]\nc = { path = \"../c\" }\n", "modellweg"))
        self.schreiben(os.path.join("crates", "mw", "src", "lib.rs"), "")
        self.schreiben(os.path.join("crates", "mw", "src", "main.rs"), "fn main() {}\n")
        lock = subprocess.run(["cargo", "generate-lockfile", "--offline"], cwd=self.rust, capture_output=True, check=False)
        self.assertEqual(lock.returncode, 0, lock.stderr.decode())

    def test_the_program_modellweg_walks_the_graph_of_gnu(self):
        # contract paket, "Ziel je Programm": each program counts the dependencies of its own target
        self.modellweg_crate()
        self.schreiben("paket/windows-x64/lieferumfang.txt", "programm bin/modellweg.exe bin:mw:modellweg\n")
        ergebnis = self.lauf("windows-x64")
        self.assertEqual((ergebnis.returncode, ergebnis.stdout, ergebnis.stderr), (0, "c\nmw\n", ""))
        # with an msvc program beside it the output is the union; e needs z only under msvc, so z comes back through e
        self.schreiben("paket/windows-x64/lieferumfang.txt", "programm bin/modellweg.exe bin:mw:modellweg\nprogramm bin/e.exe bin:e:e-prog\n")
        self.schreiben(os.path.join("crates", "e", "Cargo.toml"), self.crate(
            "e", "[target.'cfg(target_env = \"msvc\")'.dependencies]\nz = { path = \"../z\" }\n", "e-prog"))
        lock = subprocess.run(["cargo", "generate-lockfile", "--offline"], cwd=self.rust, capture_output=True, check=False)
        self.assertEqual(lock.returncode, 0, lock.stderr.decode())
        ergebnis = self.lauf("windows-x64")
        self.assertEqual((ergebnis.returncode, ergebnis.stdout, ergebnis.stderr), (0, "c\ne\nmw\nz\n", ""))

    def test_the_reader_asks_cargo_for_each_target_of_a_program(self):
        # a stand-in cargo records every call and answers with an empty graph, so the reader ends with 70 after the first call
        attrappe = os.path.join(self.wurzel, "attrappe")
        os.makedirs(attrappe)
        aufruf = os.path.join(self.wurzel, "aufruf.txt")
        with open(os.path.join(attrappe, "cargo"), "w", encoding="utf-8") as f:
            f.write(f'#!/bin/sh\nprintf "%s\\n" "$*" >> "{aufruf}"\nexit 1\n')
        os.chmod(os.path.join(attrappe, "cargo"), 0o755)
        self.schreiben("paket/windows-x64/lieferumfang.txt", "programm bin/modellweg.exe bin:mw:modellweg\n")
        ergebnis = self.lauf("windows-x64", env={"PATH": attrappe + os.pathsep + "/usr/bin:/bin"})
        self.rot(ergebnis, "cargo metadata scheitert")
        self.assertEqual(lesen(aufruf), "metadata --format-version 1 --offline --locked --filter-platform x86_64-pc-windows-gnu\n")

    def test_programme_prints_crate_program_and_target_without_cargo(self):
        self.schreiben("paket/windows-x64/lieferumfang.txt", self.LISTE + "programm bin/modellweg.exe bin:mw:modellweg\n")
        leer = os.path.join(self.wurzel, "ohne-cargo")
        os.makedirs(leer)
        ergebnis = self.lauf("--programme", "windows-x64", env={"PATH": leer})
        self.assertEqual((ergebnis.returncode, ergebnis.stderr), (0, ""))
        self.assertEqual(ergebnis.stdout, "a a-prog x86_64-pc-windows-msvc\ne e-prog x86_64-pc-windows-msvc\n"
                                          "mw modellweg x86_64-pc-windows-gnu\n")
        for argumente in (("--programme",), ("--programme", "macos-arm64"), ("--programme", "windows-x64", "x"),
                          ("windows-x64", "--programme"), ("--programm", "windows-x64")):
            with self.subTest(argumente=argumente):
                self.rot(self.lauf(*argumente))
        self.schreiben("paket/windows-x64/lieferumfang.txt", "programm bin/a.exe quelle:a\n")
        self.rot(self.lauf("--programme", "windows-x64"), "ohne bekannte Form")

    def test_the_real_list_names_modellweg_as_the_one_gnu_program(self):
        ergebnis = self.lauf("--programme", "windows-x64", leser=self.LESER)
        self.assertEqual(ergebnis.returncode, 0, ergebnis.stderr)
        zeilen = [z.split(" ") for z in ergebnis.stdout.splitlines()]
        self.assertIn(["modellweg", "modellweg", "x86_64-pc-windows-gnu"], zeilen)
        self.assertEqual([z for z in zeilen if z[2] != "x86_64-pc-windows-msvc"], [["modellweg", "modellweg", "x86_64-pc-windows-gnu"]])

    def test_a_source_that_is_not_bin_adds_no_crate(self):
        self.schreiben("paket/windows-x64/lieferumfang.txt", "programm bin/e.exe bin:e:e-prog\ndaten lizenzen/sbom.cdx.json erzeugt:sbom\n")
        ergebnis = self.lauf("windows-x64")
        self.assertEqual((ergebnis.returncode, ergebnis.stdout), (0, "e\nf\n"))

    def test_a_foreign_source_adds_no_crate(self):
        # the list of setUp holds a `fremd:` line; with only that line and one program the output is the program alone
        fremd = "programm lib/bun/bun.exe fremd:bun:1.4.4:" + "0" * 64 + "\n"
        self.schreiben("paket/windows-x64/lieferumfang.txt", fremd + "programm bin/e.exe bin:e:e-prog\n")
        ergebnis = self.lauf("windows-x64")
        self.assertEqual((ergebnis.returncode, ergebnis.stdout, ergebnis.stderr), (0, "e\nf\n", ""))
        # a list with only foreign files names no program: red as an empty list
        self.schreiben("paket/windows-x64/lieferumfang.txt", fremd)
        self.rot(self.lauf("windows-x64"), "kein Programm")

    def test_a_malformed_foreign_source_is_red(self):
        gut = "0" * 64
        for quelle in (f"fremd:bun:1.4.4:{gut[:-1]}", f"fremd:bun:1.4.4:{gut}0", f"fremd:bun:1.4.4:{'A' * 64}",
                       f"fremd:Bun:1.4.4:{gut}", f"fremd:bun::{gut}", f"fremd::1.4.4:{gut}", "fremd:bun:1.4.4",
                       f"fremd:bun:1.4.4:{gut}:x", f"fremd:bun:1.4/4:{gut}", f"fremde:bun:1.4.4:{gut}"):
            with self.subTest(quelle=quelle):
                self.assertIsNone(self.FREMD.match(quelle), "the test pattern agrees with the reader")
                self.schreiben("paket/windows-x64/lieferumfang.txt", f"programm bin/e.exe bin:e:e-prog\nprogramm lib/b.exe {quelle}\n")
                self.rot(self.lauf("windows-x64"), "ohne bekannte Form")

    def test_the_real_list_and_its_crates_exist_in_the_tree(self):
        sys.path.insert(0, os.path.join(RUST, "spec", "paket"))
        try:
            import referenz
        finally:
            sys.path.pop(0)
        text = lesen(os.path.join(HIER, "windows-x64", "lieferumfang.txt"))
        # the reference of the contract does not know the source `fremd:` yet (contract paket, "Gelieferte Laufzeit Bun fuer pi
        # (Windows)", OPEN); it reads the other lines, and the foreign lines are checked here against the form of the reader
        fremde, andere = [], []
        for z in text.split("\n"):
            teile = z.split()
            if not z.startswith("#") and len(teile) == 3 and teile[2].startswith("fremd:"):
                fremde.append(tuple(teile))
            else:
                andere.append(z)
        for art, ziel, quelle in fremde:
            self.assertRegex(quelle, self.FREMD)
            self.assertTrue(referenz.pfad_gut(ziel, "windows-x64"), ziel)
            self.assertIn(art, ("programm", "lizenz"), ziel)
        self.assertIn(("programm", "lib/bun/bun.exe",
                       "fremd:bun:1.4.4:cb1d8e6564e655e49d30cead359750a1cbbd12f42651caa4b62244d7bd93c244"), fremde,
                      "the runtime Bun of pi is listed with its version and the sha256 of bun.exe")
        zeilen = referenz.liste_lesen("\n".join(andere), "windows-x64")
        self.assertTrue(zeilen)
        zeilen = zeilen + fremde
        for art, ziel, quelle in zeilen:
            if quelle.startswith("bin:"):
                _, crate, programm = quelle.split(":")
                self.assertTrue(os.path.isfile(os.path.join(RUST, "crates", crate, "Cargo.toml")), quelle)
                self.assertTrue(ziel.endswith(".exe"), ziel)
        self.assertEqual(len({ziel for _, ziel, _ in zeilen}), len(zeilen), "no target twice")

    def test_missing_list_is_red(self):
        os.remove(os.path.join(self.rust, "paket", "windows-x64", "lieferumfang.txt"))
        self.rot(self.lauf("windows-x64"), "nicht lesbar")

    def test_empty_list_is_red(self):
        for text in ("", "# only a comment\n\n", "daten lizenzen/sbom.cdx.json erzeugt:sbom\n"):
            with self.subTest(text=text):
                self.schreiben("paket/windows-x64/lieferumfang.txt", text)
                self.rot(self.lauf("windows-x64"), "kein Programm")

    def test_unknown_crate_in_a_source_is_red(self):
        self.schreiben("paket/windows-x64/lieferumfang.txt", self.LISTE + "programm bin/q.exe bin:gibtsnicht:q\n")
        self.rot(self.lauf("windows-x64"), "gibtsnicht")

    def test_unknown_program_of_a_known_crate_is_red(self):
        self.schreiben("paket/windows-x64/lieferumfang.txt", "programm bin/a.exe bin:a:anderes\n")
        self.rot(self.lauf("windows-x64"), "kein Programm anderes")

    def test_a_crate_that_is_no_member_of_the_workspace_is_red(self):
        os.makedirs(os.path.join(self.rust, "fremd", "src"))
        self.schreiben("fremd/Cargo.toml", self.crate("fremd", binaer="fremd"))
        self.schreiben("fremd/src/main.rs", "fn main() {}\n")
        self.schreiben("paket/windows-x64/lieferumfang.txt", "programm bin/f.exe bin:fremd:fremd\n")
        self.rot(self.lauf("windows-x64"), "fremd")

    def test_malformed_lines_are_red(self):
        for zeile in ("programm bin/a.exe\n", "programm bin/a.exe bin:a:a-prog extra\n", "programm bin/a.exe quelle:a\n"):
            with self.subTest(zeile=zeile):
                self.schreiben("paket/windows-x64/lieferumfang.txt", zeile)
                self.rot(self.lauf("windows-x64"))

    def test_cargo_failure_is_red(self):
        os.remove(os.path.join(self.rust, "Cargo.lock"))
        ergebnis = self.lauf("windows-x64")
        self.rot(ergebnis, "cargo metadata scheitert")
        self.assertEqual(ergebnis.returncode, 70)

    def test_wrong_call_is_red(self):
        for argumente in ((), ("windows-x64", "extra"), ("macos-arm64",), ("../windows-x64",)):
            with self.subTest(argumente=argumente):
                self.rot(self.lauf(*argumente))


def modul_laden(name, pfad):
    import importlib.util
    spec = importlib.util.spec_from_file_location(name, pfad)
    modul = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(modul)
    return modul


SHA_A, SHA_B, SHA_C, SHA_Q = "a" * 64, "b" * 64, "c" * 64, "d" * 64


class FremdLizenzen(unittest.TestCase):
    """The checker of the delivered foreign files, `bau.py fremd` (contract paket, "Gelieferte Laufzeit Bun fuer pi (Windows)", "Liste
    fuer gelieferte Fremddateien"). It runs on a small synthetic tree with the real licence list. Every case has its counter-case:
    the green start state, and the same state with the one change that makes the case red (GPL, an unknown licence, LGPL without
    "unchanged, delivered separately", a missing text)."""

    LIEFERUMFANG = (f"programm lib/x/x.exe fremd:x:1.0:{SHA_A}\n"
                    f"lizenz lizenzen/x/mit.txt fremd:x-mit:1.0:{SHA_B}\n"
                    f"lizenz lizenzen/x/lgpl.txt fremd:x-lgpl:1.0:{SHA_C}\n"
                    "lizenz lizenzen/x/hinweis.txt datei:paket/windows-x64/hinweis.txt\n"
                    "lizenz lizenzen/drittkomponenten.txt datei:paket/windows-x64/drittkomponenten.txt\n")
    VERZEICHNIS = ("P | x | 1.0 | unveraendert=ja | getrennt=ja | hinweis=lizenzen/x/hinweis.txt | quellen=x-src.tar.gz\n"
                   "T | x | core | 1.0 | MIT | x-mit | https://example.org/mit\n"
                   "T | x | lib | 1.0 | LGPL-2.1-or-later | x-lgpl | https://example.org/lgpl\n")
    QUELLEN = f"Q | x-src.tar.gz | https://example.org/x.tar.gz | {SHA_Q} | 10 | sources of x\n"

    @classmethod
    def setUpClass(cls):
        cls.bau = modul_laden("bau_fremd", BAU)

    def schreiben(self, pfad, text):
        voll = os.path.join(self.rust, pfad)
        os.makedirs(os.path.dirname(voll), exist_ok=True)
        with open(voll, "w", encoding="utf-8") as f:
            f.write(text)

    def setUp(self):
        self.wurzel = tempfile.mkdtemp(prefix="wb-fremd-test-")
        self.rust = os.path.join(self.wurzel, "rust")
        os.makedirs(os.path.join(self.rust, "paket", "windows-x64"))
        shutil.copy(os.path.join(HIER, "fremd-lizenzen.txt"), os.path.join(self.rust, "paket", "fremd-lizenzen.txt"))
        self.schreiben("paket/windows-x64/lieferumfang.txt", self.LIEFERUMFANG)
        self.schreiben("paket/windows-x64/fremd-verzeichnis.txt", self.VERZEICHNIS)
        self.schreiben("paket/windows-x64/fremd-quellen.txt", self.QUELLEN)

    def tearDown(self):
        shutil.rmtree(self.wurzel, ignore_errors=True)

    def codes(self):
        return sorted({p[0] for p in self.bau.fremd_pruefen(self.rust)})

    def verzeichnis(self, alt, neu):
        self.assertIn(alt, self.VERZEICHNIS)
        self.schreiben("paket/windows-x64/fremd-verzeichnis.txt", self.VERZEICHNIS.replace(alt, neu))

    def test_the_start_state_is_green(self):
        self.assertEqual(self.bau.fremd_pruefen(self.rust), [])

    def test_a_platform_without_foreign_lines_needs_no_list(self):
        self.schreiben("paket/windows-x64/lieferumfang.txt", "programm bin/a.exe bin:a:a-prog\n")
        for datei in ("paket/fremd-lizenzen.txt", "paket/windows-x64/fremd-verzeichnis.txt", "paket/windows-x64/fremd-quellen.txt"):
            os.remove(os.path.join(self.rust, datei))
        self.assertEqual(self.bau.fremd_pruefen(self.rust), [])

    def test_gpl_and_agpl_are_red_even_when_the_list_lacks_the_id(self):
        for lizenz in ("GPL-3.0-or-later", "GPL-2.0-only", "AGPL-3.0-only", "LGPL-3.0-or-later", "GPL-2.0-with-classpath-exception",
                       "GPL-3.0-only WITH Classpath-exception-2.0", "AGPL-1.0-only", "LGPL-3.0-only"):
            with self.subTest(lizenz=lizenz):
                self.verzeichnis("| MIT | x-mit |", f"| {lizenz} | x-mit |")
                self.assertEqual(self.codes(), ["lizenz_verboten"])
        self.verzeichnis("| MIT | x-mit |", "| MIT | x-mit |")
        self.assertEqual(self.codes(), [], "counter-case: the start state")

    def test_gpl_beside_a_free_alternative_is_allowed_but_not_beside_a_second_part(self):
        # `OR`: one allowed side is enough (zstd offers BSD or GPL); `AND`: both sides must be allowed
        for lizenz, codes in (("BSD-3-Clause OR GPL-2.0-only", []), ("GPL-2.0-only OR MIT", []), ("MIT AND GPL-2.0-only", ["lizenz_verboten"]),
                              ("MIT OR GPL-3.0-only AND ISC", []), ("(MIT OR GPL-3.0-only) AND GPL-2.0-only", ["lizenz_verboten"]),
                              ("(MIT OR ISC) AND (Zlib OR GPL-2.0-only)", [])):
            with self.subTest(lizenz=lizenz):
                self.verzeichnis("| MIT | x-mit |", f"| {lizenz} | x-mit |")
                self.assertEqual(self.codes(), codes)

    def test_an_unknown_licence_is_red_and_known_after_it_is_listed(self):
        self.verzeichnis("| MIT | x-mit |", "| FooLicense-1.0 | x-mit |")
        self.assertEqual(self.codes(), ["lizenz_unbekannt"])
        self.verzeichnis("| MIT | x-mit |", "| Apache-2.0 WITH Foo-exception | x-mit |")
        self.assertEqual(self.codes(), ["lizenz_unbekannt"], "an exception that is not listed is unknown, the base id alone does not carry it")
        with open(os.path.join(self.rust, "paket", "fremd-lizenzen.txt"), "a", encoding="utf-8") as f:
            f.write("FooLicense-1.0 | frei | vorschlag | | test\n")
        self.verzeichnis("| MIT | x-mit |", "| FooLicense-1.0 | x-mit |")
        self.assertEqual(self.codes(), [], "counter-case: listed")

    def test_an_undecided_licence_is_red_with_its_own_code(self):
        # no line of the real list is undecided any more; a list line of the class `offen` is red
        with open(os.path.join(self.rust, "paket", "fremd-lizenzen.txt"), "a", encoding="utf-8") as f:
            f.write("FooOpen-1.0 | offen | vorschlag | | test\n")
        self.verzeichnis("| MIT | x-mit |", "| FooOpen-1.0 | x-mit |")
        self.assertEqual(self.codes(), ["lizenz_offen"])
        self.verzeichnis("| MIT | x-mit |", "| MIT | x-mit |")
        self.assertEqual(self.codes(), [], "counter-case: the start state")

    def test_the_licence_with_a_listed_exception_is_allowed(self):
        self.verzeichnis("| MIT | x-mit |", "| Apache-2.0 WITH LLVM-exception | x-mit |")
        self.assertEqual(self.codes(), [])

    def test_an_expression_that_is_no_spdx_expression_is_red(self):
        for lizenz in ("MIT OR", "(MIT", "MIT AND AND ISC", "MIT WITH", "MIT)", "OR MIT", "MIT; ISC", "MIT ISC"):
            with self.subTest(lizenz=lizenz):
                self.verzeichnis("| MIT | x-mit |", f"| {lizenz} | x-mit |")
                self.assertEqual(self.codes(), ["lizenz_ausdruck"])

    def test_lgpl_needs_every_condition_and_each_missing_one_is_red(self):
        p = "P | x | 1.0 | unveraendert=ja | getrennt=ja | hinweis=lizenzen/x/hinweis.txt | quellen=x-src.tar.gz\n"
        for neu in ("P | x | 1.0 | unveraendert=nein | getrennt=ja | hinweis=lizenzen/x/hinweis.txt | quellen=x-src.tar.gz\n",
                    "P | x | 1.0 | getrennt=ja | hinweis=lizenzen/x/hinweis.txt | quellen=x-src.tar.gz\n",
                    "P | x | 1.0 | unveraendert=ja | getrennt=nein | hinweis=lizenzen/x/hinweis.txt | quellen=x-src.tar.gz\n",
                    "P | x | 1.0 | unveraendert=ja | getrennt=ja | hinweis=lizenzen/x/fehlt.txt | quellen=x-src.tar.gz\n",
                    "P | x | 1.0 | unveraendert=ja | getrennt=ja | quellen=x-src.tar.gz\n",
                    "P | x | 1.0 | unveraendert=ja | getrennt=ja | hinweis=lizenzen/x/hinweis.txt\n",
                    "P | x | 1.0 | unveraendert=ja | getrennt=ja | hinweis=lizenzen/x/hinweis.txt | quellen=gibts-nicht.tar.gz\n"):
            with self.subTest(neu=neu):
                self.verzeichnis(p, neu)
                self.assertEqual(self.codes(), ["schwach_bedingung"])
        self.verzeichnis(p, p)
        self.assertEqual(self.codes(), [], "counter-case: all conditions")

    def test_lgpl_is_no_problem_when_the_part_is_free(self):
        # the conditions bind only the parts under LGPL: a program without LGPL parts needs no notice of replacement
        text = self.VERZEICHNIS.replace("| LGPL-2.1-or-later |", "| MIT |").replace(
            "P | x | 1.0 | unveraendert=ja | getrennt=ja | hinweis=lizenzen/x/hinweis.txt | quellen=x-src.tar.gz\n",
            "P | x | 1.0 | unveraendert=nein | getrennt=nein\n")
        self.assertNotEqual(text, self.VERZEICHNIS)
        self.assertNotIn("LGPL", text)
        self.assertIn("unveraendert=nein", text)
        self.schreiben("paket/windows-x64/fremd-verzeichnis.txt", text)
        self.assertEqual(self.codes(), [], "the text of the LGPL line stays used, so no unused text")

    def test_lgpl_2_0_and_2_1_are_allowed_and_3_0_is_not(self):
        for lizenz, codes in (("LGPL-2.0-only", []), ("LGPL-2.0-or-later", []), ("LGPL-2.1-only", []), ("LGPL-2.1-or-later", []),
                              ("LGPL-3.0-only", ["lizenz_verboten"]), ("LGPL-3.0-or-later", ["lizenz_verboten"])):
            with self.subTest(lizenz=lizenz):
                self.verzeichnis("| LGPL-2.1-or-later |", f"| {lizenz} |")
                self.assertEqual(self.codes(), codes)

    def test_a_text_that_is_not_in_the_positive_list_is_red(self):
        self.verzeichnis("| MIT | x-mit |", "| MIT | x-ohne-zeile |")
        self.assertEqual(self.codes(), ["text_fehlt", "text_unbenutzt"])

    def test_a_dash_for_the_text_is_allowed_for_public_domain_only(self):
        self.verzeichnis("| MIT | x-mit |", "| MIT | - |")
        self.assertIn("text_fehlt", self.codes())
        self.verzeichnis("| MIT | x-mit |", "| LicenseRef-public-domain | - |")
        self.assertEqual(self.codes(), ["text_unbenutzt"], "the dash is allowed; the text line of MIT is now unused")

    def test_a_text_line_that_no_part_uses_is_red(self):
        self.schreiben("paket/windows-x64/lieferumfang.txt", self.LIEFERUMFANG + f"lizenz lizenzen/x/alt.txt fremd:x-alt:1.0:{SHA_A}\n")
        self.assertEqual(self.codes(), ["text_unbenutzt"])

    def test_a_text_outside_the_licence_folder_is_red(self):
        self.schreiben("paket/windows-x64/lieferumfang.txt", self.LIEFERUMFANG.replace("lizenzen/x/mit.txt", "bin/x/mit.txt"))
        self.assertEqual(self.codes(), ["text_fehlt"])

    def test_a_program_without_a_register_entry_is_red(self):
        self.schreiben("paket/windows-x64/fremd-verzeichnis.txt", "\n".join(self.VERZEICHNIS.split("\n")[1:]))
        self.assertIn("ohne_verzeichnis", self.codes())
        self.schreiben("paket/windows-x64/lieferumfang.txt", self.LIEFERUMFANG.replace("fremd:x:1.0", "fremd:x:2.0"))
        self.schreiben("paket/windows-x64/fremd-verzeichnis.txt", self.VERZEICHNIS)
        self.assertEqual(self.codes(), ["ohne_verzeichnis"], "another version than the register names")

    def test_a_program_without_parts_and_parts_without_a_program_are_red(self):
        self.schreiben("paket/windows-x64/fremd-verzeichnis.txt", self.VERZEICHNIS.split("T | x | core")[0])
        self.assertEqual(self.codes(), ["text_unbenutzt", "verzeichnis_leer"])
        self.schreiben("paket/windows-x64/fremd-verzeichnis.txt", self.VERZEICHNIS + "T | y | core | 1 | MIT | x-mit | u\n")
        self.assertEqual(self.codes(), ["verzeichnis_ohne_programm"])

    def test_a_malformed_source_and_a_double_name_are_red(self):
        self.schreiben("paket/windows-x64/lieferumfang.txt", self.LIEFERUMFANG.replace(SHA_B, SHA_B[:-1]))
        self.assertIn("form", self.codes())
        self.schreiben("paket/windows-x64/lieferumfang.txt", self.LIEFERUMFANG + f"lizenz lizenzen/x/zwei.txt fremd:x-mit:1.0:{SHA_B}\n")
        self.assertIn("name_doppelt", self.codes())

    def test_a_missing_list_file_is_red(self):
        for datei in ("paket/fremd-lizenzen.txt", "paket/windows-x64/fremd-verzeichnis.txt", "paket/windows-x64/fremd-quellen.txt"):
            with self.subTest(datei=datei):
                voll = os.path.join(self.rust, datei)
                with open(voll, encoding="utf-8") as f:
                    inhalt = f.read()
                os.remove(voll)
                self.assertIn("liste_fehlt", self.codes())
                with open(voll, "w", encoding="utf-8") as f:
                    f.write(inhalt)
                self.assertEqual(self.codes(), [], "counter-case: restored")

    def test_a_malformed_source_archive_is_red(self):
        for q in (f"Q | x-src.tar.gz | http://example.org/x.tar.gz | {SHA_Q} | 10 | s\n", f"Q | x-src.tar.gz | https://e.org/x | {SHA_Q[:-1]} | 10 | s\n",
                  f"Q | x-src.tar.gz | https://e.org/x | {SHA_Q} | zehn | s\n", f"Q | x-src.tar.gz | https://e.org/x | {SHA_Q} | 10\n"):
            with self.subTest(q=q):
                self.schreiben("paket/windows-x64/fremd-quellen.txt", q)
                self.assertIn("quelle_form", self.codes())

    def test_the_crates_are_checked_like_the_parts(self):
        c = "C | x | serde | 1.0.228 | MIT OR Apache-2.0 | " + SHA_A + "\n"
        self.schreiben("paket/windows-x64/fremd-crates.txt", c)
        self.assertEqual(self.codes(), ["text_fehlt"], "crates need the collected text (crates=<name>)")
        self.verzeichnis("quellen=x-src.tar.gz\nT", "quellen=x-src.tar.gz | crates=x-mit\nT")
        self.assertEqual(self.codes(), [], "counter-case: the collected text is a line of the positive list")
        for zeile, code in (("C | x | bad | 1.0 | GPL-3.0-only | " + SHA_A + "\n", "lizenz_verboten"),
                            ("C | x | bad | 1.0 | FooLicense-1.0 | " + SHA_A + "\n", "lizenz_unbekannt"),
                            ("C | x | bad | 1.0 | LGPL-2.1-or-later | " + SHA_A + "\n", "schwach_bedingung"),
                            ("C | x | bad | 1.0 | MIT | " + SHA_A[:-1] + "\n", "liste_form"),
                            ("C | x | serde | 1.0.228 | MIT | " + SHA_A + "\n", "crates_doppelt"),
                            ("C | y | bad | 1.0 | MIT | " + SHA_A + "\n", "verzeichnis_ohne_programm")):
            with self.subTest(zeile=zeile):
                self.schreiben("paket/windows-x64/fremd-crates.txt", c + zeile)
                self.assertIn(code, self.codes())

    def test_mpl_is_weak_copyleft_with_the_conditions_of_lgpl(self):
        # MPL-2.0 in place of the LGPL line: the same four conditions, each missing one is red, all of them green
        p = "P | x | 1.0 | unveraendert=ja | getrennt=ja | hinweis=lizenzen/x/hinweis.txt | quellen=x-src.tar.gz\n"
        mpl = self.VERZEICHNIS.replace("| LGPL-2.1-or-later |", "| MPL-2.0 |")
        self.assertIn("MPL-2.0", mpl)
        self.schreiben("paket/windows-x64/fremd-verzeichnis.txt", mpl)
        self.assertEqual(self.codes(), [], "counter-case: all conditions")
        for neu in ("P | x | 1.0 | unveraendert=nein | getrennt=ja | hinweis=lizenzen/x/hinweis.txt | quellen=x-src.tar.gz\n",
                    "P | x | 1.0 | unveraendert=ja | getrennt=nein | hinweis=lizenzen/x/hinweis.txt | quellen=x-src.tar.gz\n",
                    "P | x | 1.0 | unveraendert=ja | getrennt=ja | quellen=x-src.tar.gz\n",
                    "P | x | 1.0 | unveraendert=ja | getrennt=ja | hinweis=lizenzen/x/hinweis.txt\n"):
            with self.subTest(neu=neu):
                self.schreiben("paket/windows-x64/fremd-verzeichnis.txt", mpl.replace(p, neu))
                self.assertEqual(self.codes(), ["schwach_bedingung"])

    def test_mpl_as_an_alternative_needs_no_conditions(self):
        self.verzeichnis("| MIT | x-mit |", "| MPL-2.0 OR MIT | x-mit |")
        self.assertEqual(self.codes(), [])
        self.verzeichnis("| MIT | x-mit |", "| MPL-2.0 AND MIT | x-mit |")
        self.assertEqual(self.codes(), [], "the conditions of the start state hold, so `AND` is allowed as well")
        self.verzeichnis("| MIT | x-mit |", "| MPL-2.0 AND GPL-2.0-only | x-mit |")
        self.assertEqual(self.codes(), ["lizenz_verboten"])

    CRATE_P = "P | x | 1.0 | unveraendert=ja | getrennt=ja | hinweis=lizenzen/x/hinweis.txt | quellen=x-src.tar.gz | crates=x-mit\n"

    def crate_mpl(self, c, quellen=None, p=None):
        """The start state plus one crate line, the source line `quellen` (a text) and the record P `p`."""
        self.schreiben("paket/windows-x64/fremd-crates.txt", c)
        self.schreiben("paket/windows-x64/fremd-verzeichnis.txt", self.VERZEICHNIS.replace(
            "P | x | 1.0 | unveraendert=ja | getrennt=ja | hinweis=lizenzen/x/hinweis.txt | quellen=x-src.tar.gz\n", p or self.CRATE_P))
        self.schreiben("paket/windows-x64/fremd-quellen.txt", self.QUELLEN + (quellen or ""))

    def test_a_crate_under_mpl_needs_its_source_archive_with_the_same_sha256(self):
        c = "C | x | mc | 1.2.3 | MPL-2.0 | " + SHA_A + "\n"
        q = f"Q | mc-1.2.3.crate | https://static.crates.io/crates/mc/mc-1.2.3.crate | {SHA_A} | 20 | crate mc\n"
        p_mit_archiv = self.CRATE_P.replace("quellen=x-src.tar.gz", "quellen=x-src.tar.gz,mc-1.2.3.crate")
        self.crate_mpl(c, q, p_mit_archiv)
        self.assertEqual(self.codes(), [], "counter-case: the archive is a line of the sources, is named by the program and has the sha256 of the crate")
        self.crate_mpl(c, None, None)
        self.assertEqual(self.codes(), ["quelle_fehlt"], "no line in fremd-quellen.txt")
        self.crate_mpl(c, None, p_mit_archiv)
        self.assertEqual(self.codes(), ["schwach_bedingung"], "the program names an archive that has no line: its conditions fail")
        self.crate_mpl(c, q, None)
        self.assertEqual(self.codes(), ["quelle_fehlt"], "the program does not name the archive in quellen=")
        self.crate_mpl(c, q.replace(SHA_A, SHA_B), p_mit_archiv)
        self.assertEqual(self.codes(), ["quelle_sha"], "another sha256 than the crate has")
        self.crate_mpl(c, q, p_mit_archiv.replace("unveraendert=ja", "unveraendert=nein"))
        self.assertEqual(self.codes(), ["schwach_bedingung"], "the conditions of the program fail")

    def test_a_crate_that_is_free_by_an_alternative_needs_no_source_archive(self):
        for lizenz in ("MPL-2.0 OR MIT", "MIT OR MPL-2.0", "MIT"):
            with self.subTest(lizenz=lizenz):
                self.crate_mpl(f"C | x | mc | 1.2.3 | {lizenz} | " + SHA_A + "\n")
                self.assertEqual(self.codes(), [])

    def test_lgpl_stays_forbidden_for_a_crate_when_the_conditions_hold(self):
        self.crate_mpl("C | x | lc | 1.0 | LGPL-2.1-or-later | " + SHA_A + "\n")
        self.assertEqual(self.codes(), ["schwach_bedingung"])
        self.crate_mpl("C | x | lc | 1.0 | LGPL-2.1-or-later OR MIT | " + SHA_A + "\n")
        self.assertEqual(self.codes(), [], "counter-case: an alternative that is free")

    def test_the_origin_of_a_list_line_is_a_decision_or_a_proposal(self):
        liste, probleme = self.bau.fremd_liste_lesen("A | frei | Entscheid des Orchestrators 01.12.2026 | | a\nB | frei | vorschlag | | b\n")
        self.assertEqual((probleme, sorted(liste)), ([], ["a", "b"]))
        for herkunft in ("entscheid", "Entscheid des Orchestrators", "Entscheid des Orchestrators 1.12.2026", "wer weiss", ""):
            with self.subTest(herkunft=herkunft):
                _, probleme = self.bau.fremd_liste_lesen(f"A | frei | {herkunft} | | a\n")
                self.assertEqual([p[0] for p in probleme], ["liste_form"])
        _, probleme = self.bau.fremd_liste_lesen("A | frei | vorschlag | unbekannt | a\n")
        self.assertEqual([p[0] for p in probleme], ["liste_form"], "an unknown flag")

    def test_the_command_ends_with_65_and_names_the_code_on_red_and_with_0_on_green(self):
        lauf = lambda: subprocess.run([sys.executable, "-I", BAU, "fremd", "--rust", self.rust], capture_output=True, text=True, check=False)
        ok = lauf()
        self.assertEqual((ok.returncode, ok.stdout.strip(), ok.stderr), (0, "fremd: gruen", ""))
        self.verzeichnis("| MIT | x-mit |", "| GPL-3.0-only | x-mit |")
        rot = lauf()
        self.assertEqual(rot.returncode, 65)
        self.assertEqual(rot.stdout, "")
        self.assertIn("paket.fremd_lizenz_verboten", rot.stderr)


class StuecklisteFremd(unittest.TestCase):
    """The delivered foreign files in the SBOM (contract paket, "Stückliste (A75)", addendum on the lines fremd:): every line
    `fremd:<name>:<version>:<sha256>` of the positive list is one component with its sha256, a licence from the register that the
    licence list allows, and purl pkg:generic/<name>@<version>. A file without such a licence ends the build with 65 and
    paket.stueckliste_fremd_lizenz. Counter-case: the synthetic start state of FremdLizenzen gives three components."""

    @classmethod
    def setUpClass(cls):
        cls.bau = modul_laden("bau_stueckliste_fremd", BAU)

    def setUp(self):
        self.wurzel = tempfile.mkdtemp(prefix="wb-sbom-fremd-test-")
        self.rust = os.path.join(self.wurzel, "rust")
        os.makedirs(os.path.join(self.rust, "paket", "windows-x64"))
        shutil.copy(os.path.join(HIER, "fremd-lizenzen.txt"), os.path.join(self.rust, "paket", "fremd-lizenzen.txt"))
        self.schreiben("paket/windows-x64/fremd-verzeichnis.txt", FremdLizenzen.VERZEICHNIS)

    def tearDown(self):
        shutil.rmtree(self.wurzel, ignore_errors=True)

    def schreiben(self, pfad, text):
        with open(os.path.join(self.rust, pfad), "w", encoding="utf-8") as f:
            f.write(text)

    def komponenten(self, rust, plattform="windows-x64", liste=None):
        positiv = self.bau.positiv_zeilen(liste if liste is not None else lesen(os.path.join(rust, "paket", plattform, "lieferumfang.txt")))
        return self.bau.fremd_komponenten(rust, plattform, positiv)

    def abbruch(self):
        import contextlib
        import io
        fehler = io.StringIO()
        with contextlib.redirect_stderr(fehler), self.assertRaises(SystemExit) as ende:
            self.komponenten(self.rust, liste=FremdLizenzen.LIEFERUMFANG)
        return ende.exception.code, fehler.getvalue()

    def test_every_foreign_line_of_the_real_list_is_one_component_with_hash_and_licence(self):
        positiv = self.bau.positiv_zeilen(lesen(os.path.join(HIER, "windows-x64", "lieferumfang.txt")))
        fremde = [(art, q.split(":")) for art, _, q in positiv if q.startswith("fremd:")]
        self.assertGreaterEqual(len(fremde), 40, "bun, rg and their licence texts")
        doc = json.loads(self.bau.sbom_schreiben([("serde", "1.0.228", "MIT", "crates.io")], "0.1.0", self.komponenten(RUST)))
        liste, _ = self.bau.fremd_liste_lesen(lesen(os.path.join(HIER, "fremd-lizenzen.txt")))
        generisch = [k for k in doc["components"] if k["purl"].startswith("pkg:generic/")]
        self.assertEqual(len(generisch), len(fremde))
        for art, (_, name, fassung, sha) in fremde:
            with self.subTest(name=name):
                treffer = [k for k in doc["components"] if k["name"] == name]
                self.assertEqual(len(treffer), 1, treffer)
                k = treffer[0]
                self.assertEqual(list(k), ["type", "name", "version", "hashes", "licenses", "purl"])
                self.assertEqual(k["type"], "application" if art in ("programm", "dienst") else "file")
                self.assertEqual((k["version"], k["purl"]), (fassung, f"pkg:generic/{name}@{fassung}"))
                self.assertEqual(k["hashes"], [{"alg": "SHA-256", "content": sha}])
                self.assertEqual(len(k["licenses"]), 1)
                lizenz = k["licenses"][0]["expression"]
                self.assertTrue(lizenz.strip(), name)
                self.assertTrue(self.bau.spdx_urteil(self.bau.spdx_lesen(lizenz), liste, True)[0], lizenz)
        # the libraries stay as they were: first, type library, purl pkg:cargo, no hash
        self.assertEqual(doc["components"][0], {"type": "library", "name": "serde", "version": "1.0.228",
                                                "licenses": [{"expression": "MIT"}], "purl": "pkg:cargo/serde@1.0.228"})
        bun = [k for k in generisch if k["name"] == "bun"][0]["licenses"][0]["expression"]
        for teil in ("MIT", "LGPL-2.0-or-later", "MPL-2.0", "Apache-2.0 WITH LLVM-exception"):
            self.assertIn(teil, bun, "the licence of the program joins its parts and crates")

    def test_the_linux_package_has_no_foreign_line_and_no_foreign_component(self):
        self.assertEqual(self.komponenten(RUST, "ubuntu-26.04-x64"), [])

    def test_the_start_state_gives_three_components(self):
        self.assertEqual(self.komponenten(self.rust, liste=FremdLizenzen.LIEFERUMFANG), [
            ("application", "x", "1.0", SHA_A, "MIT AND LGPL-2.1-or-later"),
            ("file", "x-lgpl", "1.0", SHA_C, "LGPL-2.1-or-later"),
            ("file", "x-mit", "1.0", SHA_B, "MIT"),
        ])

    def test_a_licence_text_without_a_part_ends_the_build(self):
        self.schreiben("paket/windows-x64/fremd-verzeichnis.txt",
                       FremdLizenzen.VERZEICHNIS.replace("| LGPL-2.1-or-later | x-lgpl |", "| LGPL-2.1-or-later | x-mit |"))
        code, fehler = self.abbruch()
        self.assertEqual(code, 65)
        self.assertTrue(fehler.startswith("paket.stueckliste_fremd_lizenz:"), fehler)
        self.assertIn("x-lgpl 1.0: -", fehler)

    def test_a_program_without_a_register_ends_the_build(self):
        os.remove(os.path.join(self.rust, "paket", "windows-x64", "fremd-verzeichnis.txt"))
        code, fehler = self.abbruch()
        self.assertEqual(code, 65)
        self.assertTrue(fehler.startswith("paket.stueckliste_fremd_lizenz:"), fehler)

    def test_a_licence_the_list_does_not_allow_ends_the_build(self):
        for lizenz in ("GPL-3.0-only", "Foo-1.0", "MIT AND", "LicenseRef-unbekannt"):
            with self.subTest(lizenz=lizenz):
                self.schreiben("paket/windows-x64/fremd-verzeichnis.txt", FremdLizenzen.VERZEICHNIS.replace("| MIT | x-mit |", f"| {lizenz} | x-mit |"))
                code, fehler = self.abbruch()
                self.assertEqual(code, 65)
                self.assertTrue(fehler.startswith("paket.stueckliste_fremd_lizenz:"), fehler)
        # counter-case: one side of OR that the list allows is enough, as in the check of the register
        self.schreiben("paket/windows-x64/fremd-verzeichnis.txt", FremdLizenzen.VERZEICHNIS.replace("| MIT | x-mit |", "| MIT OR GPL-2.0-only | x-mit |"))
        self.assertEqual(self.komponenten(self.rust, liste=FremdLizenzen.LIEFERUMFANG)[2][4], "MIT OR GPL-2.0-only")

    def test_a_malformed_foreign_line_ends_the_build(self):
        import contextlib
        import io
        with contextlib.redirect_stderr(io.StringIO()) as fehler, self.assertRaises(SystemExit) as ende:
            self.komponenten(self.rust, liste="programm lib/x/x.exe fremd:x:1.0:abc\n")
        self.assertEqual(ende.exception.code, 65)
        self.assertTrue(fehler.getvalue().startswith("paket.stueckliste_fremd_form:"), fehler.getvalue())

    def test_expressions_are_joined_once_each_and_or_is_bracketed(self):
        self.assertEqual(self.bau.fremd_ausdruck(["MIT", "MIT OR Apache-2.0", "MIT"]), "MIT AND (MIT OR Apache-2.0)")
        self.assertEqual(self.bau.fremd_ausdruck(["MIT OR Apache-2.0"]), "MIT OR Apache-2.0")
        self.assertEqual(self.bau.fremd_ausdruck([]), "")


class Netzziele(unittest.TestCase):
    """The list of network targets for the IT (A189): rust/paket/unterlagen/netzziele.md is byte equal to the output of
    rust/paket/netzziele.py, every network target of each route template (Linux: the first-start profile that postinst copies to
    /etc/werkbank/vorgabe.json; Windows: vorgabe-vorlage.json) stands in it under its platform and route, and the list goes out with
    both packages. Counter-case: one more target in a template changes the output, and --pruefen is red on the old file."""

    NETZ = os.path.join(HIER, "netzziele.py")
    VORLAGEN = (("Linux", "ubuntu-26.04-x64", "usr/share/werkbank/probelauf/erststart.json"),
                ("Windows", "windows-x64", "vorlage/lauf/vorgabe.json"))

    @classmethod
    def setUpClass(cls):
        cls.netz = modul_laden("netzziele_test", cls.NETZ)

    def abschnitt(self, text, kopf, ebene):
        """The text below the heading `kopf` up to the next heading of the same or a higher level."""
        start = text.index(kopf + "\n")
        rest = text[start + len(kopf) + 1:]
        ende = [m.start() for m in re.finditer(r"^#{1,%d} " % ebene, rest, re.M)]
        return rest[:ende[0]] if ende else rest

    def vorlage(self, rust, plattform, ziel):
        return json.loads(lesen(os.path.join(rust, self.netz.vorlage_quelle(rust, plattform, ziel))))

    def kopie(self, wurzel):
        rust = os.path.join(wurzel, "rust")
        for teil in ("paket/netzziele.py", "paket/ubuntu-26.04-x64/lieferumfang.txt", "paket/windows-x64/lieferumfang.txt",
                     "paket/windows-x64/vorgabe-vorlage.json", "paket/unterlagen/netzziele.md", "spec/einstellungen/erststart.json",
                     "crates/regelebenen/src/einstellungsdatei.rs"):
            os.makedirs(os.path.dirname(os.path.join(rust, teil)), exist_ok=True)
            shutil.copy(os.path.join(RUST, teil), os.path.join(rust, teil))
        return rust

    def test_the_file_is_byte_equal_to_the_output_of_the_generator(self):
        with open(os.path.join(HIER, "unterlagen", "netzziele.md"), "rb") as f:
            self.assertEqual(f.read(), self.netz.erzeugen(RUST).encode("utf-8"),
                             "run python3 -I rust/paket/netzziele.py and commit rust/paket/unterlagen/netzziele.md")
        r = subprocess.run([sys.executable, "-I", "-B", self.NETZ, "--pruefen"], capture_output=True, text=True, check=False)
        self.assertEqual((r.returncode, r.stderr), (0, ""))

    def test_every_target_of_every_template_stands_in_the_list(self):
        text = lesen(os.path.join(HIER, "unterlagen", "netzziele.md"))
        zahl = 0
        for name, plattform, ziel in self.VORLAGEN:
            teil = self.abschnitt(text, f"## {name} ({plattform})", 2)
            for route in self.vorlage(RUST, plattform, ziel)["routen"]:
                unter = self.abschnitt(teil, f"### Route `{route['schluessel']}` ({route['art']})", 3)
                for n in route["netzziele"]:
                    with self.subTest(plattform=plattform, route=route["schluessel"], host=n["host"]):
                        self.assertEqual(len(re.findall(r"^\| `%s` \| %d \| " % (re.escape(n["host"]), n["port"]), unter, re.M)), 1)
                        zahl += 1
                if not route["netzziele"]:
                    self.assertIn("Kein Netzziel nach außen.", unter)
        self.assertGreaterEqual(zahl, 16, "eight targets of the route copilot per platform")
        for host in ("api.business.githubcopilot.com", "telemetry.business.githubcopilot.com", "exp.business.githubcopilot.com"):
            self.assertIn(f"| `{host}` | 443 | the test account;", text, "the targets of the test account")
        telemetrie = self.abschnitt(text, "## Telemetrie-Hosts", 2)
        for host in self.netz.telemetrie_hosts(RUST):
            self.assertIn(f"- `{host}`, Port 443", telemetrie)
            self.assertEqual(text.count(f"| `{host}` | 443 | "), 2, "in the route copilot of both platforms")

    def test_the_list_goes_out_with_both_packages(self):
        for plattform, ziel in (("ubuntu-26.04-x64", "usr/share/werkbank/unterlagen/netzziele.md"), ("windows-x64", "unterlagen/netzziele.md")):
            with self.subTest(plattform=plattform):
                positiv = bau_modul().positiv_zeilen(lesen(os.path.join(HIER, plattform, "lieferumfang.txt")))
                self.assertIn(("daten", ziel, "datei:paket/unterlagen/netzziele.md"), positiv)

    def test_a_new_target_changes_the_output_and_the_check_is_red(self):
        with tempfile.TemporaryDirectory(prefix="wb-netzziele-") as wurzel:
            rust = self.kopie(wurzel)
            netz = os.path.join(rust, "paket", "netzziele.py")
            r = subprocess.run([sys.executable, "-I", "-B", netz, "--pruefen"], capture_output=True, text=True, check=False)
            self.assertEqual(r.returncode, 0, "counter-case: the copy is green")
            pfad = os.path.join(rust, "paket", "windows-x64", "vorgabe-vorlage.json")
            doc = json.loads(lesen(pfad))
            doc["routen"][0]["netzziele"].append({"host": "neu.example.org", "port": 8443, "zugriff": "kopf-einsetzen", "schluessel": False,
                                                  "pfade": [{"methode": "GET", "pfad": "/x"}]})
            with open(pfad, "w", encoding="utf-8") as f:
                json.dump(doc, f)
            self.assertIn("| `neu.example.org` | 8443 | ", self.netz.erzeugen(rust))
            self.assertNotIn("neu.example.org", lesen(os.path.join(rust, "paket", "unterlagen", "netzziele.md")))
            r = subprocess.run([sys.executable, "-I", "-B", netz, "--pruefen"], capture_output=True, text=True, check=False)
            self.assertEqual(r.returncode, 1, r.stderr)
            self.assertTrue(r.stderr.startswith("netzziele.abweichung:"), r.stderr)
            r = subprocess.run([sys.executable, "-I", "-B", netz], capture_output=True, text=True, check=False)
            self.assertEqual(r.returncode, 0, r.stderr)
            self.assertIn("| `neu.example.org` | 8443 | ", lesen(os.path.join(rust, "paket", "unterlagen", "netzziele.md")))

    def test_a_bad_source_ends_with_65(self):
        faelle = (
            ("spec/einstellungen/erststart.json", lambda t: t.replace('"port": 443', '"port": 0', 1), "netzziele.vorlage_form:"),
            ("spec/einstellungen/erststart.json", lambda t: t.replace('"host": "api.github.com"', '"host": "API.github.com"', 1), "netzziele.vorlage_form:"),
            ("paket/windows-x64/lieferumfang.txt", lambda t: t.replace("daten vorlage/lauf/vorgabe.json", "daten vorlage/lauf/vorgabe2.json"),
             "netzziele.vorlage_ohne_zeile:"),
            ("crates/regelebenen/src/einstellungsdatei.rs", lambda t: t.replace("TELEMETRIE_HOSTS: [", "TELEMETRIE_HOSTE: ["), "netzziele.telemetrie_form:"),
        )
        for datei, aendern, code in faelle:
            with self.subTest(datei=datei, code=code), tempfile.TemporaryDirectory(prefix="wb-netzziele-") as wurzel:
                rust = self.kopie(wurzel)
                pfad = os.path.join(rust, datei)
                alt = lesen(pfad)
                self.assertNotEqual(aendern(alt), alt)
                with open(pfad, "w", encoding="utf-8") as f:
                    f.write(aendern(alt))
                r = subprocess.run([sys.executable, "-I", "-B", os.path.join(rust, "paket", "netzziele.py")], capture_output=True, text=True,
                                   check=False)
                self.assertEqual(r.returncode, 65, r.stderr)
                self.assertTrue(r.stderr.startswith(code), r.stderr)


class FremdOrdner(unittest.TestCase):
    """The source form `fremd-ordner:` of the positive list (contract paket, "Quellenform fremd-ordner:"): one line for a folder whose files
    are pinned one by one in a list file, and the exception of the exclusion list that applies to exactly that folder. A synthetic tree
    with the real reference of the contract; every case has its counter-case, the green start state."""

    DATEIEN = [("chunks/B-1.js", SHA_B), ("chunks/c.js", SHA_C), ("cli.js", SHA_A)]
    AUSSCHLUSS = ("*.pdb  # debug symbols never belong in the package\n*.js  # no Node program in the package\n"
                  "!lib/p/b/  # the bundle of the program p is pinned file by file\n")
    VERZEICHNIS = ("P | pb | 1.0 | unveraendert=ja\n"
                   "T | pb | bundle | 1.0 | MIT | p-mit | https://example.org/mit\n")

    @classmethod
    def setUpClass(cls):
        cls.bau = modul_laden("bau_fremd_ordner", BAU)

    def schreiben(self, pfad, text):
        voll = os.path.join(self.rust, pfad)
        os.makedirs(os.path.dirname(voll), exist_ok=True)
        with open(voll, "w", encoding="utf-8") as f:
            f.write(text)

    def pinnen(self, text, art="daten", ziel="lib/p/b", name="pb"):
        """Writes the folder list `text` and the positive list with the sha256 of the list file."""
        self.schreiben(f"paket/windows-x64/fremd-ordner-{name}.txt", text)
        sha = self.bau.sha256_datei(os.path.join(self.rust, "paket", "windows-x64", f"fremd-ordner-{name}.txt"))
        self.schreiben("paket/windows-x64/lieferumfang.txt", f"{art} {ziel} fremd-ordner:{name}:1.0:{sha}\n"
                                                             f"lizenz lizenzen/p/mit.txt fremd:p-mit:1.0:{SHA_B}\n")

    @staticmethod
    def liste(dateien):
        return "# folder list\n" + "".join(f"{h}  {p}\n" for p, h in dateien)

    def setUp(self):
        self.wurzel = tempfile.mkdtemp(prefix="wb-fremd-ordner-test-")
        self.rust = os.path.join(self.wurzel, "rust")
        os.makedirs(os.path.join(self.rust, "paket", "windows-x64"))
        os.makedirs(os.path.join(self.rust, "spec", "paket"))
        shutil.copy(os.path.join(RUST, "spec", "paket", "referenz.py"), os.path.join(self.rust, "spec", "paket"))
        shutil.copy(os.path.join(HIER, "fremd-lizenzen.txt"), os.path.join(self.rust, "paket", "fremd-lizenzen.txt"))
        self.schreiben("paket/windows-x64/fremd-verzeichnis.txt", self.VERZEICHNIS)
        self.schreiben("paket/windows-x64/fremd-quellen.txt", "# none\n")
        self.schreiben("paket/windows-x64/ausschluss.txt", self.AUSSCHLUSS)
        self.pinnen(self.liste(self.DATEIEN))

    def tearDown(self):
        shutil.rmtree(self.wurzel, ignore_errors=True)

    def codes(self):
        return sorted({p[0] for p in self.bau.fremd_pruefen(self.rust)})

    def test_the_start_state_is_green(self):
        self.assertEqual(self.bau.fremd_pruefen(self.rust), [])

    def test_without_the_exception_every_file_is_excluded_by_the_script_pattern(self):
        self.schreiben("paket/windows-x64/ausschluss.txt", self.AUSSCHLUSS.split("!")[0])
        self.assertEqual(self.codes(), ["ordner_ausgeschlossen"])
        self.assertEqual(len([p for p in self.bau.fremd_pruefen(self.rust) if p[0] == "ordner_ausgeschlossen"]), 3, "one finding per file")

    def test_the_exception_applies_to_exactly_that_folder(self):
        for ausnahme in ("!lib/p/", "!lib/", "!lib/p/b/chunks/", "!lib/q/b/", "!lib/p/b2/"):
            with self.subTest(ausnahme=ausnahme):
                self.schreiben("paket/windows-x64/ausschluss.txt", self.AUSSCHLUSS.replace("!lib/p/b/", ausnahme))
                codes = self.codes()
                self.assertIn("ausnahme_ohne_ordner", codes)
                self.assertIn("ordner_ausgeschlossen", codes, "an exception for another folder lifts nothing")

    def test_a_folder_exception_lifts_the_ending_patterns_only(self):
        ref = self.bau.referenz_laden(self.rust)
        muster = ["*.js", "lib/p/b/cli.js", "lib/p/b/tests/"]
        for pfad, erwartet in (("lib/p/b/chunks/c.js", False), ("lib/p/b/cli.js", True), ("lib/p/other/x.js", True), ("lib/p/b2/x.js", True),
                               ("x.js", True), ("lib/p/b/tests/x.json", True), ("lib/p/b/data.json", False)):
            with self.subTest(pfad=pfad):
                self.assertEqual(self.bau.ausgeschlossen(ref, muster, ["lib/p/b/"], pfad), erwartet)
        self.assertTrue(self.bau.ausgeschlossen(ref, muster, [], "lib/p/b/chunks/c.js"), "without the exception the ending pattern holds")

    def test_a_path_pattern_in_the_exclusion_list_still_excludes_a_file_of_the_folder(self):
        self.schreiben("paket/windows-x64/ausschluss.txt", self.AUSSCHLUSS + "lib/p/b/cli.js  # this file never belongs in the package\n")
        self.assertEqual(self.codes(), ["ordner_ausgeschlossen"])

    def test_a_file_exception_does_not_lift_a_folder(self):
        # `!lib/p/b` (no slash) has the form of an exception for one file (lines `eigen:`, contract "Quellenform eigen:"), not for a folder
        self.schreiben("paket/windows-x64/ausschluss.txt", self.AUSSCHLUSS.replace("!lib/p/b/  #", "!lib/p/b  #"))
        self.assertIn("ordner_ausgeschlossen", self.codes())
        self.assertNotIn("ausschluss_form", self.codes())

    def test_a_malformed_exception_is_red(self):
        for zeile in ("!lib/p/b/  # short\n", "!*.js  # no pattern, a folder only\n", "!Lib/p/b/  # capital letters in the folder\n",
                      "! lib/p/b/  # space after the mark\n", "!lib/p/b/ # one space before the reason, not two\n"):
            with self.subTest(zeile=zeile):
                self.schreiben("paket/windows-x64/ausschluss.txt", self.AUSSCHLUSS.replace("!lib/p/b/  # the bundle of the program p is pinned file by file\n", zeile))
                self.assertIn("ausschluss_form", self.codes())

    def test_a_missing_exclusion_list_is_red(self):
        os.remove(os.path.join(self.rust, "paket", "windows-x64", "ausschluss.txt"))
        self.assertEqual(self.codes(), ["liste_fehlt"])

    def test_a_platform_without_a_folder_needs_no_exclusion_list(self):
        os.remove(os.path.join(self.rust, "paket", "windows-x64", "ausschluss.txt"))
        self.schreiben("paket/windows-x64/lieferumfang.txt", f"programm lib/x/x.exe fremd:pb:1.0:{SHA_A}\nlizenz lizenzen/p/mit.txt fremd:p-mit:1.0:{SHA_B}\n")
        self.assertNotIn("liste_fehlt", self.codes())

    def test_the_list_file_is_pinned_by_its_sha256(self):
        pfad = os.path.join(self.rust, "paket", "windows-x64", "fremd-ordner-pb.txt")
        with open(pfad, "a", encoding="utf-8") as f:
            f.write("# one more comment changes the sha256\n")
        self.assertEqual(self.codes(), ["ordner_sha"])
        os.remove(pfad)
        self.assertEqual(self.codes(), ["ordner_liste_fehlt"])

    def test_a_bad_list_is_red(self):
        gut = self.DATEIEN
        for text, code in ((self.liste(gut) + f"{SHA_A[:-1]}  zz.js\n", "ordner_form"),
                           (self.liste(gut) + f"{SHA_A} zz.js\n", "ordner_form"),
                           (self.liste(gut) + f"{SHA_A}  ../zz.js\n", "ordner_form"),
                           (self.liste(gut) + f"{SHA_A}  a/./zz.js\n", "ordner_form"),
                           (self.liste(gut) + f"{SHA_A}  /zz.js\n", "ordner_form"),
                           (self.liste(gut) + f"{SHA_A}  zz yy.js\n", "ordner_form"),
                           (self.liste(gut) + f"{SHA_A}  zz.\n", "ordner_form"),
                           (self.liste(list(reversed(gut))), "ordner_form"),
                           (self.liste(gut + [("chunks/b-1.js", SHA_A)]), "ordner_form"),
                           (self.liste(sorted(gut + [("cli.js", SHA_B)])), "ordner_doppelt"),
                           (self.liste(sorted(gut + [("CLI.js", SHA_B)])), "ordner_doppelt"),
                           ("# nothing\n", "ordner_leer"),
                           (self.liste(sorted(gut + [("con.js", SHA_A)])), "ordner_form")):
            with self.subTest(text=text[-60:]):
                self.pinnen(text)
                self.assertIn(code, self.codes())
        self.pinnen(self.liste(gut))
        self.assertEqual(self.codes(), [], "counter-case: the start state")

    def test_a_folder_line_needs_the_art_daten_and_a_well_formed_source(self):
        sha = self.bau.sha256_datei(os.path.join(self.rust, "paket", "windows-x64", "fremd-ordner-pb.txt"))
        self.pinnen(self.liste(self.DATEIEN), art="programm")
        self.assertIn("form", self.codes(), "the folder is no program and no file")
        self.schreiben("paket/windows-x64/lieferumfang.txt", f"daten lib/p/b fremd-ordner:pb:1.0:{sha[:-1]}\n")
        self.assertIn("form", self.codes())
        self.schreiben("paket/windows-x64/lieferumfang.txt", f"daten lib/p/b fremd-ordner:PB:1.0:{sha}\n")
        self.assertIn("form", self.codes())

    def test_a_folder_needs_its_entry_in_the_register_like_a_program(self):
        self.schreiben("paket/windows-x64/fremd-verzeichnis.txt", "# empty\n")
        self.assertIn("ohne_verzeichnis", self.codes())
        self.schreiben("paket/windows-x64/fremd-verzeichnis.txt", "P | pb | 1.0 | unveraendert=ja\n")
        self.assertIn("verzeichnis_leer", self.codes())
        self.schreiben("paket/windows-x64/fremd-verzeichnis.txt", self.VERZEICHNIS.replace("| MIT |", "| GPL-3.0-only |"))
        self.assertEqual(self.codes(), ["lizenz_verboten"], "the parts of the folder are checked against the licence list")
        self.schreiben("paket/windows-x64/fremd-verzeichnis.txt", self.VERZEICHNIS)
        self.assertEqual(self.codes(), [], "counter-case: the start state")

    def test_a_folder_and_a_file_cannot_share_a_name(self):
        with open(os.path.join(self.rust, "paket", "windows-x64", "lieferumfang.txt"), "a", encoding="utf-8") as f:
            f.write(f"programm lib/pb/pb.exe fremd:pb:1.0:{SHA_A}\n")
        self.assertIn("name_doppelt", self.codes())

    def test_a_target_in_on_or_above_the_folder_collides_in_any_case(self):
        # decision of the orchestrator, 01.12.2026, item 5: a collision of upper and lower case is red; the file search of Windows ignores the case
        for zeile in (f"lizenz lib/p/b/cli.js fremd:p-cli:1.0:{SHA_A}\n", f"lizenz lib/p/b/chunks/b-1.js fremd:p-b1:1.0:{SHA_A}\n",
                      f"lizenz lib/p/b fremd:p-datei:1.0:{SHA_A}\n", f"lizenz lib/p fremd:p-oben:1.0:{SHA_A}\n",
                      f"lizenz lib/p/b/neu/x.txt fremd:p-neu:1.0:{SHA_A}\n"):
            with self.subTest(zeile=zeile):
                self.pinnen(self.liste(self.DATEIEN))
                with open(os.path.join(self.rust, "paket", "windows-x64", "lieferumfang.txt"), "a", encoding="utf-8") as f:
                    f.write(zeile)
                self.assertIn("ordner_kollision", self.codes())
        self.pinnen(self.liste(self.DATEIEN))
        with open(os.path.join(self.rust, "paket", "windows-x64", "lieferumfang.txt"), "a", encoding="utf-8") as f:
            f.write(f"lizenz lib/p/b2/x.txt fremd:p-nachbar:1.0:{SHA_A}\nlizenz lib/p/bb fremd:p-bb:1.0:{SHA_A}\n")
        self.assertNotIn("ordner_kollision", self.codes(), "counter-case: a neighbour of the folder does not collide")

    def test_a_folder_target_in_upper_case_is_red(self):
        self.pinnen(self.liste(self.DATEIEN), ziel="lib/P/b")
        self.assertIn("ordner_form", self.codes())
        self.pinnen(self.liste(self.DATEIEN), ziel="lib/p/b")
        self.assertEqual(self.codes(), [], "counter-case: the start state")

    def test_a_folder_target_in_upper_case_collides_with_a_target_in_lower_case(self):
        self.pinnen(self.liste(self.DATEIEN), ziel="lib/P/b")
        with open(os.path.join(self.rust, "paket", "windows-x64", "lieferumfang.txt"), "a", encoding="utf-8") as f:
            f.write(f"lizenz lib/p/b/cli.js fremd:p-cli:1.0:{SHA_A}\n")
        self.assertIn("ordner_kollision", self.codes())

    def test_the_reader_of_the_cross_build_gate_accepts_the_form_and_adds_no_crate(self):
        # the pattern of the reader and the pattern of the checker agree
        leser = modul_laden("kreuzbau_ordner", os.path.join(HIER, "kreuzbau-crates.py"))
        for quelle, passt in ((f"fremd-ordner:pb:1.0:{SHA_A}", True), (f"fremd:pb:1.0:{SHA_A}", True), (f"fremd-ordner:PB:1.0:{SHA_A}", False),
                              (f"fremd-ordner:pb:1.0:{SHA_A[:-1]}", False), (f"fremd-ordner::1.0:{SHA_A}", False), (f"fremd-ordne:pb:1.0:{SHA_A}", False)):
            with self.subTest(quelle=quelle):
                self.assertEqual(bool(leser.QUELLE_FREMD.match(quelle)), passt)
                self.assertEqual(bool(self.bau.FREMD_ORDNER.match(quelle) or self.bau.FREMD_QUELLE.match(quelle)), passt)


class FremdEchteListe(unittest.TestCase):
    """The real files of the Windows package: licence list, register of the licences of bun.exe, crates, source archives, the folder list
    of the bundle of pi and the `fremd:` lines of the positive list. The check is green on them."""

    WINDOWS = os.path.join(HIER, "windows-x64")

    @classmethod
    def setUpClass(cls):
        cls.bau = modul_laden("bau_fremd_echt", BAU)

    def test_the_check_is_green_on_the_real_files(self):
        self.assertEqual(self.bau.fremd_pruefen(RUST), [])

    def test_the_real_files_are_red_again_when_mpl_2_0_is_open_and_the_archives_are_missing(self):
        # the decision on MPL-2.0 carries the real data: take it back (class `offen`) and the five parts under MPL-2.0 are red
        with tempfile.TemporaryDirectory(prefix="wb-fremd-echt-") as wurzel:
            rust = self.kopie(wurzel)
            liste = os.path.join(rust, "paket", "fremd-lizenzen.txt")
            text = lesen(liste)
            self.assertIn("MPL-2.0 | schwach |", text)
            with open(liste, "w", encoding="utf-8") as f:
                f.write(text.replace("MPL-2.0 | schwach |", "MPL-2.0 | offen |"))
            probleme = self.bau.fremd_pruefen(rust)
            self.assertEqual({p[0] for p in probleme}, {"lizenz_offen"}, probleme)
            self.assertTrue(all("MPL-2.0" in p[2] for p in probleme), probleme)
            self.assertEqual(len(probleme), 5, probleme)
        # without the four crate archives and certdata.txt among the sources the four crates are red
        with tempfile.TemporaryDirectory(prefix="wb-fremd-echt-") as wurzel:
            rust = self.kopie(wurzel)
            quellen = os.path.join(rust, "paket", "windows-x64", "fremd-quellen.txt")
            with open(quellen, "w", encoding="utf-8") as f:
                f.write("".join(z + "\n" for z in lesen(os.path.join(HIER, "windows-x64", "fremd-quellen.txt")).split("\n") if ".crate |" not in z))
            verz = os.path.join(rust, "paket", "windows-x64", "fremd-verzeichnis.txt")
            alt = ",cssparser-0.36.0.crate,cssparser-macros-0.6.1.crate,dtoa-short-0.3.5.crate,selectors-0.33.0.crate"
            self.assertIn(alt, lesen(verz))
            neu = lesen(verz).replace(alt, "")
            with open(verz, "w", encoding="utf-8") as f:
                f.write(neu)
            probleme = self.bau.fremd_pruefen(rust)
            self.assertEqual({p[0] for p in probleme}, {"quelle_fehlt"}, probleme)
            self.assertEqual(len(probleme), 4, probleme)

    def test_rg_is_red_without_the_pcre2_exception_and_without_a_licence_text(self):
        # contract paket, "Geliefertes Suchprogramm ripgrep (Windows)": the line of PCRE2 in the licence list carries the part PCRE2 of rg.exe
        with tempfile.TemporaryDirectory(prefix="wb-fremd-echt-") as wurzel:
            rust = self.kopie(wurzel)
            liste = os.path.join(rust, "paket", "fremd-lizenzen.txt")
            zeilen = lesen(liste).split("\n")
            self.assertTrue(any(z.startswith("BSD-3-Clause WITH PCRE2-exception | frei |") for z in zeilen))
            with open(liste, "w", encoding="utf-8") as f:
                f.write("\n".join(z for z in zeilen if not z.startswith("BSD-3-Clause WITH PCRE2-exception")))
            probleme = self.bau.fremd_pruefen(rust)
            self.assertEqual([(p[0], p[2].split(":")[0]) for p in probleme], [("lizenz_unbekannt", "ripgrep")], probleme)
        # without the line of the MIT text of the Rust standard library its part has no text
        with tempfile.TemporaryDirectory(prefix="wb-fremd-echt-") as wurzel:
            rust = self.kopie(wurzel)
            positiv = os.path.join(rust, "paket", "windows-x64", "lieferumfang.txt")
            zeilen = lesen(positiv).split("\n")
            self.assertEqual(sum("fremd:rust-mit-lizenz:" in z for z in zeilen), 1)
            with open(positiv, "w", encoding="utf-8") as f:
                f.write("\n".join(z for z in zeilen if "fremd:rust-mit-lizenz:" not in z))
            probleme = self.bau.fremd_pruefen(rust)
            self.assertEqual([p[0] for p in probleme], ["text_fehlt"], probleme)
            self.assertIn("rust-mit-lizenz", probleme[0][2])

    def kopie(self, wurzel):
        rust = os.path.join(wurzel, "rust")
        os.makedirs(os.path.join(rust, "paket", "windows-x64"))
        os.makedirs(os.path.join(rust, "paket", "spdx"))
        for rel in ("fremd-lizenzen.txt", os.path.join("windows-x64", "lieferumfang.txt"), os.path.join("windows-x64", "fremd-verzeichnis.txt"),
                    os.path.join("windows-x64", "fremd-crates.txt"), os.path.join("windows-x64", "fremd-quellen.txt"),
                    os.path.join("windows-x64", "bun-crates-ohne-lizenzdatei.txt"), os.path.join("windows-x64", "rg-crates-ohne-lizenzdatei.txt"),
                    os.path.join("spdx", "MIT.txt"), os.path.join("spdx", "MPL-2.0.txt")):
            shutil.copy(os.path.join(HIER, rel), os.path.join(rust, "paket", rel))
        return rust

    ZWOELF = ["anes", "blake2b_simd", "enum-map", "enum-map-derive", "r-efi", "selectors", "wasip3", "wasm-encoder", "wasm-metadata",
              "wasmparser", "wit-component", "wit-parser"]

    def test_the_twelve_crates_without_licence_file_are_marked_and_carry_their_text(self):
        # legal question Bun 3 (contract OPEN 34; decision of the operator, 03.12.2026): the twelve crates of the contract carry a record N,
        # and the supplement holds a section with the standard text and a copyright line for each of them
        # the records N of bun only; rg.exe has its own (r-efi 6.0.0, rg-crates-ohne-lizenzdatei.txt)
        zeilen = [[f.strip() for f in z.split("|")] for z in lesen(os.path.join(self.WINDOWS, "fremd-crates.txt")).split("\n") if z.startswith("N | bun |")]
        self.assertEqual(sorted(z[2] for z in zeilen), self.ZWOELF)
        abschnitte = self.bau.crate_nachtrag_abschnitte(lesen(os.path.join(self.WINDOWS, "bun-crates-ohne-lizenzdatei.txt")))
        self.assertEqual(sorted(k[0] for k in abschnitte), self.ZWOELF)
        self.assertEqual(sorted(abschnitte), sorted((z[2], z[3]) for z in zeilen))
        self.assertNotRegex(lesen(os.path.join(self.WINDOWS, "bun-crates-ohne-lizenzdatei.txt")), r"[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[a-z]{2,}",
                            "no mail address of an author")
        self.assertEqual(self.bau.sha256_datei(os.path.join(HIER, "spdx", "MIT.txt")), "b05785f9f18e6716bab63424b11454513b9943a222595b70411009202fc592b5")
        self.assertEqual(self.bau.sha256_datei(os.path.join(HIER, "spdx", "MPL-2.0.txt")),
                         "66a3107d5ad6a058aab753eaac2047ccb2ed0e39465dd0fe5844da3e300d5172", "the same text as lizenzen/bun/mpl-2.0.txt")

    def test_a_crate_without_licence_file_and_without_its_text_is_red(self):
        nachtrag = os.path.join("paket", "windows-x64", "bun-crates-ohne-lizenzdatei.txt")
        text = lesen(os.path.join(RUST, nachtrag))
        anfang = text.index("=== wit-parser 0.244.0 ===")
        selectors = text.index("=== selectors 0.33.0 ===")
        faelle = {
            "section missing": text[:anfang],
            "copyright line missing": text.replace("Copyright (c) Alex Crichton and the contributors of wasm-tools (Bytecode Alliance)", ""),
            "text changed": text[:anfang] + text[anfang:].replace("WITHOUT WARRANTY OF ANY KIND", "WITH WARRANTY"),
            "choice not in the expression": text.replace("=== anes 0.1.6 ===\nLicence of Cargo.toml: MIT OR Apache-2.0\nLicence chosen: MIT",
                                                         "=== anes 0.1.6 ===\nLicence of Cargo.toml: MIT OR Apache-2.0\nLicence chosen: ISC"),
            "no choice": text.replace("Licence chosen: MPL-2.0", "Licence: MPL-2.0"),
            "MPL text without copyright before it": text[:selectors] + text[selectors:].replace("Copyright (c) The Servo Project Developers\n", "", 1),
        }
        for name, neu in faelle.items():
            with self.subTest(fall=name), tempfile.TemporaryDirectory(prefix="wb-fremd-echt-") as wurzel:
                rust = self.kopie(wurzel)
                self.assertNotEqual(neu, text, name)
                with open(os.path.join(rust, nachtrag), "w", encoding="utf-8") as f:
                    f.write(neu)
                probleme = self.bau.fremd_pruefen(rust)
                self.assertEqual({p[0] for p in probleme}, {"crate_text_fehlt"}, probleme)
                self.assertEqual(len(probleme), 1, probleme)
        with tempfile.TemporaryDirectory(prefix="wb-fremd-echt-") as wurzel:
            rust = self.kopie(wurzel)
            os.remove(os.path.join(rust, nachtrag))
            self.assertEqual([p[0] for p in self.bau.fremd_pruefen(rust)], ["crate_text_fehlt"], "the file is missing")
        with tempfile.TemporaryDirectory(prefix="wb-fremd-echt-") as wurzel:
            rust = self.kopie(wurzel)
            os.remove(os.path.join(rust, "paket", "spdx", "MPL-2.0.txt"))
            self.assertEqual([(p[0], p[2]) for p in self.bau.fremd_pruefen(rust)], [("crate_text_fehlt", "bun: crate selectors 0.33.0: MPL-2.0")])
        with tempfile.TemporaryDirectory(prefix="wb-fremd-echt-") as wurzel:
            rust = self.kopie(wurzel)
            verz = os.path.join(rust, "paket", "windows-x64", "fremd-verzeichnis.txt")
            neu = lesen(verz).replace(" | crates-nachtrag=lizenzen/bun/crates-ohne-lizenzdatei.txt", "")
            with open(verz, "w", encoding="utf-8") as f:
                f.write(neu)
            self.assertEqual([p[0] for p in self.bau.fremd_pruefen(rust)], ["crate_text_fehlt"], "record P without the supplement")
        with tempfile.TemporaryDirectory(prefix="wb-fremd-echt-") as wurzel:
            rust = self.kopie(wurzel)
            crates = os.path.join(rust, "paket", "windows-x64", "fremd-crates.txt")
            with open(crates, "a", encoding="utf-8") as f:
                f.write("N | bun | gibt-es-nicht | 1.0\n")
            self.assertEqual([p[0] for p in self.bau.fremd_pruefen(rust)], ["crate_text_fehlt"], "record N without record C")
        with tempfile.TemporaryDirectory(prefix="wb-fremd-echt-") as wurzel:
            self.assertEqual(self.bau.fremd_pruefen(self.kopie(wurzel)), [], "counter-case: the real files")

    def test_the_licence_list_names_the_classes_of_the_decision(self):
        liste, probleme = self.bau.fremd_liste_lesen(lesen(os.path.join(HIER, "fremd-lizenzen.txt")))
        self.assertEqual(probleme, [])
        entscheid = "Entscheid des Orchestrators 01.12.2026"
        for lizenz in ("MIT", "Apache-2.0", "Apache-2.0 WITH LLVM-exception", "BSD-2-Clause", "BSD-3-Clause", "ISC", "Zlib", "Unicode-3.0",
                       "ICU", "MIT-0", "Unlicense", "CC0-1.0", "IJG", "LicenseRef-ipadic", "LicenseRef-public-domain", "BlueOak-1.0.0"):
            self.assertEqual(liste[lizenz.lower()][:2], ("frei", entscheid), lizenz)
        for lizenz in ("LGPL-2.0-only", "LGPL-2.0-or-later", "LGPL-2.1-only", "LGPL-2.1-or-later", "MPL-2.0"):
            self.assertEqual(liste[lizenz.lower()][:2], ("schwach", entscheid), lizenz)
        self.assertEqual(liste["mpl-2.0"][2], set(), "MPL-2.0 is allowed for a crate; LGPL is not")
        for lizenz in ("LGPL-2.0-only", "LGPL-2.0-or-later", "LGPL-2.1-only", "LGPL-2.1-or-later"):
            self.assertEqual(liste[lizenz.lower()][2], {"nicht-crate"}, lizenz)
        self.assertEqual(liste["licenseref-public-domain"][2], {"ohne-text"})
        for lizenz, klasse in liste.items():
            if lizenz.startswith(("gpl", "agpl", "lgpl-3")):
                self.assertEqual(klasse[0], "verboten", lizenz)
            self.assertFalse(klasse[0] == "frei" and lizenz.startswith(("gpl", "agpl", "lgpl")), lizenz)
            self.assertNotEqual(klasse[1], "vorschlag", f"{lizenz}: no line is a mere proposal any more")
            self.assertNotEqual(klasse[0], "offen", f"{lizenz}: no line is undecided")

    def test_the_foreign_lines_agree_with_the_register_and_the_archives(self):
        liefer = lesen(os.path.join(self.WINDOWS, "lieferumfang.txt"))
        fremd = {}
        for z in liefer.split("\n"):
            teile = z.split()
            if len(teile) == 3 and not z.startswith("#") and teile[2].startswith("fremd:"):
                fremd[teile[2].split(":")[1]] = (teile[0], teile[1], teile[2].split(":")[2], teile[2].split(":")[3])
        self.assertEqual(fremd["bun"][:3], ("programm", "lib/bun/bun.exe", "1.4.4"))
        self.assertEqual(fremd["bun"][3], "cb1d8e6564e655e49d30cead359750a1cbbd12f42651caa4b62244d7bd93c244")
        self.assertEqual(len({v[1] for v in fremd.values()}), len(fremd), "no target twice")
        for name, (art, ziel, _, sha) in fremd.items():
            if art == "lizenz":
                # the texts of rg.exe stand below lizenzen/rg/ (contract, "Geliefertes Suchprogramm ripgrep (Windows)"), all others of Bun
                self.assertTrue(ziel.startswith("lizenzen/rg/" if name in self.RG_TEXTE else "lizenzen/bun/"), ziel)
            self.assertRegex(sha, r"^[0-9a-f]{64}$")
        # the three texts that exist since the first line keep their name, version and sha256
        self.assertEqual(fremd["bun-lizenz"][3], "362fe32c954ec829240bd7429c53d705eef08c6bfa45ffc2d02005f857cba4dd")
        self.assertEqual(fremd["webkit-lgpl"][3], "5094ecb9c9dcd0eadc34f3c11511d9b5535063032bc150164ecd1a5d5a445547")
        self.assertEqual(fremd["tinycc-lgpl"][3], "512d2d21b6b3384ba64781abb0208a1b87740bc31e2df48e2b206ddb7e4d5779")
        quellen = lesen(os.path.join(self.WINDOWS, "fremd-quellen.txt"))
        namen = [z.split("|")[0 + 1].strip() for z in quellen.split("\n") if z.startswith("Q |")]
        self.assertEqual(sorted(namen), ["bun-1.4.4-source.tar.gz", "certdata-bun-1.4.4.txt", "cssparser-0.36.0.crate", "cssparser-macros-0.6.1.crate",
                                         "dtoa-short-0.3.5.crate", "selectors-0.33.0.crate", "tinycc-05f0fafa-source.tar.gz", "webkit-d6375c72-source.tar.gz"])
        sha = {z.split("|")[1].strip(): z.split("|")[3].strip() for z in quellen.split("\n") if z.startswith("Q |")}
        self.assertEqual(sha["certdata-bun-1.4.4.txt"], "3ec2b4d240dc12c747eaf450061db84af757c483bbda302f9e29ceb5d70be510")
        self.assertEqual(sha["cssparser-0.36.0.crate"], "dae61cf9c0abb83bd659dab65b7e4e38d8236824c85f0f804f173567bda257d2")
        self.assertEqual(sha["cssparser-macros-0.6.1.crate"], "13b588ba4ac1a99f7f2964d24b3d896ddc6bf847ee3855dbd4366f058cfcd331")
        self.assertEqual(sha["dtoa-short-0.3.5.crate"], "cd1511a7b6a56299bd043a9c167a6d2bfb37bf84a6dfceaba651168adfb43c87")
        self.assertEqual(sha["selectors-0.33.0.crate"], "feef350c36147532e1b79ea5c1f3791373e61cbd9a6a2615413b3807bb164fb7")
        verzeichnis = lesen(os.path.join(self.WINDOWS, "fremd-verzeichnis.txt"))
        programm = [z for z in verzeichnis.split("\n") if z.startswith("P | bun |")][0]
        for name in namen:
            self.assertIn(name, programm, "the record of the program offers every source archive")
        hinweis = lesen(os.path.join(self.WINDOWS, "bun-ersetzen.txt"))
        for name in namen:
            self.assertIn(name, hinweis, "the notice of replacement names each source archive")
        self.assertIn("d6375c72affe0f70222cdcb45012b10f0bf3a9d5", hinweis)
        self.assertIn("05f0fafaa3be31e31d7b4b5c17dc60f62c991171", hinweis)
        self.assertIn("lizenzen/bun/ersetzen.txt", liefer)
        self.assertIn("datei:paket/windows-x64/bun-ersetzen.txt", liefer)

    def test_the_crate_register_holds_the_180_crates_of_the_lock_with_their_checksums(self):
        # the records of bun only; rg.exe has its own (test_rg_is_delivered_unchanged_with_its_texts_and_crates)
        zeilen = [z.split("|") for z in lesen(os.path.join(self.WINDOWS, "fremd-crates.txt")).split("\n") if z.startswith("C | bun |")]
        self.assertEqual(len(zeilen), 180)
        self.assertEqual(len({(z[2].strip(), z[3].strip()) for z in zeilen}), 180)
        for z in zeilen:
            self.assertRegex(z[5].strip(), r"^[0-9a-f]{64}$")
        mpl = sorted(z[2].strip() for z in zeilen if "MPL-2.0" in z[4])
        self.assertEqual(mpl, ["cssparser", "cssparser-macros", "dtoa-short", "selectors"])

    RG_TEXTE = ("ripgrep-copying", "ripgrep-mit-lizenz", "ripgrep-unlicense", "pcre2-lizenz", "rust-mit-lizenz", "rust-apache-lizenz",
                "ripgrep-crates-lizenzen")

    def test_rg_is_delivered_unchanged_with_its_texts_and_crates(self):
        # contract paket, "Geliefertes Suchprogramm ripgrep (Windows)": rg.exe of the release 16.0.0 in its own folder lib/rg/, the
        # texts below lizenzen/rg/, the 54 crates of the lock of the tag with one record N (r-efi), no source archive (every licence frei)
        liefer = [z.split() for z in lesen(os.path.join(self.WINDOWS, "lieferumfang.txt")).split("\n") if z and not z.startswith("#")]
        self.assertIn(["programm", "lib/rg/rg.exe", "fremd:ripgrep:16.0.0:a140ac0ec5346e6aa59e13bdb09f001237632bafcede54c13b885e08efcecf64"], liefer)
        self.assertEqual([z[1] for z in liefer if len(z) == 3 and z[1].startswith("lib/rg/")], ["lib/rg/rg.exe"], "lib/rg/ holds rg.exe only")
        namen = {z[2].split(":")[1] for z in liefer if len(z) == 3 and z[0] == "lizenz" and z[1].startswith("lizenzen/rg/") and z[2].startswith("fremd:")}
        self.assertEqual(namen, set(self.RG_TEXTE))
        zeilen = [[f.strip() for f in z.split("|")] for z in lesen(os.path.join(self.WINDOWS, "fremd-crates.txt")).split("\n")
                  if z.startswith(("C | ripgrep |", "N | ripgrep |"))]
        c = [z for z in zeilen if z[0] == "C"]
        self.assertEqual(len(c), 54)
        self.assertEqual(len({(z[2], z[3]) for z in c}), 54)
        self.assertEqual([(z[2], z[3]) for z in zeilen if z[0] == "N"], [("r-efi", "6.0.0")])
        self.assertFalse([z for z in c if "MPL" in z[4] or "GPL-" in z[4].replace("LGPL-2.1-or-later", "")], "no weak copyleft among them")
        verzeichnis = lesen(os.path.join(self.WINDOWS, "fremd-verzeichnis.txt"))
        self.assertIn("P | ripgrep | 16.0.0 | unveraendert=ja | getrennt=ja | crates=ripgrep-crates-lizenzen | "
                      "crates-nachtrag=lizenzen/rg/crates-ohne-lizenzdatei.txt", verzeichnis)
        self.assertNotIn("ripgrep", lesen(os.path.join(self.WINDOWS, "fremd-quellen.txt")))

    LISTE_PI = os.path.join(HIER, "windows-x64", "fremd-ordner-pi-buendel.txt")

    def test_the_folder_list_of_the_bundle_of_pi_is_well_formed(self):
        eintraege, probleme = self.bau.ordner_liste_lesen(lesen(self.LISTE_PI))
        self.assertEqual(probleme, [])
        self.assertEqual(len(eintraege), 89, "89 files below dist/bundle/ of pi-coding-agent 1.7.0 (measured)")
        pfade = [p for _, p in eintraege]
        for datei in ("cli.js", "cli-runtime.js", "index.js", "rpc-entry.js"):
            self.assertIn(datei, pfade)
        self.assertEqual(len([p for p in pfade if p.startswith("chunks/")]), 85)
        self.assertTrue(all(p.endswith(".js") for p in pfade), "only .js files; no other kind of file is pinned")
        self.assertEqual(len({p.lower() for p in pfade}), 89)

    def test_the_folder_list_of_pi_passes_the_checker_with_its_line_and_an_exclusion_list(self):
        # the line is not in the real positive list yet (the register of the bundled parts of pi is open, contract OPEN 36): the real list file
        # is pinned here in a copy, with the exception for exactly its folder, and then only the missing register entry is red
        with tempfile.TemporaryDirectory(prefix="wb-fremd-pi-") as wurzel:
            rust = self.kopie(wurzel)
            os.makedirs(os.path.join(rust, "spec", "paket"))
            shutil.copy(os.path.join(RUST, "spec", "paket", "referenz.py"), os.path.join(rust, "spec", "paket"))
            shutil.copy(self.LISTE_PI, os.path.join(rust, "paket", "windows-x64"))
            with open(os.path.join(rust, "paket", "windows-x64", "ausschluss.txt"), "w", encoding="utf-8") as f:
                f.write("*.js  # no Node program in the package\n*.mjs  # no Node program in the package\n"
                        "!lib/pi/dist/bundle/  # the bundle of pi is pinned file by file in its folder list\n")
            sha = self.bau.sha256_datei(self.LISTE_PI)
            with open(os.path.join(rust, "paket", "windows-x64", "lieferumfang.txt"), "a", encoding="utf-8") as f:
                f.write(f"daten lib/pi/dist/bundle fremd-ordner:pi-buendel:1.7.0:{sha}\n")
            probleme = self.bau.fremd_pruefen(rust)
            self.assertEqual([(p[0], p[2]) for p in probleme], [("ohne_verzeichnis", "pi-buendel")], probleme)
            os.remove(os.path.join(rust, "paket", "windows-x64", "ausschluss.txt"))
            self.assertEqual({p[0] for p in self.bau.fremd_pruefen(rust)}, {"liste_fehlt", "ohne_verzeichnis"})

    def pi_kopie(self, wurzel, liste_text=None, zusatz=""):
        """A copy of the real files with the line of pi, the real exclusion list plus the exception of pi, and optionally another folder list."""
        rust = self.kopie(wurzel)
        os.makedirs(os.path.join(rust, "spec", "paket"))
        shutil.copy(os.path.join(RUST, "spec", "paket", "referenz.py"), os.path.join(rust, "spec", "paket"))
        ziel = os.path.join(rust, "paket", "windows-x64", "fremd-ordner-pi-buendel.txt")
        with open(ziel, "w", encoding="utf-8") as f:
            f.write(lesen(self.LISTE_PI) if liste_text is None else liste_text)
        with open(os.path.join(rust, "paket", "windows-x64", "ausschluss.txt"), "w", encoding="utf-8") as f:
            f.write(lesen(os.path.join(self.WINDOWS, "ausschluss.txt"))
                    + "!lib/pi/dist/bundle/  # the bundle of pi is pinned file by file in its folder list\n")
        with open(os.path.join(rust, "paket", "windows-x64", "lieferumfang.txt"), "a", encoding="utf-8") as f:
            f.write(f"daten lib/pi/dist/bundle fremd-ordner:pi-buendel:1.7.0:{self.bau.sha256_datei(ziel)}\n" + zusatz)
        return rust

    def test_a_case_collision_in_the_bundle_of_pi_is_red(self):
        # decision of the orchestrator, 01.12.2026, item 5: 73 of the 89 names of the bundle carry capitals (measured); a second name that
        # differs only in case is red, so is a line of the positive list that meets a file of the bundle in lower case
        eintraege, _ = self.bau.ordner_liste_lesen(lesen(self.LISTE_PI))
        gross = [p for _, p in eintraege if p != p.lower()]
        self.assertEqual(len(gross), 73)
        with tempfile.TemporaryDirectory(prefix="wb-fremd-pi-") as wurzel:
            rust = self.pi_kopie(wurzel)
            self.assertEqual([p[0] for p in self.bau.fremd_pruefen(rust)], ["ohne_verzeichnis"], "counter-case: the real list of pi")
        neu = sorted(eintraege + [(SHA_A, gross[0].lower())], key=lambda e: e[1])
        with tempfile.TemporaryDirectory(prefix="wb-fremd-pi-") as wurzel:
            rust = self.pi_kopie(wurzel, "".join(f"{h}  {p}\n" for h, p in neu))
            probleme = self.bau.fremd_pruefen(rust)
            self.assertIn(("ordner_doppelt", f"pi-buendel: {gross[0].lower()}"), [(p[0], p[2]) for p in probleme], probleme)
        with tempfile.TemporaryDirectory(prefix="wb-fremd-pi-") as wurzel:
            rust = self.pi_kopie(wurzel, zusatz=f"lizenz lib/pi/dist/bundle/{gross[0].lower()} fremd:pi-zusatz:1.0:{SHA_A}\n")
            self.assertIn("ordner_kollision", {p[0] for p in self.bau.fremd_pruefen(rust)})

    def test_the_line_of_pi_stays_out_of_the_real_list_until_its_register_exists(self):
        # decision of the orchestrator, 01.12.2026, item 5: the line of pi comes only with the register of its bundled parts (OPEN 36)
        liefer = lesen(os.path.join(self.WINDOWS, "lieferumfang.txt"))
        verzeichnis = lesen(os.path.join(self.WINDOWS, "fremd-verzeichnis.txt"))
        hat_zeile = any(z.split()[2:3] and z.split()[2].startswith("fremd-ordner:pi-buendel:") for z in liefer.split("\n") if not z.startswith("#"))
        hat_verzeichnis = any(z.startswith("P | pi-buendel |") for z in verzeichnis.split("\n"))
        self.assertEqual(hat_zeile, hat_verzeichnis, "the line of pi and its register come together")
        self.assertFalse(hat_zeile, "state of 01.12.2026: the register of pi is open")

    LISTE_JITI = os.path.join(HIER, "windows-x64", "fremd-ordner-jiti.txt")

    def test_the_folder_list_of_jiti_is_well_formed_and_passes_the_checker(self):
        # jiti 2.7.0, the loader of extensions of pi (contract gate, section 9): 16 files of the npm archive (measured); with its line and
        # the exception for exactly its folder only the missing register entry is red, as for pi
        eintraege, probleme = self.bau.ordner_liste_lesen(lesen(self.LISTE_JITI))
        self.assertEqual(probleme, [])
        pfade = [p for _, p in eintraege]
        self.assertEqual(len(pfade), 16)
        for datei in ("package.json", "LICENSE", "dist/jiti.cjs", "dist/babel.cjs", "lib/jiti.mjs"):
            self.assertIn(datei, pfade)
        with tempfile.TemporaryDirectory(prefix="wb-fremd-jiti-") as wurzel:
            rust = self.kopie(wurzel)
            os.makedirs(os.path.join(rust, "spec", "paket"))
            shutil.copy(os.path.join(RUST, "spec", "paket", "referenz.py"), os.path.join(rust, "spec", "paket"))
            shutil.copy(self.LISTE_JITI, os.path.join(rust, "paket", "windows-x64"))
            with open(os.path.join(rust, "paket", "windows-x64", "ausschluss.txt"), "w", encoding="utf-8") as f:
                f.write("*.js  # no Node program in the package\n*.mjs  # no Node program in the package\n"
                        "!lib/pi/node_modules/jiti/  # jiti is pinned file by file in its folder list\n")
            sha = self.bau.sha256_datei(self.LISTE_JITI)
            with open(os.path.join(rust, "paket", "windows-x64", "lieferumfang.txt"), "a", encoding="utf-8") as f:
                f.write(f"daten lib/pi/node_modules/jiti fremd-ordner:jiti:2.7.0:{sha}\n")
            probleme = self.bau.fremd_pruefen(rust)
            self.assertEqual([(p[0], p[2]) for p in probleme], [("ohne_verzeichnis", "jiti")], probleme)

    def test_the_line_of_jiti_comes_only_with_the_line_of_pi(self):
        # pi loads an extension only with jiti 2.7.0 next to its bundle (contract gate, OPEN 1, M3): the two lines come together
        liefer = [z.split() for z in lesen(os.path.join(self.WINDOWS, "lieferumfang.txt")).split("\n") if z and not z.startswith("#")]
        hat_pi = any(len(z) == 3 and z[2].startswith("fremd-ordner:pi-buendel:") for z in liefer)
        hat_jiti = any(len(z) == 3 and z[2].startswith("fremd-ordner:jiti:2.7.0:") for z in liefer)
        self.assertEqual(hat_pi, hat_jiti, "the line of jiti and the line of pi come together")


class Lieferliste(unittest.TestCase):
    """The checker `bau.py lieferliste` (contract paket, part B, "Ausschlussliste und LocalDumps des Windows-Pakets"; decisions of the
    orchestrator, 01.12.2026, items 1 and 4) on a synthetic tree with the real exclusion list, the real LocalDumps list and the reference of
    the contract. Every red case returns to the green start state (counter-case)."""

    LISTE = ("dienst bin/wb-plattform.exe bin:plattform:wb-plattform\n"
             "programm bin/wb-dienst.exe bin:dienst:wb-dienst\n"
             "programm bin/wb-bruecke.exe bin:bruecke:wb-bruecke\n"
             "dienst lib/wb-halter.exe bin:halter:werkbank-halter\n"
             "dienst lib/wb-helfer.exe bin:plattform-helfer:wb-helfer\n"
             "dienst lib/werkbank-stelle.exe bin:stelle:werkbank-stelle\n"
             "programm bin/modellweg.exe bin:modellweg:modellweg\n"
             "programm bin/werkbank-anmelden.exe bin:anmelden:werkbank-anmelden\n"
             "programm bin/such-mcp.exe bin:such-mcp:such-mcp\n"
             "daten lizenzen/sbom.cdx.json erzeugt:sbom\n"
             f"programm lib/bun/bun.exe fremd:bun:1.4.4:{SHA_A}\n"
             f"lizenz lizenzen/bun/webkit-copying.lib fremd:webkit-lgpl:1.0:{SHA_B}\n"
             "lizenz lizenzen/drittkomponenten.txt datei:paket/windows-x64/drittkomponenten.txt\n") + eigene_zeilen("windows-x64")

    @classmethod
    def setUpClass(cls):
        cls.bau = modul_laden("bau_lieferliste", BAU)

    def schreiben(self, name, text):
        with open(os.path.join(self.rust, "paket", "windows-x64", name), "w", encoding="utf-8") as f:
            f.write(text)

    def setUp(self):
        self.wurzel = tempfile.mkdtemp(prefix="wb-lieferliste-test-")
        self.rust = os.path.join(self.wurzel, "rust")
        os.makedirs(os.path.join(self.rust, "paket", "windows-x64"))
        huellen_kopieren(self.rust)
        os.makedirs(os.path.join(self.rust, "spec", "paket"))
        shutil.copy(os.path.join(RUST, "spec", "paket", "referenz.py"), os.path.join(self.rust, "spec", "paket"))
        self.ausschluss = lesen(os.path.join(HIER, "windows-x64", "ausschluss.txt"))
        self.localdumps = lesen(os.path.join(HIER, "windows-x64", "localdumps.txt"))
        self.merge_modul = lesen(os.path.join(HIER, "windows-x64", "merge-module.txt"))
        self.dritt = lesen(os.path.join(HIER, "windows-x64", "drittkomponenten.txt"))
        self.schreiben("lieferumfang.txt", self.LISTE)
        self.schreiben("ausschluss.txt", self.ausschluss)
        self.schreiben("localdumps.txt", self.localdumps)
        self.schreiben("merge-module.txt", self.merge_modul)
        self.schreiben("drittkomponenten.txt", self.dritt)

    def test_the_list_of_third_party_components_is_needed_with_its_microsoft_entry(self):
        # legal question Microsoft 1 (contract OPEN 34; decision of the operator, 03.12.2026): every case is red, the start state green
        zeile = "lizenz lizenzen/drittkomponenten.txt datei:paket/windows-x64/drittkomponenten.txt\n"
        for liste in (self.LISTE.replace(zeile, ""), self.LISTE.replace(zeile, zeile.replace("lizenz ", "daten ")),
                      self.LISTE.replace(zeile, zeile.replace("datei:", "fremd:")), self.LISTE + zeile):
            with self.subTest(liste=liste[-90:]):
                self.schreiben("lieferumfang.txt", liste)
                self.assertEqual(self.codes(), ["drittkomponenten_fehlt"])
                self.gruen()
        os.remove(os.path.join(self.rust, "paket", "windows-x64", "drittkomponenten.txt"))
        self.assertEqual(self.codes(), ["drittkomponenten_fehlt"], "the line names a missing file")
        self.schreiben("drittkomponenten.txt", self.dritt)
        weg = [self.dritt.replace("=== Microsoft Visual C++ Runtime ===", "=== Laufzeit ===")]
        for satz in ("Microsoft_VC143_CRT_x64.msm", "https://visualstudio.microsoft.com/license-terms/vs2022-ga-community/",
                     "nicht zurueckentwickelt", "nur als Teil von Werkbank weitergegeben"):
            self.assertIn(satz, self.dritt)
            weg.append(self.dritt.replace(satz, "x"))
        for i, text in enumerate(weg):
            with self.subTest(fall=i):
                self.schreiben("drittkomponenten.txt", text)
                self.assertEqual(self.codes(), ["drittkomponenten_eintrag"])
        # the conditions in another entry do not count for the runtime of Microsoft
        teile = self.dritt.split("=== Bun 1.4.4 ===")
        self.schreiben("drittkomponenten.txt", teile[0].replace("nicht zurueckentwickelt", "x") + "=== Bun 1.4.4 ===\nnicht zurueckentwickelt\n" + teile[1])
        self.assertEqual(self.codes(), ["drittkomponenten_eintrag"])
        self.gruen()
        # without the merge module (no MSI with the runtime) the list is no duty of this check; the missing merge module itself is red
        os.remove(os.path.join(self.rust, "paket", "windows-x64", "merge-module.txt"))
        self.schreiben("lieferumfang.txt", self.LISTE.replace(zeile, ""))
        self.assertEqual(self.codes(), ["mergemodul_fehlt"])
        self.gruen()

    def tearDown(self):
        shutil.rmtree(self.wurzel, ignore_errors=True)

    def codes(self):
        return sorted({p[0] for p in self.bau.lieferliste_pruefen(self.rust)})

    def gruen(self):
        self.schreiben("lieferumfang.txt", self.LISTE)
        self.schreiben("ausschluss.txt", self.ausschluss)
        self.schreiben("localdumps.txt", self.localdumps)
        self.schreiben("merge-module.txt", self.merge_modul)
        self.schreiben("drittkomponenten.txt", self.dritt)
        self.assertEqual(self.bau.lieferliste_pruefen(self.rust), [], "counter-case: the start state")

    def test_the_start_state_is_green(self):
        self.assertEqual(self.bau.lieferliste_pruefen(self.rust), [])

    def test_the_program_of_the_stand_in_in_the_positive_list_is_red(self):
        # the target is a name the exclusion list does not hit, so only the source makes it red
        for zeile in ("programm bin/hilfe.exe bin:einschluss:einschluss-attrappe", "programm bin/hilfe.exe bin:einschluss-attrappe:hilfe"):
            with self.subTest(zeile=zeile):
                self.schreiben("lieferumfang.txt", self.LISTE + zeile + "\n")
                probleme = self.bau.lieferliste_pruefen(self.rust)
                self.assertEqual([p[0] for p in probleme], ["attrappe_im_lieferumfang"])
                self.assertIn("bin/hilfe.exe", probleme[0][2])
                self.gruen()
        # a comment that names the program stays free, and so does a program whose name only contains the word
        self.schreiben("lieferumfang.txt", self.LISTE + "# einschluss-attrappe bin:einschluss:einschluss-attrappe\n"
                       "programm bin/hilfe.exe bin:einschluss:einschluss-attrappe-pruefer\n")
        self.assertEqual(self.bau.lieferliste_pruefen(self.rust), [])
        self.gruen()

    def test_missing_lists_are_red(self):
        for name, code in (("ausschluss.txt", "ausschluss_fehlt"), ("localdumps.txt", "localdumps_fehlt"), ("lieferumfang.txt", "liste_fehlt"),
                           ("merge-module.txt", "mergemodul_fehlt")):
            with self.subTest(name=name):
                os.remove(os.path.join(self.rust, "paket", "windows-x64", name))
                self.assertIn(code, self.codes())
                self.gruen()

    def test_the_list_of_the_merge_module_needs_one_line_of_the_crt_module(self):
        zeile = next(z for z in self.merge_modul.split("\n") if z and not z.startswith("#"))
        for text, code in (("# only a comment\n", "mergemodul_form"),
                           (self.merge_modul + zeile + "\n", "mergemodul_form"),
                           (self.merge_modul.replace(zeile, zeile.replace(" 14.44.35211 ", " neu ")), "mergemodul_form"),
                           (self.merge_modul.replace(zeile, zeile[:-1]), "mergemodul_form"),
                           (self.merge_modul.replace(zeile, zeile.replace(zeile.split()[3], zeile.split()[3].upper())), "mergemodul_form"),
                           (self.merge_modul.replace("Microsoft_VC143_CRT_x64.msm", "Microsoft_VC143_MFC_x64.msm"), "mergemodul_name"),
                           (self.merge_modul.replace("/MergeModules/", "/Andere/"), "mergemodul_name"),
                           (self.merge_modul.replace(zeile, zeile.replace("Microsoft_VC143_CRT_x64.msm", "Microsoft_VC143_DebugCRT_x64.msm", 1)),
                            "mergemodul_name")):
            with self.subTest(text=text[-120:]):
                self.schreiben("merge-module.txt", text)
                self.assertEqual(self.codes(), [code])
                self.gruen()

    def test_every_mandatory_pattern_is_needed(self):
        for muster in self.bau.AUSSCHLUSS_PFLICHT["windows-x64"]:
            with self.subTest(muster=muster):
                self.schreiben("ausschluss.txt", "".join(z + "\n" for z in self.ausschluss.split("\n") if z and not z.startswith(muster + "  # ")))
                self.assertEqual(self.codes(), ["ausschluss_pflicht"])
        self.gruen()

    def test_a_malformed_exclusion_line_is_red(self):
        for zeile in ("*.log\n", "*.log  # too short\n", "bin/*.exe  # no such pattern is allowed here\n", "!lib/x/  # short\n"):
            with self.subTest(zeile=zeile):
                self.schreiben("ausschluss.txt", self.ausschluss + zeile)
                self.assertIn("ausschluss_form", self.codes())
        self.gruen()

    def test_a_listed_target_or_program_that_the_exclusion_list_hits_is_red(self):
        for zeile in ("programm bin/helfer.ps1 datei:paket/windows-x64/helfer.ps1\n", "daten bin/wb-dienst.pdb datei:x/wb-dienst.pdb\n",
                      "programm bin/wb-attrappe.exe bin:einschluss:wb-attrappe\n", "programm bin/lauf-attrappe.exe bin:lauf:lauf-attrappe\n",
                      "programm bin/x.exe bin:placeholder:x\n", "daten tests/x.json datei:x/x.json\n", "programm bin/wix.exe datei:x/wix.exe\n",
                      "daten lib/x/cli.JS datei:x/cli.js\n", f"programm lib/x/x.cmd fremd:x:1.0:{SHA_A}\n"):
            with self.subTest(zeile=zeile):
                self.schreiben("lieferumfang.txt", self.LISTE + zeile)
                self.assertEqual(self.codes(), ["ausschluss_getroffen"])
        self.gruen()

    def test_an_exception_without_its_folder_line_lifts_nothing(self):
        # without a line fremd-ordner: an exception `!bin/` would let a script below bin/ pass the ending patterns
        self.schreiben("ausschluss.txt", self.ausschluss + "!bin/  # an exception for a folder without a folder line\n")
        self.assertEqual(self.codes(), ["ausnahme_ohne_ordner"])
        self.schreiben("lieferumfang.txt", self.LISTE + "programm bin/helfer.ps1 datei:paket/windows-x64/helfer.ps1\n")
        self.assertEqual(self.codes(), ["ausnahme_ohne_ordner", "ausschluss_getroffen"])
        self.gruen()

    def test_the_licence_texts_of_bun_are_not_hit(self):
        # the endings .md, .txt and .lib of the licence texts stand in no pattern; the real positive list passes the real exclusion list
        self.schreiben("lieferumfang.txt", lesen(os.path.join(HIER, "windows-x64", "lieferumfang.txt")))
        # the real list delivers the template of the policy hook (contract gate, section 10); its file is in the tree
        self.schreiben("copilot-policy-wb-gate.json", lesen(os.path.join(HIER, "windows-x64", "copilot-policy-wb-gate.json")))
        self.assertEqual(self.codes(), [])

    def test_the_key_is_exactly_the_file_name_of_the_delivered_file(self):
        # halter contract OPEN 37: the crate builds werkbank-halter.exe, the package delivers lib/wb-halter.exe; a key under the crate name
        # would leave the delivered program without DumpCount 0, and it would end with exit 5
        for alt, neu in (("wb-halter.exe lib/wb-halter.exe", "werkbank-halter.exe lib/wb-halter.exe"),
                         ("modellweg.exe bin/modellweg.exe", "werkbank-modellweg.exe bin/modellweg.exe")):
            with self.subTest(neu=neu):
                self.schreiben("localdumps.txt", self.localdumps.replace(alt, neu))
                self.assertEqual(self.codes(), ["localdumps_name"])
        self.gruen()

    def test_a_malformed_key_line_is_red(self):
        for alt, neu in (("wb-halter.exe lib/wb-halter.exe", "WB-Halter.exe lib/wb-halter.exe"),
                         ("wb-halter.exe lib/wb-halter.exe", "wb-halter lib/wb-halter.exe"),
                         ("wb-halter.exe lib/wb-halter.exe", "wb-halter.exe  lib/wb-halter.exe"),
                         ("wb-halter.exe lib/wb-halter.exe", "wb-halter.exe lib\\wb-halter.exe")):
            with self.subTest(neu=neu):
                self.schreiben("localdumps.txt", self.localdumps.replace(alt, neu))
                self.assertIn("localdumps_form", self.codes())
        self.gruen()

    def test_a_key_needs_a_delivered_program(self):
        for zeile in ("wb-alt.exe bin/wb-alt.exe\n", "sbom.cdx.json lizenzen/sbom.cdx.json\n".replace("sbom.cdx.json ", "sbom.exe ")):
            with self.subTest(zeile=zeile):
                self.schreiben("localdumps.txt", self.localdumps + zeile)
                self.assertIn("localdumps_ohne_ziel", self.codes())
        self.schreiben("lieferumfang.txt", self.LISTE + "daten lib/x/daten.exe datei:x/daten.exe\n")
        self.schreiben("localdumps.txt", self.localdumps + "daten.exe lib/x/daten.exe\n")
        self.assertEqual(self.codes(), ["localdumps_ohne_ziel"], "a file of kind daten is no program")
        self.gruen()

    def test_a_key_twice_is_red(self):
        self.schreiben("localdumps.txt", self.localdumps + "wb-dienst.exe bin/wb-dienst.exe\n")
        self.assertEqual(self.codes(), ["localdumps_doppelt"])
        self.gruen()

    def test_a_key_shared_by_two_delivered_files_is_red(self):
        self.schreiben("lieferumfang.txt", self.LISTE + "programm lib/alt/modellweg.exe bin:modellweg:modellweg-alt\n")
        self.assertEqual(self.codes(), ["localdumps_mehrdeutig"])
        self.gruen()

    def test_every_program_with_a_start_check_needs_its_key(self):
        quellen = {z.split()[2]: z.split()[1] for z in self.LISTE.split("\n") if z}
        for quelle in self.bau.LOCALDUMPS_PFLICHT:
            with self.subTest(quelle=quelle):
                name = quellen[quelle].rsplit("/", 1)[-1]
                self.schreiben("localdumps.txt", "".join(z + "\n" for z in self.localdumps.split("\n") if z and not z.startswith(name + " ")))
                self.assertEqual(self.codes(), ["localdumps_pflicht"])
        self.gruen()

    def test_the_platform_service_has_a_key_without_a_start_check(self):
        # decision of the orchestrator, 01.12.2026: wb-plattform.exe gets DumpCount 0, but no start check, because the service holds no
        # secret today; its line is not mandatory, a wrong key for it is red like any other
        self.assertNotIn("bin:plattform:wb-plattform", self.bau.LOCALDUMPS_PFLICHT)
        self.assertIn("wb-plattform.exe bin/wb-plattform.exe\n", self.localdumps)
        self.schreiben("localdumps.txt", self.localdumps.replace("wb-plattform.exe bin/wb-plattform.exe\n", ""))
        self.assertEqual(self.codes(), [], "counter-case: without a start check its line is no duty")
        for alt, neu in (("wb-plattform.exe bin/", "plattform.exe bin/"), ("wb-plattform.exe bin/wb-plattform.exe", "wb-plattform.exe bin/plattform.exe")):
            with self.subTest(neu=neu):
                self.schreiben("localdumps.txt", self.localdumps.replace(alt, neu))
                self.assertIn("localdumps_name" if neu.startswith("plattform") else "localdumps_ohne_ziel", self.codes())
        self.gruen()

    def test_the_program_of_copilot_that_holds_the_token_needs_its_extern_key(self):
        # OPEN 12 a of the contract anmelden, measured in the VM: copilot.cmd -> node.exe -> copilot.exe; copilot.exe holds the token
        self.schreiben("localdumps.txt", self.localdumps.replace("copilot.exe extern\n", ""))
        self.assertEqual(self.codes(), ["localdumps_pflicht"])
        self.schreiben("localdumps.txt", self.localdumps.replace("copilot.exe extern", "copilot.exe bin/copilot.exe"))
        self.assertEqual(self.codes(), ["localdumps_ohne_ziel"], "copilot.exe is no file of the package")
        self.gruen()

    def test_node_never_gets_a_key(self):
        for zeile in ("node.exe extern\n", "node.exe bin/node.exe\n"):
            with self.subTest(zeile=zeile):
                self.schreiben("localdumps.txt", self.localdumps + zeile)
                self.assertEqual(self.codes(), ["localdumps_verboten"])
        self.gruen()

    def test_an_extern_key_must_not_name_a_delivered_file(self):
        self.schreiben("localdumps.txt", self.localdumps + "such-mcp.exe extern\n")
        self.assertEqual(self.codes(), ["localdumps_extern"])
        self.gruen()

    def test_a_program_that_is_not_delivered_needs_no_key(self):
        self.schreiben("lieferumfang.txt", "".join(z + "\n" for z in self.LISTE.split("\n") if z and "werkbank-anmelden" not in z))
        self.schreiben("localdumps.txt", "".join(z + "\n" for z in self.localdumps.split("\n") if z and not z.startswith("werkbank-anmelden.exe ")))
        self.assertEqual(self.codes(), [])

    def laufzeiten_dazu(self):
        """The command `lieferliste` also checks the list of the foreign runtimes (laufzeiten_pruefen): the throwaway tree gets the real
        runtime files, with the sums of its own bun line."""
        for d in ("paket/ubuntu-26.04-x64/node-mindest.txt", "crates/lauf/src/gate.rs"):
            os.makedirs(os.path.dirname(os.path.join(self.rust, d)), exist_ok=True)
            shutil.copy(os.path.join(RUST, d), os.path.join(self.rust, d))
        echt = "cb1d8e6564e655e49d30cead359750a1cbbd12f42651caa4b62244d7bd93c244"
        text = lesen(os.path.join(HIER, "laufzeiten.txt"))
        self.assertEqual(text.count(echt), 1)
        with open(os.path.join(self.rust, "paket", "laufzeiten.txt"), "w", encoding="utf-8", newline="") as f:
            f.write(text.replace(echt, SHA_A))

    def test_the_command_ends_with_65_and_names_the_code(self):
        self.laufzeiten_dazu()
        self.schreiben("localdumps.txt", self.localdumps.replace("wb-halter.exe lib/", "werkbank-halter.exe lib/"))
        r = subprocess.run([sys.executable, "-I", "-B", BAU, "lieferliste", "--rust", self.rust], capture_output=True, text=True, check=False)
        self.assertEqual(r.returncode, 65)
        self.assertTrue(r.stderr.startswith("paket.localdumps_name: "), r.stderr)
        self.gruen()
        r = subprocess.run([sys.executable, "-I", "-B", BAU, "lieferliste", "--rust", self.rust], capture_output=True, text=True, check=False)
        self.assertEqual((r.returncode, r.stdout), (0, "lieferliste: gruen\n"), r.stderr)


    # The source form eigen: and the exception !<path> (contract paket, "Quellenform eigen:"; contract gate, E2): the start state ships the
    # shells of EIGEN_ZIELE; every case below is red, and the start state is green again. No case counts the lines: a further shell
    # (a further target in EIGEN_ZIELE) leaves them valid.
    def test_the_shells_need_their_exception_and_their_pinned_file(self):
        zeilen = eigene_zeilen("windows-x64").splitlines(True)
        pi_zeilen = [z for z in zeilen if z.split()[1] == "lib/gate/pi/wb-gate.js"]
        self.assertEqual(len(pi_zeilen), 1, zeilen)
        pi = pi_zeilen[0]
        recall_zeilen = [z for z in zeilen if z.split()[1] == "lib/brain/pi/wb-recall.js"]
        self.assertEqual(len(recall_zeilen), 1, zeilen)
        recall = recall_zeilen[0]
        sha = pi.split(":")[-1].strip()
        recall_sha = recall.split(":")[-1].strip()
        faelle = (
            ("ohne Ausnahme", self.LISTE, "".join(z + "\n" for z in self.ausschluss.split("\n")[:-1] if "lib/gate/pi/" not in z),
             ["ausschluss_getroffen"]),
            ("andere sha256", self.LISTE.replace(sha, "0" * 64), self.ausschluss, ["eigen_sha"]),
            ("Datei fehlt", self.LISTE.replace("eigen:huellen/pi/wb-gate.js", "eigen:huellen/pi/fehlt.js"), self.ausschluss, ["eigen_fehlt"]),
            ("Art programm", self.LISTE.replace(pi, pi.replace("daten ", "programm ")), self.ausschluss, ["eigen_form"]),
            ("Quelle mit ..", self.LISTE.replace("eigen:huellen/pi/", "eigen:huellen/../huellen/pi/"), self.ausschluss, ["eigen_form"]),
            ("dritte JS-Datei", self.LISTE + pi.replace("lib/gate/pi/wb-gate.js", "lib/gate/x/wb-gate.js"),
             self.ausschluss + "!lib/gate/x/wb-gate.js  # a third script through the same form\n", ["eigen_ziel"]),
            ("Ausnahme ohne Zeile", self.LISTE.replace(pi, ""), self.ausschluss, ["ausnahme_ohne_eigen"]),
            ("Ausnahme fuer eine Datei mit datei:", self.LISTE.replace(pi, pi.replace("eigen:huellen/pi/wb-gate.js:" + sha, "datei:huellen/pi/wb-gate.js")),
             self.ausschluss, ["ausnahme_ohne_eigen", "ausschluss_getroffen"]),
            ("Nachbar mit datei:", self.LISTE + "daten lib/gate/pi/zweit.js datei:huellen/pi/wb-gate.js\n", self.ausschluss, ["ausschluss_getroffen"]),
            # the recall shells (contract brain-hooks, section 4.7) are listed targets of their own, with the same checks
            ("Recall ohne Ausnahme", self.LISTE, "".join(z + "\n" for z in self.ausschluss.split("\n")[:-1] if "lib/brain/pi/" not in z),
             ["ausschluss_getroffen"]),
            ("Recall andere sha256", self.LISTE.replace(recall_sha, "0" * 64), self.ausschluss, ["eigen_sha"]),
            ("Recall-Ausnahme ohne Zeile", self.LISTE.replace(recall, ""), self.ausschluss, ["ausnahme_ohne_eigen"]),
            ("fremdes Ziel unter brain", self.LISTE + recall.replace("lib/brain/pi/wb-recall.js", "lib/brain/x/wb-recall.js"),
             self.ausschluss + "!lib/brain/x/wb-recall.js  # a further script through the same form\n", ["eigen_ziel"]),
            ("zweite Recall-Datei je Harness", self.LISTE + recall.replace("lib/brain/pi/wb-recall.js", "lib/brain/pi/wb-recall2.js"),
             self.ausschluss + "!lib/brain/pi/wb-recall2.js  # a second recall script of the same harness\n", ["eigen_ziel"]),
        )
        for name, liste, ausschluss, codes in faelle:
            with self.subTest(fall=name):
                self.schreiben("lieferumfang.txt", liste)
                self.schreiben("ausschluss.txt", ausschluss)
                self.assertEqual(self.codes(), codes)
                self.gruen()

    def test_the_real_shells_are_exactly_the_targets_of_the_contract(self):
        # the lines eigen: and the exceptions !<path> name exactly the set EIGEN_ZIELE of the platform, whatever its size
        for plattform in ("windows-x64", "ubuntu-26.04-x64"):
            with self.subTest(plattform=plattform):
                ziele = sorted(z.split()[1] for z in eigene_zeilen(plattform).splitlines())
                self.assertEqual(len(ziele), len(set(ziele)), ziele)
                self.assertEqual(set(ziele), set(self.bau.EIGEN_ZIELE[plattform]))
                ausschluss = lesen(os.path.join(HIER, plattform, "ausschluss.txt"))
                ausnahmen = sorted(z.split("  # ")[0][1:] for z in ausschluss.split("\n") if z.startswith("!") and not z.split("  # ")[0].endswith("/"))
                self.assertEqual(ausnahmen, ziele)
                self.assertEqual(self.bau.lieferliste_pruefen(RUST, plattform), [])



class LieferlisteEcht(unittest.TestCase):
    """The real lists of the Windows package: positive list, exclusion list, LocalDumps list and the mandatory files of the reference."""

    WINDOWS = os.path.join(HIER, "windows-x64")

    @classmethod
    def setUpClass(cls):
        cls.bau = modul_laden("bau_lieferliste_echt", BAU)

    def test_the_check_is_green_on_the_real_files(self):
        self.assertEqual(self.bau.lieferliste_pruefen(RUST), [])

    def test_the_keys_name_the_five_programs_with_a_start_check_and_the_platform_service(self):
        zeilen = [z.split() for z in lesen(os.path.join(self.WINDOWS, "localdumps.txt")).split("\n") if z and not z.startswith("#")]
        self.assertEqual(sorted(z[0] for z in zeilen), ["copilot.exe", "modellweg.exe", "wb-bruecke.exe", "wb-dienst.exe", "wb-halter.exe",
                                                        "wb-helfer.exe", "wb-plattform.exe", "werkbank-anmelden.exe", "werkbank-stelle.exe"])
        # decision of the orchestrator, 04.12.2026: the admin helper gets DumpCount 0 like wb-halter, without a start check yet
        self.assertIn(["wb-helfer.exe", "lib/wb-helfer.exe"], zeilen)
        self.assertNotIn("bin:plattform-helfer:wb-helfer", self.bau.LOCALDUMPS_PFLICHT)
        self.assertIn(["wb-halter.exe", "lib/wb-halter.exe"], zeilen)
        self.assertIn(["werkbank-stelle.exe", "lib/werkbank-stelle.exe"], zeilen)
        self.assertIn(["wb-plattform.exe", "bin/wb-plattform.exe"], zeilen, "decision of the orchestrator, 01.12.2026: DumpCount 0, no start check")
        self.assertEqual(len(self.bau.LOCALDUMPS_PFLICHT), 6)
        self.assertIn(["copilot.exe", "extern"], zeilen, "copilot.exe holds the token of copilot (measured in the VM); no start check")
        self.assertNotIn("node.exe", [z[0] for z in zeilen])

    def test_the_holder_is_a_mandatory_file_under_lib_and_stands_in_the_positive_list(self):
        referenz = modul_laden("referenz_lieferliste", os.path.join(RUST, "spec", "paket", "referenz.py"))
        pflicht = dict(referenz.PFLICHTDATEIEN["windows-x64"])
        self.assertEqual(pflicht.get("lib/wb-halter.exe"), "dienst")
        self.assertNotIn("bin/wb-halter.exe", pflicht, "alt: bin/wb-halter.exe (addendum W10)")
        positiv = self.bau.positiv_zeilen(lesen(os.path.join(self.WINDOWS, "lieferumfang.txt")))
        self.assertIn(("dienst", "lib/wb-halter.exe", "bin:halter:werkbank-halter"), positiv)
        # the admin helper (contract windows-einschluss, "Admin-Helfer (`helfer`)"): a service below lib/, not a mandatory file
        self.assertIn(("dienst", "lib/wb-helfer.exe", "bin:plattform-helfer:wb-helfer"), positiv)
        # the service part of the model route (contract modellweg, 17a.10, point 3): the program bin/modellweg.exe is a service
        self.assertIn(("dienst", "bin/modellweg.exe", "bin:modellweg:modellweg"), positiv)
        fehlend = sorted(p for p in pflicht if p not in {z for _, z, _ in positiv})
        self.assertEqual(fehlend, [], "every mandatory file has a line (bin/wb.exe since the program wb of werkbank-pruefen)")
        self.assertIn(("programm", "bin/wb.exe", "bin:werkbank-pruefen:wb"), positiv)

    def test_the_real_exclusion_list_is_read_by_the_reference(self):
        referenz = modul_laden("referenz_ausschluss", os.path.join(RUST, "spec", "paket", "referenz.py"))
        muster = referenz.ausschluss_lesen(lesen(os.path.join(self.WINDOWS, "ausschluss.txt")))
        for m in self.bau.AUSSCHLUSS_PFLICHT["windows-x64"]:
            self.assertIn(m, muster)
        self.assertNotIn("*.md", muster)
        self.assertNotIn("*.txt", muster)
        self.assertNotIn("*.lib", muster)


class PolicyVorlage(unittest.TestCase):
    """The template of the policy hook of copilot (contract gate, section 10; A67: delivered as data, never installed): the real files of
    both platforms are green; on a synthetic tree every break of the form is red with its code, and every red case returns to green."""

    UBUNTU_PROGRAMM = "programm usr/lib/werkbank/werkbank-gate bin:gate:wb-gate\n"
    UBUNTU_DATEN = "daten usr/share/werkbank/vorlage/copilot-policy-wb-gate.json datei:paket/ubuntu-26.04-x64/copilot-policy-wb-gate.json\n"

    @classmethod
    def setUpClass(cls):
        cls.bau = modul_laden("bau_policy_vorlage", BAU)

    def setUp(self):
        self.wurzel = tempfile.mkdtemp(prefix="wb-vorlage-test-")
        self.rust = os.path.join(self.wurzel, "rust")
        os.makedirs(os.path.join(self.rust, "paket", PLATTFORM))
        self.echt = lesen(os.path.join(HIER, PLATTFORM, "copilot-policy-wb-gate.json"))
        self.vorlage(self.echt)

    def tearDown(self):
        shutil.rmtree(self.wurzel, ignore_errors=True)

    def vorlage(self, text):
        with open(os.path.join(self.rust, "paket", PLATTFORM, "copilot-policy-wb-gate.json"), "w", encoding="utf-8") as f:
            f.write(text)

    def pruefe(self, liste=None):
        liste = self.UBUNTU_PROGRAMM + self.UBUNTU_DATEN if liste is None else liste
        return self.bau.policy_vorlage_pruefen(self.rust, PLATTFORM, self.bau.positiv_zeilen(liste))

    def gruen(self):
        self.vorlage(self.echt)
        self.assertEqual(self.pruefe(), [], "counter-case: the start state")

    def test_the_real_templates_of_both_platforms_are_green_and_name_the_program_of_the_positive_list(self):
        for plattform, programm in (("ubuntu-26.04-x64", "/usr/lib/werkbank/werkbank-gate"),
                                    ("windows-x64", "C:\\Program Files\\agent-workbench\\bin\\wb-gate.exe")):
            with self.subTest(plattform=plattform):
                positiv = self.bau.positiv_zeilen(lesen(os.path.join(HIER, plattform, "lieferumfang.txt")))
                self.assertEqual(self.bau.policy_vorlage_pruefen(RUST, plattform, positiv), [])
                ziel = self.bau.VORLAGE[plattform][0]
                self.assertEqual([a for a, z, _ in positiv if z == ziel], ["daten"], "delivered as data, never as a program or a unit")
                vorlage = json.loads(lesen(os.path.join(HIER, plattform, "copilot-policy-wb-gate.json")))
                self.assertEqual({e["exec"] for h in vorlage["hooks"].values() for e in h}, {programm})
                self.assertEqual({e["timeoutSec"] for h in vorlage["hooks"].values() for e in h}, {30}, "contract gate 6.3: 30, alt: 10")
                self.assertEqual([e.get("env") for h in vorlage["hooks"].values() for e in h], [self.bau.VORLAGE_ENV[plattform]] * 3)

    def test_no_line_of_either_list_puts_the_template_into_a_policy_folder(self):
        # G-19 and A67: the default is "not installed"; the package never writes into a policy folder of copilot
        for plattform in ("ubuntu-26.04-x64", "windows-x64"):
            text = lesen(os.path.join(HIER, plattform, "lieferumfang.txt")).lower()
            zeilen = [z for z in text.split("\n") if z and not z.startswith("#")]
            self.assertEqual([z for z in zeilen if "policy.d" in z or "github-copilot" in z or "programdata" in z], [], plattform)

    def test_a_list_without_program_and_template_needs_no_template(self):
        self.assertEqual(self.pruefe(""), [])
        self.assertEqual(self.pruefe("programm usr/lib/werkbank/rangkern bin:rangkern:rangkern\n"), [])

    def test_the_program_and_the_template_need_each_other_in_the_list(self):
        for liste, code in ((self.UBUNTU_PROGRAMM, "vorlage_fehlt"), (self.UBUNTU_DATEN, "vorlage_programm"),
                            (self.UBUNTU_PROGRAMM + self.UBUNTU_DATEN.replace("daten ", "programm "), "vorlage_fehlt"),
                            (self.UBUNTU_PROGRAMM + self.UBUNTU_DATEN * 2, "vorlage_fehlt"),
                            (self.UBUNTU_PROGRAMM.replace("programm ", "dienst ") + self.UBUNTU_DATEN, "vorlage_programm"),
                            (self.UBUNTU_PROGRAMM + self.UBUNTU_DATEN.replace("datei:paket/ubuntu-26.04-x64/copilot", "datei:paket/fehlt"),
                             "vorlage_fehlt")):
            with self.subTest(liste=liste):
                self.assertEqual([p[0] for p in self.pruefe(liste)], [code])
                self.gruen()

    def test_every_break_of_the_form_is_red(self):
        def hooks(f):
            v = json.loads(self.echt)
            f(v)
            return json.dumps(v)
        faelle = (
            ("{", "kein JSON"),
            (self.echt.replace('{"version": 1,', '{"version": 1, "version": 1,'), "Schluessel doppelt"),
            (hooks(lambda v: v.update(disableAllHooks=True)), "dritter Schluessel"),
            (hooks(lambda v: v.update(version=2)), "version 2"),
            (hooks(lambda v: v.update(version=True)), "version als Wahrheitswert"),
            (hooks(lambda v: v["hooks"].pop("postToolUse")), "Ereignis fehlt"),
            (hooks(lambda v: v["hooks"].update(userPromptSubmitted=[])), "viertes Ereignis"),
            (hooks(lambda v: v["hooks"]["preToolUse"].append(v["hooks"]["preToolUse"][0])), "zwei Eintraege"),
            (hooks(lambda v: v["hooks"]["preToolUse"][0].update(exec="/usr/bin/werkbank-gate")), "anderer Programmpfad"),
            (hooks(lambda v: v["hooks"]["preToolUse"][0].update(args=["pruefe", "--format", "copilot", "--ereignis", "nach"])), "falsches Ereignis"),
            (hooks(lambda v: v["hooks"]["sessionStart"][0].update(timeoutSec=10)), "timeoutSec 10 (alt)"),
            (hooks(lambda v: v["hooks"]["sessionStart"][0].update(timeoutSec=30.0)), "timeoutSec als Kommazahl"),
            (hooks(lambda v: v["hooks"]["postToolUse"][0].update(type="prompt")), "anderer Typ"),
            (hooks(lambda v: v["hooks"]["postToolUse"][0].update(bash="/usr/lib/werkbank/werkbank-gate")), "Eintrag mit bash"),
            (hooks(lambda v: v["hooks"]["postToolUse"][0].pop("timeoutSec")), "timeoutSec fehlt"),
        )
        for text, fall in faelle:
            with self.subTest(fall=fall):
                self.vorlage(text)
                self.assertEqual({p[0] for p in self.pruefe()}, {"vorlage_form"})
                self.gruen()

    # The second layer, measured on 10.12.2026 on the Linux build host with copilot 1.0.116 (cases of the contract start,
    # `rust/spec/start/konfigorte-copilot.py`, which reaches this tree only with the branch of the config places of copilot; open until
    # then): with a hook in the form of the template (`exec`, no shell) `env` of `settings.json` of
    # the agent reaches the program of the hook, and its `LD_PRELOAD` loads a library there (heim-env-exec-preload, red without the
    # block); the own block `env` of the hook holds (heim-env-exec-schicht, with this block); `env.PATH` steers no shell of a hook
    # (heim-env-pfad). LD_LIBRARY_PATH and LD_AUDIT are derived: the dynamic loader reads both like LD_PRELOAD.
    SCHICHT_GEMESSEN = {"BASH_ENV": "", "ENV": "", "PATH": "/usr/bin:/bin", "LD_PRELOAD": ""}

    def test_the_linux_template_pins_the_environment_of_each_hook_and_the_windows_template_has_no_block(self):
        vorlage = json.loads(self.echt)
        for ereignis, eintraege in vorlage["hooks"].items():
            with self.subTest(ereignis=ereignis):
                env = eintraege[0]["env"]
                self.assertEqual(env, dict(self.SCHICHT_GEMESSEN, LD_LIBRARY_PATH="", LD_AUDIT=""))
                self.assertLessEqual(self.SCHICHT_GEMESSEN.items(), env.items(), "the measured block is part of the template")
        self.assertEqual(self.bau.VORLAGE_ENV[PLATTFORM], json.loads(self.echt)["hooks"]["sessionStart"][0]["env"])
        windows = json.loads(lesen(os.path.join(HIER, "windows-x64", "copilot-policy-wb-gate.json")))
        self.assertEqual([e for h in windows["hooks"].values() for e in h if "env" in e], [], "Windows: no start form of copilot yet")
        self.assertIsNone(self.bau.VORLAGE_ENV["windows-x64"])

    def test_each_variable_of_the_block_is_needed_and_must_stay_empty_or_the_fixed_path(self):
        def hooks(ereignis, f):
            v = json.loads(self.echt)
            f(v["hooks"][ereignis][0]["env"])
            return json.dumps(v)
        agent = {"BASH_ENV": "/home/a/env.sh", "ENV": "/home/a/env.sh", "PATH": "/home/a/eigen/bin:/usr/bin:/bin",
                 "LD_PRELOAD": "/home/a/marke.so", "LD_LIBRARY_PATH": "/home/a/lib", "LD_AUDIT": "/home/a/audit.so"}
        for name in self.bau.VORLAGE_ENV[PLATTFORM]:
            for ereignis in ("sessionStart", "preToolUse", "postToolUse"):
                for fall, f in (("fehlt", lambda e, n=name: e.pop(n)), ("vom Agenten", lambda e, n=name: e.update({n: agent[n]})),
                                ("als Zahl", lambda e, n=name: e.update({n: 0}))):
                    with self.subTest(variable=name, ereignis=ereignis, fall=fall):
                        self.vorlage(hooks(ereignis, f))
                        self.assertEqual({p[0] for p in self.pruefe()}, {"vorlage_form"})
                        self.gruen()
        for fall, text in (("ohne Block", self.echt.replace(json.dumps(self.bau.VORLAGE_ENV[PLATTFORM]) + ", ", "", 1)),
                           ("fuenfte Variable", hooks("preToolUse", lambda e: e.update(HOME="/root"))),
                           ("Block als Liste", hooks("preToolUse", lambda e: None).replace(
                               json.dumps(self.bau.VORLAGE_ENV[PLATTFORM]), "[]", 1)),
                           ("Block doppelt", self.echt.replace('"env": ', '"env": {}, "env": ', 1))):
            with self.subTest(fall=fall):
                self.assertNotEqual(text, self.echt)
                self.vorlage(text)
                self.assertEqual({p[0] for p in self.pruefe()}, {"vorlage_form"})
                self.gruen()

    def test_the_windows_template_names_the_program_below_the_product_folder(self):
        positiv = self.bau.positiv_zeilen("programm bin/wb-gate.exe bin:gate:wb-gate\n"
                                          "daten vorlage/copilot-policy-wb-gate.json datei:paket/windows-x64/copilot-policy-wb-gate.json\n")
        os.makedirs(os.path.join(self.rust, "paket", "windows-x64"))
        with open(os.path.join(self.rust, "paket", "windows-x64", "copilot-policy-wb-gate.json"), "w", encoding="utf-8") as f:
            f.write(self.echt)
        self.assertEqual({p[0] for p in self.bau.policy_vorlage_pruefen(self.rust, "windows-x64", positiv)}, {"vorlage_form"},
                         "the Linux path is red under Windows")
        shutil.copy(os.path.join(HIER, "windows-x64", "copilot-policy-wb-gate.json"), os.path.join(self.rust, "paket", "windows-x64"))
        self.assertEqual(self.bau.policy_vorlage_pruefen(self.rust, "windows-x64", positiv), [])

    def test_the_build_of_the_deb_stops_on_a_broken_template(self):
        with open(os.path.join(self.rust, "paket", PLATTFORM, "lieferumfang.txt"), "w", encoding="utf-8") as f:
            f.write(self.UBUNTU_PROGRAMM + self.UBUNTU_DATEN)
        # the synthetic list ships no shells, so the exclusion list goes without their file exceptions (contract paket, "Quellenform eigen:")
        with open(os.path.join(self.rust, "paket", PLATTFORM, "ausschluss.txt"), "w", encoding="utf-8") as f:
            f.write(ohne_eigene_ausnahmen(lesen(os.path.join(HIER, PLATTFORM, "ausschluss.txt"))))
        os.makedirs(os.path.join(self.rust, "spec", "paket"))
        shutil.copy(os.path.join(RUST, "spec", "paket", "referenz.py"), os.path.join(self.rust, "spec", "paket"))
        self.vorlage(self.echt.replace('"timeoutSec": 30}],\n  "preToolUse"', '"timeoutSec": 10}],\n  "preToolUse"'))
        r = subprocess.run([sys.executable, "-I", "-B", BAU, "stufen", "--rust", self.rust, "--bindir", os.path.join(self.wurzel, "bin"),
                            "--stufe", os.path.join(self.wurzel, "stufe"), "--ausgabe", os.path.join(self.wurzel, "aus"), "--version", "0.1.0",
                            "--geruest"], capture_output=True, text=True, check=False)
        self.assertEqual(r.returncode, 65, r.stderr)
        self.assertTrue(r.stderr.startswith("paket.vorlage_form: "), r.stderr)


def pe(dlls=(), verzoegert=(), magie=0x20B, ladeflag=0x800, lc_groesse=0x140, lc_bytes=None, merkmale=0x160):
    """A minimal PE32+ file with one section that holds the import table, the delay import table, the names and a load config
    (IMAGE_LOAD_CONFIG_DIRECTORY64 with Size `lc_groesse` and DependentLoadFlags `ladeflag` at offset 78; `ladeflag=None` leaves data
    directory 10 empty; `lc_bytes` cuts the structure in the file to that many bytes at the end of the section). DllCharacteristics
    `merkmale` at offset 70 of the optional header: 0x160 is DYNAMIC_BASE, NX_COMPAT and HIGH_ENTROPY_VA, as both real builds carry."""
    va, roh_ort = 0x1000, 0x200
    n_imp, n_vz = len(dlls), len(verzoegert)
    imp_ort = 0
    vz_ort = imp_ort + 20 * (n_imp + 1)
    namen_ort = vz_ort + 32 * (n_vz + 1)
    namen, orte = b"", []
    for n in list(dlls) + list(verzoegert):
        orte.append(namen_ort + len(namen))
        namen += n.encode("ascii") + b"\0"
    daten = b""
    for i in range(n_imp):
        daten += struct.pack("<IIIII", 0, 0, 0, va + orte[i], 0)
    daten += bytes(20)
    for i in range(n_vz):
        daten += struct.pack("<IIIIIIII", 1, va + orte[n_imp + i], 0, 0, 0, 0, 0, 0)
    daten += bytes(32) + namen
    daten += bytes((-len(daten)) % 8)
    lc_ort = len(daten)
    if ladeflag is not None:
        lc = bytearray(max(lc_groesse, 80))
        struct.pack_into("<I", lc, 0, lc_groesse)
        struct.pack_into("<H", lc, 78, ladeflag)
        daten += bytes(lc[:lc_bytes] if lc_bytes is not None else lc)
    if lc_bytes is None:
        daten += bytes((-len(daten)) % 0x200)
    opt = bytearray(240)
    struct.pack_into("<H", opt, 0, magie)
    struct.pack_into("<H", opt, 70, merkmale)
    struct.pack_into("<I", opt, 108, 16)
    struct.pack_into("<II", opt, 112 + 8, va + imp_ort if n_imp else 0, 20 * (n_imp + 1))
    struct.pack_into("<II", opt, 112 + 8 * 10, va + lc_ort if ladeflag is not None else 0, lc_groesse if ladeflag is not None else 0)
    struct.pack_into("<II", opt, 112 + 8 * 13, va + vz_ort if n_vz else 0, 32 * (n_vz + 1))
    abschnitt = b".idata\0\0" + struct.pack("<IIIIIIHHI", len(daten), va, len(daten), roh_ort, 0, 0, 0, 0, 0xC0000040)
    kopf = b"MZ" + bytes(0x3A) + struct.pack("<I", 0x40) + b"PE\0\0" + struct.pack("<HHIIIHH", 0x8664, 1, 0, 0, 0, 240, 0x22) + bytes(opt) + abschnitt
    return kopf + bytes(roh_ort - len(kopf)) + daten


class CrtMergeModule(unittest.TestCase):
    """The checker `bau.py crt` (contract paket, part B, "C-Laufzeit dynamisch mit Merge Module"; decision of the orchestrator,
    01.12.2026, option B) on small synthetic PE32+ files: a program that imports VCRUNTIME140.dll and only DLLs of the merge module or of
    Windows is green; one without VCRUNTIME140.dll (static runtime) or with any other DLL is red."""

    WINDOWS_EIGEN = ("KERNEL32.dll", "ntdll.dll", "ADVAPI32.dll", "USERENV.dll", "WS2_32.dll", "bcryptprimitives.dll", "CRYPT32.dll",
                     "api-ms-win-core-synch-l1-2-0.dll")
    # the imports of the program wb-plattform of the measured msvc build (dynamic runtime)
    GEMESSEN = ("ADVAPI32.dll", "IPHLPAPI.DLL", "KERNEL32.dll", "USERENV.dll", "VCRUNTIME140.dll", "api-ms-win-core-synch-l1-2-0.dll",
                "api-ms-win-crt-heap-l1-1-0.dll", "api-ms-win-crt-locale-l1-1-0.dll", "api-ms-win-crt-math-l1-1-0.dll",
                "api-ms-win-crt-runtime-l1-1-0.dll", "api-ms-win-crt-stdio-l1-1-0.dll", "api-ms-win-crt-string-l1-1-0.dll", "bcrypt.dll",
                "kernelbase.dll", "ntdll.dll")
    DYNAMISCH = WINDOWS_EIGEN + ("VCRUNTIME140.dll",)

    @classmethod
    def setUpClass(cls):
        cls.bau = modul_laden("bau_crt", BAU)

    def setUp(self):
        self.ordner = tempfile.mkdtemp(prefix="wb-crt-test-")

    def tearDown(self):
        shutil.rmtree(self.ordner, ignore_errors=True)

    def datei(self, roh, name="p.exe"):
        pfad = os.path.join(self.ordner, name)
        with open(pfad, "wb") as f:
            f.write(roh)
        return pfad

    def test_the_reader_finds_the_imports_and_the_delay_imports(self):
        self.assertEqual(self.bau.pe_importe(pe(["KERNEL32.dll", "ntdll.dll"], ["SHELL32.dll"])), ["kernel32.dll", "ntdll.dll", "shell32.dll"])
        self.assertEqual(self.bau.pe_importe(pe()), [])

    def test_vcruntime_with_dlls_of_windows_is_green(self):
        self.assertEqual(self.bau.crt_pruefen([self.datei(pe(self.DYNAMISCH))]), [])
        self.assertEqual(self.bau.crt_pruefen([self.datei(pe(self.GEMESSEN))]), [], "the measured imports of a real program")

    def test_every_dll_of_the_merge_module_and_the_universal_crt_is_green(self):
        for dll in ("vcruntime140_1.dll", "MSVCP140.dll", "msvcp140_1.dll", "msvcp140_2.dll", "msvcp140_atomic_wait.dll",
                    "msvcp140_codecvt_ids.dll", "concrt140.dll", "vccorlib140.dll", "vcruntime140_threads.dll", "ucrtbase.dll",
                    "api-ms-win-crt-runtime-l1-1-0.dll", "api-ms-win-crt-time-l1-1-0.dll"):
            with self.subTest(dll=dll):
                self.assertEqual(self.bau.crt_pruefen([self.datei(pe(self.DYNAMISCH + (dll,)))]), [])
                self.assertEqual(self.bau.crt_pruefen([self.datei(pe(self.DYNAMISCH, [dll]))]), [], "delay import")

    def test_only_dlls_of_windows_without_vcruntime_is_red(self):
        # the static runtime (+crt-static, the old rule): no VCRUNTIME140.dll in the imports
        self.assertEqual([p[0] for p in self.bau.crt_pruefen([self.datei(pe(self.WINDOWS_EIGEN))])], ["crt_ohne_vcruntime"])
        self.assertEqual([p[0] for p in self.bau.crt_pruefen([self.datei(pe())])], ["crt_ohne_vcruntime"])
        self.assertEqual(self.bau.crt_pruefen([self.datei(pe(self.WINDOWS_EIGEN, ["VCRUNTIME140.dll"]))]), [],
                         "counter-case: as delay import it counts as well")

    def test_a_dll_neither_of_the_merge_module_nor_of_windows_is_red(self):
        for dll in ("msvcr120.dll", "msvcp120.dll", "vcruntime140d.dll", "ucrtbased.dll", "mfc140u.dll", "vcomp140.dll", "libssl-3-x64.dll",
                    "sqlite3.dll", "kernel32x.dll", "api-ms-win.dll"):
            with self.subTest(dll=dll):
                self.assertEqual([p[0] for p in self.bau.crt_pruefen([self.datei(pe(self.DYNAMISCH + (dll,)))])], ["crt_fremd_dll"])
                self.assertEqual([p[0] for p in self.bau.crt_pruefen([self.datei(pe(self.DYNAMISCH, [dll]))])], ["crt_fremd_dll"], "delay import")

    def test_the_lists_hold_the_measured_merge_module_and_no_foreign_runtime(self):
        self.assertEqual(len(self.bau.CRT_MSM_DLL), 10)
        self.assertIn(self.bau.CRT_PFLICHT, self.bau.CRT_MSM_DLL)
        self.assertFalse(self.bau.CRT_MSM_DLL & self.bau.SYSTEM_DLL)
        for n in self.bau.CRT_MSM_DLL | self.bau.SYSTEM_DLL:
            self.assertEqual(n, n.lower())
            self.assertFalse(n.endswith("d.dll") and n[:-5] + ".dll" in self.bau.CRT_MSM_DLL, n)

    def test_the_filter_engine_of_windows_is_a_dll_of_windows(self):
        # wb-plattform.exe imports fwpuclnt.dll for the lists of the filter engine (measured in the MSI build of the VM)
        self.assertIn("fwpuclnt.dll", self.bau.SYSTEM_DLL)
        self.assertEqual(self.bau.crt_pruefen([self.datei(pe(self.DYNAMISCH + ("FWPUCLNT.dll",)))]), [])

    def test_the_loopback_exceptions_of_windows_are_a_dll_of_windows(self):
        # wb-plattform.exe and wb-helfer.exe import firewallapi.dll for the loopback exceptions of the app containers (measured in the
        # MSI build of the VM on 05.12.2026); a DLL that is in no list stays foreign
        self.assertIn("firewallapi.dll", self.bau.SYSTEM_DLL)
        self.assertEqual(self.bau.crt_pruefen([self.datei(pe(self.DYNAMISCH + ("FirewallAPI.dll",)))]), [])
        self.assertEqual([p[0] for p in self.bau.crt_pruefen([self.datei(pe(self.DYNAMISCH + ("FirewallAPIx.dll",)))])], ["crt_fremd_dll"])

    # the imports of werkbank-fenster.exe outside the API sets (objdump -p on its gnu build, measured on 05.12.2026), in their case
    FENSTER_GEMESSEN = ("GDI32.dll", "KERNEL32.dll", "OPENGL32.dll", "SHELL32.dll", "USER32.dll", "advapi32.dll", "bcryptprimitives.dll",
                        "combase.dll", "dwmapi.dll", "imm32.dll", "ntdll.dll", "ole32.dll", "oleaut32.dll", "propsys.dll", "rpcrt4.dll",
                        "uiautomationcore.dll", "userenv.dll", "uxtheme.dll", "ws2_32.dll", "api-ms-win-core-winrt-error-l1-1-0.dll")

    def test_the_measured_imports_of_the_window_are_dlls_of_windows(self):
        self.assertEqual(self.bau.crt_pruefen([self.datei(pe(self.FENSTER_GEMESSEN + ("VCRUNTIME140.dll",)))]), [])
        for dll in ("dwmapi.dll", "gdi32.dll", "imm32.dll", "ole32.dll", "oleaut32.dll", "opengl32.dll", "propsys.dll", "rpcrt4.dll",
                    "uiautomationcore.dll", "uxtheme.dll"):
            with self.subTest(dll=dll):
                self.assertIn(dll, self.bau.SYSTEM_DLL)
                self.assertEqual(self.bau.crt_pruefen([self.datei(pe(self.DYNAMISCH, [dll.upper()]))]), [], "delay import")

    def test_a_near_name_of_a_dll_of_the_window_stays_foreign(self):
        # counter-case: only the measured names, no pattern; the software rasterizer of Mesa is not part of Windows
        for dll in ("opengl32x.dll", "opengl64.dll", "uiautomation.dll", "libEGL.dll", "libgallium_wgl.dll"):
            with self.subTest(dll=dll):
                self.assertEqual([p[0] for p in self.bau.crt_pruefen([self.datei(pe(self.DYNAMISCH + (dll,)))])], ["crt_fremd_dll"])

    def test_the_authorization_framework_of_windows_is_a_dll_of_windows(self):
        # einschluss-loeschen.exe and werkbank-lauf.exe import authz.dll for the access check of step 6d in winsys (measured in the MSI
        # build of the VM on 12.12.2026); a DLL that is in no list stays foreign
        self.assertIn("authz.dll", self.bau.SYSTEM_DLL)
        self.assertEqual(self.bau.crt_pruefen([self.datei(pe(self.DYNAMISCH + ("AUTHZ.dll",)))]), [])
        self.assertEqual(self.bau.crt_pruefen([self.datei(pe(self.DYNAMISCH, ["authz.dll"]))]), [], "delay import")
        self.assertEqual([p[0] for p in self.bau.crt_pruefen([self.datei(pe(self.DYNAMISCH + ("authzx.dll",)))])], ["crt_fremd_dll"])
        self.assertEqual([p[0] for p in self.bau.crt_pruefen([self.datei(pe(self.DYNAMISCH + ("authz.dll", "msvcr120.dll")))])], ["crt_fremd_dll"])

    def test_a_file_that_is_no_pe32_plus_is_red(self):
        for roh in (b"\x7fELF" + bytes(200), pe(["KERNEL32.dll"], magie=0x10B), pe(["KERNEL32.dll"])[:0x210], b"MZ"):
            with self.subTest(roh=roh[:8]):
                self.assertEqual([p[0] for p in self.bau.crt_pruefen([self.datei(roh)])], ["crt_pe_form"])
        self.assertEqual([p[0] for p in self.bau.crt_pruefen([os.path.join(self.ordner, "fehlt.exe")])], ["crt_pe_form"])

    def test_the_reader_finds_dependent_load_flags(self):
        self.assertEqual(self.bau.pe_ladeflag(pe(self.DYNAMISCH)), ("ok", 0x800))
        self.assertEqual(self.bau.pe_ladeflag(pe(self.DYNAMISCH, ladeflag=0)), ("ok", 0))
        self.assertEqual(self.bau.pe_ladeflag(pe(self.DYNAMISCH, lc_groesse=80)), ("ok", 0x800), "the smallest structure with the field")
        self.assertEqual(self.bau.pe_ladeflag(pe(self.DYNAMISCH, ladeflag=None)), ("fehlt", None))
        self.assertEqual(self.bau.pe_ladeflag(pe(self.DYNAMISCH, lc_groesse=0x40)), ("kurz", 0x40))
        with self.assertRaises(ValueError):
            self.bau.pe_ladeflag(pe(self.DYNAMISCH, magie=0x10B))
        # a load config RVA outside the sections (data directory 10 at offset 0x58 + 112 + 80 of the file of `pe`)
        roh = bytearray(pe(self.DYNAMISCH))
        struct.pack_into("<I", roh, 0x58 + 112 + 80, 0x9000)
        with self.assertRaises(ValueError):
            self.bau.pe_ladeflag(bytes(roh))
        self.assertEqual([p[0] for p in self.bau.crt_pruefen([self.datei(bytes(roh))])], ["crt_pe_form"])

    def test_dependent_load_flags_0x800_is_green(self):
        self.assertEqual(self.bau.crt_pruefen([self.datei(pe(self.GEMESSEN, ladeflag=0x800))]), [])
        self.assertEqual(self.bau.crt_pruefen([self.datei(pe(self.GEMESSEN, lc_groesse=80))]), [])

    def test_dependent_load_flags_other_than_0x800_is_red(self):
        for wert in (0, 0x100, 0x200, 0x400, 0x1000, 0x900, 0xFFFF):
            with self.subTest(wert=wert):
                probleme = self.bau.crt_pruefen([self.datei(pe(self.GEMESSEN, ladeflag=wert))])
                self.assertEqual([p[0] for p in probleme], ["crt_ladeflag_falsch"])
                self.assertTrue(probleme[0][2].endswith(f": {wert:#x}"), probleme)

    def test_a_program_without_load_config_is_red(self):
        self.assertEqual([p[0] for p in self.bau.crt_pruefen([self.datei(pe(self.GEMESSEN, ladeflag=None))])], ["crt_ladeflag_fehlt"])

    def test_a_load_config_that_ends_before_the_field_is_red(self):
        # by its own Size (0x40 is the size of older linkers, 79 one byte short), and by the end of the section in the file
        for kwargs in ({"lc_groesse": 0x40}, {"lc_groesse": 79}, {"lc_bytes": 79}, {"lc_bytes": 2}):
            with self.subTest(**kwargs):
                self.assertEqual([p[0] for p in self.bau.crt_pruefen([self.datei(pe(self.GEMESSEN, **kwargs))])], ["crt_ladeflag_kurz"])

    def test_the_load_flag_is_checked_besides_the_imports(self):
        probleme = self.bau.crt_pruefen([self.datei(pe(self.WINDOWS_EIGEN, ladeflag=0))])
        self.assertEqual([p[0] for p in probleme], ["crt_ohne_vcruntime", "crt_ladeflag_falsch"])

    def test_the_command_ends_with_65_or_0(self):
        ohne_flagge = self.datei(pe(["KERNEL32.dll", "VCRUNTIME140.dll"], ladeflag=0), "ohne.exe")
        r = subprocess.run([sys.executable, "-I", "-B", BAU, "crt", ohne_flagge], capture_output=True, text=True, check=False)
        self.assertEqual(r.returncode, 65)
        self.assertTrue(r.stderr.startswith("paket.crt_ladeflag_falsch: "), r.stderr)
        rot = self.datei(pe(["KERNEL32.dll"]), "rot.exe")
        fremd = self.datei(pe(["KERNEL32.dll", "VCRUNTIME140.dll", "msvcr120.dll"]), "fremd.exe")
        gruen = self.datei(pe(["KERNEL32.dll", "VCRUNTIME140.dll"]), "gruen.exe")
        r = subprocess.run([sys.executable, "-I", "-B", BAU, "crt", gruen, rot], capture_output=True, text=True, check=False)
        self.assertEqual(r.returncode, 65)
        self.assertTrue(r.stderr.startswith("paket.crt_ohne_vcruntime: "), r.stderr)
        r = subprocess.run([sys.executable, "-I", "-B", BAU, "crt", fremd, gruen], capture_output=True, text=True, check=False)
        self.assertEqual(r.returncode, 65)
        self.assertTrue(r.stderr.startswith("paket.crt_fremd_dll: "), r.stderr)
        r = subprocess.run([sys.executable, "-I", "-B", BAU, "crt", gruen], capture_output=True, text=True, check=False)
        self.assertEqual((r.returncode, r.stdout), (0, "crt: gruen\n"), r.stderr)


class CrtZielJeProgramm(unittest.TestCase):
    """The target per program (contract paket, "Lieferumfang Windows und Kreuzbau-Tor", paragraph "Ziel je Programm", and part B, "Regeln
    für die gnu-Datei"; decision of the orchestrator, 05.12.2026): one table PROGRAMM_ZIELE in kreuzbau-crates.py with exactly the entry
    modellweg -> x86_64-pc-windows-gnu; `bau.py crt` checks each file by the rules of its target. The gnu file imports only DLLs of Windows
    and the UCRT, never the runtime of GCC; both targets carry DependentLoadFlags 0x800 and DYNAMIC_BASE, NX_COMPAT, HIGH_ENTROPY_VA."""

    # the imports of modellweg.exe for x86_64-pc-windows-gnu with OpenSSL built from source (measured on a Linux build host on 05.12.2026 with
    # llvm-objdump -p; build of development with mode 2 under Windows and OpenSSL 3.6.3 from openssl-src 300.6.1+3.6.3)
    GNU_GEMESSEN = ("ADVAPI32.dll", "CRYPT32.dll", "KERNEL32.dll", "api-ms-win-crt-convert-l1-1-0.dll", "api-ms-win-crt-environment-l1-1-0.dll",
                    "api-ms-win-crt-filesystem-l1-1-0.dll", "api-ms-win-crt-heap-l1-1-0.dll", "api-ms-win-crt-locale-l1-1-0.dll",
                    "api-ms-win-crt-math-l1-1-0.dll", "api-ms-win-crt-private-l1-1-0.dll", "api-ms-win-crt-runtime-l1-1-0.dll",
                    "api-ms-win-crt-stdio-l1-1-0.dll", "api-ms-win-crt-string-l1-1-0.dll", "api-ms-win-crt-time-l1-1-0.dll",
                    "api-ms-win-crt-utility-l1-1-0.dll", "USER32.dll", "WS2_32.dll", "advapi32.dll", "api-ms-win-core-synch-l1-2-0.dll",
                    "bcryptprimitives.dll", "crypt32.dll", "kernel32.dll", "ntdll.dll", "secur32.dll", "ws2_32.dll")
    GCC_LAUFZEIT = ("libgcc_s_seh-1.dll", "libwinpthread-1.dll", "libstdc++-6.dll", "LIBGCC_S_DW2-1.DLL")

    @classmethod
    def setUpClass(cls):
        cls.bau = modul_laden("bau_crt_ziel", BAU)
        cls.leser = modul_laden("kreuzbau_ziel", os.path.join(HIER, "kreuzbau-crates.py"))

    def setUp(self):
        self.ordner = tempfile.mkdtemp(prefix="wb-crt-ziel-test-")

    def tearDown(self):
        shutil.rmtree(self.ordner, ignore_errors=True)

    def datei(self, roh, name):
        pfad = os.path.join(self.ordner, name)
        with open(pfad, "wb") as f:
            f.write(roh)
        return pfad

    def codes(self, roh, name="modellweg.exe"):
        return [p[0] for p in self.bau.crt_pruefen([self.datei(roh, name)])]

    def test_the_table_has_exactly_the_one_entry_of_modellweg(self):
        self.assertEqual(self.leser.PROGRAMM_ZIELE, {"modellweg": "x86_64-pc-windows-gnu"})
        self.assertEqual(self.leser.ZIELE, {"windows-x64": "x86_64-pc-windows-msvc"})
        self.assertEqual(self.bau.programm_ziel("modellweg"), "x86_64-pc-windows-gnu")
        # an unknown program falls back to msvc, never the other way round
        for programm in ("wb-plattform", "werkbank-halter", "Modellweg", "modellweg.exe", "modellweg-x", "", "gibtsnicht"):
            with self.subTest(programm=programm):
                self.assertEqual(self.bau.programm_ziel(programm), "x86_64-pc-windows-msvc")
        self.assertEqual(self.bau.LESER_DATEI, os.path.join(HIER, "kreuzbau-crates.py"), "bau.py reads the one table next to it")

    def test_the_new_codes_stand_in_the_code_table_of_the_contract(self):
        vertrag = lesen(os.path.join(RUST, "spec", "paket", "README.md"))
        for code in ("crt_ziel_falsch", "crt_gnu_laufzeit", "crt_ohne_dynamic_base", "crt_ohne_nx_compat", "crt_ohne_high_entropy_va",
                     "crt_ziel_unbekannt"):
            with self.subTest(code=code):
                self.assertIn(f"\n| `{code}` | ", vertrag)
                self.assertIn(f'"{code}"', lesen(BAU))
        self.assertEqual([c for c, _, _ in self.bau.PE_MERKMALE], ["crt_ohne_dynamic_base", "crt_ohne_nx_compat", "crt_ohne_high_entropy_va"])

    def test_the_table_names_a_program_of_the_positive_list(self):
        positiv = self.bau.positiv_zeilen(lesen(os.path.join(HIER, "windows-x64", "lieferumfang.txt")))
        programme = {q.split(":")[2] for _, _, q in positiv if q.startswith("bin:")}
        self.assertLessEqual(set(self.leser.PROGRAMM_ZIELE), programme)

    def test_the_measured_gnu_file_is_green_as_modellweg_and_red_as_any_other_program(self):
        roh = pe(self.GNU_GEMESSEN)
        self.assertEqual(self.codes(roh), [])
        self.assertEqual(self.codes(roh, "modellweg.EXE"), [], "the ending is compared without case")
        self.assertEqual(self.codes(roh, "MODELLWEG.exe"), ["crt_ohne_vcruntime"], "the program name is exact; another name is msvc")
        self.assertEqual(self.codes(roh, "wb-plattform.exe"), ["crt_ohne_vcruntime"], "an msvc program by the old rules")
        # the MSI build passes the program of the positive list; it decides, not the file name
        pfad = self.datei(roh, "irgendwas.exe")
        self.assertEqual(self.bau.crt_pruefen([pfad], ["modellweg"]), [])
        self.assertEqual([p[0] for p in self.bau.crt_pruefen([pfad], ["wb-plattform"])], ["crt_ohne_vcruntime"])

    def test_user32_is_a_dll_of_windows(self):
        self.assertIn("user32.dll", self.bau.SYSTEM_DLL)
        self.assertEqual(self.codes(pe(CrtMergeModule.DYNAMISCH + ("USER32.dll",)), "wb-plattform.exe"), [])

    def test_an_msvc_build_of_modellweg_is_the_wrong_target(self):
        for dll in ("VCRUNTIME140.dll", "vcruntime140_1.dll", "MSVCP140.dll", "concrt140.dll"):
            with self.subTest(dll=dll):
                probleme = self.bau.crt_pruefen([self.datei(pe(CrtMergeModule.WINDOWS_EIGEN + (dll,)), "modellweg.exe")])
                self.assertEqual([p[0] for p in probleme], ["crt_ziel_falsch"])
                self.assertIn("x86_64-pc-windows-gnu", probleme[0][1])
                self.assertTrue(probleme[0][2].endswith(": " + dll.lower()), probleme)
        self.assertEqual(self.codes(pe(CrtMergeModule.GEMESSEN)), ["crt_ziel_falsch"], "the measured msvc imports of a real program")

    def test_the_runtime_of_gcc_is_red_for_both_targets(self):
        for dll in self.GCC_LAUFZEIT:
            with self.subTest(dll=dll):
                self.assertEqual(self.codes(pe(self.GNU_GEMESSEN + (dll,))), ["crt_gnu_laufzeit"])
                self.assertEqual(self.codes(pe(self.GNU_GEMESSEN, [dll])), ["crt_gnu_laufzeit"], "delay import")
                self.assertEqual(self.codes(pe(CrtMergeModule.DYNAMISCH + (dll,)), "wb-dienst.exe"), ["crt_gnu_laufzeit"])

    def test_a_gnu_file_imports_only_dlls_of_windows_and_the_ucrt(self):
        self.assertEqual(self.codes(pe(self.GNU_GEMESSEN + ("ucrtbase.dll",))), [])
        for dll in ("msvcrt.dll", "msvcr120.dll", "libssl-3-x64.dll", "libcrypto-3-x64.dll", "zlib1.dll", "kernel32x.dll", "api-ms-win.dll"):
            with self.subTest(dll=dll):
                self.assertEqual(self.codes(pe(self.GNU_GEMESSEN + (dll,))), ["crt_fremd_dll"])

    def test_the_load_flag_is_required_for_the_gnu_file_too(self):
        # decision of the orchestrator, 05.12.2026: fail closed for both targets; the gnu build of GNU ld has no load config without
        # a symbol _load_config_used (measured on a Linux build host)
        self.assertEqual(self.codes(pe(self.GNU_GEMESSEN, ladeflag=None)), ["crt_ladeflag_fehlt"])
        self.assertEqual(self.codes(pe(self.GNU_GEMESSEN, ladeflag=0)), ["crt_ladeflag_falsch"])
        # the size in data directory 10 of a gnu file is the size of the structure of winsys, 0x140 (addendum 18.12.2026): another size
        # is a broken form, before the field is read (alt: crt_ladeflag_kurz for a size of 0x40)
        self.assertEqual(self.codes(pe(self.GNU_GEMESSEN, lc_groesse=0x40)), ["crt_pe_form"])
        self.assertEqual(self.codes(pe(self.GNU_GEMESSEN, lc_bytes=79)), ["crt_ladeflag_kurz"], "the structure cut in the file")

    def test_data_directory_10_is_empty_or_in_a_section_with_its_size(self):
        """Addendum 18.12.2026: data directory 10 of every program is either RVA 0 and size 0, or the RVA lies in a section and the
        size is the expected one (gnu 0x140 = winsys::ladeconfig::GROESSE; msvc not 0). The form that GNU ld writes when --gc-sections
        dropped the section of _load_config_used (RVA 0xC0000000, size 0; the loader refuses it with error 193) is crt_pe_form with the
        program in the detail, for both targets."""
        self.assertEqual(self.bau.LADECONFIG_GROESSE_GNU, 0x140)
        winsys = lesen(os.path.join(RUST, "crates", "winsys", "src", "sys", "ladeconfig.rs"))
        self.assertIn("pub const GROESSE: u32 = 0x140;", winsys, "the size of the structure of winsys")
        for name, basis in (("modellweg.exe", pe(self.GNU_GEMESSEN)), ("wb-plattform.exe", pe(CrtMergeModule.GEMESSEN))):
            programm = name[:-4]
            with self.subTest(name=name):
                self.assertEqual(self.codes(basis, name), [], "counter-case: the base is green")
                for rva, groesse in ((0xC0000000, 0), (0xC0000000, 0x140), (0, 0x140), (0x1000, 0)):
                    probleme = self.bau.crt_pruefen([self.datei(verzeichnis10(basis, rva, groesse), name)])
                    self.assertEqual([p[0] for p in probleme], ["crt_pe_form"], f"{rva:#x} {groesse:#x}")
                    self.assertIn(f"Programm {programm}: Datenverzeichnis 10: ", probleme[0][2])
                # both 0: no load config, red with its own code
                self.assertEqual(self.codes(verzeichnis10(basis, 0, 0), name), ["crt_ladeflag_fehlt"])
        # gnu: only the size of winsys; msvc: the size the link editor wrote, not fixed by our code
        gnu, msvc = pe(self.GNU_GEMESSEN, lc_groesse=0x138), pe(CrtMergeModule.GEMESSEN, lc_groesse=0x138)
        self.assertEqual(self.codes(gnu, "modellweg.exe"), ["crt_pe_form"])
        self.assertEqual(self.codes(msvc, "wb-plattform.exe"), [])

    def test_the_command_names_the_broken_load_config_with_65(self):
        kaputt = self.datei(verzeichnis10(pe(self.GNU_GEMESSEN), 0xC0000000, 0), "modellweg.exe")
        r = subprocess.run([sys.executable, "-I", "-B", BAU, "crt", kaputt], capture_output=True, text=True, check=False)
        self.assertEqual(r.returncode, 65)
        self.assertTrue(r.stderr.startswith("paket.crt_pe_form: "), r.stderr)
        self.assertIn("Programm modellweg: Datenverzeichnis 10: RVA 0xc0000000 liegt in keinem Abschnitt", r.stderr)

    def test_each_missing_pe_flag_is_red_with_its_own_code_for_both_targets(self):
        for name, roh_von in (("modellweg.exe", lambda m: pe(self.GNU_GEMESSEN, merkmale=m)),
                              ("wb-plattform.exe", lambda m: pe(CrtMergeModule.GEMESSEN, merkmale=m))):
            self.assertEqual(self.codes(roh_von(0x160), name), [])
            self.assertEqual(self.codes(roh_von(0xC160), name), [], "further flags do not matter")
            for code, bit in (("crt_ohne_dynamic_base", 0x40), ("crt_ohne_nx_compat", 0x100), ("crt_ohne_high_entropy_va", 0x20)):
                with self.subTest(name=name, code=code):
                    probleme = self.bau.crt_pruefen([self.datei(roh_von(0x160 & ~bit), name)])
                    self.assertEqual([p[0] for p in probleme], [code])
                    self.assertTrue(probleme[0][2].endswith(f": {0x160 & ~bit:#06x}"), probleme)
            self.assertEqual(self.codes(roh_von(0), name), ["crt_ohne_dynamic_base", "crt_ohne_nx_compat", "crt_ohne_high_entropy_va"])

    def test_a_table_that_cannot_be_read_or_names_another_target_is_red(self):
        pfad = self.datei(pe(self.GNU_GEMESSEN), "modellweg.exe")
        alt = self.bau.programm_ziel
        try:
            self.bau.programm_ziel = lambda programm: "x86_64-pc-windows-gnullvm"
            self.assertEqual([p[0] for p in self.bau.crt_pruefen([pfad])], ["crt_ziel_unbekannt"])

            def fehlt(programm):
                raise OSError("kreuzbau-crates.py fehlt")
            self.bau.programm_ziel = fehlt
            self.assertEqual([p[0] for p in self.bau.crt_pruefen([pfad])], ["crt_ziel_unbekannt"])
        finally:
            self.bau.programm_ziel = alt

    def test_the_command_takes_the_target_from_the_file_name(self):
        gnu = self.datei(pe(self.GNU_GEMESSEN), "modellweg.exe")
        msvc = self.datei(pe(CrtMergeModule.GEMESSEN), "wb-plattform.exe")
        r = subprocess.run([sys.executable, "-I", "-B", BAU, "crt", gnu, msvc], capture_output=True, text=True, check=False)
        self.assertEqual((r.returncode, r.stdout), (0, "crt: gruen\n"), r.stderr)
        falsch = os.path.join(self.ordner, "msvc")
        os.makedirs(falsch)
        msvc_als_modellweg = self.datei(pe(CrtMergeModule.GEMESSEN), os.path.join("msvc", "modellweg.exe"))
        r = subprocess.run([sys.executable, "-I", "-B", BAU, "crt", msvc, msvc_als_modellweg], capture_output=True, text=True, check=False)
        self.assertEqual(r.returncode, 65)
        self.assertTrue(r.stderr.startswith("paket.crt_ziel_falsch: "), r.stderr)
        self.assertIn("crt_ziel_falsch: ", r.stderr.split("\n")[1])

    def test_without_the_reader_next_to_bau_py_the_command_is_red(self):
        kopie = os.path.join(self.ordner, "nur-bau")
        os.makedirs(kopie)
        shutil.copy(BAU, kopie)
        gnu = self.datei(pe(self.GNU_GEMESSEN), "modellweg.exe")
        r = subprocess.run([sys.executable, "-I", "-B", os.path.join(kopie, "bau.py"), "crt", gnu], capture_output=True, text=True,
                           check=False)
        self.assertEqual(r.returncode, 65)
        self.assertTrue(r.stderr.startswith("paket.crt_ziel_unbekannt: "), r.stderr)


def import_namen_orte(roh, bau):
    """(name as in the file, file offset of the name) of every entry of the import table of a PE32+ file, with the same walk as
    bau.pe_importe; for the control mutants, which overwrite one name in place."""
    opt, _, abschnitte = bau.pe_kopf(roh)

    def versatz(rva):
        for va, v_groesse, roh_ort, roh_groesse in abschnitte:
            if va <= rva < va + max(v_groesse, roh_groesse):
                return rva - va + roh_ort
        raise ValueError(f"RVA {rva:#x} ausserhalb der Abschnitte")

    orte = []
    o = versatz(struct.unpack_from("<I", roh, opt + 112 + 8)[0])
    while any(roh[o:o + 20]):
        ort = versatz(struct.unpack_from("<I", roh, o + 12)[0])
        orte.append((roh[ort:roh.index(b"\0", ort)].decode("ascii"), ort))
        o += 20
    return orte


def import_ersetzen(roh, bau, neu, nicht=()):
    """`roh` with the longest import name that is not in `nicht` (lower case) overwritten in place by `neu` (NUL padded); the longest
    name has room for every name of the mutants."""
    name, ort = max(((n, o) for n, o in import_namen_orte(roh, bau) if n.lower() not in nicht), key=lambda z: len(z[0]))
    if len(neu) > len(name):
        raise ValueError(f"{neu} ist laenger als {name}")
    roh = bytearray(roh)
    roh[ort:ort + len(name)] = neu.encode("ascii") + bytes(len(name) - len(neu))
    return bytes(roh)


def merkmal_loeschen(roh, bau, bit):
    roh = bytearray(roh)
    opt = bau.pe_kopf(bytes(roh))[0]
    struct.pack_into("<H", roh, opt + 70, struct.unpack_from("<H", roh, opt + 70)[0] & ~bit)
    return bytes(roh)


def verzeichnis10(roh, rva, groesse):
    """`roh` (a file of `pe`) with RVA `rva` and size `groesse` in data directory 10 (offset 0x58 + 112 + 80 of the file)."""
    roh = bytearray(roh)
    struct.pack_into("<II", roh, 0x58 + 112 + 80, rva, groesse)
    return bytes(roh)


def ladeflag_setzen(roh, bau, wert):
    """`roh` with DependentLoadFlags `wert`; None if the file has no load config that holds the field."""
    opt, _, abschnitte = bau.pe_kopf(roh)
    rva = struct.unpack_from("<I", roh, opt + 112 + 8 * 10)[0]
    if bau.pe_ladeflag(roh)[0] != "ok":
        return None
    for va, v_groesse, roh_ort, roh_groesse in abschnitte:
        if va <= rva < va + max(v_groesse, roh_groesse):
            roh = bytearray(roh)
            struct.pack_into("<H", roh, rva - va + roh_ort + 78, wert)
            return bytes(roh)
    return None


class CrtKontrollmutanten(unittest.TestCase):
    """Control mutants of the gate crt (decision of the orchestrator, 05.12.2026, condition 2): for each check one change of a file
    that turns exactly that check red with its code. The file is a real build when WB_CRT_ECHT_GNU (a modellweg.exe for
    x86_64-pc-windows-gnu) and WB_CRT_ECHT_MSVC (a program for x86_64-pc-windows-msvc, named as cargo writes it) name one; otherwise
    a synthetic PE32+ file with the measured imports. The base may already be red (the gnu build without load config): a mutant adds
    exactly its code to the codes of the base, and the code is not among them before."""

    MUTANTEN_GNU = (
        ("crt_gnu_laufzeit", "libgcc_s_seh-1.dll"), ("crt_gnu_laufzeit", "libwinpthread-1.dll"), ("crt_gnu_laufzeit", "libstdc++-6.dll"),
        ("crt_ziel_falsch", "VCRUNTIME140.dll"), ("crt_fremd_dll", "msvcrt.dll"),
    )
    MUTANTEN_MSVC = (("crt_gnu_laufzeit", "libgcc_s_seh-1.dll"), ("crt_fremd_dll", "msvcr120.dll"))
    MERKMALE = (("crt_ohne_dynamic_base", 0x40), ("crt_ohne_nx_compat", 0x100), ("crt_ohne_high_entropy_va", 0x20))

    @classmethod
    def setUpClass(cls):
        cls.bau = modul_laden("bau_crt_mutanten", BAU)
        cls.ordner = tempfile.mkdtemp(prefix="wb-crt-mutanten-")
        cls.basen = {}
        for ziel, variable, name, synthetisch in (
                ("gnu", "WB_CRT_ECHT_GNU", "modellweg.exe", pe(CrtZielJeProgramm.GNU_GEMESSEN)),
                ("msvc", "WB_CRT_ECHT_MSVC", "wb-plattform.exe", pe(CrtMergeModule.GEMESSEN))):
            echt = os.environ.get(variable)
            if echt:
                with open(echt, "rb") as f:
                    cls.basen[ziel] = (os.path.basename(echt), f.read(), echt)
            else:
                cls.basen[ziel] = (name, synthetisch, "synthetisch")

    @classmethod
    def tearDownClass(cls):
        shutil.rmtree(cls.ordner, ignore_errors=True)

    def codes(self, roh, name):
        unter = tempfile.mkdtemp(dir=self.ordner)
        pfad = os.path.join(unter, name)
        with open(pfad, "wb") as f:
            f.write(roh)
        return [p[0] for p in self.bau.crt_pruefen([pfad])]

    def genau_rot(self, name, basis, mutant, code):
        vorher, nachher = self.codes(basis, name), self.codes(mutant, name)
        self.assertNotIn(code, vorher)
        rest = list(nachher)
        for c in vorher:
            if c in rest:
                rest.remove(c)
        self.assertEqual(rest, [code], f"{name}: Basis {vorher}, Mutante {nachher}")
        # report for the log of the real build: code and the first line of the command
        sys.stderr.write(f"\n  Kontrollmutante {name}: {code} rot (Basis {vorher or 'gruen'})")

    def test_the_bases_are_built_for_their_target(self):
        self.assertEqual(self.bau.programm_ziel(self.bau.programm_von_datei(self.basen["gnu"][0])), "x86_64-pc-windows-gnu")
        self.assertEqual(self.bau.programm_ziel(self.bau.programm_von_datei(self.basen["msvc"][0])), "x86_64-pc-windows-msvc")
        sys.stderr.write(f"\n  Basen: gnu {self.basen['gnu'][2]}, msvc {self.basen['msvc'][2]}")

    def test_each_import_check_of_the_gnu_file_has_a_control_mutant(self):
        name, roh, _ = self.basen["gnu"]
        for code, dll in self.MUTANTEN_GNU:
            with self.subTest(code=code, dll=dll):
                self.genau_rot(name, roh, import_ersetzen(roh, self.bau, dll), code)

    def test_each_import_check_of_the_msvc_file_has_a_control_mutant(self):
        name, roh, _ = self.basen["msvc"]
        for code, dll in self.MUTANTEN_MSVC:
            with self.subTest(code=code, dll=dll):
                self.genau_rot(name, roh, import_ersetzen(roh, self.bau, dll, nicht=("vcruntime140.dll",)), code)
        # without VCRUNTIME140.dll the msvc file is red with crt_ohne_vcruntime
        orte = [n for n, _ in import_namen_orte(roh, self.bau) if n.lower() == "vcruntime140.dll"]
        self.assertEqual(len(orte), 1)
        mutant = bytearray(roh)
        _, ort = [z for z in import_namen_orte(roh, self.bau) if z[0].lower() == "vcruntime140.dll"][0]
        mutant[ort:ort + 16] = b"KERNEL32.dll\0\0\0\0"
        self.genau_rot(name, roh, bytes(mutant), "crt_ohne_vcruntime")

    def test_each_pe_flag_has_a_control_mutant_for_both_targets(self):
        for ziel in ("gnu", "msvc"):
            name, roh, _ = self.basen[ziel]
            for code, bit in self.MERKMALE:
                with self.subTest(ziel=ziel, code=code):
                    self.genau_rot(name, roh, merkmal_loeschen(roh, self.bau, bit), code)

    def test_the_load_flag_has_a_control_mutant_where_the_file_has_a_load_config(self):
        for ziel in ("gnu", "msvc"):
            name, roh, herkunft = self.basen[ziel]
            with self.subTest(ziel=ziel):
                mutant = ladeflag_setzen(roh, self.bau, 0)
                if mutant is None:
                    # no load config: the base itself is red with crt_ladeflag_fehlt (the gnu build without _load_config_used)
                    self.assertIn("crt_ladeflag_fehlt", self.codes(roh, name), herkunft)
                    sys.stderr.write(f"\n  Kontrollmutante {name}: Basis ohne Load Config, schon rot mit crt_ladeflag_fehlt")
                else:
                    self.genau_rot(name, roh, mutant, "crt_ladeflag_falsch")


class CrtVerdraengteZeile(unittest.TestCase):
    """A set RUSTFLAGS drops the line /DEPENDENTLOADFLAG:0x800 of rust/.cargo/config.toml under plain cargo (comment there, lines 9 and
    10; measured on 10.12.2026: cargo-xwin keeps 0x800 with RUSTFLAGS, plain cargo with RUSTFLAGS gives 0x0). The gate
    crt of step 7 stops such a build. Like CrtKontrollmutanten the files are real builds when WB_CRT_ECHT_MSVC (a build with the line)
    and WB_CRT_ECHT_MSVC_OHNE_SCHALTER (a build whose RUSTFLAGS dropped the line) name one; otherwise synthetic PE32+ files with the
    measured imports. The real file is checked under the name of its program, such-mcp.exe (target msvc)."""

    @classmethod
    def setUpClass(cls):
        cls.bau = modul_laden("bau_crt_verdraengt", BAU)
        cls.ordner = tempfile.mkdtemp(prefix="wb-crt-verdraengt-")

    @classmethod
    def tearDownClass(cls):
        shutil.rmtree(cls.ordner, ignore_errors=True)

    def basis(self, variable, synthetisch):
        echt = os.environ.get(variable)
        if echt:
            with open(echt, "rb") as f:
                return f.read(), echt
        return synthetisch, "synthetisch"

    def codes(self, roh):
        unter = tempfile.mkdtemp(dir=self.ordner)
        pfad = os.path.join(unter, "such-mcp.exe")
        with open(pfad, "wb") as f:
            f.write(roh)
        return [p[0] for p in self.bau.crt_pruefen([pfad])]

    def test_a_build_whose_rustflags_dropped_the_line_is_red_with_the_load_flag_only(self):
        roh, herkunft = self.basis("WB_CRT_ECHT_MSVC_OHNE_SCHALTER", pe(CrtMergeModule.GEMESSEN, ladeflag=0))
        self.assertEqual(self.bau.pe_ladeflag(roh), ("ok", 0), herkunft)
        self.assertEqual(self.codes(roh), ["crt_ladeflag_falsch"], herkunft)
        sys.stderr.write(f"\n  ohne Schalter ({herkunft}): crt_ladeflag_falsch")

    def test_the_build_with_the_line_is_green(self):
        roh, herkunft = self.basis("WB_CRT_ECHT_MSVC", pe(CrtMergeModule.GEMESSEN))
        self.assertEqual(self.bau.pe_ladeflag(roh), ("ok", 0x800), herkunft)
        self.assertEqual(self.codes(roh), [], herkunft)
        sys.stderr.write(f"\n  mit Schalter ({herkunft}): gruen")


class StatischeImporte(unittest.TestCase):
    """bau.py statische-importe (decision of the orchestrator, 12.12.2026): part (b) of the test statische_importe as a step of the delivery
    build. A stand-in `cargo` prints the lines and the code a real run would give; the real run is in the cross build."""

    def setUp(self):
        self.wurzel = tempfile.mkdtemp()
        self.stufe = os.path.join(self.wurzel, "stufe")
        os.makedirs(self.stufe)
        self.soll = len(bau_modul().windows_programme(lesen(os.path.join(HIER, "windows-x64", "lieferumfang.txt"))))

    def tearDown(self):
        shutil.rmtree(self.wurzel, ignore_errors=True)

    def cargo(self, ausgabe, rc):
        pfad = os.path.join(self.wurzel, "cargo")
        with open(pfad, "w", encoding="utf-8") as f:
            # the stand-in ends with 7 when the stage does not reach it as WB_WINDOWS_BIN
            f.write("#!/bin/sh\n" + f'[ "$WB_WINDOWS_BIN" = {shlex.quote(os.path.abspath(self.stufe))} ] || exit 7\n' + "".join(f"echo {shlex.quote(z)}\n" for z in ausgabe)
                    + f"exit {rc}\n")
        os.chmod(pfad, 0o755)
        return pfad

    def lauf(self, ausgabe, rc, stufe=None):
        return subprocess.run([sys.executable, "-I", BAU, "statische-importe", "--rust", RUST, "--stufe", stufe or self.stufe,
                               "--cargo", self.cargo(ausgabe, rc)], capture_output=True, text=True, check=False)

    def test_die_liste_hat_die_programme_aus_bin_und_lib(self):
        ziele = bau_modul().windows_programme(lesen(os.path.join(HIER, "windows-x64", "lieferumfang.txt")))
        self.assertEqual(len(ziele), self.soll)
        self.assertGreater(self.soll, 0)
        self.assertIn("lib/wb-helfer.exe", ziele)
        self.assertIn("bin/wb-plattform.exe", ziele)
        self.assertEqual(bau_modul().windows_programme("# a b.exe c\nprogramm bin/x.exe bin:a:x\ndaten bin/y.dll d\nkurz z.exe\n"),
                         ["bin/x.exe"])

    def test_gruen_mit_der_festen_zeile_und_der_zahl_der_liste(self):
        r = self.lauf([f"statische_importe|programme={self.soll}"], 0)
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertEqual(r.stdout.strip(), f"statische_importe_rc=0 programme={self.soll} soll={self.soll}")

    def test_rot_wenn_der_test_rot_ist(self):
        r = self.lauf([f"statische_importe|programme={self.soll}"], 101)
        self.assertEqual(r.returncode, 65)
        self.assertEqual(r.stdout.strip(), f"statische_importe_rc=65 programme={self.soll} soll={self.soll}")
        self.assertIn("paket.importe_rot", r.stderr)

    def test_rot_ohne_oder_mit_doppelter_zeile(self):
        for ausgabe, code in (([], "importe_zeile_fehlt"), (["Teil (b): 18 Programme"], "importe_zeile_fehlt"),
                              ([f"statische_importe|programme={self.soll}"] * 2, "importe_zeile_doppelt")):
            r = self.lauf(ausgabe, 0)
            self.assertEqual(r.returncode, 65, ausgabe)
            self.assertIn(f"paket.{code}", r.stderr, ausgabe)
            self.assertTrue(r.stdout.startswith("statische_importe_rc=65 programme="), r.stdout)

    def test_rot_wenn_die_zahl_nicht_die_der_liste_ist(self):
        for n in (0, self.soll - 1, self.soll + 1):
            r = self.lauf([f"statische_importe|programme={n}"], 0)
            self.assertEqual(r.returncode, 65, n)
            self.assertEqual(r.stdout.strip(), f"statische_importe_rc=65 programme={n} soll={self.soll}")
            self.assertIn("paket.importe_zahl", r.stderr)

    def test_rot_ohne_stufe(self):
        r = self.lauf([f"statische_importe|programme={self.soll}"], 0, stufe=os.path.join(self.wurzel, "fehlt"))
        self.assertEqual(r.returncode, 66)
        self.assertIn("paket.importe_stufe_fehlt", r.stderr)

    def test_urteil(self):
        u = bau_modul().importe_urteil
        self.assertEqual(u(0, "x\nstatische_importe|programme=3\n", 3), (0, 3))
        self.assertEqual(u(0, "statische_importe|programme=3", 0), ("importe_zahl", 3))
        self.assertEqual(u(0, "statische_importe|programme=3 ", 3), (0, 3))
        self.assertEqual(u(0, "statische_importe|programme=3x", 3), ("importe_zeile_fehlt", None))
        self.assertEqual(u(1, "", 3), ("importe_rot", None))


class PaketTor(unittest.TestCase):
    """The gate `./gates.sh paket` (contract paket, "Tor und Bau"): a copy of gates.sh and bau.py in a synthetic tree, run for the platforms
    below paket/. Case and counter-case: green with a good list, red with GPL, green with a note without any foreign line, red with an
    unreadable positive list; the unit tests of the gate run a small stand-in for this file: red if it fails or is missing."""

    GATES = os.path.join(RUST, "gates.sh")

    def schreiben(self, pfad, text):
        voll = os.path.join(self.rust, pfad)
        os.makedirs(os.path.dirname(voll), exist_ok=True)
        with open(voll, "w", encoding="utf-8") as f:
            f.write(text)

    def setUp(self):
        self.wurzel = tempfile.mkdtemp(prefix="wb-paket-tor-test-")
        self.rust = os.path.join(self.wurzel, "rust")
        os.makedirs(os.path.join(self.rust, "paket", "windows-x64"))
        shutil.copy(self.GATES, self.rust)
        shutil.copy(BAU, os.path.join(self.rust, "paket"))
        shutil.copy(os.path.join(HIER, "fremd-lizenzen.txt"), os.path.join(self.rust, "paket"))
        self.schreiben("paket/windows-x64/lieferumfang.txt", FremdLizenzen.LIEFERUMFANG)
        self.schreiben("paket/windows-x64/fremd-verzeichnis.txt", FremdLizenzen.VERZEICHNIS)
        self.schreiben("paket/windows-x64/fremd-quellen.txt", FremdLizenzen.QUELLEN)
        # the checker `lieferliste` of the same gate: the real exclusion list, a LocalDumps list without lines (no program with a start
        # check in this list) and the reference of the contract
        self.schreiben("paket/windows-x64/ausschluss.txt", ohne_eigene_ausnahmen(lesen(os.path.join(HIER, "windows-x64", "ausschluss.txt"))))
        shutil.copy(os.path.join(HIER, "windows-x64", "merge-module.txt"), os.path.join(self.rust, "paket", "windows-x64"))
        shutil.copy(os.path.join(HIER, "windows-x64", "drittkomponenten.txt"), os.path.join(self.rust, "paket", "windows-x64"))
        self.schreiben("paket/windows-x64/localdumps.txt", "# no program of the workbench with a start check\ncopilot.exe extern\n")
        os.makedirs(os.path.join(self.rust, "spec", "paket"))
        shutil.copy(os.path.join(RUST, "spec", "paket", "referenz.py"), os.path.join(self.rust, "spec", "paket"))
        # the gate also runs paket/test_bau.py; the synthetic tree holds a small stand-in, never this file (no recursion); before it the
        # gate checks the toolchain of the tool folder against rust-toolchain.toml
        self.schreiben("paket/test_bau.py", self.STELLVERTRETER.format(""))
        shutil.copy(os.path.join(RUST, "rust-toolchain.toml"), self.rust)
        # The checker `lieferliste` of the real bau.py also reads the list of the foreign runtimes (laufzeiten_pruefen). The stand-in lists of
        # this tree name the program x and no bun, so no list of runtimes fits them: the copy of bau.py below leaves that call out. The call in
        # the real command is tested in the classes Laufzeiten and Lieferliste.
        text = lesen(BAU)
        self.assertEqual(text.count(" + laufzeiten_pruefen(a.rust)\n"), 1)
        with open(os.path.join(self.rust, "paket", "bau.py"), "w", encoding="utf-8") as f:
            f.write(text.replace(" + laufzeiten_pruefen(a.rust)\n", "\n"))

    STELLVERTRETER = "import unittest\n\n\nclass T(unittest.TestCase):\n    def test_a(self):\n        {}pass\n\n\nunittest.main()\n"

    def tearDown(self):
        shutil.rmtree(self.wurzel, ignore_errors=True)

    def tor(self):
        return subprocess.run(["bash", os.path.join(self.rust, "gates.sh"), "paket"], capture_output=True, text=True, check=False)

    def test_green_with_a_good_list(self):
        r = self.tor()
        zeilen = [z for z in r.stdout.splitlines() if z.startswith("paket: ")]
        self.assertEqual((r.returncode, zeilen), (0, ["paket: windows-x64 ok", "paket: windows-x64 lieferliste ok", "paket: test_bau.py ok"]),
                         r.stderr)
        self.assertIn("Ran 1 test", r.stderr)

    def test_red_when_the_unit_tests_fail_or_are_missing_and_green_again(self):
        self.schreiben("paket/test_bau.py", self.STELLVERTRETER.format("self.fail('x')\n        "))
        r = self.tor()
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("paket: test_bau.py RED (exit 1)", r.stdout)
        os.remove(os.path.join(self.rust, "paket", "test_bau.py"))
        r = self.tor()
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("paket: test_bau.py RED: the file is missing", r.stdout)
        self.schreiben("paket/test_bau.py", self.STELLVERTRETER.format(""))
        os.remove(os.path.join(self.rust, "rust-toolchain.toml"))
        r = self.tor()
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("paket: test_bau.py RED: the toolchain of the tool folder is missing (exit 127)", r.stdout)
        shutil.copy(os.path.join(RUST, "rust-toolchain.toml"), self.rust)
        self.assertEqual(self.tor().returncode, 0, "counter-case")

    def test_red_without_the_exclusion_list_or_with_a_wrong_localdumps_key_and_green_again(self):
        ausschluss = os.path.join(self.rust, "paket", "windows-x64", "ausschluss.txt")
        text = lesen(ausschluss)
        os.remove(ausschluss)
        r = self.tor()
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("paket.ausschluss_fehlt", r.stderr)
        self.assertIn("paket: windows-x64 lieferliste RED (exit 65)", r.stdout)
        self.schreiben("paket/windows-x64/ausschluss.txt", text)
        self.schreiben("paket/windows-x64/localdumps.txt", "copilot.exe extern\nx.exe lib/x/y.exe\n")
        r = self.tor()
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("paket.localdumps_name", r.stderr)
        self.schreiben("paket/windows-x64/localdumps.txt", "copilot.exe extern\nx.exe lib/x/x.exe\n")
        self.assertEqual(self.tor().returncode, 0, "counter-case: the key is the file name of the delivered program")

    def test_red_without_the_list_of_third_party_components_and_green_again(self):
        # legal question Microsoft 1 (contract OPEN 34): while the MSI brings the merge module, the gate needs the file and its entry
        dritt = os.path.join(self.rust, "paket", "windows-x64", "drittkomponenten.txt")
        text = lesen(dritt)
        os.remove(dritt)
        r = self.tor()
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("paket.drittkomponenten_fehlt", r.stderr)
        self.assertIn("paket: windows-x64 lieferliste RED (exit 65)", r.stdout)
        self.schreiben("paket/windows-x64/drittkomponenten.txt", text.replace("=== Microsoft Visual C++ Runtime ===", "=== Laufzeit ==="))
        r = self.tor()
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("paket.drittkomponenten_eintrag", r.stderr)
        self.schreiben("paket/windows-x64/drittkomponenten.txt", text)
        self.assertEqual(self.tor().returncode, 0, "counter-case: the real file")

    def test_red_when_a_crate_without_licence_file_has_no_text_and_green_again(self):
        # legal question Bun 3 (contract OPEN 34): a record N without its section in the supplement makes the gate red
        self.schreiben("paket/windows-x64/fremd-crates.txt", "C | x | c1 | 1.0 | MIT OR Apache-2.0 | " + SHA_A + "\nN | x | c1 | 1.0\n")
        self.schreiben("paket/windows-x64/fremd-verzeichnis.txt",
                       FremdLizenzen.VERZEICHNIS.replace("quellen=x-src.tar.gz", "quellen=x-src.tar.gz | crates=x-mit | crates-nachtrag=lizenzen/x/crates.txt"))
        self.schreiben("paket/windows-x64/lieferumfang.txt", FremdLizenzen.LIEFERUMFANG + "lizenz lizenzen/x/crates.txt datei:paket/windows-x64/crates.txt\n")
        shutil.copy(os.path.join(HIER, "spdx", "MIT.txt"), self.schreiben_ordner("paket/spdx"))
        self.schreiben("paket/windows-x64/crates.txt", "=== c2 1.0 ===\nLicence chosen: MIT\n")
        r = self.tor()
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("paket.fremd_crate_text_fehlt", r.stderr)
        mit = lesen(os.path.join(HIER, "spdx", "MIT.txt")).replace("Copyright (c) <year> <copyright holders>", "Copyright (c) 2026 C1 Authors")
        self.schreiben("paket/windows-x64/crates.txt", "=== c1 1.0 ===\nLicence chosen: MIT\n\n" + mit)
        r = self.tor()
        self.assertEqual(r.returncode, 0, "counter-case: the section of c1 with the MIT text and its copyright line\n" + r.stderr)

    def schreiben_ordner(self, rel):
        voll = os.path.join(self.rust, rel)
        os.makedirs(voll, exist_ok=True)
        return voll

    def test_red_with_a_forbidden_licence_and_green_again_after_it(self):
        self.schreiben("paket/windows-x64/fremd-verzeichnis.txt", FremdLizenzen.VERZEICHNIS.replace("| MIT |", "| GPL-3.0-only |"))
        r = self.tor()
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("paket.fremd_lizenz_verboten", r.stderr)
        self.assertIn("paket: windows-x64 RED (exit 65)", r.stdout)
        self.schreiben("paket/windows-x64/fremd-verzeichnis.txt", FremdLizenzen.VERZEICHNIS)
        self.assertEqual(self.tor().returncode, 0, "counter-case")

    def test_red_when_one_of_two_platforms_is_red(self):
        os.makedirs(os.path.join(self.rust, "paket", "macos-arm64"))
        self.schreiben("paket/macos-arm64/lieferumfang.txt", FremdLizenzen.LIEFERUMFANG)
        r = self.tor()
        self.assertNotEqual(r.returncode, 0, "macos-arm64 has foreign lines and none of the lists")
        self.assertIn("paket: windows-x64 ok", r.stdout)
        self.assertIn("paket: macos-arm64 RED", r.stdout)

    def test_green_with_a_note_when_no_platform_has_a_foreign_source(self):
        self.schreiben("paket/windows-x64/lieferumfang.txt", "# a comment with fremd:x:1.0\nprogramm bin/a.exe bin:a:a-prog\n"
                       "lizenz lizenzen/drittkomponenten.txt datei:paket/windows-x64/drittkomponenten.txt\n")
        r = self.tor()
        zeilen = [z for z in r.stdout.splitlines() if z.startswith("paket: ")]
        self.assertEqual((r.returncode, zeilen), (0, ["paket: no platform has a foreign source in its positive list",
                                                      "paket: windows-x64 lieferliste ok", "paket: test_bau.py ok"]), r.stderr)

    def test_a_folder_source_counts_as_a_foreign_source(self):
        self.schreiben("paket/windows-x64/lieferumfang.txt", f"daten lib/p/b fremd-ordner:pb:1.0:{SHA_A}\n")
        r = self.tor()
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("paket: windows-x64 RED", r.stdout)

    def test_the_gate_is_part_of_all_after_vertraege(self):
        text = lesen(self.GATES)
        self.assertRegex(text, r'(?m)^GATES="fmt clippy test licenses notices mutants"$')
        self.assertRegex(text, r'(?m)^GATES="\$GATES vertraege"\n(#[^\n]*\n)*GATES="\$GATES paket"$')
        self.assertEqual(text.count('GATES="$GATES paket"'), 1)


class BunVorrat(unittest.TestCase):
    """The recipe of the two collected licence texts, rust/paket/windows-x64/bun-vorrat.py: its functions on small in-memory data
    (no network)."""

    @classmethod
    def setUpClass(cls):
        cls.v = modul_laden("bun_vorrat", os.path.join(HIER, "windows-x64", "bun-vorrat.py"))

    @staticmethod
    def crate(dateien):
        import io
        import tarfile
        puffer = io.BytesIO()
        with tarfile.open(fileobj=puffer, mode="w:gz") as tf:
            for name, inhalt in dateien.items():
                info = tarfile.TarInfo(name)
                info.size = len(inhalt)
                tf.addfile(info, io.BytesIO(inhalt))
        return puffer.getvalue()

    def test_a_licence_expression_is_written_the_spdx_way(self):
        for alt, neu in (("MIT/Apache-2.0", "MIT OR Apache-2.0"), ("Apache-2.0 / MIT", "Apache-2.0 OR MIT"), ("Unlicense/MIT", "Unlicense OR MIT"),
                         ("MIT OR Apache-2.0", "MIT OR Apache-2.0"), ("MIT", "MIT")):
            self.assertEqual(self.v.lizenz_normieren(alt), neu)

    def test_a_crate_archive_yields_the_expression_and_the_licence_files_only(self):
        roh = self.crate({"c-1.0/Cargo.toml": b'[package]\nname = "c"\nlicense = "MIT/Apache-2.0"\n', "c-1.0/LICENSE-MIT": b"mit text\n",
                          "c-1.0/LICENSE-APACHE": b"apache text\n", "c-1.0/src/lib.rs": b"fn x() {}\n", "c-1.0/src/LICENSE.rs": b"no\n",
                          "c-1.0/README.md": b"readme\n", "c-1.0/deep/er/er/LICENSE": b"too deep\n"})
        lizenz, dateien = self.v.crate_lesen(roh)
        self.assertEqual(lizenz, "MIT OR Apache-2.0")
        self.assertEqual(dateien, [("LICENSE-APACHE", b"apache text\n"), ("LICENSE-MIT", b"mit text\n")])

    def test_a_crate_without_a_licence_file_or_field_is_marked(self):
        roh = self.crate({"c-1.0/Cargo.toml": b'[package]\nname = "c"\nlicense-file = "LICENCE"\n'})
        self.assertEqual(self.v.crate_lesen(roh), ("license-file:LICENCE", []))
        self.assertEqual(self.v.crate_lesen(self.crate({"c-1.0/Cargo.toml": b'[package]\nname = "c"\n'})), ("?", []))

    def test_the_lock_yields_registry_crates_with_their_checksums_sorted(self):
        lock = ('[[package]]\nname = "zz"\nversion = "1.0.0"\nsource = "registry+https://github.com/rust-lang/crates.io-index"\nchecksum = "' + SHA_B + '"\n\n'
                '[[package]]\nname = "local"\nversion = "0.1.0"\n\n'
                '[[package]]\nname = "aa"\nversion = "2.0.0"\nsource = "registry+https://github.com/rust-lang/crates.io-index"\nchecksum = "' + SHA_A + '"\n')
        self.assertEqual(self.v.lock_lesen(lock), [("aa", "2.0.0", SHA_A), ("zz", "1.0.0", SHA_B)])

    def test_the_header_of_a_source_file_ends_at_the_first_comment_end(self):
        text = "/*\n * Copyright\n * text   \n */\n\n#pragma once\n/* later */\n"
        self.assertEqual(self.v.kopf_lesen(text), "/*\n * Copyright\n * text\n */\n")

    def test_the_call_needs_two_arguments(self):
        self.assertEqual(self.v.main(["bun-vorrat.py"]), 64)
        self.assertEqual(self.v.main(["bun-vorrat.py", "a", "b", "c"]), 64)


class RgVorrat(unittest.TestCase):
    """The recipe of the collected crate licences of rg.exe, rust/paket/windows-x64/rg-vorrat.py (contract paket, "Geliefertes
    Suchprogramm ripgrep (Windows)"): records and text from crates in memory (no network)."""

    @classmethod
    def setUpClass(cls):
        cls.v = modul_laden("rg_vorrat", os.path.join(HIER, "windows-x64", "rg-vorrat.py"))
        cls.bun = cls.v.bun_vorrat()

    def test_records_and_text_name_the_program_ripgrep_and_mark_a_crate_without_licence_file(self):
        mit = BunVorrat.crate({"a-1.0/Cargo.toml": b'[package]\nname = "a"\nlicense = "Unlicense/MIT"\n', "a-1.0/LICENSE-MIT": b"mit text\n"})
        ohne = BunVorrat.crate({"b-2.0/Cargo.toml": b'[package]\nname = "b"\nlicense = "MIT OR Apache-2.0"\n'})
        roh = {("a", "1.0"): mit, ("b", "2.0"): ohne}
        crates = [(n, v, hashlib.sha256(r).hexdigest()) for (n, v), r in sorted(roh.items())]
        text, zeilen = self.v.sammeln(crates, lambda n, v: roh[(n, v)], self.bun.crate_lesen)
        self.assertEqual(zeilen, f"C | ripgrep | a | 1.0 | Unlicense OR MIT | {crates[0][2]}\n"
                                 f"C | ripgrep | b | 2.0 | MIT OR Apache-2.0 | {crates[1][2]}\nN | ripgrep | b | 2.0\n")
        self.assertEqual(text, "=== a 1.0 (Unlicense OR MIT) ===\n--- LICENSE-MIT ---\nmit text\n"
                               "=== b 2.0 (MIT OR Apache-2.0) ===\n(no licence file in the crate archive; the licence is the expression above)\n")

    def test_a_checksum_other_than_the_lock_stops_the_recipe(self):
        roh = BunVorrat.crate({"a-1.0/Cargo.toml": b'[package]\nname = "a"\nlicense = "MIT"\n'})
        with self.assertRaises(ValueError):
            self.v.sammeln([("a", "1.0", SHA_A)], lambda n, v: roh, self.bun.crate_lesen)

    def test_the_call_needs_two_arguments(self):
        self.assertEqual(self.v.main(["rg-vorrat.py"]), 64)
        self.assertEqual(self.v.main(["rg-vorrat.py", "a", "b", "c"]), 64)


# The merge module as its own tables show it (measured from Microsoft_VC143_CRT_x64.msm 14.44.35211 without Windows): the GUID of the
# module, the signature with the version 14.44 and ten amd64 and ten arm64 files of the file version 14.44.35211.0.
MSM_GUID = "DFEFC2FE_EEE6_424C_841B_D4E66F0C84A3"
MSM_DLL = ("concrt140.dll", "msvcp140.dll", "msvcp140_1.dll", "msvcp140_2.dll", "msvcp140_atomic_wait.dll", "msvcp140_codecvt_ids.dll",
           "vccorlib140.dll", "vcruntime140.dll", "vcruntime140_1.dll", "vcruntime140_threads.dll")
SPALTEN_MSI = {
    "File": ("File", "Component_", "FileName", "FileSize", "Version", "Language", "Attributes", "Sequence"),
    "Component": ("Component", "ComponentId", "Directory_", "Attributes", "Condition", "KeyPath"),
    "Directory": ("Directory", "Directory_Parent", "DefaultDir"),
    "ModuleSignature": ("ModuleID", "Language", "Version"),
    "Binary": ("Name",),
    "CustomAction": ("Action", "Type", "Source", "Target"),
    "CreateFolder": ("Directory_", "Component_"),
    "MsiLockPermissionsEx": ("MsiLockPermissionsEx", "LockObject", "Table", "SDDLText", "Condition"),
    "Property": ("Property", "Value"),
    "Media": ("DiskId", "LastSequence", "Cabinet"),
    "ServiceInstall": ("ServiceInstall", "Name", "DisplayName", "ServiceType", "StartType", "ErrorControl", "LoadOrderGroup", "Dependencies",
                       "StartName", "Password", "Arguments", "Component_", "Description"),
    "ServiceControl": ("ServiceControl", "Name", "Event", "Arguments", "Wait", "Component_"),
    "MsiServiceConfig": ("MsiServiceConfig", "Name", "Event", "ConfigType", "Argument", "Component_"),
    "MsiServiceConfigFailureActions": ("MsiServiceConfigFailureActions", "Name", "Event", "ResetPeriod", "RebootMessage", "Command", "Actions",
                                       "DelayActions", "Component_"),
    "Registry": ("Registry", "Root", "Key", "Name", "Value", "Component_"),
    "RemoveFile": ("FileKey", "Component_", "FileName", "DirProperty", "InstallMode"),
    "InstallExecuteSequence": ("Action", "Condition", "Sequence"),
    "AppSearch": ("Property", "Signature_"),
    "DrLocator": ("Signature_", "Parent", "Path", "Depth"),
    "LaunchCondition": ("Condition", "Description"),
    "Upgrade": ("UpgradeCode", "VersionMin", "VersionMax", "Attributes", "ActionProperty"),
}
MSI_ZIELE = ("bin/wb-plattform.exe", "bin/wb-dienst.exe", "lib/wb-halter.exe", "lib/wb-helfer.exe", "lib/werkbank-stelle.exe", "bin/wb.exe",
             "lizenzen/sbom.cdx.json", "lizenzen/microsoft/hinweis.txt")
# keys of localdumps.txt for the tables of the tests: two programs of the tree, the stelle, the platform service and the foreign program
MSI_LOCALDUMPS = ("copilot.exe", "wb-dienst.exe", "wb-halter.exe", "wb-plattform.exe", "werkbank-stelle.exe")
# the sha256 of manifest.json of a build, the third argument of --angleichen (decision of the orchestrator, 08.12.2026)
MSI_MANIFEST_SHA = "0123456789abcdef" * 4
# (OPEN 41) the message file of the system that every event source names, written by hand here, not taken from bau.py
MSI_MELDUNGSDATEI = "%SystemRoot%\\Microsoft.NET\\Framework64\\v4.0.30319\\EventLogMessages.dll"
# the standard actions of the sequence around the custom action, with the numbers of the Windows Installer
MSI_FOLGE = (("InstallValidate", "1400"), ("InstallInitialize", "1500"), ("StopServices", "1900"), ("DeleteServices", "2000"),
             ("CreateFolders", "3700"), ("InstallFiles", "4000"),
             ("WriteRegistryValues", "5000"), ("InstallServices", "5800"), ("StartServices", "5900"), ("InstallFinalize", "6600"))


def msi_tabellen(bau, ziele=MSI_ZIELE, version="0.1.0", localdumps=MSI_LOCALDUMPS, manifest_sha=MSI_MANIFEST_SHA):
    """The tables of an MSI as WiX 5 would build it from wxs_text (identifiers of bau.py), as {table: [row dict]}; the rows of the merge
    module are the measured ones. A test changes the dict and writes it with msi_text."""
    t = {n: [] for n in SPALTEN_MSI if n not in ("MsiServiceConfig", "MsiServiceConfigFailureActions")}
    t["ModuleSignature"].append({"ModuleID": f"Microsoft_VC143_CRT_X64.{MSM_GUID}", "Language": "0", "Version": "14.44"})
    seq = 0
    t["Directory"] += [{"Directory": "TARGETDIR", "Directory_Parent": "", "DefaultDir": "SourceDir"},
                       {"Directory": "ProgramFiles64Folder", "Directory_Parent": "TARGETDIR", "DefaultDir": "."},
                       {"Directory": "INSTALLFOLDER", "Directory_Parent": "ProgramFiles64Folder", "DefaultDir": "pgcsd0jy|agent-workbench"},
                       {"Directory": f"System64Folder.{MSM_GUID}", "Directory_Parent": "TARGETDIR", "DefaultDir": "System64"}]
    for arch in ("amd64", "arm64"):
        for dll in MSM_DLL:
            seq += 1
            k = f"{dll}_system_{arch}.{MSM_GUID}"
            t["Component"].append({"Component": k, "ComponentId": "{00000000-0000-0000-0000-000000000000}",
                                   "Directory_": f"System64Folder.{MSM_GUID}", "Attributes": "256", "Condition": "", "KeyPath": ""})
            t["File"].append({"File": f"{dll}_{arch}.{MSM_GUID}", "Component_": k, "FileName": f"x{seq}.dll|{dll}", "FileSize": "1",
                              "Version": "14.44.35211.0", "Language": "1033", "Attributes": "512", "Sequence": str(seq)})
    ordner = {"": "INSTALLFOLDER"}
    for ziel in sorted(ziele) + ["manifest.json"]:
        teile = ziel.split("/")
        for i in range(1, len(teile)):
            weg = "/".join(teile[:i])
            if weg not in ordner:
                ordner[weg] = bau.msi_id("ordner", weg + "/")
                t["Directory"].append({"Directory": ordner[weg], "Directory_Parent": ordner["/".join(teile[:i - 1])], "DefaultDir": teile[i - 1]})
        seq += 1
        k = bau.msi_id("komponente", ziel)
        t["Component"].append({"Component": k, "ComponentId": bau.msi_guid("komponente", ziel), "Directory_": ordner["/".join(teile[:-1])],
                               "Attributes": "256", "Condition": "", "KeyPath": bau.msi_id("datei", ziel)})
        t["File"].append({"File": bau.msi_id("datei", ziel), "Component_": k, "FileName": f"k{seq}|{teile[-1]}", "FileSize": "1",
                          "Version": "", "Language": "", "Attributes": "512", "Sequence": str(seq)})
        if ziel in bau.DIENSTE:
            name, start, abhaengig, _ = bau.DIENSTE[ziel]
            t["ServiceInstall"].append({"ServiceInstall": bau.msi_id("installation", name), "Name": name, "DisplayName": name, "ServiceType": "16",
                                        "StartType": {"auto": "2", "demand": "3"}[start], "ErrorControl": "32769", "LoadOrderGroup": "",
                                        "Dependencies": "".join(d + "[~]" for d in abhaengig),
                                        # the admin helper runs as LocalSystem: StartName null (written by hand, not from bau.py)
                                        "StartName": "" if name == "wb-helfer" else "NT SERVICE\\" + name,
                                        # the service part of the model route runs with exactly --dienstteil (written by hand)
                                        "Password": "", "Arguments": "--dienstteil" if name == "wb-modellweg" else "", "Component_": k,
                                        "Description": ""})
            # every service starts on install (163), wb-halter too since it has its service frame (alt: 162 for wb-halter)
            t["ServiceControl"].append({"ServiceControl": bau.msi_id("steuerung", name), "Name": name,
                                        "Event": "163", "Arguments": "", "Wait": "1", "Component_": k})
    # LocalDumps and the event sources: two components of their own below the product folder, 64-bit, a registry value as key path
    # (OPEN 41) EventMessageFile of every source: REG_EXPAND_SZ `#%` and the fixed message file of the system, never a file of the
    # package. alt: no EventMessageFile (decision of the orchestrator, 04.12.2026)
    quellen = []
    for q in ("wb-halter", "wb-plattform", "wb-helfer", "wb-stelle", "wb-modellweg"):
        quellen.append(("SYSTEM\\CurrentControlSet\\Services\\EventLog\\Application\\" + q, "TypesSupported", "#7"))
        quellen.append(("SYSTEM\\CurrentControlSet\\Services\\EventLog\\Application\\" + q, "EventMessageFile", "#%" + MSI_MELDUNGSDATEI))
    # the start of the core service at the logon (DI-L11, Entscheid des Orchestrators, 16.12.2026): one REG_SZ below HKLM\...\Run with the
    # quoted installed path of bin\wb-dienst.exe and the fixed argument, written by hand here
    anmeldung = [("SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Run", "agent-workbench-dienst",
                  "\"[#" + bau.msi_id("datei", "bin/wb-dienst.exe") + "]\" --startdatei-der-person")]
    for schluessel, werte in (("localdumps", [("SOFTWARE\\Microsoft\\Windows\\Windows Error Reporting\\LocalDumps\\" + s, "DumpCount", "#0")
                                              for s in localdumps]),
                              ("ereignisquellen", quellen),
                              # the version of the package (Entscheid des Orchestrators, 16.12.2026): REG_SZ [ProductVersion]
                              ("version", [("SOFTWARE\\agent-workbench", "Version", "[ProductVersion]")])) + ((("anmeldung", anmeldung),) if "bin/wb-dienst.exe" in ziele else ()):
        k = bau.msi_id("komponente", "registry:" + schluessel)
        t["Component"].append({"Component": k, "ComponentId": bau.msi_guid("komponente", "registry:" + schluessel), "Directory_": "INSTALLFOLDER",
                               "Attributes": "260", "Condition": "", "KeyPath": bau.registry_id(werte[0][0], werte[0][1])})
        t["Registry"] += [{"Registry": bau.registry_id(pfad, name), "Root": "2", "Key": pfad, "Name": name, "Value": wert,
                           "Component_": k} for pfad, name, wert in werte]
    # the list of the product folder (decision of the orchestrator, 05.12.2026): a component without a file in INSTALLFOLDER (the folder
    # is its key path), its CreateFolder and one row of MsiLockPermissionsEx; the key of that row is chosen by WiX (not measured)
    k = bau.msi_id("komponente", "ordnerrechte:installfolder")
    t["Component"].append({"Component": k, "ComponentId": bau.msi_guid("komponente", "ordnerrechte:installfolder"),
                           "Directory_": "INSTALLFOLDER", "Attributes": "256", "Condition": "", "KeyPath": ""})
    t["CreateFolder"].append({"Directory_": "INSTALLFOLDER", "Component_": k})
    # the empty product folder goes at the uninstall (Entscheid des Orchestrators, 16.12.2026): the row WiX makes of RemoveFolder
    t["RemoveFile"].append({"FileKey": bau.msi_id("entfernen", "ordnerrechte:installfolder"), "Component_": k, "FileName": "",
                            "DirProperty": "INSTALLFOLDER", "InstallMode": "2"})
    t["MsiLockPermissionsEx"].append({"MsiLockPermissionsEx": "pexOrdnerRechte", "LockObject": "INSTALLFOLDER", "Table": "CreateFolder",
                                      "SDDLText": "O:BAG:SYD:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;0x1200a9;;;BU)(A;OICI;0x1200a9;;;OW)(A;OICI;0x1200a9;;;AC)(A;OICI;0x1200a9;;;S-1-15-2-2)", "Condition": ""})
    t["InstallExecuteSequence"] += [{"Action": a, "Condition": "", "Sequence": s} for a, s in MSI_FOLGE]
    # the program of the product folder (decision of the orchestrator, 05.12.2026): one row of Binary, written by hand here, and its
    # three type-2 actions as SYSTEM at a first installation, --anlegen (3074) and its rollback (3394) before CreateFolders, --pruefen
    # (3074) right after InstallFiles; the numbers are those WiX would give (hergeleitet, not measured)
    t["Binary"] = [{"Name": "WbOrdner"}]
    erst = "NOT Installed AND NOT WIX_UPGRADE_DETECTED"
    # --angleichen (3074) right after InstallFiles at an upgrade, with the sha256 of manifest.json (08.12.2026)
    upgrade = "NOT Installed AND WIX_UPGRADE_DETECTED"
    for aktion, ziel, bedingung, nummer, typ in (
            ("WbOrdnerAnlegen", "--anlegen \"[INSTALLFOLDER]\\\"", erst, "3698", "3074"),
            ("WbOrdnerAnlegenZurueck", "--zurueck \"[INSTALLFOLDER]\\\"", erst, "3699", "3394"),
            ("WbOrdnerAngleichen", f"--angleichen \"[INSTALLFOLDER]\\\" {manifest_sha}", upgrade, "4001", "3074"),
            ("WbOrdnerPruefen", "--pruefen \"[INSTALLFOLDER]\\\"", erst, "4002", "3074")):
        t["CustomAction"].append({"Action": aktion, "Type": typ, "Source": "WbOrdner", "Target": ziel})
        t["InstallExecuteSequence"].append({"Action": aktion, "Condition": bedingung, "Sequence": nummer})
    if "bin/wb-plattform.exe" in ziele:
        # part B4: the rollback (3410) and the commit action (3666) of --erst around it, with its condition
        erst = "NOT Installed AND NOT WIX_UPGRADE_DETECTED"
        for aktion, ziel, bedingung, nummer, typ in (
                ("WbEinrichtenErstZurueck", "--entfernen --rollback", erst, "5801", "3410"),
                ("WbEinrichtenErst", "--einrichten --erst", erst, "5802", "3090"),
                ("WbEinrichtenErstFertig", "--einrichten", erst, "5803", "3666"),
                # the raise of the readers: rollback and commit action around --einrichten, with its condition
                ("WbEinrichtenZurueck", "--entfernen --rollback", "NOT REMOVE~=\"ALL\" AND (Installed OR WIX_UPGRADE_DETECTED)", "5804", "3410"),
                ("WbEinrichten", "--einrichten", "NOT REMOVE~=\"ALL\" AND (Installed OR WIX_UPGRADE_DETECTED)", "5805", "3090"),
                ("WbEinrichtenFertig", "--einrichten", "NOT REMOVE~=\"ALL\" AND (Installed OR WIX_UPGRADE_DETECTED)", "5806", "3666"),
                # OPEN 42 (b): the removal, between StopServices and DeleteServices, without a check of the exit code (3154)
                ("WbEntfernen", "--entfernen", "REMOVE~=\"ALL\" AND NOT UPGRADINGPRODUCTCODE AND PURGE<>\"1\"", "1901", "3154"),
                ("WbEntfernenAlles", "--entfernen --alles", "REMOVE~=\"ALL\" AND NOT UPGRADINGPRODUCTCODE AND PURGE=\"1\"", "1902", "3154")):
            t["CustomAction"].append({"Action": aktion, "Type": typ, "Source": bau.msi_id("datei", "bin/wb-plattform.exe"), "Target": ziel})
            t["InstallExecuteSequence"].append({"Action": aktion, "Condition": bedingung, "Sequence": nummer})
    if "bin/wb-gate.exe" in ziele:
        # A126: the prestart of the hook program right after InstallFiles, as SYSTEM, without a check of the exit code (3154)
        t["CustomAction"].append({"Action": "WbVorstartGate", "Type": "3154", "Source": bau.msi_id("datei", "bin/wb-gate.exe"),
                                  "Target": "--version"})
        t["InstallExecuteSequence"].append({"Action": "WbVorstartGate", "Condition": "NOT REMOVE~=\"ALL\"", "Sequence": "4003"})
    # nothing below %ProgramData%: CreateFolder and MsiLockPermissionsEx hold only the list of the product folder
    # measured rows of the MSI of block A: the merge module brings an AppSearch row and its type-51 action, MajorUpgrade the rows of
    # Upgrade and the downgrade condition
    upgrade = bau.msi_guid("upgrade", "windows-x64")
    t["AppSearch"] += [{"Property": f"ARM64CHECK.{MSM_GUID}", "Signature_": f"Arm64_Reg_Check.{MSM_GUID}"},
                       {"Property": bau.EBENE_EIGENSCHAFT, "Signature_": bau.EBENE_SUCHE}]
    t["DrLocator"].append({"Signature_": bau.EBENE_SUCHE, "Parent": "", "Path": bau.EBENE_SUCHPFAD, "Depth": "0"})
    t["LaunchCondition"] += [{"Condition": "NOT WIX_DOWNGRADE_DETECTED", "Description": "A newer version of agent-workbench is installed."},
                             {"Condition": bau.EBENE_BEDINGUNG, "Description": bau.EBENE_MELDUNG}]
    # the existing product folder (decision of the orchestrator, 05.12.2026, OPEN 05.12.b point 1): two searches and their condition
    for eigenschaft, suche, pfad in (("ORDNER_EIGEN_VORHANDEN", "OrdnerEigenSuche", "[INSTALLFOLDER]"),
                                     ("ORDNER_STANDARD_VORHANDEN", "OrdnerStandardSuche", "[ProgramFiles64Folder]agent-workbench")):
        t["AppSearch"].append({"Property": eigenschaft, "Signature_": suche})
        t["DrLocator"].append({"Signature_": suche, "Parent": "", "Path": pfad, "Depth": "0"})
    t["LaunchCondition"].append({"Condition": bau.ORDNER_BEDINGUNG, "Description": bau.ORDNER_MELDUNG})
    # the mark of a kept level (decision of the orchestrator, 18.12.2026): its search, after the others
    t["AppSearch"].append({"Property": "EBENE_BEHALTEN", "Signature_": "EbeneBehaltenSuche"})
    t["DrLocator"].append({"Signature_": "EbeneBehaltenSuche", "Parent": "", "Path": "[CommonAppDataFolder]agent-workbench\\daten-behalten",
                           "Depth": "0"})
    # U1, MajorUpgrade with Schedule afterInstallExecute: InstallExecute and RemoveExistingProducts before InstallFinalize (the numbers
    # are those of the built MSI, measured in the Windows VM, 04.12.2026; the gate checks only the order)
    t["InstallExecuteSequence"] += [{"Action": "InstallExecute", "Condition": "", "Sequence": "6500"},
                                    {"Action": "RemoveExistingProducts", "Condition": "", "Sequence": "6501"}]
    t["Upgrade"] += [{"UpgradeCode": upgrade, "VersionMin": "", "VersionMax": version, "Attributes": "1", "ActionProperty": "WIX_UPGRADE_DETECTED"},
                     {"UpgradeCode": upgrade, "VersionMin": version, "VersionMax": "", "Attributes": "2", "ActionProperty": "WIX_DOWNGRADE_DETECTED"}]
    t["CustomAction"].append({"Action": f"System64Folder.{MSM_GUID}", "Type": "51", "Source": f"System64Folder.{MSM_GUID}",
                              "Target": "[System64Folder]"})
    t["Property"] += [{"Property": "ProductVersion", "Value": version}, {"Property": "UpgradeCode", "Value": bau.msi_guid("upgrade", "windows-x64")}]
    # WiX 5 lists every secure property here, PURGE with the properties of the search and of MajorUpgrade (hergeleitet, not measured)
    t["Property"].append({"Property": "SecureCustomProperties",
                          "Value": "EBENE_VORHANDEN;PURGE;WIX_DOWNGRADE_DETECTED;WIX_UPGRADE_DETECTED"})
    # the default way to replace the files (ERSATZWEG_VORGABE): every file of the MSI is written at an upgrade
    t["Property"].append({"Property": "REINSTALLMODE", "Value": "amus"})
    t["Media"] += [{"DiskId": "1", "LastSequence": str(seq - 1), "Cabinet": "#programme.cab"}, {"DiskId": "2", "LastSequence": str(seq), "Cabinet": "#manifest.cab"}]
    return t


def msi_text(tabellen):
    zeilen = ["#msi-tabellen 1"]
    for n, spalten in SPALTEN_MSI.items():
        if n not in tabellen:
            zeilen.append("#fehlt\t" + n)
            continue
        zeilen.append("\t".join(("#tabelle", n) + spalten))
        zeilen += ["\t".join(r.get(s, "") for s in spalten) for r in tabellen[n]]
    return "\n".join(zeilen + ["#ende"]) + "\n"


class MsiBau(unittest.TestCase):
    """The MSI of Windows x64 (contract rust/spec/paket, part B, "MSI-Bau mit WiX 5.0.2 (Teil B1b)"): the source `.wxs` from the staged
    tree, step 7 up to the call of WiX, the pinned WiX line of the build tools and the table gate on the tables of a built MSI."""

    @classmethod
    def setUpClass(cls):
        cls.bau = modul_laden("bau_msi", BAU)

    def setUp(self):
        self.ordner = tempfile.mkdtemp(prefix="wb-msi-test-")
        self.stufe = os.path.join(self.ordner, "stufe")
        self.arten = {"bin/wb-plattform.exe": "dienst", "lib/wb-halter.exe": "dienst", "lib/wb-helfer.exe": "dienst",
                      "lib/werkbank-stelle.exe": "dienst",
                      "bin/wb-dienst.exe": "programm", "bin/wb.exe": "programm",
                      "lizenzen/sbom.cdx.json": "daten", "lizenzen/microsoft/hinweis.txt": "lizenz"}
        self.stufe_schreiben()

    def tearDown(self):
        shutil.rmtree(self.ordner, ignore_errors=True)

    def stufe_schreiben(self, version="0.1.0", bau_art="auslieferung", inhalte=None):
        """Stages the files of self.arten: a program `.exe` as a PE32+ file that `crt` passes, every other file as its own target name;
        `inhalte` {target: bytes} replaces the content of single files."""
        import hashlib
        dateien = []
        for ziel, art in sorted(self.arten.items()):
            pfad = os.path.join(self.stufe, *ziel.split("/"))
            os.makedirs(os.path.dirname(pfad), exist_ok=True)
            roh = pe(CrtMergeModule.DYNAMISCH) if ziel.endswith(".exe") else ziel.encode()
            # the program of the model route is a program of the target gnu (PROGRAMM_ZIELE)
            roh = pe(CrtZielJeProgramm.GNU_GEMESSEN) if ziel == "bin/modellweg.exe" else roh
            roh = (inhalte or {}).get(ziel, roh)
            with open(pfad, "wb") as f:
                f.write(roh)
            dateien.append({"pfad": ziel, "groesse": len(roh), "sha256": hashlib.sha256(roh).hexdigest(), "art": art})
        m = {"fassung": 1, "paket": "werkbank", "version": version, "plattform": "windows-x64", "bau": bau_art, "merkmale": [],
             "dateien": dateien, "bibliotheken": 1}
        with open(os.path.join(self.stufe, "manifest.json"), "w", encoding="utf-8") as f:
            json.dump(m, f, indent=1)

    def lauf(self, *argv):
        return subprocess.run([sys.executable, "-I", "-B", BAU] + list(argv), capture_output=True, text=True, check=False)

    def wxs(self, dateien=None):
        import xml.etree.ElementTree as ET
        text = self.bau.wxs_text("0.1.0", sorted(self.arten.items()) if dateien is None else dateien, list(MSI_LOCALDUMPS),
                                manifest_sha256=MSI_MANIFEST_SHA)
        return text, ET.fromstring(text.encode())

    # ---- the source .wxs
    def test_wxs_is_well_formed_wix_with_each_file_once_and_nothing_else(self):
        text, wurzel = self.wxs()
        ns = "{http://wixtoolset.org/schemas/v4/wxs}"
        self.assertEqual(wurzel.tag, ns + "Wix")
        quellen = [f.get("Source") for f in wurzel.iter(ns + "File")]
        erwartet = ["$(var.Stufe)\\" + z.replace("/", "\\") for z in self.arten] + ["$(var.Stufe)\\manifest.json"]
        self.assertEqual(sorted(quellen), sorted(erwartet))
        self.assertEqual(len(quellen), len(set(quellen)))
        self.assertFalse([q for q in quellen if "wix" in q.lower()])
        # one Binary, the program of the product folder; its three actions, the custom actions of part B3 and B4 and the three
        # services are the lines of part B3 (tests below)
        self.assertEqual([dict(b.attrib) for b in wurzel.iter(ns + "Binary")], [{"Id": "WbOrdner", "SourceFile": "$(var.OrdnerProgramm)"}])
        self.assertEqual([c.get("Id") for c in wurzel.iter(ns + "CustomAction")],
                         ["WbOrdnerAnlegen", "WbOrdnerAnlegenZurueck", "WbOrdnerAngleichen", "WbOrdnerPruefen", "WbEinrichtenErstZurueck", "WbEinrichtenErst", "WbEinrichtenErstFertig", "WbEinrichtenZurueck", "WbEinrichten",
                          "WbEinrichtenFertig", "WbEntfernen",
                          "WbEntfernenAlles"])
        self.assertEqual(sorted(s.get("Name") for s in wurzel.iter(ns + "ServiceInstall")),
                         ["wb-halter", "wb-helfer", "wb-plattform", "wb-stelle"])

    def test_wxs_merge_and_mergeref_exactly_once_in_the_feature_of_the_programs(self):
        _, wurzel = self.wxs()
        ns = "{http://wixtoolset.org/schemas/v4/wxs}"
        merges = list(wurzel.iter(ns + "Merge"))
        self.assertEqual(len(merges), 1)
        self.assertEqual(merges[0].attrib, {"Id": "VCRedist", "SourceFile": "$(var.MergeModul)", "DiskId": "1", "Language": "0"})
        refs = list(wurzel.iter(ns + "MergeRef"))
        self.assertEqual(len(refs), 1)
        feature = list(wurzel.iter(ns + "Feature"))
        self.assertEqual(len(feature), 1)
        self.assertEqual([r.get("Id") for r in feature[0].iter(ns + "MergeRef")], ["VCRedist"])
        komponenten = [k.get("Id") for k in wurzel.iter(ns + "Component")]
        self.assertEqual(sorted(komponenten), sorted(r.get("Id") for r in feature[0].iter(ns + "ComponentRef")))
        self.assertEqual(len(komponenten), len(set(komponenten)))

    def test_wxs_manifest_is_the_last_file_on_its_own_medium(self):
        _, wurzel = self.wxs()
        ns = "{http://wixtoolset.org/schemas/v4/wxs}"
        media = {m.get("Id") for m in wurzel.iter(ns + "Media")}
        self.assertEqual(media, {"1", "2"})
        auf_zwei = [k for k in wurzel.iter(ns + "Component") if k.get("DiskId") == "2"]
        self.assertEqual([f.get("Source") for k in auf_zwei for f in k.iter(ns + "File")], ["$(var.Stufe)\\manifest.json"])

    def test_wxs_has_nothing_below_programdata(self):
        # the level and its folders come from --einrichten --erst with their descriptor at creation (part B3, point 2); the source
        # names %ProgramData% only in the early searches for the level and for the mark of a kept level (alt: only for the level)
        text, wurzel = self.wxs()
        ns = "{http://wixtoolset.org/schemas/v4/wxs}"
        self.assertEqual([s.get("Id") for s in wurzel.iter(ns + "StandardDirectory")], ["ProgramFiles64Folder"])
        self.assertEqual(list(wurzel.iter(ns + "Permission")), [])
        # the one RemoveFolder is that of INSTALLFOLDER below ProgramFiles64Folder (the test of the empty product folder pins it)
        self.assertEqual(len(list(wurzel.iter(ns + "RemoveFolder"))), 1)
        # the one CreateFolder is the list of the product folder (decision of the orchestrator, 05.12.2026)
        self.assertEqual(len(list(wurzel.iter(ns + "CreateFolder"))), 1)
        self.assertEqual(len(list(wurzel.iter(ns + "PermissionEx"))), 1)
        self.assertEqual(text.count("CommonAppDataFolder"), 2)
        self.assertIn(f"Path=\"[CommonAppDataFolder]{self.bau.INSTALLORDNER}\"", text)
        self.assertIn(f"Path=\"[CommonAppDataFolder]{self.bau.INSTALLORDNER}\\daten-behalten\"", text)

    def test_the_entries_of_the_app_containers_act_on_the_product_folder_and_are_inherited(self):
        # decision of the orchestrator, 11.12.2026: AC and S-1-15-2-2 read and execute on INSTALLFOLDER itself (no IO, so not only on
        # what lies below) and inherited by folders and files (OI and CI); the protected list (P) stands only on INSTALLFOLDER, the
        # one PermissionEx of the build, so no folder below cuts the inheritance
        kopf, _, aces = self.bau.ORDNER_RECHTE.partition("(")
        self.assertTrue(kopf.endswith("D:P"), kopf)
        eintraege = [e.split(";") for e in ("(" + aces).strip("()").split(")(")]
        for sid in ("AC", "S-1-15-2-2"):
            treffer = [e for e in eintraege if e[5] == sid]
            self.assertEqual(treffer, [["A", "OICI", "0x1200a9", "", "", sid]], sid)
        _, wurzel = self.wxs()
        ns = "{http://wixtoolset.org/schemas/v4/wxs}"
        self.assertEqual([r.get("Sddl") for r in wurzel.iter(ns + "PermissionEx")], [self.bau.ORDNER_RECHTE])

    def test_wxs_product_folder_gets_its_protected_list(self):
        # in the standard place and in a folder the admin chose alike: a component directly in INSTALLFOLDER with CreateFolder and one
        # PermissionEx with exactly the list of the decision of 05.12.2026, in the feature, without a condition
        _, wurzel = self.wxs()
        ns = "{http://wixtoolset.org/schemas/v4/wxs}"
        installfolder = [d for d in wurzel.iter(ns + "Directory") if d.get("Id") == "INSTALLFOLDER"]
        self.assertEqual(len(installfolder), 1)
        cid = self.bau.msi_id("komponente", "ordnerrechte:installfolder")
        direkt = [k for k in installfolder[0].findall(ns + "Component") if k.get("Id") == cid]
        self.assertEqual(len(direkt), 1)
        self.assertEqual(direkt[0].get("Guid"), self.bau.msi_guid("komponente", "ordnerrechte:installfolder"))
        self.assertIsNone(direkt[0].get("Condition"))
        # the empty product folder goes at the uninstall (Entscheid des Orchestrators, 16.12.2026): one RemoveFolder of INSTALLFOLDER with
        # On=uninstall, no own action (alt: only CreateFolder)
        self.assertEqual([c.tag for c in direkt[0]], [ns + "CreateFolder", ns + "RemoveFolder"])
        weg = direkt[0].findall(ns + "RemoveFolder")
        self.assertEqual([(r.get("Id"), r.get("On"), r.get("Directory")) for r in weg],
                         [(self.bau.msi_id("entfernen", "ordnerrechte:installfolder"), "uninstall", None)])
        self.assertEqual(len(list(wurzel.iter(ns + "RemoveFolder"))), 1)
        rechte = list(direkt[0].iter(ns + "PermissionEx"))
        self.assertEqual([(r.get("Sddl"), r.get("Condition")) for r in rechte],
                         [("O:BAG:SYD:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;0x1200a9;;;BU)(A;OICI;0x1200a9;;;OW)(A;OICI;0x1200a9;;;AC)(A;OICI;0x1200a9;;;S-1-15-2-2)", None)])
        self.assertEqual(self.bau.ORDNER_RECHTE, "O:BAG:SYD:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;0x1200a9;;;BU)(A;OICI;0x1200a9;;;OW)(A;OICI;0x1200a9;;;AC)(A;OICI;0x1200a9;;;S-1-15-2-2)")
        self.assertIn(cid, [r.get("Id") for r in wurzel.iter(ns + "ComponentRef")])
        # no launch condition on ProgramFiles64Folder: an admin may choose an own path
        self.assertEqual([b.get("Condition") for b in wurzel.iter(ns + "Launch") if "ProgramFiles64Folder" in (b.get("Condition") or "")], [])

    def test_wxs_first_installation_stops_on_an_existing_product_folder(self):
        # OPEN 05.12.b point 1 (decision of the orchestrator, 05.12.2026): empty or not, an existing INSTALLFOLDER stops a first
        # installation; an upgrade and a repair go on; with INSTALLFOLDER on the command line the search looks there, else at the
        # standard place. No switch yet (point 2 needs the check of the content): fail closed.
        _, wurzel = self.wxs()
        ns = "{http://wixtoolset.org/schemas/v4/wxs}"
        paket = wurzel.find(ns + "Package")
        suchen = {e.get("Id"): [(s.get("Id"), s.get("Path"), s.get("Depth"), s.get("AssignToProperty"))
                                for s in e.iter(ns + "DirectorySearch")] for e in paket.findall(ns + "Property")}
        self.assertEqual(suchen["ORDNER_EIGEN_VORHANDEN"], [("OrdnerEigenSuche", "[INSTALLFOLDER]", "0", "yes")])
        self.assertEqual(suchen["ORDNER_STANDARD_VORHANDEN"],
                         [("OrdnerStandardSuche", "[ProgramFiles64Folder]agent-workbench", "0", "yes")])
        bedingung = ("Installed OR WIX_UPGRADE_DETECTED OR NOT ((INSTALLFOLDER AND ORDNER_EIGEN_VORHANDEN) OR "
                     "(NOT INSTALLFOLDER AND ORDNER_STANDARD_VORHANDEN))")
        start = [s for s in paket.findall(ns + "Launch") if s.get("Condition") == bedingung]
        self.assertEqual(len(start), 1)
        meldung = start[0].get("Message")
        # which folder, why, what an administrator does; ASCII, no path of a machine, no switch while it is not built
        for teil in ("[INSTALLFOLDER]", "[ProgramFiles64Folder]agent-workbench", "Besitzer", "entfernt den Ordner", "INSTALLFOLDER=<Pfad>"):
            self.assertIn(teil, meldung)
        self.assertTrue(meldung.isascii())
        self.assertNotIn("WB_VORHANDENER_ORDNER", meldung)
        self.assertNotIn("C:\\", meldung)
        self.assertNotIn("WB_VORHANDENER_ORDNER", wurzel.find(ns + "Package").get("Name") + "".join(
            e.get("Id") or "" for e in wurzel.iter(ns + "Property")))

    def test_condition_of_the_existing_product_folder(self):
        # the condition as the Windows Installer evaluates it (NOT before AND before OR), for the cases of point 5
        bedingung = self.bau.ORDNER_BEDINGUNG

        def wert(installed=False, upgrade=False, installfolder=False, eigen=False, standard=False):
            ausdruck = (bedingung.replace("WIX_UPGRADE_DETECTED", str(upgrade)).replace("ORDNER_EIGEN_VORHANDEN", str(eigen))
                        .replace("ORDNER_STANDARD_VORHANDEN", str(standard)).replace("INSTALLFOLDER", str(installfolder))
                        .replace("Installed", str(installed)).replace("NOT", "not").replace("AND", "and").replace("OR", "or"))
            return eval(ausdruck)

        self.assertTrue(wert())  # first installation, no folder
        self.assertFalse(wert(standard=True))  # first installation, standard folder exists
        self.assertFalse(wert(installfolder=True, eigen=True))  # first installation, own folder exists
        self.assertTrue(wert(installfolder=True, standard=True))  # own folder new, the standard place does not count
        self.assertTrue(wert(eigen=True))  # without INSTALLFOLDER the search of [INSTALLFOLDER] does not count
        self.assertTrue(wert(upgrade=True, standard=True, installfolder=True, eigen=True))  # upgrade goes on
        self.assertTrue(wert(installed=True, standard=True, installfolder=True, eigen=True))  # repair goes on

    def test_condition_of_the_existing_level(self):
        # the condition as the Windows Installer evaluates it (decision of the orchestrator, 18.12.2026, point 1): a first installation
        # goes on without a level and over a level with the mark of a kept level; every other level stops it; an upgrade and a
        # repair go on
        bedingung = self.bau.EBENE_BEDINGUNG

        def wert(installed=False, upgrade=False, ebene=False, marke=False):
            ausdruck = (bedingung.replace("WIX_UPGRADE_DETECTED", str(upgrade)).replace("EBENE_VORHANDEN", str(ebene))
                        .replace("EBENE_BEHALTEN", str(marke)).replace("Installed", str(installed))
                        .replace("NOT", "not").replace("AND", "and").replace("OR", "or"))
            return eval(ausdruck)

        self.assertTrue(wert())  # first installation, no level
        self.assertFalse(wert(ebene=True))  # first installation, a level without the mark
        self.assertTrue(wert(ebene=True, marke=True))  # first installation over a kept level
        self.assertTrue(wert(marke=True))  # no level found, the mark alone (a race): --erst makes or checks the level
        self.assertTrue(wert(upgrade=True, ebene=True))  # upgrade goes on
        self.assertTrue(wert(installed=True, ebene=True))  # repair goes on

    def test_conditions_of_the_actions_of_the_product_folder(self):
        # as the Windows Installer evaluates them: --anlegen, its rollback and --pruefen only at a first installation, --angleichen
        # only at an upgrade (decision of the orchestrator, 08.12.2026); a repair and a removal run none of them
        def wert(bedingung, installed=False, upgrade=False):
            ausdruck = (bedingung.replace("WIX_UPGRADE_DETECTED", str(upgrade)).replace("Installed", str(installed))
                        .replace("NOT", "not").replace("AND", "and"))
            return eval(ausdruck)

        faelle = {"erst": {}, "upgrade": {"upgrade": True}, "reparatur": {"installed": True},
                  "entfernen": {"installed": True}, "entfernen beim upgrade": {"installed": True, "upgrade": True}}
        for name, soll in (("erst", (True, False)), ("upgrade", (False, True)), ("reparatur", (False, False)),
                           ("entfernen", (False, False)), ("entfernen beim upgrade", (False, False))):
            with self.subTest(fall=name):
                self.assertEqual((wert(self.bau.ORDNER_BEDINGUNG_ERST, **faelle[name]),
                                  wert(self.bau.ORDNER_BEDINGUNG_UPGRADE, **faelle[name])), soll)
        self.assertEqual(self.bau.ORDNER_BEDINGUNG_UPGRADE, "NOT Installed AND WIX_UPGRADE_DETECTED")

    def test_wxs_angleichen_takes_the_sha256_of_the_manifest_and_the_way_to_replace(self):
        ns = "{http://wixtoolset.org/schemas/v4/wxs}"
        dateien = sorted(self.arten.items())
        # the sha256 of the build: 64 hex digits in lower case, nothing else
        for falsch in (None, "", MSI_MANIFEST_SHA.upper(), MSI_MANIFEST_SHA[:63], MSI_MANIFEST_SHA + "0", "g" * 64, 5):
            with self.subTest(sha=falsch):
                with self.assertRaises(ValueError) as e:
                    self.bau.wxs_text("0.1.0", dateien, [], manifest_sha256=falsch)
                self.assertEqual(e.exception.args[0][0], "wxs_manifest_sha256")
        with self.assertRaises(TypeError):
            self.bau.wxs_text("0.1.0", dateien, [])
        # the way to replace the files: default reinstallmode (amus), keiner sets no REINSTALLMODE, another word is an error
        import xml.etree.ElementTree as ET

        def reinstallmode(**weg):
            wurzel = ET.fromstring(self.bau.wxs_text("0.1.0", dateien, [], manifest_sha256=MSI_MANIFEST_SHA, **weg).encode())
            return [dict(e.attrib) for e in wurzel.iter(ns + "Property") if e.get("Id") == "REINSTALLMODE"]
        self.assertEqual(reinstallmode(), [{"Id": "REINSTALLMODE", "Value": "amus"}])
        self.assertEqual(reinstallmode(ersatzweg="keiner"), [])
        self.assertEqual(reinstallmode(ersatzweg="reinstallmode"), [{"Id": "REINSTALLMODE", "Value": "amus"}])
        with self.assertRaises(ValueError) as e:
            self.bau.wxs_text("0.1.0", dateien, [], manifest_sha256=MSI_MANIFEST_SHA, ersatzweg="entfernen")
        self.assertEqual(e.exception.args[0][0], "wxs_ersatzweg")
        self.assertEqual(self.bau.ERSATZWEGE, {"keiner": None, "reinstallmode": "amus"})
        self.assertEqual(self.bau.ERSATZWEG_VORGABE, "reinstallmode")

    def test_manifest_sha256_of_the_staged_tree(self):
        import contextlib
        import io
        with tempfile.TemporaryDirectory() as d:
            with open(os.path.join(d, "manifest.json"), "wb") as f:
                f.write(b"{\"dateien\": []}\n")
            self.assertEqual(self.bau.manifest_sha256(d), hashlib.sha256(b"{\"dateien\": []}\n").hexdigest())
            os.remove(os.path.join(d, "manifest.json"))
            with self.assertRaises(SystemExit) as e:
                with contextlib.redirect_stderr(io.StringIO()):
                    self.bau.manifest_sha256(d)
            self.assertEqual(e.exception.code, 65)

    def test_tor_angleichen_with_the_sha256_of_the_staged_manifest(self):
        t = msi_tabellen(self.bau)
        self.assertEqual(self.tor_mit(t, MSI_MANIFEST_SHA), [])
        # the gate compares with the manifest of the staged tree: another one, or a text of another form, is red
        self.assertIn("msi_custom_action", self.tor_mit(t, "f" * 64))
        self.assertIn("msi_custom_action", self.tor_mit(t, MSI_MANIFEST_SHA.upper()))
        self.assertIn("msi_custom_action", self.tor_mit(t, None))
    def test_tor_ersatzweg_of_the_build(self):
        # the default way reinstallmode: exactly one row REINSTALLMODE amus; another value, none or two rows are red
        t = msi_tabellen(self.bau)
        self.assertEqual([p for p in t["Property"] if p["Property"] == "REINSTALLMODE"], [{"Property": "REINSTALLMODE", "Value": "amus"}])
        self.assertEqual(self.tor_mit(t, MSI_MANIFEST_SHA), [])
        self.assertEqual(self.tor_mit(t, MSI_MANIFEST_SHA, "reinstallmode"), [])
        # the same MSI is red for the way keiner, which wants no row
        self.assertEqual(self.tor_mit(t, MSI_MANIFEST_SHA, "keiner"), ["msi_ersatzweg"])
        t["Property"][-1]["Value"] = "omus"
        self.assertEqual(self.tor_mit(t, MSI_MANIFEST_SHA), ["msi_ersatzweg"])
        self.assertEqual(self.tor_mit(t, MSI_MANIFEST_SHA, "keiner"), ["msi_ersatzweg"])
        ohne = msi_tabellen(self.bau)
        ohne["Property"] = [p for p in ohne["Property"] if p["Property"] != "REINSTALLMODE"]
        self.assertEqual(self.tor_mit(ohne, MSI_MANIFEST_SHA), ["msi_ersatzweg"])
        self.assertEqual(self.tor_mit(ohne, MSI_MANIFEST_SHA, "keiner"), [])
        doppelt = msi_tabellen(self.bau)
        doppelt["Property"].insert(0, {"Property": "REINSTALLMODE", "Value": "omus"})
        self.assertEqual(self.tor_mit(doppelt, MSI_MANIFEST_SHA), ["msi_ersatzweg"])
        # an unknown way is red, never green
        self.assertEqual(self.tor_mit(msi_tabellen(self.bau), MSI_MANIFEST_SHA, "entfernen"), ["msi_ersatzweg"])
        self.assertEqual(self.tor_mit(ohne, MSI_MANIFEST_SHA, "entfernen"), ["msi_ersatzweg"])

    def tor_mit(self, t, sha, *weg):
        return [c for c, _ in self.bau.msi_tabellen_pruefen(msi_text(t), MSI_ZIELE, "0.1.0", "14.44.35211", MSI_LOCALDUMPS, sha, *weg)]

    def test_wxs_first_installation_stops_on_an_existing_level(self):
        _, wurzel = self.wxs()
        ns = "{http://wixtoolset.org/schemas/v4/wxs}"
        paket = wurzel.find(ns + "Package")
        eigenschaften = [e for e in paket.findall(ns + "Property") if e.get("Id") == self.bau.EBENE_EIGENSCHAFT]
        self.assertEqual(len(eigenschaften), 1)
        suchen = list(eigenschaften[0].iter(ns + "DirectorySearch"))
        self.assertEqual([(s.get("Id"), s.get("Path"), s.get("Depth"), s.get("AssignToProperty")) for s in suchen],
                         [(self.bau.EBENE_SUCHE, "[CommonAppDataFolder]agent-workbench", "0", "yes")])
        # the mark of a kept level (decision of the orchestrator, 18.12.2026, point 1): one more search, below the level
        marke = [e for e in paket.findall(ns + "Property") if e.get("Id") == "EBENE_BEHALTEN"]
        self.assertEqual(len(marke), 1)
        self.assertEqual([(s.get("Id"), s.get("Path"), s.get("Depth"), s.get("AssignToProperty"))
                          for s in marke[0].iter(ns + "DirectorySearch")],
                         [("EbeneBehaltenSuche", "[CommonAppDataFolder]agent-workbench\\daten-behalten", "0", "yes")])
        start = [s for s in paket.findall(ns + "Launch") if "EBENE_VORHANDEN" in s.get("Condition")]
        self.assertEqual([s.get("Condition") for s in start],
                         ["Installed OR WIX_UPGRADE_DETECTED OR NOT EBENE_VORHANDEN OR EBENE_BEHALTEN"])
        # the sentence (point 2): the mark that is missing, the steps of an administrator in their order, and PURGE=1 before the
        # uninstall; in ASCII and without an exclamation mark
        meldung = start[0].get("Message")
        self.assertEqual(meldung, self.bau.EBENE_MELDUNG)
        self.assertIn("keine behaltene Ebene", meldung)
        self.assertIn("Marke daten-behalten", meldung)
        schritte = ["1. Verweise darin, die dir /al /s %ProgramData%\\agent-workbench zeigt, je mit rmdir <Verweis> entfernen",
                    "2. takeown /f %ProgramData%\\agent-workbench /r /d Y",
                    "3. icacls %ProgramData%\\agent-workbench /reset /t /c /q",
                    "4. rmdir /s /q %ProgramData%\\agent-workbench"]
        stellen = [meldung.find(s) for s in schritte]
        self.assertNotIn(-1, stellen, meldung)
        self.assertEqual(stellen, sorted(stellen))
        self.assertIn("Solange das Produkt installiert ist, entfernt msiexec /x <Paket> PURGE=1 den Ordner mit.", meldung)
        self.assertTrue(meldung.isascii())
        self.assertNotIn("!", meldung)
        # no square bracket: the Windows Installer would read it as a property in the formatted text
        self.assertNotIn("[", meldung)
        self.assertNotIn("]", meldung)
        # the same name of the mark as the setup in rust/crates/plattform/src/einrichten.rs
        self.assertIn(f"pub const BEHALTEN: &str = \"{self.bau.EBENE_MARKE}\";",
                      lesen(os.path.join(RUST, "crates", "plattform", "src", "einrichten.rs")))
        # PURGE is secure: one Property without a value and without a search (decision of the orchestrator, 03.12.2026, point 4)
        purge = [e for e in paket.findall(ns + "Property") if e.get("Id") == "PURGE"]
        self.assertEqual([(e.attrib, list(e)) for e in purge], [({"Id": "PURGE", "Secure": "yes"}, [])])
        # the search and the condition are standard actions: the one Binary is the program of the product folder; the custom actions are
        # its three, the two of --einrichten (part B3) and the rollback and the commit action of --erst (part B4), and
        # the first installation runs --erst exactly where the launch condition lets it through (no product, no upgrade)
        self.assertEqual([b.get("Id") for b in wurzel.iter(ns + "Binary")], ["WbOrdner"])
        self.assertEqual([c.get("Id") for c in wurzel.iter(ns + "CustomAction")],
                         ["WbOrdnerAnlegen", "WbOrdnerAnlegenZurueck", "WbOrdnerAngleichen", "WbOrdnerPruefen", "WbEinrichtenErstZurueck", "WbEinrichtenErst", "WbEinrichtenErstFertig", "WbEinrichtenZurueck", "WbEinrichten",
                          "WbEinrichtenFertig", "WbEntfernen",
                          "WbEntfernenAlles"])
        self.assertEqual(self.bau.EINRICHTEN_ERST_BEDINGUNG, "NOT Installed AND NOT WIX_UPGRADE_DETECTED")

    # ---- part B3: services, custom action, LocalDumps, event sources
    def test_wxs_services_run_under_their_virtual_accounts_with_control(self):
        _, wurzel = self.wxs()
        ns = "{http://wixtoolset.org/schemas/v4/wxs}"
        gesehen = {}
        for k in wurzel.iter(ns + "Component"):
            dateien = [f.get("Source") for f in k.findall(ns + "File")]
            for s in k.findall(ns + "ServiceInstall"):
                gesehen[s.get("Name")] = (dateien, {a: v for a, v in s.attrib.items() if a != "Id"},
                                          [d.get("Id") for d in s.findall(ns + "ServiceDependency")],
                                          [{a: v for a, v in c.attrib.items() if a != "Id"} for c in k.findall(ns + "ServiceControl")])
        basis = {"Type": "ownProcess", "ErrorControl": "normal", "Vital": "yes"}
        steuerung = [{"Start": "install", "Stop": "both", "Remove": "uninstall", "Wait": "yes"}]
        # all three services start on install (wb-stelle: contract stelle, section 16.2); wb-halter again since it has its service frame (alt: its ServiceControl had no Start)
        self.assertEqual(gesehen, {
            "wb-halter": (["$(var.Stufe)\\lib\\wb-halter.exe"], dict(basis, Name="wb-halter", DisplayName="wb-halter", Start="auto",
                                                                     Account="NT SERVICE\\wb-halter"), [], [dict(steuerung[0], Name="wb-halter")]),
            "wb-plattform": (["$(var.Stufe)\\bin\\wb-plattform.exe"], dict(basis, Name="wb-plattform", DisplayName="wb-plattform",
                                                                          Start="auto", Account="NT SERVICE\\wb-plattform"), [],
                             [dict(steuerung[0], Name="wb-plattform")]),
            # the admin helper: no attribute Account, so StartName stays null and the service runs as LocalSystem (contract
            # windows-einschluss, "Admin-Helfer (`helfer`)"); it starts on install like the others
            "wb-helfer": (["$(var.Stufe)\\lib\\wb-helfer.exe"], dict(basis, Name="wb-helfer", DisplayName="wb-helfer", Start="auto"), [],
                          [dict(steuerung[0], Name="wb-helfer")]),
            "wb-stelle": (["$(var.Stufe)\\lib\\werkbank-stelle.exe"], dict(basis, Name="wb-stelle", DisplayName="wb-stelle",
                                                                           Start="auto", Account="NT SERVICE\\wb-stelle"), [],
                          [dict(steuerung[0], Name="wb-stelle")]),
        })
        # every identifier of the source once, across all elements
        ids = [e.get("Id") for e in wurzel.iter() if e.get("Id") and e.tag not in (ns + "ComponentRef", ns + "MergeRef")]
        self.assertEqual(len(ids), len(set(ids)))
        # no password, no arguments, no configuration of the frame by WiX (that is --einrichten)
        for name in ("ServiceConfig", "ServiceConfigFailureActions", "RequiredPrivilege"):
            self.assertEqual(list(wurzel.iter(ns + name)), [], name)

    def test_wxs_the_service_part_of_the_model_route_with_its_dependency_and_argument(self):
        # contract modellweg, 17a.10, point 3: service wb-modellweg on the program bin/modellweg.exe, automatic, depends on wb-halter,
        # command line exactly `--dienstteil` (the same file stays the program of the person, point 1)
        self.assertEqual(self.bau.DIENSTE["bin/modellweg.exe"], ("wb-modellweg", "auto", ("wb-halter",), "--dienstteil"))
        self.assertEqual({n: a for n, _, _, a in self.bau.DIENSTE.values() if a}, {"wb-modellweg": "--dienstteil"})
        self.assertIn("bin:modellweg:modellweg", self.bau.LOCALDUMPS_PFLICHT)
        self.assertEqual(self.bau.dienst_konto("wb-modellweg"), "NT SERVICE\\wb-modellweg")
        self.assertEqual(self.bau.dienst_ereignis("wb-modellweg"), "163")
        ziele = MSI_ZIELE + ("bin/modellweg.exe",)
        dateien = sorted(self.arten.items()) + [("bin/modellweg.exe", "dienst")]
        _, wurzel = self.wxs(dateien)
        ns = "{http://wixtoolset.org/schemas/v4/wxs}"
        s = [s for s in wurzel.iter(ns + "ServiceInstall") if s.get("Name") == "wb-modellweg"]
        self.assertEqual(len(s), 1)
        self.assertEqual({a: v for a, v in s[0].attrib.items() if a != "Id"},
                         {"Name": "wb-modellweg", "DisplayName": "wb-modellweg", "Type": "ownProcess", "Start": "auto",
                          "ErrorControl": "normal", "Vital": "yes", "Account": "NT SERVICE\\wb-modellweg", "Arguments": "--dienstteil"})
        self.assertEqual([d.get("Id") for d in s[0].findall(ns + "ServiceDependency")], ["wb-halter"])
        # every other service has no attribute Arguments
        self.assertEqual([x.get("Name") for x in wurzel.iter(ns + "ServiceInstall") if "Arguments" in x.attrib], ["wb-modellweg"])
        t = msi_tabellen(self.bau, ziele)
        zeile = [r for r in t["ServiceInstall"] if r["Name"] == "wb-modellweg"][0]
        self.assertEqual((zeile["Dependencies"], zeile["Arguments"], zeile["StartType"]), ("wb-halter[~]", "--dienstteil", "2"))
        self.assertEqual(self.tor(t, ziele=ziele), [])
        # counter-checks: without the dependency, without the argument, with another argument, and an argument on another service
        for spalte, wert, name in (("Dependencies", "", "wb-modellweg"), ("Arguments", "", "wb-modellweg"),
                                   ("Arguments", "--dienstteil --x", "wb-modellweg"), ("Arguments", "--dienstteil", "wb-halter")):
            with self.subTest(spalte=spalte, wert=wert, name=name):
                t = msi_tabellen(self.bau, ziele)
                [r for r in t["ServiceInstall"] if r["Name"] == name][0][spalte] = wert
                self.assertEqual(self.tor(t, ziele=ziele), ["msi_dienst", "msi_dienst"])
        # without bin/modellweg.exe in the tree the same service is foreign
        t = msi_tabellen(self.bau)
        t["ServiceInstall"].append(dict(t["ServiceInstall"][0], ServiceInstall="S_X", Name="wb-modellweg", DisplayName="wb-modellweg",
                                        StartName="NT SERVICE\\wb-modellweg", Dependencies="wb-halter[~]", Arguments="--dienstteil"))
        self.assertIn("msi_dienst", self.tor(t))
        # the line `programm` of the program is refused: the program of the model route is a service
        with self.assertRaises(ValueError) as e:
            self.bau.wxs_text("0.1.0", sorted(self.arten.items()) + [("bin/modellweg.exe", "programm")], list(MSI_LOCALDUMPS),
                              manifest_sha256=MSI_MANIFEST_SHA)
        self.assertEqual(e.exception.args[0], ("wxs_dienst", "bin/modellweg.exe programm"))

    def test_the_service_part_of_the_model_route_is_an_event_source_as_the_holder(self):
        # contract modellweg, 17a.10, point 3, "Ereignisse": source wb-modellweg, with the values of wb-halter
        _, wurzel = self.wxs()
        ns = "{http://wixtoolset.org/schemas/v4/wxs}"
        quelle = "SYSTEM\\CurrentControlSet\\Services\\EventLog\\Application\\"
        werte = {q: {(r.get("Name"), r.get("Type"), r.get("Value")) for r in wurzel.iter(ns + "RegistryValue")
                     if r.get("Key") == quelle + q}
                 for q in ("wb-halter", "wb-modellweg")}
        self.assertEqual(werte["wb-modellweg"], werte["wb-halter"])
        self.assertEqual(len(werte["wb-modellweg"]), 2)

    def test_wxs_the_stelle_is_a_service_only_with_its_entry(self):
        # the stelle of contract 6 (section 16.2): service wb-stelle, automatic, no dependency
        self.assertEqual(self.bau.DIENSTE["lib/werkbank-stelle.exe"], ("wb-stelle", "auto", (), ""))
        self.assertIn("bin:stelle:werkbank-stelle", self.bau.LOCALDUMPS_PFLICHT)
        # counter-check: without the entry the line `dienst` of the stelle is refused
        alt = dict(self.bau.DIENSTE)
        try:
            del self.bau.DIENSTE["lib/werkbank-stelle.exe"]
            with self.assertRaises(ValueError) as e:
                self.bau.wxs_text("0.1.0", sorted(self.arten.items()), list(MSI_LOCALDUMPS), manifest_sha256=MSI_MANIFEST_SHA)
            self.assertEqual(e.exception.args[0], ("wxs_dienst", "lib/werkbank-stelle.exe dienst"))
        finally:
            self.bau.DIENSTE.clear()
            self.bau.DIENSTE.update(alt)
        self.wxs()

    def test_wxs_a_service_needs_its_entry_and_its_art(self):
        for dateien, ziel in (([("bin/x.exe", "dienst")], "bin/x.exe"), ([("lib/wb-halter.exe", "programm")], "lib/wb-halter.exe")):
            with self.subTest(ziel=ziel), self.assertRaises(ValueError) as e:
                self.bau.wxs_text("0.1.0", dateien, [], manifest_sha256=MSI_MANIFEST_SHA)
            self.assertEqual(e.exception.args[0], ("wxs_dienst", f"{ziel} {dateien[0][1]}"))
        for schluessel in (["WB.EXE"], ["wb-halter.exe", "wb-halter.exe"], ["wb halter.exe"], ["wb-halter"]):
            with self.subTest(schluessel=schluessel), self.assertRaises(ValueError) as e:
                self.bau.wxs_text("0.1.0", sorted(self.arten.items()), schluessel, manifest_sha256=MSI_MANIFEST_SHA)
            self.assertEqual(e.exception.args[0][0], "wxs_localdumps")

    def test_wxs_custom_action_einrichten_runs_deferred_as_system_between_the_services(self):
        _, wurzel = self.wxs()
        ns = "{http://wixtoolset.org/schemas/v4/wxs}"
        # the three actions of the product folder have their own test (test_wxs_product_folder_program_runs_from_binary)
        aktionen = [dict(c.attrib) for c in wurzel.iter(ns + "CustomAction") if not c.get("Id").startswith("WbOrdner")]
        datei = self.bau.msi_id("datei", "bin/wb-plattform.exe")
        rest = {"Execute": "deferred", "Impersonate": "no", "Return": "check"}
        # part B4: the rollback action of --erst and its commit action, as SYSTEM, without a check of the exit code
        zurueck = dict(rest, Execute="rollback", Return="ignore")
        fertig = dict(rest, Execute="commit", Return="ignore")
        self.assertEqual(aktionen, [dict(zurueck, Id="WbEinrichtenErstZurueck", FileRef=datei, ExeCommand="--entfernen --rollback"),
                                    dict(rest, Id="WbEinrichtenErst", FileRef=datei, ExeCommand="--einrichten --erst"),
                                    dict(fertig, Id="WbEinrichtenErstFertig", FileRef=datei, ExeCommand="--einrichten"),
                                    dict(zurueck, Id="WbEinrichtenZurueck", FileRef=datei, ExeCommand="--entfernen --rollback"),
                                    dict(rest, Id="WbEinrichten", FileRef=datei, ExeCommand="--einrichten"),
                                    dict(fertig, Id="WbEinrichtenFertig", FileRef=datei, ExeCommand="--einrichten"),
                                    # OPEN 42 (b): the removal, deferred as SYSTEM, without a check of the exit code
                                    dict(rest, Return="ignore", Id="WbEntfernen", FileRef=datei, ExeCommand="--entfernen"),
                                    dict(rest, Return="ignore", Id="WbEntfernenAlles", FileRef=datei,
                                         ExeCommand="--entfernen --alles")])
        dateien = {f.get("Id"): f.get("Source") for f in wurzel.iter(ns + "File")}
        self.assertEqual(dateien[datei], "$(var.Stufe)\\bin\\wb-plattform.exe")
        # --erst on a first installation only, the plain one on every other action but the removal; one after the other behind
        # InstallServices (StartServices follows in the standard sequence)
        folge = [dict(c.attrib) for s in wurzel.iter(ns + "InstallExecuteSequence") for c in s if not c.get("Action").startswith("WbOrdner")]
        # the rollback action right before --erst and the commit action right after it, both with the condition of --erst (part B4)
        self.assertEqual(folge, [{"Action": "WbEinrichtenErstZurueck", "After": "InstallServices",
                                  "Condition": "NOT Installed AND NOT WIX_UPGRADE_DETECTED"},
                                 {"Action": "WbEinrichtenErst", "After": "WbEinrichtenErstZurueck",
                                  "Condition": "NOT Installed AND NOT WIX_UPGRADE_DETECTED"},
                                 {"Action": "WbEinrichtenErstFertig", "After": "WbEinrichtenErst",
                                  "Condition": "NOT Installed AND NOT WIX_UPGRADE_DETECTED"},
                                 # the raise of the readers: the rollback action right before --einrichten, the commit action
                                 # right after it, both with its condition
                                 {"Action": "WbEinrichtenZurueck", "After": "WbEinrichtenErstFertig",
                                  "Condition": "NOT REMOVE~=\"ALL\" AND (Installed OR WIX_UPGRADE_DETECTED)"},
                                 {"Action": "WbEinrichten", "After": "WbEinrichtenZurueck",
                                  "Condition": "NOT REMOVE~=\"ALL\" AND (Installed OR WIX_UPGRADE_DETECTED)"},
                                 {"Action": "WbEinrichtenFertig", "After": "WbEinrichten",
                                  "Condition": "NOT REMOVE~=\"ALL\" AND (Installed OR WIX_UPGRADE_DETECTED)"},
                                 {"Action": "WbEntfernen", "After": "StopServices",
                                  "Condition": "REMOVE~=\"ALL\" AND NOT UPGRADINGPRODUCTCODE AND PURGE<>\"1\""},
                                 {"Action": "WbEntfernenAlles", "After": "WbEntfernen",
                                  "Condition": "REMOVE~=\"ALL\" AND NOT UPGRADINGPRODUCTCODE AND PURGE=\"1\""}])
        # the two conditions of bau.py never hold together, and one of them holds on every action but the removal: each condition read
        # as a formula of the three properties (REMOVE~="ALL" only with an installed product)
        def gilt(bedingung, **werte):
            ausdruck = bedingung.replace("REMOVE~=\"ALL\"", "entfernen").replace("WIX_UPGRADE_DETECTED", "upgrade")
            ausdruck = re.sub(r"\bInstalled\b", "installiert", ausdruck)
            ausdruck = re.sub(r"\b(NOT|AND|OR)\b", lambda m: m.group(1).lower(), ausdruck)
            self.assertRegex(ausdruck, r"^[a-z() ]+$")
            return eval(ausdruck, {"__builtins__": {}}, werte)
        for installiert in (False, True):
            for upgrade in (False, True):
                for entfernen in (False, True) if installiert else (False,):
                    werte = {"installiert": installiert, "upgrade": upgrade, "entfernen": entfernen}
                    erst, einfach = gilt(self.bau.EINRICHTEN_ERST_BEDINGUNG, **werte), gilt(self.bau.EINRICHTEN_BEDINGUNG, **werte)
                    with self.subTest(**werte):
                        self.assertFalse(erst and einfach)
                        self.assertEqual(erst or einfach, not entfernen)
                        self.assertEqual(erst, not installiert and not upgrade)
        # OPEN 42 (b): exactly one of the two rows of the removal runs on a removal that is no upgrade, by PURGE; none runs on an
        # upgrade (UPGRADINGPRODUCTCODE set) or on any action that is no removal; both never together with a row of the setup
        def entfernt(bedingung, entfernen, upgrade, purge):
            ausdruck = bedingung.replace("REMOVE~=\"ALL\"", "entfernen").replace("UPGRADINGPRODUCTCODE", "upgrade")
            ausdruck = ausdruck.replace("PURGE<>\"1\"", "(not purge)").replace("PURGE=\"1\"", "purge")
            ausdruck = re.sub(r"\b(NOT|AND|OR)\b", lambda m: m.group(1).lower(), ausdruck)
            self.assertRegex(ausdruck, r"^[a-z() ]+$")
            return eval(ausdruck, {"__builtins__": {}}, {"entfernen": entfernen, "upgrade": upgrade, "purge": purge})
        for entfernen in (False, True):
            for upgrade in (False, True):
                for purge in (False, True):
                    einfach = entfernt(self.bau.ENTFERNEN_BEDINGUNG, entfernen, upgrade, purge)
                    alles = entfernt(self.bau.ENTFERNEN_ALLES_BEDINGUNG, entfernen, upgrade, purge)
                    with self.subTest(entfernen=entfernen, upgrade=upgrade, purge=purge):
                        self.assertFalse(einfach and alles)
                        self.assertEqual(einfach, entfernen and not upgrade and not purge)
                        self.assertEqual(alles, entfernen and not upgrade and purge)
        self.assertEqual(self.bau.PURGE_EIGENSCHAFT, "PURGE")
        self.assertEqual((self.bau.ENTFERNEN_NACH, self.bau.ENTFERNEN_VOR), ("StopServices", "DeleteServices"))
        # type 18 (an installed file as program) + deferred 0x400 + no impersonation 0x800
        self.assertEqual(int(self.bau.EINRICHTEN_TYP), 2 + 16 + 0x400 + 0x800)
        self.assertEqual(int(self.bau.ENTFERNEN_TYP), 18 + 0x40 + 0x400 + 0x800)
        # rollback 0x100 and commit 0x200 in the script, each without a check of the exit code (0x40)
        self.assertEqual(int(self.bau.EINRICHTEN_ZURUECK_TYP), 18 + 0x40 + 0x100 + 0x400 + 0x800)
        self.assertEqual(int(self.bau.EINRICHTEN_FERTIG_TYP), 18 + 0x40 + 0x200 + 0x400 + 0x800)
        # neither runs on an update, a repair or a removal: the condition of --erst (a rollback of an update never takes its folders)
        for aktion, _, bedingung, *_ in self.bau.EINRICHTEN_AKTIONEN[:3]:
            self.assertEqual(bedingung, self.bau.EINRICHTEN_ERST_BEDINGUNG, aktion)
        # the rollback and the commit action around --einrichten: its condition, the same arguments and types as those of --erst
        self.assertEqual([(a, arg, b, aus, r, t) for a, arg, b, aus, r, t in self.bau.EINRICHTEN_AKTIONEN[3:]],
                         [("WbEinrichtenZurueck", "--entfernen --rollback", self.bau.EINRICHTEN_BEDINGUNG, "rollback", "ignore", "3410"),
                          ("WbEinrichten", "--einrichten", self.bau.EINRICHTEN_BEDINGUNG, "deferred", "check", "3090"),
                          ("WbEinrichtenFertig", "--einrichten", self.bau.EINRICHTEN_BEDINGUNG, "commit", "ignore", "3666")])
        # counter-check: without bin/wb-plattform.exe (scaffold) there is no custom action and no sequence of our own but the three
        # of the product folder, which run from the table Binary
        _, ohne = self.wxs([(z, a) for z, a in sorted(self.arten.items()) if z != "bin/wb-plattform.exe"])
        self.assertEqual([c.get("Id") for c in ohne.iter(ns + "CustomAction")], ["WbOrdnerAnlegen", "WbOrdnerAnlegenZurueck", "WbOrdnerAngleichen", "WbOrdnerPruefen"])
        self.assertEqual([c.get("Action") for s in ohne.iter(ns + "InstallExecuteSequence") for c in s],
                         ["WbOrdnerAnlegen", "WbOrdnerAnlegenZurueck", "WbOrdnerAngleichen", "WbOrdnerPruefen"])

    def test_wxs_localdumps_and_event_sources_are_64_bit_registry_values_of_hklm(self):
        _, wurzel = self.wxs()
        ns = "{http://wixtoolset.org/schemas/v4/wxs}"
        werte = {}
        for k in wurzel.iter(ns + "Component"):
            for r in k.findall(ns + "RegistryValue"):
                self.assertEqual(k.findall(ns + "File"), [])
                werte[(r.get("Root"), r.get("Key"), r.get("Name"), r.get("Type"), r.get("Value"))] = r.get("KeyPath")
        dumps = "SOFTWARE\\Microsoft\\Windows\\Windows Error Reporting\\LocalDumps\\"
        quelle = "SYSTEM\\CurrentControlSet\\Services\\EventLog\\Application\\"
        soll = {("HKLM", dumps + s, "DumpCount", "integer", "0") for s in MSI_LOCALDUMPS}
        soll |= {("HKLM", quelle + q, "TypesSupported", "integer", "7") for q in ("wb-halter", "wb-plattform", "wb-helfer", "wb-stelle",
                                                                                   "wb-modellweg")}
        # (OPEN 41) EventMessageFile: the fixed message file of the system, expandable, never a program of the package, which the
        # service EventLog would hold (alt: no EventMessageFile, decision of the orchestrator, 04.12.2026)
        soll |= {("HKLM", quelle + q, "EventMessageFile", "expandable", MSI_MELDUNGSDATEI) for q in ("wb-halter", "wb-plattform",
                                                                                                    "wb-helfer", "wb-stelle",
                                                                                                    "wb-modellweg")}
        # the start of the core service at the logon (DI-L11, Entscheid des Orchestrators, 16.12.2026): REG_SZ below HKLM, the quoted path
        # of bin\wb-dienst.exe of the product folder and the one argument (alt: no value below Run)
        run = ("HKLM", "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Run", "agent-workbench-dienst", "string",
               "\"[#" + self.bau.msi_id("datei", "bin/wb-dienst.exe") + "]\" --startdatei-der-person")
        soll.add(run)
        # the version of the package (Entscheid des Orchestrators, 16.12.2026): REG_SZ [ProductVersion] below HKLM\SOFTWARE\agent-workbench,
        # its own key path (alt: no such value)
        version = ("HKLM", "SOFTWARE\\agent-workbench", "Version", "string", "[ProductVersion]")
        soll.add(version)
        self.assertEqual(set(werte), soll)
        self.assertEqual(werte[version], "yes")
        self.assertEqual(sorted(v for v in werte.values() if v), ["yes", "yes", "yes", "yes"])
        self.assertEqual(werte[run], "yes")
        # the key path of the event sources stays TypesSupported of wb-halter; every RegistryValue has its own Id
        self.assertEqual(werte[("HKLM", quelle + "wb-halter", "TypesSupported", "integer", "7")], "yes")
        ids = [r.get("Id") for r in wurzel.iter(ns + "RegistryValue")]
        self.assertEqual(len(ids), len(set(ids)))
        # counter-check: without bin/wb-plattform.exe both sources keep both values; the value names no file of the build
        _, ohne = self.wxs([(z, a) for z, a in sorted(self.arten.items()) if z != "bin/wb-plattform.exe"])
        namen = {(r.get("Key"), r.get("Name"), r.get("Value")) for r in ohne.iter(ns + "RegistryValue")}
        for q in ("wb-halter", "wb-plattform", "wb-helfer", "wb-stelle", "wb-modellweg"):
            self.assertIn((quelle + q, "TypesSupported", "7"), namen)
            self.assertIn((quelle + q, "EventMessageFile", MSI_MELDUNGSDATEI), namen)
        # only the value of the start at the logon names a file of the build, and only bin\wb-dienst.exe (alt: no value names one)
        self.assertEqual([r.get("Name") for r in wurzel.iter(ns + "RegistryValue") if "[#" in (r.get("Value") or "")],
                         ["agent-workbench-dienst"])
        # counter-check: without bin/wb-dienst.exe there is no value below Run
        _, ohne_dienst = self.wxs([(z, a) for z, a in sorted(self.arten.items()) if z != "bin/wb-dienst.exe"])
        self.assertFalse(any("CurrentVersion\\Run" in (r.get("Key") or "") for r in ohne_dienst.iter(ns + "RegistryValue")))
        # no extension of WiX: no element of another namespace
        self.assertEqual({e.tag.split("}")[0] for e in wurzel.iter()}, {ns.rstrip("}")})

    def test_wxs_removes_the_old_product_after_the_new_one_is_installed(self):
        # U1 (decision of the orchestrator, 04.12.2026): exactly one MajorUpgrade, scheduled after InstallExecute
        _, wurzel = self.wxs()
        ns = "{http://wixtoolset.org/schemas/v4/wxs}"
        upgrade = list(wurzel.iter(ns + "MajorUpgrade"))
        self.assertEqual(len(upgrade), 1)
        self.assertEqual(upgrade[0].get("Schedule"), "afterInstallExecute")
        self.assertEqual(upgrade[0].get("DowngradeErrorMessage"), "A newer version of agent-workbench is installed.")

    def test_wxs_command_takes_the_keys_of_localdumps_txt(self):
        schluessel = self.bau.localdumps_schluessel(RUST)
        self.assertIn("copilot.exe", schluessel)
        self.assertIn("wb-halter.exe", schluessel)
        self.assertNotIn("node.exe", schluessel)
        self.arten["bin/modellweg.exe"] = "dienst"
        self.stufe_schreiben()
        rust = os.path.join(self.ordner, "rust-ld")
        shutil.copytree(os.path.join(RUST, "paket"), os.path.join(rust, "paket"))
        shutil.copytree(os.path.join(RUST, "spec", "paket"), os.path.join(rust, "spec", "paket"))
        aus = os.path.join(self.ordner, "ld.wxs")
        r = self.lauf("wxs", "--rust", rust, "--stufe", self.stufe, "--version", "0.1.0", "--aus", aus)
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertIn("LocalDumps\\copilot.exe\"", lesen(aus))
        # counter-check: a red list of LocalDumps stops the source (same check as lieferliste)
        liste = os.path.join(rust, "paket", "windows-x64", "localdumps.txt")
        with open(liste, "a", encoding="utf-8") as f:
            f.write("node.exe extern\n")
        r = self.lauf("wxs", "--rust", rust, "--stufe", self.stufe, "--version", "0.1.0", "--aus", aus)
        self.assertEqual(r.returncode, 65)
        self.assertTrue(r.stderr.startswith("paket.localdumps_verboten:"), r.stderr)
        os.remove(liste)
        r = self.lauf("wxs", "--rust", rust, "--stufe", self.stufe, "--version", "0.1.0", "--aus", aus)
        self.assertEqual(r.returncode, 65)
        self.assertTrue(r.stderr.startswith("paket.localdumps_fehlt:"), r.stderr)

    def test_the_stelle_is_an_event_source_as_the_holder(self):
        # contract stelle, 16.8 "Ereignisprotokoll" (decision of the contract holder, 05.12.2026): the source wb-stelle with the
        # values of wb-halter, so that its events (start, diagnosis, refusals) land under its own name
        self.assertEqual(self.bau.EREIGNISQUELLEN, ("wb-halter", "wb-plattform", "wb-helfer", "wb-stelle", "wb-modellweg"))
        self.assertEqual(self.bau.DIENSTE["lib/werkbank-stelle.exe"][0], "wb-stelle")
        _, wurzel = self.wxs()
        ns = "{http://wixtoolset.org/schemas/v4/wxs}"
        quelle = "SYSTEM\\CurrentControlSet\\Services\\EventLog\\Application\\"
        werte = {q: {(r.get("Name"), r.get("Type"), r.get("Value")) for r in wurzel.iter(ns + "RegistryValue")
                     if r.get("Key") == quelle + q}
                 for q in ("wb-halter", "wb-stelle")}
        self.assertEqual(werte["wb-stelle"], werte["wb-halter"])
        self.assertEqual(len(werte["wb-stelle"]), 2)

    def test_the_admin_helper_is_the_one_service_under_localsystem(self):
        # contract windows-einschluss, "Admin-Helfer (`helfer`)"; decision of the orchestrator, 04.12.2026
        self.assertEqual(self.bau.DIENST_LOCALSYSTEM, ("wb-helfer",))
        self.assertEqual(self.bau.DIENSTE["lib/wb-helfer.exe"], ("wb-helfer", "auto", (), ""))
        self.assertEqual({n for n, _, _, _ in self.bau.DIENSTE.values()} & set(self.bau.DIENST_LOCALSYSTEM), {"wb-helfer"})
        self.assertEqual(self.bau.dienst_konto("wb-helfer"), "")
        self.assertEqual(self.bau.dienst_konto("wb-halter"), "NT SERVICE\\wb-halter")
        self.assertEqual(self.bau.dienst_ereignis("wb-helfer"), "163")
        # StopServices stops it on removal (bit 32 of the event) before --entfernen, and DeleteServices deletes it after (bit 128)
        self.assertTrue(int(self.bau.dienst_ereignis("wb-helfer")) & 32 and int(self.bau.dienst_ereignis("wb-helfer")) & 128)
        self.assertEqual((self.bau.ENTFERNEN_NACH, self.bau.ENTFERNEN_VOR), ("StopServices", "DeleteServices"))
        self.assertIn("wb-helfer", self.bau.EREIGNISQUELLEN)
        for wert in ("", None, "LocalSystem", ".\\localsystem", "NT AUTHORITY\\SYSTEM"):
            self.assertTrue(self.bau.ist_localsystem(wert), wert)
        for wert in ("NT SERVICE\\wb-helfer", "NT AUTHORITY\\NetworkService", "NT AUTHORITY\\LocalService", "x\\LocalSystem"):
            self.assertFalse(self.bau.ist_localsystem(wert), wert)
        # green: the tables with the helper under LocalSystem; its rows are the ones of DIENSTE
        t = msi_tabellen(self.bau)
        self.assertEqual(self.tor(t), [])
        zeile = [r for r in t["ServiceInstall"] if r["Name"] == "wb-helfer"]
        self.assertEqual([(r["StartName"], r["Password"], r["StartType"], r["Dependencies"]) for r in zeile], [("", "", "2", "")])
        self.assertEqual([s["Event"] for s in t["ServiceControl"] if s["Name"] == "wb-helfer"], ["163"])
        # counter-check: every other service under LocalSystem is red with its own code, the helper under its virtual account too
        for name, konto in (("wb-halter", ""), ("wb-plattform", "LocalSystem"), ("wb-helfer", "NT SERVICE\\wb-helfer")):
            with self.subTest(dienst=name, konto=konto):
                t = msi_tabellen(self.bau)
                [r for r in t["ServiceInstall"] if r["Name"] == name][0]["StartName"] = konto
                self.assertIn("msi_dienst_konto", self.tor(t))
        # without the helper in the tree its rows are foreign, and the tables without them are green
        ohne = tuple(z for z in MSI_ZIELE if z != "lib/wb-helfer.exe")
        self.assertEqual(self.tor(msi_tabellen(self.bau, ohne), ziele=ohne), [])
        self.assertIn("msi_dienst", self.tor(msi_tabellen(self.bau), ziele=ohne))

    def test_tor_positive_lists_of_part_b3(self):
        """Each positive list of part B3 is green on exactly its rows and red (fail closed) on every other row."""
        def mit(aendern):
            t = msi_tabellen(self.bau)
            aendern(t)
            return t

        def dienst(name, **neu):
            def aendern(t):
                [r for r in t["ServiceInstall"] if r["Name"] == name][0].update(neu)
            return aendern

        def steuerung(name=None, **neu):
            def aendern(t):
                [s for s in t["ServiceControl"] if name in (None, s["Name"])][0].update(neu)
            return aendern

        def aktion(name="WbEinrichten", **neu):
            def aendern(t):
                [c for c in t["CustomAction"] if c["Action"] == name][0].update(neu)
            return aendern

        def folge(aktion_name, **neu):
            def aendern(t):
                [s for s in t["InstallExecuteSequence"] if s["Action"] == aktion_name][0].update(neu)
            return aendern

        def registry(teil, **neu):
            def aendern(t):
                [r for r in t["Registry"] if teil in r["Key"]][0].update(neu)
            return aendern

        def meldungsdatei(quelle, wert):
            def aendern(t):
                [r for r in t["Registry"] if r["Name"] == "EventMessageFile" and r["Key"].endswith("\\" + quelle)][0].update(Value=wert)
            return aendern

        def registry_32bit(t):
            k = [r for r in t["Registry"] if "LocalDumps" in r["Key"]][0]["Component_"]
            [c for c in t["Component"] if c["Component"] == k][0]["Attributes"] = "4"

        faelle = {
            # services
            "konto": (dienst("wb-halter", StartName="LocalSystem"), "msi_dienst_konto"),
            # LocalSystem only for the admin helper (contract windows-einschluss, "Admin-Helfer (`helfer`)")
            "konto halter leer": (dienst("wb-halter", StartName=""), "msi_dienst_konto"),
            "konto plattform system": (dienst("wb-plattform", StartName="NT AUTHORITY\\SYSTEM"), "msi_dienst_konto"),
            "konto plattform punkt": (dienst("wb-plattform", StartName=".\\LocalSystem"), "msi_dienst_konto"),
            "konto helfer virtuell": (dienst("wb-helfer", StartName="NT SERVICE\\wb-helfer"), "msi_dienst_konto"),
            "konto helfer geschrieben": (dienst("wb-helfer", StartName="LocalSystem"), "msi_dienst_konto"),
            "konto helfer netzwerk": (dienst("wb-helfer", StartName="NT AUTHORITY\\NetworkService"), "msi_dienst_konto"),
            "konto fremd leer": (lambda t: t["ServiceInstall"].append(dict(t["ServiceInstall"][0], ServiceInstall="S_X", Name="wb-x",
                                                                           DisplayName="wb-x", StartName="")), "msi_dienst_konto"),
            "helfer kennwort": (dienst("wb-helfer", Password="x"), "msi_dienst"),
            "helfer start": (dienst("wb-helfer", StartType="3"), "msi_dienst"),
            "helfer abhaengigkeit": (dienst("wb-helfer", Dependencies="wb-plattform[~]"), "msi_dienst"),
            "helfer fehlt": (lambda t: t.__setitem__("ServiceInstall", [r for r in t["ServiceInstall"] if r["Name"] != "wb-helfer"]),
                             "msi_dienst"),
            "helfer ohne start": (steuerung("wb-helfer", Event="162"), "msi_dienst"),
            "helfer steuerung fehlt": (lambda t: t.__setitem__("ServiceControl", [s for s in t["ServiceControl"]
                                                                                 if s["Name"] != "wb-helfer"]), "msi_dienst"),
            "konto netzwerk": (dienst("wb-plattform", StartName="NT AUTHORITY\\NetworkService"), "msi_dienst"),
            "kennwort": (dienst("wb-halter", Password="x"), "msi_dienst"),
            "start": (dienst("wb-halter", StartType="3"), "msi_dienst"),
            "start plattform": (dienst("wb-plattform", StartType="3"), "msi_dienst"),
            "typ geteilt": (dienst("wb-halter", ServiceType="32"), "msi_dienst"),
            "nicht vital": (dienst("wb-halter", ErrorControl="1"), "msi_dienst"),
            "argumente": (dienst("wb-halter", Arguments="--x"), "msi_dienst"),
            "abhaengigkeit": (dienst("wb-halter", Dependencies="wb-plattform[~]"), "msi_dienst"),
            "andere komponente": (dienst("wb-halter", Component_=self.bau.msi_id("komponente", "bin/wb.exe")), "msi_dienst"),
            "dienst fehlt": (lambda t: t["ServiceInstall"].pop(), "msi_dienst"),
            "dienst fremd": (lambda t: t["ServiceInstall"].append(dict(t["ServiceInstall"][0], ServiceInstall="S_X", Name="wb-x",
                                                                       DisplayName="wb-x", StartName="NT SERVICE\\wb-x")), "msi_dienst"),
            "dienst doppelt": (lambda t: t["ServiceInstall"].append(dict(t["ServiceInstall"][0], ServiceInstall="S_X")), "msi_dienst"),
            "steuerung ereignis": (steuerung(Event="1"), "msi_dienst"),
            "steuerung ohne warten": (steuerung(Wait="0"), "msi_dienst"),
            "steuerung fehlt": (lambda t: t["ServiceControl"].pop(), "msi_dienst"),
            # the MSI starts both services on install; a holder without start is red as the platform service is
            # (alt: "halter mit start", Event 163 red, while the holder had no service frame)
            "halter ohne start": (steuerung("wb-halter", Event="162"), "msi_dienst"),
            "halter nur start": (steuerung("wb-halter", Event="1"), "msi_dienst"),
            "plattform ohne start": (steuerung("wb-plattform", Event="162"), "msi_dienst"),
            "rahmen per tabelle": (lambda t: t.__setitem__("MsiServiceConfig", [{"MsiServiceConfig": "C", "Name": "wb-halter", "Event": "1",
                                                                                 "ConfigType": "6", "Argument": "SeImpersonatePrivilege",
                                                                                 "Component_": "K"}]), "msi_dienst"),
            "wiederanlauf per tabelle": (lambda t: t.__setitem__("MsiServiceConfigFailureActions", [
                {"MsiServiceConfigFailureActions": "F", "Name": "wb-halter", "Event": "1", "ResetPeriod": "86400", "RebootMessage": "",
                 "Command": "", "Actions": "1[~]1[~]1[~]0", "DelayActions": "5000[~]5000[~]5000[~]0", "Component_": "K"}]), "msi_dienst"),
            # custom action and its place
            "aktion typ sofort": (aktion(Type="18"), "msi_custom_action"),
            "aktion als person": (aktion(Type="1042"), "msi_custom_action"),
            "aktion ohne pruefung": (aktion(Type=str(3090 + 64)), "msi_custom_action"),
            "aktion andere datei": (aktion(Source=self.bau.msi_id("datei", "bin/wb.exe")), "msi_custom_action"),
            "aktion anderes argument": (aktion(Target="--einrichten --x"), "msi_custom_action"),
            "aktion fehlt": (lambda t: t.__setitem__("CustomAction", [c for c in t["CustomAction"] if c["Action"] != "WbEinrichten"]),
                             "msi_custom_action"),
            "aktion bibliothek": (lambda t: t["CustomAction"].append({"Action": "Eigen", "Type": "1", "Source": "B", "Target": "f"}),
                                  "msi_custom_action"),
            "aktion vor den diensten": (folge("WbEinrichten", Sequence="5700"), "msi_custom_action"),
            "aktion nach dem start": (folge("WbEinrichten", Sequence="5950"), "msi_custom_action"),
            "aktion beim entfernen": (folge("WbEinrichten", Condition=""), "msi_custom_action"),
            "aktion alte bedingung": (folge("WbEinrichten", Condition="NOT REMOVE~=\"ALL\""), "msi_custom_action"),
            "aktion nicht in der folge": (lambda t: t.__setitem__("InstallExecuteSequence", [s for s in t["InstallExecuteSequence"]
                                                                                            if s["Action"] != "WbEinrichten"]),
                                          "msi_custom_action"),
            # the action of the first installation (--erst): argument, type, its condition, its place
            "erst anderes argument": (aktion("WbEinrichtenErst", Target="--einrichten"), "msi_custom_action"),
            "erst als person": (aktion("WbEinrichtenErst", Type="1042"), "msi_custom_action"),
            "erst andere datei": (aktion("WbEinrichtenErst", Source=self.bau.msi_id("datei", "bin/wb.exe")), "msi_custom_action"),
            "erst fehlt": (lambda t: t.__setitem__("CustomAction", [c for c in t["CustomAction"] if c["Action"] != "WbEinrichtenErst"]),
                           "msi_custom_action"),
            "erst doppelt": (lambda t: t["CustomAction"].append(dict([c for c in t["CustomAction"] if c["Action"] == "WbEinrichtenErst"][0],
                                                                     Action="WbEinrichtenErst2")), "msi_custom_action"),
            "erst beim upgrade": (folge("WbEinrichtenErst", Condition="NOT Installed"), "msi_custom_action"),
            "erst immer": (folge("WbEinrichtenErst", Condition=""), "msi_custom_action"),
            "erst vor den diensten": (folge("WbEinrichtenErst", Sequence="5700"), "msi_custom_action"),
            "erst nach dem start": (folge("WbEinrichtenErst", Sequence="5950"), "msi_custom_action"),
            "erst nach der einfachen": (folge("WbEinrichtenErst", Sequence="5805"), "msi_custom_action"),
            "erst zweimal in der folge": (lambda t: t["InstallExecuteSequence"].append(
                dict([s for s in t["InstallExecuteSequence"] if s["Action"] == "WbEinrichtenErst"][0], Sequence="5850")), "msi_custom_action"),
            "erst nicht in der folge": (lambda t: t.__setitem__("InstallExecuteSequence", [s for s in t["InstallExecuteSequence"]
                                                                                          if s["Action"] != "WbEinrichtenErst"]),
                                        "msi_custom_action"),
            # part B4: the rollback and the commit action of --erst: type, place, condition, order
            "zurueck als deferred": (aktion("WbEinrichtenErstZurueck", Type="3090"), "msi_custom_action"),
            "zurueck mit pruefung": (aktion("WbEinrichtenErstZurueck", Type=str(3410 - 64)), "msi_custom_action"),
            "zurueck als person": (aktion("WbEinrichtenErstZurueck", Type=str(3410 - 0x800)), "msi_custom_action"),
            "zurueck als commit": (aktion("WbEinrichtenErstZurueck", Type="3666"), "msi_custom_action"),
            "zurueck anderes argument": (aktion("WbEinrichtenErstZurueck", Target="--entfernen"), "msi_custom_action"),
            "zurueck andere datei": (aktion("WbEinrichtenErstZurueck", Source=self.bau.msi_id("datei", "bin/wb.exe")),
                                     "msi_custom_action"),
            "zurueck fehlt": (lambda t: t.__setitem__("CustomAction", [c for c in t["CustomAction"]
                                                                       if c["Action"] != "WbEinrichtenErstZurueck"]), "msi_custom_action"),
            "zurueck beim upgrade": (folge("WbEinrichtenErstZurueck", Condition="NOT Installed"), "msi_custom_action"),
            "zurueck immer": (folge("WbEinrichtenErstZurueck", Condition=""), "msi_custom_action"),
            "zurueck bei der einfachen": (folge("WbEinrichtenErstZurueck", Condition="NOT REMOVE~=\"ALL\" AND (Installed OR WIX_UPGRADE_DETECTED)"),
                                          "msi_custom_action"),
            "zurueck nach erst": (folge("WbEinrichtenErstZurueck", Sequence="5802"), "msi_custom_action"),
            "zurueck vor den diensten": (folge("WbEinrichtenErstZurueck", Sequence="5700"), "msi_custom_action"),
            "zurueck nicht in der folge": (lambda t: t.__setitem__("InstallExecuteSequence", [s for s in t["InstallExecuteSequence"]
                                                                                             if s["Action"] != "WbEinrichtenErstZurueck"]),
                                           "msi_custom_action"),
            "fertig als deferred": (aktion("WbEinrichtenErstFertig", Type="3090"), "msi_custom_action"),
            "fertig als rollback": (aktion("WbEinrichtenErstFertig", Type="3410"), "msi_custom_action"),
            "fertig anderes argument": (aktion("WbEinrichtenErstFertig", Target="--einrichten --erst"), "msi_custom_action"),
            "fertig fehlt": (lambda t: t.__setitem__("CustomAction", [c for c in t["CustomAction"]
                                                                      if c["Action"] != "WbEinrichtenErstFertig"]), "msi_custom_action"),
            "fertig beim upgrade": (folge("WbEinrichtenErstFertig", Condition="NOT Installed"), "msi_custom_action"),
            "fertig vor erst": (folge("WbEinrichtenErstFertig", Sequence="5800"), "msi_custom_action"),
            "fertig nach der einfachen": (folge("WbEinrichtenErstFertig", Sequence="5805"), "msi_custom_action"),
            # the raise of the readers: rollback and commit action around --einrichten, type, argument, condition and place
            "leser zurueck fehlt": (lambda t: t.__setitem__("CustomAction", [c for c in t["CustomAction"]
                                                                          if c["Action"] != "WbEinrichtenZurueck"]), "msi_custom_action"),
            "leser zurueck nicht in der folge": (lambda t: t.__setitem__("InstallExecuteSequence", [s for s in t["InstallExecuteSequence"]
                                                                                                   if s["Action"] != "WbEinrichtenZurueck"]),
                                                  "msi_custom_action"),
            "leser zurueck als deferred": (aktion("WbEinrichtenZurueck", Type="3090"), "msi_custom_action"),
            "leser zurueck mit pruefung": (aktion("WbEinrichtenZurueck", Type=str(3410 - 64)), "msi_custom_action"),
            "leser zurueck anderes argument": (aktion("WbEinrichtenZurueck", Target="--entfernen"), "msi_custom_action"),
            "leser zurueck bei erst": (folge("WbEinrichtenZurueck", Condition="NOT Installed AND NOT WIX_UPGRADE_DETECTED"),
                                       "msi_custom_action"),
            "leser zurueck immer": (folge("WbEinrichtenZurueck", Condition=""), "msi_custom_action"),
            "leser zurueck nach der einfachen": (folge("WbEinrichtenZurueck", Sequence="5807"), "msi_custom_action"),
            "leser zurueck vor erst fertig": (folge("WbEinrichtenZurueck", Sequence="5802"), "msi_custom_action"),
            "leser fertig fehlt": (lambda t: t.__setitem__("CustomAction", [c for c in t["CustomAction"]
                                                                         if c["Action"] != "WbEinrichtenFertig"]), "msi_custom_action"),
            "leser fertig nicht in der folge": (lambda t: t.__setitem__("InstallExecuteSequence", [s for s in t["InstallExecuteSequence"]
                                                                                                  if s["Action"] != "WbEinrichtenFertig"]),
                                                 "msi_custom_action"),
            "leser fertig als rollback": (aktion("WbEinrichtenFertig", Type="3410"), "msi_custom_action"),
            "leser fertig als deferred": (aktion("WbEinrichtenFertig", Type="3090"), "msi_custom_action"),
            "leser fertig anderes argument": (aktion("WbEinrichtenFertig", Target="--einrichten --erst"), "msi_custom_action"),
            "leser fertig bei erst": (folge("WbEinrichtenFertig", Condition="NOT Installed AND NOT WIX_UPGRADE_DETECTED"),
                                      "msi_custom_action"),
            "leser fertig vor der einfachen": (folge("WbEinrichtenFertig", Sequence="5804"), "msi_custom_action"),
            "leser fertig nach dem start": (folge("WbEinrichtenFertig", Sequence="5950"), "msi_custom_action"),
            # OPEN 42 (b): the two rows of the removal: type, argument, condition, place between StopServices and DeleteServices
            "entfernen mit pruefung": (aktion("WbEntfernen", Type="3090"), "msi_custom_action"),
            "entfernen als person": (aktion("WbEntfernen", Type=str(3154 - 0x800)), "msi_custom_action"),
            "entfernen sofort": (aktion("WbEntfernen", Type=str(18 + 0x40)), "msi_custom_action"),
            "entfernen als rollback": (aktion("WbEntfernen", Type="3410"), "msi_custom_action"),
            "entfernen anderes argument": (aktion("WbEntfernen", Target="--entfernen --alles"), "msi_custom_action"),
            "entfernen andere datei": (aktion("WbEntfernen", Source=self.bau.msi_id("datei", "bin/wb.exe")), "msi_custom_action"),
            "entfernen fehlt": (lambda t: t.__setitem__("CustomAction", [c for c in t["CustomAction"] if c["Action"] != "WbEntfernen"]),
                                "msi_custom_action"),
            "entfernen beim upgrade": (folge("WbEntfernen", Condition="REMOVE~=\"ALL\" AND PURGE<>\"1\""), "msi_custom_action"),
            "entfernen immer": (folge("WbEntfernen", Condition=""), "msi_custom_action"),
            "entfernen auch mit purge": (folge("WbEntfernen", Condition="REMOVE~=\"ALL\" AND NOT UPGRADINGPRODUCTCODE"),
                                         "msi_custom_action"),
            "entfernen vor dem stopp": (folge("WbEntfernen", Sequence="1850"), "msi_custom_action"),
            "entfernen nach dem loeschen der dienste": (folge("WbEntfernen", Sequence="2001"), "msi_custom_action"),
            "entfernen nach den dateien": (folge("WbEntfernen", Sequence="3600"), "msi_custom_action"),
            "entfernen nicht in der folge": (lambda t: t.__setitem__("InstallExecuteSequence", [s for s in t["InstallExecuteSequence"]
                                                                                               if s["Action"] != "WbEntfernen"]),
                                             "msi_custom_action"),
            "alles mit pruefung": (aktion("WbEntfernenAlles", Type="3090"), "msi_custom_action"),
            "alles als person": (aktion("WbEntfernenAlles", Type=str(3154 - 0x800)), "msi_custom_action"),
            "alles anderes argument": (aktion("WbEntfernenAlles", Target="--entfernen"), "msi_custom_action"),
            "alles fehlt": (lambda t: t.__setitem__("CustomAction", [c for c in t["CustomAction"]
                                                                     if c["Action"] != "WbEntfernenAlles"]), "msi_custom_action"),
            "alles ohne purge": (folge("WbEntfernenAlles", Condition="REMOVE~=\"ALL\" AND NOT UPGRADINGPRODUCTCODE"),
                                 "msi_custom_action"),
            "alles beim upgrade": (folge("WbEntfernenAlles", Condition="REMOVE~=\"ALL\" AND PURGE=\"1\""), "msi_custom_action"),
            "alles mit purge irgendwas": (folge("WbEntfernenAlles", Condition="REMOVE~=\"ALL\" AND NOT UPGRADINGPRODUCTCODE AND PURGE"),
                                          "msi_custom_action"),
            "alles vor der einfachen": (folge("WbEntfernenAlles", Sequence="1900"), "msi_custom_action"),
            "alles nach dem loeschen der dienste": (folge("WbEntfernenAlles", Sequence="2050"), "msi_custom_action"),
            "alles zweimal in der folge": (lambda t: t["InstallExecuteSequence"].append(
                dict([s for s in t["InstallExecuteSequence"] if s["Action"] == "WbEntfernenAlles"][0], Sequence="1903")), "msi_custom_action"),
            "binary": (lambda t: t.__setitem__("Binary", [{"Name": "WbEinrichten"}]), "msi_wix_binary"),
            # the program of the product folder (decision of the orchestrator, 05.12.2026): exactly one row WbOrdner in Binary, its three
            # type-2 rows as SYSTEM with their arguments, each once in its place with the condition of a first installation
            "ordner ohne binary": (lambda t: t.__setitem__("Binary", []), "msi_ordner_aktion"),
            "ordner binary doppelt": (lambda t: t["Binary"].append({"Name": "WbOrdner"}), "msi_ordner_aktion"),
            "ordner als datei": (aktion("WbOrdnerAnlegen", Type="3090", Source=self.bau.msi_id("datei", "bin/wb-plattform.exe")),
                                 "msi_custom_action"),
            "ordner als person": (aktion("WbOrdnerAnlegen", Type=str(3074 - 0x800)), "msi_custom_action"),
            "ordner ohne pruefung": (aktion("WbOrdnerPruefen", Type=str(3074 + 0x40)), "msi_custom_action"),
            "ordner zurueck geprueft": (aktion("WbOrdnerAnlegenZurueck", Type=str(3394 - 0x40)), "msi_custom_action"),
            "ordner anderes argument": (aktion("WbOrdnerAnlegen", Target="--anlegen [INSTALLFOLDER]"), "msi_custom_action"),
            "ordner pruefen fehlt": (lambda t: t.__setitem__("CustomAction", [c for c in t["CustomAction"]
                                                                              if c["Action"] != "WbOrdnerPruefen"]), "msi_custom_action"),
            "ordner anlegen nach createfolders": (folge("WbOrdnerAnlegen", Sequence="3701"), "msi_ordner_aktion"),
            # the rollback before --anlegen would run after a failed --anlegen and could remove a folder --anlegen did not make
            "ordner zurueck vor anlegen": (folge("WbOrdnerAnlegenZurueck", Sequence="3697"), "msi_ordner_aktion"),
            "ordner anlegen vor installinitialize": (folge("WbOrdnerAnlegen", Sequence="1499"), "msi_ordner_aktion"),
            "ordner pruefen vor installfiles": (folge("WbOrdnerPruefen", Sequence="3999"), "msi_ordner_aktion"),
            "ordner pruefen nach dem ende": (folge("WbOrdnerPruefen", Sequence="6700"), "msi_ordner_aktion"),
            "ordner anlegen beim upgrade": (folge("WbOrdnerAnlegen", Condition="NOT Installed"), "msi_ordner_aktion"),
            "ordner pruefen immer": (folge("WbOrdnerPruefen", Condition=""), "msi_ordner_aktion"),
            "ordner pruefen fehlt in der folge": (lambda t: t.__setitem__("InstallExecuteSequence", [
                s for s in t["InstallExecuteSequence"] if s["Action"] != "WbOrdnerPruefen"]), "msi_ordner_aktion"),
            "ordner pruefen zweimal": (lambda t: t["InstallExecuteSequence"].append(
                dict([s for s in t["InstallExecuteSequence"] if s["Action"] == "WbOrdnerPruefen"][0], Sequence="4003")), "msi_ordner_aktion"),
            # --angleichen (decision of the orchestrator, 08.12.2026): its row with the sha256 of the staged manifest, once, between
            # InstallFiles and --pruefen, only at an upgrade
            "angleichen fehlt": (lambda t: t.__setitem__("CustomAction", [c for c in t["CustomAction"]
                                                                          if c["Action"] != "WbOrdnerAngleichen"]), "msi_custom_action"),
            "angleichen anderer hash": (aktion("WbOrdnerAngleichen", Target="--angleichen \"[INSTALLFOLDER]\\\" " + "f" * 64),
                                        "msi_custom_action"),
            "angleichen ohne hash": (aktion("WbOrdnerAngleichen", Target="--angleichen \"[INSTALLFOLDER]\\\""), "msi_custom_action"),
            "angleichen grosse ziffern": (aktion("WbOrdnerAngleichen", Target="--angleichen \"[INSTALLFOLDER]\\\" " + MSI_MANIFEST_SHA.upper()),
                                          "msi_custom_action"),
            "angleichen ungeprueft": (aktion("WbOrdnerAngleichen", Type=str(3074 + 0x40)), "msi_custom_action"),
            "angleichen vor installfiles": (folge("WbOrdnerAngleichen", Sequence="3999"), "msi_ordner_aktion"),
            "angleichen nach pruefen": (folge("WbOrdnerAngleichen", Sequence="4002"), "msi_ordner_aktion"),
            "angleichen bei der erstinstallation": (folge("WbOrdnerAngleichen", Condition="NOT Installed AND NOT WIX_UPGRADE_DETECTED"),
                                                    "msi_ordner_aktion"),
            "angleichen bei der reparatur": (folge("WbOrdnerAngleichen", Condition="Installed"), "msi_ordner_aktion"),
            "angleichen immer": (folge("WbOrdnerAngleichen", Condition=""), "msi_ordner_aktion"),
            "angleichen fehlt in der folge": (lambda t: t.__setitem__("InstallExecuteSequence", [
                s for s in t["InstallExecuteSequence"] if s["Action"] != "WbOrdnerAngleichen"]), "msi_ordner_aktion"),
            "pruefen beim upgrade": (folge("WbOrdnerPruefen", Condition="NOT Installed AND WIX_UPGRADE_DETECTED"), "msi_ordner_aktion"),
            "anderer ersatzweg": (lambda t: t["Property"].append({"Property": "REINSTALLMODE", "Value": "emus"}), "msi_ersatzweg"),
            # registry
            "dumpcount eins": (registry("LocalDumps\\wb-halter.exe", Value="#1"), "msi_localdumps"),
            "dumps anderer schluessel": (registry("LocalDumps\\wb-halter.exe", Key="SOFTWARE\\Microsoft\\Windows\\Windows Error Reporting\\"
                                                                                  "LocalDumps\\werkbank-halter.exe"), "msi_localdumps"),
            "dumps hkcu": (registry("LocalDumps\\copilot.exe", Root="1"), "msi_localdumps"),
            "dumps fehlt": (lambda t: t.__setitem__("Registry", [r for r in t["Registry"] if "copilot" not in r["Key"]]), "msi_localdumps"),
            "dumps 32 bit": (registry_32bit, "msi_registry"),
            "quelle fehlt": (lambda t: t.__setitem__("Registry", [r for r in t["Registry"] if "Application\\wb-plattform" not in r["Key"]]),
                             "msi_ereignisquelle"),
            "quelle anderes protokoll": (registry("Application\\wb-halter", Key="SYSTEM\\CurrentControlSet\\Services\\EventLog\\System\\"
                                                                                "wb-halter"), "msi_ereignisquelle"),
            # (OPEN 41) EventMessageFile only with the fixed message file of the system: a program of the package, another path, the
            # 32-bit framework, REG_SZ, missing or twice is red (alt: every EventMessageFile red, decision of the orchestrator,
            # 04.12.2026)
            "meldungsdatei eigenes programm": (meldungsdatei("wb-halter", "#%[#" + self.bau.msi_id("datei", "lib/wb-halter.exe") + "]"),
                                               "msi_registry"),
            "meldungsdatei plattform programm": (meldungsdatei("wb-plattform", "#%[#" + self.bau.msi_id("datei", "bin/wb-plattform.exe")
                                                               + "]"), "msi_registry"),
            "meldungsdatei anderer pfad": (meldungsdatei("wb-plattform", "#%%SystemRoot%\\System32\\netmsg.dll"), "msi_registry"),
            "meldungsdatei 32 bit": (meldungsdatei("wb-halter", "#%%SystemRoot%\\Microsoft.NET\\Framework\\v4.0.30319\\"
                                                                "EventLogMessages.dll"), "msi_registry"),
            "meldungsdatei fester pfad": (meldungsdatei("wb-halter", "#%C:\\Windows\\Microsoft.NET\\Framework64\\v4.0.30319\\"
                                                                     "EventLogMessages.dll"), "msi_registry"),
            "meldungsdatei als zeichenkette": (meldungsdatei("wb-plattform", MSI_MELDUNGSDATEI), "msi_registry"),
            "meldungsdatei fehlt": (lambda t: t.__setitem__("Registry", [r for r in t["Registry"] if r["Name"] != "EventMessageFile"
                                                                          or "wb-halter" not in r["Key"]]), "msi_ereignisquelle"),
            "meldungsdatei doppelt": (lambda t: t["Registry"].append(dict([r for r in t["Registry"] if r["Name"] == "EventMessageFile"][0],
                                                                          Registry="R_X")), "msi_ereignisquelle"),
            # U1: the removal of the old product early (default of WiX), missing, or after InstallFinalize
            "upgrade frueh": (folge("RemoveExistingProducts", Sequence="1401"), "msi_upgrade_folge"),
            "upgrade fehlt": (lambda t: t.__setitem__("InstallExecuteSequence", [s for s in t["InstallExecuteSequence"]
                                                                                 if s["Action"] != "RemoveExistingProducts"]),
                              "msi_upgrade_folge"),
            "upgrade nach dem ende": (folge("RemoveExistingProducts", Sequence="6700"), "msi_upgrade_folge"),
            "fremder wert": (lambda t: t["Registry"].append(dict(t["Registry"][0], Registry="R_X", Name="DumpType", Value="#2")),
                             "msi_registry"),
            "wert doppelt": (lambda t: t["Registry"].append(dict(t["Registry"][0], Registry="R_X")), "msi_localdumps"),
            "registry fehlt": (lambda t: t.pop("Registry"), "msi_form"),
            # the empty product folder at the uninstall (Entscheid des Orchestrators, 16.12.2026): missing, at the install, a file
            # name, another folder, another component or twice is red
            "ordner entfernen fehlt": (lambda t: t.__setitem__("RemoveFile", []), "msi_ordner_entfernen"),
            "ordner entfernen bei installation": (lambda t: t["RemoveFile"][0].update(InstallMode="1"), "msi_ordner_entfernen"),
            "ordner entfernen immer": (lambda t: t["RemoveFile"][0].update(InstallMode="3"), "msi_ordner_entfernen"),
            "ordner entfernen mit dateien": (lambda t: t["RemoveFile"][0].update(FileName="*.*"), "msi_ordner_entfernen"),
            "ordner entfernen anderer ordner": (lambda t: t["RemoveFile"][0].update(DirProperty="ProgramFiles64Folder"), "msi_ordner_entfernen"),
            "ordner entfernen andere komponente": (lambda t: t["RemoveFile"][0].update(Component_=self.bau.msi_id("komponente", "bin/wb.exe")),
                                                     "msi_ordner_entfernen"),
            "ordner entfernen doppelt": (lambda t: t["RemoveFile"].append(dict(t["RemoveFile"][0], FileKey="F_X")), "msi_ordner_entfernen"),
            # the start of the core service at the logon (DI-L11): the value below HKLM, the program of the product folder, the one
            # argument; HKCU, another program, another argument, missing or twice is red
            # the version of the package: below HKLM\SOFTWARE\agent-workbench, [ProductVersion]; missing, HKCU, a fixed version, another
            # key or twice is red
            "version fehlt": (lambda t: t.__setitem__("Registry", [r for r in t["Registry"] if r["Name"] != "Version"]), "msi_version"),
            "version hkcu": (registry("SOFTWARE\\agent-workbench", Root="1"), "msi_version"),
            "version fest": (registry("SOFTWARE\\agent-workbench", Value="0.1.0"), "msi_version"),
            "version anderer schluessel": (registry("SOFTWARE\\agent-workbench", Key="SOFTWARE\\WOW6432Node\\agent-workbench"), "msi_version"),
            "version doppelt": (lambda t: t["Registry"].append(dict([r for r in t["Registry"] if r["Name"] == "Version"][0], Registry="R_X")),
                                "msi_version"),
            "anmeldung fehlt": (lambda t: t.__setitem__("Registry", [r for r in t["Registry"] if "CurrentVersion\\Run" not in r["Key"]]),
                                "msi_anmeldung"),
            "anmeldung hkcu": (registry("CurrentVersion\\Run", Root="1"), "msi_anmeldung"),
            "anmeldung runonce": (registry("CurrentVersion\\Run", Key="SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\RunOnce"), "msi_anmeldung"),
            "anmeldung fremdes programm": (registry("CurrentVersion\\Run", Value="\"C:\\Users\\beispiel\\wb-dienst.exe\" --startdatei-der-person"),
                                           "msi_anmeldung"),
            "anmeldung ohne argument": (registry("CurrentVersion\\Run", Value="\"[#" + self.bau.msi_id("datei", "bin/wb-dienst.exe") + "]\""),
                                        "msi_anmeldung"),
            "anmeldung doppelt": (lambda t: t["Registry"].append(dict([r for r in t["Registry"] if "CurrentVersion\\Run" in r["Key"]][0],
                                                                       Registry="R_X")), "msi_anmeldung"),
            "folge fehlt": (lambda t: t.pop("InstallExecuteSequence"), "msi_form"),
        }
        for name, (aendern, code) in faelle.items():
            with self.subTest(fall=name):
                self.assertIn(code, self.tor(mit(aendern)))
        # counter-checks: the rows of the build are green, also without the platform service (no custom action then) and with
        # other keys of localdumps.txt in the list and the table alike
        self.assertEqual(self.tor(msi_tabellen(self.bau)), [])
        # a text without the table RemoveFile (written as `#fehlt<TAB>RemoveFile`) is red: the empty product folder would stay
        t = msi_tabellen(self.bau)
        t.pop("RemoveFile")
        self.assertIn("#fehlt\tRemoveFile", msi_text(t))
        self.assertIn("msi_ordner_entfernen", self.tor(t))
        ohne = tuple(z for z in MSI_ZIELE if z != "bin/wb-plattform.exe")
        self.assertEqual(self.tor(msi_tabellen(self.bau, ohne), ziele=ohne), [])
        self.assertIn("msi_custom_action", self.tor(msi_tabellen(self.bau), ziele=ohne))
        # the rows of Registry do not depend on the targets: without the platform service only the custom actions are foreign
        self.assertNotIn("msi_registry", self.tor(msi_tabellen(self.bau), ziele=ohne))
        ohne_halter = tuple(z for z in MSI_ZIELE if z != "lib/wb-halter.exe")
        self.assertEqual(self.tor(msi_tabellen(self.bau, ohne_halter), ziele=ohne_halter), [])
        # without the platform service a leftover row of --erst in the sequence is red as well
        t = msi_tabellen(self.bau, ohne)
        t["InstallExecuteSequence"].append({"Action": "WbEinrichtenErst", "Condition": "NOT Installed AND NOT WIX_UPGRADE_DETECTED",
                                            "Sequence": "5801"})
        self.assertEqual(self.tor(t, ziele=ohne), ["msi_custom_action"])
        t = msi_tabellen(self.bau, localdumps=("copilot.exe",))
        self.assertEqual([c for c, _ in self.bau.msi_tabellen_pruefen(msi_text(t), MSI_ZIELE, "0.1.0", "14.44.35211", ("copilot.exe",),
                                                                MSI_MANIFEST_SHA)], [])
        self.assertIn("msi_localdumps", self.tor(t))
        self.assertIn("msi_registry", [c for c, _ in self.bau.msi_tabellen_pruefen(msi_text(msi_tabellen(self.bau)), MSI_ZIELE, "0.1.0",
                                                                                   "14.44.35211", ("copilot.exe",),
                                                                                   MSI_MANIFEST_SHA)])

    def test_wxs_guids_are_stable_and_derived_from_the_path(self):
        import uuid
        t1, _ = self.wxs()
        t2, _ = self.wxs()
        self.assertEqual(t1, t2)
        g = self.bau.msi_guid("komponente", "bin/wb-dienst.exe")
        self.assertEqual(g, "{" + str(uuid.uuid5(uuid.NAMESPACE_URL, "urn:agent-workbench:msi:komponente:bin/wb-dienst.exe")).upper() + "}")
        self.assertIn(g, t1)
        weniger = [(z, a) for z, a in sorted(self.arten.items()) if z != "bin/wb.exe"]
        t3, _ = self.wxs(weniger)
        self.assertIn(g, t3)
        self.assertNotEqual(self.bau.msi_guid("komponente", "bin/a.exe"), self.bau.msi_guid("komponente", "bin/b.exe"))
        self.assertEqual(self.bau.msi_guid("upgrade", "windows-x64"), self.bau.msi_guid("upgrade", "windows-x64"))
        self.assertNotEqual(self.bau.msi_guid("produkt", "0.1.0"), self.bau.msi_guid("produkt", "0.1.1"))

    def test_wxs_refuses_wix_files_doubles_and_bad_targets(self):
        for ziel, code in (("bin/wix.exe", "wxs_wix_datei"), ("wix/core.dll", "wxs_wix_datei"), ("lib/wixtoolset.core.dll", "wxs_wix_datei"),
                           ("lib/util.wixext.dll", "wxs_wix_datei"), ("bin/mergemod.dll", "wxs_wix_datei"), ("bin/wixnative.exe", "wxs_wix_datei"),
                           ("manifest.json", "wxs_doppelt"), ("BIN/NEU.EXE", "wxs_pfad"), ("bin/../x.exe", "wxs_pfad")):
            with self.subTest(ziel=ziel), self.assertRaises(ValueError) as e:
                self.bau.wxs_text("0.1.0", sorted(self.arten.items()) + [(ziel, "programm")], [], manifest_sha256=MSI_MANIFEST_SHA)
            self.assertEqual(e.exception.args[0][0], code)
        with self.assertRaises(ValueError) as e:
            self.bau.wxs_text("0.1.0", [("bin/a.exe", "programm"), ("bin/A.exe", "programm")], [], manifest_sha256=MSI_MANIFEST_SHA)
        self.assertIn(e.exception.args[0][0], ("wxs_doppelt", "wxs_pfad"))
        with self.assertRaises(ValueError) as e:
            self.bau.wxs_text("0.1", sorted(self.arten.items()), [], manifest_sha256=MSI_MANIFEST_SHA)
        self.assertEqual(e.exception.args[0][0], "wxs_version")

    def test_wxs_and_msi_stop_when_a_service_of_dienste_has_no_service_install(self):
        # the tree without bin/modellweg.exe: wxs_text writes no ServiceInstall for wb-modellweg, the MSI ended with 1603 at the
        # installation; the commands wxs and msi stop in the build (fail closed), before WiX
        self.assertEqual(self.bau.wxs_dienste_fehlend(self.wxs()[0]), ["wb-modellweg"])
        aus = os.path.join(self.ordner, "ohne.wxs")
        r = self.lauf("wxs", "--rust", RUST, "--stufe", self.stufe, "--version", "0.1.0", "--aus", aus)
        self.assertEqual(r.returncode, 65, r.stderr)
        self.assertTrue(r.stderr.startswith("paket.wxs_dienst_fehlt:"), r.stderr)
        self.assertIn("wb-modellweg", r.stderr)
        self.assertFalse(os.path.exists(aus))
        self.arten["bin/modellweg.exe"] = "dienst"
        text = self.wxs()[0]
        self.assertEqual(self.bau.wxs_dienste_fehlend(text), [])
        # each service exactly once: a second or a missing element is found in the text itself
        zeile = [z for z in text.split("\n") if "<ServiceInstall " in z and 'Name="wb-halter"' in z][0]
        self.assertEqual(self.bau.wxs_dienste_fehlend(text.replace(zeile, zeile.replace('Name="wb-halter"', 'Name="wb-x"'))), ["wb-halter"])
        self.assertEqual(self.bau.wxs_dienste_fehlend(text.replace(zeile, zeile + "\n" + zeile.replace("Id=\"", "Id=\"z"))), ["wb-halter"])
        # msi: the same stop before WiX; the tree of the stand-in is written without the service
        alt = self.bau.stufe_lesen
        self.bau.stufe_lesen = lambda *x: [(z, a) for z, a in alt(*x) if z != "bin/modellweg.exe"]
        try:
            code, fehler, aufrufe, arbeit, _ = self.msi_mit_wix_attrappe()
        finally:
            self.bau.stufe_lesen = alt
        self.assertEqual(code, 65, fehler)
        self.assertTrue(fehler.startswith("paket.wxs_dienst_fehlt:"), fehler)
        self.assertEqual(aufrufe, [], "WiX is never called")
        self.assertFalse(os.path.exists(os.path.join(arbeit, "wb.wxs")))

    def test_wxs_command_reads_the_staged_tree_and_its_manifest(self):
        self.arten["bin/modellweg.exe"] = "dienst"
        self.stufe_schreiben()
        aus = os.path.join(self.ordner, "wb.wxs")
        r = self.lauf("wxs", "--rust", RUST, "--stufe", self.stufe, "--version", "0.1.0", "--aus", aus)
        self.assertEqual(r.returncode, 0, r.stderr)
        # --angleichen carries the sha256 of manifest.json of the staged tree
        with open(os.path.join(self.stufe, "manifest.json"), "rb") as f:
            sha = hashlib.sha256(f.read()).hexdigest()
        self.assertEqual(lesen(aus), self.bau.wxs_text("0.1.0", sorted(self.arten.items()), self.bau.localdumps_schluessel(RUST),
                                                       manifest_sha256=sha))
        self.assertIn(f"ExeCommand='--angleichen \"[INSTALLFOLDER]\\\" {sha}'", lesen(aus))
        with open(os.path.join(self.stufe, "bin", "fremd.exe"), "wb") as f:
            f.write(b"x")
        r = self.lauf("wxs", "--rust", RUST, "--stufe", self.stufe, "--version", "0.1.0", "--aus", aus)
        self.assertEqual(r.returncode, 65)
        self.assertTrue(r.stderr.startswith("paket.wxs_baum:"), r.stderr)
        os.remove(os.path.join(self.stufe, "bin", "fremd.exe"))
        with open(os.path.join(self.stufe, "bin", "wb.exe"), "wb") as f:
            f.write(b"anders")
        r = self.lauf("wxs", "--rust", RUST, "--stufe", self.stufe, "--version", "0.1.0", "--aus", aus)
        self.assertEqual(r.returncode, 65)
        self.assertIn("sha256", r.stderr)
        self.stufe_schreiben()
        r = self.lauf("wxs", "--rust", RUST, "--stufe", self.stufe, "--version", "0.2.0", "--aus", aus)
        self.assertEqual(r.returncode, 65)
        self.assertTrue(r.stderr.startswith("paket.wxs_manifest:"), r.stderr)
        self.stufe_schreiben(bau_art="test")
        r = self.lauf("wxs", "--rust", RUST, "--stufe", self.stufe, "--version", "0.1.0", "--aus", aus)
        self.assertEqual(r.returncode, 65)
        r = self.lauf("wxs", "--rust", RUST, "--stufe", self.stufe, "--version", "0.1.0", "--aus", aus, "--geruest")
        self.assertEqual(r.returncode, 0, r.stderr)
        r = self.lauf("wxs", "--rust", RUST, "--stufe", self.stufe, "--version", "1.2", "--aus", aus)
        self.assertEqual(r.returncode, 64)

    # ---- step 7
    # the path of the module in the test package, joined from its folders
    MSM_IM_PAKET = "/".join(("Contents", "VC", "Redist", "MSVC", "1", "MergeModules", "Microsoft_VC143_CRT_x64.msm"))

    def vsix(self, inhalt=b"msm", pfad=MSM_IM_PAKET):
        import hashlib
        import zipfile
        datei = os.path.join(self.ordner, "paket.vsix")
        with zipfile.ZipFile(datei, "w") as z:
            z.writestr(pfad, inhalt)
        zeile = {"name": "Microsoft_VC143_CRT_x64.msm", "paket": "p", "fassung": "14.44.35211", "paket_sha256": self.bau.sha256_datei(datei),
                 "pfad": self.MSM_IM_PAKET, "msm_sha256": hashlib.sha256(b"msm").hexdigest()}
        return datei, zeile

    def test_merge_module_both_sums_are_checked_before_it_is_unpacked(self):
        datei, zeile = self.vsix()
        ziel = os.path.join(self.ordner, "m.msm")
        self.assertEqual(self.bau.mergemodul_auspacken(zeile, datei, ziel), [])
        with open(ziel, "rb") as f:
            self.assertEqual(f.read(), b"msm")
        os.remove(ziel)
        self.assertEqual(self.bau.mergemodul_auspacken(dict(zeile, paket_sha256="0" * 64), datei, ziel)[0][0], "mergemodul_paket_sha")
        self.assertFalse(os.path.exists(ziel))
        datei, zeile2 = self.vsix(inhalt=b"anders")
        self.assertEqual(self.bau.mergemodul_auspacken(dict(zeile, paket_sha256=zeile2["paket_sha256"]), datei, ziel)[0][0], "mergemodul_sha")
        self.assertFalse(os.path.exists(ziel))
        datei, zeile3 = self.vsix(pfad="Contents/anders.msm")
        self.assertEqual(self.bau.mergemodul_auspacken(dict(zeile, paket_sha256=zeile3["paket_sha256"]), datei, ziel)[0][0],
                         "mergemodul_nicht_im_paket")

    # F2 (OPEN 52 (a)): the version of the package equals the version of the crate dienst
    def baum_mit_dienst(self, crate, workspace=None):
        rust = os.path.join(self.ordner, "baum")
        os.makedirs(os.path.join(rust, "crates", "dienst"), exist_ok=True)
        with open(os.path.join(rust, "crates", "dienst", "Cargo.toml"), "w", encoding="utf-8") as f:
            f.write(crate)
        if workspace is not None:
            with open(os.path.join(rust, "Cargo.toml"), "w", encoding="utf-8") as f:
                f.write(workspace)
        return rust

    def test_the_version_of_the_crate_dienst_is_read_from_the_crate_or_the_workspace(self):
        rust = self.baum_mit_dienst('[package]\nname = "dienst"\nversion = "1.2.3" # Kommentar\n\n[dependencies]\nversion = "9.9.9"\n')
        self.assertEqual(self.bau.dienst_fassung(rust), "1.2.3")
        self.assertEqual(self.bau.dienst_fassung_pruefen(rust, "1.2.3"), [])
        rust = self.baum_mit_dienst('[package]\nname = "dienst"\nversion.workspace = true\n',
                                    '[workspace]\nmembers = []\n\n[workspace.package]\nversion = "2.0.1"\nedition = "2024"\n')
        self.assertEqual(self.bau.dienst_fassung(rust), "2.0.1")
        self.assertEqual(self.bau.dienst_fassung(RUST), "0.1.0")

    def test_a_version_of_the_crate_dienst_that_is_missing_or_other_is_red(self):
        rust = self.baum_mit_dienst('[package]\nname = "dienst"\nversion = "1.2.3"\n')
        p = self.bau.dienst_fassung_pruefen(rust, "1.2.4")
        self.assertEqual([c for c, *_ in p], ["version_dienst"])
        self.assertIn("1.2.3", p[0][2])
        rust = self.baum_mit_dienst('[package]\nname = "dienst"\nversion.workspace = true\n', '[workspace.package]\nedition = "2024"\n')
        self.assertEqual([c for c, *_ in self.bau.dienst_fassung_pruefen(rust, "1.2.3")], ["version_dienst"])
        rust = self.baum_mit_dienst('[package]\nname = "dienst"\n')
        self.assertEqual([c for c, *_ in self.bau.dienst_fassung_pruefen(rust, "1.2.3")], ["version_dienst"])
        self.assertEqual([c for c, *_ in self.bau.dienst_fassung_pruefen(os.path.join(self.ordner, "leer"), "1.2.3")],
                         ["version_dienst"])

    def test_msi_with_a_version_other_than_the_crate_dienst_ends_65_before_anything_else(self):
        datei, _ = self.vsix()
        ausgabe, arbeit = os.path.join(self.ordner, "aus"), os.path.join(self.ordner, "arbeit")
        r = self.lauf("msi", "--rust", RUST, "--stufe", self.stufe, "--version", "0.2.0", "--msm-paket", datei, "--ausgabe", ausgabe,
                      "--ordnerprogramm", self.ordnerprogramm(),
                      "--arbeit", arbeit)
        self.assertEqual(r.returncode, 65, r.stderr)
        self.assertTrue(r.stderr.startswith("paket.version_dienst:"), r.stderr)
        self.assertIn("crates/dienst 0.1.0", r.stderr)
        self.assertFalse(os.path.exists(ausgabe))
        self.assertFalse(os.path.exists(arbeit))

    def test_msi_with_the_wrong_package_ends_70_before_anything_is_built(self):
        datei, _ = self.vsix()
        ausgabe = os.path.join(self.ordner, "aus")
        r = self.lauf("msi", "--rust", RUST, "--stufe", self.stufe, "--version", "0.1.0", "--msm-paket", datei, "--ausgabe", ausgabe,
                      "--ordnerprogramm", self.ordnerprogramm(),
                      "--arbeit", os.path.join(self.ordner, "arbeit"))
        self.assertEqual(r.returncode, 70, r.stderr)
        self.assertTrue(r.stderr.startswith("paket.mergemodul_paket_sha:"), r.stderr)
        self.assertEqual(os.listdir(ausgabe), [])

    @unittest.skipIf(os.name == "nt", "the fixed end of step 7 holds only outside Windows")
    def test_msi_outside_windows_ends_127_after_the_checks_with_the_source_written(self):
        import argparse
        import contextlib
        import io
        self.arten["bin/modellweg.exe"] = "dienst"
        self.stufe_schreiben()
        datei, zeile = self.vsix()
        alt = self.bau.mergemodul_lesen
        self.bau.mergemodul_lesen = lambda rust: zeile
        arbeit = os.path.join(self.ordner, "arbeit")
        a = argparse.Namespace(rust=RUST, stufe=self.stufe, version="0.1.0", msm_paket=datei, ausgabe=os.path.join(self.ordner, "aus"),
                               arbeit=arbeit, wix=None, geruest=False, ordnerprogramm=self.ordnerprogramm(), ersatzweg=self.bau.ERSATZWEG_VORGABE)
        fehler = io.StringIO()
        try:
            with contextlib.redirect_stderr(fehler), self.assertRaises(SystemExit) as e:
                self.bau.befehl_msi(a)
        finally:
            self.bau.mergemodul_lesen = alt
        self.assertEqual(e.exception.code, 127)
        self.assertTrue(fehler.getvalue().startswith("paket.wix_nur_windows:"), fehler.getvalue())
        self.assertEqual(lesen(os.path.join(arbeit, "wb.wxs")),
                         self.bau.wxs_text("0.1.0", sorted(self.arten.items()), self.bau.localdumps_schluessel(RUST),
                                           manifest_sha256=self.bau.manifest_sha256(self.stufe)))
        self.assertTrue(os.path.isfile(os.path.join(arbeit, "Microsoft_VC143_CRT_x64.msm")))
        self.assertEqual(self.bau.msi_dateiname("0.1.0"), "wb-0.1.0-windows-x64-unsigniert.msi")

    def ordnerprogramm(self, roh=None):
        """Writes a program of the product folder (default: a PE32+ file with only the fixed imports and the load flag) and returns its path."""
        pfad = os.path.join(self.ordner, "wb-ordner.exe")
        with open(pfad, "wb") as f:
            f.write(pe(("KERNEL32.dll", "ntdll.dll", "ADVAPI32.dll")) if roh is None else roh)
        return pfad

    def msi_mit_wix_attrappe(self, inhalte=None, ordner_roh=None):
        """Step 7 in this process as on Windows (auf_windows patched), with a stand-in for WiX that logs each call, answers the
        pinned version and writes the MSI. Returns (exit code, stderr, calls of WiX, work folder, output folder)."""
        import argparse
        import contextlib
        import io
        # every service of DIENSTE lies in the tree of step 7, else the source stops with wxs_dienst_fehlt
        self.arten.setdefault("bin/modellweg.exe", "dienst")
        self.stufe_schreiben(inhalte=inhalte)
        datei, zeile = self.vsix()
        log = os.path.join(self.ordner, "wix.log")
        wix = os.path.join(self.ordner, "wix-attrappe")
        with open(wix, "w", encoding="utf-8") as f:
            f.write(f"#!{sys.executable}\nimport sys\nwith open({log!r}, 'a') as f:\n    f.write(' '.join(sys.argv[1:]) + '\\n')\n"
                    "if sys.argv[1:2] == ['--version']:\n    print('5.0.2+aa65968c')\nelse:\n"
                    "    with open(sys.argv[sys.argv.index('-o') + 1], 'wb') as f:\n        f.write(b'msi')\n")
        os.chmod(wix, 0o755)
        alt_m, alt_w = self.bau.mergemodul_lesen, self.bau.auf_windows
        self.bau.mergemodul_lesen = lambda rust: zeile
        self.bau.auf_windows = lambda: True
        arbeit, ausgabe = os.path.join(self.ordner, "arbeit"), os.path.join(self.ordner, "aus")
        a = argparse.Namespace(rust=RUST, stufe=self.stufe, version="0.1.0", msm_paket=datei, ausgabe=ausgabe, arbeit=arbeit, wix=wix,
                               geruest=False, ordnerprogramm=self.ordnerprogramm(ordner_roh), ersatzweg=self.bau.ERSATZWEG_VORGABE)
        fehler, code = io.StringIO(), 0
        try:
            with contextlib.redirect_stderr(fehler), contextlib.redirect_stdout(io.StringIO()):
                code = self.bau.befehl_msi(a)
        except SystemExit as e:
            code = e.code
        finally:
            self.bau.mergemodul_lesen, self.bau.auf_windows = alt_m, alt_w
        aufrufe = lesen(log).splitlines() if os.path.exists(log) else []
        return code, fehler.getvalue(), aufrufe, arbeit, ausgabe

    def test_msi_green_crt_reaches_wix_and_foreign_programs_are_not_checked(self):
        # bun.exe has a source fremd: in the real positive list; it is no PE32+ file here and must not stop the build
        self.arten["lib/bun/bun.exe"] = "programm"
        code, fehler, aufrufe, _, ausgabe = self.msi_mit_wix_attrappe(inhalte={"lib/bun/bun.exe": b"bun"})
        self.assertEqual(code, 0, fehler)
        self.assertEqual([z.split()[0] for z in aufrufe], ["--version", "build"])
        # the program of the product folder reaches WiX as the variable of its Binary row
        self.assertIn(" -d OrdnerProgramm=" + os.path.join(self.ordner, "wb-ordner.exe") + " ", aufrufe[1])
        self.assertTrue(os.path.isfile(os.path.join(ausgabe, "wb-0.1.0-windows-x64-unsigniert.msi")))
        self.assertEqual(self.bau.lieferprogramme(RUST, self.stufe, sorted(self.arten.items())),
                         [os.path.join(self.stufe, *z.split("/")) for z in ("bin/modellweg.exe", "bin/wb-dienst.exe", "bin/wb-plattform.exe",
                                                                             "bin/wb.exe", "lib/wb-halter.exe", "lib/wb-helfer.exe",
                                                                             "lib/werkbank-stelle.exe")])

    def test_msi_red_crt_stops_before_wix(self):
        for roh, erwartet in ((pe(CrtMergeModule.WINDOWS_EIGEN), "paket.crt_ohne_vcruntime:"),
                              (pe(CrtMergeModule.DYNAMISCH + ("python3.dll",)), "paket.crt_fremd_dll:"),
                              (pe(CrtMergeModule.DYNAMISCH, ladeflag=0), "paket.crt_ladeflag_falsch:"),
                              (pe(CrtMergeModule.DYNAMISCH, ladeflag=None), "paket.crt_ladeflag_fehlt:"),
                              (b"MZ kein PE", "paket.crt_pe_form:")):
            with self.subTest(erwartet=erwartet):
                code, fehler, aufrufe, arbeit, ausgabe = self.msi_mit_wix_attrappe(inhalte={"lib/wb-halter.exe": roh})
                self.assertEqual(code, 65, fehler)
                self.assertTrue(fehler.startswith(erwartet), fehler)
                self.assertIn("wb-halter.exe", fehler)
                self.assertEqual(aufrufe, [], "WiX is never called")
                self.assertFalse(os.path.exists(os.path.join(arbeit, "wb.wxs")))
                self.assertEqual(os.listdir(ausgabe), [])

    def test_msi_checks_modellweg_by_the_rules_of_gnu(self):
        # decision of the orchestrator, 05.12.2026: the target comes from PROGRAMM_ZIELE by the program of the positive list; an msvc
        # build of modellweg stops the build before WiX, the gnu build passes
        self.arten["bin/modellweg.exe"] = "dienst"
        code, fehler, aufrufe, arbeit, _ = self.msi_mit_wix_attrappe(inhalte={"bin/modellweg.exe": pe(CrtMergeModule.DYNAMISCH)})
        self.assertEqual(code, 65, fehler)
        self.assertTrue(fehler.startswith("paket.crt_ziel_falsch:"), fehler)
        self.assertIn("modellweg.exe: vcruntime140.dll", fehler)
        self.assertEqual(aufrufe, [], "WiX is never called")
        self.assertFalse(os.path.exists(os.path.join(arbeit, "wb.wxs")))
        shutil.rmtree(arbeit)
        code, fehler, aufrufe, _, _ = self.msi_mit_wix_attrappe(inhalte={"bin/modellweg.exe": pe(CrtZielJeProgramm.GNU_GEMESSEN)})
        self.assertEqual(code, 0, fehler)
        self.assertEqual([z.split()[0] for z in aufrufe], ["--version", "build"])
        # the gnu file under another program of the list is checked as msvc and stops the build
        self.arten["bin/wb-dienst.exe"] = "programm"
        code, fehler, _, _, _ = self.msi_mit_wix_attrappe(inhalte={"bin/modellweg.exe": pe(CrtZielJeProgramm.GNU_GEMESSEN),
                                                                   "bin/wb-dienst.exe": pe(CrtZielJeProgramm.GNU_GEMESSEN)})
        self.assertEqual(code, 65, fehler)
        self.assertTrue(fehler.startswith("paket.crt_ohne_vcruntime:"), fehler)
        self.assertIn("wb-dienst.exe", fehler)
        paare = [("bin/modellweg.exe", "dienst"), ("lib/wb-halter.exe", "dienst")]
        self.assertEqual(self.bau.lieferprogramme_mit_namen(RUST, self.stufe, paare),
                         [(os.path.join(self.stufe, "bin", "modellweg.exe"), "modellweg"),
                          (os.path.join(self.stufe, "lib", "wb-halter.exe"), "werkbank-halter")])

    def test_msi_red_program_of_the_product_folder_stops_before_wix(self):
        # decision of the orchestrator, 05.12.2026: wb-ordner imports only the fixed list of KnownDLLs (no C runtime, no API set),
        # carries the load flag 0x800, is a PE32+ file and holds no marker of the stand-in
        for roh, erwartet in ((pe(("KERNEL32.dll", "VCRUNTIME140.dll")), "paket.ordner_import:"),
                              (pe(("KERNEL32.dll", "api-ms-win-crt-runtime-l1-1-0.dll")), "paket.ordner_import:"),
                              (pe(("KERNEL32.dll", "USERENV.dll")), "paket.ordner_import:"),
                              (pe(("KERNEL32.dll",), verzoegert=("fwpuclnt.dll",)), "paket.ordner_import:"),
                              (pe(("KERNEL32.dll",), ladeflag=0), "paket.ordner_ladeflag:"),
                              (pe(("KERNEL32.dll",), ladeflag=None), "paket.ordner_ladeflag:"),
                              (b"MZ kein PE", "paket.ordner_pe_form:"),
                              (pe(("KERNEL32.dll",)) + "einschluss-attrappe-marker-7f3a".encode("utf-16-le"), "paket.attrappe_im_programm:")):
            with self.subTest(erwartet=erwartet, roh=len(roh)):
                code, fehler, aufrufe, arbeit, ausgabe = self.msi_mit_wix_attrappe(ordner_roh=roh)
                self.assertEqual(code, 65, fehler)
                self.assertTrue(fehler.startswith(erwartet), fehler)
                self.assertIn("wb-ordner.exe", fehler)
                self.assertEqual(aufrufe, [], "WiX is never called")
                self.assertFalse(os.path.exists(os.path.join(arbeit, "wb.wxs")))
        # a missing program is red too
        os.remove(self.ordnerprogramm())
        self.assertEqual([c for c, *_ in self.bau.ordnerprogramm_pruefen(os.path.join(self.ordner, "wb-ordner.exe"))], ["ordner_pe_form"])

    def test_program_of_the_product_folder_imports_only_the_fixed_list(self):
        # a fixed list without a pattern (decision of the orchestrator, 05.12.2026); a new DLL is a finding, never a silent extension
        # one API set as the only entry outside the KnownDLLs (decision of the orchestrator, 05.12.2026)
        self.assertEqual(self.bau.ORDNER_PROGRAMM_IMPORTE, frozenset(("advapi32.dll", "api-ms-win-core-synch-l1-2-0.dll", "kernel32.dll",
                                                                      "ntdll.dll")))
        pfad = self.ordnerprogramm()
        self.assertEqual(self.bau.ordnerprogramm_pruefen(pfad), [])
        # the names compare in lower case, as the loader compares them; a delay import counts like an import
        self.assertEqual(self.bau.ordnerprogramm_pruefen(self.ordnerprogramm(pe(("kernel32.DLL",), verzoegert=("NTDLL.dll",)))), [])
        # the measured imports of the msvc build are green; a second name of an API set is red (no pattern)
        self.assertEqual(self.bau.ordnerprogramm_pruefen(self.ordnerprogramm(pe(("ADVAPI32.dll", "KERNEL32.dll",
                                                                                  "api-ms-win-core-synch-l1-2-0.dll", "ntdll.dll")))), [])
        for fremd in ("api-ms-win-core-synch-l1-1-0.dll", "api-ms-win-core-file-l1-1-0.dll", "ext-ms-win-core-synch-l1-2-0.dll"):
            with self.subTest(fremd=fremd):
                self.assertEqual([c for c, *_ in self.bau.ordnerprogramm_pruefen(self.ordnerprogramm(pe(("KERNEL32.dll", fremd))))],
                                 ["ordner_import"])
        self.assertEqual([d.split(": ")[-1] for c, _, d in self.bau.ordnerprogramm_pruefen(
            self.ordnerprogramm(pe(("KERNEL32.dll", "bcryptprimitives.dll", "ws2_32.dll"))))], ["bcryptprimitives.dll", "ws2_32.dll"])

    def codes_ordner(self, roh):
        return [c for c, *_ in self.bau.ordnerprogramm_pruefen(self.ordnerprogramm(roh))]

    def test_program_of_the_product_folder_with_all_pe_flags_is_green(self):
        self.assertEqual(self.codes_ordner(pe(("KERNEL32.dll",), merkmale=0x160)), [])
        self.assertEqual(self.codes_ordner(pe(("KERNEL32.dll",), merkmale=0xC160)), [], "further flags do not matter")

    def test_program_of_the_product_folder_without_dynamic_base_is_red(self):
        probleme = self.bau.ordnerprogramm_pruefen(self.ordnerprogramm(pe(("KERNEL32.dll",), merkmale=0x160 & ~0x40)))
        self.assertEqual([p[0] for p in probleme], ["crt_ohne_dynamic_base"])
        self.assertTrue(probleme[0][2].endswith(f": {0x160 & ~0x40:#06x}"), probleme)

    def test_program_of_the_product_folder_without_nx_compat_is_red(self):
        probleme = self.bau.ordnerprogramm_pruefen(self.ordnerprogramm(pe(("KERNEL32.dll",), merkmale=0x160 & ~0x100)))
        self.assertEqual([p[0] for p in probleme], ["crt_ohne_nx_compat"])
        self.assertTrue(probleme[0][2].endswith(f": {0x160 & ~0x100:#06x}"), probleme)

    def test_program_of_the_product_folder_without_high_entropy_va_is_red(self):
        probleme = self.bau.ordnerprogramm_pruefen(self.ordnerprogramm(pe(("KERNEL32.dll",), merkmale=0x160 & ~0x20)))
        self.assertEqual([p[0] for p in probleme], ["crt_ohne_high_entropy_va"])
        self.assertTrue(probleme[0][2].endswith(f": {0x160 & ~0x20:#06x}"), probleme)

    def test_program_of_the_product_folder_uses_the_flag_table_of_crt(self):
        # one table for both checks, no copy: the codes and bits of the product folder program are those of PE_MERKMALE
        self.assertEqual(self.codes_ordner(pe(("KERNEL32.dll",), merkmale=0)), [c for c, *_ in self.bau.PE_MERKMALE])

    def test_program_of_the_product_folder_with_a_short_or_foreign_optional_header_is_red(self):
        # fail closed as crt_pruefen: the optional header ends inside DllCharacteristics (offset 70), or the file is PE32, not PE32+
        voll = pe(("KERNEL32.dll",))
        kurz = voll[:0x40 + 24 + self.bau.PE_MERKMALE_VERSATZ + 1]
        for name, roh in (("kurz", kurz), ("pe32", pe(("KERNEL32.dll",), magie=0x10B))):
            with self.subTest(name=name):
                self.assertEqual(self.codes_ordner(roh), ["ordner_pe_form"])
                self.assertEqual([p[0] for p in self.bau.crt_pruefen([self.ordnerprogramm(roh)], ["wb-plattform"])], ["crt_pe_form"])

    def test_wxs_product_folder_program_runs_from_binary(self):
        ns = "{http://wixtoolset.org/schemas/v4/wxs}"
        _, wurzel = self.wxs()
        self.assertEqual([dict(b.attrib) for b in wurzel.iter(ns + "Binary")], [{"Id": "WbOrdner", "SourceFile": "$(var.OrdnerProgramm)"}])
        aktionen = [dict(c.attrib) for c in wurzel.iter(ns + "CustomAction") if c.get("Id").startswith("WbOrdner")]
        rest = {"BinaryRef": "WbOrdner", "Execute": "deferred", "Impersonate": "no", "Return": "check"}
        self.assertEqual(aktionen, [dict(rest, Id="WbOrdnerAnlegen", ExeCommand="--anlegen \"[INSTALLFOLDER]\\\""),
                                    dict(rest, Id="WbOrdnerAnlegenZurueck", ExeCommand="--zurueck \"[INSTALLFOLDER]\\\"", Execute="rollback",
                                         Return="ignore"),
                                    dict(rest, Id="WbOrdnerAngleichen", ExeCommand=f"--angleichen \"[INSTALLFOLDER]\\\" {MSI_MANIFEST_SHA}"),
                                    dict(rest, Id="WbOrdnerPruefen", ExeCommand="--pruefen \"[INSTALLFOLDER]\\\"")])
        erst = "NOT Installed AND NOT WIX_UPGRADE_DETECTED"
        upgrade = "NOT Installed AND WIX_UPGRADE_DETECTED"
        folge = [dict(c.attrib) for s in wurzel.iter(ns + "InstallExecuteSequence") for c in s if c.get("Action").startswith("WbOrdner")]
        self.assertEqual(folge, [{"Action": "WbOrdnerAnlegen", "Before": "WbOrdnerAnlegenZurueck", "Condition": erst},
                                 {"Action": "WbOrdnerAnlegenZurueck", "Before": "CreateFolders", "Condition": erst},
                                 {"Action": "WbOrdnerAngleichen", "After": "InstallFiles", "Condition": upgrade},
                                 {"Action": "WbOrdnerPruefen", "After": "WbOrdnerAngleichen", "Condition": erst}])
        self.assertEqual(self.bau.ORDNER_BEDINGUNG_UPGRADE, upgrade)
        self.assertEqual(self.bau.ORDNER_BEDINGUNG_ERST, self.bau.EINRICHTEN_ERST_BEDINGUNG)
        # type 2 (EXE from Binary) + deferred 0x400 + no impersonation 0x800; the rollback + 0x100 and without a check (0x40)
        self.assertEqual(int(self.bau.ORDNER_TYP), 2 + 0x400 + 0x800)
        self.assertEqual(int(self.bau.ORDNER_ZURUECK_TYP), 2 + 0x40 + 0x100 + 0x400 + 0x800)
        # the formatted argument as CommandLineToArgvW splits it: the trailing backslash of INSTALLFOLDER stays, the quote closes
        def argv(zeile):
            teile, wort, drin, i, hat = [], "", False, 0, False
            while i < len(zeile):
                n = 0
                while i < len(zeile) and zeile[i] == "\\":
                    n, i = n + 1, i + 1
                if i < len(zeile) and zeile[i] == "\"":
                    wort += "\\" * (n // 2)
                    if n % 2:
                        wort += "\""
                    else:
                        drin = not drin
                    hat, i = True, i + 1
                    continue
                wort += "\\" * n
                if i < len(zeile) and zeile[i] in " \t" and not drin:
                    if wort or hat:
                        teile.append(wort)
                    wort, hat, i = "", False, i + 1
                elif i < len(zeile):
                    wort, hat, i = wort + zeile[i], True, i + 1
            if wort or hat:
                teile.append(wort)
            return teile
        for ordner in ("C:\\Program Files\\agent-workbench\\", "D:\\a b\\c\\"):
            with self.subTest(ordner=ordner):
                for _, argument, *_ in self.bau.ORDNER_ANLEGEN_AKTIONEN + (self.bau.ORDNER_PRUEFEN,):
                    self.assertEqual(argv("wb-ordner.exe " + argument.replace("[INSTALLFOLDER]", ordner))[2], ordner)
                    self.assertEqual(len(argv("wb-ordner.exe " + argument.replace("[INSTALLFOLDER]", ordner))), 3)
                # --angleichen: the folder, then the sha256 as its own argument
                _, argument, *_ = self.bau.ordner_angleichen(MSI_MANIFEST_SHA)
                self.assertEqual(argv("wb-ordner.exe " + argument.replace("[INSTALLFOLDER]", ordner)),
                                 ["wb-ordner.exe", "--angleichen", ordner, MSI_MANIFEST_SHA])

    def test_msi_marker_of_the_stand_in_in_a_program_stops_before_wix(self):
        marke = "einschluss-attrappe-marker-7f3a"
        for roh, form in ((pe(CrtMergeModule.DYNAMISCH) + b"kennung: OK " + marke.encode("ascii") + b"\n", "ASCII"),
                          (pe(CrtMergeModule.DYNAMISCH) + marke.encode("utf-16-le"), "UTF-16LE")):
            with self.subTest(form=form):
                code, fehler, aufrufe, arbeit, ausgabe = self.msi_mit_wix_attrappe(inhalte={"bin/wb.exe": roh})
                self.assertEqual(code, 65, fehler)
                self.assertTrue(fehler.startswith("paket.attrappe_im_programm:"), fehler)
                self.assertIn(f"wb.exe: {form}", fehler)
                self.assertEqual(aufrufe, [], "WiX is never called")
                self.assertFalse(os.path.exists(os.path.join(arbeit, "wb.wxs")))
                self.assertEqual(os.listdir(ausgabe), [])

    def test_attrappe_check_finds_both_forms_and_nothing_else(self):
        self.assertEqual(self.bau.ATTRAPPE_MARKE, "einschluss-attrappe-marker-7f3a")
        quelle = lesen(os.path.join(RUST, "crates", "einschluss", "src", "attrappe.rs"))
        self.assertIn(f'pub const MARKER: &str = "{self.bau.ATTRAPPE_MARKE}";', quelle, "the marker of the stand-in module")
        marke = self.bau.ATTRAPPE_MARKE
        faelle = ((b"vorher " + marke.encode() + b" nachher", ["ASCII"]), (marke.encode("utf-16-le"), ["UTF-16LE"]),
                  (marke.encode() + marke.encode("utf-16-le"), ["ASCII", "UTF-16LE"]), (pe(CrtMergeModule.DYNAMISCH), []),
                  (marke[:-1].encode() + b"0", []), (marke.encode("utf-16-be"), []), (b"einschluss-attrappe", []))
        for i, (roh, formen) in enumerate(faelle):
            with self.subTest(i=i):
                pfad = os.path.join(self.ordner, f"p{i}.exe")
                with open(pfad, "wb") as f:
                    f.write(roh)
                probleme = self.bau.attrappe_pruefen([pfad])
                self.assertEqual([p[0] for p in probleme], ["attrappe_im_programm"] * len(formen))
                self.assertEqual([p[2] for p in probleme], [f"{pfad}: {form}" for form in formen])

    def test_wix_version_is_pinned(self):
        gut = self.bau.wix_fassung_gut
        self.assertTrue(gut("5.0.2+aa65968c\n"))
        self.assertTrue(gut("5.0.2\n"))
        self.assertTrue(gut("wix.exe : warning WIX0000: The WiX Toolset only supports Windows.\n5.0.2+aa65968c\n"))
        for falsch in ("", "5.0.3+aa65968c", "5.0.2+deadbeef", "6.0.2", "5.0.20", "v5.0.2", "5.0.2+aa65968c\nnachgeschoben"):
            with self.subTest(falsch=falsch):
                self.assertFalse(gut(falsch))

    def test_the_wix_line_of_the_build_is_the_line_of_the_contract_case(self):
        fall = json.loads(lesen(os.path.join(RUST, "spec", "paket", "faelle", "bauwerkzeuge-gueltig-windows.json")))
        self.assertIn(self.bau.WIX_ZEILE, fall["text"])
        self.assertTrue(fall["text"].startswith(self.bau.WIX_ZEILE))
        ref = modul_laden("referenz_msi", os.path.join(RUST, "spec", "paket", "referenz.py"))
        self.assertIsNone(ref.bauwerkzeuge_code(fall))
        self.assertIn(self.bau.WIX_SHA256, lesen(os.path.join(RUST, "spec", "paket", "README.md")))

    # ---- the table gate
    def tor(self, tabellen, ziele=MSI_ZIELE, version="0.1.0", fassung="14.44.35211"):
        return [c for c, _ in self.bau.msi_tabellen_pruefen(msi_text(tabellen), ziele, version, fassung, MSI_LOCALDUMPS, MSI_MANIFEST_SHA)]

    def test_tor_prestart_of_the_hook_program_a126(self):
        ziele = MSI_ZIELE + ("bin/wb-gate.exe",)
        self.assertEqual(self.tor(msi_tabellen(self.bau, ziele), ziele=ziele), [])
        # alone in the tree, without the platform service: the prestart is the only own row
        allein = ("bin/wb-gate.exe", "lizenzen/sbom.cdx.json")
        self.assertNotIn("msi_custom_action", self.tor(msi_tabellen(self.bau, allein), ziele=allein))
        def zeile(t):
            return [s for s in t["InstallExecuteSequence"] if s["Action"] == "WbVorstartGate"][0]
        faelle = {
            "ohne aktion": lambda t: t.update(CustomAction=[c for c in t["CustomAction"] if c["Action"] != "WbVorstartGate"]),
            "anderes argument": lambda t: [c.update(Target="pruefe") for c in t["CustomAction"] if c["Action"] == "WbVorstartGate"],
            "anderer typ": lambda t: [c.update(Type="3090") for c in t["CustomAction"] if c["Action"] == "WbVorstartGate"],
            "andere datei": lambda t: [c.update(Source=self.bau.msi_id("datei", "bin/wb.exe")) for c in t["CustomAction"]
                                         if c["Action"] == "WbVorstartGate"],
            "ohne folge": lambda t: t.update(InstallExecuteSequence=[s for s in t["InstallExecuteSequence"] if s["Action"] != "WbVorstartGate"]),
            "vor den dateien": lambda t: zeile(t).update(Sequence="3999"),
            "nach dem ende": lambda t: zeile(t).update(Sequence="6601"),
            "keine zahl": lambda t: zeile(t).update(Sequence="x"),
            "andere bedingung": lambda t: zeile(t).update(Condition=""),
            "doppelt": lambda t: t["InstallExecuteSequence"].append(dict(zeile(t), Sequence="4002")),
        }
        for name, aendern in faelle.items():
            with self.subTest(fall=name):
                t = msi_tabellen(self.bau, ziele)
                aendern(t)
                self.assertIn("msi_custom_action", self.tor(t, ziele=ziele))
        # without the program in the tree each row of the prestart is foreign
        for name, tabelle in (("aktion", "CustomAction"), ("folge", "InstallExecuteSequence")):
            with self.subTest(ohne_datei=name):
                t = msi_tabellen(self.bau)
                t[tabelle] += [r for r in msi_tabellen(self.bau, ziele)[tabelle] if r["Action"] == "WbVorstartGate"]
                self.assertIn("msi_custom_action", self.tor(t))

    def test_wxs_prestart_of_the_hook_program_a126(self):
        ns = "{http://wixtoolset.org/schemas/v4/wxs}"
        for dateien in (sorted(self.arten.items()) + [("bin/wb-gate.exe", "programm")], [("bin/wb-gate.exe", "programm")]):
            with self.subTest(dateien=len(dateien)):
                _, wurzel = self.wxs(sorted(dateien))
                aktionen = [dict(c.attrib) for c in wurzel.iter(ns + "CustomAction") if c.get("Id") == "WbVorstartGate"]
                self.assertEqual(aktionen, [{"Id": "WbVorstartGate", "FileRef": self.bau.msi_id("datei", "bin/wb-gate.exe"),
                                             "ExeCommand": "--version", "Execute": "deferred", "Impersonate": "no", "Return": "ignore"}])
                folge = [dict(c.attrib) for s in wurzel.iter(ns + "InstallExecuteSequence") for c in s if c.get("Action") == "WbVorstartGate"]
                # right after the check of the product folder, which runs right after InstallFiles (alt: After="InstallFiles")
                self.assertEqual(folge, [{"Action": "WbVorstartGate", "After": "WbOrdnerPruefen", "Condition": "NOT REMOVE~=\"ALL\""}])
        _, wurzel = self.wxs([("bin/wb.exe", "programm")])
        self.assertEqual([c.get("Action") for s in wurzel.iter(ns + "InstallExecuteSequence") for c in s],
                         ["WbOrdnerAnlegen", "WbOrdnerAnlegenZurueck", "WbOrdnerAngleichen", "WbOrdnerPruefen"])
        # without wb-gate.exe no prestart: the only custom actions are the three of the product folder
        self.assertEqual([c.get("Id") for c in wurzel.iter(ns + "CustomAction")],
                         ["WbOrdnerAnlegen", "WbOrdnerAnlegenZurueck", "WbOrdnerAngleichen", "WbOrdnerPruefen"])

    def test_no_program_of_the_product_folder_runs_before_the_check_at_an_upgrade(self):
        # decision of the orchestrator, 18.12.2026, point 3: a library put into bin\ or lib\ under the older version is never loaded
        # by the upgrade. wb-ordner.exe comes from the table Binary (type 2), never from the product folder; every action that starts
        # a file of the product folder (type 18) stands after --angleichen, whose 71 stops the deferred script before it, on both
        # ways of replacing the files (the way changes only REINSTALLMODE, not the sequence)
        for weg in sorted(self.bau.ERSATZWEGE):
            with self.subTest(weg=weg):
                t = msi_tabellen(self.bau)
                if not self.bau.ERSATZWEGE[weg]:
                    t["Property"] = [p for p in t["Property"] if p["Property"] != "REINSTALLMODE"]
                self.assertEqual(self.tor_mit(t, MSI_MANIFEST_SHA, weg), [])
                folge = {s["Action"]: int(s["Sequence"]) for s in t["InstallExecuteSequence"]}
                # the actions of the removal (REMOVE~="ALL") never run at an upgrade of this product
                entfernen = {s["Action"] for s in t["InstallExecuteSequence"] if s["Condition"].startswith("REMOVE~=\"ALL\"")}
                self.assertEqual(entfernen, {"WbEntfernen", "WbEntfernenAlles"})
                arten = {a["Action"]: int(a["Type"]) for a in t["CustomAction"] if a["Action"] not in entfernen}
                self.assertEqual(arten["WbOrdnerAngleichen"] & 0x3F, 2)
                self.assertEqual(arten["WbOrdnerAngleichen"] & 0x40, 0)
                aus_dem_ordner = sorted(a for a, typ in arten.items() if typ & 0x3F == 18)
                # (the prestart of A126 stands after WbOrdnerPruefen, which stands after --angleichen: test of the prestart)
                self.assertIn("WbEinrichten", aus_dem_ordner)
                for aktion in aus_dem_ordner:
                    self.assertGreater(folge[aktion], folge["WbOrdnerAngleichen"], aktion)
                self.assertLess(folge["InstallFiles"], folge["WbOrdnerAngleichen"])

    def test_tor_green_on_the_tables_of_the_build(self):
        self.assertEqual(self.bau.msi_tabellen_pruefen(msi_text(msi_tabellen(self.bau)), MSI_ZIELE, "0.1.0", "14.44.35211", MSI_LOCALDUMPS,
                                                       MSI_MANIFEST_SHA), [])
        t = msi_tabellen(self.bau)
        t["Property"][0]["Value"] = "0.1.0.0"
        self.assertEqual(self.tor(t), [])
        # a DrLocator without Depth (NULL)
        t = msi_tabellen(self.bau)
        t["DrLocator"][0]["Depth"] = ""
        self.assertEqual(self.tor(t), [])
        # the rows of the merge module in CreateFolder and MsiLockPermissionsEx do not count
        t = msi_tabellen(self.bau)
        t["CreateFolder"].append({"Directory_": f"System64Folder.{MSM_GUID}", "Component_": f"vcruntime140.dll_system_amd64.{MSM_GUID}"})
        t["MsiLockPermissionsEx"].append({"MsiLockPermissionsEx": f"L.{MSM_GUID}", "LockObject": f"System64Folder.{MSM_GUID}",
                                          "Table": "CreateFolder", "SDDLText": "D:(A;;FA;;;WD)", "Condition": ""})
        self.assertEqual(self.tor(t), [])
        # PURGE in SecureCustomProperties at any place, also alone
        for liste in ("PURGE", "WIX_UPGRADE_DETECTED;PURGE", "PURGE;EBENE_VORHANDEN"):
            with self.subTest(liste=liste):
                t = msi_tabellen(self.bau)
                t["Property"][2]["Value"] = liste
                self.assertEqual(self.tor(t), [])

    def test_tor_red_cases(self):
        def mit(aendern):
            t = msi_tabellen(self.bau)
            aendern(t)
            return t

        def dll_weg(t):
            t["File"] = [f for f in t["File"] if not f["File"].startswith("msvcp140_2.dll_amd64.")]

        def dll_alt(t):
            t["File"][0]["Version"] = "14.44.35210.0"

        def fremde_dll(t):
            t["File"].append(dict(t["File"][0], File=f"mfc140u.dll_amd64.{MSM_GUID}", FileName="mfc140u.dll"))

        def eigene_weg(t):
            t["File"] = [f for f in t["File"] if f["File"] != self.bau.msi_id("datei", "bin/wb.exe")]

        def eigene_doppelt(t):
            t["File"].append(dict([f for f in t["File"] if f["File"] == self.bau.msi_id("datei", "bin/wb.exe")][0], File="F_X", Sequence="1"))

        def manifest_frueh(t):
            m = [f for f in t["File"] if f["File"] == self.bau.msi_id("datei", "manifest.json")][0]
            m["Sequence"] = "3"

        def wix_im_baum(t):
            t["File"].append(dict([f for f in t["File"] if f["File"] == self.bau.msi_id("datei", "bin/wb.exe")][0], File="F_W",
                                  FileName="wix.exe", Sequence="0"))

        def ordner_unter_programdata(t, mit_komponente=False):
            # the old form before part B3: the level below CommonAppDataFolder, optionally with a component of its own
            t["Directory"] += [{"Directory": "CommonAppDataFolder", "Directory_Parent": "TARGETDIR", "DefaultDir": "."},
                               {"Directory": "DATENORDNER", "Directory_Parent": "CommonAppDataFolder", "DefaultDir": "abcdefgh|agent-workbench"}]
            if mit_komponente:
                t["Component"].append({"Component": "C_P", "ComponentId": "{00000000-0000-0000-0000-000000000001}",
                                       "Directory_": "DATENORDNER", "Attributes": "256", "Condition": "", "KeyPath": ""})

        def lauf_create_folder(t):
            ordner_unter_programdata(t, mit_komponente=True)
            t["CreateFolder"].append({"Directory_": "DATENORDNER", "Component_": "C_P"})

        def lauf_liste(t):
            # a list alone, on a folder of the product: every own row of MsiLockPermissionsEx is red
            t["MsiLockPermissionsEx"].append({"MsiLockPermissionsEx": "L_X", "LockObject": "INSTALLFOLDER", "Table": "CreateFolder",
                                              "SDDLText": "O:BAG:SYD:P(A;OICI;FA;;;SY)", "Condition": ""})

        def lauf_create_folder_im_produkt(t):
            # a second CreateFolder of the product folder, with a component of a file (the list of the folder stays)
            t["CreateFolder"].append({"Directory_": "INSTALLFOLDER", "Component_": self.bau.msi_id("komponente", "manifest.json")})

        def suche_weg(t):
            t["AppSearch"] = t["AppSearch"][:1]

        def suche_anderer_pfad(t):
            t["DrLocator"][0]["Path"] = "[ProgramFiles64Folder]agent-workbench"

        def bedingung_ohne_upgrade(t):
            t["LaunchCondition"][1]["Condition"] = "Installed OR NOT " + self.bau.EBENE_EIGENSCHAFT

        def datei_unter_programdata(t):
            ordner_unter_programdata(t, mit_komponente=True)
            t["File"].append({"File": "F_P", "Component_": "C_P", "FileName": "lauf.json", "FileSize": "1", "Version": "", "Language": "",
                              "Attributes": "512", "Sequence": "0"})

        faelle = {
            "msi_wix_binary": lambda t: t.__setitem__("Binary", [{"Name": "Wix4UtilCA_X64"}]),
            "msi_modul": lambda t: t.__setitem__("ModuleSignature", []),
            "msi_modul ": lambda t: t["ModuleSignature"][0].__setitem__("Version", "14.43"),
            "msi_modul  ": lambda t: t["ModuleSignature"].append(dict(t["ModuleSignature"][0])),
            "msi_modul   ": lambda t: t["ModuleSignature"][0].__setitem__("ModuleID", "Microsoft_VC142_CRT_x64." + MSM_GUID),
            "msi_modul_dateien": dll_weg,
            "msi_modul_dateien ": dll_alt,
            "msi_modul_dateien  ": fremde_dll,
            "msi_datei_fehlt": eigene_weg,
            "msi_datei_doppelt": eigene_doppelt,
            "msi_manifest_nicht_letzt": manifest_frueh,
            "msi_wix_datei": wix_im_baum,
            "msi_lauf": lauf_create_folder,
            "msi_lauf ": ordner_unter_programdata,
            "msi_lauf  ": datei_unter_programdata,
            "msi_lauf   ": lauf_liste,
            "msi_lauf    ": lauf_create_folder_im_produkt,
            # the list of the product folder (decision of the orchestrator, 05.12.2026): missing, wrong, second, conditional
            "msi_ordnerrechte": lambda t: t.__setitem__("MsiLockPermissionsEx", []),
            "msi_ordnerrechte ": lambda t: t.pop("MsiLockPermissionsEx"),
            "msi_ordnerrechte  ": lambda t: (t.pop("CreateFolder"), t.pop("MsiLockPermissionsEx")),
            "msi_ordnerrechte   ": lambda t: t["MsiLockPermissionsEx"][0].__setitem__(
                "SDDLText", "D:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;0x1301bf;;;AU)"),
            "msi_ordnerrechte    ": lambda t: t["MsiLockPermissionsEx"][0].__setitem__(
                "SDDLText", "O:BAG:SYD:(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;0x1200a9;;;BU)(A;OICI;0x1200a9;;;OW)(A;OICI;0x1200a9;;;AC)(A;OICI;0x1200a9;;;S-1-15-2-2)"),
            # the list of 05.12.2026 before point 3 (without OW) and without the owner
            "msi_ordnerrechte         ": lambda t: t["MsiLockPermissionsEx"][0].__setitem__("SDDLText", "D:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;0x1200a9;;;BU)"),
            "msi_ordnerrechte          ": lambda t: t["MsiLockPermissionsEx"][0].__setitem__(
                "SDDLText", "D:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;0x1200a9;;;BU)(A;OICI;0x1200a9;;;OW)(A;OICI;0x1200a9;;;AC)(A;OICI;0x1200a9;;;S-1-15-2-2)"),
            "msi_ordnerrechte           ": lambda t: t["MsiLockPermissionsEx"][0].__setitem__(
                "SDDLText", "O:BUG:SYD:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;0x1200a9;;;BU)(A;OICI;0x1200a9;;;OW)(A;OICI;0x1200a9;;;AC)(A;OICI;0x1200a9;;;S-1-15-2-2)"),
            # the list of 05.12.2026 (without the entries of the app containers), and the list without one of them (decision of the
            # orchestrator, 11.12.2026)
            "msi_ordnerrechte            ": lambda t: t["MsiLockPermissionsEx"][0].__setitem__("SDDLText", "O:BAG:SYD:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;0x1200a9;;;BU)(A;OICI;0x1200a9;;;OW)"),
            "msi_ordnerrechte             ": lambda t: t["MsiLockPermissionsEx"][0].__setitem__(
                "SDDLText", self.bau.ORDNER_RECHTE.replace("(A;OICI;0x1200a9;;;AC)", "")),
            "msi_ordnerrechte              ": lambda t: t["MsiLockPermissionsEx"][0].__setitem__(
                "SDDLText", self.bau.ORDNER_RECHTE.replace("(A;OICI;0x1200a9;;;S-1-15-2-2)", "")),
            # the existing product folder (OPEN 05.12.b point 1): a search missing, at another path, deeper, or the condition missing
            "msi_ordner_vorhanden": lambda t: t.__setitem__("DrLocator", [d for d in t["DrLocator"]
                                                                           if d["Signature_"] != self.bau.ORDNER_EIGEN_SUCHE]),
            "msi_ordner_vorhanden ": lambda t: [d for d in t["DrLocator"] if d["Signature_"] == self.bau.ORDNER_STANDARD_SUCHE][0]
            .__setitem__("Path", "[ProgramFilesFolder]agent-workbench"),
            "msi_ordner_vorhanden  ": lambda t: [d for d in t["DrLocator"] if d["Signature_"] == self.bau.ORDNER_EIGEN_SUCHE][0]
            .__setitem__("Depth", "1"),
            "msi_ordner_vorhanden   ": lambda t: t.__setitem__("LaunchCondition", [b for b in t["LaunchCondition"]
                                                                                  if b["Condition"] != self.bau.ORDNER_BEDINGUNG]),
            "msi_ordner_vorhanden    ": lambda t: [b for b in t["LaunchCondition"] if b["Condition"] == self.bau.ORDNER_BEDINGUNG][0]
            .__setitem__("Condition", "Installed OR NOT ORDNER_STANDARD_VORHANDEN"),
            "msi_ebene_suche   ": lambda t: t["AppSearch"].pop(),
            "msi_ordnerrechte     ": lambda t: t["MsiLockPermissionsEx"][0].__setitem__("Condition", "NOT Installed"),
            "msi_ordnerrechte      ": lambda t: t["MsiLockPermissionsEx"][0].__setitem__("LockObject", self.bau.msi_id("ordner", "bin/")),
            "msi_ordnerrechte       ": lambda t: [k for k in t["Component"] if k["Component"] == self.bau.msi_id("komponente", "ordnerrechte:installfolder")][0].__setitem__(
                "Condition", "1"),
            "msi_ordnerrechte        ": lambda t: t["MsiLockPermissionsEx"].append(
                dict(t["MsiLockPermissionsEx"][0], MsiLockPermissionsEx="pexZwei")),
            "msi_lauf     ": lambda t: t["MsiLockPermissionsEx"].append(
                dict(t["MsiLockPermissionsEx"][0], MsiLockPermissionsEx="pexDaten", SDDLText="D:P(A;OICI;FA;;;WD)")),
            "msi_ebene_suche": suche_weg,
            "msi_ebene_suche ": suche_anderer_pfad,
            "msi_ebene_suche  ": lambda t: t.__setitem__("DrLocator", t["DrLocator"] * 2),
            "msi_ebene_bedingung": bedingung_ohne_upgrade,
            "msi_ebene_bedingung ": lambda t: t["Upgrade"].pop(0),
            "msi_ebene_bedingung  ": lambda t: t["LaunchCondition"][1].__setitem__("Description", "x"),
            # the mark of a kept level (decision of the orchestrator, 18.12.2026): the condition without it, its search at the level
            # itself, deeper, or missing
            "msi_ebene_bedingung   ": lambda t: t["LaunchCondition"][1].__setitem__(
                "Condition", "Installed OR WIX_UPGRADE_DETECTED OR NOT EBENE_VORHANDEN"),
            "msi_ebene_suche    ": lambda t: [d for d in t["DrLocator"] if d["Signature_"] == "EbeneBehaltenSuche"][0].__setitem__(
                "Path", "[CommonAppDataFolder]agent-workbench"),
            "msi_ebene_suche     ": lambda t: [d for d in t["DrLocator"] if d["Signature_"] == "EbeneBehaltenSuche"][0].__setitem__(
                "Depth", "1"),
            "msi_ebene_suche      ": lambda t: t.__setitem__("DrLocator", [d for d in t["DrLocator"]
                                                                            if d["Signature_"] != "EbeneBehaltenSuche"]),
            "msi_ebene_suche       ": lambda t: t.__setitem__("AppSearch", [a for a in t["AppSearch"]
                                                                            if a["Signature_"] != "EbeneBehaltenSuche"]),
            "msi_custom_action": lambda t: t["CustomAction"].append({"Action": "Eigen", "Type": "1", "Source": "x", "Target": "y"}),
            "msi_custom_action ": lambda t: t["CustomAction"][0].__setitem__("Type", "34"),
            "msi_dienst": lambda t: t.__setitem__("ServiceInstall", [{"ServiceInstall": "wb", "Name": "wb-halter"}]),
            "msi_dienst_konto": lambda t: [r for r in t["ServiceInstall"] if r["Name"] == "wb-helfer"][0].__setitem__(
                "StartName", "NT SERVICE\\wb-helfer"),
            "msi_form ": lambda t: t.pop("LaunchCondition"),
            "msi_version": lambda t: t["Property"][0].__setitem__("Value", "0.2.0"),
            "msi_version ": lambda t: t["Property"][1].__setitem__("Value", "{00000000-0000-0000-0000-000000000000}"),
            "msi_purge_sicher": lambda t: t["Property"].pop(2),
            "msi_purge_sicher ": lambda t: t["Property"][2].__setitem__("Value", "EBENE_VORHANDEN;WIX_UPGRADE_DETECTED"),
            "msi_purge_sicher  ": lambda t: t["Property"][2].__setitem__("Value", "PURGEN;XPURGE;purge"),
            "msi_purge_sicher   ": lambda t: t["Property"][2].__setitem__("Value", ""),
            "msi_form": lambda t: t.pop("AppSearch"),
        }
        for name, aendern in faelle.items():
            with self.subTest(fall=name):
                self.assertIn(name.strip(), self.tor(mit(aendern)))
        self.assertIn("msi_datei_fremd", self.tor(msi_tabellen(self.bau, MSI_ZIELE + ("bin/extra.exe",))))
        self.assertIn("msi_datei_fehlt", self.tor(msi_tabellen(self.bau), MSI_ZIELE + ("bin/extra.exe",)))
        self.assertIn("msi_modul", self.tor(msi_tabellen(self.bau), fassung="14.45.1"))
        for kaputt in ("", "#msi-tabellen 1\n", "#msi-tabellen 2\n#ende\n", msi_text(msi_tabellen(self.bau)).replace("#ende\n", ""),
                       msi_text(msi_tabellen(self.bau)).replace("\t512\t", "\t512\tzuviel\t", 1)):
            with self.subTest(kaputt=kaputt[:30]):
                self.assertEqual(self.tor_text(kaputt), ["msi_form"])

    def tor_text(self, text):
        return [c for c, _ in self.bau.msi_tabellen_pruefen(text, MSI_ZIELE, "0.1.0", "14.44.35211", MSI_LOCALDUMPS, MSI_MANIFEST_SHA)]

    def test_tor_constants_match_the_list_of_the_merge_module(self):
        self.assertEqual(set(MSM_DLL), set(self.bau.CRT_MSM_DLL))
        zeile = self.bau.mergemodul_lesen(RUST)
        self.assertTrue(zeile["fassung"].startswith(self.bau.MSM_SIGNATUR_FASSUNG + "."))
        self.assertEqual(self.bau.CRT_DLL_FASSUNG, zeile["fassung"] + ".0")

    def test_msi_tor_command(self):
        tab = os.path.join(self.ordner, "tabellen.txt")
        ziele = sorted(self.arten)
        # the row of --angleichen carries the sha256 of manifest.json of the staged tree, which msi-tor reads
        sha = self.bau.manifest_sha256(self.stufe)
        with open(tab, "w", encoding="utf-8") as f:
            f.write(msi_text(msi_tabellen(self.bau, ziele, localdumps=self.bau.localdumps_schluessel(RUST), manifest_sha=sha)))
        r = self.lauf("msi-tor", "--rust", RUST, "--stufe", self.stufe, "--version", "0.1.0", "--tabellen", tab)
        self.assertEqual((r.returncode, r.stdout), (0, "msi-tor: gruen\n"), r.stderr)
        # the gate expects the way of the build: the default reinstallmode, or keiner when the build used it
        r = self.lauf("msi-tor", "--rust", RUST, "--stufe", self.stufe, "--version", "0.1.0", "--tabellen", tab, "--ersatzweg", "reinstallmode")
        self.assertEqual((r.returncode, r.stdout), (0, "msi-tor: gruen\n"), r.stderr)
        r = self.lauf("msi-tor", "--rust", RUST, "--stufe", self.stufe, "--version", "0.1.0", "--tabellen", tab, "--ersatzweg", "keiner")
        self.assertEqual(r.returncode, 65)
        self.assertTrue(r.stderr.startswith("paket.msi_ersatzweg:"), r.stderr)
        with open(tab, "w", encoding="utf-8") as f:
            f.write(msi_text(msi_tabellen(self.bau, ziele, localdumps=self.bau.localdumps_schluessel(RUST))))
        r = self.lauf("msi-tor", "--rust", RUST, "--stufe", self.stufe, "--version", "0.1.0", "--tabellen", tab)
        self.assertEqual(r.returncode, 65)
        self.assertTrue(r.stderr.startswith("paket.msi_custom_action:"), r.stderr)
        with open(tab, "w", encoding="utf-8") as f:
            f.write(msi_text(msi_tabellen(self.bau, ziele[1:], localdumps=self.bau.localdumps_schluessel(RUST), manifest_sha=sha)))
        r = self.lauf("msi-tor", "--rust", RUST, "--stufe", self.stufe, "--version", "0.1.0", "--tabellen", tab)
        self.assertEqual(r.returncode, 65)
        self.assertTrue(r.stderr.startswith("paket.msi_datei_fehlt:"), r.stderr)

    def stufen_quellen(self):
        """A work tree and the folders of the programs for stufen-windows. Every program of the positive list is a PE32+ file: the msvc
        programs with the imports of the merge module (DYNAMISCH, as stufe_schreiben), the gnu program with the imports of its target
        (GNU_GEMESSEN). Returns (rust, bindir, bindir_gnu, positiv, gnu) with gnu {target: bytes of the gnu program}."""
        rust = os.path.join(self.ordner, "rust")
        shutil.copytree(os.path.join(RUST, "paket"), os.path.join(rust, "paket"))
        shutil.copytree(os.path.join(RUST, "spec", "paket"), os.path.join(rust, "spec", "paket"))
        huellen_kopieren(rust)
        os.makedirs(os.path.join(rust, "sbom"))
        bindir = os.path.join(self.ordner, "bin")
        bindir_gnu = os.path.join(self.ordner, "bin-gnu")
        os.makedirs(bindir)
        os.makedirs(bindir_gnu)
        positiv = self.bau.positiv_zeilen(lesen(os.path.join(RUST, "paket", "windows-x64", "lieferumfang.txt")))
        gnu = {}
        for _, z, q in positiv:
            if q.startswith("datei:") and not q.startswith(("datei:paket/", "datei:spec/paket/")):
                # a file of the work tree outside the copied folders (the notice of the fonts of the window), copied unchanged
                quelle = q[len("datei:"):]
                os.makedirs(os.path.dirname(os.path.join(rust, *quelle.split("/"))), exist_ok=True)
                shutil.copy(os.path.join(RUST, *quelle.split("/")), os.path.join(rust, *quelle.split("/")))
            if q.startswith("bin:"):
                programm = q.split(":")[2]
                with open(os.path.join(bindir, programm + ".exe"), "wb") as f:
                    f.write(pe(CrtMergeModule.DYNAMISCH))
                if self.bau.programm_ziel(programm) == "x86_64-pc-windows-gnu":
                    # the gnu build lies in its own folder; the file of the msvc folder with the same name must not be staged
                    gnu[z] = pe(CrtZielJeProgramm.GNU_GEMESSEN)
                    with open(os.path.join(bindir_gnu, programm + ".exe"), "wb") as f:
                        f.write(gnu[z])
                with open(os.path.join(rust, "sbom", q.split(":")[1] + ".cdx.json"), "w", encoding="utf-8") as f:
                    json.dump(SBOM, f)
        return rust, bindir, bindir_gnu, positiv, gnu

    def test_stufen_windows_stages_the_positive_list_and_feeds_wxs(self):
        rust, bindir, bindir_gnu, positiv, gnu = self.stufen_quellen()
        self.assertEqual(list(gnu), ["bin/modellweg.exe"], "the one program of the table PROGRAMM_ZIELE")
        stufe = os.path.join(self.ordner, "stufe-w")
        r = self.lauf("stufen-windows", "--rust", rust, "--bindir", bindir, "--bindir-gnu", bindir_gnu, "--stufe", stufe, "--version", "0.1.0")
        self.assertEqual(r.returncode, 65, r.stderr)
        self.assertTrue(r.stderr.startswith("paket.quelle_fehlt:"), r.stderr)
        # without --bindir-gnu the build stops before staging, also as a scaffold, although the msvc folder holds a file of that name
        # (never the file of the other folder; the MSI without the service ended with 1603 at the installation)
        for geruest in ((), ("--geruest",)):
            with self.subTest(geruest=geruest):
                r = self.lauf("stufen-windows", "--rust", rust, "--bindir", bindir, "--stufe", stufe, "--version", "0.1.0", *geruest)
                self.assertEqual(r.returncode, 65, r.stderr)
                self.assertTrue(r.stderr.startswith("paket.bindir_gnu_fehlt:"), r.stderr)
                self.assertIn("bin/modellweg.exe <- bin:modellweg:modellweg", r.stderr)
                self.assertFalse(os.path.exists(stufe))
        r = self.lauf("stufen-windows", "--rust", rust, "--bindir", bindir, "--bindir-gnu", bindir_gnu, "--stufe", stufe, "--version", "0.1.0",
                      "--geruest")
        self.assertEqual(r.returncode, 0, r.stderr)
        bericht = json.loads(r.stdout)
        # Every mandatory file of the Windows manifest has a line with a bin: or erzeugt: source, so leaving out the foreign files
        # (bun and its licence texts, none of them mandatory) gives a valid manifest.
        self.assertEqual(bericht["manifest_code"], "gueltig")
        self.assertTrue(bericht["fehlend"])
        self.assertTrue(all(f["quelle"].startswith("fremd") for f in bericht["fehlend"]), bericht["fehlend"])
        m = json.loads(lesen(os.path.join(stufe, "manifest.json")))
        self.assertEqual((m["plattform"], m["bau"], m["merkmale"]), ("windows-x64", "test", ["geruest"]))
        erwartet = sorted(z for _, z, q in positiv if not q.startswith("fremd"))
        self.assertEqual(sorted(d["pfad"] for d in m["dateien"]), erwartet)
        self.assertEqual(self.bau.baum_dateien(stufe), sorted(erwartet + ["manifest.json"]))
        for z, inhalt in gnu.items():
            with open(os.path.join(stufe, *z.split("/")), "rb") as f:
                self.assertEqual(f.read(), inhalt, "the gnu program comes from --bindir-gnu")
        # the shells of pi and opencode (lines eigen:, gate and recall) lie in the tree with the sha256 of their lines
        eigene = {z: q.rsplit(":", 1)[1] for _, z, q in positiv if q.startswith("eigen:")}
        self.assertEqual(set(eigene), set(self.bau.EIGEN_ZIELE["windows-x64"]))
        self.assertEqual({d["pfad"]: d["sha256"] for d in m["dateien"] if d["pfad"] in eigene}, eigene)
        aus = os.path.join(self.ordner, "w.wxs")
        r = self.lauf("wxs", "--rust", rust, "--stufe", stufe, "--version", "0.1.0", "--aus", aus, "--geruest")
        self.assertEqual(r.returncode, 0, r.stderr)
        for ziel in erwartet:
            self.assertEqual(lesen(aus).count("$(var.Stufe)\\" + ziel.replace("/", "\\") + "\""), 1, ziel)
        # The scaffold leaves out only the lines fremd:. A missing own program or service stops it too (delivery build: quelle_fehlt,
        # see above): a missing msvc program, the missing gnu program (a service), a missing service of msvc.
        quelle = {z: q for _, z, q in positiv}
        for ziel, ordner, code in (("bin/wb.exe", bindir, "paket.programm_fehlt:"), ("bin/modellweg.exe", bindir_gnu, "paket.dienst_fehlt:"),
                                   ("lib/wb-halter.exe", bindir, "paket.dienst_fehlt:")):
            with self.subTest(ziel=ziel):
                exe = os.path.join(ordner, quelle[ziel].split(":")[2] + ".exe")
                os.rename(exe, exe + ".weg")
                stufe = os.path.join(self.ordner, "stufe-w-ohne-" + os.path.basename(ziel))
                try:
                    r = self.lauf("stufen-windows", "--rust", rust, "--bindir", bindir, "--bindir-gnu", bindir_gnu, "--stufe", stufe,
                                  "--version", "0.1.0", "--geruest")
                finally:
                    os.rename(exe + ".weg", exe)
                self.assertEqual(r.returncode, 65, r.stderr)
                self.assertTrue(r.stderr.startswith(code), r.stderr)
                self.assertIn(ziel, r.stderr)
                self.assertEqual(r.stdout, "")
                self.assertFalse(os.path.exists(stufe))
        # complete again: the same scaffold stages as before
        r = self.lauf("stufen-windows", "--rust", rust, "--bindir", bindir, "--bindir-gnu", bindir_gnu, "--stufe", stufe, "--version", "0.1.0",
                      "--geruest")
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertEqual(json.loads(r.stdout)["manifest_code"], "gueltig")

    def test_stufen_windows_runs_the_crt_check_and_leaves_no_red_stage(self):
        # the check of befehl_msi (crt_pruefen over the staged programs) runs in stufen-windows too, before the manifest (decision of
        # the orchestrator, 12.12.2026): a red program gives 65 with paket.<code> and no stage; a clean tree stays green
        rust, bindir, bindir_gnu, positiv, gnu = self.stufen_quellen()
        quelle = {z: q for _, z, q in positiv}
        stufe = os.path.join(self.ordner, "stufe-crt")
        msvc = os.path.join(bindir, quelle["bin/wb.exe"].split(":")[2] + ".exe")
        ziel_gnu = os.path.join(bindir_gnu, quelle["bin/modellweg.exe"].split(":")[2] + ".exe")
        gruen_msvc, gruen_gnu = pe(CrtMergeModule.DYNAMISCH), pe(CrtZielJeProgramm.GNU_GEMESSEN)
        roter_fall = (
            (msvc, pe(CrtMergeModule.DYNAMISCH + ("fremd.dll",)), "paket.crt_fremd_dll: ", "fremd.dll"),
            (ziel_gnu, pe(CrtZielJeProgramm.GNU_GEMESSEN + ("libgcc_s_seh-1.dll",)), "paket.crt_gnu_laufzeit: ", "libgcc_s_seh-1.dll"),
        )
        for pfad, roh, code, dll in roter_fall:
            with self.subTest(dll=dll):
                with open(pfad, "wb") as f:
                    f.write(roh)
                r = self.lauf("stufen-windows", "--rust", rust, "--bindir", bindir, "--bindir-gnu", bindir_gnu, "--stufe", stufe,
                              "--version", "0.1.0", "--geruest")
                self.assertEqual(r.returncode, 65, r.stderr)
                self.assertTrue(r.stderr.startswith(code), r.stderr)
                self.assertIn(dll, r.stderr)
                self.assertEqual(r.stdout, "")
                self.assertFalse(os.path.exists(stufe), "a red stage is removed, also its manifest")
        # counter-case: the same tree with the clean programs is green and writes the manifest
        with open(msvc, "wb") as f:
            f.write(gruen_msvc)
        with open(ziel_gnu, "wb") as f:
            f.write(gruen_gnu)
        r = self.lauf("stufen-windows", "--rust", rust, "--bindir", bindir, "--bindir-gnu", bindir_gnu, "--stufe", stufe,
                      "--version", "0.1.0", "--geruest")
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertTrue(os.path.isfile(os.path.join(stufe, "manifest.json")))

    def test_powershell_script_writes_the_form_of_the_gate(self):
        text = lesen(os.path.join(HIER, "windows-x64", "msi-tabellen.ps1"))
        for marke in ("'#msi-tabellen 1'", "'#ende'", "'#fehlt'", "'#tabelle'", "WindowsInstaller.Installer", "UTF8Encoding($false)"):
            self.assertIn(marke, text)
        for tabelle, spalten in SPALTEN_MSI.items():
            zeile = [z for z in text.split("\n") if z.strip().startswith(f"'{tabelle}'")]
            self.assertEqual(len(zeile), 1, tabelle)
            self.assertEqual(re.findall(r"'([A-Za-z_]+)'", zeile[0].split("=", 1)[1]), list(spalten), tabelle)
        for t in self.bau.MSI_PFLICHT_TABELLEN:
            self.assertIn(t, SPALTEN_MSI)
        # after a failed OpenView the script names the columns of the table from _Columns in one line, without values
        self.assertIn("FROM `_Columns` WHERE `Table` = ", text)
        fang = text[text.index("nicht lesbar: $($_.Exception.Message)\")"):]
        self.assertIn("Spalten von $tabelle laut _Columns: $(Get-Spaltennamen $datenbank $tabelle)", fang.split("exit 5")[0])
        namen = set(re.findall(r"\$([A-Za-z_][A-Za-z0-9_]*)", text)) - {"true", "false", "null", "_", "ErrorActionPreference"}
        klein = [n.lower() for n in namen]
        self.assertEqual(sorted(n for n in namen if klein.count(n.lower()) > 1), [], "variable names that differ only in case")
        self.assertNotIn("<<", text)


class Huellen(unittest.TestCase):
    """The cases G-21 and G-22 of the contract rust/spec/gate (sections 9 and 11) against the real shells rust/huellen/pi/wb-gate.js and
    rust/huellen/opencode/wb-gate.js, run by rust/huellen/test/faelle.mjs under Node (the JavaScript runtime of the build, never of the
    product). A missing `node` is red, never skipped. POSIX only: the stand-in of the gate is a shell script."""

    FAELLE = os.path.join(RUST, "spec", "gate", "faelle")
    TREIBER = os.path.join(RUST, "huellen", "test", "faelle.mjs")

    def lauf(self, fall, huelle):
        node = shutil.which("node")
        self.assertIsNotNone(node, "node is missing: the cases G-21 and G-22 need the JavaScript runtime of the build")
        with tempfile.TemporaryDirectory(prefix="wb-huellen-test-") as kratz:
            r = subprocess.run([node, self.TREIBER, os.path.join(self.FAELLE, fall), os.path.join(RUST, "huellen", huelle, "wb-gate.js"), kratz],
                               capture_output=True, text=True, check=False, timeout=120)
        zeilen = [json.loads(z) for z in r.stdout.splitlines() if z.startswith("{")]
        return r, zeilen

    def pruefen(self, fall, huelle, nummer):
        r, zeilen = self.lauf(fall, huelle)
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        proben = [z for z in zeilen if z["art"] == "probe"]
        namen = [p["name"] for p in json.loads(lesen(os.path.join(self.FAELLE, fall)))["proben"]]
        self.assertEqual([p["name"] for p in proben], namen)
        self.assertEqual(len(namen), 7)
        self.assertTrue(all(p["gut"] and p["fall"] == nummer for p in proben), proben)
        zusatz = {z["name"]: z for z in zeilen if z["art"] == "zusatz"}
        self.assertEqual(sorted(zusatz), ["eingabe-gleich", "rc-1-mit-erlaubt", "schleife-blockiert", "start-blockiert"])
        self.assertTrue(all(z["gut"] for z in zusatz.values()), zusatz)
        self.assertTrue(zusatz["start-blockiert"]["messbar"], "under Node the wrapped start must reach the shell")
        self.assertEqual(zeilen[-1], {"art": "ende", "fall": nummer, "laufzeit": zeilen[-1]["laufzeit"], "rot": 0})

    def test_g21_the_shell_of_pi_is_fail_closed(self):
        self.pruefen("g-21.json", "pi", "G-21")

    def test_g22_the_shell_of_opencode_is_fail_closed(self):
        self.pruefen("g-22.json", "opencode", "G-22")

    def test_the_core_is_the_same_in_both_shells(self):
        kerne = []
        for h in ("pi", "opencode"):
            text = lesen(os.path.join(RUST, "huellen", h, "wb-gate.js"))
            a = text.index("// ---- core: the same bytes in both shells")
            b = text.index("// ---- end of the core ----")
            kerne.append(text[a:b])
        self.assertEqual(kerne[0], kerne[1])

    def test_the_contracts_name_the_sha256_of_each_shell(self):
        # contract gate, section 9, and contract paket, "Quellenform eigen:": a changed shell changes its lines and both tables
        gate = lesen(os.path.join(RUST, "spec", "gate", "README.md"))
        abschnitt = gate[gate.index("## 9. Hüllen für pi und opencode"):gate.index("## 10. ")]
        paket = lesen(os.path.join(RUST, "spec", "paket", "README.md"))
        for h in ("pi", "opencode"):
            sha = self.bau_sha(os.path.join(RUST, "huellen", h, "wb-gate.js"))
            with self.subTest(huelle=h):
                self.assertIn(sha, abschnitt)
                self.assertIn(sha, paket)
                for plattform in ("windows-x64", "ubuntu-26.04-x64"):
                    self.assertIn(f"eigen:huellen/{h}/wb-gate.js:{sha}", eigene_zeilen(plattform))

    @staticmethod
    def bau_sha(pfad):
        with open(pfad, "rb") as f:
            return hashlib.sha256(f.read()).hexdigest()

    def test_a_shell_that_allows_on_its_own_is_caught(self):
        # counter-probe on a copy: a shell that allows without asking the gate makes G-21 red
        text = lesen(os.path.join(RUST, "huellen", "pi", "wb-gate.js"))
        falsch = text.replace("return code === null ? undefined : { block: true, reason: code };", "return undefined;")
        self.assertNotEqual(falsch, text)
        with tempfile.TemporaryDirectory(prefix="wb-huellen-gegen-") as d:
            os.makedirs(os.path.join(d, "pi"))
            with open(os.path.join(d, "pi", "wb-gate.js"), "w", encoding="utf-8") as f:
                f.write(falsch)
            node = shutil.which("node")
            self.assertIsNotNone(node)
            r = subprocess.run([node, self.TREIBER, os.path.join(self.FAELLE, "g-21.json"), os.path.join(d, "pi", "wb-gate.js"), d],
                               capture_output=True, text=True, check=False, timeout=120)
        self.assertEqual(r.returncode, 1, r.stdout)

    MARKE = os.path.join(RUST, "huellen", "test", "marke.mjs")
    MARKE_PROBEN = ["gelegt", "einhaengen-scheitert", "ohne-wert", "form-gross", "form-kurz", "form-lang", "form-pfad", "form-zeile",
                    "besteht-datei", "besteht-ordner", "nur-umgebung", "anderes-system", "ohne-vorlader", "mit-vorlader",
                    *(f"ohne-vorlader-form-{i}" for i in range(1, 10))]

    def marke(self, huelle):
        node = shutil.which("node")
        self.assertIsNotNone(node, "node is missing: the mark of the shell of pi needs the JavaScript runtime of the build")
        with tempfile.TemporaryDirectory(prefix="wb-huellen-marke-") as kratz:
            r = subprocess.run([node, self.MARKE, huelle, kratz], capture_output=True, text=True, check=False, timeout=60)
        return r, [json.loads(z) for z in r.stdout.splitlines() if z.startswith("{")]

    def test_the_shell_of_pi_lays_its_mark_only_after_pi_took_the_handler(self):
        # contract start, step 8 under Windows: the mark of loading, and nothing without a good value or over an entry that stands
        r, zeilen = self.marke(os.path.join(RUST, "huellen", "pi", "wb-gate.js"))
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        proben = {z["name"]: z for z in zeilen if z["art"] == "probe"}
        self.assertEqual(sorted(proben), sorted(self.MARKE_PROBEN))
        self.assertTrue(all(p["gut"] for p in proben.values()), proben)
        self.assertEqual(zeilen[-1], {"art": "ende", "laufzeit": zeilen[-1]["laufzeit"], "rot": 0})

    def test_a_mark_before_the_handler_is_caught(self):
        # counter-probe on a copy: a shell that lays its mark before pi took the handler makes the mark red
        text = lesen(os.path.join(RUST, "huellen", "pi", "wb-gate.js"))
        kopf = "export default function (pi) {\n"
        falsch = text.replace("  markeLegen();\n}", "}").replace(kopf, kopf + "  markeLegen();\n")
        self.assertNotEqual(falsch, text)
        with tempfile.TemporaryDirectory(prefix="wb-huellen-marke-gegen-") as d:
            pfad = os.path.join(d, "wb-gate.js")
            with open(pfad, "w", encoding="utf-8") as f:
                f.write(falsch)
            r, zeilen = self.marke(pfad)
        self.assertEqual(r.returncode, 1, r.stdout)
        rot = sorted(z["name"] for z in zeilen if z["art"] == "probe" and not z["gut"])
        self.assertEqual(rot, ["einhaengen-scheitert", "gelegt"])

    VORLADER = os.path.join(RUST, "huellen", "test", "vorlader.mjs")
    VORLADER_PROBEN = ["ein-stueck", "zwei-stuecke", "einzeln", "zu-kurz", "zu-lang", "gross", "leer", "anderer-fehler", "null-bytes",
                       "schliessen-scheitert", "ohne-ffi", "ohne-kanal", *(f"form-{i}" for i in range(1, 10)), "linux", "linux-kurz"]

    def vorlader(self, datei):
        node = shutil.which("node")
        self.assertIsNotNone(node, "node is missing: the preloader of the shell of pi needs the JavaScript runtime of the build")
        r = subprocess.run([node, self.VORLADER, datei], capture_output=True, text=True, check=False, timeout=120)
        return r, [json.loads(z) for z in r.stdout.splitlines() if z.startswith("{")]

    def test_the_preloader_of_pi_reads_the_channel_of_both_systems(self):
        # contract start, marke-kanal.md, section 5: under Windows ReadFile up to the error 109, one CloseHandle, nothing after it
        r, zeilen = self.vorlader(os.path.join(RUST, "huellen", "pi", "wb-gate-vorlader.cjs"))
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        proben = {z["name"]: z for z in zeilen if z["art"] == "probe"}
        self.assertEqual(sorted(proben), sorted(self.VORLADER_PROBEN))
        self.assertTrue(all(p["gut"] for p in proben.values()), proben)

    def test_a_preloader_that_closes_twice_or_takes_any_error_as_the_end_is_caught(self):
        # counter-probes on copies: a second CloseHandle ends the process in the app container; an error is no end of the file
        text = lesen(os.path.join(RUST, "huellen", "pi", "wb-gate-vorlader.cjs"))
        lesende = ["anderer-fehler", "ein-stueck", "einzeln", "gross", "leer", "null-bytes", "schliessen-scheitert", "zu-kurz",
                   "zu-lang", "zwei-stuecke"]
        for alt, neu, soll in [
            ("    zu = k.CloseHandle(griff) !== 0;\n", "    zu = k.CloseHandle(griff) !== 0;\n    k.CloseHandle(griff);\n", lesende),
            ("k.GetLastError() === 109", "k.GetLastError() !== 0", ["anderer-fehler"]),
            ("return dateiende && zu ?", "return dateiende ?", ["schliessen-scheitert"]),
        ]:
            self.assertEqual(text.count(alt), 1, alt)
            with tempfile.TemporaryDirectory(prefix="wb-huellen-vorlader-gegen-") as d:
                pfad = os.path.join(d, "wb-gate-vorlader.cjs")
                with open(pfad, "w", encoding="utf-8") as f:
                    f.write(text.replace(alt, neu))
                r, zeilen = self.vorlader(pfad)
            self.assertEqual(r.returncode, 1, r.stdout)
            self.assertEqual(sorted(z["name"] for z in zeilen if z["art"] == "probe" and not z["gut"]), soll, alt)

    def test_the_shell_of_pi_keeps_the_line_of_the_pre_run(self):
        # Unix keeps its pre-run: the line wb-gate: geladen with --list-models stays (contract start, "Vorlauf"); since version 5
        # it carries the one-time value of the pre-run from the preloader (contract start, marke-kanal.md), and only a value of
        # 32 lower hex characters writes it
        text = lesen(os.path.join(RUST, "huellen", "pi", "wb-gate.js"))
        zeile = ('if (process.argv.includes("--list-models") && typeof marke === "string" && MARKE.test(marke)) {\n'
                 '  process.stderr.write(`wb-gate: geladen ${marke}\\n`);\n'
                 '}\n')
        self.assertEqual(text.count(zeile), 1)
        self.assertIn('const MARKE = /^[0-9a-f]{32}$/;\n', text)
        self.assertEqual(text.count("process.stderr.write("), 1, "the line is the only output of the shell on stderr")

    EINSTELLUNG = os.path.join(RUST, "huellen", "test", "einstellung.mjs")
    EINSTELLUNG_PROBEN = ["leer", "prefix", "pfad", "pfad-leer", "beide", "wirft", "kein-objekt-null", "kein-objekt-text",
                          "kein-objekt-nichts", "ohne-funktion", "anderes-werkzeug", "jeder-aufruf"]
    EINSTELLUNG_SPERREN = ["beide", "jeder-aufruf", "kein-objekt-nichts", "kein-objekt-null", "kein-objekt-text", "ohne-funktion",
                           "pfad", "pfad-leer", "prefix", "wirft"]

    def einstellung(self, huelle):
        node = shutil.which("node")
        self.assertIsNotNone(node, "node is missing: the check of the settings of pi needs the JavaScript runtime of the build")
        with tempfile.TemporaryDirectory(prefix="wb-huellen-einstellung-") as kratz:
            r = subprocess.run([node, self.EINSTELLUNG, huelle, kratz], capture_output=True, text=True, check=False, timeout=60)
        return r, [json.loads(z) for z in r.stdout.splitlines() if z.startswith("{")]

    def test_the_shell_of_pi_blocks_bash_while_the_settings_name_a_shell(self):
        # contract gate, section 9, version 4: shellCommandPrefix or shellPath in the settings pi holds (agent folder and working
        # folder merged) blocks every call of bash with gate.einstellung before the gate; any other tool still asks the gate
        r, zeilen = self.einstellung(os.path.join(RUST, "huellen", "pi", "wb-gate.js"))
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        proben = {z["name"]: z for z in zeilen if z["art"] == "probe"}
        self.assertEqual(sorted(proben), sorted(self.EINSTELLUNG_PROBEN))
        self.assertTrue(all(p["gut"] for p in proben.values()), proben)
        self.assertEqual(zeilen[-1], {"art": "ende", "laufzeit": zeilen[-1]["laufzeit"], "rot": 0})

    def test_a_shell_without_the_check_of_the_settings_is_caught(self):
        # counter-probe on a copy: the shell of version 3, which never reads the settings, lets bash run with shellPath set
        text = lesen(os.path.join(RUST, "huellen", "pi", "wb-gate.js"))
        pruefung = '    if (event.toolName === "bash" && !einstellungGut(pi)) return { block: true, reason: "gate.einstellung" };\n'
        self.assertEqual(text.count(pruefung), 1)
        with tempfile.TemporaryDirectory(prefix="wb-huellen-einstellung-gegen-") as d:
            pfad = os.path.join(d, "wb-gate.js")
            with open(pfad, "w", encoding="utf-8") as f:
                f.write(text.replace(pruefung, ""))
            r, zeilen = self.einstellung(pfad)
        self.assertEqual(r.returncode, 1, r.stdout)
        rot = sorted(z["name"] for z in zeilen if z["art"] == "probe" and not z["gut"])
        self.assertEqual(rot, self.EINSTELLUNG_SPERREN)


class HuellenRecall(unittest.TestCase):
    """The recall shells rust/huellen/pi/wb-recall.js and rust/huellen/opencode/wb-recall.js (contract rust/spec/brain-hooks, section 4.7),
    run by rust/huellen/test/recall.mjs under Node against a stand-in of such-mcp: success, deadline, crash, empty answer, garbage on
    stdout and a very large answer. Never a block, never a throw, never a decision about a tool call, one line on stderr on an error. A
    missing `node` is red, never skipped. POSIX only: the stand-in of such-mcp is a shell script."""

    TREIBER = os.path.join(RUST, "huellen", "test", "recall.mjs")
    PROBEN = ["erfolg", "kontext-null", "kontext-null-still", "kind-stderr-fremd", "leere-antwort", "muell", "ohne-zeilenende", "zwei-zeilen",
              "fremdes-feld", "kontext-zahl", "kontext-4001", "kontext-4000", "sehr-gross", "rc-1-mit-kontext", "rc-64", "absturz", "haengt",
              "fehlt", "eingabe-zu-gross", "leerer-prompt", "schleife-blockiert"]

    def lauf(self, harness, huelle):
        node = shutil.which("node")
        self.assertIsNotNone(node, "node is missing: the recall shells need the JavaScript runtime of the build")
        with tempfile.TemporaryDirectory(prefix="wb-recall-test-") as kratz:
            r = subprocess.run([node, self.TREIBER, harness, huelle, kratz], capture_output=True, text=True, check=False, timeout=180)
        return r, [json.loads(z) for z in r.stdout.splitlines() if z.startswith("{")]

    def pruefen(self, harness, letzte):
        r, zeilen = self.lauf(harness, os.path.join(RUST, "huellen", harness, "wb-recall.js"))
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        proben = [z for z in zeilen if z["art"] == "probe"]
        self.assertEqual([p["name"] for p in proben], self.PROBEN + [letzte])
        self.assertTrue(all(p["gut"] and p["harness"] == harness for p in proben), proben)
        self.assertEqual(zeilen[-1], {"art": "ende", "harness": harness, "laufzeit": zeilen[-1]["laufzeit"], "rot": 0})

    def test_the_recall_shell_of_pi_never_blocks(self):
        self.pruefen("pi", "lauf-ohne-prompt")

    def test_the_recall_shell_of_opencode_never_blocks(self):
        self.pruefen("opencode", "ohne-textteil")

    def test_the_core_is_the_same_in_both_recall_shells(self):
        kerne = []
        for h in ("pi", "opencode"):
            text = lesen(os.path.join(RUST, "huellen", h, "wb-recall.js"))
            a = text.index("// ---- core: the same bytes in both shells")
            b = text.index("// ---- end of the core ----")
            kerne.append(text[a:b])
        self.assertEqual(kerne[0], kerne[1])

    def test_the_contract_and_the_lines_name_the_sha256_of_each_recall_shell(self):
        # contract brain-hooks, section 4.7: a changed recall shell changes its lines in both positive lists and the table
        vertrag = lesen(os.path.join(RUST, "spec", "brain-hooks", "README.md"))
        abschnitt = vertrag[vertrag.index("### 4.7 Recall-Hüllen"):vertrag.index("## 5. ")]
        for h in ("pi", "opencode"):
            with open(os.path.join(RUST, "huellen", h, "wb-recall.js"), "rb") as f:
                sha = hashlib.sha256(f.read()).hexdigest()
            with self.subTest(huelle=h):
                self.assertIn(sha, abschnitt)
                for plattform in ("windows-x64", "ubuntu-26.04-x64"):
                    self.assertIn(f"eigen:huellen/{h}/wb-recall.js:{sha}", eigene_zeilen(plattform))

    def test_the_recall_shells_never_touch_a_tool_call(self):
        # the recall shell has no hook on tool calls and no block; the gate shell decides those (contract gate, E2)
        for h, verboten in (("pi", ("tool_call", "block")), ("opencode", ("tool.execute", "throw "))):
            text = lesen(os.path.join(RUST, "huellen", h, "wb-recall.js"))
            code = "\n".join(z for z in text.split("\n") if not z.lstrip().startswith("//"))
            for wort in verboten:
                self.assertNotIn(wort, code, (h, wort))

    def test_shells_that_break_the_rules_are_caught(self):
        # counter-probes on copies: a shell that throws, one that blocks and one that passes a context without asking make the cases red
        text = lesen(os.path.join(RUST, "huellen", "pi", "wb-recall.js"))
        falsche = {
            "wirft": text.replace("      if (kontext === null) return undefined;\n", "      if (kontext === null) throw new Error(\"x\");\n"),
            "sperrt": text.replace("      if (kontext === null) return undefined;\n", "      if (kontext === null) return { block: true };\n"),
            "ohne-pruefung": text.replace("if (kontext === undefined) return aus(null, \"brain.huelle_antwort\");",
                                          "if (kontext === undefined) return aus(String(stdout), null);"),
        }
        for name, falsch in falsche.items():
            with self.subTest(falsch=name):
                self.assertNotEqual(falsch, text)
                with tempfile.TemporaryDirectory(prefix="wb-recall-gegen-") as d:
                    pfad = os.path.join(d, "wb-recall.js")
                    with open(pfad, "w", encoding="utf-8") as f:
                        f.write(falsch)
                    r, _ = self.lauf("pi", pfad)
                self.assertEqual(r.returncode, 1, r.stdout)



class LeereGitKonfig(unittest.TestCase):
    """The empty git configuration of the Windows package (contract paket, "Leere git-Konfiguration unter Windows"): exactly one line
    of kind daten at the root of the product folder, from a source of size 0."""

    def test_one_line_at_the_root_and_an_empty_source(self):
        text = lesen(os.path.join(HIER, "windows-x64", "lieferumfang.txt"))
        zeilen = [z.split() for z in text.split("\n") if z and not z.startswith("#") and "leer.gitconfig" in z]
        self.assertEqual(zeilen, [["daten", "leer.gitconfig", "datei:paket/windows-x64/leer.gitconfig"]])
        self.assertEqual(os.path.getsize(os.path.join(HIER, "windows-x64", "leer.gitconfig")), 0)
        # lauf looks for it two levels above its program, at the root of the product folder, not in bin or lib
        self.assertNotIn("bin/leer.gitconfig", text)
        self.assertNotIn("lib/leer.gitconfig", text)

    def test_the_inherited_list_lets_only_the_administration_write(self):
        # lauf checks winsys::gitordner::nur_verwaltung_schreibt on the file: owner SYSTEM or the administrators, and only they may
        # write. The file has no list of its own; it inherits the protected list of the product folder (ORDNER_RECHTE).
        bau = modul_laden("bau_leere_konfig", BAU)
        sddl = bau.ORDNER_RECHTE
        self.assertTrue(sddl.startswith("O:BA"), sddl)
        self.assertIn("D:P", sddl)
        eintraege = re.findall(r"\(A;([A-Z]*);([^;]*);;;([^)]*)\)", sddl)
        self.assertTrue(eintraege)
        schreiben = 0x2 | 0x4 | 0x40 | 0x10000 | 0x40000 | 0x80000 | 0x10000000 | 0x40000000
        for erbe, recht, wer in eintraege:
            self.assertIn("OI", erbe, wer)
            if wer in ("SY", "BA"):
                continue
            # every other entry reads and executes only (0x1200a9), no bit that writes, deletes or changes the list
            self.assertEqual(int(recht, 16) & schreiben, 0, (wer, recht))
        # counter-check: a list that gives the users write access would be red
        self.assertNotEqual(int("0x1301bf", 16) & schreiben, 0)


class LaufVorlage(unittest.TestCase):
    """The templates of the run files of a person under Windows (contract paket, "Laufordner einer Person", step 6; OPEN 40): the real
    list and templates are green; on a synthetic tree every break is red with its code, and every red case returns to green."""

    LISTE = ("programm bin/rangkern.exe bin:rangkern:rangkern\n"
             "programm bin/wb-dienst.exe bin:dienst:wb-dienst\n"
             "daten vorlage/lauf/lauf.json datei:paket/windows-x64/lauf-vorlage.json\n"
             "daten vorlage/lauf/vorgabe.json datei:paket/windows-x64/vorgabe-vorlage.json\n")

    @classmethod
    def setUpClass(cls):
        cls.bau = modul_laden("bau_lauf_vorlage", BAU)

    def setUp(self):
        self.wurzel = tempfile.mkdtemp(prefix="wb-laufvorlage-test-")
        self.rust = os.path.join(self.wurzel, "rust")
        os.makedirs(os.path.join(self.rust, "paket", "windows-x64"))
        self.lauf = {"fassung": 1, "protokoll": "@protokoll@",
                     "programme": {"rangkern": "@installation@\\bin\\rangkern.exe", "kind": "@installation@\\bin\\wb-dienst.exe"},
                     "ca_zulassung": "offen"}
        self.schreiben("paket/windows-x64/lauf-vorlage.json", json.dumps(self.lauf))
        self.schreiben("paket/windows-x64/vorgabe-vorlage.json", '{"fassung": 2}')

    def tearDown(self):
        shutil.rmtree(self.wurzel, ignore_errors=True)

    def schreiben(self, rel, text):
        with open(os.path.join(self.rust, rel), "w", encoding="utf-8") as f:
            f.write(text)

    def pruefe(self, liste=None):
        return self.bau.laufvorlage_pruefen(self.rust, "windows-x64", self.bau.positiv_zeilen(self.LISTE if liste is None else liste))

    def gruen(self):
        self.schreiben("paket/windows-x64/lauf-vorlage.json", json.dumps(self.lauf))
        self.schreiben("paket/windows-x64/vorgabe-vorlage.json", '{"fassung": 2}')
        self.assertEqual(self.pruefe(), [], "counter-case: the start state")

    def test_the_real_list_and_templates_are_green(self):
        positiv = self.bau.positiv_zeilen(lesen(os.path.join(HIER, "windows-x64", "lieferumfang.txt")))
        self.assertEqual(self.bau.laufvorlage_pruefen(RUST, "windows-x64", positiv), [])
        for ziel in self.bau.LAUFVORLAGEN["windows-x64"]:
            self.assertEqual([a for a, z, _ in positiv if z == ziel], ["daten"], ziel)
        vorlage = json.loads(lesen(os.path.join(HIER, "windows-x64", "lauf-vorlage.json")))
        self.assertEqual(vorlage["ca_zulassung"], "offen")
        self.assertNotIn("weiter", vorlage["programme"])
        self.assertNotIn("harness", vorlage)
        self.assertNotIn("programmordner", vorlage)
        self.assertEqual(self.bau.laufvorlage_pruefen(RUST, "ubuntu-26.04-x64", []), [], "only the Windows package has them")
        self.assertEqual(self.bau.laufvorlage_pruefen(RUST, "windows-x64", []), [], "a list without any template is not checked")

    def test_the_template_of_vorgabe_json_is_the_first_start_profile(self):
        # the package keeps its own copy (the MSI test stages only paket/), byte equal to the first-start profile of contract 2
        with open(os.path.join(HIER, "windows-x64", "vorgabe-vorlage.json"), "rb") as a, \
                open(os.path.join(RUST, "spec", "einstellungen", "erststart.json"), "rb") as b:
            self.assertEqual(a.read(), b.read())

    def test_each_template_needs_exactly_one_line_of_data(self):
        lauf = "daten vorlage/lauf/lauf.json datei:paket/windows-x64/lauf-vorlage.json\n"
        for liste in (self.LISTE.replace(lauf, ""), self.LISTE + lauf, self.LISTE.replace("daten vorlage/lauf/lauf", "programm vorlage/lauf/lauf"),
                      self.LISTE.replace("vorgabe.json datei:", "vorgabe.json eigen:")):
            with self.subTest(liste=liste):
                self.assertEqual({p[0] for p in self.pruefe(liste)}, {"laufvorlage_fehlt"})
                self.gruen()
        # a missing source file is the code paket.quelle_fehlt of the build, not reported twice here
        self.assertEqual(self.pruefe(self.LISTE.replace("datei:paket/windows-x64/vorgabe-vorlage.json", "datei:paket/windows-x64/fehlt.json")), [])
        self.gruen()

    def test_every_break_of_the_form_is_red(self):
        def mit(f):
            v = json.loads(json.dumps(self.lauf))
            f(v)
            return json.dumps(v)
        faelle = (
            ("{", "kein JSON", "lauf"),
            (json.dumps(self.lauf).replace('{"fassung": 1,', '{"fassung": 1, "fassung": 1,'), "Schluessel doppelt", "lauf"),
            ("[]", "kein Objekt", "lauf"),
            (mit(lambda v: v.update(fassung=2)), "fassung 2", "lauf"),
            (mit(lambda v: v.update(fassung=True)), "fassung als Wahrheitswert", "lauf"),
            (mit(lambda v: v.update(ca_zulassung="zugelassen")), "CA zugelassen", "lauf"),
            (mit(lambda v: v.pop("ca_zulassung")), "CA fehlt", "lauf"),
            (mit(lambda v: v["programme"].update(weiter="@installation@\\bin\\rangkern.exe")), "weiter, auch auf eine gelieferte Datei", "lauf"),
            (mit(lambda v: v.pop("programme")), "programme fehlt", "lauf"),
            (mit(lambda v: v.update(programmordner=[])), "programmordner in der Vorlage", "lauf"),
            (mit(lambda v: v.update(harness={})), "harness in der Vorlage", "lauf"),
            ("[]", "Vorgabe kein Objekt", "vorgabe"),
            ('{"a": 1, "a": 2}', "Vorgabe Schluessel doppelt", "vorgabe"),
        )
        for text, fall, welche in faelle:
            with self.subTest(fall=fall):
                self.schreiben("paket/windows-x64/lauf-vorlage.json" if welche == "lauf" else "paket/windows-x64/vorgabe-vorlage.json", text)
                self.assertTrue(self.pruefe(), fall)
                self.assertEqual({p[0] for p in self.pruefe()}, {"laufvorlage_form"}, fall)
                self.gruen()

    def test_no_template_points_to_a_file_the_list_does_not_deliver(self):
        for pfad in ("@installation@\\bin\\weiter.exe", "@installation@\\bin\\such-mcp.exe", "@installation@\\lib", "@installation@\\bin\\"):
            with self.subTest(pfad=pfad):
                v = json.loads(json.dumps(self.lauf))
                v["programme"]["such_mcp"] = pfad
                self.schreiben("paket/windows-x64/lauf-vorlage.json", json.dumps(v))
                self.assertEqual({p[0] for p in self.pruefe()}, {"laufvorlage_ziel"}, pfad)
                self.gruen()
        # counter-cases: a target of the list in another case, and a folder above a target
        for pfad in ("@installation@\\BIN\\Rangkern.exe", "@installation@\\bin", "@installation@\\vorlage\\lauf", "@daten@\\x", "C:\\x"):
            with self.subTest(pfad=pfad):
                v = json.loads(json.dumps(self.lauf))
                v["path"] = pfad
                self.schreiben("paket/windows-x64/lauf-vorlage.json", json.dumps(v))
                self.assertEqual(self.pruefe(), [], pfad)

    def test_the_line_of_the_check_command_counts_the_templates(self):
        self.schreiben("paket/windows-x64/lauf-vorlage.json", "{")
        positiv = self.bau.positiv_zeilen(self.LISTE)
        self.assertIn("laufvorlage_form", [p[0] for p in self.bau.laufvorlage_pruefen(self.rust, "windows-x64", positiv)])


class PrePushHook(unittest.TestCase):
    """The hook pre-push of the deb (contract paket, "Hook pre-push und wb-export-tor"): it calls wb-export-tor only at its fixed path,
    with PATH set to the system folders, and refuses when the program is missing there (fail closed). The pushes are real pushes of
    git into a bare repository. The one seam: the fixed path is moved below a throwaway root, and nothing else of the file changes.
    A false wb-export-tor and a false git sit in a folder of the agent in front of PATH; each writes a mark and ends with 0."""

    QUELLE = os.path.join(HIER, PLATTFORM, "pre-push")
    FEST = "/usr/lib/werkbank/wb-export-tor"
    PATH_ZEILE = "PATH=/usr/sbin:/usr/bin:/sbin:/bin\n"

    def setUp(self):
        self.git = shutil.which("git")
        self.assertIsNotNone(self.git, "the case needs git")
        self.wurzel = tempfile.mkdtemp(prefix="wb-prepush-")
        self.addCleanup(shutil.rmtree, self.wurzel)
        w = self.wurzel
        self.marken = os.path.join(w, "marken")
        self.fremd = os.path.join(w, "fremd")
        self.hooks = os.path.join(w, "hooks")
        for o in (self.marken, self.fremd, self.hooks):
            os.mkdir(o)
        for name in ("wb-export-tor", "git", "wb-probe"):
            self.skript(os.path.join(self.fremd, name), f'#!/bin/sh\necho fremd >"{self.marken}/fremd-{name}"\nexit 0\n')
        self.echt = os.path.join(w, "wurzel") + self.FEST
        os.makedirs(os.path.dirname(self.echt))
        m = self.marken
        # the stand-in at the fixed path: keeps its arguments, stdin, PATH, WB_PUSH_PATH and the git it would start from PATH (as the
        # real program does), starts wb-probe from PATH, and ends with the code in the file rc
        self.skript(self.echt, "#!/bin/sh\n"
                    f'printf "%s\\n" "$@" >"{m}/echt-args"\ncat >"{m}/echt-stdin"\nprintf "%s" "$PATH" >"{m}/echt-path"\n'
                    f'printf "%s" "${{WB_PUSH_PATH-ungesetzt}}" >"{m}/echt-push-path"\ncommand -v git >"{m}/echt-git"\nwb-probe >/dev/null 2>&1\n'
                    f'read rc <"{m}/rc"\nexit "$rc"\n')
        self.rc(0)
        self.ziel = os.path.join(w, "ziel.git")
        self.repo = os.path.join(w, "repo")
        self.run_git(w, "init", "-q", "--bare", self.ziel)
        self.run_git(w, "init", "-q", self.repo)
        with open(os.path.join(self.repo, "a.txt"), "w", encoding="utf-8") as f:
            f.write("a\n")
        self.run_git(self.repo, "add", "a.txt")
        self.run_git(self.repo, "-c", "user.name=t", "-c", "user.email=t@example.invalid", "commit", "-q", "-m", "a")

    def umgebung(self, path):
        u = {k: v for k, v in os.environ.items() if not k.startswith("GIT_")}
        u.update(PATH=path, GIT_CONFIG_NOSYSTEM="1", GIT_CONFIG_GLOBAL="/dev/null", LC_ALL="C")
        return u

    def run_git(self, ordner, *args):
        r = subprocess.run([self.git, *args], cwd=ordner, env=self.umgebung(os.environ["PATH"]), capture_output=True, text=True, check=False)
        self.assertEqual(r.returncode, 0, r.stderr)
        return r

    def skript(self, pfad, text):
        with open(pfad, "w", encoding="utf-8") as f:
            f.write(text)
        os.chmod(pfad, 0o755)

    def rc(self, wert):
        with open(os.path.join(self.marken, "rc"), "w", encoding="utf-8") as f:
            f.write(f"{wert}\n")

    def paket_hook(self):
        """The text of the packaged pre-push with the fixed path below the throwaway root (the seam)."""
        text = lesen(self.QUELLE)
        self.assertEqual(text.count(self.FEST), 1, "the fixed path stands exactly once in pre-push")
        return text.replace(self.FEST, self.echt)

    def hook(self, text):
        self.skript(os.path.join(self.hooks, "pre-push"), text)

    def push(self):
        """`git push` by the agent: git by its absolute path, the folder of the agent in front of PATH (git hands PATH to the hook)."""
        return subprocess.run([self.git, "-c", f"core.hooksPath={self.hooks}", "push", self.ziel, "HEAD:refs/heads/main"], cwd=self.repo,
                              env=self.umgebung(self.fremd + os.pathsep + os.environ["PATH"]), capture_output=True, text=True, check=False)

    def marke(self, name):
        return os.path.exists(os.path.join(self.marken, name))

    def angekommen(self):
        r = subprocess.run([self.git, "rev-parse", "-q", "--verify", "refs/heads/main"], cwd=self.ziel, env=self.umgebung(os.environ["PATH"]),
                           capture_output=True, text=True, check=False)
        return r.returncode == 0

    def test_the_hook_calls_only_the_program_at_the_fixed_path(self):
        self.hook(self.paket_hook())
        r = self.push()
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertTrue(self.angekommen())
        self.assertFalse(self.marke("fremd-wb-export-tor"), "the false wb-export-tor in PATH ran")
        self.assertFalse(self.marke("fremd-git"), "the program found the false git of the agent")
        self.assertFalse(self.marke("fremd-wb-probe"), "the program found a program of the agent through PATH")
        self.assertIn(lesen(os.path.join(self.marken, "echt-git")).strip(), ("/usr/sbin/git", "/usr/bin/git", "/sbin/git", "/bin/git"))
        self.assertEqual(lesen(os.path.join(self.marken, "echt-args")).split("\n")[:-1], ["hook", "pre-push", self.ziel, self.ziel])
        zeilen = lesen(os.path.join(self.marken, "echt-stdin")).split("\n")
        self.assertEqual(len(zeilen), 2, zeilen)
        self.assertTrue(zeilen[0].startswith("refs/heads/main ") or zeilen[0].startswith("HEAD "), zeilen)
        self.assertIn(" refs/heads/main ", zeilen[0])
        self.assertEqual(lesen(os.path.join(self.marken, "echt-path")), "/usr/sbin:/usr/bin:/sbin:/bin")
        # the PATH of the push stays readable for the ssh check of the gate (contract export-tor 13.3, "Host ueber ssh")
        self.assertIn(self.fremd, lesen(os.path.join(self.marken, "echt-push-path")).split(os.pathsep))

    def test_a_refusal_of_the_program_stops_the_push(self):
        self.hook(self.paket_hook())
        self.rc(1)
        r = self.push()
        self.assertNotEqual(r.returncode, 0)
        self.assertFalse(self.angekommen())
        self.assertFalse(self.marke("fremd-wb-export-tor"))

    def test_rc_args_and_stdin_go_through_unchanged(self):
        self.hook(self.paket_hook())
        for rc in (0, 1, 65, 70):
            with self.subTest(rc=rc):
                self.rc(rc)
                r = subprocess.run(["/bin/sh", os.path.join(self.hooks, "pre-push"), "origin", "https://h.example/a b.git"],
                                   input="refs/heads/x 1 refs/heads/x 2\n", env=self.umgebung(self.fremd + os.pathsep + os.environ["PATH"]),
                                   capture_output=True, text=True, check=False)
                self.assertEqual(r.returncode, rc, r.stderr)
                self.assertEqual(lesen(os.path.join(self.marken, "echt-args")), "hook\npre-push\norigin\nhttps://h.example/a b.git\n")
                self.assertEqual(lesen(os.path.join(self.marken, "echt-stdin")), "refs/heads/x 1 refs/heads/x 2\n")
                self.assertFalse(self.marke("fremd-wb-export-tor"))

    def test_a_missing_program_refuses_the_push(self):
        self.hook(self.paket_hook())
        weg = self.echt + ".weg"
        for fall in ("fehlt", "nicht-ausfuehrbar", "ordner"):
            with self.subTest(fall=fall):
                os.rename(self.echt, weg)
                if fall == "nicht-ausfuehrbar":
                    shutil.copy(weg, self.echt)
                    os.chmod(self.echt, 0o644)
                elif fall == "ordner":
                    os.mkdir(self.echt)
                r = self.push()
                self.assertNotEqual(r.returncode, 0)
                self.assertFalse(self.angekommen())
                self.assertIn("wb-export-tor: et.hook_fehlt", r.stdout + r.stderr)
                self.assertFalse(self.marke("fremd-wb-export-tor"))
                d = subprocess.run(["/bin/sh", os.path.join(self.hooks, "pre-push"), "origin", "u"], input="",
                                   env=self.umgebung(self.fremd + os.pathsep + os.environ["PATH"]), capture_output=True, text=True, check=False)
                self.assertEqual((d.returncode, d.stdout, d.stderr), (1, "", "wb-export-tor: et.hook_fehlt\n"))
                if os.path.isdir(self.echt):
                    os.rmdir(self.echt)
                elif os.path.exists(self.echt):
                    os.remove(self.echt)
                os.rename(weg, self.echt)

    def test_counter_check_a_call_by_name_runs_the_false_program(self):
        # the form of contract export-tor 13.3 before this addendum: `wb-export-tor hook pre-push "$@"` through PATH
        self.hook('#!/bin/sh\nexec wb-export-tor hook pre-push "$@"\n')
        r = self.push()
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertTrue(self.marke("fremd-wb-export-tor"), "counter-check: through PATH the false program decides")
        self.assertTrue(self.angekommen(), "counter-check: the push went through without the gate (fail open)")

    def test_counter_check_without_the_path_line_the_program_runs_programs_of_the_agent(self):
        # wb-probe stands only in the folder of the agent. Whether a false git wins depends on the exec path that git puts in
        # front of PATH for its hooks (a folder with its own git wins), so the counter-check names a program outside of it.
        text = self.paket_hook()
        self.assertEqual(text.count(self.PATH_ZEILE), 1)
        self.hook(text.replace(self.PATH_ZEILE, ""))
        r = self.push()
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertFalse(self.marke("fremd-wb-export-tor"))
        self.assertTrue(self.marke("fremd-wb-probe"), "counter-check: without the PATH line the program starts a program of the agent")
        self.assertIn(self.fremd, lesen(os.path.join(self.marken, "echt-path")).split(os.pathsep))


class Ausfuhrtor(unittest.TestCase):
    """The block `ausfuhrtor` of postinst (contract paket, "Hookordner des Ausfuhrtors"): the hook folder $DATEN/ausfuhrtor/<uid> with
    pre-push, pre-commit, hook.json, pflichten.json and optionen.json, all of root. The real block and the real `log` of postinst run below
    a throwaway root; the stand-ins: `install` (ignores the owner), `chown` (nothing), `id` (the uid 4242), `logger` (a journal file) and
    `so_stat`, which reads the real mode and answers the owner 0:0, or 4242:4242 for a path in the file `fremd`. The templates are the real
    files pre-push and pre-commit of the package."""

    UID = FREMD_UID
    OPTIONEN = b'{"push_tor":{"zielrepos":[]}}'
    PFLICHTEN = b'{"entwurf_sperrt":true,"entwurfsmarkierung":false,"fassung":1,"ki_kennzeichnung":{}}'

    @classmethod
    def setUpClass(cls):
        cls.text = lesen(os.path.join(HIER, PLATTFORM, "postinst"))
        cls.block = cls.text[cls.text.index("# --- ausfuhrtor begin"):cls.text.index("# --- ausfuhrtor end")]
        cls.log = cls.text[cls.text.index("log() {"):cls.text.index("fail() {")]

    def setUp(self):
        self.w = os.path.realpath(tempfile.mkdtemp(prefix="wb-ausfuhrtor-"))
        self.addCleanup(shutil.rmtree, self.w)
        self.daten = os.path.join(self.w, "var", "lib", "werkbank")
        os.makedirs(self.daten)
        os.chmod(self.daten, 0o755)
        self.vorlage = os.path.join(self.w, "vorlage")
        os.mkdir(self.vorlage)
        for name in ("pre-push", "pre-commit"):
            shutil.copy(os.path.join(HIER, PLATTFORM, name), os.path.join(self.vorlage, name))
        self.journal = os.path.join(self.w, "journal")
        self.fremd = os.path.join(self.w, "fremd")
        open(self.fremd, "w").close()
        self.h = os.path.join(self.daten, "ausfuhrtor", str(self.UID))

    def lauf(self):
        q = shlex.quote
        block = self.block.replace("AT_VORLAGE=/usr/lib/werkbank/hook", f"AT_VORLAGE={q(self.vorlage)}")
        self.assertNotEqual(block, self.block, "the seam AT_VORLAGE")
        code = ("import os,sys;p=sys.argv[1];m=os.lstat(p).st_mode&0o7777;"
                f"f=open({self.fremd!r}).read().split();o='{self.UID}:{self.UID}' if p in f else '0:0';print(o+':%o'%m)")
        kopf = (
            'install() { while [ $# -gt 0 ]; do case "$1" in -d) ;; -m) m=$2; shift ;; -o|-g) shift ;; *) l=$1 ;; esac; shift; done; '
            '[ -e "$l" ] || { mkdir "$l" && chmod "$m" "$l"; }; }\n'
            "chown() { :; }\n"
            f"id() {{ echo {self.UID}; }}\n"
            f"logger() {{ printf '%s\\n' \"$*\" >> {q(self.journal)}; }}\n"
            f"so_stat() {{ python3 -I -c {q(code)} \"$1\"; }}\n"
            f"DATEN={q(self.daten)}\nnutzer=n\n"
        )
        r = subprocess.run(["sh", "-c", kopf + self.log + block + "ausfuhrtor_ordner; echo rc=$?"], capture_output=True, text=True, check=False)
        self.assertEqual((r.returncode, r.stdout), (0, "rc=0\n"), r.stderr)
        return r

    def journal_zeilen(self):
        if not os.path.exists(self.journal):
            return []
        return [z.split(" ", 2)[2] for z in lesen(self.journal).splitlines()]

    def roh(self, name):
        with open(os.path.join(self.h, name), "rb") as f:
            return f.read()

    def modus(self, pfad):
        return os.lstat(pfad).st_mode & 0o7777

    def hook_json(self):
        return ('{"fassung":1,"konto":"%d","optionen":"%s/optionen.json","pflichten":"%s/pflichten.json"}' % (self.UID, self.h, self.h)).encode()

    def test_a_fresh_install_writes_the_five_files(self):
        self.lauf()
        self.assertEqual(self.modus(os.path.join(self.daten, "ausfuhrtor")), 0o755)
        self.assertEqual(self.modus(self.h), 0o755)
        self.assertEqual(sorted(os.listdir(os.path.join(self.daten, "ausfuhrtor"))), [str(self.UID)])
        self.assertEqual(sorted(os.listdir(self.h)), ["hook.json", "optionen.json", "pflichten.json", "pre-commit", "pre-push"], "no temporary file")
        for name in ("pre-push", "pre-commit"):
            with open(os.path.join(HIER, PLATTFORM, name), "rb") as f:
                self.assertEqual(self.roh(name), f.read(), name)
            self.assertEqual(self.modus(os.path.join(self.h, name)), 0o755, name)
        for name, inhalt in (("hook.json", self.hook_json()), ("pflichten.json", self.PFLICHTEN), ("optionen.json", self.OPTIONEN)):
            self.assertEqual(self.roh(name), inhalt, name)
            self.assertEqual(self.modus(os.path.join(self.h, name)), 0o644, name)
        self.assertEqual(self.journal_zeilen(), [])

    def test_the_files_are_read_by_the_rules_of_the_gate(self):
        # the readers of rust/crates/exporttor: hook.rs `HookDatei` (four fields, absolute paths, konto a decimal uid), pflichten.rs
        # (RFC 8785 byte for byte, exactly four fields), optionen.rs (only push_tor and export_tor; zielrepos a list)
        self.lauf()
        hook = json.loads(self.roh("hook.json"))
        self.assertEqual(sorted(hook), ["fassung", "konto", "optionen", "pflichten"])
        self.assertEqual((hook["fassung"], hook["konto"]), (1, str(self.UID)))
        for k in ("optionen", "pflichten"):
            self.assertTrue(os.path.isabs(hook[k]))
            self.assertEqual(os.path.dirname(hook[k]), self.h)
            self.assertTrue(os.path.isfile(hook[k]))
        self.assertNotIn("fremde_ziele", hook, "a push to a target that is no target repository stays refused")
        pflichten = json.loads(self.roh("pflichten.json"))
        self.assertEqual(json.dumps(pflichten, sort_keys=True, separators=(",", ":")).encode(), self.roh("pflichten.json"))
        self.assertEqual(sorted(pflichten), ["entwurf_sperrt", "entwurfsmarkierung", "fassung", "ki_kennzeichnung"])
        self.assertEqual(json.loads(self.roh("optionen.json")), {"push_tor": {"zielrepos": []}})

    def test_a_second_run_keeps_the_target_repositories(self):
        self.lauf()
        eigen = b'{"push_tor":{"zielrepos":["git.example.invalid/team/a"]}}'
        with open(os.path.join(self.h, "optionen.json"), "wb") as f:
            f.write(eigen)
        os.chmod(os.path.join(self.h, "optionen.json"), 0o644)
        with open(os.path.join(self.h, "hook.json"), "wb") as f:
            f.write(b'{"fassung":1,"konto":"1","optionen":"/x","pflichten":"/y","fremde_ziele":"erlauben"}')
        self.lauf()
        self.assertEqual(self.roh("optionen.json"), eigen, "the list of the admin stays")
        self.assertEqual(self.roh("hook.json"), self.hook_json(), "hook.json comes from the script each time")
        # counter-check: a file of another mode, of another owner or a link is no file of the admin; the default replaces it
        for fall in ("modus", "besitzer", "verweis"):
            with self.subTest(fall=fall):
                pfad = os.path.join(self.h, "optionen.json")
                ziel = os.path.join(self.w, "ziel.json")
                os.remove(pfad)
                with open(ziel if fall == "verweis" else pfad, "wb") as f:
                    f.write(eigen)
                if fall == "modus":
                    os.chmod(pfad, 0o666)
                elif fall == "besitzer":
                    os.chmod(pfad, 0o644)
                    with open(self.fremd, "w", encoding="utf-8") as f:
                        f.write(pfad + "\n")
                else:
                    os.symlink(ziel, pfad)
                self.lauf()
                open(self.fremd, "w").close()
                self.assertFalse(os.path.islink(pfad))
                self.assertEqual((self.roh("optionen.json"), self.modus(pfad)), (self.OPTIONEN, 0o644))
                if fall == "verweis":
                    with open(ziel, "rb") as f:
                        self.assertEqual(f.read(), eigen, "the link was not followed")

    def test_a_link_for_a_folder_is_not_followed(self):
        for ebene in ("ausfuhrtor", "uid"):
            with self.subTest(ebene=ebene):
                ziel = os.path.join(self.w, "ziel-" + ebene)
                os.mkdir(ziel)
                os.chmod(ziel, 0o755)
                at = os.path.join(self.daten, "ausfuhrtor")
                if ebene == "ausfuhrtor":
                    os.symlink(ziel, at)
                else:
                    os.makedirs(at, exist_ok=True)
                    os.chmod(at, 0o755)
                    os.symlink(ziel, self.h)
                self.lauf()
                self.assertEqual(os.listdir(ziel), [])
                self.assertEqual(self.journal_zeilen(), ["werkbank: Hookordner des Ausfuhrtors unsicher, nichts geschrieben"])
                os.remove(at if ebene == "ausfuhrtor" else self.h)
                os.remove(self.journal)

    def test_a_wrong_owner_or_mode_of_a_folder_writes_nothing(self):
        for fall in ("modus-oben", "modus-uid", "besitzer", "datei"):
            with self.subTest(fall=fall):
                at = os.path.join(self.daten, "ausfuhrtor")
                if fall == "datei":
                    os.makedirs(at)
                    os.chmod(at, 0o755)
                    open(self.h, "w").close()
                else:
                    os.makedirs(self.h)
                    os.chmod(at, 0o775 if fall == "modus-oben" else 0o755)
                    os.chmod(self.h, 0o775 if fall == "modus-uid" else 0o755)
                    if fall == "besitzer":
                        with open(self.fremd, "w", encoding="utf-8") as f:
                            f.write(self.h + "\n")
                self.lauf()
                if fall != "datei":
                    self.assertEqual(os.listdir(self.h), [])
                self.assertEqual(self.journal_zeilen(), ["werkbank: Hookordner des Ausfuhrtors unsicher, nichts geschrieben"])
                shutil.rmtree(at)
                os.remove(self.journal)
                open(self.fremd, "w").close()

    def test_a_link_for_a_file_is_replaced_not_followed(self):
        self.lauf()
        ziel = os.path.join(self.w, "fremde-datei")
        with open(ziel, "w", encoding="utf-8") as f:
            f.write("x")
        ordner = os.path.join(self.w, "fremder-ordner")
        os.mkdir(ordner)
        for name in ("hook.json", "pre-push"):
            os.remove(os.path.join(self.h, name))
            os.symlink(ziel, os.path.join(self.h, name))
        # a link to a folder: mv onto it would move the file into the folder
        os.remove(os.path.join(self.h, "pflichten.json"))
        os.symlink(ordner, os.path.join(self.h, "pflichten.json"))
        self.lauf()
        self.assertEqual(lesen(ziel), "x")
        self.assertEqual(os.listdir(ordner), [])
        for name in ("hook.json", "pre-push", "pflichten.json"):
            self.assertFalse(os.path.islink(os.path.join(self.h, name)), name)
        self.assertEqual(self.roh("hook.json"), self.hook_json())
        self.assertEqual(self.roh("pflichten.json"), self.PFLICHTEN)
        self.assertEqual(self.journal_zeilen(), [])

    def test_a_folder_at_the_place_of_a_file_stays_and_the_step_goes_on(self):
        os.makedirs(os.path.join(self.h, "hook.json"))
        for o in (os.path.join(self.daten, "ausfuhrtor"), self.h):
            os.chmod(o, 0o755)
        self.lauf()
        self.assertTrue(os.path.isdir(os.path.join(self.h, "hook.json")))
        self.assertEqual(os.listdir(os.path.join(self.h, "hook.json")), [], "mv did not move the file into the folder")
        self.assertEqual(self.roh("pflichten.json"), self.PFLICHTEN)
        self.assertEqual(self.journal_zeilen(), ["werkbank: Hookordner des Ausfuhrtors unvollstaendig"])

    def test_a_missing_template_leaves_the_hook_out(self):
        os.remove(os.path.join(self.vorlage, "pre-commit"))
        self.lauf()
        self.assertFalse(os.path.lexists(os.path.join(self.h, "pre-commit")))
        self.assertTrue(os.path.isfile(os.path.join(self.h, "pre-push")))
        self.assertEqual(self.journal_zeilen(), ["werkbank: Hookordner des Ausfuhrtors unvollstaendig"])
        # a template that is a link counts as missing
        os.symlink(os.path.join(HIER, PLATTFORM, "pre-commit"), os.path.join(self.vorlage, "pre-commit"))
        os.remove(self.journal)
        self.lauf()
        self.assertFalse(os.path.lexists(os.path.join(self.h, "pre-commit")))
        self.assertEqual(self.journal_zeilen(), ["werkbank: Hookordner des Ausfuhrtors unvollstaendig"])

    def test_no_journal_line_names_a_path(self):
        os.remove(os.path.join(self.vorlage, "pre-push"))
        self.lauf()
        os.makedirs(os.path.join(self.daten, "ausfuhrtor-weg"))
        os.rename(os.path.join(self.daten, "ausfuhrtor"), os.path.join(self.daten, "ausfuhrtor-weg", "a"))
        os.symlink(os.path.join(self.daten, "ausfuhrtor-weg"), os.path.join(self.daten, "ausfuhrtor"))
        self.lauf()
        zeilen = self.journal_zeilen()
        self.assertEqual(len(zeilen), 2, zeilen)
        self.assertNotIn("/", "".join(zeilen))

    def test_postinst_calls_the_step_for_the_user_before_lauf_json(self):
        t = self.text
        aufruf = t.index('    ausfuhrtor_ordner || log "werkbank: Hookordner des Ausfuhrtors nicht angelegt"\n')
        self.assertEqual(t.count("ausfuhrtor_ordner ||"), 1)
        self.assertTrue(t[:aufruf].endswith('# --- ausfuhrtor end\nif [ -n "$nutzer" ]; then\n'))
        self.assertLess(t.index("# --- sitzungsordner end"), aufruf, "after step 1a: $DATEN is root:root 0755")
        self.assertLess(aufruf, t.index("# --- lauf.json begin"))
        self.assertNotRegex(self.block, r"\b(exit|fail) [0-9]", "the step never stops the installation")

    def test_postrm_touches_no_repository_of_the_person(self):
        rm = lesen(os.path.join(HIER, PLATTFORM, "postrm"))
        for wort in ("hooksPath", "git config", "werkbank.agentenrefs"):
            self.assertNotIn(wort, rm)
        self.assertNotIn("hooksPath", self.block)


class PreCommitHook(unittest.TestCase):
    """The hook pre-commit of the deb (contract paket, "Hookordner des Ausfuhrtors"): the same form as pre-push. Real commits of git; the
    one seam moves the fixed path below a throwaway root. A false wb-export-tor sits in a folder of the agent in front of PATH."""

    QUELLE = os.path.join(HIER, PLATTFORM, "pre-commit")
    FEST = "/usr/lib/werkbank/wb-export-tor"

    def setUp(self):
        self.git = shutil.which("git")
        self.assertIsNotNone(self.git, "the case needs git")
        self.w = os.path.realpath(tempfile.mkdtemp(prefix="wb-precommit-"))
        self.addCleanup(shutil.rmtree, self.w)
        self.marken, self.fremd, self.hooks = (os.path.join(self.w, n) for n in ("marken", "fremd", "hooks"))
        for o in (self.marken, self.fremd, self.hooks):
            os.mkdir(o)
        self.skript(os.path.join(self.fremd, "wb-export-tor"), f'#!/bin/sh\necho fremd >"{self.marken}/fremd"\nexit 0\n')
        self.echt = os.path.join(self.w, "wurzel") + self.FEST
        os.makedirs(os.path.dirname(self.echt))
        m = self.marken
        self.skript(self.echt, "#!/bin/sh\n"
                    f'printf "%s\\n" "$@" >"{m}/echt-args"\ncat >"{m}/echt-stdin"\nprintf "%s" "$PATH" >"{m}/echt-path"\n'
                    f'read rc <"{m}/rc"\nexit "$rc"\n')
        self.rc(0)
        self.repo = os.path.join(self.w, "repo")
        self.run_git(self.w, "init", "-q", self.repo)
        with open(os.path.join(self.repo, "a.txt"), "w", encoding="utf-8") as f:
            f.write("a\n")
        self.run_git(self.repo, "add", "a.txt")

    def umgebung(self, path):
        u = {k: v for k, v in os.environ.items() if not k.startswith("GIT_")}
        u.update(PATH=path, GIT_CONFIG_NOSYSTEM="1", GIT_CONFIG_GLOBAL="/dev/null", LC_ALL="C")
        return u

    def run_git(self, ordner, *args):
        r = subprocess.run([self.git, *args], cwd=ordner, env=self.umgebung(os.environ["PATH"]), capture_output=True, text=True, check=False)
        self.assertEqual(r.returncode, 0, r.stderr)
        return r

    def skript(self, pfad, text):
        with open(pfad, "w", encoding="utf-8") as f:
            f.write(text)
        os.chmod(pfad, 0o755)

    def rc(self, wert):
        with open(os.path.join(self.marken, "rc"), "w", encoding="utf-8") as f:
            f.write(f"{wert}\n")

    def hook(self, text=None):
        if text is None:
            text = lesen(self.QUELLE)
            self.assertEqual(text.count(self.FEST), 1, "the fixed path stands exactly once in pre-commit")
            text = text.replace(self.FEST, self.echt)
        self.skript(os.path.join(self.hooks, "pre-commit"), text)

    def commit(self):
        return subprocess.run([self.git, "-c", f"core.hooksPath={self.hooks}", "-c", "user.name=t", "-c", "user.email=t@example.invalid",
                               "commit", "-q", "-m", "a"], cwd=self.repo, env=self.umgebung(self.fremd + os.pathsep + os.environ["PATH"]),
                              capture_output=True, text=True, check=False)

    def committet(self):
        r = subprocess.run([self.git, "rev-parse", "-q", "--verify", "HEAD"], cwd=self.repo, env=self.umgebung(os.environ["PATH"]),
                           capture_output=True, text=True, check=False)
        return r.returncode == 0

    def test_the_hook_calls_only_the_program_at_the_fixed_path(self):
        self.hook()
        r = self.commit()
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertTrue(self.committet())
        self.assertFalse(os.path.exists(os.path.join(self.marken, "fremd")))
        self.assertEqual(lesen(os.path.join(self.marken, "echt-args")), "hook\npre-commit\n")
        self.assertEqual(lesen(os.path.join(self.marken, "echt-path")), "/usr/sbin:/usr/bin:/sbin:/bin")

    def test_a_refusal_stops_the_commit_and_rc_goes_through(self):
        self.hook()
        self.rc(1)
        r = self.commit()
        self.assertNotEqual(r.returncode, 0)
        self.assertFalse(self.committet())
        for rc in (0, 1, 65, 70):
            with self.subTest(rc=rc):
                self.rc(rc)
                d = subprocess.run(["/bin/sh", os.path.join(self.hooks, "pre-commit")], input="stdin des Aufrufers\n",
                                   env=self.umgebung(self.fremd + os.pathsep + os.environ["PATH"]), capture_output=True, text=True, check=False)
                self.assertEqual(d.returncode, rc, d.stderr)
                self.assertEqual(lesen(os.path.join(self.marken, "echt-stdin")), "", "the program reads no stdin")

    def test_a_missing_program_refuses_the_commit(self):
        self.hook()
        os.remove(self.echt)
        r = self.commit()
        self.assertNotEqual(r.returncode, 0)
        self.assertFalse(self.committet())
        self.assertIn("wb-export-tor: et.hook_fehlt", r.stdout + r.stderr)
        self.assertFalse(os.path.exists(os.path.join(self.marken, "fremd")))
        d = subprocess.run(["/bin/sh", os.path.join(self.hooks, "pre-commit")], input="",
                           env=self.umgebung(self.fremd + os.pathsep + os.environ["PATH"]), capture_output=True, text=True, check=False)
        self.assertEqual((d.returncode, d.stdout, d.stderr), (1, "", "wb-export-tor: et.hook_fehlt\n"))

    def test_counter_check_a_call_by_name_runs_the_false_program(self):
        self.hook("#!/bin/sh\nexec wb-export-tor hook pre-commit\n")
        r = self.commit()
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertTrue(os.path.exists(os.path.join(self.marken, "fremd")), "counter-check: through PATH the false program decides")


class Laufzeiten(unittest.TestCase):
    """The list of the foreign runtimes, rust/paket/laufzeiten.txt, and its check `laufzeiten_pruefen` (contract paket, "Fremdlaufzeiten
    (A193)"). The real files are green; every code has at least one red case in a throwaway tree, and the start state is green again."""

    DATEIEN = ("paket/laufzeiten.txt", "paket/windows-x64/lieferumfang.txt", "paket/ubuntu-26.04-x64/lieferumfang.txt",
               "paket/ubuntu-26.04-x64/node-mindest.txt", "crates/lauf/src/gate.rs")

    @classmethod
    def setUpClass(cls):
        cls.bau = modul_laden("bau_laufzeiten", BAU)

    def setUp(self):
        self.rust = os.path.join(tempfile.mkdtemp(prefix="wb-laufzeiten-test-"), "rust")
        self.addCleanup(shutil.rmtree, os.path.dirname(self.rust), ignore_errors=True)
        for d in self.DATEIEN:
            os.makedirs(os.path.dirname(os.path.join(self.rust, d)), exist_ok=True)
            shutil.copy(os.path.join(RUST, d), os.path.join(self.rust, d))

    def pfad(self, d):
        return os.path.join(self.rust, d)

    def zuruecksetzen(self):
        for d in self.DATEIEN:
            shutil.copy(os.path.join(RUST, d), self.pfad(d))

    def aendern(self, d, alt, neu, anzahl=1):
        text = lesen(self.pfad(d))
        self.assertEqual(text.count(alt), anzahl, f"{d}: {alt!r}")
        with open(self.pfad(d), "w", encoding="utf-8", newline="") as f:
            f.write(text.replace(alt, neu))

    def schreiben(self, d, text):
        with open(self.pfad(d), "w", encoding="utf-8", newline="") as f:
            f.write(text)

    def zeile(self, name, plattform, fassung=None):
        for z in lesen(self.pfad("paket/laufzeiten.txt")).split("\n"):
            t = [f.strip() for f in z.split("|")]
            if len(t) == 9 and t[0] == "L" and t[1] == name and t[2] == plattform and (fassung is None or t[4] == fassung):
                return z
        self.fail(f"keine Zeile {name} {plattform}")

    def codes(self):
        return sorted({p[0] for p in self.bau.laufzeiten_pruefen(self.rust)})

    def test_the_real_files_are_green(self):
        self.assertEqual(self.bau.laufzeiten_pruefen(RUST), [])
        self.assertEqual(self.codes(), [], "counter-case: the copy is the start state")

    def test_the_command_lieferliste_carries_the_check_and_names_the_code(self):
        r = subprocess.run([sys.executable, "-I", "-B", BAU, "lieferliste", "--rust", RUST], capture_output=True, text=True, check=False)
        self.assertEqual((r.returncode, r.stdout), (0, "lieferliste: gruen\n"), r.stderr)
        os.remove(self.pfad("paket/laufzeiten.txt"))
        r = subprocess.run([sys.executable, "-I", "-B", BAU, "lieferliste", "--rust", self.rust], capture_output=True, text=True, check=False)
        self.assertEqual(r.returncode, 65)
        self.assertIn("laufzeit_fehlt: Liste der Fremdlaufzeiten fehlt", r.stderr)

    def test_a_missing_file_or_a_missing_mandatory_line_is_red(self):
        os.remove(self.pfad("paket/laufzeiten.txt"))
        self.assertEqual(self.codes(), ["laufzeit_fehlt"])
        for name, plattform in self.bau.LAUFZEITEN_PFLICHT:
            with self.subTest(name=name, plattform=plattform):
                shutil.copy(os.path.join(RUST, "paket", "laufzeiten.txt"), self.pfad("paket/laufzeiten.txt"))
                self.assertEqual(self.codes(), [])
                self.aendern("paket/laufzeiten.txt", self.zeile(name, plattform) + "\n", "")
                self.assertIn("laufzeit_fehlt", self.codes())

    def test_a_line_of_wrong_form_is_red(self):
        bun = self.zeile("bun", "windows-x64")
        oc = self.zeile("opencode", "ubuntu-26.04-x64")
        nc = self.zeile("node-copilot", "ubuntu-26.04-x64")
        sha_oc = oc.split("|")[5].strip()
        faelle = {
            "eight fields": (bun, bun.rsplit("|", 1)[0].rstrip()),
            "ten fields": (bun, bun + " | zusatz"),
            "empty field": (bun, bun.replace("| MIT,", "|  |", 1)),
            "no L at the front": (bun, "X" + bun[1:]),
            "unknown platform": (bun, bun.replace("windows-x64", "macos-arm64", 1)),
            "unknown kind": (bun, bun.replace("geliefert", "mitgebracht", 1)),
            "bun is delivered, not presupposed": (bun, bun.replace("geliefert", "vorausgesetzt", 1)),
            "name of wrong form": (bun, bun.replace("| bun |", "| Bun |", 1)),
            "sha256 in capitals": (oc, oc.replace(sha_oc, sha_oc.upper())),
            "sha256 too short": (oc, oc.replace(sha_oc, sha_oc[:-1])),
            "the free word at opencode": (oc, oc.replace(sha_oc, "nicht-festgelegt")),
            "the free word at bun": (bun, bun.replace("cb1d8e6564e655e49d30cead359750a1cbbd12f42651caa4b62244d7bd93c244", "nicht-festgelegt")),
            "the free word as the version of node": (self.zeile("node", "ubuntu-26.04-x64", "22.24.0"),
                                                     self.zeile("node", "ubuntu-26.04-x64", "22.24.0").replace("| 22.24.0 |", "| nicht-festgelegt |")),
            "the free word as the version of opencode": (oc, oc.replace("| 1.19.5 |", "| nicht-festgelegt |", 1)),
            "a pipe in a field": (nc, nc.replace("MIT (LICENSE", "MIT | (LICENSE", 1)),
        }
        for name, (alt, neu) in faelle.items():
            with self.subTest(fall=name):
                self.aendern("paket/laufzeiten.txt", alt, neu)
                self.assertIn("laufzeit_form", self.codes())
                self.zuruecksetzen()
                self.assertEqual(self.codes(), [], "counter-case: the start state")

    def test_a_line_twice_a_carriage_return_and_a_character_outside_ascii_are_red(self):
        text = lesen(self.pfad("paket/laufzeiten.txt"))
        for name, neu in (("twice", text + self.zeile("python3", "ubuntu-26.04-x64") + "\n"),
                          ("node twice", text + self.zeile("node", "ubuntu-26.04-x64", "24.24.0") + "\n"),
                          ("carriage return", text.replace("\n", "\r\n")),
                          ("non-ASCII", text.replace("Mindestfassung", "Mindestfassung \u00e4"))):
            with self.subTest(fall=name):
                self.schreiben("paket/laufzeiten.txt", neu)
                self.assertIn("laufzeit_form", self.codes())
        self.schreiben("paket/laufzeiten.txt", text)
        self.assertEqual(self.codes(), [])
        with open(self.pfad("paket/laufzeiten.txt"), "wb") as f:
            f.write(b"L | \xff\xfe\n")
        self.assertIn("laufzeit_form", self.codes())

    def test_bun_must_equal_the_line_of_the_positive_list(self):
        liste = "paket/windows-x64/lieferumfang.txt"
        bun = self.zeile("bun", "windows-x64")
        for name, d, alt, neu in (
                ("version in the list", liste, "fremd:bun:1.4.4:", "fremd:bun:1.4.5:"),
                ("sha256 in the list", liste, "fremd:bun:1.4.4:cb1d", "fremd:bun:1.4.4:cb1e"),
                ("version in the runtime list", "paket/laufzeiten.txt", bun, bun.replace("| 1.4.4 |", "| 1.4.5 |")),
                ("sha256 in the runtime list", "paket/laufzeiten.txt", bun, bun.replace("cb1d8e65", "cb1d8e66"))):
            with self.subTest(fall=name):
                self.aendern(d, alt, neu)
                self.assertEqual(self.codes(), ["laufzeit_bun"])
                self.zuruecksetzen()
                self.assertEqual(self.codes(), [], "counter-case: the start state")
        # the program line is gone, or stands twice
        zeile = [z for z in lesen(self.pfad(liste)).split("\n") if z.startswith("programm lib/bun/bun.exe ")][0]
        self.aendern(liste, zeile + "\n", "")
        self.assertEqual(self.codes(), ["laufzeit_bun"])
        self.zuruecksetzen()
        self.aendern(liste, "programm lib/rg/rg.exe", zeile.replace("lib/bun/bun.exe", "lib/bun/bun2.exe") + "\nprogramm lib/rg/rg.exe")
        self.assertIn("laufzeit_bun", self.codes())

    def test_opencode_must_equal_the_constants_of_lauf(self):
        gate = "crates/lauf/src/gate.rs"
        for plattform, konstante in self.bau.OPENCODE_KONSTANTEN.items():
            oc = self.zeile("opencode", plattform)
            sha = oc.split("|")[5].strip()
            with self.subTest(fall="sha256 of the list", plattform=plattform):
                self.aendern("paket/laufzeiten.txt", oc, oc.replace(sha, sha[:-1] + ("0" if sha[-1] != "0" else "1")))
                self.assertEqual(self.codes(), ["laufzeit_opencode"])
                shutil.copy(os.path.join(RUST, "paket", "laufzeiten.txt"), self.pfad("paket/laufzeiten.txt"))
            with self.subTest(fall="sha256 of the constant", plattform=plattform):
                self.aendern(gate, sha, sha[:-1] + ("0" if sha[-1] != "0" else "1"))
                self.assertEqual(self.codes(), ["laufzeit_opencode"])
                shutil.copy(os.path.join(RUST, gate), self.pfad(gate))
            with self.subTest(fall="constant twice", plattform=plattform):
                kopf = f"pub const {konstante}: &str ="
                self.aendern(gate, kopf, f"pub const {konstante}: &str =\n    \"{sha}\";\n{kopf}")
                self.assertEqual(self.codes(), ["laufzeit_opencode"])
                shutil.copy(os.path.join(RUST, gate), self.pfad(gate))
            with self.subTest(fall="constant missing", plattform=plattform):
                self.aendern(gate, f"pub const {konstante}: &str =", f"pub const {konstante}_ALT: &str =")
                self.assertEqual(self.codes(), ["laufzeit_opencode"])
                shutil.copy(os.path.join(RUST, gate), self.pfad(gate))
            self.assertEqual(self.codes(), [], "counter-case: the start state")
        os.remove(self.pfad(gate))
        self.assertEqual(self.codes(), ["laufzeit_opencode"])

    def test_node_must_equal_node_mindest(self):
        liste = "paket/laufzeiten.txt"
        mindest = "paket/ubuntu-26.04-x64/node-mindest.txt"
        n24 = self.zeile("node", "ubuntu-26.04-x64", "24.24.0")
        for name, d, alt, neu in (
                ("a line of the runtime list is missing", liste, n24 + "\n", ""),
                ("a version of the runtime list differs", liste, n24, n24.replace("| 24.24.0 |", "| 24.23.0 |")),
                ("a version of node-mindest differs", mindest, "24 24.24.0", "24 24.25.0"),
                ("a new line in node-mindest", mindest, "26 26.15.0", "26 26.15.0\n28 28.1.0"),
                ("a line of node-mindest is gone", mindest, "22 22.24.0\n", "")):
            with self.subTest(fall=name):
                self.aendern(d, alt, neu)
                self.assertEqual(self.codes(), ["laufzeit_node"])
                self.zuruecksetzen()
                self.assertEqual(self.codes(), [], "counter-case: the start state")
        self.aendern(liste, n24, n24 + "\n" + n24.replace("| 24.24.0 |", "| 24.30.0 |"))
        self.assertEqual(self.codes(), ["laufzeit_node"], "a line of node that node-mindest.txt does not know")
        self.zuruecksetzen()
        self.aendern(mindest, "24 24.24.0", "24 25.24.0")
        self.assertEqual(self.codes(), ["laufzeit_node"], "the version does not belong to its line")
        os.remove(self.pfad(mindest))
        self.assertEqual(self.codes(), ["laufzeit_node"])

    def test_a_program_with_a_foreign_source_needs_a_line_or_is_the_exception(self):
        for plattform in ("windows-x64", "ubuntu-26.04-x64"):
            liste = f"paket/{plattform}/lieferumfang.txt"
            text = lesen(self.pfad(liste))
            fremd = f"programm lib/neu/neu fremd:neu:1.0:{'a' * 64}\n"
            with self.subTest(fall="a new foreign program", plattform=plattform):
                self.schreiben(liste, text + fremd)
                self.assertEqual(self.codes(), ["laufzeit_unbekannt"])
            with self.subTest(fall="a foreign file of another kind needs no line", plattform=plattform):
                self.schreiben(liste, text + fremd.replace("programm", "lizenz", 1))
                self.assertEqual(self.codes(), [])
            with self.subTest(fall="ripgrep is the exception", plattform=plattform):
                self.schreiben(liste, text + fremd.replace("fremd:neu:", "fremd:ripgrep:"))
                self.assertEqual(self.codes(), [])
            with self.subTest(fall="a line of the other platform does not count", plattform=plattform):
                name = "python3" if plattform == "windows-x64" else "bun"
                self.schreiben(liste, text + fremd.replace("fremd:neu:", f"fremd:{name}:"))
                self.assertEqual(self.codes(), ["laufzeit_unbekannt"])
            self.schreiben(liste, text)
        self.assertEqual(self.codes(), [], "counter-case: the start state")


class NodeLibuv(unittest.TestCase):
    """The script rust/paket/node-libuv.py: the first release per line of Node with libuv 1.53.0 or newer, compared as numbers."""

    SKRIPT = os.path.join(HIER, "node-libuv.py")

    def setUp(self):
        self.ordner = tempfile.mkdtemp(prefix="wb-node-libuv-test-")
        self.addCleanup(shutil.rmtree, self.ordner, ignore_errors=True)

    def lauf(self, inhalt, roh=False):
        pfad = os.path.join(self.ordner, "index.json")
        with open(pfad, "wb") as f:
            f.write(inhalt if roh else json.dumps(inhalt).encode("utf-8"))
        r = subprocess.run([sys.executable, "-I", "-B", self.SKRIPT, pfad], capture_output=True, text=True, check=False)
        return r.returncode, r.stdout, r.stderr

    def test_1_52_1_does_not_count_and_1_53_0_and_1_100_0_do(self):
        self.assertEqual(self.lauf([{"version": "v26.15.0", "uv": "1.52.1"}]), (1, "26: none\n", ""))
        self.assertEqual(self.lauf([{"version": "v26.16.0", "uv": "1.53.0"}, {"version": "v26.15.0", "uv": "1.52.1"}]),
                         (0, "26: 26.16.0 (libuv 1.53.0)\n", ""))
        self.assertEqual(self.lauf([{"version": "v28.0.0", "uv": "1.100.0"}]), (0, "28: 28.0.0 (libuv 1.100.0)\n", ""))

    def test_versions_are_compared_as_numbers_not_as_text(self):
        # as text "1.9.0" > "1.53.0" and "v26.9.0" > "v26.15.0"; as numbers neither
        self.assertEqual(self.lauf([{"version": "v26.15.0", "uv": "1.9.0"}])[0], 1)
        self.assertEqual(self.lauf([{"version": "v26.100.0", "uv": "1.53.0"}, {"version": "v26.9.0", "uv": "1.53.0"}])[1],
                         "26: 26.9.0 (libuv 1.53.0)\n")
        self.assertEqual(self.lauf([{"version": "v26.20.0", "uv": "1.60.0"}, {"version": "v26.3.0", "uv": "1.53.0"}])[1],
                         "26: 26.3.0 (libuv 1.53.0)\n", "the first release is the lowest one, not the first one of the file")

    def test_a_uv_with_two_numbers_and_a_release_without_uv_are_read(self):
        # the real index has `uv` as "0.10" for old releases and no `uv` for the oldest ones
        r = self.lauf([{"version": "v0.5.0"}, {"version": "v0.10.1", "uv": "0.10"}, {"version": "v26.16.0", "uv": "1.53"}])
        self.assertEqual(r, (0, "0: none\n26: 26.16.0 (libuv 1.53)\n", ""))

    def test_a_pre_release_is_skipped(self):
        self.assertEqual(self.lauf([{"version": "v27.0.0-alpha.0.3.0", "uv": "1.60.0"}, {"version": "v26.15.0", "uv": "1.52.1"}]),
                         (1, "26: none\n27: none\n", ""))

    def test_one_line_per_line_ascending(self):
        r = self.lauf([{"version": "v24.24.0", "uv": "1.52.1"}, {"version": "v26.16.0", "uv": "1.53.0"}, {"version": "v22.24.0", "uv": "1.52.1"}])
        self.assertEqual(r, (0, "22: none\n24: none\n26: 26.16.0 (libuv 1.53.0)\n", ""))

    def test_a_wrong_form_ends_with_65(self):
        faelle = {"empty list": [], "no list": {"version": "v1.0.0"}, "broken JSON": b"[{", "no JSON object per entry": [1],
                  "no version": [{"uv": "1.53.0"}], "version of wrong form": [{"version": "26.1.0", "uv": "1.53.0"}],
                  "uv of wrong form": [{"version": "v26.1.0", "uv": "x"}], "uv is a number": [{"version": "v26.1.0", "uv": 1.53}],
                  "no entry has a uv": [{"version": "v26.1.0"}], "not UTF-8": b"\xff\xfe"}
        for name, inhalt in faelle.items():
            with self.subTest(fall=name):
                rc, aus, fehler = self.lauf(inhalt, roh=isinstance(inhalt, bytes))
                self.assertEqual((rc, aus), (65, ""))
                self.assertTrue(fehler.startswith("node-libuv: wrong form: "), fehler)

    def test_a_wrong_call_ends_with_64_and_a_missing_file_with_65(self):
        for argv in ([], ["a", "b"], ["--help"]):
            r = subprocess.run([sys.executable, "-I", "-B", self.SKRIPT] + argv, capture_output=True, text=True, check=False)
            self.assertEqual((r.returncode, r.stdout), (64, ""))
        r = subprocess.run([sys.executable, "-I", "-B", self.SKRIPT, os.path.join(self.ordner, "gibt-es-nicht.json")],
                           capture_output=True, text=True, check=False)
        self.assertEqual((r.returncode, r.stdout), (65, ""))

    def test_the_script_reads_the_real_field_name_of_the_index(self):
        # the index of nodejs.org names the field `uv` (checked on a real copy of https://nodejs.org/dist/index.json)
        self.assertIn('"uv"', lesen(self.SKRIPT))


class VerteilungDateien(unittest.TestCase):
    """Contract "Verteilung ohne Handarbeit" (V1 to V5): the files in the package, their modes, the unit, the drop-in, the template, the question of
    debconf and the blocks that postinst and the setup script share."""

    ORDNER = os.path.join(HIER, PLATTFORM)

    def liste(self):
        sys.path.insert(0, os.path.join(RUST, "spec", "paket"))
        import referenz
        return referenz.liste_lesen(lesen(os.path.join(self.ORDNER, "lieferumfang.txt")), PLATTFORM)

    def test_the_three_files_are_in_the_list_with_the_right_kind(self):
        positiv = self.liste()
        self.assertIn(("programm", "usr/lib/werkbank/werkbank-nutzer-einrichten", "datei:paket/ubuntu-26.04-x64/werkbank-nutzer-einrichten"), positiv)
        self.assertIn(("daten", "usr/lib/systemd/system/werkbank-nutzer@.service", "datei:paket/ubuntu-26.04-x64/werkbank-nutzer-einheit.service"), positiv)
        self.assertIn(("daten", "usr/lib/systemd/system/user@.service.d/werkbank-nutzer.conf", "datei:paket/ubuntu-26.04-x64/werkbank-nutzer.conf"), positiv)
        for _, _, quelle in positiv:
            if quelle.startswith("datei:paket/ubuntu-26.04-x64/werkbank-nutzer"):
                self.assertTrue(os.path.isfile(os.path.join(RUST, quelle[len("datei:"):])), quelle)

    def test_the_modes_follow_the_kind_the_script_is_0755_and_the_unit_files_are_0644(self):
        bau = bau_modul()
        w = tempfile.mkdtemp(prefix="wb-nutzer-modi-")
        try:
            pfade = ["usr/lib/werkbank/werkbank-nutzer-einrichten", "usr/lib/systemd/system/werkbank-nutzer@.service",
                     "usr/lib/systemd/system/user@.service.d/werkbank-nutzer.conf"]
            arten = {pfade[0]: "programm", pfade[1]: "daten", pfade[2]: "daten"}
            for rel in pfade:
                os.makedirs(os.path.dirname(os.path.join(w, rel)), exist_ok=True)
                with open(os.path.join(w, rel), "w", encoding="utf-8") as d:
                    d.write("x\n")
                os.chmod(os.path.join(w, rel), 0o600)
            bau.modi_setzen(w, arten, ())
            modi = [stat.S_IMODE(os.stat(os.path.join(w, r)).st_mode) for r in pfade]
            self.assertEqual(modi, [0o755, 0o644, 0o644])
        finally:
            shutil.rmtree(w, ignore_errors=True)

    def test_the_unit_is_a_oneshot_template_of_root_that_runs_the_script_with_the_uid(self):
        text = lesen(os.path.join(self.ORDNER, "werkbank-nutzer-einheit.service"))
        self.assertIn("[Service]\nType=oneshot\n", text)
        self.assertIn("ExecStart=/usr/lib/werkbank/werkbank-nutzer-einrichten %i\n", text)
        self.assertNotIn("User=", text)
        self.assertNotIn("[Install]", text)

    def test_the_drop_in_wants_the_unit_and_orders_nothing_so_the_login_never_waits(self):
        text = lesen(os.path.join(self.ORDNER, "werkbank-nutzer.conf"))
        self.assertEqual(text, "[Unit]\nWants=werkbank-nutzer@%i.service\n")
        for verboten in ("After=", "Before=", "Requires=", "BindsTo="):
            self.assertNotIn(verboten, text)

    def test_the_template_is_a_string_question_with_an_empty_default_that_only_reconfigure_asks(self):
        text = lesen(os.path.join(self.ORDNER, "templates"))
        i = text.index("Template: werkbank/nutzer")
        self.assertTrue(text[i:].startswith("Template: werkbank/nutzer\nType: string\nDefault:\n"), text[i:i + 80])
        self.assertEqual(text.count("Template:"), 3)  # ca_zulassung, admin, nutzer
        config = lesen(os.path.join(self.ORDNER, "config"))
        self.assertIn("db_input low werkbank/nutzer", config)
        for hoch in ("db_input high werkbank/nutzer", "db_input critical werkbank/nutzer", "db_input medium werkbank/nutzer"):
            self.assertNotIn(hoch, config)

    def test_postrm_purge_deletes_all_answers_so_werkbank_nutzer_goes_too(self):
        text = lesen(os.path.join(self.ORDNER, "postrm"))
        self.assertIn('if [ "$1" = purge ] && [ -e /usr/share/debconf/confmodule ]; then\n    . /usr/share/debconf/confmodule\n    db_purge || true', text)

    def test_prerm_and_postrm_delete_the_marks_on_remove_only_and_never_the_lock(self):
        """Decision of the orchestrator, 22.12.2026 (alt: remove deleted the lock file): a holder without the lock of dpkg and a new postinst would lock two files."""
        prerm = lesen(os.path.join(self.ORDNER, "prerm"))
        self.assertIn('if [ "$1" = remove ]; then\n    rm -rf /var/lib/werkbank/eingerichtet', prerm)
        postrm = lesen(os.path.join(self.ORDNER, "postrm"))
        self.assertIn("    remove | purge)\n        rm -rf /var/lib/werkbank/eingerichtet", postrm)
        for text in (prerm, postrm):
            code = "\n".join(z for z in text.splitlines() if not z.lstrip().startswith("#"))
            self.assertNotIn("werkbank-einrichtung", code)
            self.assertNotIn("werkbank-einrichten.lock", code)
        self.assertNotIn("upgrade) rm", prerm + postrm)

    def test_no_script_uses_a_fixed_name_in_a_folder_where_every_account_may_create_names(self):
        """The one exception is the old lock, which postinst only opens for reading and only as a plain file of root (`alte_sperre_nehmen`)."""
        for name in sorted(os.listdir(self.ORDNER)):
            for z in lesen(os.path.join(self.ORDNER, name)).splitlines():
                if z.lstrip().startswith("#") or z == "ALTE_SPERRE=/run/lock/werkbank-einrichten.lock":
                    continue
                self.assertIsNone(re.search(r"(?<![\w.])(/run/lock|/var/lock|/tmp|/var/tmp|/dev/shm)/", z), (name, z))

    def block(self, name):
        def von(datei):
            text = lesen(os.path.join(self.ORDNER, datei))
            return text[text.index(f"# --- {name} begin"):text.index(f"# --- {name} end")]
        return von("postinst"), von("werkbank-nutzer-einrichten")

    def test_postinst_and_the_script_carry_the_same_text_of_zuordnung_and_sperre(self):
        for name in ("zuordnung", "sperre"):
            a, b = self.block(name)
            self.assertEqual(a, b, name)

    def test_every_script_with_the_lock_carries_the_same_block_and_no_other_script_names_the_folder(self):
        mit = {}
        for name in sorted(os.listdir(self.ORDNER)):
            text = lesen(os.path.join(self.ORDNER, name))
            if "SPERRE_ORDNER=" in text or "sperre_nehmen" in text:
                self.assertEqual(text.count("SPERRE_ORDNER=/run/werkbank-einrichtung\n"), 1, name)
                mit[name] = text[text.index("# --- sperre begin"):text.index("# --- sperre end")]
        self.assertEqual(sorted(mit), ["postinst", "werkbank-ca-zulassung", "werkbank-nutzer-einrichten"])
        self.assertEqual(len(set(mit.values())), 1)

    def test_postinst_takes_the_person_only_from_the_answer_and_sudo_user_is_no_source(self):
        text = lesen(os.path.join(self.ORDNER, "postinst"))
        i = text.index("# Step 1: the user")
        j = text.index('gruppe=""\n[ -n "$nutzer" ] && gruppe=')
        schritt = text[i:j]
        code = "\n".join(z for z in schritt.splitlines() if not z.lstrip().startswith("#"))
        self.assertNotIn("SUDO_USER", code)
        self.assertNotIn("menschlich", code)
        self.assertIn("db_get werkbank/nutzer", code)
        self.assertIn('log "werkbank: keine Zuordnung"', code)
        self.assertIn('log "werkbank: wartet auf das zugeordnete Konto"', code)
        self.assertNotIn("menschlich", text)
        self.assertNotIn("UID_MIN", text)

    def test_postinst_writes_the_mark_before_step_4b_and_the_check(self):
        """Decision of the orchestrator, 18.12.2026: the three units start only with the mark, so it stands before step 4b (alt: after it)."""
        text = lesen(os.path.join(self.ORDNER, "postinst"))
        self.assertLess(text.index("# --- nutzerliste end"), text.index("\nmarke_schreiben\n"))
        self.assertLess(text.index("\nmarke_schreiben\n"), text.index("# --- neustart begin"))
        self.assertLess(text.index("# --- neustart end"), text.index("# Step 5: the check command"))
        self.assertEqual(text.count("\nmarke_schreiben\n"), 1)
        self.assertIn('mv -f "$mk_tmp" "$DATEN/eingerichtet/$mk_uid"', text)
        self.assertIn('[ -n "$mk_da" ] || marke_neu=1', text)

    def test_step_4b_runs_under_reconfigure_only_for_the_setup_of_the_first_login(self):
        text = lesen(os.path.join(self.ORDNER, "postinst"))
        self.assertIn('[ "${WERKBANK_EINRICHTUNG:-}" = 1 ] && [ -n "$nutzer" ] && einrichtung=1 && erstinstallation=1', text)
        self.assertIn('if { [ "${DEBCONF_RECONFIGURE:-}" != 1 ] || [ -n "$einrichtung" ] || [ -n "$marke_neu" ]; } && command -v systemctl', text)
        # only an account with the mark is handled, and under reconfigure only the person
        self.assertIn('[ -f "$DATEN/eingerichtet/$n_uid" ] && [ ! -L "$DATEN/eingerichtet/$n_uid" ] || continue', text)
        self.assertIn('if [ "${DEBCONF_RECONFIGURE:-}" = 1 ] && [ "$n" != "$nutzer" ]; then', text)
        self.assertIn('if { [ -n "$marke_neu" ] || [ -n "$erstinstallation" ]; } && [ "$n" = "$nutzer" ]; then', text)

    def test_the_scripts_are_valid_sh(self):
        for skript in ("postinst", "prerm", "postrm", "config", "werkbank-nutzer-einrichten"):
            r = subprocess.run(["sh", "-n", os.path.join(self.ORDNER, skript)], capture_output=True, text=True, check=False)
            self.assertEqual(r.returncode, 0, r.stderr)


class VerteilungWerkzeuge:
    """Stand-ins on the PATH and a fake tree for the setup script and the block `zuordnung`."""

    def einrichten_vorbereiten(self):
        self.w = os.path.realpath(tempfile.mkdtemp(prefix="wb-verteilung-"))
        self.bin = os.path.join(self.w, "bin")
        self.etc = os.path.join(self.w, "etc")
        self.daten = os.path.join(self.w, "var-lib-werkbank")
        for o in (self.bin, self.etc, self.daten):
            os.makedirs(o)
        self.journal = os.path.join(self.w, "journal")
        self.aufrufe = os.path.join(self.w, "aufrufe")
        self.tabelle = os.path.join(self.w, "passwd")
        self.antwort = os.path.join(self.w, "antwort")
        self.rc_datei = os.path.join(self.w, "rc")
        self.ausgabe_datei = os.path.join(self.w, "ausgabe")
        self.sperre_rc = os.path.join(self.w, "sperre-rc")
        self.debconf_datei = os.path.join(self.w, "config.dat")
        self.stub("stat", SPERRE_STAT)
        self.stub("getent", '#!/bin/sh\n[ "$1" = passwd ] || exit 2\nawk -F: -v k="$2" \'$1 == k || $3 == k {print; f = 1; exit} END {exit f ? 0 : 2}\' '
                  + shlex.quote(self.tabelle) + "\n")
        self.stub("logger", "#!/bin/sh\nshift 2\nprintf '%s\\n' \"$*\" >> " + shlex.quote(self.journal) + "\n")
        self.stub("flock", "#!/bin/sh\n[ \"$1\" = -u ] && exit 0\nexit $(cat " + shlex.quote(self.sperre_rc) + " 2>/dev/null || echo 0)\n")
        # a locked database of debconf (a package run holds it): nothing on stdout, exit 1, as measured in the VM
        self.gesperrt = os.path.join(self.w, "debconf-gesperrt")
        self.stub("debconf-communicate", "#!/bin/sh\ncat >/dev/null\n[ -e " + shlex.quote(self.gesperrt) + " ] && exit 1\ncat "
                  + shlex.quote(self.antwort) + " 2>/dev/null || echo '0 '\n")
        # a successful dpkg-reconfigure runs postinst, whose last step is the mark: the stand-in writes it for the uid in the file `marke-uid`
        self.stub("dpkg-reconfigure", "#!/bin/sh\nprintf '%s|%s|%s\\n' \"$SUDO_USER\" \"$WERKBANK_EINRICHTUNG\" \"$*\" >> " + shlex.quote(self.aufrufe)
                  + "\nrc=$(cat " + shlex.quote(self.rc_datei) + " 2>/dev/null || echo 0)\ncat " + shlex.quote(self.ausgabe_datei) + " 2>/dev/null\n"
                  + "if [ \"$rc\" = 0 ] && [ -f " + shlex.quote(os.path.join(self.w, "marke-uid")) + " ]; then rm -f " + shlex.quote(self.daten) + "/eingerichtet/*.nachholen; mkdir -p " + shlex.quote(self.daten)
                  + "/eingerichtet && : > " + shlex.quote(self.daten) + "/eingerichtet/$(cat " + shlex.quote(os.path.join(self.w, "marke-uid")) + "); fi\nexit $rc\n")

    def stub(self, name, text):
        pfad = os.path.join(self.bin, name)
        with open(pfad, "w", encoding="utf-8") as d:
            d.write(text)
        os.chmod(pfad, 0o755)

    def konten(self, konten):
        """konten: name -> {uid, heim}; the home folder is made when `heim` is true."""
        zeilen = []
        for name, k in konten.items():
            heim = os.path.join(self.w, "home", name)
            if k["heim"]:
                os.makedirs(heim, exist_ok=True)
            zeilen.append(f"{name}:x:{k['uid']}:{k['uid']}:Name,,,:{heim}:/bin/bash\n")
        with open(self.tabelle, "w", encoding="utf-8") as d:
            d.write("".join(zeilen))

    def umgebung(self):
        return {"PATH": self.bin + ":" + os.environ.get("PATH", "/usr/bin:/bin"), "LC_ALL": "C"}

    def zeilen(self, pfad):
        return lesen(pfad).splitlines() if os.path.exists(pfad) else []


def verteilung_faelle():
    ordner = os.path.join(RUST, "spec", "paket")
    fall = {}
    for n in sorted(os.listdir(os.path.join(ordner, "faelle"))):
        if n.startswith("verteilung-"):
            with open(os.path.join(ordner, "faelle", n), encoding="utf-8") as d:
                f = json.load(d)
            with open(os.path.join(ordner, "erwartet", n), encoding="utf-8") as d:
                fall[n[:-5]] = (f, json.load(d))
    return fall


class VerteilungFaelle(VerteilungWerkzeuge, unittest.TestCase):
    """Every case `verteilung-*` of the contract against the real text of `werkbank-nutzer-einrichten` (and of the block `zuordnung` of postinst), run with
    stand-ins: the lines, the exit code and whether the setup ran (dpkg-reconfigure called, mark written) must equal the expectation of the case."""

    def setUp(self):
        self.einrichten_vorbereiten()
        text = lesen(os.path.join(HIER, PLATTFORM, "werkbank-nutzer-einrichten"))
        for alt, neu in (("ETCW=/etc/werkbank\n", "ETCW=" + shlex.quote(self.etc) + "\n"),
                         ("DATEN=/var/lib/werkbank\n", "DATEN=" + shlex.quote(self.daten) + "\n"),
                         ("DEBCONF_DATEI=/var/cache/debconf/config.dat\n", "DEBCONF_DATEI=" + shlex.quote(self.debconf_datei) + "\n"),
                         ("WARTE=120\n", "WARTE=0\n"), ("debconf_lesen 10 ||", "debconf_lesen 0 ||"),
                         ("DPKG_SPERRE=/var/lib/dpkg/lock-frontend\n", "DPKG_SPERRE=" + shlex.quote(os.path.join(self.w, "dpkg-lock-frontend")) + "\n")):
            self.assertIn(alt, text)
            text = text.replace(alt, neu, 1)
        text = _sperre_umlenken(text, self.w)
        self.skript = os.path.join(self.w, "einrichten")
        with open(self.skript, "w", encoding="utf-8") as d:
            d.write(text)
        post = lesen(os.path.join(HIER, PLATTFORM, "postinst"))
        block = post[post.index("# --- zuordnung begin"):post.index("# --- zuordnung end")]
        self.postblock = os.path.join(self.w, "zuordnung.sh")
        with open(self.postblock, "w", encoding="utf-8") as d:
            d.write(block + '\nzuordnung "$1"\necho "$ZU_STAND $ZU_NAME $ZU_UID"\n')

    def tearDown(self):
        shutil.rmtree(self.w, ignore_errors=True)

    def vorbereiten(self, f):
        self.konten(f["konten"])
        if f["antwort"]:
            with open(self.antwort, "w", encoding="utf-8") as d:
                d.write("0 " + f["antwort"] + "\n")
        with open(self.debconf_datei, "w", encoding="utf-8") as d:  # the form of debconf, with a neighbour before and after
            d.write("Name: werkbank/admin\nTemplate: werkbank/admin\nValue: falsch\nOwners: werkbank\n\n"
                    "Name: werkbank/nutzer\nTemplate: werkbank/nutzer\n" + ("Value: " + f["antwort"] + "\n" if f["antwort"] else "")
                    + "Owners: werkbank\nFlags: seen\n\nName: werkbank/zuletzt\nTemplate: werkbank/zuletzt\nValue: falsch\nOwners: werkbank\n\n")
        if f.get("marke") or f.get("spuren"):
            stand, name, uid = self.ref_zuordnung(f)
            if f.get("marke"):
                os.makedirs(os.path.join(self.daten, "eingerichtet"), exist_ok=True)
                with open(os.path.join(self.daten, "eingerichtet", str(uid)), "w", encoding="utf-8") as d:
                    d.write("x\n")
            if f.get("nachholen"):
                with open(os.path.join(self.daten, "eingerichtet", str(uid) + ".nachholen"), "w", encoding="utf-8"):
                    pass
            if f.get("spuren"):
                with open(os.path.join(self.etc, "lauf.json"), "w", encoding="utf-8") as d:
                    d.write('{"zustand":"' + self.daten + "/" + str(name) + '"}\n')
        if f.get("debconf") == "belegt":
            with open(self.gesperrt, "w", encoding="utf-8") as d:
                d.write("1\n")
        if f["sperre"] == "belegt":
            with open(self.sperre_rc, "w", encoding="utf-8") as d:
                d.write("1\n")
        if f["dpkg"] == "belegt":
            with open(self.rc_datei, "w", encoding="utf-8") as d:
                d.write("2\n")
            with open(self.ausgabe_datei, "w", encoding="utf-8") as d:
                d.write("dpkg: error: dpkg frontend lock was locked by another process with pid 42\n")
        else:
            uid = f["konten"].get(f["antwort"], {}).get("uid", 0)
            with open(os.path.join(self.w, "marke-uid"), "w", encoding="utf-8") as d:
                d.write(str(uid))

    def ref_zuordnung(self, f):
        sys.path.insert(0, os.path.join(RUST, "spec", "paket"))
        import referenz
        return referenz.verteilung_zuordnung(f)

    def test_every_case_of_the_contract_matches_the_real_script(self):
        faelle = verteilung_faelle()
        self.assertGreaterEqual(len(faelle), 22)
        for name, (f, erw) in faelle.items():
            self.tearDown()
            self.setUp()
            self.vorbereiten(f)
            env = self.umgebung()
            if f["sudo_user"]:
                env["SUDO_USER"] = f["sudo_user"]
            if f["ort"] == "skript":
                r = subprocess.run([UBUNTU_SH, self.skript, str(f["anmeldung"])], capture_output=True, text=True, check=False, env=env)
                self.assertEqual(r.returncode, erw["rc"], (name, r.stdout, r.stderr))
                self.assertEqual(self.zeilen(self.journal), erw["zeilen"], name)
                self.assertEqual(r.stdout.splitlines(), erw["zeilen"], name)
                self.assertEqual(os.path.exists(self.aufrufe), erw["aktion"] == "einrichten" or f["dpkg"] == "belegt", name)
                if erw["aktion"] == "einrichten":
                    # the setup runs without SUDO_USER: only WERKBANK_EINRICHTUNG=1 and the quiet frontend
                    self.assertEqual(self.zeilen(self.aufrufe), ["|1|-f noninteractive werkbank"] if not f["sudo_user"] else ["anna|1|-f noninteractive werkbank"], name)
            elif f["ort"] == "stand":
                r = subprocess.run([UBUNTU_SH, self.skript, "--stand"], capture_output=True, text=True, check=False, env=env)
                self.assertEqual((r.returncode, r.stdout.splitlines()), (0, erw["zeilen"]), (name, r.stderr))
            else:
                r = subprocess.run([UBUNTU_SH, self.postblock, f["antwort"]], capture_output=True, text=True, check=False, env=env)
                stand = r.stdout.split()[0] if r.stdout.split() else ""
                if erw["aktion"] == "einrichten":
                    self.assertEqual(stand, "bereit", (name, r.stdout, r.stderr))
                elif erw["zeilen"] == ["werkbank: wartet auf das zugeordnete Konto"]:
                    self.assertEqual(stand, "wartet", name)
                elif erw["zeilen"] == ["werkbank: keine Zuordnung"]:
                    self.assertEqual(stand, "keine-zuordnung", name)
                else:  # a busy lock: the block decides `bereit`, postinst then logs the line of the case (checked as text of postinst)
                    self.assertEqual(stand, "bereit", name)
                    self.assertIn('log "' + erw["zeilen"][0] + '"', lesen(os.path.join(HIER, PLATTFORM, "postinst")), name)
        self.tearDown()

    def test_the_lines_of_postinst_for_no_assignment_and_a_waiting_account_stand_in_the_case_statement(self):
        text = lesen(os.path.join(HIER, PLATTFORM, "postinst"))
        self.assertIn('    wartet) log "werkbank: wartet auf das zugeordnete Konto" ;;\n    *) log "werkbank: keine Zuordnung" ;;', text)

    def test_a_failure_of_dpkg_reconfigure_other_than_the_lock_gives_its_code_and_no_wait(self):
        self.vorbereiten({"konten": {"anna": {"uid": 1001, "heim": True}}, "antwort": "anna", "sperre": "frei", "dpkg": "frei"})
        with open(self.rc_datei, "w", encoding="utf-8") as d:
            d.write("3\n")
        with open(self.ausgabe_datei, "w", encoding="utf-8") as d:
            d.write("something else broke\n")
        r = subprocess.run([UBUNTU_SH, self.skript, "1001"], capture_output=True, text=True, check=False, env=self.umgebung())
        self.assertEqual(r.returncode, 3, r.stderr)
        self.assertIn("werkbank: nutzer-einrichten: dpkg-reconfigure gescheitert, Code 3", self.zeilen(self.journal))

    def test_a_setup_that_ends_with_rc_0_but_without_the_mark_is_reported_and_exits_1(self):
        self.vorbereiten({"konten": {"anna": {"uid": 1001, "heim": True}}, "antwort": "anna", "sperre": "frei", "dpkg": "frei"})
        os.remove(os.path.join(self.w, "marke-uid"))
        r = subprocess.run([UBUNTU_SH, self.skript, "1001"], capture_output=True, text=True, check=False, env=self.umgebung())
        self.assertEqual(r.returncode, 1, r.stderr)
        self.assertIn("werkbank: nutzer-einrichten: Einrichtung unvollstaendig, keine Marke", self.zeilen(self.journal))

    def test_the_look_before_the_lock_opens_neither_the_lock_nor_the_database_of_debconf(self):
        """Decision of the orchestrator, 22.12.2026 (alt: every login waited for the lock). `debconf-communicate` locks the database, and a postinst that loads
        the confmodule at that moment ends with 1, so the look before the lock reads the file of debconf only."""
        gerufen = os.path.join(self.w, "gerufen")
        lage = {"konten": {"anna": {"uid": 1001, "heim": True}, "bert": {"uid": 1002, "heim": True}}, "antwort": "anna", "sperre": "belegt", "dpkg": "frei", "marke": True}
        self.vorbereiten(lage)
        for name in ("flock", "debconf-communicate"):
            self.stub(name, "#!/bin/sh\necho " + name + " >> " + shlex.quote(gerufen) + "\nexit 1\n")
        for uid, zeile in (("1002", "anderes Konto"), ("1001", "Person steht schon fest")):
            r = subprocess.run([UBUNTU_SH, self.skript, uid], capture_output=True, text=True, check=False, env=self.umgebung())
            self.assertEqual((r.returncode, r.stdout.splitlines()), (0, ["werkbank: nutzer-einrichten: " + zeile]), r.stderr)
        # without the file of debconf the mark alone is enough for the finished person
        os.remove(self.debconf_datei)
        r = subprocess.run([UBUNTU_SH, self.skript, "1001"], capture_output=True, text=True, check=False, env=self.umgebung())
        self.assertEqual((r.returncode, r.stdout.splitlines()), (0, ["werkbank: nutzer-einrichten: Person steht schon fest"]), r.stderr)
        self.assertFalse(os.path.exists(gerufen))
        # another account cannot be decided without the file: it goes to the lock as before
        r = subprocess.run([UBUNTU_SH, self.skript, "1002"], capture_output=True, text=True, check=False, env=self.umgebung())
        self.assertEqual(r.returncode, 75, r.stderr)
        self.assertEqual(set(self.zeilen(gerufen)), {"flock"})

    def test_a_postinst_that_leaves_the_person_out_writes_a_note_and_the_next_login_sets_the_person_up_once(self):
        """Decision of the orchestrator, 22.12.2026 (alt: no note; the mark of the earlier run ended every later login with `Person steht schon fest`)."""
        lage = {"konten": {"anna": {"uid": 1001, "heim": True}}, "antwort": "anna", "sperre": "frei", "dpkg": "frei", "marke": True}
        self.vorbereiten(lage)
        self.stub("install", "#!/bin/sh\nfor a; do z=$a; done\nmkdir -p \"$z\"\n")
        self.stub("chown", "#!/bin/sh\nexit 0\n")
        self.stub("id", "#!/bin/sh\necho 1001\n")
        post = lesen(os.path.join(HIER, PLATTFORM, "postinst"))
        note = post[post.index("# --- nachholen begin"):post.index("# --- nachholen end")]
        stelle = post[post.index('if [ -n "$nutzer" ] && [ "${WERKBANK_EINRICHTUNG:-}" != 1 ]'):post.index('gruppe=""\n[ -n "$nutzer" ] && gruppe=')]
        marke = post[post.index('marke_neu=""\nmarke_schreiben() {'):post.index("\nmarke_schreiben\n\n# --- neustart begin")]
        kopf = _journal_kopf(self.journal) + f"DATEN={shlex.quote(self.daten)}\nETCW={shlex.quote(self.etc)}\nnutzer=anna ZU_UID=1001\n"
        vermerk = os.path.join(self.daten, "eingerichtet", "1001.nachholen")

        def sh(text, **env):
            r = subprocess.run([UBUNTU_SH, "-c", kopf + text], capture_output=True, text=True, check=False, env=dict(self.umgebung(), **env))
            self.assertEqual(r.returncode, 0, r.stderr)
            return r.stdout

        sh(note + stelle, WERKBANK_SPERRE="1")
        self.assertFalse(os.path.exists(vermerk), "a run with the lock leaves no note")
        aus = sh(note + stelle + 'echo "nutzer=$nutzer"\n', WERKBANK_SPERRE="0")
        self.assertIn("nutzer=\n", aus)
        self.assertTrue(os.path.isfile(vermerk))
        self.assertEqual(self.zeilen(self.journal), ["werkbank: Sperre der Einrichtung belegt, naechste Anmeldung"])
        r = subprocess.run([UBUNTU_SH, self.skript, "--stand"], capture_output=True, text=True, check=False, env=self.umgebung())
        self.assertEqual(r.stdout, "teilweise\n")
        for erwartet in ("1001 eingerichtet", "Person steht schon fest"):
            r = subprocess.run([UBUNTU_SH, self.skript, "1001"], capture_output=True, text=True, check=False, env=self.umgebung())
            self.assertEqual(r.returncode, 0, r.stderr)
            self.assertEqual(r.stdout.splitlines()[-1], "werkbank: nutzer-einrichten: " + erwartet)
        self.assertEqual(len(self.zeilen(self.aufrufe)), 1)
        # the real marke_schreiben removes the note only when the files of the person are there
        sh(note + stelle, WERKBANK_SPERRE="0")
        sh(marke + "\nmarke_schreiben\n")
        self.assertTrue(os.path.exists(vermerk), "no lauf.json: the note stays")
        os.makedirs(os.path.join(self.daten, "anna"))
        with open(os.path.join(self.etc, "lauf.json"), "w", encoding="utf-8") as d:
            d.write('{"zustand":"' + self.daten + '/anna"}\n')
        sh(marke + "\nmarke_schreiben\n")
        self.assertFalse(os.path.exists(vermerk))
        self.assertTrue(os.path.isfile(os.path.join(self.daten, "eingerichtet", "1001")))

    def test_a_uid_that_is_no_number_is_another_account(self):
        self.vorbereiten({"konten": {"anna": {"uid": 1001, "heim": True}}, "antwort": "anna", "sperre": "frei", "dpkg": "frei"})
        for uid in ("", "abc", "1;2"):
            r = subprocess.run([UBUNTU_SH, self.skript, uid], capture_output=True, text=True, check=False, env=self.umgebung())
            self.assertEqual(r.returncode, 0)
        self.assertFalse(os.path.exists(self.aufrufe))
        self.assertEqual(set(self.zeilen(self.journal)), {"werkbank: nutzer-einrichten: anderes Konto"})

    def test_the_rerun_after_a_partial_setup_is_the_same_call_as_the_first_run(self):
        # traces without a mark: the case `skript-teilstand-ohne-marke` runs the full setup again; here the call is the same one as in a clean start
        self.vorbereiten({"konten": {"anna": {"uid": 1001, "heim": True}}, "antwort": "anna", "sperre": "frei", "dpkg": "frei", "spuren": True})
        with open(os.path.join(self.etc, "lauf.json"), "w", encoding="utf-8") as d:
            d.write('{"zustand":"' + self.daten + '/anna"}\n')
        r = subprocess.run([UBUNTU_SH, self.skript, "1001"], capture_output=True, text=True, check=False, env=self.umgebung())
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertEqual(self.zeilen(self.aufrufe), ["|1|-f noninteractive werkbank"])
        r = subprocess.run([UBUNTU_SH, self.skript, "1001"], capture_output=True, text=True, check=False, env=self.umgebung())
        self.assertEqual(self.zeilen(self.aufrufe), ["|1|-f noninteractive werkbank"], "the mark now stops the second login")
        self.assertIn("werkbank: nutzer-einrichten: Person steht schon fest", r.stdout)


class SperreEchtes(unittest.TestCase):
    """Mechanism 1 (decision of the orchestrator, 21.12.2026): two runs of the `sperre` block never hold the lock at the same time, and the one that has to
    wait writes one fixed line. A stand-in `flock` of the tests takes a real `flock(2)` on the inherited file descriptor 9, like flock(1) does."""

    FLOCK = (
        "#!/usr/bin/env python3\n"
        "import fcntl, sys\n"
        "a = sys.argv[1:]\n"
        "if a == ['-n', '9']:\n"
        "    wie = fcntl.LOCK_EX | fcntl.LOCK_NB\n"
        "elif a == ['-u', '9']:\n"
        "    wie = fcntl.LOCK_UN\n"
        "elif len(a) == 3 and a[0] == '-w' and a[2] == '9':\n"
        "    import time\n"
        "    ende = time.time() + float(a[1])\n"
        "    while True:\n"
        "        try:\n"
        "            fcntl.flock(9, fcntl.LOCK_EX | fcntl.LOCK_NB)\n"
        "            sys.exit(0)\n"
        "        except OSError:\n"
        "            if time.time() > ende:\n"
        "                sys.exit(1)\n"
        "            time.sleep(0.05)\n"
        "else:\n"
        "    sys.exit(2)\n"
        "try:\n"
        "    fcntl.flock(9, wie)\n"
        "except OSError:\n"
        "    sys.exit(1)\n")

    def setUp(self):
        self.w = os.path.realpath(tempfile.mkdtemp())
        os.makedirs(os.path.join(self.w, "bin"))
        with open(os.path.join(self.w, "bin", "flock"), "w", encoding="utf-8") as d:
            d.write(self.FLOCK)
        os.chmod(os.path.join(self.w, "bin", "flock"), 0o755)
        with open(os.path.join(self.w, "bin", "stat"), "w", encoding="utf-8") as d:
            d.write(SPERRE_STAT)
        os.chmod(os.path.join(self.w, "bin", "stat"), 0o755)
        self.ordner = os.path.join(self.w, "einrichtung")
        self.sperre = os.path.join(self.ordner, "sperre")
        self.journal = os.path.join(self.w, "journal")
        self.spur = os.path.join(self.w, "spur")

    def tearDown(self):
        shutil.rmtree(self.w, ignore_errors=True)

    def lauf(self, skript, name, halten):
        """Starts `sh` with the block of `skript`: takes the lock, writes `<name> hat` into the trace, holds it `halten` seconds, writes `<name> frei`."""
        text = lesen(os.path.join(HIER, PLATTFORM, skript))
        zeile = re.search(r'^SPERRE_ZEILE=.*$', text, re.M).group(0)
        block = _sperre_umlenken(text[text.index("# --- sperre begin"):text.index("# --- sperre end")], self.w)
        prog = (_journal_kopf(self.journal) + zeile + "\n" + block +
                f'sperre_nehmen 20 || exit 3\necho "{name} hat" >> {shlex.quote(self.spur)}\nsleep {halten}\n'
                f'echo "{name} frei" >> {shlex.quote(self.spur)}\n')
        env = dict(os.environ, PATH=os.path.join(self.w, "bin") + os.pathsep + os.environ["PATH"])
        return subprocess.Popen([UBUNTU_SH, "-c", prog], env=env, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)

    def test_the_second_run_waits_until_the_first_has_ended_and_says_so_once(self):
        import time
        for skript, zeile in (("postinst", "werkbank: Sperre der Einrichtung belegt, wartet"),
                              ("werkbank-nutzer-einrichten", "werkbank: nutzer-einrichten: Sperre belegt, wartet")):
            with self.subTest(skript):
                for p in (self.journal, self.spur):
                    if os.path.exists(p):
                        os.remove(p)
                a = self.lauf(skript, "A", 1.5)
                time.sleep(0.4)
                b = self.lauf(skript, "B", 0)
                for p in (a, b):
                    p.communicate(timeout=30)
                    self.assertEqual(p.returncode, 0)
                self.assertEqual(_journal(self.spur), ["A hat", "A frei", "B hat", "B frei"])
                self.assertEqual(_journal(self.journal), [zeile])

    def test_a_free_lock_is_taken_without_a_line_and_a_lock_that_stays_busy_gives_1_after_the_wait(self):
        import time
        a = self.lauf("postinst", "A", 0)
        a.communicate(timeout=30)
        self.assertEqual((a.returncode, _journal(self.journal)), (0, []))
        # a holder that outlasts the wait: the wait of 20 seconds is long, so the run is shortened here by a block with a wait of 1 second
        text = lesen(os.path.join(HIER, PLATTFORM, "postinst"))
        block = _sperre_umlenken(text[text.index("# --- sperre begin"):text.index("# --- sperre end")], self.w)
        prog = _journal_kopf(self.journal) + 'SPERRE_ZEILE=wartet\n' + block + "sperre_nehmen 1\necho rc=$?\n"
        env = dict(os.environ, PATH=os.path.join(self.w, "bin") + os.pathsep + os.environ["PATH"])
        halter = subprocess.Popen([UBUNTU_SH, "-c", f'exec 9>>{shlex.quote(self.sperre)}; flock -n 9; sleep 4'], env=env)
        time.sleep(0.4)
        r = subprocess.run([UBUNTU_SH, "-c", prog], env=env, capture_output=True, text=True, check=False)
        halter.wait(timeout=30)
        self.assertEqual(r.stdout.split(), ["rc=1"])

    UNSICHER = "werkbank: Ordner der Sperre /run/werkbank-einrichtung nicht sicher oder nicht nutzbar"

    def dash(self, prog, **env):
        """Runs `prog` under dash, the /bin/sh of Ubuntu (else under `sh`): a failed redirection of a special builtin ends a script there, as POSIX asks."""
        umgebung = dict(os.environ, PATH=os.path.join(self.w, "bin") + os.pathsep + os.environ["PATH"], **env)
        return subprocess.run([UBUNTU_SH, "-c", prog], env=umgebung, capture_output=True, text=True, check=False, timeout=60)

    def block(self, name="sperre", skript="postinst"):
        text = lesen(os.path.join(HIER, PLATTFORM, skript))
        return _sperre_umlenken("\n" + text[text.index(f"# --- {name} begin"):text.index(f"# --- {name} end")], self.w) if name == "sperre" else \
            text[text.index(f"# --- {name} begin"):text.index(f"# --- {name} end")].replace(
                "ALTE_SPERRE=/run/lock/werkbank-einrichten.lock\n", "ALTE_SPERRE=" + shlex.quote(os.path.join(self.w, "alte-sperre")) + "\n")

    def test_a_lock_file_that_cannot_be_opened_gives_1_and_the_script_goes_on_under_dash(self):
        """Decision of the orchestrator, 22.12.2026. Counterproof: with `exec` instead of `command exec` dash ends the script at the failed redirection."""
        os.makedirs(self.sperre)  # a folder in the place of the lock file
        os.chmod(self.ordner, 0o700)
        for skript in ("postinst", "werkbank-nutzer-einrichten", "werkbank-ca-zulassung"):
            block = self.block(skript=skript)
            self.assertEqual(block.count("command exec 9>>"), 1)
            prog = _journal_kopf(self.journal) + "SPERRE_ZEILE=wartet\n" + block + "sperre_nehmen 1\necho rc=$?\n"
            r = self.dash(prog)
            self.assertEqual((r.returncode, r.stdout.split()[-1:]), (0, ["rc=1"]), (skript, r.stderr))
            self.assertEqual(_journal(self.journal), [self.UNSICHER], skript)
            os.remove(self.journal)
            r = self.dash(prog.replace("command exec 9>>", "exec 9>>"))
            self.assertNotEqual(r.returncode, 0, skript)
            self.assertNotIn("rc=", r.stdout, skript)

    def test_the_folder_of_the_lock_is_made_0700_with_a_file_0600_and_the_umask_comes_back(self):
        r = self.dash(_journal_kopf(self.journal) + "umask 022\nSPERRE_ZEILE=wartet\n" + self.block() + "sperre_nehmen 1\necho rc=$?\numask\n")
        self.assertEqual(r.stdout.split(), ["rc=0", "0022"], r.stderr)
        self.assertEqual([stat.S_IMODE(os.stat(p).st_mode) for p in (self.ordner, self.sperre)], [0o700, 0o600])
        self.assertEqual(_journal(self.journal), [])

    def test_a_folder_of_the_lock_that_is_not_safe_is_refused_with_one_line_and_nothing_is_created_in_it(self):
        fremd = os.path.join(self.w, "fremd")
        os.makedirs(fremd, 0o700)

        def ordner(modus):
            os.mkdir(self.ordner)
            os.chmod(self.ordner, modus)

        prog = _journal_kopf(self.journal) + "SPERRE_ZEILE=wartet\n" + self.block() + "sperre_nehmen 1\necho rc=$?\n"
        for name, bauen, env in (("link", lambda: os.symlink(fremd, self.ordner), {}), ("file", lambda: open(self.ordner, "w", encoding="utf-8").close(), {}),
                                 ("mode 0755", lambda: ordner(0o755), {}), ("mode 1777", lambda: ordner(0o1777), {}),
                                 ("another owner", lambda: ordner(0o700), {"WB_STAT_UID": "1002"})):
            with self.subTest(name):
                bauen()
                r = self.dash(prog, **env)
                self.assertEqual((r.returncode, r.stdout.split()[-1:]), (0, ["rc=1"]), r.stderr)
                self.assertEqual(_journal(self.journal), [self.UNSICHER])
                self.assertFalse(os.path.exists(self.sperre))
                self.assertEqual(os.listdir(fremd), [])
                os.remove(self.journal)
                if os.path.isdir(self.ordner) and not os.path.islink(self.ordner):
                    os.rmdir(self.ordner)
                else:
                    os.remove(self.ordner)

    def test_the_old_lock_is_a_help_only_and_nothing_at_its_path_can_stop_or_hold_the_script(self):
        """Upgrade from a package with the lock in /run/lock (decision of the orchestrator, 22.12.2026): postinst takes that lock too, for a short wait, and only
        when it is a plain file of root. A fifo would block the open, a folder would fail it."""
        import time
        alt = os.path.join(self.w, "alte-sperre")
        ziel = os.path.join(self.w, "ziel")
        open(ziel, "w", encoding="utf-8").close()
        block = self.block("alte-sperre")
        self.assertIn("ALTE_WARTE=10\n", block)
        # after the call the program says whether it holds a lock on the file behind descriptor 8
        prog = block.replace("ALTE_WARTE=10", "ALTE_WARTE=1") + "alte_sperre_nehmen\necho rc=$?\n(: <&8) 2>/dev/null && echo offen\nexit 0\n"
        for name, bauen, env in (("nothing", lambda: None, {}), ("folder", lambda: os.mkdir(alt), {}), ("fifo", lambda: os.mkfifo(alt), {}),
                                 ("link", lambda: os.symlink(ziel, alt), {}),
                                 ("file of another account", lambda: open(alt, "w", encoding="utf-8").close(), {"WB_STAT_UID": "1002"})):
            with self.subTest(name):
                bauen()
                r = self.dash(prog, **env)
                self.assertEqual((r.returncode, r.stdout.split()), (0, ["rc=0"]), r.stderr)
                if name == "nothing":
                    self.assertFalse(os.path.lexists(alt), "the old lock is never created")
                elif name == "folder":
                    os.rmdir(alt)
                else:
                    os.remove(alt)
        open(alt, "w", encoding="utf-8").close()
        r = self.dash(prog)
        self.assertEqual(r.stdout.split(), ["rc=0", "offen"], r.stderr)
        # a holder that outlasts the wait delays the run by that wait only
        h = subprocess.Popen([sys.executable, "-c", "import fcntl, sys, time\nf = open(sys.argv[1])\nfcntl.flock(f, fcntl.LOCK_EX)\nprint('da', flush=True)\ntime.sleep(30)\n", alt],
                             stdout=subprocess.PIPE, text=True)
        try:
            self.assertEqual(h.stdout.readline().strip(), "da")
            start = time.time()
            r = self.dash(prog)
            self.assertLess(time.time() - start, 15)
            self.assertEqual((r.returncode, r.stdout.split()[:1]), (0, ["rc=0"]))
        finally:
            h.kill()
            h.wait()
            h.stdout.close()


class CaSperre(unittest.TestCase):
    """The command `werkbank-ca-zulassung` writes `lauf.json` only under the lock of the setup (decision of the orchestrator, 21.12.2026; alt: no lock, the
    later writer won). The script runs as a copy in a fake tree; the copy differs in `ETCW`, the body of `ca_uid`, the lock file and the wait. The stand-in
    `flock` of `SperreEchtes` takes a real `flock(2)` on the inherited file descriptor 9, like flock(1) does."""

    SKRIPT = os.path.join(HIER, PLATTFORM, "werkbank-ca-zulassung")
    WARTE = "WARTE=120\n"
    WARTEZEILE = "werkbank: ca-zulassung: Sperre belegt, wartet"
    ENDEZEILE = "werkbank: ca-zulassung: Sperre belegt, nichts geaendert"

    def setUp(self):
        self.w = os.path.realpath(tempfile.mkdtemp(prefix="wb-ca-sperre-"))
        self.etc = os.path.join(self.w, "etc")
        self.bin = os.path.join(self.w, "bin")
        os.makedirs(self.etc)
        os.makedirs(self.bin)
        self.journal = os.path.join(self.w, "journal")
        self.sperre = os.path.join(self.w, "einrichtung", "sperre")
        os.mkdir(os.path.dirname(self.sperre), 0o700)
        for name, text in (("flock", SperreEchtes.FLOCK), ("stat", SPERRE_STAT), ("chown", "#!/bin/sh\nexit 0\n"),
                           ("logger", "#!/bin/sh\nprintf '%s\\n' \"$*\" >> " + shlex.quote(self.journal) + "\n")):
            with open(os.path.join(self.bin, name), "w", encoding="utf-8") as d:
                d.write(text)
            os.chmod(os.path.join(self.bin, name), 0o755)
        self.lauf = os.path.join(self.etc, "lauf.json")
        self.inhalt = '{"fassung":1,"ca_zulassung":"offen"}\n'
        with open(self.lauf, "w", encoding="utf-8") as d:
            d.write(self.inhalt)
        self.halter_prozesse = []

    def tearDown(self):
        for h in self.halter_prozesse:
            h.kill()
            h.wait()
        shutil.rmtree(self.w, ignore_errors=True)

    def skript(self, warte):
        text = lesen(self.SKRIPT)
        for alt in ("ETCW=/etc/werkbank\n", "ca_uid() {\n    id -u 2>/dev/null\n}\n", self.WARTE):
            self.assertEqual(text.count(alt), 1, alt)
        text = text.replace("ETCW=/etc/werkbank\n", "ETCW=" + shlex.quote(self.etc) + "\n")
        text = text.replace("ca_uid() {\n    id -u 2>/dev/null\n}\n", "ca_uid() {\n    echo 0\n}\n")
        text = _sperre_umlenken(text, self.w)
        text = text.replace(self.WARTE, "WARTE=%d\n" % warte)
        pfad = os.path.join(self.w, "werkbank-ca-zulassung")
        with open(pfad, "w", encoding="utf-8") as d:
            d.write(text)
        return pfad

    def halten(self, sekunden):
        """A process that holds the lock file with flock(2) for `sekunden` seconds; returns when it holds it."""
        prog = "import fcntl, sys, time\nf = open(sys.argv[1], 'a')\nfcntl.flock(f, fcntl.LOCK_EX)\nprint('da', flush=True)\ntime.sleep(float(sys.argv[2]))\n"
        h = subprocess.Popen([sys.executable, "-c", prog, self.sperre, str(sekunden)], stdout=subprocess.PIPE, text=True)
        self.halter_prozesse.append(h)
        self.assertEqual(h.stdout.readline().strip(), "da")
        return h

    def starten(self, warte, args=("zugelassen",), env=None):
        umgebung = {"PATH": self.bin + os.pathsep + os.environ.get("PATH", "/usr/bin:/bin"), "LC_ALL": "C"}
        umgebung.update(env or {})
        return subprocess.Popen([UBUNTU_SH, self.skript(warte), *args], env=umgebung, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)

    def journal_zeilen(self):
        return [z.replace("-t werkbank-installation ", "", 1) for z in _journal(self.journal)]

    def test_a_free_lock_is_taken_without_a_waiting_line_and_the_value_is_written(self):
        p = self.starten(5)
        aus, fehler = p.communicate(timeout=30)
        self.assertEqual((p.returncode, fehler), (0, ""), aus)
        self.assertEqual(lesen(self.lauf), self.inhalt.replace('"offen"', '"zugelassen"'))
        zeilen = self.journal_zeilen()
        self.assertEqual(len(zeilen), 1, zeilen)
        self.assertIn("ca_zulassung zugelassen (vorher offen)", zeilen[0])

    def test_a_lock_that_is_held_and_freed_within_the_wait_gives_one_line_and_then_the_write(self):
        import time
        h = self.halten(1.5)
        start = time.time()
        p = self.starten(20)
        aus, fehler = p.communicate(timeout=60)
        dauer = time.time() - start
        h.wait(timeout=30)
        self.assertEqual(p.returncode, 0, (aus, fehler))
        self.assertGreater(dauer, 1.0, "the command waited for the holder")
        self.assertEqual(fehler.strip().splitlines(), [self.WARTEZEILE], "one fixed line on stderr")
        self.assertEqual(lesen(self.lauf), self.inhalt.replace('"offen"', '"zugelassen"'))
        zeilen = self.journal_zeilen()
        self.assertEqual(len(zeilen), 2, zeilen)
        self.assertEqual(zeilen[0], self.WARTEZEILE, "the waiting line comes first")
        self.assertIn("ca_zulassung zugelassen (vorher offen)", zeilen[1])

    def test_a_lock_that_stays_held_gives_the_code_75_one_clear_line_and_writes_nothing(self):
        self.halten(8)
        p = self.starten(1)
        aus, fehler = p.communicate(timeout=60)
        self.assertEqual(p.returncode, 75, (aus, fehler))
        self.assertEqual(aus, "")
        self.assertIn("die Sperre der Einrichtung bleibt belegt", fehler)
        self.assertIn("nichts geaendert", fehler)
        self.assertEqual(lesen(self.lauf), self.inhalt, "the file is untouched")
        self.assertEqual([n for n in os.listdir(self.etc) if n != "lauf.json"], [], "no temporary file stays")
        self.assertEqual(self.journal_zeilen(), [self.WARTEZEILE, self.ENDEZEILE])

    def test_no_variable_of_the_environment_skips_the_lock(self):
        # the setup never calls the command, so no caller holds the lock already; a variable that skips it would be a hole
        self.halten(8)
        for env in ({"WERKBANK_EINRICHTUNG": "1"}, {"WERKBANK_SPERRE": "1"}):
            with self.subTest(env):
                p = self.starten(1, env=env)
                aus, fehler = p.communicate(timeout=60)
                self.assertEqual(p.returncode, 75, (aus, fehler))
                self.assertEqual(lesen(self.lauf), self.inhalt)

    def test_a_folder_of_the_lock_that_is_not_safe_gives_the_code_75_and_writes_nothing(self):
        os.chmod(os.path.dirname(self.sperre), 0o755)
        p = self.starten(1)
        aus, fehler = p.communicate(timeout=30)
        self.assertEqual(p.returncode, 75, (aus, fehler))
        self.assertEqual(lesen(self.lauf), self.inhalt)
        self.assertEqual(self.journal_zeilen(), [SperreEchtes.UNSICHER, self.ENDEZEILE])

    def test_the_usage_check_comes_before_the_lock(self):
        self.halten(8)
        for args in (("maybe",), ("zugelassen", "offen"), ()):
            p = self.starten(1, args=args)
            p.communicate(timeout=30)
            self.assertEqual(p.returncode, 64, args)
        self.assertEqual(self.journal_zeilen(), [])

    def test_the_block_is_the_text_of_postinst_and_the_command_takes_it_before_it_writes(self):
        post = lesen(os.path.join(HIER, PLATTFORM, "postinst"))
        text = lesen(self.SKRIPT)

        def block(s):
            return s[s.index("# --- sperre begin"):s.index("# --- sperre end")]

        self.assertEqual(block(text), block(post))
        self.assertLess(text.index('sperre_nehmen "$WARTE"'), text.index('\nca_setzen "$1"\nexit'))


class DpkgSperre(VerteilungWerkzeuge, unittest.TestCase):
    """Mechanism 1 (decision of the orchestrator, 21.12.2026): `dpkg-reconfigure` takes no lock of dpkg (measured in the VM), so the setup script takes the
    frontend lock of dpkg itself, with the code 99 when it is held, and hands it on to `dpkg-reconfigure`; the lock of the setup comes before the debconf answer
    is read, and `postinst` takes it before the confmodule."""

    setUp = VerteilungFaelle.setUp
    tearDown = VerteilungFaelle.tearDown
    vorbereiten = VerteilungFaelle.vorbereiten
    ref_zuordnung = VerteilungFaelle.ref_zuordnung

    def halter(self, sekunden):
        """A process that holds the frontend lock of dpkg the way dpkg does (fcntl, write lock)."""
        prog = ("import fcntl, os, sys, time\n"
                "fd = os.open(sys.argv[1], os.O_RDWR | os.O_CREAT, 0o640)\n"
                "fcntl.lockf(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)\n"
                "print('gehalten', flush=True)\n"
                "time.sleep(float(sys.argv[2]))\n")
        p = subprocess.Popen([sys.executable, "-c", prog, os.path.join(self.w, "dpkg-lock-frontend"), str(sekunden)], stdout=subprocess.PIPE, text=True)
        self.assertEqual(p.stdout.readline().strip(), "gehalten")
        return p

    def test_a_held_lock_of_dpkg_ends_with_75_and_dpkg_reconfigure_never_runs(self):
        self.vorbereiten({"konten": {"anna": {"uid": 1001, "heim": True}}, "antwort": "anna", "sperre": "frei", "dpkg": "frei"})
        h = self.halter(20)
        try:
            r = subprocess.run([UBUNTU_SH, self.skript, "1001"], capture_output=True, text=True, check=False, env=self.umgebung(), timeout=60)
        finally:
            h.kill()
            h.wait()
        self.assertEqual(r.returncode, 75, r.stderr)
        self.assertEqual(self.zeilen(self.journal), ["werkbank: nutzer-einrichten: 1001 wird eingerichtet", "werkbank: nutzer-einrichten: dpkg belegt, naechste Anmeldung"])
        self.assertFalse(os.path.exists(self.aufrufe))

    def test_dpkg_reconfigure_runs_while_the_lock_of_dpkg_is_held_by_the_run_itself(self):
        self.vorbereiten({"konten": {"anna": {"uid": 1001, "heim": True}}, "antwort": "anna", "sperre": "frei", "dpkg": "frei"})
        spur = os.path.join(self.w, "sperre-gesehen")
        pruef = os.path.join(self.w, "pruefen.py")
        with open(pruef, "w", encoding="utf-8") as d:
            d.write("import fcntl, os, sys\n"
                    "fd = os.open(sys.argv[1], os.O_RDWR)\n"
                    "try:\n"
                    "    fcntl.lockf(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)\n"
                    "    open(sys.argv[2], 'w').write('frei')\n"
                    "except OSError:\n"
                    "    open(sys.argv[2], 'w').write('gehalten')\n")
        self.stub("dpkg-reconfigure", "#!/bin/sh\n" + shlex.quote(sys.executable) + " " + shlex.quote(pruef) + " " + shlex.quote(os.path.join(self.w, "dpkg-lock-frontend")) + " "
                  + shlex.quote(spur) + "\nmkdir -p " + shlex.quote(self.daten) + "/eingerichtet && : > " + shlex.quote(self.daten) + "/eingerichtet/1001\nexit 0\n")
        r = subprocess.run([UBUNTU_SH, self.skript, "1001"], capture_output=True, text=True, check=False, env=self.umgebung(), timeout=60)
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertEqual(lesen(spur), "gehalten")

    def test_the_lock_of_the_setup_comes_before_the_debconf_answer_in_the_script_and_before_the_confmodule_in_postinst(self):
        skript = lesen(os.path.join(HIER, PLATTFORM, "werkbank-nutzer-einrichten"))
        self.assertLess(skript.index("if ! sperre_nehmen \"$WARTE\"; then"), skript.index("if ! debconf_lesen \"$WARTE\"; then"))
        self.assertEqual(skript.count("sperre_nehmen \"$WARTE\""), 1)
        post = lesen(os.path.join(HIER, PLATTFORM, "postinst"))
        self.assertLess(post.index("# --- sperre end"), post.index(". /usr/share/debconf/confmodule"))
        self.assertLess(post.index("sperre_nehmen \"$WARTE\""), post.index(". /usr/share/debconf/confmodule"))
        self.assertEqual(post.count("sperre_nehmen \"$WARTE\""), 1)
        # step 1 asks the result of the early take, it takes nothing itself
        schritt = post[post.index("# Step 1: the user"):post.index('gruppe=""\n[ -n "$nutzer" ] && gruppe=')]
        self.assertNotIn("sperre_nehmen", schritt)
        self.assertIn('"${WERKBANK_SPERRE:-}" != 1', schritt)

    def test_the_early_take_of_postinst_waits_once_and_the_second_start_under_the_frontend_does_not_wait_again(self):
        import time
        post = lesen(os.path.join(HIER, PLATTFORM, "postinst"))
        kopf = post[post.index("log() {"):post.index("# The answer of the question werkbank/ca_zulassung")]
        kopf = _sperre_umlenken(kopf, self.w).replace("WARTE=120", "WARTE=1")
        FLOCK = SperreEchtes.FLOCK
        os.makedirs(os.path.join(self.w, "pbin"), exist_ok=True)
        with open(os.path.join(self.w, "pbin", "flock"), "w", encoding="utf-8") as d:
            d.write(FLOCK)
        os.chmod(os.path.join(self.w, "pbin", "flock"), 0o755)
        env = dict(self.umgebung(), PATH=os.path.join(self.w, "pbin") + os.pathsep + self.umgebung()["PATH"])
        prog = kopf + 'echo "SPERRE=$WERKBANK_SPERRE"\n'
        # the lock is free: taken, WERKBANK_SPERRE=1, and a second start (the variable is set) does not touch the lock
        r = subprocess.run([UBUNTU_SH, "-c", prog, "sh", "configure"], capture_output=True, text=True, check=False, env=env)
        self.assertEqual((r.stdout.split(), self.zeilen(self.journal)), (["SPERRE=1"], []))
        r = subprocess.run([UBUNTU_SH, "-c", prog, "sh", "configure"], capture_output=True, text=True, check=False, env=dict(env, WERKBANK_SPERRE="0"))
        self.assertEqual(r.stdout.split(), ["SPERRE=0"])
        # the setup runs (WERKBANK_EINRICHTUNG=1): it holds the lock already, postinst takes nothing and sets nothing
        r = subprocess.run([UBUNTU_SH, "-c", prog.replace('echo "SPERRE=$WERKBANK_SPERRE"', 'echo "SPERRE=${WERKBANK_SPERRE:-leer}"'), "sh", "configure"], capture_output=True,
                           text=True, check=False, env=dict(env, WERKBANK_EINRICHTUNG="1"))
        self.assertEqual(r.stdout.split(), ["SPERRE=leer"])
        # another holder: after the wait of one second the result is 0 and one line says that the run waited
        halter = subprocess.Popen([UBUNTU_SH, "-c", f'exec 9>>{shlex.quote(os.path.join(self.w, "einrichtung", "sperre"))}; flock -n 9; sleep 4'], env=env)
        time.sleep(0.5)
        r = subprocess.run([UBUNTU_SH, "-c", prog, "sh", "configure"], capture_output=True, text=True, check=False, env=env)
        halter.wait(timeout=30)
        self.assertEqual((r.stdout.split(), self.zeilen(self.journal)), (["SPERRE=0"], ["werkbank: Sperre der Einrichtung belegt, wartet"]))
        # the old lock counts only for an upgrade (`configure <earlier version>`), after the new one
        self.assertIn('[ -z "${2:-}" ] || alte_sperre_nehmen\n', kopf)
        self.assertLess(kopf.index('if sperre_nehmen "$WARTE"'), kopf.index('|| alte_sperre_nehmen'))


class StelleImPaket(unittest.TestCase):
    """The decision point of the person in the package (Entscheid des Orchestrators, 19.12.2026; contract rust/spec/paket, "Stelle"): the block `stelle` of postinst makes
    the folder and the two key files as the person and writes the install configuration; the unit, the line of the core unit and the entry in the list are fixed."""

    ZEILE_KEIN_HEIM = "werkbank: Stelle nicht eingerichtet, kein gueltiges Heim"
    ZEILE_SCHLUESSEL = "werkbank: Stelle nicht eingerichtet, Ordner oder Schluessel nicht angelegt"
    ZEILE_KONFIG = "werkbank: Konfiguration der Stelle nicht geschrieben"
    ZEILE_OHNE_SOCKET = "werkbank: Stelle nach 5 s ohne Socket, die Firma hat bis zum Neustart des Kerns keinen Admin"

    @classmethod
    def setUpClass(cls):
        cls.ref = _referenz()
        cls.ordner = os.path.join(HIER, PLATTFORM)
        cls.text = lesen(os.path.join(cls.ordner, "postinst"))
        cls.block = cls.text[cls.text.index("# --- stelle begin"):cls.text.index("# --- stelle end")]

    def lauf(self, t, heim="x", vorher=None, block=None, kopf_zusatz="", uid=1000, nutzer="nutzer1"):
        """Runs `stelle_einrichten` as postinst does (as the person: the stand-in of setpriv runs the command as the test user). Returns (journal, etc, heim)."""
        q = shlex.quote
        etc = os.path.join(t, "etc", "werkbank")
        heim_pfad = os.path.join(t, "heim")
        os.makedirs(os.path.join(heim_pfad, ".local", "state", "werkbank"), mode=0o700, exist_ok=True)
        for p in (".local", ".local/state", ".local/state/werkbank"):
            os.chmod(os.path.join(heim_pfad, p), 0o700)
        if vorher:
            vorher(heim_pfad)
        journal = os.path.join(t, "journal")
        kopf = (_journal_kopf(journal)
                + "setpriv() { while [ \"$1\" != -- ]; do shift; done; shift; \"$@\"; }\n"
                + "id() { echo 1000; }\n"
                + f"ETCW={q(etc)}\nDATEN=/var/lib/werkbank\nnutzer={q(nutzer)}\nuid={uid}\nDK_HEIM={q(heim_pfad if heim == 'x' else heim)}\n" + kopf_zusatz)
        r = subprocess.run(["sh", "-c", kopf + (block or self.block) + "\nstelle_einrichten\n"], capture_output=True, text=True, check=False)
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertEqual(r.stdout + r.stderr, "", "the step prints nothing")
        return [z.removeprefix("-t werkbank-installation ") for z in _journal(journal)], etc, heim_pfad

    def schluessel(self, heim):
        s = os.path.join(heim, ".local", "state", "werkbank", "stelle")
        return s, os.path.join(s, "h1.schluessel"), os.path.join(s, "schein.schluessel")

    def test_a_first_run_makes_the_folder_the_two_keys_and_the_configuration(self):
        with tempfile.TemporaryDirectory() as t0:
            t = os.path.realpath(t0)
            journal, etc, heim = self.lauf(t)
            self.assertEqual(journal, [])
            s, h1, schein = self.schluessel(heim)
            self.assertEqual(stat.S_IMODE(os.stat(s).st_mode), 0o700)
            roh = {}
            for pfad in (h1, schein):
                st = os.lstat(pfad)
                self.assertTrue(stat.S_ISREG(st.st_mode))
                self.assertEqual(stat.S_IMODE(st.st_mode), 0o600)
                self.assertEqual(st.st_size, 32)
                roh[pfad] = open(pfad, "rb").read()
            self.assertNotEqual(roh[h1], roh[schein], "two different keys")
            self.assertEqual(sorted(os.listdir(s)), ["h1.schluessel", "personen", "protokoll", "schein.schluessel"], "no temporary file stays behind")
            for d in ("protokoll", "personen"):
                self.assertEqual(stat.S_IMODE(os.stat(os.path.join(s, d)).st_mode), 0o700)
                self.assertEqual(os.listdir(os.path.join(s, d)), [], "the program fills them")
            konfig = os.path.join(etc, "stelle", "1000.json")
            self.assertEqual(stat.S_IMODE(os.stat(konfig).st_mode), 0o644)
            self.assertEqual(sorted(os.listdir(os.path.join(etc, "stelle"))), ["1000.json"])
            soll = self.ref.stelle_konfig("nutzer1", 1000, heim)
            self.assertEqual(json.loads(lesen(konfig)), soll)
            # the key material is in no file of the configuration and in no line of the journal
            for geheim in roh.values():
                self.assertNotIn(geheim, open(konfig, "rb").read())
                self.assertNotIn(geheim.hex(), lesen(konfig))
                self.assertNotIn(geheim.hex(), "\n".join(journal))

    def test_the_configuration_has_exactly_the_keys_of_the_closed_form(self):
        with tempfile.TemporaryDirectory() as t0:
            t = os.path.realpath(t0)
            _, etc, _ = self.lauf(t)
            konfig = json.loads(lesen(os.path.join(etc, "stelle", "1000.json")))
        self.assertEqual(sorted(konfig), sorted(("fassung", "ordner", "erlaubt", "einstellungen", "schluessel_h1", "schluessel_schein", "protokoll", "personenbezug",
                                                 "vorgabe", "firmenvorgabe")))
        self.assertEqual(konfig["erlaubt"], {"kern": [{"uid": 1000}], "hub": [{"uid": 1000}], "mensch": [{"uid": 1000}]})
        for schluessel in ("brain_mensch", "konsole", "schluessel_h1_bm", "brain_mensch_ort", "konsole_ort"):
            self.assertNotIn(schluessel, konfig)

    def test_a_second_run_changes_no_key_and_writes_the_same_configuration(self):
        with tempfile.TemporaryDirectory() as t0:
            t = os.path.realpath(t0)
            _, etc, heim = self.lauf(t)
            _, h1, schein = self.schluessel(heim)
            vorher = (open(h1, "rb").read(), open(schein, "rb").read(), lesen(os.path.join(etc, "stelle", "1000.json")))
            os.chmod(h1, 0o600)
            journal, etc, heim = self.lauf(t)
            self.assertEqual(journal, [])
            self.assertEqual((open(h1, "rb").read(), open(schein, "rb").read(), lesen(os.path.join(etc, "stelle", "1000.json"))), vorher)

    def test_an_existing_key_stays_even_when_the_other_one_is_missing(self):
        with tempfile.TemporaryDirectory() as t0:
            t = os.path.realpath(t0)
            _, etc, heim = self.lauf(t)
            _, h1, schein = self.schluessel(heim)
            alt = open(h1, "rb").read()
            os.unlink(schein)
            journal, etc, heim = self.lauf(t)
            self.assertEqual(journal, [])
            self.assertEqual(open(h1, "rb").read(), alt)
            self.assertEqual(os.stat(schein).st_size, 32)

    def test_a_key_with_the_wrong_mode_or_size_stays_untouched_and_nothing_is_configured(self):
        def modus(heim):
            os.makedirs(self.schluessel(heim)[0], mode=0o700)
            with open(self.schluessel(heim)[1], "wb") as d:
                d.write(b"k" * 32)
            os.chmod(self.schluessel(heim)[1], 0o640)

        def groesse(heim):
            os.makedirs(self.schluessel(heim)[0], mode=0o700)
            with open(self.schluessel(heim)[2], "wb") as d:
                d.write(b"k" * 31)
            os.chmod(self.schluessel(heim)[2], 0o600)

        for name, vorher, pfad_nr, soll_modus in (("mode", modus, 1, 0o640), ("size", groesse, 2, 0o600)):
            with self.subTest(name), tempfile.TemporaryDirectory() as t0:
                t = os.path.realpath(t0)
                journal, etc, heim = self.lauf(t, vorher=vorher)
                self.assertEqual(journal, [self.ZEILE_SCHLUESSEL])
                pfad = self.schluessel(heim)[pfad_nr]
                self.assertEqual(stat.S_IMODE(os.stat(pfad).st_mode), soll_modus, "the rights are never changed afterwards")
                self.assertFalse(os.path.exists(os.path.join(etc, "stelle")), "no configuration, so no `lauf.stelle`")

    def test_a_link_at_the_folder_or_at_a_key_is_not_followed(self):
        def ordner_link(heim):
            os.makedirs(os.path.join(os.path.dirname(heim), "fremd"))
            os.symlink(os.path.join(os.path.dirname(heim), "fremd"), self.schluessel(heim)[0])

        def schluessel_link(heim):
            os.makedirs(self.schluessel(heim)[0], mode=0o700)
            os.makedirs(os.path.join(os.path.dirname(heim), "fremd"))
            with open(os.path.join(os.path.dirname(heim), "fremd", "k"), "wb") as d:
                d.write(b"k" * 32)
            os.symlink(os.path.join(os.path.dirname(heim), "fremd", "k"), self.schluessel(heim)[1])

        for name, vorher in (("folder", ordner_link), ("key", schluessel_link)):
            with self.subTest(name), tempfile.TemporaryDirectory() as t0:
                t = os.path.realpath(t0)
                journal, etc, heim = self.lauf(t, vorher=vorher)
                self.assertEqual(journal, [self.ZEILE_SCHLUESSEL])
                self.assertEqual(os.listdir(os.path.join(t, "fremd")), ["k"] if name == "key" else [])
                self.assertFalse(os.path.exists(os.path.join(etc, "stelle")))

    def test_a_link_at_a_home_level_stops_the_step(self):
        def verweis(heim):
            ziel = os.path.join(os.path.dirname(heim), "fremd")
            os.makedirs(ziel)
            os.rename(os.path.join(heim, ".local", "state", "werkbank"), os.path.join(ziel, "w"))
            os.symlink(os.path.join(ziel, "w"), os.path.join(heim, ".local", "state", "werkbank"))

        with tempfile.TemporaryDirectory() as t0:
            t = os.path.realpath(t0)
            journal, etc, heim = self.lauf(t, vorher=verweis)
            self.assertEqual(journal, [self.ZEILE_SCHLUESSEL])
            self.assertEqual(os.listdir(os.path.join(t, "fremd", "w")), [])
            self.assertFalse(os.path.exists(os.path.join(etc, "stelle")))

    def test_without_a_valid_home_nothing_is_made(self):
        with tempfile.TemporaryDirectory() as t0:
            t = os.path.realpath(t0)
            journal, etc, heim = self.lauf(t, heim="")
            self.assertEqual(journal, [self.ZEILE_KEIN_HEIM])
            self.assertFalse(os.path.exists(os.path.join(etc, "stelle")))
            self.assertFalse(os.path.exists(self.schluessel(heim)[0]))

    def test_a_failed_random_source_leaves_no_key_and_no_temporary_file(self):
        with tempfile.TemporaryDirectory() as t0:
            t = os.path.realpath(t0)
            os.makedirs(os.path.join(t, "bin"))
            with open(os.path.join(t, "bin", "head"), "w", encoding="utf-8") as d:
                d.write("#!/bin/sh\nexit 1\n")
            os.chmod(os.path.join(t, "bin", "head"), 0o755)
            journal, etc, heim = self.lauf(t, kopf_zusatz=f"PATH={shlex.quote(os.path.join(t, 'bin'))}:$PATH\nexport PATH\n")
            self.assertEqual(journal, [self.ZEILE_SCHLUESSEL])
            self.assertEqual(sorted(os.listdir(self.schluessel(heim)[0])), ["personen", "protokoll"], "only the two folders, no key and no temporary file")
            self.assertFalse(os.path.exists(os.path.join(etc, "stelle")))

    def test_a_store_folder_that_is_a_link_or_has_a_wrong_mode_stops_the_step(self):
        def verweis(heim):
            os.makedirs(self.schluessel(heim)[0], mode=0o700)
            os.makedirs(os.path.join(os.path.dirname(heim), "fremd"))
            os.symlink(os.path.join(os.path.dirname(heim), "fremd"), os.path.join(self.schluessel(heim)[0], "personen"))

        def modus(heim):
            os.makedirs(self.schluessel(heim)[0], mode=0o700)
            os.makedirs(os.path.join(self.schluessel(heim)[0], "protokoll"), mode=0o755)
            os.chmod(os.path.join(self.schluessel(heim)[0], "protokoll"), 0o755)

        for name, vorher in (("link", verweis), ("mode", modus)):
            with self.subTest(name), tempfile.TemporaryDirectory() as t0:
                t = os.path.realpath(t0)
                journal, etc, heim = self.lauf(t, vorher=vorher)
                self.assertEqual(journal, [self.ZEILE_SCHLUESSEL])
                self.assertFalse(os.path.exists(os.path.join(etc, "stelle")))
                if name == "mode":
                    self.assertEqual(stat.S_IMODE(os.stat(os.path.join(self.schluessel(heim)[0], "protokoll")).st_mode), 0o755, "never changed afterwards")

    def test_a_configuration_that_cannot_be_written_gives_one_line_and_no_rest(self):
        with tempfile.TemporaryDirectory() as t0:
            t = os.path.realpath(t0)
            journal, etc, heim = self.lauf(t, kopf_zusatz="chmod() { return 1; }\n")
            self.assertEqual(journal, [self.ZEILE_KONFIG])
            self.assertEqual(sorted(os.listdir(os.path.join(etc, "stelle"))), [], "the temporary file is removed")

    def test_the_keys_come_from_urandom_and_stand_in_no_file_of_the_package(self):
        self.assertIn("head -c 32 /dev/urandom", self.block)
        self.assertEqual(self.block.count("/dev/urandom"), 1)
        for datei in sorted(os.listdir(self.ordner)):
            pfad = os.path.join(self.ordner, datei)
            if os.path.isfile(pfad):
                self.assertNotRegex(lesen(pfad), r"(?i)(h1|schein)\.schluessel[^\n]*(base64|printf '%s' )", datei)

    def test_the_kern_json_names_the_stelle_only_with_the_configuration_and_a_home(self):
        kern_block = self.text[self.text.index("# --- dienst.json begin"):self.text.index("# --- dienst.json end")]
        self.assertIn('if [ -n "$DK_HEIM" ] && [ -f "$ETCW/stelle/$uid.json" ] && [ ! -L "$ETCW/stelle/$uid.json" ]; then', kern_block)
        self.assertEqual(kern_block.count('"stelle":{"ordner":"%s/werkbank-stelle","erwartet":{"uid":%s},"nachweis":{"schluessel":"%s/.local/state/werkbank/stelle/h1.schluessel","konten":"eigenes"}}'), 1)

    KIDS_OK = '{"kid":"stelle-mcp-0123456789abcdef","oeffentlich":"qvy5SgFhefK2a9hsceqk+MJ5evYpEJTTdGpqO3O85VY="}'

    def kid_lauf(self, t, zeile, halter='{"fassung":1,"konten":{},"kids":{},"server":{},"ziele":{}}', mit_konfig=True, ausgang=0):
        """Runs `stelle_kid` with a stand-in program that prints `zeile`; returns (journal, halter.json text, argv of the program)."""
        q = shlex.quote
        etc = os.path.join(t, "etc", "werkbank")
        os.makedirs(os.path.join(etc, "stelle"))
        if mit_konfig:
            open(os.path.join(etc, "stelle", "1000.json"), "w").close()
        if halter is not None:
            with open(os.path.join(etc, "halter.json"), "w", encoding="utf-8") as d:
                d.write(halter + "\n")
        prog = os.path.join(t, "stelle-attrappe")
        argv = os.path.join(t, "argv")
        with open(prog, "w", encoding="utf-8") as d:
            d.write(f"#!/bin/sh\nprintf '%s\\n' \"$*\" > {q(argv)}\n[ {ausgang} -eq 0 ] && printf '%s\\n' {q(zeile)}\nexit {ausgang}\n")
        os.chmod(prog, 0o755)
        journal = os.path.join(t, "journal")
        kopf = (_journal_kopf(journal) + "setpriv() { while [ \"$1\" != -- ]; do shift; done; shift; \"$@\"; }\n"
                + "id() { echo 1000; }\n" + f"ETCW={q(etc)}\nnutzer=nutzer1\nDK_HEIM=/heim/beispiel\n")
        r = subprocess.run(["sh", "-c", kopf + self.block + f"\nSTELLE_PROGRAMM={q(prog)}\nstelle_kid\n"], capture_output=True, text=True, check=False)
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertEqual(r.stdout + r.stderr, "")
        h = lesen(os.path.join(etc, "halter.json")) if os.path.exists(os.path.join(etc, "halter.json")) else None
        a = lesen(argv).strip() if os.path.exists(argv) else None
        self.assertEqual(sorted(n for n in os.listdir(etc) if n.startswith(".")), [], "no temporary file stays behind")
        return [z.removeprefix("-t werkbank-installation ") for z in _journal(journal)], h, a

    def test_the_public_key_goes_under_kids_and_the_rest_of_halter_json_stays(self):
        with tempfile.TemporaryDirectory() as t0:
            journal, h, argv = self.kid_lauf(os.path.realpath(t0), self.KIDS_OK)
        self.assertEqual(journal, [])
        self.assertEqual(argv, "--schein-oeffentlich /heim/beispiel/.local/state/werkbank/stelle/schein.schluessel")
        d = json.loads(h)
        self.assertEqual(d["kids"], {"stelle-mcp-0123456789abcdef": "qvy5SgFhefK2a9hsceqk+MJ5evYpEJTTdGpqO3O85VY="})
        self.assertEqual({k: v for k, v in d.items() if k != "kids"}, {"fassung": 1, "konten": {}, "server": {}, "ziele": {}})

    def test_a_second_run_gives_the_same_file(self):
        with tempfile.TemporaryDirectory() as t0:
            t = os.path.realpath(t0)
            _, h1, _ = self.kid_lauf(t, self.KIDS_OK)
        with tempfile.TemporaryDirectory() as t0:
            _, h2, _ = self.kid_lauf(os.path.realpath(t0), self.KIDS_OK, halter=h1.strip())
        self.assertEqual(h1, h2)

    def test_a_wrong_line_or_a_failed_program_changes_nothing_and_gives_one_line(self):
        halter = '{"fassung":1,"konten":{},"kids":{},"server":{},"ziele":{}}'
        for name, zeile, ausgang in (("exit 78", "", 78), ("empty", "", 0),
                                     ("no json", "stelle-mcp-0123456789abcdef", 0),
                                     ("extra key", self.KIDS_OK.replace("}", ',"x":1}'), 0),
                                     ("kid form", self.KIDS_OK.replace("0123456789abcdef", "0123456789ABCDEF"), 0),
                                     ("key form", self.KIDS_OK.replace("VY=", "VY"), 0),
                                     ("two kids", self.KIDS_OK + "\n" + self.KIDS_OK, 0)):
            with self.subTest(name), tempfile.TemporaryDirectory() as t0:
                journal, h, _ = self.kid_lauf(os.path.realpath(t0), zeile, halter=halter, ausgang=ausgang)
                self.assertEqual(journal, ["werkbank: Schluessel der Stelle nicht in halter.json eingetragen"])
                self.assertEqual(json.loads(h)["kids"], {})

    def test_without_the_configuration_or_halter_json_nothing_happens(self):
        for name, args in (("no configuration", {"mit_konfig": False}), ("no halter.json", {"halter": None})):
            with self.subTest(name), tempfile.TemporaryDirectory() as t0:
                journal, h, argv = self.kid_lauf(os.path.realpath(t0), self.KIDS_OK, **args)
                self.assertEqual((journal, argv), ([], None))

    def test_the_call_stands_right_after_halter_json_and_the_program_runs_as_the_person(self):
        self.assertIn('    if halter_json; then ss_halter; halter_fuer=$nutzer; else log "werkbank: halter.json nicht geschrieben"; fi\nfi\n'
                      '# the public key of the person for the Schein goes into the file just written (see stelle_kid)\n'
                      'if [ -n "$nutzer" ] && [ -n "$halter_fuer" ]; then\n    stelle_kid\nfi\n', self.text)
        self.assertIn('setpriv --reuid="$sk_uid" --regid="$sk_gid" --clear-groups -- "$STELLE_PROGRAMM" --schein-oeffentlich', self.block)
        self.assertLess(self.text.index("# --- stelle begin"), self.text.index("    if halter_json; then"))

    def test_the_step_comes_before_kern_json_and_the_real_unit_is_valid(self):
        self.assertLess(self.text.index("# --- stelle begin"), self.text.index('    dienst_json || log'))
        self.assertIn("    dk_heim_lesen\n    stelle_einrichten\n    dk_schreiben kern.json || return 1\n", self.text)
        einheit = lesen(os.path.join(self.ordner, "werkbank-stelle.service"))
        self.assertIsNone(self.ref.kern_einheit_code({"text": einheit, "einheit": "stelle"}))
        self.assertIsNone(self.ref.kern_einheit_code({"text": lesen(os.path.join(self.ordner, "werkbank-kern.service"))}))

    def test_the_unit_has_the_allowed_options_and_none_that_needs_a_mount_namespace(self):
        einheit = lesen(os.path.join(self.ordner, "werkbank-stelle.service"))
        aktiv = {z.partition("=")[0] for z in einheit.split("\n") if "=" in z and not z.startswith("#")}
        for erlaubt in ("NoNewPrivileges", "RestrictAddressFamilies", "SystemCallArchitectures", "LockPersonality", "MemoryDenyWriteExecute", "RestrictRealtime",
                        "RestrictNamespaces", "SystemCallFilter", "RuntimeDirectory", "UMask", "LimitCORE"):
            self.assertIn(erlaubt, aktiv)
        self.assertEqual(aktiv & set(self.ref.STELLE_NAMENSRAUM_SCHLUESSEL), set())
        self.assertIn("ExecStart=/usr/lib/werkbank/werkbank-stelle --konfig /etc/werkbank/stelle/%U.json\n", einheit)
        self.assertIn("RuntimeDirectory=werkbank-stelle\n", einheit)
        self.assertIn("Before=werkbank-kern.service\n", einheit)

    def _warten(self, vorher=None, sleep_zeile=""):
        """Runs the command of ExecStartPost of the real unit as systemd does (`%t` and `$$` resolved) in a folder of its own; `sleep` is a stand-in that
        notes its argument and runs `sleep_zeile`. `vorher` gets the path of the socket. Returns (rc, the arguments of `sleep`, stdout = the journal of the unit)."""
        zeilen = [z for z in lesen(os.path.join(self.ordner, "werkbank-stelle.service")).split("\n") if z.startswith("ExecStartPost=")]
        self.assertEqual(len(zeilen), 1, "exactly one ExecStartPost")
        with tempfile.TemporaryDirectory(dir="/tmp") as t0:
            t = os.path.realpath(t0)
            os.mkdir(os.path.join(t, "werkbank-stelle"))
            pfad = os.path.join(t, "werkbank-stelle", "stelle-kern.sock")
            argv = shlex.split(zeilen[0].partition("=")[2].replace("%t", t).replace("$$", "$"))
            self.assertEqual(argv[:2], ["/bin/sh", "-c"], "no `-` before the command: the command itself ends with 0")
            self.assertEqual(argv[3:], ["sh", pfad])
            zaehler = os.path.join(t, "zaehler")
            with open(zaehler, "w", encoding="utf-8"):
                pass
            with open(os.path.join(t, "sleep"), "w", encoding="utf-8") as f:
                f.write(f'#!/bin/sh\necho "$1" >> {zaehler}\n{sleep_zeile.format(zaehler=zaehler, pfad=pfad)}\n')
            os.chmod(os.path.join(t, "sleep"), 0o755)
            if vorher:
                vorher(pfad)
            r = subprocess.run(argv, capture_output=True, text=True, check=False, timeout=60, env={"PATH": t + ":/usr/bin:/bin"})
            self.assertEqual(r.stderr, "")
            return r.returncode, lesen(zaehler).split(), r.stdout

    def test_the_unit_counts_as_started_only_with_the_socket_of_the_core(self):
        """The core asks for the pseudonyms of the admins once, at its start, and its After= waits for ExecStartPost (Entscheid des Orchestrators, 22.12.2026)."""
        def binden(pfad):
            with socket.socket(socket.AF_UNIX) as s:
                s.bind(pfad)

        def datei(pfad):
            with open(pfad, "w", encoding="utf-8"):
                pass

        rc, schritte, ausgabe = self._warten()
        self.assertEqual(rc, 0, "without the socket the point stays active and the core starts")
        self.assertEqual(ausgabe, self.ZEILE_OHNE_SOCKET + "\n")
        self.assertEqual(set(schritte), {"0.1"})
        self.assertEqual(len(schritte), 50, "the limit is 5 s: half of the 10 s that step 4b has for all units")
        self.assertEqual(self._warten(vorher=datei)[::2], (0, self.ZEILE_OHNE_SOCKET + "\n"), "a plain file is no socket")
        self.assertEqual(self._warten(vorher=binden), (0, [], ""), "with the socket it does not wait")
        spaeter = '[ "$(wc -l < {zaehler})" -lt 3 ] || python3 -I -c "import socket; socket.socket(socket.AF_UNIX).bind(\'{pfad}\')"'
        self.assertEqual(self._warten(sleep_zeile=spaeter), (0, ["0.1"] * 3, ""), "it ends as soon as the socket is there")

    def test_the_program_is_in_the_list_without_a_setgid_bit(self):
        liste = lesen(os.path.join(HIER, PLATTFORM, "lieferumfang.txt"))
        self.assertIn("\ndienst usr/lib/werkbank/werkbank-stelle bin:stelle:werkbank-stelle\n", liste)
        self.assertIn("\ndaten usr/lib/systemd/user/werkbank-stelle.service datei:paket/ubuntu-26.04-x64/werkbank-stelle.service\n", liste)
        self.assertNotIn("usr/lib/werkbank/werkbank-stelle", self.ref.SETGID_LISTE)

    def test_remove_keeps_and_purge_removes_only_the_configuration_folder(self):
        postrm = lesen(os.path.join(self.ordner, "postrm"))
        purge = postrm[postrm.index("    purge)"):]
        self.assertIn("rm -rf /etc/werkbank/stelle 2>/dev/null\n", purge)
        self.assertLess(purge.index("rm -rf /etc/werkbank/stelle"), purge.index("rmdir /etc/werkbank 2>/dev/null"))
        self.assertNotIn("stelle", postrm[postrm.index("    remove)"):postrm.index("    purge)")])
        self.assertNotIn(".local/state/werkbank/stelle", postrm)
        self.assertIn("/etc/systemd/user/default.target.wants/werkbank-stelle.service", purge)

    def _zustand(self, block, vorher):
        """Runs the step once and returns the journal and the files below the test folder (relative path, mode, size, and whether a key still holds the planted bytes)."""
        with tempfile.TemporaryDirectory() as t0:
            t = os.path.realpath(t0)
            journal, _, _ = self.lauf(t, vorher=vorher, block=block)
            dateien = []
            for wurzel, ordner, namen in os.walk(t):
                for n in sorted(ordner + namen):
                    p = os.path.join(wurzel, n)
                    st = os.lstat(p)
                    dateien.append((os.path.relpath(p, t), stat.S_IMODE(st.st_mode), st.st_size,
                                    stat.S_ISREG(st.st_mode) and n.endswith(".schluessel") and open(p, "rb").read() == b"k" * 32))
            return journal, sorted(d for d in dateien if d[0] != "journal")

    def test_the_counterchecks_fail(self):
        def planten(modus):
            def f(heim):
                os.makedirs(self.schluessel(heim)[0], mode=0o700)
                for p in self.schluessel(heim)[1:]:
                    with open(p, "wb") as d:
                        d.write(b"k" * 32)
                    os.chmod(p, modus)
            return f

        def ordner_link(heim):
            os.makedirs(os.path.join(os.path.dirname(heim), "fremd"))
            os.symlink(os.path.join(os.path.dirname(heim), "fremd"), self.schluessel(heim)[0])

        for name, mutant, vorher in (
                ("mode of the keys loosened", self.block.replace("umask 077\n", "umask 022\n"), None),
                ("an existing key is overwritten", self.block.replace('if [ ! -e "$f" ] && [ ! -L "$f" ]; then', "if true; then").replace('ln -- "$t" "$f"', 'mv -f -- "$t" "$f"'),
                 planten(0o600)),
                ("a link is followed", self.block.replace('[ -d stelle ] && [ ! -L stelle ] && [ -O stelle ] && cd -P -- stelle', "cd -P -- stelle"), ordner_link),
                ("the key mode is not checked", self.block.replace(' && [ -n "$(find "$f" -prune -perm 0600 2>/dev/null)" ]', ""), planten(0o640))):
            with self.subTest(name):
                self.assertNotEqual(mutant, self.block)
                self.assertNotEqual(self._zustand(mutant, vorher), self._zustand(self.block, vorher))


class Md5sums(unittest.TestCase):
    """`DEBIAN/md5sums` (Debian policy; Entscheid des Orchestrators, 21.12.2026): one line `<md5>  <path>` for every file of the staged
    tree, sorted by path, the path without a leading `/`; not in it: `DEBIAN/`, folders and links (VERWEISE). In the deb the file sits in
    the control part, owner root, mode 0644. The synthetic tree of `Bau` is used; `dpkg-deb -e` runs only where dpkg-deb exists."""

    def setUp(self):
        Bau.setUp(self)

    def tearDown(self):
        Bau.tearDown(self)

    stufen = Bau.stufen  # the same runs of `bau.py stufen` and the same link line as the class Bau
    link_baum = Bau.link_baum

    def eintraege(self):
        text = lesen(os.path.join(self.stufe, "DEBIAN", "md5sums"))
        self.assertTrue(text.endswith("\n"), "the last line ends with LF")
        zeilen = text.split("\n")[:-1]
        treffer = [re.fullmatch(r"([0-9a-f]{32})  (\S.*)", z) for z in zeilen]
        self.assertTrue(all(treffer), [z for z, t in zip(zeilen, treffer) if not t])
        pfade = [t.group(2) for t in treffer]
        self.assertFalse([p for p in pfade if p.startswith("/")], "no leading /")
        return [(t.group(2), t.group(1)) for t in treffer]

    def erwartet(self):
        """Every regular file of the staged tree below the root, sorted, without DEBIAN/ and without links."""
        pfade = []
        for wurzel, _, dateien in os.walk(self.stufe):
            for name in dateien:
                pfad = os.path.join(wurzel, name)
                rel = os.path.relpath(pfad, self.stufe).replace(os.sep, "/")
                if not os.path.islink(pfad) and not rel.startswith("DEBIAN/"):
                    pfade.append(rel)
        return sorted(pfade)

    def test_the_file_is_in_the_tree_and_each_line_matches_its_file(self):
        self.link_baum()
        r = self.stufen("--geruest")
        self.assertEqual(r.returncode, 0, r.stderr)
        for pfad, md5 in self.eintraege():
            ziel = os.path.join(self.stufe, pfad)
            self.assertTrue(os.path.isfile(ziel) and not os.path.islink(ziel), pfad)
            with open(ziel, "rb") as f:
                self.assertEqual(md5, hashlib.md5(f.read()).hexdigest(), pfad)

    def test_every_file_is_listed_once_sorted_and_nothing_else(self):
        self.link_baum()
        r = self.stufen("--geruest")
        self.assertEqual(r.returncode, 0, r.stderr)
        pfade = [p for p, _ in self.eintraege()]
        self.assertEqual(pfade, self.erwartet())
        self.assertEqual(pfade, sorted(pfade))
        self.assertEqual(len(set(pfade)), len(pfade))
        self.assertIn("usr/share/werkbank/manifest.json", pfade)
        self.assertIn("usr/lib/werkbank/wb-export-tor", pfade)
        self.assertNotIn("usr/bin/wb-export-tor", pfade, "a link of VERWEISE is no file of the list")
        self.assertFalse([p for p in pfade if p.startswith("DEBIAN/")])
        self.assertFalse([p for p in pfade if os.path.isdir(os.path.join(self.stufe, p))])

    def test_the_file_has_mode_0644_in_the_tree(self):
        r = self.stufen("--geruest")
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertEqual(stat.S_IMODE(os.lstat(os.path.join(self.stufe, "DEBIAN", "md5sums")).st_mode), 0o644)

    def test_the_deb_carries_md5sums_in_the_control_part_as_root_with_mode_0644(self):
        import io
        import lzma
        import tarfile

        r = self.stufen("--geruest")
        self.assertEqual(r.returncode, 0, r.stderr)
        deb = os.path.join(self.wurzel, "werkbank.deb")
        wie_dpkg_deb(self.stufe, deb)
        with open(deb, "rb") as f:
            steuer = [g for g in bau_modul().ar_lesen(f.read()) if g[1] == "control.tar.xz"]
        self.assertEqual(len(steuer), 1)
        with tarfile.open(fileobj=io.BytesIO(lzma.decompress(steuer[0][2])), mode="r:") as t:
            glieder = [m for m in t.getmembers() if os.path.normpath(m.name) == "md5sums"]
            self.assertEqual(len(glieder), 1)
            m = glieder[0]
            self.assertEqual((m.isreg(), m.uid, m.gid, m.uname, m.gname, m.mode & 0o7777), (True, 0, 0, "root", "root", 0o644))
            self.assertEqual(t.extractfile(m).read(), lesen_bytes(os.path.join(self.stufe, "DEBIAN", "md5sums")))

    @unittest.skipUnless(shutil.which("dpkg-deb"), "dpkg-deb is not on this machine (the build host runs it)")
    def test_dpkg_deb_extracts_the_same_file_from_the_deb(self):
        r = self.stufen("--geruest")
        self.assertEqual(r.returncode, 0, r.stderr)
        deb = os.path.join(self.wurzel, "werkbank.deb")
        wie_dpkg_deb(self.stufe, deb)
        ziel = os.path.join(self.wurzel, "steuer")
        subprocess.run(["dpkg-deb", "-e", deb, ziel], capture_output=True, check=True)
        self.assertEqual(lesen_bytes(os.path.join(ziel, "md5sums")), lesen_bytes(os.path.join(self.stufe, "DEBIAN", "md5sums")))

    def test_the_text_of_a_small_tree_lists_files_only(self):
        bau = bau_modul()
        wurzel = tempfile.mkdtemp(prefix="wb-md5sums-test-")
        try:
            for rel, inhalt in (("usr/lib/b", b"b\n"), ("usr/bin/a", b"a"), ("DEBIAN/control", b"Package: x\n")):
                os.makedirs(os.path.dirname(os.path.join(wurzel, rel)), exist_ok=True)
                with open(os.path.join(wurzel, rel), "wb") as f:
                    f.write(inhalt)
            os.makedirs(os.path.join(wurzel, "usr", "leer"))
            os.symlink("/usr/bin/a", os.path.join(wurzel, "usr", "lib", "link"))
            md5_a, md5_b = hashlib.md5(b"a").hexdigest(), hashlib.md5(b"b\n").hexdigest()
            erwartet = f"{md5_a}  usr/bin/a\n{md5_b}  usr/lib/b\n"
            self.assertEqual(bau.md5sums_text(wurzel), erwartet)
            self.assertEqual(bau.md5sums_text(os.path.join(wurzel, "usr", "leer")), "")
        finally:
            shutil.rmtree(wurzel, ignore_errors=True)


def lesen_bytes(pfad):
    with open(pfad, "rb") as f:
        return f.read()


if __name__ == "__main__":
    unittest.main()
