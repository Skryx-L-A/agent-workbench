"""Tests fuer `werkbank-probelauf`. Nur Standardbibliothek. Aufruf: python3 -I -B -m unittest test_werkbank_probelauf

Alles laeuft in Wegwerf-Ordnern unter $TMPDIR. `WERKBANK_BEFEHL` (Testhilfe) waehlt eine andere Fassung des
Befehls, etwa einen absichtlich fehlerhaften Mutanten fuer die Gegenprobe. `WERKBANK_VORGABE` (Testhilfe) ersetzt den Pfad
`/etc/werkbank/vorgabe.json`.

Entscheid des Orchestrators, 29.11.2026: Der Befehl fragt die Adresse des Gateways nicht mehr ab und schreibt die Einstellungsdatei nie.
Er prueft vor jeder Eingabe, dass das `ziel` der Route `lokal` in der Arbeitskopie und in der Vorgabe gleich ist.
"""

import hashlib
import importlib.machinery
import importlib.util
import json
import os
import pty
import select
import shutil
import signal
import stat
import subprocess
import sys
import tempfile
import time
import unittest
from unittest import mock

HIER = os.path.dirname(os.path.abspath(__file__))
BEFEHL = os.environ.get("WERKBANK_BEFEHL") or os.path.join(HIER, "werkbank-probelauf")

TEST_SCHLUESSEL = "sk-TESTKEY-4711-Zq9xW"
TEST_ADRESSE = "https://gw-test.beispiel.test:8443/api/v1"
SCHLUESSEL_PROMPT = b"Schluessel der IT"
ADRESSE_PROMPT = b"Adresse des Gateways (ohne Anzeige)"  # alt: fragte der Befehl; jetzt darf er nie mehr danach fragen
SATZ_GATEWAY = b"Die Adresse des Gateways ist nicht gesetzt oder weicht von der Vorgabe der Firma ab. Der Admin setzt sie mit: sudo werkbank-gateway setzen <adresse> (als anderes Konto: --nutzer <name>)"
SATZ_VORGABE = b"Die Vorgabe der Firma fehlt, ist nicht lesbar, zu gross oder hat keine Route 'lokal'."
SATZ_EINST = b"Die Einstellungsdatei fehlt, ist nicht lesbar oder hat keine Route 'lokal'."

EINST = (
    '{\n "fassung": 2,\n "klassen": ["a", "b"],\n  "routen": [\n'
    '  {"schluessel":"cloud1","art":"cloud","klasse":"a","netzziele":[]},\n'
    '  {"schluessel" : "lokal",  "art":"lokal", "klasse":"b", "ziel":"https://gw-test.beispiel.test:8443/api/v1",\n'
    '   "modell":"m", "netzziele":[]}\n ],\n "kunden":[]\t}\n'
)

FALSCHE_ADRESSEN = ["", "gw.firma.test", "ftp://gw.firma.test:443/v1", "http://gw.firma.test:80/v1",
                    "https://gw.firma.test/v1", "https://gw.firma.test:443/v2", "https://8.8.8.8:443/v1"]
FALSCHE_SCHLUESSEL = ["", "mit leerzeichen", "ae\u00e4", "x" * 900 + " y"]  # Zeilengrenze des Terminals: 1024; 4097 Zeichen siehe TestForm

ATTRAPPE = """\
import json, os, sys
with open(os.environ["ATTRAPPE_PROTOKOLL"], "w") as f:
    json.dump({"argv": sys.argv[1:], "isoliert": sys.flags.isolated, "kein_bytecode": sys.flags.dont_write_bytecode}, f)
print("attrappe laeuft")
sys.exit(int(os.environ.get("ATTRAPPE_EXIT", "0")))
"""


def lies(pfad, modus="rb"):
    with open(pfad, modus) as f:
        return f.read()


def sha(pfad):
    return hashlib.sha256(lies(pfad)).hexdigest()


def lade_modul():
    loader = importlib.machinery.SourceFileLoader("werkbank_probelauf_test", BEFEHL)
    spec = importlib.util.spec_from_loader(loader.name, loader)
    mod = importlib.util.module_from_spec(spec)
    loader.exec_module(mod)
    return mod


def resource_unendlich():
    import resource
    return resource.RLIM_INFINITY


