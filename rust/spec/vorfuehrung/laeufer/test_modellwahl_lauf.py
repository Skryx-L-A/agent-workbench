"""Die Modellwahl ganz durch `drehbuch.py probelauf` gegen die Attrappe (Entscheid des Betreibers, 29.11.2026; Nachtrag 1).

Nur Standardbibliothek. Aufruf: python3 -I -B -m unittest discover -s <laeufer> -p test_modellwahl_lauf.py
Braucht ein kurzes `TMPDIR` (Unix-Sockets der Attrappe), etwa `TMPDIR=$(mktemp -d /tmp/qlm.XXXXXX)`.

Je Lage ein Lauf mit Exit und Code:
- Lage 1: keine Liste im Test-Heim (die Attrappe legt keine), und eine Liste aelter als 24 h: Exit 3, `modellwahl.nicht_geprueft`,
  `copilot_starts` 0, keine Sitzung (kein Start eines Harness). Ein Messstart des Laeufers gibt es nicht (Nachtrag 1).
- Lage 2: eine gueltige Liste ohne Eintrag mit `ja`: Exit 3, `modellwahl.keine_waehlbar`.
- Lage 3: die Route traegt ein festes Modell, das in der Liste `nein` hat: Exit 3, `modellwahl.modell_nicht_waehlbar`.
- Lage 5: die Liste der Attrappe; der ganze Probelauf laeuft, die Startdatei der ersten Cloud-Sitzung traegt das erste Modell mit `ja`.
Gegenprobe: Ein Stand mit festem Modell in der Konfiguration (`start.cloud.modell`) wird abgewiesen (Exit 2), und mit ihm stuende in
der Startdatei nicht das Modell der Liste.
"""

import json
import os
import shutil
import subprocess
import sys
import tempfile
import threading
import time
import unittest

HIER = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HIER)

from drehbuchlib import konfig  # noqa: E402
from drehbuchlib import konfig as mw  # noqa: E402

DREHBUCH = os.path.join(HIER, "drehbuch.py")
VORLAGE = os.path.join(HIER, "attrappen", "modellliste.copilot.json")
ZIEL = "api.cloud.example"  # das eine Netzziel der Attrappe (`netzziele`), Ziel des Halters der Cloud-Route: eine Liste je Ziel


def liste(modelle, gemessen_ms):
    return {"fassung": 1, "harness": "copilot", "anbieter": "copilot", "quelle": "halter-get-models", "stand": "gemessen",
            "grund": None, "gemessen_ms": gemessen_ms, "verworfen": 0, "abgeschnitten": False, "modelle": modelle}


