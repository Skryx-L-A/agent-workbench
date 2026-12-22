"""Der pi-Betrieb des Probelaufs (`drehbuch.py probelauf --pi`): nur die lokale Route mit Harness pi und festem Modell, ohne Konto, Halter,
Liste der Modelle, Gateway der Firma und Schluessel des Gateways.

Nur Standardbibliothek. Aufruf: python3 -I -B -m unittest discover -s <laeufer> -p test_pi_betrieb.py
Braucht ein kurzes `TMPDIR` (Unix-Sockets der Attrappen), etwa `TMPDIR=$(mktemp -d /tmp/qpi.XXXXXX)`.

- Ganzer Lauf gegen die Attrappen (die Modell-Attrappe der lokalen Route in `drehbuchlib/modell.py`: OpenAI-Form, `GET .../models` und
  `POST .../chat/completions`, nur `127.0.0.1`, eigener Port): Exit 0, Ergebnisdatei mit `umfang` `pi`, jede Sitzung hat Harness pi,
  Route lokal und das feste Modell; kein Copilot-Start, keine Liste des Halters im Heim.
- Ohne Route in der Einstellungsdatei und mit einer Route, die nicht antwortet: Exit 3, `gateway.nicht-erreichbar`, fester Satz auf der
  Konsole, Ergebnisdatei mit dem Code, kein Schritt gelaufen.
- `ablauf.pruefe_route_lokal` gegen einen kleinen eigenen Server: antwortet mit Liste, mit 401, mit 404, ohne das Modell, auf einem
  geschlossenen Port, mit einem Ziel ausserhalb des eigenen Rechners.
- Form der Datei (`pruefe_form`) im pi-Betrieb, `voraussetzungen` ohne Anmeldung und ohne Schluessel.
"""

import copy
import glob
import http.server
import json
import os
import shutil
import socket
import subprocess
import sys
import tempfile
import threading
import unittest

HIER = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HIER)

from drehbuchlib import ablauf, konfig, probelauf  # noqa: E402

DREHBUCH = os.path.join(HIER, "drehbuch.py")
MODELL = "qwen3:8b"  # `start.lokal.modell` der Konfiguration
SATZ_ROUTE = ablauf.SATZ_ROUTE_LOKAL


def freier_port():
    s = socket.socket()
    s.bind(("127.0.0.1", 0))
    p = s.getsockname()[1]
    s.close()
    return p


class Route:
    """Kleiner Server der lokalen Route: `GET /v1/models` mit `status` und, bei 200, den Namen `modelle` (OpenAI-Form)."""

    def __init__(self, status=200, modelle=(MODELL,)):
        status_, modelle_ = status, list(modelle)

        class H(http.server.BaseHTTPRequestHandler):
            def log_message(self, *a):
                pass

            def do_GET(self):
                body = json.dumps({"object": "list", "data": [{"id": m, "object": "model"} for m in modelle_]}).encode() if status_ == 200 else b"{}"
                self.send_response(status_ if self.path.split("?")[0].endswith("/models") else 404)
                self.send_header("Content-Type", "application/json")
                self.send_header("Content-Length", str(len(body)))
                self.end_headers()
                self.wfile.write(body)
        self.srv = http.server.ThreadingHTTPServer(("127.0.0.1", 0), H)
        self.port = self.srv.server_address[1]
        self.t = threading.Thread(target=self.srv.serve_forever, daemon=True)
        self.t.start()

    def ziel(self):
        return "http://127.0.0.1:%d/v1" % self.port

    def beenden(self):
        self.srv.shutdown()
        self.srv.server_close()
        self.t.join(5)


def einstellungen(routen):
    return {"fassung": 1, "klassen": ["public", "internal", "confidential", "customer"], "vorgabestufe": "customer", "routen": routen,
            "kunden": [{"schluessel": "k-nord", "erlaubt": ["lokal"], "verboten": []}, {"schluessel": "k-sued", "erlaubt": [], "verboten": []}],
            "kundendaten_an_cloud": {"vorgabe": "nie", "freigaben": []}}


def route_lokal(**felder):
    return dict({"schluessel": "lokal", "art": "lokal", "klasse": "customer"}, **felder)


