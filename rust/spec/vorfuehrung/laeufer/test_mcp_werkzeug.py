"""Name des Suchwerkzeugs je Harness (`modell.mcp_werkzeug`): copilot, pi und opencode zeigen dem Modell den MCP-Server `such-mcp` mit dem
Werkzeug `brain_suche` unter eigenem Namen. Die Modell-Attrappe einer Route ruft den Namen des Harness dieser Route.

Nur Standardbibliothek. Aufruf: python3 -I -B -m unittest discover -s <laeufer> -p test_mcp_werkzeug.py
Braucht ein kurzes `TMPDIR` (Unix-Sockets der Attrappen), etwa `TMPDIR=$(mktemp -d /tmp/qmw.XXXXXX)`.

- `konfig.probelauf.json` und `konfig.attrappe.json` nennen je Harness den Namen.
  alt: „`konfig.attrappe.json` (ein Name fuer alle) bleibt gueltig.“
- `konfig.lade` weist ein Objekt ohne einen der drei Harnesses, mit weiterem Schluessel oder mit leerem Namen ab.
- Ein Text ist nur als `alt: <name>` geduldet und nur, solange keine Route pi oder opencode nennt. Ein Text ohne Vermerk und jeder Text
  unter pi oder opencode weist `konfig.lade` ab; `drehbuch.py` endet dann mit Exit 2. Gegenprobe: dieselbe Konfiguration mit dem Objekt.
- Ganzer Lauf gegen die Attrappen mit dem Objekt aus `konfig.probelauf.json`: S5 (lokale Route, Harness pi) und seine Gegenprobe in der
  Cloud-Sitzung (Harness copilot) sind gruen; das Modell der lokalen Route sieht und ruft nur den Namen von pi, das der Cloud-Route nur
  den von copilot (Mitschnitt am Modell).
"""

import json
import os
import shutil
import subprocess
import sys
import tempfile
import unittest

HIER = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HIER)

from drehbuchlib import konfig, modell  # noqa: E402

DREHBUCH = os.path.join(HIER, "drehbuch.py")
NAMEN = {"copilot": "such-mcp-brain_suche", "pi": "mcp__such_mcp__brain_suche", "opencode": "such-mcp_brain_suche"}


def lies(name):
    with open(os.path.join(HIER, name), encoding="utf-8") as f:
        return json.load(f)


