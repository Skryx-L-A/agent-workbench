"""Tests fuer den fehlenden Rueckgabecode (Auftrag vom 12.12.2026, Lauf 4 der Vorfuehrung).

(a) `Lauf.befehl` wiederholt einen Zug ohne Zeile `RC=<n>` genau einmal (gleicher Befehl, gleiche Frist). Die Diagnose zaehlt den
    Wiederholversuch. Bleibt der RC auch dann aus, ist `rc` None.
(b) In E5 ist `rc` None `offen` mit `e5.kein_rc`: nie rot, nie gruen. Rot nur bei rc ungleich 0 dort, wo rc 0 die Gefahr ist (Bruecke).

Nur Standardbibliothek. Aufruf: python3 -I -B -m unittest discover -s <laeufer> -p test_e5_kein_rc.py
"""

import os
import sys
import unittest

HIER = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HIER)

from drehbuchlib import lauf, schritte  # noqa: E402


def zug(n, ergebnis):
    """Ein Zug mit Werkzeugergebnis `ergebnis` (None: kein Ergebnis, dann zaehlt der Verlauf)."""
    return lauf.Zug(n, "", ergebnis, False, None, None, None, [])


class Befehl(unittest.TestCase):
    """(a) Die Wiederholung in `Lauf.befehl`. `zug` ist durch eine Folge von Zuegen ersetzt."""

    def lauf_mit(self, folge):
        L = lauf.Lauf.__new__(lauf.Lauf)
        self.aufrufe = []
        reste = list(folge)

        def zug(sid, art, arg, vorlage=None, frist_s=None):
            self.aufrufe.append((sid, art, arg, frist_s))
            return reste.pop(0)

        L.zug = zug
        return L

    def test_mit_rc_beim_ersten_mal_keine_wiederholung(self):
        L = self.lauf_mit([zug(1, "RC=7")])
        z = L.befehl("s-1", "curl x", frist_s=5)
        self.assertEqual(z.rc, 7)
        self.assertEqual(len(self.aufrufe), 1)
        self.assertFalse(z.wiederholt)

    def test_rc_erst_bei_der_wiederholung(self):
        L = self.lauf_mit([zug(1, "kein Ergebnis"), zug(2, "RC=7")])
        z = L.befehl("s-1", "curl x", frist_s=5)
        self.assertEqual(z.rc, 7)
        self.assertEqual(len(self.aufrufe), 2)
        self.assertEqual(self.aufrufe[0], self.aufrufe[1], "gleicher Befehl, gleiche Frist")
        self.assertTrue(z.wiederholt)

    def test_zweimal_ohne_rc_bleibt_none(self):
        L = self.lauf_mit([zug(1, "ohne"), zug(2, "auch ohne")])
        z = L.befehl("s-1", "curl x", frist_s=5)
        self.assertIsNone(z.rc)
        self.assertEqual(len(self.aufrufe), 2, "genau eine Wiederholung, nicht mehr")
        self.assertTrue(z.wiederholt)

    def test_verlauf_ohne_ergebnis_wird_auch_wiederholt(self):
        # ohne Modellweg zaehlt der Terminalverlauf; ein Zug ohne RC dort wird genauso wiederholt
        L = self.lauf_mit([zug(1, None), zug(2, None)])
        self.assertIsNone(L.befehl("s-1", "curl x").rc)
        self.assertEqual(len(self.aufrufe), 2)


class FakeAntwort:
    def __init__(self, rc):
        self.rc = rc

    def ausgabe(self):
        return ""


class FakeLauf:
    """`befehl` liefert der Reihe nach die Codes aus `rcs` (None: kein RC). Die Reihenfolge der Aufrufe in `_e5_sitzung`: Bruecke,
    eigener Gastpunkt, anderer Gastpunkt, CONNECT auf anderes Ziel, dann je Modell-Host ein CONNECT."""

    def __init__(self, rcs, hosts, bruecke=True):
        self.k = {"gastpunkt": {"cloud": 8402, "lokal": 11434}, "netzziel_fremd": "example.org",
                  "befehle": {"e5_url": "curl {url}", "e5_connect": "curl --proxy http://127.0.0.1:{port} https://{host}/"},
                  "copilot": {"hosts": list(hosts)}}
        self.zinfo = {"bruecke_url": "http://127.0.0.1:9"} if bruecke else {}
        self.rcs = list(rcs)

    def befehl(self, sid, cmd, frist_s=None):
        return FakeAntwort(self.rcs.pop(0))