class Abschirmen(unittest.TestCase):
    """Offener Punkt vom 21.11.: Der Prozess, der den Schluessel der IT liest, ist nicht abzugsfaehig und hat RLIMIT_CORE weich 1 und hart 1
    (Vertrag `dienst`, Abschnitt 16; vorher 0/0)."""

    PROBE = ("import ctypes, importlib.machinery, importlib.util, resource, sys\n"
             "l = importlib.machinery.SourceFileLoader('wp', sys.argv[1])\n"
             "m = importlib.util.module_from_spec(importlib.util.spec_from_loader(l.name, l)); l.exec_module(m)\n"
             "if sys.argv[2] == 'ja': m.abschirmen()\n"
             "print(ctypes.CDLL(None).prctl(3, 0, 0, 0, 0), resource.getrlimit(resource.RLIMIT_CORE))\n"
             "import subprocess\n"
             "print(subprocess.run([sys.executable, '-I', '-c', 'import resource; print(resource.getrlimit(resource.RLIMIT_CORE))'],"
             " capture_output=True, text=True).stdout.strip())\n")

    @unittest.skipUnless(sys.platform.startswith("linux"), "PR_SET_DUMPABLE gibt es nur unter Linux")
    def test_abschirmen_macht_den_prozess_nicht_abzugsfaehig(self):
        p = subprocess.run([sys.executable, "-I", "-B", "-c", self.PROBE, BEFEHL, "ja"], capture_output=True, text=True, timeout=30)
        self.assertEqual(p.stdout.strip().splitlines(), ["0 (1, 1)", "(1, 1)"], p.stderr)  # nicht abzugsfaehig, Grenze 1/1, das Kind erbt 1/1
        # Gegenprobe: ohne abschirmen ist derselbe Prozess abzugsfaehig, die Messung unterscheidet also
        p = subprocess.run([sys.executable, "-I", "-B", "-c", self.PROBE, BEFEHL, "nein"], capture_output=True, text=True, timeout=30)
        self.assertTrue(p.stdout.strip().startswith("1 "), p.stdout + p.stderr)

    def test_falltabelle_vertrag_dienst_16(self):
        mod = lade_modul()
        nl = mod.NICHT_LESBAR
        faelle = [(1, "|/x", ("setzen", None)), (1, None, ("setzen", None)), (1, nl, ("setzen", None)), (-1, "|/x", ("setzen", None)),
                  (0, None, ("weiter", "muster_fehlt")), (0, "core", ("weiter", "muster_datei")), (0, "/tmp/core.%p", ("weiter", "muster_datei")),
                  (0, "", ("weiter", "muster_datei")), (0, "|/usr/share/apport/apport %p", ("abbruch", "muster_pipe")),
                  (0, nl, ("abbruch", "muster_nicht_lesbar"))]
        for harte, muster, soll in faelle:
            with self.subTest(harte=harte, muster=muster if muster is not nl else "nicht lesbar"):
                self.assertEqual(mod.kernabbild_entscheiden(harte, muster), soll)

    def test_harte_grenze_0_wird_nicht_gesetzt_oder_bricht_ab(self):
        import resource
        mod = lade_modul()
        for muster, erwartet in (("core", None), ("|/x", 5), (mod.NICHT_LESBAR, 5), (None, None)):
            with self.subTest(muster=str(muster)), mock.patch("resource.getrlimit", return_value=(0, 0)), \
                    mock.patch("resource.setrlimit") as gesetzt, mock.patch.object(mod, "core_pattern_lesen", return_value=muster), \
                    mock.patch("ctypes.CDLL", return_value=mock.Mock(prctl=mock.Mock(return_value=0))), mock.patch("sys.stderr"):
                if erwartet == 5:
                    with self.assertRaises(mod.Ende) as e:
                        mod.abschirmen()
                    self.assertEqual((e.exception.code if hasattr(e.exception, "code") else None, e.exception.satz), (5, mod.S_SCHUTZ))
                else:
                    try:
                        mod.abschirmen()
                    except mod.Ende:
                        self.fail("Dateimuster oder kein Muster laesst den Lauf weiterlaufen")
                gesetzt.assert_not_called()

    def test_core_pattern_wird_hoechstens_4096_byte_gelesen(self):
        mod = lade_modul()
        daten = mock.mock_open(read_data=b"x" * 5000)
        with mock.patch("builtins.open", daten):
            mod.core_pattern_lesen()
        daten().read.assert_called_once_with(4096)

    def test_gescheiterter_schutz_endet_vor_jeder_eingabe(self):
        mod = lade_modul()
        with mock.patch("resource.getrlimit", return_value=(1, resource_unendlich())), \
                mock.patch("resource.setrlimit", side_effect=OSError("verweigert")), \
                mock.patch.object(mod, "einrichten", side_effect=AssertionError("keine Eingabe ohne Schutz")):
            self.assertEqual(mod.main(["--ergebnis", "/nicht/da"]), 5)

    def test_andere_voraussetzung_bleibt_exit_3(self):
        # Schutz gelingt, der Datenordner fehlt: Exit 3, nicht 5
        mod = lade_modul()
        with mock.patch.object(mod, "abschirmen"), mock.patch.dict(os.environ, {"WERKBANK_DATEN": "/nicht/da/wp"}), \
                mock.patch("sys.stderr"):
            self.assertEqual(mod.main(["--ergebnis", "/nicht/da"]), 3)


class Basis(unittest.TestCase):
    def setUp(self):
        self.wurzel = tempfile.mkdtemp(prefix="wp-test-")
        self.addCleanup(shutil.rmtree, self.wurzel, True)
        self.daten = os.path.join(self.wurzel, "daten")
        os.mkdir(self.daten, 0o700)
        self.einst = os.path.join(self.daten, "einstellungen.json")
        self.schl = os.path.join(self.daten, "modellweg.schluessel")
        self.erg = os.path.join(self.wurzel, "ergebnis.json")
        self.attrappe = os.path.join(self.wurzel, "drehbuch.py")
        self.protokoll = os.path.join(self.wurzel, "attrappe.json")
        with open(self.attrappe, "w") as f:
            f.write(ATTRAPPE)
        self.konfig = os.path.join(self.wurzel, "konfig.json")
        self.vorgabe = os.path.join(self.wurzel, "vorgabe.json")
        self.schreibe_einst(EINST)
        self.schreibe_vorgabe(EINST)

    def schreibe_einst(self, text):
        with open(self.einst, "wb") as f:
            f.write(text.encode("utf-8"))

    def schreibe_vorgabe(self, text):
        with open(self.vorgabe, "wb") as f:
            f.write(text.encode("utf-8") if isinstance(text, str) else text)

    def umgebung(self, **extra):
        env = {"PATH": os.environ.get("PATH", "/usr/bin:/bin"), "WERKBANK_DATEN": self.daten, "WERKBANK_VORGABE": self.vorgabe,
               "WERKBANK_DREHBUCH": self.attrappe, "WERKBANK_KONFIG": self.konfig,
               "ATTRAPPE_PROTOKOLL": self.protokoll, "TMPDIR": self.wurzel}
        env.update(extra)
        return env

    def lauf_pty(self, argv, eingaben, env=None, umask=0o022, frist=15.0):
        """Startet den Befehl mit Pseudoterminal. eingaben: Liste (Prompt-Bytes, Antwort). Ergebnis: (exit, ausgabe)."""
        env = env or self.umgebung()
        pid, master = pty.fork()
        if pid == 0:
            try:
                os.umask(umask)
                os.execve(sys.executable, [sys.executable, "-B", BEFEHL] + argv, env)
            finally:
                os._exit(127)
        puffer = b""
        neu = b""
        offen = list(eingaben)
        ende = time.monotonic() + frist
        while time.monotonic() < ende:
            r, _, _ = select.select([master], [], [], 0.2)
            if not r:
                continue
            try:
                teil = os.read(master, 4096)
            except OSError:
                teil = b""
            if not teil:
                break
            puffer += teil
            neu += teil
            if offen and offen[0][0] in neu:
                antwort = offen.pop(0)[1]
                neu = b""
                os.write(master, antwort.encode("utf-8") + b"\n")
        else:
            os.kill(pid, 9)
        _, status = os.waitpid(pid, 0)
        os.close(master)
        self.assertEqual(offen, [], "nicht alle Eingaben wurden angefordert")
        return os.waitstatus_to_exitcode(status), puffer

    def lauf_rohr(self, argv, eingabe="", env=None):
        """Ohne Terminal: stdin aus Rohr, stdout und stderr getrennt (getpass faellt auf stdin zurueck)."""
        p = subprocess.run([sys.executable, "-B", BEFEHL] + argv, input=eingabe.encode(), capture_output=True,
                           env=env or self.umgebung(), start_new_session=True, timeout=15)
        return p.returncode, p.stdout, p.stderr

    def lies_protokoll(self):
        with open(self.protokoll) as f:
            return json.load(f)

    def einrichtung_eingaben(self, schluessel=TEST_SCHLUESSEL):
        return [(SCHLUESSEL_PROMPT, schluessel)]  # alt: zuerst die Adresse des Gateways, dann der Schluessel