class RouteLokal(unittest.TestCase):
    """`ablauf.pruefe_route_lokal` allein, mit einer Einstellungsdatei in einem eigenen Ordner."""

    def setUp(self):
        self.ordner = tempfile.mkdtemp(prefix="qpr")
        self.pfad = os.path.join(self.ordner, "einstellungen.json")
        self.k = {"einstellungen": {"pfad": self.pfad}, "routen": {"cloud": "copilot", "lokal": "lokal"}}

    def tearDown(self):
        shutil.rmtree(self.ordner, ignore_errors=True)

    def route(self, *routen):
        with open(self.pfad, "w", encoding="utf-8") as f:
            json.dump(einstellungen(list(routen)), f)

    def pruefe(self):
        return ablauf.pruefe_route_lokal(self.k, frist_s=3.0)

    def test_route_antwortet_mit_dem_festen_modell(self):
        r = Route()
        try:
            self.route(route_lokal(ziel=r.ziel(), modell=MODELL))
            self.assertEqual(self.pruefe(), (None, None))
        finally:
            r.beenden()

    def test_route_mit_schluessel_gilt_als_erreichbar(self):
        r = Route(status=401)
        try:
            self.route(route_lokal(ziel=r.ziel(), modell=MODELL))
            self.assertEqual(self.pruefe(), (None, None))
        finally:
            r.beenden()

    def test_start_und_muster_nehmen_das_modell_der_route(self):
        # die Konfiguration des Pakets nennt qwen3:8b, die Route traegt ein anderes festes Modell: pi startet mit dem der Route, und das
        # Merkmal des Eingabefelds (Fusszeile mit dem Modellnamen) sucht dieses
        self.k["start"] = {"lokal": {"harness": "pi", "modell": MODELL}}
        self.k["harness"] = {"pi": {"art": "lokal", "eingabefeld_muster": ["%/.*" + MODELL]}}
        r = Route(modelle=("qwen4", MODELL))
        try:
            self.route(route_lokal(ziel=r.ziel(), modell="qwen4"))
            self.assertEqual(self.pruefe(), (None, None))
        finally:
            r.beenden()
        self.assertEqual(self.k["start"]["lokal"]["modell"], "qwen4")
        self.assertEqual(self.k["harness"]["pi"]["eingabefeld_muster"], ["%/.*qwen4"])

    def test_gleiches_modell_laesst_start_und_muster_stehen(self):
        self.k["start"] = {"lokal": {"harness": "pi", "modell": MODELL}}
        self.k["harness"] = {"pi": {"art": "lokal", "eingabefeld_muster": ["%/.*" + MODELL]}}
        vorher = copy.deepcopy(self.k)
        r = Route()
        try:
            self.route(route_lokal(ziel=r.ziel(), modell=MODELL))
            self.assertEqual(self.pruefe(), (None, None))
        finally:
            r.beenden()
        self.assertEqual(self.k, vorher)

    def test_gesperrtes_modell_aendert_den_start_nicht(self):
        self.k["start"] = {"lokal": {"harness": "pi", "modell": MODELL}}
        r = Route(modelle=("anderes-modell",))
        try:
            self.route(route_lokal(ziel=r.ziel(), modell="qwen4"))
            self.assertEqual(self.pruefe(), ("gateway.modell-gesperrt", None))
        finally:
            r.beenden()
        self.assertEqual(self.k["start"]["lokal"]["modell"], MODELL)

    def test_modell_fehlt_in_der_liste(self):
        r = Route(modelle=("anderes-modell",))
        try:
            self.route(route_lokal(ziel=r.ziel(), modell=MODELL))
            self.assertEqual(self.pruefe(), ("gateway.modell-gesperrt", None))
        finally:
            r.beenden()

    def test_route_antwortet_mit_404(self):
        r = Route(status=404)
        try:
            self.route(route_lokal(ziel=r.ziel(), modell=MODELL))
            self.assertEqual(self.pruefe(), ("gateway.nicht-erreichbar", "keine_antwort"))
        finally:
            r.beenden()

    def test_geschlossener_port(self):
        self.route(route_lokal(ziel="http://127.0.0.1:%d/v1" % freier_port(), modell=MODELL))
        self.assertEqual(self.pruefe(), ("gateway.nicht-erreichbar", "keine_antwort"))

    def test_ohne_route_ohne_ziel_ohne_modell_ohne_datei(self):
        self.route({"schluessel": "copilot", "art": "cloud", "klasse": "internal"})
        self.assertEqual(self.pruefe(), ("gateway.nicht-erreichbar", "einstellungen"), "keine Route lokal")
        self.route(route_lokal(modell=MODELL))
        self.assertEqual(self.pruefe(), ("gateway.nicht-erreichbar", "einstellungen"), "kein Ziel")
        self.route(route_lokal(ziel="http://127.0.0.1:%d/v1" % freier_port()))
        self.assertEqual(self.pruefe(), ("gateway.nicht-erreichbar", "einstellungen"), "kein festes Modell")
        os.remove(self.pfad)
        self.assertEqual(self.pruefe(), ("gateway.nicht-erreichbar", "einstellungen"), "keine Datei")

    def test_ziel_ausserhalb_des_eigenen_rechners_wird_nie_gefragt(self):
        for ziel in ("http://192.0.2.1:11434/v1", "http://beispiel.test:11434/v1", "https://127.0.0.1:11434/v1", "http://127.0.0.1/v1",
                     "ftp://127.0.0.1:21/v1", "kaputt"):
            self.route(route_lokal(ziel=ziel, modell=MODELL))
            self.assertEqual(self.pruefe(), ("gateway.nicht-erreichbar", "ziel_nicht_lokal"), ziel)

    def test_fester_satz_ohne_ziel_und_modell(self):
        """Die Konsole nennt bei jedem Fehler einen festen Satz, nie das Ziel oder den Namen des Modells."""
        import contextlib
        import io
        r = Route(modelle=("anderes-modell",))
        try:
            self.route(route_lokal(ziel=r.ziel(), modell=MODELL))
            puffer = io.StringIO()
            with contextlib.redirect_stdout(puffer):
                self.assertEqual(self.pruefe()[0], "gateway.modell-gesperrt")
            aus = puffer.getvalue()
            self.assertIn(ablauf.SATZ_MODELL_LOKAL, aus)
            for verboten in (r.ziel(), str(r.port), MODELL, "anderes-modell"):
                self.assertNotIn(verboten, aus)
        finally:
            r.beenden()


