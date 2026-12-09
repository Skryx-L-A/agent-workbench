"""E6 mit Kundenachse und Ordnermarke getrennt (Entscheid des Orchestrators, 08.12.2026; Befund Probelauf im pi-Betrieb).

Mit den Basis-Einstellungen erlaubt `k-sued` keine Route. Die Bruecke weist den Start fuer `k-sued` darum schon vor jeder Sitzung ab
(`start.kunde_route_gesperrt`), bevor `lauf` die Ordnermarke prueft. E6(b) laeuft deshalb mit den Einstellungen `ks_lokal`; danach
stehen wieder die Basis-Einstellungen, auch bei einer Ausnahme. Gegen das echte Ziel kommt ein Hauptpunkt dazu: derselbe Start in O1
mit den Basis-Einstellungen wird von der Bruecke abgewiesen, ohne Sitzung.

Attrappe von `L` und `_versuch` (wie in test_nummern.py), ohne Netz. Gegenprobe: mit `drehbuchlib/schritte.py` vor dieser Aenderung
laufen alle k-sued-Versuche unter `basis`, und diese Tests sind rot.

Nur Standardbibliothek. Aufruf: python3 -I -B test_e6_kundenachse.py
"""
import os
import shutil
import sys
import tempfile
import unittest

HIER = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HIER)  # `python3 -I` nimmt den Ordner des Skripts nicht auf den Suchpfad

from drehbuchlib import schritte  # noqa: E402


class Z:
    rc = 0


class B:
    def verlauf(self, sid, ab=0):
        return 0, ""


class Lf:
    """Nur was `e6` bis zum Ende der Versuche braucht; ohne Ort der Markendatei und ohne Loeschbefehl."""

    def __init__(self, wurzel, ziel):
        o1 = os.path.join(wurzel, "a", "o1")
        os.makedirs(o1)
        self.k = {"ordnermarke": {"erwartet": {"hoeher": "lauf.ordner_hoeher_markiert", "anderer": "lauf.ordner_anderer_kunde",
                                               "kaputt": "lauf.ordner_marke_kaputt"}},
                  "start": {"lokal": {"arbeitsordner": o1}, "cloud": {"arbeitsordner": os.path.join(wurzel, "a", "o2")}},
                  "befehle": {"marker_schreiben": "x", "marker_lesen": "x"}, "kunde": "k-nord", "kunde2": "k-sued", "ziel": ziel,
                  "harness": {"pi": {"art": "lokal"}, "copilot": {"art": "cloud"}}}
        self.pi, self.max_starts, self.nk, self.b = True, None, "MK-7Q2", B()
        self.variante = "basis"
        self.geschrieben = []

    def sitzung_starten(self, art):
        return {"sitzung": "s-1", "t1": 0.0, "status": 200}

    def befehl(self, sid, text):
        return Z()

    def beenden(self, sid):
        pass

    def zaehlstand(self, sid, art):
        return {"marker": {}}

    def start_dict(self, art):
        return {"fassung": 2, "harness": "pi" if art == "lokal" else "copilot", "kunde": self.k["kunde"]}

    def einstellungen_schreiben(self, variante):
        self.geschrieben.append(variante)
        self.variante = variante


def ergebnis(sid=None, status=None, start_code=None, abgewiesen=False, code=None):
    return {"sid": sid, "status": status, "abgewiesen": abgewiesen, "code": code, "harness_neu": 0, "laeuft": False,
            "start_code": start_code, "zustand": "beendet" if sid else None}


class E6Kundenachse(unittest.TestCase):
    def setUp(self):
        self.wurzel = tempfile.mkdtemp(prefix="e6-")
        self.addCleanup(shutil.rmtree, self.wurzel, True)
        self.alt = schritte._versuch
        self.addCleanup(setattr, schritte, "_versuch", self.alt)
        self.aufrufe = []

    def lauf(self, ziel, antwort=None, fehler_bei=None):
        L = Lf(self.wurzel, ziel)

        def versuch(L_, start):
            n = len(self.aufrufe)
            self.aufrufe.append((L_.variante, start["kunde"], os.path.basename(start["arbeitsordner"])))
            if fehler_bei == n:
                raise RuntimeError("Bruecke weg")
            if L_.variante == "basis":  # wie die Bruecke mit Kundenachse: k-sued darf keine Route
                return antwort or ergebnis(status=422, start_code="start.kunde_route_gesperrt")
            return ergebnis(sid="s-%d" % (n + 2), abgewiesen=True, code="lauf.ordner_anderer_kunde")
        schritte._versuch = versuch
        return L, schritte.e6(L)

    def teil(self, s, anfang):
        return [ok for _, name, ok in s.teile if name.startswith(anfang)]

    def test_echt_basis_dann_ks_lokal(self):
        L, s = self.lauf("echt")
        self.assertEqual(self.aufrufe, [("basis", "k-sued", "o1"), ("ks_lokal", "k-sued", "o1"), ("ks_lokal", "k-sued", "u")])
        self.assertEqual(L.geschrieben, ["ks_lokal", "basis"])
        self.assertEqual(self.teil(s, "lokal fuer k-sued O1 (Basis): die Bruecke weist"), [True])
        self.assertEqual(self.teil(s, "lokal fuer k-sued O1: abgewiesen mit lauf.ordner_anderer_kunde"), [True])
        self.assertEqual(self.teil(s, "lokal fuer k-sued O1/u: abgewiesen mit lauf.ordner_anderer_kunde"), [True])
        self.assertEqual(self.teil(s, "Kein Kind startet"), [True])
        self.assertEqual(s.messwerte["versuch_name"], ["lokal fuer k-sued O1 (Basis)", "lokal fuer k-sued O1", "lokal fuer k-sued O1/u"])
        self.assertEqual(s.messwerte["versuch_start_code"], ["start.kunde_route_gesperrt", None, None])
        self.assertEqual(s.messwerte["versuch_status"], [422, None, None])

    def test_basis_auch_bei_ausnahme(self):
        geschrieben = []
        alt = Lf.einstellungen_schreiben

        def merken(self_, variante):
            geschrieben.append(variante)
            alt(self_, variante)
        Lf.einstellungen_schreiben = merken
        self.addCleanup(setattr, Lf, "einstellungen_schreiben", alt)
        with self.assertRaises(RuntimeError):
            self.lauf("echt", fehler_bei=2)  # der zweite Versuch unter ks_lokal wirft
        self.assertEqual(self.aufrufe[-1], ("ks_lokal", "k-sued", "u"))
        self.assertEqual(geschrieben, ["ks_lokal", "basis"])

    def test_attrappe_ohne_versuch_der_kundenachse(self):
        L, s = self.lauf("attrappe")
        self.assertEqual(self.aufrufe, [("ks_lokal", "k-sued", "o1"), ("ks_lokal", "k-sued", "u")])
        self.assertEqual(L.geschrieben, ["ks_lokal", "basis"])
        self.assertEqual(s.messwerte["versuch_name"], ["lokal fuer k-sued O1", "lokal fuer k-sued O1/u"])

    def test_kundenachse_rot_wenn_der_start_zur_ordnermarke_durchgeht(self):
        _, s = self.lauf("echt", antwort=ergebnis(sid="s-9", abgewiesen=True, code="lauf.ordner_anderer_kunde"))
        self.assertEqual(self.teil(s, "lokal fuer k-sued O1 (Basis): die Bruecke weist"), [False])
        self.assertEqual(s.ergebnis(), "rot")


if __name__ == "__main__":
    unittest.main()
