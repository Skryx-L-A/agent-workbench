#!/usr/bin/env python3
"""Tests of the check "no private defaults in the package" of rust/paket/bau.py (requirement A163). Standard library only.

Run: python3 -I rust/paket/test_vorgaben.py
Every pattern here is synthetic and defined by this file: the tests never read the real replacement table or the real exclusion list.
They plant a private default, a manufacturer name and a private path, each into a text file and into a program (plain strings, and
UTF-16LE strings as a Windows program has them), and expect red with the place of the find and never the found value.
"""
import importlib.util
import os
import re
import shutil
import subprocess
import sys
import tempfile
import unittest

HIER = os.path.dirname(os.path.abspath(__file__))
RUST = os.path.dirname(HIER)
WURZEL = os.path.dirname(RUST)
BAU = os.path.join(HIER, "bau.py")

# The synthetic patterns. Each is a table line (a regex and its replacement) of its own kind.
VORGABE = "zqxvorgabe-alpha"        # a private default of the manufacturer
HERSTELLER = "Zqxhersteller Beta"   # a manufacturer name
PFAD = "/zqxprivat/gamma/arbeit"    # a private path
SPERRWERT = "zqxsperrwert-delta"    # an entry of the exclusion list of the machine
TABELLE = (
    "# synthetic table of the tests\n"
    "[rules]\n"
    + f"\\b{re.escape(VORGABE)}\\b\tstandard\n"
    + f"\\b{HERSTELLER}\\b\tthe maker\n"
    + f"{re.escape(PFAD)}\t$HOME\n"
    + "kurz\tx\n"
    + "[source_rules]\n"
    + f"{re.escape(PFAD)}\t$HOME\n"
    + "[keep]\n"
    + "Zqxhersteller Beta/oeffentlich\n"
)
SPERRLISTE = SPERRWERT + "\n"


def lesen_datei(pfad):
    with open(pfad, encoding="utf-8") as f:
        return f.read()


def modul_referenz():
    return modul("referenz_vorgaben", os.path.join(RUST, "spec", "paket", "referenz.py"))


def modul(name, pfad=BAU):
    spec = importlib.util.spec_from_file_location(name, pfad)
    m = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(m)
    return m


class Lage(unittest.TestCase):
    """A synthetic place for both sources and a staged tree; the environment is set per test and put back."""

    def setUp(self):
        self.wurzel = tempfile.mkdtemp(prefix="wb-vorgaben-test-")
        self.addCleanup(shutil.rmtree, self.wurzel, ignore_errors=True)
        self.konfig = os.path.join(self.wurzel, "konfig")
        self.ordner = os.path.join(self.konfig, "agent-workbench")
        os.makedirs(self.ordner)
        self.stufe = os.path.join(self.wurzel, "stufe")
        os.makedirs(os.path.join(self.stufe, "usr", "bin"))
        os.makedirs(os.path.join(self.stufe, "usr", "share", "werkbank"))
        self.tabelle_schreiben(TABELLE)
        self.sperrliste_schreiben(SPERRLISTE)
        alt = dict(os.environ)
        self.addCleanup(lambda: (os.environ.clear(), os.environ.update(alt)))
        os.environ["XDG_CONFIG_HOME"] = self.konfig
        os.environ.pop("WB_DEPERSONALIZE_RULES", None)

    def tabelle_schreiben(self, text):
        with open(os.path.join(self.ordner, "depersonalize.rules"), "w", encoding="utf-8") as f:
            f.write(text)

    def sperrliste_schreiben(self, text):
        with open(os.path.join(self.ordner, "abgleich-sperrliste"), "w", encoding="utf-8") as f:
            f.write(text)

    def datei(self, rel, roh):
        pfad = os.path.join(self.stufe, *rel.split("/"))
        os.makedirs(os.path.dirname(pfad), exist_ok=True)
        with open(pfad, "wb") as f:
            f.write(roh if isinstance(roh, bytes) else roh.encode("utf-8"))
        return pfad

    def sauber(self):
        self.datei("usr/share/werkbank/hinweis.txt", "Eine Zeile.\nNoch eine Zeile ohne Muster.\n")
        self.datei("usr/bin/werkbank-prog", b"\x7fELF\x00\x00\x00\x00 neutral strings only \x00\x00 " + "n\u00fctzlich".encode() + b"\x00")

    def bau(self, *argumente):
        return subprocess.run([sys.executable, "-I", "-B", BAU, *argumente], capture_output=True, text=True, check=False)

    def vorgaben(self):
        return self.bau("vorgaben", "--rust", RUST, "--stufe", self.stufe)

    def rot(self, r, code, rc=65):
        self.assertEqual(r.returncode, rc, r.stderr)
        self.assertTrue(r.stderr.startswith(f"paket.{code}: "), r.stderr)

    def kein_wert(self, r):
        """The message names no found value, in any spelling the plantings use."""
        for wert in (VORGABE, HERSTELLER, PFAD, SPERRWERT):
            for form in (wert, wert.lower(), wert.upper()):
                self.assertNotIn(form, r.stdout + r.stderr)