class TestForm(unittest.TestCase):
    def test_grenzen_von_schluessel_und_adresse(self):
        mod = lade_modul()
        self.assertTrue(mod.schluessel_ok("x" * 4096))
        self.assertFalse(mod.schluessel_ok("x" * 4097))
        self.assertFalse(mod.schluessel_ok("a\nb"))
        self.assertFalse(mod.schluessel_ok("abc\n"))
        self.assertTrue(mod.adresse_ok("https://gw.firma.test:443/v1"))
        self.assertTrue(mod.adresse_ok("http://127.0.0.1:8080/v1"))
        self.assertFalse(mod.adresse_ok("https://gw.firma.test:443/v1\n"))


class TestAufrufUndOrdner(Basis):
    def test_falscher_aufruf_exit_2_ohne_datei(self):
        for argv in ([], ["--ergebnis"], ["--unbekannt"], ["--ergebnis", self.erg, "extra"], ["--ergebnis", ""],
                     ["--erg", self.erg]):
            vorher = sorted(os.listdir(self.daten))
            code, aus, fehler = self.lauf_rohr(argv)
            self.assertEqual(code, 2, argv)
            self.assertFalse(os.path.exists(self.erg))
            self.assertEqual(sorted(os.listdir(self.daten)), vorher)

    def test_ordner_fehlt_oder_fremd_exit_3(self):
        env = self.umgebung(WERKBANK_DATEN=os.path.join(self.wurzel, "gibt-es-nicht"))
        code, aus, fehler = self.lauf_rohr(["--ergebnis", self.erg], env=env)
        self.assertEqual(code, 3)
        self.assertIn(b"Der Datenordner fehlt oder gehoert nicht dem Nutzer.", fehler)
        # Link auf einen Ordner zaehlt nicht
        link = os.path.join(self.wurzel, "link")
        os.symlink(self.daten, link)
        code, _, fehler = self.lauf_rohr(["--ergebnis", self.erg], env=self.umgebung(WERKBANK_DATEN=link))
        self.assertEqual(code, 3)
        # Ordner eines anderen Nutzers (uid-Vergleich ersetzt durch Attrappe im Modul)
        mod = lade_modul()
        with mock.patch.dict(os.environ, {"WERKBANK_DATEN": self.daten}), \
                mock.patch.object(mod.os, "getuid", return_value=os.getuid() + 1):
            with self.assertRaises(mod.Ende) as cm:
                mod.datenordner()
            self.assertEqual(cm.exception.code, 3)
        self.assertFalse(os.path.exists(self.erg))


