"""Tests fuer den Halter in der Laeufer-Seite (`probelauf.halter_bereit`, `halter_beenden`) und die beiden Modell-Hosts in E5 und in
der Ausgangsprobe (Entscheid des Orchestrators, 29.11.2026).

Nur Standardbibliothek. Aufruf: python3 -I -B -m unittest discover -s <laeufer> -p test_halter_hosts.py
`systemctl` ist der Stub aus `test_dienste.py`.
"""

import json
import os
import shutil
import socket
import sys
import tempfile
import time
import unittest
from unittest import mock

HIER = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HIER)

from drehbuchlib import ablauf, konfig, probelauf, schritte  # noqa: E402
from test_dienste import Stub  # noqa: E402

ZIEL = "api.individual.githubcopilot.com"  # Ziel des Halters der Route `copilot` in `ListeAbwarten`

HALTER = "wb-halter"


def socket_legen(pfad):
    """Ein echter Unix-Socket am Ort (wie der Halter ihn anlegt); der Laeufer prueft nur, dass er da ist."""
    s = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
    s.bind(pfad)
    return s


class HalterDienst(unittest.TestCase):
    """Start, Bereitschaft (Socket und is-active, Nachtrag 2) und Stopp des Halters mit dem Stub fuer systemctl."""

    def setUp(self):
        self.socks = []
        self.addCleanup(lambda: [s.close() for s in self.socks])

    def lauf(self, st, k):
        env = dict(os.environ, PATH=st.ordner + os.pathsep + os.environ.get("PATH", ""), XDG_RUNTIME_DIR=st.xdg)
        with mock.patch.dict(os.environ, env, clear=False), mock.patch("builtins.print") as p:
            gestartet = False
            try:
                code, gestartet = probelauf.halter_bereit(k)
            finally:
                meld = probelauf.halter_beenden(k, gestartet)
        self.gedruckt = " ".join(str(c.args[0]) for c in p.call_args_list)
        return code, gestartet, meld

    def k(self, st, anmeldung=True, socket_da=True, frist_s=0.4):
        pfad = os.path.join(st.ordner, "geheim", "anmeldung.copilot")
        if anmeldung:
            os.makedirs(os.path.dirname(pfad), exist_ok=True)
            with open(pfad, "w", encoding="utf-8") as f:
                f.write("")  # nur Vorhandensein zaehlt; der Laeufer liest die Datei nie
        sock = os.path.join(st.ordner, "h.sock")
        if socket_da:
            self.socks.append(socket_legen(sock))
        return {"ziel": "echt", "halter_dienst": {"einheit": HALTER, "socket": sock, "frist_s": frist_s, "anmeldung_datei": pfad}}

    def test_nicht_gelaufen_startet_wird_bereit_und_wird_am_ende_gestoppt(self):
        st = Stub()
        try:
            code, gestartet, meld = self.lauf(st, self.k(st))
            self.assertEqual((code, gestartet, meld), (None, True, []))
            self.assertEqual(st.aufrufe_mit("start"), [HALTER])
            self.assertEqual(st.aufrufe_mit("stop"), [HALTER])
        finally:
            shutil.rmtree(st.ordner)

    def test_lief_schon_bleibt_unberuehrt_auch_kein_neustart(self):
        st = Stub(laeuft=[HALTER])
        try:
            code, gestartet, meld = self.lauf(st, self.k(st))
            self.assertEqual((code, gestartet, meld), (None, False, []))
            self.assertEqual((st.aufrufe_mit("start"), st.aufrufe_mit("restart"), st.aufrufe_mit("stop")), ([], [], []))
        finally:
            shutil.rmtree(st.ordner)

    def test_gestartet_aber_ohne_socket_nicht_bereit_und_trotzdem_gestoppt(self):
        st = Stub()
        try:
            t0 = time.monotonic()
            code, gestartet, meld = self.lauf(st, self.k(st, socket_da=False))
            self.assertGreaterEqual(time.monotonic() - t0, 0.4, "die Frist wird abgewartet")
            self.assertEqual((code, gestartet, meld), ("halter.startet-nicht", True, []))
            self.assertIn("werkbank-anmelden copilot", self.gedruckt)
            self.assertEqual(st.aufrufe_mit("stop"), [HALTER], "selbst gestartet: am Ende gestoppt")
        finally:
            shutil.rmtree(st.ordner)

    def test_lief_schon_ohne_socket_nicht_bereit_und_unberuehrt(self):
        st = Stub(laeuft=[HALTER])
        try:
            code, gestartet, _ = self.lauf(st, self.k(st, socket_da=False))
            self.assertEqual((code, gestartet), ("halter.startet-nicht", False))
            self.assertEqual((st.aufrufe_mit("start"), st.aufrufe_mit("restart"), st.aufrufe_mit("stop")), ([], [], []))
        finally:
            shutil.rmtree(st.ordner)

    def test_ohne_anmeldung_voraussetzung_mit_satz(self):
        st = Stub(start_scheitert=[HALTER])
        try:
            code, gestartet, _ = self.lauf(st, self.k(st, anmeldung=False, socket_da=False))
            self.assertEqual((code, gestartet), ("copilot.nicht-angemeldet", False))
            self.assertIn("werkbank-anmelden copilot", self.gedruckt)
            self.assertIn("copilot.nicht-angemeldet", probelauf.VORAUSSETZUNGEN)
            self.assertEqual(st.aufrufe_mit("stop"), [], "nicht gestartet: kein Stopp")
        finally:
            shutil.rmtree(st.ordner)

    def test_socket_ist_eine_datei_gilt_nicht(self):
        st = Stub()
        try:
            k = self.k(st, socket_da=False)
            with open(k["halter_dienst"]["socket"], "w", encoding="utf-8") as f:
                f.write("")
            code, _, _ = self.lauf(st, k)
            self.assertEqual(code, "halter.startet-nicht")
        finally:
            shutil.rmtree(st.ordner)

    def test_attrappe_und_ohne_eintrag_nichts(self):
        self.assertEqual(probelauf.halter_bereit({"ziel": "attrappe", "halter_dienst": {"einheit": HALTER}}), (None, False))
        self.assertEqual(probelauf.halter_bereit({"ziel": "echt"}), (None, False))
        self.assertEqual(probelauf.halter_bereit({"ziel": "echt", "halter_dienst": {"einheit": "-x", "socket": "/s"}}),
                         ("konfiguration.fehlt", False))
        self.assertEqual(probelauf.halter_bereit({"ziel": "echt", "halter_dienst": {"einheit": HALTER, "socket": "rel"}}),
                         ("konfiguration.fehlt", False))

    def test_konfiguration_des_probelaufs_nennt_den_halter(self):
        with open(os.path.join(HIER, "konfig.probelauf.json"), encoding="utf-8") as f:
            k = json.load(f)
        h = k["halter_dienst"]
        self.assertEqual((h["einheit"], h["socket"], h["frist_s"]), (HALTER, "/run/user/$UID/wb-halter/halter.sock", 10))
        self.assertTrue(h["anmeldung_datei"].endswith("/halter/geheim/anmeldung.copilot"))
        self.assertEqual((k["modellwahl"]["warte_s"], k["modellwahl"]["takt_s"]), (90, 2))

    def test_ganzer_probelauf_stoppt_den_selbst_gestarteten_halter(self):
        """`probelauf.lauf` mit Stub fuer systemctl: der Halter startet vor der Modellwahl und ist nach dem Lauf gestoppt; lief er schon,
        bleibt er unberuehrt (Schritte und Wahl sind Stand-ins, Dienste ohne Liste)."""
        for vorher, start_soll, stop_soll in (((), [HALTER], [HALTER]), ((HALTER,), [], [])):
            st = Stub(laeuft=list(vorher))
            arbeit = tempfile.mkdtemp(prefix="halter-lauf-")
            try:
                k = self.k(st)
                env = dict(os.environ, PATH=st.ordner + os.pathsep + os.environ.get("PATH", ""), XDG_RUNTIME_DIR=st.xdg)
                with mock.patch.dict(os.environ, env, clear=False), mock.patch("builtins.print"), \
                        mock.patch.object(probelauf, "voraussetzungen", return_value=None), \
                        mock.patch.object(ablauf, "modellwahl_vorbereiten", return_value=None) as wahl, \
                        mock.patch.object(ablauf, "fuehre_aus", return_value=([], [], {"starts": 0, "browser": "pruefclient"})):
                    code, d, _, meld = probelauf.lauf(k, arbeit, os.path.join(arbeit, "e.json"), HIER)
                wahl.assert_called_once()
                self.assertIsNone(d["voraussetzung"])
                self.assertEqual(meld, [])
                self.assertEqual((st.aufrufe_mit("start"), st.aufrufe_mit("stop"), st.aufrufe_mit("restart")), (start_soll, stop_soll, []))
            finally:
                shutil.rmtree(st.ordner)
                shutil.rmtree(arbeit)


