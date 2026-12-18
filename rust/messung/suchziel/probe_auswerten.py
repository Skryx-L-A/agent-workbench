#!/usr/bin/env python3
"""Test der Auswertung `auswerten.py` mit einem erfundenen kleinen Satz (nur Standardbibliothek).

    python3 -I rust/messung/suchziel/probe_auswerten.py

Die Fragen, Pfade und Urteile sind erfunden. Exit 0: alle Prüfungen grün.
"""
import json
import os
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import auswerten  # noqa: E402

FRAGEN = [
    {"id": "f1", "split": "test", "expected": ["a/ziel.md"]},
    {"id": "f2", "split": "test"},
    {"id": "f3", "split": "test"},
    {"id": "f4", "split": "dev"},
    {"id": "f5", "split": "test"},
]
URTEILE = {
    "f2": {"b/zwei.md": 2, "b/eins.md": 1},
    "f3": {"c/nah.md": 1},
    "f4": {"d/x.md": 2},
    "f5": {"e/spaet.md": 2},
}
ZEHN = [f"z/{i}.md" for i in range(10)]
LAUF = {
    "k": 10,
    "einstellungen": {
        "an": {"fragen": [
            {"id": "f1", "treffer": ["a/ziel.md"] + ZEHN[:9]},
            {"id": "f2", "treffer": ["b/eins.md", "b/zwei.md"]},
            {"id": "f3", "treffer": ["c/nah.md"]},
            {"id": "f4", "treffer": ["d/x.md"]},
            {"id": "f5", "treffer": ZEHN[:9] + ["e/spaet.md"]},
        ]},
        "aus": {"fragen": [
            {"id": "f1", "treffer": ZEHN[:5] + ["a/ziel.md"]},
            {"id": "f2", "treffer": ["b/zwei.md"]},
            {"id": "f3", "treffer": []},
            {"id": "f4", "treffer": []},
            {"id": "f5", "treffer": ZEHN + ["e/spaet.md"]},
        ]},
    },
}