class Form(unittest.TestCase):
    """`probelauf.pruefe_form` und `baue_ergebnis` im pi-Betrieb."""

    VERS = {"paket": "1", "laeufer": "1", "copilot_cli": "unbekannt", "ubuntu": "1", "kernel": "1"}

    LAUFEN = probelauf.PI_SCHRITTE  # die Schritte, die im pi-Betrieb laufen und zaehlen (S5, E4-lokal, E5, E6, E7)

    def datei(self, bestanden=True, voraus=None, roh=None):
        def code(s):
            if s in self.LAUFEN:
                return None if bestanden else s.lower() + ".teil1"
            return s.lower() + ".nur_pi"
        schritte = [{"schritt": s, "bestanden": s in self.LAUFEN and bestanden, "dauer_ms": 1, "offen": [], "fehlercode": code(s)}
                    for s in probelauf.SCHRITTE]
        for x in schritte:
            if x["schritt"] not in self.LAUFEN:
                x["offen"] = [x["fehlercode"]]
        rs = roh if roh is not None else [{"schritt": x["schritt"], "ergebnis": "gruen" if x["bestanden"] else "rot", "dauer_ms": 1, "offen": [],
                                           "code_fest": x["fehlercode"] if x["schritt"] not in self.LAUFEN else None,
                                           "code_rot": x["fehlercode"] if x["schritt"] in self.LAUFEN else None,
                                           "code_offen": None, "fehler": None, "teile": [{"art": "haupt", "name": "x", "ok": x["bestanden"]}]}
                                          for x in schritte]
        for r in rs:
            if r["schritt"] not in self.LAUFEN:
                r["offen"], r["ergebnis"], r["teile"] = [r["code_fest"] + ": nicht gelaufen"], "offen", []
        d = probelauf.baue_ergebnis(0, 1, self.VERS, 0, "pruefclient", voraus, rs, umfang="pi")
        return d

    def test_gruener_lauf_ist_bestanden_mit_kennzeichnung(self):
        d = self.datei()
        self.assertEqual((d["umfang"], d["kennzeichnung"], d["bestanden"]), ("pi", "Pi-Betrieb", True))
        self.assertEqual(probelauf.pruefe_form(d), [])
        for x in d["schritte"]:
            if x["schritt"] not in probelauf.PI_SCHRITTE:
                self.assertEqual((x["bestanden"], x["fehlercode"], x["offen"]), (False, x["schritt"].lower() + ".nur_pi", [x["schritt"].lower() + ".nur_pi"]))

    def test_s5_laeuft_und_zaehlt(self):
        """S5 laeuft im pi-Betrieb mit und zaehlt fuer `bestanden` (08.12.2026, pi hat die Suche ueber lauf). alt: „S5 steht im
        pi-Betrieb mit `s5.pi_ohne_suche` offen; der Lauf ist trotzdem bestanden.“ Der alte Code ist jetzt ein Formfehler."""
        self.assertFalse(hasattr(probelauf, "PI_OFFEN"))
        self.assertIn("S5", probelauf.PI_SCHRITTE)
        d = self.datei()
        s5 = [x for x in d["schritte"] if x["schritt"] == "S5"][0]
        self.assertEqual((s5["bestanden"], s5["fehlercode"], s5["offen"], d["bestanden"]), (True, None, [], True))
        self.assertEqual(probelauf.pruefe_form(d), [])
        # ein rotes S5 macht den Lauf nicht bestanden
        s5["bestanden"], s5["fehlercode"], d["bestanden"] = False, "s5.teil3", False
        self.assertEqual(probelauf.pruefe_form(d), [])
        d["bestanden"] = True
        self.assertIn("bestanden passt nicht zu den Schritten", probelauf.pruefe_form(d))
        # der alte Code fuer S5 ist kein Fehlercode mehr
        d["bestanden"] = False
        s5["fehlercode"], s5["offen"] = "s5.pi_ohne_suche", ["s5.pi_ohne_suche"]
        self.assertIn("S5.fehlercode", probelauf.pruefe_form(d))

    def test_ein_roter_schritt_der_lokalen_route_ist_nicht_bestanden(self):
        d = self.datei(bestanden=False)
        self.assertFalse(d["bestanden"])
        self.assertEqual(probelauf.pruefe_form(d), [])

    def test_form_lehnt_falsche_angaben_ab(self):
        d = self.datei()
        d["bestanden"] = False
        self.assertIn("bestanden passt nicht zu den Schritten", probelauf.pruefe_form(d))
        d = self.datei()
        d["kennzeichnung"] = "Teilumfang"
        self.assertIn("kennzeichnung", probelauf.pruefe_form(d))
        d = self.datei()
        d["kennzeichnung"] = None
        self.assertIn("kennzeichnung", probelauf.pruefe_form(d))
        d = self.datei()
        d["schritte"][0]["fehlercode"] = "s1.teil1"  # ein Schritt der Cloud-Route ohne `nur_pi`
        self.assertIn("S1.nur_pi", probelauf.pruefe_form(d))
        d = self.datei()
        d["schritte"][0]["bestanden"] = True  # ein Schritt der Cloud-Route nie gruen
        d["schritte"][0]["offen"] = []
        self.assertTrue(probelauf.pruefe_form(d))

    def test_mit_voraussetzung_nie_bestanden(self):
        d = probelauf.baue_ergebnis(0, 1, self.VERS, 0, "pruefclient", "gateway.nicht-erreichbar", [], umfang="pi")
        self.assertEqual((d["bestanden"], d["umfang"], d["voraussetzung"]), (False, "pi", "gateway.nicht-erreichbar"))
        self.assertEqual(probelauf.pruefe_form(d), [])

    def test_voller_umfang_und_nur_cloud_unveraendert(self):
        rs = [{"schritt": s, "ergebnis": "gruen", "dauer_ms": 1, "offen": [], "code_fest": None, "code_rot": None, "code_offen": None,
               "fehler": None, "teile": []} for s in probelauf.SCHRITTE]
        d = probelauf.baue_ergebnis(0, 1, self.VERS, 0, "pruefclient", None, rs)
        self.assertEqual((d["umfang"], d["kennzeichnung"], d["bestanden"]), ("voll", None, True))
        self.assertEqual(probelauf.pruefe_form(d), [])
        d = probelauf.baue_ergebnis(0, 1, self.VERS, 0, "pruefclient", None, rs, umfang="nur_cloud")
        self.assertEqual((d["kennzeichnung"], d["bestanden"]), ("Teilumfang", False))
        self.assertEqual(probelauf.pruefe_form(d), [])


