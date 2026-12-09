"""Tests of advisories-urteil.py: which output of cargo-deny blocks, which only reports, which is not understood.

Run as `python3 -I -B tools/test_advisories_urteil.py`. Standard library only, no cargo, no network.
"""

import json
import os
import subprocess
import sys
import tempfile
import unittest

HIER = os.path.dirname(os.path.abspath(__file__))
URTEIL = os.path.join(HIER, "advisories-urteil.py")


def diag(code, severity, ident="RUSTSEC-2099-0001", paket="serde", titel="Forged advisory", version="1.0.0"):
    fields = {
        "code": code,
        "severity": severity,
        "message": titel,
        "advisory": {"id": ident, "package": paket, "title": titel},
        "graphs": [{"Krate": {"name": paket, "version": version}}],
    }
    return json.dumps({"type": "diagnostic", "fields": fields})


def laufen(zeilen, exit_code, modus="streng"):
    with tempfile.TemporaryDirectory() as tmp:
        datei = os.path.join(tmp, "deny.json")
        with open(datei, "w", encoding="utf-8") as f:
            f.write("\n".join(zeilen) + ("\n" if zeilen else ""))
        r = subprocess.run(
            [sys.executable, "-I", "-B", URTEIL, modus, datei, str(exit_code)],
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            universal_newlines=True,
        )
    return r.returncode, r.stdout