class TestEinrichtung(Basis):
    """Die Einrichtung liest nur noch den Schluessel der IT (Entscheid des Orchestrators, 29.11.2026)."""

    def test_einrichtung_mit_pty_ohne_echo_und_modus_0600(self):
        code, aus = self.lauf_pty(["--ergebnis", self.erg], self.einrichtung_eingaben(), umask=0o022)
        self.assertEqual(code, 0, aus)
        self.assertNotIn(TEST_SCHLUESSEL.encode(), aus)
        self.assertNotIn(TEST_ADRESSE.encode(), aus)
        self.assertNotIn(ADRESSE_PROMPT, aus, "der Befehl fragt nie mehr nach der Adresse")
        st = os.lstat(self.schl)
        self.assertTrue(stat.S_ISREG(st.st_mode))
        self.assertEqual(stat.S_IMODE(st.st_mode), 0o600)
        with open(self.schl) as f:
            self.assertEqual(f.read(), TEST_SCHLUESSEL + "\n")
        self.assertEqual(sorted(os.listdir(self.daten)), ["einstellungen.json", "modellweg.schluessel"])

    def test_einstellungsdatei_und_vorgabe_bleiben_byte_gleich(self):
        """Gegenprobe: der Befehl veraendert die Einstellungsdatei nicht (sha256 vorher und nachher), die Vorgabe ebenso."""
        vorher = (sha(self.einst), sha(self.vorgabe))
        stat_vorher = os.stat(self.einst)
        code, aus = self.lauf_pty(["--ergebnis", self.erg], self.einrichtung_eingaben())
        self.assertEqual(code, 0, aus)
        self.assertEqual((sha(self.einst), sha(self.vorgabe)), vorher)
        stat_nachher = os.stat(self.einst)
        self.assertEqual((stat_vorher.st_ino, stat_vorher.st_mtime_ns), (stat_nachher.st_ino, stat_nachher.st_mtime_ns),
                         "die Datei wurde nicht einmal ersetzt")

    def test_einstellungsdatei_unberuehrt_auch_bei_jedem_abbruch(self):
        for argv, eingaben in ((["--ergebnis", self.erg], [(SCHLUESSEL_PROMPT, "mit leerzeichen")] * 3),
                               (["--ergebnis", self.erg, "--neu-einrichten"], [(SCHLUESSEL_PROMPT, "")] * 3)):
            with self.subTest(argv=argv):
                vorher = sha(self.einst)
                code, aus = self.lauf_pty(argv, eingaben)
                self.assertEqual(code, 3, aus)
                self.assertEqual(sha(self.einst), vorher)

    def test_route_wird_nach_schluessel_gefunden_nicht_nach_index(self):
        """In beiden Dateien steht vor `lokal` eine andere Route `lokal2`, in jeder mit einem anderen `ziel`. Nur `lokal` zaehlt."""
        def mit_lokal2(ziel):
            return EINST.replace('{"schluessel":"cloud1"', '{"schluessel":"lokal2","art":"lokal","klasse":"b",'
                                 '"ziel":"%s","modell":"m","netzziele":[]},\n  {"schluessel":"cloud1"' % ziel, 1)
        self.schreibe_einst(mit_lokal2("http://127.0.0.1:2/v1"))
        self.schreibe_vorgabe(mit_lokal2("http://127.0.0.1:3/v1"))
        code, aus = self.lauf_pty(["--ergebnis", self.erg], self.einrichtung_eingaben())
        self.assertEqual(code, 0, aus)
        # und umgekehrt: ein Unterschied bei `lokal` selbst zaehlt, auch wenn `lokal2` gleich ist
        self.schreibe_einst(mit_lokal2("http://127.0.0.1:2/v1").replace(TEST_ADRESSE, "https://zweiter.test.example:8443/api/v1"))
        self.schreibe_vorgabe(mit_lokal2("http://127.0.0.1:2/v1"))
        code, aus = self.lauf_pty(["--ergebnis", self.erg], [])
        self.assertEqual(code, 3, aus)
        self.assertIn(SATZ_GATEWAY, aus)

    def test_falscher_schluessel_fester_satz_kein_echo_dreimal_dann_exit_3(self):
        for falsch in FALSCHE_SCHLUESSEL:
            with self.subTest(falsch=falsch[:12]):
                vorher = sha(self.einst)
                code, aus = self.lauf_pty(["--ergebnis", self.erg], [(SCHLUESSEL_PROMPT, falsch)] * 3)
                self.assertEqual(code, 3)
                self.assertEqual(aus.count(b"Der Schluessel hat nicht die erlaubte Form"), 3)
                if falsch.strip():
                    self.assertNotIn(falsch[:40].encode("utf-8"), aus)
                self.assertFalse(os.path.exists(self.schl))
                self.assertEqual(sha(self.einst), vorher, "Datei darf nicht angefasst sein")

    def test_zweiter_versuch_gelingt(self):
        code, aus = self.lauf_pty(["--ergebnis", self.erg],
                                  [(SCHLUESSEL_PROMPT, "mit leerzeichen"), (SCHLUESSEL_PROMPT, TEST_SCHLUESSEL)])
        self.assertEqual(code, 0, aus)
        self.assertEqual(lies(self.schl, "r"), TEST_SCHLUESSEL + "\n")

    def test_neu_einrichten_fragt_erneut_sonst_nicht(self):
        self.assertEqual(self.lauf_pty(["--ergebnis", self.erg], self.einrichtung_eingaben())[0], 0)
        # vorhanden, ohne Schalter: keine Frage (mit leerer Eingabeliste; eine Frage wuerde haengen bis zur Frist)
        t0 = time.monotonic()
        code, aus = self.lauf_pty(["--ergebnis", self.erg], [], frist=10)
        self.assertEqual(code, 0)
        self.assertNotIn(b"Adresse des Gateways", aus)
        self.assertNotIn(b"Schluessel der IT", aus)
        self.assertLess(time.monotonic() - t0, 8)
        # mit Schalter: fragt erneut nach dem Schluessel und ersetzt ihn, die Einstellungsdatei bleibt
        neu_s = "sk-NEU-98765"
        vorher = sha(self.einst)
        code, aus = self.lauf_pty(["--ergebnis", self.erg, "--neu-einrichten"], self.einrichtung_eingaben(neu_s))
        self.assertEqual(code, 0, aus)
        self.assertEqual(lies(self.schl, "r"), neu_s + "\n")
        self.assertEqual(stat.S_IMODE(os.stat(self.schl).st_mode), 0o600)
        self.assertEqual(sha(self.einst), vorher)
        self.assertNotIn(neu_s.encode(), aus)
        self.assertNotIn(ADRESSE_PROMPT, aus)

    def test_nie_eine_datei_mit_weiteren_rechten_im_code(self):
        """Im Code geprueft, nicht mit der Uhr: jedes os.open im Datenordner legt mit O_EXCL|O_NOFOLLOW und 0600 an,
        die Datei hat zum Zeitpunkt von os.replace Modus 0600, und die umask ist 077 (der Test setzt 022).
        alt: zwei Dateien (Einstellungsdatei und Schluessel); die Einstellungsdatei schreibt der Befehl nicht mehr."""
        mod = lade_modul()
        oeffnungen, ersetzungen = [], []
        echt_open, echt_replace = os.open, os.replace

        def spion_open(pfad, flags, mode=0o777, *a, **k):
            oeffnungen.append((pfad, flags, mode))
            return echt_open(pfad, flags, mode, *a, **k)

        def spion_replace(quelle, ziel):
            ersetzungen.append((quelle, ziel, stat.S_IMODE(os.lstat(quelle).st_mode),
                                stat.S_ISREG(os.lstat(quelle).st_mode)))
            return echt_replace(quelle, ziel)

        alte_umask = os.umask(0o022)
        try:
            with mock.patch.object(mod.os, "open", spion_open), mock.patch.object(mod.os, "replace", spion_replace), \
                    mock.patch.object(mod.getpass, "getpass", side_effect=[TEST_SCHLUESSEL]):
                mod.einrichten(self.daten)
            neue_umask = os.umask(0o022)
        finally:
            os.umask(alte_umask)
        self.assertEqual(neue_umask & 0o077, 0o077, "umask muss 077 sein")
        self.assertEqual(len(oeffnungen), 1)
        for pfad, flags, mode in oeffnungen:
            self.assertEqual(os.path.dirname(pfad), self.daten)
            self.assertEqual(mode, 0o600)
            for f in (os.O_WRONLY, os.O_CREAT, os.O_EXCL, os.O_NOFOLLOW):
                self.assertTrue(flags & f)
        self.assertEqual([(os.path.basename(z), m, r) for _, z, m, r in ersetzungen], [("modellweg.schluessel", 0o600, True)])
        self.assertEqual(sorted(os.listdir(self.daten)), ["einstellungen.json", "modellweg.schluessel"])

    def test_schluesseldatei_endet_nie_als_link_oder_fremder_modus(self):
        os.symlink("/etc/hosts", os.path.join(self.daten, ".modellweg.schluessel.tmp-1"))  # fremde Datei stoert nicht
        code, aus = self.lauf_pty(["--ergebnis", self.erg], self.einrichtung_eingaben())
        self.assertEqual(code, 0)
        st = os.lstat(self.schl)
        self.assertTrue(stat.S_ISREG(st.st_mode))
        self.assertEqual(stat.S_IMODE(st.st_mode), 0o600)