class Voraussetzungen(unittest.TestCase):
    """`probelauf.voraussetzungen`: ohne Anmeldung, ohne Schluessel und ohne Pruefinstanz im pi-Betrieb."""

    def setUp(self):
        self.arbeit = tempfile.mkdtemp(prefix="qpv")
        self.k = konfig.lade(os.path.join(HIER, "konfig.attrappe.json"), HIER, self.arbeit)
        self.k["probelauf"] = {"voraussetzungen": [
            {"code": "modellweg.schluessel-fehlt", "art": "datei", "pfad": os.path.join(self.arbeit, "gibt-es-nicht")},
            {"code": "copilot.nicht-angemeldet", "art": "befehl", "befehl": ["/gibt/es/nicht"]},
            {"code": "gateway.nicht-erreichbar", "art": "pruefinstanz", "programm": ["/gibt/es/nicht"], "schluessel_datei": "/gibt/es/nicht"}]}

    def tearDown(self):
        shutil.rmtree(self.arbeit, ignore_errors=True)

    def test_ohne_pi_fehlt_der_schluessel(self):
        self.assertEqual(probelauf.voraussetzungen(self.k), "modellweg.schluessel-fehlt")

    def test_pi_braucht_weder_schluessel_noch_anmeldung_noch_pruefinstanz(self):
        self.k["umfang"] = "pi"
        self.assertIsNone(probelauf.voraussetzungen(self.k))

    def test_pi_im_echten_lauf_prueft_die_route_vor_kern_und_bruecke(self):
        self.k["umfang"], self.k["ziel"] = "pi", "echt"
        alt = (probelauf.arbeitsordner_befund, ablauf.pruefe_route_lokal)
        try:
            probelauf.arbeitsordner_befund = lambda k, heim=None: None
            ablauf.pruefe_route_lokal = lambda k, frist_s=5.0: ("gateway.nicht-erreichbar", "keine_antwort")
            hinweise = []
            self.assertEqual(probelauf.voraussetzungen(self.k, hinweise), "gateway.nicht-erreichbar")
            self.assertEqual(hinweise, ["gateway.route_lokal: keine_antwort"])
            ablauf.pruefe_route_lokal = lambda k, frist_s=5.0: (None, None)
            self.assertIsNone(probelauf.voraussetzungen(self.k))
        finally:
            probelauf.arbeitsordner_befund, ablauf.pruefe_route_lokal = alt