class Auswertung(unittest.TestCase):
    def test_grad_2_zaehlt_grad_1_nicht(self):
        z = auswerten.bewerte(["b/eins.md", "b/zwei.md"], URTEILE["f2"], [])
        self.assertEqual((z["top1"], z["top5"], z["top10"], z["rang"]), (0.0, 1.0, 1.0, 2))

    def test_expected_ziel_zaehlt_als_grad_2(self):
        z = auswerten.bewerte(["a/ziel.md"], {"a/ziel.md": 0}, ["a/ziel.md"])
        self.assertEqual(z["top1"], 1.0)

    def test_platz_10_und_11(self):
        self.assertEqual(auswerten.bewerte(ZEHN[:9] + ["e/spaet.md"], URTEILE["f5"], [])["top10"], 1.0)
        z = auswerten.bewerte(ZEHN + ["e/spaet.md"], URTEILE["f5"], [])
        self.assertEqual((z["top10"], z["rang"], z["paare"]), (0.0, None, 10))

    def test_ungeurteilte_paare_der_ersten_zehn(self):
        z = auswerten.bewerte(ZEHN + ["e/spaet.md"], URTEILE["f5"], [])
        self.assertEqual(z["ungeurteilt"], ZEHN)
        self.assertEqual(auswerten.bewerte(["a/ziel.md"], {}, ["a/ziel.md"])["ungeurteilt"], [])

    def test_frage_ohne_grad_2_ist_nicht_beantwortbar(self):
        self.assertFalse(auswerten.bewerte(["c/nah.md"], URTEILE["f3"], [])["beantwortbar"])

    def test_tabelle_je_einstellung_nur_testhaelfte(self):
        e, zeilen = auswerten.auswerten(LAUF, FRAGEN, URTEILE, haelfte="test", n=200)
        an, aus = e["einstellungen"]["an"], e["einstellungen"]["aus"]
        self.assertEqual([z["id"] for z in zeilen["an"]], ["f1", "f2", "f3", "f5"])
        self.assertEqual((an["fragen"], an["beantwortbar"]), (4, 3))
        self.assertEqual((an["top1"]["wert"], an["top5"]["wert"], an["top10"]["wert"]), (1 / 3, 2 / 3, 1.0))
        self.assertEqual((aus["top1"]["wert"], aus["top5"]["wert"], aus["top10"]["wert"]), (1 / 3, 1 / 3, 2 / 3))
        # an: f1 9 ungeurteilt, f2 0, f3 0, f5 9; aus: f1 5, f2 0, f3 0, f5 10.
        self.assertEqual((an["ungeurteilt"], an["top10_paare"]), (18, 23))
        self.assertEqual((aus["ungeurteilt"], aus["top10_paare"]), (15, 17))
        self.assertAlmostEqual(e["an_minus_aus"]["top5"]["diff"], 1 / 3)
        self.assertAlmostEqual(e["an_minus_aus"]["top1"]["diff"], 0.0)

    def test_intervall_umschliesst_den_wert_und_ist_fest(self):
        e1, _ = auswerten.auswerten(LAUF, FRAGEN, URTEILE, haelfte="test", n=500)
        e2, _ = auswerten.auswerten(LAUF, FRAGEN, URTEILE, haelfte="test", n=500)
        self.assertEqual(e1, e2)
        for m in auswerten.KENNZAHLEN:
            w = e1["einstellungen"]["aus"][m]
            self.assertLessEqual(w["ci95"][0], w["wert"])
            self.assertGreaterEqual(w["ci95"][1], w["wert"])
            self.assertTrue(0.0 <= w["ci95"][0] <= w["ci95"][1] <= 1.0)
        # Alle Werte gleich: das Intervall ist ein Punkt.
        self.assertEqual(e1["einstellungen"]["an"]["top10"]["ci95"], [1.0, 1.0])

    def test_fremde_frage_bricht_ab(self):
        lauf = {"einstellungen": {"an": {"fragen": [{"id": "fremd", "treffer": []}]}}}
        with self.assertRaises(ValueError):
            auswerten.auswerten(lauf, FRAGEN, URTEILE)

    def test_an_und_aus_mit_verschiedenen_fragen_brechen_ab(self):
        lauf = json.loads(json.dumps(LAUF))
        lauf["einstellungen"]["aus"]["fragen"].pop()
        with self.assertRaises(ValueError):
            auswerten.auswerten(lauf, FRAGEN, URTEILE)

    def test_aufruf_schreibt_nur_zahlen_und_ids(self):
        with tempfile.TemporaryDirectory() as d:
            pfade = {}
            for name, wert in (("lauf", LAUF), ("fragen", FRAGEN), ("urteile", URTEILE)):
                pfade[name] = os.path.join(d, name + ".json")
                with open(pfade[name], "w", encoding="utf-8") as f:
                    json.dump(wert, f)
            ung = os.path.join(d, "ungeurteilt.json")
            aus = os.path.join(d, "aus.txt")
            alt = sys.stdout
            with open(aus, "w", encoding="utf-8") as sys.stdout:
                rc = auswerten.main(["--lauf", pfade["lauf"], "--fragen", pfade["fragen"], "--urteile",
                                     pfade["urteile"], "--haelfte", "test", "--ungeurteilt", ung])
            sys.stdout = alt
            self.assertEqual(rc, 0)
            with open(aus, encoding="utf-8") as f:
                text = f.read()
            self.assertNotIn(".md", text)
            self.assertIn("| an | 4 | 3 |", text)
            self.assertEqual(os.stat(ung).st_mode & 0o777, 0o600)
            with open(ung, encoding="utf-8") as f:
                self.assertEqual(json.load(f)["aus"]["f5"], ZEHN)


if __name__ == "__main__":
    unittest.main()