class TestGatewayPruefung(Basis):
    """Schritt 2 (Entscheid des Orchestrators, 29.11.2026): Das `ziel` der Route `lokal` in der Arbeitskopie und in der Vorgabe muss
    vorhanden sein, die Form nach `adresse_ok` haben und gleich sein. Sonst Exit 3 mit einem festen Satz ohne die Adresse, vor jeder Eingabe."""

    def aendere(self, text, alt, neu):
        self.assertEqual(text.count(alt), 1)
        return text.replace(alt, neu)

    def pruefe_abbruch(self, satz, argv=None, eingaben=None):
        """Lauf mit Terminal ohne Eingabe: Exit 3, der feste Satz, keine Frage, keine Adresse, kein Schluessel, kein Lauf des Drehbuchs."""
        einst_vorher = sha(self.einst)
        schl_vorher = os.path.exists(self.schl)
        code, aus = self.lauf_pty(argv or ["--ergebnis", self.erg], eingaben or [])
        self.assertEqual(code, 3, aus)
        self.assertIn(satz, aus)
        self.assertNotIn(b"Schluessel der IT", aus, "vor jeder Eingabe")
        self.assertNotIn(b"Adresse des Gateways (ohne", aus)
        self.assertNotIn(b"gw-test.beispiel.test", aus, "die Adresse steht nie im Satz")
        self.assertNotIn(b"127.0.0.1", aus)
        self.assertFalse(os.path.exists(self.protokoll), "das Drehbuch lief nicht")
        self.assertFalse(os.path.exists(self.erg))
        self.assertEqual(os.path.exists(self.schl), schl_vorher, "keine Schluesseldatei entsteht")
        self.assertEqual(sha(self.einst), einst_vorher)
        return aus

    def test_gleich_gibt_lauf_ohne_eingabe(self):
        """Der Schluessel liegt schon da: keine Frage, das Drehbuch laeuft, Exit durchgereicht."""
        lege = self.einrichtung_eingaben()
        self.assertEqual(self.lauf_pty(["--ergebnis", self.erg], lege)[0], 0)
        os.unlink(self.protokoll)
        code, aus = self.lauf_pty(["--ergebnis", self.erg], [], env=self.umgebung(ATTRAPPE_EXIT="1"))
        self.assertEqual(code, 1, aus)
        self.assertEqual(self.lies_protokoll()["argv"][0], "probelauf")
        self.assertNotIn(SATZ_GATEWAY, aus)

    def test_ungleich_gibt_exit_3_mit_dem_satz_und_ohne_eingabe(self):
        self.schreibe_vorgabe(self.aendere(EINST, TEST_ADRESSE, "https://zweiter.test.example:8443/api/v1"))
        aus = self.pruefe_abbruch(SATZ_GATEWAY)
        self.assertNotIn(b"zweiter.test.example", aus)
        # genauso, wenn die Arbeitskopie abweicht
        self.schreibe_vorgabe(EINST)
        self.schreibe_einst(self.aendere(EINST, TEST_ADRESSE, "http://127.0.0.1:11434/v1"))
        aus = self.pruefe_abbruch(SATZ_GATEWAY)
        self.assertNotIn(b"11434", aus)

    def test_pruefung_laeuft_immer_auch_mit_vorhandenem_schluessel_und_mit_neu_einrichten(self):
        self.assertEqual(self.lauf_pty(["--ergebnis", self.erg], self.einrichtung_eingaben())[0], 0)
        os.unlink(self.protokoll)
        self.schreibe_vorgabe(self.aendere(EINST, TEST_ADRESSE, "https://zweiter.test.example:8443/api/v1"))
        schluessel_vorher = lies(self.schl)
        self.pruefe_abbruch(SATZ_GATEWAY)  # Schluessel da, kein Schalter
        self.pruefe_abbruch(SATZ_GATEWAY, argv=["--ergebnis", self.erg, "--neu-einrichten"])  # mit Schalter: keine Frage
        self.assertEqual(lies(self.schl), schluessel_vorher)

    def test_ungleich_ohne_schluessel_fragt_nie_nach_dem_schluessel(self):
        self.schreibe_vorgabe(self.aendere(EINST, TEST_ADRESSE, "https://zweiter.test.example:8443/api/v1"))
        self.assertFalse(os.path.exists(self.schl))
        self.pruefe_abbruch(SATZ_GATEWAY)

    def test_ungleich_ohne_terminal_gibt_exit_3_ohne_adresse_in_den_stroemen(self):
        self.schreibe_vorgabe(self.aendere(EINST, TEST_ADRESSE, "https://zweiter.test.example:8443/api/v1"))
        code, stdout, stderr = self.lauf_rohr(["--ergebnis", self.erg], eingabe=TEST_SCHLUESSEL + "\n")
        self.assertEqual(code, 3)
        self.assertIn(SATZ_GATEWAY, stderr)
        for strom in (stdout, stderr):
            for wert in (TEST_ADRESSE, "zweiter.test.example", TEST_SCHLUESSEL):
                self.assertNotIn(wert.encode(), strom)
        self.assertFalse(os.path.exists(self.schl))

    def test_falsche_form_in_beiden_gleich_gibt_exit_3(self):
        """Gleich allein genuegt nicht: beide Werte brauchen die Form nach `adresse_ok`."""
        for falsch in FALSCHE_ADRESSEN:
            with self.subTest(falsch=falsch):
                self.schreibe_einst(self.aendere(EINST, TEST_ADRESSE, falsch))
                self.schreibe_vorgabe(self.aendere(EINST, TEST_ADRESSE, falsch))
                aus = self.pruefe_abbruch(SATZ_GATEWAY)
                if falsch:
                    self.assertNotIn(falsch.encode(), aus)

    def test_falsche_form_nur_in_einer_datei_gibt_exit_3(self):
        falsch = "http://gw.firma.test:80/v1"
        self.schreibe_einst(self.aendere(EINST, TEST_ADRESSE, falsch))
        self.pruefe_abbruch(SATZ_GATEWAY)
        self.schreibe_einst(EINST)
        self.schreibe_vorgabe(self.aendere(EINST, TEST_ADRESSE, falsch))
        self.pruefe_abbruch(SATZ_GATEWAY)

    def test_ziel_fehlt_oder_ist_kein_text_gibt_exit_3(self):
        ohne = self.aendere(EINST, '"ziel":"%s",' % TEST_ADRESSE, "")
        zahl = self.aendere(EINST, '"ziel":"%s",' % TEST_ADRESSE, '"ziel":5,')
        for name, text in (("fehlt", ohne), ("zahl", zahl)):
            with self.subTest(arbeitskopie=name):
                self.schreibe_vorgabe(EINST)
                self.schreibe_einst(text)
                self.pruefe_abbruch(SATZ_GATEWAY)
            with self.subTest(vorgabe=name):
                self.schreibe_einst(EINST)
                self.schreibe_vorgabe(text)
                self.pruefe_abbruch(SATZ_GATEWAY)
        self.schreibe_vorgabe(ohne)
        self.schreibe_einst(ohne)
        self.pruefe_abbruch(SATZ_GATEWAY)  # zweimal fehlend ist nicht gleich

    def test_vorgabe_fehlt_oder_ist_unbrauchbar_gibt_exit_3_mit_eigenem_satz(self):
        os.unlink(self.vorgabe)
        self.pruefe_abbruch(SATZ_VORGABE)  # fehlt
        for name, inhalt in (("kein json", b"{"), ("leer", b""), ("bom", b"\xef\xbb\xbf" + EINST.encode()),
                             ("zu gross", EINST.encode() + b" " * 70000), ("ohne route lokal", EINST.replace('"lokal",  "art"', '"nein",  "art"').encode()),
                             ("routen kein feld", b'{"fassung": 2}'), ("doppelter schluessel", b'{"routen": [], "routen": []}'),
                             ("kein utf-8", b'{"routen": [{"schluessel": "lokal", "ziel": "\xff"}]}')):
            with self.subTest(vorgabe=name):
                self.schreibe_vorgabe(inhalt)
                self.pruefe_abbruch(SATZ_VORGABE)

    def test_vorgabe_als_verweis_oder_ordner_gibt_exit_3(self):
        echte = os.path.join(self.wurzel, "echte-vorgabe.json")
        with open(echte, "w") as f:
            f.write(EINST)
        os.unlink(self.vorgabe)
        os.symlink(echte, self.vorgabe)
        self.pruefe_abbruch(SATZ_VORGABE)
        os.unlink(self.vorgabe)
        os.mkdir(self.vorgabe)
        self.pruefe_abbruch(SATZ_VORGABE)

    def test_vorgabe_nicht_lesbar_gibt_exit_3(self):
        if os.getuid() == 0:
            self.skipTest("root liest jede Datei")
        os.chmod(self.vorgabe, 0)
        self.addCleanup(os.chmod, self.vorgabe, 0o600)
        self.pruefe_abbruch(SATZ_VORGABE)

    def test_arbeitskopie_fehlt_oder_ist_unbrauchbar_gibt_exit_3(self):
        os.unlink(self.einst)
        code, aus = self.lauf_pty(["--ergebnis", self.erg], [])
        self.assertEqual((code, SATZ_EINST in aus), (3, True), aus)
        for name, inhalt in (("kein json", "{"), ("ohne route lokal", EINST.replace('"lokal",  "art"', '"nein",  "art"'))):
            with self.subTest(arbeitskopie=name):
                self.schreibe_einst(inhalt)
                self.pruefe_abbruch(SATZ_EINST)

    def test_arbeitskopie_als_verweis_wird_nicht_gefolgt(self):
        echte = os.path.join(self.wurzel, "echte-einstellungen.json")
        os.rename(self.einst, echte)
        os.symlink(echte, self.einst)
        code, aus = self.lauf_pty(["--ergebnis", self.erg], [])
        self.assertEqual((code, SATZ_EINST in aus), (3, True), aus)
        self.assertNotIn(b"Schluessel der IT", aus)
        self.assertFalse(os.path.exists(self.schl))

    def test_vorgabe_wird_nie_geschrieben_und_arbeitskopie_nie_veraendert(self):
        """Gegenprobe ueber alle Ausgaenge (gleich, ungleich, Schluesseleinrichtung): sha256 beider Dateien bleibt."""
        ziel_vorher = (sha(self.einst), sha(self.vorgabe))
        self.assertEqual(self.lauf_pty(["--ergebnis", self.erg], self.einrichtung_eingaben())[0], 0)
        self.assertEqual((sha(self.einst), sha(self.vorgabe)), ziel_vorher)
        anders = self.aendere(EINST, TEST_ADRESSE, "https://zweiter.test.example:8443/api/v1")
        self.schreibe_vorgabe(anders)
        ziel_vorher = (sha(self.einst), sha(self.vorgabe))
        self.assertEqual(self.lauf_pty(["--ergebnis", self.erg, "--neu-einrichten"], [])[0], 3)
        self.assertEqual((sha(self.einst), sha(self.vorgabe)), ziel_vorher)

    def test_der_befehl_ruft_werkbank_gateway_nie_auf(self):
        """Er nennt den Befehl nur im Satz: Eine Attrappe `werkbank-gateway` im PATH wird nie gestartet."""
        bin_ = os.path.join(self.wurzel, "bin")
        os.mkdir(bin_)
        marke = os.path.join(self.wurzel, "gateway-gerufen")
        with open(os.path.join(bin_, "werkbank-gateway"), "w") as f:
            f.write("#!/bin/sh\ntouch '%s'\n" % marke)
        os.chmod(os.path.join(bin_, "werkbank-gateway"), 0o755)
        self.schreibe_vorgabe(self.aendere(EINST, TEST_ADRESSE, "https://zweiter.test.example:8443/api/v1"))
        env = self.umgebung(PATH=bin_ + os.pathsep + os.environ.get("PATH", "/usr/bin:/bin"))
        code, aus = self.lauf_pty(["--ergebnis", self.erg], [], env=env)
        self.assertEqual(code, 3, aus)
        self.assertFalse(os.path.exists(marke))