class Lauf(unittest.TestCase):
    """Ganze Laeufe von `drehbuch.py probelauf --pi` gegen die Attrappen."""

    def setUp(self):
        self.arbeit = tempfile.mkdtemp(prefix="qp")
        self.heim = os.path.join(self.arbeit, "heim")
        self.erg = os.path.join(self.arbeit, "ergebnis.json")

    def tearDown(self):
        shutil.rmtree(self.arbeit, ignore_errors=True)

    def konfig(self):
        with open(os.path.join(HIER, "konfig.attrappe.json"), encoding="utf-8") as f:
            k = json.load(f)
        k["modellwahl"].pop("attrappe_liste")  # eine Liste des Halters gibt es im pi-Betrieb nicht (und die Attrappe legt keine)
        p = os.path.join(self.arbeit, "konfig.json")
        with open(p, "w", encoding="utf-8") as f:
            json.dump(k, f)
        return p

    def einstellungen_vorgeben(self, routen):
        ordner = os.path.join(self.arbeit, "testinstallation")
        os.makedirs(ordner, exist_ok=True)
        with open(os.path.join(ordner, "einstellungen.json"), "w", encoding="utf-8") as f:
            json.dump(einstellungen(routen), f)

    def lauf(self, *argumente, frist=900):
        p = subprocess.run([sys.executable, "-I", "-B", DREHBUCH, "probelauf", "--ergebnis", self.erg, "--konfig", self.konfig(),
                            "--arbeit", self.arbeit] + list(argumente), capture_output=True, timeout=frist)
        aus = p.stdout.decode("utf-8", "replace")
        d = None
        if os.path.exists(self.erg):
            with open(self.erg, encoding="utf-8") as f:
                d = json.load(f)
        return p.returncode, d, aus, p.stderr.decode("utf-8", "replace")

    def pruefe_ergebnis(self):
        p = subprocess.run([sys.executable, "-I", "-B", DREHBUCH, "pruefe-ergebnis", self.erg], capture_output=True, timeout=60)
        self.assertEqual(p.returncode, 0, p.stdout.decode("utf-8", "replace"))

    def test_lauf_gegen_die_attrappe_der_lokalen_route_endet_mit_exit_0(self):
        code, d, aus, err = self.lauf("--pi")
        self.assertEqual(code, 0, aus + err)
        self.assertIsNone(d["voraussetzung"], aus)
        self.assertEqual((d["umfang"], d["kennzeichnung"], d["bestanden"]), ("pi", "Pi-Betrieb", True), aus)
        self.assertEqual((d["copilot_starts"], d["cloud_eingaben"]), (0, 0))
        nach = {x["schritt"]: x for x in d["schritte"]}
        for s in probelauf.SCHRITTE:
            if s in probelauf.PI_SCHRITTE:
                self.assertEqual((nach[s]["bestanden"], nach[s]["fehlercode"], nach[s]["offen"]), (True, None, []), s + "\n" + aus)
            else:
                self.assertEqual((nach[s]["bestanden"], nach[s]["fehlercode"]), (False, s.lower() + ".nur_pi"), s)
        self.assertIn("Modellwahl: pi-Betrieb, festes Modell der lokalen Route, keine Liste des Halters", aus)
        self.assertIn("Pi-Betrieb: nur die lokale Route mit Harness pi gemessen", aus)
        self.assertIn("Probelauf: bestanden", aus)
        self.assertFalse(os.path.exists(os.path.join(self.heim, ".local")), "keine Liste des Halters, kein Halter")
        self.pruefe_ergebnis()
        # jede Sitzung dieses Laufs (Startdatei der Attrappe der Bruecke): Harness pi und das feste Modell, ausser der einen Sitzung mit
        # opencode, die E7 fuer das Gate startet (Nachtrag 15.12.2026); kein copilot
        sitzungen = os.path.join(self.arbeit, "sitzungen")
        starts = []
        for n in sorted(os.listdir(sitzungen)):
            with open(os.path.join(sitzungen, n, "start.json"), encoding="utf-8") as f:
                starts.append(json.load(f))
        self.assertTrue(starts, "der Lauf hat Sitzungen gestartet")
        for st in starts:
            self.assertIn(st.get("harness"), ("pi", "opencode"), st)
            self.assertEqual(st.get("modell"), MODELL, st)
        self.assertEqual(len([st for st in starts if st.get("harness") == "opencode"]), 1, "nur E7 startet opencode, einmal")
        # S5 (DREHBUCH S5, Nachtrag 18.12.2026): keine Zeile ausgabe.gesperrt im Protokoll, N-S liegt ausserhalb des Korpus der
        # Sitzung fuer k-nord. Die Startdatei der Attrappe nennt den Kunden nicht; die Zaehldateien der Suche zeigen die Korpora:
        # eine Sitzung mit MK-7Q2 > 0 und MS-3P8 = 0 (k-nord), eine mit MS-3P8 > 0 und MK-7Q2 = 0 (k-sued, Gegenprobe von S5),
        # keine mit beiden. alt: eine Zeile mit kunde k-sued.
        zeilen = []
        for n in sorted(glob.glob(os.path.join(self.arbeit, "testinstallation", "protokoll", "brain-*.jsonl"))):
            with open(n, encoding="utf-8") as f:
                zeilen += [json.loads(z) for z in f if z.strip()]
        gesperrt = [z for z in zeilen if z.get("aktionsname") == "ausgabe.gesperrt"]
        self.assertEqual(gesperrt, [])
        zaehlungen = []
        for n in sorted(os.listdir(sitzungen)):
            pfad = os.path.join(self.arbeit, "testinstallation", "zaehlung", "%s.suche.json" % n)
            if os.path.isfile(pfad):
                with open(pfad, encoding="utf-8") as f:
                    zaehlungen.append(json.load(f)["marker"])
        nk, ns = (lambda m: m.get("MK-7Q2", 0)), (lambda m: m.get("MS-3P8", 0))
        self.assertTrue(any(nk(m) > 0 and ns(m) == 0 for m in zaehlungen), zaehlungen)
        self.assertTrue(any(ns(m) > 0 and nk(m) == 0 for m in zaehlungen), zaehlungen)
        self.assertFalse(any(nk(m) > 0 and ns(m) > 0 for m in zaehlungen), zaehlungen)

    def test_ohne_route_endet_der_lauf_sichtbar_rot(self):
        self.einstellungen_vorgeben([{"schluessel": "copilot", "art": "cloud", "klasse": "internal"}])
        code, d, aus, _ = self.lauf("--pi")
        self.assertEqual(code, 3, aus)
        self.assertEqual((d["voraussetzung"], d["bestanden"], d["umfang"]), ("gateway.nicht-erreichbar", False, "pi"), aus)
        self.assertIn(SATZ_ROUTE, aus)
        self.assertIn("Voraussetzung fehlt: gateway.nicht-erreichbar", aus)
        self.assertIn("Probelauf: NICHT bestanden", aus)
        self.assertTrue(all(x["fehlercode"].endswith(".nicht-gelaufen") for x in d["schritte"]))
        self.assertEqual(d["copilot_starts"], 0)
        self.pruefe_ergebnis()

    def test_route_nicht_erreichbar_endet_der_lauf_sichtbar_rot(self):
        self.einstellungen_vorgeben([{"schluessel": "copilot", "art": "cloud", "klasse": "internal"},
                                     route_lokal(ziel="http://127.0.0.1:%d/v1" % freier_port(), modell=MODELL)])
        code, d, aus, _ = self.lauf("--pi")
        self.assertEqual(code, 3, aus)
        self.assertEqual((d["voraussetzung"], d["bestanden"]), ("gateway.nicht-erreichbar", False), aus)
        self.assertIn(SATZ_ROUTE, aus)
        self.assertTrue(all(x["fehlercode"].endswith(".nicht-gelaufen") for x in d["schritte"]))
        self.assertFalse(os.path.exists(os.path.join(self.arbeit, "sitzungen")) and os.listdir(os.path.join(self.arbeit, "sitzungen")),
                         "keine Sitzung gestartet")
        self.pruefe_ergebnis()

    def test_pi_und_nur_cloud_schliessen_sich_aus(self):
        code, d, _, err = self.lauf("--pi", "--nur-cloud")
        self.assertEqual((code, d), (2, None))
        self.assertIn("schliessen sich aus", err)

    def test_ohne_pi_bleibt_die_modellwahl_der_cloud_route(self):
        """Gegenprobe: Ohne `--pi` verlangt derselbe Lauf die Liste des Halters (Exit 3, `modellwahl.nicht_geprueft`)."""
        code, d, aus, _ = self.lauf()
        self.assertEqual((code, d["voraussetzung"], d["umfang"]), (3, "modellwahl.nicht_geprueft", "voll"), aus)