class Gegenprobe(Lage):
    def test_clean_tree_is_green(self):
        self.sauber()
        r = self.vorgaben()
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertEqual(r.stdout.strip(), "vorgaben: gruen")

    def test_a_pattern_of_three_characters_or_fewer_is_no_needle(self):
        # the table has the line `kurz`, which is 4 characters long and counts; `abc` would not (as in baue-repo.sh: length > 3)
        ref = modul_referenz()
        self.assertEqual([n for _, n in ref.vorgaben_nadeln("abc\tx\nabcd\tx\n")], ["abcd"])


class Pflanzung(Lage):
    def pflanzen(self, wert, rel_text, rel_prog, prog_form):
        self.sauber()
        self.datei(rel_text, f"Zeile eins\nZeile zwei mit {wert} darin\nZeile drei\n")
        roh = b"\x7fELF\x00\x01 vorher \x00 "
        if prog_form == "utf16":
            roh += wert.encode("utf-16-le")
        else:
            roh += wert.encode("utf-8")
        self.datei(rel_prog, roh + b" \x00 nachher")
        return len(b"\x7fELF\x00\x01 vorher \x00 ")

    def pruefen(self, wert, art, prog_form="plain"):
        versatz = self.pflanzen(wert, "usr/share/werkbank/lies-mich.txt", "usr/bin/werkbank-lauf", prog_form)
        r = self.vorgaben()
        self.rot(r, "vorgaben_fund")
        self.assertIn(f"usr/share/werkbank/lies-mich.txt: 2: {art}", r.stderr)
        self.assertIn(f"usr/bin/werkbank-lauf: +{versatz}: {art}", r.stderr)
        self.kein_wert(r)

    def test_a_private_default_in_a_text_and_a_program(self):
        self.pruefen(VORGABE, "tabelle:Z3")

    def test_a_manufacturer_name_in_a_text_and_a_program(self):
        self.pruefen(HERSTELLER, "tabelle:Z4")

    def test_a_private_path_in_a_text_and_a_program(self):
        self.pruefen(PFAD, "tabelle:Z5")

    def test_an_entry_of_the_exclusion_list_in_a_text_and_a_program(self):
        self.pruefen(SPERRWERT, "sperrliste:Z1")

    def test_the_utf16_strings_of_a_windows_program_are_searched(self):
        for wert, art in ((VORGABE, "tabelle:Z3"), (HERSTELLER, "tabelle:Z4"), (PFAD, "tabelle:Z5")):
            with self.subTest(art=art):
                self.setUp()
                self.pruefen(wert, art, "utf16")

    def test_the_spelling_of_case_does_not_hide_a_find(self):
        self.sauber()
        self.datei("usr/share/werkbank/a.txt", f"x\n{VORGABE.upper()}\n")
        r = self.vorgaben()
        self.rot(r, "vorgaben_fund")
        self.assertIn("usr/share/werkbank/a.txt: 2: tabelle:Z3", r.stderr)
        self.kein_wert(r)

    def test_a_find_in_a_path_is_masked_in_the_message(self):
        self.sauber()
        self.datei(f"usr/share/werkbank/{VORGABE}.txt", "neutral\n")
        r = self.vorgaben()
        self.rot(r, "vorgaben_fund")
        self.assertIn("usr/share/werkbank/<muster>.txt: pfad: tabelle:Z3", r.stderr)
        self.kein_wert(r)

    def test_a_find_in_the_name_of_a_folder_is_red(self):
        self.sauber()
        self.datei(f"usr/lib/{VORGABE}/datei.txt", "neutral\n")
        r = self.vorgaben()
        self.rot(r, "vorgaben_fund")
        self.assertIn("usr/lib/<muster>: pfad: tabelle:Z3", r.stderr)
        self.kein_wert(r)

    def test_a_symbolic_link_target_is_searched(self):
        self.sauber()
        os.symlink("/opt" + PFAD, os.path.join(self.stufe, "usr", "bin", "weg"))
        r = self.vorgaben()
        self.rot(r, "vorgaben_fund")
        self.assertIn("usr/bin/weg: 1: tabelle:Z5", r.stderr)
        self.kein_wert(r)

    def test_a_keep_line_masks_its_text_but_nothing_else(self):
        self.sauber()
        self.datei("usr/share/werkbank/a.txt", "siehe Zqxhersteller Beta/oeffentlich fuer mehr\n")
        r = self.vorgaben()
        self.assertEqual(r.returncode, 0, r.stderr)
        # the same name in another line stays a find
        self.datei("usr/share/werkbank/b.txt", f"siehe Zqxhersteller Beta/oeffentlich\n{HERSTELLER}\n")
        r = self.vorgaben()
        self.rot(r, "vorgaben_fund")
        self.assertIn("usr/share/werkbank/b.txt: 2: tabelle:Z4", r.stderr)
        self.assertNotIn("usr/share/werkbank/a.txt", r.stderr)

    def test_the_first_hits_of_one_file_are_listed_once_per_pattern(self):
        self.sauber()
        self.datei("usr/share/werkbank/a.txt", f"{VORGABE}\n{VORGABE}\n{VORGABE}\n")
        r = self.vorgaben()
        self.rot(r, "vorgaben_fund")
        self.assertEqual(r.stderr.count("usr/share/werkbank/a.txt:"), 1, r.stderr)