class TestProbelaufAufruf(Basis):
    def einrichten(self):
        code, _ = self.lauf_pty(["--ergebnis", self.erg], self.einrichtung_eingaben())
        self.assertEqual(code, 0)

    def test_exitcodes_werden_weitergegeben(self):
        self.einrichten()
        for soll in (0, 1, 2, 3):
            env = self.umgebung(ATTRAPPE_EXIT=str(soll))
            code, aus = self.lauf_pty(["--ergebnis", self.erg], [], env=env)
            self.assertEqual(code, soll)
            p = self.lies_protokoll()
            self.assertEqual(p["argv"], ["probelauf", "--ergebnis", self.erg, "--konfig", self.konfig])
            self.assertEqual(p["isoliert"], 1)
            self.assertEqual(p["kein_bytecode"], 1)
        code, _ = self.lauf_pty(["--ergebnis", self.erg], [], env=self.umgebung(ATTRAPPE_EXIT="7"))
        self.assertEqual(code, 3, "unbekannter Code wird 3")

    def test_nur_cloud_wird_weitergegeben_und_exit_4_bleibt(self):
        self.einrichten()
        code, _ = self.lauf_pty(["--ergebnis", self.erg, "--nur-cloud"], [], env=self.umgebung(ATTRAPPE_EXIT="4"))
        self.assertEqual(code, 4, "Teilumfang: ein eigener fester Code, nie 0")
        self.assertEqual(self.lies_protokoll()["argv"], ["probelauf", "--ergebnis", self.erg, "--konfig", self.konfig, "--nur-cloud"])
        code, _ = self.lauf_pty(["--ergebnis", self.erg], [], env=self.umgebung(ATTRAPPE_EXIT="0"))
        self.assertEqual(self.lies_protokoll()["argv"], ["probelauf", "--ergebnis", self.erg, "--konfig", self.konfig],
                         "ohne den Schalter geht er nie mit")

    def test_pi_wird_weitergegeben_ohne_adresse_und_schluessel(self):
        """pi-Betrieb: kein Gateway der Firma. Der Befehl gibt `--pi` weiter, fragt keinen Schluessel, legt keine Schluesseldatei an und
        prueft die Adresse nicht (hier weicht die Vorgabe ab: ohne `--pi` waere es Exit 3)."""
        self.assertEqual(EINST.count(TEST_ADRESSE), 1)
        self.schreibe_vorgabe(EINST.replace(TEST_ADRESSE, "https://zweiter.test.example:8443/api/v1"))
        code, aus = self.lauf_pty(["--ergebnis", self.erg, "--pi"], [], env=self.umgebung(ATTRAPPE_EXIT="0"))
        self.assertEqual(code, 0, aus)
        self.assertEqual(self.lies_protokoll()["argv"], ["probelauf", "--ergebnis", self.erg, "--konfig", self.konfig, "--pi"])
        self.assertFalse(os.path.exists(self.schl), "keine Schluesseldatei im pi-Betrieb")
        self.assertNotIn(b"Schluessel der IT", aus)
        code, _ = self.lauf_pty(["--ergebnis", self.erg], [], env=self.umgebung(ATTRAPPE_EXIT="0"))
        self.assertEqual(code, 3, "ohne --pi bleibt die Pruefung der Adresse")

    def test_pi_schliesst_nur_cloud_und_neu_einrichten_aus(self):
        for zusatz in ("--nur-cloud", "--neu-einrichten"):
            code, _ = self.lauf_pty(["--ergebnis", self.erg, "--pi", zusatz], [], env=self.umgebung(ATTRAPPE_EXIT="0"))
            self.assertEqual(code, 2, zusatz)

    def test_einrichtung_vor_dem_aufruf_und_leckpruefung(self):
        env = self.umgebung(ATTRAPPE_EXIT="1")
        code, stdout, stderr = self.lauf_rohr(["--ergebnis", self.erg], eingabe=TEST_SCHLUESSEL + "\n", env=env)
        self.assertEqual(code, 1)
        for strom in (stdout, stderr):
            self.assertEqual(strom.count(TEST_SCHLUESSEL.encode()), 0)
            self.assertEqual(strom.count(TEST_ADRESSE.encode()), 0)
        self.assertIn(b"attrappe laeuft", stdout)
        self.assertEqual(lies(self.schl, "r"), TEST_SCHLUESSEL + "\n")

    def test_leckpruefung_ergebnisdatei_und_alle_dateien(self):
        """Eine Attrappe, die die Ergebnisdatei schreibt, sieht Schluessel und Adresse nie. Der Schluessel steht nur in der Schluesseldatei,
        die Adresse nur in der Einstellungsdatei und in der Vorgabe (beide schreibt der Befehl nicht), sonst in keiner Datei unter dem
        Wegwerf-Ordner. alt: Beides stand nur in der Einstellungsdatei und der Schluesseldatei."""
        with open(self.attrappe, "w") as f:
            f.write("import sys\nopen(sys.argv[sys.argv.index('--ergebnis') + 1], 'w').write('{\"ok\": true}')\n"
                    "print('lauf')\n")
        code, aus = self.lauf_pty(["--ergebnis", self.erg], self.einrichtung_eingaben())
        self.assertEqual(code, 0)
        self.assertEqual(aus.count(TEST_SCHLUESSEL.encode()) + aus.count(TEST_ADRESSE.encode()), 0)
        mit_schluessel, mit_adresse = [], []
        for wurzel, _, dateien in os.walk(self.wurzel):
            for n in dateien:
                pfad = os.path.join(wurzel, n)
                daten = lies(pfad)
                if TEST_SCHLUESSEL.encode() in daten:
                    mit_schluessel.append(pfad)
                if TEST_ADRESSE.encode() in daten:
                    mit_adresse.append(pfad)
        self.assertEqual(mit_schluessel, [self.schl])
        self.assertEqual(sorted(mit_adresse), sorted([self.einst, self.vorgabe]))
        self.assertEqual(lies(self.erg).count(TEST_SCHLUESSEL.encode()), 0)
        self.assertEqual(lies(self.erg).count(TEST_ADRESSE.encode()), 0)


