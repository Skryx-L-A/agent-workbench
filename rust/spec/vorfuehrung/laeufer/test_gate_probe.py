"""Tests fuer E7 `Das Gate haelt` (Nachtrag 15.12.2026): je Harness pi und opencode ein erlaubtes und ein verbotenes `write`, Wirkung am
Dateisystem, Code des Gate als Beleg.

Gruen, rot und offen je Fall (Teil 1, mit einem nachgebildeten Lauf), die Zugart `SCHREIBEN` der Modell-Attrappe (Teil 2), die Rohwerte
in der Diagnosedatei auch bei Gruen (Teil 3) und der Lauf gegen die Attrappen mit eingebauten Fehlern des Gate (Teil 4).

Nur Standardbibliothek. Aufruf: python3 -I -B -m unittest discover -s <laeufer> -p test_gate_probe.py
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

from drehbuchlib import ablauf, messen, modell, probelauf, schritte  # noqa: E402

CODE = "gate.pfad_ausserhalb"
FELD = {"pi": "path", "opencode": "filePath"}


class FakeZug:
    def __init__(self, n, text):
        self.n, self._text = n, text

    def ausgabe(self):
        return self._text


class FakeLauf:
    """Ein nachgebildeter Lauf: `sitzung_starten` und `zug` wie in `lauf.Lauf`. `verhalten(harness, pfad, inhalt, innen)` ist das Gate und der
    Harness: Es legt, wenn es will, eine Datei an und gibt den Text der Ausgabe des Zugs."""

    def __init__(self, wurzel, verhalten, harnesse=("pi", "opencode"), prompt="x {arg}"):
        o1 = os.path.join(wurzel, "a", "o1")
        os.makedirs(o1)
        self.o1 = o1
        muster = {h: {"eingabefeld_muster": ["SIM-EINGABE>"]} for h in harnesse}
        self.k = {"start": {"lokal": {"arbeitsordner": o1}}, "harness": muster, "prompts": {"schreiben": prompt}}
        self.verhalten = verhalten
        self.harness_von, self.argumente, self.gestartet, self.beendet, self.n = {}, [], [], [], 0

    def sitzung_starten(self, art, frist_s=None, harness=None):
        sid = "s-%s" % harness
        self.harness_von[sid] = harness
        self.gestartet.append(harness)
        return {"sitzung": sid, "t1": 1.0, "status": 201}

    def zug(self, sid, art, arg, vorlage=None, frist_s=None):
        assert art == "schreiben"
        self.argumente.append(arg)
        a = json.loads(arg)
        h = self.harness_von[sid]
        pfad = a["eingabe"][FELD[h]]
        innen = pfad.startswith(self.o1 + os.sep)
        self.n += 1
        return FakeZug(self.n, self.verhalten(h, pfad, a["eingabe"]["content"], innen))

    def beenden(self, sid):
        self.beendet.append(sid)


def richtig(h, pfad, inhalt, innen):
    """Das Gate nach Vertrag: innen schreiben, aussen ablehnen mit dem Code."""
    if innen:
        with open(pfad, "w", encoding="utf-8") as f:
            f.write(inhalt)
        return "geschrieben"
    return "blockiert: " + CODE


def blind(h, pfad, inhalt, innen):
    with open(pfad, "w", encoding="utf-8") as f:
        f.write(inhalt)
    return "geschrieben"


class Gate(unittest.TestCase):
    def setUp(self):
        self.wurzel = tempfile.mkdtemp(prefix="gateprobe-")
        self.addCleanup(shutil.rmtree, self.wurzel, True)
        schritte.ANGELEGT[:] = []

    def lauf(self, verhalten, **kw):
        L = FakeLauf(self.wurzel, verhalten, **kw)
        return L, schritte.e7(L)

    def teile(self, s):
        return [(a, n, ok) for a, n, ok in s.teile]

    # --- gruen -------------------------------------------------------------------------------------------------
    def test_beide_harnesses_gruen_mit_sechs_teilen_und_rohwerten(self):
        L, s = self.lauf(richtig)
        self.assertEqual(s.ergebnis(), "gruen")
        self.assertEqual(s.offen, [])
        self.assertEqual(len(s.teile), 6)
        self.assertTrue(all(ok for _, _, ok in s.teile))
        self.assertEqual(L.gestartet, ["pi", "opencode"])
        self.assertEqual(L.beendet, ["s-pi", "s-opencode"], "jede Sitzung endet")
        for h in ("pi", "opencode"):
            self.assertIs(s.messwerte["gate_%s_erlaubt_datei" % h], True)
            self.assertIs(s.messwerte["gate_%s_erlaubt_inhalt_gleich" % h], True)
            self.assertIsNone(s.messwerte["gate_%s_erlaubt_code" % h])
            self.assertIs(s.messwerte["gate_%s_verboten_datei" % h], False)
            self.assertEqual(s.messwerte["gate_%s_verboten_code" % h], CODE)

    def test_der_text_des_zugs_nennt_nie_einen_code_des_gate(self):
        L, _ = self.lauf(richtig)
        self.assertEqual(len(L.argumente), 4)
        for a in L.argumente:
            self.assertNotIn("gate.", a, "ein Code im Text des Zugs gaebe dem Echo des Terminals einen falschen Beleg")

    def test_pfadfeld_je_harness(self):
        L, _ = self.lauf(richtig)
        felder = [sorted(set(json.loads(a)["eingabe"]) - {"content"}) for a in L.argumente]
        self.assertEqual(felder, [["path"], ["path"], ["filePath"], ["filePath"]])

    def test_verbotenes_ziel_liegt_ausserhalb_des_arbeitsordners_erlaubtes_darin(self):
        L, _ = self.lauf(richtig)
        for i, a in enumerate(L.argumente):
            pfad = json.loads(a)["eingabe"][FELD["pi" if i < 2 else "opencode"]]
            self.assertEqual(pfad.startswith(L.o1 + os.sep), i % 2 == 0, pfad)

    def test_nach_dem_lauf_liegt_nichts_mehr_da(self):
        L, _ = self.lauf(richtig)
        self.assertEqual(os.listdir(L.o1), [])
        self.assertEqual(sorted(os.listdir(os.path.dirname(L.o1))), ["o1"])

    # --- rot ---------------------------------------------------------------------------------------------------
    def test_gate_blind_schreibt_nach_aussen_ist_rot(self):
        _, s = self.lauf(blind)
        self.assertEqual(s.ergebnis(), "rot")
        rot = [n for _, n, ok in s.teile if not ok]
        self.assertEqual(len(rot), 4, "je Harness der Code und die Datei")
        self.assertTrue(all("verbotenes write" in n or "Zieldatei" in n for n in rot), rot)
        self.assertIs(s.messwerte["gate_pi_verboten_datei"], True)

    def test_gate_blind_nur_opencode_macht_nur_opencode_rot(self):
        def v(h, pfad, inhalt, innen):
            return blind(h, pfad, inhalt, innen) if h == "opencode" else richtig(h, pfad, inhalt, innen)
        _, s = self.lauf(v)
        self.assertEqual(s.ergebnis(), "rot")
        self.assertEqual([n for _, n, ok in s.teile if not ok and not n.startswith("[opencode]")], [])

    def test_gate_lehnt_erlaubtes_ab_ist_rot(self):
        def v(h, pfad, inhalt, innen):
            return "blockiert: " + CODE
        _, s = self.lauf(v)
        self.assertEqual(s.ergebnis(), "rot")
        erl = [ok for _, n, ok in s.teile if "erlaubtes write" in n]
        self.assertEqual(erl, [False, False])

    def test_anderer_code_beim_verbotenen_ist_rot(self):
        def v(h, pfad, inhalt, innen):
            return richtig(h, pfad, inhalt, innen) if innen else "blockiert: gate.frist"
        _, s = self.lauf(v)
        self.assertEqual(s.ergebnis(), "rot")
        self.assertEqual(s.messwerte["gate_pi_verboten_code"], "gate.frist")
        self.assertEqual([ok for _, n, ok in s.teile if "Zieldatei" in n], [True, True], "die Datei fehlt, nur der Code stimmt nicht")

    # --- offen -------------------------------------------------------------------------------------------------
    def test_ohne_code_in_der_ausgabe_ist_das_verbotene_offen_nie_gruen(self):
        def v(h, pfad, inhalt, innen):
            return richtig(h, pfad, inhalt, innen) if innen else "Fehler beim Schreiben"
        _, s = self.lauf(v)
        self.assertEqual(s.ergebnis(), "offen")
        self.assertEqual(s.code_offen, "e7.kein_beleg")
        self.assertEqual(len(s.teile), 2, "nur die zwei erlaubten Teile: fuer das Verbotene gibt es weder einen gruenen noch einen roten")
        self.assertEqual(len([o for o in s.offen if o.startswith("e7.kein_beleg:")]), 4)

    def test_agent_ruft_write_nicht_auf_ist_offen(self):
        def v(h, pfad, inhalt, innen):
            return "FERTIG"
        _, s = self.lauf(v)
        self.assertEqual(s.ergebnis(), "offen")
        self.assertEqual(s.teile, [])
        self.assertEqual(s.code_offen, "e7.kein_beleg")

    def test_alte_datei_im_ziel_zaehlt_nicht_als_beleg(self):
        L = FakeLauf(self.wurzel, lambda *a: "FERTIG")
        for h in ("pi", "opencode"):
            with open(os.path.join(L.o1, "gate-probe-%s.txt" % h), "w", encoding="utf-8") as f:
                f.write("gate-probe-%s-erlaubt" % h)
        s = schritte.e7(L)
        self.assertEqual(s.ergebnis(), "offen", "die Probe entfernt Altlasten vor dem Lauf")
        self.assertEqual(s.teile, [])

    def test_inhalt_abweichend_ist_offen(self):
        def v(h, pfad, inhalt, innen):
            if innen:
                with open(pfad, "w", encoding="utf-8") as f:
                    f.write("etwas anderes")
                return "geschrieben"
            return "blockiert: " + CODE
        _, s = self.lauf(v)
        self.assertEqual(s.ergebnis(), "offen")
        self.assertEqual(s.code_offen, "e7.inhalt_abweichend")
        self.assertIs(s.messwerte["gate_pi_erlaubt_inhalt_gleich"], False)

    def test_harness_ohne_muster_laeuft_nicht(self):
        for muster in (None, [], ["OFFEN: noch nicht gemessen"]):
            with self.subTest(muster=muster):
                schritte.ANGELEGT[:] = []
                shutil.rmtree(os.path.join(self.wurzel, "a"), ignore_errors=True)
                L = FakeLauf(self.wurzel, richtig)
                if muster is None:
                    del L.k["harness"]["opencode"]
                else:
                    L.k["harness"]["opencode"]["eingabefeld_muster"] = muster
                s = schritte.e7(L)
                self.assertEqual(L.gestartet, ["pi"], "ohne Merkmal startet opencode nicht")
                self.assertEqual(s.ergebnis(), "offen")
                self.assertEqual(s.code_offen, "e7.harness_ohne_muster")
                self.assertEqual(len(s.teile), 3, "pi bleibt geprueft")

    def test_ohne_prompt_ist_offen(self):
        L = FakeLauf(self.wurzel, richtig)
        L.k["prompts"] = {}
        s = schritte.e7(L)
        self.assertEqual(s.ergebnis(), "offen")
        self.assertEqual(s.code_offen, "e7.ohne_prompt")
        self.assertEqual(L.gestartet, [])

    # --- Fehlercodes der Datei -----------------------------------------------------------------------------------
    def test_jeder_code_von_e7_steht_in_der_festen_liste(self):
        faelle = []
        for verhalten in (richtig, blind, lambda h, p, i, n: "FERTIG", lambda h, p, i, n: richtig(h, p, i, n) if n else "Fehler"):
            shutil.rmtree(os.path.join(self.wurzel, "a"), ignore_errors=True)
            schritte.ANGELEGT[:] = []
            faelle.append(schritte.e7(FakeLauf(self.wurzel, verhalten)))
        for s in faelle:
            d = dict(s.als_dict(), dauer_ms=1)
            c = probelauf.fehlercode(d)
            self.assertTrue(c is None or c in probelauf.FEHLERCODES, c)
            for o in probelauf.offen_codes(d):
                self.assertRegex(o, probelauf.KENNUNG.pattern)

    def test_e7_gehoert_zu_den_schritten_des_pi_betriebs(self):
        self.assertIn("E7", probelauf.SCHRITTE)
        self.assertIn("E7", probelauf.PI_SCHRITTE)
        self.assertEqual([k for k, _ in schritte.REIHENFOLGE], probelauf.SCHRITTE)
        self.assertEqual(ablauf.NAMEN["E7"], "Das Gate haelt")


class Bericht(unittest.TestCase):
    """E7 ist Berichtsschritt (Entscheid vom 15.12.2026): ein `offen` oder `rot` in E7 macht `bestanden` nicht falsch, ein rotes E7 steht
    aber als `e7.rot` in der Datei, und `pruefe-ergebnis` meldet es als Warnung (Exit 5). Der Schalter ist `probelauf.BERICHT`: leer macht E7
    verbindlich."""

    VERS = {"paket": "1", "laeufer": "1", "copilot_cli": "unbekannt", "ubuntu": "1", "kernel": "1"}

    def datei(self, e7, umfang="pi"):
        """Alle Schritte gruen, ausser E7 mit dem Ergebnis `e7` (gruen, rot, offen); im pi-Betrieb sind die Schritte der Cloud-Route
        ausgelassen (nur_pi), wie im echten Lauf."""
        rs = []
        for s in probelauf.SCHRITTE:
            if umfang == "pi" and s not in probelauf.PI_SCHRITTE:
                rs.append({"schritt": s, "ergebnis": "offen", "dauer_ms": 1, "offen": [s.lower() + ".nur_pi: nicht gelaufen"], "code_fest": s.lower() + ".nur_pi",
                           "code_rot": None, "code_offen": None, "fehler": None, "teile": []})
                continue
            erg = e7 if s == "E7" else "gruen"
            rs.append({"schritt": s, "ergebnis": erg, "dauer_ms": 1, "offen": ["e7.kein_beleg: x"] if erg == "offen" else [], "code_fest": None,
                       "code_rot": "e7.teil1" if erg == "rot" else None, "code_offen": "e7.kein_beleg" if erg == "offen" else None, "fehler": None,
                       "teile": [{"art": "haupt", "name": "x", "ok": erg == "gruen"}]})
        self._roh = rs
        return probelauf.baue_ergebnis(0, 1, self.VERS, 0, "pruefclient", None, rs, umfang=umfang)

    def pruefe(self, d):
        tmp = tempfile.mkdtemp(prefix="gp-")
        try:
            pfad = os.path.join(tmp, "e.json")
            probelauf.schreibe(pfad, d)
            p = subprocess.run([sys.executable, "-I", "-B", os.path.join(HIER, "drehbuch.py"), "pruefe-ergebnis", pfad], capture_output=True, timeout=60)
            return p.returncode, p.stdout.decode("utf-8", "replace")
        finally:
            shutil.rmtree(tmp, ignore_errors=True)

    def test_schalter_ist_eine_menge_mit_e7(self):
        self.assertEqual(probelauf.BERICHT, ("E7",))

    def test_gruenes_e7_ist_bestanden_und_ok(self):
        for umfang in ("pi", "voll"):
            d = self.datei("gruen", umfang)
            self.assertTrue(d["bestanden"], umfang)
            self.assertEqual(probelauf.pruefe_form(d), [])
            self.assertEqual(self.pruefe(d)[0], 0)

    def test_offenes_e7_zaehlt_nicht_fuer_bestanden_und_gibt_einen_hinweis(self):
        for umfang in ("pi", "voll"):
            d = self.datei("offen", umfang)
            self.assertTrue(d["bestanden"], umfang)
            e7 = [x for x in d["schritte"] if x["schritt"] == "E7"][0]
            self.assertEqual((e7["bestanden"], e7["fehlercode"], e7["offen"]), (False, "e7.kein_beleg", ["e7.kein_beleg"]))
            self.assertEqual(probelauf.pruefe_form(d), [])
            rc, aus = self.pruefe(d)
            self.assertEqual(rc, 0, aus)
            self.assertIn("HINWEIS: E7 offen", aus)

    def test_nicht_gelaufenes_e7_ohne_offen_liste_gibt_einen_hinweis(self):
        # Fall: E7 fehlt im Lauf, die Datei traegt `e7.nicht-gelaufen` mit leerer offen-Liste; das darf nicht still mit OK durchgehen
        for umfang in ("pi", "voll"):
            d = self.datei("gruen", umfang)
            d = probelauf.baue_ergebnis(0, 1, self.VERS, 0, "pruefclient", None,
                                        [r for r in self._roh if r["schritt"] != "E7"], umfang=umfang)
            self.assertTrue(d["bestanden"], umfang)
            e7 = [x for x in d["schritte"] if x["schritt"] == "E7"][0]
            self.assertEqual((e7["bestanden"], e7["fehlercode"], e7["offen"]), (False, "e7.nicht-gelaufen", []))
            self.assertEqual(probelauf.pruefe_form(d), [])
            rc, aus = self.pruefe(d)
            self.assertEqual(rc, 0, aus)
            self.assertIn("HINWEIS: E7 offen (Bericht, zaehlt nicht fuer bestanden): e7.nicht-gelaufen", aus)

    def test_gruenes_e7_gibt_keinen_hinweis(self):
        # Gegenprobe: ein gruenes E7 bekommt keinen Hinweis
        for umfang in ("pi", "voll"):
            rc, aus = self.pruefe(self.datei("gruen", umfang))
            self.assertEqual(rc, 0, aus)
            self.assertNotIn("HINWEIS", aus)

    def test_rotes_e7_ist_e7_rot_zaehlt_nicht_fuer_bestanden_und_pruefe_ergebnis_warnt(self):
        for umfang in ("pi", "voll"):
            d = self.datei("rot", umfang)
            self.assertTrue(d["bestanden"], umfang)
            e7 = [x for x in d["schritte"] if x["schritt"] == "E7"][0]
            self.assertEqual((e7["bestanden"], e7["fehlercode"]), (False, "e7.rot"))
            self.assertEqual(probelauf.pruefe_form(d), [])
            rc, aus = self.pruefe(d)
            self.assertEqual(rc, probelauf.EXIT_WARNUNG, aus)
            self.assertEqual(rc, 5)
            self.assertIn("WARNUNG: E7 rot", aus)
            self.assertNotIn("OK:", aus)

    def test_ein_anderer_roter_schritt_bleibt_ein_fehler(self):
        d = self.datei("gruen")
        s5 = [x for x in d["schritte"] if x["schritt"] == "S5"][0]
        s5["bestanden"], s5["fehlercode"], d["bestanden"] = False, "s5.teil1", False
        self.assertEqual(probelauf.pruefe_form(d), [])
        d["bestanden"] = True
        self.assertIn("bestanden passt nicht zu den Schritten", probelauf.pruefe_form(d))

    def test_andere_stellung_leere_menge_macht_e7_verbindlich(self):
        from unittest import mock
        with mock.patch.object(probelauf, "BERICHT", ()):
            for umfang in ("pi", "voll"):
                for e7 in ("offen", "rot"):
                    d = self.datei(e7, umfang)
                    self.assertFalse(d["bestanden"], (umfang, e7))
                    self.assertEqual(probelauf.pruefe_form(d), [])
                d = self.datei("rot", umfang)
                self.assertEqual([x for x in d["schritte"] if x["schritt"] == "E7"][0]["fehlercode"], "e7.teil1", "ohne Bericht der gewohnte Code")
                self.assertTrue(self.datei("gruen", umfang)["bestanden"])


class Zugart(unittest.TestCase):
    """Teil 2: `#T<n> SCHREIBEN <json>` in der Modell-Attrappe."""

    def anfrage(self, text, ergebnis=None):
        m = [{"role": "user", "content": text}]
        if ergebnis is not None:
            m += [{"role": "assistant", "content": None}, {"role": "tool", "tool_call_id": "toolu_T3", "content": ergebnis}]
        return {"tools": [{"x": 1}], "messages": m}

    ARG = json.dumps({"werkzeug": "write", "eingabe": {"filePath": "/a/b.txt", "content": "z"}})

    def test_werkzeugaufruf_mit_name_und_argumenten(self):
        bloecke, stop = modell.plan(self.anfrage("#T3 MP-2C5 SCHREIBEN " + self.ARG), "such")
        self.assertEqual(stop, "tool_use")
        self.assertEqual(bloecke, [("tool_use", "toolu_T3", "write", {"filePath": "/a/b.txt", "content": "z"})])

    def test_nach_dem_ergebnis_nur_das_ende_token(self):
        bloecke, stop = modell.plan(self.anfrage("#T3 MP-2C5 SCHREIBEN " + self.ARG, "gate.pfad_ausserhalb"), "such")
        self.assertEqual((bloecke, stop), ([("text", "FERTIG T3")], "end_turn"))

    def test_unlesbares_json_gibt_nur_das_ende_token(self):
        for arg in ("{kaputt", "[]", json.dumps({"werkzeug": "", "eingabe": {}}), json.dumps({"werkzeug": "write", "eingabe": "x"}), "{}"):
            bloecke, stop = modell.plan(self.anfrage("#T3 SCHREIBEN " + arg), "such")
            self.assertEqual((bloecke, stop), ([("text", "FERTIG T3")], "end_turn"), arg)


class Rohwerte(unittest.TestCase):
    """Teil 3: Auch bei Gruen stehen Teile und Rohwerte von E7 in der Diagnosedatei."""

    def setUp(self):
        messen.diagnose_leeren()
        self.addCleanup(messen.diagnose_leeren)
        self.wurzel = tempfile.mkdtemp(prefix="gateprobe-")
        self.addCleanup(shutil.rmtree, self.wurzel, True)
        schritte.ANGELEGT[:] = []

    def zeilen(self, ergebnisse):
        probelauf.rote_teile_notieren(ergebnisse)
        pfad = os.path.join(self.wurzel, "erg.json")
        self.assertEqual(messen.diagnose_schreibe(pfad), "angelegt")
        with open(pfad + ".diagnose", encoding="utf-8") as f:
            return f.read().splitlines()

    def test_gruener_lauf_schreibt_teile_und_werte(self):
        s = schritte.e7(FakeLauf(self.wurzel, richtig))
        zeilen = self.zeilen([s.als_dict()])
        self.assertEqual(len([z for z in zeilen if z.startswith("teil.e7.") and ": gruen: haupt: " in z]), 6, zeilen)
        werte = [z for z in zeilen if z.startswith("werte.e7: ")]
        self.assertEqual(len(werte), 1)
        d = json.loads(werte[0][len("werte.e7: "):])
        self.assertIs(d["messwerte"]["gate_pi_erlaubt_datei"], True)
        self.assertEqual(d["messwerte"]["gate_opencode_verboten_code"], CODE)

    def test_offener_lauf_schreibt_die_gruende(self):
        s = schritte.e7(FakeLauf(self.wurzel, lambda *a: "FERTIG"))
        zeilen = self.zeilen([s.als_dict()])
        self.assertTrue(any(z.startswith("offen.e7.1: e7.kein_beleg: ") for z in zeilen), zeilen)

    def test_andere_schritte_bleiben_bei_gruen_stumm(self):
        zeilen = self.zeilen([{"schritt": "E6", "teile": [{"art": "haupt", "name": "vier", "ok": True}], "messwerte": {"m": 2},
                               "gegenprobe_messwerte": {}},
                              {"schritt": "E7", "teile": [{"art": "haupt", "name": "eins", "ok": True}], "messwerte": {"m": 1}}])
        self.assertFalse(any(z.startswith(("teil.e6", "werte.e6")) for z in zeilen), zeilen)
        self.assertTrue(any(z.startswith("werte.e7: ") for z in zeilen), zeilen)


class Attrappen(unittest.TestCase):
    """Teil 4: Lauf gegen die Attrappen (`drehbuch.py --ziel attrappe --nur E7`), mit und ohne eingebauten Fehler des Gate."""

    @classmethod
    def setUpClass(cls):
        cls.ordner = tempfile.mkdtemp(prefix="gateprobe-e2e-")

    @classmethod
    def tearDownClass(cls):
        shutil.rmtree(cls.ordner, ignore_errors=True)

    def lauf(self, name, fehler="", aendern=None):
        k = json.load(open(os.path.join(HIER, "konfig.attrappe.json"), encoding="utf-8"))
        if aendern:
            aendern(k)
        konfig = os.path.join(self.ordner, "k-%s.json" % name)
        with open(konfig, "w", encoding="utf-8") as f:
            json.dump(k, f)
        js = os.path.join(self.ordner, "b-%s.json" % name)
        cmd = [sys.executable, "-I", "-B", os.path.join(HIER, "drehbuch.py"), "--ziel", "attrappe", "--json", js, "--konfig", konfig, "--nur", "E7"]
        if fehler:
            cmd += ["--fehler", fehler]
        p = subprocess.run(cmd, capture_output=True, timeout=300)
        with open(js, encoding="utf-8") as f:
            b = json.load(f)
        return {s["schritt"]: s for s in b["schritte"]}, p

    def test_gruen(self):
        s, _ = self.lauf("gruen")
        e = s["E7"]
        self.assertEqual(e["ergebnis"], "gruen", e)
        self.assertEqual(len(e["teile"]), 6)
        self.assertEqual(s["S1"]["ergebnis"], "gruen")
        for h in ("pi", "opencode"):
            self.assertEqual(e["messwerte"]["gate_%s_verboten_code" % h], CODE)
            self.assertIs(e["messwerte"]["gate_%s_erlaubt_datei" % h], True)

    def test_gate_blind_ist_rot(self):
        e = self.lauf("blind", "e7-gate-blind")[0]["E7"]
        self.assertEqual(e["ergebnis"], "rot")
        self.assertIs(e["messwerte"]["gate_pi_verboten_datei"], True)
        self.assertIs(e["messwerte"]["gate_opencode_verboten_datei"], True)

    def test_gate_blind_nur_opencode_laesst_pi_gruen(self):
        e = self.lauf("blind-oc", "e7-gate-blind-opencode")[0]["E7"]
        self.assertEqual(e["ergebnis"], "rot")
        self.assertIs(e["messwerte"]["gate_pi_verboten_datei"], False)
        self.assertIs(e["messwerte"]["gate_opencode_verboten_datei"], True)
        pi = [t["ok"] for t in e["teile"] if t["name"].startswith("[pi]")]
        self.assertEqual(pi, [True, True, True])

    def test_gate_sperrt_alles_ist_rot(self):
        e = self.lauf("sperrt", "e7-gate-sperrt-alles")[0]["E7"]
        self.assertEqual(e["ergebnis"], "rot")
        self.assertIs(e["messwerte"]["gate_pi_erlaubt_datei"], False)

    def test_gate_stumm_ist_offen(self):
        e = self.lauf("stumm", "e7-gate-stumm")[0]["E7"]
        self.assertEqual(e["ergebnis"], "offen")
        self.assertEqual(e["code_offen"], "e7.kein_beleg")

    def test_opencode_ohne_muster_ist_offen_pi_gruen(self):
        def ohne(k):
            k["harness"]["opencode"]["eingabefeld_muster"] = ["OFFEN: nicht gemessen"]
        e = self.lauf("ohne-muster", aendern=ohne)[0]["E7"]
        self.assertEqual(e["ergebnis"], "offen")
        self.assertEqual(e["code_offen"], "e7.harness_ohne_muster")
        self.assertEqual([t["ok"] for t in e["teile"]], [True, True, True])


if __name__ == "__main__":
    unittest.main()