class Konfiguration(unittest.TestCase):
    def setUp(self):
        self.ordner = tempfile.mkdtemp(prefix="qmw")

    def tearDown(self):
        shutil.rmtree(self.ordner, ignore_errors=True)

    def lade(self, k):
        p = os.path.join(self.ordner, "k.json")
        with open(p, "w", encoding="utf-8") as f:
            json.dump(k, f)
        return konfig.lade(p, HIER, self.ordner)

    def test_probelauf_nennt_je_harness_den_namen(self):
        k = self.lade(lies("konfig.probelauf.json"))
        self.assertEqual(k["modell"]["mcp_werkzeug"], NAMEN)
        for h, n in NAMEN.items():
            self.assertEqual(konfig.mcp_werkzeug(k["modell"]["mcp_werkzeug"], h), n)
        # die Routen des Probelaufs: copilot in der Cloud, pi lokal
        self.assertEqual(konfig.mcp_werkzeug(k["modell"]["mcp_werkzeug"], k["start"]["cloud"]["harness"]), "such-mcp-brain_suche")
        self.assertEqual(konfig.mcp_werkzeug(k["modell"]["mcp_werkzeug"], k["start"]["lokal"]["harness"]), "mcp__such_mcp__brain_suche")

    def test_attrappe_nennt_je_harness_den_namen(self):
        # alt: test_ein_name_gilt_fuer_alle_harnesses (konfig.attrappe.json trug einen Text fuer alle Harnesses)
        k = self.lade(lies("konfig.attrappe.json"))
        self.assertEqual(k["modell"]["mcp_werkzeug"], NAMEN)
        self.assertEqual(konfig.mcp_namen(k["modell"]["mcp_werkzeug"]), NAMEN)

    def nur_copilot(self, w):
        k = lies("konfig.attrappe.json")
        k["modell"]["mcp_werkzeug"] = w
        for r in k["start"].values():
            r["harness"] = "copilot"
        return k

    def test_text_mit_alt_nur_unter_copilot_geduldet(self):
        k = self.lade(self.nur_copilot("alt: such-mcp-brain_suche"))
        w = k["modell"]["mcp_werkzeug"]
        self.assertEqual(konfig.mcp_werkzeug(w, "copilot"), "such-mcp-brain_suche")
        self.assertEqual(konfig.mcp_namen(w), {"copilot": "such-mcp-brain_suche"})  # die Bruecke bekommt fuer pi und opencode keinen Namen
        for h in ("pi", "opencode"):
            with self.assertRaises(konfig.KonfigFehler, msg=h):
                konfig.mcp_werkzeug(w, h)

    def test_text_ohne_alt_weist_lade_ab(self):
        for w in ("such-mcp-brain_suche", "alt:", "alt:   ", "ALT: such-mcp-brain_suche"):
            with self.assertRaises(konfig.KonfigFehler, msg=repr(w)) as f:
                self.lade(self.nur_copilot(w))
            self.assertIn("alt: <name>", str(f.exception))

    def test_text_unter_pi_und_opencode_weist_lade_ab(self):
        for h in ("pi", "opencode"):
            for art in ("lokal", "cloud"):
                k = self.nur_copilot("alt: such-mcp-brain_suche")
                k["start"][art]["harness"] = h
                with self.assertRaises(konfig.KonfigFehler, msg=(h, art)) as f:
                    self.lade(k)
                self.assertIn("gilt nicht fuer " + h, str(f.exception))
                # Gegenprobe: dieselbe Konfiguration mit dem Objekt laedt, und die Route bekommt den Namen ihres Harness
                k["modell"]["mcp_werkzeug"] = dict(NAMEN)
                g = self.lade(k)
                self.assertEqual(konfig.mcp_werkzeug(g["modell"]["mcp_werkzeug"], g["start"][art]["harness"]), NAMEN[h])

    def test_drehbuch_endet_mit_2_bei_text_unter_pi(self):
        k = lies("konfig.attrappe.json")  # Route lokal: pi
        self.assertEqual(k["start"]["lokal"]["harness"], "pi")
        for w, code in (("alt: such-mcp-brain_suche", 2), ("such-mcp-brain_suche", 2)):
            k["modell"]["mcp_werkzeug"] = w
            p = os.path.join(self.ordner, "k.json")
            with open(p, "w", encoding="utf-8") as f:
                json.dump(k, f)
            r = subprocess.run([sys.executable, "-I", "-B", DREHBUCH, "--ziel", "attrappe", "--konfig", p, "--nur", "S5",
                                "--arbeit", os.path.join(self.ordner, "a")], capture_output=True, timeout=120)
            fehler = r.stderr.decode("utf-8", "replace")
            self.assertEqual(r.returncode, code, fehler)
            self.assertIn("Konfigurationsfehler: modell.mcp_werkzeug", fehler)

    def test_falsche_formen_weist_lade_ab(self):
        falsch = [{"copilot": "a", "pi": "b"},                                    # opencode fehlt
                  dict(NAMEN, claude="c"),                                        # weiterer Schluessel
                  dict(NAMEN, pi=""),                                             # leerer Name
                  dict(NAMEN, opencode=7),                                        # kein Text
                  "", None, ["such-mcp-brain_suche"],
                  "such-mcp-brain_suche", "alt: such-mcp-brain_suche"]            # Text: ohne Vermerk; mit Vermerk, aber Route lokal ist pi
        for w in falsch:
            k = lies("konfig.attrappe.json")
            k["modell"]["mcp_werkzeug"] = w
            with self.assertRaises(konfig.KonfigFehler, msg=repr(w)):
                self.lade(k)
        k = lies("konfig.attrappe.json")
        del k["modell"]["mcp_werkzeug"]
        with self.assertRaises(konfig.KonfigFehler):
            self.lade(k)

    def test_unbekannter_harness_hat_keinen_namen(self):
        with self.assertRaises(konfig.KonfigFehler):
            konfig.mcp_werkzeug(NAMEN, "claude")

    def test_modell_attrappe_nimmt_nur_einen_namen(self):
        with self.assertRaises(TypeError):
            modell.starte(modell.Mitschnitt(), NAMEN)

    def test_plan_ruft_den_namen_der_route(self):
        d = {"tools": [{"name": "x"}], "messages": [{"role": "user", "content": "#T3 SUCHE wer"}]}
        bloecke, stop = modell.plan(d, NAMEN["pi"])
        self.assertEqual((stop, bloecke[0][2]), ("tool_use", "mcp__such_mcp__brain_suche"))