SIGNAL_ATTRAPPE = """\
import os, signal, sys, time
def ende(n, _f):
    time.sleep(1.0)  # Aufraeumen dauert laenger als die 0,25 s, die subprocess.call nach Strg-C wartet
    open(os.environ["ATTRAPPE_PROTOKOLL"] + ".aufgeraeumt", "w").close()
    sys.exit(128 + n)
for s in (signal.SIGINT, signal.SIGTERM, signal.SIGHUP):
    signal.signal(s, ende)
open(os.environ["ATTRAPPE_PROTOKOLL"] + ".bereit", "w").close()
time.sleep(30)
sys.exit(0)
"""


class Signale(Basis):
    """Befund B1 und B8: Der Befehl laesst den Laeufer fertig aufraeumen und gibt 128 + Signal durch
    (Projektentscheid, 23.11.2026). Signale gehen nur an eigene Kindprozesse in einer eigenen Sitzung."""

    def starte(self):
        with open(self.attrappe, "w") as f:
            f.write(SIGNAL_ATTRAPPE)
        fd = os.open(self.schl, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)  # eingerichtet: keine Abfrage
        os.write(fd, (TEST_SCHLUESSEL + "\n").encode())
        os.close(fd)
        p = subprocess.Popen([sys.executable, "-B", BEFEHL, "--ergebnis", self.erg], env=self.umgebung(),
                             stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
                             start_new_session=True)
        self.addCleanup(self.aufraeumen, p)
        ende = time.monotonic() + 10
        while not os.path.exists(self.protokoll + ".bereit"):
            self.assertLess(time.monotonic(), ende, "Attrappe nicht bereit")
            self.assertIsNone(p.poll(), "der Befehl endete vor dem Laeufer")
            time.sleep(0.05)
        return p

    @staticmethod
    def aufraeumen(p):
        try:
            os.killpg(p.pid, signal.SIGKILL)  # die eigene Gruppe, auch ein verwaister Laeufer
        except (ProcessLookupError, PermissionError):
            pass
        p.wait()

    def pruefe(self, p, soll):
        p.wait(timeout=10)
        self.assertTrue(os.path.exists(self.protokoll + ".aufgeraeumt"), "der Wrapper hat den Laeufer im Aufraeumen getoetet")
        self.assertEqual(p.returncode, soll, "128 + Signal, nicht 3: nach einem Signal gibt es keine Ergebnisdatei")

    def test_strg_c_laesst_den_laeufer_fertig_aufraeumen(self):
        p = self.starte()
        os.killpg(p.pid, signal.SIGINT)  # Strg-C trifft die ganze Vordergrundgruppe
        self.pruefe(p, 130)

    def test_sigterm_an_den_befehl_geht_an_den_laeufer(self):
        p = self.starte()
        os.kill(p.pid, signal.SIGTERM)  # nur der Befehl, etwa `kill <pid>`
        self.pruefe(p, 143)

    def test_sighup_an_den_befehl_geht_an_den_laeufer(self):
        p = self.starte()
        os.kill(p.pid, signal.SIGHUP)
        self.pruefe(p, 129)

    def test_sighup_an_die_gruppe_raeumt_einmal_auf(self):
        p = self.starte()
        os.killpg(p.pid, signal.SIGHUP)  # ssh-Abbruch: Gruppe und Weiterreichen, der Laeufer bekommt es zweimal
        self.pruefe(p, 129)

    def test_abbildung_der_exitcodes(self):
        mod = lade_modul()
        faelle = {0: 0, 1: 1, 2: 2, 3: 3, 4: 4, 5: 3, 7: 3, 129: 129, 130: 130, 143: 143, 137: 3,
                  -signal.SIGINT: 130, -signal.SIGTERM: 143, -signal.SIGHUP: 129, -signal.SIGKILL: 3}
        for code, soll in faelle.items():
            with self.subTest(code=code):
                self.assertEqual(mod.exitcode_des_laeufers(code), soll)


if __name__ == "__main__":
    unittest.main()