class FehlendeQuelle(Lage):
    def test_missing_table_is_red_not_green(self):
        self.sauber()
        os.remove(os.path.join(self.ordner, "depersonalize.rules"))
        r = self.vorgaben()
        self.rot(r, "vorgaben_quelle", 70)
        self.assertIn("replacement table", r.stderr)

    def test_table_by_environment_variable_is_the_one_read(self):
        self.sauber()
        elsewhere = os.path.join(self.wurzel, "andere.rules")
        with open(elsewhere, "w", encoding="utf-8") as f:
            f.write(TABELLE)
        os.remove(os.path.join(self.ordner, "depersonalize.rules"))
        self.datei("usr/share/werkbank/a.txt", f"{VORGABE}\n")
        os.environ["WB_DEPERSONALIZE_RULES"] = elsewhere
        r = self.vorgaben()
        self.rot(r, "vorgaben_fund")

    def test_empty_table_and_table_without_pattern_are_red(self):
        self.sauber()
        for text in ("", "# nur Kommentar\n[rules]\n[keep]\nZqxhersteller Beta/oeffentlich\n", "abc\tx\n"):
            with self.subTest(text=text):
                self.tabelle_schreiben(text)
                self.rot(self.vorgaben(), "vorgaben_quelle", 70)

    def test_missing_exclusion_list_is_red(self):
        self.sauber()
        os.remove(os.path.join(self.ordner, "abgleich-sperrliste"))
        r = self.vorgaben()
        self.rot(r, "vorgaben_quelle", 70)
        self.assertIn("exclusion list", r.stderr)

    def test_empty_exclusion_list_and_blank_lines_are_red(self):
        self.sauber()
        for text in ("", "\n", f"{SPERRWERT}\n\n", f"{SPERRWERT}\n   \n", f"\n{SPERRWERT}\n"):
            with self.subTest(text=text):
                self.sperrliste_schreiben(text)
                self.rot(self.vorgaben(), "vorgaben_quelle", 70)

    def test_message_names_no_path_of_the_sources(self):
        os.remove(os.path.join(self.ordner, "depersonalize.rules"))
        r = self.vorgaben()
        self.assertNotIn(self.konfig, r.stderr)

    def test_an_unreadable_file_is_no_clean_file(self):
        self.sauber()
        pfad = self.datei("usr/share/werkbank/zu.txt", "neutral\n")
        os.chmod(pfad, 0)
        self.addCleanup(os.chmod, pfad, 0o644)
        if os.access(pfad, os.R_OK):
            self.skipTest("the account reads files without the right (root)")
        self.rot(self.vorgaben(), "vorgaben_lesen", 70)


