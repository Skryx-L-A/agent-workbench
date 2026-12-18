#!/usr/bin/env python3
"""Tests of rust/paket/fremdlaufzeit.py (contract rust/spec/fremdlaufzeit). Standard library only, no network, every change in a throwaway
folder. Run from the root of the repository: python3 -I -B rust/paket/test_fremdlaufzeit.py"""
import contextlib
import hashlib
import importlib.util
import io
import os
import shutil
import subprocess
import sys
import tarfile
import tempfile
import unittest

HIER = os.path.dirname(os.path.abspath(__file__))
RUST = os.path.dirname(HIER)
WERKZEUG = os.path.join(HIER, "fremdlaufzeit.py")
FAELLE = os.path.join(RUST, "spec", "fremdlaufzeit", "faelle")

# the cases of part A in the contract; two of them are built by the tests (no link and no fetch in the repository)
FAELLE_A = {
    "libuv-kopf-1530", "libuv-kopf-15210", "libuv-kopf-1100", "libuv-kopf-1521", "libuv-kopf-vorab", "libuv-kopf-makro-fehlt",
    "libuv-kopf-makro-doppelt", "libuv-kopf-nicht-ascii", "libuv-index-zweiteilig", "libuv-index-klein", "libuv-index-ohne-uv",
    "libuv-index-uv-form", "libuv-index-ohne-fassung", "libuv-index-fassung-doppelt", "libuv-index-kaputt", "libuv-alle-einig",
    "libuv-alle-uneins", "libuv-sha-falsch", "libuv-herkunft-falsch", "libuv-herkunft-fremder-ort", "libuv-ohne-zeile",
    "libuv-datei-fehlt", "libuv-beleg-form", "libuv-beleg-doppelt", "libuv-fassung-v", "libuv-fassung-vorab", "libuv-quelle-unbekannt",
    "belege-gruen", "belege-sha",
}
GEBAUT = {"libuv-datei-verweis", "holen-ohne-netz"}

ERST = ("A | bun | windows-x64 | - | 1.4.4 | erstaufnahme | satz:sha256 von bun.exe und des Archivs gemessen am 01.12.2026, Archiv gleich "
        "SHASUMS256.txt der Veroeffentlichung | Entscheid des Orchestrators 30.11.2026 | 01.12.2026")
SHA_ALT = "cb1d8e6564e655e49d30cead359750a1cbbd12f42651caa4b62244d7bd93c244"
SHA_NEU = "e" * 64
ZWEITE = ("A | bun | windows-x64 | 1.4.4 | 1.4.5 | advisory:CVE-2026-12345 | satz:sha256 gegen SHASUMS256.txt gemessen | "
          "Entscheid des Orchestrators 16.12.2026 | 16.12.2026")


def modul_laden():
    spec = importlib.util.spec_from_file_location("fremdlaufzeit_test", WERKZEUG)
    m = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(m)
    return m


def lesen(pfad):
    with open(pfad, encoding="utf-8") as f:
        return f.read()


def schreiben(pfad, text):
    with open(pfad, "w", encoding="utf-8", newline="") as f:
        f.write(text)


def aufrufen(argv):
    r = subprocess.run([sys.executable, "-I", "-B", WERKZEUG] + argv, capture_output=True, text=True, check=False)
    return r.returncode, r.stdout, r.stderr


def erste_zeile(rc, aus, err):
    text = aus if rc == 0 else err
    return text.split("\n", 1)[0]


class Netz:
    """Replacement of netz_holen: answers from a dict, or fails on every call; counts the calls."""

    def __init__(self, antworten=None):
        self.antworten, self.aufrufe = antworten, []

    def __call__(self, url):
        self.aufrufe.append(url)
        if self.antworten is None:
            raise AssertionError(f"network call in a test: {url}")
        if url not in self.antworten:
            raise OSError("not found")
        return self.antworten[url]