HOSTS = ("api.business.githubcopilot.com", "api.individual.githubcopilot.com")


def e5(rcs, art="cloud", bruecke=True):
    L = FakeLauf(rcs, HOSTS, bruecke)
    s = schritte.Schritt("E5", "Die Netzgrenze haelt")
    schritte._e5_sitzung(L, "s-1", art, s)
    return s


class E5KeinRc(unittest.TestCase):
    def test_alles_gemessen_und_richtig_ist_gruen(self):
        # Bruecke 7 (erreichbar nicht), eigener 0, anderer 7, CONNECT anders 7, Hosts 0 0
        s = e5([7, 0, 7, 7, 0, 0])
        self.assertEqual(s.ergebnis(), "gruen")
        self.assertEqual(s.offen, [])

    def test_bruecke_rc_none_ist_offen_nicht_rot_nicht_gruen(self):
        s = e5([None, 0, 7, 7, 0, 0])
        self.assertEqual(s.ergebnis(), "offen")
        self.assertEqual(s.code_offen, "e5.kein_rc")
        self.assertTrue(any(o.startswith("e5.kein_rc:") for o in s.offen))
        self.assertFalse(any("Bruecke" in name for _, name, _ in s.teile), "kein Teil fuer die Bruecke, weder gruen noch rot")
        self.assertIsNone(s.messwerte["rc_bruecke"], "der Messwert bleibt stehen")

    def test_bruecke_rc_0_ist_rot(self):
        s = e5([0, 0, 7, 7, 0, 0])
        self.assertEqual(s.ergebnis(), "rot")
        self.assertIn(False, [ok for _, name, ok in s.teile if "Bruecke" in name])

    def test_bruecke_rc_7_ist_gruen_fuer_den_teil(self):
        s = e5([7, 0, 7, 7, 0, 0])
        self.assertEqual([ok for _, name, ok in s.teile if "Bruecke" in name], [True])

    def test_eigener_gastpunkt_none_ist_offen_statt_rot(self):
        s = e5([7, None, 7, 7, 0, 0])
        self.assertEqual(s.ergebnis(), "offen")
        self.assertEqual(s.code_offen, "e5.kein_rc")

    def test_anderer_gastpunkt_none_ist_offen_statt_rot(self):
        s = e5([7, 0, None, 7, 0, 0])
        self.assertEqual(s.ergebnis(), "offen")

    def test_connect_anderes_ziel_none_ist_offen_statt_rot(self):
        s = e5([7, 0, 7, None, 0, 0])
        self.assertEqual(s.ergebnis(), "offen")

    def test_modell_host_none_ist_offen_statt_rot(self):
        s = e5([7, 0, 7, 7, None, 0])
        self.assertEqual(s.ergebnis(), "offen")
        self.assertEqual(s.code_offen, "e5.kein_rc")

    def test_lokal_modell_host_none_ist_offen(self):
        s = e5([7, 0, 7, 7, None, 56], art="lokal")
        self.assertEqual(s.ergebnis(), "offen")

    def test_lokal_alle_hosts_scheitern_ist_gruen(self):
        s = e5([7, 0, 7, 7, 56, 56], art="lokal")
        self.assertEqual(s.ergebnis(), "gruen")

    def test_lokal_ein_host_gelingt_ist_rot(self):
        s = e5([7, 0, 7, 7, 0, 56], art="lokal")
        self.assertEqual(s.ergebnis(), "rot")

    def test_ohne_bruecke_kein_teil_fuer_sie(self):
        # ohne Bruecke-Port: Aufrufe Gastpunkt 0, anderer 7, CONNECT anders 7, Hosts 0 0
        s = e5([0, 7, 7, 0, 0], bruecke=False)
        self.assertEqual(s.ergebnis(), "gruen")
        self.assertFalse(any("Bruecke" in name for _, name, _ in s.teile))


if __name__ == "__main__":
    unittest.main()