class Herleitung(unittest.TestCase):
    """The needles come out as publish/baue-repo.sh derives NADEL: the same awk line runs over the same table and both lists are compared."""

    TABELLEN = (
        TABELLE,
        "[rules]\n\\bAbcdef\\b\tx\nAbc.def\\.ghi\tx\n(Eins|Zwei)+\ty\n/Pfad/zu\\[x\\]\tz\nAbcdef\ty\n   \tleer\n\tnur-tab\n#kommentar\tx\n[abschnitt]\nSpaeter\tw\n",
        "[rules]\nM\u00fcller-Gruppe\tx\nlang\\Bname\tx\nab\tx\n",
    )

    def awk_zeile(self):
        text = lesen_datei(os.path.join(WURZEL, "publish", "baue-repo.sh"))
        m = re.search(r"^NADEL=\"\$\(awk -F'\\t' '(?P<programm>[^\n]*)' \\\n\s+\"\$TABELLE\" \| sort -u \| paste -sd'\|' -\)\"$", text, re.M)
        self.assertIsNotNone(m, "the awk line of NADEL in publish/baue-repo.sh was changed; adjust bau.py (vorgaben_nadeln) and this test")
        return m.group("programm")

    def test_the_needles_equal_the_ones_of_the_export_gate(self):
        ref = modul_referenz()
        programm = self.awk_zeile()
        for text in self.TABELLEN:
            with self.subTest(text=text[:30]):
                with tempfile.TemporaryDirectory() as d:
                    pfad = os.path.join(d, "t")
                    with open(pfad, "w", encoding="utf-8") as f:
                        f.write(text)
                    r = subprocess.run(["awk", "-F\t", programm, pfad], capture_output=True, text=True, check=True,
                                       env={"LC_ALL": "en_US.UTF-8", "PATH": os.environ["PATH"]})
                soll = sorted(set(r.stdout.split("\n")) - {""})
                self.assertEqual(sorted(n for _, n in ref.vorgaben_nadeln(text)), soll)

    def test_the_keep_lines_equal_the_ones_of_depersonalize(self):
        ref = modul_referenz()
        spec = importlib.util.spec_from_file_location("depersonalize_tool", os.path.join(WURZEL, "publish", "tools", "depersonalize.py"))
        with tempfile.TemporaryDirectory() as d:
            pfad = os.path.join(d, "t")
            with open(pfad, "w", encoding="utf-8") as f:
                f.write(TABELLE)
            alt = os.environ.get("WB_DEPERSONALIZE_RULES")
            os.environ["WB_DEPERSONALIZE_RULES"] = pfad
            try:
                tool = importlib.util.module_from_spec(spec)
                spec.loader.exec_module(tool)
            finally:
                if alt is None:
                    os.environ.pop("WB_DEPERSONALIZE_RULES")
                else:
                    os.environ["WB_DEPERSONALIZE_RULES"] = alt
            with open(pfad, encoding="utf-8") as f:
                eigene = [k.pattern for k in ref.vorgaben_keep(f.read())]
            # depersonalize.py adds fixed entries of its own in front; the lines of the table come after them
            self.assertEqual(eigene, [k.pattern for k in tool.KEEP][-len(eigene):])
            self.assertEqual(tool.load_rules(pfad)["keep"], eigene)

    def test_the_path_of_the_table_is_the_one_of_the_export(self):
        bau = modul("bau_pfad")
        # the export gate itself (a shell expression, evaluated at the call) is the other half of "the same file"
        self.assertIn('TABELLE="${WB_DEPERSONALIZE_RULES:-${XDG_CONFIG_HOME:-$HOME/.config}/agent-workbench/depersonalize.rules}"',
                      lesen_datei(os.path.join(WURZEL, "publish", "baue-repo.sh")))
        heim = tempfile.mkdtemp(prefix="wb-vorgaben-heim-")
        self.addCleanup(shutil.rmtree, heim, ignore_errors=True)
        for env in ({"WB_DEPERSONALIZE_RULES": "/x/y"}, {"XDG_CONFIG_HOME": "/x/z"}, {}):
            with self.subTest(env=env):
                alt = dict(os.environ)
                try:
                    for k in ("WB_DEPERSONALIZE_RULES", "XDG_CONFIG_HOME"):
                        os.environ.pop(k, None)
                    os.environ["HOME"] = heim  # the tool reads the default path once, at import: import it inside each environment
                    os.environ.update(env)
                    spec = importlib.util.spec_from_file_location("depersonalize_tool2", os.path.join(WURZEL, "publish", "tools", "depersonalize.py"))
                    tool = importlib.util.module_from_spec(spec)
                    spec.loader.exec_module(tool)
                    self.assertEqual(bau.vorgaben_tabelle_pfad(), tool._rules_path())
                finally:
                    os.environ.clear()
                    os.environ.update(alt)

    def test_the_exclusion_list_is_the_file_of_the_export(self):
        text = lesen_datei(os.path.join(WURZEL, "publish", "baue-repo.sh"))
        self.assertIn('SPERRLISTE="${XDG_CONFIG_HOME:-$HOME/.config}/agent-workbench/abgleich-sperrliste"', text)
        bau = modul("bau_sperre")
        alt = dict(os.environ)
        try:
            os.environ["XDG_CONFIG_HOME"] = "/x/z"
            self.assertEqual(bau.vorgaben_sperrliste_pfad(), "/x/z/agent-workbench/abgleich-sperrliste")
        finally:
            os.environ.clear()
            os.environ.update(alt)