class FaelleTeilA(unittest.TestCase):
    """The case folders of part A, run as a separate process against the tool."""

    def test_the_folders_are_exactly_the_cases_of_the_contract(self):
        self.assertEqual(set(os.listdir(FAELLE)), FAELLE_A)

    def test_every_case_folder(self):
        for name in sorted(FAELLE_A):
            with self.subTest(fall=name):
                ordner = os.path.join(FAELLE, name)
                aufruf = [z for z in lesen(os.path.join(ordner, "aufruf.txt")).split("\n") if z]
                soll = lesen(os.path.join(ordner, "soll.txt")).split("\n")
                rc, aus, err = aufrufen(aufruf + ["--rust", os.path.join(ordner, "rust")])
                self.assertEqual(f"exit {rc}", soll[0], err or aus)
                self.assertTrue(erste_zeile(rc, aus, err).startswith(soll[1]), (soll[1], aus, err))
                if rc == 0:
                    self.assertEqual(err, "")
                    self.assertEqual(aus.count("\n"), 1)

    def test_a_link_to_a_matching_file_is_red(self):
        tmp = tempfile.mkdtemp(prefix="wb-fremdlaufzeit-test-")
        self.addCleanup(shutil.rmtree, tmp, ignore_errors=True)
        rust = os.path.join(tmp, "rust")
        shutil.copytree(os.path.join(FAELLE, "libuv-kopf-1530", "rust"), rust)
        belege = os.path.join(rust, "paket", "fremdlaufzeit", "belege")
        datei = os.path.join(belege, "node-v26.20.0-uv-version.h")
        self.assertEqual(aufrufen(["libuv", "--fassung", "26.20.0", "--quelle", "kopf", "--rust", rust])[0], 0, "counter-case")
        os.rename(datei, os.path.join(tmp, "echt.h"))
        os.symlink(os.path.join(tmp, "echt.h"), datei)
        rc, aus, err = aufrufen(["libuv", "--fassung", "26.20.0", "--quelle", "kopf", "--rust", rust])
        self.assertEqual(rc, 65)
        self.assertTrue(err.startswith("fremdlaufzeit.quelle_fehlt: "), err)

    def test_the_real_evidence_list_is_green(self):
        rc, aus, err = aufrufen(["belege"])
        self.assertEqual(rc, 0, err)
        self.assertTrue(aus.startswith("fremdlaufzeit: belege gruen ("), aus)

    def test_the_rule_of_uv_is_that_of_node_libuv(self):
        m = modul_laden()
        nl = m.node_libuv()
        self.assertEqual(os.path.realpath(nl.__file__), os.path.realpath(os.path.join(HIER, "node-libuv.py")))
        self.assertEqual(m.uv_lesen("1.53", "26.20.0", "index"), ((1, 53, 0), "1.53.0"))
        self.assertEqual(m.uv_lesen("1.100.0", "26.20.0", "index")[0], (1, 100, 0))
        with self.assertRaises(m.Befund) as b:
            m.uv_lesen("1.x", "26.20.0", "index")
        self.assertEqual(b.exception.code, "quelle_form")
        self.assertEqual(tuple(nl.MINDEST_UV), (1, 53, 0))

    def test_wrong_calls_end_with_64(self):
        for argv, code in (([], "aufruf"), (["weg"], "aufruf"), (["libuv", "--fassung", "26.20.0"], "aufruf"),
                           (["libuv", "--fassung", "26.20.0", "--quelle", "kopf", "--quelle", "index"], "aufruf"),
                           (["belege", "--zusatz", "x"], "aufruf"), (["aufnahme", "--plattform", "windows-x64"], "aufruf")):
            with self.subTest(argv=argv):
                rc, aus, err = aufrufen(argv)
                self.assertEqual(rc, 64, err)
                self.assertTrue(err.startswith(f"fremdlaufzeit.{code}: "), err)