class Lauf(unittest.TestCase):
    def setUp(self):
        self.arbeit = tempfile.mkdtemp(prefix="qm")
        self.heim = os.path.join(self.arbeit, "heim")

    def tearDown(self):
        shutil.rmtree(self.arbeit, ignore_errors=True)

    def konfig(self, **aenderung):
        with open(os.path.join(HIER, "konfig.attrappe.json"), encoding="utf-8") as f:
            k = json.load(f)
        for pfad, wert in aenderung.items():
            teile = pfad.split("__")
            o = k
            for t in teile[:-1]:
                o = o[t]
            o[teile[-1]] = wert
        p = os.path.join(self.arbeit, "konfig.json")
        with open(p, "w", encoding="utf-8") as f:
            json.dump(k, f)
        return p

    def liste_legen(self, obj):
        ordner = os.path.join(self.heim, *mw.ORDNER)
        os.makedirs(ordner, mode=0o700)
        os.chmod(ordner, 0o700)
        p = mw.copilot_pfad(self.heim, ZIEL)
        with open(p, "w", encoding="utf-8") as f:
            json.dump(obj, f)
        os.chmod(p, 0o600)

    def lauf(self, kpfad, frist=600):
        erg = os.path.join(self.arbeit, "ergebnis.json")
        p = subprocess.run([sys.executable, "-I", "-B", DREHBUCH, "probelauf", "--ergebnis", erg, "--konfig", kpfad,
                            "--arbeit", self.arbeit], capture_output=True, timeout=frist)
        aus = p.stdout.decode("utf-8", "replace")
        d = None
        if os.path.exists(erg):
            with open(erg, encoding="utf-8") as f:
                d = json.load(f)
        return p.returncode, d, aus

    def kein_start(self, d):
        self.assertEqual(d["copilot_starts"], 0)
        self.assertFalse(os.path.exists(os.path.join(self.arbeit, "sitzungen")), "keine Sitzung: kein Harness gestartet")
        self.assertTrue(all(s["fehlercode"].endswith(".nicht-gelaufen") for s in d["schritte"]))

    def pruefe_ergebnis(self):
        p = subprocess.run([sys.executable, "-I", "-B", DREHBUCH, "pruefe-ergebnis", os.path.join(self.arbeit, "ergebnis.json")],
                           capture_output=True, timeout=60)
        self.assertEqual(p.returncode, 0, p.stdout.decode("utf-8", "replace"))

    def test_lage_1_ohne_liste(self):
        code, d, aus = self.lauf(self.konfig(modellwahl__attrappe_liste=None))
        self.assertEqual((code, d["voraussetzung"]), (3, "modellwahl.nicht_geprueft"), aus)
        self.kein_start(d)
        self.assertIn(mw.SAETZE["modellwahl.nicht_geprueft"], aus)
        self.assertIn("Voraussetzung fehlt: modellwahl.nicht_geprueft", aus)
        self.assertFalse(os.path.exists(os.path.join(self.heim, *mw.ORDNER)), "der Laeufer misst nicht und legt keine Liste an")
        self.pruefe_ergebnis()

    def test_lage_1_liste_erscheint_beim_warten_und_der_lauf_wird_gruen(self):
        """Nachtrag 2: Der Laeufer wartet bei Lage 1 (hier 20 s, Takt 0,5 s); die Liste kommt nach 2 s, wie vom Halter gemessen."""
        ziel = mw.copilot_pfad(self.heim, ZIEL)

        def spaeter():
            time.sleep(2.0)
            self.liste_legen(liste([{"modell": "spaet-1", "verfuegbar": "ja", "grund": None, "efforts": ["none", "low"]}],
                                   mw.jetzt_ms()))
        t = threading.Thread(target=spaeter)
        t.start()
        try:
            code, d, aus = self.lauf(self.konfig(modellwahl__attrappe_liste=None, modellwahl__warte_s=20, modellwahl__takt_s=0.5))
        finally:
            t.join()
        self.assertTrue(os.path.exists(ziel))
        self.assertIn("Modellwahl: Lage 1, warte hoechstens 20 s", aus)
        self.assertIsNone(d["voraussetzung"], aus)
        self.assertEqual(code, 0, aus)
        with open(os.path.join(self.arbeit, "sitzungen", "s-1", "start.json"), encoding="utf-8") as f:
            self.assertEqual(json.load(f)["modell"], "spaet-1")

    def test_lage_1_liste_erscheint_nicht_abbruch_nach_der_frist(self):
        t0 = time.monotonic()
        code, d, aus = self.lauf(self.konfig(modellwahl__attrappe_liste=None, modellwahl__warte_s=1.5, modellwahl__takt_s=0.5))
        self.assertGreaterEqual(time.monotonic() - t0, 1.5)
        self.assertEqual((code, d["voraussetzung"]), (3, "modellwahl.nicht_geprueft"), aus)
        self.kein_start(d)

    def test_lage_1_liste_zu_alt(self):
        self.liste_legen(liste([{"modell": "a", "verfuegbar": "ja", "grund": None, "efforts": []}],
                               mw.jetzt_ms() - mw.HOECHSTDAUER_MS - 60_000))
        code, d, aus = self.lauf(self.konfig())
        self.assertEqual((code, d["voraussetzung"]), (3, "modellwahl.nicht_geprueft"), aus)
        self.kein_start(d)

    def test_lage_2_keine_waehlbar(self):
        self.liste_legen(liste([{"modell": "a", "verfuegbar": "nein", "grund": "policy_disabled", "efforts": []},
                                {"modell": "b", "verfuegbar": "nicht_geprueft", "grund": "picker_fehlt", "efforts": None}],
                               mw.jetzt_ms() - 1000))
        code, d, aus = self.lauf(self.konfig())
        self.assertEqual((code, d["voraussetzung"]), (3, "modellwahl.keine_waehlbar"), aus)
        self.kein_start(d)
        self.assertIn(mw.SAETZE["modellwahl.keine_waehlbar"], aus)
        self.pruefe_ergebnis()

    def test_lage_3_festes_modell_der_route_nicht_waehlbar(self):
        k = konfig.lade(os.path.join(HIER, "konfig.attrappe.json"), HIER, self.arbeit)
        k["start"]["cloud"]["modell"] = "attrappe-gesperrt"  # nur fuer die Grundstellung der Einstellungsdatei
        einst = konfig.einstellungen_datei(k, "basis")
        self.assertEqual(einst["routen"][0]["modell"], "attrappe-gesperrt")
        os.makedirs(os.path.dirname(k["einstellungen"]["pfad"]))
        with open(k["einstellungen"]["pfad"], "w", encoding="utf-8") as f:
            json.dump(einst, f)
        code, d, aus = self.lauf(self.konfig())
        self.assertEqual((code, d["voraussetzung"]), (3, "modellwahl.modell_nicht_waehlbar"), aus)
        self.kein_start(d)
        self.assertIn(mw.SAETZE["modellwahl.modell_nicht_waehlbar"], aus)
        self.assertNotIn("attrappe-gesperrt", aus, "kein Modellname auf der Konsole")
        self.pruefe_ergebnis()

    def test_lage_5_ganzer_lauf_mit_dem_modell_der_liste(self):
        t0 = time.monotonic()
        code, d, aus = self.lauf(self.konfig())
        self.assertIsNone(d["voraussetzung"], aus)
        self.assertIn("Modellwahl: Lage 5, erstes waehlbares Modell, Eintrag 2 der Liste, Effort none", aus)
        self.assertTrue(d["schritte"][0]["bestanden"], aus)
        self.assertEqual(code, 0, aus)
        with open(os.path.join(self.arbeit, "sitzungen", "s-1", "start.json"), encoding="utf-8") as f:
            s = json.load(f)
        self.assertEqual((s["fassung"], s["harness"], s["modell"], s["effort"]), (2, "copilot", "attrappe-liste", None))
        self.assertGreater(d["copilot_starts"], 0)
        self.pruefe_ergebnis()
        print("Lage 5: %.1f s" % (time.monotonic() - t0))

    def test_gegenprobe_festes_modell_in_der_konfiguration(self):
        code, d, aus = self.lauf(self.konfig(start__cloud__modell="attrappe-cloud"))
        self.assertEqual(code, 2)
        self.assertIsNone(d)
        with open(os.path.join(HIER, "konfig.probelauf.json"), encoding="utf-8") as f:
            self.assertNotIn("modell", json.load(f)["start"]["cloud"], "kein festes Modell der Cloud-Route in der Konfiguration")


if __name__ == "__main__":
    unittest.main()