class Einbindung(Lage):
    """`stufen` and `stufen-windows` and `msi` run the check themselves (they call it before the manifest, resp. before WiX)."""

    def test_the_build_steps_call_the_check_and_load_the_sources_first(self):
        text = lesen_datei(BAU)
        # deb: after the scripts are copied, before the links and stage 9; windows: before the manifest is made
        for kopf, danach in (("def befehl_stufen(a):", "verweise = verweise_setzen("), ("def befehl_stufen_windows(a):", "manifest = {")):
            teil = text[text.index(kopf):]
            teil = teil[:teil.index("\ndef ", 10)]
            self.assertIn("vorgaben_muster_laden(ref)", teil, kopf)
            self.assertIn("vorgaben_erzwingen(ref, a.stufe, vorgaben, stufe_entfernen=True)", teil, kopf)
            self.assertLess(teil.index("vorgaben_muster_laden(ref)"), teil.index("shutil.rmtree(a.stufe"), kopf)
            self.assertLess(teil.index("vorgaben_erzwingen("), teil.index(danach), kopf)
        msi = text[text.index("def befehl_msi(a):"):]
        msi = msi[:msi.index("\ndef ", 10)]
        self.assertIn("vorgaben_erzwingen(ref, a.stufe)", msi)
        self.assertLess(msi.index("vorgaben_erzwingen("), msi.index("wxs_erzeugen("))

    def test_the_red_stage_of_a_step_is_removed(self):
        bau = modul("bau_entfernen")
        self.datei("usr/share/werkbank/a.txt", f"{VORGABE}\n")
        with self.assertRaises(SystemExit) as ende:
            bau.vorgaben_erzwingen(modul_referenz(), self.stufe, stufe_entfernen=True)
        self.assertEqual(ende.exception.code, 65)
        self.assertFalse(os.path.exists(self.stufe))

    def test_no_private_default_sits_in_the_check_or_its_tests(self):
        # the planted values are defined only in this test file as synthetic strings; bau.py holds none of them
        text = lesen_datei(BAU)
        for wert in (VORGABE, HERSTELLER, PFAD, SPERRWERT):
            self.assertNotIn(wert.lower(), text.lower())


if __name__ == "__main__":
    unittest.main()