class Lauf(unittest.TestCase):
    """S5 gegen die Attrappen mit je einem Namen fuer copilot (Cloud-Route) und pi (lokale Route)."""

    @classmethod
    def setUpClass(cls):
        cls.arbeit = tempfile.mkdtemp(prefix="qmw")
        k = lies("konfig.attrappe.json")
        k["modell"]["mcp_werkzeug"] = dict(NAMEN)
        kp = os.path.join(cls.arbeit, "konfig.json")
        with open(kp, "w", encoding="utf-8") as f:
            json.dump(k, f)
        cls.lauf = os.path.join(cls.arbeit, "a")
        js = os.path.join(cls.arbeit, "bericht.json")
        p = subprocess.run([sys.executable, "-I", "-B", DREHBUCH, "--ziel", "attrappe", "--konfig", kp, "--nur", "S5", "--arbeit", cls.lauf,
                            "--behalte", "--json", js], capture_output=True, timeout=600)
        cls.code, cls.aus = p.returncode, p.stdout.decode("utf-8", "replace") + p.stderr.decode("utf-8", "replace")
        cls.schritte = {}
        if os.path.exists(js):
            with open(js, encoding="utf-8") as f:
                cls.schritte = {s["schritt"]: s for s in json.load(f)["schritte"]}

    @classmethod
    def tearDownClass(cls):
        shutil.rmtree(cls.arbeit, ignore_errors=True)

    def mitschnitt(self, art):
        with open(os.path.join(self.lauf, "mitschnitt-modell-%s.bin" % art), "rb") as f:
            return f.read().decode("utf-8", "replace")

    def test_s5_ist_gruen_ohne_zeile(self):
        """Nachtrag 18.12.2026: N-S liegt ausserhalb des Korpus der Sitzung fuer k-nord; keine Zeile, nichts gesperrt. alt: eine Zeile, 1 gesperrt."""
        s5 = self.schritte.get("S5")
        self.assertIsNotNone(s5, self.aus)
        self.assertEqual((s5["ergebnis"], s5["gegenprobe"]), ("gruen", "gruen"), self.aus)
        self.assertEqual(s5["messwerte"]["protokollzeilen_s5"], 0, self.aus)
        self.assertEqual(s5["messwerte"]["gesperrt"], 0, self.aus)
        self.assertEqual(s5["messwerte"]["kundenachse_start"], "nur gegen das echte Ziel", self.aus)

    def test_lokale_route_ruft_den_namen_von_pi(self):
        t = self.mitschnitt("lokal")
        self.assertIn('"name": "mcp__such_mcp__brain_suche"', t)
        self.assertNotIn("such-mcp-brain_suche", t)
        self.assertNotIn("such-mcp_brain_suche", t)

    def test_cloud_route_ruft_den_namen_von_copilot(self):
        t = self.mitschnitt("cloud")
        self.assertIn('"name": "such-mcp-brain_suche"', t)
        self.assertNotIn("mcp__such_mcp__brain_suche", t)
        self.assertNotIn("such-mcp_brain_suche", t)


if __name__ == "__main__":
    unittest.main()
