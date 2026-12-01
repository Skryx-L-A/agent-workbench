"""Zeitmodus von S1 (Entscheid des Orchestrators, 28.11.2026): `drehbuch.py --zeit ruhig|tor`, Vorgabe ruhig.

Anlass: Das Tor mass S1 neben anderen Laeufen und war rot bei t0_t1_s = 2,075 s und grenze_s = 2,0 s. Die Grenze gilt nur auf einer
ruhigen Messmaschine (README, Zeitmessungen). Gegenprobe:
  - ruhig: 2,075 s bei Grenze 2,0 s ist rot, 1,9 s gruen.
  - tor: 2,075 s ist gruen, ohne Urteil ueber die Grenze; `grenze_s` und `Zeit nicht ruhig gemessen` stehen in den Messwerten.
    Ohne Eingabefeld (falsche Reihenfolge, kein Klick) bleibt der Teil rot. Die Reihenfolge mit Browser prueft test_sitzung_klick.
  - Der Teil steht in beiden Modi an derselben Stelle (Codes `s1.teil<n>` behalten ihre Nummern).
  - Aufruf: --zeit tor nur gegen die Attrappe und nie mit --fehler s1-eingabefeld-spaet (den Fehler erkennt nur die Grenze); Exit 2.
Nur Standardbibliothek, ohne Browser. Aufruf: python3 -I -B test_s1_zeit.py
"""
import os
import subprocess
import sys
import unittest

HIER = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HIER)

from drehbuchlib import schritte  # noqa: E402

GRENZE = {"grenzen": {"start_s": 2.0}}


def teil(zeit, dauer_s):
    k = dict(GRENZE)
    if zeit is not None:
        k["zeit"] = zeit
    s = schritte.Schritt("S1", "Sitzung mit Cloud-Modell starten")
    schritte.zeit_teil(s, k, dauer_s)
    return s


class Zeitteil(unittest.TestCase):
    def test_ruhig_rot_bei_2075(self):
        s = teil("ruhig", 2.075)
        self.assertEqual(s.ergebnis(), "rot")
        self.assertEqual(s.messwerte["grenze_s"], 2.0)
        self.assertNotIn("zeit", s.messwerte)

    def test_ohne_modus_ist_ruhig(self):
        self.assertEqual(teil(None, 2.075).ergebnis(), "rot")
        self.assertEqual(teil(None, 1.9).ergebnis(), "gruen")

    def test_ruhig_gruen_unter_der_grenze(self):
        self.assertEqual(teil("ruhig", 1.9).ergebnis(), "gruen")

    def test_ruhig_rot_ohne_eingabefeld(self):
        self.assertEqual(teil("ruhig", None).ergebnis(), "rot")

    def test_tor_gruen_bei_2075_ohne_urteil(self):
        s = teil("tor", 2.075)
        self.assertEqual(s.ergebnis(), "gruen")
        self.assertEqual(s.messwerte["grenze_s"], 2.0)
        self.assertEqual(s.messwerte["zeit"], "Zeit nicht ruhig gemessen")

    def test_tor_rot_ohne_eingabefeld(self):
        self.assertEqual(teil("tor", None).ergebnis(), "rot")

    def test_ein_teil_in_beiden_modi(self):
        for zeit in ("ruhig", "tor"):
            s = teil(zeit, 1.0)
            self.assertEqual([(a, ok) for a, _, ok in s.teile], [("haupt", True)], zeit)


class Aufruf(unittest.TestCase):
    def lauf(self, *arg):
        p = subprocess.run([sys.executable, "-I", "-B", os.path.join(HIER, "drehbuch.py")] + list(arg), capture_output=True, text=True,
                           timeout=60, cwd=HIER, env={"PATH": os.environ.get("PATH", "/usr/bin:/bin"), "HOME": os.environ.get("HOME", "/")})
        return p.returncode, p.stderr

    def test_tor_nur_gegen_die_attrappe(self):
        rc, err = self.lauf("--ziel", "echt", "--zeit", "tor")
        self.assertEqual(rc, 2, err)
        self.assertIn("--zeit tor gibt es nur gegen die Attrappe", err)

    def test_tor_nicht_mit_dem_spaeten_fehler(self):
        rc, err = self.lauf("--ziel", "attrappe", "--zeit", "tor", "--fehler", "s1-eingabefeld-spaet")
        self.assertEqual(rc, 2, err)
        self.assertIn("schliessen sich aus", err)

    def test_unbekannter_modus(self):
        rc, err = self.lauf("--ziel", "attrappe", "--zeit", "schnell")
        self.assertEqual(rc, 2, err)


if __name__ == "__main__":
    unittest.main()