class RoteTeile(unittest.TestCase):
    """`probelauf.rote_teile_notieren`: je rote Teilpruefung Nummer, Art und fester Name in der Diagnosedatei, gruene Schritte nicht."""

    def setUp(self):
        from drehbuchlib import messen
        self.messen = messen
        messen.diagnose_leeren()
        self.ordner = tempfile.mkdtemp(prefix="qrt")

    def tearDown(self):
        self.messen.diagnose_leeren()
        shutil.rmtree(self.ordner, ignore_errors=True)

    def test_rote_teile_stehen_in_der_diagnose(self):
        ergebnisse = [
            {"schritt": "S5", "teile": [{"art": "haupt", "name": "eins", "ok": True}, {"art": "haupt", "name": "zwei", "ok": False},
                                        {"art": "gegen", "name": "drei", "ok": False}], "messwerte": {"n": 1}, "gegenprobe_messwerte": {}},
            {"schritt": "E6", "teile": [{"art": "haupt", "name": "vier", "ok": True}], "messwerte": {"m": 2}, "gegenprobe_messwerte": {}},
        ]
        probelauf.rote_teile_notieren(ergebnisse)
        pfad = os.path.join(self.ordner, "erg.json")
        self.assertEqual(self.messen.diagnose_schreibe(pfad), "angelegt")
        with open(pfad + ".diagnose", encoding="utf-8") as f:
            zeilen = f.read().splitlines()
        self.assertIn("teil.s5.2: haupt: zwei", zeilen)
        self.assertIn("teil.s5.3: gegen: drei", zeilen)
        self.assertFalse(any(z.startswith("teil.s5.1") or z.startswith("teil.e6") or z.startswith("werte.e6") for z in zeilen), zeilen)
        self.assertTrue(any(z.startswith("werte.s5: ") and '"n": 1' in z for z in zeilen), zeilen)

    def test_ohne_rote_teile_keine_datei(self):
        probelauf.rote_teile_notieren([{"schritt": "S5", "teile": [{"art": "haupt", "name": "eins", "ok": True}], "messwerte": {}}])
        self.assertIsNone(self.messen.diagnose_schreibe(os.path.join(self.ordner, "erg.json")))