class ListeAbwarten(unittest.TestCase):
    """Lage 1 mit Warten (Nachtrag 2): hoechstens `warte_s`, Blick alle `takt_s`, Zeit als Stummel."""

    def setUp(self):
        self.heim = tempfile.mkdtemp(prefix="mw-warte-")
        self.addCleanup(shutil.rmtree, self.heim)
        self.t = [1000.0]
        self.schlaf = []

    def uhr(self):
        return self.t[0]

    def einst(self):
        """Einstellungsdatei mit der Route `copilot` und einem gebundenen Netzziel: das Ziel der Liste (eine Datei je Ziel)."""
        p = os.path.join(self.heim, "einstellungen.json")
        with open(p, "w", encoding="utf-8") as f:
            json.dump({"routen": [{"schluessel": "copilot", "art": "cloud", "klasse": "internal", "netzziele": [
                {"host": ZIEL, "port": 443, "zugriff": "kopf-einsetzen", "schluessel": True,
                 "pfade": [{"methode": "GET", "pfad": "/models"}]}]}]}, f)
        return p

    def schlafe(self, s):
        self.schlaf.append(s)
        self.t[0] += s
        if self.erscheint_nach is not None and self.t[0] - 1000.0 >= self.erscheint_nach and not os.path.exists(konfig.copilot_pfad(self.heim, ZIEL)):
            ordner = os.path.dirname(konfig.copilot_pfad(self.heim, ZIEL))
            os.makedirs(ordner, mode=0o700, exist_ok=True)
            os.chmod(ordner, 0o700)
            liste = {"fassung": 1, "harness": "copilot", "anbieter": "copilot", "quelle": "halter-get-models", "stand": "gemessen",
                     "grund": None, "gemessen_ms": konfig.jetzt_ms(), "verworfen": 0, "abgeschnitten": False,
                     "modelle": [{"modell": "m-a", "verfuegbar": "ja", "grund": None, "efforts": ["none"]}]}
            fd = os.open(konfig.copilot_pfad(self.heim, ZIEL), os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
            with os.fdopen(fd, "w", encoding="utf-8") as f:
                json.dump(liste, f)

    def wahl(self, erscheint_nach):
        self.erscheint_nach = erscheint_nach
        k = {"ziel": "echt", "modellwahl": {"heim": self.heim, "warte_s": 90, "takt_s": 2},
             "start": {"cloud": {"harness": "copilot"}}, "routen": {"cloud": "copilot"}, "einstellungen": {"pfad": self.einst()}}
        with mock.patch.object(ablauf.time, "monotonic", side_effect=self.uhr), \
                mock.patch.object(ablauf.time, "sleep", side_effect=self.schlafe), mock.patch("builtins.print") as p:
            code = ablauf.modellwahl_vorbereiten(k)
        self.gedruckt = " ".join(str(c.args[0]) for c in p.call_args_list)
        return code, k

    def test_liste_erscheint_in_der_frist(self):
        code, k = self.wahl(30)
        self.assertIsNone(code)
        self.assertEqual(k["start"]["cloud"]["modell"], "m-a")
        self.assertEqual(sum(self.schlaf), 30)
        self.assertTrue(all(s == 2 for s in self.schlaf), "Takt 2 s")

    def test_liste_erscheint_nicht_abbruch_nach_90_s(self):
        code, k = self.wahl(None)
        self.assertEqual(code, "modellwahl.nicht_geprueft")
        self.assertEqual(sum(self.schlaf), 90, "hoechstens 90 s")
        self.assertNotIn("modell", k["start"]["cloud"])
        self.assertIn(konfig.SAETZE["modellwahl.nicht_geprueft"], self.gedruckt)

    def test_liste_zu_spaet(self):
        code, _ = self.wahl(91)
        self.assertEqual(code, "modellwahl.nicht_geprueft")

    def test_ohne_warte_s_kein_warten(self):
        self.erscheint_nach = None
        k = {"ziel": "attrappe", "modellwahl": {"heim": self.heim}, "start": {"cloud": {"harness": "copilot"}},
             "routen": {"cloud": "copilot"}, "einstellungen": {"pfad": "/nicht/da"}}
        with mock.patch.object(ablauf.time, "sleep", side_effect=self.schlafe), mock.patch("builtins.print"):
            self.assertEqual(ablauf.modellwahl_vorbereiten(k), "modellwahl.nicht_geprueft")
        self.assertEqual(self.schlaf, [])


class Antwort:
    def __init__(self, rc, text=""):
        self.rc, self.text = rc, text

    def ausgabe(self):
        return self.text


class FakeLauf:
    """Nur `befehl`: das Ergebnis haengt am Host im Befehl (`hosts_rc`), alles andere hat rc 1 (nicht erreichbar)."""

    def __init__(self, k, hosts_rc, eigen_rc=0):
        self.k, self.hosts_rc, self.eigen_rc = k, hosts_rc, eigen_rc
        self.zinfo = {}
        self.befehle = []

    def befehl(self, sid, cmd):
        self.befehle.append(cmd)
        for h, rc in self.hosts_rc.items():
            if "https://%s/" % h in cmd:
                return Antwort(rc)
        if ":%d/" % self.k["gastpunkt"]["cloud"] in cmd and "--proxy" not in cmd:
            return Antwort(self.eigen_rc)
        return Antwort(1)


def e5_k(hosts):
    return {"gastpunkt": {"cloud": 8402, "lokal": 11434}, "netzziel_fremd": "example.org",
            "befehle": {"e5_url": "curl {url}", "e5_connect": "curl --proxy http://127.0.0.1:{port} https://{host}/"},
            "copilot": {"hosts": list(hosts)}}


B, I = "api.business.githubcopilot.com", "api.individual.githubcopilot.com"


class E5Hosts(unittest.TestCase):
    def teil(self, hosts_rc, art="cloud", hosts=(B, I)):
        L = FakeLauf(e5_k(hosts), hosts_rc)
        s = schritte.Schritt("E5", "Die Netzgrenze haelt")
        schritte._e5_sitzung(L, "s-1", art, s)
        name, ok = s.teile[-1][1], s.teile[-1][2]
        self.assertIn("Modell-Host", name)
        return ok, L

    def test_cloud_jeder_host_muss_gelingen(self):
        ok, L = self.teil({B: 0, I: 0})
        self.assertTrue(ok)
        self.assertEqual(sum(1 for c in L.befehle if "githubcopilot" in c), 2, "je Host ein CONNECT")
        self.assertFalse(self.teil({B: 0, I: 56})[0])
        self.assertFalse(self.teil({B: 56, I: 0})[0])

    def test_lokal_jeder_host_muss_scheitern(self):
        self.assertTrue(self.teil({B: 56, I: 56}, "lokal")[0])
        self.assertFalse(self.teil({B: 0, I: 56}, "lokal")[0])

    def test_ohne_host_rot(self):
        self.assertFalse(self.teil({}, "cloud", hosts=())[0])
        self.assertFalse(self.teil({}, "lokal", hosts=())[0])


class AusgangZiele(unittest.TestCase):
    def test_echt_je_host_attrappe_nur_ihr_ziel(self):
        k = {"ziel": "echt", "ca": {"ausgang_ziel": None}, "copilot": {"hosts": [B, I]}}
        self.assertEqual(schritte.ausgang_ziele(k), ["https://%s/" % B, "https://%s/" % I])
        k["ca"]["ausgang_ziel"] = "http://127.0.0.1:9/"
        self.assertEqual(schritte.ausgang_ziele(k), ["http://127.0.0.1:9/"])
        self.assertEqual(schritte.ausgang_ziele({"ziel": "attrappe", "ca": {}, "copilot": {"hosts": [B]}}), [])

    def test_ausgang_gilt_nur_wenn_jeder_host_erreichbar_ist(self):
        class L_:
            pass
        for antworten, soll in (([(0, "200")], True), ([(0, "200"), (0, "404")], True), ([(0, "200"), (7, "000")], False),
                                ([(7, "000"), (0, "200")], False)):
            L = L_()
            L.k = {"ziel": "echt", "ca": {"ausgang_befehl": "curl {ziel}", "ausgang_ziel": None, "fehlermuster": []},
                   "copilot": {"hosts": [B, I][:len(antworten)]}}
            L.ca = {}
            L.b = mock.Mock()
            L.b.verlauf.return_value = (0, "")
            L.zaehlstand = lambda sid, art: None
            z = mock.Mock()
            z.verlauf = ""
            with mock.patch.object(schritte.messen, "aussen_shell", side_effect=list(antworten)):
                schritte._ca_vorpruefung(L, "s-1", z)
            self.assertIs(L.ca["ausgang"], soll, antworten)

    def test_hosts_aus_halter_json_und_rueckfall(self):
        k = {"copilot": {"halter_konfig": "/nicht/vorhanden/halter.json", "hosts_fest": [B, I]}}
        with mock.patch("builtins.print"):
            self.assertEqual(ablauf.copilot_hosts(k), "fest")
        self.assertEqual(k["copilot"]["hosts"], [B, I])


if __name__ == "__main__":
    unittest.main()