class Urteil(unittest.TestCase):
    def test_vulnerability_blocks(self):
        rc, aus = laufen([diag("vulnerability", "error")], 1)
        self.assertEqual(rc, 3)
        self.assertIn("advisories: vulnerability RUSTSEC-2099-0001 serde 1.0.0", aus)
        self.assertIn("1 blocking, 0 report", aus)

    def test_unmaintained_and_yanked_only_report(self):
        zeilen = [
            diag("unmaintained", "error", "RUSTSEC-2099-0002", "zvariant"),
            diag("yanked", "warning", "-", "pin-project-lite"),
        ]
        rc, aus = laufen(zeilen, 1)
        self.assertEqual(rc, 0)
        self.assertIn("unmaintained RUSTSEC-2099-0002 zvariant", aus)
        self.assertIn("0 blocking, 2 report", aus)

    def test_vulnerability_next_to_report_still_blocks(self):
        rc, _ = laufen([diag("unmaintained", "error"), diag("vulnerability", "error")], 1)
        self.assertEqual(rc, 3)

    def test_unsound_blocks_in_mode_streng(self):
        rc, aus = laufen([diag("unsound", "error", "RUSTSEC-2099-0004", "smallvec", version="1.2.3")], 1, "streng")
        self.assertEqual(rc, 3)
        self.assertIn("advisories: unsound RUSTSEC-2099-0004 smallvec 1.2.3", aus)
        self.assertIn("summary: 1 blocking, 0 report, 0 other warning(s) (mode streng)", aus)
        self.assertNotIn("note:", aus)

    def test_unsound_reports_in_mode_bericht(self):
        rc, aus = laufen([diag("unsound", "error", "RUSTSEC-2099-0004", "smallvec", version="1.2.3")], 1, "bericht")
        self.assertEqual(rc, 0)
        self.assertIn("advisories: unsound RUSTSEC-2099-0004 smallvec 1.2.3", aus)
        self.assertIn("summary: 0 blocking, 1 report, 0 other warning(s) (mode bericht)", aus)
        self.assertIn("advisories: note: 1 unsound advisory(ies)", aus)

    def test_unsound_and_notice_in_both_modes(self):
        zeilen = [diag("unsound", "error"), diag("notice", "error")]
        rc, aus = laufen(zeilen, 1, "bericht")
        self.assertEqual(rc, 0)
        self.assertIn("0 blocking, 2 report", aus)
        rc, aus = laufen(zeilen, 1, "streng")
        self.assertEqual(rc, 3)
        self.assertIn("1 blocking, 1 report", aus)

    def test_other_kinds_report_in_both_modes(self):
        zeilen = [
            diag("unmaintained", "error", "RUSTSEC-2099-0002", "zvariant"),
            diag("notice", "error", "RUSTSEC-2099-0005", "time"),
            diag("yanked", "warning", "-", "pin-project-lite"),
        ]
        for modus in ("streng", "bericht"):
            rc, aus = laufen(zeilen, 1, modus)
            self.assertEqual(rc, 0, modus)
            self.assertIn("0 blocking, 3 report", aus)
            self.assertNotIn("note:", aus)

    def test_vulnerability_blocks_in_both_modes(self):
        for modus in ("streng", "bericht"):
            rc, aus = laufen([diag("vulnerability", "error")], 1, modus)
            self.assertEqual(rc, 3, modus)
            self.assertIn("1 blocking, 0 report", aus)

    def test_ignored_unsound_does_not_block(self):
        rc, aus = laufen([diag("unsound", "note")], 0, "streng")
        self.assertEqual(rc, 0)
        self.assertIn("ignored unsound", aus)

    def test_unknown_mode_is_not_understood(self):
        for modus in ("", "Streng", "warn", "all"):
            rc, aus = laufen([diag("unsound", "error")], 1, modus)
            self.assertEqual(rc, 2, modus)
            self.assertIn("unknown mode", aus)
        rc, _ = laufen([], 0, "lax")
        self.assertEqual(rc, 2)

    def test_clean(self):
        rc, aus = laufen([], 0)
        self.assertEqual(rc, 0)
        self.assertIn("0 blocking, 0 report", aus)

    def test_ignored_vulnerability_does_not_block(self):
        rc, aus = laufen([diag("vulnerability", "note")], 0)
        self.assertEqual(rc, 0)
        self.assertIn("ignored vulnerability", aus)

    def test_summary_and_other_types_are_skipped(self):
        rc, _ = laufen([json.dumps({"type": "summary", "fields": {}}), json.dumps({"type": "log", "fields": {}})], 0)
        self.assertEqual(rc, 0)

    def test_exit_does_not_fit_the_output(self):
        self.assertEqual(laufen([diag("unmaintained", "error")], 0)[0], 2)
        self.assertEqual(laufen([], 1)[0], 2)
        self.assertEqual(laufen([diag("yanked", "warning")], 1)[0], 2)
        self.assertEqual(laufen([], 101)[0], 2)

    def test_error_of_another_kind_is_not_a_finding(self):
        rc, aus = laufen([diag("parse-error", "error")], 1)
        self.assertEqual(rc, 2)
        self.assertIn("not understood", aus)

    def test_other_warning_is_listed(self):
        rc, aus = laufen([diag("index-failure", "warning")], 0)
        self.assertEqual(rc, 0)
        self.assertIn("warning index-failure", aus)

    def test_garbage_is_not_understood(self):
        self.assertEqual(laufen(["error: failed to load the database"], 1)[0], 2)
        self.assertEqual(laufen(["[1, 2]"], 0)[0], 2)
        self.assertEqual(laufen(['{"type": "diagnostic"}'], 0)[0], 2)

    def test_missing_file_and_bad_usage(self):
        r = subprocess.run(
            [sys.executable, "-I", "-B", URTEIL, "streng", "/nonexistent/x.json", "0"], stdout=subprocess.PIPE, universal_newlines=True
        )
        self.assertEqual(r.returncode, 2)
        r = subprocess.run([sys.executable, "-I", "-B", URTEIL], stdout=subprocess.PIPE, universal_newlines=True)
        self.assertEqual(r.returncode, 2)
        # The old form without a mode is a usage error, never a verdict.
        r = subprocess.run([sys.executable, "-I", "-B", URTEIL, "/nonexistent/x.json", "0"], stdout=subprocess.PIPE, universal_newlines=True)
        self.assertEqual(r.returncode, 2)


if __name__ == "__main__":
    unittest.main()
