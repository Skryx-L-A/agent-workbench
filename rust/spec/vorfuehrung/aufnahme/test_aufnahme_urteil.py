"""Test des Urteils des Rekorders (aufnahme.urteil), ohne Playwright. Aufruf: python3 -I -B test_aufnahme_urteil.py

Fall der kurzen Sitzung (Gesamtlauf auf dem Paket m1u, 29.11.2026): Die Gegenprobe ging nie hinaus, blockiert war leer. Frueher rc 5, jetzt rc 10;
eine fehlende Positivkontrolle ist nie gruen.
"""
import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import aufnahme  # noqa: E402

U = aufnahme.urteil


class Urteil(unittest.TestCase):
    def test_gruen_nur_mit_gesendeter_und_blockierter_gegenprobe(self):
        self.assertEqual(U(0, 0, ["Text"], True, "abgebrochen", {40}), 0)
        self.assertEqual(U(0, 0, ["Text", "Groesse"], True, "abgebrochen", {40}), 0, "Groesse wird nur genannt")

    def test_kurze_sitzung_gegenprobe_nie_gesendet_ist_rc_10(self):
        # der Stand aus aufnahme.json der beiden m1u-Laeufe
        self.assertEqual(U(0, 0, [], True, None, set()), aufnahme.RC_OHNE_GEGENPROBE)
        self.assertEqual(U(0, 0, [], True, None, {40}), aufnahme.RC_OHNE_GEGENPROBE, "auch mit Raster")
        self.assertNotEqual(aufnahme.RC_OHNE_GEGENPROBE, 0)

    def test_gesendet_aber_nicht_blockiert_ist_rc_5(self):
        self.assertEqual(U(0, 0, [], True, "durchgelassen", {40}), 5)
        self.assertEqual(U(0, 0, ["Text"], True, "durchgelassen", {40}), 5, "fetch kam durch")
        self.assertEqual(U(0, 0, [], True, "abgebrochen", {40}), 5, "abgebrochen, aber nicht gezaehlt")
        self.assertEqual(U(0, 0, ["Text", "Text"], True, "abgebrochen", {40}), 5, "zweimal")
        self.assertEqual(U(0, 0, ["Text", "POST-starten"], True, "abgebrochen", {40}), 5, "ein Start wurde versucht")

    def test_ohne_gegenprobe_jede_blockierte_art_ist_rc_5(self):
        self.assertEqual(U(0, 0, [], False, None, {40}), 0)
        self.assertEqual(U(0, 0, ["Text"], False, None, {40}), 5)

    def test_reihenfolge(self):
        self.assertEqual(U(4, 1, [], True, None, set()), 4, "frueher Fehler bleibt")
        self.assertEqual(U(0, 1, [], True, None, set()), 7, "Token vor allem anderen")
        self.assertEqual(U(0, 0, ["Text"], True, "abgebrochen", {40, 41}), 6)
        self.assertEqual(U(0, 0, ["Text"], True, "abgebrochen", set()), 8, "Positivkontrolle da, Raster nie gesehen")


if __name__ == "__main__":
    unittest.main()