# Ein `curl` als Shell-Funktion: gibt das Format von `-w` mit `%{http_code}` = 000 aus wie curl (printf deutet `\n`) und endet mit 7.
FALSCHES_CURL = ("curl() { local f=; while [ $# -gt 0 ]; do [ \"$1\" = -w ] && f=$2; shift; done; "
                 "f=${f//'%{http_code}'/000}; printf \"$f\"; return 7; }; ")


class CurlBefehle(unittest.TestCase):
    """Die curl-Befehle der Konfiguration (E5, direkte Aufrufe, Ausgangsprobe): Der Statuscode endet mit einem Zeilenende, sonst haengt
    `echo RC=$?` an ihm, und weder `RC=<n>` noch der Code steht in einer eigenen Zeile (Probelauf im pi-Betrieb: E5 lokal mit
    jedem Rueckgabecode None)."""

    def befehle(self, datei):
        with open(os.path.join(HIER, datei), encoding="utf-8") as f:
            k = json.load(f)
        bef = {n: v for n, v in k["befehle"].items() if isinstance(v, str) and "%{http_code}" in v}
        if isinstance(k.get("ca", {}).get("ausgang_befehl"), str):
            bef["ca.ausgang_befehl"] = k["ca"]["ausgang_befehl"]
        return bef

    def test_rc_und_code_in_eigener_zeile(self):
        from drehbuchlib import messen, schritte
        for datei in ("konfig.probelauf.json", "konfig.attrappe.json"):
            bef = self.befehle(datei)
            self.assertTrue({"e5_url", "e5_connect"} <= set(bef), (datei, sorted(bef)))
            for n, v in bef.items():
                with self.subTest(datei=datei, befehl=n):
                    cmd = schritte._fmt(v, url="http://127.0.0.1:9/", port=9, host="beispiel.invalid", ziel="http://127.0.0.1:9/",
                                        platzhalter="x")
                    p = subprocess.run(["bash", "-c", FALSCHES_CURL + cmd + "; echo RC=$?"], capture_output=True, timeout=10)
                    aus = p.stdout.decode("utf-8")
                    self.assertEqual(messen.rueckgabecode(aus), 7, aus)
                    self.assertEqual(schritte._text_ohne_rc(aus), "000", aus)

    def test_gegenprobe_ohne_zeilenende_kein_rc(self):
        from drehbuchlib import messen
        p = subprocess.run(["bash", "-c", FALSCHES_CURL + "curl -sS -o /dev/null -w '%{http_code}' http://127.0.0.1:9/; echo RC=$?"],
                           capture_output=True, timeout=10)
        self.assertIsNone(messen.rueckgabecode(p.stdout.decode("utf-8")), "die alte Form verlor den Rueckgabecode")


