"""Test der Merkmale, mit denen der Rekorder das Raster liest (Entscheid des Orchestrators, 29.11.2026). Aufruf: python3 -I -B test_aufnahme_merkmale.py

Anlass: Im Gesamtlauf auf m1u und m1v fand der Rekorder 0 Rasterzeilen, obwohl das Video Terminaltext zeigte. Er suchte die id
`raster-inhalt`; seit dem Umbau der Ansicht vom 26.11.2026 ist `raster-inhalt` nur noch eine Klasse, und Klassennamen gehoeren nicht zum
Vertrag. Vertraglich (Vertrag seite, SE7) sind `data-testid="terminal-raster"` am Hauptterminal und `terminal-zeile-<n>` je Zeile.
Der Test liest beide Merkmale aus den Quellen der Ansicht und aus dem Vertrag; aendert sich eines, wird er rot.
"""
import os
import re
import sys
import unittest

HIER = os.path.dirname(os.path.abspath(__file__))
RUST = os.path.normpath(os.path.join(HIER, "..", "..", ".."))
sys.path.insert(0, HIER)
import aufnahme  # noqa: E402


def lies(*teile):
    with open(os.path.join(RUST, *teile), encoding="utf-8") as f:
        return f.read()


class Merkmale(unittest.TestCase):
    def test_selektor_ist_der_vertragliche(self):
        self.assertEqual(aufnahme.RASTER, '[data-testid="terminal-raster"]')
        self.assertEqual(aufnahme.ZEILEN, '[data-testid="terminal-raster"] [data-testid^="terminal-zeile-"]')

    def test_die_ansicht_traegt_beide_merkmale(self):
        q = lies("crates", "ansicht", "src", "oberflaeche.rs")
        self.assertIn('Some("terminal-raster")', q)
        self.assertIn('format!("terminal-zeile-{i}")', q)

    def test_der_vertrag_nennt_beide_merkmale(self):
        v = lies("spec", "seite", "rust/spec/VERTRAEGE.md")
        self.assertIn("terminal-raster", v)
        self.assertIn("terminal-zeile-<n>", v)

    def test_der_rekorder_liest_zeilen_nur_ueber_ZEILEN(self):
        code = lies("spec", "vorfuehrung", "aufnahme", "aufnahme.py")
        self.assertEqual(code.count("eval_on_selector_all(ZEILEN,"), 2, "Text und Zahl der Zeilen")
        aufrufe = re.findall(r"(?:eval_on_selector_all|query_selector_all|wait_for_selector)\(([^,)]*)", code)
        self.assertFalse([a for a in aufrufe if "raster" in a and a.strip() not in ("RASTER", "ZEILEN")], aufrufe)

    def test_gegenprobe_der_alte_selektor_hat_keine_id_mehr(self):
        q = lies("crates", "ansicht", "src", "oberflaeche.rs")
        self.assertNotIn('id: "raster-inhalt"', q, "die alte id gibt es nicht mehr; #raster-inhalt faende nichts")


if __name__ == "__main__":
    unittest.main()