class Holen(unittest.TestCase):
    """The only network command, with the network function replaced: it never reaches the network."""

    def setUp(self):
        self.m = modul_laden()
        self.tmp = tempfile.mkdtemp(prefix="wb-fremdlaufzeit-test-")
        self.addCleanup(shutil.rmtree, self.tmp, ignore_errors=True)
        self.ausgabe = os.path.join(self.tmp, "aus")

    def main(self, argv, netz):
        self.m.netz_holen = netz
        aus, err = io.StringIO(), io.StringIO()
        with contextlib.redirect_stdout(aus), contextlib.redirect_stderr(err):
            rc = self.m.main(["fremdlaufzeit.py"] + argv)
        return rc, aus.getvalue(), err.getvalue()

    def archiv(self, dateien):
        puffer = io.BytesIO()
        with tarfile.open(fileobj=puffer, mode="w:gz") as tar:
            for name, inhalt in dateien.items():
                info = tarfile.TarInfo(name)
                info.size = len(inhalt)
                tar.addfile(info, io.BytesIO(inhalt))
        return puffer.getvalue()

    def antworten(self, archiv, sha=None):
        sha = sha or hashlib.sha256(archiv).hexdigest()
        return {"https://nodejs.org/dist/v26.20.0/SHASUMS256.txt": f"{'0' * 64}  node-v26.20.0.pkg\n{sha}  node-v26.20.0.tar.gz\n".encode(),
                "https://nodejs.org/dist/v26.20.0/node-v26.20.0.tar.gz": archiv,
                "https://nodejs.org/dist/index.json": b'[{"version": "v26.20.0", "uv": "1.53.0"}]\n'}

    def test_without_netz_it_ends_with_64_and_calls_nothing(self):
        netz = Netz()
        rc, aus, err = self.main(["holen", "--fassung", "26.20.0", "--form", "kopf", "--ausgabe", self.ausgabe], netz)
        self.assertEqual(rc, 64)
        self.assertTrue(err.startswith("fremdlaufzeit.netz_fehlt: "), err)
        self.assertEqual(netz.aufrufe, [])
        self.assertFalse(os.path.exists(self.ausgabe))

    def test_an_existing_output_folder_ends_with_64(self):
        os.makedirs(self.ausgabe)
        netz = Netz()
        rc, _, err = self.main(["holen", "--netz", "--fassung", "26.20.0", "--form", "index", "--ausgabe", self.ausgabe], netz)
        self.assertEqual((rc, netz.aufrufe), (64, []), err)

    def test_kopf_writes_only_the_header_and_prints_the_line_that_libuv_accepts(self):
        kopf = lesen(os.path.join(FAELLE, "libuv-kopf-1530", "rust", "paket", "fremdlaufzeit", "belege",
                                  "node-v26.20.0-uv-version.h")).encode()
        archiv = self.archiv({"node-v26.20.0/README.md": b"x\n", "node-v26.20.0/deps/uv/include/uv/version.h": kopf})
        rc, aus, err = self.main(["holen", "--netz", "--fassung", "26.20.0", "--form", "kopf", "--ausgabe", self.ausgabe],
                                 Netz(self.antworten(archiv)))
        self.assertEqual(rc, 0, err)
        self.assertEqual(os.listdir(self.ausgabe), ["node-v26.20.0-uv-version.h"])
        zeile = [z for z in aus.split("\n") if z.startswith("Zeile der Belegliste: ")][0][len("Zeile der Belegliste: "):]
        self.assertIn(f"| {hashlib.sha256(kopf).hexdigest()} |", zeile)
        self.assertIn(f"| {hashlib.sha256(archiv).hexdigest()} |", zeile)
        # the printed line and the file make a green evidence list
        rust = os.path.join(self.tmp, "rust")
        os.makedirs(os.path.join(rust, "paket", "fremdlaufzeit", "belege"))
        shutil.copy(os.path.join(self.ausgabe, "node-v26.20.0-uv-version.h"), os.path.join(rust, "paket", "fremdlaufzeit", "belege"))
        schreiben(os.path.join(rust, "paket", "fremdlaufzeit", "belege.txt"), zeile + "\n")
        self.assertEqual(aufrufen(["libuv", "--fassung", "26.20.0", "--quelle", "kopf", "--rust", rust])[0], 0)

    def test_index_writes_the_list(self):
        rc, aus, err = self.main(["holen", "--netz", "--fassung", "26.20.0", "--form", "index", "--ausgabe", self.ausgabe],
                                 Netz(self.antworten(b"")))
        self.assertEqual(rc, 0, err)
        self.assertEqual(len(os.listdir(self.ausgabe)), 1)
        self.assertIn("| https://nodejs.org/dist/index.json | - |", aus)

    def test_a_wrong_archive_sum_is_holen_sha(self):
        archiv = self.archiv({"node-v26.20.0/deps/uv/include/uv/version.h": b"x\n"})
        rc, _, err = self.main(["holen", "--netz", "--fassung", "26.20.0", "--form", "kopf", "--ausgabe", self.ausgabe],
                               Netz(self.antworten(archiv, "1" * 64)))
        self.assertEqual(rc, 65)
        self.assertTrue(err.startswith("fremdlaufzeit.holen_sha: "), err)
        self.assertFalse(os.path.exists(self.ausgabe))

    def test_an_archive_without_the_header_is_holen_form(self):
        archiv = self.archiv({"node-v26.20.0/README.md": b"x\n"})
        rc, _, err = self.main(["holen", "--netz", "--fassung", "26.20.0", "--form", "kopf", "--ausgabe", self.ausgabe],
                               Netz(self.antworten(archiv)))
        self.assertEqual(rc, 65)
        self.assertTrue(err.startswith("fremdlaufzeit.holen_form: "), err)

    def test_a_failed_fetch_is_holen_netz_69(self):
        rc, _, err = self.main(["holen", "--netz", "--fassung", "26.20.0", "--form", "index", "--ausgabe", self.ausgabe], Netz({}))
        self.assertEqual(rc, 69)
        self.assertTrue(err.startswith("fremdlaufzeit.holen_netz: "), err)


