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


def laufen(zeilen, exit_code):
    with tempfile.TemporaryDirectory() as tmp:
        datei = os.path.join(tmp, "deny.json")
        with open(datei, "w", encoding="utf-8") as f:
            f.write("\n".join(zeilen) + ("\n" if zeilen else ""))
        r = subprocess.run(
            [sys.executable, "-I", "-B", URTEIL, datei, str(exit_code)],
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
        self.assertIn("1 vulnerability, 0 report", aus)

    def test_unmaintained_and_yanked_only_report(self):
        zeilen = [
            diag("unmaintained", "error", "RUSTSEC-2099-0002", "zvariant"),
            diag("yanked", "warning", "-", "pin-project-lite"),
        ]
        rc, aus = laufen(zeilen, 1)
        self.assertEqual(rc, 0)
        self.assertIn("unmaintained RUSTSEC-2099-0002 zvariant", aus)
        self.assertIn("0 vulnerability, 2 report", aus)

    def test_vulnerability_next_to_report_still_blocks(self):
        rc, _ = laufen([diag("unmaintained", "error"), diag("vulnerability", "error")], 1)
        self.assertEqual(rc, 3)

    def test_unsound_and_notice_report(self):
        rc, aus = laufen([diag("unsound", "error"), diag("notice", "error")], 1)
        self.assertEqual(rc, 0)
        self.assertIn("0 vulnerability, 2 report", aus)

    def test_clean(self):
        rc, aus = laufen([], 0)
        self.assertEqual(rc, 0)
        self.assertIn("0 vulnerability, 0 report", aus)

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
        r = subprocess.run([sys.executable, "-I", "-B", URTEIL, "/nonexistent/x.json", "0"], stdout=subprocess.PIPE, universal_newlines=True)
        self.assertEqual(r.returncode, 2)
        r = subprocess.run([sys.executable, "-I", "-B", URTEIL], stdout=subprocess.PIPE, universal_newlines=True)
        self.assertEqual(r.returncode, 2)


if __name__ == "__main__":
    unittest.main()