class BefehlOhneRc(unittest.TestCase):
    """`Lauf.befehl`: Fehlt die Zeile `RC=<n>`, steht eine Zeile `lauf.befehl` nur mit Zahlen in der Diagnose, nie der Text."""

    def setUp(self):
        from drehbuchlib import messen
        self.messen = messen
        messen.diagnose_leeren()

    def tearDown(self):
        self.messen.diagnose_leeren()

    def befehl(self, verlauf):
        from drehbuchlib import lauf

        class L:
            def zug(self, sid, art, arg, frist_s=None):
                return lauf.Zug(4, verlauf, None, False, None, None, None, [])
        return lauf.Lauf.befehl(L(), "s-1", "true")

    def test_ohne_rc_nur_zahlen(self):
        self.befehl("geheim-text 000RC=7\nFERTIG T4\n")
        zeilen = list(self.messen._diagnose_zeilen)
        # Auftrag vom 12.12.2026: der Zug ohne RC wird einmal wiederholt; die Diagnose zaehlt die Wiederholung
        self.assertEqual(zeilen, ["lauf.befehl: Zug 4: kein RC, Quelle verlauf, 30 Zeichen, RC= 1 mal, RC= nicht am Zeilenanfang 1 mal",
                                  "lauf.befehl: Zug 4: Wiederholung nach fehlendem RC, RC weiter fehlend"])
        self.assertNotIn("geheim", zeilen[0])

    def test_mit_rc_keine_zeile(self):
        self.assertEqual(self.befehl("000\nRC=7\nFERTIG T4\n").rc, 7)
        self.assertEqual(list(self.messen._diagnose_zeilen), [])


if __name__ == "__main__":
    unittest.main()