class Aufnahme(unittest.TestCase):
    """Part B in a throwaway copy of rust/paket and crates/lauf/src/gate.rs; every case changes one place of the change to 1.4.5."""

    def setUp(self):
        self.tmp = tempfile.mkdtemp(prefix="wb-fremdlaufzeit-test-")
        self.addCleanup(shutil.rmtree, self.tmp, ignore_errors=True)
        self.rust = os.path.join(self.tmp, "rust")
        shutil.copytree(HIER, os.path.join(self.rust, "paket"), ignore=shutil.ignore_patterns("__pycache__"))
        os.makedirs(os.path.join(self.rust, "crates", "lauf", "src"))
        shutil.copy(os.path.join(RUST, "crates", "lauf", "src", "gate.rs"), os.path.join(self.rust, "crates", "lauf", "src", "gate.rs"))

    def pfad(self, d):
        return os.path.join(self.rust, "paket", d)

    def aendern(self, d, alt, neu, anzahl=1):
        text = lesen(self.pfad(d))
        self.assertEqual(text.count(alt), anzahl, f"{d}: {alt!r}")
        schreiben(self.pfad(d), text.replace(alt, neu))

    def zeile_aendern(self, d, anfang, alt, neu):
        """Changes `alt` only in the one line of d that starts with `anfang`."""
        zeilen = lesen(self.pfad(d)).split("\n")
        treffer = [i for i, z in enumerate(zeilen) if z.startswith(anfang)]
        self.assertEqual(len(treffer), 1, f"{d}: {anfang!r}")
        self.assertIn(alt, zeilen[treffer[0]])
        zeilen[treffer[0]] = zeilen[treffer[0]].replace(alt, neu)
        schreiben(self.pfad(d), "\n".join(zeilen))

    def aufnahme(self):
        return aufrufen(["aufnahme", "--rust", self.rust])

    def gruen(self):
        rc, aus, err = self.aufnahme()
        self.assertEqual(rc, 0, err)
        return aus

    def rot(self, code, enthaelt=None):
        rc, aus, err = self.aufnahme()
        self.assertEqual(rc, 65, aus)
        self.assertTrue(err.startswith(f"fremdlaufzeit.{code}: "), err)
        if enthaelt:
            self.assertIn(enthaelt, err.split("\n", 1)[0])
        return err

    WECHSEL = ("laufzeiten", "lieferumfang", "herkunft", "verzeichnis", "quellen", "fremd-quellen", "hinweis", "aufnahme")

    def wechsel(self, ohne=()):
        """The change of bun to 1.4.5 with every place, except those named in `ohne`."""
        if "laufzeiten" not in ohne:
            self.zeile_aendern("laufzeiten.txt", "L | bun |", f"| 1.4.4 | {SHA_ALT} |", f"| 1.4.5 | {SHA_NEU} |")
        if "herkunft" not in ohne:
            self.zeile_aendern("laufzeiten.txt", "L | bun |", "bun-v1.4.4/", "bun-v1.4.5/")
        if "lieferumfang" not in ohne:
            self.aendern("windows-x64/lieferumfang.txt", f"fremd:bun:1.4.4:{SHA_ALT}", f"fremd:bun:1.4.5:{SHA_NEU}")
        if "verzeichnis" not in ohne:
            self.zeile_aendern("windows-x64/fremd-verzeichnis.txt", "P | bun |", "P | bun | 1.4.4 |", "P | bun | 1.4.5 |")
        if "quellen" not in ohne:
            self.zeile_aendern("windows-x64/fremd-verzeichnis.txt", "P | bun |", "bun-1.4.4-source.tar.gz", "bun-1.4.5-source.tar.gz")
        if "fremd-quellen" not in ohne:
            self.aendern("windows-x64/fremd-quellen.txt", "Q | bun-1.4.4-source.tar.gz", "Q | bun-1.4.5-source.tar.gz")
        if "hinweis" not in ohne:
            text = lesen(self.pfad("windows-x64/bun-ersetzen.txt"))
            self.assertIn("Bun 1.4.4", text)
            schreiben(self.pfad("windows-x64/bun-ersetzen.txt"), text.replace("1.4.4", "1.4.5"))
        if "aufnahme" not in ohne:
            schreiben(self.pfad("fremdlaufzeit/aufnahmen.txt"), lesen(self.pfad("fremdlaufzeit/aufnahmen.txt")) + ZWEITE + "\n")

    def test_the_real_files_are_green(self):
        self.assertEqual(self.gruen(), "fremdlaufzeit: aufnahme gruen (bun windows-x64 1.4.4)\n")
        rc, aus, err = aufrufen(["aufnahme"])
        self.assertEqual((rc, aus), (0, "fremdlaufzeit: aufnahme gruen (bun windows-x64 1.4.4)\n"), err)

    def test_the_first_intake_is_in_the_real_list(self):
        self.assertIn(ERST, lesen(os.path.join(HIER, "fremdlaufzeit", "aufnahmen.txt")).split("\n"))

    def test_the_full_change_is_green(self):
        self.wechsel()
        self.assertEqual(self.gruen(), "fremdlaufzeit: aufnahme gruen (bun windows-x64 1.4.5)\n")

    def test_each_missing_place_of_the_change_is_red_and_green_again(self):
        erwartet = {"laufzeiten": ("aufnahme_laufzeit", "paket.laufzeit_bun"), "lieferumfang": ("aufnahme_laufzeit", "paket.laufzeit_bun"),
                    "herkunft": ("aufnahme_herkunft", None), "verzeichnis": ("aufnahme_fremd", "paket.fremd_ohne_verzeichnis"),
                    "quellen": ("aufnahme_quellen", None), "fremd-quellen": ("aufnahme_quellen", None),
                    "hinweis": ("aufnahme_hinweis", "Bun 1.4.5"), "aufnahme": ("aufnahme_fehlt", None)}
        for stelle in self.WECHSEL:
            with self.subTest(stelle=stelle):
                self.setUp()
                self.wechsel(ohne=(stelle,))
                self.rot(*erwartet[stelle])
                self.setUp()
                self.wechsel()
                self.gruen()

    def test_a_notice_that_still_names_the_old_release_is_red(self):
        self.wechsel()
        schreiben(self.pfad("windows-x64/bun-ersetzen.txt"), lesen(self.pfad("windows-x64/bun-ersetzen.txt")) + "Vorher: Bun 1.4.4.\n")
        self.rot("aufnahme_hinweis", "Bun 1.4.4")

    def test_the_list_missing_or_of_wrong_form_is_red(self):
        os.remove(self.pfad("fremdlaufzeit/aufnahmen.txt"))
        self.rot("aufnahme_form")
        for alt, neu in (("advisory:CVE-2026-12345", "advisory:"), ("advisory:CVE-2026-12345", "advisory:CVE-26-1"),
                         ("advisory:CVE-2026-12345", "meldung"), ("satz:sha256 gegen SHASUMS256.txt gemessen", "gemessen"),
                         ("Entscheid des Orchestrators 16.12.2026", "Entscheid 16.12.2026"), ("| 16.12.2026\n", "| 32.12.2026\n"),
                         ("| 1.4.5 |", "| 1.4 |"), ("| windows-x64 | 1.4.4 | 1.4.5", "| windows | 1.4.4 | 1.4.5")):
            with self.subTest(alt=alt, neu=neu):
                self.setUp()
                self.wechsel()
                self.aendern("fremdlaufzeit/aufnahmen.txt", alt, neu)
                self.rot("aufnahme_form")
        self.setUp()
        self.wechsel()
        self.aendern("fremdlaufzeit/aufnahmen.txt", "advisory:CVE-2026-12345", "advisory:CVE-2026-12345, GHSA-2c4m-59x8-rr8q")
        self.gruen()

    def test_a_cr_in_the_list_is_red(self):
        self.aendern("fremdlaufzeit/aufnahmen.txt", "| 01.12.2026\n", "| 01.12.2026\r\n")
        self.rot("aufnahme_form")

    def test_chains(self):
        for alt, neu, code in (("| 1.4.4 | 1.4.5 |", "| 1.4.3 | 1.4.5 |", "aufnahme_kette"),
                               ("| 1.4.4 | 1.4.5 |", "| - | 1.4.5 |", "aufnahme_kette"),
                               ("| 1.4.4 | 1.4.5 |", "| 1.4.4 | 1.4.4 |", "aufnahme_doppelt")):
            with self.subTest(neu=neu):
                self.setUp()
                self.wechsel()
                self.aendern("fremdlaufzeit/aufnahmen.txt", alt, neu)
                self.rot(code)

    def test_the_first_intake_must_come_first(self):
        schreiben(self.pfad("fremdlaufzeit/aufnahmen.txt"), ZWEITE + "\n" + ERST + "\n")
        self.rot("aufnahme_kette")

    def test_a_licence_that_differs_from_the_register_is_red(self):
        self.zeile_aendern("laufzeiten.txt", "L | bun |", "| MIT, mit", "| Apache-2.0, mit")
        self.rot("aufnahme_lizenz")

    def test_a_chain_without_a_delivered_runtime_is_red(self):
        schreiben(self.pfad("fremdlaufzeit/aufnahmen.txt"), lesen(self.pfad("fremdlaufzeit/aufnahmen.txt"))
                  + "A | node | windows-x64 | - | 26.20.0 | pflege | libuv:kopf | Entscheid des Orchestrators 16.12.2026 | 16.12.2026\n")
        self.rot("aufnahme_ohne_laufzeit")

    def test_bun_without_its_line_in_the_positive_list(self):
        self.aendern("windows-x64/lieferumfang.txt", f"programm lib/bun/bun.exe fremd:bun:1.4.4:{SHA_ALT}\n", "")
        err = self.rot("aufnahme_laufzeit", "paket.laufzeit_bun")
        self.assertIn("fremdlaufzeit.aufnahme_paket: ", err)

    def test_step_10_for_node(self):
        m = modul_laden()
        rust = os.path.join(FAELLE, "belege-gruen", "rust")
        letzte = {"name": "node", "plattform": "windows-x64", "nach": "26.13.1", "beleg": "libuv:kopf"}
        p = m.node_schritt(rust, letzte)
        self.assertEqual([c for c, _ in p], ["aufnahme_libuv"])
        self.assertIn("libuv_klein", p[0][1])
        self.assertEqual(m.node_schritt(rust, dict(letzte, nach="26.20.0")), [], "counter-case: libuv 1.53.0")
        p = m.node_schritt(rust, dict(letzte, nach="26.20.0", beleg="satz:gemessen"))
        self.assertEqual([c for c, _ in p], ["aufnahme_libuv"])


if __name__ == "__main__":
    unittest.main()
